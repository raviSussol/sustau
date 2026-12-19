//! The user's settings. One typed struct, serialised as camelCase JSON (the UI's keys), stored in the
//! history file's `kv` table. Missing keys take their defaults, so adding a setting never breaks old files.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    // General
    pub launch_at_login: bool,
    /// APP-12: Quit asks first, in the panel.
    pub ask_before_quit: bool,
    /// APP-14: check once a day for a new version, and offer APP-10's *Install and restart* when it can be installed.
    pub check_updates: bool,
    pub menu_bar: MenuBar,
    /// APP-11: the language sustau speaks.
    pub language: Language,
    /// APP-11: नेपाली writes numbers in Devanagari digits (०–९); off, 0–9. English always writes 0–9.
    pub devanagari_digits: bool,

    // Rhythm (SCH-1/2). Every duration is in seconds; the UI lets the user pick s / min / h.
    /// Screen time between breaks.
    pub short_every_secs: u32,
    /// How long a short break lasts.
    pub short_for_secs: u32,
    pub long_on: bool,
    /// Every n-th break is a long one.
    pub long_every: u32,
    /// How long a long break lasts.
    pub long_for_secs: u32,

    // Work hours (SCH-3)
    pub work_hours: bool,
    pub work_days: Vec<String>,
    /// The shared hours, `HH:MM`.
    pub work_start: String,
    pub work_end: String,
    /// SCH-3: every active day uses the shared hours (on), or its own (off).
    pub work_same_hours: bool,
    /// SCH-3: a day's own hours, by `Mon`…`Sun`; a day without uses the shared ones. Kept while the same hours apply.
    pub work_by_day: BTreeMap<String, DayHours>,

    // Before a break (PRE)
    pub heads_up: bool,
    /// Seconds before the break that the heads-up toast appears.
    pub heads_up_lead: u32,
    pub toast_pos: ToastPos,
    pub final_style: FinalStyle,
    /// PRE-2: how many seconds the orb or cursor countdown shows (3, 5 or 10).
    pub final_secs: u32,

    // Pop-ups (NOT)
    pub not_welcome: bool,
    /// ADB-3: away at least this long (and at least 3 short breaks) counts as a natural break.
    pub fresh_after_secs: u32,
    pub not_smart: bool,
    pub not_keep_awake: bool,
    pub not_snooze_limit: bool,
    pub not_overtime: bool,

    // Break screen (BRK)
    pub background: Background,
    pub lock_button: bool,
    /// BRK-13: the battery beside the clock on the break screen.
    pub show_battery: bool,
    pub keep_awake: KeepAwake,
    /// SND-1: the sound theme; `None` = no sounds at all.
    pub sound: Sound,
    /// SND-4: break sounds (the last seconds, the start, the end).
    pub volume: u32,
    /// SND-4: alerts and nudges (heads-up, your break is ready, welcome back, time's up).
    pub alert_volume: u32,
    /// SND-3: one switch per moment.
    pub sound_heads_up: bool,
    pub sound_countdown: bool,
    pub sound_start: bool,
    pub sound_end: bool,
    pub sound_ready: bool,
    pub sound_welcome: bool,
    pub sound_overtime: bool,
    /// SND-7: the clock's ticking, its own volume and a switch per place it ticks.
    pub tick_volume: u32,
    pub tick_heads_up: bool,
    pub tick_countdown: bool,
    pub tick_break: bool,
    pub tick_panel: bool,
    /// SND-8: your own sound themes (a file per moment, the rest from a built-in theme) …
    pub sound_themes: Vec<SoundTheme>,
    /// … and the one in use; `None` = the built-in theme `sound`. One that's gone counts as `None`.
    pub my_theme: Option<String>,
    /// CHK-1: check-ins, small wordless nudges between breaks: all of them on or off … (Each check-in key also
    /// loads from the name it had for a few hours on 2026-12-05, `wellness` / `reminders` / `reminder…`.)
    #[serde(alias = "wellness")]
    pub check_ins_on: bool,
    /// … Blink and Posture (built in) and up to [`MAX_OWN_CHECK_INS`] of your own, in order (CHK-2) …
    #[serde(alias = "reminders")]
    pub check_ins: Vec<CheckIn>,
    /// … where they appear and what they do to the screen (CHK-5) …
    #[serde(alias = "reminderPos")]
    pub check_in_pos: CheckInPos,
    #[serde(alias = "reminderDim")]
    pub check_in_dim: bool,
    #[serde(alias = "reminderRipple")]
    pub check_in_ripple: bool,
    /// … and how they look: the chautari in a glass orb, or its skeleton alone (assembles, acts, flies apart) …
    pub check_in_look: CheckInLook,
    /// … invisible in screen recordings and shares (CHK-5) …
    #[serde(alias = "reminderHidden")]
    pub check_in_hidden: bool,
    /// … their sounds' volume (CHK-6) …
    #[serde(alias = "reminderVolume")]
    pub check_in_volume: u32,
    /// … and when they come (CHK-3): counts start over after each break; they keep counting while Smart Pause
    /// holds breaks (meetings, videos); ones due within a minute of each other come together.
    #[serde(alias = "reminderRestart")]
    pub check_in_restart: bool,
    #[serde(alias = "reminderInSmartPause")]
    pub check_in_smart_pause: bool,
    #[serde(alias = "reminderCombine")]
    pub check_in_combine: bool,
    /// `None` = the built-in messages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages_short: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages_long: Option<Vec<String>>,
    /// BRK-6: when the time is up, wait for **Done** (counting overtime) instead of ending by itself.
    pub wait_for_done: bool,

    // Smart Pause (SMP)
    pub smart_mic: bool,
    pub smart_camera: bool,
    pub smart_video: bool,
    pub smart_fullscreen: bool,
    pub typing_delay: bool,
    /// SMP-8: seconds after which a held break shows anyway (0 = never).
    pub max_hold_secs: u32,
    /// SMP-7: after the last hold clears, the break waits this long (it doubles as the heads-up).
    pub smart_cooldown_secs: u32,
    /// SMP-3: a video holds only in the app in front, or in any app.
    pub smart_video_mode: VideoMode,
    /// SMP-1: apps (bundle IDs) whose microphone use never holds a break.
    pub smart_mic_exclude: Vec<String>,
    /// SMP-3: apps (bundle IDs) whose video never holds a break.
    pub smart_video_exclude: Vec<String>,
    /// SMP-1: a virtual input device (BlackHole, Loopback, a meeting app's own) running doesn't count.
    pub smart_ignore_virtual: bool,
    /// SMP-5: apps that hold breaks, each with when.
    pub smart_apps: Vec<ChosenApp>,
    /// NOT-3: kinds of hold whose notice you turned off (*Don't show again*).
    pub smart_notice_off: Vec<HoldKind>,

    // Discipline (DSC)
    pub strictness: Strictness,
    /// Seconds before Skip unlocks (Balanced), 0–10.
    pub skip_hold: u32,
    pub snooze_per_day: u32,
    pub snooze_per_session: u32,
    pub esc_esc: EscEsc,
    /// BRK-5, DSC-6: a long break can be ended once this share (%) has passed; 0 = never. 50 or 80.
    pub end_long_after: u32,

    // Your break types (TYP)
    pub break_types: Vec<BreakType>,

    /// APP-7: the global shortcuts you changed, action → keys (`crate::shortcut`; `""` = removed). The fixed
    /// actions have defaults (`shortcut::DEFAULTS`); [`Settings::shortcuts_in_use`] is what's in effect.
    pub shortcuts: BTreeMap<String, String>,

    // Data & privacy (HIS-6)
    /// How long history is kept; older days are deleted at launch, at each new day and when this is shortened.
    pub keep_history: KeepHistory,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            launch_at_login: true,
            ask_before_quit: true,
            check_updates: true,
            menu_bar: MenuBar::IconTime,
            language: Language::System,
            devanagari_digits: true,
            short_every_secs: 20 * 60,
            short_for_secs: 20,
            long_on: true,
            long_every: 3,
            long_for_secs: 5 * 60,
            work_hours: false,
            work_days: ["Mon", "Tue", "Wed", "Thu", "Fri"].map(String::from).to_vec(),
            work_start: "09:00".into(),
            work_end: "18:00".into(),
            work_same_hours: true,
            work_by_day: BTreeMap::new(),
            heads_up: true,
            heads_up_lead: 60,
            toast_pos: ToastPos::Center,
            final_style: FinalStyle::Orb,
            final_secs: 3,
            not_welcome: true,
            fresh_after_secs: 180,
            not_smart: true,
            not_keep_awake: true,
            not_snooze_limit: true,
            not_overtime: false,
            background: Background::Frosted,
            lock_button: true,
            show_battery: true,
            keep_awake: KeepAwake::Long,
            sound: Sound::Chime,
            volume: 60,
            alert_volume: 60,
            sound_heads_up: true,
            sound_countdown: true,
            sound_start: true,
            sound_end: true,
            sound_ready: true,
            sound_welcome: true,
            sound_overtime: true,
            tick_volume: 35,
            tick_heads_up: true,
            tick_countdown: true,
            // ticking all through a break, or whenever the panel is open, is a lot: on where you choose
            tick_break: false,
            tick_panel: false,
            sound_themes: vec![],
            my_theme: None,
            check_ins_on: true,
            check_ins: CheckIn::starting_set(),
            check_in_pos: CheckInPos::TopCenter,
            check_in_dim: false,
            check_in_ripple: false,
            check_in_look: CheckInLook::Glass,
            check_in_hidden: true,
            check_in_volume: 50,
            check_in_restart: true,
            check_in_smart_pause: false,
            check_in_combine: true,
            messages_short: None,
            messages_long: None,
            wait_for_done: false,
            smart_mic: true,
            // SMP-2: off (the spec's default; files from before M4 had `true` stored without a camera signal)
            smart_camera: false,
            smart_video: true,
            smart_fullscreen: true,
            typing_delay: true,
            max_hold_secs: 0,
            smart_cooldown_secs: 60,
            smart_video_mode: VideoMode::Frontmost,
            smart_mic_exclude: vec![],
            smart_video_exclude: vec![],
            smart_ignore_virtual: true,
            smart_apps: vec![],
            smart_notice_off: vec![],
            strictness: Strictness::Balanced,
            skip_hold: 5,
            snooze_per_day: 6,
            snooze_per_session: 2,
            esc_esc: EscEsc::Skip,
            end_long_after: 80,
            break_types: BreakType::starting_set(),
            shortcuts: BTreeMap::new(),
            keep_history: KeepHistory::Forever,
        }
    }
}

/// SMP-3: which video holds a break.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VideoMode {
    /// Only video in the app in front.
    #[default]
    Frontmost,
    /// Video in any app.
    Any,
}

/// SMP-5: an app you chose, and when it holds breaks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChosenApp {
    /// Bundle ID.
    pub id: String,
    /// Its name when chosen (shown until the app itself is seen).
    pub name: String,
    pub mode: AppMode,
}

/// SMP-5: when a chosen app holds breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppMode {
    /// While it's open.
    Running,
    /// While it's the app in front.
    Frontmost,
    /// While it's in front and full screen.
    Fullscreen,
}

/// The kinds of Smart Pause hold (NOT-3: *Don't show again* is per kind).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HoldKind {
    Microphone,
    Camera,
    Video,
    Fullscreen,
    App,
}

/// A named break you start yourself or get reminded of at a set time (TYP-1). Durations in seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BreakType {
    /// Stable slug ("lunch"), kept when renamed; history stores it with a snapshot of the name.
    pub id: String,
    pub name: String,
    /// One of [`ICONS`].
    pub icon: String,
    /// `None` = until I'm back (TYP-6).
    pub secs: Option<u32>,
    pub on_start: OnStart,
    /// Keep the Mac awake while the break screen shows (not with [`OnStart::Lock`]).
    pub keep_awake: bool,
    /// Adds to breaks taken in Activity; otherwise it shows as away time (TYP-8).
    pub counts_as_break: bool,
    /// `None` = the built-in messages for this type (`specs/product/break-screen.md`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<Vec<String>>,
    /// TYP-9: remind at this time on these days.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schedule: Option<Schedule>,
    /// Off = hidden from the menus and never reminded.
    pub on: bool,
}

/// SCH-3: one day's own work hours, `HH:MM`, set as a whole. The end can be after midnight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayHours {
    pub start: String,
    pub end: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    /// "12:30" (24 h, local time).
    pub at: String,
    /// "Mon" … "Sun".
    pub days: Vec<String>,
}

/// What happens when the break starts (TYP-1, TYP-5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OnStart {
    /// Show the break screen.
    Screen,
    /// Show the break screen, then lock the Mac once it has faded in.
    Lock,
}

impl Default for BreakType {
    fn default() -> Self {
        BreakType {
            id: String::new(),
            name: String::new(),
            icon: "cup".into(),
            secs: Some(10 * MIN),
            on_start: OnStart::Screen,
            keep_awake: false,
            counts_as_break: true,
            messages: None,
            schedule: None,
            on: true,
        }
    }
}

impl BreakType {
    /// TYP-1a: Lunch, Walk, Coffee, Stepping out. None is scheduled (decided 2026-12-04).
    pub fn starting_set() -> Vec<BreakType> {
        let t = |id: &str, name: &str, icon: &str, secs: Option<u32>, on_start, counts| BreakType {
            id: id.into(),
            name: name.into(),
            icon: icon.into(),
            secs,
            on_start,
            counts_as_break: counts,
            ..BreakType::default()
        };
        vec![
            t("lunch", "Lunch", "fork", Some(45 * MIN), OnStart::Lock, true),
            t("walk", "Walk", "walk", Some(15 * MIN), OnStart::Screen, true),
            t("coffee", "Coffee", "cup", Some(10 * MIN), OnStart::Screen, true),
            t("stepping-out", "Stepping out", "door", None, OnStart::Lock, false),
        ]
    }

    /// Whether the break screen should keep the Mac awake.
    pub fn wants_keep_awake(&self) -> bool {
        self.keep_awake && self.on_start == OnStart::Screen
    }
}

/// A check-in (CHK-1/2): Blink and Posture come built in (they can be changed and turned off, not
/// deleted); the rest are your own. Durations in seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CheckIn {
    /// "blink", "posture", or a slug of your own ("check-in-1").
    pub id: String,
    pub kind: CheckInKind,
    pub name: String,
    /// The line under the name; `None` = the built-in one for its kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// One of [`CHECK_IN_ICONS`] (your own check-ins; Blink and Posture draw their own chautari).
    pub icon: String,
    /// It comes after this much screen time.
    pub every_secs: u32,
    /// It stays this long on screen …
    pub show_secs: u32,
    /// … unless it waits for you to tick it off (CHK-4).
    pub held: bool,
    pub sound: bool,
    pub on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckInKind {
    Blink,
    Posture,
    Custom,
}

/// CHK-5: how a check-in looks. `Skeleton`: no glass, the haloed chautari builds itself, acts the check-in out,
/// and comes apart as it goes, its canopy spinning away last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckInLook {
    #[default]
    Glass,
    Skeleton,
}

/// CHK-5: where a check-in appears (on the screen with the pointer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckInPos {
    TopCenter,
    Center,
    TopRight,
    BottomRight,
}

impl Default for CheckIn {
    fn default() -> Self {
        CheckIn {
            id: String::new(),
            kind: CheckInKind::Custom,
            name: String::new(),
            message: None,
            icon: "drop".into(),
            every_secs: 45 * MIN,
            show_secs: 4,
            held: false,
            sound: true,
            on: true,
        }
    }
}

impl CheckIn {
    /// CHK-1: Blink every 20 min and Posture every 30 min, 4 s on screen each (the act takes about 2 s).
    pub fn starting_set() -> Vec<CheckIn> {
        let r = |id: &str, kind, name: &str, icon: &str, every| CheckIn {
            id: id.into(),
            kind,
            name: name.into(),
            icon: icon.into(),
            every_secs: every,
            show_secs: 4,
            ..CheckIn::default()
        };
        vec![
            r("blink", CheckInKind::Blink, "Blink", "eye", 20 * MIN),
            r("posture", CheckInKind::Posture, "Sit up tall", "leaf", 30 * MIN),
        ]
    }

    /// The line under the name.
    pub fn message(&self) -> String {
        match (&self.message, self.kind) {
            (Some(m), _) if !m.trim().is_empty() => m.clone(),
            (_, CheckInKind::Blink) => "Close your eyes slowly, twice".into(),
            (_, CheckInKind::Posture) => "Shoulders back, chin level".into(),
            (_, CheckInKind::Custom) => String::new(),
        }
    }
}

/// SND-8: a sound theme of yours: a name, your files for the moments you chose, and the built-in theme that
/// plays the rest (`none`: they're silent).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundTheme {
    /// A slug of its own ("theme-1").
    pub id: String,
    pub name: String,
    pub base: Sound,
    /// By moment, [`SOUND_SLOTS`].
    #[serde(default)]
    pub sounds: BTreeMap<String, CustomSound>,
}

/// At most this many sound themes of your own.
pub const MAX_SOUND_THEMES: usize = 10;

/// SND-8: a sound file of your own for one moment. sustau copies the file into its data folder (as `file`,
/// named by its content) and measures it once, so it can be played at the theme's level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomSound {
    /// `<16 hex>.<ext>`, in the data folder's `sounds/`.
    pub file: String,
    /// The name it had when you chose it (shown on the Sounds page).
    pub name: String,
    /// Its length.
    pub ms: u32,
    /// Its loudness: the loudest 400 ms, as RMS in dBFS …
    pub loud_db: f64,
    /// … and its peak, dBFS.
    pub peak_db: f64,
    /// Played at the theme's level for its moment (on), or as the file is (off).
    #[serde(default = "yes")]
    pub matched: bool,
}

fn yes() -> bool {
    true
}

/// SND-8: the moments a theme of yours can give a file (`nudge`: every check-in of your own).
/// `start-long` falls back to `start`, and `fresh` / `keep-going` to `welcome`, when they have none.
pub const SOUND_SLOTS: &[&str] = &[
    "heads-up",
    "step",
    "start",
    "start-long",
    "end",
    "ready",
    "welcome",
    "fresh",
    "keep-going",
    "times-up",
    "blink",
    "posture",
    "nudge",
    "ticked",
];
/// SND-8: what a sound of your own can be: a file macOS can play, up to 10 s and 5 MB.
pub const SOUND_EXTS: &[&str] = &["wav", "aif", "aiff", "caf", "mp3", "m4a", "aac"];
pub const MAX_SOUND_MS: u32 = 10_000;
pub const MAX_SOUND_BYTES: u64 = 5 * 1024 * 1024;

/// The icons your own check-ins can have (drawn in `src/design/icons.tsx`).
pub const CHECK_IN_ICONS: &[&str] = &["drop", "eye", "walk", "leaf", "sun", "cup", "book", "bell", "moon"];
/// At most this many check-ins of your own, and this long a message.
pub const MAX_OWN_CHECK_INS: usize = 5;
pub const MAX_MESSAGE: usize = 80;

/// The icons a break type can have (drawn in `src/design/icons.tsx`).
pub const ICONS: &[&str] = &["cup", "fork", "walk", "door", "moon", "book", "leaf", "sun"];
pub const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
/// At most this many break types, and this long a name.
pub const MAX_TYPES: usize = 20;
pub const MAX_NAME: usize = 40;

/// APP-11: *Language*.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    /// नेपाली when Nepali is first in macOS's preferred languages, English otherwise.
    System,
    En,
    Ne,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MenuBar {
    IconTime,
    Icon,
    Time,
}

/// HIS-6: *Keep history for*.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeepHistory {
    ThreeMonths,
    Year,
    Forever,
}

impl KeepHistory {
    /// The first day kept when it is `today` (a calendar 3 months or a year back); `None` = every day.
    pub fn keep_from(self, today: chrono::NaiveDate) -> Option<chrono::NaiveDate> {
        let months = match self {
            KeepHistory::ThreeMonths => 3,
            KeepHistory::Year => 12,
            KeepHistory::Forever => return None,
        };
        today.checked_sub_months(chrono::Months::new(months))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToastPos {
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FinalStyle {
    Orb,
    Cursor,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Background {
    Frosted,
    Wallpaper,
    Dusk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeepAwake {
    Never,
    Long,
    Always,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sound {
    None,
    Chime,
    Bowl,
    Kalimba,
    /// Bold: a bright glass bell with a crisp strike.
    Glass,
    /// Bold: a synth pluck with air that rises into a break and falls away after it.
    Pulse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Strictness {
    Relaxed,
    Balanced,
    Strict,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EscEsc {
    Skip,
    Snooze,
    Nothing,
}

impl Settings {
    /// Parse stored JSON; unknown keys are ignored and missing ones take defaults.
    /// A file that doesn't parse at all falls back to defaults rather than blocking launch.
    pub fn from_json(text: &str) -> Settings {
        let Ok(mut v) = serde_json::from_str::<Value>(text) else { return Settings::default() };
        if let Some(map) = v.as_object_mut() {
            // Files from before every duration was in seconds: `shortEvery: 20` meant minutes.
            for (old, new, scale) in RENAMED {
                if let Some(n) = map.remove(*old).and_then(|n| n.as_u64())
                    && !map.contains_key(*new)
                {
                    map.insert(new.to_string(), Value::from(n * scale));
                }
            }
            // SND-8: files from before sound themes of your own had one set of your sounds, `customSounds`, on top
            // of the chosen theme: it becomes your first theme, in use, filled in by that theme. A check-in's
            // own sound becomes the one for all your check-ins (the first, if there were several).
            if let Some(Value::Object(old)) = map.remove("customSounds")
                && !old.is_empty()
                && !map.contains_key("soundThemes")
            {
                let mut sounds = serde_json::Map::new();
                for (slot, c) in old {
                    let slot = if slot.starts_with("check-in:") { "nudge".to_string() } else { slot };
                    sounds.entry(slot).or_insert(c);
                }
                let base = map.get("sound").cloned().unwrap_or_else(|| Value::from("chime"));
                let theme =
                    serde_json::json!({ "id": "my-sounds", "name": "My sounds", "base": base, "sounds": sounds });
                map.insert("soundThemes".into(), Value::Array(vec![theme]));
                map.insert("myTheme".into(), Value::from("my-sounds"));
            }
            // SMP-2: files from before M4 (no `smartVideoMode`) stored the camera on, though it held nothing then:
            // it starts off, as the spec has it.
            if !map.contains_key("smartVideoMode") {
                map.remove("smartCamera");
            }
            // APP-11: a file from before languages keeps English (only new settings follow macOS), and so does one
            // naming a language sustau doesn't have.
            if !matches!(map.get("language").and_then(Value::as_str), Some("system" | "en" | "ne")) {
                map.insert("language".into(), Value::from("en"));
            }
            // SCH-3: a day's hours that don't read as a start and an end (a hand-edited file) are dropped, so the day
            // uses the shared ones and the rest of the file still loads
            if let Some(Value::Object(days)) = map.get_mut("workByDay") {
                days.retain(|_, h| {
                    h.get("start").is_some_and(Value::is_string) && h.get("end").is_some_and(Value::is_string)
                });
            }
            // Files from before the countdown had a length: the cursor countdown ran 5 s, the orb 3 s.
            if !map.contains_key("finalSecs") && map.get("finalStyle").and_then(Value::as_str) == Some("cursor") {
                map.insert("finalSecs".into(), Value::from(5));
            }
        }
        let mut s: Settings = serde_json::from_value(v).unwrap_or_default();
        s.drop_lost_shortcuts();
        s.shortcuts.retain(|_, keys| keys.is_empty() || crate::shortcut::parse(keys).is_ok());
        if crate::shortcut::validate(&s.shortcuts, &s.type_ids()).is_err() {
            s.shortcuts.clear(); // back to the defaults (only a hand-edited file gets here)
        }
        s
    }

    /// SCH-3: a day's work hours (`Mon`…`Sun`), start and end: its own with *Same hours every day* off and some of
    /// its own set, else the shared ones.
    pub fn hours_on(&self, day: &str) -> (&str, &str) {
        match self.work_by_day.get(day) {
            Some(h) if !self.work_same_hours => (&h.start, &h.end),
            _ => (&self.work_start, &self.work_end),
        }
    }

    /// APP-7: the shortcuts in effect, action → keys: the defaults with your changes.
    pub fn shortcuts_in_use(&self) -> BTreeMap<String, String> {
        crate::shortcut::in_use(&self.shortcuts)
    }

    pub fn type_ids(&self) -> Vec<&str> {
        self.break_types.iter().map(|t| t.id.as_str()).collect()
    }

    /// APP-7: a shortcut for a break type that's gone goes too.
    fn drop_lost_shortcuts(&mut self) {
        let ids: Vec<String> = self.break_types.iter().map(|t| t.id.clone()).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        self.shortcuts.retain(|action, _| crate::shortcut::is_action(action, &ids));
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("settings serialise")
    }

    /// Change one setting by its UI key. Rejects unknown keys and values of the wrong type or range,
    /// leaving the settings untouched.
    pub fn set(&mut self, key: &str, value: Value) -> Result<(), String> {
        let mut obj = serde_json::to_value(&*self).map_err(|e| e.to_string())?;
        let map = obj.as_object_mut().expect("settings are an object");
        let known = map.contains_key(key) || matches!(key, "messagesShort" | "messagesLong");
        if !known {
            return Err(format!("unknown setting `{key}`"));
        }
        // SCH-3: a day's hours are set as a whole: a start and an end, nothing else
        if key == "workByDay"
            && let Some(days) = value.as_object()
            && let Some((day, _)) = days.iter().find(|(_, h)| {
                h.as_object().is_none_or(|h| h.len() != 2 || !h.contains_key("start") || !h.contains_key("end"))
            })
        {
            return Err(format!("`workByDay` {day}: a day's hours are a start and an end"));
        }
        map.insert(key.to_string(), value);
        let mut next: Settings = serde_json::from_value(obj).map_err(|e| format!("bad value for `{key}`: {e}"))?;
        if key != "shortcuts" {
            next.drop_lost_shortcuts(); // a break type deleted takes its shortcut with it
        }
        next.validate()?;
        *self = next;
        Ok(())
    }

    /// Only guard rails, not opinions: the rhythm is the user's to choose (SCH-1/2). The limits are the
    /// ones [`LIMITS`] gives the UI.
    fn validate(&self) -> Result<(), String> {
        let range = |name: &str, v: u32| {
            let (lo, hi) = limits(name);
            if (lo..=hi).contains(&v) { Ok(()) } else { Err(format!("`{name}` must be {lo}–{hi}, got {v}")) }
        };
        range("shortEverySecs", self.short_every_secs)?;
        range("shortForSecs", self.short_for_secs)?;
        range("longEvery", self.long_every)?;
        range("longForSecs", self.long_for_secs)?;
        range("skipHold", self.skip_hold)?;
        range("volume", self.volume)?;
        range("alertVolume", self.alert_volume)?;
        range("tickVolume", self.tick_volume)?;
        range("checkInVolume", self.check_in_volume)?;
        range("freshAfterSecs", self.fresh_after_secs)?;
        range("headsUpLead", self.heads_up_lead)?;
        range("maxHoldSecs", self.max_hold_secs)?;
        range("smartCooldownSecs", self.smart_cooldown_secs)?;
        range("snoozePerDay", self.snooze_per_day)?;
        range("snoozePerSession", self.snooze_per_session)?;
        for (name, v) in [("workStart", &self.work_start), ("workEnd", &self.work_end)] {
            parse_hm(v).ok_or_else(|| format!("`{name}` must be HH:MM, got {v:?}"))?;
        }
        // SCH-3: a day's own hours are under its name, each time HH:MM
        for (day, h) in &self.work_by_day {
            if !DAYS.contains(&day.as_str()) {
                return Err(format!("`workByDay`: {day:?} isn't a day (Mon…Sun)"));
            }
            for v in [&h.start, &h.end] {
                parse_hm(v).ok_or_else(|| format!("`workByDay` {day}: the time must be HH:MM, got {v:?}"))?;
            }
        }
        if ![3, 5, 10].contains(&self.final_secs) {
            return Err(format!("`finalSecs` must be 3, 5 or 10, got {}", self.final_secs));
        }
        if ![0, 50, 80].contains(&self.end_long_after) {
            return Err(format!("`endLongAfter` must be 50, 80 or 0 (never), got {}", self.end_long_after));
        }
        self.validate_types()?;
        crate::shortcut::validate(&self.shortcuts, &self.type_ids()).map_err(|e| e.to_string())?;
        self.validate_check_ins()?;
        self.validate_smart()?;
        self.validate_sounds()
    }

    /// SMP-1/3/5: app lists hold bundle IDs, each once.
    fn validate_smart(&self) -> Result<(), String> {
        for (name, ids) in
            [("smartMicExclude", &self.smart_mic_exclude), ("smartVideoExclude", &self.smart_video_exclude)]
        {
            if ids.iter().any(|id| id.trim().is_empty()) {
                return Err(format!("`{name}` has an empty app"));
            }
            if ids.iter().collect::<std::collections::BTreeSet<_>>().len() != ids.len() {
                return Err(format!("`{name}` lists an app twice"));
            }
        }
        let ids: std::collections::BTreeSet<&str> = self.smart_apps.iter().map(|a| a.id.as_str()).collect();
        if self.smart_apps.iter().any(|a| a.id.trim().is_empty()) {
            return Err("`smartApps` has an app without an ID".into());
        }
        if ids.len() != self.smart_apps.len() {
            return Err("`smartApps` lists an app twice".into());
        }
        Ok(())
    }

    /// SND-8: the theme of yours in use, if one is.
    pub fn own_theme(&self) -> Option<&SoundTheme> {
        self.my_theme.as_deref().and_then(|id| self.sound_themes.iter().find(|t| t.id == id))
    }

    /// The built-in theme that plays the synthesised sounds: the one chosen, or the one filling your theme's gaps.
    pub fn base_sound(&self) -> Sound {
        self.own_theme().map_or(self.sound, |t| t.base)
    }

    /// How long before a break the heads-up shows (PRE-1): the setting, but at most half the interval, so a
    /// short interval isn't all heads-up (60 s breaks with a 60 s heads-up would show it the whole time).
    pub fn heads_up_secs(&self) -> u32 {
        self.heads_up_lead.min(self.short_every_secs / 2)
    }

    /// Sounds are on: a theme of yours is in use, or a built-in one other than None (SND-1).
    pub fn sounds_on(&self) -> bool {
        self.own_theme().is_some() || self.sound != Sound::None
    }

    fn validate_sounds(&self) -> Result<(), String> {
        let themes = &self.sound_themes;
        if themes.len() > MAX_SOUND_THEMES {
            return Err(format!("at most {MAX_SOUND_THEMES} sound themes of your own"));
        }
        for (i, t) in themes.iter().enumerate() {
            let slug = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            if t.id.is_empty() || t.id.len() > MAX_NAME || !t.id.chars().all(slug) {
                return Err(format!("sound theme id {:?} must be a short slug (a-z, 0-9, -)", t.id));
            }
            if themes[..i].iter().any(|o| o.id == t.id) {
                return Err(format!("two sound themes have the id {:?}", t.id));
            }
            let name = t.name.trim();
            if name.is_empty() || name.chars().count() > MAX_NAME {
                return Err(format!("a sound theme needs a name of up to {MAX_NAME} characters"));
            }
            for (slot, c) in &t.sounds {
                Self::validate_sound(slot, c)?;
            }
        }
        Ok(())
    }

    fn validate_sound(slot: &str, c: &CustomSound) -> Result<(), String> {
        {
            if !SOUND_SLOTS.contains(&slot) {
                return Err(format!("no moment called {slot:?} can have a sound"));
            }
            let (stem, ext) = c.file.split_once('.').unwrap_or_default();
            if stem.len() != 16 || !stem.chars().all(|c| c.is_ascii_hexdigit()) || !SOUND_EXTS.contains(&ext) {
                return Err(format!("the sound file for {slot:?} isn't one of sustau's ({:?})", c.file));
            }
            if c.name.trim().is_empty() || c.name.chars().count() > 120 {
                return Err(format!("the sound for {slot:?} needs a name of up to 120 characters"));
            }
            if !(1..=MAX_SOUND_MS).contains(&c.ms) {
                return Err(format!("the sound for {slot:?} must be up to {} s", MAX_SOUND_MS / 1000));
            }
            if !c.loud_db.is_finite() || !c.peak_db.is_finite() {
                return Err(format!("the sound for {slot:?} has no loudness"));
            }
        }
        Ok(())
    }

    fn validate_check_ins(&self) -> Result<(), String> {
        let list = &self.check_ins;
        let own = list.iter().filter(|r| r.kind == CheckInKind::Custom).count();
        if own > MAX_OWN_CHECK_INS {
            return Err(format!("at most {MAX_OWN_CHECK_INS} check-ins of your own"));
        }
        let (every_lo, every_hi) = limits("checkInEverySecs");
        let (show_lo, show_hi) = limits("checkInShowSecs");
        for (i, r) in list.iter().enumerate() {
            let slug = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            if r.id.is_empty() || r.id.len() > MAX_NAME || !r.id.chars().all(slug) {
                return Err(format!("check-in id {:?} must be a short slug (a-z, 0-9, -)", r.id));
            }
            if list[..i].iter().any(|o| o.id == r.id) {
                return Err(format!("two check-ins have the id {:?}", r.id));
            }
            if r.kind != CheckInKind::Custom && list[..i].iter().any(|o| o.kind == r.kind) {
                return Err(format!("only one {:?} check-in", r.kind));
            }
            let name = r.name.trim();
            if name.is_empty() || name.chars().count() > MAX_NAME {
                return Err(format!("check-in names are 1–{MAX_NAME} characters, got {:?}", r.name));
            }
            if r.message.as_ref().is_some_and(|m| m.chars().count() > MAX_MESSAGE) {
                return Err(format!("{name}: the message is at most {MAX_MESSAGE} characters"));
            }
            if !CHECK_IN_ICONS.contains(&r.icon.as_str()) {
                return Err(format!("unknown icon {:?} for {name}", r.icon));
            }
            if !(every_lo..=every_hi).contains(&r.every_secs) {
                return Err(format!("{name} must come every {every_lo}–{every_hi} s, got {}", r.every_secs));
            }
            if !(show_lo..=show_hi).contains(&r.show_secs) {
                return Err(format!("{name} must stay {show_lo}–{show_hi} s, got {}", r.show_secs));
            }
        }
        Ok(())
    }

    /// The check-in with this id, if it exists.
    pub fn check_in(&self, id: &str) -> Option<&CheckIn> {
        self.check_ins.iter().find(|r| r.id == id)
    }

    fn validate_types(&self) -> Result<(), String> {
        let types = &self.break_types;
        if types.len() > MAX_TYPES {
            return Err(format!("at most {MAX_TYPES} break types"));
        }
        let (lo, hi) = limits("breakTypeSecs");
        for (i, t) in types.iter().enumerate() {
            let slug = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            if t.id.is_empty() || t.id.len() > MAX_NAME || !t.id.chars().all(slug) {
                return Err(format!("break type id {:?} must be a short slug (a-z, 0-9, -)", t.id));
            }
            if types[..i].iter().any(|o| o.id == t.id) {
                return Err(format!("two break types have the id {:?}", t.id));
            }
            let name = t.name.trim();
            if name.is_empty() || name.chars().count() > MAX_NAME {
                return Err(format!("break type names are 1–{MAX_NAME} characters, got {:?}", t.name));
            }
            if !ICONS.contains(&t.icon.as_str()) {
                return Err(format!("unknown icon {:?} for {name}", t.icon));
            }
            if let Some(secs) = t.secs
                && !(lo..=hi).contains(&secs)
            {
                return Err(format!("{name} must last {lo}–{hi} s, got {secs}"));
            }
            if let Some(sc) = &t.schedule {
                parse_hm(&sc.at).ok_or_else(|| format!("{name}: the time must be HH:MM, got {:?}", sc.at))?;
                if let Some(d) = sc.days.iter().find(|d| !DAYS.contains(&d.as_str())) {
                    return Err(format!("{name}: unknown day {d:?}"));
                }
            }
        }
        Ok(())
    }

    /// The break type with this id, if it exists and is on.
    pub fn break_type(&self, id: &str) -> Option<&BreakType> {
        self.break_types.iter().find(|t| t.id == id && t.on)
    }
}

/// Keys renamed when the rhythm moved to seconds: (old key, new key, factor to seconds).
const RENAMED: &[(&str, &str, u64)] = &[
    ("shortEvery", "shortEverySecs", 60),
    ("shortFor", "shortForSecs", 1),
    ("longFor", "longForSecs", 60),
    ("maxHold", "maxHoldSecs", 60),
];

const MIN: u32 = 60;
const HOUR: u32 = 3600;

/// The allowed range of each number setting, as (min, max). Wide on purpose: a floor that keeps the app
/// working (a break needs a moment to show; an interval needs room for the heads-up) and a ceiling
/// against typos: nothing repeats less than once a day, a short break stays short (1 h at most) and no
/// break covers the screen for more than 4 h.
/// Served to the UI by `get_limits`, so the controls and this check never disagree.
pub const LIMITS: &[(&str, u32, u32)] = &[
    ("shortEverySecs", MIN, 24 * HOUR),
    ("shortForSecs", 5, HOUR),
    ("longForSecs", 5, 4 * HOUR),
    ("longEvery", 2, 100),
    ("maxHoldSecs", 0, 24 * HOUR),
    // SMP-7: the wait after the last hold clears, 0–5 min
    ("smartCooldownSecs", 0, 5 * MIN),
    ("headsUpLead", 5, HOUR),
    ("skipHold", 0, 10),
    ("volume", 0, 100),
    ("alertVolume", 0, 100),
    ("tickVolume", 0, 100),
    ("checkInVolume", 0, 100),
    // CHK-2: a check-in comes every 1 min–4 h of screen time and stays 3–60 s
    ("checkInEverySecs", MIN, 4 * HOUR),
    ("checkInShowSecs", 3, 60),
    // ADB-3: how long away counts as a fresh start (2 min–1 h)
    ("freshAfterSecs", 2 * MIN, HOUR),
    ("snoozePerDay", 0, 100),
    ("snoozePerSession", 0, 100),
    // a break type's length (TYP-1) and a custom break (TYP-3): 1 min–4 h
    ("breakTypeSecs", MIN, 4 * HOUR),
];

pub fn limits(key: &str) -> (u32, u32) {
    LIMITS.iter().find(|(k, ..)| *k == key).map_or((0, u32::MAX), |&(_, lo, hi)| (lo, hi))
}

/// "09:30" → 09:30.
pub fn parse_hm(v: &str) -> Option<chrono::NaiveTime> {
    chrono::NaiveTime::parse_from_str(v, "%H:%M").ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Proves DSC-1 AC2; SCH-1 AC3.
    #[test]
    fn defaults_match_the_spec() {
        let s = Settings::default();
        assert_eq!((s.short_every_secs, s.short_for_secs, s.long_every, s.long_for_secs), (1200, 20, 3, 300));
        assert_eq!((s.strictness, s.skip_hold), (Strictness::Balanced, 5));
        assert_eq!((s.toast_pos, s.final_style, s.heads_up_lead), (ToastPos::Center, FinalStyle::Orb, 60));
    }

    /// Proves APP-11 AC2 (the settings' side: new settings follow macOS, files from before keep English).
    #[test]
    fn new_settings_follow_macos_and_older_files_keep_english() {
        assert_eq!(Settings::default().language, Language::System);
        assert!(Settings::default().devanagari_digits);
        assert_eq!(Settings::from_json(r#"{"shortEverySecs":1500}"#).language, Language::En, "from before languages");
        assert_eq!(Settings::from_json(r#"{"language":"fr"}"#).language, Language::En, "one sustau doesn't have");
        let mut s = Settings::default();
        s.set("language", json!("ne")).unwrap();
        s.set("devanagariDigits", json!(false)).unwrap();
        let back = Settings::from_json(&s.to_json());
        assert_eq!((back.language, back.devanagari_digits), (Language::Ne, false));
        assert!(s.set("language", json!("fr")).is_err());
    }

    /// Proves APP-12 AC4.
    #[test]
    fn quitting_asks_first_unless_turned_off() {
        assert!(Settings::default().ask_before_quit);
        assert!(Settings::from_json(r#"{"shortEverySecs":1500}"#).ask_before_quit, "older files ask too");
        let mut s = Settings::default();
        s.set("askBeforeQuit", json!(false)).unwrap();
        assert!(!Settings::from_json(&s.to_json()).ask_before_quit);
        assert!(s.set("askBeforeQuit", json!("no")).is_err());
    }

    /// Proves BRK-13 AC2.
    #[test]
    fn show_battery_is_on_by_default_and_in_old_files() {
        assert!(Settings::default().show_battery);
        assert!(
            Settings::from_json(r#"{"shortEverySecs":1500,"lockButton":false}"#).show_battery,
            "older files show it"
        );
        let mut s = Settings::default();
        s.set("showBattery", json!(false)).unwrap();
        assert!(!Settings::from_json(&s.to_json()).show_battery);
        assert!(s.set("showBattery", json!("no")).is_err());
    }

    /// Proves APP-5 AC1.
    #[test]
    fn json_uses_ui_keys_and_tolerates_old_files() {
        let v: Value = serde_json::from_str(&Settings::default().to_json()).unwrap();
        assert_eq!(v["shortEverySecs"], 1200);
        assert_eq!(v["toastPos"], "center");
        assert_eq!(v["menuBar"], "icon-time");
        // an older file with only some keys, plus one we no longer know
        let s = Settings::from_json(r#"{"shortEverySecs":1500,"retired":true}"#);
        assert_eq!(s.short_every_secs, 1500);
        assert_eq!(s.short_for_secs, 20);
        assert_eq!(Settings::from_json("not json"), Settings::default());
    }

    /// Proves APP-5 AC2.
    #[test]
    fn files_from_before_seconds_are_converted() {
        let s = Settings::from_json(r#"{"shortEvery":25,"shortFor":30,"longFor":10,"maxHold":15}"#);
        assert_eq!((s.short_every_secs, s.short_for_secs, s.long_for_secs, s.max_hold_secs), (1500, 30, 600, 900));
        let v: Value = serde_json::from_str(&s.to_json()).unwrap();
        assert!(v.get("shortEvery").is_none());
        // a new key wins over an old one left behind
        assert_eq!(Settings::from_json(r#"{"shortEvery":25,"shortEverySecs":90}"#).short_every_secs, 90);
    }

    /// Proves DSC-1 AC3; SCH-1 AC2.
    #[test]
    fn set_validates() {
        let mut s = Settings::default();
        s.set("shortEverySecs", json!(90)).unwrap();
        assert_eq!(s.short_every_secs, 90);
        s.set("shortForSecs", json!(3600)).unwrap();
        assert!(s.set("shortForSecs", json!(3601)).is_err(), "a short break stays under an hour");
        s.set("longForSecs", json!(2 * 3600)).unwrap();
        assert!(s.set("shortEverySecs", json!(30)).is_err(), "under a minute");
        assert!(s.set("longForSecs", json!(5 * 3600)).is_err(), "over 4 h");
        s.set("finalStyle", json!("cursor")).unwrap();
        assert_eq!(s.final_style, FinalStyle::Cursor);
        s.set("messagesShort", json!(["Look far away"])).unwrap();
        assert_eq!(s.messages_short.as_deref(), Some(&["Look far away".to_string()][..]));
        assert!(s.set("skipHold", json!(11)).is_err());
        assert!(s.set("finalStyle", json!("fireworks")).is_err());
        assert!(s.set("nope", json!(1)).is_err());
        assert!(s.set("workEnd", json!("25:00")).is_err());
        s.set("workEnd", json!("02:30")).unwrap();
        assert_eq!(s.skip_hold, 5, "a rejected change leaves settings untouched");
    }

    /// Proves SCH-3 AC3.
    #[test]
    fn same_hours_every_day_is_on_by_default_and_in_old_files() {
        let d = Settings::default();
        assert!(d.work_same_hours && d.work_by_day.is_empty());
        let old = Settings::from_json(r#"{"workHours":true,"workStart":"08:00","workEnd":"16:00"}"#);
        assert!(old.work_same_hours, "a file from before hours per day keeps the same hours every day");
        assert!(old.work_by_day.is_empty());
        assert_eq!((old.work_start.as_str(), old.work_end.as_str()), ("08:00", "16:00"));
        assert_eq!(old.hours_on("Sat"), ("08:00", "16:00"));

        // with it on, every day uses the shared hours, whatever its own say
        let mut s = Settings::default();
        s.set("workByDay", json!({"Sat": {"start": "10:00", "end": "13:00"}})).unwrap();
        assert_eq!(s.hours_on("Sat"), ("09:00", "18:00"));
        s.set("workSameHours", json!(false)).unwrap();
        assert_eq!(s.hours_on("Sat"), ("10:00", "13:00"));
        assert!(s.set("workSameHours", json!("no")).is_err());
    }

    /// Proves SCH-3 AC4.
    #[test]
    fn a_day_without_its_own_hours_uses_the_shared_ones() {
        let mut s = Settings::default();
        s.set("workSameHours", json!(false)).unwrap();
        s.set(
            "workByDay",
            json!({"Sat": {"start": "10:00", "end": "13:00"}, "Fri": {"start": "22:00", "end": "02:00"}}),
        )
        .unwrap();
        assert_eq!(s.hours_on("Mon"), ("09:00", "18:00"), "no hours of its own");
        assert_eq!(s.hours_on("Fri"), ("22:00", "02:00"));
        s.set("workStart", json!("08:30")).unwrap();
        assert_eq!(s.hours_on("Mon"), ("08:30", "18:00"), "follows the shared hours");
        assert_eq!(s.hours_on("Sat"), ("10:00", "13:00"), "keeps its own");

        // a day's hours are HH:MM, set as a whole, under a day's name
        let before = s.clone();
        for bad in [
            json!({"Sat": {"start": "25:00", "end": "13:00"}}),
            json!({"Sat": {"start": "10:00", "end": "1pm"}}),
            json!({"Sat": {"start": "10:00"}}),
            json!({"Sat": {"start": "10:00", "end": "13:00", "lunch": "12:00"}}),
            json!({"Saturday": {"start": "10:00", "end": "13:00"}}),
            json!({"Sat": "10:00–13:00"}),
        ] {
            assert!(s.set("workByDay", bad.clone()).is_err(), "{bad}");
        }
        assert_eq!(s, before, "refused changes leave the settings as they were");

        // a hand-edited file still loads: a day that doesn't read is dropped, an unknown key in a day is ignored
        let file = r#"{"shortEverySecs":600,"workSameHours":false,"workByDay":{
            "Sat":{"start":"10:00","end":"13:00","lunch":"12:00"},"Sun":{"start":"10:00"},"Mon":"all day"}}"#;
        let f = Settings::from_json(file);
        assert_eq!((f.short_every_secs, f.work_same_hours), (600, false));
        assert_eq!(f.work_by_day.keys().collect::<Vec<_>>(), ["Sat"]);
        assert_eq!((f.hours_on("Sat"), f.hours_on("Sun")), (("10:00", "13:00"), ("09:00", "18:00")));

        // kept while Same hours every day is on, and in the file
        s.set("workSameHours", json!(true)).unwrap();
        let back = Settings::from_json(&s.to_json());
        assert_eq!(back, s);
        assert_eq!(back.work_by_day["Sat"], DayHours { start: "10:00".into(), end: "13:00".into() });
        let v: Value = serde_json::from_str(&s.to_json()).unwrap();
        assert_eq!(v["workByDay"]["Fri"], json!({"start": "22:00", "end": "02:00"}));
    }

    /// Proves TYP-1a AC1.
    #[test]
    fn break_types_start_with_the_spec_set() {
        let s = Settings::default();
        let names: Vec<_> =
            s.break_types.iter().map(|t| (t.id.as_str(), t.secs, t.on_start, t.counts_as_break)).collect();
        assert_eq!(
            names,
            [
                ("lunch", Some(2700), OnStart::Lock, true),
                ("walk", Some(900), OnStart::Screen, true),
                ("coffee", Some(600), OnStart::Screen, true),
                ("stepping-out", None, OnStart::Lock, false),
            ]
        );
        assert!(s.break_types.iter().all(|t| t.schedule.is_none() && t.on), "nothing scheduled at first");
        assert_eq!(s.end_long_after, 80);
        let v: Value = serde_json::from_str(&s.to_json()).unwrap();
        assert_eq!(v["breakTypes"][3]["secs"], Value::Null, "until I'm back is an explicit null");
        assert_eq!(v["breakTypes"][0]["onStart"], "lock");
        assert_eq!(v["endLongAfter"], 80);
    }

    /// Proves TYP-1 AC2.
    #[test]
    fn files_from_before_break_types_load_unchanged() {
        // a settings file as M3 wrote it: no breakTypes, no endLongAfter
        let old = r#"{"launchAtLogin":true,"shortEverySecs":1500,"shortForSecs":30,"longOn":true,"longEvery":4,
            "longForSecs":600,"strictness":"strict","skipHold":7,"waitForDone":true,"maxHoldSecs":0}"#;
        let s = Settings::from_json(old);
        assert_eq!((s.short_every_secs, s.long_every, s.strictness, s.skip_hold), (1500, 4, Strictness::Strict, 7));
        assert_eq!(s.break_types, BreakType::starting_set());
        assert_eq!(s.end_long_after, 80);
        // a type saved with only some keys takes defaults for the rest
        let s = Settings::from_json(r#"{"breakTypes":[{"id":"nap","name":"Nap","icon":"moon","secs":1200}]}"#);
        assert_eq!(s.break_types.len(), 1);
        assert_eq!((s.break_types[0].on_start, s.break_types[0].on), (OnStart::Screen, true));
    }

    /// Proves TYP-1 AC1.
    #[test]
    fn break_types_are_validated() {
        let mut s = Settings::default();
        let mut types = serde_json::to_value(&s.break_types).unwrap();
        types[0]["schedule"] = json!({ "at": "12:30", "days": ["Mon", "Fri"] });
        types[1]["secs"] = json!(7200);
        s.set("breakTypes", types.clone()).unwrap();
        assert_eq!(s.break_types[0].schedule.as_ref().unwrap().at, "12:30");
        assert_eq!(s.break_types[1].secs, Some(7200));

        let bad = |f: &dyn Fn(&mut Value)| {
            let mut t = types.clone();
            f(&mut t);
            Settings::default().set("breakTypes", t).is_err()
        };
        assert!(bad(&|t| t[1]["secs"] = json!(30)), "under a minute");
        assert!(bad(&|t| t[1]["secs"] = json!(5 * 3600)), "over 4 h");
        assert!(bad(&|t| t[1]["id"] = json!("lunch")), "duplicate id");
        assert!(bad(&|t| t[1]["id"] = json!("Big Walk")), "not a slug");
        assert!(bad(&|t| t[1]["name"] = json!("  ")), "empty name");
        assert!(bad(&|t| t[1]["icon"] = json!("rocket")), "unknown icon");
        assert!(bad(&|t| t[0]["schedule"]["at"] = json!("12.30")), "bad time");
        assert!(bad(&|t| t[0]["schedule"]["days"] = json!(["Funday"])), "bad day");
        assert!(bad(&|t| t[0]["onStart"] = json!("explode")), "bad start");
        assert!(!bad(&|t| t[2]["secs"] = Value::Null), "until I'm back is fine");

        let mut s = Settings::default();
        s.set("endLongAfter", json!(50)).unwrap();
        s.set("endLongAfter", json!(0)).unwrap();
        assert!(s.set("endLongAfter", json!(60)).is_err());
        assert_eq!(s.end_long_after, 0);
        assert_eq!(limits("breakTypeSecs"), (60, 4 * 3600));
        assert!(s.break_type("lunch").is_some());
        s.break_types[0].on = false;
        assert!(s.break_type("lunch").is_none(), "a type that's off can't be started");
    }

    /// Proves SND-1 AC3.
    #[test]
    fn files_from_before_sounds_load_unchanged() {
        // a settings file as M3a wrote it: one volume, no per-moment switches, no freshAfterSecs
        let old = r#"{"sound":"bowl","volume":35,"notWelcome":false,"shortForSecs":20,"endLongAfter":50}"#;
        let s = Settings::from_json(old);
        assert_eq!(
            (s.sound, s.volume, s.not_welcome, s.short_for_secs, s.end_long_after),
            (Sound::Bowl, 35, false, 20, 50)
        );
        assert_eq!((s.alert_volume, s.fresh_after_secs), (60, 180));
        assert!(s.sound_heads_up && s.sound_countdown && s.sound_start && s.sound_end);
        assert!(s.sound_ready && s.sound_welcome && s.sound_overtime);
        assert_eq!(s.tick_volume, 35);
        assert!(s.tick_heads_up && s.tick_countdown && !s.tick_break && !s.tick_panel, "ticks before a break only");
        let v: Value = serde_json::from_str(&s.to_json()).unwrap();
        assert_eq!((v["alertVolume"].clone(), v["soundHeadsUp"].clone()), (json!(60), json!(true)));
        assert_eq!(v["freshAfterSecs"], 180);

        let mut s = Settings::default();
        s.set("sound", json!("kalimba")).unwrap();
        s.set("alertVolume", json!(0)).unwrap();
        s.set("freshAfterSecs", json!(600)).unwrap();
        assert!(s.set("alertVolume", json!(101)).is_err());
        s.set("tickVolume", json!(10)).unwrap();
        s.set("tickPanel", json!(true)).unwrap();
        assert!(s.set("tickVolume", json!(101)).is_err());
        assert_eq!((s.tick_volume, s.tick_panel), (10, true));
        assert!(s.set("freshAfterSecs", json!(60)).is_err(), "under 2 min");
        assert!(s.set("freshAfterSecs", json!(7200)).is_err(), "over 1 h");
        assert_eq!((s.sound, s.alert_volume, s.fresh_after_secs), (Sound::Kalimba, 0, 600));
        s.set("sound", json!("pulse")).unwrap();
        s.set("sound", json!("glass")).unwrap();
    }

    /// Proves CHK-1 AC2.
    #[test]
    fn files_from_before_check_ins_load_with_blink_and_posture() {
        let s = Settings::from_json(r#"{"sound":"bowl","volume":35}"#);
        assert!(s.check_ins_on && s.check_in_restart && s.check_in_combine && s.check_in_hidden);
        assert!(!s.check_in_dim && !s.check_in_ripple && !s.check_in_smart_pause);
        assert_eq!((s.check_in_pos, s.check_in_volume), (CheckInPos::TopCenter, 50));
        assert_eq!(s.check_in_look, CheckInLook::Glass, "the glass orb until you choose the skeleton");
        let mut k = s.clone();
        k.set("checkInLook", json!("skeleton")).unwrap();
        assert_eq!(Settings::from_json(&k.to_json()).check_in_look, CheckInLook::Skeleton);
        let ids: Vec<_> = s.check_ins.iter().map(|r| (r.id.as_str(), r.every_secs, r.show_secs)).collect();
        assert_eq!(ids, [("blink", 20 * 60, 4), ("posture", 30 * 60, 4)]);
        assert_eq!(s.check_in("blink").unwrap().message(), "Close your eyes slowly, twice");
        let v: Value = serde_json::from_str(&s.to_json()).unwrap();
        assert_eq!(
            (v["checkInPos"].clone(), v["checkIns"][1]["kind"].clone()),
            (json!("top-center"), json!("posture"))
        );
    }

    /// Proves CHK-1 AC3.
    #[test]
    fn files_with_the_old_wellness_keys_still_load() {
        let s = Settings::from_json(
            r#"{"wellness":false,"reminderPos":"center","reminderVolume":20,"reminderInSmartPause":true,
                "reminders":[{"id":"blink","kind":"blink","name":"Blink","icon":"eye","everySecs":600,"showSecs":6}]}"#,
        );
        assert!(!s.check_ins_on && s.check_in_smart_pause);
        assert_eq!((s.check_in_pos, s.check_in_volume), (CheckInPos::Center, 20));
        assert_eq!(s.check_ins.iter().map(|c| (c.id.as_str(), c.every_secs)).collect::<Vec<_>>(), [("blink", 600)]);
        let v = serde_json::to_value(&s).unwrap();
        assert!(v.get("checkInsOn").is_some() && v.get("wellness").is_none(), "saved under the new names");
    }

    /// Proves CHK-2 AC1.
    #[test]
    fn check_ins_have_guard_rails() {
        let mut s = Settings::default();
        let water = json!({"id": "water", "kind": "custom", "name": "Drink some water", "message": "A few sips",
                           "icon": "drop", "everySecs": 2700, "showSecs": 8, "held": true, "sound": true, "on": true});
        let mut list = serde_json::to_value(&s.check_ins).unwrap();
        list.as_array_mut().unwrap().push(water.clone());
        s.set("checkIns", list.clone()).unwrap();
        assert_eq!(s.check_in("water").map(|r| (r.held, r.message())), Some((true, "A few sips".to_string())));
        let bad = |patch: Value| {
            let mut l = list.clone();
            let w = l.as_array_mut().unwrap().last_mut().unwrap().as_object_mut().unwrap();
            for (k, v) in patch.as_object().unwrap() {
                w.insert(k.clone(), v.clone());
            }
            Settings::default().set("checkIns", l).is_err()
        };
        assert!(bad(json!({"everySecs": 30})), "under a minute");
        assert!(bad(json!({"showSecs": 120})), "over a minute on screen");
        assert!(bad(json!({"icon": "rocket"})));
        assert!(bad(json!({"name": " "})));
        assert!(bad(json!({"id": "blink"})), "ids are unique");
        assert!(bad(json!({"kind": "blink", "id": "blink-2"})), "one Blink");
        assert!(bad(json!({"message": "x".repeat(81)})));
        let six: Vec<Value> = (1..=6)
            .map(|i| {
                let mut w = water.clone();
                w["id"] = json!(format!("r-{i}"));
                w
            })
            .collect();
        assert!(Settings::default().set("checkIns", json!(six)).is_err(), "five of your own at most");
        assert!(s.set("checkInVolume", json!(101)).is_err());
        s.set("checkInPos", json!("bottom-right")).unwrap();
        assert_eq!(s.check_in_pos, CheckInPos::BottomRight);
    }

    /// Proves SND-8 AC1.
    #[test]
    fn your_sound_themes_have_guard_rails() {
        let s = Settings::from_json(r#"{"volume":40}"#);
        assert!(s.sound_themes.is_empty() && s.own_theme().is_none(), "old files have none");
        let one =
            json!({"file": "0123456789abcdef.mp3", "name": "bowl.mp3", "ms": 1800, "loudDb": -12.5, "peakDb": -1.0});
        let theme = |sounds: Value| json!([{"id": "rain", "name": "Rain", "base": "bowl", "sounds": sounds}]);
        let mut s = Settings::default();
        s.set("soundThemes", theme(json!({"start": one, "nudge": one}))).unwrap();
        assert!(s.own_theme().is_none(), "added, not yet in use");
        s.set("myTheme", json!("rain")).unwrap();
        let t = s.own_theme().unwrap();
        assert!(t.sounds["start"].matched, "matched unless you say otherwise");
        assert_eq!((s.base_sound(), s.sounds_on()), (Sound::Bowl, true));
        let back = Settings::from_json(&serde_json::to_string(&s).unwrap());
        assert_eq!(back.sound_themes, s.sound_themes);
        // a theme of yours is on even when the built-in choice is None; one that's gone counts as not chosen
        s.sound = Sound::None;
        assert!(s.sounds_on());
        s.set("soundThemes", json!([])).unwrap();
        assert!(!s.sounds_on() && s.base_sound() == Sound::None);

        let bad = |slot: &str, patch: Value| {
            let mut c = one.clone();
            for (k, v) in patch.as_object().unwrap() {
                c[k] = v.clone();
            }
            Settings::default().set("soundThemes", theme(json!({ slot: c }))).is_err()
        };
        assert!(!bad("heads-up", json!({})));
        assert!(bad("lunch", json!({})), "only moments with a sound");
        assert!(bad("check-in:water", json!({})), "your check-ins share one");
        assert!(bad("end", json!({"file": "../../etc/passwd"})), "only files in sustau's folder");
        assert!(bad("end", json!({"file": "0123456789abcdef.exe"})));
        assert!(bad("end", json!({"ms": 10_001})), "up to 10 s");
        assert!(bad("end", json!({"ms": 0})));
        assert!(bad("end", json!({"name": ""})));
        let themes = |list: Value| Settings::default().set("soundThemes", list).is_err();
        let t = |id: &str, name: &str| json!({"id": id, "name": name, "base": "chime"});
        assert!(themes(json!([t("rain", "Rain"), t("rain", "Sea")])), "ids are unique");
        assert!(themes(json!([t("Rain!", "Rain")])));
        assert!(themes(json!([t("rain", " ")])));
        assert!(themes(json!((0..11).map(|i| t(&format!("t-{i}"), "T")).collect::<Vec<_>>())), "ten at most");
        assert!(!themes(json!([{"id": "quiet", "name": "Quiet", "base": "none"}])), "silent gaps, no files yet");
    }

    /// Proves SND-8 AC2.
    #[test]
    fn your_own_sounds_from_before_themes_become_your_first_theme() {
        let one = r#"{"file":"0123456789abcdef.mp3","name":"bowl.mp3","ms":1800,"loudDb":-12.5,"peakDb":-1.0}"#;
        let old = format!(r#"{{"sound":"kalimba","customSounds":{{"start":{one},"check-in:water":{one}}}}}"#);
        let s = Settings::from_json(&old);
        let t = s.own_theme().expect("in use, so what you hear doesn't change");
        assert_eq!((t.id.as_str(), t.name.as_str(), t.base), ("my-sounds", "My sounds", Sound::Kalimba));
        assert_eq!(t.sounds.keys().collect::<Vec<_>>(), ["nudge", "start"]);
        assert_eq!(s.sound, Sound::Kalimba, "the built-in choice stays for when you switch back");
        assert!(Settings::from_json(r#"{"customSounds":{}}"#).sound_themes.is_empty(), "none set: nothing made");
    }

    /// Proves PRE-2 AC2.
    #[test]
    fn the_countdown_length_keeps_what_old_files_did() {
        assert_eq!(Settings::from_json(r#"{"finalStyle":"orb"}"#).final_secs, 3);
        assert_eq!(Settings::from_json(r#"{"finalStyle":"cursor"}"#).final_secs, 5, "the cursor ran 5 s");
        assert_eq!(Settings::from_json(r#"{"finalStyle":"cursor","finalSecs":10}"#).final_secs, 10);
        assert_eq!(Settings::from_json("{}").final_secs, 3);
        let mut s = Settings::default();
        s.set("finalSecs", json!(10)).unwrap();
        assert!(s.set("finalSecs", json!(4)).is_err());
        assert_eq!(s.final_secs, 10);
    }

    /// Proves HIS-6 AC3.
    #[test]
    fn history_is_kept_forever_unless_you_say_otherwise() {
        use chrono::NaiveDate;
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
        assert_eq!(Settings::default().keep_history, KeepHistory::Forever);
        // files from before the setting keep everything
        let old = r#"{"launchAtLogin":true,"shortEverySecs":1500,"strictness":"strict"}"#;
        assert_eq!(Settings::from_json(old).keep_history, KeepHistory::Forever);
        assert_eq!(Settings::from_json(old).short_every_secs, 1500);
        let mut s = Settings::default();
        s.set("keepHistory", json!("three-months")).unwrap();
        assert_eq!(Settings::from_json(&s.to_json()).keep_history, KeepHistory::ThreeMonths);
        assert!(s.set("keepHistory", json!("two-weeks")).is_err());
        assert_eq!(s.keep_history, KeepHistory::ThreeMonths, "a bad value changes nothing");
        // calendar months back, clamped to the month's end
        assert_eq!(KeepHistory::ThreeMonths.keep_from(d(2026, 12, 6)), Some(d(2026, 9, 6)));
        assert_eq!(KeepHistory::ThreeMonths.keep_from(d(2026, 5, 31)), Some(d(2026, 2, 28)));
        assert_eq!(KeepHistory::Year.keep_from(d(2028, 2, 29)), Some(d(2027, 2, 28)));
        assert_eq!(KeepHistory::Forever.keep_from(d(2026, 12, 6)), None);
    }

    /// Proves APP-7 AC5; TYP-2 AC2.
    #[test]
    fn shortcuts_have_defaults_and_follow_your_break_types() {
        let keys = |s: &Settings| s.shortcuts_in_use().into_iter().map(|(a, k)| format!("{a} {k}")).collect::<Vec<_>>();
        let mut s = Settings::default();
        assert_eq!(
            keys(&s),
            ["break ctrl+alt+KeyB", "panel ctrl+alt+KeyM", "pause ctrl+alt+KeyP", "snooze5 ctrl+alt+KeyS"],
            "APP-7: the four fixed actions have defaults, your break types none"
        );
        // old files: the ones from before shortcuts, and the ones saved while they had no defaults (`{}`)
        assert_eq!(keys(&Settings::from_json(r#"{"shortEverySecs":1500}"#)), keys(&s));
        assert_eq!(keys(&Settings::from_json(r#"{"shortcuts":{}}"#)), keys(&s));
        // change one, remove one, add one for Lunch; saved and loaded as they are
        s.set("shortcuts", json!({"break": "cmd+shift+KeyB", "panel": "", "type:lunch": "ctrl+alt+KeyL"})).unwrap();
        let back = Settings::from_json(&s.to_json());
        assert_eq!(back.shortcuts, s.shortcuts);
        assert_eq!(
            keys(&back),
            ["break cmd+shift+KeyB", "pause ctrl+alt+KeyP", "snooze5 ctrl+alt+KeyS", "type:lunch ctrl+alt+KeyL"],
            "a removed default stays removed"
        );
        assert!(s.set("shortcuts", json!({"break": "KeyB"})).is_err(), "no bare letters");
        assert!(s.set("shortcuts", json!({"type:lunch": "ctrl+alt+KeyP"})).is_err(), "⌃⌥P is pause's");
        assert!(s.set("shortcuts", json!({"type:nope": "ctrl+KeyN"})).is_err());
        assert_eq!(s.shortcuts.len(), 3, "a refused change leaves them as they were");
        // deleting Lunch takes its shortcut; the others stay
        let types: Vec<Value> = serde_json::to_value(&s.break_types)
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["id"] != "lunch")
            .cloned()
            .collect();
        s.set("breakTypes", Value::Array(types)).unwrap();
        assert_eq!(s.shortcuts.keys().collect::<Vec<_>>(), ["break", "panel"]);
        // a hand-edited file with a broken one keeps the rest
        let f = Settings::from_json(r#"{"shortcuts":{"break":"cmd+KeyB","pause":"KeyP","type:gone":"ctrl+KeyG"}}"#);
        assert_eq!(f.shortcuts.keys().collect::<Vec<_>>(), ["break"]);
    }

    /// Proves SMP-2 AC2.
    #[test]
    fn smart_pause_settings_load_from_old_files_and_round_trip() {
        let d = Settings::default();
        assert_eq!(
            (d.smart_cooldown_secs, d.smart_video_mode, d.smart_ignore_virtual),
            (60, VideoMode::Frontmost, true)
        );
        assert!(!d.smart_camera, "SMP-2: the camera is off by default");
        assert!(d.smart_mic_exclude.is_empty() && d.smart_video_exclude.is_empty() && d.smart_apps.is_empty());
        assert!(d.smart_notice_off.is_empty());

        // a file from before M4: the new fields take their defaults; the camera, stored on, starts off once
        let old = Settings::from_json(r#"{"smartMic":false,"smartCamera":true,"maxHoldSecs":600}"#);
        assert_eq!((old.smart_mic, old.smart_camera, old.max_hold_secs), (false, false, 600));
        assert_eq!((old.smart_cooldown_secs, old.smart_ignore_virtual), (60, true));
        // saved after M4, the camera is the user's choice
        let mut s = Settings::default();
        s.set("smartCamera", json!(true)).unwrap();
        assert!(Settings::from_json(&s.to_json()).smart_camera);

        s.set("smartVideoMode", json!("any")).unwrap();
        s.set("smartMicExclude", json!(["com.apple.SpeechRecognitionCore"])).unwrap();
        s.set("smartVideoExclude", json!(["com.apple.Safari"])).unwrap();
        s.set("smartApps", json!([{"id": "com.apple.Keynote", "name": "Keynote", "mode": "fullscreen"}])).unwrap();
        s.set("smartNoticeOff", json!(["microphone", "video"])).unwrap();
        s.set("smartCooldownSecs", json!(120)).unwrap();
        s.set("smartIgnoreVirtual", json!(false)).unwrap();
        let back = Settings::from_json(&s.to_json());
        assert_eq!(back, s);
        assert_eq!(back.smart_apps[0].mode, AppMode::Fullscreen);
        assert_eq!(back.smart_notice_off, [HoldKind::Microphone, HoldKind::Video]);
    }

    /// Proves SMP-5 AC2.
    #[test]
    fn smart_pause_settings_are_checked() {
        let mut s = Settings::default();
        assert!(s.set("smartCooldownSecs", json!(301)).is_err(), "0–5 min");
        assert!(s.set("smartVideoMode", json!("sometimes")).is_err());
        assert!(s.set("smartNoticeOff", json!(["calendar"])).is_err());
        assert!(s.set("smartMicExclude", json!(["a", "a"])).is_err());
        assert!(s.set("smartVideoExclude", json!([""])).is_err());
        let app = json!({"id": "com.apple.Keynote", "name": "Keynote", "mode": "running"});
        assert!(s.set("smartApps", json!([app.clone(), app])).is_err());
        assert!(s.set("smartApps", json!([{"id": "", "name": "?", "mode": "running"}])).is_err());
        assert!(s.set("smartApps", json!([{"id": "x", "name": "X", "mode": "when-i-say"}])).is_err());
        assert_eq!(s, Settings::default(), "refused changes leave the settings as they were");
    }
}
