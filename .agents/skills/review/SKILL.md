---
name: review
description: Review a sustau change (the working tree, a branch or a pull request) against CONTRIBUTING.md and the specs — spec first, requirement IDs and the trace, tests that prove their criteria, the architecture rules, both language catalogues, changelog and roadmap, and real bugs. Use before opening a pull request, or when asked to review one. Read-only.
---

# Review a change

Review only: don't edit files. `AGENTS.md` points at the rules; read it first if you haven't.

## Get the change

- A branch: `git diff main...HEAD` and `git status`.
- A pull request: `gh pr diff <n>` and `gh pr view <n>`.

Read the whole of each changed file where the diff isn't enough, and the spec files it touches. Run
`npm run trace`; on a Mac with time, the tests for what changed too.

## Check, and report only what's actually wrong

1. **Spec first.** A change in behaviour has its requirement and acceptance criteria in `specs/product/` in the
   same change; a changed contract has its `specs/design/` update; a choice between real alternatives has a
   decision record. A fix the specs already describe needs none.
2. **Trace.** IDs well formed and new ones not reusing an old number; each `→ test` names a test that exists and
   has a `/// Proves …` line for that criterion; code names the IDs it implements; no criterion of this change
   left `→ todo` unless the person agreed.
3. **Tests prove the criteria.** A test that passes whatever the code does, or proves less than its criterion
   says, is a finding.
4. **Architecture.** No clock, thread, I/O or OS call in `sustau-core`; break rules decided in Rust, not in a
   surface or in Swift; Swift draws no UI and shows no words; the FFI stays JSON over a C ABI.
5. **Boundaries.** A new permission prompt, network use, private API or dependency without a decision record (and
   for a dependency, `npm run notices`) is a blocking finding.
6. **Words.** Every new string in both `locales/en.json` and `locales/ne.json`, keys literal at the call site,
   numbers through placeholders; Nepali that looks machine-made is flagged for the native speaker.
7. **Records.** `CHANGELOG.md` under `[Unreleased]` for anything a user would notice, the roadmap ticked, the user
   guide updated if how sustau is used changed; no generated file hand-edited; no verification record edited.
8. **Correctness.** Real bugs: logic, edge cases at midnight and the 04:00 day boundary, sleep and wake, several
   displays, a second instance, the history file unusable.

## Report

Each finding with its file and line, what's wrong and why it matters, most serious first; say which are
blocking. What can't be checked where you are (a manual criterion, Swift off a Mac) is said, not guessed. If
nothing's wrong, say that in one line.
