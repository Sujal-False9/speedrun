//! Edit helpers for the styled-source editor: what `editor.ts` does with the ProseMirror document
//! (`toggleTask`, `moveListItem`, the slash menu commands, list Enter/Tab) done on Markdown text.
//!
//! Every helper is a pure function from the text to an [`Edit`]: one replaced byte range, the text
//! that replaces it, and where the caret goes. Apply it with [`Edit::apply`]. Helpers return `None`
//! when the command does not apply at that spot (the editor then falls back to its default key
//! behaviour). Offsets are byte offsets and must sit on character boundaries.

use std::ops::Range;

use crate::blocks::{indent_cols, parse_blocks, Block, BlockKind};
use crate::md::js_trim;

/// Replace `range` of the old text with `insert`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub range: Range<usize>,
    pub insert: String,
    /// Where the caret goes, as an offset into the *new* text. `None`: keep the old caret, shifted
    /// by the edit (see [`Edit::map_offset`]).
    pub caret: Option<usize>,
}

impl Edit {
    /// The text after the edit. An out-of-range edit returns the text unchanged.
    pub fn apply(&self, text: &str) -> String {
        match (text.get(..self.range.start), text.get(self.range.end..)) {
            (Some(head), Some(tail)) if self.range.start <= self.range.end => format!("{head}{}{tail}", self.insert),
            _ => text.to_string(),
        }
    }

    /// Moves an old offset through the edit. Offsets inside the replaced range land at the end of
    /// the inserted text.
    pub fn map_offset(&self, pos: usize) -> usize {
        if pos <= self.range.start {
            pos
        } else if pos >= self.range.end {
            pos - self.range.len() + self.insert.len()
        } else {
            self.range.start + self.insert.len()
        }
    }

    /// The caret after the edit, given the caret before it.
    pub fn new_caret(&self, old_caret: usize) -> usize {
        self.caret.unwrap_or_else(|| self.map_offset(old_caret))
    }
}

/// The 0-based line containing `offset` (clamped to the text).
pub fn line_of_offset(text: &str, offset: usize) -> usize {
    text.as_bytes()[..offset.min(text.len())].iter().filter(|&&b| b == b'\n').count()
}

fn caret_line(text: &str, blocks: &[Block], caret: usize) -> usize {
    line_of_offset(text, caret).min(blocks.len().saturating_sub(1))
}

// ------------------------------------------------------------------ slash menu

/// What a slash-menu item turns the current line into (editor.ts `SLASH_ITEMS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockStyle {
    Text,
    Heading(u8),
    Bullet,
    Ordered,
    Task,
    Quote,
    Code,
    Divider,
}

/// One slash-menu row. `style` is `None` for the Image row, which opens a file picker instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlashItem {
    pub id: &'static str,
    pub title: &'static str,
    pub hint: &'static str,
    pub keywords: &'static [&'static str],
    pub style: Option<BlockStyle>,
}

/// editor.ts:21-44, same order, titles, hints and keywords.
pub const SLASH_ITEMS: [SlashItem; 11] = [
    SlashItem { id: "text", title: "Text", hint: "", keywords: &["paragraph", "plain"], style: Some(BlockStyle::Text) },
    SlashItem { id: "h1", title: "Heading 1", hint: "#", keywords: &["title", "h1"], style: Some(BlockStyle::Heading(1)) },
    SlashItem { id: "h2", title: "Heading 2", hint: "##", keywords: &["subtitle", "h2"], style: Some(BlockStyle::Heading(2)) },
    SlashItem { id: "h3", title: "Heading 3", hint: "###", keywords: &["h3"], style: Some(BlockStyle::Heading(3)) },
    SlashItem { id: "bullet", title: "Bullet List", hint: "-", keywords: &["unordered", "ul"], style: Some(BlockStyle::Bullet) },
    SlashItem { id: "ordered", title: "Ordered List", hint: "1.", keywords: &["numbered", "ol"], style: Some(BlockStyle::Ordered) },
    SlashItem { id: "task", title: "Task List", hint: "[]", keywords: &["todo", "checkbox", "check"], style: Some(BlockStyle::Task) },
    SlashItem { id: "quote", title: "Blockquote", hint: ">", keywords: &["quote", "citation"], style: Some(BlockStyle::Quote) },
    SlashItem { id: "code", title: "Code Block", hint: "```", keywords: &["snippet", "pre"], style: Some(BlockStyle::Code) },
    SlashItem { id: "divider", title: "Horizontal Rule", hint: "---", keywords: &["divider", "separator", "hr"], style: Some(BlockStyle::Divider) },
    SlashItem { id: "image", title: "Image", hint: "", keywords: &["picture", "photo", "screenshot"], style: None },
];

impl BlockStyle {
    /// The style of a slash item id (`"h2"`, `"bullet"`, ...). `"image"` and unknown ids give `None`.
    pub fn from_slash_id(id: &str) -> Option<BlockStyle> {
        SLASH_ITEMS.iter().find(|i| i.id == id).and_then(|i| i.style)
    }
}

/// Runs a slash-menu command on `line`.
///
/// `slash` is the range of the typed `/query` text; it is deleted first (editor.ts `chain(...)
/// .deleteRange(range)`). Headings and Text *set* the block; lists, quote and code *toggle*, so
/// choosing Bullet List on a bullet turns it back into text, as tiptap's `toggleBulletList` does.
/// Divider inserts a rule after the block (replacing it when the block is empty) and leaves the caret
/// on a fresh empty line below. Code wraps the line in a fence; on a code line it removes the fence.
pub fn set_block_style(text: &str, line: usize, style: BlockStyle, slash: Option<Range<usize>>) -> Option<Edit> {
    let blocks = parse_blocks(text);
    let blk = blocks.get(line)?;
    if blk.is_code() {
        return if style == BlockStyle::Code { unwrap_code(text, &blocks, line) } else { None };
    }
    let lr = blk.range.clone();

    // The line without the slash text, parsed on its own to find its marker and content.
    let (stripped, slash_col) = match slash {
        Some(s) if s.start >= lr.start && s.end <= lr.end && s.start <= s.end => {
            (format!("{}{}", &text[lr.start..s.start], &text[s.end..lr.end]), Some(s.start - lr.start))
        }
        _ => (text[lr.clone()].to_string(), None),
    };
    let own = parse_blocks(&stripped);
    let b0 = own.first()?;
    let lead_list = if b0.is_list() { stripped[..b0.marker.start].to_string() } else { String::new() };
    let content = &stripped[b0.content.clone()];
    let col = slash_col.map_or(content.len(), |c| c.saturating_sub(b0.content.start).min(content.len()));

    if style == BlockStyle::Divider {
        let prev_para = line > 0 && blocks[line - 1].kind == BlockKind::Paragraph;
        let insert = if js_trim(content).is_empty() && !b0.is_list() {
            format!("{}---\n", if prev_para { "\n" } else { "" })
        } else {
            format!("{stripped}\n\n---\n")
        };
        let caret = lr.start + insert.len();
        return Some(Edit { range: lr, insert, caret: Some(caret) });
    }

    let same = matches!(
        (style, &b0.kind),
        (BlockStyle::Bullet, BlockKind::Bullet { .. })
            | (BlockStyle::Ordered, BlockKind::Ordered { .. })
            | (BlockStyle::Task, BlockKind::Task { .. })
            | (BlockStyle::Quote, BlockKind::Quote)
    );
    let prefix = if same {
        String::new()
    } else {
        match style {
            BlockStyle::Text | BlockStyle::Divider | BlockStyle::Code => String::new(),
            BlockStyle::Heading(n) => format!("{} ", "#".repeat(usize::from(n.clamp(1, 3)))),
            BlockStyle::Bullet => format!("{lead_list}- "),
            BlockStyle::Ordered => format!("{lead_list}{}. ", next_ordered(&blocks, line, blk.list_indent().unwrap_or(0))),
            BlockStyle::Task => format!("{lead_list}- [ ] "),
            BlockStyle::Quote => "> ".to_string(),
        }
    };

    if style == BlockStyle::Code {
        let insert = format!("```\n{content}\n```");
        let caret = lr.start + 4 + col;
        return Some(Edit { range: lr, insert, caret: Some(caret) });
    }

    let caret = lr.start + prefix.len() + col;
    Some(Edit { range: lr, insert: format!("{prefix}{content}"), caret: Some(caret) })
}

/// The number for a new ordered item at `indent`: one more than the ordered item just above at the
/// same level, else 1.
fn next_ordered(blocks: &[Block], line: usize, indent: usize) -> u64 {
    for b in blocks[..line].iter().rev() {
        match (&b.kind, b.list_indent()) {
            (BlockKind::Ordered { n, indent: i }, _) if *i == indent => return n + 1,
            (_, Some(i)) if i > indent => {}
            (BlockKind::Blank, _) => {}
            _ => break,
        }
    }
    1
}

fn unwrap_code(text: &str, blocks: &[Block], line: usize) -> Option<Edit> {
    let open = (0..=line).rev().find(|&i| matches!(blocks[i].kind, BlockKind::CodeFence { closing: false, .. }))?;
    let close = (line.max(open + 1)..blocks.len()).find(|&i| matches!(blocks[i].kind, BlockKind::CodeFence { closing: true, .. }));
    let inner_end = close.unwrap_or(blocks.len());
    let start = blocks[open].range.start;
    let end = blocks[close.unwrap_or(blocks.len() - 1)].range.end;
    let inner: Vec<&str> = (open + 1..inner_end).map(|i| &text[blocks[i].range.clone()]).collect();
    let caret = if line > open && line < inner_end { start + (blocks[line].range.start - blocks[open + 1].range.start) } else { start };
    Some(Edit { range: start..end, insert: inner.join("\n"), caret: Some(caret) })
}

// ------------------------------------------------------------------ tasks

/// Flips the checkbox of the task on `line` (editor.ts `toggleTask`, Ctrl+Enter). `None` when the
/// line is not a task.
pub fn toggle_task_at_line(text: &str, line: usize) -> Option<Edit> {
    let blocks = parse_blocks(text);
    let b = blocks.get(line)?;
    let BlockKind::Task { checked, .. } = b.kind else { return None };
    let open = b.marker.start + text[b.marker.clone()].find('[')?;
    Some(Edit { range: open + 1..open + 2, insert: if checked { " " } else { "x" }.to_string(), caret: None })
}

// ------------------------------------------------------------------ Enter

fn marker_text(text: &str, b: &Block, next: bool) -> Option<String> {
    let m = &text[b.marker.clone()];
    match b.kind {
        BlockKind::Bullet { .. } => Some(format!("{} ", m.get(..1)?)),
        BlockKind::Task { .. } => Some(format!("{} [ ] ", m.get(..1)?)),
        BlockKind::Ordered { n, .. } => {
            let digits = m.bytes().take_while(u8::is_ascii_digit).count();
            Some(format!("{}{} ", if next { n + 1 } else { n }, m.get(digits..digits + 1)?))
        }
        BlockKind::Quote => Some("> ".to_string()),
        _ => None,
    }
}

/// The text Enter inserts at the end of a list item or quote line: a newline, the same indent, and
/// the next marker (`- `, `- [ ] ` unchecked, the next number, `> `). `None` for other lines.
pub fn list_continuation(text: &str, line: usize) -> Option<String> {
    let blocks = parse_blocks(text);
    let b = blocks.get(line)?;
    let marker = marker_text(text, b, true)?;
    Some(format!("\n{}{}", &text[b.range.start..b.marker.start], marker))
}

/// What Enter does in a list item or quote (tiptap's list and blockquote keymaps):
/// - on an item with text: a new item at the caret, text after the caret moves into it;
/// - with the caret before the text: an empty item above;
/// - on an empty item: leave the list (one level out when nested, else the marker is removed).
///
/// `None` means plain Enter. Ordered numbers after the new item are not renumbered; Markdown
/// renderers number sequentially anyway.
pub fn on_enter(text: &str, caret: usize) -> Option<Edit> {
    let blocks = parse_blocks(text);
    let line = caret_line(text, &blocks, caret);
    let b = blocks.get(line)?;
    if !b.is_list() && b.kind != BlockKind::Quote {
        return None;
    }
    let caret = caret.clamp(b.range.start, b.range.end);
    if js_trim(&text[b.content.clone()]).is_empty() {
        let out = if b.list_indent().is_some_and(|i| i > 0) { outdent_list_item(text, caret) } else { None };
        return out.or(Some(Edit { range: b.range.clone(), insert: String::new(), caret: Some(b.range.start) }));
    }
    let lead = &text[b.range.start..b.marker.start];
    if caret <= b.marker.end {
        if b.kind == BlockKind::Quote {
            return None;
        }
        let insert = format!("{lead}{}\n", marker_text(text, b, false)?);
        let new_caret = caret + insert.len();
        return Some(Edit { range: b.range.start..b.range.start, insert, caret: Some(new_caret) });
    }
    let insert = format!("\n{lead}{}", marker_text(text, b, true)?);
    let new_caret = caret + insert.len();
    Some(Edit { range: caret..caret, insert, caret: Some(new_caret) })
}

// ------------------------------------------------------------------ indent / outdent / move

/// One past the last line of the list item at `idx` and everything nested under it. Blank lines only
/// count when more nested items follow.
fn subtree_end(blocks: &[Block], idx: usize) -> usize {
    let level = blocks[idx].list_indent().unwrap_or(0);
    let mut last = idx + 1;
    let mut j = idx + 1;
    while j < blocks.len() {
        if blocks[j].list_indent().is_some_and(|i| i > level) {
            j += 1;
            last = j;
        } else if blocks[j].is_blank() {
            j += 1;
        } else {
            break;
        }
    }
    last
}

/// Columns from the start of the line to where the item's text starts (`"  - "` is 4).
fn content_cols(text: &str, b: &Block) -> usize {
    let lead = indent_cols(&text[b.range.start..b.marker.start]);
    let m = &text[b.marker.clone()];
    let tok = m.find([' ', '\t']).unwrap_or(m.len());
    let ws = m[tok..].bytes().take_while(|&c| c == b' ' || c == b'\t').count().clamp(1, 4);
    lead + tok + ws
}

fn lead_cols(text: &str, b: &Block) -> usize {
    indent_cols(&text[b.range.start..b.marker.start])
}

/// Re-indents lines `from..to` by `delta` columns (leading whitespace becomes spaces) and keeps the
/// caret on its text.
fn shift_lines(text: &str, blocks: &[Block], from: usize, to: usize, delta: isize, caret: usize) -> Edit {
    let caret_ln = caret_line(text, blocks, caret);
    let start = blocks[from].range.start;
    let stop = blocks[to - 1].range.end;
    let mut out = String::new();
    let mut new_caret = start;
    for i in from..to {
        let b = &blocks[i];
        if i > from {
            out.push_str(&text[blocks[i - 1].range.end..b.range.start]);
        }
        let old = &text[b.range.clone()];
        let line_start = out.len();
        let (new_line, lead_old, lead_new) = if b.is_blank() {
            (old.to_string(), 0, 0)
        } else {
            let lead_len = b.marker.start - b.range.start;
            let cols = (indent_cols(&old[..lead_len]) as isize + delta).max(0) as usize;
            (format!("{}{}", " ".repeat(cols), &old[lead_len..]), lead_len, cols)
        };
        if i == caret_ln {
            let col = caret.saturating_sub(b.range.start);
            let new_col = if col >= lead_old { col - lead_old + lead_new } else { col.min(lead_new) };
            new_caret = start + line_start + new_col;
        }
        out.push_str(&new_line);
    }
    Edit { range: start..stop, insert: out, caret: Some(new_caret) }
}

/// Tab on a list item (tiptap `sinkListItem`): nests it, with its children, under the previous item
/// at the same level. `None` when there is no such item.
pub fn indent_list_item(text: &str, caret: usize) -> Option<Edit> {
    let blocks = parse_blocks(text);
    let line = caret_line(text, &blocks, caret);
    let level = blocks.get(line)?.list_indent()?;
    let mut k = line;
    let sibling = loop {
        if k == 0 {
            return None;
        }
        k -= 1;
        let p = &blocks[k];
        match p.list_indent() {
            Some(i) if i > level => {}
            Some(i) if i == level => break k,
            Some(_) => return None,
            None if p.is_blank() => {}
            None => return None,
        }
    };
    let delta = content_cols(text, &blocks[sibling]) as isize - lead_cols(text, &blocks[line]) as isize;
    if delta <= 0 {
        return None;
    }
    Some(shift_lines(text, &blocks, line, subtree_end(&blocks, line), delta, caret))
}

/// Shift+Tab on a list item (tiptap `liftListItem`): moves it, with its children, one level out. A
/// top-level item without children becomes a paragraph. `None` otherwise.
pub fn outdent_list_item(text: &str, caret: usize) -> Option<Edit> {
    let blocks = parse_blocks(text);
    let line = caret_line(text, &blocks, caret);
    let b = blocks.get(line)?;
    let level = b.list_indent()?;
    let end = subtree_end(&blocks, line);
    if level == 0 {
        if end != line + 1 {
            return None;
        }
        let mut edit = set_block_style(text, line, BlockStyle::Text, None)?;
        edit.caret = Some(b.range.start + caret.saturating_sub(b.content.start));
        return Some(edit);
    }
    let mut k = line;
    let parent = loop {
        if k == 0 {
            return None;
        }
        k -= 1;
        let p = &blocks[k];
        match p.list_indent() {
            Some(i) if i < level => break k,
            Some(_) => {}
            None if p.is_blank() => {}
            None => return None,
        }
    };
    let delta = lead_cols(text, &blocks[parent]) as isize - lead_cols(text, b) as isize;
    if delta >= 0 {
        return None;
    }
    Some(shift_lines(text, &blocks, line, end, delta, caret))
}

/// Direction for [`move_list_item`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveDir {
    Up,
    Down,
}

/// Swaps the list item under the caret, with everything nested under it, with its neighbour at the
/// same level (editor.ts `moveListItem`, Alt+Shift+Up/Down). Blank lines between the two stay where
/// they are. The caret keeps its position inside the moved item. `None` at the first or last item.
pub fn move_list_item(text: &str, caret: usize, dir: MoveDir) -> Option<Edit> {
    let blocks = parse_blocks(text);
    let line = caret_line(text, &blocks, caret);
    let level = blocks.get(line)?.list_indent()?;
    let end = subtree_end(&blocks, line);
    let item_start = blocks[line].range.start;
    let item_end = blocks[end - 1].range.end;
    let item = &text[item_start..item_end];
    let caret_in_item = caret.clamp(item_start, item_end) - item_start;

    match dir {
        MoveDir::Up => {
            let mut k = line;
            let sib = loop {
                if k == 0 {
                    return None;
                }
                k -= 1;
                let p = &blocks[k];
                match p.list_indent() {
                    Some(i) if i > level => {}
                    Some(i) if i == level => break k,
                    Some(_) => return None,
                    None if p.is_blank() => {}
                    None => return None,
                }
            };
            let sib_end = subtree_end(&blocks, sib);
            let sib_start = blocks[sib].range.start;
            let sib_text_end = blocks[sib_end - 1].range.end;
            let sibling = &text[sib_start..sib_text_end];
            let gap = &text[sib_text_end..item_start];
            Some(Edit { range: sib_start..item_end, insert: format!("{item}{gap}{sibling}"), caret: Some(sib_start + caret_in_item) })
        }
        MoveDir::Down => {
            let mut j = end;
            while j < blocks.len() && blocks[j].is_blank() {
                j += 1;
            }
            if blocks.get(j)?.list_indent() != Some(level) {
                return None;
            }
            let sib_end = subtree_end(&blocks, j);
            let sib_start = blocks[j].range.start;
            let sib_text_end = blocks[sib_end - 1].range.end;
            let sibling = &text[sib_start..sib_text_end];
            let gap = &text[item_end..sib_start];
            let new_caret = item_start + sibling.len() + gap.len() + caret_in_item;
            Some(Edit { range: item_start..sib_text_end, insert: format!("{sibling}{gap}{item}"), caret: Some(new_caret) })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, e: Option<Edit>) -> (String, usize) {
        let e = e.expect("edit expected");
        (e.apply(text), e.new_caret(0))
    }

    /// Splits `|` out of a string to get the caret offset.
    fn caret(s: &str) -> (String, usize) {
        let i = s.find('|').expect("no caret marker");
        (s.replacen('|', "", 1), i)
    }

    fn with_caret(text: &str, at: usize) -> String {
        format!("{}|{}", &text[..at], &text[at..])
    }

    #[test]
    fn edit_basics() {
        let e = Edit { range: 2..4, insert: "XYZ".into(), caret: None };
        assert_eq!(e.apply("abcdef"), "abXYZef");
        assert_eq!(e.map_offset(1), 1);
        assert_eq!(e.map_offset(3), 5);
        assert_eq!(e.map_offset(6), 7);
        assert_eq!(e.apply("ab"), "ab");
    }

    #[test]
    fn toggles_tasks() {
        let t = "- [ ] a\n  - [x] b\n- plain";
        assert_eq!(toggle_task_at_line(t, 0).unwrap().apply(t), "- [x] a\n  - [x] b\n- plain");
        assert_eq!(toggle_task_at_line(t, 1).unwrap().apply(t), "- [ ] a\n  - [ ] b\n- plain");
        assert!(toggle_task_at_line(t, 2).is_none());
        assert!(toggle_task_at_line(t, 9).is_none());
        // caret is untouched
        assert_eq!(toggle_task_at_line(t, 0).unwrap().new_caret(5), 5);
        assert_eq!(toggle_task_at_line("- [X] a", 0).unwrap().apply("- [X] a"), "- [ ] a");
    }

    #[test]
    fn slash_items_table() {
        assert_eq!(SLASH_ITEMS.len(), 11);
        assert_eq!(BlockStyle::from_slash_id("h3"), Some(BlockStyle::Heading(3)));
        assert_eq!(BlockStyle::from_slash_id("divider"), Some(BlockStyle::Divider));
        assert_eq!(BlockStyle::from_slash_id("image"), None);
        assert_eq!(BlockStyle::from_slash_id("nope"), None);
        assert_eq!(SLASH_ITEMS[6].title, "Task List");
        assert_eq!(SLASH_ITEMS[8].hint, "```");
    }

    fn slash(text: &str, line: usize, style: BlockStyle) -> (String, usize) {
        let start = text.find('/').expect("slash");
        let end = text[start..].find(['\n', ' ']).map_or(text.len(), |p| start + p);
        let e = set_block_style(text, line, style, Some(start..end));
        let e = e.expect("edit");
        (e.apply(text), e.new_caret(start))
    }

    #[test]
    fn slash_sets_headings_and_text() {
        assert_eq!(slash("/h1", 0, BlockStyle::Heading(1)), ("# ".into(), 2));
        assert_eq!(slash("intro\n/h2", 1, BlockStyle::Heading(2)), ("intro\n## ".into(), 9));
        // content after the slash text is kept, caret sits where the slash was
        assert_eq!(slash("/h3 title", 0, BlockStyle::Heading(3)), ("### title".into(), 4));
        // replaces an existing marker
        assert_eq!(slash("## old /h1", 0, BlockStyle::Heading(1)), ("# old ".into(), 6));
        assert_eq!(slash("- item /text", 0, BlockStyle::Text), ("item ".into(), 5));
        assert_eq!(slash("> q/text", 0, BlockStyle::Text), ("q".into(), 1));
    }

    #[test]
    fn slash_lists_toggle() {
        assert_eq!(slash("/bullet", 0, BlockStyle::Bullet), ("- ".into(), 2));
        assert_eq!(slash("word /bullet", 0, BlockStyle::Bullet), ("- word ".into(), 7));
        assert_eq!(slash("- a /bullet", 0, BlockStyle::Bullet), ("a ".into(), 2));
        assert_eq!(slash("1. a /task", 0, BlockStyle::Task), ("- [ ] a ".into(), 8));
        assert_eq!(slash("- [x] a /task", 0, BlockStyle::Task), ("a ".into(), 2));
        assert_eq!(slash("  - a /ordered", 0, BlockStyle::Ordered), ("  1. a ".into(), 7));
        assert_eq!(slash("1. one\n2. two\n/ordered", 2, BlockStyle::Ordered), ("1. one\n2. two\n3. ".into(), 17));
        assert_eq!(slash("1. one\n  - sub\n/ordered", 2, BlockStyle::Ordered), ("1. one\n  - sub\n2. ".into(), 18));
        assert_eq!(slash("text\n/quote", 1, BlockStyle::Quote), ("text\n> ".into(), 7));
        assert_eq!(slash("> a /quote", 0, BlockStyle::Quote), ("a ".into(), 2));
        // changing list type keeps nesting
        assert_eq!(slash("  - a /task", 0, BlockStyle::Task), ("  - [ ] a ".into(), 10));
    }

    #[test]
    fn slash_code_wraps_and_unwraps() {
        let (t, c) = slash("/code", 0, BlockStyle::Code);
        assert_eq!((t.as_str(), c), ("```\n\n```", 4));
        let (t, _) = slash("x /code", 0, BlockStyle::Code);
        assert_eq!(t, "```\nx \n```");
        // on a code line: unwrap the fence, keep the lines
        let text = "a\n```rust\nl1\nl2\n```\nb";
        let e = set_block_style(text, 3, BlockStyle::Code, None).unwrap();
        assert_eq!(e.apply(text), "a\nl1\nl2\nb");
        assert_eq!(e.caret, Some(5)); // start of "l2"
        let e = set_block_style(text, 4, BlockStyle::Code, None).unwrap();
        assert_eq!(e.apply(text), "a\nl1\nl2\nb");
        // unclosed fence, empty fence
        let text = "```\nx";
        assert_eq!(set_block_style(text, 1, BlockStyle::Code, None).unwrap().apply(text), "x");
        let text = "q\n```\n```\nz";
        assert_eq!(set_block_style(text, 1, BlockStyle::Code, None).unwrap().apply(text), "q\n\nz");
        // other styles do nothing inside code
        assert!(set_block_style("```\nx\n```", 1, BlockStyle::Bullet, None).is_none());
    }

    #[test]
    fn slash_divider() {
        let (t, c) = slash("/divider", 0, BlockStyle::Divider);
        assert_eq!((t.as_str(), c), ("---\n", 4));
        // after a paragraph a blank line keeps `---` from becoming a setext heading
        let (t, c) = slash("para\n/divider", 1, BlockStyle::Divider);
        assert_eq!((t.as_str(), c), ("para\n\n---\n", 10));
        let (t, c) = slash("text /hr", 0, BlockStyle::Divider);
        assert_eq!((t.as_str(), c), ("text \n\n---\n", 11));
        // the rule parses as a rule
        let blocks = parse_blocks("para\n\n---\n");
        assert_eq!(blocks[2].kind, BlockKind::Rule);
    }

    #[test]
    fn enter_continues_lists() {
        let (t, c) = caret("- one|");
        let e = on_enter(&t, c);
        assert_eq!(run(&t, e), ("- one\n- ".into(), 8));
        let (t, c) = caret("  1. one|");
        assert_eq!(run(&t, on_enter(&t, c)).0, "  1. one\n  2. ");
        let (t, c) = caret("- [x] done|");
        assert_eq!(run(&t, on_enter(&t, c)).0, "- [x] done\n- [ ] ");
        let (t, c) = caret("> quote|");
        assert_eq!(run(&t, on_enter(&t, c)).0, "> quote\n> ");
        let (t, c) = caret("3) x|");
        assert_eq!(run(&t, on_enter(&t, c)).0, "3) x\n4) ");
        let (t, c) = caret("* star|");
        assert_eq!(run(&t, on_enter(&t, c)).0, "* star\n* ");
        // split in the middle: text after the caret moves to the new item
        let (t, c) = caret("- ab|cd\n- next");
        let e = on_enter(&t, c).unwrap();
        assert_eq!(e.apply(&t), "- ab\n- cd\n- next");
        assert_eq!(with_caret(&e.apply(&t), e.new_caret(c)), "- ab\n- |cd\n- next");
        // caret before the text: empty item above
        let (t, c) = caret("- |text");
        let e = on_enter(&t, c).unwrap();
        assert_eq!(with_caret(&e.apply(&t), e.new_caret(c)), "- \n- |text");
        // not a list: plain Enter
        let (t, c) = caret("para|");
        assert!(on_enter(&t, c).is_none());
        let (t, c) = caret("```\n- x|\n```");
        assert!(on_enter(&t, c).is_none());
    }

    #[test]
    fn enter_on_empty_item_exits() {
        let (t, c) = caret("a\n- |");
        let e = on_enter(&t, c);
        assert_eq!(run(&t, e), ("a\n".into(), 2));
        let (t, c) = caret("- [ ] |");
        assert_eq!(on_enter(&t, c).unwrap().apply(&t), "");
        let (t, c) = caret("> |");
        assert_eq!(on_enter(&t, c).unwrap().apply(&t), "");
        // nested: one level out
        let (t, c) = caret("- a\n  - |");
        let e = on_enter(&t, c).unwrap();
        assert_eq!(with_caret(&e.apply(&t), e.new_caret(c)), "- a\n- |");
    }

    #[test]
    fn continuation_text() {
        assert_eq!(list_continuation("- a", 0).as_deref(), Some("\n- "));
        assert_eq!(list_continuation("  - [ ] a", 0).as_deref(), Some("\n  - [ ] "));
        assert_eq!(list_continuation("9. a", 0).as_deref(), Some("\n10. "));
        assert_eq!(list_continuation("a", 0), None);
        assert_eq!(list_continuation("# a", 0), None);
    }

    #[test]
    fn indent_nests_under_previous_sibling() {
        let (t, c) = caret("- a\n- b|\n- c");
        let e = indent_list_item(&t, c).unwrap();
        assert_eq!(with_caret(&e.apply(&t), e.new_caret(c)), "- a\n  - b|\n- c");
        // children travel with it
        let (t, c) = caret("- a\n- |b\n  - b1\n- c");
        let e = indent_list_item(&t, c).unwrap();
        assert_eq!(with_caret(&e.apply(&t), e.new_caret(c)), "- a\n  - |b\n    - b1\n- c");
        // first item can't be nested
        let (t, c) = caret("- |a\n- b");
        assert!(indent_list_item(&t, c).is_none());
        // ordered parent: children need three spaces
        let (t, c) = caret("1. a\n2. b|");
        assert_eq!(indent_list_item(&t, c).unwrap().apply(&t), "1. a\n   2. b");
        // can't go two levels under the previous item
        let (t, c) = caret("- a\n  - b\n- c|");
        let e = indent_list_item(&t, c).unwrap();
        assert_eq!(e.apply(&t), "- a\n  - b\n  - c");
        // not a list
        let (t, c) = caret("text|");
        assert!(indent_list_item(&t, c).is_none());
        // blank line between siblings is skipped
        let (t, c) = caret("- a\n\n- b|");
        assert_eq!(indent_list_item(&t, c).unwrap().apply(&t), "- a\n\n  - b");
    }

    #[test]
    fn outdent_lifts_with_children() {
        let (t, c) = caret("- a\n  - |b\n    - b1\n- c");
        let e = outdent_list_item(&t, c).unwrap();
        assert_eq!(with_caret(&e.apply(&t), e.new_caret(c)), "- a\n- |b\n  - b1\n- c");
        let (t, c) = caret("1. a\n   - b|");
        assert_eq!(outdent_list_item(&t, c).unwrap().apply(&t), "1. a\n- b");
        // top level: becomes a paragraph, but only without children
        let (t, c) = caret("- ab|c");
        let e = outdent_list_item(&t, c).unwrap();
        assert_eq!(with_caret(&e.apply(&t), e.new_caret(c)), "ab|c");
        let (t, c) = caret("- a|\n  - b");
        assert!(outdent_list_item(&t, c).is_none());
        let (t, c) = caret("para|");
        assert!(outdent_list_item(&t, c).is_none());
    }

    #[test]
    fn move_item_up_and_down() {
        let (t, c) = caret("- a\n- b|\n- c");
        let e = move_list_item(&t, c, MoveDir::Up).unwrap();
        assert_eq!(with_caret(&e.apply(&t), e.new_caret(c)), "- b|\n- a\n- c");
        let (t, c) = caret("- a\n- |b\n- c");
        let e = move_list_item(&t, c, MoveDir::Down).unwrap();
        assert_eq!(with_caret(&e.apply(&t), e.new_caret(c)), "- a\n- c\n- |b");
        // children move with the item and the neighbour's children stay with the neighbour
        let (t, c) = caret("- a\n  - a1\n- b|\n  - b1\n  - b2\n- c");
        let e = move_list_item(&t, c, MoveDir::Up).unwrap();
        assert_eq!(with_caret(&e.apply(&t), e.new_caret(c)), "- b|\n  - b1\n  - b2\n- a\n  - a1\n- c");
        let (t, c) = caret("- a|\n  - a1\n- b\n  - b1");
        let e = move_list_item(&t, c, MoveDir::Down).unwrap();
        assert_eq!(with_caret(&e.apply(&t), e.new_caret(c)), "- b\n  - b1\n- a|\n  - a1");
        // nested siblings only swap within their parent
        let (t, c) = caret("- p\n  - x\n  - y|\n- q");
        assert_eq!(move_list_item(&t, c, MoveDir::Up).unwrap().apply(&t), "- p\n  - y\n  - x\n- q");
        assert!(move_list_item(&t, c, MoveDir::Down).is_none());
        let (t, c) = caret("- p\n  - |x\n  - y\n- q");
        assert!(move_list_item(&t, c, MoveDir::Up).is_none());
        // edges and non-lists
        let (t, c) = caret("- |a\n- b");
        assert!(move_list_item(&t, c, MoveDir::Up).is_none());
        let (t, c) = caret("para|\n- a");
        assert!(move_list_item(&t, c, MoveDir::Down).is_none());
        // blank lines between items stay put
        let (t, c) = caret("- a\n\n- b|");
        assert_eq!(move_list_item(&t, c, MoveDir::Up).unwrap().apply(&t), "- b\n\n- a");
        // mixed task items keep their state
        let (t, c) = caret("- [x] a\n- [ ] b|");
        assert_eq!(move_list_item(&t, c, MoveDir::Up).unwrap().apply(&t), "- [ ] b\n- [x] a");
    }
}
