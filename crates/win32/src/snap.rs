//! Window management. Ports helper.ps1 `RC.Snap` (helper.ps1:104-151) and the layout ids in
//! src/views/windowLayouts.tsx (main.cjs:491-495 whitelists the same 18).

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsIconic, IsZoomed, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOZORDER,
    SetWindowPos, ShowWindow,
};

use crate::process::Hwnd;

/// The 18 layouts, in the order windowLayouts.tsx lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layout {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    Maximize,
    AlmostMaximize,
    Center,
    FirstThird,
    CenterThird,
    LastThird,
    FirstTwoThirds,
    LastTwoThirds,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Restore,
    Minimize,
}

impl Layout {
    /// All layouts in windowLayouts.tsx order.
    pub const ALL: [Layout; 18] = [
        Layout::LeftHalf,
        Layout::RightHalf,
        Layout::TopHalf,
        Layout::BottomHalf,
        Layout::Maximize,
        Layout::AlmostMaximize,
        Layout::Center,
        Layout::FirstThird,
        Layout::CenterThird,
        Layout::LastThird,
        Layout::FirstTwoThirds,
        Layout::LastTwoThirds,
        Layout::TopLeft,
        Layout::TopRight,
        Layout::BottomLeft,
        Layout::BottomRight,
        Layout::Restore,
        Layout::Minimize,
    ];

    /// The id used by windowLayouts.tsx and helper.ps1 (e.g. `left-half`).
    pub fn id(self) -> &'static str {
        match self {
            Layout::LeftHalf => "left-half",
            Layout::RightHalf => "right-half",
            Layout::TopHalf => "top-half",
            Layout::BottomHalf => "bottom-half",
            Layout::Maximize => "maximize",
            Layout::AlmostMaximize => "almost-maximize",
            Layout::Center => "center",
            Layout::FirstThird => "first-third",
            Layout::CenterThird => "center-third",
            Layout::LastThird => "last-third",
            Layout::FirstTwoThirds => "first-two-thirds",
            Layout::LastTwoThirds => "last-two-thirds",
            Layout::TopLeft => "top-left",
            Layout::TopRight => "top-right",
            Layout::BottomLeft => "bottom-left",
            Layout::BottomRight => "bottom-right",
            Layout::Restore => "restore",
            Layout::Minimize => "minimize",
        }
    }

    /// Parses an id. `None` is main.cjs's "Unknown layout" (main.cjs:571).
    pub fn parse(id: &str) -> Option<Layout> {
        Layout::ALL.into_iter().find(|l| l.id() == id)
    }
}

/// What `snap` did, with helper.ps1's reply strings. The launcher shows
/// "Could not move the window ({as_str})" for anything but `Ok` (RootView).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapOutcome {
    Ok,
    NoWindow,
}

impl SnapOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            SnapOutcome::Ok => "ok",
            SnapOutcome::NoWindow => "no-window",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl From<RECT> for Rect {
    fn from(r: RECT) -> Self {
        Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }
}

/// Target (x, y, w, h) of the visible frame inside work area `w`, helper.ps1:121-145 verbatim
/// (C# integer division, remainders on the right/bottom piece). `frame` is the current visible
/// frame, used by `Center`. `None` for the ShowWindow-only layouts.
fn target(layout: Layout, w: Rect, frame: Rect) -> Option<(i32, i32, i32, i32)> {
    let (ww, hh) = (w.right - w.left, w.bottom - w.top);
    let (mut x, mut y, mut cw, mut ch) = (w.left, w.top, ww, hh);
    match layout {
        Layout::Maximize | Layout::Minimize | Layout::Restore => return None,
        Layout::LeftHalf => cw = ww / 2,
        Layout::RightHalf => {
            x = w.left + ww / 2;
            cw = ww - ww / 2;
        }
        Layout::TopHalf => ch = hh / 2,
        Layout::BottomHalf => {
            y = w.top + hh / 2;
            ch = hh - hh / 2;
        }
        Layout::FirstThird => cw = ww / 3,
        Layout::CenterThird => {
            x = w.left + ww / 3;
            cw = ww / 3;
        }
        Layout::LastThird => {
            x = w.left + 2 * ww / 3;
            cw = ww - 2 * ww / 3;
        }
        Layout::FirstTwoThirds => cw = 2 * ww / 3,
        Layout::LastTwoThirds => {
            x = w.left + ww / 3;
            cw = ww - ww / 3;
        }
        Layout::TopLeft => {
            cw = ww / 2;
            ch = hh / 2;
        }
        Layout::TopRight => {
            x = w.left + ww / 2;
            cw = ww - ww / 2;
            ch = hh / 2;
        }
        Layout::BottomLeft => {
            y = w.top + hh / 2;
            cw = ww / 2;
            ch = hh - hh / 2;
        }
        Layout::BottomRight => {
            x = w.left + ww / 2;
            y = w.top + hh / 2;
            cw = ww - ww / 2;
            ch = hh - hh / 2;
        }
        Layout::AlmostMaximize => {
            x = w.left + ww / 20;
            y = w.top + hh / 20;
            cw = ww * 9 / 10;
            ch = hh * 9 / 10;
        }
        Layout::Center => {
            cw = (frame.right - frame.left).min(ww);
            ch = (frame.bottom - frame.top).min(hh);
            x = w.left + (ww - cw) / 2;
            y = w.top + (hh - ch) / 2;
        }
    }
    Some((x, y, cw, ch))
}

/// Restores the thread's previous DPI awareness on drop.
struct DpiScope(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT);

impl DpiScope {
    /// Per-monitor v2 for this thread, so rects are physical pixels on every monitor
    /// (helper.ps1:39-43 set it for the whole helper process).
    fn per_monitor() -> Self {
        // SAFETY: takes a predefined context constant; returns the old one (or null on failure).
        DpiScope(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for DpiScope {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: restores the context SetThreadDpiAwarenessContext returned.
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

/// Moves and sizes `hwnd` to `layout` on the work area of the monitor it is on.
///
/// Replaces `window:snap` -> helper.ps1 `snap` (main.cjs:567-574, helper.ps1:104-151):
/// maximize/minimize/restore are `ShowWindow` 3/6/9; everything else restores a maximised or
/// minimised window first, then `SetWindowPos` (no z-order change, no activation) with the rect
/// grown by the invisible resize borders (DWM extended frame bounds), so the visible edge lands
/// on the work-area edge. Hiding the launcher first and the "There is no window to move" check
/// (main.cjs:572) are the caller's job.
pub fn snap(hwnd: Hwnd, layout: Layout) -> SnapOutcome {
    if !hwnd.exists() {
        return SnapOutcome::NoWindow;
    }
    let _dpi = DpiScope::per_monitor();
    let h = hwnd.raw();
    // SAFETY: every call takes the window handle by value or writes into local, correctly
    // sized structs whose sizes we pass.
    unsafe {
        match layout {
            Layout::Maximize => {
                let _ = ShowWindow(h, SW_MAXIMIZE);
                return SnapOutcome::Ok;
            }
            Layout::Minimize => {
                let _ = ShowWindow(h, SW_MINIMIZE);
                return SnapOutcome::Ok;
            }
            Layout::Restore => {
                let _ = ShowWindow(h, SW_RESTORE);
                return SnapOutcome::Ok;
            }
            _ => {}
        }
        if IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi);
        let work = Rect::from(mi.rcWork);

        let mut win = RECT::default();
        let _ = GetWindowRect(h, &mut win);
        let mut frame = RECT::default();
        let frame = if DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut frame as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
        .is_ok()
        {
            frame
        } else {
            win
        };
        let (win, frame) = (Rect::from(win), Rect::from(frame));
        let Some((x, y, cw, ch)) = target(layout, work, frame) else { return SnapOutcome::Ok };
        let (l, t) = (frame.left - win.left, frame.top - win.top);
        let (r, b) = (win.right - frame.right, win.bottom - frame.bottom);
        let _ = SetWindowPos(h, None, x - l, y - t, cw + l + r, ch + t + b, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    SnapOutcome::Ok
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect { left: 0, top: 0, right: 1921, bottom: 1041 };
    const FRAME: Rect = Rect { left: 100, top: 100, right: 900, bottom: 700 };

    #[test]
    fn ids_round_trip() {
        for l in Layout::ALL {
            assert_eq!(Layout::parse(l.id()), Some(l));
        }
        assert_eq!(Layout::parse("nope"), None);
    }

    #[test]
    fn geometry_matches_helper_ps1() {
        let t = |l| target(l, WORK, FRAME);
        assert_eq!(t(Layout::LeftHalf), Some((0, 0, 960, 1041)));
        assert_eq!(t(Layout::RightHalf), Some((960, 0, 961, 1041)));
        assert_eq!(t(Layout::BottomHalf), Some((0, 520, 1921, 521)));
        assert_eq!(t(Layout::LastThird), Some((1280, 0, 641, 1041)));
        assert_eq!(t(Layout::LastTwoThirds), Some((640, 0, 1281, 1041)));
        assert_eq!(t(Layout::BottomRight), Some((960, 520, 961, 521)));
        assert_eq!(t(Layout::AlmostMaximize), Some((96, 52, 1728, 936)));
        assert_eq!(t(Layout::Center), Some((560, 220, 800, 600)));
        assert_eq!(t(Layout::Maximize), None);
        let offset = Rect { left: -1920, top: 40, right: 0, bottom: 1080 };
        assert_eq!(target(Layout::RightHalf, offset, FRAME), Some((-960, 40, 960, 1040)));
    }

    #[test]
    fn null_window_is_no_window() {
        assert_eq!(snap(Hwnd(0), Layout::LeftHalf), SnapOutcome::NoWindow);
    }
}
