# Persistence and robustness

Implements [history](../product/history.md), SCH-7 and NFR-2. Code: `crates/sustau-core/src/history/` (schema,
writes, recovery, `launch.rs`, `stats.rs`), `crates/sustau-core/src/settings.rs`, `src-tauri/src/runner.rs`.

## One SQLite file

- **Where:** `<app data dir>/sustau.db` (macOS `~/Library/Application Support/<bundle id>/`, Windows
  `%APPDATA%\<bundle id>\`). Local only: no account, no cloud, no telemetry (NFR-3). Shown on the Data & privacy
  page with *Show in Finder*.
- **Engine:** `rusqlite` with the bundled SQLite (the same version on every OS), `journal_mode=WAL`,
  `synchronous=NORMAL`: a crash can lose the last commit, never corrupt the file. One connection behind a mutex;
  writes are a few an hour.
- **Why not JSON files:** history needs range queries (a day, a week, an hour-of-day heatmap), atomic writes and
  migrations. Settings live in the same file, so there's one thing to back up or delete.

## Schema

Version 2 (`PRAGMA user_version = 2`).

| Table | Columns | Meaning |
|---|---|---|
| `segments` | `id, day, start_ms, end_ms, kind, break_kind, outcome, reason, demo, label, type_id, counts` | Intervals. `kind` ∈ work · break · away · held · paused. Breaks carry `break_kind` (short, long, own) and `outcome` (completed, skipped); held carries `reason` (call, video, fullscreen; a chosen app is fullscreen). Own breaks carry `label` (the type's name when recorded), `type_id` (`NULL` for a custom break) and `counts` (0 or 1, copied from the type). Index `(day, start_ms)` |
| `events` | `id, day, ts_ms, kind, meta, demo` | Points: snoozed (minutes), paused, resumed, natural_break, app_start, skip_rejected… |
| `kv` | `key, value` | `settings` (JSON, merged over the defaults so new settings get theirs), `engine` (saved engine state, [engine.md](engine.md#saved-state)), `open` (the crash checkpoint; an older `open_work` is still recovered), `deleted_at` (the last *Delete all history*), `login_item` (registered once), `demo_seeded`, `keepAwakeSeen` (NOT-4); APP-14's `updateCheckedAt` (the last check, epoch ms, whatever its answer), `updateLatest` (the newest published version seen), `updateTold` (the last version the toast told), and APP-10's `updateInstallable` (`1` when `updateLatest`'s release has an update archive) and `launchedVersion` (the version that last launched) |

- Times are UTC epoch ms. `day` is the **local** date the row belongs to, the day starting at **04:00**, so a
  late-night session counts toward the evening it began. A segment that crosses 04:00 is split into two rows.
- `demo = 1` marks generated sample rows; *Remove sample data* deletes exactly those.
- Renaming, changing or deleting a break type never rewrites the past.

**Migrations.** `user_version` gates ordered `ALTER`/`CREATE` steps, each run in one transaction at open; never
destructive. v1 → v2 adds `label TEXT`, `type_id TEXT`, `counts INTEGER` (all nullable); old rows read as before
(`NULL` counts = a rhythm break). A daily rollup table isn't needed at this size; add one only if week queries take
more than about 5 ms.

## Settings values

Every duration is stored in **seconds** (`shortEverySecs`, `shortForSecs`, `longForSecs`, `maxHoldSecs`,
`headsUpLead`, …). The UI shows each as a number and a unit the user picks (sec, min, hr; the interval min or hr
only) and also takes typed times such as `90s` or `1.5h`; − and + (and ↑ ↓) step one unit, or 5 s in seconds,
landing on whole steps. Older files used minutes under `shortEvery`, `longFor`, `maxHold`; `Settings::from_json`
converts them on load. Ranges are guard rails only (`settings::LIMITS`, served by `get_limits` so the controls clamp
exactly as Rust validates): interval 1 min–24 h, short breaks 5 s–1 h, long breaks 5 s–4 h, break types and
*Custom…* 1 min–4 h, long every 2–100 breaks, heads-up 5 s–1 h, max hold up to 24 h, snoozes 0–100 (0 = no limit).

## A new day, a restart, a crash

- **New day:** nothing moves. Rows get the new `day`; *Today* filters on it. Daily counters (the snooze limit, the
  breaks chip) come from today's rows, so they reset at 04:00 by construction.
- **Retention:** `keepHistory` (`three-months` · `year` · `forever`, the default; calendar months back from today)
  deletes the days before it at launch, at each new day and at once when the setting changes. Shortening it asks
  first when days would go ("4 days from before 6 September 2026 will be deleted now"). `History::prune` then
  `VACUUM`s.
- **Restart (SCH-7):** settings and history are read back; the engine's saved state is restored
  ([engine.md](engine.md#saved-state)).
- **Crash or force quit:** `Engine::closing` gives the rows a quit would write now: the open interval (work, call or
  video, away, paused), a running break (a rhythm break as skipped, one of yours as the time taken) and a natural
  break still in its undo window, each ending now. The runner checkpoints them to `kv.open` every 60 s and whenever
  they change; at launch `History::recover` writes them, so at most a minute is lost. The saved engine state is
  what a quit would leave, so a crash restores the same as a quit at the last checkpoint. A clean quit writes
  everything and clears the checkpoint.
- **Sleep, lock and idle** close the work stretch when they begin, so time asleep never counts as screen time.

## Size, delete, export

- About 30 rows a working day: a few MB a year.
- *Delete all history* (HIS-6, asks first) empties both tables, `VACUUM`s, and keeps settings and the engine's
  state. It notes when (`kv.deleted_at`): nothing from before it is written again, so the stretch open at the time
  is recorded from the delete on, also after a restart.
- Export is HIS-7 (v1.x).
- **Stats** are computed in Rust (`stats.rs`: `day_stats(offset)`, `week_stats(offset)`, `info()`). The UI gets
  finished numbers and short insight sentences, not rows.

## When the file can't be used

HIS-9. `history/launch.rs` (`Opened::at`), called from `main.rs` `open_history` once the single-instance lock is
held.

- **Damaged:** a non-empty file without the SQLite header, or one whose `PRAGMA quick_check(1)` (every page; a few
  ms for a few MB) finds a problem, or one SQLite calls *not a database* or *corrupt* as it opens. It's renamed, with
  its `-wal` and `-shm`, to the first free `<name>.broken-<YYYY-MM-DD>` (then `-2`, `-3`…; the local date), and a
  fresh file is opened with the defaults. The side files move first, so a `-wal` is never read into the fresh file.
  Nothing is deleted, and the lock file is left alone.
- **Checked read-only:** SQLite deletes a `-wal` and `-shm` it can't use when a read-write connection to a damaged
  file closes, and those may hold the last writes. So the header and `quick_check` are read before the real open,
  on a read-only connection, which leaves them alone.
- **Anything else** (the folder can't be made or written, no permission, the disk full, the file busy or
  unreadable): nothing is moved and sustau runs with `history: None` on the default settings for this run; the next
  launch tries again. Setting a damaged file aside that fails counts as this too.
- **Tell:** the outcome (`fresh-after-damage` with the set-aside path, or `unavailable` with the path and whether the
  disk is full) goes to the state. The stage shows it once as the `history` toast ([stage.md](stage.md)),
  `data_info` carries it as `problem` for Data & privacy, and `reveal_data` shows the set-aside file or, with no
  history, the nearest folder that's there ([ipc.md](ipc.md)).
- **Writes while running** log and carry on (`let _ =` / `eprintln!` around every write); the engine never waits on
  the file, and a failed write leaves it usable, so the next one is kept. The checkpoint and saved state are written
  again on the next change, so a failed write loses at most that one.
- **Hand tests:** `SUSTAU_FAST=1` damages only `sustau-fast.db`; debug builds take `SUSTAU_DATA_DIR=<folder>` for a
  folder that can't be written. Release builds ignore it.

## Robustness

- **Never leave screens covered** (NFR-2): Swift surfaces keep their own deadline, independent of Rust
  ([native-macos.md](native-macos.md#surfaces)). Quitting hides the break screen and drops keep-awake. No separate
  watchdog thread: the Swift deadline already covers a stalled engine.
- **Single instance:** an exclusive `flock` on `<history file>.lock`, taken before the file is opened; a second
  sustau on the same file quits at once. The rule is one engine per history file, so `SUSTAU_FAST`'s own file runs
  beside the real app, and the OS releases the lock if the process dies. A second open of the `.app` never gets
  that far (LaunchServices hands it to the running one). Chosen over `tauri-plugin-single-instance`, which is per
  bundle id and would block the fast profile.
- **Logging:** stdout and stderr with `[area]` prefixes (`SUSTAU_TRACE=1` adds every engine decision) and the Debug
  page's last 40 lines. No log file yet; add one when colleagues need to send logs.

### Launch at login

APP-6. `SMAppService.mainApp` in Swift (`LoginItem.swift`), not a LaunchAgent. macOS keeps the truth (the item can be
turned off in System Settings › General › Login Items), so `launchAtLogin` follows its status at launch and whenever the
General page shows. sustau registers itself once, on its first launch from an `.app` (not with `SUSTAU_FAST`), and
`kv.login_item` remembers that. *Needs approval* shows *Open Login Items*. A bare binary (debug build) has no login
item: the toggle is disabled and the setting left alone. After an update (APP-10) the new copy may not be the registered
one: on its first launch at a new version, if `launchAtLogin` is on and macOS has no login item for this copy (its
status is *off*, not registered, or *not found*), sustau registers again (`kv.launchedVersion`; a copy from before it
was kept counts as a new version). A status of *needs approval*, or the setting off, is your choice and is left alone.

### Global shortcuts

APP-7. Carbon hot keys (`HotKeys.swift`, `sm_set_shortcuts`; no permission), sharing one handler with the toast's
Esc; it answers only its own keys and passes the rest on.

- **Defaults** (`shortcut::DEFAULTS`): ⌃⌥B break, ⌃⌥P pause, ⌃⌥S snooze 5 min, ⌃⌥M panel. ⌃⌥ letters are usually
  free of window managers; ⌃⌥Space is macOS's input-source switch.
- **Stored** as `shortcuts: {action → "ctrl+alt+KeyB"}`: modifiers plus `KeyboardEvent.code`, the physical key, so a
  layout change doesn't break them (labels are the US ones). The setting keeps only changes, `""` = removed, so
  `shortcut::in_use` = defaults + changes, and files saved before the defaults existed get them.
- **Checks** (`sustau_core::shortcut`): ⌘, ⌃ or ⌥ needed except on F-keys; Escape reserved; each key once; actions
  `break`, `pause`, `snooze5`, `panel`, `type:<id>`. Deleting a break type drops its shortcut; a type turned off
  keeps it unregistered.
- While the General page records, the shortcuts are released so a press records instead of firing.
- Carbon reports a clash with another app's hot key (shown on the row), but not with macOS's own shortcuts (⌘Space
  "registers" and Spotlight still wins).
