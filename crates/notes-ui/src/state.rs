//! `NotesState`: everything the Notes window shows, and the notes operations of NotesApp.tsx.
//!
//! The state owns a [`NotesDb`] and changes it with `notes-model` (the same rules `notes.cjs`
//! applies in the main process). Every change is also reported as a [`NotesAction`] so the `app`
//! crate can persist and broadcast it without calling back into the store.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use app_core::tokens::Rgba;
use notes_model::{Note, NotesDb};
use rune::{Image, ImageCache, TextEdit, Tx};

use crate::raster::RasterCache;

/// NotesApp.tsx:24 `ZOOMS`.
pub const ZOOMS: [f32; 7] = [0.8, 0.9, 1.0, 1.1, 1.25, 1.4, 1.6];
/// NoteEditor.tsx:19: save 300 ms after the last edit.
pub const SAVE_DEBOUNCE_S: f64 = 0.3;
/// NotesApp.tsx:60: toasts clear after 2200 ms.
pub const TOAST_S: f64 = 2.2;
/// NotesApp.tsx:451: a second Delete All within 4000 ms confirms.
pub const DELETE_ALL_CONFIRM_S: f64 = 4.0;

/// What the Notes window asks of the app. The state has already applied any store change it names.
#[derive(Debug, Clone, PartialEq)]
pub enum NotesAction {
    DropTabOutside { id: String, position: (i32, i32), detach: bool },
    TabDragPreview(Option<crate::tabs::TabDragPreview>),
    /// The open note's Markdown (storage form, `&nbsp;` blanks), 300 ms after the last edit or at
    /// once on a flush (blur, note switch, hide, pin, focus start). `db` already holds it.
    Save { id: String, markdown: String },
    /// Any other change to `db` (create, pin, delete, restore, purge, current note): persist
    /// `notes.json` and broadcast it.
    StoreChanged,
    /// `notes:copy`: plain text, plus HTML for Copy as HTML.
    Copy { text: String, html: Option<String> },
    /// `notes:export`: show the save dialog (`Export Note`, `{Documents}\{title}.md`) and write
    /// the file; call [`NotesState::export_done`] when it was saved.
    Export { title: String, markdown: String },
    /// `notes:pick-images`; answer with [`NotesState::insert_images`].
    PickImages,
    /// A pasted image (PNG bytes); store it and answer with [`NotesState::insert_images`].
    SaveImage { png: Vec<u8> },
    /// Files dropped on the editor; store the images and answer with [`NotesState::insert_images`].
    DropImages { paths: Vec<PathBuf> },
    /// `notes:image-action` on an `rc-image://` URL.
    ImageAction { kind: ImageActionKind, url: String },
    /// `url:open`.
    OpenUrl(String),
    /// `focus:open-start(goal, link)`.
    StartFocus { goal: String, link: Option<FocusLink> },
    /// `focus:open-edit`.
    EditFocus,
    /// `notes:hide`; the state survives.
    Hide,
    /// Persist `raycast-clone:notes-zoom`.
    ZoomChanged(f32),
    /// Persist `raycast-clone:notes-format-bar`.
    FormatBarChanged(bool),
    /// Persist `raycast-clone:notes-glass-prefs` (NotesApp.tsx:546-549).
    GlassChanged(GlassPrefs),
    /// `notes:resize` (notes.cjs:319-325): make the window's content `w` x `h` points, already
    /// clamped to 320 x 220. `done` on the grip's release.
    ResizeTo { w: f32, h: f32, done: bool },
    /// `notes:ignore-mouse` (notes.cjs:313-318): while `on`, the window lets the mouse through
    /// except within 4 points of `hot`, the pinned board's controls, in window points.
    ClickThrough { on: bool, hot: Option<[f32; 4]> },
    /// A pinned board shrinks to fit its content: `Some([w, h])` in points while pinned (sent
    /// again when the content's size changes), `None` once it's no longer pinned, to put the
    /// window back to the size it had before.
    FitToContent(Option<[f32; 2]>),
    /// Show or hide the Board options popover. `anchor` is the options button's rect in window
    /// points; the popover opens below it, outside the board (see `board_options_origin`).
    BoardOptions { open: bool, anchor: Option<[f32; 4]>, prefs: GlassPrefs, dark: Option<bool>, accent: Rgba },
}

/// Xbox Game Bar-style options for a pinned board (NotesApp.tsx:709-727).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlassPrefs {
    /// 0-90 in steps of 5 (the range input's `max={90} step={5}`).
    pub transparency: u8,
    /// Keep text and to-dos solid.
    pub background_only: bool,
    /// Clicks go to the window behind; the pin stays clickable.
    pub click_through: bool,
}

impl Default for GlassPrefs {
    /// Electron starts with click-through off; here a pinned board lets the mouse through by
    /// default, like a pinned Game Bar widget. The switch in Board options turns it off.
    fn default() -> Self {
        GlassPrefs { transparency: 50, background_only: true, click_through: true }
    }
}

impl GlassPrefs {
    pub const MAX_TRANSPARENCY: u8 = 90;
    pub const STEP: u8 = 5;

    /// `loadGlass`: transparency clamped to 0-90.
    pub fn clamped(self) -> GlassPrefs {
        GlassPrefs { transparency: self.transparency.min(Self::MAX_TRANSPARENCY), ..self }
    }

    /// `--glass-bg`: the board's background alpha, `100 - transparency` percent.
    pub fn bg_alpha(self) -> f32 {
        f32::from(100 - self.clamped().transparency) / 100.0
    }

    /// `--glass-content`: 1 with Background only, else `max(0.3, 1 - transparency / 100)`.
    pub fn content_opacity(self) -> f32 {
        if self.background_only { 1.0 } else { (1.0 - f32::from(self.clamped().transparency) / 100.0).max(0.3) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageActionKind {
    QuickLook,
    Copy,
    SaveAs,
}

/// `{ noteId, task? }` handed to Focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusLink {
    pub note_id: String,
    pub task: Option<String>,
}

/// The toolbar focus chip (N-43), set by the app from the Focus state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusChip {
    pub speedrun: bool,
    pub goal: String,
    pub paused: bool,
    /// Remaining (or elapsed) time as `18:20`; not shown while paused.
    pub clock: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Toast {
    pub text: String,
    pub failure: bool,
    pub until: f64,
}

/// Format bar dropdowns (FormatBar.tsx `MenuId`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FbMenu {
    Heading,
    Text,
    List,
}

#[derive(Debug, Clone)]
pub(crate) struct ListState {
    pub query: TextEdit,
    pub sel: usize,
}

impl ListState {
    pub fn new(sel: usize) -> ListState {
        let mut query = TextEdit::new("");
        query.focused = true;
        ListState { query, sel }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Overlay {
    None,
    Browse(ListState),
    Actions(ListState),
    Link(TextEdit),
}

impl Overlay {
    pub fn is_open(&self) -> bool {
        !matches!(self, Overlay::None)
    }
}

/// Slash or emoji menu bookkeeping; what it shows is derived from the text and caret each build.
#[derive(Debug, Clone, Default)]
pub(crate) struct SuggestState {
    pub sel: usize,
    /// The query `sel` belongs to: the selection resets to 0 when it changes (SuggestionMenu.tsx:90).
    pub query: String,
    /// Start offset of a trigger dismissed with Esc.
    pub dismissed: Option<usize>,
}

/// Decoded note images by `rc-image://` URL.
#[derive(Default)]
pub struct NoteImages {
    pub(crate) cache: Option<std::sync::Arc<ImageCache>>,
    pub(crate) resolve: Option<Rc<dyn Fn(&str) -> Option<PathBuf>>>,
    pub(crate) map: RefCell<HashMap<String, Image>>,
    /// Copies with `border-radius: 8px` corners, by URL: the corner radius in source pixels they
    /// were cut at, and the pixels (empty until a worker thread has made them).
    pub(crate) rounded: RefCell<HashMap<String, (u32, rune::Pixels)>>,
}

impl NoteImages {
    /// `img` with its corners rounded `radius` source pixels (notes.css `img { border-radius: 8px }`;
    /// Rune's inline images have no radius). The copy is made off the UI thread (reading back a
    /// large photo's mips takes a while) and lands through the image cache's waker; `None` until
    /// then. Without an image cache the picture is used as it is.
    pub(crate) fn rounded(&self, url: &str, img: &Image, radius: f32) -> Option<rune::Pixels> {
        let Some(cache) = self.cache.clone() else { return Some(img.pixels().clone()) };
        let bits = radius.to_bits();
        if let Some((k, px)) = self.rounded.borrow().get(url)
            && *k == bits
        {
            return (px.size() != (0, 0)).then(|| px.clone());
        }
        let target = rune::Pixels::new();
        let (src, out) = (img.pixels().clone(), target.clone());
        std::thread::spawn(move || {
            if let Some((w, h, mut rgba)) = src.to_rgba() {
                crate::raster::round_corners(&mut rgba, w, h, radius);
                cache.rgba_into(&out, w, h, rgba);
            }
        });
        let mut map = self.rounded.borrow_mut();
        if map.len() > 32 {
            map.clear();
        }
        map.insert(url.to_string(), (bits, target));
        None
    }

    /// Every image and rounded copy asked for has landed.
    pub(crate) fn all_ready(&self) -> bool {
        self.map.borrow().values().all(Image::is_ready) && self.rounded.borrow().values().all(|(_, p)| p.size() != (0, 0))
    }
}

impl NoteImages {
    /// The image for `url`, starting its decode on Rune's image workers the first time (the file
    /// is read there, not on the UI thread).
    pub(crate) fn get(&self, url: &str) -> Option<Image> {
        if let Some(i) = self.map.borrow().get(url) {
            return Some(i.clone());
        }
        let cache = self.cache.as_ref()?;
        let path = self.resolve.as_ref().and_then(|f| f(url))?;
        let img = cache.file(path, 0.0, 2.0);
        let mut map = self.map.borrow_mut();
        if map.len() > 128 {
            map.clear();
        }
        map.insert(url.to_string(), img.clone());
        Some(img)
    }
}

/// A scroll asked for before layout exists (preview scenes): bring the line holding byte `at` to
/// `margin` points below the top of the editor, then put the caret at `caret_after`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollRequest {
    pub at: usize,
    /// 0 = line at the top, 0.5 = centred in the viewport.
    pub align: f32,
    pub margin: f32,
    pub caret_after: usize,
}

/// Everything the Notes window shows. Build with [`NotesState::new`].
pub struct NotesState {
    /// The store, kept in step with the app's `notes.json`.
    pub db: NotesDb,
    pub detached_window: Option<u64>,
    pub(crate) current: Option<String>,
    pub(crate) tabs: Vec<String>,
    pub(crate) tab_bounds: HashMap<String, [f32; 4]>,
    pub(crate) tab_drop: Option<usize>,
    pub(crate) incoming_tab_drop: Option<usize>,
    pub(crate) tab_strip_bounds: Option<[f32; 4]>,
    pub(crate) dragged_tab: Option<String>,
    reveal_tab: bool,
    /// The open note's Markdown in display form (blank paragraphs as empty lines).
    pub edit: TextEdit,
    /// `None`: follow the system theme.
    pub dark: Option<bool>,
    /// `--note-accent` (the Windows accent colour).
    pub accent: Rgba,
    pub zoom: f32,
    pub show_format_bar: bool,
    /// Page class `from-dock` is always on in Electron (NotesApp.tsx:566), so this defaults to true.
    pub from_dock: bool,
    pub focus_chip: Option<FocusChip>,
    pub images: NoteImages,
    /// Epoch milliseconds, for store timestamps and "Opened 2h ago". Tests pin it.
    pub now_ms: fn() -> i64,
    pub(crate) overlay: Overlay,
    pub(crate) fb_menu: Option<FbMenu>,
    pub(crate) suggest: SuggestState,
    pub(crate) toast: Option<Toast>,
    pub(crate) back: Vec<String>,
    pub(crate) forward: Vec<String>,
    pub(crate) previewing_deleted: bool,
    pub(crate) delete_all_at: Option<f64>,
    pub(crate) save_due: Option<f64>,
    pub(crate) dirty: bool,
    pub(crate) clock: f64,
    pub(crate) outbox: Vec<NotesAction>,
    pub(crate) raster: RasterCache,
    pub(crate) scroll: Cell<Option<ScrollRequest>>,
    pub(crate) scroll_seen: Cell<Option<(f32, f32)>>,
    /// The caret before the last input, for `editing::snap_caret`.
    pub(crate) last_caret: usize,
    /// The last build drew an image that was still decoding.
    pub(crate) images_pending: Cell<bool>,
    /// Where the code cards are laid out (their backgrounds and headers draw from it).
    pub(crate) cards: crate::cards::CardGeom,
    /// The code card whose language menu is open.
    pub(crate) code_menu: Option<usize>,
    /// Pinned-board options; the app loads and persists them.
    pub glass: GlassPrefs,
    /// The Board options popover is open.
    pub(crate) glass_menu: bool,
    /// `.glass-controls` as last laid out, in window points.
    pub(crate) glass_hot: Cell<Option<[f32; 4]>>,
    /// The Board options button as last laid out, in window points.
    pub(crate) glass_btn: Cell<Option<[f32; 4]>>,
    /// The click-through state last reported, so it's sent only when it changes.
    pub(crate) click_through_sent: Option<(bool, Option<[i32; 4]>)>,
    /// The window's content size when the resize grip was pressed.
    pub(crate) resize_from: Option<[f32; 2]>,
    /// A pinned board's size for its content, as the last build measured it.
    pub(crate) fit: Cell<Option<[f32; 2]>>,
    /// The fitted size last asked for.
    pub(crate) fit_sent: Option<[i32; 2]>,
    /// The board was glass at the last poll.
    pub(crate) was_glass: bool,
    /// The list row under the pointer and a grip drag in progress.
    pub(crate) task_hover: Option<crate::taskdrag::ListHover>,
    pub(crate) task_drag: Option<crate::taskdrag::ListDrag>,
}

/// A random v4 UUID without a `rand` dependency (std's per-instance SipHash keys are random).
pub(crate) fn new_uuid() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut bytes = [0u8; 16];
    for (i, chunk) in bytes.chunks_mut(8).enumerate() {
        let mut h = RandomState::new().build_hasher();
        h.write_usize(i);
        h.write_i64(app_core::clock::now_ms());
        chunk.copy_from_slice(&h.finish().to_le_bytes());
    }
    notes_model::uuid_v4_from_bytes(bytes)
}

/// How [`NotesState::open`] moves through the back/forward history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Nav {
    Push,
    Back,
    Forward,
}

impl NotesState {
    /// First load (NotesApp.tsx:149-162): reopen the last current note if it is active, else the
    /// first active note, else create one.
    pub fn new(db: NotesDb) -> NotesState {
        let mut s = NotesState {
            db,
            detached_window: None,
            current: None,
            tabs: Vec::new(),
            tab_bounds: HashMap::new(),
            tab_drop: None,
            incoming_tab_drop: None,
            tab_strip_bounds: None,
            dragged_tab: None,
            reveal_tab: false,
            edit: TextEdit::new(""),
            dark: None,
            accent: app_core::tokens::notes::ACCENT_FALLBACK,
            zoom: 1.0,
            show_format_bar: true,
            from_dock: true,
            focus_chip: None,
            images: NoteImages::default(),
            now_ms: app_core::clock::now_ms,
            overlay: Overlay::None,
            fb_menu: None,
            suggest: SuggestState::default(),
            toast: None,
            back: Vec::new(),
            forward: Vec::new(),
            previewing_deleted: false,
            delete_all_at: None,
            save_due: None,
            dirty: false,
            clock: 0.0,
            outbox: Vec::new(),
            raster: RasterCache::default(),
            scroll: Cell::new(None),
            scroll_seen: Cell::new(None),
            last_caret: 0,
            images_pending: Cell::new(false),
            cards: crate::cards::CardGeom::default(),
            code_menu: None,
            glass: GlassPrefs::default(),
            glass_menu: false,
            glass_hot: Cell::new(None),
            glass_btn: Cell::new(None),
            click_through_sent: None,
            resize_from: None,
            fit: Cell::new(None),
            fit_sent: None,
            was_glass: false,
            task_hover: None,
            task_drag: None,
        };
        let id = match s.db.initial_note_id().map(str::to_string) {
            Some(id) => id,
            None => s.create_note(),
        };
        s.set_current(&id);
        s
    }

    /// Drains what the window asked for since the last call.
    pub fn take_actions(&mut self) -> Vec<NotesAction> {
        std::mem::take(&mut self.outbox)
    }

    /// Note images: `cache` decodes, `resolve` maps an `rc-image://` URL to its stored file
    /// (notes.cjs:198-209; only `[a-f0-9-]{36}.{ext}` names should resolve).
    pub fn set_image_source(&mut self, cache: ImageCache, resolve: impl Fn(&str) -> Option<PathBuf> + 'static) {
        self.images.cache = Some(std::sync::Arc::new(cache));
        self.images.resolve = Some(Rc::new(resolve));
        self.images.map.borrow_mut().clear();
        self.images.rounded.borrow_mut().clear();
    }

    /// An already decoded image for `url` (previews and tests without files).
    pub fn insert_decoded_image(&mut self, url: &str, image: Image) {
        self.images.map.borrow_mut().insert(url.to_string(), image);
    }

    pub fn current_id(&self) -> Option<&str> {
        self.current.as_deref()
    }

    pub fn current_note(&self) -> Option<&Note> {
        self.current.as_deref().and_then(|id| self.db.get(id))
    }

    pub(crate) fn read_only(&self) -> bool {
        self.current_note().is_some_and(Note::is_deleted)
    }

    /// The open note in storage form.
    pub fn current_markdown(&self) -> String {
        crate::form::to_storage(&self.edit.text)
    }

    /// `!currentMarkdown().replace(/&nbsp;/g, '').trim()`.
    pub(crate) fn current_blank(&self) -> bool {
        notes_model::is_blank_markdown(&self.edit.text)
    }

    pub(crate) fn emit(&mut self, a: NotesAction) {
        self.outbox.push(a);
    }

    /// NotesApp.tsx:543: a pinned note that isn't in Recently Deleted shows as a see-through board.
    pub fn is_glass(&self) -> bool {
        !self.read_only() && self.current_note().is_some_and(Note::is_pinned)
    }

    /// NotesApp.tsx:550: `glass && clickThrough && !glassMenuOpen && !overlay`.
    pub fn click_through(&self) -> bool {
        self.is_glass() && self.glass.click_through && !self.glass_menu && !self.overlay.is_open()
    }

    /// Opens or closes the Board options popover (`GlassSettings` `set`). It shows in an overlay
    /// of its own beside the board, which the app places from the options button's rect.
    pub(crate) fn set_glass_menu(&mut self, open: bool) {
        if open == self.glass_menu {
            return;
        }
        self.glass_menu = open;
        let anchor = self.glass_btn.get();
        self.emit(NotesAction::BoardOptions { open, anchor, prefs: self.glass, dark: self.dark, accent: self.accent });
    }

    /// The app closed the popover (a press elsewhere, Escape in it).
    pub fn board_options_closed(&mut self) {
        self.glass_menu = false;
    }

    /// Asks for the pinned board's fitted size when it changes by more than 2 points, and for
    /// the old size back once the note isn't pinned.
    pub(crate) fn sync_fit(&mut self) {
        let glass = self.is_glass();
        if glass != self.was_glass {
            self.was_glass = glass;
            self.fit_sent = None;
            if !glass {
                self.fit.set(None);
                self.set_glass_menu(false);
                self.emit(NotesAction::FitToContent(None));
                return;
            }
        }
        if !glass {
            return;
        }
        let Some([w, h]) = self.fit.get() else { return };
        let k = [w.round() as i32, h.round() as i32];
        if self.fit_sent.is_none_or(|o| (o[0] - k[0]).abs() > 2 || (o[1] - k[1]).abs() > 2) {
            self.fit_sent = Some(k);
            self.emit(NotesAction::FitToContent(Some([w, h])));
        }
    }

    /// Reports click-through and the controls' rect when either changed (NotesApp.tsx:552-561).
    pub(crate) fn sync_click_through(&mut self) {
        let on = self.click_through();
        let hot = self.glass_hot.get();
        let key = (on, hot.map(|r| r.map(|v| v.round() as i32)));
        if self.click_through_sent != Some(key) {
            self.click_through_sent = Some(key);
            self.emit(NotesAction::ClickThrough { on, hot });
        }
    }

    /// `ResizeGrip` (NotesApp.tsx:797-830): the grip's drag grows the window from the size it had
    /// at the press. `window` is the content size the view was built at.
    pub(crate) fn drag_resize(&mut self, d: &rune::Drag, window: [f32; 2]) {
        use app_core::tokens::notes::window as wn;
        let from = match d.phase {
            rune::Phase::Down => {
                self.resize_from = Some(window);
                return;
            }
            _ => self.resize_from.unwrap_or(window),
        };
        let done = matches!(d.phase, rune::Phase::Up);
        if done {
            self.resize_from = None;
        }
        let (dx, dy) = if done && d.cancelled() { (0.0, 0.0) } else { (d.dx, d.dy) };
        let (min_w, min_h) = if self.is_glass() { (crate::glass::FIT_MIN_W, crate::glass::FIT_MIN_H) } else { (wn::MIN_W, wn::MIN_H) };
        let w = (from[0] + dx).round().max(min_w);
        let h = (from[1] + dy).round().max(min_h);
        self.emit(NotesAction::ResizeTo { w, h, done });
    }

    pub(crate) fn toast(&mut self, text: impl Into<String>, failure: bool) {
        self.toast = Some(Toast { text: text.into(), failure, until: self.clock + TOAST_S });
    }

    /// Scene/preview hook: scroll once the editor has a layout (see [`ScrollRequest`]).
    pub fn request_scroll(&mut self, req: ScrollRequest) {
        self.scroll.set(Some(req));
        self.scroll_seen.set(None);
    }

    /// The format bar dropdown that is open, if any.
    pub fn format_menu(&self) -> Option<FbMenu> {
        self.fb_menu
    }

    pub fn set_format_menu(&mut self, m: Option<FbMenu>) {
        self.fb_menu = m;
    }

    // ------------------------------------------------------------ saving

    /// The text changed: save 300 ms later (NoteEditor.tsx:70-96).
    pub(crate) fn touch(&mut self, tx: &mut Tx) {
        // The row geometry belongs to the previous text layout.
        self.task_hover = None;
        self.task_drag = None;
        if self.read_only() {
            return;
        }
        self.dirty = true;
        self.clock = tx.clock();
        self.save_due = Some(self.clock + SAVE_DEBOUNCE_S);
        tx.wake_after(std::time::Duration::from_millis(300));
    }

    /// `touch` without a `Tx` (state changes made outside a handler).
    pub(crate) fn touch_now(&mut self) {
        if !self.read_only() {
            self.dirty = true;
            self.save_due = Some(self.clock + SAVE_DEBOUNCE_S);
        }
    }

    /// Writes the open note now if it changed (`flushRef.current()`).
    pub fn flush(&mut self) {
        self.save_due = None;
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let Some(id) = self.current.clone() else { return };
        let md = self.current_markdown();
        match self.db.update(&id, &md, (self.now_ms)()) {
            Ok(u) if u.changed => self.emit(NotesAction::Save { id, markdown: md }),
            Ok(_) => {}
            Err(e) => self.toast(e.to_string(), true),
        }
    }

    /// Frame hook (`AppSpec::poll`): due saves, toast expiry, images that finished decoding and a
    /// pending [`ScrollRequest`]. True when something visible changed.
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        self.clock = now;
        if std::mem::take(&mut self.reveal_tab) && let Some(id) = &self.current {
            tx.scroll_into_view_in("note-tabs", format!("note-tab-{id}"));
        }
        self.sync_click_through();
        self.sync_fit();
        let mut changed = false;
        if let Some(due) = self.save_due {
            if now + 1e-6 >= due { self.flush(); } else { tx.wake_at(due); }
        }
        if self.toast.as_ref().is_some_and(|t| now >= t.until) {
            self.toast = None;
            changed = true;
        }
        if let Some(t) = &self.toast {
            tx.wake_at(t.until);
        }
        if self.delete_all_at.is_some_and(|t| now - t > DELETE_ALL_CONFIRM_S) {
            self.delete_all_at = None;
        }
        if self.images_pending.get() && self.images.all_ready() {
            self.images_pending.set(false);
            changed = true;
        }
        if let (Some(req), Some((y, _))) = (self.scroll.get(), self.scroll_seen.get()) {
            tx.scroll_to_instant("note-scroll", 0.0, y.max(0.0));
            self.scroll.set(None);
            self.scroll_seen.set(None);
            self.edit.set_caret(req.caret_after.min(self.edit.text.len()));
            self.last_caret = self.edit.focus;
            changed = true;
        }
        crate::cards::measure(self, tx);
        changed
    }

    /// Reads where a requested scroll's line is (the caret was put on it) and the scroll offset
    /// that brings it into place; `poll` applies it on the next frame.
    pub(crate) fn measure_scroll(&self, cx: &mut rune::Cx<NotesState>) {
        let Some(req) = self.scroll.get() else { return };
        if self.scroll_seen.get().is_some() {
            return;
        }
        let (Some([_, y, _, h]), Some([_, vh])) = (cx.caret("note-editor"), cx.layout_size("note-scroll")) else { return };
        let top = app_core::tokens::notes::toolbar::HEIGHT;
        let content_y = y - top;
        let target = content_y - req.margin - req.align * (vh - h - 2.0 * req.margin);
        self.scroll_seen.set(Some((target, h)));
    }

    /// The window lost focus: save now (NotesApp.tsx:203-212).
    pub fn on_blur(&mut self) {
        self.end_tab_drag();
        self.task_hover = None;
        self.task_drag = None;
        self.flush();
    }

    // ------------------------------------------------------------ app hooks

    /// The store changed elsewhere (`notes:changed`, NotesApp.tsx:164-176).
    pub fn set_notes(&mut self, db: NotesDb) {
        self.db = db;
        self.prune_tabs();
        let Some(id) = self.current.clone() else { return };
        match self.db.get(&id).cloned() {
            Some(n) if !n.is_deleted() || self.previewing_deleted => {
                // Changed elsewhere (a task ticked from Focus): show it unless we hold unsaved typing.
                if !self.dirty && crate::form::to_display(&n.markdown) != self.edit.text {
                    let focused = self.edit.focused;
                    let caret = self.edit.focus.min(n.markdown.len());
                    self.load_editor(&n.markdown, focused);
                    self.edit.set_caret(caret);
                }
            }
            _ => {
                let next = self.db.sorted().first().map(|n| n.id.clone());
                let id = next.unwrap_or_else(|| self.create_note());
                self.set_current(&id);
            }
        }
    }

    /// `notes:command {type: 'new'}` (NotesApp.tsx:178-201).
    pub fn command_new(&mut self) {
        self.new_note();
    }

    /// `notes:command {type: 'open', id}`.
    pub fn command_open(&mut self, id: &str) {
        self.open(id, Nav::Push);
    }

    /// `notes:command {type: 'tick', id, task}` (N-44).
    pub fn command_tick(&mut self, id: &str, task: &str) {
        if self.current.as_deref() == Some(id) && !self.read_only() {
            if let Some(e) = notes_model::find_task_by_text(&self.edit.text, task).and_then(|l| notes_model::toggle_task_at_line(&self.edit.text, l)) {
                crate::editing::apply(&mut self.edit, &e);
                self.dirty = true;
                self.flush();
                self.toast(format!("Done: {task}"), false);
            }
            return;
        }
        if self.db.get(id).is_some_and(|n| !n.is_deleted()) && self.db.tick_task(id, task, (self.now_ms)()) {
            self.emit(NotesAction::StoreChanged);
        }
    }

    /// Answer to `PickImages`, `SaveImage` and `DropImages`: the stored `rc-image://` URLs and how
    /// many files failed (NotesApp.tsx:223-259). Images go in as block lines at the caret.
    pub fn insert_images(&mut self, urls: &[String], failed: usize, picker: bool) {
        if !urls.is_empty() && !self.read_only() {
            let (a, b) = self.edit.range();
            let t = &self.edit.text;
            let at_line_start = a == 0 || t.as_bytes().get(a - 1) == Some(&b'\n');
            let at_line_end = b == t.len() || t.as_bytes().get(b) == Some(&b'\n');
            let mut ins = String::new();
            if !at_line_start {
                ins.push('\n');
            }
            let lines: Vec<String> = urls.iter().map(|u| format!("![]({u})")).collect();
            ins.push_str(&lines.join("\n"));
            if !at_line_end || b == t.len() {
                ins.push('\n');
            }
            let e = notes_model::Edit { range: a..b, insert: ins, caret: None };
            crate::editing::apply(&mut self.edit, &e);
            self.edit.focused = true;
            self.touch_now();
        }
        if failed > 0 {
            let s = if failed == 1 { "" } else { "s" };
            let msg = if picker {
                format!("{failed} image{s} couldn't be added")
            } else {
                format!("{failed} image{s} couldn't be added (JPG, PNG, GIF, WebP, AVIF or BMP up to 20 MiB)")
            };
            self.toast(msg, true);
        }
    }

    /// The export dialog saved the file (NotesApp.tsx:420).
    pub fn export_done(&mut self) {
        self.toast("Note exported", false);
    }

    /// A failure the app hit while running an action, as a failure toast (`errorMessage(err)`).
    pub fn show_error(&mut self, message: &str) {
        self.toast(message.to_string(), true);
    }

    /// `notes:dock-context`.
    pub fn set_dock_context(&mut self, from_dock: bool) {
        self.from_dock = from_dock;
    }

    // ------------------------------------------------------------ notes operations

    pub(crate) fn create_note(&mut self) -> String {
        match self.db.create("", (self.now_ms)(), new_uuid) {
            Ok(c) => {
                self.emit(NotesAction::StoreChanged);
                c.note.id
            }
            Err(e) => {
                self.toast(e.to_string(), true);
                String::new()
            }
        }
    }

    pub(crate) fn load_editor(&mut self, markdown: &str, focus: bool) {
        let mut e = TextEdit::new(crate::form::to_display(markdown));
        // New editors autofocus at the end of the document unless read-only (N-52).
        e.focused = focus;
        let n = e.text.len();
        e.set_caret(n);
        self.edit = e;
        self.task_hover = None;
        self.task_drag = None;
        self.suggest = SuggestState::default();
        self.dirty = false;
        self.save_due = None;
    }

    /// `setCurrent(id)`: open `id` in a fresh editor (fresh undo history), close overlays.
    pub(crate) fn set_current(&mut self, id: &str) {
        let Some(note) = self.db.get(id).cloned() else { return };
        self.prune_tabs();
        if !note.is_deleted() && !self.tabs.iter().any(|tab| tab == id) {
            self.tabs.push(id.to_owned());
        }
        self.reveal_tab = true;
        self.current = Some(id.to_string());
        self.load_editor(&note.markdown, !note.is_deleted());
        if self.db.set_current(Some(id), (self.now_ms)()).is_ok() {
            self.emit(NotesAction::StoreChanged);
        }
        self.overlay = Overlay::None;
        self.fb_menu = None;
        self.code_menu = None;
    }

    /// Switch editors after saving the old note, keeping open tabs in place.
    pub(crate) fn open(&mut self, id: &str, how: Nav) {
        if self.db.get(id).is_none() {
            return;
        }
        let prev = self.current.clone();
        self.previewing_deleted = self.db.get(id).is_some_and(Note::is_deleted);
        if prev.as_deref() == Some(id) {
            self.overlay = Overlay::None;
            self.edit.focused = !self.read_only();
            return;
        }
        self.flush();
        if let Some(prev) = prev {
            if how == Nav::Back {
                self.forward.push(prev);
            } else {
                self.back.push(prev);
                if how == Nav::Push {
                    self.forward.clear();
                }
            }
        }
        self.set_current(id);
    }

    /// NotesApp.tsx:113-125 (N-17): an open blank note is reused, else a new note opens.
    pub(crate) fn new_note(&mut self) {
        let cur_active = self.current_note().is_some_and(|n| !n.is_deleted());
        if cur_active && self.current_blank() {
            self.overlay = Overlay::None;
            self.edit.focused = true;
            return;
        }
        self.add_tab();
    }

    pub(crate) fn add_tab(&mut self) {
        self.flush();
        let id = self.create_note();
        if !id.is_empty() {
            self.open(&id, Nav::Push);
        }
    }

    fn prune_tabs(&mut self) {
        self.tabs.retain(|id| self.db.get(id).is_some_and(|n| !n.is_deleted()));
        self.tab_bounds.retain(|id, _| self.tabs.contains(id));
    }

    pub(crate) fn close_tab(&mut self, id: &str) {
        let Some(index) = self.tabs.iter().position(|tab| tab == id) else { return };
        if self.tabs.len() == 1 && self.current.as_deref() == Some(id) {
            self.hide();
            return;
        }
        self.tabs.remove(index);
        self.tab_bounds.remove(id);
        if self.current.as_deref() == Some(id) {
            let next = self.tabs[index.min(self.tabs.len() - 1)].clone();
            self.open(&next, Nav::Push);
        }
    }

    pub(crate) fn drop_tab_outside(&mut self, id: &str, position: (i32, i32), detach: bool) {
        self.flush();
        self.emit(NotesAction::DropTabOutside { id: id.to_owned(), position, detach });
    }

    pub fn has_other_tabs(&self, id: &str) -> bool {
        self.tabs.len() > 1 && self.tabs.iter().any(|tab| tab == id)
    }

    pub fn finish_tab_transfer(&mut self, id: &str) {
        self.close_tab(id);
    }

    pub fn receive_tab(&mut self, id: &str, index: usize) -> bool {
        if !self.db.get(id).is_some_and(|note| !note.is_deleted()) {
            return false;
        }
        self.open(id, Nav::Push);
        let Some(old) = self.tabs.iter().position(|tab| tab == id) else {
            return false;
        };
        let tab = self.tabs.remove(old);
        let index = if old < index { index - 1 } else { index };
        self.tabs.insert(index.min(self.tabs.len()), tab);
        true
    }

    pub fn tab_drop_geometry(&self) -> Option<crate::tabs::TabDropGeometry> {
        if self.is_glass() || self.read_only() {
            return None;
        }
        Some(crate::tabs::TabDropGeometry {
            strip: self.tab_strip_bounds?,
            midpoints: self.tabs.iter().filter_map(|id| self.tab_bounds.get(id))
                .map(|r| r[0] + r[2] / 2.0).collect(),
        })
    }

    pub fn set_incoming_tab_drop(&mut self, index: Option<usize>) -> bool {
        if self.incoming_tab_drop == index {
            return false;
        }
        self.incoming_tab_drop = index;
        true
    }

    pub(crate) fn cycle_tab(&mut self, reverse: bool) {
        let len = self.tabs.len();
        if len == 0 {
            return;
        }
        let index = self.tabs.iter().position(|id| Some(id.as_str()) == self.current_id());
        let next = index.map_or(if reverse { len - 1 } else { 0 }, |i| {
            (i + if reverse { len - 1 } else { 1 }) % len
        });
        let id = self.tabs[next].clone();
        self.open(&id, Nav::Push);
    }

    /// Go Back / Go Forward (NotesApp.tsx:127-141).
    pub(crate) fn go_history(&mut self, back: bool) {
        loop {
            let next = if back { self.back.pop() } else { self.forward.pop() };
            let Some(id) = next else { break };
            if self.db.get(&id).is_some_and(|n| !n.is_deleted()) {
                self.open(&id, if back { Nav::Back } else { Nav::Forward });
                return;
            }
        }
        self.toast(if back { "No previous note" } else { "No next note" }, true);
    }

    /// `hideWindow()`.
    pub(crate) fn hide(&mut self) {
        self.end_tab_drag();
        self.flush();
        self.overlay = Overlay::None;
        self.emit(NotesAction::Hide);
    }

    /// Pin Note / Unpin Note on the open note (NotesApp.tsx:355-366).
    pub(crate) fn toggle_pin_current(&mut self) {
        let Some(id) = self.current.clone() else { return };
        self.flush();
        match self.db.toggle_pin(&id, (self.now_ms)()) {
            Ok(n) => {
                self.emit(NotesAction::StoreChanged);
                let msg = if n.is_pinned() { "Pinned" } else { "Unpinned" };
                self.toast(msg, false);
            }
            Err(e) => self.toast(e.to_string(), true),
        }
    }

    /// Delete Note (NotesApp.tsx:436-449).
    pub(crate) fn delete_current(&mut self) {
        let Some(id) = self.current.clone() else { return };
        self.flush();
        let had_text = !self.current_blank();
        let next = self.db.sorted().into_iter().find(|n| n.id != id).map(|n| n.id.clone());
        if let Err(e) = self.db.remove(&id, (self.now_ms)()) {
            self.toast(e.to_string(), true);
            return;
        }
        self.emit(NotesAction::StoreChanged);
        self.back.retain(|x| *x != id);
        self.forward.retain(|x| *x != id);
        self.previewing_deleted = false;
        let next = next.unwrap_or_else(|| self.create_note());
        self.set_current(&next);
        self.toast(if had_text { "Moved to Recently Deleted" } else { "Note deleted" }, false);
    }

    /// Delete All Notes: the first run only arms it (NotesApp.tsx:450-466).
    pub(crate) fn delete_all(&mut self) {
        if self.delete_all_at.is_none_or(|t| self.clock - t > DELETE_ALL_CONFIRM_S) {
            self.delete_all_at = Some(self.clock);
            self.toast("Run Delete All Notes again to confirm", true);
            return;
        }
        self.delete_all_at = None;
        self.flush();
        self.db.remove_all((self.now_ms)());
        self.emit(NotesAction::StoreChanged);
        self.back.clear();
        self.forward.clear();
        self.previewing_deleted = false;
        let id = self.create_note();
        self.set_current(&id);
        self.toast("All notes moved to Recently Deleted", false);
    }

    /// Restore Note on a note (Browse or the read-only banner).
    pub(crate) fn restore(&mut self, id: &str) {
        match self.db.restore(id, (self.now_ms)()) {
            Ok(_) => {
                self.emit(NotesAction::StoreChanged);
                if self.current.as_deref() == Some(id) {
                    if !self.tabs.iter().any(|tab| tab == id) {
                        self.tabs.push(id.to_owned());
                    }
                    self.previewing_deleted = false;
                    self.edit.focused = true;
                }
            }
            Err(e) => self.toast(e.to_string(), true),
        }
    }

    /// Delete permanently. If it was the open note, move on like an external delete (N-14).
    pub(crate) fn purge(&mut self, id: &str) {
        if let Err(e) = self.db.purge(id) {
            self.toast(e.to_string(), true);
            return;
        }
        self.prune_tabs();
        self.emit(NotesAction::StoreChanged);
        if self.current.as_deref() == Some(id) {
            self.previewing_deleted = false;
            let next = self.db.sorted().first().map(|n| n.id.clone());
            let next = next.unwrap_or_else(|| self.create_note());
            self.set_current(&next);
        }
    }

    /// Browse's delete: trash an active note, purge a deleted one (NotesApp.tsx:676-686).
    pub(crate) fn browse_delete(&mut self, id: &str) {
        let deleted = self.db.get(id).is_some_and(Note::is_deleted);
        if deleted {
            self.purge(id);
            self.toast("Note deleted permanently", false);
            return;
        }
        if self.current.as_deref() == Some(id) {
            self.flush();
        }
        match self.db.remove(id, (self.now_ms)()) {
            Ok(_) => {
                self.prune_tabs();
                self.emit(NotesAction::StoreChanged);
                if self.current.as_deref() == Some(id) {
                    let next = self.db.sorted().first().map(|n| n.id.clone());
                    let next = next.unwrap_or_else(|| self.create_note());
                    // NotesApp.tsx:164-176 reacts to the broadcast with setCurrent, which closes Browse.
                    self.set_current(&next);
                }
                self.toast("Moved to Recently Deleted", false);
            }
            Err(e) => self.toast(e.to_string(), true),
        }
    }

    /// Browse's pin button on any note.
    pub(crate) fn pin_note(&mut self, id: &str) {
        match self.db.toggle_pin(id, (self.now_ms)()) {
            Ok(_) => self.emit(NotesAction::StoreChanged),
            Err(e) => self.toast(e.to_string(), true),
        }
    }

    /// NotesApp.tsx:213-221. `dir` -1, 0 (Actual Size) or 1.
    pub(crate) fn change_zoom(&mut self, dir: i32) {
        let i = ZOOMS.iter().position(|z| (*z - self.zoom).abs() < 1e-4).unwrap_or(2) as i32;
        let next = if dir == 0 { 1.0 } else { ZOOMS[(i + dir).clamp(0, ZOOMS.len() as i32 - 1) as usize] };
        self.zoom = next;
        self.emit(NotesAction::ZoomChanged(next));
    }

    pub(crate) fn toggle_format_bar(&mut self) {
        self.show_format_bar = !self.show_format_bar;
        self.fb_menu = None;
        self.emit(NotesAction::FormatBarChanged(self.show_format_bar));
    }
}
