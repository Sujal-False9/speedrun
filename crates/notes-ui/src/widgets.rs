//! Small pieces shared by the Notes views: text styles, keycaps, icon buttons.

use app_core::tokens::launcher::keycap as kc;
use rune::{icon, row, text, Color, El, Icon, TextStyle};

use crate::palette::Palette;

/// `TextStyle` from a CSS size and weight in `--font` (Inter).
pub fn font(size: f32, weight: u16) -> TextStyle {
    TextStyle::new(size, f32::from(weight))
}

/// `--mono`.
pub fn mono(size: f32, weight: u16) -> TextStyle {
    TextStyle::new(size, f32::from(weight)).mono()
}

/// One `.kbd` keycap; `None` draws the return glyph.
pub fn keycap(p: &Palette, label: Option<&str>) -> El {
    let cap = row()
        .h(kc::HEIGHT)
        .min_w(kc::MIN_WIDTH)
        .radius(kc::RADIUS)
        .border(kc::BORDER, p.keycap_border)
        .center();
    match label {
        Some(l) => cap.px(kc::PAD_X).child(text(l.to_string()).font(font(kc::SIZE, kc::WEIGHT)).color(p.keycap_text)),
        None => cap.child(icon(&crate::icons::RETURN, kc::GLYPH).color(p.keycap_text)),
    }
}

/// `.shortcut`: the keycaps of a combo, 4 apart.
pub fn shortcut(p: &Palette, combo: &str) -> El {
    let mut r = row().gap(kc::GAP).center_y();
    for k in crate::actions::keycaps(combo) {
        r = r.child(keycap(p, k.as_deref()));
    }
    r
}

/// A square icon button: `size` box, `radius`, glyph `glyph` in `color`, `--sel` on hover.
pub fn icon_button(key: &str, label: &str, ic: &'static Icon, size: f32, radius: f32, glyph: f32, color: Color, hover: Color) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .size(size, size)
        .radius(radius)
        .center()
        .hover_fill(hover)
        .child(icon(ic, glyph).color(color))
}
