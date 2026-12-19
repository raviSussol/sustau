//! Tauri commands: intents from the UI. Rust has the final say on every change.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sustau_core::engine::{Intent, PauseFor};
use sustau_core::history::Problem;
use sustau_core::i18n::t;
use sustau_core::links::Link;
use sustau_core::shortcut;
use sustau_platform::{Surface, platform};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::runner::Msg;
use crate::state::AppState;
use crate::surfaces::open_window;

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Value {
    serde_json::to_value(&*state.settings()).unwrap_or(Value::Null)
}

/// The allowed range of each number setting, `{key: [min, max]}`, so the controls clamp as Rust validates.
#[tauri::command]
pub fn get_limits() -> Value {
    sustau_core::settings::LIMITS.iter().map(|&(k, lo, hi)| (k.to_string(), serde_json::json!([lo, hi]))).collect()
}

/// Change one setting; persisted immediately and broadcast to every surface.
#[tauri::command]
pub fn set_setting(app: AppHandle, key: String, value: Value) -> Result<(), String> {
    let done = apply_setting(&app, &key, value);
    if let Err(e) = &done {
        eprintln!("[settings] `{key}` refused: {e}");
    }
    done
}

pub fn apply_setting(app: &AppHandle, key: &str, value: Value) -> Result<(), String> {
    if key == "launchAtLogin" {
        // APP-6: macOS has the say; the setting keeps what it now has
        let on = value.as_bool().ok_or("bad value for `launchAtLogin`: expected true or false")?;
        return crate::login::set(app.state::<AppState>().lang(), on)
            .and_then(|on| store_setting(app, key, Value::Bool(on)));
    }
    if key == "shortcuts" {
        // APP-7: a shortcut refused says why on the General page, in the language in use (APP-11)
        let state = app.state::<AppState>();
        let changed = serde_json::from_value(value.clone()).map_err(|e| format!("bad value for `shortcuts`: {e}"))?;
        let refused = shortcut::validate(&changed, &state.settings().type_ids()).err();
        if let Some(why) = refused {
            return Err(why.render(state.lang()));
        }
    }
    store_setting(app, key, value)
}

/// Change, save and broadcast one setting (no questions to the OS).
pub fn store_setting(app: &AppHandle, key: &str, value: Value) -> Result<(), String> {
    let state = app.state::<AppState>();
    let snapshot = {
        let mut s = state.settings();
        s.set(key, value)?;
        s.clone()
    };
    if let Some(h) = &state.history {
        h.kv_set("settings", &snapshot.to_json()).map_err(|e| e.to_string())?;
    }
    let _ = app.emit("settings", serde_json::to_value(&snapshot).unwrap_or(Value::Null));
    if key == "keepHistory"
        && let Some(h) = &state.history
        && prune_history(h, &snapshot, "the setting changed") > 0
    {
        state.engine.send(Msg::HistoryChanged);
    }
    // APP-11: another language is resolved before the engine hears of the change, so the status it publishes (the
    // menu-bar menu, tooltip and title) is already in it
    let relang = (key == "language" || key == "devanagariDigits") && state.refresh_language();
    state.engine.settings_changed(snapshot);
    if key == "soundThemes" {
        crate::sounds::tidy(app); // a theme or a file gone: its files go too
    }
    if key == "shortcuts" || key == "breakTypes" {
        let s = state.settings().clone(); // (not held while Swift registers on the main thread)
        crate::shortcuts::register(app, &s);
    }
    // APP-11: every page redraws in it at once, and the app menu is built again
    if relang {
        let _ = app.emit("language", state.language_value());
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Err(e) = crate::surfaces::app_menu(&h) {
                eprintln!("[menu] app menu in the new language: {e}");
            }
        });
    }
    Ok(())
}

/// HIS-6, *Keep history for*: delete the days before the first one kept (at launch, each new day and when the
/// setting changes). Returns how many days went.
pub fn prune_history(h: &sustau_core::History, s: &sustau_core::Settings, why: &str) -> i64 {
    let Some(from) = s.keep_history.keep_from(sustau_core::time::day_of(sustau_core::time::now_ms())) else {
        return 0;
    };
    match h.prune(from) {
        Ok(0) => 0,
        Ok(n) => {
            println!("[history] deleted {n} days before {from} ({why})");
            n
        }
        Err(e) => {
            eprintln!("[history] pruning failed: {e}");
            0
        }
    }
}

/// HIS-6: what *Keep history for* `keep` would delete now, `{days, from}` (the first day kept), so the page can ask
/// before it does.
#[tauri::command]
pub fn history_days_before(state: State<AppState>, keep: Value) -> Result<Value, String> {
    let keep: sustau_core::settings::KeepHistory = serde_json::from_value(keep).map_err(|e| e.to_string())?;
    let from = keep.keep_from(sustau_core::time::day_of(sustau_core::time::now_ms()));
    let days = match (&state.history, from) {
        (Some(h), Some(d)) => h.days_before(d),
        _ => 0,
    };
    Ok(json!({ "days": days, "from": from }))
}

/// Actions from the menu-bar panel (and the Preview / Run demo buttons in Settings).
#[tauri::command]
pub fn panel_action(app: AppHandle, action: String) {
    platform().hide(Surface::Panel);
    act(&app, &action);
}

/// The check-in's answers (CHK-4): `done` (clicked when held) or `dismiss`. Unlike the panel's actions it hides nothing.
#[tauri::command]
pub fn check_in_action(app: AppHandle, what: String) {
    act(&app, &format!("check-in-{what}"));
}

/// The tray's Custom… opens the panel on its length field (the native menu can't take typing).
static PANEL_CUSTOM: AtomicBool = AtomicBool::new(false);
/// The tray's Quit opens the panel on its question (APP-12).
static PANEL_QUIT: AtomicBool = AtomicBool::new(false);

/// The panel opened: tell it, and whether to go straight to Custom… or to *Quit sustau?*.
pub fn panel_opened(app: &AppHandle) {
    let custom = PANEL_CUSTOM.swap(false, Ordering::Relaxed);
    let quit = PANEL_QUIT.swap(false, Ordering::Relaxed);
    let _ = app.emit("panel-open", json!({ "custom": custom, "quit": quit }));
}

/// One action from the panel, the tray menu or (later) a shortcut. Break decisions go to the engine.
///
/// Your breaks (TYP-2/3, TYP-9): `type:<id>`, `custom:<secs>` (clamped to the allowed length), `custom` (opens
/// the panel's Custom… field), `ready-start:<id>`, `ready-later:<id>` (In 10 min), `ready-skip:<id>` (Skip today).
pub fn act(app: &AppHandle, action: &str) {
    let state = app.state::<AppState>();
    if let Some((verb, arg)) = action.split_once(':')
        && let Some(intent) = own_intent(verb, arg)
    {
        return state.engine.intent(intent);
    }
    let intent = match action {
        "settings" => return open_window(app, "general"),
        // APP-13: the app menu's *About sustau* and the Help menu's links
        "about" => return open_window(app, "about"),
        // APP-14: the Help menu's *Check for Updates…* checks on the About page
        "check-updates" => {
            open_window(app, "about");
            return state.engine.send(Msg::CheckUpdates);
        }
        l if l.starts_with("link:") => return link(app, &l[5..]),
        "today" | "week" | "smart" | "discipline" | "debug" => return open_window(app, action),
        // APP-12: `quit` asks first (in the panel) unless that's turned off; `quit-now` is the answer
        "quit" if state.settings().ask_before_quit => {
            PANEL_QUIT.store(true, Ordering::Relaxed);
            return platform().show(Surface::Panel, &json!({}));
        }
        // the app menu's Quit (⌘Q in the window) asks in the window
        "app-quit" if state.settings().ask_before_quit => {
            if let Some(w) = app.get_webview_window("main").filter(|w| w.is_visible().unwrap_or(false)) {
                let _ = w.emit("ask-quit", ());
                return;
            }
            PANEL_QUIT.store(true, Ordering::Relaxed);
            return platform().show(Surface::Panel, &json!({}));
        }
        "quit" | "app-quit" | "quit-now" => return app.exit(0),
        "close" => return,
        "break" => Intent::StartNow,
        "long" => Intent::StartLong,
        "snooze5" | "snooze10" | "snooze15" => Intent::Snooze { minutes: action[6..].parse().unwrap_or(5) },
        "pause30" => Intent::Pause { until: PauseFor::Minutes(30) },
        "pause60" => Intent::Pause { until: PauseFor::Minutes(60) },
        "pauseday" => Intent::Pause { until: PauseFor::UntilTomorrow },
        "resume" => Intent::Resume,
        "custom" => {
            PANEL_CUSTOM.store(true, Ordering::Relaxed);
            return platform().show(Surface::Panel, &json!({}));
        }
        // the check-in's Done (CHK-4) and dismiss
        "check-in-done" => return state.engine.send(Msg::CheckIn("done".into())),
        "check-in-dismiss" => return state.engine.send(Msg::CheckIn("dismiss".into())),
        // Settings → Preview / Run demo: the real surfaces, played without the engine (and a check-in's ▶).
        p if p == "demo" || p.starts_with("gallery:") => return state.engine.send(Msg::Preview(p.to_string())),
        // the autotest's `js:` step reports back (autotest.rs)
        p if p.starts_with("log:") => return println!("[autotest] js → {}", &p[4..]),
        other => return println!("[panel] unknown action `{other}`"),
    };
    state.engine.intent(intent);
}

fn own_intent(verb: &str, arg: &str) -> Option<Intent> {
    let id = arg.to_string();
    Some(match verb {
        "type" | "ready-start" => Intent::StartType { id },
        "custom" => {
            let (lo, hi) = sustau_core::settings::limits("breakTypeSecs");
            Intent::StartAdHoc { secs: arg.parse::<u32>().ok()?.clamp(lo, hi) }
        }
        "ready-later" => Intent::ReadyLater { id },
        "ready-skip" => Intent::SkipToday { id },
        _ => return None,
    })
}

/// Intents from the break surfaces (toast, overlay) and anything else that speaks the engine's language.
/// `preview`: the surface is showing a preview, so the stage plays it out and the engine never hears it.
#[tauri::command]
pub fn engine_intent(app: AppHandle, state: State<AppState>, intent: Intent, preview: Option<bool>) {
    if preview == Some(true) {
        state.engine.send(Msg::PreviewIntent(intent));
        return;
    }
    // NOT-3 "Don't show again": a setting (per kind of hold); the engine hides the notice
    if let Intent::SmartNoticeOff { kind } = &intent {
        let mut off = state.settings().smart_notice_off.clone();
        if !off.contains(kind) {
            off.push(*kind);
            let value = serde_json::to_value(off).unwrap_or(Value::Null);
            if let Err(e) = store_setting(&app, "smartNoticeOff", value) {
                eprintln!("[settings] `smartNoticeOff` refused: {e}");
            }
        }
    }
    state.engine.intent(intent);
}

/// The break on screen (`{view, progress}`) or null; a break overlay asks when it loads.
#[tauri::command]
pub fn get_break(state: State<AppState>) -> Value {
    state.break_now().clone()
}

/// Live engine and signal state for the debug page (APP-8).
#[tauri::command]
pub fn debug_state(state: State<AppState>) -> Value {
    state.debug().clone()
}

/// The Smart Pause signals as they are now (the Smart Pause page asks when it opens; then `smart` events).
#[tauri::command]
pub fn get_smart(state: State<AppState>) -> Value {
    state.smart().clone()
}

/// SMP-1/3/5: pick an app for an exclusion list or the chosen apps: `{id, name}`, or null if cancelled.
#[tauri::command]
pub async fn choose_app(state: State<'_, AppState>) -> Result<Value, String> {
    let lang = state.lang();
    let words = json!({ "title": t(lang, "chooser.app.title", &[]), "prompt": t(lang, "chooser.app.prompt", &[]) });
    let app =
        tauri::async_runtime::spawn_blocking(move || platform().choose_app(&words)).await.map_err(|e| e.to_string())?;
    Ok(app.unwrap_or(Value::Null))
}

/// The status as it is now (the panel asks when it opens).
#[tauri::command]
pub fn get_status(state: State<AppState>) -> Value {
    serde_json::to_value(&*state.status()).unwrap_or(Value::Null)
}

/// APP-13: what About shows: the running version, the copyright and licence (`bundle.copyright` in tauri.conf.json,
/// compiled in by build.rs: Tauri's own runtime config leaves it out), and the Help menu's links by name and label, in
/// its order.
#[tauri::command]
pub fn about(app: AppHandle) -> Value {
    let lang = app.state::<AppState>().lang();
    let links: Vec<Value> =
        Link::ALL.iter().map(|l| json!({"name": l.name(), "label": l.label().render(lang)})).collect();
    json!({
        "version": app.package_info().version.to_string(),
        "copyright": Some(env!("SUSTAU_COPYRIGHT")).filter(|c| !c.is_empty()),
        "links": links,
    })
}

/// APP-13: open one of the Help menu's links, by name, in the browser. Its address is built here; an unknown name
/// opens nothing.
#[tauri::command]
pub fn open_link(app: AppHandle, name: String) {
    link(&app, &name);
}

/// The Help menu's `link:<name>` and the `open_link` command.
fn link(app: &AppHandle, name: &str) {
    let Some(link) = Link::parse(name) else { return println!("[link] unknown link `{name}`") };
    let version = match link {
        // APP-14: *What's new* opens the newer release a check found, built from its version, never from an
        // address in GitHub's answer
        Link::Latest => match app.state::<AppState>().newer_version() {
            Some(v) => v,
            None => return println!("[link] no newer version known"),
        },
        _ => app.package_info().version.to_string(),
    };
    let os = if link == Link::Issue { platform().os_version() } else { None };
    platform().open_url(&link.url(&version, os.as_deref()));
}

/// APP-14: what About says about new versions: `{state: idle | checking | current | newer | failed, version?}`.
#[tauri::command]
pub fn get_update(state: State<AppState>) -> Value {
    state.update()
}

/// APP-14: check for a new version now (About's *Check for updates*), with the daily check on or off. The answer
/// comes as the `update` event.
#[tauri::command]
pub fn check_updates(state: State<AppState>) {
    state.engine.send(Msg::CheckUpdates);
}

/// APP-10: *Install and restart* (the toast, About): install the newer version the check found. With nothing
/// installable, or an install under way, nothing happens; progress comes as the `update` event.
#[tauri::command]
pub fn install_update(state: State<AppState>) {
    state.engine.send(Msg::InstallUpdate);
}

/// APP-11: the language in use, `{lang, digits}` (each surface asks as it loads, then follows `language`).
#[tauri::command]
pub fn get_language(state: State<AppState>) -> Value {
    state.language_value()
}

/// ACC-3/4/5: the display options as they are now (each surface asks as it loads, then follows `display`).
#[tauri::command]
pub fn get_display(state: State<AppState>) -> Value {
    state.display().to_value()
}

/// ACC-1: have VoiceOver say `text` (a toast as it appears, a break as it starts), without moving focus. Every
/// break screen (one per display) asks with the same words: said once.
#[tauri::command]
pub fn announce(text: String) {
    static LAST: Mutex<Option<(String, Instant)>> = Mutex::new(None);
    let now = Instant::now();
    let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
    if said_just_now(last.as_ref(), &text, now) {
        return;
    }
    *last = Some((text.clone(), now));
    platform().announce(&text);
}

/// The same words within this long are one announcement asked for by several surfaces.
const SAID_WITHIN: Duration = Duration::from_secs(2);

fn said_just_now(last: Option<&(String, Instant)>, text: &str, now: Instant) -> bool {
    last.is_some_and(|(t, at)| t == text && now.duration_since(*at) < SAID_WITHIN)
}

#[tauri::command]
pub fn stats_day(state: State<AppState>, offset: i64) -> Value {
    state.history.as_ref().map(|h| h.day_stats(state.lang(), offset)).unwrap_or(Value::Null)
}

#[tauri::command]
pub fn stats_week(state: State<AppState>, offset: i64) -> Value {
    state.history.as_ref().map(|h| h.week_stats(state.lang(), offset)).unwrap_or(Value::Null)
}

/// HIS-6: the file and what's in it; HIS-9: `problem`, what was wrong with it at launch (`null` if nothing). With no
/// history at all it's only `{path, problem}`.
#[tauri::command]
pub fn data_info(state: State<AppState>) -> Value {
    let problem = serde_json::to_value(&state.problem).unwrap_or(Value::Null);
    match (&state.history, &state.problem) {
        (Some(h), _) => {
            let mut info = h.info();
            info["problem"] = problem;
            info
        }
        (None, Some(Problem::Unavailable { path, .. })) => json!({ "path": path, "problem": problem }),
        _ => Value::Null,
    }
}

#[tauri::command]
pub fn clear_demo(state: State<AppState>) -> Result<Value, String> {
    let h = state.history.as_ref().ok_or("history is not available")?;
    h.clear_demo().map_err(|e| e.to_string())?;
    state.engine.send(Msg::HistoryChanged);
    Ok(h.info())
}

/// HIS-6: *Delete all history*. Settings stay; the stretch you're in starts again now.
#[tauri::command]
pub fn delete_history(state: State<AppState>) -> Result<Value, String> {
    let h = state.history.as_ref().ok_or("history is not available")?;
    h.delete_all_history().map_err(|e| e.to_string())?;
    state.engine.send(Msg::HistoryChanged);
    Ok(h.info())
}

/// Show the history file in Finder; `what: "broken"` shows the damaged one set aside at launch (HIS-9). With no
/// history it shows the nearest of the file and the folders above it that's there.
#[tauri::command]
pub fn reveal_data(state: State<AppState>, what: Option<String>) {
    let target = match (&state.history, &state.problem, what.as_deref()) {
        (_, Some(Problem::FreshAfterDamage { broken, .. }), Some("broken")) => broken.clone(),
        (Some(h), ..) => h.path().to_path_buf(),
        (None, Some(Problem::Unavailable { path, .. }), _) => path.clone(),
        _ => return,
    };
    let Some(there) = target.ancestors().find(|p| !p.as_os_str().is_empty() && p.exists()) else { return };
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(there).spawn();
    #[cfg(not(target_os = "macos"))]
    let _ = there;
}

/// Close the app window (⌘W): hidden, not destroyed, so it reopens instantly. sustau leaves the Dock
/// and the ⌘Tab switcher again (see `surfaces::present`).
pub fn hide_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    platform().resign_active();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_words_from_every_break_screen_are_said_once() {
        let t = Instant::now();
        let last = ("Rest your eyes. 20 seconds left.".to_string(), t);
        assert!(said_just_now(Some(&last), "Rest your eyes. 20 seconds left.", t + Duration::from_millis(300)));
        assert!(!said_just_now(Some(&last), "Almost time. Break in 1 minute.", t + Duration::from_millis(300)));
        assert!(!said_just_now(Some(&last), "Rest your eyes. 20 seconds left.", t + Duration::from_secs(3)));
        assert!(!said_just_now(None, "anything", t));
    }
}
