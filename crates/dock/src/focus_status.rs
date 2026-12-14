//! Focus's compact dock presentation (Figma 120:433 and 120:432).

use app_core::tokens::{dock::controls as ct, focus::bar as t, font};
use focus_engine::{FocusSession, Status, clock, elapsed, fmt, remaining_ms, task_elapsed};
use rune::{Color, Cursor, Drag, El, Family, Icon, ScrollSpec, TextStyle, Transition, Tx, col, el, icon, row, spacer, text};

use crate::assets::{CHECK_CIRCLE, DRAG_HANDLE, ELLIPSIS, PAUSE, PLAY};
use crate::geometry::WidgetId;
use crate::state::{DockAction, DockState, Gesture};
use crate::style::{c, ease_out, kbd, shadow};

const FOCUS: WidgetId = WidgetId::Focus;
const BORDER: f32 = 1.0;

fn inter(size: f32, weight: u16) -> TextStyle {
    TextStyle::new(size, f32::from(weight)).family(Family::Named(font::UI[1])).lh(size * 1.210_937_5)
}

pub(crate) fn view(s: &DockState, session: &FocusSession) -> El {
    let pos = s.widget_pos(FOCUS);
    let paused = session.status == Status::Paused;
    let speedrun = session.speedrun.as_ref();
    let timer = if speedrun.is_some() {
        fmt(task_elapsed(session, s.now_ms))
    } else {
        clock(session.paused_until.filter(|_| paused).map(|end| (end - s.now_ms).max(0))
            .or_else(|| remaining_ms(session, s.now_ms)).unwrap_or_else(|| elapsed(session, s.now_ms)))
    };
    let inside = s.hovered == Some(FOCUS)
        || s.focus_menu
        || s.focus_keyboard
        || matches!(s.gesture, Some(Gesture::Move { id: FOCUS, .. }));
    let (width, height) = t::dimensions();
    let width = if inside && speedrun.is_some() { t::SPEEDRUN_CONTROLS_WIDTH } else { width };
    let inner_width = width - 2.0 * BORDER;
    let status_fill = if paused { t::FILL_PAUSED } else { t::FILL_RUNNING };
    let (fill_width, fill_color) = speedrun.map_or((t::STATUS_STRIPE_WIDTH, status_fill), |run| {
        let (progress, color) = t::speedrun_fill(run.index, run.tasks.len());
        (inner_width * progress, if paused { t::FILL_PAUSED } else { color })
    });
    let fill = el()
        .key("dock-focus-progress")
        .h_full()
        .w(fill_width)
        .fill(c(fill_color));
    let clip = el()
        .absolute(0.0, 0.0)
        .size(width - 2.0 * BORDER, height - 2.0 * BORDER)
        .clip_rounded(t::RADIUS_HOVER - BORDER)
        .child(fill);
    let contents = if inside {
        controls(s, session, &timer, width)
            .key("dock-focus-controls")
            .absolute(0.0, 0.0)
            .animated_changes()
            .transition(Transition::opacity())
            .transition_motion(ease_out(0.15), ease_out(0.10))
    } else {
        let title = speedrun.map_or(session.goal.as_str(), focus_engine::Speedrun::list_title);
        let title = if paused { format!("{title} · Paused") } else { title.to_owned() };
        resting(&timer, title, speedrun.is_some())
            .key("dock-focus-resting")
            .absolute(0.0, 0.0)
            .animated_changes()
            .transition(Transition::opacity())
            .transition_motion(ease_out(0.10), ease_out(0.15))
    };
    let mut bar = el()
        .key("focus")
        .role("group")
        .label(format!("Focus session: {}, {timer}", session.goal))
        .size(width, height)
        .radius(t::RADIUS_HOVER)
        .fill(c(t::BG))
        .border(BORDER, c(t::BORDER))
        .border_layout()
        .hit()
        .on_background_press(|_: &mut DockState| {})
        .on_layout(|s: &mut DockState, r| s.rects.focus = Some(r))
        .on_hover_change(|s: &mut DockState, over, _: &mut Tx| {
            if over {
                s.hovered = Some(FOCUS);
            } else if s.hovered == Some(FOCUS) {
                s.hovered = None;
            }
        })
        .focusable(true)
        .keyboard_focus_only()
        .no_focus_ring()
        .child(clip)
        .child(contents);
    for sh in t::SHADOW {
        bar = bar.box_shadow(shadow(&sh));
    }

    let mut stage = el()
        .key("dock-focus-status")
        .absolute(pos.x, pos.y)
        .size(width, height)
        .on_focus_within_change(|s: &mut DockState, within, tx: &mut Tx| {
            s.focus_keyboard = within && tx.focus_visible();
        })
        .child(bar);
    if let Some((task, index)) = speedrun.and_then(|run| run.active_task().map(|task| (task, run.index))) {
        let action = DockAction::MarkSpeedrunTask { session_id: session.id.clone(), index, task: task.to_owned() };
        stage = stage.child(col().absolute(0.0, height + t::TASK_CHIP_OFFSET).w(width).items_center()
            .child(task_chip(task, action)));
    }
    if s.focus_menu {
        stage = stage.child(menu(s, session));
    }
    stage
}

fn timer_pill(timer: &str, speedrun: bool) -> El {
    let (size, family) = if speedrun { (t::SPEEDRUN_TIMER_SIZE, font::UI[1]) } else { (t::TIMER_SIZE, font::MONO[1]) };
    let counter_font = TextStyle::new(size, f32::from(t::TIMER_WEIGHT)).family(Family::Named(family));
    row().key("dock-focus-timer").min_w(t::TIMER_MIN_WIDTH).h(t::TIMER_HEIGHT)
        .px(t::TIMER_PAD_X).center().radius(t::TIMER_RADIUS).fill(c(t::TIMER_BG))
        .child(text(timer).font(counter_font).color(c(t::TIMER_TEXT)))
}

fn resting(timer: &str, title: String, speedrun: bool) -> El {
    let (width, height) = t::dimensions();
    row()
        .size(width - 2.0 * BORDER, height - 2.0 * BORDER)
        .px(t::ROW_PAD_X)
        .gap(t::ROW_GAP)
        .center_y()
        .child(timer_pill(timer, speedrun))
        .child(
            text(title).key("dock-focus-title").ml(t::TITLE_MARGIN_LEFT).min_w(0.0)
                .font(inter(t::TITLE_SIZE, if speedrun { font::MEDIUM } else { font::REGULAR })).color(c(t::TEXT)).truncate(),
        )
}

fn task_chip(task: &str, action: DockAction) -> El {
    let size = t::TASK_CHIP_ICON_SIZE;
    row().key("dock-focus-task").h(t::TASK_CHIP_HEIGHT).max_w(t::WIDTH)
        .px(t::TASK_CHIP_PAD_X).gap(t::TASK_CHIP_GAP).center_y().radius(ct::BTN_RADIUS)
        .fill(c(t::TASK_CHIP_BG))
        .child(el().key("dock-focus-task-checkbox").size(size, size).min_w(size).radius(t::TASK_CHIP_ICON_RADIUS)
            .border(t::TASK_CHIP_ICON_STROKE, c(t::TASK_CHIP_ICON))
            .role("checkbox").checked(false).label(task).focusable(true).keyboard_focus_only().no_focus_ring().cursor(Cursor::Pointer).hit()
            .on_press(move |s: &mut DockState| s.request(action.clone())))
        .child(text(task).min_w(0.0).truncate().color(c(t::TEXT))
            .font(inter(t::TASK_CHIP_FONT_SIZE, font::REGULAR)))
}

fn button(s: &DockState, key: &'static str, width: f32) -> El {
    kbd(
        key,
        row().size(width, t::BTN_HEIGHT).center_y().radius(t::BTN_RADIUS_HOVER_BAR)
            .fill(if s.is_kbd_focused(key) { c(t::BTN_BG_HOVER) } else { c(t::BTN_BG) })
            .hover_fill(c(t::BTN_BG_HOVER)).press_scale(t::PRESS_SCALE),
    )
}

fn action_button(s: &DockState, key: &'static str, label: &'static str, width: f32, glyph: &'static Icon, action: DockAction, speedrun: bool) -> El {
    let complete = matches!(action, DockAction::Complete | DockAction::MarkSpeedrunTask { .. });
    let button = button(s, key, width).label(label);
    let button = if speedrun {
        button.gap(t::BTN_GAP).justify_center()
    } else {
        let (left, right) = if complete { (t::COMPLETE_PAD_LEFT, t::BTN_PAD_RIGHT) } else { (t::BTN_PAD_LEFT, t::PAUSE_ICON_RIGHT) };
        button.pl(left).pr(right).justify_between()
    };
    let label_y = if speedrun { t::SPEEDRUN_BTN_TEXT_Y } else { 0.0 };
    button
        .child(text(label).font(inter(t::BTN_SIZE, t::BTN_WEIGHT_HOVER_BAR)).color(c(t::TEXT)).offset(0.0, label_y))
        .child(icon(glyph, if complete { t::CHECK_SIZE } else { 13.0 }).color(c(t::TEXT)))
        .on_press(move |s: &mut DockState| s.request(action.clone()))
}

fn controls(s: &DockState, session: &FocusSession, timer: &str, width: f32) -> El {
    let speedrun = session.speedrun.is_some();
    let toggle = if session.status == Status::Paused {
        action_button(s, "dock-focus-resume", "Resume", t::RESUME_WIDTH, &PLAY, DockAction::Resume, speedrun)
    } else {
        action_button(s, "dock-focus-pause", "Pause", t::PAUSE_WIDTH, &PAUSE, DockAction::Pause, speedrun)
    };
    let (label, action) = match &session.speedrun {
        Some(run) => ("Mark done", DockAction::MarkSpeedrunTask { session_id: session.id.clone(), index: run.index, task: session.goal.clone() }),
        None => ("Complete", DockAction::Complete),
    };
    let r = row()
        .size(width - 2.0 * BORDER, t::HEIGHT - 2.0 * BORDER)
        .px(t::ROW_PAD_X)
        .gap(t::ROW_GAP)
        .center_y();
    let r = if speedrun { r.child(timer_pill(timer, true)) } else { r };
    r
        .child(toggle)
        .child(action_button(s, "dock-focus-complete", label, t::DONE_WIDTH, &CHECK_CIRCLE, action, speedrun))
        .child(
            button(s, "dock-focus-more", t::BTN_ICON_WIDTH).label("More").justify_center()
                .on_press(|s: &mut DockState| s.focus_menu = !s.focus_menu)
                .child(icon(&ELLIPSIS, 13.0).color(c(t::TEXT))),
        )
        .child(spacer())
        .child(
            row().key("dock-focus-grip").label("Drag to move").mr(t::GRIP_RIGHT)
                .size(t::GRIP_WIDTH, t::GRIP_HEIGHT).center().cursor(Cursor::Grab).drag_threshold(0.0)
                .on_drag(|s: &mut DockState, d: &mut Drag, _: &mut Tx| s.drag_head(FOCUS, d))
                .child(icon(&DRAG_HANDLE, t::GRIP_SIZE).color(c(t::TEXT))),
        )
}

pub(crate) fn menu_rect(s: &DockState, session: &FocusSession) -> [f32; 4] {
    let pos = s.widget_pos(FOCUS);
    let items = if session.speedrun.is_some() { 3.0 } else if session.status == Status::Running { 6.0 } else { 5.0 };
    let (width, bar_height) = t::dimensions();
    let width = if session.speedrun.is_some() { t::SPEEDRUN_CONTROLS_WIDTH } else { width };
    let ideal = items * t::MENU_ITEM_HEIGHT + 2.0 * (t::MENU_PAD + BORDER);
    let chip_height = if session.speedrun.as_ref().and_then(focus_engine::Speedrun::active_task).is_some() {
        t::TASK_CHIP_OFFSET + t::TASK_CHIP_HEIGHT
    } else {
        0.0
    };
    let below = s.viewport.1 - pos.y - bar_height - chip_height - t::MENU_MARGIN_TOP;
    let above = pos.y - t::MENU_MARGIN_TOP;
    let open_above = ideal > below && above > below;
    let height = ideal.min(if open_above { above } else { below }).max(0.0);
    let y = if open_above { pos.y - t::MENU_MARGIN_TOP - height } else { pos.y + bar_height + chip_height + t::MENU_MARGIN_TOP };
    [pos.x + (width - t::MENU_WIDTH) / 2.0, y, t::MENU_WIDTH, height]
}

fn menu(s: &DockState, session: &FocusSession) -> El {
    let pos = s.widget_pos(FOCUS);
    let [x, y, w, h] = menu_rect(s, session);
    let mut items = col()
        .key("dock-focus-menu-items")
        .grow(1.0).min_h(0.0)
        .scroll(ScrollSpec::default());
    if session.speedrun.is_none() {
        items = items.child(menu_item(s, "dock-focus-edit", "Edit Session…", false, |s, _| s.request(DockAction::EditSession)));
        if session.status == Status::Running {
            items = items.child(menu_item(s, "dock-focus-break", "Take a Break…", false, |s, _| s.request(DockAction::OpenBreak)));
        }
        items = items.child(menu_item(s, "dock-focus-restart", "Restart Session", false, |s, _| s.request(DockAction::Restart)));
    }
    items = items
        .child(menu_item(s, "dock-focus-pin", if s.pinned.focus { "Unpin Focus" } else { "Pin Focus" }, false, |s, tx| s.toggle_pin(FOCUS, tx)))
        .child(menu_item(s, "dock-focus-close", "Close Focus", false, |s, _| s.toggle_open(FOCUS)))
        .child(menu_item(s, "dock-focus-cancel", "Cancel Session", true, |s, _| s.request(DockAction::Cancel)));
    col()
        .key("dock-focus-menu")
        .role("menu")
        .absolute(x - pos.x, y - pos.y)
        .size(w, h)
        .padding(t::MENU_PAD)
        .radius(t::MENU_RADIUS)
        .fill(c(t::MENU_BG))
        .border(BORDER, c(t::MENU_BORDER))
        .border_layout()
        .box_shadow(shadow(&t::MENU_SHADOW))
        .hit()
        .on_background_press(|_: &mut DockState| {})
        .child(items)
}

fn menu_item(s: &DockState, key: &'static str, label: &'static str, destructive: bool, run: impl Fn(&mut DockState, &mut Tx) + 'static) -> El {
    kbd(
        key,
        row().min_h(t::MENU_ITEM_HEIGHT).px(t::MENU_ITEM_PAD_X).center_y()
            .radius(t::MENU_ITEM_RADIUS)
            .fill(if s.is_kbd_focused(key) { c(t::MENU_ITEM_HOVER) } else { Color::TRANSPARENT })
            .hover_fill(c(t::MENU_ITEM_HOVER)),
    )
    .role("menuitem")
        .label(label)
        .on_press_tx(move |s: &mut DockState, tx: &mut Tx| {
            s.focus_menu = false;
            if tx.focus_visible() {
                tx.focus("dock-focus-more", true);
            }
            run(s, tx);
        })
        .child(text(label).font(inter(t::MENU_ITEM_SIZE, t::MENU_ITEM_WEIGHT))
            .color(c(if destructive { t::MENU_DESTRUCTIVE } else { t::TEXT })))
}
