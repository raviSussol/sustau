# Roadmap

Each milestone ends with something runnable. Requirement IDs refer to [`product/`](product/); what's still to build
is marked `→ todo` there (`npm run trace -- --todo`). Finished work is summarised in `CHANGELOG.md`; the details are
in git history. The riskiest parts were spiked before M1 ([ADR 0004](decisions/0004-tauri-rust-solid-swift.md)).

## v1 — macOS

### Built

- [x] **M0 Skeleton**: Cargo workspace, Swift package linked by `swift-rs`, web views moved into Swift panels,
  menu-bar item, panel and window, design tokens, `npm run check`
- [x] **M1 Engine**: the pure state machine with scenario tests and `sustau-sim` ([engine](design/engine.md))
- [x] **M2 Signals and menu bar**: idle, sleep, lock and screen saver; the engine thread; the live menu-bar mark,
  panel, menu and Debug page (APP-2…4, APP-8)
- [x] **M3 Break experience**: break screen on every display, backdrops, skip hold, Esc Esc, lock, keep awake,
  overtime; heads-up, countdown, welcome back and cursor pills; previews and *Run demo* (BRK, PRE, ADB-5, NOT-5)
- [x] **M3a Your break types**: types and custom breaks, schedules and the ready toast, "was that Lunch?", history
  schema v2, End break per kind (TYP, SCH-4/5, BRK-5, DSC-6)
- [x] **M3b Sounds**: the synthesised themes, a cue per moment, the ticking clock, countdown length (SND-1…7, PRE-2)
- [x] **M3c Check-ins** (CHK)
- [x] **M3d/M3f Your own sounds and sound themes** (SND-8)
- [x] **M3e Away in the menu bar** (APP-2a)
- [x] **M4 Smart Pause**: microphone per app, camera, video, full screen, your apps, typing; hold reasons and
  notices; the keep-awake warning (SMP, NOT-3, NOT-4)
- [x] **M5 Settings, persistence, activity**: every Settings page, launch at login, global shortcuts, the crash
  checkpoint, single instance, Today and This week, retention and *Delete all* (APP-5…7, SCH-7, HIS)
- [x] **Idle CPU** under budget (NFR-1): the status goes only to surfaces that are showing

### M6 — Dogfood and tune (1–2 weeks)

- [ ] Release build as the daily app; a [verification record](verification/README.md) for that build
  (`npm run trace -- --record v0.1-dogfood`), filled in over the fortnight: Smart Pause with real calls, video,
  AirPods, a virtual microphone and a game; the lock types; walk-away and welcome back; two displays and display
  changes mid-break; hover and swipe on toasts; shortcuts by hand; a reboot mid-session
- [ ] Notes of anything that annoys: a break at a bad moment, a hold that didn't happen, a wrong reason
- [ ] Tune defaults from history and notes (interval, snooze limits, the hold cooldown, the video words)
- **Done when:** a week of daily use without a surprise you'd want fixed before colleagues see it, and the record
  has no unexplained `[ ]`

### M6b — v1.0 for Mac colleagues

Specified; everything here is `→ todo` until built.

- [x] **History file problems** (HIS-9): set a damaged file aside, carry on when the folder can't be written, say so
- [x] **Accessibility** (ACC-1…6): toasts and the break screen announced, Reduce Transparency, Increase Contrast,
  contrast checked against the tokens; component tests for the controls and the panel (keyboard, labels)
- [x] **CI, check**: `npm run check` on every push to `main` and every pull request ([release](design/release.md#ci))
- [x] **CI, release builds**: a tag builds the `.app` and `.dmg` for Apple silicon, verifies them, and makes a draft GitHub
  Release that a person publishes; one version everywhere, checked ([release](design/release.md); no updater in
  v1.0, [ADR 0006](decisions/0006-no-updater-in-v1.md))
- [x] **Open-source files**: licence, a README for users, user guide (including installing and getting new
  versions), developer guide, CONTRIBUTING, SECURITY, CHANGELOG kept per release
- [x] **Ask before quitting** (APP-12)
- [x] **Help and About** (APP-13): the Help menu's links, one About with the real version
- [x] **Hearing about new versions** (APP-14): a daily check, notify only ([ADR 0008](decisions/0008-new-version-check-in-v1.md))
- [x] **Release v1.0**: `npm run trace -- --release` passes, a verification record for the release build
  ([v1.0.0](verification/v1.0.0.md))
- **Done when:** a colleague installs v1.0 from the Releases page by following the user guide, and hears about the
  next release from sustau

Only the next release has a version number; the others get theirs when they ship.

## v1.1 — Battery and नेपाली

One release for both, so colleagues download once (each new version is still installed by hand, APP-10). Battery
first, so its words go into the catalogues from the start. Fixes for 1.0 meanwhile ship as 1.0.x
([release](design/release.md#fixes-while-the-next-version-is-under-way)).

### Battery on the break screen

- [x] Battery on the break screen, which hides the menu bar: the level beside the clock while on battery, a charging
  mark while charging, the warning colour when low; nothing when plugged in and full, or on a Mac without a battery. A
  *Show battery* setting. macOS's power-source notifications, no permission, only while a break shows (NFR-1, NFR-3)
  (BRK-13).

### M7 — English and नेपाली (APP-11)

Specified ([languages](design/languages.md), [ADR 0009](decisions/0009-catalogues-rendered-where-built.md)). Three
pull requests:

- [x] **Catalogues**: `locales/en.json`, the helpers in TypeScript and Rust, every string moved there (the UI, the
  menu, reasons and insights built in Rust, Swift's three), the test language and the catalogue checks. English is
  unchanged: the previews look the same, and in the test language every word is marked (AC1, AC8)
- [x] **नेपाली**: `ne.json` (drafts), *Language* (follow macOS, English or नेपाली, applied at once; old settings files
  keep English), Devanagari digits on by default, plurals, times, durations, day and month names, built-in content,
  the Devanagari type (AC2–AC7, AC10, AC11)
- [x] **Fit and review**: every preview scenario in both languages, fixes for anything cut off; the maintainer's review
  as a native speaker, and its fixes (AC9, AC12)
- *Decided:* Gregorian dates only; Bikram Sambat moves to Later
- **Done when:** switched to नेपाली, everything you can see is in Nepali and nothing is cut off

## v1.2

### Updates that install themselves

Built on APP-14's check ([ADR 0010](decisions/0010-in-app-updates.md)). 1.2.0 is the last version installed by hand;
from it on, *Install and restart* brings the next.

- [x] **Spec**: ADR 0010, APP-10, NFR-3, the release design
- [x] **Updates** (APP-10): the engine's rules, the native download, check and swap, the toast and About, the release
  workflow signing the update archive with the update key
- [ ] **Hand test** (APP-10 AC6–AC9) on two workflow-made pre-releases; AC10 on the first published update after 1.2.0
- **Done when:** a copy of 1.2.0 updates itself to a test version with *Install and restart*, with no Finder dialog
  and no *Open Anyway*

### Work hours per day

- [x] **Spec**: SCH-3's hours per day, `workSameHours` and `workByDay`, the engine's OffHours row
- [x] **Hours per day** (SCH-3): the settings, the engine using each active day's own hours, and the Work hours card in
  Settings › Breaks with *Same hours every day*
- **Done when:** on a `SUSTAU_FAST=1` build with *Same hours every day* off, a day's own short hours show Off hours
  in the menu bar outside them

## v1.3

- [x] **Strict without snooze** (DSC-1, DSC-3): the engine refuses it, and the surfaces stop offering it
  ([ADR 0011](decisions/0011-strict-has-no-snooze.md))

### macOS 14

- [x] **Spec**: ADR 0012, Platforms, SMP-1's note on 14.0 and 14.1
- [x] **The minimum**: 14.0 in the bundle, the build script and the Swift package
- [ ] **Hand test** on an Apple silicon Mac running macOS 14: the panel, toast and break screen, locking the screen,
  Smart Pause, launch at login, shortcuts, and *Install and restart*
- **Done when:** the hand test passes on macOS 14

### Fixes

- [x] **Playing isn't recording** (SMP-1): a speakerphone or headset that only plays sound doesn't hold breaks

## Windows

### M8 — Windows platform layer

- [ ] `windows-rs` implementation of the `Platform` trait ([native Windows](design/native-windows.md))
- [ ] Installer through the Tauri bundler, launch at login
- **Done when:** the same manual checks pass on Windows 11

## Then in v1.x (rough priority)

1. Automations: a shell command, AppleScript or Shortcut at a break's start and end; a `sustau://` URL scheme
2. Overtime nudge (PRE-4); label breaks afterwards and time per break type (TYP-10/11)
3. Export, month view, trends (HIS-7/8)
4. macOS Focus filter and App Intents
5. Strict-mode app blocking (DSC-4), onboarding (APP-9)

## Later

Linux (X11 first), Bikram Sambat dates on the Activity pages, calendar holds, screen-recording detection, telling reading from being away, schedules with
several breaks, animated backgrounds, skipping a break in advance.
