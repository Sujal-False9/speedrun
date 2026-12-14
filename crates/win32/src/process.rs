//! Foreground window, running apps, focusing and closing apps.
//!
//! Ports helper.ps1 `fg`, `running`, `focus`, `close-app` and `close-tab` (helper.ps1:46-82,
//! 176-179, 205-231).

use std::collections::HashMap;
use std::ffi::c_void;
use std::thread::sleep;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, TRUE, WPARAM};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_STYLE, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, PostMessageW, SW_RESTORE, SetForegroundWindow,
    ShowWindow, WM_CLOSE, WS_DISABLED,
};
use windows::core::{BOOL, HSTRING, PWSTR};

use crate::error::{Error, Result};
use crate::input;
use crate::util::{file_name, from_wide, strip_exe};

/// A top-level window handle, as a plain integer so it is `Send`, hashable and serialisable
/// (Electron passed hwnds around as numbers, main.cjs:353-356).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Hwnd(pub isize);

impl Hwnd {
    /// True for the null handle.
    pub fn is_null(self) -> bool {
        self.0 == 0
    }

    pub(crate) fn raw(self) -> HWND {
        HWND(self.0 as *mut c_void)
    }

    pub(crate) fn from_raw(h: HWND) -> Self {
        Hwnd(h.0 as isize)
    }

    /// True if the handle names an existing window (`IsWindow`).
    pub fn exists(self) -> bool {
        // SAFETY: IsWindow accepts any value, including stale or null handles.
        !self.is_null() && unsafe { IsWindow(Some(self.raw())) }.as_bool()
    }
}

/// The window in front, as helper.ps1 `fg` reports it (helper.ps1:176-179).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Foreground {
    pub hwnd: Hwnd,
    pub pid: u32,
    /// Process name, lowercased, without `.exe` (e.g. `chrome`, `battle.net`). focus.cjs lowercases
    /// every exe it compares (focus.cjs:107-111, 116), so the port does it once here.
    pub exe: String,
    /// FileDescription from the exe's version resource, else the process name in its original case
    /// (helper.ps1 `AppName`, 60-71). Empty if the process cannot be inspected.
    pub app: String,
    /// Window title, at most 511 UTF-16 units (helper.ps1 `Title` uses a 512 buffer).
    pub title: String,
}

/// One process with a visible main window, as helper.ps1 `running` reports it (helper.ps1:203-210).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningApp {
    pub pid: u32,
    /// Lowercased process name without `.exe`.
    pub exe: String,
    /// FileDescription, or empty (PowerShell's `$_.Description`).
    pub app: String,
    /// Main window title.
    pub title: String,
    /// The window .NET calls `MainWindowHandle`.
    pub hwnd: Hwnd,
}

// ------------------------------------------------------------------ window and process info

fn window_title(h: HWND) -> String {
    let mut buf = [0u16; 512];
    // SAFETY: the buffer is valid for its length; GetWindowTextW never writes past it.
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    from_wide(&buf[..n.max(0) as usize])
}

fn window_pid(h: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: `pid` is a valid out pointer for the duration of the call.
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

/// Full image path via `QueryFullProcessImageNameW`. Needs only limited query rights, so it also
/// works for elevated processes.
fn image_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // SAFETY: OpenProcess has no pointer arguments; the handle is closed below on every path.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = vec![0u16; 1024];
    let mut size = buf.len() as u32;
    // SAFETY: `buf` holds `size` u16s and outlives the call; `size` is a valid in/out pointer.
    let ok = unsafe { QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size) };
    // SAFETY: `handle` came from OpenProcess above and is closed exactly once.
    let _ = unsafe { CloseHandle(handle) };
    ok.ok()?;
    Some(String::from_utf16_lossy(&buf[..size as usize]))
}

/// pid -> exe file name for every process, from a Toolhelp snapshot. This is where .NET's
/// `Process.ProcessName` comes from, so it also covers processes we may not open.
fn process_names() -> HashMap<u32, String> {
    let mut out = HashMap::new();
    // SAFETY: plain call; the snapshot handle is closed below.
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return out;
    };
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    // SAFETY: `entry` is initialised with dwSize set, as Process32FirstW/NextW require.
    let mut ok = unsafe { Process32FirstW(snap, &mut entry) }.is_ok();
    while ok {
        out.insert(entry.th32ProcessID, from_wide(&entry.szExeFile));
        // SAFETY: as above.
        ok = unsafe { Process32NextW(snap, &mut entry) }.is_ok();
    }
    // SAFETY: `snap` came from CreateToolhelp32Snapshot and is closed exactly once.
    let _ = unsafe { CloseHandle(snap) };
    out
}

/// `FileVersionInfo.FileDescription`: the first translation in the version resource, then the
/// same fallbacks .NET tries (040904B0, 040904E4, 04090000).
pub(crate) fn file_description(path: &str) -> Option<String> {
    let name = HSTRING::from(path);
    // SAFETY: `name` is a NUL-terminated wide string that outlives both calls; `data` is sized
    // from GetFileVersionInfoSizeW as the API requires.
    let data = unsafe {
        let size = GetFileVersionInfoSizeW(&name, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&name, None, size, data.as_mut_ptr().cast()).ok()?;
        data
    };
    let mut langs = Vec::new();
    if let Some(t) = ver_query(&data, "\\VarFileInfo\\Translation") {
        if t.len() >= 2 {
            langs.push(format!("{:04x}{:04x}", t[0], t[1]));
        }
    }
    langs.extend(["040904b0", "040904e4", "04090000"].map(String::from));
    for lang in langs {
        if let Some(v) = ver_query(&data, &format!("\\StringFileInfo\\{lang}\\FileDescription")) {
            return Some(from_wide(&v));
        }
    }
    None
}

/// `VerQueryValueW`, copying the value out as u16s (the translation table is pairs of u16).
fn ver_query(data: &[u8], sub_block: &str) -> Option<Vec<u16>> {
    let sub = HSTRING::from(sub_block);
    let mut ptr: *mut c_void = std::ptr::null_mut();
    let mut len = 0u32;
    // SAFETY: `data` is a version block filled by GetFileVersionInfoW. On success `ptr` points
    // into `data` (which is borrowed for this whole function), and `len` counts u16s for string
    // values or bytes for binary ones; we read at most what fits inside `data`.
    unsafe {
        if !VerQueryValueW(data.as_ptr().cast(), &sub, &mut ptr, &mut len).as_bool() || ptr.is_null() || len == 0 {
            return None;
        }
        let start = data.as_ptr() as usize;
        let at = ptr as usize;
        if at < start || at >= start + data.len() || at % 2 != 0 {
            return None;
        }
        let avail = (start + data.len() - at) / 2;
        let n = (len as usize).min(avail);
        Some(std::slice::from_raw_parts(ptr as *const u16, n).to_vec())
    }
}

/// Process name in its original case, minus `.exe`.
fn process_name(pid: u32, names: Option<&HashMap<u32, String>>) -> Option<String> {
    if let Some(p) = image_path(pid) {
        return Some(strip_exe(file_name(&p)).to_string());
    }
    let owned;
    let names = match names {
        Some(n) => n,
        None => {
            owned = process_names();
            &owned
        }
    };
    names.get(&pid).map(|n| strip_exe(n).to_string())
}

fn describe(h: HWND) -> Foreground {
    let pid = window_pid(h);
    let name = process_name(pid, None).unwrap_or_default();
    let desc = image_path(pid).and_then(|p| file_description(&p)).filter(|d| !d.is_empty());
    Foreground {
        hwnd: Hwnd::from_raw(h),
        pid,
        exe: name.to_lowercase(),
        app: desc.unwrap_or_else(|| name.clone()),
        title: window_title(h),
    }
}

/// The window in front and its process.
///
/// Replaces helper.ps1 `fg` (helper.ps1:176-179, `Title`/`ExeName`/`AppName` at 46-71). Returns
/// `None` when no window has focus (helper.ps1 replied `hwnd: 0`, which every caller treated as
/// "no window", main.cjs:405, focus.cjs:386).
pub fn foreground() -> Option<Foreground> {
    // SAFETY: no arguments.
    let h = unsafe { GetForegroundWindow() };
    if h.is_invalid() { None } else { Some(describe(h)) }
}

// ------------------------------------------------------------------ main windows

unsafe extern "system" fn collect_window(h: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the `&mut Vec<HWND>` passed by `top_level_windows`, which outlives the
    // synchronous EnumWindows call that invokes this callback.
    let out = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    out.push(h);
    TRUE
}

/// All top-level windows in z-order.
fn top_level_windows() -> Vec<HWND> {
    let mut out: Vec<HWND> = Vec::new();
    // SAFETY: the callback only touches `out` through the pointer we pass, and EnumWindows
    // returns before `out` goes out of scope.
    let _ = unsafe { EnumWindows(Some(collect_window), LPARAM(&mut out as *mut Vec<HWND> as isize)) };
    out
}

/// .NET's main-window rule: a visible top-level window with no owner (`MainWindowFinder`).
fn is_main_window(h: HWND) -> bool {
    // SAFETY: both calls accept any window handle.
    unsafe {
        IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).map(|o| o.is_invalid()).unwrap_or(true)
    }
}

/// pid -> first main window in z-order, which is what `Process.MainWindowHandle` returns.
fn main_windows() -> Vec<(u32, HWND)> {
    let mut seen = HashMap::new();
    let mut out = Vec::new();
    for h in top_level_windows() {
        if !is_main_window(h) {
            continue;
        }
        let pid = window_pid(h);
        if pid != 0 && seen.insert(pid, ()).is_none() {
            out.push((pid, h));
        }
    }
    out
}

/// Processes with a visible main window, sorted by process name like `Get-Process`.
///
/// Replaces helper.ps1 `running` (helper.ps1:203-210), used by focus.cjs `sweep` (focus.cjs:420)
/// and `focus:running-apps` (focus.cjs:563-569). Difference: .NET could not read the description
/// of elevated processes from a normal process and reported `''`; this reads it via limited
/// query rights, so elevated apps get their real description.
pub fn running_apps() -> Vec<RunningApp> {
    let names = process_names();
    let mut out: Vec<RunningApp> = main_windows()
        .into_iter()
        .filter_map(|(pid, h)| {
            let name = process_name(pid, Some(&names))?;
            let app = image_path(pid).and_then(|p| file_description(&p)).unwrap_or_default();
            Some(RunningApp { pid, exe: name.to_lowercase(), app, title: window_title(h), hwnd: Hwnd::from_raw(h) })
        })
        .collect();
    out.sort_by(|a, b| a.exe.cmp(&b.exe).then(a.pid.cmp(&b.pid)));
    out
}

/// True for names helper.ps1 accepts: `^[\w.\- ]{1,80}$` (helper.ps1:216).
fn valid_process_name(name: &str) -> bool {
    let n = name.chars().count();
    (1..=80).contains(&n) && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-' | ' '))
}

/// Asks every process called `exe` to close its main window, like clicking X, so it can still
/// prompt to save. Returns how many windows were asked.
///
/// Replaces helper.ps1 `close-app` (helper.ps1:212-220): `Get-Process -Name` (case-insensitive,
/// `.exe` optional here) then `CloseMainWindow()`, which skips disabled windows and posts
/// `WM_CLOSE`. Like the Electron app it never force-kills; focus.cjs re-sweeps every 3 s
/// (focus.cjs:446) and closes the app again if it is still running.
pub fn close_app(exe: &str) -> Result<usize> {
    if !valid_process_name(exe) {
        return Err(Error::InvalidProcessName);
    }
    let want = strip_exe(exe).to_lowercase();
    let names = process_names();
    let mut n = 0;
    for (pid, h) in main_windows() {
        let matches = names.get(&pid).map(|p| strip_exe(p).to_lowercase() == want).unwrap_or(false);
        if !matches {
            continue;
        }
        // SAFETY: GetWindowLongW and PostMessageW accept any window handle; WM_CLOSE carries no
        // pointers.
        unsafe {
            if (GetWindowLongW(h, GWL_STYLE) as u32) & WS_DISABLED.0 != 0 {
                continue;
            }
            if PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() {
                n += 1;
            }
        }
    }
    Ok(n)
}

/// Brings `hwnd` to the front, restoring it if minimised, by briefly attaching to the current
/// foreground thread's input so `SetForegroundWindow` is allowed.
///
/// Replaces helper.ps1 `RC.Focus` (helper.ps1:73-82). No-op for null or dead handles.
pub fn focus_window(hwnd: Hwnd) {
    if !hwnd.exists() {
        return;
    }
    let h = hwnd.raw();
    // SAFETY: all calls take window handles or thread ids by value. AttachThreadInput is always
    // paired with a detach before returning.
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let fg = GetForegroundWindow();
        if fg == h {
            return;
        }
        let fg_thread = GetWindowThreadProcessId(fg, None);
        let me = GetCurrentThreadId();
        let _ = AttachThreadInput(me, fg_thread, true);
        let _ = SetForegroundWindow(h);
        let _ = AttachThreadInput(me, fg_thread, false);
    }
}

/// Focuses a browser window and sends Ctrl+W to close its current tab.
///
/// Replaces helper.ps1 `close-tab` (helper.ps1:222-230), used by the Focus blocked overlay's
/// Close action (focus.cjs:557). Blocks for 80 ms.
pub fn close_tab(hwnd: Hwnd) {
    focus_window(hwnd);
    sleep(Duration::from_millis(80));
    input::ctrl_chord(input::VK_W);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_name_rule() {
        assert!(valid_process_name("battle.net"));
        assert!(valid_process_name("ms-teams"));
        assert!(valid_process_name("Epic Games"));
        assert!(!valid_process_name(""));
        assert!(!valid_process_name("a*"));
        assert!(!valid_process_name(&"a".repeat(81)));
        assert_eq!(close_app("bad/name"), Err(Error::InvalidProcessName));
    }

    #[test]
    fn foreground_smoke() {
        // Under a headless test runner there may be no foreground window; both outcomes are valid.
        if let Some(fg) = foreground() {
            assert!(!fg.hwnd.is_null());
            assert_eq!(fg.exe, fg.exe.to_lowercase());
            assert!(!fg.exe.ends_with(".exe"));
            println!("foreground: {fg:?}");
        }
    }

    #[test]
    fn running_apps_smoke() {
        let apps = running_apps();
        println!("{} running apps", apps.len());
        for a in &apps {
            assert!(!a.exe.is_empty());
            assert_eq!(a.exe, a.exe.to_lowercase());
        }
        let mut sorted = apps.clone();
        sorted.sort_by(|a, b| a.exe.cmp(&b.exe).then(a.pid.cmp(&b.pid)));
        assert_eq!(apps, sorted);
    }

    #[test]
    fn describes_own_exe() {
        // cargo test binaries have no version resource; just make sure the call is safe.
        let me = std::env::current_exe().unwrap();
        let _ = file_description(&me.to_string_lossy());
        let notepad = format!("{}\\System32\\notepad.exe", std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()));
        if std::path::Path::new(&notepad).exists() {
            assert!(file_description(&notepad).is_some_and(|d| !d.is_empty()));
        }
    }
}
