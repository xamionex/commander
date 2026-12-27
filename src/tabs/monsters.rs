//! Monsters to add to the world, and a way to get rid of the ones that are there.

use super::{SIDE, amount_field, button_row, center_text, picture_header, search_field, why_off, wish_button};
use crate::grid::group;
use crate::monster_pictures::MonsterPictures;
use crate::session::Session;
use crate::world::Monster;
use egui::Ui;
use sas_ui::TileStyle;
use sas_ui::tiles::{TileEntry, TileGrid};
use serde_json::json;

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
    pub fn ui(&mut self, ui: &mut Ui, session: &mut Session, pictures: &mut MonsterPictures, style: &TileStyle) {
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
        egui::Panel::right("chosen monster").exact_size(SIDE).show(ui, |ui| self.side(ui, session, pictures));
        egui::CentralPanel::default().show(ui, |ui| self.list(ui, &session.monsters, pictures, style));
    }

    fn list(&mut self, ui: &mut Ui, monsters: &[Monster], pictures: &mut MonsterPictures, style: &TileStyle) {
        let search = self.search.trim().to_lowercase();
        let found = |boss: bool| -> Vec<TileEntry> {
            let fits = |monster: &Monster| monster.boss == boss && self.bosses.is_none_or(|bosses| bosses == boss) && monster.matches(&search);
            monsters.iter().enumerate().filter(|(_, monster)| fits(monster)).map(|(index, monster)| TileEntry::new(index, &monster.title)).collect()
        };
        let mut groups = vec![group("Normal", found(false)), group("Bosses", found(true))];
        groups.retain(|group| !group.entries.is_empty());
        if groups.is_empty() {
            center_text(ui, "Nothing found.");
            return;
        }
        let current = monsters.iter().position(|monster| monster.name == self.chosen);
        // With only two categories, long rows would leave most of the window empty.
        let grid = TileGrid::new(style).fill_window();
        if let Some(index) = grid.pick(ui, &groups, current.as_ref(), |entry| pictures.tile(&monsters[entry.id])) {
            self.chosen = monsters[index].name.clone();
        }
    }

    fn side(&mut self, ui: &mut Ui, session: &mut Session, pictures: &mut MonsterPictures) {
        let why_not = session.why_no_monsters();
        let (mut spawn, mut kill) = (false, false);
        egui::Panel::bottom("kill").frame(egui::Frame::NONE).show(ui, |ui| {
            ui.add_space(6.0);
            ui.label("Enemies near you die as if you had killed them. Only bosses that belong to the story stay.");
            button_row::<1>(ui, |ui, _| kill = wish_button(ui, why_not, true, "Kill nearby enemies"));
        });
        match session.monsters.iter().find(|monster| monster.name == self.chosen) {
            Some(monster) => {
                picture_header(ui, Some(pictures.tile(monster)), &monster.title, &monster.name);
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
