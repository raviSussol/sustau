//! macOS: calls into the Swift package (`native/SustauMac`, C ABI exported with `@_cdecl`).

use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::{InputAges, NativeEvent, Platform, Surface};

unsafe extern "C" {
    fn sm_init(cb: extern "C" fn(*const c_char));
    safe fn sm_start_smart();
    safe fn sm_since_key_ms() -> i64;
    safe fn sm_since_mouse_up_ms() -> i64;
    safe fn sm_mouse_down() -> bool;
    fn sm_choose_app(words: *const c_char) -> *mut c_char;
    safe fn sm_start_signals();
    safe fn sm_idle_ms() -> i64;
    safe fn sm_mono_ms() -> i64;
    fn sm_adopt_webview(webview: *mut c_void, kind: i32, index: i32, width: f64, height: f64);
    fn sm_show(kind: i32, opts: *const c_char);
    safe fn sm_hide(kind: i32);
    safe fn sm_resign_active();
    safe fn sm_lock_capability();
    safe fn sm_lock_screen();
    safe fn sm_keep_awake(on: bool);
    fn sm_play_sound(bytes: *const u8, len: isize, volume: f64);
    fn sm_choose_sound(words: *const c_char) -> *mut c_char;
    fn sm_probe_sound(path: *const c_char) -> *mut c_char;
    fn sm_free(p: *mut c_char);
    safe fn sm_login_item() -> *mut c_char;
    safe fn sm_set_login_item(on: bool) -> *mut c_char;
    safe fn sm_open_login_items();
    fn sm_set_shortcuts(json: *const c_char) -> *mut c_char;
    fn sm_announce(text: *const c_char);
    fn sm_open_url(url: *const c_char);
    safe fn sm_os_version() -> *mut c_char;
    safe fn sm_preferred_language() -> *mut c_char;
    fn sm_check_release(url: *const c_char, user_agent: *const c_char);
    fn sm_install_update(json: *const c_char);
    safe fn sm_relaunch() -> *mut c_char;
    safe fn sm_watch_power(on: bool);
}

/// Take a string Swift made with `strdup`.
fn take(p: *mut c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated string from Swift's strdup, freed once here.
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    unsafe { sm_free(p) };
    Some(s)
}

static HANDLER: OnceLock<fn(NativeEvent)> = OnceLock::new();

/// Called by Swift (any thread) with a JSON string it owns for the duration of the call.
extern "C" fn on_native(json: *const c_char) {
    if json.is_null() {
        return;
    }
    // SAFETY: Swift passes a valid NUL-terminated string that outlives this call.
    let text = unsafe { CStr::from_ptr(json) }.to_string_lossy();
    let (Some(handler), Some(event)) = (HANDLER.get(), NativeEvent::parse(&text)) else { return };
    // Never unwind into Swift.
    let _ = std::panic::catch_unwind(|| handler(event));
}

pub struct Mac;

impl Platform for Mac {
    fn init(&self, on_event: fn(NativeEvent)) {
        if HANDLER.set(on_event).is_ok() {
            // SAFETY: `on_native` matches the C callback signature Swift expects and lives forever.
            unsafe { sm_init(on_native) }
        }
    }

    unsafe fn adopt(&self, webview: *mut c_void, surface: Surface, index: i32, width: f64, height: f64) {
        // SAFETY: the caller guarantees a live WKWebView pointer on the main thread.
        unsafe { sm_adopt_webview(webview, surface as i32, index, width, height) }
    }

    fn show(&self, surface: Surface, opts: &Value) {
        let json = CString::new(opts.to_string()).unwrap_or_default();
        // SAFETY: Swift copies the string before returning.
        unsafe { sm_show(surface as i32, json.as_ptr()) }
    }

    fn hide(&self, surface: Surface) {
        sm_hide(surface as i32)
    }
    fn keep_awake(&self, on: bool) {
        sm_keep_awake(on)
    }
    fn play_sound(&self, wav: &[u8], volume: f64) {
        // SAFETY: Swift copies the bytes before returning.
        unsafe { sm_play_sound(wav.as_ptr(), wav.len() as isize, volume) }
    }
    fn choose_sound_file(&self, words: &Value) -> Option<String> {
        let words = CString::new(words.to_string()).unwrap_or_default();
        // SAFETY: Swift copies the string before returning.
        take(unsafe { sm_choose_sound(words.as_ptr()) })
    }
    fn probe_sound(&self, path: &str) -> Option<Value> {
        let path = CString::new(path).ok()?;
        // SAFETY: Swift reads the path before returning.
        take(unsafe { sm_probe_sound(path.as_ptr()) }).and_then(|t| serde_json::from_str(&t).ok())
    }
    fn resign_active(&self) {
        sm_resign_active()
    }
    fn start_smart(&self) {
        sm_start_smart()
    }
    fn choose_app(&self, words: &Value) -> Option<Value> {
        let words = CString::new(words.to_string()).unwrap_or_default();
        // SAFETY: Swift copies the string before returning.
        take(unsafe { sm_choose_app(words.as_ptr()) }).and_then(|t| serde_json::from_str(&t).ok())
    }
    fn input_ages(&self) -> InputAges {
        InputAges { key_ms: sm_since_key_ms(), mouse_up_ms: sm_since_mouse_up_ms(), mouse_down: sm_mouse_down() }
    }
    fn start_signals(&self) {
        sm_start_signals()
    }
    fn idle_ms(&self) -> i64 {
        sm_idle_ms()
    }
    fn mono_ms(&self) -> i64 {
        sm_mono_ms()
    }
    fn lock_capability(&self) {
        sm_lock_capability()
    }
    fn lock_screen(&self) {
        sm_lock_screen()
    }
    fn login_item(&self) -> Option<Value> {
        take(sm_login_item()).and_then(|t| serde_json::from_str(&t).ok())
    }
    fn set_login_item(&self, on: bool) -> Option<Value> {
        take(sm_set_login_item(on)).and_then(|t| serde_json::from_str(&t).ok())
    }
    fn open_login_items(&self) {
        sm_open_login_items()
    }
    fn set_shortcuts(&self, shortcuts: &Value) -> Value {
        let json = CString::new(shortcuts.to_string()).unwrap_or_default();
        // SAFETY: Swift parses the string before returning.
        take(unsafe { sm_set_shortcuts(json.as_ptr()) }).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    fn announce(&self, text: &str) {
        let Ok(text) = CString::new(text) else { return };
        // SAFETY: Swift copies the string before returning.
        unsafe { sm_announce(text.as_ptr()) }
    }
    fn open_url(&self, url: &str) {
        if !url.starts_with("https://") {
            return;
        }
        let Ok(url) = CString::new(url) else { return };
        // SAFETY: Swift copies the string before returning.
        unsafe { sm_open_url(url.as_ptr()) }
    }
    fn os_version(&self) -> Option<String> {
        take(sm_os_version())
    }
    fn preferred_language(&self) -> Option<String> {
        take(sm_preferred_language())
    }
    fn check_release(&self, url: &str, user_agent: &str) {
        let (Ok(url), Ok(user_agent)) = (CString::new(url), CString::new(user_agent)) else { return };
        // SAFETY: Swift copies both strings before returning.
        unsafe { sm_check_release(url.as_ptr(), user_agent.as_ptr()) }
    }
    fn install_update(&self, request: &Value) {
        let Ok(json) = CString::new(request.to_string()) else { return };
        // SAFETY: Swift copies the string before returning.
        unsafe { sm_install_update(json.as_ptr()) }
    }
    fn relaunch(&self) -> Value {
        take(sm_relaunch()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({ "error": "swap" }))
    }
    fn watch_power(&self, on: bool) {
        sm_watch_power(on)
    }
}
