//! State-machine and JSON tests. Rule tests live in rules.rs, validation tests in validate.rs.

use crate::*;

const T0: i64 = 1_795_699_866_347;
const MIN: i64 = 60_000;

fn setup(items: Vec<FocusItem>, duration_ms: Option<i64>) -> FocusSetup {
    FocusSetup { goal: "Write".into(), mode: Mode::Block, items, duration_ms, link: None }
}

fn social() -> FocusSetup {
    setup(vec![FocusItem::category("social")], Some(25 * MIN))
}

fn started(s: FocusSetup) -> Engine {
    let mut e = Engine::new(FocusDb::default(), 7);
    e.step(Event::Start(s), T0).unwrap();
    e
}

fn sess(e: &Engine) -> &FocusSession {
    e.session().unwrap()
}

fn chrome(hwnd: u64, title: &str) -> Foreground {
    Foreground { hwnd, exe: "chrome".into(), app: "Google Chrome".into(), title: title.into() }
}

fn has_notify(fx: &[Effect], title: &str) -> bool {
    fx.iter().any(|f| matches!(f, Effect::Notify { title: t, .. } if t == title))
}

#[test]
fn speedrun_advances_and_ticks_only_the_task_shown_by_the_control() {
    let mut e = started(social());
    let start = Event::StartSpeedrun { note_id: "note".into(), list_title: "Checklist".into(), tasks: vec!["First".into(), "Second".into()] };
    assert!(e.step(start.clone(), T0).is_err());
    e.step(Event::Cancel, T0).unwrap();
    e.step(start, T0).unwrap();
    assert_eq!(e.db().last_setup, Some(social()));
    assert_eq!(sess(&e).goal, "First");
    assert_eq!(sess(&e).speedrun.as_ref().unwrap().counter(), "[0/2]");
    assert_eq!(e.step(Event::Tick, T0 + 1_000).unwrap(), vec![Effect::CheckForeground]);
    assert!(e.step(Event::Complete, T0 + 1_000).is_err());
    assert_eq!(e.verdict(&chrome(3, "Facebook")).unwrap().label, "facebook.com");
    let id = sess(&e).id.clone();
    let mark = |index, task: &str| Event::MarkSpeedrunTask { session_id: id.clone(), index, task: task.into() };
    assert_eq!(task_elapsed(sess(&e), T0 + 1_000), 1_000);
    let effects = e.step(mark(0, "First"), T0 + 1_000).unwrap();
    assert!(effects.contains(&Effect::LinkCompleted(FocusLink { note_id: "note".into(), task: Some("First".into()) })));
    assert_eq!(sess(&e).goal, "Second");
    assert_eq!(sess(&e).speedrun.as_ref().unwrap().list_title(), "Checklist");
    assert_eq!(sess(&e).speedrun.as_ref().unwrap().counter(), "[1/2]");
    assert_eq!(task_elapsed(sess(&e), T0 + 1_000), 0);
    assert!(e.step(mark(0, "First"), T0 + 1_000).unwrap().is_empty());
    let mut e = Engine::new(FocusDb::from_json(&e.db().to_json()), 7);
    assert_eq!(task_elapsed(sess(&e), T0 + 2_000), 1_000);
    e.step(Event::Pause(None), T0 + 2_000).unwrap();
    e.step(Event::Resume, T0 + 3_000).unwrap();
    let effects = e.step(mark(1, "Second"), T0 + 4_000).unwrap();
    assert_eq!(effects.iter().filter(|fx| matches!(fx, Effect::LinkCompleted(_))).count(), 1);
    assert!(effects.contains(&Effect::LinkCompleted(FocusLink { note_id: "note".into(), task: Some("Second".into()) })));
    assert_eq!(sess(&e).status, Status::Completed);
    assert_eq!(e.db().history[0].focused_ms, 3_000);
    let saved = FocusDb::from_json(&e.db().to_json());
    assert!(saved.session.is_none());
    assert_eq!(saved.speedrun_runs, [SpeedrunRun {
        session_id: id.clone(), note_id: "note".into(), list_title: "Checklist".into(),
        ended_at: T0 + 4_000, cancelled: false,
    }]);
    assert_eq!(saved.speedrun_task_history, [
        SpeedrunTaskCompletion {
            session_id: id.clone(), note_id: "note".into(), task_index: 0,
            task: "First".into(), elapsed_ms: 1_000, paused_ms: Some(0), completed_at: T0 + 1_000,
        },
        SpeedrunTaskCompletion {
            session_id: id.clone(), note_id: "note".into(), task_index: 1,
            task: "Second".into(), elapsed_ms: 2_000, paused_ms: Some(1_000), completed_at: T0 + 4_000,
        },
    ]);
}

#[test]
fn speedrun_enforces_social_rules_and_suspends_them_during_a_pause() {
    let mut engine = Engine::new(FocusDb::default(), 1);
    engine.step(Event::StartSpeedrun {
        note_id: "note".into(), list_title: "Checklist".into(), tasks: vec!["First".into()],
    }, T0).unwrap();
    let social = chrome(42, "Home / X - Google Chrome");
    let docs = chrome(43, "Rust documentation - Google Chrome");
    assert!(engine.enforce(&docs, false, T0).is_empty());
    assert!(matches!(engine.enforce(&social, false, T0).last(), Some(Effect::ShowBlocked(info)) if info.label == "x.com"));
    assert!(engine.step(Event::Pause(None), T0 + 1_000).unwrap().contains(&Effect::HideBlocked));
    assert!(engine.enforce(&social, false, T0 + MIN).is_empty());
    engine.step(Event::Resume, T0 + MIN).unwrap();
    assert!(matches!(engine.enforce(&social, false, T0 + MIN).last(), Some(Effect::ShowBlocked(_))));
    assert!(engine.step(Event::Toggle, T0 + MIN).unwrap().contains(&Effect::HideBlocked));
    assert!(engine.enforce(&social, false, T0 + MIN).is_empty());
    assert!(engine.db().speedrun_runs[0].cancelled);
}

#[test]
fn speedrun_counts_multiple_pauses_and_splits_a_pause_at_task_completion() {
    let mut engine = Engine::new(FocusDb::default(), 1);
    engine.step(Event::StartSpeedrun {
        note_id: "note".into(), list_title: "Checklist".into(),
        tasks: vec!["First".into(), "Second".into()],
    }, T0).unwrap();
    let session_id = sess(&engine).id.clone();
    let mark = |index, task: &str| Event::MarkSpeedrunTask { session_id: session_id.clone(), index, task: task.into() };
    engine.step(Event::Pause(None), T0 + 1_000).unwrap();
    engine.step(Event::Resume, T0 + 3_000).unwrap();
    engine.step(Event::Pause(None), T0 + 4_000).unwrap();
    let mut engine = Engine::new(FocusDb::from_json(&engine.db().to_json()), 1);
    engine.step(mark(0, "First"), T0 + 7_000).unwrap();
    engine.step(Event::Resume, T0 + 8_000).unwrap();
    engine.step(mark(1, "Second"), T0 + 9_000).unwrap();
    let times: Vec<_> = engine.db().speedrun_task_history.iter()
        .map(|task| (task.elapsed_ms, task.paused_ms))
        .collect();
    assert_eq!(times, [(2_000, Some(5_000)), (1_000, Some(1_000))]);
}

#[test]
fn speedrun_history_loads_records_from_before_paused_time_was_saved() {
    let saved = r#"{"speedrunTaskHistory":[{"sessionId":"run","noteId":"note","taskIndex":0,"task":"First","elapsedMs":3000,"completedAt":4000}]}"#;
    let db = FocusDb::from_json(saved);
    assert_eq!(db.speedrun_task_history[0].elapsed_ms, 3_000);
    assert_eq!(db.speedrun_task_history[0].paused_ms, None);
}

#[test]
fn reordering_linked_tasks_updates_the_active_task_and_rejects_stale_clicks() {
    let mut engine = Engine::new(FocusDb::default(), 1);
    engine.step(Event::StartSpeedrun {
        note_id: "note".into(), list_title: "Checklist".into(),
        tasks: ["First", "Second", "Third", "Third"].map(String::from).to_vec(),
    }, T0).unwrap();
    let id = sess(&engine).id.clone();
    let mark = |index, task: &str| Event::MarkSpeedrunTask { session_id: id.clone(), index, task: task.into() };
    engine.step(mark(0, "First"), T0 + 100).unwrap();
    let order = || vec!["Third".into(), "Second".into(), "Third".into()];
    assert!(engine.sync_speedrun_tasks("other-note", order(), T0).unwrap().is_empty());
    assert_eq!(engine.sync_speedrun_tasks("note", order(), T0).unwrap(), vec![Effect::Changed]);
    assert_eq!(sess(&engine).goal, "Third");
    assert_eq!(sess(&engine).running_since, Some(T0));
    assert_eq!(sess(&engine).speedrun.as_ref().unwrap().counter(), "[1/4]");
    assert!(engine.step(mark(1, "Second"), T0 + 200).unwrap().is_empty());
    engine.step(mark(1, "Third"), T0 + 300).unwrap();
    assert_eq!(sess(&engine).goal, "Second");
    assert_eq!(engine.sync_speedrun_tasks("note", vec!["Renamed".into(), "Added".into(), "Another".into()], T0 + 400).unwrap(), vec![Effect::Changed]);
    assert_eq!(sess(&engine).goal, "Renamed");
    assert_eq!(sess(&engine).speedrun.as_ref().unwrap().counter(), "[2/5]");
    assert!(engine.step(mark(2, "Second"), T0 + 500).unwrap().is_empty());
    assert!(!engine.sync_speedrun_tasks("note", vec![], T0 + 600).unwrap().is_empty());
    assert_eq!(sess(&engine).status, Status::Completed);
    assert_eq!(engine.db().speedrun_task_history.len(), 2);
}

// ---------------------------------------------------------------- JSON

/// focus.json as Electron wrote it on this machine (%APPDATA%\raycast-clone\focus.json).
const ELECTRON_DB: &str = r#"{"session":null,"lastSetup":{"goal":"thinkinfast","mode":"block","items":[{"type":"category","id":"social"}],"durationMs":1500000,"link":null},"categories":[],"history":[{"goal":"thinkinfast","focusedMs":311407,"startedAt":1795699866347,"completedAt":1795740758281},{"goal":"do things","focusedMs":10480,"startedAt":1795693217814,"completedAt":1795693231260}]}"#;

#[test]
fn electron_file_round_trips_unchanged() {
    let db = FocusDb::from_json(ELECTRON_DB);
    assert_eq!(db.last_setup.as_ref().unwrap().duration_ms, Some(1_500_000));
    assert_eq!(db.history[0].focused_ms, 311_407);
    assert_eq!(db.to_json(), ELECTRON_DB);
}

#[test]
fn running_session_json_matches_electron_shape() {
    let text = r#"{"session":{"id":"a","goal":"g","mode":"allow","items":[{"type":"website","domain":"docs.rs","titles":[]},{"type":"app","name":"Code","exe":"code"}],"durationMs":null,"link":{"noteId":"n1"},"startedAt":1,"accumulatedMs":2.0,"runningSince":3,"status":"running","pausedUntil":null,"breakNotified":false,"snoozed":{"site:x.com":4},"inTaskbar":true},"lastSetup":null,"categories":[{"id":"c-1","name":"Mine","icon":"star","builtin":false,"items":[{"type":"app","name":"A","exe":"a"}]}],"history":[],"futureKey":[1]}"#;
    let db = FocusDb::from_json(text);
    let s = db.session.as_ref().unwrap();
    assert_eq!((s.mode, s.accumulated_ms, s.in_taskbar), (Mode::Allow, 2, true));
    assert_eq!(s.snoozed.get("site:x.com"), Some(&4));
    assert_eq!(db.categories[0].id, "c-1");
    let back: serde_json::Value = serde_json::from_str(&db.to_json()).unwrap();
    let orig: serde_json::Value = serde_json::from_str(&text.replace("2.0", "2")).unwrap();
    assert_eq!(back, orig);
}

#[test]
fn completed_session_and_bad_json_are_dropped_on_load() {
    let text = r#"{"session":{"id":"a","goal":"g","mode":"block","items":[],"durationMs":60000,"link":null,"startedAt":1,"accumulatedMs":60000,"runningSince":null,"status":"completed","pausedUntil":null,"breakNotified":false,"snoozed":{},"inTaskbar":false,"completedAt":5,"autoCompleted":true},"history":[]}"#;
    assert!(FocusDb::from_json(text).session.is_none());
    assert_eq!(FocusDb::from_json("not json"), FocusDb::default());
    // A broken field doesn't lose the rest.
    let db = FocusDb::from_json(r#"{"categories":7,"lastSetup":{"goal":"x","mode":"weird","items":[]}}"#);
    assert_eq!(db.last_setup.unwrap().mode, Mode::Block);
}

#[test]
fn state_lists_builtins_first() {
    let e = Engine::new(FocusDb::from_json(ELECTRON_DB), 1);
    let st = e.state(T0);
    let ids: Vec<_> = st.categories.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["social", "streaming", "messaging", "news", "shopping", "gaming"]);
    let json = serde_json::to_value(&st).unwrap();
    assert_eq!(json["categories"][0]["items"][0], serde_json::json!({"type":"website","domain":"x.com","titles":["/ X"," on X","X. It\u{2019}s what"]}));
    assert_eq!(json["now"], T0);
}

// ---------------------------------------------------------------- start / edit / toggle

#[test]
fn start_builds_the_session_and_closes_blocked_apps() {
    let mut e = Engine::new(FocusDb::default(), 1);
    let s = setup(vec![FocusItem::category("messaging"), FocusItem::website("https://www.YouTube.com/watch", &[])], Some(25 * MIN));
    let fx = e.step(Event::Start(FocusSetup { goal: "  ".into(), link: Some(FocusLink { note_id: "n".into(), task: None }), ..s }), T0).unwrap();
    let close: Vec<_> = fx.iter().filter_map(|f| if let Effect::CloseApp(x) = f { Some(x.as_str()) } else { None }).collect();
    assert_eq!(close, ["whatsapp", "telegram", "discord", "slack", "ms-teams"]);
    assert_eq!(fx.last(), Some(&Effect::Changed));
    let s = sess(&e);
    assert_eq!(s.goal, "Focus Session");
    assert_eq!(s.items[1], FocusItem::website("youtube.com", &[]));
    assert_eq!((s.status, s.running_since, s.started_at), (Status::Running, Some(T0), T0));
    assert_eq!(s.id.len(), 36);
    assert_eq!(&s.id[14..15], "4");
    assert!(s.link.is_some());
    let last = e.db().last_setup.as_ref().unwrap();
    assert_eq!((last.goal.as_str(), last.link.as_ref()), ("", None));
}

#[test]
fn start_needs_items_in_block_mode_but_not_allow() {
    let mut e = Engine::new(FocusDb::default(), 1);
    let err = e.step(Event::Start(setup(vec![], None)), T0).unwrap_err();
    assert_eq!(err.0, "Add at least one app, website or category to block");
    assert!(e.session().is_none());
    let allow = FocusSetup { mode: Mode::Allow, ..setup(vec![], None) };
    let fx = e.step(Event::Start(allow), T0).unwrap();
    assert_eq!(fx, vec![Effect::Changed]);
}

#[test]
fn edit_keeps_goal_and_link_when_blank() {
    let mut e = started(FocusSetup { link: Some(FocusLink { note_id: "n".into(), task: Some("t".into()) }), ..social() });
    e.step(Event::Edit(FocusSetup { goal: " ".into(), ..setup(vec![FocusItem::app("Steam", "steam")], None) }), T0 + 1).unwrap();
    let s = sess(&e);
    assert_eq!(s.goal, "Write");
    assert_eq!(s.link.as_ref().unwrap().note_id, "n");
    assert_eq!(s.duration_ms, None);
    assert!(Engine::new(FocusDb::default(), 1).step(Event::Edit(social()), T0).is_err());
}

#[test]
fn toggle_cycles_needs_setup_started_stopped() {
    let mut e = Engine::new(FocusDb::default(), 1);
    assert_eq!(e.step(Event::Toggle, T0).unwrap(), vec![Effect::Toggled(ToggleOutcome::NeedsSetup)]);
    let mut e = Engine::new(FocusDb::from_json(ELECTRON_DB), 1);
    let fx = e.step(Event::Toggle, T0).unwrap();
    assert_eq!(fx.last(), Some(&Effect::Toggled(ToggleOutcome::Started)));
    assert_eq!(sess(&e).goal, "thinkinfast");
    let fx = e.step(Event::Toggle, T0 + MIN).unwrap();
    assert!(has_notify(&fx, "Focus session completed"));
    assert!(!e.bar_visible());
    assert_eq!(fx.last(), Some(&Effect::Toggled(ToggleOutcome::Stopped)));
    // Completed: toggling starts a fresh session.
    let fx = e.step(Event::Toggle, T0 + 2 * MIN).unwrap();
    assert_eq!(fx.last(), Some(&Effect::Toggled(ToggleOutcome::Started)));
    assert_eq!(sess(&e).status, Status::Running);
}

// ---------------------------------------------------------------- time

#[test]
fn auto_complete_at_duration() {
    let mut e = started(social());
    assert_eq!(remaining(sess(&e), T0 + MIN), Some(24 * MIN));
    let fx = e.step(Event::Tick, T0 + 25 * MIN - 1).unwrap();
    assert_eq!(fx, vec![Effect::CheckForeground]);
    let fx = e.step(Event::Tick, T0 + 25 * MIN).unwrap();
    assert_eq!(
        fx,
        vec![
            Effect::Glow(GlowColor::Green),
            Effect::Notify { title: "Focus session complete".into(), body: "Write \u{b7} 25:00 focused".into(), action: None },
            Effect::Changed
        ]
    );
    let s = sess(&e);
    assert_eq!((s.status, s.accumulated_ms, s.auto_completed, s.completed_at), (Status::Completed, 25 * MIN, Some(true), Some(T0 + 25 * MIN)));
    assert_eq!(e.db().history[0].focused_ms, 25 * MIN);
    assert!(!e.bar_visible());
    // The completed session is retained for 9 s before cleanup.
    assert!(e.step(Event::Tick, T0 + 25 * MIN + 8_999).unwrap().is_empty());
    assert_eq!(e.step(Event::Tick, T0 + 25 * MIN + 9_000).unwrap(), vec![Effect::Changed]);
    assert!(e.session().is_none());
}

#[test]
fn no_limit_never_auto_completes() {
    let mut e = started(setup(vec![FocusItem::app("Steam", "steam")], None));
    assert_eq!(remaining(sess(&e), T0 + MAX_SESSION_MS), None);
    assert_eq!(e.step(Event::Tick, T0 + 2 * MAX_SESSION_MS).unwrap(), vec![Effect::CheckForeground]);
    assert_eq!(elapsed(sess(&e), T0 + 90_000), 90_000);
}

#[test]
fn sweep_runs_every_third_tick() {
    let mut e = started(social());
    let mut n = 0;
    for i in 1..=6 {
        if e.step(Event::Tick, T0 + i * 1000).unwrap().contains(&Effect::CheckRunning) {
            n += 1;
        }
    }
    assert_eq!(n, 2);
}

#[test]
fn completion_links_back_to_the_note() {
    let link = FocusLink { note_id: "n1".into(), task: Some("Ship it".into()) };
    let mut e = started(FocusSetup { link: Some(link.clone()), ..social() });
    let fx = e.step(Event::Complete, T0 + 61_500).unwrap();
    assert!(fx.contains(&Effect::LinkCompleted(link)));
    assert!(fx.iter().any(|f| matches!(f, Effect::Notify { body, .. } if body == "Write \u{b7} 01:02 focused")));
}

#[test]
fn pause_until_and_break_over_once() {
    let mut e = started(social());
    let fx = e.step(Event::Pause(Some(5 * MIN)), T0 + MIN).unwrap();
    assert_eq!(fx, vec![Effect::Changed]);
    let s = sess(&e);
    assert_eq!((s.status, s.accumulated_ms, s.running_since, s.paused_until), (Status::Paused, MIN, None, Some(T0 + 6 * MIN)));
    // Paused time doesn't count.
    assert_eq!(remaining(sess(&e), T0 + 10 * MIN), Some(24 * MIN));
    assert!(e.step(Event::Tick, T0 + 6 * MIN - 1).unwrap().is_empty());
    let fx = e.step(Event::Tick, T0 + 6 * MIN).unwrap();
    assert_eq!(
        fx,
        vec![
            Effect::Notify { title: "Break\u{2019}s over".into(), body: "Time to get back to \u{201c}Write\u{201d}.".into(), action: Some(NotifyAction::ResumeFromBreak) },
            Effect::Changed
        ]
    );
    assert!(e.step(Event::Tick, T0 + 7 * MIN).unwrap().is_empty(), "notified once");
    e.step(Event::BreakNotificationClicked, T0 + 8 * MIN).unwrap();
    let s = sess(&e);
    assert_eq!((s.status, s.running_since, s.paused_until), (Status::Running, Some(T0 + 8 * MIN), None));
    assert_eq!(elapsed(s, T0 + 9 * MIN), 2 * MIN);
    // Clicking again once running does nothing.
    assert!(e.step(Event::BreakNotificationClicked, T0 + 9 * MIN).unwrap().is_empty());
}

#[test]
fn pause_variants_and_errors() {
    let mut e = started(social());
    e.step(Event::Pause(None), T0).unwrap();
    assert_eq!(sess(&e).paused_until, None);
    assert_eq!(e.step(Event::Pause(None), T0).unwrap_err().0, "No running session to pause");
    e.step(Event::Resume, T0).unwrap();
    assert_eq!(e.step(Event::Resume, T0).unwrap_err().0, "The session isn\u{2019}t paused");
    e.step(Event::Pause(Some(0)), T0).unwrap();
    assert_eq!(sess(&e).paused_until, None, "a 0 ms break is Until I Resume");
    e.step(Event::Resume, T0).unwrap();
    e.step(Event::Pause(Some(10 * MAX_SESSION_MS)), T0).unwrap();
    assert_eq!(sess(&e).paused_until, Some(T0 + MAX_SESSION_MS));
}

#[test]
fn extend_running_and_completed() {
    let mut e = started(social());
    e.step(Event::Extend(5 * MIN), T0).unwrap();
    assert_eq!(sess(&e).duration_ms, Some(30 * MIN));
    e.step(Event::Extend(0), T0).unwrap();
    assert_eq!(sess(&e).duration_ms, Some(35 * MIN), "0 means the 5 minute default");
    e.step(Event::Extend(1), T0).unwrap();
    assert_eq!(sess(&e).duration_ms, Some(36 * MIN), "at least 1 minute");
    e.step(Event::Extend(MAX_SESSION_MS), T0).unwrap();
    assert_eq!(sess(&e).duration_ms, Some(MAX_SESSION_MS), "capped at 24 h");

    let mut e = started(social());
    e.step(Event::Tick, T0 + 25 * MIN).unwrap();
    assert_eq!(sess(&e).status, Status::Completed);
    e.step(Event::Extend(10 * MIN), T0 + 25 * MIN + 2_000).unwrap();
    let s = sess(&e);
    assert_eq!((s.status, s.duration_ms, s.running_since), (Status::Running, Some(35 * MIN), Some(T0 + 25 * MIN + 2_000)));
    assert_eq!(remaining(s, T0 + 25 * MIN + 2_000), Some(10 * MIN));
    // No longer cleared by the 9 s linger.
    e.step(Event::Tick, T0 + 25 * MIN + 12_000).unwrap();
    assert!(e.session().is_some());

    let mut e = started(setup(vec![FocusItem::app("Steam", "steam")], None));
    e.step(Event::Extend(5 * MIN), T0).unwrap();
    assert_eq!(sess(&e).duration_ms, None, "No Limit stays unlimited");
    assert_eq!(Engine::new(FocusDb::default(), 1).step(Event::Extend(MIN), T0).unwrap_err().0, "No focus session");
}

#[test]
fn restart_and_cancel() {
    let mut e = started(FocusSetup { link: Some(FocusLink { note_id: "n".into(), task: None }), ..social() });
    let first = sess(&e).id.clone();
    e.step(Event::Pause(None), T0 + MIN).unwrap();
    e.step(Event::Restart, T0 + 2 * MIN).unwrap();
    let s = sess(&e);
    assert_ne!(s.id, first);
    assert_eq!((s.status, s.accumulated_ms, s.started_at, s.link.as_ref()), (Status::Running, 0, T0 + 2 * MIN, None));
    assert_eq!(e.step(Event::Cancel, T0).unwrap(), vec![Effect::Changed]);
    assert!(e.session().is_none());
    assert!(e.db().history.is_empty());
    assert_eq!(e.step(Event::Restart, T0).unwrap_err().0, "No focus session");
}

#[test]
fn taskbar_toggles_the_bar() {
    let mut e = started(social());
    assert!(e.bar_visible());
    e.step(Event::SetTaskbar(true), T0).unwrap();
    assert!(!e.bar_visible());
    assert!(sess(&e).in_taskbar);
    assert!(Engine::new(FocusDb::default(), 1).step(Event::SetTaskbar(true), T0).unwrap().is_empty());
}

#[test]
fn sleep_pauses_and_wake_resumes() {
    let mut e = started(social());
    e.step(Event::Suspend, T0 + MIN).unwrap();
    assert_eq!(sess(&e).status, Status::Paused);
    // Asleep for an hour; that time doesn't count.
    e.step(Event::Wake, T0 + 61 * MIN).unwrap();
    let s = sess(&e);
    assert_eq!(s.status, Status::Running);
    assert_eq!(remaining(s, T0 + 61 * MIN), Some(24 * MIN));

    // A session the user paused stays paused across sleep.
    let mut e = started(social());
    e.step(Event::Pause(None), T0).unwrap();
    e.step(Event::Suspend, T0 + MIN).unwrap();
    e.step(Event::Wake, T0 + 2 * MIN).unwrap();
    assert_eq!(sess(&e).status, Status::Paused);

    // Electron quirk kept: the sleep flag survives a manual resume + pause, so the wake resumes.
    let mut e = started(social());
    e.step(Event::Suspend, T0).unwrap();
    e.step(Event::Resume, T0 + MIN).unwrap();
    e.step(Event::Pause(None), T0 + 2 * MIN).unwrap();
    e.step(Event::Wake, T0 + 3 * MIN).unwrap();
    assert_eq!(sess(&e).status, Status::Running);
}

// ---------------------------------------------------------------- enforcement

#[test]
fn enforce_shows_blocked_for_reddit_once() {
    let mut e = started(social());
    let reddit = chrome(42, "r/rust - Reddit - Google Chrome");
    let fx = e.enforce(&reddit, false, T0 + 1_000);
    let info = BlockedInfo {
        kind: VerdictKind::Website,
        label: "reddit.com".into(),
        key: "site:reddit.com".into(),
        exe: None,
        hwnd: 42,
        goal: "Write".into(),
        snooze_minutes: 3,
    };
    assert_eq!(fx, vec![Effect::Glow(GlowColor::Orange), Effect::ShowBlocked(info.clone())]);
    assert_eq!(e.blocked_info(), Some(&info));
    // Same window, same rule while the overlay is up: nothing.
    assert!(e.enforce(&reddit, false, T0 + 10_000).is_empty());
    // Our own overlay in front: nothing.
    assert!(e.enforce(&chrome(99, "Blocked"), true, T0 + 11_000).is_empty());
    // Switching to an allowed window elsewhere hides it.
    let fx = e.enforce(&Foreground { hwnd: 7, exe: "code".into(), app: "Code".into(), title: "main.rs".into() }, false, T0 + 12_000);
    assert_eq!(fx, vec![Effect::HideBlocked]);
    assert!(e.blocked_info().is_none());
    // A clean tab in the same window doesn't hide it either way (already hidden).
    assert!(e.enforce(&chrome(42, "New Tab - Google Chrome"), false, T0 + 13_000).is_empty());
}

#[test]
fn enforce_dedups_for_2_5_seconds() {
    let mut e = started(social());
    let reddit = chrome(42, "Reddit - Google Chrome");
    assert!(!e.enforce(&reddit, false, T0).is_empty());
    e.step(Event::BlockedAction(BlockedAction::Dismiss), T0 + 100).unwrap();
    assert!(e.enforce(&reddit, false, T0 + 2_499).is_empty());
    assert!(!e.enforce(&reddit, false, T0 + 2_500).is_empty());
}

#[test]
fn enforce_closes_blocked_apps_with_a_toast() {
    let mut e = started(setup(vec![FocusItem::category("messaging")], None));
    let slack = Foreground { hwnd: 5, exe: "Slack".into(), app: "Slack".into(), title: "general".into() };
    let fx = e.enforce(&slack, false, T0);
    assert_eq!(
        fx,
        vec![
            Effect::CloseApp("slack".into()),
            Effect::Glow(GlowColor::Orange),
            Effect::BarToast { text: "Slack is blocked".into(), key: "app:slack".into(), at: T0 }
        ]
    );
    assert!(e.blocked_info().is_none());
    assert!(e.enforce(&Foreground { hwnd: 0, ..slack }, false, T0 + 5_000).is_empty(), "no window");
}

#[test]
fn enforce_allow_mode_overlays_apps_instead_of_closing() {
    let mut e = started(FocusSetup { mode: Mode::Allow, ..setup(vec![FocusItem::app("Code", "code")], None) });
    let fx = e.enforce(&Foreground { hwnd: 3, exe: "slack".into(), app: "Slack".into(), title: "x".into() }, false, T0);
    assert!(matches!(&fx[1], Effect::ShowBlocked(b) if b.kind == VerdictKind::App && b.exe.as_deref() == Some("slack") && b.label == "Slack"));
    // Close from the overlay quits the app.
    let fx = e.step(Event::BlockedAction(BlockedAction::Close), T0 + 1).unwrap();
    assert_eq!(fx, vec![Effect::HideBlocked, Effect::CloseApp("slack".into())]);
}

#[test]
fn enforce_is_idle_unless_running() {
    let mut e = started(social());
    e.step(Event::Pause(None), T0).unwrap();
    assert!(e.enforce(&chrome(1, "Reddit"), false, T0).is_empty());
    assert!(e.sweep(&[RunningApp { exe: "x".into(), app: String::new() }], T0).is_empty());
}

#[test]
fn snooze_lets_a_site_through_until_it_expires() {
    let mut e = started(social());
    let reddit = chrome(42, "Reddit - Google Chrome");
    e.enforce(&reddit, false, T0);
    let fx = e.step(Event::BlockedAction(BlockedAction::Snooze), T0 + 1_000).unwrap();
    assert_eq!(fx, vec![Effect::HideBlocked, Effect::Changed]);
    assert_eq!(sess(&e).snoozed.get("site:reddit.com"), Some(&(T0 + 1_000 + SNOOZE_MS)));
    assert!(e.enforce(&reddit, false, T0 + 1_000 + SNOOZE_MS - 1).is_empty());
    let fx = e.enforce(&reddit, false, T0 + 1_000 + SNOOZE_MS);
    assert!(matches!(fx.last(), Some(Effect::ShowBlocked(_))), "snooze expired");
    // Snoozing a key by hand, with no session: ignored.
    assert!(Engine::new(FocusDb::default(), 1).step(Event::Snooze("site:x".into()), T0).unwrap().is_empty());
}

#[test]
fn blocked_actions() {
    let mut e = started(social());
    assert!(e.step(Event::BlockedAction(BlockedAction::Close), T0).unwrap().is_empty(), "no overlay");
    e.enforce(&chrome(42, "Reddit - Google Chrome"), false, T0);
    assert_eq!(e.step(Event::BlockedAction(BlockedAction::Close), T0).unwrap(), vec![Effect::HideBlocked, Effect::CloseTab { hwnd: 42 }]);
    e.enforce(&chrome(43, "Reddit - Google Chrome"), false, T0);
    assert_eq!(e.step(Event::BlockedAction(BlockedAction::Pause), T0).unwrap(), vec![Effect::HideBlocked, Effect::Changed]);
    assert_eq!(sess(&e).status, Status::Paused);
}

#[test]
fn resume_closes_blocked_apps_again() {
    let mut e = started(setup(vec![FocusItem::app("Steam", "steam")], None));
    e.step(Event::Pause(None), T0).unwrap();
    let fx = e.step(Event::Resume, T0 + MIN).unwrap();
    assert_eq!(fx, vec![Effect::CloseApp("steam".into()), Effect::Changed]);
}

#[test]
fn engine_sweep_effects() {
    let mut e = started(setup(vec![FocusItem::app("Battle.net", "battle.net")], None));
    let fx = e.sweep(&[RunningApp { exe: "Battle.net".into(), app: "Battle.net".into() }], T0);
    assert_eq!(
        fx,
        vec![
            Effect::CloseApp("battle.net".into()),
            Effect::Glow(GlowColor::Orange),
            Effect::BarToast { text: "Battle.net is blocked".into(), key: "app:battle.net".into(), at: T0 }
        ]
    );
}

#[test]
fn categories_save_and_delete() {
    let mut e = Engine::new(FocusDb::default(), 3);
    let input = CategoryInput { id: None, name: "Work chat".into(), icon: "briefcase".into(), items: vec![FocusItem::app("Slack", "slack")] };
    let fx = e.step(Event::SaveCategory(input.clone()), T0).unwrap();
    let Some(Effect::CategorySaved(c)) = fx.last() else { panic!("no CategorySaved") };
    assert!(c.id.starts_with("c-") && c.id.len() == 38);
    let id = c.id.clone();
    e.step(Event::SaveCategory(CategoryInput { id: Some(id.clone()), name: "Renamed".into(), ..input }), T0).unwrap();
    assert_eq!(e.db().categories.len(), 1);
    assert_eq!(e.db().categories[0].name, "Renamed");
    assert_eq!(e.categories().len(), 7);
    // A session can use it.
    e.step(Event::Start(setup(vec![FocusItem::category(&id)], None)), T0).unwrap();
    assert!(e.verdict(&Foreground { hwnd: 1, exe: "slack".into(), app: String::new(), title: String::new() }).is_some());
    e.step(Event::DeleteCategory(id), T0).unwrap();
    assert!(e.db().categories.is_empty());
}

#[test]
fn tray_text() {
    let mut e = started(social());
    assert_eq!(tray_tooltip(e.session(), T0 + MIN).as_deref(), Some("Write \u{b7} 24:00 left"));
    assert_eq!(tray_label(sess(&e), T0 + MIN), "Write \u{b7} 24:00 left");
    e.step(Event::Pause(None), T0).unwrap();
    assert_eq!(tray_tooltip(e.session(), T0).as_deref(), Some("Focus paused \u{b7} Write"));
    assert_eq!(tray_label(sess(&e), T0), "\u{23f8} Write \u{b7} Paused");
}
