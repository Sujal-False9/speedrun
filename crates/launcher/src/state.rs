//! `LauncherState`: everything the launcher window knows (`Launcher.tsx` state plus the data slots).

use std::collections::HashSet;
use std::sync::Arc;

use app_core::clock;
use app_core::favorites::Favorites;
use app_core::usage::Usage;
use focus_engine::{FocusState, FocusSetup};
use notes_model::Note;
use rune::{Image, ImageCache, Live, Pixels, TextEdit};

use crate::data::*;
use crate::forms::{CategoryForm, DropdownState, FocusForm, FormField, PickerState};
use crate::model::*;

/// `RESET_AFTER_MS` (`Launcher.tsx:40`): hidden longer than this resets to the root view.
pub const RESET_AFTER_MS: u64 = app_core::tokens::launcher::RESET_AFTER_MS;
/// `api.toast` clears itself after this long (`Launcher.tsx:104`).
pub const TOAST_MS: i64 = app_core::tokens::launcher::TOAST_MS as i64;
/// The file search debounce (`hooks.ts:55`).
pub const SEARCH_DEBOUNCE_MS: i64 = 70;
/// Debounce for Spotify Web API live search.
const SPOTIFY_SEARCH_DEBOUNCE_MS: i64 = 280;
/// Both double-press confirmations (`recycleConfirmAt`, `clearConfirmAt`).
pub const CONFIRM_MS: i64 = 3000;

/// One entry of the navigation stack.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: ViewId,
    pub params: ViewParams,
    /// A fresh key per push: React remounts the view, so per-view state starts over.
    pub key: u64,
}

/// The Ctrl K Action Panel.
#[derive(Clone, Debug)]
pub struct Panel {
    pub sel: usize,
}

/// A decoded brand image used by the Notes and Focus tiles.
#[derive(Clone)]
pub struct Brand {
    pub notes: Pixels,
    pub focus: Pixels,
    pub speedrun: Pixels,
    pub spotify: Pixels,
}

/// The launcher window's whole state. The `app` crate owns one inside its launcher window and
/// fills the data slots; the view reads them and writes [`Outgoing`] actions to the outbox.
pub struct LauncherState {
    pub(crate) stack: Vec<Entry>,
    next_key: u64,
    /// The search field (`query`). Form views have no search field.
    pub search: TextEdit,
    pub(crate) sel: usize,
    pub(crate) type_filter: usize,
    pub(crate) filter_open: bool,
    pub(crate) show_suggestions: bool,
    pub(crate) window_scale: f32,
    pub(crate) panel: Option<Panel>,
    /// The Action Panel's own filter field.
    pub(crate) panel_query: TextEdit,
    pub(crate) toast: Option<Toast>,
    pub(crate) active: Option<ActiveWindow>,

    pub(crate) apps: Vec<AppEntry>,
    pub(crate) app_px: Vec<Option<Pixels>>,
    pub(crate) running: HashSet<String>,
    pub(crate) clips: Vec<Clip>,
    pub(crate) files: Vec<FileHit>,
    pub(crate) file_px: Vec<Option<Pixels>>,
    pub(crate) files_query: String,
    pub(crate) notes: Vec<Note>,
    /// Decoded `![](url)` images of the notes, by URL (`set_note_image`).
    pub(crate) note_images: std::collections::HashMap<String, Pixels>,
    pub(crate) focus: Option<FocusState>,
    pub(crate) choices: Vec<AppChoice>,
    pub(crate) choice_px: Vec<Option<Pixels>>,
    pub spotify: SpotifyState,
    pub(crate) spotify_art_px: Option<Pixels>,
    pub(crate) spotify_covers: std::collections::HashMap<String, Pixels>,
    spotify_search_due: Option<i64>,
    spotify_search_requested: Option<String>,
    pub usage: Usage,
    pub favorites: Favorites,

    pub(crate) focus_form: FocusForm,
    pub(crate) category_form: CategoryForm,

    outbox: Vec<Outgoing>,
    next_id: u64,
    pending: Vec<(u64, Vec<Effect>)>,
    clock_ms: Option<i64>,
    pub(crate) tz_offset_min: i64,
    dark: Option<bool>,
    search_due: Option<i64>,
    files_requested: Option<(String, usize)>,
    confirm_at: [i64; 2],
    /// Esc pops a sub-view (default back) instead of hiding the launcher.
    pub esc_pops_view: bool,
    pub(crate) scroll_req: Option<String>,
    pub(crate) focus_req: Option<String>,
    pub(crate) brand: Brand,
    /// The form's scroll bar: Chrome draws one on `.form` (`overflow-y: auto`) and Rune has none,
    /// so `form_view` paints it from the viewport's own scroll position.
    pub(crate) form_bar: FormBar,
    pub(crate) speedrun_hover: Option<&'static str>,
    /// Preview only: see [`CaretShow`].
    pub caret: CaretShow,
    _cache: ImageCache,
}

/// Whether the search field draws its text caret. The Electron screenshots caught the blink on or off
/// per scene, so the preview mirrors that to render and compare fairly; the app always uses `Shown`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaretShow {
    #[default]
    Shown,
    Hidden,
    /// Hidden in the light theme only (the Electron light shot caught the caret off).
    HiddenInLight,
}

/// Live values behind the form's scroll bar: the thumb rect in the bar and the bar's opacity
/// (0 while the form fits).
#[derive(Clone)]
pub struct FormBar {
    pub(crate) thumb: Live<[f32; 4]>,
    pub(crate) shown: Live<f32>,
}

fn make_px(icon: &RgbaIcon) -> Option<Pixels> {
    let px = Pixels::new();
    if icon.rgba.len() != icon.width as usize * icon.height as usize * 4 || icon.rgba.is_empty() {
        return None;
    }
    px.set(icon.width, icon.height, icon.rgba.clone());
    Some(px)
}

fn load_brand(cache: &ImageCache, bytes: &'static [u8]) -> Pixels {
    let img: Image = cache.load(bytes);
    let _ = img.wait();
    img.pixels().clone()
}

impl Default for LauncherState {
    fn default() -> Self {
        Self::new()
    }
}

fn notes_pixels() -> &'static Pixels {
    static NOTES: std::sync::OnceLock<Pixels> = std::sync::OnceLock::new();
    NOTES.get_or_init(|| load_brand(&ImageCache::new(Arc::new(|| {})), include_bytes!("../assets/brand/notes-icon.png")))
}

pub fn notes_tile(size: f32) -> rune::El {
    crate::ui::image_tile(notes_pixels(), size, true)
}

impl LauncherState {
    pub fn new() -> LauncherState {
        let cache = ImageCache::new(Arc::new(|| {}));
        let brand = Brand {
            notes: notes_pixels().clone(),
            focus: load_brand(&cache, include_bytes!("../assets/brand/focus-icon.png")),
            speedrun: load_brand(&cache, include_bytes!("../assets/brand/speedrun-icon.png")),
            spotify: load_brand(&cache, include_bytes!("../../dock/assets/spotify.png")),
        };
        let mut search = TextEdit::new("");
        search.focused = true;
        LauncherState {
            stack: vec![Entry { id: ViewId::Root, params: ViewParams::default(), key: 0 }],
            next_key: 1,
            search,
            sel: 0,
            type_filter: 0,
            filter_open: false,
            show_suggestions: true,
            window_scale: 1.0,
            panel: None,
            panel_query: TextEdit::new(""),
            toast: None,
            active: None,
            apps: Vec::new(),
            app_px: Vec::new(),
            running: HashSet::new(),
            clips: Vec::new(),
            files: Vec::new(),
            file_px: Vec::new(),
            files_query: String::new(),
            notes: Vec::new(),
            note_images: std::collections::HashMap::new(),
            focus: None,
            choices: Vec::new(),
            choice_px: Vec::new(),
            spotify: SpotifyState::default(),
            spotify_art_px: None,
            spotify_covers: std::collections::HashMap::new(),
            spotify_search_due: None,
            spotify_search_requested: None,
            usage: Usage::new(),
            favorites: Favorites::new(),
            focus_form: FocusForm::default(),
            category_form: CategoryForm::default(),
            outbox: Vec::new(),
            next_id: 1,
            pending: Vec::new(),
            clock_ms: None,
            tz_offset_min: 0,
            dark: None,
            search_due: None,
            files_requested: None,
            confirm_at: [0, 0],
            esc_pops_view: true,
            scroll_req: None,
            focus_req: None,
            brand,
            caret: CaretShow::Shown,
            form_bar: FormBar { thumb: Live::new([3.0, 18.0, 9.0, 0.0]), shown: Live::new(0.0) },
            speedrun_hover: None,
            _cache: cache,
        }
    }

    // ------------------------------------------------------------------ clock and theme

    /// The launcher clock in milliseconds since the Unix epoch (`Date.now()`).
    pub fn now_ms(&self) -> i64 {
        self.clock_ms.unwrap_or_else(clock::now_ms)
    }

    /// Pins the clock (tests, headless scenes). `None` returns to the wall clock.
    pub fn set_clock(&mut self, ms: Option<i64>) {
        self.clock_ms = ms;
    }

    /// Minutes east of UTC, for `until 5pm` in the duration field.
    pub fn set_local_offset_minutes(&mut self, minutes: i64) {
        self.tz_offset_min = minutes;
    }

    /// Forces the theme; `None` follows the window's system appearance (`prefers-color-scheme`).
    pub fn set_dark(&mut self, dark: Option<bool>) {
        self.dark = dark;
    }

    /// The caret colour of the search field in theme `dark`.
    pub(crate) fn caret_color(&self, dark: bool, text: rune::Color) -> rune::Color {
        match self.caret {
            CaretShow::Hidden => rune::Color::TRANSPARENT,
            CaretShow::HiddenInLight if !dark => rune::Color::TRANSPARENT,
            _ => text,
        }
    }

    pub fn dark_override(&self) -> Option<bool> {
        self.dark
    }

    // ------------------------------------------------------------------ data slots

    /// Installed applications, already sorted by name (`apps:list`).
    pub fn set_apps(&mut self, apps: Vec<AppEntry>) {
        self.app_px = apps.iter().map(|a| a.icon.as_ref().and_then(make_px)).collect();
        self.apps = apps;
    }

    /// Process names (lower case, no `.exe`) that have a visible window, for the running bar.
    pub fn set_running<I: IntoIterator<Item = String>>(&mut self, exes: I) {
        self.running = exes.into_iter().collect();
    }

    /// Clipboard history, newest first (`clipboard:list`).
    pub fn set_clips(&mut self, clips: Vec<Clip>) {
        self.clips = clips;
    }

    /// Answer to a `SearchFiles` request. Shown while `query` is still what is typed; older results
    /// stay on screen until newer ones arrive (`useFileSearch`).
    pub fn set_file_results(&mut self, query: &str, hits: Vec<FileHit>) {
        self.file_px = hits.iter().map(|h| h.icon.as_ref().and_then(make_px)).collect();
        self.files = hits;
        self.files_query = query.trim().to_string();
    }

    /// The notes list. Deleted notes are dropped here.
    /// Hands the preview a decoded note image. The app decodes `rc-image://` files off the UI
    /// thread; `note_image_urls(markdown)` says which a note needs.
    pub fn set_note_image(&mut self, url: &str, image: &RgbaIcon) {
        if let Some(px) = make_px(image) {
            self.note_images.insert(url.to_string(), px);
        }
    }

    pub(crate) fn note_image(&self, url: &str) -> Option<&Pixels> {
        self.note_images.get(url)
    }

    pub fn set_notes(&mut self, notes: Vec<Note>) {
        self.notes = notes.into_iter().filter(|n| !n.is_deleted()).collect();
    }

    /// Focus state: the live session, the last setup, and every category (built-in first).
    pub fn set_focus_state(&mut self, state: FocusState) {
        self.focus = Some(state);
        self.ensure_forms();
    }

    /// Applications a Focus session can name: Start-menu apps plus running processes.
    pub fn set_app_choices(&mut self, choices: Vec<AppChoice>) {
        self.choice_px = choices.iter().map(|c| c.icon.as_ref().and_then(make_px)).collect();
        self.choices = choices;
    }

    /// Loads favourites and usage saved by the app crate.
    pub fn set_persisted(&mut self, favorites: Favorites, usage: Usage) {
        self.favorites = favorites;
        self.usage = usage;
    }

    // ------------------------------------------------------------------ navigation

    pub fn view(&self) -> ViewId {
        self.entry().id
    }

    pub fn entry(&self) -> &Entry {
        // The stack always holds the root view.
        &self.stack[self.stack.len() - 1]
    }

    pub fn stack_len(&self) -> usize {
        self.stack.len()
    }

    pub fn params(&self) -> &ViewParams {
        &self.entry().params
    }

    /// The active window (`api.active`).
    pub fn active(&self) -> Option<&ActiveWindow> {
        self.active.as_ref()
    }

    /// The trimmed query.
    pub fn query(&self) -> &str {
        self.search.text.trim()
    }

    pub fn panel_open(&self) -> bool {
        self.panel.is_some()
    }

    pub fn toast_ref(&self) -> Option<&Toast> {
        self.toast.as_ref()
    }

    pub fn selected_index(&self) -> usize {
        self.sel
    }

    /// `api.push(id, params)`.
    pub fn push(&mut self, id: ViewId, params: ViewParams) {
        let key = self.next_key;
        self.next_key += 1;
        let q = params.query.clone().unwrap_or_default();
        self.stack.push(Entry { id, params, key });
        self.set_query_text(&q);
        self.panel = None;
        self.sel = 0;
        self.after_navigation();
    }

    /// `api.pop()`.
    pub fn pop(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
        self.set_query_text("");
        self.panel = None;
        self.sel = 0;
        self.after_navigation();
    }

    /// `launcher:open-view`: show `[root, view]` with a clean query and no panel.
    pub fn open_view(&mut self, id: ViewId, params: ViewParams) {
        self.panel = None;
        self.set_query_text("");
        let (k0, k1) = (self.next_key, self.next_key + 1);
        self.next_key += 2;
        self.stack = vec![Entry { id: ViewId::Root, params: ViewParams::default(), key: k0 }, Entry { id, params, key: k1 }];
        self.sel = 0;
        let q = self.params().query.clone().unwrap_or_default();
        self.set_query_text(&q);
        self.after_navigation();
    }

    /// `launcher:show` (`native.onShow`): remember the foreground window, close the panel, reset to
    /// the root view when it was hidden for long, and put the caret in the field with its text selected.
    pub fn show(&mut self, info: ShowInfo) {
        self.show_suggestions = true;
        self.filter_open = false;
        self.speedrun_hover = None;
        self.active = info.active.map(|a| ActiveWindow { title: a.title, app: a.app });
        self.panel = None;
        if info.hidden_for_ms > RESET_AFTER_MS {
            let key = self.next_key;
            self.next_key += 1;
            self.stack = vec![Entry { id: ViewId::Root, params: ViewParams::default(), key }];
            self.set_query_text("");
            self.sel = 0;
            self.after_navigation();
        }
        self.focus_field();
    }

    /// Fraction of the standard card size that fits on the current display.
    pub fn set_window_scale(&mut self, scale: f32) {
        if scale.is_finite() && scale > 0.0 {
            self.window_scale = scale.min(1.0);
        }
    }

    pub(crate) fn resting(&self) -> bool {
        false
    }

    /// Focuses the search field (or the first field of a form) and selects its text.
    pub fn focus_field(&mut self) {
        match self.view() {
            ViewId::FocusStart | ViewId::FocusEdit => {
                let f = &mut self.focus_form;
                f.goal.focused = true;
                let n = f.goal.text.len();
                f.goal.set_selection(0, n);
            }
            ViewId::FocusCategory => self.category_form.name.focused = true,
            _ => {
                self.search.focused = true;
                let n = self.search.text.len();
                self.search.set_selection(0, n);
            }
        }
    }

    /// Replaces the search text (a scene or a deep link) and resets the selection.
    pub fn set_query(&mut self, text: &str) {
        self.set_query_text(text);
    }

    pub(crate) fn set_query_text(&mut self, text: &str) {
        let mut e = TextEdit::new(text);
        e.focused = self.search.focused;
        self.search = e;
        self.search_changed();
    }

    /// `setQuery`-driven bookkeeping: selection resets, and a file search is scheduled.
    pub(crate) fn search_changed(&mut self) {
        self.filter_open = false;
        self.sel = 0;
        self.schedule_file_search();
    }

    fn after_navigation(&mut self) {
        self.type_filter = 0;
        self.filter_open = false;
        self.show_suggestions = true;
        self.focus_form = FocusForm::default();
        self.category_form = CategoryForm::default();
        self.ensure_forms();
        if self.view().is_form() {
            self.search.focused = false;
        } else {
            self.search.focused = true;
        }
        self.schedule_file_search();
        match self.view() {
            ViewId::SpotifyNowPlaying => {
                if self.spotify.connected {
                    self.emit(LauncherAction::Spotify(SpotifyCmd::Refresh(SpotifyRefresh::NowPlaying)));
                }
            }
            ViewId::SpotifyLibrary => {
                if self.spotify.connected {
                    self.spotify.library_loading = true;
                    self.emit(LauncherAction::Spotify(SpotifyCmd::Refresh(SpotifyRefresh::Library)));
                }
            }
            ViewId::SpotifyQueue => {
                if self.spotify.connected {
                    self.emit(LauncherAction::Spotify(SpotifyCmd::Refresh(SpotifyRefresh::Queue)));
                }
            }
            ViewId::SpotifyDevices => {
                if self.spotify.connected {
                    self.emit(LauncherAction::Spotify(SpotifyCmd::Refresh(SpotifyRefresh::Devices)));
                }
            }
            ViewId::SpotifyConnect => {
                if !self.spotify.client_id.is_empty() && self.query().is_empty() {
                    let cid = self.spotify.client_id.clone();
                    self.set_query_text(&cid);
                }
            }
            _ => {}
        }
    }

    pub fn set_spotify_state(&mut self, state: SpotifyState) {
        self.spotify_art_px = state
            .playback
            .as_ref()
            .and_then(|p| p.art_bytes.as_ref())
            .map(|b| {
                let img = self._cache.load(b.clone());
                let _ = img.wait();
                img.pixels().clone()
            });
        self.spotify = state;
    }

    pub fn set_spotify_playback(&mut self, playback: Option<SpotifyPlayback>) {
        self.spotify_art_px = playback
            .as_ref()
            .and_then(|p| p.art_bytes.as_ref())
            .map(|b| {
                let img = self._cache.load(b.clone());
                let _ = img.wait();
                img.pixels().clone()
            });
        if let (Some(url), Some(px)) = (
            playback.as_ref().and_then(|p| p.track.as_ref()).and_then(|t| t.art_url.clone()),
            self.spotify_art_px.clone(),
        ) {
            self.spotify_covers.insert(url, px);
        }
        self.spotify.playback = playback;
    }

    pub fn set_spotify_search(
        &mut self,
        query: String,
        artists: Vec<SpotifyArtist>,
        tracks: Vec<SpotifyTrack>,
        albums: Vec<SpotifyAlbum>,
        playlists: Vec<SpotifyPlaylist>,
    ) {
        self.spotify.search_query = query;
        self.spotify.search_loading = false;
        self.spotify.search_artists = artists;
        self.spotify.search_tracks = tracks;
        self.spotify.search_albums = albums;
        self.spotify.search_playlists = playlists;
    }

    pub fn set_spotify_cover(&mut self, url: String, bytes: Vec<u8>) {
        let img = self._cache.load(bytes);
        let _ = img.wait();
        self.spotify_covers.insert(url, img.pixels().clone());
    }

    pub fn set_spotify_library(&mut self, playlists: Vec<SpotifyPlaylist>, liked: Vec<SpotifyTrack>) {
        self.spotify.library_loading = false;
        self.spotify.playlists = playlists;
        self.spotify.liked_tracks = liked;
    }

    pub fn set_spotify_queue(&mut self, queue: Vec<SpotifyTrack>) {
        self.spotify.queue = queue;
    }

    pub fn set_spotify_devices(&mut self, devices: Vec<SpotifyDevice>) {
        self.spotify.devices = devices;
    }

    /// Builds the form of the visible form view once the data it needs is there.
    pub(crate) fn ensure_forms(&mut self) {
        match self.view() {
            ViewId::FocusStart | ViewId::FocusEdit if !self.focus_form.ready => {
                if let Some(state) = &self.focus {
                    let edit = self.view() == ViewId::FocusEdit;
                    let p = self.params().clone();
                    self.focus_form = FocusForm::new(edit, state, p.goal.as_deref(), p.link);
                }
            }
            ViewId::FocusCategory if !self.category_form.ready => {
                if let Some(state) = &self.focus {
                    let p = self.params();
                    let source = p.category_id.as_ref().and_then(|id| state.categories.iter().find(|c| &c.id == id));
                    if p.category_id.is_none() || source.is_some() {
                        let (dup, src) = (p.duplicate, source.cloned());
                        self.category_form = CategoryForm::new(src.as_ref(), dup);
                    }
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------ toast, outbox, pending

    /// `api.toast(text, style)`.
    pub fn toast(&mut self, text: impl Into<String>, style: ToastStyle) {
        let until_ms = self.now_ms() + TOAST_MS;
        self.toast = Some(Toast { text: text.into(), style, until_ms });
    }

    /// Queues `action` and returns the id its reply carries.
    pub(crate) fn emit(&mut self, action: LauncherAction) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.outbox.push(Outgoing { id, action });
        id
    }

    /// Takes everything the view asked for since the last call, oldest first.
    pub fn take_actions(&mut self) -> Vec<Outgoing> {
        std::mem::take(&mut self.outbox)
    }

    /// Whether actions are waiting (so the app knows to drain after a handler).
    pub fn has_actions(&self) -> bool {
        !self.outbox.is_empty()
    }

    /// The app's answer to an action (see [`LauncherAction`]).
    pub fn resolve(&mut self, id: u64, result: Result<Option<String>, String>) {
        let Some(at) = self.pending.iter().position(|(i, _)| *i == id) else {
            if let Err(msg) = result {
                self.toast(msg, ToastStyle::Failure);
            }
            return;
        };
        let (_, then) = self.pending.remove(at);
        match result {
            Err(msg) => self.toast(msg, ToastStyle::Failure),
            Ok(reply) => self.run_then(&then, reply.as_deref()),
        }
    }

    fn run_then(&mut self, effects: &[Effect], reply: Option<&str>) {
        for e in effects {
            let go = match e {
                Effect::ToastReply { prefix, suffix } => {
                    let text = format!("{prefix}{}{suffix}", reply.unwrap_or_default());
                    self.toast(text, ToastStyle::Success);
                    true
                }
                Effect::ToggleResult => {
                    match reply {
                        Some("needs-setup") => self.push(ViewId::FocusStart, ViewParams::default()),
                        Some("started") => self.close(),
                        _ => self.toast("Focus session completed", ToastStyle::Success),
                    }
                    true
                }
                other => self.run_effect(other),
            };
            if !go {
                break;
            }
        }
    }

    // ------------------------------------------------------------------ running actions

    /// `api.close()`.
    pub fn close(&mut self) {
        self.panel = None;
        self.emit(LauncherAction::Hide);
    }

    /// `api.run(action)`: performs the effects in order.
    pub fn run(&mut self, action: &Action) {
        for e in &action.effects {
            if !self.run_effect(e) {
                break;
            }
        }
    }

    /// Returns false to stop the chain (a thrown error or a first press).
    fn run_effect(&mut self, e: &Effect) -> bool {
        match e {
            Effect::Track(id) => {
                let now = self.now_ms();
                self.usage.track_use_at(id, now);
                let usage = self.usage.clone();
                self.emit(LauncherAction::SaveUsage(usage));
            }
            Effect::Emit(a) => {
                self.emit(a.clone());
            }
            Effect::Call { action, then } => {
                let id = self.emit(action.clone());
                if !then.is_empty() {
                    self.pending.push((id, then.clone()));
                }
            }
            Effect::Push(v, p) => self.push(*v, p.clone()),
            Effect::Pop => self.pop(),
            Effect::Close => self.close(),
            Effect::Toast(t, s) => self.toast(t.clone(), *s),
            Effect::ToastReply { .. } | Effect::ToggleResult => {
                // Only meaningful after a reply; a direct run has none.
                self.run_then(std::slice::from_ref(e), None);
            }
            Effect::Fail(m) => {
                self.toast(m.clone(), ToastStyle::Failure);
                return false;
            }
            Effect::NeedActiveWindow => {
                if self.active.is_none() {
                    self.toast("There is no window to move", ToastStyle::Failure);
                    return false;
                }
            }
            Effect::ToggleFavorite(id) => {
                let now_fav = self.favorites.toggle(id);
                let ids = self.favorites.ids().to_vec();
                self.emit(LauncherAction::SaveFavorites(ids));
                self.toast(if now_fav { "Added to Favorites" } else { "Removed from Favorites" }, ToastStyle::Success);
            }
            Effect::MoveFavorite(id, dir) => {
                if self.favorites.move_by(id, *dir) {
                    let ids = self.favorites.ids().to_vec();
                    self.emit(LauncherAction::SaveFavorites(ids));
                }
            }
            Effect::Confirm { slot, message } => {
                let i = match slot {
                    ConfirmSlot::Recycle => 0,
                    ConfirmSlot::ClearClips => 1,
                };
                let now = self.now_ms();
                if now - self.confirm_at[i] > CONFIRM_MS {
                    self.confirm_at[i] = now;
                    self.toast(message.clone(), ToastStyle::Failure);
                    return false;
                }
                self.confirm_at[i] = 0;
            }
            Effect::SubmitFocusForm { edit } => return self.submit_focus_form(*edit),
            Effect::SaveCategory => return self.save_category(),
        }
        true
    }

    fn submit_focus_form(&mut self, edit: bool) -> bool {
        if !self.focus_form.ready {
            return true;
        }
        let setup: FocusSetup = self.focus_form.setup();
        if edit {
            let id = self.emit(LauncherAction::EditFocus(setup));
            self.pending.push((id, vec![Effect::Toast("Focus session updated".into(), ToastStyle::Success), Effect::Pop]));
        } else {
            let action = if self.focus_form.speedrun { LauncherAction::StartSpeedrun } else { LauncherAction::StartFocus(setup) };
            let id = self.emit(action);
            self.pending.push((id, vec![Effect::Close]));
        }
        true
    }

    fn save_category(&mut self) -> bool {
        let form = &self.category_form;
        if !form.ready {
            return true;
        }
        let update = form.is_update();
        let input = focus_engine::CategoryInput {
            id: if update { form.source.as_ref().map(|c| c.id.clone()) } else { None },
            name: form.name.text.clone(),
            icon: form.icon.clone(),
            items: form.items.clone(),
        };
        let id = self.emit(LauncherAction::SaveCategory(input));
        let msg = if update { "Category updated" } else { "Category created" };
        self.pending.push((id, vec![Effect::Toast(msg.into(), ToastStyle::Success), Effect::Pop]));
        true
    }

    // ------------------------------------------------------------------ timers

    /// Schedules the 70 ms debounced file search for the current query (`useFileSearch`).
    pub(crate) fn schedule_file_search(&mut self) {
        if self.view() == ViewId::SpotifySearch {
            self.search_due = None;
            let q = self.query().trim().to_string();
            if q.chars().count() < 2 {
                self.spotify_search_due = None;
                self.spotify_search_requested = None;
                self.spotify.search_loading = false;
                return;
            }
            if self.spotify_search_requested.as_deref() == Some(q.as_str()) {
                self.spotify_search_due = None;
                return;
            }
            self.spotify.search_loading = true;
            self.spotify_search_due = Some(self.now_ms() + SPOTIFY_SEARCH_DEBOUNCE_MS);
            return;
        }
        self.spotify_search_due = None;
        let limit = match self.view() {
            ViewId::Root => 6,
            ViewId::Files => 40,
            _ => {
                self.search_due = None;
                return;
            }
        };
        let q = self.query().to_string();
        if q.chars().count() < 2 {
            self.search_due = None;
            self.files_requested = None;
            return;
        }
        if self.files_requested.as_ref().is_some_and(|(rq, rl)| *rq == q && *rl == limit) {
            self.search_due = None;
            return;
        }
        self.search_due = Some(self.now_ms() + SEARCH_DEBOUNCE_MS);
    }

    /// Advances timers: clears an expired toast and fires a due file search. Returns whether the
    /// visible state changed.
    pub fn tick(&mut self) -> bool {
        let now = self.now_ms();
        let mut changed = false;
        if self.toast.as_ref().is_some_and(|t| now >= t.until_ms) {
            self.toast = None;
            changed = true;
        }
        if self.search_due.is_some_and(|d| now >= d) {
            self.search_due = None;
            let limit = if self.view() == ViewId::Files { 40 } else { 6 };
            let q = self.query().to_string();
            if q.chars().count() >= 2 && matches!(self.view(), ViewId::Root | ViewId::Files) {
                self.files_requested = Some((q.clone(), limit));
                self.emit(LauncherAction::SearchFiles { query: q, limit });
            }
        }
        if self.spotify_search_due.is_some_and(|d| now >= d) {
            self.spotify_search_due = None;
            let q = self.query().trim().to_string();
            if q.chars().count() >= 2 && self.view() == ViewId::SpotifySearch {
                self.spotify_search_requested = Some(q.clone());
                self.emit(LauncherAction::Spotify(SpotifyCmd::Search(q)));
                changed = true;
            }
        }
        changed
    }

    /// Milliseconds until the next timer fires, for the host to wake at.
    pub fn next_wake_ms(&self) -> Option<i64> {
        let now = self.now_ms();
        [self.toast.as_ref().map(|t| t.until_ms), self.search_due, self.spotify_search_due]
            .into_iter()
            .flatten()
            .map(|d| (d - now).max(1))
            .min()
    }

    // ------------------------------------------------------------------ small accessors used by views

    pub(crate) fn focus_state(&self) -> Option<&FocusState> {
        self.focus.as_ref()
    }

    /// The focused field of the open form.
    pub(crate) fn form_focused(&self) -> Option<FormField> {
        match self.view() {
            ViewId::FocusStart | ViewId::FocusEdit => self.focus_form.focused,
            ViewId::FocusCategory => self.category_form.focused,
            _ => None,
        }
    }

    pub(crate) fn dropdown_mut(&mut self, field: FormField) -> Option<&mut DropdownState> {
        match field {
            FormField::Duration => Some(&mut self.focus_form.duration_dd),
            FormField::Mode => Some(&mut self.focus_form.mode_dd),
            FormField::Icon => Some(&mut self.category_form.icon_dd),
            _ => None,
        }
    }

    /// The filter text of a dropdown, for `on_edit` (always a real field).
    pub(crate) fn dropdown_text_mut(&mut self, field: FormField) -> &mut TextEdit {
        match field {
            FormField::Mode => &mut self.focus_form.mode_dd.text,
            FormField::Icon => &mut self.category_form.icon_dd.text,
            _ => &mut self.focus_form.duration_dd.text,
        }
    }

    pub(crate) fn picker_mut(&mut self) -> &mut PickerState {
        match self.view() {
            ViewId::FocusCategory => &mut self.category_form.picker,
            _ => &mut self.focus_form.picker,
        }
    }

    /// The picker's input text, for `on_edit`.
    pub(crate) fn picker_text_mut(&mut self) -> &mut TextEdit {
        &mut self.picker_mut().text
    }

    /// The token list of the open form.
    pub(crate) fn items_mut(&mut self) -> &mut Vec<focus_engine::FocusItem> {
        match self.view() {
            ViewId::FocusCategory => &mut self.category_form.items,
            _ => &mut self.focus_form.items,
        }
    }

    /// Clicking the empty part of the token field focuses its input.
    pub(crate) fn focus_req_picker(&mut self) {
        self.focus_req = Some("picker-input".to_string());
    }
}

