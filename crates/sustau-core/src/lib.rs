//! sustau core: everything that decides *what* happens, with no Tauri and no OS APIs.
//!
//! - [`settings`]: the user's settings (typed, serde, defaults from `specs/product/`).
//! - [`history`]: the local SQLite history (segments, events, kv) and the stats read from it.
//! - [`time`]: local-day arithmetic (a day starts at 04:00) and human formatting.
//! - [`engine`]: the break engine, a pure state machine (`Engine::reduce`), and a simulator for it.
//! - [`sound`]: the break sounds, synthesised (no recorded audio ships).
//! - [`smart`]: Smart Pause, what the native layer observed → holds (mic delays, exclusions, video, apps, typing).
//! - [`checkin`]: check-ins (blink, sit up tall, your own), small wordless nudges between breaks.
//! - [`messages`]: where each list of break messages is up to (BRK-3).
//! - [`links`]: the Help menu's and About's links, built from the repository's address and the version.
//! - [`update`]: hearing about new versions: when a check is due, what GitHub said, what's been told.
//! - [`battery`]: what the break screen shows of the battery (BRK-13).
//! - [`i18n`]: sustau's words, from one catalogue per language (APP-11).

pub mod battery;
pub mod checkin;
pub mod engine;
pub mod history;
pub mod i18n;
pub mod links;
pub mod messages;
pub mod settings;
pub mod shortcut;
pub mod smart;
pub mod sound;
pub mod time;
pub mod update;

pub use engine::{Effect, Engine, Input, Intent, Now};
pub use history::History;
pub use settings::Settings;
