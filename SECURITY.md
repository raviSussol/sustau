# Security

## Reporting a problem

Please report a security problem privately, not in a public issue:

- on GitHub, with **Report a vulnerability** on the repository's **Security** tab; or
- by email to Ravi Shrestha, rvreturn@gmail.com, with "sustau security" in the subject.

Say what you found, the sustau and macOS versions, and how to reproduce it. You'll get a reply as soon as possible;
a fix comes in a new release, and the report is credited in the changelog unless you'd rather it wasn't. Only the
latest release is supported.

## What sustau does and doesn't touch

sustau is a menu-bar app for macOS. It isn't sandboxed and isn't notarized by Apple; its whole bundle is ad-hoc
signed, and each release's `.dmg` has a SHA-256 beside it on the Releases page.

**It connects** only to ask GitHub, once a day, whether a newer version is out: one HTTPS request to
`api.github.com` carrying nothing but sustau's version, which Settings › General › *Check for updates* turns off
([NFR-3](specs/product/overview.md#nfr-3--one-request-a-day), [ADR 0008](specs/decisions/0008-new-version-check-in-v1.md)).
When you choose *Install and restart*, it also downloads that release's update archive and its signature from
`github.com` (and the GitHub host it redirects to), again with nothing but its version. Links in its Help menu open
in your browser.

**Updates** ([APP-10](specs/product/app-shell.md#app-10--updates), [ADR 0010](specs/decisions/0010-in-app-updates.md)):

- The addresses are built by sustau from this repository and the version, never taken from GitHub's answer.
- The archive, `sustau-<version>.zip`, must carry a valid Ed25519 signature (`.zip.sig`) by the update key, whose
  public half is built into the app; no build accepts another key. Once unpacked, the app must be sustau, at the
  version offered, and pass `codesign --verify --deep --strict`. Anything else is deleted and nothing is replaced.
- The private half of the update key is a secret of this repository's `release` environment, open only to release tags
  and used only by the release workflow's signing job (which runs none of the build's code or dependencies), with one
  offline backup; it is never in the repository. A leaked key alone can't push an update: the release still has to be
  published here.
- It replaces itself only where you can write without a password, and never asks for one.

**It never:**

- downloads or installs anything you didn't choose, or sends accounts, analytics or crash reports;
- asks for a permission: not the microphone, camera, screen recording, accessibility or input monitoring
  ([ADR 0001](specs/decisions/0001-permission-free-signals.md));
- records or receives sound, images, keystrokes or what's on the screen; it doesn't read window titles.

**It reads**, to time breaks and for Smart Pause:

- the time since the last keyboard, mouse or trackpad input, by type of input, not which keys;
- whether a microphone or camera is in use, and which process records from a microphone;
- which apps are running and which is in front, and the size and owner of their windows (to tell full screen);
- the reasons apps give for keeping the display awake (to tell video, and apps that keep the Mac awake);
- sleep, wake, lock, unlock and screensaver events, and the Accessibility display options;
- each display's desktop picture, when the break screen's background is *Wallpaper*.

**It writes and changes:**

- one folder, `~/Library/Application Support/local.sustau/`: its settings and history (`sustau.db`), a lock file,
  copies of sound files you add, and a damaged history file it has set aside;
- its own login item, through macOS's login items ([launch at login](specs/design/persistence.md#launch-at-login));
- its own app, when you choose *Install and restart*: the checked new version takes its place
  ([native layer](specs/design/native-macos.md));
- global keyboard shortcuts it registers for its own actions, and Esc only while one of its toasts is on screen;
- windows above everything else on every display during a break, which can't outlive the break
  ([NFR-2](specs/product/overview.md#nfr-2--never-leave-a-screen-covered));
- keeping the display awake during a break, when set;
- locking the screen when you ask it to, through macOS's own private function for it, or by putting the display to
  sleep if that's missing ([ADR 0005](specs/decisions/0005-lock-screen-private-api.md)).

How each of these is built: [specs/design/native-macos.md](specs/design/native-macos.md).
