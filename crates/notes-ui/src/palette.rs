//! `app-core` tokens as Rune colours. Rune's `Color` is linear sRGB with straight alpha; the tokens
//! are CSS sRGB, so every channel is decoded here. Windows blend in sRGB (Rune's default), so a CSS
//! alpha such as `--sel` (white 9%) composites as the browser does.

use app_core::tokens::{Rgba, Theme};
use rune::Color;

/// CSS sRGB -> Rune colour.
pub fn c(rgba: Rgba) -> Color {
    fn dec(v: f32) -> f32 {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    }
    Color { r: dec(rgba.r), g: dec(rgba.g), b: dec(rgba.b), a: rgba.a }
}

/// Every colour the Notes window draws, for one theme and accent.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub theme: &'static Theme,
    pub accent: Rgba,
    pub bg: Color,
    pub border: Color,
    pub sep: Color,
    pub text: Color,
    pub text_2: Color,
    pub text_3: Color,
    pub sel: Color,
    pub kbd: Color,
    pub kbd_border: Color,
    pub panel: Color,
    pub card: Color,
    pub red: Color,
    pub note_accent: Color,
    pub selection: Color,
    pub code_card: Color,
    pub keycap_border: Color,
    pub keycap_text: Color,
    /// `--accent` (the Raycast red): Browse's current-note dot.
    pub brand: Color,
}

impl Palette {
    pub fn new(dark: bool, accent: Rgba) -> Palette {
        let t = Theme::pick(dark);
        Palette {
            theme: t,
            accent,
            bg: c(t.bg),
            border: c(t.border),
            sep: c(t.sep),
            text: c(t.text),
            text_2: c(t.text_2),
            text_3: c(t.text_3),
            sel: c(t.sel),
            kbd: c(t.kbd),
            kbd_border: c(t.kbd_border),
            panel: c(t.panel),
            card: c(t.card),
            red: c(t.red),
            note_accent: c(accent),
            selection: c(app_core::tokens::notes::editor::selection(accent)),
            code_card: c(t.code_card()),
            keycap_border: c(t.keycap_border()),
            keycap_text: c(t.keycap_text()),
            brand: c(t.accent),
        }
    }

}

/// A CSS box-shadow layer as a Rune shadow.
pub fn shadow(s: app_core::tokens::Shadow) -> rune::Shadow {
    rune::Shadow { x: s.dx, y: s.dy, blur: s.blur, spread: s.spread, color: c(s.color), inset: s.inset }
}

/// `0 12px 32px rgba(0,0,0,a1), 0 2px 6px rgba(0,0,0,a2)`: menus and popovers.
pub fn menu_shadows(a1: f32, a2: f32) -> [rune::Shadow; 2] {
    [
        shadow(app_core::tokens::Shadow::new(0.0, 12.0, 32.0, Rgba::black(a1))),
        shadow(app_core::tokens::Shadow::new(0.0, 2.0, 6.0, Rgba::black(a2))),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_srgb() {
        let w = c(Rgba::white(0.5));
        assert!((w.r - 1.0).abs() < 1e-6 && (w.a - 0.5).abs() < 1e-6);
        let g = c(Rgba::hex(0x191919));
        assert!(g.r < 0.0102 && g.r > 0.0090);
    }
}
