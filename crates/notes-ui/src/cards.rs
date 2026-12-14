//! The code block card (CodeBlockView.tsx, notes.css:820-899): its background, its header (the
//! language picker and Copy Code) and the language menu.
//!
//! The card's lines are in the editor field (`decor` sizes the fence lines so the opening one is
//! the margin above plus the card's padding and header, the closing one the bottom padding plus
//! the margin below). Rune's `LineFill` can only paint whole lines, so it would take those margins
//! too, and a field can't host elements in its text. So once laid out, each card's fence lines are
//! read back with `Tx::text_line` and the card's background and header are drawn as elements
//! pinned behind and over the field at those places. Until a card is measured it is drawn with a
//! `LineFill` and no header.
//!
//! Measuring runs from `poll` when what the last build laid out changed (text, caret lines on a
//! fence, width, zoom, images), and from the field's `on_layout` when its size changed (which a
//! change of any line's height does), so the reads see the new layout.

use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

use app_core::tokens::notes::{editor as tk, format_bar as fb};
use notes_model::{parse_blocks, BlockKind};
use rune::{col, el, icon, row, text, Align, El, ScrollSpec, Side, Tx};

use crate::palette::{menu_shadows, Palette};
use crate::state::NotesState;
use crate::widgets::{font, icon_button};

/// CodeBlockView.tsx:5-29 `LANGUAGES`: value, label.
pub(crate) const LANGUAGES: [(&str, &str); 23] = [
    ("", "Auto"),
    ("text", "Plain Text"),
    ("bash", "Bash"),
    ("c", "C"),
    ("cpp", "C++"),
    ("csharp", "C#"),
    ("css", "CSS"),
    ("go", "Go"),
    ("html", "HTML"),
    ("java", "Java"),
    ("javascript", "JavaScript"),
    ("json", "JSON"),
    ("kotlin", "Kotlin"),
    ("markdown", "Markdown"),
    ("php", "PHP"),
    ("powershell", "PowerShell"),
    ("python", "Python"),
    ("ruby", "Ruby"),
    ("rust", "Rust"),
    ("sql", "SQL"),
    ("swift", "Swift"),
    ("typescript", "TypeScript"),
    ("yaml", "YAML"),
];

/// What the select shows for `lang`: its label, or the value itself when it is not in the list
/// (CodeBlockView.tsx:39 adds it as an option of its own).
pub(crate) fn lang_label(lang: &str) -> &str {
    LANGUAGES.iter().find(|(v, _)| *v == lang).map_or(lang, |(_, l)| l)
}

/// One code card of a build, from `decor`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CardSpec {
    /// First byte of the opening fence line, and of the card's last line (the closing fence, or
    /// the last code line of an unclosed card).
    pub open_line: usize,
    pub last_line: usize,
    pub closed: bool,
    /// The opening fence is away from the caret, so the header shows on it.
    pub head: bool,
    /// Margin above the card that the opening fence line holds.
    pub top_gap: f32,
    /// The closing fence is away from the caret: the card ends this far below its top.
    pub close_pad: Option<f32>,
    pub lang: String,
    /// The opening fence's info string (after the backticks), which the picker rewrites.
    pub info: Range<usize>,
    /// The code (`node.textContent`).
    pub code: Range<usize>,
    pub lines: usize,
}

/// Field-local `[y, h]` of a card's opening and last line.
type CardRect = [[f32; 2]; 2];

/// Where the cards were last laid out.
#[derive(Default)]
pub(crate) struct CardGeom {
    /// A hash of what the last build laid out, and of what was last measured (or asked for).
    want: Cell<u64>,
    asked: Cell<u64>,
    /// Line starts to measure, two per card.
    lines: RefCell<Vec<usize>>,
    rects: RefCell<Vec<CardRect>>,
    field: Cell<[f32; 2]>,
}

impl CardGeom {
    /// How many cards (from the first) have a measured place.
    pub(crate) fn measured(&self) -> usize {
        self.rects.borrow().len()
    }

    fn rect(&self, i: usize) -> Option<CardRect> {
        self.rects.borrow().get(i).copied()
    }

    /// What a build laid out: `key` identifies it, `cards` are its cards.
    pub(crate) fn note(&self, key: u64, cards: &[CardSpec]) {
        if self.want.get() != key {
            self.want.set(key);
            *self.lines.borrow_mut() = cards.iter().flat_map(|c| [c.open_line, c.last_line]).collect();
            if cards.len() < self.rects.borrow().len() {
                self.rects.borrow_mut().truncate(cards.len());
            }
        }
    }
}

/// The layout key of a build: everything that moves the cards' lines.
pub(crate) fn layout_key(s: &NotesState, width: f32, em: f32) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.edit.text.hash(&mut h);
    if s.edit.focused {
        let r = crate::editing::selected_lines(&s.edit);
        (r.start, r.end).hash(&mut h);
    }
    (width.to_bits(), em.to_bits(), s.read_only()).hash(&mut h);
    s.images.map.borrow().values().filter(|i| i.is_ready()).count().hash(&mut h);
    h.finish().max(1)
}

/// Reads the cards' lines from the last layout if the cards changed since they were measured.
/// The answers land after this handler (or poll), before the next view build.
pub(crate) fn measure(s: &NotesState, tx: &mut Tx) {
    let g = &s.cards;
    let want = g.want.get();
    if want == 0 || want == g.asked.get() {
        return;
    }
    g.asked.set(want);
    let lines = g.lines.borrow().clone();
    if lines.is_empty() {
        g.rects.borrow_mut().clear();
        return;
    }
    let field: Rc<Cell<Option<[f32; 4]>>> = Rc::default();
    let got: Rc<RefCell<Vec<[f32; 2]>>> = Rc::default();
    let f = field.clone();
    tx.read_layout("note-editor", move |_: &mut NotesState, r, _| f.set(r));
    let n = lines.len();
    for (k, at) in lines.into_iter().enumerate() {
        let (field, got) = (field.clone(), got.clone());
        tx.text_line("note-editor", at, move |s: &mut NotesState, line, _| {
            if let (Some(f), Some(l)) = (field.get(), line) {
                got.borrow_mut().push([l.rect[1] - f[1], l.rect[3]]);
            }
            if k + 1 == n {
                let v = got.take();
                if v.len() == n && s.cards.want.get() == want {
                    *s.cards.rects.borrow_mut() = v.chunks(2).map(|c| [c[0], c[1]]).collect();
                }
            }
        });
    }
}

/// The field's `on_layout`: measure again when its size changed (a scroll only moves it).
pub(crate) fn on_field_layout(s: &mut NotesState, r: [f32; 4], tx: &mut Tx) {
    let size = [r[2], r[3]];
    let old = s.cards.field.get();
    if (old[0] - size[0]).abs() < 0.25 && (old[1] - size[1]).abs() < 0.25 {
        tx.live_only();
        return;
    }
    s.cards.field.set(size);
    s.cards.asked.set(0);
    measure(s, tx);
}

/// A card's box in field-local points: top and bottom.
fn card_box(c: &CardSpec, r: CardRect) -> (f32, f32) {
    let [open, last] = r;
    let top = open[0] + c.top_gap;
    let bottom = match c.close_pad {
        Some(p) if c.closed => last[0] + p,
        _ => last[0] + last[1],
    };
    (top, bottom.max(top))
}

/// The cards' backgrounds, pinned behind the field in its padded column (`left`, `top` and
/// `right` are the field's insets there).
pub(crate) fn backgrounds(s: &NotesState, cards: &[CardSpec], p: &Palette, inset: [f32; 3]) -> Vec<El> {
    let [left, top, right] = inset;
    cards
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let (a, b) = card_box(c, s.cards.rect(i)?);
            Some(el().key(format!("code-card-{i}")).pin(Some(left), Some(top + a), Some(right), None).h(b - a).radius(tk::CODE_CARD_RADIUS).fill(p.code_card))
        })
        .collect()
}

/// `.code-head` over each measured card whose opening fence is away from the caret.
pub(crate) fn headers(s: &NotesState, cards: &[CardSpec], p: &Palette, inset: [f32; 3]) -> Vec<El> {
    let [_, top, right] = inset;
    let editable = !s.read_only();
    cards
        .iter()
        .enumerate()
        .filter(|(_, c)| c.head)
        .filter_map(|(i, c)| {
            let (a, _) = card_box(c, s.cards.rect(i)?);
            let mut lang = row()
                .key(format!("code-lang-{i}"))
                .role("button")
                .label(format!("Language: {}", lang_label(&c.lang)))
                .focusable(false)
                .h(tk::CODE_LANG_HEIGHT)
                .pl(tk::CODE_LANG_PAD_LEFT)
                .pr(tk::CODE_LANG_PAD_RIGHT)
                .radius(tk::CODE_LANG_RADIUS)
                .center_y()
                .child(text(lang_label(&c.lang).to_string()).font(font(tk::CODE_LANG_SIZE, tk::CODE_LANG_WEIGHT)).color(p.text))
                // `select { padding-right: 2px }`, then the label's 4 px gap.
                .child(el().w(2.0 + tk::CODE_LANG_GAP))
                .child(icon(&crate::icons::CHEVRON_DOWN, 12.0).color(p.text_2));
            if editable {
                lang = lang.hover_fill(p.sel).on_press(move |s: &mut NotesState| {
                    s.code_menu = if s.code_menu == Some(i) { None } else { Some(i) };
                    // Electron moves focus to the <select>; the editor keeps it here so the
                    // window's keys (Esc) still reach `keys::window_key`.
                    s.edit.focused = true;
                });
            }
            let copy = icon_button(&format!("code-copy-{i}"), "Copy Code", &crate::icons::CLIPBOARD, tk::CODE_COPY, tk::CODE_COPY_RADIUS, 14.0, p.text_2, p.sel)
                .help("Copy Code")
                .focusable(false)
                .on_press(move |s: &mut NotesState| {
                    // `onMouseDown={(e) => e.preventDefault()}`: the editor keeps focus.
                    s.edit.focused = true;
                    copy_code(s, i);
                });
            Some(
                row()
                    .key(format!("code-head-{i}"))
                    .pin(None, Some(top + a + tk::CODE_CARD_PAD_TOP), Some(right + tk::CODE_CARD_PAD_RIGHT), None)
                    .h(tk::CODE_LANG_HEIGHT)
                    .gap(tk::CODE_HEAD_GAP)
                    .center_y()
                    .child(lang)
                    .child(copy),
            )
        })
        .collect()
}

/// Card `i` of the text as it is now: its info string and code.
fn card_at(text: &str, i: usize) -> Option<(Range<usize>, Range<usize>)> {
    let blocks = parse_blocks(text);
    let mut n = 0;
    for (k, b) in blocks.iter().enumerate() {
        if let BlockKind::CodeFence { closing: false, .. } = b.kind {
            if n == i {
                let lines = blocks[k + 1..].iter().take_while(|x| x.kind == BlockKind::CodeLine).count();
                let code = if lines == 0 { b.range.end..b.range.end } else { blocks[k + 1].range.start..blocks[k + lines].range.end };
                return Some((b.marker.end..b.range.end, code));
            }
            n += 1;
        }
    }
    None
}

/// Copy Code: `native.notes.copy(node.textContent)` (CodeBlockView.tsx:49).
pub(crate) fn copy_code(s: &mut NotesState, i: usize) {
    if let Some((_, code)) = card_at(&s.edit.text, i) {
        let text = s.edit.text[code].to_string();
        s.emit(crate::NotesAction::Copy { text, html: None });
    }
}

/// `updateAttributes({ language: value || null })`: rewrites the fence's info string.
pub(crate) fn set_language(s: &mut NotesState, i: usize, value: &str, tx: &mut Tx) {
    s.code_menu = None;
    s.edit.focused = !s.read_only();
    if s.read_only() {
        return;
    }
    let Some((info, _)) = card_at(&s.edit.text, i) else { return };
    if s.edit.text[info.clone()] == *value {
        return;
    }
    let e = notes_model::Edit { range: info, insert: value.to_string(), caret: None };
    crate::editing::apply(&mut s.edit, &e);
    s.touch(tx);
}

/// The select's option list, under the picker (the native popup lists every option; this one
/// scrolls past 10).
pub(crate) fn lang_menu(s: &NotesState, p: &Palette, i: usize) -> Option<El> {
    let (info, _) = card_at(&s.edit.text, i)?;
    let current = s.edit.text[info].split_whitespace().next().unwrap_or("").to_string();
    let known = LANGUAGES.iter().any(|(v, _)| *v == current);
    let mut options: Vec<(String, String)> = Vec::new();
    if !known {
        options.push((current.clone(), current.clone()));
    }
    options.extend(LANGUAGES.iter().map(|(v, l)| (v.to_string(), l.to_string())));
    let mut list = col().w_full();
    for (k, (value, label)) in options.into_iter().enumerate() {
        let on = value == current;
        list = list.child(
            row()
                .key(format!("code-lang-item-{k}"))
                .role("menuitemradio")
                .label(label.clone())
                .focusable(false)
                .h(fb::MENU_ITEM_HEIGHT)
                .px(fb::MENU_ITEM_PAD_X)
                .radius(fb::MENU_ITEM_RADIUS)
                .center_y()
                .hover_fill(p.sel)
                .on_press_tx(move |s: &mut NotesState, tx: &mut Tx| set_language(s, i, &value, tx))
                .child(text(label).font(font(fb::MENU_ITEM_SIZE, fb::MENU_ITEM_WEIGHT)).color(if on { p.note_accent } else { p.text })),
        );
    }
    let mut menu = col()
        .key("code-lang-menu")
        .role("menu")
        .label("Language")
        .w(LANG_MENU_WIDTH)
        .max_h(LANG_MENU_MAX_H)
        .padding(fb::MENU_PAD)
        .radius(fb::MENU_RADIUS)
        .fill(p.panel)
        .border(1.0, p.border)
        .scroll(ScrollSpec::default())
        .anchored(format!("code-lang-{i}"), Side::Bottom, Align::End, 4.0)
        .child(list);
    for sh in menu_shadows(0.35, 0.2) {
        menu = menu.box_shadow(sh);
    }
    let scrim = el().key("code-lang-scrim").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).on_press(|s: &mut NotesState| {
        s.code_menu = None;
        s.edit.focused = !s.read_only();
    });
    Some(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).child(scrim).child(menu))
}

/// The language menu: the format bar menu's look, sized for the 23 languages.
const LANG_MENU_WIDTH: f32 = 160.0;
const LANG_MENU_MAX_H: f32 = 10.0 * fb::MENU_ITEM_HEIGHT + 2.0 * fb::MENU_PAD;
