//! Opening files, folders and URLs through the shell. Replaces Electron's `shell.openPath`,
//! `shell.showItemInFolder` and `shell.openExternal` (main.cjs:522-545).

use std::path::Path;

use windows::Win32::Foundation::ERROR_NO_ASSOCIATION;
use windows::Win32::UI::Shell::{
    ILCreateFromPathW, ILFree, SEE_MASK_FLAG_DDEWAIT, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, SHOpenFolderAndSelectItems,
    ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

use crate::com::ComGuard;
use crate::error::{Error, Result};
use crate::util::check_len;

/// `ShellExecuteExW` with an optional verb (`None` = the file's default verb).
fn shell_execute(file: &str, verb: Option<PCWSTR>, dir: Option<&str>) -> windows::core::Result<()> {
    let file = HSTRING::from(file);
    let dir = dir.map(HSTRING::from);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_DDEWAIT,
        lpVerb: verb.unwrap_or(PCWSTR::null()),
        lpFile: PCWSTR(file.as_ptr()),
        lpDirectory: dir.as_ref().map(|d| PCWSTR(d.as_ptr())).unwrap_or(PCWSTR::null()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: every string pointer in `info` borrows an HSTRING that lives until this returns.
    unsafe { ShellExecuteExW(&mut info) }
}

/// Opens a file or folder with its default app.
///
/// Replaces `files:open` -> `shell.openPath` (main.cjs:522-528). Paths over 2000 characters fail
/// with "Invalid argument"; checking the path is in the file index (`FileIndex::contains`) and
/// hiding the launcher are the caller's job. Like Chromium, a file with no associated app gets
/// the "Open with" dialog.
pub fn open_path(path: &str) -> Result<()> {
    check_len(path, 2000)?;
    if !Path::new(path).exists() {
        return Err(Error::PathDoesNotExist);
    }
    let _com = ComGuard::new();
    let dir = Path::new(path).parent().map(|p| p.to_string_lossy().into_owned());
    match shell_execute(path, None, dir.as_deref()) {
        Ok(()) => Ok(()),
        Err(e) if e.code() == ERROR_NO_ASSOCIATION.to_hresult() => {
            shell_execute(path, Some(w!("openas")), dir.as_deref()).map_err(Error::from)
        }
        Err(e) => Err(e.into()),
    }
}

/// Opens the containing folder in Explorer with the item selected.
///
/// Replaces `files:reveal` -> `shell.showItemInFolder` (main.cjs:529-537): Chromium calls
/// `SHOpenFolderAndSelectItems` and falls back to opening the folder. Use
/// `FileIndex::may_reveal` first for main.cjs's allow rule.
pub fn reveal_path(path: &str) -> Result<()> {
    check_len(path, 2000)?;
    let parent = Path::new(path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    if parent.is_empty() {
        return Err(Error::PathDoesNotExist);
    }
    let _com = ComGuard::new();
    let folder = HSTRING::from(parent.as_str());
    let item = HSTRING::from(path);
    // SAFETY: both PIDLs come from ILCreateFromPathW, are checked for null, and are freed once
    // with ILFree after SHOpenFolderAndSelectItems (which does not keep them).
    let selected = unsafe {
        let pf = ILCreateFromPathW(&folder);
        let pi = ILCreateFromPathW(&item);
        let r = if pf.is_null() || pi.is_null() {
            Err(windows::core::Error::empty())
        } else {
            SHOpenFolderAndSelectItems(pf, Some(&[pi.cast_const()]), 0)
        };
        if !pf.is_null() {
            ILFree(Some(pf.cast_const()));
        }
        if !pi.is_null() {
            ILFree(Some(pi.cast_const()));
        }
        r
    };
    if selected.is_ok() {
        return Ok(());
    }
    shell_execute(&parent, Some(w!("open")), None).map_err(Error::from)
}

/// The URL's scheme, lowercased, as WHATWG `new URL(u).protocol` would see it (minus the
/// colon). Errors like `new URL` for strings with no valid scheme, and for `http(s):` without a
/// host.
fn url_scheme(url: &str) -> Result<String> {
    let s = url.trim_matches(|c: char| c <= ' ');
    let colon = s.find(':').ok_or(Error::InvalidUrl)?;
    let scheme = &s[..colon];
    let mut chars = scheme.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !valid {
        return Err(Error::InvalidUrl);
    }
    let scheme = scheme.to_ascii_lowercase();
    if scheme == "http" || scheme == "https" {
        let rest = s[colon + 1..].trim_start_matches(['/', '\\']);
        let host = rest.split(['/', '\\', '?', '#']).next().unwrap_or("");
        let host = host.rsplit('@').next().unwrap_or("");
        if host.is_empty() || host.starts_with(':') {
            return Err(Error::InvalidUrl);
        }
    }
    Ok(scheme)
}

/// Opens a URL in the default handler. Only `http:`, `https:` and `ms-settings:` are allowed.
///
/// Replaces `url:open` (main.cjs:538-545): at most 4000 characters, else "Invalid argument";
/// other schemes give "Blocked URL". Hiding the launcher is the caller's job. Electron passed the
/// URL through GURL normalisation first; this passes it as typed (trimmed), which the shell
/// accepts for the same inputs.
pub fn open_url(url: &str) -> Result<()> {
    check_len(url, 4000)?;
    let scheme = url_scheme(url)?;
    if !matches!(scheme.as_str(), "http" | "https" | "ms-settings") {
        return Err(Error::BlockedUrl);
    }
    let _com = ComGuard::new();
    shell_execute(url.trim_matches(|c: char| c <= ' '), Some(w!("open")), None).map_err(Error::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_whitelist() {
        assert_eq!(url_scheme("HTTPS://example.com/x").unwrap(), "https");
        assert_eq!(url_scheme(" ms-settings:display").unwrap(), "ms-settings");
        assert_eq!(url_scheme("https://"), Err(Error::InvalidUrl));
        assert_eq!(url_scheme("example.com"), Err(Error::InvalidUrl));
        assert_eq!(open_url("file:///C:/Windows/notepad.exe"), Err(Error::BlockedUrl));
        assert_eq!(open_url("javascript:alert(1)"), Err(Error::BlockedUrl));
        assert_eq!(open_url(&format!("https://a.com/{}", "x".repeat(4000))), Err(Error::InvalidArgument));
    }

    #[test]
    fn open_path_rejects_missing() {
        assert_eq!(open_path(r"C:\definitely\not\here.txt"), Err(Error::PathDoesNotExist));
    }
}
