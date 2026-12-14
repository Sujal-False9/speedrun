//! Focus tokens from `src/focus/focus.css` (final values) and `electron/focus.cjs`: the launcher
//! forms, the Focus Bar, the screen glow and the block page.
//!
//! The Focus Bar, glow and block page are always dark: their colours are literals in the CSS and do
//! not follow the theme.

use super::color::{Rgba, Shadow};

// ------------------------------------------------------------------ launcher forms

pub mod form {
    /// `.form { padding: 22px 24px 28px 0; gap: 16px }`.
    pub const PAD_TOP: f32 = 22.0;
    pub const PAD_RIGHT: f32 = 24.0;
    pub const PAD_BOTTOM: f32 = 28.0;
    pub const PAD_LEFT: f32 = 0.0;
    pub const GAP: f32 = 16.0;
    /// `.form-row { grid-template-columns: 200px minmax(0, 1fr); column-gap: 16px; padding-right: 120px }`.
    pub const LABEL_COL_W: f32 = 200.0;
    pub const COLUMN_GAP: f32 = 16.0;
    pub const ROW_PAD_RIGHT: f32 = 120.0;
    /// `.form-label { text-align: right; font-size: 14px; font-weight: 500; color: --text-2 }`;
    /// `.form-row.top .form-label { padding-top: 10px }`.
    pub const LABEL_SIZE: f32 = 14.0;
    pub const LABEL_WEIGHT: u16 = 500;
    pub const LABEL_TOP_PAD: f32 = 10.0;
    /// `.form-hint { margin: 7px 2px 0; font-size: 12.5px; line-height: 1.45; color: --text-3 }`.
    pub const HINT_MARGIN_TOP: f32 = 7.0;
    pub const HINT_MARGIN_X: f32 = 2.0;
    pub const HINT_SIZE: f32 = 12.5;
    pub const HINT_LINE_HEIGHT: f32 = 1.45;
    /// `.input { min-height: 40px; gap: 8px; padding: 0 12px; border-radius: 7px; font-size: 15px; font-weight: 500 }`;
    /// border `--kbd-border` (focused / open: `--text` @ 55%), fill `--card`, placeholder `--text-3` weight 400.
    pub const INPUT_MIN_HEIGHT: f32 = 40.0;
    pub const INPUT_GAP: f32 = 8.0;
    pub const INPUT_PAD_X: f32 = 12.0;
    pub const INPUT_RADIUS: f32 = 7.0;
    pub const INPUT_SIZE: f32 = 15.0;
    pub const INPUT_WEIGHT: u16 = 500;
    pub const INPUT_FOCUS_BORDER_PERCENT: f32 = 55.0;
    /// `.input input { min-width: 40px; height: 38px }`.
    pub const INNER_INPUT_MIN_WIDTH: f32 = 40.0;
    pub const INNER_INPUT_HEIGHT: f32 = 38.0;
    /// `.textarea { padding: 9px 12px; min-height: 72px; line-height: 1.45 }`.
    pub const TEXTAREA_PAD_Y: f32 = 9.0;
    pub const TEXTAREA_PAD_X: f32 = 12.0;
    pub const TEXTAREA_MIN_HEIGHT: f32 = 72.0;
    pub const TEXTAREA_LINE_HEIGHT: f32 = 1.45;
    /// `.dropdown-list { top: calc(100% + 6px); max-height: 220px; padding: 6px; border-radius: 9px }`,
    /// fill `--panel`, border `--border`, shadow `0 16px 40px rgba(0,0,0,.4), 0 2px 8px rgba(0,0,0,.25)`.
    pub const DROPDOWN_OFFSET: f32 = 6.0;
    pub const DROPDOWN_MAX_HEIGHT: f32 = 220.0;
    pub const DROPDOWN_PAD: f32 = 6.0;
    pub const DROPDOWN_RADIUS: f32 = 9.0;
    /// `.dropdown-item { gap: 10px; min-height: 36px; padding: 0 10px; border-radius: 7px; font-size: 14.5px; font-weight: 500 }`.
    pub const DROPDOWN_ITEM_GAP: f32 = 10.0;
    pub const DROPDOWN_ITEM_MIN_HEIGHT: f32 = 36.0;
    pub const DROPDOWN_ITEM_PAD_X: f32 = 10.0;
    pub const DROPDOWN_ITEM_RADIUS: f32 = 7.0;
    pub const DROPDOWN_ITEM_SIZE: f32 = 14.5;
    pub const DROPDOWN_ITEM_WEIGHT: u16 = 500;
    /// `.dropdown-section { padding: 8px 10px 5px; font-size: 13px; font-weight: 500; color: --text-2 }`.
    pub const DROPDOWN_SECTION_PAD_TOP: f32 = 8.0;
    pub const DROPDOWN_SECTION_PAD_X: f32 = 10.0;
    pub const DROPDOWN_SECTION_PAD_BOTTOM: f32 = 5.0;
    pub const DROPDOWN_SECTION_SIZE: f32 = 13.0;
    /// `.dropdown-sep { height: 1px; margin: 5px -6px; background: --sep }`.
    pub const DROPDOWN_SEP_MARGIN_Y: f32 = 5.0;
    pub const DROPDOWN_SEP_MARGIN_X: f32 = -6.0;
    /// `.dropdown-empty { padding: 8px 10px; font-size: 13px; color: --text-2 }`.
    pub const DROPDOWN_EMPTY_PAD_Y: f32 = 8.0;
    pub const DROPDOWN_EMPTY_SIZE: f32 = 13.0;
    /// `.tokens { padding: 6px 8px; min-height: 76px }`, wrapping, aligned to the top.
    pub const TOKENS_PAD_Y: f32 = 6.0;
    pub const TOKENS_PAD_X: f32 = 8.0;
    pub const TOKENS_MIN_HEIGHT: f32 = 76.0;
    pub const TOKENS_INPUT_HEIGHT: f32 = 30.0;
    /// `.token { height: 30px; gap: 7px; padding: 0 6px 0 9px; border-radius: 6px; font-size: 14px; font-weight: 500 }`;
    /// fill `--kbd`, border `--sep`.
    pub const TOKEN_HEIGHT: f32 = 30.0;
    pub const TOKEN_GAP: f32 = 7.0;
    pub const TOKEN_PAD_LEFT: f32 = 9.0;
    pub const TOKEN_PAD_RIGHT: f32 = 6.0;
    pub const TOKEN_RADIUS: f32 = 6.0;
    pub const TOKEN_SIZE: f32 = 14.0;
    pub const TOKEN_WEIGHT: u16 = 500;
    /// `.token button { width / height: 18px; border-radius: 4px }`; `.token-img { 16 x 16 }`.
    pub const TOKEN_REMOVE: f32 = 18.0;
    pub const TOKEN_REMOVE_RADIUS: f32 = 4.0;
    pub const TOKEN_IMG: f32 = 16.0;
    /// `.form-link { min-height: 40px; gap: 10px; font-size: 13.5px; color: --text-2 }` with a button
    /// `height 26, padding 0 9, radius 6, font 12.5/500, border --kbd-border`.
    pub const LINK_MIN_HEIGHT: f32 = 40.0;
    pub const LINK_GAP: f32 = 10.0;
    pub const LINK_SIZE: f32 = 13.5;
    pub const LINK_BTN_HEIGHT: f32 = 26.0;
    pub const LINK_BTN_PAD_X: f32 = 9.0;
    pub const LINK_BTN_RADIUS: f32 = 6.0;
    pub const LINK_BTN_SIZE: f32 = 12.5;
    pub const LINK_BTN_WEIGHT: u16 = 500;
}

// ------------------------------------------------------------------ Focus Bar

pub mod bar {
    use super::{Rgba, Shadow};

    /// focus.cjs `BAR`: the Electron window is 380 x 260 (bar on top, room for the menu, click-through).
    pub const WINDOW_W: f32 = 380.0;
    pub const WINDOW_H: f32 = 260.0;
    /// focus.cjs: centred on the primary work area, 12 px from its top.
    pub const WINDOW_TOP_OFFSET: f32 = 12.0;
    /// `.fbar-stage { padding-top: 10px }`.
    pub const STAGE_PAD_TOP: f32 = 12.0;
    /// Resting size shared by the floating and dock bars.
    pub const WIDTH: f32 = 265.0;
    pub const SPEEDRUN_CONTROLS_WIDTH: f32 = 340.0;
    pub const HEIGHT: f32 = 40.0;
    pub const RADIUS: f32 = 4.0;
    pub const RADIUS_HOVER: f32 = 4.0;
    /// `.fbar { background: #191919; border: 1px solid rgba(255,255,255,.1); color: #f2f2f2 }`.
    pub const BG: Rgba = Rgba::hex(0x191919);
    pub const BORDER: Rgba = Rgba::white(0.10);
    pub const TEXT: Rgba = Rgba::hex(0xf2f2f2);
    /// `.fbar { box-shadow: 0 6px 18px rgba(0,0,0,.45), 0 1px 3px rgba(0,0,0,.35) }`.
    pub const SHADOW: [Shadow; 2] = [Shadow::new(0.0, 6.0, 18.0, Rgba::black(0.45)), Shadow::new(0.0, 1.0, 3.0, Rgba::black(0.35))];
    /// `--fill` per state: the progress fill that sweeps across the bar (`transition: transform 1s linear`).
    pub const FILL_RUNNING: Rgba = Rgba::rgba(85, 198, 145, 0.30);
    /// `.fbar.paused`.
    pub const FILL_PAUSED: Rgba = Rgba::rgba(238, 185, 48, 0.30);
    /// `.fbar.completed`: same green, border `rgba(85,198,145,.55)`.
    pub const FILL_COMPLETED: Rgba = Rgba::rgba(85, 198, 145, 0.30);
    pub const BORDER_COMPLETED: Rgba = Rgba::rgba(85, 198, 145, 0.55);
    /// `.fbar.alert`.
    pub const FILL_ALERT: Rgba = Rgba::rgba(255, 145, 60, 0.32);
    /// `.fbar-row { gap: 4px; padding: 0 8px }`.
    pub const ROW_GAP: f32 = 4.0;
    pub const ROW_PAD_X: f32 = 8.0;
    /// `.fbar-timer { height: 24px; min-width: 50px; padding: 0 7px; border-radius: 4px; font: 400 11.5px mono; letter-spacing: 0 }`;
    /// fill `rgba(255,255,255,.08)`, text `rgba(255,255,255,.55)`.
    pub const TIMER_HEIGHT: f32 = 24.0;
    pub const TIMER_MIN_WIDTH: f32 = 50.0;
    pub const TIMER_PAD_X: f32 = 8.0;
    pub const TIMER_RADIUS: f32 = 4.0;
    pub const TIMER_SIZE: f32 = 11.5;
    pub const SPEEDRUN_TIMER_SIZE: f32 = 12.0;
    pub const TIMER_WEIGHT: u16 = 400;
    pub const TIMER_BG: Rgba = Rgba::white(0.08);
    pub const TIMER_TEXT: Rgba = Rgba::white(0.55);
    /// `.fbar-title { margin-left: 4px; font-size: 12.5px; font-weight: 500 }`, one line, ellipsis.
    /// Shared resting and hover geometry, based on Figma 120:433 and 120:432.
    pub fn dimensions() -> (f32, f32) {
        (WIDTH, HEIGHT)
    }
    pub const CONTROL_PAD_LEFT: f32 = 12.0;
    pub const PAD_LEFT: f32 = 16.0;
    pub const STATUS_STRIPE_WIDTH: f32 = 1.0;
    pub const SPEEDRUN_FILL_EARLY: Rgba = Rgba::rgba(255, 99, 99, 0.30);

    /// Task completion controls the fill amount and the color of the current third.
    pub fn speedrun_fill(done: usize, total: usize) -> (f32, Rgba) {
        let progress = if total == 0 { 0.0 } else { done.min(total) as f32 / total as f32 };
        let color = if progress >= 2.0 / 3.0 {
            FILL_RUNNING
        } else if progress >= 1.0 / 3.0 {
            FILL_PAUSED
        } else {
            SPEEDRUN_FILL_EARLY
        };
        (progress, color)
    }
    pub const PAUSE_WIDTH: f32 = 74.0;
    pub const RESUME_WIDTH: f32 = 86.0;
    pub const DONE_WIDTH: f32 = 97.0;
    pub const PAUSE_ICON_RIGHT: f32 = 8.0;
    pub const CHECK_SIZE: f32 = 12.0;
    pub const GRIP_SIZE: f32 = 16.0;
    pub const GRIP_RIGHT: f32 = 4.0;
    pub const TITLE_MARGIN_LEFT: f32 = 4.0;
    pub const TITLE_SIZE: f32 = 12.5;
    pub const TITLE_WEIGHT: u16 = 500;
    /// The separate task chip under the Speedrun controls (Figma 120:411).
    pub const TASK_CHIP_OFFSET: f32 = 4.0;
    pub const TASK_CHIP_HEIGHT: f32 = 34.0;
    pub const TASK_CHIP_PAD_X: f32 = 12.0;
    pub const TASK_CHIP_GAP: f32 = 8.0;
    pub const TASK_CHIP_BG: Rgba = Rgba::hex(0x2e2e2e);
    pub const TASK_CHIP_ICON: Rgba = Rgba::hex(0xd9d9d9);
    pub const TASK_CHIP_ICON_SIZE: f32 = 16.0;
    pub const TASK_CHIP_ICON_RADIUS: f32 = 4.0;
    pub const TASK_CHIP_ICON_STROKE: f32 = 1.0;
    pub const TASK_CHIP_FONT_SIZE: f32 = 14.0;
    pub const COMPLETE_PAD_LEFT: f32 = 12.0;
    /// `.fbar-btn { height: 24px; gap: 6px; padding: 0 9px 0 11px; border-radius: 4px; font-size: 12.5px; font-weight: 500 }`;
    /// fill `rgba(255,255,255,.09)`, hover `.15`; `.icon` is 24 wide; pressed `scale(0.97)`.
    /// In `.fbar.hover` buttons use radius 2 and weight 400.
    pub const BTN_HEIGHT: f32 = 24.0;
    pub const BTN_GAP: f32 = 8.0;
    pub const BTN_PAD_LEFT: f32 = 12.0;
    pub const BTN_PAD_RIGHT: f32 = 12.0;
    pub const BTN_RADIUS: f32 = 4.0;
    pub const BTN_RADIUS_HOVER_BAR: f32 = 4.0;
    pub const BTN_SIZE: f32 = 12.5;
    pub const BTN_WEIGHT: u16 = 500;
    pub const BTN_WEIGHT_HOVER_BAR: u16 = 400;
    /// Optical centering of Speedrun label glyphs inside the 24-point controls.
    pub const SPEEDRUN_BTN_TEXT_Y: f32 = 1.0;
    pub const BTN_ICON_WIDTH: f32 = 24.0;
    pub const BTN_BG: Rgba = Rgba::white(0.09);
    pub const BTN_BG_HOVER: Rgba = Rgba::white(0.15);
    pub const PRESS_SCALE: f32 = 1.0;
    /// `.fbar-grip { margin-left: auto; width: 18px; height: 24px; color: #f2f2f2 }`: drags the window.
    pub const GRIP_WIDTH: f32 = 18.0;
    pub const GRIP_HEIGHT: f32 = 24.0;
    /// `.fbar-menu { margin-top: 6px; width: 220px; padding: 5px; border-radius: 8px }`; fill `#232323`,
    /// border `rgba(255,255,255,.12)`, shadow `0 16px 40px rgba(0,0,0,.45)`; opens with a 140 ms
    /// fade from `translateY(-4px) scale(0.98)`.
    pub const MENU_MARGIN_TOP: f32 = 8.0;
    pub const MENU_WIDTH: f32 = 220.0;
    pub const MENU_PAD: f32 = 8.0;
    pub const MENU_RADIUS: f32 = 4.0;
    pub const MENU_BG: Rgba = Rgba::hex(0x232323);
    pub const MENU_BORDER: Rgba = Rgba::white(0.12);
    pub const MENU_SHADOW: Shadow = Shadow::new(0.0, 16.0, 40.0, Rgba::black(0.45));
    pub const MENU_ANIM_MS: u32 = 140;
    pub const MENU_ANIM_FROM_Y: f32 = -4.0;
    pub const MENU_ANIM_FROM_SCALE: f32 = 1.0;
    /// `.fbar-menu button { height: 32px; padding: 0 10px; border-radius: 6px; font-size: 13.5px; font-weight: 500 }`;
    /// hover `rgba(255,255,255,.09)`; `.destructive` text `#ff6363`.
    pub const MENU_ITEM_HEIGHT: f32 = 32.0;
    pub const MENU_ITEM_PAD_X: f32 = 12.0;
    pub const MENU_ITEM_RADIUS: f32 = 4.0;
    pub const MENU_ITEM_SIZE: f32 = 13.5;
    pub const MENU_ITEM_WEIGHT: u16 = 500;
    pub const MENU_ITEM_HOVER: Rgba = Rgba::white(0.09);
    pub const MENU_DESTRUCTIVE: Rgba = super::super::ACCENT;
}

// ------------------------------------------------------------------ screen glow

pub mod glow {
    use super::{Rgba, Shadow};

    /// `.focus-glow { animation: focus-glow 1.8s ease-out forwards }`; 1.2 s with reduced motion.
    pub const DURATION_MS: u32 = 1800;
    pub const DURATION_REDUCED_MS: u32 = 1200;
    /// Keyframes: opacity 0 at 0%, 1 at 15%, 0 at 100%.
    pub const PEAK_AT: f32 = 0.15;

    /// `.focus-glow.green`: `inset 0 0 120px 18px rgba(60,210,120,.55), inset 0 0 22px 3px rgba(60,210,120,.9)`.
    pub const GREEN: [Shadow; 2] = [
        Shadow::inset_glow(120.0, 18.0, Rgba::rgba(60, 210, 120, 0.55)),
        Shadow::inset_glow(22.0, 3.0, Rgba::rgba(60, 210, 120, 0.9)),
    ];
    /// `.focus-glow.orange`: same with `rgba(255,145,60, .55 / .9)`.
    pub const ORANGE: [Shadow; 2] = [
        Shadow::inset_glow(120.0, 18.0, Rgba::rgba(255, 145, 60, 0.55)),
        Shadow::inset_glow(22.0, 3.0, Rgba::rgba(255, 145, 60, 0.9)),
    ];
}

// ------------------------------------------------------------------ block page

pub mod blocked {
    use super::Rgba;

    /// `:root[data-screen='blocked'] body { background: rgba(10,10,10,.86) }`, `backdrop-filter: blur(18px)`.
    pub const BG: Rgba = Rgba::rgba(10, 10, 10, 0.86);
    pub const BLUR: f32 = 18.0;
    /// `.blocked-card { max-width: 520px; padding: 24px; gap: 18px }`, centred, text centred.
    pub const CARD_MAX_WIDTH: f32 = 520.0;
    pub const CARD_PAD: f32 = 24.0;
    pub const CARD_GAP: f32 = 18.0;
    /// `.blocked-logo { color: #ff6363 }`.
    pub const LOGO: Rgba = super::super::ACCENT;
    /// `.blocked-card h1 { font-size: 28px; font-weight: 650; line-height: 1.25; letter-spacing: -0.015em }`,
    /// colour `#f2f2f2`; the `span` inside is `#9b9b9b` weight 500.
    pub const TITLE_SIZE: f32 = 28.0;
    pub const TITLE_WEIGHT: u16 = 650;
    pub const TITLE_LINE_HEIGHT: f32 = 1.25;
    pub const TITLE_TRACKING_EM: f32 = -0.015;
    pub const TITLE_TEXT: Rgba = Rgba::hex(0xf2f2f2);
    pub const TITLE_MUTED: Rgba = Rgba::hex(0x9b9b9b);
    pub const TITLE_MUTED_WEIGHT: u16 = 500;
    /// `.blocked-goal { font-size: 15px; color: #9b9b9b }`.
    pub const GOAL_SIZE: f32 = 15.0;
    /// `.blocked-actions { gap: 8px; margin-top: 6px }`.
    pub const ACTIONS_GAP: f32 = 8.0;
    pub const ACTIONS_MARGIN_TOP: f32 = 6.0;
    /// `.blocked-actions button { height: 36px; padding: 0 14px; border-radius: 8px; font-size: 14px; font-weight: 500 }`;
    /// fill `rgba(255,255,255,.08)`, border `rgba(255,255,255,.14)`, text `#f2f2f2`.
    pub const BTN_HEIGHT: f32 = 36.0;
    pub const BTN_PAD_X: f32 = 14.0;
    pub const BTN_RADIUS: f32 = 8.0;
    pub const BTN_SIZE: f32 = 14.0;
    pub const BTN_WEIGHT: u16 = 500;
    pub const BTN_BG: Rgba = Rgba::white(0.08);
    pub const BTN_BORDER: Rgba = Rgba::white(0.14);
    pub const BTN_TEXT: Rgba = Rgba::hex(0xf2f2f2);
    /// `.primary`: fill `#f2f2f2`, text `#111`, no border.
    pub const BTN_PRIMARY_BG: Rgba = Rgba::hex(0xf2f2f2);
    pub const BTN_PRIMARY_TEXT: Rgba = Rgba::hex(0x111111);
    /// `:focus-visible { outline: 2px solid #ff6363; outline-offset: 2px }`.
    pub const FOCUS_RING: Rgba = super::super::ACCENT;
    pub const FOCUS_RING_WIDTH: f32 = 2.0;
    pub const FOCUS_RING_OFFSET: f32 = 2.0;
}

// ------------------------------------------------------------------ behaviour constants (focus.cjs)

/// focus.cjs `MAX_SESSION_MS`: 24 hours.
pub const MAX_SESSION_MS: i64 = 24 * 3_600_000;
/// focus.cjs `SNOOZE_MS`: 3 minutes (Raycast's default).
pub const SNOOZE_MS: i64 = 3 * 60_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_fits_in_its_window() {
        assert!(bar::WIDTH + 2.0 < bar::WINDOW_W);
        assert!(bar::SPEEDRUN_CONTROLS_WIDTH + 2.0 < bar::WINDOW_W);
        assert!(bar::STAGE_PAD_TOP + bar::HEIGHT < bar::WINDOW_H);
        assert!(bar::MENU_WIDTH < bar::WINDOW_W);
    }

    #[test]
    fn fill_colours_match_the_css() {
        assert_eq!(bar::FILL_RUNNING.to_u8(), [85, 198, 145, 77]);
        assert_eq!(bar::FILL_PAUSED.to_u8()[..3], [238, 185, 48]);
        assert_eq!(bar::MENU_BG.to_hex(), "#232323");
        assert_eq!(bar::BG.to_hex(), "#191919");
        assert_eq!(blocked::BTN_PRIMARY_TEXT.to_hex(), "#111111");
    }

    #[test]
    fn speedrun_fill_tracks_completion_and_color_thresholds() {
        assert_eq!(bar::speedrun_fill(0, 0), (0.0, bar::SPEEDRUN_FILL_EARLY));
        assert_eq!(bar::speedrun_fill(1, 5), (0.2, bar::SPEEDRUN_FILL_EARLY));
        assert_eq!(bar::speedrun_fill(2, 5), (0.4, bar::FILL_PAUSED));
        assert_eq!(bar::speedrun_fill(4, 5), (0.8, bar::FILL_RUNNING));
        assert_eq!(bar::speedrun_fill(6, 5), (1.0, bar::FILL_RUNNING));
    }

    #[test]
    fn glow_layers_are_inset() {
        assert!(glow::GREEN.iter().chain(glow::ORANGE.iter()).all(|s| s.inset));
        assert_eq!(glow::GREEN[0].blur, 120.0);
        assert_eq!(glow::ORANGE[1].spread, 3.0);
    }

    #[test]
    fn limits() {
        assert_eq!(MAX_SESSION_MS, 86_400_000);
        assert_eq!(SNOOZE_MS, 180_000);
    }
}
