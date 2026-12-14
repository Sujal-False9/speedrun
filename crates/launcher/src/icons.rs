//! Icon helpers on top of the generated `icons_data` (`@raycast/icons`) and the few inline SVGs of
//! `ui.tsx` and `Launcher.tsx`.

use rune::Icon;

use crate::icons_data as ic;

/// The Raycast mark from `ui.tsx` (`RaycastLogo`), drawn in the current text colour.
pub static RAYCAST_LOGO: Icon = Icon::svg(
    "RaycastLogo",
    r##"<svg viewBox="0 0 228 228"><path fill-rule="evenodd" clip-rule="evenodd" fill="currentColor" d="M57 147.207V171L-0.0518799 113.948L11.9031 102.084L57 147.207ZM80.7932 171H57L114.052 228.052L125.955 216.149L80.7932 171ZM216.11 125.89L228 114L114 0L102.11 11.8901L147.155 57H119.926L88.4822 25.5826L76.5792 37.4727L96.1583 57.0519H82.5307V145.521H171V131.907L190.579 151.486L202.469 139.583L171 108.048V80.8192L216.11 125.89ZM62.9515 51.0485L51.0614 62.9516L63.8203 75.7104L75.7104 63.8073L62.9515 51.0485ZM164.193 152.29L152.341 164.18L165.1 176.939L177.003 165.048L164.193 152.29ZM37.4208 76.5792L25.5307 88.4693L57 119.952V96.1454L37.4208 76.5792ZM131.842 171H108.048L139.531 202.469L151.421 190.579L131.842 171Z"/></svg>"##,
);

/// `ReturnGlyph` in `ui.tsx`: the return key.
pub static RETURN_GLYPH: Icon = Icon::svg(
    "ReturnGlyph",
    r##"<svg viewBox="0 0 12 12"><path d="M9.5 2.5v4.25a1.25 1.25 0 0 1-1.25 1.25H2.75M4.75 5.75 2.5 8l2.25 2.25" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
);

/// The footer's actions button glyph (`Launcher.tsx`): two lines.
pub static MENU_GLYPH: Icon = Icon::svg(
    "MenuGlyph",
    r##"<svg viewBox="0 0 14 14"><path d="M2 5h10M2 9h6" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg>"##,
);

/// The category icon of `CATEGORY_ICONS` in `fields.tsx` (anything unknown is a star).
pub fn category_icon(key: &str) -> &'static Icon {
    match key {
        "users" => &ic::TWO_PEOPLE,
        "play" => &ic::PLAY,
        "message" => &ic::SPEECH_BUBBLE,
        "newspaper" => &ic::PARAGRAPH,
        "cart" => &ic::CART,
        "gamepad" => &ic::GAME_CONTROLLER,
        "briefcase" => &ic::FOLDER,
        _ => &ic::STAR,
    }
}
