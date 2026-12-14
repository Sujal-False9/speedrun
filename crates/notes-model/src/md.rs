//! Markdown text helpers ported from `raycast-clone/src/notes/editor.ts` (the "helpers" section at the
//! bottom of that file) and `electron/notes.cjs` (`tickInMarkdown`).
//!
//! JavaScript regex semantics are reproduced by hand: `\s` is [`is_js_ws`], `.` does not match
//! `\r`, `\u2028` or `\u2029`, and `String.prototype.slice` counts UTF-16 code units.

use crate::blocks::{parse_blocks, BlockKind};
use crate::inline::plain_text;

/// The blank-paragraph marker the Electron editor writes (`EMPTY_PARAGRAPH_MARKDOWN` in tiptap).
pub const NBSP_ENTITY: &str = "&nbsp;";

/// JavaScript `\s` / `String.prototype.trim` whitespace.
pub fn is_js_ws(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\u{b}'
            | '\u{c}'
            | '\r'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

/// `String.prototype.trim`.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_ws)
}

fn is_line_term(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `!markdown.replace(/&nbsp;/g, '').trim()`: the "nothing worth keeping" test used by
/// `createNote`, `notes:delete`, `notes:delete-all` (notes.cjs) and NotesApp.tsx:101,120.
pub fn is_blank_markdown(markdown: &str) -> bool {
    js_trim(&markdown.replace(NBSP_ENTITY, "")).is_empty()
}

// ------------------------------------------------------------------ clean / title / snippet

/// Markdown for people (editor.ts `cleanMarkdown`): blank-paragraph markers removed, runs of blank
/// lines collapsed to one, trimmed, one trailing newline.
pub fn clean_markdown(markdown: &str) -> String {
    // .replace(/^&nbsp;$/gm, '')  (multiline: a line that is exactly "&nbsp;")
    let mut stripped = String::with_capacity(markdown.len());
    let mut last = 0;
    for (i, _) in markdown.match_indices(NBSP_ENTITY) {
        if i < last {
            continue;
        }
        let end = i + NBSP_ENTITY.len();
        let before_ok = markdown[..i].chars().next_back().is_none_or(is_line_term);
        let after_ok = markdown[end..].chars().next().is_none_or(is_line_term);
        if before_ok && after_ok {
            stripped.push_str(&markdown[last..i]);
            last = end;
        }
    }
    stripped.push_str(&markdown[last..]);

    // .replace(/\n{3,}/g, '\n\n')
    let mut collapsed = String::with_capacity(stripped.len());
    let mut run = 0usize;
    for c in stripped.chars() {
        if c == '\n' {
            run += 1;
            if run <= 2 {
                collapsed.push('\n');
            }
        } else {
            run = 0;
            collapsed.push(c);
        }
    }

    // .trim().concat('\n')
    let mut out = js_trim(&collapsed).to_string();
    out.push('\n');
    out
}

/// The first line of the note is its title, without Markdown markers (editor.ts `noteTitle`).
pub fn note_title(markdown: &str) -> String {
    let first = markdown
        .split('\n')
        .find(|l| {
            let t = js_trim(l);
            !t.is_empty() && t != NBSP_ENTITY
        })
        .unwrap_or("");
    let s = strip_leading_marker(first);
    let s = replace_images(s, "");
    let s = replace_links(&s);
    let s = strip_tokens(&s, &["**", "__", "~~"], &['*', '_', '`']);
    let t = js_trim(&s);
    if t.is_empty() { "Untitled".to_string() } else { t.to_string() }
}

/// A one-line preview of the body after the title (editor.ts `noteSnippet`), at most 120 UTF-16 units.
pub fn note_snippet(markdown: &str) -> String {
    let lines: Vec<&str> = markdown
        .split('\n')
        .filter(|l| {
            let t = js_trim(l);
            !t.is_empty() && t != NBSP_ENTITY
        })
        .collect();
    let joined = lines.iter().skip(1).copied().collect::<Vec<_>>().join(" ");
    let s = replace_images(&joined, "[image]");
    let s = replace_links(&s);
    let s = strip_list_markers(&s);
    let s = strip_task_boxes(&s);
    let s = strip_tokens(&s, &["**", "__", "~~"], &['`']);
    truncate_utf16(&s, 120)
}

/// `String.prototype.slice(0, max)` for a Rust string: cuts at `max` UTF-16 units, dropping a
/// surrogate pair that would be split.
pub fn truncate_utf16(s: &str, max: usize) -> String {
    let mut units = 0;
    let mut out = String::new();
    for c in s.chars() {
        units += c.len_utf16();
        if units > max {
            break;
        }
        out.push(c);
    }
    out
}

/// Number of UTF-16 code units, i.e. JavaScript's `string.length`.
pub fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

fn skip_ws(s: &str) -> &str {
    s.trim_start_matches(is_js_ws)
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `^\s*(#{1,6}\s+|>\s*|[-*+]\s+\[[ xX]\]\s+|[-*+]\s+|\d+[.)]\s+|```\w*|~~~\w*)` replaced by "".
fn strip_leading_marker(line: &str) -> &str {
    let t = skip_ws(line);
    let Some(c) = t.chars().next() else { return line };
    match c {
        '#' => {
            let n = t.bytes().take_while(|&b| b == b'#').count();
            if n <= 6 {
                let rest = &t[n..];
                let after = skip_ws(rest);
                if after.len() < rest.len() {
                    return after;
                }
            }
            line
        }
        '>' => skip_ws(&t[1..]),
        '-' | '*' | '+' => {
            let rest = &t[1..];
            let after = skip_ws(rest);
            if after.len() == rest.len() {
                return line;
            }
            // [-*+]\s+\[[ xX]\]\s+
            let b = after.as_bytes();
            if b.len() >= 3 && b[0] == b'[' && matches!(b[1], b' ' | b'x' | b'X') && b[2] == b']' {
                let rest2 = &after[3..];
                let after2 = skip_ws(rest2);
                if after2.len() < rest2.len() {
                    return after2;
                }
            }
            after
        }
        '0'..='9' => {
            let n = t.bytes().take_while(u8::is_ascii_digit).count();
            let rest = &t[n..];
            if rest.starts_with(['.', ')']) {
                let rest = &rest[1..];
                let after = skip_ws(rest);
                if after.len() < rest.len() {
                    return after;
                }
            }
            line
        }
        '`' | '~' => {
            let fence = if c == '`' { "```" } else { "~~~" };
            match t.strip_prefix(fence) {
                Some(rest) => rest.trim_start_matches(is_word),
                None => line,
            }
        }
        _ => line,
    }
}

/// For a `[` at `open`, the end of the text (`]` index) and of the whole `[text](url)` match.
/// Mirrors `\[[^\]]*\]\([^)]*\)`.
fn bracket_paren(s: &str, open: usize) -> Option<(usize, usize)> {
    let close = open + 1 + s[open + 1..].find(']')?;
    if !s[close + 1..].starts_with('(') {
        return None;
    }
    let paren = close + 2 + s[close + 2..].find(')')?;
    Some((close, paren + 1))
}

/// `.replace(/!\[[^\]]*\]\([^)]*\)/g, repl)`.
fn replace_images(s: &str, repl: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with("![")
            && let Some((_, end)) = bracket_paren(s, i + 1)
        {
            out.push_str(repl);
            i = end;
            continue;
        }
        let Some(c) = s[i..].chars().next() else { break };
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// `.replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')`.
fn replace_links(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with('[')
            && let Some((close, end)) = bracket_paren(s, i)
        {
            out.push_str(&s[i + 1..close]);
            i = end;
            continue;
        }
        let Some(c) = s[i..].chars().next() else { break };
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// Removes every occurrence of the given tokens, left to right, two-character tokens first.
fn strip_tokens(s: &str, two: &[&str], one: &[char]) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let rest = &s[i..];
        if let Some(t) = two.iter().find(|t| rest.starts_with(**t)) {
            i += t.len();
            continue;
        }
        let Some(c) = rest.chars().next() else { break };
        if !one.contains(&c) {
            out.push(c);
        }
        i += c.len_utf8();
    }
    out
}

/// After a marker at `j` (`#{1,6}`, `>`, `[-*+]`, `\d+[.)]`) plus `\s+`, the index after the whitespace.
fn marker_rest(s: &str, j: usize) -> Option<usize> {
    let r = &s[j..];
    let first = r.chars().next()?;
    let m_len = match first {
        '#' => {
            let n = r.bytes().take_while(|&b| b == b'#').count();
            if n > 6 {
                return None;
            }
            n
        }
        '>' | '-' | '*' | '+' => 1,
        '0'..='9' => {
            let n = r.bytes().take_while(u8::is_ascii_digit).count();
            if r[n..].starts_with(['.', ')']) { n + 1 } else { return None }
        }
        _ => return None,
    };
    let after = &r[m_len..];
    let ws = after.len() - skip_ws(after).len();
    if ws == 0 { None } else { Some(j + m_len + ws) }
}

/// `.replace(/(^|\s)(#{1,6}|>|[-*+]|\d+[.)])\s+/g, '$1')`.
fn strip_list_markers(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let mut matched = None;
        if i == 0 {
            matched = marker_rest(s, 0).map(|e| (0, e));
        }
        let Some(c) = s[i..].chars().next() else { break };
        if matched.is_none() && is_js_ws(c) {
            let j = i + c.len_utf8();
            matched = marker_rest(s, j).map(|e| (j, e));
        }
        if let Some((keep_end, end)) = matched {
            out.push_str(&s[i..keep_end]);
            i = end;
            continue;
        }
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// `.replace(/\[[ xX]\]\s/g, '')`.
fn strip_task_boxes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let b = s.as_bytes();
        if b[i] == b'['
            && i + 2 < s.len()
            && matches!(b[i + 1], b' ' | b'x' | b'X')
            && b[i + 2] == b']'
            && let Some(c) = s[i + 3..].chars().next()
            && is_js_ws(c)
        {
            i += 3 + c.len_utf8();
            continue;
        }
        let Some(c) = s[i..].chars().next() else { break };
        out.push(c);
        i += c.len_utf8();
    }
    out
}

// ------------------------------------------------------------------ tasks

/// `^(\s*[-*+]\s+)\[ \]\s+(.*)$` (no `m` flag): the text of an unchecked task line, if it is one.
fn unchecked_task_text(line: &str) -> Option<&str> {
    let t = skip_ws(line);
    if !t.starts_with(['-', '*', '+']) {
        return None;
    }
    let rest = &t[1..];
    let after = skip_ws(rest);
    if after.len() == rest.len() {
        return None;
    }
    let after = after.strip_prefix("[ ]")?;
    let text = skip_ws(after);
    if text.len() == after.len() {
        return None;
    }
    // `.` does not match these, and `$` only matches at the very end.
    if text.contains(['\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    Some(text)
}

/// Marks the first unchecked `- [ ] task` line whose text matches as done
/// (notes.cjs `tickInMarkdown`, which runs when no editor window is open). Returns the input
/// unchanged when nothing matches.
pub fn tick_in_markdown(markdown: &str, task: &str) -> String {
    let want = js_trim(task);
    let mut lines: Vec<String> = markdown.split('\n').map(str::to_string).collect();
    let Some(i) = lines.iter().position(|l| unchecked_task_text(l).is_some_and(|t| js_trim(t) == want)) else {
        return markdown.to_string();
    };
    lines[i] = lines[i].replacen("[ ]", "[x]", 1);
    lines.join("\n")
}

/// Line index of the first unchecked task whose text equals `task` (editor.ts `tickTaskByText`
/// compares the task paragraph's `textContent`, so inline Markdown is ignored). Tasks inside fenced
/// code are not tasks.
pub fn find_task_by_text(markdown: &str, task: &str) -> Option<usize> {
    let want = js_trim(task);
    parse_blocks(markdown).iter().find_map(|b| match b.kind {
        BlockKind::Task { checked: false, .. } => {
            let raw = &markdown[b.content.clone()];
            (js_trim(raw) == want || js_trim(&plain_text(raw)) == want).then_some(b.line)
        }
        _ => None,
    })
}

/// editor.ts `tickTaskByText` on Markdown text: ticks the first unchecked task with this text.
/// Returns the new Markdown, or `None` when no task matches.
pub fn tick_task_by_text(markdown: &str, task: &str) -> Option<String> {
    let line = find_task_by_text(markdown, task)?;
    let edit = crate::edit::toggle_task_at_line(markdown, line)?;
    Some(edit.apply(markdown))
}

/// Text of each unchecked task in document order, excluding fenced code.
pub fn unchecked_tasks(markdown: &str) -> Vec<String> {
    parse_blocks(markdown).into_iter().filter_map(|b| {
        if !matches!(b.kind, BlockKind::Task { checked: false, .. }) {
            return None;
        }
        let task = plain_text(&markdown[b.content]);
        let task = js_trim(&task);
        (!task.is_empty()).then(|| task.to_owned())
    }).collect()
}

/// editor.ts `currentTask` on Markdown text: the plain text of the task on `line`, or `None` when the
/// line is not a task or the task is empty.
pub fn current_task(markdown: &str, line: usize) -> Option<String> {
    let blocks = parse_blocks(markdown);
    let b = blocks.get(line)?;
    if !matches!(b.kind, BlockKind::Task { .. }) {
        return None;
    }
    let text = js_trim(&plain_text(&markdown[b.content.clone()])).to_string();
    if text.is_empty() { None } else { Some(text) }
}

// ------------------------------------------------------------------ blank-paragraph round trip

/// Storage form to display form: blank paragraphs the Electron editor stored as a line `&nbsp;` become
/// empty lines, so the lighter editor shows plain blank lines.
pub fn nbsp_to_blank(storage: &str) -> String {
    storage.split('\n').map(|l| if l == NBSP_ENTITY { "" } else { l }).collect::<Vec<_>>().join("\n")
}

/// Display form back to storage form, the way tiptap serialises blank paragraphs
/// (`@tiptap/extension-paragraph` `renderMarkdown`): blocks are joined by one blank line, an empty
/// paragraph renders as an empty line, and an empty paragraph that follows another empty paragraph
/// renders as `&nbsp;`. In a run of n blank lines between two blocks (line 0 is the separator, 1 the
/// first empty paragraph, 2 a separator, 3 the second empty paragraph, ...), the lines at odd indexes
/// from 3 on are therefore `&nbsp;`. A run at the very start of the note has no leading separator, so
/// its `&nbsp;` lines sit at even indexes from 2 on.
///
/// `blank_to_nbsp(nbsp_to_blank(s)) == s` for anything tiptap wrote. Other input round-trips to a
/// document that tiptap reads as the same paragraphs.
pub fn blank_to_nbsp(display: &str) -> String {
    let lines: Vec<&str> = display.split('\n').collect();
    let mut out: Vec<&str> = Vec::with_capacity(lines.len());
    let mut run = 0usize;
    let mut run_at_start = false;
    for (i, l) in lines.iter().enumerate() {
        if l.is_empty() {
            if run == 0 {
                run_at_start = i == 0;
            }
            let nbsp = if run_at_start { run >= 2 && run % 2 == 0 } else { run >= 3 && run % 2 == 1 };
            out.push(if nbsp { NBSP_ENTITY } else { "" });
            run += 1;
        } else {
            run = 0;
            out.push(l);
        }
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_removes_nbsp_lines_and_collapses() {
        assert_eq!(clean_markdown("Note 1\n\n\n\n&nbsp;"), "Note 1\n");
        assert_eq!(clean_markdown("a\n\n&nbsp;\n\nb\n\n\n\n\nc\n\n"), "a\n\nb\n\nc\n");
        // only whole lines
        assert_eq!(clean_markdown("a &nbsp; b\n&nbsp;x"), "a &nbsp; b\n&nbsp;x\n");
        assert_eq!(clean_markdown(""), "\n");
        assert_eq!(clean_markdown("&nbsp;"), "\n");
        assert_eq!(clean_markdown("a\r\n&nbsp;\r\nb"), "a\r\n\r\nb\n");
    }

    #[test]
    fn title_strips_markers() {
        assert_eq!(note_title("### Things to do before meeting \n\n- [ ] x"), "Things to do before meeting");
        assert_eq!(note_title("&nbsp;\n\n  \n- [x] done **it**"), "done it");
        assert_eq!(note_title("> quote"), "quote");
        assert_eq!(note_title("1) first"), "first");
        assert_eq!(note_title("12. twelve"), "twelve");
        assert_eq!(note_title("```rust"), "Untitled");
        assert_eq!(note_title("```rust code"), "code");
        assert_eq!(note_title("~~~"), "Untitled");
        assert_eq!(note_title("![alt](x.png) hello [site](http://a.b) `c` _d_ ~~e~~"), "hello site c d e");
        assert_eq!(note_title(""), "Untitled");
        assert_eq!(note_title("&nbsp;"), "Untitled");
        assert_eq!(note_title("#hashtag"), "#hashtag");
        assert_eq!(note_title("####### seven"), "####### seven");
        assert_eq!(note_title("-dash"), "-dash");
        assert_eq!(note_title("dick dick"), "dick dick");
        assert_eq!(note_title("Testing \n\n"), "Testing");
    }

    #[test]
    fn snippet_is_body_after_title() {
        assert_eq!(note_snippet("Title"), "");
        assert_eq!(note_snippet("Title\n\n- [ ] one\n- [x] two"), "one two");
        assert_eq!(note_snippet("T\n\n## head\n> quote\n1. item\n&nbsp;"), "head quote item");
        assert_eq!(note_snippet("T\n![a](b.png)\nsee [link](u) **bold** `c`"), "[image] see link bold c");
        assert_eq!(note_snippet("T\na - b\nc"), "a b c");
        let long = format!("T\n{}", "x".repeat(200));
        assert_eq!(note_snippet(&long).len(), 120);
        let emoji = format!("T\n{}", "😀".repeat(100));
        assert_eq!(utf16_len(&note_snippet(&emoji)), 120);
    }

    #[test]
    fn tick_in_markdown_matches_cjs() {
        let md = "Things\n\n- [ ] stuff\n- [ ] stuff\n  - [ ] nested\n";
        assert_eq!(tick_in_markdown(md, "stuff"), "Things\n\n- [x] stuff\n- [ ] stuff\n  - [ ] nested\n");
        assert_eq!(tick_in_markdown(md, "  nested "), "Things\n\n- [ ] stuff\n- [ ] stuff\n  - [x] nested\n");
        assert_eq!(tick_in_markdown(md, "missing"), md);
        // already checked is not matched
        assert_eq!(tick_in_markdown("- [x] a\n- [ ] a", "a"), "- [x] a\n- [x] a");
        // a CR before the end of line defeats the regex
        assert_eq!(tick_in_markdown("- [ ] a\r\n", "a"), "- [ ] a\r\n");
        assert_eq!(tick_in_markdown("* [ ] a", "a"), "* [x] a");
    }

    #[test]
    fn editor_tick_ignores_inline_marks_and_code() {
        let md = "- [ ] **bold** task\n```\n- [ ] in code\n```\n- [x] done\n- [ ] done\n";
        assert_eq!(tick_task_by_text(md, "bold task").as_deref(), Some("- [x] **bold** task\n```\n- [ ] in code\n```\n- [x] done\n- [ ] done\n"));
        assert!(tick_task_by_text(md, "in code").is_none());
        assert!(tick_task_by_text(md, "nope").is_none());
        let md2 = "- [x] done\n- [ ] done\n";
        assert_eq!(tick_task_by_text(md2, "done").as_deref(), Some("- [x] done\n- [x] done\n"));
    }

    #[test]
    fn speedrun_lists_only_nonempty_unchecked_tasks_in_order() {
        let md = "- [ ] **First**\n- [x] Done\n  - [ ] Second\n- [ ] \n```\n- [ ] Not a task\n```\n- [ ] Second";
        assert_eq!(unchecked_tasks(md), ["First", "Second", "Second"]);
    }

    #[test]
    fn current_task_text() {
        let md = "# T\n- [ ] **do** it \n  - [x] sub\n- plain\n- [ ] \n";
        assert_eq!(current_task(md, 1).as_deref(), Some("do it"));
        assert_eq!(current_task(md, 2).as_deref(), Some("sub"));
        assert_eq!(current_task(md, 3), None);
        assert_eq!(current_task(md, 4), None);
        assert_eq!(current_task(md, 99), None);
    }

    #[test]
    fn blank_detection() {
        assert!(is_blank_markdown(""));
        assert!(is_blank_markdown("&nbsp;\n\n  &nbsp; "));
        assert!(!is_blank_markdown("x"));
    }

    #[test]
    fn nbsp_round_trip() {
        for s in [
            "Note 1\n\n\n\n&nbsp;",
            "Heading\n\n\n\n- [ ] task 1\n- [ ] task 2\n\n",
            "A\n\n\n\n&nbsp;\n\nB",
            "A\n\n\n\n&nbsp;\n\n&nbsp;\n\nB",
            "A\n\nB",
            "",
            "dick dick",
            "\n\n&nbsp;\n\nA",
        ] {
            assert_eq!(blank_to_nbsp(&nbsp_to_blank(s)), s, "round trip of {s:?}");
        }
        assert_eq!(nbsp_to_blank("a\n&nbsp;\nb"), "a\n\nb");
        // not tiptap-shaped: same paragraphs after the trip
        assert_eq!(blank_to_nbsp(&nbsp_to_blank("A\n\n&nbsp;\n\nB")), "A\n\n\n\nB");
    }
}
