// sustau: a menu-bar break reminder.
// This crate is the Tauri shell: it wires the core (engine, settings, history) to the native layer
// (sustau-platform) and the SolidJS surfaces (src/). Design: specs/design/.

mod autotest;
mod commands;
mod login;
mod runner;
mod shortcuts;
mod sounds;
mod stage;
mod state;
mod surfaces;
mod tray;

use serde_json::json;
use sustau_core::engine::Saved;
use sustau_core::history::{Event, Opened, Problem};
use sustau_core::time::now_ms;
use sustau_core::{History, Settings};
use sustau_platform::{NativeEvent, Surface, platform};
use tauri::{AppHandle, Emitter, Manager};

use runner::Msg;
use state::{APP, AppState};

/// Native layer → engine and UI. Runs on whatever thread Swift calls from.
fn on_native_event(ev: NativeEvent) {
    let Some(app) = APP.get() else { return };
    let engine = || app.state::<AppState>().engine.clone();
    match ev {
        NativeEvent::Session(s) => engine().send(Msg::Session(s)),
        NativeEvent::DisplaysChanged => {
            let _ = app.emit("displays-changed", ());
        }
        NativeEvent::Smart { what, raw } => engine().send(Msg::Smart { what, raw }),
        // The stage decides what hover and focus mean for the break (PRE-1a); the toast only restyles.
        NativeEvent::ToastHover { inside } => {
            let _ = app.emit("toast-hover", json!({ "inside": inside }));
            engine().send(Msg::Surface(ev));
        }
        // the toast answers it as it would its × (dismiss, or Keep going on the welcome back)
        NativeEvent::ToastEsc => {
            let _ = app.emit("toast-esc", ());
        }
        NativeEvent::ToastKey { key } => {
            let _ = app.emit("toast-key", json!({ "key": key }));
            engine().send(Msg::Surface(ev));
        }
        NativeEvent::ToastSwiped
        | NativeEvent::HuggerShaken
        | NativeEvent::OverlayNeed { .. }
        | NativeEvent::OverlayShown
        | NativeEvent::OverlayClosed { .. }
        | NativeEvent::Power { .. }
        | NativeEvent::Expired(_) => engine().send(Msg::Surface(ev)),
        NativeEvent::PanelOpened => {
            app.state::<AppState>().emit_status(app);
            commands::panel_opened(app);
            engine().send(Msg::Surface(ev));
        }
        NativeEvent::PanelClosed => engine().send(Msg::Surface(ev)),
        NativeEvent::Lock(v) => {
            let _ = app.emit("lock-info", v);
        }
        NativeEvent::PanelKey { .. } => {}
        // ACC-4 AC2: every surface restyles at once (Swift has already swapped its own glass)
        NativeEvent::Display(d) => {
            app.state::<AppState>().set_display(d);
            let _ = app.emit("display", d.to_value());
        }
        NativeEvent::Shortcut(action) => shortcuts::pressed(app, &action),
        NativeEvent::Release { status, body } => engine().send(Msg::Release { status, body }),
        NativeEvent::Install { stage, error } => engine().send(Msg::Install { stage, error }),
        NativeEvent::Other(v) => {
            if cfg!(debug_assertions) || std::env::var_os("SUSTAU_TRACE").is_some() {
                println!("[native] {v}")
            }
        }
    }
}

/// What launch found: the history file (if it could be used), the settings, the engine's saved state, and what went
/// wrong with the file (HIS-9).
struct Launch {
    history: Option<History>,
    settings: Settings,
    saved: Option<Saved>,
    problem: Option<Problem>,
}

/// Settings, saved engine state and history live in one SQLite file in the app's data folder (specs/design/persistence.md).
fn open_history(app: &AppHandle) -> Launch {
    // SUSTAU_FAST hand tests keep their own history, away from the real Activity pages.
    let file = if runner::fast() { "sustau-fast.db" } else { "sustau.db" };
    let path = match data_dir(app) {
        Ok(dir) => dir.join(file),
        Err(e) => {
            eprintln!("[history] no data folder: {e}");
            let problem = Opened::nowhere(e).problem;
            return Launch { history: None, settings: Settings::default(), saved: None, problem };
        }
    };
    // One sustau per history file: a second one (a second launch of the binary, or launch at login racing a
    // manual start) would run a second engine writing the same file. LaunchServices already sends a second
    // open of the .app to the running one; this covers the rest. SUSTAU_FAST's own file runs alongside.
    if !single_instance(&path) {
        println!("[sustau] already running with {}; this one quits", path.display());
        std::process::exit(0);
    }
    // HIS-9: a damaged file is set aside and a fresh one started; one that can't be opened leaves no history
    let opened = Opened::at(&path, sustau_core::time::local(now_ms()).date_naive());
    match &opened.problem {
        Some(Problem::FreshAfterDamage { broken, error }) => {
            eprintln!("[history] {} was damaged ({error}); set aside as {}", path.display(), broken.display())
        }
        Some(Problem::Unavailable { error, .. }) => {
            eprintln!("[history] could not open {}: {error}; running on the defaults", path.display())
        }
        None => {}
    }
    let Opened { history, problem } = opened;
    let Some(history) = history else {
        // the defaults (HIS-9 AC2); a fast hand test still gets its rhythm
        let settings = if runner::fast() { runner::fast_rhythm(Settings::default()) } else { Settings::default() };
        return Launch { history: None, settings, saved: None, problem };
    };
    if std::env::var_os("SUSTAU_DEMO_HISTORY").is_some() {
        // Development only: a week of flagged sample history for the Activity pages.
        match history.seed_demo_if_empty() {
            Ok(true) => println!("[history] seeded sample history"),
            Ok(false) => {}
            Err(e) => eprintln!("[history] seeding failed: {e}"),
        }
    }
    match history.recover() {
        Ok(Some(secs)) => println!("[history] recovered {secs}s from the last run"),
        Ok(None) => {}
        Err(e) => eprintln!("[history] recovering the last run failed: {e}"),
    }
    let _ = history.add_event(now_ms(), Event::AppStart);
    let mut settings = history.settings();
    if runner::fast() {
        settings = runner::fast_rhythm(settings);
        let _ = history.kv_set("settings", &settings.to_json());
        println!("[fast] test profile: a break every 2 min, 10 s long (change it in Settings)");
    }
    commands::prune_history(&history, &settings, "at launch");
    login::at_launch(&history, &mut settings, &app.package_info().version.to_string());
    let saved = history.kv_get("engine").and_then(|t| serde_json::from_str(&t).ok());
    Launch { history: Some(history), settings, saved, problem }
}

/// The app's data folder. Debug builds take `SUSTAU_DATA_DIR` instead, so a hand test can point sustau at a folder
/// it can't write (HIS-9) without touching the real one; release builds ignore it.
fn data_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    if cfg!(debug_assertions)
        && let Some(dir) = std::env::var_os("SUSTAU_DATA_DIR")
    {
        return Ok(dir.into());
    }
    app.path().app_data_dir().map_err(|e| e.to_string())
}

/// An exclusive lock on `<file>.lock` beside the history file, held while sustau runs (the OS lets go of it
/// if the process dies, so a crash never locks the next launch out). `false`: another sustau holds it.
fn single_instance(db: &std::path::Path) -> bool {
    static LOCK: std::sync::OnceLock<std::fs::File> = std::sync::OnceLock::new();
    if let Some(dir) = db.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let lock = db.with_extension("db.lock");
    let file = match std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&lock) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("[sustau] no lock file {}: {e}", lock.display());
            return true; // can't tell; better to run than not
        }
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = LOCK.set(file);
            true
        }
        Err(std::fs::TryLockError::WouldBlock) => false,
        Err(std::fs::TryLockError::Error(e)) => {
            eprintln!("[sustau] could not lock {}: {e}", lock.display());
            true
        }
    }
}

fn main() {
    tauri::Builder::default()
        .activate_ignoring_other_apps(false)
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::get_limits,
            commands::set_setting,
            commands::panel_action,
            commands::check_in_action,
            commands::stats_day,
            commands::stats_week,
            commands::data_info,
            commands::clear_demo,
            commands::delete_history,
            commands::history_days_before,
            login::login_item,
            login::open_login_items,
            shortcuts::shortcut_status,
            shortcuts::shortcut_defaults,
            shortcuts::record_shortcut,
            commands::reveal_data,
            commands::engine_intent,
            commands::get_break,
            commands::debug_state,
            commands::get_status,
            commands::get_display,
            commands::get_language,
            commands::announce,
            commands::about,
            commands::open_link,
            commands::get_update,
            commands::check_updates,
            commands::install_update,
            commands::get_smart,
            commands::choose_app,
            sounds::choose_sound,
            sounds::import_sound,
            sounds::remove_sound,
            sounds::match_sound,
        ])
        .on_window_event(|win, ev| {
            // The app window hides instead of closing (instant reopen) and hands focus back.
            if let tauri::WindowEvent::CloseRequested { api, .. } = ev
                && win.label() == "main"
            {
                api.prevent_close();
                commands::hide_main(win.app_handle());
            }
        })
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let handle = app.handle().clone();
            APP.set(handle.clone()).ok();

            let Launch { history, settings, saved, problem } = open_history(&handle);
            let (engine, inbox) = runner::channel();
            app.manage(AppState::new(history, problem, settings.clone(), engine));
            sounds::tidy(&handle);

            platform().init(on_native_event);
            platform().start_signals();
            platform().start_smart();
            platform().lock_capability();

            // Warm surfaces: the menu-bar panel, the toast, the last-seconds orb and cursor countdown, and the
            // cursor pill. Break overlays are made per break, one per display (stage.rs).
            surfaces::create(&handle, "panel", "panel", Surface::Panel, 0, 340.0, 452.0)?;
            surfaces::create(&handle, "toast", "toast", Surface::Toast, 0, 420.0, 116.0)?;
            surfaces::create(&handle, "orb", "orb", Surface::Orb, 0, 176.0, 176.0)?;
            surfaces::create(&handle, "countdown", "countdown", Surface::Countdown, 0, 56.0, 56.0)?;
            surfaces::create(&handle, "hugger", "hugger", Surface::Hugger, 0, 260.0, 40.0)?;
            surfaces::create(&handle, "check-in", "check-in", Surface::CheckIn, 0, 88.0, 88.0)?;
            // A menu-bar app must never take focus at launch.
            platform().resign_active();

            tray::build(app, crate::state::language_for(&settings), &settings)?;
            surfaces::app_menu(&handle)?;
            shortcuts::register(&handle, &settings);
            // The engine decides from here on: ticks, signals, intents → tray, panel, history.
            runner::spawn(handle.clone(), inbox, settings, saved);

            // Scripted checks while developing (autotest.rs): SUSTAU_AUTOTEST="action:break; wait:2; …"
            if let Ok(script) = std::env::var("SUSTAU_AUTOTEST") {
                autotest::start(handle.clone(), script);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building the sustau app")
        .run(|app, event| match event {
            // Keep running with no windows open: sustau lives in the menu bar.
            tauri::RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            // Quitting: close the open stretch in history and save where the session was; never leave a
            // screen covered or the Mac kept awake.
            // Dock icon clicked (it's only there while the app window is open): bring the window back.
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => {
                if let Some(w) = app.get_webview_window("main") {
                    surfaces::present(app, &w);
                }
            }
            tauri::RunEvent::Exit => {
                app.state::<AppState>().engine.shutdown();
                platform().hide(Surface::Overlay);
                platform().keep_awake(false);
            }
            _ => {}
        });
}
