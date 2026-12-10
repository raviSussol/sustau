//! SND-8: your own sound themes. A file you choose for a moment of one of your themes is checked (a sound macOS
//! can play, up to 10 s and 5 MB), measured once, and copied into the data folder's `sounds/`, named by its
//! content; the setting `soundThemes` says which theme plays which file when. Files no theme uses any more are
//! deleted.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sustau_core::i18n::{Arg, t};
use sustau_core::settings::{CustomSound, MAX_SOUND_BYTES, MAX_SOUND_MS, SOUND_EXTS, SoundTheme};
use sustau_platform::platform;
use tauri::{AppHandle, Manager};

use crate::commands::apply_setting;
use crate::state::AppState;

/// Where the files live (hand tests with SUSTAU_FAST keep their own, like their history).
pub fn dir(app: &AppHandle) -> Option<PathBuf> {
    let name = if crate::runner::fast() { "sounds-fast" } else { "sounds" };
    app.path().app_data_dir().ok().map(|d| d.join(name))
}

/// Pick a file for a moment of one of your themes, then use it. `Ok(None)` when the picker was cancelled.
#[tauri::command]
pub async fn choose_sound(app: AppHandle, theme: String, slot: String) -> Result<Option<Value>, String> {
    let lang = app.state::<AppState>().lang();
    let words = json!({
        "title": t(lang, "chooser.sound.title", &[]),
        "prompt": t(lang, "chooser.sound.prompt", &[]),
        "message": t(lang, "chooser.sound.message", &[]),
    });
    let Some(path) = tauri::async_runtime::spawn_blocking(move || platform().choose_sound_file(&words))
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    import(&app, &theme, &slot, Path::new(&path)).map(Some)
}

/// Use a file dropped onto a moment's row.
#[tauri::command]
pub async fn import_sound(app: AppHandle, theme: String, slot: String, path: String) -> Result<Value, String> {
    import(&app, &theme, &slot, Path::new(&path))
}

/// A moment of your theme back to its built-in gap filler.
#[tauri::command]
pub fn remove_sound(app: AppHandle, theme: String, slot: String) -> Result<(), String> {
    edit(&app, &theme, |t| {
        t.sounds.remove(&slot);
        Ok(())
    })
}

/// Play a moment's file as it is, or matched, as you choose (on by default).
#[tauri::command]
pub fn match_sound(app: AppHandle, theme: String, slot: String, on: bool) -> Result<(), String> {
    edit(&app, &theme, |t| {
        t.sounds.get_mut(&slot).ok_or("that moment has no file of yours")?.matched = on;
        Ok(())
    })
}

/// Change one of your themes and save them all (then tidy the files).
fn edit(app: &AppHandle, id: &str, change: impl FnOnce(&mut SoundTheme) -> Result<(), String>) -> Result<(), String> {
    let mut list = app.state::<AppState>().settings().sound_themes.clone();
    let lang = app.state::<AppState>().lang();
    let t = list.iter_mut().find(|t| t.id == id).ok_or_else(|| t(lang, "sound.themeGone", &[]))?;
    change(t)?;
    apply_setting(app, "soundThemes", json!(list))
}

pub fn import(app: &AppHandle, theme: &str, slot: &str, path: &Path) -> Result<Value, String> {
    let lang = app.state::<AppState>().lang();
    let say = |key: &'static str| t(lang, key, &[]);
    if !app.state::<AppState>().settings().sound_themes.iter().any(|t| t.id == theme) {
        return Err(say("sound.themeGone"));
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    if !SOUND_EXTS.contains(&ext.as_str()) {
        return Err(say("sound.notSound"));
    }
    let size = std::fs::metadata(path).map_err(|_| say("sound.cantOpen"))?.len();
    if size > MAX_SOUND_BYTES {
        let mb = format!("{:.1}", size as f64 / 1_048_576.0);
        return Err(t(lang, "sound.tooBig", &[("mb", Arg::Figures(mb))]));
    }
    let bytes = std::fs::read(path).map_err(|_| say("sound.cantOpen"))?;
    let probe = platform().probe_sound(&path.to_string_lossy()).ok_or_else(|| say("sound.cantMeasure"))?;
    // the native layer answers a code; it shows no words of its own
    match probe["error"].as_str() {
        Some("no-sound") => return Err(say("sound.noSound")),
        Some(_) => return Err(say("sound.unplayable")),
        None => {}
    }
    let ms = probe["ms"].as_u64().unwrap_or(0) as u32;
    if ms > MAX_SOUND_MS {
        let args = [("secs", ms.div_ceil(1000).into()), ("max", (MAX_SOUND_MS / 1000).into())];
        return Err(t(lang, "sound.tooLong", &args));
    }
    let name: String = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let sound = CustomSound {
        file: format!("{:016x}.{ext}", fnv(&bytes)),
        name: name.chars().take(120).collect(),
        ms: ms.max(1),
        loud_db: probe["loudDb"].as_f64().unwrap_or(-20.0),
        peak_db: probe["peakDb"].as_f64().unwrap_or(-1.0),
        matched: true,
    };
    let dir = dir(app).ok_or_else(|| say("sound.noFolder"))?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let to = dir.join(&sound.file);
    if !to.exists() {
        std::fs::write(&to, &bytes).map_err(|e| e.to_string())?;
    }
    edit(app, theme, |t| {
        t.sounds.insert(slot.to_string(), sound.clone());
        Ok(())
    })?;
    println!("[sounds] {theme}/{slot} = {} ({} ms, {:.1} dB)", sound.name, sound.ms, sound.loud_db);
    Ok(json!(sound))
}

/// Delete the files no theme uses any more (after every change to `soundThemes`, and at start-up).
pub fn tidy(app: &AppHandle) {
    let Some(dir) = dir(app) else { return };
    let used: Vec<String> = app
        .state::<AppState>()
        .settings()
        .sound_themes
        .iter()
        .flat_map(|t| t.sounds.values().map(|c| c.file.clone()))
        .collect();
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !used.contains(&name) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// FNV-1a, 64 bits: names a file by its content, so the same sound is kept once.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}
