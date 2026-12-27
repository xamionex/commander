//! Effects that help or harm the player for a while.

use super::{center_text, heading, row_button, why_off};
use crate::session::Session;
use crate::world::{Effect, time_text};
use egui::{RichText, Ui};
use serde_json::{Value, json};

/// Times to choose with one click, in seconds.
const TIMES: [(u32, &str); 4] = [(30, "30 s"), (60, "1 min"), (600, "10 min"), (3600, "1 hour")];
/// Ways to keep an effect without a time, as the mod calls them.
const KEEP: [(&str, &str, &str); 2] = [
    ("death", "Until death", "Stays until you die, quit to the menu or clear it. It comes back when something else ends it, like resting."),
    ("persistent", "Persistent", "Stays with this character until you clear it, also after dying and loading, and without Commander open."),
];
/// Space for the seconds that are left or how an effect is kept, so nothing moves while they count down.
const TIME: f32 = 76.0;
/// Space for the name, so the good and the bad effects line up.
const NAME: f32 = 140.0;

pub struct EffectsTab {
    seconds: u32,
    /// One of KEEP, or empty to use the seconds.
    keep: &'static str,
}

impl Default for EffectsTab {
    fn default() -> Self {
        Self { seconds: 60, keep: "" }
    }
}

impl EffectsTab {
    pub fn ui(&mut self, ui: &mut Ui, session: &mut Session) {
        if session.effects.is_empty() {
            center_text(ui, "Start the game with the mod to see its effects here.");
            return;
        }
        let mut wish: Option<(&str, Value)> = None;
        ui.horizontal(|ui| {
            ui.label("Seconds");
            let time = ui.add(egui::DragValue::new(&mut self.seconds).range(1..=session.most_seconds));
            if time.changed() || time.gained_focus() {
                self.keep = "";
            }
            for (seconds, text) in TIMES.into_iter().filter(|(seconds, _)| *seconds <= session.most_seconds) {
                if ui.selectable_label(self.keep.is_empty() && self.seconds == seconds, text).clicked() {
                    self.seconds = seconds;
                    self.keep = "";
                }
            }
            for (keep, text, about) in KEEP {
                if ui.selectable_label(self.keep == keep, text).on_hover_text(about).clicked() {
                    self.keep = keep;
                }
            }
            ui.separator();
            if row_button(ui, session.why_not(), "Clear bad effects") {
                wish = Some(("clear", json!({ "bad": true })));
            }
            if row_button(ui, session.why_not(), "Clear all effects") {
                wish = Some(("clear", json!({})));
            }
            why_off(ui, session.why_not());
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            for (title, bad) in [("Good", false), ("Bad", true)] {
                heading(ui, title);
                egui::Grid::new(title).num_columns(5).striped(true).spacing([10.0, 6.0]).show(ui, |ui| {
                    for effect in session.effects.iter().filter(|effect| effect.bad == bad) {
                        if let Some(new) = self.row(ui, session, effect) {
                            wish = Some(new);
                        }
                        ui.end_row();
                    }
                });
            }
        });
        if let Some((what, details)) = wish {
            session.ask(what, details);
        }
    }

    fn row(&self, ui: &mut Ui, session: &Session, effect: &Effect) -> Option<(&'static str, Value)> {
        let left = session.active.get(&effect.id);
        let mut wish = None;
        if row_button(ui, session.why_not(), "Give") {
            wish = Some(("effect", json!({ "effect": effect.id, "seconds": self.seconds, "keep": self.keep })));
        }
        if row_button(ui, session.why_not().or(left.is_none().then_some("You don't have this effect")), "Clear") {
            wish = Some(("clear", json!({ "effect": effect.id })));
        }
        let time = left.map_or(String::new(), |active| match KEEP.iter().find(|(keep, ..)| *keep == active.keep) {
            Some((_, text, _)) => text.to_lowercase(),
            None if effect.endless => "on".to_string(),
            None => time_text(active.seconds),
        });
        for (width, text) in [(TIME, &time), (NAME, &effect.title)] {
            ui.scope(|ui| {
                ui.set_width(width);
                ui.label(RichText::new(text).strong());
            });
        }
        ui.label(&effect.about);
        wish
    }
}
