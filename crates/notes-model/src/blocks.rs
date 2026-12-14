//! Block model for the styled-Markdown-source editor.
//!
//! The text is split on `\n`; every line is exactly one [`Block`], so `blocks[i]` is line `i`
//! (`"a\n"` has two blocks, the second one blank). A fenced code block is its opening fence line,
//! one [`BlockKind::CodeLine`] per inner line, and the closing fence line. All ranges are absolute
//! byte offsets into the text and never include the line terminator (`\n` or `\r\n`).

use std::ops::Range;

use crate::inline::{parse_inline, Span};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockKind {
    /// Empty, whitespace only, or the `&nbsp;` blank-paragraph marker.
    Blank,
    Paragraph,
    /// `#`, `##`, `###`. Four or more hashes are not headings in the Notes editor and stay paragraphs.
    Heading(u8),
    /// `indent` is the nesting level (0 = top level).
    Bullet { indent: usize },
    /// `n` is the number written in the source.
    Ordered { n: u64, indent: usize },
    Task { checked: bool, indent: usize },
    Quote,
    /// A fence line. `lang` is the first word of the info string (empty on a closing fence).
    CodeFence { lang: String, closing: bool },
    /// A line inside a fenced code block.
    CodeLine,
    /// `---`, `***` or `___`.
    Rule,
    /// A line that is only `![alt](url)`.
    Image { alt: String, url: String },
}

/// One source line.
///
/// | kind | `marker` | `content` |
/// |---|---|---|
/// | Heading, Bullet, Ordered, Task, Quote | the marker and the spaces after it (`"## "`, `"- [ ] "`, `"12. "`, `"> "`), after any leading indent | the rest of the line |
/// | CodeFence | the fence characters | the info string, trimmed |
/// | Rule | the whole rule | empty, at line end |
/// | Image | empty, at the start of the content | the whole `![alt](url)` |
/// | Paragraph | empty | the line without its leading indent |
/// | CodeLine | empty | the whole line |
/// | Blank | empty | empty |
///
/// The leading indent is `range.start..marker.start`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    /// 0-based line number.
    pub line: usize,
    /// The whole line.
    pub range: Range<usize>,
    pub marker: Range<usize>,
    pub content: Range<usize>,
    /// Inline spans of `content`; empty for code, rules, images and blanks.
    pub spans: Vec<Span>,
}

impl Block {
    /// Nesting level for list items.
    pub fn list_indent(&self) -> Option<usize> {
        match self.kind {
            BlockKind::Bullet { indent } | BlockKind::Ordered { indent, .. } | BlockKind::Task { indent, .. } => Some(indent),
            _ => None,
        }
    }

    pub fn is_list(&self) -> bool {
        self.list_indent().is_some()
    }

    pub fn is_blank(&self) -> bool {
        self.kind == BlockKind::Blank
    }

    /// Fence lines and the lines between them.
    pub fn is_code(&self) -> bool {
        matches!(self.kind, BlockKind::CodeFence { .. } | BlockKind::CodeLine)
    }
}

struct Fence {
    ch: u8,
    len: usize,
}

/// Parses `text` into one block per line.
pub fn parse_blocks(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut fence: Option<Fence> = None;
    let mut stack: Vec<usize> = Vec::new();
    let mut start = 0usize;
    for (line_no, raw) in text.split('\n').enumerate() {
        let raw_end = start + raw.len();
        let end = if raw.ends_with('\r') { raw_end - 1 } else { raw_end };
        let line = &text[start..end];
        let block = match &fence {
            Some(f) if is_closing_fence(line, f) => {
                fence = None;
                let lead = line.len() - line.trim_start().len();
                let n = line.trim().len();
                Block {
                    kind: BlockKind::CodeFence { lang: String::new(), closing: true },
                    line: line_no,
                    range: start..end,
                    marker: start + lead..start + lead + n,
                    content: end..end,
                    spans: Vec::new(),
                }
            }
            Some(_) => Block { kind: BlockKind::CodeLine, line: line_no, range: start..end, marker: start..start, content: start..end, spans: Vec::new() },
            None => {
                let b = classify(text, line_no, start, end, &mut stack);
                if let BlockKind::CodeFence { closing: false, .. } = b.kind {
                    let run = &text[b.marker.clone()];
                    fence = Some(Fence { ch: run.as_bytes()[0], len: run.len() });
                }
                b
            }
        };
        blocks.push(block);
        start = raw_end + 1;
    }
    blocks
}

fn is_closing_fence(line: &str, f: &Fence) -> bool {
    let t = line.trim();
    t.len() >= f.len && t.bytes().all(|b| b == f.ch)
}

/// Leading width in columns: a space is 1, a tab advances to the next multiple of 4.
pub fn indent_cols(lead: &str) -> usize {
    let mut cols = 0;
    for c in lead.chars() {
        match c {
            '\t' => cols = (cols / 4 + 1) * 4,
            _ => cols += 1,
        }
    }
    cols
}

fn list_level(stack: &mut Vec<usize>, width: usize) -> usize {
    while stack.last().is_some_and(|&top| top > width) {
        stack.pop();
    }
    if stack.last() == Some(&width) {
        stack.len() - 1
    } else {
        stack.push(width);
        stack.len() - 1
    }
}

fn spaces(s: &str) -> usize {
    s.bytes().take_while(|&b| b == b' ' || b == b'\t').count()
}

fn classify(text: &str, line_no: usize, start: usize, end: usize, stack: &mut Vec<usize>) -> Block {
    let line = &text[start..end];
    let lead = spaces(line);
    let rest = &line[lead..];
    let base = start + lead;
    let width = indent_cols(&line[..lead]);

    let mk = |kind: BlockKind, marker: Range<usize>, content: Range<usize>, spans: Vec<Span>| Block { kind, line: line_no, range: start..end, marker, content, spans };

    if rest.is_empty() || rest.trim() == "&nbsp;" {
        return mk(BlockKind::Blank, base..base, base..base, Vec::new());
    }

    // Fence: ``` or ~~~ (three or more), info string for backticks must not contain a backtick.
    for ch in ['`', '~'] {
        let n = rest.chars().take_while(|&c| c == ch).count();
        if n >= 3 {
            let info = rest[n..].trim();
            if ch == '`' && info.contains('`') {
                break;
            }
            let lang = info.split_whitespace().next().unwrap_or("").to_string();
            let info_start = base + n + (rest[n..].len() - rest[n..].trim_start().len());
            let info_end = info_start + info.len();
            return mk(BlockKind::CodeFence { lang, closing: false }, base..base + n, info_start..info_end, Vec::new());
        }
    }

    let top_level = width < 4;

    // Heading: 1-6 hashes then whitespace; only 1-3 are styled.
    if top_level && rest.starts_with('#') {
        let n = rest.bytes().take_while(|&b| b == b'#').count();
        let after = &rest[n..];
        if n <= 6 && after.starts_with([' ', '\t']) {
            if n <= 3 {
                let ws = spaces(after);
                let content_start = base + n + ws;
                let spans = parse_inline(text, content_start..end);
                stack.clear();
                return mk(BlockKind::Heading(n as u8), base..content_start, content_start..end, spans);
            }
            stack.clear();
            let spans = parse_inline(text, base..end);
            return mk(BlockKind::Paragraph, base..base, base..end, spans);
        }
    }

    // Rule: three or more of one of - * _ with only blanks between (checked before lists: "- - -").
    if top_level {
        let mut chars = rest.chars().filter(|c| *c != ' ' && *c != '\t');
        if let Some(first) = chars.next()
            && matches!(first, '-' | '*' | '_')
        {
            let mut n = 1;
            let mut ok = true;
            for c in chars {
                if c == first {
                    n += 1;
                } else {
                    ok = false;
                    break;
                }
            }
            if ok && n >= 3 {
                stack.clear();
                return mk(BlockKind::Rule, base..end, end..end, Vec::new());
            }
        }
    }

    // Task / bullet.
    let b0 = rest.as_bytes()[0];
    if matches!(b0, b'-' | b'*' | b'+') && rest[1..].starts_with([' ', '\t']) {
        let after_marker = 1 + spaces(&rest[1..]);
        let tail = &rest[after_marker..];
        let tb = tail.as_bytes();
        let is_task = tb.len() >= 3 && tb[0] == b'[' && matches!(tb[1], b' ' | b'x' | b'X') && tb[2] == b']' && (tb.len() == 3 || tb[3] == b' ' || tb[3] == b'\t');
        let indent = list_level(stack, width);
        if is_task {
            let after_box = 3 + spaces(&tail[3..]);
            let content_start = base + after_marker + after_box;
            let spans = parse_inline(text, content_start..end);
            return mk(BlockKind::Task { checked: tb[1] != b' ', indent }, base..content_start, content_start..end, spans);
        }
        let content_start = base + after_marker;
        let spans = parse_inline(text, content_start..end);
        return mk(BlockKind::Bullet { indent }, base..content_start, content_start..end, spans);
    }

    // Ordered: 1-9 digits, `.` or `)`, whitespace.
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=9).contains(&digits) && rest[digits..].starts_with(['.', ')']) && rest[digits + 1..].starts_with([' ', '\t']) {
        let after_marker = digits + 1 + spaces(&rest[digits + 1..]);
        let indent = list_level(stack, width);
        let content_start = base + after_marker;
        let n = rest[..digits].parse::<u64>().unwrap_or(0);
        let spans = parse_inline(text, content_start..end);
        return mk(BlockKind::Ordered { n, indent }, base..content_start, content_start..end, spans);
    }

    // Everything below ends a list.
    stack.clear();

    if top_level && let Some(after) = rest.strip_prefix('>') {
        let ws = usize::from(after.starts_with(' '));
        let content_start = base + 1 + ws;
        let spans = parse_inline(text, content_start..end);
        return mk(BlockKind::Quote, base..content_start, content_start..end, spans);
    }

    if top_level && let Some((alt, url)) = whole_line_image(rest) {
        return mk(BlockKind::Image { alt, url }, base..base, base..end, Vec::new());
    }

    let spans = parse_inline(text, base..end);
    mk(BlockKind::Paragraph, base..base, base..end, spans)
}

/// `![alt](url "title")` and nothing else on the line.
fn whole_line_image(rest: &str) -> Option<(String, String)> {
    let t = rest.trim_end();
    let spans = parse_inline(t, 0..t.len());
    let first = spans.first()?;
    match &first.kind {
        crate::inline::SpanKind::Image { url } if first.range == (0..t.len()) => Some((t[first.inner.clone()].to_string(), t[url.clone()].to_string())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inline::SpanKind;

    fn kinds(text: &str) -> Vec<BlockKind> {
        parse_blocks(text).into_iter().map(|b| b.kind).collect()
    }

    #[test]
    fn one_block_per_line() {
        assert_eq!(parse_blocks("").len(), 1);
        assert_eq!(parse_blocks("a\n").len(), 2);
        assert_eq!(parse_blocks("a\nb\nc").len(), 3);
        for (i, b) in parse_blocks("a\nb\nc").iter().enumerate() {
            assert_eq!(b.line, i);
        }
    }

    #[test]
    fn all_kinds() {
        use BlockKind::*;
        let text = "# h1\n## h2\n### h3\n#### h4\n- b\n* c\n+ d\n1. one\n2) two\n- [ ] t\n- [x] done\n- [X] done2\n> q\n---\n***\n- - -\n![a b](http://x/y.png)\ntext\n\n&nbsp;\n   \n```rust\ncode\n```";
        assert_eq!(
            kinds(text),
            vec![
                Heading(1),
                Heading(2),
                Heading(3),
                Paragraph,
                Bullet { indent: 0 },
                Bullet { indent: 0 },
                Bullet { indent: 0 },
                Ordered { n: 1, indent: 0 },
                Ordered { n: 2, indent: 0 },
                Task { checked: false, indent: 0 },
                Task { checked: true, indent: 0 },
                Task { checked: true, indent: 0 },
                Quote,
                Rule,
                Rule,
                Rule,
                Image { alt: "a b".into(), url: "http://x/y.png".into() },
                Paragraph,
                Blank,
                Blank,
                Blank,
                CodeFence { lang: "rust".into(), closing: false },
                CodeLine,
                CodeFence { lang: String::new(), closing: true },
            ]
        );
    }

    #[test]
    fn marker_and_content_ranges() {
        let text = "## Title *x*\n- [ ] do it\n12.  twelve\n> quote\n  - nested";
        let blocks = parse_blocks(text);
        let s = |r: &Range<usize>| &text[r.clone()];
        assert_eq!((s(&blocks[0].marker), s(&blocks[0].content)), ("## ", "Title *x*"));
        assert_eq!(blocks[0].spans.len(), 1);
        assert_eq!(s(&blocks[0].spans[0].range), "*x*");
        assert_eq!((s(&blocks[1].marker), s(&blocks[1].content)), ("- [ ] ", "do it"));
        assert_eq!((s(&blocks[2].marker), s(&blocks[2].content)), ("12.  ", "twelve"));
        assert_eq!((s(&blocks[3].marker), s(&blocks[3].content)), ("> ", "quote"));
        assert_eq!((s(&blocks[4].range), s(&blocks[4].marker), s(&blocks[4].content)), ("  - nested", "- ", "nested"));
        assert_eq!(blocks[4].range.start + 2, blocks[4].marker.start);
    }

    #[test]
    fn empty_markers_are_still_blocks() {
        use BlockKind::*;
        assert_eq!(kinds("# \n- \n- [ ] \n1. \n> "), vec![Heading(1), Bullet { indent: 0 }, Task { checked: false, indent: 0 }, Ordered { n: 1, indent: 0 }, Quote]);
        // a bare marker is just text while typing
        assert_eq!(kinds("#\n-\n1.\n>x\n#x"), vec![Paragraph, Paragraph, Paragraph, Quote, Paragraph]);
    }

    #[test]
    fn list_levels_follow_indentation() {
        use BlockKind::*;
        let text = "- a\n  - b\n    - c\n  - d\n- e\n\n- f\n1. g\n   - h\n\ttext\npara\n  - i";
        let ind: Vec<Option<usize>> = parse_blocks(text).iter().map(Block::list_indent).collect();
        assert_eq!(ind, vec![Some(0), Some(1), Some(2), Some(1), Some(0), None, Some(0), Some(0), Some(1), None, None, Some(0)]);
        // three-space and four-space children
        assert_eq!(kinds("1. a\n   - b\n      - c")[2], Bullet { indent: 2 });
        assert_eq!(kinds("- a\n    - b")[1], Bullet { indent: 1 });
    }

    #[test]
    fn fences() {
        use BlockKind::*;
        // inner lines are code even when they look like markdown; unclosed runs to the end
        assert_eq!(
            kinds("```\n# not heading\n- not list\n```\nafter\n~~~py\nx\n"),
            vec![
                CodeFence { lang: String::new(), closing: false },
                CodeLine,
                CodeLine,
                CodeFence { lang: String::new(), closing: true },
                Paragraph,
                CodeFence { lang: "py".into(), closing: false },
                CodeLine,
                CodeLine
            ]
        );
        // a shorter or different fence does not close
        assert_eq!(kinds("````\n```\n~~~\n````")[1..3], [CodeLine, CodeLine]);
        // backtick info strings can't contain backticks: that's inline code
        assert_eq!(kinds("```a`b```")[0], Paragraph);
        let b = &parse_blocks("```js x\nq\n```")[0];
        assert_eq!(b.kind, CodeFence { lang: "js".into(), closing: false });
    }

    #[test]
    fn crlf_is_not_part_of_the_range() {
        let text = "a\r\n- b\r\n";
        let blocks = parse_blocks(text);
        assert_eq!(&text[blocks[0].range.clone()], "a");
        assert_eq!(&text[blocks[1].content.clone()], "b");
        assert_eq!(blocks.len(), 3);
    }

    #[test]
    fn inline_spans_in_blocks() {
        let text = "- [ ] **bold** and `code` [l](u) ~~s~~ *i*";
        let b = &parse_blocks(text)[0];
        let k: Vec<&SpanKind> = b.spans.iter().map(|s| &s.kind).collect();
        assert!(matches!(k[0], SpanKind::Bold));
        assert!(matches!(k[1], SpanKind::Code));
        assert!(matches!(k[2], SpanKind::Link { .. }));
        assert!(matches!(k[3], SpanKind::Strike));
        assert!(matches!(k[4], SpanKind::Italic));
        assert!(parse_blocks("```\n**x**\n```")[1].spans.is_empty());
    }

    #[test]
    fn image_only_lines_are_blocks() {
        let b = &parse_blocks("![shot](rc-image://abc.png)")[0];
        assert_eq!(b.kind, BlockKind::Image { alt: "shot".into(), url: "rc-image://abc.png".into() });
        assert_eq!(parse_blocks("![shot](x.png) caption")[0].kind, BlockKind::Paragraph);
        assert!(matches!(parse_blocks("![shot](x.png) caption")[0].spans[0].kind, SpanKind::Image { .. }));
    }

    #[test]
    fn ranges_are_valid_for_unicode() {
        let text = "# é😀\n- 日本 **ü**\n\n> ñ";
        for b in parse_blocks(text) {
            for r in [&b.range, &b.marker, &b.content] {
                assert!(text.is_char_boundary(r.start) && text.is_char_boundary(r.end), "{b:?}");
            }
            assert!(b.range.start <= b.marker.start && b.marker.end <= b.content.start && b.content.end <= b.range.end);
        }
    }
}
