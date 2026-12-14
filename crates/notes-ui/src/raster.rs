//! Small images the editor sets in the text as inline images: the task checkbox, and an empty image
//! that hides Markdown markers. Drawn on the CPU (a few hundred pixels) and cached by look.

use std::cell::RefCell;
use std::collections::HashMap;

use app_core::tokens::Rgba;
use rune::Pixels;

/// Signed distance from `(x, y)` to a rounded rectangle (negative inside).
fn sd_round_rect(x: f32, y: f32, rect: [f32; 4], r: f32) -> f32 {
    let [x0, y0, x1, y1] = rect;
    let (cx, cy) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
    let (hw, hh) = ((x1 - x0) * 0.5 - r, (y1 - y0) * 0.5 - r);
    let (dx, dy) = ((x - cx).abs() - hw, (y - cy).abs() - hh);
    let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
    outside + dx.max(dy).min(0.0) - r
}

fn coverage(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// Source-over of straight-alpha `c` with coverage `a` onto `dst` (straight alpha, sRGB bytes).
fn blend(dst: &mut [u8], c: Rgba, a: f32) {
    let sa = (c.a * a).clamp(0.0, 1.0);
    if sa <= 0.0 {
        return;
    }
    let da = dst[3] as f32 / 255.0;
    let oa = sa + da * (1.0 - sa);
    let src = [c.r, c.g, c.b];
    for i in 0..3 {
        let d = dst[i] as f32 / 255.0;
        let v = (src[i] * sa + d * da * (1.0 - sa)) / oa.max(1e-6);
        dst[i] = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    }
    dst[3] = (oa * 255.0 + 0.5) as u8;
}

/// Geometry of a task checkbox image in points: `width` x `height`, with the 14 pt box at `box_x`
/// and its centre `center_y` from the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxGeom {
    pub width: f32,
    pub height: f32,
    pub box_x: f32,
    pub center_y: f32,
}

/// The checkbox of notes.css:1271-1299: 14 x 14, radius 4, 1.5 px border in the note accent;
/// checked, an accent fill inside a 2 px ring of `--bg` (`box-shadow: inset 0 0 0 2px var(--bg)`).
pub fn checkbox(g: BoxGeom, checked: bool, accent: Rgba, bg: Rgba, scale: f32) -> Pixels {
    use app_core::tokens::notes::editor::{CHECKBOX, CHECKBOX_BORDER, CHECKBOX_CHECKED_INSET, CHECKBOX_RADIUS};
    let w = (g.width * scale).ceil().max(1.0) as u32;
    let h = (g.height * scale).ceil().max(1.0) as u32;
    let mut px = vec![0u8; (w * h * 4) as usize];
    let s = scale;
    let x0 = (g.box_x * s).round();
    let y0 = ((g.center_y - CHECKBOX * 0.5) * s).round();
    let outer = [x0, y0, x0 + CHECKBOX * s, y0 + CHECKBOX * s];
    let b = CHECKBOX_BORDER * s;
    let inner = [outer[0] + b, outer[1] + b, outer[2] - b, outer[3] - b];
    let r = CHECKBOX_RADIUS * s;
    let ins = CHECKBOX_CHECKED_INSET * s;
    let core = [inner[0] + ins, inner[1] + ins, inner[2] - ins, inner[3] - ins];
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let i = ((y * w + x) * 4) as usize;
            let p = &mut px[i..i + 4];
            let d_out = sd_round_rect(fx, fy, outer, r);
            let d_in = sd_round_rect(fx, fy, inner, (r - b).max(0.0));
            let ring = coverage(d_out) * (1.0 - coverage(d_in));
            if checked {
                // padding box: bg ring, then accent core
                blend(p, bg, coverage(d_in));
                blend(p, accent, coverage(sd_round_rect(fx, fy, core, (r - b - ins).max(0.0))));
            }
            blend(p, accent, ring);
        }
    }
    let pixels = Pixels::new();
    pixels.set(w, h, px);
    pixels
}

/// Cuts `radius`-pixel rounded corners into straight-alpha RGBA `rgba` (`w` x `h`), anti-aliased.
pub fn round_corners(rgba: &mut [u8], w: u32, h: u32, radius: f32) {
    let r = radius.min(w as f32 * 0.5).min(h as f32 * 0.5).max(0.0);
    if r <= 0.0 || rgba.len() != (w as usize) * (h as usize) * 4 {
        return;
    }
    let rect = [0.0, 0.0, w as f32, h as f32];
    let n = r.ceil() as u32;
    for y in (0..n.min(h)).chain(h.saturating_sub(n).max(n.min(h))..h) {
        for x in (0..n.min(w)).chain(w.saturating_sub(n).max(n.min(w))..w) {
            let a = coverage(sd_round_rect(x as f32 + 0.5, y as f32 + 0.5, rect, r));
            let i = ((y * w + x) * 4 + 3) as usize;
            rgba[i] = (f32::from(rgba[i]) * a + 0.5) as u8;
        }
    }
}

/// A 1 x 1 transparent image: an inline image of it takes only the room it is given.
pub fn clear() -> Pixels {
    let p = Pixels::new();
    p.set(1, 1, vec![0, 0, 0, 0]);
    p
}

/// `hr`: a `width` x `height` point image, clear but for a 1 px line in `color` at `y`.
pub fn hline(width: f32, height: f32, y: f32, color: Rgba, scale: f32) -> Pixels {
    let w = (width * scale).ceil().max(1.0) as u32;
    let h = (height * scale).ceil().max(1.0) as u32;
    let mut px = vec![0u8; (w * h * 4) as usize];
    let y0 = (y * scale).round() as u32;
    let rows = scale.round().max(1.0) as u32;
    for row in y0..(y0 + rows).min(h) {
        for x in 0..w {
            let i = ((row * w + x) * 4) as usize;
            blend(&mut px[i..i + 4], color, 1.0);
        }
    }
    let p = Pixels::new();
    p.set(w, h, px);
    p
}

/// Geometry of a list marker image in points, its box plus its bleed on every side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BulletGeom {
    pub width: f32,
    pub height: f32,
    /// Rune's own marker dot under the image, `[x, y, side]` in device px from the image's top
    /// left: covered with the page colour so only this marker shows.
    pub cover: [f32; 3],
    /// The marker's centre and size (diameter, or side for the square).
    pub center: [f32; 2],
    pub size: f32,
    /// Ring width of the hollow circle.
    pub stroke: f32,
    /// Nesting level: 0 disc, 1 circle, 2+ square (Chromium's `disc`, `circle`, `square`).
    pub level: u8,
}

/// A bullet as Chromium draws `ul`, `ul ul` and `ul ul ul` markers, over a page-coloured patch
/// hiding the marker Rune draws for the line (which sits elsewhere and has no hollow circle).
pub fn bullet(g: BulletGeom, color: Rgba, bg: Rgba, scale: f32) -> Pixels {
    let w = (g.width * scale).ceil().max(1.0) as u32;
    let h = (g.height * scale).ceil().max(1.0) as u32;
    let mut px = vec![0u8; (w * h * 4) as usize];
    let s = scale;
    let [cx, cy] = [g.center[0] * s, g.center[1] * s];
    let r = g.size * 0.5 * s;
    let stroke = g.stroke * s;
    let [kx, ky, kd] = g.cover;
    let pad = 1.5;
    let cover = [kx - pad, ky - pad, kx + kd + pad, ky + kd + pad];
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let i = ((y * w + x) * 4) as usize;
            let p = &mut px[i..i + 4];
            if fx >= cover[0] && fx < cover[2] && fy >= cover[1] && fy < cover[3] {
                blend(p, bg, 1.0);
            }
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let a = match g.level {
                0 => coverage(d - r),
                1 => coverage(d - r) * (1.0 - coverage(d - (r - stroke))),
                _ => coverage(sd_round_rect(fx, fy, [cx - r, cy - r, cx + r, cy + r], 0.0)),
            };
            blend(p, color, a);
        }
    }
    let pixels = Pixels::new();
    pixels.set(w, h, px);
    pixels
}

/// Look of a cached checkbox: every input that changes its pixels.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BoxKey {
    checked: bool,
    accent: [u8; 4],
    bg: [u8; 4],
    geom: [u32; 4],
    scale: u32,
}

/// Images reused across view builds. Bounded: a key is a theme, accent, zoom and scale, so a
/// session holds a handful; it is cleared past 64 entries.
#[derive(Default)]
pub struct RasterCache {
    boxes: RefCell<HashMap<BoxKey, Pixels>>,
    bullets: RefCell<HashMap<(Vec<u32>, [u8; 4], [u8; 4]), Pixels>>,
    clear: RefCell<Option<Pixels>>,
}

impl RasterCache {
    pub fn bullet(&self, g: BulletGeom, color: Rgba, bg: Rgba, scale: f32) -> Pixels {
        let geom = [g.width, g.height, g.cover[0], g.cover[1], g.cover[2], g.center[0], g.center[1], g.size, g.stroke, f32::from(g.level), scale];
        let key = (geom.iter().map(|v| v.to_bits()).collect::<Vec<u32>>(), color.to_u8(), bg.to_u8());
        let mut map = self.bullets.borrow_mut();
        if map.len() > 64 {
            map.clear();
        }
        map.entry(key).or_insert_with(|| bullet(g, color, bg, scale)).clone()
    }

    pub fn checkbox(&self, g: BoxGeom, checked: bool, accent: Rgba, bg: Rgba, scale: f32) -> Pixels {
        let key = BoxKey {
            checked,
            accent: accent.to_u8(),
            bg: bg.to_u8(),
            geom: [g.width.to_bits(), g.height.to_bits(), g.box_x.to_bits(), g.center_y.to_bits()],
            scale: scale.to_bits(),
        };
        let mut map = self.boxes.borrow_mut();
        if map.len() > 64 {
            map.clear();
        }
        map.entry(key).or_insert_with(|| checkbox(g, checked, accent, bg, scale)).clone()
    }

    pub fn clear_image(&self) -> Pixels {
        self.clear.borrow_mut().get_or_insert_with(clear).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_has_ring_and_fill() {
        let g = BoxGeom { width: 21.0, height: 27.0, box_x: 0.0, center_y: 13.5 };
        let p = checkbox(g, true, Rgba::hex(0x0078d4), Rgba::hex(0x191919), 2.0);
        let (w, h, rgba) = p.to_rgba().expect("pixels");
        assert_eq!((w, h), (42, 54));
        let at = |x: u32, y: u32| &rgba[((y * w + x) * 4) as usize..((y * w + x) * 4 + 4) as usize];
        // centre of the box is accent
        assert_eq!(at(14, 27)[..3], [0x00, 0x78, 0xd4]);
        // right margin is transparent
        assert_eq!(at(40, 27)[3], 0);
        let empty = checkbox(g, false, Rgba::hex(0x0078d4), Rgba::hex(0x191919), 2.0);
        let (_, _, e) = empty.to_rgba().expect("pixels");
        assert_eq!(e[((27 * w + 14) * 4 + 3) as usize], 0, "unchecked centre is clear");
    }
}
