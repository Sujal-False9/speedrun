//! Port of `src/lib/format.ts`.

use crate::{clock, is_js_space, js_round, js_trim};

/// `timeAgo(at)` with the current time. `at` is milliseconds since the epoch (`Date.now()`).
pub fn time_ago(at: i64) -> String {
    time_ago_at(at, clock::now_ms())
}

/// `timeAgo(at)` with an explicit `now`, for tests and for rendering a list against one clock reading.
pub fn time_ago_at(at: i64, now: i64) -> String {
    let s = js_round((now - at) as f64 / 1000.0).max(0.0);
    if s < 45.0 {
        return "Just now".into();
    }
    let m = js_round(s / 60.0);
    if m < 60.0 {
        return format!("{m}m ago");
    }
    let h = js_round(m / 60.0);
    if h < 24.0 {
        return format!("{h}h ago");
    }
    let d = js_round(h / 24.0);
    if d < 7.0 {
        return format!("{d}d ago");
    }
    format!("{}w ago", js_round(d / 7.0))
}

/// `oneLine(text, max)`: collapses whitespace runs to one space, trims, and cuts to `max` UTF-16 units
/// (the unit JS `String.length` counts) with a trailing `…`. Default `max` in the TS is 60, see
/// [`one_line_default`]. A cut that would split a surrogate pair drops the whole character instead
/// (a Rust `String` cannot hold a lone surrogate).
pub fn one_line(text: &str, max: usize) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if is_js_space(c) {
            if !in_space {
                collapsed.push(' ');
            }
            in_space = true;
        } else {
            collapsed.push(c);
            in_space = false;
        }
    }
    let t = js_trim(&collapsed);
    if t.encode_utf16().count() <= max {
        return t.to_string();
    }
    let keep = max.saturating_sub(1);
    let mut units = 0;
    let mut out = String::new();
    for c in t.chars() {
        units += c.len_utf16();
        if units > keep {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}

/// `oneLine(text)` with the default `max = 60`.
pub fn one_line_default(text: &str) -> String {
    one_line(text, 60)
}

/// `uid()`: 8 random base-36 characters (`Math.random().toString(36).slice(2, 10)`).
/// Not cryptographic.
pub fn uid() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut h = RandomState::new().build_hasher();
    h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    h.write_i64(clock::now_ms());
    let mut n = h.finish();
    let mut out = String::with_capacity(8);
    for _ in 0..8 {
        out.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
    }
    out
}

/// `countWords(text)`.
pub fn count_words(text: &str) -> usize {
    js_trim(text).split(is_js_space).filter(|w| !w.is_empty()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_700_000_000_000;

    fn ago(secs: f64) -> String {
        time_ago_at(NOW - (secs * 1000.0) as i64, NOW)
    }

    #[test]
    fn time_ago_buckets() {
        assert_eq!(ago(0.0), "Just now");
        assert_eq!(ago(44.0), "Just now");
        assert_eq!(ago(44.4), "Just now");
        assert_eq!(ago(45.0), "1m ago"); // 45s rounds to 1 minute
        assert_eq!(ago(89.0), "1m ago");
        assert_eq!(ago(90.0), "2m ago"); // 1.5 rounds up like Math.round
        assert_eq!(ago(59.0 * 60.0), "59m ago");
        assert_eq!(ago(59.0 * 60.0 + 29.0), "59m ago");
        assert_eq!(ago(59.0 * 60.0 + 30.0), "1h ago"); // 59.5 min rounds to 60 -> hours
        assert_eq!(ago(3600.0), "1h ago");
        assert_eq!(ago(5.0 * 3600.0), "5h ago");
        assert_eq!(ago(23.0 * 3600.0), "23h ago");
        assert_eq!(ago(24.0 * 3600.0), "1d ago");
        assert_eq!(ago(3.0 * 86400.0), "3d ago");
        assert_eq!(ago(6.0 * 86400.0), "6d ago");
        assert_eq!(ago(7.0 * 86400.0), "1w ago");
        assert_eq!(ago(15.0 * 86400.0), "2w ago");
        assert_eq!(ago(365.0 * 86400.0), "52w ago");
    }

    #[test]
    fn time_ago_future_is_just_now() {
        assert_eq!(time_ago_at(NOW + 60_000, NOW), "Just now");
    }

    #[test]
    fn time_ago_uses_the_clock() {
        assert_eq!(time_ago(clock::now_ms()), "Just now");
    }

    #[test]
    fn one_line_collapses_and_trims() {
        assert_eq!(one_line("  hello \n\n  world\t!  ", 60), "hello world !");
        assert_eq!(one_line("", 60), "");
        assert_eq!(one_line(" \n ", 60), "");
        assert_eq!(one_line_default("a\r\nb"), "a b");
    }

    #[test]
    fn one_line_truncates_with_ellipsis() {
        let long = "x".repeat(100);
        let out = one_line(&long, 60);
        assert_eq!(out.chars().count(), 60);
        assert!(out.ends_with('…'));
        assert_eq!(&out[..59], "x".repeat(59));
        // exactly max is kept
        assert_eq!(one_line(&"y".repeat(60), 60), "y".repeat(60));
        assert_eq!(one_line("abcdef", 5), "abcd…");
        assert_eq!(one_line("abcde", 5), "abcde");
    }

    #[test]
    fn one_line_counts_utf16_units() {
        // 😀 is 2 UTF-16 units. 31 of them = 62 units > 60.
        let s = "😀".repeat(31);
        let out = one_line(&s, 60);
        // keeps 59 units = 29 whole emoji (58 units); the half pair is dropped
        assert_eq!(out, format!("{}…", "😀".repeat(29)));
        // 30 of them = 60 units, untouched
        assert_eq!(one_line(&"😀".repeat(30), 60), "😀".repeat(30));
    }

    #[test]
    fn uid_is_8_base36_chars_and_varies() {
        let a = uid();
        let b = uid();
        assert_eq!(a.len(), 8);
        assert!(a.chars().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()));
        assert_ne!(a, b);
    }

    #[test]
    fn count_words_cases() {
        assert_eq!(count_words(""), 0);
        assert_eq!(count_words("   "), 0);
        assert_eq!(count_words("one"), 1);
        assert_eq!(count_words("  one   two\nthree\t"), 3);
        assert_eq!(count_words("a\u{a0}b"), 2);
    }
}
