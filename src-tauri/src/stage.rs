//! The stage: carries out the engine's break effects on screen and speaker (specs/design/stage.md). It owns no
//! timing of its own beyond presentation (how long a toast stays up, when a pill fades); every break
//! decision comes from the engine, and every button on a surface goes back to it as an intent.
//!
//! Event contract with the UI (`src/surfaces/`):
//!
//! | Event        | Payload                                                     | Listener            |
//! |--------------|-------------------------------------------------------------|---------------------|
//! | `toast`      | `{kind: "heads-up" \| "welcome" \| "ready" \| "smart" \| "keepawake" \| "history" \| "update", preview, …}` | Toast |
//! | `toast-tick` | `{secs, total}`: heads-up countdown                         | Toast               |
//! | `countdown`  | `{secs, total, run}`: last seconds (orb or cursor)          | Orb, Countdown      |
//! | `break`      | `{view, progress}` at start, `null` at the end              | Overlay             |
//! | `break-tick` | engine `Progress` (elapsed, secs, skipIn, canEnd, overtime) | Overlay             |
//! | `battery`    | `{percent, charging, low}` or `null`, while a break is up    | Overlay             |
//! | `pill`       | `{icon, text}`: cursor pill (refusals, NOT-5)               | Hugger              |
//! | `reject`     | `{reason}`: the engine refused an intent                    | Overlay (shake)     |
//! | `check-in`   | `CheckInView` (items, held, secs, …) or `null`             | CheckIn             |
//!
//! Surfaces answer with `engine_intent {intent, preview}`; overlays made for a break ask `get_break` when
//! they load. **Previews** (Settings → Preview, Run demo) drive the same surfaces from a small script
//! here and never reach the engine; a real break always wins over a preview.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sustau_core::Settings;
use sustau_core::battery::{self, Power, Shown};
use sustau_core::checkin;
use sustau_core::engine::{
    BreakModel, CANCEL_FOR, Effect, Hold, Input, Intent, Now, OwnView, Progress, READY_TOAST_FOR, SEC, UNDO_FOR,
    UiModel,
};
use sustau_core::history::BreakKind;
use sustau_core::i18n::{Lang, Text, t as tr};
use sustau_core::messages::{self, Turns};
use sustau_core::settings::{FinalStyle, Sound, SoundTheme, Strictness};
use sustau_core::smart::AppRef;
use sustau_core::sound::{self, Clock, Cue};
use sustau_platform::{NativeEvent, Surface, platform};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;
use crate::surfaces;

/// PRE-1: the heads-up stays up this long, not counting time it is hovered or focused.
const TOAST_VISIBLE: i64 = 10 * SEC;
/// Previews of the other toasts.
const NOTE_VISIBLE: i64 = 8 * SEC;
/// NOT-3/4: the Smart Pause notice and the keep-awake warning stay this long, not counting time they're read.
const NOTICE_VISIBLE: i64 = 15 * SEC;
/// HIS-9: the history file's toast waits this long after launch (the toast's web view is still loading), then for
/// nothing else to be on screen.
const TELL_AFTER: i64 = 3 * SEC;
/// NFR-2: a break surface outlives its break by at most this, whatever happens to Rust.
const GRACE_SECS: i64 = 30;
/// During overtime (BRK-6) the overlay's own deadline is pushed this often.
const EXTEND_EVERY: i64 = 10 * SEC;
const PILL_SECS: f64 = 3.5;
/// The demo (Settings → Run demo): heads-up this long before a break of `DEMO_BREAK`.
const DEMO_LEAD: i64 = 10 * SEC;
const DEMO_BREAK: i64 = 20 * SEC;
/// A previewed overtime ends by itself after this.
const PREVIEW_OVERTIME: i64 = 30 * SEC;
/// A preview of one of your break types lasts this long.
const PREVIEW_OWN: i64 = 20 * SEC;
/// TYP-5: a lock type locks when its break screen has faded in (`overlay-shown`), or after this at the latest.
const LOCK_AT_THE_LATEST: i64 = 3 * SEC;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToastKind {
    HeadsUp,
    Welcome,
    /// NOT-8: a scheduled break is ready (shown and hidden by the engine).
    Ready,
    /// NOT-3: Smart Pause is holding a due break (shown and hidden by the engine).
    Smart,
    /// NOT-4: something keeps the Mac awake (the runner decides when).
    KeepAwake,
    /// HIS-9: the history file couldn't be used at launch (told once).
    History,
    /// APP-14: a new version is out (told once; the runner decides when).
    Update,
}

/// A toast told once (HIS-9's history file, APP-14's new version): waiting to be shown from `from` (monotonic ms), or
/// up now (`from == i64::MAX`). A heads-up or another toast that takes its place puts it back, so it's told in full.
struct Tell {
    kind: ToastKind,
    from: i64,
    payload: Value,
}

struct ToastUp {
    kind: ToastKind,
    preview: bool,
    since: i64,
    /// Time on screen while not hovered or focused (PRE-1a: reading it pauses the auto-hide).
    read: i64,
    secs: i64,
    total: i64,
    /// How long it may stay (ms): the welcome back's Undo window.
    life: i64,
    /// ADB-5: closing it (×, Esc, a swipe) means Keep going: the welcome back without a "was that …?".
    keep_going: bool,
}

struct CountdownUp {
    surface: Surface,
    preview: bool,
    secs: i64,
    total: i64,
}

struct BreakUp {
    preview: bool,
    progress: Value,
    extended: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Toast,
    Countdown,
    Break,
}

/// A preview played without the engine: optional heads-up (`lead`), optional last seconds (`cd`),
/// optional break (`length`); all in ms.
struct Script {
    started: i64,
    lead: i64,
    cd: i64,
    length: i64,
    kind: BreakKind,
    step: Step,
    break_at: i64,
    /// Skip unlocks this long into the break; `None` = never (Strict).
    hold: Option<i64>,
    wait_for_done: bool,
    /// A preview of one of your break types.
    own: Option<OwnView>,
    /// BRK-5, DSC-6 (long breaks).
    end_long_after: i64,
}

pub struct Stage {
    app: AppHandle,
    toast: Option<ToastUp>,
    /// Toasts told once, waiting or up now.
    tells: Vec<Tell>,
    /// APP-14: the new version a toast has just shown (the runner then counts it as told).
    update_shown: Option<String>,
    hover: bool,
    key: bool,
    /// What the engine was last told about the heads-up being read (`Input::ToastHover`).
    told_hover: bool,
    countdown: Option<CountdownUp>,
    brk: Option<BreakUp>,
    /// BRK-13: the power source as last reported (watched only while a break screen is up), and what the break
    /// screen was last told to show of it.
    power: Option<Power>,
    battery: Option<Shown>,
    script: Option<Script>,
    /// Overlay web views are made per break; each set gets a new generation (label `overlay-{gen}-{i}`).
    generation: i32,
    /// BRK-3: how far each list of messages has got, and the order the break screen shuffles them in (per launch).
    turns: Turns,
    seed: u32,
    /// Bumped per countdown, so the orb replays its animation.
    run: u32,
    last_tick: Option<i64>,
    notes: Vec<String>,
    /// TYP-5: lock the Mac once the break screen is in (deadline, monotonic).
    lock_pending: Option<i64>,
    /// Synthesised sounds, by theme and cue (≈ 100 ms each in a debug build); the theme in use is made ahead.
    sounds: SoundCache,
    warmed: Option<Sound>,
    /// SND-7: the clock's tick and tock (made on first use), which plays next, and when one last played.
    ticks: [Option<Arc<Vec<u8>>>; 2],
    tock: bool,
    last_clock_tick: Option<i64>,
    /// The menu-bar panel is open, and the count its clock last ticked on.
    panel_open: bool,
    panel_count: Option<i64>,
    /// SND-8: your own sound files as read (by file name), and how loud each theme cue is, to match them to.
    files: HashMap<String, Arc<Vec<u8>>>,
    targets: HashMap<(Sound, Cue), f64>,
}

type SoundCache = Arc<Mutex<HashMap<(Sound, Cue), Arc<Vec<u8>>>>>;

const ALL_CUES: [Cue; 18] = [
    Cue::HeadsUp,
    Cue::Step(5),
    Cue::Step(4),
    Cue::Step(3),
    Cue::Step(2),
    Cue::Step(1),
    Cue::Start,
    Cue::StartLong,
    Cue::End,
    Cue::Ready,
    Cue::Welcome,
    Cue::Fresh,
    Cue::KeepGoing,
    Cue::TimesUp,
    Cue::Blink,
    Cue::Posture,
    Cue::Nudge,
    Cue::Ticked,
];

/// SND-7: the shortest gap between two ticks, so clocks that tick together sound once.
const TICK_GAP: i64 = 700;

/// The count the panel's clock ticks with: to the next break, a break's time left, a timed pause.
fn panel_count(ui: &UiModel) -> Option<i64> {
    match ui.phase {
        "working" => Some(ui.next_in),
        "break" => ui.in_break.as_ref().map(|p| p.elapsed),
        "paused" => ui.paused_for,
        _ => None,
    }
}

fn ceil_secs(ms: i64) -> i64 {
    (ms.max(0) + SEC - 1) / SEC
}

fn countdown_lead(s: &Settings) -> i64 {
    match s.final_style {
        FinalStyle::Off => 0,
        FinalStyle::Orb | FinalStyle::Cursor => i64::from(s.final_secs) * SEC,
    }
}

impl Stage {
    pub fn new(app: AppHandle) -> Stage {
        Stage {
            app,
            toast: None,
            tells: vec![],
            update_shown: None,
            hover: false,
            key: false,
            told_hover: false,
            countdown: None,
            brk: None,
            power: None,
            battery: None,
            script: None,
            generation: 0,
            turns: Turns::default(),
            seed: sustau_core::time::now_ms() as u32,
            run: 0,
            last_tick: None,
            notes: vec![],
            lock_pending: None,
            sounds: Arc::default(),
            warmed: None,
            ticks: [None, None],
            tock: false,
            last_clock_tick: None,
            panel_open: false,
            panel_count: None,
            files: HashMap::new(),
            targets: HashMap::new(),
        }
    }

    /// The last seconds are on screen: the runner ticks finely so each step lands on its second.
    pub fn counting(&self) -> bool {
        self.countdown.is_some()
    }

    /// The menu-bar panel is open (it's sent the status only then).
    pub fn panel_open(&self) -> bool {
        self.panel_open
    }

    /// Something is moving on screen that wants ticks faster than 1 Hz.
    pub fn busy(&self) -> bool {
        self.script.is_some() || self.countdown.is_some() || self.toast.is_some() || self.lock_pending.is_some()
    }

    /// Something of the break is on screen (heads-up or another toast, last seconds, break screen, a preview
    /// of them): no check-in now (CHK-3).
    pub fn on_screen(&self) -> bool {
        self.busy() || self.brk.is_some()
    }

    /// Carry out what the check-ins say (CHK): the check-in surface and its sound.
    pub fn check_ins(&mut self, outs: Vec<checkin::Out>, s: &Settings) {
        for o in outs {
            match o {
                checkin::Out::Show(v) => {
                    let names: Vec<&str> = v.items.iter().map(|i| i.id.as_str()).collect();
                    self.note(format!("check-in {}{}", names.join(" + "), if v.preview { " (preview)" } else { "" }));
                    let opts = json!({
                        "pos": v.pos, "count": v.items.len(), "held": v.held, "hidden": v.hidden, "dim": v.dim, "ripple": v.ripple,
                        "look": v.look, "max": v.secs + 10,
                    });
                    self.emit("check-in", serde_json::to_value(&v).unwrap_or(Value::Null));
                    platform().show(Surface::CheckIn, &opts);
                }
                checkin::Out::Hide => {
                    self.note("check-in away");
                    self.emit("check-in", Value::Null);
                    platform().hide(Surface::CheckIn);
                }
                checkin::Out::Sound(cue) => self.cue(cue, s),
            }
        }
    }

    /// What happened since the last call, for the trace and the debug page.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    fn note(&mut self, line: impl Into<String>) {
        self.notes.push(format!("stage {}", line.into()));
    }

    fn emit(&self, event: &str, payload: Value) {
        let _ = self.app.emit(event, payload);
    }

    // ── engine effects ──────────────────────────────────────────────────────────────────────────────

    /// Carry out one effect. Returns inputs the engine should hear about (the heads-up was hidden or read).
    pub fn effect(&mut self, t: Now, e: &Effect, s: &Settings) -> Vec<Input> {
        match e {
            Effect::ShowToast(m) => {
                self.end_preview();
                let length = match m.kind {
                    BreakKind::Short => i64::from(s.short_for_secs),
                    BreakKind::Long | BreakKind::Own => i64::from(s.long_for_secs),
                };
                let lead = i64::from(s.heads_up_secs()).max(m.secs);
                let payload = json!({ "kind": "heads-up", "next": m.kind, "length": length, "secs": m.secs,
                    "total": lead, "canSnooze": m.can_snooze, "snoozeOut": m.snooze_out.as_ref().map(|x| x.render(self.lang())), "canSkip": m.can_skip,
                    "preview": false });
                // DSC-3: sent again with other buttons while it's up, it doesn't chime again
                let up = self.toast.as_ref().is_some_and(|x| x.kind == ToastKind::HeadsUp && !x.preview);
                self.show_toast(t, ToastKind::HeadsUp, false, payload, m.secs, lead, s);
                if !up {
                    self.cue(Cue::HeadsUp, s);
                }
            }
            Effect::HideToast => {
                // (the keep-awake warning's Got it is a plain dismiss)
                let real = |k| {
                    matches!(
                        k,
                        ToastKind::HeadsUp
                            | ToastKind::Welcome
                            | ToastKind::KeepAwake
                            | ToastKind::History
                            | ToastKind::Update
                    )
                };
                if self.toast.as_ref().is_some_and(|x| real(x.kind) && !x.preview) {
                    self.hide_toast();
                }
            }
            Effect::ShowReady(r) => {
                self.end_preview();
                let payload = json!({ "kind": "ready", "id": r.id, "name": r.name, "icon": r.icon, "preview": false });
                self.show_toast(t, ToastKind::Ready, false, payload, 0, 0, s);
                self.cue(Cue::Ready, s);
            }
            Effect::SmartNotice(h) => {
                // one toast at a time: a heads-up, welcome back or reminder up keeps its place
                if !self.real_toast_up() {
                    self.end_preview();
                    self.show_toast(t, ToastKind::Smart, false, smart_payload(self.lang(), h, false), 0, 0, s);
                    self.cue(Cue::HeadsUp, s);
                }
            }
            Effect::HideSmartNotice => {
                if self.toast.as_ref().is_some_and(|x| x.kind == ToastKind::Smart && !x.preview) {
                    self.hide_toast();
                }
            }
            Effect::HideReady => {
                if self.toast.as_ref().is_some_and(|x| x.kind == ToastKind::Ready && !x.preview) {
                    self.hide_toast();
                }
            }
            Effect::ShowCountdown { secs } => {
                self.end_preview();
                self.show_countdown(*secs, ceil_secs(countdown_lead(s)).max(*secs), false, s);
                self.step(*secs, s);
            }
            Effect::HideCountdown => {
                if self.countdown.as_ref().is_some_and(|c| !c.preview) {
                    self.hide_countdown();
                }
            }
            Effect::PresentBreak(b) => {
                self.end_preview();
                self.hide_toast();
                self.hide_countdown();
                let view = self.view(b, s, false);
                let own = b.own.is_some();
                let progress = json!({ "elapsed": 0, "secs": b.secs, "skipIn": b.skip_in, "canEnd": own,
                    "overtime": false, "canCancel": own });
                // until I'm back has no end the overlay can know: its deadline is pushed like overtime's
                let open = b.own.as_ref().is_some_and(|o| o.open);
                self.present_break(t, view, progress, if open { GRACE_SECS } else { b.secs + GRACE_SECS }, s);
                self.lock_pending = None;
            }
            Effect::UpdateBreak(p) => {
                if self.brk.as_ref().is_some_and(|b| !b.preview) {
                    self.progress(t, p, s);
                }
            }
            Effect::DismissBreak(end) => {
                if self.brk.as_ref().is_some_and(|b| !b.preview) {
                    self.note(format!("break ends ({end:?})"));
                    self.dismiss_break();
                }
                self.lock_pending = None;
            }
            Effect::WelcomeBack { away_secs, long, undo_secs, maybe } => {
                // The heads-up matters more than a greeting; one toast at a time.
                if !self.toast.as_ref().is_some_and(|x| x.kind == ToastKind::HeadsUp && !x.preview) {
                    self.end_preview();
                    let payload = json!({ "kind": "welcome", "awaySecs": away_secs, "long": long,
                        "undoSecs": undo_secs, "maybe": maybe, "preview": false });
                    self.show_toast(t, ToastKind::Welcome, false, payload, 0, 0, s);
                    if let Some(x) = &mut self.toast {
                        x.life = undo_secs * SEC;
                        x.keep_going = maybe.is_none();
                    }
                    self.cue(Cue::Welcome, s);
                }
            }
            Effect::PlaySound(cue) => self.cue(*cue, s),
            Effect::KeepAwake(on) => {
                self.note(format!("keep awake {}", if *on { "on" } else { "off" }));
                platform().keep_awake(*on);
            }
            Effect::Reject { intent, reason } => self.refused(intent, reason, s),
            _ => {}
        }
        self.sync_hover()
    }

    /// After every engine step: countdown numbers, toast auto-hide, preview script, overtime deadline.
    pub fn tick(&mut self, t: Now, ui: &UiModel, s: &Settings) -> Vec<Input> {
        let dt = self.last_tick.map_or(0, |l| (t.mono - l).clamp(0, 2 * SEC));
        self.last_tick = Some(t.mono);
        if self.warmed != Some(s.base_sound()) {
            self.warm(s.base_sound());
        }
        let mut back = vec![];
        let mut ticked = vec![];
        self.script_tick(t, s);

        let reading = self.hover || self.key;
        if let Some(x) = &mut self.toast {
            if !reading {
                x.read += dt;
            }
            let real_heads_up = x.kind == ToastKind::HeadsUp && !x.preview;
            if real_heads_up && ui.next_in != x.secs {
                x.secs = ui.next_in;
                let _ = self.app.emit("toast-tick", json!({ "secs": x.secs, "total": x.total }));
                ticked.push(Clock::HeadsUp);
            }
            let over = match x.kind {
                ToastKind::HeadsUp => x.read >= TOAST_VISIBLE,
                // the Undo lasts exactly as long as the engine keeps it (ADB-5, TYP-9a)
                ToastKind::Welcome => t.mono - x.since >= x.life,
                // the engine says when (TYP-9); a preview goes like a note
                ToastKind::Ready => x.preview && x.read >= NOTE_VISIBLE,
                ToastKind::Smart | ToastKind::KeepAwake | ToastKind::History | ToastKind::Update => {
                    x.read >= if x.preview { NOTE_VISIBLE } else { NOTICE_VISIBLE }
                }
            };
            if over {
                self.hide_toast();
                if real_heads_up {
                    back.push(Input::User(Intent::DismissToast));
                }
            }
        }
        let up = self.toast.as_ref().filter(|x| !x.preview).map(|x| x.kind);
        self.tells.retain(|x| x.from != i64::MAX || up == Some(x.kind)); // read, dismissed or swiped: told
        if !self.on_screen()
            && let Some(x) = self.tells.iter().find(|x| t.mono >= x.from)
        {
            let (kind, payload) = (x.kind, x.payload.clone());
            self.show_toast(t, kind, false, payload, 0, 0, s);
        }
        if self.lock_pending.is_some_and(|at| t.mono >= at) {
            self.lock_now("deadline");
        }
        if let Some(c) = &mut self.countdown
            && !c.preview
            && ui.next_in != c.secs
        {
            c.secs = ui.next_in;
            let _ = self.app.emit("countdown", json!({ "secs": c.secs, "total": c.total, "run": self.run }));
            self.step(ui.next_in, s);
            ticked.push(Clock::Countdown);
        }
        // the panel's clock ticks with the count it shows (Panel.tsx `ticking`)
        let count = if self.panel_open { panel_count(ui) } else { None };
        if count.is_some() && self.panel_count.is_some() && count != self.panel_count {
            ticked.push(Clock::Panel);
        }
        self.panel_count = count;
        for c in ticked {
            self.clock_tick(t, c, s);
        }
        back.extend(self.sync_hover());
        back
    }

    /// Native events about our surfaces.
    pub fn native(&mut self, t: Now, ev: &NativeEvent, s: &Settings) -> Vec<Input> {
        let mut back = vec![];
        match ev {
            NativeEvent::ToastHover { inside } => self.hover = *inside,
            NativeEvent::ToastKey { key } => self.key = *key,
            NativeEvent::ToastSwiped => {
                // the panel already slid away; PRE-1b
                if let Some(x) = self.toast.take() {
                    self.note("toast swiped away");
                    (self.hover, self.key) = (false, false);
                    if x.keep_going && !x.preview {
                        back.push(Input::User(Intent::UndoNaturalBreak));
                    } else if matches!(x.kind, ToastKind::HeadsUp | ToastKind::Ready | ToastKind::Welcome) && !x.preview
                    {
                        back.push(Input::User(Intent::DismissToast));
                    }
                }
            }
            NativeEvent::HuggerShaken => self.note("pill shaken off"),
            NativeEvent::PanelOpened => self.panel_open = true,
            NativeEvent::PanelClosed => (self.panel_open, self.panel_count) = (false, None),
            NativeEvent::OverlayNeed { count } => self.make_overlays(*count),
            &NativeEvent::Power { percent, charging, on_battery, has_battery } => {
                self.note(format!(
                    "power {percent}%{}{}{}",
                    if charging { " charging" } else { "" },
                    if on_battery { " on battery" } else { " on AC" },
                    if has_battery { "" } else { " (no battery)" }
                ));
                if self.brk.is_some() {
                    self.power = Some(Power { percent, charging, on_battery, has_battery });
                    self.show_battery(s);
                }
            }
            NativeEvent::OverlayShown => {
                if self.lock_pending.is_some() {
                    self.lock_now("faded in");
                }
            }
            NativeEvent::OverlayClosed { indexes } => {
                for i in indexes {
                    if let Some(w) = self.app.get_webview_window(&format!("overlay-{}-{}", i / 100, i % 100)) {
                        let _ = w.destroy();
                    }
                }
                self.note(format!("overlay web views destroyed {indexes:?}"));
            }
            NativeEvent::Expired(surface) => {
                self.note(format!("{surface:?} hid itself at its deadline"));
                match surface {
                    Surface::Overlay => {
                        if let Some(b) = self.brk.take() {
                            self.stop_power();
                            self.publish_break(Value::Null);
                            if b.preview {
                                self.script = None;
                            } else if b.progress["overtime"] == json!(true) {
                                back.push(Input::User(Intent::Done));
                            }
                        }
                    }
                    Surface::Toast => {
                        if let Some(x) = self.toast.take()
                            && matches!(x.kind, ToastKind::HeadsUp | ToastKind::Ready)
                            && !x.preview
                        {
                            back.push(Input::User(Intent::DismissToast));
                        }
                    }
                    Surface::Orb | Surface::Countdown => self.countdown = None,
                    _ => {}
                }
            }
            _ => {}
        }
        let _ = (t, s);
        back.extend(self.sync_hover());
        back
    }

    /// A heads-up, welcome back or reminder of the engine's, or the history file's toast, is up (they keep their
    /// place: one toast at a time).
    fn real_toast_up(&self) -> bool {
        self.toast.as_ref().is_some_and(|x| {
            matches!(
                x.kind,
                ToastKind::HeadsUp | ToastKind::Welcome | ToastKind::Ready | ToastKind::History | ToastKind::Update
            ) && !x.preview
        })
    }

    /// HIS-9: say once, in a toast, what was wrong with the history file at launch. It waits until nothing else is
    /// on screen; a heads-up (or another toast) that comes while it's up takes its place, and it shows again after.
    pub fn tell(&mut self, t: Now, payload: Value) {
        self.tells.push(Tell { kind: ToastKind::History, from: t.mono + TELL_AFTER, payload });
    }

    /// APP-14: say that `version` is out, once, in a toast. It waits like the history file's toast. APP-10: with
    /// *Install and restart* when it's `installable`.
    pub fn tell_update(&mut self, t: Now, version: &str, installable: bool) {
        self.tells.retain(|x| x.kind != ToastKind::Update);
        let payload = json!({ "kind": "update", "version": version, "installable": installable, "preview": false });
        self.tells.push(Tell { kind: ToastKind::Update, from: t.mono, payload });
    }

    /// APP-14: the version the new-version toast has shown since the last call, if any.
    pub fn take_update_shown(&mut self) -> Option<String> {
        self.update_shown.take()
    }

    /// NOT-4: warn that these keep the Mac awake, unless another toast or anything of a break is on screen.
    /// Whether it showed.
    pub fn keep_awake_warning(&mut self, t: Now, tools: &[String], s: &Settings) -> bool {
        if self.on_screen() {
            return false;
        }
        self.show_toast(t, ToastKind::KeepAwake, false, keep_awake_payload(tools, false), 0, 0, s);
        true
    }

    /// PRE-1a: the break waits while the heads-up is hovered or focused.
    fn sync_hover(&mut self) -> Vec<Input> {
        let want =
            (self.hover || self.key) && self.toast.as_ref().is_some_and(|x| x.kind == ToastKind::HeadsUp && !x.preview);
        if want == self.told_hover {
            return vec![];
        }
        self.told_hover = want;
        vec![Input::ToastHover(want)]
    }

    // ── surfaces ────────────────────────────────────────────────────────────────────────────────────

    #[allow(clippy::too_many_arguments)]
    fn show_toast(
        &mut self,
        t: Now,
        kind: ToastKind,
        preview: bool,
        payload: Value,
        secs: i64,
        total: i64,
        s: &Settings,
    ) {
        self.note(format!(
            "toast {}{}",
            payload["kind"].as_str().unwrap_or("?"),
            if preview { " (preview)" } else { "" }
        ));
        let undo_secs = payload["undoSecs"].as_i64();
        let up = self.toast.as_ref().filter(|x| !x.preview).map(|x| x.kind);
        if let Some(k) = up.filter(|&k| k != kind)
            && let Some(x) = self.tells.iter_mut().find(|x| x.kind == k && x.from == i64::MAX)
        {
            self.notes.push(format!("stage {k:?} toast put back: another took its place"));
            x.from = t.mono;
        }
        if !preview && let Some(x) = self.tells.iter_mut().find(|x| x.kind == kind) {
            x.from = i64::MAX; // up now: once it goes (read, dismissed, swiped), it's been told
            if kind == ToastKind::Update {
                self.update_shown = payload["version"].as_str().map(str::to_string);
            }
        }
        self.emit("toast", payload);
        if kind == ToastKind::HeadsUp {
            self.emit("toast-tick", json!({ "secs": secs, "total": total }));
        }
        let max = match kind {
            ToastKind::HeadsUp => total + 45,
            ToastKind::Welcome => undo_secs.unwrap_or(UNDO_FOR / SEC) + 4,
            ToastKind::Ready => READY_TOAST_FOR / SEC + 30,
            ToastKind::Smart | ToastKind::KeepAwake | ToastKind::History | ToastKind::Update => 60,
        };
        platform().show(Surface::Toast, &json!({ "pos": s.toast_pos, "max": max }));
        (self.hover, self.key) = (false, false);
        self.toast =
            Some(ToastUp { kind, preview, since: t.mono, read: 0, secs, total, life: UNDO_FOR, keep_going: false });
    }

    fn hide_toast(&mut self) {
        if self.toast.take().is_some() {
            platform().hide(Surface::Toast);
            (self.hover, self.key) = (false, false);
        }
    }

    fn show_countdown(&mut self, secs: i64, total: i64, preview: bool, s: &Settings) {
        let surface = match s.final_style {
            FinalStyle::Orb => Surface::Orb,
            FinalStyle::Cursor => Surface::Countdown,
            FinalStyle::Off => return,
        };
        self.run += 1;
        self.note(format!("countdown {surface:?} from {secs}"));
        self.emit("countdown", json!({ "secs": secs, "total": total, "run": self.run }));
        platform().show(surface, &json!({ "max": total + 40 }));
        self.countdown = Some(CountdownUp { surface, preview, secs, total });
    }

    fn hide_countdown(&mut self) {
        if let Some(c) = self.countdown.take() {
            platform().hide(c.surface);
        }
    }

    /// What every overlay of this break shows (same message on every display). `own`: your break type's
    /// name, icon and messages (TYP-5).
    fn view(&mut self, b: &BreakModel, s: &Settings, preview: bool) -> Value {
        // BRK-3: the next message of this break's own list
        let message = self.turns.take(&messages::list_of(b));
        let messages = b
            .own
            .as_ref()
            .and_then(|o| o.id.as_deref())
            .and_then(|id| s.break_types.iter().find(|t| t.id == id))
            .and_then(|t| t.messages.clone());
        json!({
            "kind": b.kind, "secs": b.secs, "skipIn": b.skip_in, "canSnooze": b.can_snooze, "own": b.own,
            "messages": messages, "message": message, "seed": self.seed, "lockButton": s.lock_button, "escEsc": s.esc_esc,
            "background": s.background, "preview": preview,
        })
    }

    /// TYP-5: the engine asked to lock the Mac as a lock-type break starts; it happens once the break screen
    /// has faded in (`overlay-shown`), so the person sees what's going on.
    pub fn lock_after_fade(&mut self, t: Now) {
        self.note("lock once the break screen is in");
        self.lock_pending = Some(t.mono + LOCK_AT_THE_LATEST);
    }

    fn lock_now(&mut self, why: &str) {
        self.lock_pending = None;
        if self.brk.as_ref().is_some_and(|b| !b.preview) {
            self.note(format!("lock screen ({why})"));
            platform().lock_screen();
        }
    }

    /// `max`: seconds the overlay may stay up on its own clock (NFR-2).
    fn present_break(&mut self, t: Now, view: Value, progress: Value, max: i64, s: &Settings) {
        let preview = view["preview"] == json!(true);
        self.note(format!("break {} {}s{}", view["kind"], view["secs"], if preview { " (preview)" } else { "" }));
        if self.brk.is_none() {
            // BRK-13: watched only while a break screen is up; the native layer reports at once
            platform().watch_power(true);
        }
        self.brk = Some(BreakUp { preview, progress: progress.clone(), extended: t.mono });
        self.publish_break(json!({ "view": view, "progress": progress, "battery": self.battery }));
        // starts the overlay session; Swift answers with OverlayNeed (one web view per screen)
        platform().show(Surface::Overlay, &json!({ "background": s.background, "max": max }));
    }

    fn progress(&mut self, t: Now, p: &Progress, s: &Settings) {
        let value = json!(p);
        let Some(b) = &mut self.brk else { return };
        if b.progress["elapsed"] != value["elapsed"] {
            self.clock_tick(t, Clock::Break, s);
        }
        let Some(b) = &mut self.brk else { return };
        if b.progress != value {
            b.progress = value.clone();
            if let Some(st) = self.app.try_state::<AppState>() {
                st.set_break_progress(value.clone());
            }
            let _ = self.app.emit("break-tick", value);
        }
        // BRK-6: an overtime break (or until I'm back) has no end the overlay can know; keep moving its deadline
        // while we're alive
        let open = !b.preview && p.secs == 0;
        if (p.overtime || open) && t.mono - b.extended >= EXTEND_EVERY {
            b.extended = t.mono;
            platform().show(Surface::Overlay, &json!({ "max": GRACE_SECS }));
        }
    }

    fn dismiss_break(&mut self) {
        if self.brk.take().is_some() {
            self.stop_power();
            platform().hide(Surface::Overlay);
            self.publish_break(Value::Null);
        }
    }

    /// BRK-13: tell the break screens what to show of the battery, if that changed (`battery::shown` decides).
    fn show_battery(&mut self, s: &Settings) {
        let now = battery::shown(self.power, s.show_battery);
        if now == self.battery {
            return;
        }
        self.battery = now;
        let value = json!(now);
        self.note(format!("battery {value}"));
        if let Some(st) = self.app.try_state::<AppState>() {
            st.set_break_battery(value.clone());
        }
        self.emit("battery", value);
    }

    /// BRK-13: *Show battery* applies at once to a break screen that's up.
    pub fn settings_changed(&mut self, s: &Settings) {
        if self.brk.is_some() {
            self.show_battery(s);
        }
    }

    /// The break screen is gone: stop watching the power source, and forget it (the next break reads it afresh).
    fn stop_power(&mut self) {
        platform().watch_power(false);
        (self.power, self.battery) = (None, None);
    }

    fn publish_break(&self, v: Value) {
        if let Some(st) = self.app.try_state::<AppState>() {
            *st.break_now() = v.clone();
        }
        self.emit("break", v);
    }

    /// One web view per screen, made now and destroyed after the break (about 11–17 MB each, specs/design/native-macos.md).
    fn make_overlays(&mut self, count: usize) {
        if self.brk.is_none() {
            return; // ended meanwhile; Swift closes late arrivals itself
        }
        self.generation += 1;
        let (generation, app) = (self.generation, self.app.clone());
        let count = count.min(99) as i32;
        self.note(format!("overlay web views ×{count} (set {generation})"));
        let _ = self.app.run_on_main_thread(move || {
            for i in 0..count {
                let label = format!("overlay-{generation}-{i}");
                if let Err(e) =
                    surfaces::create(&app, &label, "overlay", Surface::Overlay, generation * 100 + i, 1440.0, 900.0)
                {
                    eprintln!("[stage] {label}: {e}");
                }
            }
        });
    }

    /// APP-11: the language in use, for the words the stage puts on screen.
    fn lang(&self) -> Lang {
        self.app.try_state::<AppState>().map_or(Lang::En, |s| s.lang())
    }

    /// A pill with a catalogue line.
    fn pill_t(&mut self, icon: &str, key: &'static str) {
        let text = tr(self.lang(), key, &[]);
        self.pill(icon, &text);
    }

    fn pill(&mut self, icon: &str, text: &str) {
        self.note(format!("pill {text:?}"));
        self.emit("pill", json!({ "icon": icon, "text": text }));
        let w = 62.0 + text.chars().count() as f64 * 7.1;
        platform().show(Surface::Hugger, &json!({ "w": w, "max": PILL_SECS }));
    }

    // ── sounds (SND) ─────────────────────────────────────────────────────────────────────────────────

    /// A moment's sound, if a theme and its switch allow (SND-3), at its bus's volume (SND-4).
    fn cue(&mut self, cue: Cue, s: &Settings) {
        if cue.wanted(s) {
            self.sound(cue, s);
        }
    }

    /// The theme in use plays `cue`: your file for it if your theme has one (and the file is still there), else
    /// the built-in theme's (SND-8).
    fn sound(&mut self, cue: Cue, s: &Settings) {
        if let Some((bytes, volume, what)) = self.resolve(s.own_theme(), s.base_sound(), cue, s) {
            self.note(format!("sound {cue:?} ({what}) at {:.0}%", volume * 100.0));
            if volume > 0.0 {
                platform().play_sound(&bytes, volume);
            }
        }
    }

    /// What plays for `cue` with `theme` of yours (or none) over the built-in `base`: its bytes, its volume
    /// (the bus's, times the matching gain for a file of yours) and what it is, for the trace.
    fn resolve(
        &mut self,
        theme: Option<&SoundTheme>,
        base: Sound,
        cue: Cue,
        s: &Settings,
    ) -> Option<(Arc<Vec<u8>>, f64, String)> {
        if let Some(c) = theme.and_then(|t| cue.slots().iter().find_map(|k| t.sounds.get(*k)))
            && let Some(bytes) = self.file(&c.file)
        {
            let target =
                *self.targets.entry((base, cue)).or_insert_with(|| sound::target_db(base, cue).unwrap_or(-18.0));
            return Some((bytes, (cue.volume(s) * sound::gain_to(target, c)).min(1.0), format!("yours: {}", c.name)));
        }
        Some((self.wav(base, cue)?, cue.volume(s), format!("{base:?}")))
    }

    fn file(&mut self, name: &str) -> Option<Arc<Vec<u8>>> {
        if let Some(b) = self.files.get(name) {
            return Some(b.clone());
        }
        let path = crate::sounds::dir(&self.app)?.join(name);
        match std::fs::read(&path) {
            Ok(b) => {
                let b = Arc::new(b);
                self.files.insert(name.to_string(), b.clone());
                Some(b)
            }
            Err(e) => {
                self.note(format!("sound file {name} missing ({e}): the theme's instead"));
                None
            }
        }
    }

    /// One of the last seconds (1–5 to go).
    fn step(&mut self, secs: i64, s: &Settings) {
        if (1..=5).contains(&secs) {
            self.cue(Cue::Step(secs as u8), s);
        }
    }

    /// A built-in theme's sound for `cue`, made once (`None` for the theme None).
    fn wav(&mut self, theme: Sound, cue: Cue) -> Option<Arc<Vec<u8>>> {
        let cached = self.sounds.lock().ok().and_then(|m| m.get(&(theme, cue)).cloned());
        cached.or_else(|| {
            let wav = Arc::new(sound::wav(theme, cue)?);
            if let Ok(mut m) = self.sounds.lock() {
                m.insert((theme, cue), wav.clone());
            }
            Some(wav)
        })
    }

    /// SND-7: one tick of the clock, if that place's switch is on. Clocks on screen together (the heads-up and
    /// the panel, a break on several displays) make one tick a second, not several; tick and tock take turns.
    fn clock_tick(&mut self, t: Now, clock: Clock, s: &Settings) {
        if !clock.ticks(s) || self.last_clock_tick.is_some_and(|l| t.mono - l < TICK_GAP) {
            return;
        }
        self.last_clock_tick = Some(t.mono);
        let i = usize::from(self.tock);
        self.tock = !self.tock;
        let wav = self.ticks[i].get_or_insert_with(|| Arc::new(sound::tick(i == 1))).clone();
        let volume = f64::from(s.tick_volume) / 100.0;
        if volume > 0.0 {
            platform().play_sound(&wav, volume);
        }
    }

    /// Make the theme's sounds ahead, off this thread, so the first heads-up or step isn't late.
    fn warm(&mut self, theme: Sound) {
        self.warmed = Some(theme);
        if theme == Sound::None {
            return;
        }
        let sounds = self.sounds.clone();
        std::thread::spawn(move || {
            for cue in ALL_CUES {
                if sounds.lock().map(|m| m.contains_key(&(theme, cue))).unwrap_or(true) {
                    continue;
                }
                if let Some(wav) = sound::wav(theme, cue)
                    && let Ok(mut m) = sounds.lock()
                {
                    m.insert((theme, cue), Arc::new(wav));
                }
            }
        });
    }

    /// The Sounds page's ▶: `gallery:sound:<cue>` plays the theme in use's sound for a moment, even when that
    /// moment is off, so you can hear it first; `gallery:sound:mine:<theme>:<moment>` one of your themes' (its
    /// sheet's ▶); `gallery:sounds:<theme>` a built-in theme's whole sequence (SND-5) and `gallery:sounds:mine:<id>`
    /// yours.
    fn preview_sound(&mut self, id: &str, s: &Settings) {
        if let Some(id) = id.strip_prefix("sounds:mine:") {
            let Some(theme) = s.sound_themes.iter().find(|t| t.id == id) else { return };
            self.tour_mine(theme, s);
        } else if let Some(theme) = id.strip_prefix("sounds:") {
            let theme = serde_json::from_value::<Sound>(json!(theme)).unwrap_or(s.sound);
            if let Some(wav) = sound::tour(theme, s) {
                self.note(format!("sound tour {theme:?}"));
                platform().play_sound(&wav, 1.0);
            }
        } else if !s.sounds_on() {
            self.pill_t("mark", "pill.soundsOff");
        } else if id == "sound:tick" {
            platform().play_sound(&Clock::preview(), f64::from(s.tick_volume) / 100.0);
        } else if let Some((theme, slot)) = id.strip_prefix("sound:mine:").and_then(|r| r.split_once(':')) {
            let (Some(theme), Some(cue)) = (s.sound_themes.iter().find(|t| t.id == theme), Cue::from_id(slot)) else {
                return;
            };
            if let Some((bytes, volume, what)) = self.resolve(Some(theme), theme.base, cue, s) {
                self.note(format!("sound {cue:?} ({what}) at {:.0}%", volume * 100.0));
                platform().play_sound(&bytes, volume);
            }
        } else if let Some(cue) = id.strip_prefix("sound:").and_then(Cue::from_id) {
            self.sound(cue, s);
        }
    }

    /// SND-5 for a theme of yours: heads-up, the last three seconds, the start and the end at their real spacing,
    /// each your file or the gap filler's, played from a thread of its own (the files can't be mixed here).
    fn tour_mine(&mut self, theme: &SoundTheme, s: &Settings) {
        let parts = [
            (0.0, Cue::HeadsUp),
            (2.4, Cue::Step(3)),
            (3.4, Cue::Step(2)),
            (4.4, Cue::Step(1)),
            (5.4, Cue::Start),
            (10.0, Cue::End),
        ];
        let plan: Vec<_> = parts
            .iter()
            .filter_map(|&(at, cue)| self.resolve(Some(theme), theme.base, cue, s).map(|(b, v, _)| (at, b, v)))
            .collect();
        self.note(format!("sound tour {:?} ({} sounds)", theme.name, plan.len()));
        std::thread::spawn(move || {
            let start = std::time::Instant::now();
            for (at, bytes, volume) in plan {
                let wait = std::time::Duration::from_secs_f64(at).saturating_sub(start.elapsed());
                std::thread::sleep(wait);
                platform().play_sound(&bytes, volume);
            }
        });
    }

    /// The engine said no: shake the break screen's button and say why next to the cursor (NOT-5).
    fn refused(&mut self, intent: &Intent, reason: &Text, s: &Settings) {
        let limit = matches!(intent, Intent::Snooze { .. })
            && matches!(reason.key, "reason.noSnoozesToday" | "reason.noSnoozesSession" | "reason.strictNoSnooze");
        let reason = reason.render(self.lang());
        self.emit("reject", json!({ "reason": reason, "intent": intent }));
        if limit && !s.not_snooze_limit {
            return;
        }
        let icon = match intent {
            Intent::Snooze { .. } => "alarm",
            Intent::Skip => "lock",
            _ => "mark",
        };
        self.pill(icon, &reason);
    }

    // ── previews (Settings → Preview, Run demo): the real surfaces, no engine ────────────────────────

    fn real_on_screen(&self) -> bool {
        self.brk.as_ref().is_some_and(|b| !b.preview)
            || self.countdown.as_ref().is_some_and(|c| !c.preview)
            || self.toast.as_ref().is_some_and(|x| x.kind == ToastKind::HeadsUp && !x.preview)
    }

    pub fn preview(&mut self, t: Now, id: &str, s: &Settings) {
        if self.real_on_screen() {
            return self.pill_t("mark", "pill.previewLater");
        }
        self.end_preview();
        match id {
            // the heads-up gets at least 5 s of its own before the last seconds take over
            "demo" => {
                let lead = DEMO_LEAD.max(countdown_lead(s) + 5 * SEC);
                self.start_script(t, lead, countdown_lead(s), DEMO_BREAK, None, s);
            }
            "gallery:heads-up" => self.start_script(t, i64::from(s.heads_up_lead.max(10)) * SEC, 0, 0, None, s),
            "gallery:break" => self.start_script(t, 0, 0, i64::from(s.short_for_secs) * SEC, None, s),
            "gallery:ready" => {
                let r = s.break_types.iter().find(|t| t.on && t.schedule.is_some()).or(s.break_types.first());
                let (id, name, icon) = r.map_or(("lunch", "Lunch", "fork"), |t| (&t.id, t.name.as_str(), &t.icon));
                let payload = json!({ "kind": "ready", "id": id, "name": name, "icon": icon, "preview": true });
                self.show_toast(t, ToastKind::Ready, true, payload, 0, 0, s);
                self.cue(Cue::Ready, s);
            }
            p if p.starts_with("gallery:type:") => {
                let Some(bt) = s.break_types.iter().find(|bt| bt.id == p["gallery:type:".len()..]) else {
                    return self.note(format!("no break type for {p:?}"));
                };
                let view = OwnView {
                    id: Some(bt.id.clone()),
                    name: bt.name.clone(),
                    icon: bt.icon.clone(),
                    open: bt.secs.is_none(),
                };
                self.start_script(t, 0, 0, PREVIEW_OWN, Some(view), s);
            }
            "gallery:welcome" => {
                let payload = json!({ "kind": "welcome", "awaySecs": 240, "long": false,
                    "undoSecs": UNDO_FOR / SEC, "preview": true });
                self.show_toast(t, ToastKind::Welcome, true, payload, 0, 0, s);
                self.cue(Cue::Welcome, s);
            }
            "gallery:smart" => {
                let h = Hold::Microphone(Some(AppRef::new("us.zoom.xos", "zoom.us")));
                self.show_toast(t, ToastKind::Smart, true, smart_payload(self.lang(), &h, true), 0, 0, s);
                self.cue(Cue::HeadsUp, s);
            }
            "gallery:keepawake" => self.show_toast(
                t,
                ToastKind::KeepAwake,
                true,
                keep_awake_payload(&["Amphetamine".into()], true),
                0,
                0,
                s,
            ),
            // HIS-9: the history file's toast, damaged or unavailable (the paths are made up)
            "gallery:history" | "gallery:history-unavailable" => {
                let folder = "/Users/you/Library/Application Support/local.sustau";
                let problem = if id == "gallery:history" {
                    json!({ "kind": "fresh-after-damage", "broken": format!("{folder}/sustau.db.broken-2026-12-07"),
                        "error": "not a database" })
                } else {
                    json!({ "kind": "unavailable", "path": format!("{folder}/sustau.db"), "diskFull": false,
                        "error": "unable to open database file" })
                };
                let payload = json!({ "kind": "history", "problem": problem, "preview": true });
                self.show_toast(t, ToastKind::History, true, payload, 0, 0, s);
            }
            // APP-14: the new-version toast (the version is made up), with APP-10's Install and restart
            "gallery:update" => {
                let payload = json!({ "kind": "update", "version": "1.1.0", "installable": true, "preview": true });
                self.show_toast(t, ToastKind::Update, true, payload, 0, 0, s);
            }
            "gallery:snoozelimit" => self.pill_t("alarm", "reason.noSnoozesToday"),
            "gallery:overtime" => {
                let text = Text::new("pill.overtime").arg("mins", 52).render(self.lang());
                self.pill("mark", &text);
            }
            "gallery:sound" => self.sound(Cue::Start, s),
            p if p.starts_with("gallery:sound") => self.preview_sound(&p["gallery:".len()..], s),
            other => self.note(format!("unknown preview {other:?}")),
        }
    }

    fn start_script(&mut self, t: Now, lead: i64, cd: i64, length: i64, own: Option<OwnView>, s: &Settings) {
        let hold = match s.strictness {
            Strictness::Relaxed => Some(0),
            Strictness::Balanced => Some(i64::from(s.skip_hold) * SEC),
            Strictness::Strict => None,
        };
        let kind = if length >= i64::from(s.long_for_secs) * SEC { BreakKind::Long } else { BreakKind::Short };
        let mut sc = Script {
            started: t.mono,
            lead,
            cd,
            length,
            kind,
            step: Step::Toast,
            break_at: 0,
            hold,
            wait_for_done: s.wait_for_done,
            own,
            end_long_after: i64::from(s.end_long_after),
        };
        if lead > 0 {
            let payload = json!({ "kind": "heads-up", "next": kind, "length": length.max(DEMO_BREAK) / SEC,
                "secs": lead / SEC, "total": lead / SEC, "canSnooze": hold.is_some(), "canSkip": hold.is_some(), "preview": true });
            self.show_toast(t, ToastKind::HeadsUp, true, payload, lead / SEC, lead / SEC, s);
            self.cue(Cue::HeadsUp, s);
            self.script = Some(sc);
        } else {
            self.begin_preview_break(t, &mut sc, s);
            self.script = Some(sc);
        }
    }

    fn begin_preview_break(&mut self, t: Now, sc: &mut Script, s: &Settings) {
        self.hide_toast();
        self.hide_countdown();
        if sc.length <= 0 {
            sc.length = i64::from(s.short_for_secs) * SEC;
        }
        sc.step = Step::Break;
        sc.break_at = t.mono;
        let own = sc.own.clone();
        let b = BreakModel {
            kind: if own.is_some() { BreakKind::Own } else { sc.kind },
            secs: if own.as_ref().is_some_and(|o| o.open) { 0 } else { sc.length / SEC },
            skip_in: if own.is_some() { None } else { sc.hold.map(ceil_secs) },
            can_snooze: own.is_none() && sc.hold.is_some(), // DSC-1: no hold is Strict
            own,
        };
        let view = self.view(&b, s, true);
        let own = b.own.is_some();
        let progress = json!({ "elapsed": 0, "secs": b.secs, "skipIn": b.skip_in, "canEnd": own, "overtime": false,
            "canCancel": own });
        self.present_break(t, view, progress, b.secs + PREVIEW_OVERTIME / SEC + GRACE_SECS, s);
        let long = sc.kind == BreakKind::Long
            || sc.own.as_ref().is_some_and(|o| o.open)
            || sc.own.is_some() && sc.length >= i64::from(s.long_for_secs) * SEC;
        self.cue(if long { Cue::StartLong } else { Cue::Start }, s);
    }

    fn script_tick(&mut self, t: Now, s: &Settings) {
        let Some(mut sc) = self.script.take() else { return };
        let el = t.mono - sc.started;
        let mut keep = true;
        match sc.step {
            Step::Toast => {
                let heads_up = self.toast.as_ref().is_some_and(|x| x.kind == ToastKind::HeadsUp && x.preview);
                if !heads_up && el < sc.lead {
                    keep = false; // dismissed, swiped or timed out: the preview is over
                } else if sc.cd > 0 && el >= sc.lead - sc.cd && sc.length > 0 {
                    self.hide_toast();
                    self.show_countdown(ceil_secs(sc.lead - el), ceil_secs(sc.cd), true, s);
                    self.step(ceil_secs(sc.lead - el), s);
                    sc.step = Step::Countdown;
                } else if el >= sc.lead {
                    if sc.length > 0 {
                        self.begin_preview_break(t, &mut sc, s);
                    } else {
                        self.hide_toast();
                        keep = false;
                    }
                } else if let Some(x) = &mut self.toast {
                    let secs = ceil_secs(sc.lead - el);
                    if secs != x.secs {
                        x.secs = secs;
                        let _ = self.app.emit("toast-tick", json!({ "secs": secs, "total": x.total }));
                        self.clock_tick(t, Clock::HeadsUp, s);
                    }
                }
            }
            Step::Countdown => {
                if el >= sc.lead {
                    self.begin_preview_break(t, &mut sc, s);
                } else if let Some(c) = &mut self.countdown {
                    let secs = ceil_secs(sc.lead - el);
                    if secs != c.secs {
                        c.secs = secs;
                        let _ = self.app.emit("countdown", json!({ "secs": secs, "total": c.total, "run": self.run }));
                        self.step(secs, s);
                        self.clock_tick(t, Clock::Countdown, s);
                    }
                }
            }
            Step::Break => {
                if self.brk.is_none() {
                    keep = false; // its overlay hit the deadline
                } else {
                    let p = Self::script_progress(&sc, t);
                    let was_over = self.brk.as_ref().is_some_and(|b| b.progress["overtime"] == json!(true));
                    self.progress(t, &p, s);
                    if p.overtime && !was_over {
                        self.cue(Cue::TimesUp, s);
                    }
                    let e = t.mono - sc.break_at;
                    let done = if sc.wait_for_done && sc.own.is_none() {
                        e >= sc.length + PREVIEW_OVERTIME
                    } else {
                        e >= sc.length
                    };
                    if done {
                        self.cue(Cue::End, s);
                        self.dismiss_break();
                        keep = false;
                    }
                }
            }
        }
        if keep {
            self.script = Some(sc);
        }
    }

    fn script_progress(sc: &Script, t: Now) -> Progress {
        let e = t.mono - sc.break_at;
        let own = sc.own.is_some();
        Progress {
            elapsed: e / SEC,
            secs: if sc.own.as_ref().is_some_and(|o| o.open) { 0 } else { sc.length / SEC },
            skip_in: if own { None } else { sc.hold.map(|h| ceil_secs(h - e)) },
            // the same rule as the engine's (BRK-5, DSC-6)
            can_end: own
                || (sc.kind == BreakKind::Long && sc.end_long_after > 0 && e * 100 >= sc.length * sc.end_long_after),
            overtime: !own && sc.wait_for_done && e >= sc.length,
            can_cancel: own && e < CANCEL_FOR,
        }
    }

    /// A button pressed on a preview surface: play it out here, never in the engine.
    pub fn preview_intent(&mut self, t: Now, intent: &Intent, s: &Settings) {
        self.note(format!("preview intent {intent:?}"));
        let step = self.script.as_ref().map(|sc| sc.step);
        match (intent, step) {
            (Intent::StartNow, Some(Step::Toast | Step::Countdown)) => {
                if let Some(mut sc) = self.script.take() {
                    self.begin_preview_break(t, &mut sc, s);
                    self.script = Some(sc);
                }
            }
            (Intent::Skip, Some(Step::Break)) => {
                let Some(sc) = &self.script else { return };
                let e = t.mono - sc.break_at;
                let reason = match sc.hold {
                    None => Some(Text::new("reason.strictNoSkip")),
                    Some(h) if e < h => Some(Text::new("reason.skipUnlocksIn").arg("secs", ceil_secs(h - e))),
                    Some(_) => None,
                };
                match reason {
                    Some(r) => self.refused(intent, &r, s),
                    None => self.end_preview(),
                }
            }
            (Intent::EndEarly | Intent::Done, Some(Step::Break)) => {
                let Some(sc) = &self.script else { return };
                let p = Self::script_progress(sc, t);
                if p.can_end || p.overtime {
                    self.cue(Cue::End, s);
                    self.end_preview();
                } else if sc.kind == BreakKind::Long && sc.end_long_after > 0 {
                    let pct = sc.end_long_after;
                    self.refused(intent, &Text::new("reason.endOncePassed").arg("pct", pct), s);
                } else {
                    self.refused(intent, &Text::new("reason.shortNoEnd"), s);
                }
            }
            (Intent::LockScreen, _) => self.pill_t("lock", "pill.lockInRealBreaks"),
            // the welcome back's answers (SND-2)
            (Intent::UndoNaturalBreak | Intent::DismissToast | Intent::LabelAbsence { .. }, None)
                if self.toast.as_ref().is_some_and(|x| x.kind == ToastKind::Welcome) =>
            {
                self.cue(if *intent == Intent::UndoNaturalBreak { Cue::KeepGoing } else { Cue::Fresh }, s);
                self.end_preview();
            }
            _ => self.end_preview(),
        }
    }

    /// Take every preview surface down (a real break is coming, or the preview was closed).
    fn end_preview(&mut self) {
        self.script = None;
        if self.toast.as_ref().is_some_and(|x| x.preview) {
            self.hide_toast();
        }
        if self.countdown.as_ref().is_some_and(|c| c.preview) {
            self.hide_countdown();
        }
        if self.brk.as_ref().is_some_and(|b| b.preview) {
            self.dismiss_break();
        }
    }
}

/// NOT-3: "Microphone in use · zoom.us" over "Breaks paused during your call", with the hold's kind for
/// *Don't show again*.
fn smart_payload(lang: Lang, h: &Hold, preview: bool) -> Value {
    json!({ "kind": "smart", "eyebrow": h.label().render(lang), "title": h.notice().render(lang), "hold": h.kind(),
        "preview": preview })
}

/// NOT-4: "Amphetamine can hide when you step away".
fn keep_awake_payload(tools: &[String], preview: bool) -> Value {
    json!({ "kind": "keepawake", "tools": tools, "preview": preview })
}
