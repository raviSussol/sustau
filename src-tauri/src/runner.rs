//! The engine thread (specs/design/architecture.md): owns the [`Engine`], turns OS signals and UI intents into engine inputs,
//! ticks it (1 Hz, 4 Hz near and during a break), and carries out the effects it returns: tray, panel
//! status, history rows, saved state, and (through the [`Stage`]) the break surfaces, sounds and keep-awake.
//! Nothing else decides when a break happens.

use std::collections::{BTreeSet, VecDeque};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};
use sustau_core::Settings;
use sustau_core::checkin::{CheckIns, Moment};
use sustau_core::engine::{Effect, Engine, Input, Intent, Now, OwnView, ReadyView, Record, Saved, UiModel};
use sustau_core::history::Segment;
use sustau_core::i18n::Lang;
use sustau_core::smart::{self, AppRef, Smart};
use sustau_core::update::{self as upd, Updates};
use sustau_platform::{NativeEvent, Session, platform};
use tauri::{AppHandle, Emitter, Manager};

use crate::stage::Stage;
use crate::state::AppState;
use crate::tray;

/// NOT-4: how often to look for apps that keep the Mac awake (the signals themselves arrive as they change).
const KEEP_AWAKE_EVERY: i64 = 10_000;
/// Crash safety and SCH-7: how often the open stretch and the engine state are saved.
const CHECKPOINT_EVERY: i64 = 60_000;
const DEBUG_LINES: usize = 40;

pub enum Msg {
    Input(Input),
    Session(Session),
    /// A Smart Pause signal (`mic`, `camera`, `front`, `apps`, `assertions`) as the native layer reported it.
    Smart {
        what: String,
        raw: Value,
    },
    /// Something happened to a break surface (hover, swipe, overlay web views needed or closed, deadline).
    Surface(NativeEvent),
    /// Settings → Preview / Run demo: show the real surfaces without the engine.
    Preview(String),
    /// A button on a preview surface.
    PreviewIntent(Intent),
    /// `SUSTAU_AUTOTEST` `present:<secs>`: idle reads 0 for this long (ms).
    Present(i64),
    /// The check-in (CHK-4): `done` (a held one) or `dismiss` (closed by hand).
    CheckIn(String),
    /// Rows were deleted (Delete all, sample data, retention): read today's numbers again.
    HistoryChanged,
    /// APP-14: check for a new version now, by hand (About, the Help menu).
    CheckUpdates,
    /// APP-14: the new-version check answered (`NativeEvent::Release`).
    Release {
        status: Option<u16>,
        body: String,
    },
    /// APP-10: *Install and restart* (the toast, About).
    InstallUpdate,
    /// APP-10: how the install is going (`NativeEvent::Install`).
    Install {
        stage: Option<String>,
        error: Option<String>,
    },
    Shutdown(Sender<()>),
}

/// The app's way into the engine thread.
#[derive(Clone)]
pub struct EngineHandle(Sender<Msg>);

impl EngineHandle {
    pub fn send(&self, msg: Msg) {
        let _ = self.0.send(msg);
    }
    pub fn intent(&self, intent: Intent) {
        self.send(Msg::Input(Input::User(intent)));
    }
    pub fn settings_changed(&self, s: Settings) {
        self.send(Msg::Input(Input::SettingsChanged(Box::new(s))));
    }
    /// Close the open interval and save state; waits up to a second.
    pub fn shutdown(&self) {
        let (tx, rx) = mpsc::channel();
        if self.0.send(Msg::Shutdown(tx)).is_ok() {
            let _ = rx.recv_timeout(Duration::from_secs(1));
        }
    }
}

/// `SUSTAU_FAST=1` (hand testing): each launch sets the test profile's rhythm to a break every 2 min,
/// short breaks 10 s, long ones 1 min, heads-up 30 s before. They are ordinary settings from then on: the
/// Settings window shows them and changes apply at once (until the next fast launch).
pub fn fast_rhythm(mut s: Settings) -> Settings {
    (s.short_every_secs, s.short_for_secs, s.long_for_secs, s.heads_up_lead) = (120, 10, 60, 30);
    s
}

pub fn fast() -> bool {
    std::env::var("SUSTAU_FAST").is_ok_and(|v| v == "1")
}

/// APP-14: the check's rules, with what earlier launches kept. `SUSTAU_FAST` checks 10 s after launch, then every
/// 2 min, so a faked newer release can be seen without waiting a day.
fn updates(app: &AppHandle) -> Updates {
    let history = app.try_state::<AppState>();
    let kv = |k: &str| history.as_ref().and_then(|s| s.history.as_ref()).and_then(|h| h.kv_get(k));
    let saved = upd::Saved::read(
        kv("updateCheckedAt").as_deref(),
        kv("updateLatest").as_deref(),
        kv("updateTold").as_deref(),
        kv("updateInstallable").as_deref(),
    );
    let running =
        upd::Version::parse(&app.package_info().version.to_string()).unwrap_or_else(|_| upd::Version::new(0, 0, 0));
    let timing = if fast() { upd::Timing::FAST } else { upd::Timing::DAILY };
    Updates::new(running, now().wall, saved, timing)
}

/// APP-14: where the check asks. `SUSTAU_UPDATE_URL` (debug builds and `SUSTAU_FAST` hand tests only) points it at a
/// local file or server, so a newer release can be faked.
fn update_url() -> String {
    hand_test_url().unwrap_or_else(upd::latest_url)
}

/// The hand-test switch, if it's set and allowed here. APP-10: the update archive and its signature sit beside it.
fn hand_test_url() -> Option<String> {
    let seam = cfg!(debug_assertions) || fast();
    std::env::var("SUSTAU_UPDATE_URL").ok().filter(|url| seam && !url.is_empty())
}

/// APP-10: the app bundle this copy runs from, if an update may replace it: not a bare binary (a debug build), and
/// never, on the test profile (`SUSTAU_FAST`), a copy in an `Applications` folder.
fn replaceable_bundle() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let exe = exe.canonicalize().unwrap_or(exe);
    let bundle = upd::bundle_of(&exe)?;
    upd::may_replace(bundle, fast()).then(|| bundle.to_path_buf())
}

pub fn channel() -> (EngineHandle, Receiver<Msg>) {
    let (tx, rx) = mpsc::channel();
    (EngineHandle(tx), rx)
}

/// What the panel and tray show. Keys match `src/surfaces/Panel.tsx`.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// `working` · `held` · `away` · `paused` · `off-hours` · `break`
    pub phase: String,
    /// Seconds to the next break.
    pub next: i64,
    pub next_long: bool,
    /// Why the due break waits (SMP-9).
    pub held: Option<String>,
    /// What Smart Pause is holding breaks for now, due or not (SMP-9).
    pub holding: Option<String>,
    /// Seconds of pause left; -1 = until resumed; 0 = not paused.
    pub paused: i64,
    /// During a break: seconds left (negative = overtime).
    pub break_left: Option<i64>,
    pub snoozes_left: Option<u32>,
    /// Why a snooze would be refused now (the panel's Snooze row says it).
    pub snooze_out: Option<String>,
    /// The coming break was snoozed (the Breaks page says so under the interval).
    pub snoozed: bool,
    /// APP-2a: away this many seconds, and away this long makes a fresh start.
    pub away_for: Option<i64>,
    pub fresh_at: i64,
    /// Screen time today, seconds (recorded + the open stretch).
    pub worked: i64,
    /// Breaks taken today.
    pub breaks: i64,
    pub interval: i64,
    pub break_for: i64,
    pub long_for: i64,
    /// The break running is one of yours (TYP-5).
    pub own: Option<OwnView>,
    /// TYP-9: "Lunch is ready · Start".
    pub ready: Option<ReadyView>,
}

pub fn now() -> Now {
    Now::system(platform().mono_ms())
}

pub fn spawn(app: AppHandle, rx: Receiver<Msg>, settings: Settings, saved: Option<Saved>) {
    std::thread::Builder::new()
        .name("sustau-engine".into())
        .spawn(move || {
            let t = now();
            let engine = match &saved {
                Some(s) => Engine::restore(settings, s, t),
                None => Engine::new(settings, t),
            };
            Runner::new(app, engine).run(rx)
        })
        .expect("start the engine thread");
}

struct Runner {
    app: AppHandle,
    engine: Engine,
    stage: Stage,
    /// Check-ins (CHK): ticked after the engine, never changing it.
    check_ins: CheckIns,
    /// Reasons the screen counts as locked (lock, screensaver, display asleep, user switched out).
    locked: BTreeSet<&'static str>,
    /// Smart Pause: the signals and the mic's delays (SMP).
    smart: Smart,
    /// SMP-6: what the engine was last told about typing.
    typing: bool,
    /// A break is due within a couple of seconds (typing only matters then).
    near_due: bool,
    /// Apps seen using the mic or playing video since launch (the Smart Pause page offers them to exclude).
    seen_mic: BTreeSet<AppRef>,
    seen_video: BTreeSet<AppRef>,
    /// NOT-4: the 04:00 day and the tools already warned about that day (kept in `kv.keepAwakeSeen`).
    keep_awake_seen: (String, BTreeSet<String>),
    keep_awake_at: i64,
    /// Autotest: idle reads 0 until then (monotonic ms).
    present_until: i64,
    last_checkpoint: i64,
    /// What the last checkpoint held (each row's start and kind, not its end): a change saves at once.
    checkpointed: Vec<(i64, String)>,
    brief: (i64, i64),
    /// The 04:00 day of the last tick (its start, epoch ms): a new one prunes history (HIS-6, *Keep history for*).
    day: Option<i64>,
    /// When today's numbers were last read; `None` = read them on the next status.
    brief_at: Option<i64>,
    last_status: Option<Value>,
    last_title: Option<String>,
    last_tooltip: Option<String>,
    last_icon: Option<tray::Icon>,
    /// What the right-click menu was last built from (it changes with your break types and reminders).
    last_menu: Option<tray::MenuModel>,
    /// Which of its rows could be used.
    last_menu_state: Option<tray::MenuState>,
    /// APP-14: the new-version check's rules and what's kept of them.
    updates: Updates,
    /// A check is on its way: by hand (`true`) or the daily one.
    checking: Option<bool>,
    /// The version handed to the stage to tell (it waits there until the screen is clear).
    update_queued: Option<String>,
    log: VecDeque<String>,
    /// `SUSTAU_TRACE=1`: print the log and tray changes to stdout.
    trace: bool,
}

impl Runner {
    fn new(app: AppHandle, engine: Engine) -> Runner {
        Runner {
            stage: Stage::new(app.clone()),
            updates: updates(&app),
            check_ins: CheckIns::new(),
            app,
            engine,
            locked: BTreeSet::new(),
            smart: Smart::new(),
            typing: false,
            near_due: false,
            seen_mic: BTreeSet::new(),
            seen_video: BTreeSet::new(),
            keep_awake_seen: (String::new(), BTreeSet::new()),
            keep_awake_at: 0,
            present_until: i64::MIN,
            last_checkpoint: 0,
            checkpointed: vec![],
            brief: (0, 0),
            day: None,
            brief_at: None,
            last_status: None,
            last_title: None,
            last_tooltip: None,
            last_icon: None,
            last_menu: None,
            last_menu_state: None,
            checking: None,
            update_queued: None,
            log: VecDeque::new(),
            trace: std::env::var_os("SUSTAU_TRACE").is_some(),
        }
    }

    fn run(mut self, rx: Receiver<Msg>) {
        let mut next_tick = Instant::now();
        // HIS-9: what was wrong with the history file at launch, told once
        if let Some(p) = self.app.try_state::<AppState>().and_then(|s| s.problem.clone()) {
            self.stage.tell(now(), json!({ "kind": "history", "problem": p, "preview": false }));
        }
        self.publish_update();
        loop {
            let wait = next_tick.saturating_duration_since(Instant::now());
            let t = now();
            let fx = match rx.recv_timeout(wait) {
                Ok(Msg::Input(input)) => self.input(t, input),
                Ok(Msg::Session(s)) => self.session(t, s),
                Ok(Msg::Smart { what, raw }) => {
                    self.smart_signal(t, &what, &raw);
                    self.smart_settle(t)
                }
                Ok(Msg::Surface(ev)) => {
                    let back = self.stage.native(t, &ev, self.engine.settings());
                    self.feed(t, back);
                    vec![]
                }
                Ok(Msg::Preview(id)) => {
                    self.note(t, format!("preview {id}"));
                    if let Some(r) = id.strip_prefix("gallery:check-in:") {
                        let outs = self.check_ins.preview(t, r, self.engine.settings());
                        self.stage.check_ins(outs, self.engine.settings());
                    } else {
                        self.stage.preview(t, &id, self.engine.settings());
                    }
                    self.feed(t, vec![]);
                    vec![]
                }
                Ok(Msg::CheckIn(what)) => {
                    self.note(t, format!("check-in {what}"));
                    let outs = if what == "done" { self.check_ins.done(t) } else { self.check_ins.dismiss(t) };
                    self.stage.check_ins(outs, self.engine.settings());
                    self.feed(t, vec![]);
                    vec![]
                }
                Ok(Msg::Present(ms)) => {
                    self.note(t, format!("autotest: present for {} s", ms / 1000));
                    self.present_until = t.mono + ms;
                    vec![]
                }
                Ok(Msg::HistoryChanged) => {
                    self.note(t, "history changed".into());
                    self.brief_at = None;
                    vec![Effect::Ui(Box::new(self.engine.ui(t)))]
                }
                Ok(Msg::CheckUpdates) => {
                    self.check_updates(t, true);
                    vec![]
                }
                Ok(Msg::Release { status, body }) => {
                    self.release(t, status, &body);
                    vec![]
                }
                Ok(Msg::InstallUpdate) => {
                    self.install_update(t);
                    vec![]
                }
                Ok(Msg::Install { stage, error }) => {
                    self.note(t, format!("update: install {}", error.as_deref().or(stage.as_deref()).unwrap_or("?")));
                    self.updates.progress(stage.as_deref(), error.as_deref());
                    self.publish_update();
                    vec![]
                }
                Ok(Msg::PreviewIntent(intent)) => {
                    self.stage.preview_intent(t, &intent, self.engine.settings());
                    vec![]
                }
                Ok(Msg::Shutdown(ack)) => {
                    let fx = self.engine.shutdown(t);
                    self.apply(t, fx);
                    if let Some(h) = self.history() {
                        let _ = h.clear_checkpoint();
                    }
                    let _ = ack.send(());
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.new_day(t);
                    let mut fx = self.smart_settle(t);
                    fx.extend(self.typing(t));
                    let idle_ms = if t.mono < self.present_until { 0 } else { platform().idle_ms() };
                    fx.extend(self.engine.reduce(t, Input::Tick { idle_ms }));
                    if t.mono - self.keep_awake_at >= KEEP_AWAKE_EVERY {
                        self.keep_awake_at = t.mono;
                        self.keep_awake(t);
                    }
                    self.updates_tick(t);
                    let ui = self.engine.ui(t);
                    let fast = ui.phase == "break" || (ui.phase == "working" && ui.next_in <= 10) || self.stage.busy();
                    // the last seconds step once a second (SND-2): close to the second, so the steps keep time
                    let ms = if ui.phase == "working" && ui.next_in <= 6 || self.stage.counting() {
                        50
                    } else if fast {
                        250
                    } else {
                        1000
                    };
                    next_tick = Instant::now() + Duration::from_millis(ms);
                    fx
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            self.apply(t, fx);
            self.restart_if_due(t);
        }
    }

    // ── APP-14: hearing about new versions ──────────────────────────────────────────────────────────────

    /// The daily check when it's due, and the toast once a newer version may be told.
    fn updates_tick(&mut self, t: Now) {
        let on = self.engine.settings().check_updates;
        if self.checking.is_none() && self.updates.due(t.wall, on) {
            self.check_updates(t, false);
        }
        if let Some(v) = self.updates.to_tell(on, self.stage.on_screen()).map(|v| v.to_string())
            && self.update_queued.as_ref() != Some(&v)
        {
            self.note(t, format!("update: telling {v}"));
            self.stage.tell_update(t, &v, self.updates.installable());
            self.update_queued = Some(v);
        }
        if let Some(v) = self.stage.take_update_shown().and_then(|v| upd::tag_version(&format!("v{v}"))) {
            self.updates.told(&v);
            self.save_updates();
        }
    }

    /// APP-10: once the update is ready, the restart waits while anything of a break is on screen. Asked after the
    /// effects of a tick have reached the stage, so a heads-up or break this tick starts holds it.
    fn restart_if_due(&mut self, t: Now) {
        if self.updates.restart_due(self.stage.on_screen() || self.check_ins.showing()) {
            self.restart(t);
        }
    }

    // ── APP-10: updates ─────────────────────────────────────────────────────────────────────────────────

    /// *Install and restart*: download and check the newer version, at addresses built here. Nothing installable, or
    /// an install already under way: nothing happens.
    fn install_update(&mut self, t: Now) {
        let Some(v) = self.updates.install() else {
            self.note(t, "update: nothing to install now".into());
            return self.publish_update();
        };
        if replaceable_bundle().is_none() {
            self.note(t, "update: this copy can't be replaced; by hand".into());
            self.updates.progress(None, Some("unwritable"));
            return self.publish_update();
        }
        let running = self.app.package_info().version.to_string();
        let request = upd::install_request(&v, hand_test_url().as_deref(), &running);
        self.note(t, format!("update: installing {v} from {}", request["archive"]));
        platform().install_update(&request);
        self.publish_update();
    }

    /// The update is ready and nothing of a break is on screen: save, swap, and quit without asking (APP-12). If the
    /// swap fails, carry on.
    fn restart(&mut self, t: Now) {
        self.updates.restarting();
        self.publish_update();
        self.note(t, "update: restarting".into());
        // what a crash would keep, first; the quit below saves as any quit does
        if let Some(h) = self.history() {
            let _ = h.checkpoint(&self.engine.closing(t));
        }
        self.persist(t);
        let answer = if replaceable_bundle().is_some() { platform().relaunch() } else { json!({ "error": "swap" }) };
        if answer["ok"] == true {
            self.app.exit(0);
        } else {
            self.note(t, format!("update: swap failed {answer}"));
            self.updates.swap_failed();
            self.publish_update();
        }
    }

    /// Ask GitHub for the latest release (one request at a time; a check by hand during the daily one takes it over).
    fn check_updates(&mut self, t: Now, by_hand: bool) {
        if let Some(h) = &mut self.checking {
            *h |= by_hand;
            return self.publish_update();
        }
        self.checking = Some(by_hand);
        self.updates.checking();
        self.publish_update();
        let url = update_url();
        self.note(t, format!("update: checking{} {url}", if by_hand { " by hand" } else { "" }));
        platform().check_release(&url, &upd::user_agent(&self.app.package_info().version.to_string()));
    }

    fn release(&mut self, t: Now, status: Option<u16>, body: &str) {
        let Some(by_hand) = self.checking.take() else { return };
        let answer = upd::read_answer(status, body);
        self.note(t, format!("update: {status:?} → {answer:?}"));
        self.updates.answered(t.wall, answer, by_hand);
        self.save_updates();
        self.publish_update();
    }

    fn publish_update(&self) {
        let state = self.updates.to_value();
        let newer = self.updates.newer().map(|v| v.to_string());
        if let Some(s) = self.app.try_state::<AppState>() {
            s.set_update(state.clone(), newer);
        }
        let _ = self.app.emit_to("main", "update", state);
    }

    fn save_updates(&self) {
        let Some(h) = self.history() else { return };
        let s = &self.updates.saved;
        let text = |v: &Option<upd::Version>| v.as_ref().map(|v| v.to_string()).unwrap_or_default();
        let _ = h.kv_set("updateCheckedAt", &s.checked_at.map(|c| c.to_string()).unwrap_or_default());
        let _ = h.kv_set("updateLatest", &text(&s.latest));
        let _ = h.kv_set("updateTold", &text(&s.told));
        let _ = h.kv_set("updateInstallable", s.installable_text());
    }

    fn history(&self) -> Option<&sustau_core::History> {
        self.app.try_state::<AppState>().and_then(|s| s.inner().history.as_ref())
    }

    fn input(&mut self, t: Now, input: Input) -> Vec<Effect> {
        let label = match &input {
            Input::User(i) => {
                format!("intent {}", serde_json::to_value(i).map(|v| v["intent"].to_string()).unwrap_or_default())
            }
            Input::SettingsChanged(_) => "settings changed".into(),
            other => format!("input {other:?}"),
        };
        self.note(t, label);
        let settings = matches!(input, Input::SettingsChanged(_));
        let mut fx = self.engine.reduce(t, input);
        if settings {
            fx.extend(self.smart_settle(t)); // exclusions, virtual devices, video mode, chosen apps: at once
            self.stage.settings_changed(self.engine.settings()); // BRK-13: Show battery, on a break screen that's up
        }
        fx
    }

    /// Several things count as a locked screen; the engine hears about the first and the last.
    fn session(&mut self, t: Now, s: Session) -> Vec<Effect> {
        self.note(t, format!("signal {s:?}"));
        let (reason, on) = match s {
            Session::Sleep => return self.engine.reduce(t, Input::WillSleep),
            Session::Wake => return self.engine.reduce(t, Input::DidWake),
            Session::Lock => ("lock", true),
            Session::Unlock => ("lock", false),
            Session::ScreensaverStart => ("screensaver", true),
            Session::ScreensaverStop => ("screensaver", false),
            Session::DisplaySleep => ("display", true),
            Session::DisplayWake => ("display", false),
            Session::SwitchOut => ("switched", true),
            Session::SwitchIn => ("switched", false),
        };
        let was = !self.locked.is_empty();
        if on {
            self.locked.insert(reason);
        } else {
            self.locked.remove(reason);
        }
        match (was, !self.locked.is_empty()) {
            (false, true) => self.engine.reduce(t, Input::ScreenLocked),
            (true, false) => self.engine.reduce(t, Input::ScreenUnlocked),
            _ => vec![],
        }
    }

    /// A Smart Pause signal changed: keep it, note it, and tell the Smart Pause page.
    fn smart_signal(&mut self, t: Now, what: &str, raw: &Value) {
        let sig = &mut self.smart.sig;
        let line = match what {
            "mic" => {
                sig.mic = serde_json::from_value(raw.clone()).unwrap_or_default();
                self.seen_mic.extend(sig.mic.apps.iter().cloned());
                let devices: Vec<String> = sig
                    .mic
                    .devices
                    .iter()
                    .map(|d| if d.is_virtual { format!("{} (virtual)", d.name) } else { d.name.clone() })
                    .collect();
                let state = match (sig.mic.in_use(), devices.is_empty()) {
                    (true, _) => "on",
                    (false, false) => "playing only",
                    (false, true) => "off",
                };
                format!("mic {state} {:?} helpers {:?} on {devices:?}", names(&sig.mic.apps), names(&sig.mic.daemons))
            }
            "camera" => {
                sig.camera = raw["active"].as_bool().unwrap_or(false);
                format!("camera {} {}", if sig.camera { "on" } else { "off" }, raw["devices"])
            }
            "front" => {
                sig.front = serde_json::from_value(raw.clone()).unwrap_or_default();
                let app = sig.front.app.as_ref().map_or("none", |a| a.id.as_str());
                format!("front {app}{}", if sig.front.fullscreen { " (full screen)" } else { "" })
            }
            "apps" => {
                sig.running = serde_json::from_value(raw["running"].clone()).unwrap_or_default();
                format!("apps {} open", sig.running.len())
            }
            "assertions" => {
                sig.assertions = serde_json::from_value(raw["list"].clone()).unwrap_or_default();
                let video: Vec<AppRef> =
                    sig.assertions.iter().filter(|a| smart::is_video(a)).filter_map(|a| a.app.clone()).collect();
                self.seen_video.extend(video);
                let list: Vec<String> = sig
                    .assertions
                    .iter()
                    .map(|a| {
                        let app = a.app.as_ref().map_or(a.process.as_str(), |x| x.id.as_str());
                        format!("{app} {:?}{}", a.name, if smart::is_video(a) { " (video)" } else { "" })
                    })
                    .collect();
                format!("assertions {list:?}")
            }
            other => format!("{other}?"),
        };
        self.note(t, format!("signal {line}"));
        self.emit_smart();
    }

    /// The live picture for the Smart Pause page (and the panel's mic chip).
    fn emit_smart(&self) {
        let sig = &self.smart.sig;
        let video: Vec<&AppRef> =
            sig.assertions.iter().filter(|a| smart::is_video(a)).filter_map(|a| a.app.as_ref()).collect();
        let value = json!({
            "mic": { "active": sig.mic.in_use(), "apps": sig.mic.apps, "devices": sig.mic.devices },
            "camera": sig.camera,
            "video": video,
            "front": sig.front,
            "holds": self.smart.holds().iter().map(|h| h.label().render(self.lang())).collect::<Vec<_>>(),
            "seen": { "mic": self.seen_mic, "video": self.seen_video },
            "running": sig.running,
        });
        if let Some(st) = self.app.try_state::<AppState>() {
            *st.smart() = value.clone();
        }
        let _ = self.app.emit("smart", value);
    }

    /// Apply the mic's delays and the settings; tell the engine when the holds change.
    fn smart_settle(&mut self, t: Now) -> Vec<Effect> {
        let Some(holds) = self.smart.update(t.mono, self.engine.settings()) else { return vec![] };
        self.note(t, format!("holds {:?}", holds.iter().map(|h| h.label().to_string()).collect::<Vec<_>>()));
        self.emit_smart();
        self.engine.reduce(t, Input::HoldsChanged(holds))
    }

    /// SMP-6: typing or dragging, read only while a break is about to start (the engine only asks then).
    fn typing(&mut self, t: Now) -> Vec<Effect> {
        let on = self.near_due && self.engine.settings().typing_delay && {
            let a = platform().input_ages();
            smart::typing(a.key_ms, a.mouse_up_ms, a.mouse_down)
        };
        if on == self.typing {
            return vec![];
        }
        self.typing = on;
        self.input(t, Input::Typing(on))
    }

    /// NOT-4: warn once a day about each app (or `caffeinate`) that keeps the Mac awake.
    fn keep_awake(&mut self, t: Now) {
        if !self.engine.settings().not_keep_awake {
            return;
        }
        let day = t.day().to_string();
        if self.keep_awake_seen.0 != day {
            let saved = self
                .history()
                .and_then(|h| h.kv_get("keepAwakeSeen"))
                .and_then(|j| serde_json::from_str::<(String, BTreeSet<String>)>(&j).ok());
            self.keep_awake_seen = saved.filter(|(d, _)| *d == day).unwrap_or((day, BTreeSet::new()));
        }
        let new: Vec<String> =
            smart::keep_awake_tools(&self.smart.sig).difference(&self.keep_awake_seen.1).cloned().collect();
        if new.is_empty() || !self.stage.keep_awake_warning(t, &new, self.engine.settings()) {
            return;
        }
        self.note(t, format!("keep-awake warning {new:?}"));
        self.keep_awake_seen.1.extend(new);
        if let (Some(h), Ok(json)) = (self.history(), serde_json::to_string(&self.keep_awake_seen)) {
            let _ = h.kv_set("keepAwakeSeen", &json);
        }
        let notes = self.stage.take_notes();
        for line in notes {
            self.note(t, line);
        }
    }

    fn note(&mut self, t: Now, line: String) {
        let line = format!("{} {line}", t.local.format("%H:%M:%S"));
        if self.trace {
            println!("[engine] {line}");
        }
        self.log.push_back(line);
        while self.log.len() > DEBUG_LINES {
            self.log.pop_front();
        }
    }

    fn apply(&mut self, t: Now, fx: Vec<Effect>) {
        let starting = fx.iter().any(|e| matches!(e, Effect::PresentBreak(_)));
        let mut ui = None;
        let mut back = vec![];
        for e in fx {
            match e {
                Effect::Ui(m) => ui = Some(*m),
                Effect::Record(r) => {
                    if let Some(h) = self.history()
                        && let Err(err) = r.write(h)
                    {
                        eprintln!("[history] {err}");
                    }
                    self.brief_at = None; // today's numbers changed
                    self.note(t, format!("record {r:?}"));
                }
                Effect::Persist => self.persist(t),
                // TYP-5: a lock-type break locks once its screen has faded in; the Lock screen button at once
                Effect::LockScreen if starting => {
                    self.note(t, "effect LockScreen (after the fade)".into());
                    self.stage.lock_after_fade(t);
                }
                Effect::LockScreen => {
                    self.note(t, "effect LockScreen".into());
                    platform().lock_screen();
                }
                // Toast, countdown, overlay, welcome back, sounds, keep awake, refusals: the stage.
                other => {
                    match &other {
                        Effect::UpdateBreak(_) => {} // 4 Hz, not worth a log line
                        Effect::Reject { reason, .. } => self.note(t, format!("refused: {reason}")),
                        _ => self.note(t, format!("effect {other:?}")),
                    }
                    back.extend(self.stage.effect(t, &other, self.engine.settings()));
                }
            }
        }
        self.checkpoint(t);
        if let Some(m) = ui {
            back.extend(self.stage.tick(t, &m, self.engine.settings()));
            let moment = Moment { ui: &m, holding: self.engine.holding(), busy: self.stage.on_screen() };
            let outs = self.check_ins.tick(t, moment, self.engine.settings());
            self.stage.check_ins(outs, self.engine.settings());
            self.show(t, &m);
        }
        self.feed(t, back);
    }

    /// Inputs the stage hands back (the heads-up was dismissed or is being read), plus its notes.
    fn feed(&mut self, t: Now, back: Vec<Input>) {
        for line in self.stage.take_notes() {
            self.note(t, line);
        }
        for input in back {
            let fx = self.input(t, input);
            self.apply(t, fx);
        }
    }

    fn persist(&self, t: Now) {
        if let Some(h) = self.history()
            && let Ok(json) = serde_json::to_string(&self.engine.save(t))
        {
            let _ = h.kv_set("engine", &json);
        }
    }

    /// At 04:00 (or the first tick after it): days older than *Keep history for* go (launch prunes in main.rs).
    fn new_day(&mut self, t: Now) {
        let today = sustau_core::time::day_start_ms(sustau_core::time::day_of(t.wall));
        if self.day.replace(today).is_some_and(|d| d != today)
            && let Some(h) = self.history()
            && crate::commands::prune_history(h, self.engine.settings(), "a new day") > 0
        {
            self.brief_at = None;
        }
    }

    /// Keep the crash checkpoint in step (specs/design/persistence.md): what a quit would write now, saved every minute and
    /// whenever it changes (a stretch, a break or a natural break begins or ends), with the engine's state.
    fn checkpoint(&mut self, t: Now) {
        let rows = self.engine.closing(t);
        let key: Vec<(i64, String)> = rows
            .iter()
            .map(|r| match r {
                Record::Segment { start, what, .. } => (*start, format!("{what:?}")),
                Record::Event { at, what } => (*at, format!("{what:?}")),
            })
            .collect();
        let due = t.mono - self.last_checkpoint >= CHECKPOINT_EVERY;
        if key == self.checkpointed && !due {
            return;
        }
        self.last_checkpoint = t.mono;
        self.checkpointed = key;
        if let Some(h) = self.history()
            && let Err(e) = h.checkpoint(&rows)
        {
            eprintln!("[history] checkpoint failed: {e}");
        }
        if due {
            self.persist(t);
        }
    }

    /// APP-11: the language in use, for what the runner puts into words.
    fn lang(&self) -> Lang {
        self.app.try_state::<AppState>().map_or(Lang::En, |s| s.lang())
    }

    fn status(&mut self, t: Now, m: &UiModel) -> Status {
        let lang = self.lang();
        if self.brief_at.is_none_or(|at| t.mono - at > 30_000) {
            self.brief = self.history().map(|h| h.today_brief()).unwrap_or((0, 0));
            self.brief_at = Some(t.mono);
        }
        let open_work = match self.engine.open_segment() {
            Some((s, Segment::Work | Segment::Held(_))) => {
                // only the part of the open stretch that falls on today (04:00 day)
                // (and nothing from before a Delete all)
                let day_start = sustau_core::time::day_start_ms(sustau_core::time::day_of(t.wall));
                let floor = self.history().map_or(0, |h| h.floor());
                (t.wall - s.max(day_start).max(floor)).max(0) / 1000
            }
            _ => 0,
        };
        let s = self.engine.settings();
        Status {
            phase: m.phase.to_string(),
            next: m.next_in,
            next_long: m.next_kind == sustau_core::history::BreakKind::Long,
            held: m.held.as_ref().map(|x| x.render(lang)),
            holding: m.holding.as_ref().map(|x| x.render(lang)),
            paused: match (m.phase, m.paused_for) {
                ("paused", Some(secs)) => secs,
                ("paused", None) => -1,
                _ => 0,
            },
            break_left: m.in_break.as_ref().map(|p| p.secs - p.elapsed),
            snoozes_left: m.snoozes_left,
            snooze_out: m.snooze_out.as_ref().map(|x| x.render(lang)),
            snoozed: m.snoozed,
            away_for: m.away_for,
            fresh_at: m.fresh_at,
            worked: self.brief.0 + open_work,
            breaks: self.brief.1,
            interval: i64::from(s.short_every_secs),
            break_for: i64::from(s.short_for_secs),
            long_for: i64::from(s.long_for_secs),
            own: m.own.clone(),
            ready: m.ready.clone(),
        }
    }

    fn show(&mut self, t: Now, m: &UiModel) {
        self.near_due = matches!(m.phase, "working" | "held") && m.next_in <= 2;
        let status = self.status(t, m);
        let menu_bar = self.engine.settings().menu_bar;
        let lang = self.lang();
        let title = tray::title(lang, &status, menu_bar);
        if self.last_title.as_ref() != Some(&title) {
            if self.trace {
                println!("[tray] {:?} {title}", m.phase);
            }
            tray::set_title(&self.app, &title);
            self.last_title = Some(title);
        }
        let tip = tray::tooltip(lang, &status);
        if self.last_tooltip.as_ref() != Some(&tip) {
            if self.trace {
                println!("[tray] tooltip {tip}");
            }
            tray::set_tooltip(&self.app, &tip);
            self.last_tooltip = Some(tip);
        }
        let icon = tray::Icon::of(&status, menu_bar);
        if self.last_icon != Some(icon) {
            if self.trace {
                println!("[tray] icon {icon:?}");
            }
            tray::set_icon(&self.app, icon);
            self.last_icon = Some(icon);
        }
        // DSC-3: on its own change, not the icon's: a used-up snooze or Strict changes nothing else up here
        let state = tray::MenuState::of(&status);
        if self.last_menu_state != Some(state) {
            if self.trace {
                println!("[tray] menu {state:?}");
            }
            tray::set_menu_state(&self.app, state);
            self.last_menu_state = Some(state);
        }
        let menu = tray::MenuModel::of(lang, self.engine.settings(), &status);
        if self.last_menu.as_ref() != Some(&menu) {
            tray::rebuild(&self.app, &menu, state);
            self.last_menu = Some(menu);
        }
        let value = serde_json::to_value(&status).unwrap_or(Value::Null);
        if self.last_status.as_ref() != Some(&value) {
            // Only to whoever is looking: it changes every second, and a hidden panel re-rendering its digits
            // kept a web process and the display link busy (~1.5% CPU at idle). The panel and the app window
            // are sent the status when they show (`PanelOpened`, `surfaces::present`).
            if self.stage.panel_open() {
                let _ = self.app.emit_to("panel", "status", &value);
            }
            if self.app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false)) {
                let _ = self.app.emit_to("main", "status", &value);
            }
            self.last_status = Some(value);
        }
        if let Some(st) = self.app.try_state::<AppState>() {
            *st.status() = status;
            *st.debug() = json!({
                "ui": m,
                "idleMs": platform().idle_ms(),
                "monoMs": t.mono,
                "locked": self.locked.iter().collect::<Vec<_>>(),
                "smart": { "signals": self.smart.sig, "holds": self.smart.holds(), "typing": self.typing },
                "open": self.engine.open_segment().map(|(s, what)| json!({ "since": s, "what": format!("{what:?}") })),
                "log": self.log.iter().rev().collect::<Vec<_>>(),
            });
        }
    }
}

/// App names, for the log.
fn names(apps: &[AppRef]) -> Vec<&str> {
    apps.iter().map(|a| a.name.as_str()).collect()
}
