# 0005 · One private API: locking the screen

**Status** Accepted · 2026-12-03 · **Applies to** BRK-11, TYP-5

## Context

The break screen's *Lock screen* button and break types set to *Lock the Mac* need to lock the screen at once.
macOS has no public API that locks the screen immediately.

## Decision

Use `SACLockScreenImmediate` from the private `login.framework`, resolved at runtime with `dlsym` and checked
before use. If it's missing, fall back to `pmset displaysleepnow`, which locks when the Mac asks for the password
on display sleep. This is sustau's only private API; another needs a decision record of its own.

## Alternatives

- **`pmset displaysleepnow` only**: public, but whether it locks depends on a system setting.
- **Simulating ⌃⌘Q**: needs Accessibility (see [0001](0001-permission-free-signals.md)).
- **No lock button**: loses a feature people use for breaks away from the desk.

## Consequences

- If a macOS release removes the function, sustau falls back without crashing.
- The app can't go on the Mac App Store as it is, which isn't planned.
