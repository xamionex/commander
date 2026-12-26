//! The item pictures from the files of the game, and the ones that Resalinated adds.

use egui::{Color32, Rect, TextureHandle, pos2};
use sas_parser::Game;
use sas_parser::xnb_loader::load_texture_from_path;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

/// Both games use square pictures of this size.
const TILE: u32 = 128;
const COLUMNS: u32 = 32;

struct Sheet {
    texture: TextureHandle,
    width: u32,
    height: u32,
}

impl Sheet {
    fn load(ctx: &egui::Context, name: &str, image: Result<image::RgbaImage, String>) -> Option<Self> {
        let image = image.ok()?;
        let (width, height) = image.dimensions();
        let colors = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], image.as_raw());
        Some(Self { texture: ctx.load_texture(name, colors, egui::TextureOptions::LINEAR), width, height })
    }

    fn part(&self, (x, y): (u32, u32)) -> Option<Rect> {
        if x + TILE > self.width || y + TILE > self.height {
            return None;
        }
        let at = |x: u32, y: u32| pos2(x as f32 / self.width as f32, y as f32 / self.height as f32);
        Some(Rect::from_min_max(at(x, y), at(x + TILE, y + TILE)))
    }
}

/// Sheets are large, so they load in the background and pictures appear a moment later.
#[derive(Default)]
pub struct Icons {
    game: Option<Game>,
    sheet: Option<Sheet>,
    /// Pictures of items that Resalinated added.
    modded: Option<Sheet>,
    loading: Option<Receiver<(Option<Sheet>, Option<Sheet>)>>,
}

impl Icons {
    pub fn load(game: Game, folder: &Path, ctx: &egui::Context) -> Self {
        let (sender, loading) = channel();
        let (folder, ctx) = (folder.to_path_buf(), ctx.clone());
        std::thread::spawn(move || {
            let sheet = Sheet::load(&ctx, "items", load_texture_from_path(&sheet_file(&folder).to_string_lossy()));
            let modded = Sheet::load(&ctx, "modded items", image::open(modded_file(game, &folder)).map(|image| image.to_rgba8()).map_err(|e| e.to_string()));
            let _ = sender.send((sheet, modded));
            ctx.request_repaint();
        });
        Self { game: Some(game), loading: Some(loading), ..Default::default() }
    }

    pub fn update(&mut self) {
        if let Some(sheets) = self.loading.as_ref().and_then(|loading| loading.try_recv().ok()) {
            (self.sheet, self.modded) = sheets;
            self.loading = None;
        }
    }

    /// Draw a picture, or a question mark when there is none.
    pub fn paint(&self, ui: &egui::Ui, rect: Rect, image: i32) {
        match self.find(image) {
            Some((sheet, part)) => {
                ui.painter().image(sheet.texture.id(), rect, part, Color32::WHITE);
            }
            None if self.loading.is_some() => {}
            None => {
                let font = egui::FontId::proportional(rect.height() * 0.5);
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "?", font, ui.visuals().weak_text_color());
            }
        }
    }

    fn find(&self, image: i32) -> Option<(&Sheet, Rect)> {
        let (sheet, image) = (self.sheet.as_ref()?, u32::try_from(image).ok()?);
        let game = self.game?;
        let room = capacity(game, sheet.width, sheet.height);
        if image < room {
            return sheet.part(place(game, image)).map(|part| (sheet, part));
        }
        let (modded, index) = (self.modded.as_ref()?, image - room);
        modded.part((index % COLUMNS * TILE, index / COLUMNS * TILE)).map(|part| (modded, part))
    }
}

/// Left upper corner of a picture in the sheet of the game.
fn place(game: Game, image: u32) -> (u32, u32) {
    match game {
        Game::Sas2 => (image % COLUMNS * TILE, image / COLUMNS * TILE),
        // Blocks of 512 pictures next to each other, each 16 wide.
        Game::Sas1 => ((image % 512 % 16) * TILE + (image / 512) * 16 * TILE, (image % 512 / 16) * TILE),
    }
}

/// How many pictures the sheet of the game has. Resalinated counts on from there.
fn capacity(game: Game, width: u32, height: u32) -> u32 {
    match game {
        Game::Sas2 => height / TILE * COLUMNS,
        Game::Sas1 => width.div_ceil(16 * TILE) * (height / TILE) * 16,
    }
}

fn sheet_file(folder: &Path) -> PathBuf {
    let sheet = Path::new("Content/gfx/items.xnb");
    // On macOS the files are inside the app that lies in the game folder.
    let inside_app = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path().join("Contents/Resources").join(sheet)).find(|path| path.is_file());
    let direct = folder.join(sheet);
    if direct.is_file() { direct } else { inside_app.unwrap_or(direct) }
}

fn modded_file(game: Game, folder: &Path) -> PathBuf {
    let plugin = match game {
        Game::Sas1 => "amione.SaS1Resalter",
        Game::Sas2 => "amione.SaS2Resalter",
    };
    folder.join("BepInEx/config").join(plugin).join("textures/custom_items.png")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_found_in_both_layouts() {
        assert_eq!(place(Game::Sas2, 33), (128, 128));
        assert_eq!(place(Game::Sas1, 17), (128, 128));
        assert_eq!(place(Game::Sas1, 512), (2048, 0));
        assert_eq!(capacity(Game::Sas2, 4096, 4096), 1024);
        assert_eq!(capacity(Game::Sas1, 4096, 4096), 1024);
    }
}
