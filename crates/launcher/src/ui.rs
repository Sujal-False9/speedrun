//! Small widgets: text helpers, keycaps, tiles and icons (`ui.tsx`, `index.css`).

use app_core::tokens::{Rgba, launcher as tk};
use rune::tok::TextStyle;
use rune::{Color, El, Icon, Pixels, Shadow, SurfaceFit, el, icon, row, text};

use crate::icons::{RETURN_GLYPH, RAYCAST_LOGO};
use crate::theme::{Pal, color};
use crate::windows::icon_fill;

/// A one-line label.
pub fn label(s: impl Into<String>, style: TextStyle, c: Color) -> El {
    text(s).font(style).color(c)
}

/// A one-line label that ends in an ellipsis instead of wrapping.
pub fn ellipsis(s: impl Into<String>, style: TextStyle, c: Color) -> El {
    text(s).font(style).color(c).truncate()
}

/// `ui.tsx` `LABELS`.
pub(crate) fn key_label(k: &str) -> String {
    match k {
        "ctrl" => "Ctrl".into(),
        "shift" => "Shift".into(),
        "alt" => "Alt".into(),
        "win" => "\u{229e}".into(),
        "backspace" => "\u{232b}".into(),
        "space" => "Space".into(),
        "tab" => "Tab".into(),
        "escape" => "Esc".into(),
        other => other.to_uppercase(),
    }
}

/// One `.kbd` key cap: outlined, no fill, 20 x 20 at least.
pub fn keycap(p: &Pal, k: &str, weight: u16) -> El {
    let glyph = k == "enter";
    let content = if glyph {
        icon(&RETURN_GLYPH, tk::keycap::GLYPH).color(p.keycap_text)
    } else {
        text(key_label(k)).font(crate::theme::ui(tk::keycap::SIZE, weight).lh(tk::keycap::SIZE)).color(p.keycap_text)
    };
    row()
        .min_w(tk::keycap::MIN_WIDTH)
        .h(tk::keycap::HEIGHT)
        .px(if glyph { 0.0 } else { tk::keycap::PAD_X })
        .radius(tk::keycap::RADIUS)
        .border(tk::keycap::BORDER, p.keycap_border)
        .border_layout()
        .center()
        .child(content)
}

/// `Shortcut`: one cap per `+` part (`ctrl+shift+c`, `enter`, `tab`).
pub fn shortcut(p: &Pal, combo: &str, gap: f32, weight: u16) -> El {
    let mut r = row().gap(gap).center_y();
    for k in combo.split('+') {
        r = r.child(keycap(p, k, weight));
    }
    r
}

/// The sheen of `.tile`: white at 22% fading out at 60% of the height.
fn sheen() -> [(f32, Color); 3] {
    let top = color(tk::tile::SHEEN_TOP);
    let clear = color(Rgba::white(0.0));
    [(0.0, top), (tk::tile::SHEEN_STOP, clear), (1.0, clear)]
}

fn tile_box(size: f32, radius: f32, fill: Color) -> El {
    let ring = tk::tile::RING;
    let drop = tk::tile::DROP;
    el().size(size, size)
        .radius(radius)
        .fill(fill)
        .linear_gradient(std::f32::consts::PI, sheen())
        .box_shadow(Shadow { x: ring.dx, y: ring.dy, blur: ring.blur, spread: ring.spread, color: color(ring.color), inset: true })
        .box_shadow(Shadow { x: drop.dx, y: drop.dy, blur: drop.blur, spread: 0.0, color: color(drop.color), inset: false })
        .center()
}

/// `<Tile icon color />`: a coloured square with a white glyph.
pub fn tile(glyph: &'static Icon, c: Rgba, size: f32) -> El {
    let radius = if size < tk::tile::SIZE { tk::tile::FOOTER_RADIUS } else { tk::tile::RADIUS };
    tile_box(size, radius, color(c)).child(icon(glyph, tk::tile::GLYPH).color(Color::WHITE))
}

/// `<AppTile>` for an app without an icon: the sheen over nothing (the inline gradient loses to
/// the class's `!important` background-image), with the first letter.
pub fn letter_tile(ch: char) -> El {
    tile_box(tk::tile::SIZE, tk::tile::RADIUS, Color::TRANSPARENT).child(
        text(ch.to_string()).font(crate::theme::ui(tk::tile::APP_LETTER_SIZE, tk::tile::APP_LETTER_WEIGHT)).color(Color::WHITE),
    )
}

/// `<ImageTile src>`: a PNG at `size` x `size`. The Notes artwork is cropped (`object-fit: cover`,
/// `scale(1.18)`) so the T tile fills the row icon.
pub fn image_tile(px: &Pixels, size: f32, notes: bool) -> El {
    let e = el().size(size, size).pixels_fit(px, SurfaceFit::Fit);
    if notes { el().size(size, size).clip_soft(0.0).child(e.scale(NOTES_FIT_SCALE)) } else { e }
}

/// The Notes artwork is not square, so Fit leaves it smaller than the Electron cover + scale(1.18):
/// measured on the reference shot (42 px against 32 px at 2x).
const NOTES_FIT_SCALE: f32 = 42.0 / 32.0;

/// A file or application icon at 22 x 22.
pub fn pixels_icon(px: &Pixels, size: f32) -> El {
    el().size(size, size).pixels_fit(px, SurfaceFit::Fit)
}

/// `<WindowIcon layout>`: a little screen with the target region filled.
pub fn window_icon(p: &Pal, layout: &str) -> El {
    let [x, y, w, h] = icon_fill(layout);
    let outline = el().absolute(0.0, 0.0).size(16.0, 16.0).radius(3.25).border(1.5, p.text_2.alpha(p.text_2.a * 0.55));
    let fill = el().absolute(x, y).size(w, h).radius(1.2).fill(p.text_2);
    el().size(tk::tile::SIZE, tk::tile::SIZE).center().child(el().size(16.0, 16.0).child(outline).child(fill))
}

/// The Raycast mark in the search bar.
pub fn raycast_logo(p: &Pal, size: f32) -> El {
    icon(&RAYCAST_LOGO, size).color(p.text_2)
}
