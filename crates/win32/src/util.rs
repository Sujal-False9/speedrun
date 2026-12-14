//! Small string helpers shared by the modules.

use crate::error::{Error, Result};

/// Converts a UTF-16 buffer to a `String`, stopping at the first NUL.
pub(crate) fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Length as JavaScript counts it (UTF-16 code units), so limits match `v.length` in Electron.
pub(crate) fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// The `str(v, max)` guard from main.cjs:500-503.
pub(crate) fn check_len(s: &str, max: usize) -> Result<()> {
    if js_len(s) > max { Err(Error::InvalidArgument) } else { Ok(()) }
}

/// Strips a trailing `.exe` (any case), as .NET's `Process.ProcessName` does. Other extensions stay.
pub(crate) fn strip_exe(name: &str) -> &str {
    let n = name.len();
    if n >= 4 && name.is_char_boundary(n - 4) && name[n - 4..].eq_ignore_ascii_case(".exe") {
        &name[..n - 4]
    } else {
        name
    }
}

/// Final path component of a Windows path.
pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_exe_only_drops_exe() {
        assert_eq!(strip_exe("Code.EXE"), "Code");
        assert_eq!(strip_exe("Battle.net.exe"), "Battle.net");
        assert_eq!(strip_exe("tool.com"), "tool.com");
        assert_eq!(file_name(r"C:\a\b\chrome.exe"), "chrome.exe");
    }
}
