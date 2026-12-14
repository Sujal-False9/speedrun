//! Focus notifications (focus.cjs `notify`, focus.cjs:307-312) as Windows toasts through
//! `rune-notify`.
//!
//! Electron's `Notification` posts under `app.setAppUserModelId('dev.raycast-clone')`. A Rune
//! process needs a registered identity first: [`register`] writes
//! `HKCU\Software\Classes\AppUserModelId\dev.raycast-rune` (name and icon) and sets the process's
//! AppUserModelID. Without it toasts are skipped (logged), as Electron does when
//! `Notification.isSupported()` is false.

use crate::hub::{self, Cmd};

pub const APP_ID: &str = "dev.raycast-rune";
const APP_NAME: &str = "Raycast Rune";

/// Writes the icon next to the data and registers the toast identity. Blocking; call it off the
/// UI thread, before windows open.
pub fn register() {
    let icon = app_core::store::data_path("app-icon.png");
    if let Some(p) = &icon {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if !p.exists() {
            let _ = std::fs::write(p, crate::tray::APP_ICON_PNG);
        }
    }
    let mut id = rune_notify::Identity::new(APP_ID, APP_NAME);
    if let Some(p) = icon {
        id = id.icon(p);
    }
    if let Err(e) = rune_notify::register(&id) {
        eprintln!("raycast-rune: notifications unavailable: {e}");
    }
}

/// Click handling: `Break's over` resumes the session (focus.cjs:507-509).
pub fn init() {
    rune_notify::on_click(|click| {
        if click.get("action") == Some("resume") {
            hub::send(Cmd::BreakNotificationClicked);
        }
    });
}

pub fn post(seq: u64, title: &str, body: &str, resume_on_click: bool) {
    let mut n = rune_notify::Notification::new(format!("focus-{seq}"), title).body(body).sound(true);
    if resume_on_click {
        n = n.info("action", "resume");
    }
    if !rune_notify::post(&n) {
        eprintln!("raycast-rune: notification not shown: {title}: {body}");
    }
}
