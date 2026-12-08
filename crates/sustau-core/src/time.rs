//! Local-day arithmetic and the few human-readable formats the stats need.

use chrono::{Duration, Local, NaiveDate, TimeZone};

/// A day starts at 04:00 local time, so late-night work belongs to the evening it started in.
pub const DAY_START_HOUR: u32 = 4;

pub fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

/// The local day a timestamp belongs to.
pub fn day_of(ms: i64) -> NaiveDate {
    (local(ms) - Duration::hours(DAY_START_HOUR.into())).date_naive()
}

/// Epoch ms at which a local day begins (04:00).
pub fn day_start_ms(d: NaiveDate) -> i64 {
    at(d, DAY_START_HOUR, 0)
}

/// Epoch ms of a local wall-clock time on a date (the earlier one if a DST change makes it ambiguous).
pub fn at(d: NaiveDate, h: u32, m: u32) -> i64 {
    let naive = d.and_hms_opt(h, m, 0).expect("valid time");
    match Local.from_local_datetime(&naive).earliest() {
        Some(t) => t.timestamp_millis(),
        // Inside a DST gap: the hour doesn't exist, so use the same wall time an hour later.
        None => {
            Local.from_local_datetime(&(naive + Duration::hours(1))).earliest().expect("valid time").timestamp_millis()
        }
    }
}

pub fn local(ms: i64) -> chrono::DateTime<Local> {
    Local.timestamp_millis_opt(ms).single().unwrap_or_else(Local::now)
}

/// "Today", "Yesterday", or "Monday 30 November".
pub fn day_label(d: NaiveDate) -> String {
    let today = day_of(now_ms());
    if d == today {
        "Today".into()
    } else if d == today - Duration::days(1) {
        "Yesterday".into()
    } else {
        d.format("%A %-d %B").to_string()
    }
}

/// "45 min" or "1h 05m".
pub fn hm(secs: i64) -> String {
    let m = (secs + 30) / 60;
    if m >= 60 { format!("{}h {:02}m", m / 60, m % 60) } else { format!("{m} min") }
}

/// "9 am", "noon", "3 pm".
pub fn hour_name(h: u32) -> String {
    match h {
        0 | 24 => "midnight".into(),
        12 => "noon".into(),
        h if h < 12 => format!("{h} am"),
        h => format!("{} pm", h - 12),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Proves HIS-1 AC2.
    #[test]
    fn day_starts_at_four() {
        let d = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        assert_eq!(day_of(at(d, 3, 59)), d - Duration::days(1));
        assert_eq!(day_of(at(d, 4, 0)), d);
        assert_eq!(day_of(at(d, 23, 59)), d);
    }

    #[test]
    fn formats() {
        assert_eq!(hm(45 * 60), "45 min");
        assert_eq!(hm(65 * 60), "1h 05m");
        assert_eq!(hour_name(14), "2 pm");
        assert_eq!(hour_name(12), "noon");
    }
}
