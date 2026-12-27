//! Pictures of monsters. The games only have their parts, so they are put together here.

use crate::icons::game_files;
use crate::world::Monster;
use egui::{ColorImage, Context, TextureFilter, TextureHandle, TextureOptions};
use image::RgbaImage;
use sas_parser::Game;
use sas_parser::sas1::sprite::{SpriteRenderer, load_char_def, load_sheets};
use sas_parser::sprite::assemble_monster_sprite;
use sas_parser::subflags::SubFlagDefCatalog;
use sas_parser::xtexture::XTextureMeta;
use sas_ui::tiles::{Picture, Tile};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

/// The longest side of a picture. Some bosses are ten times as large.
const LONGEST: u32 = 256;

/// Names of the character file and of the texture. Monsters with the same ones look the same.
type Look = (String, String);

enum State {
    Loading,
    /// Nothing when the files of the game don't have what is needed.
    Done(Option<TextureHandle>),
}

/// Every picture takes a few hundredths of a second, so they are made in the background when they are needed for the first time.
#[derive(Default)]
pub struct MonsterPictures {
    pictures: HashMap<Look, State>,
    wishes: Option<Sender<Look>>,
    made: Option<Receiver<(Look, Option<TextureHandle>)>>,
}

impl MonsterPictures {
    pub fn load(game: Game, folder: &Path, ctx: &Context) -> Self {
        let (wishes, wished) = channel::<Look>();
        let (sender, made) = channel();
        let (folder, ctx) = (folder.to_path_buf(), ctx.clone());
        std::thread::spawn(move || {
            let mut loaded = None;
            // This ends when the app opens another game.
            for look in wished {
                let mut assemble = || loaded.get_or_insert_with(|| Parts::load(game, &game_files(&folder))).assemble(&look);
                // A broken file, for example of a mod, must not take the pictures of all other monsters with it.
                let image = catch_unwind(AssertUnwindSafe(&mut assemble)).ok().flatten();
                let texture = image.map(|image| upload(&ctx, &look, image));
                if sender.send((look, texture)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Self { pictures: HashMap::new(), wishes: Some(wishes), made: Some(made) }
    }

    pub fn update(&mut self) {
        for (look, texture) in self.made.iter().flat_map(|made| made.try_iter()) {
            self.pictures.insert(look, State::Done(texture));
        }
    }

    /// The tile of a monster. The name is in the tooltip, because the titles are not unique.
    pub fn tile(&mut self, monster: &Monster) -> Tile {
        let look = (monster.def.clone(), monster.texture.clone());
        let state = self.pictures.entry(look).or_insert_with_key(|look| match &self.wishes {
            Some(wishes) if wishes.send(look.clone()).is_ok() => State::Loading,
            _ => State::Done(None),
        });
        let picture = if let State::Done(texture) = state { texture.as_ref().map(Picture::whole) } else { None };
        Tile { loading: matches!(state, State::Loading), hover: monster.name.clone(), ..Tile::new(picture) }
    }
}

/// What the files of a game say about the parts of its monsters.
enum Parts {
    Sas1 { files: PathBuf, renderer: Box<SpriteRenderer> },
    Sas2 { files: PathBuf, cells: HashMap<String, XTextureMeta> },
    Unreadable,
}

impl Parts {
    fn load(game: Game, files: &Path) -> Self {
        match game {
            Game::Sas1 => match load_sheets(files) {
                Ok(sheets) => Self::Sas1 { files: files.into(), renderer: Box::new(SpriteRenderer::new(files, sheets)) },
                Err(_) => Self::Unreadable,
            },
            Game::Sas2 => {
                let gfx = files.join("Content/gfx");
                let flags = SubFlagDefCatalog::load_from_path(&gfx.join("flagdefs.zfd"));
                match flags.and_then(|flags| XTextureMeta::load_all_from_master_path(&gfx.join("master.zcm"), &flags)) {
                    Ok(cells) => Self::Sas2 { files: files.into(), cells },
                    Err(_) => Self::Unreadable,
                }
            }
        }
    }

    fn assemble(&mut self, (def, texture): &Look) -> Option<RgbaImage> {
        match self {
            Self::Sas1 { files, renderer } => {
                // Without a name it is the texture that belongs to the character.
                let own = Some(texture.as_str()).filter(|texture| !texture.is_empty());
                let image = load_char_def(files, def, true).ok().and_then(|def| renderer.monster_preview(&def, own, 1.0));
                let image = image.or_else(|| renderer.sheet_cell_preview(own?, 1.0));
                renderer.forget_images();
                image
            }
            Self::Sas2 { files, cells } => assemble_monster_sprite(files, def, texture, cells.get(texture)),
            Self::Unreadable => None,
        }
    }
}

fn upload(ctx: &Context, (def, texture): &Look, mut image: RgbaImage) -> TextureHandle {
    // Colors count as much as they can be seen, or the empty space around a monster would give it a dark edge.
    for pixel in image.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        pixel.0 = [r, g, b, 255].map(|part| (u16::from(part) * u16::from(a) / 255) as u8);
    }
    let longest = image.width().max(image.height());
    if longest > LONGEST {
        let size = |side: u32| (side * LONGEST / longest).max(1);
        image = image::imageops::thumbnail(&image, size(image.width()), size(image.height()));
    }
    let colors = ColorImage::from_rgba_premultiplied([image.width() as usize, image.height() as usize], image.as_raw());
    // Many tiles are much smaller than the picture. Without smaller copies of it they would look grainy.
    let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
    ctx.load_texture(format!("monster {def} {texture}"), colors, options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_monsters_shrink_and_small_ones_stay_as_they_are() {
        let ctx = Context::default();
        let look = (String::new(), String::new());
        let size = |width, height| upload(&ctx, &look, RgbaImage::new(width, height)).size();
        assert_eq!(size(1024, 512), [256, 128]);
        assert_eq!(size(2000, 3), [256, 1]);
        assert_eq!(size(40, 256), [40, 256]);
    }

    #[test]
    fn a_monster_without_files_has_no_picture() {
        let ctx = Context::default();
        let mut pictures = MonsterPictures::load(Game::Sas1, Path::new("/nowhere"), &ctx);
        let monster = Monster { name: "crow".into(), def: "crow".into(), ..Default::default() };
        assert!(pictures.tile(&monster).loading);
        while pictures.tile(&monster).loading {
            std::thread::yield_now();
            pictures.update();
        }
        assert!(pictures.tile(&monster).picture.is_none());
        assert!(!MonsterPictures::default().tile(&monster).loading, "without a game nothing is ever made");
    }
}
