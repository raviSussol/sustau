# Native layer, macOS

`SustauMac`: a Swift 6 package with `@MainActor` surfaces, linked in-process by `swift-rs` from
`crates/sustau-platform`. It hosts windows and reports signals, and never draws UI
([architecture.md](architecture.md)). Smart Pause's signals are in [smart-pause.md](smart-pause.md).

## C ABI

JSON in and out, one event callback. Swift hops to the main thread itself.

```
sm_init(callback)                    sm_start_signals()                  sm_idle_ms()  sm_mono_ms()
sm_adopt_webview(wkwebview, kind, index, w, h)                           // surfaces
sm_show(kind, options_json)  sm_hide(kind)                               // options: pos, w, max (own deadline, s)
sm_resign_active()                   sm_lock_capability()                sm_lock_screen()
sm_keep_awake(bool)                  sm_play_sound(bytes, len, volume)
sm_choose_sound(title) → path       sm_probe_sound(path) → json  sm_free                      // SND-8
sm_login_item() → json  sm_set_login_item(bool) → json  sm_open_login_items()              // APP-6
sm_set_shortcuts(json) → json                                                              // APP-7
sm_start_smart()  sm_since_key_ms()  sm_since_mouse_up_ms()  sm_mouse_down()              // Smart Pause
sm_choose_app(title) → json                                                                // SMP-1/3/5
sm_preferred_language() → text                                                             // APP-11
sm_announce(text)                                                                          // ACC-1
sm_open_url(url)  sm_os_version() → text                                                   // APP-13
sm_check_release(url, user_agent)                                                          // APP-14
sm_install_update(json)  sm_relaunch() → json                                             // APP-10
sm_watch_power(bool)                                                                       // BRK-13

callback events: session(sleep|wake|lock|unlock|screensaver|display|switch), mic, camera, front, apps, assertions,
                 displays-changed, toast-hover, toast-key, toast-swiped, toast-esc, esc-armed, hugger-shaken,
                 quick-open, quick-close, quick-key, overlay-need{count}, overlay-closed{indexes},
                 surface-expired{kind}, lock-capability, locked, keep-awake, sound, focus-restored, adopted,
                 focus-check, launch-focus, shortcut{action},
                 display-options{reduceTransparency, increaseContrast, reduceMotion},
                 power{percent, charging, onBattery, hasBattery},
                 release{status, body} | release{error},
                 install{stage: downloading | ready} | install{error: unwritable | download | signature | bundle}
```

## Surfaces

Tauri creates each surface as a hidden, transparent web-view window; Swift moves the `WKWebView` into an `NSPanel`
of its own (`.borderless, .nonactivatingPanel`). IPC and transparency survive the move, and the app never
activates (`activate_ignoring_other_apps(false)` and `sm_resign_active()`, since the windowing library activates at
launch). Every surface web view has `accept_first_mouse(true)`: the first click on an unfocused panel focuses it and
presses.

| Surface | Host | Behaviour |
|---|---|---|
| Toast | 420×116 pt, level `.statusBar`, `NSGlassEffectView` (`NSVisualEffectView` before macOS 26), slides and fades in | Takes focus on click, never on hover (`becomesKeyOnlyIfNeeded = false`). `NSTrackingArea(.activeAlways)` reports hover, which pauses auto-hide. A two-finger swipe (local `scrollWheel` monitor) moves it; past 70 pt it's dismissed. Esc is a Carbon hot key registered only while a toast shows → `toast-esc` (PRE-1a) |
| Menu-bar panel | level `.popUpMenu`, glass r = 18, under the status item | `orderFrontRegardless` + `makeKey` + `makeFirstResponder(webview)` (`makeKeyAndOrderFront` would activate). Left click toggles it, right click opens the native menu. Closes on a mouse-down outside (global and local monitors), another app activating, Esc or an action; not on resign-key |
| Centre orb | 176 pt clear window, no glass or shadow (the page draws it), level screenSaver + 1, ignores the mouse, centred on the mouse's screen | Scales in from its own size; swells and fades as the break screen fades in |
| Cursor countdown | 56 pt clear window, level screenSaver + 1, ignores the mouse, follows `NSEvent.mouseLocation` at 120 Hz | |
| Cursor pills | like the countdown, width from the text. The 120 Hz follow timer also feeds a shake detector (≥ 4 fast reversals in 0.9 s) → poof and `hugger-shaken` | Refusals ("Skip unlocks in 3s"), the snooze limit (NOT-5) |
| Break screen | one panel per `NSScreen`, level `.screenSaver`, `[.canJoinAllSpaces, .stationary, .fullScreenAuxiliary, .ignoresCycle]`. Backdrop by setting: *frosted* `NSVisualEffectView(.fullScreenUI, .behindWindow)`; *wallpaper* the screen's desktop picture under a `.withinWindow` blur; *dusk* a dark base the page paints. The key panel is the one on the mouse's screen, so Esc works without activating the app | Web views made at the break, destroyed after (below). Swift remembers the app in front and gives it focus back after (BRK-9) |
| Check-in | [check-ins.md](check-ins.md) | |
| Settings and Activity | regular Tauri windows | not moved into panels |

**Deadlines.** `max` in the `sm_show` options makes the panel hide itself at that wall-clock time and report
`surface-expired`, whatever Rust is doing (NFR-2): the break's length + 30 s for the break screen (pushed 30 s ahead
every 10 s during overtime, so a stalled engine lets it lapse), the lead + 45 s for the heads-up.

**Focus hand-back.** After a break screen, panel or toast closes, if the app is active with no key panel,
`NSApp.deactivate()`: the keyboard goes straight back to your app.

**Break screen session.** `sm_show(overlay, {background, max})` starts a session in Swift, which answers
`overlay-need {count}`. Rust makes one hidden web view per screen (`overlay-{set}-{i}`, adopted with index
`set × 100 + i`); each adopted panel puts itself on screen `index % 100` with the backdrop and fades in (0.5 s).
`sm_hide(overlay)` fades out, takes the web views out of their panels, closes the panels and answers
`overlay-closed {indexes}`; then Rust destroys the web views (panel before Tauri window). Showing again during a
session only moves the deadline (overtime). If the number of screens changes mid-break, Swift closes the set and
asks again; a rearrangement only re-frames it.

## System services

| Need | How |
|---|---|
| Lock the screen (BRK-11, TYP-5) | `SACLockScreenImmediate` via `dlsym`, else `pmset displaysleepnow` ([ADR 0005](../decisions/0005-lock-screen-private-api.md)) |
| Keep awake (BRK-8) | one `IOPMAssertionCreateWithName(PreventUserIdleDisplaySleep, "sustau break in progress")` while a break that wants it is up; Smart Pause ignores sustau's own assertion |
| Sound (SND) | `NSSound(data:)` at the cue's volume; instances overlap so each rings out under the next ([sounds.md](sounds.md)) |
| Launch at login (APP-6) | `SMAppService.mainApp` (`LoginItem.swift`), [persistence.md](persistence.md#launch-at-login) |
| Open a link (APP-13) | `NSWorkspace.shared.open(url)`: the default browser opens it; sustau itself connects to nothing (NFR-3). Only `https` URLs are opened |
| The new-version check (APP-14) | `URLSession(configuration: .ephemeral)`: no cookies, cache or credentials kept; one `GET` with `Accept: application/vnd.github+json` and `User-Agent: sustau/<version>`, 30 s timeout. It answers `release {status, body}` (the HTTP status and the answer's text) or `release {error}`, and `sustau_core::update` reads it. Only `https` is fetched, except the hand-test switch's `file:` or local `http:` URL |
| Updates (APP-10) | `Update.swift`. `sm_install_update({archive, signature, version, user_agent, public_key})`: Rust builds both addresses (`https://github.com/<repo>/releases/download/v<version>/sustau-<version>.zip` and `.zip.sig`, `sustau_core::update`; with the hand-test switch, beside its `file:` or local `http:` URL) and gives the version offered and the update key's public half (raw 32 bytes, base64). First sustau must be able to replace itself: it runs from an `.app` (Rust checks this before calling, and a hand test on the test profile never replaces a copy in an `Applications` folder: `sustau_core::update::may_replace`), the running bundle and its folder are writable by this user, and the bundle isn't translocated or on a read-only volume, else `install{error: unwritable}` before any download. Both files download with the ephemeral `URLSession` and the same `User-Agent` as the check, into a folder on the app's own volume (`FileManager` `.itemReplacementDirectory`). The `.sig` is the raw 64-byte Ed25519 signature over the archive's bytes, checked with CryptoKit (`Curve25519.Signing.PublicKey(rawRepresentation:)`); `ditto -x -k` unpacks it; the bundle inside must have sustau's identifier and the offered version, and `codesign --verify --deep --strict` must pass. Any failure deletes the folder and answers `install{error}`; otherwise `install{stage: ready}`, and Swift keeps the unpacked app. `sm_relaunch()` is Rust's last call before it quits: it replaces the running bundle with the unpacked one (`FileManager.replaceItemAt`, one step on one volume), starts a detached `/bin/sh` that waits up to 30 s for this process to end and then runs `open` on the app (passing the `SUSTAU_*` development switches but `SUSTAU_AUTOTEST` on with `--env`, so a hand test reopens on its test profile), and answers `{ok}`, or `{error: swap}` with the old bundle left in place, and then sustau doesn't quit. Nothing is loaded from the bundle between the swap and the exit. Shows no words |
| Battery (BRK-13) | `Power.swift`. `sm_watch_power(true)` adds an `IOPSNotificationCreateRunLoopSource` to the main run loop and reports `power` once; `false` removes it. Each notification reads `IOPSCopyPowerSourcesInfo` and reports `power` only if it differs from the last: from the `InternalBattery` source, `percent` = current ÷ max capacity × 100 (rounded), `charging` = `kIOPSIsChargingKey`; `onBattery` = `IOPSGetProvidingPowerSourceType` is `Battery Power`; `hasBattery` = there is an internal battery (a UPS doesn't count). No permission, no polling: macOS calls only when something changed, and only while a break screen is up. For testing, `SUSTAU_POWER=64,battery` (or `charging`, `ac`, `none`) reports fixed values instead |
| The preferred language (APP-11) | `Locale.preferredLanguages.first` at launch, for *Follow macOS*. Swift shows no words of its own: the file choosers' titles come from Rust, and `sm_probe_sound` answers an error code (`no-sound`, `unreadable`) that Rust puts into words ([languages](languages.md)) |
| The macOS version (APP-13) | `ProcessInfo.operatingSystemVersionString` ("Version 26.1 (Build 25B78)"), for the issue's body |
| Global shortcuts (APP-7), toast Esc (PRE-1a) | Carbon hot keys (`HotKeys.swift`, `EscKey.swift`), no permission, one shared handler that answers only its own keys ([persistence.md](persistence.md#global-shortcuts)) |

## Presence signals

All permission-free ([ADR 0001](../decisions/0001-permission-free-signals.md)).

| Signal | API |
|---|---|
| Idle | `CGEventSourceSecondsSinceLastEventType(.combinedSessionState, kCGAnyInputEventType)`, sampled by the tick |
| Sleep, lock, screen saver | `NSWorkspace` will/didSleep, screensDidSleep/Wake, sessionDidResign/BecomeActive; distributed `com.apple.screenIsLocked/Unlocked`, `com.apple.screensaver.didstart/didstop`. A gap between ticks counts as absence |
| Monotonic time | `mach_continuous_time` (`sm_mono_ms`), which counts through sleep |

## Accessibility

**Display options** (ACC-3/4/5). `Display.swift` is the one place they're read: `NSWorkspace`'s
`accessibilityDisplayShouldReduceTransparency`, `…IncreaseContrast` and `…ReduceMotion`, watched through
`accessibilityDisplayOptionsDidChangeNotification`. It reports `display-options` when signals start and on every
change; Rust keeps the latest (`get_display`) and emits `display` to every web view, which sets `html.rt`, `html.ic`
(`src/lib/display.ts`). WebKit has no `prefers-reduced-transparency`, so pages are told rather than asking CSS (it
does know `prefers-contrast` and `prefers-reduced-motion`; Reduce Motion still reaches CSS that way). For testing,
`SUSTAU_DISPLAY=rt,ic,rm` turns options on for one run.

- **Reduce Transparency.** Glass (`Surfaces.glass`) becomes an opaque layer of the same shape in `solid`
  (#212645, `--solid` in tokens.css), the colour the glass shows on a dark desktop; the toast's and panel's pages
  paint their tint over it. The break screen's backdrop is dusk whatever `background` says (the page does the same
  from the option, `shownBackground`). On a change, `restyle()` rebuilds the toast, panel, pill and check-in glass
  and an open break screen's backdrops, moving each web view into its new container.
- **Reduce Motion.** Panels fade where they stay: the toast doesn't slide down, the panel doesn't drop, the orb
  doesn't scale in or swell out, a pill doesn't puff, a check-in doesn't grow or shrink.
- **Increase Contrast** is the page's: `html.ic` puts secondary text at full strength, an edge on every control and
  card, and thicker focus rings (components.css).

**VoiceOver** (ACC-1). sustau never activates, and a web view in a non-key, non-activating panel isn't where
VoiceOver is, so a live region there isn't reliably read. A toast as it appears and a break as it starts ask Rust to
`announce` their words; `sm_announce` posts `NSAccessibility` `.announcementRequested` (high priority) for the app,
which VoiceOver speaks without moving focus. Every break screen asks with the same words: Rust says them once.

**The glass's colour** (ACC-6). The glass is always in the dark appearance, whatever the system's: in the light one
it turns near-white over a white window, under white text. Measured over a white window (sRGB grey, 0–255): macOS 26
`NSGlassEffectView` with sustau's tint, 242 light and 127 dark (the tint barely changes it); before macOS 26 the
`.menu` material, dark, 123 (`.hudWindow` was 181); the break screen's `.fullScreenUI`, dark, 163. Over that the
pages paint their own tint (toast and panel `rgba(…, .6)`, the pill `.45`, the frosted and wallpaper break screen
`.6`), so the contrast check (`src/design/contrast.test.ts`) holds at the glass's lightest.

## Known limitation

Mission Control can draw over the break screen. Accepted.
