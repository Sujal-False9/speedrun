//! Runtime tests: the views driven through Rune's headless `Runtime` with pointer and key input.

use focus_engine::{BlockedAction, BlockedInfo, Engine, Event, FocusDb, FocusSession, Mode, Status, VerdictKind};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::{BlockedScreen, FocusBar, FocusUiAction, Route, bar_keys, blocked_keys, blocked_view, focus_bar_view};

const T0: i64 = 1_000_000;

fn session(status: Status) -> FocusSession {
    FocusSession {
        id: "s".into(),
        goal: "Write the quarterly report".into(),
        mode: Mode::Block,
        items: vec![],
        duration_ms: Some(25 * 60_000),
        link: None,
        speedrun: None,
        started_at: 0,
        accumulated_ms: 390_000,
        running_since: (status == Status::Running).then_some(T0),
        status,
        paused_until: None,
        break_notified: false,
        snoozed: Default::default(),
        in_taskbar: false,
        completed_at: (status == Status::Completed).then_some(T0),
        auto_completed: None,
    }
}

fn bar_runtime(status: Status) -> Runtime<FocusBar> {
    let mut bar = FocusBar::new();
    bar.set_session(Some(session(status)), T0);
    let mut rt = Runtime::new(bar, focus_bar_view, crate::BAR_WINDOW_SIZE, Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn frame(rt: &mut Runtime<FocusBar>) {
    rt.frame(1.0 / 60.0);
}

fn click<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
    rt.pointer_move(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

fn hover_bar(rt: &mut Runtime<FocusBar>) {
    let (x, y) = rt.find(bar_keys::BAR).expect("bar");
    rt.pointer_move(x, y);
    frame(rt);
    frame(rt);
}

#[test]
fn bar_rests_with_timer_and_title() {
    let rt = bar_runtime(Status::Running);
    assert!(rt.find(bar_keys::TIMER).is_some());
    assert!(rt.find(bar_keys::TITLE).is_some());
    assert!(rt.find(bar_keys::PAUSE).is_none());
    // 12 pt stage padding, 265 × 40 bar, centred in the 380 pt window.
    assert_eq!(rt.find(bar_keys::BAR), Some((190.0, 32.0)));
}

#[test]
fn hover_shows_controls_and_reports_mouse() {
    let mut rt = bar_runtime(Status::Running);
    hover_bar(&mut rt);
    assert!(rt.state.hovered());
    assert!(rt.find(bar_keys::PAUSE).is_some());
    assert!(rt.find(bar_keys::COMPLETE).is_some());
    assert!(rt.find(bar_keys::MORE).is_some());
    assert!(rt.find(bar_keys::GRIP).is_some());
    assert!(rt.find(bar_keys::TIMER).is_none());
    assert_eq!(rt.state.take_actions(), vec![FocusUiAction::BarMouse { inside: true }]);
    rt.pointer_move(190.0, 200.0);
    frame(&mut rt);
    assert!(!rt.state.hovered());
    assert_eq!(rt.state.take_actions(), vec![FocusUiAction::BarMouse { inside: false }]);
}

#[test]
fn speedrun_bar_shows_counter_then_task_actions() {
    let mut engine = Engine::new(FocusDb::default(), 1);
    engine.step(Event::StartSpeedrun {
        note_id: "note".into(), list_title: "Checklist".into(), tasks: vec!["First".into(), "Second".into()],
    }, T0).unwrap();
    let mut rt = bar_runtime(Status::Running);
    rt.update(|bar, _| bar.set_state(&engine.state(T0)));
    frame(&mut rt);
    assert_eq!(rt.state.timer().as_deref(), Some("[0/2]"));
    assert_eq!(rt.state.title(), "Checklist");
    assert!(rt.find(bar_keys::NEXT_TASK).is_some());
    hover_bar(&mut rt);
    rt.state.take_actions();
    let completed_at = T0 + 4_000;
    rt.update(|bar, _| assert!(bar.tick(completed_at)));
    frame(&mut rt);
    let elements = rt.elements();
    assert!(elements.iter().any(|el| el.text.as_deref() == Some("00:04")));
    let bar = elements.iter().find(|e| e.key.as_deref() == Some(bar_keys::BAR)).unwrap().rect;
    let chip = elements.iter().find(|e| e.key.as_deref() == Some(bar_keys::NEXT_TASK)).unwrap().rect;
    assert_eq!(bar[2..], [340.0, 40.0]);
    assert!(rt.find(bar_keys::TIMER).is_some());
    assert_eq!(chip[1], bar[1] + bar[3] + 4.0);
    assert_eq!(chip[3], 34.0);
    for (key, width) in [(bar_keys::PAUSE, 74.0), (bar_keys::COMPLETE, 97.0), (bar_keys::MORE, 24.0), (bar_keys::GRIP, 18.0)] {
        let rect = elements.iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
        assert_eq!(rect[2..], [width, 24.0]);
    }
    rt.pointer_move(190.0, 200.0);
    rt.frame(0.6);
    rt.state.take_actions();
    let (x, y) = rt.find(bar_keys::TASK_CHECKBOX).unwrap();
    assert!(rt.hit_regions().iter().any(|r| r[0] <= x && r[2] >= x && r[1] <= y && r[3] >= y));
    let chip = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(bar_keys::NEXT_TASK)).unwrap().rect;
    let label_x = chip[0] + chip[2] - 12.0;
    assert!(rt.hit_regions().iter().any(|r| r[0] <= label_x && r[2] >= label_x && r[1] <= y && r[3] >= y));
    // The text and the square are one target. A full click sends exactly one action.
    rt.pointer_move(label_x, y);
    frame(&mut rt);
    rt.pointer_down(label_x, y);
    rt.pointer_up(label_x, y);
    frame(&mut rt);
    assert!(rt.find("fbar-task-checked-fill").is_some());
    assert!(rt.state.take_actions().is_empty());
    click(&mut rt, bar_keys::TASK_CHECKBOX);
    rt.update(|bar, tx| { crate::focus_bar_poll(bar, tx.clock() + 0.3, tx); });
    let actions = rt.state.take_actions();
    let [action] = actions.as_slice() else { panic!("unexpected actions {actions:?}") };
    engine.step(action.event().unwrap(), completed_at).unwrap();
    rt.update(|bar, _| bar.set_state(&engine.state(completed_at)));
    rt.pointer_move(190.0, 200.0);
    rt.frame(0.6);
    assert_eq!(rt.state.timer().as_deref(), Some("[1/2]"));
    assert!(rt.find("fbar-task-checked-fill").is_none());
    let elements = rt.elements();
    let fill = elements.iter().find(|el| el.key.as_deref() == Some(bar_keys::FILL)).unwrap().rect;
    assert!((fill[2] - 263.0 / 2.0).abs() < 1.0);
    rt.update(|bar, _| assert!(bar.tick(completed_at + 1_000)));
    frame(&mut rt);
    assert!(rt.elements().iter().any(|el| el.text.as_deref() == Some("00:01")));
    assert_eq!(rt.state.title(), "Checklist");
    assert!(rt.find(bar_keys::NEXT_TASK).is_some());
    assert!(rt.elements().iter().any(|el| el.text.as_deref() == Some("Second")));
}

#[test]
fn paused_speedrun_controls_fit_with_an_hour_timer() {
    let mut s = session(Status::Paused);
    s.duration_ms = None;
    s.accumulated_ms = 65 * 60_000;
    s.speedrun = Some(focus_engine::Speedrun {
        note_id: "note".into(),
        list_title: "Checklist".into(),
        tasks: vec![s.goal.clone()],
        index: 0,
        task_started_at_elapsed_ms: Some(0),
    });
    let mut rt = bar_runtime(Status::Paused);
    rt.update(|bar, _| bar.set_session(Some(s), T0));
    frame(&mut rt);
    hover_bar(&mut rt);
    let elements = rt.elements();
    let rect = |key: &str| elements.iter().find(|e| e.key.as_deref() == Some(key)).expect("control").rect;
    assert!(elements.iter().any(|el| el.text.as_deref() == Some("1:05:00")));
    let bar = rect(bar_keys::BAR);
    let mut edge = bar[0] + 8.0;
    for key in [bar_keys::TIMER, bar_keys::RESUME, bar_keys::COMPLETE, bar_keys::MORE, bar_keys::GRIP] {
        let r = rect(key);
        assert!(r[0] >= edge - 0.5, "{key} overlaps its neighbour");
        assert!(r[0] + r[2] <= bar[0] + bar[2], "{key} exceeds the bar");
        edge = r[0] + r[2] + 4.0;
    }
}

#[test]
fn long_active_task_expands_on_hover_and_collapses_on_leave() {
    let task = "Review the design, confirm the revised schedule, and send the final notes to the team. ".repeat(20);
    let mut engine = Engine::new(FocusDb::default(), 1);
    engine.step(Event::StartSpeedrun { note_id: "note".into(), list_title: "Checklist".into(), tasks: vec![task.clone()] }, T0).unwrap();
    let mut rt = bar_runtime(Status::Running);
    rt.update(|bar, _| bar.set_state(&engine.state(T0)));
    frame(&mut rt);
    assert!(rt.find("fbar-task-scroll").is_none());
    let (x, y) = rt.find(bar_keys::NEXT_TASK).expect("task row");
    rt.pointer_move(x, y);
    frame(&mut rt);
    frame(&mut rt);
    let elements = rt.elements();
    let row = elements.iter().find(|e| e.key.as_deref() == Some(bar_keys::NEXT_TASK)).unwrap();
    let viewport = elements.iter().find(|e| e.key.as_deref() == Some("fbar-task-scroll")).unwrap();
    let label = elements.iter().find(|e| e.key.as_deref() == Some("fbar-task-label")).unwrap();
    assert_eq!(label.text.as_deref(), Some(task.as_str()));
    assert!(row.rect[3] > 34.0 && row.rect[1] + row.rect[3] <= crate::BAR_WINDOW_SIZE.1);
    assert!(label.rect[3] > viewport.rect[3]);
    rt.pointer_move(0.0, 0.0);
    frame(&mut rt);
    frame(&mut rt);
    assert!(rt.find("fbar-task-scroll").is_none());
}

#[test]
fn pause_and_complete_buttons() {
    let mut rt = bar_runtime(Status::Running);
    hover_bar(&mut rt);
    rt.state.take_actions();
    click(&mut rt, bar_keys::PAUSE);
    assert_eq!(rt.state.take_actions(), vec![FocusUiAction::Pause(None)]);
    click(&mut rt, bar_keys::COMPLETE);
    assert_eq!(rt.state.take_actions(), vec![FocusUiAction::Complete]);

    let mut rt = bar_runtime(Status::Paused);
    hover_bar(&mut rt);
    rt.state.take_actions();
    click(&mut rt, bar_keys::RESUME);
    assert_eq!(rt.state.take_actions(), vec![FocusUiAction::Resume]);

    let mut rt = bar_runtime(Status::Completed);
    hover_bar(&mut rt);
    rt.state.take_actions();
    assert!(rt.find(bar_keys::PAUSE).is_none());
    click(&mut rt, bar_keys::EXTEND);
    assert_eq!(rt.state.take_actions(), vec![FocusUiAction::Extend(300_000)]);
}

#[test]
fn more_menu_items_run_and_close_the_menu() {
    use crate::MenuItem as M;
    let cases = [
        (M::EditSession, FocusUiAction::OpenEdit),
        (M::TakeABreak, FocusUiAction::OpenPause),
        (M::RestartSession, FocusUiAction::Restart),
        (M::MoveToTaskbar, FocusUiAction::SetTaskbar(true)),
        (M::CancelSession, FocusUiAction::Cancel),
    ];
    for (item, want) in cases.clone() {
        let mut rt = bar_runtime(Status::Running);
        hover_bar(&mut rt);
        click(&mut rt, bar_keys::MORE);
        assert!(rt.state.menu_open());
        for (i, _) in &cases {
            assert!(rt.find(i.key()).is_some(), "{} missing", i.label());
        }
        rt.state.take_actions();
        click(&mut rt, item.key());
        let got = rt.state.take_actions();
        assert!(got.contains(&want), "{}: {got:?}", item.label());
        assert!(!rt.state.menu_open(), "{} left the menu open", item.label());
        frame(&mut rt);
        frame(&mut rt);
        assert!(rt.find(bar_keys::MENU).is_none() || rt.state.hovered());
    }
}

#[test]
fn menu_depends_on_the_session() {
    let mut rt = bar_runtime(Status::Paused);
    hover_bar(&mut rt);
    click(&mut rt, bar_keys::MORE);
    assert!(rt.find(crate::MenuItem::TakeABreak.key()).is_none());
    assert!(rt.find(crate::MenuItem::EditSession.key()).is_some());

    let mut rt = bar_runtime(Status::Completed);
    hover_bar(&mut rt);
    click(&mut rt, bar_keys::MORE);
    assert!(rt.find(crate::MenuItem::EditSession.key()).is_none());
    rt.state.take_actions();
    click(&mut rt, crate::MenuItem::Done.key());
    assert!(rt.state.take_actions().contains(&FocusUiAction::Cancel));
}

#[test]
fn more_toggles_and_keeps_the_window_taking_input() {
    let mut rt = bar_runtime(Status::Running);
    hover_bar(&mut rt);
    click(&mut rt, bar_keys::MORE);
    assert!(rt.state.menu_open());
    // Leaving the bar with the menu open keeps `inside` true.
    rt.pointer_move(5.0, 250.0);
    frame(&mut rt);
    assert!(rt.state.inside());
    hover_bar(&mut rt);
    click(&mut rt, bar_keys::MORE);
    assert!(!rt.state.menu_open());
}

#[test]
fn grip_drag_reports_moves() {
    let mut rt = bar_runtime(Status::Running);
    hover_bar(&mut rt);
    rt.state.take_actions();
    let (x, y) = rt.find(bar_keys::GRIP).expect("grip");
    rt.pointer_move(x, y);
    frame(&mut rt);
    rt.pointer_down(x, y);
    frame(&mut rt);
    rt.pointer_move(x + 5.4, y + 2.0);
    frame(&mut rt);
    rt.update(|bar, _| bar.set_hover(false));
    frame(&mut rt);
    assert!(rt.find(bar_keys::GRIP).is_some(), "the grip survives a hover change during capture");
    rt.pointer_move(x + 12.2, y + 5.0);
    frame(&mut rt);
    rt.pointer_up(x + 14.0, y + 6.0);
    frame(&mut rt);
    let moves: Vec<_> = rt.state.take_actions().into_iter().filter(|a| matches!(a, FocusUiAction::MoveBar { .. })).collect();
    assert_eq!(moves.iter().map(FocusUiAction::route).collect::<Vec<_>>(),
        [Route::MoveBar(5, 2), Route::MoveBar(7, 3), Route::MoveBar(2, 1)]);
}

#[test]
fn no_session_draws_nothing() {
    let mut bar = FocusBar::new();
    bar.set_session(None, T0);
    let mut rt = Runtime::new(bar, focus_bar_view, crate::BAR_WINDOW_SIZE, Env::new(true, 1.0));
    rt.frame(0.0);
    assert!(rt.find(bar_keys::BAR).is_none());
}

// ------------------------------------------------------------------ blocked screen

fn info(kind: VerdictKind, snooze: i64) -> BlockedInfo {
    BlockedInfo { kind, label: "youtube.com".into(), key: "site:youtube.com".into(), exe: None, hwnd: 42, goal: "Write the quarterly report".into(), snooze_minutes: snooze }
}

fn blocked_runtime(i: BlockedInfo) -> Runtime<BlockedScreen> {
    let mut s = BlockedScreen::new();
    s.show(i);
    let mut rt = Runtime::new(s, blocked_view, (1440.0, 900.0), Env::new(true, 1.0));
    rt.on_key = Some(crate::blocked_on_key);
    rt.frame(0.0);
    rt
}

fn key(rt: &mut Runtime<BlockedScreen>, k: Key, shift: bool) {
    rt.key(KeyEvent { key: k, mods: Mods { shift, ..Mods::default() } });
    rt.frame(1.0 / 60.0);
}

#[test]
fn blocked_buttons_send_their_actions() {
    for (button, want) in [(blocked_keys::CLOSE, BlockedAction::Close), (blocked_keys::SNOOZE, BlockedAction::Snooze), (blocked_keys::PAUSE, BlockedAction::Pause)] {
        let mut rt = blocked_runtime(info(VerdictKind::Website, 3));
        click(&mut rt, button);
        assert_eq!(rt.state.take_actions(), vec![FocusUiAction::Blocked(want)], "{button}");
    }
}

#[test]
fn blocked_labels() {
    let s = |kind, n| {
        let mut b = BlockedScreen::new();
        b.show(info(kind, n));
        b
    };
    let web = s(VerdictKind::Website, 3);
    let labels: Vec<_> = web.buttons().into_iter().map(|b| web.label(b)).collect();
    assert_eq!(labels, ["Close Tab", "Snooze for 3 minutes", "Pause Session"]);
    let app = s(VerdictKind::App, 1);
    assert_eq!(app.label(crate::BlockedButton::Close), "Quit App");
    assert_eq!(app.label(crate::BlockedButton::Snooze), "Snooze for 1 minute");
    let none = s(VerdictKind::App, 0);
    assert_eq!(none.buttons().len(), 2);
}

#[test]
fn blocked_keyboard() {
    let mut rt = blocked_runtime(info(VerdictKind::Website, 3));
    assert_eq!(rt.state.focused(), (crate::BlockedButton::Close, true));
    key(&mut rt, Key::Escape, false);
    assert_eq!(rt.state.take_actions(), vec![FocusUiAction::Blocked(BlockedAction::Close)]);
    key(&mut rt, Key::Tab, false);
    assert_eq!(rt.state.focused().0, crate::BlockedButton::Snooze);
    key(&mut rt, Key::Enter, false);
    assert_eq!(rt.state.take_actions(), vec![FocusUiAction::Blocked(BlockedAction::Snooze)]);
    key(&mut rt, Key::Tab, true);
    key(&mut rt, Key::Tab, true);
    assert_eq!(rt.state.focused().0, crate::BlockedButton::Pause);
    key(&mut rt, Key::Text(" ".into()), false);
    assert_eq!(rt.state.take_actions(), vec![FocusUiAction::Blocked(BlockedAction::Pause)]);
    // A click moves focus there and hides the ring, as `:focus-visible` does.
    click(&mut rt, blocked_keys::CLOSE);
    assert_eq!(rt.state.focused(), (crate::BlockedButton::Close, false));
}

#[test]
fn hidden_blocked_screen_ignores_keys() {
    let mut rt = blocked_runtime(info(VerdictKind::Website, 3));
    rt.state.hide();
    rt.frame(1.0 / 60.0);
    key(&mut rt, Key::Escape, false);
    assert!(rt.state.take_actions().is_empty());
}

// ------------------------------------------------------------------ with the engine

/// The menu's and the blocked screen's actions do what Electron's IPC handlers do once fed to the
/// engine.
#[test]
fn actions_drive_the_engine() {
    let now = 10_000_000;
    let mut engine = Engine::new(FocusDb::default(), 7);
    let setup = focus_engine::FocusSetup { goal: "Write".into(), mode: Mode::Block, items: vec![focus_engine::FocusItem::website("youtube.com", &[])], duration_ms: Some(1_500_000), link: None };
    engine.step(Event::Start(setup), now).expect("start");

    let mut bar = FocusBar::new();
    bar.set_state(&engine.state(now));
    bar.pick(crate::MenuItem::MoveToTaskbar);
    for a in bar.take_actions() {
        if let Some(e) = a.event() {
            engine.step(e, now).expect("taskbar");
        }
    }
    assert!(!engine.bar_visible());

    let fg = focus_engine::Foreground { hwnd: 9, exe: "chrome".into(), app: "Google Chrome".into(), title: "Funny cats - YouTube - Google Chrome".into() };
    let fx = engine.enforce(&fg, false, now);
    let shown = fx.iter().find_map(|e| if let focus_engine::Effect::ShowBlocked(i) = e { Some(i.clone()) } else { None }).expect("blocked");
    let mut screen = BlockedScreen::new();
    screen.show(shown);
    screen.press(crate::BlockedButton::Snooze);
    let fx: Vec<_> = screen.take_actions().into_iter().filter_map(|a| a.event()).flat_map(|e| engine.step(e, now).expect("snooze")).collect();
    assert!(fx.contains(&focus_engine::Effect::HideBlocked));
    assert!(engine.session().is_some_and(|s| s.is_snoozed("site:youtube.com", now + 1)));

    // An action that fails shows its message on the bar.
    let err = engine.step(FocusUiAction::Resume.event().expect("event"), now).expect_err("not paused");
    let mut bar = FocusBar::new();
    bar.set_state(&engine.state(now));
    bar.show_error(err.to_string(), now);
    assert_eq!(bar.title(), "The session isn\u{2019}t paused");
}
