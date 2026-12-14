//! Windows launcher action menu, in the coordinate space of Figma 37:1691 and 37:2021.

use app_core::tokens::launcher::action_panel::{SHADOW_BIG, SHADOW_SMALL};
use rune::{Color, El, Icon, ScrollSpec, col, el, icon, row, text_input};

use crate::chrome::shortcut;
use crate::icons_data as ic;
use crate::theme::{Pal, hex, shadow, ui};
use crate::ui::ellipsis;
use crate::{Action, Effect, LauncherAction, LauncherState, ViewId};

const WIDTH: f32 = 592.0;
const RIGHT: f32 = 14.0;
const BOTTOM: f32 = 85.0;
const RADIUS: f32 = 8.0;
const ROW_HEIGHT: f32 = 54.0;
const ROW_WIDTH: f32 = 564.0;
const ROW_PAD: f32 = 16.0;
const GLYPH: f32 = 28.0;
const FILTER_HEIGHT: f32 = 67.0;
const GROUP_GAP: f32 = 28.0;
const VISIBLE_ROWS: usize = 6;

fn glyph(action: &Action) -> &'static Icon {
    if action.destructive {
        return &ic::TRASH;
    }
    // An action can start with tracking or confirmation before its actual command.
    for effect in &action.effects {
        match effect {
            Effect::ToggleFavorite(_) | Effect::MoveFavorite(..) => return &ic::STAR,
            Effect::Push(ViewId::Emoji, _) => return &ic::EMOJI,
            Effect::Push(ViewId::Files, _) => return &ic::MAGNIFYING_GLASS,
            Effect::Call { action, .. } | Effect::Emit(action) => {
                return match action {
                    LauncherAction::Reveal(_) => &ic::FOLDER,
                    LauncherAction::OpenPath(_) => &ic::BLANK_DOCUMENT,
                    LauncherAction::OpenApp(_) => &ic::APP_WINDOW,
                    LauncherAction::Copy(_) | LauncherAction::Paste(_) => &ic::COPY_CLIPBOARD,
                    LauncherAction::OpenUrl(_) => &ic::GLOBE,
                    LauncherAction::System(_) => &ic::COG,
                    LauncherAction::Quit => &ic::POWER,
                    _ => &ic::GRID_2X2,
                };
            }
            _ => {}
        }
    }
    &ic::GRID_2X2
}

fn selection_title(s: &LauncherState) -> String {
    if s.view() == ViewId::Emoji {
        let entries = s.emoji_results();
        if let Some(emoji) = entries.get(s.selected_index()).or_else(|| entries.last()) {
            return emoji.name.to_owned();
        }
    }
    s.selected_item()
        .map_or_else(|| s.view().title().into(), |item| item.title)
}

fn filter(s: &LauncherState, p: &Pal) -> El {
    let input = text_input(&s.panel_query, ui(22.0, 400).lh(26.0))
        .key("ap-search")
        .label("Search for action...")
        .single_line()
        .grow(1.0)
        .color(p.text)
        .caret(p.text, p.accent.alpha(0.45))
        .placeholder(
            "Search for action...",
            if p.dark { hex(0x909090) } else { p.text_3 },
        )
        .on_edit(|s: &mut LauncherState| &mut s.panel_query)
        .on_input_change(|s: &mut LauncherState, tx| {
            s.panel_filter_changed();
            tx.scroll_into_view("ap-0");
            s.finish(tx);
        })
        .on_input_key(|s: &mut LauncherState, ev, tx| {
            let used = s.on_panel_key(ev);
            s.finish(tx);
            used
        });
    row()
        .h(FILTER_HEIGHT)
        .px(28.0)
        .center_y()
        .border_sides([2.0, 0.0, 0.0, 0.0], p.sep)
        .child(input)
}

pub(crate) fn action_panel(s: &LauncherState, p: &Pal, actions: &[Action]) -> El {
    let filtered = s.panel_actions();
    let selected = s
        .panel
        .as_ref()
        .map(|panel| panel.sel.min(filtered.len().saturating_sub(1)));
    let mut list = col().key("ap-list").w_full().items_center();
    if filtered.is_empty() {
        list = list.child(
            row()
                .size(ROW_WIDTH, ROW_HEIGHT)
                .px(ROW_PAD)
                .center_y()
                .child(ellipsis(
                    "No matching actions",
                    ui(22.0, 400).lh(26.0),
                    p.text_2,
                )),
        );
    }
    let mut divided = false;
    for (i, action) in filtered.into_iter().enumerate() {
        // Keep favourites grouped even if the host or the query changes the number of commands.
        if !divided
            && i > 0
            && action
                .effects
                .iter()
                .any(|e| matches!(e, Effect::ToggleFavorite(_)))
        {
            list = list.child(separator(p));
            divided = true;
        }
        let tint = if action.destructive { p.red } else { p.text };
        let mut item = row()
            .key(format!("ap-{i}"))
            .role("menuitem")
            .label(action.title.clone())
            .size(ROW_WIDTH, ROW_HEIGHT)
            .px(ROW_PAD)
            .gap(ROW_PAD)
            .radius(RADIUS)
            .center_y()
            .fill(if selected == Some(i) {
                p.sel
            } else {
                Color::TRANSPARENT
            })
            .child(icon(glyph(&action), GLYPH).color(tint))
            .child(
                ellipsis(action.title.clone(), ui(22.0, 500).lh(26.0), tint)
                    .grow(1.0)
                    .min_w(0.0),
            );
        if i == 0 && s.panel_query.text.is_empty() {
            item = item.child(shortcut(p, "enter"));
        } else if let Some(combo) = action.shortcut {
            item = item.child(shortcut(p, combo));
        }
        list = list.child(
            item.on_hover(move |s: &mut LauncherState| s.panel_hover(i))
                .on_press_tx(move |s: &mut LauncherState, tx| {
                    s.panel_run(&action);
                    s.finish(tx);
                }),
        );
    }
    if !divided {
        list = list.child(separator(p));
    }

    // Keep the field still while filtering. The header and filter stay outside the scroll region.
    let rows = actions.len().clamp(1, VISIBLE_ROWS) as f32;
    let height = ROW_HEIGHT * (rows + 1.0) + GROUP_GAP + FILTER_HEIGHT;
    let header = row()
        .size(ROW_WIDTH, ROW_HEIGHT)
        .px(ROW_PAD)
        .pt(20.0)
        .child(
            ellipsis(selection_title(s), ui(19.0, 500).lh(23.0), p.text_2)
                .grow(1.0)
                .min_w(0.0),
        );
    let surface = col()
        .w_full()
        .h_full()
        .clip_rounded(RADIUS)
        .items_center()
        .child(header)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        )
        .child(filter(s, p).w_full());
    let panel = col()
        .key("ap")
        .role("menu")
        .pin(None, None, Some(RIGHT), Some(BOTTOM))
        .size(WIDTH, height)
        .radius(RADIUS)
        .fill(if p.dark { hex(0x353535) } else { p.panel })
        .border(1.5, if p.dark { hex(0x585858) } else { p.border })
        .box_shadow(shadow(&SHADOW_BIG))
        .box_shadow(shadow(&SHADOW_SMALL))
        .on_press(|_: &mut LauncherState| {})
        .child(surface);
    el().key("ap-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .on_press(|s: &mut LauncherState| s.set_panel_open(false))
        .child(panel)
}

fn separator(p: &Pal) -> El {
    col()
        .w_full()
        .h(GROUP_GAP)
        .pt(16.0)
        .child(el().w_full().h(2.0).fill(p.sep))
}
