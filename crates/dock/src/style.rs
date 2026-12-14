//! Bridges `app_core::tokens` (sRGB CSS values) to Rune types, and the dock's text styles.

use app_core::tokens::{Rgba, Shadow as TokShadow};
use rune::color::srgb_decode;
use rune::{Color, Curve, Easing, El, Family, Shadow, TextStyle};

use crate::assets::ROW_FAMILY;

/// sRGB token colour to Rune's linear [`Color`].
pub fn c(v: Rgba) -> Color {
    Color { r: srgb_decode(v.r), g: srgb_decode(v.g), b: srgb_decode(v.b), a: v.a }
}

pub fn shadow(s: &TokShadow) -> Shadow {
    Shadow { x: s.dx, y: s.dy, blur: s.blur, spread: s.spread, color: c(s.color), inset: s.inset }
}

/// CSS `line-height: normal` for Geist and Geist Mono (hhea ascender 1005, descender 295 per
/// 1000): Blink rounds ascent and descent to whole device pixels separately, so at 2x 13.5 px
/// text gets 27 + 8 = 35 device px (17.5), and 34 px gets 68 + 20 (44).
pub fn normal_lh(size: f32) -> f32 {
    let scale = SCALE.get();
    ((size * 1.005 * scale).round() + (size * 0.295 * scale).round()) / scale
}

thread_local! {
    static SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(2.0) };
}

/// Called by the view with the window's backing scale before it builds text styles.
pub(crate) fn set_scale(scale: f32) {
    if scale.is_finite() && scale > 0.0 {
        SCALE.set(scale);
    }
}

/// `--row-font` (Geist) at `size` / `weight`, normal line height.
pub fn row_font(size: f32, weight: u16) -> TextStyle {
    TextStyle::new(size, f32::from(weight)).family(Family::Named(ROW_FAMILY)).lh(normal_lh(size))
}

/// CSS `ease`, the default timing function.
pub fn ease(secs: f32) -> Curve {
    Curve::tween(secs, Easing::EASE)
}

/// `--ease-out`: `cubic-bezier(0.23, 1, 0.32, 1)`.
pub fn ease_out(secs: f32) -> Curve {
    let [x1, y1, x2, y2] = app_core::tokens::EASE_OUT;
    Curve::tween(secs, Easing::cubic(x1, y1, x2, y2))
}

/// `#0078d4`: `--note-accent`'s default, the pinned pin colour and the input caret tint.
pub const ACCENT: Rgba = app_core::tokens::ACCENT;

/// A control the keyboard reaches: arrows move focus to it (El::directional_focus on the root),
/// Enter or Space presses it, and a pointer click still doesn't take focus away from the goal field.
/// Focus shows through the control's hover state rather than a focus ring.
pub fn kbd(key: impl Into<String>, e: El) -> El {
    let key = key.into();
    e.key(key.clone())
        .role("button")
        .focusable(true)
        .keyboard_focus_only()
        .no_focus_ring()
        .on_focus_change(move |s: &mut crate::state::DockState, focused, tx: &mut rune::Tx| {
            s.set_kbd_focus(&key, focused && tx.focus_visible());
        })
}
