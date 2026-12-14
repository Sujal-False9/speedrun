//! Copy as HTML (NotesApp.tsx:408-416): `editor.getHTML()` and `editor.getText()` rebuilt from the
//! Markdown with the editor's schema (paragraphs, headings, lists, task lists, quotes, code
//! blocks, rules, images; bold, italic, strike, underline, code, links).

use notes_model::{parse_blocks, parse_inline, plain_text as md_plain, BlockKind, SpanKind};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Inline Markdown of `text[range]` as HTML.
fn inline_html(text: &str, range: std::ops::Range<usize>) -> String {
    let spans = parse_inline(text, range.clone());
    let mut out = String::new();
    let mut at = range.start;
    emit(text, &spans, range.end, &mut at, &mut out);
    out.replace("&lt;u&gt;", "<u>").replace("&lt;/u&gt;", "</u>")
}

fn emit(text: &str, spans: &[notes_model::Span], end: usize, at: &mut usize, out: &mut String) {
    let mut i = 0;
    while i < spans.len() {
        let s = &spans[i];
        if s.range.start < *at {
            i += 1;
            continue;
        }
        if s.range.start >= end {
            break;
        }
        out.push_str(&esc(&text[*at..s.range.start]));
        // children: spans that start inside this one
        let kids: Vec<notes_model::Span> = spans[i + 1..].iter().filter(|k| k.range.start >= s.inner.start && k.range.end <= s.inner.end).cloned().collect();
        let (open, close) = match &s.kind {
            SpanKind::Bold => ("<strong>".to_string(), "</strong>"),
            SpanKind::Italic => ("<em>".to_string(), "</em>"),
            SpanKind::Strike => ("<s>".to_string(), "</s>"),
            SpanKind::Code => ("<code>".to_string(), "</code>"),
            SpanKind::Link { url } => (format!("<a rel=\"noopener noreferrer nofollow\" href=\"{}\">", esc(&text[url.clone()])), "</a>"),
            SpanKind::Image { url } => {
                out.push_str(&format!("<img src=\"{}\" alt=\"{}\">", esc(&text[url.clone()]), esc(&text[s.inner.clone()])));
                *at = s.range.end;
                i += 1;
                continue;
            }
        };
        out.push_str(&open);
        let mut inner_at = s.inner.start;
        if s.kind == SpanKind::Code {
            out.push_str(&esc(&text[s.inner.clone()]));
            inner_at = s.inner.end;
        } else {
            emit(text, &kids, s.inner.end, &mut inner_at, out);
        }
        out.push_str(&esc(&text[inner_at..s.inner.end]));
        out.push_str(close);
        *at = s.range.end;
        i += 1;
    }
    if *at < end {
        out.push_str(&esc(&text[*at..end]));
        *at = end;
    }
}

/// `editor.getHTML()` for a note.
pub fn to_html(markdown: &str) -> String {
    let text = notes_model::nbsp_to_blank(markdown);
    let blocks = parse_blocks(&text);
    let mut out = String::new();
    // open lists: (tag, indent)
    let mut lists: Vec<(&str, usize)> = Vec::new();
    let mut i = 0;
    let close_lists = |lists: &mut Vec<(&str, usize)>, out: &mut String, keep: usize| {
        while lists.len() > keep {
            if let Some((tag, _)) = lists.pop() {
                out.push_str(&format!("</li></{tag}>"));
            }
        }
    };
    while i < blocks.len() {
        let b = &blocks[i];
        let list = match &b.kind {
            BlockKind::Bullet { indent } => Some(("ul", *indent, None)),
            BlockKind::Ordered { indent, .. } => Some(("ol", *indent, None)),
            BlockKind::Task { indent, checked } => Some(("ul", *indent, Some(*checked))),
            _ => None,
        };
        if let Some((tag, indent, task)) = list {
            let depth = indent + 1;
            if lists.len() > depth {
                close_lists(&mut lists, &mut out, depth);
            }
            if lists.len() == depth {
                out.push_str("</li>");
            } else {
                while lists.len() < depth {
                    out.push_str(if task.is_some() { "<ul data-type=\"taskList\">" } else if tag == "ol" { "<ol>" } else { "<ul>" });
                    lists.push((tag, indent));
                }
            }
            let body = inline_html(&text, b.content.clone());
            match task {
                Some(c) => out.push_str(&format!(
                    "<li data-checked=\"{c}\" data-type=\"taskItem\"><label><input type=\"checkbox\"{}><span></span></label><div><p>{body}</p></div>",
                    if c { " checked=\"checked\"" } else { "" }
                )),
                None => out.push_str(&format!("<li><p>{body}</p>")),
            }
            i += 1;
            continue;
        }
        if !b.is_blank() {
            close_lists(&mut lists, &mut out, 0);
        }
        match &b.kind {
            BlockKind::Heading(n) => out.push_str(&format!("<h{n}>{}</h{n}>", inline_html(&text, b.content.clone()))),
            BlockKind::Paragraph => out.push_str(&format!("<p>{}</p>", inline_html(&text, b.content.clone()))),
            BlockKind::Quote => out.push_str(&format!("<blockquote><p>{}</p></blockquote>", inline_html(&text, b.content.clone()))),
            BlockKind::Rule => out.push_str("<hr>"),
            BlockKind::Image { alt, url } => out.push_str(&format!("<img src=\"{}\" alt=\"{}\">", esc(url), esc(alt))),
            BlockKind::CodeFence { lang, closing: false } => {
                let mut code = Vec::new();
                i += 1;
                while i < blocks.len() && blocks[i].kind == BlockKind::CodeLine {
                    code.push(esc(&text[blocks[i].range.clone()]));
                    i += 1;
                }
                let class = if lang.is_empty() { String::new() } else { format!(" class=\"language-{}\"", esc(lang)) };
                out.push_str(&format!("<pre><code{class}>{}</code></pre>", code.join("\n")));
            }
            _ => {}
        }
        i += 1;
    }
    close_lists(&mut lists, &mut out, 0);
    out
}

/// `editor.getText()`: block texts joined by blank lines.
pub fn plain_text(markdown: &str) -> String {
    let text = notes_model::nbsp_to_blank(markdown);
    let blocks = parse_blocks(&text);
    let mut parts: Vec<String> = Vec::new();
    for b in &blocks {
        match &b.kind {
            BlockKind::Blank | BlockKind::CodeFence { .. } | BlockKind::Rule | BlockKind::Image { .. } => {}
            BlockKind::CodeLine => parts.push(text[b.range.clone()].to_string()),
            _ => parts.push(md_plain(&text[b.content.clone()])),
        }
    }
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_of_blocks_and_marks() {
        let h = to_html("# T\n\nA **b** and [l](https://x.y)\n\n- [x] done\n- [ ] todo\n\n```js\nx < 1\n```");
        assert!(h.starts_with("<h1>T</h1><p>A <strong>b</strong> and <a"));
        assert!(h.contains("href=\"https://x.y\">l</a>"));
        assert!(h.contains("data-checked=\"true\""));
        assert!(h.contains("<pre><code class=\"language-js\">x &lt; 1</code></pre>"));
        assert_eq!(plain_text("# T\n\nA **b**"), "T\n\nA b");
    }
}
