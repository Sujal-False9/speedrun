//! The coordinator thread: Electron's main process. It owns the Focus engine, clipboard history,
//! the app and file indexes, the foreground-window target, the tray and the save timers, and
//! talks to the windows only through their handles (`AppHandle::update`, `OverlayHandle::update`).

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// A pinned board springs to the work area's top-left corner, this many points in.
const PIN_INSET: f32 = 24.0;

use app_core::clock::now_ms;
use app_core::import::Clip;
use focus_engine::{Effect, Engine, Event, FocusDb, GlowColor, NotifyAction, Status, ToggleOutcome};
use focus_ui::window::Area;
use rune::{DisplayTarget, OverlayPlacement, Tray};

use crate::hub::{self, Cmd, Flags, Hub};
use crate::shell::{self, NotesPlace};
use crate::storage::{self, Bounds, NotesPrefs, Saver};
use crate::tray;

/// main.cjs:20 and dock.cjs:9, as Electron spells them (shown in the tray and the dock).
pub struct Hotkeys {
    pub launcher: Vec<&'static str>,
    pub dock: &'static str,
}

impl Hotkeys {
    /// `--prod-hotkeys`: Electron's real combos. main.cjs tries `HOTKEYS` in order and keeps the
    /// first that registers; the dock registers `Control+Alt+D` before it (main.cjs:599-610).
    pub fn prod() -> Hotkeys {
        Hotkeys { launcher: vec!["Alt+D", "Alt+Space", "Alt+Shift+Space", "Control+Alt+Space"], dock: "Control+Alt+D" }
    }

    /// Dev build (AGENTS.md): Shift added so both apps can run side by side.
    pub fn dev() -> Hotkeys {
        Hotkeys { launcher: vec!["Control+Alt+Shift+Space"], dock: "Control+Alt+Shift+D" }
    }
}

/// What a Notes show tells the editor (`notes:command`).
pub enum NotesMsg {
    New,
    Open(String),
}

struct PendingSpeedrun {
    due: Instant,
    countdown_started: bool,
    note_id: String,
    list_title: String,
    tasks: Vec<String>,
}

pub struct Core {
    pub(crate) rx: Receiver<Cmd>,
    pub(crate) saver: Saver,
    pub(crate) engine: Engine,
    pub(crate) spotify: Arc<crate::spotify::SpotifyClient>,
    pub(crate) clips: Vec<Clip>,
    pub(crate) apps: Arc<Vec<win32::App>>,
    pub(crate) apps_at: Option<Instant>,
    pub(crate) apps_loading: bool,
    pub(crate) files: Option<Arc<win32::FileIndex>>,
    pub(crate) files_building: bool,
    /// The window in front when the launcher opened (main.cjs:35).
    pub(crate) target: Option<win32::Foreground>,
    pub(crate) hidden_at: i64,
    pub(crate) hotkeys: Hotkeys,
    pub(crate) launcher_hotkey: Option<String>,
    pub(crate) dock_hotkey: Option<String>,
    pub(crate) tray: Option<Tray>,
    pub(crate) clip_watcher: Option<win32::ClipboardWatcher>,
    pub(crate) started: bool,
    pub(crate) glow_hide_at: Option<Instant>,
    completion_hide_at: Option<Instant>,
    speedrun_feedback: crate::speedrun_feedback::Feedback,
    speedrun_screen_hide_at: Option<Instant>,
    pending_speedrun: Option<PendingSpeedrun>,
    pending_speedrun_note_ticks: usize,
    pub(crate) next_tick: Instant,
    pub(crate) next_tooltip: Instant,
    pub(crate) next_files: Option<Instant>,
    pub(crate) bar_sync_at: Option<Instant>,
    pub(crate) dock_overlay: bool,
    pub(crate) notes_bounds: Option<Bounds>,
    pub(crate) notes_placed: bool,
    pub(crate) in_dock_layout: bool,
    pub(crate) before_dock: Option<Bounds>,
    pub(crate) notes_size_req: Option<(i32, i32, Instant, bool, u8)>,
    /// What runtime resizes of the Notes window add (see `notes_resize`), in points.
    pub(crate) notes_overshoot: (i32, i32),
    /// While the pinned board lets the mouse through: its controls' rect, in window points.
    pub(crate) notes_click: Option<Option<[f32; 4]>>,
    pub(crate) next_click_check: Option<Instant>,
    /// The Notes bounds before a pinned board shrank to its content.
    pub(crate) notes_pre_pin: Option<Bounds>,
    /// The running Notes size animation, and the content size last placed (points).
    pub(crate) notes_anim: Option<crate::anim::FrameSpring>,
    pub(crate) notes_frame_now: Option<crate::anim::Frame>,
    /// The Notes window's display work area, logical points, from its last placement.
    pub(crate) notes_work_area: Option<((f64, f64), (f32, f32))>,
    pub(crate) bar_pos: Option<(f32, f32)>,
    pub(crate) bar_moved: bool,
    pub(crate) bar_shown: bool,
    pub(crate) primary_wa: Option<Area>,
    pub(crate) notes_prefs: NotesPrefs,
    pub(crate) quit_deadline: Option<Instant>,
    pub(crate) notify_seq: u64,
    pub(crate) pid: u32,
}

pub fn hub() -> &'static Hub {
    match hub::hub() {
        Some(h) => h,
        // `main` installs the hub before it spawns this thread.
        None => unreachable!("hub not installed"),
    }
}

/// `str(v, max)` (main.cjs:501-504), counted in UTF-16 units like JavaScript.
pub fn check_len(v: &str, max: usize) -> Result<(), String> {
    if v.encode_utf16().count() > max { Err("Invalid argument".into()) } else { Ok(()) }
}

pub fn new_uuid() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut bytes = [0u8; 16];
    for (i, chunk) in bytes.chunks_mut(8).enumerate() {
        let mut h = RandomState::new().build_hasher();
        h.write_usize(i);
        h.write_i64(now_ms());
        chunk.copy_from_slice(&h.finish().to_le_bytes());
    }
    notes_model::uuid_v4_from_bytes(bytes)
}

impl Core {
    pub fn new(rx: Receiver<Cmd>, saver: Saver, focus: FocusDb, clips: Vec<Clip>, notes_bounds: Option<Bounds>, notes_prefs: NotesPrefs, hotkeys: Hotkeys) -> Core {
        let now = Instant::now();
        let seed = (now_ms() as u64) ^ (u64::from(std::process::id()) << 32);
        Core {
            rx,
            saver,
            engine: Engine::new(focus, seed),
            spotify: crate::spotify::SpotifyClient::load(),
            clips,
            apps: Arc::new(Vec::new()),
            apps_at: None,
            apps_loading: false,
            files: None,
            files_building: false,
            target: None,
            hidden_at: 0,
            hotkeys,
            launcher_hotkey: None,
            dock_hotkey: None,
            tray: None,
            clip_watcher: None,
            started: false,
            glow_hide_at: None,
            completion_hide_at: None,
            speedrun_feedback: Default::default(),
            speedrun_screen_hide_at: None,
            pending_speedrun: None,
            pending_speedrun_note_ticks: 0,
            next_tick: now + Duration::from_secs(1),
            next_tooltip: now + Duration::from_secs(5),
            next_files: None,
            bar_sync_at: None,
            dock_overlay: false,
            notes_bounds,
            notes_placed: false,
            in_dock_layout: false,
            before_dock: None,
            notes_size_req: None,
            notes_overshoot: (0, 0),
            notes_click: None,
            next_click_check: None,
            notes_pre_pin: None,
            notes_anim: None,
            notes_frame_now: None,
            notes_work_area: None,
            bar_pos: None,
            bar_moved: false,
            bar_shown: false,
            primary_wa: None,
            notes_prefs,
            quit_deadline: None,
            notify_seq: 0,
            pid: std::process::id(),
        }
    }

    pub fn run(mut self) {
        // If no overlay reports in (no GPU, say), start the services anyway.
        let start_by = Instant::now() + Duration::from_secs(2);
        loop {
            let mut due = self.next_tick.min(self.next_tooltip);
            if self.notes_anim.is_some() {
                due = due.min(Instant::now() + crate::anim::STEP);
            }
            for d in [self.glow_hide_at, self.completion_hide_at, self.speedrun_feedback.deadline, self.speedrun_screen_hide_at, self.pending_speedrun.as_ref().map(|run| run.due), self.next_files, self.bar_sync_at, self.quit_deadline, self.next_click_check].into_iter().flatten() {
                due = due.min(d);
            }
            if !self.started {
                due = due.min(start_by);
            }
            match self.rx.recv_timeout(due.saturating_duration_since(Instant::now())) {
                Ok(cmd) => {
                    if self.handle(cmd) {
                        return;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let now = Instant::now();
            if self.notes_anim.is_some() {
                self.step_notes_anim();
            }
            if !self.started && now >= start_by {
                self.start(None);
            }
            if now >= self.next_tick {
                self.next_tick = now + Duration::from_secs(1);
                self.tick();
            }
            if now >= self.next_tooltip {
                // main.cjs:456: keeps the countdown in the tooltip current.
                self.next_tooltip = now + Duration::from_secs(5);
                self.refresh_tooltip();
            }
            if self.glow_hide_at.is_some_and(|t| now >= t) {
                self.glow_hide_at = None;
                hub().glow.hide();
            }
            if let Some(deadline) = self.completion_hide_at.filter(|&t| now >= t) {
                self.dismiss_completion(deadline);
            }
            if self.speedrun_feedback.advance(now) {
                self.speedrun_feedback.show();
            }
            if self.speedrun_screen_hide_at.is_some_and(|deadline| now >= deadline) {
                self.hide_speedrun_screen();
            }
            if self.pending_speedrun.as_ref().is_some_and(|run| now >= run.due) {
                self.advance_speedrun_countdown(now);
            }
            if self.next_files.is_some_and(|t| now >= t) {
                self.next_files = Some(now + win32::FILE_INDEX_REFRESH);
                self.build_files();
            }
            if self.bar_sync_at.is_some_and(|t| now >= t) {
                self.bar_sync_at = None;
                self.sync_bar();
            }
            if let Some(hot) = self.notes_click
                && self.next_click_check.is_some_and(|t| now >= t)
            {
                self.next_click_check = Some(now + Duration::from_millis(60));
                shell::notes_click_check(hot);
            }
            if self.quit_deadline.is_some_and(|t| now >= t) {
                self.finish_quit(None);
                return;
            }
        }
    }

    /// Returns true when the app is quitting and this loop should end.
    fn handle(&mut self, cmd: Cmd) -> bool {
        match cmd {
            Cmd::Start(wa) => self.start(wa),
            Cmd::LauncherToggle => self.toggle_launcher(),
            Cmd::LauncherShow | Cmd::TrayActivate => self.show_launcher(),
            Cmd::HistoryFiles(query) => {
                hub().speedrun_history.hide();
                self.open_launcher_view(launcher::ViewId::Files, launcher::ViewParams::query(query));
            }
            Cmd::HistoryDock => {
                hub().speedrun_history.hide();
                self.show_dock();
            }
            Cmd::LauncherBlur => self.hide_launcher(),
            Cmd::Launcher(o) => self.launcher_action(o),
            Cmd::DockToggle => self.toggle_dock(),
            Cmd::Dock(a) => self.dock_action(a),
            Cmd::LauncherSpeedrun { request_id, note_id, list_title, tasks } => {
                let result = self.queue_speedrun(note_id, list_title, tasks);
                if result.is_ok() && self.dock_overlay {
                    hub().dock.update(|dock, _| dock.close());
                }
                crate::actions::reply(request_id, result.map(|_| None));
            }
            Cmd::FocusUi(a) => self.focus_ui_action(a),
            Cmd::DismissFocusCompletion(deadline) => self.dismiss_completion(deadline),
            Cmd::Notes(window, a) => self.notes_action(window, a),
            Cmd::NotesDb(db) => self.notes_db(db),
            Cmd::SpeedrunNoteTickSettled => {
                self.pending_speedrun_note_ticks = self.pending_speedrun_note_ticks.saturating_sub(1);
                self.sync_speedrun_note(&crate::note_windows::shared_notes());
            }
            Cmd::SpeedrunResults(id) => {
                self.hide_speedrun_screen();
                self.show_speedrun_history(Some(id));
            }
            Cmd::SpeedrunSourceNote(id) => {
                if crate::note_windows::shared_notes().get(&id).is_some_and(|note| !note.is_deleted()) {
                    self.show_notes(Some(NotesMsg::Open(id)), false);
                }
            }
            Cmd::NotesPlacement(p) => self.notes_placement(&p),
            Cmd::NotesResize(w, h) => self.notes_resize(w, h, true),
            Cmd::Power(ev) => match ev {
                rune::PowerEvent::WillSleep => self.focus_event(Event::Suspend),
                rune::PowerEvent::DidWake { .. } => self.focus_event(Event::Wake),
                _ => {}
            },
            Cmd::Clip(c) => self.add_clip(&c.text, &c.source),
            Cmd::AppsIndexed(apps) => self.set_apps(apps),
            Cmd::FilesIndexed(index) => {
                self.files_building = false;
                self.files = Some(Arc::new(index));
            }
            Cmd::FileResults { query, hits } => {
                let hits: Vec<launcher::FileHit> = hits.into_iter().map(crate::actions::file_hit).collect();
                hub().launcher.update(move |s, _| s.set_file_results(&query, hits));
            }
            Cmd::Running(list) => self.set_running(list),
            Cmd::Tray(id) => return self.tray_item(&id),
            Cmd::BreakNotificationClicked => self.focus_event(Event::BreakNotificationClicked),
            Cmd::QuitFlushed(db) => {
                self.finish_quit(Some(db));
                return true;
            }
        }
        false
    }

    // ------------------------------------------------------------------ start-up (S-25)

    pub fn start(&mut self, primary_wa: Option<Area>) {
        if self.started {
            return;
        }
        self.started = true;
        if primary_wa.is_some() {
            self.primary_wa = primary_wa;
        }
        self.register_hotkeys();
        let tip = tray::tooltip(self.engine.session(), now_ms(), self.launcher_hotkey.as_deref());
        self.tray = tray::start(&tip);
        self.refresh_tray();
        match win32::ClipboardWatcher::start(|c| hub::send(Cmd::Clip(c))) {
            Ok(w) => self.clip_watcher = Some(w),
            Err(e) => eprintln!("raycast-rune: clipboard watch: {e}"),
        }
        self.index_apps();
        self.build_files();
        self.next_files = Some(Instant::now() + win32::FILE_INDEX_REFRESH);
        self.sync_speedrun_note(&crate::note_windows::shared_notes());
        let sp_state = self.spotify.initial_state();
        hub().launcher.update(move |s, _| s.set_spotify_state(sp_state));
        if self.spotify.is_connected() {
            let sp = self.spotify.clone();
            std::thread::spawn(move || {
                if let Ok(pb) = sp.now_playing() {
                    hub().launcher.update(move |s, _| s.set_spotify_playback(pb));
                }
            });
        }
        // focus.cjs:543: a session restored from disk shows its bar after 1.5 s.
        if self.engine.session().is_some() {
            self.bar_sync_at = Some(Instant::now() + Duration::from_millis(focus_ui::window::RESTORE_SHOW_DELAY_MS as u64));
        }
        self.broadcast_focus();
        self.broadcast_clips();
        crate::notify::init();
        // The Notes accent stays the product red (#D72B16) rather than following the Windows accent colour.
    }

    fn register_hotkeys(&mut self) {
        let h = hub();
        let parse = |combo: &str| combo.to_ascii_lowercase().replace("control", "ctrl").parse::<rune::Shortcut>();
        let dock = self.hotkeys.dock;
        match parse(dock).map_err(|e| e.to_string()).and_then(|sc| h.launcher.register_shortcut(sc, |_, _| hub::send(Cmd::DockToggle)).map_err(|e| e.to_string())) {
            Ok(_) => self.dock_hotkey = Some(dock.to_string()),
            // dock.cjs:112: the dock is also in the tray.
            Err(e) => eprintln!("raycast-rune: dock hotkey {dock}: {e}"),
        }
        for &combo in &self.hotkeys.launcher {
            let ok = parse(combo).ok().and_then(|sc| h.launcher.register_shortcut(sc, |_, _| hub::send(Cmd::LauncherToggle)).ok());
            if ok.is_some() {
                self.launcher_hotkey = Some(combo.to_string());
                break;
            }
        }
        if self.launcher_hotkey.is_none() {
            eprintln!("Could not register any launcher hotkey");
        }
        let dock_hotkey = self.dock_hotkey.clone();
        h.dock.update(move |d, _| d.hotkey = dock_hotkey);
    }

    pub(crate) fn index_apps(&mut self) {
        if self.apps_loading {
            return;
        }
        self.apps_loading = true;
        std::thread::spawn(|| match win32::index_apps() {
            Ok(apps) => hub::send(Cmd::AppsIndexed(apps)),
            Err(e) => {
                eprintln!("Failed to load apps {e}");
                hub::send(Cmd::AppsIndexed(Vec::new()));
            }
        });
    }

    fn set_apps(&mut self, apps: Vec<win32::App>) {
        self.apps_loading = false;
        // main.cjs:144-147: a failed or empty refresh keeps serving the previous list.
        if apps.is_empty() && !self.apps.is_empty() {
            return;
        }
        self.apps_at = Some(Instant::now());
        self.apps = Arc::new(apps);
        let entries: Vec<launcher::AppEntry> = self.apps.iter().map(crate::actions::app_entry).collect();
        hub().launcher.update(move |s, _| s.set_apps(entries));
        self.refresh_running();
    }

    fn build_files(&mut self) {
        if self.files_building {
            return;
        }
        self.files_building = true;
        std::thread::spawn(|| hub::send(Cmd::FilesIndexed(win32::FileIndex::build())));
    }

    /// Running processes for the Focus app picker and the launcher's running bar.
    pub(crate) fn refresh_running(&self) {
        std::thread::spawn(|| hub::send(Cmd::Running(win32::running_apps())));
    }

    fn set_running(&mut self, list: Vec<win32::RunningApp>) {
        let exes: Vec<String> = list.iter().map(|p| p.exe.clone()).collect();
        let choices = crate::actions::app_choices(&self.apps, &list);
        hub().launcher.update(move |s, _| {
            s.set_running(exes);
            s.set_app_choices(choices);
        });
    }

    // ------------------------------------------------------------------ launcher window

    /// main.cjs `show()` (main.cjs:402-423).
    pub(crate) fn show_launcher(&mut self) {
        let fg = win32::foreground();
        self.target = fg.filter(|f| !f.hwnd.is_null() && f.pid != self.pid);
        let hidden_for = (now_ms() - self.hidden_at).max(0) as u64;
        let active = self.target.as_ref().map(|t| launcher::ActiveWindow { title: t.title.clone(), app: t.app.clone() });
        let info = launcher::ShowInfo { hidden_for_ms: hidden_for, active };
        // main.cjs:156-158: the app list refreshes in the background after 10 minutes.
        if self.apps_at.is_some_and(|t| t.elapsed() > Duration::from_secs(600)) {
            self.index_apps();
        }
        self.refresh_running();
        if self.spotify.is_connected() {
            let sp = self.spotify.clone();
            std::thread::spawn(move || {
                if let Ok(pb) = sp.now_playing() {
                    hub().launcher.update(move |s, _| s.set_spotify_playback(pb));
                }
            });
        }
        let offset = crate::sys::utc_offset_minutes();
        let h = hub();
        h.launcher.update(move |s, tx| {
            shell::place_launcher(s, tx);
            s.set_local_offset_minutes(i64::from(offset));
            s.show(info);
            hub::drain_launcher(s);
        });
        h.launcher.open();
    }

    /// main.cjs `hide()`.
    pub(crate) fn hide_launcher(&mut self) {
        let h = hub();
        if !h.launcher.is_visible() {
            return;
        }
        h.launcher.hide();
        Flags::set(&h.flags.launcher_focused, false);
        self.hidden_at = now_ms();
    }

    fn toggle_launcher(&mut self) {
        let h = hub();
        if h.launcher.is_visible() { self.hide_launcher() } else { self.show_launcher() }
    }

    /// main.cjs `openLauncherView` (main.cjs:476-479).
    pub(crate) fn open_launcher_view(&mut self, view: launcher::ViewId, params: launcher::ViewParams) {
        self.show_launcher();
        hub().launcher.update(move |s, _| {
            s.open_view(view, params);
            hub::drain_launcher(s);
        });
    }

    // ------------------------------------------------------------------ dock (dock.cjs)

    pub(crate) fn toggle_dock(&mut self) {
        if self.dock_overlay {
            hub().dock.update(|d, _| d.close());
        } else {
            self.show_dock();
        }
    }

    /// dock.cjs `show()`: hide the launcher, cover the display under the cursor, take keys.
    fn show_dock(&mut self) {
        self.hide_launcher();
        self.dock_overlay = true;
        let h = hub();
        // Both surfaces use the Windows topmost band. Keep existing Notes windows below
        // the dock so they cannot take clicks meant for an overlapping widget.
        crate::note_windows::set_always_on_top(false);
        h.dock.set_display(DisplayTarget::UnderPointer);
        h.dock.update(|d, _| d.show());
        h.dock.show();
        h.dock.request_keys();
    }

    // ------------------------------------------------------------------ Notes window (notes.cjs)

    /// notes.cjs `show(message, fromDock)`.
    pub(crate) fn show_notes(&mut self, msg: Option<NotesMsg>, from_dock: bool) {
        self.hide_launcher();
        let mut places = Vec::new();
        if !self.notes_placed {
            self.notes_placed = true;
            places.push(NotesPlace::Initial(self.notes_bounds));
        }
        if from_dock {
            if let Some(b) = self.notes_pre_pin.take() {
                self.notes_anim = None;
                hub().notes_win.set_size_limits(Some((320.0, 220.0)), None);
                if self.before_dock.is_none() {
                    self.before_dock = Some(b);
                }
            }
            if !self.in_dock_layout {
                self.in_dock_layout = true;
                self.before_dock = self.before_dock.or(self.notes_bounds);
            }
            places.push(NotesPlace::DockLayout);
        } else if self.in_dock_layout {
            self.in_dock_layout = false;
            if let Some(b) = self.before_dock.take() {
                places.push(NotesPlace::Restore(b));
            }
        }
        let h = hub();
        h.notes.update(move |s, _| {
            for p in places {
                shell::place_notes(p);
            }
            s.set_dock_context(from_dock);
            match msg {
                Some(NotesMsg::New) => s.command_new(),
                Some(NotesMsg::Open(id)) => s.command_open(&id),
                None => {}
            }
            hub::drain_notes(s);
        });
        h.notes_win.set_always_on_top(true);
        h.notes.open();
    }

    /// notes.cjs `toggle()`.
    pub(crate) fn toggle_notes(&mut self) {
        let h = hub();
        if h.notes.is_visible() && Flags::get(&h.flags.notes_focused) {
            h.notes.hide();
        } else {
            self.show_notes(None, false);
        }
    }

    /// Make the Notes content `w` x `h` points (notes.cjs:320-325, min 320 x 220). A runtime
    /// resize of this borderless window can come out larger by the frame winit thinks it has, so
    /// the learned difference is taken off every request. Only a request nothing follows quickly
    /// (`learn`: placement, the grip's release) teaches it, so a drag's stale placements can't.
    pub(crate) fn notes_resize(&mut self, w: i32, h: i32, learn: bool) {
        let (min_w, min_h) = if self.notes_pre_pin.is_some() { (notes_ui::FIT_MIN_W as i32, notes_ui::FIT_MIN_H as i32) } else { (320, 220) };
        let (w, h) = (w.max(min_w), h.max(min_h));
        // Dragging the grip takes over from a running fit animation.
        self.notes_anim = None;
        let (ow, oh) = self.notes_overshoot;
        hub().notes_win.resize_instant(((w - ow).max(1) as f32, (h - oh).max(1) as f32));
        self.notes_size_req = Some((w, h, Instant::now(), learn, 0));
    }

    /// A pinned board shrinks to its content with an animated resize, never past the size it had
    /// before pinning; unpinning springs back to that size. The fitted size isn't saved as the
    /// window's bounds.
    pub(crate) fn notes_fit(&mut self, fit: Option<[f32; 2]>) {
        let win = &hub().notes_win;
        match fit {
            Some([w, h]) => {
                let first = self.notes_pre_pin.is_none();
                if first {
                    let Some(b) = self.notes_bounds.or_else(|| {
                        self.notes_frame_now.map(|f| Bounds {
                            x: f[0].round() as i32,
                            y: f[1].round() as i32,
                            width: f[2].round() as i32,
                            height: f[3].round() as i32,
                        })
                    }) else {
                        return;
                    };
                    self.notes_pre_pin = Some(b);
                    win.set_size_limits(Some((notes_ui::FIT_MIN_W, notes_ui::FIT_MIN_H)), None);
                }
                let Some(base) = self.notes_pre_pin else { return };
                let w = (w.round() as i32).min(base.width) as f32;
                let h = (h.round() as i32).min(base.height) as f32;
                // On pinning, the board moves to the work area's top-left corner, 24 points in,
                // on the same spring as the shrink. A refit while pinned keeps it where it is.
                let (x, y) = match (first, self.notes_work_area) {
                    (true, Some(((ax, ay), _))) => (ax as f32 + PIN_INSET, ay as f32 + PIN_INSET),
                    _ => self.notes_anim.map(|a| (a.to[0], a.to[1])).or(self.notes_frame_now.map(|f| (f[0], f[1]))).unwrap_or((base.x as f32, base.y as f32)),
                };
                self.notes_frame_animated([x, y, w, h], false);
            }
            None => {
                let Some(b) = self.notes_pre_pin.take() else { return };
                // Back where and as big as it was. The normal minimum returns once it lands.
                self.notes_frame_animated([b.x as f32, b.y as f32, b.width as f32, b.height as f32], true);
            }
        }
    }

    /// Springs the Notes frame (top-left and content size, points) to `to` (see `anim`).
    fn notes_frame_animated(&mut self, to: crate::anim::Frame, restore_limits: bool) {
        self.notes_size_req = None;
        let now = Instant::now();
        match self.notes_anim.as_mut() {
            Some(a) => {
                a.step(now);
                a.to = to;
                a.restore_limits |= restore_limits;
            }
            None => {
                let from = self.notes_frame_now.unwrap_or(to);
                self.notes_anim = Some(crate::anim::FrameSpring::new(from, to, now, restore_limits));
            }
        }
        self.step_notes_anim();
    }

    /// One frame of the Notes frame spring: position and size move together.
    pub(crate) fn step_notes_anim(&mut self) {
        let Some(a) = self.notes_anim.as_mut() else { return };
        let (f, done) = a.step(Instant::now());
        let restore = a.restore_limits;
        let (ow, oh) = self.notes_overshoot;
        let win = &hub().notes_win;
        win.set_logical_position((f64::from(f[0].round()), f64::from(f[1].round())));
        win.resize_instant(((f[2].round() as i32 - ow).max(1) as f32, (f[3].round() as i32 - oh).max(1) as f32));
        if done {
            self.notes_anim = None;
            self.notes_frame_now = Some(f);
            if restore {
                win.set_size_limits(Some((320.0, 220.0)), None);
            }
        }
    }

    /// notes.cjs:107-119: move and resize save the bounds, except in the dock layout.
    fn notes_placement(&mut self, p: &rune::WindowPlacement) {
        let b = shell::bounds_of(p);
        if let Some(wa) = p.logical_work_area() {
            self.notes_work_area = Some(wa);
        }
        if b.width > 0 && b.height > 0 && self.notes_anim.is_none() {
            self.notes_frame_now = Some([b.x as f32, b.y as f32, b.width as f32, b.height as f32]);
        }
        if let Some((w, h, at, learn, tries)) = self.notes_size_req
            && at.elapsed() < Duration::from_millis(600)
        {
            let (dw, dh) = (b.width - w, b.height - h);
            if (dw, dh) == (0, 0) {
                self.notes_size_req = None;
            } else if learn && tries < 3 && dw.abs() <= 64 && dh.abs() <= 64 {
                // Off by the frame: learn it, ask again, and don't save the wrong size.
                self.notes_overshoot.0 += dw;
                self.notes_overshoot.1 += dh;
                self.notes_resize(w, h, true);
                if let Some(r) = self.notes_size_req.as_mut() {
                    r.4 = tries + 1;
                }
                return;
            }
        } else {
            self.notes_size_req = None;
        }
        if self.in_dock_layout || b.width <= 0 || b.height <= 0 {
            return;
        }
        if self.notes_pre_pin.is_some() {
            // A pinned board isn't saved as the window's bounds: the size and place it had before
            // pinning are what it springs back to, and what the next launch opens at.
            return;
        }
        self.notes_bounds = Some(b);
        self.saver.save_json(storage::NOTES_WINDOW, &b, storage::BOUNDS_DEBOUNCE);
    }

    /// `notes:ignore-mouse` (notes.cjs:313-318).
    pub(crate) fn set_notes_click_through(&mut self, on: bool, hot: Option<[f32; 4]>) {
        if on {
            self.notes_click = Some(hot);
            self.next_click_check = Some(Instant::now());
        } else {
            self.notes_click = None;
            self.next_click_check = None;
            shell::notes_click_off();
        }
    }

    fn notes_db(&mut self, db: notes_model::NotesDb) {
        self.saver.save(storage::NOTES, db.to_json().into_bytes(), storage::NOTES_DEBOUNCE);
        self.sync_speedrun_note(&db);
        let notes = db.notes;
        hub().launcher.update(move |s, _| s.set_notes(notes));
    }

    fn sync_speedrun_note(&mut self, db: &notes_model::NotesDb) {
        // The engine advances before Notes acknowledges the check. Wait for that write so an
        // older Notes snapshot cannot reinsert the task that was just completed.
        if self.pending_speedrun_note_ticks != 0 { return; }
        let Some(note) = self.engine.session().and_then(|s| s.speedrun.as_ref())
            .and_then(|run| db.get(&run.note_id)).filter(|note| !note.is_deleted()) else { return };
        let now = now_ms();
        let Ok(effects) = self.engine.sync_speedrun_tasks(&note.id, notes_model::unchecked_tasks(&note.markdown), now) else { return };
        let completed = effects.contains(&Effect::Glow(GlowColor::Green));
        self.perform(effects, None);
        if completed && let Some(session) = self.engine.session() {
            let moment = crate::speedrun_screen::Moment::Finish {
                elapsed: focus_engine::elapsed(session, now),
                run_id: session.id.clone(),
            };
            let until = Instant::now() + moment.lifetime();
            self.show_speedrun_screen(moment, until);
        }
    }

    // ------------------------------------------------------------------ clipboard history

    /// main.cjs `addClip` (main.cjs:283-291): same text moves to the front keeping its id, at most 300.
    pub(crate) fn add_clip(&mut self, text: &str, source: &str) {
        let existing = self.clips.iter().find(|c| c.text == text).cloned();
        self.clips.retain(|c| c.text != text);
        let source = if !source.is_empty() { source.to_string() } else { existing.as_ref().map(|c| c.source.clone()).unwrap_or_default() };
        let id = existing.map(|c| c.id).unwrap_or_else(new_uuid);
        self.clips.insert(0, Clip { id, text: text.to_string(), source, at: now_ms() });
        self.clips.truncate(storage::MAX_CLIPS);
        self.save_clips();
        self.broadcast_clips();
    }

    pub(crate) fn save_clips(&self) {
        self.saver.save_json(storage::CLIPS, &self.clips, storage::CLIPS_DEBOUNCE);
    }

    pub(crate) fn broadcast_clips(&self) {
        let h = hub();
        let for_launcher: Vec<launcher::Clip> = self.clips.iter().map(|c| launcher::Clip { id: c.id.clone(), text: c.text.clone(), source: c.source.clone(), at: c.at }).collect();
        h.launcher.update(move |s, _| s.set_clips(for_launcher));
        let for_dock = self.clips.clone();
        h.dock.update(move |d, _| d.clips = for_dock);
    }

    // ------------------------------------------------------------------ Focus engine

    fn queue_speedrun(&mut self, note_id: String, list_title: String, tasks: Vec<String>) -> Result<(), String> {
        if self.pending_speedrun.is_some() {
            return Err("The Speedrun countdown is already running".into());
        }
        if self.engine.session().is_some_and(|session| session.status != Status::Completed) {
            return Err("Finish or cancel the current Focus session first".into());
        }
        if tasks.is_empty() || note_id.is_empty() {
            return Err("The current note has no unchecked tasks".into());
        }
        // Let the launcher and dock close before showing the countdown.
        self.pending_speedrun = Some(PendingSpeedrun {
            due: Instant::now() + Duration::from_millis(150),
            countdown_started: false,
            note_id,
            list_title,
            tasks,
        });
        Ok(())
    }

    fn advance_speedrun_countdown(&mut self, now: Instant) {
        let Some(mut run) = self.pending_speedrun.take() else { return };
        if run.countdown_started {
            self.focus_event(Event::StartSpeedrun { note_id: run.note_id, list_title: run.list_title, tasks: run.tasks });
        } else if let Some(first_task) = run.tasks.first() {
            let moment = crate::speedrun_screen::Moment::Start {
                list_title: run.list_title.clone(),
                first_task: first_task.clone(),
            };
            run.due = now + moment.lifetime();
            run.countdown_started = true;
            self.show_speedrun_screen(moment, run.due);
            self.pending_speedrun = Some(run);
        }
    }

    /// Steps the engine and performs its effects. Errors carry Electron's message.
    pub(crate) fn focus(&mut self, ev: Event) -> Result<Vec<Effect>, String> {
        use crate::speedrun_screen::Moment;
        let cancel = matches!(&ev, Event::Cancel);
        if self.pending_speedrun.is_some() {
            if matches!(&ev, Event::Start(_) | Event::Toggle | Event::Restart) {
                return Err("The Speedrun countdown is already running".into());
            }
            if cancel {
                self.pending_speedrun = None;
            }
        }
        let mark = match &ev {
            Event::MarkSpeedrunTask { session_id, index, .. } => Some((session_id.clone(), *index)),
            _ => None,
        };
        let now = now_ms();
        let effects = self.engine.step(ev, now).map_err(|e| e.to_string())?;
        let mut feedback_tint = None;
        let mut title_card = None;
        if let Some((id, index)) = mark
            && effects.iter().any(|effect| matches!(effect, Effect::LinkCompleted(_)))
            && let Some(session) = self.engine.session()
            && let Some(run) = &session.speedrun
            && let Some(task) = self.engine.db().speedrun_task_history.last()
            && task.session_id == id
            && task.task_index == index
        {
            let elapsed = focus_engine::elapsed(session, now);
            if self.speedrun_feedback.record(task, run.tasks.len(), elapsed, Instant::now()) {
                self.speedrun_feedback.show();
            }
            feedback_tint = self.speedrun_feedback.glow_tint();
            if session.status == Status::Completed {
                title_card = Some(Moment::Finish { elapsed, run_id: id });
            }
        }
        self.perform(effects.clone(), feedback_tint);
        if let Some(moment) = title_card {
            let until = Instant::now() + moment.lifetime();
            self.show_speedrun_screen(moment, until);
        } else if cancel && self.speedrun_screen_hide_at.is_some() {
            self.hide_speedrun_screen();
        }
        Ok(effects)
    }

    fn show_speedrun_screen(&mut self, moment: crate::speedrun_screen::Moment, until: Instant) {
        self.speedrun_screen_hide_at = Some(until);
        let screen = &hub().speedrun_screen;
        screen.set_display(DisplayTarget::UnderPointer);
        screen.update(move |state, tx| {
            state.show(moment, until.saturating_duration_since(Instant::now()));
            tx.instant();
            tx.wake_at(tx.clock());
        });
        screen.show();
    }

    pub(crate) fn show_speedrun_history(&mut self, selected: Option<String>) {
        self.hide_launcher();
        let state = crate::speedrun_history::History::load(
            self.engine.db(), &crate::note_windows::shared_notes(), selected,
        );
        let window = &hub().speedrun_history;
        window.update(move |history, tx| {
            *history = state;
            if history.selected.is_none() { tx.focus("history-search", false); }
            if let Some(h) = hub::hub() {
                shell::center_window(&h.speedrun_history_win, launcher::WINDOW_SIZE);
            }
        });
        window.open();
    }

    pub(crate) fn reset_window_positions(&mut self) {
        let h = hub();
        h.launcher.update(|s, tx| shell::place_launcher(s, tx));
        h.speedrun_history.update(|_, _| {
            if let Some(h) = hub::hub() {
                shell::center_window(&h.speedrun_history_win, launcher::WINDOW_SIZE);
            }
        });
        if self.notes_pre_pin.is_none() {
            self.notes_bounds = None;
            self.notes_anim = None;
            h.notes.update(|_, _| {
                if let Some(h) = hub::hub() {
                    shell::center_window(&h.notes_win, (460.0, 520.0));
                }
            });
        }
    }

    fn hide_speedrun_screen(&mut self) {
        self.speedrun_screen_hide_at = None;
        let screen = &hub().speedrun_screen;
        screen.update(|state, _| state.clear());
        screen.hide();
    }

    fn focus_event(&mut self, ev: Event) {
        if let Err(e) = self.focus(ev) {
            eprintln!("raycast-rune: focus: {e}");
        }
    }

    pub(crate) fn toggle_outcome(effects: &[Effect]) -> Option<&'static str> {
        effects.iter().find_map(|e| match e {
            Effect::Toggled(ToggleOutcome::Started) => Some("started"),
            Effect::Toggled(ToggleOutcome::Stopped) => Some("stopped"),
            Effect::Toggled(ToggleOutcome::NeedsSetup) => Some("needs-setup"),
            _ => None,
        })
    }

    /// The 1 s interval (focus.cjs:500-514).
    fn tick(&mut self) {
        let now = now_ms();
        let Ok(effects) = self.engine.step(Event::Tick, now) else { return };
        self.perform(effects, None);
        if self.bar_shown {
            hub().bar.update_if(move |bar, _| bar.tick(now));
        }
        if self.engine.session().is_some_and(|s| s.status != Status::Completed) {
            self.update_chip();
        }
    }

    fn perform(&mut self, effects: Vec<Effect>, feedback_tint: Option<(app_core::tokens::Rgba, app_core::tokens::Rgba)>) {
        // focus.cjs:421-422 pairs completion's green glow with its notification.
        let completed = effects.contains(&Effect::Glow(GlowColor::Green));
        let speedrun = self.engine.session().is_some_and(|session| session.speedrun.is_some());
        if let Some(tint) = feedback_tint {
            self.show_glow(move |glow| glow.trigger_feedback(tint));
        }
        let mut changed = false;
        for e in effects {
            match e {
                Effect::Changed => changed = true,
                Effect::Notify { action: None, .. } if completed => {
                    if !speedrun { self.show_completion(); }
                }
                Effect::Notify { title, body, action } => {
                    self.notify_seq += 1;
                    crate::notify::post(self.notify_seq, &title, &body, action == Some(NotifyAction::ResumeFromBreak));
                }
                Effect::Glow(GlowColor::Green) if feedback_tint.is_some() => {}
                Effect::Glow(c) => self.show_glow(move |glow| glow.trigger(c)),
                Effect::ShowBlocked(info) => {
                    let h = hub();
                    h.blocked.set_display(DisplayTarget::UnderPointer);
                    h.blocked.update(move |b, _| b.show(info));
                    h.blocked.show();
                    h.blocked.request_keys();
                }
                Effect::HideBlocked => {
                    let h = hub();
                    h.blocked.update(|b, _| b.hide());
                    h.blocked.release_keys();
                    h.blocked.hide();
                }
                Effect::CloseApp(exe) => {
                    std::thread::spawn(move || {
                        let _ = win32::close_app(&exe);
                    });
                }
                Effect::CloseTab { hwnd } => {
                    std::thread::spawn(move || win32::close_tab(win32::Hwnd(hwnd as isize)));
                }
                Effect::BarToast { text, at, .. } => hub().bar.update(move |b, _| b.show_toast(text, at)),
                Effect::LinkCompleted(link) => {
                    // focus.cjs:409 `onComplete` -> notes.cjs `tickTask`.
                    if let Some(task) = link.task {
                        let id = link.note_id;
                        if speedrun { self.pending_speedrun_note_ticks += 1; }
                        hub().notes.update(move |s, _| {
                            // A detached editor may have saved more recently than the main window.
                            crate::note_windows::sync(s, false);
                            s.command_tick(&id, &task);
                            hub::drain_notes(s);
                            if speedrun { hub::send(Cmd::SpeedrunNoteTickSettled); }
                        });
                    }
                }
                Effect::Toggled(_) | Effect::CategorySaved(_) => {}
                Effect::CheckForeground => {
                    if let Some(fg) = win32::foreground() {
                        let own = fg.pid == self.pid;
                        let f = focus_engine::Foreground { hwnd: fg.hwnd.0 as u64, exe: fg.exe, app: fg.app, title: fg.title };
                        let more = self.engine.enforce(&f, own, now_ms());
                        self.perform(more, None);
                    }
                }
                Effect::CheckRunning => {
                    let list: Vec<focus_engine::RunningApp> = win32::running_apps().into_iter().map(|p| focus_engine::RunningApp { exe: p.exe, app: p.app }).collect();
                    let more = self.engine.sweep(&list, now_ms());
                    self.perform(more, None);
                }
            }
        }
        if changed {
            self.focus_changed();
        }
    }

    fn show_glow(&mut self, trigger: impl FnOnce(&mut focus_ui::GlowOverlay) + Send + 'static) {
        let h = hub();
        h.glow.set_display(DisplayTarget::UnderPointer);
        h.glow.update(move |g, tx| {
            trigger(g);
            tx.wake_at(tx.clock());
        });
        h.glow.show();
        // focus.cjs:279-280: hidden 1900 ms after the latest trigger.
        self.glow_hide_at = Some(Instant::now() + Duration::from_millis(focus_ui::GLOW_HIDE_AFTER_MS as u64));
    }

    fn show_completion(&mut self) {
        let hide_at = Instant::now() + crate::completion::LIFETIME;
        self.completion_hide_at = Some(hide_at);
        let toast = &hub().completion;
        toast.set_display(DisplayTarget::UnderPointer);
        toast.update(move |s, _| s.show(hide_at));
        toast.show();
    }

    fn dismiss_completion(&mut self, deadline: Instant) {
        if self.completion_hide_at != Some(deadline) {
            return;
        }
        self.completion_hide_at = None;
        let toast = &hub().completion;
        toast.update(|s, _| s.clear());
        toast.hide();
    }

    /// focus.cjs `changed()`: persist, broadcast, sync the bar, refresh the tray.
    fn focus_changed(&mut self) {
        self.saver.save(storage::FOCUS, self.engine.db().to_json().into_bytes(), storage::FOCUS_DEBOUNCE);
        self.broadcast_focus();
        self.sync_bar();
        self.refresh_tray();
    }

    fn broadcast_focus(&self) {
        let h = hub();
        let state = self.engine.state(now_ms());
        let (a, b, c) = (state.clone(), state.clone(), state);
        h.launcher.update(move |s, _| s.set_focus_state(a));
        h.dock.update(move |d, _| d.focus = Some(b));
        h.bar.update(move |bar, _| bar.set_state(&c));
        self.update_chip();
    }

    /// The Notes toolbar's focus chip (N-43).
    fn update_chip(&self) {
        let now = now_ms();
        let chip = self.engine.session().filter(|s| s.status != Status::Completed).map(|s| {
            let speedrun = s.speedrun.is_some();
            let clock = if speedrun { focus_engine::fmt(focus_engine::task_elapsed(s, now)) } else { String::new() };
            notes_ui::FocusChip { goal: s.goal.clone(), paused: s.status == Status::Paused, clock, speedrun }
        });
        let mut editors = crate::note_windows::detached_editors();
        editors.push(hub().notes.clone());
        for editor in editors {
            let chip = chip.clone();
            editor.update(move |n, _| {
                if n.focus_chip != chip {
                    n.focus_chip = chip;
                }
            });
        }
    }

    /// focus.cjs `syncBar()` (focus.cjs:240-262).
    pub(crate) fn sync_bar(&mut self) {
        let want = self.engine.bar_visible();
        let h = hub();
        if want && !self.bar_shown {
            if !self.bar_moved || self.bar_pos.is_none() {
                let wa = self.primary_wa.unwrap_or(Area { x: 0.0, y: 0.0, w: 1440.0, h: 860.0 });
                self.bar_pos = Some(focus_ui::window::bar_home(wa));
            }
            self.place_bar();
            h.bar.show();
            self.bar_shown = true;
        } else if !want && self.bar_shown {
            h.bar.hide();
            self.bar_shown = false;
        }
    }

    pub(crate) fn place_bar(&self) {
        let Some((x, y)) = self.bar_pos else { return };
        let (w, hgt) = focus_ui::BAR_WINDOW_SIZE;
        let h = hub();
        h.bar.set_display(DisplayTarget::Primary);
        h.bar.set_placement(Some(OverlayPlacement::Rect { x, y, width: w, height: hgt }));
    }

    // ------------------------------------------------------------------ tray

    pub(crate) fn refresh_tray(&self) {
        let Some(t) = &self.tray else { return };
        let now = now_ms();
        t.set_tooltip(tray::tooltip(self.engine.session(), now, self.launcher_hotkey.as_deref()));
        t.set_menu(tray::menu(self.engine.session(), now, self.launcher_hotkey.as_deref(), self.dock_hotkey.as_deref()));
    }

    fn refresh_tooltip(&self) {
        if let Some(t) = &self.tray {
            t.set_tooltip(tray::tooltip(self.engine.session(), now_ms(), self.launcher_hotkey.as_deref()));
        }
    }

    fn tray_item(&mut self, id: &str) -> bool {
        match id {
            "open-launcher" => self.show_launcher(),
            "dock" => self.toggle_dock(),
            "notes" => self.toggle_notes(),
            "speedrun-history" => self.show_speedrun_history(None),
            "focus-start" => self.open_launcher_view(launcher::ViewId::FocusStart, launcher::ViewParams::default()),
            "focus-show-bar" => self.focus_event(Event::SetTaskbar(false)),
            "focus-pause" => self.focus_event(Event::Pause(None)),
            "focus-resume" => self.focus_event(Event::Resume),
            "focus-complete" => self.focus_event(Event::Complete),
            "quit" => self.begin_quit(),
            _ => {}
        }
        false
    }

    // ------------------------------------------------------------------ quit (S-18)

    pub(crate) fn begin_quit(&mut self) {
        if self.quit_deadline.is_some() {
            return;
        }
        self.quit_deadline = Some(Instant::now() + Duration::from_millis(1500));
        crate::chat::close_for_quit();
        crate::note_windows::flush_for_quit();
    }

    /// main.cjs:768-777 `will-quit`: flush notes and focus, then quit.
    fn finish_quit(&mut self, notes: Option<notes_model::NotesDb>) {
        if let Some(db) = notes {
            self.saver.save(storage::NOTES, db.to_json().into_bytes(), Duration::ZERO);
        }
        self.saver.save(storage::FOCUS, self.engine.db().to_json().into_bytes(), Duration::ZERO);
        self.saver.flush(Duration::from_secs(3));
        if let Some(w) = self.clip_watcher.take() {
            w.stop();
        }
        self.tray = None;
        hub().launcher.quit();
    }
}
