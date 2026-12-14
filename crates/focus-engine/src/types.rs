//! Data types with the exact JSON shapes of `%APPDATA%\raycast-clone\focus.json` and of the
//! renderer types in raycast-clone/src/native.ts:41-66.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Longest session or break, 24 h (focus.cjs:9).
pub const MAX_SESSION_MS: i64 = 24 * 3_600_000;
/// How long "Snooze" lets a blocked app or site through, 3 min (focus.cjs:10).
pub const SNOOZE_MS: i64 = 3 * 60_000;
/// How long a completed session stays on the bar before it clears (focus.cjs:418).
pub const COMPLETED_LINGER_MS: i64 = 9_000;
/// The same window and rule are not handled twice within this time (focus.cjs:459).
pub const REHANDLE_MS: i64 = 2_500;

/// One thing a session blocks or allows (native.ts:45).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum FocusItem {
    App {
        name: String,
        exe: String,
    },
    Website {
        domain: String,
        #[serde(default)]
        titles: Vec<String>,
    },
    Category {
        id: String,
    },
}

impl FocusItem {
    pub fn app(name: &str, exe: &str) -> Self {
        Self::App { name: name.into(), exe: exe.into() }
    }
    pub fn website(domain: &str, titles: &[&str]) -> Self {
        Self::Website { domain: domain.into(), titles: titles.iter().map(|t| (*t).to_owned()).collect() }
    }
    pub fn category(id: &str) -> Self {
        Self::Category { id: id.into() }
    }
}

/// A named group of items (native.ts:50).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusCategory {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub builtin: bool,
    pub items: Vec<FocusItem>,
}

/// Ties a session to the note (and task) it was started from (native.ts:43).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusLink {
    pub note_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
}

/// Block listed items, or allow only listed items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Block,
    Allow,
}

impl<'de> Deserialize<'de> for Mode {
    /// Anything other than `"allow"` is block, like `cleanSetup` (focus.cjs:79).
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        Ok(if v.as_str() == Some("allow") { Mode::Allow } else { Mode::Block })
    }
}

/// What the start/edit form submits (native.ts:51).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusSetup {
    #[serde(default)]
    pub goal: String,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub items: Vec<FocusItem>,
    #[serde(default, deserialize_with = "num::opt_ms")]
    pub duration_ms: Option<i64>,
    #[serde(default)]
    pub link: Option<FocusLink>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Running,
    Paused,
    Completed,
}

/// A snapshot of a note's unchecked tasks in document order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Speedrun {
    pub note_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub list_title: String,
    pub tasks: Vec<String>,
    pub index: usize,
    /// Session's active time when this task began. Missing in older saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_started_at_elapsed_ms: Option<i64>,
}

impl Speedrun {
    pub fn list_title(&self) -> &str {
        if self.list_title.is_empty() { "Todo List Speedrun" } else { &self.list_title }
    }

    pub fn active_task(&self) -> Option<&str> {
        self.tasks.get(self.index).map(String::as_str)
    }

    pub fn counter(&self) -> String {
        format!("[{}/{}]", self.index.min(self.tasks.len()), self.tasks.len())
    }
}

/// One completed Speedrun task. The index is zero-based within its run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedrunTaskCompletion {
    pub session_id: String,
    pub note_id: String,
    pub task_index: usize,
    pub task: String,
    pub elapsed_ms: i64,
    /// Missing when an older build did not save the task's timing boundary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_ms: Option<i64>,
    pub completed_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedrunRun {
    pub session_id: String,
    pub note_id: String,
    pub list_title: String,
    pub ended_at: i64,
    pub cancelled: bool,
}

/// The live session, field order as Electron writes it (focus.cjs:337-351).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusSession {
    pub id: String,
    pub goal: String,
    pub mode: Mode,
    pub items: Vec<FocusItem>,
    #[serde(default, deserialize_with = "num::opt_ms")]
    pub duration_ms: Option<i64>,
    #[serde(default)]
    pub link: Option<FocusLink>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speedrun: Option<Speedrun>,
    #[serde(deserialize_with = "num::ms")]
    pub started_at: i64,
    #[serde(default, deserialize_with = "num::ms")]
    pub accumulated_ms: i64,
    #[serde(default, deserialize_with = "num::opt_ms")]
    pub running_since: Option<i64>,
    pub status: Status,
    #[serde(default, deserialize_with = "num::opt_ms")]
    pub paused_until: Option<i64>,
    #[serde(default)]
    pub break_notified: bool,
    /// Rule key -> epoch ms until which it is let through.
    #[serde(default, deserialize_with = "num::ms_map")]
    pub snoozed: BTreeMap<String, i64>,
    #[serde(default)]
    pub in_taskbar: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "num::opt_ms")]
    pub completed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_completed: Option<bool>,
}

impl FocusSession {
    pub fn is_snoozed(&self, key: &str, now: i64) -> bool {
        self.snoozed.get(key).copied().unwrap_or(0) > now
    }
}

/// One finished session in `history` (focus.cjs:409).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub goal: String,
    #[serde(deserialize_with = "num::ms")]
    pub focused_ms: i64,
    #[serde(deserialize_with = "num::ms")]
    pub started_at: i64,
    #[serde(deserialize_with = "num::ms")]
    pub completed_at: i64,
}

/// The whole of focus.json (focus.cjs:163).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusDb {
    pub session: Option<FocusSession>,
    pub last_setup: Option<FocusSetup>,
    /// User categories only; built-ins are added by [`crate::all_categories`].
    pub categories: Vec<FocusCategory>,
    pub history: Vec<HistoryEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub speedrun_task_history: Vec<SpeedrunTaskCompletion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub speedrun_runs: Vec<SpeedrunRun>,
    /// Unknown top-level keys, kept so a round trip doesn't drop them (`{ ...db, ...parsed }`).
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

impl FocusDb {
    /// Loads focus.json text the way focus.cjs:164-170 does: bad JSON gives an empty db, and a
    /// completed session is dropped. A field that doesn't fit its type falls back to its default
    /// instead of losing the whole file.
    pub fn from_json(text: &str) -> Self {
        let mut db = FocusDb::default();
        let Ok(Value::Object(mut map)) = serde_json::from_str::<Value>(text) else { return db };
        fn take<T: serde::de::DeserializeOwned + Default>(map: &mut serde_json::Map<String, Value>, k: &str) -> T {
            map.remove(k).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
        }
        db.session = take(&mut map, "session");
        db.last_setup = take(&mut map, "lastSetup");
        db.categories = take(&mut map, "categories");
        db.history = take(&mut map, "history");
        db.speedrun_task_history = take(&mut map, "speedrunTaskHistory");
        db.speedrun_runs = take(&mut map, "speedrunRuns");
        db.extra = map;
        if db.session.as_ref().is_some_and(|s| s.status == Status::Completed) {
            db.session = None;
        }
        db
    }

    /// Compact JSON, like `JSON.stringify(db)`.
    pub fn to_json(&self) -> String {
        // Serialising these plain types cannot fail; fall back to an empty object regardless.
        serde_json::to_string(self).unwrap_or_else(|_| "{}".into())
    }
}

/// What the renderer gets from `focus:state` (native.ts:66).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusState {
    pub session: Option<FocusSession>,
    pub last_setup: Option<FocusSetup>,
    pub categories: Vec<FocusCategory>,
    pub now: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VerdictKind {
    App,
    Website,
}

/// Why the foreground window breaks the rules (`verdictFor`, focus.cjs:126-153).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verdict {
    pub kind: VerdictKind,
    pub label: String,
    /// Snooze / de-dup key: `site:<domain>`, `site-title:<page>` or `app:<exe|name>`.
    pub key: String,
    /// Lower-cased foreground exe, app verdicts only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
}

/// The blocked overlay's payload (native.ts:67 plus the main-process `hwnd`/`exe`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedInfo {
    pub kind: VerdictKind,
    pub label: String,
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
    /// The window the verdict was made for, as an integer handle.
    pub hwnd: u64,
    pub goal: String,
    pub snooze_minutes: i64,
}

/// The foreground window, as the Win32 layer reports it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Foreground {
    /// Window handle as an integer; 0 means "none".
    pub hwnd: u64,
    /// Process image name without `.exe`, any case.
    pub exe: String,
    /// Friendly app name (file description), may be empty.
    pub app: String,
    pub title: String,
}

/// One running process for the block-mode sweep.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunningApp {
    pub exe: String,
    pub app: String,
}

/// Lenient number fields: JS numbers may be written as floats; round them like Electron would.
pub(crate) mod num {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer};
    use serde_json::Value;

    fn to_ms(v: &Value) -> Option<i64> {
        v.as_i64().or_else(|| v.as_f64().filter(|f| f.is_finite()).map(|f| f.round() as i64))
    }

    pub fn ms<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
        let v = Value::deserialize(d)?;
        to_ms(&v).ok_or_else(|| serde::de::Error::custom("expected a number"))
    }

    pub fn opt_ms<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
        let v = Value::deserialize(d)?;
        if v.is_null() {
            return Ok(None);
        }
        to_ms(&v).map(Some).ok_or_else(|| serde::de::Error::custom("expected a number or null"))
    }

    pub fn ms_map<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, i64>, D::Error> {
        let m = BTreeMap::<String, Value>::deserialize(d)?;
        Ok(m.into_iter().filter_map(|(k, v)| to_ms(&v).map(|n| (k, n))).collect())
    }
}
