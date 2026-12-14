//! Phase 0 spike: proves the window behaviour the Raycast clone needs, using Rune only.
//!
//! - Ctrl+Alt+Shift+D toggles a full-screen Game Bar-style dock overlay (dimmed backdrop, bar,
//!   one widget with a text field). Esc or a click on the backdrop closes it.
//! - Pinning the widget keeps it on screen after the overlay closes; clicks pass through
//!   everywhere except the widget (`OverlayInput::Regions` + `El::hit`).
//! - Ctrl+Alt+Shift+Space shows a 750x475 borderless launcher window beside the overlay.
//! - A tray icon opens either one, or quits.
//!
//! Dev hotkeys use Shift so they don't collide with the Electron build's Ctrl+Alt+D / Alt+Space.
//! `SPIKE_DOCK_WINDOW=1 spike --snap dock.png` renders the dock's view headlessly
//! (headless runs don't draw overlays, so this hosts the same view in a plain window).

#![forbid(unsafe_code)]

use rune::tok::{self, type_};
use rune::{
    App, AppHandle, AppSpec, Color, Cx, DisplayTarget, El, Key, KeyEvent, KeyPolicy, OverlayHandle,
    OverlayInput, OverlayLevel, OverlayOptions, OverlayPlacement, OverlaySpec, TextEdit, Tray,
    TrayEvent, TrayIcon, TrayItem, TraySpec, Tx, WindowOptions, col, el, row, spacer, text,
    text_input,
};

// ------------------------------------------------------------------ dock overlay

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Hidden,
    /// Dimmed backdrop, bar and widgets; the whole screen takes input.
    Overlay,
    /// Only pinned widgets show; only they take input.
    Pinned,
}

struct Dock {
    mode: Mode,
    pinned: bool,
    note: TextEdit,
    me: Option<OverlayHandle<Dock>>,
}

impl Dock {
    fn new() -> Self {
        let mut note = TextEdit::new("");
        note.focused = true;
        Dock { mode: Mode::Overlay, pinned: false, note, me: None }
    }

    fn open(&mut self) {
        self.mode = Mode::Overlay;
        if let Some(me) = &self.me {
            me.show();
            me.request_keys();
        }
    }

    fn close(&mut self) {
        self.mode = if self.pinned { Mode::Pinned } else { Mode::Hidden };
        if let Some(me) = &self.me {
            me.release_keys();
            if self.mode == Mode::Hidden {
                me.hide();
            }
        }
    }

    fn toggle(&mut self) {
        if self.mode == Mode::Overlay { self.close() } else { self.open() }
    }
}

fn dock_key(s: &mut Dock, ev: &KeyEvent, _: &mut Tx) -> bool {
    if ev.key == Key::Escape && s.mode == Mode::Overlay {
        s.close();
        return true;
    }
    false
}

fn widget(s: &Dock) -> El {
    let t = tok::theme(true);
    let accent = tok::accent(0, true);
    let pin = row()
        .key("pin")
        .role("button")
        .label(if s.pinned { "Unpin" } else { "Pin" })
        .focusable(true)
        .h(24.0)
        .px(10.0)
        .radius(6.0)
        .center_y()
        .fill(if s.pinned { accent } else { t.control_off })
        .on_press(|s: &mut Dock| {
            s.pinned = !s.pinned;
            if !s.pinned && s.mode == Mode::Pinned {
                s.close();
            }
        })
        .child(text(if s.pinned { "Pinned" } else { "Pin" }).font(type_::LABEL).color(Color::WHITE));
    let header = row()
        .h(36.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .child(text("Focus").font(type_::TITLE).color(t.text))
        .child(spacer())
        .child(pin);
    let field = el()
        .key("note-field")
        .w_full()
        .h(32.0)
        .px(10.0)
        .radius(6.0)
        .fill(t.bg)
        .border(1.0, t.card_border)
        .center_y()
        .child(
            text_input(&s.note, type_::BODY)
                .key("note")
                .label("What do you want to get done?")
                .single_line()
                .grow(1.0)
                .color(t.text)
                .placeholder("What do you want to get done?", t.text_secondary)
                .on_edit(|s: &mut Dock| &mut s.note),
        );
    col()
        .key("widget")
        .hit()
        .absolute(80.0, 120.0)
        .w(360.0)
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(header)
        .child(el().h(1.0).w_full().fill(t.separator))
        .child(col().padding(12.0).gap(10.0).child(field).child(
            text(format!("Typed: {} chars", s.note.text.chars().count())).font(type_::LABEL).color(t.text_secondary),
        ))
}

fn dock_view(s: &Dock, _: &mut Cx<Dock>) -> El {
    let t = tok::theme(true);
    let mut root = el().key("dock-root").w_full().h_full();
    if s.mode == Mode::Overlay {
        let backdrop = el()
            .key("backdrop")
            .hit()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Color::BLACK.alpha(0.45))
            .on_press(|s: &mut Dock| s.close());
        let bar = row()
            .key("dock-bar")
            .hit()
            .pin(None, Some(24.0), None, None)
            .w_full()
            .center()
            .child(
                row()
                    .h(48.0)
                    .px(16.0)
                    .gap(12.0)
                    .radius(12.0)
                    .center_y()
                    .fill(t.card)
                    .border(1.0, t.card_border)
                    .child(text("Productivity Dock").font(type_::TITLE).color(t.text))
                    .child(text("Esc to close").font(type_::LABEL).color(t.text_secondary)),
            );
        root = root.child(backdrop).child(bar);
    }
    if s.mode != Mode::Hidden {
        root = root.child(widget(s));
    }
    root
}

// ------------------------------------------------------------------ launcher window

struct Shell {
    query: TextEdit,
    dock: Option<OverlayHandle<Dock>>,
    me: Option<AppHandle<Shell>>,
}

fn toggle_dock(s: &mut Shell, _: &mut Tx) {
    if let Some(dock) = &s.dock {
        dock.update(|d, _| d.toggle());
    }
}

fn show_launcher(s: &mut Shell, _: &mut Tx) {
    if let Some(me) = &s.me {
        me.open();
        me.focus();
    }
}

fn launcher_view(s: &Shell, _: &mut Cx<Shell>) -> El {
    let t = tok::theme(true);
    let field = text_input(&s.query, type_::BODY.lh(26.0))
        .key("query")
        .label("Search for apps and commands")
        .single_line()
        .grow(1.0)
        .color(t.text)
        .placeholder("Search for apps and commands…", t.text_secondary)
        .on_edit(|s: &mut Shell| &mut s.query)
        .on_input_key(|_: &mut Shell, ev: &KeyEvent, tx: &mut Tx| {
            if ev.key == Key::Escape {
                tx.close_window();
                return true;
            }
            false
        });
    col()
        .key("launcher")
        .w_full()
        .h_full()
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(t.card)
        .border(1.0, Color::WHITE.alpha(0.1))
        .child(row().h(56.0).px(18.0).gap(12.0).center_y().window_drag().child(field))
        .child(el().h(1.0).w_full().fill(t.separator))
        .child(col().padding(16.0).grow(1.0).child(
            text(format!("Query: {}", s.query.text)).font(type_::BODY).color(t.text_secondary),
        ))
}

// ------------------------------------------------------------------ tray

fn tray_icon() -> TrayIcon {
    const SIZE: u32 = 32;
    let c = (SIZE as f32 - 1.0) * 0.5;
    let mut px = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            let a = ((13.0 - d).clamp(0.0, 1.0) * 255.0) as u8;
            let i = ((y * SIZE + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[255, 99, 99, a]);
        }
    }
    TrayIcon::rgba(SIZE, SIZE, px)
}

// ------------------------------------------------------------------ main

fn main() {
    if std::env::var_os("SPIKE_DOCK_WINDOW").is_some() {
        App::new(AppSpec::new("Dock preview", (1440.0, 900.0), Dock::new, dock_view)).run();
        return;
    }
    let headless = std::env::args().any(|a| a.starts_with("--snap") || a == "--tree");

    let mut app = App::new(AppSpec::new("Launcher", (750.0, 475.0), || Shell { query: TextEdit::new(""), dock: None, me: None }, launcher_view))
        .window_options(WindowOptions {
            borderless: true,
            transparent: true,
            resizable: false,
            visible: false,
            min_size: Some((0.0, 0.0)),
            ..Default::default()
        })
        .global_shortcut("ctrl+alt+shift+d", toggle_dock)
        .global_shortcut("ctrl+alt+shift+space", show_launcher)
        .on_focus(|_, focused, tx| if !focused { tx.close_window() });
    if !headless {
        app = app.windowless();
    }

    let mut dock_state = Dock::new();
    dock_state.mode = Mode::Hidden;
    let dock = app.overlay(
        OverlaySpec::new("Productivity Dock", (1440.0, 900.0), dock_view)
            .options(OverlayOptions {
                display: DisplayTarget::Primary,
                placement: Some(OverlayPlacement::FullScreen),
                level: OverlayLevel::AboveStatus,
                input: OverlayInput::Regions,
                keys: KeyPolicy::OnDemand,
                prewarm: true,
                ..Default::default()
            })
            .on_key(dock_key),
        dock_state,
    );
    let me_dock = dock.clone();
    dock.update(move |d, _| d.me = Some(me_dock));
    let shell = app.handle();
    let (dock_for_shell, shell_for_shell) = (dock.clone(), shell.clone());
    shell.update(move |s, _| {
        s.dock = Some(dock_for_shell);
        s.me = Some(shell_for_shell);
    });

    let tray = if headless {
        None
    } else {
        let (tray_dock, tray_shell) = (dock.clone(), shell.clone());
        let spec = TraySpec::new("dev.raycast-rune.spike", "Raycast Rune spike", tray_icon())
            .tooltip("Raycast Rune spike")
            .menu(vec![
                TrayItem::action("launcher", "Open launcher"),
                TrayItem::action("dock", "Toggle dock"),
                TrayItem::Separator,
                TrayItem::action("quit", "Quit"),
            ]);
        match Tray::new(spec, move |event| match event {
            TrayEvent::Activate { .. } => tray_shell.open(),
            TrayEvent::Menu(id) => match id.as_str() {
                "launcher" => tray_shell.open(),
                "dock" => tray_dock.update(|d, _| d.toggle()),
                "quit" => tray_shell.quit(),
                _ => {}
            },
            _ => {}
        }) {
            Ok(t) => Some(t),
            Err(e) => {
                eprintln!("spike: tray unavailable: {e}");
                None
            }
        }
    };
    app.run();
    drop(tray);
}
