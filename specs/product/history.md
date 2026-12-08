# History and activity

What sustau remembers, and what it shows you about your days. Everything stays on the Mac.

## Requirements

### HIS-1 · What's recorded
**Scope** v1

Stretches of time and events, locally: work, breaks (short, long, or your break type by name; taken or skipped),
time away, held (call, video, full screen), paused; snoozes, pause and resume, natural breaks, app start. Days start
at 04:00, and a stretch across 04:00 is split there. It survives restarts; a crash loses at most a minute
(SCH-7). Files from earlier versions open unchanged.

**Acceptance**

- **AC1** History rows never overlap. → test `crates/sustau-core/src/engine/tests.rs::history_rows_dont_overlap_and_can_be_written`
- **AC2** A day starts at 04:00. → test `crates/sustau-core/src/time.rs::day_starts_at_four`
- **AC3** A stretch across 04:00 is split there. → test `crates/sustau-core/src/history/tests.rs::segments_split_at_the_four_am_day_start`
- **AC4** History and settings survive closing and reopening the file. → test `crates/sustau-core/src/history/tests.rs::history_and_settings_survive_reopen`
- **AC5** The file is versioned and written safely (write-ahead log). → test `crates/sustau-core/src/history/tests.rs::schema_is_versioned_and_wal`
- **AC6** A file from the first version opens unchanged. → test `crates/sustau-core/src/history/tests.rs::a_v1_file_opens_unchanged`
- **AC7** A crash checkpoint written by an earlier version is still recovered. → test `crates/sustau-core/src/history/tests.rs::an_old_open_work_checkpoint_is_still_recovered`

### HIS-2 · Today in the panel
**Scope** v1

The panel's chips show today's screen time and breaks taken; clicking them opens Activity.

**Acceptance**

- **AC1** Today's summary counts screen time and the breaks taken. → test `crates/sustau-core/src/history/tests.rs::today_brief_counts_screen_time_and_taken_breaks`
- **AC2** Clicking each chip opens Today or This week. → manual

### HIS-3 · Today
**Scope** v1

Any day (‹ › to step back): tiles (screen time, breaks taken / skipped / snoozed, the longest stretch without a
real break and the typical one, breaks kept %), a timeline of the day (working, call or video, break, skipped; gaps
are time away; your break types labelled by name; a "now" marker), the list of breaks, and short notes ("3 of your
4 skips were in the afternoon").

**Acceptance**

- **AC1** The longest stretch doesn't end at a skipped break. → test `crates/sustau-core/src/history/tests.rs::stretch_ignores_skipped_breaks`
- **AC2** A seeded week of sample history feeds the pages and can be removed. → test `crates/sustau-core/src/history/tests.rs::demo_seed_feeds_stats_and_is_removable`
- **AC3** With sample history, Today shows every tile, the timeline, every break of the day and the notes; ‹ › steps through days. → manual

### HIS-4 · This week
**Scope** v1

Any week (‹ › for earlier ones): tiles (screen time a day, breaks kept, the longest stretch, time in calls),
screen-time columns, taken-vs-skipped columns, an hour × day heatmap of when you're at the screen, and pattern
notes (when you skip most, the steadiest day, the longest stretch).

**Acceptance**

- **AC1** With sample history, This week shows every tile, chart and note; ‹ › steps through weeks. → manual

### HIS-5 · Readable charts
**Scope** v1

Every chart has hover tooltips, keyboard focus (saying what hover says) and a **Table** view. Colours are checked
for colour blindness. No dual axes.

**Acceptance**

- **AC1** Each chart shows tooltips on hover and on keyboard focus, and its Table view shows the same numbers. → manual

### HIS-6 · Data & privacy
**Scope** v1 · **Default** keep forever

The file's location (*Show in Finder*); days, records and size; **Delete all history** (asks first; settings stay;
the open stretch restarts at the delete); **Keep history for** 3 months, 1 year or forever: older days go at launch
and each morning, and at once when shortened, after saying how many days will go.

**Settings** `keepHistory`

**Acceptance**

- **AC1** Delete all empties history, keeps the settings and cuts the open stretch at the delete. → test `crates/sustau-core/src/history/tests.rs::delete_all_empties_history_keeps_settings_and_cuts_the_open_stretch`
- **AC2** Keeping history for a time deletes the days before the first kept one. → test `crates/sustau-core/src/history/tests.rs::prune_deletes_the_days_before_the_first_kept_one`
- **AC3** History is kept forever unless you say otherwise. → test `crates/sustau-core/src/settings.rs::history_is_kept_forever_unless_you_say_otherwise`
- **AC4** Shortening *Keep history for* asks first and says how many days will go. → manual

### HIS-9 · When the history file can't be used
**Scope** v1

Breaks never depend on the history file. If the file is damaged, sustau sets it aside beside the new one as
`sustau.db.broken-<date>` and starts a fresh file, so settings and history are kept again from then on; the old file
is never deleted. If the folder can't be written (the disk is full, or permissions), sustau runs on the default
settings and keeps nothing until it can. Either way it says so once, in a toast at launch, and Data & privacy shows
the problem with *Show in Finder*. A write that fails later is logged and retried with the next one; it never stops
a break.

**Acceptance**

- **AC1** A damaged file is renamed `sustau.db.broken-<date>` and a fresh one created with the defaults; nothing is deleted. → test `crates/sustau-core/src/history/tests.rs::a_damaged_file_is_set_aside_and_a_fresh_one_started_with_the_defaults`
- **AC2** A folder that can't be written leaves breaks running on the default settings. → test `crates/sustau-core/src/history/tests.rs::a_folder_that_cannot_be_written_leaves_breaks_running_on_the_defaults`
- **AC3** Either case shows one toast at launch saying what happened, and Data & privacy shows it with *Show in Finder*. → manual
- **AC4** A write that fails while running is logged, and the break in progress carries on. → test `crates/sustau-core/src/history/tests.rs::a_write_that_fails_never_stops_the_break_and_the_next_one_is_kept`

### HIS-7 · Export
**Scope** v1.x

Export history as CSV (stretches and events) and the settings as JSON.

### HIS-8 · Month view and trends
**Scope** v1.x

A month view, trends ("skipping less than last week"), a gentle score.
