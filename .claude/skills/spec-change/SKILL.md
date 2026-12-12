---
name: spec-change
description: Make a sustau change spec first — add or change a requirement and its acceptance criteria in specs/product/, write the tests they name, then the code, and finish with the trace, roadmap and changelog. Use for any new behaviour or changed behaviour in sustau (a feature, a setting, a rule), not for a fix the specs already describe.
---

# A change, spec first

The loop and its rules are in `specs/README.md`; read it once if you haven't. This is the order to work in.

## 1. Find where it belongs

- The product file by area. Prefixes: `ADB` absence · `ACC` accessibility · `APP` app shell · `PRE` before a break ·
  `BRK` break screen · `TYP` break types · `CHK` check-ins · `DSC` discipline · `HIS` history · `NOT` notifications
  (also in smart-pause.md) · `NFR` overview · `SCH` scheduling · `SMP` Smart Pause · `SND` sounds.
- Is it already there? `grep -rn "<words>" specs/product` and `npm run trace -- --todo`. Change an existing
  requirement before adding a new one.
- The next free ID: `grep -ohE '^### SMP-[0-9]+' specs/product/*.md | sort -t- -k2 -n | tail -1`, plus one. IDs
  are never reused, even dropped ones.
- The words: `specs/glossary.md`. Use its terms with its meanings.

## 2. Write the spec

```markdown
### SMP-14 · Short title
**Scope** v1 · **Default** on

What the person sees and can choose, in plain words. No dates, no "as built", no milestone names.

**Settings** `settingName`

**Acceptance**
- **AC1** A testable statement of behaviour. → todo
- **AC2** Something only a person at the Mac can check. → manual
```

- Also, when they change: the component's contract in `specs/design/` (the settings reference `design/settings.md`
  for a new setting; `design/ipc.md` for a new command), and a decision record in `specs/decisions/` (next number,
  same shape as the others) if there were real alternatives.
- A permission prompt, network use, a private API or a new dependency: stop and ask the person first (AGENTS.md).
- For anything bigger than a small change, show the person the spec diff and agree it before writing code.

## 3. Tests, then code

- Behaviour goes in `sustau-core`, tested with a simulated clock (`engine/tests.rs`, `smart/tests.rs`,
  `history/tests.rs`); the UI only renders and asks (`src/**/*.test.tsx` with the fake Tauri in `src/test/tauri.ts`).
- Above each test: `/// Proves SMP-14 AC1.` Then switch the criterion from `→ todo` to
  `` → test `crates/sustau-core/src/smart/tests.rs::the_fn_name` `` (Vitest: `file.test.tsx::its exact title`).
- Run the test and see it fail for the right reason, then write the code. Name the ID in the code: `// SMP-14: …`.
- New words go into both `locales/en.json` and `locales/ne.json`.

## 4. Finish

- `npm run trace`, then `npm run check`. Both pass.
- `npm run trace -- --todo` shows nothing left for this change, unless the person agreed to leave part for later.
- `specs/roadmap.md`: tick or add the item.
- `CHANGELOG.md` under `[Unreleased]`: a line in the person's words for anything a user would notice.
- `docs/user-guide.md` if the person's way of using sustau changed.
- List the `→ manual` criteria for the person to check on a build: never tick them yourself.
