//! The item pictures from the files of the game, and the ones that Resalinated adds.

use egui::{Rect, TextureHandle, pos2};
use sas_parser::Game;
use sas_parser::xnb_loader::load_texture_from_path;
use sas_ui::tiles::{Picture, Tile};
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
            let sheet = game_files(&folder).join("Content/gfx/items.xnb");
            let sheet = Sheet::load(&ctx, "items", load_texture_from_path(&sheet.to_string_lossy()));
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

    /// A tile with this picture.
    pub fn tile(&self, image: i32) -> Tile {
        let picture = self.find(image).map(|(sheet, part)| Picture::cell(sheet.texture.id(), part));
        Tile { loading: self.loading.is_some(), ..Tile::new(picture) }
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

/// The folder with the files of the game. On macOS that is inside the app that lies in the game folder.
pub fn game_files(folder: &Path) -> PathBuf {
    let has_files = |folder: &Path| folder.join("Content/gfx").is_dir();
    if has_files(folder) {
        return folder.to_path_buf();
    }
    let inside_apps = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path().join("Contents/Resources"));
    inside_apps.into_iter().find(|folder| has_files(folder)).unwrap_or_else(|| folder.to_path_buf())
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
