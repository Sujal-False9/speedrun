//! Colour and shadow value types used by the tokens.

/// sRGB colour, channels `0.0..=1.0`, straight (not premultiplied) alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const TRANSPARENT: Rgba = Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    /// `#RRGGBB` as `0xRRGGBB`, opaque.
    pub const fn hex(rgb: u32) -> Rgba {
        Rgba {
            r: ((rgb >> 16) & 0xff) as f32 / 255.0,
            g: ((rgb >> 8) & 0xff) as f32 / 255.0,
            b: (rgb & 0xff) as f32 / 255.0,
            a: 1.0,
        }
    }

    /// CSS `rgba(r, g, b, a)` with 0..=255 channels and `a` in 0..=1.
    pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Rgba {
        Rgba { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
    }

    /// `rgba(255, 255, 255, a)`.
    pub const fn white(a: f32) -> Rgba {
        Rgba { r: 1.0, g: 1.0, b: 1.0, a }
    }

    /// `rgba(0, 0, 0, a)`.
    pub const fn black(a: f32) -> Rgba {
        Rgba { r: 0.0, g: 0.0, b: 0.0, a }
    }

    pub const fn with_alpha(self, a: f32) -> Rgba {
        Rgba { a, ..self }
    }

    pub const fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    /// 8-bit channels, rounded.
    pub fn to_u8(self) -> [u8; 4] {
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        [c(self.r), c(self.g), c(self.b), c(self.a)]
    }

    /// `#RRGGBB` (alpha dropped).
    pub fn to_hex(self) -> String {
        let [r, g, b, _] = self.to_u8();
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// CSS `color-mix(in srgb, self p, other)` where `p` is `0.0..=1.0` (the percentage as a fraction).
    /// Interpolation is premultiplied, like the browser: mixing with [`Rgba::TRANSPARENT`] keeps the
    /// colour and scales the alpha (`color-mix(in srgb, var(--text) 24%, transparent)`).
    pub const fn mix(self, p: f32, other: Rgba) -> Rgba {
        let q = 1.0 - p;
        let (wa, wb) = (self.a * p, other.a * q);
        let a = wa + wb;
        if a <= 0.0 {
            return Rgba::TRANSPARENT;
        }
        Rgba {
            r: (self.r * wa + other.r * wb) / a,
            g: (self.g * wa + other.g * wb) / a,
            b: (self.b * wa + other.b * wb) / a,
            a,
        }
    }

    /// Source-over compositing of `self` on an opaque `bg`; the result is opaque. Useful where a
    /// widget API cannot take a translucent colour.
    pub const fn over(self, bg: Rgba) -> Rgba {
        let a = self.a;
        Rgba {
            r: self.r * a + bg.r * (1.0 - a),
            g: self.g * a + bg.g * (1.0 - a),
            b: self.b * a + bg.b * (1.0 - a),
            a: 1.0,
        }
    }
}

impl From<Rgba> for [f32; 4] {
    fn from(c: Rgba) -> Self {
        c.to_array()
    }
}

/// One CSS box-shadow layer: `[inset] dx dy blur spread color`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
    pub inset: bool,
}

impl Shadow {
    /// `dx dy blur color` (spread 0, outer).
    pub const fn new(dx: f32, dy: f32, blur: f32, color: Rgba) -> Shadow {
        Shadow { dx, dy, blur, spread: 0.0, color, inset: false }
    }

    /// `0 0 0 <width> color`: the 1px outline layer.
    pub const fn ring(width: f32, color: Rgba) -> Shadow {
        Shadow { dx: 0.0, dy: 0.0, blur: 0.0, spread: width, color, inset: false }
    }

    /// `inset 0 0 blur spread color`.
    pub const fn inset_glow(blur: f32, spread: f32, color: Rgba) -> Shadow {
        Shadow { dx: 0.0, dy: 0.0, blur, spread, color, inset: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn hex_and_back() {
        let c = Rgba::hex(0x191919);
        assert_eq!(c.to_u8(), [0x19, 0x19, 0x19, 255]);
        assert_eq!(c.to_hex(), "#191919");
        assert_eq!(Rgba::hex(0xff6363).to_hex(), "#ff6363");
        assert_eq!(Rgba::hex(0x0078d4).to_u8(), [0, 0x78, 0xd4, 255]);
    }

    #[test]
    fn rgba_alpha() {
        let c = Rgba::white(0.09);
        assert_eq!(c.to_array(), [1.0, 1.0, 1.0, 0.09]);
        assert_eq!(c.to_u8()[3], 23); // 0.09 * 255 = 22.95
        assert_eq!(Rgba::rgba(85, 198, 145, 0.3).to_u8(), [85, 198, 145, 77]);
        let arr: [f32; 4] = Rgba::black(0.5).into();
        assert_eq!(arr, [0.0, 0.0, 0.0, 0.5]);
    }

    #[test]
    fn mix_with_transparent_scales_alpha_only() {
        let text = Rgba::hex(0xf2f2f2);
        let m = text.mix(0.24, Rgba::TRANSPARENT);
        assert!(near(m.a, 0.24));
        assert!(near(m.r, text.r) && near(m.g, text.g) && near(m.b, text.b));
    }

    #[test]
    fn mix_two_opaque_colours() {
        // color-mix(in srgb, #9b9b9b 85%, #191919)
        let m = Rgba::hex(0x9b9b9b).mix(0.85, Rgba::hex(0x191919));
        assert!(near(m.a, 1.0));
        let expect = (0x9b as f32 * 0.85 + 0x19 as f32 * 0.15) / 255.0;
        assert!(near(m.r, expect));
    }

    #[test]
    fn mix_of_two_transparent_is_transparent() {
        assert_eq!(Rgba::TRANSPARENT.mix(0.5, Rgba::TRANSPARENT), Rgba::TRANSPARENT);
    }

    #[test]
    fn over_composites_on_background() {
        let c = Rgba::white(0.5).over(Rgba::hex(0x000000));
        assert!(near(c.r, 0.5) && near(c.a, 1.0));
    }

    #[test]
    fn const_context() {
        const A: Rgba = Rgba::hex(0x232323).mix(0.5, Rgba::hex(0x000000));
        assert!(near(A.r, 0x23 as f32 / 255.0 * 0.5));
        const S: Shadow = Shadow::ring(1.0, Rgba::black(0.6));
        assert_eq!(S.spread, 1.0);
        assert!(!S.inset && Shadow::inset_glow(120.0, 18.0, Rgba::white(1.0)).inset);
    }
}
