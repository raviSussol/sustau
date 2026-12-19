# Scheduling

When breaks come: the rhythm of short and long breaks, work hours, pausing, starting a break yourself, and what
survives a restart. Your own break types are in [break-types.md](break-types.md); time away in
[absence.md](absence.md).

## Concepts

- **Active time**: time you're at the Mac (not idle, asleep or locked) while sustau runs (not paused). The rhythm
  counts active time, not clock time.
- **Work stretch**: active time since the last break, taken or natural.
- **Rhythm break**: the short and long breaks sustau starts by itself. Strictness and snooze limits apply to them
  ([discipline.md](discipline.md)).

## Requirements

### SCH-1 · Short breaks
**Scope** v1 · **Default** every 20 min, 20 s

A short break after every *N* minutes of active time, lasting *D*.

**Settings** `shortEverySecs`, `shortForSecs`

**Acceptance**

- **AC1** With the defaults, the break comes after 20 min of active time and ends 20 s later; the next is due 20 min after it. → test `crates/sustau-core/src/engine/tests.rs::twenty_minute_flow`
- **AC2** The interval and length are checked against their limits; a refused change leaves the settings as they were. → test `crates/sustau-core/src/settings.rs::set_validates`
- **AC3** The defaults are 20 min and 20 s. → test `crates/sustau-core/src/settings.rs::defaults_match_the_spec`

### SCH-2 · Long breaks
**Scope** v1 · **Default** on, every 3rd break, 5 min

Every *k*-th break is a long one instead of a short one. Can be turned off.

**Settings** `longOn`, `longEvery`, `longForSecs`

**Acceptance**

- **AC1** Every third break is long; turned off, every break is short. → test `crates/sustau-core/src/engine/tests.rs::every_third_break_is_long`

### SCH-3 · Work hours
**Scope** v1 · **Default** off (always on)

Active days, each with a start and end time; the end can be after midnight. Outside work hours sustau rests ("Off
hours"): no breaks, no reminders. An overnight stretch belongs to the day it started.

- **Same hours every day** (on by default): one From–To for every active day, picked in the Days row.
- **Off:** a row for each day, Monday first, with its own switch and its own From–To, so weekdays can be 09:00–18:00
  and Saturday 10:00–13:00. A day starts with the shared hours; turning *Same hours every day* back on uses the
  shared hours again and keeps each day's own for next time. The active days are the same in both.
- A start equal to its end means all day. Being inside any active day's hours counts, so Friday 22:00–02:00 covers
  early Saturday even when Saturday is off.
- A settings file from before hours per day keeps the same hours every day, unchanged.

**Settings** `workHours`, `workDays`, `workStart`, `workEnd`, `workSameHours`, `workByDay`

**Acceptance**

- **AC1** No breaks outside work hours, including across midnight; an overnight stretch belongs to the day it started. → test `crates/sustau-core/src/engine/tests.rs::work_hours_across_midnight`
- **AC2** With hours per day, an active day is in work hours only within its own hours, and an overnight range still covers the next morning when the next day is off. → test `crates/sustau-core/src/engine/tests.rs::work_hours_per_day`
- **AC3** *Same hours every day* is on by default, also in a settings file from before it, and then every active day uses the shared hours, whatever its own say. → test `crates/sustau-core/src/settings.rs::same_hours_every_day_is_on_by_default_and_in_old_files`
- **AC4** A day without its own hours uses the shared ones; a day's own hours must be `HH:MM`, and are kept while *Same hours every day* is on. → test `crates/sustau-core/src/settings.rs::a_day_without_its_own_hours_uses_the_shared_ones`
- **AC5** Settings › Breaks shows the Days and From–To rows with *Same hours every day* on, and a row for each day with it off, Monday first, with its switch and From–To; a day's switch changes the active days, and its times change only that day. → test `src/surfaces/SettingsPages.test.tsx::Work hours show the Days and From–To rows with the same hours every day, and a row for each day without`

### SCH-4 · Scheduled break types
**Scope** v1 · **Default** none scheduled

A break type can have a clock time and weekdays: sustau reminds you then (TYP-9), and drops rhythm breaks due in
the 10 min before it, so a short break doesn't land just before lunch.

**Acceptance**

- **AC1** At the set time the reminder comes, and a rhythm break due in the 10 min before it is dropped. → test `crates/sustau-core/src/engine/tests.rs::a_scheduled_break_reminds_at_its_time_and_drops_the_rhythm_break_before_it`

### SCH-5 · Start a break now
**Scope** v1

*Take a break now*, *Take a long break now*, any of your break types (TYP-2), and *Custom…*: a one-off length,
not saved (TYP-3).

**Acceptance**

- **AC1** A break can start at any time: a custom length as "Custom break", or a long break, each followed by a full interval. → test `crates/sustau-core/src/engine/tests.rs::breaks_can_start_any_time`

### SCH-6 · Pause
**Scope** v1

Pause for 15 min, 30 min, 1 h, until tomorrow (04:00) or until resumed; it resumes by itself. Nothing is skipped
while paused. Resuming right before a due break still leaves time for the heads-up.

**Acceptance**

- **AC1** A timed pause ends by itself and the count goes on where it was; *Until resumed* lasts until you resume; *Until tomorrow* lasts until 04:00; resuming just before a due break leaves time for the heads-up. → test `crates/sustau-core/src/engine/tests.rs::pause_and_resume`

### SCH-7 · Survives quit, crash and reboot
**Scope** v1

The work stretch, the place in the long-break cycle, a pause and the snooze counts survive a quit, a crash or a
reboot. After a long enough gap the restart counts as a natural break. A crash loses at most a minute of history.

**Acceptance**

- **AC1** After a restart the stretch, the cycle and a pause carry on; after a long gap the stretch starts fresh. → test `crates/sustau-core/src/engine/tests.rs::state_survives_a_restart`
- **AC2** What a crash leaves behind is what a quit would have written. → test `crates/sustau-core/src/engine/tests.rs::the_crash_checkpoint_is_what_a_quit_would_write`
- **AC3** A crash during one of your breaks restores the rhythm after it. → test `crates/sustau-core/src/engine/tests.rs::a_crash_during_your_break_restores_the_rhythm_after_it`
- **AC4** What was open in history at a crash is recovered at the next launch. → test `crates/sustau-core/src/history/tests.rs::what_was_open_is_recovered_after_a_crash`
- **AC5** Restarting the Mac in the middle of a work stretch loses at most a minute of history. → manual

### SCH-8 · Sleep, lock and the screensaver are absence
**Scope** v1

Sleep, a locked screen, the screensaver and display sleep count as time away, with the same rules as being idle
([absence.md](absence.md)). Time the Mac was suspended without saying so counts the same way.

**Acceptance**

- **AC1** A long sleep across the due time brings a welcome back, not a break; a short one pauses the count without resetting it. → test `crates/sustau-core/src/engine/tests.rs::sleep_across_the_due_time`
- **AC2** A gap in time without a sleep notice counts as absence. → test `crates/sustau-core/src/engine/tests.rs::a_gap_in_ticks_counts_as_absence`
- **AC3** Locking the screen for 5 min brings a welcome back on unlocking. → manual

### SCH-9 · Extra rhythms
**Scope** later

More rhythms with their own interval and priority (a 2-minute posture break every 45 min). Not the same as break
types, which you start or schedule at a clock time.
