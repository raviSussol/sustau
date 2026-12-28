# Notifications

All of sustau's pop-ups are its own: glass toasts at the top of the screen, or **cursor pills** (small, following
the mouse, ignoring clicks; shake the mouse to dismiss). Never macOS notifications. One toast at a time; a toast
that can't show waits. Each kind can be turned off.

Toasts described elsewhere: the Smart Pause notice (NOT-3) and the keep-awake warning (NOT-4) in
[smart-pause.md](smart-pause.md); how toasts behave and look in [before-a-break.md](before-a-break.md) (PRE-1,
PRE-1a, PRE-1b, PRE-3).

## Requirements

### NOT-1 · Break heads-up
**Scope** v1 · **Default** on

The heads-up before every rhythm break, as PRE-1 describes.

**Settings** `headsUp`

**Acceptance**

- **AC1** Turned off, the heads-up doesn't show. → test `crates/sustau-core/src/engine/tests.rs::heads_up_and_countdown_follow_settings`

### NOT-2 · Welcome back
**Scope** v1 · **Default** on

"You were away 12 min" · **Fresh start**, closed to keep going (ADB-5); "Welcome back — was that Lunch?" when it
applies (TYP-9a).

**Settings** `notWelcome`

**Acceptance**

- **AC1** After 4 min away the welcome back shows the time away. → test `crates/sustau-core/src/engine/tests.rs::away_4min_is_a_natural_break_with_undo`
- **AC2** Turned off, a natural break is still recorded but nothing shows. → manual

### NOT-5 · Snooze limit
**Scope** v1 · **Default** on

A cursor pill, "No snoozes left today" (in Strict, "Strict mode: breaks can't be snoozed"), when a snooze is refused.

**Settings** `notSnoozeLimit`

**Acceptance**

- **AC1** A refused snooze says why. → test `crates/sustau-core/src/engine/tests.rs::the_heads_up_says_why_it_cant_snooze`
- **AC2** Snoozing with the shortcut with none left shows the pill at the cursor; shaking the mouse dismisses it. → manual

### NOT-6 · Overtime nudge
**Scope** v1.x · **Default** off

A cursor pill: "52 min without a break" (PRE-4).

### NOT-7 · Work-hours greeting
**Scope** v1.x · **Default** off

"Good morning — breaks are on until 6:00 pm", and an end-of-day note.

### NOT-8 · Your break is ready
**Scope** v1 · **Default** on

"Lunch is ready when you are" · **Start** · **In 10 min** · **Skip today**, at a scheduled break's time (TYP-9).

**Acceptance**

- **AC1** The toast comes at the set time and goes after 2 min, leaving the row. → test `crates/sustau-core/src/engine/tests.rs::the_reminder_toast_goes_after_2_minutes_and_the_row_after_an_hour`
