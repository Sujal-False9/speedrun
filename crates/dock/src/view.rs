//! The dock view (Dock.tsx:160-231, 253-335; dock.css). Host it as an `App::overlay` view, or in
//! a plain window (the preview).

use app_core::tokens::dock::{self as dt, bar as bt, toast as tt, widget as wt};
use app_core::tokens::Theme;
use rune::{Anim, Color, Cursor, Cx, Drag, El, Phase, PointerButton, PointerEvent, ScrollSpec, Transition, Tx, col, el, icon, row, spacer, text};

use crate::assets::{self, CLIPBOARD, DOCK_TRAY, FOCUS_CLOSE, PIN, PLUS, XMARK};
use crate::geometry::WidgetId;
use crate::state::{DockAction, DockMode, DockState};
use crate::style::{ACCENT, c, ease, ease_out, kbd, row_font, shadow};
use crate::widgets;

/// Light or dark: the state's override, else the system, as Electron follows `prefers-color-scheme`.
pub(crate) fn theme(s: &DockState, cx: &Cx<DockState>) -> &'static Theme {
    Theme::pick(s.theme.unwrap_or(cx.env().system_dark))
}

/// The whole dock. The root has no fill outside overlay mode, so a pinned dock is transparent
/// except for its pinned widgets, which are the only `El::hit` regions.
pub fn dock_view(s: &DockState, cx: &mut Cx<DockState>) -> El {
    crate::style::set_scale(cx.env().scale);
    // Keyboard: arrows move focus between the dock's controls and Enter presses the focused one;
    // keyboard focus uses each control's hover state instead of a focus ring.
    cx.press_on_return();
    let t = theme(s, cx);
    let mut root = el()
        .key("dock-root")
        .w_full()
        .h_full()
        .directional_focus()
        // CSS has no enter/exit or layout transitions here: the bar, widgets and geometry
        // changes land at once. Hover colours keep their springs; the toast fade and the
        // progress fill opt back in with `animated_changes`.
        .instant_changes()
        .on_layout(|s: &mut DockState, r| s.viewport = (r[2], r[3]))
        .on_any_press(|s: &mut DockState, _: PointerButton, p: PointerEvent, _: &mut Tx| s.press_at(p.window_x, p.window_y));
    if s.mode == DockMode::Hidden {
        return root;
    }
    let overlay = s.mode == DockMode::Overlay;
    if overlay {
        // `.dock-overlay` dim; mousedown on it (not its children) closes (Dock.tsx:161).
        root = root.child(
            el().key("dock-backdrop")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(c(dt::OVERLAY_DIM))
                .hit()
                .press_on_down()
                .on_background_press(|s: &mut DockState| s.close()),
        );
        root = root.child(bar(s, t));
    }
    for id in s.visible() {
        root = root.child(match (id, s.session()) {
            (WidgetId::Focus, Some(session)) => crate::focus_status::view(s, session),
            _ => widget(s, t, id),
        });
    }
    if s.open.focus && s.session().is_none() && s.form.durations_open
        && let Some(menu) = widgets::duration_menu(s, t)
    {
        root = root.child(menu);
    }
    if overlay && let Some(toast) = &s.toast {
        root = root.child(toast_view(t, &toast.text));
    }
    root
}

// ------------------------------------------------------------------ bar

fn bar(s: &DockState, t: &Theme) -> El {
    let (vw, _) = s.viewport;
    let left = bt::LEFT_MIN.max(vw / 2.0 - bt::CENTER_HALF_WIDTH);
    let sep = || el().w(bt::SEP_W).h(bt::SEP_HEIGHT).mx(bt::SEP_MARGIN_X).fill(c(t.sep));
    let brand = row()
        .key("dock-brand")
        .gap(bt::BRAND_GAP)
        .pr(bt::BRAND_PAD_RIGHT)
        .center_y()
        .child(icon(&DOCK_TRAY, 18.0))
        .child(text("Productivity Dock").font(row_font(bt::BRAND_SIZE, 500)).color(c(t.text)));
    let img = assets::images();
    let focus_tile = el().size(bt::TOOL_ICON, bt::TOOL_ICON).pixels(&img.focus);
    // `.tile-img[src*='notes-icon']`: cover, then scale 1.18 unclipped.
    let notes_tile = el().size(bt::TOOL_ICON, bt::TOOL_ICON).child(
        el().size(bt::TOOL_ICON, bt::TOOL_ICON).pixels_fit(&img.notes, rune::image::SurfaceFit::Fill).scale(1.18),
    );
    let spotify_tile = el()
        .size(bt::SPOTIFY_BOX, bt::SPOTIFY_BOX)
        .radius(bt::SPOTIFY_RADIUS)
        .fill(c(bt::SPOTIFY_BG))
        .center()
        .child(el().size(bt::SPOTIFY_IMG, bt::SPOTIFY_IMG).pixels_fit(&img.spotify, rune::image::SurfaceFit::Fill));
    let focus_on = s.open.focus;
    let clock = row()
        .key("dock-clock")
        .gap(bt::CLOCK_GAP)
        .px(bt::CLOCK_PAD_X)
        .center_y()
        .child(text(s.clock.time_text()).key("dock-time").font(row_font(bt::CLOCK_SIZE, 500).features("'tnum' 1")).color(c(t.text)))
        .child(text(s.clock.date_text()).key("dock-date").font(row_font(bt::CLOCK_SIZE, 400).features("'tnum' 1")).color(c(t.text_2)));
    let close = icon_button(s, "dock-close", bt::ICON_BTN, &XMARK, 14.0, c(t.text_2), t)
        .label("Close")
        .help(s.close_title())
        .on_press(|s: &mut DockState| s.close());
    row()
        .key("dock-bar")
        .role("navigation")
        .label("Productivity Dock")
        .absolute(left, bt::TOP)
        .h(bt::HEIGHT)
        .min_w(bt::MIN_WIDTH.min(vw - 2.0 * bt::SIDE_MARGIN))
        .max_w(vw - 2.0 * bt::SIDE_MARGIN)
        .px(bt::PAD_X)
        .gap(bt::GAP)
        .center_y()
        .radius(bt::RADIUS)
        .fill(c(t.bg))
        .border(bt::BORDER, c(t.border))
        .border_layout()
        .box_shadow(shadow(&dt::SHADOW[0]))
        .box_shadow(shadow(&dt::SHADOW[1]))
        .hit()
        .on_background_press(|_: &mut DockState| {})
        .child(brand)
        .child(sep())
        .child(
            tool(s, "dock-tool-focus", Some(focus_tile), "Focus", focus_on, t)
                .help(if focus_on { "Hide Focus" } else { "Show Focus" })
                .on_press(|s: &mut DockState| s.toggle_open(WidgetId::Focus)),
        )
        .child(tool(s, "dock-tool-notes", Some(notes_tile), "Notes", false, t).help("New Note").on_press(|s: &mut DockState| s.request(DockAction::NewNote)))
        .child(
            tool(s, "dock-tool-spotify", Some(spotify_tile), "Spotify", false, t)
                .help("Open Spotify")
                .on_press(|s: &mut DockState| s.request(DockAction::OpenSpotify)),
        )
        .child(
            kbd(
                "dock-add",
                row()
                    .label("Add widget")
                    .help("Add widget")
                    .size(bt::ADD_WIDTH, bt::TOOL_HEIGHT)
                    .radius(bt::TOOL_RADIUS)
                    .center()
                    .child(icon(&PLUS, 16.0).color(c(t.text_2)))
                    .fill(if s.is_kbd_focused("dock-add") { c(t.sel) } else { Color::TRANSPARENT })
                    .hover_fill(c(t.sel))
                    .press_fill(c(t.sel))
                    .hover_motion(ease(0.12), ease(0.12))
                    .press_scale(bt::PRESS_SCALE)
                    .press_motion(ease_out(0.12), ease_out(0.12)),
            )
            .on_press_tx(|s: &mut DockState, tx: &mut Tx| s.set_toast("Adding widgets is coming soon", tx)),
        )
        .child(sep())
        .child(clock)
        // `.dock-close { margin-left: auto }`: a spacer, and the close button pulled back over the
        // gap the spacer adds.
        .child(spacer())
        .child(close.ml(-bt::GAP))
}

/// `.dock-tool`: `.on`, hover and `:active` fill
/// `--sel` (120 ms ease); press scales to .97 (120 ms `--ease-out`).
fn tool(s: &DockState, key: &'static str, tile: Option<El>, label: &'static str, on: bool, t: &Theme) -> El {
    let lit = on || s.is_kbd_focused(key);
    let mut b = row()
        .label(label)
        .h(bt::TOOL_HEIGHT)
        .pl(bt::TOOL_PAD_LEFT)
        .pr(bt::TOOL_PAD_RIGHT)
        .gap(bt::TOOL_GAP)
        .center_y()
        .radius(bt::TOOL_RADIUS)
        .fill(if lit { c(t.sel) } else { Color::TRANSPARENT })
        .hover_fill(c(t.sel))
        .press_fill(c(t.sel))
        .hover_motion(ease(0.12), ease(0.12))
        .press_scale(bt::PRESS_SCALE)
        .press_motion(ease_out(0.12), ease_out(0.12));
    if let Some(tile) = tile {
        b = b.child(tile);
    }
    kbd(key, b.child(text(label).font(row_font(bt::TOOL_SIZE, 400)).color(c(t.text))))
}

/// `.dock-close` / `.dock-icon-btn`: square, `--text-2`; hover `--sel` and `--text`.
fn icon_button(s: &DockState, key: impl Into<String>, size: f32, glyph: &'static rune::Icon, glyph_size: f32, color: Color, t: &Theme) -> El {
    let key = key.into();
    let lit = s.is_kbd_focused(&key);
    kbd(
        key,
        row()
            .size(size, size)
            .radius(bt::ICON_BTN_RADIUS)
            .center()
            .fill(if lit { c(t.sel) } else { Color::TRANSPARENT })
            .hover_group()
            .hover_fill(c(t.sel))
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .child(icon(glyph, glyph_size).color(if lit { c(t.text) } else { color }).group_color(c(t.text))),
    )
}

// ------------------------------------------------------------------ widget frame

fn widget(s: &DockState, t: &Theme, id: WidgetId) -> El {
    let setup = id == WidgetId::Focus;
    let pos = s.widget_pos(id);
    let size = *s.geometry.size.get(id);
    let overlay = s.mode == DockMode::Overlay;
    let resting = !overlay;
    let pinned = *s.pinned.get(id);
    let hovered = s.hovered == Some(id);

    // `.dock-widget:hover` wins over `.resting` (later in dock.css).
    let (border, shadows): (Color, Vec<rune::Shadow>) = if hovered {
        (c(t.text_at(22.0)), dt::SHADOW_HOVER.iter().map(shadow).collect())
    } else if resting {
        (c(t.border), vec![shadow(&dt::SHADOW_RESTING)])
    } else {
        (c(t.border), dt::SHADOW.iter().map(shadow).collect())
    };

    let title = text(id.title())
        .key(format!("{}-title", id.key()))
        .font(row_font(wt::TITLE_SIZE, 400))
        .color(c(t.text_2))
        .group_color(c(t.text))
        .group_motion(Anim::INSTANT, Anim::INSTANT);
    let lead = match id {
        WidgetId::Focus => row()
            .gap(wt::HEAD_GAP)
            .grow(1.0)
            .center_y()
            .child(el().size(wt::HEAD_ICON, wt::HEAD_ICON).pixels(&assets::images().focus))
            .child(title.grow(1.0)),
        WidgetId::Clipboard => row()
            .key("clipboard-label")
            .gap(wt::CLIPBOARD_LABEL_GAP)
            .grow(1.0)
            .min_w(0.0)
            .center_y()
            .child(icon(&CLIPBOARD, bt::CLIPBOARD_ICON_BOX))
            .child(title.grow(1.0).help("Ctrl+Shift+V toggles Clipboard")),
    };
    let pin_key = format!("{}-pin", id.key());
    let pin_lit = s.is_kbd_focused(&pin_key);
    let pin_color = if pinned { c(ACCENT) } else { c(t.text_2) };
    let pin_hover_color = if pinned { pin_color } else { c(t.text) };
    let pin = kbd(
        pin_key,
        row()
            .label(if pinned { format!("Unpin {}", id.title()) } else { format!("Pin {}", id.title()) })
            .help(if pinned { "Unpin" } else { "Pin. Keeps it on screen after you close the dock" })
            .size(wt::HEAD_BTN, wt::HEAD_BTN)
            .radius(bt::ICON_BTN_RADIUS)
            .center()
            .fill(if pin_lit { c(t.sel) } else { Color::TRANSPARENT })
            .hover_group()
            .hover_fill(c(t.sel))
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .child(icon(&PIN, wt::PIN_ICON).color(if pin_lit { pin_hover_color } else { pin_color }).group_color(pin_hover_color)),
    )
    .on_press_tx(move |s: &mut DockState, tx: &mut Tx| s.toggle_pin(id, tx));
    let mut actions = row().center_y().child(pin);
    if overlay {
        let close_glyph = if setup { &FOCUS_CLOSE } else { &XMARK };
        actions = actions.child(
            icon_button(s, format!("{}-close", id.key()), wt::HEAD_BTN, close_glyph, 15.0, c(t.text_2), t)
                .label(format!("Close {}", id.title()))
                .help("Close widget")
                .on_press(move |s: &mut DockState| s.toggle_open(id)),
        );
    }
    let head = row()
        .key(format!("{}-head", id.key()))
        .h(wt::HEAD_HEIGHT)
        .pl(wt::HEAD_PAD_LEFT)
        .pr(wt::HEAD_PAD_RIGHT)
        .gap(wt::HEAD_GAP)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], c(t.sep))
        .border_layout()
        .cursor(if matches!(s.gesture, Some(crate::state::Gesture::Move { .. })) { Cursor::Grabbing } else { Cursor::Grab })
        .group_opacity(if resting { 0.0 } else { 1.0 }, 1.0)
        .group_motion(ease(dt::HEAD_FADE_MS as f32 / 1000.0), ease(dt::HEAD_FADE_MS as f32 / 1000.0))
        .on_drag(move |s: &mut DockState, d: &mut Drag, _: &mut Tx| s.drag_head(id, d))
        .child(lead)
        .child(actions);

    let mut body = col().key(format!("{}-body", id.key()));
    body = if setup {
        body.pt(wt::SETUP_PAD_TOP).pr(wt::SETUP_PAD_RIGHT).pb(wt::SETUP_PAD_BOTTOM).pl(wt::SETUP_PAD_LEFT)
    } else {
        body.padding(wt::BODY_PAD)
    };
    body = body.child(match id {
        WidgetId::Focus => widgets::setup(s, t),
        WidgetId::Clipboard => widgets::clipboard(s, t),
    });
    if size.h.is_some() {
        body = body.grow(1.0).min_h(0.0).scroll(ScrollSpec::default());
    }

    let mut w = col()
        .key(id.key())
        .label(id.title())
        .absolute(pos.x, pos.y)
        .w(size.w)
        .min_w(wt::MIN_WIDTH)
        .radius(wt::RADIUS)
        .fill(c(t.bg))
        .border(1.0, border)
        .border_layout()
        .hover_group()
        .on_hover_change(move |s: &mut DockState, h: bool, _: &mut Tx| {
            if h {
                s.hovered = Some(id);
            } else if s.hovered == Some(id) {
                s.hovered = None;
            }
        })
        .on_layout(move |s: &mut DockState, r| {
            *s.rects.get_mut(id) = Some(r);
            if setup {
                s.focus_menu = false;
                s.focus_keyboard = false;
            }
        })
        .on_background_press(|_: &mut DockState| {})
        .child(head)
        .child(body);
    for sh in shadows {
        w = w.box_shadow(sh);
    }
    if let Some(h) = size.h {
        w = w.h(h);
    }
    // Overlay mode: the backdrop already takes the whole screen. Pinned: only pinned widgets.
    if overlay || pinned {
        w = w.hit();
    }
    if overlay {
        w = w.child(
            el().key(format!("{}-resize", id.key()))
                .pin(None, None, Some(0.0), Some(0.0))
                .size(wt::RESIZE_GRIP, wt::RESIZE_GRIP)
                .cursor(Cursor::ResizeNwse)
                .on_drag(move |s: &mut DockState, d: &mut Drag, _: &mut Tx| {
                    s.drag_grip(id, d);
                    if d.phase == Phase::Down {
                        s.front(id);
                    }
                }),
        );
    }
    w
}

// ------------------------------------------------------------------ toast

fn toast_view(t: &Theme, msg: &str) -> El {
    row()
        .key("dock-toast-row")
        .animated_changes()
        .pin(Some(0.0), None, Some(0.0), Some(tt::BOTTOM))
        .justify_center()
        .child(
            row()
                .key("dock-toast")
                .role("status")
                .py(tt::PAD_Y)
                .px(tt::PAD_X)
                .radius(tt::RADIUS)
                .fill(c(t.panel))
                .border(1.0, c(t.border))
                .border_layout()
                .box_shadow(shadow(&tt::SHADOW))
                .transition(Transition::opacity())
                .transition_motion(ease(tt::FADE_MS as f32 / 1000.0), Anim::INSTANT)
                .child(text(msg).font(row_font(tt::SIZE, 400)).color(c(t.text))),
        )
}
