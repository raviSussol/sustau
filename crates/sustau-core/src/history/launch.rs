//! HIS-9: opening the history file at launch when it can't be used. A damaged file is set aside beside the new one
//! (`sustau.db.broken-<date>`, with its `-wal` and `-shm`) and a fresh file started; a file that can't be opened
//! or written for any other reason (the folder, permissions, a full disk) leaves sustau running with no history.
//! Nothing is ever deleted. Design: `specs/design/persistence.md`, "When the file can't be used".

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use rusqlite::{Connection, ErrorCode, OpenFlags};
use serde::Serialize;

use super::History;
use crate::Settings;

/// What went wrong with the history file at launch, for the toast and the Data & privacy page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Problem {
    /// The file wasn't a usable database: it is now `broken`, and a fresh file was started in its place.
    FreshAfterDamage { broken: PathBuf, error: String },
    /// The file couldn't be opened or written: nothing is kept this run.
    Unavailable { path: PathBuf, disk_full: bool, error: String },
}

/// The history file as launch found it.
pub struct Opened {
    /// `None`: no history this run (breaks still run, on the default settings).
    pub history: Option<History>,
    pub problem: Option<Problem>,
}

impl Opened {
    /// Open the history file at `path`, setting it aside first if it's damaged (`today` names the copy).
    pub fn at(path: &Path, today: NaiveDate) -> Opened {
        // Checked before a read-write open: SQLite deletes a `-wal` and `-shm` it can't use when such a connection
        // closes, and those may hold the last of your history.
        let damage = match damaged(path) {
            Some(why) => why,
            None => match History::open(path) {
                Ok(h) => return Opened { history: Some(h), problem: None },
                Err(e) if is_damage(&e) => e.to_string(),
                Err(e) => return Opened::unavailable(path, &e),
            },
        };
        let broken = match set_aside(path, today) {
            Ok(b) => b,
            Err(e) => {
                return Opened {
                    history: None,
                    problem: Some(Problem::Unavailable {
                        path: path.into(),
                        disk_full: false,
                        error: format!("{damage}; setting it aside failed: {e}"),
                    }),
                };
            }
        };
        match History::open(path) {
            Ok(h) => Opened { history: Some(h), problem: Some(Problem::FreshAfterDamage { broken, error: damage }) },
            Err(e) => Opened::unavailable(path, &e),
        }
    }

    /// There's no data folder at all (the OS wouldn't say where it is).
    pub fn nowhere(error: String) -> Opened {
        Opened { history: None, problem: Some(Problem::Unavailable { path: PathBuf::new(), disk_full: false, error }) }
    }

    fn unavailable(path: &Path, e: &rusqlite::Error) -> Opened {
        let disk_full = e.sqlite_error_code() == Some(ErrorCode::DiskFull);
        Opened {
            history: None,
            problem: Some(Problem::Unavailable { path: path.into(), disk_full, error: e.to_string() }),
        }
    }

    /// The saved settings, or the defaults when there's no file to read them from.
    pub fn settings(&self) -> Settings {
        self.history.as_ref().map(History::settings).unwrap_or_default()
    }
}

/// What's wrong with the file at `path`, if it's damaged; `None` if it's fine, missing, or can't be read (that's
/// for the read-write open to report). Reads only: the header, then `PRAGMA quick_check` (every page, a few ms for
/// a few MB, stopping at the first problem) on a read-only connection, which leaves the `-wal` and `-shm` alone.
fn damaged(path: &Path) -> Option<String> {
    let mut head = Vec::with_capacity(100);
    std::fs::File::open(path).ok()?.take(100).read_to_end(&mut head).ok()?;
    if head.is_empty() {
        return None; // an empty file is an empty database
    }
    if head.len() < 100 || !head.starts_with(b"SQLite format 3\0") {
        return Some("not a database".into());
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags).ok()?;
    match conn.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0)) {
        Ok(first) if first == "ok" => None,
        Ok(first) => Some(format!("quick_check: {first}")),
        Err(e) if is_damage(&e) => Some(e.to_string()),
        Err(_) => None,
    }
}

/// Only a file SQLite says is not a database, or damaged, is set aside: a file that's busy, locked, unreadable or
/// on a full disk is left exactly where it is.
fn is_damage(e: &rusqlite::Error) -> bool {
    matches!(e.sqlite_error_code(), Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt))
}

/// `<path><suffix>`, e.g. `sustau.db-wal`.
fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = OsString::from(p.as_os_str());
    s.push(suffix);
    s.into()
}

const SIDE: [&str; 2] = ["-wal", "-shm"];

/// Rename the file and its `-wal` and `-shm` to the first free `<name>.broken-<today>` (then `-2`, `-3`…).
/// The side files go first: a `-wal` left behind would be read into the fresh file.
fn set_aside(path: &Path, today: NaiveDate) -> std::io::Result<PathBuf> {
    let taken = |t: &Path| t.exists() || SIDE.iter().any(|s| with_suffix(t, s).exists());
    let target = (1..)
        .map(|n| {
            let mut name = with_suffix(path, &format!(".broken-{today}"));
            if n > 1 {
                name = with_suffix(&name, &format!("-{n}"));
            }
            name
        })
        .find(|t| !taken(t))
        .expect("an unused name");
    for s in SIDE {
        let from = with_suffix(path, s);
        if from.exists() {
            std::fs::rename(&from, with_suffix(&target, s))?;
        }
    }
    std::fs::rename(path, &target)?;
    Ok(target)
}
