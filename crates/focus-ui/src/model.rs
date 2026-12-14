//! `src/focus/model.ts`: duration and break lists, natural-language durations, and the Focus Bar's
//! text rules (FocusBar.tsx:48-74). `clock`, `elapsedMs`, `remainingMs` and `humanDuration` live in
//! `focus_engine` (`clock`, `elapsed`, `remaining_ms`, `human_duration`).

use focus_engine::{FocusSession, Status, clock, elapsed, human_duration, remaining_ms, task_elapsed};

const DAY: i64 = 86_400_000;

/// One choice in the duration or break dropdown; `ms: None` is "No Limit" / "Until I Resume".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DurationOption {
    pub label: String,
    pub ms: Option<i64>,
}

const fn m(n: i64) -> Option<i64> {
    Some(n * 60_000)
}

/// `DURATIONS` (model.ts:50-64).
pub const DURATIONS: [(&str, Option<i64>); 13] = [
    ("5 minutes", m(5)),
    ("10 minutes", m(10)),
    ("15 minutes", m(15)),
    ("25 minutes", m(25)),
    ("30 minutes", m(30)),
    ("45 minutes", m(45)),
    ("1 hour", m(60)),
    ("1 hour 30 minutes", m(90)),
    ("2 hours", m(120)),
    ("3 hours", m(180)),
    ("4 hours", m(240)),
    ("8 hours", m(480)),
    ("No Limit", None),
];

/// `BREAKS` (model.ts:66-73): the Take a Break list.
pub const BREAKS: [(&str, Option<i64>); 6] = [
    ("5 minutes", m(5)),
    ("10 minutes", m(10)),
    ("15 minutes", m(15)),
    ("30 minutes", m(30)),
    ("1 hour", m(60)),
    ("Until I Resume", None),
];

/// The local wall clock `parse_duration` reads "until 4:30pm" against: epoch ms plus the local
/// offset from UTC in minutes (east positive, e.g. +60 for CET).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalNow {
    pub epoch_ms: i64,
    pub utc_offset_min: i32,
}

/// `parseDuration` (model.ts:81-122): "20m", "1h 30m", "90 minutes", "until 4:30pm",
/// "until 16:30". `None` if the text isn't a duration of 1 minute to 1 day.
///
/// Difference: JS `Date.setHours` follows DST changes during the day; this uses one fixed offset.
pub fn parse_duration(raw: &str, now: LocalNow) -> Option<DurationOption> {
    let text = raw.trim().to_lowercase();
    if text.is_empty() {
        return None;
    }
    if let Some(u) = parse_until(&text) {
        return until(u, now);
    }

    let mut total = 0.0f64;
    let mut matched = false;
    let mut rest = text.clone();
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        if let Some((end, n, hours)) = amount_at(&text, &chars, i) {
            matched = true;
            total += if hours { n * 3_600_000.0 } else { n * 60_000.0 };
            let piece = &text[chars[i].0..end];
            if let Some(at) = rest.find(piece) {
                rest.replace_range(at..at + piece.len(), "");
            }
            i = chars.iter().position(|&(b, _)| b >= end).unwrap_or(chars.len());
        } else {
            i += 1;
        }
    }
    if !matched && text.chars().all(|c| c.is_ascii_digit()) {
        total = text.parse::<f64>().ok()? * 60_000.0;
        matched = true;
        rest.clear();
    }
    // `rest.replace(/[\s,and]+/g, '')`: whitespace, commas and the letters a, n, d.
    if !matched || rest.chars().any(|c| !(c.is_whitespace() || matches!(c, ',' | 'a' | 'n' | 'd'))) {
        return None;
    }
    if total < 60_000.0 || total > DAY as f64 {
        return None;
    }
    let ms = (total + 0.5).floor() as i64;
    Some(DurationOption { label: human_duration(total.round() as i64), ms: Some(ms) })
}

/// One `(\d+(?:\.\d+)?)\s*(h|hr|hrs|hour|hours|m|min|mins|minute|minutes)\b` match starting at
/// `chars[i]`: (end byte, number, is hours).
fn amount_at(text: &str, chars: &[(usize, char)], i: usize) -> Option<(usize, f64, bool)> {
    let mut j = i;
    let digits = |j: &mut usize| {
        let s = *j;
        while *j < chars.len() && chars[*j].1.is_ascii_digit() {
            *j += 1;
        }
        *j > s
    };
    if !digits(&mut j) {
        return None;
    }
    if j + 1 < chars.len() && chars[j].1 == '.' && chars[j + 1].1.is_ascii_digit() {
        j += 1;
        digits(&mut j);
    }
    let byte = |k: usize| chars.get(k).map_or(text.len(), |c| c.0);
    let number: f64 = text[chars[i].0..byte(j)].parse().ok()?;
    while j < chars.len() && chars[j].1.is_whitespace() {
        j += 1;
    }
    // The unit is followed by `\b`, so the whole word that starts here must be a unit.
    let start = j;
    while j < chars.len() && (chars[j].1.is_ascii_alphanumeric() || chars[j].1 == '_') {
        j += 1;
    }
    let word = &text[byte(start)..byte(j)];
    let hours = match word {
        "h" | "hr" | "hrs" | "hour" | "hours" => true,
        "m" | "min" | "mins" | "minute" | "minutes" => false,
        _ => return None,
    };
    Some((byte(j), number, hours))
}

struct Until {
    h: u32,
    m: u32,
    ampm: Option<bool>,
}

/// `^(?:until|till|til|to)\s+(\d{1,2})(?::(\d{2}))?\s*(am|pm)?$`
fn parse_until(text: &str) -> Option<Until> {
    let rest = ["until", "till", "til", "to"].iter().find_map(|w| text.strip_prefix(w))?;
    let trimmed = rest.trim_start();
    if trimmed.len() == rest.len() {
        return None;
    }
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 2 {
        return None;
    }
    let mut tail = &trimmed[digits.len()..];
    let mut minutes = 0;
    if let Some(after) = tail.strip_prefix(':') {
        let mm: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if mm.len() != 2 {
            return None;
        }
        minutes = mm.parse().ok()?;
        tail = &after[2..];
    }
    let tail = tail.trim_start();
    let ampm = match tail {
        "" => None,
        "am" => Some(false),
        "pm" => Some(true),
        _ => return None,
    };
    Some(Until { h: digits.parse().ok()?, m: minutes, ampm })
}

fn until(u: Until, now: LocalNow) -> Option<DurationOption> {
    let Until { mut h, m, ampm } = u;
    if h > 23 || m > 59 || (ampm.is_some() && !(1..=12).contains(&h)) {
        return None;
    }
    if ampm == Some(true) && h < 12 {
        h += 12;
    }
    if ampm == Some(false) && h == 12 {
        h = 0;
    }
    let off = i64::from(now.utc_offset_min) * 60_000;
    let local = now.epoch_ms + off;
    let midnight = local.div_euclid(DAY) * DAY - off;
    let mut target = midnight + i64::from(h) * 3_600_000 + i64::from(m) * 60_000;
    // "until 4" at 3pm means 4pm when no am/pm is given.
    if ampm.is_none() && h < 12 && target <= now.epoch_ms {
        target += 12 * 3_600_000;
    }
    if target <= now.epoch_ms {
        target += DAY;
    }
    let ms = target - now.epoch_ms;
    if !(60_000..=DAY).contains(&ms) {
        return None;
    }
    Some(DurationOption { label: format!("Until {}", local_time_label(target + off)), ms: Some(ms) })
}

/// `toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })` in en-US: `4:30 PM`.
fn local_time_label(local_ms: i64) -> String {
    let mins = local_ms.rem_euclid(DAY) / 60_000;
    let (h, m) = (mins / 60, mins % 60);
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    format!("{h12}:{m:02}\u{202f}{}", if h < 12 { "AM" } else { "PM" })
}

// ------------------------------------------------------------------ Focus Bar text (FocusBar.tsx:48-74)

/// Which `--fill` the bar uses (focus.css:246-260).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarFill {
    Running,
    Paused,
    Completed,
    /// A toast or error is showing (`.alert`).
    Alert,
}

/// `progress` (FocusBar.tsx:51): completed 1, a limit `elapsed / duration` capped at 1, else 0.
pub fn progress(s: &FocusSession, now: i64) -> f32 {
    if s.status == Status::Completed {
        return 1.0;
    }
    match s.duration_ms.filter(|&d| d != 0) {
        Some(d) => (elapsed(s, now) as f64 / d as f64).min(1.0) as f32,
        None => 0.0,
    }
}

/// The timer pill (FocusBar.tsx:54-61).
pub fn timer_text(s: &FocusSession, now: i64) -> String {
    if s.speedrun.is_some() {
        return focus_engine::fmt(task_elapsed(s, now));
    }
    let break_left = (s.status == Status::Paused).then_some(s.paused_until).flatten().filter(|&p| p != 0).map(|p| (p - now).max(0));
    match (s.status, break_left, remaining_ms(s, now)) {
        (Status::Completed, _, _) => clock(elapsed(s, now)),
        (Status::Paused, Some(left), _) => clock(left),
        (_, _, Some(r)) => clock(r),
        _ => clock(elapsed(s, now)),
    }
}

/// The speedrun counter occupies the same pill as the regular session clock.
pub fn bar_counter(s: &FocusSession, now: i64) -> String {
    match &s.speedrun {
        Some(_) if s.status == Status::Completed => "Done".into(),
        Some(run) => run.counter(),
        None => timer_text(s, now),
    }
}

/// The title (FocusBar.tsx:63): the error, else the toast, else the state.
pub fn title_text(s: &FocusSession, error: Option<&str>, toast: Option<&str>) -> String {
    if let Some(t) = error.or(toast) {
        return t.to_owned();
    }
    let title = s.speedrun.as_ref().map_or(s.goal.as_str(), focus_engine::Speedrun::list_title);
    match s.status {
        Status::Completed => "Session complete".to_owned(),
        Status::Paused => format!("{title} \u{b7} Paused"),
        Status::Running => title.to_owned(),
    }
}

/// An item of the bar's More menu (FocusBar.tsx:65-74).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    EditSession,
    TakeABreak,
    RestartSession,
    MoveToTaskbar,
    CancelSession,
    /// A completed session's only item; cancels it.
    Done,
}

impl MenuItem {
    pub fn label(self) -> &'static str {
        match self {
            MenuItem::EditSession => "Edit Session\u{2026}",
            MenuItem::TakeABreak => "Take a Break\u{2026}",
            MenuItem::RestartSession => "Restart Session",
            MenuItem::MoveToTaskbar => "Move to Taskbar",
            MenuItem::CancelSession => "Cancel Session",
            MenuItem::Done => "Done",
        }
    }

    pub fn destructive(self) -> bool {
        self == MenuItem::CancelSession
    }

    /// Element key in the bar's view.
    pub fn key(self) -> &'static str {
        match self {
            MenuItem::EditSession => "fbar-menu-edit",
            MenuItem::TakeABreak => "fbar-menu-break",
            MenuItem::RestartSession => "fbar-menu-restart",
            MenuItem::MoveToTaskbar => "fbar-menu-taskbar",
            MenuItem::CancelSession => "fbar-menu-cancel",
            MenuItem::Done => "fbar-menu-done",
        }
    }

    pub fn action(self) -> crate::FocusUiAction {
        use crate::FocusUiAction as A;
        match self {
            MenuItem::EditSession => A::OpenEdit,
            MenuItem::TakeABreak => A::OpenPause,
            MenuItem::RestartSession => A::Restart,
            MenuItem::MoveToTaskbar => A::SetTaskbar(true),
            MenuItem::CancelSession | MenuItem::Done => A::Cancel,
        }
    }
}

/// The menu for this session.
pub fn menu_items(s: &FocusSession) -> Vec<MenuItem> {
    match s.status {
        Status::Completed => vec![MenuItem::Done],
        _ if s.speedrun.is_some() => vec![MenuItem::MoveToTaskbar, MenuItem::CancelSession],
        status => {
            let mut v = vec![MenuItem::EditSession];
            if status == Status::Running {
                v.push(MenuItem::TakeABreak);
            }
            v.extend([MenuItem::RestartSession, MenuItem::MoveToTaskbar, MenuItem::CancelSession]);
            v
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2025-01-15 15:00 local, UTC+1.
    const NOW: LocalNow = LocalNow { epoch_ms: 1_736_949_600_000, utc_offset_min: 60 };

    fn ms(s: &str) -> Option<i64> {
        parse_duration(s, NOW).and_then(|d| d.ms)
    }

    #[test]
    fn durations() {
        assert_eq!(ms("20m"), Some(20 * 60_000));
        assert_eq!(ms("1h 30m"), Some(90 * 60_000));
        assert_eq!(ms("1h and 30m"), Some(90 * 60_000));
        assert_eq!(ms("1.5 hours"), Some(90 * 60_000));
        assert_eq!(ms("90 minutes"), Some(90 * 60_000));
        assert_eq!(ms("45"), Some(45 * 60_000));
        assert_eq!(ms("  2HRS "), Some(120 * 60_000));
        assert_eq!(ms("0m"), None);
        assert_eq!(ms("25 h"), None);
        assert_eq!(ms("5 mx"), None);
        assert_eq!(ms("soon"), None);
        assert_eq!(ms("5m later"), None);
        assert_eq!(parse_duration("90m", NOW).map(|d| d.label), Some("1 hour 30 min".into()));
    }

    #[test]
    fn until_times() {
        let local = |h: i64, m: i64| -> i64 {
            let midnight = (NOW.epoch_ms + 3_600_000).div_euclid(DAY) * DAY - 3_600_000;
            midnight + h * 3_600_000 + m * 60_000 - NOW.epoch_ms
        };
        assert_eq!(ms("until 4:30pm"), Some(local(16, 30)));
        assert_eq!(ms("until 16:30"), Some(local(16, 30)));
        // "until 4" at 3 pm is 4 pm.
        assert_eq!(ms("until 4"), Some(local(16, 0)));
        // 9 am is tomorrow.
        assert_eq!(ms("till 9am"), Some(local(9, 0) + DAY));
        assert_eq!(ms("until 13pm"), None);
        assert_eq!(ms("until 25"), None);
        assert_eq!(parse_duration("to 4:30 pm", NOW).map(|d| d.label), Some("Until 4:30\u{202f}PM".into()));
    }

    #[test]
    fn lists() {
        assert_eq!(DURATIONS[3], ("25 minutes", Some(1_500_000)));
        assert_eq!(BREAKS[5], ("Until I Resume", None));
    }
}
