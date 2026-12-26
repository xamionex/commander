//! Lists of items that are given together, with one click or with a key in the game.

use super::{SIDE, amount_field, amount_is_for, button_row, center_text, details, header, is_artifact, level_field, most_of, nothing_chosen};
use crate::catalog::Item;
use crate::grid::{self, Section, Selection, Tile};
use crate::icons::Icons;
use crate::kits::{KitItem, NO_KEY, key_label, keys};
use crate::session::Session;
use egui::{RichText, Ui};
use sas_parser::Game;

/// Width of the list of kits on the left.
const LIST: f32 = 230.0;

#[derive(Default)]
pub struct KitsTab {
    /// Place of the open kit in the list.
    open: usize,
    /// Places in the open kit.
    selection: Selection,
    /// Deleting a kit asks once more.
    asking: bool,
}

impl KitsTab {
    pub fn forget(&mut self) {
        self.selection.clear();
        self.asking = false;
    }

    pub fn ui(&mut self, ui: &mut Ui, session: &mut Session, icons: &Icons) {
        let before = session.kits.list.clone();
        egui::Panel::left("kits").exact_size(LIST).show(ui, |ui| self.list(ui, session));
        if self.open < session.kits.list.len() {
            egui::Panel::right("chosen in kit").exact_size(SIDE).show(ui, |ui| self.side(ui, session, icons));
            egui::CentralPanel::default().show(ui, |ui| self.kit(ui, session, icons));
        } else {
            egui::CentralPanel::default().show(ui, |ui| center_text(ui, "Make a kit here, or with \"Add to kit\" in the Items and Bag tabs."));
        }
        if session.kits.list != before {
            session.save_kits();
        }
    }

    fn list(&mut self, ui: &mut Ui, session: &mut Session) {
        if ui.button("New kit").clicked() {
            self.open = session.kits.create();
            self.forget();
        }
        ui.separator();
        let mut give = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (index, kit) in session.kits.list.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let button = ui.add_enabled(!kit.items.is_empty() && session.why_not().is_none(), egui::Button::new("Give"));
                        if button.on_disabled_hover_text(session.why_not().unwrap_or("This kit is empty")).clicked() {
                            give = Some(index);
                        }
                        let name = if kit.name.is_empty() { "(no name)" } else { &kit.name };
                        let button = egui::Button::selectable(self.open == index, name).right_text(RichText::new(key_label(&kit.key)).weak());
                        if ui.add(button.truncate().min_size(egui::vec2(ui.available_width(), 0.0))).clicked() && self.open != index {
                            self.open = index;
                            self.selection.clear();
                            self.asking = false;
                        }
                    });
                });
            }
        });
        if let Some(index) = give {
            session.give_kit(index);
        }
    }

    /// Name, key and items of the open kit.
    fn kit(&mut self, ui: &mut Ui, session: &mut Session, icons: &Icons) {
        let catalog = &session.catalog;
        let used = &session.used_keys;
        let kit = &mut session.kits.list[self.open];
        let mut delete = false;
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut kit.name).desired_width(200.0).char_limit(40));
            ui.label("Key");
            let chosen = if kit.key == NO_KEY { "None".to_string() } else { key_label(&kit.key) };
            egui::ComboBox::from_id_salt("kit key").selected_text(chosen).height(400.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut kit.key, NO_KEY.to_string(), "None");
                for (name, label) in &keys() {
                    let others = used.others(name);
                    let text = if others.is_empty() { RichText::new(label) } else { RichText::new(format!("{label}   {}", others.join(", "))).weak() };
                    ui.selectable_value(&mut kit.key, name.clone(), text);
                }
            });
            if session.game == Game::Sas2 {
                ui.checkbox(&mut kit.store, "Put into storage");
            }
            if !self.asking && ui.button("Delete kit").clicked() {
                self.asking = !kit.items.is_empty();
                delete = kit.items.is_empty();
            }
        });
        if self.asking {
            ui.horizontal(|ui| {
                ui.label("Delete this kit for good?");
                delete = ui.button("Yes, delete").clicked();
                if ui.button("Cancel").clicked() {
                    self.asking = false;
                }
            });
        }
        if delete {
            session.kits.list.remove(self.open);
            self.forget();
            return;
        }
        let kit = &session.kits.list[self.open];
        let same_key = session.kits.list.iter().enumerate().filter(|(index, other)| *index != self.open && kit.key != NO_KEY && other.key == kit.key).map(|(_, other)| format!("gives the kit {}", other.name));
        let others: Vec<String> = if kit.key == NO_KEY { Vec::new() } else { used.others(&kit.key).into_iter().chain(same_key).collect() };
        if !others.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, format!("This key also: {}", others.join(", ")));
        }
        if kit.has_key_items(catalog) {
            ui.colored_label(ui.visuals().warn_fg_color, "There are key items in this kit. Having them early can skip parts of the story.");
        }
        ui.separator();
        if kit.items.is_empty() {
            center_text(ui, "This kit is empty. Choose items in the Items or Bag tab and press \"Add to kit\".");
            return;
        }
        let tile = |item: &KitItem| {
            let known = catalog.find(&item.name);
            let level = |known: &Item| (item.level > 0).then(|| if is_artifact(known) { format!("T{}", item.level) } else { format!("+{}", item.level) });
            Tile { title: known.map_or("", |known| &known.title), image: known.map_or(-1, |known| known.image), count: item.count, badge: known.and_then(level), note: if known.is_none() { Some("missing") } else { None } }
        };
        let sections = [Section { title: "Items".to_string(), tiles: kit.items.iter().map(tile).enumerate().collect() }];
        grid::show(ui, &sections, icons, &mut self.selection);
    }

    /// Amount and level of the chosen items. Changes are saved at once.
    fn side(&mut self, ui: &mut Ui, session: &mut Session, icons: &Icons) {
        let catalog = &session.catalog;
        let kit = &mut session.kits.list[self.open];
        self.selection.keep(|place| place < kit.items.len());
        let places = self.selection.sorted();
        if places.is_empty() {
            nothing_chosen(ui);
            return;
        }
        let items: Vec<&Item> = places.iter().filter_map(|&place| catalog.find(&kit.items[place].name)).collect();
        if !items.is_empty() {
            header(ui, icons, catalog, &items);
            ui.separator();
            let counted = |item: &KitItem| catalog.find(&item.name).is_some_and(|item| amount_is_for(&items, item));
            let mut count = places.iter().map(|&place| &kit.items[place]).filter(|item| counted(item)).map(|item| item.count).max().unwrap_or(1);
            let mut level = places.iter().map(|&place| kit.items[place].level).max().unwrap_or(0);
            let new_count = amount_field(ui, &mut count, most_of(&items), "You can only have one of this");
            let new_level = level_field(ui, &mut level, &items);
            for &place in &places {
                let item = &mut kit.items[place];
                let Some(known) = catalog.find(&item.name) else {
                    continue;
                };
                if new_count && amount_is_for(&items, known) {
                    item.count = known.limit_count(count);
                }
                if new_level {
                    item.level = known.limit_level(level);
                }
            }
        } else {
            ui.label("The game does not have this item right now. It can come from a mod that is not installed.");
        }
        let mut remove = false;
        button_row::<1>(ui, |ui, _| remove = ui.add(egui::Button::new(RichText::new("Remove from kit").size(15.0)).min_size(egui::vec2(0.0, 30.0))).clicked());
        details(ui, &items);
        if remove {
            let mut place = 0;
            kit.items.retain(|_| {
                place += 1;
                !places.contains(&(place - 1))
            });
            self.selection.clear();
        }
    }
}
