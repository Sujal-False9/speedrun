//! The notes store as a pure data model: `Note`, `NotesDb` and every operation of
//! `raycast-clone/electron/notes.cjs` (IPC handlers `notes:*` and `createNote`), plus the ordering
//! helpers of `src/notes/model.ts` and `src/native.ts` (`Note`).
//!
//! Nothing here reads the clock, generates ids or touches the disk. Callers pass `now` (Unix
//! milliseconds, like `Date.now()`) and, for [`NotesDb::create`], an id factory. Every operation
//! returns what changed so the caller can decide whether to persist and broadcast. The JSON shape is
//! the one `JSON.stringify(db)` writes to `notes.json`.

use std::cmp::Reverse;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::md::{is_blank_markdown, tick_in_markdown, utf16_len};

/// Recently Deleted keeps notes for 30 days (notes.cjs:15).
pub const DELETED_RETENTION_MS: i64 = 30 * 86_400_000;
/// Longest accepted Markdown, in UTF-16 units (notes.cjs `str(v, max = 5_000_000)`).
pub const MAX_MARKDOWN_LEN: usize = 5_000_000;
/// Longest accepted note id, in UTF-16 units (notes.cjs `str(id, 100)`).
pub const MAX_ID_LEN: usize = 100;

/// One note, with the field names `notes.json` uses (`src/native.ts` `Note`).
///
/// A `pinnedAt` or `deletedAt` of `0` counts as unset, as in JavaScript. Fields this crate does not
/// know are kept in [`Note::extra`] and written back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    #[serde(default)]
    pub markdown: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
    #[serde(default)]
    pub pinned_at: Option<i64>,
    #[serde(default)]
    pub deleted_at: Option<i64>,
    /// Set by `notes:set-current`; absent until the note has been opened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Note {
    /// A fresh, unpinned, not-deleted note.
    pub fn new(id: impl Into<String>, markdown: impl Into<String>, now: i64) -> Self {
        Self {
            id: id.into(),
            markdown: markdown.into(),
            created_at: now,
            updated_at: now,
            pinned_at: None,
            deleted_at: None,
            opened_at: None,
            extra: Map::new(),
        }
    }

    /// JavaScript truthiness of `pinnedAt`.
    pub fn is_pinned(&self) -> bool {
        self.pinned_at.is_some_and(|t| t != 0)
    }

    /// JavaScript truthiness of `deletedAt`.
    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some_and(|t| t != 0)
    }

    /// Only `&nbsp;` markers and whitespace.
    pub fn is_blank(&self) -> bool {
        is_blank_markdown(&self.markdown)
    }

    /// `openedAt ?? updatedAt`, the time Browse shows as "Opened ... ago" (Browse.tsx:90).
    pub fn last_opened(&self) -> i64 {
        self.opened_at.unwrap_or(self.updated_at)
    }
}

/// Why an operation was refused. The messages are the Electron `Error` messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotesError {
    /// `find()` in notes.cjs: "Note not found".
    NotFound,
    /// `notes:update` on a note in Recently Deleted.
    ReadOnly,
    /// `str()` in notes.cjs: wrong type or too long.
    InvalidArgument,
}

impl fmt::Display for NotesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            NotesError::NotFound => "Note not found",
            NotesError::ReadOnly => "Recently deleted notes are read-only",
            NotesError::InvalidArgument => "Invalid argument",
        })
    }
}

impl std::error::Error for NotesError {}

fn check(s: &str, max: usize) -> Result<(), NotesError> {
    if utf16_len(s) > max { Err(NotesError::InvalidArgument) } else { Ok(()) }
}

/// Result of [`NotesDb::create`].
#[derive(Debug, Clone, PartialEq)]
pub struct Created {
    pub note: Note,
    /// An existing blank note was reused (its `updatedAt` was bumped) instead of adding a new one.
    pub reused_blank: bool,
}

/// Result of [`NotesDb::update`].
#[derive(Debug, Clone, PartialEq)]
pub struct Updated {
    pub note: Note,
    /// `false` when the Markdown was identical: nothing to persist or broadcast.
    pub changed: bool,
}

/// Result of [`NotesDb::remove`].
#[derive(Debug, Clone, PartialEq)]
pub enum Removal {
    /// The note had nothing worth keeping and was dropped outright.
    Discarded,
    /// Moved to Recently Deleted (unpinned, `deletedAt` set). Holds the note as it is now.
    Trashed(Note),
}

/// Result of [`NotesDb::remove_all`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemovedAll {
    pub trashed: usize,
    pub discarded: usize,
}

/// `{ notes, currentId }`, the content of `notes.json`.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct NotesDb {
    /// Storage order: newest created first (`createNote` does `unshift`). Use [`NotesDb::sorted`] for
    /// display order.
    pub notes: Vec<Note>,
    #[serde(rename = "currentId")]
    pub current_id: Option<String>,
}

impl NotesDb {
    /// Loads like notes.cjs does at start-up: anything that is not an object with a `notes` array
    /// gives an empty database. Entries that are not valid notes (no string `id`, wrong field types)
    /// are skipped instead of kept as junk. A leading UTF-8 BOM is ignored.
    ///
    /// Does not apply the retention rule; call [`NotesDb::purge_expired`] after loading.
    pub fn parse(json: &str) -> NotesDb {
        let json = json.strip_prefix('\u{feff}').unwrap_or(json);
        let Ok(Value::Object(mut root)) = serde_json::from_str::<Value>(json) else {
            return NotesDb::default();
        };
        let Some(Value::Array(items)) = root.remove("notes") else {
            return NotesDb::default();
        };
        let notes = items.into_iter().filter_map(|v| serde_json::from_value::<Note>(v).ok()).collect();
        let current_id = match root.remove("currentId") {
            Some(Value::String(s)) => Some(s),
            _ => None,
        };
        NotesDb { notes, current_id }
    }

    /// Compact JSON like `JSON.stringify(db)`.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| r#"{"notes":[],"currentId":null}"#.to_string())
    }

    // ------------------------------------------------------------ queries

    pub fn get(&self, id: &str) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id)
    }

    /// `notes:current`.
    pub fn current_id(&self) -> Option<&str> {
        self.current_id.as_deref()
    }

    /// Active notes in stack order (model.ts `sortNotes`).
    pub fn sorted(&self) -> Vec<&Note> {
        sort_notes(&self.notes)
    }

    /// Pinned active notes, in the order they were pinned.
    pub fn pinned(&self) -> Vec<&Note> {
        self.sorted().into_iter().filter(|n| n.is_pinned()).collect()
    }

    /// Recently Deleted, most recently deleted first (Browse.tsx:40).
    pub fn deleted(&self) -> Vec<&Note> {
        let mut v: Vec<&Note> = self.notes.iter().filter(|n| n.is_deleted()).collect();
        v.sort_by_key(|n| Reverse(n.deleted_at.unwrap_or(0)));
        v
    }

    /// The note the Notes window opens on (NotesApp.tsx "First load"): the saved current note if it
    /// is still active, otherwise the first of [`NotesDb::sorted`]. `None` means the caller should
    /// create a note.
    pub fn initial_note_id(&self) -> Option<&str> {
        let active = self.sorted();
        match self.current_id.as_deref() {
            Some(last) if active.iter().any(|n| n.id == last) => Some(last),
            _ => active.first().map(|n| n.id.as_str()),
        }
    }

    // ------------------------------------------------------------ operations

    /// Drops notes deleted 30 days ago or more (notes.cjs:50). Returns how many went.
    pub fn purge_expired(&mut self, now: i64) -> usize {
        let before = self.notes.len();
        self.notes.retain(|n| !n.is_deleted() || now - n.deleted_at.unwrap_or(0) < DELETED_RETENTION_MS);
        before - self.notes.len()
    }

    /// `createNote`. With empty `markdown` an existing blank, unpinned, not-deleted note is reused
    /// instead of piling up blank pages; otherwise a note is added at the front.
    pub fn create(&mut self, markdown: &str, now: i64, new_id: impl FnOnce() -> String) -> Result<Created, NotesError> {
        check(markdown, MAX_MARKDOWN_LEN)?;
        if markdown.is_empty()
            && let Some(blank) = self.notes.iter_mut().find(|n| !n.is_deleted() && !n.is_pinned() && n.is_blank())
        {
            blank.updated_at = now;
            return Ok(Created { note: blank.clone(), reused_blank: true });
        }
        let note = Note::new(new_id(), markdown, now);
        self.notes.insert(0, note.clone());
        Ok(Created { note, reused_blank: false })
    }

    /// `notes:update`. Refuses notes in Recently Deleted.
    pub fn update(&mut self, id: &str, markdown: &str, now: i64) -> Result<Updated, NotesError> {
        let note = self.find_mut(id)?;
        check(markdown, MAX_MARKDOWN_LEN)?;
        if note.is_deleted() {
            return Err(NotesError::ReadOnly);
        }
        if note.markdown == markdown {
            return Ok(Updated { note: note.clone(), changed: false });
        }
        note.markdown = markdown.to_string();
        note.updated_at = now;
        Ok(Updated { note: note.clone(), changed: true })
    }

    /// `notes:pin`: toggles `pinnedAt`. Does not touch `updatedAt`, and (like Electron) does not check
    /// whether the note is deleted.
    pub fn toggle_pin(&mut self, id: &str, now: i64) -> Result<Note, NotesError> {
        let note = self.find_mut(id)?;
        note.pinned_at = if note.is_pinned() { None } else { Some(now) };
        Ok(note.clone())
    }

    /// `notes:delete`: a blank note is dropped, anything else goes to Recently Deleted and is unpinned.
    pub fn remove(&mut self, id: &str, now: i64) -> Result<Removal, NotesError> {
        let idx = self.find_index(id)?;
        if self.notes[idx].is_blank() {
            self.notes.remove(idx);
            return Ok(Removal::Discarded);
        }
        let note = &mut self.notes[idx];
        note.deleted_at = Some(now);
        note.pinned_at = None;
        Ok(Removal::Trashed(note.clone()))
    }

    /// `notes:delete-all`: blank active notes are dropped, the rest go to Recently Deleted.
    /// Notes already deleted keep their original `deletedAt`.
    pub fn remove_all(&mut self, now: i64) -> RemovedAll {
        let before = self.notes.len();
        self.notes.retain(|n| n.is_deleted() || !n.is_blank());
        let discarded = before - self.notes.len();
        let mut trashed = 0;
        for n in self.notes.iter_mut().filter(|n| !n.is_deleted()) {
            n.deleted_at = Some(now);
            n.pinned_at = None;
            trashed += 1;
        }
        RemovedAll { trashed, discarded }
    }

    /// `notes:restore`: clears `deletedAt` and bumps `updatedAt` so it lands on top of the stack.
    pub fn restore(&mut self, id: &str, now: i64) -> Result<Note, NotesError> {
        let note = self.find_mut(id)?;
        note.deleted_at = None;
        note.updated_at = now;
        Ok(note.clone())
    }

    /// `notes:purge`: removes a note for good. Unknown ids are not an error; returns whether a note went.
    pub fn purge(&mut self, id: &str) -> Result<bool, NotesError> {
        check(id, MAX_ID_LEN)?;
        let before = self.notes.len();
        self.notes.retain(|n| n.id != id);
        Ok(self.notes.len() != before)
    }

    /// `notes:set-current`. Returns `true` when the note exists and its `openedAt` was set (Electron
    /// broadcasts in that case). The id is stored even if no such note exists.
    pub fn set_current(&mut self, id: Option<&str>, now: i64) -> Result<bool, NotesError> {
        if let Some(id) = id {
            check(id, MAX_ID_LEN)?;
        }
        self.current_id = id.map(str::to_string);
        let Some(cur) = self.current_id.as_deref() else { return Ok(false) };
        match self.notes.iter_mut().find(|n| n.id == cur) {
            Some(note) => {
                note.opened_at = Some(now);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// notes.cjs `tickTask` without an open editor: ticks the first matching unchecked task line of an
    /// active note. Returns `true` when the note changed. An empty `task` does nothing.
    pub fn tick_task(&mut self, note_id: &str, task: &str, now: i64) -> bool {
        if task.is_empty() {
            return false;
        }
        let Some(note) = self.notes.iter_mut().find(|n| n.id == note_id && !n.is_deleted()) else {
            return false;
        };
        let next = tick_in_markdown(&note.markdown, task);
        if next == note.markdown {
            return false;
        }
        note.markdown = next;
        note.updated_at = now;
        true
    }

    fn find_index(&self, id: &str) -> Result<usize, NotesError> {
        check(id, MAX_ID_LEN)?;
        self.notes.iter().position(|n| n.id == id).ok_or(NotesError::NotFound)
    }

    fn find_mut(&mut self, id: &str) -> Result<&mut Note, NotesError> {
        let idx = self.find_index(id)?;
        Ok(&mut self.notes[idx])
    }
}

/// Active notes in stack order: pinned first (in the order they were pinned), then most recently
/// edited (model.ts `sortNotes`).
pub fn sort_notes(notes: &[Note]) -> Vec<&Note> {
    let active = notes.iter().filter(|n| !n.is_deleted());
    let mut pinned: Vec<&Note> = active.clone().filter(|n| n.is_pinned()).collect();
    pinned.sort_by_key(|n| n.pinned_at.unwrap_or(0));
    let mut rest: Vec<&Note> = active.filter(|n| !n.is_pinned()).collect();
    rest.sort_by_key(|n| Reverse(n.updated_at));
    pinned.extend(rest);
    pinned
}

/// Formats 16 random bytes as a version 4 UUID string, like `crypto.randomUUID()`
/// (`xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx`). The caller supplies the randomness.
pub fn uuid_v4_from_bytes(mut b: [u8; 16]) -> String {
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: Vec<String> = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", h[0..4].concat(), h[4..6].concat(), h[6..8].concat(), h[8..10].concat(), h[10..16].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(notes: Vec<Note>) -> NotesDb {
        NotesDb { notes, current_id: None }
    }

    fn n(id: &str, md: &str, updated: i64) -> Note {
        Note::new(id, md, updated)
    }

    fn ids(v: &[&Note]) -> Vec<String> {
        v.iter().map(|n| n.id.clone()).collect()
    }

    #[test]
    fn sort_pinned_then_recent() {
        let mut a = n("a", "x", 10);
        let mut b = n("b", "x", 30);
        let c = n("c", "x", 20);
        let mut d = n("d", "x", 40);
        a.pinned_at = Some(200);
        b.pinned_at = Some(100);
        d.deleted_at = Some(5);
        let d = db(vec![a, b, c, d]);
        assert_eq!(ids(&d.sorted()), ["b", "a", "c"]);
        assert_eq!(ids(&d.pinned()), ["b", "a"]);
        assert_eq!(ids(&d.deleted()), ["d"]);
    }

    #[test]
    fn zero_timestamps_are_unset() {
        let mut a = n("a", "x", 1);
        a.pinned_at = Some(0);
        a.deleted_at = Some(0);
        assert!(!a.is_pinned() && !a.is_deleted());
        let mut d = db(vec![a]);
        assert_eq!(d.sorted().len(), 1);
        assert_eq!(d.toggle_pin("a", 9).map(|n| n.pinned_at), Ok(Some(9)));
    }

    #[test]
    fn create_adds_at_front_and_reuses_blank() {
        let mut d = db(vec![n("old", "text", 1)]);
        let c = d.create("hello", 5, || "new".into()).unwrap();
        assert!(!c.reused_blank);
        assert_eq!(d.notes[0].id, "new");
        assert_eq!((c.note.created_at, c.note.updated_at, c.note.pinned_at, c.note.deleted_at), (5, 5, None, None));

        // an empty create makes a blank, a second empty create reuses it
        let c1 = d.create("", 6, || "blank".into()).unwrap();
        assert!(!c1.reused_blank);
        let c2 = d.create("", 9, || unreachable!()).unwrap();
        assert!(c2.reused_blank);
        assert_eq!(c2.note.id, "blank");
        assert_eq!(c2.note.updated_at, 9);
        assert_eq!(d.notes.len(), 3);
        // reuse only applies to an empty request
        let c3 = d.create("more", 10, || "m".into()).unwrap();
        assert!(!c3.reused_blank);
        // &nbsp;-only notes count as blank; pinned and deleted blanks do not
        let mut e = db(vec![n("p", "&nbsp;", 1), n("q", "  ", 1), n("r", "", 1)]);
        e.notes[0].pinned_at = Some(1);
        e.notes[1].deleted_at = Some(1);
        assert_eq!(e.create("", 2, || unreachable!()).unwrap().note.id, "r");
    }

    #[test]
    fn create_rejects_huge_markdown() {
        let mut d = db(vec![]);
        let big = "x".repeat(MAX_MARKDOWN_LEN + 1);
        assert_eq!(d.create(&big, 1, || "x".into()).unwrap_err(), NotesError::InvalidArgument);
        assert!(d.notes.is_empty());
    }

    #[test]
    fn update_rules() {
        let mut d = db(vec![n("a", "one", 1), n("b", "two", 1)]);
        d.notes[1].deleted_at = Some(3);
        let u = d.update("a", "one", 9).unwrap();
        assert!(!u.changed);
        assert_eq!(u.note.updated_at, 1);
        let u = d.update("a", "uno", 9).unwrap();
        assert!(u.changed);
        assert_eq!((u.note.markdown.as_str(), u.note.updated_at), ("uno", 9));
        assert_eq!(d.update("b", "x", 9).unwrap_err(), NotesError::ReadOnly);
        assert_eq!(d.update("zzz", "x", 9).unwrap_err(), NotesError::NotFound);
        assert_eq!(d.update(&"i".repeat(101), "x", 9).unwrap_err(), NotesError::InvalidArgument);
        assert_eq!(NotesError::ReadOnly.to_string(), "Recently deleted notes are read-only");
    }

    #[test]
    fn pin_toggles_without_touching_updated_at() {
        let mut d = db(vec![n("a", "x", 1)]);
        assert_eq!(d.toggle_pin("a", 7).unwrap().pinned_at, Some(7));
        assert_eq!(d.get("a").map(|n| n.updated_at), Some(1));
        assert_eq!(d.toggle_pin("a", 8).unwrap().pinned_at, None);
        assert_eq!(d.toggle_pin("nope", 8).unwrap_err(), NotesError::NotFound);
    }

    #[test]
    fn remove_trashes_or_discards() {
        let mut d = db(vec![n("a", "keep", 1), n("b", "&nbsp;\n", 1), n("c", "keep too", 1)]);
        d.notes[0].pinned_at = Some(4);
        match d.remove("a", 50).unwrap() {
            Removal::Trashed(note) => assert_eq!((note.deleted_at, note.pinned_at), (Some(50), None)),
            other => panic!("{other:?}"),
        }
        assert_eq!(d.remove("b", 50).unwrap(), Removal::Discarded);
        assert!(d.get("b").is_none());
        assert_eq!(d.notes.len(), 2);
        assert_eq!(d.remove("b", 50).unwrap_err(), NotesError::NotFound);
        // removing again re-stamps deletedAt, like Electron
        assert!(matches!(d.remove("a", 60).unwrap(), Removal::Trashed(n) if n.deleted_at == Some(60)));
    }

    #[test]
    fn remove_all_keeps_old_deleted_timestamps() {
        let mut d = db(vec![n("a", "x", 1), n("b", "", 1), n("c", "y", 1), n("d", "", 1), n("e", "z", 1)]);
        d.notes[2].pinned_at = Some(3);
        d.notes[3].deleted_at = Some(10); // blank but already deleted: kept
        d.notes[4].deleted_at = Some(20);
        let r = d.remove_all(100);
        assert_eq!(r, RemovedAll { trashed: 2, discarded: 1 });
        assert_eq!(d.notes.iter().map(|n| (n.id.as_str(), n.deleted_at)).collect::<Vec<_>>(), [("a", Some(100)), ("c", Some(100)), ("d", Some(10)), ("e", Some(20))]);
        assert!(d.notes.iter().all(|n| !n.is_pinned()));
    }

    #[test]
    fn restore_and_purge() {
        let mut d = db(vec![n("a", "x", 1)]);
        d.notes[0].deleted_at = Some(5);
        let r = d.restore("a", 77).unwrap();
        assert_eq!((r.deleted_at, r.updated_at), (None, 77));
        assert_eq!(d.restore("zz", 1).unwrap_err(), NotesError::NotFound);
        assert_eq!(d.purge("a"), Ok(true));
        assert_eq!(d.purge("a"), Ok(false));
        assert_eq!(d.purge(&"i".repeat(101)), Err(NotesError::InvalidArgument));
    }

    #[test]
    fn current_note_and_opened_at() {
        let mut d = db(vec![n("a", "x", 1), n("b", "y", 2)]);
        assert_eq!(d.set_current(Some("a"), 40), Ok(true));
        assert_eq!(d.current_id(), Some("a"));
        assert_eq!(d.get("a").and_then(|n| n.opened_at), Some(40));
        assert_eq!(d.set_current(Some("gone"), 41), Ok(false));
        assert_eq!(d.current_id(), Some("gone"));
        assert_eq!(d.set_current(None, 42), Ok(false));
        assert_eq!(d.current_id(), None);
        assert_eq!(d.get("a").map(Note::last_opened), Some(40));
        assert_eq!(d.get("b").map(Note::last_opened), Some(2));
    }

    #[test]
    fn initial_note() {
        let mut d = db(vec![n("a", "x", 1), n("b", "y", 2), n("c", "z", 3)]);
        assert_eq!(d.initial_note_id(), Some("c"));
        d.current_id = Some("a".into());
        assert_eq!(d.initial_note_id(), Some("a"));
        d.notes[0].deleted_at = Some(1);
        assert_eq!(d.initial_note_id(), Some("c"));
        d.current_id = Some("unknown".into());
        assert_eq!(d.initial_note_id(), Some("c"));
        assert_eq!(db(vec![]).initial_note_id(), None);
    }

    #[test]
    fn retention_is_thirty_days() {
        let now = 100 * 86_400_000;
        let mut d = db(vec![n("fresh", "x", 1), n("edge", "x", 1), n("old", "x", 1), n("live", "x", 1)]);
        d.notes[0].deleted_at = Some(now - DELETED_RETENTION_MS + 1);
        d.notes[1].deleted_at = Some(now - DELETED_RETENTION_MS); // exactly 30 days: gone
        d.notes[2].deleted_at = Some(now - DELETED_RETENTION_MS - 5);
        assert_eq!(d.purge_expired(now), 2);
        assert_eq!(d.notes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["fresh", "live"]);
    }

    #[test]
    fn tick_task_on_store() {
        let mut d = db(vec![n("a", "T\n\n- [ ] one\n- [ ] two", 1)]);
        assert!(d.tick_task("a", "two", 9));
        assert_eq!(d.notes[0].markdown, "T\n\n- [ ] one\n- [x] two");
        assert_eq!(d.notes[0].updated_at, 9);
        assert!(!d.tick_task("a", "two", 10));
        assert!(!d.tick_task("a", "", 10));
        assert!(!d.tick_task("zz", "one", 10));
        d.notes[0].deleted_at = Some(1);
        assert!(!d.tick_task("a", "one", 10));
    }

    #[test]
    fn parse_is_lenient() {
        assert_eq!(NotesDb::parse(""), NotesDb::default());
        assert_eq!(NotesDb::parse("[]"), NotesDb::default());
        assert_eq!(NotesDb::parse(r#"{"notes":{}}"#), NotesDb::default());
        let d = NotesDb::parse("\u{feff}{\"notes\":[{\"id\":\"a\",\"markdown\":\"x\"},{\"nope\":1},5],\"currentId\":7}");
        assert_eq!(d.notes.len(), 1);
        assert_eq!(d.notes[0].id, "a");
        assert_eq!(d.current_id, None);
    }

    #[test]
    fn unknown_fields_survive() {
        let json = r#"{"notes":[{"id":"a","markdown":"x","createdAt":1,"updatedAt":2,"pinnedAt":null,"deletedAt":null,"color":"red"}],"currentId":null}"#;
        let d = NotesDb::parse(json);
        assert_eq!(d.notes[0].extra.get("color"), Some(&Value::String("red".into())));
        assert_eq!(d.to_json(), json);
    }

    #[test]
    fn uuid_shape() {
        let u = uuid_v4_from_bytes([0xff; 16]);
        assert_eq!(u, "ffffffff-ffff-4fff-bfff-ffffffffffff");
        let u = uuid_v4_from_bytes([0; 16]);
        assert_eq!(u, "00000000-0000-4000-8000-000000000000");
    }

    /// Same shapes as the real file: pinned note, `openedAt` present and absent, `&nbsp;` tail,
    /// blank-paragraph gaps, tasks, trailing spaces.
    const FIXTURE: &str = include_str!("../tests/fixtures/notes.json");

    #[test]
    fn fixture_round_trips_byte_for_byte() {
        let d = NotesDb::parse(FIXTURE.trim_end());
        assert_eq!(d.notes.len(), 6);
        assert_eq!(d.current_id(), Some("11111111-0000-4000-8000-000000000001"));
        assert_eq!(d.to_json(), FIXTURE.trim_end());
        // the first note is pinned, has openedAt; one note lacks openedAt entirely
        assert!(d.notes[0].is_pinned());
        assert!(d.notes.iter().any(|n| n.opened_at.is_none()));
        assert!(!d.to_json().contains("\"openedAt\":null"));
    }

    #[test]
    fn real_notes_json_round_trips() {
        let Some(appdata) = std::env::var_os("APPDATA") else { return };
        let path = std::path::Path::new(&appdata).join("raycast-clone").join("notes.json");
        let Ok(text) = std::fs::read_to_string(path) else { return };
        let d = NotesDb::parse(&text);
        let again: Value = serde_json::from_str(&d.to_json()).unwrap();
        let orig: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(again, orig);
        assert_eq!(d.to_json(), text.trim_end());
    }
}
