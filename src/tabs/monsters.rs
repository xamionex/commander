//! Monsters to add to the world, and a way to get rid of the ones that are there.

use super::{SIDE, amount_field, button_row, center_text, heading, search_field, why_off, wish_button};
use crate::session::Session;
use crate::world::Monster;
use egui::{RichText, Ui};
use serde_json::json;

/// Width of one name in the list.
const NAME: f32 = 260.0;

pub struct MonstersTab {
    search: String,
    /// Only bosses, only others, or both.
    bosses: Option<bool>,
    /// Name of the chosen monster in the files of the game.
    chosen: String,
    count: u32,
}

impl Default for MonstersTab {
    fn default() -> Self {
        Self { search: String::new(), bosses: None, chosen: String::new(), count: 1 }
    }
}

impl MonstersTab {
    pub fn ui(&mut self, ui: &mut Ui, session: &mut Session) {
        if session.monsters.is_empty() {
            center_text(ui, "Start the game with the mod to see its monsters here.");
            return;
        }
        ui.horizontal(|ui| {
            search_field(ui, &mut self.search);
            for (bosses, text) in [(None, "All"), (Some(false), "Normal"), (Some(true), "Bosses")] {
                ui.selectable_value(&mut self.bosses, bosses, text);
            }
        });
        ui.add_space(4.0);
        egui::Panel::right("chosen monster").exact_size(SIDE).show(ui, |ui| self.side(ui, session));
        egui::CentralPanel::default().show(ui, |ui| self.list(ui, &session.monsters));
    }

    fn list(&mut self, ui: &mut Ui, monsters: &[Monster]) {
        let found = |boss: bool| -> Vec<&Monster> {
            let search = self.search.trim().to_lowercase();
            monsters.iter().filter(|monster| monster.boss == boss && self.bosses.is_none_or(|bosses| bosses == boss) && monster.matches(&search)).collect()
        };
        let groups = [("Normal", found(false)), ("Bosses", found(true))];
        if groups.iter().all(|(_, monsters)| monsters.is_empty()) {
            center_text(ui, "Nothing found.");
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            let columns = ((ui.available_width() / NAME) as usize).max(1);
            for (title, monsters) in groups.iter().filter(|(_, monsters)| !monsters.is_empty()) {
                heading(ui, format!("{title} ({})", monsters.len()));
                for row in monsters.chunks(columns) {
                    ui.columns(columns, |cells| {
                        for (cell, monster) in cells.iter_mut().zip(row) {
                            // The titles are not unique, the names are.
                            let button = egui::Button::selectable(self.chosen == monster.name, &monster.title).right_text(RichText::new(&monster.name).weak());
                            if cell.add(button.truncate()).clicked() {
                                self.chosen = monster.name.clone();
                            }
                        }
                    });
                }
            }
        });
    }

    fn side(&mut self, ui: &mut Ui, session: &mut Session) {
        let why_not = session.why_no_monsters();
        let (mut spawn, mut kill) = (false, false);
        egui::Panel::bottom("kill").frame(egui::Frame::NONE).show(ui, |ui| {
            ui.add_space(6.0);
            ui.label("Enemies near you die as if you had killed them. Only bosses that belong to the story stay.");
            button_row::<1>(ui, |ui, _| kill = wish_button(ui, why_not, true, "Kill nearby enemies"));
        });
        match session.monsters.iter().find(|monster| monster.name == self.chosen) {
            Some(monster) => {
                ui.label(RichText::new(&monster.title).strong().size(16.0));
                ui.label(RichText::new(&monster.name).weak());
                ui.separator();
                amount_field(ui, &mut self.count, session.most_monsters, "");
                button_row::<1>(ui, |ui, _| spawn = wish_button(ui, why_not, true, "Spawn"));
                why_off(ui, why_not);
                if monster.boss {
                    ui.label("Bosses are made for their own arena. In other places they can get stuck or behave oddly.");
                }
            }
            None => {
                ui.label("Choose a monster. It appears in front of you.");
                why_off(ui, why_not);
            }
        }
        if spawn {
            session.ask("spawn", json!({ "name": self.chosen, "count": self.count }));
        }
        if kill {
            session.ask("kill", json!({}));
        }
    }
}
