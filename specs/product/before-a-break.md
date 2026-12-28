# Before a break

A break never arrives out of nowhere: a heads-up a minute before, then the last seconds counted down.

## Requirements

### PRE-1 · Heads-up
**Scope** v1 · **Default** on, 60 s before, goes after 10 s unread

A toast *L* before a break. Its heading names the coming break ("Almost time" / "Long break soon"), the time left
counts down with rolling digits, and its buttons are **Start now** and the snooze group **+1 · +5 · +15 min**,
always shown; × appears on hover or focus. Out of snoozes (DSC-2/3), the snooze group's place says so instead: "No
snoozes left today". In Strict (DSC-1) there's no snooze group, only **Start now**.

*L* is at most half the interval, so 60 s breaks with a 60 s heads-up show it 30 s before rather than all the
time; the setting's row says so when the cap applies. If the break moves out of reach while the toast is up (a
longer interval, a snooze from the menu, the heads-up turned off), the toast goes, and comes back *L* before the
break.

A snooze moves that one break, not the interval, and waits its whole length, even past an interval. While the
coming break is snoozed, the Breaks page says so under the interval ("Next break in 15 min · snoozed") until a
break is taken or skipped. A new interval wins over a snooze: changing it takes the snooze back and counts the new
interval from the work done since the last break (the snooze used still counts toward the limits).

**Look**: the badge draws itself and breathes; while counting it becomes the ticking clock: the chautari, its ring
filling, inside twelve short marks, and a hand on the rim that snaps one mark clockwise each second on a bouncy
spring, with a tick and tock (SND-7). Toasts carry a heading, a title and buttons only: no detail line, no shortcut
hints; buttons never shrink or wrap.

**Settings** `headsUp`, `headsUpLead`

**Acceptance**

- **AC1** With the defaults the heads-up shows 60 s before the break and gives way to the last seconds. → test `crates/sustau-core/src/engine/tests.rs::twenty_minute_flow`
- **AC2** Turned off, no heads-up shows; the countdown still does. → test `crates/sustau-core/src/engine/tests.rs::heads_up_and_countdown_follow_settings`
- **AC3** If the break moves out of reach the toast goes, and it comes back *L* before. → test `crates/sustau-core/src/engine/tests.rs::the_heads_up_goes_when_the_break_moves_away_and_comes_back_when_it_is_near`
- **AC4** Out of snoozes, the toast says why instead of offering them. → test `crates/sustau-core/src/engine/tests.rs::the_heads_up_says_why_it_cant_snooze`
- **AC5** The heads-up shows at most half the interval before the break. → test `crates/sustau-core/src/engine/tests.rs::the_heads_up_shows_at_most_half_the_interval_before`
- **AC6** A snooze from the heads-up or the break moves the break, and the heads-up comes back for it. → test `crates/sustau-core/src/engine/tests.rs::snooze_from_the_heads_up_and_the_break`
- **AC7** Every snooze waits its whole length, even past the interval. → test `crates/sustau-core/src/engine/tests.rs::every_snooze_waits_its_whole_length_even_past_the_interval`
- **AC8** A new interval takes a snooze back and counts from the work done. → test `crates/sustau-core/src/engine/tests.rs::a_new_interval_wins_over_a_snooze`
- **AC9** The UI knows when the coming break was snoozed. → test `crates/sustau-core/src/engine/tests.rs::the_ui_says_when_the_coming_break_was_snoozed`
- **AC10** In the real app: the clock ticks with its sound, the digits roll, nothing wraps or is cut off. → manual

### PRE-1a · One click, and the keyboard
**Scope** v1

The first click on a toast focuses it and presses the button: no "click twice". A toast takes focus on click
without activating sustau: the app in front keeps its menu bar and gets focus back when the toast goes. **Esc
closes any toast while it's up, no click needed** (as its × does: dismiss, or *Keep going* on the welcome back);
sustau holds Esc system-wide only while a toast shows, so that one press doesn't reach the app in front. While
focused: Return starts the break, Tab moves between buttons. Hover shows a focus state and pauses the auto-hide,
but never takes keyboard focus.

**Acceptance**

- **AC1** One click on *Start now* starts the break; the app in front keeps its menu bar and gets focus back. → manual
- **AC2** Esc closes the heads-up without clicking it first, and the app in front doesn't see the Esc. → manual
- **AC3** Hovering pauses the auto-hide without taking focus. → manual

### PRE-1b · Swipe away
**Scope** v1

A toast can be dismissed with a two-finger swipe sideways (like Notification Center), its × or Esc.

**Acceptance**

- **AC1** A two-finger swipe sideways dismisses the toast. → manual

### PRE-2 · The last seconds
**Scope** v1 · **Default** centre orb, 3 s

The last seconds before a break, in one of three styles: the **centre orb**, the **cursor countdown**, or off.
**Show for** 3, 5 or 10 s. Neither takes clicks or focus. A settings file from when the cursor countdown always ran
5 s keeps 5 s.

**Look**: the centre orb is the chautari skeleton in the middle of the screen, no glass round it, its strokes
haloed so it reads on any screen, a warm glow behind the canopy that swells each second, and "Time for a break".
The tree builds itself (base, step, legs, trunk, canopy landing with a squash), the seconds roll inside the canopy,
it ticks like sustau's clock, and on the last second the canopy lifts off and leaves drift up. The cursor countdown
is the same skeleton in small, following the mouse, its canopy filling a step a second. No motion with Reduce
Motion.

**Settings** `finalStyle` (`orb` | `cursor` | `off`), `finalSecs`

**Acceptance**

- **AC1** The countdown shows for its set length before the break, and the heads-up gives way to it. → test `crates/sustau-core/src/engine/tests.rs::heads_up_and_countdown_follow_settings`
- **AC2** Old files keep the length they had (the cursor ran 5 s); only 3, 5 and 10 are accepted. → test `crates/sustau-core/src/settings.rs::the_countdown_length_keeps_what_old_files_did`
- **AC3** In the real app, the orb and the cursor countdown each animate as described, take no clicks, and stay still with Reduce Motion. → manual

### PRE-3 · Where toasts appear
**Scope** v1 · **Default** top centre

On the display with the mouse, at the top centre or top right. Always the mouse's display, where you're looking;
there is no setting to pin toasts to one display.

**Settings** `toastPos` (`center` | `right`)

**Acceptance**

- **AC1** With two displays, the heads-up appears at the top centre of the one with the mouse, and top right when set. → manual

### PRE-4 · Overtime nudge
**Scope** v1.x · **Default** off

A cursor pill after *X* min without a break (NOT-6).
