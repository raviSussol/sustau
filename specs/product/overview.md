# sustau

A menu-bar break reminder for the Mac: short eye breaks and longer movement breaks, smart about when not to
interrupt. Its name is Nepali, सुस्ताउ, "rest a while".

## Who it's for

People who spend the day at a Mac and want to look away from the screen and move now and then without being
nagged: breaks that wait for a call to end, don't land mid-sentence, and notice when you've already stepped away.

## What it does

| Area | In short | Spec |
|---|---|---|
| Rhythm | A short break every 20 min, a long one every third; work hours, pause, start one now | [scheduling.md](scheduling.md) |
| Your break types | Lunch, Walk, Coffee, Stepping out, or your own; reminders at set times | [break-types.md](break-types.md) |
| Time away | Stepping away counts as a break; a welcome back when it was long enough | [absence.md](absence.md) |
| Smart Pause | Breaks wait for calls, video, full-screen apps and typing | [smart-pause.md](smart-pause.md) |
| Before a break | A heads-up a minute before, the last seconds counted down | [before-a-break.md](before-a-break.md) |
| Notifications | sustau's own toasts and cursor pills | [notifications.md](notifications.md) |
| Break screen | Every display covered, a message, the time left | [break-screen.md](break-screen.md) |
| Sounds | Gentle synthesised themes, or your own | [sounds.md](sounds.md) |
| Check-ins | Wordless nudges between breaks: blink, sit up | [check-ins.md](check-ins.md) |
| Discipline | How easy a break is to skip or snooze | [discipline.md](discipline.md) |
| Menu bar and app | The menu-bar item, its panel and menu, the window, shortcuts | [app-shell.md](app-shell.md) |
| History | Today and This week, kept on the Mac | [history.md](history.md) |
| Accessibility | VoiceOver, the keyboard, Reduce Motion and Transparency, contrast | [accessibility.md](accessibility.md) |

Look and feel: [look-and-feel.md](look-and-feel.md). The words used throughout: [glossary](../glossary.md).

## Principles

- **Nothing leaves the Mac.** History and settings live in one local file. The only network use is a daily check
  for a new version, which sends nothing but sustau's version and can be turned off, and the download of a new
  version when you choose to install it (NFR-3).
- **No permission prompts.** Every signal uses an API that needs none
  ([ADR 0001](../decisions/0001-permission-free-signals.md)).
- **Its own pop-ups, never macOS notifications**, so they can be glanced at, swiped away and never pile up.
- **Gentle by default.** Soft sounds, a heads-up before every rhythm break, your own breaks never forced.
- **Everything is a setting**, with defaults that work without opening Settings.

## Platforms

macOS 14 Sonoma or later on Apple silicon Macs first ([ADR 0012](../decisions/0012-macos-14-minimum.md); naming the
app that uses the microphone needs 14.2, SMP-1; Intel Macs aren't built for,
[ADR 0007](../decisions/0007-apple-silicon-only.md)), with the newer look on macOS 26. Windows next, Linux later.
Downloaded directly, not sandboxed, not on the App Store; no accounts, licensing or analytics.

## Scope

**v1** is the first release; **v1.x** the releases after; **later** is parked. Each requirement says which.

## Non-functional requirements

### NFR-1 · Light on the Mac
**Scope** v1

Idle CPU under 0.5 %, memory under 80 MB. Nothing polls faster than once a second except during the last
seconds before a break.

**Acceptance**

- **AC1** A release build, working with nothing on screen, uses under 0.5 % CPU over 5 min, its web processes included. → manual
- **AC2** Its memory, web processes included, stays under 80 MB after an hour. → manual

### NFR-2 · Never leave a screen covered
**Scope** v1

The break screen never outlives its break: each surface keeps its own deadline (the break's length plus 30 s, moved
on while overtime counts) in the native layer, so a stalled engine or a hung web page lets it lapse. If sustau
crashes, macOS takes its windows away. Quitting hides the break screen and lets the display sleep again.

**Acceptance**

- **AC1** Killing sustau (`kill -9`) during a break leaves no display covered. → manual
- **AC2** Quitting during a break hides the break screen at once. → manual

### NFR-3 · One request a day
**Scope** v1

sustau's only network use is the daily check for a new version (APP-14,
[ADR 0008](../decisions/0008-new-version-check-in-v1.md)): one HTTPS request to `api.github.com` that sends nothing but
sustau's version, in its `User-Agent`, with no IDs, cookies or account. *Check for updates* (Settings › General)
turns it off, and then sustau connects to nothing unless you check by hand. The only other requests are ones you
start: choosing *Install and restart* downloads that release's update archive and its signature from `github.com`,
again with nothing but sustau's version (APP-10, [ADR 0010](../decisions/0010-in-app-updates.md)). Nothing downloads
or installs on its own. No accounts, analytics or crash reports.

The Help menu's and About's links (APP-13) hand a fixed address to your browser, which opens it; sustau itself
doesn't connect, and a report you start there is sent only if you submit it in the browser.

**Acceptance**

- **AC1** Over a day of use, the network monitor shows no connections from sustau or its web processes except one HTTPS request to `api.github.com` about a minute after launch; with *Check for updates* off, none. → manual
