//! Window rules from `electron/focus.cjs:216-305` that the `app` crate applies to the three Focus
//! windows. Pure geometry and bookkeeping; the host does the window calls.
//!
//! | window  | size                        | level / focus                                   | input |
//! |---------|-----------------------------|-------------------------------------------------|-------|
//! | bar     | 380 × 260, primary display  | `floating`, shown inactive, focusable           | only while [`crate::FocusBar::inside`] (`BarMouse`) |
//! | glow    | bounds of display under cursor | `screen-saver`, shown inactive, not focusable | none |
//! | blocked | bounds of display under cursor | `screen-saver`, shown and focused, not movable | all |
//!
//! All three are frameless, transparent, not resizable, without shadow and not in the taskbar.

/// A display's work area (or bounds) in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// `ensureBar` / `syncBar` (focus.cjs:244-262): centred on the primary work area, 12 pt down.
pub fn bar_home(work_area: Area) -> (f32, f32) {
    let x = ((work_area.x + (work_area.w - crate::bar::WINDOW_SIZE.0) / 2.0) + 0.5).floor();
    (x, work_area.y + app_core::tokens::focus::bar::WINDOW_TOP_OFFSET)
}

/// A persisted session shows its bar this long after start (focus.cjs:543).
pub const RESTORE_SHOW_DELAY_MS: i64 = 1500;

/// Whether the user has moved the bar this run (`barMoved`): once moved, it stays put when shown
/// again until the app restarts.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BarPlacement {
    moved: bool,
}

impl BarPlacement {
    /// The bar window was moved (a `MoveBar` action, or the OS `moved` event).
    pub fn mark_moved(&mut self) {
        self.moved = true;
    }

    pub fn moved(&self) -> bool {
        self.moved
    }

    /// Where to put a hidden bar before showing it: home, unless the user moved it.
    pub fn position_on_show(&self, primary_work_area: Area) -> Option<(f32, f32)> {
        (!self.moved).then(|| bar_home(primary_work_area))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_is_centred() {
        let wa = Area { x: 0.0, y: 0.0, w: 1440.0, h: 860.0 };
        assert_eq!(bar_home(wa), (530.0, 12.0));
        let mut p = BarPlacement::default();
        assert_eq!(p.position_on_show(wa), Some((530.0, 12.0)));
        p.mark_moved();
        assert_eq!(p.position_on_show(wa), None);
    }
}
