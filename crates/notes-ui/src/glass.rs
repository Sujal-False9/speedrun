//! The pinned "glass" board (NotesApp.tsx:543-565, 709-794; notes.css `.notes-window.glass*`,
//! `.glass-*`) and the window's resize grip (NotesApp.tsx:796-830).

use app_core::tokens::notes::{glass as gt, toolbar as tb, window as wn};
use rune::{col, el, row, spacer, text, Color, Cursor, Drag, El, Tx};

use crate::palette::{shadow, Palette};
use crate::state::{GlassPrefs, NotesState};
use crate::widgets::{font, icon_button};

/// The palette a glass board draws with: see-through background (`--glass-bg`), `--text` 14%
/// border, and code cards at `--bg` 60%.
pub(crate) fn palette(p: &Palette, g: GlassPrefs) -> Palette {
    let mut q = *p;
    q.bg = p.bg.alpha(p.bg.a * g.bg_alpha());
    q.border = p.text.alpha(gt::BORDER_TEXT_PERCENT / 100.0);
    q.code_card = p.bg.alpha(gt::CODE_CARD_BG_PERCENT / 100.0);
    q
}

/// The Board options button (`.glass-settings > .tool-btn`). Electron hides it until the board is
/// hovered, but a click-through board never hears hover, so here it always shows, beside the pin.
pub(crate) fn settings_button(s: &NotesState, p: &Palette, size: f32, radius: f32) -> El {
    let open = s.glass_menu;
    icon_button("glass-settings", "Board options", &crate::icons::SLIDERS, size, radius, 14.0, p.text_2, p.sel)
        .help("Board options")
        .fill(if open { p.sel } else { Color::TRANSPARENT })
        .press_scale(tb::PRESS_SCALE)
        .on_layout(|s: &mut NotesState, r: [f32; 4]| s.glass_btn.set(Some(r)))
        .on_press(|s: &mut NotesState| {
            let open = !s.glass_menu;
            s.set_glass_menu(open);
        })
}

/// `.glass-controls`: the options button and the pin. Its rect is what stays clickable while the
/// board lets the mouse through.
pub(crate) fn controls(children: Vec<El>) -> El {
    row()
        .key("glass-controls")
        .gap(2.0)
        .center_y()
        .no_window_drag()
        .on_layout(|s: &mut NotesState, r: [f32; 4]| s.glass_hot.set(Some(r)))
        .children(children)
}

/// The Board options popover's own state. It shows in its own overlay beside the board, so a
/// small, fitted board doesn't clip it.
pub struct BoardOptions {
    pub prefs: GlassPrefs,
    /// `None`: follow the system theme.
    pub dark: Option<bool>,
    pub accent: app_core::tokens::Rgba,
    /// Called with every change (persist it and give it to the Notes window).
    pub on_change: Option<fn(GlassPrefs)>,
    /// Called when Escape closes the popover.
    pub on_close: Option<fn()>,
}

impl Default for BoardOptions {
    fn default() -> Self {
        BoardOptions { prefs: GlassPrefs::default(), dark: None, accent: app_core::tokens::notes::ACCENT_FALLBACK, on_change: None, on_close: None }
    }
}

impl BoardOptions {
    fn set(&mut self, g: GlassPrefs) {
        let g = g.clamped();
        if g != self.prefs {
            self.prefs = g;
            if let Some(f) = self.on_change {
                f(g);
            }
        }
    }
}

/// Room around the popover inside its overlay, for its shadow.
pub const BOARD_OPTIONS_MARGIN: f32 = 24.0;
/// The overlay's size: the 250-wide popover, its content's height with room to spare, and the
/// shadow margin. What the popover leaves clear stays transparent and lets clicks through.
pub const BOARD_OPTIONS_SIZE: (f32, f32) = (gt::POP_WIDTH + 2.0 * BOARD_OPTIONS_MARGIN, 210.0 + 2.0 * BOARD_OPTIONS_MARGIN);

/// Where the popover's top-left sits relative to the options button's rect
/// (`.glass-pop { top: calc(100% + 6px); right: -34px }`).
pub fn board_options_origin(button: [f32; 4]) -> (f32, f32) {
    (button[0] + button[2] - gt::POP_RIGHT - gt::POP_WIDTH, button[1] + button[3] + gt::POP_OFFSET)
}

/// Escape closes the popover (`GlassSettings`' capture-phase listener).
pub fn board_options_key(s: &mut BoardOptions, ev: &rune::KeyEvent, _: &mut Tx) -> bool {
    if ev.key == rune::Key::Escape {
        if let Some(f) = s.on_close {
            f();
        }
        return true;
    }
    false
}

/// The Board options popover.
pub fn board_options_view(s: &BoardOptions, cx: &mut rune::Cx<BoardOptions>) -> El {
    let p = Palette::new(s.dark.unwrap_or_else(|| cx.system_dark()), s.accent);
    let g = s.prefs;
    let head = row()
        .gap(gt::ROW_GAP)
        .center_y()
        .mb(-4.0)
        .child(text("Transparency").font(font(gt::ROW_SIZE, gt::ROW_WEIGHT)).color(p.text_2))
        .child(spacer())
        .child(text(format!("{}%", g.transparency)).font(font(gt::ROW_SIZE, gt::ROW_WEIGHT)).color(p.text));
    let pop = col()
        .key("glass-pop")
        .role("dialog")
        .label("Board options")
        .hit()
        .w(gt::POP_WIDTH)
        .padding(gt::POP_PAD)
        .gap(gt::POP_GAP)
        .radius(gt::POP_RADIUS)
        .fill(p.panel)
        .border(1.0, p.border)
        .box_shadow(shadow(gt::POP_SHADOW[0]))
        .box_shadow(shadow(gt::POP_SHADOW[1]))
        .child(head)
        .child(slider(&p, g))
        .child(toggle_row(&p, "glass-bg-only", "Background only", "Keep text and to-dos solid", g.background_only, |g| GlassPrefs { background_only: !g.background_only, ..g }))
        .child(toggle_row(&p, "glass-click-through", "Click-through", "Clicks go to the window behind. The pin stays clickable.", g.click_through, |g| GlassPrefs { click_through: !g.click_through, ..g }));
    el().w_full().h_full().child(pop.absolute(BOARD_OPTIONS_MARGIN, BOARD_OPTIONS_MARGIN))
}

/// `<input type="range" min=0 max=90 step=5>` with `accent-color: --note-accent`.
fn slider(p: &Palette, g: GlassPrefs) -> El {
    const TRACK: f32 = 4.0;
    const THUMB: f32 = 16.0;
    let frac = f32::from(g.transparency) / f32::from(GlassPrefs::MAX_TRANSPARENCY);
    let set = |s: &mut BoardOptions, d: &mut Drag, _: &mut Tx| {
        let w = (d.w - THUMB).max(1.0);
        let f = ((d.x - THUMB / 2.0) / w).clamp(0.0, 1.0);
        let steps = f32::from(GlassPrefs::MAX_TRANSPARENCY / GlassPrefs::STEP);
        let v = ((f * steps).round() as u8) * GlassPrefs::STEP;
        let g = s.prefs;
        s.set(GlassPrefs { transparency: v, ..g });
    };
    el().key("glass-transparency")
        .role("slider")
        .label("Transparency")
        .w_full()
        .h(THUMB)
        .drag_threshold(0.0)
        .cursor(Cursor::Pointer)
        .on_drag(set)
        .child(
            el().pin(Some(THUMB / 2.0), Some((THUMB - TRACK) / 2.0), Some(THUMB / 2.0), None)
                .h(TRACK)
                .radius(TRACK / 2.0)
                .clip_rounded(TRACK / 2.0)
                .fill(p.kbd)
                .child(el().h_full().w_frac(frac).fill(p.note_accent)),
        )
        .child(slider_thumb(p, frac, THUMB))
}

/// The thumb, positioned by a fraction of the track the layout doesn't know yet: a row whose
/// leading spacer takes `frac` of the free width.
fn slider_thumb(p: &Palette, frac: f32, size: f32) -> El {
    row()
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(size)
        .child(el().grow(frac.max(0.0001)))
        .child(el().size(size, size).radius(size / 2.0).fill(p.note_accent))
        .child(el().grow((1.0 - frac).max(0.0001)))
}

/// `.glass-row.toggle`: title, small description, and a Windows-style switch.
fn toggle_row(p: &Palette, key: &'static str, title: &'static str, desc: &'static str, on: bool, flip: fn(GlassPrefs) -> GlassPrefs) -> El {
    let knob_x = gt::SWITCH_THUMB_INSET - 1.0 + if on { gt::SWITCH_TRAVEL } else { 0.0 };
    let switch = el()
        .size(gt::SWITCH_W, gt::SWITCH_H)
        .radius(gt::SWITCH_H / 2.0)
        .fill(if on { p.note_accent } else { Color::TRANSPARENT })
        .border(1.0, if on { p.note_accent } else { p.text_2 })
        .child(
            el().absolute(knob_x, gt::SWITCH_THUMB_INSET - 1.0)
                .size(gt::SWITCH_THUMB, gt::SWITCH_THUMB)
                .radius(gt::SWITCH_THUMB / 2.0)
                .fill(if on { Color::WHITE } else { p.text_2 }),
        );
    let words = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(text(title).font(font(gt::ROW_SIZE, gt::ROW_WEIGHT)).color(p.text))
        .child(
            text(desc)
                .font(font(gt::ROW_SMALL_SIZE, 400).lh(gt::ROW_SMALL_SIZE * gt::ROW_SMALL_LINE_HEIGHT))
                .color(p.text_3)
                .mt(2.0)
                .wrap(),
        );
    row()
        .key(key)
        .role("switch")
        .label(title)
        .checked(on)
        .focusable(true)
        .gap(gt::ROW_GAP)
        .center_y()
        .on_press(move |s: &mut BoardOptions| {
            let g = flip(s.prefs);
            s.set(g);
        })
        .child(words)
        .child(switch)
}

/// The 14 x 14 bottom-right grip. The window is transparent, which turns off native edge
/// resizing on Windows, so the grip drives the size itself as Electron's does.
pub(crate) fn resize_grip(win: [f32; 2]) -> El {
    el().key("resize-grip")
        .pin(None, None, Some(0.0), Some(0.0))
        .size(wn::RESIZE_GRIP, wn::RESIZE_GRIP)
        .cursor(Cursor::ResizeNwse)
        .drag_threshold(0.0)
        .no_window_drag()
        .on_drag(move |s: &mut NotesState, d: &mut Drag, _: &mut Tx| s.drag_resize(d, win))
}

/// `--glass-content`, applied to `.notes-body`.
pub(crate) fn content_opacity(s: &NotesState) -> f32 {
    if s.is_glass() { s.glass.content_opacity() } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_numbers_follow_electron() {
        let g = GlassPrefs::default();
        assert_eq!(g.transparency, 50);
        assert!(g.click_through);
        assert!((g.bg_alpha() - 0.5).abs() < 1e-6);
        assert_eq!(g.content_opacity(), 1.0);
        let g = GlassPrefs { transparency: 90, background_only: false, click_through: false };
        assert!((g.content_opacity() - 0.3).abs() < 1e-6);
        assert_eq!(GlassPrefs { transparency: 200, ..g }.clamped().transparency, 90);
    }
}

// ------------------------------------------------------------------ fit a pinned board to its content

/// The narrowest a fitted board gets: room for the title and the pin and options buttons.
pub const FIT_MIN_W: f32 = 220.0;
/// The shortest: the toolbar and one line.
pub const FIT_MIN_H: f32 = 90.0;

/// An invisible copy of the note's lines at their natural width, one per block, styled as the
/// editor draws them closely enough to size the board: headings at their size, list and task
/// lines indented with room for the bullet or checkbox, code in mono inside its card's padding.
/// It never wraps, takes no input and draws nothing; only its laid-out width is read.
pub(crate) fn measure(s: &NotesState, em: f32) -> El {
    use app_core::tokens::notes::editor as tk;
    use notes_model::BlockKind;
    let text_src = &s.edit.text;
    let mut lines = col().key("fit-measure").absolute(0.0, 0.0);
    for b in notes_model::parse_blocks(text_src) {
        let content = text_src.get(b.content.clone()).unwrap_or("");
        let (size, weight, mono, indent) = match &b.kind {
            BlockKind::Blank | BlockKind::CodeFence { .. } | BlockKind::Rule | BlockKind::Image { .. } => continue,
            BlockKind::Heading(1) => (em * tk::H1_EM, tk::HEADING_WEIGHT, false, 0.0),
            BlockKind::Heading(2) => (em * tk::H2_EM, tk::HEADING_WEIGHT, false, 0.0),
            BlockKind::Heading(_) => (em * tk::H3_EM, tk::HEADING_WEIGHT, false, 0.0),
            BlockKind::Bullet { indent } | BlockKind::Ordered { indent, .. } => {
                (em, 400, false, em * tk::LIST_INDENT_EM * (indent_level(*indent) + 1.0))
            }
            BlockKind::Task { indent, .. } => {
                (em, 400, false, em * tk::LIST_INDENT_EM * indent_level(*indent) + tk::CHECKBOX + em * tk::TASK_GAP_EM)
            }
            BlockKind::Quote => (em, 400, false, 16.0),
            BlockKind::CodeLine => (em * tk::CODE_CARD_TEXT_EM, 400, true, tk::CODE_CARD_PAD_LEFT + 10.0),
            BlockKind::Paragraph => (em, 400, false, 0.0),
        };
        let shown = if mono { content.to_string() } else { notes_model::plain_text(content) };
        if shown.trim().is_empty() {
            continue;
        }
        let style = if mono { crate::widgets::mono(size, weight) } else { font(size, weight) };
        lines = lines.child(row().pl(indent).child(text(shown).font(style)));
    }
    // A zero-size holder keeps the copy out of the scroll extent.
    el().absolute(0.0, 0.0).size(0.0, 0.0).opacity(0.0).child(lines)
}

/// Columns of leading space -> nesting level (lists indent by two or three columns).
fn indent_level(cols: usize) -> f32 {
    (cols as f32 / 2.0).floor()
}

/// The board's size for its content, in window points: the widest line plus the editor's side
/// padding and scrollbar gutter, by the toolbar plus the editor's natural height.
pub(crate) fn fit_size(text_w: f32, field_h: f32, pad_top: f32) -> [f32; 2] {
    use app_core::tokens::notes::editor as tk;
    let w = text_w + crate::taskdrag::GUTTER + tk::PAD_X + tk::SCROLLBAR_W + 2.0 * wn::BORDER + 4.0;
    let h = tb::HEIGHT + pad_top + field_h + tk::PAD_BOTTOM + 2.0 * wn::BORDER;
    [w.ceil().max(FIT_MIN_W), h.ceil().max(FIT_MIN_H)]
}
