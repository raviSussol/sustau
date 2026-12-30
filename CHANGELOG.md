# Changelog

What changed for the person using sustau, per release. Format: [Keep a Changelog](https://keepachangelog.com/),
versions: [semantic](https://semver.org/) ([release](specs/design/release.md)).

## [Unreleased]

## [1.3.1] - 2026-12-30

Breaks come again when your headset or speakerphone plays sound.

### Fixed

- **Playing sound no longer looks like a call.** With a headset or speakerphone that has its microphone and speaker in
  one, sustau's own heads-up sound could hold the break as "Microphone in use", again and again, so it never came.
  On macOS 14.0 and 14.1, which can't tell playing from recording, update macOS or turn off Settings › Smart Pause ›
  Microphone in use.

## [1.3.0] - 2026-12-28

sustau on macOS 14, and a Strict that means it.

### Added

- **sustau runs on macOS 14 Sonoma**, as well as macOS 15 and later, still on Apple silicon Macs. On macOS 14.0 and
  14.1, Smart Pause can't tell which app is using the microphone; 14.2 and later can.

### Changed

- **Strict means no snoozing either** (Settings › Discipline): the break screen and the heads-up have no snooze, the
  menu's is greyed, and the panel and the shortcut say why. Before, Strict only took Skip away. If you use Strict
  and want to snooze within limits, choose Balanced.

### Fixed

- The right-click menu's Snooze greys as soon as you're out of snoozes. Before, it could stay clickable for a while,
  or for good with the menu bar showing the time alone, and then refuse.

## [1.2.0] - 2026-12-19

Updates that install themselves, and work hours that can differ by day.

### Added

- **Work hours can differ by day**: turn off *Same hours every day* in Settings › Breaks › Work hours and give each
  day its own hours, such as 09:00–18:00 on weekdays and 10:00–13:00 on Saturday. The hours you have now stay as
  they are.
- **Updates install themselves**: when one is out, the notice and Settings › About offer **Install and
  restart**. sustau downloads it, checks that it was signed for sustau, and restarts as the new version once no break
  is on screen, with your settings, history and *Launch at login* as they were. No dragging, no Finder dialog and no
  *Open Anyway*. It never asks for a password: where it can't replace itself, About says *Update by hand*. This is
  the last version you install by hand.

## [1.1.1] - 2026-12-16

Break messages that go through your whole list, and stand out more.

### Changed

- The break screen's message is bigger and brighter, so you notice it change from one break to the next.

### Fixed

- Break messages now go through your whole list. Before, short breaks, long breaks and your break types shared one
  place, so a list of 3, 6 or 9 messages could show only some of them, or the same one every break. Each list now
  keeps its own place and shows in a shuffled order, every message once before any repeats.

## [1.1.0] - 2026-12-11

Battery on the break screen, sustau in नेपाली, and a fix for MacBooks with a notch.

### Added

- **Battery on the break screen**: the break screen hides the menu bar, so the battery level now shows beside the
  clock while on battery (in the warning colour at 20% or less) or charging. *Show battery* in Settings › Break screen
  turns it off.
- **नेपाली**: sustau in Nepali as well as English: every window, the panel, the menu-bar menu, the break screen and
  Activity. *Language* in Settings › General follows macOS (नेपाली when it's your Mac's first language), or picks
  English or नेपाली, and changes at once. Numbers show in Devanagari digits (१२:४५) unless you turn *Devanagari
  digits* off. Dates stay Gregorian.

### Fixed

- On a MacBook with a camera housing (notch), the break screen's clock and battery now sit below it instead of
  partly behind it.

## [1.0.0] - 2026-12-09

The first release, for Macs with Apple silicon.

### Added

- **Breaks**: a short break every 20 minutes and a long one every third, on every display, with a heads-up a minute
  before and the last seconds counted down; skip, snooze and end-early rules set by strictness; lock the screen and
  keep the Mac awake during a break; work hours and pause.
- **Your break types**: Lunch, Walk, Coffee, Stepping out or your own, started by hand or reminded at a set time;
  custom breaks of any length; "was that Lunch?" when you were away at its time.
- **Time away** counts as a break, with a welcome back after a long absence.
- **Smart Pause**: breaks wait for calls (microphone per app, camera), video, full-screen apps, apps you choose and
  typing, and say why; all without permission prompts.
- **Sounds**: five synthesised themes with a ticking clock, a switch and preview per moment, and themes of your own
  sounds.
- **Check-ins**: wordless nudges between breaks to blink and sit up, and your own.
- **Activity**: Today and This week from history kept on the Mac, with retention and *Delete all history*.
- **When the history file can't be used**: a damaged file is set aside beside a fresh one, never deleted; if the
  folder can't be written, breaks carry on with the default settings. A toast says so once, and Data & privacy shows
  it with *Show in Finder*.
- **Menu bar**: a live mark and countdown, a panel, a menu, global shortcuts, launch at login. Quit asks first
  (⌘Q twice quits), and Settings › General can turn the question off.
- **Help and About**: a Help menu with the user guide and release notes for your version, *Report an Issue…* (a
  new GitHub issue with your sustau and macOS versions filled in, which you see before sending) and the
  repository; Settings › About shows the same links. The links open in your browser; sustau still connects to
  nothing.
- **New versions**: once a day sustau asks GitHub whether a newer version is out and, when one is, says so once,
  with *What's new*. The request sends only sustau's version; Settings › General › *Check for updates* turns it off,
  and *Check for Updates…* (Help menu, Settings › About) checks by hand. Nothing downloads or installs by itself.
- **For Apple silicon Macs** on macOS 15 or later, as a `.dmg`.
- **Open source** under the Apache License 2.0, with a user guide. The app carries the licences of everything it
  includes, and its Get Info shows the copyright.
- **Accessibility**: VoiceOver announces a toast as it appears and a break with its time left; every control has
  a spoken name; Tab reaches every control whatever the Mac's keyboard navigation setting, sheets keep and give
  back focus, and the panel's keyboard focus is real focus. Reduce Transparency makes every surface opaque and the
  break screen dusk; Increase Contrast puts text at full strength with an edge on every control and card; Reduce
  Motion fades the toast, panel, orb and pills instead of moving them. Text and icons meet WCAG AA contrast even
  over a white page: the glass is always dark, the toast, panel, pills and frosted break screen are tinted a little
  darker, secondary text is brighter, and the panel's tiles are a little quieter when selected.
