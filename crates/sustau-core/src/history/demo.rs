//! Sample history for previews and development only (never in a normal launch).
//! Every row is flagged `demo = 1`, so *Remove sample data* deletes exactly these rows.

use chrono::{Datelike, Duration, Timelike, Weekday};

use super::{BreakKind, Event, History, HoldReason, Outcome, OwnBreak, Result, Segment};
use crate::time::{at, day_of, local, now_ms};

impl History {
    /// Fill the last 7 days with plausible, deterministic sample history, if the file has no history yet.
    /// Returns whether anything was added.
    pub fn seed_demo_if_empty(&self) -> Result<bool> {
        let n: i64 = self.conn().query_row("SELECT COUNT(*) FROM segments", [], |r| r.get(0))?;
        if n > 0 || self.kv_get("demo_seeded").is_some() {
            return Ok(false);
        }
        self.conn().execute_batch("BEGIN")?; // one transaction: fast, and a single WAL commit
        let result = self.seed_week();
        if result.is_ok() {
            self.kv_set("demo_seeded", "1")?;
            self.conn().execute_batch("COMMIT; PRAGMA wal_checkpoint(TRUNCATE);")?;
        } else {
            let _ = self.conn().execute_batch("ROLLBACK");
        }
        result.map(|_| true)
    }

    fn seed_week(&self) -> Result<()> {
        let now = now_ms();
        let today = day_of(now);
        let seg = |s, e, what: Segment| self.insert_segment(s, e, &what, true);
        let ev = |t, what| self.insert_event(t, what, true);
        for back in (0..7).rev() {
            let d = today - Duration::days(back);
            let mut rng =
                Rng(0x9E37_79B9_7F4A_7C15 ^ (d.num_days_from_ce() as u64).wrapping_mul(0x2545_F491_4F6C_DD1D));
            let (start, end) = match d.weekday() {
                Weekday::Sun => continue,
                Weekday::Sat => (at(d, 10, rng.range(0, 40) as u32), at(d, 12, 30)),
                _ => (at(d, 8, 45) + rng.range(0, 45) * 60_000, at(d, 17, 0) + rng.range(0, 90) * 60_000),
            };
            let end = end.min(now - 60_000);
            let (mut t, mut lunch, mut cycle) = (start, false, 0);
            while t < end {
                if !lunch && local(t).hour() >= 12 && d.weekday() != Weekday::Sat {
                    let e = (t + rng.range(35, 55) * 60_000).min(end);
                    // most days lunch was taken from the menu (a labelled break), some days it was just away time
                    let own = |id: &str, label: &str, counts| {
                        Segment::Own(OwnBreak { type_id: Some(id.into()), label: label.into(), counts })
                    };
                    seg(t, e, if rng.f() < 0.7 { own("lunch", "Lunch", true) } else { Segment::Away })?;
                    (lunch, cycle, t) = (true, 0, e);
                    if rng.f() < 0.4 && t < end {
                        let w = (t + rng.range(40, 90) * 60_000).min(end);
                        seg(t, w, Segment::Work)?;
                        let o = (w + rng.range(10, 25) * 60_000).min(end);
                        seg(w, o, own("stepping-out", "Stepping out", false))?;
                        t = o;
                    }
                    continue;
                }
                if rng.f() < 0.12 {
                    let e = (t + rng.range(25, 60) * 60_000).min(end);
                    seg(t, e, Segment::Held(if rng.f() < 0.75 { HoldReason::Call } else { HoldReason::Video }))?;
                    t = e;
                    continue;
                }
                if rng.f() < 0.07 {
                    let e = (t + rng.range(4, 12) * 60_000).min(end);
                    seg(t, e, Segment::Away)?;
                    ev(t, Event::NaturalBreak)?;
                    t = e;
                    continue;
                }
                let mut stretch = 20 * 60_000 + rng.range(-60, 60) * 1000;
                while rng.f() < 0.17 {
                    ev(t + stretch, Event::Snoozed { minutes: 5 })?;
                    stretch += 5 * 60_000;
                }
                let e = (t + stretch).min(end);
                seg(t, e, Segment::Work)?;
                t = e;
                if t >= end {
                    break;
                }
                let p_skip = match local(t).hour() {
                    14..=15 => 0.4,
                    16.. => 0.22,
                    _ => 0.07,
                };
                cycle += 1;
                let kind = if cycle % 3 == 0 { BreakKind::Long } else { BreakKind::Short };
                if rng.f() < p_skip {
                    seg(t, t + 6_000, Segment::Break { kind, outcome: Outcome::Skipped })?;
                    t += 6_000;
                } else {
                    let len = if kind == BreakKind::Long { 5 * 60_000 } else { 20_000 };
                    seg(t, (t + len).min(end), Segment::Break { kind, outcome: Outcome::Completed })?;
                    t += len;
                }
            }
        }
        Ok(())
    }
}

/// xorshift64*: deterministic per day, so previews are stable.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: i64, b: i64) -> i64 {
        a + (self.f() * (b - a) as f64) as i64
    }
}
