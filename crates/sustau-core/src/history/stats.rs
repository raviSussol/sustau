//! Day and week statistics for the Activity pages. Returned as JSON shaped for the UI (camelCase keys,
//! seconds and epoch ms), with a few plain-English insight sentences.

use chrono::{Duration, NaiveDate, Timelike};
use serde_json::{Value, json};

use super::History;
use crate::i18n::{Lang, t};
use crate::time::{date_short, day_label, day_of, hm, hour_name, local, now_ms, weekday_short};

/// Heatmap columns: 06:00 … 21:59.
pub const HEAT_FROM: u32 = 6;
pub const HEAT_TO: u32 = 22;

#[derive(Clone, Debug)]
struct Seg {
    s: i64,
    e: i64,
    kind: String,
    bk: Option<String>,
    outcome: Option<String>,
    reason: Option<String>,
    /// Your own break's name, type and whether it counts as a break (schema v2; NULL on rhythm rows).
    label: Option<String>,
    type_id: Option<String>,
    counts: Option<i64>,
}

impl Seg {
    fn is_screen(&self) -> bool {
        self.kind == "work" || self.kind == "held"
    }
    fn skipped(&self) -> bool {
        self.kind == "break" && self.outcome.as_deref() == Some("skipped")
    }
    /// A break that counts: a completed rhythm break, or one of your breaks whose type counts (TYP-8).
    fn taken(&self) -> bool {
        self.kind == "break" && self.outcome.as_deref() == Some("completed") && self.counts != Some(0)
    }
    /// One of your breaks that doesn't count as a break (Stepping out): away time with a name.
    fn away_own(&self) -> bool {
        self.kind == "break" && self.counts == Some(0)
    }
    fn is_away(&self) -> bool {
        self.kind == "away" || self.kind == "paused" || self.away_own()
    }
}

fn kept(taken: i64, skipped: i64) -> Value {
    if taken + skipped == 0 { Value::Null } else { json!((taken * 100 + (taken + skipped) / 2) / (taken + skipped)) }
}

impl History {
    fn segs(&self, d: NaiveDate) -> Vec<Seg> {
        let c = self.conn();
        let Ok(mut st) = c.prepare(
            "SELECT start_ms,end_ms,kind,break_kind,outcome,reason,label,type_id,counts FROM segments WHERE day=?1
             ORDER BY start_ms",
        ) else {
            return vec![];
        };
        st.query_map([d.to_string()], |r| {
            Ok(Seg {
                s: r.get(0)?,
                e: r.get(1)?,
                kind: r.get(2)?,
                bk: r.get(3)?,
                outcome: r.get(4)?,
                reason: r.get(5)?,
                label: r.get(6)?,
                type_id: r.get(7)?,
                counts: r.get(8)?,
            })
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    fn events(&self, d: NaiveDate) -> Vec<(i64, String)> {
        let c = self.conn();
        let Ok(mut st) = c.prepare("SELECT ts_ms,kind FROM events WHERE day=?1 ORDER BY ts_ms") else { return vec![] };
        st.query_map([d.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }

    fn summarize(&self, lang: Lang, d: NaiveDate, segs: &[Seg], evs: &[(i64, String)]) -> Value {
        let dur =
            |k: &[&str]| segs.iter().filter(|x| k.contains(&x.kind.as_str())).map(|x| x.e - x.s).sum::<i64>() / 1000;
        let taken = segs.iter().filter(|x| x.taken()).count() as i64;
        let skipped =
            segs.iter().filter(|x| x.skipped()).count() as i64 + evs.iter().filter(|e| e.1 == "skipped").count() as i64;
        let snoozes = evs.iter().filter(|e| e.1 == "snoozed").count() as i64;
        // Stretches of continuous screen time, reset by a completed break or time away.
        // A skipped break does not reset the stretch.
        let (mut run, mut runs) = (0i64, vec![]);
        for x in segs {
            if x.is_screen() {
                run += x.e - x.s;
            } else if !x.skipped() {
                if run > 0 {
                    runs.push(run / 1000);
                }
                run = 0;
            }
        }
        if run > 0 {
            runs.push(run / 1000);
        }
        let real: Vec<i64> = runs.iter().copied().filter(|r| *r >= 60).collect();
        json!({
            "day": d.to_string(), "label": day_label(lang, d), "short": weekday_short(lang, d), "date": date_short(lang, d),
            "screen": dur(&["work", "held"]), "held": dur(&["held"]),
            "away": segs.iter().filter(|x| x.is_away()).map(|x| x.e - x.s).sum::<i64>() / 1000,
            "taken": taken, "skipped": skipped, "snoozes": snoozes,
            "longest": runs.iter().copied().max().unwrap_or(0),
            "avgStretch": if real.is_empty() { 0 } else { real.iter().sum::<i64>() / real.len() as i64 },
            "kept": kept(taken, skipped),
            "first": segs.first().map(|x| x.s), "last": segs.last().map(|x| x.e),
        })
    }

    /// One day: `offset` 0 = today, -1 = yesterday…
    pub fn day_stats(&self, lang: Lang, offset: i64) -> Value {
        let d = day_of(now_ms()) + Duration::days(offset);
        let segs = self.segs(d);
        let evs = self.events(d);
        let mut v = self.summarize(lang, d, &segs, &evs);
        v["timeline"] = segs
            .iter()
            .map(|x| {
                json!({ "s": x.s, "e": x.e, "kind": x.kind, "bk": x.bk, "outcome": x.outcome, "reason": x.reason,
                        "label": x.label, "typeId": x.type_id, "counts": x.counts.map(|c| c != 0) })
            })
            .collect();
        // Breaks (your own ones by name); a type that doesn't count as a break is on the timeline, not here.
        let mut breaks: Vec<Value> = segs
            .iter()
            .filter(|x| x.kind == "break" && !x.away_own())
            .map(|x| {
                json!({ "at": x.s, "kind": x.bk, "outcome": x.outcome, "secs": (x.e - x.s) / 1000, "label": x.label,
                    "typeId": x.type_id })
            })
            .collect();
        breaks.extend(
            evs.iter()
                .filter(|e| e.1 == "skipped")
                .map(|e| json!({ "at": e.0, "kind": "short", "outcome": "skipped", "secs": 0 })),
        );
        breaks.sort_by_key(|b| b["at"].as_i64());
        let afternoon_skips = breaks
            .iter()
            .filter(|b| b["outcome"] == "skipped" && local(b["at"].as_i64().unwrap_or(0)).hour() >= 14)
            .count() as i64;
        v["breaks"] = breaks.into();
        v["snoozeTimes"] = evs.iter().filter(|e| e.1 == "snoozed").map(|e| e.0).collect();

        // A sentence or two a person would actually say about this day.
        let mut ins = vec![];
        let longest = v["longest"].as_i64().unwrap_or(0);
        if longest >= 45 * 60 {
            ins.push(t(lang, "insight.longest", &[("dur", hm(lang, longest).into())]));
        }
        let skipped = v["skipped"].as_i64().unwrap_or(0);
        if skipped >= 2 && afternoon_skips * 2 > skipped {
            ins.push(t(lang, "insight.afternoonSkips", &[("n", afternoon_skips.into()), ("skipped", skipped.into())]));
        }
        let held = v["held"].as_i64().unwrap_or(0);
        if held >= 15 * 60 {
            ins.push(t(lang, "insight.held", &[("dur", hm(lang, held).into())]));
        }
        if ins.is_empty() && v["taken"].as_i64().unwrap_or(0) > 0 {
            ins.push(t(lang, "insight.steady", &[]));
        }
        v["insights"] = ins.into();
        v["offset"] = offset.into();
        v
    }

    /// Seven days ending today + 7×`offset` days.
    pub fn week_stats(&self, lang: Lang, offset: i64) -> Value {
        let end = day_of(now_ms()) + Duration::days(7 * offset);
        let days: Vec<NaiveDate> = (0..7).rev().map(|i| end - Duration::days(i)).collect();
        let mut out_days = vec![];
        let mut heat = vec![];
        let mut by_hour = [[0i64; 2]; 24]; // [taken, skipped] per hour of day
        for d in &days {
            let segs = self.segs(*d);
            let evs = self.events(*d);
            out_days.push(self.summarize(lang, *d, &segs, &evs));
            let mut row = vec![0i64; (HEAT_TO - HEAT_FROM) as usize];
            for x in segs.iter().filter(|x| x.is_screen()) {
                let mut t = x.s;
                while t < x.e {
                    let lt = local(t);
                    let next_hour =
                        t - (i64::from(lt.minute()) * 60 + i64::from(lt.second())) * 1000 - t.rem_euclid(1000)
                            + 3_600_000;
                    let upto = x.e.min(next_hour.max(t + 1000));
                    let h = lt.hour();
                    if (HEAT_FROM..HEAT_TO).contains(&h) {
                        row[(h - HEAT_FROM) as usize] += (upto - t) / 1000;
                    }
                    t = upto;
                }
            }
            heat.push(row.into_iter().map(|s| (s + 30) / 60).collect::<Vec<i64>>()); // minutes
            for x in segs.iter().filter(|x| x.kind == "break" && !x.away_own()) {
                by_hour[local(x.s).hour() as usize][usize::from(x.skipped())] += 1;
            }
            for e in evs.iter().filter(|e| e.1 == "skipped") {
                by_hour[local(e.0).hour() as usize][1] += 1;
            }
        }
        let active: Vec<&Value> = out_days.iter().filter(|d| d["screen"].as_i64().unwrap_or(0) > 0).collect();
        let sum = |k: &str| out_days.iter().map(|d| d[k].as_i64().unwrap_or(0)).sum::<i64>();
        let (taken, skipped, held) = (sum("taken"), sum("skipped"), sum("held"));
        let longest_day =
            out_days.iter().max_by_key(|d| d["longest"].as_i64().unwrap_or(0)).cloned().unwrap_or(Value::Null);

        let mut ins = vec![];
        // The two-hour window where skipping is most common (needs enough breaks to mean something).
        let mut worst: Option<(u32, i64, i64)> = None;
        for h in 7..20u32 {
            let t = by_hour[h as usize][0] + by_hour[h as usize + 1][0];
            let s = by_hour[h as usize][1] + by_hour[h as usize + 1][1];
            if t + s >= 5
                && s * 100 / (t + s) >= 20
                && worst.is_none_or(|w| s * 100 / (t + s) > w.2 * 100 / (w.1 + w.2))
            {
                worst = Some((h, t, s));
            }
        }
        if let Some((h, t, s)) = worst {
            let args = [
                ("from", hour_name(lang, h).into()),
                ("to", hour_name(lang, h + 2).into()),
                ("pct", (s * 100 / (t + s)).into()),
            ];
            ins.push(crate::i18n::t(lang, "insight.skipMost", &args));
        }
        if let Some(best) = active
            .iter()
            .filter(|d| d["taken"].as_i64().unwrap_or(0) >= 4)
            .max_by_key(|d| d["kept"].as_i64().unwrap_or(0) * 100 + d["taken"].as_i64().unwrap_or(0))
        {
            let taken = best["taken"].as_i64().unwrap_or(0);
            let args = [
                ("day", best["label"].as_str().unwrap_or("").into()),
                ("taken", taken.into()),
                ("total", (taken + best["skipped"].as_i64().unwrap_or(0)).into()),
            ];
            ins.push(t(lang, "insight.steadiest", &args));
        }
        let longest = longest_day["longest"].as_i64().unwrap_or(0);
        if longest >= 45 * 60 {
            // today and yesterday read as words in a sentence, other days as dates
            let today = day_of(now_ms());
            let on = longest_day["day"].as_str().and_then(|d| d.parse::<NaiveDate>().ok());
            let dur = ("dur", hm(lang, longest).into());
            ins.push(if on == Some(today) {
                t(lang, "insight.longestToday", &[dur])
            } else if on == Some(today - Duration::days(1)) {
                t(lang, "insight.longestYesterday", &[dur])
            } else {
                t(lang, "insight.longestOn", &[dur, ("day", longest_day["label"].as_str().unwrap_or("").into())])
            });
        }
        if held >= 30 * 60 {
            ins.push(t(lang, "insight.heldWeek", &[("dur", hm(lang, held).into())]));
        }

        json!({
            "days": out_days, "heat": heat, "heatFrom": HEAT_FROM, "heatTo": HEAT_TO,
            "label": if offset == 0 {
                t(lang, "activity.thisWeek", &[])
            } else {
                t(lang, "time.range", &[("from", date_short(lang, days[0]).into()), ("to", date_short(lang, end).into())])
            },
            "avgScreen": if active.is_empty() { 0 } else { active.iter().map(|d| d["screen"].as_i64().unwrap_or(0)).sum::<i64>() / active.len() as i64 },
            "taken": taken, "skipped": skipped, "kept": kept(taken, skipped),
            "longest": longest_day["longest"], "longestDay": longest_day["label"], "held": held,
            "insights": ins, "offset": offset,
        })
    }
}
