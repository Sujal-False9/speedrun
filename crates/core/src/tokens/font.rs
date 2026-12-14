//! Font stacks and weights. Fonts are bundled locally (no network fonts); the first family that is
//! installed wins, then the next.

/// `--font` (index.css `:root`): UI text.
pub const UI: &[&str] = &["Inter Variable", "Inter", "Segoe UI Variable Text", "Segoe UI", "system-ui", "sans-serif"];

/// `--row-font` (index.css, "User's Figma edits"): list rows, dock, titles. Falls back to `--font`.
pub const ROW: &[&str] = &["Geist Variable", "Geist", "Inter Variable", "Inter", "Segoe UI Variable Text", "Segoe UI", "system-ui", "sans-serif"];

/// `--mono` (index.css, final value): timers, code, key hints.
pub const MONO: &[&str] = &["Geist Mono Variable", "Geist Mono", "Cascadia Code", "Consolas", "ui-monospace", "monospace"];

/// Family names of the bundled fonts, for loading them into the text system.
pub const BUNDLED: [&str; 3] = ["Inter Variable", "Geist Variable", "Geist Mono Variable"];

/// `body { font-size: 14px }`.
pub const BASE_SIZE: f32 = 14.0;

pub const REGULAR: u16 = 400;
pub const MEDIUM: u16 = 500;
pub const SEMIBOLD: u16 = 600;
pub const BOLD: u16 = 700;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacks_start_with_the_bundled_families() {
        assert_eq!(UI[0], BUNDLED[0]);
        assert_eq!(ROW[0], BUNDLED[1]);
        assert_eq!(MONO[0], BUNDLED[2]);
        assert!(ROW.ends_with(UI));
    }
}
