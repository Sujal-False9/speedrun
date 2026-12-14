//! Pure rules: which window or process breaks a session (focus.cjs:94-153, 473-498).

use crate::types::{FocusCategory, FocusItem, FocusSession, Foreground, Mode, RunningApp, Verdict, VerdictKind};

/// Browsers whose window title is read for website rules (focus.cjs:12).
pub const BROWSERS: [&str; 16] = [
    "chrome", "msedge", "firefox", "brave", "opera", "opera_gx", "vivaldi", "arc", "helium", "zen", "librewolf", "chromium", "thorium", "floorp", "waterfox", "iexplore",
];

/// Never blocked, even in Allow mode: the shell, input, lock screen and this app (focus.cjs:14-17).
/// Win32 note: the Rune app's own exe name must be added by the caller via `own_window` in
/// [`crate::Engine::enforce`]; this list is Electron's verbatim.
pub const SYSTEM: [&str; 16] = [
    "explorer", "searchhost", "searchapp", "startmenuexperiencehost", "shellexperiencehost", "textinputhost", "lockapp", "applicationframehost", "systemsettings", "taskmgr", "dwm",
    "logonui", "consent", "electron", "raycast clone", "shellhost",
];

pub fn is_browser(exe: &str) -> bool {
    BROWSERS.contains(&exe)
}

pub fn is_system(exe: &str) -> bool {
    SYSTEM.contains(&exe)
}

/// An app rule, borrowed out of the items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppRule<'a> {
    pub name: &'a str,
    pub exe: &'a str,
}

/// A website rule, borrowed out of the items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiteRule<'a> {
    pub domain: &'a str,
    pub titles: &'a [String],
}

/// `resolveItems` (focus.cjs:96-108): expands categories one level; unknown ids are ignored.
pub fn resolve_items<'a>(items: &'a [FocusItem], cats: &'a [FocusCategory]) -> (Vec<AppRule<'a>>, Vec<SiteRule<'a>>) {
    let mut apps = Vec::new();
    let mut sites = Vec::new();
    let mut add = |it: &'a FocusItem| match it {
        FocusItem::App { name, exe } => apps.push(AppRule { name, exe }),
        FocusItem::Website { domain, titles } => sites.push(SiteRule { domain, titles }),
        FocusItem::Category { .. } => {}
    };
    for it in items {
        match it {
            FocusItem::Category { id } => {
                if let Some(c) = cats.iter().find(|c| &c.id == id) {
                    c.items.iter().for_each(&mut add);
                }
            }
            _ => add(it),
        }
    }
    (apps, sites)
}

/// `appMatches` (focus.cjs:110-114): exe equal, or name equal ignoring case.
pub fn app_matches(a: &AppRule<'_>, exe: &str, app: &str) -> bool {
    let exe = exe.to_lowercase();
    let name = app.to_lowercase();
    (!a.exe.is_empty() && a.exe == exe) || (!a.name.is_empty() && a.name.to_lowercase() == name)
}

fn is_alnum(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

/// `(^|[^a-z0-9])needle([^a-z0-9]|$)` against `hay`.
fn whole_word(hay: &str, needle: &str) -> bool {
    let mut from = 0;
    while from <= hay.len() {
        let Some(off) = hay[from..].find(needle) else { return false };
        let i = from + off;
        let before = hay[..i].chars().next_back();
        let after = hay[i + needle.len()..].chars().next();
        if before.is_none_or(|c| !is_alnum(c)) && after.is_none_or(|c| !is_alnum(c)) {
            return true;
        }
        // Next char boundary after i.
        from = i + hay[i..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// `siteMatches` (focus.cjs:116-123): domain in the lower-cased title, any listed title
/// (case-sensitive), or the domain's label as a whole word ("reddit.com" -> "reddit").
pub fn site_matches(s: &SiteRule<'_>, title: &str) -> bool {
    let t = title.to_lowercase();
    if t.contains(s.domain) {
        return true;
    }
    if s.titles.iter().any(|x| title.contains(x.as_str())) {
        return true;
    }
    let parts: Vec<&str> = s.domain.split('.').collect();
    let label = if parts.len() >= 2 { parts[parts.len() - 2] } else { "" };
    // JS `length` is UTF-16 units; domains are ASCII after normalisation.
    if label.encode_utf16().count() <= 2 {
        return false;
    }
    let cleaned: String = label.chars().filter(|&c| is_alnum(c)).collect();
    whole_word(&t, &cleaned)
}

/// The page part of a browser title: "Rust - Reddit - Google Chrome" -> "Rust - Reddit"
/// (`title.replace(/ [-—–] [^-—–]+$/, '').trim()`, focus.cjs:132).
pub fn page_title(title: &str) -> String {
    let is_dash = |c: char| matches!(c, '-' | '\u{2014}' | '\u{2013}');
    // The tail may not contain a dash, so only the last dash can start the match.
    if let Some((d, c)) = title.char_indices().filter(|&(_, c)| is_dash(c)).last() {
        let after = d + c.len_utf8();
        if title[..d].ends_with(' ') && title[after..].starts_with(' ') && title.len() > after + 1 {
            return title[..d - 1].trim().to_owned();
        }
    }
    title.trim().to_owned()
}

/// `/^(new tab|start page|new private tab|)$/i` (focus.cjs:133). JS `/i` without `u` folds ASCII only.
pub fn is_blank_page(page: &str) -> bool {
    ["new tab", "start page", "new private tab", ""].iter().any(|b| page.eq_ignore_ascii_case(b))
}

/// `verdictFor` (focus.cjs:126-153): does the foreground window break the session's rules?
pub fn verdict(s: &FocusSession, fg: &Foreground, cats: &[FocusCategory]) -> Option<Verdict> {
    let exe = fg.exe.to_lowercase();
    if exe.is_empty() || is_system(&exe) {
        return None;
    }
    let (apps, sites) = resolve_items(&s.items, cats);
    let browser = is_browser(&exe);
    let title = fg.title.as_str();
    let page = page_title(title);
    let blank = is_blank_page(&page);

    if browser && !blank {
        let hit = sites.iter().find(|x| site_matches(x, title));
        match (s.mode, hit) {
            (Mode::Block, Some(hit)) => {
                return Some(Verdict { kind: VerdictKind::Website, label: hit.domain.to_owned(), key: format!("site:{}", hit.domain), exe: None });
            }
            (Mode::Allow, None) => {
                let browser_allowed = apps.iter().any(|a| app_matches(a, &fg.exe, &fg.app));
                // Allowed browser with no sites listed: every website stays blocked (Raycast's default).
                if browser_allowed || !sites.is_empty() {
                    let label = if page.is_empty() { "This website".to_owned() } else { page.clone() };
                    return Some(Verdict { kind: VerdictKind::Website, label, key: format!("site-title:{page}"), exe: None });
                }
            }
            _ => {}
        }
    }
    let app_hit = apps.iter().find(|a| app_matches(a, &fg.exe, &fg.app));
    match (s.mode, app_hit) {
        (Mode::Block, Some(a)) => {
            let id = if a.exe.is_empty() { a.name } else { a.exe };
            Some(Verdict { kind: VerdictKind::App, label: a.name.to_owned(), key: format!("app:{id}"), exe: Some(exe) })
        }
        // A browser is implicitly allowed when websites are listed (only those sites open).
        (Mode::Allow, None) if !browser || sites.is_empty() => {
            let label = if fg.app.is_empty() { fg.exe.clone() } else { fg.app.clone() };
            Some(Verdict { kind: VerdictKind::App, label, key: format!("app:{exe}"), exe: Some(exe) })
        }
        _ => None,
    }
}

/// Apps a block-mode session closes when it starts or resumes (`closeBlockedRunning`,
/// focus.cjs:318-323): unique, non-empty exes that aren't system processes or browsers.
pub fn exes_to_close_on_start(s: &FocusSession, cats: &[FocusCategory]) -> Vec<String> {
    if s.mode != Mode::Block {
        return vec![];
    }
    let (apps, _) = resolve_items(&s.items, cats);
    let mut out: Vec<String> = Vec::new();
    for a in apps {
        if !a.exe.is_empty() && !out.iter().any(|e| e == a.exe) && !is_system(a.exe) && !is_browser(a.exe) {
            out.push(a.exe.to_owned());
        }
    }
    out
}

/// One process the block-mode sweep closes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SweepHit {
    /// Lower-cased running exe, passed to close-app.
    pub exe: String,
    /// The matching rule's name, for the "… is blocked" toast.
    pub name: String,
}

/// The block-mode sweep of running processes (focus.cjs:473-498), without side effects.
/// Returns nothing unless the session is running in block mode.
pub fn sweep(s: &FocusSession, running: &[RunningApp], cats: &[FocusCategory], now: i64) -> Vec<SweepHit> {
    if s.status != crate::types::Status::Running || s.mode != Mode::Block {
        return vec![];
    }
    let (apps, _) = resolve_items(&s.items, cats);
    let mut out: Vec<SweepHit> = Vec::new();
    for p in running {
        let exe = p.exe.to_lowercase();
        if exe.is_empty() || is_system(&exe) || is_browser(&exe) || out.iter().any(|h| h.exe == exe) {
            continue;
        }
        let Some(hit) = apps.iter().find(|a| app_matches(a, &exe, &p.app)) else { continue };
        let id = if hit.exe.is_empty() { hit.name } else { hit.exe };
        if s.is_snoozed(&format!("app:{id}"), now) {
            continue;
        }
        out.push(SweepHit { exe, name: hit.name.to_owned() });
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::categories::all_categories;
    use crate::types::Status;

    fn session(mode: Mode, items: Vec<FocusItem>) -> FocusSession {
        FocusSession {
            id: "t".into(),
            goal: "Work".into(),
            mode,
            items,
            duration_ms: None,
            link: None,
            speedrun: None,
            started_at: 0,
            accumulated_ms: 0,
            running_since: Some(0),
            status: Status::Running,
            paused_until: None,
            break_notified: false,
            snoozed: BTreeMap::new(),
            in_taskbar: false,
            completed_at: None,
            auto_completed: None,
        }
    }

    fn fg(exe: &str, app: &str, title: &str) -> Foreground {
        Foreground { hwnd: 1, exe: exe.into(), app: app.into(), title: title.into() }
    }

    fn v(s: &FocusSession, f: &Foreground) -> Option<Verdict> {
        verdict(s, f, &all_categories(&[]))
    }

    #[test]
    fn page_titles() {
        assert_eq!(page_title("r/rust - Reddit - Google Chrome"), "r/rust - Reddit");
        assert_eq!(page_title("New Tab - Google Chrome"), "New Tab");
        assert_eq!(page_title("Inbox \u{2014} Mozilla Firefox"), "Inbox");
        assert_eq!(page_title("Mozilla Firefox"), "Mozilla Firefox");
        assert_eq!(page_title(" - Google Chrome"), "");
        // A trailing dash with nothing after it isn't a browser suffix.
        assert_eq!(page_title("a - "), "a -");
        assert!(is_blank_page("new TAB"));
        assert!(is_blank_page(""));
        assert!(!is_blank_page("New Tab 2"));
    }

    #[test]
    fn whole_word_label() {
        let d = SiteRule { domain: "reddit.com", titles: &[] };
        assert!(site_matches(&d, "Reddit"));
        assert!(site_matches(&d, "Hot posts | reddit"));
        assert!(!site_matches(&d, "redditor stories"));
        assert!(!site_matches(&d, "myreddit"));
        let x = SiteRule { domain: "x.com", titles: &[] };
        assert!(!site_matches(&x, "X"), "labels of 2 chars or fewer aren't matched as words");
        assert!(site_matches(&x, "see x.com now"));
        let titles = vec!["/ X".to_owned()];
        let xt = SiteRule { domain: "x.com", titles: &titles };
        assert!(site_matches(&xt, "Home / X - Google Chrome"));
        assert!(!site_matches(&xt, "home / x"), "listed titles are case-sensitive");
    }

    #[test]
    fn reddit_title_is_blocked_by_social() {
        let s = session(Mode::Block, vec![FocusItem::category("social")]);
        let got = v(&s, &fg("chrome", "Google Chrome", "r/rust - The Rust Programming Language - Google Chrome")).unwrap();
        assert_eq!(got, Verdict { kind: VerdictKind::Website, label: "reddit.com".into(), key: "site:reddit.com".into(), exe: None });
        let got = v(&s, &fg("CHROME", "", "Reddit - Dive into anything - Google Chrome")).unwrap();
        assert_eq!(got.key, "site:reddit.com");
        assert_eq!(v(&s, &fg("chrome", "", "Docs - Google Chrome")), None);
    }

    #[test]
    fn blank_tab_is_never_a_site() {
        let s = session(Mode::Block, vec![FocusItem::category("social")]);
        assert_eq!(v(&s, &fg("chrome", "Google Chrome", "New Tab - Google Chrome")), None);
        let a = session(Mode::Allow, vec![FocusItem::website("docs.rs", &[]), FocusItem::app("Chrome", "chrome")]);
        assert_eq!(v(&a, &fg("msedge", "Edge", "New tab - Microsoft\u{200b} Edge")), None);
    }

    #[test]
    fn block_mode_apps() {
        let s = session(Mode::Block, vec![FocusItem::category("messaging"), FocusItem::app("Notion", "")]);
        let got = v(&s, &fg("Slack", "Slack", "general")).unwrap();
        assert_eq!(got, Verdict { kind: VerdictKind::App, label: "Slack".into(), key: "app:slack".into(), exe: Some("slack".into()) });
        let got = v(&s, &fg("notion_x", "notion", "Page")).unwrap();
        assert_eq!(got.key, "app:Notion");
        assert_eq!(v(&s, &fg("code", "Visual Studio Code", "x")), None);
        assert_eq!(v(&s, &fg("explorer", "Slack", "x")), None, "system processes are never blocked");
        assert_eq!(v(&s, &fg("", "Slack", "x")), None);
    }

    #[test]
    fn allow_mode_with_no_sites() {
        // Only VS Code and Chrome allowed, no websites: every site in Chrome is blocked.
        let s = session(Mode::Allow, vec![FocusItem::app("Code", "code"), FocusItem::app("Chrome", "chrome")]);
        let got = v(&s, &fg("chrome", "Google Chrome", "docs.rs - Google Chrome")).unwrap();
        assert_eq!(got, Verdict { kind: VerdictKind::Website, label: "docs.rs".into(), key: "site-title:docs.rs".into(), exe: None });
        let got = v(&s, &fg("chrome", "Google Chrome", " - Google Chrome"));
        assert_eq!(got, None, "blank page in an allowed browser");
        assert_eq!(v(&s, &fg("code", "", "main.rs")), None);
        let got = v(&s, &fg("Slack", "", "general")).unwrap();
        assert_eq!(got, Verdict { kind: VerdictKind::App, label: "Slack".into(), key: "app:slack".into(), exe: Some("slack".into()) });
        // A browser that isn't allowed and no sites listed: blocked as an app.
        let got = v(&s, &fg("firefox", "Firefox", "Rust - Mozilla Firefox")).unwrap();
        assert_eq!(got.kind, VerdictKind::App);
        assert_eq!(got.key, "app:firefox");
    }

    #[test]
    fn allow_mode_with_sites_allows_browsers_implicitly() {
        let s = session(Mode::Allow, vec![FocusItem::website("docs.rs", &[])]);
        assert_eq!(v(&s, &fg("firefox", "", "serde - docs.rs - Mozilla Firefox")), None);
        let got = v(&s, &fg("firefox", "", "YouTube - Mozilla Firefox")).unwrap();
        assert_eq!(got.key, "site-title:YouTube");
        assert_eq!(v(&s, &fg("firefox", "", "New Tab - Mozilla Firefox")), None);
        assert_eq!(v(&s, &fg("slack", "Slack", "x")).unwrap().key, "app:slack");
    }

    #[test]
    fn sweep_closes_blocked_running_apps() {
        let mut s = session(Mode::Block, vec![FocusItem::category("messaging"), FocusItem::category("gaming")]);
        let running = vec![
            RunningApp { exe: "Discord".into(), app: "Discord".into() },
            RunningApp { exe: "discord".into(), app: "Discord".into() },
            RunningApp { exe: "chrome".into(), app: "Google Chrome".into() },
            RunningApp { exe: "explorer".into(), app: "Slack".into() },
            RunningApp { exe: "steam".into(), app: "Steam".into() },
            RunningApp { exe: "code".into(), app: "Code".into() },
        ];
        let cats = all_categories(&[]);
        let hits = sweep(&s, &running, &cats, 0);
        assert_eq!(hits, vec![SweepHit { exe: "discord".into(), name: "Discord".into() }, SweepHit { exe: "steam".into(), name: "Steam".into() }]);
        s.snoozed.insert("app:steam".into(), 100);
        assert_eq!(sweep(&s, &running, &cats, 99).len(), 1);
        assert_eq!(sweep(&s, &running, &cats, 100).len(), 2, "snooze has expired at its own timestamp");
        s.mode = Mode::Allow;
        assert!(sweep(&s, &running, &cats, 0).is_empty());
    }

    #[test]
    fn start_closes_unique_non_browser_apps() {
        let s = session(Mode::Block, vec![FocusItem::category("streaming"), FocusItem::app("Spotify", "spotify"), FocusItem::app("Chrome", "chrome"), FocusItem::app("Odd", "")]);
        assert_eq!(exes_to_close_on_start(&s, &all_categories(&[])), vec!["netflix", "spotify"]);
    }
}
