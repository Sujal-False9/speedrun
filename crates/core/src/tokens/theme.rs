//! The two colour themes: `index.css` `:root` (dark, the default) and the
//! `@media (prefers-color-scheme: light)` override. Every other area reads its colours from here.

use super::color::{Rgba, Shadow};

/// Colour tokens that change with light/dark. CSS variable names are in the field docs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// `--bg`: launcher / notes / dock surface.
    pub bg: Rgba,
    /// `--border`: card and window outlines.
    pub border: Rgba,
    /// `--sep`: thin dividers.
    pub sep: Rgba,
    /// `--text`.
    pub text: Rgba,
    /// `--text-2`: secondary text, icons.
    pub text_2: Rgba,
    /// `--text-3`: tertiary text, placeholders.
    pub text_3: Rgba,
    /// `--sel`: selected / hovered row.
    pub sel: Rgba,
    /// `--kbd`: faint fill (back button, scrollbar thumb, inline code).
    pub kbd: Rgba,
    /// `--kbd-border`.
    pub kbd_border: Rgba,
    /// `--footer`: launcher footer, format bar.
    pub footer: Rgba,
    /// `--panel`: action panel, dropdowns, menus, toasts.
    pub panel: Rgba,
    /// `--card`: faint card fill (inputs, emoji cells, code cards).
    pub card: Rgba,
    /// `--accent`: same in both themes.
    pub accent: Rgba,
    /// `--green`: success dot.
    pub green: Rgba,
    /// `--red`: failure dot, destructive actions.
    pub red: Rgba,
    /// `--shadow`: the launcher card, three layers (first is the 1px ring).
    pub shadow: [Shadow; 3],
}

impl Theme {
    /// `:root` (dark). `color-scheme: dark`.
    pub const DARK: Theme = Theme {
        bg: Rgba::hex(0x191919),
        border: Rgba::white(0.12),
        sep: Rgba::white(0.09),
        text: Rgba::hex(0xf2f2f2),
        text_2: Rgba::hex(0x9b9b9b),
        text_3: Rgba::hex(0x6b6b6b),
        sel: Rgba::white(0.09),
        kbd: Rgba::white(0.06),
        kbd_border: Rgba::white(0.16),
        footer: Rgba::hex(0x202020),
        panel: Rgba::hex(0x232323),
        card: Rgba::white(0.04),
        accent: super::ACCENT,
        green: Rgba::hex(0x59d499),
        red: super::ACCENT,
        shadow: [
            Shadow::ring(1.0, Rgba::black(0.6)),
            Shadow::new(0.0, 16.0, 32.0, Rgba::black(0.45)),
            Shadow::new(0.0, 2.0, 8.0, Rgba::black(0.3)),
        ],
    };

    /// `prefers-color-scheme: light`. `color-scheme: light`. `--accent`, `--green`, `--red` are not overridden.
    pub const LIGHT: Theme = Theme {
        bg: Rgba::hex(0xf4f4f4),
        border: Rgba::black(0.22),
        sep: Rgba::black(0.10),
        text: Rgba::hex(0x161616),
        text_2: Rgba::hex(0x6b6b6b),
        text_3: Rgba::hex(0xa3a3a3),
        sel: Rgba::black(0.12),
        kbd: Rgba::black(0.04),
        kbd_border: Rgba::black(0.18),
        footer: Rgba::hex(0xececec),
        panel: Rgba::hex(0xfbfbfb),
        card: Rgba::black(0.035),
        accent: super::ACCENT,
        green: Rgba::hex(0x59d499),
        red: super::ACCENT,
        shadow: [
            Shadow::ring(1.0, Rgba::black(0.08)),
            Shadow::new(0.0, 16.0, 32.0, Rgba::black(0.18)),
            Shadow::new(0.0, 2.0, 8.0, Rgba::black(0.10)),
        ],
    };

    /// `true` = dark.
    pub const fn pick(dark: bool) -> &'static Theme {
        if dark { &Theme::DARK } else { &Theme::LIGHT }
    }

    /// `.searchbar input::placeholder`: `color-mix(in srgb, var(--text-2) 85%, var(--bg))`.
    pub const fn placeholder(&self) -> Rgba {
        self.text_2.mix(0.85, self.bg)
    }

    /// `.kbd` border: `color-mix(in srgb, var(--text) 24%, transparent)`.
    pub const fn keycap_border(&self) -> Rgba {
        self.text.mix(0.24, Rgba::TRANSPARENT)
    }

    /// `.kbd` text: `color-mix(in srgb, var(--text) 72%, transparent)`.
    pub const fn keycap_text(&self) -> Rgba {
        self.text.mix(0.72, Rgba::TRANSPARENT)
    }

    /// `.footer-sep`: `color-mix(in srgb, var(--text) 22%, transparent)`.
    pub const fn footer_sep(&self) -> Rgba {
        self.text.mix(0.22, Rgba::TRANSPARENT)
    }

    /// `.dock-tool.on` and the dock widget hover border: `color-mix(in srgb, var(--text) 14% | 22%, transparent)`.
    pub const fn text_at(&self, percent: f32) -> Rgba {
        self.text.mix(percent / 100.0, Rgba::TRANSPARENT)
    }

    /// `.note-content .code-card` background: `color-mix(in srgb, var(--text) 6%, var(--bg))`.
    pub const fn code_card(&self) -> Rgba {
        self.text.mix(0.06, self.bg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_values_match_index_css() {
        let t = Theme::DARK;
        assert_eq!(t.bg.to_hex(), "#191919");
        assert_eq!(t.text.to_hex(), "#f2f2f2");
        assert_eq!(t.text_2.to_hex(), "#9b9b9b");
        assert_eq!(t.text_3.to_hex(), "#6b6b6b");
        assert_eq!(t.footer.to_hex(), "#202020");
        assert_eq!(t.panel.to_hex(), "#232323");
        assert_eq!(t.accent.to_hex(), "#d72b16");
        assert_eq!(t.green.to_hex(), "#59d499");
        assert_eq!(t.sel.to_array(), [1.0, 1.0, 1.0, 0.09]);
        assert_eq!(t.kbd.a, 0.06);
        assert_eq!(t.shadow[1].blur, 32.0);
    }

    #[test]
    fn light_values_match_index_css() {
        let t = Theme::LIGHT;
        assert_eq!(t.bg.to_hex(), "#f4f4f4");
        assert_eq!(t.text.to_hex(), "#161616");
        assert_eq!(t.text_2.to_hex(), "#6b6b6b");
        assert_eq!(t.text_3.to_hex(), "#a3a3a3");
        assert_eq!(t.footer.to_hex(), "#ececec");
        assert_eq!(t.panel.to_hex(), "#fbfbfb");
        assert_eq!(t.border.a, 0.22);
        assert_eq!(t.sel.a, 0.12);
        assert_eq!(t.card.a, 0.035);
        assert_eq!(t.shadow[0].color.a, 0.08);
    }

    #[test]
    fn accent_green_red_do_not_change_with_theme() {
        assert_eq!(Theme::DARK.accent, Theme::LIGHT.accent);
        assert_eq!(Theme::DARK.green, Theme::LIGHT.green);
        assert_eq!(Theme::DARK.red, Theme::LIGHT.red);
    }

    #[test]
    fn derived_mixes() {
        let d = Theme::DARK;
        assert!((d.keycap_border().a - 0.24).abs() < 1e-6);
        assert!((d.keycap_text().a - 0.72).abs() < 1e-6);
        assert!((d.footer_sep().a - 0.22).abs() < 1e-6);
        assert!((d.text_at(14.0).a - 0.14).abs() < 1e-6);
        let p = d.placeholder();
        assert!(p.r < d.text_2.r && p.r > d.bg.r);
        // code card is slightly lighter than bg in dark mode, darker in light mode
        assert!(d.code_card().r > d.bg.r);
        assert!(Theme::LIGHT.code_card().r < Theme::LIGHT.bg.r);
    }
}
