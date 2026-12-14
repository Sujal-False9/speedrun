//! The dock bar clock (Dock.tsx:187-190). Electron formats with the system locale
//! (`toLocaleTimeString([], {hour: 'numeric', minute: '2-digit'})` and
//! `toLocaleDateString([], {weekday: 'short', day: 'numeric', month: 'short'})`); the reference
//! machine renders `9:41 AM` and `Mon, 12 May`, which is the pattern used here. Locale-aware
//! formatting (Win32 `GetTimeFormatEx` / `GetDateFormatEx`) belongs in the `win32` crate.

/// Local wall-clock fields. The host fills them (it knows the time zone); the dock only formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockClock {
    /// 0..=23.
    pub hour: u8,
    pub minute: u8,
    /// 0 = Sunday.
    pub weekday: u8,
    /// 1..=31.
    pub day: u8,
    /// 1..=12.
    pub month: u8,
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

impl DockClock {
    /// The review capture's overwritten clock: Monday 12 May, 9:41 AM.
    pub const REVIEW: DockClock = DockClock { hour: 9, minute: 41, weekday: 1, day: 12, month: 5 };

    /// From `Date.now()` milliseconds and the local offset from UTC in minutes (east positive).
    pub fn from_epoch_ms(ms: i64, utc_offset_min: i32) -> DockClock {
        let local = ms.div_euclid(1000) + i64::from(utc_offset_min) * 60;
        let days = local.div_euclid(86_400);
        let secs = local.rem_euclid(86_400);
        let (_, month, day) = civil_from_days(days);
        DockClock {
            hour: (secs / 3600) as u8,
            minute: ((secs % 3600) / 60) as u8,
            // 1970-01-01 was a Thursday.
            weekday: (days + 4).rem_euclid(7) as u8,
            day,
            month,
        }
    }

    /// `9:41 AM`.
    pub fn time_text(&self) -> String {
        let h12 = match self.hour % 12 {
            0 => 12,
            h => h,
        };
        format!("{h12}:{:02} {}", self.minute, if self.hour < 12 { "AM" } else { "PM" })
    }

    /// `Mon, 12 May`.
    pub fn date_text(&self) -> String {
        let wd = DAYS[usize::from(self.weekday % 7)];
        let mo = MONTHS[usize::from(self.month.clamp(1, 12) - 1)];
        format!("{wd}, {} {mo}", self.day)
    }
}

/// Howard Hinnant's `civil_from_days`: days since 1970-01-01 to (year, month, day).
fn civil_from_days(z: i64) -> (i64, u8, u8) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_clock() {
        assert_eq!(DockClock::REVIEW.time_text(), "9:41 AM");
        assert_eq!(DockClock::REVIEW.date_text(), "Mon, 12 May");
    }

    #[test]
    fn from_epoch() {
        // 2025-05-12T09:41:00Z is a Monday.
        let c = DockClock::from_epoch_ms(1_747_042_860_000, 0);
        assert_eq!(c, DockClock::REVIEW);
        let c = DockClock::from_epoch_ms(1_747_042_860_000, 330);
        assert_eq!(c.time_text(), "3:11 PM");
        let midnight = DockClock { hour: 0, minute: 5, weekday: 0, day: 1, month: 1 };
        assert_eq!(midnight.time_text(), "12:05 AM");
        assert_eq!(midnight.date_text(), "Sun, 1 Jan");
    }
}
