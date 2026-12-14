//! Application index and launching. Ports main.cjs:49-163 (`startMenuShortcuts`, `exeFromAppId`,
//! `loadApps`) and helper.ps1 `apps` (`Get-StartApps`, helper.ps1:200-202).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::{Command, Stdio};

use windows::Win32::Globalization::{CSTR_EQUAL, CSTR_GREATER_THAN, CompareStringEx, COMPARE_STRING_FLAGS};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile, STGM_READ};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellLinkW, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, SLGP_UNCPRIORITY, ShellLink,
};
use windows::core::{HSTRING, Interface, PCWSTR};

use crate::com::ComGuard;
use crate::error::{Error, Result};
use crate::icon::{Icon, file_icon};
use crate::util::{check_len, from_wide};

/// One launchable application, the shape `apps:list` returned (main.cjs:136).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    /// AppsFolder parsing name: an AUMID like `Microsoft.WindowsCalculator_8wekyb3d8bbwe!App`, a
    /// known-folder path like `{6D809377-...}\Git\git-bash.exe`, or an absolute exe path.
    pub id: String,
    pub name: String,
    /// Exe or shortcut on disk, used for Reveal in Explorer (main.cjs:136).
    pub path: Option<String>,
    /// 32 px icon, or `None` (the UI then draws its letter tile).
    pub icon: Option<Icon>,
}

/// Lists every Start menu app with its icon, sorted by name.
///
/// Replaces main.cjs `loadApps` (main.cjs:113-140): Get-StartApps (here: enumerating
/// `shell:AppsFolder` directly, which is what Get-StartApps reads), dropping duplicates and
/// names starting with uninstall/readme/release notes/help, icon from the exe when the id maps
/// to one that exists, else from the same-named Start menu shortcut. Takes a few seconds: run it
/// on a worker thread. Electron cached the list and refreshed it after 10 minutes
/// (main.cjs:145-162); caching is the caller's job.
pub fn index_apps() -> Result<Vec<App>> {
    let _com = ComGuard::new();
    let raw = start_apps()?;
    let shortcuts = start_menu_shortcuts();
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for (name, id) in raw {
        if id.is_empty() || name.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        if is_clutter(&name) {
            continue;
        }
        let exe = exe_from_app_id(&id);
        let icon_source = match &exe {
            Some(e) if Path::new(e).exists() => Some(e.clone()),
            _ => shortcuts.get(&name.to_lowercase()).cloned(),
        };
        let icon = icon_source.as_deref().and_then(file_icon);
        let path = exe.or(icon_source);
        apps.push(App { id, name, path, icon });
    }
    apps.sort_by(|a, b| locale_compare(&a.name, &b.name));
    Ok(apps)
}

/// Launches an app from the index through `explorer.exe shell:AppsFolder\<id>`.
///
/// Replaces `apps:open` (main.cjs:514-520): the id must be at most 1000 characters and present in
/// `apps` (else "Unknown application"). Hiding the launcher first is the caller's job.
pub fn open_app(apps: &[App], id: &str) -> Result<()> {
    check_len(id, 1000)?;
    if !apps.iter().any(|a| a.id == id) {
        return Err(Error::UnknownApplication);
    }
    Command::new("explorer.exe")
        .arg(format!("shell:AppsFolder\\{id}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Error::Os(e.to_string()))?;
    Ok(())
}

/// `/^(uninstall|readme|release notes|help)\b/i` (main.cjs:123).
fn is_clutter(name: &str) -> bool {
    let lower = name.to_lowercase();
    ["uninstall", "readme", "release notes", "help"].iter().any(|w| {
        lower.starts_with(w) && lower[w.len()..].chars().next().is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
    })
}

/// `localeCompare` stand-in: the user locale's linguistic order (case and accents secondary).
fn locale_compare(a: &str, b: &str) -> Ordering {
    let wa: Vec<u16> = a.encode_utf16().collect();
    let wb: Vec<u16> = b.encode_utf16().collect();
    // SAFETY: both slices are valid for the call; a null locale name means the user default.
    let r = unsafe { CompareStringEx(PCWSTR::null(), COMPARE_STRING_FLAGS(0), &wa, &wb, None, None, None) };
    match r {
        CSTR_EQUAL => Ordering::Equal,
        CSTR_GREATER_THAN => Ordering::Greater,
        x if x.0 == 0 => a.cmp(b),
        _ => Ordering::Less,
    }
}

// ------------------------------------------------------------------ AppsFolder

/// (name, id) for every item in `shell:AppsFolder`, the source Get-StartApps reads.
fn start_apps() -> Result<Vec<(String, String)>> {
    // SAFETY: COM is initialised by the caller's guard. The interfaces are reference-counted by
    // the windows crate and released on drop.
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = Vec::new();
        loop {
            let mut batch: [Option<IShellItem>; 1] = [None];
            let mut fetched = 0u32;
            if items.Next(&mut batch, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            let Some(item) = batch[0].take() else { break };
            let name = display_name(&item, SIGDN_NORMALDISPLAY).unwrap_or_default();
            let id = display_name(&item, SIGDN_PARENTRELATIVEPARSING).unwrap_or_default();
            out.push((name, id));
        }
        Ok(out)
    }
}

fn display_name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: GetDisplayName returns a CoTaskMemAlloc'd string that we copy and free once.
    unsafe {
        let p = item.GetDisplayName(kind).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

// ------------------------------------------------------------------ known folders

/// `KNOWN_FOLDERS` (main.cjs:51-60): FOLDERID GUIDs that prefix AppsFolder ids, mapped through
/// the same environment variables.
fn known_folder(guid: &str) -> Option<String> {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let root = || env("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    match guid {
        "{6D809377-6AF0-444B-8957-A3773F02200E}" => env("ProgramW6432").or_else(|| env("ProgramFiles")),
        "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}" => env("ProgramFiles(x86)"),
        "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}" => Some(format!("{}\\System32", root())),
        "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}" => Some(format!("{}\\SysWOW64", root())),
        "{F38BF404-1D43-42F2-9305-67DE0B28FC23}" => Some(root()),
        "{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}" => env("LOCALAPPDATA"),
        "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}" => env("APPDATA"),
        "{5E6C858F-0E22-4760-9AFE-EA3317B67173}" => env("USERPROFILE"),
        _ => None,
    }
}

/// `path.join` for the two-part case: one backslash between, forward slashes normalised.
fn join(a: &str, b: &str) -> String {
    let joined = format!("{}\\{}", a.trim_end_matches(['\\', '/']), b.trim_start_matches(['\\', '/']));
    joined.replace('/', "\\")
}

/// Maps an AppsFolder id to an exe path (main.cjs `exeFromAppId`, 104-109).
fn exe_from_app_id(id: &str) -> Option<String> {
    // /^(\{[0-9A-F-]+\})\\(.+)$/i
    if let Some(close) = id.find('}') {
        let guid = &id[..=close];
        let rest = &id[close + 1..];
        let guid_ok = guid.len() > 2
            && guid.starts_with('{')
            && guid[1..guid.len() - 1].chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        if guid_ok && rest.len() > 1 && rest.starts_with('\\') {
            if let Some(dir) = known_folder(&guid.to_ascii_uppercase()) {
                return Some(join(&dir, &rest[1..]));
            }
        }
    }
    // /^[a-z]:\\.+\.exe$/i
    let b = id.as_bytes();
    if b.len() > 8 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' && id.to_ascii_lowercase().ends_with(".exe") {
        return Some(id.to_string());
    }
    None
}

// ------------------------------------------------------------------ Start menu shortcuts

/// lowercase shortcut name -> icon source, from both Start menu roots, depth 4
/// (main.cjs `startMenuShortcuts`, 77-99). The source is the `.lnk` target when it is an
/// existing `.exe`, else the `.lnk` itself. The first root wins on name clashes.
fn start_menu_shortcuts() -> HashMap<String, String> {
    let program_data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    let app_data = std::env::var("APPDATA").unwrap_or_default();
    let roots = [
        join(&program_data, "Microsoft\\Windows\\Start Menu\\Programs"),
        join(&app_data, "Microsoft\\Windows\\Start Menu\\Programs"),
    ];
    let link = ShellLinkReader::new();
    let mut map = HashMap::new();
    for root in roots {
        walk(Path::new(&root), 4, &mut |full, name| {
            let lower = name.to_lowercase();
            if !lower.ends_with(".lnk") {
                return;
            }
            let key = lower[..lower.len() - 4].to_string();
            if map.contains_key(&key) {
                return;
            }
            let mut icon_path = full.to_string();
            if let Some(target) = link.as_ref().and_then(|l| l.target(full)) {
                if target.to_ascii_lowercase().ends_with(".exe") && Path::new(&target).exists() {
                    icon_path = target;
                }
            }
            map.insert(key, icon_path);
        });
    }
    map
}

/// main.cjs `walk` (62-75): files at every level, recursing `depth` more levels. Unreadable
/// directories are skipped. Junctions and symlinks are not followed (`Dirent.isDirectory`).
fn walk(dir: &Path, depth: u32, on_file: &mut dyn FnMut(&str, &str)) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let full = e.path();
        let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir {
            if depth > 0 {
                walk(&full, depth - 1, on_file);
            }
        } else {
            on_file(&full.to_string_lossy(), &e.file_name().to_string_lossy());
        }
    }
}

/// Reads `.lnk` targets like Electron's `shell.readShortcutLink` (IShellLinkW + IPersistFile,
/// `GetPath(SLGP_UNCPRIORITY)`). One COM object reused for every shortcut.
struct ShellLinkReader {
    link: IShellLinkW,
    file: IPersistFile,
}

impl ShellLinkReader {
    fn new() -> Option<Self> {
        // SAFETY: COM is initialised by the caller's guard.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
            let file: IPersistFile = link.cast().ok()?;
            Some(Self { link, file })
        }
    }

    fn target(&self, lnk: &str) -> Option<String> {
        let path = HSTRING::from(lnk);
        let mut buf = [0u16; 1024];
        // SAFETY: `path` is NUL-terminated; `buf` is writable for its length; no find-data out
        // pointer is requested.
        unsafe {
            self.file.Load(&path, STGM_READ).ok()?;
            self.link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_UNCPRIORITY.0 as u32).ok()?;
        }
        let s = from_wide(&buf);
        if s.is_empty() { None } else { Some(s) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clutter_filter_matches_word_boundary() {
        assert!(is_clutter("Uninstall Foo"));
        assert!(is_clutter("Help"));
        assert!(is_clutter("README.txt"));
        assert!(is_clutter("Release Notes"));
        assert!(!is_clutter("Helper Tool"));
        assert!(!is_clutter("Uninstaller"));
    }

    #[test]
    fn app_id_to_exe() {
        let pf = std::env::var("ProgramW6432").or_else(|_| std::env::var("ProgramFiles")).unwrap();
        assert_eq!(
            exe_from_app_id("{6d809377-6af0-444b-8957-a3773f02200e}\\Git/git-bash.exe").as_deref(),
            Some(format!("{pf}\\Git\\git-bash.exe").as_str())
        );
        assert_eq!(exe_from_app_id(r"C:\Tools\x.EXE").as_deref(), Some(r"C:\Tools\x.EXE"));
        assert_eq!(exe_from_app_id("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), None);
        assert_eq!(exe_from_app_id("{00000000-0000-0000-0000-000000000000}\\x.exe"), None);
    }

    #[test]
    fn open_app_checks_membership() {
        assert_eq!(open_app(&[], "nope"), Err(Error::UnknownApplication));
        assert_eq!(open_app(&[], &"x".repeat(1001)), Err(Error::InvalidArgument));
    }

    #[test]
    fn index_apps_smoke() {
        let apps = index_apps().expect("AppsFolder enumerates");
        println!("{} apps, {} with icons", apps.len(), apps.iter().filter(|a| a.icon.is_some()).count());
        for a in apps.iter().take(8) {
            println!("  {} | {} | {:?}", a.name, a.id, a.path);
        }
        assert!(!apps.is_empty());
        assert!(apps.iter().any(|a| a.icon.is_some()));
        let ids: HashSet<_> = apps.iter().map(|a| &a.id).collect();
        assert_eq!(ids.len(), apps.len());
        assert!(!apps.iter().any(|a| is_clutter(&a.name)));
    }
}
