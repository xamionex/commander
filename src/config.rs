//! Settings of the app itself.

use crate::world::Spot;
use sas_parser::Game;
use sas_ui::{Theme, TileStyles};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub sas1_folder: Option<PathBuf>,
    pub sas2_folder: Option<PathBuf>,
    /// The game that was open last.
    pub sas1_open: bool,
    /// Saved spots to jump to.
    pub sas1_spots: Vec<Spot>,
    pub sas2_spots: Vec<Spot>,
    pub theme: Option<Theme>,
    /// How the tiles of items and monsters look.
    pub style: TileStyles,
    /// Whether to ask GitHub for a newer Commander at every start. Nothing until the user has answered.
    pub check_updates: Option<bool>,
    /// Whether to install a newer version without asking again. None until the user has answered.
    pub install_updates: Option<bool>,
    /// The version whose changelog the user has seen. "0" for users who come from a version without a changelog.
    pub last_version: Option<String>,
    /// Where all of this is saved.
    #[serde(skip)]
    file: Option<PathBuf>,
}

pub fn folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("COMMANDER_CONFIG_DIR") {
        return Some(folder.into());
    }
    dirs::config_dir().map(|dir| dir.join("commander"))
}

impl Config {
    /// The settings in a folder, and what to tell the user when they can't be read.
    pub fn load(folder: Option<PathBuf>) -> (Self, Option<String>) {
        let Some(folder) = folder else {
            return (Self::default(), Some("There is no folder for settings, so they are not saved.".to_string()));
        };
        let loaded = load_json::<Self>(folder.join("config.json"));
        let seen = if loaded.content.is_some() { "0" } else { env!("CARGO_PKG_VERSION") };
        let mut config = loaded.content.unwrap_or_default();
        config.last_version.get_or_insert_with(|| seen.to_string());
        config.file = loaded.file;
        (config, loaded.problem)
    }

    /// Without a file nothing happens. The user was told so at the start.
    pub fn save(&self) -> Result<(), String> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        write_file(file, &text)
    }

    pub fn game_folder(&self, game: Game) -> Option<&PathBuf> {
        match game {
            Game::Sas1 => self.sas1_folder.as_ref(),
            Game::Sas2 => self.sas2_folder.as_ref(),
        }
    }

    pub fn set_game_folder(&mut self, game: Game, folder: PathBuf) {
        match game {
            Game::Sas1 => self.sas1_folder = Some(folder),
            Game::Sas2 => self.sas2_folder = Some(folder),
        }
    }

    pub fn spots(&mut self, game: Game) -> &mut Vec<Spot> {
        match game {
            Game::Sas1 => &mut self.sas1_spots,
            Game::Sas2 => &mut self.sas2_spots,
        }
    }
}

/// Makes sure that only one Commander uses a folder, because two would overwrite each other's kits and spots.
/// This lasts until the file is dropped or the program ends.
pub fn lock(folder: &Path) -> Result<File, TryLockError> {
    let file = fs::create_dir_all(folder).and_then(|()| File::create(folder.join("lock"))).map_err(TryLockError::Error)?;
    file.try_lock()?;
    Ok(file)
}

/// What was in a JSON file with things of the user.
pub struct Loaded<T> {
    /// Nothing when there is no file, or when it can't be read.
    pub content: Option<T>,
    /// Where to save it. Nothing when a file that can't be read is still there, so it is never overwritten.
    pub file: Option<PathBuf>,
    /// What to tell the user.
    pub problem: Option<String>,
}

/// A file that can't be read is moved aside, so nothing in it is lost.
pub fn load_json<T: DeserializeOwned>(file: PathBuf) -> Loaded<T> {
    let stays = |file: &Path, error: String| Loaded { content: None, file: None, problem: Some(format!("Could not read {}: {error}. It stays as it is, so nothing new is saved there until this is fixed.", file.display())) };
    let data = match fs::read(&file) {
        Ok(data) => data,
        Err(error) if error.kind() == ErrorKind::NotFound => return Loaded { content: None, file: Some(file), problem: None },
        Err(error) => return stays(&file, error.to_string()),
    };
    // Some editors put this mark in front of the text.
    let text = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&data);
    let error = match serde_json::from_slice(text) {
        Ok(content) => return Loaded { content: Some(content), file: Some(file), problem: None },
        Err(error) => error.to_string(),
    };
    let aside = damaged_name(&file);
    if fs::rename(&file, &aside).is_err() {
        return stays(&file, error);
    }
    let problem = format!("Could not read {}: {error}. It was moved to {}.", file.display(), aside.display());
    Loaded { content: None, file: Some(file), problem: Some(problem) }
}

/// A free name in the same folder, like "kits damaged.json" or "kits damaged 2.json".
fn damaged_name(file: &Path) -> PathBuf {
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    let mut path = file.with_file_name(format!("{name} damaged.json"));
    let mut number = 1;
    while path.exists() {
        number += 1;
        path = file.with_file_name(format!("{name} damaged {number}.json"));
    }
    path
}

/// Write through a second file, so a crash or a power cut never leaves half a file behind.
pub fn write_file(path: &Path, text: &str) -> Result<(), String> {
    let part = path.with_extension("part");
    let write = || {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = File::create(&part)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&part, path)
    };
    write().map_err(|e| format!("Could not write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("commander-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn settings_come_back() {
        let folder = test_folder("settings");
        let (mut config, problem) = Config::load(Some(folder.clone()));
        assert!(problem.is_none());
        assert_eq!(config.last_version.as_deref(), Some(env!("CARGO_PKG_VERSION")), "a new user doesn't see the changelog");
        config.sas2_spots.push(Spot { title: "Shore".into(), ..Default::default() });
        config.last_version = None;
        config.save().unwrap();
        // What an editor for Windows makes of it.
        let text = fs::read(folder.join("config.json")).unwrap();
        fs::write(folder.join("config.json"), [b"\xEF\xBB\xBF", &text[..]].concat()).unwrap();
        let (config, problem) = Config::load(Some(folder.clone()));
        assert!(problem.is_none());
        assert_eq!(config.sas2_spots[0].title, "Shore");
        assert_eq!(config.last_version.as_deref(), Some("0"));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn damaged_files_are_never_overwritten() {
        let folder = test_folder("damaged");
        for (text, kept) in [(&b"{\"sas1_open\": tru"[..], "config damaged.json"), (b"\xFF\xFE{\0}\0", "config damaged 2.json")] {
            fs::write(folder.join("config.json"), text).unwrap();
            let (config, problem) = Config::load(Some(folder.clone()));
            assert!(problem.unwrap().contains(kept));
            config.save().unwrap();
            assert_eq!(fs::read(folder.join(kept)).unwrap(), text);
        }
        // Something that can't be read or moved, here a folder with that name.
        fs::remove_file(folder.join("config.json")).unwrap();
        fs::create_dir(folder.join("config.json")).unwrap();
        let (config, problem) = Config::load(Some(folder.clone()));
        assert!(problem.is_some());
        config.save().unwrap();
        assert!(folder.join("config.json").is_dir());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_one_commander_uses_a_folder() {
        let folder = test_folder("lock");
        let first = lock(&folder).unwrap();
        assert!(matches!(lock(&folder), Err(TryLockError::WouldBlock)));
        drop(first);
        assert!(lock(&folder).is_ok());
        fs::remove_dir_all(folder).unwrap();
    }
}
