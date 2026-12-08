# Check-ins

Implements [check-ins](../product/check-ins.md). Code: `crates/sustau-core/src/checkin.rs` (scheduler, tests),
`src-tauri/src/stage.rs`, `Surfaces.swift`, `src/surfaces/CheckIn.tsx`.

## Scheduler

`CheckIns` is pure like the engine and never changes it. The runner ticks it after each engine tick with a `Moment`
(the `UiModel`, `Engine::holding()` for Smart Pause, `Stage::on_screen()` for anything of a break on screen) and
carries out its `Out`s (`Show(CheckInView)`, `Hide`, `Sound(Cue)`) through `Stage::check_ins`.

- Counts ms of `working` per check-in, with the engine's tick-gap clamp.
- Clears every count on `break → working` (if `checkInRestart`) and on `away → working`.
- Queues what falls due and shows the queue at a quiet moment: not busy, `next_in > 60`, nothing else up, 30 s since
  the last.
- **Together** (`checkInCombine`): the whole queue plus anything due within a minute; `secs` = the longest + 1 s per
  other one. One at a time otherwise. A held one stays up to 120 s.
- A preview (`gallery:check-in:<id>`) shows now and touches no count.
- `done` and `dismiss` come from the surface (`check_in_action` → `Msg::CheckIn`).

## Settings

camelCase, `#[serde(default)]`; an older file loads with Blink and Posture. `checkInsOn` (on), `checkIns`
[{id, kind blink|posture|custom, name, message?, icon, everySecs, showSecs, held, sound, on}], `checkInPos`
(top-center · center · top-right · bottom-right), `checkInLook`, `checkInDim` (off), `checkInRipple` (off),
`checkInHidden` (on), `checkInVolume` 0–100 (50), `checkInRestart` (on), `checkInSmartPause` (off),
`checkInCombine` (on).

Validation: slug ids, unique; one of each built-in kind; ≤ 5 custom; name 1–40; message ≤ 80; icon from
`CHECK_IN_ICONS`; every 60–14 400 s; shown 3–60 s.

## Surface

`Surface::CheckIn`, a warm web view (`view=check-in`) with no text. Event `check-in` carries the view or `null`.

- **Glass.** A 60 pt orb, 46 pt wider for each extra check-in shown together (`count` in the show options). The
  window is the glass plus a 14 pt margin (halo, the Done check), sized per show. Swift puts the glass view under the
  page and springs only its frame out of a small circle in the middle (0.42 s; out 0.26 s, fading). The page places
  a chautari every 46 pt and animates each a beat (0.22 s) apart.
- **Skeleton look** (`look: skeleton`): no glass view; the window's clear margin widens to 26 pt, since the pieces fly
  out past it, and chautari sit 60 pt apart. The page builds each chautari from its parts (`.p-base`, `.p-top`,
  `.p-legs`, `.trunk`, `.canopy`) and on `null` flies them apart and spins the canopy away; Swift's hide waits
  0.95 s for that (cancelled by a new show), then fades the window out in 0.15 s. Reduce Motion: no build, no
  flight.
- **Held** ones are done by clicking the orb: the tick plays, then `check_in_action done`.
- **Window.** Level `statusBar`, never key, ignores the mouse unless held, `sharingType .none` when *hidden from
  screen sharing* is on. Dim and ripple are one extra click-through panel on that screen, just below it (black 28 %;
  three `CAShapeLayer` rings growing from the middle).

## Sounds

`Cue::Blink`, `Posture`, `Nudge` (your own), `Ticked` (Done) on their own bus (`checkInVolume`), wanted when sounds
are on and `checkInsOn` is on; the check-in's own `sound` switch is checked by the scheduler.
