//! The process-wide wiring: every window's handle plus the channel to the coordinator thread.
//! Rune hooks are plain `fn` pointers, so they reach these through one `OnceLock`.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use dock::{DockAction, DockState};
use focus_ui::{BlockedScreen, FocusBar, FocusUiAction, GlowOverlay};
use launcher::{LauncherState, Outgoing};
use notes_model::NotesDb;
use notes_ui::{NotesAction, NotesState};
use rune::{AppHandle, OverlayHandle, PowerEvent, WindowHandle, WindowPlacement};

use crate::completion::CompletionToast;

/// Everything the coordinator thread hears.
pub enum Cmd {
    /// The first overlay exists: start the services (S-25). Carries the primary display's work
    /// area in points, read on the UI thread.
    Start(Option<focus_ui::window::Area>),
    LauncherToggle,
    LauncherShow,
    HistoryFiles(String),
    HistoryDock,
    LauncherBlur,
    Launcher(Outgoing),
    DockToggle,
    Dock(DockAction),
    LauncherSpeedrun { request_id: u64, note_id: String, list_title: String, tasks: Vec<String> },
    FocusUi(FocusUiAction),
    DismissFocusCompletion(std::time::Instant),
    Notes(Option<u64>, NotesAction),
    /// The notes store after a change (persist + broadcast).
    NotesDb(NotesDb),
    SpeedrunNoteTickSettled,
    SpeedrunResults(String),
    SpeedrunSourceNote(String),
    NotesPlacement(WindowPlacement),
    /// Ask the coordinator to make the Notes content this size (points); it allows for the frame
    /// Windows adds to runtime resizes (see `Core::notes_resize`).
    NotesResize(i32, i32),
    Power(PowerEvent),
    Clip(win32::Clip),
    AppsIndexed(Vec<win32::App>),
    FilesIndexed(win32::FileIndex),
    FileResults { query: String, hits: Vec<win32::FileHit> },
    Running(Vec<win32::RunningApp>),
    Tray(String),
    TrayActivate,
    BreakNotificationClicked,
    /// The Notes window flushed its editor for quitting.
    QuitFlushed(NotesDb),
}

/// Window flags the coordinator reads (main.cjs `win.isVisible()` / `isFocused()`).
#[derive(Default)]
pub struct Flags {
    pub launcher_focused: AtomicBool,
    pub notes_focused: AtomicBool,
}

impl Flags {
    pub fn get(b: &AtomicBool) -> bool {
        b.load(Ordering::Relaxed)
    }
    pub fn set(b: &AtomicBool, v: bool) {
        b.store(v, Ordering::Relaxed);
    }
}

pub struct Hub {
    pub tx: Sender<Cmd>,
    pub launcher: AppHandle<LauncherState>,
    pub notes: AppHandle<NotesState>,
    pub notes_win: WindowHandle,
    pub dock: OverlayHandle<DockState>,
    pub bar: OverlayHandle<FocusBar>,
    pub glow: OverlayHandle<GlowOverlay>,
    pub completion: OverlayHandle<CompletionToast>,
    pub speedrun_feedback: OverlayHandle<crate::speedrun_feedback::View>,
    pub speedrun_history: AppHandle<crate::speedrun_history::History>,
    pub speedrun_history_win: WindowHandle,
    pub speedrun_screen: OverlayHandle<crate::speedrun_screen::Screen>,
    pub blocked: OverlayHandle<BlockedScreen>,
    pub board: OverlayHandle<notes_ui::BoardOptions>,
    pub tab_preview: OverlayHandle<Option<notes_ui::TabDragPreview>>,
    pub flags: Flags,
}

static HUB: OnceLock<Hub> = OnceLock::new();

pub fn install(hub: Hub) {
    if HUB.set(hub).is_err() {
        eprintln!("raycast-rune: hub installed twice");
    }
}

pub fn hub() -> Option<&'static Hub> {
    HUB.get()
}

pub fn send(cmd: Cmd) {
    if let Some(h) = HUB.get() {
        let _ = h.tx.send(cmd);
    }
}

// ------------------------------------------------------------------ drains (UI thread)

/// Forwards what the launcher asked for since the last call.
pub fn drain_launcher(s: &mut LauncherState) {
    for o in s.take_actions() {
        send(Cmd::Launcher(o));
    }
}

/// Forwards what the Notes window asked for; store changes go with a snapshot of the store.
pub fn drain_notes(s: &mut NotesState) -> bool {
    let mut store_changed = false;
    let mut pending = Vec::new();
    let mut preview = None;
    for a in s.take_actions() {
        match a {
            NotesAction::Save { .. } | NotesAction::StoreChanged => store_changed = true,
            NotesAction::TabDragPreview(state) => preview = Some(state),
            other => pending.push(other),
        }
    }
    let updated = crate::note_windows::sync(s, store_changed);
    crate::note_windows::publish_tab_strip(s);
    if let Some(preview) = preview {
        crate::note_windows::show_tab_preview(s.detached_window, preview);
    }
    for a in pending {
        match a {
            NotesAction::DropTabOutside { id, position, detach } => {
                crate::note_windows::drop_tab(s, id, position, detach);
            }
            other => send(Cmd::Notes(s.detached_window, other)),
        }
    }
    updated
}
