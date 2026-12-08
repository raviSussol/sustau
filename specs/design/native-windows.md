# Native layer, Windows

**Scope** v1.2. Rust with `windows-rs`, behind the same `Platform` trait as macOS
([architecture.md](architecture.md)).

| Need | How |
|---|---|
| Surfaces | Tauri windows with `WS_EX_NOACTIVATE \| WS_EX_TOPMOST \| WS_EX_TOOLWINDOW`; Mica or Acrylic via `window-vibrancy`; one break screen per monitor. Exclusive-fullscreen games can't be covered |
| Idle | `GetLastInputInfo` |
| Lock, sleep | `WTSRegisterSessionNotification`, `PowerRegisterSuspendResumeNotification` |
| Microphone per app | WASAPI capture sessions (`IAudioSessionManager2`) |
| Media | `GlobalSystemMediaTransportControlsSessionManager` |
| Full screen, presentation | `SHQueryUserNotificationState` |
| Lock the screen | `LockWorkStation()` (public) |
| Fonts | Segoe UI Variable in place of SF Pro ([look and feel](../product/look-and-feel.md)) |

Risky parts are spiked first, before the milestone's main work.
