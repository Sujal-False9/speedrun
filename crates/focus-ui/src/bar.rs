//! The floating Focus Bar (`src/focus/FocusBar.tsx`, `focus.css:233-398, 538-550`).
//!
//! [`FocusBar`] is the state of the bar window (an overlay hosted by the `app` crate at
//! [`WINDOW_SIZE`]); [`focus_bar_view`] draws it. The host feeds it the session
//! ([`FocusBar::set_state`]), the time ([`FocusBar::tick`] once a second, as `useNow` re-renders,
//! model.ts:20-27) and block toasts ([`FocusBar::show_toast`]); the bar reports what the user does
//! as [`FocusUiAction`]s.

use app_core::tokens::focus::bar as t;
use focus_engine::{FocusSession, FocusState, Status};
use rune::{Cursor, Curve, Cx, Drag, Easing, El, Family, Phase, ScrollSpec, Spring, SpringPair, TextStyle, Transition, Tx, Vec2, col, el, icon, row, spacer, text};

use crate::action::{ActionSink, FocusUiAction, Outbox};
use crate::icons;
use crate::model::{self, BarFill, MenuItem};
use crate::paint::{color, shadow};

/// The bar window, in points (focus.cjs:11 `BAR`).
pub const WINDOW_SIZE: (f32, f32) = (t::WINDOW_W, t::WINDOW_H);

/// How long a toast or error replaces the title (FocusBar.tsx:24-31).
pub const TOAST_MS: i64 = 3200;
const TASK_FEEDBACK_SECS: f64 = 0.25;

/// Element keys, for hit regions, scripts and tests.
pub mod keys {
    pub const BAR: &str = "fbar";
    pub const FILL: &str = "fbar-fill";
    pub const TIMER: &str = "fbar-timer";
    pub const TITLE: &str = "fbar-title";
    pub const NEXT_TASK: &str = "fbar-next-task";
    pub const TASK_CHECKBOX: &str = "fbar-task-checkbox";
    pub const PAUSE: &str = "fbar-pause";
    pub const RESUME: &str = "fbar-resume";
    pub const COMPLETE: &str = "fbar-complete";
    pub const EXTEND: &str = "fbar-extend";
    pub const MORE: &str = "fbar-more";
    pub const GRIP: &str = "fbar-grip";
    pub const MENU: &str = "fbar-menu";
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Timed {
    text: String,
    until: i64,
}

/// State of the Focus Bar window.
#[derive(Debug, Default)]
pub struct FocusBar {
    session: Option<FocusSession>,
    now: i64,
    hover: bool,
    task_hover: bool,
    menu: bool,
    toast: Option<Timed>,
    error: Option<Timed>,
    task_feedback: Option<(FocusUiAction, Option<f64>)>,
    /// Pointer travel already sent to the host during the current drag.
    drag_travel: Option<[f32; 2]>,
    /// Last `inside` reported through [`FocusUiAction::BarMouse`].
    reported_inside: bool,
    outbox: Outbox,
}

impl FocusBar {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes a `focus:state` broadcast (`Engine::state(now)`).
    pub fn set_state(&mut self, state: &FocusState) {
        self.set_session(state.session.clone(), state.now);
    }

    pub fn set_session(&mut self, session: Option<FocusSession>, now: i64) {
        if let Some((FocusUiAction::MarkSpeedrunTask { session_id, index, task }, _)) = &self.task_feedback
            && !session.as_ref().is_some_and(|s| s.id == *session_id && s.status != Status::Completed
                && s.speedrun.as_ref().is_some_and(|run| run.index == *index && run.active_task() == Some(task.as_str())))
        {
            self.task_feedback = None;
        }
        self.session = session;
        self.now = now;
        if self.session.is_none() {
            // The bar renders nothing without a session (FocusBar.tsx:39), so nothing is hovered.
            self.hover = false;
            self.task_hover = false;
            self.menu = false;
            self.drag_travel = None;
            self.sync_inside();
        }
    }

    /// Advance the clock (epoch ms). Expires toasts and errors. Returns whether anything shown
    /// changed (the timer, the fill or the title).
    pub fn tick(&mut self, now: i64) -> bool {
        let before = self.session.as_ref().map(|s| (model::bar_counter(s, self.now), self.title()));
        let speedrun_clock_changed = self.session.as_ref().is_some_and(|s| {
            s.speedrun.is_some() && model::timer_text(s, self.now) != model::timer_text(s, now)
        });
        self.now = now;
        for slot in [&mut self.toast, &mut self.error] {
            if slot.as_ref().is_some_and(|x| now >= x.until) {
                *slot = None;
            }
        }
        let after = self.session.as_ref().map(|s| (model::bar_counter(s, now), self.title()));
        speedrun_clock_changed || before != after
            || self.session.as_ref().is_some_and(|s| s.status == Status::Running && s.speedrun.is_none())
    }

    /// When the next toast or error expires, so the host can tick then rather than up to a
    /// second late.
    pub fn next_deadline(&self) -> Option<i64> {
        [&self.toast, &self.error].into_iter().flatten().map(|x| x.until).min()
    }

    /// `focus:toast` (Effect::BarToast): replaces the title for [`TOAST_MS`].
    pub fn show_toast(&mut self, text: impl Into<String>, now: i64) {
        self.now = self.now.max(now);
        self.toast = Some(Timed { text: text.into(), until: now + TOAST_MS });
    }

    /// An action failed: its message replaces the title for [`TOAST_MS`] (FocusBar.tsx:41-46).
    pub fn show_error(&mut self, message: impl Into<String>, now: i64) {
        self.task_feedback = None;
        self.now = self.now.max(now);
        self.error = Some(Timed { text: message.into(), until: now + TOAST_MS });
    }

    pub fn session(&self) -> Option<&FocusSession> {
        self.session.as_ref()
    }

    pub fn now(&self) -> i64 {
        self.now
    }

    pub fn hovered(&self) -> bool {
        self.hover
    }

    pub fn menu_open(&self) -> bool {
        self.menu
    }

    /// The pointer is over the bar or its menu, or the menu is open (FocusBar.tsx:34-38): the
    /// window takes the mouse only then.
    pub fn inside(&self) -> bool {
        self.hover || self.menu || self.drag_travel.is_some()
    }

    /// Set the hover state directly (a preview scene, or a host that tracks the pointer itself).
    pub fn set_hover(&mut self, hover: bool) {
        self.hover = hover;
        self.sync_inside();
    }

    pub fn set_menu(&mut self, open: bool) {
        self.menu = open && self.session.is_some();
        self.sync_inside();
    }

    /// Where actions go as they happen; without a sink they queue for [`Self::take_actions`].
    pub fn set_sink(&mut self, sink: Option<ActionSink>) {
        self.outbox.set_sink(sink);
    }

    pub fn take_actions(&mut self) -> Vec<FocusUiAction> {
        self.outbox.take()
    }

    pub fn timer(&self) -> Option<String> {
        self.session.as_ref().map(|s| model::bar_counter(s, self.now))
    }

    pub fn title(&self) -> String {
        self.session.as_ref().map_or_else(String::new, |s| model::title_text(s, self.error.as_ref().map(|x| x.text.as_str()), self.toast.as_ref().map(|x| x.text.as_str())))
    }

    pub fn progress(&self) -> f32 {
        self.session.as_ref().map_or(0.0, |s| model::progress(s, self.now))
    }

    pub fn fill(&self) -> BarFill {
        match self.session.as_ref().map(|s| s.status) {
            _ if self.toast.is_some() || self.error.is_some() => BarFill::Alert,
            Some(Status::Paused) => BarFill::Paused,
            Some(Status::Completed) => BarFill::Completed,
            _ => BarFill::Running,
        }
    }

    pub fn menu_items(&self) -> Vec<MenuItem> {
        self.session.as_ref().map(model::menu_items).unwrap_or_default()
    }

    // -------------------------------------------------------------- handlers

    /// `run(fn)` (FocusBar.tsx:41-46): closes the menu, then sends the action.
    pub fn run(&mut self, action: FocusUiAction) {
        self.menu = false;
        self.sync_inside();
        self.outbox.emit(action);
    }

    fn press(&mut self, action: FocusUiAction, tx: &mut Tx) {
        if matches!(action, FocusUiAction::MarkSpeedrunTask { .. }) {
            if self.task_feedback.is_none() {
                let due = tx.clock() + TASK_FEEDBACK_SECS;
                self.task_feedback = Some((action, Some(due)));
                tx.wake_at(due);
            }
        } else {
            self.run(action);
        }
    }

    /// The `⋯` button: toggles the menu (not through `run`).
    pub fn toggle_menu(&mut self) {
        let open = !self.menu;
        self.set_menu(open);
    }

    pub fn pick(&mut self, item: MenuItem) {
        self.run(item.action());
    }

    fn sync_inside(&mut self) {
        let inside = self.inside();
        if inside != self.reported_inside {
            self.reported_inside = inside;
            self.outbox.emit(FocusUiAction::BarMouse { inside });
        }
    }

    /// Rune compensates drag travel when the host repositions the overlay. Send only the
    /// travel since the last sample so queued moves never reapply the same displacement.
    pub fn drag(&mut self, d: &Drag) {
        if d.phase == Phase::Down {
            self.drag_travel = Some([0.0, 0.0]);
            self.sync_inside();
            return;
        }
        if !d.cancelled() && let Some(previous) = self.drag_travel.as_mut() {
            // Round cumulative travel before subtracting, preserving sub-point motion at
            // fractional Windows display scales when the coordinator consumes integer deltas.
            let travel = [(d.dx + 0.5).floor(), (d.dy + 0.5).floor()];
            let dx = travel[0] - previous[0];
            let dy = travel[1] - previous[1];
            *previous = travel;
            if dx != 0.0 || dy != 0.0 {
                self.outbox.emit(FocusUiAction::MoveBar { dx, dy });
            }
        }
        if d.phase == Phase::Up {
            self.drag_travel = None;
            self.sync_inside();
        }
    }
}

/// Commits the task after the floating row shows the checked state.
pub fn focus_bar_poll(bar: &mut FocusBar, clock: f64, tx: &mut Tx) -> bool {
    let Some((action, deadline @ Some(_))) = &mut bar.task_feedback else { return false };
    let due = deadline.unwrap_or(clock);
    if clock < due {
        tx.wake_at(due);
        return false;
    }
    let action = action.clone();
    *deadline = None;
    bar.run(action);
    false
}

// ------------------------------------------------------------------ view

/// A state that holds a [`FocusBar`]: the bar's own window state, or a bigger one (a preview).
/// The view's handlers reach the bar through it.
pub trait HasFocusBar: 'static {
    fn focus_bar(&self) -> &FocusBar;
    fn focus_bar_mut(&mut self) -> &mut FocusBar;
}

impl HasFocusBar for FocusBar {
    fn focus_bar(&self) -> &FocusBar {
        self
    }
    fn focus_bar_mut(&mut self) -> &mut FocusBar {
        self
    }
}

/// CSS `line-height: normal` for Inter: (ascender 0.96875 + descender 0.2421875) em, no line gap.
pub(crate) const INTER_NORMAL_LH: f32 = 1.210_937_5;

fn ui(size: f32, weight: u16) -> TextStyle {
    TextStyle::new(size, f32::from(weight)).lh(size * INTER_NORMAL_LH)
}

/// `.fbar-btn` with a label and a trailing 13 pt icon.
fn button<H: HasFocusBar>(key: &'static str, label: &'static str, glyph: &'static rune::Icon, action: FocusUiAction) -> El {
    bar_button::<H>(key, label, glyph, action, None, 13.0, Some((t::BTN_PAD_LEFT, t::BTN_PAD_RIGHT)))
}

fn bar_button<H: HasFocusBar>(
    key: &'static str, label: &'static str, glyph: &'static rune::Icon, action: FocusUiAction,
    width: Option<f32>, glyph_size: f32, padding: Option<(f32, f32)>,
) -> El {
    let label_y = if padding.is_none() { t::SPEEDRUN_BTN_TEXT_Y } else { 0.0 };
    let button = row()
        .key(key)
        .role("button")
        .label(label)
        .h(t::BTN_HEIGHT)
        .center_y()
        .radius(t::BTN_RADIUS_HOVER_BAR)
        .fill(color(t::BTN_BG))
        .hover_fill(color(t::BTN_BG_HOVER))
        .press_scale(t::PRESS_SCALE)
        .focusable(false)
        .on_press_tx(move |h: &mut H, tx| h.focus_bar_mut().press(action.clone(), tx))
        .child(text(label).font(ui(t::BTN_SIZE, t::BTN_WEIGHT_HOVER_BAR)).color(color(t::TEXT)).offset(0.0, label_y))
        .child(icon(glyph, glyph_size).color(color(t::TEXT)));
    match (width, padding) {
        (Some(width), Some((left, right))) => button.w(width).pl(left).pr(right).justify_between(),
        (Some(width), None) => button.w(width).gap(t::BTN_GAP).justify_center(),
        (None, Some((left, right))) => button.pl(left).pr(right).gap(t::BTN_GAP),
        (None, None) => button.gap(t::BTN_GAP),
    }
}

fn controls<H: HasFocusBar>(s: &FocusSession, timer: &str) -> El {
    let mut r = row().h_full().center_y().gap(t::ROW_GAP).px(t::ROW_PAD_X);
    if s.speedrun.is_some() {
        r = r.child(timer_pill(timer, true));
    }
    if s.status == Status::Completed {
        if s.speedrun.is_none() {
            r = r.child(button::<H>(keys::EXTEND, "5 min", &icons::PLUS, FocusUiAction::Extend(5 * 60_000)));
        }
    } else {
        let (key, label, glyph, action, width) = if s.status == Status::Paused {
            (keys::RESUME, "Resume", &icons::PLAY, FocusUiAction::Resume, t::RESUME_WIDTH)
        } else {
            (keys::PAUSE, "Pause", &icons::PAUSE, FocusUiAction::Pause(None), t::PAUSE_WIDTH)
        };
        let (done, complete, padding) = match &s.speedrun {
            Some(run) => ("Mark done", FocusUiAction::MarkSpeedrunTask { session_id: s.id.clone(), index: run.index, task: s.goal.clone() },
                None),
            None => ("Complete", FocusUiAction::Complete, Some((t::COMPLETE_PAD_LEFT, t::BTN_PAD_RIGHT))),
        };
        let pause_padding = s.speedrun.is_none().then_some((t::BTN_PAD_LEFT, t::PAUSE_ICON_RIGHT));
        r = r.child(bar_button::<H>(key, label, glyph, action, Some(width), 13.0, pause_padding))
            .child(bar_button::<H>(keys::COMPLETE, done, &icons::CHECK_CIRCLE, complete,
                Some(t::DONE_WIDTH), t::CHECK_SIZE, padding));
    }
    let more = row()
        .key(keys::MORE)
        .role("button")
        .label("More")
        .w(t::BTN_ICON_WIDTH)
        .h(t::BTN_HEIGHT)
        .center()
        .radius(t::BTN_RADIUS_HOVER_BAR)
        .fill(color(t::BTN_BG))
        .hover_fill(color(t::BTN_BG_HOVER))
        .press_scale(t::PRESS_SCALE)
        .focusable(false)
        .on_press(|h: &mut H| h.focus_bar_mut().toggle_menu())
        .child(icon(&icons::ELLIPSIS, 13.0).color(color(t::TEXT)));
    let grip = row()
        .key(keys::GRIP)
        .label("Drag to move")
        .w(t::GRIP_WIDTH)
        .h(t::GRIP_HEIGHT)
        .center()
        .cursor(Cursor::Grab)
        .drag_threshold(0.0)
        .on_drag(|h: &mut H, d: &mut Drag, _: &mut Tx| h.focus_bar_mut().drag(d))
        .mr(t::GRIP_RIGHT)
        .child(icon(&icons::DRAG_HANDLE, t::GRIP_SIZE).color(color(t::TEXT)));
    r.child(more).child(spacer()).child(grip)
}

fn timer_pill(timer: &str, speedrun: bool) -> El {
    use app_core::tokens::font;
    let (timer_size, timer_family) = if speedrun { (t::SPEEDRUN_TIMER_SIZE, font::UI[1]) } else { (t::TIMER_SIZE, font::MONO[1]) };
    let counter_font = TextStyle::new(timer_size, f32::from(t::TIMER_WEIGHT)).family(Family::Named(timer_family));
    row().key(keys::TIMER).h(t::TIMER_HEIGHT).min_w(t::TIMER_MIN_WIDTH).px(t::TIMER_PAD_X)
        .center().radius(t::TIMER_RADIUS).fill(color(t::TIMER_BG))
        .child(text(timer).font(counter_font).color(color(t::TIMER_TEXT)))
}

fn resting(timer: &str, title: String, speedrun: bool) -> El {
    use app_core::tokens::font;
    row()
        .h_full()
        .center_y()
        .gap(t::ROW_GAP)
        .px(t::ROW_PAD_X)
        .child(timer_pill(timer, speedrun))
        .child(text(title).key(keys::TITLE).ml(t::TITLE_MARGIN_LEFT).min_w(0.0)
            .font(ui(t::TITLE_SIZE, if speedrun { font::MEDIUM } else { font::REGULAR })).color(color(t::TEXT)).truncate())
}

fn task_chip<H: HasFocusBar>(task: &str, action: FocusUiAction, checked: bool, hovered: bool, reduced_motion: bool) -> El {
    use app_core::tokens::{ACCENT, Theme, font};
    let size = t::TASK_CHIP_ICON_SIZE;
    let label_width = t::WIDTH - 2.0 * t::TASK_CHIP_PAD_X - t::TASK_CHIP_GAP - size;
    let style = ui(t::TASK_CHIP_FONT_SIZE, font::REGULAR).family(Family::Named(font::UI[1]));
    let expanded = hovered && rune::text::measure(task, &[], style, None).0 > label_width;
    let mut checkbox = el().key(keys::TASK_CHECKBOX).size(size, size).min_w(size).center()
        .radius(t::TASK_CHIP_ICON_RADIUS).border(t::TASK_CHIP_ICON_STROKE, color(ACCENT));
    let mut label = text(task).key("fbar-task-label").min_w(0.0).color(color(t::TEXT)).font(style);
    if checked {
        let mut fill = el().key("fbar-task-checked-fill").size(size - 4.0, size - 4.0)
            .radius(t::TASK_CHIP_ICON_RADIUS).fill(color(ACCENT));
        if !reduced_motion {
            fill = fill.transition(Transition {
                insertion: rune::Effect { scale: 0.35, opacity: 0.0, anchor: Vec2::new(0.5, 0.5), ..rune::Effect::IDENTITY },
                removal: rune::Effect::IDENTITY,
                pop_layout: true,
                springs: SpringPair::new(Spring::new(0.12, 0.0), Spring::NONE),
            });
        }
        checkbox = checkbox.child(fill);
        label = label.color(color(Theme::DARK.text_2)).strike(0, task.len(), None);
    }
    let chip = row().key(keys::NEXT_TASK).mt(t::TASK_CHIP_OFFSET)
        .max_w(t::WIDTH).px(t::TASK_CHIP_PAD_X).gap(t::TASK_CHIP_GAP)
        .center_y().radius(t::RADIUS_HOVER).fill(color(t::TASK_CHIP_BG))
        .role("checkbox").checked(checked).label(task).focusable(false).cursor(Cursor::Pointer).hit()
        .on_hover_change(|h: &mut H, inside, tx| {
            h.focus_bar_mut().task_hover = inside;
            tx.instant();
        })
        .on_press_tx(move |h: &mut H, tx| h.focus_bar_mut().press(action.clone(), tx))
        .child(checkbox);
    if expanded {
        // Keep the expanded text on the same inset as the sides. Reserve a
        // final inset below the scroll area so it never leaves the overlay.
        let padding = t::TASK_CHIP_PAD_X;
        let max_text_height = t::WINDOW_H - t::STAGE_PAD_TOP - t::HEIGHT - t::TASK_CHIP_OFFSET - 3.0 * padding;
        chip.py(padding).min_h(t::TASK_CHIP_HEIGHT)
            .child(col().key("fbar-task-scroll").w(label_width).max_h(max_text_height)
                .scroll(ScrollSpec::default()).child(label.w_full().wrap_anywhere()))
    } else {
        chip.h(t::TASK_CHIP_HEIGHT).child(label.truncate())
    }
}

fn menu<H: HasFocusBar>(items: &[MenuItem]) -> El {
    // `@starting-style`: fades in from `translateY(-4px) scale(0.98)` over 140 ms; React unmounts it at once.
    let enter = Spring::new(t::MENU_ANIM_MS as f32 / 1000.0, 0.0);
    let transition = Transition {
        insertion: rune::Effect { opacity: 0.0, scale: t::MENU_ANIM_FROM_SCALE, anchor: Vec2::new(0.5, 0.0), offset: Vec2::new(0.0, t::MENU_ANIM_FROM_Y), ..rune::Effect::IDENTITY },
        removal: rune::Effect::IDENTITY,
        pop_layout: true,
        springs: SpringPair::new(enter, Spring::NONE),
    };
    let mut m = col()
        .key(keys::MENU)
        .role("menu")
        .hit()
        .mt(t::MENU_MARGIN_TOP)
        .w(t::MENU_WIDTH)
        .padding(t::MENU_PAD)
        .radius(t::MENU_RADIUS)
        .fill(color(t::MENU_BG))
        .border(1.0, color(t::MENU_BORDER))
        .border_layout()
        .box_shadow(shadow(t::MENU_SHADOW))
        .transition(transition)
        .on_hover_change(|h: &mut H, inside: bool, _: &mut Tx| h.focus_bar_mut().set_hover(inside));
    for &item in items {
        let fg = if item.destructive() { t::MENU_DESTRUCTIVE } else { t::TEXT };
        m = m.child(
            row()
                .key(item.key())
                .role("menuitem")
                .label(item.label())
                .h(t::MENU_ITEM_HEIGHT)
                .px(t::MENU_ITEM_PAD_X)
                .center_y()
                .radius(t::MENU_ITEM_RADIUS)
                .hover_fill(color(t::MENU_ITEM_HOVER))
                .focusable(false)
                .on_press(move |h: &mut H| h.focus_bar_mut().pick(item))
                .child(text(item.label()).font(ui(t::MENU_ITEM_SIZE, t::MENU_ITEM_WEIGHT)).color(color(fg))),
        );
    }
    m
}

/// The Focus Bar window's view: the bar centred at the top, the menu under it. Nothing
/// without a session. Everything else stays transparent and click-through.
pub fn focus_bar_view<H: HasFocusBar>(host: &H, cx: &mut Cx<H>) -> El {
    let s = host.focus_bar();
    let stage = col().key("fbar-stage").w_full().h_full().items_center().pt(t::STAGE_PAD_TOP);
    let Some(session) = &s.session else { return stage };
    let inside = s.inside();
    let (fill, border) = match s.fill() {
        BarFill::Running => (t::FILL_RUNNING, t::BORDER),
        BarFill::Paused => (t::FILL_PAUSED, t::BORDER),
        BarFill::Completed => (t::FILL_COMPLETED, t::BORDER_COMPLETED),
        BarFill::Alert => (t::FILL_ALERT, if session.status == Status::Completed { t::BORDER_COMPLETED } else { t::BORDER }),
    };
    let speedrun = session.speedrun.is_some();
    let radius = t::RADIUS_HOVER;
    let (width, height) = t::dimensions();
    let width = if speedrun && inside { t::SPEEDRUN_CONTROLS_WIDTH } else { width };
    let next_task = session.speedrun.as_ref()
        .filter(|_| session.status != Status::Completed)
        .and_then(|run| run.active_task().map(|task| (task, run.index)));
    let inner_w = width - 2.0;
    let timer = if next_task.is_some() { model::timer_text(session, s.now) } else { model::bar_counter(session, s.now) };
    let (fill_width, fill) = session.speedrun.as_ref().map_or((t::STATUS_STRIPE_WIDTH, fill), |run| {
        let total = run.tasks.len();
        let done = if session.status == Status::Completed { total } else { run.index };
        let (progress, color) = t::speedrun_fill(done, total);
        (inner_w * progress, if session.status == Status::Paused { t::FILL_PAUSED } else { color })
    });
    let progress = el()
        .key(keys::FILL)
        .absolute(0.0, 0.0)
        .h_full()
        .w(fill_width)
        .fill(color(fill));
    // `overflow: hidden` clips to the padding box, whose corners are the border radius less the border.
    let clip = el().absolute(0.0, 0.0).w(inner_w).h(height - 2.0).clip_rounded(radius - 1.0).child(progress);
    let reduced_motion = cx.system_reduced_motion();
    let content = if inside {
        let layer = controls::<H>(session, &timer)
            .key("fbar-controls")
            .absolute(0.0, 0.0)
            .w(inner_w)
            .h(height - 2.0)
            .animated_changes();
        if reduced_motion {
            layer
        } else {
            layer
                .transition(Transition::opacity())
                .transition_motion(Curve::tween(0.15, Easing::EASE_OUT), Curve::tween(0.10, Easing::EASE_OUT))
        }
    } else {
        let layer = resting(&timer, s.title(), speedrun)
            .key("fbar-resting")
            .absolute(0.0, 0.0)
            .w(inner_w)
            .h(height - 2.0)
            .animated_changes();
        if reduced_motion {
            layer
        } else {
            layer
                .transition(Transition::opacity())
                .transition_motion(Curve::tween(0.10, Easing::EASE_OUT), Curve::tween(0.15, Easing::EASE_OUT))
        }
    };
    let mut bar = col()
        .key(keys::BAR)
        .role("status")
        .label(if let Some(run) = &session.speedrun {
            if session.status == Status::Completed {
                "Todo List Speedrun complete".into()
            } else {
                let status = if session.status == Status::Paused { "Paused, " } else { "" };
                format!("Todo List Speedrun: {status}{}, {} tasks left", session.goal, run.tasks.len().saturating_sub(run.index))
            }
        } else {
            format!("Focus session: {}, {timer}", session.goal)
        })
        .hit()
        .w(width)
        .h(height)
        .radius(radius)
        .fill(color(t::BG))
        .border(1.0, color(border))
        .border_layout();
    for sh in t::SHADOW {
        bar = bar.box_shadow(shadow(sh));
    }
    // Speedrun controls widen the bar on hover. Commit their layout with the hit regions.
    let bar = if speedrun { bar.instant_changes() } else { bar };
    let bar = bar.on_hover_change(|h: &mut H, inside: bool, _: &mut Tx| h.focus_bar_mut().set_hover(inside))
        .child(clip).child(content);
    let mut stage = stage.child(bar);
    if let Some((task, index)) = next_task {
        stage = stage.child(task_chip::<H>(task, FocusUiAction::MarkSpeedrunTask { session_id: session.id.clone(), index, task: task.to_owned() },
            s.task_feedback.is_some(), s.task_hover && !s.menu, cx.system_reduced_motion()));
    }
    if s.menu {
        stage.child(menu::<H>(&model::menu_items(session)))
    } else {
        stage
    }
}

/// Font families for an `AppSpec` hosting the Focus UI: `--font` and `--mono` as registered by the
/// bundled variable fonts (their name tables say "Inter" and "Geist Mono").
pub const FAMILIES: (&str, &str) = ("Inter", "Geist Mono");

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::tokens::font;
    use focus_engine::Mode;

    #[test]
    fn families_are_the_token_stacks() {
        // `--font` is "Inter Variable", "Inter", …; `--mono` is "Geist Mono Variable", "Geist Mono", ….
        assert_eq!(font::UI[1], FAMILIES.0);
        assert_eq!(font::MONO[1], FAMILIES.1);
    }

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
            running_since: (status == Status::Running).then_some(1_000_000),
            status,
            paused_until: None,
            break_notified: false,
            snoozed: Default::default(),
            in_taskbar: false,
            completed_at: None,
            auto_completed: None,
        }
    }

    #[test]
    fn text_rules() {
        let mut b = FocusBar::new();
        b.set_session(Some(session(Status::Running)), 1_000_000 + 10_000);
        assert_eq!(b.timer().as_deref(), Some("18:20"));
        assert_eq!(b.title(), "Write the quarterly report");
        assert_eq!(b.fill(), BarFill::Running);
        b.set_session(Some(session(Status::Paused)), 5_000_000);
        assert_eq!(b.timer().as_deref(), Some("18:30"));
        assert_eq!(b.title(), "Write the quarterly report \u{b7} Paused");
        assert_eq!(b.fill(), BarFill::Paused);
        b.show_toast("Demo Chat is blocked", 5_000_000);
        assert_eq!(b.title(), "Demo Chat is blocked");
        assert_eq!(b.fill(), BarFill::Alert);
        assert_eq!(b.next_deadline(), Some(5_003_200));
        b.tick(5_003_199);
        assert_eq!(b.fill(), BarFill::Alert);
        b.tick(5_003_200);
        assert_eq!(b.fill(), BarFill::Paused);
    }

    #[test]
    fn errors_win_over_toasts() {
        let mut b = FocusBar::new();
        b.set_session(Some(session(Status::Running)), 1_000_000);
        b.show_toast("toast", 1_000_000);
        b.show_error("The session isn\u{2019}t paused", 1_000_000);
        assert_eq!(b.title(), "The session isn\u{2019}t paused");
    }

    #[test]
    fn break_timer_counts_the_break() {
        let mut s = session(Status::Paused);
        s.paused_until = Some(2_000_000 + 300_000);
        let mut b = FocusBar::new();
        b.set_session(Some(s), 2_000_000);
        assert_eq!(b.timer().as_deref(), Some("05:00"));
    }

    #[test]
    fn completed_bar() {
        let mut s = session(Status::Completed);
        s.completed_at = Some(10);
        let mut b = FocusBar::new();
        b.set_session(Some(s), 20);
        assert_eq!(b.progress(), 1.0);
        assert_eq!(b.title(), "Session complete");
        assert_eq!(b.timer().as_deref(), Some("06:30"));
        assert_eq!(b.menu_items(), vec![MenuItem::Done]);
    }
}
