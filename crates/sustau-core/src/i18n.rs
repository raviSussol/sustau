//! APP-11: sustau's words, from one catalogue per language (`locales/*.json`, specs/design/languages.md). The pages
//! read the same files through `src/lib/i18n.ts`; this puts into words what Rust builds (the menu-bar menu, Activity's
//! insights) and the engine's [`Text`]s, which carry a key and arguments rather than words.

use std::collections::HashMap;
use std::fmt::Write;
use std::sync::OnceLock;

use serde::Serialize;
use serde_json::Value;

use crate::settings::Language;

/// The language in use, as the shell resolved it, with the digits it writes numbers in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lang {
    #[default]
    En,
    /// नेपाली, in Devanagari digits (०–९) or 0–9 (*Devanagari digits*, on by default).
    Ne(Digits),
    /// The test language: English, every string marked `⟦…⟧` and padded a third longer, so a string that wasn't
    /// moved into the catalogue shows unmarked, and one that won't fit a longer translation shows cut off.
    Qps,
}

/// The digits a language writes numbers in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Digits {
    #[default]
    Latin,
    Deva,
}

impl Digits {
    pub fn code(self) -> &'static str {
        match self {
            Digits::Latin => "latin",
            Digits::Deva => "deva",
        }
    }
}

impl Lang {
    /// नेपाली with Devanagari digits or not.
    pub fn ne(deva: bool) -> Lang {
        Lang::Ne(if deva { Digits::Deva } else { Digits::Latin })
    }

    /// As the pages get it (`language`).
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ne(_) => "ne",
            Lang::Qps => "qps",
        }
    }

    /// The digits it writes numbers in: Devanagari only in नेपाली with *Devanagari digits* on.
    pub fn digits(self) -> Digits {
        match self {
            Lang::Ne(d) => d,
            _ => Digits::Latin,
        }
    }

    /// A language's code (`ne` with Devanagari digits, the default).
    pub fn parse(code: &str) -> Option<Lang> {
        match code {
            "en" => Some(Lang::En),
            "ne" => Some(Lang::Ne(Digits::Deva)),
            "qps" => Some(Lang::Qps),
            _ => None,
        }
    }

    /// The catalogue this language reads.
    fn catalogue(self) -> &'static Catalogue {
        static EN: OnceLock<Catalogue> = OnceLock::new();
        static NE: OnceLock<Catalogue> = OnceLock::new();
        match self {
            Lang::En | Lang::Qps => EN.get_or_init(|| Catalogue::parse(EN_JSON)),
            Lang::Ne(_) => NE.get_or_init(|| Catalogue::parse(NE_JSON)),
        }
    }
}

/// APP-11: the language in use: the setting, and for *Follow macOS* the first of macOS's preferred languages
/// (`ne`, `ne-NP`, … mean नेपाली; anything else, or none, English). `deva`: *Devanagari digits*.
pub fn resolve(language: Language, deva: bool, preferred: Option<&str>) -> Lang {
    let ne = match language {
        Language::En => false,
        Language::Ne => true,
        Language::System => preferred.is_some_and(|p| p == "ne" || p.starts_with("ne-") || p.starts_with("ne_")),
    };
    if ne { Lang::ne(deva) } else { Lang::En }
}

/// The English catalogue, the source.
pub const EN_JSON: &str = include_str!("../../../locales/en.json");
/// नेपाली.
pub const NE_JSON: &str = include_str!("../../../locales/ne.json");

/// A catalogue: key → a string, plural forms (`{one, other}`) or a list.
pub struct Catalogue(HashMap<String, Value>);

impl Catalogue {
    pub fn parse(json: &str) -> Catalogue {
        Catalogue(serde_json::from_str(json).expect("locales/*.json is a JSON object (checked by the tests)"))
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }
}

/// An argument to a string: a count or a number (written in the language's digits), or text put in as is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Arg {
    Num(i64),
    /// Figures that aren't a plain count ("13:05", "1.2"), written in the language's digits.
    Figures(String),
    Str(String),
    /// Text of its own, put into words in the same language (a hold's label inside the menu's line).
    Text(Box<Text>),
}

impl From<i64> for Arg {
    fn from(n: i64) -> Arg {
        Arg::Num(n)
    }
}
impl From<i32> for Arg {
    fn from(n: i32) -> Arg {
        Arg::Num(i64::from(n))
    }
}
impl From<u32> for Arg {
    fn from(n: u32) -> Arg {
        Arg::Num(i64::from(n))
    }
}
impl From<&str> for Arg {
    fn from(s: &str) -> Arg {
        Arg::Str(s.to_string())
    }
}
impl From<String> for Arg {
    fn from(s: String) -> Arg {
        Arg::Str(s)
    }
}
impl From<Text> for Arg {
    fn from(t: Text) -> Arg {
        Arg::Text(Box::new(t))
    }
}

/// Words not yet put into a language: a catalogue key and its arguments. The engine builds these (it can't know the
/// language in use, which depends on macOS); the shell renders them before anything leaves Rust.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Text {
    pub key: &'static str,
    pub args: Vec<(&'static str, Arg)>,
}

impl Text {
    pub fn new(key: &'static str) -> Text {
        Text { key, args: vec![] }
    }

    pub fn arg(mut self, name: &'static str, value: impl Into<Arg>) -> Text {
        self.args.push((name, value.into()));
        self
    }

    pub fn render(&self, lang: Lang) -> String {
        let args: Vec<(&str, String)> = self.args.iter().map(|(k, v)| (*k, v.render(lang))).collect();
        let count = self.args.iter().find_map(|(k, v)| match v {
            Arg::Num(n) if *k == "n" => Some(*n),
            _ => None,
        });
        fill(lang, self.key, count, &args)
    }
}

/// In English, for logs, the simulator and tests; what people see is rendered in the language in use.
impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.render(Lang::En))
    }
}

/// `key` in `lang`, with its arguments: `t(lang, "break.skipIn", &[("secs", 3.into())])`.
pub fn t(lang: Lang, key: &'static str, args: &[(&'static str, Arg)]) -> String {
    Text { key, args: args.to_vec() }.render(lang)
}

/// A list from the catalogue (the built-in break messages), each item in `lang`.
pub fn list(lang: Lang, key: &str) -> Vec<String> {
    match lang.catalogue().get(key) {
        Some(Value::Array(items)) => {
            items.iter().filter_map(Value::as_str).map(|s| mark(lang, &digits(lang, s))).collect()
        }
        _ => vec![],
    }
}

/// A number in the language's digits.
pub fn num(lang: Lang, n: i64) -> String {
    digits(lang, &n.to_string())
}

/// Text with figures in it ("13:05", "64%"), its digits in the language's. A figure touching a Latin letter is part
/// of a name or a typed example (MP3, F5, `1.5h`) and stays as it is.
pub fn digits(lang: Lang, s: &str) -> String {
    if lang.digits() == Digits::Latin {
        return s.to_string();
    }
    let cs: Vec<char> = s.chars().collect();
    let latin = |c: Option<&char>| c.is_some_and(char::is_ascii_alphabetic);
    let mut out = String::with_capacity(s.len() * 3);
    let mut i = 0;
    while i < cs.len() {
        if !cs[i].is_ascii_digit() {
            out.push(cs[i]);
            i += 1;
            continue;
        }
        // a figure: digits, and `.` or `:` between digits
        let mut end = i + 1;
        while end < cs.len()
            && (cs[end].is_ascii_digit()
                || (matches!(cs[end], '.' | ':') && cs.get(end + 1).is_some_and(char::is_ascii_digit)))
        {
            end += 1;
        }
        let named = latin(i.checked_sub(1).and_then(|j| cs.get(j))) || latin(cs.get(end));
        out.extend(cs[i..end].iter().map(|&c| if named { c } else { deva(c) }));
        i = end;
    }
    out
}

/// 0–9 → ०–९; anything else as it is.
fn deva(c: char) -> char {
    match c.to_digit(10) {
        Some(d) => char::from_u32(0x0966 + d).unwrap_or(c),
        None => c,
    }
}

/// A built-in break type's or check-in's name: the catalogue's, in the language in use, while it's still the English
/// one the settings file keeps; once renamed, what you typed (APP-11). `id` `None` is a custom break.
pub fn builtin_name(id: Option<&str>, name: &str) -> Arg {
    let key = match id {
        None => return Text::new("builtin.custom").into(),
        Some("lunch") => "builtin.type.lunch",
        Some("walk") => "builtin.type.walk",
        Some("coffee") => "builtin.type.coffee",
        Some("stepping-out") => "builtin.type.stepping-out",
        Some("blink") => "builtin.checkIn.blink",
        Some("posture") => "builtin.checkIn.posture",
        Some(_) => return Arg::Str(name.to_string()),
    };
    if Lang::En.catalogue().get(key).and_then(Value::as_str) == Some(name) {
        Text::new(key).into()
    } else {
        Arg::Str(name.to_string())
    }
}

impl Arg {
    /// On its own, in `lang` (a name that may be built in).
    pub fn render(&self, lang: Lang) -> String {
        match self {
            Arg::Num(n) => num(lang, *n),
            Arg::Figures(s) => digits(lang, s),
            Arg::Str(s) => s.clone(),
            Arg::Text(t) => t.render(lang),
        }
    }
}

fn fill(lang: Lang, key: &str, count: Option<i64>, args: &[(&str, String)]) -> String {
    let pattern = match lang.catalogue().get(key) {
        Some(Value::String(s)) => s.as_str(),
        // CLDR's plural forms for English (and Nepali): `one` for 1, `other` for the rest
        Some(Value::Object(forms)) => {
            let form = if count == Some(1) { "one" } else { "other" };
            forms.get(form).or_else(|| forms.get("other")).and_then(Value::as_str).unwrap_or(key)
        }
        _ => key, // a missing key shows itself; the tests make sure there are none
    };
    // the catalogue's own figures in the language's digits; the arguments come already written (what you typed, as is)
    let mut out = digits(lang, pattern);
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    mark(lang, &out)
}

/// The test language's mark: `⟦text~~~~⟧`, a third longer.
fn mark(lang: Lang, s: &str) -> String {
    if lang != Lang::Qps {
        return s.to_string();
    }
    let pad = s.chars().count().div_ceil(3);
    let mut out = String::with_capacity(s.len() + pad + 6);
    let _ = write!(out, "⟦{s}{}⟧", "~".repeat(pad));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key Rust uses, as a literal in the code: `Text::new("…")` and `t(lang, "…", …)`.
    /// Every string literal in the Rust sources that reads as a catalogue key: dotted, and starting with one of
    /// the catalogue's own first parts (`reason.`, `menu.`, …), whatever function it is handed to.
    fn keys_used_in_rust() -> Vec<String> {
        let en = Lang::En.catalogue();
        let parts: std::collections::BTreeSet<&str> =
            en.keys().filter_map(|k| k.split_once('.').map(|(a, _)| a)).collect();
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let mut files = vec![];
        for dir in ["crates/sustau-core/src", "src-tauri/src"] {
            collect(&format!("{root}/{dir}"), &mut files);
        }
        let mut keys = vec![];
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            for lit in text.split('"').skip(1).step_by(2) {
                let keyish = lit.contains('.') && lit.chars().all(|c| c.is_ascii_alphanumeric() || c == '.');
                if keyish && lit.split_once('.').is_some_and(|(a, b)| parts.contains(a) && !b.is_empty()) {
                    keys.push(lit.to_string());
                }
            }
        }
        keys
    }

    fn collect(dir: &str, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                collect(p.to_str().unwrap(), out);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("i18n.rs") {
                out.push(p.to_str().unwrap().to_string());
            }
        }
    }

    /// Proves APP-11 AC1 (Rust's side: every key it uses is in the catalogue).
    #[test]
    fn every_key_rust_uses_is_in_the_catalogue() {
        let en = Lang::En.catalogue();
        let used = keys_used_in_rust();
        assert!(!used.is_empty());
        let missing: Vec<_> = used.iter().filter(|k| en.get(k).is_none()).collect();
        assert!(missing.is_empty(), "keys used in Rust but not in locales/en.json: {missing:?}");
    }

    /// Proves APP-11 AC2.
    #[test]
    fn follow_macos_picks_nepali_only_when_it_comes_first() {
        let follow = |p| resolve(Language::System, true, p);
        assert_eq!(follow(Some("ne-NP")), Lang::Ne(Digits::Deva));
        assert_eq!(follow(Some("ne")), Lang::Ne(Digits::Deva));
        assert_eq!(follow(Some("en-GB")), Lang::En);
        assert_eq!(follow(Some("new")), Lang::En, "not a prefix of another tag");
        assert_eq!(follow(None), Lang::En);
        assert_eq!(resolve(Language::Ne, false, Some("en-US")), Lang::Ne(Digits::Latin), "chosen, whatever macOS says");
        assert_eq!(resolve(Language::En, true, Some("ne-NP")), Lang::En);
    }

    /// Proves APP-11 AC5 (Rust's side).
    #[test]
    fn nepali_writes_devanagari_digits_unless_turned_off() {
        let skip = Text::new("reason.skipUnlocksIn").arg("secs", 15);
        assert!(skip.render(Lang::ne(true)).contains("१५"), "{}", skip.render(Lang::ne(true)));
        assert!(skip.render(Lang::ne(false)).contains("15"));
        assert_eq!(digits(Lang::ne(true), "12:45, 64%"), "१२:४५, ६४%");
        assert_eq!(digits(Lang::En, "12:45"), "12:45");
        assert_eq!(
            digits(Lang::ne(true), "5 MB (MP3 वा M4A), F5, 1.5h"),
            "५ MB (MP3 वा M4A), F5, 1.5h",
            "names keep theirs"
        );
        // what you typed keeps its digits
        let named = Text::new("menu.typeItem").arg("name", "Break 2").arg("length", 5);
        assert!(named.render(Lang::ne(true)).contains("Break 2"));
    }

    #[test]
    fn renders_placeholders_plurals_lists_and_the_test_language() {
        // the catalogue's own entries, so the test reads the real file
        let skip = Text::new("reason.skipUnlocksIn").arg("secs", 3);
        assert_eq!(skip.render(Lang::En), "Skip unlocks in 3s");
        assert_eq!(skip.render(Lang::Qps), format!("⟦Skip unlocks in 3s{}⟧", "~".repeat(6)));
        assert_eq!(t(Lang::En, "time.minutes", &[("n", 1.into())]), "1 minute");
        assert_eq!(t(Lang::En, "time.minutes", &[("n", 5.into())]), "5 minutes");
        assert_eq!(list(Lang::En, "builtin.messages.short").len(), 8);
        // a text inside a text, rendered in the same language
        let held = Text::new("menu.breakWaiting").arg("reason", Text::new("hold.microphone"));
        assert_eq!(held.render(Lang::En), "Break waiting · Microphone in use");
    }
}
