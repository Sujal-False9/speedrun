//! `notes_view`: the Notes window (NotesApp.tsx:566-700, notes.css).

use app_core::tokens::notes::{editor as tk, footer as ft, toolbar as tb, window as wn};
use rune::{col, el, icon, row, spacer, text, text_input, Color, Cx, El, RichStyle, ScrollSpec, TextStyle, Tx};

use crate::actions::{self, Act};
use crate::palette::Palette;
use crate::state::{NotesState, Overlay};
use crate::widgets::{font, icon_button};
use crate::{chrome, decor, keys, overlays};

/// The palette for this build: the state's theme override, else the system's; see-through on a
/// pinned board.
pub(crate) fn palette(s: &NotesState, cx: &Cx<NotesState>) -> Palette {
    let p = Palette::new(s.dark.unwrap_or_else(|| cx.system_dark()), s.accent);
    if s.is_glass() { crate::glass::palette(&p, s.glass) } else { p }
}

/// The whole Notes window.
pub fn notes_view(s: &NotesState, cx: &mut Cx<NotesState>) -> El {
    let p = palette(s, cx);
    let win = cx.layout_size("notes-root").unwrap_or([wn::DEFAULT_W, wn::DEFAULT_H]);
    let glass = s.is_glass();
    // `.from-dock:not(.glass)` rounds 4px; a glass board keeps `.notes-window`'s 8px.
    let radius = if s.from_dock && !glass { wn::RADIUS_FROM_DOCK } else { wn::RADIUS };
    let read_only = s.read_only();
    let mut root = col()
        .key("notes-root")
        .w_full()
        .h_full()
        .fill(p.bg)
        .border(wn::BORDER, p.border)
        // CSS borders take layout room; Rune's paint inside unless asked.
        .border_layout()
        .radius(radius)
        .clip_rounded(radius)
        .on_key_preview(keys::window_key)
        .on_drop_files(|s: &mut NotesState, files: &[std::path::PathBuf], _tx: &mut Tx| {
            if !s.read_only() && !files.is_empty() {
                s.emit(crate::NotesAction::DropImages { paths: files.to_vec() });
            }
        })
        .child(toolbar(s, &p, win));
    if read_only && s.current_note().is_some() {
        root = root.child(banner(&p));
    }
    root = root.child(body(s, cx, &p, win).opacity(crate::glass::content_opacity(s)));
    let bar = s.show_format_bar && !read_only && !glass;
    if bar {
        root = root.child(chrome::format_bar(s, &p));
    }
    root = root.child(crate::glass::resize_grip(win));
    if let Some(menu) = s.fb_menu.filter(|_| bar) {
        root = root.child(chrome::format_menu(s, &p, menu));
    }
    if let Some(menu) = s.code_menu.and_then(|i| crate::cards::lang_menu(s, &p, i)) {
        root = root.child(menu);
    }
    if let Some(t) = &s.toast {
        root = root.child(chrome::toast(&p, &t.text, t.failure, win));
    }
    if !s.overlay.is_open() {
        root = chrome::suggestion_layer(root, s, cx, &p);
    }
    match &s.overlay {
        Overlay::None => {}
        Overlay::Browse(b) => root = root.child(overlays::browse_view(s, b, &p, win)),
        Overlay::Actions(a) => root = root.child(overlays::actions_view(s, a, &p, win)),
        Overlay::Link(e) => root = root.child(overlays::link_view(s, e, &p, win)),
    }
    root
}

fn tool_size(s: &NotesState) -> (f32, f32) {
    if s.from_dock { (tb::TOOL_BTN_FROM_DOCK, tb::TOOL_BTN_FROM_DOCK_RADIUS) } else { (tb::TOOL_BTN, tb::TOOL_BTN_RADIUS) }
}

/// `.notes-toolbar` (NotesApp.tsx:566-626).
fn toolbar(s: &NotesState, p: &Palette, win: [f32; 2]) -> El {
    let (size, r) = tool_size(s);
    let tool = |key: &str, label: &str, help: &str, ic: &'static rune::Icon, glyph: f32, color: Color| {
        icon_button(key, label, ic, size, r, glyph, color, p.sel).help(help.to_string()).press_scale(tb::PRESS_SCALE)
    };
    let glass = s.is_glass();
    // A pinned board drops the empty left side so a narrow, fitted board keeps its buttons.
    let mut left = row().gap(tb::TOOLS_GAP).center_y();
    if !glass {
        left = left
            .child(tool("tool-actions", "Actions", "Actions (Ctrl K)", &crate::icons::TERMINAL, 24.0, p.text_2).on_press(|s: &mut NotesState| {
                if matches!(s.overlay, Overlay::Actions(_)) { overlays::close(s) } else { overlays::open_actions(s) }
            }))
            .child(tool("tool-browse", "Browse Notes", "Browse Notes (Ctrl P)", &crate::icons::CARDS, 15.0, p.text_2).on_press(|s: &mut NotesState| {
                if matches!(s.overlay, Overlay::Browse(_)) { overlays::close(s) } else { overlays::open_browse(s) }
            }));
    }
    let pinned = s.current_note().is_some_and(notes_model::Note::is_pinned);
    let title = actions::title(s);
    let center = row().grow(1.0).shrink().min_w(0.0).gap(tb::TITLE_GAP).help(title.clone());
    // A pinned board reads like a Game Bar widget header: title on the left, controls on the right.
    let mut center = if glass { center.center_y().pl(4.0) } else { center.center() };
    // `.notes-window.glass .notes-title { color: var(--text) }`.
    let title_color = if glass { p.text } else { p.text_2 };
    center = center.child(text(title).font(font(tb::TITLE_SIZE, tb::TITLE_WEIGHT)).color(title_color).truncate());
    if !glass && !s.read_only() {
        center = row().grow(1.0).shrink().min_w(0.0).center_y()
            .on_layout(|s: &mut NotesState, rect| s.tab_strip_bounds = Some(rect))
            .child(crate::tabs::strip(s, p, win))
            .child(tool("tool-new", "New Tab", "New Tab (Ctrl T)", &crate::icons::PLUS, 16.0, p.text_2)
                .no_window_drag().on_press(|s: &mut NotesState| s.add_tab()));
    }
    let mut right = row().center_y().justify_end();
    right = right.gap(tb::SIDE_END_GAP);
    if let Some(f) = s.focus_chip.as_ref().filter(|f| f.speedrun && !glass) {
        right = right.child(chrome::focus_chip(p, f));
    }
    let mut controls = Vec::new();
    if glass {
        controls.push(crate::glass::settings_button(s, p, size, r));
    }
    if s.current_note().is_some() && !s.read_only() {
        let (label, color) = if pinned { ("Unpin Note", p.note_accent) } else { ("Pin Note", p.text_2) };
        controls.push(
            tool("tool-pin", label, &format!("{} Note (Ctrl Shift P)", if pinned { "Unpin" } else { "Pin" }), &crate::icons::PUSH_PIN, 15.0, color)
                .on_press(|s: &mut NotesState| actions::run(s, Act::Pin)),
        );
    }
    right = right.child(crate::glass::controls(controls));
    if !glass {
        right = right.child(
            icon_button("tool-close", "Close", &crate::icons::XMARK, size, r, 15.0, p.text_2, crate::palette::c(tb::CLOSE_HOVER))
                .help("Close (Esc)")
                .press_scale(tb::PRESS_SCALE)
                .on_press(|s: &mut NotesState| s.hide()),
        );
    }
    row()
        .key("notes-toolbar")
        .h(tb::HEIGHT)
        .pl(tb::PAD_LEFT)
        .pr(tb::PAD_RIGHT)
        .gap(tb::GAP)
        .center_y()
        .fill(if glass || s.read_only() { rune::Color::TRANSPARENT } else { crate::palette::c(p.theme.footer) })
        .window_drag()
        .child(left)
        .child(center)
        .child(right)
}

/// `.deleted-banner` (NotesApp.tsx:628-638).
fn banner(p: &Palette) -> El {
    let btn = row()
        .key("banner-restore")
        .role("button")
        .label("Restore")
        .gap(ft::BANNER_BTN_GAP)
        .px(ft::BANNER_BTN_PAD_X)
        .py(ft::BANNER_BTN_PAD_Y)
        .radius(ft::BANNER_BTN_RADIUS)
        .fill(p.kbd)
        .center_y()
        .on_press(|s: &mut NotesState| actions::run(s, Act::Restore))
        .child(icon(&crate::icons::ROTATE_CCW, 12.0).color(p.text))
        .child(text("Restore").font(font(ft::BANNER_SIZE, 500)).color(p.text));
    el().px(ft::BANNER_MARGIN_X).pb(ft::BANNER_MARGIN_BOTTOM).w_full().child(
        row()
            .key("deleted-banner")
            .w_full()
            .gap(ft::BANNER_GAP)
            .pl(ft::BANNER_PAD_LEFT)
            .pr(ft::BANNER_PAD_RIGHT)
            .py(ft::BANNER_PAD_Y)
            .radius(ft::BANNER_RADIUS)
            .fill(p.card)
            .border(1.0, p.sep)
            .center_y()
            .child(text("In Recently Deleted. Restore it to edit.").font(font(ft::BANNER_SIZE, 400)).color(p.text_2).truncate().shrink())
            .child(spacer())
            .child(btn),
    )
}

/// Base text size: `font-size: calc(14px * var(--zoom))`.
pub(crate) fn em(s: &NotesState) -> f32 {
    tk::BASE_SIZE * s.zoom
}

/// `.notes-body` > `.note-scroll` > `.note-content`.
fn body(s: &NotesState, cx: &mut Cx<NotesState>, p: &Palette, win: [f32; 2]) -> El {
    let em = em(s);
    let scale = cx.env().scale;
    let width = cx.layout_size("note-editor").map_or(win[0] - crate::taskdrag::GUTTER - tk::PAD_X - 2.0, |s| s[0]);
    let viewport = cx.layout_size("note-scroll").map_or(win[1] - 80.0, |s| s[1]);
    let d = decor::build(s, p, em, scale, width);
    let read_only = s.read_only();
    let tasks = d.tasks.clone();
    let images = d.images;
    // The field's own size is `pre code`'s (0.9em, line-height 1.55) and every other line carries a
    // span at the note's size: a Parley line is never shorter than its paragraph's strut (as in
    // CSS), so a 14 px base would hold code lines at 21.7 px instead of Electron's 19.53.
    let style = TextStyle::new(em * tk::CODE_CARD_TEXT_EM, 400.0).lh(em * tk::CODE_CARD_TEXT_EM * tk::LINE_HEIGHT);
    let rich = RichStyle { code_fg: None, code_bg: Color::TRANSPARENT, code_block_bg: Color::TRANSPARENT, link: p.note_accent, quote_bar: p.border, marker: Some(p.text) };
    let pad_top = tk::PAD_TOP + d.top_margin;
    let glass = s.is_glass();
    let mut field = text_input(&d.edit, style)
        .key("note-editor")
        .label("Note")
        .w_full()
        // A pinned board fits its content, so the field keeps its natural height to be measured.
        .min_h(if glass { 0.0 } else { (viewport - pad_top - tk::PAD_BOTTOM).max(0.0) })
        .color(p.text)
        .caret(p.text, p.selection)
        .spans(d.spans)
        .strikes(d.strikes)
        .line_fills(d.fills)
        .rich_style(rich)
        .pill_inline_image(move |id| images.get(id).cloned())
        .on_pill_press(move |s: &mut NotesState, id: &str, _press, tx: &mut Tx| {
            let Some(&line) = tasks.get(id) else { return false };
            if !s.read_only() && crate::editing::toggle_task_line(&mut s.edit, line) {
                s.touch(tx);
            }
            true
        })
        .read_only(read_only)
        .on_edit(|s: &mut NotesState| &mut s.edit)
        .on_input_key(keys::editor_key)
        .on_input_change(keys::editor_changed)
        .on_input_selection(keys::editor_selection)
        .on_input_paste(keys::editor_paste);
    if s.edit.text.is_empty() && !read_only {
        field = field.placeholder("Start writing…", p.text_3);
    }
    if d.pending_image {
        s.images_pending.set(true);
    }
    s.cards.note(crate::cards::layout_key(s, width, em), &d.cards);
    s.measure_scroll(cx);
    if glass {
        let fit = cx.layout_size("fit-measure").zip(cx.layout_size("note-editor"));
        s.fit.set(fit.map(|(m, f)| crate::glass::fit_size(m[0], f[1], pad_top)));
    }
    let inset = [crate::taskdrag::GUTTER, pad_top, tk::PAD_X + tk::SCROLLBAR_W];
    let field = field.on_layout_tx(crate::cards::on_field_layout).on_any_press(link_click);
    let mut column = col()
        .key("note-col")
        .w_full()
        .pt(pad_top)
        .pl(crate::taskdrag::GUTTER)
        .pr(tk::PAD_X + tk::SCROLLBAR_W)
        .pb(tk::PAD_BOTTOM)
        .on_pointer_move_local(crate::taskdrag::on_move)
        .children(crate::cards::backgrounds(s, &d.cards, p, inset))
        .child(field)
        .children(if glass { vec![crate::glass::measure(s, em)] } else { crate::cards::headers(s, &d.cards, p, inset) })
        .children(if read_only { Vec::new() } else { crate::taskdrag::over(s, p, em) });
    if s.task_drag.is_some() {
        column = column.on_drawn_layout(crate::taskdrag::column_moved);
    }
    col().key("note-scroll").grow(1.0).min_h(0.0).w_full().scroll(ScrollSpec::default()).child(column)
}

/// Ctrl+click on a link opens it (NoteEditor.tsx:60-67); a plain click only places the caret.
fn link_click(_s: &mut NotesState, button: rune::PointerButton, ev: rune::PointerEvent, tx: &mut Tx) {
    let m = tx.mods();
    if button != rune::PointerButton::Primary || !(m.ctrl || m.cmd) {
        return;
    }
    if ev.x < 0.0 || ev.y < 0.0 || ev.x > ev.w || ev.y > ev.h {
        return;
    }
    tx.text_offset_at("note-editor", ev.window_x, ev.window_y, |s: &mut NotesState, at, _| {
        if let Some(url) = at.and_then(|at| crate::editing::link_url_at(&s.edit.text, at)) {
            s.emit(crate::NotesAction::OpenUrl(url));
        }
    });
}
