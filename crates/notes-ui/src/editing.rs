//! Editing commands on the Markdown source in the `TextEdit`: what tiptap's commands and keymaps do
//! to the ProseMirror document in editor.ts / FormatBar.tsx, done to text with `notes-model`.
//!
//! Every command is one undo step (`TextEdit::undo_group`), so Ctrl+Z undoes a toggle, a slash
//! pick or a list move whole, as ProseMirror's history does.

use std::ops::Range;

use notes_model::{parse_blocks, parse_inline, BlockKind, BlockStyle, Edit, MoveDir, SpanKind};
use rune::TextEdit;

/// Applies `e` to the field as one undo step and places the caret.
pub fn apply(edit: &mut TextEdit, e: &Edit) {
    let old = edit.focus;
    let caret = e.new_caret(old);
    let range = e.range.clone();
    let insert = e.insert.clone();
    edit.undo_group(|ed| {
        ed.set_selection(range.start, range.end);
        if insert.is_empty() {
            if range.start != range.end {
                ed.insert("");
            }
        } else {
            ed.insert(&insert);
        }
        ed.set_caret(caret.min(ed.text.len()));
    });
    edit.break_history_group();
}

/// Replaces the selection (or the caret) with `s` as one undo step.
pub fn insert_text(edit: &mut TextEdit, s: &str) {
    let (a, b) = edit.range();
    apply(edit, &Edit { range: a..b, insert: s.to_string(), caret: Some(a + s.len()) });
}

/// The line under the caret.
pub fn caret_line(edit: &TextEdit) -> usize {
    notes_model::line_of_offset(&edit.text, edit.focus)
}

/// Lines touched by the selection, first to last.
pub fn selected_lines(edit: &TextEdit) -> Range<usize> {
    let (a, b) = edit.range();
    let first = notes_model::line_of_offset(&edit.text, a);
    let last = notes_model::line_of_offset(&edit.text, b);
    first..last + 1
}

/// An inline mark the format bar and shortcuts toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inline {
    Bold,
    Italic,
    Strike,
    Code,
    /// tiptap's Underline has no Markdown syntax; it is written as `<u>…</u>`, which tiptap's
    /// Markdown parser reads back as HTML.
    Underline,
}

impl Inline {
    fn delims(self) -> (&'static str, &'static str) {
        match self {
            Inline::Bold => ("**", "**"),
            Inline::Italic => ("*", "*"),
            Inline::Strike => ("~~", "~~"),
            Inline::Code => ("`", "`"),
            Inline::Underline => ("<u>", "</u>"),
        }
    }

    fn matches(self, k: &SpanKind) -> bool {
        matches!((self, k), (Inline::Bold, SpanKind::Bold) | (Inline::Italic, SpanKind::Italic) | (Inline::Strike, SpanKind::Strike) | (Inline::Code, SpanKind::Code))
    }
}

/// `(range, inner)` of every `<u>…</u>` pair on `text[line]`.
pub fn underline_spans(text: &str, line: Range<usize>) -> Vec<(Range<usize>, Range<usize>)> {
    let mut out = Vec::new();
    let s = &text[line.clone()];
    let mut i = 0;
    while let Some(o) = s[i..].find("<u>") {
        let open = i + o;
        let Some(c) = s[open + 3..].find("</u>") else { break };
        let close = open + 3 + c;
        out.push((line.start + open..line.start + close + 4, line.start + open + 3..line.start + close));
        i = close + 4;
    }
    out
}

/// `(range, inner)` of marks of kind `k` on the line holding `at`.
fn spans_of(text: &str, line: Range<usize>, k: Inline) -> Vec<(Range<usize>, Range<usize>)> {
    if k == Inline::Underline {
        return underline_spans(text, line);
    }
    parse_inline(text, line).into_iter().filter(|s| k.matches(&s.kind)).map(|s| (s.range, s.inner)).collect()
}

fn line_bounds(text: &str, at: usize) -> Range<usize> {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    start..end
}

/// Whether the caret (or the whole selection) sits inside a `k` mark: drives the format bar's
/// active state and the Text Style menu's accent rows.
pub fn has_inline(edit: &TextEdit, k: Inline) -> bool {
    let (a, b) = edit.range();
    let t = &edit.text;
    let line = line_bounds(t, a);
    if b > line.end {
        return false;
    }
    spans_of(t, line, k).iter().any(|(_, inner)| inner.start <= a && b <= inner.end)
}

/// Toggle mark `k` (tiptap `toggleBold()` and friends). With a selection inside one mark of that
/// kind its delimiters come off; otherwise the selection, trimmed of edge spaces, is wrapped. With
/// only a caret: inside a mark it comes off, else an empty pair goes in with the caret between.
pub fn toggle_inline(edit: &mut TextEdit, k: Inline) {
    let (a, b) = edit.range();
    let text = edit.text.clone();
    let line = line_bounds(&text, a);
    let (open, close) = k.delims();
    if b <= line.end
        && let Some((range, inner)) = spans_of(&text, line.clone(), k).into_iter().find(|(_, inner)| inner.start <= a && b <= inner.end)
    {
        let new = text[inner.clone()].to_string();
        let shift = inner.start - range.start;
        let sel = (a - shift, b - shift);
        apply(edit, &Edit { range, insert: new, caret: Some(sel.1) });
        edit.set_selection(sel.0, sel.1);
        return;
    }
    if a == b {
        let ins = format!("{open}{close}");
        apply(edit, &Edit { range: a..a, insert: ins, caret: Some(a + open.len()) });
        return;
    }
    // Wrap each selected line's part, skipping blank lines, last line first so offsets hold.
    let mut parts: Vec<Range<usize>> = Vec::new();
    let mut s = a;
    while s < b {
        let lb = line_bounds(&text, s);
        let e = lb.end.min(b);
        let seg = &text[s..e];
        let lead = seg.len() - seg.trim_start().len();
        let trail = seg.len() - seg.trim_end().len();
        if lead + trail < seg.len() {
            parts.push(s + lead..e - trail);
        }
        s = lb.end + 1;
    }
    if parts.is_empty() {
        return;
    }
    let first = parts[0].start;
    let last = parts[parts.len() - 1].end;
    let mut out = String::new();
    let mut at = first;
    for p in &parts {
        out.push_str(&text[at..p.start]);
        out.push_str(open);
        out.push_str(&text[p.clone()]);
        out.push_str(close);
        at = p.end;
    }
    let added = parts.len() * (open.len() + close.len());
    apply(edit, &Edit { range: first..last, insert: out, caret: Some(last + added - close.len()) });
    edit.set_selection(first + open.len(), last + added - close.len());
}

/// The kind of the line under the caret.
pub fn caret_kind(edit: &TextEdit) -> BlockKind {
    let blocks = parse_blocks(&edit.text);
    let line = caret_line(edit).min(blocks.len().saturating_sub(1));
    blocks.get(line).map_or(BlockKind::Blank, |b| b.kind.clone())
}

/// Restyles every selected line with what `pick` returns for it (lines it skips stay), keeping
/// the caret on its text. Lines are rewritten last first so earlier offsets stay valid.
fn restyle_lines(edit: &mut TextEdit, pick: impl Fn(&BlockKind) -> Option<BlockStyle>) -> bool {
    let lines = selected_lines(edit);
    let blocks = parse_blocks(&edit.text);
    let caret_ln = caret_line(edit);
    let col = blocks.get(caret_ln).map_or(0, |b| edit.focus.saturating_sub(b.content.start).min(b.content.len()));
    let mut text = edit.text.clone();
    let mut changed = false;
    for line in lines.rev() {
        let Some(b) = parse_blocks(&text).get(line).cloned() else { continue };
        let Some(style) = pick(&b.kind) else { continue };
        if let Some(e) = notes_model::set_block_style(&text, line, style, None) {
            text = e.apply(&text);
            changed = true;
        }
    }
    if !changed {
        return false;
    }
    let nb = parse_blocks(&text);
    let caret = nb.get(caret_ln).map_or(text.len(), |b| b.content.start + col.min(b.content.len()));
    let old_len = edit.text.len();
    apply(edit, &Edit { range: 0..old_len, insert: text, caret: Some(caret) });
    true
}

/// tiptap `toggleHeading({level})` on the selected lines; `0` is `setParagraph()` (Ctrl+Alt+0).
pub fn toggle_heading(edit: &mut TextEdit, level: u8) -> bool {
    restyle_lines(edit, |k| match (level, k) {
        (_, BlockKind::CodeFence { .. } | BlockKind::CodeLine | BlockKind::Rule | BlockKind::Image { .. }) => None,
        (0, BlockKind::Paragraph | BlockKind::Blank) => None,
        (0, _) => Some(BlockStyle::Text),
        (n, BlockKind::Heading(h)) if *h == n => Some(BlockStyle::Text),
        (n, _) => Some(BlockStyle::Heading(n)),
    })
}

/// `toggleBulletList()` / `toggleOrderedList()` / `toggleTaskList()` / `toggleBlockquote()`.
/// Mixed selections follow the first line: if it already has the style, every line loses it.
pub fn toggle_block(edit: &mut TextEdit, style: BlockStyle) -> bool {
    if style == BlockStyle::Code {
        return toggle_code_block(edit);
    }
    let blocks = parse_blocks(&edit.text);
    let first = selected_lines(edit).start;
    let has = |k: &BlockKind| {
        matches!(
            (style, k),
            (BlockStyle::Bullet, BlockKind::Bullet { .. })
                | (BlockStyle::Ordered, BlockKind::Ordered { .. })
                | (BlockStyle::Task, BlockKind::Task { .. })
                | (BlockStyle::Quote, BlockKind::Quote)
        )
    };
    let removing = blocks.get(first).is_some_and(|b| has(&b.kind));
    let multi = selected_lines(edit).len() > 1;
    restyle_lines(edit, |k| {
        if code_like(k) || (multi && matches!(k, BlockKind::Blank)) {
            return None;
        }
        // set_block_style toggles: give it the style only where the line's state must flip.
        (has(k) == removing).then_some(style)
    })
}

fn code_like(k: &BlockKind) -> bool {
    matches!(k, BlockKind::CodeFence { .. } | BlockKind::CodeLine | BlockKind::Rule | BlockKind::Image { .. })
}

/// `toggleCodeBlock()`: on a code line the fence comes off; otherwise the selected lines go
/// into a fence, the caret staying on its text.
pub fn toggle_code_block(edit: &mut TextEdit) -> bool {
    let blocks = parse_blocks(&edit.text);
    let line = caret_line(edit);
    if blocks.get(line).is_some_and(|b| b.is_code()) {
        if let Some(e) = notes_model::set_block_style(&edit.text, line, BlockStyle::Code, None) {
            apply(edit, &e);
            return true;
        }
        return false;
    }
    let lines = selected_lines(edit);
    if lines.len() == 1 {
        return match notes_model::set_block_style(&edit.text, line, BlockStyle::Code, None) {
            Some(mut e) => {
                let b = &blocks[line];
                let col = edit.focus.saturating_sub(b.content.start).min(b.content.len());
                e.caret = Some(b.range.start + 4 + col);
                apply(edit, &e);
                true
            }
            None => false,
        };
    }
    let start = blocks[lines.start].range.start;
    let end = blocks[lines.end - 1].range.end;
    let body = edit.text[start..end].to_string();
    let caret = edit.focus + 4;
    apply(edit, &Edit { range: start..end, insert: format!("```\n{body}\n```"), caret: Some(caret) });
    true
}

/// Ctrl+Enter: flip the task on the caret line (editor.ts `toggleTask`). False off a task.
pub fn toggle_task(edit: &mut TextEdit) -> bool {
    match notes_model::toggle_task_at_line(&edit.text, caret_line(edit)) {
        Some(e) => {
            apply(edit, &e);
            true
        }
        None => false,
    }
}

/// Flip the task on `line` (a checkbox click), leaving the caret where it is.
pub fn toggle_task_line(edit: &mut TextEdit, line: usize) -> bool {
    match notes_model::toggle_task_at_line(&edit.text, line) {
        Some(e) => {
            let (a, b) = (edit.anchor, edit.focus);
            apply(edit, &e);
            edit.set_selection(a, b);
            true
        }
        None => false,
    }
}

/// Alt+Shift+Up/Down (editor.ts `moveListItem`).
pub fn move_item(edit: &mut TextEdit, up: bool) -> bool {
    let dir = if up { MoveDir::Up } else { MoveDir::Down };
    match notes_model::move_list_item(&edit.text, edit.focus, dir) {
        Some(e) => {
            apply(edit, &e);
            true
        }
        None => false,
    }
}

/// Tab / Shift+Tab in a list item (tiptap `sinkListItem` / `liftListItem`).
pub fn indent(edit: &mut TextEdit, out: bool) -> bool {
    let e = if out { notes_model::outdent_list_item(&edit.text, edit.focus) } else { notes_model::indent_list_item(&edit.text, edit.focus) };
    match e {
        Some(e) => {
            apply(edit, &e);
            true
        }
        None => false,
    }
}

/// Enter. Lists and quotes continue or end (`notes_model::on_enter`, tiptap's list keymap);
/// anywhere else a new block starts on the next line (one line per block, see `form`).
pub fn enter(edit: &mut TextEdit) {
    let (a, b) = edit.range();
    if a != b {
        apply(edit, &Edit { range: a..b, insert: String::new(), caret: Some(a) });
    }
    let text = edit.text.clone();
    let caret = edit.focus;
    if let Some(e) = notes_model::on_enter(&text, caret) {
        apply(edit, &e);
        return;
    }
    insert_text(edit, "\n");
}

/// Backspace at the start of a block (ProseMirror `joinBackward` / tiptap list lift). Returns
/// false to let the field delete one character.
pub fn backspace(edit: &mut TextEdit) -> bool {
    let (a, b) = edit.range();
    if a != b || a == 0 {
        return false;
    }
    let text = edit.text.clone();
    let blocks = parse_blocks(&text);
    let line = notes_model::line_of_offset(&text, a);
    let Some(blk) = blocks.get(line) else { return false };
    let hidden_marker = blk.is_list() || matches!(blk.kind, BlockKind::Quote | BlockKind::Heading(_));
    if hidden_marker && a == blk.marker.end && !text[blk.marker.clone()].is_empty() {
        if blk.list_indent().is_some_and(|i| i > 0) {
            return indent(edit, true);
        }
        // The marker is drawn as nothing (or a bullet), so it goes as one: the block becomes text.
        let e = Edit { range: blk.range.start..blk.marker.end, insert: String::new(), caret: Some(blk.range.start) };
        apply(edit, &e);
        return true;
    }
    if a == blk.range.start && line >= 1 {
        let prev = &blocks[line - 1];
        if matches!(prev.kind, BlockKind::Image { .. } | BlockKind::Rule) {
            // An image or rule above is selected first, as ProseMirror selects the node.
            edit.set_selection(prev.range.start, prev.range.end);
            return true;
        }
    }
    false
}

/// Keeps a collapsed caret off the bytes the editor draws as a bullet, checkbox or image (the
/// field's model has no pills, so arrows and Home can land there). Left from the item's text goes
/// on to the line above; anywhere else in the marker the caret goes to the text.
pub fn snap_caret(edit: &mut TextEdit, prev: usize) {
    let (a, b) = edit.range();
    if a != b {
        return;
    }
    let blocks = parse_blocks(&edit.text);
    let line = notes_model::line_of_offset(&edit.text, a);
    let Some(blk) = blocks.get(line) else { return };
    let hidden = match blk.kind {
        BlockKind::Bullet { .. } | BlockKind::Ordered { .. } | BlockKind::Task { .. } | BlockKind::Heading(_) | BlockKind::Quote => blk.range.start..blk.marker.end,
        BlockKind::Image { .. } => blk.range.start..blk.range.end,
        _ => return,
    };
    if a < hidden.start || a >= hidden.end || (a == hidden.start && matches!(blk.kind, BlockKind::Image { .. })) {
        return;
    }
    // Left from the start of the item's text steps over the marker to the line above.
    let from_text = prev == hidden.end && a + 1 == prev;
    if from_text && line > 0 && !matches!(blk.kind, BlockKind::Image { .. }) {
        edit.set_caret(blk.range.start - 1);
    } else {
        edit.set_caret(hidden.end);
    }
}

/// The href of the link whose text holds byte `at` (code has no links).
pub(crate) fn link_url_at(text: &str, at: usize) -> Option<String> {
    let blocks = parse_blocks(text);
    let b = blocks.iter().find(|b| b.range.start <= at && at <= b.range.end)?;
    b.spans.iter().find_map(|s| match &s.kind {
        // The hidden `](url)` takes no room, so a click on the link's last glyph can land on it.
        SpanKind::Link { url } if s.inner.start <= at && at <= s.range.end => Some(text[url.clone()].to_string()),
        _ => None,
    })
}
