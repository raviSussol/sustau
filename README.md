# sustau (सुस्ताउ)

[![check](https://github.com/raviSussol/sustau/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/raviSussol/sustau/actions/workflows/check.yml)

A break reminder that lives in the Mac's menu bar: a short break for your eyes every 20 minutes and a longer one to
move every hour, which wait for your call to end, don't land mid-sentence, and notice when you've already stepped
away. Its name is Nepali, सुस्ताउ, "rest a while".

<p align="center">
  <img src="docs/images/panel.png" width="300" alt="The menu-bar panel: the next break in 4:38, 47 minutes working, 3 breaks, In a call, and tiles for Break now, Long break, Snooze and Pause">
</p>

- **Breaks that fit your day.** Short and long breaks on a rhythm you set, work hours, pause, snooze within limits
  you choose, and how firm a break should be.
- **Your own breaks.** Lunch, Walk, Coffee, Stepping out or your own, started from the menu bar or a shortcut, or
  reminded at a set time.
- **Smart Pause.** Breaks wait while the microphone or camera is in use, while you watch a video or use a
  full-screen app, and until you finish typing; sustau says why.
- **Time away counts.** Step away from the Mac and it counts as a break, with a welcome back when you return.
- **Gentle.** A heads-up before each break, soft synthesised sounds (or your own), and wordless check-ins between
  breaks to blink and sit up.
- **Your day and week,** kept on your Mac: screen time, breaks taken and skipped, when you're at the screen.

![The break screen: "Rest your eyes", look out of the window, 18 seconds left, with Skip, Snooze and Lock screen](docs/images/break-screen.jpg)

## Privacy

- **One request a day, and downloads only when you choose.** Once a day sustau asks GitHub whether a newer version
  is out. The request carries nothing but sustau's version: no IDs, cookies or account. Only when you choose
  *Install and restart* does it download that version from its release, again with nothing but its version. Turn the
  check off in Settings › General › *Check for updates*, and sustau connects to nothing unless you check by hand or
  choose *Install and restart*. No accounts, analytics or crash reports. You can confirm it with any network monitor.
- **No permission prompts.** It asks for no access to the microphone, camera, screen recording, accessibility or
  input monitoring. Smart Pause only sees *whether* the microphone or camera is in use and which app is in front,
  never what they hear, see or show.
- **Everything stays on this Mac,** in one file you can delete from Settings › Data & privacy.

What sustau reads and changes on your Mac: [SECURITY.md](SECURITY.md).

## Install

sustau runs on **Mac computers with Apple silicon** (M1 or later) with **macOS 14 Sonoma or later**.

1. Download `sustau-<version>.dmg` from the [Releases page](../../releases/latest).
2. Open it and drag **sustau** onto **Applications**.
3. Open sustau from Applications. macOS says *Apple could not verify "sustau" is free of malware…*; click **Done**.
   macOS 14 words this and the next step a little differently; close the message without moving sustau to the Trash.
4. Open **System Settings › Privacy & Security** and scroll down to **Security**. Next to *"sustau" was blocked to
   protect your Mac*, click **Open Anyway**. Click **Open Anyway** again in the dialog that follows, and enter your
   password (or use Touch ID) when asked.

sustau appears in the menu bar and from then on opens normally. macOS asks for step 4 because sustau isn't notarized
by Apple; it asks once for each version you download. sustau turns on *Launch at login* the first time it runs; you
can turn it off in Settings › General.

To check the download, compare `shasum -a 256 ~/Downloads/sustau-<version>.dmg` with the `.sha256` file beside it on
the Releases page.

## New versions

Once a new version is published, sustau tells you, once, with a small notice: **Install and restart** installs it,
**What's new** opens its page here. *Check for Updates…* in its Help menu (or Settings › About) checks by hand, and
About offers *Install and restart* too. To hear about it on GitHub instead, click **Watch › Custom › Releases** at
the top of this page (you need a GitHub account).

Nothing installs by itself. When you choose *Install and restart*, sustau downloads the new version, checks that it
was signed for sustau, and restarts as the new version once no break is on screen: no dragging, no Finder dialog and
no *Open Anyway*. Your settings, history and *Launch at login* stay. It never asks for a password: if it can't
replace itself (say, you use a standard account, or run it from the disk image), Settings › About says *Update by
hand*.

**By hand**, and to reach 1.2.0 from an older version: quit sustau (its menu-bar menu or the panel's power button),
then install the new `.dmg` as above. Finder asks whether to replace the older "sustau" in Applications: click
**Replace**, not *Keep Both* (which leaves two copies). Changes in each version: [CHANGELOG.md](CHANGELOG.md).

## Using sustau

Click the mark in the menu bar for the panel: the next break, today's screen time, and **Break now**, **Long
break**, **Snooze** and **Pause**. Right-click it for a short menu. Settings and your Activity are in one window:
the panel's gear, or ⌘, while the panel is open.

![This week in sustau: screen time each day, breaks taken and skipped, and when you're at the screen, hour by hour](docs/images/this-week.png)

The [user guide](docs/user-guide.md) covers breaks and your break types, time away, Smart Pause, check-ins, sounds,
Activity, shortcuts, your data and accessibility.

## Build from source

You need macOS 15 or later on Apple silicon, Xcode (Swift 6), Rust 1.93 or later and Node 24 or later.

```sh
npm install
npm run release:build   # → target/aarch64-apple-darwin/release/bundle/dmg/sustau-<version>.dmg
```

A build you make yourself opens without the *Open Anyway* step. Working on sustau:
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) and [CONTRIBUTING.md](CONTRIBUTING.md). What sustau must do, and why it's built the way it is, is written down in
[specs/](specs/README.md).

## Licence

sustau is licensed under the [Apache License 2.0](LICENSE). It includes software and fonts by others under their
own licences: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). To report a security problem:
[SECURITY.md](SECURITY.md).
