//! Clock helpers for the Focus Bar, tray and notifications.

use crate::types::{FocusSession, Status};

/// Focused time so far (focus.cjs:199, model.ts:28).
pub fn elapsed(s: &FocusSession, now: i64) -> i64 {
    s.accumulated_ms + s.running_since.map_or(0, |since| now - since)
}

/// Active time on the current Speedrun task, or the whole session for regular Focus.
pub fn task_elapsed(s: &FocusSession, now: i64) -> i64 {
    let task_start = s.speedrun.as_ref().and_then(|run| run.task_started_at_elapsed_ms).unwrap_or_default();
    elapsed(s, now).saturating_sub(task_start).max(0)
}

/// Time left, unclamped, as the main process uses it for auto-complete (focus.cjs:200).
/// `None` for "No Limit" (a null or 0 duration).
pub fn remaining(s: &FocusSession, now: i64) -> Option<i64> {
    s.duration_ms.filter(|&d| d != 0).map(|d| d - elapsed(s, now))
}

/// Time left clamped at 0, as the renderer shows it (`remainingMs`, model.ts:29).
pub fn remaining_ms(s: &FocusSession, now: i64) -> Option<i64> {
    remaining(s, now).map(|r| r.max(0))
}

fn hms(total: i64) -> String {
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h != 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

/// The main process's `fmt` (focus.cjs:202-208): seconds rounded to nearest. Used in the
/// completion notification and the tray.
pub fn fmt(ms: i64) -> String {
    // Math.max(0, Math.round(ms / 1000)); JS rounds .5 up.
    hms(if ms <= 0 { 0 } else { (ms + 500) / 1000 })
}

/// The renderer's `clock` (model.ts:31-38): seconds rounded up, so 24:59.2 shows 25:00.
/// Used on the Focus Bar.
pub fn clock(ms: i64) -> String {
    hms(if ms <= 0 { 0 } else { (ms + 999) / 1000 })
}

/// `humanDuration` (model.ts:40-46): "25 minutes", "1 hour 30 min".
pub fn human_duration(ms: i64) -> String {
    let m = js_round(ms as f64 / 60_000.0);
    if m < 60 {
        return format!("{m} minute{}", if m == 1 { "" } else { "s" });
    }
    let (h, rest) = (m / 60, m % 60);
    let tail = if rest != 0 { format!(" {rest} min") } else { String::new() };
    format!("{h} hour{}{tail}", if h == 1 { "" } else { "s" })
}

fn js_round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

/// The tray tooltip (`trayTooltip`, focus.cjs:661-666).
pub fn tray_tooltip(s: Option<&FocusSession>, now: i64) -> Option<String> {
    let s = s?;
    match s.status {
        Status::Completed => None,
        Status::Paused => Some(format!("Focus paused \u{b7} {}", s.goal)),
        Status::Running => Some(match remaining(s, now) {
            Some(r) => format!("{} \u{b7} {} left", s.goal, fmt(r)),
            None => format!("{} \u{b7} {} focused", s.goal, fmt(task_elapsed(s, now))),
        }),
    }
}

/// The disabled first line of the tray's Focus section (`trayItems`, focus.cjs:648-650).
pub fn tray_label(s: &FocusSession, now: i64) -> String {
    match s.status {
        Status::Paused => format!("\u{23f8} {} \u{b7} Paused", s.goal),
        Status::Completed => format!("\u{2713} {}", s.goal),
        Status::Running => match remaining(s, now) {
            Some(r) => format!("{} \u{b7} {} left", s.goal, fmt(r)),
            None => format!("{} \u{b7} {}", s.goal, fmt(task_elapsed(s, now))),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks() {
        assert_eq!(fmt(0), "00:00");
        assert_eq!(fmt(-5_000), "00:00");
        assert_eq!(fmt(1_499), "00:01");
        assert_eq!(fmt(1_500), "00:02");
        assert_eq!(fmt(311_407), "05:11");
        assert_eq!(fmt(3_600_000 + 61_000), "1:01:01");
        assert_eq!(clock(1_001), "00:02");
        assert_eq!(clock(1_500_000 - 800), "25:00");
        assert_eq!(clock(-1), "00:00");
    }

    #[test]
    fn human() {
        assert_eq!(human_duration(60_000), "1 minute");
        assert_eq!(human_duration(25 * 60_000), "25 minutes");
        assert_eq!(human_duration(60 * 60_000), "1 hour");
        assert_eq!(human_duration(90 * 60_000), "1 hour 30 min");
        assert_eq!(human_duration(120 * 60_000), "2 hours");
    }
}
