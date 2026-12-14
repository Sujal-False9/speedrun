//! Compact Speedrun event feed, from Figma 188:2.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use app_core::tokens::{Rgba, Theme, font};
use focus_ui::paint::color;
use focus_engine::SpeedrunTaskCompletion;
use rune::{Align, Beat, Cx, DisplayTarget, Easing, El, Family, Icon, OverlayInput, OverlayLevel,
    OverlayOptions, OverlayPlacement, OverlaySpec, ScreenEdge, Sequence, TextStyle, col, el, icon, row, text};

pub(crate) const COMBO_TINT: Rgba = Rgba::hex(0xff6363);
pub(crate) const COMPLETE_TINT: Rgba = Rgba::hex(0x55c691);

const TOAST_DURATION: Duration = Duration::from_secs(3);
const TOAST_SCALE: f32 = 1.4;
const WIDTH: f32 = 228.0 * TOAST_SCALE;
const HEIGHT: f32 = 36.0 * TOAST_SCALE;
const CAPTION_HEIGHT: f32 = 16.0 * TOAST_SCALE;
const CAPTION_GAP: f32 = 4.0;
const TOAST_HEIGHT: f32 = HEIGHT + 2.0 * CAPTION_GAP + TOAST_SCALE + CAPTION_HEIGHT;
const GUTTER: f32 = 20.0;
const CENTER_RISE: f32 = 64.0;
const TYPE_SIZE: f32 = 12.5 * TOAST_SCALE;
const SIZE: (f32, f32) = (WIDTH + 2.0 * GUTTER, TOAST_HEIGHT + 2.0 * GUTTER);
const FINAL_PLACEMENT: OverlayPlacement =
    OverlayPlacement::Edge { edge: ScreenEdge::Top, margin: 128.0, align: Align::End, inset: 16.0 };
const COMBO_WINDOW_MS: i64 = 60_000;
const SHIELD_WINDOW_MS: i64 = 2 * COMBO_WINDOW_MS;
const SHIELD_UNLOCK_STREAK: usize = 3;
const ENTER: [Beat; 2] = [
    Beat::new(0.0).opacity(0.0).translate(8.0 * TOAST_SCALE, 0.0),
    Beat::new(0.16).opacity(1.0).easing(Easing::EASE_OUT),
];

static CHECK: Icon = Icon::svg("speedrun-check", include_str!("../assets/speedrun/circlecheck.svg"));
static FLAME: Icon = Icon::svg("speedrun-flame", include_str!("../assets/speedrun/flame.svg"));
static ZAP: Icon = Icon::svg("speedrun-zap", include_str!("../assets/speedrun/zap.svg"));
static TROPHY: Icon = Icon::svg("speedrun-trophy", include_str!("../assets/speedrun/trophy.svg"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind { Task, Combo, ShieldEarned, ShieldUsed, Halfway, Complete }

#[derive(Clone, Copy, Default)]
enum Shield {
    #[default]
    Locked,
    Ready,
    Spent,
}

impl Kind {
    fn toast_color(self) -> Rgba {
        Rgba::hex(match self {
            Self::Task => 0xb84c24,
            Self::Combo => 0xa43c4c,
            Self::ShieldEarned => 0x836016,
            Self::ShieldUsed => 0x744a9b,
            Self::Halfway => 0x315f9e,
            Self::Complete => 0x207252,
        })
    }

    fn tint(self, theme: &Theme) -> Rgba {
        match self {
            Self::Task => theme.text,
            Self::Combo => COMBO_TINT,
            Self::ShieldEarned | Self::ShieldUsed => Rgba::hex(0xeeb930),
            Self::Halfway => Rgba::hex(0x69aaff),
            Self::Complete => COMPLETE_TINT,
        }
    }
}

#[derive(Clone)]
struct Event {
    key: u64,
    kind: Kind,
    result: String,
    task: Option<(String, i64)>,
}

#[derive(Default)]
pub(crate) struct Feedback {
    run: String,
    last: Option<i64>,
    streak: usize,
    shield: Shield,
    serial: u64,
    events: VecDeque<Event>,
    glow: Option<Kind>,
    pub(crate) deadline: Option<Instant>,
}

impl Feedback {
    pub(crate) fn record(&mut self, task: &SpeedrunTaskCompletion, total: usize, elapsed: i64, now: Instant) -> bool {
        if self.run != task.session_id {
            self.run.clone_from(&task.session_id);
            self.last = None;
            self.shield = Shield::Locked;
            self.events.clear();
            self.deadline = None;
        }
        let gap = self.last.map(|last| elapsed.saturating_sub(last));
        let on_pace = gap.is_some_and(|ms| (0..=COMBO_WINDOW_MS).contains(&ms));
        let saved = !on_pace && matches!(self.shield, Shield::Ready) && self.streak > 1
            && gap.is_some_and(|ms| (0..=SHIELD_WINDOW_MS).contains(&ms));
        self.streak = if on_pace || saved { self.streak + 1 } else { 1 };
        self.last = Some(elapsed);
        let done = task.task_index + 1;
        let progress = format!("{done}/{total}");
        self.push(Kind::Task, progress.clone(), Some((app_core::format::one_line_default(&task.task), task.elapsed_ms)));
        if done == total {
            self.push(Kind::Complete, progress, None);
        } else {
            self.earn_achievements(done, total, saved, &progress);
        }
        self.glow = self.events.back().map(|event| event.kind);
        let started = self.deadline.is_none();
        self.deadline.get_or_insert(now + TOAST_DURATION);
        started || done == total
    }

    fn earn_achievements(&mut self, done: usize, total: usize, saved: bool, progress: &str) {
        let halfway = total >= 4 && done == total.div_ceil(2);
        if halfway {
            self.push(Kind::Halfway, progress.into(), None);
        }
        if saved {
            self.shield = Shield::Spent;
            self.push(Kind::ShieldUsed, format!("\u{d7}{}", self.streak), None);
        } else if self.streak == SHIELD_UNLOCK_STREAK && matches!(self.shield, Shield::Locked) {
            self.shield = Shield::Ready;
            self.push(Kind::ShieldEarned, "+1".into(), None);
        } else if self.streak == 2 || self.streak.is_multiple_of(5) {
            self.push(Kind::Combo, format!("\u{d7}{}", self.streak), None);
        }
    }

    pub(crate) fn show(&self) {
        let overlay = &crate::coord::hub().speedrun_feedback;
        let state = self.current_view();
        if state.event.is_none() {
            overlay.hide();
            return;
        }
        // The final title card occupies the center while the completion toasts are visible.
        overlay.set_placement(Some(if state.at_edge { FINAL_PLACEMENT } else { OverlayPlacement::FullScreen }));
        overlay.update(move |s, _| *s = state);
        overlay.show();
    }

    pub(crate) fn glow_tint(&self) -> Option<(Rgba, Rgba)> {
        self.glow.map(|kind| (kind.tint(&Theme::DARK), kind.tint(&Theme::LIGHT)))
    }

    fn current_view(&self) -> View {
        View {
            event: self.events.front().cloned(),
            at_edge: self.events.back().is_some_and(|event| event.kind == Kind::Complete),
        }
    }

    fn push(&mut self, kind: Kind, result: String, task: Option<(String, i64)>) {
        self.serial += 1;
        self.events.push_back(Event { key: self.serial, kind, result, task });
    }

    pub(crate) fn advance(&mut self, now: Instant) -> bool {
        if self.deadline.is_none_or(|deadline| now < deadline) {
            return false;
        }
        self.events.pop_front();
        self.deadline = (!self.events.is_empty()).then_some(now + TOAST_DURATION);
        true
    }
}

#[derive(Default)]
pub(crate) struct View {
    event: Option<Event>,
    at_edge: bool,
}

pub(crate) fn spec() -> rune::ConfiguredOverlay<View> {
    OverlaySpec::new("Speedrun feedback", SIZE, view).options(OverlayOptions {
        display: DisplayTarget::UnderPointer,
        placement: Some(OverlayPlacement::FullScreen),
        level: OverlayLevel::AboveOverlays,
        input: OverlayInput::None,
        ..Default::default()
    })
}

fn view(state: &View, _: &mut Cx<View>) -> El {
    let Some(event) = &state.event else { return el() };
    let ink = color(Theme::DARK.text);
    let tint = color(event.kind.toast_color());
    let style = TextStyle::new(TYPE_SIZE, 500.0)
        .family(Family::Named(font::ROW[1])).lh(CAPTION_HEIGHT);
    let (label, glyph) = match event.kind {
        Kind::Task => ("Task complete", &CHECK),
        Kind::Combo => ("Task combo", &FLAME),
        Kind::ShieldEarned => ("Streak shield earned", &ZAP),
        Kind::ShieldUsed => ("Streak shield used", &ZAP),
        Kind::Halfway => ("Halfway there", &CHECK),
        Kind::Complete => ("Speedrun complete", &TROPHY),
    };
    let title = event.task.as_ref().map_or(label, |(name, _)| name.as_str());
    let card = row()
        .size(WIDTH, HEIGHT).pl(16.0).pr(12.0).gap(12.0).center_y().radius(4.0)
        .fill(tint).border(TOAST_SCALE, color(Theme::DARK.border))
        .child(icon(glyph, 16.0 * TOAST_SCALE).color(ink))
        .child(text(title).grow(1.0).min_w(0.0).font(style.clone()).color(ink).align(Align::Center).truncate())
        .child(row().min_w(40.0 * TOAST_SCALE).px(8.0).h(24.0 * TOAST_SCALE)
            .radius(4.0).fill(color(Theme::DARK.sel)).center()
            .child(text(&event.result).font(style.clone()).color(ink)));
    let mut toast = col().key(format!("speedrun-event-{}", event.key)).w(WIDTH).gap(CAPTION_GAP)
        .role("status").sequence(Sequence::new(&ENTER)).child(card);
    if let Some((_, elapsed_ms)) = &event.task {
        let minutes = (*elapsed_ms).max(0) as f64 / 60_000.0;
        let timing = format!("in {minutes:.2} minutes");
        toast = toast.label(format!("{label}, {title}, {}, {timing}", event.result))
            .child(el().w_full().h(TOAST_SCALE).fill(tint))
            .child(text(timing).w_full().h(CAPTION_HEIGHT).align(Align::Center).font(style).color(tint));
    } else {
        toast = toast.label(format!("{label}, {}", event.result));
    }
    let feed = col().w(SIZE.0).padding(GUTTER).child(toast);
    if state.at_edge {
        feed.h(SIZE.1)
    } else {
        col().w_full().h_full().pb(2.0 * CENTER_RISE).center().child(feed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completion(run: &str, name: &str, done: usize, task_ms: i64) -> SpeedrunTaskCompletion {
        SpeedrunTaskCompletion {
            session_id: run.into(), note_id: "note".into(), task_index: done - 1,
            task: name.into(), elapsed_ms: task_ms, paused_ms: None, completed_at: 0,
        }
    }

    #[test]
    fn task_toast_appears_above_the_display_center() {
        let mut feed = Feedback::default();
        feed.record(&completion("run", "Write a draft", 2, 4_000), 3, 60_000, Instant::now());
        let mut runtime = rune::Runtime::new(feed.current_view(), view, (1280.0, 720.0), rune::Env::new(true, 1.0));
        runtime.frame(0.0);
        runtime.frame(0.4);
        let card = runtime.elements().into_iter().find(|el| el.key.as_deref() == Some("speedrun-event-1")).unwrap();
        let [x, y, w, h] = card.rect;
        assert!((x + w / 2.0 - 640.0).abs() < 1.0);
        assert!((y + h / 2.0 - (360.0 - 64.0)).abs() < 1.0);
        assert!(runtime.elements().iter().any(|el| el.text.as_deref() == Some("in 0.07 minutes")));
    }

    #[test]
    fn final_task_and_trophy_take_three_seconds_each_without_overlapping() {
        let mut feed = Feedback::default();
        let now = Instant::now();
        assert!(feed.record(&completion("run", "Share the report", 1, 4_000), 1, 4_000, now));
        let mut runtime = rune::Runtime::new(feed.current_view(), view, SIZE, rune::Env::new(true, 1.25));
        runtime.frame(0.0);
        runtime.frame(0.40);
        assert!(runtime.find("speedrun-event-1").is_some());
        assert!(runtime.find("speedrun-event-2").is_none());
        assert!(!feed.advance(now + Duration::from_millis(2999)));
        assert!(feed.advance(now + Duration::from_secs(3)));
        runtime.update(|state, _| *state = feed.current_view());
        runtime.frame(0.0);
        runtime.frame(0.40);
        assert!(runtime.find("speedrun-event-1").is_none());
        assert!(runtime.find("speedrun-event-2").is_some());
        assert!(!runtime.elements().iter().any(|el| el.text.as_deref().is_some_and(|s| s.ends_with("minutes"))));
        assert!(!feed.advance(now + Duration::from_millis(5999)));
        assert!(feed.advance(now + Duration::from_secs(6)));
        assert!(feed.current_view().event.is_none());
    }

    #[test]
    fn new_events_queue_without_resetting_the_current_deadline() {
        let mut feed = Feedback::default();
        let now = Instant::now();
        assert!(feed.record(&completion("run", "Outline the report", 1, 4_000), 5, 4_000, now));
        assert!(!feed.record(&completion("run", "Gather references", 2, 4_000), 5, 8_000, now + Duration::from_secs(1)));
        assert_eq!(feed.deadline, Some(now + Duration::from_secs(3)));
        assert_eq!(feed.events.iter().map(|event| event.kind).collect::<Vec<_>>(), [Kind::Task, Kind::Task, Kind::Combo]);
        assert_eq!(feed.current_view().event.unwrap().result, "1/5");
        assert!(feed.advance(now + Duration::from_secs(3)));
        assert_eq!(feed.current_view().event.unwrap().result, "2/5");
        assert!(feed.advance(now + Duration::from_secs(6)));
        assert_eq!(feed.current_view().event.unwrap().kind, Kind::Combo);
        assert!(feed.record(&completion("new run", "Next task", 1, 1_000), 3, 1_000, now + Duration::from_secs(7)));
        assert_eq!(feed.events.len(), 1);
        assert_eq!(feed.streak, 1);
    }

    #[test]
    fn shield_saves_one_combo_and_cannot_be_earned_twice_in_the_same_run() {
        let mut feed = Feedback::default();
        for (i, time) in [1_000, 61_000, 62_000, 182_000, 182_100, 243_100, 243_200, 243_300].into_iter().enumerate() {
            feed.record(&completion("run", "Checklist item", i + 1, 1_000), 20, time, Instant::now());
            match i + 1 {
                4 => {
                    assert_eq!(feed.events.back().unwrap().kind, Kind::ShieldUsed);
                    assert_eq!(feed.streak, 4);
                }
                5 => assert_eq!(feed.events.back().unwrap().result, "\u{d7}5"),
                6 => assert_eq!(feed.streak, 1),
                8 => assert_eq!(feed.glow_tint(), Some((Theme::DARK.text, Theme::LIGHT.text))),
                _ => {}
            }
        }
    }

    #[test]
    fn long_gaps_break_the_combo_and_halfway_still_rewards_progress() {
        let mut feed = Feedback::default();
        for (i, time) in [0, 100, 200, 120_201, 300_000].into_iter().enumerate() {
            feed.record(&completion("run", "Checklist item", i + 1, 1_000), 10, time, Instant::now());
        }
        assert_eq!(feed.streak, 1);
        assert_eq!(feed.events.back().unwrap().kind, Kind::Halfway);
        assert_eq!(feed.events.back().unwrap().result, "5/10");
        assert!(matches!(feed.shield, Shield::Ready));
    }
}
