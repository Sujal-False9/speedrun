//! Design tokens of the Electron UI, as Rust constants.
//!
//! Ported from `src/index.css` (launcher + shared), `src/dock/dock.css`, `src/focus/focus.css` and
//! `src/notes/notes.css`. Where a later CSS rule overrides an earlier one the **final** value is used.
//! Each constant has the CSS selector and property (or variable name) it came from in a comment.
//!
//! * Sizes are CSS pixels (`f32`). The Electron windows are not DPI-scaled by the page, so 1 px here is
//!   1 logical (DIP) pixel.
//! * Colours are [`Rgba`] with channels in `0.0..=1.0`, sRGB, **not** premultiplied.
//! * Light/dark only differ in [`Theme`] (`index.css` `:root` and the `prefers-color-scheme: light`
//!   block). Everything else is the same in both modes.
//!
//! Areas: [`launcher`] (also the shared list/footer/keycap/action-panel pieces), [`dock`], [`focus`]
//! (launcher forms, Focus Bar, glow, blocked page), [`notes`].

pub mod color;
pub mod dock;
pub mod focus;
pub mod font;
pub mod launcher;
pub mod notes;
pub mod theme;

pub use color::{Rgba, Shadow};
pub use theme::Theme;

/// The product's accent: #D72B16, a red. Every highlight, focus ring, selection and tint that was
/// Raycast's #ff6363 or the Windows blue takes this one value.
pub const ACCENT: Rgba = Rgba::hex(0xD72B16);

/// `--ease-out`: `cubic-bezier(0.23, 1, 0.32, 1)`.
pub const EASE_OUT: [f32; 4] = [0.23, 1.0, 0.32, 1.0];

/// `--radius`: radius of the launcher card and the action panel.
pub const RADIUS: f32 = 10.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_pick() {
        assert_eq!(Theme::pick(true), &Theme::DARK);
        assert_eq!(Theme::pick(false), &Theme::LIGHT);
    }

    #[test]
    fn launcher_window_is_798_by_522() {
        // main.cjs: (750 + 2 * 24) x (474 + 2 * 24)
        assert_eq!(launcher::WINDOW_W + 2.0 * launcher::PAD, 798.0);
        assert_eq!(launcher::WINDOW_H + 2.0 * launcher::PAD, 522.0);
    }
}
