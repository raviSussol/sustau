//! Local history: one SQLite file (WAL) in the app's data folder. Append-only facts; stats are computed on read.
//!
//! - `segments`: intervals of time (work, break, away, held, paused), split at day boundaries. Your own
//!   breaks (Lunch, Walk…) are `break` rows with `break_kind = 'own'`, their name in `label` and whether they
//!   count as a break in `counts` (schema v2).
//! - `events`: point facts (snoozed, skipped, natural break, paused, resumed, app start…).
//! - `kv`: settings JSON and other small state (e.g. the open-work checkpoint).
//!
//! Design: `specs/design/persistence.md`.

mod demo;
mod launch;
mod stats;

pub use launch::{Opened, Problem};

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard};

use chrono::{Duration, NaiveDate};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::time::{day_of, day_start_ms, now_ms};

pub use rusqlite::Error;
pub type Result<T> = rusqlite::Result<T>;

/// Current schema version (`PRAGMA user_version`). Add a step to [`migrate`] when bumping it.
pub const SCHEMA_VERSION: i64 = 2;

const SCHEMA_V1: &str = "
CREATE TABLE IF NOT EXISTS segments(
  id INTEGER PRIMARY KEY,
  day TEXT NOT NULL,                 -- local day (starts 04:00), YYYY-MM-DD
  start_ms INTEGER NOT NULL, end_ms INTEGER NOT NULL,
  kind TEXT NOT NULL,                -- work | break | away | held | paused
  break_kind TEXT,                   -- short | long              (kind = break)
  outcome TEXT,                      -- completed | skipped       (kind = break)
  reason TEXT,                       -- call | video | fullscreen (kind = held)
  demo INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS segments_day ON segments(day, start_ms);
CREATE TABLE IF NOT EXISTS events(
  id INTEGER PRIMARY KEY, day TEXT NOT NULL, ts_ms INTEGER NOT NULL,
  kind TEXT NOT NULL,                -- snoozed | skipped | natural_break | paused | resumed | app_start
  meta TEXT, demo INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS events_day ON events(day, ts_ms);
CREATE TABLE IF NOT EXISTS kv(key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

/// v2 (break types, specs/design/engine.md): nullable columns, so v1 rows read as before.
const SCHEMA_V2: &str = "
ALTER TABLE segments ADD COLUMN label TEXT;      -- your break's name at the time   (break_kind = own)
ALTER TABLE segments ADD COLUMN type_id TEXT;    -- its type's id; NULL = a custom break
ALTER TABLE segments ADD COLUMN counts INTEGER;  -- 1 = counts as a break, 0 = away time
";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BreakKind {
    Short,
    Long,
    /// One of your break types, or a custom break (TYP).
    Own,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Completed,
    Skipped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HoldReason {
    Call,
    Video,
    Fullscreen,
}

/// What a stretch of time was. (Serialised only for the crash checkpoint, `kv.open`.)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Segment {
    Work,
    /// A rhythm break (short or long).
    Break {
        kind: BreakKind,
        outcome: Outcome,
    },
    /// One of your break types, or a custom one: always the time actually taken (TYP-5, TYP-8).
    Own(OwnBreak),
    Away,
    Held(HoldReason),
    Paused,
}

/// Your own break as history keeps it: a snapshot, so renaming or deleting the type never rewrites the past.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnBreak {
    /// `None` = a custom break (TYP-3).
    pub type_id: Option<String>,
    pub label: String,
    /// Counts as a break taken; otherwise it is away time (TYP-8).
    pub counts: bool,
}

/// A point in time worth remembering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Event {
    Snoozed {
        minutes: u32,
    },
    /// A break skipped before it started (from the heads-up), so it has no segment of its own.
    Skipped,
    NaturalBreak,
    Paused,
    Resumed,
    AppStart,
}

impl BreakKind {
    pub fn as_str(self) -> &'static str {
        match self {
            BreakKind::Short => "short",
            BreakKind::Long => "long",
            BreakKind::Own => "own",
        }
    }
}
impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Completed => "completed",
            Outcome::Skipped => "skipped",
        }
    }
}
impl HoldReason {
    pub fn as_str(self) -> &'static str {
        match self {
            HoldReason::Call => "call",
            HoldReason::Video => "video",
            HoldReason::Fullscreen => "fullscreen",
        }
    }
}

/// A segment's columns.
struct Cols<'a> {
    kind: &'static str,
    break_kind: Option<&'static str>,
    outcome: Option<&'static str>,
    reason: Option<&'static str>,
    label: Option<&'a str>,
    type_id: Option<&'a str>,
    counts: Option<i64>,
}

impl Segment {
    fn columns(&self) -> Cols<'_> {
        let c = |kind| Cols {
            kind,
            break_kind: None,
            outcome: None,
            reason: None,
            label: None,
            type_id: None,
            counts: None,
        };
        match self {
            Segment::Work => c("work"),
            Segment::Break { kind, outcome } => {
                Cols { break_kind: Some(kind.as_str()), outcome: Some(outcome.as_str()), ..c("break") }
            }
            Segment::Own(o) => Cols {
                break_kind: Some(BreakKind::Own.as_str()),
                outcome: Some(Outcome::Completed.as_str()),
                label: Some(&o.label),
                type_id: o.type_id.as_deref(),
                counts: Some(i64::from(o.counts)),
                ..c("break")
            },
            Segment::Away => c("away"),
            Segment::Held(r) => Cols { reason: Some(r.as_str()), ..c("held") },
            Segment::Paused => c("paused"),
        }
    }
}

impl Event {
    /// (kind, meta) columns.
    fn columns(self) -> (&'static str, Option<String>) {
        match self {
            Event::Snoozed { minutes } => ("snoozed", Some(minutes.to_string())),
            Event::Skipped => ("skipped", None),
            Event::NaturalBreak => ("natural_break", None),
            Event::Paused => ("paused", None),
            Event::Resumed => ("resumed", None),
            Event::AppStart => ("app_start", None),
        }
    }
}

/// A row for the history file, as the engine hands it over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Record {
    Segment { start: i64, end: i64, what: Segment },
    Event { at: i64, what: Event },
}

impl Record {
    pub fn write(&self, h: &History) -> Result<()> {
        match self {
            Record::Segment { start, end, what } => h.add_segment(*start, *end, what),
            Record::Event { at, what } => h.add_event(*at, *what),
        }
    }
}

pub struct History {
    conn: Mutex<Connection>,
    path: PathBuf,
    /// HIS-6: when history was last deleted (epoch ms, `kv.deleted_at`). Nothing from before it is written again,
    /// so a stretch that was open at the time starts at the delete.
    floor: AtomicI64,
}

impl History {
    /// Open (or create) the history file and bring its schema up to date.
    pub fn open(path: impl Into<PathBuf>) -> Result<History> {
        let path = path.into();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let conn = Connection::open(&path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        migrate(&conn)?;
        let h = History { conn: Mutex::new(conn), path, floor: AtomicI64::new(0) };
        let floor = h.kv_get("deleted_at").and_then(|v| v.parse().ok()).unwrap_or(0);
        h.floor.store(floor, Ordering::Relaxed);
        Ok(h)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// When history was last deleted (epoch ms; 0 = never): nothing before it is written.
    pub fn floor(&self) -> i64 {
        self.floor.load(Ordering::Relaxed)
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock can't leave SQLite half-written (statements are atomic).
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    // ── key/value ──────────────────────────────────────────────────────────────────────────────────

    pub fn kv_get(&self, key: &str) -> Option<String> {
        self.conn().query_row("SELECT value FROM kv WHERE key=?1", [key], |r| r.get(0)).optional().ok().flatten()
    }

    /// The saved settings, merged over the defaults (an older file gets the settings added since).
    pub fn settings(&self) -> crate::Settings {
        self.kv_get("settings").map(|t| crate::Settings::from_json(&t)).unwrap_or_default()
    }

    pub fn kv_set(&self, key: &str, value: &str) -> Result<()> {
        self.conn().execute(
            "INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ── writes ─────────────────────────────────────────────────────────────────────────────────────

    /// Record an interval. It is split at day boundaries so every row belongs to exactly one day.
    /// The part before the last *Delete all history* is dropped.
    pub fn add_segment(&self, start_ms: i64, end_ms: i64, what: &Segment) -> Result<()> {
        self.insert_segment(start_ms.max(self.floor.load(Ordering::Relaxed)), end_ms, what, false)
    }

    /// An event from before the last *Delete all history* is dropped.
    pub fn add_event(&self, ts_ms: i64, what: Event) -> Result<()> {
        if ts_ms < self.floor.load(Ordering::Relaxed) {
            return Ok(());
        }
        self.insert_event(ts_ms, what, false)
    }

    fn insert_segment(&self, s: i64, e: i64, what: &Segment, demo: bool) -> Result<()> {
        if e <= s {
            return Ok(());
        }
        let col = what.columns();
        let c = self.conn();
        let mut start = s;
        while start < e {
            let d = day_of(start);
            let end = e.min(day_start_ms(d + Duration::days(1)));
            c.execute(
                "INSERT INTO segments(day,start_ms,end_ms,kind,break_kind,outcome,reason,label,type_id,counts,demo)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
                params![
                    d.to_string(),
                    start,
                    end,
                    col.kind,
                    col.break_kind,
                    col.outcome,
                    col.reason,
                    col.label,
                    col.type_id,
                    col.counts,
                    demo as i64
                ],
            )?;
            start = end;
        }
        Ok(())
    }

    fn insert_event(&self, ts: i64, what: Event, demo: bool) -> Result<()> {
        let (kind, meta) = what.columns();
        self.conn().execute(
            "INSERT INTO events(day,ts_ms,kind,meta,demo) VALUES(?1,?2,?3,?4,?5)",
            params![day_of(ts).to_string(), ts, kind, meta, demo as i64],
        )?;
        Ok(())
    }

    // ── crash safety: what a quit would write now ────────────────────────────────────────────────────

    /// Note the rows a quit would write now (the open stretch, a break running, a natural break not yet
    /// written), each ending now. Saved every minute and on every change, so a crash loses at most a minute
    /// (specs/design/persistence.md).
    pub fn checkpoint(&self, rows: &[Record]) -> Result<()> {
        let json = if rows.is_empty() { String::new() } else { serde_json::to_string(rows).unwrap_or_default() };
        self.kv_set("open", &json)
    }

    /// Everything was written properly (a quit); nothing to recover.
    pub fn clear_checkpoint(&self) -> Result<()> {
        self.kv_set("open", "")?;
        self.kv_set("open_work", "")
    }

    /// On launch: write what the previous run left open, up to its last checkpoint. Files from before this
    /// kept only the work stretch (`open_work` = `start,last seen`), which is recovered too.
    /// Returns the recovered seconds of time (events count nothing).
    pub fn recover(&self) -> Result<Option<i64>> {
        let mut rows: Vec<Record> = self.kv_get("open").and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
        if let Some((s, e)) = self.kv_get("open_work").and_then(|v| {
            let (a, b) = v.split_once(',')?;
            Some((a.parse::<i64>().ok()?, b.parse::<i64>().ok()?))
        }) {
            rows.push(Record::Segment { start: s, end: e, what: Segment::Work });
        }
        let mut secs = None;
        for r in &rows {
            if let Record::Segment { start, end, .. } = r
                && *start > 0
                && end > start
            {
                *secs.get_or_insert(0) += (end - start) / 1000;
            }
            r.write(self)?;
        }
        self.clear_checkpoint()?;
        Ok(secs)
    }

    // ── small reads ────────────────────────────────────────────────────────────────────────────────

    /// Today's recorded screen time (s) and breaks taken, for the menu-bar panel chips. Your own breaks count
    /// when their type counts as a break (TYP-8).
    pub fn today_brief(&self) -> (i64, i64) {
        let d = day_of(now_ms()).to_string();
        let c = self.conn();
        let screen = c
            .query_row(
                "SELECT COALESCE(SUM(end_ms-start_ms),0)/1000 FROM segments WHERE day=?1 AND kind IN ('work','held')",
                [&d],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let taken = c
            .query_row(
                "SELECT COUNT(*) FROM segments WHERE day=?1 AND kind='break' AND outcome='completed' AND COALESCE(counts,1)=1",
                [&d],
                |r| r.get(0),
            )
            .unwrap_or(0);
        (screen, taken)
    }

    /// File location, size and row counts for the Data & privacy page.
    pub fn info(&self) -> Value {
        let c = self.conn();
        let q = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0);
        let size: u64 = ["", "-wal", "-shm"]
            .iter()
            .filter_map(|s| std::fs::metadata(format!("{}{s}", self.path.display())).ok())
            .map(|m| m.len())
            .sum();
        let first: Option<String> = c.query_row("SELECT MIN(day) FROM segments", [], |r| r.get(0)).ok().flatten();
        json!({
            "path": self.path.display().to_string(), "bytes": size,
            "segments": q("SELECT COUNT(*) FROM segments"), "events": q("SELECT COUNT(*) FROM events"),
            "days": q("SELECT COUNT(DISTINCT day) FROM segments"),
            "demo": q("SELECT COUNT(*) FROM segments WHERE demo=1") + q("SELECT COUNT(*) FROM events WHERE demo=1"),
            "firstDay": first,
        })
    }

    /// Remove generated sample rows only; real history is untouched.
    pub fn clear_demo(&self) -> Result<()> {
        self.conn().execute_batch(
            "DELETE FROM segments WHERE demo=1; DELETE FROM events WHERE demo=1; VACUUM; PRAGMA wal_checkpoint(TRUNCATE);",
        )
    }

    /// HIS-6, *Keep history for*: how many recorded days fall before `keep_from` (what [`Self::prune`] would delete).
    pub fn days_before(&self, keep_from: NaiveDate) -> i64 {
        self.conn()
            .query_row("SELECT COUNT(DISTINCT day) FROM segments WHERE day < ?1", [keep_from.to_string()], |r| r.get(0))
            .unwrap_or(0)
    }

    /// HIS-6: delete every day before `keep_from` (segments and events, sample rows too). Returns how many days
    /// went; the file is compacted when any did.
    pub fn prune(&self, keep_from: NaiveDate) -> Result<i64> {
        let days = self.days_before(keep_from);
        let d = keep_from.to_string();
        let c = self.conn();
        let rows = c.execute("DELETE FROM segments WHERE day < ?1", [&d])?
            + c.execute("DELETE FROM events WHERE day < ?1", [&d])?;
        if rows > 0 {
            c.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
        }
        Ok(days)
    }

    /// HIS-6: empty both history tables (settings and the engine's saved state are kept). Whatever is still open
    /// (the stretch you're in) is written from now on only.
    pub fn delete_all_history(&self) -> Result<()> {
        let now = now_ms();
        self.conn().execute_batch(
            "DELETE FROM segments; DELETE FROM events; DELETE FROM kv WHERE key IN ('open','open_work','demo_seeded'); VACUUM; PRAGMA wal_checkpoint(TRUNCATE);",
        )?;
        self.kv_set("deleted_at", &now.to_string())?;
        self.floor.store(now, Ordering::Relaxed);
        Ok(())
    }
}

fn migrate(conn: &Connection) -> Result<()> {
    let v: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if v < 1 {
        conn.execute_batch(&format!("BEGIN; {SCHEMA_V1} PRAGMA user_version = 1; COMMIT;"))?;
    }
    if v < 2 {
        conn.execute_batch(&format!("BEGIN; {SCHEMA_V2} PRAGMA user_version = 2; COMMIT;"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
