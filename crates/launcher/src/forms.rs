//! State and logic of the Focus forms: Start / Edit Focus Session and the category form
//! (`FocusViews.tsx`, `fields.tsx`, `model.ts`).

use app_core::fuzzy::score;
use focus_engine::{FocusCategory, FocusItem, FocusLink, FocusSession, FocusSetup, FocusState, Mode, human_duration};
use rune::TextEdit;

use crate::data::AppChoice;

/// `DURATIONS` in `model.ts`.
pub const DURATIONS: [(&str, Option<i64>); 13] = [
    ("5 minutes", Some(5 * 60_000)),
    ("10 minutes", Some(10 * 60_000)),
    ("15 minutes", Some(15 * 60_000)),
    ("25 minutes", Some(25 * 60_000)),
    ("30 minutes", Some(30 * 60_000)),
    ("45 minutes", Some(45 * 60_000)),
    ("1 hour", Some(60 * 60_000)),
    ("1 hour 30 minutes", Some(90 * 60_000)),
    ("2 hours", Some(120 * 60_000)),
    ("3 hours", Some(180 * 60_000)),
    ("4 hours", Some(240 * 60_000)),
    ("8 hours", Some(480 * 60_000)),
    ("No Limit", None),
];

/// `BREAKS` in `model.ts`.
pub const BREAKS: [(&str, Option<i64>); 6] = [
    ("5 minutes", Some(5 * 60_000)),
    ("10 minutes", Some(10 * 60_000)),
    ("15 minutes", Some(15 * 60_000)),
    ("30 minutes", Some(30 * 60_000)),
    ("1 hour", Some(60 * 60_000)),
    ("Until I Resume", None),
];

/// `CATEGORY_ICONS` keys in `fields.tsx`, in the order of the Icon dropdown.
pub const ICON_CHOICES: [&str; 8] = ["users", "play", "message", "newspaper", "cart", "gamepad", "briefcase", "star"];

/// The setup the Start form falls back to (`DEFAULT_SETUP`).
pub(crate) const SPEEDRUN_LABEL: &str = "Todolist Speedrun";

pub fn default_setup() -> FocusSetup {
    FocusSetup { goal: String::new(), mode: Mode::Block, items: vec![FocusItem::category("social")], duration_ms: Some(25 * 60_000), link: None }
}

/// A dropdown option.
#[derive(Clone, Debug, PartialEq)]
pub struct Opt<T> {
    pub value: T,
    pub label: String,
}

/// The open/filter state of a `Dropdown`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropdownState {
    pub open: bool,
    pub text: TextEdit,
    pub sel: usize,
}

impl DropdownState {
    pub fn close(&mut self) {
        self.open = false;
        self.text = TextEdit::new("");
    }
}

/// `parseDuration` (`model.ts:41-122`): `20m`, `1h 30m`, `90 minutes`, `until 4:30pm`, `until 16:30`.
/// Returns a label and the milliseconds.
pub fn parse_duration(raw: &str, now: &LocalNow) -> Option<(String, i64)> {
    let text = raw.trim().to_lowercase();
    if text.is_empty() {
        return None;
    }
    if let Some(rest) = ["until", "till", "til", "to"].iter().find_map(|p| text.strip_prefix(p).filter(|r| r.starts_with(char::is_whitespace))) {
        return parse_until(rest.trim(), now);
    }
    let bytes: Vec<char> = text.chars().collect();
    let mut i = 0;
    let (mut total, mut matched) = (0.0f64, false);
    let mut leftover = String::new();
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == '.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let num: f64 = bytes[start..i].iter().collect::<String>().parse().ok()?;
            let mut j = i;
            while j < bytes.len() && bytes[j].is_whitespace() {
                j += 1;
            }
            let ustart = j;
            while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                j += 1;
            }
            let unit: String = bytes[ustart..j].iter().collect();
            // The regex ends with `\b`: a digit or letter right after the unit rejects it.
            let boundary = j >= bytes.len() || !(bytes[j].is_alphanumeric() || bytes[j] == '_');
            let ms = match unit.as_str() {
                _ if !boundary => None,
                "h" | "hr" | "hrs" | "hour" | "hours" => Some(3_600_000.0),
                "m" | "min" | "mins" | "minute" | "minutes" => Some(60_000.0),
                _ => None,
            };
            if let Some(ms) = ms {
                total += num * ms;
                matched = true;
                i = j;
                continue;
            }
            leftover.extend(&bytes[start..i]);
            continue;
        }
        leftover.push(bytes[i]);
        i += 1;
    }
    if !matched && !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) {
        total = text.parse::<f64>().ok()? * 60_000.0;
        matched = true;
        leftover.clear();
    }
    let junk: String = leftover.chars().filter(|c| !c.is_whitespace() && !matches!(c, ',' | 'a' | 'n' | 'd')).collect();
    if !matched || !junk.is_empty() || !(60_000.0..=86_400_000.0).contains(&total) {
        return None;
    }
    let ms = total.round() as i64;
    Some((human_duration(total as i64), ms))
}

/// The local clock a duration like `until 5pm` is read against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalNow {
    /// Minutes since local midnight.
    pub minute_of_day: i64,
    /// Seconds into the current minute.
    pub second: i64,
}

impl LocalNow {
    /// Good enough for the wall clock without a time zone database: UTC. The `app` crate should
    /// call `LauncherState::set_local_offset_minutes` with the real offset.
    pub fn from_epoch_ms(ms: i64, offset_min: i64) -> LocalNow {
        let secs = ms.div_euclid(1000) + offset_min * 60;
        let day = secs.rem_euclid(86_400);
        LocalNow { minute_of_day: day / 60, second: day % 60 }
    }

    fn ms_into_day(&self) -> i64 {
        (self.minute_of_day * 60 + self.second) * 1000
    }
}

fn parse_until(rest: &str, now: &LocalNow) -> Option<(String, i64)> {
    // `(\d{1,2})(?::(\d{2}))?\s*(am|pm)?`
    let chars: Vec<char> = rest.chars().collect();
    let mut i = 0;
    let digits = |i: &mut usize, max: usize| -> Option<(i64, usize)> {
        let start = *i;
        while *i < chars.len() && chars[*i].is_ascii_digit() && *i - start < max {
            *i += 1;
        }
        if *i == start {
            return None;
        }
        Some((chars[start..*i].iter().collect::<String>().parse().ok()?, *i - start))
    };
    let (mut h, _) = digits(&mut i, 2)?;
    let mut m = 0;
    if i < chars.len() && chars[i] == ':' {
        i += 1;
        let (mm, n) = digits(&mut i, 2)?;
        if n != 2 {
            return None;
        }
        m = mm;
    }
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    let suffix: String = chars[i..].iter().collect();
    let ampm = match suffix.as_str() {
        "" => None,
        "am" => Some(false),
        "pm" => Some(true),
        _ => return None,
    };
    if h > 23 || m > 59 || (ampm.is_some() && !(1..=12).contains(&h)) {
        return None;
    }
    match ampm {
        Some(true) if h < 12 => h += 12,
        Some(false) if h == 12 => h = 0,
        _ => {}
    }
    let now_ms = now.ms_into_day();
    let mut target = (h * 60 + m) * 60_000;
    // "until 4" at 3pm means 4pm when no am/pm is given.
    if ampm.is_none() && h < 12 && target <= now_ms {
        target += 12 * 3_600_000;
    }
    if target <= now_ms {
        target += 86_400_000;
    }
    let ms = target - now_ms;
    if !(60_000..=86_400_000).contains(&ms) {
        return None;
    }
    let (h12, suffix) = match (target / 3_600_000) % 24 {
        0 => (12, "AM"),
        x @ 1..=11 => (x, "AM"),
        12 => (12, "PM"),
        x => (x - 12, "PM"),
    };
    let minute = (target / 60_000) % 60;
    Some((format!("Until {h12}:{minute:02}\u{202f}{suffix}"), ms))
}

/// `toDomain` in `fields.tsx`.
pub fn to_domain(text: &str) -> String {
    let t = text.trim().to_lowercase();
    let t = match t.find("://") {
        Some(i) if t[..i].chars().all(|c| c.is_ascii_lowercase()) && i > 0 => t[i + 3..].to_string(),
        _ => t,
    };
    let t = t.strip_prefix("www.").map(str::to_string).unwrap_or(t);
    let t = match t.find(['/', '?', '#']) {
        Some(i) => t[..i].to_string(),
        None => t,
    };
    if t.contains('.') { t } else { format!("{}.com", t.split_whitespace().collect::<String>()) }
}

/// `itemKey` in `fields.tsx`.
pub fn item_key(it: &FocusItem) -> String {
    match it {
        FocusItem::App { name, exe } => format!("app:{}", if exe.is_empty() { name } else { exe }),
        FocusItem::Website { domain, .. } => format!("site:{domain}"),
        FocusItem::Category { id } => format!("cat:{id}"),
    }
}

/// One row of the token picker's list.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub key: String,
    pub section: &'static str,
    pub label: String,
    pub item: FocusItem,
    /// Index into the app choices, for the app icon.
    pub app: Option<usize>,
    /// Category icon name.
    pub icon: Option<String>,
}

/// The token picker's input and list state (`ItemPicker`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickerState {
    pub text: TextEdit,
    pub open: bool,
    pub sel: usize,
}

/// `suggestions` in `ItemPicker`.
pub fn suggestions(text: &str, items: &[FocusItem], categories: &[FocusCategory], apps: &[AppChoice], allow_categories: bool) -> Vec<Suggestion> {
    let q = text.trim();
    let taken: Vec<String> = items.iter().map(item_key).collect();
    let mut out = Vec::new();
    if allow_categories {
        for c in categories {
            if !q.is_empty() && score(q, &[c.name.as_str()]) <= 0.0 {
                continue;
            }
            out.push(Suggestion {
                key: format!("cat:{}", c.id),
                section: "Categories",
                label: c.name.clone(),
                item: FocusItem::category(&c.id),
                app: None,
                icon: Some(c.icon.clone()),
            });
        }
    }
    if !q.is_empty() {
        let mut seen: Vec<String> = Vec::new();
        let mut ranked: Vec<(usize, f64)> = apps.iter().enumerate().map(|(i, a)| (i, score(q, &[a.name.as_str(), a.exe.as_str()]))).filter(|x| x.1 > 0.0).collect();
        ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        for (i, _) in ranked {
            let a = &apps[i];
            let k = format!("app:{}", if a.exe.is_empty() { &a.name } else { &a.exe });
            if seen.contains(&k) || out.len() > 40 {
                continue;
            }
            seen.push(k.clone());
            out.push(Suggestion { key: k, section: "Apps", label: a.name.clone(), item: FocusItem::app(&a.name, &a.exe), app: Some(i), icon: None });
        }
        let domain = to_domain(q);
        out.push(Suggestion { key: format!("site:{domain}"), section: "Website", label: format!("Website: {domain}"), item: FocusItem::website(&domain, &[]), app: None, icon: None });
    }
    out.retain(|s| !taken.contains(&s.key));
    out
}

/// The Start / Edit Focus Session form (`FocusFormView`).
#[derive(Clone, Debug, PartialEq)]
pub struct FocusForm {
    /// Set once the form was seeded from the focus state.
    pub ready: bool,
    pub edit: bool,
    pub goal: TextEdit,
    pub duration_ms: Option<i64>,
    /// A duration typed into the dropdown that is not one of `DURATIONS`.
    pub custom_duration: Option<(String, Option<i64>)>,
    pub mode: Mode,
    pub speedrun: bool,
    pub items: Vec<FocusItem>,
    pub link: Option<FocusLink>,
    pub duration_dd: DropdownState,
    pub mode_dd: DropdownState,
    pub picker: PickerState,
    /// The focused field, kept up to date by focus-change handlers.
    pub focused: Option<FormField>,
    /// `You've focused for ... so far` minutes (edit only).
    pub session_minutes: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormField {
    Goal,
    Duration,
    Mode,
    Picker,
    Name,
    Icon,
}

impl Default for FocusForm {
    fn default() -> Self {
        FocusForm {
            ready: false,
            edit: false,
            goal: TextEdit::new(""),
            duration_ms: None,
            custom_duration: None,
            mode: Mode::Block,
            speedrun: false,
            items: Vec::new(),
            link: None,
            duration_dd: DropdownState::default(),
            mode_dd: DropdownState::default(),
            picker: PickerState::default(),
            focused: None,
            session_minutes: 0,
        }
    }
}

impl Default for CategoryForm {
    fn default() -> Self {
        CategoryForm {
            ready: false,
            source: None,
            duplicate: false,
            name: TextEdit::new(""),
            icon: "star".to_string(),
            items: Vec::new(),
            icon_dd: DropdownState::default(),
            picker: PickerState::default(),
            focused: None,
        }
    }
}

impl FocusForm {
    /// The `useEffect` that seeds the form once the focus state is known.
    pub fn new(edit: bool, state: &FocusState, goal: Option<&str>, link: Option<FocusLink>) -> FocusForm {
        let session: Option<&FocusSession> = if edit { state.session.as_ref() } else { None };
        let setup = match session {
            Some(s) => FocusSetup { goal: s.goal.clone(), mode: s.mode, items: s.items.clone(), duration_ms: s.duration_ms, link: s.link.clone() },
            None => state.last_setup.clone().unwrap_or_else(default_setup),
        };
        let goal_text = goal.map(str::to_string).unwrap_or_else(|| setup.goal.clone());
        let link = link.or_else(|| session.and_then(|s| s.link.clone()));
        let custom_duration = match setup.duration_ms {
            Some(ms) if !DURATIONS.iter().any(|d| d.1 == Some(ms)) => Some((human_duration(ms), Some(ms))),
            _ => None,
        };
        let mut goal_edit = TextEdit::new(goal_text);
        goal_edit.focused = true;
        goal_edit.set_caret(0);
        FocusForm {
            ready: true,
            edit,
            goal: goal_edit,
            duration_ms: setup.duration_ms,
            custom_duration,
            mode: setup.mode,
            speedrun: false,
            items: setup.items,
            link,
            duration_dd: DropdownState::default(),
            mode_dd: DropdownState::default(),
            picker: PickerState::default(),
            focused: Some(FormField::Goal),
            session_minutes: session.map_or(0, |s| (s.accumulated_ms + 59_999) / 60_000),
        }
    }

    /// The `FocusSetup` the form submits.
    pub fn setup(&self) -> FocusSetup {
        FocusSetup { goal: self.goal.text.clone(), mode: self.mode, items: self.items.clone(), duration_ms: self.duration_ms, link: self.link.clone() }
    }

    /// `durationOptions`: the custom one first, then `DURATIONS`.
    pub fn duration_options(&self) -> Vec<Opt<Option<i64>>> {
        let mut v: Vec<Opt<Option<i64>>> = Vec::new();
        if let Some((l, ms)) = &self.custom_duration {
            v.push(Opt { value: *ms, label: l.clone() });
        }
        v.extend(DURATIONS.iter().map(|(l, ms)| Opt { value: *ms, label: (*l).to_string() }));
        v
    }
}

/// `filtered` in `Dropdown`: options matching the text, with a typed custom option first.
pub fn filter_options<T: Clone + PartialEq>(options: &[Opt<T>], text: &str, custom: Option<Opt<T>>) -> Vec<Opt<T>> {
    let q = text.trim();
    let list: Vec<Opt<T>> = if q.is_empty() { options.to_vec() } else { options.iter().filter(|o| score(q, &[o.label.as_str()]) > 0.0).cloned().collect() };
    match custom {
        Some(extra) if !q.is_empty() && !list.iter().any(|o| o.label == extra.label) => {
            let mut v = vec![extra];
            v.extend(list);
            v
        }
        _ => list,
    }
}

/// The category form (`FocusCategoryFormView`).
#[derive(Clone, Debug, PartialEq)]
pub struct CategoryForm {
    pub ready: bool,
    pub source: Option<FocusCategory>,
    pub duplicate: bool,
    pub name: TextEdit,
    pub icon: String,
    pub items: Vec<FocusItem>,
    pub icon_dd: DropdownState,
    pub picker: PickerState,
    pub focused: Option<FormField>,
}

impl CategoryForm {
    pub fn new(source: Option<&FocusCategory>, duplicate: bool) -> CategoryForm {
        let name = match source {
            Some(c) if duplicate => format!("{} Copy", c.name),
            Some(c) => c.name.clone(),
            None => String::new(),
        };
        let mut name_edit = TextEdit::new(name);
        name_edit.focused = true;
        CategoryForm {
            ready: true,
            source: source.cloned(),
            duplicate,
            name: name_edit,
            icon: source.map_or_else(|| "star".to_string(), |c| c.icon.clone()),
            items: source.map(|c| c.items.clone()).unwrap_or_default(),
            icon_dd: DropdownState::default(),
            picker: PickerState::default(),
            focused: Some(FormField::Name),
        }
    }

    /// Editing in place (not a duplicate).
    pub fn is_update(&self) -> bool {
        self.source.is_some() && !self.duplicate
    }
}

/// Title case label of an icon key (`k[0].toUpperCase() + k.slice(1)`).
pub fn icon_label(key: &str) -> String {
    let mut c = key.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(h: i64, m: i64) -> LocalNow {
        LocalNow { minute_of_day: h * 60 + m, second: 0 }
    }

    #[test]
    fn durations_parse_like_model_ts() {
        let now = at(15, 0);
        assert_eq!(parse_duration("20m", &now), Some(("20 minutes".into(), 1_200_000)));
        assert_eq!(parse_duration("1h 30m", &now), Some(("1 hour 30 min".into(), 5_400_000)));
        assert_eq!(parse_duration("90 minutes", &now), Some(("1 hour 30 min".into(), 5_400_000)));
        assert_eq!(parse_duration("45", &now), Some(("45 minutes".into(), 2_700_000)));
        assert_eq!(parse_duration("1.5 hours", &now), Some(("1 hour 30 min".into(), 5_400_000)));
        assert_eq!(parse_duration("banana", &now), None);
        assert_eq!(parse_duration("0m", &now), None);
        assert_eq!(parse_duration("25 hours", &now), None);
        assert_eq!(parse_duration("", &now), None);
    }

    #[test]
    fn until_picks_the_next_occurrence() {
        let (label, ms) = parse_duration("until 5pm", &at(15, 0)).expect("until 5pm");
        assert_eq!(ms, 2 * 3_600_000);
        assert!(label.starts_with("Until 5:00"), "{label}");
        // "until 4" at 3pm means 4pm
        assert_eq!(parse_duration("until 4", &at(15, 0)).map(|x| x.1), Some(3_600_000));
        // 24 hour clock
        assert_eq!(parse_duration("until 16:30", &at(15, 0)).map(|x| x.1), Some(90 * 60_000));
        // a time that already passed rolls to tomorrow
        assert_eq!(parse_duration("until 2pm", &at(15, 0)).map(|x| x.1), Some(23 * 3_600_000));
        // more than 24 h or under a minute is refused
        assert_eq!(parse_duration("until 15:00", &at(15, 0)).map(|x| x.1), Some(24 * 3_600_000));
        assert_eq!(parse_duration("until 13pm", &at(15, 0)), None);
    }

    #[test]
    fn website_domains() {
        assert_eq!(to_domain("https://www.Example.com/a?b"), "example.com");
        assert_eq!(to_domain("youtube"), "youtube.com");
        assert_eq!(to_domain("news.ycombinator.com"), "news.ycombinator.com");
    }

    #[test]
    fn suggestions_hide_chosen_items_and_add_a_website_row() {
        let cats = focus_engine::builtin_categories().to_vec();
        let all = suggestions("", &[FocusItem::category("social")], &cats, &[], true);
        assert!(all.iter().all(|s| s.key != "cat:social"));
        assert_eq!(all.len(), cats.len() - 1);
        let typed = suggestions("hn.example", &[], &cats, &[], true);
        assert_eq!(typed.last().map(|s| s.label.as_str()), Some("Website: hn.example"));
    }
}
