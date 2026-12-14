//! Clipboard: history watcher, copy, copy-as-HTML and paste-into-previous-window.
//!
//! Ports main.cjs:250-350 (`readClipboardText`, `writeClipboardText`, `isConcealed`,
//! `watchClipboard`), `clipboard:copy`/`clipboard:paste` (main.cjs:547-560) and `notes:copy`
//! (notes.cjs:336-341).

use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::mpsc;
use std::thread::{JoinHandle, sleep};
use std::time::Duration;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable,
    OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, PostMessageW,
    PostQuitMessage, RegisterClassExW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE, WM_CLOSE, WM_DESTROY,
    WNDCLASSEXW,
};
use windows::core::{PCWSTR, w};

use crate::error::{Error, Result};
use crate::process::{Hwnd, focus_window, foreground};
use crate::util::{check_len, js_len};
use crate::input;

/// Clips longer than this (UTF-16 units) are not recorded (main.cjs:329).
pub const MAX_CLIP_CHARS: usize = 200_000;

/// A new clipboard text, as the watcher reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub text: String,
    /// The foreground app's name when the clip was seen (main.cjs:331-336), or empty.
    pub source: String,
}

/// main.cjs `lastText` (main.cjs:251): the last text seen or written, so our own copies and
/// unchanged clipboards are not recorded again.
static LAST_TEXT: Mutex<String> = Mutex::new(String::new());

fn set_last(text: &str) {
    if let Ok(mut l) = LAST_TEXT.lock() {
        text.clone_into(&mut l);
    }
}

// ------------------------------------------------------------------ low level

/// An open clipboard; closed on drop.
struct Open;

impl Open {
    /// `OpenClipboard`, retried for ~300 ms: right after a change, other clipboard listeners
    /// (Windows clipboard history, other managers) hold it briefly while they read.
    fn new() -> Result<Self> {
        let mut last = None;
        for _ in 0..30 {
            // SAFETY: a null owner is allowed; balanced by CloseClipboard in Drop.
            match unsafe { OpenClipboard(None) } {
                Ok(()) => return Ok(Open),
                Err(e) => last = Some(e),
            }
            sleep(Duration::from_millis(10));
        }
        Err(last.map(Error::from).unwrap_or_else(|| Error::Os("Clipboard is busy".into())))
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: only constructed after a successful OpenClipboard on this thread.
        let _ = unsafe { CloseClipboard() };
    }
}

fn format_id(name: PCWSTR) -> u32 {
    // SAFETY: `name` is a static NUL-terminated wide string.
    unsafe { RegisterClipboardFormatW(name) }
}

/// Bytes of clipboard format `fmt`. Requires an `Open` clipboard.
fn data_bytes(_open: &Open, fmt: u32) -> Option<Vec<u8>> {
    // SAFETY: the clipboard is open (`_open`), so the returned handle stays valid until we close
    // it. The lock is released before returning and we read only `GlobalSize` bytes.
    unsafe {
        let h = GetClipboardData(fmt).ok()?;
        let g = HGLOBAL(h.0);
        let size = GlobalSize(g);
        let p = GlobalLock(g) as *const u8;
        if p.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(p, size).to_vec();
        let _ = GlobalUnlock(g);
        Some(bytes)
    }
}

fn text_of(open: &Open) -> Option<String> {
    let bytes = data_bytes(open, CF_UNICODETEXT.0 as u32)?;
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(crate::util::from_wide(&units))
}

/// Password managers mark secrets so clipboard tools skip them (main.cjs:283-302):
/// `ExcludeClipboardContentFromMonitorProcessing` present, or `CanIncludeInClipboardHistory`
/// holding a zero DWORD.
fn concealed(open: &Open) -> bool {
    let exclude = format_id(w!("ExcludeClipboardContentFromMonitorProcessing"));
    // SAFETY: plain query on the open clipboard.
    if unsafe { IsClipboardFormatAvailable(exclude) }.is_ok() {
        return true;
    }
    let history = format_id(w!("CanIncludeInClipboardHistory"));
    // SAFETY: as above.
    if unsafe { IsClipboardFormatAvailable(history) }.is_ok() {
        if let Some(b) = data_bytes(open, history) {
            return b.len() >= 4 && b[..4] == [0, 0, 0, 0];
        }
    }
    false
}

/// Moves `bytes` into a movable global block and hands it to the clipboard as `fmt`.
fn set_data(_open: &Open, fmt: u32, bytes: &[u8]) -> Result<()> {
    // SAFETY: the block is `bytes.len()` long and we write exactly that much while it is locked.
    // On success the clipboard owns the block; on failure we free it.
    unsafe {
        let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let p = GlobalLock(g) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(g));
            return Err(Error::Os("GlobalLock failed".into()));
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        let _ = GlobalUnlock(g);
        if let Err(e) = SetClipboardData(fmt, Some(HANDLE(g.0))) {
            let _ = GlobalFree(Some(g));
            return Err(e.into());
        }
    }
    Ok(())
}

fn utf16z(text: &str) -> Vec<u8> {
    text.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect()
}

/// CF_HTML wrapper, byte for byte what Chromium's `HtmlToCFHtml` writes for a fragment with no
/// source URL (offsets are UTF-8 byte counts, 10 digits each).
fn cf_html(fragment: &str) -> Vec<u8> {
    const START: &str = "<html>\r\n<body>\r\n<!--StartFragment-->";
    const END: &str = "<!--EndFragment-->\r\n</body>\r\n</html>";
    let header_len = "Version:0.9\r\nStartHTML:\r\nEndHTML:\r\nStartFragment:\r\nEndFragment:\r\n".len() + 4 * 10;
    let start_html = header_len;
    let start_fragment = start_html + START.len();
    let end_fragment = start_fragment + fragment.len();
    let end_html = end_fragment + END.len();
    let mut s = format!(
        "Version:0.9\r\nStartHTML:{start_html:010}\r\nEndHTML:{end_html:010}\r\nStartFragment:{start_fragment:010}\r\nEndFragment:{end_fragment:010}\r\n"
    );
    s.push_str(START);
    s.push_str(fragment);
    s.push_str(END);
    let mut bytes = s.into_bytes();
    bytes.push(0);
    bytes
}

// ------------------------------------------------------------------ public API

/// Current clipboard text, or `None` if there is none or the clipboard is busy.
///
/// Replaces `readClipboardText` (main.cjs:266-274), which returned `''` on failure.
pub fn read_text() -> Option<String> {
    let open = match Open::new() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("DEBUG open failed {e}");
            return None;
        }
    };
    let r = text_of(&open);
    if r.is_none() {
        // SAFETY: debug
        unsafe {
            use windows::Win32::System::DataExchange::{CountClipboardFormats, GetClipboardOwner, GetOpenClipboardWindow, GetClipboardSequenceNumber};
            eprintln!("DEBUG no text: {:?} count={} owner={:?} openwin={:?} seq={}", GetClipboardData(CF_UNICODETEXT.0 as u32), CountClipboardFormats(), GetClipboardOwner(), GetOpenClipboardWindow(), GetClipboardSequenceNumber());
        }
    }
    r
}

/// Puts plain text on the clipboard.
///
/// Replaces `writeClipboardText` (main.cjs:276-279) as used by `clipboard:copy`
/// (main.cjs:547-551): the text becomes `lastText`, so the watcher does not record it again.
/// Adding it to history with source "Raycast clone" is the caller's job. Over 100 000
/// characters fails with "Invalid argument" (main.cjs `str`).
pub fn copy(text: &str) -> Result<()> {
    check_len(text, 100_000)?;
    set_last(text);
    let open = Open::new()?;
    // SAFETY: the clipboard is open.
    unsafe { EmptyClipboard() }?;
    set_data(&open, CF_UNICODETEXT.0 as u32, &utf16z(text))
}

/// Puts text plus HTML on the clipboard (`text/plain` and `text/html`).
///
/// Replaces `notes:copy` (notes.cjs:336-341). Rewriting note image URLs to file paths
/// (`withFilePaths`) is the caller's job. Like Electron this does not update `lastText`, so the
/// watcher records the plain text as a clip whose source is the foreground app (this app).
pub fn copy_html(text: &str, html: &str) -> Result<()> {
    check_len(text, 100_000)?;
    check_len(html, 100_000)?;
    let open = Open::new()?;
    // SAFETY: the clipboard is open.
    unsafe { EmptyClipboard() }?;
    set_data(&open, CF_UNICODETEXT.0 as u32, &utf16z(text))?;
    set_data(&open, format_id(w!("HTML Format")), &cf_html(html))
}

/// Copies `text`, gives focus back to `target`, and presses Ctrl+V there.
///
/// Replaces `clipboard:paste` (main.cjs:552-560) plus helper.ps1 `paste` (helper.ps1:89-97):
/// write the clipboard, wait 60 ms, focus the window that was in front when the launcher opened
/// (skipped for `None`/dead handles, Ctrl+V is still sent, as in helper.ps1), wait 70 ms, send
/// Ctrl+V. Blocks ~130 ms. Recording the clip and hiding the launcher first are the caller's job.
pub fn paste(text: &str, target: Option<Hwnd>) -> Result<()> {
    copy(text)?;
    sleep(Duration::from_millis(60));
    if let Some(h) = target {
        focus_window(h);
    }
    sleep(Duration::from_millis(70));
    input::ctrl_chord(input::VK_V);
    Ok(())
}

// ------------------------------------------------------------------ watcher

thread_local! {
    static ON_UPDATE: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) };
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CLIPBOARDUPDATE => {
            // try_borrow_mut: a nested update while the handler runs is dropped, not a panic.
            ON_UPDATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(f) = slot.as_mut() {
                        f();
                    }
                }
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: plain call on the window's own thread.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        // SAFETY: forwarding the unmodified message to the default procedure.
        _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
}

/// One clipboard change: main.cjs `watchClipboard` body (main.cjs:322-339).
fn on_change(on_clip: &mut dyn FnMut(Clip)) {
    let Ok(open) = Open::new() else { return };
    let text = text_of(&open).unwrap_or_default();
    {
        let Ok(mut last) = LAST_TEXT.lock() else { return };
        if text.is_empty() || text == *last {
            return;
        }
        last.clone_from(&text);
    }
    if js_len(&text) > MAX_CLIP_CHARS || text.trim().is_empty() || concealed(&open) {
        return;
    }
    drop(open);
    let source = foreground().map(|f| f.app).unwrap_or_default();
    on_clip(Clip { text, source });
}

/// Watches the clipboard and reports each new text clip.
///
/// Replaces `watchClipboard` (main.cjs:320-344). Electron polled every 400 ms; this listens with
/// `AddClipboardFormatListener` on a message-only window on its own thread, so it sees every
/// change instead of the latest one per 400 ms. The filters are the same: empty, unchanged from
/// the last seen/written text, over 200 000 characters, whitespace-only, or marked concealed by
/// a password manager. The callback runs on the watcher thread; keep it short (send to a
/// channel). Stops on `stop()` or drop.
pub struct ClipboardWatcher {
    hwnd: isize,
    thread: Option<JoinHandle<()>>,
}

impl ClipboardWatcher {
    /// Starts the watcher. The text on the clipboard now becomes `lastText` (main.cjs:263), so it
    /// is not reported.
    pub fn start<F>(on_clip: F) -> Result<Self>
    where
        F: FnMut(Clip) + Send + 'static,
    {
        set_last(&read_text().unwrap_or_default());
        let (tx, rx) = mpsc::channel::<Result<isize>>();
        let thread = std::thread::Builder::new()
            .name("clipboard-watcher".into())
            .spawn(move || {
                let mut on_clip = on_clip;
                let hwnd = match create_listener_window() {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        return;
                    }
                };
                ON_UPDATE.with(|c| *c.borrow_mut() = Some(Box::new(move || on_change(&mut on_clip))));
                let _ = tx.send(Ok(hwnd.0 as isize));
                pump();
                ON_UPDATE.with(|c| *c.borrow_mut() = None);
            })
            .map_err(|e| Error::Os(e.to_string()))?;
        match rx.recv() {
            Ok(Ok(hwnd)) => Ok(ClipboardWatcher { hwnd, thread: Some(thread) }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err(Error::Os("Clipboard watcher thread failed to start".into()))
            }
        }
    }

    /// Stops the watcher and waits for its thread.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(t) = self.thread.take() {
            // SAFETY: posting WM_CLOSE to our own message-only window; DefWindowProc destroys it,
            // which posts WM_QUIT and ends the pump.
            let _ = unsafe { PostMessageW(Some(HWND(self.hwnd as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            let _ = t.join();
        }
    }
}

impl Drop for ClipboardWatcher {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn create_listener_window() -> Result<HWND> {
    let class = w!("raycast-rune-clipboard-listener");
    // SAFETY: the class struct is fully initialised and its name is a static string. Registering
    // twice (a second watcher) fails harmlessly with "class already exists". The window is
    // destroyed if the listener cannot be added.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("raycast-rune clipboard"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )?;
        if let Err(e) = AddClipboardFormatListener(hwnd) {
            let _ = DestroyWindow(hwnd);
            return Err(e.into());
        }
        Ok(hwnd)
    }
}

fn pump() {
    let mut msg = MSG::default();
    // SAFETY: standard message loop on the thread that owns the window; `msg` is a valid out
    // struct. GetMessageW returns 0 on WM_QUIT and -1 on error, both end the loop.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cf_html_offsets_point_at_markers() {
        let frag = "<b>héllo</b>";
        let bytes = cf_html(frag);
        let s = std::str::from_utf8(&bytes[..bytes.len() - 1]).unwrap();
        let field = |name: &str| -> usize {
            let i = s.find(name).unwrap() + name.len();
            s[i..i + 10].parse().unwrap()
        };
        assert_eq!(&s[field("StartHTML:")..field("StartHTML:") + 6], "<html>");
        assert_eq!(&s[field("StartFragment:")..field("EndFragment:")], frag);
        assert_eq!(field("EndHTML:"), s.len());
        assert!(s.starts_with("Version:0.9\r\nStartHTML:0000000105\r\n"));
    }

    #[test]
    fn copy_rejects_oversized() {
        assert_eq!(copy(&"x".repeat(100_001)), Err(Error::InvalidArgument));
    }

    #[test]
    fn watcher_starts_and_stops() {
        let w = ClipboardWatcher::start(|_| {}).expect("watcher starts");
        w.stop();
    }
}
