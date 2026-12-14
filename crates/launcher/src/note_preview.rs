//! The note preview of the Notes view's detail pane (`NotePreview.tsx`): a read-only rendering of a
//! note's Markdown with the metrics of `.note-content.preview` in `notes.css`.
//!
//! Which rules apply is decided by specificity, not by file order: `.note-content p`, `ul`, `h1..h3`,
//! `blockquote`, `pre` and `hr` carry their own margins (`.note-content p { margin: 0 }` beats
//! `.note-content > * + * { margin-top: .7em }`), the later notes-window block (`notes.css:758-816`,
//! `1269-1305`) sets `line-height: 1.55`, the 14 px checkbox and the 0.2em task padding, and
//! `.note-content.preview` sets the 13.5 px size and no padding.

use notes_model::{Block, BlockKind, Span as MdSpan, SpanKind, parse_blocks};
use rune::{Color, El, Span, SurfaceFit, col, el, rich, row, text};

use crate::state::LauncherState;
use crate::theme::{Pal, hex, mono, ui};
use crate::ui::label;

/// `.note-content.preview { font-size: 13.5px }`.
const BASE: f32 = 13.5;
/// `.note-content { line-height: 1.55 }` (the notes-window override of the editor's 1.6).
const LINE: f32 = 1.55;
/// `ul, ol { padding-left: 1.5em }`.
const LIST_INDENT: f32 = 1.5 * BASE;
/// `input[type='checkbox'] { width: 14px; height: 14px }`.
const CHECK: f32 = 14.0;
/// `--note-accent`: the product accent, #D72B16.
fn accent() -> Color {
    hex(0xD72B16)
}

/// Inline Markdown as styled text: the syntax characters are dropped (tiptap's `textContent`) and
/// each span's inner range gets its weight, italics, code face, link colour or strike line.
/// `Span`s of a block are absolute byte offsets into `markdown` (`notes_model::inline`).
fn inline_text(p: &Pal, markdown: &str, block: &Block, color: Color) -> El {
    inline_text_struck(p, markdown, block, color, false)
}

/// [inline_text], with the whole line struck through when done (a ticked to-do).
fn inline_text_struck(p: &Pal, markdown: &str, block: &Block, color: Color, done: bool) -> El {
    let content = block.content.clone();
    let src = markdown.get(content.clone()).unwrap_or("");
    let mut dropped = vec![false; src.len()];
    let mut mark = |from: usize, to: usize| {
        for d in dropped.iter_mut().take(to.min(src.len())).skip(from.min(src.len())) {
            *d = true;
        }
    };
    for s in &block.spans {
        let (start, end) = (s.range.start.saturating_sub(content.start), s.range.end.saturating_sub(content.start));
        let (inner_start, inner_end) = (s.inner.start.saturating_sub(content.start), s.inner.end.saturating_sub(content.start));
        match s.kind {
            SpanKind::Image { .. } => mark(start, end),
            _ => {
                mark(start, inner_start);
                mark(inner_end, end);
            }
        }
    }
    // `at[i]`: where byte `i` of the source lands in the plain string.
    let mut plain = String::new();
    let mut at = vec![0usize; src.len() + 1];
    for (i, ch) in src.char_indices() {
        for k in 0..ch.len_utf8() {
            at[i + k] = plain.len();
        }
        if !dropped[i] {
            plain.push(ch);
        }
    }
    at[src.len()] = plain.len();

    let mut spans: Vec<Span> = Vec::new();
    let mut strikes: Vec<(usize, usize, Option<Color>)> = Vec::new();
    for s in &block.spans {
        let (from, to) = (at[s.inner.start.saturating_sub(content.start).min(src.len())], at[s.inner.end.saturating_sub(content.start).min(src.len())]);
        if from >= to {
            continue;
        }
        spans.push(style_of(p, s, Span::new(from, to)));
        if s.kind == SpanKind::Strike {
            strikes.push((from, to, None));
        }
    }
    if done && !plain.is_empty() {
        strikes.push((0, plain.len(), Some(color)));
    }
    let spans = spans.into_iter().filter(|s| s.weight.is_some() || s.italic || s.mono || s.underline.is_some() || s.color.is_some()).collect();
    rich(plain, spans).font(ui(BASE, 400).lh(BASE * LINE)).color(color).strikes(strikes)
}

/// What a span looks like (`.note-content code`, `a`, `strong`, `em`).
fn style_of(p: &Pal, s: &MdSpan, base: Span) -> Span {
    match &s.kind {
        SpanKind::Bold => base.weight(700.0),
        SpanKind::Italic => base.italic(),
        SpanKind::Code => base.mono().size(0.88 * BASE).bg(p.kbd, 2.0),
        SpanKind::Link { .. } => base.color(accent()).underline(accent()),
        SpanKind::Strike | SpanKind::Image { .. } => base,
    }
}

/// An image block (`.note-content img`): natural size, shrunk to the pane, 8 px corners. A note
/// whose image has not been handed to the state yet shows a quiet placeholder of the same width.
fn image(s: &LauncherState, p: &Pal, url: &str) -> El {
    match s.note_image(url) {
        Some(px) => {
            let (w, h) = px.size();
            if w == 0 || h == 0 {
                return el().w_full().h(0.0);
            }
            el().w_full().max_w(w as f32).aspect_ratio(w as f32 / h as f32).radius(8.0).clip_rounded(8.0).pixels_fit(px, SurfaceFit::Fill)
        }
        None => el().w_full().h(96.0).radius(8.0).fill(p.kbd),
    }
}

/// The checkbox of `ul[data-type='taskList'] input[type='checkbox']`: a 14 px box with a 1.5 px
/// accent border, and when checked an accent fill with a 2 px `--bg` ring inset in it.
fn checkbox(p: &Pal, checked: bool) -> El {
    let mut boxed = el().size(CHECK, CHECK).radius(4.0).border(1.5, accent()).center();
    if checked {
        boxed = boxed.fill(accent()).child(el().size(CHECK - 3.0, CHECK - 3.0).radius(2.5).fill(p.bg).center().child(el().size(CHECK - 7.0, CHECK - 7.0).radius(0.5).fill(accent())));
    }
    boxed
}

/// A read-only rendering of a note: headings, lists, tasks, quotes, code, rules and images.
pub fn note_preview(s: &LauncherState, p: &Pal, markdown: &str) -> El {
    let blocks = parse_blocks(markdown);
    let mut c = col().w_full().min_w(0.0);
    // Margin collapsing between siblings: the gap is the larger of the two margins.
    let prev_bottom = std::cell::Cell::new(None::<f32>);
    let push = |c: El, el_: El, top: f32, bottom: f32, first_top: f32| -> El {
        let gap = match prev_bottom.get() {
            Some(b) => top.max(b),
            None => first_top,
        };
        prev_bottom.set(Some(bottom));
        c.child(el_.mt(gap))
    };
    // `.note-content > :first-child { margin-top: .4em }` wins over every block's own top margin.
    let first = 0.4 * BASE;
    let mut prev_was_item = false;
    let mut prev_was_task = false;
    let mut i = 0;
    while i < blocks.len() {
        let b = &blocks[i];
        let is_item = matches!(&b.kind, BlockKind::Bullet { .. } | BlockKind::Ordered { .. } | BlockKind::Task { .. });
        if prev_was_item && !is_item && !matches!(&b.kind, BlockKind::Blank) {
            // `ul, ol { margin: .25em 0 }` ends the list.
            prev_bottom.set(Some(0.25 * BASE));
        }
        match &b.kind {
            BlockKind::Blank | BlockKind::CodeFence { closing: true, .. } => {
                i += 1;
                continue;
            }
            BlockKind::Heading(level) => {
                let size = match level {
                    1 => 1.55 * BASE,
                    2 => 1.3 * BASE,
                    _ => 1.1 * BASE,
                };
                let plain = notes_model::plain_text(markdown.get(b.content.clone()).unwrap_or(""));
                // `h1, h2, h3 { margin: .9em 0 .2em; line-height: 1.25; font-weight: 650; letter-spacing: -.01em }`
                let h = text(plain).font(ui(size, 650).lh(size * 1.25).tracking(-0.01 * size)).color(p.text).wrap();
                c = push(c, h, 0.9 * size, 0.2 * size, 0.4 * size);
                prev_was_item = false;
            }
            BlockKind::Bullet { indent } | BlockKind::Ordered { indent, .. } | BlockKind::Task { indent, .. } => {
                let pl = *indent as f32 * LIST_INDENT;
                let task = matches!(&b.kind, BlockKind::Task { .. });
                let line = match &b.kind {
                    BlockKind::Task { checked, .. } => {
                        let color = if *checked { p.text_2 } else { p.text };
                        // `li { display: flex; gap: .5em; padding: .2em 0 }`, the label is one line tall.
                        row()
                            .pl(pl)
                            .gap(0.5 * BASE)
                            .py(0.2 * BASE)
                            .child(row().h(LINE * BASE).center_y().child(checkbox(p, *checked)))
                            .child(inline_text_struck(p, markdown, b, color, *checked).grow(1.0).min_w(0.0))
                    }
                    BlockKind::Ordered { n, .. } => row()
                        .pl(pl)
                        .child(el().w(LIST_INDENT).justify_end().pr(4.0).child(label(format!("{n}."), ui(BASE, 400).lh(BASE * LINE), p.text_2)))
                        .child(inline_text(p, markdown, b, p.text).grow(1.0).min_w(0.0)),
                    _ => row()
                        .pl(pl)
                        .child(el().w(LIST_INDENT).justify_end().pr(6.0).child(label("\u{2022}", ui(BASE, 400).lh(BASE * LINE), p.text)))
                        .child(inline_text(p, markdown, b, p.text).grow(1.0).min_w(0.0)),
                };
                // `li + li { margin-top: .15em }`, none between tasks; the list's own `.25em`
                // collapses with its neighbours.
                let top = if prev_was_item { if task && prev_was_task { 0.0 } else { 0.15 * BASE } } else { 0.25 * BASE };
                c = push(c, line, top, 0.0, first);
                prev_was_item = true;
                prev_was_task = task;
            }
            BlockKind::Quote => {
                // `blockquote { margin: .4em 0; padding-left: .9em; border-left: 3px solid var(--border) }`
                let q = row().pl(0.9 * BASE).border_sides([0.0, 0.0, 0.0, 3.0], p.border).child(inline_text(p, markdown, b, p.text_2).grow(1.0).min_w(0.0));
                c = push(c, q, 0.4 * BASE, 0.4 * BASE, first);
                prev_was_item = false;
            }
            BlockKind::CodeFence { .. } => {
                // The fence line plus every inner line up to the closing fence is one card.
                let mut lines: Vec<String> = Vec::new();
                i += 1;
                while i < blocks.len() && !matches!(&blocks[i].kind, BlockKind::CodeFence { .. }) {
                    lines.push(markdown.get(blocks[i].range.clone()).unwrap_or("").to_string());
                    i += 1;
                }
                let mut card = col().px(0.9 * BASE).py(0.75 * BASE).radius(8.0).fill(p.card).border(1.0, p.sep).border_layout();
                for l in lines {
                    let l = if l.is_empty() { " ".to_string() } else { l };
                    card = card.child(text(l).font(mono(0.86 * BASE, 400).lh(0.86 * BASE * 1.55)).color(p.text));
                }
                c = push(c, card, 0.5 * BASE, 0.5 * BASE, first);
                prev_was_item = false;
            }
            BlockKind::CodeLine => {}
            BlockKind::Rule => {
                // `hr { border-top: 1px solid var(--border); margin: 1em 0 }`
                c = push(c, el().w_full().h(1.0).fill(p.border), BASE, BASE, first);
                prev_was_item = false;
            }
            BlockKind::Image { url, .. } => {
                // `img { display: block; margin: .5em 0; border-radius: 8px }`
                c = push(c, image(s, p, url), 0.5 * BASE, 0.5 * BASE, first);
                prev_was_item = false;
            }
            BlockKind::Paragraph => {
                // `p { margin: 0 }`: consecutive paragraphs touch, blank ones are `&nbsp;` lines.
                c = push(c, inline_text(p, markdown, b, p.text), 0.0, 0.0, first);
                prev_was_item = false;
            }
        }
        i += 1;
    }
    c
}

/// The image URLs of a note, in order (what the app has to load into [`LauncherState::set_note_image`]).
pub fn image_urls(markdown: &str) -> Vec<String> {
    parse_blocks(markdown)
        .into_iter()
        .filter_map(|b| match b.kind {
            BlockKind::Image { url, .. } => Some(url),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_images_of_a_note() {
        let md = "# T\n\n![a](rc-image://one.png)\ntext\n![b](rc-image://two.png)\n";
        assert_eq!(image_urls(md), ["rc-image://one.png", "rc-image://two.png"]);
        assert!(image_urls("no images **here**").is_empty());
    }
}
