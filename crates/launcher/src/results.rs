//! Launcher content in the 1266 × 802 Windows comparison frames.
//! All results continue to come from the live model, including keyboard selection and actions.

use app_core::tokens::launcher as tk;
use rune::{Color, El, ScrollSpec, col, el, icon, row, spacer, text};

use crate::detail::detail_pane;
use crate::icons_data as ic;
use crate::model::{Accessory, Custom, EmptyState, Item, ListModel, RowIcon, ViewId};
use crate::state::LauncherState;
use crate::theme::{Pal, hex, ui};
use crate::ui::{ellipsis, image_tile, label, pixels_icon};
use crate::view::row_icon;

// Windows • Tutorial comparisons, 01:45, 02:06, 03:05, 06:30 and 07:00.
const LIST_WIDTH: f32 = 478.0;
const LIST_INSET: f32 = 16.0;
const ROW_HEIGHT: f32 = 64.0;
const CORNER: f32 = 8.0;
const TITLE_HEIGHT: f32 = 54.0;
const ROW_GAP: f32 = 20.0;
const ROW_ICON: f32 = 40.0;
const CLIP_ICON: f32 = 38.0;
const FILE_ICON: f32 = 36.0;

pub(crate) fn list_body(s: &LauncherState, p: &Pal, model: &ListModel) -> El {
    let selected = model
        .len()
        .checked_sub(1)
        .map(|last| s.selected_index().min(last));
    let mut list = col().key("list").h_full().min_h(0.0);
    if model.is_empty() {
        if let Some(empty) = &model.empty {
            list = list.child(empty_state(p, empty));
        }
    } else {
        let clipboard = s.view() == ViewId::Clipboard;
        let mut content = col()
            .w_full()
            .pl(if clipboard { 12.0 } else { LIST_INSET })
            .pr(if model.split { 12.0 } else { LIST_INSET })
            .pb(LIST_INSET);
        let mut index = 0;
        for section in &model.sections {
            if let Some(title) = &section.title {
                content = content.child(heading(p, title));
            }
            for item in &section.items {
                let row = result_row(s, p, item, index, selected == Some(index), model.split);
                content = content.child(row);
                index += 1;
            }
        }
        list = list.scroll(ScrollSpec::default()).child(content);
    }
    if !model.split {
        return list.grow(1.0);
    }
    let item = selected.and_then(|i| {
        model
            .sections
            .iter()
            .flat_map(|section| &section.items)
            .nth(i)
    });
    row()
        .key("split")
        .grow(1.0)
        .min_h(0.0)
        .child(list.w(LIST_WIDTH))
        .child(detail_pane(s, p, item))
}

fn heading(p: &Pal, title: &str) -> El {
    row()
        .h(TITLE_HEIGHT)
        .px(LIST_INSET)
        .pt(20.0)
        .child(ellipsis(title, ui(19.0, 500).lh(23.0), p.text_2))
}

fn empty_state(p: &Pal, empty: &EmptyState) -> El {
    let mut body = col()
        .key("empty")
        .grow(1.0)
        .center()
        .gap(12.0)
        .padding(32.0)
        .child(icon(empty.icon, 48.0).color(p.text_3))
        .child(label(&empty.title, ui(24.0, 500), p.text));
    if let Some(message) = empty.text.as_ref().filter(|value| !value.is_empty()) {
        body = body.child(
            text(message.clone())
                .font(ui(20.0, 400).lh(28.0))
                .color(p.text_2)
                .wrap()
                .align(rune::Align::Center)
                .max_w(480.0),
        );
    }
    body
}

fn result_icon(s: &LauncherState, p: &Pal, kind: &RowIcon, size: f32) -> El {
    // Raster artwork is drawn directly at its destination size. Keep the shared launcher
    // icon geometry for command tiles, window previews and the missing-icon fallback.
    let fallback = || {
        el().size(size, size)
            .center()
            .child(row_icon(s, p, kind).scale(size / tk::tile::SIZE))
    };
    match kind {
        RowIcon::Muted(glyph, _) => el()
            .size(size, size)
            .radius(CORNER)
            .fill(p.kbd)
            .center()
            .child(icon(glyph, 24.0).color(p.text)),
        RowIcon::NotesImage => image_tile(&s.brand.notes, size, true),
        RowIcon::FocusImage => image_tile(&s.brand.focus, size, false),
        RowIcon::SpeedrunImage => image_tile(&s.brand.speedrun, size, false),
        RowIcon::SpotifyImage => image_tile(&s.brand.spotify, size, false),
        RowIcon::SpotifyCover { url, circular } => match s.spotify_covers.get(url) {
            Some(px) => el()
                .size(size, size)
                .clip_rounded(if *circular { size * 0.5 } else { 6.0 })
                .child(el().size(size, size).pixels_fit(px, rune::image::SurfaceFit::Fill)),
            None => el()
                .size(size, size)
                .clip_rounded(if *circular { size * 0.5 } else { 6.0 })
                .child(image_tile(&s.brand.spotify, size, false)),
        },
        RowIcon::App { index, running, .. } => {
            let Some(px) = index.and_then(|i| s.app_px.get(i)).and_then(Option::as_ref) else {
                return fallback();
            };
            let mut tile = pixels_icon(px, size);
            if *running {
                tile = tile.child(
                    el().absolute((size - 12.0) / 2.0, size + 4.0)
                        .size(12.0, 4.0)
                        .radius(4.0)
                        .fill(p.text_2),
                );
            }
            tile
        }
        RowIcon::File { index } => s
            .file_px
            .get(*index)
            .and_then(Option::as_ref)
            .map_or_else(fallback, |px| pixels_icon(px, size)),
        _ => fallback(),
    }
}

fn result_row(
    s: &LauncherState,
    p: &Pal,
    item: &Item,
    index: usize,
    selected: bool,
    split: bool,
) -> El {
    let base = row()
        .key(format!("row-{index}"))
        .role("option")
        .label(item.title.clone())
        .radius(CORNER)
        .fill(if selected { p.sel } else { Color::TRANSPARENT })
        .on_hover(move |s: &mut LauncherState| s.hover(index))
        .on_press_tx(move |s: &mut LauncherState, tx| {
            s.click_row(index);
            s.finish(tx);
        });
    if let Some(Custom::Calc { expression, value }) = &item.custom {
        return base.child(calc_card(p, expression, value));
    }
    let (size, gap) = match s.view() {
        ViewId::Files => (FILE_ICON, 24.0),
        ViewId::Clipboard => (CLIP_ICON, ROW_GAP),
        _ => (ROW_ICON, ROW_GAP),
    };
    let mut line = base.h(ROW_HEIGHT).px(LIST_INSET).gap(gap).center_y();
    if let Some(kind) = &item.icon {
        line = line.child(result_icon(s, p, kind, size));
    }
    let font = ui(22.0, 500).lh(if split { 26.0 } else { 28.0 });
    let title = ellipsis(&item.title, font, p.text);
    if split {
        // Details and metadata live in the adjacent pane.
        return line.child(title.grow(1.0).min_w(0.0));
    }
    line = line.child(title.max_w(720.0));
    line = line.child(match &item.subtitle {
        Some(subtitle) => ellipsis(subtitle, font, p.text_2).grow(1.0).min_w(0.0),
        None => spacer(),
    });
    match &item.accessory {
        Accessory::None => line,
        Accessory::Text(value) => line.child(label(value, font, p.text_2)),
        Accessory::Tab => line.child(
            row()
                .size(52.0, 30.0)
                .radius(CORNER)
                .border(2.0, p.keycap_border)
                .center()
                .child(label("Tab", ui(17.0, 500), p.keycap_text)),
        ),
    }
}

fn calc_card(p: &Pal, expression: &str, value: &str) -> El {
    let side = |value: &str, name: &str| {
        col()
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .items_center()
            .pt(60.0)
            .gap(48.0)
            .child(ellipsis(value, ui(41.0, 600).lh(49.0).tracking(-1.0), p.text).max_w(460.0))
            .child(
                row()
                    .px(16.0)
                    .h(34.0)
                    .center()
                    .radius(4.0)
                    .fill(p.kbd)
                    .child(label(name, ui(19.0, 500).lh(23.0), p.text)),
            )
    };
    let divider = |height| el().size(2.0, height).fill(p.sep);
    row()
        .w_full()
        .h(209.0)
        .radius(CORNER)
        .child(side(expression, "Expression").pl(20.0))
        .child(
            col()
                .w(244.0)
                .items_center()
                .child(divider(52.0))
                .child(
                    el().size(244.0, 104.0)
                        .center()
                        .child(icon(&ic::ARROW_RIGHT, 24.0).color(p.text)),
                )
                .child(divider(53.0)),
        )
        .child(side(value, "Result").pr(20.0))
}

pub(crate) fn emoji_body(s: &LauncherState, p: &Pal) -> El {
    use tk::emoji_grid::COLUMNS;
    let results = s.emoji_results();
    if results.is_empty() {
        return empty_state(
            p,
            &EmptyState {
                icon: &ic::EMOJI,
                title: "No emoji found".into(),
                text: Some("Try “party”, “ship” or “arrow”.".into()),
            },
        );
    }
    let selected = s.selected_index().min(results.len() - 1);
    let mut content = col()
        .w_full()
        .px(28.0)
        .pt(20.0)
        .pb(16.0)
        .gap(12.0)
        .child(label(
            format!("Results    {}", results.len()),
            ui(19.0, 500).lh(23.0),
            p.text_2,
        ));
    for (r, chunk) in results.chunks(COLUMNS).enumerate() {
        let mut line = row().gap(48.0);
        for (c, entry) in chunk.iter().enumerate() {
            let index = r * COLUMNS + c;
            let mut cell = row()
                .key(format!("cell-{index}"))
                .size(109.0, 109.0)
                .radius(CORNER)
                .center()
                .role("option")
                .label(entry.name)
                .on_hover(move |s: &mut LauncherState| s.hover(index))
                .on_press_tx(move |s: &mut LauncherState, tx| {
                    s.click_emoji(index);
                    s.finish(tx);
                })
                .child(text(entry.ch).font(ui(52.0, 400).lh(60.0)));
            if index == selected {
                let (fill, stroke) = if p.dark {
                    (hex(0x404025), hex(0xe6df9c))
                } else {
                    (p.sel, p.accent)
                };
                cell = cell.fill(fill).border(3.0, stroke);
            }
            line = line.child(cell);
        }
        content = content.child(line);
    }
    col()
        .key("list")
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn windows_results_keep_the_measured_insets_and_row_heights() {
        let mut state = LauncherState::new();
        crate::demo::seed(&mut state);
        let mut rt = Runtime::new(
            state,
            |s, _| list_body(s, &Pal::new(true), &s.list_model()),
            (1266.0, 620.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert_eq!(
            rt.presented("row-0").expect("first suggestion").0,
            [16.0, 54.0, 1234.0, 64.0]
        );
        rt.update(|s, tx| {
            s.set_query("7 * 8");
            tx.instant();
        });
        rt.frame(0.0);
        assert_eq!(
            rt.presented("row-0").expect("calculator").0,
            [16.0, 54.0, 1234.0, 209.0]
        );
    }
}
