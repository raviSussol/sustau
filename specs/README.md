# sustau specs

sustau is built spec first: a change starts as a change to these files, and the code follows them. They say what
sustau **must** do and how it's built, and always describe it as it is now; history lives in git, the decision
records and the changelog.

| Folder | Answers | Organised by |
|---|---|---|
| [`product/`](product/) | **What** sustau does, for the person using it: requirements and their acceptance criteria | feature area |
| [`design/`](design/) | **How** it's built: components, their contracts, invariants and limits | component |
| [`decisions/`](decisions/) | **Why** a choice was made when there were real alternatives (ADRs) | number, oldest first |
| [`roadmap.md`](roadmap.md) | **When**: milestones, scope and status | milestone |
| [`verification/`](verification/) | **Proof** for a build: the manual criteria, checked by hand | build |
| [`glossary.md`](glossary.md) | The words used throughout, one meaning each | term |

**Specs or docs?** Specs are written before the code and say what it must do; if code and spec disagree, the code
is wrong or the spec changes first. Documentation (the [user guide](../docs/user-guide.md), the
[development guide](../docs/DEVELOPMENT.md), and the README, CONTRIBUTING and SECURITY files) is written after the
code and says how to use it or work on it, linking here for the rules rather than restating them. A sentence about
what sustau must do belongs here; one that says what to click or run belongs in the docs. Personal plans and research
stay out of both (`notes/`, local).

The design files: [architecture](design/architecture.md) (layers, process, repository, risks),
[engine](design/engine.md), [Smart Pause](design/smart-pause.md), [stage](design/stage.md) (effects to surfaces and
the events the UI gets), [native macOS](design/native-macos.md), [native Windows](design/native-windows.md),
[sounds](design/sounds.md), [check-ins](design/check-ins.md), [persistence and robustness](design/persistence.md),
[settings reference](design/settings.md), [commands](design/ipc.md) (UI to Rust), [testing](design/testing.md),
[release](design/release.md), [languages](design/languages.md).

## Requirements

Every requirement has a stable ID: an area prefix and a number (`SMP-1`). An ID is never reused or renumbered,
even when the requirement is dropped (mark it *Dropped* and keep it). It lives in exactly one product file, under
a heading of its own:

```markdown
### SMP-1 · Microphone in use
**Scope** v1 · **Default** on

What the person sees and can choose, in plain words. No dates, no "as built", no milestone names.

**Settings** `smartMic`, …

**Acceptance**
- **AC1** A testable statement of behaviour. → test `crates/sustau-core/src/smart/tests.rs::the_mic_waits_5s_to_hold_and_3s_to_let_go`
- **AC2** Something only a person at the Mac can check. → manual
- **AC3** Agreed, but not built yet. → todo
```

- **Scope**: `v1`, `v1.x`, `later` or `Dropped`. Only `v1` requirements must have acceptance criteria.
- **Acceptance**: each criterion ends with what proves it: `→ test <file>::<name>` (the test must exist),
  `→ manual` (a hands-on check; together they are the manual checklist for a release), or `→ todo` (agreed and
  specified, not built yet; it becomes a test or a manual check when it's built).
- A test is named as its language names it. Rust: `file.rs::fn_name`, a `#[test] fn`. TypeScript (Vitest):
  `file.test.tsx::its title`, a `test("its title", …)` or `it("its title", …)` in that file, matched exactly:
  ``→ test `src/surfaces/Toast.test.tsx::a toast's heading and title are announced when it appears, without moving focus` ``.
- A test says which criteria it proves, just above it: `/// Proves SMP-1 AC1, AC2; SMP-3 AC1.` (the same line in
  TypeScript). A test that supports a manual criterion without proving it says `/// Checks ACC-2 AC1.`
- Code mentions the ID it implements (`// SMP-1: …`), so a search finds every place.

`npm run trace` checks all of this, and `npm run check` runs it:

- every requirement in `product/` has a scope, and each `v1` one has acceptance criteria;
- every `→ test` names a test function that exists in that file and says it proves that criterion;
- every ID mentioned in code, design or decisions is defined in `product/`;
- every criterion a [verification record](verification/README.md) names still exists.

`npm run trace -- --todo` lists what's still to build, `--manual` the hands-on checks, `--record <name>` writes a
verification record, and `--release` fails while any v1 criterion is still *todo*.

## How a change is made

1. **Spec.** Edit or add the requirement and its acceptance criteria; update the design if a component's
   contract changes; write a decision record if there were real alternatives. This is the part that's agreed.
2. **Tests.** Write the tests the criteria name. They fail first.
3. **Code.** Make them pass. Keep the design's rules (below).
4. **Done.** `npm run check` passes (tests, trace), no criterion of the change is still *todo*, the manual
   criteria are checked, the roadmap item is ticked, and the change has a line in `CHANGELOG.md`.

If the code shows the spec was wrong or can't be built as written, stop and change the spec first.

## Design rules

- **Functional core, imperative shell.** `sustau-core` has no I/O and no clock of its own: the engine is a pure
  reducer (`Engine::reduce(now, input) → effects`), so behaviour is tested with a simulated clock.
- **Ports and adapters.** Everything the OS does goes through the `Platform` trait (`sustau-platform`); the macOS
  adapter is Swift behind a C ABI, other OSes get their own adapter.
- **The UI renders and asks.** Surfaces show what they're sent and answer with intents; they never decide break
  logic.
- **No permission prompts** unless a decision record says why.
