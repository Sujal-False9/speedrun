//! What each UI crate asks for, performed the way main.cjs's IPC handlers do (main.cjs:491-589,
//! dock.cjs:104-118, focus.cjs:545-602, notes.cjs:220-420).

use std::time::Duration;

use app_core::clock::now_ms;
use dock::{DockAction, DockMode};
use focus_engine::{Event, Status};
use focus_ui::{FocusUiAction, Route};
use launcher::{LauncherAction, Outgoing, ViewId, ViewParams};
use notes_ui::{ImageActionKind, NotesAction};

use crate::coord::{Core, NotesMsg, check_len, hub, new_uuid};
use crate::hub;
use crate::storage;

type Reply = Result<Option<String>, String>;

/// `LauncherState::resolve` on the UI thread, then forward whatever that started.
pub fn reply(id: u64, r: Reply) {
    hub().launcher.update(move |s, _| {
        s.resolve(id, r);
        hub::drain_launcher(s);
    });
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Fetches unique Spotify cover art URLs in parallel off the UI thread and pushes each into the launcher.
fn fetch_spotify_covers(sp: std::sync::Arc<crate::spotify::SpotifyClient>, urls: Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    let unique: Vec<String> = urls.into_iter().filter(|u| !u.is_empty() && seen.insert(u.clone())).collect();
    for chunk in unique.chunks(4) {
        let sp = sp.clone();
        let batch = chunk.to_vec();
        std::thread::spawn(move || {
            for url in batch {
                if let Some(bytes) = sp.fetch_cover(&url) {
                    hub().launcher.update(move |s, _| s.set_spotify_cover(url, bytes));
                }
            }
        });
    }
}

/// Runs `f` on a worker thread and replies with its result (Electron awaited these in the IPC
/// handler; here the coordinator stays free).
fn spawn_reply(id: u64, f: impl FnOnce() -> Reply + Send + 'static) {
    std::thread::spawn(move || reply(id, f()));
}

fn icon(i: &win32::Icon) -> launcher::RgbaIcon {
    launcher::RgbaIcon { width: i.width, height: i.height, rgba: i.rgba.clone() }
}

pub fn app_entry(a: &win32::App) -> launcher::AppEntry {
    launcher::AppEntry { id: a.id.clone(), name: a.name.clone(), path: a.path.clone(), icon: a.icon.as_ref().map(icon) }
}

pub fn file_hit(h: win32::FileHit) -> launcher::FileHit {
    launcher::FileHit { name: h.name, path: h.path, dir: h.dir, icon: h.icon.as_deref().map(icon), size: h.size, modified: h.modified.map(|m| m as i64) }
}

/// Start-menu apps plus running processes (focus:running-apps, focus.cjs:577-584).
pub fn app_choices(apps: &[win32::App], running: &[win32::RunningApp]) -> Vec<launcher::AppChoice> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for p in running {
        let exe = p.exe.to_lowercase();
        if exe.is_empty() || focus_engine::rules::is_system(&exe) || !seen.insert(exe.clone()) {
            continue;
        }
        let name = if p.app.is_empty() { p.exe.clone() } else { p.app.clone() };
        out.push(launcher::AppChoice { name, exe, icon: None });
    }
    for a in apps {
        let exe = a
            .path
            .as_deref()
            .filter(|p| p.to_lowercase().ends_with(".exe"))
            .and_then(|p| std::path::Path::new(p).file_stem().map(|s| s.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        if !exe.is_empty() && !seen.insert(exe.clone()) {
            continue;
        }
        out.push(launcher::AppChoice { name: a.name.clone(), exe, icon: a.icon.as_ref().map(icon) });
    }
    out
}

/// main.cjs:538-544 `url:open`: http, https and ms-settings only.
fn check_url(url: &str) -> Result<(), String> {
    check_len(url, 4000)?;
    let scheme = url.split_once(':').map(|(s, _)| s.to_ascii_lowercase()).ok_or_else(|| "Invalid URL".to_string())?;
    if !matches!(scheme.as_str(), "https" | "http" | "ms-settings") {
        return Err("Blocked URL".into());
    }
    Ok(())
}

/// notes.cjs:197-201: only `rc-image://{uuid}.{ext}` names resolve.
pub fn image_name(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("rc-image://")?.trim_end_matches('/');
    let (stem, ext) = rest.rsplit_once('.')?;
    let ok_stem = stem.len() == 36 && stem.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    let ok_ext = matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "bmp");
    (ok_stem && ok_ext).then_some(rest)
}

/// notes.cjs `withFilePaths`: `rc-image://x` becomes the stored file's `file://` URL.
fn with_file_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("rc-image://") {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail[11..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '.')).map_or(tail.len(), |j| j + 11);
        let url = &tail[..end];
        match image_name(url).and_then(storage::image_path) {
            Some(p) => out.push_str(&format!("file:///{}", p.to_string_lossy().replace('\\', "/"))),
            None => out.push_str(url),
        }
        rest = &tail[end..];
        if rest.starts_with('/') && image_name(url).is_some() {
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;

/// notes.cjs `storeImage`: `{uuid}.{ext}` in `note-images`, returns its `rc-image://` URL.
fn store_image(bytes: &[u8], ext: &str) -> Result<String, String> {
    if bytes.len() as u64 > MAX_IMAGE_BYTES {
        return Err("Images can be up to 20 MiB".into());
    }
    let dir = app_core::store::data_dir().ok_or("APPDATA is not set")?.join(storage::NOTE_IMAGES);
    std::fs::create_dir_all(&dir).map_err(err)?;
    let name = format!("{}.{ext}", new_uuid());
    std::fs::write(dir.join(&name), bytes).map_err(err)?;
    Ok(format!("rc-image://{name}"))
}

fn notes_insert(window: Option<u64>, urls: Vec<String>, failed: usize, picker: bool) {
    if let Some(app) = crate::note_windows::app_handle(window) {
        app.update(move |s, _| {
            s.insert_images(&urls, failed, picker);
            hub::drain_notes(s);
        });
    }
}

fn notes_error(window: Option<u64>, msg: impl Into<String>) {
    let msg = msg.into();
    if let Some(app) = crate::note_windows::app_handle(window) {
        app.update(move |s, _| s.show_error(&msg));
    }
}

impl Core {
    // ------------------------------------------------------------------ launcher

    pub(crate) fn launcher_action(&mut self, o: Outgoing) {
        let Outgoing { id, action } = o;
        match action {
            LauncherAction::Hide => {
                self.hide_launcher();
                reply(id, Ok(None));
            }
            LauncherAction::OpenApp(app_id) => {
                if let Err(e) = check_len(&app_id, 1000) {
                    return reply(id, Err(e));
                }
                if !self.apps.iter().any(|a| a.id == app_id) {
                    return reply(id, Err("Unknown application".into()));
                }
                self.hide_launcher();
                let apps = self.apps.clone();
                spawn_reply(id, move || win32::open_app(&apps, &app_id).map(|_| None).map_err(err));
            }
            LauncherAction::OpenPath(p) => {
                if let Err(e) = check_len(&p, 2000) {
                    return reply(id, Err(e));
                }
                if !self.files.as_ref().is_some_and(|f| f.contains(&p)) {
                    return reply(id, Err("Path is not in the index".into()));
                }
                self.hide_launcher();
                spawn_reply(id, move || win32::open_path(&p).map(|_| None).map_err(err));
            }
            LauncherAction::Reveal(p) => {
                if let Err(e) = check_len(&p, 2000) {
                    return reply(id, Err(e));
                }
                let allowed = match &self.files {
                    Some(f) => f.may_reveal(&p),
                    None => {
                        let l = p.to_lowercase();
                        (l.ends_with(".exe") || l.ends_with(".lnk")) && std::path::Path::new(&p).exists()
                    }
                };
                if !allowed {
                    return reply(id, Err("Path is not allowed".into()));
                }
                self.hide_launcher();
                spawn_reply(id, move || win32::reveal_path(&p).map(|_| None).map_err(err));
            }
            LauncherAction::OpenUrl(url) => {
                if let Err(e) = check_url(&url) {
                    return reply(id, Err(e));
                }
                self.hide_launcher();
                spawn_reply(id, move || win32::open_url(&url).map(|_| None).map_err(err));
            }
            LauncherAction::Copy(text) => {
                if let Err(e) = check_len(&text, 100_000) {
                    return reply(id, Err(e));
                }
                let r = win32::copy(&text).map_err(err);
                if r.is_ok() {
                    self.add_clip(&text, "Raycast clone");
                }
                reply(id, r.map(|_| None));
            }
            LauncherAction::Paste(text) => {
                if let Err(e) = check_len(&text, 100_000) {
                    return reply(id, Err(e));
                }
                self.add_clip(&text, "");
                let target = self.target.as_ref().map(|t| t.hwnd);
                self.hide_launcher();
                spawn_reply(id, move || {
                    // main.cjs:519: give the target window a moment to come back.
                    std::thread::sleep(Duration::from_millis(60));
                    win32::paste(&text, target).map(|_| None).map_err(err)
                });
            }
            LauncherAction::Snap(layout) => {
                if let Err(e) = check_len(&layout, 40) {
                    return reply(id, Err(e));
                }
                let Some(l) = win32::Layout::parse(&layout) else { return reply(id, Err("Unknown layout".into())) };
                let Some(hwnd) = self.target.as_ref().map(|t| t.hwnd).filter(|h| !h.is_null()) else {
                    return reply(id, Err("No window to move".into()));
                };
                self.hide_launcher();
                spawn_reply(id, move || match win32::snap(hwnd, l) {
                    win32::SnapOutcome::Ok => Ok(None),
                    other => Err(format!("Could not move the window ({})", other.as_str())),
                });
            }
            LauncherAction::System(cmd) => {
                let Some(c) = win32::SystemCommand::parse(cmd.name()) else { return reply(id, Err("Unknown command".into())) };
                if c.hides_launcher_first() {
                    self.hide_launcher();
                }
                let theme = cmd == launcher::SystemCmd::Theme;
                spawn_reply(id, move || {
                    let out = win32::run_system(c).map_err(err)?;
                    Ok(theme.then(|| format!("Switched to {out} mode")))
                });
            }
            LauncherAction::ToggleDock => {
                self.toggle_dock();
                reply(id, Ok(None));
            }
            LauncherAction::OpenSpeedrunHistory => {
                self.show_speedrun_history(None);
                reply(id, Ok(None));
            }
            LauncherAction::OpenChat => {
                self.hide_launcher();
                // Rune queues dynamic windows on the calling thread. Only the UI
                // thread drains that queue, so open chat in the launcher update.
                hub().launcher.update(move |state, _| {
                    crate::chat::open();
                    state.resolve(id, Ok(None));
                    hub::drain_launcher(state);
                });
            }
            LauncherAction::ResetWindowPosition => {
                self.reset_window_positions();
                reply(id, Ok(Some("Window positions reset to center".into())));
            }
            LauncherAction::Quit => {
                reply(id, Ok(None));
                self.begin_quit();
            }
            LauncherAction::DeleteClip(cid) => {
                if let Err(e) = check_len(&cid, 100) {
                    return reply(id, Err(e));
                }
                self.clips.retain(|c| c.id != cid);
                self.save_clips();
                self.broadcast_clips();
                reply(id, Ok(None));
            }
            LauncherAction::ClearClips => {
                self.clips.clear();
                self.save_clips();
                self.broadcast_clips();
                reply(id, Ok(None));
            }
            LauncherAction::OpenNote(nid) => {
                self.show_notes(Some(NotesMsg::Open(nid)), false);
                reply(id, Ok(None));
            }
            LauncherAction::PinNote(nid) => notes_store(id, move |s, now| s.db.toggle_pin(&nid, now).map(|_| ()).map_err(err)),
            LauncherAction::DeleteNote(nid) => notes_store(id, move |s, now| s.db.remove(&nid, now).map(|_| ()).map_err(err)),
            LauncherAction::CreateNote => {
                self.show_notes(Some(NotesMsg::New), false);
                reply(id, Ok(None));
            }
            LauncherAction::ToggleNotesWindow => {
                self.toggle_notes();
                reply(id, Ok(None));
            }
            LauncherAction::SearchFiles { query, limit } => {
                if let Some(index) = self.files.clone() {
                    std::thread::spawn(move || {
                        let hits = index.search(&query, Some(limit)).unwrap_or_default();
                        hub::send(hub::Cmd::FileResults { query, hits });
                    });
                }
                reply(id, Ok(None));
            }
            LauncherAction::StartFocus(setup) => {
                let r = self.focus(Event::Start(setup)).map(|_| None);
                reply(id, r);
            }
            LauncherAction::StartSpeedrun => crate::note_windows::start_launcher_speedrun(id),
            LauncherAction::EditFocus(setup) => {
                let r = self.focus(Event::Edit(setup)).map(|_| None);
                reply(id, r);
            }
            LauncherAction::ToggleFocus => {
                let r = self.focus(Event::Toggle).map(|e| Core::toggle_outcome(&e).map(str::to_string));
                reply(id, r);
            }
            LauncherAction::PauseFocus(ms) => {
                let r = self.focus(Event::Pause(ms)).map(|_| None);
                reply(id, r);
            }
            LauncherAction::ResumeFocus => {
                let r = self.focus(Event::Resume).map(|_| None);
                reply(id, r);
            }
            LauncherAction::CompleteFocus => {
                let r = self.focus(Event::Complete).map(|_| None);
                reply(id, r);
            }
            LauncherAction::SaveCategory(input) => {
                let r = self.focus(Event::SaveCategory(input)).map(|_| None);
                reply(id, r);
            }
            LauncherAction::DeleteCategory(cid) => {
                let r = self.focus(Event::DeleteCategory(cid)).map(|_| None);
                reply(id, r);
            }
            LauncherAction::SaveFavorites(ids) => {
                self.saver.save_json(storage::FAVORITES, &ids, storage::PREFS_DEBOUNCE);
            }
            LauncherAction::SaveUsage(usage) => {
                self.saver.save_json(storage::USAGE, &usage, storage::PREFS_DEBOUNCE);
            }
            LauncherAction::Spotify(cmd) => {
                use launcher::{SpotifyCmd, SpotifyRefresh};
                let sp = self.spotify.clone();
                match cmd {
                    SpotifyCmd::Connect(client_id) => {
                        hub().launcher.update(|s, _| s.spotify.auth_in_progress = true);
                        std::thread::spawn(move || {
                            let res = sp.connect(&client_id);
                            let state = sp.initial_state();
                            let pb = if res.is_ok() { sp.now_playing().ok().flatten() } else { None };
                            hub().launcher.update(move |s, _| {
                                s.set_spotify_state(state);
                                if pb.is_some() {
                                    s.set_spotify_playback(pb);
                                }
                            });
                            reply(id, res.map(Some));
                        });
                    }
                    SpotifyCmd::Disconnect => {
                        sp.disconnect();
                        let state = sp.initial_state();
                        hub().launcher.update(move |s, _| s.set_spotify_state(state));
                        reply(id, Ok(None));
                    }
                    SpotifyCmd::Refresh(kind) => {
                        std::thread::spawn(move || {
                            match kind {
                                SpotifyRefresh::NowPlaying => {
                                    if let Ok(pb) = sp.now_playing() {
                                        hub().launcher.update(move |s, _| s.set_spotify_playback(pb));
                                    }
                                }
                                SpotifyRefresh::Library => {
                                    let res = sp.library();
                                    if let Ok((pl, liked)) = res {
                                        let urls: Vec<String> = pl
                                            .iter()
                                            .filter_map(|p| p.art_url.clone())
                                            .chain(liked.iter().filter_map(|t| t.art_url.clone()))
                                            .collect();
                                        hub().launcher.update(move |s, _| s.set_spotify_library(pl, liked));
                                        fetch_spotify_covers(sp.clone(), urls);
                                    } else {
                                        hub().launcher.update(|s, _| s.spotify.library_loading = false);
                                    }
                                }
                                SpotifyRefresh::Queue => {
                                    if let Ok(q) = sp.queue() {
                                        let urls: Vec<String> = q.iter().filter_map(|t| t.art_url.clone()).collect();
                                        hub().launcher.update(move |s, _| s.set_spotify_queue(q));
                                        fetch_spotify_covers(sp.clone(), urls);
                                    }
                                }
                                SpotifyRefresh::Devices => {
                                    if let Ok(devs) = sp.devices() {
                                        hub().launcher.update(move |s, _| s.set_spotify_devices(devs));
                                    }
                                }
                            }
                            reply(id, Ok(None));
                        });
                    }
                    SpotifyCmd::Search(query) => {
                        std::thread::spawn(move || {
                            let res = sp.search(&query);
                            if let Ok((artists, tracks, albums, playlists)) = res {
                                let urls: Vec<String> = artists
                                    .iter()
                                    .filter_map(|a| a.art_url.clone())
                                    .chain(tracks.iter().filter_map(|t| t.art_url.clone()))
                                    .chain(albums.iter().filter_map(|a| a.art_url.clone()))
                                    .chain(playlists.iter().filter_map(|p| p.art_url.clone()))
                                    .collect();
                                hub().launcher.update(move |s, _| {
                                    s.set_spotify_search(query, artists, tracks, albums, playlists);
                                });
                                fetch_spotify_covers(sp.clone(), urls);
                            } else {
                                hub().launcher.update(|s, _| s.spotify.search_loading = false);
                            }
                            reply(id, Ok(None));
                        });
                    }
                    other => {
                        std::thread::spawn(move || {
                            let res = match other {
                                SpotifyCmd::PlayPause => sp.play_pause(),
                                SpotifyCmd::Next => sp.next(),
                                SpotifyCmd::Previous => sp.previous(),
                                SpotifyCmd::PlayTrack(uri) => sp.play_track(&uri),
                                SpotifyCmd::PlayContext(uri) => sp.play_context(&uri),
                                SpotifyCmd::AddToQueue(uri) => sp.add_to_queue(&uri),
                                SpotifyCmd::LikeCurrent => sp.like_current(),
                                SpotifyCmd::ToggleLike { track_id, currently_liked } => {
                                    sp.toggle_like(&track_id, currently_liked)
                                }
                                SpotifyCmd::ToggleShuffle => sp.toggle_shuffle(),
                                SpotifyCmd::CycleRepeat => sp.cycle_repeat(),
                                SpotifyCmd::VolumeDelta(delta) => sp.volume_delta(delta),
                                SpotifyCmd::TransferDevice(dev) => sp.transfer_device(&dev),
                                SpotifyCmd::Connect(_) | SpotifyCmd::Disconnect | SpotifyCmd::Refresh(_) | SpotifyCmd::Search(_) => Ok(String::new()),
                            };
                            if res.is_ok() {
                                std::thread::sleep(Duration::from_millis(250));
                                if let Ok(pb) = sp.now_playing() {
                                    hub().launcher.update(move |s, _| s.set_spotify_playback(pb));
                                }
                            }
                            reply(id, res.map(Some));
                        });
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ dock

    pub(crate) fn dock_action(&mut self, a: DockAction) {
        let result: Option<Result<(), String>> = match &a {
            DockAction::StartFocus(setup) => Some(self.focus(Event::Start(setup.clone())).map(|_| ())),
            DockAction::MarkSpeedrunTask { session_id, index, task } => Some(
                self.focus(Event::MarkSpeedrunTask { session_id: session_id.clone(), index: *index, task: task.clone() }).map(|_| ()),
            ),
            DockAction::Pause => Some(self.focus(Event::Pause(None)).map(|_| ())),
            DockAction::Resume => Some(self.focus(Event::Resume).map(|_| ())),
            DockAction::Complete => self.focus(Event::Complete).err().map(Err),
            DockAction::Restart => Some(self.focus(Event::Restart).map(|_| ())),
            DockAction::Cancel => Some(self.focus(Event::Cancel).map(|_| ())),
            DockAction::OpenBreak => {
                self.open_launcher_view(ViewId::FocusPause, ViewParams::default());
                None
            }
            DockAction::EditSession => {
                self.open_launcher_view(ViewId::FocusEdit, ViewParams::default());
                None
            }
            DockAction::MoreOptions { goal } => {
                self.open_start(goal, None);
                None
            }
            DockAction::NewNote => {
                // notes:new(fromDock): the dock layout only while the overlay is up.
                let from_dock = self.dock_overlay;
                self.show_notes(Some(NotesMsg::New), from_dock);
                None
            }
            DockAction::OpenSpotify => {
                self.open_launcher_view(ViewId::SpotifySearch, ViewParams::default());
                None
            }
            DockAction::CopyClip { text, .. } => {
                let r = win32::copy(text).map_err(err);
                if r.is_ok() {
                    self.add_clip(text, "Raycast clone");
                }
                Some(r)
            }
            DockAction::PasteClip { text, .. } => {
                self.add_clip(text, "");
                let text = text.clone();
                let target = self.target.as_ref().map(|t| t.hwnd);
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(60));
                    let _ = win32::paste(&text, target);
                });
                None
            }
            DockAction::SaveGeometry(g) => {
                self.saver.save(storage::DOCK_GEOMETRY, g.to_json().into_bytes(), storage::PREFS_DEBOUNCE);
                None
            }
            DockAction::Close { next } => {
                let h = hub();
                // dock.cjs:78: leaving the overlay lowers Notes (notes.cjs `lower`).
                if self.dock_overlay {
                    h.notes.update(|s, _| s.set_dock_context(false));
                    crate::note_windows::set_always_on_top(true);
                }
                self.dock_overlay = false;
                h.dock.release_keys();
                if *next == DockMode::Hidden {
                    h.dock.hide();
                }
                None
            }
        };
        if let Some(r) = result {
            hub().dock.update(move |dock, tx| dock.resolve(&a, r, tx));
        }
    }

    /// `focus:open-start(goal, link)` (focus.cjs:565-568).
    fn open_start(&mut self, goal: &str, link: Option<focus_engine::FocusLink>) {
        let goal: String = goal.chars().take(200).collect::<String>().trim().to_string();
        let active = self.engine.session().is_some_and(|s| s.status != Status::Completed);
        let view = if active { ViewId::FocusEdit } else { ViewId::FocusStart };
        let params = ViewParams { goal: Some(goal), link, ..ViewParams::default() };
        self.open_launcher_view(view, params);
    }

    // ------------------------------------------------------------------ focus bar / blocked

    pub(crate) fn focus_ui_action(&mut self, a: FocusUiAction) {
        match a.route() {
            Route::Engine(ev) => {
                if let Err(e) = self.focus(ev) {
                    let now = now_ms();
                    hub().bar.update(move |b, _| b.show_error(e, now));
                }
            }
            Route::LauncherView(v) => {
                if let Some(view) = ViewId::parse(v) {
                    self.open_launcher_view(view, ViewParams::default());
                }
            }
            // `OverlayInput::Regions` already lets clicks through outside `El::hit` areas.
            Route::BarMouse(_) => {}
            Route::MoveBar(dx, dy) => {
                let (x, y) = self.bar_pos.unwrap_or((0.0, 0.0));
                self.bar_pos = Some((x + dx as f32, y + dy as f32));
                self.bar_moved = true;
                self.place_bar();
            }
        }
    }

    // ------------------------------------------------------------------ notes

    pub(crate) fn notes_action(&mut self, window: Option<u64>, a: NotesAction) {
        match a {
            NotesAction::Save { .. } | NotesAction::StoreChanged
            | NotesAction::DropTabOutside { .. } | NotesAction::TabDragPreview(_) => {}
            NotesAction::Copy { text, html } => {
                let text = with_file_paths(&text);
                let r = match html {
                    Some(h) => win32::copy_html(&text, &with_file_paths(&h)),
                    None => win32::copy(&text),
                };
                if let Err(e) = r {
                    notes_error(window, e.to_string());
                }
            }
            // Needs Rune's `native-file-dialog` feature (see the report).
            NotesAction::Export { .. } => notes_error(window, "Export needs a save dialog, which this build doesn't have yet"),
            NotesAction::PickImages => notes_error(window, "Adding images from a file dialog isn't available in this build yet"),
            NotesAction::SaveImage { png } => {
                std::thread::spawn(move || match store_image(&png, "png") {
                    Ok(url) => notes_insert(window, vec![url], 0, false),
                    Err(e) => notes_error(window, e),
                });
            }
            NotesAction::DropImages { paths } => {
                std::thread::spawn(move || {
                    let mut urls = Vec::new();
                    let mut failed = 0;
                    for p in paths {
                        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                        let ok_ext = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "bmp");
                        let small = std::fs::metadata(&p).is_ok_and(|m| m.len() <= MAX_IMAGE_BYTES);
                        let stored = (ok_ext && small).then(|| std::fs::read(&p).ok()).flatten().and_then(|b| store_image(&b, if ext == "jpeg" { "jpg" } else { &ext }).ok());
                        match stored {
                            Some(u) => urls.push(u),
                            None => failed += 1,
                        }
                    }
                    notes_insert(window, urls, failed, false);
                });
            }
            NotesAction::ImageAction { kind, url } => {
                let Some(path) = image_name(&url).and_then(storage::image_path) else { return notes_error(window, "Not a note image") };
                match kind {
                    ImageActionKind::QuickLook => {
                        std::thread::spawn(move || {
                            if let Err(e) = win32::open_path(&path.to_string_lossy()) {
                                notes_error(window, e.to_string());
                            }
                        });
                    }
                    ImageActionKind::Copy => notes_error(window, "Copying images isn't available in this build yet"),
                    ImageActionKind::SaveAs => notes_error(window, "Save Image As needs a save dialog, which this build doesn't have yet"),
                }
            }
            NotesAction::OpenUrl(url) => match check_url(&url) {
                Ok(()) => {
                    self.hide_launcher();
                    std::thread::spawn(move || {
                        if let Err(e) = win32::open_url(&url) {
                            notes_error(window, e.to_string());
                        }
                    });
                }
                Err(e) => notes_error(window, e),
            },
            NotesAction::StartFocus { goal, link } => {
                let link = link.map(|l| focus_engine::FocusLink { note_id: l.note_id, task: l.task });
                self.open_start(&goal, link);
            }
            NotesAction::EditFocus => self.open_launcher_view(ViewId::FocusEdit, ViewParams::default()),
            NotesAction::Hide => match window {
                Some(id) => {
                    if let Some(win) = crate::note_windows::window_handle(id) { win.close(); }
                }
                None => hub().notes.hide(),
            },
            NotesAction::ZoomChanged(z) => {
                self.notes_prefs.zoom = z;
                self.saver.save_json(storage::NOTES_PREFS, &self.notes_prefs, storage::PREFS_DEBOUNCE);
            }
            NotesAction::FormatBarChanged(on) => {
                self.notes_prefs.format_bar = on;
                self.saver.save_json(storage::NOTES_PREFS, &self.notes_prefs, storage::PREFS_DEBOUNCE);
            }
            NotesAction::GlassChanged(g) => {
                self.notes_prefs.set_glass(g);
                self.saver.save_json(storage::NOTES_PREFS, &self.notes_prefs, storage::PREFS_DEBOUNCE);
            }
            NotesAction::ResizeTo { w, h, done } => {
                if let Some(id) = window {
                    if let Some(win) = crate::note_windows::window_handle(id) { win.resize((w, h)); }
                } else {
                    self.notes_resize(w.round() as i32, h.round() as i32, done);
                }
            },
            NotesAction::ClickThrough { on, hot } => self.set_notes_click_through(on, hot),
            NotesAction::FitToContent(fit) => {
                if self.dock_overlay && fit.is_some() {
                    match window {
                        Some(id) => {
                            if let Some(win) = crate::note_windows::window_handle(id) {
                                win.set_always_on_top(false);
                            }
                        }
                        None => hub().notes_win.set_always_on_top(false),
                    }
                    // Hand foreground and keyboard focus back to the dock overlay so the user can
                    // keep using the dock (shortcuts, Esc, widgets) immediately after pinning Notes.
                    hub().dock.request_keys();
                }
                if window.is_none() {
                    self.notes_fit(fit);
                }
            }
            NotesAction::BoardOptions { open, anchor, prefs, dark, accent } => {
                if open {
                    crate::shell::board_open(anchor, prefs, dark, accent);
                } else {
                    crate::shell::board_hide();
                }
            }
        }
    }
}

/// A store change the launcher asks for (`notes:pin`, `notes:delete`): applied by the Notes
/// window, which owns the store, then persisted and broadcast like any other change.
fn notes_store(id: u64, f: impl FnOnce(&mut notes_ui::NotesState, i64) -> Result<(), String> + Send + 'static) {
    hub().notes.update(move |s, _| {
        let r = f(s, now_ms());
        if r.is_ok() {
            let db = s.db.clone();
            s.set_notes(db);
            hub::send(hub::Cmd::NotesDb(s.db.clone()));
        }
        hub::drain_notes(s);
        reply(id, r.map(|_| None));
    });
}
