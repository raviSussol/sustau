# Testing

Behaviour lives in Rust and is tested there; the UI renders and asks. Every v1 acceptance criterion names a test,
says *manual*, or says *todo* while it's still to build ([specs/README.md](../README.md)). Each named test says which
criteria it proves, in a line above it (`/// Proves SMP-1 AC1, AC2.`); `npm run trace` checks both ends.

## Automated

`npm run check` runs `cargo fmt --check`, clippy with `-D warnings`, `cargo test`, the TypeScript type check, the UI
tests (`npm run test:ui`) and the requirement trace.

- **`sustau-core`**: unit and scenario tests with a simulated clock: the engine's flow, the long-break cycle, idle
  and absence with undo, sleep across a due break, lock during a break, work hours across midnight, the skip hold,
  snooze limits and the 04:00 day, break types and schedules, Smart Pause (`smart/tests.rs`: microphone per app,
  delays, exclusions, virtual devices, the video filter and modes, full screen, chosen apps, typing, keep-awake
  tools; in the engine: the cooldown, presence during a hold, NOT-3 and *Take breaks anyway*), check-ins, sounds
  (soft ends, no clipping, ladder order, width, the climb, the shared chord, themes, the WAV header), settings
  migration and validation, shortcuts, history (segments split across days, migrations from v1, crash recovery as
  a quit, retention, delete all, stats on a seeded week) and the persistence round-trip.
- **`sustau-platform`**: parsing of native events.
- **UI** (Vitest, `@solidjs/testing-library`, jsdom; `src/**/*.test.tsx`, `vitest.config.ts`): the SolidJS surfaces with
  a fake Tauri (`src/test/tauri.ts`: `invoke` answers from `answers` and records `invoked`, `emit` sends an event;
  `previewAnswers()` loads the previews' canned answers). They cover what VoiceOver is told (a toast and a break
  as they appear, the break's timer), names on every control of every page, sheet and surface (`names.test.tsx`),
  the keyboard in the panel, toasts, the break screen and sheets (Tab order, Return and Space, Esc and where focus
  goes), the display options (`html.rt`, `html.ic`, the break screen's dusk), and colour contrast: every text and
  control colour in `tokens.css` against the surfaces it's drawn on, and the Increase Contrast tokens
  (`src/design/contrast.test.ts`). jsdom has no layout and isn't WebKit: what only WebKit or VoiceOver can show
  (Tab with macOS's keyboard navigation off, speech) stays a hand check.
- **Autotests** (`src-tauri/src/autotest.rs`): the release app driven through previews and intents, for surfaces
  and timing a unit test can't reach.
- **Previews** (`scripts/preview/`): offscreen renders of each surface with a mocked Tauri, for looking at the UI
  without the app. `?display=rt,ic,rm` forces the display options (`a11y-*` scenarios); in the app,
  `SUSTAU_DISPLAY=rt,ic,rm` does the same natively, without changing System Settings. `?lang=ne` shows a scenario
  in नेपाली and `?lang=qps` in the test language, which marks and lengthens every catalogue string
  ([languages](languages.md#checks)); `SUSTAU_LANG` does the same in the app.

## Tools

- `sustau-sim` replays a JSON scenario through the engine and prints the timeline ([engine.md](engine.md#tools)).
- The **Debug page** (⌥-click the panel's ring) shows live signals and the engine's phase: microphone, camera, the
  app in front, display assertions, holds, typing, and the last log lines.

## Not yet tested

Most of the window's pages have no behaviour tests of their own (only names and keyboard): they're checked by
previews, autotests and by hand. Swift has no tests: the glass swap under Reduce Transparency and the
announcement reaching VoiceOver are manual.

## Manual

`npm run trace -- --manual` prints every criterion marked *manual*; `npm run trace -- --record <name>` turns them
into a [verification record](../verification/README.md) to fill in on a build. The matrix covers
displays (adding and removing mid-break), full-screen apps, Spaces, Stage Manager, calls in Zoom, Meet and
FaceTime, video in Safari and Chrome, and virtual microphones.
