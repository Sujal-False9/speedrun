//! Every Win32 call the Raycast clone makes, as safe Rust. See ../../AGENTS.md for what this crate
//! owns.
//!
//! The Electron app did this work in a long-lived PowerShell child (`electron/helper.ps1`, driven
//! by `electron/helper.cjs`) plus a few Electron APIs in `electron/main.cjs` and
//! `electron/notes.cjs`. Here each command is a plain function. `unsafe` is confined to small
//! functions whose `SAFETY` comments name the invariant they rely on.
//!
//! Threading: everything here blocks (some calls for up to a few hundred milliseconds, app
//! indexing for seconds). Call it from a worker thread, never the UI thread. Functions that need
//! COM initialise it for the calling thread themselves.
//!
//! Not here: power suspend/resume notifications (focus.cjs:452-464 pauses a session on sleep).
//! The UI layer receives `WM_POWERBROADCAST` on its own window and should forward it to the
//! Focus engine.

#![cfg(windows)]

mod apps;
mod clipboard;
mod com;
mod error;
mod files;
mod http;
mod icon;
mod input;
mod process;
mod settings;
mod shell;
mod snap;
mod system;
mod util;

pub use apps::{App, index_apps, open_app};
pub use clipboard::{Clip, ClipboardWatcher, MAX_CLIP_CHARS, copy, copy_html, paste, read_text};
pub use error::{Error, Result};
pub use files::{FILE_INDEX_REFRESH, FileHit, FileIndex};
pub use http::{HttpResponse, http_request};
pub use http::http_stream;
pub mod chat_security;
pub use icon::{ICON_SIZE, Icon, file_icon};
pub use process::{Foreground, Hwnd, RunningApp, close_app, close_tab, focus_window, foreground, running_apps};
pub use settings::{AUTOSTART_VALUE, DEFAULT_ACCENT, accent_color, is_autostart, set_autostart};
pub use shell::{open_path, open_url, reveal_path};
pub use snap::{Layout, SnapOutcome, snap};
pub use system::{SystemCommand, run_system};
