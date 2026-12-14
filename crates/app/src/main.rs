#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! `raycast-rune`: the one process that hosts every window of the Rune port, wired like
//! `raycast-clone/electron/main.cjs` + `dock.cjs` + `focus.cjs` + `notes.cjs`.
//!
//! - UI thread (Rune's event loop): the launcher `App` (windowless until summoned), the dock,
//!   Focus Bar, glow and blocked overlays, and the Notes window (`App::window`).
//! - Coordinator thread (`coord`): Electron's main process. Owns the Focus engine, clipboard
//!   history, app and file indexes, tray and save timers; reaches windows through their handles.
//! - Workers: clipboard watcher, app indexing, file index, file search, blocking Win32 calls,
//!   and the storage writer (`storage::Saver`).
//!
//! Flags: `--prod-hotkeys` registers Electron's own combos instead of the dev ones with Shift.
//! Rune's own flags (`--snap`, `--tree`, ...) pass through for headless checks of the launcher.

mod actions;
mod anim;
mod chat;
mod completion;
mod speedrun_feedback;
mod speedrun_history;
mod speedrun_screen;
mod coord;
mod hub;
mod notify;
mod note_windows;
mod shell;
mod spotify;
mod storage;
mod sys;
mod tray;

use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use app_core::clock::now_ms;
use dock::{DockClock, DockState};
use focus_ui::{BlockedScreen, FocusBar, GlowOverlay};
use launcher::LauncherState;
use notes_model::NotesDb;
use notes_ui::NotesState;
use rune::{
    App, AppSpec, DisplayTarget, ImageCache, KeyPolicy, OverlayInput, OverlayLevel, OverlayOptions, OverlayPlacement, OverlaySpec, WindowOptions, WindowSpec,
    WindowsWindowOptions,
};

use crate::coord::{Core, Hotkeys};
use crate::hub::{Cmd, Flags, Hub};

/// `rune::single_instance` id: a second launch hands over to this process and exits (S-01).
const INSTANCE_ID: &str = "dev.raycast-rune";

fn dock_clock() -> DockClock {
    DockClock::from_epoch_ms(now_ms(), sys::utc_offset_minutes())
}

fn main() {
    #[cfg(debug_assertions)]
    match std::env::args().nth(1).as_deref() {
        Some("--preview-speedrun-history") => return speedrun_history::preview(false),
        Some("--preview-speedrun-results") => return speedrun_history::preview(true),
        Some("--preview-chat") => return chat::preview(),
        _ => {}
    }
    let mut prod_hotkeys = !cfg!(debug_assertions);
    let mut rune_args = Vec::new();
    for a in std::env::args().skip(1) {
        if a == "--prod-hotkeys" {
            prod_hotkeys = true;
        } else {
            rune_args.push(a);
        }
    }
    let headless = rune_args.iter().any(|a| a.starts_with("--snap") || a == "--tree" || a.starts_with("--script"));
    if !headless && !rune::single_instance(INSTANCE_ID) {
        return;
    }

    // Disk reads and the toast identity off the UI thread, before any window exists.
    let loaded = std::thread::spawn(move || {
        let l = storage::load(now_ms());
        speedrun_screen::preload_spawn_art();
        if !headless {
            notify::register();
        }
        l
    })
    .join();
    let loaded = match loaded {
        Ok(l) => l,
        Err(_) => {
            eprintln!("raycast-rune: loading data failed");
            return;
        }
    };
    for e in &loaded.errors {
        eprintln!("raycast-rune: {e}");
    }
    let saver = storage::Saver::start();
    if loaded.imported && !headless {
        // First run: keep what was imported from the Electron app in our own folder.
        saver.save_json(storage::CLIPS, &loaded.clips, std::time::Duration::ZERO);
        saver.save(storage::NOTES, loaded.notes.to_json().into_bytes(), std::time::Duration::ZERO);
        saver.save(storage::FOCUS, loaded.focus.to_json().into_bytes(), std::time::Duration::ZERO);
        if let Some(b) = &loaded.notes_bounds {
            saver.save_json(storage::NOTES_WINDOW, b, std::time::Duration::ZERO);
        }
    }

    // ------------------------------------------------------------------ launcher (S-03)
    let (favorites, usage, notes_for_launcher) = (loaded.favorites.clone(), loaded.usage.clone(), loaded.notes.notes.clone());
    let mut fonts = launcher::FONTS.to_vec();
    fonts.push(speedrun_screen::TITLE_FONT);
    let launcher_spec = AppSpec {
        fonts: fonts.leak(),
        families: launcher::FAMILIES,
        poll: Some(shell::launcher_poll),
        on_key: Some(shell::launcher_key),
        ..AppSpec::new("Raycast Rune", launcher::WINDOW_SIZE, LauncherState::new, launcher::view)
    };
    let mut app = App::new(launcher_spec)
        .args(rune_args)
        .init(move || {
            let mut s = LauncherState::new();
            s.set_persisted(favorites, usage);
            s.set_notes(notes_for_launcher);
            s
        })
        .window_options(WindowOptions {
            borderless: true,
            transparent: true,
            resizable: false,
            always_on_top: true,
            visible: false,
            min_size: Some((0.0, 0.0)),
            ..Default::default()
        })
        // skipTaskbar (main.cjs:370).
        .windows_window(WindowsWindowOptions::default().tool_window(true))
        .on_focus(shell::launcher_focus)
        .on_reopen(shell::launcher_reopen)
        .on_power(shell::launcher_power)
        .keep_running();
    if !headless {
        app = app.windowless();
    }

    let display = rune::displays().into_iter().find(|d| d.primary);
    let viewport = display.as_ref().map_or((1920.0, 1080.0), |d| ((f64::from(d.size.0) / d.scale) as f32, (f64::from(d.size.1) / d.scale) as f32));

    // ------------------------------------------------------------------ dock (dock.cjs)
    let mut dock_state = DockState::new(viewport, loaded.dock_geometry.as_deref());
    dock_state.clock_source = Some(dock_clock);
    dock_state.clock = dock_clock();
    dock_state.clips = loaded.clips.clone();
    dock_state.set_sink(|a| hub::send(Cmd::Dock(a)));
    let dock = app.overlay(
        OverlaySpec::new("Productivity Dock", viewport, dock::dock_view)
            .options(OverlayOptions {
                display: DisplayTarget::Primary,
                placement: Some(OverlayPlacement::FullScreen),
                level: OverlayLevel::AboveStatus,
                input: OverlayInput::Regions,
                keys: KeyPolicy::OnDemand,
                prewarm: true,
                ..Default::default()
            })
            .on_key(dock::dock_key)
            .on_focus(dock::dock_focus)
            .poll(shell::dock_poll)
            // The prewarmed dock is the first native surface: start the services from here.
            .on_created(|_| hub::send(Cmd::Start(shell::primary_work_area_pts()))),
        dock_state,
    );

    // ------------------------------------------------------------------ Focus windows (focus.cjs:216-305)
    let mut bar_state = FocusBar::new();
    bar_state.set_sink(Some(Rc::new(|a| hub::send(Cmd::FocusUi(a)))));
    let (bw, bh) = focus_ui::BAR_WINDOW_SIZE;
    let bar = app.overlay(
        OverlaySpec::new("Focus Bar", focus_ui::BAR_WINDOW_SIZE, focus_ui::focus_bar_view::<FocusBar>).options(OverlayOptions {
            display: DisplayTarget::Primary,
            placement: Some(OverlayPlacement::Rect { x: ((viewport.0 - bw) / 2.0).round(), y: 12.0, width: bw, height: bh }),
            level: OverlayLevel::Status,
            input: OverlayInput::Regions,
            ..Default::default()
        }).poll(focus_ui::focus_bar_poll),
        bar_state,
    );
    let glow = app.overlay(
        OverlaySpec::new("Focus Glow", viewport, focus_ui::glow_view::<GlowOverlay>)
            .options(OverlayOptions {
                display: DisplayTarget::UnderPointer,
                placement: Some(OverlayPlacement::FullScreen),
                level: OverlayLevel::AboveStatus,
                input: OverlayInput::None,
                ..Default::default()
            })
            .poll(focus_ui::glow_poll),
        GlowOverlay::new(),
    );
    let completion = app.overlay(completion::spec(), completion::CompletionToast::new());
    let speedrun_feedback = app.overlay(speedrun_feedback::spec(), speedrun_feedback::View::default());
    let speedrun_screen = app.overlay(speedrun_screen::spec(viewport), speedrun_screen::Screen::default());
    let mut blocked_state = BlockedScreen::new();
    blocked_state.set_sink(Some(Rc::new(|a| hub::send(Cmd::FocusUi(a)))));
    let blocked = app.overlay(
        OverlaySpec::new("Focus Blocked", viewport, focus_ui::blocked_view::<BlockedScreen>)
            .options(OverlayOptions {
                display: DisplayTarget::UnderPointer,
                placement: Some(OverlayPlacement::FullScreen),
                level: OverlayLevel::AboveStatus,
                input: OverlayInput::All,
                keys: KeyPolicy::OnDemand,
                ..Default::default()
            })
            .on_key(focus_ui::blocked_on_key::<BlockedScreen>),
        blocked_state,
    );

    // ------------------------------------------------------------------ Board options (NotesApp.tsx:729-794)
    // Its own overlay, opened below the pinned board's options button, so a small fitted board
    // doesn't clip it. Clear around the popover, which alone takes the mouse.
    let (ow, oh) = notes_ui::BOARD_OPTIONS_SIZE;
    let board = app.overlay(
        OverlaySpec::new("Board options", notes_ui::BOARD_OPTIONS_SIZE, notes_ui::board_options_view)
            .options(OverlayOptions {
                display: DisplayTarget::Primary,
                placement: Some(OverlayPlacement::Rect { x: 0.0, y: 0.0, width: ow, height: oh }),
                level: OverlayLevel::AboveOverlays,
                input: OverlayInput::Regions,
                keys: KeyPolicy::OnDemand,
                ..Default::default()
            })
            .on_key(notes_ui::board_options_key)
            .on_focus(shell::board_focus),
        notes_ui::BoardOptions { on_change: Some(shell::board_changed), on_close: Some(shell::board_close), ..Default::default() },
    );

    let tab_preview = app.overlay(
        OverlaySpec::new("Notes tab preview", notes_ui::TAB_PREVIEW_SIZE, notes_ui::tab_preview_view)
            .options(OverlayOptions {
                level: OverlayLevel::AboveOverlays,
                input: OverlayInput::None,
                ..Default::default()
            }),
        None,
    );

    // ------------------------------------------------------------------ Notes window (notes.cjs:121-150)
    let prefs = loaded.notes_prefs;
    let size = loaded.notes_bounds.map_or((460.0, 520.0), |b| (b.width as f32, b.height as f32));
    let notes_db = loaded.notes.clone();
    note_windows::initialize(notes_db.clone());
    let notes_spec = AppSpec {
        fonts: notes_ui::FONTS,
        families: notes_ui::FAMILIES,
        poll: Some(shell::notes_poll),
        ..AppSpec::new("Raycast Notes", size, || NotesState::new(NotesDb::default()), notes_ui::notes_view)
    };
    let notes_spec = WindowSpec::new("notes", notes_spec)
        .options(WindowOptions {
            borderless: true,
            transparent: true,
            resizable: true,
            always_on_top: true,
            visible: false,
            min_size: Some((320.0, 220.0)),
            ..Default::default()
        })
        .map_app(move |a| {
            a.init(move || {
                let mut s = NotesState::new(notes_db);
                s.zoom = prefs.zoom;
                s.show_format_bar = prefs.format_bar;
                s.glass = prefs.glass();
                let cache = ImageCache::new(Arc::new(|| {
                    if let Some(h) = hub::hub() {
                        h.notes.wake();
                    }
                }));
                s.set_image_source(cache, |url| actions::image_name(url).and_then(storage::image_path));
                s
            })
            .on_focus(shell::notes_focus)
        })
        .on_placement(shell::notes_placement);
    let (notes, notes_win) = app.window(notes_spec);
    let (speedrun_history, speedrun_history_win) = app.window(speedrun_history::spec());

    let (tx, rx) = mpsc::channel();
    hub::install(Hub { tx, launcher: app.handle(), notes, notes_win, dock, bar, glow, completion, speedrun_feedback, speedrun_history, speedrun_history_win, speedrun_screen, blocked, board, tab_preview, flags: Flags::default() });

    if !headless {
        let hotkeys = if prod_hotkeys { Hotkeys::prod() } else { Hotkeys::dev() };
        let core = Core::new(rx, saver, loaded.focus, loaded.clips, loaded.notes_bounds, prefs, hotkeys);
        let spawned = std::thread::Builder::new().name("coordinator".into()).spawn(move || core.run());
        if let Err(e) = spawned {
            eprintln!("raycast-rune: coordinator failed to start: {e}");
            return;
        }
    }
    app.run();
}
