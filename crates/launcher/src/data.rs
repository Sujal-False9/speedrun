//! Data the `app` crate hands to the launcher, and what the launcher hands back.
//!
//! Everything here is plain data (no Rune types, no Win32), so the view and its tests never touch
//! the OS. The `app` crate fills these slots from `win32`, `focus-engine` and `notes-model`.

use focus_engine::{CategoryInput, FocusSetup};

/// A decoded RGBA8 image (an application icon or a file icon), straight alpha, row-major.
#[derive(Clone, Debug, PartialEq)]
pub struct RgbaIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// An installed Start-menu application (`native.ts` `AppEntry`).
#[derive(Clone, Debug, PartialEq)]
pub struct AppEntry {
    /// The AppID `explorer.exe shell:AppsFolder\{id}` takes.
    pub id: String,
    pub name: String,
    /// The executable or shortcut, when known (Show in File Explorer, Copy Path, running bar).
    pub path: Option<String>,
    pub icon: Option<RgbaIcon>,
}

/// One clipboard history entry (`native.ts` `Clip`).
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub id: String,
    pub text: String,
    /// Application the text was copied from; may be empty.
    pub source: String,
    /// Copy time, milliseconds since the Unix epoch.
    pub at: i64,
}

/// One file search result (`native.ts` `FileEntry`).
#[derive(Clone, Debug, PartialEq)]
pub struct FileHit {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub icon: Option<RgbaIcon>,
    /// Files only.
    pub size: Option<u64>,
    /// Last modified, milliseconds since the Unix epoch.
    pub modified: Option<i64>,
}

/// The window that was in front when the launcher opened (`ActiveWindow`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActiveWindow {
    pub title: String,
    pub app: String,
}

/// An application a Focus session can block or allow: a Start-menu app or a running process.
#[derive(Clone, Debug, PartialEq)]
pub struct AppChoice {
    pub name: String,
    /// Lower-case process name without `.exe`; empty when only the name is known.
    pub exe: String,
    pub icon: Option<RgbaIcon>,
}

/// What `LauncherState::show` takes: the `launcher:show` payload (`native.onShow`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShowInfo {
    /// Milliseconds since the launcher was last hidden. Over 90 000 resets to the root view.
    pub hidden_for_ms: u64,
    /// The foreground window captured before the launcher took focus, if any.
    pub active: Option<ActiveWindow>,
}

/// System commands (`native.system`, `helper.ps1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemCmd {
    Lock,
    Sleep,
    /// `SHEmptyRecycleBin`; the view has already asked for the second press.
    Recycle,
    /// Flips the apps and system light/dark theme. The reply carries `light` or `dark`.
    Theme,
    Mute,
    VolumeUp,
    VolumeDown,
}

impl SystemCmd {
    /// The command name `helper.ps1` and `native.system` use.
    pub fn name(self) -> &'static str {
        match self {
            SystemCmd::Lock => "lock",
            SystemCmd::Sleep => "sleep",
            SystemCmd::Recycle => "recycle",
            SystemCmd::Theme => "theme",
            SystemCmd::Mute => "mute",
            SystemCmd::VolumeUp => "vol-up",
            SystemCmd::VolumeDown => "vol-down",
        }
    }
}

/// Everything the launcher asks the `app` crate to do. The view never calls Win32 itself.
///
/// Each is delivered as an [`Outgoing`] with an id. Actions that Electron awaits before showing a
/// toast or closing (`Copy`, `Paste`, the Focus calls, `System`, ...) expect a reply through
/// `LauncherState::resolve(id, Ok(None))`, or `Ok(Some(text))` to override the success toast, or
/// `Err(message)` for a failure toast. Replying to every id is always safe: unknown ids are ignored.
#[derive(Clone, Debug, PartialEq)]
pub enum LauncherAction {
    /// Hide the launcher window (Esc, or after a command that closes it).
    Hide,
    /// `native.openApp(id)`: `explorer.exe shell:AppsFolder\{id}`. The view has hidden first.
    OpenApp(String),
    /// `native.openPath(path)`.
    OpenPath(String),
    /// `native.revealPath(path)`: select the file in Explorer.
    Reveal(String),
    /// `native.openUrl(url)`: https, http or ms-settings only. The view has hidden first.
    OpenUrl(String),
    /// `native.copy(text)`: set the clipboard (and add a history entry with source `Raycast clone`).
    Copy(String),
    /// `native.paste(text)`: copy, hide, restore the target window, send Ctrl+V.
    Paste(String),
    /// `native.snapWindow(layout)`. Reply `Ok(None)` when the helper said `ok`, else
    /// `Err(format!("Could not move the window ({result})"))`. The view has hidden first.
    Snap(String),
    /// `native.system(cmd)`. Lock and Sleep hide first. `Theme` replies `Ok(Some("Switched to {light|dark} mode"))`.
    System(SystemCmd),
    /// `native.dock.toggle()`.
    ToggleDock,
    OpenSpeedrunHistory,
    OpenChat,
    /// Re-center Raycast Rune's own windows on the display under the cursor.
    ResetWindowPosition,
    /// `native.quit()`.
    Quit,
    /// `native.deleteClip(id)`.
    DeleteClip(String),
    /// `native.clearClips()`.
    ClearClips,
    /// Open this note in the Notes window (`native.notes.open`).
    OpenNote(String),
    /// `native.notes.pin(id)` (toggle).
    PinNote(String),
    /// `native.notes.remove(id)`.
    DeleteNote(String),
    /// `native.notes.openNew()`.
    CreateNote,
    /// `native.notes.toggleWindow()`.
    ToggleNotesWindow,
    /// `native.searchFiles(query, limit)`: reply with `LauncherState::set_file_results`.
    SearchFiles { query: String, limit: usize },
    /// `native.focus.start(setup)`. On success the view hides.
    StartFocus(FocusSetup),
    StartSpeedrun,
    /// `native.focus.edit(setup)`. On success the view toasts `Focus session updated` and goes back.
    EditFocus(FocusSetup),
    /// `native.focus.toggle()`. Reply `Ok(Some("needs-setup" | "started" | "stopped"))`:
    /// `needs-setup` pushes the Start form, `started` hides, anything else toasts `Focus session completed`.
    ToggleFocus,
    /// `native.focus.pause(ms)`; `None` is Until I Resume.
    PauseFocus(Option<i64>),
    /// `native.focus.resume()`.
    ResumeFocus,
    /// `native.focus.complete()`.
    CompleteFocus,
    /// `native.focus.saveCategory(input)`.
    SaveCategory(CategoryInput),
    /// `native.focus.deleteCategory(id)`.
    DeleteCategory(String),
    /// Persist the favourites list (`raycast-clone:favorites`).
    SaveFavorites(Vec<String>),
    /// Persist usage (`raycast-clone:usage`).
    SaveUsage(app_core::usage::Usage),
    /// Spotify Player extension actions.
    Spotify(SpotifyCmd),
}

/// Spotify track metadata (Now Playing, Search, Library, Queue).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpotifyTrack {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub art_url: Option<String>,
    pub external_url: Option<String>,
    pub is_liked: bool,
}

/// Spotify artist summary (Search).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpotifyArtist {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub art_url: Option<String>,
    pub external_url: Option<String>,
}

/// Spotify album summary (Search).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpotifyAlbum {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub artist: String,
    pub year: String,
    pub total_tracks: u32,
    pub art_url: Option<String>,
    pub external_url: Option<String>,
}

/// Spotify playlist summary (Search, My Library).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpotifyPlaylist {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub owner: String,
    pub tracks_total: u32,
    pub art_url: Option<String>,
    pub external_url: Option<String>,
}

/// Spotify Connect playback device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpotifyDevice {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub is_active: bool,
    pub volume_percent: Option<u8>,
}

/// Current Spotify playback snapshot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpotifyPlayback {
    pub track: Option<SpotifyTrack>,
    pub is_playing: bool,
    pub progress_ms: u64,
    pub device: Option<String>,
    pub shuffle: bool,
    pub repeat: String,
    pub volume_percent: Option<u8>,
    pub art_bytes: Option<Vec<u8>>,
}

/// All Spotify Player state mirrored into `LauncherState`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpotifyState {
    pub connected: bool,
    pub client_id: String,
    pub auth_in_progress: bool,
    pub playback: Option<SpotifyPlayback>,
    pub search_query: String,
    pub search_loading: bool,
    pub search_artists: Vec<SpotifyArtist>,
    pub search_tracks: Vec<SpotifyTrack>,
    pub search_albums: Vec<SpotifyAlbum>,
    pub search_playlists: Vec<SpotifyPlaylist>,
    pub library_loading: bool,
    pub playlists: Vec<SpotifyPlaylist>,
    pub liked_tracks: Vec<SpotifyTrack>,
    pub queue: Vec<SpotifyTrack>,
    pub devices: Vec<SpotifyDevice>,
}

/// Which Spotify sub-view needs fresh data from the Web API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpotifyRefresh {
    NowPlaying,
    Library,
    Queue,
    Devices,
}

/// Spotify actions the launcher sends to the coordinator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpotifyCmd {
    Connect(String),
    Disconnect,
    Refresh(SpotifyRefresh),
    Search(String),
    PlayPause,
    Next,
    Previous,
    PlayTrack(String),
    PlayContext(String),
    AddToQueue(String),
    LikeCurrent,
    ToggleLike { track_id: String, currently_liked: bool },
    ToggleShuffle,
    CycleRepeat,
    VolumeDelta(i16),
    TransferDevice(String),
}

/// An action plus the id its reply carries (see [`LauncherAction`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Outgoing {
    pub id: u64,
    pub action: LauncherAction,
}

/// Toast colour: the dot in front of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastStyle {
    Success,
    Failure,
}

/// The footer toast (`Launcher.tsx` `Toast`).
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub text: String,
    pub style: ToastStyle,
    /// Milliseconds on the launcher clock at which it clears (2600 ms after it was set).
    pub until_ms: i64,
}
