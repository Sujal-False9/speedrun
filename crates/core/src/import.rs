//! Read-only loaders for the Electron app's data in `%APPDATA%\raycast-clone`.
//!
//! Shapes come from `electron/main.cjs` (clipboard), `electron/notes.cjs`, `electron/focus.cjs` and
//! `src/native.ts`, checked against real files. Field names match the JSON (camelCase), timestamps are
//! `Date.now()` milliseconds. Nothing here writes; blocking I/O, call from a background thread.
//!
//! Not imported: Electron keeps usage, favourites and dock geometry in `localStorage` (LevelDB), and
//! the `note-images` folder is read in place by path, not copied.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde::de::DeserializeOwned;

use crate::store::{self, StoreError};

pub const CLIPBOARD_FILE: &str = "clipboard-history.json";
pub const FOCUS_FILE: &str = "focus.json";
pub const NOTES_FILE: &str = "notes.json";
pub const NOTES_WINDOW_FILE: &str = "notes-window.json";
/// Folder inside the Electron data dir holding pasted note images (`<uuid>.<ext>`).
pub const NOTE_IMAGES_DIR: &str = "note-images";

/// `%APPDATA%\raycast-clone`.
pub fn electron_dir() -> Option<PathBuf> {
    store::electron_dir()
}

// ---------------------------------------------------------------- clipboard (main.cjs:253-300)

/// One clipboard history entry: `{ id, text, source, at }`. The file is newest first, at most 300 entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clip {
    pub id: String,
    pub text: String,
    /// Foreground app name when copied. May be empty.
    #[serde(default)]
    pub source: String,
    /// Copy time, `Date.now()`.
    pub at: i64,
}

// ---------------------------------------------------------------- notes (notes.cjs:34-60)

/// A note. `markdown` is the body (task lists are `- [ ]` / `- [x]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub markdown: String,
    pub created_at: i64,
    pub updated_at: i64,
    /// Set when pinned. Pinned notes sort first, in the order they were pinned.
    #[serde(default)]
    pub pinned_at: Option<i64>,
    /// Set when in "Recently Deleted" (kept 30 days).
    #[serde(default)]
    pub deleted_at: Option<i64>,
    /// Last time it was the open note. Absent on notes never opened since the field was added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<i64>,
}

/// `notes.json`: `{ notes, currentId }`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotesDb {
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub current_id: Option<String>,
}

/// `notes-window.json`: the last window rectangle (Electron `win.getBounds()`), in physical or DIP
/// pixels of the Electron window, so treat it as a hint and clamp it to a visible monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

// ---------------------------------------------------------------- focus (focus.cjs:153-176, native.ts:40-63)

/// A rule item. JSON: `{ "type": "app", name, exe }`, `{ "type": "website", domain, titles? }`,
/// `{ "type": "category", id }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum FocusItem {
    App {
        name: String,
        /// Lower-case exe name without `.exe`. May be empty.
        #[serde(default)]
        exe: String,
    },
    Website {
        domain: String,
        /// Window-title fragments that identify the site in a browser title.
        #[serde(default)]
        titles: Vec<String>,
    },
    Category {
        id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FocusMode {
    Block,
    Allow,
}

/// Ties a session to the note (and task text) it was started from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusLink {
    pub note_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
}

/// What the Start Focus form produces (`lastSetup` in the file).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusSetup {
    pub goal: String,
    pub mode: FocusMode,
    #[serde(default)]
    pub items: Vec<FocusItem>,
    /// `null` means "No Limit".
    #[serde(default)]
    pub duration_ms: Option<i64>,
    #[serde(default)]
    pub link: Option<FocusLink>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FocusStatus {
    Running,
    Paused,
    Completed,
}

/// A session: the setup plus timing state. Elapsed = `accumulatedMs + (now - runningSince)` while running.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusSession {
    pub id: String,
    #[serde(flatten)]
    pub setup: FocusSetup,
    pub started_at: i64,
    pub accumulated_ms: i64,
    #[serde(default)]
    pub running_since: Option<i64>,
    pub status: FocusStatus,
    /// End of a timed break, `Date.now()` ms. `null` for "Until I Resume" or when not paused.
    #[serde(default)]
    pub paused_until: Option<i64>,
    #[serde(default)]
    pub in_taskbar: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_completed: Option<bool>,
}

/// A user-made category (built-in ones live in code, not in the file).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusCategory {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub items: Vec<FocusItem>,
}

/// A finished session in the history (newest first, at most 200).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusHistoryEntry {
    pub goal: String,
    pub focused_ms: i64,
    pub started_at: i64,
    pub completed_at: i64,
}

/// `focus.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusDb {
    #[serde(default)]
    pub session: Option<FocusSession>,
    #[serde(default)]
    pub last_setup: Option<FocusSetup>,
    #[serde(default)]
    pub categories: Vec<FocusCategory>,
    #[serde(default)]
    pub history: Vec<FocusHistoryEntry>,
}

// ---------------------------------------------------------------- loaders

fn read<T: DeserializeOwned>(dir: &Path, file: &str) -> Result<Option<T>, StoreError> {
    store::load_json(&dir.join(file))
}

/// Parses a JSON array element by element, dropping entries that do not fit (Electron never validated
/// them either). A file that is not an array reads as empty, like `loadClips()`.
fn read_lenient_array<T: DeserializeOwned>(dir: &Path, file: &str) -> Result<Vec<T>, StoreError> {
    let Some(v) = read::<serde_json::Value>(dir, file)? else {
        return Ok(Vec::new());
    };
    Ok(match v {
        serde_json::Value::Array(items) => items.into_iter().filter_map(|x| serde_json::from_value(x).ok()).collect(),
        _ => Vec::new(),
    })
}

/// `clipboard-history.json` in `dir`: newest first. Missing file or non-array content gives an empty list.
pub fn read_clipboard_history(dir: &Path) -> Result<Vec<Clip>, StoreError> {
    read_lenient_array(dir, CLIPBOARD_FILE)
}

/// `notes.json` in `dir`. `None` when the file does not exist. Entries in `notes` that do not parse are skipped.
/// The 30-day purge of deleted notes (`notes.cjs:46`) is not applied here.
pub fn read_notes(dir: &Path) -> Result<Option<NotesDb>, StoreError> {
    let Some(v) = read::<serde_json::Value>(dir, NOTES_FILE)? else {
        return Ok(None);
    };
    let serde_json::Value::Object(mut obj) = v else {
        return Ok(None);
    };
    let Some(serde_json::Value::Array(items)) = obj.remove("notes") else {
        // Electron requires `notes` to be an array, else starts empty.
        return Ok(None);
    };
    let notes = items.into_iter().filter_map(|x| serde_json::from_value(x).ok()).collect();
    let current_id = match obj.remove("currentId") {
        Some(serde_json::Value::String(s)) => Some(s),
        _ => None,
    };
    Ok(Some(NotesDb { notes, current_id }))
}

/// `notes-window.json` in `dir`. `None` when missing or when the rectangle is unusable (Electron
/// ignores it below 320 x 220).
pub fn read_notes_window(dir: &Path) -> Result<Option<WindowBounds>, StoreError> {
    Ok(read::<WindowBounds>(dir, NOTES_WINDOW_FILE)?.filter(|b| b.width >= 320 && b.height >= 220))
}

/// `focus.json` in `dir`. `None` when the file does not exist. A session already `completed` is
/// dropped, as `focus.cjs:162` does on load.
pub fn read_focus(dir: &Path) -> Result<Option<FocusDb>, StoreError> {
    let Some(mut db) = read::<FocusDb>(dir, FOCUS_FILE)? else {
        return Ok(None);
    };
    if db.session.as_ref().is_some_and(|s| s.status == FocusStatus::Completed) {
        db.session = None;
    }
    Ok(Some(db))
}

/// Path of a note image file in the Electron folder (`note-images\<name>`), for reading in place.
pub fn note_image_path(dir: &Path, file_name: &str) -> PathBuf {
    dir.join(NOTE_IMAGES_DIR).join(file_name)
}

/// Everything importable, each part optional. Errors are collected as text instead of aborting.
#[derive(Debug, Default)]
pub struct Imported {
    pub dir: Option<PathBuf>,
    pub clips: Vec<Clip>,
    pub notes: Option<NotesDb>,
    pub notes_window: Option<WindowBounds>,
    pub focus: Option<FocusDb>,
    pub errors: Vec<String>,
}

/// Reads all four Electron files from `dir`.
pub fn read_all(dir: &Path) -> Imported {
    let mut out = Imported { dir: Some(dir.to_path_buf()), ..Imported::default() };
    match read_clipboard_history(dir) {
        Ok(v) => out.clips = v,
        Err(e) => out.errors.push(out_err(CLIPBOARD_FILE, e)),
    }
    match read_notes(dir) {
        Ok(v) => out.notes = v,
        Err(e) => out.errors.push(out_err(NOTES_FILE, e)),
    }
    match read_notes_window(dir) {
        Ok(v) => out.notes_window = v,
        Err(e) => out.errors.push(out_err(NOTES_WINDOW_FILE, e)),
    }
    match read_focus(dir) {
        Ok(v) => out.focus = v,
        Err(e) => out.errors.push(out_err(FOCUS_FILE, e)),
    }
    out
}

fn out_err(what: &str, e: StoreError) -> String {
    format!("{what}: {e}")
}

/// [`read_all`] on `%APPDATA%\raycast-clone`. Empty (with an error message) if `APPDATA` is unset.
pub fn read_all_from_electron() -> Imported {
    match electron_dir() {
        Some(dir) => read_all(&dir),
        None => Imported { errors: vec![StoreError::NoAppData.to_string()], ..Imported::default() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static N: AtomicU32 = AtomicU32::new(0);
            let p = std::env::temp_dir().join(format!("app-core-import-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).expect("scratch dir");
            Scratch(p)
        }
        fn put(&self, name: &str, body: &str) {
            fs::write(self.0.join(name), body).expect("write fixture");
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    // Trimmed copies of real Electron files.
    const CLIPS: &str = r#"[{"id":"53c045d3-b678-4aa8-a54b-af92570ae5c1","text":"Is it good?","source":"Orca","at":1796049386819},{"id":"9bc7a4d9-987f-45c9-812b-abf34fc22f53","text":"15:59\nthinkinfast case revamp\nPause\nComplete","source":"Orca","at":1796048581599}]"#;
    const NOTES: &str = r#"{"notes":[{"id":"cc2eb0d9-8552-47e9-83a2-054de2de223f","markdown":"dick dick","createdAt":1796049221964,"updatedAt":1796049229945,"pinnedAt":1796049230896,"deletedAt":null,"openedAt":1796049221979},{"id":"1aff5885-8f92-481a-9b0b-103be670b207","markdown":"yo hohoh","createdAt":1795846866364,"updatedAt":1795846866364,"pinnedAt":null,"deletedAt":null}],"currentId":"cc2eb0d9-8552-47e9-83a2-054de2de223f"}"#;
    const FOCUS: &str = r#"{"session":null,"lastSetup":{"goal":"thinkinfast","mode":"block","items":[{"type":"category","id":"social"}],"durationMs":1500000,"link":null},"categories":[],"history":[{"goal":"thinkinfast","focusedMs":311407,"startedAt":1795699866347,"completedAt":1795740758281}]}"#;
    const BOUNDS: &str = r#"{"x":40,"y":105,"width":375,"height":228}"#;

    #[test]
    fn clipboard_history_parses() {
        let s = Scratch::new();
        s.put(CLIPBOARD_FILE, CLIPS);
        let clips = read_clipboard_history(&s.0).expect("read");
        assert_eq!(clips.len(), 2);
        assert_eq!(clips[0].text, "Is it good?");
        assert_eq!(clips[0].source, "Orca");
        assert_eq!(clips[0].at, 1796049386819);
        assert_eq!(clips[1].text, "15:59\nthinkinfast case revamp\nPause\nComplete");
    }

    #[test]
    fn clipboard_history_is_lenient() {
        let s = Scratch::new();
        assert!(read_clipboard_history(&s.0).expect("missing").is_empty());
        s.put(CLIPBOARD_FILE, r#"{"not":"an array"}"#);
        assert!(read_clipboard_history(&s.0).expect("object").is_empty());
        s.put(CLIPBOARD_FILE, r#"[{"id":"a","text":"ok","at":1},{"bad":true},{"id":"b","text":"no source","at":2}]"#);
        let clips = read_clipboard_history(&s.0).expect("mixed");
        assert_eq!(clips.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(clips[0].source, "");
        s.put(CLIPBOARD_FILE, "not json at all");
        assert!(read_clipboard_history(&s.0).is_err());
    }

    #[test]
    fn notes_parse() {
        let s = Scratch::new();
        s.put(NOTES_FILE, NOTES);
        let db = read_notes(&s.0).expect("read").expect("some");
        assert_eq!(db.current_id.as_deref(), Some("cc2eb0d9-8552-47e9-83a2-054de2de223f"));
        assert_eq!(db.notes.len(), 2);
        let a = &db.notes[0];
        assert_eq!(a.markdown, "dick dick");
        assert_eq!(a.created_at, 1796049221964);
        assert_eq!(a.updated_at, 1796049229945);
        assert_eq!(a.pinned_at, Some(1796049230896));
        assert_eq!(a.deleted_at, None);
        assert_eq!(a.opened_at, Some(1796049221979));
        assert_eq!(db.notes[1].opened_at, None);
        assert_eq!(db.notes[1].pinned_at, None);
    }

    #[test]
    fn notes_edge_cases() {
        let s = Scratch::new();
        assert!(read_notes(&s.0).expect("missing").is_none());
        s.put(NOTES_FILE, r#"{"notes":"nope"}"#);
        assert!(read_notes(&s.0).expect("bad notes").is_none());
        s.put(NOTES_FILE, r#"{"notes":[{"id":"x"},{"id":"y","markdown":"","createdAt":1,"updatedAt":2,"pinnedAt":null,"deletedAt":5}]}"#);
        let db = read_notes(&s.0).expect("read").expect("some");
        assert_eq!(db.notes.len(), 1, "entry without required fields is skipped");
        assert_eq!(db.notes[0].deleted_at, Some(5));
        assert_eq!(db.current_id, None);
    }

    #[test]
    fn notes_serialise_back_to_the_electron_shape() {
        let s = Scratch::new();
        s.put(NOTES_FILE, NOTES);
        let db = read_notes(&s.0).expect("read").expect("some");
        let v = serde_json::to_value(&db).expect("ser");
        assert_eq!(v["currentId"], "cc2eb0d9-8552-47e9-83a2-054de2de223f");
        assert_eq!(v["notes"][0]["pinnedAt"], 1796049230896_i64);
        assert!(v["notes"][1].get("openedAt").is_none(), "absent stays absent");
        assert!(v["notes"][1]["pinnedAt"].is_null());
    }

    #[test]
    fn notes_window_bounds() {
        let s = Scratch::new();
        assert!(read_notes_window(&s.0).expect("missing").is_none());
        s.put(NOTES_WINDOW_FILE, BOUNDS);
        // 375 x 228 is above the 320 x 220 minimum
        assert_eq!(read_notes_window(&s.0).expect("read"), Some(WindowBounds { x: 40, y: 105, width: 375, height: 228 }));
        s.put(NOTES_WINDOW_FILE, r#"{"x":0,"y":0,"width":100,"height":100}"#);
        assert!(read_notes_window(&s.0).expect("small").is_none());
    }

    #[test]
    fn focus_parses_real_file() {
        let s = Scratch::new();
        s.put(FOCUS_FILE, FOCUS);
        let db = read_focus(&s.0).expect("read").expect("some");
        assert!(db.session.is_none());
        let setup = db.last_setup.expect("lastSetup");
        assert_eq!(setup.goal, "thinkinfast");
        assert_eq!(setup.mode, FocusMode::Block);
        assert_eq!(setup.items, vec![FocusItem::Category { id: "social".into() }]);
        assert_eq!(setup.duration_ms, Some(1_500_000));
        assert_eq!(setup.link, None);
        assert!(db.categories.is_empty());
        assert_eq!(db.history.len(), 1);
        assert_eq!(db.history[0].focused_ms, 311407);
        assert_eq!(db.history[0].started_at, 1795699866347);
        assert_eq!(db.history[0].completed_at, 1795740758281);
    }

    #[test]
    fn focus_session_with_every_item_type() {
        let s = Scratch::new();
        s.put(
            FOCUS_FILE,
            r#"{"session":{"id":"s1","goal":"write","mode":"allow","items":[
                {"type":"app","name":"Code","exe":"code"},
                {"type":"website","domain":"github.com","titles":["GitHub"]},
                {"type":"website","domain":"x.com"},
                {"type":"category","id":"news"}],
              "durationMs":null,"link":{"noteId":"n1","task":"ship it"},
              "startedAt":10,"accumulatedMs":500,"runningSince":null,"status":"paused","pausedUntil":99,"inTaskbar":true},
             "categories":[{"id":"c1","name":"Mine","icon":"users","builtin":false,"items":[{"type":"app","name":"Steam","exe":"steam"}]}]}"#,
        );
        let db = read_focus(&s.0).expect("read").expect("some");
        let sess = db.session.expect("session");
        assert_eq!(sess.id, "s1");
        assert_eq!(sess.setup.mode, FocusMode::Allow);
        assert_eq!(sess.setup.duration_ms, None);
        assert_eq!(sess.setup.link, Some(FocusLink { note_id: "n1".into(), task: Some("ship it".into()) }));
        assert_eq!(sess.status, FocusStatus::Paused);
        assert_eq!(sess.paused_until, Some(99));
        assert!(sess.in_taskbar);
        assert_eq!(sess.running_since, None);
        assert_eq!(sess.setup.items.len(), 4);
        assert_eq!(sess.setup.items[0], FocusItem::App { name: "Code".into(), exe: "code".into() });
        assert_eq!(sess.setup.items[1], FocusItem::Website { domain: "github.com".into(), titles: vec!["GitHub".into()] });
        assert_eq!(sess.setup.items[2], FocusItem::Website { domain: "x.com".into(), titles: vec![] });
        assert_eq!(db.categories[0].name, "Mine");
        assert!(db.history.is_empty());
    }

    #[test]
    fn completed_session_is_dropped_like_electron_does() {
        let s = Scratch::new();
        s.put(
            FOCUS_FILE,
            r#"{"session":{"id":"s","goal":"g","mode":"block","items":[],"durationMs":60000,"startedAt":1,"accumulatedMs":60000,"runningSince":null,"status":"completed","pausedUntil":null,"inTaskbar":false,"completedAt":2,"autoCompleted":true}}"#,
        );
        let db = read_focus(&s.0).expect("read").expect("some");
        assert!(db.session.is_none());
        assert!(db.last_setup.is_none());
    }

    #[test]
    fn focus_missing_file_and_corrupt_file() {
        let s = Scratch::new();
        assert!(read_focus(&s.0).expect("missing").is_none());
        s.put(FOCUS_FILE, "{oops");
        assert!(read_focus(&s.0).is_err());
    }

    #[test]
    fn read_all_collects_errors_and_keeps_going() {
        let s = Scratch::new();
        s.put(CLIPBOARD_FILE, CLIPS);
        s.put(NOTES_FILE, "garbage");
        s.put(NOTES_WINDOW_FILE, BOUNDS);
        s.put(FOCUS_FILE, FOCUS);
        let all = read_all(&s.0);
        assert_eq!(all.clips.len(), 2);
        assert!(all.notes.is_none());
        assert!(all.notes_window.is_some());
        assert!(all.focus.is_some());
        assert_eq!(all.errors.len(), 1);
        assert!(all.errors[0].starts_with("notes.json:"), "{:?}", all.errors);
    }

    #[test]
    fn note_image_path_joins() {
        assert_eq!(note_image_path(Path::new("C:\\e"), "a.png"), PathBuf::from("C:\\e").join("note-images").join("a.png"));
    }

    /// Smoke test against the machine's real Electron data, if there is any. Only reads.
    #[test]
    fn real_electron_files_parse_if_present() {
        let Some(dir) = electron_dir() else { return };
        if !dir.is_dir() {
            return;
        }
        let all = read_all(&dir);
        assert!(all.errors.is_empty(), "{:?}", all.errors);
    }
}
