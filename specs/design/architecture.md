# Architecture

Why the parts are split as they are: [ADR 0004](../decisions/0004-tauri-rust-solid-swift.md).

## Layers

| Layer | Tech | Owns |
|---|---|---|
| Core | **Rust** `sustau-core`, no OS code | The engine (state machine), Smart Pause rules, check-ins, sounds (synthesis), settings, history and its stats: the same on every OS |
| Shell | **Tauri 2** `src-tauri` | The process, the engine thread, the menu-bar item, IPC between core and UI, turning effects into surfaces, sounds and rows |
| UI | **SolidJS 1.9 + TypeScript + Vite** `src` | Every visible surface (toast, countdown, break screen, panel, check-in, window), one design system, the same look on every OS |
| Native, macOS | **Swift** package `SustauMac`, linked in-process by `swift-rs` | Window behaviour (non-activating panels, levels, Spaces, focus), materials and motion, system signals, lock screen, keep awake, playing sounds, login item, hot keys |
| Native, Windows | Rust `windows-rs` (v1.2) | The same responsibilities ([native-windows.md](native-windows.md)) |

## Rules

1. **The engine is pure**: no clocks, threads or OS calls inside, so every rule is tested with a simulated clock.
2. **The engine is the authority.** The UI and the native layer send intents and signals; rules (the skip hold,
   snooze limits, what holds a break) are decided in Rust.
3. **Web draws, native hosts.** Native code never draws UI: it creates and places windows, provides the backdrop
   and motion, and reports signals.
4. **A narrow FFI**: a C ABI with JSON strings and one event callback.
5. **Native observes, core decides**: signals are raw observations; rules about them live in core
   ([smart-pause.md](smart-pause.md)).

## Repository

```
sustau/                         Tauri template layout + a Rust workspace (edition 2024)
  Cargo.toml, rustfmt.toml      workspace: src-tauri + crates/*
  package.json                  npm run dev | build | check | trace | versions | release:build | preview | sim
  src/                          SolidJS UI, one bundle; the view is chosen per surface
    design/                     tokens, components, icons, controls, fonts: the uniform look
    surfaces/                   Panel, Window (settings pages, Activity), Overlay, Toast, Cursor, CheckIn, Debug
    lib/                        settings store, Smart Pause signals, formatting, messages, intents
  src-tauri/                    the app: main.rs (setup), runner.rs (engine thread), stage.rs (effects → surfaces),
                                commands.rs, surfaces.rs, tray.rs, sounds.rs, shortcuts.rs, state.rs, autotest.rs
  crates/
    sustau-core/                engine/, smart.rs, checkin.rs, sound.rs, settings.rs, history/, shortcut.rs, time.rs,
                                links.rs, update.rs
    sustau-platform/            Platform trait + NativeEvent; mac.rs (C ABI → Swift), stub.rs (other OSes)
      native/SustauMac/         Swift package, built and linked by swift-rs from this crate's build.rs
  scripts/                      preview/ (offscreen renders with a mocked Tauri), trace.mjs (requirement tracing),
                                version.mjs (one version everywhere), notices.mjs + licenses/ (third-party notices),
                                release/ (release build, .dmg, verify)
  locales/                      en.json, ne.json: every string, one catalogue per language, read by the UI and Rust
                                (languages.md)
  specs/                        product/, design/, decisions/, roadmap, verification/
  docs/                         user guide, development guide, the README's screenshots
  design/                       icon concepts
  README, CONTRIBUTING, SECURITY, CHANGELOG, LICENSE, NOTICE, THIRD_PARTY_NOTICES (generated)
```

## One process, one engine thread

```
                     ┌──────────────────────── sustau (one process) ─────────────────────────┐
 Swift (macOS) ─────▶│ signals (JSON via callback) ─▶ NativeEvent ─▶ runner channel          │
  idle, sleep/lock,  │                                                     │                  │
  Smart Pause        │ tick (1 Hz; 20 Hz in the last seconds) ────────────▶│                  │
                     │                                    Engine::reduce(now, input) → effects │
 SolidJS surfaces ──▶│ commands (intents) ─────────────────────────────────▶│                  │
                     │                                                      ▼                  │
                     │  runner: effects → stage (surfaces, sounds) · history (SQLite) · tray   │
                     │          · status / ui events to the web views                         │
                     └────────────────────────────────────────────────────────────────────────┘
```

- **The engine thread** (`runner.rs`) owns the engine, the Smart Pause signals, the check-in scheduler and the
  stage. Everything reaches it as a message on one channel; nothing else touches engine state, so there are no
  locks around it.
- **Swift → Rust**: one callback, `on_native_event(json)`, from any queue; parsed into `NativeEvent` and sent to
  the runner.
- **Rust → Swift**: `extern "C"` functions; Swift hops to the main thread itself. A web view is moved into its
  Swift panel inside Tauri's `with_webview` closure, already on the main thread.
- **UI ↔ Rust**: commands carry intents and settings changes; events carry state to the web views. The
  per-second `status` goes only to whoever is looking (the open panel, the visible window), which keeps idle CPU
  near zero ([stage.md](stage.md)).
- **Data**: the engine is the only writer. A transition that closes a stretch writes one `segments` row; a point
  fact writes one `events` row. Stats are read-only queries over those tables
  ([persistence.md](persistence.md)), so the UI keeps no history of its own.

## Risks

| Risk | Mitigation |
|---|---|
| Moving `WKWebView`s into Swift panels: Tauri resizing its own window, teardown order | Tauri's windows stay hidden and never resized; the panel is destroyed before the Tauri window |
| The private lock API goes away | Resolved at runtime, with a public fallback ([ADR 0005](../decisions/0005-lock-screen-private-api.md)) |
| Memory per web view | The break screen's web views are made at the break and destroyed after; the small surfaces stay warm |
| Video attribution, always-on microphones, keep-awake tools | Exclusion lists, the media-word filter, the Debug page ([smart-pause.md](smart-pause.md)) |
| A move to Solid 2 | Simple components, no Solid 1-only APIs beyond the core primitives |
| Windows parity | The same `Platform` trait; surfaces are already web |
| Mission Control can draw over the break screen | Accepted |

## Toolchain

Rust 1.93+, Xcode 27, Node 24, Tauri CLI 2.13 as a dev dependency. Solid stays on 1.9 until Solid 2's Vite plugin
is stable.
