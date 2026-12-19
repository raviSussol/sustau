//! Check-ins (CHK, specs/design/check-ins.md): small nudges between breaks: blink, sit up tall, drink some water.
//! A pure scheduler like the engine: the runner feeds it each tick with what the engine and the screens are
//! doing, and it says what to show, hide and play. It never changes the breaks.
//!
//! Rules:
//! - A check-in counts **screen time**: only while working (not away, paused, outside work hours or on a
//!   break), and not while Smart Pause holds breaks back unless `checkInSmartPause`.
//! - A **fresh start** begins every count again: after each break (`checkInRestart`) and after time away.
//! - It shows at a **quiet moment**: nothing of the break on screen (heads-up, countdown, break screen), no
//!   break within [`QUIET_BEFORE`] seconds, no check-in on screen and [`GAP`] since the last one. One that falls
//!   due meanwhile waits; a break that comes first takes its place (the fresh start clears it).
//! - **Together** (`checkInCombine`): everything waiting comes at once, and a check-in due within [`EARLY`]
//!   joins it early. Otherwise one at a time, [`GAP`] apart.
//! - It stays `showSecs` (together, the longest and a second for each other one); a **held** one (CHK-4) waits for Done, at
//!   most [`HELD_FOR`]. Something of the break coming on screen takes it away.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::engine::{MAX_TICK_GAP, MIN, Now, SEC, UiModel};
use crate::settings::{CheckIn, CheckInKind, CheckInLook, CheckInPos, Settings};
use crate::sound::Cue;

/// No check-in when a break is this close (seconds): the break will do it better.
pub const QUIET_BEFORE: i64 = 60;
/// At least this long between two check-ins.
pub const GAP: i64 = 30 * SEC;
/// Together: a check-in this close to due comes with the others.
pub const EARLY: i64 = MIN;
/// A held check-in waits this long for Done.
pub const HELD_FOR: i64 = 2 * MIN;

/// What the check-in surface shows (event `check-in`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckInView {
    /// One, or several shown together (each in turn).
    pub items: Vec<Item>,
    /// Waits for Done.
    pub held: bool,
    /// How long it stays (seconds).
    pub secs: i64,
    pub pos: CheckInPos,
    pub dim: bool,
    pub ripple: bool,
    pub look: CheckInLook,
    /// Invisible in screen recordings and shares.
    pub hidden: bool,
    pub preview: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub kind: CheckInKind,
    pub name: String,
    pub message: String,
    pub icon: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    Show(CheckInView),
    Hide,
    Sound(Cue),
}

/// What the rest of sustau is doing this tick.
#[derive(Clone, Copy, Debug)]
pub struct Moment<'a> {
    pub ui: &'a UiModel,
    /// Smart Pause is holding breaks back.
    pub holding: bool,
    /// Something of the break is on screen (heads-up, countdown, break screen).
    pub busy: bool,
}

#[derive(Debug, Default)]
pub struct CheckIns {
    /// Screen time (ms) counted towards each check-in since it last came.
    counted: BTreeMap<String, i64>,
    /// Due, waiting for a quiet moment, in the order they fell due.
    waiting: Vec<String>,
    /// On screen until (mono ms), and whether it is a preview.
    showing: Option<(i64, bool)>,
    last_end: Option<i64>,
    last_phase: Option<&'static str>,
    last_mono: Option<i64>,
}

impl CheckIns {
    pub fn new() -> Self {
        Self::default()
    }

    /// A check-in is on screen (APP-10: the update's restart waits for it).
    pub fn showing(&self) -> bool {
        self.showing.is_some()
    }

    pub fn tick(&mut self, t: Now, m: Moment, s: &Settings) -> Vec<Out> {
        let dt = self.last_mono.map_or(0, |l| (t.mono - l).clamp(0, MAX_TICK_GAP));
        self.last_mono = Some(t.mono);
        let phase = m.ui.phase;
        let was = self.last_phase.replace(phase);
        let working = phase == "working";
        let mut out = vec![];

        let live: Vec<&CheckIn> = s.check_ins.iter().filter(|r| s.check_ins_on && r.on).collect();
        let alive = |id: &String| live.iter().any(|r| r.id == *id);
        self.counted.retain(|id, _| alive(id));
        self.waiting.retain(alive);

        let fresh = was.is_some_and(|w| w != phase && working && (w == "away" || (w == "break" && s.check_in_restart)));
        if fresh {
            self.counted.clear();
            self.waiting.clear();
        }

        if let Some((until, preview)) = self.showing
            && (t.mono >= until || (!preview && (!working || m.busy)))
        {
            out.push(Out::Hide);
            self.showing = None;
            self.last_end = Some(t.mono);
        }

        let smart = !m.holding || s.check_in_smart_pause;
        if working && smart {
            for r in &live {
                let c = self.counted.entry(r.id.clone()).or_insert(0);
                *c += dt;
                if *c >= every(r) {
                    *c = 0;
                    if !self.waiting.contains(&r.id) {
                        self.waiting.push(r.id.clone());
                    }
                }
            }
        }

        let quiet = working
            && smart
            && !m.busy
            && m.ui.next_in > QUIET_BEFORE
            && self.showing.is_none()
            && self.last_end.is_none_or(|e| t.mono - e >= GAP);
        if quiet && !self.waiting.is_empty() {
            let ids = if s.check_in_combine {
                let mut ids = std::mem::take(&mut self.waiting);
                for r in &live {
                    let c = self.counted.get(&r.id).copied().unwrap_or(0);
                    if !ids.contains(&r.id) && every(r) - c <= EARLY {
                        ids.push(r.id.clone());
                        self.counted.insert(r.id.clone(), 0);
                    }
                }
                ids
            } else {
                vec![self.waiting.remove(0)]
            };
            out.extend(self.present(t, &ids, s, false));
        }
        out
    }

    /// Done on a held check-in (CHK-4).
    pub fn done(&mut self, t: Now) -> Vec<Out> {
        if self.showing.take().is_none() {
            return vec![];
        }
        self.last_end = Some(t.mono);
        vec![Out::Hide, Out::Sound(Cue::Ticked)]
    }

    /// Closed by hand (its ×, or swiped away): gone, no sound.
    pub fn dismiss(&mut self, t: Now) -> Vec<Out> {
        if self.showing.take().is_none() {
            return vec![];
        }
        self.last_end = Some(t.mono);
        vec![Out::Hide]
    }

    /// Settings → Check-ins ▶: the check-in as it would come, now, whatever sustau is doing (its count is
    /// not touched).
    pub fn preview(&mut self, t: Now, id: &str, s: &Settings) -> Vec<Out> {
        if s.check_in(id).is_none() {
            return vec![];
        }
        let mut out = if self.showing.is_some() { vec![Out::Hide] } else { vec![] };
        out.extend(self.present(t, &[id.to_string()], s, true));
        out
    }

    /// Seconds of screen time until each check-in that is on comes (0 = waiting for a quiet moment).
    pub fn next_in(&self, s: &Settings) -> Vec<(String, i64)> {
        s.check_ins
            .iter()
            .filter(|r| s.check_ins_on && r.on)
            .map(|r| {
                let left = if self.waiting.contains(&r.id) {
                    0
                } else {
                    every(r) - self.counted.get(&r.id).copied().unwrap_or(0)
                };
                (r.id.clone(), (left + SEC - 1) / SEC)
            })
            .collect()
    }

    fn present(&mut self, t: Now, ids: &[String], s: &Settings, preview: bool) -> Vec<Out> {
        let list: Vec<&CheckIn> = ids.iter().filter_map(|id| s.check_in(id)).collect();
        if list.is_empty() {
            return vec![];
        }
        let held = list.iter().any(|r| r.held);
        let secs = if held {
            HELD_FOR / SEC
        } else {
            // together they act at once, a beat apart: the longest, and a second for each of the others
            list.iter().map(|r| i64::from(r.show_secs)).max().unwrap_or(0) + list.len() as i64 - 1
        };
        self.showing = Some((t.mono + secs * SEC, preview));
        let items = list
            .iter()
            .map(|r| Item {
                id: r.id.clone(),
                kind: r.kind,
                name: r.name.clone(),
                message: r.message(),
                icon: r.icon.clone(),
            })
            .collect();
        let view = CheckInView {
            items,
            held,
            secs,
            pos: s.check_in_pos,
            dim: s.check_in_dim,
            ripple: s.check_in_ripple,
            look: s.check_in_look,
            hidden: s.check_in_hidden,
            preview,
        };
        let mut out = vec![Out::Show(view)];
        if let Some(r) = list.iter().find(|r| r.sound) {
            out.push(Out::Sound(cue(r.kind)));
        }
        out
    }
}

fn every(r: &CheckIn) -> i64 {
    i64::from(r.every_secs) * SEC
}

/// The sound a check-in of this kind comes with (CHK-6).
pub fn cue(kind: CheckInKind) -> Cue {
    match kind {
        CheckInKind::Blink => Cue::Blink,
        CheckInKind::Posture => Cue::Posture,
        CheckInKind::Custom => Cue::Nudge,
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use serde_json::json;

    use super::*;
    use crate::history::BreakKind;

    fn ui(phase: &'static str, next_in: i64) -> UiModel {
        UiModel {
            phase,
            next_in,
            next_kind: BreakKind::Short,
            held: None,
            holding: None,
            paused_for: None,
            snoozes_left: None,
            snooze_out: None,
            snoozed: false,
            away_for: None,
            fresh_at: 180,
            active: 0,
            in_break: None,
            own: None,
            ready: None,
        }
    }

    fn start() -> Now {
        Now { mono: 0, wall: 0, local: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap().and_hms_opt(10, 0, 0).unwrap() }
    }

    /// Only Blink, every 20 min, 4 s on screen.
    fn blink_only() -> Settings {
        let mut s = Settings::default();
        s.check_ins.retain(|r| r.id == "blink");
        s
    }

    struct Run {
        w: CheckIns,
        t: Now,
        /// (seconds since start, what came out)
        log: Vec<(i64, Out)>,
    }

    impl Run {
        fn new() -> Run {
            // as if it had been ticking already, so the first second counts
            let w = CheckIns { last_mono: Some(0), ..CheckIns::new() };
            Run { w, t: start(), log: vec![] }
        }

        /// `secs` one-second ticks in `phase`, the break `next_in` s away (it never arrives here).
        fn go(&mut self, secs: i64, phase: &'static str, s: &Settings) {
            self.go_with(secs, phase, 3600, false, false, s);
        }

        fn go_with(&mut self, secs: i64, phase: &'static str, next_in: i64, busy: bool, holding: bool, s: &Settings) {
            let u = ui(phase, next_in);
            for _ in 0..secs {
                self.t = self.t.after(SEC);
                for o in self.w.tick(self.t, Moment { ui: &u, holding, busy }, s) {
                    self.log.push((self.t.mono / SEC, o));
                }
            }
        }

        fn shows(&self) -> Vec<(i64, Vec<String>)> {
            self.log
                .iter()
                .filter_map(|(at, o)| match o {
                    Out::Show(v) => Some((*at, v.items.iter().map(|i| i.id.clone()).collect())),
                    _ => None,
                })
                .collect()
        }

        fn hides(&self) -> Vec<i64> {
            self.log.iter().filter(|(_, o)| *o == Out::Hide).map(|(at, _)| *at).collect()
        }
    }

    /// Proves CHK-1 AC1.
    #[test]
    fn blink_comes_after_twenty_minutes_of_screen_time_with_its_sound() {
        let s = blink_only();
        let mut r = Run::new();
        r.go(20 * 60 - 1, "working", &s);
        assert!(r.shows().is_empty());
        r.go(1, "working", &s);
        assert_eq!(r.shows(), [(1200, vec!["blink".to_string()])]);
        assert!(r.log.contains(&(1200, Out::Sound(Cue::Blink))));
        r.go(10, "working", &s);
        assert_eq!(r.hides(), [1204], "4 s on screen");
        let Out::Show(v) = &r.log[0].1 else { panic!() };
        assert_eq!((v.held, v.secs, v.pos, v.hidden), (false, 4, CheckInPos::TopCenter, true));
        assert_eq!(v.items[0].message, "Close your eyes slowly, twice");
        // and again 20 min later
        r.go(20 * 60, "working", &s);
        assert_eq!(r.shows().len(), 2);
    }

    /// Proves CHK-3 AC1.
    #[test]
    fn only_screen_time_counts() {
        let s = blink_only();
        let mut r = Run::new();
        r.go(10 * 60, "working", &s);
        r.go(30 * 60, "paused", &s);
        r.go(15 * 60, "off-hours", &s);
        r.go(10 * 60 - 1, "working", &s);
        assert!(r.shows().is_empty());
        r.go(1, "working", &s);
        assert_eq!(r.shows().len(), 1, "20 min of working, paused and off-hours not counted");
    }

    /// Proves CHK-3 AC2.
    #[test]
    fn a_break_or_time_away_starts_every_count_again() {
        let mut s = blink_only();
        let mut r = Run::new();
        r.go(15 * 60, "working", &s);
        r.go(20, "break", &s);
        r.go(15 * 60, "working", &s);
        assert!(r.shows().is_empty(), "the break started it over");
        r.go(3 * 60, "away", &s);
        r.go(19 * 60, "working", &s);
        assert!(r.shows().is_empty(), "back from away, it starts over too");

        s.check_in_restart = false;
        let mut r = Run::new();
        r.go(15 * 60, "working", &s);
        r.go(20, "break", &s);
        r.go(5 * 60, "working", &s);
        assert_eq!(r.shows().len(), 1, "without the restart the count carries on");
    }

    /// Proves CHK-3 AC3.
    #[test]
    fn it_waits_for_a_quiet_moment_and_gives_way_to_a_break() {
        let s = blink_only();
        let mut r = Run::new();
        r.go(20 * 60 - 5, "working", &s);
        r.go_with(30, "working", 3000, true, false, &s); // the heads-up is up
        assert!(r.shows().is_empty());
        r.go(1, "working", &s);
        assert_eq!(r.shows().len(), 1, "it comes once the heads-up has gone");

        let mut r = Run::new();
        r.go(20 * 60 - 5, "working", &s);
        r.go_with(10, "working", 50, false, false, &s); // the break is under a minute away
        assert!(r.shows().is_empty());
        r.go(20, "break", &s);
        r.go(60, "working", &s);
        assert!(r.shows().is_empty(), "the break took its place");
    }

    /// Proves CHK-3 AC4.
    #[test]
    fn the_break_coming_on_screen_takes_it_away() {
        let s = blink_only();
        let mut r = Run::new();
        r.go(20 * 60, "working", &s);
        r.go_with(1, "working", 3000, true, false, &s);
        assert_eq!(r.hides(), [1201]);
    }

    /// Proves CHK-3 AC5.
    #[test]
    fn together_or_one_at_a_time() {
        let mut s = Settings::default();
        s.check_ins[1].every_secs = 20 * 60 + 40; // Posture 40 s after Blink
        let mut r = Run::new();
        r.go(21 * 60, "working", &s);
        assert_eq!(r.shows(), [(1200, vec!["blink".to_string(), "posture".to_string()])], "Posture joins early");
        let Out::Show(v) = &r.log[0].1 else { panic!() };
        assert_eq!(v.secs, 5, "the longest (4 s) and a second for the other");

        s.check_in_combine = false;
        let mut r = Run::new();
        r.go(21 * 60, "working", &s);
        assert_eq!(r.shows(), [(1200, vec!["blink".to_string()]), (1240, vec!["posture".to_string()])]);

        // due at the same moment, one at a time: the second waits the gap
        s.check_ins[1].every_secs = 20 * 60;
        let mut r = Run::new();
        r.go(21 * 60, "working", &s);
        assert_eq!(r.shows(), [(1200, vec!["blink".to_string()]), (1234, vec!["posture".to_string()])]);
    }

    /// Proves CHK-4 AC1.
    #[test]
    fn a_held_check_in_waits_for_done() {
        let mut s = blink_only();
        s.check_ins[0].held = true;
        let mut r = Run::new();
        r.go(20 * 60 + 30, "working", &s);
        let Out::Show(v) = &r.log[0].1 else { panic!() };
        assert_eq!((v.held, v.secs), (true, 120));
        assert!(r.hides().is_empty(), "still there after 30 s");
        assert_eq!(r.w.done(r.t), [Out::Hide, Out::Sound(Cue::Ticked)]);
        assert!(r.w.done(r.t).is_empty(), "only once");
        assert!(r.w.dismiss(r.t).is_empty());

        let mut r = Run::new();
        r.go(20 * 60 + 130, "working", &s);
        assert_eq!(r.hides(), [1320], "gone after 2 min without Done");
    }

    /// Proves CHK-3 AC6.
    #[test]
    fn smart_pause_holds_check_ins_unless_asked() {
        let mut s = blink_only();
        let mut r = Run::new();
        r.go_with(25 * 60, "working", 3000, false, true, &s);
        assert!(r.shows().is_empty(), "a call holds them");
        s.check_in_smart_pause = true;
        let mut r = Run::new();
        r.go_with(25 * 60, "working", 3000, false, true, &s);
        assert_eq!(r.shows().len(), 1);
    }

    /// Proves CHK-6 AC1.
    #[test]
    fn switched_off_is_silent_and_sound_follows_its_switch() {
        let mut s = blink_only();
        s.check_ins_on = false;
        let mut r = Run::new();
        r.go(45 * 60, "working", &s);
        assert!(r.log.is_empty());

        let mut s = blink_only();
        s.check_ins[0].on = false;
        let mut r = Run::new();
        r.go(45 * 60, "working", &s);
        assert!(r.log.is_empty());

        let mut s = blink_only();
        s.check_ins[0].sound = false;
        let mut r = Run::new();
        r.go(20 * 60, "working", &s);
        assert_eq!(r.shows().len(), 1);
        assert!(!r.log.iter().any(|(_, o)| matches!(o, Out::Sound(_))));
    }

    /// Proves CHK-7 AC1.
    #[test]
    fn a_preview_comes_now_and_counts_nothing() {
        let mut s = Settings::default();
        let water = json!({"id": "water", "kind": "custom", "name": "Drink some water", "icon": "drop",
                           "everySecs": 2700, "showSecs": 8});
        let mut list = serde_json::to_value(&s.check_ins).unwrap();
        list.as_array_mut().unwrap().push(water);
        s.set("checkIns", list).unwrap();
        let mut r = Run::new();
        r.go(60, "paused", &s);
        let out = r.w.preview(r.t, "water", &s);
        let Out::Show(v) = &out[0] else { panic!() };
        assert!(v.preview && v.items[0].kind == CheckInKind::Custom && v.secs == 8);
        assert_eq!(out[1], Out::Sound(Cue::Nudge));
        r.go(5, "paused", &s);
        assert!(r.hides().is_empty(), "a preview stays its time even while paused");
        r.go(5, "paused", &s);
        assert_eq!(r.hides().len(), 1);
        assert!(r.w.preview(r.t, "nope", &s).is_empty());
        assert_eq!(r.w.next_in(&s).iter().find(|(id, _)| id == "blink").map(|x| x.1), Some(20 * 60));
    }
}
