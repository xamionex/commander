//! The items of a game, as the running game describes them.
//! The last list is kept in the settings folder, so kits can be made while the game is closed.

use crate::config;
use sas_parser::Game;
use sas_parser::{loot_names, sas1};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Item {
    /// The name in the files of the game. It never changes, so kits use it too.
    pub name: String,
    /// Name and description in the language of the game.
    pub title: String,
    pub about: String,
    #[serde(rename = "type")]
    pub kind: i32,
    pub subtype: i32,
    /// Place of the picture in the item sheet.
    pub image: i32,
    /// The most copies that can be given at once.
    pub most: u32,
    /// The lowest and highest level. Both are 0 when the item has no levels.
    pub first_level: u32,
    pub last_level: u32,
    pub stacks: bool,
    pub storable: bool,
    /// Opens something in the world or belongs to the story.
    pub key: bool,
}

impl Item {
    pub fn limit_count(&self, count: u32) -> u32 {
        count.clamp(1, self.most.max(1))
    }

    pub fn limit_level(&self, level: u32) -> u32 {
        level.min(self.last_level).max(self.first_level)
    }

    fn matches(&self, search: &str, group: &str) -> bool {
        [&self.title, &self.name, group].iter().any(|text| text.to_lowercase().contains(search))
    }
}

/// Items of the same sort, like all daggers.
pub struct Group {
    pub kind: i32,
    pub title: String,
    pub items: Vec<usize>,
}

#[derive(Default)]
pub struct Catalog {
    pub items: Vec<Item>,
    pub groups: Vec<Group>,
    by_name: HashMap<String, usize>,
}

impl Catalog {
    pub fn new(game: Game, items: Vec<Item>) -> Self {
        let mut order: Vec<usize> = (0..items.len()).collect();
        order.sort_by_key(|&i| (items[i].kind, items[i].subtype));
        let mut groups: Vec<Group> = Vec::new();
        for index in order {
            let item = &items[index];
            let title = group_title(game, item.kind, item.subtype);
            match groups.iter_mut().find(|group| group.kind == item.kind && group.title == title) {
                Some(group) => group.items.push(index),
                None => groups.push(Group { kind: item.kind, title, items: vec![index] }),
            }
        }
        // Several subtypes can share a group.
        for group in &mut groups {
            group.items.sort_by_cached_key(|&i| items[i].title.to_lowercase());
        }
        let by_name = items.iter().enumerate().map(|(i, item)| (item.name.clone(), i)).collect();
        Self { items, groups, by_name }
    }

    pub fn find(&self, name: &str) -> Option<&Item> {
        self.by_name.get(name).map(|&index| &self.items[index])
    }

    /// Heading of the group that an item belongs to.
    pub fn group_of(&self, name: &str) -> &str {
        let index = self.by_name.get(name);
        self.groups.iter().find(|group| index.is_some_and(|index| group.items.contains(index))).map_or("", |group| &group.title)
    }

    /// The main categories that have something in them.
    pub fn kinds(&self) -> Vec<i32> {
        let mut kinds: Vec<i32> = self.groups.iter().map(|group| group.kind).collect();
        kinds.dedup();
        kinds
    }

    /// Groups with the items that fit the search and category. Groups without any are left out.
    pub fn filter(&self, search: &str, kind: Option<i32>) -> Vec<(&str, Vec<usize>)> {
        let search = search.trim().to_lowercase();
        self.groups
            .iter()
            .filter(|group| kind.is_none_or(|kind| kind == group.kind))
            .map(|group| (group.title.as_str(), group.items.iter().copied().filter(|&i| self.items[i].matches(&search, &group.title)).collect::<Vec<_>>()))
            .filter(|(_, items)| !items.is_empty())
            .collect()
    }

    fn cache_file(game: Game) -> Option<PathBuf> {
        let name = match game {
            Game::Sas1 => "items-sanctuary.json",
            Game::Sas2 => "items-sacrifice.json",
        };
        config::folder().map(|folder| folder.join(name))
    }

    /// The list from the last time the game ran.
    pub fn load(game: Game) -> Self {
        let items = Self::cache_file(game).and_then(|path| std::fs::read(path).ok()).and_then(|data| serde_json::from_slice(&data).ok());
        Self::new(game, items.unwrap_or_default())
    }

    pub fn save(&self, game: Game) {
        if let (Some(path), Ok(text)) = (Self::cache_file(game), serde_json::to_string(&self.items)) {
            // The list comes again with the next start of the game, so a failure here does no harm.
            let _ = config::write_file(&path, &text);
        }
    }
}

/// Name of a main category for the filter buttons.
pub fn kind_title(game: Game, kind: i32) -> &'static str {
    match (game, kind) {
        (Game::Sas1, 0) | (Game::Sas2, 1) => "Weapons",
        (Game::Sas1, 1) => "Shields",
        (Game::Sas1, 2) | (Game::Sas2, 0) => "Armor",
        (Game::Sas1, 3) => "Rings",
        (Game::Sas2, 2) => "Ranged",
        (Game::Sas1, 4) | (Game::Sas2, 3) => "Consumables",
        (Game::Sas1, 5) | (Game::Sas2, 7) => "Magic",
        (Game::Sas1, 6) | (Game::Sas2, 5) => "Keys",
        (Game::Sas1, 7) | (Game::Sas2, 4) => "Materials",
        (Game::Sas2, 6) => "Charms",
        (Game::Sas2, 8) => "Gestures",
        _ => "Other",
    }
}

/// Heading above items of the same sort, like in the Save Editor.
fn group_title(game: Game, kind: i32, subtype: i32) -> String {
    let (kind_name, subtype_name) = match game {
        Game::Sas1 => (sas1::loot_names::category_name(kind), sas1_subtype(kind, subtype)),
        Game::Sas2 => (loot_names::get_type_name(kind), loot_names::get_subtype_name(kind, subtype)),
    };
    if subtype_name.is_empty() || subtype_name == kind_name { kind_name.to_string() } else { format!("{kind_name} - {subtype_name}") }
}

/// The shared names only cover weapons, shields and armor.
fn sas1_subtype(kind: i32, subtype: i32) -> &'static str {
    match (kind, subtype) {
        (3, 1) => "Charm",
        (3, 2) => "Brand",
        (4, 1) => "Arrow",
        (4, 2) => "Bolt",
        (4, 3) => "Shot",
        (5, 0 | 1) => "Elemental",
        (5, 2 | 3) => "Dark",
        (5, 4 | 5) => "Prayer",
        (7, 1..=6) => "Upgrade",
        (7, 7) => "Trophy",
        _ => sas1::loot_names::subtype_name(kind, subtype),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, title: &str, kind: i32, subtype: i32) -> Item {
        Item { name: name.into(), title: title.into(), kind, subtype, ..Default::default() }
    }

    fn catalog() -> Catalog {
        Catalog::new(Game::Sas1, vec![item("sword", "Varangian Spatha", 0, 1), item("dirk", "Dirk", 0, 0), item("cutlass", "Cutlass", 0, 1), item("storm", "Wildfire", 5, 0), item("fire", "Flashfire", 5, 1)])
    }

    #[test]
    fn items_are_grouped_and_sorted_by_title() {
        let catalog = catalog();
        let groups: Vec<_> = catalog.groups.iter().map(|g| (g.title.as_str(), g.items.iter().map(|&i| catalog.items[i].name.as_str()).collect::<Vec<_>>())).collect();
        assert_eq!(groups, [("Weapon - Dagger", vec!["dirk"]), ("Weapon - Sword", vec!["cutlass", "sword"]), ("Magic - Elemental", vec!["fire", "storm"])]);
        assert_eq!(catalog.kinds(), [0, 5]);
    }

    #[test]
    fn search_looks_at_title_name_and_group() {
        let catalog = catalog();
        let found = |search, kind| catalog.filter(search, kind).into_iter().flat_map(|(_, items)| items).map(|i| catalog.items[i].name.clone()).collect::<Vec<_>>();
        assert_eq!(found("SPATHA ", None), ["sword"]);
        assert_eq!(found("fire", None), ["fire", "storm"]);
        assert_eq!(found("dagger", None), ["dirk"]);
        assert_eq!(found("", Some(5)), ["fire", "storm"]);
        assert!(found("spatha", Some(5)).is_empty());
    }

    #[test]
    fn groups_without_a_subtype_have_one_word() {
        assert_eq!(group_title(Game::Sas2, 4, 0), "Material");
        assert_eq!(group_title(Game::Sas2, 6, 3), "Charm - Artifact (Attack)");
        assert_eq!(group_title(Game::Sas1, 3, 0), "Ring");
        assert_eq!(group_title(Game::Sas1, 6, 0), "Key");
    }
}
