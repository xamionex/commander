//! Kits are lists of items that are given together. The mod reads them from the game folder, so their keys work without the app.

use crate::catalog::{Catalog, Item};
use crate::config::write_file;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const NO_KEY: &str = "";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KitItem {
    pub name: String,
    pub count: u32,
    pub level: u32,
}

/// The game takes this as it is, like a wish to give items.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kit {
    pub name: String,
    /// The key that gives the kit in the game, by its name in the game. Empty for none.
    pub key: String,
    pub store: bool,
    pub items: Vec<KitItem>,
}

impl Kit {
    /// Add items. Ones that are already in the kit get the new amount and level.
    pub fn add(&mut self, items: Vec<KitItem>) {
        for item in items {
            match self.items.iter_mut().find(|old| old.name == item.name) {
                Some(old) => *old = item,
                None => self.items.push(item),
            }
        }
    }

    /// Whether the player gets things that can skip parts of the story.
    pub fn has_key_items(&self, catalog: &Catalog) -> bool {
        self.items.iter().filter_map(|item| catalog.find(&item.name)).any(|item: &Item| item.key)
    }
}

#[derive(Default)]
pub struct Kits {
    pub list: Vec<Kit>,
    file: Option<PathBuf>,
}

#[derive(Serialize, Deserialize)]
struct File<K> {
    kits: K,
}

impl Kits {
    /// Kits of the game with this mod folder. A file that can't be read is put aside, so nothing in it is lost.
    pub fn load(mod_folder: &Path) -> (Self, Option<String>) {
        let file = mod_folder.join("kits.json");
        let empty = Self { list: Vec::new(), file: Some(file.clone()) };
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return (empty, None),
            Err(error) => return (empty, Some(format!("Could not read {}: {error}", file.display()))),
        };
        match serde_json::from_str::<File<Vec<Kit>>>(&text) {
            Ok(File { kits }) => (Self { list: kits, file: Some(file) }, None),
            Err(error) => {
                let aside = mod_folder.join("kits damaged.json");
                let moved = std::fs::rename(&file, &aside).is_ok();
                let place = if moved { format!(" It was moved to {}.", aside.display()) } else { String::new() };
                (empty, Some(format!("Could not read your kits: {error}.{place}")))
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let file = self.file.as_ref().ok_or("There is no game folder to save the kits in")?;
        let text = serde_json::to_string_pretty(&File { kits: &self.list }).map_err(|e| e.to_string())?;
        write_file(file, &text)
    }

    /// A new kit at the end of the list. Returns its place.
    pub fn create(&mut self) -> usize {
        let name = (1..).map(|n| format!("Kit {n}")).find(|name| self.list.iter().all(|kit| kit.name != *name)).unwrap_or_default();
        self.list.push(Kit { name, ..Default::default() });
        self.list.len() - 1
    }
}

/// A key that the game or another mod reacts to.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UsedKey {
    key: String,
    /// What it does. Empty when the mod only found the key in the code of another mod, so it may do nothing.
    what: String,
    by: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct UsedKeys {
    used: Vec<UsedKey>,
}

impl UsedKeys {
    /// The keys from the last time the game ran.
    pub fn load(mod_folder: &Path) -> Self {
        std::fs::read_to_string(mod_folder.join("keys.json")).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
    }

    /// What else happens with this key, one line for each.
    pub fn others(&self, key: &str) -> Vec<String> {
        let mut lines: Vec<String> = self.used.iter().filter(|used| used.key == key).map(|used| if used.what.is_empty() { format!("may be used by {}", used.by) } else { format!("\"{}\" in {}", used.what, used.by) }).collect();
        lines.sort();
        lines.dedup();
        lines
    }
}

/// Keys that can be chosen, with their name in the game and the one on the keyboard.
pub fn keys() -> Vec<(String, String)> {
    let same = |name: String| (name.clone(), name);
    let function = (1..=12).map(|n| same(format!("F{n}")));
    let digits = (0..=9).map(|d| (format!("D{d}"), d.to_string()));
    let numpad = (0..=9).map(|d| (format!("NumPad{d}"), format!("Numpad {d}")));
    let letters = ('A'..='Z').map(|c| same(c.to_string()));
    let named = [("Insert", "Insert"), ("Delete", "Delete"), ("Home", "Home"), ("End", "End"), ("PageUp", "Page Up"), ("PageDown", "Page Down")];
    let named = named.map(|(name, label)| (name.to_string(), label.to_string()));
    function.chain(named).chain(numpad).chain(digits).chain(letters).collect()
}

/// What stands on the keyboard. The name in the game for keys that can't be chosen here.
pub fn key_label(key: &str) -> String {
    keys().into_iter().find(|(name, _)| name == key).map_or(key.to_string(), |(_, label)| label)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, count: u32) -> KitItem {
        KitItem { name: name.into(), count, level: 0 }
    }

    #[test]
    fn an_item_is_only_once_in_a_kit() {
        let mut kit = Kit::default();
        kit.add(vec![item("axe", 1), item("bomb", 5)]);
        kit.add(vec![item("bomb", 9), item("key", 1)]);
        assert_eq!(kit.items, [item("axe", 1), item("bomb", 9), item("key", 1)]);
    }

    #[test]
    fn new_kits_get_free_names() {
        let mut kits = Kits::default();
        kits.create();
        kits.create();
        kits.list.remove(0);
        kits.create();
        assert_eq!(kits.list.iter().map(|kit| kit.name.as_str()).collect::<Vec<_>>(), ["Kit 2", "Kit 1"]);
    }

    #[test]
    fn kits_are_saved_and_a_damaged_file_is_kept() {
        let folder = std::env::temp_dir().join(format!("commander-kits-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (mut kits, problem) = Kits::load(&folder);
        assert!(kits.list.is_empty() && problem.is_none());
        kits.create();
        kits.list[0].add(vec![item("bomb", 5)]);
        kits.save().unwrap();
        assert_eq!(Kits::load(&folder).0.list, kits.list);
        std::fs::write(folder.join("kits.json"), "{\"kits\": [").unwrap();
        let (kits, problem) = Kits::load(&folder);
        assert!(kits.list.is_empty() && problem.is_some());
        assert_eq!(std::fs::read_to_string(folder.join("kits damaged.json")).unwrap(), "{\"kits\": [");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn used_keys_say_what_they_do() {
        let used: UsedKeys = serde_json::from_str(
            r#"{"used": [{"key": "F4", "what": "Toggle Freecam", "by": "SaS2DevTools"}, {"key": "F4", "what": "", "by": "Other"}, {"key": "T", "what": "Ranged", "by": "the game"}]}"#,
        )
        .unwrap();
        assert_eq!(used.others("F4"), ["\"Toggle Freecam\" in SaS2DevTools", "may be used by Other"]);
        assert!(used.others("F5").is_empty());
    }
}
