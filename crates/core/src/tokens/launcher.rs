//! Launcher tokens from `src/index.css` (final values after the "Root Search, matched to Raycast for
//! Windows" and "User's Figma edits" overrides). Also holds the pieces the other windows reuse:
//! keycaps, the action panel and toasts.
//!
//! Layout of the window (798 x 522 with the shadow gutter): a 750 x 474 card, column: search bar 64,
//! body flex, footer 41.

use super::color::{Rgba, Shadow};

// ------------------------------------------------------------------ window

/// main.cjs `WIDTH`: the card.
pub const WINDOW_W: f32 = 750.0;
/// main.cjs `HEIGHT`: the card.
pub const WINDOW_H: f32 = 474.0;
/// main.cjs `PAD`: transparent gutter around the card so the CSS shadow is not clipped.
/// `.launcher { inset: 24px }`.
pub const PAD: f32 = 24.0;
/// Placement: `y = workArea.y + workArea.height * 0.2 - PAD` (main.cjs:402-423).
pub const TOP_FRACTION: f32 = 0.2;
/// `.launcher { border: 1px solid var(--border) }`.
pub const BORDER: f32 = 1.0;
/// `.launcher { border-radius: var(--radius) }`.
pub const RADIUS: f32 = super::RADIUS;

/// Launcher.tsx:40 `RESET_AFTER_MS`: hidden longer than this resets to the root view.
pub const RESET_AFTER_MS: u64 = 90_000;
/// Launcher.tsx:104: toast auto-clear.
pub const TOAST_MS: u64 = 2600;

// ------------------------------------------------------------------ search bar

pub mod searchbar {
    /// `.searchbar { height }`.
    pub const HEIGHT: f32 = 64.0;
    /// `.searchbar { padding: 0 14px 0 18px }`.
    pub const PAD_LEFT: f32 = 18.0;
    pub const PAD_RIGHT: f32 = 14.0;
    /// `.searchbar { gap }`.
    pub const GAP: f32 = 12.0;
    /// `.searchbar input { font-size }`.
    pub const INPUT_SIZE: f32 = 18.5;
    /// `.searchbar input { font-weight }`.
    pub const INPUT_WEIGHT: u16 = 400;
    /// `.searchbar input { letter-spacing: -0.01em }` (in em).
    pub const INPUT_TRACKING_EM: f32 = -0.01;
    /// `.search-logo { width }`: slot for the Raycast logo or the back button.
    pub const LOGO_SLOT_W: f32 = 28.0;
    /// ui.tsx Raycast logo size on the root view.
    pub const LOGO_SIZE: f32 = 22.0;
    /// `.back { width / height }`.
    pub const BACK_SIZE: f32 = 28.0;
    /// `.back { border-radius }`.
    pub const BACK_RADIUS: f32 = 4.0;
    /// ArrowLeft icon inside `.back`.
    pub const BACK_ICON: f32 = 16.0;
    /// `.search-hint` ("Search Files" + Tab): height 28, padding 0 4px 0 8px, radius 6, gap 8,
    /// 14px weight 400.
    pub const HINT_HEIGHT: f32 = 28.0;
    pub const HINT_PAD_LEFT: f32 = 8.0;
    pub const HINT_PAD_RIGHT: f32 = 4.0;
    pub const HINT_RADIUS: f32 = 6.0;
    pub const HINT_GAP: f32 = 8.0;
    pub const HINT_SIZE: f32 = 14.0;
    pub const HINT_WEIGHT: u16 = 400;
}

// ------------------------------------------------------------------ list

pub mod list {
    /// `.list { padding: 4px 8px 8px }`.
    pub const PAD_TOP: f32 = 4.0;
    pub const PAD_X: f32 = 8.0;
    pub const PAD_BOTTOM: f32 = 8.0;
    /// `.section + .section { margin-top }`.
    pub const SECTION_GAP: f32 = 4.0;
    /// `.section-title { font-size: 12.5px; font-weight: 500; padding: 11px 10px 6px }`.
    pub const SECTION_TITLE_SIZE: f32 = 12.5;
    pub const SECTION_TITLE_WEIGHT: u16 = 500;
    pub const SECTION_TITLE_PAD_TOP: f32 = 11.0;
    pub const SECTION_TITLE_PAD_X: f32 = 10.0;
    pub const SECTION_TITLE_PAD_BOTTOM: f32 = 6.0;
    /// `.item { height: 38px; padding: 0 10px; gap: 8px; border-radius: 4px; font-size: 14px }`.
    pub const ITEM_HEIGHT: f32 = 38.0;
    pub const ITEM_PAD_X: f32 = 10.0;
    pub const ITEM_GAP: f32 = 8.0;
    pub const ITEM_RADIUS: f32 = 4.0;
    pub const ITEM_SIZE: f32 = 14.0;
    /// `.item-title / .item-subtitle / .item-accessory { font-weight: 400 }` (Geist, `--row-font`).
    pub const ITEM_WEIGHT: u16 = 400;
    /// `.item-title { max-width: 60% }` (not in split mode, where it is flex 1).
    pub const TITLE_MAX_FRACTION: f32 = 0.6;
    /// `.item-accessory { padding-left: 4px; gap: 8px }`.
    pub const ACCESSORY_PAD_LEFT: f32 = 4.0;
    pub const ACCESSORY_GAP: f32 = 8.0;
    /// `.item-icon / .app-icon / .file-icon`: 22 x 22.
    pub const ICON_SIZE: f32 = 22.0;
    /// `.app-icon.running::after`: 8 x 2.5 bar, radius 2, 5px below the icon, colour `--text-2`.
    pub const RUNNING_BAR_W: f32 = 8.0;
    pub const RUNNING_BAR_H: f32 = 2.5;
    pub const RUNNING_BAR_RADIUS: f32 = 2.0;
    pub const RUNNING_BAR_OFFSET: f32 = 5.0;
    /// `.tag`: 11px/600, padding 2 6, radius 5, bg accent at 16%, text accent.
    pub const TAG_SIZE: f32 = 11.0;
    pub const TAG_WEIGHT: u16 = 600;
    pub const TAG_PAD_X: f32 = 6.0;
    pub const TAG_PAD_Y: f32 = 2.0;
    pub const TAG_RADIUS: f32 = 5.0;
    pub const TAG_BG_ALPHA: f32 = 0.16;
    /// `.list::-webkit-scrollbar { width: 10px }`; thumb = `--kbd`, radius 10, 3px transparent border.
    pub const SCROLLBAR_W: f32 = 10.0;
    pub const SCROLLBAR_THUMB_INSET: f32 = 3.0;
}

// ------------------------------------------------------------------ tiles (icon squares)

pub mod tile {
    use super::{Rgba, Shadow};

    /// `.tile { width / height: 22px; border-radius: 6px }`.
    pub const SIZE: f32 = 22.0;
    pub const RADIUS: f32 = 6.0;
    /// Glyph size inside a tile (ui.tsx), stroke 2.3, white.
    pub const GLYPH: f32 = 13.0;
    pub const GLYPH_STROKE: f32 = 2.3;
    /// `.tile { background-image: linear-gradient(180deg, rgba(255,255,255,.22), transparent 60%) }`:
    /// white at 22% fading to 0 at 60% of the height, drawn over the tile colour.
    pub const SHEEN_TOP: Rgba = Rgba::white(0.22);
    pub const SHEEN_STOP: f32 = 0.6;
    /// `.tile { box-shadow: inset 0 0 0 0.5px rgba(255,255,255,.25), 0 1px 2px rgba(0,0,0,.25) }`.
    pub const RING: Shadow = Shadow { dx: 0.0, dy: 0.0, blur: 0.0, spread: 0.5, color: Rgba::white(0.25), inset: true };
    pub const DROP: Shadow = Shadow::new(0.0, 1.0, 2.0, Rgba::black(0.25));
    /// `.tile.app` (first-letter fallback): 11px bold, `135deg #6b6b72 -> #3a3a40`.
    pub const APP_LETTER_SIZE: f32 = 11.0;
    pub const APP_LETTER_WEIGHT: u16 = 700;
    pub const APP_GRADIENT_FROM: Rgba = Rgba::hex(0x6b6b72);
    pub const APP_GRADIENT_TO: Rgba = Rgba::hex(0x3a3a40);
    /// `.footer-left .tile { width / height: 18px; border-radius: 5px }`.
    pub const FOOTER_SIZE: f32 = 18.0;
    pub const FOOTER_RADIUS: f32 = 5.0;
    /// `.tile-img[src*='notes-icon']`: `object-fit: cover; object-position: 50% 45%; transform: scale(1.18)`.
    pub const NOTES_ICON_SCALE: f32 = 1.18;
    pub const NOTES_ICON_POSITION_Y: f32 = 0.45;
}

// ------------------------------------------------------------------ split list + detail pane

pub mod detail {
    /// `.split > .list { flex: 0 0 40% }`.
    pub const LIST_FRACTION: f32 = 0.4;
    /// `.detail { padding: 14px 16px; border-left: 1px solid var(--sep) }`.
    pub const PAD_Y: f32 = 14.0;
    pub const PAD_X: f32 = 16.0;
    /// `.clip-content { font: 12.5px/1.55 mono; max-height: 210px }`.
    pub const CLIP_SIZE: f32 = 12.5;
    pub const CLIP_LINE_HEIGHT: f32 = 1.55;
    pub const CLIP_MAX_HEIGHT: f32 = 210.0;
    /// `.file-hero { height: 110px }`, image 48 x 48.
    pub const FILE_HERO_HEIGHT: f32 = 110.0;
    pub const FILE_HERO_ICON: f32 = 48.0;
    /// `.meta { margin-top: 16px; border-top: 1px solid var(--sep) }`.
    pub const META_MARGIN_TOP: f32 = 16.0;
    /// `.meta-title { font-size: 12px; font-weight: 500; padding: 12px 0 4px }`.
    pub const META_TITLE_SIZE: f32 = 12.0;
    pub const META_TITLE_PAD_TOP: f32 = 12.0;
    pub const META_TITLE_PAD_BOTTOM: f32 = 4.0;
    /// `.meta-row { gap: 16px; padding: 7px 0; font-size: 13px; border-bottom: 1px solid var(--sep) }`.
    pub const META_ROW_GAP: f32 = 16.0;
    pub const META_ROW_PAD_Y: f32 = 7.0;
    pub const META_ROW_SIZE: f32 = 13.0;
}

// ------------------------------------------------------------------ empty state, calculator, emoji grid

pub mod empty {
    /// `.empty { gap: 8px; padding: 24px }`.
    pub const GAP: f32 = 8.0;
    pub const PAD: f32 = 24.0;
    /// `.empty-title { font-size: 15px; font-weight: 500 }`; colour `--text`. Icon colour `--text-3`.
    pub const TITLE_SIZE: f32 = 15.0;
    pub const TITLE_WEIGHT: u16 = 500;
    /// `.empty p { max-width: 360px; font-size: 13px; line-height: 1.5 }`.
    pub const TEXT_MAX_WIDTH: f32 = 360.0;
    pub const TEXT_SIZE: f32 = 13.0;
    pub const TEXT_LINE_HEIGHT: f32 = 1.5;
}

pub mod calc {
    /// `.calc { grid-template-columns: 1fr 40px 1fr; height: 104px }`.
    pub const HEIGHT: f32 = 104.0;
    pub const ARROW_COL_W: f32 = 40.0;
    /// `.calc-side { gap: 10px }`.
    pub const SIDE_GAP: f32 = 10.0;
    /// `.calc-value { font-size: 24px; font-weight: 500; padding: 0 12px }`, tabular numbers.
    pub const VALUE_SIZE: f32 = 24.0;
    pub const VALUE_WEIGHT: u16 = 500;
    pub const VALUE_PAD_X: f32 = 12.0;
    /// `.calc-label { font-size: 11.5px; padding: 2px 8px; border-radius: 20px; background: --kbd; color: --text-2 }`.
    pub const LABEL_SIZE: f32 = 11.5;
    pub const LABEL_PAD_X: f32 = 8.0;
    pub const LABEL_PAD_Y: f32 = 2.0;
    pub const LABEL_RADIUS: f32 = 20.0;
}

pub mod emoji_grid {
    /// `.emoji-wrap { padding: 0 12px 12px }`.
    pub const PAD_X: f32 = 12.0;
    pub const PAD_BOTTOM: f32 = 12.0;
    /// `.emoji-grid { grid-template-columns: repeat(8, 1fr); gap: 6px }`.
    pub const COLUMNS: usize = 8;
    pub const GAP: f32 = 6.0;
    /// `.emoji-cell { height: 64px; font-size: 30px; border-radius: 10px; background: --card; border: 1px solid transparent }`.
    pub const CELL_HEIGHT: f32 = 64.0;
    pub const CELL_FONT_SIZE: f32 = 30.0;
    pub const CELL_RADIUS: f32 = 10.0;
    /// `.emoji-cell.selected`: background `--sel`, border `--border`.
    pub const CELL_BORDER: f32 = 1.0;
}

// ------------------------------------------------------------------ footer

pub mod footer {
    /// `.footer { height: 41px; padding: 0 8px 0 12px; border-top: 1px solid var(--sep); background: --footer }`.
    pub const HEIGHT: f32 = 41.0;
    pub const PAD_LEFT: f32 = 12.0;
    pub const PAD_RIGHT: f32 = 8.0;
    /// `.footer-left { gap: 10px; font-size: 14px; font-weight: 500; color: --text-2 }`.
    pub const LEFT_GAP: f32 = 10.0;
    pub const LEFT_SIZE: f32 = 14.0;
    pub const LEFT_WEIGHT: u16 = 500;
    /// `.footer-menu { width / height: 26px; margin-left: -4px; border-radius: 6px }`; glyph 14 x 14.
    pub const MENU_SIZE: f32 = 26.0;
    pub const MENU_MARGIN_LEFT: f32 = -4.0;
    pub const MENU_RADIUS: f32 = 6.0;
    pub const MENU_GLYPH: f32 = 14.0;
    /// `.footer-right { gap: 2px }`.
    pub const RIGHT_GAP: f32 = 2.0;
    /// `.footer-btn { height: 30px; padding: 0 6px 0 8px; border-radius: 6px; gap: 8px; font-size: 13.5px; font-weight: 400 }`.
    pub const BTN_HEIGHT: f32 = 30.0;
    pub const BTN_PAD_LEFT: f32 = 8.0;
    pub const BTN_PAD_RIGHT: f32 = 8.0;
    pub const BTN_RADIUS: f32 = 4.0;
    pub const BTN_GAP: f32 = 8.0;
    pub const BTN_SIZE: f32 = 13.5;
    pub const BTN_WEIGHT: u16 = 400;
    /// `.footer-btn:hover` background transition: 120 ms ease.
    pub const BTN_HOVER_MS: u32 = 120;
    /// `.footer-sep { width: 1px; height: 13px; margin: 0 8px }`; colour: see `Theme::footer_sep`.
    pub const SEP_W: f32 = 1.0;
    pub const SEP_HEIGHT: f32 = 13.0;
    pub const SEP_MARGIN_X: f32 = 8.0;
    /// `.footer .shortcut { gap: 3px }`.
    pub const SHORTCUT_GAP: f32 = 3.0;
    /// `.footer .kbd { font-weight: 500 }`.
    pub const KEY_WEIGHT: u16 = 500;
    /// `.toast`: 8px dot + text, gap 8, colour `--text`. Dot colour `--green` / `--red`.
    pub const TOAST_GAP: f32 = 8.0;
    pub const TOAST_DOT: f32 = 8.0;
}

// ------------------------------------------------------------------ keycap

pub mod keycap {
    /// `.kbd { min-width: 20px; height: 20px; padding: 0 4px; border-radius: 4px; font: 600 11px }`.
    pub const MIN_WIDTH: f32 = 20.0;
    pub const HEIGHT: f32 = 20.0;
    pub const PAD_X: f32 = 4.0;
    pub const RADIUS: f32 = 4.0;
    pub const SIZE: f32 = 11.0;
    pub const WEIGHT: u16 = 600;
    pub const BORDER: f32 = 1.0;
    /// `.kbd.glyph { padding: 0 }`: the return-arrow glyph is 11px, stroke 1.4 (ui.tsx).
    pub const GLYPH: f32 = 11.0;
    pub const GLYPH_STROKE: f32 = 1.4;
    /// `.shortcut { gap }` outside the footer.
    pub const GAP: f32 = 4.0;
    // Border / text colours: `Theme::keycap_border()` (text @ 24%) and `Theme::keycap_text()` (text @ 72%).
    // Background is transparent.
}

// ------------------------------------------------------------------ action panel (Ctrl K)

pub mod action_panel {
    /// `.ap { right: 8px; bottom: 48px; width: 360px; max-height: 360px; border-radius: var(--radius) }`.
    pub const RIGHT: f32 = 8.0;
    pub const BOTTOM: f32 = 48.0;
    pub const WIDTH: f32 = 360.0;
    pub const MAX_HEIGHT: f32 = 360.0;
    /// `.ap { box-shadow: 0 16px 40px rgba(0,0,0,.4), 0 2px 8px rgba(0,0,0,.25) }`.
    pub const SHADOW_BIG: super::Shadow = super::Shadow::new(0.0, 16.0, 40.0, super::Rgba::black(0.4));
    pub const SHADOW_SMALL: super::Shadow = super::Shadow::new(0.0, 2.0, 8.0, super::Rgba::black(0.25));
    /// `.ap-list { padding: 6px }`.
    pub const LIST_PAD: f32 = 6.0;
    /// `.ap-item { height: 36px; padding: 0 8px 0 10px; gap: 12px; border-radius: 7px; font-size: 14px; font-weight: 500 }`.
    pub const ITEM_HEIGHT: f32 = 36.0;
    pub const ITEM_PAD_LEFT: f32 = 10.0;
    pub const ITEM_PAD_RIGHT: f32 = 8.0;
    pub const ITEM_GAP: f32 = 12.0;
    pub const ITEM_RADIUS: f32 = 7.0;
    pub const ITEM_SIZE: f32 = 14.0;
    pub const ITEM_WEIGHT: u16 = 500;
    /// `.ap-empty { padding: 10px 8px; font-size: 13px }`.
    pub const EMPTY_PAD_Y: f32 = 10.0;
    pub const EMPTY_PAD_X: f32 = 8.0;
    pub const EMPTY_SIZE: f32 = 13.0;
    /// `.ap-search { height: 40px; padding: 0 12px; font-size: 13.5px; border-top: 1px solid var(--sep) }`.
    pub const SEARCH_HEIGHT: f32 = 40.0;
    pub const SEARCH_PAD_X: f32 = 12.0;
    pub const SEARCH_SIZE: f32 = 13.5;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_is_search_body_footer() {
        assert_eq!(searchbar::HEIGHT, 64.0);
        assert_eq!(footer::HEIGHT, 41.0);
        // 474 - 64 - 41 - 2 (border) leaves the body
        let body = WINDOW_H - searchbar::HEIGHT - footer::HEIGHT - 2.0 * BORDER;
        assert_eq!(body, 367.0);
        // that fits 9 rows of 38 (+ list padding)
        let rows = ((body - list::PAD_TOP - list::PAD_BOTTOM) / list::ITEM_HEIGHT).floor();
        assert_eq!(rows, 9.0);
    }

    #[test]
    fn tile_constants() {
        assert_eq!(tile::SIZE, list::ICON_SIZE);
        assert!(tile::RING.inset && !tile::DROP.inset);
    }

    #[test]
    fn emoji_grid_is_eight_wide() {
        assert_eq!(emoji_grid::COLUMNS, 8);
    }
}
