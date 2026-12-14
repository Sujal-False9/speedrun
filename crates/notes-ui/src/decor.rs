//! The "lighter editor": the note's Markdown in one Rune `text_input`, one line per block (see
//! `form`), styled line by line.
//!
//! Rune's editing model (caret, selection, IME, undo, clipboard, spellcheck) runs on
//! `NotesState::edit`, which only ever holds the Markdown lines. Each view build clones it and adds
//! display-only attributes, none of which reach the state or its undo history:
//!
//! - rich paragraph `Block`s for hanging list indents, list numbers, quote bars and code lines;
//! - `Mark::Pill`s drawn by `El::pill_inline_image` in place of their bytes: the task checkbox
//!   (clickable through `on_pill_press`), bullets, images, the rule, and images that hide block
//!   markers (`#`, `>`, `- `, fences) and carry the block's vertical margins and any indent Rune's
//!   blocks lack (an inline image taller than the text grows its line, which is the only per-line
//!   height a Rune field takes);
//! - `Span`s for the note's size, headings, bold, italic, inline code, links and dimmed markers;
//! - strike lines, and the code card's `LineFill` until `cards` has measured the card.
//!
//! The field's own text style is code's (0.9em): a line is never shorter than its paragraph's
//! strut, so every other line carries a span at the note's size (see `view::body`).
//!
//! Inline markers (`**`, `~~`, `` ` ``, `[`, `](url)`) are hidden except on the lines the caret
//! or selection touches, where they show dimmed. Block markers are always drawn as the Electron
//! editor draws the block (nothing, a bullet, a number, a checkbox, the code card's header).

use std::collections::HashMap;
use std::ops::Range;

use app_core::tokens::notes::editor as tk;
use notes_model::{parse_blocks, Block as MdBlock, BlockKind, SpanKind};
use rune::{Block, Color, InlineImage, LineFill, Mark, MarkRange, Span, TextEdit};

use crate::cards::CardSpec;
use crate::palette::Palette;
use crate::raster::{BoxGeom, BulletGeom};
use crate::state::NotesState;

/// The display-only attributes of one build.
pub(crate) struct Decor {
    pub edit: TextEdit,
    pub spans: Vec<Span>,
    pub strikes: Vec<(usize, usize, Option<Color>)>,
    pub fills: Vec<LineFill>,
    pub images: HashMap<String, InlineImage>,
    /// Pill id -> task line, for checkbox clicks.
    pub tasks: HashMap<String, usize>,
    /// The code cards, in order.
    pub cards: Vec<CardSpec>,
    /// Space above the first line (`.note-content > :first-child { margin-top: 0.4em }`).
    pub top_margin: f32,
    /// An image is still decoding: build again when it lands.
    pub pending_image: bool,
}

fn heading_em(n: u8) -> f32 {
    match n {
        1 => tk::H1_EM,
        2 => tk::H2_EM,
        _ => tk::H3_EM,
    }
}

/// The field's own font size: `pre code` (`0.9em`, notes.css:897-899).
pub(crate) fn base_size(em: f32) -> f32 {
    em * tk::CODE_CARD_TEXT_EM
}

/// Vertical margins of a block in px (notes.css 1:1 pass; `p` keeps `margin: 0` because
/// `.note-content p` outranks `.note-content > * + *`). Adjacent margins collapse to the larger.
fn margins(k: &BlockKind, em: f32) -> (f32, f32) {
    match k {
        BlockKind::Heading(n) => {
            let h = heading_em(*n) * em;
            (tk::HEADING_MARGIN_TOP_EM * h, tk::HEADING_MARGIN_BOTTOM_EM * h)
        }
        BlockKind::Bullet { .. } | BlockKind::Ordered { .. } | BlockKind::Task { .. } => (tk::LIST_MARGIN_Y_EM * em, tk::LIST_MARGIN_Y_EM * em),
        BlockKind::Quote => (tk::QUOTE_MARGIN_Y_EM * em, tk::QUOTE_MARGIN_Y_EM * em),
        BlockKind::CodeFence { .. } | BlockKind::CodeLine => (tk::CODE_CARD_MARGIN_Y_EM * em, tk::CODE_CARD_MARGIN_Y_EM * em),
        BlockKind::Rule => (tk::HR_MARGIN_Y_EM * em, tk::HR_MARGIN_Y_EM * em),
        BlockKind::Image { .. } => (tk::IMAGE_MARGIN_Y_EM * em, tk::IMAGE_MARGIN_Y_EM * em),
        BlockKind::Paragraph | BlockKind::Blank => (0.0, 0.0),
    }
}

/// Inter's ascender and descender in em (as Parley reads the font).
const ASCENT_EM: f32 = 0.96875;
const DESCENT_EM: f32 = 0.2421875;

/// Baseline offset from the top of a CSS line box `line` px tall holding `size` px Inter text.
fn baseline(line: f32, size: f32) -> f32 {
    (line - (ASCENT_EM + DESCENT_EM) * size) * 0.5 + ASCENT_EM * size
}

/// The Electron line box of a block's line: `(height, baseline from top)`.
fn css_line(k: &BlockKind, em: f32) -> (f32, f32) {
    match k {
        BlockKind::Heading(n) => {
            let hs = heading_em(*n) * em;
            let l = tk::HEADING_LINE_HEIGHT * hs;
            (l, baseline(l, hs))
        }
        BlockKind::Task { .. } => {
            // `li { padding: 0.2em 0 }` around a 1.55em line.
            let l = tk::LINE_HEIGHT * em;
            (l + 2.0 * tk::TASK_PAD_Y_EM * em, tk::TASK_PAD_Y_EM * em + baseline(l, em))
        }
        _ => {
            let l = tk::LINE_HEIGHT * em;
            (l, baseline(l, em))
        }
    }
}

/// Whether a block's line carries an image (or, for a fence, a sized run) that can hold its
/// margins.
fn has_spacer(k: &BlockKind) -> bool {
    matches!(
        k,
        BlockKind::Heading(_)
            | BlockKind::Bullet { .. }
            | BlockKind::Ordered { .. }
            | BlockKind::Task { .. }
            | BlockKind::Quote
            | BlockKind::Image { .. }
            | BlockKind::Rule
            | BlockKind::CodeFence { .. }
    )
}

/// The space between each pair of lines, as `(above, below)` extra on the line that carries it.
///
/// A gap goes on a heading or a closing fence above it first (a heading's own line box is taller
/// here than in Electron, so the gap must sit below it to land right; a closing fence is never
/// shorter than the field's strut, so the gap is what makes it tall enough), then on the line
/// above a quote and on the line below a quote (so Rune's quote bar spans the quote's own line
/// box), else on the line below if it can hold it, else on the line above. Gaps between two lines
/// that can hold none (two paragraphs) are 0 in Electron too.
fn gaps(blocks: &[MdBlock], em: f32, spacer: &[bool]) -> Vec<(f32, f32)> {
    let mut out = vec![(0.0f32, 0.0f32); blocks.len()];
    for i in 1..blocks.len() {
        let (a, b) = (&blocks[i - 1], &blocks[i]);
        let gap = if crate::form::same_block(a, b) {
            // `li + li { margin-top: 0.15em }`, except task lists (`taskList li + li { margin-top: 0 }`).
            let tasks = matches!(a.kind, BlockKind::Task { .. }) && matches!(b.kind, BlockKind::Task { .. });
            if a.is_list() && b.is_list() && !tasks { tk::LIST_ITEM_GAP_EM * em } else { 0.0 }
        } else {
            margins(&a.kind, em).1.max(margins(&b.kind, em).0)
        };
        if gap <= 0.0 {
            continue;
        }
        let closing = matches!(a.kind, BlockKind::CodeFence { closing: true, .. });
        if spacer[i - 1] && (matches!(a.kind, BlockKind::Heading(_)) || closing || b.kind == BlockKind::Quote) {
            out[i - 1].1 += gap;
        } else if spacer[i] {
            out[i].0 += gap;
        } else if spacer[i - 1] {
            out[i - 1].1 += gap;
        }
    }
    out
}

/// Room a list line's text needs past Rune's block indent: Electron indents `1.5em` a level
/// (`ul, ol { padding-left: 1.5em }`), Rune `max(round(1.45 x size), 18)` at the field's size.
fn list_extra(level: u8, em: f32) -> f32 {
    let want = tk::LIST_INDENT_EM * em * (f32::from(level) + 1.0);
    (want - Block::Bullet(level).indent_pt(base_size(em))).max(0.0)
}

/// The same for a quote: `border-left: 3px` plus `padding-left: 0.9em`.
fn quote_extra(em: f32) -> f32 {
    (tk::QUOTE_BAR + tk::QUOTE_PAD_LEFT_EM * em - Block::Quote.indent_pt(base_size(em))).max(0.0)
}

struct Builder<'a> {
    text: &'a str,
    p: &'a Palette,
    em: f32,
    scale: f32,
    pills: Vec<MarkRange>,
    spans: Vec<Span>,
    strikes: Vec<(usize, usize, Option<Color>)>,
    fills: Vec<LineFill>,
    images: HashMap<String, InlineImage>,
    tasks: HashMap<String, usize>,
    clear: rune::Pixels,
    next_id: usize,
}

impl Builder<'_> {
    fn pill(&mut self, range: Range<usize>, img: InlineImage) -> String {
        let id = format!("p{}", self.next_id);
        self.next_id += 1;
        self.pills.push(MarkRange::new(range, Mark::Pill(id.clone())));
        self.images.insert(id.clone(), img);
        id
    }

    /// Draws nothing in place of `range`: `width` wide, `ascent` and `descent` around the baseline.
    fn spacer_w(&mut self, range: Range<usize>, width: f32, ascent: f32, descent: f32) {
        if range.start < range.end && !self.text[range.clone()].contains('\n') {
            let img = InlineImage::new(self.clear.clone(), width.max(0.0), ascent.max(0.0), descent.max(0.0));
            self.pill(range, img);
        }
    }

    fn spacer(&mut self, range: Range<usize>, ascent: f32, descent: f32) {
        self.spacer_w(range, 0.0, ascent, descent);
    }

    /// A marker on the caret's line: dimmed.
    fn dim(&mut self, range: Range<usize>) {
        if range.start < range.end {
            self.spans.push(Span::new(range.start, range.end).color(self.p.text_3));
        }
    }

    /// An inline marker: dimmed on the caret's line, else hidden, taking `room` (inline code's
    /// padding, which takes room in Electron).
    fn marker(&mut self, range: Range<usize>, active: bool, room: f32) {
        if active { self.dim(range) } else { self.spacer_w(range, room, 0.0, 0.0) }
    }

    /// Bold, italic, strike, inline code, links and `<u>` on one line's content.
    fn inline(&mut self, b: &MdBlock, active: bool, size: f32) {
        for s in &b.spans {
            let open = s.range.start..s.inner.start;
            let close = s.inner.end..s.range.end;
            let inner = s.inner.clone();
            let mut room = 0.0;
            match &s.kind {
                SpanKind::Bold => self.spans.push(Span::new(inner.start, inner.end).weight(700.0)),
                SpanKind::Italic => self.spans.push(Span::new(inner.start, inner.end).italic()),
                SpanKind::Strike => self.strikes.push((inner.start, inner.end, None)),
                SpanKind::Code => {
                    let code = size * tk::CODE_SIZE_EM;
                    room = tk::CODE_PAD_X_EM * code;
                    self.spans.push(Span::new(inner.start, inner.end).mono().size(code).bg(self.p.kbd, room));
                }
                SpanKind::Link { .. } => {
                    let a = self.p.note_accent;
                    self.spans.push(Span::new(inner.start, inner.end).color(a).underline(a));
                }
                SpanKind::Image { .. } => {
                    self.dim(s.range.clone());
                    continue;
                }
            }
            if s.range != s.inner {
                self.marker(open, active, room);
                self.marker(close, active, room);
            }
        }
        for (range, inner) in crate::editing::underline_spans(self.text, b.content.clone()) {
            self.spans.push(Span::new(inner.start, inner.end).underline(Color::TRANSPARENT));
            self.marker(range.start..inner.start, active, 0.0);
            self.marker(inner.end..range.end, active, 0.0);
        }
    }

    /// The task marker (indent + `- [ ] `) drawn as the checkbox: an image the row's height (plus
    /// its margins) with the 14 px box centred on the first text line and the 0.5em gap after it.
    fn task(&mut self, s: &NotesState, blk: &MdBlock, line: usize, checked: bool, indent: usize, gap: (f32, f32)) {
        let em = self.em;
        let space = tk::TASK_GAP_EM * em;
        let box_x = indent as f32 * (tk::CHECKBOX + space);
        let (row_h, base) = css_line(&blk.kind, em);
        let height = gap.0 + row_h + gap.1;
        let center = gap.0 + tk::TASK_PAD_Y_EM * em + tk::LINE_HEIGHT * em * 0.5;
        let g = BoxGeom { width: box_x + tk::CHECKBOX + space, height, box_x, center_y: center };
        let px = s.raster.checkbox(g, checked, self.p.accent, self.p.theme.bg, self.scale);
        let ascent = gap.0 + base;
        let img = InlineImage::new(px, g.width, ascent, height - ascent).label(if checked { "Checked task" } else { "Task" });
        let id = self.pill(blk.range.start..blk.marker.end, img);
        self.tasks.insert(id, line);
    }

    /// A bullet's marker (indent + `- `): an image `list_extra` wide, the line's height plus its
    /// margins, bleeding left over the indent to draw Chromium's marker and hide Rune's.
    ///
    /// Chromium puts the disc / circle / square 0.75em left of the text and 0.32em above the
    /// baseline, 0.32em / 0.39em / 0.32em across (measured on the Electron captures at 14 px:
    /// a 4.5 px disc centred 10.5 px left of the text, a 5.5 px ring with a 1 px line). Rune draws
    /// its dot `round(7s)/s` points plus the dot's side left of the block indent, 0.34 x the
    /// field's size above the baseline (`emit_block_decorations`).
    fn bullet(&mut self, s: &NotesState, range: Range<usize>, level: u8, ascent: f32, descent: f32) {
        let (em, sc) = (self.em, self.scale);
        let extra = list_extra(level, em);
        let bleed = em.max(14.0);
        let width = extra + 2.0 * bleed;
        let height = ascent + descent + 2.0 * bleed;
        let dot = (4.5 * sc).round().max(3.0);
        let cover = [bleed * sc - (7.0 * sc).round() - dot, (bleed + ascent) * sc - 0.34 * base_size(em) * sc - dot * 0.5, dot];
        let size = em * if level == 1 { 5.5 / 14.0 } else { 4.5 / 14.0 };
        let g = BulletGeom {
            width,
            height,
            cover,
            center: [bleed + extra - 0.75 * em, bleed + ascent - 0.32 * em],
            size,
            stroke: em / 14.0,
            level,
        };
        let px = s.raster.bullet(g, self.p.theme.text, self.p.theme.bg, sc);
        let img = InlineImage::new(px, extra, ascent.max(0.0), descent.max(0.0)).bleed(bleed);
        if range.start < range.end && !self.text[range.clone()].contains('\n') {
            self.pill(range, img);
        }
    }
}

/// Builds the decorated copy of the editor for one view. `width` is the text column in points.
pub(crate) fn build(s: &NotesState, p: &Palette, em: f32, scale: f32, width: f32) -> Decor {
    let text = s.edit.text.as_str();
    let blocks = parse_blocks(text);
    let focused = s.edit.focused && !s.read_only();
    let active_lines = if focused { crate::editing::selected_lines(&s.edit) } else { usize::MAX..usize::MAX };
    let spacer: Vec<bool> = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| has_spacer(&b.kind) && !(matches!(b.kind, BlockKind::Rule | BlockKind::CodeFence { .. }) && active_lines.contains(&i)))
        .collect();
    let gap = gaps(&blocks, em, &spacer);
    let mut b = Builder {
        text,
        p,
        em,
        scale,
        pills: Vec::new(),
        spans: Vec::new(),
        strikes: Vec::new(),
        fills: Vec::new(),
        images: HashMap::new(),
        tasks: HashMap::new(),
        clear: s.raster.clear_image(),
        next_id: 0,
    };
    let mut rich = vec![Block::Paragraph; blocks.len()];
    let mut pending_image = false;
    let mut cards: Vec<CardSpec> = Vec::new();
    let measured = s.cards.measured();
    for (i, blk) in blocks.iter().enumerate() {
        let on = active_lines.contains(&i);
        let (h, base) = css_line(&blk.kind, em);
        let (above, below) = gap[i];
        let marker = blk.range.start..blk.marker.end;
        if !blk.is_code() && blk.range.start < blk.range.end {
            // The note's size on every line but code (the field's own size is code's).
            b.spans.push(Span::new(blk.range.start, blk.range.end).size(em));
        }
        match &blk.kind {
            BlockKind::Blank => {}
            BlockKind::Paragraph => b.inline(blk, on, em),
            BlockKind::Heading(n) => {
                let size = heading_em(*n) * em;
                b.spans.push(Span::new(blk.content.start, blk.content.end).size(size).weight(f32::from(tk::HEADING_WEIGHT)));
                b.spacer(marker, above + base, h - base + below);
                b.inline(blk, on, size);
            }
            BlockKind::Quote => {
                rich[i] = Block::Quote;
                b.spans.push(Span::new(blk.content.start, blk.content.end).color(p.text_2));
                b.spacer_w(marker, quote_extra(em), above + base, h - base + below);
                b.inline(blk, on, em);
            }
            BlockKind::Bullet { indent } => {
                let level = (*indent).min(rune::MAX_LIST_LEVEL as usize) as u8;
                rich[i] = Block::Bullet(level);
                b.bullet(s, marker, level, above + base, h - base + below);
                b.inline(blk, on, em);
            }
            BlockKind::Ordered { indent, .. } => {
                let level = (*indent).min(rune::MAX_LIST_LEVEL as usize) as u8;
                rich[i] = Block::Numbered(level);
                b.spacer_w(marker, list_extra(level, em), above + base, h - base + below);
                b.inline(blk, on, em);
            }
            BlockKind::Task { checked, indent } => {
                b.task(s, blk, i, *checked, *indent, (above, below));
                if *checked {
                    // A done to-do reads as done: dimmed and struck through.
                    b.spans.push(Span::new(blk.content.start, blk.content.end).color(p.text_2));
                    if blk.content.start < blk.content.end {
                        b.strikes.push((blk.content.start, blk.content.end, Some(p.text_2)));
                    }
                }
                b.inline(blk, on, em);
            }
            BlockKind::CodeFence { closing: false, lang } => {
                rich[i] = Block::Code;
                let lines = blocks[i + 1..].iter().take_while(|x| x.kind == BlockKind::CodeLine).count();
                let head = !on;
                cards.push(CardSpec {
                    open_line: blk.range.start,
                    last_line: blk.range.start,
                    closed: false,
                    head,
                    top_gap: if head { above } else { 0.0 },
                    close_pad: None,
                    lang: lang.clone(),
                    info: blk.marker.end..blk.range.end,
                    code: if lines == 0 { blk.range.end..blk.range.end } else { blocks[i + 1].range.start..blocks[i + lines].range.end },
                    lines,
                });
                fence(&mut b, blk, on, above + tk::CODE_CARD_PAD_TOP + tk::CODE_LANG_HEIGHT + tk::CODE_CARD_PRE_MARGIN_TOP);
            }
            BlockKind::CodeFence { closing: true, .. } => {
                rich[i] = Block::Code;
                let n = cards.len();
                if let Some(c) = cards.last_mut().filter(|c| !c.closed) {
                    c.closed = true;
                    c.last_line = blk.range.start;
                    // `.code-card { min-height: 100px }`: a short card's bottom padding grows.
                    let inner = tk::CODE_CARD_PAD_TOP + tk::CODE_LANG_HEIGHT + tk::CODE_CARD_PRE_MARGIN_TOP + c.lines as f32 * base_size(em) * tk::LINE_HEIGHT;
                    let pad = tk::CODE_CARD_PAD_BOTTOM.max(tk::CODE_CARD_MIN_HEIGHT - inner);
                    c.close_pad = (!on).then_some(pad);
                    fence(&mut b, blk, on, pad + below);
                    if n - 1 >= measured {
                        b.fills.push(LineFill::new(c.open_line, blk.range.end).bg(p.code_card).radius(tk::CODE_CARD_RADIUS));
                    }
                }
            }
            BlockKind::CodeLine => {
                rich[i] = Block::Code;
                if blk.range.start < blk.range.end {
                    b.spans.push(Span::new(blk.range.start, blk.range.end).mono());
                }
                if let Some(c) = cards.last_mut().filter(|c| !c.closed) {
                    c.last_line = blk.range.start;
                }
            }
            BlockKind::Rule => {
                if on {
                    b.dim(blk.range.clone());
                } else {
                    let px = crate::raster::hline(width, above + 1.0 + below, above, p.theme.border, scale);
                    b.pill(blk.range.clone(), InlineImage::new(px, width, above + 1.0, below));
                }
            }
            BlockKind::Image { url, alt } => pending_image |= image(&mut b, s, blk, url, alt, width, (above, below)),
        }
    }
    if let Some(c) = cards.last().filter(|c| !c.closed)
        && cards.len() - 1 >= measured
    {
        // An unclosed fence runs to the end, as the parser reads it.
        b.fills.push(LineFill::new(c.open_line, text.len()).bg(p.code_card).radius(tk::CODE_CARD_RADIUS));
    }
    let top_margin = blocks.first().map_or(0.0, |x| match x.kind {
        // Our heading line is taller above the baseline than Electron's 1.25 line box.
        BlockKind::Heading(n) => tk::FIRST_CHILD_MARGIN_TOP_EM * heading_em(n) * em - (tk::LINE_HEIGHT - tk::HEADING_LINE_HEIGHT) * 0.5 * heading_em(n) * em,
        _ => tk::FIRST_CHILD_MARGIN_TOP_EM * em,
    });
    let mut edit = s.edit.clone();
    edit.set_blocks(rich);
    edit.set_marks(b.pills);
    Decor { edit, spans: b.spans, strikes: b.strikes, fills: b.fills, images: b.images, tasks: b.tasks, cards, top_margin: top_margin.max(0.0), pending_image }
}

/// A fence line. Away from the caret its text is invisible and sized so the line is `height` tall:
/// the opening line stands for the margin above the card plus `padding-top 8 + header 24 + pre
/// margin 6`, the closing one for `padding-bottom 14` plus the margin below (notes.css:820-899).
/// On the caret's line it shows dimmed, at code's size.
fn fence(b: &mut Builder, blk: &MdBlock, on: bool, height: f32) {
    let r = blk.range.clone();
    if r.start >= r.end {
        return;
    }
    if on {
        b.spans.push(Span::new(r.start, r.end).mono().color(b.p.text_3));
        return;
    }
    b.spans.push(Span::new(r.start, r.end).size(height / tk::LINE_HEIGHT).color(Color::TRANSPARENT));
}

/// A line that is only `![alt](url)` shows the picture (`max-width: 100%; border-radius: 8px`) in
/// place of the source, with its margins. True while it (or its rounded copy) is still being made
/// (the source shows dimmed until the picture is decoded).
fn image(b: &mut Builder, s: &NotesState, blk: &MdBlock, url: &str, alt: &str, width: f32, gap: (f32, f32)) -> bool {
    let Some(img) = s.images.get(url) else {
        b.dim(blk.content.clone());
        return false;
    };
    let Some([w, h]) = img.size() else {
        b.dim(blk.content.clone());
        return img.error().is_none();
    };
    let dw = (w as f32).min(width.max(1.0));
    let dh = dw * h as f32 / (w as f32).max(1.0);
    // The picture's box is the picture, so its margins ride on a spacer over the `!` and the image
    // takes the rest of the bytes: both sit on the baseline, the spacer sets the line's height.
    let label = if alt.is_empty() { "Image" } else { alt };
    let c = blk.content.clone();
    b.spacer(c.start..c.start + 1, gap.0 + dh, gap.1);
    let radius_px = tk::IMAGE_RADIUS * w as f32 / dw.max(1.0);
    let (pixels, pending) = match s.images.rounded(url, &img, radius_px) {
        Some(px) => (px, false),
        None => (img.pixels().clone(), true),
    };
    let inline = InlineImage::new(pixels, dw, dh, 0.0).label(label);
    b.pill(c.start + 1..c.end, inline);
    pending
}
