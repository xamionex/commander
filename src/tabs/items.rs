//! Every item of the game, to choose some and give them to the player.

use super::{Filter, SIDE, add_to_kit, amount_field, amount_is_for, button_row, center_text, details, header, level_field, most_of, nothing_chosen, why_off, wish_button};
use crate::catalog::Item;
use crate::grid::{self, Section, Selection, Tile};
use crate::icons::Icons;
use crate::kits::KitItem;
use crate::session::Session;
use egui::Ui;
use sas_parser::Game;
use serde_json::json;

pub struct ItemsTab {
    filter: Filter,
    /// Positions in the catalog.
    selection: Selection,
    /// These stay when other items are chosen, even when they allow less.
    count: u32,
    level: u32,
    store: bool,
    /// Amount of the gear that is chosen now. It starts at 1 again for every other choice.
    gear: Vec<usize>,
    gear_count: u32,
}

impl Default for ItemsTab {
    fn default() -> Self {
        Self { filter: Filter::default(), selection: Selection::default(), count: 1, level: 0, store: false, gear: Vec::new(), gear_count: 1 }
    }
}

impl ItemsTab {
    /// The positions in the catalog mean other items now.
    pub fn forget(&mut self) {
        self.selection.clear();
    }

    pub fn ui(&mut self, ui: &mut Ui, session: &mut Session, icons: &Icons) {
        if session.catalog.items.is_empty() {
            center_text(ui, "Start the game with the mod to see its items here.");
            return;
        }
        self.filter.ui(ui, session.game, &session.catalog.kinds());
        ui.add_space(4.0);
        egui::Panel::right("chosen items").exact_size(SIDE).show(ui, |ui| self.side(ui, session, icons));
        egui::CentralPanel::default().show(ui, |ui| {
            let catalog = &session.catalog;
            let sections: Vec<_> = catalog
                .filter(&self.filter.search, self.filter.kind)
                .into_iter()
                .map(|(title, items)| {
                    let tile = |i: usize| Tile { title: &catalog.items[i].title, image: catalog.items[i].image, count: 0, badge: None, note: None };
                    Section { title: title.to_string(), tiles: items.into_iter().map(|i| (i, tile(i))).collect() }
                })
                .collect();
            if sections.is_empty() {
                center_text(ui, "Nothing found.");
            }
            grid::show(ui, &sections, icons, &mut self.selection);
        });
    }

    fn side(&mut self, ui: &mut Ui, session: &mut Session, icons: &Icons) {
        let chosen = self.selection.sorted();
        let items: Vec<&Item> = chosen.iter().filter_map(|&i| session.catalog.items.get(i)).collect();
        if chosen != self.gear {
            self.gear = chosen;
            self.gear_count = 1;
        }
        if items.is_empty() {
            nothing_chosen(ui);
            return;
        }
        header(ui, icons, &session.catalog, &items);
        ui.separator();

        let most = most_of(&items);
        let wanted = if items.iter().any(|item| item.stacks) { &mut self.count } else { &mut self.gear_count };
        let mut count = (*wanted).min(most);
        if amount_field(ui, &mut count, most, "You can only have one of this") {
            *wanted = count;
        }
        let (first, last) = limits(&items);
        let mut level = self.level.clamp(first, last);
        if level_field(ui, &mut level, &items) {
            self.level = level;
        }
        if session.game == Game::Sas2 {
            let storable = items.iter().any(|item| item.storable);
            ui.add_enabled(storable, egui::Checkbox::new(&mut self.store, "Put into storage")).on_disabled_hover_text("This can only be in your bag");
        }

        let mut give = false;
        let text = if items.len() == 1 { "Give".to_string() } else { format!("Give {} items", items.len()) };
        let only_once = items.iter().all(|item| item.most == 1 && session.owned(&item.name) != (0, 0));
        let why_not = session.why_not().or(only_once.then_some("You already have this, and there is only one"));
        button_row::<1>(ui, |ui, _| give = wish_button(ui, why_not, true, &text));
        why_off(ui, why_not);
        let wishes = || items.iter().map(|item| wish(item, if amount_is_for(&items, item) { count } else { 1 }, level)).collect::<Vec<_>>();
        let kit = add_to_kit(ui, &session.kits, wishes);
        if let [item] = items[..]
            && session.why_not().is_none()
        {
            let (bag, stored) = session.owned(&item.name);
            ui.label(if stored > 0 { format!("You have {bag}, and {stored} in storage.") } else { format!("You have {bag}.") });
        }
        if items.iter().any(|item| item.key) {
            ui.colored_label(ui.visuals().warn_fg_color, "Key item. Having it early can skip parts of the story.");
        }
        details(ui, &items);
        if give {
            let wishes = wishes();
            session.ask("give", json!({ "store": self.store, "items": wishes }));
        }
        if let Some((kit, wishes)) = kit {
            session.add_to_kit(kit, wishes);
        }
    }
}

/// The lowest and highest level that make sense for the slider.
fn limits(items: &[&Item]) -> (u32, u32) {
    let last = items.iter().map(|item| item.last_level).max().unwrap_or(0);
    (if let [item] = items { item.first_level.min(last) } else { 0 }, last)
}

fn wish(item: &Item, count: u32, level: u32) -> KitItem {
    KitItem { name: item.name.clone(), count: item.limit_count(count), level: item.limit_level(level) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wishes_stay_in_the_limits_of_the_item() {
        let item = Item { name: "axe".into(), most: 99, first_level: 2, last_level: 10, ..Default::default() };
        assert_eq!(wish(&item, 500, 0), KitItem { name: "axe".into(), count: 99, level: 2 });
        assert_eq!(wish(&item, 0, 40), KitItem { name: "axe".into(), count: 1, level: 10 });
        let key = Item { name: "key".into(), most: 1, ..Default::default() };
        assert_eq!(wish(&key, 5, 5), KitItem { name: "key".into(), count: 1, level: 0 });
    }

    #[test]
    fn several_items_share_one_slider() {
        let sword = Item { first_level: 3, last_level: 10, ..Default::default() };
        let artifact = Item { last_level: 40, ..Default::default() };
        assert_eq!(limits(&[&sword]), (3, 10));
        assert_eq!(limits(&[&sword, &artifact]), (0, 40));
        assert_eq!(limits(&[&Item::default()]), (0, 0));
    }
}
