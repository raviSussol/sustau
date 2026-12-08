//! `SUSTAU_AUTOTEST`: scripted checks of the running app, for development. Steps separated by `;`, run
//! 3 s after launch on their own thread:
//!
//! - `panel` · `window:<page>`: open a surface · `hide`: close the app window, as ⌘W does
//! - `action:<id>`: anything the panel, tray menu or Settings can do (`break`, `long`, `snooze5`, `demo`,
//!   `gallery:welcome`, …)
//! - `click:<label>:<css>`: click an element in every web view whose label starts with `<label>`
//!   (e.g. `click:overlay:.skip`), so the press goes through the real UI code and IPC
//! - `key:<label>:<key>`: a keydown in those web views (e.g. `key:overlay:Escape`)
//! - `js:<label>:<code>`: run a line of JavaScript there; `log(x)` prints x here (`[autotest] js → …`)
//! - `set:<key>:<json>`: change a setting as the Settings window would (e.g. `set:waitForDone:true`)
//! - `shortcut:<action>`: as if a global shortcut for it was pressed (`break`, `pause`, `snooze5`, `panel`,
//!   `type:<id>`); the keys themselves can't be pressed from here
//! - `sound:<theme>:<moment>:<path>`: a sound file for a moment of one of your themes, as a drop would (SND-8)
//! - `present:<secs>`: count the person as using the Mac for that long (idle reads 0), since nobody types during
//!   an unattended run and the engine would otherwise go away after a minute
//! - `wait:<secs>` · `quit`
//!
//! Example: `SUSTAU_AUTOTEST="action:break; wait:2; click:overlay:.skip; wait:5; click:overlay:.skip"`.

use std::time::Duration;

use serde_json::json;
use sustau_platform::{Surface, platform};
use tauri::{AppHandle, Manager};

use crate::{commands, sounds, surfaces};

pub fn start(app: AppHandle, script: String) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        for step in script.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            println!("[autotest] {step}");
            let (verb, rest) = step.split_once(':').unwrap_or((step, ""));
            match verb {
                "wait" => std::thread::sleep(Duration::from_secs_f64(rest.parse().unwrap_or(1.0))),
                "panel" => platform().show(Surface::Panel, &json!({})),
                "window" => {
                    let (h, page) = (app.clone(), rest.to_string());
                    let _ = app.run_on_main_thread(move || surfaces::open_window(&h, &page));
                }
                "hide" => {
                    let h = app.clone();
                    let _ = app.run_on_main_thread(move || commands::hide_main(&h));
                }
                "action" => commands::act(&app, rest),
                "present" => {
                    let secs = rest.parse::<f64>().unwrap_or(60.0);
                    app.state::<crate::state::AppState>()
                        .engine
                        .send(crate::runner::Msg::Present((secs * 1000.0) as i64));
                }
                "shortcut" => crate::shortcuts::pressed(&app, rest),
                "js" => {
                    let Some((label, code)) = rest.split_once(':') else { continue };
                    let js = format!(
                        "(() => {{ const log = (x) => window.__TAURI_INTERNALS__.invoke('panel_action', \
                         {{ action: 'log:' + (typeof x === 'string' ? x : JSON.stringify(x)) }}); \
                         try {{ {code} }} catch (e) {{ log('error: ' + e); }} }})()"
                    );
                    for (l, w) in app.webview_windows() {
                        if l.starts_with(label) {
                            let _ = w.eval(&js);
                        }
                    }
                }
                "click" | "key" => {
                    let Some((label, arg)) = rest.split_once(':') else { continue };
                    let arg = serde_json::to_string(arg).unwrap_or_default();
                    let js = if verb == "click" {
                        format!("document.querySelector({arg})?.click()")
                    } else {
                        format!("window.dispatchEvent(new KeyboardEvent('keydown', {{ key: {arg} }}))")
                    };
                    let hit: Vec<String> = app
                        .webview_windows()
                        .into_iter()
                        .filter(|(l, _)| l.starts_with(label))
                        .map(|(l, w)| {
                            let _ = w.eval(&js);
                            l
                        })
                        .collect();
                    println!("[autotest]   → {hit:?}");
                }
                "set" => {
                    let Some((key, v)) = rest.split_once(':') else { continue };
                    let value = serde_json::from_str(v).unwrap_or_else(|_| json!(v));
                    if let Err(e) = commands::apply_setting(&app, key, value) {
                        println!("[autotest]   → {e}");
                    }
                }
                "sound" => {
                    // sound:<theme>:<moment>:<path>; the path starts with /
                    let Some(((theme, slot), path)) =
                        rest.split_once(":/").and_then(|(ts, p)| ts.split_once(':').map(|ts| (ts, p)))
                    else {
                        continue;
                    };
                    match sounds::import(&app, theme, slot, &std::path::Path::new("/").join(path)) {
                        Ok(v) => println!("[autotest]   → {v}"),
                        Err(e) => println!("[autotest]   → {e}"),
                    }
                }
                "quit" => app.exit(0),
                other => println!("[autotest] unknown step `{other}`"),
            }
        }
    });
}
