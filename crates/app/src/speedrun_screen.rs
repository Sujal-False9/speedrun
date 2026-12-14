//! Click-through title cards for the beginning and end of a checklist run.

use std::{sync::LazyLock, time::Duration};

use app_core::tokens::{Theme, dock::{OVERLAY_DIM, focus_widget::PROGRESS_PAUSED}, font};
use focus_ui::paint::color;
use rune::{
    Align, Cx, DisplayTarget, Easing, El, Family, OverlayInput,
    OverlayLevel, OverlayOptions, OverlayPlacement, OverlaySpec,
    Pixels, SurfaceFit, TextStyle, Tx, col, el, row, text,
};

use crate::speedrun_feedback::{COMBO_TINT, COMPLETE_TINT};

pub(crate) const TITLE_FONT: &[u8] = include_bytes!("../assets/speedrun/Jersey25-Regular.ttf");
const TITLE_FAMILY: Family = Family::Named("Jersey 25, Geist, Inter");
// 1:1 hero entry timing from raycast.com (`div.H3BVAa_hero` + `Im3ovG_root`):
// - `H3BVAa_fadeInUp`: `1s ease 0s` (`opacity: 0 -> 1`, `translateY(20px -> 0)`)
// - `H3BVAa_fadeInUpStagger`: `1s ease 1s` (`opacity: 0 -> 1`, `translateY(20px -> 0)`)
// - `Im3ovG_root canvas`: `opacity: 0 -> 1` in `0.6s ease`, `scale` spring `smoothTime = 1.0`
// Artwork Y offset (-9.0) and countdown envelope follow `raycast-hero-bg/position.html`.
const COUNTDOWN: Duration = Duration::from_secs(5);
const ZERO_HOLD: Duration = Duration::from_millis(350);
const FADE_OUT: Duration = Duration::from_millis(250);
const SPAWN_DURATION: Duration = COUNTDOWN.saturating_add(ZERO_HOLD).saturating_add(FADE_OUT);
const FIRST_ALPHA: f32 = 0.18;
const FIRST_DIM: f32 = 0.02;
const BACKDROP_DIM: f32 = 0.82;
const HERO_PRIMARY_DELAY: f64 = 0.0;
const HERO_STAGGER_DELAY: f64 = 1.0;
const HERO_FADE_UP_DURATION: f64 = 1.0;
const HERO_RISE: f32 = 20.0;
const GRADIENT_DELAY: f64 = 0.0;
const GRADIENT_TIME: f64 = 1.0;
const GRADIENT_FADE_IN: f64 = 0.6;
const GRADIENT_Y: f32 = -13.0;
const TEXT_GROUP_Y: f32 = 9.0;
const CONFETTI_SECONDS: f64 = 2.4;
const CONFETTI_PER_CORNER: usize = 28;
// Transparent shader canvas from the Speedrun Spawn preview at full scale.
static SPAWN_ART: LazyLock<Pixels> = LazyLock::new(|| {
    let pixels = Pixels::new();
    if let Ok(image) = rune::image::png_rgba8(include_bytes!("../assets/speedrun/spawn-fluted.png")) {
        let (w, h) = image.dimensions();
        pixels.set(w, h, image.into_raw());
    }
    pixels
});

pub(crate) fn preload_spawn_art() {
    LazyLock::force(&SPAWN_ART);
}

pub(crate) enum Moment {
    Start { list_title: String, first_task: String },
    Finish { elapsed: i64, run_id: String },
}

impl Moment {
    pub(crate) fn lifetime(&self) -> Duration {
        match self {
            Self::Start { .. } => SPAWN_DURATION,
            Self::Finish { .. } => Duration::from_millis(3150),
        }
    }
}

#[derive(Default, PartialEq)]
struct SpawnFrame {
    remaining: i64,
    primary_opacity: f32,
    primary_y: f32,
    stagger_opacity: f32,
    stagger_y: f32,
    dim: f32,
    gradient: f32,
    gradient_scale: f32,
    opacity: f32,
}

fn fade_in_up(elapsed: f64, delay: f64) -> (f32, f32) {
    let progress = ((elapsed - delay) / HERO_FADE_UP_DURATION).clamp(0.0, 1.0) as f32;
    let eased = Easing::EASE.eval(progress);
    (eased, HERO_RISE * (1.0 - eased))
}

impl SpawnFrame {
    fn at(elapsed: f64) -> Self {
        let countdown = COUNTDOWN.as_secs_f64();
        let (primary_opacity, primary_y) = fade_in_up(elapsed, HERO_PRIMARY_DELAY);
        let (stagger_opacity, stagger_y) = fade_in_up(elapsed, HERO_STAGGER_DELAY);
        let gradient_elapsed = (elapsed - GRADIENT_DELAY).max(0.0);
        let gradient_progress = (gradient_elapsed / GRADIENT_FADE_IN).clamp(0.0, 1.0) as f32;
        let gradient = Easing::EASE.eval(gradient_progress);
        // Continuous form of Raycast's WebGPU SmoothDamp scale spring (`smoothTime = 1.0`).
        let spring_time = 2.0 * gradient_elapsed / GRADIENT_TIME;
        let fade_progress = ((elapsed - (countdown + ZERO_HOLD.as_secs_f64())) / FADE_OUT.as_secs_f64())
            .clamp(0.0, 1.0) as f32;
        Self {
            remaining: (countdown - elapsed).max(0.0).ceil() as i64,
            primary_opacity,
            primary_y,
            stagger_opacity,
            stagger_y,
            dim: FIRST_DIM + (BACKDROP_DIM - FIRST_DIM) * gradient,
            gradient,
            gradient_scale: (1.0 - (1.0 + spring_time) * (-spring_time).exp()) as f32,
            opacity: 1.0 - Easing::EASE_IN_OUT.eval(fade_progress),
        }
    }
}

#[derive(Default)]
pub(crate) struct Screen {
    moment: Option<Moment>,
    started_at: Option<f64>,
    alpha: f32,
    spawn_offset: f64,
    spawn: SpawnFrame,
    confetti_elapsed: f64,
}

impl Screen {
    pub(crate) fn show(&mut self, moment: Moment, time_left: Duration) {
        self.started_at = None;
        self.alpha = FIRST_ALPHA;
        self.confetti_elapsed = 0.0;
        self.spawn_offset = SPAWN_DURATION.saturating_sub(time_left).as_secs_f64();
        self.spawn = SpawnFrame::at(self.spawn_offset);
        self.moment = Some(moment);
    }

    pub(crate) fn clear(&mut self) {
        self.moment = None;
    }
}

// Windows can leave a transparent overlay undrawn when its entrance starts at zero opacity.
// Paint the first frame with visible pixels and drive the fade using the overlay clock.
fn poll(screen: &mut Screen, clock: f64, tx: &mut Tx) -> bool {
    let Some(moment) = &screen.moment else { return false };
    let end = moment.lifetime().as_secs_f64();
    let elapsed = clock - *screen.started_at.get_or_insert(clock);
    if matches!(moment, Moment::Start { .. }) {
        let elapsed = (elapsed + screen.spawn_offset).clamp(0.0, end);
        if elapsed < end { tx.wake_at(clock + 1.0 / 60.0); }
        let frame = SpawnFrame::at(elapsed);
        if frame == screen.spawn { return false; }
        screen.spawn = frame;
        tx.instant();
        return true;
    }
    let (fade_in, hold) = (0.24, 2.70);
    let elapsed = elapsed.clamp(0.0, end);
    let alpha = if elapsed < fade_in {
        FIRST_ALPHA + (1.0 - FIRST_ALPHA) * Easing::EASE_OUT.eval((elapsed / fade_in) as f32)
    } else {
        (1.0 - (elapsed - hold).max(0.0) / (end - hold)) as f32
    };
    if elapsed < end {
        tx.wake_at(clock + 1.0 / 60.0);
    }
    let confetti_elapsed = elapsed.min(CONFETTI_SECONDS);
    if alpha == screen.alpha && confetti_elapsed == screen.confetti_elapsed { return false; }
    screen.alpha = alpha;
    screen.confetti_elapsed = confetti_elapsed;
    tx.instant();
    true
}

pub(crate) fn spec(viewport: (f32, f32)) -> rune::ConfiguredOverlay<Screen> {
    OverlaySpec::new("Speedrun title card", viewport, view).options(OverlayOptions {
        display: DisplayTarget::UnderPointer,
        placement: Some(OverlayPlacement::FullScreen),
        level: OverlayLevel::AboveOverlays,
        input: OverlayInput::Regions,
        ..Default::default()
    }).poll(poll)
}

fn confetti(elapsed: f64) -> El {
    let palette = [COMPLETE_TINT, COMBO_TINT, PROGRESS_PAUSED, Theme::DARK.text];
    let mut layer = el().key("speedrun-confetti")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    // Mirrored launch points, with staggered launches and varied trajectories on each side.
    for (corner, side) in ["left", "right"].into_iter().enumerate() {
        for i in 0..CONFETTI_PER_CORNER {
            let seed = i + corner * CONFETTI_PER_CORNER;
            let age = elapsed as f32 - ((seed * 11) % 23) as f32 * 0.019;
            if !(0.0..1.96).contains(&age) { continue; }
            let inward = 8.0 + (65 + (seed * 73) % 180) as f32 * age;
            let rise = -8.0 + (330 + (seed * 61) % 190) as f32 * age - 268.0 * age * age;
            let (left, right) = if corner == 0 { (Some(inward), None) } else { (None, Some(inward)) };
            let opacity = ((1.96 - age) / 0.45).clamp(0.0, 1.0);
            layer = layer.child(el().key(format!("confetti-{side}-{i}"))
                .pin(left, None, right, Some(rise))
                .size(4.0 + (seed % 3) as f32, 7.0 + (seed % 5) as f32)
                .rotate(seed as f32 + age * (3.0 + (seed % 7) as f32))
                .fill(color(palette[seed % palette.len()]).alpha(opacity)));
        }
    }
    layer
}

fn view(state: &Screen, cx: &mut Cx<Screen>) -> El {
    let Some(moment) = &state.moment else { return el().w_full().h_full() };
    // Figma 141:133 and 141:145 define the title and timer layout.
    let (mode, clock, title, detail, accent) = match moment {
        Moment::Start { list_title, first_task } => {
            let accent = color(Theme::DARK.text);
            ("STARTS IN", focus_engine::fmt(state.spawn.remaining * 1000), list_title.to_uppercase(),
                Some(format!("First up: {first_task}")), accent)
        }
        Moment::Finish { elapsed, .. } => {
            let accent = color(COMPLETE_TINT);
            ("FINISH TIME", focus_engine::fmt(*elapsed), "SPEEDRUN COMPLETED".to_owned(),
                None, accent)
        }
    };
    let title_el = text(title).w_full().h(42.0).align(Align::Center).truncate()
        .font(TextStyle::new(36.0, f32::from(font::REGULAR)).family(TITLE_FAMILY).lh(42.0))
        .color(accent);
    let detail_el = detail.map(|detail| {
        text(detail).key("speedrun-hero-stagger").w_full().align(Align::Center).wrap().max_lines(2)
            .font(TextStyle::new(24.0, f32::from(font::MEDIUM)).family(Family::Named(font::UI[1])).lh(42.0))
            .color(color(Theme::DARK.text))
    });
    let clock_group = col().items_center().gap(4.0)
        .child(text(mode).h(14.0)
            .font(TextStyle::new(11.0, f32::from(font::MEDIUM)).family(Family::Named(font::MONO[1])).lh(14.0))
            .color(if matches!(moment, Moment::Start { .. }) { accent } else { color(Theme::DARK.text_2) }))
        .child(text(clock).h(51.0)
            .font(TextStyle::new(42.0, f32::from(font::REGULAR)).family(Family::Named(font::UI[1])).lh(51.0))
            .color(accent));
    let reduced_motion = cx.system_reduced_motion();
    let mut root = el().key("speedrun-title").role("status")
        .w_full().h_full().center();
    if matches!(moment, Moment::Start { .. }) {
        let frame = &state.spawn;
        let dim = if reduced_motion { BACKDROP_DIM } else { frame.dim };
        root = root.fill(rune::Color::BLACK.alpha(dim));
        if !reduced_motion {
            root = root.opacity(frame.opacity);
        }
        if reduced_motion || frame.gradient > 0.0 && frame.gradient_scale > 0.0 {
            let (scale, opacity) = if reduced_motion { (1.0, 1.0) } else { (frame.gradient_scale, frame.gradient) };
            root = root.child(el().key("speedrun-spawn-gradient")
                .pin(Some(0.0), Some(GRADIENT_Y), Some(0.0), Some(-GRADIENT_Y))
                .pixels_fit(&SPAWN_ART, SurfaceFit::Fit)
                .scale(scale).opacity(opacity));
        }
        let (primary_opacity, primary_y, stagger_opacity, stagger_y) = if reduced_motion {
            (1.0, 0.0, 1.0, 0.0)
        } else {
            (frame.primary_opacity, frame.primary_y, frame.stagger_opacity, frame.stagger_y)
        };
        let primary = col().key("speedrun-hero-primary").w_full().items_center().gap(12.0)
            .child(clock_group)
            .child(title_el)
            .opacity(primary_opacity)
            .offset(0.0, primary_y);
        let mut copy = col().key("speedrun-copy").w_full().max_w(580.0).px(24.0).items_center()
            .offset(0.0, TEXT_GROUP_Y)
            .child(primary);
        if let Some(detail_el) = detail_el {
            copy = copy.child(detail_el.opacity(stagger_opacity).offset(0.0, stagger_y));
        }
        return root.child(col().w_full().h_full().pb(40.0).center().child(copy));
    }
    let mut body = col().w_full().items_center().gap(12.0).child(title_el);
    if let Some(detail_el) = detail_el {
        body = body.child(detail_el);
    }
    if let Moment::Finish { run_id, .. } = moment {
        let id = run_id.clone();
        let theme = &Theme::DARK;
        body = body.child(row().key("speedrun-view-results").role("button").label("View results")
            .hit().h(36.0).px(16.0).center().radius(4.0)
            .fill(color(theme.panel)).border(1.0, color(theme.border)).hover_fill(color(theme.sel))
            .on_press(move |_: &mut Screen| crate::hub::send(crate::hub::Cmd::SpeedrunResults(id.clone())))
            .child(text("View results").font(TextStyle::new(13.0, f32::from(font::MEDIUM)))
                .color(color(theme.text))));
    }
    let copy = col().key("speedrun-copy").w_full().max_w(580.0).px(24.0).items_center().gap(12.0)
        .child(clock_group)
        .child(body);
    root = root
        .opacity(if reduced_motion { 1.0 } else { state.alpha })
        .fill(color(OVERLAY_DIM));
    if !reduced_motion && state.confetti_elapsed < CONFETTI_SECONDS {
        root = root.child(confetti(state.confetti_elapsed));
    }
    root.child(col().w_full().h_full().pb(40.0).center().child(copy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_matches_raycast_hero_entry_timing_and_layer_order() {
        let start = SpawnFrame::at(0.0);
        assert_eq!((start.remaining, start.primary_opacity, start.primary_y), (5, 0.0, 20.0));
        assert_eq!((start.stagger_opacity, start.stagger_y), (0.0, 20.0));
        assert_eq!((start.dim, start.gradient, start.gradient_scale), (FIRST_DIM, 0.0, 0.0));

        let mid_bg = SpawnFrame::at(0.30);
        let expected_bg = Easing::EASE.eval(0.5);
        assert!((mid_bg.gradient - expected_bg).abs() < 1e-6);
        assert!((mid_bg.dim - (FIRST_DIM + (BACKDROP_DIM - FIRST_DIM) * expected_bg)).abs() < 1e-6);
        assert!(mid_bg.gradient_scale > 0.0 && mid_bg.gradient_scale < 0.2);

        let mid_primary = SpawnFrame::at(0.50);
        let expected_primary = Easing::EASE.eval(0.5);
        assert!((mid_primary.primary_opacity - expected_primary).abs() < 1e-6);
        assert!((mid_primary.primary_y - 20.0 * (1.0 - expected_primary)).abs() < 1e-5);
        assert_eq!((mid_primary.stagger_opacity, mid_primary.stagger_y), (0.0, 20.0));

        let bg_done = SpawnFrame::at(0.60);
        assert_eq!((bg_done.gradient, bg_done.dim), (1.0, BACKDROP_DIM));

        let at_stagger_start = SpawnFrame::at(1.0);
        assert_eq!((at_stagger_start.primary_opacity, at_stagger_start.primary_y), (1.0, 0.0));
        assert_eq!((at_stagger_start.stagger_opacity, at_stagger_start.stagger_y), (0.0, 20.0));
        assert!((at_stagger_start.gradient_scale - (1.0 - 3.0 * (-2.0_f64).exp()) as f32).abs() < 1e-6);

        let mid_stagger = SpawnFrame::at(1.5);
        let expected_stagger = Easing::EASE.eval(0.5);
        assert!((mid_stagger.stagger_opacity - expected_stagger).abs() < 1e-6);
        assert!((mid_stagger.stagger_y - 20.0 * (1.0 - expected_stagger)).abs() < 1e-5);

        let settled = SpawnFrame::at(2.0);
        assert_eq!((settled.stagger_opacity, settled.stagger_y), (1.0, 0.0));

        assert_eq!(SpawnFrame::at(4.999).remaining, 1);
        assert_eq!(SpawnFrame::at(5.0).remaining, 0);
        assert_eq!(SpawnFrame::at(5.35).opacity, 1.0);
        assert!((SpawnFrame::at(5.475).opacity - 0.5).abs() < 1e-6);
        assert_eq!(SPAWN_DURATION, Duration::from_millis(5600));
        assert!((SpawnFrame::at(SPAWN_DURATION.as_secs_f64()).opacity).abs() < 1e-6);
    }

    #[test]
    fn spawn_animates_hero_text_stagger_in_runtime() {
        let mut screen = Screen::default();
        screen.show(Moment::Start { list_title: "Test".into(), first_task: "First".into() }, SPAWN_DURATION);
        let mut runtime = rune::Runtime::new(screen, view, (1280.0, 720.0), rune::Env::new(true, 1.0));
        runtime.set_system_reduced_motion(false);
        runtime.frame(0.0);
        let el_at = |rt: &rune::Runtime<Screen>, key: &str| {
            rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap()
        };
        let p0 = el_at(&runtime, "speedrun-hero-primary");
        let s0 = el_at(&runtime, "speedrun-hero-stagger");
        assert_eq!(p0.opacity, 0.0);
        assert_eq!(s0.opacity, 0.0);

        runtime.update(|screen, tx| { poll(screen, 0.0, tx); poll(screen, 1.0, tx); });
        runtime.frame(0.0);
        let p1 = el_at(&runtime, "speedrun-hero-primary");
        let s1 = el_at(&runtime, "speedrun-hero-stagger");
        assert_eq!(p1.opacity, 1.0);
        assert!((p0.rect[1] - p1.rect[1] - 20.0).abs() < 1e-3);
        assert_eq!(s1.opacity, 0.0);

        runtime.update(|screen, tx| { poll(screen, 2.0, tx); });
        runtime.frame(0.0);
        let s2 = el_at(&runtime, "speedrun-hero-stagger");
        assert_eq!(s2.opacity, 1.0);
        assert!((s1.rect[1] - s2.rect[1] - 20.0).abs() < 1e-3);
    }

    #[test]
    fn spawn_has_fluted_art_in_motion_and_reduced_motion() {
        assert_eq!(SPAWN_ART.size(), (960, 558));
        let mut screen = Screen::default();
        screen.show(Moment::Start { list_title: "Test".into(), first_task: "First".into() }, SPAWN_DURATION);
        let mut runtime = rune::Runtime::new(screen, view, (1280.0, 720.0), rune::Env::new(true, 1.0));
        runtime.set_system_reduced_motion(false);
        runtime.frame(0.0);
        assert!(runtime.find("speedrun-spawn-gradient").is_none());
        runtime.update(|screen, tx| { poll(screen, 0.0, tx); poll(screen, 1.25, tx); });
        runtime.frame(0.0);
        assert!(runtime.find("speedrun-spawn-gradient").is_some());
        runtime.update(|screen, tx| { screen.spawn = SpawnFrame::at(0.0); tx.instant(); });
        runtime.set_system_reduced_motion(true);
        runtime.frame(0.0);
        let gradient = runtime.elements().into_iter()
            .find(|element| element.key.as_deref() == Some("speedrun-spawn-gradient"))
            .expect("fluted artwork is mounted");
        assert_eq!(gradient.rect, [0.0, GRADIENT_Y, 1280.0, 720.0]);
    }

    #[test]
    fn title_cards_show_first_task_then_completion_time() {
        let mut screen = Screen::default();
        screen.show(Moment::Start { list_title: "Weekly checklist".into(), first_task: "Plan the report".into() }, SPAWN_DURATION);
        let mut runtime = rune::Runtime::new(screen, view, (1280.0, 720.0), rune::Env::new(true, 1.0));
        assert!(runtime.add_font(TITLE_FONT).iter().any(|family| family == "Jersey 25"));
        runtime.frame(0.0);
        for label in ["STARTS IN", "00:05", "WEEKLY CHECKLIST", "First up: Plan the report"] {
            assert!(runtime.elements().iter().any(|element| element.text.as_deref() == Some(label)));
        }
        assert!(runtime.elements().iter().any(|element| element.text.as_deref() == Some("WEEKLY CHECKLIST")
            && element.text_style.as_ref().and_then(|style| style.family.as_deref()) == Some("Jersey 25")));
        runtime.update(|screen, tx| { poll(screen, 0.0, tx); poll(screen, 1.1, tx); });
        runtime.frame(0.0);
        assert!(runtime.elements().iter().any(|element| element.text.as_deref() == Some("00:04")));
        runtime.update(|screen, tx| {
            screen.show(Moment::Finish { elapsed: 65_000, run_id: "run".into() }, Duration::from_secs(3));
            tx.instant();
        });
        runtime.frame(0.0);
        for label in ["FINISH TIME", "01:05", "SPEEDRUN COMPLETED", "View results"] {
            assert!(runtime.elements().iter().any(|element| element.text.as_deref() == Some(label)));
        }
        assert!(!runtime.elements().iter().any(|element| element.text.as_deref() == Some("All tasks completed")));
        assert!(!runtime.elements().iter().any(|element| element.text.as_deref() == Some("First up: Plan the report")));
    }

    #[test]
    fn confetti_launches_from_both_corners_only_on_finish() {
        let mut screen = Screen::default();
        screen.show(Moment::Start { list_title: "Test".into(), first_task: "First".into() }, SPAWN_DURATION);
        let mut rt = rune::Runtime::new(screen, view, (1280.0, 720.0), rune::Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("speedrun-confetti").is_none());
        rt.update(|screen, tx| {
            screen.show(Moment::Finish { elapsed: 65_000, run_id: "run".into() }, Duration::from_secs(3));
            poll(screen, 0.0, tx);
            poll(screen, 0.25, tx);
        });
        rt.frame(0.0);
        let (left, left_y) = rt.find("confetti-left-0").expect("left corner burst");
        let (right, right_y) = rt.find("confetti-right-0").expect("right corner burst");
        assert!(left < 200.0 && right > 1080.0);
        assert!(left_y > 500.0 && left_y < 720.0 && right_y > 500.0 && right_y < 720.0);
        rt.set_system_reduced_motion(true);
        rt.frame(0.0);
        assert!(rt.find("speedrun-confetti").is_none());
        rt.set_system_reduced_motion(false);
        rt.update(|screen, tx| { poll(screen, 2.5, tx); });
        rt.frame(0.0);
        assert!(rt.find("speedrun-confetti").is_none());
    }
}
