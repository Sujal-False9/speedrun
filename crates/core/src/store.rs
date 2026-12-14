//! JSON storage in `%APPDATA%\raycast-rune`.
//!
//! Everything here does blocking file I/O. Call it from a background thread, never from the UI thread
//! (use [`save_json_in_background`] to fire and forget). Writes are atomic: the JSON goes to
//! `<file>.tmp`, is flushed to disk, then renamed over the target, the same scheme `notes.cjs` and
//! `focus.cjs` use, so a crash never leaves a half-written file.
//!
//! The Electron app's folder (`%APPDATA%\raycast-clone`) is read-only for this app: [`save_json`]
//! refuses to write into it.

use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Folder name of this app under `%APPDATA%`.
pub const APP_DIR_NAME: &str = "raycast-rune";
/// Folder name of the Electron app under `%APPDATA%` (read-only for us).
pub const ELECTRON_DIR_NAME: &str = "raycast-clone";

#[derive(Debug)]
pub enum StoreError {
    /// `%APPDATA%` is not set.
    NoAppData,
    /// Tried to write inside the Electron app's folder.
    ReadOnlyLocation(PathBuf),
    Io(io::Error),
    Json(serde_json::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::NoAppData => f.write_str("the APPDATA environment variable is not set"),
            StoreError::ReadOnlyLocation(p) => write!(f, "refusing to write into the Electron app's folder: {}", p.display()),
            StoreError::Io(e) => write!(f, "file error: {e}"),
            StoreError::Json(e) => write!(f, "invalid JSON: {e}"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StoreError::Io(e) => Some(e),
            StoreError::Json(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for StoreError {
    fn from(e: io::Error) -> Self {
        StoreError::Io(e)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(e: serde_json::Error) -> Self {
        StoreError::Json(e)
    }
}

/// `%APPDATA%` from the environment.
pub fn appdata_dir() -> Option<PathBuf> {
    let v: OsString = std::env::var_os("APPDATA")?;
    (!v.is_empty()).then(|| PathBuf::from(v))
}

/// `%APPDATA%\raycast-rune`. Not created; [`save_json`] creates it on first write.
pub fn data_dir() -> Option<PathBuf> {
    appdata_dir().map(|d| d.join(APP_DIR_NAME))
}

/// `%APPDATA%\raycast-clone`, the Electron app's folder.
pub fn electron_dir() -> Option<PathBuf> {
    appdata_dir().map(|d| d.join(ELECTRON_DIR_NAME))
}

/// `%APPDATA%\raycast-rune\<file>`.
pub fn data_path(file: &str) -> Option<PathBuf> {
    data_dir().map(|d| d.join(file))
}

fn lower(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// Whether `path` is the Electron data folder or inside it.
pub fn is_in_electron_dir(path: &Path) -> bool {
    let Some(dir) = electron_dir() else {
        return false;
    };
    let (p, d) = (lower(path), lower(&dir));
    p == d || p.strip_prefix(&d).is_some_and(|rest| rest.starts_with('\\'))
}

/// [`load_json`] for `%APPDATA%\raycast-rune\<file>`.
pub fn load_data_json<T: DeserializeOwned>(file: &str) -> Result<Option<T>, StoreError> {
    load_json(&data_path(file).ok_or(StoreError::NoAppData)?)
}

/// [`save_json`] for `%APPDATA%\raycast-rune\<file>`.
pub fn save_data_json<T: Serialize + ?Sized>(file: &str, value: &T) -> Result<(), StoreError> {
    save_json(&data_path(file).ok_or(StoreError::NoAppData)?, value)
}

/// Reads and parses `path`. A missing file is `Ok(None)`; unreadable or invalid JSON is an error.
/// A UTF-8 BOM is ignored.
pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, StoreError> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&bytes);
    Ok(Some(serde_json::from_slice(body)?))
}

/// Like [`load_json`] but, as the Electron app does on first run or a corrupt file, falls back to
/// `T::default()` on any problem.
pub fn load_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> T {
    load_json(path).ok().flatten().unwrap_or_default()
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().map(OsString::from).unwrap_or_default();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Serialises `value` and writes it atomically to `path` (parent folders are created).
pub fn save_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<(), StoreError> {
    if is_in_electron_dir(path) {
        return Err(StoreError::ReadOnlyLocation(path.to_path_buf()));
    }
    let bytes = serde_json::to_vec(value)?;
    write_atomic(path, &bytes)?;
    Ok(())
}

/// Writes `bytes` to `<path>.tmp`, syncs, and renames over `path`. The temp file is removed on failure.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let tmp = tmp_path(path);
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        // std::fs::rename replaces an existing file on Windows (MOVEFILE_REPLACE_EXISTING).
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Serialises `value` now (on the calling thread, so the snapshot is consistent) and writes it on a
/// new thread. Join the handle to learn the result, or drop it to ignore failures.
///
/// For rapid changes keep your own debounce (Electron waits 300 to 800 ms) and call this once.
pub fn save_json_in_background<T: Serialize + ?Sized>(path: PathBuf, value: &T) -> JoinHandle<Result<(), StoreError>> {
    let bytes = serde_json::to_vec(value).map_err(StoreError::from);
    std::thread::spawn(move || {
        if is_in_electron_dir(&path) {
            return Err(StoreError::ReadOnlyLocation(path));
        }
        write_atomic(&path, &bytes?).map_err(StoreError::from)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[derive(Debug, PartialEq, Serialize, Deserialize, Default)]
    struct Doc {
        name: String,
        n: u32,
    }

    /// A fresh scratch folder under the OS temp dir, removed on drop.
    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static N: AtomicU32 = AtomicU32::new(0);
            let p = std::env::temp_dir().join(format!("app-core-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
            let _ = fs::remove_dir_all(&p);
            Scratch(p)
        }
        fn path(&self, f: &str) -> PathBuf {
            self.0.join(f)
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn doc() -> Doc {
        Doc { name: "héllo ✌️".into(), n: 7 }
    }

    #[test]
    fn missing_file_is_none() {
        let s = Scratch::new();
        let got: Option<Doc> = load_json(&s.path("nope.json")).expect("not an error");
        assert!(got.is_none());
        assert_eq!(load_json_or_default::<Doc>(&s.path("nope.json")), Doc::default());
    }

    #[test]
    fn save_then_load_round_trips_and_creates_folders() {
        let s = Scratch::new();
        let p = s.path("a/b/doc.json");
        save_json(&p, &doc()).expect("save");
        assert_eq!(load_json::<Doc>(&p).expect("load"), Some(doc()));
    }

    #[test]
    fn overwrite_replaces_and_leaves_no_temp_file() {
        let s = Scratch::new();
        let p = s.path("doc.json");
        save_json(&p, &Doc { name: "one".into(), n: 1 }).expect("save 1");
        save_json(&p, &Doc { name: "two".into(), n: 2 }).expect("save 2");
        assert_eq!(load_json::<Doc>(&p).expect("load").map(|d| d.n), Some(2));
        let names: Vec<_> = fs::read_dir(&s.0).expect("dir").filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
        assert_eq!(names, vec![OsString::from("doc.json")]);
    }

    #[test]
    fn failed_write_keeps_the_old_file_and_cleans_up() {
        let s = Scratch::new();
        let p = s.path("doc.json");
        save_json(&p, &doc()).expect("save");
        // A directory squatting on the temp name makes File::create fail.
        fs::create_dir(tmp_path(&p)).expect("squat");
        assert!(save_json(&p, &Doc::default()).is_err());
        assert_eq!(load_json::<Doc>(&p).expect("load"), Some(doc()));
    }

    #[test]
    fn invalid_json_is_an_error_but_default_loader_recovers() {
        let s = Scratch::new();
        let p = s.path("bad.json");
        fs::create_dir_all(&s.0).expect("dir");
        fs::write(&p, "{not json").expect("write");
        assert!(matches!(load_json::<Doc>(&p), Err(StoreError::Json(_))));
        assert_eq!(load_json_or_default::<Doc>(&p), Doc::default());
    }

    #[test]
    fn bom_is_ignored() {
        let s = Scratch::new();
        let p = s.path("bom.json");
        fs::create_dir_all(&s.0).expect("dir");
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend_from_slice(br#"{"name":"x","n":3}"#);
        fs::write(&p, b).expect("write");
        assert_eq!(load_json::<Doc>(&p).expect("load").map(|d| d.n), Some(3));
    }

    #[test]
    fn background_save_completes() {
        let s = Scratch::new();
        let p = s.path("bg.json");
        let h = save_json_in_background(p.clone(), &doc());
        h.join().expect("thread").expect("save");
        assert_eq!(load_json::<Doc>(&p).expect("load"), Some(doc()));
    }

    #[test]
    fn tmp_name_appends_to_the_file_name() {
        assert_eq!(tmp_path(Path::new("C:\\x\\notes.json")), PathBuf::from("C:\\x\\notes.json.tmp"));
    }

    #[test]
    fn paths_follow_appdata() {
        // Only checks the relationship, so it works whatever APPDATA is (or if unset).
        match appdata_dir() {
            Some(a) => {
                assert_eq!(data_dir(), Some(a.join("raycast-rune")));
                assert_eq!(data_path("x.json"), Some(a.join("raycast-rune").join("x.json")));
                assert_eq!(electron_dir(), Some(a.join("raycast-clone")));
            }
            None => assert!(data_dir().is_none() && data_path("x.json").is_none()),
        }
    }

    #[test]
    fn electron_folder_is_write_protected() {
        let Some(e) = electron_dir() else { return };
        assert!(is_in_electron_dir(&e));
        assert!(is_in_electron_dir(&e.join("notes.json")));
        assert!(is_in_electron_dir(&PathBuf::from(e.to_string_lossy().to_uppercase()).join("x.json")));
        assert!(!is_in_electron_dir(&e.with_file_name("raycast-clone-other").join("x.json")));
        if let Some(d) = data_dir() {
            assert!(!is_in_electron_dir(&d.join("notes.json")));
        }
        let err = save_json(&e.join("notes.json"), &doc());
        assert!(matches!(err, Err(StoreError::ReadOnlyLocation(_))));
        let h = save_json_in_background(e.join("focus.json"), &doc());
        assert!(matches!(h.join().expect("thread"), Err(StoreError::ReadOnlyLocation(_))));
    }
}
