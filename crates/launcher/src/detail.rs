//! The detail pane of split lists: clipboard text, file information, a note preview, a category's
//! contents (`List.tsx` `detail`, `index.css` `.detail`, `.meta`).

use app_core::format::time_ago_at;
use app_core::tokens::launcher::detail as d;
use focus_engine::FocusItem;
use rune::{El, ScrollSpec, col, el, icon, row, text};

use crate::build::{ClipKind, clip_kind, format_size};
use crate::icons_data as ic;
use crate::model::{Item, ViewId};
use crate::state::LauncherState;
use crate::theme::{Pal, mono, ui};
use crate::ui::{ellipsis, label, pixels_icon};

/// The Windows file and clipboard views use a full-height preview and metadata
/// layout. Notes and focus categories retain the compact, padded detail pane.
pub fn detail_pane(s: &LauncherState, p: &Pal, selected: Option<&Item>) -> El {
    let pane = col().key("detail").grow(1.0).min_w(0.0).h_full().min_h(0.0);
    if matches!(s.view(), ViewId::Files | ViewId::Clipboard) {
        let pane = pane.border_sides([0.0, 0.0, 0.0, 2.0], p.sep).border_layout();
        return match selected {
            Some(item) if s.view() == ViewId::Files => pane.child(files_detail(s, p, item)),
            Some(item) => pane.child(clipboard_detail(s, p, item)),
            None => pane,
        };
    }
    let inner = col().px(d::PAD_X).py(d::PAD_Y).min_w(0.0);
    let inner = match (s.view(), selected) {
        (ViewId::Notes, Some(item)) => inner.child(notes_detail(s, p, item)),
        (ViewId::FocusCategories, Some(item)) => inner.child(categories_detail(s, p, item)),
        _ => inner,
    };
    pane.border_sides([0.0, 0.0, 0.0, 1.0], p.sep).border_layout().scroll(ScrollSpec::default()).child(inner)
}

/// `.meta`: a top rule, a title and `label … value` rows.
pub fn meta(p: &Pal, title: &str, rows: &[(String, String)]) -> El {
    let mut m = col().mt(d::META_MARGIN_TOP).border_sides([1.0, 0.0, 0.0, 0.0], p.sep).border_layout().child(
        row().pt(d::META_TITLE_PAD_TOP).pb(d::META_TITLE_PAD_BOTTOM).child(label(title, ui(d::META_TITLE_SIZE, 500).lh(14.5), p.text_2)),
    );
    for (k, v) in rows {
        m = m.child(
            row()
                .gap(d::META_ROW_GAP)
                .py(d::META_ROW_PAD_Y)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.sep)
                .border_layout()
                .child(label(k.clone(), ui(d::META_ROW_SIZE, 400).lh(15.5), p.text_2))
                .child(el().grow(1.0).min_w(0.0).justify_end().child(ellipsis(v.clone(), ui(d::META_ROW_SIZE, 400).lh(15.5), p.text))),
        );
    }
    m
}

// Windows comparison frames 37:1620 and 37:1047. Extra recorded fields
// (e.g. Modified) scroll independently without moving the preview.
fn metadata(
    p: &Pal,
    view: ViewId,
    rows: Vec<(&str, String)>,
    mut source_icon: Option<El>,
) -> El {
    let files = view == ViewId::Files;
    let (heading, heading_height, row_height, gap) = if files {
        ("Metadata", 49.0, 49.0, 16.0)
    } else {
        ("Information", 62.0, 48.0, 12.0)
    };
    let style = ui(19.0, 500).lh(23.0);
    let table = if files { col().w(731.0) } else { col().w_full().px(28.0) };
    let mut table = table.child(row().h(heading_height).center_y().child(label(heading, style, p.text_2)));
    let count = rows.len();
    for (index, (key, value)) in rows.into_iter().enumerate() {
        let height = if files && index == 3 { 45.0 } else { row_height };
        let mut field = row().w_full().h(height).center_y().gap(gap)
            .child(label(key, style, p.text_2));
        if index + 1 < count {
            field = field.border_sides([0.0, 0.0, if files { 1.5 } else { 1.0 }, 0.0], p.sep);
        }
        let mut content = row().grow(1.0).min_w(0.0).justify_end().center_y().gap(gap);
        if let Some(image) = source_icon.take() {
            content = content.child(image);
        }
        table = table.child(field.child(content.child(ellipsis(value, style, p.text).shrink())));
    }
    col().key("detail-metadata").grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(table)
}

fn clipboard_detail(s: &LauncherState, p: &Pal, item: &Item) -> El {
    let Some(clip) = s.clip_by_id(&item.id) else { return el() };
    let mut rows = s.clip_rows(clip);
    for (key, _) in &mut rows {
        *key = match *key {
            "Application" => "Source",
            "Content type" => "Type",
            other => other,
        };
    }
    let source_icon = s.apps.iter()
        .position(|app| app.name.eq_ignore_ascii_case(&clip.source))
        .and_then(|i| s.app_px.get(i)?.as_ref())
        .map(|px| pixels_icon(px, 25.0));
    let style = if clip_kind(&clip.text) == ClipKind::Code { mono(21.0, 400) } else { ui(22.0, 400) };
    let preview = col().key("clipboard-preview").h(362.0).px(36.0).pt(28.0)
        .scroll(ScrollSpec::default())
        .child(text(clip.text.clone()).font(style.lh(30.0)).color(p.text).wrap().selectable(true));
    col().w_full().h_full().child(preview)
        .child(el().w_full().h(2.0).fill(p.sep))
        .child(metadata(p, ViewId::Clipboard, rows, source_icon))
}

fn files_detail(s: &LauncherState, p: &Pal, item: &Item) -> El {
    let Some(i) = s.files.iter().position(|f| format!("file:{}", f.path) == item.id) else { return el() };
    let f = &s.files[i];
    let parent = std::path::Path::new(&f.path).parent().and_then(|p| p.to_str()).unwrap_or("");
    let mut rows = vec![
        ("Name", f.name.clone()),
        ("Where", parent.to_string()),
        ("Type", if f.dir { "Folder" } else { "File" }.to_string()),
    ];
    if let Some(size) = f.size {
        rows.push(("Size", format_size(size).replace(" KB", " kB")));
    }
    if let Some(m) = f.modified.filter(|m| *m != 0) {
        rows.push(("Modified", time_ago_at(m, s.now_ms())));
    }
    let image = match s.file_px.get(i).and_then(|x| x.as_ref()) {
        Some(px) => pixels_icon(px, 294.0),
        None => icon(if f.dir { &ic::FOLDER } else { &ic::BLANK_DOCUMENT }, 294.0).color(p.text_2),
    };
    let preview = el().key("file-preview").w_full().h(378.0).pr(40.0).pb(8.0).center().child(image);
    col().w_full().h_full().child(preview).child(metadata(p, ViewId::Files, rows, None))
}

fn categories_detail(s: &LauncherState, p: &Pal, item: &Item) -> El {
    let Some(c) = s.focus_state().and_then(|f| f.categories.iter().find(|c| c.id == item.id)) else { return el() };
    let rows: Vec<(String, String)> = c
        .items
        .iter()
        .map(|i| match i {
            FocusItem::App { name, .. } => ("App".to_string(), name.clone()),
            FocusItem::Website { domain, .. } => ("Website".to_string(), domain.clone()),
            FocusItem::Category { .. } => ("Website".to_string(), String::new()),
        })
        .collect();
    meta(p, "Apps & Websites", &rows)
}

fn notes_detail(s: &LauncherState, p: &Pal, item: &Item) -> El {
    let Some(note) = s.notes.iter().find(|n| n.id == item.id) else { return el() };
    crate::note_preview::note_preview(s, p, &note.markdown)
}
