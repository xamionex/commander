//! Spots that the user saved to jump back to them, and the places of the game to travel to.

use super::{center_text, heading, row_button, search_field, why_off, wish_button};
use crate::session::Session;
use crate::world::{Place, Spot, spot_areas};
use egui::{Align, Layout, RichText, Ui};
use sas_parser::Game;
use serde_json::{Value, json};

#[derive(Default)]
pub struct TravelTab {
    search: String,
    /// The spot that is only deleted after a second click.
    asking: Option<usize>,
}

impl TravelTab {
    /// Returns whether the saved spots changed.
    pub fn ui(&mut self, ui: &mut Ui, session: &mut Session, spots: &mut Vec<Spot>) -> bool {
        let mut wish = None;
        let mut changed = false;
        egui::Panel::left("spots").exact_size(ui.available_width() / 2.0).show(ui, |ui| changed = self.spots(ui, session, spots, &mut wish));
        // The same margins as on the left, so both start at the same height.
        egui::CentralPanel::default().frame(egui::Frame::side_top_panel(ui.style())).show(ui, |ui| self.places(ui, session, &mut wish));
        if let Some((what, details)) = wish {
            session.ask(what, details);
        }
        changed
    }

    fn spots(&mut self, ui: &mut Ui, session: &Session, spots: &mut Vec<Spot>, wish: &mut Option<(&str, Value)>) -> bool {
        heading(ui, "Your spots");
        ui.horizontal(|ui| {
            if wish_button(ui, session.why_not(), true, "Save this spot") {
                *wish = Some(("where", json!({})));
            }
            why_off(ui, session.why_no_travel());
        });
        ui.label(RichText::new("Saves where you stand, so you can jump back to it later. You still wake up at your last sanctuary or checkpoint after dying.").weak());
        ui.add_space(4.0);
        let mut changed = false;
        let mut delete = None;
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            for (area, title) in spot_areas(spots, &session.state.area) {
                let elsewhere = (area != session.state.area).then(|| format!("This spot is in {title}. Go there first"));
                if !title.is_empty() {
                    ui.label(RichText::new(&title).strong());
                }
                for (index, spot) in spots.iter_mut().enumerate().filter(|(_, spot)| spot.area == area) {
                    let row = |ui: &mut Ui| {
                        if self.asking == Some(index) {
                            if ui.button("Cancel").clicked() {
                                self.asking = None;
                            }
                            if ui.button("Yes, delete").clicked() {
                                delete = Some(index);
                            }
                        } else {
                            if ui.button("Delete").clicked() {
                                self.asking = Some(index);
                            }
                            if row_button(ui, session.why_no_travel().or(elsewhere.as_deref()), "Jump") {
                                *wish = Some(("jump", json!({ "area": spot.area, "x": spot.x, "y": spot.y })));
                            }
                        }
                        let name = egui::TextEdit::singleline(&mut spot.title).hint_text("Name").char_limit(60).desired_width(f32::INFINITY);
                        changed |= ui.add(name).changed();
                    };
                    ui.horizontal(|ui| ui.with_layout(Layout::right_to_left(Align::Center), row));
                }
                ui.add_space(6.0);
            }
        });
        if let Some(index) = delete {
            spots.remove(index);
            self.asking = None;
            changed = true;
        }
        changed
    }

    fn places(&mut self, ui: &mut Ui, session: &Session, wish: &mut Option<(&str, Value)>) {
        heading(ui, if session.game == Game::Sas1 { "Sanctuaries and shrines" } else { "Checkpoints in this area" });
        if session.places().is_empty() {
            center_text(ui, session.why_not().unwrap_or("There are none here."));
            return;
        }
        search_field(ui, &mut self.search);
        ui.label(RichText::new("Works like the travel menu of the game: you wake up at the new place from then on.").weak());
        ui.add_space(4.0);
        let search = self.search.trim().to_lowercase();
        let found: Vec<&Place> = session.places().iter().filter(|place| place.title.to_lowercase().contains(&search) || place.kind.to_lowercase().contains(&search)).collect();
        if found.is_empty() {
            center_text(ui, "Nothing found.");
        }
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            egui::Grid::new("places").num_columns(4).striped(true).spacing([10.0, 6.0]).show(ui, |ui| {
                for place in found {
                    if row_button(ui, session.why_no_travel(), "Travel") {
                        *wish = Some(("travel", json!({ "place": place.id })));
                    }
                    ui.label(&place.title);
                    ui.label(RichText::new(&place.kind).weak());
                    ui.label(RichText::new(if place.known { "" } else { "not visited yet" }).weak());
                    ui.end_row();
                }
            });
        });
    }
}
