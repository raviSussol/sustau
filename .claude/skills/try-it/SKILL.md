---
name: try-it
description: See a sustau change working beyond the unit tests — replay the engine with sustau-sim, render surfaces offscreen with the preview script, or drive the real app with SUSTAU_FAST, SUSTAU_TRACE and SUSTAU_AUTOTEST on a separate test profile. Use when asked to run, try, screenshot or check sustau, or to confirm a change in the real app.
---

# Seeing sustau work

Pick the cheapest tool that shows what you need. Full reference: `docs/DEVELOPMENT.md` (development switches,
autotest steps, previews).

## Engine behaviour: `npm run sim`

Replays a JSON scenario through the pure engine and prints the timeline; no app, no Mac needed. The scenario format
is in `specs/design/engine.md` (Tools). Good for "what happens if the person is away when a break is due".

## How a surface looks: previews

```sh
npm run vite:build
npm run preview -- /tmp/sustau-shots            # every scenario
npm run preview -- /tmp/sustau-shots panel      # one
```

Offscreen renders with a mocked Tauri (`scripts/preview/`), macOS only. Scenario names are in
`scripts/preview/scenarios.sh`; `a11y-*` scenarios force Reduce Transparency, Increase Contrast and Reduce Motion,
and `?lang=ne` / `?lang=qps` show नेपाली and the test language. Look at the PNGs you made before saying a surface is
right.

## The real app, driven

Always with `SUSTAU_FAST=1`: it keeps its own settings and history (`sustau-fast.db`), so the person's real
Activity stays clean. It runs beside their real sustau.

```sh
npm run build    # or a debug build: cargo build -p sustau, with npm run vite:dev running
SUSTAU_TRACE=1 SUSTAU_FAST=1 SUSTAU_AUTOTEST="action:break; wait:2; click:overlay:.skip; wait:5; click:overlay:.skip; wait:2; quit" \
  target/release/bundle/macos/sustau.app/Contents/MacOS/sustau
```

- `SUSTAU_TRACE=1` prints the engine's decisions and what the stage did; read it to confirm the behaviour.
- Steps: `action:<id>`, `click:<label>:<css>`, `key:<label>:<key>`, `js:<label>:<code>`, `set:<key>:<json>`,
  `shortcut:<action>`, `present:<secs>`, `wait:<secs>`, `quit`. Always end with `quit`.
- Lunch and Stepping out lock the Mac: never in an unattended run.
- `SUSTAU_DISPLAY=rt,ic,rm`, `SUSTAU_POWER=64,battery`, `SUSTAU_LANG`, `SUSTAU_DEMO_HISTORY=1` fake the
  conditions you need without touching System Settings.

## Say what you saw

Report what you ran and what the trace or the images showed. Anything only a person at the Mac can judge (VoiceOver,
glass, motion, a real call) stays a manual check: list it for them.
