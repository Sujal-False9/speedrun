//! List-row dragging in the Notes gutter. The source stays in place until release, while a
//! translucent preview follows the pointer and a line marks the destination and nesting level.

use app_core::tokens::notes::editor as tk;
use notes_model::{Block, BlockKind, Edit, MoveDir};
use rune::{el, icon, row, text, Color, Cursor, Drag, El, Phase, PointerEvent, Tx};

use crate::palette::Palette;
use crate::state::NotesState;
use crate::widgets::font;

/// The grip takes the editor's normal padding, flush with the column edge.
const GRIP_W: f32 = tk::PAD_X;
const GRIP_H: f32 = 22.0;
/// The editor content keeps the original Notes inset.
pub(crate) const GUTTER: f32 = tk::PAD_X;
/// The column's right padding, where highlights and the drop line stop.
const RIGHT: f32 = tk::PAD_X + tk::SCROLLBAR_W;
/// The drop line: 2 points of the accent.
const DROP_LINE: f32 = 2.0;
/// The lifted copy's opacity.
const GHOST_OPACITY: f32 = 0.55;

/// The list row under the pointer, in the editor column's own points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ListHover {
    pub line: usize,
    pub top: f32,
    pub height: f32,
    depth: usize,
}

/// One line of the dragged list, as laid out (column points).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Row {
    pub line: usize,
    pub top: f32,
    pub height: f32,
    /// At the dragged item's level: a place it can drop beside.
    pub sibling: bool,
}

/// A grip drag in progress.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ListDrag {
    pub line: usize,
    /// The dragged row's top and height when the drag began.
    pub top: f32,
    pub height: f32,
    /// The pointer's offset from the row's top at the press.
    pub grab: f32,
    /// The pointer now, in column points.
    pub y: f32,
    column_top: f32,
    window_y: f32,
    pub dx: f32,
    /// What the lifted copy shows.
    pub label: String,
    pub marker: Marker,
    pub indent: usize,
    /// The list's lines, filled in as their layout is read back.
    pub rows: Vec<Row>,
    /// How many lines the list has (so `rows` is known complete).
    pub expected: usize,
    /// The pointer has moved since the press (a click doesn't lift a copy).
    pub lifted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Marker {
    Bullet,
    Ordered(u64),
    Task(bool),
}

/// Byte offset where line `line` starts.
fn line_start(text: &str, line: usize) -> usize {
    if line == 0 {
        return 0;
    }
    text.match_indices('\n').nth(line - 1).map_or(text.len(), |(i, _)| i + 1)
}

/// The lines of `line`'s list it can move among: the run of list lines around it no shallower
/// than it. Allow blank lines between items, as the editor's keyboard move does.
fn list_run(blocks: &[Block], line: usize, level: usize) -> Vec<(usize, bool)> {
    let in_run = |b: &&Block| b.is_blank() || b.list_indent().is_some_and(|l| l >= level);
    let first = line - blocks[..line].iter().rev().take_while(in_run).count();
    let end = line + 1 + blocks[line + 1..].iter().take_while(in_run).count();
    blocks[first..end].iter().filter_map(|b| b.list_indent().map(|indent| (b.line, indent == level))).collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Destination {
    slot: usize,
    y: f32,
    depth: usize,
}

/// A vertical insertion slot and the depth requested with the horizontal pointer movement.
fn destination(d: &ListDrag, em: f32) -> Option<Destination> {
    if d.rows.len() < d.expected || d.rows.is_empty() {
        return None;
    }
    let mut rows = d.rows.clone();
    rows.sort_by(|a, b| a.top.total_cmp(&b.top));
    let bottom = rows.last().map_or(0.0, |r| r.top + r.height);
    let first = rows.first()?;
    let last = rows.last()?;
    if d.y < first.top - first.height / 2.0 || d.y > bottom + last.height / 2.0 {
        return None;
    }
    let sibs: Vec<&Row> = rows.iter().filter(|r| r.sibling).collect();
    let current = sibs.iter().position(|r| r.line == d.line)?;
    // Each sibling spans down to the next sibling (its children included).
    let span = |i: usize| (sibs[i].top, sibs.get(i + 1).map_or(bottom, |n| n.top));
    let others: Vec<usize> = (0..sibs.len()).filter(|&i| i != current).collect();
    let slot = others.iter().filter(|&&i| {
        let (a, b) = span(i);
        d.y > (a + b) / 2.0
    }).count();
    let y = match others.get(slot) {
        Some(&i) => span(i).0,
        None => bottom,
    };
    let threshold = em * tk::LIST_INDENT_EM;
    if d.dx <= -threshold && d.indent > 0 {
        // Lift after the parent's subtree so following children keep their parent.
        return Some(Destination {slot: others.len(), y: bottom, depth: d.indent - 1});
    }
    if d.dx >= threshold && slot > 0 && d.indent < usize::from(rune::MAX_LIST_LEVEL) {
        return Some(Destination {slot, y, depth: d.indent + 1});
    }
    (slot != current).then_some(Destination {slot, y, depth: d.indent})
}

/// The editor column's pointer observer: finds the list row under the pointer.
pub(crate) fn on_move(s: &mut NotesState, ev: PointerEvent, tx: &mut Tx) {
    tx.live_only();
    if s.task_drag.is_some() || s.read_only() || ev.pressing {
        return;
    }
    // Over the grip itself: keep the line it belongs to.
    if let Some(h) = s.task_hover {
        let x = grip_x(h.depth, crate::view::em(s));
        if (x..x + GRIP_W).contains(&ev.x) && (h.top..=h.top + h.height).contains(&ev.y) {
            return;
        }
    }
    let col_top = ev.window_y - ev.y;
    let wx = ev.window_x.max(ev.window_x - ev.x + GUTTER + 1.0);
    tx.text_offset_at("note-editor", wx, ev.window_y, move |s: &mut NotesState, at, tx: &mut Tx| {
        let blocks = notes_model::parse_blocks(&s.edit.text);
        let hit = at.and_then(|at| blocks.get(notes_model::line_of_offset(&s.edit.text, at)));
        let Some((block, depth)) = hit.and_then(|block| block.list_indent().map(|depth| (block, depth))) else {
            s.task_hover = None;
            return;
        };
        let line = block.line;
        let last = last_byte(&s.edit.text, block);
        tx.text_line("note-editor", block.range.start, move |s: &mut NotesState, first, tx: &mut Tx| {
            let Some(first) = first else { s.task_hover = None; return };
            s.task_hover = Some(ListHover { line, top: first.rect[1] - col_top, height: first.rect[3], depth });
            if first.next.is_some_and(|next| next <= last) {
                tx.text_line("note-editor", last, move |s: &mut NotesState, end, _| {
                    if let (Some(hover), Some(end)) = (s.task_hover.as_mut().filter(|hover| hover.line == line), end) {
                        hover.height = end.rect[1] + end.rect[3] - first.rect[1];
                    }
                });
            }
        });
    });
}

fn last_byte(text: &str, block: &Block) -> usize {
    text.floor_char_boundary(block.range.end.saturating_sub(1)).max(block.range.start)
}

fn grip_x(depth: usize, em: f32) -> f32 {
    depth.min(usize::from(rune::MAX_LIST_LEVEL)) as f32 * em * tk::LIST_INDENT_EM
}

/// What draws over the field: the grip, the drop line and the lifted copy.
pub(crate) fn over(s: &NotesState, p: &Palette, em: f32) -> Vec<El> {
    let mut out = Vec::new();
    let (top, height, depth, dragging) = match (&s.task_drag, s.task_hover) {
        (Some(d), _) => (d.top, d.height, d.indent, true),
        (None, Some(h)) => (h.top, h.height, h.depth, false),
        _ => return out,
    };
    if dragging {
        for (key, fill) in [("list-source-dim", p.bg.alpha(0.7)), ("list-source-tint", p.sel)] {
            out.push(el().key(key).pin(Some(GUTTER - 4.0), Some(top), Some(RIGHT), None).h(height).radius(4.0).fill(fill));
        }
    }
    let y = top + (height - GRIP_H).max(0.0) / 2.0;
    out.push(
        el().key("list-grip")
            .role("button")
            .label("Drag to move")
            .help("Drag to move")
            .absolute(grip_x(depth, em), y)
            .size(GRIP_W, GRIP_H)
            .radius(4.0)
            .center()
            .fill(if dragging { p.sel } else { Color::TRANSPARENT })
            .hover_fill(p.sel)
            .cursor(if dragging { Cursor::Grabbing } else { Cursor::Grab })
            .drag_threshold(0.0)
            .no_window_drag()
            .on_drag(drag)
            .child(icon(&crate::icons::GRIP, 15.0).color(if dragging { p.text } else { p.text_3 })),
    );
    let Some(d) = s.task_drag.as_ref().filter(|d| d.lifted) else { return out };
    let marker = match d.marker {
        Marker::Task(checked) => el()
            .size(tk::CHECKBOX, tk::CHECKBOX)
            .radius(tk::CHECKBOX_RADIUS)
            .border(tk::CHECKBOX_BORDER, if checked { p.note_accent } else { p.text_2 })
            .fill(if checked { p.note_accent } else { Color::TRANSPARENT }),
        Marker::Bullet => el().size(em * 0.31, em * 0.31).radius(em).fill(p.note_accent),
        Marker::Ordered(number) => text(format!("{number}.")).font(font(em, 400)).color(p.text),
    };
    out.push(
        row()
            .key("list-ghost")
            .pin(Some((GUTTER + grip_x(d.indent, em) + d.dx).max(0.0)), Some(d.y - d.grab), Some(RIGHT), None)
            .h(d.height)
            .gap(em * tk::TASK_GAP_EM)
            .center_y()
            .opacity(GHOST_OPACITY)
            .child(marker)
            .child(text(d.label.clone()).font(font(em, 400)).color(p.text).truncate()),
    );
    if let Some(target) = destination(d, em) {
        let left = GUTTER - 4.0 + grip_x(target.depth, em);
        out.push(
            el().key("list-drop-line")
                .pin(Some(left), Some(target.y - DROP_LINE / 2.0), Some(RIGHT), None)
                .h(DROP_LINE)
                .radius(1.0)
                .fill(p.note_accent),
        );
    }
    out
}

fn reorder_edit(text: &str, drag: &ListDrag, target: Destination) -> Option<Edit> {
    let first = drag.rows.iter().map(|row| row.line).min()?;
    let last = drag.rows.iter().map(|row| row.line).max()?;
    let current = drag.rows.iter().filter(|row| row.sibling && row.line < drag.line).count();
    let direction = if target.slot < current { MoveDir::Up } else { MoveDir::Down };
    let range = line_start(text, first)..line_start(text, last + 1);
    let suffix_len = text.len() - range.end;
    let mut buffer = text.to_owned();
    let mut caret = line_start(text, drag.line);
    for _ in 0..current.abs_diff(target.slot) {
        let step = notes_model::move_list_item(&buffer, caret, direction)?;
        caret = step.new_caret(caret);
        buffer = step.apply(&buffer);
    }
    let nesting = if target.depth > drag.indent {
        Some(notes_model::indent_list_item(&buffer, caret)?)
    } else if target.depth < drag.indent {
        Some(notes_model::outdent_list_item(&buffer, caret)?)
    } else {
        None
    };
    if let Some(step) = nesting {
        caret = step.new_caret(caret);
        buffer = step.apply(&buffer);
    }
    let insert = buffer.get(range.start..buffer.len().checked_sub(suffix_len)?)?.to_owned();
    Some(Edit { caret: Some(caret), range, insert })
}

pub(crate) fn column_moved(s: &mut NotesState, rect: [f32; 4]) {
    if let Some(drag) = &mut s.task_drag {
        drag.column_top = rect[1];
        drag.y = drag.window_y - drag.column_top;
    }
}

fn track_pointer(drag: &mut ListDrag, pointer: &Drag) {
    drag.window_y = pointer.window_point()[1];
    drag.y = drag.window_y - drag.column_top;
    drag.dx = pointer.dx;
    drag.lifted |= pointer.dx.hypot(pointer.dy) > 3.0;
}

fn drag(s: &mut NotesState, d: &mut Drag, tx: &mut Tx) {
    match d.phase {
        Phase::Down => {
            let Some(h) = s.task_hover else { return };
            let text = &s.edit.text;
            let blocks = notes_model::parse_blocks(text);
            let Some(b) = blocks.get(h.line) else { return };
            let (marker, indent) = match b.kind {
                BlockKind::Bullet { indent } => (Marker::Bullet, indent),
                BlockKind::Ordered { n, indent } => (Marker::Ordered(n), indent),
                BlockKind::Task { checked, indent } => (Marker::Task(checked), indent),
                _ => return,
            };
            let label = notes_model::plain_text(text.get(b.content.clone()).unwrap_or(""));
            let grip_top = h.top + (h.height - GRIP_H).max(0.0) / 2.0;
            let y = grip_top + d.start_y;
            // The column's top in window points, to turn the lines' window rects into its own.
            let col_top = d.window_point()[1] - y;
            let run = list_run(&blocks, h.line, indent);
            s.task_drag = Some(ListDrag {
                line: h.line,
                top: h.top,
                height: h.height,
                grab: y - h.top,
                y,
                column_top: col_top,
                window_y: d.window_point()[1],
                dx: 0.0,
                label,
                marker,
                indent,
                rows: Vec::with_capacity(run.len()),
                expected: run.len(),
                lifted: false,
            });
            for (line, sibling) in run {
                let b = &blocks[line];
                let last = last_byte(&s.edit.text, b);
                tx.text_line("note-editor", b.range.start, move |s: &mut NotesState, first, tx: &mut Tx| {
                    let (Some(drag), Some(first)) = (s.task_drag.as_mut(), first) else { return };
                    drag.rows.push(Row { line, top: first.rect[1] - col_top, height: first.rect[3], sibling });
                    if first.next.is_none_or(|next| next > last) { return; }
                    tx.text_line("note-editor", last, move |s: &mut NotesState, end, _| {
                        let Some(end) = end else { return };
                        if let Some(row) = s.task_drag.as_mut().and_then(|drag| drag.rows.iter_mut().find(|row| row.line == line)) {
                            row.height = end.rect[1] + end.rect[3] - first.rect[1];
                        }
                    });
                });
            }
        }
        Phase::Move => {
            let Some(g) = s.task_drag.as_mut() else { return };
            track_pointer(g, d);
        }
        _ => {
            let Some(mut g) = s.task_drag.take() else { return };
            s.task_hover = None;
            track_pointer(&mut g, d);
            if d.cancelled() || !g.lifted || s.read_only() { return; }
            tx.read_layout("note-col", move |s: &mut NotesState, rect, tx| {
                if let Some(rect) = rect { g.y = g.window_y - rect[1]; }
                let Some(target) = destination(&g, crate::view::em(s)) else { return };
                let Some(edit) = reorder_edit(&s.edit.text, &g, target) else { return };
                crate::editing::apply(&mut s.edit, &edit);
                s.touch(tx);
                s.flush();
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_starts() {
        let t = "a\n- [ ] one\n- [ ] two";
        assert_eq!(line_start(t, 0), 0);
        assert_eq!(line_start(t, 1), 2);
        assert_eq!(line_start(t, 2), 12);
    }

    #[test]
    fn run_and_siblings() {
        let t = "intro\n- a\n  - [ ] a1\n\n1. b\n- [x] c\nafter";
        assert_eq!(list_run(&notes_model::parse_blocks(t), 4, 0), vec![(1, true), (2, false), (4, true), (5, true)]);
    }

    fn drag_at(y: f32) -> ListDrag {
        // Rows 20 high from y = 0: a (line 1), a1 (child), b (line 3), c (line 4). Dragging b.
        let rows = vec![
            Row { line: 1, top: 0.0, height: 20.0, sibling: true },
            Row { line: 2, top: 20.0, height: 20.0, sibling: false },
            Row { line: 3, top: 40.0, height: 20.0, sibling: true },
            Row { line: 4, top: 60.0, height: 20.0, sibling: true },
        ];
        ListDrag { line: 3, top: 40.0, height: 20.0, grab: 10.0, y, column_top: 0.0, window_y: y, dx: 0.0, label: "b".into(), marker: Marker::Bullet, indent: 0, expected: rows.len(), rows, lifted: true }
    }

    #[test]
    fn drop_slots() {
        // Over its own place: no move.
        assert_eq!(destination(&drag_at(50.0), 14.0), None);
        // Above a's middle: before a.
        assert_eq!(destination(&drag_at(5.0), 14.0), Some(Destination {slot: 0, y: 0.0, depth: 0}));
        // Below c's middle: after c, at the list's bottom.
        assert_eq!(destination(&drag_at(75.0), 14.0), Some(Destination {slot: 2, y: 80.0, depth: 0}));
        assert_eq!(destination(&drag_at(105.0), 14.0), None);
    }
}
