//! Monsters, effects and places, as the running game describes them, and the spots that the user saves.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Monster {
    /// The name in the files of the game. Several monsters can share a title.
    pub name: String,
    pub title: String,
    /// Made for an arena of its own.
    pub boss: bool,
    /// Names of the files that it is drawn from.
    pub def: String,
    pub texture: String,
}

impl Monster {
    /// `search` has to be in small letters.
    pub fn matches(&self, search: &str) -> bool {
        [&self.title, &self.name].iter().any(|text| text.to_lowercase().contains(search))
    }
}

/// Something that helps or harms a character for a while.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Effect {
    pub id: u32,
    pub title: String,
    pub about: String,
    pub bad: bool,
    /// Ends by something that happens and not by time.
    pub endless: bool,
}

/// A sanctuary, shrine or checkpoint.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Place {
    pub id: u32,
    /// Name of the region it is in.
    pub title: String,
    /// What it is, like "Shrine".
    pub kind: String,
    /// The player was already there.
    pub known: bool,
}

/// A spot that the user saved to jump back to it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Spot {
    pub title: String,
    /// The area it is in. Empty in Sanctuary, which is one big map.
    pub area: String,
    pub area_title: String,
    pub x: f32,
    pub y: f32,
}

/// Add a spot. The game names it after its region, so the second one there gets a number.
pub fn add_spot(spots: &mut Vec<Spot>, mut spot: Spot) {
    let title = if spot.title.is_empty() { "Spot".to_string() } else { spot.title };
    let numbered = (2..).map(|n| format!("{title} {n}"));
    spot.title = std::iter::once(title.clone()).chain(numbered).find(|title| spots.iter().all(|other| other.title != *title)).unwrap_or_default();
    spots.push(spot);
}

/// Areas that have spots, the one where the player is first.
pub fn spot_areas(spots: &[Spot], here: &str) -> Vec<(String, String)> {
    let mut areas: Vec<(String, String)> = Vec::new();
    for spot in spots {
        if areas.iter().all(|(area, _)| *area != spot.area) {
            areas.push((spot.area.clone(), spot.area_title.clone()));
        }
    }
    areas.sort_by_key(|(area, _)| area != here);
    areas
}

/// Seconds as people read them.
pub fn time_text(seconds: u32) -> String {
    if seconds < 60 { format!("{seconds} s") } else { format!("{}:{:02}", seconds / 60, seconds % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(title: &str, area: &str) -> Spot {
        Spot { title: title.into(), area: area.into(), area_title: area.to_uppercase(), ..Default::default() }
    }

    #[test]
    fn spots_in_the_same_region_get_a_number() {
        let mut spots = Vec::new();
        for title in ["Shore", "Shore", "Village", "Shore", ""] {
            add_spot(&mut spots, spot(title, ""));
        }
        assert_eq!(spots.iter().map(|spot| spot.title.as_str()).collect::<Vec<_>>(), ["Shore", "Shore 2", "Village", "Shore 3", "Spot"]);
    }

    #[test]
    fn the_area_of_the_player_comes_first() {
        let spots = [spot("a", "one"), spot("b", "two"), spot("c", "one"), spot("d", "three")];
        let areas = |here| spot_areas(&spots, here).into_iter().map(|(area, _)| area).collect::<Vec<_>>();
        assert_eq!(areas("two"), ["two", "one", "three"]);
        assert_eq!(areas(""), ["one", "two", "three"]);
        assert!(spot_areas(&[], "one").is_empty());
    }

    #[test]
    fn time_is_short() {
        assert_eq!([5, 59, 60, 605, 3600].map(time_text), ["5 s", "59 s", "1:00", "10:05", "60:00"]);
    }
}
