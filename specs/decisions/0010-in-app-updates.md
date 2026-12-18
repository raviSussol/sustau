# 0010 · In-app updates, in the native layer

**Status** Accepted · 2026-12-18 · **Applies to** APP-10, APP-14, APP-12, NFR-3 · **Partly supersedes**
[0006](0006-no-updater-in-v1.md): its "no updater"

## Context

Since [ADR 0008](0008-new-version-check-in-v1.md), sustau tells you once a day when a new version is out. Updating is
still by hand: quit sustau, download the `.dmg`, drag the app onto Applications, answer Finder's *An older item named
"sustau" already exists…* with **Replace**, then get past macOS's warning for downloaded apps with *Open Anyway*.
That is five steps and two system dialogs for every release, and a wrong click (*Keep Both*) leaves two copies.
[ADR 0006](0006-no-updater-in-v1.md) said to revisit "when reopening each new download proves annoying". It has.

APP-10 already said what an update must be: offered by the toast, installed only when you choose it and never during
a break, signed, and refused when the signature doesn't match.

## Decision

- **sustau updates itself when you choose it** (APP-10), built on APP-14's check. The answer that check already gets
  from GitHub lists the release's files, so no extra feed is needed: it's read only to learn that the release has
  an update archive. The addresses are built by Rust from the repository and the version, like every other link.
- **Offered, told once.** When a newer version is installable, the toast offers *Install and restart* beside *Later*
  and *What's new*, and About does too. The toast keeps APP-14's rule, each version told once; APP-10 used to say
  *Later* would ask again the next day, and no longer does. About offers it for as long as it's newer.
- **Each release carries an update archive**: `sustau-<version>.zip` (the app, packed with `ditto`) and
  `sustau-<version>.zip.sig`, an Ed25519 signature over it. The release workflow signs it with Node's built-in
  `crypto`, using the private key from a repository secret. The public half is built into the app, and no build
  accepts any other key.
- **The download happens only when you choose *Install***, through macOS's own networking in the native layer
  (`URLSession`, ephemeral, the same rules as the check: nothing but sustau's version in the `User-Agent`).
- **Nothing is touched until everything checks out**: the signature (CryptoKit's Ed25519, part of macOS) against the
  built-in key; once unpacked, the bundle's identifier is sustau's and its version is the one offered;
  `codesign --verify --deep --strict` passes. Any failure deletes the download, keeps the running version, and says
  *Couldn't update*, with *Download* for the release's page.
- **The swap**: once nothing of a break is on screen (Rust decides, in `sustau_core::update`), sustau saves as on any
  quit; the new app replaces the running one in one step, as the last thing before exit; a small helper opens the new
  copy once the old process has gone, so the history file's single-instance lock is free. It doesn't ask before
  quitting (APP-12). If the swap fails, sustau doesn't quit.
- **No password, ever.** If sustau can't replace itself (a standard account, a copy installed by another user, one
  running from the disk image or translocated from where it was downloaded), it says to update by hand, as now.
- **No new dependency and no permission prompt.** Rust decides what's newer, what's installable and when to install;
  Swift downloads, checks and swaps, and shows no words of its own.

## Alternatives

- **Tauri's updater plugin**: well tried, with the same idea (a signed archive, a key built into the app). But it adds
  the plugin and its own HTTP client, archive and signature crates to the app, makes its requests from Rust rather
  than macOS's networking (against ADR 0008), and needs its own feed file published with each release.
- **Sparkle**, the usual updater for Mac apps: proven, also Ed25519. It's a framework with its own windows and
  wording, which breaks "web draws, native hosts" and the two languages, and the largest dependency of the three.
- **Stay by hand** ([ADR 0006](0006-no-updater-in-v1.md), with the README now naming Finder's dialog): no work, no key
  to keep, but every update keeps the five steps.

## Consequences

- Updating becomes one click and a restart. A file `URLSession` downloads isn't marked as downloaded from the
  internet (checked: a download from a local server carries no `com.apple.quarantine`, and sustau doesn't set
  `LSFileQuarantineEnabled`), so macOS doesn't stop the new copy and *Open Anyway* isn't needed again.
- **One last update by hand**: people reach the first version with the updater the old way; from then on updates
  install themselves. A release without an update archive (1.1.1 and before) is told as before, with nothing to
  install.
- **The update key must never be lost.** Without it, no installed copy can take another update, and everyone has to
  install by hand once more, onto a build with a new key. Its private half lives in the repository's secrets and in
  one offline backup, never in the repository. A leaked key alone can't push an update: the release still has to be
  published on this repository.
- **A bad release can strand people.** There's no rollback: a version whose updater or first launch is broken can
  only be left by downloading a fixed one by hand. The hand test of each release that changes the update path, and
  publishing drafts only after they're checked, are what guard against it.
- NFR-3 widens: besides the daily check, the two downloads of a release's archive and signature, only when you choose
  *Install*. With *Check for updates* off, sustau still connects to nothing unless you check by hand.
- The release workflow needs its first secret, and [release](../design/release.md) says so. A hand test of the swap
  needs a pre-release made by the workflow, since only it can sign.
- *Launch at login* is registered for the copy that registered it; with ad-hoc signing a new copy may not count as the
  same one, so the first launch of a new version registers again when it's on and not registered.
- **If sustau is ever notarized** (a Developer ID), macOS's App Management protection and the login item need
  checking again with the swap.
