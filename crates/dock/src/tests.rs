//! Headless `Runtime` tests: open/close, pin, drag, resize, z-order, toasts and hit regions.

use rune::{App, AppSpec, Env, Key, KeyEvent, Mods, Runtime};

use crate::*;

const VW: f32 = 1440.0;
const VH: f32 = 900.0;

fn init() -> DockState {
    let mut s = DockState::new((VW, VH), None);
    s.now_source = None;
    s.show();
    s
}

fn rt() -> Runtime<DockState> {
    let mut spec = AppSpec::new("dock test", (VW, VH), init, dock_view);
    spec.on_key = Some(dock_key);
    spec.poll = Some(dock_poll);
    spec.fonts = FONTS;
    spec.families = (ROW_FAMILY, MONO_FAMILY);
    let mut rt = App::new(spec).headless_runtime((VW, VH), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn click(rt: &mut Runtime<DockState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
    click_at(rt, x, y);
}

fn click_at(rt: &mut Runtime<DockState>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.frame(0.0);
}

fn key(rt: &mut Runtime<DockState>, k: Key, mods: Mods) {
    rt.key(KeyEvent { key: k, mods });
    rt.frame(0.0);
}

fn rect(rt: &Runtime<DockState>, key: &str) -> [f32; 4] {
    let e = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no element {key}"));
    e.rect
}

fn has(rt: &Runtime<DockState>, key: &str) -> bool {
    rt.elements().iter().any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

#[test]
fn tool_button_opens_and_close_button_closes() {
    let mut rt = rt();
    assert!(has(&rt, "dock-bar"));
    assert!(!has(&rt, "focus"));
    click(&mut rt, "dock-tool-focus");
    assert!(rt.state.open.focus);
    assert!(has(&rt, "focus"));
    click(&mut rt, "focus-close");
    assert!(!rt.state.open.focus);
    assert!(!has(&rt, "focus"));
}

#[test]
fn speedrun_mark_done_uses_the_current_task() {
    use focus_engine::{Engine, Event};

    let mut rt = rt();
    click(&mut rt, "dock-tool-focus");

    let mut engine = Engine::new(Default::default(), 1);
    let now = rt.state.now_ms;
    engine.step(Event::StartSpeedrun { note_id: "note".into(), list_title: "Checklist".into(), tasks: vec!["First".into(), "Second".into()] }, now).unwrap();
    rt.update(|s, _| s.focus = Some(engine.state(now)));
    rt.pointer_move(0.0, 0.0);
    rt.frame(0.0);
    assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("00:00")));
    assert!(has(&rt, "dock-focus-task"));
    assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Checklist")));
    let [x, y, _, _] = rect(&rt, "focus");
    rt.pointer_move(x + 8.0, y + 8.0);
    rt.frame(0.0);
    let [timer_x, _, timer_width, _] = rect(&rt, "dock-focus-timer");
    assert_eq!(timer_x, x + 9.0);
    let [pause_x, _, pause_width, _] = rect(&rt, "dock-focus-pause");
    assert_eq!(pause_x, timer_x + timer_width + 4.0);
    assert_eq!(rect(&rt, "dock-focus-complete"), [pause_x + pause_width + 4.0, y + 8.0, 97.0, 24.0]);
    let grip = rect(&rt, "dock-focus-grip");
    assert!(grip[0] + grip[2] <= x + rect(&rt, "focus")[2]);
    let chip = rect(&rt, "dock-focus-task");
    assert_eq!(chip[1], y + 44.0);
    assert_eq!(chip[3], 34.0);
    click(&mut rt, "dock-focus-complete");
    let session_id = engine.session().unwrap().id.clone();
    let mark = DockAction::MarkSpeedrunTask { session_id, index: 0, task: "First".into() };
    assert_eq!(rt.state.take_actions(), vec![mark.clone()]);
    rt.update(|s, _| {
        s.pinned.focus = true;
        s.close();
    });
    rt.frame(0.0);
    let (x, y) = rt.find("dock-focus-task-checkbox").unwrap();
    assert_eq!(rt.state.take_actions(), vec![DockAction::Close { next: DockMode::Pinned }]);
    assert!(rt.hit_regions().iter().any(|r| region_covers(r, x, y)));
    click(&mut rt, "dock-focus-task-checkbox");
    assert_eq!(rt.state.take_actions(), vec![mark]);
}

#[test]
fn active_focus_switches_to_compact_controls_and_pins_with_its_menu() {
    use focus_engine::{Engine, Event, FocusItem, FocusSetup, Mode};

    let mut rt = rt();
    let mut engine = Engine::new(Default::default(), 1);
    let now = rt.state.now_ms;
    engine.step(Event::Start(FocusSetup {
        goal: "Write the quarterly report".into(),
        mode: Mode::Block,
        items: vec![FocusItem::category("social")],
        duration_ms: Some(1_500_000),
        link: None,
    }), now).unwrap();
    rt.update(|s, _| s.focus = Some(engine.state(now)));
    click(&mut rt, "dock-tool-focus");
    let [x, y, w, h] = rect(&rt, "focus");
    assert_eq!((w, h), (265.0, 40.0));
    assert!(has(&rt, "dock-focus-timer"));

    rt.pointer_move(x + 8.0, y + 8.0);
    rt.frame(0.0);
    assert_eq!(rect(&rt, "dock-focus-pause"), [x + 9.0, y + 8.0, 74.0, 24.0]);
    click(&mut rt, "dock-focus-pause");
    assert_eq!(rt.state.take_actions(), vec![DockAction::Pause]);
    click(&mut rt, "dock-focus-more");
    assert!(has(&rt, "dock-focus-menu"));
    click(&mut rt, "dock-focus-break");
    assert_eq!(rt.state.take_actions(), vec![DockAction::OpenBreak]);
    engine.step(Event::Pause(Some(300_000)), now).unwrap();
    rt.update(|s, _| s.focus = Some(engine.state(now)));
    rt.pointer_move(0.0, 0.0);
    rt.frame(0.0);
    assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("05:00")));
    rt.pointer_move(x + 8.0, y + 8.0);
    rt.frame(0.0);
    click(&mut rt, "dock-focus-resume");
    assert_eq!(rt.state.take_actions(), vec![DockAction::Resume]);
    engine.step(Event::Resume, now).unwrap();
    rt.update(|s, _| s.focus = Some(engine.state(now)));
    rt.frame(0.0);
    let [start_x, start_y, _, _] = rect(&rt, "focus");
    let (grip_x, grip_y) = rt.find("dock-focus-grip").unwrap();
    rt.pointer_move(grip_x, grip_y);
    rt.pointer_down(grip_x, grip_y);
    rt.pointer_move(grip_x + 32.0, grip_y + 16.0);
    rt.pointer_up(grip_x + 32.0, grip_y + 16.0);
    rt.frame(0.0);
    let [x, y, _, _] = rect(&rt, "focus");
    assert_eq!((x, y), (start_x + 32.0, start_y + 16.0));
    assert!(matches!(rt.state.take_actions().as_slice(), [DockAction::SaveGeometry(_)]));

    click(&mut rt, "dock-focus-more");
    click(&mut rt, "dock-focus-pin");
    key(&mut rt, Key::Escape, Mods::default());
    assert_eq!(rt.state.mode, DockMode::Pinned);
    assert_eq!(rt.state.pinned_rects(), vec![[x, y, w, h]]);

    rt.pointer_move(x + 8.0, y + 8.0);
    rt.frame(0.0);
    click(&mut rt, "dock-focus-more");
    assert_eq!(rt.state.pinned_rects()[1], rect(&rt, "dock-focus-menu"));
    click(&mut rt, "dock-focus-pin");
    assert_eq!(rt.state.mode, DockMode::Hidden);
    assert!(rt.state.pinned_rects().is_empty());
}

#[test]
fn escape_and_backdrop_close_the_overlay() {
    let mut rt = rt();
    key(&mut rt, Key::Escape, Mods::default());
    assert_eq!(rt.state.mode, DockMode::Hidden);
    assert_eq!(rt.state.take_actions(), vec![DockAction::Close { next: DockMode::Hidden }]);
    assert!(!has(&rt, "dock-bar"));
    // No exit fade: the bar is gone the frame the overlay closes, as in CSS.
    assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("dock-bar")));

    rt.update(|s, _| s.show());
    rt.frame(0.0);
    // A press on the bar's own background is not a press on the backdrop.
    let b = rect(&rt, "dock-bar");
    click_at(&mut rt, b[0] + 6.0, b[1] + b[3] / 2.0);
    assert_eq!(rt.state.mode, DockMode::Overlay);
    // The dimmed background closes on mousedown.
    rt.pointer_move(700.0, 700.0);
    rt.pointer_down(700.0, 700.0);
    rt.frame(0.0);
    assert_eq!(rt.state.mode, DockMode::Hidden);
    rt.pointer_up(700.0, 700.0);
}

#[test]
fn ctrl_shift_v_toggles_clipboard_on_top() {
    let mut rt = rt();
    click(&mut rt, "dock-tool-focus");
    let ctrl_shift = Mods { ctrl: true, cmd: true, shift: true, ..Mods::default() };
    key(&mut rt, Key::Command('v'), ctrl_shift);
    assert!(rt.state.open.clipboard);
    assert_eq!(rt.state.order, [WidgetId::Focus, WidgetId::Clipboard]);
    assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("Copy something and it shows up here")));
    key(&mut rt, Key::Command('v'), ctrl_shift);
    assert!(!rt.state.open.clipboard);
}

#[test]
fn pin_keeps_widget_after_close_and_unpin_hides() {
    let mut rt = rt();
    click(&mut rt, "dock-tool-focus");
    key(&mut rt, Key::Command('v'), Mods { ctrl: true, cmd: true, shift: true, ..Mods::default() });
    click(&mut rt, "focus-pin");
    assert!(rt.state.pinned.focus);
    assert_eq!(rt.state.toast.as_ref().map(|t| t.text.as_str()), Some("Pinned. Stays on screen after you close the dock"));
    assert!(has(&rt, "dock-toast"));

    key(&mut rt, Key::Escape, Mods::default());
    assert_eq!(rt.state.mode, DockMode::Pinned);
    assert_eq!(rt.state.take_actions(), vec![DockAction::Close { next: DockMode::Pinned }]);
    assert!(rt.state.open.focus && !rt.state.open.clipboard);
    assert!(has(&rt, "focus") && !has(&rt, "clipboard") && !has(&rt, "dock-bar"));
    assert!(!has(&rt, "focus-close") && !has(&rt, "focus-resize") && !has(&rt, "dock-toast"));

    // Unpinning the last pinned widget while resting hides the dock (dock.cjs:114-118).
    click(&mut rt, "focus-pin");
    assert_eq!(rt.state.mode, DockMode::Hidden);
    assert_eq!(rt.state.take_actions(), vec![DockAction::Close { next: DockMode::Hidden }]);
}

#[test]
fn toast_expires_after_1800_ms() {
    let mut rt = rt();
    click(&mut rt, "dock-add");
    assert_eq!(rt.state.toast.as_ref().map(|t| t.text.as_str()), Some("Adding widgets is coming soon"));
    for _ in 0..100 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.toast.is_some(), "still up at 1.67 s");
    for _ in 0..12 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.toast.is_none(), "gone after 1.8 s");
}

#[test]
fn header_drag_moves_and_saves_geometry() {
    let mut rt = rt();
    click(&mut rt, "dock-tool-focus");
    let start = rt.state.geometry.pos.focus;
    let h = rect(&rt, "focus-head");
    let (x, y) = (h[0] + 120.0, h[1] + h[3] / 2.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.0);
    for i in 1..=10 {
        rt.pointer_move(x + 10.0 * i as f32, y + 5.0 * i as f32);
        rt.frame(1.0 / 60.0);
    }
    rt.pointer_up(x + 100.0, y + 50.0);
    rt.frame(0.0);
    let end = rt.state.geometry.pos.focus;
    assert_eq!((end.x - start.x, end.y - start.y), (100.0, 50.0));
    let saved = rt.state.take_actions();
    assert_eq!(saved.last(), Some(&DockAction::SaveGeometry(rt.state.geometry)));
    rt.frame(0.0);
    assert_eq!(rect(&rt, "focus")[0], end.x);

    // Clamped to the screen: x in [0, 1440 - 300], y in [0, 900 - 40].
    rt.update(|s, _| s.geometry.move_to(WidgetId::Focus, Pos { x: -500.0, y: 5000.0 }, VW, VH));
    assert_eq!(rt.state.geometry.pos.focus, Pos { x: 0.0, y: 860.0 });
}

#[test]
fn resize_grip_respects_minimum() {
    let mut rt = rt();
    click(&mut rt, "dock-tool-focus");
    let g = rect(&rt, "focus-resize");
    let (x, y) = (g[0] + g[2] / 2.0, g[1] + g[3] / 2.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.0);
    for i in 1..=10 {
        rt.pointer_move(x - 30.0 * i as f32, y - 30.0 * i as f32);
        rt.frame(1.0 / 60.0);
    }
    rt.pointer_up(x - 300.0, y - 300.0);
    rt.frame(0.0);
    assert_eq!(rt.state.geometry.size.focus, Size { w: 240.0, h: Some(120.0) });
    assert!(matches!(rt.state.take_actions().last(), Some(DockAction::SaveGeometry(_))));
    rt.frame(0.0);
    let w = rect(&rt, "focus");
    assert_eq!((w[2], w[3]), (240.0, 120.0));
}

#[test]
fn press_brings_widget_to_front() {
    let mut rt = rt();
    rt.update(|s, _| {
        // Overlap the two widgets.
        s.geometry.pos.clipboard = Pos { x: 400.0, y: 100.0 };
    });
    click(&mut rt, "dock-tool-focus");
    key(&mut rt, Key::Command('v'), Mods { ctrl: true, cmd: true, shift: true, ..Mods::default() });
    assert_eq!(rt.state.order[1], WidgetId::Clipboard);
    // A spot inside Focus but outside Clipboard.
    let f = rect(&rt, "focus");
    click_at(&mut rt, f[0] + 6.0, f[1] + f[3] - 6.0);
    assert_eq!(rt.state.order[1], WidgetId::Focus);
}

#[test]
fn enter_in_goal_starts_focus() {
    let mut rt = rt();
    click(&mut rt, "dock-tool-focus");
    click(&mut rt, "dfocus-duration");
    click(&mut rt, "50m");
    click(&mut rt, "dfocus-goal-input");
    rt.key(KeyEvent { key: Key::Text("Ship it".into()), mods: Mods::default() });
    rt.frame(0.0);
    key(&mut rt, Key::Enter, Mods::default());
    let actions = rt.state.take_actions();
    let Some(DockAction::StartFocus(setup)) = actions.last() else { panic!("{actions:?}") };
    assert_eq!(setup.goal, "Ship it");
    assert_eq!(setup.duration_ms, Some(50 * 60_000));
    let a = actions.last().cloned().unwrap_or(DockAction::Pause);
    rt.update(move |s, tx| s.resolve(&a, Ok(()), tx));
    rt.frame(0.0);
    assert_eq!(rt.state.form.goal.text, "");
    assert_eq!(rt.state.toast.as_ref().map(|t| t.text.as_str()), Some("Focus session started"));
}

#[test]
fn duration_menu_keeps_start_in_place_and_click_starts_the_selected_duration() {
    let mut rt = rt();
    click(&mut rt, "dock-tool-focus");
    let button = rect(&rt, "dfocus-duration");
    let start = rect(&rt, "dfocus-start");
    click(&mut rt, "dfocus-duration");
    let menu = rect(&rt, "dock-duration-menu");
    assert_eq!(menu[0], button[0]);
    assert!(menu[1] >= button[1] + button[3]);
    assert_eq!(rect(&rt, "dfocus-start"), start);
    click(&mut rt, "90m");
    assert!(rt.find("dock-duration-menu").is_none());
    rt.update(|s, _| s.form.goal = rune::TextEdit::new("🧭".repeat(120)));
    click(&mut rt, "dfocus-start");
    let Some(DockAction::StartFocus(setup)) = rt.state.take_actions().pop() else {
        panic!("Start button did not submit a Focus session");
    };
    let mut engine = focus_engine::Engine::new(Default::default(), 1);
    engine.step(focus_engine::Event::Start(setup), 1_000).unwrap();
    assert_eq!(engine.session().unwrap().duration_ms, Some(90 * 60_000));
}

#[test]
fn custom_duration_accepts_typed_minutes_and_rejects_zero() {
    let mut rt = rt();
    click(&mut rt, "dock-tool-focus");
    click(&mut rt, "dfocus-duration");
    key(&mut rt, Key::Text("0".into()), Mods::default());
    key(&mut rt, Key::Enter, Mods::default());
    assert!(rt.state.form.duration_error);
    assert_eq!(rt.state.form.ms, 50 * 60_000);
    key(&mut rt, Key::Backspace, Mods::default());
    key(&mut rt, Key::Text("37".into()), Mods::default());
    key(&mut rt, Key::Enter, Mods::default());
    assert!(rt.find("dock-duration-menu").is_none());
    click(&mut rt, "dfocus-start");
    let Some(DockAction::StartFocus(setup)) = rt.state.take_actions().pop() else {
        panic!("Custom duration did not start Focus");
    };
    assert_eq!(setup.duration_ms, Some(37 * 60_000));
}

fn region_covers(r: &[f32; 4], x: f32, y: f32) -> bool {
    x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]
}

#[test]
fn hit_regions_cover_only_pinned_widgets_when_resting() {
    let mut rt = rt();
    // Overlay: the backdrop takes the whole display.
    assert!(rt.hit_regions().iter().any(|r| region_covers(r, 5.0, 5.0) && region_covers(r, VW - 5.0, VH - 5.0)));

    rt.update(|s, _| {
        s.toggle_open(WidgetId::Focus);
        s.toggle_clipboard();
        s.pinned.focus = true;
    });
    rt.frame(0.0);
    rt.frame(0.0);
    rt.update(|s, _| s.close());
    rt.frame(0.0);
    rt.frame(0.0);
    assert_eq!(rt.state.mode, DockMode::Pinned);
    let f = rect(&rt, "focus");
    let regions = rt.hit_regions().to_vec();
    assert_eq!(regions.len(), 1, "{regions:?}");
    let r = regions[0];
    assert!((r[0] - f[0]).abs() < 1.0 && (r[1] - f[1]).abs() < 1.0);
    assert!((r[2] - (f[0] + f[2])).abs() < 1.0 && (r[3] - (f[1] + f[3])).abs() < 1.0);
    assert!(!region_covers(&r, 5.0, 5.0));
    assert_eq!(rt.state.pinned_rects().len(), 1);
}

#[test]
fn blur_closes_after_80_ms_unless_the_app_kept_focus() {
    let mut rt = rt();
    rt.update(|s, tx| dock_focus(s, false, tx));
    rt.frame(0.05);
    assert_eq!(rt.state.mode, DockMode::Overlay);
    rt.frame(0.05);
    assert_eq!(rt.state.mode, DockMode::Hidden);

    rt.update(|s, tx| {
        s.show();
        s.focus_kept_by_app = true;
        dock_focus(s, false, tx);
    });
    rt.frame(0.2);
    rt.frame(0.0);
    assert_eq!(rt.state.mode, DockMode::Overlay);
}

fn focused(rt: &Runtime<DockState>) -> Option<String> {
    rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key)
}

#[test]
fn arrows_move_between_bar_buttons_and_enter_presses() {
    let mut rt = rt();
    assert_eq!(focused(&rt), None);
    // With nothing focused an arrow enters the bar.
    key(&mut rt, Key::Right, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("dock-tool-focus"));
    key(&mut rt, Key::Right, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("dock-tool-notes"));
    key(&mut rt, Key::Right, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("dock-tool-spotify"));
    key(&mut rt, Key::Right, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("dock-add"));
    key(&mut rt, Key::Left, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("dock-tool-spotify"));
    // Enter presses the focused button.
    rt.state.take_actions();
    key(&mut rt, Key::Enter, Mods::default());
    assert_eq!(rt.state.take_actions(), vec![DockAction::OpenSpotify]);
}

#[test]
fn enter_on_focus_opens_the_widget_and_arrows_reach_its_controls() {
    let mut rt = rt();
    key(&mut rt, Key::Down, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("dock-tool-focus"));
    key(&mut rt, Key::Enter, Mods::default());
    assert!(rt.state.open.focus, "Enter on the Focus button opens the widget");
    rt.frame(0.0);
    // Up from the goal field goes to the bar, Down from the bar comes back to the widget.
    rt.update(|_, tx| tx.focus("dfocus-goal-input", true));
    rt.frame(0.0);
    key(&mut rt, Key::Up, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("dock-tool-focus"));
    key(&mut rt, Key::Down, Mods::default());
    let at = focused(&rt);
    assert!(at.is_some() && at.as_deref() != Some("dock-tool-focus"), "Down leaves the bar: {at:?}");
    // From the goal field, Down reaches the duration control; Enter opens the choices.
    rt.update(|_, tx| tx.focus("dfocus-goal-input", true));
    rt.frame(0.0);
    key(&mut rt, Key::Down, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("dfocus-duration"));
    key(&mut rt, Key::Enter, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("dfocus-custom-minutes"));
    key(&mut rt, Key::Down, Mods::default());
    assert_eq!(focused(&rt).as_deref(), Some("25m"));
}

#[test]
fn keyboard_focus_uses_hover_state_without_focus_ring() {
    let mut rt = rt();
    assert_eq!(rt.state.kbd_focus, None);
    key(&mut rt, Key::Right, Mods::default());
    assert_eq!(rt.state.kbd_focus.as_deref(), Some("dock-tool-focus"));
    key(&mut rt, Key::Right, Mods::default());
    assert_eq!(rt.state.kbd_focus.as_deref(), Some("dock-tool-notes"));
    key(&mut rt, Key::Escape, Mods::default());
    assert_eq!(rt.state.kbd_focus, None);
}
