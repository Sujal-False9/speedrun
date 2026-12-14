//! `launcher`: the Raycast clone's launcher UI as a library, ported from `raycast-clone/src/launcher/*`
//! and `src/views/*`.
//!
//! The `app` crate owns the launcher window (a Rune `App` whose state is [`LauncherState`]). It wires:
//!
//! ```ignore
//! let spec = AppSpec {
//!     fonts: launcher::FONTS,
//!     families: launcher::FAMILIES,
//!     poll: Some(launcher::poll),
//!     on_key: Some(launcher::on_key),
//!     ..AppSpec::new("Launcher", (798.0, 522.0), LauncherState::new, launcher::view)
//! };
//! ```
//!
//! then fills the data slots (`set_apps`, `set_clips`, `set_file_results`, `set_notes`,
//! `set_focus_state`, `set_app_choices`, `set_persisted`, `set_running`), calls `show` /
//! `open_view` from the hotkey and tray, and after every window event drains
//! `take_actions` and performs each [`LauncherAction`] (see its docs for who hides the window and
//! which replies are expected through `resolve`). The view never calls Win32.
//!
//! | module    | ports                                                         |
//! |-----------|---------------------------------------------------------------|
//! | `state`   | `Launcher.tsx` state, navigation stack, toast, effects        |
//! | `build`   | `RootView`, `ClipboardView`, `FilesView`, `NotesView`, `FocusViews` lists |
//! | `keys`    | `Launcher.tsx` `onKeyDown`, `List.tsx`, `ActionPanel.tsx`, `fields.tsx` keys |
//! | `view`    | the window, search bar, list, footer, Action Panel            |
//! | `detail`  | the detail pane and the note preview                          |
//! | `form_view`, `forms` | the Focus session and category forms               |
//! | `windows` | `windowLayouts.tsx`                                           |

mod build;
mod chrome;
mod panel;
mod results;
pub mod demo;
mod detail;
mod form_view;
mod forms;
mod icons;
mod icons_data;
mod keys;
mod model;
mod note_preview;
mod state;
mod theme;
mod ui;
mod view;
mod windows;

pub use build::{ClipKind, clip_kind, encode_uri_component, exe_of, format_size, group_thousands, looks_like_url, short_path};
pub use data::{
    ActiveWindow, AppChoice, AppEntry, Clip, FileHit, LauncherAction, Outgoing, RgbaIcon, ShowInfo,
    SpotifyAlbum, SpotifyArtist, SpotifyCmd, SpotifyDevice, SpotifyPlayback, SpotifyPlaylist,
    SpotifyRefresh, SpotifyState, SpotifyTrack, SystemCmd, Toast, ToastStyle,
};
pub use forms::{BREAKS, CategoryForm, DURATIONS, DropdownState, FocusForm, FormField, ICON_CHOICES, LocalNow, PickerState, Suggestion, parse_duration, to_domain};
pub use keys::{combo_matches, key_name};
pub use note_preview::image_urls as note_image_urls;
pub use model::{Accessory, Action, ConfirmSlot, Custom, Effect, EmptyState, Item, ListModel, RowIcon, Section, ViewId, ViewParams};
pub use state::{CONFIRM_MS, CaretShow, Entry, LauncherState, RESET_AFTER_MS, SEARCH_DEBOUNCE_MS, TOAST_MS};
pub use theme::{FAMILIES, FONTS, Pal};
pub use ui::{keycap, raycast_logo, shortcut};
pub use state::notes_tile;
pub use view::{on_key, poll, view};
pub use chrome::{design_view, DESIGN_SIZE};
pub use windows::{Layout, WINDOW_LAYOUTS};

mod data;

/// The launcher window size in points, including the 24 px shadow gutter: 798 x 522.
pub const WINDOW_SIZE: (f32, f32) = (
    app_core::tokens::launcher::WINDOW_W + 2.0 * app_core::tokens::launcher::PAD,
    app_core::tokens::launcher::WINDOW_H + 2.0 * app_core::tokens::launcher::PAD,
);

#[cfg(test)]
mod tests;
