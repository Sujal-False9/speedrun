//! `focus-ui`: the Focus Bar, the screen-edge glow and the blocked screen, ported from
//! `raycast-clone/src/focus/{FocusBar,Overlays,fields,model}` + `focus.css` and the window rules
//! of `electron/focus.cjs`. See `../../AGENTS.md`.
//!
//! Each window has a state type and a view the `app` crate hosts as a Rune overlay:
//!
//! | window  | state            | view               | keys               |
//! |---------|------------------|--------------------|--------------------|
//! | bar     | [`FocusBar`]     | [`focus_bar_view`] | none               |
//! | glow    | [`GlowOverlay`]  | [`glow_view`]      | none               |
//! | blocked | [`BlockedScreen`]| [`blocked_view`]   | [`blocked_on_key`] |
//!
//! User actions come out as [`FocusUiAction`]s (through a sink, or `take_actions`). Route them with
//! [`FocusUiAction::route`]: [`Route::Engine`] events go to `focus_engine::Engine::step`, whose
//! effects the host performs (`Glow` → [`GlowOverlay::trigger`], `ShowBlocked` →
//! [`BlockedScreen::show`], `BarToast` → [`FocusBar::show_toast`], `Changed` →
//! [`FocusBar::set_state`]). Views use only the bundled fonts' families ([`FAMILIES`]).

mod action;
mod bar;
mod blocked;
pub mod fields;
mod glow;
pub mod icons;
pub mod model;
pub mod paint;
pub mod window;

pub use action::{ActionSink, FocusUiAction, Route, clamp_bar_move};
pub use bar::{FAMILIES, FocusBar, HasFocusBar, TOAST_MS, WINDOW_SIZE as BAR_WINDOW_SIZE, focus_bar_poll, focus_bar_view, keys as bar_keys};
pub use blocked::{BlockedButton, BlockedScreen, HasBlockedScreen, blocked_on_key, blocked_view, keys as blocked_keys};
pub use glow::{GlowOverlay, HIDE_AFTER_MS as GLOW_HIDE_AFTER_MS, HasGlow, glow_poll, glow_view};
pub use model::{BarFill, MenuItem};

/// The bundled font files, converted from the Electron app's `@fontsource-variable` WOFF2 files
/// (latin subset, variable weight) by `scripts/woff2-to-ttf.cjs`, for `AppSpec::fonts`.
pub const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/InterVariable-latin.ttf"),
    include_bytes!("../assets/fonts/GeistVariable-latin.ttf"),
    include_bytes!("../assets/fonts/GeistMonoVariable-latin.ttf"),
];

#[cfg(test)]
mod tests;
