//! The running game as the app knows it, and the wishes that go to it.

use crate::link::{Link, LinkEvent};
use crate::mods;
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

/// How a wish went, in words for the user.
pub struct Answer {
    pub ok: bool,
    pub text: String,
}

#[derive(Default)]
pub struct Session {
    link: Option<Link>,
    pub state: GameState,
    /// The player who gets everything.
    chosen: u32,
    asked: u64,
    pub log: VecDeque<String>,
}

impl Session {
    /// `wake` is called whenever the game sent something.
    pub fn new(mod_folder: PathBuf, wake: impl Fn() + Send + 'static) -> Self {
        Self { link: Some(Link::new(mod_folder, wake)), ..Default::default() }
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

    /// Ask the game to do something for the chosen player. The answer comes back from `read`.
    pub fn ask(&mut self, what: &str, mut details: Value) {
        self.asked += 1;
        details["type"] = json!("do");
        details["what"] = json!(what);
        details["id"] = json!(self.asked);
        details["player"] = json!(self.player().map_or(0, |p| p.id));
        if let Some(link) = &mut self.link {
            link.send(&details);
        }
    }

    /// Take in everything the game sent since the last time.
    pub fn read(&mut self) -> Vec<Answer> {
        let mut answers = Vec::new();
        while let Some(event) = self.link.as_mut().and_then(Link::poll) {
            match event {
                LinkEvent::Connected(_) => {}
                LinkEvent::Disconnected => self.state = GameState::default(),
                LinkEvent::Message(message) => answers.extend(self.on_message(message)),
            }
        }
        answers
    }

    fn on_message(&mut self, message: Value) -> Option<Answer> {
        let text = |key: &str| message[key].as_str().unwrap_or_default().to_string();
        match message["type"].as_str() {
            Some("state") => self.state = serde_json::from_value(message).unwrap_or_default(),
            Some("done") => return Some(Answer { ok: message["ok"].as_bool().unwrap_or_default(), text: text("text") }),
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

    fn session(state: Value) -> Session {
        let mut session = Session::default();
        session.on_message(state);
        session
    }

    #[test]
    fn a_player_who_left_is_not_asked_for() {
        let mut session = session(json!({ "type": "state", "players": [{ "id": 0, "name": "A" }, { "id": 1, "name": "B" }] }));
        assert_eq!(session.player().unwrap().name, "A");
        session.choose_player(1);
        assert_eq!(session.player().unwrap().name, "B");
        session.on_message(json!({ "type": "state", "players": [{ "id": 0, "name": "A" }] }));
        assert_eq!(session.player().unwrap().name, "A");
    }

    #[test]
    fn answers_come_back_with_their_text() {
        let mut session = Session::default();
        let answer = session.on_message(json!({ "type": "done", "id": 1, "ok": false, "text": "Load a save first" })).unwrap();
        assert!(!answer.ok);
        assert_eq!(answer.text, "Load a save first");
    }
}
