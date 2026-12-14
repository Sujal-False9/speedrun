//! Port of `src/lib/usage.ts`: frecency for root search ranking.
//!
//! Electron keeps this in `localStorage['raycast-clone:usage']`, which the Rust app cannot read.
//! Here it is a plain JSON object in `%APPDATA%\raycast-rune\usage.json` (see [`FILE_NAME`]); the
//! shape is the same as the TS (`{ "<id>": { "count": n, "last": ms } }`). Load/save through
//! [`crate::store`] on a background thread.

use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::clock;

/// File name inside `store::data_dir()`.
pub const FILE_NAME: &str = "usage.json";

const DAY_MS: f64 = 86_400_000.0;

/// `{ count, last }` for one id. `last` is `Date.now()` of the latest use.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UsageEntry {
    pub count: u32,
    pub last: i64,
}

/// All usage entries, in first-use order (JS object key order), which breaks ties in [`Usage::recent_ids`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    entries: Vec<(String, UsageEntry)>,
}

impl Usage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, id: &str) -> Option<&UsageEntry> {
        self.entries.iter().find(|(k, _)| k == id).map(|(_, e)| e)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// `trackUse(id)` at the current time.
    pub fn track_use(&mut self, id: &str) {
        self.track_use_at(id, clock::now_ms());
    }

    /// `trackUse(id)` with an explicit time. A known id keeps its position; a new id goes last.
    pub fn track_use_at(&mut self, id: &str, now: i64) {
        match self.entries.iter_mut().find(|(k, _)| k == id) {
            Some((_, e)) => {
                e.count = e.count.saturating_add(1);
                e.last = now;
            }
            None => self.entries.push((id.to_string(), UsageEntry { count: 1, last: now })),
        }
    }

    /// `frecency(id)`: higher for things used often and recently. 0 if never used.
    pub fn frecency(&self, id: &str) -> f64 {
        self.frecency_at(id, clock::now_ms())
    }

    pub fn frecency_at(&self, id: &str, now: i64) -> f64 {
        self.get(id).map_or(0.0, |u| entry_frecency(u, now))
    }

    /// `recentIds(limit)`: ids by frecency, best first (stable for ties).
    pub fn recent_ids(&self, limit: usize) -> Vec<String> {
        self.recent_ids_at(limit, clock::now_ms())
    }

    pub fn recent_ids_at(&self, limit: usize, now: i64) -> Vec<String> {
        let mut scored: Vec<(&str, f64)> = self.entries.iter().map(|(k, e)| (k.as_str(), entry_frecency(e, now))).collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scored.into_iter().take(limit).map(|(k, _)| k.to_string()).collect()
    }
}

fn entry_frecency(u: &UsageEntry, now: i64) -> f64 {
    let days = (now - u.last) as f64 / DAY_MS;
    let recency = if days < 1.0 {
        4.0
    } else if days < 7.0 {
        2.0
    } else if days < 30.0 {
        1.0
    } else {
        0.5
    };
    f64::from(u.count.min(20)) * recency
}

impl Serialize for Usage {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut map = s.serialize_map(Some(self.entries.len()))?;
        for (k, v) in &self.entries {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Usage {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Usage;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object of { count, last } entries")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Usage, A::Error> {
                let mut entries: Vec<(String, UsageEntry)> = Vec::new();
                while let Some((k, v)) = m.next_entry::<String, UsageEntry>()? {
                    // Duplicate keys: last value wins, first position stays (JS object semantics).
                    match entries.iter_mut().find(|(ek, _)| *ek == k) {
                        Some((_, e)) => *e = v,
                        None => entries.push((k, v)),
                    }
                }
                Ok(Usage { entries })
            }
        }
        d.deserialize_map(V)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_700_000_000_000;
    const H: i64 = 3_600_000;
    const D: i64 = 86_400_000;

    #[test]
    fn never_used_is_zero() {
        let u = Usage::new();
        assert_eq!(u.frecency_at("x", NOW), 0.0);
        assert!(u.is_empty());
    }

    #[test]
    fn track_counts_and_stamps() {
        let mut u = Usage::new();
        u.track_use_at("a", NOW - 5 * D);
        u.track_use_at("a", NOW);
        assert_eq!(u.get("a"), Some(&UsageEntry { count: 2, last: NOW }));
        assert_eq!(u.len(), 1);
    }

    #[test]
    fn recency_buckets() {
        let mut u = Usage::new();
        u.track_use_at("today", NOW - 23 * H);
        u.track_use_at("week", NOW - 6 * D);
        u.track_use_at("month", NOW - 29 * D);
        u.track_use_at("old", NOW - 30 * D);
        assert_eq!(u.frecency_at("today", NOW), 4.0);
        assert_eq!(u.frecency_at("week", NOW), 2.0);
        assert_eq!(u.frecency_at("month", NOW), 1.0);
        assert_eq!(u.frecency_at("old", NOW), 0.5);
        // boundaries: exactly 1 day is no longer "< 1"
        let mut b = Usage::new();
        b.track_use_at("x", NOW - D);
        assert_eq!(b.frecency_at("x", NOW), 2.0);
    }

    #[test]
    fn count_is_capped_at_20() {
        let mut u = Usage::new();
        for _ in 0..50 {
            u.track_use_at("a", NOW);
        }
        assert_eq!(u.get("a").map(|e| e.count), Some(50));
        assert_eq!(u.frecency_at("a", NOW), 80.0); // min(50, 20) * 4
    }

    #[test]
    fn recent_ids_sorted_by_frecency_with_limit() {
        let mut u = Usage::new();
        u.track_use_at("rare", NOW - 40 * D); // 0.5
        u.track_use_at("often", NOW);
        u.track_use_at("often", NOW);
        u.track_use_at("once", NOW); // 4
        assert_eq!(u.recent_ids_at(10, NOW), vec!["often", "once", "rare"]);
        assert_eq!(u.recent_ids_at(2, NOW), vec!["often", "once"]);
        assert!(u.recent_ids_at(0, NOW).is_empty());
    }

    #[test]
    fn ties_keep_first_use_order() {
        let mut u = Usage::new();
        for id in ["b", "a", "c"] {
            u.track_use_at(id, NOW);
        }
        assert_eq!(u.recent_ids_at(3, NOW), vec!["b", "a", "c"]);
        // re-using "c" changes its score but updating "b" keeps its slot
        u.track_use_at("b", NOW);
        assert_eq!(u.recent_ids_at(3, NOW), vec!["b", "a", "c"]);
    }

    #[test]
    fn json_round_trip_keeps_order_and_shape() {
        let mut u = Usage::new();
        u.track_use_at("zed", 5);
        u.track_use_at("app:chrome", 7);
        let json = serde_json::to_string(&u).expect("serialize");
        assert_eq!(json, r#"{"zed":{"count":1,"last":5},"app:chrome":{"count":1,"last":7}}"#);
        let back: Usage = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, u);
        let ts: Usage = serde_json::from_str("{}").expect("empty object");
        assert!(ts.is_empty());
    }

    #[test]
    fn duplicate_keys_in_file_do_not_duplicate_entries() {
        let u: Usage = serde_json::from_str(r#"{"a":{"count":1,"last":1},"a":{"count":3,"last":9}}"#).expect("parse");
        assert_eq!(u.len(), 1);
        assert_eq!(u.get("a"), Some(&UsageEntry { count: 3, last: 9 }));
    }

    #[test]
    fn uses_the_clock_by_default() {
        let mut u = Usage::new();
        u.track_use("a");
        assert_eq!(u.frecency("a"), 4.0);
        assert_eq!(u.recent_ids(5), vec!["a"]);
    }
}
