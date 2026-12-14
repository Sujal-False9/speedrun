//! Accent colour and start-at-login.

use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::com::ComGuard;
use crate::error::{Error, Result};

/// notes.cjs's fallback accent (notes.cjs:333).
pub const DEFAULT_ACCENT: &str = "#0078d4";

/// The system accent colour as `#rrggbb` (lowercase).
///
/// Replaces `notes:accent` (notes.cjs:326-334), which took the first six hex digits of
/// `systemPreferences.getAccentColor()`. Electron gets that from Chromium's AccentColorObserver:
/// `UISettings.GetColorValue(UIColorType::Accent)`, falling back to the `AccentColor` DWORD
/// (ABGR) under `HKCU\Software\Microsoft\Windows\DWM`. Same order here, then `#0078d4`.
pub fn accent_color() -> String {
    ui_settings_accent().or_else(registry_accent).unwrap_or_else(|| DEFAULT_ACCENT.to_string())
}

fn ui_settings_accent() -> Option<String> {
    let _com = ComGuard::new();
    let c = UISettings::new().ok()?.GetColorValue(UIColorType::Accent).ok()?;
    Some(format!("#{:02x}{:02x}{:02x}", c.R, c.G, c.B))
}

fn registry_accent() -> Option<String> {
    let mut v = 0u32;
    let mut size = 4u32;
    // SAFETY: `v`/`size` are valid out pointers sized for a DWORD.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\DWM"),
            w!("AccentColor"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut v as *mut u32).cast()),
            Some(&mut size),
        )
    };
    r.is_ok().then(|| format!("#{:02x}{:02x}{:02x}", v & 0xff, (v >> 8) & 0xff, (v >> 16) & 0xff))
}

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

/// Value name under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub const AUTOSTART_VALUE: &str = "Raycast Rune";

/// The Run-key command: the current exe path in quotes.
fn autostart_command() -> Result<String> {
    let exe = std::env::current_exe().map_err(|e| Error::Os(e.to_string()))?;
    Ok(format!("\"{}\"", exe.display()))
}

/// Turns start-at-login on or off for the current user via the HKCU Run key.
///
/// New in the port: the Electron app had no autostart. On writes `"<current exe>"`; off deletes
/// the value (already absent is fine).
pub fn set_autostart(enabled: bool) -> Result<()> {
    let name = HSTRING::from(AUTOSTART_VALUE);
    let r = if enabled {
        let cmd: Vec<u16> = autostart_command()?.encode_utf16().chain(Some(0)).collect();
        // SAFETY: `cmd` is a NUL-terminated UTF-16 buffer of the byte length we pass.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                &name,
                REG_SZ.0,
                Some(cmd.as_ptr().cast()),
                (cmd.len() * 2) as u32,
            )
        }
    } else {
        // SAFETY: plain call with NUL-terminated strings.
        let r = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, &name) };
        if r == ERROR_FILE_NOT_FOUND { return Ok(()) } else { r }
    };
    if r.is_ok() { Ok(()) } else { Err(Error::from(windows::core::Error::from_hresult(r.to_hresult()))) }
}

/// True if the Run key starts this exe at login (the value exists and names the current exe).
pub fn is_autostart() -> bool {
    let name = HSTRING::from(AUTOSTART_VALUE);
    let mut buf = vec![0u16; 2048];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: `buf` is writable for `size` bytes; `size` is a valid in/out pointer.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if r.is_err() {
        return false;
    }
    let value = crate::util::from_wide(&buf);
    autostart_command().map(|c| c.eq_ignore_ascii_case(&value)).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_is_hex() {
        let c = accent_color();
        println!("accent {c}");
        assert_eq!(c.len(), 7);
        assert!(c.starts_with('#'));
        assert!(c[1..].chars().all(|ch| ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase()));
    }

    #[test]
    fn autostart_reads_without_writing() {
        // Writing HKCU\...\Run from a test would change the user's login items, so only read.
        let _ = is_autostart();
        assert!(autostart_command().unwrap().starts_with('"'));
    }
}
