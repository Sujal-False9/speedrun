//! The Productivity Dock: a Game Bar-style overlay (raycast-clone `src/dock/Dock.tsx`,
//! `src/dock/dock.css`, `electron/dock.cjs`). See ../../AGENTS.md.
//!
//! The `app` crate hosts [`dock_view`] in `App::overlay` with [`DockState`]:
//!
//! ```ignore
//! let dock = app.overlay(
//!     rune::OverlaySpec::new("Productivity Dock", display_size, dock::dock_view)
//!         .options(rune::OverlayOptions {
//!             placement: Some(rune::OverlayPlacement::FullScreen),
//!             level: rune::OverlayLevel::AboveStatus,
//!             input: rune::OverlayInput::Regions, // only `El::hit` areas take clicks
//!             keys: rune::KeyPolicy::OnDemand,
//!             prewarm: true,
//!             ..Default::default()
//!         })
//!         .on_key(dock::dock_key)
//!         .on_focus(dock::dock_focus)
//!         .poll(dock::dock_poll),
//!     dock::DockState::new(display_size, saved_geometry_json.as_deref()),
//! );
//! ```
//!
//! On the hotkey: `handle.update(|d, _| d.toggle())`, then show / request keys when
//! `d.mode == DockMode::Overlay`. Every [`DockAction`] the dock emits (queued for
//! [`DockState::take_actions`], or sent to [`DockState::set_sink`]) is the host's to perform;
//! answer with [`DockState::resolve`] for the toast. [`DockAction::Close`] says which mode the
//! dock went to: `Pinned` keeps the overlay shown (click-through outside the pinned widgets),
//! `Hidden` hides it.

mod assets;
mod clock;
mod focus_status;
mod geometry;
mod state;
mod style;
mod view;
mod widgets;

#[cfg(test)]
mod tests;

pub use assets::{FONTS, MONO_FAMILY, ROW_FAMILY};
pub use clock::DockClock;
pub use geometry::{DockGeometry, PerWidget, Pos, STORAGE_KEY, Size, WidgetId};
pub use state::{DockAction, DockMode, DockState, FocusForm, QUICK, Toast, clean_error, dock_focus, dock_key, dock_poll};
pub use view::dock_view;
