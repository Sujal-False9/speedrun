//! The format bar and its menus (FormatBar.tsx), the toast, the focus chip and the slash/emoji
//! menu (SuggestionMenu.tsx).

use app_core::tokens::notes::{format_bar as fb, suggest as sg, toast as tt, toolbar as tb};
use notes_model::{BlockKind, BlockStyle};
use rune::{col, el, icon, row, spacer, text, Align, Cx, El, Icon, ScrollSpec, Side};

use crate::actions::{self, Act};
use crate::editing::{self, Inline};
use crate::palette::{menu_shadows, shadow, Palette};
use crate::state::{FbMenu, FocusChip, NotesState};
use crate::suggest::{self, Suggestion};
use crate::widgets::{font, mono};

/// What the format bar shows as active (FormatBar.tsx:37-48).
struct BarState {
    heading: bool,
    text: bool,
    list: bool,
    link: bool,
    code: bool,
    code_block: bool,
    quote: bool,
}

fn bar_state(s: &NotesState) -> BarState {
    let kind = editing::caret_kind(&s.edit);
    let e = &s.edit;
    BarState {
        heading: matches!(kind, BlockKind::Heading(_)),
        text: [Inline::Bold, Inline::Italic, Inline::Strike, Inline::Underline].into_iter().any(|k| editing::has_inline(e, k)),
        list: matches!(kind, BlockKind::Bullet { .. } | BlockKind::Ordered { .. } | BlockKind::Task { .. }),
        link: !crate::suggest::link_at_caret(e).is_empty(),
        code: editing::has_inline(e, Inline::Code),
        code_block: matches!(kind, BlockKind::CodeFence { .. } | BlockKind::CodeLine),
        quote: kind == BlockKind::Quote,
    }
}

/// One `.fb-btn`. Pressing it never moves focus off the editor (FormatBar's `preventDefault`).
fn fb_button(s: &NotesState, p: &Palette, key: &str, label: &str, ic: &'static Icon, active: bool, drop: bool) -> El {
    let r = if s.from_dock { fb::BTN_RADIUS_FROM_DOCK } else { fb::BTN_RADIUS };
    let color = if active { p.text } else { p.text_2 };
    let mut b = row()
        .key(key)
        .role("button")
        .label(label)
        .help(label.to_string())
        .focusable(false)
        .h(fb::BTN_HEIGHT)
        .min_w(fb::BTN_MIN_WIDTH)
        .gap(fb::BTN_GAP)
        .radius(r)
        .center()
        .hover_fill(p.sel)
        .child(icon(ic, 15.0).color(color));
    b = if drop { b.pl(fb::DROP_PAD_LEFT).pr(fb::DROP_PAD_RIGHT).child(icon(&crate::icons::CHEVRON_DOWN, 11.0).color(color)) } else { b.px(fb::BTN_PAD_X) };
    if active {
        b = b.fill(p.sel);
    }
    b
}

fn toggle_menu(s: &mut NotesState, m: FbMenu) {
    s.fb_menu = if s.fb_menu == Some(m) { None } else { Some(m) };
    s.edit.focused = true;
}

fn editor_act(s: &mut NotesState, act: Act) {
    actions::run_editor(s, act);
    s.edit.focused = true;
}

/// `.format-bar` (FormatBar.tsx:101-128).
pub(crate) fn format_bar(s: &NotesState, p: &Palette) -> El {
    let st = bar_state(s);
    let m = s.fb_menu;
    let center = row()
        .gap(fb::CENTER_GAP)
        .center_y()
        .child(fb_button(s, p, "fb-heading", "Heading", &crate::icons::HEADING, st.heading || m == Some(FbMenu::Heading), true).on_press(|s: &mut NotesState| toggle_menu(s, FbMenu::Heading)))
        .child(fb_button(s, p, "fb-text", "Text Style", &crate::icons::TEXT_CURSOR, st.text || m == Some(FbMenu::Text), true).on_press(|s: &mut NotesState| toggle_menu(s, FbMenu::Text)))
        .child(fb_button(s, p, "fb-link", "Link (Ctrl L)", &crate::icons::LINK, st.link, false).on_press(|s: &mut NotesState| crate::overlays::open_link(s)))
        .child(fb_button(s, p, "fb-image", "Add Image", &crate::icons::IMAGE, false, false).on_press(|s: &mut NotesState| s.emit(crate::NotesAction::PickImages)))
        .child(fb_button(s, p, "fb-code", "Inline Code (Ctrl E)", &crate::icons::CODE, st.code, false).on_press(|s: &mut NotesState| editor_act(s, Act::Inline(Inline::Code))))
        .child(fb_button(s, p, "fb-codeblock", "Code Block (Ctrl Alt C)", &crate::icons::CODE_BLOCK, st.code_block, false).on_press(|s: &mut NotesState| editor_act(s, Act::Block(BlockStyle::Code))))
        .child(fb_button(s, p, "fb-quote", "Blockquote (Ctrl Shift B)", &crate::icons::QUOTE_BLOCK, st.quote, false).on_press(|s: &mut NotesState| editor_act(s, Act::Block(BlockStyle::Quote))))
        .child(el().w(fb::SEP_W).h(fb::SEP_HEIGHT).mx(fb::SEP_MARGIN_X).fill(p.kbd_border))
        .child(fb_button(s, p, "fb-list", "Lists", &crate::icons::BULLET_POINTS, st.list || m == Some(FbMenu::List), true).on_press(|s: &mut NotesState| toggle_menu(s, FbMenu::List)));
    let close = row()
        .key("fb-close")
        .role("button")
        .label("Hide Format Bar")
        .help("Hide Format Bar (Ctrl Shift F)")
        .focusable(false)
        .pin(None, Some((fb::HEIGHT - fb::CLOSE_SIZE) * 0.5), Some(fb::CLOSE_RIGHT), None)
        .size(fb::CLOSE_SIZE, fb::CLOSE_SIZE)
        .center()
        .on_press(|s: &mut NotesState| s.toggle_format_bar())
        .child(icon(&crate::icons::CIRCLE_X, 16.0).color(p.text_3));
    row().key("format-bar").role("toolbar").label("Formatting").h(fb::HEIGHT).px(fb::PAD_X).w_full().center().child(center).child(close)
}

/// FormatBar.tsx `MENUS`: label, shortcut text, action, whether it is on.
fn menu_items(s: &NotesState, m: FbMenu) -> Vec<(&'static str, &'static str, Act, bool)> {
    let kind = editing::caret_kind(&s.edit);
    let e = &s.edit;
    match m {
        FbMenu::Heading => vec![
            ("Text", "Ctrl Alt 0", Act::Heading(0), matches!(kind, BlockKind::Paragraph | BlockKind::Blank)),
            ("Heading 1", "Ctrl Alt 1", Act::Heading(1), kind == BlockKind::Heading(1)),
            ("Heading 2", "Ctrl Alt 2", Act::Heading(2), kind == BlockKind::Heading(2)),
            ("Heading 3", "Ctrl Alt 3", Act::Heading(3), kind == BlockKind::Heading(3)),
        ],
        FbMenu::Text => vec![
            ("Bold", "Ctrl B", Act::Inline(Inline::Bold), editing::has_inline(e, Inline::Bold)),
            ("Italic", "Ctrl I", Act::Inline(Inline::Italic), editing::has_inline(e, Inline::Italic)),
            ("Strikethrough", "Ctrl Shift S", Act::Inline(Inline::Strike), editing::has_inline(e, Inline::Strike)),
            ("Underline", "Ctrl U", Act::Inline(Inline::Underline), editing::has_inline(e, Inline::Underline)),
        ],
        FbMenu::List => vec![
            ("Bullet List", "Ctrl Shift 8", Act::Block(BlockStyle::Bullet), matches!(kind, BlockKind::Bullet { .. })),
            ("Ordered List", "Ctrl Shift 7", Act::Block(BlockStyle::Ordered), matches!(kind, BlockKind::Ordered { .. })),
            ("Task List", "Ctrl Shift 9", Act::Block(BlockStyle::Task), matches!(kind, BlockKind::Task { .. })),
        ],
    }
}

/// `.fb-menu`: opens upward from its button, 6 above it. A press outside closes it (the press
/// is taken by the scrim; in Electron it also reaches what is under it).
pub(crate) fn format_menu(s: &NotesState, p: &Palette, m: FbMenu) -> El {
    let anchor = match m {
        FbMenu::Heading => "fb-heading",
        FbMenu::Text => "fb-text",
        FbMenu::List => "fb-list",
    };
    let mut menu = col()
        .key("fb-menu")
        .role("menu")
        .w(fb::MENU_WIDTH)
        .padding(fb::MENU_PAD)
        .radius(fb::MENU_RADIUS)
        .fill(p.panel)
        .border(1.0, p.border)
        .anchored(anchor, Side::Top, Align::Start, fb::MENU_OFFSET);
    for sh in menu_shadows(0.35, 0.2) {
        menu = menu.box_shadow(sh);
    }
    for (label, keys, act, on) in menu_items(s, m) {
        menu = menu.child(
            row()
                .key(format!("fb-item-{label}"))
                .role("menuitemcheckbox")
                .label(label)
                .focusable(false)
                .h(fb::MENU_ITEM_HEIGHT)
                .px(fb::MENU_ITEM_PAD_X)
                .gap(fb::MENU_ITEM_GAP)
                .radius(fb::MENU_ITEM_RADIUS)
                .center_y()
                .hover_fill(p.sel)
                .on_press(move |s: &mut NotesState| {
                    editor_act(s, act);
                    s.fb_menu = None;
                })
                .child(text(label).font(font(fb::MENU_ITEM_SIZE, fb::MENU_ITEM_WEIGHT)).color(if on { p.note_accent } else { p.text }))
                .child(spacer())
                .child(text(keys).font(font(fb::MENU_KEY_SIZE, 400)).color(p.text_3)),
        );
    }
    let scrim = el().key("fb-scrim").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).on_press(|s: &mut NotesState| {
        s.fb_menu = None;
        s.edit.focused = true;
    });
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).child(scrim).child(menu)
}

/// `.notes-toast`.
pub(crate) fn toast(p: &Palette, msg: &str, failure: bool, win: [f32; 2]) -> El {
    let t = row()
        .key("notes-toast")
        .role("status")
        .max_w(win[0] - 2.0 * tt::SIDE_MARGIN)
        .px(tt::PAD_X)
        .py(tt::PAD_Y)
        .radius(tt::RADIUS)
        .fill(p.panel)
        .border(1.0, p.border)
        .box_shadow(shadow(tt::SHADOW))
        .child(text(msg.to_string()).font(font(tt::SIZE, 400)).color(if failure { p.red } else { p.text }).truncate());
    row().pin(Some(0.0), None, Some(0.0), Some(tt::BOTTOM)).justify_center().child(t)
}

/// `.notes-focus` (N-43): running shows the clock with a green dot, paused shows `Focus mode`.
pub(crate) fn focus_chip(p: &Palette, f: &FocusChip) -> El {
    let (bg, border, fg, dot) = if f.paused {
        (p.kbd, p.kbd_border, p.text_2, p.text_3)
    } else {
        (crate::palette::c(tb::FOCUS_BG), crate::palette::c(tb::FOCUS_BORDER), p.text, crate::palette::c(tb::FOCUS_DOT_COLOR))
    };
    let label = if f.paused { "Focus mode".to_string() } else { f.clock.clone() };
    row()
        .key("notes-focus")
        .role("button")
        .label(format!("Focus session {}", f.goal))
        .help(format!("{} · Edit Focus Session", f.goal))
        .h(tb::FOCUS_HEIGHT)
        .px(tb::FOCUS_PAD_X)
        .gap(tb::FOCUS_GAP)
        .radius(tb::FOCUS_RADIUS)
        .fill(bg)
        .border(1.0, border)
        .center_y()
        .on_press(|s: &mut NotesState| s.emit(crate::NotesAction::EditFocus))
        .child(el().size(tb::FOCUS_DOT, tb::FOCUS_DOT).radius(tb::FOCUS_DOT * 0.5).fill(dot))
        .child(text(label).font(font(tb::FOCUS_SIZE, tb::FOCUS_WEIGHT).features("'tnum' 1")).color(fg))
}

/// Adds the slash/emoji menu (at the caret) and the empty-line hint to `root`.
pub(crate) fn suggestion_layer(mut root: El, s: &NotesState, cx: &mut Cx<NotesState>, p: &Palette) -> El {
    if !s.edit.focused || s.read_only() {
        return root;
    }
    let caret = cx.caret("note-editor");
    let Some([x, y, _, h]) = caret else { return root };
    let em = crate::view::em(s);
    if let Some(sug) = suggest::detect(&s.edit, s.suggest.dismissed) {
        // The menu hangs from the start of the typed `/query` (tiptap's `clientRect`).
        let typed = s.edit.text[sug.range.clone()].chars().count() as f32;
        let left = (x - typed * em * 0.42).max(0.0);
        root = root.child(el().key("caret-anchor").absolute(left, y).size(1.0, h));
        root = root.child(menu(s, p, &sug));
        return root;
    }
    // Placeholder `Type '/' for formatting` on the empty paragraph holding the caret (not the first).
    let (a, b) = s.edit.range();
    let t = &s.edit.text;
    let line = editing::caret_line(&s.edit);
    let empty_line = a == b && (a == 0 || t.as_bytes()[a - 1] == b'\n') && (a == t.len() || t.as_bytes()[a] == b'\n');
    if empty_line && line > 0 && !t.is_empty() && matches!(editing::caret_kind(&s.edit), BlockKind::Blank) {
        root = root.child(
            el().key("slash-hint")
                .absolute(x, y + (h - em * app_core::tokens::notes::editor::LINE_HEIGHT) * 0.5)
                .inert()
                .child(text("Type '/' for formatting").font(font(em, 400).lh(em * app_core::tokens::notes::editor::LINE_HEIGHT)).color(p.text_3)),
        );
    }
    root
}

/// `.suggest`.
fn menu(s: &NotesState, p: &Palette, sug: &Suggestion) -> El {
    let n = sug.items.len();
    let sel = if s.suggest.query == sug.query { s.suggest.sel.min(n.saturating_sub(1)) } else { 0 };
    let mut list = col().key("suggest-list").w_full();
    if n == 0 {
        list = list.child(el().padding(sg::EMPTY_PAD).child(text(suggest::empty_text(sug.kind)).font(font(sg::EMPTY_SIZE, 400)).color(p.text_2)));
    }
    for (i, item) in sug.items.iter().enumerate() {
        let sug2 = sug.clone();
        let mut r = row()
            .key(format!("suggest-{i}"))
            .role("option")
            .label(item.title())
            .focusable(false)
            .h(sg::ITEM_HEIGHT)
            .px(sg::ITEM_PAD_X)
            .gap(sg::ITEM_GAP)
            .radius(sg::ITEM_RADIUS)
            .center_y()
            .w_full()
            .on_hover(move |s: &mut NotesState| {
                s.suggest.sel = i;
            })
            .on_press_tx(move |s: &mut NotesState, tx| {
                suggest::pick(s, &sug2, i);
                s.edit.focused = true;
                s.touch(tx);
            });
        if i == sel {
            r = r.fill(p.sel);
        }
        if let Some(ic) = item.icon() {
            r = r.child(el().w(sg::ICON_WIDTH).center().child(text(ic).font(font(sg::ICON_SIZE, 400))));
        }
        r = r.child(text(item.title()).font(font(sg::ITEM_SIZE, 400)).color(p.text).truncate().grow(1.0).shrink());
        let hint = item.hint();
        if !hint.is_empty() {
            r = r.child(text(hint).font(mono(sg::HINT_SIZE, 400)).color(p.text_3));
        }
        list = list.child(r);
    }
    let mut m = col()
        .key("suggest")
        .role("listbox")
        .w(sg::WIDTH)
        .max_h(sg::MAX_HEIGHT)
        .padding(sg::PAD)
        .radius(sg::RADIUS)
        .fill(p.panel)
        .border(1.0, p.border)
        .clip_rounded(sg::RADIUS)
        .anchored_fit("caret-anchor", Side::Bottom, Align::Start, 4.0);
    for sh in menu_shadows(0.3, 0.18) {
        m = m.box_shadow(sh);
    }
    m.child(col().key("suggest-scroll").shrink().min_h(0.0).scroll(ScrollSpec::default()).child(list))
}
