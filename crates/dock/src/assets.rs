//! Icons and images the dock draws. The Dock Tray is the Rune header mark.
//! Shared controls and widget icons come from `@raycast/icons` and the Electron app's
//! `public/brand/{push-pin,clipboard-board,clipboard-list}.svg`.
//! Raster tiles are `public/brand/{focus-icon,notes-icon,spotify}.png`, copied to `assets/`.

use std::sync::OnceLock;

use rune::{Icon, Pixels};

/// `Xmark` (`@raycast/icons`), 16 viewBox, filled.
pub static XMARK: Icon = Icon {
    name: "dock-xmark",
    view: 16.0,
    body: r#"<path fill="currentColor" d="M3.084 11.888a.734.734 0 0 0 .006 1.022.74.74 0 0 0 1.022.006l3.885-3.89 3.891 3.89a.734.734 0 0 0 1.022-.006c.273-.286.28-.75 0-1.022L9.025 7.997l3.885-3.885a.728.728 0 0 0 0-1.022c-.285-.273-.749-.28-1.022-.006l-3.89 3.89-3.886-3.89c-.266-.267-.749-.28-1.022.006a.74.74 0 0 0-.006 1.022l3.891 3.885-3.89 3.89Z"/>"#,
};

pub static FOCUS_CLOSE: Icon = Icon::svg("dock-focus-close", include_str!("../assets/focus-close.svg"));
pub static FOCUS_CLOCK: Icon = Icon::svg("dock-focus-clock", include_str!("../assets/focus-clock.svg"));

/// `Plus`, stroked 1.5.
pub static PLUS: Icon = Icon {
    name: "dock-plus",
    view: 16.0,
    body: r#"<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M8 3.75v8.5M12.25 8h-8.5"/>"#,
};

/// `CirclePause` = `PauseIcon`.
pub static PAUSE: Icon = Icon::svg(
    "dock-pause",
    r#"<svg viewBox="0 0 16 16" fill="none"><circle cx="8" cy="8" r="6.25" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"/><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M6.25 5.75v4.5M9.75 5.75v4.5"/></svg>"#,
);

/// `CirclePlay` / `PlayCircle` = `PlayIcon`.
pub static PLAY: Icon = Icon::svg(
    "dock-play",
    r#"<svg viewBox="0 0 16 16" fill="none"><path fill="currentColor" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M6.75 10.25v-4.5L10.25 8l-3.5 2.25Z"/><circle cx="8" cy="8" r="6.25" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"/></svg>"#,
);

/// `CircleCheck` = `CheckCircleIcon`.
pub static CHECK_CIRCLE: Icon = Icon::svg(
    "dock-check-circle",
    r#"<svg viewBox="0 0 16 16" fill="none"><path stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M10.25 5.75s-2.385 2.54-3 4.5l-1.5-1.5m8.5-.75a6.25 6.25 0 1 1-12.5 0 6.25 6.25 0 0 1 12.5 0Z"/></svg>"#,
);

/// `Ellipsis` = `EllipsisIcon`.
pub static ELLIPSIS: Icon = Icon::svg(
    "dock-ellipsis",
    r#"<svg viewBox="0 0 16 16" fill="none"><circle cx="8" cy="8" r="1.5" fill="currentColor"/><circle cx="12.5" cy="8" r="1.5" fill="currentColor"/><circle cx="3.5" cy="8" r="1.5" fill="currentColor"/></svg>"#,
);

/// `GripVertical` = `DragHandleIcon`.
pub static DRAG_HANDLE: Icon = Icon::svg(
    "dock-drag-handle",
    r#"<svg viewBox="0 0 16 16" fill="none"><path fill="currentColor" fill-rule="evenodd" d="M5.5 1a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3Zm0 5.5a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3Zm-1.5 7a1.5 1.5 0 1 1 3 0 1.5 1.5 0 0 1-3 0ZM10.5 1a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3ZM9 8a1.5 1.5 0 1 1 3 0 1.5 1.5 0 0 1-3 0Zm1.5 4a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3Z" clip-rule="evenodd"/></svg>"#,
);

/// Productivity Dock header tile, based on the Dock Tray concept.
pub static DOCK_TRAY: Icon = Icon::svg("dock-tray", include_str!("../assets/dock-tray.svg"));

/// `push-pin.svg`, drawn as a mask in `currentColor` (dock.css `.dock-pin-icon`).
pub static PIN: Icon = Icon {
    name: "dock-pin",
    view: 15.0,
    body: r#"<path fill="currentColor" d="M8.30061 2.37895C8.62415 2.34496 8.87809 2.5372 9.03751 2.69662L13.3039 6.9624C13.4634 7.12184 13.655 7.37633 13.621 7.69994C13.5845 8.0452 13.3203 8.24085 13.1158 8.3431C13.1021 8.34995 13.0878 8.35585 13.0735 8.36132L9.86879 9.58644L8.64367 12.7918C8.6382 12.8061 8.63164 12.8204 8.62479 12.8341C8.52251 13.0386 8.3269 13.3029 7.98164 13.3393C7.65803 13.3733 7.40419 13.181 7.24475 13.0216L5.44092 11.2184L3.17165 13.4883C2.98943 13.6706 2.6938 13.6706 2.51157 13.4883C2.32954 13.3062 2.32959 13.0111 2.51157 12.8289L4.78149 10.5583L2.97831 8.75581C2.81893 8.59642 2.62674 8.34238 2.66064 8.01892C2.69701 7.67347 2.96191 7.47738 3.16644 7.37511L3.20811 7.35688L6.41281 6.13111L7.63858 2.92641L7.65681 2.8841C7.75909 2.67958 7.95524 2.4153 8.30061 2.37895ZM7.21025 6.65905C7.16289 6.7829 7.06522 6.88114 6.9414 6.92855L3.7074 8.16473L5.50732 9.96465C5.64803 9.94421 5.79611 9.98727 5.90441 10.0955C6.01253 10.2036 6.05478 10.3514 6.0346 10.4919L7.83517 12.2932L9.07136 9.05916L9.09154 9.01359C9.14372 8.91123 9.23246 8.83111 9.34086 8.78966L12.5742 7.55282L8.44643 3.42505L7.21025 6.65905Z"/>"#,
};

/// The Clipboard widget's composite icon (dock.css `.dock-clipboard-icon`): a 20 x 20 box with
/// `clipboard-board.svg` (15.8333 x 16.6667) at (2.0833, 1.6667) and `clipboard-list.svg`
/// (8.75 x 7.0833) at (5.4167, 7.5). Both SVGs carry their own colours.
pub static CLIPBOARD: Icon = Icon::svg(
    "dock-clipboard",
    r##"<svg viewBox="0 0 20 20"><g transform="translate(2.0833 1.6667)"><path d="M12.0833 0H3.75C1.67893 0 0 1.67893 0 3.75V12.9167C0 14.9877 1.67893 16.6667 3.75 16.6667H12.0833C14.1544 16.6667 15.8333 14.9877 15.8333 12.9167V3.75C15.8333 1.67893 14.1544 0 12.0833 0Z" fill="#F88716"/><path d="M12.0833 2.08337H3.74996C2.82948 2.08337 2.08329 2.82957 2.08329 3.75004V12.9167C2.08329 13.8372 2.82948 14.5834 3.74996 14.5834H12.0833C13.0038 14.5834 13.75 13.8372 13.75 12.9167V3.75004C13.75 2.82957 13.0038 2.08337 12.0833 2.08337Z" fill="white"/><path d="M4.99996 2.08337H10.8333V2.97623C10.8333 3.63099 10.0833 4.16671 9.16663 4.16671H6.66663C5.74996 4.16671 4.99996 3.63099 4.99996 2.97623V2.08337Z" fill="#686868"/></g><g transform="translate(5.4167 7.5)" fill="#969696"><path d="M0.833333 1.66667C1.29357 1.66667 1.66667 1.29357 1.66667 0.833333C1.66667 0.373096 1.29357 0 0.833333 0C0.373096 0 0 0.373096 0 0.833333C0 1.29357 0.373096 1.66667 0.833333 1.66667Z"/><path d="M7.91671 0H3.75004C3.2898 0 2.91671 0.373096 2.91671 0.833333C2.91671 1.29357 3.2898 1.66667 3.75004 1.66667H7.91671C8.37694 1.66667 8.75004 1.29357 8.75004 0.833333C8.75004 0.373096 8.37694 0 7.91671 0Z"/><path d="M0.833374 4.375C1.29361 4.375 1.66671 4.0019 1.66671 3.54167C1.66671 3.08143 1.29361 2.70833 0.833374 2.70833C0.373137 2.70833 4.06901e-05 3.08143 4.06901e-05 3.54167C4.06901e-05 4.0019 0.373137 4.375 0.833374 4.375Z"/><path d="M7.91671 2.70833H3.75004C3.2898 2.70833 2.91671 3.08143 2.91671 3.54167C2.91671 4.0019 3.2898 4.375 3.75004 4.375H7.91671C8.37694 4.375 8.75004 4.0019 8.75004 3.54167C8.75004 3.08143 8.37694 2.70833 7.91671 2.70833Z"/><path d="M0.833374 7.08333C1.29361 7.08333 1.66671 6.71024 1.66671 6.25C1.66671 5.78976 1.29361 5.41667 0.833374 5.41667C0.373137 5.41667 4.06901e-05 5.78976 4.06901e-05 6.25C4.06901e-05 6.71024 0.373137 7.08333 0.833374 7.08333Z"/><path d="M5.83337 5.41667H3.75004C3.2898 5.41667 2.91671 5.78976 2.91671 6.25C2.91671 6.71024 3.2898 7.08333 3.75004 7.08333H5.83337C6.29361 7.08333 6.66671 6.71024 6.66671 6.25C6.66671 5.78976 6.29361 5.41667 5.83337 5.41667Z"/></g></svg>"##,
);

/// Decoded raster tiles. Decoding happens once, on first use (a few KB of embedded PNG, no file
/// I/O); a PNG that fails to decode leaves an empty `Pixels`, which draws nothing.
pub struct Images {
    pub focus: Pixels,
    pub notes: Pixels,
    pub spotify: Pixels,
}

/// Decodes `bytes` and downsamples (in linear-premultiplied light) to fit `max_px`, the drawn size
/// at 2x, so a 939 px Spotify logo drawn at 14 pt doesn't alias. `Pixels` has no mips of its own.
fn decode(bytes: &[u8], max_px: u32) -> Pixels {
    let px = Pixels::new();
    if let Ok(img) = rune::image::png_rgba8(bytes) {
        let (w, h) = img.dimensions();
        let (nw, nh) = rune::image::scaled_dimensions(w, h, max_px);
        if let Ok((w, h, rgba)) = rune::image::downsample_rgba(w, h, img.into_raw(), nw, nh) {
            px.set(w, h, rgba);
        }
    }
    px
}

/// The shared tiles.
pub fn images() -> &'static Images {
    static IMAGES: OnceLock<Images> = OnceLock::new();
    IMAGES.get_or_init(|| Images {
        focus: decode(include_bytes!("../assets/focus-icon.png"), 36),
        // Drawn as `object-fit: cover` in 18 pt, then `scale(1.18)`: 21.2 pt tall at 2x.
        notes: decode(include_bytes!("../assets/notes-icon.png"), 47),
        spotify: decode(include_bytes!("../assets/spotify.png"), 28),
    })
}

/// Geist Variable and Geist Mono Variable (OFL, `assets/fonts/OFL.txt`) for `AppSpec::fonts`.
/// Electron bundles the same families through `@fontsource-variable/*` as WOFF2, which Rune can't
/// load, so these are the upstream TTFs.
pub const FONTS: &[&[u8]] = &[
    include_bytes!("../../focus-ui/assets/fonts/InterVariable-latin.ttf"),
    include_bytes!("../assets/fonts/Geist-Variable.ttf"),
    include_bytes!("../assets/fonts/GeistMono-Variable.ttf"),
];

/// Family names inside [`FONTS`].
pub const ROW_FAMILY: &str = "Geist";
pub const MONO_FAMILY: &str = "Geist Mono";
