//! What the player carries and has in storage, to change or remove it.

use super::{Filter, SIDE, add_to_kit, amount_field, button_row, center_text, details, header, is_artifact, item_tile, level_field, nothing_chosen, why_off, wish_button};
use crate::catalog::{Item, kind_title};
use crate::grid::{Selection, group};
use crate::icons::Icons;
use crate::kits::KitItem;
use crate::session::{BagItem, Session};
use egui::{Color32, RichText, Ui};
use sas_parser::Game;
use sas_ui::TileStyle;
use sas_ui::tiles::{TileEntry, TileGrid, TileGroup};
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Default)]
pub struct BagTab {
    filter: Filter,
    /// Show the storage instead of the bag. Only Sacrifice has one.
    storage: bool,
    /// Places in the list of the game.
    selection: Selection,
    /// What was chosen when the fields below were filled.
    edited: Vec<BagItem>,
    count: u32,
    level: u32,
    /// Removing several things asks once more.
    asking: bool,
}

impl BagTab {
    pub fn forget(&mut self) {
        self.selection.clear();
        self.edited.clear();
        self.asking = false;
    }

    pub fn ui(&mut self, ui: &mut Ui, session: &mut Session, icons: &Icons, style: &TileStyle) {
        if let Some(reason) = session.why_not().filter(|_| session.bag.is_empty()) {
            center_text(ui, reason);
            return;
        }
        if session.game == Game::Sas2 {
            ui.horizontal(|ui| {
                let before = self.storage;
                ui.selectable_value(&mut self.storage, false, "Bag");
                ui.selectable_value(&mut self.storage, true, "Storage");
                if before != self.storage {
                    self.forget();
                }
            });
        } else {
            self.storage = false;
        }
        self.filter.ui(ui, session.game, &session.catalog.kinds());
        ui.add_space(4.0);
        let storage = self.storage;
        self.selection.keep(|slot| session.bag.iter().any(|item| item.slot == slot && item.stored == storage));
        egui::Panel::right("chosen in bag").exact_size(SIDE).show(ui, |ui| self.side(ui, session, icons));
        egui::CentralPanel::default().show(ui, |ui| {
            let (groups, places) = self.groups(session);
            if groups.is_empty() {
                center_text(ui, "Nothing here.");
            }
            self.selection.show(ui, TileGrid::new(style), &groups, |entry| {
                let (place, item) = places[&entry.id];
                item_tile(icons, item, place.count, place.level)
            });
        });
    }

    /// What is in the bag or storage, by slot. Only the main categories, because a bag has few things of every sort.
    fn groups<'a>(&self, session: &'a Session) -> (Vec<TileGroup>, HashMap<usize, (&'a BagItem, &'a Item)>) {
        let catalog = &session.catalog;
        let mut places = HashMap::new();
        let mut kinds: Vec<(&str, Vec<TileEntry>)> = Vec::new();
        for item in catalog.filter(&self.filter.search, self.filter.kind).into_iter().flat_map(|(_, items)| items).map(|i| &catalog.items[i]) {
            for place in session.bag.iter().filter(|place| place.name == item.name && place.stored == self.storage) {
                places.insert(place.slot, (place, item));
                let note = match place {
                    BagItem { worn: true, .. } => Some("equipped"),
                    BagItem { count: 0, .. } => Some("empty"),
                    _ => None,
                };
                let entry = TileEntry::new(place.slot, &item.title).note(note.map(|note| (note, Color32::GRAY)));
                let kind = kind_title(session.game, item.kind);
                match kinds.last_mut() {
                    Some((last, entries)) if *last == kind => entries.push(entry),
                    _ => kinds.push((kind, vec![entry])),
                }
            }
        }
        (kinds.into_iter().map(|(kind, entries)| group(kind, entries)).collect(), places)
    }

    fn side(&mut self, ui: &mut Ui, session: &mut Session, icons: &Icons) {
        let slots = self.selection.sorted();
        let places: Vec<BagItem> = session.bag.iter().filter(|place| slots.contains(&place.slot) && session.catalog.find(&place.name).is_some()).cloned().collect();
        let items: Vec<&Item> = places.iter().filter_map(|place| session.catalog.find(&place.name)).collect();
        if items.is_empty() {
            nothing_chosen(ui);
            return;
        }
        // The game can change them too, for example when a flask is drunk.
        if places != self.edited {
            let what = |place: &BagItem| (place.slot, place.name.clone());
            self.asking &= places.iter().map(what).eq(self.edited.iter().map(what));
            self.count = places[0].shown_count();
            self.level = places.iter().map(|place| place.level).max().unwrap_or(0);
            self.edited = places.clone();
        }
        header(ui, icons, &session.catalog, &items);
        ui.separator();

        let single = if let [place] = &places[..] { Some(place) } else { None };
        let why_no_amount = if single.is_some() { "Every copy has its own place in the bag" } else { "Choose a single item to change its amount" };
        amount_field(ui, &mut self.count, single.map_or(1, |place| place.most), why_no_amount);
        level_field(ui, &mut self.level, &items);
        let changes = self.changes(&places, &items);

        let removable = places.iter().filter(|place| !place.worn).count();
        let mut wish = None;
        if self.asking {
            ui.label(if removable == 1 { "Remove this for good?".to_string() } else { format!("Remove {removable} items for good?") });
            button_row::<2>(ui, |ui, index| match index {
                0 if wish_button(ui, session.why_not(), removable > 0, "Yes, remove") => wish = Some("take"),
                1 if ui.add(egui::Button::new(RichText::new("Cancel").size(15.0)).min_size(egui::vec2(0.0, 30.0))).clicked() => self.asking = false,
                _ => {}
            });
        } else {
            let mut remove = false;
            button_row::<2>(ui, |ui, index| match index {
                0 if wish_button(ui, session.why_not(), !changes.is_empty(), "Change") => wish = Some("change"),
                1 => remove = wish_button(ui, session.why_not(), removable > 0, "Remove"),
                _ => {}
            });
            // A single item can be given again. Several are easy to choose by mistake, and no two artifacts are the same.
            if remove && (places.len() > 1 || is_artifact(items[0])) {
                self.asking = true;
            } else if remove {
                wish = Some("take");
            }
        }
        why_off(ui, session.why_not());
        let kit = add_to_kit(ui, &session.kits, || places.iter().zip(&items).map(|(place, item)| KitItem { name: place.name.clone(), count: item.limit_count(place.count), level: place.level }).collect());
        if removable < places.len() {
            ui.label(if places.len() == 1 { "You have this equipped, so it can't be removed." } else { "What you have equipped can't be removed." });
        }
        if items.iter().any(|item| is_artifact(item)) {
            ui.label("Another tier also rolls new values for an artifact.");
        }
        details(ui, &items);
        if let Some((kit, items)) = kit {
            session.add_to_kit(kit, items);
        }
        match wish {
            Some("change") => session.ask("change", json!({ "items": changes })),
            Some(what) => {
                self.asking = false;
                let places: Vec<_> = places.iter().map(|place| json!({ "slot": place.slot, "name": place.name })).collect();
                session.ask(what, json!({ "items": places }));
            }
            None => {}
        }
    }

    /// What the user changed in the fields, for every chosen place and the item in it.
    fn changes(&self, places: &[BagItem], items: &[&Item]) -> Vec<Value> {
        let single = places.len() == 1;
        let highest = places.iter().map(|place| place.level).max().unwrap_or(0);
        // With several items the same level can still be a change for some of them.
        let same_level = self.level == highest && places.iter().all(|place| place.level == highest);
        let mut wishes = Vec::new();
        for (place, item) in places.iter().zip(items) {
            let mut wish = json!({ "slot": place.slot, "name": place.name });
            if single && self.count != place.shown_count() {
                wish["count"] = json!(self.count);
            }
            let level = item.limit_level(self.level);
            if !same_level && level != place.level {
                wish["level"] = json!(level);
            }
            if wish.as_object().is_some_and(|wish| wish.len() > 2) {
                wishes.push(wish);
            }
        }
        wishes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(count: u32, level: u32) -> BagTab {
        BagTab { count, level, ..Default::default() }
    }

    fn place(slot: usize, count: u32, level: u32) -> BagItem {
        BagItem { slot, name: "axe".into(), count, level, most: 99, ..Default::default() }
    }

    fn axe() -> Item {
        Item { name: "axe".into(), most: 99, last_level: 7, ..Default::default() }
    }

    #[test]
    fn only_what_changed_is_sent() {
        let changes = |tab: BagTab, place| tab.changes(&[place], &[&axe()]);
        assert!(changes(tab(5, 2), place(0, 5, 2)).is_empty());
        assert_eq!(changes(tab(6, 2), place(0, 5, 2)), [json!({ "slot": 0, "name": "axe", "count": 6 })]);
        assert_eq!(changes(tab(5, 3), place(0, 5, 2)), [json!({ "slot": 0, "name": "axe", "level": 3 })]);
    }

    #[test]
    fn amounts_outside_of_the_field_are_no_change() {
        for count in [0, 150] {
            let place = place(0, count, 0);
            assert!(tab(place.shown_count(), 0).changes(&[place], &[&axe()]).is_empty());
        }
    }

    #[test]
    fn several_items_only_change_their_level() {
        let (axe, key) = (axe(), Item { name: "key".into(), most: 1, ..Default::default() });
        let places = [place(0, 5, 2), place(1, 1, 0)];
        assert_eq!(tab(7, 2).changes(&places, &[&axe, &axe]), [json!({ "slot": 1, "name": "axe", "level": 2 })], "the first one has this level already");
        assert!(tab(7, 2).changes(&places, &[&axe, &key]).is_empty(), "a key has no levels");
        assert!(tab(7, 2).changes(&[place(0, 5, 2), place(1, 1, 2)], &[&axe, &axe]).is_empty());
    }
}
