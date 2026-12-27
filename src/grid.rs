//! A grid of item tiles that fills the width of the window and only scrolls up and down.
//! Clicking and selecting works like in the Save Editor, through `GridSel` from sas-ui.

use crate::icons::Icons;
use egui::{Align2, Color32, FontId, Rect, Sense, StrokeKind, Ui, pos2, vec2};
use sas_ui::grid::{GridSel, grid_scroll_source};
use std::collections::HashSet;

const TILE: egui::Vec2 = vec2(92.0, 100.0);
const ICON: f32 = 56.0;
const GAP: f32 = 6.0;
const HEADING: f32 = 30.0;
const TEXT_SIZE: f32 = 11.5;

pub const HELP: &str = "Click to choose an item.\n\
    Ctrl and click to choose more or take one out.\n\
    Shift and click to choose everything in between.\n\
    Shift and drag to draw a box around items.";

/// The chosen tiles. Keys are whatever the tab uses to find its items.
#[derive(Default)]
pub struct Selection {
    gesture: GridSel<usize>,
    last: Option<usize>,
    pub chosen: HashSet<usize>,
}

impl Selection {
    pub fn clear(&mut self) {
        self.chosen.clear();
        self.last = None;
        self.gesture.anchor = None;
        self.gesture.reset_gesture();
    }

    /// Chosen tiles in the order of their keys.
    pub fn sorted(&self) -> Vec<usize> {
        let mut keys: Vec<usize> = self.chosen.iter().copied().collect();
        keys.sort_unstable();
        keys
    }

    /// Forget tiles that are gone.
    pub fn keep(&mut self, exists: impl Fn(usize) -> bool) {
        self.chosen.retain(|&key| exists(key));
        self.last = self.last.filter(|&key| exists(key));
    }
}

pub struct Tile<'a> {
    pub title: &'a str,
    pub image: i32,
    /// Shown in the upper right corner when it is more than one.
    pub count: u32,
    /// Shown in the lower right corner of the picture.
    pub badge: Option<String>,
    /// A line on the tile, like "equipped".
    pub note: Option<&'a str>,
}

/// Heading and tiles below it.
pub struct Section<'a> {
    pub title: String,
    pub tiles: Vec<(usize, Tile<'a>)>,
}

pub fn show(ui: &mut Ui, sections: &[Section], icons: &Icons, selection: &mut Selection) {
    selection.gesture.begin(ui);
    selection.gesture.display_order.extend(sections.iter().flat_map(|section| section.tiles.iter().map(|(key, _)| *key)));
    egui::ScrollArea::vertical().scroll_source(grid_scroll_source(ui)).auto_shrink([false; 2]).show_viewport(ui, |ui, view| {
        let columns = columns(ui.available_width());
        let height: f32 = sections.iter().map(|section| section_height(section.tiles.len(), columns)).sum();
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let mut top = area.top();
        // Only what can be seen is drawn, because there are hundreds of items.
        let seen = (area.top() + view.top())..=(area.top() + view.bottom());
        for section in sections {
            let bottom = top + section_height(section.tiles.len(), columns);
            if bottom >= *seen.start() && top <= *seen.end() {
                draw_section(ui, section, icons, selection, pos2(area.left(), top), columns, &seen);
            }
            top = bottom;
        }
        selection.gesture.update_target();
        selection.gesture.paint(ui);
        selection.gesture.end(ui, &mut selection.chosen, &mut selection.last);
    });
}

fn columns(width: f32) -> usize {
    (((width + GAP) / (TILE.x + GAP)) as usize).max(1)
}

fn section_height(tiles: usize, columns: usize) -> f32 {
    HEADING + tiles.div_ceil(columns) as f32 * (TILE.y + GAP)
}

fn draw_section(ui: &Ui, section: &Section, icons: &Icons, selection: &mut Selection, corner: egui::Pos2, columns: usize, seen: &std::ops::RangeInclusive<f32>) {
    let heading = pos2(corner.x, corner.y + HEADING - 6.0);
    ui.painter().text(heading, Align2::LEFT_BOTTOM, format!("{} ({})", section.title, section.tiles.len()), FontId::proportional(14.0), ui.visuals().strong_text_color());
    for (position, (key, tile)) in section.tiles.iter().enumerate() {
        let (row, column) = (position / columns, position % columns);
        let min = pos2(corner.x + column as f32 * (TILE.x + GAP), corner.y + HEADING + row as f32 * (TILE.y + GAP));
        let rect = Rect::from_min_size(min, TILE);
        if rect.bottom() < *seen.start() || rect.top() > *seen.end() {
            continue;
        }
        let chosen = selection.chosen.contains(key) || selection.gesture.is_box_hit(key);
        draw_tile(ui, rect, *key, tile, icons, chosen);
        // The hidden part of a tile must not take clicks on what is above or below the grid.
        selection.gesture.cell(rect.intersect(ui.clip_rect()), *key);
    }
}

fn draw_tile(ui: &Ui, rect: Rect, key: usize, tile: &Tile, icons: &Icons, chosen: bool) {
    let response = ui.interact(rect, ui.id().with(("tile", key)), Sense::hover());
    let visuals = ui.visuals();
    let look = if response.hovered() { &visuals.widgets.hovered } else { &visuals.widgets.inactive };
    let (fill, stroke) = if chosen { (visuals.selection.bg_fill, visuals.selection.stroke) } else { (look.weak_bg_fill, look.bg_stroke) };
    ui.painter().rect(rect, 4.0, fill, stroke, StrokeKind::Inside);

    let picture = Rect::from_center_size(pos2(rect.center().x, rect.top() + 4.0 + ICON / 2.0), vec2(ICON, ICON));
    icons.paint(ui, picture, tile.image);
    let text = if chosen { visuals.strong_text_color() } else { look.text_color() };
    let galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(title_job(tile.title, text, TILE.x - 6.0)));
    let cut = galley.elided;
    ui.painter().galley(pos2(rect.center().x, picture.bottom() + 3.0), galley, text);

    if tile.count > 1 {
        badge(ui, pos2(rect.right() - 3.0, rect.top() + 3.0), Align2::RIGHT_TOP, &tile.count.to_string());
    }
    if let Some(text) = &tile.badge {
        badge(ui, pos2(rect.right() - 3.0, picture.bottom()), Align2::RIGHT_BOTTOM, text);
    }
    if let Some(note) = tile.note {
        badge(ui, pos2(rect.left() + 3.0, rect.top() + 3.0), Align2::LEFT_TOP, note);
    }
    if cut {
        response.on_hover_text(tile.title);
    }
}

/// Two centered lines. What doesn't fit ends in dots.
fn title_job(title: &str, color: Color32, width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::simple(title.to_string(), FontId::proportional(TEXT_SIZE), color, width);
    job.halign = egui::Align::Center;
    job.wrap.max_rows = 2;
    job
}

fn badge(ui: &Ui, corner: egui::Pos2, align: Align2, text: &str) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(TEXT_SIZE), Color32::WHITE);
    let rect = align.anchor_size(corner, galley.size() + vec2(6.0, 1.0));
    ui.painter().rect_filled(rect, 3.0, Color32::from_black_alpha(190));
    ui.painter().galley(rect.min + vec2(3.0, 0.5), galley, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_fill_the_width() {
        assert_eq!(columns(10.0), 1);
        assert_eq!(columns(TILE.x * 3.0 + GAP * 2.0), 3);
        assert_eq!(columns(TILE.x * 3.0 + GAP * 2.0 - 1.0), 2);
        assert_eq!(section_height(7, 3), HEADING + 3.0 * (TILE.y + GAP));
    }
}
