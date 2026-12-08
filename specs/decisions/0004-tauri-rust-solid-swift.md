# 0004 · Tauri 2 with a Rust core, a SolidJS UI and a native layer per OS

**Status** Accepted · 2026-12-03 · **Applies to** the whole app

## Context

sustau is macOS first, with Windows next and Linux later. It has to feel native where it matters (non-activating
panels over full-screen apps, glass materials, focus that goes back to your app, system signals), stay light in
the menu bar all day, and share as much as possible between platforms.

## Decision

- **Tauri 2** as the shell.
- A **Rust core** (`sustau-core`): the engine as a pure state machine, settings, history, sounds. No I/O of its own.
- A **SolidJS + TypeScript UI** for every surface, the same on every OS.
- A **native layer per OS** behind one `Platform` trait: **Swift** on macOS (`SustauMac`, linked in-process with
  `swift-rs` through a C ABI with JSON strings and one event callback), `windows-rs` on Windows. Tauri creates each
  surface's web view; on macOS Swift moves it into a panel of its own.

A spike validated the riskiest parts before the first milestone: moving web views into Swift-owned panels with
transparency and IPC intact, non-activating focus, and the build.

## Alternatives

- **Swift and SwiftUI only**: the most native, but nothing carries over to Windows.
- **Electron**: one language, but a browser per app is too heavy for an all-day menu-bar utility.
- **Tauri with web UI only**: no non-activating panels, glass or system signals without a native layer anyway.

## Consequences

- Behaviour is tested in Rust with a simulated clock; the UI only renders and asks.
- Each OS needs its own native layer; the surfaces and the core are shared.
- Web views cost memory per surface, so the break screen's are made at the break and destroyed after.
