//! The break engine: a pure state machine. Inputs (ticks, OS signals, user intents) go in with the time they
//! happened; effects (show this, record that) come out. No threads, no clocks, no I/O, so every rule can be
//! tested with a fake clock. Design: `specs/design/engine.md`.
//!
//! ```text
//! let mut engine = Engine::new(settings, now);
//! let effects = engine.reduce(now, Input::Tick { idle_ms });
//! ```
//!
//! Choices the design table leaves open, made here:
//! - **Snooze** moves a showing or due break to *N minutes from now* (heads-up, break screen); with nothing
//!   showing yet (menu, shortcut) it pushes the next break back by N minutes. Either way it is counted as
//!   active time, so the menu-bar countdown simply shows the snooze.
//! - **Skip** of a break that hasn't started (heads-up, menu) or of a running break uses up that break's
//!   slot: the session restarts and the long-break cycle moves on, but snooze counts don't reset.
//! - A **natural break** (ADB-4) is written to history once its Undo window has passed, so an undone
//!   one leaves no trace.
//! - A break started from **Paused** ends the pause.
//! - **Your break types** (TYP, specs/design/engine.md) run as *own* breaks: no skip hold, snooze or strictness; End
//!   break any time, Cancel in the first minute (as if it never started). Their effect on the rhythm (TYP-4)
//!   applies when they end. A timed one that ends while you're away stays open until your first input, so
//!   history shows one labelled break and no away time (TYP-7).
//! - **Schedules** (TYP-9): a reminder at the set time; rhythm breaks wait while one is less than 10 min
//!   away or its reminder is on screen, then come with their heads-up. Starting a scheduled type within an
//!   hour before its time counts as that day's. "Was that Lunch?" answered No (or not at all) keeps the
//!   reminder pending, so it shows next.

mod machine;
pub mod sim;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Duration, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

pub use crate::history::Record;
use crate::history::{BreakKind, Event, HoldReason, Outcome, OwnBreak, Segment};
use crate::i18n::Text;
use crate::settings::{HoldKind, Settings};
use crate::smart::AppRef;
use crate::sound::Cue;
use crate::time::{self, DAY_START_HOUR};

pub const SEC: i64 = 1000;
pub const MIN: i64 = 60 * SEC;

/// P (ADB-2): no input for this long means away; the time already counted is taken back.
pub const IDLE_AFTER: i64 = 60 * SEC;
/// SMP-6: typing (or a hovered heads-up) delays a due break by at most this.
pub const DELAY_MAX: i64 = 30 * SEC;
/// ADB-5: "You were away …" waits this long for Keep going; no answer (or Fresh start) keeps the fresh start.
pub const UNDO_FOR: i64 = 20 * SEC;
/// Ticks further apart than this don't count as active time (the app was suspended or the Mac asleep).
pub const MAX_TICK_GAP: i64 = 2 * SEC;
/// TYP-5: Cancel (records nothing) is offered this long into your own break.
pub const CANCEL_FOR: i64 = 60 * SEC;
/// TYP-9a: "Welcome back — was that Lunch?" waits this long for an answer (the Undo window, extended).
pub const ASK_FOR: i64 = 20 * SEC;
/// TYP-9: the "… is ready" toast stays this long; the panel and menu keep a row for up to [`READY_FOR`].
pub const READY_TOAST_FOR: i64 = 2 * MIN;
pub const READY_FOR: i64 = 60 * MIN;
/// TYP-9: "In 10 min".
pub const READY_LATER: i64 = 10 * MIN;
/// SCH-4: rhythm breaks due this long before a scheduled one are dropped.
pub const SCHEDULE_QUIET: i64 = 10 * MIN;
/// A scheduled type started by hand this long before its time (or any time after) counts as that day's.
pub const EARLY_START: i64 = 60 * MIN;

/// The time an input happened. `mono` is a monotonic clock that keeps counting during sleep
/// (`mach_continuous_time` on macOS) and drives every duration; `wall` (epoch ms) stamps history;
/// `local` decides work hours and which day it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    pub mono: i64,
    pub wall: i64,
    pub local: NaiveDateTime,
}

impl Now {
    /// The real wall clock, paired with the caller's monotonic reading.
    pub fn system(mono: i64) -> Now {
        let wall = time::now_ms();
        Now { mono, wall, local: time::local(wall).naive_local() }
    }

    /// The same clocks `ms` later.
    pub fn after(self, ms: i64) -> Now {
        Now { mono: self.mono + ms, wall: self.wall + ms, local: self.local + Duration::milliseconds(ms) }
    }

    /// The local day (starting 04:00) this moment belongs to.
    pub fn day(self) -> NaiveDate {
        (self.local - Duration::hours(DAY_START_HOUR.into())).date()
    }
}

/// Something that holds breaks back (Smart Pause), with the app behind it when known
/// ([`crate::smart`] works these out from the signals).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "app", rename_all = "kebab-case")]
pub enum Hold {
    Microphone(Option<AppRef>),
    Camera(Option<AppRef>),
    Video(AppRef),
    Fullscreen(AppRef),
    /// SMP-5: an app the user chose.
    App(AppRef),
}

impl Hold {
    pub fn reason(&self) -> HoldReason {
        match self {
            Hold::Microphone(_) | Hold::Camera(_) => HoldReason::Call,
            Hold::Video(_) => HoldReason::Video,
            Hold::Fullscreen(_) | Hold::App(_) => HoldReason::Fullscreen,
        }
    }

    pub fn kind(&self) -> HoldKind {
        match self {
            Hold::Microphone(_) => HoldKind::Microphone,
            Hold::Camera(_) => HoldKind::Camera,
            Hold::Video(_) => HoldKind::Video,
            Hold::Fullscreen(_) => HoldKind::Fullscreen,
            Hold::App(_) => HoldKind::App,
        }
    }

    pub fn app(&self) -> Option<&AppRef> {
        match self {
            Hold::Microphone(a) | Hold::Camera(a) => a.as_ref(),
            Hold::Video(a) | Hold::Fullscreen(a) | Hold::App(a) => Some(a),
        }
    }

    /// "Microphone in use · Zoom" (SMP-9), to be put into words (APP-11).
    pub fn label(&self) -> Text {
        let what = Text::new(match self {
            Hold::Microphone(_) => "hold.microphone",
            Hold::Camera(_) => "hold.camera",
            Hold::Video(_) => "hold.video",
            Hold::Fullscreen(_) => "hold.fullscreen",
            Hold::App(_) => "hold.app",
        });
        match self.app() {
            Some(a) => Text::new("hold.withApp").arg("what", what).arg("app", a.name.as_str()),
            None => what,
        }
    }

    /// NOT-3's title: "Breaks paused during your call".
    pub fn notice(&self) -> Text {
        Text::new(match self {
            Hold::Microphone(_) | Hold::Camera(_) => "hold.notice.call",
            Hold::Video(_) => "hold.notice.video",
            // (the heading names the app: "Full screen · Keynote"; a toast's title never wraps)
            Hold::Fullscreen(_) | Hold::App(_) => "hold.notice.app",
        })
    }

    fn enabled(&self, s: &Settings) -> bool {
        match self {
            Hold::Microphone(_) => s.smart_mic,
            Hold::Camera(_) => s.smart_camera,
            Hold::Video(_) => s.smart_video,
            Hold::Fullscreen(_) => s.smart_fullscreen,
            Hold::App(_) => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// Sent every second (more often near a break). `idle_ms`: time since the last keyboard/mouse input.
    Tick {
        idle_ms: i64,
    },
    WillSleep,
    DidWake,
    ScreenLocked,
    ScreenUnlocked,
    /// The full current set (the platform layer applies the mic on/off delays).
    HoldsChanged(BTreeSet<Hold>),
    /// SMP-6: keys pressed in the last 3 s or a mouse button held.
    Typing(bool),
    /// The heads-up is hovered or focused, so the break waits for the person.
    ToastHover(bool),
    User(Intent),
    SettingsChanged(Box<Settings>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "intent", rename_all = "kebab-case")]
pub enum Intent {
    /// Start the upcoming break now (heads-up "Start now", menu "Take a break now").
    StartNow,
    StartLong,
    /// TYP-3 "Custom…": a one-off break of this length, run like one of your break types.
    StartAdHoc {
        secs: u32,
    },
    /// TYP-2: start one of your break types.
    StartType {
        id: String,
    },
    /// TYP-5: undo your own break in its first minute; nothing is recorded.
    Cancel,
    /// TYP-9 "In 10 min" on a scheduled break's reminder (not a snooze: no limits apply).
    ReadyLater {
        id: String,
    },
    /// TYP-9 "Skip today".
    SkipToday {
        id: String,
    },
    /// TYP-9a "Yes": the absence just counted as a natural break was this break type.
    LabelAbsence {
        id: String,
    },
    /// Break in `minutes` from now (heads-up +1/+5/+15, break screen +1/+5).
    Snooze {
        minutes: u32,
    },
    Skip,
    EndEarly,
    /// BRK-6: end an overtime break.
    Done,
    Pause {
        until: PauseFor,
    },
    Resume,
    DismissToast,
    UndoNaturalBreak,
    LockScreen,
    /// NOT-3 "Take breaks anyway": the holds on now stop holding until they clear; the break comes after
    /// the heads-up.
    TakeBreaksAnyway,
    /// NOT-3 "Don't show again": the notice goes (the app adds `kind` to `smartNoticeOff`).
    SmartNoticeOff {
        kind: HoldKind,
    },
}

/// SCH-6.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PauseFor {
    Minutes(u32),
    UntilTomorrow,
    UntilResumed,
}

/// How a break ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum End {
    Completed,
    Skipped,
    Snoozed,
    /// TYP-5: your own break, cancelled in its first minute.
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Toast {
    pub kind: BreakKind,
    /// Seconds until the break.
    pub secs: i64,
    pub can_snooze: bool,
    /// Why not, when it can't ("No snoozes left today"): the toast says so in the buttons' place. `None` while it
    /// can't means there's no snoozing at all (Strict, DSC-1): the toast shows neither.
    pub snooze_out: Option<Text>,
    pub can_skip: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakModel {
    pub kind: BreakKind,
    pub secs: i64,
    /// Seconds until Skip unlocks; `None` = no skipping (Strict).
    pub skip_in: Option<i64>,
    pub can_snooze: bool,
    /// Your own break (a type, or a custom one); `None` for the rhythm's short and long breaks.
    pub own: Option<OwnView>,
}

/// What the screens show of your own break.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnView {
    /// `None` = a custom break.
    pub id: Option<String>,
    pub name: String,
    pub icon: String,
    /// Until I'm back: no countdown, the time away counts up (TYP-6).
    pub open: bool,
}

/// A scheduled break waiting to be started (TYP-9), or the one "was that …?" asks about (TYP-9a).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyView {
    pub id: String,
    pub name: String,
    pub icon: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub elapsed: i64,
    pub secs: i64,
    pub skip_in: Option<i64>,
    /// "End break" is offered (BRK-5): never on a short break, on a long one once `endLongAfter` % has
    /// passed, always on your own.
    pub can_end: bool,
    /// BRK-6: time is up and the break waits for Done.
    pub overtime: bool,
    /// TYP-5: Cancel is offered (your own break, first minute).
    pub can_cancel: bool,
}

/// One snapshot of everything the tray, panel and menus show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiModel {
    /// `working` · `held` · `away` · `paused` · `off-hours` · `break`
    pub phase: &'static str,
    /// Seconds until the next break shows (0 when it is due).
    pub next_in: i64,
    pub next_kind: BreakKind,
    /// SMP-9: why the due break is waiting.
    pub held: Option<Text>,
    /// SMP-9: what Smart Pause is holding breaks for right now, due or not ("Microphone in use · Zoom").
    pub holding: Option<Text>,
    /// Seconds of pause left; `None` when not paused or paused until resumed.
    pub paused_for: Option<i64>,
    /// `None` = unlimited (DSC-2/3); always 0 in Strict (DSC-1).
    pub snoozes_left: Option<u32>,
    /// DSC-2/3: why a snooze would be refused now ("No snoozes left today" …), so the panel can say so.
    pub snooze_out: Option<Text>,
    /// The coming break was snoozed (shown under the interval on the Breaks page).
    pub snoozed: bool,
    /// APP-2a: away this many seconds (since the last input) …
    pub away_for: Option<i64>,
    /// … and being away this long makes a fresh start (ADB-3: max(Fresh start after, 3 × short break)).
    pub fresh_at: i64,
    /// Active seconds this session.
    pub active: i64,
    pub in_break: Option<Progress>,
    /// The break running is one of yours (its name for the tray and panel).
    pub own: Option<OwnView>,
    /// TYP-9: "Lunch is ready · Start" (up to an hour after its time).
    pub ready: Option<ReadyView>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    ShowToast(Toast),
    HideToast,
    /// PRE-2: the orb / cursor countdown, `secs` before the break.
    ShowCountdown {
        secs: i64,
    },
    HideCountdown,
    PresentBreak(BreakModel),
    UpdateBreak(Progress),
    DismissBreak(End),
    /// ADB-5: "You were away 4 min — counted as a break" with Undo; with `maybe`, "Welcome back — was that
    /// Lunch?" with Yes / No instead (TYP-9a). Either way it lasts `undo_secs`.
    WelcomeBack {
        away_secs: i64,
        long: bool,
        undo_secs: i64,
        maybe: Option<ReadyView>,
    },
    /// NOT-3: Smart Pause is holding back a due break, because of this.
    SmartNotice(Hold),
    HideSmartNotice,
    /// NOT-8: "Lunch is ready when you are" · Start · In 10 min · Skip today.
    ShowReady(ReadyView),
    HideReady,
    /// SND-3: a break moment's sound; the stage plays it if the theme and that moment's switch allow.
    PlaySound(Cue),
    KeepAwake(bool),
    LockScreen,
    Record(Record),
    /// Something worth surviving a restart changed: save [`Engine::save`].
    Persist,
    /// Boxed: it's far bigger than every other effect.
    Ui(Box<UiModel>),
    Reject {
        intent: Intent,
        /// Why, to be put into words in the language in use (APP-11).
        reason: Text,
    },
}

/// What survives a quit or crash (SCH-7). Stored as JSON in `kv`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    /// Wall clock when saved (epoch ms).
    pub at: i64,
    pub active: i64,
    pub cycle: u32,
    pub day: NaiveDate,
    pub snoozes_today: u32,
    pub snoozes_session: u32,
    /// The coming break was snoozed, pushing the count back by this much (ms; files from before this have none).
    #[serde(default)]
    pub snoozed_by: Option<i64>,
    pub paused: bool,
    /// Wall clock the pause ends (epoch ms); `None` with `paused` = until resumed.
    pub paused_until: Option<i64>,
    /// TYP-9, all for `day`: scheduled types already started or skipped (or asked about) that day…
    #[serde(default)]
    pub done: Vec<String>,
    /// …types put off with "In 10 min", and when they're due (epoch ms)…
    #[serde(default)]
    pub later: Vec<(String, i64)>,
    /// …and the one waiting to be started.
    #[serde(default)]
    pub ready: Option<SavedReady>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReady {
    pub id: String,
    /// Its time (epoch ms).
    pub at: i64,
    /// The toast was shown already (a restart keeps only the panel row).
    pub shown: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    OffHours,
    /// `until`: monotonic deadline, `None` = until resumed.
    Paused {
        until: Option<i64>,
    },
    Working,
    Away {
        since: i64,
    },
    InBreak(BreakRun),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BreakRun {
    kind: BreakKind,
    started: i64,
    started_wall: i64,
    /// 0 for until I'm back.
    duration: i64,
    /// `None` = never (Strict, and your own breaks, which have End break instead).
    skip_unlocks_at: Option<i64>,
    overtime: bool,
    keep_awake: bool,
    /// One of your breaks (TYP-5): no skip hold, snooze or strictness. Details in `Engine::own`.
    own: bool,
    /// Until I'm back (TYP-6).
    open: bool,
    /// Your break: when the person went away (locked, asleep, idle ≥ P) and hasn't come back yet.
    away_since: Option<i64>,
    /// Your timed break ended while you were away: the screen is gone, the break stays open until your first
    /// input (TYP-7, back late).
    over: bool,
}

/// The rest of a running break of yours.
#[derive(Clone, Debug, PartialEq, Eq)]
struct OwnRun {
    view: OwnView,
    counts: bool,
    /// TYP-4: at least a long break's length (or until I'm back) restarts the long-break cycle.
    restarts_cycle: bool,
    /// What Cancel puts back (TYP-5).
    before: Before,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Before {
    active: i64,
    cycle: u32,
    snoozes_session: u32,
    /// The scheduled reminder this start answered, if any.
    done: Option<String>,
    ready: Option<Ready>,
}

/// What a natural break replaced, for its Undo.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Undo {
    expires: i64,
    at_wall: i64,
    active: i64,
    cycle: u32,
    snoozes_session: u32,
    snoozed_by: Option<i64>,
    /// TYP-9a: "was that …?" asks about this type; the away interval waits to be written until it's answered.
    ask: Option<Ask>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Ask {
    id: String,
    away: (i64, i64),
}

/// A scheduled type whose time has come (TYP-9).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Ready {
    id: String,
    /// Its time today (moved by "In 10 min").
    at: NaiveDateTime,
    /// The toast was shown for this time.
    shown: bool,
    /// The toast is on screen until then (monotonic).
    toast_until: Option<i64>,
}

pub struct Engine {
    s: Settings,
    phase: Phase,
    /// Active ms this session (since the last real or natural break).
    active: i64,
    /// Short breaks since the last long one.
    cycle: u32,
    holds: BTreeSet<Hold>,
    /// NOT-3 "Take breaks anyway": these stop holding until they clear.
    ignored: BTreeSet<Hold>,
    /// NOT-3 is on screen.
    notice: bool,
    /// The last time a hold was on (SMP-13: a hold keeps you present, so absence starts no earlier).
    present_at: i64,
    cooldown_until: i64,
    held_since: Option<i64>,
    typing: bool,
    hovered: bool,
    /// When a ready break started waiting for typing / a hovered heads-up.
    delayed_since: Option<i64>,
    day: NaiveDate,
    snoozes_today: u32,
    snoozes_session: u32,
    /// The coming break was snoozed: how far its snoozes moved `active` (ms, usually back), so a new interval can
    /// take them back and count from the work actually done (the Breaks page says it's snoozed).
    snoozed_by: Option<i64>,
    last_tick: Option<i64>,
    /// Last remaining time seen (`None` = held or unknown), to show the heads-up once per approach.
    prev_remaining: Option<i64>,
    toast: bool,
    countdown: bool,
    /// The history interval being written: (start wall ms, what).
    open: Option<(i64, Segment)>,
    undo: Option<Undo>,
    locked: bool,
    asleep: bool,
    /// Absence can't start before the last break ended.
    away_floor: i64,
    /// A break ended by itself at this time and nobody has touched the Mac since: the next stretch starts
    /// at the first input, not while the person may still be away from the desk.
    resting_since: Option<i64>,
    /// The break of yours that's running.
    own: Option<OwnRun>,
    /// TYP-9, today: scheduled types started, skipped or asked about…
    done: BTreeSet<String>,
    /// …put off with "In 10 min" (to this time)…
    later: BTreeMap<String, NaiveDateTime>,
    /// …and the one waiting to be started.
    ready: Option<Ready>,
}

impl BreakKind {
    fn of(long: bool) -> BreakKind {
        if long { BreakKind::Long } else { BreakKind::Short }
    }
}

impl From<End> for Option<Outcome> {
    fn from(e: End) -> Self {
        match e {
            End::Completed => Some(Outcome::Completed),
            End::Skipped => Some(Outcome::Skipped),
            End::Snoozed | End::Cancelled => None,
        }
    }
}

/// Whole seconds, rounding up (a countdown shows 1 until it reaches 0).
fn secs_up(ms: i64) -> i64 {
    (ms.max(0) + SEC - 1) / SEC
}
