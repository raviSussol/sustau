use super::*;
use crate::i18n::Lang;
use crate::time::at;
use chrono::Local;

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn temp(name: &str) -> (History, Temp) {
    let dir = std::env::temp_dir().join(format!("sustau-core-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let h = History::open(dir.join("sustau.db")).unwrap();
    (h, Temp(dir))
}
/// The offset of the latest past weekday. The demo week has no Sundays and only a short Saturday, so "yesterday"
/// has no insights on a Monday (or a Sunday).
fn last_weekday() -> i64 {
    use chrono::{Datelike, Duration, Weekday};
    let today = crate::time::day_of(crate::time::now_ms());
    (1..=3)
        .map(|n| -n)
        .find(|&o| !matches!((today + Duration::days(o)).weekday(), Weekday::Sat | Weekday::Sun))
        .unwrap()
}
fn count(h: &History, k: &str) -> i64 {
    h.info()[k].as_i64().unwrap()
}

/// Proves HIS-1 AC5.
#[test]
fn schema_is_versioned_and_wal() {
    let (h, _t) = temp("schema");
    let c = h.conn();
    let v: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
    let mode: String = c.pragma_query_value(None, "journal_mode", |r| r.get(0)).unwrap();
    assert_eq!((v, mode.as_str()), (SCHEMA_VERSION, "wal"));
}

/// Proves HIS-1 AC4.
#[test]
fn history_and_settings_survive_reopen() {
    let (h, t) = temp("reopen");
    let now = now_ms();
    h.add_segment(now - 600_000, now - 60_000, &Segment::Work).unwrap();
    h.add_segment(now - 60_000, now - 40_000, &Segment::Break { kind: BreakKind::Short, outcome: Outcome::Completed })
        .unwrap();
    h.add_event(now, Event::Snoozed { minutes: 5 }).unwrap();
    h.kv_set("settings", r#"{"shortEvery":25}"#).unwrap();
    drop(h);
    let h = History::open(t.0.join("sustau.db")).unwrap();
    assert_eq!(h.kv_get("settings").as_deref(), Some(r#"{"shortEvery":25}"#));
    assert_eq!((count(&h, "segments"), count(&h, "events")), (2, 1));
}

/// Proves HIS-1 AC3.
#[test]
fn segments_split_at_the_four_am_day_start() {
    let (h, _t) = temp("split");
    let d = Local::now().date_naive() - Duration::days(2);
    h.add_segment(at(d, 3, 0), at(d, 5, 0), &Segment::Work).unwrap(); // crosses 04:00
    assert_eq!(count(&h, "segments"), 2);
    assert_eq!(count(&h, "days"), 2);
    h.add_segment(at(d, 6, 0), at(d, 6, 0), &Segment::Work).unwrap(); // empty: ignored
    assert_eq!(count(&h, "segments"), 2);
}

/// Proves HIS-1 AC7.
#[test]
fn an_old_open_work_checkpoint_is_still_recovered() {
    // files from before the general checkpoint kept the work stretch as `start,last seen`
    let (h, _t) = temp("recover-old");
    let now = now_ms();
    h.kv_set("open_work", &format!("{},{}", now - 120_000, now - 60_000)).unwrap();
    assert_eq!(h.recover().unwrap(), Some(60));
    assert_eq!(h.recover().unwrap(), None, "recovered once only");
    assert_eq!(count(&h, "segments"), 1);
}

/// Proves SCH-7 AC4.
#[test]
fn what_was_open_is_recovered_after_a_crash() {
    let (h, _t) = temp("recover");
    let now = now_ms();
    let rows = [
        Record::Event { at: now - 300_000, what: Event::NaturalBreak },
        Record::Segment { start: now - 200_000, end: now - 60_000, what: own("lunch", "Lunch", true) },
        Record::Segment { start: now - 400_000, end: now - 300_000, what: Segment::Held(HoldReason::Video) },
    ];
    h.checkpoint(&rows).unwrap();
    assert_eq!(h.recover().unwrap(), Some(240));
    assert_eq!(h.recover().unwrap(), None, "recovered once only");
    assert_eq!((count(&h, "segments"), count(&h, "events")), (2, 1));
    let kinds: Vec<(String, Option<String>, Option<String>)> = h
        .conn()
        .prepare("SELECT kind, reason, label FROM segments ORDER BY start_ms")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(
        kinds,
        [("held".into(), Some("video".into()), None), ("break".into(), None, Some("Lunch".into()))],
        "a call stays a call, your break keeps its name"
    );
    // a quit writes everything itself and clears the checkpoint
    h.checkpoint(&rows).unwrap();
    h.clear_checkpoint().unwrap();
    assert_eq!(h.recover().unwrap(), None, "a clean close leaves nothing to recover");
    h.checkpoint(&[]).unwrap();
    assert_eq!(h.recover().unwrap(), None);
}

/// Proves HIS-2 AC1.
#[test]
fn today_brief_counts_screen_time_and_taken_breaks() {
    let (h, _t) = temp("brief");
    let d = day_of(now_ms());
    let s = day_start_ms(d) + 3_600_000; // 05:00 today: always in the past once today's day has started
    if s + 1_800_000 > now_ms() {
        return; // too early in the morning for this fixture
    }
    h.add_segment(s, s + 600_000, &Segment::Work).unwrap();
    h.add_segment(s + 600_000, s + 900_000, &Segment::Held(HoldReason::Call)).unwrap();
    h.add_segment(s + 900_000, s + 920_000, &Segment::Break { kind: BreakKind::Short, outcome: Outcome::Completed })
        .unwrap();
    h.add_segment(s + 920_000, s + 926_000, &Segment::Break { kind: BreakKind::Short, outcome: Outcome::Skipped })
        .unwrap();
    assert_eq!(h.today_brief(), (900, 1));
}

/// Proves HIS-3 AC2.
#[test]
fn demo_seed_feeds_stats_and_is_removable() {
    let (h, _t) = temp("demo");
    assert!(h.seed_demo_if_empty().unwrap());
    assert!(!h.seed_demo_if_empty().unwrap(), "seeding twice is a no-op");
    assert!(count(&h, "demo") > 50);
    let w = h.week_stats(Lang::En, 0);
    assert_eq!(w["days"].as_array().unwrap().len(), 7);
    assert_eq!(w["heat"].as_array().unwrap().len(), 7);
    assert!(w["taken"].as_i64().unwrap() > 10);
    let y = h.day_stats(Lang::En, -1);
    assert!(y["timeline"].is_array() && y["insights"].is_array());
    // the seed is small: one transaction + checkpoint, no stray WAL
    assert!(h.info()["bytes"].as_u64().unwrap() < 400_000);

    let now = now_ms();
    h.add_segment(now - 600_000, now, &Segment::Work).unwrap();
    h.clear_demo().unwrap();
    assert_eq!((count(&h, "demo"), count(&h, "segments")), (0, 1), "real rows survive");
    h.delete_all_history().unwrap();
    assert_eq!(count(&h, "segments"), 0);

    if let Ok(out) = std::env::var("SUSTAU_DUMP") {
        let (h, _t) = temp("dump");
        h.seed_demo_if_empty().unwrap();
        // per language, so previews show Activity in each (scripts/preview/make-fixtures.sh)
        let mut dump = json!({ "info": h.info() });
        for lang in [Lang::En, Lang::ne(true), Lang::Qps] {
            dump[lang.code()] = json!({ "day0": h.day_stats(lang, 0), "day1": h.day_stats(lang, -1),
                                        "day2": h.day_stats(lang, -2), "week": h.week_stats(lang, 0) });
        }
        std::fs::write(out, serde_json::to_string_pretty(&dump).unwrap()).unwrap();
    }
}

/// Proves APP-11 AC4 (Activity's side: its labels, dates and insights are in the language asked for).
#[test]
fn activity_words_come_in_the_language_asked_for() {
    let (h, _t) = temp("lang");
    h.seed_demo_if_empty().unwrap();
    // every word in the week is from the catalogue: in the test language each is marked
    fn words(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) if s.chars().filter(char::is_ascii_alphabetic).count() > 1 => out.push(s.clone()),
            Value::Array(a) => a.iter().for_each(|x| words(x, out)),
            Value::Object(o) => o.values().for_each(|x| words(x, out)),
            _ => {}
        }
    }
    let mut week = vec![];
    words(&h.week_stats(Lang::Qps, 0), &mut week);
    assert!(week.len() > 10);
    assert!(week.iter().all(|s| s.starts_with('⟦')), "{week:?}");
    let day = h.day_stats(Lang::Qps, last_weekday());
    let insights = day["insights"].as_array().unwrap();
    assert!(!insights.is_empty() && insights.iter().all(|s| s.as_str().unwrap().starts_with('⟦')), "{insights:?}");
    assert!(day["label"].as_str().unwrap().starts_with('⟦'));
    // and in नेपाली: not a word of English nor a 0–9 in what's shown, and its numbers in Devanagari digits
    fn shown(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) => out.push(s.clone()),
            Value::Array(a) => a.iter().for_each(|x| shown(x, out)),
            Value::Object(o) => o.iter().filter(|(k, _)| *k != "day").for_each(|(_, x)| shown(x, out)),
            _ => {}
        }
    }
    let ne = Lang::ne(true);
    let mut texts = vec![];
    shown(&h.week_stats(ne, 0)["insights"], &mut texts);
    shown(&h.week_stats(ne, 0)["days"], &mut texts);
    shown(&h.day_stats(ne, last_weekday())["insights"], &mut texts);
    assert!(texts.len() > 10);
    let english: Vec<_> = texts.iter().filter(|s| s.chars().any(|c| c.is_ascii_alphanumeric())).collect();
    assert!(english.is_empty(), "{english:?}");
    assert!(texts.iter().any(|s| s.chars().any(|c| ('०'..='९').contains(&c))));
}

/// Proves HIS-3 AC1.
#[test]
fn stretch_ignores_skipped_breaks() {
    let (h, _t) = temp("stretch");
    let d = day_of(now_ms()) - Duration::days(1);
    let s = at(d, 9, 0);
    let min = 60_000;
    h.add_segment(s, s + 20 * min, &Segment::Work).unwrap();
    h.add_segment(
        s + 20 * min,
        s + 20 * min + 6_000,
        &Segment::Break { kind: BreakKind::Short, outcome: Outcome::Skipped },
    )
    .unwrap();
    h.add_segment(s + 20 * min + 6_000, s + 40 * min, &Segment::Work).unwrap();
    h.add_segment(s + 40 * min, s + 41 * min, &Segment::Break { kind: BreakKind::Short, outcome: Outcome::Completed })
        .unwrap();
    h.add_segment(s + 41 * min, s + 51 * min, &Segment::Work).unwrap();
    let y = h.day_stats(Lang::En, -1);
    assert_eq!(y["longest"], 40 * 60 - 6);
    assert_eq!((y["taken"].as_i64(), y["skipped"].as_i64(), y["kept"].as_i64()), (Some(1), Some(1), Some(50)));
}

/// Proves HIS-1 AC6.
#[test]
fn a_v1_file_opens_unchanged() {
    let dir = std::env::temp_dir().join(format!("sustau-core-v1-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sustau.db");
    let d = day_of(now_ms()) - Duration::days(1);
    let s = at(d, 9, 0);
    let min = 60_000;
    {
        // a file exactly as M0–M3 made it
        let c = Connection::open(&path).unwrap();
        c.execute_batch(&format!("{SCHEMA_V1} PRAGMA user_version = 1;")).unwrap();
        type Row<'a> = (i64, i64, &'a str, Option<&'a str>, Option<&'a str>, Option<&'a str>);
        let rows: [Row; 5] = [
            (s, s + 20 * min, "work", None, None, None),
            (s + 20 * min, s + 20 * min + 20_000, "break", Some("short"), Some("completed"), None),
            (s + 21 * min, s + 40 * min, "held", None, None, Some("call")),
            (s + 40 * min, s + 40 * min + 6_000, "break", Some("long"), Some("skipped"), None),
            (s + 41 * min, s + 90 * min, "away", None, None, None),
        ];
        for (a, b, kind, bk, outcome, reason) in rows {
            c.execute(
                "INSERT INTO segments(day,start_ms,end_ms,kind,break_kind,outcome,reason) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![d.to_string(), a, b, kind, bk, outcome, reason],
            )
            .unwrap();
        }
        c.execute("INSERT INTO events(day,ts_ms,kind,meta) VALUES(?1,?2,'snoozed','5')", params![d.to_string(), s])
            .unwrap();
        c.execute("INSERT INTO kv(key,value) VALUES('settings','{\"shortEverySecs\":1500}')", []).unwrap();
    }
    let h = History::open(&path).unwrap();
    let v: i64 = h.conn().pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
    assert_eq!(v, 2);
    let y = h.day_stats(Lang::En, -1);
    assert_eq!((y["taken"].as_i64(), y["skipped"].as_i64(), y["snoozes"].as_i64()), (Some(1), Some(1), Some(1)));
    assert_eq!(y["screen"], 39 * 60);
    assert_eq!(y["away"], 49 * 60);
    assert_eq!(y["timeline"].as_array().unwrap().len(), 5);
    assert_eq!(y["timeline"][1]["label"], Value::Null, "old rows have no label");
    assert_eq!(y["breaks"].as_array().unwrap().len(), 2);
    let settings = crate::Settings::from_json(&h.kv_get("settings").unwrap());
    assert_eq!((settings.short_every_secs, settings.break_types.len()), (1500, 4));
    // new rows go in next to the old ones; opening again changes nothing
    h.add_segment(s + 90 * min, s + 135 * min, &own("lunch", "Lunch", true)).unwrap();
    drop(h);
    let h = History::open(&path).unwrap();
    assert_eq!(count(&h, "segments"), 6);
    let _ = std::fs::remove_dir_all(dir);
}

fn own(id: &str, label: &str, counts: bool) -> Segment {
    Segment::Own(OwnBreak { type_id: Some(id.into()), label: label.into(), counts })
}

/// Proves TYP-8 AC2.
#[test]
fn your_breaks_count_as_breaks_or_as_away_time() {
    let (h, _t) = temp("own");
    let d = day_of(now_ms()) - Duration::days(1);
    let s = at(d, 9, 0);
    let min = 60_000;
    h.add_segment(s, s + 60 * min, &Segment::Work).unwrap();
    h.add_segment(s + 60 * min, s + 105 * min, &own("lunch", "Lunch", true)).unwrap();
    h.add_segment(s + 105 * min, s + 120 * min, &Segment::Work).unwrap();
    h.add_segment(s + 120 * min, s + 145 * min, &own("stepping-out", "Stepping out", false)).unwrap();
    h.add_segment(s + 145 * min, s + 150 * min, &Segment::Work).unwrap();
    h.add_segment(
        s + 150 * min,
        s + 160 * min,
        &Segment::Own(OwnBreak { type_id: None, label: "Custom break".into(), counts: true }),
    )
    .unwrap();
    let y = h.day_stats(Lang::En, -1);
    assert_eq!(y["taken"], 2, "Lunch and the custom break count; Stepping out doesn't");
    assert_eq!(y["skipped"], 0);
    assert_eq!(y["away"], 25 * 60, "Stepping out is away time");
    assert_eq!(y["screen"], 80 * 60);
    assert_eq!(y["longest"], 60 * 60, "every one of your breaks resets the stretch");
    let tl = y["timeline"].as_array().unwrap();
    assert_eq!(
        (tl[1]["label"].as_str(), tl[1]["bk"].as_str(), tl[1]["counts"].as_bool()),
        (Some("Lunch"), Some("own"), Some(true))
    );
    assert_eq!(
        (tl[3]["label"].as_str(), tl[3]["counts"].as_bool(), tl[3]["typeId"].as_str()),
        (Some("Stepping out"), Some(false), Some("stepping-out"))
    );
    let labels: Vec<_> = y["breaks"].as_array().unwrap().iter().map(|b| b["label"].as_str().unwrap_or("")).collect();
    assert_eq!(labels, ["Lunch", "Custom break"], "the list of breaks leaves out away-time types");
    let w = h.week_stats(Lang::En, 0);
    assert!(w["taken"].as_i64().unwrap() >= 2);
}

/// Proves TYP-8 AC3.
#[test]
fn today_brief_counts_your_breaks_that_count() {
    let (h, _t) = temp("brief-own");
    let d = day_of(now_ms());
    let s = day_start_ms(d) + 3_600_000;
    if s + 3_600_000 > now_ms() {
        return; // too early in the morning for this fixture
    }
    h.add_segment(s, s + 600_000, &own("coffee", "Coffee", true)).unwrap();
    h.add_segment(s + 600_000, s + 900_000, &own("stepping-out", "Stepping out", false)).unwrap();
    assert_eq!(h.today_brief(), (0, 1));
}

/// Proves HIS-6 AC1.
#[test]
fn delete_all_empties_history_keeps_settings_and_cuts_the_open_stretch() {
    let (h, t) = temp("delete-all");
    let now = now_ms();
    h.add_segment(now - 600_000, now - 300_000, &Segment::Work).unwrap();
    h.add_event(now - 300_000, Event::Snoozed { minutes: 5 }).unwrap();
    h.kv_set("settings", r#"{"shortEverySecs":1500}"#).unwrap();
    h.kv_set("engine", "{}").unwrap();
    h.checkpoint(&[Record::Segment { start: now - 200_000, end: now - 100_000, what: Segment::Work }]).unwrap();
    h.delete_all_history().unwrap();
    assert_eq!((count(&h, "segments"), count(&h, "events"), count(&h, "days")), (0, 0, 0));
    assert_eq!(h.kv_get("settings").as_deref(), Some(r#"{"shortEverySecs":1500}"#), "settings are kept");
    assert_eq!(h.kv_get("engine").as_deref(), Some("{}"), "the engine's saved state is kept");
    assert_eq!(h.recover().unwrap(), None, "the checkpoint went with it");

    // the stretch that was open when you deleted (it began 10 min ago) is written from the delete on only
    let floor: i64 = h.kv_get("deleted_at").unwrap().parse().unwrap();
    h.add_segment(now - 600_000, floor + 30_000, &Segment::Work).unwrap();
    h.add_event(now - 600_000, Event::Paused).unwrap();
    let start: i64 = h.conn().query_row("SELECT MIN(start_ms) FROM segments", [], |r| r.get(0)).unwrap();
    assert_eq!((start, count(&h, "events")), (floor, 0));
    h.add_segment(now - 600_000, floor - 1, &Segment::Work).unwrap();
    assert_eq!(count(&h, "segments"), 1, "a stretch that ended before the delete is not written again");

    // and after a restart too
    drop(h);
    let h = History::open(t.0.join("sustau.db")).unwrap();
    h.add_segment(now - 600_000, floor + 60_000, &Segment::Work).unwrap();
    let start: i64 = h.conn().query_row("SELECT MIN(start_ms) FROM segments", [], |r| r.get(0)).unwrap();
    assert_eq!(start, floor);
}

/// Proves HIS-6 AC2.
#[test]
fn prune_deletes_the_days_before_the_first_kept_one() {
    let (h, _t) = temp("prune");
    let today = day_of(now_ms());
    for back in [400, 100, 91, 89, 1] {
        let d = today - Duration::days(back);
        h.add_segment(at(d, 10, 0), at(d, 11, 0), &Segment::Work).unwrap();
        h.add_event(at(d, 10, 30), Event::Snoozed { minutes: 5 }).unwrap();
    }
    let keep_from = today - Duration::days(90);
    assert_eq!(h.days_before(keep_from), 3);
    assert_eq!(h.prune(keep_from).unwrap(), 3);
    assert_eq!((count(&h, "days"), count(&h, "segments"), count(&h, "events")), (2, 2, 2));
    let first: String = h.conn().query_row("SELECT MIN(day) FROM segments", [], |r| r.get(0)).unwrap();
    assert_eq!(first, (today - Duration::days(89)).to_string());
    assert_eq!(h.prune(keep_from).unwrap(), 0, "nothing left to prune");
}

// ── HIS-9: when the file can't be used ───────────────────────────────────────────────────────────────

/// An empty folder of its own for a launch test.
fn launch_dir(name: &str) -> Temp {
    let dir = std::env::temp_dir().join(format!("sustau-core-launch-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Temp(dir)
}
fn listing(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}
fn launch_day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 7).unwrap()
}
fn user_version(h: &History) -> i64 {
    h.conn().pragma_query_value(None, "user_version", |r| r.get(0)).unwrap()
}

/// Proves HIS-9 AC1.
#[test]
fn a_damaged_file_is_set_aside_and_a_fresh_one_started_with_the_defaults() {
    let t = launch_dir("junk");
    let db = t.0.join("sustau.db");
    // the single-instance lock is taken before the file is opened, and must still hold after
    let lock = std::fs::File::create(t.0.join("sustau.db.lock")).unwrap();
    lock.try_lock().unwrap();
    let junk = b"this is not a database, just some bytes that happen to be here".repeat(100);
    std::fs::write(&db, &junk).unwrap();
    std::fs::write(t.0.join("sustau.db-wal"), b"old wal").unwrap();
    std::fs::write(t.0.join("sustau.db-shm"), b"old shm").unwrap();

    let o = Opened::at(&db, launch_day());
    let broken = t.0.join("sustau.db.broken-2026-12-07");
    match &o.problem {
        Some(Problem::FreshAfterDamage { broken: b, .. }) => assert_eq!(b, &broken),
        other => panic!("{other:?}"),
    }
    // nothing deleted: the file and its -wal and -shm moved together, as they were
    assert_eq!(std::fs::read(&broken).unwrap(), junk);
    assert_eq!(std::fs::read(t.0.join("sustau.db.broken-2026-12-07-wal")).unwrap(), b"old wal");
    assert_eq!(std::fs::read(t.0.join("sustau.db.broken-2026-12-07-shm")).unwrap(), b"old shm");
    // a fresh file, with the defaults
    let h = o.history.as_ref().expect("a fresh file");
    assert_eq!(h.path(), db);
    assert_eq!(user_version(h), SCHEMA_VERSION);
    assert_eq!(h.kv_get("settings"), None);
    assert_eq!(o.settings(), crate::Settings::default());
    // the lock is the same file and still held
    let again = std::fs::OpenOptions::new().write(true).open(t.0.join("sustau.db.lock")).unwrap();
    assert!(matches!(again.try_lock(), Err(std::fs::TryLockError::WouldBlock)), "the lock still holds");

    // damaged again the same day: the next free name, and the first copy is left alone
    drop(o);
    std::fs::write(&db, &junk).unwrap();
    let o = Opened::at(&db, launch_day());
    assert!(
        matches!(&o.problem, Some(Problem::FreshAfterDamage { broken: b, .. }) if *b == t.0.join("sustau.db.broken-2026-12-07-2"))
    );
    assert_eq!(std::fs::read(&broken).unwrap(), junk);
    assert_eq!(
        listing(&t.0),
        [
            "sustau.db",
            "sustau.db-shm",
            "sustau.db-wal",
            "sustau.db.broken-2026-12-07",
            "sustau.db.broken-2026-12-07-2",
            "sustau.db.broken-2026-12-07-shm",
            "sustau.db.broken-2026-12-07-wal",
            "sustau.db.lock",
        ]
    );
}

/// Proves HIS-9 AC1.
#[test]
fn a_file_with_damaged_pages_is_set_aside_with_its_wal() {
    let t = launch_dir("pages");
    let (src, db) = (t.0.join("src"), t.0.join("sustau.db"));
    {
        // a run that crashed: the last writes are still in the -wal (copied while it was open)
        let h = History::open(src.join("sustau.db")).unwrap();
        let now = now_ms();
        for i in 0..2000 {
            h.add_event(now - i * 1000, Event::Snoozed { minutes: 5 }).unwrap();
        }
        h.conn().execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
        h.add_event(now, Event::Paused).unwrap();
        for f in ["", "-wal", "-shm"] {
            std::fs::copy(src.join(format!("sustau.db{f}")), t.0.join(format!("sustau.db{f}"))).unwrap();
        }
    }
    std::fs::remove_dir_all(&src).unwrap();
    let mut bytes = std::fs::read(&db).unwrap();
    assert!(bytes.len() > 8 * 4096, "several pages");
    // the SQLite header is fine; pages in the middle are not
    for b in &mut bytes[3 * 4096..6 * 4096] {
        *b = 0xA5;
    }
    std::fs::write(&db, &bytes).unwrap();
    let wal = std::fs::read(t.0.join("sustau.db-wal")).unwrap();
    assert!(!wal.is_empty());

    let o = Opened::at(&db, launch_day());
    assert!(matches!(&o.problem, Some(Problem::FreshAfterDamage { .. })), "{:?}", o.problem);
    assert_eq!(std::fs::read(t.0.join("sustau.db.broken-2026-12-07")).unwrap(), bytes);
    assert_eq!(std::fs::read(t.0.join("sustau.db.broken-2026-12-07-wal")).unwrap(), wal, "the -wal is kept as it was");
    assert_eq!(count(o.history.as_ref().unwrap(), "events"), 0);
}

/// A healthy file is never set aside: an empty one, a v1 one and one in use open as before.
/// Proves HIS-9 AC1.
#[test]
fn a_healthy_file_is_never_set_aside() {
    // empty (0 bytes) is a valid, empty database
    let t = launch_dir("empty");
    let db = t.0.join("sustau.db");
    std::fs::write(&db, b"").unwrap();
    let o = Opened::at(&db, launch_day());
    assert_eq!(o.problem, None);
    assert_eq!(user_version(o.history.as_ref().unwrap()), SCHEMA_VERSION);

    // a v1 file (before break types) keeps its rows and settings, and is brought up to date
    let t = launch_dir("v1");
    let db = t.0.join("sustau.db");
    {
        let c = Connection::open(&db).unwrap();
        c.execute_batch(&format!("{SCHEMA_V1} PRAGMA user_version = 1;")).unwrap();
        c.execute(
            "INSERT INTO segments(day,start_ms,end_ms,kind,break_kind,outcome) VALUES('2026-03-10',1,2,'break','short','completed')",
            [],
        )
        .unwrap();
        c.execute("INSERT INTO kv(key,value) VALUES('settings','{\"shortEvery\":25}')", []).unwrap();
    }
    let o = Opened::at(&db, launch_day());
    assert_eq!(o.problem, None);
    let h = o.history.as_ref().unwrap();
    assert_eq!((user_version(h), count(h, "segments")), (SCHEMA_VERSION, 1));
    assert_eq!(o.settings().short_every_secs, 25 * 60, "old settings load unchanged");

    // one in use, reopened
    drop(o);
    let o = Opened::at(&db, launch_day());
    assert_eq!(o.problem, None);
    assert_eq!(listing(&t.0).iter().filter(|f| f.contains("broken")).count(), 0);
}

/// Proves HIS-9 AC2.
#[test]
fn a_folder_that_cannot_be_written_leaves_breaks_running_on_the_defaults() {
    use crate::engine::{Effect, sim::Sim};
    // the folder can't be made: something that isn't a folder is in its place
    let t = launch_dir("nofolder");
    std::fs::write(t.0.join("Application Support"), b"a file").unwrap();
    let db = t.0.join("Application Support").join("sustau.db");
    let o = Opened::at(&db, launch_day());
    assert!(o.history.is_none());
    assert!(
        matches!(&o.problem, Some(Problem::Unavailable { path, disk_full: false, .. }) if *path == db),
        "{:?}",
        o.problem
    );
    assert_eq!(std::fs::read(t.0.join("Application Support")).unwrap(), b"a file", "left alone");
    let settings = o.settings();
    assert_eq!(settings, crate::Settings::default());
    let mut sim = Sim::new(settings);
    assert!(sim.work_until(21 * 60_000, |e| matches!(e, Effect::PresentBreak(_))), "breaks still come");

    // a folder that may not be written (skipped where permissions don't apply, e.g. as root)
    let t = launch_dir("readonly");
    let dir = t.0.join("ro");
    std::fs::create_dir(&dir).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    }
    if std::fs::write(dir.join("probe"), b"").is_err() {
        let o = Opened::at(&dir.join("sustau.db"), launch_day());
        assert!(o.history.is_none());
        assert!(matches!(&o.problem, Some(Problem::Unavailable { .. })), "{:?}", o.problem);
        assert_eq!(listing(&dir), Vec::<String>::new());
    }
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A file that's there but can't be read is left where it is: only damage sets a file aside.
/// Proves HIS-9 AC2.
#[test]
fn a_file_that_cannot_be_read_is_left_alone() {
    use std::os::unix::fs::PermissionsExt;
    let t = launch_dir("unreadable");
    let db = t.0.join("sustau.db");
    History::open(&db).unwrap().kv_set("settings", r#"{"shortEverySecs":1500}"#).unwrap();
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&db).is_err() {
        let o = Opened::at(&db, launch_day());
        assert!(o.history.is_none());
        assert!(matches!(&o.problem, Some(Problem::Unavailable { .. })), "{:?}", o.problem);
        assert_eq!(listing(&t.0).iter().filter(|f| f.contains("broken")).count(), 0);
    }
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(Opened::at(&db, launch_day()).settings().short_every_secs, 1500, "and opens as before after");
}

/// A write that fails mid-break changes nothing for the break, and the next write is kept again: the engine never
/// waits on the file, and a failure leaves the file usable (the runner logs it and carries on, `runner.rs` `apply`).
/// Proves HIS-9 AC4.
#[test]
fn a_write_that_fails_never_stops_the_break_and_the_next_one_is_kept() {
    use crate::engine::{Effect, sim::Sim};
    let (h, _t) = temp("failing-writes");
    let mut sim = Sim::new(crate::Settings::default());
    let write = |sim: &mut Sim, h: &History| -> (usize, usize) {
        let (mut ok, mut failed) = (0, 0);
        for e in sim.take() {
            if let Effect::Record(r) = e {
                match r.write(h) {
                    Ok(()) => ok += 1,
                    Err(_) => failed += 1,
                }
            }
        }
        (ok, failed)
    };
    assert!(sim.work_until(21 * 60_000, |e| matches!(e, Effect::PresentBreak(_))));
    assert!(write(&mut sim, &h).0 > 0, "the work stretch is written");

    // mid-break the file stops taking writes
    h.conn().pragma_update(None, "query_only", true).unwrap();
    assert!(sim.work_until(60_000, |e| matches!(e, Effect::DismissBreak(_))), "the break ends as usual");
    let (_, failed) = write(&mut sim, &h);
    assert!(failed > 0, "the break's row failed to write");
    assert!(h.checkpoint(&sim.engine.closing(sim.now)).is_err());

    // and the next break comes, whatever the file did
    assert!(sim.work_until(21 * 60_000, |e| matches!(e, Effect::PresentBreak(_))), "the next break comes");
    h.conn().pragma_update(None, "query_only", false).unwrap();
    let (ok, failed) = write(&mut sim, &h);
    assert_eq!(failed, 0);
    assert!(ok > 0, "writes are kept again");
    h.checkpoint(&sim.engine.closing(sim.now)).unwrap();
}
