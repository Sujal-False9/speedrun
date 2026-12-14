//! The Focus forms (`focus.css` "launcher forms", `fields.tsx`): Goal, Duration, Mode, the
//! Block/Allow token picker, and the category form.

use focus_engine::{FocusItem, Mode};
use rune::tok::TextStyle;
use rune::{Color, El, Icon, Pixels, ScrollPos, ScrollSpec, col, el, icon, row, text, text_input};

use crate::forms::{DropdownState, FormField, Suggestion, icon_label};
use crate::icons::category_icon;
use crate::icons_data as ic;
use crate::keys::{DdValue, dd_input_key, dd_key};
use crate::model::ViewId;
use crate::state::LauncherState;
use crate::theme::{Pal, ui};
use crate::ui::{ellipsis, label};

pub(crate) static SPEEDRUN_LIGHTNING: Icon = Icon::svg("speedrun-lightning", r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M13 2 3 14h8l-1 8 11-12h-8l1-8Z"/></svg>"#);

pub(crate) fn speedrun_shimmer(surface: El, s: &S, p: &Pal, target: &'static str, radius: f32) -> El {
    let mut surface = surface.on_hover_change(move |s: &mut S, hovered, _| {
        if hovered {
            s.speedrun_hover = Some(target);
        } else if s.speedrun_hover == Some(target) {
            s.speedrun_hover = None;
        }
    });
    if s.speedrun_hover == Some(target) {
        let clear = p.red.alpha(0.0);
        surface = surface.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).clip_rounded(radius)
                .child(el().key("speedrun-shimmer")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .linear_gradient(std::f32::consts::FRAC_PI_2, [
                        (0.0, clear), (0.35, clear), (0.5, p.red.alpha(0.24)), (0.65, clear), (1.0, clear),
                    ])
                    .looping(rune::LoopSpec::slide(0.75, [-1.0, 0.0], [1.0, 0.0]).easing(rune::Easing::LINEAR))
                    .loop_times(1)),
        );
    }
    surface
}

type S = LauncherState;

const FIELD_SIZE: f32 = 15.0;
const FIELD_RADIUS: f32 = 4.0;

/// The body of a form view.
pub fn form_body(s: &S, p: &Pal) -> El {
    let rows = match s.view() {
        ViewId::FocusStart | ViewId::FocusEdit => focus_rows(s, p),
        ViewId::FocusCategory => category_rows(s, p),
        _ => Vec::new(),
    };
    let mut form = col().key("form").pt(24.0).pr(24.0 + form_gutter(s)).pb(28.0).gap(16.0);
    for r in rows {
        form = form.child(r);
    }
    let bar = s.form_bar.clone();
    let scroll = col()
        .key("form-scroll")
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .on_scroll_offset(move |at: ScrollPos| {
            // Chrome's thumb: the track between the two 15 px arrow buttons, 3 px clear of each
            // end, as long as the viewport is of the content.
            let (vp, max, off) = (at.viewport[1], at.max[1].max(0.0), at.offset[1].clamp(0.0, at.max[1].max(0.0)));
            if max < 0.5 || vp < 40.0 {
                bar.shown.set(0.0);
                return;
            }
            let avail = vp - 2.0 * (BAR_ARROW + BAR_INSET);
            let len = (avail * vp / (vp + max)).max(20.0);
            let y = BAR_ARROW + BAR_INSET + (avail - len) * off / max;
            bar.thumb.set([BAR_INSET, y, BAR_W - 2.0 * BAR_INSET, len]);
            bar.shown.set(1.0);
        })
        .child(form);
    col().key("form-wrap").grow(1.0).min_h(0.0).child(scroll).child(scrollbar(s, p))
}

/// Chrome's classic scroll bar (15 px, arrow buttons, pill thumb) in its dark and light colours,
/// as `Page.captureScreenshot` shows `.form` when it overflows.
const BAR_W: f32 = 15.0;
const BAR_ARROW: f32 = 15.0;
const BAR_INSET: f32 = 3.0;

static ARROW_UP: Icon = Icon::svg("ScrollArrowUp", r##"<svg viewBox="0 0 9 9"><path fill="currentColor" d="M0 8h9L4.5 1.5Z"/></svg>"##);
static ARROW_DOWN: Icon = Icon::svg("ScrollArrowDown", r##"<svg viewBox="0 0 9 9"><path fill="currentColor" d="M0 0.5h9L4.5 7Z"/></svg>"##);

fn scrollbar(s: &S, p: &Pal) -> El {
    let (track, thumb) = if p.dark { (crate::theme::hex(0x2c2c2c), crate::theme::hex(0x9f9f9f)) } else { (crate::theme::hex(0xfcfcfc), crate::theme::hex(0x8b8b8b)) };
    let button = |glyph: &'static Icon| row().w(BAR_W).h(BAR_ARROW).center().child(icon(glyph, 9.0).color(thumb));
    col()
        .key("form-scrollbar")
        .pin(None, Some(0.0), Some(0.0), Some(0.0))
        .w(BAR_W)
        .fill(track)
        .live_opacity(&s.form_bar.shown)
        .child(button(&ARROW_UP))
        .child(el().grow(1.0))
        .child(button(&ARROW_DOWN))
        .child(el().key("form-thumb").absolute(BAR_INSET, BAR_ARROW + BAR_INSET).size(BAR_W - 2.0 * BAR_INSET, 0.0).radius((BAR_W - 2.0 * BAR_INSET) / 2.0).fill(thumb).live_rect(&s.form_bar.thumb))
}

/// The form is a plain `overflow-y: auto` box, so Chrome's 15 px scrollbar takes width once it
/// overflows. Overflow is estimated from the row heights and the wrap of the hint and the tokens
/// (the Start form with three tokens and a two line hint is 375 px high in a 367 px body).
fn form_gutter(s: &S) -> f32 {
    const BODY: f32 = 367.0;
    const FIELD_W: f32 = 388.0;
    let (items, hint_chars, extra_rows) = match s.view() {
        ViewId::FocusStart | ViewId::FocusEdit => {
            let f = &s.focus_form;
            let hint = if f.mode == Mode::Block { 78.0 } else { 99.0 };
            (f.items.len(), hint, 3.0 + if f.edit { 1.0 } else { 0.0 })
        }
        _ => return 0.0,
    };
    // Token chips: about 7.6 px a character plus icon, padding and the remove button.
    let mut rows = 1.0f32;
    let mut used = 0.0f32;
    for it in s.focus_form.items.iter().take(items) {
        let name_len = match it {
            focus_engine::FocusItem::App { name, .. } => name.chars().count(),
            focus_engine::FocusItem::Website { domain, .. } => domain.chars().count(),
            focus_engine::FocusItem::Category { id } => s.focus_state().and_then(|f| f.categories.iter().find(|c| &c.id == id)).map_or(10, |c| c.name.chars().count()),
        } as f32;
        let w = name_len * 7.6 + 64.0;
        if used > 0.0 && used + w + 8.0 > FIELD_W - 18.0 {
            rows += 1.0;
            used = 0.0;
        }
        used += w + 8.0;
    }
    let picker_h = (rows * 30.0 + (rows - 1.0) * 8.0 + 14.0).max(76.0);
    let hint_lines = (hint_chars * 6.15 / (FIELD_W - 4.0)).ceil().max(1.0);
    let total = 24.0 + 28.0 + 72.0 + 40.0 + 40.0 + picker_h + 8.0 + hint_lines * 18.125 + 16.0 * extra_rows + if s.focus_form.edit { 18.0 } else { 0.0 };
    if total > BODY { 15.0 } else { 0.0 }
}

/// `FormRow`: a right-aligned label column of 200 and the field, 16 apart; 120 free on the right.
fn form_row(p: &Pal, name: &str, top: bool, field: El, open: bool) -> El {
    form_row_n(p, name, top, field, open, false)
}

/// `form_row`; `nudge` drops a centred label half a point. After the two line Duration hint of the
/// Edit form every row sits on a quarter point (2 x 18.125), which Chrome rounds up to the next
/// device pixel and Rune rounds down, so the text would sit one pixel high.
fn form_row_n(p: &Pal, name: &str, top: bool, field: El, open: bool, nudge: bool) -> El {
    let mut lab = row().w(200.0).justify_end();
    if top {
        lab = lab.pt(12.0);
    } else if nudge {
        lab = lab.pt(1.0);
    }
    lab = lab.child(label(name.to_string(), ui(14.0, 500), p.text_2));
    let mut r = row().w_full().gap(16.0).pr(120.0);
    r = if top { r.items_start() } else { r.center_y() };
    if open {
        r = r.paint_order(5);
    }
    r.child(lab).child(col().grow(1.0).w(0.0).min_w(0.0).child(field))
}

fn hint(p: &Pal, t: &str) -> El {
    row().mt(8.0).mx(4.0).child(text(t.to_string()).font(ui(12.5, 400).lh(12.5 * 1.45)).color(p.text_3).wrap().grow(1.0).min_w(0.0))
}

/// `.input`: a bordered field. `focused` brightens the border (`text 55%`).
fn input_box(p: &Pal, focused: bool) -> El {
    row().min_h(40.0).w_full().gap(8.0).px(12.0).radius(FIELD_RADIUS).fill(p.card).border(1.0, if focused { p.text.alpha(0.55) } else { p.kbd_border }).center_y().border_layout()
}

fn field_style() -> TextStyle {
    ui(FIELD_SIZE, 500)
}

// ------------------------------------------------------------------ Start / Edit Focus Session

fn focus_rows(s: &S, p: &Pal) -> Vec<El> {
    let form = &s.focus_form;
    if !form.ready {
        return Vec::new();
    }
    let mut rows = Vec::new();

    if form.speedrun {
        let mode = dropdown(s, p, FormField::Mode, None).child(hint(p, "Run through the unchecked tasks in your current note."));
        return vec![form_row(p, "Mode", true, mode, form.mode_dd.open)];
    }

    let goal = text_input(&form.goal, field_style().lh(FIELD_SIZE * 1.45))
        .key("goal")
        .label("Goal")
        .w_full()
        .min_h(72.0 - 2.0 - 18.0)
        .color(p.text)
        .caret(p.text, crate::theme::hex(0xD72B16).alpha(0.45))
        .placeholder("What are you focusing on?", p.text_3)
        .placeholder_font(ui(FIELD_SIZE, 400).lh(FIELD_SIZE * 1.45))
        .on_edit(|s: &mut S| &mut s.focus_form.goal)
        .on_focus_change(|s: &mut S, f, _tx| {
            if f {
                s.field_focused(FormField::Goal);
            }
        })
        .on_input_key(|s: &mut S, ev, tx| {
            let used = s.on_goal_key(ev) || s.on_form_key(ev);
            s.finish(tx);
            used
        });
    let goal_box = row().w_full().min_h(72.0).px(12.0).py(9.0).radius(FIELD_RADIUS).fill(p.card).border(1.0, if form.focused == Some(FormField::Goal) { p.text.alpha(0.55) } else { p.kbd_border }).items_start().border_layout().child(goal);
    rows.push(form_row(p, "Goal", true, goal_box, false));

    let mut dur = dropdown(s, p, FormField::Duration, Some("25 minutes, 1h 30m, until 5pm\u{2026}"));
    if form.edit && form.session_minutes > 0 {
        let t = format!("You\u{2019}ve focused for {} so far. Duration counts from the start.", focus_engine::human_duration(form.session_minutes * 60_000));
        dur = dur.child(hint(p, &t));
    }
    rows.push(form_row(p, "Duration", false, dur, form.duration_dd.open));
    let nudge = form.edit && form.session_minutes > 0;
    rows.push(form_row_n(p, "Mode", false, dropdown(s, p, FormField::Mode, None), form.mode_dd.open, nudge));

    let block = form.mode == Mode::Block;
    let picker = item_picker(s, p, &form.items, &form.picker, true, nudge);
    let picker = picker.child(hint(
        p,
        if block {
            "Blocked apps quit when the session starts. Blocked websites show a block page."
        } else {
            "Everything except these is blocked. Allowing a browser with no websites listed blocks every website."
        },
    ));
    rows.push(form_row(p, if block { "Block" } else { "Allow" }, true, picker, form.picker.open));

    if let Some(task) = form.link.as_ref().and_then(|l| l.task.clone()) {
        let link = row()
            .w_full()
            .min_h(40.0)
            .gap(10.0)
            .center_y()
            .justify_between()
            .child(ellipsis(format!("Ticks \u{201c}{task}\u{201d} when the session completes"), ui(13.5, 400), p.text_2).grow(1.0))
            .child(
                row()
                    .key("unlink")
                    .role("button")
                    .h(26.0)
                    .px(9.0)
                    .radius(6.0)
                    .border(1.0, p.kbd_border)
                    .center()
                    .on_press(|s: &mut S| s.focus_form.link = None)
                    .child(label("Unlink", ui(12.5, 500), p.text_2)),
            );
        rows.push(form_row(p, "Task", false, link, false));
    }
    rows
}

// ------------------------------------------------------------------ category form

fn category_rows(s: &S, p: &Pal) -> Vec<El> {
    let form = &s.category_form;
    if !form.ready {
        return Vec::new();
    }
    let name = text_input(&form.name, field_style())
        .key("category-name")
        .label("Name")
        .single_line()
        .grow(1.0)
        .color(p.text)
        .caret(p.text, crate::theme::hex(0xD72B16).alpha(0.45))
        .placeholder("e.g. Distractions", p.text_3)
        .placeholder_font(ui(FIELD_SIZE, 400))
        .on_edit(|s: &mut S| &mut s.category_form.name)
        .on_focus_change(|s: &mut S, f, _tx| {
            if f {
                s.field_focused(FormField::Name);
            }
        })
        .on_input_key(|s: &mut S, ev, tx| {
            let used = s.on_form_key(ev);
            s.finish(tx);
            used
        });
    let mut rows = vec![form_row(p, "Name", false, input_box(p, form.focused == Some(FormField::Name)).child(name), false)];
    rows.push(form_row(p, "Icon", false, dropdown(s, p, FormField::Icon, None), form.icon_dd.open));
    rows.push(form_row(p, "Apps & Websites", true, item_picker(s, p, &form.items, &form.picker, false, false), form.picker.open));
    rows
}

// ------------------------------------------------------------------ dropdown

/// The text a closed dropdown shows and its icon.
fn dropdown_label(s: &S, field: FormField) -> (String, Option<&'static rune::Icon>) {
    let value = s.dropdown_value(field);
    let opts = s.dropdown_options(field);
    let label = opts.iter().find(|o| Some(&o.value) == value.as_ref()).map(|o| o.label.clone()).unwrap_or_default();
    let ic = match &value {
        Some(DdValue::Icon(k)) => Some(category_icon(k)),
        _ => None,
    };
    (label, ic)
}

fn dropdown(s: &S, p: &Pal, field: FormField, placeholder: Option<&str>) -> El {
    let dd: &DropdownState = match s.dropdown_ref(field) {
        Some(d) => d,
        None => return el(),
    };
    let focused = s.form_focused() == Some(field) || dd.open;
    let (current, cur_icon) = dropdown_label(s, field);
    let speedrun = s.dropdown_value(field) == Some(DdValue::Speedrun);
    let mut field_el = input_box(p, focused);
    if speedrun {
        field_el = speedrun_shimmer(field_el.gap(4.0), s, p, "mode-field", FIELD_RADIUS)
            .child(icon(&SPEEDRUN_LIGHTNING, 15.0).color(p.red));
    }
    if dd.open {
        let edit = dd.text.clone();
        let input = text_input(&edit, field_style())
            .key(dd_input_key(field))
            .label("Filter")
            .single_line()
            .grow(1.0)
            .color(p.text)
            .caret(p.text, crate::theme::hex(0xD72B16).alpha(0.45))
            .placeholder(if current.is_empty() { placeholder.unwrap_or("") } else { &current }, if speedrun { p.red } else { p.text_3 })
            .placeholder_font(ui(FIELD_SIZE, 400))
            .on_edit(move |s: &mut S| s.dropdown_text_mut(field))
            .on_input_change(move |s: &mut S, tx| {
                s.dropdown_text_changed(field);
                s.finish(tx);
            })
            .on_input_key(move |s: &mut S, ev, tx| {
                let used = s.on_dropdown_key(field, ev) || s.on_form_key(ev);
                s.finish(tx);
                used
            });
        field_el = field_el.child(input);
    } else {
        if let Some(g) = cur_icon {
            field_el = field_el.child(icon(g, 15.0).color(p.text_2));
        }
        field_el = field_el.child(if current.is_empty() { label(placeholder.unwrap_or("").to_string(), ui(FIELD_SIZE, 400), p.text_3) } else { label(current, field_style(), if speedrun { p.red } else { p.text }) }.pl(if speedrun { 0.0 } else { 2.0 }).pt(1.0).grow(1.0));
    }
    field_el = field_el.child(icon(&ic::CHEVRON_DOWN, 15.0).color(p.text_2));
    let control = field_el
        .key(dd_key(field))
        .role("combobox")
        .focusable(!dd.open)
        .on_focus_change(move |s: &mut S, f, _tx| {
            if f {
                s.field_focused(field);
            }
        })
        .on_key(move |s: &mut S, ev, tx| {
            let used = s.on_dropdown_key(field, ev) || s.on_form_key(ev);
            s.finish(tx);
            used
        })
        .on_press_tx(move |s: &mut S, tx| {
            if s.dropdown_ref(field).is_some_and(|d| !d.open) {
                s.open_dropdown(field);
            } else if let Some(d) = s.dropdown_mut(field) {
                d.close();
            }
            s.finish(tx);
        });
    let mut wrap = col().w_full().child(control);
    if dd.open {
        wrap = wrap.child(dropdown_list(s, p, field, dd));
    }
    wrap
}

fn dropdown_list(s: &S, p: &Pal, field: FormField, dd: &DropdownState) -> El {
    let filtered = s.dropdown_filtered(field);
    let mut list = col().key("dd-list").padding(8.0);
    if filtered.is_empty() {
        list = list.child(row().px(10.0).py(8.0).child(label("No matches", ui(13.0, 400), p.text_2)));
    }
    for (i, o) in filtered.iter().enumerate() {
        let selected = dd.sel == i;
        let speedrun = o.value == DdValue::Speedrun;
        let mut r = row().key(format!("dd-opt-{i}")).role("option").label(o.label.clone()).min_h(36.0).px(12.0).gap(12.0).radius(FIELD_RADIUS).center_y().fill(if selected { p.sel } else { Color::TRANSPARENT });
        if let DdValue::Icon(k) = &o.value {
            r = r.child(icon(category_icon(k), 15.0).color(p.text_2));
        }
        if speedrun {
            r = speedrun_shimmer(r.gap(4.0), s, p, "mode-option", FIELD_RADIUS)
                .child(icon(&SPEEDRUN_LIGHTNING, 15.0).color(p.red));
        }
        let pick = i;
        r = r
            .on_hover(move |s: &mut S| {
                if let Some(d) = s.dropdown_mut(field) {
                    d.sel = pick;
                }
            })
            .on_press_tx(move |s: &mut S, tx| {
                s.pick_option(field, pick);
                s.finish(tx);
            })
            .child(label(o.label.clone(), ui(14.5, 500), if speedrun { p.red } else { p.text }));
        list = list.child(r);
    }
    let boxed = col()
        .key("dd-popup")
        .anchored_fit(dd_key(field), rune::Side::Bottom, rune::Align::Start, 8.0)
        .anchored_in("form-wrap")
        .w_full().min_h(0.0)
        .max_h(220.0)
        .radius(FIELD_RADIUS)
        .fill(p.panel)
        .border(1.0, p.border)
        .box_shadow(crate::theme::shadow(&app_core::tokens::launcher::action_panel::SHADOW_BIG))
        .box_shadow(crate::theme::shadow(&app_core::tokens::launcher::action_panel::SHADOW_SMALL))
        .scroll(ScrollSpec::default())
        .child(list);
    el().w_full().h(0.0).child(boxed)
}

// ------------------------------------------------------------------ token picker

fn token_icon(s: &S, p: &Pal, it: &FocusItem) -> (String, El) {
    match it {
        FocusItem::Category { id } => {
            let cat = s.focus_state().and_then(|f| f.categories.iter().find(|c| &c.id == id));
            let g = category_icon(cat.map_or("star", |c| c.icon.as_str()));
            (cat.map_or_else(|| "Missing category".to_string(), |c| c.name.clone()), icon(g, 15.0).color(p.text_2))
        }
        FocusItem::App { name, exe } => {
            let i = s.choices.iter().position(|c| (!exe.is_empty() && &c.exe == exe) || &c.name == name);
            let el = match i.and_then(|i| s.choice_px.get(i)).and_then(|x| x.as_ref()) {
                Some(px) => token_img(px),
                None => icon(&ic::APP_WINDOW, 15.0).color(p.text_2),
            };
            (name.clone(), el)
        }
        FocusItem::Website { domain, .. } => (domain.clone(), icon(&ic::GLOBE, 15.0).color(p.text_2)),
    }
}

fn token_img(px: &Pixels) -> El {
    el().size(16.0, 16.0).pixels(px)
}

fn item_picker(s: &S, p: &Pal, items: &[FocusItem], picker: &crate::forms::PickerState, allow_categories: bool, nudge: bool) -> El {
    let mut field = row().w_full().min_h(76.0).px(8.0).py(6.0).gap(8.0).radius(FIELD_RADIUS).fill(p.card).border(1.0, if picker.open || s.form_focused() == Some(FormField::Picker) { p.text.alpha(0.55) } else { p.kbd_border }).flex_wrap().items_start().border_layout();
    for (i, it) in items.iter().enumerate() {
        let (name, glyph) = token_icon(s, p, it);
        field = field.child(
            row()
                .key(format!("token-{i}"))
                .h(30.0)
                .pl(9.0)
                .pr(6.0)
                .gap(7.0)
                .radius(6.0)
                .fill(p.kbd)
                .border(1.0, p.sep)
                .border_layout()
                .center_y()
                .child(glyph)
                .child(label(name.clone(), ui(14.0, 500), p.text).pt(if nudge { 1.0 } else { 0.0 }))
                .child(
                    row()
                        .key(format!("token-x-{i}"))
                        .role("button")
                        .label(format!("Remove {name}"))
                        .size(18.0, 18.0)
                        .radius(4.0)
                        .center()
                        .hover_fill(p.sel)
                        .on_press_tx(move |s: &mut S, tx| {
                            s.picker_remove(i);
                            s.finish(tx);
                        })
                        .child(icon(&ic::XMARK, 12.0).color(p.text_2)),
                ),
        );
    }
    let placeholder = if !items.is_empty() {
        ""
    } else if allow_categories {
        "Add apps, websites or categories\u{2026}"
    } else {
        "Add apps or websites\u{2026}"
    };
    let input = text_input(&picker.text, field_style())
        .key("picker-input")
        .label("Add apps or websites")
        .single_line()
        .grow(1.0)
        .min_w(40.0)
        .h(30.0)
        .color(p.text)
        .caret(p.text, crate::theme::hex(0xD72B16).alpha(0.45))
        .placeholder(placeholder, p.text_3)
        .placeholder_font(ui(FIELD_SIZE, 400))
        .on_edit(|s: &mut S| s.picker_text_mut())
        .on_focus_change(|s: &mut S, f, _tx| {
            if f {
                s.field_focused(FormField::Picker);
            }
        })
        .on_input_change(|s: &mut S, tx| {
            s.picker_text_changed();
            s.finish(tx);
        })
        .on_input_key(|s: &mut S, ev, tx| {
            let used = s.on_picker_key(ev) || s.on_form_key(ev);
            s.finish(tx);
            used
        });
    field = field.child(input).on_press(|s: &mut S| s.focus_req_picker());
    let mut wrap = col().w_full().child(field);
    if picker.open {
        let sugg = s.picker_suggestions();
        if !sugg.is_empty() {
            wrap = wrap.child(picker_list(s, p, &sugg, picker.sel));
        }
    }
    wrap
}

fn picker_list(s: &S, p: &Pal, sugg: &[Suggestion], sel: usize) -> El {
    let index = sel.min(sugg.len().saturating_sub(1));
    let mut list = col().key("pk-list").padding(8.0);
    let mut last = "";
    for (i, sg) in sugg.iter().enumerate() {
        if sg.section != last && sg.section != "Website" {
            let count = sugg.iter().filter(|x| x.section == sg.section).count();
            list = list.child(row().pt(8.0).px(10.0).pb(5.0).gap(6.0).child(label(sg.section, ui(13.0, 500), p.text_2)).child(label(count.to_string(), ui(13.0, 500), p.text_3)));
        }
        if sg.section == "Website" && i > 0 {
            list = list.child(el().h(1.0).mx(-6.0).my(5.0).fill(p.sep));
        }
        last = sg.section;
        let mut r = row().key(format!("pk-{i}")).role("option").label(sg.label.clone()).min_h(36.0).px(12.0).gap(12.0).radius(FIELD_RADIUS).center_y().fill(if i == index { p.sel } else { Color::TRANSPARENT });
        if sg.section != "Website" {
            r = r.child(suggestion_icon(s, p, sg));
        }
        r = r
            .on_hover(move |s: &mut S| s.picker_mut().sel = i)
            .on_press_tx(move |s: &mut S, tx| {
                s.picker_add(i);
                s.finish(tx);
            })
            .child(label(sg.label.clone(), ui(14.5, 500), p.text));
        list = list.child(r);
    }
    let boxed = col()
        .pin(Some(0.0), Some(6.0), Some(0.0), None)
        .max_h(220.0)
        .radius(FIELD_RADIUS)
        .fill(p.panel)
        .border(1.0, p.border)
        .box_shadow(crate::theme::shadow(&app_core::tokens::launcher::action_panel::SHADOW_BIG))
        .box_shadow(crate::theme::shadow(&app_core::tokens::launcher::action_panel::SHADOW_SMALL))
        .scroll(ScrollSpec::default())
        .child(list);
    el().w_full().h(0.0).child(boxed)
}

fn suggestion_icon(s: &S, p: &Pal, sg: &Suggestion) -> El {
    if let Some(i) = sg.app {
        if let Some(px) = s.choice_px.get(i).and_then(|x| x.as_ref()) {
            return token_img(px);
        }
        return icon(&ic::APP_WINDOW, 15.0).color(p.text_2);
    }
    icon(category_icon(sg.icon.as_deref().unwrap_or("star")), 15.0).color(p.text_2)
}

#[allow(dead_code)]
fn _unused(p: &Pal) -> String {
    let _ = (text("x"), icon_label("x"), p.bg);
    String::new()
}
