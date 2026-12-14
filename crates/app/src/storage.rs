//! Loading at start-up (with the one-time read-only import from the Electron app) and debounced
//! saving on a writer thread. Nothing here runs on the UI thread.
//!
//! Files in `%APPDATA%\raycast-rune` (same names and shapes as Electron's userData, PARITY
//! "userData files"): `clipboard-history.json`, `focus.json`, `notes.json`, `notes-window.json`,
//! `note-images\`. Electron kept favourites, usage, dock geometry and the Notes zoom / format-bar
//! prefs in Chromium Local Storage; here they are `favorites.json`, `usage.json`,
//! `dock-geometry.json` (the `raycast-clone:dock-geometry-v2` value) and `notes-prefs.json`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use app_core::favorites::Favorites;
use app_core::import::{self, Clip};
use app_core::store;
use app_core::usage::Usage;
use focus_engine::FocusDb;
use notes_model::NotesDb;
use serde::{Deserialize, Serialize};

pub const CLIPS: &str = import::CLIPBOARD_FILE;
pub const FOCUS: &str = import::FOCUS_FILE;
pub const NOTES: &str = import::NOTES_FILE;
pub const NOTES_WINDOW: &str = import::NOTES_WINDOW_FILE;
pub const FAVORITES: &str = "favorites.json";
pub const USAGE: &str = "usage.json";
pub const DOCK_GEOMETRY: &str = "dock-geometry.json";
pub const NOTES_PREFS: &str = "notes-prefs.json";
pub const NOTE_IMAGES: &str = import::NOTE_IMAGES_DIR;

/// Debounces from the Electron writers.
pub const CLIPS_DEBOUNCE: Duration = Duration::from_millis(800); // main.cjs:276
pub const FOCUS_DEBOUNCE: Duration = Duration::from_millis(300); // focus.cjs:166
pub const NOTES_DEBOUNCE: Duration = Duration::from_millis(400); // notes.cjs:55
pub const BOUNDS_DEBOUNCE: Duration = Duration::from_millis(500); // notes.cjs:110
/// Renderer `localStorage` writes were synchronous; a short debounce keeps drags cheap.
pub const PREFS_DEBOUNCE: Duration = Duration::from_millis(300);

/// `notes-window.json`: `{ x, y, width, height }` (notes.cjs:111-119), logical points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotesPrefs {
    pub zoom: f32,
    pub format_bar: bool,
    /// `raycast-clone:notes-glass-prefs` (NotesApp.tsx:709-727). Older files lack these.
    pub glass_transparency: u8,
    pub glass_background_only: bool,
    pub glass_click_through: bool,
}

impl Default for NotesPrefs {
    fn default() -> Self {
        let g = notes_ui::GlassPrefs::default();
        NotesPrefs {
            zoom: 1.0,
            format_bar: true,
            glass_transparency: g.transparency,
            glass_background_only: g.background_only,
            glass_click_through: g.click_through,
        }
    }
}

impl NotesPrefs {
    pub fn glass(&self) -> notes_ui::GlassPrefs {
        notes_ui::GlassPrefs {
            transparency: self.glass_transparency,
            background_only: self.glass_background_only,
            click_through: self.glass_click_through,
        }
        .clamped()
    }

    pub fn set_glass(&mut self, g: notes_ui::GlassPrefs) {
        self.glass_transparency = g.transparency;
        self.glass_background_only = g.background_only;
        self.glass_click_through = g.click_through;
    }
}

/// Everything the app starts with.
pub struct Loaded {
    pub clips: Vec<Clip>,
    pub notes: NotesDb,
    pub notes_bounds: Option<Bounds>,
    pub focus: FocusDb,
    pub favorites: Favorites,
    pub usage: Usage,
    pub dock_geometry: Option<String>,
    pub notes_prefs: NotesPrefs,
    /// The Electron files were imported on this run.
    pub imported: bool,
    pub errors: Vec<String>,
}

fn read_text(dir: &Path, file: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(file)).ok()
}

fn first_run(dir: &Path) -> bool {
    ![CLIPS, FOCUS, NOTES, NOTES_WINDOW].iter().any(|f| dir.join(f).exists())
}

/// Reads `%APPDATA%\raycast-rune`, importing from `%APPDATA%\raycast-clone` (read-only) when none
/// of the four Electron files exists here yet. Blocking; call it off the UI thread.
pub fn load(now: i64) -> Loaded {
    let mut errors = Vec::new();
    let dir = store::data_dir();
    let mut out = Loaded {
        clips: Vec::new(),
        notes: NotesDb::default(),
        notes_bounds: None,
        focus: FocusDb::default(),
        favorites: Favorites::new(),
        usage: Usage::new(),
        dock_geometry: None,
        notes_prefs: NotesPrefs::default(),
        imported: false,
        errors: Vec::new(),
    };
    let Some(dir) = dir else {
        out.errors.push("APPDATA is not set; nothing is saved".into());
        return out;
    };
    if first_run(&dir) {
        let im = import::read_all_from_electron();
        errors.extend(im.errors.iter().cloned());
        let any = !im.clips.is_empty() || im.notes.is_some() || im.focus.is_some() || im.notes_window.is_some();
        out.clips = im.clips;
        if let Some(n) = im.notes {
            // The core loader and the model share the JSON shape; go through it to keep both honest.
            match serde_json::to_string(&n) {
                Ok(json) => out.notes = NotesDb::parse(&json),
                Err(e) => errors.push(format!("notes import: {e}")),
            }
        }
        if let Some(f) = im.focus {
            match serde_json::to_string(&f) {
                Ok(json) => out.focus = FocusDb::from_json(&json),
                Err(e) => errors.push(format!("focus import: {e}")),
            }
        }
        out.notes_bounds = im.notes_window.map(|b| Bounds { x: b.x, y: b.y, width: b.width, height: b.height });
        out.imported = any;
    } else {
        match import::read_clipboard_history(&dir) {
            Ok(c) => out.clips = c,
            Err(e) => errors.push(format!("{CLIPS}: {e}")),
        }
        if let Some(t) = read_text(&dir, NOTES) {
            out.notes = NotesDb::parse(&t);
        }
        if let Some(t) = read_text(&dir, FOCUS) {
            out.focus = FocusDb::from_json(&t);
        }
        out.notes_bounds = store::load_json::<Bounds>(&dir.join(NOTES_WINDOW)).ok().flatten();
    }
    // Recently Deleted keeps notes for 30 days (notes.cjs:50).
    out.notes.purge_expired(now);
    restore_speedrun_title(&mut out.focus, &out.notes);
    if let Some(session) = &mut out.focus.session {
        let elapsed = focus_engine::elapsed(session, now);
        if let Some(run) = &mut session.speedrun
            && run.index > 0
            && run.task_started_at_elapsed_ms.is_none()
        {
            // Older builds did not save when the current task started.
            run.task_started_at_elapsed_ms = Some(elapsed);
        }
    }
    // main.cjs:257 trusts the file; keep the cap anyway.
    out.clips.truncate(MAX_CLIPS);
    out.notes_bounds = out.notes_bounds.filter(|b| b.width >= 320 && b.height >= 220);
    out.favorites = store::load_json_or_default(&dir.join(FAVORITES));
    out.usage = store::load_json_or_default(&dir.join(USAGE));
    out.dock_geometry = read_text(&dir, DOCK_GEOMETRY);
    out.notes_prefs = store::load_json_or_default(&dir.join(NOTES_PREFS));
    out.errors = errors;
    out
}

fn restore_speedrun_title(focus: &mut FocusDb, notes: &NotesDb) {
    if let Some(run) = focus.session.as_mut().and_then(|session| session.speedrun.as_mut())
        && run.list_title.is_empty()
        && let Some(note) = notes.get(&run.note_id)
    {
        run.list_title = notes_model::note_title(&note.markdown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_checklist_title_for_an_older_saved_speedrun() {
        let mut engine = focus_engine::Engine::new(FocusDb::default(), 1);
        engine.step(focus_engine::Event::StartSpeedrun {
            note_id: "note".into(),
            list_title: String::new(),
            tasks: vec!["First task".into()],
        }, 1_000).unwrap();
        let saved = engine.db().to_json();
        assert!(!saved.contains("listTitle"));
        let mut focus = FocusDb::from_json(&saved);
        let notes = NotesDb::parse(r##"{"notes":[{"id":"note","markdown":"# Release checklist\n- [ ] First task"}]}"##);
        restore_speedrun_title(&mut focus, &notes);
        let session = focus.session.unwrap();
        assert_eq!(session.goal, "First task");
        assert_eq!(session.speedrun.unwrap().list_title(), "Release checklist");
    }
}

/// main.cjs:249.
pub const MAX_CLIPS: usize = 300;

/// The data folder's `note-images`, then the Electron one (read in place, never copied).
pub fn image_path(name: &str) -> Option<PathBuf> {
    let ours = store::data_dir()?.join(NOTE_IMAGES).join(name);
    if ours.exists() {
        return Some(ours);
    }
    let theirs = import::electron_dir()?.join(NOTE_IMAGES).join(name);
    theirs.exists().then_some(theirs).or(Some(ours))
}

// ------------------------------------------------------------------ writer thread

enum Msg {
    Write { file: &'static str, bytes: Vec<u8>, delay: Duration },
    Flush(Sender<()>),
}

/// Debounced, atomic writes into the data folder on one thread. A newer write to the same file
/// replaces a pending one and restarts its timer, like `clearTimeout` + `setTimeout`.
#[derive(Clone)]
pub struct Saver {
    tx: Sender<Msg>,
}

impl Saver {
    pub fn start() -> Saver {
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("storage".into()).spawn(move || writer(rx));
        if let Err(e) = spawned {
            eprintln!("raycast-rune: storage thread failed to start: {e}");
        }
        Saver { tx }
    }

    pub fn save(&self, file: &'static str, bytes: Vec<u8>, delay: Duration) {
        let _ = self.tx.send(Msg::Write { file, bytes, delay });
    }

    pub fn save_json<T: Serialize + ?Sized>(&self, file: &'static str, value: &T, delay: Duration) {
        match serde_json::to_vec(value) {
            Ok(b) => self.save(file, b, delay),
            Err(e) => eprintln!("raycast-rune: {file}: {e}"),
        }
    }

    /// Writes everything pending now and waits (at most `timeout`).
    pub fn flush(&self, timeout: Duration) {
        let (tx, rx) = mpsc::channel();
        if self.tx.send(Msg::Flush(tx)).is_ok() {
            let _ = rx.recv_timeout(timeout);
        }
    }
}

fn write(file: &str, bytes: &[u8]) {
    let Some(path) = store::data_path(file) else { return };
    if let Err(e) = write_atomic(&path, bytes) {
        eprintln!("raycast-rune: save {file}: {e}");
    }
}

/// The bytes are JSON already (field order as serialised). Same scheme as `notes.cjs` `flush`:
/// write `<file>.tmp`, then rename over the file. Never inside the Electron folder.
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if store::is_in_electron_dir(path) {
        return Err(std::io::Error::other("refusing to write into the Electron app's folder"));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let r = std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, path));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

fn writer(rx: Receiver<Msg>) {
    let mut pending: HashMap<&'static str, (Instant, Vec<u8>)> = HashMap::new();
    loop {
        let next = pending.values().map(|(due, _)| *due).min();
        let msg = match next {
            Some(due) => rx.recv_timeout(due.saturating_duration_since(Instant::now())),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match msg {
            Ok(Msg::Write { file, bytes, delay }) => {
                pending.insert(file, (Instant::now() + delay, bytes));
            }
            Ok(Msg::Flush(done)) => {
                for (file, (_, bytes)) in pending.drain() {
                    write(file, &bytes);
                }
                let _ = done.send(());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                for (file, (_, bytes)) in pending.drain() {
                    write(file, &bytes);
                }
                return;
            }
        }
        let now = Instant::now();
        let due: Vec<&'static str> = pending.iter().filter(|(_, (d, _))| *d <= now).map(|(f, _)| *f).collect();
        for file in due {
            if let Some((_, bytes)) = pending.remove(file) {
                write(file, &bytes);
            }
        }
    }
}
