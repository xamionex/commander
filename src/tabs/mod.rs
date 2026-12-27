//! One file per tab, and the parts that several tabs share.

pub mod bag;
pub mod effects;
pub mod items;
pub mod kits;
pub mod monsters;
pub mod travel;

use crate::catalog::{Catalog, Item, kind_title};
use crate::grid;
use crate::icons::Icons;
use crate::kits::{KitItem, Kits};
use egui::{RichText, Ui, vec2};
use sas_parser::Game;
use sas_ui::tiles::{Badge, Corner, Tile};

/// Width of the panel on the right that shows what is chosen.
const SIDE: f32 = 310.0;
const PICTURE: f32 = 72.0;
/// Space for the word before a field, so the fields stand below each other.
const WORD: f32 = 52.0;

/// Search box and category buttons above a grid of items.
#[derive(Default)]
pub struct Filter {
    search: String,
    kind: Option<i32>,
}

impl Filter {
    fn ui(&mut self, ui: &mut Ui, game: Game, kinds: &[i32]) {
        ui.horizontal_wrapped(|ui| {
            search_field(ui, &mut self.search);
            ui.selectable_value(&mut self.kind, None, "All");
            for &kind in kinds {
                ui.selectable_value(&mut self.kind, Some(kind), kind_title(game, kind));
            }
            ui.label(RichText::new("(?)").weak()).on_hover_text(grid::HELP);
        });
    }
}

fn search_field(ui: &mut Ui, search: &mut String) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(search).hint_text("Search").desired_width(180.0));
        if !search.is_empty() && ui.small_button("Clear").clicked() {
            search.clear();
        }
    });
}

fn heading(ui: &mut Ui, text: impl Into<String>) {
    ui.add_space(6.0);
    ui.label(RichText::new(text).strong().size(15.0));
}

/// Only artifacts go higher than any upgrade in the games. They have a tier instead of a level.
fn is_artifact(item: &Item) -> bool {
    item.last_level > 10
}

/// The picture of an item, with how many there are and their level.
fn item_tile(icons: &Icons, item: &Item, count: u32, level: u32) -> Tile {
    let count = (count > 1).then(|| Badge::new(Corner::TopRight, count.to_string()));
    let level_text = || if is_artifact(item) { format!("T{level}") } else { format!("+{level}") };
    let level = (level > 0).then(|| Badge::new(Corner::BottomRight, level_text()));
    Tile { badges: count.into_iter().chain(level).collect(), ..icons.tile(item.image) }
}

fn nothing_chosen(ui: &mut Ui) {
    ui.label("Choose one or more items.");
    ui.label(RichText::new(grid::HELP).weak());
}

/// Picture and name of the chosen items.
fn header(ui: &mut Ui, icons: &Icons, catalog: &Catalog, items: &[&Item]) {
    match items {
        [item] => picture_header(ui, Some(icons.tile(item.image)), &item.title, catalog.group_of(&item.name)),
        _ => picture_header(ui, None, &format!("{} items chosen", items.len()), ""),
    }
}

/// What is chosen, with a line below its name. The height is always the same, so the fields below never move.
fn picture_header(ui: &mut Ui, tile: Option<Tile>, title: &str, line: &str) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), PICTURE), egui::Sense::hover());
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Min)));
    if let Some(tile) = tile {
        let (rect, _) = ui.allocate_exact_size(vec2(PICTURE, PICTURE), egui::Sense::hover());
        if let Some(picture) = tile.picture {
            picture.paint_in(&ui, rect);
        } else if !tile.loading {
            let font = egui::FontId::proportional(PICTURE * 0.5);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "?", font, ui.visuals().weak_text_color());
        }
    }
    ui.vertical(|ui| {
        ui.label(RichText::new(title).strong().size(16.0));
        ui.label(RichText::new(line).weak());
    });
}

/// What the game writes about an item, or the names of all chosen ones. It takes the space that is left.
fn details(ui: &mut Ui, items: &[&Item]) {
    let text = match items {
        [item] => item.about.trim().to_string(),
        _ => {
            let mut titles: Vec<_> = items.iter().map(|item| item.title.as_str()).collect();
            titles.sort_by_cached_key(|title| title.to_lowercase());
            titles.join(", ")
        }
    };
    if !text.is_empty() {
        ui.separator();
        egui::ScrollArea::vertical().id_salt("details").auto_shrink([false, true]).show(ui, |ui| ui.label(text));
    }
}

/// Every copy of gear is a thing of its own, so an amount like 99 is only meant for items that stack.
/// Next to items that stack, gear comes once.
fn amount_is_for(items: &[&Item], item: &Item) -> bool {
    item.stacks || !items.iter().any(|item| item.stacks)
}

/// The highest amount for the chosen items.
fn most_of(items: &[&Item]) -> u32 {
    items.iter().filter(|item| amount_is_for(items, item)).map(|item| item.most).max().unwrap_or(1).max(1)
}

/// Returns whether the user changed the amount. An amount outside of the limits, like a big stack in storage, only looks different here.
fn amount_field(ui: &mut Ui, amount: &mut u32, most: u32, why_off: &str) -> bool {
    *amount = (*amount).clamp(1, most.max(1));
    let before = *amount;
    row(ui, "Amount", |ui| {
        ui.add_enabled_ui(most > 1, |ui| {
            ui.add(egui::DragValue::new(amount).range(1..=most.max(1)).speed(0.2)).on_disabled_hover_text(why_off);
            if ui.add_enabled(most >= 10, egui::Button::new("+10")).clicked() {
                // From the usual 1 this goes to round numbers.
                *amount = if *amount < 10 { 10 } else { (*amount + 10).min(most) };
            }
            if ui.button("Max").on_hover_text(most.to_string()).clicked() {
                *amount = most;
            }
        });
    });
    *amount != before
}

/// Returns whether the user changed the level.
fn level_field(ui: &mut Ui, level: &mut u32, items: &[&Item]) -> bool {
    let last = items.iter().map(|item| item.last_level).max().unwrap_or(0);
    let first = if let [item] = items { item.first_level } else { 0 };
    let word = if items.iter().all(|item| is_artifact(item)) { "Tier" } else { "Level" };
    // A slider without any room would have its knob in the middle.
    let range = first..=last.max(first + 1);
    *level = (*level).clamp(*range.start(), *range.end());
    let before = *level;
    row(ui, word, |ui| {
        let slider = ui.add_enabled(last > 0, egui::Slider::new(level, range)).on_disabled_hover_text("This has no levels");
        if items.len() > 1 {
            slider.on_hover_text("Each item stops at its own lowest and highest level");
        }
    });
    *level != before
}

fn row(ui: &mut Ui, word: &str, fields: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.scope(|ui| {
            ui.set_width(WORD);
            ui.label(word);
        });
        fields(ui);
    });
}

/// A button for a wish to the game. With a reason why it can't be done, the button is off and shows it.
fn wish_button(ui: &mut Ui, why_not: Option<&str>, enabled: bool, text: impl Into<String>) -> bool {
    let button = egui::Button::new(RichText::new(text).size(15.0)).min_size(vec2(0.0, 30.0));
    let button = ui.add_enabled(enabled && why_not.is_none(), button);
    match why_not {
        Some(reason) => button.on_disabled_hover_text(reason).clicked(),
        None => button.clicked(),
    }
}

/// A smaller one of these for rows in a list.
fn row_button(ui: &mut Ui, why_not: Option<&str>, text: &str) -> bool {
    ui.add_enabled(why_not.is_none(), egui::Button::new(text)).on_disabled_hover_text(why_not.unwrap_or_default()).clicked()
}

/// Buttons next to each other that share the width of the panel.
fn button_row<const N: usize>(ui: &mut Ui, mut button: impl FnMut(&mut Ui, usize)) {
    ui.add_space(4.0);
    ui.columns_const::<N, _>(|columns| {
        for (index, column) in columns.iter_mut().enumerate() {
            column.vertical_centered_justified(|ui| button(ui, index));
        }
    });
}

/// A menu to put the chosen items into a kit. Returns its place in the list, or none for a new kit, and the items.
fn add_to_kit(ui: &mut Ui, kits: &Kits, items: impl Fn() -> Vec<KitItem>) -> Option<(Option<usize>, Vec<KitItem>)> {
    let mut chosen = None;
    ui.menu_button("Add to kit", |ui| {
        for (index, kit) in kits.list.iter().enumerate() {
            if ui.button(&kit.name).clicked() {
                chosen = Some(Some(index));
            }
        }
        if ui.button("New kit").clicked() {
            chosen = Some(None);
        }
    });
    chosen.map(|kit| (kit, items()))
}

/// Next to the buttons, the reason why they are off.
fn why_off(ui: &mut Ui, why_not: Option<&str>) {
    if let Some(reason) = why_not {
        ui.label(RichText::new(reason).color(ui.visuals().warn_fg_color));
    }
}

fn center_text(ui: &mut Ui, text: &str) {
    ui.centered_and_justified(|ui| ui.label(RichText::new(text).weak()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gear_comes_once_next_to_items_that_stack() {
        let bomb = Item { stacks: true, most: 999, ..Default::default() };
        let sword = Item { most: 99, ..Default::default() };
        assert_eq!(most_of(&[&sword]), 99);
        assert_eq!(most_of(&[&sword, &bomb]), 999);
        assert!(amount_is_for(&[&sword], &sword));
        assert!(!amount_is_for(&[&sword, &bomb], &sword));
        assert!(amount_is_for(&[&sword, &bomb], &bomb));
    }
}
