//! Shared app state: settings, history, the way into the engine thread, and the latest status it published.

use std::sync::{Mutex, MutexGuard, OnceLock};

use serde_json::Value;
use sustau_core::history::Problem;
use sustau_core::i18n::Lang;
use sustau_core::{History, Settings};
use sustau_platform::DisplayOptions;
use tauri::{AppHandle, Emitter};

use crate::runner::{EngineHandle, Status};

/// The app handle, for the native-event callback (a plain `fn`).
pub static APP: OnceLock<AppHandle> = OnceLock::new();

pub struct AppState {
    /// `None` if the history file couldn't be opened; the app still runs, it just doesn't remember.
    pub history: Option<History>,
    /// HIS-9: what was wrong with the history file at launch (told once in a toast, and on Data & privacy).
    pub problem: Option<Problem>,
    pub settings: Mutex<Settings>,
    pub engine: EngineHandle,
    /// The last status the engine published (for a panel that opens between updates).
    status: Mutex<Status>,
    /// Live engine and signal state for the debug page (APP-8).
    debug: Mutex<Value>,
    /// The Smart Pause signals as the Smart Pause page shows them (the last `smart` event).
    smart: Mutex<Value>,
    /// The break on screen, `{view, progress}` or null: overlays made mid-break ask for it when they load.
    break_now: Mutex<Value>,
    /// ACC-3/4/5: the display options, as the native layer last reported them.
    display: Mutex<DisplayOptions>,
    /// APP-14: what About says (`get_update`), and the newer version a check found (*What's new* opens it).
    update: Mutex<(Value, Option<String>)>,
    /// APP-11: the language in use, as resolved here (specs/design/languages.md).
    language: Mutex<Lang>,
}

/// APP-11: the language the settings ask for: *Language*, and for *Follow macOS* the first of macOS's preferred
/// languages as it was at launch. `SUSTAU_LANG` (`en`, `ne`, `qps`) overrides it in debug builds and `SUSTAU_FAST`
/// hand tests (specs/design/languages.md#checks).
pub fn language_for(s: &Settings) -> Lang {
    static PREFERRED: OnceLock<Option<String>> = OnceLock::new();
    let testing = cfg!(debug_assertions) || crate::runner::fast();
    match std::env::var("SUSTAU_LANG").ok().as_deref().and_then(Lang::parse) {
        Some(Lang::Ne(_)) if testing => Lang::ne(s.devanagari_digits),
        Some(l) if testing => l,
        _ => {
            let preferred = PREFERRED.get_or_init(|| sustau_platform::platform().preferred_language());
            sustau_core::i18n::resolve(s.language, s.devanagari_digits, preferred.as_deref())
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl AppState {
    pub fn new(
        history: Option<History>,
        problem: Option<Problem>,
        settings: Settings,
        engine: EngineHandle,
    ) -> AppState {
        AppState {
            history,
            problem,
            language: Mutex::new(language_for(&settings)),
            settings: Mutex::new(settings),
            engine,
            status: Mutex::new(Status::default()),
            debug: Mutex::new(Value::Null),
            smart: Mutex::new(Value::Null),
            break_now: Mutex::new(Value::Null),
            display: Mutex::new(DisplayOptions::default()),
            update: Mutex::new((serde_json::json!({ "state": "idle" }), None)),
        }
    }

    pub fn settings(&self) -> MutexGuard<'_, Settings> {
        lock(&self.settings)
    }

    pub fn status(&self) -> MutexGuard<'_, Status> {
        lock(&self.status)
    }

    pub fn debug(&self) -> MutexGuard<'_, Value> {
        lock(&self.debug)
    }

    pub fn smart(&self) -> MutexGuard<'_, Value> {
        lock(&self.smart)
    }

    pub fn break_now(&self) -> MutexGuard<'_, Value> {
        lock(&self.break_now)
    }

    pub fn display(&self) -> DisplayOptions {
        *lock(&self.display)
    }

    pub fn set_display(&self, d: DisplayOptions) {
        *lock(&self.display) = d;
    }

    /// APP-11: the language in use.
    pub fn lang(&self) -> Lang {
        *lock(&self.language)
    }

    /// APP-11: as the pages get it (`get_language`, `language`): `{lang, digits}`.
    pub fn language_value(&self) -> Value {
        let lang = self.lang();
        serde_json::json!({ "lang": lang.code(), "digits": lang.digits().code() })
    }

    /// APP-11: resolve the language again after *Language* or *Devanagari digits* changed. True if it's another.
    pub fn refresh_language(&self) -> bool {
        let next = language_for(&self.settings());
        std::mem::replace(&mut *lock(&self.language), next) != next
    }

    /// APP-14: `{state, version?}`, as `get_update` answers.
    pub fn update(&self) -> Value {
        lock(&self.update).0.clone()
    }

    /// APP-14: the newer version a check found, if any.
    pub fn newer_version(&self) -> Option<String> {
        lock(&self.update).1.clone()
    }

    pub fn set_update(&self, state: Value, newer: Option<String>) {
        *lock(&self.update) = (state, newer);
    }

    pub fn set_break_progress(&self, progress: Value) {
        let mut b = self.break_now();
        if b.is_object() {
            b["progress"] = progress;
        }
    }

    /// BRK-13: the battery as the break screens show it, for those made after it changed.
    pub fn set_break_battery(&self, battery: Value) {
        let mut b = self.break_now();
        if b.is_object() {
            b["battery"] = battery;
        }
    }

    pub fn emit_status(&self, app: &AppHandle) {
        let _ = app.emit("status", self.status().clone());
    }
}
