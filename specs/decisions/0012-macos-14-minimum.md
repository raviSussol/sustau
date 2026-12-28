# 0012 · macOS 14 is the minimum

**Status** Accepted · 2026-12-28 · **Applies to** the release build ([release](../design/release.md)), SMP-1 ·
**Partly supersedes** [0007](0007-apple-silicon-only.md): its "the minimum stays macOS 15"

## Context

sustau needed macOS 15, and people who want it are on macOS 14. Nothing in the app needs 15:

- The native layer compiles for macOS 14 with no changes. The macOS 26 glass already has a fallback, the same one
  macOS 15 uses.
- The interface is already built for Safari 17, the version macOS 14 came with.
- One signal is weaker on the first two releases: CoreAudio says which app is using the microphone only from
  macOS 14.2 (SMP-1).

## Decision

- The minimum is macOS 14.0, still on Apple silicon only (ADR 0007).
- On macOS 14.0 and 14.1 a call holds without the app's name, and the microphone's *Never for these apps* has no
  effect. sustau doesn't warn about it: updating macOS brings it back.
- Building from source still needs macOS 15 or later: the code uses the macOS 26 SDK, and the Xcode that has it
  doesn't run on macOS 14.

## Alternatives

- **Stay on 15**: nothing more to check, but it leaves people out for no technical reason.
- **14.2 as the minimum**: every signal works everywhere, but macOS would refuse to open sustau on 14.0 and 14.1 over
  one app name.
- **macOS 13 or earlier**: an older WebKit than the interface is built for, and no app names for the microphone at
  all.

## Consequences

- One more macOS to look after: a change to the native layer or the interface has to work on macOS 14, and a newer
  API needs an `#available` check and a fallback. The compiler catches that in Swift, not in CSS or JavaScript.
- CI and the maintainer's Mac run newer versions, so macOS 14 is checked by hand on a Mac that has it.
- **Revisit** when a feature needs a newer macOS and a fallback costs more than the people still on 14 are worth to it.
