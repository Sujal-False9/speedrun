//! Dock state, the overlay/pinned/hidden mode machine (electron/dock.cjs:10-96) and every
//! handler Dock.tsx runs. No I/O: work the Electron renderer did through `native.*` leaves as a
//! [`DockAction`]; the host performs it and answers with [`DockState::resolve`].

use app_core::import::Clip;
use focus_engine::{FocusItem, FocusSession, FocusSetup, FocusState, Mode, Status};
use rune::{Drag, Key, KeyEvent, Phase, TextEdit, Tx};

use crate::clock::DockClock;
use crate::geometry::{DockGeometry, PerWidget, Pos, Size, WidgetId};

/// Toast lifetime (Dock.tsx:97-101).
pub const TOAST_SECS: f64 = 1.8;
/// Blur grace before the overlay closes (dock.cjs:49-55).
pub const BLUR_SECS: f64 = 0.08;
/// Clock refresh (Dock.tsx:66).
pub const CLOCK_SECS: f64 = 10.0;
/// Quick durations (Dock.tsx:339-343).
pub const QUICK: [(&str, i64); 3] = [("25m", 25 * 60_000), ("50m", 50 * 60_000), ("90m", 90 * 60_000)];
pub(crate) const MAX_DURATION_MINUTES: i64 = focus_engine::MAX_SESSION_MS / 60_000;

/// dock.cjs `mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockMode {
    /// Window hidden.
    Hidden,
    /// Dimmed screen, bar and open widgets; the whole display takes input and keys.
    Overlay,
    /// Overlay closed, only pinned widgets drawn; input only over them (`OverlayInput::Regions`
    /// plus `El::hit` on pinned widgets), everything else clicks through.
    Pinned,
}

/// What the dock asks the host to do. Toast follow-ups go back through [`DockState::resolve`].
#[derive(Clone, Debug, PartialEq)]
pub enum DockAction {
    /// `native.focus.start(setup)` (Dock.tsx:388-397). Resolve to show `Focus session started`
    /// and clear the goal, or the error.
    StartFocus(FocusSetup),
    MarkSpeedrunTask { session_id: String, index: usize, task: String },
    /// `native.focus.pause(null)`: pause until resumed.
    Pause,
    Resume,
    Complete,
    Restart,
    Cancel,
    OpenBreak,
    /// `native.focus.openEdit()`: launcher Edit Focus Session.
    EditSession,
    /// `native.focus.openStart(goal)`: launcher Start Focus Session with the goal.
    MoreOptions { goal: String },
    /// `native.notes.openNew(true)`: a new note from the dock (N-11, D-24).
    NewNote,
    OpenSpotify,
    /// `native.copy(text)` from the Clipboard widget.
    CopyClip { id: String, text: String },
    /// Paste a clip to the active app. The Electron dock never sends this (its rows only copy);
    /// it exists for hosts that bind a paste gesture.
    PasteClip { id: String, text: String },
    /// Persist under [`crate::STORAGE_KEY`] (the host does the file I/O, off the UI thread).
    SaveGeometry(DockGeometry),
    /// The dock left a mode: `next` is `Pinned` (dock.cjs:84-88: level `floating`, keep showing
    /// inactive, release keys) or `Hidden` (hide the window). Leaving overlay also lowers Notes.
    Close { next: DockMode },
}

impl DockAction {
    /// The toast Dock.tsx shows when the call succeeds.
    fn success_toast(&self) -> Option<&'static str> {
        match self {
            DockAction::StartFocus(_) => Some("Focus session started"),
            DockAction::Pause => Some("Session paused"),
            DockAction::Resume => Some("Session resumed"),
            DockAction::Complete => Some("Session completed"),
            DockAction::CopyClip { .. } => Some("Copied to clipboard"),
            _ => None,
        }
    }
}

/// A toast and when it goes (seconds on [`Tx::clock`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub text: String,
    pub until: f64,
}

/// The Focus widget's local state (Dock.tsx:349-350). Reset when the widget unmounts.
pub struct FocusForm {
    pub goal: TextEdit,
    pub ms: i64,
    pub durations_open: bool,
    pub(crate) duration_rect: Option<[f32; 4]>,
    pub(crate) custom_duration: TextEdit,
    pub(crate) duration_error: bool,
}

impl Default for FocusForm {
    fn default() -> Self {
        FocusForm {
            goal: TextEdit::new(""), ms: QUICK[1].1, durations_open: false, duration_rect: None,
            custom_duration: TextEdit::new(""), duration_error: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Gesture {
    Move { id: WidgetId, start: Pos },
    Resize { id: WidgetId, w: f32, h: f32 },
}

type Sink = Box<dyn FnMut(DockAction)>;

pub struct DockState {
    pub mode: DockMode,
    pub open: PerWidget<bool>,
    pub pinned: PerWidget<bool>,
    /// Paint order, last on top (Dock.tsx `order`).
    pub order: [WidgetId; 2],
    pub geometry: DockGeometry,
    /// The window (display) size in points: `innerWidth` / `innerHeight`. The root keeps it in
    /// step with its laid-out size.
    pub viewport: (f32, f32),
    pub toast: Option<Toast>,
    pub clock: DockClock,
    /// Reads local time for the bar clock, every 10 s and on show. `None` keeps `clock` as set.
    pub clock_source: Option<fn() -> DockClock>,
    /// The dock hotkey as Electron spells it (`Control+Alt+D`), for the close button's tooltip.
    pub hotkey: Option<String>,
    /// `focus:state` from the engine; `None` until it arrives.
    pub focus: Option<FocusState>,
    /// `Date.now()` the widgets render against.
    pub now_ms: i64,
    /// Reads `Date.now()` once a second while a session is shown. `None` freezes `now_ms`
    /// (previews and tests).
    pub now_source: Option<fn() -> i64>,
    /// Clipboard history, newest first (`useClips()`).
    pub clips: Vec<Clip>,
    pub form: FocusForm,
    /// Force dark (`true`) or light; `None` follows the system like Electron.
    pub theme: Option<bool>,
    /// Set by the host while focus sits on another of the app's own windows (a note, the
    /// launcher): a blur then doesn't close the overlay (dock.cjs:49-55).
    pub focus_kept_by_app: bool,
    pub(crate) blur_due: Option<f64>,
    pub(crate) gesture: Option<Gesture>,
    /// Laid-out widget rects `[x, y, w, h]` in window points.
    pub(crate) rects: PerWidget<Option<[f32; 4]>>,
    pub(crate) hovered: Option<WidgetId>,
    pub(crate) kbd_focus: Option<String>,
    pub(crate) focus_menu: bool,
    pub(crate) focus_keyboard: bool,
    pub(crate) next_clock: f64,
    pub(crate) next_tick: f64,
    actions: Vec<DockAction>,
    sink: Option<Sink>,
}

impl DockState {
    /// A dock for a `viewport` display with geometry loaded from saved JSON (if any). Starts
    /// hidden, like dock.cjs; call [`DockState::show`] on the hotkey.
    pub fn new(viewport: (f32, f32), saved_geometry: Option<&str>) -> Self {
        DockState {
            mode: DockMode::Hidden,
            open: PerWidget { focus: false, clipboard: false },
            pinned: PerWidget { focus: false, clipboard: false },
            order: WidgetId::ALL,
            geometry: DockGeometry::load(saved_geometry, viewport.0),
            viewport,
            toast: None,
            clock: DockClock::REVIEW,
            clock_source: None,
            hotkey: None,
            focus: None,
            now_ms: app_core::clock::now_ms(),
            now_source: Some(app_core::clock::now_ms),
            clips: Vec::new(),
            form: FocusForm::default(),
            theme: None,
            focus_kept_by_app: false,
            blur_due: None,
            gesture: None,
            rects: PerWidget { focus: None, clipboard: None },
            hovered: None,
            kbd_focus: None,
            focus_menu: false,
            focus_keyboard: false,
            next_clock: 0.0,
            next_tick: 0.0,
            actions: Vec::new(),
            sink: None,
        }
    }

    /// Deliver actions to `sink` as they happen instead of queueing them for
    /// [`DockState::take_actions`].
    pub fn set_sink(&mut self, sink: impl FnMut(DockAction) + 'static) {
        self.sink = Some(Box::new(sink));
    }

    /// Queued actions, oldest first.
    pub fn take_actions(&mut self) -> Vec<DockAction> {
        std::mem::take(&mut self.actions)
    }

    fn emit(&mut self, a: DockAction) {
        match &mut self.sink {
            Some(sink) => sink(a),
            None => self.actions.push(a),
        }
    }

    /// The session the Focus widget shows: any that isn't completed (Dock.tsx:347).
    pub fn session(&self) -> Option<&FocusSession> {
        self.focus.as_ref()?.session.as_ref().filter(|s| s.status != Status::Completed)
    }

    /// Widgets drawn now (open), in paint order.
    pub fn visible(&self) -> impl Iterator<Item = WidgetId> + '_ {
        self.order.into_iter().filter(|id| *self.open.get(*id))
    }

    /// Pinned widgets that are open: the rects dock.cjs keeps clickable (Dock.tsx:103-115).
    pub fn pinned_rects(&self) -> Vec<[f32; 4]> {
        let mut rects: Vec<_> = self.visible().filter(|id| *self.pinned.get(*id)).filter_map(|id| *self.rects.get(id)).collect();
        if self.pinned.focus && self.open.focus && self.focus_menu
            && let Some(session) = self.session()
        {
            rects.push(crate::focus_status::menu_rect(self, session));
        }
        if self.pinned.focus && self.open.focus && self.form.durations_open
            && self.session().is_none() && let Some(rect) = crate::widgets::duration_menu_rect(self)
        {
            rects.push(rect);
        }
        rects
    }

    // ------------------------------------------------------------------ mode machine

    /// dock.cjs `show()`: overlay mode. The host also hides the launcher, places the overlay on
    /// the display under the cursor, sets `OverlayInput::Regions`, level above status and
    /// requests keys.
    pub fn show(&mut self) {
        self.mode = DockMode::Overlay;
        self.blur_due = None;
        self.refresh_clock();
    }

    /// dock.cjs `hide()` from overlay: unpinned widgets close (Dock.tsx:68-69); the dock rests
    /// pinned if a pinned widget is open, else hides. Emits [`DockAction::Close`].
    pub fn close(&mut self) {
        if self.mode != DockMode::Overlay {
            return;
        }
        for id in WidgetId::ALL {
            let keep = *self.open.get(id) && *self.pinned.get(id);
            if *self.open.get(id) && !keep {
                self.unmount(id);
            }
            *self.open.get_mut(id) = keep;
        }
        self.blur_due = None;
        self.gesture = None;
        self.focus_menu = false;
        self.form.durations_open = false;
        self.focus_keyboard = false;
        self.kbd_focus = None;
        self.refresh_clock();
        let next = if self.visible().any(|id| *self.pinned.get(id)) { DockMode::Pinned } else { DockMode::Hidden };
        self.mode = next;
        self.emit(DockAction::Close { next });
    }

    /// dock.cjs `toggle()`.
    pub fn toggle(&mut self) {
        if self.mode == DockMode::Overlay { self.close() } else { self.show() }
    }

    /// dock.cjs:114-118: with the overlay closed, unpinning the last pinned widget hides it.
    fn settle_pinned(&mut self) {
        if self.mode == DockMode::Pinned && !self.visible().any(|id| *self.pinned.get(id)) {
            self.mode = DockMode::Hidden;
            self.emit(DockAction::Close { next: DockMode::Hidden });
        }
    }

    fn unmount(&mut self, id: WidgetId) {
        if id == WidgetId::Focus {
            self.form = FocusForm::default();
            self.focus_menu = false;
            self.focus_keyboard = false;
        }
        if self.hovered == Some(id) {
            self.hovered = None;
        }
    }

    // ------------------------------------------------------------------ widgets

    /// `front` (Dock.tsx:117).
    pub fn front(&mut self, id: WidgetId) {
        if self.order[1] != id {
            self.order = [self.order[1], self.order[0]];
        }
    }

    /// `toggleOpen` (Dock.tsx:119-124): opening brings to front, closing unpins.
    pub fn toggle_open(&mut self, id: WidgetId) {
        let next = !*self.open.get(id);
        *self.open.get_mut(id) = next;
        if next {
            self.front(id);
        } else {
            *self.pinned.get_mut(id) = false;
            self.unmount(id);
            self.settle_pinned();
        }
    }

    /// `togglePin` (Dock.tsx:126-130).
    pub fn toggle_pin(&mut self, id: WidgetId, tx: &mut Tx) {
        let next = !*self.pinned.get(id);
        *self.pinned.get_mut(id) = next;
        self.set_toast(if next { "Pinned. Stays on screen after you close the dock" } else { "Unpinned" }, tx);
        if id == WidgetId::Focus && !next && self.mode == DockMode::Pinned {
            self.toggle_open(id);
        }
        self.settle_pinned();
    }

    /// `Ctrl+Shift+V` (Dock.tsx:86-91): toggles Clipboard, unpins it, Clipboard on top.
    pub fn toggle_clipboard(&mut self) {
        let next = !self.open.clipboard;
        self.open.clipboard = next;
        self.pinned.clipboard = false;
        self.order = [WidgetId::Focus, WidgetId::Clipboard];
        if !next {
            self.unmount(WidgetId::Clipboard);
        }
    }

    /// `onPointerDownCapture` (Dock.tsx:274): a press anywhere in a widget brings it to front.
    pub(crate) fn press_at(&mut self, x: f32, y: f32) {
        let contains = |r: [f32; 4]| x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3];
        if self.form.durations_open {
            if crate::widgets::duration_menu_rect(self).is_some_and(contains) {
                return;
            }
            if !self.form.duration_rect.is_some_and(contains) {
                self.form.durations_open = false;
            }
        }
        if self.focus_menu {
            if self.session().is_some_and(|s| contains(crate::focus_status::menu_rect(self, s))) {
                self.front(WidgetId::Focus);
                return;
            }
            if !self.rects.focus.is_some_and(contains) {
                self.focus_menu = false;
            }
        }
        let hit = self.order.into_iter().rev().filter(|id| *self.open.get(*id)).find(|id| {
            self.rects.get(*id).is_some_and(contains)
        });
        if let Some(id) = hit {
            self.front(id);
        }
    }

    pub(crate) fn widget_pos(&self, id: WidgetId) -> Pos {
        let pos = *self.geometry.pos.get(id);
        if id == WidgetId::Focus {
            let width = match self.session() {
                Some(session) if session.speedrun.is_some() => app_core::tokens::focus::bar::SPEEDRUN_CONTROLS_WIDTH,
                Some(_) => app_core::tokens::focus::bar::WIDTH,
                None => self.geometry.size.focus.w,
            };
            self.clamp_focus_pos(pos, width)
        } else {
            pos
        }
    }

    fn clamp_focus_pos(&self, pos: Pos, width: f32) -> Pos {
        use app_core::tokens::focus::bar;
        let show_task = self.session().and_then(|session| session.speedrun.as_ref())
            .and_then(focus_engine::Speedrun::active_task).is_some();
        let height = if show_task { bar::HEIGHT + bar::TASK_CHIP_OFFSET + bar::TASK_CHIP_HEIGHT } else { bar::HEIGHT };
        Pos {
            x: pos.x.min(self.viewport.0 - width).max(0.0),
            y: pos.y.min(self.viewport.1 - height).max(0.0),
        }
    }

    /// Header drag (Dock.tsx:258-262, 280-288).
    pub(crate) fn drag_head(&mut self, id: WidgetId, d: &Drag) {
        match d.phase {
            Phase::Down => self.gesture = Some(Gesture::Move { id, start: self.widget_pos(id) }),
            Phase::Move | Phase::Up => {
                if let Some(Gesture::Move { id: gid, start }) = self.gesture
                    && gid == id
                {
                    let (vw, vh) = self.viewport;
                    let pos = Pos { x: start.x + d.dx, y: start.y + d.dy };
                    if id == WidgetId::Focus && let Some(session) = self.session() {
                        use app_core::tokens::focus::bar::{HEIGHT, SPEEDRUN_CONTROLS_WIDTH, WIDTH};
                        let width = if session.speedrun.is_some() { SPEEDRUN_CONTROLS_WIDTH } else { WIDTH };
                        let pos = self.clamp_focus_pos(pos, width);
                        if d.cancelled() {
                            self.geometry.pos.focus = start;
                            self.gesture = None;
                            return;
                        }
                        self.geometry.pos.focus = pos;
                        if d.phase == Phase::Up {
                            let [x, y] = d.window_point();
                            self.hovered = (x >= pos.x && x <= pos.x + width && y >= pos.y && y <= pos.y + HEIGHT).then_some(id);
                        }
                    } else {
                        self.geometry.move_to(id, pos, vw, vh);
                    }
                    if d.phase == Phase::Up {
                        self.gesture = None;
                        self.emit(DockAction::SaveGeometry(self.geometry));
                    }
                }
            }
        }
    }

    /// Resize grip (Dock.tsx:264-269, 318-332). Starts from the drawn size, so an auto height
    /// becomes explicit.
    pub(crate) fn drag_grip(&mut self, id: WidgetId, d: &Drag) {
        match d.phase {
            Phase::Down => {
                let r = self.rects.get(id).unwrap_or([0.0, 0.0, self.geometry.size.get(id).w, 0.0]);
                self.gesture = Some(Gesture::Resize { id, w: r[2], h: r[3] });
            }
            Phase::Move | Phase::Up => {
                if let Some(Gesture::Resize { id: gid, w, h }) = self.gesture
                    && gid == id
                {
                    let (vw, vh) = self.viewport;
                    self.geometry.resize(id, Size { w: w + d.dx, h: Some(h + d.dy) }, vw, vh);
                    if d.phase == Phase::Up {
                        self.gesture = None;
                        self.emit(DockAction::SaveGeometry(self.geometry));
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ toasts and results

    pub fn set_toast(&mut self, text: impl Into<String>, tx: &mut Tx) {
        let until = tx.clock() + TOAST_SECS;
        self.toast = Some(Toast { text: text.into(), until });
        tx.wake_at(until);
    }

    /// The host's answer to an action. Success shows that action's toast (and clears the goal
    /// after a start, Dock.tsx:396); failure shows the error text with any `...Error: ` prefix
    /// removed (Dock.tsx:352-355), or the copy failure message.
    pub fn resolve(&mut self, action: &DockAction, result: Result<(), String>, tx: &mut Tx) {
        match (action, result) {
            (DockAction::CopyClip { .. }, Err(_)) => self.set_toast("Copy failed", tx),
            (a, Ok(())) => {
                if matches!(a, DockAction::StartFocus(_)) {
                    self.form.goal = TextEdit::new("");
                }
                if let Some(t) = a.success_toast() {
                    self.set_toast(t, tx);
                }
            }
            (_, Err(e)) => self.set_toast(clean_error(&e), tx),
        }
    }

    // ------------------------------------------------------------------ Focus widget

    /// The setup `start` sends (Dock.tsx:388-397).
    pub fn start_setup(&self) -> FocusSetup {
        let mut utf16_len = 0;
        let goal: String = self.form.goal.text.trim().chars().take_while(|ch| {
            utf16_len += ch.len_utf16();
            utf16_len <= 200
        }).collect();
        let goal = goal.trim_end();
        let last = self.focus.as_ref().and_then(|f| f.last_setup.as_ref());
        FocusSetup {
            goal: if goal.is_empty() { "Focus Session".into() } else { goal.into() },
            mode: last.map_or(Mode::Block, |l| l.mode),
            items: match last {
                Some(l) if !l.items.is_empty() => l.items.clone(),
                _ => vec![FocusItem::category("social")],
            },
            duration_ms: Some(self.form.ms),
            link: None,
        }
    }

    pub(crate) fn start_focus(&mut self) {
        self.form.durations_open = false;
        let setup = self.start_setup();
        self.emit(DockAction::StartFocus(setup));
    }

    pub(crate) fn apply_custom_duration(&mut self, tx: &mut Tx) {
        match self.form.custom_duration.text.trim().parse::<i64>() {
            Ok(minutes) if (1..=MAX_DURATION_MINUTES).contains(&minutes) => {
                self.form.ms = minutes * 60_000;
                self.form.durations_open = false;
                tx.focus("dfocus-duration", true);
            }
            _ => {
                self.form.duration_error = true;
                tx.focus("dfocus-custom-minutes", true);
            }
        }
    }

    pub(crate) fn more_options(&mut self) {
        let goal = self.form.goal.text.trim().to_string();
        self.emit(DockAction::MoreOptions { goal });
    }

    pub(crate) fn request(&mut self, a: DockAction) {
        self.emit(a);
    }

    pub(crate) fn is_kbd_focused(&self, key: &str) -> bool {
        self.kbd_focus.as_deref() == Some(key)
    }

    pub(crate) fn set_kbd_focus(&mut self, key: &str, active: bool) {
        if active {
            self.kbd_focus = Some(key.to_owned());
        } else if self.kbd_focus.as_deref() == Some(key) {
            self.kbd_focus = None;
        }
    }

    // ------------------------------------------------------------------ clock

    fn refresh_clock(&mut self) {
        if let Some(read) = self.clock_source {
            self.clock = read();
        }
    }

    /// The close button's tooltip (Dock.tsx:193).
    pub fn close_title(&self) -> String {
        match &self.hotkey {
            Some(h) => format!("Close (Esc or {})", h.replacen("Control", "Ctrl", 1).replace('+', " ")),
            None => "Close (Esc)".into(),
        }
    }
}

/// `String(err?.message ?? err).replace(/^.*Error: /, '')`.
pub fn clean_error(e: &str) -> String {
    let line_end = e.find('\n').unwrap_or(e.len());
    match e[..line_end].rfind("Error: ") {
        Some(i) => e[i + "Error: ".len()..].to_string(),
        None => e.to_string(),
    }
}

/// Keys the overlay's window doesn't consume (`ConfiguredOverlay::on_key`). Esc closes;
/// Ctrl+Shift+V toggles Clipboard (Dock.tsx:82-95). Overlay mode only.
pub fn dock_key(s: &mut DockState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Escape && s.form.durations_open {
        s.form.durations_open = false;
        tx.focus("dfocus-duration", true);
        return true;
    }
    if ev.key == Key::Escape && s.focus_menu && s.session().is_some() {
        s.focus_menu = false;
        if tx.focus_within("dock-focus-status") {
            tx.focus("dock-focus-more", true);
        }
        return true;
    }
    if s.mode != DockMode::Overlay {
        return false;
    }
    // With nothing focused, an arrow key enters the dock bar; from there the arrows move between
    // controls (El::directional_focus) and Enter presses the focused one.
    let plain = !(ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.shift || ev.mods.logo);
    if plain && matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down) && tx.focused().is_none() {
        s.form.goal.focused = false;
        tx.focus("dock-tool-focus", true);
        return true;
    }
    if ev.key == Key::Escape {
        s.close();
        return true;
    }
    if is_ctrl_shift_v(ev) {
        s.toggle_clipboard();
        return true;
    }
    false
}

pub(crate) fn is_ctrl_shift_v(ev: &KeyEvent) -> bool {
    let ctrl = ev.mods.ctrl || ev.mods.cmd;
    let v = match &ev.key {
        Key::Command(c) => c.eq_ignore_ascii_case(&'v'),
        Key::Text(t) => t.eq_ignore_ascii_case("v"),
        _ => false,
    };
    v && ctrl && ev.mods.shift && !ev.mods.alt
}

/// `ConfiguredOverlay::on_focus`: losing focus in overlay mode closes the dock after 80 ms,
/// unless the host says focus went to one of its own windows (dock.cjs:49-55).
pub fn dock_focus(s: &mut DockState, focused: bool, tx: &mut Tx) {
    if focused || s.mode != DockMode::Overlay {
        s.blur_due = None;
        return;
    }
    let due = tx.clock() + BLUR_SECS;
    s.blur_due = Some(due);
    tx.wake_at(due);
}

/// `ConfiguredOverlay::poll`: toast expiry, the blur timer, the 10 s clock and the 1 s Focus
/// countdown. Returns whether anything visible changed.
pub fn dock_poll(s: &mut DockState, clock: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if let Some(t) = &s.toast {
        if clock >= t.until {
            s.toast = None;
            changed = true;
        } else {
            tx.wake_at(t.until);
        }
    }
    if let Some(due) = s.blur_due {
        if clock >= due {
            s.blur_due = None;
            if s.mode == DockMode::Overlay && !s.focus_kept_by_app {
                s.close();
                changed = true;
            }
        } else {
            tx.wake_at(due);
        }
    }
    if s.mode == DockMode::Hidden {
        return changed;
    }
    if s.mode == DockMode::Overlay
        && let Some(read) = s.clock_source
    {
        if clock >= s.next_clock {
            let c = read();
            changed |= c != s.clock;
            s.clock = c;
            s.next_clock = clock + CLOCK_SECS;
        }
        tx.wake_at(s.next_clock);
    }
    let ticking = s.open.focus && s.session().is_some_and(|x| x.status == Status::Running);
    if ticking && let Some(read) = s.now_source {
        if clock >= s.next_tick {
            s.now_ms = read();
            s.next_tick = clock + 1.0;
            changed = true;
        }
        tx.wake_at(s.next_tick);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_lose_their_prefix() {
        assert_eq!(clean_error("Error invoking remote method 'focus:start': Error: Pick a duration"), "Pick a duration");
        assert_eq!(clean_error("plain"), "plain");
    }

    #[test]
    fn close_title() {
        let mut s = DockState::new((1440.0, 900.0), None);
        assert_eq!(s.close_title(), "Close (Esc)");
        s.hotkey = Some("Control+Alt+D".into());
        assert_eq!(s.close_title(), "Close (Esc or Ctrl Alt D)");
    }

    #[test]
    fn start_setup_defaults() {
        let s = DockState::new((1440.0, 900.0), None);
        let setup = s.start_setup();
        assert_eq!(setup.goal, "Focus Session");
        assert_eq!(setup.mode, Mode::Block);
        assert_eq!(setup.items, vec![FocusItem::category("social")]);
        assert_eq!(setup.duration_ms, Some(50 * 60_000));
    }
}
