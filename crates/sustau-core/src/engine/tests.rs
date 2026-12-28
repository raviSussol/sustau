//! Scenario tests with a fake clock (specs/design/testing.md). Times are ms since the sim started at 09:00.

use std::collections::BTreeSet;

use chrono::NaiveDate;

use super::sim::Sim;
use super::*;
use crate::settings::{DayHours, Strictness};

fn fresh() -> Sim {
    Sim::new(Settings::default())
}

fn with(f: impl FnOnce(&mut Settings)) -> Sim {
    let mut s = Settings::default();
    f(&mut s);
    Sim::new(s)
}

fn is_break(e: &Effect) -> bool {
    matches!(e, Effect::PresentBreak(_))
}
fn is_end(e: &Effect) -> bool {
    matches!(e, Effect::DismissBreak(_))
}

/// When (ms into the sim) the first effect matching `f` was logged.
fn when(sim: &Sim, f: impl Fn(&Effect) -> bool) -> Option<i64> {
    sim.log.iter().find(|(_, e)| f(e)).map(|(t, _)| *t)
}

fn breaks(fx: &[Effect]) -> Vec<BreakModel> {
    fx.iter().filter_map(|e| if let Effect::PresentBreak(b) = e { Some(b.clone()) } else { None }).collect()
}

fn toasts(fx: &[Effect]) -> Vec<Toast> {
    fx.iter().filter_map(|e| if let Effect::ShowToast(t) = e { Some(t.clone()) } else { None }).collect()
}

/// A text the engine left to be put into words, in English.
fn en(t: &Option<crate::i18n::Text>) -> Option<String> {
    t.as_ref().map(ToString::to_string)
}

fn rejection(fx: &[Effect]) -> Option<String> {
    fx.iter().find_map(|e| if let Effect::Reject { reason, .. } = e { Some(reason.to_string()) } else { None })
}

fn segments(sim: &Sim) -> Vec<(i64, i64, Segment)> {
    sim.log
        .iter()
        .filter_map(|(_, e)| match e {
            Effect::Record(Record::Segment { start, end, what }) => Some((*start, *end, what.clone())),
            _ => None,
        })
        .collect()
}

fn events(sim: &Sim) -> Vec<Event> {
    sim.log
        .iter()
        .filter_map(|(_, e)| match e {
            Effect::Record(Record::Event { what, .. }) => Some(*what),
            _ => None,
        })
        .collect()
}

fn zoom() -> Hold {
    Hold::Microphone(Some(AppRef::new("us.zoom.xos", "Zoom")))
}
fn mic() -> Input {
    Input::HoldsChanged(BTreeSet::from([zoom()]))
}
fn notices(sim: &Sim) -> Vec<(i64, Hold)> {
    sim.log
        .iter()
        .filter_map(|(t, e)| if let Effect::SmartNotice(h) = e { Some((*t, h.clone())) } else { None })
        .collect()
}
fn notice_hidden(e: &Effect) -> bool {
    matches!(e, Effect::HideSmartNotice)
}
fn no_holds() -> Input {
    Input::HoldsChanged(BTreeSet::new())
}

fn assert_near(got: i64, want: i64, slack: i64) {
    assert!((got - want).abs() <= slack, "got {} s, want {} s (±{} s)", got / SEC, want / SEC, slack / SEC);
}

// ── rhythm ─────────────────────────────────────────────────────────────────────────────────────────

/// Proves PRE-1 AC1; SCH-1 AC1.
#[test]
fn twenty_minute_flow() {
    let mut sim = fresh();
    assert!(sim.work_until(21 * MIN, is_end));
    assert_eq!(when(&sim, |e| matches!(e, Effect::ShowToast(t) if t.secs == 60)), Some(19 * MIN));
    assert_eq!(when(&sim, |e| matches!(e, Effect::ShowCountdown { secs: 3 })), Some(20 * MIN - 3 * SEC));
    assert_eq!(when(&sim, is_break), Some(20 * MIN));
    assert_eq!(when(&sim, |e| matches!(e, Effect::DismissBreak(End::Completed))), Some(20 * MIN + 20 * SEC));

    let fx = sim.take();
    let b = &breaks(&fx)[0];
    assert_eq!((b.kind, b.secs, b.skip_in, b.own.is_some()), (BreakKind::Short, 20, Some(5), false));
    // the toast was hidden in favour of the countdown, and the countdown by the break
    assert!(fx.contains(&Effect::HideToast) && fx.contains(&Effect::HideCountdown));
    let seg = segments(&sim);
    assert_eq!(seg[0].2, Segment::Work);
    assert_eq!(seg[0].1 - seg[0].0, 20 * MIN);
    assert_eq!(seg[1].2, Segment::Break { kind: BreakKind::Short, outcome: Outcome::Completed });
    assert_eq!(seg[1].1 - seg[1].0, 20 * SEC);
    let ui = sim.ui();
    assert_eq!((ui.phase, ui.next_in, ui.next_kind), ("working", 20 * 60, BreakKind::Short));
}

/// Proves SCH-2 AC1.
#[test]
fn every_third_break_is_long() {
    let mut sim = fresh();
    let mut kinds = vec![];
    for _ in 0..4 {
        assert!(sim.work_until(25 * MIN, is_break));
        kinds.push(breaks(&sim.take())[0].kind);
        assert!(sim.work_until(6 * MIN, is_end));
    }
    assert_eq!(kinds, [BreakKind::Short, BreakKind::Short, BreakKind::Long, BreakKind::Short]);

    let mut sim = with(|s| s.long_on = false);
    for _ in 0..3 {
        assert!(sim.work_until(25 * MIN, is_break));
        assert_eq!(breaks(&sim.take())[0].kind, BreakKind::Short);
        sim.work(30 * SEC);
    }
}

/// Proves PRE-1 AC2; PRE-2 AC1; NOT-1 AC1.
#[test]
fn heads_up_and_countdown_follow_settings() {
    let mut sim = with(|s| {
        s.heads_up = false;
        s.final_style = crate::settings::FinalStyle::Cursor;
        s.final_secs = 5;
    });
    assert!(sim.work_until(21 * MIN, is_break));
    assert_eq!(when(&sim, |e| matches!(e, Effect::ShowToast(_))), None);
    assert_eq!(when(&sim, |e| matches!(e, Effect::ShowCountdown { secs: 5 })), Some(20 * MIN - 5 * SEC));

    // PRE-2: the countdown's length is a setting; the heads-up gives way to it
    let mut sim = with(|s| s.final_secs = 10);
    assert!(sim.work_until(21 * MIN, is_break));
    assert_eq!(when(&sim, |e| matches!(e, Effect::ShowCountdown { secs: 10 })), Some(20 * MIN - 10 * SEC));
    assert_eq!(when(&sim, |e| *e == Effect::HideToast), Some(20 * MIN - 10 * SEC));

    let mut sim = with(|s| s.final_style = crate::settings::FinalStyle::Off);
    assert!(sim.work_until(21 * MIN, is_break));
    assert_eq!(when(&sim, |e| matches!(e, Effect::ShowCountdown { .. })), None);
}

// ── absence (ADB) ──────────────────────────────────────────────────────────────────────────────────

/// Proves ADB-2 AC1.
#[test]
fn idle_45s_still_counts() {
    let mut sim = fresh();
    sim.work(10 * MIN);
    sim.away(45 * SEC);
    assert_eq!(sim.ui().phase, "working");
    assert!(sim.work_until(15 * MIN, is_break));
    assert_eq!(when(&sim, is_break), Some(20 * MIN));
    assert!(!segments(&sim).iter().any(|s| s.2 == Segment::Away));
}

/// Proves ADB-2 AC2; ADB-3 AC1.
#[test]
fn idle_90s_pauses_the_count_silently() {
    let mut sim = fresh();
    sim.work(10 * MIN);
    sim.away(90 * SEC);
    assert_eq!(sim.ui().phase, "away");
    assert!(sim.work_until(15 * MIN, is_break));
    // the 90 s away don't count, and neither does the first idle minute (taken back)
    assert_near(when(&sim, is_break).unwrap(), 20 * MIN + 90 * SEC, 2 * SEC);
    assert!(!sim.log.iter().any(|(_, e)| matches!(e, Effect::WelcomeBack { .. })));
    let away: Vec<_> = segments(&sim).into_iter().filter(|s| s.2 == Segment::Away).collect();
    assert_eq!(away.len(), 1);
    assert_near(away[0].1 - away[0].0, 90 * SEC, SEC);
}

/// Proves ADB-4 AC1; ADB-5 AC1; NOT-2 AC1.
#[test]
fn away_4min_is_a_natural_break_with_undo() {
    let mut sim = fresh();
    sim.work(10 * MIN);
    sim.away(4 * MIN);
    sim.work(SEC);
    let fx = sim.take();
    let wb = fx.iter().find_map(|e| {
        if let Effect::WelcomeBack { away_secs, long, .. } = e { Some((*away_secs, *long)) } else { None }
    });
    let (secs, long) = wb.unwrap();
    assert!((240..=241).contains(&secs) && !long, "{secs}");
    assert!(sim.ui().active <= 1, "session restarted");

    sim.work(3 * SEC);
    let fx = sim.user(Intent::UndoNaturalBreak);
    assert!(fx.contains(&Effect::HideToast), "Keep going closes the toast");
    assert_near(sim.ui().active * SEC, 10 * MIN, 2 * SEC);
    sim.work(20 * SEC);
    assert!(!events(&sim).contains(&Event::NaturalBreak), "an undone natural break leaves no trace");

    // without undo it is recorded once the undo window has passed, and the undo is gone
    let mut sim = sim_after_absence(4 * MIN);
    sim.work(10 * SEC);
    assert!(events(&sim).is_empty(), "Keep going is still offered after 10 s");
    sim.work(15 * SEC);
    assert!(rejection(&sim.user(Intent::UndoNaturalBreak)).is_some());
    assert_eq!(events(&sim), [Event::NaturalBreak]);
}

/// Proves ADB-5 AC2.
#[test]
fn fresh_start_writes_the_natural_break_at_once() {
    let mut sim = sim_after_absence(4 * MIN);
    sim.work(2 * SEC);
    assert!(sim.log.iter().any(|(_, e)| matches!(e, Effect::WelcomeBack { undo_secs: 20, .. })));
    sim.user(Intent::DismissToast);
    assert_eq!(events(&sim), [Event::NaturalBreak], "Fresh start: written straight away");
    assert!(rejection(&sim.user(Intent::UndoNaturalBreak)).is_some(), "and Keep going is gone");
    sim.work(30 * SEC);
    assert_eq!(events(&sim), [Event::NaturalBreak], "written once");
}

/// Proves ADB-3 AC2.
#[test]
fn fresh_start_after_is_a_setting_with_3_short_breaks_as_the_floor() {
    let mut s = Settings { fresh_after_secs: 10 * 60, ..Default::default() };
    let mut sim = Sim::new(s.clone());
    sim.work(10 * MIN);
    sim.away(6 * MIN);
    sim.work(SEC);
    assert!(!sim.log.iter().any(|(_, e)| matches!(e, Effect::WelcomeBack { .. })), "6 min < 10 min");
    sim.away(11 * MIN);
    sim.work(SEC);
    assert!(sim.log.iter().any(|(_, e)| matches!(e, Effect::WelcomeBack { .. })));

    // 3 × a 2 min short break beats a 2 min setting
    s.fresh_after_secs = 2 * 60;
    s.short_for_secs = 120;
    let mut sim = Sim::new(s);
    sim.work(10 * MIN);
    sim.away(5 * MIN);
    sim.work(SEC);
    assert!(!sim.log.iter().any(|(_, e)| matches!(e, Effect::WelcomeBack { .. })), "5 min < 3 × 2 min");
}

fn sim_after_absence(ms: i64) -> Sim {
    let mut sim = fresh();
    sim.work(10 * MIN);
    sim.away(ms);
    sim
}

/// Proves ADB-4 AC2.
#[test]
fn a_long_absence_restarts_the_long_cycle() {
    let mut sim = fresh();
    for _ in 0..2 {
        assert!(sim.work_until(25 * MIN, is_end));
    }
    assert_eq!(sim.ui().next_kind, BreakKind::Long);
    sim.away(4 * MIN); // short natural break: the long one is still next
    sim.work(SEC);
    assert_eq!(sim.ui().next_kind, BreakKind::Long);
    sim.away(6 * MIN);
    sim.work(SEC);
    assert!(sim.log.iter().any(|(_, e)| matches!(e, Effect::WelcomeBack { long: true, .. })));
    assert_eq!(sim.ui().next_kind, BreakKind::Short);
}

/// Proves SCH-8 AC1.
#[test]
fn sleep_across_the_due_time() {
    let mut sim = fresh();
    sim.work(19 * MIN + 30 * SEC);
    sim.sleep(30 * MIN);
    sim.work(5 * SEC);
    assert!(breaks(&sim.take()).is_empty(), "no break straight after waking");
    assert!(sim.log.iter().any(|(_, e)| matches!(e, Effect::WelcomeBack { long: true, .. })));
    assert_eq!(sim.ui().phase, "working");
    assert!(sim.ui().next_in > 19 * 60);

    // a short sleep pauses the count without resetting it
    let mut sim = fresh();
    sim.work(19 * MIN);
    sim.sleep(2 * MIN);
    assert!(sim.work_until(2 * MIN, is_break));
    assert_near(when(&sim, is_break).unwrap(), 22 * MIN, 2 * SEC);
}

/// Proves SCH-8 AC2.
#[test]
fn a_gap_in_ticks_counts_as_absence() {
    let mut sim = fresh();
    sim.work(5 * MIN);
    sim.now = sim.now.after(10 * MIN); // suspended without a sleep notice
    sim.work(SEC);
    assert!(sim.log.iter().any(|(_, e)| matches!(e, Effect::WelcomeBack { .. })));
    assert!(sim.ui().active <= 1);
}

/// Proves ADB-6 AC1; BRK-11 AC1.
#[test]
fn locked_time_counts_toward_the_break() {
    let mut sim = fresh();
    assert!(sim.work_until(21 * MIN, is_break));
    sim.user(Intent::LockScreen);
    assert!(sim.take().contains(&Effect::LockScreen));
    sim.locked(25 * SEC);
    assert!(sim.log.iter().any(|(_, e)| *e == Effect::DismissBreak(End::Completed)));
    assert_eq!(when(&sim, |e| *e == Effect::DismissBreak(End::Completed)), Some(20 * MIN + 20 * SEC));
    sim.work(SEC);
    assert_eq!(sim.ui().phase, "working");
    // the locked seconds after the break are away, not work
    let seg = segments(&sim);
    assert_eq!(seg.last().unwrap().2, Segment::Away);
}

// ── smart pause (SMP) ──────────────────────────────────────────────────────────────────────────────

/// Proves SMP-7 AC1.
#[test]
fn a_call_holds_the_break_then_cooldown() {
    let mut sim = fresh();
    sim.work(15 * MIN);
    sim.send(mic());
    sim.work(10 * MIN);
    assert!(breaks(&sim.take()).is_empty());
    let ui = sim.ui();
    assert_eq!((ui.phase, en(&ui.held).as_deref()), ("held", Some("Microphone in use · Zoom")));

    assert!(
        !sim.log.iter().any(|(_, e)| matches!(e, Effect::ShowToast(_) | Effect::ShowCountdown { .. })),
        "quiet during the call"
    );

    let t = sim.t();
    sim.send(no_holds());
    assert!(sim.work_until(2 * MIN, is_break));
    assert_eq!(when(&sim, is_break), Some(t + 60 * SEC));
    // the cooldown doubles as the heads-up
    assert!(sim.log.iter().any(|(at, e)| *at > t && matches!(e, Effect::ShowToast(_))));
    assert!(segments(&sim).iter().any(|s| s.2 == Segment::Held(HoldReason::Call) && s.1 - s.0 == 5 * MIN));
}

/// SMP-13: a hold keeps you present. A silent call isn't absence; afterwards absence counts from its end.
/// Proves SMP-13 AC1.
#[test]
fn a_silent_call_is_screen_time_not_absence() {
    let mut sim = fresh();
    sim.work(5 * MIN);
    sim.send(mic());
    sim.away(10 * MIN); // no input at all during the call
    assert_eq!(sim.ui().phase, "working");
    assert_eq!(sim.ui().active, 15 * 60, "the call counted as screen time");
    let end = sim.t();
    sim.send(no_holds());
    sim.away(70 * SEC); // and still none after it: away from P after the call's end
    assert_eq!(sim.ui().phase, "away");
    assert_eq!(sim.ui().away_for, Some(70));
    assert!(segments(&sim).iter().all(|s| s.2 != Segment::Away || s.0 >= end), "the call isn't written back as away");
    // a turned-off signal doesn't keep anyone present
    let mut sim = with(|s| s.smart_mic = false);
    sim.send(mic());
    sim.away(2 * MIN);
    assert_eq!(sim.ui().phase, "away");
}

/// Proves SMP-7 AC2.
#[test]
fn the_cooldown_is_a_setting() {
    let mut sim = with(|s| s.smart_cooldown_secs = 0);
    sim.send(mic());
    sim.work(25 * MIN);
    let t = sim.t();
    sim.send(no_holds());
    assert!(sim.work_until(MIN, is_break));
    assert_near(when(&sim, is_break).unwrap(), t, SEC);

    let mut sim = with(|s| s.smart_cooldown_secs = 120);
    sim.send(mic());
    sim.work(25 * MIN);
    let t = sim.t();
    sim.send(no_holds());
    assert!(sim.work_until(3 * MIN, is_break));
    assert_eq!(when(&sim, is_break), Some(t + 2 * MIN));
}

/// Proves SMP-9 AC1.
#[test]
fn the_hold_shows_before_the_break_is_due() {
    let mut sim = fresh();
    sim.work(5 * MIN);
    sim.send(mic());
    let ui = sim.ui();
    // SMP-9: the reason shows whenever a hold is on; "held" is for a due break that waits
    assert_eq!(
        (ui.phase, en(&ui.held).as_deref(), en(&ui.holding).as_deref()),
        ("working", None, Some("Microphone in use · Zoom"))
    );
    sim.work(16 * MIN);
    assert_eq!(sim.ui().phase, "held");
    sim.user(Intent::Pause { until: PauseFor::Minutes(30) });
    assert_eq!(sim.ui().holding, None);
}

/// Proves NOT-3 AC1.
#[test]
fn the_notice_comes_once_when_a_due_break_is_held() {
    let mut sim = fresh();
    sim.work(10 * MIN);
    sim.send(mic());
    sim.work(5 * MIN);
    assert!(notices(&sim).is_empty(), "not for the call starting, only once it holds a break back");
    sim.work(10 * MIN);
    assert_eq!(notices(&sim), vec![(20 * MIN, zoom())]);
    // it goes when the hold clears
    sim.send(no_holds());
    assert!(sim.log.iter().any(|(t, e)| *t == 25 * MIN && notice_hidden(e)));
    // a break, then a new call holding the next one: a new notice
    assert!(sim.work_until(2 * MIN, is_break));
    sim.work_until(MIN, is_end);
    sim.send(mic());
    sim.work(25 * MIN);
    assert_eq!(notices(&sim).len(), 2);
}

/// Proves NOT-3 AC2.
#[test]
fn the_notice_can_be_turned_off_per_kind_or_altogether() {
    let mut sim = with(|s| s.smart_notice_off = vec![crate::settings::HoldKind::Microphone]);
    sim.send(mic());
    sim.work(25 * MIN);
    assert!(notices(&sim).is_empty());
    assert_eq!(sim.ui().phase, "held", "the hold still holds");

    let video = Hold::Video(AppRef::new("com.apple.Safari", "Safari"));
    let mut sim = with(|s| s.smart_notice_off = vec![crate::settings::HoldKind::Microphone]);
    sim.send(Input::HoldsChanged(BTreeSet::from([video.clone()])));
    sim.work(21 * MIN);
    assert_eq!(notices(&sim), vec![(20 * MIN, video)]);

    let mut sim = with(|s| s.not_smart = false);
    sim.send(mic());
    sim.work(25 * MIN);
    assert!(notices(&sim).is_empty());

    // turned off while it shows: it goes
    let mut sim = fresh();
    sim.send(mic());
    sim.work(21 * MIN);
    let s = Settings { smart_notice_off: vec![crate::settings::HoldKind::Microphone], ..Settings::default() };
    assert!(sim.send(Input::SettingsChanged(Box::new(s))).iter().any(notice_hidden));
}

/// Proves NOT-3 AC3.
#[test]
fn take_breaks_anyway_lets_the_break_come_this_time() {
    let mut sim = fresh();
    sim.send(mic());
    sim.work(25 * MIN);
    let t = sim.t();
    let fx = sim.user(Intent::TakeBreaksAnyway);
    assert!(fx.iter().any(notice_hidden));
    assert_eq!(sim.ui().holding, None);
    // after the heads-up (its 60 s lead) that shows at the next tick
    assert!(sim.work_until(2 * MIN, is_break));
    assert_eq!(when(&sim, is_break), Some(t + 60 * SEC));
    assert!(sim.log.iter().any(|(at, e)| (t..=t + 2 * SEC).contains(at) && matches!(e, Effect::ShowToast(_))));
    sim.work_until(MIN, is_end);

    // the same call goes on: it doesn't hold the next break either
    sim.work(21 * MIN);
    assert!(sim.log.iter().filter(|(_, e)| is_break(e)).count() == 2);
    // once it ends, a new call holds again
    sim.send(no_holds());
    sim.work_until(MIN, is_end);
    sim.send(mic());
    sim.work(25 * MIN);
    assert_eq!(sim.ui().phase, "held");

    // nothing holding: refused
    let mut sim = fresh();
    assert_eq!(rejection(&sim.user(Intent::TakeBreaksAnyway)).as_deref(), Some("Nothing is holding breaks"));
}

/// Proves NOT-3 AC4.
#[test]
fn a_second_app_joining_still_holds_after_take_breaks_anyway() {
    let mut sim = fresh();
    sim.send(mic());
    sim.work(25 * MIN);
    sim.user(Intent::TakeBreaksAnyway);
    let meet = Hold::Microphone(Some(AppRef::new("com.google.Chrome", "Google Chrome")));
    sim.send(Input::HoldsChanged(BTreeSet::from([zoom(), meet])));
    sim.work(5 * MIN);
    assert_eq!(sim.ui().phase, "held");
}

/// Proves SMP-1 AC7.
#[test]
fn a_disabled_signal_doesnt_hold() {
    let mut sim = with(|s| s.smart_mic = false);
    sim.send(mic());
    assert!(sim.work_until(21 * MIN, is_break));
    assert_eq!(when(&sim, is_break), Some(20 * MIN));
}

/// Proves SMP-8 AC1.
#[test]
fn max_hold_shows_the_break_anyway() {
    let mut sim = with(|s| s.max_hold_secs = 600);
    sim.send(mic());
    assert!(sim.work_until(40 * MIN, is_break));
    assert_near(when(&sim, is_break).unwrap(), 30 * MIN, 2 * SEC);
}

/// Proves SMP-6 AC2.
#[test]
fn typing_delays_the_break_up_to_30s() {
    let mut sim = fresh();
    sim.work(19 * MIN + 50 * SEC);
    sim.send(Input::Typing(true));
    assert!(sim.work_until(2 * MIN, is_break));
    assert_eq!(when(&sim, is_break), Some(20 * MIN + DELAY_MAX));

    let mut sim = fresh();
    sim.work(19 * MIN + 50 * SEC);
    sim.send(Input::Typing(true));
    sim.work(15 * SEC);
    sim.send(Input::Typing(false));
    sim.work(SEC);
    assert_eq!(when(&sim, is_break), Some(20 * MIN + 6 * SEC));
}

// ── discipline (DSC) and intents ───────────────────────────────────────────────────────────────────

/// Proves DSC-1 AC1.
#[test]
fn skip_waits_for_the_hold() {
    let mut sim = fresh();
    assert!(sim.work_until(21 * MIN, is_break));
    assert_eq!(rejection(&sim.user(Intent::Skip)).as_deref(), Some("Skip unlocks in 5s"));
    sim.work(3 * SEC);
    assert_eq!(rejection(&sim.user(Intent::Skip)).as_deref(), Some("Skip unlocks in 2s"));
    sim.work(2 * SEC);
    assert!(sim.user(Intent::Skip).contains(&Effect::DismissBreak(End::Skipped)));
    assert!(segments(&sim).iter().any(|s| s.2 == Segment::Break { kind: BreakKind::Short, outcome: Outcome::Skipped }));
    assert_eq!(sim.ui().next_in, 20 * 60);

    let mut sim = with(|s| s.strictness = Strictness::Relaxed);
    assert!(sim.work_until(21 * MIN, is_break));
    assert!(sim.user(Intent::Skip).contains(&Effect::DismissBreak(End::Skipped)));

    let mut sim = with(|s| s.strictness = Strictness::Strict);
    assert!(sim.work_until(21 * MIN, is_break));
    sim.work(10 * SEC);
    assert!(rejection(&sim.user(Intent::Skip)).unwrap().starts_with("Strict"));
}

/// Proves DSC-1 AC4.
#[test]
fn strict_never_snoozes() {
    const WHY: Option<&str> = Some("Strict mode: breaks can't be snoozed");
    // no limits: Strict refuses all the same
    let mut sim = with(|s| (s.strictness, s.snooze_per_day, s.snooze_per_session) = (Strictness::Strict, 0, 0));
    // with nothing showing (menu, shortcut)
    sim.work(5 * MIN);
    assert_eq!(rejection(&sim.user(Intent::Snooze { minutes: 5 })).as_deref(), WHY);
    assert_eq!((sim.ui().next_in, sim.ui().snoozed), (15 * 60, false));
    assert_eq!((sim.ui().snoozes_left, en(&sim.ui().snooze_out).as_deref()), (Some(0), WHY), "the panel says why");
    // from the heads-up, which has nothing to offer and nothing to explain
    sim.work(14 * MIN + 10 * SEC);
    let t = toasts(&sim.take());
    assert_eq!((t[0].can_snooze, t[0].snooze_out.clone()), (false, None));
    assert_eq!(rejection(&sim.user(Intent::Snooze { minutes: 15 })).as_deref(), WHY);
    // the break comes on time, and stays
    assert!(sim.work_until(MIN, is_break));
    assert_near(when(&sim, is_break).unwrap(), 20 * MIN, SEC);
    assert!(!breaks(&sim.take())[0].can_snooze);
    assert_eq!(rejection(&sim.user(Intent::Snooze { minutes: 1 })).as_deref(), WHY);
    assert_eq!(sim.ui().phase, "break");
    assert!(!events(&sim).iter().any(|e| matches!(e, Event::Snoozed { .. })));
}

/// Proves DSC-3 AC5.
#[test]
fn the_heads_up_follows_a_change_of_strictness() {
    let mut sim = fresh();
    sim.work(19 * MIN + 10 * SEC);
    assert!(toasts(&sim.take())[0].can_snooze);
    let mut change = |strictness| {
        let mut s = sim.engine.settings().clone();
        s.strictness = strictness;
        toasts(&sim.send(Input::SettingsChanged(Box::new(s))))
    };
    let t = change(Strictness::Strict);
    assert_eq!((t.len(), t[0].secs, t[0].can_snooze, t[0].can_skip), (1, 50, false, false));
    assert!(change(Strictness::Strict).is_empty(), "nothing changed: not sent again");
    assert!(change(Strictness::Relaxed)[0].can_snooze);
    assert!(change(Strictness::Balanced).is_empty(), "the same buttons: not sent again");
    // once it's gone, a change doesn't bring it back
    sim.user(Intent::DismissToast);
    let mut s = sim.engine.settings().clone();
    s.strictness = Strictness::Strict;
    assert!(toasts(&sim.send(Input::SettingsChanged(Box::new(s)))).is_empty());
}

/// Proves DSC-1 AC5.
#[test]
fn strict_keeps_a_snooze_already_taken() {
    let mut sim = fresh();
    sim.work(19 * MIN + 10 * SEC);
    sim.user(Intent::Snooze { minutes: 5 });
    let mut s = sim.engine.settings().clone();
    s.strictness = Strictness::Strict;
    sim.send(Input::SettingsChanged(Box::new(s)));
    assert_eq!((sim.ui().next_in, sim.ui().snoozed), (5 * 60, true));
    assert!(rejection(&sim.user(Intent::Snooze { minutes: 5 })).is_some());
    assert_eq!(sim.ui().next_in, 5 * 60);
}

/// DSC-7: a skip uses up the break's place.
/// Proves DSC-7 AC1.
#[test]
fn skip_before_the_break_uses_its_slot() {
    let mut sim = fresh();
    sim.work(19 * MIN + 10 * SEC);
    sim.user(Intent::Skip);
    assert_eq!(events(&sim), [Event::Skipped]);
    assert_eq!(sim.ui().next_in, 20 * 60);
    assert!(sim.work_until(21 * MIN, is_break));
    assert_eq!(breaks(&sim.take())[0].kind, BreakKind::Short); // second slot
    assert!(sim.work_until(MIN, is_end));
    assert!(sim.work_until(21 * MIN, is_break));
    assert_eq!(breaks(&sim.take())[0].kind, BreakKind::Long); // third
}

/// Proves ADB-8 AC1.
#[test]
fn after_a_break_the_count_waits_for_the_person() {
    let mut sim = fresh();
    assert!(sim.work_until(21 * MIN, is_end));
    // still away from the desk when the break ends by itself: the next stretch hasn't started
    sim.away(45 * SEC);
    assert_eq!((sim.ui().phase, sim.ui().next_in), ("working", 20 * 60));
    // the first input starts it
    sim.work(10 * SEC);
    assert_near(sim.ui().next_in, 20 * 60 - 10, 1);
    // staying away past the idle limit turns into plain absence, with nothing counted meanwhile
    assert!(sim.work_until(21 * MIN, is_end));
    sim.away(2 * MIN);
    assert_eq!((sim.ui().phase, sim.ui().next_in), ("away", 20 * 60));
}

/// Proves ADB-8 AC2.
#[test]
fn ending_a_break_by_hand_counts_at_once() {
    let mut sim = fresh();
    sim.work(MIN);
    sim.user(Intent::StartLong);
    sim.work(4 * MIN + 30 * SEC);
    assert!(sim.user(Intent::EndEarly).contains(&Effect::DismissBreak(End::Completed)));
    sim.away(30 * SEC); // reading something: they were just at the Mac, so this is work time
    assert_near(sim.ui().next_in, 20 * 60 - 30, 1);
}

// ── End break per kind (BRK-5, DSC-6) ──────────────────────────────────────────────────────────────

/// Proves BRK-5 AC1; DSC-6 AC2.
#[test]
fn short_breaks_never_end_early() {
    let mut sim = fresh();
    assert!(sim.work_until(21 * MIN, is_break));
    let fx = sim.user(Intent::StartLong);
    assert_eq!(rejection(&fx).as_deref(), Some("A break is already running"));
    sim.work(19 * SEC);
    assert!(!sim.ui().in_break.unwrap().can_end);
    assert_eq!(rejection(&sim.user(Intent::EndEarly)).as_deref(), Some("Short breaks don't end early"));
}

/// Proves BRK-5 AC2; DSC-6 AC1.
#[test]
fn long_breaks_end_after_the_set_share() {
    // default 80 %: 4 min of 5
    let mut sim = fresh();
    sim.user(Intent::StartLong);
    sim.work(3 * MIN + 59 * SEC);
    assert!(!sim.ui().in_break.unwrap().can_end);
    assert_eq!(rejection(&sim.user(Intent::EndEarly)).as_deref(), Some("The break can end once 80% has passed"));
    sim.work(SEC);
    assert!(sim.ui().in_break.unwrap().can_end, "End break shows (and the overlay hides Skip)");
    assert!(sim.user(Intent::EndEarly).contains(&Effect::DismissBreak(End::Completed)));
    assert!(
        segments(&sim).iter().any(|s| s.2 == Segment::Break { kind: BreakKind::Long, outcome: Outcome::Completed })
    );

    // 50 %: refused at 49 %, allowed at 50 %
    let mut sim = with(|s| (s.end_long_after, s.long_for_secs) = (50, 100));
    sim.user(Intent::StartLong);
    sim.work(49 * SEC);
    assert!(rejection(&sim.user(Intent::EndEarly)).is_some());
    sim.work(SEC);
    assert!(sim.user(Intent::EndEarly).contains(&Effect::DismissBreak(End::Completed)));

    // never
    let mut sim = with(|s| s.end_long_after = 0);
    sim.user(Intent::StartLong);
    sim.work(4 * MIN + 50 * SEC);
    assert!(!sim.ui().in_break.unwrap().can_end);
    assert_eq!(
        rejection(&sim.user(Intent::EndEarly)).as_deref(),
        Some("Long breaks can't be ended early (Discipline settings)")
    );
    assert!(sim.work_until(MIN, is_end), "it still ends by itself");
}

/// Proves BRK-6 AC1.
#[test]
fn wait_for_done_counts_overtime() {
    let mut sim = with(|s| s.wait_for_done = true);
    assert!(sim.work_until(21 * MIN, is_break));
    sim.work(40 * SEC);
    assert!(!sim.log.iter().any(|(_, e)| is_end(e)));
    let p = sim.ui().in_break.unwrap();
    assert!(p.overtime && p.elapsed >= 40);
    assert!(sim.user(Intent::Done).contains(&Effect::DismissBreak(End::Completed)));
}

/// Proves PRE-1 AC6; DSC-2 AC1.
#[test]
fn snooze_from_the_heads_up_and_the_break() {
    let mut sim = fresh();
    sim.work(19 * MIN + 10 * SEC);
    sim.user(Intent::Snooze { minutes: 5 });
    assert_eq!(sim.ui().next_in, 5 * 60);
    assert!(sim.work_until(6 * MIN, is_break));
    assert_near(when(&sim, is_break).unwrap(), 24 * MIN + 10 * SEC, SEC);
    // the heads-up came back for the snoozed break
    assert_eq!(sim.log.iter().filter(|(_, e)| matches!(e, Effect::ShowToast(_))).count(), 2);

    sim.user(Intent::Snooze { minutes: 1 });
    sim.take();
    assert_eq!(sim.ui().phase, "working");
    assert_eq!(sim.ui().snoozes_left, Some(0), "2 per session");
    assert_eq!(
        en(&sim.ui().snooze_out).as_deref(),
        Some("No snoozes left until you take a break"),
        "the panel says why"
    );
    assert!(sim.work_until(2 * MIN, is_break));
    assert!(!breaks(&sim.take())[0].can_snooze);
    assert_eq!(
        rejection(&sim.user(Intent::Snooze { minutes: 1 })).as_deref(),
        Some("No snoozes left until you take a break")
    );
    assert_eq!(events(&sim).iter().filter(|e| matches!(e, Event::Snoozed { .. })).count(), 2);
    // a completed break resets the session count
    assert!(sim.work_until(MIN, is_end));
    assert_eq!(sim.ui().snoozes_left, Some(2));
    assert_eq!(sim.ui().snooze_out, None);
    // with nothing showing (menu, shortcut) a snooze pushes the next break back
    sim.work(5 * MIN);
    assert!(rejection(&sim.user(Intent::Snooze { minutes: 10 })).is_none());
    assert_eq!(sim.ui().next_in, 25 * 60);
    sim.away(90 * SEC); // absence doesn't undo the postponement
    sim.work(SEC);
    assert!((25 * 60..=25 * 60 + 1).contains(&sim.ui().next_in), "{:?}", sim.ui());
}

/// Proves PRE-1 AC7.
#[test]
fn every_snooze_waits_its_whole_length_even_past_the_interval() {
    for minutes in [1, 5, 15] {
        let mut sim = with(|s| (s.short_every_secs, s.snooze_per_session) = (60, 0));
        // from the heads-up
        sim.work(30 * SEC);
        assert!(sim.take().iter().any(|e| matches!(e, Effect::ShowToast(_))), "heads-up");
        assert!(rejection(&sim.user(Intent::Snooze { minutes })).is_none());
        assert_eq!(sim.ui().next_in, i64::from(minutes) * 60, "+{minutes} from the heads-up");
        assert!(sim.work_until(i64::from(minutes) * MIN + SEC, is_break));
        // from the break
        sim.user(Intent::Snooze { minutes });
        assert_eq!(sim.ui().phase, "working");
        assert_eq!(sim.ui().next_in, i64::from(minutes) * 60, "+{minutes} from the break");
    }
}

/// Proves PRE-1 AC3.
#[test]
fn the_heads_up_goes_when_the_break_moves_away_and_comes_back_when_it_is_near() {
    let mut sim = with(|s| s.short_every_secs = 120);
    sim.work(70 * SEC); // 50 s to go, heads-up 60 s before
    assert!(sim.take().iter().any(|e| matches!(e, Effect::ShowToast(_))));
    let mut s = sim.engine.settings().clone();
    s.short_every_secs = 600;
    sim.send(Input::SettingsChanged(Box::new(s)));
    sim.work(SEC);
    assert!(sim.take().contains(&Effect::HideToast), "8 min to go now: the heads-up goes");
    sim.work(468 * SEC); // 61 s to go
    assert!(!sim.take().iter().any(|e| matches!(e, Effect::ShowToast(_))));
    sim.work(2 * SEC);
    assert!(sim.take().iter().any(|e| matches!(e, Effect::ShowToast(_))), "back 60 s before");
}

/// Proves PRE-1 AC4; DSC-3 AC1; NOT-5 AC1.
#[test]
fn the_heads_up_says_why_it_cant_snooze() {
    let mut sim = with(|s| (s.short_every_secs, s.snooze_per_day, s.snooze_per_session) = (120, 1, 0));
    sim.work(70 * SEC);
    let t = toasts(&sim.take());
    assert_eq!((t[0].can_snooze, t[0].snooze_out.clone()), (true, None));
    sim.user(Intent::Snooze { minutes: 5 });
    sim.work(4 * MIN + SEC);
    let t = toasts(&sim.take());
    assert_eq!((t[0].can_snooze, en(&t[0].snooze_out).as_deref()), (false, Some("No snoozes left today")));
}

/// Proves PRE-1 AC5.
#[test]
fn the_heads_up_shows_at_most_half_the_interval_before() {
    // 60 s breaks with a 60 s heads-up: it comes 30 s before, not as soon as the stretch starts
    let mut sim = with(|s| (s.short_every_secs, s.heads_up_lead) = (60, 60));
    sim.work(29 * SEC);
    assert!(toasts(&sim.take()).is_empty());
    sim.work(2 * SEC);
    assert_eq!(toasts(&sim.take())[0].secs, 30);
    // a longer interval leaves the setting as it is
    let mut sim = with(|s| (s.short_every_secs, s.heads_up_lead) = (600, 60));
    sim.work(539 * SEC);
    assert!(toasts(&sim.take()).is_empty());
    sim.work(2 * SEC);
    assert_eq!(toasts(&sim.take())[0].secs, 60);
}

/// Proves PRE-1 AC8.
#[test]
fn a_new_interval_wins_over_a_snooze() {
    // 1 min breaks, the heads-up 30 s before, +15 from it: 15 min to go
    let mut sim = with(|s| (s.short_every_secs, s.heads_up_lead, s.snooze_per_session) = (60, 60, 0));
    sim.work(31 * SEC);
    assert!(!toasts(&sim.take()).is_empty(), "heads-up 30 s before");
    sim.user(Intent::Snooze { minutes: 15 });
    assert_eq!((sim.ui().next_in, sim.ui().snoozed), (15 * 60, true));
    // other settings leave the snooze alone
    let mut s = sim.engine.settings().clone();
    s.short_for_secs = 30;
    sim.send(Input::SettingsChanged(Box::new(s.clone())));
    assert_eq!((sim.ui().next_in, sim.ui().snoozed), (15 * 60, true));
    // the interval to 2 min: the snooze goes, and 2 min count from the 31 s worked
    s.short_every_secs = 120;
    sim.send(Input::SettingsChanged(Box::new(s.clone())));
    assert_eq!((sim.ui().next_in, sim.ui().snoozed), (89, false));
    assert!(sim.work_until(90 * SEC, is_break));
    assert_near(sim.t(), 31 * SEC + 89 * SEC, SEC);

    // snoozed from the break itself, then a longer interval: back to the work done, with room for the heads-up
    sim.user(Intent::Snooze { minutes: 15 });
    assert_eq!(sim.ui().next_in, 15 * 60);
    s.short_every_secs = 180;
    sim.send(Input::SettingsChanged(Box::new(s.clone())));
    assert_eq!((sim.ui().next_in, sim.ui().snoozed), (60, false));

    // a snooze from the menu (nothing showing) is taken back the same way
    let mut sim = with(|s| (s.short_every_secs, s.snooze_per_session) = (600, 0));
    sim.work(2 * MIN);
    sim.user(Intent::Snooze { minutes: 10 });
    assert_eq!(sim.ui().next_in, 18 * 60);
    let mut s = sim.engine.settings().clone();
    s.short_every_secs = 300;
    sim.send(Input::SettingsChanged(Box::new(s)));
    assert_eq!((sim.ui().next_in, sim.ui().snoozed), (3 * 60, false));
}

/// Proves PRE-1 AC9.
#[test]
fn the_ui_says_when_the_coming_break_was_snoozed() {
    let mut sim = with(|s| (s.short_every_secs, s.snooze_per_session) = (120, 0));
    assert!(!sim.ui().snoozed);
    sim.work(70 * SEC);
    sim.user(Intent::Snooze { minutes: 5 });
    assert!(sim.ui().snoozed, "snoozed from the heads-up");
    // it carries over a restart
    let saved = sim.engine.save(sim.now);
    assert!(Engine::restore(sim.engine.settings().clone(), &saved, sim.now).ui(sim.now).snoozed);
    // taking the break starts the count over: not snoozed any more
    assert!(sim.work_until(6 * MIN, is_break));
    assert!(!sim.ui().snoozed, "not while the break is on");
    assert!(sim.work_until(MIN, is_end));
    assert!(!sim.ui().snoozed);
    // a snooze from the menu, with nothing showing, counts too; skipping clears it
    sim.user(Intent::Snooze { minutes: 10 });
    assert!(sim.ui().snoozed);
    sim.user(Intent::Skip);
    assert!(!sim.ui().snoozed);
}

/// Proves DSC-2 AC2.
#[test]
fn snooze_limit_per_day_resets_at_4am() {
    let start = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap().and_hms_opt(20, 0, 0).unwrap();
    let mut s = Settings::default();
    (s.short_every_secs, s.snooze_per_day, s.snooze_per_session) = (60, 3, 0);
    let mut sim = Sim::at(s, start);
    for _ in 0..3 {
        assert!(sim.work_until(2 * MIN, is_break));
        assert!(rejection(&sim.user(Intent::Snooze { minutes: 1 })).is_none());
    }
    assert!(sim.work_until(2 * MIN, is_break));
    assert_eq!(rejection(&sim.user(Intent::Snooze { minutes: 1 })).as_deref(), Some("No snoozes left today"));
    sim.work(30 * SEC);

    sim.sleep(7 * 3_600_000 + 30 * MIN); // 03:30 the next morning: still the same day
    assert_eq!(sim.now.local.format("%H").to_string(), "03");
    assert_eq!(sim.ui().snoozes_left, Some(0));
    sim.sleep(MIN * 31); // 04:01
    sim.work(SEC);
    assert_eq!(sim.ui().snoozes_left, Some(3));
}

/// Proves SCH-6 AC1.
#[test]
fn pause_and_resume() {
    let mut sim = fresh();
    sim.work(10 * MIN);
    sim.user(Intent::Pause { until: PauseFor::Minutes(15) });
    assert_eq!(sim.ui().phase, "paused");
    assert_eq!(sim.ui().paused_for, Some(15 * 60));
    assert!(rejection(&sim.user(Intent::Skip)).is_some());
    sim.work(15 * MIN);
    assert_eq!(sim.ui().phase, "working");
    assert_eq!(events(&sim), [Event::Paused, Event::Resumed]);
    assert!(sim.work_until(11 * MIN, is_break));
    assert_near(when(&sim, is_break).unwrap(), 35 * MIN, 2 * SEC);

    // resuming right before a due break leaves room for the heads-up
    let mut sim = fresh();
    sim.work(19 * MIN + 55 * SEC);
    sim.user(Intent::Pause { until: PauseFor::Minutes(15) });
    sim.work(15 * MIN);
    assert!((58..=60).contains(&sim.ui().next_in));
    assert!(sim.work_until(2 * MIN, is_break));
    assert!(sim.log.iter().any(|(_, e)| matches!(e, Effect::ShowToast(_))));

    let mut sim = fresh();
    sim.user(Intent::Pause { until: PauseFor::UntilResumed });
    sim.work(3 * 3_600_000);
    assert_eq!((sim.ui().phase, sim.ui().paused_for), ("paused", None));
    sim.user(Intent::Resume);
    assert!(sim.work_until(21 * MIN, is_break));
    assert!(segments(&sim).iter().any(|s| s.2 == Segment::Paused && s.1 - s.0 == 3 * 3_600_000));

    let mut sim = fresh();
    sim.user(Intent::Pause { until: PauseFor::UntilTomorrow });
    assert_eq!(sim.ui().paused_for, Some(19 * 3600)); // 09:00 → 04:00
}

/// Proves BRK-8 AC1; TYP-3 AC1; SCH-5 AC1.
#[test]
fn breaks_can_start_any_time() {
    let mut sim = fresh();
    sim.work(5 * MIN);
    let b = breaks(&sim.user(Intent::StartAdHoc { secs: 120 }))[0].clone();
    assert_eq!((b.kind, b.secs, b.own.as_ref().map(|o| o.name.as_str())), (BreakKind::Own, 120, Some("Custom break")));
    assert!(sim.work_until(3 * MIN, is_end));
    assert_near(when(&sim, is_end).unwrap(), 7 * MIN, SEC);
    assert_eq!(sim.ui().next_in, 20 * 60);

    let b = breaks(&sim.user(Intent::StartLong))[0].clone();
    assert_eq!((b.kind, b.secs), (BreakKind::Long, 300));
    assert!(sim.take().contains(&Effect::KeepAwake(true)));
    assert!(sim.work_until(6 * MIN, is_end));
    assert!(sim.take().contains(&Effect::KeepAwake(false)));
}

// ── work hours (SCH-3) ─────────────────────────────────────────────────────────────────────────────

/// Proves SCH-3 AC1.
#[test]
fn work_hours_across_midnight() {
    let start = NaiveDate::from_ymd_opt(2026, 3, 13).unwrap().and_hms_opt(21, 50, 0).unwrap(); // Friday
    let mut s = Settings::default();
    (s.work_hours, s.work_start, s.work_end) = (true, "22:00".into(), "02:00".into());
    let mut sim = Sim::at(s, start);
    sim.work(SEC);
    assert_eq!(sim.ui().phase, "off-hours");
    sim.work(10 * MIN);
    assert_eq!(sim.ui().phase, "working");
    assert!(sim.work_until(21 * MIN, is_break));
    assert_eq!(sim.clock(when(&sim, is_break).unwrap()), "22:20:00");
    sim.work(3 * 3_600_000 + 50 * MIN); // to 02:..
    assert_eq!(sim.ui().phase, "off-hours");
    for (t, e) in &sim.log {
        let at = sim.clock(*t);
        assert!(!is_break(e) || at.as_str() >= "22:00:00" || at.as_str() < "02:00:00", "break at {at}");
    }

    // the overnight stretch belongs to Friday, so Saturday 22:00 is off
    let sat = NaiveDate::from_ymd_opt(2026, 3, 14).unwrap().and_hms_opt(23, 0, 0).unwrap();
    let mut s = Settings::default();
    (s.work_hours, s.work_start, s.work_end) = (true, "22:00".into(), "02:00".into());
    let mut sim = Sim::at(s, sat);
    sim.work(SEC);
    assert_eq!(sim.ui().phase, "off-hours");
}

/// Proves SCH-3 AC2.
#[test]
fn work_hours_per_day() {
    // weekdays 09:00–18:00 (the shared hours), Saturday 10:00–13:00, Sunday off
    let mut s = Settings::default();
    (s.work_hours, s.work_same_hours) = (true, false);
    s.work_days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].map(String::from).to_vec();
    let hours = |a: &str, b: &str| DayHours { start: a.into(), end: b.into() };
    s.work_by_day.insert("Sat".into(), hours("10:00", "13:00"));
    let day = |d: u32, hm: &str| {
        let t = crate::settings::parse_hm(hm).unwrap();
        NaiveDate::from_ymd_opt(2026, 3, d).unwrap().and_time(t) // 9 March 2026 is a Monday
    };
    let phase = |s: &Settings, at| {
        let mut sim = Sim::at(s.clone(), at);
        sim.work(SEC);
        sim.ui().phase
    };
    assert_eq!(phase(&s, day(9, "09:30")), "working", "Monday: the shared hours");
    assert_eq!(phase(&s, day(9, "18:30")), "off-hours");
    assert_eq!(phase(&s, day(14, "09:30")), "off-hours", "Saturday: only its own");
    assert_eq!(phase(&s, day(14, "12:30")), "working");
    assert_eq!(phase(&s, day(15, "11:00")), "off-hours", "Sunday is off");

    // into Saturday's hours and out of them, as the clock runs
    let mut sim = Sim::at(s.clone(), day(14, "09:55"));
    sim.work(SEC);
    assert_eq!(sim.ui().phase, "off-hours");
    sim.work(10 * MIN);
    assert_eq!(sim.ui().phase, "working");
    sim.work(3 * 3_600_000);
    assert_eq!(sim.ui().phase, "off-hours");
    assert!(sim.log.iter().all(|(t, e)| !is_break(e) || ("10:00:00".."13:00:00").contains(&sim.clock(*t).as_str())));

    // an overnight Friday still covers early Saturday when Saturday is off…
    s.work_days.retain(|d| d != "Sat");
    s.work_by_day.insert("Fri".into(), hours("22:00", "02:00"));
    assert_eq!(phase(&s, day(13, "21:30")), "off-hours");
    assert_eq!(phase(&s, day(14, "01:30")), "working");
    assert_eq!(phase(&s, day(14, "02:30")), "off-hours");
    // … and when Saturday is on, with its own hours: before them, Friday's night still counts
    s.work_days.push("Sat".into());
    assert_eq!(phase(&s, day(14, "01:30")), "working");
    assert_eq!(phase(&s, day(14, "09:30")), "off-hours");
    s.work_days.retain(|d| d != "Sat");

    // a day whose start is its end is all day
    s.work_days.push("Sun".into());
    s.work_by_day.insert("Sun".into(), hours("07:00", "07:00"));
    assert_eq!(phase(&s, day(15, "05:00")), "working");
    assert_eq!(phase(&s, day(15, "23:30")), "working");

    // Same hours every day again: Saturday uses the shared ones, its own are kept
    s.work_days.push("Sat".into());
    s.work_same_hours = true;
    assert_eq!(phase(&s, day(14, "09:30")), "working");
    assert_eq!(phase(&s, day(14, "01:30")), "off-hours", "Friday's own overnight hours aren't used");
}

// ── persistence and history ────────────────────────────────────────────────────────────────────────

/// Proves SCH-7 AC1.
#[test]
fn state_survives_a_restart() {
    let mut sim = fresh();
    assert!(sim.work_until(25 * MIN, is_end));
    sim.work(10 * MIN);
    let saved: Saved = serde_json::from_str(&serde_json::to_string(&sim.engine.save(sim.now)).unwrap()).unwrap();
    assert_eq!((saved.active / SEC, saved.cycle), (10 * 60, 1));

    let back = Engine::restore(Settings::default(), &saved, sim.now.after(MIN));
    let ui = back.ui(sim.now.after(MIN));
    assert_eq!((ui.active, ui.next_kind), (10 * 60, BreakKind::Short));
    // two breaks in, the next is long… unless the restart came after a long absence
    let back = Engine::restore(Settings::default(), &saved, sim.now.after(10 * MIN));
    assert_eq!(back.ui(sim.now.after(10 * MIN)).active, 0);

    let mut sim = fresh();
    sim.user(Intent::Pause { until: PauseFor::Minutes(30) });
    let saved = sim.engine.save(sim.now);
    let later = sim.now.after(10 * MIN);
    let back = Engine::restore(Settings::default(), &saved, later);
    assert_eq!(back.ui(later).paused_for, Some(20 * 60));
    let back = Engine::restore(Settings::default(), &saved, sim.now.after(31 * MIN));
    assert_eq!(back.ui(sim.now.after(31 * MIN)).phase, "working");
}

/// Proves HIS-1 AC1.
#[test]
fn history_rows_dont_overlap_and_can_be_written() {
    let mut sim = fresh();
    sim.work(25 * MIN);
    sim.away(90 * SEC);
    sim.send(mic());
    sim.work(25 * MIN);
    sim.send(no_holds());
    sim.work(2 * MIN);
    sim.away(5 * MIN);
    sim.work(10 * MIN);
    sim.user(Intent::Pause { until: PauseFor::Minutes(15) });
    sim.work(20 * MIN);
    let fx = sim.engine.shutdown(sim.now);
    sim.log.extend(fx.into_iter().map(|e| (0, e)));

    let mut seg = segments(&sim);
    seg.sort_by_key(|s| s.0);
    for w in seg.windows(2) {
        assert!(w[0].1 <= w[1].0, "{:?} overlaps {:?}", w[0], w[1]);
    }
    for s in &seg {
        assert!(s.1 > s.0);
    }
    let first = seg.first().unwrap().0;
    let last = seg.last().unwrap().1;
    let covered: i64 = seg.iter().map(|s| s.1 - s.0).sum();
    assert_near(covered, last - first, 2 * SEC);

    let dir = std::env::temp_dir().join(format!("sustau-engine-{}", std::process::id()));
    let h = crate::History::open(dir.join("h.db")).unwrap();
    for (_, e) in &sim.log {
        if let Effect::Record(r) = e {
            r.write(&h).unwrap();
        }
    }
    assert!(h.info()["segments"].as_i64().unwrap() >= seg.len() as i64);
    let _ = std::fs::remove_dir_all(dir);
}

/// The crash checkpoint holds exactly what a quit at that moment writes, and the state saved
/// meanwhile is what a quit leaves, so a crash costs at most the time since the last checkpoint.
/// Proves SCH-7 AC2.
#[test]
fn the_crash_checkpoint_is_what_a_quit_would_write() {
    let rows = |fx: Vec<Effect>| -> Vec<Record> {
        fx.into_iter().filter_map(|e| if let Effect::Record(r) = e { Some(r) } else { None }).collect()
    };
    let check = |name: &str, setup: &dyn Fn(&mut Sim), want: &dyn Fn(&[Record]) -> bool| {
        let (mut a, mut b) = (fresh(), fresh());
        setup(&mut a);
        setup(&mut b);
        let closing = a.engine.closing(a.now);
        assert_eq!(a.engine.closing(a.now), closing, "{name}: closing changes nothing");
        let saved = a.engine.save(a.now);
        let quit = rows(b.engine.shutdown(b.now));
        assert_eq!(closing, quit, "{name}: the checkpoint is what a quit writes");
        assert_eq!(saved, b.engine.save(b.now), "{name}: the state saved is what a quit leaves");
        assert!(want(&closing), "{name}: {closing:?}");
        // and it can be written, checkpointed and recovered
        let json = serde_json::to_string(&closing).unwrap();
        assert_eq!(serde_json::from_str::<Vec<Record>>(&json).unwrap(), closing, "{name}: round trip");
    };
    let seg = |r: &Record| {
        if let Record::Segment { start, end, what } = r { Some((end - start, what.clone())) } else { None }
    };

    check("working", &|s| s.work(10 * MIN), &|r| {
        r.len() == 1 && seg(&r[0]).is_some_and(|(len, w)| len == 10 * MIN && w == Segment::Work)
    });
    check(
        "in a call",
        &|s| {
            s.work(MIN);
            s.send(mic());
            s.work(25 * MIN); // the break fell due at 20 min and waits for the call
        },
        &|r| r.iter().filter_map(seg).any(|(_, w)| w == Segment::Held(HoldReason::Call)),
    );
    check(
        "mid-break",
        &|s| {
            assert!(s.work_until(25 * MIN, is_break));
            s.work(8 * SEC);
        },
        &|r| {
            r.len() == 1
                && seg(&r[0]).is_some_and(|(len, w)| {
                    len >= 8 * SEC && w == Segment::Break { kind: BreakKind::Short, outcome: Outcome::Skipped }
                })
        },
    );
    check(
        "mid-Coffee",
        &|s| {
            s.work(5 * MIN);
            s.user(Intent::StartType { id: "coffee".into() });
            s.work(3 * MIN);
        },
        &|r| {
            r.len() == 1
                && seg(&r[0])
                    .is_some_and(|(len, w)| len == 3 * MIN && matches!(w, Segment::Own(o) if o.label == "Coffee"))
        },
    );
    check(
        "a natural break still undoable",
        &|s| {
            s.work(5 * MIN);
            s.away(10 * MIN);
            s.work(5 * SEC);
        },
        &|r| r.iter().any(|x| matches!(x, Record::Event { what: Event::NaturalBreak, .. })),
    );
    check(
        "paused",
        &|s| {
            s.user(Intent::Pause { until: PauseFor::Minutes(30) });
            s.work(5 * MIN);
        },
        &|r| r.iter().filter_map(seg).any(|(len, w)| len == 5 * MIN && w == Segment::Paused),
    );
}

/// During one of your breaks the state saved is the rhythm after it (TYP-4): restored after a crash, the next
/// break is a full interval away, as after a quit.
/// Proves SCH-7 AC3.
#[test]
fn a_crash_during_your_break_restores_the_rhythm_after_it() {
    let mut sim = fresh();
    sim.work(15 * MIN);
    sim.user(Intent::StartType { id: "coffee".into() });
    sim.work(3 * MIN);
    let saved = sim.engine.save(sim.now);
    assert_eq!((saved.active, saved.snoozes_session), (0, 0));
    let later = sim.now.after(MIN);
    let back = Engine::restore(Settings::default(), &saved, later);
    assert_eq!(back.ui(later).next_in, 20 * 60);
}

#[test]
fn intents_round_trip_as_json() {
    let i = Intent::Pause { until: PauseFor::Minutes(15) };
    let v = serde_json::to_value(&i).unwrap();
    assert_eq!(v, serde_json::json!({ "intent": "pause", "until": { "minutes": 15 } }));
    assert_eq!(
        serde_json::from_value::<Intent>(serde_json::json!({ "intent": "snooze", "minutes": 5 })).unwrap(),
        Intent::Snooze { minutes: 5 }
    );
}

// ── your break types (TYP, specs/design/engine.md) ────────────────────────────────────────────────────────────

fn own_segments(sim: &Sim) -> Vec<(i64, i64, OwnBreak)> {
    segments(sim)
        .into_iter()
        .filter_map(|(s, e, what)| if let Segment::Own(o) = what { Some((s, e, o)) } else { None })
        .collect()
}

fn welcomes(sim: &Sim) -> usize {
    sim.log.iter().filter(|(_, e)| matches!(e, Effect::WelcomeBack { .. })).count()
}

/// Two rhythm breaks in, so the next one is long.
fn two_breaks_in(mut sim: Sim) -> Sim {
    for _ in 0..2 {
        assert!(sim.work_until(25 * MIN, is_end));
    }
    assert_eq!(sim.ui().next_kind, BreakKind::Long);
    sim
}

/// Proves TYP-4 AC1.
#[test]
fn lunch_mid_stretch_restarts_the_stretch_and_the_cycle() {
    let mut sim = two_breaks_in(fresh());
    sim.work(10 * MIN);
    let fx = sim.user(Intent::StartType { id: "lunch".into() });
    let b = &breaks(&fx)[0];
    let own = b.own.as_ref().unwrap();
    assert_eq!((b.kind, b.secs, b.skip_in, b.can_snooze), (BreakKind::Own, 45 * 60, None, false));
    assert_eq!(
        (own.id.as_deref(), own.name.as_str(), own.icon.as_str(), own.open),
        (Some("lunch"), "Lunch", "fork", false)
    );
    // TYP-5: a lock type locks, after the break screen (the stage waits for its fade)
    let present = fx.iter().position(is_break).unwrap();
    let lock = fx.iter().position(|e| *e == Effect::LockScreen).expect("locks");
    assert!(present < lock);
    assert_eq!(sim.ui().own.as_ref().map(|o| o.name.as_str()), Some("Lunch"));

    sim.locked(40 * MIN); // back early: unlocking shows the screen with the time left (TYP-7)
    sim.work(SEC);
    let p = sim.ui().in_break.expect("still on the break");
    assert!(p.can_end && !p.can_cancel && p.skip_in.is_none());
    assert_near((p.secs - p.elapsed) * SEC, 5 * MIN, 2 * SEC);
    let t = sim.t();
    assert!(sim.work_until(6 * MIN, is_end));
    let end = sim.log.iter().rev().find(|(_, e)| *e == Effect::DismissBreak(End::Completed)).unwrap().0;
    assert_near(end, t + 5 * MIN, 2 * SEC);

    // the next rhythm break is a full interval after it, and a short one: the cycle restarted
    assert!(sim.work_until(25 * MIN, is_break));
    let b = breaks(&sim.take()).pop().unwrap();
    assert_eq!(b.kind, BreakKind::Short);
    let seg = own_segments(&sim);
    assert_eq!(seg.len(), 1);
    assert_eq!((seg[0].2.type_id.as_deref(), seg[0].2.label.as_str(), seg[0].2.counts), (Some("lunch"), "Lunch", true));
    assert_near(seg[0].1 - seg[0].0, 45 * MIN, 2 * SEC);
    assert_eq!(welcomes(&sim), 0, "locked time on your break is the break, not an absence");
}

/// Proves TYP-4 AC2.
#[test]
fn next_rhythm_break_comes_a_full_interval_after_your_break() {
    let mut sim = fresh();
    sim.work(12 * MIN);
    sim.user(Intent::StartType { id: "walk".into() });
    assert!(sim.work_until(16 * MIN, is_end));
    let end = sim.t();
    sim.take();
    assert!(sim.work_until(25 * MIN, is_break));
    let at = sim.log.iter().rev().find(|(_, e)| is_break(e)).unwrap().0;
    assert_near(at - end, 20 * MIN, 2 * SEC);
}

/// Proves TYP-4 AC3.
#[test]
fn a_break_as_long_as_the_long_one_restarts_the_cycle_a_shorter_one_counts_as_short() {
    // Coffee (10 min) ≥ the long break (5 min): the long one that was next isn't owed any more
    let mut sim = two_breaks_in(fresh());
    sim.user(Intent::StartType { id: "coffee".into() });
    assert!(sim.work_until(11 * MIN, is_end));
    assert_eq!(sim.ui().next_kind, BreakKind::Short);

    // a 2-minute custom break counts as a short one: after one short break, the long one is next
    let mut sim = fresh();
    assert!(sim.work_until(25 * MIN, is_end));
    assert_eq!(sim.ui().next_kind, BreakKind::Short);
    let b = breaks(&sim.user(Intent::StartAdHoc { secs: 120 }))[0].clone();
    assert_eq!((b.secs, b.own.as_ref().map(|o| o.id.is_none())), (120, Some(true)));
    assert!(sim.work_until(3 * MIN, is_end));
    assert_eq!(sim.ui().next_kind, BreakKind::Long);
    let seg = own_segments(&sim);
    assert_eq!((seg[0].2.label.as_str(), seg[0].2.type_id.clone(), seg[0].2.counts), ("Custom break", None, true));
}

/// Proves TYP-4 AC4.
#[test]
fn starting_your_break_resets_snoozes_and_ends_a_pause() {
    let mut sim = fresh();
    sim.work(19 * MIN + 10 * SEC);
    sim.user(Intent::Snooze { minutes: 5 });
    sim.work(4 * MIN + 30 * SEC);
    sim.user(Intent::Snooze { minutes: 5 });
    assert_eq!(sim.ui().snoozes_left, Some(0));
    sim.user(Intent::StartType { id: "coffee".into() });
    assert!(sim.work_until(11 * MIN, is_end));
    assert_eq!(sim.ui().snoozes_left, Some(2), "snoozes in a row reset (TYP-4)");

    let mut sim = fresh();
    sim.user(Intent::Pause { until: PauseFor::UntilResumed });
    sim.work(5 * MIN);
    sim.user(Intent::StartType { id: "walk".into() });
    assert_eq!(sim.ui().phase, "break");
    assert_eq!(events(&sim), [Event::Paused, Event::Resumed]);
    assert!(sim.work_until(16 * MIN, is_end));
    assert_eq!(sim.ui().phase, "working");
}

/// Proves TYP-5 AC3.
#[test]
fn a_screen_type_doesnt_lock_and_keeps_awake_only_if_asked() {
    let mut sim = fresh();
    let fx = sim.user(Intent::StartType { id: "walk".into() });
    assert!(!fx.contains(&Effect::LockScreen));
    assert!(!fx.contains(&Effect::KeepAwake(true)));

    let mut s = Settings::default();
    s.break_types[1].keep_awake = true;
    let mut sim = Sim::new(s);
    assert!(sim.user(Intent::StartType { id: "walk".into() }).contains(&Effect::KeepAwake(true)));
    assert!(sim.work_until(16 * MIN, is_end));
    assert!(sim.take().contains(&Effect::KeepAwake(false)));
}

/// Proves TYP-6 AC1.
#[test]
fn until_im_back_ends_at_the_first_input_after_a_lock() {
    let mut sim = fresh();
    sim.work(5 * MIN);
    let fx = sim.user(Intent::StartType { id: "stepping-out".into() });
    let b = &breaks(&fx)[0];
    assert!(b.own.as_ref().unwrap().open && b.secs == 0);
    assert!(fx.contains(&Effect::LockScreen));
    sim.work(2 * SEC); // the lock happens a moment later: nothing ends meanwhile
    assert_eq!(sim.ui().phase, "break");
    sim.locked(25 * MIN);
    assert_eq!(sim.ui().phase, "break", "still out, the time counts up");
    assert!(sim.ui().in_break.unwrap().elapsed >= 25 * 60);
    sim.work(SEC);
    assert_eq!(sim.ui().phase, "working");
    let seg = own_segments(&sim);
    assert_eq!(seg.len(), 1);
    assert_eq!((seg[0].2.label.as_str(), seg[0].2.counts), ("Stepping out", false));
    assert_near(seg[0].1 - seg[0].0, 25 * MIN, 3 * SEC);
    assert_eq!(welcomes(&sim), 0);
    assert!(!segments(&sim).iter().any(|s| s.2 == Segment::Away), "labelled away time, not a separate absence");
    assert_eq!(sim.ui().next_in, 20 * 60, "the stretch restarted");

    // or by pressing I'm back (End break)
    let mut sim = fresh();
    sim.user(Intent::StartType { id: "stepping-out".into() });
    sim.work(3 * MIN);
    assert!(sim.user(Intent::EndEarly).contains(&Effect::DismissBreak(End::Completed)));

    // a screen type until I'm back: idle for P, then input
    let mut s = Settings::default();
    s.break_types[1].secs = None;
    let mut sim = Sim::new(s);
    sim.user(Intent::StartType { id: "walk".into() });
    sim.work(30 * SEC); // reading the screen: still on the break
    sim.away(10 * MIN);
    assert_eq!(sim.ui().phase, "break");
    sim.work(SEC);
    assert_eq!(sim.ui().phase, "working");
}

/// Proves TYP-7 AC1.
#[test]
fn back_late_is_one_break_with_no_welcome_back() {
    // Walk (15 min, break screen): out for 20 min
    let mut sim = fresh();
    sim.work(5 * MIN);
    sim.user(Intent::StartType { id: "walk".into() });
    let start = sim.t();
    sim.away(20 * MIN);
    // at 15 min the screen closed, with its sound (it was showing); the break stays open
    let end = when(&sim, |e| *e == Effect::DismissBreak(End::Completed)).unwrap();
    assert_near(end - start, 15 * MIN, 2 * SEC);
    assert!(sim.log.iter().any(|(t, e)| *t == end && matches!(e, Effect::PlaySound(_))));
    assert_eq!(sim.ui().phase, "away");
    assert!(own_segments(&sim).is_empty(), "not written until the person is back");
    sim.work(SEC);
    let seg = own_segments(&sim);
    assert_eq!(seg.len(), 1);
    assert_near(seg[0].1 - seg[0].0, 20 * MIN, 2 * SEC);
    assert_eq!(welcomes(&sim), 0);
    assert!(!segments(&sim).iter().any(|s| s.2 == Segment::Away));
    // the next stretch starts at that first input
    assert_eq!(sim.ui().next_in, 20 * 60);
    assert_eq!(sim.log.iter().filter(|(_, e)| is_end(e)).count(), 1, "the screen went once");

    // Lunch (locks): unlocked 5 min late; no end sound behind the lock screen
    let mut sim = fresh();
    sim.user(Intent::StartType { id: "lunch".into() });
    sim.take();
    sim.locked(50 * MIN);
    let fx = sim.take();
    assert!(fx.contains(&Effect::DismissBreak(End::Completed)));
    assert!(!fx.iter().any(|e| matches!(e, Effect::PlaySound(_))), "the screen wasn't showing");
    sim.work(SEC);
    let seg = own_segments(&sim);
    assert_near(seg[0].1 - seg[0].0, 50 * MIN, 2 * SEC);
    assert_eq!((sim.ui().phase, welcomes(&sim)), ("working", 0));

    // back late, then straight into another break: the late one closes first
    let mut sim = fresh();
    sim.user(Intent::StartType { id: "coffee".into() });
    sim.away(12 * MIN);
    sim.user(Intent::StartType { id: "walk".into() });
    assert_eq!(own_segments(&sim).len(), 1);
    assert_eq!(sim.ui().own.unwrap().name, "Walk");
}

/// Proves TYP-5 AC2.
#[test]
fn cancel_in_the_first_minute_records_nothing() {
    let mut sim = two_breaks_in(fresh());
    sim.work(10 * MIN);
    let before = sim.ui();
    sim.user(Intent::StartType { id: "coffee".into() });
    sim.work(30 * SEC);
    assert!(sim.ui().in_break.unwrap().can_cancel);
    assert!(sim.user(Intent::Cancel).contains(&Effect::DismissBreak(End::Cancelled)));
    let ui = sim.ui();
    assert_eq!(
        (ui.phase, ui.active, ui.next_kind),
        ("working", before.active, BreakKind::Long),
        "as if it never started"
    );
    assert!(own_segments(&sim).is_empty());
    // work carries on from the moment the break began: no gap in history
    let seg = segments(&sim);
    sim.work(MIN);
    let last = seg.last().unwrap();
    assert!(seg.windows(2).all(|w| w[0].1 <= w[1].0));
    assert_eq!(last.2, Segment::Work);

    // after the first minute, only End break
    let mut sim = fresh();
    sim.user(Intent::StartType { id: "coffee".into() });
    sim.work(61 * SEC);
    assert!(!sim.ui().in_break.unwrap().can_cancel);
    assert!(rejection(&sim.user(Intent::Cancel)).unwrap().starts_with("Cancel is only there"));
    assert!(rejection(&fresh().user(Intent::Cancel)).is_some());
}

/// Proves TYP-5 AC1.
#[test]
fn strict_mode_never_blocks_your_own_break() {
    let mut sim = with(|s| (s.strictness, s.snooze_per_day) = (Strictness::Strict, 0));
    let b = breaks(&sim.user(Intent::StartType { id: "coffee".into() }))[0].clone();
    assert_eq!((b.skip_in, b.can_snooze), (None, false));
    let p = sim.ui().in_break.unwrap();
    assert!(p.can_end && p.skip_in.is_none());
    assert!(rejection(&sim.user(Intent::Snooze { minutes: 5 })).unwrap().contains("don't snooze"));
    assert!(rejection(&sim.user(Intent::Skip)).unwrap().contains("End break"));
    sim.work(2 * SEC);
    assert!(sim.user(Intent::EndEarly).contains(&Effect::DismissBreak(End::Completed)), "End break at once");
    assert_near(own_segments(&sim)[0].1 - own_segments(&sim)[0].0, 2 * SEC, SEC);
}

/// Proves TYP-2 AC1.
#[test]
fn unknown_or_switched_off_types_dont_start() {
    let mut sim = fresh();
    assert!(rejection(&sim.user(Intent::StartType { id: "nap".into() })).is_some());
    let mut s = Settings::default();
    s.break_types[0].on = false;
    let mut sim = Sim::new(s);
    assert!(rejection(&sim.user(Intent::StartType { id: "lunch".into() })).is_some());
    assert_eq!(sim.ui().phase, "working");
}

/// Proves TYP-5 AC4.
#[test]
fn quitting_mid_break_keeps_the_time_taken() {
    let mut sim = fresh();
    sim.work(10 * MIN);
    sim.user(Intent::StartType { id: "walk".into() });
    sim.work(5 * MIN);
    let fx = sim.engine.shutdown(sim.now);
    let own = fx.iter().find_map(|e| match e {
        Effect::Record(Record::Segment { start, end, what: Segment::Own(o) }) => Some((end - start, o.label.clone())),
        _ => None,
    });
    assert_eq!(own, Some((5 * MIN, "Walk".into())));
    assert_eq!(sim.engine.save(sim.now).active, 0, "the stretch restarted (TYP-4)");
}

// ── schedules (TYP-9, SCH-4) ───────────────────────────────────────────────────────────────────────

/// Lunch scheduled at `at` every day; the sim starts at `start` (Tuesday 10 March 2026).
fn lunch_at(at: &str, start: &str, f: impl FnOnce(&mut Settings)) -> Sim {
    let mut s = Settings::default();
    s.break_types[0].schedule =
        Some(crate::settings::Schedule { at: at.into(), days: crate::settings::DAYS.map(String::from).to_vec() });
    f(&mut s);
    let t = chrono::NaiveTime::parse_from_str(start, "%H:%M").unwrap();
    Sim::at(s, NaiveDate::from_ymd_opt(2026, 3, 10).unwrap().and_time(t))
}

fn readies(sim: &Sim) -> Vec<String> {
    sim.log
        .iter()
        .filter_map(
            |(t, e)| if let Effect::ShowReady(r) = e { Some(format!("{} {}", sim.clock(*t), r.name)) } else { None },
        )
        .collect()
}

/// Proves TYP-9 AC1; SCH-4 AC1.
#[test]
fn a_scheduled_break_reminds_at_its_time_and_drops_the_rhythm_break_before_it() {
    // rhythm break due 12:25, Lunch at 12:30
    let mut sim = lunch_at("12:30", "12:05", |_| {});
    sim.work(25 * MIN + 30 * SEC);
    assert_eq!(readies(&sim), ["12:30:00 Lunch"]);
    assert!(breaks(&sim.take()).is_empty(), "the 12:25 break was dropped");
    assert!(
        !sim.log.iter().any(|(t, e)| *t >= 15 * MIN && matches!(e, Effect::ShowToast(_))),
        "no heads-up after 12:20"
    );
    let ui = sim.ui();
    assert_eq!(ui.ready.as_ref().map(|r| r.id.as_str()), Some("lunch"));
    assert_eq!((ui.phase, en(&ui.held).as_deref()), ("held", Some("Lunch is ready")));

    // In 10 min: the toast goes, comes back 10 min later (not a snooze: no limits touched)
    let snoozes = sim.ui().snoozes_left;
    assert!(sim.user(Intent::ReadyLater { id: "lunch".into() }).contains(&Effect::HideReady));
    assert_eq!(sim.ui().ready, None);
    sim.work(10 * MIN);
    assert_eq!(readies(&sim), ["12:30:00 Lunch", "12:40:30 Lunch"]);
    assert_eq!(sim.ui().snoozes_left, snoozes);
    assert!(breaks(&sim.take()).is_empty(), "rhythm still waits: Lunch is < 10 min away, then up");

    // Skip today: the rhythm break comes back, with its heads-up first
    sim.user(Intent::SkipToday { id: "lunch".into() });
    let t = sim.t();
    assert!(sim.work_until(2 * MIN, is_break));
    let at = sim.log.iter().rev().find(|(_, e)| is_break(e)).unwrap().0;
    assert_near(at - t, 60 * SEC, 2 * SEC);
    assert!(sim.log.iter().any(|(tt, e)| *tt >= t && matches!(e, Effect::ShowToast(_))));
    assert_eq!(sim.ui().ready, None);
}

/// Proves TYP-9 AC7.
#[test]
fn skip_today_and_a_pending_reminder_survive_a_restart() {
    let mut sim = lunch_at("12:30", "12:00", |_| {});
    sim.work(31 * MIN);
    sim.user(Intent::SkipToday { id: "lunch".into() });
    let saved: Saved = serde_json::from_str(&serde_json::to_string(&sim.engine.save(sim.now)).unwrap()).unwrap();
    assert_eq!(saved.done, ["lunch"]);
    let later = sim.now.after(2 * MIN);
    let mut back = Engine::restore(sim.engine.settings().clone(), &saved, later);
    let fx = back.reduce(later, Input::Tick { idle_ms: 0 });
    assert!(!fx.iter().any(|e| matches!(e, Effect::ShowReady(_))), "a restart doesn't ask again");

    // pending (toast shown, not answered): the row comes back without a new toast
    let mut sim = lunch_at("12:30", "12:00", |_| {});
    sim.work(35 * MIN);
    let saved = sim.engine.save(sim.now);
    assert_eq!(saved.ready.as_ref().map(|r| (r.id.as_str(), r.shown)), Some(("lunch", true)));
    let later = sim.now.after(MIN);
    let mut back = Engine::restore(sim.engine.settings().clone(), &saved, later);
    let fx = back.reduce(later, Input::Tick { idle_ms: 0 });
    assert!(!fx.iter().any(|e| matches!(e, Effect::ShowReady(_))));
    assert_eq!(back.ui(later).ready.map(|r| r.name), Some("Lunch".into()));
    // "In 10 min" survives too
    sim.user(Intent::ReadyLater { id: "lunch".into() });
    let saved = sim.engine.save(sim.now);
    assert_eq!(saved.later.len(), 1);
    let back = Engine::restore(sim.engine.settings().clone(), &saved, sim.now.after(MIN));
    assert_eq!(back.save(sim.now.after(MIN)).later, saved.later);
    // the next day starts clean
    let tomorrow = sim.now.after(24 * 60 * MIN);
    let back = Engine::restore(sim.engine.settings().clone(), &saved, tomorrow);
    let s = back.save(tomorrow);
    assert!(s.done.is_empty() && s.later.is_empty() && s.ready.is_none());
}

/// Proves TYP-9 AC8.
#[test]
fn saved_state_from_before_schedules_loads() {
    let old = r#"{"at":1773133200000,"active":600000,"cycle":1,"day":"2026-03-10","snoozesToday":2,
                  "snoozesSession":1,"paused":false,"pausedUntil":null}"#;
    let saved: Saved = serde_json::from_str(old).unwrap();
    assert!(saved.done.is_empty() && saved.later.is_empty() && saved.ready.is_none() && saved.snoozed_by.is_none());
    assert_eq!(saved.active, 600_000);
}

/// Proves TYP-9 AC2; NOT-8 AC1.
#[test]
fn the_reminder_toast_goes_after_2_minutes_and_the_row_after_an_hour() {
    let mut sim = lunch_at("12:30", "12:25", |s| s.short_every_secs = 3600);
    sim.work(5 * MIN);
    assert_eq!(readies(&sim).len(), 1);
    sim.take();
    sim.work(2 * MIN);
    assert!(sim.take().contains(&Effect::HideReady));
    assert!(sim.ui().ready.is_some(), "the panel row stays");
    sim.work(57 * MIN);
    assert!(sim.ui().ready.is_some());
    sim.work(2 * MIN);
    assert_eq!(sim.ui().ready, None, "an hour after its time, it's gone");
    sim.work(30 * MIN);
    assert_eq!(readies(&sim).len(), 1);
}

/// Proves TYP-9 AC3.
#[test]
fn dismissing_the_reminder_keeps_the_row_and_lets_the_rhythm_go_on() {
    let mut sim = lunch_at("12:30", "12:10", |_| {});
    sim.work(20 * MIN + 5 * SEC); // the rhythm break (due 12:30) waits behind Lunch
    assert_eq!(readies(&sim).len(), 1);
    sim.user(Intent::DismissToast);
    assert!(sim.ui().ready.is_some());
    let t = sim.t();
    assert!(sim.work_until(2 * MIN, is_break));
    assert_near(sim.log.iter().rev().find(|(_, e)| is_break(e)).unwrap().0 - t, 60 * SEC, 2 * SEC);
    // Start from the row
    assert!(sim.work_until(MIN, is_end));
    let fx = sim.user(Intent::StartType { id: "lunch".into() });
    assert_eq!(breaks(&fx)[0].own.as_ref().unwrap().name, "Lunch");
    assert_eq!(sim.ui().ready, None);
}

/// Proves TYP-9 AC4.
#[test]
fn a_call_or_a_running_break_holds_the_reminder() {
    let mut sim = lunch_at("12:30", "12:20", |s| s.short_every_secs = 3600);
    sim.work(9 * MIN);
    sim.send(mic());
    sim.work(11 * MIN); // the call runs to 12:40
    assert!(readies(&sim).is_empty());
    sim.send(no_holds());
    sim.work(SEC);
    assert_eq!(readies(&sim), ["12:40:01 Lunch"], "on the first tick after the call");

    // a break of yours started before its time and still running at 12:30 (more than an hour early: it doesn't
    // count as Lunch), then the reminder
    let mut sim = lunch_at("12:30", "11:00", |s| s.short_every_secs = 3600);
    sim.work(MIN);
    sim.user(Intent::StartAdHoc { secs: 100 * 60 });
    assert!(sim.work_until(2 * 3_600_000, is_end));
    assert_eq!(sim.clock(when(&sim, is_end).unwrap()), "12:41:00");
    sim.work(SEC);
    assert_eq!(readies(&sim), ["12:41:01 Lunch"]);
}

/// Proves TYP-9 AC5.
#[test]
fn starting_it_within_an_hour_before_counts_as_todays() {
    // Walk scheduled 12:30, taken at 12:00: no reminder at 12:30
    let mut sim = lunch_at("12:30", "12:00", |s| {
        s.break_types[1].schedule = s.break_types[0].schedule.take();
        s.short_every_secs = 3600;
    });
    sim.user(Intent::StartType { id: "walk".into() });
    sim.work(45 * MIN);
    assert!(readies(&sim).is_empty());
    // taken at 11:00, more than an hour before: the reminder still comes
    let mut sim = lunch_at("12:30", "11:00", |s| {
        s.break_types[1].schedule = s.break_types[0].schedule.take();
        s.short_every_secs = 3 * 3600;
    });
    sim.user(Intent::StartType { id: "walk".into() });
    sim.work(91 * MIN);
    assert_eq!(readies(&sim), ["12:30:00 Walk"]);
    // and starting it from its reminder answers it
    sim.user(Intent::StartType { id: "walk".into() });
    assert_eq!(sim.ui().ready, None);
    // cancelling puts the reminder back as the row, without another toast
    sim.work(5 * SEC);
    sim.user(Intent::Cancel);
    assert_eq!(sim.ui().ready.map(|r| r.id), Some("walk".into()));
    sim.work(MIN);
    assert_eq!(readies(&sim).len(), 1);
}

/// Proves TYP-9 AC6.
#[test]
fn nothing_fires_outside_work_hours_or_on_other_days() {
    let mut sim = lunch_at("12:30", "12:00", |s| (s.work_hours, s.work_start) = (true, "13:00".into()));
    sim.work(2 * 3_600_000);
    assert!(readies(&sim).is_empty());
    let mut sim = lunch_at("12:30", "12:00", |s| s.break_types[0].schedule.as_mut().unwrap().days = vec!["Mon".into()]);
    sim.work(60 * MIN);
    assert!(readies(&sim).is_empty(), "the sim's day is a Tuesday");
}

/// Proves TYP-9a AC1.
#[test]
fn away_at_lunch_time_asks_was_that_lunch() {
    // away 12:20–13:10, Lunch (45 min) at 12:30
    let mut sim = lunch_at("12:30", "12:00", |_| {});
    sim.work(20 * MIN);
    sim.away(50 * MIN);
    sim.work(SEC);
    let maybe = sim.log.iter().find_map(|(_, e)| match e {
        Effect::WelcomeBack { maybe, undo_secs, .. } => Some((maybe.clone(), *undo_secs)),
        _ => None,
    });
    let (maybe, undo_secs) = maybe.expect("welcome back");
    assert_eq!((maybe.map(|m| m.name), undo_secs), (Some("Lunch".into()), 20));
    assert!(readies(&sim).is_empty(), "no reminder while asking");
    sim.work(5 * SEC);
    sim.user(Intent::LabelAbsence { id: "lunch".into() });
    sim.work(30 * SEC);
    let seg = own_segments(&sim);
    assert_eq!(seg.len(), 1);
    assert_eq!((seg[0].2.label.as_str(), seg[0].2.counts), ("Lunch", true));
    assert_near(seg[0].1 - seg[0].0, 50 * MIN, 2 * SEC);
    assert!(!segments(&sim).iter().any(|s| s.2 == Segment::Away));
    assert!(!events(&sim).contains(&Event::NaturalBreak));
    assert!(readies(&sim).is_empty() && sim.ui().ready.is_none(), "Lunch is done for today");

    // No (or no answer): a natural break as now, and the reminder shows next
    let mut sim = lunch_at("12:30", "12:00", |_| {});
    sim.work(20 * MIN);
    sim.away(50 * MIN);
    sim.work(SEC);
    sim.user(Intent::DismissToast);
    sim.work(SEC);
    assert!(segments(&sim).iter().any(|s| s.2 == Segment::Away));
    assert!(events(&sim).contains(&Event::NaturalBreak));
    assert_eq!(readies(&sim).len(), 1);

    let mut sim = lunch_at("12:30", "12:00", |_| {});
    sim.work(20 * MIN);
    sim.away(50 * MIN);
    sim.work(25 * SEC);
    assert!(events(&sim).contains(&Event::NaturalBreak));
    assert_eq!(readies(&sim).len(), 1);

    // away for less than its length: a plain welcome back, then the reminder
    let mut sim = lunch_at("12:30", "12:00", |_| {});
    sim.work(25 * MIN);
    sim.away(15 * MIN);
    sim.work(SEC);
    assert!(sim.log.iter().any(|(_, e)| matches!(e, Effect::WelcomeBack { maybe: None, undo_secs: 20, .. })));
    sim.work(25 * SEC);
    assert_eq!(readies(&sim).len(), 1, "one toast at a time: after the welcome back");

    // back more than an hour after its time: nothing
    let mut sim = lunch_at("12:30", "12:00", |_| {});
    sim.work(20 * MIN);
    sim.away(80 * MIN);
    sim.work(30 * SEC);
    assert!(readies(&sim).is_empty());
    assert!(sim.log.iter().any(|(_, e)| matches!(e, Effect::WelcomeBack { maybe: None, .. })));
}

/// Proves TYP-8 AC1.
#[test]
fn history_with_your_breaks_has_no_gaps_and_counts_them() {
    let mut sim = lunch_at("12:30", "12:00", |_| {});
    sim.work(20 * MIN);
    sim.away(50 * MIN);
    sim.work(SEC);
    sim.user(Intent::LabelAbsence { id: "lunch".into() });
    sim.work(10 * MIN);
    sim.user(Intent::StartType { id: "coffee".into() });
    sim.work(20 * SEC);
    sim.user(Intent::Cancel);
    sim.work(5 * MIN);
    sim.user(Intent::StartType { id: "stepping-out".into() });
    sim.locked(15 * MIN);
    sim.work(25 * MIN);
    sim.user(Intent::StartType { id: "walk".into() });
    sim.away(20 * MIN);
    sim.work(5 * MIN);
    let fx = sim.engine.shutdown(sim.now);
    sim.log.extend(fx.into_iter().map(|e| (0, e)));

    let mut seg = segments(&sim);
    seg.sort_by_key(|s| s.0);
    for w in seg.windows(2) {
        assert!(w[0].1 <= w[1].0, "{:?} overlaps {:?}", w[0], w[1]);
    }
    let covered: i64 = seg.iter().map(|s| s.1 - s.0).sum();
    assert_near(covered, seg.last().unwrap().1 - seg[0].0, 3 * SEC);
    let labels: Vec<_> = own_segments(&sim).iter().map(|s| s.2.label.clone()).collect();
    assert_eq!(labels, ["Lunch", "Stepping out", "Walk"]);

    let dir = std::env::temp_dir().join(format!("sustau-engine-own-{}", std::process::id()));
    let h = crate::History::open(dir.join("h.db")).unwrap();
    for (_, e) in &sim.log {
        if let Effect::Record(r) = e {
            r.write(&h).unwrap();
        }
    }
    let rows: Vec<(String, Option<String>, Option<i64>)> = {
        let c = rusqlite::Connection::open(dir.join("h.db")).unwrap();
        let mut st = c
            .prepare("SELECT break_kind, label, counts FROM segments WHERE break_kind='own' ORDER BY start_ms")
            .unwrap();
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect()
    };
    assert_eq!(
        rows,
        [
            ("own".into(), Some("Lunch".into()), Some(1)),
            ("own".into(), Some("Stepping out".into()), Some(0)),
            ("own".into(), Some("Walk".into()), Some(1)),
        ]
    );
    let _ = std::fs::remove_dir_all(dir);
}

fn cues(fx: &[Effect]) -> Vec<Cue> {
    fx.iter().filter_map(|e| if let Effect::PlaySound(c) = e { Some(*c) } else { None }).collect()
}

/// Proves BRK-7 AC1; SND-3 AC1.
#[test]
fn each_break_moment_has_its_cue() {
    // a short break starts and ends; the stage decides whether it's heard (theme, switches)
    let mut sim = with(|s| s.sound = crate::settings::Sound::None);
    assert!(sim.work_until(21 * MIN, is_break));
    assert_eq!(cues(&sim.take()), [Cue::Start], "the engine doesn't filter: the stage does");
    assert!(sim.work_until(MIN, is_end));
    assert_eq!(cues(&sim.take()), [Cue::End]);

    // the long break arrives fuller
    let mut sim = two_breaks_in(fresh());
    sim.take();
    assert!(sim.work_until(21 * MIN, is_break));
    assert_eq!(cues(&sim.take()), [Cue::StartLong]);

    // your breaks: fuller from the long break's length (Coffee 10 min ≥ 5 min), plain below it
    let mut sim = fresh();
    assert_eq!(cues(&sim.user(Intent::StartType { id: "coffee".into() })), [Cue::StartLong]);
    let mut sim = fresh();
    assert_eq!(cues(&sim.user(Intent::StartAdHoc { secs: 120 })), [Cue::Start]);

    // Wait for Done: time's up when the time is, the end when Done is pressed
    let mut sim = with(|s| s.wait_for_done = true);
    assert!(sim.work_until(21 * MIN, is_break));
    sim.take();
    sim.work(25 * SEC);
    assert_eq!(cues(&sim.take()), [Cue::TimesUp]);
    assert_eq!(cues(&sim.user(Intent::Done)), [Cue::End]);

    // skipping and snoozing are silent (SND-6)
    let mut sim = with(|s| s.strictness = Strictness::Relaxed);
    assert!(sim.work_until(21 * MIN, is_break));
    sim.take();
    assert!(cues(&sim.user(Intent::Skip)).is_empty());
}

/// Proves ADB-5 AC3; SND-3 AC2.
#[test]
fn the_answers_to_welcome_back_have_their_cues() {
    let mut sim = sim_after_absence(4 * MIN);
    sim.work(SEC);
    assert_eq!(cues(&sim.user(Intent::UndoNaturalBreak)), [Cue::KeepGoing]);
    let mut sim = sim_after_absence(4 * MIN);
    sim.work(SEC);
    assert_eq!(cues(&sim.user(Intent::DismissToast)), [Cue::Fresh]);
    // no answer: written quietly
    let mut sim = sim_after_absence(4 * MIN);
    sim.work(SEC);
    sim.take();
    sim.work(25 * SEC);
    assert!(cues(&sim.take()).is_empty());
    assert_eq!(events(&sim), [Event::NaturalBreak]);
}
