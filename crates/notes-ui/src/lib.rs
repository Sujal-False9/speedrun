//! `notes-ui`: the Raycast Notes window for the Rune port (see ../../AGENTS.md).
//!
//! The app crate owns the window, storage and the OS; this crate owns what the window shows and
//! does. Wire it up like this:
//!
//! ```ignore
//! let state = NotesState::new(notes_db);                // first load picks the note (N-12)
//! AppSpec { poll: Some(|s, now, tx| { let c = s.poll(now, tx); for a in s.take_actions() { /* … */ } c }), ..AppSpec::new("Raycast Notes", (460.0, 520.0), init, notes_view) }
//! ```
//!
//! Inputs from the app: [`NotesState::set_notes`] (store broadcast), [`NotesState::command_new`],
//! [`NotesState::command_open`], [`NotesState::command_tick`], [`NotesState::insert_images`],
//! [`NotesState::set_image_source`], [`NotesState::set_dock_context`], [`NotesState::on_blur`],
//! `focus_chip`, `accent`, `zoom`, `show_format_bar`, `dark`. Outputs: [`NotesAction`]s from
//! [`NotesState::take_actions`].
//!
//! The editor is the "lighter editor": Markdown source in Rune's `text_input`, styled per line
//! (see [`decor`](crate::decor) for how).

mod actions;
mod cards;
mod chrome;
mod decor;
mod editing;
mod form;
mod glass;
mod html;
mod icons;
mod keys;
mod overlays;
mod palette;
mod raster;
mod state;
mod suggest;
mod tabs;
mod taskdrag;
mod view;
mod widgets;

pub use actions::{actions, is_combo, keycaps, run, Act, ActionItem};
pub use editing::Inline;
pub use glass::{board_options_key, board_options_origin, board_options_view, BoardOptions, BOARD_OPTIONS_MARGIN, BOARD_OPTIONS_SIZE, FIT_MIN_H, FIT_MIN_W};
pub use html::{plain_text, to_html};
pub use state::{FbMenu, FocusChip, FocusLink, GlassPrefs, ImageActionKind, NoteImages, NotesAction, NotesState, ScrollRequest, ZOOMS};
pub use view::notes_view;
pub use tabs::{TabDragPreview, TabDropGeometry, TAB_PREVIEW_SIZE, tab_preview_view};

/// The bundled fonts for `AppSpec::fonts`: Inter Variable (`--font`) and Geist Mono Variable
/// (`--mono`), converted from the Electron app's `@fontsource-variable` WOFF2 files (latin subset,
/// variable weight) by `scripts/woff2-to-ttf.cjs`.
pub const FONTS: &[&[u8]] = &[include_bytes!("../assets/fonts/InterVariable-latin.ttf"), include_bytes!("../assets/fonts/GeistMonoVariable-latin.ttf")];

/// `AppSpec::families` for [`FONTS`]: the names their name tables register (`app_core::tokens::font::UI[1]`
/// and `MONO[1]`).
pub const FAMILIES: (&str, &str) = ("Inter", "Geist Mono");

/// `AppSpec::poll` for a window that shows only the Notes view.
pub fn notes_poll(s: &mut NotesState, now: f64, tx: &mut rune::Tx) -> bool {
    s.poll(now, tx)
}

/// Opens an overlay or menu the way its shortcut does (preview scenes, the app's commands).
pub fn open_browse(s: &mut NotesState) {
    overlays::open_browse(s);
}

/// Ctrl+K.
pub fn open_actions(s: &mut NotesState) {
    overlays::open_actions(s);
}

/// Types `text` at the caret as the field would (scenes and tests that do not drive keys).
pub fn type_text(s: &mut NotesState, text: &str) {
    editing::insert_text(&mut s.edit, text);
    s.touch_now();
}

/// Enter as the editor handles it.
pub fn press_enter(s: &mut NotesState) {
    editing::enter(&mut s.edit);
    s.touch_now();
}

#[cfg(test)]
mod tests;
