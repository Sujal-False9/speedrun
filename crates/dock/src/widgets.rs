//! Widget bodies: Focus (Dock.tsx:345-425) and Clipboard (Dock.tsx:428-453).

use app_core::format::{one_line, time_ago_at};
use app_core::tokens::Theme;
use app_core::tokens::dock::controls as ct;
use rune::{Color, El, Key, KeyEvent, Tx, col, icon, row, spacer, text, text_input};

use crate::assets::FOCUS_CLOCK;
use crate::state::{DockAction, DockState, QUICK, is_ctrl_shift_v};
use crate::style::{ACCENT, c, ease_out, kbd, row_font, shadow};

fn hover_mix(t: &Theme) -> Color {
    c(t.text_at(ct::HOVER_TEXT_PERCENT))
}

pub(crate) fn setup(s: &DockState, t: &Theme) -> El {
    // Figma 21:166: two 16-point lines with an 8-point gap below the duration row.
    const FOOTER_LINE_HEIGHT: f32 = 16.0;
    let focused = s.form.goal.focused;
    let input = row()
        .key("dfocus-goal-field")
        .w_full()
        .h(ct::INPUT_HEIGHT)
        .px(ct::INPUT_PAD_X)
        .center_y()
        .radius(ct::INPUT_RADIUS)
        .fill(c(t.card))
        .border(1.0, if focused { c(t.text_at(ct::INPUT_FOCUS_BORDER_PERCENT)) } else { c(t.kbd_border) })
        .border_layout()
        .child(
            text_input(&s.form.goal, row_font(ct::INPUT_SIZE, 400))
                .key("dfocus-goal-input")
                .label("What are you focusing on?")
                .single_line()
                .spellcheck(false)
                .grow(1.0)
                .color(c(t.text))
                .caret(c(ACCENT), c(ACCENT.with_alpha(0.3)))
                .placeholder("What are you focusing on?", c(t.text_3))
                .on_edit(|s: &mut DockState| &mut s.form.goal)
                .on_input_key(|s: &mut DockState, ev: &KeyEvent, tx: &mut Tx| {
                    // Up and Down leave the field: Up to the dock bar, Down to the duration chips.
                    if matches!(ev.key, Key::Up | Key::Down) && !(ev.mods.ctrl || ev.mods.cmd || ev.mods.alt || ev.mods.shift) {
                        let to = if ev.key == Key::Up { "dock-tool-focus" } else { "dfocus-duration" };
                        s.form.goal.focused = false;
                        tx.focus(to, true);
                        return true;
                    }
                    if ev.key == Key::Enter {
                        s.start_focus();
                        return true;
                    }
                    if ev.key == Key::Escape {
                        s.close();
                        return true;
                    }
                    if is_ctrl_shift_v(ev) {
                        s.toggle_clipboard();
                        return true;
                    }
                    false
                }),
        );
    let duration_label = format!("{}m", s.form.ms / 60_000);
    let duration_lit = s.is_kbd_focused("dfocus-duration");
    let duration = kbd(
        "dfocus-duration",
        row()
            .label(format!("Duration: {duration_label}"))
            .min_w(53.0).px(8.0).h(ct::BTN_HEIGHT).center().gap(ct::QUICK_GAP).radius(ct::SETUP_RADIUS)
            .on_layout(|s: &mut DockState, rect| s.form.duration_rect = Some(rect))
            .fill(if duration_lit { hover_mix(t) } else { Color::TRANSPARENT })
            .border(1.0, c(t.kbd_border)).hover_fill(hover_mix(t))
            .child(text(duration_label).font(row_font(ct::BTN_SIZE, 400)).color(c(t.text_2)))
            .child(icon(&FOCUS_CLOCK, 10.0).color(c(t.text_2)))
            .on_press_tx(|s: &mut DockState, tx| {
                s.form.durations_open = !s.form.durations_open;
                if s.form.durations_open {
                    s.form.custom_duration = rune::TextEdit::new("");
                    s.form.duration_error = false;
                    tx.focus("dfocus-custom-minutes", true);
                }
            }),
    );
    let start_hover = c(t.text.mix(ct::PRIMARY_HOVER_PERCENT / 100.0, t.bg));
    let start = kbd(
        "dfocus-start",
        row()
            .label("Start")
            .w(ct::SETUP_PRIMARY_WIDTH)
            .h(ct::BTN_HEIGHT)
            .center()
            .radius(ct::SETUP_RADIUS)
            .fill(if s.is_kbd_focused("dfocus-start") { start_hover } else { c(t.text) })
            .hover_fill(start_hover)
            .hover_motion(crate::style::ease(0.12), crate::style::ease(0.12))
            .press_scale(0.97)
            .press_motion(ease_out(0.12), ease_out(0.12))
            .child(text("Start").font(row_font(ct::BTN_SIZE, ct::PRIMARY_WEIGHT)).color(c(t.bg)))
            .on_press(|s: &mut DockState| s.start_focus()),
    );
    let more_lit = s.is_kbd_focused("dfocus-more");
    let link = kbd(
        "dfocus-more",
        row()
            .label("More options…")
            .mt(ct::LINK_MARGIN_TOP)
            .h(FOOTER_LINE_HEIGHT)
            .self_start()
            .center_y()
            .hover_group()
            .child(
                text("More options…")
                    .font(row_font(ct::LINK_SIZE, 400))
                    .color(if more_lit { c(t.text) } else { c(t.text_2) })
                    .group_color(c(t.text))
                    .group_motion(rune::Anim::INSTANT, rune::Anim::INSTANT),
            )
            .on_press(|s: &mut DockState| s.more_options()),
    );
    col()
        .key("dfocus-setup")
        .child(input)
        .child(row().key("dock-setup-row").mt(ct::SETUP_ROW_MARGIN_TOP).gap(ct::ROW_GAP).center_y().child(duration).child(spacer()).child(start))
        .child(link)
}

const DURATION_MENU_WIDTH: f32 = 144.0;
const DURATION_OPTION_HEIGHT: f32 = 26.0;
const DURATION_PAD: f32 = 4.0;
const DURATION_BORDER: f32 = 1.0;
const DURATION_INNER_RADIUS: f32 = 4.0;

pub(crate) fn duration_menu_rect(s: &DockState) -> Option<[f32; 4]> {
    let [left, y, _, height] = s.form.duration_rect?;
    let x = left.min((s.viewport.0 - DURATION_MENU_WIDTH).max(0.0));
    let menu_height = DURATION_OPTION_HEIGHT * (QUICK.len() + 1) as f32
        + 2.0 * (DURATION_PAD + DURATION_BORDER) + ct::QUICK_GAP
        + if s.form.duration_error { 18.0 } else { 0.0 };
    let below = y + height + ct::QUICK_GAP;
    let top = if below + menu_height <= s.viewport.1 {
        below
    } else {
        (y - menu_height - ct::QUICK_GAP).max(0.0)
    };
    Some([x, top, DURATION_MENU_WIDTH, menu_height])
}

pub(crate) fn duration_menu(s: &DockState, t: &Theme) -> Option<El> {
    let [x, y, w, h] = duration_menu_rect(s)?;
    let mut menu = col().key("dock-duration-menu").role("menu")
        .absolute(x, y).size(w, h).padding(DURATION_PAD).radius(ct::BTN_RADIUS)
        .fill(c(t.panel)).border(DURATION_BORDER, c(t.border)).border_layout()
        .box_shadow(shadow(&app_core::tokens::dock::SHADOW_RESTING))
        .hit().on_background_press(|_: &mut DockState| {});
    let custom = text_input(&s.form.custom_duration, row_font(ct::LINK_SIZE, 400))
        .key("dfocus-custom-minutes").label("Custom duration in minutes")
        .placeholder("Minutes", c(t.text_3)).single_line().spellcheck(false)
        .grow(1.0).min_w(0.0).color(c(t.text))
        .on_edit(|s: &mut DockState| &mut s.form.custom_duration)
        .on_input_key(|s: &mut DockState, ev: &KeyEvent, tx: &mut Tx| match ev.key {
            Key::Enter => { s.apply_custom_duration(tx); true }
            Key::Down if ev.mods == Default::default() => { tx.focus(QUICK[0].0, true); true }
            _ => false,
        });
    menu = menu.child(row().h(DURATION_OPTION_HEIGHT).mb(ct::QUICK_GAP).gap(ct::QUICK_GAP).center_y()
        .child(row().grow(1.0).min_w(0.0).h_full().px(8.0).center_y().radius(DURATION_INNER_RADIUS)
            .fill(c(t.card)).border(1.0, c(t.kbd_border)).border_layout().child(custom))
        .child(kbd(
            "dfocus-set-duration",
            row().label("Set duration").w(36.0).h_full().center()
                .radius(DURATION_INNER_RADIUS)
                .fill(if s.is_kbd_focused("dfocus-set-duration") { hover_mix(t) } else { c(t.sel) })
                .hover_fill(hover_mix(t))
                .child(text("Set").font(row_font(ct::LINK_SIZE, 500)).color(c(t.text)))
                .on_press_tx(DockState::apply_custom_duration),
        )));
    if s.form.duration_error {
        menu = menu.child(row().h(18.0).px(4.0).center_y()
            .child(text(format!("Enter 1–{} min", crate::state::MAX_DURATION_MINUTES))
                .font(row_font(11.0, 400)).color(c(t.red))));
    }
    for (label, ms) in QUICK {
        let selected = s.form.ms == ms;
        let lit = s.is_kbd_focused(label);
        menu = menu.child(
            kbd(
                label,
                row().label(label)
                    .h(DURATION_OPTION_HEIGHT).px(8.0).center_y().radius(DURATION_INNER_RADIUS)
                    .fill(if lit { hover_mix(t) } else if selected { c(t.sel) } else { Color::TRANSPARENT })
                    .hover_fill(hover_mix(t))
                    .child(text(label).font(row_font(ct::BTN_SIZE, if selected { 500 } else { 400 })).color(c(t.text)))
                    .on_press_tx(move |s: &mut DockState, tx| {
                        s.form.ms = ms;
                        s.form.durations_open = false;
                        tx.focus("dfocus-duration", true);
                    }),
            )
            .role("menuitem"),
        );
    }
    Some(menu)
}

pub(crate) fn clipboard(s: &DockState, t: &Theme) -> El {
    let mut list = col().key("dock-list").ml(ct::LIST_MARGIN_X).mr(ct::LIST_MARGIN_X);
    if s.clips.is_empty() {
        list = list.child(
            text("Copy something and it shows up here")
                .key("dock-empty")
                .py(ct::EMPTY_PAD_Y)
                .px(ct::EMPTY_PAD_X)
                .font(row_font(ct::EMPTY_SIZE, 400))
                .color(c(t.text_3)),
        );
    }
    for clip in s.clips.iter().take(30) {
        let (id, txt) = (clip.id.clone(), clip.text.clone());
        let key = format!("clip-{}", clip.id);
        let lit = s.is_kbd_focused(&key);
        list = list.child(
            kbd(
                key,
                row()
                    .help("Copy")
                    .h(ct::ITEM_HEIGHT)
                    .px(ct::ITEM_PAD_X)
                    .gap(ct::ITEM_GAP)
                    .center_y()
                    .radius(ct::ITEM_RADIUS)
                    .fill(if lit { hover_mix(t) } else { Color::TRANSPARENT })
                    .hover_fill(hover_mix(t))
                    .child(text(one_line(&clip.text, 60)).font(row_font(ct::ITEM_SIZE, 400)).color(c(t.text)).grow(1.0).truncate())
                    .child(text(time_ago_at(clip.at, s.now_ms)).font(row_font(ct::ITEM_META_SIZE, 400)).color(c(t.text_3)))
                    .on_press(move |s: &mut DockState| s.request(DockAction::CopyClip { id: id.clone(), text: txt.clone() })),
            ),
        );
    }
    list
}
