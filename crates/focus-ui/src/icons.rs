//! The icons the Focus UI draws: Raycast's own set (`@raycast/icons`, MIT, the SVGs the Electron
//! app renders through `src/icons.tsx`) and the Raycast mark (`src/launcher/ui.tsx:75-86`).
//!
//! Raycast icons have a fixed stroke weight: the `strokeWidth` the Electron call sites pass
//! (`FocusBar.tsx:102-122`) is ignored by `icons.tsx`, so it is ignored here too.

use rune::Icon;

/// `CirclePause` = `PauseIcon`.
pub static PAUSE: Icon = Icon::svg(
    "focus-pause",
    r#"<svg viewBox="0 0 16 16" fill="none"><circle cx="8" cy="8" r="6.25" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"/><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M6.25 5.75v4.5M9.75 5.75v4.5"/></svg>"#,
);

/// `CirclePlay` / `PlayCircle` = `PlayIcon`.
pub static PLAY: Icon = Icon::svg(
    "focus-play",
    r#"<svg viewBox="0 0 16 16" fill="none"><path fill="currentColor" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M6.75 10.25v-4.5L10.25 8l-3.5 2.25Z"/><circle cx="8" cy="8" r="6.25" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"/></svg>"#,
);

/// `CircleCheck` = `CheckCircleIcon`.
pub static CHECK_CIRCLE: Icon = Icon::svg(
    "focus-check-circle",
    r#"<svg viewBox="0 0 16 16" fill="none"><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M10.25 5.75s-2.385 2.54-3 4.5l-1.5-1.5m8.5-.75a6.25 6.25 0 1 1-12.5 0 6.25 6.25 0 0 1 12.5 0Z"/></svg>"#,
);

/// `Ellipsis` = `EllipsisIcon`.
pub static ELLIPSIS: Icon = Icon::svg(
    "focus-ellipsis",
    r#"<svg viewBox="0 0 16 16" fill="none"><circle cx="8" cy="8" r="1.5" fill="currentColor"/><circle cx="12.5" cy="8" r="1.5" fill="currentColor"/><circle cx="3.5" cy="8" r="1.5" fill="currentColor"/></svg>"#,
);

/// `GripVertical` = `DragHandleIcon`.
pub static DRAG_HANDLE: Icon = Icon::svg(
    "focus-drag-handle",
    r#"<svg viewBox="0 0 16 16" fill="none"><path fill="currentColor" fill-rule="evenodd" d="M5.5 1a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3Zm0 5.5a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3Zm-1.5 7a1.5 1.5 0 1 1 3 0 1.5 1.5 0 0 1-3 0ZM10.5 1a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3ZM9 8a1.5 1.5 0 1 1 3 0 1.5 1.5 0 0 1-3 0Zm1.5 4a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3Z" clip-rule="evenodd"/></svg>"#,
);

/// `Plus` = `PlusIcon`.
pub static PLUS: Icon = Icon::svg(
    "focus-plus",
    r#"<svg viewBox="0 0 16 16" fill="none"><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M8 3.75v8.5M12.25 8h-8.5"/></svg>"#,
);

/// `RaycastLogo` (`src/launcher/ui.tsx:75-86`), drawn in the element's colour.
pub static RAYCAST_LOGO: Icon = Icon::svg(
    "raycast-logo",
    r#"<svg viewBox="0 0 228 228"><path fill-rule="evenodd" clip-rule="evenodd" fill="currentColor" d="M57 147.207V171L-0.0518799 113.948L11.9031 102.084L57 147.207ZM80.7932 171H57L114.052 228.052L125.955 216.149L80.7932 171ZM216.11 125.89L228 114L114 0L102.11 11.8901L147.155 57H119.926L88.4822 25.5826L76.5792 37.4727L96.1583 57.0519H82.5307V145.521H171V131.907L190.579 151.486L202.469 139.583L171 108.048V80.8192L216.11 125.89ZM62.9515 51.0485L51.0614 62.9516L63.8203 75.7104L75.7104 63.8073L62.9515 51.0485ZM164.193 152.29L152.341 164.18L165.1 176.939L177.003 165.048L164.193 152.29ZM37.4208 76.5792L25.5307 88.4693L57 119.952V96.1454L37.4208 76.5792ZM131.842 171H108.048L139.531 202.469L151.421 190.579L131.842 171Z"/></svg>"#,
);

// ------------------------------------------------------------------ category and item icons (fields.tsx:6-15)

/// `Users` = `TwoPeopleIcon`.
pub static USERS: Icon = Icon::svg(
    "focus-users",
    r#"<svg viewBox="0 0 16 16" fill="none"><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M12 6.5a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0ZM7.5 3.5a1.75 1.75 0 1 1-3.5 0 1.75 1.75 0 0 1 3.5 0ZM10.25 10.75c-1.716 0-3.127.356-3.75 1.75-.447 1 .231 1.75 1.075 1.75h5.35c.844 0 1.522-.75 1.075-1.75-.623-1.394-2.034-1.75-3.75-1.75ZM6 7.755a5.931 5.931 0 0 0-.25-.005c-1.715 0-3.127.356-3.75 1.75-.337.753 0 1.75 1.075 1.75H4.25"/></svg>"#,
);

/// `MessageCircle` = `SpeechBubbleIcon`.
pub static MESSAGE: Icon = Icon::svg(
    "focus-message",
    r#"<svg viewBox="0 0 16 16" fill="none"><path fill="currentColor" d="M4.75 12.124h.75a.75.75 0 0 0-.563-.726l-.187.726Zm0 2.126H4a.75.75 0 0 0 1.172.62l-.422-.62Zm2.941-2v-.75a.75.75 0 0 0-.422.13l.422.62ZM2.5 5.75A3.25 3.25 0 0 1 5.75 2.5V1A4.75 4.75 0 0 0 1 5.75h1.5Zm0 2.5v-2.5H1v2.5h1.5Zm2.437 3.148A3.252 3.252 0 0 1 2.5 8.25H1a4.752 4.752 0 0 0 3.563 4.6l.374-1.452ZM5.5 14.25v-2.126H4v2.126h1.5Zm1.77-2.62-2.942 2 .844 1.24 2.94-2-.843-1.24Zm2.98-.13H7.691V13h2.559v-1.5Zm3.25-3.25a3.25 3.25 0 0 1-3.25 3.25V13A4.75 4.75 0 0 0 15 8.25h-1.5Zm0-2.5v2.5H15v-2.5h-1.5ZM10.25 2.5a3.25 3.25 0 0 1 3.25 3.25H15A4.75 4.75 0 0 0 10.25 1v1.5Zm-4.5 0h4.5V1h-4.5v1.5Z"/></svg>"#,
);

/// `Newspaper` = `ParagraphIcon`.
pub static NEWSPAPER: Icon = Icon::svg(
    "focus-newspaper",
    r#"<svg viewBox="0 0 16 16" fill="none"><path stroke="currentColor" stroke-linecap="round" stroke-width="1.5" d="M2.75 2.75h10.5m-10.5 10.5H8m-5.25-3.5h10.5m-10.5-3.5h10.5"/></svg>"#,
);

/// `ShoppingCart` = `CartIcon`.
pub static CART: Icon = Icon::svg(
    "focus-cart",
    r#"<svg viewBox="0 0 16 16" fill="none"><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 14h.01M11 14h.01"/><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M4.066 4.75H14.25l-1.566 5.088a2 2 0 0 1-1.911 1.412H6.55a2 2 0 0 1-1.99-1.79l-.623-5.92A2 2 0 0 0 1.95 1.75H1.75"/></svg>"#,
);

/// `Gamepad2` = `GameControllerIcon`.
pub static GAMEPAD: Icon = Icon::svg(
    "focus-gamepad",
    r#"<svg viewBox="0 0 16 16" fill="none"><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" d="M10.5 8a.5.5 0 1 1-1 0 .5.5 0 0 1 1 0ZM6.5 8a.5.5 0 1 1-1 0 .5.5 0 0 1 1 0Z"/><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M8 3.75v-2m2.502 10.45.235.796c.22.742.922 1.254 1.722 1.254 1.073 0 1.905-.904 1.778-1.933l-.513-4.158c-.31-2.515-2.52-4.409-5.144-4.409H7.42c-2.624 0-4.834 1.894-5.144 4.409l-.513 4.158c-.127 1.029.705 1.933 1.778 1.933.8 0 1.502-.512 1.722-1.254l.235-.795c.255-.859 1.068-.451 1.993-.451h1.018c.925 0 1.738-.408 1.993.45Z"/></svg>"#,
);

/// `Briefcase` = `FolderIcon`.
pub static BRIEFCASE: Icon = Icon::svg(
    "focus-briefcase",
    r#"<svg viewBox="0 0 16 16" fill="none"><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M1.75 4.75h11.5m0 0a1 1 0 0 1 1 1v6.5a2 2 0 0 1-2 2h-8.5a2 2 0 0 1-2-2v-8.5a2 2 0 0 1 2-2h2.342a2 2 0 0 1 1.506.683l1.728 1.976a1 1 0 0 0 .753.341h3.171Z"/></svg>"#,
);

/// `Star` = `StarIcon`.
pub static STAR: Icon = Icon::svg(
    "focus-star",
    r#"<svg viewBox="0 0 16 16" fill="none"><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7.434 2.171a.591.591 0 0 1 1.132 0L9.62 5.608c.077.25.306.42.566.42h3.47c.567 0 .81.726.36 1.073l-2.858 2.2a.6.6 0 0 0-.206.652l1.08 3.52c.17.556-.468 1.005-.927.652L8.36 12.01a.589.589 0 0 0-.72 0l-2.745 2.114c-.459.353-1.096-.096-.926-.652l1.08-3.52a.6.6 0 0 0-.207-.651L1.984 7.1c-.45-.347-.207-1.072.36-1.072h3.47c.26 0 .49-.171.566-.421L7.434 2.17Z"/></svg>"#,
);

/// `AppWindow` = `AppWindowIcon` (an app item without its own icon).
pub static APP_WINDOW: Icon = Icon::svg(
    "focus-app-window",
    r#"<svg viewBox="0 0 16 16" fill="none"><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M14.25 4.75v-1a2 2 0 0 0-2-2h-8.5a2 2 0 0 0-2 2v1m12.5 0v7.5a2 2 0 0 1-2 2h-8.5a2 2 0 0 1-2-2v-7.5m12.5 0H1.75"/></svg>"#,
);

/// `Globe` = `Globe01Icon` (a website item).
pub static GLOBE: Icon = Icon::svg(
    "focus-globe",
    r#"<svg viewBox="0 0 16 16" fill="none"><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9.093 2.094S10.531 4.083 10.531 8s-1.438 5.906-1.438 5.906M6.907 2.094S5.469 4.083 5.469 8s1.438 5.906 1.438 5.906M1.755 8h12.49m.005 0a6.25 6.25 0 1 1-12.5 0 6.25 6.25 0 0 1 12.5 0Z"/></svg>"#,
);

/// `CATEGORY_ICONS` (fields.tsx:6-15): the icon for a category's icon name, `Star` for unknown names
/// (fields.tsx:191, 236).
pub fn category_icon(name: &str) -> &'static Icon {
    match name {
        "users" => &USERS,
        "play" => &PLAY,
        "message" => &MESSAGE,
        "newspaper" => &NEWSPAPER,
        "cart" => &CART,
        "gamepad" => &GAMEPAD,
        "briefcase" => &BRIEFCASE,
        _ => &STAR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_engine_icon_name_has_its_own_icon() {
        for name in focus_engine::CATEGORY_ICONS {
            let icon = category_icon(name);
            assert!(name == "star" || !std::ptr::eq(icon, &STAR), "{name} fell back to star");
        }
        assert!(std::ptr::eq(category_icon("nope"), &STAR));
    }

    #[test]
    fn icons_have_view_boxes() {
        for icon in [&PAUSE, &PLAY, &CHECK_CIRCLE, &ELLIPSIS, &DRAG_HANDLE, &PLUS, &USERS, &STAR, &GLOBE] {
            assert_eq!(icon.view_box(), Some([0.0, 0.0, 16.0, 16.0]), "{}", icon.name);
        }
        assert_eq!(RAYCAST_LOGO.view_box(), Some([0.0, 0.0, 228.0, 228.0]));
    }
}
