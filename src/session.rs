//! The running game as the app knows it, and the wishes that go to it.

use crate::catalog::{Catalog, Item};
use crate::kits::{KitItem, Kits, UsedKeys};
use crate::link::{Link, LinkEvent};
use crate::mods;
use sas_parser::Game;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::VecDeque;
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

pub enum Event {
    /// How a wish went, in words for the user.
    Answer { ok: bool, text: String },
    /// The list of items is another one now.
    NewCatalog,
}

pub struct Session {
    pub game: Game,
    link: Option<Link>,
    pub state: GameState,
    pub catalog: Catalog,
    pub bag: Vec<BagItem>,
    /// The player who gets everything.
    chosen: u32,
    /// The player that the game was told about.
    watched: Option<u32>,
    asked: u64,
    pub kits: Kits,
    pub used_keys: UsedKeys,
    /// Messages of the app itself. They are shown like answers of the game.
    said: Vec<Event>,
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
            said: problem.map(|text| Event::Answer { ok: false, text }).into_iter().collect(),
            link: mod_folder.map(|folder| Link::new(folder, wake)),
            state: GameState::default(),
            catalog: Catalog::load(game),
            bag: Vec::new(),
            chosen: 0,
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
        (!self.state.why_not.is_empty()).then_some(&self.state.why_not)
    }

    pub fn mod_version(&self) -> Vec<u32> {
        mods::numbers(&self.state.version)
    }

    /// The player who gets everything. The first one when the chosen one left.
    pub fn player(&self) -> Option<&Player> {
        self.state.players.iter().find(|p| p.id == self.chosen).or(self.state.players.first())
    }

    pub fn choose_player(&mut self, id: u32) {
        self.chosen = id;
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

    fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.said.push(Event::Answer { ok, text: text.into() });
    }

    pub fn save_kits(&mut self) {
        match self.kits.save() {
            // The mod reads the file again.
            Ok(()) => self.send(&json!({ "type": "kits" })),
            Err(error) => self.say(false, error),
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
        let what = match &items[..] {
            [item] => self.catalog.find(&item.name).map_or(item.name.clone(), |item| item.title.clone()),
            _ => format!("{} items", items.len()),
        };
        kit.add(items);
        let text = format!("Added {what} to {}", kit.name);
        self.say(true, text);
        self.save_kits();
    }

    fn send(&mut self, message: &Value) {
        if let Some(link) = &mut self.link {
            link.send(message);
        }
    }

    /// Take in everything the game sent since the last time.
    pub fn read(&mut self) -> Vec<Event> {
        let mut events = std::mem::take(&mut self.said);
        while let Some(event) = self.link.as_mut().and_then(Link::poll) {
            match event {
                LinkEvent::Connected(_) => {}
                LinkEvent::Disconnected => {
                    self.state = GameState::default();
                    self.bag.clear();
                    self.watched = None;
                }
                LinkEvent::Message(message) => events.extend(self.on_message(message)),
            }
        }
        let player = self.player().map(|player| player.id);
        if player.is_some() && player != self.watched {
            self.watched = player;
            self.send(&json!({ "type": "watch", "player": player }));
        }
        events
    }

    fn on_message(&mut self, mut message: Value) -> Option<Event> {
        let text = |key: &str| message[key].as_str().unwrap_or_default().to_string();
        match message["type"].as_str() {
            Some("state") => {
                self.state = serde_json::from_value(message).unwrap_or_default();
                if self.state.players.is_empty() {
                    self.bag.clear();
                }
            }
            Some("catalog") => {
                let items: Vec<Item> = serde_json::from_value(message["items"].take()).unwrap_or_default();
                if items != self.catalog.items {
                    self.catalog = Catalog::new(self.game, items);
                    self.catalog.save(self.game);
                    return Some(Event::NewCatalog);
                }
            }
            Some("keys") => self.used_keys = serde_json::from_value(message).unwrap_or_default(),
            Some("bag") => self.bag = serde_json::from_value(message["items"].take()).unwrap_or_default(),
            Some("done") => return Some(Event::Answer { ok: message["ok"].as_bool().unwrap_or_default(), text: text("text") }),
            Some("log") => {
                self.log.push_back(text("text"));
                if self.log.len() > MAX_LOG {
                    self.log.pop_front();
                }
            }
            _ => {}
        }
        None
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

    #[test]
    fn a_player_who_left_is_not_asked_for() {
        let mut session = session([json!({ "type": "state", "players": [{ "id": 0, "name": "A" }, { "id": 1, "name": "B" }] })]);
        assert_eq!(session.player().unwrap().name, "A");
        session.choose_player(1);
        assert_eq!(session.player().unwrap().name, "B");
        session.on_message(json!({ "type": "state", "players": [{ "id": 0, "name": "A" }] }));
        assert_eq!(session.player().unwrap().name, "A");
    }

    #[test]
    fn answers_come_back_with_their_text() {
        let mut session = session([]);
        let answer = session.on_message(json!({ "type": "done", "id": 1, "ok": false, "text": "Load a save first" }));
        assert!(matches!(answer, Some(Event::Answer { ok: false, text }) if text == "Load a save first"));
    }

    #[test]
    fn the_bag_is_counted_and_forgotten_without_a_save() {
        let item = |slot, count, stored| json!({ "slot": slot, "name": "firebomb", "count": count, "stored": stored });
        let mut session = session([
            json!({ "type": "state", "players": [{ "id": 0, "name": "A" }] }),
            json!({ "type": "bag", "player": 0, "items": [item(1, 5, false), item(2, 90, true), item(3, 4, true)] }),
        ]);
        assert_eq!(session.owned("firebomb"), (5, 94));
        session.on_message(json!({ "type": "state", "players": [], "why_not": "Load a save first" }));
        assert_eq!(session.owned("firebomb"), (0, 0));
    }
}
