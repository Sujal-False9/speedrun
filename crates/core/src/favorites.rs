//! Port of `src/lib/favorites.ts`: Root Search Favorites, pinned items shown above Suggestions when
//! the search is empty.
//!
//! Electron keeps the list in `localStorage['raycast-clone:favorites']` (unreadable from Rust). Here
//! it is a JSON array of ids in `%APPDATA%\raycast-rune\favorites.json` ([`FILE_NAME`]). The TS React
//! hook and listener set are the UI's job: after a mutating call returns `true`, save and re-render.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// File name inside `store::data_dir()`.
pub const FILE_NAME: &str = "favorites.json";

/// Ordered favourite ids.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Favorites {
    ids: Vec<String>,
}

impl Favorites {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_ids<I: IntoIterator<Item = String>>(ids: I) -> Self {
        Self { ids: ids.into_iter().collect() }
    }

    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// `isFavorite(id)`.
    pub fn is_favorite(&self, id: &str) -> bool {
        self.ids.iter().any(|x| x == id)
    }

    /// `toggleFavorite(id)`: removes every copy of `id`, or appends it. Returns whether it is now a favourite.
    pub fn toggle(&mut self, id: &str) -> bool {
        if self.is_favorite(id) {
            self.ids.retain(|x| x != id);
            false
        } else {
            self.ids.push(id.to_string());
            true
        }
    }

    /// `moveFavorite(id, dir)`: swaps with the neighbour (`dir` -1 = up, 1 = down). Returns `false`
    /// (and changes nothing) when `id` is missing, `dir` is 0, or the move would leave the list.
    /// Any other `dir` magnitude is treated as its sign: the TS type only allows -1 and 1.
    pub fn move_by(&mut self, id: &str, dir: i32) -> bool {
        let Some(i) = self.ids.iter().position(|x| x == id) else {
            return false;
        };
        let j = match dir.signum() {
            -1 => i.checked_sub(1),
            1 => Some(i + 1),
            _ => None,
        };
        match j {
            Some(j) if j < self.ids.len() => {
                self.ids.swap(i, j);
                true
            }
            _ => false,
        }
    }
}

impl Serialize for Favorites {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.ids.serialize(s)
    }
}

/// Mirrors `load()`: anything that is not an array becomes empty, and non-string entries are dropped.
impl<'de> Deserialize<'de> for Favorites {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        Ok(match v {
            serde_json::Value::Array(items) => Self {
                ids: items
                    .into_iter()
                    .filter_map(|x| match x {
                        serde_json::Value::String(s) => Some(s),
                        _ => None,
                    })
                    .collect(),
            },
            _ => Self::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn favs(ids: &[&str]) -> Favorites {
        Favorites::from_ids(ids.iter().map(|s| s.to_string()))
    }

    #[test]
    fn toggle_adds_then_removes() {
        let mut f = Favorites::new();
        assert!(!f.is_favorite("a"));
        assert!(f.toggle("a"));
        assert!(f.toggle("b"));
        assert_eq!(f.ids(), ["a", "b"]);
        assert!(f.is_favorite("a"));
        assert!(!f.toggle("a"));
        assert_eq!(f.ids(), ["b"]);
    }

    #[test]
    fn toggle_removes_all_duplicates() {
        let mut f = favs(&["a", "b", "a"]);
        assert!(!f.toggle("a"));
        assert_eq!(f.ids(), ["b"]);
    }

    #[test]
    fn move_swaps_with_neighbour() {
        let mut f = favs(&["a", "b", "c"]);
        assert!(f.move_by("b", -1));
        assert_eq!(f.ids(), ["b", "a", "c"]);
        assert!(f.move_by("b", 1));
        assert_eq!(f.ids(), ["a", "b", "c"]);
        assert!(f.move_by("a", 1));
        assert_eq!(f.ids(), ["b", "a", "c"]);
    }

    #[test]
    fn move_out_of_range_or_missing_is_a_no_op() {
        let mut f = favs(&["a", "b", "c"]);
        assert!(!f.move_by("a", -1));
        assert!(!f.move_by("c", 1));
        assert!(!f.move_by("zzz", 1));
        assert!(!f.move_by("b", 0));
        assert_eq!(f.ids(), ["a", "b", "c"]);
    }

    #[test]
    fn json_is_a_plain_array() {
        let f = favs(&["app:chrome", "cmd:notes"]);
        assert_eq!(serde_json::to_string(&f).expect("ser"), r#"["app:chrome","cmd:notes"]"#);
        let back: Favorites = serde_json::from_str(r#"["app:chrome","cmd:notes"]"#).expect("de");
        assert_eq!(back, f);
    }

    #[test]
    fn load_filters_non_strings_and_non_arrays() {
        let f: Favorites = serde_json::from_str(r#"["a", 1, null, "b", {"x":1}, true]"#).expect("de");
        assert_eq!(f.ids(), ["a", "b"]);
        let f: Favorites = serde_json::from_str(r#"{"a":1}"#).expect("de");
        assert!(f.ids().is_empty());
        let f: Favorites = serde_json::from_str("null").expect("de");
        assert!(f.ids().is_empty());
        let f: Favorites = serde_json::from_str("[]").expect("de");
        assert!(f.ids().is_empty());
    }
}
