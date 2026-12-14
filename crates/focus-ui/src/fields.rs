//! The data side of `src/focus/fields.tsx`: item keys and labels, the website guess from typed
//! text, and the suggestion list of the Block / Allow item picker. The picker and dropdown widgets
//! themselves belong to the launcher's Focus forms.

use app_core::fuzzy::score;
use focus_engine::{FocusCategory, FocusItem};
use rune::Icon;

use crate::icons;

/// `AppChoice` (fields.tsx:162): an installed or running app the picker can add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppChoice {
    pub name: String,
    pub exe: String,
}

/// `itemKey` (fields.tsx:164-166): `app:{exe or name}`, `site:{domain}`, `cat:{id}`.
pub fn item_key(item: &FocusItem) -> String {
    match item {
        FocusItem::App { name, exe } => format!("app:{}", if exe.is_empty() { name } else { exe }),
        FocusItem::Website { domain, .. } => format!("site:{domain}"),
        FocusItem::Category { id } => format!("cat:{id}"),
    }
}

/// `toDomain` (fields.tsx:168-171): what "Website: …" adds for the typed text.
pub fn to_domain(text: &str) -> String {
    let mut t = text.trim().to_lowercase();
    // `^[a-z]+:\/\/`
    let scheme = t.bytes().take_while(u8::is_ascii_lowercase).count();
    if scheme > 0 && t[scheme..].starts_with("://") {
        t.drain(..scheme + 3);
    }
    if t.starts_with("www.") {
        t.drain(..4);
    }
    if let Some(i) = t.find(['/', '?', '#']) {
        t.truncate(i);
    }
    if t.contains('.') { t } else { format!("{}.com", t.split_whitespace().collect::<String>()) }
}

/// A token's text and icon (`label`, fields.tsx:231-245). App icons from the system are the host's;
/// this gives the fallback glyph.
pub fn item_label(item: &FocusItem, categories: &[FocusCategory]) -> (String, &'static Icon) {
    match item {
        FocusItem::Category { id } => match categories.iter().find(|c| &c.id == id) {
            Some(c) => (c.name.clone(), icons::category_icon(&c.icon)),
            None => ("Missing category".into(), icons::category_icon("star")),
        },
        FocusItem::App { name, .. } => (name.clone(), &icons::APP_WINDOW),
        FocusItem::Website { domain, .. } => (domain.clone(), &icons::GLOBE),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Categories,
    Apps,
    Website,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Section::Categories => "Categories",
            Section::Apps => "Apps",
            Section::Website => "Website",
        }
    }
}

/// One row of the picker's list.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub key: String,
    pub section: Section,
    pub label: String,
    pub item: FocusItem,
}

/// The picker's suggestions for `text` (fields.tsx:187-212): matching categories, then (once
/// something is typed) matching apps by score and a `Website: {domain}` row; items already added
/// are left out.
pub fn suggestions(text: &str, categories: &[FocusCategory], apps: &[AppChoice], items: &[FocusItem], allow_categories: bool) -> Vec<Suggestion> {
    let q = text.trim();
    let mut out = Vec::new();
    if allow_categories {
        for c in categories {
            if !q.is_empty() && score(q, &[c.name.as_str()]) <= 0.0 {
                continue;
            }
            out.push(Suggestion { key: format!("cat:{}", c.id), section: Section::Categories, label: c.name.clone(), item: FocusItem::category(&c.id) });
        }
    }
    if !q.is_empty() {
        let mut scored: Vec<(&AppChoice, f64)> = apps.iter().map(|a| (a, score(q, &[a.name.as_str(), a.exe.as_str()]))).filter(|x| x.1 > 0.0).collect();
        // Array.prototype.sort is stable, as is sort_by.
        scored.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut seen = std::collections::HashSet::new();
        for (a, _) in scored {
            let key = format!("app:{}", if a.exe.is_empty() { &a.name } else { &a.exe });
            if seen.contains(&key) || out.len() > 40 {
                continue;
            }
            seen.insert(key.clone());
            out.push(Suggestion { key, section: Section::Apps, label: a.name.clone(), item: FocusItem::app(&a.name, &a.exe) });
        }
        let domain = to_domain(q);
        out.push(Suggestion { key: format!("site:{domain}"), section: Section::Website, label: format!("Website: {domain}"), item: FocusItem::website(&domain, &[]) });
    }
    let taken: std::collections::HashSet<String> = items.iter().map(item_key).collect();
    out.retain(|s| !taken.contains(&s.key));
    out
}

/// The picker's placeholder (fields.tsx:271).
pub fn picker_placeholder(has_items: bool, allow_categories: bool) -> &'static str {
    match (has_items, allow_categories) {
        (true, _) => "",
        (false, true) => "Add apps, websites or categories\u{2026}",
        (false, false) => "Add apps or websites\u{2026}",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(item_key(&FocusItem::app("Slack", "slack")), "app:slack");
        assert_eq!(item_key(&FocusItem::app("Slack", "")), "app:Slack");
        assert_eq!(item_key(&FocusItem::website("x.com", &[])), "site:x.com");
        assert_eq!(item_key(&FocusItem::category("social")), "cat:social");
    }

    #[test]
    fn domains() {
        assert_eq!(to_domain("https://www.YouTube.com/watch?v=1"), "youtube.com");
        assert_eq!(to_domain("hacker news"), "hackernews.com");
        assert_eq!(to_domain("news.ycombinator.com"), "news.ycombinator.com");
        assert_eq!(to_domain("ftp://a.b#x"), "a.b");
    }

    #[test]
    fn suggestion_list() {
        let cats = focus_engine::builtin_categories();
        let apps = vec![AppChoice { name: "Slack".into(), exe: "slack".into() }, AppChoice { name: "Steam".into(), exe: "steam".into() }];
        let all = suggestions("", &cats, &apps, &[], true);
        assert_eq!(all.len(), cats.len());
        assert!(all.iter().all(|s| s.section == Section::Categories));

        let typed = suggestions("slack", &cats, &apps, &[], true);
        assert!(typed.iter().any(|s| s.key == "app:slack"));
        assert_eq!(typed.last().map(|s| s.label.as_str()), Some("Website: slack.com"));

        let taken = suggestions("slack", &cats, &apps, &[FocusItem::app("Slack", "slack")], false);
        assert!(!taken.iter().any(|s| s.key == "app:slack"));
        assert!(taken.iter().all(|s| s.section != Section::Categories));
    }
}
