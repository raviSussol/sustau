# Developing sustau

How to build, run, check and release sustau. What it must do and how it's built is in [specs/](../specs/README.md);
how to contribute, in [CONTRIBUTING.md](../CONTRIBUTING.md).

**Stack:** Tauri 2 (Rust) · a SolidJS interface shared by every OS · a Swift native layer on macOS (through
swift-rs). The layout follows the Tauri template (`src/` and `src-tauri/` at the root) plus a Rust workspace
(`crates/`). Type: SF Pro and SF Pro Rounded (system), Instrument Serif italic for headlines, Tiro Devanagari for the
wordmark. The architecture: [specs/design/architecture.md](../specs/design/architecture.md).

## Setup

Needs macOS 15 or later on Apple silicon, Xcode (Swift 6; CI uses Xcode 27), Rust 1.93 or later and Node 24 or
later.

```sh
npm install               # once
npm run dev               # the app with a hot-reloading interface
npm run build             # target/release/bundle/macos/sustau.app, for this Mac
npm run check             # the version check, rustfmt, clippy (-D warnings), cargo test, TypeScript, UI tests,
                          # requirement trace, third-party notices
npm run trace [-- --todo|--manual|--record <name>|--release]  # requirements against tests (specs/README.md)
npm run versions [-- --set <version>]  # one version in every file that records it
npm run notices           # regenerate THIRD_PARTY_NOTICES.md after a dependency change
npm run release:build     # the release build: sustau.app and sustau-<version>.dmg for Apple silicon, verified
npm run preview -- <dir> [<scenario>]  # render surfaces to PNGs offscreen (run `npm run vite:build` first)
npm run sim [-- file.json]  # replay a scenario through the break engine and print the timeline
```

CI runs `npm run check` on GitHub Actions for every push to `main` and every pull request
([check.yml](../.github/workflows/check.yml)); a tag builds a release ([below](#cutting-a-release)).

A debug build (`cargo build -p sustau`, then `target/debug/sustau`) loads the interface from the Vite dev server, so
start `npm run vite:dev` first (or use `npm run dev`). It isn't an app bundle, so it has no login item (General
shows the switch disabled); launch at login needs `npm run build`.

Your data lives in one SQLite file, `~/Library/Application Support/local.sustau/sustau.db`
([persistence](../specs/design/persistence.md)). Hand tests use `SUSTAU_FAST=1`, which keeps its own file beside
it.

## Development switches

Environment variables for `npm run dev` or the built binary
(`target/release/bundle/macos/sustau.app/Contents/MacOS/sustau`):

| Switch | Does |
|---|---|
| `SUSTAU_FAST=1` | Hand testing with a separate test profile (`sustau-fast.db`, so test breaks stay out of your real Activity pages). Each fast launch sets its rhythm to a break every **2 min**, short breaks **10 s**, long ones 1 min, heads-up 30 s before; after that they're ordinary settings: the Settings window shows them and changes apply at once. It runs beside the real app (one sustau per history file; a second one on the same file quits at once) and never registers a login item by itself |
| `SUSTAU_TRACE=1` | Print the engine's decisions and what the stage did with them (toast, overlay web views, sounds, keep awake, refusals); also on the hidden Debug page (⌥-click the panel's ring) |
| `SUSTAU_AUTOTEST="…"` | Scripted steps 3 s after launch, separated by `;` ([below](#autotest-steps)) |
| `SUSTAU_DEMO_HISTORY=1` | Seed a week of flagged sample history (removable in Data & privacy) |
| `SUSTAU_UPDATE_URL=<url>` | Debug builds and `SUSTAU_FAST` only: the new-version check (APP-14) asks this instead of GitHub, a `file:` URL or `http://localhost:…` serving a release's JSON (`{"tag_name":"v1.1.0","draft":false,"prerelease":false,"assets":[{"name":"sustau-1.1.0.zip"},{"name":"sustau-1.1.0.zip.sig"}]}`), to fake a newer release; without `assets` it has nothing to install. *Install and restart* (APP-10) then downloads the archive and its signature from beside that URL ([an update by hand](#an-update-by-hand)). With `SUSTAU_FAST` the check runs 10 s after launch, then every 2 min |
| `SUSTAU_DISPLAY=rt,ic,rm` | Force Reduce Transparency, Increase Contrast and Reduce Motion, without touching System Settings |
| `SUSTAU_POWER=64,battery` | Report a fixed battery to the break screen: `<percent>,battery`, `,charging` or `,ac`, or `none` for a Mac without one |
| `SUSTAU_DATA_DIR=<folder>` | Debug builds only: keep the history file in this folder instead of the app's data folder, e.g. one that can't be written, to see HIS-9 without touching the real one. Release builds ignore it |

### Autotest steps

- `panel`, `window:<page>`, `hide` (close the app window)
- `action:<id>`: `break`, `long`, `snooze5`, `demo`, `gallery:welcome`, `gallery:ready`, `gallery:history` and
  `gallery:history-unavailable` (the history file's toast), `gallery:type:<id>`, `gallery:sound:<cue>` (the theme in
  use: your file if your theme has one), `gallery:sound:mine:<theme>:<moment>`, `gallery:sounds:mine:<theme>`,
  `gallery:sound:tick` (clock ticking), `gallery:sounds:<theme>`, `gallery:check-in:<id>` (a check-in),
  `check-in-done`, `check-in-dismiss`; your breaks: `type:<id>`, `custom:<secs>`, `custom` (opens the panel's
  Custom… field), `ready-start:<id>`, `ready-later:<id>`, `ready-skip:<id>`
- `click:<label>:<css>` and `key:<label>:<key>` in web views whose label starts with `<label>` (e.g.
  `click:overlay:.skip`, `key:overlay:Escape`)
- `js:<label>:<code>`: a line of JavaScript in those web views; `log(x)` prints x in the terminal; no `;` inside
- `set:<key>:<json>`: a setting, as the Settings window would
- `shortcut:<action>`: as if a global shortcut was pressed: `break`, `pause`, `snooze5`, `panel`, `type:<id>`
- `sound:<theme>:<moment>:<path>`: a file for a moment of one of your sound themes, as a drop would
  (`sound:rain:start:/path/bowl.m4a`, `sound:rain:nudge:/path/drop.wav`)
- `present:<secs>`: count as at the keyboard for that long, so the rhythm runs without input
- `wait:<secs>`, `quit`

For example, a real break where Skip is tried during the hold, then after it:

```sh
SUSTAU_TRACE=1 SUSTAU_FAST=1 SUSTAU_AUTOTEST="action:break; wait:2; click:overlay:.skip; wait:5; click:overlay:.skip; wait:2; quit" \
  target/release/bundle/macos/sustau.app/Contents/MacOS/sustau
```

Your own breaks the same way (Coffee, End break; a custom 2-minute break, Cancel in its first minute). Lunch and
Stepping out lock the Mac, so leave them out of unattended runs:

```sh
SUSTAU_TRACE=1 SUSTAU_FAST=1 SUSTAU_AUTOTEST="action:type:coffee; wait:3; click:overlay:.end; wait:2; action:custom:120; wait:3; click:overlay:.cancel; wait:2; quit" \
  target/release/bundle/macos/sustau.app/Contents/MacOS/sustau
```

Settings › *Heads-up & alerts* and *Break screen* have **Preview** buttons and **Run demo**: they show the real
surfaces (toast, orb or cursor countdown, break screen, pills) with their sounds, without touching the engine.
Settings › *Sounds* plays each theme's whole sequence and each moment on its own. `SUSTAU_FAST=1` keeps its own
settings and history, so `set:` steps in a fast run don't touch your real settings.

### An update by hand

*Install and restart* (APP-10) replaces the app it runs from, so try it only on a copy outside Applications, on the
test profile: with `SUSTAU_FAST`, sustau refuses to replace a copy in any `Applications` folder (it says *Update by
hand*). A debug binary isn't an app bundle, so it always says *Update by hand*. Only an archive signed with the
update key installs, and only the release workflow has it, so the newer version is a pre-release the workflow made
([release](../specs/design/release.md)).

Keep your everyday sustau running the whole time, and never open a test copy from Finder. A copy opened without
`SUSTAU_FAST` (a double-click, or the launch that follows *Open Anyway*) uses your real profile; with your own sustau
running, it finds the profile in use and quits before it reads or writes anything.

1. Download the older pre-release's `.dmg` from its draft **in a browser** (so it's marked as downloaded, as people's
   copies are), open it, and drag the app with Finder into a new folder, `~/sustau-rc1`. Open it once on the test
   profile, `open -n --env SUSTAU_FAST=1 ~/sustau-rc1/sustau.app`; macOS refuses it, so choose *Open Anyway* in
   System Settings › Privacy & Security. Then stop any copy it left running by its PID
   (`pgrep -f sustau-rc1/sustau.app`).
2. Download the newer one's archive into its own folder:
   `gh release download v1.2.0-rc.2 --pattern 'sustau-*.zip*' --dir ~/sustau-rc2`.
3. In `~/sustau-rc2`, write `latest.json` naming the newer version as published, with its assets, and serve the
   folder: `python3 -m http.server 8765 --bind 127.0.0.1 --directory ~/sustau-rc2`.

   ```json
   {"tag_name": "v1.2.0-rc.2", "draft": false, "prerelease": false,
    "assets": [{"name": "sustau-1.2.0-rc.2.zip"}, {"name": "sustau-1.2.0-rc.2.zip.sig"}]}
   ```

4. Run the older copy, then choose *Install and restart*:

   ```sh
   SUSTAU_FAST=1 SUSTAU_TRACE=1 SUSTAU_UPDATE_URL=http://127.0.0.1:8765/latest.json \
     ~/sustau-rc1/sustau.app/Contents/MacOS/sustau
   ```

   It reopens as the newer version, on the test profile (the `SUSTAU_*` switches but `SUSTAU_AUTOTEST` go along),
   with no *Open Anyway*. Stop it by its PID.

To see a bad archive refused, put a fresh copy of the older app in `~/sustau-rc1`, run it as in step 4, and serve, in
place of the real files, a `.zip` with one byte changed, or a `.zip.sig` made with another key. These checks don't
need the downloaded mark, so copy the app from the open `.dmg` without it, and no *Open Anyway* is needed:
`rm -rf ~/sustau-rc1/sustau.app && ditto --noqtn "/Volumes/sustau 1.2.0-rc.1/sustau.app" ~/sustau-rc1/sustau.app`.
Another key's signature for the real archive:

```sh
node -e 'const c = require("crypto"), f = require("fs"), z = process.argv[1], k = c.generateKeyPairSync("ed25519");
  f.writeFileSync(z + ".sig", c.sign(null, f.readFileSync(z), k.privateKey))' sustau-1.2.0-rc.2.zip
```

Either must leave the copy as it was. A copy in a folder you can't write (`chmod a-w ~/sustau-rc1`) says *Update by
hand*.

## Previews

`npm run preview -- <dir>` renders every surface to a PNG in an offscreen web view with a mocked Tauri runtime
(`scripts/preview/`), for looking at the interface without running the app; add a scenario name to render one
(`npm run preview -- /tmp/shots panel`). Build the interface first (`npm run vite:build`). The README's screenshots
come from these.

## How a change is made

Spec first: a change starts as a change to `specs/`, then its tests, then the code, and is done when `npm run
check` passes, its manual checks are done, the roadmap is ticked and `CHANGELOG.md` has a line for anything a user
would notice. The whole loop, the requirement IDs and what `npm run trace` checks: [specs/README.md](../specs/README.md).

## Cutting a release

What must be true before a release, and how the build and CI work: [specs/design/release.md](../specs/design/release.md).
The steps:

1. On a branch, move `[Unreleased]` in `CHANGELOG.md` to `## [<version>] - <date>`, and leave an empty
   `[Unreleased]` above it.
2. `npm run versions -- --set <version>`, then `npm run check`.
3. `npm run release:build`, check the build by hand, and write its record: `npm run trace -- --record v<version>`,
   then check every line on that build ([verification](../specs/verification/README.md)).
4. Merge by pull request; on the merged `main`, `git tag v<version>` and `git push origin v<version>`.
5. The release workflow checks, builds and verifies, packs the update archive and signs it with the update key (in a
   job of its own), and makes a draft release. When it's green, read the draft on the Releases page (notes, the `.dmg` and its `.sha256`,
   `sustau-<version>.zip` and its `.zip.sig`), and publish it.

**The update key** (APP-10): the secret `SUSTAU_UPDATE_KEY` of the `release` environment (open only to `v*` tags, with
the maintainer as required reviewer: approve the *sign* job when a release runs) holds its private half, for the
workflow's signing job (`scripts/release/update-archive.mjs sign`); its public half is `UPDATE_KEY` in
`crates/sustau-core/src/update.rs`. It's made once, with `node scripts/release/update-key.mjs <file outside the
repository>`, which prints only the public half; then `gh secret set SUSTAU_UPDATE_KEY --env release < <file>`, one copy
in a password manager, and the file deleted. Never lose it, and never make a new one lightly: installed copies accept
only this key, so a new one means everyone updates by hand once more ([release](../specs/design/release.md)). A release
with a changed update path gets the hand test above.

A failed run: fix it on `main`, delete the tag (`git push --delete origin v<version>`, `git tag -d v<version>`) and
any draft it left, and tag again. To try the release build on CI without releasing, tag a pre-release version
(`1.0.0-rc.1`, set with `npm run versions -- --set`); its draft is marked as a pre-release. Delete it afterwards.

**A fix release while `main` holds unreleased work** (e.g. `1.0.1` while `main` is on its way to 1.1):

1. The first time, make the release branch from the tag and push it: `git switch -c release/1.0 v1.0.0`,
   `git push -u origin release/1.0`.
2. Fix on a branch off `release/1.0`, with its issue, and open the pull request **into `release/1.0`** (*Check*
   runs on it as on any pull request). In the same pull request: the `CHANGELOG.md` section `## [1.0.1] - <date>`
   and `npm run versions -- --set 1.0.1`.
3. Merged, tag the tip of `release/1.0`: `git tag v1.0.1` and `git push origin v1.0.1`. The release workflow runs as
   for any tag. The fix only touched what it fixed, so the record names the criteria it could affect and notes the
   rest as unchanged since the last release.
4. Bring the fix into `main` by its own pull request (`git cherry-pick`), with the same `[1.0.1]` section in
   `main`'s changelog below `[Unreleased]`.

## Layout

| Path | What |
|---|---|
| `crates/sustau-core` | Settings, SQLite history and stats, day arithmetic, the break engine, synthesised sounds. No Tauri, no OS calls |
| `crates/sustau-platform` | `Platform` trait; macOS implementation in Swift (`native/SustauMac`); stub elsewhere |
| `src-tauri` | Tauri app crate: setup, commands, the engine thread (`runner.rs`), the stage that turns break effects into surfaces and sound (`stage.rs`), tray, `tauri.conf.json`, capabilities, icons |
| `src` | SolidJS interface: surfaces (`surfaces/`) on a shared design system (`design/`), helpers (`lib/`) |
| `scripts` | `trace.mjs` (requirement trace), `version.mjs` (one version everywhere), `notices.mjs` (third-party notices, with `licenses/`), `release/` (release build and verify, the update key and archive), `preview/` (offscreen renders) |
| `specs/` | What sustau must do and how it's built ([specs/README.md](../specs/README.md)) |
| `docs/` | This guide, the [user guide](user-guide.md), and the README's screenshots (`images/`) |
| `design/` | Icon concepts (the Chautari mark and alternatives) and `icons/app-icon.svg`, the source of the app icon: regenerate `src-tauri/icons` with `npx tauri icon design/icons/app-icon.svg -o <tmp>` and copy `32x32.png`, `128x128*.png`, `icon.png`, `icon.icns` |
| `.github` | `workflows/`: `check.yml` (every push and pull request) and `release.yml` (a tag); `ISSUE_TEMPLATE/` (bug report, idea, change) and the pull request template |
| `AGENTS.md`, `.agents/skills/` | For any coding agent: how sustau is built and changed, and skills (Agent Skills format) for a change, trying it, a review and a release |
| `CLAUDE.md`, `.claude/` | Claude Code only: imports `AGENTS.md`; hooks, allowed commands, the `spec-reviewer` subagent, and `skills`, a link to `.agents/skills`. Personal settings go in `.claude/settings.local.json` |
| `CHANGELOG.md` | What changed for the person using it, per release |
| `LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES.md` | sustau's licence, its notice, and everyone else's (generated); the app carries all three |
