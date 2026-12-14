//! `app-core`: everything the UI crates share that is not UI.
//!
//! See `../../AGENTS.md` for what this crate owns. No `rune` dependency, no file I/O on the UI thread:
//! `store` and `import` do blocking file I/O and are meant to be called from a background thread.
//!
//! | module      | ports                                                                    |
//! |-------------|--------------------------------------------------------------------------|
//! | `tokens`    | colours, sizes, fonts of `index.css`, `dock.css`, `focus.css`, `notes.css` |
//! | `fuzzy`     | `src/lib/fuzzy.ts`                                                       |
//! | `calc`      | `src/lib/calc.ts`                                                        |
//! | `format`    | `src/lib/format.ts`                                                      |
//! | `usage`     | `src/lib/usage.ts`                                                       |
//! | `favorites` | `src/lib/favorites.ts`                                                   |
//! | `emoji`     | `src/data/emojis.ts`                                                     |
//! | `store`     | atomic JSON storage in `%APPDATA%\raycast-rune`                          |
//! | `import`    | read-only loaders for the Electron app's files in `%APPDATA%\raycast-clone` |

pub mod calc;
pub mod clock;
pub mod emoji;
pub mod favorites;
pub mod format;
pub mod fuzzy;
pub mod import;
pub mod store;
pub mod tokens;
pub mod usage;

/// JavaScript's `\s` (and `String.prototype.trim`) whitespace set. Differs from `char::is_whitespace`
/// in two places: U+0085 is not JS whitespace, U+FEFF is.
pub(crate) fn is_js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// JS `String.prototype.trim`.
pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// JS `Math.round` (ties go toward +infinity).
pub(crate) fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_space_matches_ecmascript() {
        assert!(is_js_space('\u{feff}'));
        assert!(is_js_space('\u{a0}'));
        assert!(is_js_space('\u{b}'));
        assert!(!is_js_space('\u{85}'));
        assert!(!is_js_space('a'));
        assert_eq!(js_trim("\u{feff} hi \u{a0}"), "hi");
    }

    #[test]
    fn js_round_ties_go_up() {
        assert_eq!(js_round(0.5), 1.0);
        assert_eq!(js_round(1.5), 2.0);
        assert_eq!(js_round(2.4), 2.0);
        assert_eq!(js_round(-0.5), 0.0);
    }
}
