# Stage: effects to surfaces

`src-tauri/src/stage.rs`, with `runner.rs` (the engine thread), `surfaces.rs` and `tray.rs`.

The runner hands every break effect to the stage, which drives the surfaces and reports back only what the engine
must know: `DismissToast` when the heads-up hides itself or is swiped, `ToastHover` while it's hovered or focused.

## Menu-bar icon

`tray.rs` (APP-2, APP-2a) draws an 18 pt template image per state: `Working(step of 48)`, `Held`, `Paused`,
`OffHours`, `Break`, `Away(dots lit of 12)`. Away uses `UiModel.away_for` (seconds since the last input) over
`UiModel.fresh_at` (the absence that makes a fresh start); a break that ended while you were away shows fully lit.
The icon is set only when its state changes, so away redraws at most 12 times.

## Events to the UI

| Event | Payload | Surface |
|---|---|---|
| `toast` | `{kind: heads-up \| welcome \| ready \| smart \| keepawake \| history, preview, …}`; `ready` = `{id, name, icon}`; `welcome` may carry `maybe: {id, name, icon}` ("was that Lunch?"); `history` = `{problem}`, as `data_info` has it (HIS-9); `update` = `{version, installable}` (APP-14, APP-10) | Toast (its words and buttons are built in `Toast.tsx`) |
| `toast-tick` | `{secs, total}` | Toast countdown |
| `countdown` | `{secs, total, run}` | Orb, cursor countdown |
| `break` | `{view, progress, battery}` at the start (also from `get_break`, for break screens made mid-break), `null` at the end. `view.kind` is short, long or own; own runs add `own: {id, name, icon, open}` and `messages` | Break screen |
| `break-tick` | the engine's `Progress` (`elapsed, secs, skipIn, canEnd, overtime, canCancel`) | Break screen (skip-hold ring, End break, Cancel, overtime) |
| `battery` | `{percent, charging, low}` or `null` (nothing to show), as `sustau_core::battery` decides; only while a break screen is up, and only when it changes (BRK-13) | Break screen |
| `panel-open` | `{custom, quit}` (true when the menu's *Custom…* or *Quit* opened it) | Panel |
| `ask-quit` | none: the app menu's *Quit sustau* (⌘Q) asks; sent again while the question shows, it quits (APP-12) | Window |
| `status` | the runner's `Status` (phase, next, held or holding, counts…), only when it changes, and only to the panel while it's open and the window while it's visible; each also gets the latest as it shows | Panel, Breaks page |
| `smart` | live Smart Pause signals ([smart-pause.md](smart-pause.md)) | Debug page |
| `check-in` | the view, or `null` ([check-ins.md](check-ins.md)) | Check-in |
| `pill` | `{icon, text}` | Cursor pill |
| `reject` | `{reason, intent}` | Break screen (the button shakes) |
| `update` | `{state, version?, installable?}` as `get_update` answers, when a check or an install moves on (APP-14, APP-10) | About |
| `display` | `{reduceTransparency, increaseContrast, reduceMotion}` when one changes (also `get_display`) | Every surface (`html.rt`, `html.ic`; ACC-3/4/5) |
| `language` | `{lang: en \| ne, digits: latin \| deva}` when the language in use changes (also `get_language`) | Every surface (`html[lang]`, words and digits; APP-11) |

Every button answers with `engine_intent {intent, preview}`.

**Idle cost.** A hidden web view that re-renders every second costs about 2.5% CPU, so `status` goes only to who
is looking (NFR-1). A status that arrives after a gap of more than 1.5 s shows without the digit roll, so a panel
that opens doesn't animate its catch-up.

## Rules the stage keeps

- The heads-up stays 10 s, not counting time it's hovered or focused. Welcome back stays exactly the engine's 20 s
  (`UNDO_FOR`).
- One toast at a time: a heads-up replaces a greeting, never the other way round.
- The history file's toast (HIS-9) is told once: it waits 3 s after launch (the toast's web view is still loading)
  and until nothing else is on screen, a Smart Pause notice doesn't replace it, and a heads-up or another toast that
  does puts it back, to show again when the screen is clear. *Got it*, ×, Esc, a swipe or 15 s of not being read
  ends it.
- The new-version toast (APP-14) waits the same way: until nothing else is on screen, put back by a heads-up or
  another toast that takes its place. Once it's shown the version counts as told (`kv.updateTold`), whether it's
  read, dismissed or let go after 15 s; *What's new* opens `latest` and dismisses it. *Install and restart*
  (APP-10) sends `install_update` and dismisses it. Once the update is `ready`, `sustau_core::update` holds the
  restart while anything of a break is on screen (the heads-up, the last seconds, the break, a check-in, a toast), as
  it holds the toast; then the runner writes the crash checkpoint and the engine's state, calls `sm_relaunch()`, and
  quits without asking (APP-12), saving as on any quit. If that answers
  `{error: swap}`, it carries on and About says *Couldn't update*.
- Messages (BRK-3): the stage counts turns per list (short, long, `type:<id>`, custom; `sustau_core::messages`)
  and sends this break's turn as `view.message`, with `view.seed` (per launch). The break screen shows
  `pick(list, message, seed)`: the list shuffled per round, so every display of one break shows the same message.
- Esc Esc (BRK-10) does nothing in Strict and, in Balanced, nothing until the engine's `skipIn` reaches 0.
- A break type set to lock: the stage locks once the break screen has faded in.
- **Battery** (BRK-13). The stage watches the power source only while a break screen is up, a preview's too:
  `Platform::watch_power(true)` as it presents the break, `false` as it dismisses it. The native layer reports
  `NativeEvent::Power` at once and on each change; the stage keeps the raw values, asks `battery::shown` (which
  takes `showBattery` into account) and sends `battery` only when the answer changes. A settings change mid-break
  asks again, so *Show battery* applies at once. The answer also goes into the `break` payload and `get_break`, for
  break screens made after it. Battery isn't in `view` (fixed for the break; sending `break` again would restart
  the page) or in `break-tick` (the engine's `Progress`; the engine knows nothing of power).
- **Ticks.** The runner ticks every second, and every 50 ms from 6 s before a break and while a countdown is up, so
  countdown steps land on the second.

## Previews

Settings buttons and *Run demo* play a small script on the same surfaces with `preview: true`. Their intents come
back to the stage, never to the engine, and a real break always takes over from a preview. Autotests drive
previews with `gallery:<surface>` and `gallery:sound:<cue>` (`autotest.rs`).
