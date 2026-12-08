//! APP-7: global shortcuts. The settings say which keys do what (`sustau_core::shortcut`); Swift registers them as
//! Carbon hot keys (no permission needed) beside the toast's Esc, and a press comes back as an action.

use std::sync::Mutex;

use serde_json::{Map, Value, json};
use sustau_core::Settings;
use sustau_core::engine::{Intent, PauseFor};
use sustau_core::shortcut;
use sustau_platform::{Surface, platform};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

/// What macOS said to each shortcut last time, `{action: status}` (0 = registered), for the General page.
static LAST: Mutex<Option<Value>> = Mutex::new(None);

/// Register the shortcuts the settings have (at launch, and when the shortcuts or your break types change).
/// A break type that's turned off keeps its shortcut but doesn't listen for it.
pub fn register(app: &AppHandle, s: &Settings) {
    let types: Vec<(&str, &str)> = s.break_types.iter().map(|t| (t.id.as_str(), t.name.as_str())).collect();
    let in_use = s.shortcuts_in_use();
    let wanted: Vec<Value> = in_use
        .iter()
        .filter(|(action, _)| {
            action.strip_prefix("type:").is_none_or(|id| s.break_types.iter().any(|t| t.id == id && t.on))
        })
        .filter_map(|(action, text)| {
            let k = shortcut::parse(text).ok()?;
            Some(json!({ "action": action, "keyCode": k.key_code, "mods": k.mods }))
        })
        .collect();
    let answers = platform().set_shortcuts(&Value::Array(wanted));
    let mut status = Map::new();
    for a in answers.as_array().into_iter().flatten() {
        let (Some(action), Some(code)) = (a["action"].as_str(), a["status"].as_i64()) else { continue };
        let keys = in_use.get(action).map(|t| shortcut::label(t)).unwrap_or_default();
        let what = if code == 0 { "registered".to_string() } else { format!("refused by macOS ({code})") };
        println!("[shortcuts] {keys} {}: {what}", shortcut::name(action, &types));
        status.insert(action.to_string(), json!(code));
    }
    let status = Value::Object(status);
    *LAST.lock().unwrap_or_else(|p| p.into_inner()) = Some(status.clone());
    let _ = app.emit("shortcuts", status);
}

/// `{action: status}` from the last registration (0 = registered; anything else: macOS refused those keys).
#[tauri::command]
pub fn shortcut_status() -> Value {
    LAST.lock().unwrap_or_else(|p| p.into_inner()).clone().unwrap_or_else(|| json!({}))
}

/// The defaults of the fixed actions, `{action: keys}` (the General page offers them back).
#[tauri::command]
pub fn shortcut_defaults() -> Value {
    shortcut::DEFAULTS.iter().map(|&(a, k)| (a.to_string(), json!(k))).collect::<Map<_, _>>().into()
}

/// The General page is recording a shortcut: let go of ours meanwhile (`on`), so pressing one records it instead
/// of doing it; then take them back.
#[tauri::command]
pub fn record_shortcut(app: AppHandle, on: bool) {
    if on {
        platform().set_shortcuts(&json!([]));
    } else {
        let s = app.state::<AppState>().settings().clone();
        register(&app, &s);
    }
}

/// A shortcut was pressed.
pub fn pressed(app: &AppHandle, action: &str) {
    println!("[shortcuts] pressed {action}");
    let state = app.state::<AppState>();
    match action {
        // pause until pressed again; pressed while paused, resume
        "pause" if state.status().phase == "paused" => crate::commands::act(app, "resume"),
        "pause" => state.engine.intent(Intent::Pause { until: PauseFor::UntilResumed }),
        "panel" => platform().show(Surface::Panel, &json!({})),
        "break" | "snooze5" => crate::commands::act(app, action),
        a if a.starts_with("type:") => crate::commands::act(app, a),
        other => println!("[shortcuts] no action `{other}`"),
    }
}
