//! System commands from the launcher's System section. Ports `system:run` (main.cjs:576-581) and
//! the helper.ps1 commands it forwards to (helper.ps1:181-198).

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Shell::SHEmptyRecycleBinW;
use windows::core::{PCWSTR, w};

use crate::error::{Error, Result};
use crate::input;

/// The commands main.cjs whitelists in `SYSTEM` (main.cjs:496).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SystemCommand {
    Lock,
    Sleep,
    EmptyRecycleBin,
    Mute,
    VolumeUp,
    VolumeDown,
    ToggleTheme,
}

impl SystemCommand {
    /// All commands.
    pub const ALL: [SystemCommand; 7] = [
        SystemCommand::Lock,
        SystemCommand::Sleep,
        SystemCommand::EmptyRecycleBin,
        SystemCommand::Mute,
        SystemCommand::VolumeUp,
        SystemCommand::VolumeDown,
        SystemCommand::ToggleTheme,
    ];

    /// The id main.cjs and helper.ps1 use (`lock`, `sleep`, `recycle`, `mute`, `vol-up`,
    /// `vol-down`, `theme`).
    pub fn id(self) -> &'static str {
        match self {
            SystemCommand::Lock => "lock",
            SystemCommand::Sleep => "sleep",
            SystemCommand::EmptyRecycleBin => "recycle",
            SystemCommand::Mute => "mute",
            SystemCommand::VolumeUp => "vol-up",
            SystemCommand::VolumeDown => "vol-down",
            SystemCommand::ToggleTheme => "theme",
        }
    }

    /// Parses an id; `None` is main.cjs's "Unknown command" (main.cjs:578).
    pub fn parse(id: &str) -> Option<SystemCommand> {
        SystemCommand::ALL.into_iter().find(|c| c.id() == id)
    }

    /// Lock and Sleep hide the launcher before running (`HIDE_FIRST`, main.cjs:497).
    pub fn hides_launcher_first(self) -> bool {
        matches!(self, SystemCommand::Lock | SystemCommand::Sleep)
    }
}

const PERSONALIZE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

fn reg_err(e: WIN32_ERROR) -> Error {
    Error::from(windows::core::Error::from_hresult(e.to_hresult()))
}

/// Runs a system command and returns helper.ps1's reply: `"ok"`, or for `ToggleTheme` the new
/// mode, `"light"` or `"dark"`.
///
/// - Lock: `LockWorkStation` (helper.ps1:183).
/// - Sleep: `SetSuspendState(false, false, false)` (helper.ps1:184).
/// - EmptyRecycleBin: `SHEmptyRecycleBin` on all drives with no confirmation, progress UI or
///   sound (helper.ps1:99-102); the launcher asks first. An already-empty bin is not an error.
/// - Mute / VolumeUp / VolumeDown: media keys 0xAD, 0xAF twice, 0xAE twice (helper.ps1:186-188).
/// - ToggleTheme: flips `AppsUseLightTheme` and sets `SystemUsesLightTheme` to match under
///   `HKCU\...\Themes\Personalize` (helper.ps1:189-195). A missing value counts as light, so the
///   first toggle goes dark, as in PowerShell. Like helper.ps1 it does not broadcast
///   `WM_SETTINGCHANGE`; Windows picks up the registry change itself.
pub fn run_system(cmd: SystemCommand) -> Result<String> {
    // SAFETY (whole match): the Win32 calls take only constants or null pointers.
    match cmd {
        SystemCommand::Lock => {
            let _ = unsafe { LockWorkStation() };
        }
        SystemCommand::Sleep => {
            let _ = unsafe { SetSuspendState(false, false, false) };
        }
        SystemCommand::EmptyRecycleBin => {
            // SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND
            let _ = unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), 0x7) };
        }
        SystemCommand::Mute => input::tap(input::VK_VOLUME_MUTE),
        SystemCommand::VolumeUp => {
            input::tap(input::VK_VOLUME_UP);
            input::tap(input::VK_VOLUME_UP);
        }
        SystemCommand::VolumeDown => {
            input::tap(input::VK_VOLUME_DOWN);
            input::tap(input::VK_VOLUME_DOWN);
        }
        SystemCommand::ToggleTheme => return toggle_theme(),
    }
    Ok("ok".into())
}

fn toggle_theme() -> Result<String> {
    let mut current = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `current`/`size` are valid out pointers sized for a DWORD.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PERSONALIZE,
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut current as *mut u32).cast()),
            Some(&mut size),
        )
    };
    // `$current -eq 0` is false for a missing value ($null), so next is 0 (dark).
    let next: u32 = match r {
        e if e.is_ok() => u32::from(current == 0),
        ERROR_FILE_NOT_FOUND => 0,
        e => return Err(reg_err(e)),
    };
    for name in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
        // SAFETY: writes 4 bytes from `next`, which lives across the call.
        let r = unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, PERSONALIZE, name, REG_DWORD.0, Some((&next as *const u32).cast()), 4)
        };
        if r.is_err() {
            return Err(reg_err(r));
        }
    }
    Ok(if next == 1 { "light" } else { "dark" }.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for c in SystemCommand::ALL {
            assert_eq!(SystemCommand::parse(c.id()), Some(c));
        }
        assert!(SystemCommand::Lock.hides_launcher_first());
        assert!(!SystemCommand::Mute.hides_launcher_first());
        assert_eq!(SystemCommand::parse("shutdown"), None);
    }
}
