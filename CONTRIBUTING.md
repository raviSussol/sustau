# Contributing to sustau

Thank you for helping. Bug reports, ideas and pull requests are all welcome. A security problem goes privately
instead: [SECURITY.md](SECURITY.md).

## Issues

Open one with a form: **Bug report**, **Idea**, or **Change** for agreed work that's ready to build.

- **A bug**: what you did, what you expected and what happened, with the sustau version (Settings › About), the macOS
  version and your displays. If a break misbehaved, `SUSTAU_TRACE=1` prints what the engine decided
  ([development switches](docs/DEVELOPMENT.md#development-switches)).
- **An idea**: what you'd like sustau to do for you, and when it matters. Check the
  [roadmap](specs/roadmap.md) first; it may be planned.

## Changes start with the specs

sustau is built spec first. A change starts as a change to [specs/](specs/README.md): the requirement and its
acceptance criteria, the design if a component's contract changes, a decision record if there were real
alternatives. Then the tests the criteria name, then the code. The loop, the requirement IDs and the trace:
[specs/README.md](specs/README.md).

For anything bigger than a fix, open an issue first and agree on the spec change there; it saves rewriting code.
Some things need a decision record before code: a new permission prompt, any network use, another private API.

## Before a pull request

- `npm run check` passes: the version check, rustfmt, clippy with `-D warnings`, the Rust tests, TypeScript, the UI
  tests, the requirement trace and the third-party notices ([setup](docs/DEVELOPMENT.md#setup)).
- No acceptance criterion of your change is still `→ todo`, and you've done its manual checks on a build.
- The specs, the roadmap and `CHANGELOG.md` (for anything a user would notice) change in the same pull request.
- A new or updated dependency: `npm run notices`, and say why it's needed. Prefer none.

**Style:** Rust 2024, clippy clean, rustfmt at width 120; SolidJS with strict TypeScript; Swift 6 in the native
layer. Code names the requirement it implements (`// SMP-1: …`), and a test says which criteria it proves
(`/// Proves SMP-1 AC1.`).

**Your own work only:** don't copy code, text, artwork or sounds from other apps, even ones you admire. Describe
what you want sustau to do, and build that.

## Working with an AI assistant

Welcome, on the same terms as any other help: you're the author. Understand and stand behind every line you send,
run `npm run check`, and do the manual checks on a build yourself; an assistant can't tick them for you. If an
assistant wrote a substantial part of a change, say so in the pull request, with what you checked by hand.

[AGENTS.md](AGENTS.md) tells any coding agent how sustau is built, and `.agents/skills/` has step-by-step guides
for a change, trying it, a review and a release. Claude Code also has [CLAUDE.md](CLAUDE.md) and `.claude/`: hooks
and allowed commands that automate the same checks.

## Commits and pull requests

- **Commits:** a short subject (with the requirement ID when there is one: `HIS-9: when the history file can't be
  used`), a blank line, then a body that says what changed and why.
- **Pull requests:** one change each, against `main`; the template asks for the rest: `Closes #<issue>`, what
  changed, which specs, and how you checked it (the tests, and the manual checks on a build). CI runs
  `npm run check`; a maintainer merges.

## Licence

sustau is licensed under the [Apache License 2.0](LICENSE). By contributing, you agree that your contribution is
licensed under it too (section 5 of the licence).
