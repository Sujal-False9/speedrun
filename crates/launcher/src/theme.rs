//! Colours and fonts of the Electron launcher, in Rune's types.
//!
//! `app-core::tokens` holds the CSS values as sRGB `Rgba`; Rune's `Color` is linear light with
//! straight alpha, so each channel goes through the sRGB decode and alpha is kept. Windows blend
//! in sRGB by default (CSS behaviour), so a decoded `rgba(255,255,255,.09)` draws like the CSS one.

use app_core::tokens::{Rgba, Shadow as CssShadow, Theme, font};
use rune::color::srgb_decode;
use rune::tok::{Family, TextStyle};
use rune::{Color, Shadow};

/// An sRGB `Rgba` as a Rune `Color`.
pub fn color(c: Rgba) -> Color {
    Color { r: srgb_decode(c.r), g: srgb_decode(c.g), b: srgb_decode(c.b), a: c.a }
}

/// `#rrggbb` as a Rune `Color`.
pub fn hex(rgb: u32) -> Color {
    color(Rgba::hex(rgb))
}

/// One CSS box-shadow layer as a Rune `Shadow`.
pub fn shadow(s: &CssShadow) -> Shadow {
    Shadow { x: s.dx, y: s.dy, blur: s.blur, spread: s.spread, color: color(s.color), inset: s.inset }
}

/// Every colour the launcher draws with, for one theme (`index.css` `:root` and its light override).
#[derive(Clone, Copy, Debug)]
pub struct Pal {
    pub dark: bool,
    pub bg: Color,
    pub border: Color,
    pub sep: Color,
    pub text: Color,
    pub text_2: Color,
    pub text_3: Color,
    pub sel: Color,
    pub kbd: Color,
    pub kbd_border: Color,
    pub footer: Color,
    pub panel: Color,
    pub card: Color,
    pub accent: Color,
    pub green: Color,
    pub red: Color,
    /// `.kbd` border, `color-mix(text 24%, transparent)`.
    pub keycap_border: Color,
    /// `.kbd` text, `color-mix(text 72%, transparent)`.
    pub keycap_text: Color,
    /// `.footer-sep`.
    pub footer_sep: Color,
    /// `.searchbar input::placeholder`.
    pub placeholder: Color,
    pub shadow: [Shadow; 3],
}

impl Pal {
    pub fn new(dark: bool) -> Pal {
        let t = Theme::pick(dark);
        Pal {
            dark,
            bg: color(t.bg),
            border: color(t.border),
            sep: color(t.sep),
            text: color(t.text),
            text_2: color(t.text_2),
            text_3: color(t.text_3),
            sel: color(t.sel),
            kbd: color(t.kbd),
            kbd_border: color(t.kbd_border),
            footer: color(t.footer),
            panel: color(t.panel),
            card: color(t.card),
            accent: color(t.accent),
            green: color(t.green),
            red: color(t.red),
            keycap_border: color(t.keycap_border()),
            keycap_text: color(t.keycap_text()),
            footer_sep: color(t.footer_sep()),
            placeholder: color(t.placeholder()),
            shadow: [shadow(&t.shadow[0]), shadow(&t.shadow[1]), shadow(&t.shadow[2])],
        }
    }
}

/// The bundled fonts, as `AppSpec::fonts` takes them. Inter Variable is `--font`, Geist Variable
/// `--row-font`, Geist Mono Variable `--mono` (see `app-core::tokens::font`). The Electron app
/// ships `@fontsource-variable/*` as WOFF2, which Rune cannot load; these are the same typefaces
/// as TrueType (Inter 4 variable from the Rune theme assets, Vercel's Geist variable files).
pub const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/InterVariable.ttf"),
    include_bytes!("../assets/fonts/geist.ttf"),
    include_bytes!("../assets/fonts/geist-mono.ttf"),
];

/// `AppSpec::families`: the sans and mono slots.
pub const FAMILIES: (&str, &str) = ("Inter", "Geist Mono");

/// Family names inside the bundled files (`app-core::tokens::font::BUNDLED` are the CSS names).
const GEIST: Family = Family::Named("Geist");

/// `--font` (Inter) text.
pub fn ui(size: f32, weight: u16) -> TextStyle {
    // fontsource's `wght` file has no optical-size axis: Inter at its 14 pt text cut.
    TextStyle::new(size, f32::from(weight)).variations("'opsz' 14")
}

/// `--row-font` (Geist) text: list rows.
pub fn row(size: f32, weight: u16) -> TextStyle {
    TextStyle::new(size, f32::from(weight)).family(GEIST)
}

/// `--mono` (Geist Mono) text: clipboard content.
pub fn mono(size: f32, weight: u16) -> TextStyle {
    TextStyle::new(size, f32::from(weight)).mono()
}

/// Sanity link to the token module so a renamed stack shows up here.
#[allow(dead_code)]
const _: &[&str] = font::BUNDLED.as_slice();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_keeps_alpha_and_decodes_channels() {
        let c = color(Rgba::white(0.09));
        assert!((c.a - 0.09).abs() < 1e-6);
        assert!((c.r - 1.0).abs() < 1e-4);
        let mid = color(Rgba::hex(0x808080));
        assert!(mid.r < 0.25, "sRGB 0.5 is about 0.21 in linear light, got {}", mid.r);
    }

    #[test]
    fn palettes_differ() {
        assert_ne!(Pal::new(true).bg, Pal::new(false).bg);
        assert_eq!(Pal::new(true).accent, Pal::new(false).accent);
    }
}
