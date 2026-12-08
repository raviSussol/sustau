# Time away and natural breaks

Stepping away from the Mac is a break too. sustau notices, stops counting, and when you've been away long enough
counts it as a natural break, so the next break doesn't come right after you sit down.

## Concepts

- **Idle**: no keyboard, mouse or trackpad input. Read without a permission.
- **Away**: idle for *P* (60 s), or the Mac asleep, locked or in the screensaver (SCH-8). A hold keeps you present
  (SMP-13).
- **Natural break**: time away of at least *R*, which counts like a break taken.
- *R* = the longer of **Fresh start after** (a setting, 2 min–1 h, default 3 min) and three short breaks.

## Requirements

### ADB-1 · Idle from input
**Scope** v1

Idle time is the time since the last keyboard, mouse or trackpad input, read without any permission prompt.

**Acceptance**

- **AC1** Leaving the Mac untouched for 2 min turns the menu-bar mark to its resting state; the first input brings the countdown back. → manual

### ADB-2 · Idle stops the count
**Scope** v1 · **Default** *P* = 60 s

Idle for *P* stops counting active time, and the *P* seconds already counted are taken back. Shorter pauses
(reading, thinking) still count.

**Acceptance**

- **AC1** 45 s without input still counts as work. → test `crates/sustau-core/src/engine/tests.rs::idle_45s_still_counts`
- **AC2** 90 s without input doesn't count, and neither does the first idle minute. → test `crates/sustau-core/src/engine/tests.rs::idle_90s_pauses_the_count_silently`

### ADB-3 · Short absences pass silently
**Scope** v1 · **Default** Fresh start after 3 min

Back after less than *R*, the work stretch carries on with nothing said.

**Settings** `freshAfterSecs`

**Acceptance**

- **AC1** Back after 90 s: no welcome back, the stretch carries on. → test `crates/sustau-core/src/engine/tests.rs::idle_90s_pauses_the_count_silently`
- **AC2** *R* follows the setting, and is never less than three short breaks. → test `crates/sustau-core/src/engine/tests.rs::fresh_start_after_is_a_setting_with_3_short_breaks_as_the_floor`

### ADB-4 · Long absences are natural breaks
**Scope** v1

Back after *R* or more: a natural break. The stretch starts over, and it's recorded as a short natural break, or a
long one if the absence was at least as long as the long break, which also restarts the long-break cycle.

**Acceptance**

- **AC1** 4 min away is a natural break and the stretch starts over. → test `crates/sustau-core/src/engine/tests.rs::away_4min_is_a_natural_break_with_undo`
- **AC2** A short natural break leaves the long break next; one as long as the long break restarts the cycle. → test `crates/sustau-core/src/engine/tests.rs::a_long_absence_restarts_the_long_cycle`

### ADB-5 · Welcome back
**Scope** v1 · **Default** on

After a natural break: "You were away 12 min" with one button, **Fresh start** (primary, ↩: the stretch has
started over). **Closing it** (×, always shown; Esc once it has focus; a swipe) means **Keep going**: carry on as
if you never left (×'s tooltip says so). It stays 20 s; no answer is a fresh start. It plays the welcome-back
sound, and each answer its own (SND-3).

**Settings** `notWelcome`

**Acceptance**

- **AC1** *Keep going* closes the toast and carries on as if you never left, leaving no natural break in history; no answer records it once the 20 s pass. → test `crates/sustau-core/src/engine/tests.rs::away_4min_is_a_natural_break_with_undo`
- **AC2** *Fresh start* records the natural break at once, and *Keep going* is gone. → test `crates/sustau-core/src/engine/tests.rs::fresh_start_writes_the_natural_break_at_once`
- **AC3** The toast and each answer have their sounds. → test `crates/sustau-core/src/engine/tests.rs::the_answers_to_welcome_back_have_their_cues`
- **AC4** The toast shows the time away, ↩ answers Fresh start, Esc and a swipe close it, and it goes after 20 s. → manual

### ADB-6 · Away during a break counts toward it
**Scope** v1

Time locked, asleep or away during a running break counts toward that break. Locked time after the break ends is
time away, not work.

**Acceptance**

- **AC1** A break during which the screen is locked ends on time, and the locked time after it is away. → test `crates/sustau-core/src/engine/tests.rs::locked_time_counts_toward_the_break`

### ADB-7 · Reading isn't away
**Scope** later

Reading with little input (a long document, a video call you only watch) isn't taken for time away.

### ADB-8 · After a break, the count waits for you
**Scope** v1

When a break ends by itself, you may still be away from the desk: the next work stretch starts at your first
input, and staying idle past *P* turns into time away from the break's end. A break ended by a button (*End break*,
*Done*, *Skip*) counts at once: you were just there.

**Acceptance**

- **AC1** After a break that ends by itself, nothing counts until the first input; staying away becomes time away from the break's end. → test `crates/sustau-core/src/engine/tests.rs::after_a_break_the_count_waits_for_the_person`
- **AC2** After *End break*, the next stretch counts at once. → test `crates/sustau-core/src/engine/tests.rs::ending_a_break_by_hand_counts_at_once`
