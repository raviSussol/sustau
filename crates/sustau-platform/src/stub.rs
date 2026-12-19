//! Other OSes until their native layer exists (Windows: M8). Everything is a no-op.

use std::ffi::c_void;
use std::sync::OnceLock;
use std::time::Instant;

use serde_json::Value;

use crate::{InputAges, NativeEvent, Platform, Surface};

pub struct Stub;

impl Platform for Stub {
    fn init(&self, _on_event: fn(NativeEvent)) {}
    unsafe fn adopt(&self, _webview: *mut c_void, _surface: Surface, _index: i32, _width: f64, _height: f64) {}
    fn show(&self, _surface: Surface, _opts: &Value) {}
    fn hide(&self, _surface: Surface) {}
    fn keep_awake(&self, _on: bool) {}
    fn play_sound(&self, _wav: &[u8], _volume: f64) {}
    fn choose_sound_file(&self, _words: &Value) -> Option<String> {
        None
    }
    fn probe_sound(&self, _path: &str) -> Option<Value> {
        None
    }
    fn resign_active(&self) {}
    fn start_smart(&self) {}
    fn choose_app(&self, _words: &Value) -> Option<Value> {
        None
    }
    fn input_ages(&self) -> InputAges {
        InputAges { key_ms: i64::MAX, mouse_up_ms: i64::MAX, mouse_down: false }
    }
    fn start_signals(&self) {}
    fn idle_ms(&self) -> i64 {
        0
    }
    fn mono_ms(&self) -> i64 {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_millis() as i64
    }
    fn lock_capability(&self) {}
    fn lock_screen(&self) {}
    fn login_item(&self) -> Option<Value> {
        None
    }
    fn set_login_item(&self, _on: bool) -> Option<Value> {
        None
    }
    fn open_login_items(&self) {}
    fn set_shortcuts(&self, _shortcuts: &Value) -> Value {
        Value::Array(vec![])
    }
    fn announce(&self, _text: &str) {}
    fn open_url(&self, _url: &str) {}
    fn os_version(&self) -> Option<String> {
        None
    }
    fn preferred_language(&self) -> Option<String> {
        None
    }
    fn check_release(&self, _url: &str, _user_agent: &str) {}
    fn install_update(&self, _request: &Value) {}
    fn relaunch(&self) -> Value {
        serde_json::json!({ "error": "swap" })
    }
    fn watch_power(&self, _on: bool) {}
}
