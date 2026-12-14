//! Validation and normalisation at the trust boundary (focus.cjs:52-101, 582-597).
//! Error messages are Electron's, word for word; the UI shows them as-is.

use std::fmt;

use crate::categories::{CATEGORY_ICONS, builtin_categories};
use crate::types::{FocusCategory, FocusItem, FocusLink, FocusSetup, MAX_SESSION_MS};

/// A user-facing error, text identical to the Electron `Error` message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusError(pub String);

impl fmt::Display for FocusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FocusError {}

pub(crate) fn err<T>(msg: impl Into<String>) -> Result<T, FocusError> {
    Err(FocusError(msg.into()))
}

/// `str(v, max)` (focus.cjs:54): JS `length` counts UTF-16 code units.
pub(crate) fn check_len(v: &str, max: usize) -> Result<&str, FocusError> {
    if v.encode_utf16().count() > max { err("Invalid argument") } else { Ok(v) }
}

fn is_label_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'
}

/// `normalizeDomain` (focus.cjs:59-64): "https://www.Reddit.com/r/x" -> "reddit.com".
pub fn normalize_domain(raw: &str) -> Result<String, FocusError> {
    let mut d = raw.trim().to_lowercase();
    // ^[a-z]+:\/\/
    let scheme = d.bytes().take_while(u8::is_ascii_lowercase).count();
    if scheme > 0 && d[scheme..].starts_with("://") {
        d.drain(..scheme + 3);
    }
    // [/?#].*$ : `.` stops at line terminators, so the match must start after the last one.
    let after_lt = d
        .char_indices()
        .filter(|(_, c)| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
        .last()
        .map_or(0, |(i, c)| i + c.len_utf8());
    if let Some(i) = d[after_lt..].find(['/', '?', '#']) {
        d.truncate(after_lt + i);
    }
    // ^www\.
    if d.starts_with("www.") {
        d.drain(..4);
    }
    // :\d+$ : only the last ':' can be followed by nothing but digits.
    if let Some(i) = d.rfind(':') {
        let port = &d[i + 1..];
        if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) {
            d.truncate(i);
        }
    }
    // ^[a-z0-9-]+(\.[a-z0-9-]+)+$
    let parts: Vec<&str> = d.split('.').collect();
    let ok = parts.len() >= 2 && parts.iter().all(|p| !p.is_empty() && p.chars().all(is_label_char));
    if !ok || d.len() > 253 {
        return err(format!("\u{201c}{raw}\u{201d} isn't a website"));
    }
    Ok(d)
}

/// `cleanItem` (focus.cjs:66-76). Website titles are dropped; only built-ins carry them.
pub fn clean_item(it: &FocusItem) -> Result<FocusItem, FocusError> {
    match it {
        FocusItem::App { name, exe } => {
            let mut exe = exe.to_lowercase();
            if exe.ends_with(".exe") {
                exe.truncate(exe.len() - 4);
            }
            // ^[\w.\- ]{1,80}$
            let valid = exe.chars().count() <= 80 && exe.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | ' '));
            if !exe.is_empty() && !valid {
                return err("Invalid app");
            }
            Ok(FocusItem::App { name: check_len(name, 120)?.to_owned(), exe })
        }
        FocusItem::Website { domain, .. } => Ok(FocusItem::Website { domain: normalize_domain(check_len(domain, 300)?)?, titles: vec![] }),
        FocusItem::Category { id } => Ok(FocusItem::Category { id: check_len(id, 60)?.to_owned() }),
    }
}

/// `cleanSetup` (focus.cjs:78-92). The goal is trimmed but may come back empty.
pub fn clean_setup(s: &FocusSetup) -> Result<FocusSetup, FocusError> {
    let items = s.items.iter().take(300).map(clean_item).collect::<Result<Vec<_>, _>>()?;
    let duration_ms = match s.duration_ms {
        None => None,
        Some(d) if d < 60_000 => return err("Pick a duration of at least 1 minute"),
        Some(d) => Some(d.min(MAX_SESSION_MS)),
    };
    let link = match &s.link {
        Some(l) => Some(FocusLink {
            note_id: check_len(&l.note_id, 100)?.to_owned(),
            task: match &l.task {
                Some(t) => Some(check_len(t, 500)?.to_owned()),
                None => None,
            },
        }),
        None => None,
    };
    let goal = check_len(&s.goal, 200)?.trim().to_owned();
    Ok(FocusSetup { goal, mode: s.mode, items, duration_ms, link })
}

/// What the category editor submits (`focus:category-save`, native.ts:89).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CategoryInput {
    pub id: Option<String>,
    pub name: String,
    pub icon: String,
    pub items: Vec<FocusItem>,
}

/// Validates a user category (focus.cjs:582-597). `new_id` is used when `input.id` doesn't name
/// an existing user category.
pub fn clean_category(input: &CategoryInput, user: &[FocusCategory], new_id: impl FnOnce() -> String) -> Result<FocusCategory, FocusError> {
    let name = check_len(&input.name, 60)?.trim().to_owned();
    if name.is_empty() {
        return err("Give the category a name");
    }
    let mut items = Vec::new();
    for it in input.items.iter().take(300) {
        let it = clean_item(it)?;
        if !matches!(it, FocusItem::Category { .. }) {
            items.push(it);
        }
    }
    if items.is_empty() {
        return err("Add at least one app or website");
    }
    let icon = if CATEGORY_ICONS.contains(&input.icon.as_str()) { input.icon.clone() } else { "star".to_owned() };
    let id = match &input.id {
        Some(id) if user.iter().any(|c| &c.id == id) => id.clone(),
        _ => new_id(),
    };
    if builtin_categories().iter().any(|b| b.id == id) {
        return err("Built-in categories can\u{2019}t be edited. Duplicate it instead.");
    }
    Ok(FocusCategory { id, name, icon, builtin: false, items })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Mode;

    #[test]
    fn domains_normalise() {
        assert_eq!(normalize_domain("https://www.Reddit.com/r/rust?x#y").unwrap(), "reddit.com");
        assert_eq!(normalize_domain("  YouTube.com:8080 ").unwrap(), "youtube.com");
        assert_eq!(normalize_domain("news.ycombinator.com").unwrap(), "news.ycombinator.com");
        assert_eq!(normalize_domain("ftp://a-b.co.uk/").unwrap(), "a-b.co.uk");
        assert_eq!(normalize_domain("www.x.com#frag").unwrap(), "x.com");
    }

    #[test]
    fn bad_domains_are_rejected_with_electrons_message() {
        assert_eq!(normalize_domain("reddit").unwrap_err().0, "\u{201c}reddit\u{201d} isn't a website");
        assert!(normalize_domain("a..com").is_err());
        assert!(normalize_domain("a_b.com").is_err());
        assert!(normalize_domain("").is_err());
        assert!(normalize_domain(&format!("{}.com", "a".repeat(250))).is_err());
        // `.` in `[/?#].*$` doesn't cross a newline, so the path isn't stripped and it fails.
        assert!(normalize_domain("a.com/\nx").is_err());
    }

    #[test]
    fn items_clean() {
        assert_eq!(clean_item(&FocusItem::app("Slack", "Slack.EXE")).unwrap(), FocusItem::app("Slack", "slack"));
        assert_eq!(clean_item(&FocusItem::app("x", "")).unwrap(), FocusItem::app("x", ""));
        assert_eq!(clean_item(&FocusItem::app("x", "bad/exe")).unwrap_err().0, "Invalid app");
        assert_eq!(clean_item(&FocusItem::website("WWW.Reddit.com", &["Reddit"])).unwrap(), FocusItem::website("reddit.com", &[]));
        assert_eq!(clean_item(&FocusItem::category(&"x".repeat(61))).unwrap_err().0, "Invalid argument");
    }

    #[test]
    fn setup_cleans() {
        let s = FocusSetup { goal: "  Write  ".into(), mode: Mode::Allow, items: vec![], duration_ms: Some(30 * 3_600_000), link: None };
        let c = clean_setup(&s).unwrap();
        assert_eq!(c.goal, "Write");
        assert_eq!(c.duration_ms, Some(MAX_SESSION_MS));
        let short = FocusSetup { duration_ms: Some(59_999), ..s.clone() };
        assert_eq!(clean_setup(&short).unwrap_err().0, "Pick a duration of at least 1 minute");
        let long_goal = FocusSetup { goal: "g".repeat(201), ..s };
        assert_eq!(clean_setup(&long_goal).unwrap_err().0, "Invalid argument");
    }

    #[test]
    fn categories_validate() {
        let mk = || "c-new".to_owned();
        let input = CategoryInput { id: None, name: " Work ".into(), icon: "rocket".into(), items: vec![FocusItem::category("social"), FocusItem::app("Slack", "slack.exe")] };
        let c = clean_category(&input, &[], mk).unwrap();
        assert_eq!((c.id.as_str(), c.name.as_str(), c.icon.as_str(), c.builtin), ("c-new", "Work", "star", false));
        assert_eq!(c.items, vec![FocusItem::app("Slack", "slack")]);
        let empty = CategoryInput { name: "  ".into(), ..input.clone() };
        assert_eq!(clean_category(&empty, &[], mk).unwrap_err().0, "Give the category a name");
        let none = CategoryInput { items: vec![FocusItem::category("social")], ..input.clone() };
        assert_eq!(clean_category(&none, &[], mk).unwrap_err().0, "Add at least one app or website");
        // An unknown id gets a fresh one, a known one is kept.
        let edit = CategoryInput { id: Some("c-old".into()), ..input };
        assert_eq!(clean_category(&edit, &[], mk).unwrap().id, "c-new");
        assert_eq!(clean_category(&edit, std::slice::from_ref(&c_old()), mk).unwrap().id, "c-old");
    }

    fn c_old() -> FocusCategory {
        FocusCategory { id: "c-old".into(), name: "Old".into(), icon: "star".into(), builtin: false, items: vec![] }
    }
}
