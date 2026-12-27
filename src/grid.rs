//! Choosing items in a grid. How the grid looks is the style that the user picked, which sas-ui draws.

use egui::Ui;
use sas_ui::grid::GridSel;
use sas_ui::tiles::{Tile, TileEntry, TileGrid, TileGroup, TileSelection};
use std::collections::HashSet;

pub const HELP: &str = "Click to choose an item.\n\
    Ctrl and click to choose more or take one out.\n\
    Shift and click to choose everything in between.\n\
    Shift and drag to draw a box around items.";

/// The chosen tiles. Keys are whatever the tab uses to find its items.
#[derive(Default)]
pub struct Selection {
    gesture: GridSel<usize>,
    last: Option<usize>,
    chosen: HashSet<usize>,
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

    /// Show a grid to choose from. `draw` is only asked for tiles that can be seen.
    pub fn show(&mut self, ui: &mut Ui, grid: TileGrid, groups: &[TileGroup], draw: impl FnMut(&TileEntry) -> Tile) {
        let selection = TileSelection { gsel: &mut self.gesture, selected: &mut self.last, selected_many: &mut self.chosen };
        grid.show(ui, groups, selection, draw);
    }
}

/// A category with the number of its tiles in the title.
pub fn group(title: &str, entries: Vec<TileEntry>) -> TileGroup {
    TileGroup::new(format!("{title} ({})", entries.len()), entries)
}
