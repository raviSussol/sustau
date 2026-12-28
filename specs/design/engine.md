# Engine

Implements the rules of [scheduling](../product/scheduling.md), [break types](../product/break-types.md),
[absence](../product/absence.md), [before a break](../product/before-a-break.md),
[discipline](../product/discipline.md) and the engine side of [Smart Pause](smart-pause.md).
Code: `crates/sustau-core/src/engine/` (`mod.rs` types, `machine.rs` rules, `tests.rs`, `sim.rs`).

## Shape

A pure state machine. Inputs go in with the time they happened; effects come out. No threads, clocks or I/O.

```rust
let mut engine = Engine::new(settings, now);
let effects: Vec<Effect> = engine.reduce(now, Input::Tick { idle_ms });
```

Every call ends with a fresh `Effect::Ui(UiModel)`.

**Time.** `Now { mono, wall, local }`: `mono` (monotonic ms, counting through sleep: `mach_continuous_time` on
macOS) drives every duration; `wall` (epoch ms) stamps history; `local` decides work hours and the day, which
starts at 04:00 (`Now::day`).

## Types

```rust
enum Phase { OffHours, Paused { until: Option<i64> }, Working, Away { since: i64 }, InBreak(BreakRun) }

enum Input { Tick { idle_ms }, WillSleep, DidWake, ScreenLocked, ScreenUnlocked,
             HoldsChanged(BTreeSet<Hold>), Typing(bool), ToastHover(bool), User(Intent), SettingsChanged(Settings) }

enum Intent { StartNow, StartLong, StartAdHoc { secs }, StartType { id }, Cancel,
              ReadyLater { id }, SkipToday { id }, LabelAbsence { id },
              Snooze { minutes }, Skip, EndEarly, Done, Pause { until: PauseFor }, Resume,
              DismissToast, UndoNaturalBreak, LockScreen, TakeBreaksAnyway, SmartNoticeOff { kind } }
              // JSON: {"intent": "kebab-case-name", …}

enum Effect { ShowToast(Toast), HideToast, ShowCountdown { secs }, HideCountdown,
              PresentBreak(BreakModel), UpdateBreak(Progress), DismissBreak(End),
              WelcomeBack { away_secs, long, undo_secs, maybe: Option<ReadyView> },
              SmartNotice(Hold), HideSmartNotice, ShowReady(ReadyView), HideReady,
              PlaySound(Cue), KeepAwake(bool), LockScreen, Record(Record), Persist,
              Ui(UiModel), Reject { intent, reason } }

struct UiModel { phase /* working | held | paused | off-hours | break | away */, next_in, next_kind,
                 held, holding, paused_for, snoozes_left, snooze_out, snoozed, away_for, fresh_at, active,
                 in_break: Option<Progress>, own: Option<OwnView>, ready: Option<ReadyView> }
```

`Hold` is described in [smart-pause.md](smart-pause.md). `Saved` is what survives a restart (below).

## Constants

| Name | Value | Rule |
|---|---|---|
| `IDLE_AFTER` (*P*) | 60 s | ADB-2 |
| `DELAY_MAX` | 30 s | SMP-6: typing or a hovered heads-up delays a due break at most this |
| `UNDO_FOR` | 20 s | ADB-5: the welcome back's window |
| `MAX_TICK_GAP` | 2 s | ticks further apart don't count as active time |
| `CANCEL_FOR` | 60 s | TYP-5 |
| `ASK_FOR` | 20 s | TYP-9a |
| `READY_TOAST_FOR`, `READY_FOR` | 2 min, 1 h | TYP-9 |
| `READY_LATER` | 10 min | TYP-9 *In 10 min* |
| `SCHEDULE_QUIET` | 10 min | SCH-4 |
| `EARLY_START` | 1 h | TYP-9: a start this long before counts as today's |

## Transitions

| From | Input or condition | To | Effects |
|---|---|---|---|
| any | outside work hours (SCH-3: inside no active day's hours, the shared ones or, with `workSameHours` off, its own) | OffHours | Ui |
| any | `Pause`, or a pause still running | Paused | Record, Ui |
| Paused | the pause ends, or `Resume` | Working | Record; at least the heads-up lead before a due break |
| Working | tick, present, not held | Working | active time += Δ (Δ ≤ 2 s) |
| Working | the heads-up lead before due | Working | ShowToast (PRE-1); it hides itself after 10 s unless hovered or focused |
| Working | `finalSecs` before due, the toast not hovered or focused | Working | HideToast, ShowCountdown (PRE-2) |
| Working | due, and a hold, the cooldown or a snooze | Working (held) | Ui reason (SMP-9); SmartNotice once per hold (NOT-3) |
| Working (held) | `TakeBreaksAnyway` | Working | the holds on now are ignored until they clear; cooldown = the heads-up lead (≥ 10 s); HideSmartNotice |
| Working | due, clear, cooldown passed, not typing (≤ 30 s) | InBreak | PresentBreak (`skip_in` = the hold), PlaySound, KeepAwake, Record |
| Working | idle ≥ *P*, no hold on (idle counted from the last hold's end if later, SMP-13) | Away { since: now − idle } | active time −= *P* (ADB-2) |
| Away | input, absence < *R* | Working | nothing (ADB-3) |
| Away | input, absence ≥ *R* | Working, stretch reset | WelcomeBack; the natural break is recorded on *Fresh start* or after 20 s (ADB-4/5) |
| Working, Away | WillSleep, ScreenLocked | Away { since: now } | (SCH-8) |
| InBreak | `Skip` before the hold has passed, or in Strict | InBreak | Reject "Skip unlocks in Ns" (DSC-1) |
| any but an own run | `Snooze` in Strict | unchanged | Reject "Strict mode: breaks can't be snoozed" (DSC-1) |
| InBreak | `Skip`, `EndEarly` (as BRK-5 allows), `Snooze` (within limits) | Working | DismissBreak, Record |
| InBreak | `LockScreen` | InBreak | LockScreen; locked time counts toward the break (ADB-6) |
| InBreak | elapsed ≥ length | Working (or overtime, BRK-6) | DismissBreak(Completed), PlaySound, KeepAwake(false) |
| Working (resting) | after a break that ended by itself, no input yet | Working, not counting | the stretch starts at the first input; idle ≥ *P* becomes Away from the break's end (ADB-8) |

**Rhythm.** Due when active time ≥ the interval; long when `(cycle + 1) % longEvery == 0`. *R* =
`max(freshAfterSecs, 3 × short)`. A natural break at least as long as the long break restarts the cycle. Snooze
limits count per 04:00 day and per session (until a break completes).

## Choices the rules leave open, made here

- **Snooze** moves a showing or due break to *N minutes from now*; with nothing showing (menu, shortcut) it pushes
  the next break back by *N*. Either way it counts as active time, so the menu-bar countdown simply shows the
  snooze. The engine keeps how far snoozes moved the count (`snoozed_by`), so a new interval can take them back.
  In Strict (DSC-1) `snoozes_left` is 0 whatever the limits, and the heads-up's `can_snooze` is false with no
  `snooze_out`: there's nothing to offer or explain. Choosing or leaving Strict while the heads-up is up sends
  `ShowToast` again with the new buttons; the stage doesn't chime for one that's already showing.
- **Skip**, before or during a break, uses up that break's place (DSC-7); snooze counts don't reset.
- **Holds** also silence the heads-up and countdown while they last; when they clear, the cooldown doubles as the
  heads-up. Held time is its own `held` segment.
- **A natural break** is written once *Fresh start* is pressed (`DismissToast`) or the 20 s pass without *Keep
  going* (`UndoNaturalBreak`, also sent by the toast's ×, Esc or a swipe); an undone one leaves no trace. A short one
  never jumps over the long break that's next.
- **Skip** restarts the stretch and moves the long cycle on; Balanced refuses it until the skip hold has passed,
  Strict always.
- **A break started while paused** ends the pause.
- **A break that ends while the screen is locked** returns to away, not working. Ticks more than 60 s apart
  without a sleep notice count as absence.

## Your break types

An own run: `Intent::StartType { id }` or `StartAdHoc { secs }` (*Custom…*) starts a `BreakRun` with
`own`, `open` (until I'm back), `away_since` and `over`, plus `Engine.own` (type id, label, icon, counts, lock, keep
awake, messages). A custom break is "Custom break", with the mark as its icon and the long-break messages; it counts
as a break and keeps the Mac awake as the break screen setting says. A start while a break runs is refused ("A
break is already running"); an unknown or off type is refused by name.

- **No skip hold, snooze or strictness**: Snooze and Skip are refused with a reason; `EndEarly` and `Done` always
  end it (*I'm back* is `Done`); `Cancel` in the first 60 s ends it with `End::Cancelled` and records nothing,
  restoring the stretch, cycle and snoozes as if it never started (a pause it ended stays ended).
- **Rhythm** (TYP-4) applies when it ends (`after_own`): active time 0, snoozes in a row reset, the cycle restarts
  if it was at least as long as the long break (until I'm back always does), else it moves on as after a short
  break.
- **Ending**: a timed run ends at its length. Until I'm back ends on *I'm back* or at the first input after the Mac
  was locked, asleep or idle ≥ *P*. **Back late**: a timed run that reaches its length while you're away becomes
  `over`: the screen goes, the run stays open (UI phase "away") until the first input; then one labelled segment is
  written and the next stretch starts. The end sound plays only if the screen was showing; no WelcomeBack.
- **Lock**: `OnStart::Lock` emits PresentBreak then LockScreen; the stage locks once the break screen has faded in.
- **End break** (BRK-5, DSC-6): `Progress::can_end` is false for short runs, `elapsed ≥ endLongAfter %` for long
  ones (never at 0), always true for own runs. `Progress::can_cancel` drives *Cancel*.
- **Quitting** during an own run records the time so far as taken and applies TYP-4.

## Schedules

`done: BTreeSet<id>` (started or skipped today), `later: BTreeMap<id, time>` (*In 10 min*) and
`ready: Option<Ready { id, at, shown, toast_until }>`. When a type's time passes on one of its days, inside work
hours, it becomes ready: `ShowReady` puts up the toast for 2 min, then `UiModel.ready` keeps the row for up to 1 h
(`HideReady` when it goes). It waits while held, paused, away, in a break, or while another toast or the welcome
back is up. `ReadyLater` brings it back 10 min later with a fresh hour, without touching snooze counts;
`SkipToday` marks it done. Starting a scheduled type within an hour before its time, or any time after, counts as
that day's.

While a scheduled break is ≤ 10 min away, or its toast is up, rhythm breaks wait (`schedule_quiet`): one due then is
dropped, and the panel says it's waiting for Lunch. One that comes due while the toast is up waits until it's
answered or gone, then comes with its heads-up; the hour-long row doesn't hold it.

**Away at the set time** (TYP-9a): back within the hour from an absence that covered the type's start and lasted at
least its length, `WelcomeBack.maybe` carries the type, and the away segment waits 20 s for the answer.
`LabelAbsence { id }` records the absence as that type and marks it done; *No* or no answer records a natural break
and the type stays pending, so the reminder shows next.

## Saved state

`Saved { at, active, cycle, day, snoozes_today, snoozes_session, snoozed_by, paused, paused_until, done, later,
ready }`, JSON in `kv.engine`, saved on every change, every 60 s and on quit. Restored within *R*, the stretch goes
on; after a longer gap it starts fresh, as an absence would. New fields are `#[serde(default)]`, so older saved
state loads. `Engine::closing` gives the rows a quit would write now, for the crash checkpoint
([persistence.md](persistence.md)).

## Tools

`sustau-sim` replays a JSON scenario through the engine and prints the timeline (`npm run sim -- file.json`,
`--example` prints a template).
