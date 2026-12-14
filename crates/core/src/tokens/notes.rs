//! Notes window tokens from `src/notes/notes.css` (final values, after the "Raycast Notes for
//! Windows (1:1 pass)" and later overrides) and `electron/notes.cjs`. Colours come from
//! [`Theme`](super::Theme) plus the accent below.

use super::color::{Rgba, Shadow};

/// `--note-accent`. Electron follows the Windows accent colour (`getAccentColor()`, notes.cjs:326-334);
/// here Notes uses the product accent, #D72B16.
pub const ACCENT_FALLBACK: Rgba = super::ACCENT;

// ------------------------------------------------------------------ window

pub mod window {
    /// notes.cjs: default size 460 x 520 (placed 40 px from the right and 80 px from the top of the
    /// work area), minimum 320 x 220.
    pub const DEFAULT_W: f32 = 460.0;
    pub const DEFAULT_H: f32 = 520.0;
    pub const MIN_W: f32 = 320.0;
    pub const MIN_H: f32 = 220.0;
    pub const DEFAULT_RIGHT_MARGIN: f32 = 40.0;
    pub const DEFAULT_TOP_MARGIN: f32 = 80.0;
    /// notes.cjs `show(…, fromDock)`: opened from the Dock it is 464 x 520 (clamped to the work area),
    /// `y = 219`, `x = area.width / 2 - 16`.
    pub const DOCK_W: f32 = 464.0;
    pub const DOCK_H: f32 = 520.0;
    pub const DOCK_Y: f32 = 219.0;
    pub const DOCK_X_FROM_CENTER: f32 = -16.0;
    /// `.notes-window { border-radius: 8px; border: 1px solid var(--border) }`; `.from-dock:not(.glass)` is 4px.
    pub const RADIUS: f32 = 8.0;
    pub const RADIUS_FROM_DOCK: f32 = 4.0;
    pub const BORDER: f32 = 1.0;
    /// `.notes-window { transition: background-color 200ms ease }`.
    pub const BG_TRANSITION_MS: u32 = 200;
    /// `.resize-grip { width / height: 14px }` bottom-right.
    pub const RESIZE_GRIP: f32 = 14.0;
}

// ------------------------------------------------------------------ toolbar and footer

pub mod toolbar {
    /// `.notes-toolbar { height: 36px; padding: 0 4px 0 6px; gap: 4px }`; it is the drag area.
    pub const HEIGHT: f32 = 36.0;
    pub const PAD_LEFT: f32 = 6.0;
    pub const PAD_RIGHT: f32 = 4.0;
    pub const GAP: f32 = 4.0;
    /// `.notes-toolbar-side { flex: 0 0 104px }`; `.end { flex-basis: 130px; gap: 4px }` (auto width and gap 0 `.from-dock`).
    pub const SIDE_W: f32 = 104.0;
    pub const SIDE_END_W: f32 = 130.0;
    pub const SIDE_END_GAP: f32 = 4.0;
    /// `.notes-tools { gap: 2px }`.
    pub const TOOLS_GAP: f32 = 2.0;
    /// `.notes-title { font-size: 12.5px; font-weight: 400; color: --text-2; gap: 6px }`, centred.
    pub const TITLE_SIZE: f32 = 12.5;
    pub const TITLE_WEIGHT: u16 = 400;
    pub const TITLE_GAP: f32 = 6.0;
    /// `.tool-btn { width / height: 28px; border-radius: 5px }`; `.from-dock`: 24 x 24, radius 6.
    /// Hover/active fill `--sel`; the close button hovers `#c42b1c` with white glyph.
    pub const TOOL_BTN: f32 = 28.0;
    pub const TOOL_BTN_RADIUS: f32 = 5.0;
    pub const TOOL_BTN_FROM_DOCK: f32 = 24.0;
    pub const TOOL_BTN_FROM_DOCK_RADIUS: f32 = 6.0;
    pub const CLOSE_HOVER: super::Rgba = super::Rgba::hex(0xc42b1c);
    /// `.tool-btn:active { transform: scale(0.95) }`.
    pub const PRESS_SCALE: f32 = 0.95;
    /// `.pin-icon / .pin-mark`: the pin glyph next to a pinned note title, colour `--note-accent`.
    /// `.tool-btn.pinned` also uses the accent.
    ///
    /// `.notes-focus` (running Focus session in the toolbar): height 24, padding 0 8, gap 6, radius 6,
    /// 12px/500, tabular nums; running fill `rgba(44,170,110,.16)` border `rgba(44,170,110,.35)`; paused
    /// uses `--kbd` / `--kbd-border` / `--text-2`. Dot 6 x 6: `#2caa6e` (paused `--text-3`).
    pub const FOCUS_HEIGHT: f32 = 24.0;
    pub const FOCUS_PAD_X: f32 = 8.0;
    pub const FOCUS_GAP: f32 = 6.0;
    pub const FOCUS_RADIUS: f32 = 6.0;
    pub const FOCUS_SIZE: f32 = 12.0;
    pub const FOCUS_WEIGHT: u16 = 500;
    pub const FOCUS_BG: super::Rgba = super::Rgba::rgba(44, 170, 110, 0.16);
    pub const FOCUS_BORDER: super::Rgba = super::Rgba::rgba(44, 170, 110, 0.35);
    pub const FOCUS_DOT: f32 = 6.0;
    pub const FOCUS_DOT_COLOR: super::Rgba = super::Rgba::hex(0x2caa6e);
}

pub mod footer {
    /// `.notes-footer { height: 38px; padding: 0 6px; border-top: 1px solid var(--sep) }`.
    pub const HEIGHT: f32 = 38.0;
    pub const PAD_X: f32 = 6.0;
    /// `.notes-count { font-size: 13px; font-weight: 500; color: --text-3; text-align: center; tabular-nums }`.
    pub const COUNT_SIZE: f32 = 13.0;
    pub const COUNT_WEIGHT: u16 = 500;
    /// `.deleted-banner { margin: 0 12px 4px; padding: 6px 8px 6px 12px; border-radius: 8px; font-size: 12.5px }`;
    /// fill `--card`, border `--sep`, text `--text-2`, gap 10.
    pub const BANNER_MARGIN_X: f32 = 12.0;
    pub const BANNER_MARGIN_BOTTOM: f32 = 4.0;
    pub const BANNER_PAD_Y: f32 = 6.0;
    pub const BANNER_PAD_LEFT: f32 = 12.0;
    pub const BANNER_PAD_RIGHT: f32 = 8.0;
    pub const BANNER_RADIUS: f32 = 8.0;
    pub const BANNER_SIZE: f32 = 12.5;
    pub const BANNER_GAP: f32 = 10.0;
    /// `.banner-btn { padding: 4px 8px; border-radius: 6px; gap: 5px; font-size: 12.5px; font-weight: 500 }`; fill `--kbd`.
    pub const BANNER_BTN_PAD_Y: f32 = 4.0;
    pub const BANNER_BTN_PAD_X: f32 = 8.0;
    pub const BANNER_BTN_RADIUS: f32 = 6.0;
    pub const BANNER_BTN_GAP: f32 = 5.0;
}

// ------------------------------------------------------------------ editor

pub mod editor {
    use super::Rgba;

    /// `.note-content { padding: 6px 16px 24px; font-size: calc(14px * var(--zoom)); line-height: 1.55 }`.
    pub const PAD_TOP: f32 = 6.0;
    pub const PAD_X: f32 = 16.0;
    pub const PAD_BOTTOM: f32 = 24.0;
    pub const BASE_SIZE: f32 = 14.0;
    pub const LINE_HEIGHT: f32 = 1.55;
    /// `.note-content.preview { padding: 0; font-size: 13.5px }`.
    pub const PREVIEW_SIZE: f32 = 13.5;
    /// `.note-content > * + * { margin-top: 0.7em }`.
    pub const BLOCK_GAP_EM: f32 = 0.7;
    /// `.note-content > :first-child { margin-top: 0.4em }` (headings only: `h1,h2,h3 { margin: 0.9em 0 0.2em }`).
    pub const FIRST_CHILD_MARGIN_TOP_EM: f32 = 0.4;
    /// Headings: weight 650, line-height 1.25, letter-spacing -0.01em; sizes 1.55 / 1.3 / 1.1 em;
    /// margin `0.9em 0 0.2em`.
    pub const HEADING_WEIGHT: u16 = 650;
    pub const HEADING_LINE_HEIGHT: f32 = 1.25;
    pub const HEADING_TRACKING_EM: f32 = -0.01;
    pub const H1_EM: f32 = 1.55;
    pub const H2_EM: f32 = 1.3;
    pub const H3_EM: f32 = 1.1;
    pub const HEADING_MARGIN_TOP_EM: f32 = 0.9;
    pub const HEADING_MARGIN_BOTTOM_EM: f32 = 0.2;
    /// `ul, ol { margin: 0.25em 0; padding-left: 1.5em }`; `li + li { margin-top: 0.15em }`.
    pub const LIST_MARGIN_Y_EM: f32 = 0.25;
    pub const LIST_INDENT_EM: f32 = 1.5;
    pub const LIST_ITEM_GAP_EM: f32 = 0.15;
    /// Task lists (`ul[data-type=taskList]`): no padding, `li` gap 0.5em, padding `0.2em 0`; the
    /// checkbox label is one line (1.55em) tall and centres the box.
    pub const TASK_GAP_EM: f32 = 0.5;
    pub const TASK_PAD_Y_EM: f32 = 0.2;
    /// `input[type=checkbox] { width / height: 14px; border-radius: 4px; border: 1.5px solid var(--note-accent) }`;
    /// checked: filled `--note-accent` with `inset 0 0 0 2px var(--bg)`. Checked text is `--text-2`, not struck through.
    pub const CHECKBOX: f32 = 14.0;
    pub const CHECKBOX_RADIUS: f32 = 4.0;
    pub const CHECKBOX_BORDER: f32 = 1.5;
    pub const CHECKBOX_CHECKED_INSET: f32 = 2.0;
    /// `blockquote { margin: 0.4em 0; padding-left: 0.9em; border-left: 3px solid var(--border); color: --text-2 }`.
    pub const QUOTE_MARGIN_Y_EM: f32 = 0.4;
    pub const QUOTE_PAD_LEFT_EM: f32 = 0.9;
    pub const QUOTE_BAR: f32 = 3.0;
    /// Inline `code { font-family: mono; font-size: 0.88em; padding: 0.1em 0.35em; border-radius: 5px; background: --kbd }`.
    pub const CODE_SIZE_EM: f32 = 0.88;
    pub const CODE_PAD_Y_EM: f32 = 0.1;
    pub const CODE_PAD_X_EM: f32 = 0.35;
    pub const CODE_RADIUS: f32 = 5.0;
    /// `hr { border-top: 1px solid var(--border); margin: 1em 0 }`.
    pub const HR_MARGIN_Y_EM: f32 = 1.0;
    /// `img { max-width: 100%; margin: 0.5em 0; border-radius: 8px }`; selected: `outline: 2px solid`.
    pub const IMAGE_MARGIN_Y_EM: f32 = 0.5;
    pub const IMAGE_RADIUS: f32 = 8.0;
    /// `::selection`: `--note-accent` at 35% (`color-mix(in srgb, var(--note-accent) 35%, transparent)`).
    pub const SELECTION_ALPHA: f32 = 0.35;
    /// Links use `--note-accent`, underlined (offset 2px, thickness 1px). Caret colour is `--text`.
    pub const LINK_UNDERLINE_OFFSET: f32 = 2.0;
    /// `.note-content p.is-empty::before` placeholder colour is `--text-3`.
    ///
    /// `.note-scroll` scrollbar: 10px, thumb `--kbd`, radius 10, 3px inset.
    pub const SCROLLBAR_W: f32 = 10.0;

    /// Code card (`.note-content .code-card`): min-height 100, margin `0.7em 0`, padding `8px 10px 14px 12px`,
    /// radius 10, fill `Theme::code_card()`. Code text `0.9em`, `pre { margin: 6px 0 0 }`.
    pub const CODE_CARD_MIN_HEIGHT: f32 = 100.0;
    pub const CODE_CARD_MARGIN_Y_EM: f32 = 0.7;
    pub const CODE_CARD_PAD_TOP: f32 = 8.0;
    pub const CODE_CARD_PAD_RIGHT: f32 = 10.0;
    pub const CODE_CARD_PAD_BOTTOM: f32 = 14.0;
    pub const CODE_CARD_PAD_LEFT: f32 = 12.0;
    pub const CODE_CARD_RADIUS: f32 = 10.0;
    pub const CODE_CARD_TEXT_EM: f32 = 0.9;
    pub const CODE_CARD_PRE_MARGIN_TOP: f32 = 6.0;
    /// `.code-head { gap: 6px; justify-content: flex-end }`; `.code-lang { height: 24px; padding: 0 4px 0 6px;
    /// border-radius: 5px; gap: 4px; font-size: 13px; font-weight: 500 }`; `.code-copy { 24 x 24; radius 5 }`.
    pub const CODE_HEAD_GAP: f32 = 6.0;
    pub const CODE_LANG_HEIGHT: f32 = 24.0;
    pub const CODE_LANG_PAD_LEFT: f32 = 6.0;
    pub const CODE_LANG_PAD_RIGHT: f32 = 4.0;
    pub const CODE_LANG_RADIUS: f32 = 5.0;
    pub const CODE_LANG_GAP: f32 = 4.0;
    pub const CODE_LANG_SIZE: f32 = 13.0;
    pub const CODE_LANG_WEIGHT: u16 = 500;
    pub const CODE_COPY: f32 = 24.0;
    pub const CODE_COPY_RADIUS: f32 = 5.0;

    /// Zoom (`--zoom`) multiplies `BASE_SIZE`; the default is 1.
    pub const ZOOM_DEFAULT: f32 = 1.0;

    /// Convenience: the `::selection` colour for a given accent.
    pub const fn selection(accent: Rgba) -> Rgba {
        accent.with_alpha(SELECTION_ALPHA)
    }
}

// ------------------------------------------------------------------ format bar

pub mod format_bar {
    /// `.format-bar { height: 34px; padding: 0 6px; justify-content: center; border-top: 0; background: none }`;
    /// from the Dock it has `border-top: 0.4px solid` `--text-2` @ 50%.
    pub const HEIGHT: f32 = 34.0;
    pub const PAD_X: f32 = 6.0;
    pub const FROM_DOCK_BORDER: f32 = 0.4;
    /// `.fb-center { gap: 2px }`.
    pub const CENTER_GAP: f32 = 2.0;
    /// `.fb-btn { height: 26px; min-width: 26px; padding: 0 4px; border-radius: 5px; gap: 1px }`;
    /// `.drop` padding `0 3px 0 5px`; active/hover fill `--sel`; `.from-dock` radius 6.
    pub const BTN_HEIGHT: f32 = 26.0;
    pub const BTN_MIN_WIDTH: f32 = 26.0;
    pub const BTN_PAD_X: f32 = 4.0;
    pub const BTN_RADIUS: f32 = 5.0;
    pub const BTN_GAP: f32 = 1.0;
    pub const DROP_PAD_LEFT: f32 = 5.0;
    pub const DROP_PAD_RIGHT: f32 = 3.0;
    pub const BTN_RADIUS_FROM_DOCK: f32 = 6.0;
    /// `.fb-sep { width: 1px; height: 14px; margin: 0 5px; background: --kbd-border }`.
    pub const SEP_W: f32 = 1.0;
    pub const SEP_HEIGHT: f32 = 14.0;
    pub const SEP_MARGIN_X: f32 = 5.0;
    /// `.fb-close { right: 8px; width / height: 24px; color: --text-3 }` (hover `--text-2`).
    pub const CLOSE_RIGHT: f32 = 8.0;
    pub const CLOSE_SIZE: f32 = 24.0;
    /// `.fb-menu { bottom: calc(100% + 6px); width: 210px; padding: 5px; border-radius: 9px }`, fill `--panel`,
    /// border `--border`, shadow `0 12px 32px rgba(0,0,0,.35), 0 2px 6px rgba(0,0,0,.2)`.
    pub const MENU_OFFSET: f32 = 6.0;
    pub const MENU_WIDTH: f32 = 210.0;
    pub const MENU_PAD: f32 = 5.0;
    pub const MENU_RADIUS: f32 = 9.0;
    /// `.fb-menu button { height: 30px; padding: 0 8px; gap: 10px; border-radius: 6px; font-size: 13px; font-weight: 500 }`;
    /// `.on` is `--note-accent`; `.fb-key` is 11.5px `--text-3`.
    pub const MENU_ITEM_HEIGHT: f32 = 30.0;
    pub const MENU_ITEM_PAD_X: f32 = 8.0;
    pub const MENU_ITEM_GAP: f32 = 10.0;
    pub const MENU_ITEM_RADIUS: f32 = 6.0;
    pub const MENU_ITEM_SIZE: f32 = 13.0;
    pub const MENU_ITEM_WEIGHT: u16 = 500;
    pub const MENU_KEY_SIZE: f32 = 11.5;
}

// ------------------------------------------------------------------ slash + emoji suggestion menu

pub mod suggest {
    /// `.suggest { width: 230px; max-height: 264px; padding: 5px; border-radius: 10px }`, fill `--panel`,
    /// border `--border`, shadow `0 12px 32px rgba(0,0,0,.3), 0 2px 6px rgba(0,0,0,.18)`; z-index 50.
    pub const WIDTH: f32 = 230.0;
    pub const MAX_HEIGHT: f32 = 264.0;
    pub const PAD: f32 = 5.0;
    pub const RADIUS: f32 = 10.0;
    /// `.suggest-item { height: 30px; padding: 0 8px; gap: 8px; border-radius: 6px; font-size: 13px }`; selected `--sel`.
    pub const ITEM_HEIGHT: f32 = 30.0;
    pub const ITEM_PAD_X: f32 = 8.0;
    pub const ITEM_GAP: f32 = 8.0;
    pub const ITEM_RADIUS: f32 = 6.0;
    pub const ITEM_SIZE: f32 = 13.0;
    /// `.suggest-icon { font-size: 16px; width: 20px; text-align: center }`.
    pub const ICON_SIZE: f32 = 16.0;
    pub const ICON_WIDTH: f32 = 20.0;
    /// `.suggest-hint { font: 11.5px mono; color: --text-3 }`.
    pub const HINT_SIZE: f32 = 11.5;
    /// `.suggest-empty { padding: 8px; font-size: 13px; color: --text-2 }`.
    pub const EMPTY_PAD: f32 = 8.0;
    pub const EMPTY_SIZE: f32 = 13.0;
}

// ------------------------------------------------------------------ Browse Notes and the link prompt

pub mod browse {
    use super::Shadow;

    /// `.overlay-backdrop { padding-top: 44px }`, content centred horizontally.
    pub const BACKDROP_PAD_TOP: f32 = 44.0;
    /// `.browse { width: min(400px, 100vw - 24px); max-height: calc(100vh - 60px); border-radius: 12px }`,
    /// fill `--panel`, border `--border`, shadow below.
    pub const WIDTH: f32 = 400.0;
    pub const SIDE_MARGIN: f32 = 12.0;
    pub const MAX_HEIGHT_INSET: f32 = 60.0;
    pub const RADIUS: f32 = 12.0;
    pub const SHADOW: [Shadow; 2] = [
        Shadow::new(0.0, 16.0, 40.0, super::Rgba::black(0.35)),
        Shadow::new(0.0, 2.0, 8.0, super::Rgba::black(0.2)),
    ];
    /// `.browse-search { height: 50px; padding: 0 16px; gap: 8px; border-bottom: 1px solid var(--sep) }`, input 16px.
    pub const SEARCH_HEIGHT: f32 = 50.0;
    pub const SEARCH_PAD_X: f32 = 16.0;
    pub const SEARCH_GAP: f32 = 8.0;
    pub const SEARCH_SIZE: f32 = 16.0;
    /// `.browse-list { padding: 4px 6px 6px }`; its `.section-title` padding is `10px 10px 6px`.
    pub const LIST_PAD_TOP: f32 = 4.0;
    pub const LIST_PAD_X: f32 = 6.0;
    pub const LIST_PAD_BOTTOM: f32 = 6.0;
    pub const SECTION_TITLE_PAD_TOP: f32 = 10.0;
    /// `.browse-row { min-height: 54px; padding: 7px 10px; gap: 8px; border-radius: 8px }`; selected `--sel`;
    /// `.link` rows have min-height 34.
    pub const ROW_MIN_HEIGHT: f32 = 54.0;
    pub const ROW_PAD_Y: f32 = 7.0;
    pub const ROW_PAD_X: f32 = 10.0;
    pub const ROW_GAP: f32 = 8.0;
    pub const ROW_RADIUS: f32 = 8.0;
    pub const LINK_ROW_MIN_HEIGHT: f32 = 34.0;
    /// `.browse-row .browse-title { font-size: 14.5px; font-weight: 500 }` (link rows: 13.5px / 400);
    /// `.browse-text { gap: 1px }`.
    pub const TITLE_SIZE: f32 = 14.5;
    pub const TITLE_WEIGHT: u16 = 500;
    pub const LINK_TITLE_SIZE: f32 = 13.5;
    pub const LINK_TITLE_WEIGHT: u16 = 400;
    pub const TEXT_GAP: f32 = 1.0;
    /// `.browse-row .browse-snippet { font-size: 13px; color: --text-3; gap: 5px }`.
    pub const SNIPPET_SIZE: f32 = 13.0;
    pub const SNIPPET_GAP: f32 = 5.0;
    /// `.browse-meta { font-size: 12px; color: --text-3 }`.
    pub const META_SIZE: f32 = 12.0;
    /// `.current-dot { width / height: 7px; background: --note-accent }` marks the open note.
    pub const CURRENT_DOT: f32 = 7.0;
    /// `.browse-empty { padding: 14px 10px; font-size: 13px }`.
    pub const EMPTY_PAD_Y: f32 = 14.0;
    pub const EMPTY_PAD_X: f32 = 10.0;
    pub const EMPTY_SIZE: f32 = 13.0;
    /// `.browse-actions { gap: 2px }` buttons 28 x 28, radius 6, `--text-2`.
    pub const ACTION_GAP: f32 = 2.0;
    pub const ACTION_BTN: f32 = 28.0;
    pub const ACTION_RADIUS: f32 = 6.0;
    /// `.link-prompt { width: min(360px, 100vw - 24px); height: 44px; padding: 0 12px; gap: 10px; border-radius: 10px }`,
    /// input 14px; `.link-hint { font-size: 11.5px; color: --text-3 }`.
    pub const LINK_WIDTH: f32 = 360.0;
    pub const LINK_HEIGHT: f32 = 44.0;
    pub const LINK_PAD_X: f32 = 12.0;
    pub const LINK_GAP: f32 = 10.0;
    pub const LINK_RADIUS: f32 = 10.0;
    pub const LINK_INPUT_SIZE: f32 = 14.0;
    pub const LINK_HINT_SIZE: f32 = 11.5;
    /// The shared action panel sits at `right: 10px; bottom: 10px; max-height: calc(100% - 60px)` in this window.
    pub const ACTION_PANEL_RIGHT: f32 = 10.0;
    pub const ACTION_PANEL_BOTTOM: f32 = 10.0;
    pub const ACTION_PANEL_MAX_HEIGHT_INSET: f32 = 60.0;
}

// ------------------------------------------------------------------ toast

pub mod toast {
    /// `.notes-toast { bottom: 44px; padding: 7px 12px; border-radius: 8px; font-size: 12.5px; max-width: calc(100% - 32px) }`,
    /// centred, fill `--panel`, border `--border`, shadow `0 8px 24px rgba(0,0,0,.25)`, z-index 30, fade 160 ms;
    /// `.failure` text is `--red`.
    pub const BOTTOM: f32 = 44.0;
    pub const PAD_Y: f32 = 7.0;
    pub const PAD_X: f32 = 12.0;
    pub const RADIUS: f32 = 8.0;
    pub const SIZE: f32 = 12.5;
    pub const SIDE_MARGIN: f32 = 16.0;
    pub const FADE_MS: u32 = 160;
    pub const SHADOW: super::Shadow = super::Shadow::new(0.0, 8.0, 24.0, super::Rgba::black(0.25));
}

// ------------------------------------------------------------------ pinned "glass" board

pub mod glass {
    use super::Shadow;

    /// `.notes-window.glass { background: color-mix(in srgb, var(--bg) var(--glass-bg, 50%), transparent) }`:
    /// background opacity defaults to 50%.
    pub const BG_PERCENT_DEFAULT: f32 = 50.0;
    /// `.notes-window.glass { border-color: color-mix(in srgb, var(--text) 14%, transparent) }`.
    pub const BORDER_TEXT_PERCENT: f32 = 14.0;
    /// `.notes-window.glass .notes-body { opacity: var(--glass-content, 1) }`.
    pub const CONTENT_OPACITY_DEFAULT: f32 = 1.0;
    /// Task checkbox fill in glass mode: `--bg` @ 70%; code card fill: `--bg` @ 60%.
    pub const CHECKBOX_BG_PERCENT: f32 = 70.0;
    pub const CODE_CARD_BG_PERCENT: f32 = 60.0;
    /// `.glass .note-content { text-shadow: 0 1px 2px --bg@85%, 0 0 8px --bg@60% }`.
    pub const TEXT_SHADOW_NEAR: (f32, f32, f32, f32) = (0.0, 1.0, 2.0, 0.85);
    pub const TEXT_SHADOW_FAR: (f32, f32, f32, f32) = (0.0, 0.0, 8.0, 0.6);
    /// `.glass-settings` (options button) is hidden at rest and fades in on hover, 140 ms.
    pub const SETTINGS_FADE_MS: u32 = 140;
    /// `.glass-pop { top: calc(100% + 6px); right: -34px; width: 250px; padding: 12px; gap: 10px; border-radius: 9px }`,
    /// fill `--panel`, border `--border`, shadow `0 12px 32px rgba(0,0,0,.35), 0 2px 6px rgba(0,0,0,.2)`.
    pub const POP_OFFSET: f32 = 6.0;
    pub const POP_RIGHT: f32 = -34.0;
    pub const POP_WIDTH: f32 = 250.0;
    pub const POP_PAD: f32 = 12.0;
    pub const POP_GAP: f32 = 10.0;
    pub const POP_RADIUS: f32 = 9.0;
    pub const POP_SHADOW: [Shadow; 2] = [
        Shadow::new(0.0, 12.0, 32.0, super::Rgba::black(0.35)),
        Shadow::new(0.0, 2.0, 6.0, super::Rgba::black(0.2)),
    ];
    /// `.glass-row { gap: 12px; font-size: 13px; font-weight: 500 }`; `.head` is `--text-2`, `small` is 11.5px / 1.35 `--text-3`.
    pub const ROW_GAP: f32 = 12.0;
    pub const ROW_SIZE: f32 = 13.0;
    pub const ROW_WEIGHT: u16 = 500;
    pub const ROW_SMALL_SIZE: f32 = 11.5;
    pub const ROW_SMALL_LINE_HEIGHT: f32 = 1.35;
    /// Switch: `36 x 18`, radius 9, 1px `--text-2` border; thumb 10 x 10 at (3, 3), travels 18px; on = `--note-accent`
    /// with a white thumb; transitions 120 / 140 ms.
    pub const SWITCH_W: f32 = 36.0;
    pub const SWITCH_H: f32 = 18.0;
    pub const SWITCH_THUMB: f32 = 10.0;
    pub const SWITCH_THUMB_INSET: f32 = 3.0;
    pub const SWITCH_TRAVEL: f32 = 18.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::Theme;

    #[test]
    fn accent_fallback_is_the_product_red() {
        assert_eq!(ACCENT_FALLBACK.to_hex(), "#d72b16");
        assert!((editor::selection(ACCENT_FALLBACK).a - 0.35).abs() < 1e-6);
    }

    #[test]
    fn window_sizes() {
        assert_eq!((window::DEFAULT_W, window::DEFAULT_H), (460.0, 520.0));
        assert!(window::MIN_W < window::DEFAULT_W && window::MIN_H < window::DEFAULT_H);
        assert_eq!(window::DOCK_W, 464.0);
    }

    #[test]
    fn headings_scale_down() {
        assert!(editor::H1_EM > editor::H2_EM && editor::H2_EM > editor::H3_EM && editor::H3_EM > 1.0);
    }

    #[test]
    fn code_card_uses_the_theme_mix() {
        let c = Theme::DARK.code_card();
        assert!(c.r > Theme::DARK.bg.r);
        assert_eq!(footer::HEIGHT, 38.0);
        assert_eq!(toolbar::HEIGHT, 36.0);
        assert_eq!(format_bar::HEIGHT, 34.0);
    }

    #[test]
    fn close_hover_is_the_windows_red() {
        assert_eq!(toolbar::CLOSE_HOVER.to_hex(), "#c42b1c");
    }
}
