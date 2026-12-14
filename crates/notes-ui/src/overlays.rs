//! Browse Notes (Browse.tsx), the Action Panel (launcher ActionPanel.tsx in the Notes window) and
//! the link prompt (NotesApp.tsx `LinkPrompt`).

use app_core::fuzzy::score;
use app_core::tokens::launcher::action_panel as ap;
use app_core::tokens::notes::browse as bt;
use notes_model::{note_title, Note};
use rune::{col, el, row, spacer, text, text_input, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx};

use crate::actions::{self, is_combo};
use crate::palette::{shadow, Palette};
use crate::state::{ListState, NotesState, Overlay};
use crate::widgets::{font, icon_button, shortcut};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Pinned,
    Notes,
    Deleted,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Section::Pinned => "Pinned",
            Section::Notes => "Notes",
            Section::Deleted => "Recently Deleted",
        }
    }
}

/// Browse.tsx:28-46: pinned, notes, recently deleted; a query ranks each section by fuzzy score
/// on title and body.
pub(crate) fn browse_rows(s: &NotesState, query: &str) -> Vec<(Section, String)> {
    let q = query.trim();
    let rank = |list: Vec<&Note>| -> Vec<String> {
        if q.is_empty() {
            return list.into_iter().map(|n| n.id.clone()).collect();
        }
        let mut v: Vec<(f64, &Note)> = list.into_iter().map(|n| (score(q, &[note_title(&n.markdown), n.markdown.clone()]), n)).filter(|(sc, _)| *sc > 0.0).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.into_iter().map(|(_, n)| n.id.clone()).collect()
    };
    let active = s.db.sorted();
    let pinned: Vec<&Note> = active.iter().copied().filter(|n| n.is_pinned()).collect();
    let rest: Vec<&Note> = active.iter().copied().filter(|n| !n.is_pinned()).collect();
    let mut rows: Vec<(Section, String)> = Vec::new();
    rows.extend(rank(pinned).into_iter().map(|id| (Section::Pinned, id)));
    rows.extend(rank(rest).into_iter().map(|id| (Section::Notes, id)));
    rows.extend(rank(s.db.deleted()).into_iter().map(|id| (Section::Deleted, id)));
    rows
}

pub(crate) fn open_browse(s: &mut NotesState) {
    let rows = browse_rows(s, "");
    let sel = rows.iter().position(|(_, id)| Some(id.as_str()) == s.current.as_deref()).unwrap_or(0);
    s.fb_menu = None;
    s.overlay = Overlay::Browse(ListState::new(sel));
}

pub(crate) fn open_actions(s: &mut NotesState) {
    s.fb_menu = None;
    s.overlay = Overlay::Actions(ListState::new(0));
}

pub(crate) fn open_link(s: &mut NotesState) {
    if s.read_only() {
        return;
    }
    let mut e = TextEdit::new(crate::suggest::link_at_caret(&s.edit));
    e.focused = true;
    s.fb_menu = None;
    s.overlay = Overlay::Link(e);
}

/// `closeOverlay()`: close and hand the keyboard back to the editor.
pub(crate) fn close(s: &mut NotesState) {
    s.overlay = Overlay::None;
    if !s.read_only() {
        s.edit.focused = true;
    }
}

fn browse_state(s: &mut NotesState) -> Option<&mut ListState> {
    match &mut s.overlay {
        Overlay::Browse(b) => Some(b),
        _ => None,
    }
}

fn browse_selected(s: &NotesState) -> Option<(usize, String)> {
    let Overlay::Browse(b) = &s.overlay else { return None };
    let rows = browse_rows(s, &b.query.text);
    if rows.is_empty() {
        return None;
    }
    let i = b.sel.min(rows.len() - 1);
    Some((i, rows[i].1.clone()))
}

/// Browse.tsx:58-79.
fn browse_key(s: &mut NotesState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let n = match &s.overlay {
        Overlay::Browse(b) => browse_rows(s, &b.query.text).len(),
        _ => return false,
    };
    if ev.key == Key::Escape || is_combo(ev, "ctrl+p") {
        close(s);
        return true;
    }
    if matches!(ev.key, Key::Down | Key::Up) && ev.mods == Default::default() {
        let down = ev.key == Key::Down;
        if let Some(b) = browse_state(s)
            && n > 0
        {
            let i = b.sel.min(n - 1);
            b.sel = if down { (i + 1) % n } else { (i + n - 1) % n };
            tx.scroll_into_view(format!("browse-row-{}", b.sel));
        }
        return true;
    }
    if ev.key == Key::Enter {
        if let Some((_, id)) = browse_selected(s) {
            s.open(&id, crate::state::Nav::Push);
        }
        return true;
    }
    if is_combo(ev, "ctrl+.") || is_combo(ev, "ctrl+shift+p") {
        if let Some((_, id)) = browse_selected(s)
            && s.db.get(&id).is_some_and(|n| !n.is_deleted())
        {
            s.pin_note(&id);
        }
        return true;
    }
    if is_combo(ev, "ctrl+x") || is_combo(ev, "ctrl+shift+backspace") {
        if let Some((_, id)) = browse_selected(s) {
            s.browse_delete(&id);
        }
        return true;
    }
    if is_combo(ev, "ctrl+shift+r") {
        if let Some((_, id)) = browse_selected(s)
            && s.db.get(&id).is_some_and(Note::is_deleted)
        {
            s.restore(&id);
        }
        return true;
    }
    false
}

/// The subtitle (Browse.tsx:81-91).
fn subtitle(s: &NotesState, n: &Note, p: &Palette) -> El {
    let now = (s.now_ms)();
    let line = |t: String| text(t).font(font(bt::SNIPPET_SIZE, 400)).color(p.text_3).truncate();
    if let Some(d) = n.deleted_at.filter(|_| n.is_deleted()) {
        return line(format!("Deleted {}", app_core::format::time_ago_at(d, now).to_lowercase()));
    }
    if Some(n.id.as_str()) == s.current.as_deref() {
        return row()
            .gap(bt::SNIPPET_GAP)
            .center_y()
            .child(el().size(bt::CURRENT_DOT, bt::CURRENT_DOT).radius(bt::CURRENT_DOT * 0.5).fill(p.brand))
            .child(line("Current".into()));
    }
    line(format!("Opened {}", app_core::format::time_ago_at(n.last_opened(), now).to_lowercase()))
}

fn browse_row(s: &NotesState, p: &Palette, i: usize, id: &str, selected: bool) -> El {
    let Some(n) = s.db.get(id) else { return el() };
    let deleted = n.is_deleted();
    let title_color = if deleted { p.text_2 } else { p.text };
    let title = row().center_y()
        .child(text(note_title(&n.markdown)).font(font(bt::TITLE_SIZE, bt::TITLE_WEIGHT)).color(title_color).truncate());
    let mut r = row()
        .key(format!("browse-row-{i}"))
        .role("option")
        .min_h(bt::ROW_MIN_HEIGHT)
        .py(bt::ROW_PAD_Y)
        .px(bt::ROW_PAD_X)
        .gap(bt::ROW_GAP)
        .radius(bt::ROW_RADIUS)
        .center_y()
        .w_full()
        .on_hover(move |s: &mut NotesState| {
            if let Some(b) = browse_state(s)
                && b.sel != i
            {
                b.sel = i;
            }
        })
        .on_press({
            let id = id.to_string();
            move |s: &mut NotesState| s.open(&id, crate::state::Nav::Push)
        })
        .child(col().grow(1.0).shrink().min_w(0.0).gap(bt::TEXT_GAP).child(title).child(subtitle(s, n, p)));
    if selected {
        r = r.fill(p.sel);
        let mut acts = row().gap(bt::ACTION_GAP);
        let (pid, did) = (id.to_string(), id.to_string());
        if deleted {
            acts = acts.child(
                icon_button("browse-restore", "Restore", &crate::icons::ROTATE_CCW, bt::ACTION_BTN, bt::ACTION_RADIUS, 15.0, p.text_2, p.sel)
                    .help("Restore (Ctrl Shift R)")
                    .on_press(move |s: &mut NotesState| s.restore(&pid)),
            );
        } else {
            let (ic, label) = if n.is_pinned() { (&crate::icons::PIN_OFF, "Unpin") } else { (&crate::icons::PIN, "Pin") };
            acts = acts.child(
                icon_button("browse-pin", label, ic, bt::ACTION_BTN, bt::ACTION_RADIUS, 15.0, p.text_2, p.sel)
                    .help(format!("{label} (Ctrl .)"))
                    .on_press(move |s: &mut NotesState| s.pin_note(&pid)),
            );
        }
        acts = acts.child(
            icon_button("browse-delete", "Delete", &crate::icons::TRASH, bt::ACTION_BTN, bt::ACTION_RADIUS, 15.0, p.text_2, p.sel)
                .help(if deleted { "Delete Permanently" } else { "Delete (Ctrl X)" })
                .on_press(move |s: &mut NotesState| s.browse_delete(&did)),
        );
        r = r.child(acts);
    }
    r
}

/// `.overlay-backdrop` + `.browse`.
pub(crate) fn browse_view(s: &NotesState, b: &ListState, p: &Palette, win: [f32; 2]) -> El {
    let rows = browse_rows(s, &b.query.text);
    let sel = if rows.is_empty() { usize::MAX } else { b.sel.min(rows.len() - 1) };
    let search = row()
        .h(bt::SEARCH_HEIGHT)
        .px(bt::SEARCH_PAD_X)
        .gap(bt::SEARCH_GAP)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.sep)
        .child(
            text_input(&b.query, font(bt::SEARCH_SIZE, 400))
                .key("browse-search")
                .label("Search for notes")
                .single_line()
                .grow(1.0)
                .color(p.text)
                .caret(p.text, p.selection)
                .placeholder("Search for notes…", p.text_3)
                .on_edit(|s: &mut NotesState| match &mut s.overlay {
                    Overlay::Browse(b) => &mut b.query,
                    _ => &mut s.edit,
                })
                .on_input_change(|s: &mut NotesState, _| {
                    if let Some(b) = browse_state(s) {
                        b.sel = 0;
                    }
                })
                .on_input_key(browse_key),
        );
    // The browse list keeps Chromium's classic 15 px scrollbar gutter on the right.
    let mut list = col().key("browse-list").pt(bt::LIST_PAD_TOP).pl(bt::LIST_PAD_X).pr(bt::LIST_PAD_X + 15.0).pb(bt::LIST_PAD_BOTTOM).w_full();
    if rows.is_empty() {
        list = list.child(
            el().py(bt::EMPTY_PAD_Y).px(bt::EMPTY_PAD_X).child(text("No matching notes.").font(font(bt::EMPTY_SIZE, 400)).color(p.text_2)),
        );
    }
    let mut last: Option<Section> = None;
    for (i, (section, id)) in rows.iter().enumerate() {
        if last != Some(*section) {
            last = Some(*section);
            list = list.child(
                el().pt(bt::SECTION_TITLE_PAD_TOP).px(10.0).pb(6.0).child(
                    text(section.title())
                        .font(font(app_core::tokens::launcher::list::SECTION_TITLE_SIZE, app_core::tokens::launcher::list::SECTION_TITLE_WEIGHT))
                        .color(p.text_2),
                ),
            );
        }
        list = list.child(browse_row(s, p, i, id, i == sel));
    }
    let width = bt::WIDTH.min(win[0] - 2.0 * bt::SIDE_MARGIN);
    let panel = col()
        .key("browse")
        .role("dialog")
        .label("Browse Notes")
        .w(width)
        .max_h(win[1] - bt::MAX_HEIGHT_INSET)
        .fill(p.panel)
        .radius(bt::RADIUS)
        .border(1.0, p.border)
        .box_shadow(shadow(bt::SHADOW[0]))
        .box_shadow(shadow(bt::SHADOW[1]))
        .clip_rounded(bt::RADIUS)
        .modal(true, close)
        .child(search)
        .child(col().key("browse-scroll").shrink().min_h(0.0).scroll(ScrollSpec::default()).child(list));
    backdrop(panel)
}

/// `.overlay-backdrop`: the window, content centred 44 from the top.
fn backdrop(child: El) -> El {
    col().key("overlay-backdrop").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).pt(bt::BACKDROP_PAD_TOP).items_center().child(child)
}

fn filtered_actions(s: &NotesState, query: &str) -> Vec<actions::ActionItem> {
    let q = query.trim().to_lowercase();
    actions::actions(s).into_iter().filter(|a| a.title.to_lowercase().contains(&q)).collect()
}

fn actions_state(s: &mut NotesState) -> Option<&mut ListState> {
    match &mut s.overlay {
        Overlay::Actions(a) => Some(a),
        _ => None,
    }
}

/// Runs an action from the panel: the panel closes first (ActionPanel.tsx `run`).
fn run_from_panel(s: &mut NotesState, act: actions::Act) {
    close(s);
    actions::run(s, act);
}

/// ActionPanel.tsx:24-50.
fn actions_key(s: &mut NotesState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let Overlay::Actions(st) = &s.overlay else { return false };
    let list = filtered_actions(s, &st.query.text);
    if ev.key == Key::Escape || is_combo(ev, "ctrl+k") {
        close(s);
        return true;
    }
    if matches!(ev.key, Key::Down | Key::Up) && ev.mods == Default::default() {
        let n = list.len();
        if let Some(a) = actions_state(s)
            && n > 0
        {
            let i = a.sel.min(n - 1);
            a.sel = if ev.key == Key::Down { (i + 1) % n } else { (i + n - 1) % n };
            tx.scroll_into_view(format!("ap-item-{}", a.sel));
        }
        return true;
    }
    if ev.key == Key::Enter && !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.shift {
        if let Some(a) = actions_state(s).map(|a| a.sel).and_then(|i| list.get(i.min(list.len().saturating_sub(1)))) {
            run_from_panel(s, a.act);
        }
        return true;
    }
    let all = actions::actions(s);
    if let Some(a) = all.iter().find(|a| a.shortcut.is_some_and(|k| is_combo(ev, k))) {
        run_from_panel(s, a.act);
        return true;
    }
    false
}

/// `.ap` at `right: 10px; bottom: 10px; max-height: calc(100% - 60px)` (notes.css `.notes-window .ap`).
pub(crate) fn actions_view(s: &NotesState, st: &ListState, p: &Palette, win: [f32; 2]) -> El {
    let list = filtered_actions(s, &st.query.text);
    let sel = if list.is_empty() { usize::MAX } else { st.sel.min(list.len() - 1) };
    // Chromium keeps a 10 px scrollbar gutter (`::-webkit-scrollbar { width: 10px }`) beside the list.
    let mut items = col().key("ap-list").padding(ap::LIST_PAD).pr(ap::LIST_PAD + 10.0).w_full();
    if list.is_empty() {
        items = items.child(el().py(ap::EMPTY_PAD_Y).px(ap::EMPTY_PAD_X).child(text("No matching actions").font(font(ap::EMPTY_SIZE, 400)).color(p.text_2)));
    }
    let no_query = st.query.text.is_empty();
    for (i, a) in list.iter().enumerate() {
        let act = a.act;
        let color = if a.destructive { p.red } else { p.text };
        let mut r = row()
            .key(format!("ap-item-{i}"))
            .role("menuitem")
            .label(a.title.clone())
            .h(ap::ITEM_HEIGHT)
            .pl(ap::ITEM_PAD_LEFT)
            .pr(ap::ITEM_PAD_RIGHT)
            .gap(ap::ITEM_GAP)
            .radius(ap::ITEM_RADIUS)
            .center_y()
            .w_full()
            .on_hover(move |s: &mut NotesState| {
                if let Some(st) = actions_state(s)
                    && st.sel != i
                {
                    st.sel = i;
                }
            })
            .on_press(move |s: &mut NotesState| run_from_panel(s, act))
            .child(text(a.title.clone()).font(font(ap::ITEM_SIZE, ap::ITEM_WEIGHT)).color(color).truncate())
            .child(spacer());
        if i == sel {
            r = r.fill(p.sel);
        }
        if i == 0 && no_query {
            r = r.child(shortcut(p, "enter"));
        } else if let Some(k) = a.shortcut {
            r = r.child(shortcut(p, k));
        }
        items = items.child(r);
    }
    let search = row().h(ap::SEARCH_HEIGHT).px(ap::SEARCH_PAD_X).center_y().border_sides([1.0, 0.0, 0.0, 0.0], p.sep).child(
        text_input(&st.query, font(ap::SEARCH_SIZE, 400))
            .key("ap-search")
            .label("Search for actions")
            .single_line()
            .grow(1.0)
            .color(p.text)
            .caret(p.text, p.selection)
            .placeholder("Search for actions…", p.text_3)
            .on_edit(|s: &mut NotesState| match &mut s.overlay {
                Overlay::Actions(a) => &mut a.query,
                _ => &mut s.edit,
            })
            .on_input_change(|s: &mut NotesState, _| {
                if let Some(a) = actions_state(s) {
                    a.sel = 0;
                }
            })
            .on_input_key(actions_key),
    );
    let max_h = (win[1] - bt::ACTION_PANEL_MAX_HEIGHT_INSET).max(120.0);
    let panel = col()
        .key("ap")
        .role("menu")
        .w(ap::WIDTH.min(win[0] - 20.0))
        .max_h(max_h)
        .fill(p.panel)
        .radius(app_core::tokens::RADIUS)
        .border(1.0, p.border)
        .box_shadow(shadow(ap::SHADOW_BIG))
        .box_shadow(shadow(ap::SHADOW_SMALL))
        .clip_rounded(app_core::tokens::RADIUS)
        .modal(true, close)
        .child(col().key("ap-scroll").shrink().min_h(0.0).scroll(ScrollSpec::default()).child(items))
        .child(search);
    el().key("ap-backdrop")
        .pin(None, None, Some(bt::ACTION_PANEL_RIGHT), Some(bt::ACTION_PANEL_BOTTOM))
        .child(panel)
}

/// NotesApp.tsx `LinkPrompt`.
pub(crate) fn link_view(s: &NotesState, e: &TextEdit, p: &Palette, win: [f32; 2]) -> El {
    let initial = !crate::suggest::link_at_caret(&s.edit).is_empty();
    let field = text_input(e, font(bt::LINK_INPUT_SIZE, 400))
        .key("link-input")
        .label("Link")
        .single_line()
        .grow(1.0)
        .color(p.text)
        .caret(p.text, p.selection)
        .placeholder("Paste or type a link…", p.text_3)
        .on_edit(|s: &mut NotesState| match &mut s.overlay {
            Overlay::Link(e) => e,
            _ => &mut s.edit,
        })
        .on_input_key(|s: &mut NotesState, ev: &KeyEvent, _tx: &mut Tx| {
            match ev.key {
                Key::Escape => close(s),
                Key::Enter => {
                    let raw = match &s.overlay {
                        Overlay::Link(e) => e.text.clone(),
                        _ => return false,
                    };
                    crate::suggest::apply_link(&mut s.edit, &raw);
                    s.touch_now();
                    close(s);
                }
                _ => return false,
            }
            true
        });
    let hint = if initial { "Enter to update · clear to remove" } else { "Enter to add" };
    let panel = row()
        .key("link-prompt")
        .w(bt::LINK_WIDTH.min(win[0] - 2.0 * bt::SIDE_MARGIN))
        .h(bt::LINK_HEIGHT)
        .px(bt::LINK_PAD_X)
        .gap(bt::LINK_GAP)
        .center_y()
        .fill(p.panel)
        .radius(bt::LINK_RADIUS)
        .border(1.0, p.border)
        .box_shadow(shadow(bt::SHADOW[0]))
        .box_shadow(shadow(bt::SHADOW[1]))
        .modal(true, close)
        .child(field)
        .child(text(hint).font(font(bt::LINK_HINT_SIZE, 400)).color(p.text_3));
    backdrop(panel)
}
