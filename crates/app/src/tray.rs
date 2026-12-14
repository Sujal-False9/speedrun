//! The tray icon and menu (main.cjs:450-473, focus.cjs:620-640).

use std::sync::Arc;

use focus_engine::{FocusSession, Status};
use rune::{Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

use crate::hub::{self, Cmd};

/// `public/brand/raycast-appicon.png` (Raycast press kit), the Electron app's window and tray icon.
pub const APP_ICON_PNG: &[u8] = include_bytes!("../assets/raycast-appicon.png");

/// Electron resizes the app icon to 16 x 16 for the tray (main.cjs:451).
const TRAY_SIZE: u32 = 16;

/// Decodes the app icon and box-filters it to `size` (premultiplied while averaging).
pub fn app_icon(size: u32) -> Option<TrayIcon> {
    let cache = rune::ImageCache::new(Arc::new(|| {}));
    let img = cache.load(APP_ICON_PNG);
    let _ = img.wait();
    let (w, h, rgba) = img.pixels().to_rgba()?;
    if w == 0 || h == 0 {
        return None;
    }
    let mut out = vec![0u8; (size * size * 4) as usize];
    for oy in 0..size {
        for ox in 0..size {
            let (x0, x1) = (ox * w / size, ((ox + 1) * w / size).max(ox * w / size + 1));
            let (y0, y1) = (oy * h / size, ((oy + 1) * h / size).max(oy * h / size + 1));
            let mut acc = [0f64; 4];
            let mut n = 0f64;
            for y in y0..y1.min(h) {
                for x in x0..x1.min(w) {
                    let i = ((y * w + x) * 4) as usize;
                    let a = f64::from(rgba[i + 3]) / 255.0;
                    acc[0] += f64::from(rgba[i]) * a;
                    acc[1] += f64::from(rgba[i + 1]) * a;
                    acc[2] += f64::from(rgba[i + 2]) * a;
                    acc[3] += a;
                    n += 1.0;
                }
            }
            let o = ((oy * size + ox) * 4) as usize;
            if acc[3] > 0.0 {
                for c in 0..3 {
                    out[o + c] = (acc[c] / acc[3]).round().clamp(0.0, 255.0) as u8;
                }
                out[o + 3] = (acc[3] / n * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Some(TrayIcon::rgba(size, size, out))
}

/// Starts the tray; events go to the coordinator. `None` when the shell has no tray.
pub fn start(tooltip: &str) -> Option<Tray> {
    let icon = app_icon(TRAY_SIZE)?;
    let spec = TraySpec::new("dev.raycast-rune", "Raycast Rune", icon).tooltip(tooltip);
    match Tray::new(spec, |ev| match ev {
        // main.cjs:454: a left click shows the launcher.
        TrayEvent::Activate { .. } => hub::send(Cmd::TrayActivate),
        TrayEvent::Menu(id) => hub::send(Cmd::Tray(id)),
        _ => {}
    }) {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("raycast-rune: tray unavailable: {e}");
            None
        }
    }
}

/// focus.cjs `trayItems()` (focus.cjs:620-633).
fn focus_items(s: Option<&FocusSession>, now: i64) -> Vec<TrayItem> {
    let Some(s) = s else { return Vec::new() };
    let mut v = vec![TrayItem::action("focus-label", focus_engine::tray_label(s, now)).enabled(false)];
    if s.in_taskbar {
        v.push(TrayItem::action("focus-show-bar", "Show Focus Bar"));
    }
    if s.status == Status::Running {
        v.push(TrayItem::action("focus-pause", "Pause Focus Session"));
    }
    if s.status == Status::Paused {
        v.push(TrayItem::action("focus-resume", "Resume Focus Session"));
    }
    if s.status != Status::Completed {
        v.push(TrayItem::action("focus-complete", "Complete Focus Session"));
    }
    v.push(TrayItem::Separator);
    v
}

/// main.cjs `refreshTray()` (main.cjs:459-473). The double space before `(` is literal.
pub fn menu(session: Option<&FocusSession>, now: i64, launcher_hotkey: Option<&str>, dock_hotkey: Option<&str>) -> Vec<TrayItem> {
    let suffix = |h: Option<&str>| h.map(|h| format!("  ({h})")).unwrap_or_default();
    let mut v = focus_items(session, now);
    v.push(TrayItem::action("open-launcher", format!("Open Launcher{}", suffix(launcher_hotkey))));
    v.push(TrayItem::action("dock", format!("Productivity Dock{}", suffix(dock_hotkey))));
    v.push(TrayItem::action("notes", "Raycast Notes"));
    v.push(TrayItem::action("speedrun-history", "Speedrun History"));
    v.push(TrayItem::action("focus-start", "Start Focus Session"));
    v.push(TrayItem::Separator);
    v.push(TrayItem::action("quit", "Quit"));
    v
}

/// `focus.trayTooltip() || "Raycast clone · {hotkey or 'no hotkey'}"` (main.cjs:456). The app's
/// own name replaces "Raycast clone".
pub fn tooltip(session: Option<&FocusSession>, now: i64, launcher_hotkey: Option<&str>) -> String {
    focus_engine::tray_tooltip(session, now).unwrap_or_else(|| format!("Raycast Rune \u{b7} {}", launcher_hotkey.unwrap_or("no hotkey")))
}
