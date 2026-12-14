//! Window layouts (`windowLayouts.tsx`): the 18 Window Management commands and their icon.

/// One layout: id as `helper.ps1` `RC.Snap` knows it, the title, the filled region as fractions
/// `[x, y, w, h]` of the little screen, and the extra search keywords.
pub struct Layout {
    pub id: &'static str,
    pub title: &'static str,
    pub rect: [f32; 4],
    pub keywords: &'static [&'static str],
}

const T: f32 = 1.0 / 3.0;

/// `WINDOW_LAYOUTS`, in order.
pub const WINDOW_LAYOUTS: [Layout; 18] = [
    Layout { id: "left-half", title: "Left Half", rect: [0.0, 0.0, 0.5, 1.0], keywords: &["split"] },
    Layout { id: "right-half", title: "Right Half", rect: [0.5, 0.0, 0.5, 1.0], keywords: &["split"] },
    Layout { id: "top-half", title: "Top Half", rect: [0.0, 0.0, 1.0, 0.5], keywords: &[] },
    Layout { id: "bottom-half", title: "Bottom Half", rect: [0.0, 0.5, 1.0, 0.5], keywords: &[] },
    Layout { id: "maximize", title: "Maximize", rect: [0.0, 0.0, 1.0, 1.0], keywords: &["fullscreen", "fill"] },
    Layout { id: "almost-maximize", title: "Almost Maximize", rect: [0.07, 0.07, 0.86, 0.86], keywords: &["large"] },
    Layout { id: "center", title: "Center", rect: [0.25, 0.22, 0.5, 0.56], keywords: &["middle"] },
    Layout { id: "first-third", title: "First Third", rect: [0.0, 0.0, T, 1.0], keywords: &["left"] },
    Layout { id: "center-third", title: "Center Third", rect: [T, 0.0, T, 1.0], keywords: &["middle"] },
    Layout { id: "last-third", title: "Last Third", rect: [2.0 * T, 0.0, T, 1.0], keywords: &["right"] },
    Layout { id: "first-two-thirds", title: "First Two Thirds", rect: [0.0, 0.0, 2.0 * T, 1.0], keywords: &["left"] },
    Layout { id: "last-two-thirds", title: "Last Two Thirds", rect: [T, 0.0, 2.0 * T, 1.0], keywords: &["right"] },
    Layout { id: "top-left", title: "Top Left Quarter", rect: [0.0, 0.0, 0.5, 0.5], keywords: &["corner"] },
    Layout { id: "top-right", title: "Top Right Quarter", rect: [0.5, 0.0, 0.5, 0.5], keywords: &["corner"] },
    Layout { id: "bottom-left", title: "Bottom Left Quarter", rect: [0.0, 0.5, 0.5, 0.5], keywords: &["corner"] },
    Layout { id: "bottom-right", title: "Bottom Right Quarter", rect: [0.5, 0.5, 0.5, 0.5], keywords: &["corner"] },
    Layout { id: "restore", title: "Restore", rect: [0.18, 0.18, 0.64, 0.64], keywords: &["unmaximize", "normal"] },
    Layout { id: "minimize", title: "Minimize", rect: [0.2, 0.78, 0.6, 0.14], keywords: &["hide"] },
];

/// The filled rectangle of the icon, in the 16 x 16 box: `(x, y, w, h)`.
/// `x = 1 + rx * 14 + 0.75`, `w = max(1, rw * 14 - 1.5)` (`WindowIcon`).
pub fn icon_fill(id: &str) -> [f32; 4] {
    const S: f32 = 14.0;
    let [x, y, w, h] = WINDOW_LAYOUTS.iter().find(|l| l.id == id).map_or([0.0, 0.0, 1.0, 1.0], |l| l.rect);
    [1.0 + x * S + 0.75, 1.0 + y * S + 0.75, (w * S - 1.5).max(1.0), (h * S - 1.5).max(1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eighteen_layouts_in_the_documented_order() {
        let ids: Vec<&str> = WINDOW_LAYOUTS.iter().map(|l| l.id).collect();
        assert_eq!(ids.len(), 18);
        assert_eq!(&ids[..4], ["left-half", "right-half", "top-half", "bottom-half"]);
        assert_eq!(ids[17], "minimize");
    }

    #[test]
    fn icon_fill_matches_the_svg_maths() {
        let [x, y, w, h] = icon_fill("left-half");
        assert_eq!((x, y, w, h), (1.75, 1.75, 5.5, 12.5));
        let [_, _, w, _] = icon_fill("minimize");
        assert!((w - 6.9).abs() < 1e-4);
        // an unknown id fills the whole screen
        assert_eq!(icon_fill("nope"), icon_fill("maximize"));
    }
}
