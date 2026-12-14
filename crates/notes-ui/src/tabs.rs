//! The document tab strip from Figma 81:213. Tabs hold note IDs; the editor owns the active draft.

use rune::{Cx, Cursor, Drag, El, Phase, Tx, icon, row, text};

use crate::palette::Palette;
use crate::state::{Nav, NotesAction, NotesState};
use crate::widgets::font;

pub const TAB_PREVIEW_SIZE: (f32, f32) = (154.0, 34.0);

pub struct TabDropGeometry {
    pub strip: [f32; 4],
    pub midpoints: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabDragPreview {
    pub title: String,
    pub position: (i32, i32),
    pub dark: Option<bool>,
    pub accent: app_core::tokens::Rgba,
    pub detaching: bool,
    pub outside: bool,
}

pub fn tab_preview_view(s: &Option<TabDragPreview>, cx: &mut Cx<Option<TabDragPreview>>) -> El {
    let view = row().w_full().h_full().center_y().px(10.0).radius(6.0);
    let Some(s) = s else { return view };
    let p = Palette::new(s.dark.unwrap_or_else(|| cx.system_dark()), s.accent);
    view.fill(p.panel).border(1.0, if s.detaching { p.note_accent } else { p.border })
        .opacity(0.92)
        .child(text(&s.title).min_w(0.0).font(font(12.5, 500)).color(p.text).truncate())
}

impl NotesState {
    pub(crate) fn end_tab_drag(&mut self) {
        self.tab_drop = None;
        if self.dragged_tab.take().is_some() {
            self.emit(NotesAction::TabDragPreview(None));
        }
    }
}

pub(crate) fn strip(s: &NotesState, p: &Palette, win: [f32; 2]) -> El {
    let mut strip = row().key("note-tabs").h(32.0).min_w(0.0).shrink().gap(1.0).scroll_x();
    for (index, id) in s.tabs.iter().enumerate() {
        let Some(note) = s.db.get(id) else { continue };
        let active = s.current_id() == Some(id.as_str());
        let title = if active { crate::actions::title(s) } else {
            let title = notes_model::note_title(&note.markdown);
            if title.is_empty() { "Untitled".into() } else { title }
        };
        let open_id = id.clone();
        let close_id = id.clone();
        let drag_id = id.clone();
        let drag_title = title.clone();
        let layout_id = id.clone();
        let drop = s.incoming_tab_drop.or(s.tab_drop);
        let marker = if drop == Some(index) { [0.0, 0.0, 0.0, 1.0] }
            else if drop == Some(s.tabs.len()) && index + 1 == s.tabs.len() { [0.0, 1.0, 0.0, 0.0] }
            else { [0.0; 4] };
        let label = row()
            .key(format!("note-tab-{id}")).role("tab").label(title.clone()).focus_selected(active)
            .help(title.clone()).h_full().pl(12.0).pr(4.0).min_w(0.0).center_y()
            .cursor(Cursor::Grab).no_window_drag()
            .on_press_tx(move |s: &mut NotesState, tx| {
                s.open(&open_id, Nav::Push);
                tx.focus("note-editor", false);
            })
            .drag_threshold(5.0)
            .on_drag(move |s: &mut NotesState, drag: &mut Drag, tx: &mut Tx| {
                reorder(s, &drag_id, &drag_title, drag, win);
                if drag.phase == Phase::Up && !drag.cancelled() && drag.dx.abs() >= 5.0 {
                    tx.focus("note-editor", false);
                }
            })
            .child(text(title).max_w(94.0).font(font(12.5, if active { 500 } else { 400 }))
                .color(if active { p.text } else { p.text_2 }).truncate());
        let close = row().key(format!("note-tab-close-{id}")).role("button").label("Close tab")
            .help("Close tab (Ctrl W)").size(16.0, 20.0).center().radius(4.0)
            .hover_fill(p.sel).no_window_drag()
            .on_press_tx(move |s: &mut NotesState, tx| {
                s.close_tab(&close_id);
                tx.focus("note-editor", false);
            })
            .child(icon(&crate::icons::XMARK, 10.0).color(p.text_2));
        strip = strip.child(row().h_full().pr(5.0).center_y().corners([6.0, 6.0, 0.0, 0.0])
            .fill(if active { p.bg } else { rune::Color::TRANSPARENT })
            .hover_fill(p.sel).border_sides(marker, p.note_accent)
            .on_layout_tx(move |s: &mut NotesState, bounds, tx| {
                s.tab_bounds.insert(layout_id.clone(), bounds);
                tx.live_only();
            })
            .child(label.opacity(if s.dragged_tab.as_deref() == Some(id) { 0.35 } else { 1.0 }))
            .child(close));
    }
    strip
}

fn reorder(s: &mut NotesState, id: &str, title: &str, drag: &Drag, win: [f32; 2]) {
    if drag.phase == Phase::Up {
        s.end_tab_drag();
    }
    let Some(from) = s.tabs.iter().position(|tab| tab == id) else { return };
    let [x, y] = drag.window_point();
    let Some(bounds) = s.tab_bounds.get(id) else { return };
    let target = if y >= bounds[1] - 8.0 && y <= bounds[1] + bounds[3] + 8.0 {
        Some(s.tabs.iter().enumerate().find(|(_, tab)| {
            s.tab_bounds.get(*tab).is_some_and(|r| x < r[0] + r[2] / 2.0)
        }).map_or(s.tabs.len(), |(i, _)| i))
    } else {
        None
    };
    let distance = drag.dx.hypot(drag.dy);
    let outside = x < 0.0 || y < 0.0 || x > win[0] || y > win[1];
    let detaching = s.tabs.len() > 1 && distance >= 24.0 && outside;
    match drag.phase {
        Phase::Down => {}
        Phase::Move if distance >= 5.0 => {
            s.tab_drop = target.filter(|&i| i != from && i != from + 1 && !detaching);
            if s.dragged_tab.as_deref() != Some(id) {
                s.dragged_tab = Some(id.to_owned());
            }
            if let Some(position) = drag.screen_point() {
                s.emit(NotesAction::TabDragPreview(Some(TabDragPreview {
                    title: title.to_owned(), position, dark: s.dark, accent: s.accent, detaching, outside,
                })));
            }
        }
        Phase::Move => {}
        Phase::Up => {
            if !drag.cancelled() && outside && distance >= 5.0
                && let Some(position) = drag.screen_point()
            {
                s.drop_tab_outside(id, position, detaching);
                return;
            }
            if let Some(to) = target && !drag.cancelled() && drag.dx.abs() >= 5.0 {
                let tab = s.tabs.remove(from);
                s.tabs.insert(if to > from { to - 1 } else { to }, tab);
            }
        }
    }
}
