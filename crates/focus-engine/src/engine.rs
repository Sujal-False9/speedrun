//! The session state machine (focus.cjs:316-529, 552-568, 608-614). Every input is an [`Event`]
//! plus the current epoch-ms time; every output is an [`Effect`] the UI/Win32 layer performs.
//! Nothing here reads the clock, touches a window or does I/O.

use crate::categories::{SOCIAL_MEDIA_ID, all_categories};
use crate::rules::{self, is_browser};
use crate::time::{elapsed, fmt, remaining, task_elapsed};
use crate::types::{
    BlockedInfo, COMPLETED_LINGER_MS, FocusCategory, FocusDb, FocusItem, FocusLink, FocusSession, FocusSetup, FocusState, Foreground, HistoryEntry, MAX_SESSION_MS, Mode, REHANDLE_MS, RunningApp,
    SNOOZE_MS, Speedrun, SpeedrunRun, SpeedrunTaskCompletion, Status, Verdict, VerdictKind,
};
use crate::validate::{CategoryInput, FocusError, check_len, clean_category, clean_setup, err};

/// Buttons on the blocked overlay (`focus:blocked-action`, focus.cjs:552).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockedAction {
    Snooze,
    Pause,
    Close,
    Dismiss,
}

/// Inputs to [`step`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Start(FocusSetup),
    StartSpeedrun { note_id: String, list_title: String, tasks: Vec<String> },
    MarkSpeedrunTask { session_id: String, index: usize, task: String },
    Edit(FocusSetup),
    /// Start from the last setup, or complete the current session. Emits [`Effect::Toggled`].
    Toggle,
    /// Pause; `Some(ms)` is a break that ends at `now + ms`, `None` (or `Some(0)`) is "Until I Resume".
    Pause(Option<i64>),
    Resume,
    /// Complete by hand (`complete(false)`).
    Complete,
    Cancel,
    Restart,
    /// Add time; a completed session starts running again.
    Extend(i64),
    /// Let a rule key through for [`SNOOZE_MS`].
    Snooze(String),
    SetTaskbar(bool),
    /// Once a second (focus.cjs:500).
    Tick,
    /// The machine is going to sleep (`powerMonitor` `suspend`).
    Suspend,
    /// The machine woke up (`powerMonitor` `resume`).
    Wake,
    BlockedAction(BlockedAction),
    /// The user clicked the "Break's over" notification.
    BreakNotificationClicked,
    SaveCategory(CategoryInput),
    DeleteCategory(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlowColor {
    Green,
    Orange,
}

/// What clicking a notification should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyAction {
    /// Send [`Event::BreakNotificationClicked`].
    ResumeFromBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleOutcome {
    Started,
    Stopped,
    NeedsSetup,
}

/// Work for the UI/Win32 layer, in the order Electron does it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// State changed: persist focus.json (Electron debounces 300 ms), broadcast
    /// [`Engine::state`], and show/hide the Focus Bar per [`Engine::bar_visible`].
    Changed,
    Notify { title: String, body: String, action: Option<NotifyAction> },
    /// Full-screen edge glow on the display under the cursor, hidden after 1900 ms.
    Glow(GlowColor),
    /// Show (or update) the blocked overlay, focused, on the display under the cursor.
    ShowBlocked(BlockedInfo),
    HideBlocked,
    /// Ask a process (lower-case exe, no `.exe`) to quit.
    CloseApp(String),
    /// Close the active tab of the browser window `hwnd`.
    CloseTab { hwnd: u64 },
    /// Toast on the Focus Bar, `at` is epoch ms.
    BarToast { text: String, key: String, at: i64 },
    /// A session started from a note was completed: tick its task.
    LinkCompleted(FocusLink),
    Toggled(ToggleOutcome),
    CategorySaved(FocusCategory),
    /// Read the foreground window and call [`Engine::enforce`].
    CheckForeground,
    /// List running processes and call [`Engine::sweep`].
    CheckRunning,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct LastHandled {
    hwnd: u64,
    key: String,
    at: i64,
}

/// Focus state plus the main process's in-memory bookkeeping.
#[derive(Debug, Clone)]
pub struct Engine {
    db: FocusDb,
    blocked_info: Option<BlockedInfo>,
    last_handled: LastHandled,
    paused_by_sleep: bool,
    sweep_tick: u64,
    id_state: u64,
}

/// Applies one event. Errors carry Electron's message and leave the state unchanged.
pub fn step(engine: &mut Engine, event: Event, now: i64) -> Result<Vec<Effect>, FocusError> {
    engine.step(event, now)
}

impl Engine {
    /// `id_seed` feeds the session/category id generator; pass something that differs per run
    /// (e.g. start time ^ process id). Ids are UUID-v4 shaped like `crypto.randomUUID()`.
    pub fn new(db: FocusDb, id_seed: u64) -> Self {
        let mut db = db;
        if db.session.as_ref().is_some_and(|s| s.status == Status::Completed) {
            db.session = None;
        }
        if let Some(session) = &mut db.session
            && session.speedrun.is_some()
            && session.items.is_empty()
        {
            session.items.push(FocusItem::category(SOCIAL_MEDIA_ID));
        }
        Self { db, blocked_info: None, last_handled: LastHandled::default(), paused_by_sleep: false, sweep_tick: 0, id_state: id_seed }
    }

    pub fn db(&self) -> &FocusDb {
        &self.db
    }

    pub fn session(&self) -> Option<&FocusSession> {
        self.db.session.as_ref()
    }

    /// Replace the outstanding queue from the linked checklist, keeping the timer and tasks
    /// already completed through Speedrun.
    pub fn sync_speedrun_tasks(&mut self, note_id: &str, ordered: Vec<String>, now: i64) -> Result<Vec<Effect>, FocusError> {
        let Some(session) = self.db.session.as_mut().filter(|s| s.status != Status::Completed) else { return Ok(Vec::new()) };
        let Some(run) = session.speedrun.as_mut().filter(|run| run.note_id == note_id) else { return Ok(Vec::new()) };
        if run.tasks.get(run.index..).is_none_or(|remaining| remaining == ordered) { return Ok(Vec::new()); }

        run.tasks.truncate(run.index);
        run.tasks.extend(ordered);
        if let Some(task) = run.active_task() {
            session.goal = task.to_owned();
            Ok(vec![Effect::Changed])
        } else {
            let mut effects = Vec::new();
            self.complete(false, now, &mut effects)?;
            Ok(effects)
        }
    }

    /// Built-in then user categories.
    pub fn categories(&self) -> Vec<FocusCategory> {
        all_categories(&self.db.categories)
    }

    /// `publicState()` (focus.cjs:190).
    pub fn state(&self, now: i64) -> FocusState {
        FocusState { session: self.db.session.clone(), last_setup: self.db.last_setup.clone(), categories: self.categories(), now }
    }

    /// What the blocked overlay currently shows, if it is up.
    pub fn blocked_info(&self) -> Option<&BlockedInfo> {
        self.blocked_info.as_ref()
    }

    /// Show the floating bar for running or paused sessions outside the taskbar.
    pub fn bar_visible(&self) -> bool {
        self.db.session.as_ref().is_some_and(|s| s.status != Status::Completed && !s.in_taskbar)
    }

    pub fn verdict(&self, fg: &Foreground) -> Option<Verdict> {
        let s = self.db.session.as_ref()?;
        rules::verdict(s, fg, &self.categories())
    }

    pub fn step(&mut self, event: Event, now: i64) -> Result<Vec<Effect>, FocusError> {
        let mut out = Vec::new();
        match event {
            Event::Start(setup) => self.start(&setup, None, now, &mut out)?,
            Event::StartSpeedrun { note_id, list_title, tasks } => {
                if self.session().is_some_and(|s| s.status != Status::Completed) {
                    return err("Finish or cancel the current Focus session first");
                }
                let Some(first) = tasks.first().filter(|_| !note_id.is_empty()) else {
                    return err("The current note has no unchecked tasks");
                };
                let setup = FocusSetup {
                    goal: first.clone(),
                    items: vec![FocusItem::category(SOCIAL_MEDIA_ID)],
                    ..FocusSetup::default()
                };
                let speedrun = Speedrun { note_id, list_title, tasks, index: 0, task_started_at_elapsed_ms: Some(0) };
                self.start(&setup, Some(speedrun), now, &mut out)?;
            }
            Event::MarkSpeedrunTask { session_id, index, task } => self.mark_speedrun_task(&session_id, index, &task, now, &mut out)?,
            Event::Edit(setup) => self.edit(&setup, &mut out)?,
            Event::Toggle => {
                let outcome = if self.db.session.as_ref().is_some_and(|s| s.status != Status::Completed) {
                    if self.session().is_some_and(|s| s.speedrun.is_some()) {
                        self.cancel(now, &mut out);
                    } else {
                        self.complete(false, now, &mut out)?;
                    }
                    ToggleOutcome::Stopped
                } else if let Some(last) = self.db.last_setup.clone() {
                    self.start(&last, None, now, &mut out)?;
                    ToggleOutcome::Started
                } else {
                    ToggleOutcome::NeedsSetup
                };
                out.push(Effect::Toggled(outcome));
            }
            Event::Pause(ms) => self.pause(ms, now, &mut out)?,
            Event::Resume => self.resume(now, &mut out)?,
            Event::Complete => {
                if self.session().is_some_and(|s| s.speedrun.is_some()) {
                    return err("Use Mark done to finish a speedrun task");
                }
                self.complete(false, now, &mut out)?;
            }
            Event::Cancel => self.cancel(now, &mut out),
            Event::Restart => {
                let Some(s) = &self.db.session else { return err("No focus session") };
                if s.speedrun.is_some() {
                    return err("Start a new speedrun from the dock");
                }
                // The link is dropped and items are re-cleaned (focus.cjs:440).
                let setup = FocusSetup { goal: s.goal.clone(), mode: s.mode, items: s.items.clone(), duration_ms: s.duration_ms, link: None };
                self.start(&setup, None, now, &mut out)?;
            }
            Event::Extend(ms) => self.extend(ms, now, &mut out)?,
            Event::Snooze(key) => self.snooze(&key, now, &mut out)?,
            Event::SetTaskbar(on) => {
                if let Some(s) = &mut self.db.session {
                    s.in_taskbar = on;
                    out.push(Effect::Changed);
                }
            }
            Event::Tick => self.tick(now, &mut out)?,
            Event::Suspend => {
                if self.status() == Some(Status::Running) {
                    self.pause(None, now, &mut out)?;
                    self.paused_by_sleep = true;
                }
            }
            Event::Wake => {
                if self.paused_by_sleep && self.status() == Some(Status::Paused) {
                    self.resume(now, &mut out)?;
                }
                self.paused_by_sleep = false;
            }
            Event::BlockedAction(action) => self.blocked_action(action, now, &mut out)?,
            Event::BreakNotificationClicked => {
                if self.status() == Some(Status::Paused) {
                    self.resume(now, &mut out)?;
                }
            }
            Event::SaveCategory(input) => {
                let fresh = format!("c-{}", self.uuid());
                let next = clean_category(&input, &self.db.categories, || fresh)?;
                self.db.categories.retain(|c| c.id != next.id);
                self.db.categories.push(next.clone());
                out.push(Effect::Changed);
                out.push(Effect::CategorySaved(next));
            }
            Event::DeleteCategory(id) => {
                let id = check_len(&id, 80)?;
                self.db.categories.retain(|c| c.id != id);
                out.push(Effect::Changed);
            }
        }
        Ok(out)
    }

    /// One enforcement pass for the foreground window (`enforce`, focus.cjs:441-470).
    /// `own_window` is true when `fg.hwnd` belongs to this app (bar, overlays, launcher).
    pub fn enforce(&mut self, fg: &Foreground, own_window: bool, now: i64) -> Vec<Effect> {
        let mut out = Vec::new();
        let Some(s) = self.db.session.as_ref().filter(|s| s.status == Status::Running) else { return out };
        if fg.hwnd == 0 || own_window {
            return out;
        }
        let v = rules::verdict(s, fg, &self.categories());
        let v = match v {
            Some(v) if !s.is_snoozed(&v.key, now) => v,
            _ => {
                if self.blocked_info.as_ref().is_some_and(|b| b.hwnd != fg.hwnd) {
                    self.hide_blocked(&mut out);
                }
                return out;
            }
        };
        if self.blocked_info.as_ref().is_some_and(|b| b.hwnd == fg.hwnd && b.key == v.key) {
            return out;
        }
        let lh = &self.last_handled;
        if lh.hwnd == fg.hwnd && lh.key == v.key && now - lh.at < REHANDLE_MS {
            return out;
        }
        self.last_handled = LastHandled { hwnd: fg.hwnd, key: v.key.clone(), at: now };

        match &v.exe {
            Some(exe) if v.kind == VerdictKind::App && s.mode == Mode::Block && !is_browser(exe) => {
                // Block mode: the app quits, with an orange glow and a toast on the Focus Bar.
                out.push(Effect::CloseApp(exe.clone()));
                out.push(Effect::Glow(GlowColor::Orange));
                out.push(Effect::BarToast { text: format!("{} is blocked", v.label), key: v.key, at: now });
            }
            _ => {
                let info = BlockedInfo { kind: v.kind, label: v.label, key: v.key, exe: v.exe, hwnd: fg.hwnd, goal: s.goal.clone(), snooze_minutes: SNOOZE_MS / 60_000 };
                out.push(Effect::Glow(GlowColor::Orange));
                self.blocked_info = Some(info.clone());
                out.push(Effect::ShowBlocked(info));
            }
        }
        out
    }

    /// Block mode closes blocked apps that are running in the background (`sweep`, focus.cjs:473-498).
    pub fn sweep(&mut self, running: &[RunningApp], now: i64) -> Vec<Effect> {
        let Some(s) = &self.db.session else { return vec![] };
        let mut out = Vec::new();
        for hit in rules::sweep(s, running, &self.categories(), now) {
            out.push(Effect::CloseApp(hit.exe.clone()));
            out.push(Effect::Glow(GlowColor::Orange));
            out.push(Effect::BarToast { text: format!("{} is blocked", hit.name), key: format!("app:{}", hit.exe), at: now });
        }
        out
    }

    // ------------------------------------------------------------ lifecycle

    fn status(&self) -> Option<Status> {
        self.db.session.as_ref().map(|s| s.status)
    }

    fn close_blocked_running(&self, out: &mut Vec<Effect>) {
        if let Some(s) = &self.db.session {
            out.extend(rules::exes_to_close_on_start(s, &self.categories()).into_iter().map(Effect::CloseApp));
        }
    }

    fn hide_blocked(&mut self, out: &mut Vec<Effect>) {
        if self.blocked_info.take().is_some() {
            out.push(Effect::HideBlocked);
        }
    }

    fn record_speedrun_end(&mut self, now: i64, cancelled: bool) {
        let Some(s) = self.db.session.as_ref() else { return };
        let Some(run) = &s.speedrun else { return };
        self.db.speedrun_runs.push(SpeedrunRun {
            session_id: s.id.clone(),
            note_id: run.note_id.clone(),
            list_title: run.list_title().to_owned(),
            ended_at: now,
            cancelled,
        });
    }

    fn cancel(&mut self, now: i64, out: &mut Vec<Effect>) {
        if self.status().is_some_and(|status| status != Status::Completed) {
            self.record_speedrun_end(now, true);
        }
        self.db.session = None;
        self.hide_blocked(out);
        out.push(Effect::Changed);
    }

    /// focus.cjs:325-354
    fn start(&mut self, setup: &FocusSetup, speedrun: Option<Speedrun>, now: i64, out: &mut Vec<Effect>) -> Result<(), FocusError> {
        if self.session().is_some_and(|s| s.speedrun.is_some() && s.status != Status::Completed) {
            return err("Finish or cancel the current Todo List Speedrun first");
        }
        let is_speedrun = speedrun.is_some();
        let clean = if is_speedrun { setup.clone() } else { clean_setup(setup)? };
        if !is_speedrun && clean.items.is_empty() && clean.mode == Mode::Block {
            return err("Add at least one app, website or category to block");
        }
        let goal = if clean.goal.is_empty() { "Focus Session".to_owned() } else { clean.goal.clone() };
        self.db.session = Some(FocusSession {
            id: self.uuid(),
            goal,
            mode: clean.mode,
            items: clean.items.clone(),
            duration_ms: clean.duration_ms,
            link: clean.link.clone(),
            speedrun,
            started_at: now,
            accumulated_ms: 0,
            running_since: Some(now),
            status: Status::Running,
            paused_until: None,
            break_notified: false,
            snoozed: Default::default(),
            in_taskbar: false,
            completed_at: None,
            auto_completed: None,
        });
        // Toggle reuses the setup, not the task.
        if is_speedrun {
            self.hide_blocked(out);
        } else {
            self.db.last_setup = Some(FocusSetup { link: None, ..clean });
        }
        self.close_blocked_running(out);
        out.push(Effect::Changed);
        Ok(())
    }

    /// focus.cjs:356-364
    fn edit(&mut self, setup: &FocusSetup, out: &mut Vec<Effect>) -> Result<(), FocusError> {
        if self.session().is_some_and(|s| s.speedrun.is_some()) {
            return err("Todo List Speedrun uses the Social Media block list");
        }
        if self.db.session.is_none() {
            return err("No focus session is running");
        }
        let clean = clean_setup(setup)?;
        let Some(s) = &mut self.db.session else { return err("No focus session is running") };
        if !clean.goal.is_empty() {
            s.goal = clean.goal.clone();
        }
        s.mode = clean.mode;
        s.items = clean.items.clone();
        s.duration_ms = clean.duration_ms;
        if clean.link.is_some() {
            s.link = clean.link.clone();
        }
        let running = s.status == Status::Running;
        self.db.last_setup = Some(FocusSetup { link: None, ..clean });
        if running {
            self.close_blocked_running(out);
        }
        out.push(Effect::Changed);
        Ok(())
    }

    /// focus.cjs:366-376
    fn pause(&mut self, break_ms: Option<i64>, now: i64, out: &mut Vec<Effect>) -> Result<(), FocusError> {
        let Some(s) = self.db.session.as_mut().filter(|s| s.status == Status::Running) else { return err("No running session to pause") };
        s.accumulated_ms = elapsed(s, now);
        s.running_since = None;
        s.status = Status::Paused;
        s.paused_until = break_ms.filter(|&ms| ms != 0).map(|ms| now + ms.min(MAX_SESSION_MS));
        s.break_notified = false;
        self.hide_blocked(out);
        out.push(Effect::Changed);
        Ok(())
    }

    /// focus.cjs:378-386
    fn resume(&mut self, now: i64, out: &mut Vec<Effect>) -> Result<(), FocusError> {
        let Some(s) = self.db.session.as_mut().filter(|s| s.status == Status::Paused) else { return err("The session isn\u{2019}t paused") };
        s.status = Status::Running;
        s.running_since = Some(now);
        s.paused_until = None;
        self.close_blocked_running(out);
        out.push(Effect::Changed);
        Ok(())
    }

    // focus.cjs:364-375: a duplicated click on an old bar must never tick the next task.
    fn mark_speedrun_task(&mut self, session_id: &str, index: usize, expected_task: &str, now: i64, out: &mut Vec<Effect>) -> Result<(), FocusError> {
        let Some(s) = self.db.session.as_mut().filter(|s| s.id == session_id && s.status != Status::Completed) else { return Ok(()) };
        let active_elapsed = task_elapsed(s, now);
        let session_elapsed = elapsed(s, now);
        let Some(run) = s.speedrun.as_mut().filter(|run| run.index == index) else { return Ok(()) };
        let Some(task) = run.tasks.get(index).filter(|task| task.as_str() == expected_task) else { return Ok(()) };
        // The previous completion starts this task, even if the run is still paused.
        let task_started_at = if index == 0 {
            Some(s.started_at)
        } else {
            self.db.speedrun_task_history.last()
                .filter(|entry| entry.session_id == session_id && entry.task_index.checked_add(1) == Some(index))
                .map(|entry| entry.completed_at)
        };
        self.db.speedrun_task_history.push(SpeedrunTaskCompletion {
            session_id: session_id.to_owned(),
            note_id: run.note_id.clone(),
            task_index: index,
            task: task.clone(),
            elapsed_ms: active_elapsed,
            paused_ms: task_started_at.map(|start| now.saturating_sub(start).saturating_sub(active_elapsed).max(0)),
            completed_at: now,
        });
        out.push(Effect::LinkCompleted(FocusLink { note_id: run.note_id.clone(), task: Some(task.clone()) }));
        run.task_started_at_elapsed_ms = Some(session_elapsed);
        if let Some(next) = run.tasks.get(index + 1) {
            run.index += 1;
            s.goal = next.clone();
            out.push(Effect::Changed);
            Ok(())
        } else {
            self.complete(false, now, out)
        }
    }

    /// focus.cjs:388-418. The 9 s clear-out timer is handled by [`Event::Tick`].
    fn complete(&mut self, auto: bool, now: i64, out: &mut Vec<Effect>) -> Result<(), FocusError> {
        let Some(s) = self.db.session.as_mut() else { return err("No focus session is running") };
        s.accumulated_ms = elapsed(s, now);
        s.running_since = None;
        s.status = Status::Completed;
        s.completed_at = Some(now);
        s.auto_completed = Some(auto);
        let entry = HistoryEntry { goal: s.goal.clone(), focused_ms: s.accumulated_ms, started_at: s.started_at, completed_at: now };
        let title = if auto { "Focus session complete" } else { "Focus session completed" };
        let body = format!("{} \u{b7} {} focused", s.goal, fmt(s.accumulated_ms));
        let link = s.link.clone();
        self.record_speedrun_end(now, false);
        self.db.history.insert(0, entry);
        self.db.history.truncate(200);
        self.hide_blocked(out);
        out.push(Effect::Glow(GlowColor::Green));
        out.push(Effect::Notify { title: title.into(), body, action: None });
        if let Some(link) = link {
            out.push(Effect::LinkCompleted(link));
        }
        out.push(Effect::Changed);
        Ok(())
    }

    /// focus.cjs:420-430
    fn extend(&mut self, ms: i64, now: i64, out: &mut Vec<Effect>) -> Result<(), FocusError> {
        let Some(s) = self.db.session.as_mut() else { return err("No focus session") };
        if s.speedrun.is_some() {
            return err("Todo List Speedrun has no timer to extend");
        }
        let asked = if ms == 0 { 300_000 } else { ms };
        let add = asked.min(MAX_SESSION_MS).max(60_000);
        if s.status == Status::Completed {
            s.duration_ms = Some(s.accumulated_ms + add);
            s.status = Status::Running;
            s.running_since = Some(now);
        } else if let Some(d) = s.duration_ms.filter(|&d| d != 0) {
            s.duration_ms = Some(MAX_SESSION_MS.min(d + add));
        }
        out.push(Effect::Changed);
        Ok(())
    }

    /// focus.cjs:477-483
    fn snooze(&mut self, key: &str, now: i64, out: &mut Vec<Effect>) -> Result<(), FocusError> {
        if self.db.session.is_none() {
            return Ok(());
        }
        let key = check_len(key, 400)?.to_owned();
        if let Some(s) = &mut self.db.session {
            s.snoozed.insert(key, now + SNOOZE_MS);
        }
        self.hide_blocked(out);
        out.push(Effect::Changed);
        Ok(())
    }

    /// focus.cjs:552-561
    fn blocked_action(&mut self, action: BlockedAction, now: i64, out: &mut Vec<Effect>) -> Result<(), FocusError> {
        let Some(info) = self.blocked_info.clone() else { return Ok(()) };
        match action {
            BlockedAction::Snooze => self.snooze(&info.key, now, out)?,
            BlockedAction::Pause => self.pause(None, now, out)?,
            BlockedAction::Close => {
                self.hide_blocked(out);
                if info.kind == VerdictKind::Website {
                    out.push(Effect::CloseTab { hwnd: info.hwnd });
                } else if let Some(exe) = info.exe {
                    out.push(Effect::CloseApp(exe));
                }
            }
            BlockedAction::Dismiss => self.hide_blocked(out),
        }
        Ok(())
    }

    /// The 1 s interval (focus.cjs:500-514) plus the completed-session clear-out (focus.cjs:412-418).
    fn tick(&mut self, now: i64, out: &mut Vec<Effect>) -> Result<(), FocusError> {
        let Some(s) = self.db.session.as_mut() else { return Ok(()) };
        match s.status {
            Status::Completed => {
                if now >= s.completed_at.unwrap_or(0) + COMPLETED_LINGER_MS {
                    self.db.session = None;
                    out.push(Effect::Changed);
                }
            }
            Status::Running if remaining(s, now).is_some_and(|r| r <= 0) => self.complete(true, now, out)?,
            Status::Paused => {
                if s.paused_until.is_some_and(|p| p != 0 && now >= p) && !s.break_notified {
                    s.break_notified = true;
                    out.push(Effect::Notify {
                        title: "Break\u{2019}s over".into(),
                        body: format!("Time to get back to \u{201c}{}\u{201d}.", s.goal),
                        action: Some(NotifyAction::ResumeFromBreak),
                    });
                    out.push(Effect::Changed);
                }
            }
            Status::Running => {
                out.push(Effect::CheckForeground);
                self.sweep_tick += 1;
                if self.sweep_tick % 3 == 0 {
                    out.push(Effect::CheckRunning);
                }
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ ids

    fn next_u64(&mut self) -> u64 {
        // splitmix64
        self.id_state = self.id_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.id_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn uuid(&mut self) -> String {
        let a = (self.next_u64() & !0xF000) | 0x4000;
        let b = (self.next_u64() & 0x3FFF_FFFF_FFFF_FFFF) | 0x8000_0000_0000_0000;
        format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", a >> 32, (a >> 16) & 0xFFFF, a & 0xFFFF, b >> 48, b & 0xFFFF_FFFF_FFFF)
    }
}
