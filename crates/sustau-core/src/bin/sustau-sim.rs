//! Replay a scenario through the engine and print the timeline (specs/design/testing.md), for tuning the rules.
//!
//! ```text
//! cargo run -p sustau-core --bin sustau-sim                  # the built-in 2-hour morning
//! cargo run -p sustau-core --bin sustau-sim -- my.json       # your own scenario
//! cargo run -p sustau-core --bin sustau-sim -- --example     # print the built-in scenario as a template
//! ```
//!
//! A scenario is JSON: an optional `start` ("2026-03-10T09:00:00", local), optional `settings` (the UI's
//! camelCase keys, e.g. `{"shortEverySecs": 1500}`), and `steps`, each one of:
//!
//! | step | meaning |
//! |---|---|
//! | `{"work": "22m"}` | at the computer (durations: `45s`, `22m`, `1h30m`, or seconds) |
//! | `{"away": "4m"}` | no input |
//! | `{"sleep": "30m"}` / `{"lock": "2m"}` | the Mac sleeps / the screen is locked |
//! | `{"workTo": "11:00"}` | work until a clock time |
//! | `{"until": "break" \| "end" \| "toast", "max": "1h"}` | work until that happens |
//! | `{"hold": ["mic:zoom.us", "video:Safari"]}` | the current Smart Pause holds (`[]` clears) |
//! | `{"typing": true}` / `{"hover": true}` | typing / the heads-up hovered |
//! | `{"user": "skip"}` | an intent: `start`, `start-long`, `custom:120`, `type:lunch`, `cancel`, `snooze:5`, `skip`, `end-early`, `done`, `pause:15`, `pause:tomorrow`, `pause`, `resume`, `dismiss`, `undo`, `lock`, `later:lunch`, `skip-today:lunch`, `yes:lunch` (or an intent object) |
//! | `{"note": "text"}` | a comment line in the timeline |

use std::collections::BTreeSet;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use serde_json::{Value, json};
use sustau_core::Settings;
use sustau_core::engine::sim::Sim;
use sustau_core::engine::{Effect, End, Hold, Input, Intent, MIN, PauseFor, Record, SEC};
use sustau_core::history::{Outcome, Segment};
use sustau_core::smart::AppRef;

const EXAMPLE: &str = r#"{
  "start": "2026-03-10T09:00:00",
  "settings": {},
  "steps": [
    {"note": "A morning at the desk"},
    {"work": "22m"},
    {"away": "45s", "note": "a sip of coffee: too short to matter"},
    {"work": "8m"},
    {"away": "90s", "note": "a quick question at the next desk: not counted, no welcome back"},
    {"work": "2m"},
    {"hold": ["mic:zoom.us"], "note": "a Zoom call starts"},
    {"work": "25m"},
    {"hold": [], "note": "the call ends"},
    {"until": "break"},
    {"user": "skip", "note": "tries to skip at once"},
    {"work": "6s"},
    {"user": "skip"},
    {"work": "12m"},
    {"away": "4m", "note": "makes a tea"},
    {"until": "toast"},
    {"user": "snooze:5"},
    {"until": "break"},
    {"user": "lock", "note": "locks the screen and stretches"},
    {"lock": "5m30s"},
    {"work": "8m"},
    {"user": "pause:15", "note": "focused writing: pause for 15 min"},
    {"workTo": "11:00"}
  ]
}"#;

fn main() {
    let arg = std::env::args().nth(1);
    if arg.as_deref() == Some("--example") {
        println!("{EXAMPLE}");
        return;
    }
    let text = match &arg {
        Some(path) => std::fs::read_to_string(path).unwrap_or_else(|e| fail(&format!("can't read {path}: {e}"))),
        None => EXAMPLE.to_string(),
    };
    let scenario: Value = serde_json::from_str(&text).unwrap_or_else(|e| fail(&format!("bad JSON: {e}")));
    run(&scenario);
}

fn fail(msg: &str) -> ! {
    eprintln!("sustau-sim: {msg}");
    std::process::exit(2)
}

fn run(sc: &Value) {
    let mut settings = Settings::default();
    if let Some(obj) = sc["settings"].as_object() {
        for (k, v) in obj {
            settings.set(k, v.clone()).unwrap_or_else(|e| fail(&e));
        }
    }
    let start = match sc["start"].as_str() {
        Some(s) => {
            NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").unwrap_or_else(|e| fail(&format!("start: {e}")))
        }
        None => NaiveDate::from_ymd_opt(2026, 3, 10).and_then(|d| d.and_hms_opt(9, 0, 0)).expect("valid"),
    };
    println!(
        "sustau-sim · {} · every {} s, {} s short, long {} s every {}{} · {:?}, skip hold {} s\n",
        start.format("%a %-d %b %Y"),
        settings.short_every_secs,
        settings.short_for_secs,
        settings.long_for_secs,
        settings.long_every,
        if settings.long_on { "" } else { " (off)" },
        settings.strictness,
        settings.skip_hold,
    );

    let mut sim = Sim::at(settings, start);
    let mut notes: Vec<(i64, String)> = vec![];
    for (i, step) in sc["steps"].as_array().into_iter().flatten().enumerate() {
        let here = |what: &str| format!("step {}: {what}", i + 1);
        if let Some(n) = step["note"].as_str() {
            notes.push((sim.t(), n.to_string()));
        }
        if let Some(d) = step.get("work") {
            sim.work(ms(d).unwrap_or_else(|| fail(&here("bad duration"))));
        } else if let Some(d) = step.get("away") {
            sim.away(ms(d).unwrap_or_else(|| fail(&here("bad duration"))));
        } else if let Some(d) = step.get("sleep") {
            sim.sleep(ms(d).unwrap_or_else(|| fail(&here("bad duration"))));
        } else if let Some(d) = step.get("lock") {
            sim.locked(ms(d).unwrap_or_else(|| fail(&here("bad duration"))));
        } else if let Some(t) = step["workTo"].as_str() {
            let to = NaiveTime::parse_from_str(t, "%H:%M").unwrap_or_else(|_| fail(&here("workTo wants HH:MM")));
            let left = (to - sim.now.local.time()).num_milliseconds();
            if left < 0 {
                notes.push((sim.t(), format!("(already past {t})")));
            }
            sim.work(left.max(0));
        } else if let Some(what) = step["until"].as_str() {
            let max = step.get("max").and_then(ms).unwrap_or(2 * 60 * MIN);
            let hit = match what {
                "break" => sim.work_until(max, |e| matches!(e, Effect::PresentBreak(_))),
                "end" => sim.work_until(max, |e| matches!(e, Effect::DismissBreak(_))),
                "toast" => sim.work_until(max, |e| matches!(e, Effect::ShowToast(_))),
                _ => fail(&here("until wants break, end or toast")),
            };
            if !hit {
                notes.push((sim.t(), format!("(no {what} within the limit)")));
            }
        } else if let Some(list) = step["hold"].as_array() {
            let holds = list.iter().map(|h| hold(h.as_str().unwrap_or(""))).collect::<Option<BTreeSet<_>>>();
            sim.send(Input::HoldsChanged(holds.unwrap_or_else(|| fail(&here("unknown hold")))));
        } else if let Some(on) = step["typing"].as_bool() {
            sim.send(Input::Typing(on));
        } else if let Some(on) = step["hover"].as_bool() {
            sim.send(Input::ToastHover(on));
        } else if let Some(u) = step.get("user") {
            sim.user(intent(u).unwrap_or_else(|| fail(&here("unknown intent"))));
        } else if step.get("note").is_none() {
            fail(&here("unknown step"));
        }
    }
    let end = sim.now;
    let fx = sim.engine.shutdown(end);
    let t = sim.t();
    sim.log.extend(fx.into_iter().map(|e| (t, e)));

    // Timeline, with the notes in place.
    let mut lines: Vec<(i64, usize, String)> = notes.iter().map(|(t, n)| (*t, 0, format!("# {n}"))).collect();
    for (k, (t, e)) in sim.log.iter().enumerate() {
        if let Some(l) = sustau_core::engine::sim::describe(e, sim_start(&sim)) {
            lines.push((*t, k + 1, l));
        }
    }
    lines.sort_by_key(|(t, k, _)| (*t, *k));
    for (t, _, l) in &lines {
        println!("{}  {l}", sim.clock(*t));
    }

    // Totals, as the Today page would count them.
    let mut tot = [0i64; 4]; // work+held, away+paused (+ your breaks that don't count), breaks taken, skipped
    for (_, e) in &sim.log {
        match e {
            Effect::Record(Record::Segment { start, end, what }) => match what {
                Segment::Work | Segment::Held(_) => tot[0] += end - start,
                Segment::Away | Segment::Paused => tot[1] += end - start,
                Segment::Break { outcome: Outcome::Completed, .. } => tot[2] += 1,
                Segment::Break { outcome: Outcome::Skipped, .. } => tot[3] += 1,
                Segment::Own(o) if o.counts => tot[2] += 1,
                Segment::Own(_) => tot[1] += end - start,
            },
            Effect::Record(Record::Event { what: sustau_core::history::Event::Skipped, .. }) => tot[3] += 1,
            _ => {}
        }
    }
    let snoozed = sim.log.iter().filter(|(_, e)| matches!(e, Effect::DismissBreak(End::Snoozed))).count();
    println!(
        "\n{} → {}: screen {} min · away/paused {} min · breaks taken {} · skipped {} · snoozed from a break {}",
        sim.clock(0),
        sim.clock(t),
        tot[0] / MIN,
        tot[1] / MIN,
        tot[2],
        tot[3],
        snoozed
    );
    let ui = sim.engine.ui(end);
    println!("now: {} · next {} break in {} s", ui.phase, ui.next_kind.as_str(), ui.next_in);
}

fn sim_start(sim: &Sim) -> sustau_core::Now {
    sim.now.after(-sim.t())
}

/// "45s", "22m", "1h30m", or a number of seconds.
fn ms(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_i64() {
        return Some(n * SEC);
    }
    let s = v.as_str()?;
    let (mut total, mut num) = (0i64, String::new());
    for c in s.chars() {
        match c {
            '0'..='9' => num.push(c),
            'h' | 'm' | 's' => {
                let n: i64 = num.parse().ok()?;
                total += n * match c {
                    'h' => 60 * MIN,
                    'm' => MIN,
                    _ => SEC,
                };
                num.clear();
            }
            _ => return None,
        }
    }
    if !num.is_empty() {
        total += num.parse::<i64>().ok()? * SEC;
    }
    Some(total)
}

fn hold(s: &str) -> Option<Hold> {
    let (kind, app) = match s.split_once(':') {
        Some((k, a)) => (k, Some(AppRef::new(a, a))),
        None => (s, None),
    };
    let or = |app: Option<AppRef>, name: &str| app.unwrap_or_else(|| AppRef::new(name, name));
    Some(match kind {
        "mic" | "microphone" => Hold::Microphone(app),
        "camera" => Hold::Camera(app),
        "video" => Hold::Video(or(app, "video")),
        "fullscreen" => Hold::Fullscreen(or(app, "app")),
        "app" => Hold::App(app?),
        _ => return None,
    })
}

fn intent(v: &Value) -> Option<Intent> {
    if v.is_object() {
        return serde_json::from_value(v.clone()).ok();
    }
    let s = v.as_str()?;
    let (name, arg) = match s.split_once(':') {
        Some((n, a)) => (n, Some(a)),
        None => (s, None),
    };
    let num = || arg.and_then(|a| a.parse::<u32>().ok());
    Some(match name {
        "start" => Intent::StartNow,
        "start-long" => Intent::StartLong,
        "custom" => Intent::StartAdHoc { secs: num()? },
        "snooze" => Intent::Snooze { minutes: num().unwrap_or(1) },
        "skip" => Intent::Skip,
        "end-early" => Intent::EndEarly,
        "done" => Intent::Done,
        "pause" => Intent::Pause {
            until: match arg {
                None => PauseFor::UntilResumed,
                Some("tomorrow") => PauseFor::UntilTomorrow,
                Some(_) => PauseFor::Minutes(num()?),
            },
        },
        "resume" => Intent::Resume,
        "dismiss" => Intent::DismissToast,
        "undo" => Intent::UndoNaturalBreak,
        "lock" => Intent::LockScreen,
        "type" => Intent::StartType { id: arg?.into() },
        "cancel" => Intent::Cancel,
        "later" => Intent::ReadyLater { id: arg?.into() },
        "skip-today" => Intent::SkipToday { id: arg?.into() },
        "yes" => Intent::LabelAbsence { id: arg?.into() },
        _ => return serde_json::from_value(json!({ "intent": name })).ok(),
    })
}
