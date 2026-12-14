//! Dock preview: the dock view in a plain transparent 1440 x 900 window (headless runs don't draw
//! overlays), with the demo data of `reference/electron/README.md`.
//!
//! `cargo run -p dock --bin dock-preview -- --scene both-dark --snap out.png --scale 2`
//! Scenes: `{empty,focus-idle,focus-running,clipboard,both,pinned}-{dark,light}`.

use app_core::import::Clip;
use dock::{DockClock, DockMode, DockState, Toast, WidgetId, dock_key, dock_poll, dock_view};
use focus_engine::{FocusItem, FocusSession, FocusSetup, FocusState, Mode, Status};
use rune::{App, AppSpec, WindowOptions};

/// 2025-05-12 09:41 UTC; the preview's frozen `Date.now()`.
const NOW: i64 = 1_747_042_860_000;
const MIN: i64 = 60_000;

fn clips() -> Vec<Clip> {
    let c = |id: &str, text: &str, source: &str, ago: i64| Clip { id: id.into(), text: text.into(), source: source.into(), at: NOW - ago };
    vec![
        c("c1", "https://github.com/raycast/extensions", "Microsoft Edge", 2 * MIN),
        c("c2", "npm run build && npm test", "Windows Terminal", 8 * MIN),
        c("c3", "Thanks for the update! I'll review the draft this afternoon and send comments before 5.", "Slack", 25 * MIN),
        c("c4", "{ \"name\": \"demo-app\", \"version\": \"1.0.0\" }", "Visual Studio Code", 62 * MIN),
        c("c5", "Meeting moved to Thursday 3pm in Room 4B", "Outlook", 180 * MIN),
        c("c6", "const total = items.reduce((sum, item) => sum + item.price, 0);", "Visual Studio Code", 300 * MIN),
        c("c7", "https://example.com/pricing", "Microsoft Edge", 1440 * MIN),
        c("c8", "Remember to renew the domain before March 3.", "Notepad", 2880 * MIN),
    ]
}

fn last_setup() -> FocusSetup {
    FocusSetup {
        goal: "Write the quarterly report".into(),
        mode: Mode::Block,
        items: vec![FocusItem::category("social"), FocusItem::category("distractions"), FocusItem::website("news.ycombinator.com", &[])],
        duration_ms: Some(25 * MIN),
        link: None,
    }
}

/// The `running` profile: 25 min with 6 min 30 s banked, started at launch; the capture reads 18:23.
fn running() -> FocusState {
    let session = FocusSession {
        id: "demo".into(),
        goal: "Write the quarterly report".into(),
        mode: Mode::Block,
        items: vec![FocusItem::category("distractions"), FocusItem::website("forum.demo-site.test", &[])],
        duration_ms: Some(25 * MIN),
        link: None,
        speedrun: None,
        started_at: NOW - 7_000,
        accumulated_ms: 390_000,
        running_since: Some(NOW - 7_000),
        status: Status::Running,
        paused_until: None,
        break_notified: false,
        snoozed: Default::default(),
        in_taskbar: false,
        completed_at: None,
        auto_completed: None,
    };
    FocusState { session: Some(session), last_setup: Some(last_setup()), categories: Vec::new(), now: NOW }
}

fn init() -> DockState {
    let mut s = DockState::new((1440.0, 900.0), None);
    s.now_ms = NOW;
    s.now_source = None;
    s.clock = DockClock::REVIEW;
    s.hotkey = Some("Control+Alt+D".into());
    s.clips = clips();
    s.focus = Some(FocusState { session: None, last_setup: Some(last_setup()), categories: Vec::new(), now: NOW });
    s.show();
    s
}

fn empty(_: &mut DockState) {}
fn focus_idle(s: &mut DockState) {
    s.toggle_open(WidgetId::Focus);
}
fn focus_running(s: &mut DockState) {
    s.focus = Some(running());
    s.toggle_open(WidgetId::Focus);
}
fn speedrun(s: &mut DockState) {
    let mut f = running();
    if let Some(session) = f.session.as_mut() {
        session.goal = "Polish the presentation".into();
        session.duration_ms = None;
        session.speedrun = Some(focus_engine::Speedrun {
            note_id: "preview".into(), list_title: "Weekly review".into(),
            tasks: vec!["Review references".into(), session.goal.clone(), "Send the deck".into()],
            index: 1, task_started_at_elapsed_ms: Some(300_000),
        });
    }
    s.focus = Some(f);
    s.toggle_open(WidgetId::Focus);
}
fn clipboard(s: &mut DockState) {
    s.toggle_clipboard();
}
fn both(s: &mut DockState) {
    focus_running(s);
    s.toggle_clipboard();
}
fn pinned(s: &mut DockState) {
    focus_running(s);
    s.pinned.focus = true;
    s.close();
    debug_assert_eq!(s.mode, DockMode::Pinned);
}
/// Not captured from Electron: the `paused` profile (static 18:30, amber bar, Resume).
fn focus_paused(s: &mut DockState) {
    let mut f = running();
    if let Some(x) = f.session.as_mut() {
        x.status = Status::Paused;
        x.running_since = None;
    }
    s.focus = Some(f);
    s.toggle_open(WidgetId::Focus);
}
/// Not captured from Electron: the pin toast over an open Focus widget.
fn toast(s: &mut DockState) {
    focus_idle(s);
    s.pinned.focus = true;
    s.toast = Some(Toast { text: "Pinned. Stays on screen after you close the dock".into(), until: f64::INFINITY });
}

macro_rules! themed {
    ($name:literal, $f:ident) => {
        [
            (concat!($name, "-dark"), (|s: &mut DockState| {
                s.theme = Some(true);
                $f(s)
            }) as fn(&mut DockState)),
            (concat!($name, "-light"), (|s: &mut DockState| {
                s.theme = Some(false);
                $f(s)
            }) as fn(&mut DockState)),
        ]
    };
}

static SCENES: [(&str, fn(&mut DockState)); 18] = {
    let [a, b] = themed!("empty", empty);
    let [c, d] = themed!("focus-idle", focus_idle);
    let [e, f] = themed!("focus-running", focus_running);
    let [g, h] = themed!("clipboard", clipboard);
    let [i, j] = themed!("both", both);
    let [k, l] = themed!("pinned", pinned);
    let [m, n] = themed!("focus-paused", focus_paused);
    let [o, p] = themed!("toast", toast);
    let [q, r] = themed!("speedrun", speedrun);
    [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r]
};

fn main() {
    let mut spec = AppSpec::new("Productivity Dock preview", (1440.0, 900.0), init, dock_view);
    spec.scenes = &SCENES;
    spec.fonts = dock::FONTS;
    spec.families = (dock::ROW_FAMILY, dock::MONO_FAMILY);
    spec.on_key = Some(dock_key);
    spec.poll = Some(dock_poll);
    App::new(spec)
        .window_options(WindowOptions { transparent: true, borderless: true, ..Default::default() })
        .run();
}
