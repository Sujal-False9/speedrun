//! Views, list items, actions and their effects (`context.ts`, `List.tsx`).
//!
//! The Electron actions are closures. Here an action is a title, a shortcut and a list of
//! [`Effect`]s, which `LauncherState::run` performs. That keeps items plain data that a test can
//! compare, and keeps every OS call behind a [`LauncherAction`].

use focus_engine::FocusLink;
use rune::Icon;

use crate::data::{LauncherAction, ToastStyle};
use app_core::tokens::Rgba;

/// `ViewId` in `context.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ViewId {
    Root,
    Clipboard,
    Emoji,
    Files,
    Notes,
    FocusStart,
    FocusEdit,
    FocusPause,
    FocusCategories,
    FocusCategory,
    SpotifyNowPlaying,
    SpotifySearch,
    SpotifyLibrary,
    SpotifyQueue,
    SpotifyDevices,
    SpotifyConnect,
}

impl ViewId {
    /// The ids `launcher:open-view` accepts (`root clipboard emoji files notes focus-start
    /// focus-edit focus-pause focus-categories focus-category`).
    pub fn parse(id: &str) -> Option<ViewId> {
        Some(match id {
            "root" => ViewId::Root,
            "clipboard" => ViewId::Clipboard,
            "emoji" => ViewId::Emoji,
            "files" => ViewId::Files,
            "notes" => ViewId::Notes,
            "focus-start" => ViewId::FocusStart,
            "focus-edit" => ViewId::FocusEdit,
            "focus-pause" => ViewId::FocusPause,
            "focus-categories" => ViewId::FocusCategories,
            "focus-category" => ViewId::FocusCategory,
            "spotify-now-playing" => ViewId::SpotifyNowPlaying,
            "spotify-search" => ViewId::SpotifySearch,
            "spotify-library" => ViewId::SpotifyLibrary,
            "spotify-queue" => ViewId::SpotifyQueue,
            "spotify-devices" => ViewId::SpotifyDevices,
            "spotify-connect" => ViewId::SpotifyConnect,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ViewId::Root => "root",
            ViewId::Clipboard => "clipboard",
            ViewId::Emoji => "emoji",
            ViewId::Files => "files",
            ViewId::Notes => "notes",
            ViewId::FocusStart => "focus-start",
            ViewId::FocusEdit => "focus-edit",
            ViewId::FocusPause => "focus-pause",
            ViewId::FocusCategories => "focus-categories",
            ViewId::FocusCategory => "focus-category",
            ViewId::SpotifyNowPlaying => "spotify-now-playing",
            ViewId::SpotifySearch => "spotify-search",
            ViewId::SpotifyLibrary => "spotify-library",
            ViewId::SpotifyQueue => "spotify-queue",
            ViewId::SpotifyDevices => "spotify-devices",
            ViewId::SpotifyConnect => "spotify-connect",
        }
    }

    /// `form: true` in `VIEWS`: the view has its own fields, so the search bar has no input.
    pub fn is_form(self) -> bool {
        matches!(self, ViewId::FocusStart | ViewId::FocusEdit | ViewId::FocusCategory)
    }

    /// `VIEWS[id].title` (the footer title).
    pub fn title(self) -> &'static str {
        match self {
            ViewId::Root => "Search",
            ViewId::Clipboard => "Clipboard History",
            ViewId::Emoji => "Search Emoji & Symbols",
            ViewId::Files => "Search Files",
            ViewId::Notes => "Search Notes",
            ViewId::FocusStart => "Start Focus Session",
            ViewId::FocusEdit => "Edit Focus Session",
            ViewId::FocusPause => "Pause Focus Session",
            ViewId::FocusCategories => "Search Focus Categories",
            ViewId::FocusCategory => "Create Focus Category",
            ViewId::SpotifyNowPlaying => "Now Playing",
            ViewId::SpotifySearch => "Search",
            ViewId::SpotifyLibrary => "My Library",
            ViewId::SpotifyQueue => "Queue",
            ViewId::SpotifyDevices => "Switch Device",
            ViewId::SpotifyConnect => "Connect Account",
        }
    }

    /// `VIEWS[id].placeholder`.
    pub fn placeholder(self) -> &'static str {
        match self {
            ViewId::Root => "Search for apps or commands\u{2026}",
            ViewId::Clipboard => "Type to filter entries\u{2026}",
            ViewId::Emoji => "Search emoji\u{2026}",
            ViewId::Files => "Search files and folders\u{2026}",
            ViewId::Notes => "Search notes\u{2026}",
            ViewId::FocusPause => "Search break durations\u{2026}",
            ViewId::FocusCategories => "Search categories\u{2026}",
            ViewId::SpotifyNowPlaying => "Filter playback controls\u{2026}",
            ViewId::SpotifySearch => "Search songs, albums, or playlists on Spotify\u{2026}",
            ViewId::SpotifyLibrary => "Filter your playlists and liked songs\u{2026}",
            ViewId::SpotifyQueue => "Filter upcoming queue\u{2026}",
            ViewId::SpotifyDevices => "Filter Spotify Connect devices\u{2026}",
            ViewId::SpotifyConnect => "Paste your Spotify Client ID and press Enter\u{2026}",
            ViewId::FocusStart | ViewId::FocusEdit | ViewId::FocusCategory => "",
        }
    }
}

/// `ViewParams` in `context.ts`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewParams {
    pub query: Option<String>,
    pub category_id: Option<String>,
    pub duplicate: bool,
    pub goal: Option<String>,
    pub link: Option<FocusLink>,
}

impl ViewParams {
    pub fn query(q: impl Into<String>) -> Self {
        ViewParams { query: Some(q.into()), ..Default::default() }
    }
}

/// What an action does when run, in order. `LauncherState::run` performs them.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// `trackUse(id)`: usage for frecency, saved through `LauncherAction::SaveUsage`.
    Track(String),
    /// A fire-and-forget request to the app crate.
    Emit(LauncherAction),
    /// A request the app answers: `then` runs on success, a failure toast shows on error.
    Call { action: LauncherAction, then: Vec<Effect> },
    /// `api.push(view, params)`.
    Push(ViewId, ViewParams),
    /// `api.pop()`.
    Pop,
    /// `api.close()`: close the panel and hide the launcher.
    Close,
    /// `api.toast(text, style)`.
    Toast(String, ToastStyle),
    /// Throw: a failure toast, and nothing after it runs.
    Fail(String),
    /// `toggleFavorite(id)` with the `Added to Favorites` / `Removed from Favorites` toast.
    ToggleFavorite(String),
    /// `moveFavorite(id, dir)`.
    MoveFavorite(String, i32),
    /// Press twice within 3000 ms: the first press shows `message` as a failure toast and stops.
    Confirm { slot: ConfirmSlot, message: String },
    /// Submit the focus session form (Start or Update).
    SubmitFocusForm { edit: bool },
    /// Save the category form.
    SaveCategory,
    /// Require an active window (window commands): `There is no window to move`.
    NeedActiveWindow,
    /// After a reply: toast `{prefix}{reply}{suffix}` (`Switched to {light|dark} mode`).
    ToastReply { prefix: String, suffix: String },
    /// After a `ToggleFocus` reply: `needs-setup` pushes the Start form, `started` hides, else a toast.
    ToggleResult,
}

/// Which double-press confirmation (`recycleConfirmAt`, `clearConfirmAt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmSlot {
    Recycle,
    ClearClips,
}

/// `Action` in `context.ts`.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub title: String,
    /// `ctrl+shift+c` style combo.
    pub shortcut: Option<&'static str>,
    /// `style: 'destructive'`.
    pub destructive: bool,
    pub effects: Vec<Effect>,
}

impl Action {
    pub fn new(title: impl Into<String>, effects: Vec<Effect>) -> Action {
        Action { title: title.into(), shortcut: None, destructive: false, effects }
    }
    pub fn key(mut self, shortcut: &'static str) -> Action {
        self.shortcut = Some(shortcut);
        self
    }
    pub fn destructive(mut self) -> Action {
        self.destructive = true;
        self
    }
    /// A request the app answers, with the toast shown after it succeeds.
    pub fn call(title: impl Into<String>, action: LauncherAction, then: Vec<Effect>) -> Action {
        Action::new(title, vec![Effect::Call { action, then }])
    }
    /// A request that needs no reply.
    pub fn emit(title: impl Into<String>, action: LauncherAction) -> Action {
        Action::new(title, vec![Effect::Emit(action)])
    }
}

/// The icon of a row.
#[derive(Clone, Debug)]
pub enum RowIcon {
    /// `<Tile icon color />`: a coloured square with a white glyph.
    Tile(&'static Icon, Rgba),
    /// `<ImageTile src=notes-icon />`.
    NotesImage,
    /// `<ImageTile src=focus-icon />`.
    FocusImage,
    /// Speedrun brand mark tile.
    SpeedrunImage,
    /// Spotify brand mark tile.
    SpotifyImage,
    /// Fetched Spotify cover art (square for tracks/albums/playlists, circular for artists).
    SpotifyCover { url: String, circular: bool },
    /// An application: its icon, or the first-letter tile; `running` adds the bar under it.
    App { index: Option<usize>, letter: char, running: bool },
    /// A file's icon (index into the file results) or the blue search tile.
    File { index: usize },
    /// A small muted glyph (the clipboard kind icons).
    Muted(&'static Icon, f32),
    /// `<WindowIcon layout />`.
    Window(&'static str),
}

/// What sits at the right of a row.
#[derive(Clone, Debug, PartialEq)]
pub enum Accessory {
    None,
    Text(String),
    /// `<Shortcut combo="tab" />`.
    Tab,
}

/// A replacement for the default row layout.
#[derive(Clone, Debug, PartialEq)]
pub enum Custom {
    /// The calculator card.
    Calc { expression: String, value: String },
}

/// `ListItem` in `context.ts`.
#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: Option<RowIcon>,
    pub accessory: Accessory,
    pub keywords: Vec<String>,
    pub custom: Option<Custom>,
    pub actions: Vec<Action>,
}

impl Item {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Item {
        Item {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            icon: None,
            accessory: Accessory::None,
            keywords: Vec::new(),
            custom: None,
            actions: Vec::new(),
        }
    }
}

/// `Section` in `context.ts`.
#[derive(Clone, Debug, Default)]
pub struct Section {
    pub title: Option<String>,
    pub items: Vec<Item>,
}

impl Section {
    pub fn new(title: impl Into<String>, items: Vec<Item>) -> Section {
        Section { title: Some(title.into()), items }
    }
}

/// The empty state of a list (`<Empty>`).
#[derive(Clone, Debug)]
pub struct EmptyState {
    pub icon: &'static Icon,
    pub title: String,
    pub text: Option<String>,
}

/// One list view, ready to draw: sections, optional empty state, and the detail pane.
#[derive(Clone, Debug, Default)]
pub struct ListModel {
    /// Sections with at least one item (empty ones are dropped).
    pub sections: Vec<Section>,
    pub empty: Option<EmptyState>,
    /// Whether the view has a detail pane (split layout).
    pub split: bool,
}

impl ListModel {
    pub fn flat(&self) -> Vec<&Item> {
        self.sections.iter().flat_map(|s| s.items.iter()).collect()
    }
    pub fn len(&self) -> usize {
        self.sections.iter().map(|s| s.items.len()).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
