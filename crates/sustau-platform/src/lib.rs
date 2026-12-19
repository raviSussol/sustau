//! sustau's native layer behind one trait (specs/design/native-macos.md, native-windows.md).
//!
//! macOS: the Swift package in `native/SustauMac` owns the windows (non-activating glass panels that
//! adopt Tauri's web views), focus hand-back, the microphone monitor and screen lock. It talks to Rust
//! through a C ABI with JSON strings and one callback. Other OSes get a no-op stub until M8.

use std::ffi::c_void;

use serde_json::Value;

#[cfg(target_os = "macos")]
mod mac;
#[cfg(not(target_os = "macos"))]
mod stub;

/// The floating surfaces the native layer hosts. Values match `SurfaceKind` in Swift.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum Surface {
    Toast = 1,
    Countdown = 2,
    Overlay = 3,
    Orb = 4,
    /// The menu-bar panel.
    Panel = 5,
    Hugger = 6,
    /// A check-in (CHK-5).
    CheckIn = 7,
}

/// A change in the login session that makes the person absent or present again (SCH-8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Sleep,
    Wake,
    Lock,
    Unlock,
    ScreensaverStart,
    ScreensaverStop,
    DisplaySleep,
    DisplayWake,
    /// Fast user switching away from / back to this user.
    SwitchOut,
    SwitchIn,
}

impl Surface {
    fn from_i32(v: i64) -> Option<Surface> {
        Some(match v {
            1 => Surface::Toast,
            2 => Surface::Countdown,
            3 => Surface::Overlay,
            4 => Surface::Orb,
            5 => Surface::Panel,
            6 => Surface::Hugger,
            7 => Surface::CheckIn,
            _ => return None,
        })
    }
}

impl Session {
    fn parse(s: &str) -> Option<Session> {
        Some(match s {
            "sleep" => Session::Sleep,
            "wake" => Session::Wake,
            "lock" => Session::Lock,
            "unlock" => Session::Unlock,
            "screensaver-start" => Session::ScreensaverStart,
            "screensaver-stop" => Session::ScreensaverStop,
            "display-sleep" => Session::DisplaySleep,
            "display-wake" => Session::DisplayWake,
            "switch-out" => Session::SwitchOut,
            "switch-in" => Session::SwitchIn,
            _ => return None,
        })
    }
}

/// SMP-6: recent keyboard and mouse use (any app; no permission needed on macOS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputAges {
    pub key_ms: i64,
    pub mouse_up_ms: i64,
    pub mouse_down: bool,
}

/// ACC-3/4/5: the macOS display options sustau follows. Read by the native layer, the one source of truth; the UI is
/// sent them as `display`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisplayOptions {
    pub reduce_transparency: bool,
    pub increase_contrast: bool,
    pub reduce_motion: bool,
}

impl DisplayOptions {
    /// As the UI gets them (`display`): `{reduceTransparency, increaseContrast, reduceMotion}`.
    pub fn to_value(self) -> Value {
        serde_json::json!({
            "reduceTransparency": self.reduce_transparency,
            "increaseContrast": self.increase_contrast,
            "reduceMotion": self.reduce_motion,
        })
    }
}

/// Something the native layer noticed.
#[derive(Clone, Debug, PartialEq)]
pub enum NativeEvent {
    Session(Session),
    /// Displays were added, removed or rearranged.
    DisplaysChanged,
    /// A Smart Pause signal changed (specs/design/smart-pause.md): `mic`, `camera`, `front`, `apps` or `assertions`, as the
    /// native layer reported it (`sustau_core::smart` reads it).
    Smart {
        what: String,
        raw: Value,
    },
    ToastHover {
        inside: bool,
    },
    ToastSwiped,
    /// Esc pressed while a toast is up, wherever the keyboard is (PRE-1a).
    ToastEsc,
    /// The toast became / stopped being the key window.
    ToastKey {
        key: bool,
    },
    PanelOpened,
    PanelClosed,
    PanelKey {
        key: bool,
    },
    HuggerShaken,
    /// APP-7: one of your global shortcuts was pressed.
    Shortcut(String),
    /// A break overlay started: make one web view per screen (`count`), adopted as `Overlay`.
    /// Also sent again when the number of screens changes during a break.
    OverlayNeed {
        count: usize,
    },
    /// The break's first screen has faded in (a lock type locks now, TYP-5).
    OverlayShown,
    /// These overlay panels are closed; their web views can be destroyed.
    OverlayClosed {
        indexes: Vec<i32>,
    },
    /// A surface reached its own deadline and hid itself (NFR-2).
    Expired(Surface),
    /// `lock-capability` or `locked`: passed through to the UI as is.
    Lock(Value),
    /// The display options, at start and whenever one changes (ACC-4 AC2).
    Display(DisplayOptions),
    /// BRK-13: the power source, once when watching starts and whenever it changes after (only while watched).
    Power {
        /// The internal battery's charge, 0–100.
        percent: u8,
        charging: bool,
        on_battery: bool,
        /// There is an internal battery (a UPS doesn't count).
        has_battery: bool,
    },
    /// APP-14: the new-version check answered: the HTTP status (`None` when the request failed) and the answer's text.
    Release {
        status: Option<u16>,
        body: String,
    },
    /// APP-10: how an install is going: `stage` (`downloading`, `ready`) or `error` (`unwritable`, `download`,
    /// `signature`, `bundle`).
    Install {
        stage: Option<String>,
        error: Option<String>,
    },
    /// Diagnostics (`adopted`, `focus-check`, `launch-focus`) and anything newer than this enum.
    Other(Value),
}

impl NativeEvent {
    /// Parse the JSON the native layer sends (`{"type": "...", ...}`).
    pub fn parse(json: &str) -> Option<NativeEvent> {
        let v: Value = serde_json::from_str(json).ok()?;
        let flag = |k: &str| v[k].as_bool().unwrap_or(false);
        Some(match v["type"].as_str()? {
            "session" => NativeEvent::Session(Session::parse(v["what"].as_str()?)?),
            "displays-changed" => NativeEvent::DisplaysChanged,
            what @ ("mic" | "camera" | "front" | "apps" | "assertions") => {
                NativeEvent::Smart { what: what.to_string(), raw: v.clone() }
            }
            "toast-hover" => NativeEvent::ToastHover { inside: flag("inside") },
            "toast-swiped" => NativeEvent::ToastSwiped,
            "toast-key" => NativeEvent::ToastKey { key: flag("key") },
            "toast-esc" => NativeEvent::ToastEsc,
            "quick-open" => NativeEvent::PanelOpened,
            "quick-close" => NativeEvent::PanelClosed,
            "quick-key" => NativeEvent::PanelKey { key: flag("key") },
            "hugger-shaken" => NativeEvent::HuggerShaken,
            "shortcut" => NativeEvent::Shortcut(v["action"].as_str()?.to_string()),
            "overlay-shown" => NativeEvent::OverlayShown,
            "overlay-need" => NativeEvent::OverlayNeed { count: v["count"].as_u64()? as usize },
            "overlay-closed" => NativeEvent::OverlayClosed {
                indexes: v["indexes"]
                    .as_array()?
                    .iter()
                    .filter_map(|x| x.as_i64().and_then(|i| i32::try_from(i).ok()))
                    .collect(),
            },
            "surface-expired" => NativeEvent::Expired(Surface::from_i32(v["kind"].as_i64()?)?),
            "lock-capability" | "locked" => NativeEvent::Lock(v),
            "release" => NativeEvent::Release {
                status: v["status"].as_u64().and_then(|s| u16::try_from(s).ok()),
                body: v["body"].as_str().unwrap_or_default().to_string(),
            },
            "install" => NativeEvent::Install {
                stage: v["stage"].as_str().map(str::to_string),
                error: v["error"].as_str().map(str::to_string),
            },
            "power" => NativeEvent::Power {
                percent: v["percent"].as_u64().unwrap_or(0).min(100) as u8,
                charging: flag("charging"),
                on_battery: flag("onBattery"),
                has_battery: flag("hasBattery"),
            },
            "display-options" => NativeEvent::Display(DisplayOptions {
                reduce_transparency: flag("reduceTransparency"),
                increase_contrast: flag("increaseContrast"),
                reduce_motion: flag("reduceMotion"),
            }),
            _ => NativeEvent::Other(v),
        })
    }
}

/// What the app needs from the OS. One implementation per platform.
pub trait Platform: Send + Sync {
    /// Register the event handler. Call once, before anything else.
    fn init(&self, on_event: fn(NativeEvent));
    /// Re-parent a web view into a native surface.
    ///
    /// # Safety
    /// `webview` must be the platform web view pointer Tauri hands out in `with_webview`
    /// (a `WKWebView*` on macOS), and this must run on the main thread.
    unsafe fn adopt(&self, webview: *mut c_void, surface: Surface, index: i32, width: f64, height: f64);
    /// Show a surface. `opts` is surface-specific, e.g. `{"pos":"center"}` for the toast. Toggles the panel.
    /// `{"max": secs}` is the surface's own deadline: it hides itself then and reports `Expired`.
    /// For `Overlay`, show starts a break session (`{"background", "max"}`; answered by `OverlayNeed`) and
    /// showing again during it only extends the deadline.
    fn show(&self, surface: Surface, opts: &Value);
    /// Hide a surface. For `Overlay`: fade out and close every panel (answered by `OverlayClosed`).
    fn hide(&self, surface: Surface);
    /// BRK-8: hold (or release) a "prevent display sleep" power assertion.
    fn keep_awake(&self, on: bool);
    /// BRK-7: play a WAV held in memory at `volume` (0–1).
    fn play_sound(&self, wav: &[u8], volume: f64);
    /// SND-8: ask for a sound file (blocks until chosen or cancelled; not from the main thread's own
    /// callbacks). Its path, or `None`.
    fn choose_sound_file(&self, words: &Value) -> Option<String>;
    /// SND-8: measure a sound file: `{"ms", "loudDb", "peakDb"}`, or `{"error"}` when it can't be played.
    fn probe_sound(&self, path: &str) -> Option<Value>;
    /// Give focus back to the app the user was in (a menu-bar app must never keep it).
    fn resign_active(&self);
    /// Start Smart Pause's signals: microphone, camera, the app in front, apps open, power assertions
    /// (each arrives as `Smart`).
    fn start_smart(&self);
    /// SMP-1/3/5: ask for an app (blocks until chosen or cancelled): `{"id", "name"}`, or `None`.
    fn choose_app(&self, words: &Value) -> Option<Value>;
    /// SMP-6: how long ago a key was pressed or a mouse button let go, and whether one is held.
    fn input_ages(&self) -> InputAges;
    /// Start the session signals (sleep, lock, screensaver, displays).
    fn start_signals(&self);
    /// Milliseconds since the last keyboard or mouse input.
    fn idle_ms(&self) -> i64;
    /// A monotonic clock in ms that keeps counting while the computer sleeps.
    fn mono_ms(&self) -> i64;
    /// Ask which lock method is available; answers with a `Lock` event.
    fn lock_capability(&self);
    fn lock_screen(&self);
    /// APP-6: the app's login item, `{"status": "enabled" | "off" | "needs-approval" | "not-found", "error"?}`;
    /// `None` where the OS has none (yet).
    fn login_item(&self) -> Option<Value>;
    /// APP-6: turn launch at login on or off; answers as [`Platform::login_item`], with `error` if refused.
    fn set_login_item(&self, on: bool) -> Option<Value>;
    /// Open the OS's list of login items (where macOS asks for the OK).
    fn open_login_items(&self);
    /// APP-7: replace every global shortcut with `[{"action", "keyCode", "mods"}]` (Carbon virtual key codes and
    /// modifier masks). Answers `[{"action", "status"}]`, 0 = registered. A press arrives as `Shortcut(action)`.
    fn set_shortcuts(&self, shortcuts: &Value) -> Value;
    /// ACC-1: have VoiceOver (if it's on) say `text` now, without moving focus. Does nothing without a screen reader.
    fn announce(&self, text: &str);
    /// APP-13: hand an `https` address to the default browser (sustau itself connects to nothing, NFR-3). Anything
    /// else is ignored.
    fn open_url(&self, url: &str);
    /// APP-13: the OS version as the system words it (macOS: "Version 26.1 (Build 25B78)"), or `None`.
    fn os_version(&self) -> Option<String>;
    /// APP-11: the first of the system's preferred languages, as a BCP 47 tag (`"ne-NP"`, `"en-GB"`), or `None`.
    fn preferred_language(&self) -> Option<String>;
    /// APP-14: fetch `url` once, in the background, sending only `Accept: application/vnd.github+json` and
    /// `user_agent` (no cookies, cache or credentials). Answers with a `Release` event. Only `https` URLs, or a `file:`
    /// or `http:` one on this Mac (the hand-test switch); anything else answers as a failed request.
    fn check_release(&self, url: &str, user_agent: &str);
    /// APP-10: download, check and unpack an update, in the background: `request` is
    /// `{archive, signature, version, user_agent, public_key}` (`sustau_core::update::install_request`). First the
    /// app must be able to replace itself. Answers with `Install` events; nothing is replaced yet.
    fn install_update(&self, request: &Value);
    /// APP-10: the last call before quitting: swap the running app for the update made ready by
    /// [`Platform::install_update`] and have the new copy opened once this process has ended. `{"ok": true}`, or
    /// `{"error": "swap"}` with the running app left as it was (then don't quit).
    fn relaunch(&self) -> Value;
    /// BRK-13: watch the power source (`true`: report `Power` now and on every change) or stop watching. Only while
    /// a break screen is up, so nothing runs otherwise (NFR-1).
    fn watch_power(&self, on: bool);
}

/// The implementation for this OS.
pub fn platform() -> &'static dyn Platform {
    #[cfg(target_os = "macos")]
    {
        &mac::Mac
    }
    #[cfg(not(target_os = "macos"))]
    {
        &stub::Stub
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_native_events() {
        let mic = NativeEvent::parse(r#"{"type":"mic","active":true,"apps":[],"devices":[]}"#).unwrap();
        assert!(matches!(mic, NativeEvent::Smart { ref what, ref raw } if what == "mic" && raw["active"] == true));
        for what in ["camera", "front", "apps", "assertions"] {
            let ev = NativeEvent::parse(&format!(r#"{{"type":"{what}"}}"#));
            assert!(matches!(ev, Some(NativeEvent::Smart { what: ref w, .. }) if w == what));
        }
        assert_eq!(
            NativeEvent::parse(r#"{"type":"toast-hover","inside":true}"#),
            Some(NativeEvent::ToastHover { inside: true })
        );
        assert_eq!(NativeEvent::parse(r#"{"type":"quick-open"}"#), Some(NativeEvent::PanelOpened));
        assert_eq!(NativeEvent::parse(r#"{"type":"toast-esc"}"#), Some(NativeEvent::ToastEsc));
        assert_eq!(
            NativeEvent::parse(r#"{"type":"shortcut","action":"type:lunch"}"#),
            Some(NativeEvent::Shortcut("type:lunch".into()))
        );
        assert_eq!(NativeEvent::parse(r#"{"type":"shortcut"}"#), None);
        assert_eq!(NativeEvent::parse(r#"{"type":"quick-close"}"#), Some(NativeEvent::PanelClosed));
        assert_eq!(
            NativeEvent::parse(r#"{"type":"install","stage":"ready"}"#),
            Some(NativeEvent::Install { stage: Some("ready".into()), error: None })
        );
        assert_eq!(
            NativeEvent::parse(r#"{"type":"install","error":"signature"}"#),
            Some(NativeEvent::Install { stage: None, error: Some("signature".into()) })
        );
        assert!(matches!(NativeEvent::parse(r#"{"type":"locked","method":"pmset"}"#), Some(NativeEvent::Lock(_))));
        assert!(matches!(NativeEvent::parse(r#"{"type":"something-new"}"#), Some(NativeEvent::Other(_))));
        assert_eq!(
            NativeEvent::parse(r#"{"type":"session","what":"lock"}"#),
            Some(NativeEvent::Session(Session::Lock))
        );
        assert_eq!(NativeEvent::parse(r#"{"type":"session","what":"teleport"}"#), None);
        assert_eq!(NativeEvent::parse(r#"{"type":"displays-changed","count":2}"#), Some(NativeEvent::DisplaysChanged));
        assert_eq!(
            NativeEvent::parse(r#"{"type":"overlay-need","count":2}"#),
            Some(NativeEvent::OverlayNeed { count: 2 })
        );
        assert_eq!(
            NativeEvent::parse(r#"{"type":"overlay-closed","indexes":[100,101]}"#),
            Some(NativeEvent::OverlayClosed { indexes: vec![100, 101] })
        );
        assert_eq!(
            NativeEvent::parse(r#"{"type":"surface-expired","kind":3}"#),
            Some(NativeEvent::Expired(Surface::Overlay))
        );
        assert_eq!(NativeEvent::parse(r#"{"type":"surface-expired","kind":42}"#), None);
        assert_eq!(
            NativeEvent::parse(r#"{"type":"display-options","reduceTransparency":true,"increaseContrast":false}"#),
            Some(NativeEvent::Display(DisplayOptions { reduce_transparency: true, ..Default::default() }))
        );
        assert_eq!(
            NativeEvent::parse(r#"{"type":"release","status":200,"body":"{}"}"#),
            Some(NativeEvent::Release { status: Some(200), body: "{}".into() })
        );
        assert_eq!(
            NativeEvent::parse(r#"{"type":"release","error":"offline"}"#),
            Some(NativeEvent::Release { status: None, body: String::new() })
        );
        assert_eq!(
            NativeEvent::parse(r#"{"type":"power","percent":64,"charging":false,"onBattery":true,"hasBattery":true}"#),
            Some(NativeEvent::Power { percent: 64, charging: false, on_battery: true, has_battery: true })
        );
        assert_eq!(
            NativeEvent::parse(r#"{"type":"power","percent":250}"#),
            Some(NativeEvent::Power { percent: 100, charging: false, on_battery: false, has_battery: false })
        );
        assert_eq!(NativeEvent::parse("not json"), None);
        assert_eq!(NativeEvent::parse(r#"{"no":"type"}"#), None);
    }
}
