//! Headless and windowed preview of the launcher, one scene per Electron reference screenshot.
//!
//! ```text
//! cargo run -p launcher --bin launcher-preview -- --scene launcher-clipboard --theme dark --snap out.png
//! cargo run -p launcher --bin launcher-preview -- --list-scenes
//! ```
//!
//! Scenes use the demo data of `reference/electron/README.md` and a pinned clock. `--theme dark|light`
//! picks the theme, `--scale 2` (the default) gives the 1596 x 1044 PNGs the Electron shots are.

#![forbid(unsafe_code)]

use launcher::demo;
use launcher::{CaretShow, LauncherState, ViewId, ViewParams};
use rune::{App, AppSpec, WindowOptions};

type Scene = (&'static str, fn(&mut LauncherState));

const SCENES: &[Scene] = &[
    ("windows-emoji", |s| {
        demo::seed(s);
        s.open_view(ViewId::Emoji, ViewParams::query("victory"));
    }),
    ("windows-file-actions", |s| {
        demo::seed(s);
        s.open_view(ViewId::Files, ViewParams::query("report"));
        s.set_file_results("report", demo::report_files());
        s.set_panel_open(true);
    }),
    ("launcher-root-empty", |s| {
        demo::seed(s);
        s.show(launcher::ShowInfo { active: None, hidden_for_ms: 0 });
        s.caret = CaretShow::Hidden;
    }),
    ("launcher-root-favorites", |s| {
        demo::seed(s);
        s.favorites = app_core::favorites::Favorites::from_ids(["dock".to_string(), "notes-toggle".to_string()]);
    }),
    ("launcher-search-apps", |s| {
        demo::seed(s);
        s.set_query("microsoft edge");
    }),
    ("launcher-search-windows", |s| {
        demo::seed(s);
        s.set_query("half");
    }),
    ("launcher-calculator", |s| {
        demo::seed(s);
        s.set_query("128 * (4.5 + 3)");
    }),
    ("launcher-search-files", |s| {
        demo::seed(s);
        s.set_query("report");
        s.set_file_results("report", demo::report_files());
    }),
    ("launcher-clipboard", |s| {
        demo::seed(s);
        s.open_view(ViewId::Clipboard, ViewParams::default());
        s.caret = CaretShow::HiddenInLight;
    }),
    ("launcher-clipboard-actions", |s| {
        demo::seed(s);
        s.open_view(ViewId::Clipboard, ViewParams::default());
        s.set_panel_open(true);
    }),
    ("launcher-actions-root", |s| {
        demo::seed(s);
        s.set_query("raycast notes");
        s.set_panel_open(true);
    }),
    ("launcher-emoji", |s| {
        demo::seed(s);
        s.open_view(ViewId::Emoji, ViewParams::default());
        s.caret = CaretShow::Hidden;
    }),
    ("launcher-emoji-search", |s| {
        demo::seed(s);
        s.open_view(ViewId::Emoji, ViewParams::query("party"));
    }),
    ("launcher-files", |s| {
        demo::seed(s);
        s.open_view(ViewId::Files, ViewParams::query("report"));
        s.set_file_results("report", demo::report_files());
    }),
    ("launcher-files-empty", |s| {
        demo::seed(s);
        s.open_view(ViewId::Files, ViewParams::default());
        s.caret = CaretShow::Hidden;
    }),
    ("launcher-notes", |s| {
        demo::seed(s);
        s.open_view(ViewId::Notes, ViewParams::default());
        s.caret = CaretShow::Hidden;
    }),
    ("launcher-notes-rich", |s| {
        demo::seed(s);
        let (note, image) = demo::rich_note();
        s.set_notes(vec![note]);
        s.set_note_image("rc-image://mockup.png", &image);
        s.open_view(ViewId::Notes, ViewParams::default());
        s.caret = CaretShow::Hidden;
    }),
    ("launcher-focus-start", |s| {
        demo::seed(s);
        s.open_view(ViewId::FocusStart, ViewParams::default());
    }),
    ("launcher-speedrun", |s| {
        demo::seed(s);
        s.open_view(ViewId::FocusStart, ViewParams::default());
        s.pick_option(launcher::FormField::Mode, 2);
    }),
    ("launcher-focus-edit", |s| {
        demo::seed(s);
        s.set_focus_state(demo::focus_state("running"));
        s.open_view(ViewId::FocusEdit, ViewParams::default());
    }),
    ("launcher-focus-pause", |s| {
        demo::seed(s);
        s.set_focus_state(demo::focus_state("running"));
        s.open_view(ViewId::FocusPause, ViewParams::default());
    }),
    ("launcher-focus-categories", |s| {
        demo::seed(s);
        s.open_view(ViewId::FocusCategories, ViewParams::default());
    }),
    ("launcher-focus-category-new", |s| {
        demo::seed(s);
        s.open_view(ViewId::FocusCategory, ViewParams::default());
    }),
];

fn main() {
    // Match the unscaled comparison artboard when checking the Windows layouts.
    let design = std::env::args().any(|arg| arg == "--design-size");
    let spec = AppSpec {
        scenes: SCENES,
        fonts: launcher::FONTS,
        families: launcher::FAMILIES,
        poll: Some(launcher::poll),
        on_key: Some(launcher::on_key),
        ..AppSpec::new("Launcher preview", if design {launcher::DESIGN_SIZE} else {launcher::WINDOW_SIZE},
            LauncherState::new, if design { launcher::design_view } else { launcher::view })
    };
    App::new(spec)
        .args(std::env::args().skip(1).filter(|arg| arg != "--design-size").collect::<Vec<_>>())
        .window_options(WindowOptions { borderless: true, transparent: true, resizable: false, min_size: Some((0.0, 0.0)), ..Default::default() })
        .run();
}
