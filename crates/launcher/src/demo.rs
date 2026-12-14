//! The demo data of `reference/electron/README.md` ("Demo data"), for the preview binary and tests.
//! Nothing here is personal; icons are drawn in code so no file is read.

use focus_engine::{FocusDb, FocusState, all_categories};
use notes_model::Note;

use crate::data::*;
use crate::state::LauncherState;

/// The fixed clock every demo scene runs on (2026-05-12 09:41 UTC).
pub const NOW: i64 = 1_778_578_860_000;

const MIN: i64 = 60_000;

/// A 32 x 32 RGBA icon of a page with a folded corner and a coloured mark.
pub fn page_icon(kind: &str) -> RgbaIcon {
    const N: usize = 32;
    let mut px = vec![0u8; N * N * 4];
    let mut put = |x: usize, y: usize, c: [u8; 4]| {
        let i = (y * N + x) * 4;
        px[i..i + 4].copy_from_slice(&c);
    };
    for y in 2..30 {
        for x in 6..26 {
            let corner = x > 18 && y < 10 && (x - 18) + (10 - y) > 8;
            if corner {
                continue;
            }
            let edge = x == 6 || x == 25 || y == 2 || y == 29;
            put(x, y, if edge { [205, 208, 214, 255] } else { [255, 255, 255, 255] });
        }
    }
    match kind {
        "txt" => {
            for row in 0..8 {
                for x in 9..23 {
                    put(x, 9 + row * 2, [160, 164, 172, 255]);
                }
            }
        }
        "png" => {
            for y in 14..25 {
                for x in 10..22 {
                    let sky = y < 20;
                    put(x, y, if sky { [48, 150, 255, 255] } else { [20, 105, 220, 255] });
                }
            }
        }
        "pdf" => {
            for y in 15..25 {
                for x in 11..21 {
                    put(x, y, [52, 76, 228, 255]);
                }
            }
            for i in 0..7 {
                put(16, 16 + i, [255, 255, 255, 255]);
                put(13 + i, 20, [255, 255, 255, 255]);
            }
        }
        _ => {
            for y in 12..26 {
                for x in 10..22 {
                    put(x, y, [0, 120, 212, 255]);
                }
            }
        }
    }
    RgbaIcon { width: N as u32, height: N as u32, rgba: px }
}

fn app_icon(rgb: [u8; 3]) -> RgbaIcon {
    const N: usize = 32;
    let mut px = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            if (dx * dx + dy * dy).sqrt() < 14.0 {
                let i = (y * N + x) * 4;
                px[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
    }
    RgbaIcon { width: N as u32, height: N as u32, rgba: px }
}

/// Clipboard history (newest first).
pub fn clips() -> Vec<Clip> {
    let rows: [(&str, &str, i64); 8] = [
        ("https://github.com/raycast/extensions", "Microsoft Edge", 2),
        ("npm run build && npm test", "Windows Terminal", 8),
        ("Thanks for the update! I'll review the draft this afternoon and send comments before 5.", "Slack", 25),
        ("{ \"name\": \"demo-app\", \"version\": \"1.0.0\" }", "Visual Studio Code", 62),
        ("Meeting moved to Thursday 3pm in Room 4B", "Outlook", 190),
        ("const total = items.reduce((sum, item) => sum + item.price, 0);", "Visual Studio Code", 300),
        ("https://example.com/pricing", "Microsoft Edge", 1500),
        ("Remember to renew the domain before March 3.", "Notepad", 2900),
    ];
    rows.iter().enumerate().map(|(i, (t, s, m))| Clip { id: format!("10000000-0000-4000-8000-{:012}", i + 1), text: (*t).into(), source: (*s).into(), at: NOW - m * MIN }).collect()
}

/// The seeded notes plus "Product launch plan" (the Search Notes shot), and one deleted note.
pub fn notes() -> Vec<Note> {
    let rows: [(&str, i64, i64, i64); 5] = [
        ("# Weekly planning\n\n- [ ] Review roadmap\n- [x] Send invoice\n- [ ] Book flights\n", 120, 4320, 0),
        ("# Design sync\n\nNotes from the Tuesday call.\n\n## Decisions\n\n- Keep the compact list rows\n- Move settings to the tray menu\n", 1500, 0, 0),
        ("# Reading list\n\n1. The Pragmatic Programmer\n2. Designing Data-Intensive Applications\n3. Refactoring UI\n", 5800, 0, 0),
        ("# Grocery list\n\n- [ ] Oat milk\n- [ ] Coffee beans\n- [ ] Lemons\n", 13000, 0, 0),
        ("# Old draft\n\nThis note was deleted.\n", 4000, 0, 2900),
    ];
    let mut out: Vec<Note> = Vec::new();
    for (i, (md, updated, pinned, deleted)) in rows.iter().enumerate() {
        let mut n = Note::new(format!("00000000-0000-4000-8000-{:012}", i + 1), *md, NOW - updated * MIN);
        n.created_at = NOW - (updated + 60) * MIN;
        n.updated_at = NOW - updated * MIN;
        n.pinned_at = (*pinned > 0).then(|| NOW - pinned * MIN);
        n.deleted_at = (*deleted > 0).then(|| NOW - deleted * MIN);
        out.push(n);
    }
    let mut launch = Note::new("00000000-0000-4000-8000-0000000000a1", "# Product launch plan\n\nA short overview of the **launch** checklist.\n", NOW - 30 * MIN);
    launch.updated_at = NOW - 30 * MIN;
    out.push(launch);
    out
}

/// A note that uses every inline style and an image, for the `launcher-notes-rich` preview scene
/// (not an Electron shot): the note and the picture its `rc-image://` link points at.
pub fn rich_note() -> (Note, RgbaIcon) {
    let md = "# Launch notes\n\nThe **bold**, *italic*, ~~struck~~ and `inline code` styles, a [link](https://example.com) and a bare https://example.com/docs url.\n\n![Mock-up](rc-image://mockup.png)\n\n- A **bold** bullet\n- [x] A *done* task\n\n> A quote with `code`\n";
    let mut n = Note::new("00000000-0000-4000-8000-0000000000b1", md, NOW - 5 * MIN);
    n.pinned_at = Some(NOW - MIN);
    let (w, h) = (360u32, 200u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba.extend_from_slice(&[(40 + x * 180 / w) as u8, (90 + y * 120 / h) as u8, 200, 255]);
        }
    }
    (n, RgbaIcon { width: w, height: h, rgba })
}

/// Focus state: the custom "Distractions" category, the last setup, and optionally a session.
/// `session` is `none`, `running` or `paused`.
pub fn focus_state(session: &str) -> FocusState {
    let running = session == "running";
    let session_json = if session == "none" {
        "null".to_string()
    } else {
        format!(
            r#"{{"id":"20000000-0000-4000-8000-000000000001","goal":"Write the quarterly report","mode":"block","durationMs":1500000,"link":null,
"items":[{{"type":"category","id":"c-demo"}},{{"type":"website","domain":"forum.demo-site.test","titles":[]}}],
"startedAt":{start},"accumulatedMs":390000,"runningSince":{since},"status":"{session}","pausedUntil":null,"breakNotified":false,"snoozed":{{}},"inTaskbar":false}}"#,
            start = NOW - 7 * MIN,
            since = if running { NOW.to_string() } else { "null".into() },
        )
    };
    let json = format!(
        r#"{{"session":{session_json},"lastSetup":{{"goal":"Write the quarterly report","mode":"block","durationMs":1500000,"link":null,
"items":[{{"type":"category","id":"social"}},{{"type":"category","id":"c-demo"}},{{"type":"website","domain":"news.ycombinator.com","titles":[]}}]}},
"categories":[{{"id":"c-demo","name":"Distractions","icon":"gamepad","builtin":false,"items":[{{"type":"app","name":"Demo Chat","exe":"rc-demo-chat"}},{{"type":"website","domain":"chat.demo-site.test","titles":[]}},{{"type":"website","domain":"videos.demo-site.test","titles":[]}}]}}],"history":[]}}"#
    );
    let db = FocusDb::from_json(&json);
    FocusState { session: db.session, last_setup: db.last_setup, categories: all_categories(&db.categories), now: NOW }
}

/// Demo files that match "report", in the order Electron lists them.
pub fn report_files() -> Vec<FileHit> {
    let f = |name: &str, dir: &str, kind: &str, bytes: u64, mins: i64| FileHit {
        name: name.into(),
        path: format!("C:\\Users\\Public\\{dir}\\{name}"),
        dir: false,
        icon: Some(page_icon(kind)),
        size: Some(bytes),
        modified: Some(NOW - mins * MIN),
    };
    vec![
        f("Report Cover.png", "Pictures", "png", 310_000, 8700),
        f("Report Draft.txt", "Documents", "txt", 48_000, 60),
        f("report-final.pdf", "Downloads", "pdf", 820_000, 300),
        f("Quarterly Report.pdf", "Documents", "pdf", 182_000, 130),
    ]
}

/// A few installed applications (the Electron shots use the capture machine's Start menu).
pub fn apps() -> Vec<AppEntry> {
    let app = |id: &str, name: &str, rgb: [u8; 3], path: &str| AppEntry { id: id.into(), name: name.into(), path: Some(path.into()), icon: Some(app_icon(rgb)) };
    vec![
        app("Microsoft.Calculator", "Calculator", [60, 60, 70], "C:\\Windows\\System32\\calc.exe"),
        app("MSEdge", "Microsoft Edge", [20, 150, 200], "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe"),
        app("Notepad", "Notepad", [90, 160, 230], "C:\\Windows\\System32\\notepad.exe"),
        app("WindowsTerminal", "Windows Terminal", [30, 30, 30], "C:\\Program Files\\WindowsApps\\wt.exe"),
    ]
}

/// Fills every data slot and pins the clock.
pub fn seed(s: &mut LauncherState) {
    s.set_clock(Some(NOW));
    s.set_apps(apps());
    s.set_running(["msedge".to_string()]);
    s.set_clips(clips());
    s.set_notes(notes());
    s.set_focus_state(focus_state("none"));
    s.set_app_choices(
        apps().into_iter().map(|a| AppChoice { name: a.name.clone(), exe: a.path.as_deref().map(crate::exe_of).unwrap_or_default(), icon: a.icon }).collect(),
    );
}
