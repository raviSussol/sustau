# Your break types

Breaks that aren't part of the rhythm: lunch, a walk, an errand. Each has its own name and length, so taking one
never means changing the long break. You start them, or accept a reminder at their set time; sustau never forces
one on you, so strictness doesn't apply.

## Requirements

### TYP-1 · Your breaks
**Scope** v1 · **Default** Lunch, Walk, Coffee, Stepping out (TYP-1a)

A list on the Breaks page, below the rhythm. Each type has a **name**, an **icon** (from a small built-in set), a
**length** (a number and a unit, or *Until I'm back*), **when it starts** (*Show the break screen* or *Lock the
Mac*), **keep the Mac awake** (only with the break screen), **counts as a break** in Activity (TYP-8), its own
**messages**, and an optional **schedule** (TYP-9). Types can be added, edited, reordered, turned off and deleted.

**Settings** `breakTypes`

**Acceptance**

- **AC1** Types are checked: a name, a known icon, a length within limits, a valid schedule, no duplicate IDs. → test `crates/sustau-core/src/settings.rs::break_types_are_validated`
- **AC2** A settings file from before break types loads unchanged, with the starting set. → test `crates/sustau-core/src/settings.rs::files_from_before_break_types_load_unchanged`
- **AC3** A type is added, edited, reordered, turned off and deleted on the Breaks page, and the panel's *Break now ▸* follows. → manual

### TYP-1a · The starting set
**Scope** v1

All editable and deletable:
- **Lunch**: 45 min, locks the Mac, not scheduled (when and whether to take lunch is each person's choice; set a
  time and days to get reminders);
- **Walk**: 15 min, break screen;
- **Coffee**: 10 min, break screen;
- **Stepping out**: until I'm back, locks the Mac, counts as away.

**Acceptance**

- **AC1** A new install has exactly these four, as described. → test `crates/sustau-core/src/settings.rs::break_types_start_with_the_spec_set`

### TYP-2 · Starting one
**Scope** v1

From the panel's **Break now ▸** (your types and *Custom…*), the menu-bar item's right-click menu (**Take a break
▸**), or a global shortcut per type (APP-7). A type that's turned off or gone doesn't start.

**Acceptance**

- **AC1** A type that's turned off, or doesn't exist, is refused. → test `crates/sustau-core/src/engine/tests.rs::unknown_or_switched_off_types_dont_start`
- **AC2** Each type can have a shortcut; deleting the type removes it. → test `crates/sustau-core/src/settings.rs::shortcuts_have_defaults_and_follow_your_break_types`
- **AC3** Each type starts from the panel, the right-click menu and its shortcut. → manual

### TYP-3 · Custom…
**Scope** v1

Asks for a length (a number and a unit) and starts a one-off break called "Custom break"; nothing is saved.

**Acceptance**

- **AC1** A custom length starts as "Custom break" and is followed by a full interval. → test `crates/sustau-core/src/engine/tests.rs::breaks_can_start_any_time`

### TYP-4 · Effect on the rhythm
**Scope** v1

Starting one ends the work stretch: the next rhythm break is a full interval after it ends, and the snoozes in a
row start over. If it's at least as long as the long break, the long-break cycle starts over too; otherwise it
counts as a short break in the cycle. It ends a pause.

**Acceptance**

- **AC1** Lunch in the middle of a stretch restarts the stretch and the cycle. → test `crates/sustau-core/src/engine/tests.rs::lunch_mid_stretch_restarts_the_stretch_and_the_cycle`
- **AC2** The next rhythm break comes a full interval after your break ends. → test `crates/sustau-core/src/engine/tests.rs::next_rhythm_break_comes_a_full_interval_after_your_break`
- **AC3** A break as long as the long one restarts the cycle; a shorter one counts as a short break. → test `crates/sustau-core/src/engine/tests.rs::a_break_as_long_as_the_long_one_restarts_the_cycle_a_shorter_one_counts_as_short`
- **AC4** Starting one resets the snoozes and ends a pause. → test `crates/sustau-core/src/engine/tests.rs::starting_your_break_resets_snoozes_and_ends_a_pause`

### TYP-5 · During the break
**Scope** v1

The break screen shows the type's name as its title, its icon and message, and the time left. No skip hold, no
snooze, no strictness: **End break** is always there (the time actually taken is recorded) and **Cancel** in the
first minute (nothing is recorded). *Lock the Mac* types lock right after the screen fades in; locked or asleep
time counts toward the break (ADB-6). *Keep the Mac awake* keeps the display on during the break.

**Acceptance**

- **AC1** Strictness never applies: no skip hold, snooze refused, *End break* works at once and records the time taken. → test `crates/sustau-core/src/engine/tests.rs::strict_mode_never_blocks_your_own_break`
- **AC2** *Cancel* in the first minute records nothing. → test `crates/sustau-core/src/engine/tests.rs::cancel_in_the_first_minute_records_nothing`
- **AC3** A break-screen type doesn't lock, and keeps the Mac awake only if asked. → test `crates/sustau-core/src/engine/tests.rs::a_screen_type_doesnt_lock_and_keeps_awake_only_if_asked`
- **AC4** Quitting during the break keeps the time taken and restarts the stretch. → test `crates/sustau-core/src/engine/tests.rs::quitting_mid_break_keeps_the_time_taken`
- **AC5** The break screen shows the type's name, icon, message and time left; Lunch locks the Mac after the screen fades in. → manual

### TYP-6 · Until I'm back
**Scope** v1

No countdown: the screen shows the time away counting up and **I'm back**. The break ends at your first input
after the Mac was locked, asleep or idle for 60 s, or when you press *I'm back*.

**Acceptance**

- **AC1** The break counts up while you're out and ends at the first input after the lock, not before. → test `crates/sustau-core/src/engine/tests.rs::until_im_back_ends_at_the_first_input_after_a_lock`

### TYP-7 · Back early, back late
**Scope** v1

**Back early**: unlocking shows the break screen with the time left and *End break*. **Back late**: the break keeps
its name until your first input: no welcome back, no separate time away. The end sound plays only if the break
screen was showing, and the next work stretch starts at that first input.

**Acceptance**

- **AC1** Back late, the break is one break up to your first input, with no welcome back; the end sound played only because the screen was showing. → test `crates/sustau-core/src/engine/tests.rs::back_late_is_one_break_with_no_welcome_back`
- **AC2** Back early from Lunch, unlocking shows the break screen with the time left and *End break*. → manual

### TYP-8 · In history
**Scope** v1

Each break is recorded with its type's name. Types that **count as a break** (Lunch, Walk, Coffee) add to breaks
taken; the others (Stepping out) show as time away, still labelled with their name on the timeline. Either way the
work stretch starts over.

**Acceptance**

- **AC1** Your breaks leave no gaps in history and are counted. → test `crates/sustau-core/src/engine/tests.rs::history_with_your_breaks_has_no_gaps_and_counts_them`
- **AC2** A type counts as a break or as time away, as set. → test `crates/sustau-core/src/history/tests.rs::your_breaks_count_as_breaks_or_as_away_time`
- **AC3** Today's summary counts the ones that count as breaks. → test `crates/sustau-core/src/history/tests.rs::today_brief_counts_your_breaks_that_count`

### TYP-9 · Scheduled reminders
**Scope** v1 · **Default** no type scheduled, Lunch included

At a type's set time on its set days, the reminder (NOT-8): "Lunch is ready when you are" · **Start** · **In 10
min** · **Skip today**. The toast stays up to 2 min; then the panel and menu keep a *Lunch is ready · Start* row
for up to 1 h. Smart Pause holds and a running break delay it; outside work hours (SCH-3) or on other days it
doesn't come. *In 10 min* doesn't count against the snooze limits. Taking the type in the hour before its time
counts as today's. Rhythm breaks due in the 10 min before the set time are dropped (SCH-4).

**Acceptance**

- **AC1** The reminder comes at its time and the rhythm break before it is dropped. → test `crates/sustau-core/src/engine/tests.rs::a_scheduled_break_reminds_at_its_time_and_drops_the_rhythm_break_before_it`
- **AC2** The toast goes after 2 min and the row after an hour. → test `crates/sustau-core/src/engine/tests.rs::the_reminder_toast_goes_after_2_minutes_and_the_row_after_an_hour`
- **AC3** Dismissing the toast keeps the row, and the rhythm goes on. → test `crates/sustau-core/src/engine/tests.rs::dismissing_the_reminder_keeps_the_row_and_lets_the_rhythm_go_on`
- **AC4** A call or a running break holds the reminder until it's over. → test `crates/sustau-core/src/engine/tests.rs::a_call_or_a_running_break_holds_the_reminder`
- **AC5** Taking it within the hour before its time counts as today's; earlier, the reminder still comes. → test `crates/sustau-core/src/engine/tests.rs::starting_it_within_an_hour_before_counts_as_todays`
- **AC6** Nothing comes outside work hours or on other days. → test `crates/sustau-core/src/engine/tests.rs::nothing_fires_outside_work_hours_or_on_other_days`
- **AC7** *Skip today* and a pending reminder survive a restart. → test `crates/sustau-core/src/engine/tests.rs::skip_today_and_a_pending_reminder_survive_a_restart`
- **AC8** State saved before schedules existed loads. → test `crates/sustau-core/src/engine/tests.rs::saved_state_from_before_schedules_loads`

### TYP-9a · Away at the set time
**Scope** v1

If you were away at the set time and come back within the hour, and your absence covered the type's length, the
welcome back becomes "Welcome back — was that Lunch?" · **Yes** (recorded as Lunch) · **No** (a natural break). If
the absence was shorter, the reminder shows on your return.

**Acceptance**

- **AC1** Away at lunch time for long enough, the welcome back asks "was that Lunch?"; Yes records Lunch, No a natural break. → test `crates/sustau-core/src/engine/tests.rs::away_at_lunch_time_asks_was_that_lunch`

### TYP-10 · Label a break afterwards
**Scope** v1.x

The welcome back offers **Label ▾** with your types, to name a natural break.

### TYP-11 · Time per type
**Scope** v1.x

This week shows time per break type ("Lunch 3 h 45 min this week").
