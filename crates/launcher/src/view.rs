//! The launcher window: card, search bar, body, footer and Action Panel (`Launcher.tsx`, `List.tsx`,
//! `ActionPanel.tsx`, `index.css`).

use std::time::Duration;

use app_core::tokens::launcher as tk;
use rune::{Cx, El, KeyEvent, ScrollSpec, Tx, col, el, icon, row, spacer, text, text_input};

use crate::data::ToastStyle;
use crate::detail::detail_pane;
use crate::form_view::form_body;
use crate::icons::MENU_GLYPH;
use crate::icons_data as ic;
use crate::model::*;
use crate::state::LauncherState;
use crate::theme::{Pal, row as row_font, ui};
use crate::ui::*;

type S = LauncherState;

/// Height of the body between the search bar and the footer: 474 - 2 (border) - 64 - 41.
const BODY_HEIGHT: f32 = tk::WINDOW_H - 2.0 * tk::BORDER - tk::searchbar::HEIGHT - tk::footer::HEIGHT;

impl LauncherState {
    /// Applies what a handler asked for: scroll a row into view, move focus, and wake for timers.
    /// Every handler ends with it. Changes land at once, as in the Electron app (no animation).
    pub(crate) fn finish(&mut self, tx: &mut Tx) {
        tx.instant();
        if let Some(k) = self.scroll_req.take() {
            tx.scroll_into_view(k);
        }
        if let Some(k) = self.focus_req.take() {
            tx.focus(k, false);
        }
        if let Some(ms) = self.next_wake_ms() {
            tx.wake_after(Duration::from_millis(ms.max(1) as u64));
        }
    }
}

/// `AppSpec::poll`: timers (toast expiry, the 70 ms file search debounce). Returns whether visible
/// state changed.
pub fn poll(s: &mut LauncherState, _now: f64, tx: &mut Tx) -> bool {
    let changed = s.tick();
    s.finish(tx);
    changed
}

/// `AppSpec::on_key`: keys nothing in the window took. Form views route Ctrl K, Esc and the action
/// shortcuts here when no field has focus (`Launcher.tsx:112-141`).
pub fn on_key(s: &mut LauncherState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let used = if s.panel_open() { s.on_panel_key(ev) } else { s.on_form_key(ev) };
    s.finish(tx);
    used
}

/// `fn view` of the launcher window: 798 x 522 with the 24 px shadow gutter around the 750 x 474 card.
pub fn view(s: &LauncherState, cx: &mut Cx<LauncherState>) -> El {
    if crate::chrome::supported(s.view()) {
        return crate::chrome::desktop_view(s, cx);
    }
    let dark = s.dark_override().unwrap_or_else(|| cx.system_dark());
    let p = Pal::new(dark);
    let model = s.list_model();
    let actions = s.current_actions();
    let pad = tk::PAD;
    let radius = if s.view() == ViewId::FocusStart { 12.0 } else { tk::RADIUS };
    let mut card = col()
        .key("launcher")
        .size(tk::WINDOW_W,tk::WINDOW_H)
        .absolute(pad, pad)
        .origin(0.0, 0.0).scale(s.window_scale)
        .radius(radius)
        .fill(p.bg)
        .border(tk::BORDER, p.border)
        .role("dialog")
        .label("Launcher");
    for sh in p.shadow {
        card = card.box_shadow(sh);
    }
    let mut inner = col().w_full().h_full().padding(tk::BORDER).clip_rounded(radius - tk::BORDER);
    inner = inner.child(search_bar(s, &p)).child(body(s, &p, &model)).child(footer(s, &p, &actions));
    if s.panel_open() {
        inner = inner.child(action_panel(s, &p, &actions));
    }
    el().key("window").w_full().h_full().child(card.child(inner))
}

// ------------------------------------------------------------------ search bar

fn search_bar(s: &S, p: &Pal) -> El {
    let view = s.view();
    let mut bar = row().key("searchbar").h(tk::searchbar::HEIGHT).pl(tk::searchbar::PAD_LEFT).pr(tk::searchbar::PAD_RIGHT).gap(tk::searchbar::GAP).center_y().border_sides([0.0, 0.0, 1.0, 0.0], p.sep).border_layout();
    if s.stack_len() > 1 {
        bar = bar.child(
            row()
                .key("back")
                .role("button")
                .label("Back")
                .w(tk::searchbar::BACK_SIZE)
                .h(tk::searchbar::BACK_SIZE)
                .radius(tk::searchbar::BACK_RADIUS)
                .fill(p.kbd)
                .border(1.0, p.kbd_border)
                .center()
                .press_scale(0.95)
                .on_press(|s: &mut S| s.pop())
                .child(icon(&ic::ARROW_LEFT, tk::searchbar::BACK_ICON).color(p.text)),
        );
    } else {
        bar = bar.child(row().w(tk::searchbar::LOGO_SLOT_W).center().child(raycast_logo(p, tk::searchbar::LOGO_SIZE)));
    }
    if view.is_form() {
        bar = bar.child(spacer());
    } else {
        let style = ui(tk::searchbar::INPUT_SIZE, tk::searchbar::INPUT_WEIGHT).tracking(tk::searchbar::INPUT_TRACKING_EM * tk::searchbar::INPUT_SIZE).lh(24.0);
        let input = text_input(&s.search, style)
            .key("search")
            .label(view.placeholder())
            .single_line()
            .grow(1.0)
            .color(p.text)
            .caret(s.caret_color(p.dark, p.text), crate::theme::hex(0xD72B16).alpha(0.45))
            .placeholder(view.placeholder(), p.placeholder)
            .pl(2.0)
            .mt(1.0)
            .on_edit(|s: &mut S| &mut s.search)
            .on_input_change(|s: &mut S, tx| {
                s.search_changed();
                s.finish(tx);
            })
            .on_input_key(|s: &mut S, ev, tx| {
                let used = s.on_search_key(ev);
                s.finish(tx);
                used
            });
        bar = bar.child(input);
    }
    if view == ViewId::Root {
        bar = bar.child(
            row()
                .key("search-hint")
                .role("button")
                .label("Search Files")
                .h(tk::searchbar::HINT_HEIGHT)
                .pl(tk::searchbar::HINT_PAD_LEFT)
                .pr(tk::searchbar::HINT_PAD_RIGHT)
                .radius(tk::searchbar::HINT_RADIUS)
                .gap(tk::searchbar::HINT_GAP)
                .center_y()
                .on_press(|s: &mut S| {
                    let q = s.query().to_string();
                    s.push(ViewId::Files, ViewParams::query(q));
                })
                .child(label("Search Files", ui(tk::searchbar::HINT_SIZE, tk::searchbar::HINT_WEIGHT), p.text_2))
                .child(keycap(p, "tab", 400)),
        );
    }
    bar
}

// ------------------------------------------------------------------ body

fn body(s: &S, p: &Pal, model: &ListModel) -> El {
    let view = s.view();
    let inner = if view.is_form() {
        form_body(s, p)
    } else if view == ViewId::Emoji {
        emoji_body(s, p)
    } else {
        list_body(s, p, model)
    };
    col().key("body").grow(1.0).min_h(0.0).child(inner)
}

fn list_body(s: &S, p: &Pal, model: &ListModel) -> El {
    let n = model.len();
    let index = if n == 0 { None } else { Some(s.selected_index().min(n - 1)) };
    let list = list_pane(s, p, model, index, model.split);
    if !model.split {
        return list.grow(1.0);
    }
    let selected = index.and_then(|i| model.flat().get(i).map(|it| (*it).clone()));
    row().key("split").grow(1.0).min_h(0.0).child(list.w_frac(tk::detail::LIST_FRACTION)).child(detail_pane(s, p, selected.as_ref()))
}

fn list_pane(s: &S, p: &Pal, model: &ListModel, selected: Option<usize>, split: bool) -> El {
    if model.is_empty() {
        let pane = col().key("list").h_full().min_h(0.0).pl(tk::list::PAD_X).pr(tk::list::PAD_X).pt(tk::list::PAD_TOP).pb(tk::list::PAD_BOTTOM);
        return match &model.empty {
            Some(e) => pane.child(empty_state(p, e)),
            None => pane,
        };
    }
    // Chrome's 10 px scrollbar takes layout width once the list overflows (`::-webkit-scrollbar`).
    let rows_h: f32 = model
        .sections
        .iter()
        .enumerate()
        .map(|(i, sec)| {
            let title = if sec.title.is_some() { 32.0 } else { 0.0 };
            let gap = if i > 0 { tk::list::SECTION_GAP } else { 0.0 };
            let items: f32 = sec.items.iter().map(|it| if it.custom.is_some() { app_core::tokens::launcher::calc::HEIGHT + 2.0 } else { tk::list::ITEM_HEIGHT }).sum();
            gap + title + items
        })
        .sum::<f32>()
        + tk::list::PAD_TOP
        + tk::list::PAD_BOTTOM;
    let gutter = if rows_h > BODY_HEIGHT { tk::list::SCROLLBAR_W } else { 0.0 };
    let mut content = col().pl(tk::list::PAD_X).pr(tk::list::PAD_X + gutter).pt(tk::list::PAD_TOP).pb(tk::list::PAD_BOTTOM);
    let mut i = 0usize;
    for (si, sec) in model.sections.iter().enumerate() {
        let mut block = col();
        if si > 0 {
            block = block.mt(tk::list::SECTION_GAP);
        }
        if let Some(t) = &sec.title {
            block = block.child(
                row()
                    .pt(tk::list::SECTION_TITLE_PAD_TOP)
                    .px(tk::list::SECTION_TITLE_PAD_X)
                    .pb(tk::list::SECTION_TITLE_PAD_BOTTOM)
                    .child(label(t.clone(), ui(tk::list::SECTION_TITLE_SIZE, tk::list::SECTION_TITLE_WEIGHT).lh(15.0), p.text_2)),
            );
        }
        for item in &sec.items {
            block = block.child(item_row(s, p, item, i, selected == Some(i), split));
            i += 1;
        }
        content = content.child(block);
    }
    col().key("list").h_full().min_h(0.0).scroll(ScrollSpec::default()).child(content)
}

/// `.empty-icon` is a block holding an inline 28 px svg, so its line box is taller than the svg: 32 px.
const EMPTY_ICON_BOX: f32 = 32.0;

/// `<Empty icon title>`.
fn empty_state(p: &Pal, e: &EmptyState) -> El {
    use app_core::tokens::launcher::empty as t;
    let mut c = col().key("empty").grow(1.0).center().gap(t::GAP).padding(t::PAD).child(row().h(EMPTY_ICON_BOX).child(icon(e.icon, 28.0).color(p.text_3))).child(label(e.title.clone(), ui(t::TITLE_SIZE, t::TITLE_WEIGHT), p.text));
    if let Some(txt) = e.text.as_ref().filter(|x| !x.is_empty()) {
        c = c.child(
            text(txt.clone())
                .font(ui(t::TEXT_SIZE, 400).lh(t::TEXT_SIZE * t::TEXT_LINE_HEIGHT))
                .color(p.text_2)
                .wrap()
                .align(rune::Align::Center)
                .max_w(t::TEXT_MAX_WIDTH)
                .mt(-1.0),
        );
    }
    c
}

pub(crate) fn row_icon(s: &S, p: &Pal, icon_kind: &RowIcon) -> El {
    match icon_kind {
        RowIcon::Tile(g, c) => tile(g, *c, tk::tile::SIZE),
        RowIcon::NotesImage => image_tile(&s.brand.notes, tk::tile::SIZE, true),
        RowIcon::FocusImage => image_tile(&s.brand.focus, tk::tile::SIZE, false),
        RowIcon::SpeedrunImage => image_tile(&s.brand.speedrun, tk::tile::SIZE, false),
        RowIcon::SpotifyImage => image_tile(&s.brand.spotify, tk::tile::SIZE, false),
        RowIcon::SpotifyCover { url, circular } => match s.spotify_covers.get(url) {
            Some(px) => el()
                .size(tk::tile::SIZE, tk::tile::SIZE)
                .clip_rounded(if *circular { tk::tile::SIZE * 0.5 } else { 4.0 })
                .child(el().size(tk::tile::SIZE, tk::tile::SIZE).pixels_fit(px, rune::image::SurfaceFit::Fill)),
            None => image_tile(&s.brand.spotify, tk::tile::SIZE, false),
        },
        RowIcon::App { index, letter, running } => {
            let inner = match index.and_then(|i| s.app_px.get(i)).and_then(|x| x.as_ref()) {
                Some(px) => pixels_icon(px, tk::list::ICON_SIZE),
                None => letter_tile(*letter),
            };
            let mut slot = el().size(tk::list::ICON_SIZE, tk::list::ICON_SIZE).child(inner);
            if *running {
                slot = slot.child(
                    el().absolute(
                        (tk::list::ICON_SIZE - tk::list::RUNNING_BAR_W) / 2.0,
                        tk::list::ICON_SIZE + tk::list::RUNNING_BAR_OFFSET - tk::list::RUNNING_BAR_H,
                    )
                    .size(tk::list::RUNNING_BAR_W, tk::list::RUNNING_BAR_H)
                    .radius(tk::list::RUNNING_BAR_RADIUS)
                    .fill(p.text_2),
                );
            }
            slot
        }
        RowIcon::File { index } => match s.file_px.get(*index).and_then(|x| x.as_ref()) {
            Some(px) => pixels_icon(px, tk::list::ICON_SIZE),
            None => tile(&ic::MAGNIFYING_GLASS, app_core::tokens::Rgba::hex(0x3e8bff), tk::tile::SIZE),
        },
        RowIcon::Muted(g, size) => el().size(tk::list::ICON_SIZE, tk::list::ICON_SIZE).center().child(icon(g, *size).color(p.text_2)),
        RowIcon::Window(layout) => window_icon(p, layout),
    }
}

fn item_row(s: &S, p: &Pal, item: &Item, idx: usize, selected: bool, split: bool) -> El {
    let fill = if selected { p.sel } else { rune::Color::TRANSPARENT };
    let base = row().key(format!("row-{idx}")).fill(fill).radius(tk::list::ITEM_RADIUS).role("option").label(item.title.clone()).on_hover(move |s: &mut S| s.hover(idx)).on_press_tx(move |s: &mut S, tx| {
        s.click_row(idx);
        s.finish(tx);
    });
    if let Some(Custom::Calc { expression, value }) = &item.custom {
        return base.border(1.0, p.sep).border_layout().child(calc_card(p, expression, value));
    }
    let font = |w: u16| row_font(tk::list::ITEM_SIZE, w);
    let mut r = base.h(tk::list::ITEM_HEIGHT).px(tk::list::ITEM_PAD_X).gap(tk::list::ITEM_GAP).center_y();
    if let Some(i) = &item.icon {
        r = r.child(row_icon(s, p, i));
    }
    let title = ellipsis(item.title.clone(), font(tk::list::ITEM_WEIGHT), p.text);
    r = r.child(if split { title.grow(1.0) } else { title.max_w(tk::list::TITLE_MAX_FRACTION * 712.0) });
    if !split {
        match &item.subtitle {
            Some(sub) => r = r.child(ellipsis(sub.clone(), font(tk::list::ITEM_WEIGHT), p.text_2).grow(1.0)),
            None => r = r.child(spacer()),
        }
    }
    match &item.accessory {
        Accessory::None => {}
        Accessory::Text(t) => r = r.child(row().pl(tk::list::ACCESSORY_PAD_LEFT).child(label(t.clone(), font(tk::list::ITEM_WEIGHT), p.text_2))),
        Accessory::Tab => r = r.child(row().pl(tk::list::ACCESSORY_PAD_LEFT).child(keycap(p, "tab", tk::keycap::WEIGHT))),
    }
    r
}

/// The calculator card (`.calc`): expression, an arrow, result.
fn calc_card(p: &Pal, expression: &str, value: &str) -> El {
    use app_core::tokens::launcher::calc as t;
    let side = |v: &str, name: &str| {
        col()
            .grow(1.0)
            .min_w(0.0)
            .center()
            .gap(t::SIDE_GAP)
            .child(
                row().px(t::VALUE_PAD_X).max_w(300.0).child(ellipsis(v.to_string(), ui(t::VALUE_SIZE, t::VALUE_WEIGHT).tracking(-0.57), p.text)),
            )
            .child(row().px(t::LABEL_PAD_X).py(t::LABEL_PAD_Y).radius(t::LABEL_RADIUS).fill(p.kbd).child(label(name, ui(t::LABEL_SIZE, 400).lh(14.5), p.text_2)))
    };
    row()
        .w_full()
        .h(t::HEIGHT)
        .center_y()
        .child(side(expression, "Expression"))
        .child(el().w(t::ARROW_COL_W).center().child(icon(&ic::ARROW_RIGHT, 18.0).color(p.text_3)))
        .child(side(value, "Result"))
}

// ------------------------------------------------------------------ emoji

fn emoji_body(s: &S, p: &Pal) -> El {
    use app_core::tokens::launcher::emoji_grid as g;
    let results = s.emoji_results();
    if results.is_empty() {
        return empty_state(p, &EmptyState { icon: &ic::EMOJI, title: "No emoji found".into(), text: Some("Try \u{201c}party\u{201d}, \u{201c}ship\u{201d} or \u{201c}arrow\u{201d}.".into()) });
    }
    let index = s.selected_index().min(results.len() - 1);
    let mut grid = col().gap(g::GAP);
    for (r, chunk) in results.chunks(g::COLUMNS).enumerate() {
        let mut line = row().gap(g::GAP);
        for (c, e) in chunk.iter().enumerate() {
            let i = r * g::COLUMNS + c;
            let on = i == index;
            line = line.child(
                row()
                    .key(format!("cell-{i}"))
                    .grow(1.0)
                    .w(0.0)
                    .h(g::CELL_HEIGHT)
                    .radius(g::CELL_RADIUS)
                    .fill(if on { p.sel } else { p.card })
                    .border(g::CELL_BORDER, if on { p.border } else { rune::Color::TRANSPARENT })
                    .center()
                    .role("option")
                    .label(e.name)
                    .on_hover(move |s: &mut S| s.hover(i))
                    .on_press_tx(move |s: &mut S, tx| {
                        s.click_emoji(i);
                        s.finish(tx);
                    })
                    .child(text(e.ch).font(ui(g::CELL_FONT_SIZE, 400).lh(36.0)).mt(6.0)),
            );
        }
        // Short last row: pad with empty cells so the columns stay equal.
        for _ in chunk.len()..g::COLUMNS {
            line = line.child(el().grow(1.0).w(0.0));
        }
        grid = grid.child(line);
    }
    let title = results.get(index).map(|e| e.name).unwrap_or("");
    let rows = results.len().div_ceil(g::COLUMNS) as f32;
    let grid_h = rows * g::CELL_HEIGHT + (rows - 1.0) * g::GAP;
    let overflow = grid_h + 32.0 + g::PAD_BOTTOM > BODY_HEIGHT;
    let gutter = if overflow { tk::list::SCROLLBAR_W } else { 0.0 };
    col().key("list").h_full().min_h(0.0).scroll(ScrollSpec::default()).child(
        col()
            .pl(g::PAD_X)
            .pr(g::PAD_X + gutter)
            .pb(g::PAD_BOTTOM)
            .child(row().pt(tk::list::SECTION_TITLE_PAD_TOP).px(tk::list::SECTION_TITLE_PAD_X).pb(tk::list::SECTION_TITLE_PAD_BOTTOM).child(label(title, ui(tk::list::SECTION_TITLE_SIZE, tk::list::SECTION_TITLE_WEIGHT).lh(15.0), p.text_2)))
            .child(grid),
    )
}

// ------------------------------------------------------------------ footer

fn footer(s: &S, p: &Pal, actions: &[Action]) -> El {
    use app_core::tokens::launcher::footer as f;
    let view = s.view();
    let left_style = ui(f::LEFT_SIZE, f::LEFT_WEIGHT);
    let left = if let Some(t) = s.toast_ref() {
        row().key("toast").role("status").label(t.text.clone()).gap(f::TOAST_GAP).center_y().min_w(0.0).child(
            el().size(f::TOAST_DOT, f::TOAST_DOT).radius(f::TOAST_DOT / 2.0).fill(if t.style == ToastStyle::Failure { p.red } else { p.green }),
        )
        .child(ellipsis(t.text.clone(), left_style, p.text))
    } else if view == ViewId::Root {
        row()
            .key("footer-menu")
            .role("button")
            .label("Actions")
            .w(f::MENU_SIZE)
            .h(f::MENU_SIZE)
            .ml(f::MENU_MARGIN_LEFT)
            .radius(f::MENU_RADIUS)
            .center()
            .hover_fill(p.sel)
            .on_press(|s: &mut S| s.toggle_panel())
            .child(icon(&MENU_GLYPH, f::MENU_GLYPH).color(p.text_2))
    } else {
        let tile_el = match view {
            ViewId::Notes => image_tile(&s.brand.notes, tk::tile::FOOTER_SIZE, true),
            ViewId::FocusStart | ViewId::FocusEdit | ViewId::FocusPause | ViewId::FocusCategories | ViewId::FocusCategory => image_tile(&s.brand.focus, tk::tile::FOOTER_SIZE, false),
            ViewId::Clipboard => tile(&ic::COPY_CLIPBOARD, app_core::tokens::ACCENT, tk::tile::FOOTER_SIZE),
            ViewId::Emoji => tile(&ic::EMOJI, app_core::tokens::Rgba::hex(0xf5b942), tk::tile::FOOTER_SIZE),
            ViewId::Files => tile(&ic::MAGNIFYING_GLASS, app_core::tokens::Rgba::hex(0x3e8bff), tk::tile::FOOTER_SIZE),
            ViewId::SpotifyNowPlaying
            | ViewId::SpotifySearch
            | ViewId::SpotifyLibrary
            | ViewId::SpotifyQueue
            | ViewId::SpotifyDevices
            | ViewId::SpotifyConnect => image_tile(&s.brand.spotify, tk::tile::FOOTER_SIZE, false),
            ViewId::Root => tile(&ic::MAGNIFYING_GLASS, app_core::tokens::ACCENT, tk::tile::FOOTER_SIZE),
        };
        row().gap(f::LEFT_GAP).center_y().min_w(0.0).child(tile_el).child(ellipsis(view.title(), left_style, p.text_2))
    };
    let btn_style = ui(f::BTN_SIZE, f::BTN_WEIGHT);
    let mut right = row().gap(f::RIGHT_GAP).center_y();
    let primary = actions.first();
    if let Some(a) = primary {
        let speedrun = view == ViewId::FocusStart && s.focus_form.speedrun;
        let combo = if a.shortcut == Some("ctrl+enter") { "ctrl+enter" } else { "enter" };
        let a2 = a.clone();
        let mut button = footer_btn(p, "footer-primary", false);
        let mut title = label(a.title.clone(), btn_style, if speedrun { p.red } else { p.text }).mt(1.0);
        if speedrun {
            button = crate::form_view::speedrun_shimmer(button, s, p, "start-button", f::BTN_RADIUS);
            title = row().gap(4.0).center_y()
                .child(icon(&crate::form_view::SPEEDRUN_LIGHTNING, 14.0).color(p.red))
                .child(title);
        }
        right = right.child(
            button
                .on_press_tx(move |s: &mut S, tx| {
                    s.run(&a2);
                    s.finish(tx);
                })
                .child(title)
                .child(shortcut(p, combo, f::SHORTCUT_GAP, f::KEY_WEIGHT)),
        );
        right = right.child(el().w(f::SEP_W).h(f::SEP_HEIGHT).mx(f::SEP_MARGIN_X).fill(p.footer_sep));
    }
    let actions_btn = footer_btn(p, "footer-actions", primary.is_none())
        .child(label("Actions", btn_style, p.text_2).mt(1.0))
        .child(shortcut(p, "ctrl+k", f::SHORTCUT_GAP, f::KEY_WEIGHT));
    right = right.child(if primary.is_some() {
        actions_btn.on_press_tx(|s: &mut S, tx| {
            s.toggle_panel();
            s.finish(tx);
        })
    } else {
        actions_btn
    });
    row()
        .key("footer")
        .h(f::HEIGHT)
        .pl(f::PAD_LEFT)
        .pr(f::PAD_RIGHT)
        .justify_between()
        .center_y()
        .fill(p.footer)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.sep)
        .border_layout()
        .child(left)
        .child(right)
}

fn footer_btn(p: &Pal, key: &'static str, disabled: bool) -> El {
    use app_core::tokens::launcher::footer as f;
    let b = row().key(key).role("button").h(f::BTN_HEIGHT).pl(f::BTN_PAD_LEFT).pr(f::BTN_PAD_RIGHT).radius(f::BTN_RADIUS).gap(f::BTN_GAP).center_y();
    if disabled { b.disabled(true) } else { b.hover_fill(p.sel) }
}

// ------------------------------------------------------------------ action panel

fn action_panel(s: &S, p: &Pal, _actions: &[Action]) -> El {
    use app_core::tokens::launcher::action_panel as ap;
    let filtered = s.panel_actions();
    let index = s.panel_index();
    let mut list = col().key("ap-list").padding(ap::LIST_PAD).min_h(0.0);
    if filtered.is_empty() {
        list = list.child(row().py(ap::EMPTY_PAD_Y).px(ap::EMPTY_PAD_X).child(label("No matching actions", ui(ap::EMPTY_SIZE, 400), p.text_2)));
    }
    let query_empty = s.panel_query.text.is_empty();
    for (i, a) in filtered.iter().enumerate() {
        let a2 = a.clone();
        let mut r = row()
            .key(format!("ap-{i}"))
            .role("menuitem")
            .label(a.title.clone())
            .h(ap::ITEM_HEIGHT)
            .pl(ap::ITEM_PAD_LEFT)
            .pr(ap::ITEM_PAD_RIGHT)
            .gap(ap::ITEM_GAP)
            .radius(ap::ITEM_RADIUS)
            .center_y()
            .fill(if index == Some(i) { p.sel } else { rune::Color::TRANSPARENT })
            .on_hover(move |s: &mut S| s.panel_hover(i))
            .on_press_tx(move |s: &mut S, tx| {
                s.panel_run(&a2);
                s.finish(tx);
            })
            .child(ellipsis(a.title.clone(), ui(ap::ITEM_SIZE, ap::ITEM_WEIGHT), if a.destructive { p.red } else { p.text }).grow(1.0));
        if i == 0 && query_empty {
            r = r.child(shortcut(p, "enter", tk::keycap::GAP, tk::keycap::WEIGHT));
        } else if let Some(sc) = a.shortcut {
            r = r.child(shortcut(p, sc, tk::keycap::GAP, tk::keycap::WEIGHT));
        }
        list = list.child(r);
    }
    let input = text_input(&s.panel_query, ui(ap::SEARCH_SIZE, 400))
        .key("ap-search")
        .label("Search for actions\u{2026}")
        .single_line()
        .grow(1.0)
        .color(p.text)
        .caret(p.text, crate::theme::hex(0xD72B16).alpha(0.45))
        .placeholder("Search for actions\u{2026}", p.text_3)
        .on_edit(|s: &mut S| &mut s.panel_query)
        .on_input_change(|s: &mut S, tx| {
            s.panel_filter_changed();
            s.finish(tx);
        })
        .on_input_key(|s: &mut S, ev, tx| {
            let used = s.on_panel_key(ev);
            s.finish(tx);
            used
        });
    let panel = col()
        .key("ap")
        .role("menu")
        .pin(None, None, Some(ap::RIGHT + tk::BORDER), Some(ap::BOTTOM + tk::BORDER))
        .w(ap::WIDTH)
        .max_h(ap::MAX_HEIGHT)
        .radius(tk::RADIUS)
        .fill(p.panel)
        .border(1.0, p.border)
        .border_layout()
        .box_shadow(crate::theme::shadow(&ap::SHADOW_BIG))
        .box_shadow(crate::theme::shadow(&ap::SHADOW_SMALL))
        .on_press(|_: &mut S| {})
        .child(
            // The clip sits on an inner box so it does not cut off the panel's shadow.
            col()
                .w_full()
                .min_h(0.0)
                .shrink()
                .clip_rounded(tk::RADIUS - 1.0)
                .child(col().min_h(0.0).shrink().scroll(ScrollSpec::default()).child(list))
                .child(row().h(ap::SEARCH_HEIGHT).px(ap::SEARCH_PAD_X).center_y().border_sides([1.0, 0.0, 0.0, 0.0], p.sep).border_layout().child(input)),
        );
    el().key("ap-backdrop").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).on_press(|s: &mut S| s.set_panel_open(false)).child(panel)
}
