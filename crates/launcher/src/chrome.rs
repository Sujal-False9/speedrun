//! Raycast for Windows, measured in the editable comparison frames (37:638, 37:658,
//! 37:1620, 37:952, 37:1047). The same tree renders in the desktop host and 1x preview.
use crate::icons::{MENU_GLYPH, RETURN_GLYPH};
use crate::icons_data as ic;
use crate::theme::{Pal, hex, ui};
use crate::ui::{ellipsis, key_label, label, raycast_logo, tile};
use crate::{Action, LauncherState as S, ViewId, ViewParams};
use app_core::tokens::launcher as tk;
use rune::{Cx, El, col, el, icon, row, text_input};

pub const DESIGN_SIZE: (f32, f32) = (1266., 802.);
pub(crate) const COMPACT_SCALE: f32 = tk::WINDOW_H / DESIGN_SIZE.1;
const HEADER: f32 = 111.;
const FOOTER: f32 = 71.;
const RADIUS: f32 = 12.;
const CONTROL: f32 = 8.;

pub(crate) fn supported(v: ViewId) -> bool {
    matches!(
        v,
        ViewId::Root
            | ViewId::Files
            | ViewId::Clipboard
            | ViewId::Emoji
            | ViewId::SpotifyNowPlaying
            | ViewId::SpotifySearch
            | ViewId::SpotifyLibrary
            | ViewId::SpotifyQueue
            | ViewId::SpotifyDevices
            | ViewId::SpotifyConnect
    )
}

pub(crate) fn shortcut(p: &Pal, combo: &str) -> El {
    let mut keys = row().gap(4.).center_y();
    for k in combo.split('+') {
        let glyph = k == "enter";
        let width = match k {
            "ctrl" => 42.,
            "shift" => 54.,
            "tab" => 53.,
            "alt" | "escape" => 40.,
            "space" => 64.,
            _ => 30.,
        };
        let child = if glyph {
            icon(&RETURN_GLYPH, 16.).color(p.keycap_text)
        } else {
            label(key_label(k), ui(16., 600).lh(20.), p.keycap_text)
        };
        keys = keys.child(
            row()
                .size(width, 30.)
                .radius(CONTROL)
                .border(2., p.keycap_border)
                .center()
                .child(child),
        );
    }
    keys
}

fn filters(v: ViewId) -> &'static [&'static str] {
    match v {
        ViewId::Files => &["Any", "Files", "Folders"],
        ViewId::Clipboard => &["All Types", "Text", "Links", "Code"],
        ViewId::Emoji => &["All", "Emoji", "Symbols"],
        ViewId::SpotifySearch => &["All", "Artists", "Songs", "Albums", "Playlists"],
        _ => &[],
    }
}
fn filter_menu(s: &S, p: &Pal) -> El {
    let mut menu = col()
        .pin(None, Some(90.), Some(28.), None)
        .w(331.)
        .padding(8.)
        .radius(CONTROL)
        .fill(p.panel)
        .border(2., p.border);
    for (i, name) in filters(s.view()).iter().enumerate() {
        let mut choice = row()
            .key(format!("type-{i}"))
            .h(48.)
            .center_y()
            .px(12.)
            .radius(CONTROL)
            .role("button")
            .label(*name)
            .hover_fill(p.sel)
            .child(label(*name, ui(22., 500), p.text))
            .on_press_tx(move |s: &mut S, tx| {
                s.type_filter = i;
                s.filter_open = false;
                s.select(0);
                tx.focus("search", false);
                s.finish(tx);
            });
        if s.type_filter == i {
            choice = choice.fill(p.sel)
        }
        menu = menu.child(choice)
    }
    menu
}

fn search(s: &S, p: &Pal, rest: bool) -> El {
    let root = s.view() == ViewId::Root;
    let mut bar = row()
        .key("searchbar")
        .h(HEADER)
        .w_full()
        .px(28.)
        .gap(20.)
        .center_y();
    if !rest {
        bar = bar.border_sides([0., 0., 2., 0.], p.sep).border_layout()
    }
    let lead = if root {
        row().size(39., 39.).center().child(raycast_logo(p, 39.))
    } else {
        row()
            .key("back")
            .role("button")
            .label("Back")
            .size(37., 37.)
            .radius(CONTROL)
            .fill(p.kbd)
            .hover_fill(p.sel)
            .center()
            .child(icon(&ic::ARROW_LEFT, 23.).color(p.text))
            .on_press_tx(|s: &mut S, tx| {
                s.pop();
                s.finish(tx)
            })
    };
    let placeholder = s.view().placeholder();
    let input = text_input(
        &s.search,
        ui(if root { 31. } else { 30. }, 400).lh(38.).tracking(-0.6),
    )
    .key("search")
    .label(placeholder)
    .single_line()
    .grow(1.)
    .min_w(0.)
    .color(p.text)
    .placeholder(placeholder, p.placeholder)
    .caret(s.caret_color(p.dark, p.text), p.accent.alpha(0.45))
    .on_edit(|s: &mut S| &mut s.search)
    .on_input_change(|s: &mut S, tx| {
        s.search_changed();
        s.finish(tx)
    })
    .on_input_key(|s: &mut S, ev, tx| {
        let used = s.on_search_key(ev);
        s.finish(tx);
        used
    });
    let trailing = if root {
        // Tab is Rune's existing file search command.
        row()
            .key("search-hint")
            .role("button")
            .label("Search Files")
            .h(54.)
            .gap(16.)
            .center_y()
            .child(label("Search Files", ui(21., 500), p.text_2))
            .child(shortcut(p, "tab"))
            .on_press_tx(|s: &mut S, tx| {
                let q = s.query().to_owned();
                s.push(ViewId::Files, ViewParams::query(q));
                s.finish(tx)
            })
    } else {
        let names = filters(s.view());
        if names.is_empty() {
            el()
        } else {
            let name = names.get(s.type_filter).copied().unwrap_or(names[0]);
            row()
                .key("type-filter")
                .role("button")
                .label(name)
                .size(331., 54.)
                .radius(CONTROL)
                .px(20.)
                .gap(12.)
                .center_y()
                .border(2., p.border)
                .hover_fill(p.sel)
                .child(label(name, ui(22., 500), p.text).grow(1.))
                .child(icon(&ic::CHEVRON_DOWN, 16.).color(p.text))
                .on_press_tx(|s: &mut S, tx| {
                    s.filter_open = !s.filter_open;
                    tx.focus("search", false)
                })
        }
    };
    bar.child(lead).child(input).child(trailing)
}

fn footer(s: &S, p: &Pal, actions: &[Action]) -> El {
    let left = if let Some(t) = s.toast_ref() {
        ellipsis(t.text.clone(), ui(20., 500), p.text)
    } else if s.view() == ViewId::Root {
        row()
            .key("footer-menu")
            .role("button")
            .label("Actions")
            .size(32., 32.)
            .radius(CONTROL)
            .center()
            .hover_fill(p.sel)
            .child(icon(&MENU_GLYPH, 20.).color(p.text_2))
            .on_press_tx(|s: &mut S, tx| {
                s.toggle_panel();
                s.finish(tx)
            })
    } else {
        let is_spotify = matches!(
            s.view(),
            ViewId::SpotifyNowPlaying
                | ViewId::SpotifySearch
                | ViewId::SpotifyLibrary
                | ViewId::SpotifyQueue
                | ViewId::SpotifyDevices
                | ViewId::SpotifyConnect
        );
        let footer_icon = if is_spotify {
            crate::ui::image_tile(&s.brand.spotify, 32., false)
        } else {
            let (glyph, tint) = match s.view() {
                ViewId::Files => (&ic::MAGNIFYING_GLASS, 0x438aff),
                ViewId::Emoji => (&ic::EMOJI, 0xe5aa38),
                _ => (&ic::COPY_CLIPBOARD, 0xf39341),
            };
            el().size(32., 32.)
                .center()
                .child(tile(glyph, app_core::tokens::Rgba::hex(tint), 22.).scale(32. / 22.))
        };
        let mut title = s.view().title().to_owned();
        if s.view() == ViewId::Emoji
            && let Some(e) = s.emoji_results().get(s.selected_index())
        {
            title.push_str(" – ");
            title.push_str(e.name);
        }
        row()
            .gap(12.)
            .center_y()
            .min_w(0.)
            .child(footer_icon)
            .child(ellipsis(title, ui(20., 400), p.text_2).min_w(0.))
    };
    let control = |key: &'static str| {
        row()
            .key(key)
            .role("button")
            .h(48.)
            .center_y()
            .gap(16.)
            .radius(CONTROL)
            .hover_fill(p.sel)
    };
    let mut right = row().center_y().gap(20.);
    if let Some(a) = actions.first() {
        let primary = a.clone();
        let title = if s.view() == ViewId::Clipboard && a.title.starts_with("Paste to ") {
            "Paste"
        } else {
            &a.title
        };
        let combo = if a.shortcut == Some("ctrl+enter") {
            "ctrl+enter"
        } else {
            "enter"
        };
        right = right
            .child(
                control("footer-primary")
                    .label(a.title.clone())
                    .child(ellipsis(title, ui(20., 400), p.text).max_w(450.))
                    .child(shortcut(p, combo))
                    .on_press_tx(move |s: &mut S, tx| {
                        s.run(&primary);
                        s.finish(tx)
                    }),
            )
            .child(el().size(2., 24.).fill(p.footer_sep));
    }
    right = right.child(
        control("footer-actions")
            .label("Actions")
            .disabled(actions.is_empty())
            .child(label("Actions", ui(20., 400), p.text_2))
            .child(shortcut(p, "ctrl+k"))
            .on_press_tx(|s: &mut S, tx| {
                s.toggle_panel();
                s.finish(tx)
            }),
    );
    row()
        .key("footer")
        .h(FOOTER)
        .w_full()
        .pl(20.)
        .pr(24.)
        .center_y()
        .gap(20.)
        .border_sides([2., 0., 0., 0.], p.sep)
        .border_layout()
        .child(row().grow(1.).min_w(0.).center_y().child(left))
        .child(right)
}

fn render(s: &S, cx: &mut Cx<S>, desktop: bool) -> El {
    let mut p = Pal::new(s.dark_override().unwrap_or_else(|| cx.system_dark()));
    if p.dark {
        p.bg = hex(0x191919);
        p.sel = hex(0x303030);
        p.text_2 = hex(0xacacac);
        p.sep = hex(0x313131)
    }
    let rest = s.resting();
    let (w, h) = DESIGN_SIZE;
    let scale = if desktop { COMPACT_SCALE * s.window_scale } else { 1. };
    let pad = if desktop { tk::PAD } else { 0. };
    let left = if desktop { pad + (tk::WINDOW_W * s.window_scale - w * scale) * 0.5 } else { 0. };
    let mut card = col()
        .key("launcher")
        .role("dialog")
        .label("Launcher")
        .absolute(left, pad)
        .size(w, if rest { HEADER } else { h })
        .origin(0., 0.)
        .scale(scale)
        .fill(p.bg)
        .radius(RADIUS);
    if desktop {
        for sh in p.shadow {
            card = card.box_shadow(sh)
        }
    }
    let mut inner = col()
        .w_full()
        .h_full()
        .clip_rounded(RADIUS)
        .child(search(s, &p, rest));
    if !rest {
        let actions = s.current_actions();
        let body = if s.view() == ViewId::Emoji {
            crate::results::emoji_body(s, &p)
        } else {
            crate::results::list_body(s, &p, &s.list_model())
        };
        inner = inner
            .child(
                col()
                    .key("body")
                    .w_full()
                    .h(h - HEADER - FOOTER)
                    .child(body),
            )
            .child(footer(s, &p, &actions));
        if s.panel_open() {
            inner = inner.child(crate::panel::action_panel(s, &p, &actions))
        } else if s.filter_open {
            inner = inner
                .child(
                    el().pin(Some(0.), Some(0.), Some(0.), Some(0.))
                        .on_press(|s: &mut S| s.filter_open = false),
                )
                .child(filter_menu(s, &p));
        }
    }
    el().key("window").w_full().h_full().child(
        card.child(inner).child(
            el().pin(Some(0.), Some(0.), Some(0.), Some(0.))
                .radius(RADIUS)
                .border(2., p.border),
        ),
    )
}
pub(crate) fn desktop_view(s: &S, cx: &mut Cx<S>) -> El {
    render(s, cx, true)
}
pub fn design_view(s: &S, cx: &mut Cx<S>) -> El {
    if supported(s.view()) {
        render(s, cx, false)
    } else {
        crate::view::view(s, cx)
    }
}
