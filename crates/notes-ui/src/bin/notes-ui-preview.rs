//! Headless previews of the Notes window, matching `reference/electron/notes-*` (README there):
//!
//! ```sh
//! cargo run -p notes-ui --bin notes-ui-preview -- --scene notes-editor-top --theme dark --scale 2 --snap out.png
//! ```
//!
//! Data is the capture script's: the showcase note (`$ShowcaseMd`) is the newest and current note,
//! beside Weekly planning (pinned), Design sync, Reading list, Grocery list and Old draft (deleted).
//! The image is a generated 720 x 400 gradient standing in for the capture's PNG.

#![forbid(unsafe_code)]

use std::sync::Arc;

use notes_model::{Note, NotesDb};
use notes_ui::{notes_view, NotesState, ScrollRequest};
use rune::{App, AppSpec, ImageCache, WindowOptions};

const IMAGE_URL: &str = "rc-image://3f2a8c1e-7b4d-4e59-9a61-0c5d2b8e4f10.png";

const SHOWCASE: &str = "# Product launch plan\n\nA short overview of the **launch** checklist, with *italic*, ~~strikethrough~~, `inline code` and a [link](https://example.com).\n\n## Goals\n\n- Ship the beta to 50 testers\n- Collect feedback in one doc\n  - Tag every item by area\n- Publish the changelog\n\n### Steps\n\n1. Freeze the feature list\n2. Run the full test pass\n3. Write the announcement\n\n- [x] Book the demo room\n- [ ] Prepare slides\n- [ ] Send invites\n\n> Ship small, ship often.\n\n```js\nfunction greet(name) {\n  return `Hello, ${name}!`;\n}\n```\n\n![Launch timeline](rc-image://3f2a8c1e-7b4d-4e59-9a61-0c5d2b8e4f10.png)\n\nClosing paragraph.";

const MIN: i64 = 60_000;

fn note(id: &str, md: &str, now: i64, updated_min: i64, pinned_min: i64, deleted_min: i64) -> Note {
    let mut n = Note::new(id, md, now - updated_min * MIN - MIN);
    n.updated_at = now - updated_min * MIN;
    n.opened_at = Some(n.updated_at);
    n.pinned_at = (pinned_min > 0).then(|| now - pinned_min * MIN);
    n.deleted_at = (deleted_min > 0).then(|| now - deleted_min * MIN);
    n
}

/// `$SeedNotes` plus the showcase note, newest first as `createNote` unshifts.
fn demo_db() -> NotesDb {
    let now = app_core::clock::now_ms();
    let notes = vec![
        note("00000000-0000-4000-8000-000000000006", SHOWCASE, now, 0, 0, 0),
        note("00000000-0000-4000-8000-000000000001", "# Weekly planning\n\n- [ ] Review roadmap\n- [x] Send invoice\n- [ ] Book flights\n", now, 120, 4320, 0),
        note("00000000-0000-4000-8000-000000000002", "# Design sync\n\nNotes from the Tuesday call.\n\n## Decisions\n\n- Keep the compact list rows\n- Move settings to the tray menu\n", now, 1500, 0, 0),
        note("00000000-0000-4000-8000-000000000003", "# Reading list\n\n1. The Pragmatic Programmer\n2. Designing Data-Intensive Applications\n3. Refactoring UI\n", now, 5800, 0, 0),
        note("00000000-0000-4000-8000-000000000004", "# Grocery list\n\n- [ ] Oat milk\n- [ ] Coffee beans\n- [ ] Lemons\n", now, 13000, 0, 0),
        note("00000000-0000-4000-8000-000000000005", "# Old draft\n\nThis note was deleted.\n", now, 4000, 0, 2900),
    ];
    NotesDb { notes, current_id: Some("00000000-0000-4000-8000-000000000006".into()) }
}

/// The capture's "Launch timeline" PNG, approximated: a blue-violet diagonal gradient with three
/// translucent cards (the capture's lettering is left out).
fn timeline_rgba() -> (u32, u32, Vec<u8>) {
    let (w, h) = (720u32, 400u32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    let from = [0x3f as f32, 0x8c as f32, 0xff as f32];
    let to = [0x7b as f32, 0x5c as f32, 0xff as f32];
    for y in 0..h {
        for x in 0..w {
            let t = ((x as f32 / w as f32) * 0.65 + (y as f32 / h as f32) * 0.35).clamp(0.0, 1.0);
            let mut c = [0f32; 3];
            for i in 0..3 {
                c[i] = from[i] + (to[i] - from[i]) * t;
            }
            let card = (0..3).any(|k| {
                let x0 = 40 + k * 224;
                x >= x0 && x < x0 + 192 && (150..300).contains(&y)
            });
            if card {
                for v in &mut c {
                    *v = *v * 0.75 + 255.0 * 0.25;
                }
            }
            let i = ((y * w + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    (w, h, px)
}

fn init() -> NotesState {
    let mut s = NotesState::new(demo_db());
    let cache = ImageCache::new(Arc::new(|| {}));
    let (w, h, px) = timeline_rgba();
    let img = cache.rgba(w, h, px);
    let _ = img.wait();
    s.set_image_source(cache, |_| None);
    s.insert_decoded_image(IMAGE_URL, img);
    s.take_actions();
    s
}

fn offset_of(s: &NotesState, needle: &str) -> usize {
    s.edit.text.find(needle).unwrap_or(0)
}

/// Scroll so the line holding `needle` sits `margin` below the top (`align` 0) or centred (0.5).
fn scroll_to(s: &mut NotesState, needle: &str, align: f32, margin: f32) {
    let at = offset_of(s, needle);
    let end = s.edit.text.len();
    s.edit.set_caret(at);
    s.request_scroll(ScrollRequest { at, align, margin, caret_after: end });
}

/// ProseMirror's `scrollIntoView` after typing: the caret's glyph box (1.21em of the 1.55em line)
/// ends `scrollMargin` 5 px above the viewport, so the line ends 5 - (1.55 - 1.21) / 2 em above it.
fn scroll_end(s: &mut NotesState) {
    let end = s.edit.text.len();
    s.edit.set_caret(end);
    let margin = 5.0 - (1.55 - 1.2109375) * 0.5 * 14.0 * s.zoom;
    s.request_scroll(ScrollRequest { at: end, align: 1.0, margin, caret_after: end });
}

fn select_first_line(s: &mut NotesState) {
    let end = s.edit.text.find('\n').unwrap_or(s.edit.text.len());
    s.edit.set_selection(0, end);
}

/// One per `reference/electron/notes-*` shot; dark and light come from `--theme`.
static SCENES: &[(&str, fn(&mut NotesState))] = &[
    ("notes-editor-top", |_| {}),
    ("notes-tabs", |s| {
        s.command_new();
        notes_ui::type_text(s, "# Meeting");
        s.command_new();
    }),
    // `scrollIntoView({ block: 'start' })` on the blockquote; the note is too short, so both
    // apps end up at the bottom.
    ("notes-editor-blocks", |s| scroll_to(s, "> Ship", 0.0, 0.0)),
    ("notes-editor-image", |s| scroll_to(s, "![Launch", 0.5, 0.0)),
    ("notes-browse", |s| {
        scroll_to(s, "- Collect", 0.0, 7.0);
        notes_ui::open_browse(s);
    }),
    ("notes-actions", |s| {
        scroll_to(s, "- Collect", 0.0, 7.0);
        notes_ui::open_actions(s);
    }),
    ("notes-slash-menu", |s| {
        notes_ui::press_enter(s);
        notes_ui::type_text(s, "/");
        scroll_end(s);
    }),
    ("notes-slash-filtered", |s| {
        notes_ui::press_enter(s);
        notes_ui::type_text(s, "/co");
        scroll_end(s);
    }),
    ("notes-emoji-suggest", |s| {
        notes_ui::press_enter(s);
        notes_ui::type_text(s, ":smi");
        scroll_end(s);
    }),
    ("notes-format-heading-menu", |s| {
        scroll_to(s, "- Collect", 0.0, 7.0);
        s.set_format_menu(Some(notes_ui::FbMenu::Heading));
    }),
    ("notes-format-text-menu", |s| {
        select_first_line(s);
        s.set_format_menu(Some(notes_ui::FbMenu::Text));
    }),
    ("notes-format-list-menu", |s| {
        scroll_to(s, "- Collect", 0.0, 7.0);
        s.set_format_menu(Some(notes_ui::FbMenu::List));
    }),
    ("notes-selection", select_first_line),
];

fn main() {
    let spec = AppSpec {
        scenes: SCENES,
        fonts: notes_ui::FONTS,
        families: notes_ui::FAMILIES,
        poll: Some(|s, now, tx| {
            let changed = notes_ui::notes_poll(s, now, tx);
            s.take_actions();
            changed
        }),
        ..AppSpec::new("Raycast Notes", (460.0, 520.0), init, notes_view)
    };
    App::new(spec)
        .window_options(WindowOptions { borderless: true, transparent: true, resizable: true, min_size: Some((320.0, 220.0)), ..Default::default() })
        .run();
}
