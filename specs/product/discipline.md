# Skip and snooze discipline

How easy it is to put a rhythm break off. None of this applies to your own break types (TYP-5).

## Requirements

### DSC-1 · Strictness
**Scope** v1 · **Default** Balanced, Skip after 5 s

- **Relaxed**: skip any time.
- **Balanced**: Skip unlocks after a hold of 0–10 s, shown as a filling ring and "Skip in 3s"; Esc Esc is blocked
  until then too.
- **Strict**: no skip; snooze only within the limits.

The engine enforces the hold, not just the screen.

**Settings** `strictness` (`relaxed` | `balanced` | `strict`), `skipHold`

**Acceptance**

- **AC1** Balanced refuses Skip until the hold has passed, saying how long is left; Relaxed allows it at once; Strict never. → test `crates/sustau-core/src/engine/tests.rs::skip_waits_for_the_hold`
- **AC2** The default is Balanced with a 5 s hold. → test `crates/sustau-core/src/settings.rs::defaults_match_the_spec`
- **AC3** A hold over 10 s is refused. → test `crates/sustau-core/src/settings.rs::set_validates`

### DSC-2 · Snooze limits
**Scope** v1 · **Default** 6 a day, 2 a session

Snoozes per day (the day starts at 04:00) and per session (until a break is taken); 0 = unlimited.

**Settings** `snoozePerDay`, `snoozePerSession`

**Acceptance**

- **AC1** Two snoozes in a session, then no more until a break. → test `crates/sustau-core/src/engine/tests.rs::snooze_from_the_heads_up_and_the_break`
- **AC2** The daily limit lasts until 04:00, not midnight. → test `crates/sustau-core/src/engine/tests.rs::snooze_limit_per_day_resets_at_4am`

### DSC-3 · Out of snoozes
**Scope** v1

Once a limit is reached, the snooze buttons are hidden on the toast and the break screen and greyed in the menu
and shortcuts. The panel's Snooze tile dims but still opens its row, which says why ("No snoozes left until you take
a break" or "… today") with *Change the limit*, so it never seems broken.

**Acceptance**

- **AC1** Out of snoozes, the heads-up says why instead of offering them. → test `crates/sustau-core/src/engine/tests.rs::the_heads_up_says_why_it_cant_snooze`
- **AC2** The panel's Snooze row says why and links to the limit; the menu items are greyed. → manual

### DSC-4 · Blocking apps during a break
**Scope** v1.x · **Default** off

A strict mode that blocks app switching, Force Quit and the shutdown panel during breaks.

### DSC-5 · Skip ahead
**Scope** later

Skip the next break in advance, with a daily cap.

### DSC-6 · End long breaks early
**Scope** v1 · **Default** after 80 %

*End long breaks early after*: 50 %, 80 % or never (BRK-5). Only long breaks: short breaks never offer it and your
break types always do. A long break ended this way counts as taken.

**Settings** `endLongAfter`

**Acceptance**

- **AC1** A long break can end once the share has passed, and counts as taken. → test `crates/sustau-core/src/engine/tests.rs::long_breaks_end_after_the_set_share`
- **AC2** A short break never can. → test `crates/sustau-core/src/engine/tests.rs::short_breaks_never_end_early`

### DSC-7 · A skip uses up the break
**Scope** v1

Skipping a break, during it or before it comes, uses up its place: the work stretch starts over and the long-break
cycle moves on, as if it had been taken.

**Acceptance**

- **AC1** Skipping before the break restarts the stretch and moves the cycle on. → test `crates/sustau-core/src/engine/tests.rs::skip_before_the_break_uses_its_slot`
