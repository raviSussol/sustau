//! APP-6, launch at login: the app's own login item (Swift, `SMAppService`). macOS keeps the truth: the item can be
//! turned off in System Settings › General › Login Items, so the `launchAtLogin` setting follows its status. sustau
//! registers itself once, on its first launch (the setting's default is on); after that only the toggle and System
//! Settings change it. A debug build is not an app bundle, so macOS answers `not-found` and the setting is left
//! alone.

use serde_json::{Value, json};
use sustau_core::i18n::{Lang, t};
use sustau_core::{History, Settings};
use sustau_platform::platform;
use tauri::{AppHandle, Manager};

use crate::state::AppState;

/// `kv` flag: sustau has set up its login item once (or found it changed), so it never does so by itself again.
const DONE: &str = "login_item";

/// What the status means for the setting: `None` when it says nothing (no app bundle, or no login items here).
fn on(status: &Value) -> Option<bool> {
    match status["status"].as_str()? {
        "enabled" | "needs-approval" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// At launch, before the engine starts: register on the very first launch, then make the setting follow macOS.
pub fn at_launch(history: &History, settings: &mut Settings) {
    let Some(mut status) = platform().login_item() else { return };
    // (a bundle macOS hasn't seen as a login item yet answers `not-found` until it registers; a bare binary can't)
    let app_bundle = status["bundle"].as_str().is_some_and(|b| b.ends_with(".app"));
    let unset = on(&status) == Some(false) || status["status"] == "not-found";
    if history.kv_get(DONE).is_none() && unset && app_bundle && settings.launch_at_login && !crate::runner::fast() {
        status = platform().set_login_item(true).unwrap_or(status);
        println!("[login] first launch: launch at login {status}");
    }
    let Some(now_on) = on(&status) else {
        println!("[login] no login item here ({status}); the setting stays as it is");
        return;
    };
    let _ = history.kv_set(DONE, "1");
    if settings.launch_at_login != now_on {
        println!("[login] changed in System Settings: launch at login {}", if now_on { "on" } else { "off" });
        settings.launch_at_login = now_on;
        let _ = history.kv_set("settings", &settings.to_json());
    }
}

/// The toggle: ask macOS, then keep the setting as macOS now has it. `Err` if it refused (the UI says why).
pub fn set(lang: Lang, on_now: bool) -> Result<bool, String> {
    let status = platform().set_login_item(on_now).ok_or_else(|| t(lang, "login.unavailable", &[]))?;
    println!("[login] launch at login {} → {status}", if on_now { "on" } else { "off" });
    match on(&status) {
        Some(v) if v == on_now => Ok(v),
        _ if status["status"] == "not-found" => Err(t(lang, "login.installedOnly", &[])),
        _ => Err(status["error"].as_str().unwrap_or("macOS refused").to_string()),
    }
}

/// The login item now, for the General page; a change made in System Settings meanwhile reaches the setting.
#[tauri::command]
pub fn login_item(app: AppHandle) -> Value {
    let Some(status) = platform().login_item() else { return json!({ "status": "unavailable" }) };
    let current = app.state::<AppState>().settings().launch_at_login; // (the lock goes before the change)
    if let Some(v) = on(&status)
        && current != v
    {
        let _ = crate::commands::store_setting(&app, "launchAtLogin", json!(v));
    }
    status
}

/// *Open Login Items* on the General page.
#[tauri::command]
pub fn open_login_items() {
    platform().open_login_items();
}
