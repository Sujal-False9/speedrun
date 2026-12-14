//! What the Focus UI asks for. The `app` crate routes each [`FocusUiAction`] with
//! [`FocusUiAction::route`]: engine events go to `focus_engine::Engine::step`, the rest are window
//! or launcher work the Electron main process did in its IPC handlers (focus.cjs:552-588).

use std::rc::Rc;

use focus_engine::{BlockedAction, Event};

/// One user action in the Focus Bar or the blocked screen.
#[derive(Debug, Clone, PartialEq)]
pub enum FocusUiAction {
    /// `focus:pause` (FocusBar.tsx:103 sends `null`: "Until I Resume").
    Pause(Option<i64>),
    /// `focus:resume`.
    Resume,
    /// `focus:complete` (by hand).
    Complete,
    MarkSpeedrunTask { session_id: String, index: usize, task: String },
    /// `focus:extend` (the completed bar's `5 min +` sends 300 000).
    Extend(i64),
    /// `focus:cancel` (`Cancel Session`, and `Done` on a completed bar).
    Cancel,
    /// `focus:restart`.
    Restart,
    /// `focus:taskbar` (`Move to Taskbar` sends `true`).
    SetTaskbar(bool),
    /// `focus:open-edit`: the launcher opens at `focus-edit`.
    OpenEdit,
    /// `focus:open-pause`: the launcher opens at `focus-pause` (the Take a Break list).
    OpenPause,
    /// `focus:blocked-action` from the blocked screen.
    Blocked(BlockedAction),
    /// `focus:bar-mouse`: the pointer entered or left the bar and its menu, or the menu opened or
    /// closed. Electron makes the window click-through while `inside` is false (focus.cjs:571).
    BarMouse { inside: bool },
    /// `focus:bar-move`: drag the bar window by this many points (FocusBar.tsx:81-88). The host
    /// rounds, clamps each axis to ±2000 ([`clamp_bar_move`]) and marks the bar as moved.
    MoveBar { dx: f32, dy: f32 },
}

/// Where a [`FocusUiAction`] goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    /// Feed to `Engine::step(event, now)`. On `Err`, call `FocusBar::show_error` with the message
    /// (FocusBar.tsx:41-46 shows failed actions on the bar).
    Engine(Event),
    /// Show the launcher at this view id (`showLauncherView`, focus.cjs:563-564).
    LauncherView(&'static str),
    /// Make the bar window take the mouse (`true`) or let clicks through (`false`).
    BarMouse(bool),
    /// Move the bar window by this many whole points, already clamped.
    MoveBar(i32, i32),
}

impl FocusUiAction {
    /// The engine event for this action, if it is one.
    pub fn event(&self) -> Option<Event> {
        match self.route() {
            Route::Engine(e) => Some(e),
            _ => None,
        }
    }

    pub fn route(&self) -> Route {
        match *self {
            FocusUiAction::Pause(ms) => Route::Engine(Event::Pause(ms)),
            FocusUiAction::Resume => Route::Engine(Event::Resume),
            FocusUiAction::Complete => Route::Engine(Event::Complete),
            FocusUiAction::MarkSpeedrunTask { ref session_id, index, ref task } => {
                Route::Engine(Event::MarkSpeedrunTask { session_id: session_id.clone(), index, task: task.clone() })
            }
            FocusUiAction::Extend(ms) => Route::Engine(Event::Extend(ms)),
            FocusUiAction::Cancel => Route::Engine(Event::Cancel),
            FocusUiAction::Restart => Route::Engine(Event::Restart),
            FocusUiAction::SetTaskbar(on) => Route::Engine(Event::SetTaskbar(on)),
            FocusUiAction::OpenEdit => Route::LauncherView("focus-edit"),
            FocusUiAction::OpenPause => Route::LauncherView("focus-pause"),
            FocusUiAction::Blocked(a) => Route::Engine(Event::BlockedAction(a)),
            FocusUiAction::BarMouse { inside } => Route::BarMouse(inside),
            FocusUiAction::MoveBar { dx, dy } => {
                let (x, y) = clamp_bar_move(dx, dy);
                Route::MoveBar(x, y)
            }
        }
    }
}

/// focus.cjs:574-576: `Math.max(-2000, Math.min(2000, Math.round(Number(d) || 0)))` per axis.
pub fn clamp_bar_move(dx: f32, dy: f32) -> (i32, i32) {
    let c = |v: f32| if v.is_finite() { js_round(v).clamp(-2000.0, 2000.0) as i32 } else { 0 };
    (c(dx), c(dy))
}

/// JS `Math.round`: halves go toward +infinity.
fn js_round(v: f32) -> f32 {
    (v + 0.5).floor()
}

/// Receives actions as they happen. Without one, actions queue until `take_actions`.
pub type ActionSink = Rc<dyn Fn(FocusUiAction)>;

/// The queue every Focus UI state keeps: actions go to the sink when one is set, else they wait.
#[derive(Default, Clone)]
pub(crate) struct Outbox {
    queued: Vec<FocusUiAction>,
    sink: Option<ActionSink>,
}

impl Outbox {
    pub(crate) fn emit(&mut self, action: FocusUiAction) {
        match &self.sink {
            Some(sink) => sink(action),
            None => self.queued.push(action),
        }
    }

    pub(crate) fn take(&mut self) -> Vec<FocusUiAction> {
        std::mem::take(&mut self.queued)
    }

    pub(crate) fn set_sink(&mut self, sink: Option<ActionSink>) {
        self.sink = sink;
        if let Some(sink) = &self.sink {
            for a in std::mem::take(&mut self.queued) {
                sink(a);
            }
        }
    }
}

impl std::fmt::Debug for Outbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Outbox").field("queued", &self.queued).field("sink", &self.sink.is_some()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes() {
        assert_eq!(FocusUiAction::Pause(None).event(), Some(Event::Pause(None)));
        assert_eq!(FocusUiAction::Extend(300_000).event(), Some(Event::Extend(300_000)));
        assert_eq!(FocusUiAction::SetTaskbar(true).event(), Some(Event::SetTaskbar(true)));
        assert_eq!(FocusUiAction::Blocked(BlockedAction::Snooze).event(), Some(Event::BlockedAction(BlockedAction::Snooze)));
        assert_eq!(FocusUiAction::OpenPause.route(), Route::LauncherView("focus-pause"));
        assert_eq!(FocusUiAction::OpenEdit.route(), Route::LauncherView("focus-edit"));
        assert_eq!(FocusUiAction::OpenEdit.event(), None);
        assert_eq!(FocusUiAction::BarMouse { inside: true }.route(), Route::BarMouse(true));
        assert_eq!(FocusUiAction::MoveBar { dx: 2.5, dy: -9000.0 }.route(), Route::MoveBar(3, -2000));
    }

    #[test]
    fn clamp_matches_js() {
        assert_eq!(clamp_bar_move(-2.5, 0.49), (-2, 0));
        assert_eq!(clamp_bar_move(f32::NAN, 2001.0), (0, 2000));
    }

    #[test]
    fn outbox_flushes_into_a_late_sink() {
        let mut o = Outbox::default();
        o.emit(FocusUiAction::Cancel);
        let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
        let s2 = seen.clone();
        o.set_sink(Some(Rc::new(move |a| s2.borrow_mut().push(a))));
        o.emit(FocusUiAction::Resume);
        assert_eq!(*seen.borrow(), vec![FocusUiAction::Cancel, FocusUiAction::Resume]);
        assert!(o.take().is_empty());
    }
}
