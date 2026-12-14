//! UI-thread glue: the `fn` hooks each window and overlay registers, and the display maths that
//! must run on the UI thread (`rune::displays()` reads through an open window).

use focus_ui::window::Area;
use launcher::LauncherState;
use notes_ui::NotesState;
use rune::{Display, KeyEvent, PowerEvent, Tx, WindowPlacement};

use crate::hub::{self, Cmd, Flags};
use crate::storage::Bounds;
use crate::sys;

// ------------------------------------------------------------------ displays

/// The display under the cursor, else the nearest one, else the primary
/// (`screen.getDisplayNearestPoint(screen.getCursorScreenPoint())`).
pub fn display_under_cursor() -> Option<Display> {
    let displays = rune::displays();
    let cursor = sys::cursor_pos();
    let dist = |d: &Display, (x, y): (i32, i32)| {
        let (dx0, dy0) = d.position;
        let (w, h) = (d.size.0 as i32, d.size.1 as i32);
        let cx = x.clamp(dx0, dx0 + w - 1);
        let cy = y.clamp(dy0, dy0 + h - 1);
        i64::from(cx - x).pow(2) + i64::from(cy - y).pow(2)
    };
    match cursor {
        Some(c) => displays.iter().min_by_key(|d| dist(d, c)).cloned(),
        None => displays.iter().find(|d| d.primary).or(displays.first()).cloned(),
    }
}

pub fn primary_display() -> Option<Display> {
    let displays = rune::displays();
    displays.iter().find(|d| d.primary).or(displays.first()).cloned()
}

/// A display's work area in physical pixels, as `(x, y, w, h)` floats.
fn work_area_px(d: &Display) -> (f64, f64, f64, f64) {
    let ((x, y), (w, h)) = d.work_area();
    (f64::from(x), f64::from(y), f64::from(w), f64::from(h))
}

/// The primary display's work area in points relative to the display's own origin, for overlay
/// `Rect` placement on `DisplayTarget::Primary`.
pub fn primary_work_area_pts() -> Option<Area> {
    let d = primary_display()?;
    let s = d.scale.max(0.1);
    let (x, y, w, h) = work_area_px(&d);
    Some(Area {
        x: ((x - f64::from(d.position.0)) / s) as f32,
        y: ((y - f64::from(d.position.1)) / s) as f32,
        w: (w / s) as f32,
        h: (h / s) as f32,
    })
}

struct LauncherPlacement {
    scale: f32,
    size: (f32, f32),
    position: (i32, i32),
}

/// Keep the standard launcher card in logical points and shrink it only when
/// the window including its shadow would exceed the work area.
fn launcher_placement((x, y, w, h): (f64, f64, f64, f64), dpi: f64) -> Option<LauncherPlacement> {
    use app_core::tokens::launcher::{PAD, WINDOW_H, WINDOW_W};
    let gutter = 2.0 * PAD;
    let fit_x = ((w / dpi) as f32 - gutter) / WINDOW_W;
    let fit_y = ((h / dpi) as f32 - gutter) / WINDOW_H;
    let scale = 1.0_f32.min(fit_x).min(fit_y);
    if scale <= 0.0 {
        return None;
    }
    let size = (WINDOW_W * scale + gutter, WINDOW_H * scale + gutter);
    let spare_x = (w - f64::from(size.0) * dpi).max(0.0);
    let spare_y = (h - f64::from(size.1) * dpi).max(0.0);
    // Center the expanded launcher card horizontally and vertically within the work area.
    let position = ((x + spare_x * 0.5).round() as i32, (y + spare_y * 0.5).round() as i32);
    Some(LauncherPlacement { scale, size, position })
}

pub fn place_launcher(state: &mut LauncherState, tx: &mut Tx) {
    let Some(h) = hub::hub() else { return };
    let Some(d) = display_under_cursor() else { return };
    let Some(frame) = launcher_placement(work_area_px(&d), d.scale.max(0.1)) else { return };
    state.set_window_scale(frame.scale);
    h.launcher.set_position(frame.position);
    tx.resize_window_instant(frame.size);
}

/// Centers a window of logical `size` on the display under the cursor.
pub fn center_window(win: &rune::WindowHandle, size: (f32, f32)) {
    let Some(d) = display_under_cursor() else { return };
    let dpi = d.scale.max(0.1);
    let (x, y, w, h) = work_area_px(&d);
    let spare_x = (w - f64::from(size.0) * dpi).max(0.0);
    let spare_y = (h - f64::from(size.1) * dpi).max(0.0);
    let pos = ((x + spare_x * 0.5).round() as i32, (y + spare_y * 0.5).round() as i32);
    win.set_position(pos);
}

/// Where the Notes window goes on a show (notes.cjs:89-104, 159-179).
pub enum NotesPlace {
    /// Saved bounds if they are still on a display, else the default spot.
    Initial(Option<Bounds>),
    /// The dock layout: 464 x 520 near the middle of the work area.
    DockLayout,
    /// Back to the bounds before the dock layout.
    Restore(Bounds),
}

pub fn place_notes(place: NotesPlace) {
    let Some(h) = hub::hub() else { return };
    let win = &h.notes_win;
    // Runtime resizes of this borderless, resizable window come out larger than asked on Windows
    // (winit adds frame borders the window doesn't have); the coordinator checks the size the
    // next placement reports and corrects it once.
    let resize = |w: f32, hh: f32| {
        hub::send(Cmd::NotesResize(w.round() as i32, hh.round() as i32));
    };
    match place {
        NotesPlace::Initial(saved) => {
            let visible = saved.filter(|b| {
                rune::displays().iter().any(|d| {
                    let s = d.scale.max(0.1);
                    let (x, y, w, hgt) = work_area_px(d);
                    let (ax, ay, aw, ah) = (x / s, y / s, w / s, hgt / s);
                    let (bx, by, bw) = (f64::from(b.x), f64::from(b.y), f64::from(b.width));
                    bx < ax + aw - 40.0 && bx + bw > ax + 40.0 && by >= ay - 10.0 && by < ay + ah - 40.0
                })
            });
            match visible {
                // The window was made at the saved size (main.rs); only its position is set here.
                // Asking for the same size once learns the frame Windows adds to runtime resizes.
                Some(b) => {
                    win.set_logical_position((f64::from(b.x), f64::from(b.y)));
                    resize(b.width as f32, b.height as f32);
                }
                None => {
                    let Some(d) = display_under_cursor() else { return };
                    let s = d.scale.max(0.1);
                    let (x, y, w, _) = work_area_px(&d);
                    if saved.is_some() {
                        resize(460.0, 520.0);
                    }
                    win.set_position(((x + w - (460.0 + 40.0) * s).round() as i32, (y + 80.0 * s).round() as i32));
                }
            }
        }
        NotesPlace::DockLayout => {
            let Some(d) = display_under_cursor() else { return };
            let s = d.scale.max(0.1);
            let (x, y, w, hgt) = work_area_px(&d);
            let (aw, ah) = (w / s, hgt / s);
            let width = aw.min(464.0);
            let height = ah.min(520.0);
            let ox = 0f64.max((aw - width).min((aw / 2.0 - 16.0).round()));
            let oy = 0f64.max((ah - height).min(219.0));
            resize(width as f32, height as f32);
            win.set_position(((x + ox * s).round() as i32, (y + oy * s).round() as i32));
        }
        NotesPlace::Restore(b) => {
            resize(b.width as f32, b.height as f32);
            win.set_logical_position((f64::from(b.x), f64::from(b.y)));
        }
    }
}

/// `WindowPlacement` as `notes-window.json` stores it: logical points.
pub fn bounds_of(p: &WindowPlacement) -> Bounds {
    let (x, y) = p.logical_position();
    let (w, h) = p.logical_content_size();
    Bounds { x: x.round() as i32, y: y.round() as i32, width: w.round() as i32, height: h.round() as i32 }
}

// ------------------------------------------------------------------ launcher hooks

pub fn launcher_poll(s: &mut LauncherState, now: f64, tx: &mut Tx) -> bool {
    let changed = launcher::poll(s, now, tx);
    hub::drain_launcher(s);
    changed
}

pub fn launcher_key(s: &mut LauncherState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let used = launcher::on_key(s, ev, tx);
    hub::drain_launcher(s);
    used
}

/// main.cjs:397-398: blur hides the launcher.
pub fn launcher_focus(s: &mut LauncherState, focused: bool, _: &mut Tx) {
    if let Some(h) = hub::hub() {
        Flags::set(&h.flags.launcher_focused, focused);
    }
    hub::drain_launcher(s);
    if !focused {
        hub::send(Cmd::LauncherBlur);
    }
}

/// A second launch (rune::single_instance) shows the launcher (main.cjs:767).
pub fn launcher_reopen(_: &mut LauncherState, _: bool, _: &mut Tx) -> bool {
    hub::send(Cmd::LauncherShow);
    true
}

/// focus.cjs:452-464 (`powerMonitor` suspend / resume).
pub fn launcher_power(_: &mut LauncherState, ev: PowerEvent, _: &mut Tx) {
    hub::send(Cmd::Power(ev));
}

// ------------------------------------------------------------------ dock hooks

/// Check focus at the end of the dock's blur delay, after Windows switches windows.
pub fn dock_poll(s: &mut dock::DockState, now: f64, tx: &mut Tx) -> bool {
    let foreground_is_ours = s.mode == dock::DockMode::Overlay && sys::owns_foreground();
    dock_poll_with_foreground(s, now, tx, foreground_is_ours)
}

fn dock_poll_with_foreground(s: &mut dock::DockState, now: f64, tx: &mut Tx, foreground_is_ours: bool) -> bool {
    s.focus_kept_by_app = foreground_is_ours;
    dock::dock_poll(s, now, tx)
}

// ------------------------------------------------------------------ notes hooks

pub fn notes_poll(s: &mut NotesState, now: f64, tx: &mut Tx) -> bool {
    let changed = notes_ui::notes_poll(s, now, tx);
    hub::drain_notes(s) || changed
}

/// NotesApp.tsx:203-212: losing focus saves at once.
pub fn notes_focus(s: &mut NotesState, focused: bool, _: &mut Tx) {
    if focused { crate::note_windows::remember_focus(s); }
    if let Some(h) = hub::hub() {
        Flags::set(&h.flags.notes_focused, focused);
    }
    if !focused {
        s.on_blur();
    }
    hub::drain_notes(s);
}

/// notes.cjs:154-155: move and resize save the bounds (debounced by the coordinator).
pub fn notes_placement(_: &mut NotesState, p: WindowPlacement, _: &mut Tx) -> bool {
    hub::send(Cmd::NotesPlacement(p));
    false
}

// ------------------------------------------------------------------ pinned board click-through

/// Whether the Notes window lets the mouse through right now (notes.cjs:298 `ignoring`).
static NOTES_IGNORING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn set_notes_ignore(on: bool) {
    use std::sync::atomic::Ordering;
    let Some(h) = hub::hub() else { return };
    if NOTES_IGNORING.swap(on, Ordering::Relaxed) != on
        && let Err(e) = h.notes_win.set_click_through(on)
    {
        eprintln!("raycast-rune: notes click-through: {e}");
    }
}

/// notes.cjs:305-312, every 60 ms while click-through is on: the window takes the mouse only
/// within 4 points of the board's controls. `hot` is in window points. Runs on the UI thread,
/// where the window may be asked where it is.
pub fn notes_click_check(hot: Option<[f32; 4]>) {
    let Some(h) = hub::hub() else { return };
    h.notes.update_if(move |_, _| {
        let over = (|| {
            let hot = hot?;
            let h = hub::hub()?;
            if !h.notes.is_visible() {
                return Some(false);
            }
            let p = h.notes_win.placement()?;
            let (cx, cy) = crate::sys::cursor_pos()?;
            let s = if p.scale > 0.0 { p.scale as f32 } else { 1.0 };
            let x = (cx - p.content_position.0) as f32 / s;
            let y = (cy - p.content_position.1) as f32 / s;
            Some(x >= hot[0] - 4.0 && x <= hot[0] + hot[2] + 4.0 && y >= hot[1] - 4.0 && y <= hot[1] + hot[3] + 4.0)
        })()
        .unwrap_or(false);
        set_notes_ignore(!over);
        false
    });
}

/// notes.cjs:317: turning click-through off makes the window take the mouse again.
pub fn notes_click_off() {
    let Some(h) = hub::hub() else { return };
    h.notes.update_if(|_, _| {
        set_notes_ignore(false);
        false
    });
}

// ------------------------------------------------------------------ Board options overlay

/// When the popover last closed by losing focus, in ms since the epoch: a press on the options
/// button that took the focus away shouldn't reopen it straight after (the button toggles).
static BOARD_BLUR_CLOSED_AT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Opens the popover below the options button (`anchor`, in Notes window points), outside the
/// board. Runs on the UI thread, where the Notes window may be asked where it is.
pub fn board_open(anchor: Option<[f32; 4]>, prefs: notes_ui::GlassPrefs, dark: Option<bool>, accent: app_core::tokens::Rgba) {
    use std::sync::atomic::Ordering;
    let Some(h) = hub::hub() else { return };
    if app_core::clock::now_ms() - BOARD_BLUR_CLOSED_AT.load(Ordering::Relaxed) < 250 {
        h.notes.update(|s, _| s.board_options_closed());
        return;
    }
    h.notes.update_if(move |_, _| {
        let Some(h) = hub::hub() else { return false };
        let Some(p) = h.notes_win.placement() else { return false };
        let s = if p.scale > 0.0 { p.scale as f32 } else { 1.0 };
        let anchor = anchor.unwrap_or([0.0, 0.0, 24.0, 24.0]);
        let (px, py) = notes_ui::board_options_origin(anchor);
        let m = notes_ui::BOARD_OPTIONS_MARGIN;
        let (w, hh) = notes_ui::BOARD_OPTIONS_SIZE;
        let x = (p.content_position.0 as f32 / s + px - m).max(0.0);
        let y = p.content_position.1 as f32 / s + py - m;
        h.board.update(move |b, _| {
            b.prefs = prefs;
            b.dark = dark;
            b.accent = accent;
        });
        h.board.set_placement(Some(rune::OverlayPlacement::Rect { x: x.round(), y: y.round(), width: w, height: hh }));
        h.board.show();
        h.board.request_keys();
        false
    });
}

pub fn board_hide() {
    if let Some(h) = hub::hub() {
        h.board.release_keys();
        h.board.hide();
    }
}

/// A change in the popover: persist it, and the board redraws with it.
pub fn board_changed(g: notes_ui::GlassPrefs) {
    hub::send(Cmd::Notes(None, notes_ui::NotesAction::GlassChanged(g)));
    if let Some(h) = hub::hub() {
        h.notes.update(move |s, _| s.glass = g);
    }
}

/// Escape in the popover.
pub fn board_close() {
    board_hide();
    if let Some(h) = hub::hub() {
        h.notes.update(|s, _| s.board_options_closed());
    }
}

/// A press anywhere else closes it (`GlassSettings`' window `mousedown` listener).
pub fn board_focus(_: &mut notes_ui::BoardOptions, focused: bool, _: &mut Tx) {
    if !focused {
        BOARD_BLUR_CLOSED_AT.store(app_core::clock::now_ms(), std::sync::atomic::Ordering::Relaxed);
        board_close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_preserves_logical_window_size_across_displays() {
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            let f = launcher_placement((-1920.0, 40.0, 1920.0, 1200.0), dpi).expect("work area");
            let (w, h) = (f64::from(f.size.0) * dpi, f64::from(f.size.1) * dpi);
            assert_eq!(f.size, launcher::WINDOW_SIZE);
            assert_eq!(f.scale, 1.0);
            assert!((f64::from(f.position.0) + w / 2.0 + 960.0).abs() <= 0.5);
            assert!((f64::from(f.position.1) + h / 2.0 - 640.0).abs() <= 0.5);
        }
    }

    #[test]
    fn launcher_clamps_to_short_or_narrow_work_areas() {
        for (width, height) in [(1366.0, 728.0), (950.0, 1080.0), (1920.0, 900.0)] {
            let f = launcher_placement((0.0, 0.0, width, height), 1.5).expect("work area");
            assert!(f.position.0 >= 0 && f.position.1 >= 0);
            assert!(f64::from(f.position.0) + (f64::from(f.size.0) * 1.5).round() <= width);
            assert!(f64::from(f.position.1) + (f64::from(f.size.1) * 1.5).round() <= height);
        }
    }

    #[test]
    fn dock_can_start_focus_after_blur_to_pinned_note() {
        let viewport = (1440.0, 900.0);
        let mut state = dock::DockState::new(viewport, None);
        state.show();
        let mut runtime = rune::Runtime::new(state, dock::dock_view, viewport, rune::Env::new(true, 1.0));
        runtime.frame(0.0);
        runtime.update(|s, tx| {
            dock::dock_focus(s, false, tx);
            dock_poll_with_foreground(s, tx.clock() + 0.1, tx, true);
        });
        assert_eq!(runtime.state.mode, dock::DockMode::Overlay);

        for key in ["dock-tool-focus", "dfocus-start"] {
            let (x, y) = runtime.find(key).expect(key);
            runtime.pointer_move(x, y);
            runtime.pointer_down(x, y);
            runtime.pointer_up(x, y);
            runtime.frame(0.0);
            runtime.frame(0.0);
        }
        assert!(runtime.state.take_actions().iter().any(|action| matches!(action, dock::DockAction::StartFocus(_))));

        runtime.update(|s, tx| {
            dock::dock_focus(s, false, tx);
            dock_poll_with_foreground(s, tx.clock() + 0.1, tx, false);
        });
        assert_eq!(runtime.state.mode, dock::DockMode::Hidden);
    }
}
