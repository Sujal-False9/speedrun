//! The screen-edge glow (`Glow`, Overlays.tsx:5-11; focus.css:399-433; focus.cjs:267-283).
//!
//! On `Effect::Glow(color)` the host shows the glow overlay (full display under the cursor, no
//! input, not focusable) without activating it, calls [`GlowOverlay::trigger`], and hides the
//! window [`HIDE_AFTER_MS`] later (restarting that timer on every trigger, as focus.cjs:279-280).

use std::f32::consts::{FRAC_PI_2, PI};

use app_core::tokens::focus::glow as t;
use app_core::tokens::{Rgba, Theme};
use focus_engine::GlowColor;
use rune::{Beat, Cx, Easing, El, Sequence, Tx, el};

use crate::paint::{color, shadow};

/// focus.cjs:280: the window hides 1900 ms after it is shown.
pub const HIDE_AFTER_MS: i64 = 1900;

const PEAK_SECS: f64 = 0.27;
const DURATION_SECS: f64 = 1.8;
const FIRST_ALPHA: f32 = 0.22;

/// `@keyframes focus-glow` over `1.8s ease-out`: the timing function applies to each keyframe
/// interval, so 0 → 1 eases out over the first 15 % and 1 → 0 eases out over the rest.
static BEATS: [Beat; 3] = [
    Beat::new(0.0).opacity(0.0),
    // 15 % of 1.8 s.
    Beat::new(PEAK_SECS).opacity(1.0).easing(Easing::EASE_OUT),
    Beat::new(DURATION_SECS).opacity(0.0).easing(Easing::EASE_OUT),
];

#[derive(Debug, Clone, Copy)]
struct EdgeFade {
    started_at: Option<f64>,
    alpha: f32,
}

/// State of the glow overlay.
#[derive(Debug, Default, Clone)]
pub struct GlowOverlay {
    color: Option<GlowColor>,
    /// Bumped per trigger: a new element key replays the sequence, as React's `key={Date.now()}`.
    generation: u64,
    /// Draw the glow at full strength with no animation (preview stills of the peak frame).
    still: bool,
    edge_fade: Option<EdgeFade>,
    /// Dark and light tints for an event that shares the notification palette.
    feedback_tint: Option<(Rgba, Rgba)>,
}

impl GlowOverlay {
    pub fn new() -> Self {
        Self::default()
    }

    /// `focus:glow`: start the animation again in `color`.
    pub fn trigger(&mut self, color: GlowColor) {
        self.color = Some(color);
        self.generation += 1;
        self.still = false;
        self.feedback_tint = None;
        self.edge_fade = (color == GlowColor::Green).then_some(EdgeFade { started_at: None, alpha: FIRST_ALPHA });
    }

    pub fn trigger_feedback(&mut self, tint: (Rgba, Rgba)) {
        self.trigger(GlowColor::Green);
        self.feedback_tint = Some(tint);
    }

    /// The window hid: drop the element.
    pub fn clear(&mut self) {
        self.color = None;
        self.edge_fade = None;
        self.feedback_tint = None;
    }

    /// Show `color` at the keyframes' peak (opacity 1), not animated. For snapshots.
    pub fn show_peak(&mut self, color: GlowColor) {
        self.color = Some(color);
        self.still = true;
        self.edge_fade = None;
        self.feedback_tint = None;
    }

    pub fn color(&self) -> Option<GlowColor> {
        self.color
    }
}

fn green_alpha(elapsed: f64) -> f32 {
    if elapsed < PEAK_SECS {
        FIRST_ALPHA + (1.0 - FIRST_ALPHA) * Easing::EASE_OUT.eval((elapsed / PEAK_SECS) as f32)
    } else {
        1.0 - Easing::EASE_OUT.eval(((elapsed - PEAK_SECS) / (DURATION_SECS - PEAK_SECS)) as f32)
    }
}

/// On transparent Windows overlays an opacity sequence starting at zero can stay undrawn.
/// Advance the edge opacity on the overlay clock, from its first visible frame.
pub fn glow_poll(state: &mut GlowOverlay, clock: f64, tx: &mut Tx) -> bool {
    let Some(fade) = &mut state.edge_fade else { return false };
    let elapsed = clock - *fade.started_at.get_or_insert(clock);
    let alpha = green_alpha(elapsed);
    if elapsed < DURATION_SECS {
        tx.wake_at(clock + 1.0 / 60.0);
    }
    if alpha == fade.alpha {
        return false;
    }
    fade.alpha = alpha;
    tx.instant();
    true
}

/// A state that holds a [`GlowOverlay`].
pub trait HasGlow: 'static {
    fn glow(&self) -> &GlowOverlay;
}

impl HasGlow for GlowOverlay {
    fn glow(&self) -> &GlowOverlay {
        self
    }
}

/// The glow overlay's view. Completion uses painted edges so the transparent Windows overlay
/// composites the green pixels reliably.
pub fn glow_view<H: HasGlow>(host: &H, cx: &mut Cx<H>) -> El {
    let s = host.glow();
    let root = el().key("glow-root").w_full().h_full();
    let Some(c) = s.color else { return root };
    if c == GlowColor::Green {
        let (tint, depth, strength) = if let Some((dark, light)) = s.feedback_tint {
            let tint = if cx.system_dark() { dark } else { light };
            let strength = if tint == Theme::pick(cx.system_dark()).text { 0.55 } else { 0.8 };
            (tint, 52.0, strength)
        } else {
            (t::GREEN[1].color, 80.0, 1.0)
        };
        let edge = |name, node, angle| painted_edge(s, name, node, angle, tint, strength);
        return root
            .child(edge("top", el().pin(Some(0.0), Some(0.0), Some(0.0), None).h(depth), PI))
            .child(edge("bottom", el().pin(Some(0.0), None, Some(0.0), Some(0.0)).h(depth), 0.0))
            .child(edge("left", el().pin(Some(0.0), Some(0.0), None, Some(0.0)).w(depth), FRAC_PI_2))
            .child(edge("right", el().pin(None, Some(0.0), Some(0.0), Some(0.0)).w(depth), -FRAC_PI_2));
    }
    let mut g = el().key(format!("glow-{}", s.generation)).absolute(0.0, 0.0).w_full().h_full();
    for l in t::ORANGE {
        g = g.box_shadow(shadow(l));
    }
    if !s.still {
        g = g.sequence(Sequence::new(&BEATS));
    }
    root.child(g)
}

fn painted_edge(state: &GlowOverlay, name: &str, edge: El, angle: f32, tint: Rgba, strength: f32) -> El {
    // Peak intensity tapers inward from the display edge, as in the completion recording.
    let stops = [(0.0, 0.96), (0.18, 0.78), (0.36, 0.60), (0.54, 0.43), (0.72, 0.24), (0.9, 0.07), (1.0, 0.0)]
        .map(|(position, opacity)| (position, color(tint.with_alpha(opacity))));
    edge
        .key(format!("glow-{name}-{}", state.generation))
        .linear_gradient(angle, stops)
        .opacity(strength * state.edge_fade.map_or(1.0, |fade| fade.alpha))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyframes_match_the_css() {
        assert!((BEATS[1].at - f64::from(t::DURATION_MS) / 1000.0 * f64::from(t::PEAK_AT)).abs() < 1e-6);
        assert_eq!(BEATS[2].at, f64::from(t::DURATION_MS) / 1000.0);
        assert!(HIDE_AFTER_MS as f64 > BEATS[2].at * 1000.0);
    }

    #[test]
    fn each_trigger_replays() {
        let mut g = GlowOverlay::new();
        g.trigger(GlowColor::Orange);
        let first = g.generation;
        g.trigger(GlowColor::Green);
        assert_eq!(g.color(), Some(GlowColor::Green));
        assert_eq!(g.generation, first + 1);
        g.clear();
        assert_eq!(g.color(), None);
    }

    #[test]
    fn completion_glow_is_visible_on_first_frame_then_fades_out() {
        assert!(green_alpha(0.0) > 0.0);
        assert_eq!(green_alpha(PEAK_SECS), 1.0);
        assert!((0.0..1.0).contains(&green_alpha(0.9)));
        assert_eq!(green_alpha(DURATION_SECS), 0.0);
        assert_eq!(green_alpha(DURATION_SECS + 1.0), 0.0);
    }
}
