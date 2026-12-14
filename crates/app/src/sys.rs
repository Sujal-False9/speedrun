//! Small Win32 window and clock operations used by the shell.

use windows::Win32::Foundation::POINT;
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId};

pub fn owns_foreground() -> bool {
    let mut pid = 0;
    // SAFETY: the foreground HWND is borrowed and the PID output lives through the call.
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_invalid() { return false; }
        GetWindowThreadProcessId(foreground, Some(&mut pid));
    }
    pid == std::process::id()
}

/// The cursor in physical desktop pixels (the process is per-monitor DPI aware through Rune).
pub fn cursor_pos() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    // SAFETY: `p` is a valid, writable POINT for the duration of the call.
    unsafe { GetCursorPos(&mut p) }.ok()?;
    Some((p.x, p.y))
}

/// Minutes east of UTC right now, daylight saving included.
pub fn utc_offset_minutes() -> i32 {
    let mut tz = TIME_ZONE_INFORMATION::default();
    // SAFETY: `tz` is a valid, writable TIME_ZONE_INFORMATION for the duration of the call.
    let r = unsafe { GetTimeZoneInformation(&mut tz) };
    // TIME_ZONE_ID_DAYLIGHT = 2, TIME_ZONE_ID_STANDARD = 1, TIME_ZONE_ID_UNKNOWN = 0 (no DST rules).
    let bias = tz.Bias
        + match r {
            2 => tz.DaylightBias,
            1 => tz.StandardBias,
            _ => 0,
        };
    -bias
}
