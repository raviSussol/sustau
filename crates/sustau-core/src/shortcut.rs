//! APP-7: global shortcuts. A shortcut is stored as text, the modifiers then the key as the browser names the
//! physical key (`KeyboardEvent.code`): `"ctrl+alt+KeyB"`, `"cmd+shift+F5"`. The physical key is what macOS
//! registers (a Carbon virtual key code, the same on every layout), so a shortcut keeps working when the keyboard
//! layout changes; its label is the US one.
//!
//! The actions: `break` (take a break now), `pause` (pause until pressed again, or resume), `snooze5`, `panel`
//! (open the menu-bar panel) and `type:<id>` (start one of your break types, TYP-2).
//!
//! The four fixed actions have defaults ([`DEFAULTS`]); your break types have none. The settings keep only what you
//! changed: an action missing from them has its default, and `""` means you removed it ([`in_use`]).

use std::collections::BTreeMap;

use crate::i18n::Text;

/// Carbon modifier masks (`Events.h`): cmdKey, shiftKey, optionKey, controlKey.
pub const CMD: u32 = 0x0100;
pub const SHIFT: u32 = 0x0200;
pub const ALT: u32 = 0x0800;
pub const CTRL: u32 = 0x1000;

/// The fixed actions, in the order the General page lists them, with their names' catalogue keys.
pub const ACTIONS: &[(&str, &str)] = &[
    ("break", "shortcut.action.break"),
    ("pause", "shortcut.action.pause"),
    ("snooze5", "shortcut.action.snooze5"),
    ("panel", "shortcut.action.panel"),
];

/// What the fixed actions start with (decided 2026-12-06): ⌃⌥ and a letter, which window managers such as
/// Rectangle leave free (⌃⌥Space is macOS's input-source switch, so the panel has M).
pub const DEFAULTS: &[(&str, &str)] =
    &[("break", "ctrl+alt+KeyB"), ("pause", "ctrl+alt+KeyP"), ("snooze5", "ctrl+alt+KeyS"), ("panel", "ctrl+alt+KeyM")];

/// The shortcuts in effect: the defaults, then what you changed (`""` = removed).
pub fn in_use(changed: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = DEFAULTS.iter().map(|(a, k)| (a.to_string(), k.to_string())).collect();
    for (action, keys) in changed {
        out.insert(action.clone(), keys.clone());
    }
    out.retain(|_, keys| !keys.is_empty());
    out
}

/// A shortcut ready to register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    /// Carbon virtual key code (`kVK_…`).
    pub key_code: u32,
    /// Carbon modifier mask.
    pub mods: u32,
}

/// `KeyboardEvent.code` → (Carbon virtual key code, label). Escape is left out: the toast has it (PRE-1a).
#[rustfmt::skip]
const KEYS: &[(&str, u32, &str)] = &[
    ("KeyA", 0x00, "A"), ("KeyS", 0x01, "S"), ("KeyD", 0x02, "D"), ("KeyF", 0x03, "F"), ("KeyH", 0x04, "H"),
    ("KeyG", 0x05, "G"), ("KeyZ", 0x06, "Z"), ("KeyX", 0x07, "X"), ("KeyC", 0x08, "C"), ("KeyV", 0x09, "V"),
    ("KeyB", 0x0B, "B"), ("KeyQ", 0x0C, "Q"), ("KeyW", 0x0D, "W"), ("KeyE", 0x0E, "E"), ("KeyR", 0x0F, "R"),
    ("KeyY", 0x10, "Y"), ("KeyT", 0x11, "T"), ("Digit1", 0x12, "1"), ("Digit2", 0x13, "2"), ("Digit3", 0x14, "3"),
    ("Digit4", 0x15, "4"), ("Digit6", 0x16, "6"), ("Digit5", 0x17, "5"), ("Equal", 0x18, "="), ("Digit9", 0x19, "9"),
    ("Digit7", 0x1A, "7"), ("Minus", 0x1B, "-"), ("Digit8", 0x1C, "8"), ("Digit0", 0x1D, "0"),
    ("BracketRight", 0x1E, "]"), ("KeyO", 0x1F, "O"), ("KeyU", 0x20, "U"), ("BracketLeft", 0x21, "["),
    ("KeyI", 0x22, "I"), ("KeyP", 0x23, "P"), ("Enter", 0x24, "↩"), ("KeyL", 0x25, "L"), ("KeyJ", 0x26, "J"),
    ("Quote", 0x27, "'"), ("KeyK", 0x28, "K"), ("Semicolon", 0x29, ";"), ("Backslash", 0x2A, "\\"),
    ("Comma", 0x2B, ","), ("Slash", 0x2C, "/"), ("KeyN", 0x2D, "N"), ("KeyM", 0x2E, "M"), ("Period", 0x2F, "."),
    ("Tab", 0x30, "⇥"), ("Space", 0x31, "Space"), ("Backquote", 0x32, "`"), ("Backspace", 0x33, "⌫"),
    ("F17", 0x40, "F17"), ("F18", 0x4F, "F18"), ("F19", 0x50, "F19"), ("F20", 0x5A, "F20"), ("F5", 0x60, "F5"),
    ("F6", 0x61, "F6"), ("F7", 0x62, "F7"), ("F3", 0x63, "F3"), ("F8", 0x64, "F8"), ("F9", 0x65, "F9"),
    ("F11", 0x67, "F11"), ("F13", 0x69, "F13"), ("F16", 0x6A, "F16"), ("F14", 0x6B, "F14"), ("F10", 0x6D, "F10"),
    ("F12", 0x6F, "F12"), ("F15", 0x71, "F15"), ("F4", 0x76, "F4"), ("F2", 0x78, "F2"), ("F1", 0x7A, "F1"),
    ("ArrowLeft", 0x7B, "←"), ("ArrowRight", 0x7C, "→"), ("ArrowDown", 0x7D, "↓"), ("ArrowUp", 0x7E, "↑"),
];

/// Modifier names in the stored text, their masks and symbols, in macOS's display order.
const MODS: &[(&str, u32, &str)] = &[("ctrl", CTRL, "⌃"), ("alt", ALT, "⌥"), ("shift", SHIFT, "⇧"), ("cmd", CMD, "⌘")];

fn key(code: &str) -> Option<&'static (&'static str, u32, &'static str)> {
    KEYS.iter().find(|k| k.0 == code)
}

/// Parse a stored shortcut. It needs ⌘, ⌃ or ⌥ (⇧ alone would take a capital letter from your typing), except on
/// a function key, which may stand alone. Refused, it says why in words for the page (APP-11).
pub fn parse(text: &str) -> Result<Keys, Text> {
    let unreadable = || Text::new("shortcut.unreadable").arg("keys", label(text));
    let mut parts: Vec<&str> = text.split('+').collect();
    let code = parts.pop().filter(|c| !c.is_empty()).ok_or_else(unreadable)?;
    let &(_, key_code, label) = key(code).ok_or_else(unreadable)?;
    let mut mods = 0;
    for p in parts {
        let &(_, m, _) = MODS.iter().find(|m| m.0 == p).ok_or_else(unreadable)?;
        if mods & m != 0 {
            return Err(unreadable());
        }
        mods |= m;
    }
    let function_key = label.starts_with('F') && label.len() > 1;
    if mods & (CMD | CTRL | ALT) == 0 && !function_key {
        return Err(Text::new("shortcut.needsModifier"));
    }
    Ok(Keys { key_code, mods })
}

/// How a stored shortcut reads: `"ctrl+alt+KeyB"` → `"⌃⌥B"`. Unparsable text reads as itself.
pub fn label(text: &str) -> String {
    let Some(code) = text.rsplit('+').next() else { return text.into() };
    let Some(&(_, _, k)) = key(code) else { return text.into() };
    let mods = text.split('+').collect::<Vec<_>>();
    MODS.iter().filter(|m| mods.contains(&m.0)).map(|m| m.2).chain([k]).collect()
}

/// Every shortcut you changed is for an action that exists (`types`: the ids of your break types) and parses (or
/// is `""`, removed), and each keys are used once among those in effect.
pub fn validate(changed: &BTreeMap<String, String>, types: &[&str]) -> Result<(), Text> {
    for (action, text) in changed {
        if !is_action(action, types) {
            return Err(Text::new("shortcut.noAction").arg("action", action.as_str()));
        }
        if !text.is_empty() {
            parse(text)?;
        }
    }
    let map = in_use(changed);
    let mut seen: BTreeMap<Keys, &str> = BTreeMap::new();
    for (action, text) in &map {
        let keys = parse(text)?;
        if let Some(other) = seen.insert(keys, action) {
            let what: crate::i18n::Arg = match ACTIONS.iter().find(|a| a.0 == other) {
                Some(a) => Text::new(a.1).into(),
                None => name(other, &[]).into(),
            };
            return Err(Text::new("shortcut.taken").arg("keys", label(text)).arg("action", what));
        }
    }
    Ok(())
}

/// The action exists: one of [`ACTIONS`], or `type:<id>` of one of your break types.
pub fn is_action(action: &str, types: &[&str]) -> bool {
    ACTIONS.iter().any(|a| a.0 == action) || action.strip_prefix("type:").is_some_and(|id| types.contains(&id))
}

/// The action's name (a break type's own name comes from `types` as `(id, name)`).
pub fn name(action: &str, types: &[(&str, &str)]) -> String {
    if let Some(a) = ACTIONS.iter().find(|a| a.0 == action) {
        return Text::new(a.1).to_string();
    }
    let id = action.strip_prefix("type:").unwrap_or(action);
    types.iter().find(|t| t.0 == id).map_or_else(|| id.to_string(), |t| t.1.to_string())
}

impl PartialOrd for Keys {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Keys {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.key_code, self.mods).cmp(&(other.key_code, other.mods))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Proves APP-7 AC1.
    #[test]
    fn shortcuts_parse_to_carbon_codes_and_read_like_macos() {
        assert_eq!(parse("ctrl+alt+KeyB"), Ok(Keys { key_code: 0x0B, mods: CTRL | ALT }));
        assert_eq!(parse("cmd+shift+Digit5"), Ok(Keys { key_code: 0x17, mods: CMD | SHIFT }));
        assert_eq!(parse("F5"), Ok(Keys { key_code: 0x60, mods: 0 }), "a function key may stand alone");
        assert_eq!(label("cmd+shift+ctrl+alt+Space"), "⌃⌥⇧⌘Space", "macOS order whatever the text's");
        assert_eq!(label("alt+ArrowLeft"), "⌥←");
        assert_eq!(label("nonsense"), "nonsense");
    }

    /// Proves APP-7 AC2.
    #[test]
    fn a_shortcut_needs_a_real_modifier_and_a_known_key() {
        assert!(parse("KeyB").is_err(), "a bare letter would fire while typing");
        assert!(parse("shift+KeyB").is_err(), "⇧ alone too");
        assert!(parse("cmd+Escape").is_err(), "Escape belongs to the toast");
        assert!(parse("ctrl+KeyÆ").is_err());
        assert!(parse("hyper+KeyB").is_err());
        assert!(parse("ctrl+ctrl+KeyB").is_err());
        assert!(parse("ctrl+").is_err() && parse("").is_err());
    }

    /// Proves APP-7 AC3.
    #[test]
    fn each_shortcut_is_used_once_for_an_action_that_exists() {
        let m = |pairs: &[(&str, &str)]| pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let types = ["lunch", "walk"];
        assert!(validate(&m(&[("break", "ctrl+alt+KeyB"), ("type:lunch", "ctrl+alt+KeyL")]), &types).is_ok());
        let dup = validate(&m(&[("break", "cmd+KeyB"), ("pause", "cmd+KeyB")]), &types);
        assert!(dup.unwrap_err().to_string().contains("already"));
        let dup = validate(&m(&[("type:lunch", "alt+ctrl+KeyB")]), &types);
        assert!(
            dup.unwrap_err().to_string().contains("Take a break now"),
            "a default counts, in any order of modifiers"
        );
        assert!(validate(&m(&[("break", ""), ("type:lunch", "ctrl+alt+KeyB")]), &types).is_ok(), "once it's removed");
        assert!(validate(&m(&[("type:gone", "ctrl+alt+KeyG")]), &types).is_err());
        assert!(validate(&m(&[("reboot", "ctrl+alt+KeyR")]), &types).is_err());
        assert_eq!(name("type:walk", &[("walk", "Walk")]), "Walk");
        assert_eq!(name("snooze5", &[]), "Snooze 5 minutes");
    }

    /// Proves APP-7 AC4.
    #[test]
    fn the_fixed_actions_have_defaults_you_can_change_or_remove() {
        let m = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
        };
        let labels =
            |x: &BTreeMap<String, String>| x.iter().map(|(a, k)| format!("{a} {}", label(k))).collect::<Vec<_>>();
        assert_eq!(labels(&in_use(&m(&[]))), ["break ⌃⌥B", "panel ⌃⌥M", "pause ⌃⌥P", "snooze5 ⌃⌥S"]);
        let changed = m(&[("break", "cmd+shift+KeyB"), ("panel", ""), ("type:walk", "ctrl+alt+KeyW")]);
        assert_eq!(labels(&in_use(&changed)), ["break ⇧⌘B", "pause ⌃⌥P", "snooze5 ⌃⌥S", "type:walk ⌃⌥W"]);
        assert!(validate(&m(&[]), &[]).is_ok(), "the defaults never clash with each other");
    }
}
