# Release

How a version is numbered, built, checked and delivered. No updater in v1.0
([ADR 0006](../decisions/0006-no-updater-in-v1.md)), only a check that tells ([ADR 0008](../decisions/0008-new-version-check-in-v1.md)).

## Versions

Semantic versioning, one number for the whole app. `0.x` until v1.0. A change that would lose people's settings or
history is never made, so a major version means a big change in behaviour, not a break in data. A pre-release
(`1.0.0-rc.1`) is for trying a release build; it isn't announced.

- **Where it's written:** `package.json`, `package-lock.json`, `src-tauri/tauri.conf.json` (the app's version on the
  Mac), `[workspace.package]` in `Cargo.toml` (every crate) and the crates in `Cargo.lock`.
- **One version everywhere:** `scripts/version.mjs` fails when those disagree. `npm run check` runs it, so a pull
  request can't make them drift; the release workflow also fails unless the tag is `v` + that version.
- `npm run versions -- --set <version>` writes a version into all of them.

## Before a release

1. `npm run check` passes, and `npm run trace -- --release` (no v1 acceptance criterion still to build).
2. A verification record for this build, named for its tag (`npm run trace -- --record v<version>`,
   [verification](../verification/README.md)), with no unexplained `[ ]`: each manual criterion is checked, or
   left with a note saying why (*not checked: no second display*). The notes are what the release wasn't tried
   on.
3. `CHANGELOG.md` has the version's section, `## [<version>] - <date>`: what changed for the person using it.

## Build and delivery

- **The release build** (`npm run release:build`, `scripts/release/build.sh`): `sustau.app` for Apple silicon only
  ([ADR 0007](../decisions/0007-apple-silicon-only.md); `tauri build --target aarch64-apple-darwin`), ad-hoc signed
  as a whole bundle (`signingIdentity: "-"`), and `sustau-<version>.dmg` holding it beside a link to Applications,
  with `sustau-<version>.dmg.sha256`, in `target/aarch64-apple-darwin/release/bundle/dmg/`. `npm run build` stays the
  quick build for development.
- **Licences inside:** the app carries `LICENSE`, `NOTICE` and `THIRD_PARTY_NOTICES.md` in `Contents/Resources/`
  (the bundled software's licences ask for their notices to travel with it), and its *Get Info* shows the copyright.
  `scripts/notices.mjs` generates the notices from `Cargo.lock` and `package-lock.json`: the crates linked into the
  app and the npm packages and fonts in its interface. `npm run check` fails when they're out of date.
- **Checked as built** (`scripts/release/verify.sh`, on the `.app` and on the app inside the `.dmg`): arm64 code and
  nothing else, built for the bundle's minimum macOS (15.0); the licence files are there; `codesign --verify --deep
  --strict` passes and the signature is ad-hoc; the version is the one being released.
- **The `.dmg` comes from `hdiutil`,** not Tauri's dmg bundler: that one lays out the window by scripting Finder,
  which needs a permission on a Mac and is skipped on CI. The image is the same wherever it's built.
- **A tag `v<version>`** runs the release workflow (*CI*): check, build, verify, then a **draft** GitHub Release
  named for its tag (`v1.0.0`) with the `.dmg`, its `.sha256`, and the version's `CHANGELOG.md` section as its notes.
  A pre-release is marked as one, and takes the `[Unreleased]` section when it has none of its own. A person reads
  the draft and publishes it; nothing reaches people before that.
- People get new versions from the Releases page. Once one is published, sustau's daily check tells them (APP-14,
  [ADR 0008](../decisions/0008-new-version-check-in-v1.md)); *Watch → Releases* on GitHub does too. Only a published
  release counts: a draft or a pre-release is never told. Each
  new download is opened past macOS's warning for downloaded apps once (ADR 0006). The README and the user guide say
  how to install and update.
- When the updater comes (APP-10, v1.x), CI also signs an update archive and publishes the feed file; the update
  key's private half stays out of the repository.

## Fixes while the next version is under way

`main` may hold work for the next minor version that isn't ready. A fix for the released version then ships as a
patch (`1.0.1`) from a branch off its tag, `release/1.0`, without that work; the fix also goes into `main`.

## Releasing

The steps (changelog, version, build and record, tag, publish the draft) are in the developer guide:
[cutting a release](../../docs/DEVELOPMENT.md#cutting-a-release). They must leave everything above true.

## CI

Two workflows on GitHub Actions, on the same runner and toolchain:

- **Check** (`.github/workflows/check.yml`) runs `npm run check` on every push to `main`, on every pull request, and
  by hand. A newer push to the same branch or pull request cancels the run in progress.
- **Release** (`.github/workflows/release.yml`) runs on a tag `v*`: the version against the tag, `npm run check`,
  `npm run trace -- --release`, `npm run release:build`, then the draft release. It needs no secrets: the app is
  ad-hoc signed and has no updater; the workflow's own token makes the draft.

Both:

- **Runner:** GitHub's `xcode-27` image (macOS, Apple silicon) with its default Xcode 27; the Swift package and
  Tauri's macOS code build only on macOS. It's the release's own architecture, so nothing is cross-built.
- **Toolchain:** Rust at the workspace's `rust-version` (with rustfmt, clippy, and llvm-tools for swift-rs), so CI
  lints with the same Rust as a local check. Node 24.
- **Caches:** Cargo (registry and dependencies' builds) and npm, saved by *Check*. *Release* restores them from
  `main` and saves none: a cache made under one tag is never read by another. *Check* doesn't build the frontend:
  clippy and the tests don't need `dist/`, which only a release build (`tauri build`) embeds.
- **Limits:** *Check* runs the check and nothing else, with a 30-minute limit; *Release* runs only on a tag, with a
  60-minute limit. The repository is public, so GitHub's standard runners cost nothing.
