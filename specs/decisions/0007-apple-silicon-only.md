# 0007 · Release builds for Apple silicon only

**Status** Accepted · 2026-12-08, partly superseded by [0012](0012-macos-14-minimum.md) (the minimum macOS) ·
**Applies to** the release build ([release](../design/release.md))

## Context

sustau needs macOS 15 or later. Apple stopped selling Intel Macs in 2023, and macOS 26 is the last macOS for them,
so only some 2018–2020 Intel Macs could run sustau at all, and their number only shrinks. Xcode 27 already warns that
x86_64 is deprecated.

A universal build (Apple silicon and Intel in one app) was built and worked, but at a cost:

- swift-rs 1.0.9 builds the Swift package for the build machine's architecture, not the target's, so the Intel half
  links only with a patched copy of swift-rs kept in the repository.
- The Intel half could be run only under Rosetta on an Apple silicon Mac, never checked on an Intel Mac; a
  verification record wouldn't cover it.
- Every release compiles everything twice, on CI minutes that count ten times, for an app twice the size.

## Decision

- Release builds are for Apple silicon only (`aarch64-apple-darwin`). The release build checks that the app holds
  arm64 code and nothing else.
- The minimum stays macOS 15.
- Intel Macs aren't built for or tested. Building from source on one isn't ruled out, but isn't supported.

## Alternatives

- **Universal**: every Mac that runs macOS 15, at the costs above.
- **A separate Intel `.dmg`**: the same build and patch, plus a second download to choose between.

## Consequences

- No patched dependency; one compile per release; everything shipped is something a person has run.
- People on an Intel Mac can't use the `.dmg`; the README and the user guide say it's for Apple silicon.
- **Revisit** if someone who needs sustau is on an Intel Mac. Going universal again is small: build
  `universal-apple-darwin` with the `x86_64-apple-darwin` target added, have the release build check both
  architectures, and either patch swift-rs (`swift build --arch` from `CARGO_CFG_TARGET_ARCH` instead of
  `std::env::consts::ARCH`) or use a swift-rs release that does that.
