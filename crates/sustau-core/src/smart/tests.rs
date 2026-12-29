//! Smart Pause rules (SMP-1…6, NOT-4) with made-up signals.

use super::*;
use crate::settings::ChosenApp;

fn zoom() -> AppRef {
    AppRef::new("us.zoom.xos", "zoom.us")
}
fn safari() -> AppRef {
    AppRef::new("com.apple.Safari", "Safari")
}
fn chrome() -> AppRef {
    AppRef::new("com.google.Chrome", "Google Chrome")
}
fn mic_dev(name: &str, is_virtual: bool) -> MicDevice {
    MicDevice { name: name.into(), is_virtual }
}
fn call(apps: &[AppRef]) -> Mic {
    Mic { devices: vec![mic_dev("MacBook Pro Microphone", false)], apps: apps.to_vec(), ..Mic::default() }
}
fn video(app: Option<AppRef>, process: &str, kind: &str, name: &str) -> Assertion {
    Assertion { pid: 1, process: process.into(), kind: kind.into(), name: name.into(), app }
}
fn front(app: AppRef, fullscreen: bool) -> Front {
    Front { app: Some(app), fullscreen }
}

// ── SMP-1 microphone ───────────────────────────────────────────────────────────────────────────────

/// Proves SMP-1 AC1.
#[test]
fn the_mic_holds_per_app_or_for_the_mic_when_unknown() {
    let s = Settings::default();
    assert_eq!(mic_holds(&call(&[zoom()]), &s), BTreeSet::from([Hold::Microphone(Some(zoom()))]));
    assert_eq!(
        mic_holds(&call(&[zoom(), chrome()]), &s),
        BTreeSet::from([Hold::Microphone(Some(zoom())), Hold::Microphone(Some(chrome()))])
    );
    assert_eq!(mic_holds(&call(&[]), &s), BTreeSet::from([Hold::Microphone(None)]));
    // apps recording but no device running (a stale process object): nothing
    assert!(mic_holds(&Mic { apps: vec![zoom()], ..Mic::default() }, &s).is_empty());
}

/// Proves SMP-1 AC3.
#[test]
fn macos_helpers_are_named_only_when_no_app_records() {
    let s = Settings::default();
    let speech = AppRef::new("corespeechd", "corespeechd");
    let both = Mic { daemons: vec![speech.clone()], ..call(&[zoom()]) };
    assert_eq!(mic_holds(&both, &s), BTreeSet::from([Hold::Microphone(Some(zoom()))]));
    let alone = Mic { daemons: vec![speech.clone()], ..call(&[]) };
    assert_eq!(mic_holds(&alone, &s), BTreeSet::from([Hold::Microphone(Some(speech))]), "so it can be excluded");
}

/// Proves SMP-1 AC10.
#[test]
fn a_device_only_playing_sound_doesnt_hold() {
    let s = Settings::default();
    // a speakerphone: one device with a microphone and a speaker, "running" for either
    let speakerphone = Mic { devices: vec![mic_dev("Speakerphone", false)], apps_known: true, ..Mic::default() };
    assert!(!speakerphone.in_use());
    let mut sm = Smart::new();
    sm.sig.mic = speakerphone.clone();
    assert_eq!(sm.update(0, &s), None);
    assert_eq!(sm.update(60_000, &s), None, "however long it plays");
    // a call on it holds, and so does one of macOS's own helpers listening
    let zoom_on_it = Mic { apps: vec![zoom()], ..speakerphone.clone() };
    assert!(zoom_on_it.in_use());
    assert_eq!(mic_holds(&zoom_on_it, &s), BTreeSet::from([Hold::Microphone(Some(zoom()))]));
    let speech = AppRef::new("corespeechd", "corespeechd");
    let listening = Mic { daemons: vec![speech.clone()], ..speakerphone.clone() };
    assert_eq!(mic_holds(&listening, &s), BTreeSet::from([Hold::Microphone(Some(speech))]));
    // macOS 14.0 and 14.1 can't tell playing from recording: it holds rather than interrupt a call
    let cant_tell = Mic { apps_known: false, ..speakerphone };
    assert!(cant_tell.in_use());
    assert_eq!(mic_holds(&cant_tell, &s), BTreeSet::from([Hold::Microphone(None)]));
}

/// Proves SMP-1 AC4.
#[test]
fn excluded_apps_dont_hold() {
    let s = Settings {
        smart_mic_exclude: vec!["com.apple.SpeechRecognitionCore".into(), zoom().id],
        ..Settings::default()
    };
    assert!(mic_holds(&call(&[zoom()]), &s).is_empty());
    let dictation = AppRef::new("com.apple.SpeechRecognitionCore", "Dictation");
    assert_eq!(mic_holds(&call(&[dictation, chrome()]), &s), BTreeSet::from([Hold::Microphone(Some(chrome()))]));
    assert_eq!(mic_holds(&call(&[]), &s), BTreeSet::from([Hold::Microphone(None)]), "as on macOS 14.0 and 14.1");
}

/// Proves SMP-1 AC6.
#[test]
fn virtual_devices_can_be_ignored() {
    let mut s = Settings::default();
    assert!(s.smart_ignore_virtual, "on by default");
    let loopback = Mic { devices: vec![mic_dev("BlackHole 2ch", true)], apps: vec![zoom()], ..Mic::default() };
    assert!(mic_holds(&loopback, &s).is_empty());
    let both = Mic {
        devices: vec![mic_dev("BlackHole 2ch", true), mic_dev("AirPods", false)],
        apps: vec![zoom()],
        ..Mic::default()
    };
    assert_eq!(mic_holds(&both, &s).len(), 1);
    s.smart_ignore_virtual = false;
    assert_eq!(mic_holds(&loopback, &s), BTreeSet::from([Hold::Microphone(Some(zoom()))]));
}

/// Proves SMP-1 AC2.
#[test]
fn the_mic_waits_5s_to_hold_and_3s_to_let_go() {
    let s = Settings::default();
    let mut sm = Smart::new();
    assert_eq!(sm.update(0, &s), None);
    sm.sig.mic = call(&[zoom()]);
    assert_eq!(sm.update(1000, &s), None);
    assert_eq!(sm.update(5999, &s), None);
    assert_eq!(sm.update(6000, &s), Some(BTreeSet::from([Hold::Microphone(Some(zoom()))])));
    assert_eq!(sm.update(7000, &s), None, "only changes are reported");

    // a blip off and on again doesn't let go
    sm.sig.mic = Mic::default();
    sm.update(8000, &s);
    sm.sig.mic = call(&[zoom()]);
    assert_eq!(sm.update(9000, &s), None);
    assert_eq!(sm.update(20_000, &s), None);

    // a second app joining shows after the 3 s
    sm.sig.mic = call(&[zoom(), chrome()]);
    assert_eq!(sm.update(21_000, &s), None);
    assert_eq!(sm.update(24_000, &s).map(|h| h.len()), Some(2));

    // off: 3 s later
    sm.sig.mic = Mic::default();
    assert_eq!(sm.update(25_000, &s), None);
    assert_eq!(sm.update(28_000, &s), Some(BTreeSet::new()));
}

/// Proves SMP-1 AC5.
#[test]
fn an_exclusion_applies_to_a_call_already_holding() {
    let mut s = Settings::default();
    let mut sm = Smart::new();
    sm.sig.mic = call(&[zoom()]);
    sm.update(0, &s);
    assert!(sm.update(5000, &s).is_some());
    s.smart_mic_exclude = vec![zoom().id];
    sm.update(6000, &s);
    assert_eq!(sm.update(9000, &s), Some(BTreeSet::new()));
}

// ── SMP-2 camera ───────────────────────────────────────────────────────────────────────────────────

/// Proves SMP-2 AC1.
#[test]
fn the_camera_holds_at_once() {
    let s = Settings::default();
    let mut sm = Smart::new();
    sm.sig.camera = true;
    assert_eq!(sm.update(0, &s), Some(BTreeSet::from([Hold::Camera(None)])));
}

// ── SMP-3 video ────────────────────────────────────────────────────────────────────────────────────

/// Proves SMP-3 AC1.
#[test]
fn only_media_assertions_count_as_video() {
    let v = |process: &str, kind: &str, name: &str| is_video(&video(None, process, kind, name));
    assert!(v("firefox", "NoDisplaySleepAssertion", "video-playing"));
    assert!(v("Google Chrome Helper", "PreventUserIdleDisplaySleep", "Video Wake Lock"));
    assert!(v("WebKit.GPU", "PreventUserIdleDisplaySleep", "WebKit Media Playback"));
    assert!(!v("caffeinate", "PreventUserIdleDisplaySleep", "caffeinate command-line tool"));
    assert!(!v("sustau", "PreventUserIdleDisplaySleep", "sustau break in progress"));
    assert!(!v("Music", "PreventUserIdleSystemSleep", "Playing audio"), "system sleep isn't the display");
}

/// Proves SMP-3 AC2.
#[test]
fn video_holds_in_front_or_anywhere() {
    let mut s = Settings::default();
    let mut sig = Signals {
        assertions: vec![video(Some(safari()), "WebKit.GPU", "PreventUserIdleDisplaySleep", "WebKit Media Playback")],
        front: front(chrome(), false),
        ..Signals::default()
    };
    assert!(other_holds(&sig, &s).is_empty(), "frontmost only (the default) and Safari is behind");
    sig.front = front(safari(), false);
    assert_eq!(other_holds(&sig, &s), BTreeSet::from([Hold::Video(safari())]));
    sig.front = front(chrome(), false);
    s.smart_video_mode = VideoMode::Any;
    assert_eq!(other_holds(&sig, &s), BTreeSet::from([Hold::Video(safari())]));
    s.smart_video_exclude = vec![safari().id];
    assert!(other_holds(&sig, &s).is_empty());
}

/// Proves SMP-3 AC3.
#[test]
fn video_without_an_app_is_named_by_its_process() {
    let s = Settings { smart_video_mode: VideoMode::Any, ..Settings::default() };
    let sig = Signals {
        assertions: vec![video(None, "mpv", "PreventUserIdleDisplaySleep", "mpv video playback")],
        ..Signals::default()
    };
    assert_eq!(other_holds(&sig, &s), BTreeSet::from([Hold::Video(AppRef::new("mpv", "mpv"))]));
}

// ── SMP-4/5 full screen and chosen apps ────────────────────────────────────────────────────────────

/// Proves SMP-4 AC1.
#[test]
fn the_app_in_front_holds_when_full_screen() {
    let s = Settings::default();
    let game = AppRef::new("com.example.game", "Game");
    let sig = Signals { front: front(game.clone(), true), ..Signals::default() };
    assert_eq!(other_holds(&sig, &s), BTreeSet::from([Hold::Fullscreen(game.clone())]));
    let sig = Signals { front: front(game, false), ..Signals::default() };
    assert!(other_holds(&sig, &s).is_empty());
}

/// Proves SMP-5 AC1.
#[test]
fn chosen_apps_hold_in_their_mode() {
    let keynote = AppRef::new("com.apple.Keynote", "Keynote");
    let chosen = |mode| ChosenApp { id: keynote.id.clone(), name: "Keynote (old name)".into(), mode };
    let holds = |mode, sig: &Signals| {
        let s = Settings { smart_fullscreen: false, smart_apps: vec![chosen(mode)], ..Settings::default() };
        other_holds(sig, &s).into_iter().filter(|h| matches!(h, Hold::App(_))).collect::<Vec<_>>()
    };
    let open = Signals { running: vec![keynote.clone()], front: front(safari(), false), ..Signals::default() };
    let in_front =
        Signals { running: vec![keynote.clone()], front: front(keynote.clone(), false), ..Signals::default() };
    let full = Signals { running: vec![keynote.clone()], front: front(keynote.clone(), true), ..Signals::default() };
    let closed = Signals { front: front(safari(), false), ..Signals::default() };

    assert_eq!(holds(AppMode::Running, &open), vec![Hold::App(keynote.clone())], "named as macOS names it now");
    assert!(holds(AppMode::Running, &closed).is_empty());
    assert!(holds(AppMode::Frontmost, &open).is_empty());
    assert_eq!(holds(AppMode::Frontmost, &in_front).len(), 1);
    assert!(holds(AppMode::Fullscreen, &in_front).is_empty());
    assert_eq!(holds(AppMode::Fullscreen, &full).len(), 1);
    // not running: the saved name
    let gone = Signals { front: front(keynote.clone(), false), ..Signals::default() };
    assert_eq!(holds(AppMode::Frontmost, &gone), vec![Hold::App(keynote)]);
}

// ── SMP-6 typing ───────────────────────────────────────────────────────────────────────────────────

/// Proves SMP-6 AC1.
#[test]
fn typing_is_a_key_in_the_last_3s_or_the_mouse_in_use() {
    assert!(typing(2_900, 60_000, false));
    assert!(!typing(3_000, 60_000, false));
    assert!(typing(60_000, 1_500, false), "a drag just let go");
    assert!(!typing(60_000, 2_000, false));
    assert!(typing(60_000, 60_000, true), "a button held");
}

// ── NOT-4 keep-awake tools ─────────────────────────────────────────────────────────────────────────

/// Proves NOT-4 AC1.
#[test]
fn keep_awake_tools_are_found_by_name_and_caffeinate_by_its_assertion() {
    let sig = Signals {
        running: vec![
            AppRef::new("com.if.Amphetamine", "Amphetamine"),
            AppRef::new("info.marcel-dierkes.KeepingYouAwake", "KeepingYouAwake"),
            AppRef::new("com.example.jiggler", "Jiggler"),
            AppRef::new("com.example.mm", "Mouse Mover"),
            safari(),
        ],
        assertions: vec![
            video(None, "caffeinate", "PreventUserIdleDisplaySleep", "caffeinate command-line tool"),
            video(Some(safari()), "WebKit.GPU", "PreventUserIdleDisplaySleep", "WebKit Media Playback"),
        ],
        ..Signals::default()
    };
    let found = keep_awake_tools(&sig);
    assert_eq!(
        found.into_iter().collect::<Vec<_>>(),
        ["Amphetamine", "Jiggler", "KeepingYouAwake", "Mouse Mover", "caffeinate"]
    );
    // `caffeinate -i` (system sleep only) leaves the display alone
    let quiet = Signals {
        assertions: vec![video(None, "caffeinate", "PreventUserIdleSystemSleep", "caffeinate command-line tool")],
        ..Signals::default()
    };
    assert!(keep_awake_tools(&quiet).is_empty());
}
