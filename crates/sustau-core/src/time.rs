//! Local-day arithmetic and the few human-readable formats the stats need.

use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone, Weekday};

use crate::i18n::{Arg, Lang, Text, t};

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

/// "Today", "Yesterday", or "Monday 30 November", in `lang` (APP-11).
pub fn day_label(lang: Lang, d: NaiveDate) -> String {
    let today = day_of(now_ms());
    if d == today {
        t(lang, "time.today", &[])
    } else if d == today - Duration::days(1) {
        t(lang, "time.yesterday", &[])
    } else {
        let args = [("weekday", weekday(lang, d).into()), ("day", d.day().into()), ("month", month(lang, d).into())];
        t(lang, "time.dayLabel", &args)
    }
}

/// "30 Nov", in `lang`.
pub fn date_short(lang: Lang, d: NaiveDate) -> String {
    t(lang, "time.dateShort", &[("day", d.day().into()), ("month", month_short(lang, d).into())])
}

/// "Monday".
pub fn weekday(lang: Lang, d: NaiveDate) -> String {
    Text::new(match d.weekday() {
        Weekday::Mon => "day.mon",
        Weekday::Tue => "day.tue",
        Weekday::Wed => "day.wed",
        Weekday::Thu => "day.thu",
        Weekday::Fri => "day.fri",
        Weekday::Sat => "day.sat",
        Weekday::Sun => "day.sun",
    })
    .render(lang)
}

/// "Mon".
pub fn weekday_short(lang: Lang, d: NaiveDate) -> String {
    Text::new(match d.weekday() {
        Weekday::Mon => "day.short.mon",
        Weekday::Tue => "day.short.tue",
        Weekday::Wed => "day.short.wed",
        Weekday::Thu => "day.short.thu",
        Weekday::Fri => "day.short.fri",
        Weekday::Sat => "day.short.sat",
        Weekday::Sun => "day.short.sun",
    })
    .render(lang)
}

const MONTHS: [&str; 12] = [
    "month.1", "month.2", "month.3", "month.4", "month.5", "month.6", "month.7", "month.8", "month.9", "month.10",
    "month.11", "month.12",
];
const MONTHS_SHORT: [&str; 12] = [
    "month.short.1",
    "month.short.2",
    "month.short.3",
    "month.short.4",
    "month.short.5",
    "month.short.6",
    "month.short.7",
    "month.short.8",
    "month.short.9",
    "month.short.10",
    "month.short.11",
    "month.short.12",
];

/// "November".
pub fn month(lang: Lang, d: NaiveDate) -> String {
    Text::new(MONTHS[d.month0() as usize]).render(lang)
}

/// "Nov".
pub fn month_short(lang: Lang, d: NaiveDate) -> String {
    Text::new(MONTHS_SHORT[d.month0() as usize]).render(lang)
}

/// "45 min" or "1h 05m", in `lang`.
pub fn hm(lang: Lang, secs: i64) -> String {
    let m = (secs + 30) / 60;
    if m >= 60 {
        t(lang, "time.hm", &[("h", (m / 60).into()), ("m", Arg::Figures(format!("{:02}", m % 60)))])
    } else {
        t(lang, "time.min", &[("n", m.into())])
    }
}

/// "9 am", "noon", "3 pm", in `lang`.
pub fn hour_name(lang: Lang, h: u32) -> String {
    match h {
        0 | 24 => t(lang, "time.midnight", &[]),
        12 => t(lang, "time.noon", &[]),
        h if h < 12 => t(lang, "time.am", &[("h", h.into())]),
        h => t(lang, "time.pm", &[("h", (h - 12).into())]),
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
        let en = Lang::En;
        assert_eq!(hm(en, 45 * 60), "45 min");
        assert_eq!(hm(en, 65 * 60), "1h 05m");
        assert_eq!(hour_name(en, 14), "2 pm");
        assert_eq!(hour_name(en, 12), "noon");
        let d = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        assert_eq!(
            (weekday(en, d), weekday_short(en, d), date_short(en, d)),
            ("Monday".into(), "Mon".into(), "30 Nov".into())
        );
        assert_eq!(day_label(en, d), d.format("%A %-d %B").to_string(), "what chrono wrote before");
    }
}
