//! The non-activating confirmation shown after the Focus Bar closes.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use app_core::tokens::focus::bar;
use app_core::tokens::{Rgba, Shadow};
use focus_ui::paint::{color, shadow};
use rune::{
    Align, Beat, Cx, DisplayTarget, Easing, El, Icon, OverlayInput, OverlayLevel, OverlayOptions, OverlayPlacement,
    OverlaySpec, Pixels, ScreenEdge, Sequence, TextStyle, col, el, icon, row, text,
};

// The recording dismisses the banner manually. Also clear unattended banners.
pub const LIFETIME: Duration = Duration::from_secs(5);

// The recording is at 125% and the visible card measures 495 × 83 pixels.
const CARD_WIDTH: f32 = 396.0;
const CARD_HEIGHT: f32 = 66.0;
const GUTTER: f32 = 12.0;
const TOP: f32 = 25.0;
const SIZE: (f32, f32) = (CARD_WIDTH + 2.0 * GUTTER, CARD_HEIGHT + 2.0 * GUTTER);
const RADIUS: f32 = 5.0;
const BG: Rgba = Rgba::hex(0x252525);
const SHADOW: Shadow = Shadow::new(0.0, 2.0, 9.0, Rgba::black(0.40));
const FADE_IN: [Beat; 2] = [
    Beat::new(0.0).opacity(0.0),
    Beat::new(0.16).opacity(1.0).easing(Easing::EASE_OUT),
];
const CLOSE: Icon = Icon::svg(
    "focus-completion-close",
    r#"<svg viewBox="0 0 16 16"><path d="M2.5 2.5l11 11m0-11l-11 11" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/></svg>"#,
);

#[derive(Default)]
pub struct CompletionToast {
    deadline: Option<Instant>,
    generation: u64,
}

impl CompletionToast {
    pub fn new() -> Self {
        // Decode once before the window opens.
        let _ = focus_icon();
        Self::default()
    }

    pub fn show(&mut self, deadline: Instant) {
        self.deadline = Some(deadline);
        self.generation += 1;
    }

    pub fn clear(&mut self) {
        self.deadline = None;
    }

    fn dismiss(&mut self) {
        if let Some(deadline) = self.deadline.take() {
            crate::hub::send(crate::hub::Cmd::DismissFocusCompletion(deadline));
        }
    }
}

pub fn spec() -> rune::ConfiguredOverlay<CompletionToast> {
    OverlaySpec::new("Focus session completed", SIZE, view).options(OverlayOptions {
        display: DisplayTarget::UnderPointer,
        placement: Some(OverlayPlacement::Edge { edge: ScreenEdge::Top, margin: TOP - GUTTER, align: Align::Center, inset: 0.0 }),
        level: OverlayLevel::AboveOverlays,
        input: OverlayInput::Regions,
        ..Default::default()
    })
}

fn focus_icon() -> &'static Pixels {
    static FOCUS_ICON: OnceLock<Pixels> = OnceLock::new();
    FOCUS_ICON.get_or_init(|| {
        let pixels = Pixels::new();
        if let Ok(image) = rune::image::png_rgba8(include_bytes!("../../dock/assets/focus-icon.png")) {
            pixels.set(image.width(), image.height(), image.into_raw());
        }
        pixels
    })
}

fn view(state: &CompletionToast, _: &mut Cx<CompletionToast>) -> El {
    let root = el().size(SIZE.0, SIZE.1);
    if state.deadline.is_none() {
        return root;
    }

    let dismiss = row()
        .key("focus-completion-dismiss")
        .absolute(CARD_WIDTH - 26.0, 4.0)
        .size(22.0, 22.0)
        .center()
        .role("button")
        .label("Dismiss Focus completion")
        .hit()
        .radius(4.0)
        .hover_fill(color(Rgba::white(0.10)))
        .focusable(false)
        .on_press(CompletionToast::dismiss)
        .child(icon(&CLOSE, 13.0).color(color(bar::TEXT)));
    let message = row()
        .absolute(0.0, 0.0)
        .size(CARD_WIDTH, CARD_HEIGHT)
        .pl(17.0)
        .gap(12.0)
        .center_y()
        .child(el().size(32.0, 32.0).pixels(focus_icon()))
        .child(
            col()
                .gap(1.0)
                .child(text("Focus session completed").font(TextStyle::new(12.0, 650.0).lh(16.0)).color(color(bar::TEXT)))
                .child(text("You stayed focused.").font(TextStyle::new(12.0, 400.0).lh(16.0)).color(color(bar::TEXT))),
        );
    let card = el()
        .key(format!("focus-completion-{}", state.generation))
        .role("status")
        .absolute(GUTTER, GUTTER)
        .size(CARD_WIDTH, CARD_HEIGHT)
        .radius(RADIUS)
        .fill(color(BG))
        .border(1.0, color(Rgba::white(0.18)))
        .box_shadow(shadow(SHADOW))
        .sequence(Sequence::new(&FADE_IN))
        .child(
            el().absolute(0.0, 0.0).size(CARD_WIDTH, CARD_HEIGHT).clip_rounded(RADIUS)
                .child(el().absolute(0.0, 0.0).w_full().h(1.0).fill(color(Rgba::white(0.90))))
                .child(message)
                .child(dismiss),
        );
    root.child(card)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn completion_banner_displays_both_lines_and_can_be_dismissed() {
        let mut toast = CompletionToast::new();
        toast.show(Instant::now() + LIFETIME);
        let mut rt = Runtime::new(toast, view, SIZE, Env::new(true, 1.0));
        for _ in 0..15 {
            rt.frame(1.0 / 60.0);
        }
        for copy in ["Focus session completed", "You stayed focused."] {
            assert!(rt.elements().iter().any(|element| element.text.as_deref() == Some(copy)));
        }
        let (x, y) = rt.find("focus-completion-dismiss").expect("dismiss button");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.deadline.is_none());
        assert!(rt.find("focus-completion-dismiss").is_none());
    }
}
