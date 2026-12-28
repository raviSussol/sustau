//! A fake clock and a scripted person around an [`Engine`], for the scenario tests and `sustau-sim`.
//!
//! The sim ticks once a second. While the person is present their idle time stays 0; while they are away
//! it grows. Sleep jumps the clock without ticks (the monotonic clock keeps counting, as on macOS).

use chrono::{NaiveDate, NaiveDateTime};

use super::*;

pub struct Sim {
    pub engine: Engine,
    pub now: Now,
    start: Now,
    idle: i64,
    /// Effects so far (without the per-tick `Ui` / `UpdateBreak` noise), with ms since the start.
    pub log: Vec<(i64, Effect)>,
    taken: usize,
}

impl Sim {
    /// Tuesday 10 March 2026, 09:00.
    pub fn new(settings: Settings) -> Sim {
        let t = NaiveDate::from_ymd_opt(2026, 3, 10).and_then(|d| d.and_hms_opt(9, 0, 0)).expect("valid");
        Sim::at(settings, t)
    }

    pub fn at(settings: Settings, local: NaiveDateTime) -> Sim {
        let now = Now { mono: 1_000_000, wall: local.and_utc().timestamp_millis(), local };
        let mut sim = Sim { engine: Engine::new(settings, now), now, start: now, idle: 0, log: vec![], taken: 0 };
        sim.send(Input::Tick { idle_ms: 0 });
        sim
    }

    /// Ms since the sim started.
    pub fn t(&self) -> i64 {
        self.now.mono - self.start.mono
    }

    pub fn send(&mut self, input: Input) -> Vec<Effect> {
        let fx = self.engine.reduce(self.now, input);
        let t = self.t();
        self.log
            .extend(fx.iter().filter(|e| !matches!(e, Effect::Ui(_) | Effect::UpdateBreak(_))).map(|e| (t, e.clone())));
        fx
    }

    pub fn user(&mut self, intent: Intent) -> Vec<Effect> {
        self.idle = 0;
        self.send(Input::User(intent))
    }

    fn step(&mut self) {
        self.now = self.now.after(SEC);
        self.send(Input::Tick { idle_ms: self.idle });
    }

    /// The person is at the computer for `ms`.
    pub fn work(&mut self, ms: i64) {
        self.idle = 0;
        for _ in 0..ms / SEC {
            self.step();
        }
    }

    /// No input for `ms` (the person stepped away, or is reading).
    pub fn away(&mut self, ms: i64) {
        for _ in 0..ms / SEC {
            self.idle += SEC;
            self.step();
        }
        self.idle = 0;
    }

    /// The Mac sleeps for `ms` (no ticks), then wakes with the person back.
    pub fn sleep(&mut self, ms: i64) {
        self.send(Input::WillSleep);
        self.now = self.now.after(ms);
        self.send(Input::DidWake);
        self.idle = 0;
    }

    /// The screen is locked for `ms` (ticks keep coming, nobody types).
    pub fn locked(&mut self, ms: i64) {
        self.send(Input::ScreenLocked);
        self.away(ms);
        self.send(Input::ScreenUnlocked);
    }

    /// Work until an effect matching `f` appears (at most `limit` ms). Returns whether it did.
    pub fn work_until(&mut self, limit: i64, f: impl Fn(&Effect) -> bool) -> bool {
        self.idle = 0;
        let from = self.log.len();
        for _ in 0..limit / SEC {
            self.step();
            if self.log[from..].iter().any(|(_, e)| f(e)) {
                return true;
            }
        }
        false
    }

    /// Effects logged since the last call.
    pub fn take(&mut self) -> Vec<Effect> {
        let out = self.log[self.taken..].iter().map(|(_, e)| e.clone()).collect();
        self.taken = self.log.len();
        out
    }

    pub fn ui(&self) -> UiModel {
        self.engine.ui(self.now)
    }

    /// The wall-clock time `t` ms into the sim, "HH:MM:SS".
    pub fn clock(&self, t: i64) -> String {
        (self.start.local + chrono::Duration::milliseconds(t)).format("%H:%M:%S").to_string()
    }

    /// The log as a human-readable timeline.
    pub fn timeline(&self) -> String {
        let mut out = String::new();
        for (t, e) in &self.log {
            if let Some(line) = describe(e, self.start) {
                out += &format!("{}  {line}\n", self.clock(*t));
            }
        }
        out
    }
}

fn dur(ms: i64) -> String {
    let s = ms / SEC;
    if s >= 3600 {
        format!("{}h {:02}m", s / 3600, s % 3600 / 60)
    } else if s >= 60 {
        if s % 60 == 0 { format!("{} min", s / 60) } else { format!("{}m {:02}s", s / 60, s % 60) }
    } else {
        format!("{s} s")
    }
}

/// One line for the timeline, or `None` for effects that aren't interesting there.
pub fn describe(e: &Effect, start: Now) -> Option<String> {
    let at = |wall: i64| (start.local + chrono::Duration::milliseconds(wall - start.wall)).format("%H:%M:%S");
    Some(match e {
        Effect::ShowToast(t) => format!(
            "   heads-up: {} break in {} s{}",
            t.kind.as_str(),
            t.secs,
            if t.can_snooze || t.snooze_out.is_none() { "" } else { " (no snoozes left)" }
        ),
        Effect::ShowCountdown { secs } => format!("   countdown {secs}…"),
        Effect::PresentBreak(b) => format!(
            "▶ {} ({}){}",
            match &b.own {
                Some(o) => o.name.clone(),
                None => format!("{} break", b.kind.as_str()),
            },
            if b.own.as_ref().is_some_and(|o| o.open) { "until back".into() } else { dur(b.secs * SEC) },
            match b.skip_in {
                Some(0) => String::new(),
                Some(n) => format!(", skip unlocks in {n} s"),
                None => ", no skipping".into(),
            }
        ),
        Effect::DismissBreak(end) => format!("■ break {}", serde_json::to_value(end).ok()?.as_str()?),
        Effect::WelcomeBack { away_secs, long, undo_secs, maybe } => match maybe {
            Some(m) => format!("   welcome back: away {}, was that {}? ({undo_secs} s)", dur(away_secs * SEC), m.name),
            None => format!(
                "   welcome back: away {} → counted as a {} break (Undo {undo_secs} s)",
                dur(away_secs * SEC),
                if *long { "long" } else { "short" }
            ),
        },
        Effect::ShowReady(r) => format!("   reminder: {} is ready when you are", r.name),
        Effect::SmartNotice(h) => format!("   smart pause notice: {} · {}", h.notice(), h.label()),
        Effect::Reject { intent, reason } => {
            format!("   ✕ {} refused: {reason}", serde_json::to_value(intent).ok()?["intent"].as_str()?)
        }
        Effect::KeepAwake(on) => format!("   keep awake {}", if *on { "on" } else { "off" }),
        Effect::LockScreen => "   lock screen".into(),
        Effect::Record(Record::Segment { start, end, what }) => {
            let label = match what {
                Segment::Work => "work".to_string(),
                Segment::Away => "away".into(),
                Segment::Paused => "paused".into(),
                Segment::Held(r) => format!("held ({})", r.as_str()),
                Segment::Break { kind, outcome } => format!("{} break, {}", kind.as_str(), outcome.as_str()),
                Segment::Own(o) => format!("{}{}", o.label, if o.counts { "" } else { " (away)" }),
            };
            format!("   ⎙ {label} {}–{} ({})", at(*start), at(*end), dur(end - start))
        }
        Effect::Record(Record::Event { at: t, what }) => {
            let label = match what {
                Event::Snoozed { minutes } => format!("snoozed {minutes} min"),
                Event::Skipped => "skipped before it started".into(),
                Event::NaturalBreak => "natural break".into(),
                Event::Paused => "paused".into(),
                Event::Resumed => "resumed".into(),
                Event::AppStart => "app start".into(),
            };
            format!("   ⎙ {label} at {}", at(*t))
        }
        Effect::HideToast
        | Effect::HideReady
        | Effect::HideSmartNotice
        | Effect::HideCountdown
        | Effect::UpdateBreak(_)
        | Effect::PlaySound(_)
        | Effect::Persist
        | Effect::Ui(_) => return None,
    })
}
