//! Smart Pause (SMP-1…6, NOT-4): what the native layer observed → the holds the engine hears about.
//!
//! The platform layer only reports what macOS says (input devices running and the apps recording, the camera,
//! power assertions, the app in front and whether it covers its display, the apps open, how long ago a key or
//! the mouse was used). The rules live here: the mic's on/off delays, exclusions, virtual devices, the video
//! filter and its frontmost / any mode, chosen apps, typing, and which apps keep the Mac awake.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::engine::{Hold, SEC};
use crate::settings::{AppMode, Settings, VideoMode};

/// SMP-1: the microphone must be on this long before it holds a break…
pub const MIC_ON_DELAY: i64 = 5 * SEC;
/// … and off this long before it lets go (a change of apps while on waits this long too).
pub const MIC_OFF_DELAY: i64 = 3 * SEC;
/// SMP-6: keys pressed this recently, or a mouse button let go this recently, count as typing / dragging.
pub const TYPING_KEYS: i64 = 3 * SEC;
pub const TYPING_MOUSE: i64 = 2 * SEC;

/// An app as macOS knows it: its bundle ID (or process name when it has none) and its name.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AppRef {
    pub id: String,
    pub name: String,
}

impl AppRef {
    pub fn new(id: &str, name: &str) -> AppRef {
        AppRef { id: id.into(), name: name.into() }
    }
}

/// An input device that's running.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MicDevice {
    pub name: String,
    /// CoreAudio says it's virtual or an aggregate (BlackHole, Loopback, a meeting app's own device).
    #[serde(rename = "virtual", default)]
    pub is_virtual: bool,
}

/// SMP-1: input devices running and the apps recording (macOS 14.2+; empty when unknown).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mic {
    pub devices: Vec<MicDevice>,
    pub apps: Vec<AppRef>,
    /// macOS's own processes recording (`corespeechd` joins whenever an app records): named only when no app is.
    pub daemons: Vec<AppRef>,
    /// macOS can tell who's recording (14.2+), so none listed means nobody is.
    pub apps_known: bool,
}

impl Mic {
    /// SMP-1: something is recording. A device with a microphone and a speaker in one (a headset, a speakerphone)
    /// also runs while it only plays sound, sustau's own included; then nobody is recording.
    pub fn in_use(&self) -> bool {
        let unknown = !self.apps_known;
        !self.devices.is_empty() && (unknown || !self.apps.is_empty() || !self.daemons.is_empty())
    }
}

/// SMP-3, NOT-4: a power assertion some process holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Assertion {
    pub pid: i32,
    /// The process holding it ("caffeinate", "WebKit.GPU").
    pub process: String,
    /// Its type ("PreventUserIdleDisplaySleep").
    #[serde(rename = "type")]
    pub kind: String,
    /// The name it was given ("Video Wake Lock").
    pub name: String,
    /// The app it's for: the process's own app, the outermost app around a helper, or the one it was made on
    /// behalf of (WebKit's media playback).
    pub app: Option<AppRef>,
}

/// SMP-4/5: the app in front, and whether its window covers its display.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Front {
    pub app: Option<AppRef>,
    pub fullscreen: bool,
}

/// Everything observed so far.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Signals {
    pub mic: Mic,
    pub camera: bool,
    pub assertions: Vec<Assertion>,
    pub front: Front,
    /// The apps open (with a menu-bar app's, for NOT-4).
    pub running: Vec<AppRef>,
}

/// SMP-3: the assertion types that keep the display on (`NoDisplaySleepAssertion` is the old name; Firefox
/// still uses it).
const DISPLAY_AWAKE: [&str; 2] = ["PreventUserIdleDisplaySleep", "NoDisplaySleepAssertion"];
/// SMP-3: words in an assertion's name that mean media is playing (specs/design/smart-pause.md).
const VIDEO_WORDS: [&str; 6] = ["video", "media", "tv", "player", "playback", "playing"];

/// NOT-4: words in an app's name or bundle ID that mean it keeps the Mac awake or moves the mouse for you
/// (lower case, without spaces).
const KEEP_AWAKE_WORDS: [&str; 8] =
    ["caffeine", "amphetamine", "keepingyouawake", "lungo", "theine", "jiggl", "mousemover", "movemouse"];

/// SMP-1: the microphone holds for each app recording (not excluded), or for "the microphone" when the apps
/// can't be told; only while a device that counts is running, and not when it's only playing sound.
pub fn mic_holds(m: &Mic, s: &Settings) -> BTreeSet<Hold> {
    let counts = m.devices.iter().any(|d| !(d.is_virtual && s.smart_ignore_virtual));
    if !counts || !m.in_use() {
        return BTreeSet::new();
    }
    let named = if m.apps.is_empty() { &m.daemons } else { &m.apps };
    if named.is_empty() {
        return BTreeSet::from([Hold::Microphone(None)]);
    }
    named.iter().filter(|a| !s.smart_mic_exclude.contains(&a.id)).map(|a| Hold::Microphone(Some(a.clone()))).collect()
}

/// SMP-3: an assertion that means a video is playing (not sustau's own: its name says sustau).
pub fn is_video(a: &Assertion) -> bool {
    let name = a.name.to_lowercase();
    DISPLAY_AWAKE.contains(&a.kind.as_str()) && !name.contains("sustau") && VIDEO_WORDS.iter().any(|w| name.contains(w))
}

/// SMP-2…5: the holds that need no delay.
pub fn other_holds(sig: &Signals, s: &Settings) -> BTreeSet<Hold> {
    let mut out = BTreeSet::new();
    if sig.camera {
        out.insert(Hold::Camera(None));
    }
    let front = sig.front.app.as_ref();
    for a in sig.assertions.iter().filter(|a| is_video(a)) {
        let app = a.app.clone().unwrap_or_else(|| AppRef::new(&a.process, &a.process));
        let shown = match s.smart_video_mode {
            VideoMode::Any => true,
            VideoMode::Frontmost => front.is_some_and(|f| f.id == app.id),
        };
        if shown && !s.smart_video_exclude.contains(&app.id) {
            out.insert(Hold::Video(app));
        }
    }
    if let Some(f) = front.filter(|_| sig.front.fullscreen) {
        out.insert(Hold::Fullscreen(f.clone()));
    }
    for c in &s.smart_apps {
        let in_front = front.is_some_and(|f| f.id == c.id);
        let on = match c.mode {
            AppMode::Running => sig.running.iter().any(|r| r.id == c.id),
            AppMode::Frontmost => in_front,
            AppMode::Fullscreen => in_front && sig.front.fullscreen,
        };
        if on {
            // the name macOS gives it now, else the one saved when it was chosen
            let name = sig.running.iter().chain(front).find(|r| r.id == c.id).map_or(&c.name, |r| &r.name);
            out.insert(Hold::App(AppRef::new(&c.id, name)));
        }
    }
    out
}

/// SMP-6: keys pressed in the last 3 s, a mouse button held, or one let go in the last 2 s.
pub fn typing(key_ms: i64, mouse_up_ms: i64, buttons_down: bool) -> bool {
    buttons_down || key_ms < TYPING_KEYS || mouse_up_ms < TYPING_MOUSE
}

/// NOT-4: what's keeping the Mac awake or moving the mouse: apps known for it, and `caffeinate` keeping the display
/// on. Names, as the warning shows them.
pub fn keep_awake_tools(sig: &Signals) -> BTreeSet<String> {
    let squash = |t: &str| t.to_lowercase().replace([' ', '-', '_'], "");
    let known = |a: &AppRef| {
        let (id, name) = (squash(&a.id), squash(&a.name));
        KEEP_AWAKE_WORDS.iter().any(|w| id.contains(w) || name.contains(w))
    };
    let mut out: BTreeSet<String> = sig.running.iter().filter(|a| known(a)).map(|a| a.name.clone()).collect();
    if sig.assertions.iter().any(|a| a.process == "caffeinate" && DISPLAY_AWAKE.contains(&a.kind.as_str())) {
        out.insert("caffeinate".into());
    }
    out
}

/// The signals, with the mic's delays applied: [`Smart::update`] says when the holds change.
#[derive(Debug, Default)]
pub struct Smart {
    pub sig: Signals,
    /// The mic holds the signals ask for, and since when (monotonic ms).
    mic_want: BTreeSet<Hold>,
    mic_since: i64,
    /// The mic holds in effect.
    mic_on: BTreeSet<Hold>,
    last: BTreeSet<Hold>,
}

impl Smart {
    pub fn new() -> Smart {
        Smart::default()
    }

    /// Call after a signal or the settings change, and on every tick. `Some` = the holds changed.
    pub fn update(&mut self, now: i64, s: &Settings) -> Option<BTreeSet<Hold>> {
        let want = mic_holds(&self.sig.mic, s);
        if want != self.mic_want {
            self.mic_want = want;
            self.mic_since = now;
        }
        if self.mic_want != self.mic_on {
            let delay = if self.mic_on.is_empty() { MIC_ON_DELAY } else { MIC_OFF_DELAY };
            if now - self.mic_since >= delay {
                self.mic_on = self.mic_want.clone();
            }
        }
        let mut all = self.mic_on.clone();
        all.extend(other_holds(&self.sig, s));
        (all != self.last).then(|| {
            self.last = all.clone();
            all
        })
    }

    /// The holds in effect.
    pub fn holds(&self) -> &BTreeSet<Hold> {
        &self.last
    }
}

#[cfg(test)]
mod tests;
