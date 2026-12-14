//! Inline Markdown spans for the styled-source editor: bold, italic, strike, code, link (plus image).
//!
//! This is a small single-line scanner in the spirit of CommonMark, not a full implementation:
//! emphasis needs a non-space character inside each delimiter (and `_` does not open or close
//! inside a word), code spans match equal-length backtick runs, links are `[text](url)`, and bare
//! `http://` / `https://` URLs are linked like tiptap's `autolink`. Everything is on one line.
//! All ranges are absolute byte offsets into the text that was passed in.

use std::ops::Range;

use crate::md::is_js_ws;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpanKind {
    Bold,
    Italic,
    Strike,
    Code,
    /// `[text](url)` or a bare URL. For a bare URL `url == inner == range`.
    Link { url: Range<usize> },
    /// `![alt](url)`; `inner` is the alt text.
    Image { url: Range<usize> },
}

/// A styled run. `range` covers the delimiters too; the delimiters are
/// `range.start..inner.start` and `inner.end..range.end` (for a link the closing part is `](url)`).
/// Spans can nest (`**a *b* c**`); the list is ordered by start, outer before inner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub kind: SpanKind,
    pub range: Range<usize>,
    pub inner: Range<usize>,
}

/// Spans of `text[range]`.
pub fn parse_inline(text: &str, range: Range<usize>) -> Vec<Span> {
    let mut out = Vec::new();
    if range.start <= range.end && range.end <= text.len() {
        scan(text, range, true, &mut out);
    }
    out.sort_by(|a, b| a.range.start.cmp(&b.range.start).then(b.range.end.cmp(&a.range.end)));
    out
}

/// What the text reads as without Markdown syntax (tiptap's `textContent` of the paragraph): span
/// delimiters and link targets are dropped, images disappear.
pub fn plain_text(content: &str) -> String {
    let spans = parse_inline(content, 0..content.len());
    let mut drop = vec![false; content.len()];
    for s in &spans {
        let mut mark = |r: Range<usize>| {
            for d in &mut drop[r] {
                *d = true;
            }
        };
        match s.kind {
            SpanKind::Image { .. } => mark(s.range.clone()),
            _ => {
                mark(s.range.start..s.inner.start);
                mark(s.inner.end..s.range.end);
            }
        }
    }
    content.char_indices().filter(|(i, _)| !drop[*i]).map(|(_, c)| c).collect()
}

fn char_before(text: &str, i: usize) -> Option<char> {
    text[..i].chars().next_back()
}

fn char_at(text: &str, i: usize) -> Option<char> {
    text[i..].chars().next()
}

fn run_len(bytes: &[u8], i: usize, end: usize, b: u8) -> usize {
    bytes[i..end].iter().take_while(|&&x| x == b).count()
}

fn scan(text: &str, range: Range<usize>, autolink: bool, out: &mut Vec<Span>) {
    let bytes = text.as_bytes();
    let end = range.end;
    let mut i = range.start;
    while i < end {
        match bytes[i] {
            b'\\' => {
                let escaped = char_at(text, i + 1).filter(|c| c.is_ascii_punctuation() && i + 1 < end);
                i += 1 + escaped.map_or(0, char::len_utf8);
            }
            b'`' => i = code_span(text, i, end, out),
            b'!' if i + 1 < end && bytes[i + 1] == b'[' => i = image_or_skip(text, i, end, out),
            b'[' => i = link_or_skip(text, i, end, out),
            b'*' | b'_' => i = emphasis(text, i, end, autolink, out),
            b'~' if i + 1 < end && bytes[i + 1] == b'~' => i = strike(text, i, end, autolink, out),
            b'h' if autolink => i = bare_url(text, i, end, out),
            _ => i += 1,
        }
    }
}

/// Returns where scanning resumes.
fn code_span(text: &str, i: usize, end: usize, out: &mut Vec<Span>) -> usize {
    let bytes = text.as_bytes();
    let n = run_len(bytes, i, end, b'`');
    let mut j = i + n;
    while j < end {
        if bytes[j] != b'`' {
            j += 1;
            continue;
        }
        let m = run_len(bytes, j, end, b'`');
        if m == n {
            out.push(Span { kind: SpanKind::Code, range: i..j + m, inner: i + n..j });
            return j + m;
        }
        j += m;
    }
    i + n
}

/// Index of the `]` matching the `[` at `open`, counting nested brackets.
fn matching_bracket(text: &str, open: usize, end: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut j = open;
    while j < end {
        match bytes[j] {
            b'\\' => j += 1,
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
            _ => {}
        }
        j += 1;
    }
    None
}

/// `(url "title")` starting at `open` (a `(`): returns the url range and the index after `)`.
fn paren_target(text: &str, open: usize, end: usize) -> Option<(Range<usize>, usize)> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut j = open;
    while j < end {
        match bytes[j] {
            b'\\' => j += 1,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    let inner = &text[open + 1..j];
                    let lead = inner.len() - inner.trim_start().len();
                    let url_start = open + 1 + lead;
                    let url_len = inner[lead..].find(char::is_whitespace).unwrap_or(inner.len() - lead);
                    return Some((url_start..url_start + url_len, j + 1));
                }
            }
            _ => {}
        }
        j += 1;
    }
    None
}

/// `[text](url)` at `open` (the `[`): (close bracket, url range, end).
fn bracket_link(text: &str, open: usize, end: usize) -> Option<(usize, Range<usize>, usize)> {
    let close = matching_bracket(text, open, end)?;
    if close + 1 >= end || text.as_bytes()[close + 1] != b'(' {
        return None;
    }
    let (url, after) = paren_target(text, close + 1, end)?;
    Some((close, url, after))
}

fn image_or_skip(text: &str, i: usize, end: usize, out: &mut Vec<Span>) -> usize {
    match bracket_link(text, i + 1, end) {
        Some((close, url, after)) => {
            out.push(Span { kind: SpanKind::Image { url }, range: i..after, inner: i + 2..close });
            after
        }
        None => i + 1,
    }
}

fn link_or_skip(text: &str, i: usize, end: usize, out: &mut Vec<Span>) -> usize {
    match bracket_link(text, i, end) {
        Some((close, url, after)) => {
            out.push(Span { kind: SpanKind::Link { url }, range: i..after, inner: i + 1..close });
            scan(text, i + 1..close, false, out);
            after
        }
        None => i + 1,
    }
}

fn is_alnum(c: char) -> bool {
    c.is_alphanumeric()
}

/// Looks for the closing delimiter of `use_` characters `c`, starting at `from`.
/// Returns the range of the delimiter characters themselves.
fn find_closer(text: &str, c: u8, use_: usize, from: usize, end: usize) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    let mut j = from;
    while j < end {
        let b = bytes[j];
        if b == b'\\' {
            j += 2;
        } else if b == b'`' {
            let n = run_len(bytes, j, end, b'`');
            let mut k = j + n;
            let mut found = None;
            while k < end {
                if bytes[k] != b'`' {
                    k += 1;
                    continue;
                }
                let m = run_len(bytes, k, end, b'`');
                if m == n {
                    found = Some(k + m);
                    break;
                }
                k += m;
            }
            j = found.unwrap_or(j + n);
        } else if b == c {
            let m = run_len(bytes, j, end, c);
            let prev_ok = char_before(text, j).is_some_and(|p| !is_js_ws(p));
            let next = if j + m < end { char_at(text, j + m) } else { None };
            let word_ok = c == b'*' || !next.is_some_and(is_alnum);
            if prev_ok && word_ok {
                match use_ {
                    1 if m == 1 => return Some(j..j + 1),
                    1 if m >= 3 => return Some(j + m - 1..j + m),
                    2 if m >= 2 => return Some(j + m - 2..j + m),
                    3 if m >= 3 => return Some(j + m - 3..j + m),
                    _ => {}
                }
            }
            j += m;
        } else {
            j += 1;
        }
    }
    None
}

fn emphasis(text: &str, i: usize, end: usize, autolink: bool, out: &mut Vec<Span>) -> usize {
    let bytes = text.as_bytes();
    let c = bytes[i];
    let n = run_len(bytes, i, end, c);
    let after = i + n;
    let next = if after < end { char_at(text, after) } else { None };
    let prev = char_before(text, i);
    let can_open = next.is_some_and(|x| !is_js_ws(x)) && (c == b'*' || !prev.is_some_and(is_alnum));
    if !can_open {
        return after;
    }
    for use_ in (1..=n.min(3)).rev() {
        let Some(close) = find_closer(text, c, use_, after, end) else { continue };
        let open = after - use_; // the last `use_` characters of the run open the span
        match use_ {
            1 => {
                out.push(Span { kind: SpanKind::Italic, range: open..close.end, inner: open + 1..close.start });
                scan(text, open + 1..close.start, autolink, out);
            }
            2 => {
                out.push(Span { kind: SpanKind::Bold, range: open..close.end, inner: open + 2..close.start });
                scan(text, open + 2..close.start, autolink, out);
            }
            _ => {
                out.push(Span { kind: SpanKind::Italic, range: open..close.end, inner: open + 1..close.end - 1 });
                out.push(Span { kind: SpanKind::Bold, range: open + 1..close.start + 2, inner: open + 3..close.start });
                scan(text, open + 3..close.start, autolink, out);
            }
        }
        return close.end;
    }
    after
}

fn strike(text: &str, i: usize, end: usize, autolink: bool, out: &mut Vec<Span>) -> usize {
    let bytes = text.as_bytes();
    let n = run_len(bytes, i, end, b'~');
    let after = i + n;
    let next = if after < end { char_at(text, after) } else { None };
    if n != 2 || !next.is_some_and(|x| !is_js_ws(x)) {
        return after;
    }
    let mut j = after;
    while j < end {
        if bytes[j] == b'\\' {
            j += 2;
        } else if bytes[j] == b'~' {
            let m = run_len(bytes, j, end, b'~');
            if m == 2 && char_before(text, j).is_some_and(|p| !is_js_ws(p)) {
                out.push(Span { kind: SpanKind::Strike, range: i..j + 2, inner: after..j });
                scan(text, after..j, autolink, out);
                return j + 2;
            }
            j += m;
        } else {
            j += 1;
        }
    }
    after
}

fn bare_url(text: &str, i: usize, end: usize, out: &mut Vec<Span>) -> usize {
    let rest = &text[i..end];
    let scheme = if rest.starts_with("https://") {
        8
    } else if rest.starts_with("http://") {
        7
    } else {
        return i + 1;
    };
    if char_before(text, i).is_some_and(is_alnum) {
        return i + 1;
    }
    let stop = rest[scheme..].find(|c: char| is_js_ws(c) || c == '<').map_or(rest.len(), |p| p + scheme);
    let mut url_end = i + stop;
    loop {
        let url = &text[i..url_end];
        let Some(last) = url.chars().next_back() else { break };
        let trim = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '"' | '*' | '_' | '~' => true,
            ')' => url.matches('(').count() < url.matches(')').count(),
            _ => false,
        };
        if !trim || url_end <= i + scheme {
            break;
        }
        url_end -= last.len_utf8();
    }
    if url_end <= i + scheme {
        return i + scheme;
    }
    out.push(Span { kind: SpanKind::Link { url: i..url_end }, range: i..url_end, inner: i..url_end });
    url_end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans(s: &str) -> Vec<(String, &str)> {
        parse_inline(s, 0..s.len())
            .into_iter()
            .map(|sp| {
                let k = match sp.kind {
                    SpanKind::Bold => "bold",
                    SpanKind::Italic => "italic",
                    SpanKind::Strike => "strike",
                    SpanKind::Code => "code",
                    SpanKind::Link { .. } => "link",
                    SpanKind::Image { .. } => "image",
                };
                (s[sp.inner.clone()].to_string(), k)
            })
            .collect()
    }

    fn one(s: &str) -> Span {
        let v = parse_inline(s, 0..s.len());
        assert_eq!(v.len(), 1, "{s:?} gave {v:?}");
        v.into_iter().next().unwrap()
    }

    #[test]
    fn basic_marks() {
        assert_eq!(spans("a **b** c"), [("b".into(), "bold")]);
        assert_eq!(spans("a *b* c"), [("b".into(), "italic")]);
        assert_eq!(spans("a _b_ c"), [("b".into(), "italic")]);
        assert_eq!(spans("a __b__ c"), [("b".into(), "bold")]);
        assert_eq!(spans("a ~~b~~ c"), [("b".into(), "strike")]);
        assert_eq!(spans("a `b` c"), [("b".into(), "code")]);
        assert_eq!(spans("plain text"), []);
    }

    #[test]
    fn ranges_include_delimiters() {
        let s = "x **bold** y";
        let sp = one(s);
        assert_eq!(&s[sp.range.clone()], "**bold**");
        assert_eq!(&s[sp.inner.clone()], "bold");
        let s = "[site](http://a.b/c) z";
        let sp = one(s);
        assert_eq!(&s[sp.range.clone()], "[site](http://a.b/c)");
        assert_eq!(&s[sp.inner.clone()], "site");
        match sp.kind {
            SpanKind::Link { url } => assert_eq!(&s[url], "http://a.b/c"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn nesting() {
        assert_eq!(spans("**a *b* c**"), [("a *b* c".into(), "bold"), ("b".into(), "italic")]);
        assert_eq!(spans("*a **b** c*"), [("a **b** c".into(), "italic"), ("b".into(), "bold")]);
        let s = "***both***";
        let v = parse_inline(s, 0..s.len());
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].kind, SpanKind::Italic);
        assert_eq!(&s[v[0].range.clone()], "***both***");
        assert_eq!(v[1].kind, SpanKind::Bold);
        assert_eq!(&s[v[1].inner.clone()], "both");
        assert_eq!(spans("[**x**](u)"), [("**x**".into(), "link"), ("x".into(), "bold")]);
    }

    #[test]
    fn rejects_unmatched_and_spaced() {
        assert_eq!(spans("2 * 3 * 4"), []);
        assert_eq!(spans("**open"), []);
        assert_eq!(spans("snake_case_name"), []);
        assert_eq!(spans("a ** b **"), []);
        assert_eq!(spans("**a*"), [("a".into(), "italic")]);
        assert_eq!(spans("```"), []);
        assert_eq!(spans("[no link] (x)"), []);
        assert_eq!(spans("~~ x~~"), []);
    }

    #[test]
    fn code_protects_content() {
        assert_eq!(spans("`a **b** c`"), [("a **b** c".into(), "code")]);
        assert_eq!(spans("``a ` b``"), [("a ` b".into(), "code")]);
        assert_eq!(spans("*a `*` b*"), [("a `*` b".into(), "italic"), ("*".into(), "code")]);
    }

    #[test]
    fn escapes() {
        assert_eq!(spans(r"\*a\* *b*"), [("b".into(), "italic")]);
    }

    #[test]
    fn images_and_urls() {
        let s = "see ![alt](a.png) and https://x.com/a_b_c. ok";
        let v = parse_inline(s, 0..s.len());
        assert_eq!(v.len(), 2);
        assert!(matches!(v[0].kind, SpanKind::Image { .. }));
        assert_eq!(&s[v[0].inner.clone()], "alt");
        assert_eq!(&s[v[1].range.clone()], "https://x.com/a_b_c");
        assert_eq!(spans("(https://x.com/a_(b))"), [("https://x.com/a_(b)".into(), "link")]);
        assert_eq!(spans("see https:// nothing"), []);
        assert_eq!(spans("[t](https://x.com \"title\")"), [("t".into(), "link")]);
    }

    #[test]
    fn utf8_is_safe() {
        let s = "é **ü** 😀 `ñ` [日本](u)";
        let v = parse_inline(s, 0..s.len());
        assert_eq!(v.len(), 3);
        for sp in v {
            assert!(s.is_char_boundary(sp.range.start) && s.is_char_boundary(sp.range.end));
        }
    }

    #[test]
    fn plain_text_drops_syntax() {
        assert_eq!(plain_text("**do** it [now](u) `x` ~~y~~ ![i](p)"), "do it now x y ");
        assert_eq!(plain_text("plain"), "plain");
        assert_eq!(plain_text("https://a.b"), "https://a.b");
    }

    #[test]
    fn sub_range() {
        let s = "- **a** b";
        let v = parse_inline(s, 2..s.len());
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].range, 2..7);
    }
}
