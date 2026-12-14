//! File search. main.cjs does not use Windows Search: it walks the user folders into an
//! in-memory index (main.cjs `buildFileIndex`, 168-198), rebuilt every 15 minutes (main.cjs:613),
//! and scores names against it (`searchFiles`, 215-245). This is a straight port.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, UNIX_EPOCH};

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos,
    KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::core::GUID;

use crate::error::Result;
use crate::icon::{Icon, file_icon};
use crate::util::{check_len, js_len};

/// How often Electron rebuilt the index (main.cjs:613).
pub const FILE_INDEX_REFRESH: Duration = Duration::from_secs(15 * 60);

const LIMIT: usize = 60_000;
const MAX_DEPTH: u32 = 5;
const SKIP_DIRS: [&str; 10] =
    ["node_modules", ".git", "$recycle.bin", "appdata", "__pycache__", ".cache", ".venv", "venv", "dist", "build"];

#[derive(Clone, Debug)]
struct Entry {
    name: String,
    lower: String,
    path: String,
    dir: bool,
    /// `path.length` in UTF-16 units, for the score tie-break.
    path_len: usize,
}

/// A search result, the shape `files:search` returned (main.cjs:233-243).
#[derive(Clone, Debug)]
pub struct FileHit {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub icon: Option<Arc<Icon>>,
    /// Bytes, files only; `None` for folders or when the file vanished since indexing.
    pub size: Option<u64>,
    /// Modification time in ms since the Unix epoch (`stat.mtimeMs`).
    pub modified: Option<f64>,
}

/// Snapshot of the user's files. Build it on a worker thread and swap it in.
#[derive(Debug, Default)]
pub struct FileIndex {
    entries: Vec<Entry>,
    paths: HashSet<String>,
}

impl FileIndex {
    /// Walks Desktop, Documents, Downloads, Pictures, Videos and Music, five levels deep, up to
    /// 60 000 entries, skipping dot files, `~$` temp files, `desktop.ini` and the `SKIP_DIRS`
    /// folders (main.cjs:166-198). Unreadable folders are skipped silently.
    pub fn build() -> Self {
        let ids: [&GUID; 6] =
            [&FOLDERID_Desktop, &FOLDERID_Documents, &FOLDERID_Downloads, &FOLDERID_Pictures, &FOLDERID_Videos, &FOLDERID_Music];
        let roots: Vec<PathBuf> = ids.into_iter().filter_map(known_folder_path).map(PathBuf::from).collect();
        Self::build_from(&roots)
    }

    /// Same walk over explicit roots (duplicates are visited once).
    pub fn build_from(roots: &[PathBuf]) -> Self {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for root in roots {
            if seen.insert(root.clone()) {
                visit(root, MAX_DEPTH, &mut out);
            }
        }
        let paths = out.iter().map(|e| e.path.clone()).collect();
        FileIndex { entries: out, paths }
    }

    /// Number of indexed entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when nothing was indexed.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// True if `path` is in the index. `files:open` only opens indexed paths (main.cjs:525).
    pub fn contains(&self, path: &str) -> bool {
        self.paths.contains(path)
    }

    /// `files:reveal`'s rule (main.cjs:529-536): indexed paths, plus any existing `.exe` or
    /// `.lnk` (apps expose their exe path).
    pub fn may_reveal(&self, path: &str) -> bool {
        if self.contains(path) {
            return true;
        }
        let lower = path.to_ascii_lowercase();
        (lower.ends_with(".exe") || lower.ends_with(".lnk")) && Path::new(path).exists()
    }

    /// Scores names against `query` and returns the best `limit` hits with icon, size and mtime.
    ///
    /// Port of `searchFiles` (main.cjs:215-245): query trimmed and lowercased, under 2 characters
    /// gives nothing; exact 100, prefix 80, word prefix (split on whitespace `- _ . ( )`) 60,
    /// substring 40, minus `path.length / 1000`; stable sort; `limit` defaults to 20 and is capped
    /// at 50. Queries over 300 characters fail with "Invalid argument" (main.cjs:522). Icons load
    /// through the shell (COM), so call this off the UI thread.
    pub fn search(&self, query: &str, limit: Option<usize>) -> Result<Vec<FileHit>> {
        check_len(query, 300)?;
        let q = query.trim().to_lowercase();
        if js_len(&q) < 2 {
            return Ok(Vec::new());
        }
        let mut scored: Vec<(&Entry, f64)> = self
            .entries
            .iter()
            .filter_map(|f| {
                let s = score(&f.lower, &q);
                (s > 0.0).then(|| (f, s - f.path_len as f64 / 1000.0))
            })
            .collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let take = match limit {
            None | Some(0) => 20,
            Some(n) => n,
        }
        .min(50);
        Ok(scored.into_iter().take(take).map(|(f, _)| hit(f)).collect())
    }
}

fn score(lower: &str, q: &str) -> f64 {
    if lower == q {
        100.0
    } else if lower.starts_with(q) {
        80.0
    } else if lower
        .split(|c: char| c.is_whitespace() || matches!(c, '-' | '_' | '.' | '(' | ')'))
        .any(|w| w.starts_with(q))
    {
        60.0
    } else if lower.contains(q) {
        40.0
    } else {
        0.0
    }
}

fn visit(dir: &Path, depth: u32, out: &mut Vec<Entry>) {
    if out.len() >= LIMIT {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        if out.len() >= LIMIT {
            return;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.starts_with("~$") || name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        let full = e.path();
        let path = full.to_string_lossy().into_owned();
        let dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let lower = name.to_lowercase();
        let recurse = dir && depth > 0 && !SKIP_DIRS.contains(&lower.as_str());
        out.push(Entry { path_len: js_len(&path), name, lower, path, dir });
        if recurse {
            visit(&full, depth - 1, out);
        }
    }
}

fn hit(f: &Entry) -> FileHit {
    let meta = std::fs::metadata(&f.path).ok();
    let modified = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64() * 1000.0);
    FileHit {
        name: f.name.clone(),
        path: f.path.clone(),
        dir: f.dir,
        icon: icon_for(f),
        size: meta.as_ref().filter(|_| !f.dir).map(|m| m.len()),
        modified,
    }
}

/// Node's `path.extname`: from the last dot, unless the dot starts the name.
fn extname(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 => &name[i..],
        _ => "",
    }
}

/// `iconFor` (main.cjs:201-213): one icon per extension, except `.exe`, `.lnk`, `.ico` and
/// extensionless files, which get their own. Cached for the life of the process.
fn icon_for(f: &Entry) -> Option<Arc<Icon>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Arc<Icon>>>>> = OnceLock::new();
    let ext = if f.dir { ":folder".to_string() } else { extname(&f.name).to_lowercase() };
    let per_file = matches!(ext.as_str(), ".exe" | ".lnk" | ".ico" | "");
    let key = if per_file { f.path.clone() } else { ext };
    let cache = CACHE.get_or_init(Default::default);
    if let Some(v) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return v;
    }
    let icon = file_icon(&f.path).map(Arc::new);
    if let Ok(mut c) = cache.lock() {
        c.insert(key, icon.clone());
    }
    icon
}

fn known_folder_path(id: &GUID) -> Option<String> {
    // SAFETY: on success the returned string is CoTaskMemAlloc'd; we copy it and free it once.
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_tree() -> PathBuf {
        let root = std::env::temp_dir().join(format!("win32-files-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["Budget", "node_modules/pkg", "a/b/c/d/e/f/g"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        for f in ["budget.xlsx", "Budget/report-budget.pdf", "my budget plan.txt", ".hidden", "~$lock.docx", "desktop.ini", "node_modules/pkg/budget.js", "a/b/c/d/e/deep.txt", "a/b/c/d/e/f/g/toodeep.txt"] {
            std::fs::write(root.join(f), b"x").unwrap();
        }
        root
    }

    #[test]
    fn walk_and_score_match_main_cjs() {
        let root = temp_tree();
        let idx = FileIndex::build_from(&[root.clone(), root.clone()]);
        let names: Vec<_> = idx.entries.iter().map(|e| e.name.as_str()).collect();
        assert!(!names.contains(&".hidden") && !names.contains(&"~$lock.docx") && !names.contains(&"desktop.ini"));
        // node_modules itself is listed but not entered.
        assert!(names.contains(&"node_modules") && !names.contains(&"budget.js"));
        // visit(root, 5) recurses five times: a/b/c/d/e's children (deep.txt, f) are listed, f's are not.
        assert!(names.contains(&"deep.txt") && names.contains(&"f") && !names.contains(&"g"));

        assert!(idx.search("b", None).unwrap().is_empty());
        let hits = idx.search("  BUDGET ", None).unwrap();
        let order: Vec<_> = hits.iter().map(|h| h.name.as_str()).collect();
        // "Budget" exact (100) > "budget.xlsx" prefix (80) > "my budget plan.txt"/"report-budget.pdf" word prefix (60).
        assert_eq!(order[0], "Budget");
        assert_eq!(order[1], "budget.xlsx");
        assert_eq!(order.len(), 4);
        assert!(hits[0].dir && hits[0].size.is_none() && hits[0].modified.is_some());
        assert_eq!(hits[1].size, Some(1));
        assert!(idx.contains(&hits[1].path));
        assert_eq!(idx.search("budget", Some(1)).unwrap().len(), 1);
        assert!(idx.search(&"q".repeat(301), None).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn extname_like_node() {
        assert_eq!(extname("a.TXT"), ".TXT");
        assert_eq!(extname("archive.tar.gz"), ".gz");
        assert_eq!(extname("Makefile"), "");
        assert_eq!(extname(".env"), "");
    }

    #[test]
    fn user_roots_resolve() {
        assert!(known_folder_path(&FOLDERID_Documents).is_some());
    }
}
