//! Preview of the Focus UI windows in a plain window, with scenes for headless snapshots:
//!
//! ```text
//! cargo run -p focus-ui --bin focus-ui-preview -- --scene focusbar-running --scale 2 --snap out.png
//! cargo run -p focus-ui --bin focus-ui-preview -- --list-scenes
//! ```
//!
//! Overlays don't render headlessly, so each overlay's view is hosted here at its window size:
//! the bar window (380 × 260) for `focusbar-*`, the 1440 × 900 fake display of the Electron
//! captures for `blocked-*` and `glow-*` (pass `--size 1440x900`). The Focus UI has no light theme
//! (focus.css uses literal colours), so `--theme light` renders the same pixels, as the Electron
//! light captures do.
//!
//! Scenes use the Electron capture's demo data (reference/electron/README.md, "Focus"): goal
//! "Write the quarterly report", 25 minutes, 6 min 30 s focused; the running timer is pinned at
//! 18:26 like `focusbar-running-*.png`.

use focus_engine::{BlockedInfo, FocusSession, GlowColor, Mode, Status, VerdictKind};
use focus_ui::{BlockedScreen, FocusBar, GlowOverlay, HasBlockedScreen, HasFocusBar, HasGlow, blocked_on_key, blocked_view, focus_bar_view, glow_view};
use rune::{App, AppSpec, Cx, El, KeyEvent, Tx, WindowOptions};

const GOAL: &str = "Write the quarterly report";
const NOW: i64 = 1_736_949_600_000;
const MINUTE: i64 = 60_000;

/// Which window the preview shows.
#[derive(Default)]
enum Shown {
    #[default]
    Bar,
    Blocked,
    Glow,
}

#[derive(Default)]
struct Preview {
    shown: Shown,
    bar: FocusBar,
    blocked: BlockedScreen,
    glow: GlowOverlay,
}

fn session(status: Status, focused_ms: i64) -> FocusSession {
    let running = status == Status::Running;
    FocusSession {
        id: "preview".into(),
        goal: GOAL.into(),
        mode: Mode::Block,
        items: vec![],
        duration_ms: Some(25 * MINUTE),
        link: None,
        speedrun: None,
        started_at: NOW - focused_ms,
        accumulated_ms: if running { 0 } else { focused_ms },
        running_since: running.then_some(NOW - focused_ms),
        status,
        paused_until: None,
        break_notified: false,
        snoozed: Default::default(),
        in_taskbar: false,
        completed_at: (status == Status::Completed).then_some(NOW),
        auto_completed: (status == Status::Completed).then_some(true),
    }
}

fn init() -> Preview {
    let mut p = Preview::default();
    // 25:00 − 6:34 = 18:26, the timer in focusbar-running-*.png.
    p.bar.set_session(Some(session(Status::Running, 6 * MINUTE + 34_000)), NOW);
    p
}

fn running(p: &mut Preview) {
    p.shown = Shown::Bar;
}

fn hover(p: &mut Preview) {
    p.shown = Shown::Bar;
    p.bar.set_hover(true);
}

fn speedrun(p: &mut Preview, status: Status, index: usize, hovered: bool) {
    let mut s = session(status, if status == Status::Paused { 65 * MINUTE } else { 0 });
    s.duration_ms = None;
    let tasks: Vec<String> = ["Write the draft", "Review references", "Check the layout", "Polish the presentation", "Send the deck"]
        .into_iter().map(str::to_owned).collect();
    s.goal = tasks[index].clone();
    s.speedrun = Some(focus_engine::Speedrun {
        note_id: "preview-note".into(), list_title: "Title of the task list".into(),
        tasks, index, task_started_at_elapsed_ms: Some(0),
    });
    p.bar.set_session(Some(s), NOW);
    p.bar.set_hover(hovered);
}

fn menu(p: &mut Preview) {
    hover(p);
    p.bar.set_menu(true);
}

fn paused(p: &mut Preview) {
    p.shown = Shown::Bar;
    p.bar.set_session(Some(session(Status::Paused, 6 * MINUTE + 30_000)), NOW);
}

fn on_break(p: &mut Preview) {
    let mut s = session(Status::Paused, 6 * MINUTE + 30_000);
    s.paused_until = Some(NOW + 10 * MINUTE);
    p.bar.set_session(Some(s), NOW);
}

fn completed(p: &mut Preview) {
    p.shown = Shown::Bar;
    p.bar.set_session(Some(session(Status::Completed, 25 * MINUTE)), NOW);
}

fn completed_hover(p: &mut Preview) {
    completed(p);
    p.bar.set_hover(true);
}

fn completed_menu(p: &mut Preview) {
    completed_hover(p);
    p.bar.set_menu(true);
}

fn toast(p: &mut Preview) {
    p.bar.show_toast("Demo Chat is blocked", NOW);
}

fn error(p: &mut Preview) {
    paused(p);
    p.bar.show_error("No running session to pause", NOW);
}

fn no_limit(p: &mut Preview) {
    let mut s = session(Status::Running, 6 * MINUTE + 34_000);
    s.duration_ms = None;
    p.bar.set_session(Some(s), NOW);
}

fn blocked_info(kind: VerdictKind, label: &str, goal: &str) -> BlockedInfo {
    BlockedInfo { kind, label: label.into(), key: format!("site:{label}"), exe: None, hwnd: 1, goal: goal.into(), snooze_minutes: 3 }
}

fn blocked_website(p: &mut Preview) {
    p.shown = Shown::Blocked;
    p.blocked.show(blocked_info(VerdictKind::Website, "youtube.com", GOAL));
}

fn blocked_app(p: &mut Preview) {
    p.shown = Shown::Blocked;
    let mut i = blocked_info(VerdictKind::App, "Demo Chat", GOAL);
    i.key = "app:demochat".into();
    i.exe = Some("demochat".into());
    p.blocked.show(i);
}

fn blocked_no_goal(p: &mut Preview) {
    p.shown = Shown::Blocked;
    p.blocked.show(blocked_info(VerdictKind::Website, "news.ycombinator.com", ""));
}

fn glow_green(p: &mut Preview) {
    p.shown = Shown::Glow;
    p.glow.show_peak(GlowColor::Green);
}

fn glow_orange(p: &mut Preview) {
    p.shown = Shown::Glow;
    p.glow.show_peak(GlowColor::Orange);
}

fn glow_orange_animated(p: &mut Preview) {
    p.shown = Shown::Glow;
    p.glow.trigger(GlowColor::Orange);
}

const SCENES: &[(&str, fn(&mut Preview))] = &[
    ("focusbar-running", running),
    ("focusbar-speedrun-idle", |p| speedrun(p, Status::Running, 3, false)),
    ("focusbar-speedrun-last", |p| speedrun(p, Status::Running, 4, false)),
    ("focusbar-speedrun-hover", |p| speedrun(p, Status::Running, 3, true)),
    ("focusbar-speedrun-paused", |p| speedrun(p, Status::Paused, 3, true)),
    ("focusbar-speedrun-menu", |p| {
        speedrun(p, Status::Running, 3, true);
        p.bar.set_menu(true);
    }),
    ("focusbar-speedrun-completed", |p| speedrun(p, Status::Completed, 4, false)),
    ("focusbar-hover", hover),
    ("focusbar-menu", menu),
    ("focusbar-paused", paused),
    ("focusbar-break", on_break),
    ("focusbar-no-limit", no_limit),
    ("focusbar-toast", toast),
    ("focusbar-error", error),
    ("focusbar-completed", completed),
    ("focusbar-completed-hover", completed_hover),
    ("focusbar-completed-menu", completed_menu),
    ("blocked-website", blocked_website),
    ("blocked-app", blocked_app),
    ("blocked-no-goal", blocked_no_goal),
    ("glow-green", glow_green),
    ("glow-orange", glow_orange),
    ("glow-orange-animated", glow_orange_animated),
];

impl HasFocusBar for Preview {
    fn focus_bar(&self) -> &FocusBar {
        &self.bar
    }
    fn focus_bar_mut(&mut self) -> &mut FocusBar {
        &mut self.bar
    }
}

impl HasBlockedScreen for Preview {
    fn blocked_screen(&self) -> &BlockedScreen {
        &self.blocked
    }
    fn blocked_screen_mut(&mut self) -> &mut BlockedScreen {
        &mut self.blocked
    }
}

impl HasGlow for Preview {
    fn glow(&self) -> &GlowOverlay {
        &self.glow
    }
}

fn view(p: &Preview, cx: &mut Cx<Preview>) -> El {
    match p.shown {
        Shown::Bar => focus_bar_view(p, cx),
        Shown::Blocked => blocked_view(p, cx),
        Shown::Glow => glow_view(p, cx),
    }
}

fn on_key(p: &mut Preview, ev: &KeyEvent, tx: &mut Tx) -> bool {
    match p.shown {
        Shown::Blocked => blocked_on_key(p, ev, tx),
        _ => false,
    }
}

fn main() {
    let spec = AppSpec { scenes: SCENES, fonts: focus_ui::FONTS, families: focus_ui::FAMILIES, on_key: Some(on_key), ..AppSpec::new("Focus UI preview", focus_ui::BAR_WINDOW_SIZE, init, view) };
    App::new(spec).window_options(WindowOptions { transparent: true, borderless: true, resizable: false, ..Default::default() }).run();
}
