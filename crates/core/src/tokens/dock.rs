//! Productivity Dock tokens adapted to the 4 px grid. CSS comments document the original reference in
//! `src/dock/Dock.tsx`. Colours come from [`Theme`](super::Theme) unless stated.

use super::color::{Rgba, Shadow};

/// `.dock-overlay { background: rgba(0,0,0,0.42) }`: dims the screen while the dock is open. Not
/// themed. `.dock-overlay.passive` (closed, only pinned widgets) is fully transparent.
pub const OVERLAY_DIM: Rgba = Rgba::black(0.42);

/// `.dock-bar` / `.dock-widget` shadow: `0 16px 40px rgba(0,0,0,.45), 0 2px 8px rgba(0,0,0,.3)`.
pub const SHADOW: [Shadow; 2] = [Shadow::new(0.0, 16.0, 40.0, Rgba::black(0.45)), Shadow::new(0.0, 2.0, 8.0, Rgba::black(0.3))];
/// `.dock-widget:hover` shadow: `0 20px 48px rgba(0,0,0,.55), 0 2px 8px rgba(0,0,0,.35)`; border becomes
/// `Theme::text_at(22.0)`.
pub const SHADOW_HOVER: [Shadow; 2] = [Shadow::new(0.0, 20.0, 48.0, Rgba::black(0.55)), Shadow::new(0.0, 2.0, 8.0, Rgba::black(0.35))];
/// `.dock-widget.resting` (pinned, not hovered): `0 8px 24px rgba(0,0,0,.35)`.
pub const SHADOW_RESTING: Shadow = Shadow::new(0.0, 8.0, 24.0, Rgba::black(0.35));
/// `.dock-widget { transition: border-color 140ms, box-shadow 160ms }`.
pub const WIDGET_HOVER_MS: u32 = 160;
/// `.dock-widget.resting .dock-widget-head { opacity: 0; transition: opacity 140ms }`.
pub const HEAD_FADE_MS: u32 = 140;

// ------------------------------------------------------------------ bar

pub mod bar {
    /// Top inset for the toolbar.
    pub const TOP: f32 = 32.0;
    pub const LEFT_MIN: f32 = 8.0;
    /// Half the standard 712 px toolbar with the four-pixel spacing grid.
    pub const CENTER_HALF_WIDTH: f32 = 356.0;
    /// `.dock-bar { min-width: min(663px, calc(100% - 16px)); max-width: calc(100% - 16px) }`.
    pub const MIN_WIDTH: f32 = 663.0;
    pub const SIDE_MARGIN: f32 = 8.0;
    /// Toolbar dimensions.
    pub const HEIGHT: f32 = 48.0;
    pub const PAD_X: f32 = 12.0;
    pub const GAP: f32 = 4.0;
    pub const RADIUS: f32 = 4.0;
    pub const BORDER: f32 = 1.0;
    /// `.dock-brand { gap: 9px; padding-right: 6px; font-size: 13.5px }`; label `--text` weight 500, rest `--text-2`.
    pub const BRAND_GAP: f32 = 12.0;
    pub const BRAND_PAD_RIGHT: f32 = 8.0;
    pub const BRAND_SIZE: f32 = 13.5;
    /// `.dock-sep { width: 1px; height: 20px; margin: 0 6px; background: --sep }`.
    pub const SEP_W: f32 = 1.0;
    pub const SEP_HEIGHT: f32 = 20.0;
    pub const SEP_MARGIN_X: f32 = 8.0;
    /// `.dock-tool { height: 34px; padding: 0 11px 0 8px; gap: 8px; border-radius: 4px; font-size: 13.5px }`,
    /// background transparent (also when `.on`), icon (`.tile-img`) 18 x 18.
    pub const TOOL_HEIGHT: f32 = 34.0;
    pub const TOOL_PAD_LEFT: f32 = 8.0;
    pub const TOOL_PAD_RIGHT: f32 = 12.0;
    pub const TOOL_GAP: f32 = 8.0;
    pub const TOOL_RADIUS: f32 = 4.0;
    pub const TOOL_SIZE: f32 = 13.5;
    pub const TOOL_ICON: f32 = 18.0;
    /// `.dock-tool:active { transform: scale(0.97) }`.
    pub const PRESS_SCALE: f32 = 1.0;
    /// `.dock-tool .dock-clipboard-icon { scale: 0.9 }`; the icon box is 20 x 20.
    pub const CLIPBOARD_ICON_BOX: f32 = 20.0;
    pub const CLIPBOARD_ICON_SCALE_IN_BAR: f32 = 0.9;
    /// `.dock-clipboard-board` at (2.0833, 1.6667); `.dock-clipboard-list` at (5.4167, 7.5).
    pub const CLIPBOARD_BOARD_POS: (f32, f32) = (2.0833, 1.6667);
    pub const CLIPBOARD_LIST_POS: (f32, f32) = (5.4167, 7.5);
    /// `.dock-spotify-icon { width / height: 18px; border-radius: 4px; background: #303030 }`, image 14 x 14.
    pub const SPOTIFY_BOX: f32 = 18.0;
    pub const SPOTIFY_RADIUS: f32 = 4.0;
    pub const SPOTIFY_IMG: f32 = 14.0;
    pub const SPOTIFY_BG: super::Rgba = super::Rgba::hex(0x303030);
    /// `.dock-clock { gap: 8px; padding: 0 8px; font-size: 13px }`; `strong` is `--text` weight 500, rest `--text-2`.
    pub const CLOCK_GAP: f32 = 8.0;
    pub const CLOCK_PAD_X: f32 = 8.0;
    pub const CLOCK_SIZE: f32 = 13.0;
    /// `.dock-close, .dock-icon-btn { width / height: 28px; border-radius: 6px }`; `.dock-close { margin-left: auto }`.
    pub const ICON_BTN: f32 = 28.0;
    pub const ICON_BTN_RADIUS: f32 = 4.0;
    /// `.dock-add { width: 34px }`: the plus button, icon only, colour `--text-2`.
    pub const ADD_WIDTH: f32 = 34.0;
}

// ------------------------------------------------------------------ widgets

pub mod widget {
    /// `.dock-widget { border-radius: 4px; min-width: 240px }` (Dock.tsx `MIN`: 240 x 120).
    pub const RADIUS: f32 = 4.0;
    pub const MIN_WIDTH: f32 = 240.0;
    pub const MIN_HEIGHT: f32 = 120.0;
    /// Dock.tsx `DEFAULT_W`.
    pub const DEFAULT_WIDTH_FOCUS: f32 = 300.0;
    pub const DEFAULT_WIDTH_CLIPBOARD: f32 = 320.0;
    /// Dock.tsx `defaultGeometry()`: focus x = `max(8, innerWidth / 2 - CENTER_HALF_WIDTH)`, clipboard x =
    /// `max(8, innerWidth - 320 - 48)`.
    pub const DEFAULT_X_MARGIN: f32 = 8.0;
    pub const CLIPBOARD_RIGHT_GAP: f32 = 48.0;
    /// `.dock-widget-head { height: 38px; padding: 0 6px 0 12px; gap: 8px; border-bottom: 1px solid var(--sep) }`;
    /// the whole header is the drag handle.
    pub const HEAD_HEIGHT: f32 = 38.0;
    pub const HEAD_PAD_LEFT: f32 = 12.0;
    pub const HEAD_PAD_RIGHT: f32 = 8.0;
    pub const HEAD_GAP: f32 = 8.0;
    /// `.dock-widget-head .tile-img { width / height: 18px }`.
    pub const HEAD_ICON: f32 = 18.0;
    /// `.dock-clipboard-label { gap: 4px }`.
    pub const CLIPBOARD_LABEL_GAP: f32 = 4.0;
    /// `.dock-widget-title { font-size: 13px; color: --text-2 }` (`--text` while the widget is hovered).
    pub const TITLE_SIZE: f32 = 13.0;
    /// `.dock-widget-head .dock-icon-btn { width / height: 24px }`.
    pub const HEAD_BTN: f32 = 24.0;
    /// `.dock-pin-icon { width / height: 15px }`. Pinned colour `--note-accent` (`.dock-icon-btn.pin-on`).
    pub const PIN_ICON: f32 = 15.0;
    /// `.dock-widget-body { padding: 12px }`; the Focus setup form uses `12px 11px 16px 13px`.
    pub const BODY_PAD: f32 = 12.0;
    pub const SETUP_PAD_TOP: f32 = 12.0;
    pub const SETUP_PAD_RIGHT: f32 = 12.0;
    pub const SETUP_PAD_BOTTOM: f32 = 16.0;
    pub const SETUP_PAD_LEFT: f32 = 16.0;
    /// `.dock-resize { right / bottom: 0; width / height: 14px }`: bottom-right resize grip.
    pub const RESIZE_GRIP: f32 = 14.0;
}

// ------------------------------------------------------------------ shared controls

pub mod controls {
    /// `.dock-input { height: 34px; padding: 0 10px; border-radius: 4px; font-size: 13.5px }`; border
    /// `--kbd-border` (focus: `--text` @ 50%), fill `--card`, placeholder `--text-3`.
    pub const INPUT_HEIGHT: f32 = 34.0;
    pub const INPUT_PAD_X: f32 = 12.0;
    pub const INPUT_RADIUS: f32 = 4.0;
    pub const INPUT_SIZE: f32 = 13.5;
    pub const INPUT_FOCUS_BORDER_PERCENT: f32 = 50.0;
    /// `.dock-row { gap: 6px; margin-top: 10px }`.
    pub const ROW_GAP: f32 = 8.0;
    pub const ROW_MARGIN_TOP: f32 = 12.0;
    /// `.dock-btn, .dock-chip { height: 28px; gap: 6px; padding: 0 10px; border-radius: 4px; font-size: 13px }`;
    /// button fill `--sel`, chip is outlined (`--kbd-border`) and `--text-2`, `.on` chip is filled `--sel` and `--text`.
    pub const BTN_HEIGHT: f32 = 28.0;
    pub const BTN_GAP: f32 = 8.0;
    pub const BTN_PAD_X: f32 = 12.0;
    pub const BTN_RADIUS: f32 = 4.0;
    pub const BTN_SIZE: f32 = 13.0;
    /// `.dock-btn.icon { width: 28px }`.
    pub const BTN_ICON_WIDTH: f32 = 28.0;
    /// `.dock-btn.primary { background: var(--text); color: var(--bg); font-weight: 500; margin-left: auto }`.
    pub const PRIMARY_WEIGHT: u16 = 500;
    /// Hover: buttons/chips/items `--text` @ 12%; primary button `--text` @ 88% over `--bg`.
    pub const HOVER_TEXT_PERCENT: f32 = 12.0;
    pub const PRIMARY_HOVER_PERCENT: f32 = 88.0;
    /// `.dock-setup-row { margin-top: 8px }`; its chips/buttons use radius 2; quick-duration chips are
    /// 49 wide with gap 4; the primary (Start) button is 50 wide.
    pub const SETUP_ROW_MARGIN_TOP: f32 = 8.0;
    pub const SETUP_RADIUS: f32 = 4.0;
    pub const QUICK_CHIP_WIDTH: f32 = 49.0;
    pub const QUICK_GAP: f32 = 4.0;
    pub const SETUP_PRIMARY_WIDTH: f32 = 50.0;
    /// `.dock-link { margin-top: 8px; font-size: 12.5px; color: --text-2 }`.
    pub const LINK_MARGIN_TOP: f32 = 8.0;
    pub const LINK_SIZE: f32 = 12.5;
    /// `.dock-list { margin: 0 -6px }`; `.dnotes .dock-list { margin-top: 8px }`.
    pub const LIST_MARGIN_X: f32 = -4.0;
    pub const NOTES_LIST_MARGIN_TOP: f32 = 8.0;
    /// `.dock-item { height: 34px; padding: 0 8px; gap: 10px; border-radius: 4px; font-size: 13.5px }`.
    pub const ITEM_HEIGHT: f32 = 34.0;
    pub const ITEM_PAD_X: f32 = 8.0;
    pub const ITEM_GAP: f32 = 12.0;
    pub const ITEM_RADIUS: f32 = 4.0;
    pub const ITEM_SIZE: f32 = 13.5;
    /// `.dock-item-meta { font-size: 12px; color: --text-3 }`.
    pub const ITEM_META_SIZE: f32 = 12.0;
    /// `.dock-empty { padding: 10px 8px; font-size: 13px; color: --text-3 }`.
    pub const EMPTY_PAD_Y: f32 = 12.0;
    pub const EMPTY_PAD_X: f32 = 8.0;
    pub const EMPTY_SIZE: f32 = 13.0;
    /// `.dock-hint { margin-top: 8px; font-size: 11.5px; color: --text-3 }`.
    pub const HINT_MARGIN_TOP: f32 = 8.0;
    pub const HINT_SIZE: f32 = 11.5;
}

// ------------------------------------------------------------------ Focus widget

pub mod focus_widget {
    use super::Rgba;

    /// `.dfocus-timer { font: 400 34px mono; letter-spacing: 0; tabular-nums }`; `.paused` is `--text-2`.
    pub const TIMER_SIZE: f32 = 34.0;
    pub const TIMER_WEIGHT: u16 = 400;
    /// `.dfocus-goal { margin-top: 2px; font-size: 13.5px; color: --text-2 }`, one line, ellipsis.
    pub const GOAL_MARGIN_TOP: f32 = 4.0;
    pub const GOAL_SIZE: f32 = 13.5;
    /// `.dfocus-progress { height: 3px; margin-top: 10px; border-radius: 2px; background: --sel }`.
    pub const PROGRESS_HEIGHT: f32 = 3.0;
    pub const PROGRESS_MARGIN_TOP: f32 = 12.0;
    pub const PROGRESS_RADIUS: f32 = 4.0;
    /// Fill colours: running `#55c691`, paused `#eeb930`. The fill scales from the left, 1 s linear.
    pub const PROGRESS_RUNNING: Rgba = Rgba::hex(0x55c691);
    pub const PROGRESS_PAUSED: Rgba = Rgba::hex(0xeeb930);
    pub const PROGRESS_TRANSITION_MS: u32 = 1000;
}

// ------------------------------------------------------------------ toast

pub mod toast {
    /// `.dock-toast { bottom: 32px; padding: 8px 14px; border-radius: 8px; font-size: 13px }`, centred
    /// horizontally, fill `--panel`, border `--border`, shadow `0 8px 24px rgba(0,0,0,.35)`, fade 160 ms.
    pub const BOTTOM: f32 = 32.0;
    pub const PAD_Y: f32 = 8.0;
    pub const PAD_X: f32 = 16.0;
    pub const RADIUS: f32 = 4.0;
    pub const SIZE: f32 = 13.0;
    pub const FADE_MS: u32 = 160;
    pub const SHADOW: super::Shadow = super::Shadow::new(0.0, 8.0, 24.0, super::Rgba::black(0.35));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::Theme;

    #[test]
    fn bar_is_centred_on_712() {
        assert_eq!(bar::CENTER_HALF_WIDTH * 2.0, 712.0);
        assert!(bar::MIN_WIDTH < bar::CENTER_HALF_WIDTH * 2.0);
    }

    #[test]
    fn dim_and_shadows() {
        assert_eq!(OVERLAY_DIM.a, 0.42);
        assert_eq!(SHADOW[0].blur, 40.0);
        assert_eq!(SHADOW_HOVER[0].dy, 20.0);
        assert!(SHADOW.iter().all(|s| !s.inset));
    }

    #[test]
    fn progress_colours() {
        assert_eq!(focus_widget::PROGRESS_RUNNING.to_hex(), "#55c691");
        assert_eq!(focus_widget::PROGRESS_PAUSED.to_hex(), "#eeb930");
    }

    #[test]
    fn hover_border_is_text_at_22_percent() {
        assert!((Theme::DARK.text_at(22.0).a - 0.22).abs() < 1e-6);
    }
}
