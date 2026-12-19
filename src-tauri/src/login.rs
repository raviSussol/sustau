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
/// `kv`: the version that last launched (APP-10: the first launch at a new one may register again).
const LAUNCHED: &str = "launchedVersion";

/// What the status means for the setting: `None` when it says nothing (no app bundle, or no login items here).
fn on(status: &Value) -> Option<bool> {
    match status["status"].as_str()? {
        "enabled" | "needs-approval" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// Whether to register at launch: on the very first launch from an app bundle, and (APP-10) on the first launch at a
/// new version, since an updated copy may not be the one macOS registered. Either way only with the setting on and
/// macOS holding no login item for this copy (`off`: not registered, or `not-found`); one that needs approval is the
/// person's choice and is left alone.
fn register_now(first_launch: bool, new_version: bool, status: &Value, setting: bool) -> bool {
    let app_bundle = status["bundle"].as_str().is_some_and(|b| b.ends_with(".app"));
    let unset = on(status) == Some(false) || status["status"] == "not-found";
    (first_launch || new_version) && unset && app_bundle && setting
}

/// At launch, before the engine starts: register on the very first launch (and at a new version), then make the
/// setting follow macOS.
pub fn at_launch(history: &History, settings: &mut Settings, version: &str) {
    // from before APP-10 nothing was kept, so a copy that has launched before counts as a new version
    let first_launch = history.kv_get(DONE).is_none();
    let new_version = !first_launch && history.kv_get(LAUNCHED).as_deref() != Some(version);
    let _ = history.kv_set(LAUNCHED, version);
    let Some(mut status) = platform().login_item() else { return };
    if register_now(first_launch, new_version, &status, settings.launch_at_login) && !crate::runner::fast() {
        status = platform().set_login_item(true).unwrap_or(status);
        let why = if first_launch { "first launch" } else { "first launch at a new version" };
        println!("[login] {why}: launch at login {status}");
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

#[cfg(test)]
mod tests {
    use super::*;

    fn status(s: &str, bundle: &str) -> Value {
        json!({ "status": s, "bundle": bundle })
    }

    /// Checks APP-10 AC10.
    #[test]
    fn an_update_registers_launch_at_login_again_only_when_macos_has_none() {
        let app = "/Applications/sustau.app";
        // the first launch at a new version, the setting on, and macOS has no login item for this copy
        assert!(register_now(false, true, &status("off", app), true));
        assert!(register_now(false, true, &status("not-found", app), true));
        // already there, or waiting for your OK in System Settings: left alone
        assert!(!register_now(false, true, &status("enabled", app), true));
        assert!(!register_now(false, true, &status("needs-approval", app), true));
        // the setting off: left alone
        assert!(!register_now(false, true, &status("off", app), false));
        // the same version as last time: the setting follows macOS, as always
        assert!(!register_now(false, false, &status("off", app), true));
        // a bare binary has no login item
        assert!(!register_now(false, true, &status("not-found", "/x/target/debug"), true));
        // the very first launch, as before
        assert!(register_now(true, false, &status("off", app), true));
    }
}
