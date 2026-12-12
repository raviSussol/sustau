# AGENTS.md

How to work on sustau, for AI coding agents and the people driving them. It's a map: the rules live in
[CONTRIBUTING.md](CONTRIBUTING.md), [specs/README.md](specs/README.md) and [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md),
so read those for anything this file only points at.

## The project

A menu-bar break reminder for macOS (Apple silicon, macOS 15+). Tauri 2 (Rust), a SolidJS interface, a Swift 6
native layer linked by `swift-rs`. Everything stays on the Mac; one network request a day (the new-version check).

| Path | What |
|---|---|
| `crates/sustau-core` | The engine (a pure state machine), Smart Pause rules, check-ins, sounds, settings, history. No Tauri, no OS calls |
| `crates/sustau-platform` | The `Platform` trait; macOS in Swift (`native/SustauMac`) behind a C ABI; a stub elsewhere |
| `src-tauri` | The app: engine thread (`runner.rs`), effects to surfaces (`stage.rs`), commands, tray, `autotest.rs` |
| `src` | SolidJS surfaces (`surfaces/`) on one design system (`design/`), helpers (`lib/`) |
| `locales` | `en.json` (the source) and `ne.json`: every string, read by the UI and by Rust |
| `specs` | What sustau must do (`product/`), how it's built (`design/`), why (`decisions/`), when (`roadmap.md`) |
| `scripts` | `trace.mjs`, `version.mjs`, `notices.mjs`, `release/`, `preview/` |

## Commands

```sh
npm install                      # once
npm run check                    # what CI runs; must pass before a change is done
npm run trace                    # requirements against tests (fast); -- --todo, --manual
cargo test -p sustau-core        # the engine and everything else in core
npm run test:ui                  # Vitest for the surfaces
npm run sim -- file.json         # replay a scenario through the engine, print the timeline
npm run vite:build && npm run preview -- /tmp/shots [scenario]   # render surfaces to PNGs, no app
npm run dev                      # the app, hot-reloading interface
```

`npm run check` is: the version check, `cargo fmt --check`, clippy with `-D warnings`, `cargo test --workspace`,
`tsc`, the UI tests, the trace and the third-party notices check. The Swift package and `src-tauri` build only on
macOS. Elsewhere (a Linux sandbox) run what you can: `cargo test -p sustau-core`,
`cargo clippy -p sustau-core --all-targets -- -D warnings`, `npm run typecheck`, `npm run test:ui`, `npm run trace`;
and say in the pull request what you couldn't run.

## How a change is made: spec first

1. **Spec.** Change the requirement and its acceptance criteria in `specs/product/`; the design in `specs/design/`
   if a component's contract changes; a decision record in `specs/decisions/` if there were real alternatives.
2. **Tests** the criteria name. They fail first.
3. **Code** that makes them pass.
4. **Done:** `npm run check` passes, no criterion of the change is still `→ todo`, the manual criteria are listed
   for a person to check, the roadmap is ticked, `CHANGELOG.md` has a line for anything a user would notice.

If the code shows the spec is wrong, stop and change the spec first. A fix the specs already describe needs no
spec change.

## Conventions the trace checks

- A requirement is `### SMP-1 · Title` in exactly one `specs/product/` file. IDs are never reused or renumbered;
  a dropped one is marked *Dropped* and kept. A new one takes the next number for its prefix.
- Each acceptance criterion ends with `→ test <file>::<name>`, `→ manual` or `→ todo`. A Rust test is named by its
  `fn`, a Vitest one by its exact title.
- A test says what it proves on the line above it: `/// Proves SMP-1 AC1, AC2; SMP-3 AC1.` (the same `///` line in
  TypeScript). One that only supports a manual criterion says `/// Checks ACC-2 AC1.`
- Code names the requirement it implements: `// SMP-1: …`. Every ID mentioned anywhere must exist in `product/`.

Run `npm run trace` after touching specs or tests; it's quick and says exactly what's wrong.

## Rules of the code

- **The engine is pure**: `Engine::reduce(now, input) → effects`. No clock, thread, I/O or OS call in
  `sustau-core`; behaviour is tested there with a simulated clock.
- **The engine decides.** The UI and Swift send intents and signals; rules (the skip hold, snooze limits, what
  holds a break) live in Rust. Surfaces render what they're sent and never decide break logic.
- **Web draws, native hosts.** Swift creates and places windows, provides materials and motion, and reports
  signals; it never draws UI and shows no words of its own.
- **A narrow FFI**: C ABI, JSON strings, one event callback ([native-macos.md](specs/design/native-macos.md)).
- **Words**: a new string goes into `locales/en.json` and `locales/ne.json` in the same change, with a literal
  key at the call site. Numbers go in through placeholders and the formatting helpers, never typed into a string.
  If you can't write the Nepali well, add your best draft and say so in the pull request: a native speaker
  checks it ([languages.md](specs/design/languages.md)).
- **Style**: Rust 2024, rustfmt at width 120, clippy clean; SolidJS with strict TypeScript (no Solid 1-only APIs
  beyond the core primitives); Swift 6 with `@MainActor` surfaces.

## Ask before

These need a person's decision, usually a decision record, before any code:

- a permission prompt, any new network use, or another private API (ADRs 0001, 0005, 0008);
- a new or updated dependency (then `npm run notices`, and say why; prefer none);
- changing a requirement's meaning rather than its wording, or dropping one.

## Never

- Copy code, text, artwork or sounds from other apps: describe what sustau should do, and build that.
- Hand-edit generated files: `THIRD_PARTY_NOTICES.md` (`npm run notices`), the version in its many files
  (`npm run versions`).
- Edit a verification record in `specs/verification/` for a later build, or tick a manual check you didn't do
  on a build yourself.
- Bump the version, tag or publish a release: that's a maintainer's job ([release](specs/design/release.md)).
- Run the app against the person's real profile: use `SUSTAU_FAST=1`, which keeps its own settings and history.
  Lunch and Stepping out lock the Mac, so leave them out of unattended runs.

## Seeing a change work

Tests first; then, for what tests can't reach, on a Mac ([DEVELOPMENT.md](docs/DEVELOPMENT.md#development-switches)):

- `SUSTAU_TRACE=1` prints what the engine decided and what the stage did.
- `SUSTAU_AUTOTEST="action:break; wait:2; click:overlay:.skip; wait:2; quit"` drives the app without hands
  ([steps](docs/DEVELOPMENT.md#autotest-steps)).
- `npm run preview` renders surfaces offscreen, also with `?display=rt,ic,rm`, `?lang=ne` and `?lang=qps`.

## Skills

Step-by-step guides in `.agents/skills/`, in the [Agent Skills](https://agentskills.io) format; read the one that
fits before you start:

- `spec-change`: new or changed behaviour, spec first.
- `try-it`: see a change work (sim, previews, the app driven on a test profile).
- `review`: review a change before its pull request, or a pull request.
- `release`: a maintainer's release checklist, only when the person asks for one.

Claude Code also has `CLAUDE.md` and `.claude/` (hooks, allowed commands, a reviewer subagent, and `.claude/skills`
linking to these skills). They automate checks; they add no rules. Every rule is in this file and the skills.

## Commits and pull requests

- One change per pull request, against `main`, from a branch, with an issue first: the description starts
  `Closes #<issue>` and follows [the template](.github/pull_request_template.md).
- Commit subject short, with the requirement ID when there is one (`HIS-9: when the history file can't be used`),
  then a body saying what changed and why.
- CI runs `npm run check` on macOS; a maintainer merges.

## Writing

Specs and docs use plain words, short sentences and British spelling (*behaviour*, *colour*, *licence*). Specs say
what sustau does now, with no dates or "as built"; history lives in git, the decision records and the changelog.
Docs link to specs for the rules rather than restating them.
