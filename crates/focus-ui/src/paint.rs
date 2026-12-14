//! `app-core` tokens to Rune values.
//!
//! Tokens are CSS colours (sRGB, straight alpha); Rune's [`Color`] is linear sRGB. Windows blend in
//! sRGB by default (`srgb_blend`), so a translucent token composites as the browser does.

use app_core::tokens::{Rgba, Shadow as TokenShadow};
use rune::color::srgb_decode;
use rune::{Color, Shadow};

/// A CSS colour as a Rune colour.
pub fn color(c: Rgba) -> Color {
    Color { r: srgb_decode(c.r), g: srgb_decode(c.g), b: srgb_decode(c.b), a: c.a }
}

/// A CSS `box-shadow` layer as a Rune shadow (same blur convention: `blur = 2σ`).
pub fn shadow(s: TokenShadow) -> Shadow {
    Shadow { x: s.dx, y: s.dy, blur: s.blur, spread: s.spread, color: color(s.color), inset: s.inset }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_hex() {
        assert_eq!(color(Rgba::hex(0x191919)).hex(), "#191919ff");
        assert_eq!(color(Rgba::hex(0xff6363)).hex(), "#ff6363ff");
        assert_eq!(color(Rgba::white(0.1)).hex(), "#ffffff1a");
    }
}
