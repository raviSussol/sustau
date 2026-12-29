# Smart Pause — design

Implements [product/smart-pause.md](../product/smart-pause.md) (SMP-1…13, NOT-3, NOT-4).

## Shape

```
 Swift (SustauMac)                 Rust app (src-tauri)                       sustau-core (pure)
 ─────────────────                 ────────────────────                       ──────────────────
 Mic.swift     ── mic ──────┐
 Camera.swift  ── camera ───┤      runner: Smart.sig ← each event             smart::Smart::update(now, settings)
 Apps.swift    ── front ────┼────▶ (raw observations)  ── on signal, tick, ──▶   → Some(holds) when they change
               ── apps ─────┤                             settings change
               ── assertions┘                                                  Engine::reduce(HoldsChanged(holds))
 sm_since_key_ms …  ◀── pulled only when a break is ≤ 2 s away ── Typing(b) ─▶   → Ui{holding, held}, SmartNotice …
                                   stage: SmartNotice → toast; tray: reason; Smart Pause page: `smart` event
```

The native layer **observes**; the rules live in core. Swift reports what macOS says, only when it changes, and
never decides whether something holds. That keeps every rule testable with made-up signals
(`crates/sustau-core/src/smart/tests.rs`) and the native code small.

## Native signals (`crates/sustau-platform/native/SustauMac/Sources/SustauMac/`)

All without a permission ([ADR 0001](../decisions/0001-permission-free-signals.md)). Each runs on its own serial
queue (utility QoS for the polled ones); nothing blocks the main thread.

| Event | Source | When |
|---|---|---|
| `mic` | CoreAudio: `DeviceIsRunningSomewhere` per input device; the process object list and `IsRunningInput` per process (macOS 14.2+; a second app joining is seen); transport type virtual / aggregate | listeners |
| `camera` | CoreMediaIO `DeviceIsRunningSomewhere` per device, and the device list | listeners |
| `assertions` | `IOPMCopyAssertionsByProcess`, display-awake types only (`PreventUserIdleDisplaySleep`, and `NoDisplaySleepAssertion`, its old name, still used by Chrome and Firefox), not sustau's own | every 5 s |
| `front` | `NSWorkspace.frontmostApplication` (sustau itself is none); full screen = a layer-0 window of its pid whose bounds match a display's within 2 pt (`CGWindowListCopyWindowInfo`, bounds only, never titles) | app or Space change, again 1.5 s later, every 5 s |
| `apps` | `NSWorkspace.runningApplications`, regular and menu-bar apps | launch, quit |
| typing (pulled) | `CGEventSource.secondsSinceLastEventType` for key down and mouse up; `NSEvent.pressedMouseButtons` | on request |

**App names.** A process is named by the outermost `.app` around its executable (`proc_pidpath`), so a helper
inside `Google Chrome.app` is Google Chrome; else its bundle ID and name, else its process name. A display
assertion is named by the process it was made on behalf of (`AssertionOnBehalfOfPID`): Safari's media playback is
asserted by WebKit for Safari's WebContent process. WebKit processes outside any app count as Safari's when Safari is
open. Microphone users under `/System` or `/usr` outside any app are reported separately as `daemons`.

**Playing or recording.** `DeviceIsRunningSomewhere` is about the whole device: one with a microphone and a speaker
in one is running while it only plays. `apps_known` says macOS has the process list (14.2+), so a running device
with no `apps` and no `daemons` is only playing, and `Mic::in_use()` is false. Without the list a running device
counts as in use.

## Contracts

**Events** (JSON through `smEmit`, parsed by `NativeEvent::Smart { what, raw }`):

```jsonc
mic:        { "active": true, "devices": [{ "name": "MacBook Pro Microphone", "virtual": false }],
              "apps": [{ "id": "us.zoom.xos", "name": "zoom.us" }], "daemons": [{ "id": "corespeechd", "name": "corespeechd" }],
              "apps_known": true }
camera:     { "active": true, "devices": ["FaceTime HD Camera"] }
front:      { "app": { "id": "com.apple.Safari", "name": "Safari" } | null, "fullscreen": false }
apps:       { "running": [{ "id": "…", "name": "…" }] }
assertions: { "list": [{ "pid": 812, "process": "com.apple.WebKit.GPU", "type": "PreventUserIdleDisplaySleep",
                         "name": "com.apple.WebCore: HTMLMediaElement playback", "app": { "id": "com.apple.Safari", "name": "Safari" } }] }
```

**C ABI** (beside the shared ones in [native-macos.md](native-macos.md#c-abi)): `sm_start_smart()`,
`sm_since_key_ms() → i64`, `sm_since_mouse_up_ms() → i64`, `sm_mouse_down() → bool`, `sm_choose_app() → json`
(`{id, name}` or null; freed with `sm_free`).

**Core** (`crates/sustau-core/src/smart.rs`):

- `Signals { mic, camera, assertions, front, running }`: the last of each event.
- `mic_holds(mic, settings)`, `other_holds(signals, settings)`: the rules of SMP-1…5, with no timing.
- `Smart::update(now, settings) → Option<BTreeSet<Hold>>`: applies the microphone's 5 s on / 3 s off delay and
  answers the full set of holds when it differs from the last.
- `typing(key_ms, mouse_up_ms, buttons_down)`, `keep_awake_tools(signals)`.

**Engine** (`crates/sustau-core/src/engine/`):

- `Hold::{Microphone(Option<AppRef>), Camera(Option<AppRef>), Video(AppRef), Fullscreen(AppRef), App(AppRef)}`,
  `AppRef { id, name }`; `label()` is the reason, `notice()` NOT-3's title, `kind()` its *Don't show again* key.
- Inputs: `HoldsChanged(set)`, `Typing(bool)`, `User(TakeBreaksAnyway)`, `User(SmartNoticeOff { kind })`.
- Effects: `SmartNotice(Hold)`, `HideSmartNotice`; `Ui.holding` (a hold is on, due or not) and `Ui.held` (the due
  break waits, and why).

**App** (`src-tauri`): the `smart` event and `get_smart` command give the Smart Pause page the live signals, the
apps seen using the microphone or playing video, and the apps open; `choose_app` opens the app picker. The stage
shows `SmartNotice` as a `smart` toast with the heads-up sound, and the keep-awake warning as a `keepawake` toast.

## Invariants

- **Holds are recomputed, never patched.** Every signal, tick and settings change runs the rules again over the
  last signals, so a setting (an exclusion, a mode) applies at once to what's already holding.
- **A disabled signal never holds**, whatever its events say; the check is in the engine (`Hold::enabled`), so a
  stale set can't hold after the setting is turned off.
- **Ignored holds** (*Take breaks anyway*) stay ignored until they leave the set; a hold that wasn't on then
  holds normally.
- **Presence** (SMP-13): the engine keeps `present_at`, the last moment any enabled hold was on (ignored or not).
  Working turns away only when `min(idle, now − present_at) ≥ 60 s`, and away starts at that moment.
- **The notice follows the held state**: `SmartNotice` only when a break becomes held, `HideSmartNotice` as soon
  as it isn't (or the notice is turned off). The stage never decides this.
- **Typing is read only when it matters**: the runner asks Swift only while a break is at most 2 s away.

## Limits and known heuristics

- The camera's app can't be told (CoreMediaIO doesn't say); the reason is "Camera in use".
- Video is recognised by words in the assertion's name (video, media, tv, player, playback, playing). A player
  that names its assertion otherwise won't hold, except in full screen. Adding words is a core change with a test.
- WebKit processes outside any app are attributed to Safari when it's open; another app embedding WebKit could be
  misnamed.
- Keep-awake tools are found by words in their names; an unknown jiggler isn't found. Only a mouse mover really
  hides time away: sustau's idle time ignores power assertions.
- Cost: listeners for the mic and camera; one 5 s timer for assertions and full screen. Measured with the rest of
  the app at idle: about 0.05% CPU (release build).

## Settings

`smartMic`, `smartCamera`, `smartVideo`, `smartFullscreen`, `typingDelay`, `maxHoldSecs`, `smartCooldownSecs`
(0–300), `smartVideoMode` (`frontmost` | `any`), `smartMicExclude`, `smartVideoExclude`, `smartIgnoreVirtual`,
`smartApps`, `smartNoticeOff`, `notSmart`, `notKeepAwake`. Missing fields take their defaults; a file without
`smartVideoMode` (written before the camera signal existed) loads `smartCamera` as off. Checks: no empty or
duplicate IDs, known modes and kinds, cooldown in range (`Settings::validate_smart`).

## Debugging

`SUSTAU_TRACE=1` logs each raw signal (`signal mic on [...]`), each change of holds (`holds [...]`) and the engine's
decisions. The hidden Debug page (⌥-click the panel's ring) shows the live signals, holds and typing.
