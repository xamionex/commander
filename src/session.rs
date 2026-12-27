//! The running game as the app knows it, and the wishes that go to it.

use crate::catalog::{Catalog, Item};
use crate::kits::{KitItem, Kits, UsedKeys};
use crate::link::{Link, LinkEvent};
use crate::mods;
use crate::world::{Effect, Monster, Place, Spot};
use sas_parser::Game;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

const MAX_LOG: usize = 500;

/// Someone who plays on this PC.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Player {
    pub id: u32,
    pub name: String,
}

/// What the game says about itself.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct GameState {
    /// Version of the running mod.
    pub version: String,
    /// Why nothing can be changed right now, empty when everything is fine.
    pub why_not: String,
    /// Why only monsters or only traveling don't work, empty when they do.
    pub why_no_monsters: String,
    pub why_no_travel: String,
    /// The area where the players are. Empty in Sanctuary, which is one big map.
    pub area: String,
    pub players: Vec<Player>,
}

/// One place in the bag or storage of the player.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct BagItem {
    /// Position in the list of the game.
    pub slot: usize,
    pub name: String,
    pub count: u32,
    pub level: u32,
    /// The most that fit in this place.
    pub most: u32,
    pub worn: bool,
    pub stored: bool,
}

impl BagItem {
    /// The amount as the field for it can show it. A flask can be empty, and a stack in storage can be bigger than any that can be chosen.
    pub fn shown_count(&self) -> u32 {
        self.count.clamp(1, self.most.max(1))
    }
}

pub enum Event {
    /// How a wish went, in words for the user.
    Answer { ok: bool, text: String },
    /// Something with the files of the user went wrong.
    Problem(String),
    /// The list of items is another one now.
    NewCatalog,
    /// The bag belongs to someone else now, or to nobody.
    OtherPlayer,
    /// Where the player stands, because the user wants to keep the spot.
    Spot(Spot),
}

/// An effect that the player has now.
#[derive(Deserialize)]
pub struct ActiveEffect {
    id: u32,
    pub seconds: u32,
    /// "death" or "persistent" when it stays without a time.
    #[serde(default)]
    pub keep: String,
}

/// A list in a message. Entries that can't be read are left out.
fn list<T: DeserializeOwned>(value: &mut Value) -> Vec<T> {
    let Value::Array(entries) = value.take() else {
        return Vec::new();
    };
    entries.into_iter().filter_map(|entry| serde_json::from_value(entry).ok()).collect()
}

fn reason(text: &str) -> Option<&str> {
    (!text.is_empty()).then_some(text)
}

pub struct Session {
    pub game: Game,
    link: Option<Link>,
    pub state: GameState,
    pub catalog: Catalog,
    pub bag: Vec<BagItem>,
    /// Sorted by title, bosses last.
    pub monsters: Vec<Monster>,
    /// The most monsters that can be added at once.
    pub most_monsters: u32,
    pub effects: Vec<Effect>,
    /// The longest time for an effect.
    pub most_seconds: u32,
    /// The effects that the player has now, by their id.
    pub active: HashMap<u32, ActiveEffect>,
    /// Where the player can travel to, sorted by title, and the area that this list is for.
    places: Vec<Place>,
    places_area: String,
    /// The player who gets everything. Nobody until the user chooses, because the first player can have any id.
    chosen: Option<u32>,
    /// The player that the game was told about.
    watched: Option<u32>,
    asked: u64,
    pub kits: Kits,
    pub used_keys: UsedKeys,
    /// Events of the app itself, for the next time it reads.
    own_events: Vec<Event>,
    pub log: VecDeque<String>,
}

impl Session {
    /// `wake` is called whenever the game sent something. Without a folder there is nothing to connect to.
    pub fn new(game: Game, mod_folder: Option<PathBuf>, wake: impl Fn() + Send + 'static) -> Self {
        let (kits, problem) = mod_folder.as_deref().map(Kits::load).unwrap_or_default();
        Self {
            game,
            kits,
            used_keys: mod_folder.as_deref().map(UsedKeys::load).unwrap_or_default(),
            own_events: problem.map(Event::Problem).into_iter().collect(),
            link: mod_folder.map(|folder| Link::new(folder, wake)),
            state: GameState::default(),
            catalog: Catalog::load(game),
            bag: Vec::new(),
            monsters: Vec::new(),
            most_monsters: 1,
            effects: Vec::new(),
            most_seconds: 1,
            active: HashMap::new(),
            places: Vec::new(),
            places_area: String::new(),
            chosen: None,
            watched: None,
            asked: 0,
            log: VecDeque::new(),
        }
    }

    pub fn connected(&self) -> bool {
        self.link.as_ref().is_some_and(Link::connected)
    }

    /// Why nothing can be changed right now, or nothing when it can.
    pub fn why_not(&self) -> Option<&str> {
        if !self.connected() {
            return Some("Start the game first");
        }
        reason(&self.state.why_not)
    }

    pub fn why_no_monsters(&self) -> Option<&str> {
        self.why_not().or(reason(&self.state.why_no_monsters))
    }

    pub fn why_no_travel(&self) -> Option<&str> {
        self.why_not().or(reason(&self.state.why_no_travel))
    }

    pub fn mod_version(&self) -> Vec<u32> {
        mods::numbers(&self.state.version)
    }

    /// The player who gets everything. The first one owns the world.
    pub fn player(&self) -> Option<&Player> {
        self.state.players.iter().find(|p| Some(p.id) == self.chosen).or(self.state.players.first())
    }

    pub fn choose_player(&mut self, id: u32) {
        self.chosen = Some(id);
        self.check_player();
    }

    /// Where the player can travel to from here.
    pub fn places(&self) -> &[Place] {
        // After the player went to another area, the list of the old one is still there for a moment.
        if self.places_area == self.state.area { &self.places } else { &[] }
    }

    /// How many of an item are in the bag and in storage.
    pub fn owned(&self, name: &str) -> (u32, u32) {
        let count = |stored| self.bag.iter().filter(|item| item.name == name && item.stored == stored).map(|item| item.count).sum();
        (count(false), count(true))
    }

    /// Ask the game to do something for the chosen player. The answer comes back from `read`.
    pub fn ask(&mut self, what: &str, mut details: Value) {
        self.asked += 1;
        details["type"] = json!("do");
        details["what"] = json!(what);
        details["id"] = json!(self.asked);
        details["player"] = json!(self.player().map_or(0, |p| p.id));
        self.send(&details);
    }

    pub fn save_kits(&mut self) {
        match self.kits.save() {
            // The mod reads the file again.
            Ok(()) => self.send(&json!({ "type": "kits" })),
            Err(error) => self.own_events.push(Event::Problem(error)),
        }
    }

    pub fn give_kit(&mut self, index: usize) {
        if let Some(kit) = self.kits.list.get(index).and_then(|kit| serde_json::to_value(kit).ok()) {
            self.ask("give", kit);
        }
    }

    /// Put items into a kit, or into a new one.
    pub fn add_to_kit(&mut self, index: Option<usize>, items: Vec<KitItem>) {
        let index = index.unwrap_or_else(|| self.kits.create());
        let Some(kit) = self.kits.list.get_mut(index) else {
            return;
        };
        // Copies of the same item are only once in a kit.
        let names: HashSet<String> = items.iter().map(|item| item.name.clone()).collect();
        kit.add(items);
        let what = match Vec::from_iter(names).as_slice() {
            [name] => self.catalog.find(name).map_or(name.clone(), |item| item.title.clone()),
            names => format!("{} items", names.len()),
        };
        self.own_events.push(Event::Answer { ok: true, text: format!("Added {what} to {}", kit.name) });
        self.save_kits();
    }

    fn send(&mut self, message: &Value) {
        if let Some(link) = &mut self.link {
            link.send(message);
        }
    }

    /// Take in everything the game sent since the last time.
    pub fn read(&mut self) -> Vec<Event> {
        while let Some(event) = self.link.as_mut().and_then(Link::poll) {
            match event {
                LinkEvent::Connected(_) => {}
                LinkEvent::Disconnected => {
                    self.state = GameState::default();
                    self.check_player();
                }
                LinkEvent::Message(message) => self.on_message(message),
            }
        }
        std::mem::take(&mut self.own_events)
    }

    /// When someone else gets everything now, or nobody plays anymore, forget what belonged to the last player and tell the game.
    fn check_player(&mut self) {
        // Someone else who joins later can have the same id.
        self.chosen = self.chosen.filter(|chosen| self.state.players.iter().any(|player| player.id == *chosen));
        let player = self.player().map(|player| player.id);
        if player == self.watched {
            return;
        }
        self.watched = player;
        self.bag.clear();
        self.active.clear();
        self.own_events.push(Event::OtherPlayer);
        if player.is_some() {
            self.send(&json!({ "type": "watch", "player": player }));
        } else {
            self.places.clear();
        }
    }

    fn on_message(&mut self, mut message: Value) {
        let text = |key: &str| message[key].as_str().unwrap_or_default().to_string();
        let most = |key: &str| message[key].as_u64().map_or(1, |number| number as u32);
        // Right after another choice, something about the last player can still come.
        let is_watched = message["player"].as_u64() == self.watched.map(u64::from);
        match message["type"].as_str() {
            Some("state") => {
                self.state = serde_json::from_value(message).unwrap_or_default();
                self.check_player();
            }
            Some("monsters") => {
                self.most_monsters = most("most");
                self.monsters = list(&mut message["monsters"]);
                self.monsters.sort_by_cached_key(|monster| (monster.boss, monster.title.to_lowercase(), monster.name.clone()));
            }
            Some("effects") => {
                self.most_seconds = most("most_seconds");
                self.effects = list(&mut message["effects"]);
            }
            Some("active") if is_watched => self.active = list::<ActiveEffect>(&mut message["effects"]).into_iter().map(|effect| (effect.id, effect)).collect(),
            Some("places") => {
                self.places_area = text("area");
                self.places = list(&mut message["places"]);
                self.places.sort_by_cached_key(|place| (place.title.to_lowercase(), place.kind.clone()));
            }
            Some("spot") => self.own_events.extend(serde_json::from_value(message).ok().map(Event::Spot)),
            Some("catalog") => {
                let items: Vec<Item> = list(&mut message["items"]);
                if !items.is_empty() && items != self.catalog.items {
                    self.catalog = Catalog::new(self.game, items);
                    self.catalog.save(self.game);
                    self.own_events.push(Event::NewCatalog);
                }
            }
            Some("keys") => self.used_keys = serde_json::from_value(message).unwrap_or_default(),
            Some("bag") if is_watched => self.bag = list(&mut message["items"]),
            Some("done") => self.own_events.push(Event::Answer { ok: message["ok"].as_bool().unwrap_or_default(), text: text("text") }),
            Some("log") => {
                self.log.push_back(text("text"));
                if self.log.len() > MAX_LOG {
                    self.log.pop_front();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(messages: impl IntoIterator<Item = Value>) -> Session {
        let mut session = Session::new(Game::Sas2, None, || {});
        for message in messages {
            session.on_message(message);
        }
        session
    }

    fn players(ids: &[u32]) -> Value {
        json!({ "type": "state", "players": ids.iter().map(|id| json!({ "id": id, "name": id.to_string() })).collect::<Vec<_>>() })
    }

    fn bag(player: u32, items: Value) -> Value {
        json!({ "type": "bag", "player": player, "items": items })
    }

    #[test]
    fn only_a_chosen_guest_gets_things() {
        // The owner of the world comes first, but can be player 1 when they use the second controller.
        let mut session = session([players(&[1, 0])]);
        assert_eq!(session.player().unwrap().id, 1);
        session.choose_player(0);
        assert_eq!(session.player().unwrap().id, 0);
        session.on_message(players(&[1]));
        assert_eq!(session.player().unwrap().id, 1);
        session.on_message(players(&[1, 0]));
        assert_eq!(session.player().unwrap().id, 1, "the next guest was not chosen");
    }

    #[test]
    fn the_bag_belongs_to_one_player() {
        let item = |name| json!([{ "slot": 0, "name": name, "count": 1 }]);
        let mut session = session([players(&[0, 1]), bag(0, item("axe"))]);
        assert!(matches!(session.read()[..], [Event::OtherPlayer]));
        session.on_message(players(&[0, 1]));
        assert!(session.read().is_empty() && session.bag.len() == 1, "nothing changed");
        session.choose_player(1);
        assert!(matches!(session.read()[..], [Event::OtherPlayer]) && session.bag.is_empty());
        session.on_message(bag(0, item("axe")));
        assert!(session.bag.is_empty(), "this was still on its way");
        session.on_message(bag(1, item("bow")));
        assert_eq!(session.bag[0].name, "bow");
        // Another save.
        session.on_message(players(&[]));
        session.on_message(players(&[0]));
        assert!(matches!(session.read()[..], [Event::OtherPlayer, Event::OtherPlayer]) && session.bag.is_empty());
    }

    #[test]
    fn answers_come_back_with_their_text() {
        let mut session = session([json!({ "type": "done", "id": 1, "ok": false, "text": "Load a save first" })]);
        assert!(matches!(&session.read()[..], [Event::Answer { ok: false, text }] if text == "Load a save first"));
    }

    #[test]
    fn one_strange_item_does_not_hide_the_others() {
        let session = session([players(&[0]), bag(0, json!([{ "slot": 0, "name": "axe", "count": -1 }, { "slot": 1, "name": "bow", "count": 1 }]))]);
        assert_eq!(session.bag.iter().map(|item| item.name.as_str()).collect::<Vec<_>>(), ["bow"]);
    }

    #[test]
    fn copies_count_once_in_a_kit() {
        let mut session = session([]);
        let item = |name: &str, level| KitItem { name: name.into(), count: 1, level };
        session.add_to_kit(None, vec![item("axe", 3), item("axe", 7)]);
        session.add_to_kit(Some(0), vec![item("axe", 7), item("bow", 0)]);
        let texts: Vec<String> = session.read().into_iter().filter_map(|event| if let Event::Answer { text, .. } = event { Some(text) } else { None }).collect();
        assert_eq!(texts, ["Added axe to Kit 1", "Added 2 items to Kit 1"]);
        assert_eq!(session.kits.list[0].items.len(), 2);
    }

    #[test]
    fn the_bag_is_counted_and_forgotten_without_a_save() {
        let item = |slot, count, stored| json!({ "slot": slot, "name": "firebomb", "count": count, "stored": stored });
        let mut session = session([
            players(&[0]),
            bag(0, json!([item(1, 5, false), item(2, 90, true), item(3, 4, true)])),
        ]);
        assert_eq!(session.owned("firebomb"), (5, 94));
        session.on_message(json!({ "type": "state", "players": [], "why_not": "Load a save first" }));
        assert_eq!(session.owned("firebomb"), (0, 0));
    }

    #[test]
    fn bosses_come_after_the_other_monsters() {
        let monster = |name: &str, title: &str, boss| json!({ "name": name, "title": title, "boss": boss });
        let session = session([json!({ "type": "monsters", "most": 10, "monsters": [monster("dread", "Ancient", true), monster("rat", "rat", false), monster("bat", "Bat", false)] })]);
        assert_eq!(session.monsters.iter().map(|monster| monster.name.as_str()).collect::<Vec<_>>(), ["bat", "rat", "dread"]);
        assert_eq!(session.most_monsters, 10);
    }

    #[test]
    fn effects_and_places_are_forgotten_without_a_save() {
        let mut session = session([
            json!({ "type": "effects", "most_seconds": 3600, "effects": [{ "id": 4, "title": "Poisoned", "about": "", "bad": true, "endless": false }] }),
            players(&[0]),
            json!({ "type": "active", "player": 0, "effects": [{ "id": 4, "seconds": 12 }] }),
            json!({ "type": "places", "area": "", "places": [{ "id": 3, "title": "Shore", "kind": "Shrine", "known": false }] }),
        ]);
        assert_eq!(session.active.get(&4).map(|effect| effect.seconds), Some(12));
        assert_eq!(session.places().len(), 1);
        session.on_message(players(&[]));
        assert!(session.active.is_empty() && session.places().is_empty());
        assert_eq!(session.effects.len(), 1, "the effects of the game stay the same");
    }

    #[test]
    fn places_of_another_area_are_not_offered() {
        let area = |area| json!({ "type": "state", "area": area, "players": [{ "id": 0, "name": "A" }] });
        let mut session = session([area("3"), json!({ "type": "places", "area": "3", "places": [{ "id": 3, "title": "Shore", "kind": "Shrine", "known": false }] })]);
        assert_eq!(session.places().len(), 1);
        session.on_message(area("5"));
        assert!(session.places().is_empty());
        session.on_message(area("3"));
        assert_eq!(session.places().len(), 1, "the game only sends the list again when it changed");
    }

    #[test]
    fn a_spot_comes_back_for_the_list() {
        let mut session = session([json!({ "type": "spot", "title": "Shore", "area": "3", "area_title": "Valley", "x": 1200.5, "y": 64 })]);
        assert!(matches!(&session.read()[..], [Event::Spot(spot)] if *spot == Spot { title: "Shore".into(), area: "3".into(), area_title: "Valley".into(), x: 1200.5, y: 64.0 }));
    }
}
