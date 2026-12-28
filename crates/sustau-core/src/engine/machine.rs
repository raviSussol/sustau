//! `Engine::reduce` and the rules behind it (specs/design/engine.md).

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Duration, NaiveDateTime, NaiveTime, Timelike};

use super::*;
use crate::i18n::{Arg, builtin_name};
use crate::settings::{BreakType, FinalStyle, KeepAwake, OnStart, Strictness, parse_hm};

/// What to start as one of your breaks: a type, or a custom length (TYP-2/3).
struct OwnSpec {
    view: OwnView,
    secs: Option<u32>,
    lock: bool,
    keep_awake: bool,
    counts: bool,
}

fn ms(d: Duration) -> i64 {
    d.num_milliseconds()
}

impl Engine {
    pub fn new(settings: Settings, now: Now) -> Engine {
        Engine {
            s: settings,
            phase: Phase::Working,
            active: 0,
            cycle: 0,
            holds: BTreeSet::new(),
            ignored: BTreeSet::new(),
            notice: false,
            present_at: i64::MIN,
            cooldown_until: i64::MIN,
            held_since: None,
            typing: false,
            hovered: false,
            delayed_since: None,
            day: now.day(),
            snoozes_today: 0,
            snoozes_session: 0,
            snoozed_by: None,
            last_tick: None,
            prev_remaining: None,
            toast: false,
            countdown: false,
            open: Some((now.wall, Segment::Work)),
            undo: None,
            locked: false,
            asleep: false,
            away_floor: i64::MIN,
            resting_since: None,
            own: None,
            done: BTreeSet::new(),
            later: BTreeMap::new(),
            ready: None,
        }
    }

    /// Bring back a saved state (SCH-7). A gap of R or more counts as a natural break; a gap of a long
    /// break's length also restarts the long-break cycle. Today's schedule answers come back too (TYP-9).
    pub fn restore(settings: Settings, saved: &Saved, now: Now) -> Engine {
        let mut e = Engine::new(settings, now);
        let gap = now.wall - saved.at;
        if (0..e.absence_limit()).contains(&gap) {
            e.active = saved.active;
            e.snoozes_session = saved.snoozes_session;
            e.snoozed_by = saved.snoozed_by;
        }
        if (0..e.long_ms()).contains(&gap) || !e.s.long_on {
            e.cycle = saved.cycle.min(e.s.long_every.saturating_sub(1));
        }
        if saved.day == now.day() {
            let local = |wall: i64| now.local + Duration::milliseconds(wall - now.wall);
            e.snoozes_today = saved.snoozes_today;
            e.done = saved.done.iter().cloned().collect();
            e.later = saved.later.iter().map(|(id, at)| (id.clone(), local(*at))).collect();
            e.ready = saved.ready.as_ref().map(|r| Ready {
                id: r.id.clone(),
                at: local(r.at),
                shown: r.shown,
                toast_until: None,
            });
        }
        if saved.paused {
            let until = saved.paused_until.map(|w| now.mono + (w - now.wall));
            if until.is_none_or(|u| u > now.mono) {
                e.phase = Phase::Paused { until };
                e.open = Some((now.wall, Segment::Paused));
            }
        }
        e
    }

    pub fn save(&self, now: Now) -> Saved {
        let (paused, paused_until) = match self.phase {
            Phase::Paused { until } => (true, until.map(|u| now.wall + (u - now.mono))),
            _ => (false, None),
        };
        let wall = |t: NaiveDateTime| now.wall + ms(t - now.local);
        // During one of your breaks, the rhythm as it will be after it (TYP-4), as a quit would leave it: a
        // crash then restores the same as a quit at the last save.
        let (active, cycle, snoozes_session, snoozed_by) = match (self.phase, &self.own) {
            (Phase::InBreak(run), Some(own)) if run.own => {
                (0, if own.restarts_cycle { 0 } else { self.next_cycle(BreakKind::Own) }, 0, None)
            }
            _ => (self.active, self.cycle, self.snoozes_session, self.snoozed_by),
        };
        Saved {
            at: now.wall,
            active,
            cycle,
            day: self.day,
            snoozes_today: self.snoozes_today,
            snoozes_session,
            snoozed_by,
            paused,
            paused_until,
            done: self.done.iter().cloned().collect(),
            later: self.later.iter().map(|(id, at)| (id.clone(), wall(*at))).collect(),
            ready: self.ready.as_ref().map(|r| SavedReady { id: r.id.clone(), at: wall(r.at), shown: r.shown }),
        }
    }

    /// Smart Pause is holding breaks back (a call, a video, full screen), whether or not one is due.
    pub fn holding(&self) -> bool {
        self.holds_on().next().is_some()
    }

    pub fn settings(&self) -> &Settings {
        &self.s
    }

    /// The history interval still open (for the crash checkpoint, `History::checkpoint_open_work`).
    pub fn open_segment(&self) -> Option<(i64, Segment)> {
        self.open.clone()
    }

    /// Quitting: close the open interval and a running break so history is complete. A rhythm break counts
    /// as skipped; your own break as the time taken (and its effect on the rhythm applies).
    pub fn shutdown(&mut self, now: Now) -> Vec<Effect> {
        let mut fx: Vec<Effect> = self.closing(now).into_iter().map(Effect::Record).collect();
        self.undo = None;
        if let Phase::InBreak(run) = self.phase
            && run.own
            && let Some(own) = self.own.take()
        {
            self.after_own(&own);
        }
        self.open = None;
        fx.push(Effect::Persist);
        fx
    }

    /// The rows a quit now would write ([`Self::shutdown`]), without changing anything: a natural break whose
    /// Undo window is still open, the break running (a rhythm break as skipped, yours as the time taken) and the
    /// open interval, each ending now. The crash checkpoint (specs/design/persistence.md).
    pub fn closing(&self, now: Now) -> Vec<Record> {
        let mut fx = vec![];
        if let Some(u) = &self.undo {
            self.write_absence(u, &mut fx);
        }
        if let Phase::InBreak(run) = self.phase {
            if run.own {
                if let Some(own) = &self.own {
                    self.record_own(run.started_wall, now.wall, own, &mut fx);
                }
            } else {
                fx.push(Effect::Record(Record::Segment {
                    start: run.started_wall,
                    end: now.wall,
                    what: Segment::Break { kind: run.kind, outcome: Outcome::Skipped },
                }));
            }
        }
        if let Some((s, what)) = &self.open
            && now.wall > *s
        {
            fx.push(Effect::Record(Record::Segment { start: *s, end: now.wall, what: what.clone() }));
        }
        fx.into_iter()
            .filter_map(|e| match e {
                Effect::Record(r) => Some(r),
                _ => None,
            })
            .collect()
    }

    pub fn ui(&self, now: Now) -> UiModel {
        let held = self.held_now(now);
        let waiting = self.waiting_for_schedule(now);
        let phase = match self.phase {
            Phase::OffHours => "off-hours",
            Phase::Paused { .. } => "paused",
            Phase::Working if held || waiting.is_some() => "held",
            Phase::Working => "working",
            Phase::Away { .. } => "away",
            Phase::InBreak(run) if run.over => "away",
            Phase::InBreak(_) => "break",
        };
        let running = match self.phase {
            Phase::InBreak(run) if !run.over => Some(run),
            _ => None,
        };
        UiModel {
            phase,
            next_in: secs_up(self.remaining(now).unwrap_or(0)),
            next_kind: self.next_kind(),
            held: if held { self.holds_on().next().map(Hold::label) } else { waiting },
            holding: match self.phase {
                Phase::Working => self.holds_on().next().map(Hold::label),
                _ => None,
            },
            paused_for: match self.phase {
                Phase::Paused { until: Some(u) } => Some(secs_up(u - now.mono)),
                _ => None,
            },
            snoozes_left: self.snoozes_left(),
            snooze_out: self.snooze_refusal(),
            snoozed: self.snoozed_by.is_some() && self.phase == Phase::Working,
            away_for: match self.phase {
                Phase::Away { since } => Some(secs_up(now.mono - since)),
                _ => None,
            },
            fresh_at: self.absence_limit() / SEC,
            active: self.active.max(0) / SEC,
            in_break: running.map(|run| self.progress(&run, now)),
            own: running.filter(|r| r.own).and(self.own.as_ref()).map(|o| o.view.clone()),
            ready: self.ready.as_ref().and_then(|r| self.ready_view(&r.id)),
        }
    }

    /// Apply one input at `now`. Always ends with a fresh [`Effect::Ui`].
    pub fn reduce(&mut self, now: Now, input: Input) -> Vec<Effect> {
        let mut fx = vec![];
        if now.day() != self.day {
            self.day = now.day();
            self.snoozes_today = 0;
            self.done.clear();
            self.later.clear();
            self.clear_ready(&mut fx);
        }
        match input {
            Input::Tick { idle_ms } => self.tick(now, idle_ms, &mut fx),
            Input::WillSleep => {
                self.asleep = true;
                self.own_away(now.mono);
                self.go_away(now, now.mono, &mut fx);
            }
            Input::DidWake => self.asleep = false,
            Input::ScreenLocked => {
                self.locked = true;
                self.own_away(now.mono);
                self.go_away(now, now.mono, &mut fx);
            }
            Input::ScreenUnlocked => self.locked = false,
            Input::HoldsChanged(holds) => {
                let was = self.holds_on().next().is_some();
                if self.present() {
                    self.present_at = now.mono;
                }
                self.ignored.retain(|h| holds.contains(h));
                self.holds = holds;
                if was && self.holds_on().next().is_none() {
                    self.cooldown_until = now.mono + i64::from(self.s.smart_cooldown_secs) * SEC;
                }
                self.sync_held(now, &mut fx);
            }
            Input::Typing(on) => self.typing = on,
            Input::ToastHover(on) => self.hovered = on,
            Input::User(intent) => self.intent(now, intent, &mut fx),
            Input::SettingsChanged(s) => {
                let (interval, strict) = (self.interval(), self.strict());
                self.s = *s;
                // PRE-1: a new interval wins over a snooze. The snoozes are taken back and the new interval counts
                // from the work actually done (leaving room for the heads-up if that's already past it).
                if self.interval() != interval
                    && let Some(by) = self.snoozed_by.take()
                {
                    self.active = (self.active - by).min((self.interval() - self.grace()).max(0));
                    self.prev_remaining = None;
                }
                self.cycle = self.cycle.min(self.s.long_every.saturating_sub(1));
                // DSC-3: the heads-up that's up gets the buttons it should have now
                if self.toast
                    && self.strict() != strict
                    && let Some(r) = self.remaining(now)
                {
                    fx.push(Effect::ShowToast(self.heads_up(r)));
                }
                // a reminder for a type that was deleted, turned off or unscheduled goes
                if self.ready.as_ref().is_some_and(|r| self.schedule_of(&r.id).is_none()) {
                    self.clear_ready(&mut fx);
                }
                fx.push(Effect::Persist);
            }
        }
        self.sync_notice(now, &mut fx);
        fx.push(Effect::Ui(Box::new(self.ui(now))));
        fx
    }

    // ── rules ──────────────────────────────────────────────────────────────────────────────────────

    fn strict(&self) -> bool {
        self.s.strictness == Strictness::Strict
    }
    /// PRE-1: the heads-up for a break `r` ms away.
    fn heads_up(&self, r: i64) -> Toast {
        Toast {
            kind: self.next_kind(),
            secs: secs_up(r),
            can_snooze: self.snoozes_left() != Some(0),
            // DSC-3: in Strict there's nothing to offer, so nothing to explain
            snooze_out: if self.strict() { None } else { self.snooze_refusal() },
            can_skip: !self.strict(),
        }
    }
    fn interval(&self) -> i64 {
        i64::from(self.s.short_every_secs) * SEC
    }
    fn long_ms(&self) -> i64 {
        i64::from(self.s.long_for_secs) * SEC
    }
    fn duration(&self, kind: BreakKind) -> i64 {
        match kind {
            BreakKind::Short => i64::from(self.s.short_for_secs) * SEC,
            BreakKind::Long | BreakKind::Own => self.long_ms(),
        }
    }
    /// R (ADB-3/4): max(Fresh start after, 3 × short break).
    fn absence_limit(&self) -> i64 {
        (i64::from(self.s.fresh_after_secs) * SEC).max(3 * i64::from(self.s.short_for_secs) * SEC)
    }
    fn next_kind(&self) -> BreakKind {
        BreakKind::of(self.s.long_on && self.cycle + 1 >= self.s.long_every)
    }
    fn countdown_lead(&self) -> i64 {
        match self.s.final_style {
            FinalStyle::Off => 0,
            FinalStyle::Orb | FinalStyle::Cursor => i64::from(self.s.final_secs) * SEC,
        }
    }
    /// Room left for the heads-up when a break that was waiting may come again.
    fn grace(&self) -> i64 {
        if self.s.heads_up { i64::from(self.s.heads_up_secs()) * SEC } else { 0 }.max(10 * SEC)
    }
    /// A hold is on (even one *Take breaks anyway* let through: it's still a call): the person is present.
    fn present(&self) -> bool {
        self.holds.iter().any(|h| h.enabled(&self.s))
    }
    fn holds_on(&self) -> impl Iterator<Item = &Hold> {
        self.holds.iter().filter(|h| h.enabled(&self.s) && !self.ignored.contains(h))
    }
    fn due(&self) -> bool {
        self.active >= self.interval()
    }
    fn max_hold_passed(&self, now: Now) -> bool {
        self.s.max_hold_secs > 0
            && self.held_since.is_some_and(|t| now.mono - t >= i64::from(self.s.max_hold_secs) * SEC)
    }
    /// The due break is waiting for a call, video or full-screen app to end (SMP-9).
    fn held_now(&self, now: Now) -> bool {
        matches!(self.phase, Phase::Working)
            && self.due()
            && self.holds_on().next().is_some()
            && !self.max_hold_passed(now)
    }
    /// Time until the break shows; `None` while held.
    fn remaining(&self, now: Now) -> Option<i64> {
        if !self.due() {
            Some(self.interval() - self.active)
        } else if self.held_now(now) {
            None
        } else if self.max_hold_passed(now) {
            Some(0)
        } else {
            Some(self.cooldown_until.saturating_sub(now.mono).max(0))
        }
    }
    fn snoozes_left(&self) -> Option<u32> {
        // DSC-1: none in Strict, whatever the limits
        if self.strict() {
            return Some(0);
        }
        let left = |limit: u32, used: u32| (limit > 0).then(|| limit.saturating_sub(used));
        match (left(self.s.snooze_per_day, self.snoozes_today), left(self.s.snooze_per_session, self.snoozes_session)) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// SCH-3: inside work hours? Inside any active day's hours: the shared ones, or with *Same hours every day* off
    /// its own. Overnight hours (end < start) belong to the day they start on; a start equal to its end is all day.
    fn in_hours(&self, t: NaiveDateTime) -> bool {
        if !self.s.work_hours {
            return true;
        }
        // an active day's hours (`None` for a day off); a time that doesn't read (a hand-edited file) sets no limit
        let hours = |d: chrono::NaiveDate| {
            let name = d.format("%a").to_string();
            self.s.work_days.iter().any(|x| x.eq_ignore_ascii_case(&name)).then(|| {
                let (a, b) = self.s.hours_on(&name);
                parse_hm(a).zip(parse_hm(b))
            })
        };
        let (d, tm) = (t.date(), t.time());
        let today = match hours(d) {
            Some(Some((a, b))) if a < b => (a..b).contains(&tm),
            Some(Some((a, b))) => a == b || tm >= a,
            Some(None) => true,
            None => false,
        };
        // … or the day before's overnight hours, into this morning
        today || matches!(hours(d - Duration::days(1)), Some(Some((a, b))) if b < a && tm < b)
    }

    // ── history ────────────────────────────────────────────────────────────────────────────────────

    /// Close the open interval at `wall` and open `next` (unless it's the same kind already).
    fn set_open(&mut self, wall: i64, next: Option<Segment>, fx: &mut Vec<Effect>) {
        let mut start = wall;
        if let Some((s, what)) = self.open.take() {
            if Some(&what) == next.as_ref() {
                self.open = Some((s, what));
                return;
            }
            if wall > s {
                fx.push(Effect::Record(Record::Segment { start: s, end: wall, what }));
            }
            start = wall.max(s);
        }
        self.open = next.map(|w| (start, w));
    }

    fn event(&self, at: i64, what: Event, fx: &mut Vec<Effect>) {
        fx.push(Effect::Record(Record::Event { at, what }));
    }

    // ── ticks ──────────────────────────────────────────────────────────────────────────────────────

    fn tick(&mut self, now: Now, idle: i64, fx: &mut Vec<Effect>) {
        let dt = self.last_tick.map_or(0, |t| (now.mono - t).max(0));
        self.last_tick = Some(now.mono);

        if self.undo.as_ref().is_some_and(|u| now.mono >= u.expires)
            && let Some(u) = self.undo.take()
        {
            // TYP-9a: no answer to "was that …?" counts as No: a natural break, and the reminder stays
            self.write_absence(&u, fx);
        }
        if let Phase::Paused { until: Some(u) } = self.phase
            && now.mono >= u
        {
            self.resume(now, fx);
        }
        self.schedules(now, fx);

        let on = self.in_hours(now.local);
        match self.phase {
            Phase::OffHours if on => {
                // A new stretch of work hours starts a fresh session.
                (self.active, self.cycle, self.snoozes_session, self.snoozed_by) = (0, 0, 0, None);
                self.phase = Phase::Working;
                self.prev_remaining = None;
                self.set_open(now.wall, Some(Segment::Work), fx);
                return; // counting starts from here
            }
            Phase::Working | Phase::Away { .. } if !on => {
                self.hide_prompts(fx);
                self.hide_ready(fx);
                self.phase = Phase::OffHours;
                self.set_open(now.wall, None, fx);
            }
            Phase::InBreak(run) if run.own => return self.own_tick(now, idle, run, fx),
            Phase::InBreak(run) => return self.break_tick(now, run, fx),
            _ => {}
        }

        // Ticks stopped for longer than P without a sleep notice (suspended, missed wake): that was absence.
        if self.phase == Phase::Working && dt > IDLE_AFTER {
            self.go_away(now, now.mono - dt, fx);
        }
        // ADB-8: after a break that ended by itself, wait for the first input before counting again.
        if self.resting_since.is_some_and(|end| idle < now.mono - end) {
            self.resting_since = None;
        }
        // SMP-13: a hold keeps you present (a silent call, a video): no input then isn't absence, which starts
        // no earlier than the hold's end.
        if self.present() {
            self.present_at = now.mono;
        }
        let quiet = idle.min(now.mono.saturating_sub(self.present_at));
        match self.phase {
            Phase::Working if quiet >= IDLE_AFTER => self.go_away(now, now.mono - quiet, fx),
            Phase::Working if self.resting_since.is_some() => {}
            Phase::Working => {
                if dt <= MAX_TICK_GAP {
                    self.active += dt;
                }
                self.rhythm(now, fx);
            }
            Phase::Away { since } if !self.asleep && !self.locked && idle + 1500 < now.mono - since => {
                self.come_back(now, now.mono - idle, fx);
            }
            _ => {}
        }
    }

    /// Working: count down, show the heads-up and countdown, start the break when it's time.
    fn rhythm(&mut self, now: Now, fx: &mut Vec<Effect>) {
        self.sync_held(now, fx);
        if self.schedule_quiet(now).is_some() {
            // SCH-4: a scheduled break is minutes away or its reminder is up. The rhythm break waits just short
            // of due, so it comes with its heads-up once the reminder is answered (or never, if that break is
            // taken: it resets the stretch).
            self.hide_prompts(fx);
            self.active = self.active.min((self.interval() - self.grace()).max(0));
            self.prev_remaining = None;
            self.delayed_since = None;
            return;
        }
        let remaining = self.remaining(now);
        // No heads-up or countdown while a call, video or full-screen app is holding (it would interrupt).
        let quiet = self.holds_on().next().is_some() && !self.max_hold_passed(now);
        match remaining.filter(|_| !quiet) {
            Some(r) => {
                let lead = i64::from(self.s.heads_up_secs()) * SEC;
                let cd = self.countdown_lead();
                let crossed = self.prev_remaining.is_none_or(|p| p > lead);
                // The break moved away (a longer interval, a snooze from the menu, the heads-up turned off): the
                // prompts on screen go, and come back when it is near again. A second's slack for rounding.
                if self.toast && (!self.s.heads_up || r > lead + SEC) {
                    self.toast = false;
                    fx.push(Effect::HideToast);
                }
                if self.countdown && r > cd + SEC {
                    self.countdown = false;
                    fx.push(Effect::HideCountdown);
                }
                if self.s.heads_up && lead > 0 && r <= lead && r > cd && crossed && !self.toast {
                    self.toast = true;
                    fx.push(Effect::ShowToast(self.heads_up(r)));
                }
                if cd > 0 && r <= cd && r > 0 && !self.countdown && !self.hovered {
                    if self.toast {
                        self.toast = false;
                        fx.push(Effect::HideToast);
                    }
                    self.countdown = true;
                    fx.push(Effect::ShowCountdown { secs: secs_up(r) });
                }
            }
            None => self.hide_prompts(fx),
        }
        self.prev_remaining = remaining.filter(|_| !quiet);

        if remaining == Some(0) {
            if (self.typing && self.s.typing_delay) || self.hovered {
                let since = *self.delayed_since.get_or_insert(now.mono);
                if now.mono - since < DELAY_MAX {
                    return;
                }
            }
            let kind = self.next_kind();
            self.start_break(now, kind, self.duration(kind), fx);
        }
    }

    /// Working: track whether the due break is held, and write held time as its own interval.
    fn sync_held(&mut self, now: Now, fx: &mut Vec<Effect>) {
        if self.phase != Phase::Working {
            return;
        }
        let held_by = if self.due() { self.holds_on().next().map(Hold::reason) } else { None };
        match held_by {
            Some(_) if self.held_since.is_none() => {
                self.held_since = Some(now.mono);
                // NOT-3: once per hold, when it first holds back a due break
                let first = self.holds_on().next().cloned();
                if let Some(h) = first.filter(|h| self.wants_notice(h))
                    && !self.notice
                {
                    self.notice = true;
                    fx.push(Effect::SmartNotice(h));
                }
            }
            None => self.held_since = None,
            _ => {}
        }
        let seg = match held_by {
            Some(r) if self.held_now(now) => Segment::Held(r),
            _ => Segment::Work,
        };
        self.set_open(now.wall, Some(seg), fx);
    }

    /// NOT-3 is on (`notSmart`) and wasn't turned off for this kind of hold.
    fn wants_notice(&self, h: &Hold) -> bool {
        self.s.not_smart && !self.s.smart_notice_off.contains(&h.kind())
    }

    /// NOT-3 goes once the break isn't held any more (the hold cleared, max hold, a pause, away, a break) or the
    /// notice was turned off.
    fn sync_notice(&mut self, now: Now, fx: &mut Vec<Effect>) {
        let keep = self.held_now(now) && self.holds_on().next().is_some_and(|h| self.wants_notice(h));
        if self.notice && !keep {
            self.notice = false;
            fx.push(Effect::HideSmartNotice);
        }
    }

    fn hide_prompts(&mut self, fx: &mut Vec<Effect>) {
        if self.toast {
            self.toast = false;
            fx.push(Effect::HideToast);
        }
        if self.countdown {
            self.countdown = false;
            fx.push(Effect::HideCountdown);
        }
    }

    // ── absence ────────────────────────────────────────────────────────────────────────────────────

    /// Working → Away from `since` (ADB-2, SCH-8). The idle time already counted is taken back.
    fn go_away(&mut self, now: Now, since: i64, fx: &mut Vec<Effect>) {
        if self.phase != Phase::Working {
            return; // a break keeps running (ADB-6); paused and off hours don't track absence
        }
        self.resting_since = None;
        let since = since.max(self.away_floor).min(now.mono);
        // (a postponed session sits below zero; only a normal one is floored at zero)
        let floor = if self.active < 0 { i64::MIN } else { 0 };
        self.active = (self.active - (now.mono - since)).max(floor);
        self.hide_prompts(fx);
        self.hide_ready(fx);
        self.delayed_since = None;
        self.prev_remaining = None;
        self.phase = Phase::Away { since };
        self.set_open(now.wall - (now.mono - since), Some(Segment::Away), fx);
    }

    /// Away → Working at `back` (ADB-3/4/5, TYP-9a).
    fn come_back(&mut self, now: Now, back: i64, fx: &mut Vec<Effect>) {
        let Phase::Away { since } = self.phase else { return };
        let back_wall = now.wall - (now.mono - back);
        let absence = back - since;
        let natural = absence >= self.absence_limit();
        // TYP-9a: a scheduled break's time fell inside this absence, and the absence was as long as that break
        let since_local = now.local - Duration::milliseconds(now.mono - since);
        let ask = self
            .ready
            .as_ref()
            .filter(|r| r.at >= since_local)
            .and_then(|r| self.s.break_type(&r.id))
            .filter(|t| t.secs.is_none_or(|secs| absence >= i64::from(secs) * SEC))
            .map(|t| t.id.clone())
            .filter(|_| natural && self.s.not_welcome);
        self.phase = Phase::Working;
        let away_start = self.open.as_ref().map_or(back_wall - absence, |(s, _)| *s);
        if ask.is_some() {
            // the away interval is written once the question is answered: as away time or as that break
            self.open = Some((back_wall, Segment::Work));
        } else {
            self.set_open(back_wall, Some(Segment::Work), fx);
        }
        if !natural {
            return;
        }
        let long = self.s.long_on && absence >= self.long_ms();
        let undo_for = if ask.is_some() { ASK_FOR } else { UNDO_FOR };
        let maybe = ask.as_deref().and_then(|id| self.ready_view(id));
        self.undo = Some(Undo {
            expires: now.mono + undo_for,
            at_wall: back_wall,
            active: self.active,
            cycle: self.cycle,
            snoozes_session: self.snoozes_session,
            snoozed_by: self.snoozed_by,
            ask: ask.map(|id| Ask { id, away: (away_start, back_wall) }),
        });
        self.active = 0;
        self.snoozed_by = None;
        self.snoozes_session = 0;
        self.cycle = if long { 0 } else { self.next_cycle(BreakKind::Short) };
        if self.s.not_welcome {
            fx.push(Effect::WelcomeBack { away_secs: absence / SEC, long, undo_secs: undo_for / SEC, maybe });
        }
        fx.push(Effect::Persist);
    }

    /// A natural break whose Undo window has passed (or was answered No): write it.
    fn write_absence(&self, u: &Undo, fx: &mut Vec<Effect>) {
        if let Some(a) = &u.ask {
            fx.push(Effect::Record(Record::Segment { start: a.away.0, end: a.away.1, what: Segment::Away }));
        }
        self.event(u.at_wall, Event::NaturalBreak, fx);
    }

    /// The cycle after a break of `kind`. A short break never pushes past the long one that's next.
    fn next_cycle(&self, kind: BreakKind) -> u32 {
        match kind {
            BreakKind::Long => 0,
            BreakKind::Short | BreakKind::Own => (self.cycle + 1).min(self.s.long_every.saturating_sub(1)),
        }
    }

    // ── rhythm breaks ──────────────────────────────────────────────────────────────────────────────

    fn start_break(&mut self, now: Now, kind: BreakKind, duration: i64, fx: &mut Vec<Effect>) {
        self.leave_for_break(now, fx);
        let skip_unlocks_at = match self.s.strictness {
            Strictness::Relaxed => Some(now.mono),
            Strictness::Balanced => Some(now.mono + i64::from(self.s.skip_hold) * SEC),
            Strictness::Strict => None,
        };
        let keep_awake = match self.s.keep_awake {
            KeepAwake::Never => false,
            KeepAwake::Long => kind == BreakKind::Long,
            KeepAwake::Always => true,
        };
        let run = BreakRun {
            kind,
            started: now.mono,
            started_wall: now.wall,
            duration,
            skip_unlocks_at,
            overtime: false,
            keep_awake,
            own: false,
            open: false,
            away_since: None,
            over: false,
        };
        self.phase = Phase::InBreak(run);
        fx.push(Effect::PresentBreak(BreakModel {
            kind,
            secs: secs_up(duration),
            skip_in: skip_unlocks_at.map(|t| secs_up(t - now.mono)),
            can_snooze: self.snoozes_left() != Some(0),
            own: None,
        }));
        self.start_cues(if kind == BreakKind::Long { Cue::StartLong } else { Cue::Start }, keep_awake, fx);
    }

    /// Whatever was on screen or open goes before a break starts.
    fn leave_for_break(&mut self, now: Now, fx: &mut Vec<Effect>) {
        self.resting_since = None;
        self.hide_prompts(fx);
        self.hide_ready(fx);
        self.set_open(now.wall, None, fx);
        self.delayed_since = None;
        self.held_since = None;
    }

    /// The break's sound (SND-3: the stage plays it if the theme and the switch allow) and keep awake.
    fn start_cues(&self, cue: Cue, keep_awake: bool, fx: &mut Vec<Effect>) {
        fx.push(Effect::PlaySound(cue));
        if keep_awake {
            fx.push(Effect::KeepAwake(true));
        }
    }

    fn progress(&self, run: &BreakRun, now: Now) -> Progress {
        let elapsed = now.mono - run.started;
        let pct = i64::from(self.s.end_long_after);
        Progress {
            elapsed: elapsed / SEC,
            secs: secs_up(run.duration),
            skip_in: run.skip_unlocks_at.map(|t| secs_up(t - now.mono)),
            // BRK-5, DSC-6
            can_end: match run.kind {
                _ if run.own => true,
                BreakKind::Long => pct > 0 && elapsed * 100 >= run.duration * pct,
                BreakKind::Short | BreakKind::Own => false,
            },
            overtime: run.overtime,
            can_cancel: run.own && elapsed < CANCEL_FOR,
        }
    }

    /// Locked or asleep time counts toward the break (ADB-6): it runs on the monotonic clock.
    fn break_tick(&mut self, now: Now, mut run: BreakRun, fx: &mut Vec<Effect>) {
        if now.mono - run.started >= run.duration && !run.overtime {
            if !self.s.wait_for_done {
                self.end_break(now, End::Completed, fx);
                if self.phase == Phase::Working {
                    self.resting_since = Some(now.mono);
                }
                return;
            }
            run.overtime = true;
            self.phase = Phase::InBreak(run);
            fx.push(Effect::PlaySound(Cue::TimesUp));
        }
        fx.push(Effect::UpdateBreak(self.progress(&run, now)));
    }

    fn end_break(&mut self, now: Now, end: End, fx: &mut Vec<Effect>) {
        let Phase::InBreak(run) = self.phase else { return };
        // A snooze sets its own timing (see `snooze`); a completed or skipped break uses up its slot.
        if let Some(outcome) = Option::<Outcome>::from(end) {
            fx.push(Effect::Record(Record::Segment {
                start: run.started_wall,
                end: now.wall,
                what: Segment::Break { kind: run.kind, outcome },
            }));
            self.active = 0;
            self.snoozed_by = None;
            self.cycle = self.next_cycle(run.kind);
            if outcome == Outcome::Completed {
                self.snoozes_session = 0;
            }
        }
        fx.push(Effect::DismissBreak(end));
        if end == End::Completed {
            fx.push(Effect::PlaySound(Cue::End));
        }
        if run.keep_awake {
            fx.push(Effect::KeepAwake(false));
        }
        self.back_to_work(now.mono, now.wall, fx);
    }

    /// After a break: Working from `at` (or Away, if the screen is locked or the Mac asleep).
    fn back_to_work(&mut self, at: i64, at_wall: i64, fx: &mut Vec<Effect>) {
        self.away_floor = at;
        self.prev_remaining = None;
        if self.locked || self.asleep {
            self.phase = Phase::Away { since: at };
            self.set_open(at_wall, Some(Segment::Away), fx);
        } else {
            self.phase = Phase::Working;
            self.set_open(at_wall, Some(Segment::Work), fx);
        }
        fx.push(Effect::Persist);
    }

    // ── your breaks (TYP) ──────────────────────────────────────────────────────────────────────────

    fn spec_of(&self, t: &BreakType) -> OwnSpec {
        OwnSpec {
            view: OwnView {
                id: Some(t.id.clone()),
                name: t.name.trim().to_string(),
                icon: t.icon.clone(),
                open: t.secs.is_none(),
            },
            secs: t.secs,
            lock: t.on_start == OnStart::Lock,
            keep_awake: t.wants_keep_awake(),
            counts: t.counts_as_break,
        }
    }

    /// TYP-3: a custom break follows the keep-awake setting like a rhythm break of its length would.
    fn custom_spec(&self, secs: u32) -> OwnSpec {
        let d = i64::from(secs) * SEC;
        OwnSpec {
            view: OwnView { id: None, name: "Custom break".into(), icon: "mark".into(), open: false },
            secs: Some(secs),
            lock: false,
            keep_awake: match self.s.keep_awake {
                KeepAwake::Never => false,
                KeepAwake::Long => d >= self.long_ms(),
                KeepAwake::Always => true,
            },
            counts: true,
        }
    }

    fn start_own(&mut self, now: Now, spec: OwnSpec, fx: &mut Vec<Effect>) {
        let mut before = Before {
            active: self.active,
            cycle: self.cycle,
            snoozes_session: self.snoozes_session,
            done: None,
            ready: self.ready.clone(),
        };
        // TYP-9: started within an hour before its time (or after it), this is that day's scheduled break
        if let Some(id) = &spec.view.id
            && self.scheduled(now).iter().any(|(t, at)| t.id == *id && ms(*at - now.local) <= EARLY_START)
        {
            self.done.insert(id.clone());
            before.done = Some(id.clone());
            if self.ready.as_ref().is_some_and(|r| r.id == *id) {
                self.clear_ready(fx);
            }
        }
        self.leave_for_break(now, fx);
        let duration = spec.secs.map_or(0, |s| i64::from(s) * SEC);
        let run = BreakRun {
            kind: BreakKind::Own,
            started: now.mono,
            started_wall: now.wall,
            duration,
            skip_unlocks_at: None,
            overtime: false,
            keep_awake: spec.keep_awake,
            own: true,
            open: spec.secs.is_none(),
            away_since: None,
            over: false,
        };
        self.phase = Phase::InBreak(run);
        fx.push(Effect::PresentBreak(BreakModel {
            kind: BreakKind::Own,
            secs: secs_up(duration),
            skip_in: None,
            can_snooze: false,
            own: Some(spec.view.clone()),
        }));
        let long = spec.secs.is_none_or(|s| i64::from(s) * SEC >= self.long_ms());
        self.start_cues(if long { Cue::StartLong } else { Cue::Start }, spec.keep_awake, fx);
        if spec.lock {
            // the stage locks once the break screen has faded in (TYP-5)
            fx.push(Effect::LockScreen);
        }
        self.own = Some(OwnRun {
            view: spec.view,
            counts: spec.counts,
            restarts_cycle: spec.secs.is_none_or(|s| i64::from(s) * SEC >= self.long_ms()),
            before,
        });
        fx.push(Effect::Persist);
    }

    /// Your break: the person went away (locked, asleep).
    fn own_away(&mut self, at: i64) {
        if let Phase::InBreak(mut run) = self.phase
            && run.own
            && run.away_since.is_none()
        {
            run.away_since = Some(at);
            self.phase = Phase::InBreak(run);
        }
    }

    /// Your break's tick: away and back (TYP-6/7), its end.
    fn own_tick(&mut self, now: Now, idle: i64, mut run: BreakRun, fx: &mut Vec<Effect>) {
        let present = !self.locked && !self.asleep;
        match run.away_since {
            // the first input after being away: until I'm back ends, a late return closes the break,
            // an early one just shows the time left
            Some(since) if present && idle + 1500 < now.mono - since => {
                if run.open || run.over {
                    return self.finish_own(now, now.mono - idle, fx);
                }
                run.away_since = None;
            }
            None if !present || idle >= IDLE_AFTER => {
                run.away_since = Some(if present { now.mono - idle } else { now.mono });
            }
            _ => {}
        }
        if !run.open && !run.over && !run.overtime && now.mono - run.started >= run.duration {
            if run.away_since.is_some() {
                // TYP-7, back late: the screen goes (with its sound only if it was showing); the break keeps its
                // name until the first input
                run.over = true;
                self.phase = Phase::InBreak(run);
                fx.push(Effect::DismissBreak(End::Completed));
                if present {
                    fx.push(Effect::PlaySound(Cue::End));
                }
                if run.keep_awake {
                    fx.push(Effect::KeepAwake(false));
                }
                return;
            }
            if !self.s.wait_for_done {
                self.finish_own(now, now.mono, fx);
                if self.phase == Phase::Working {
                    self.resting_since = Some(now.mono);
                }
                return;
            }
            run.overtime = true;
            fx.push(Effect::PlaySound(Cue::TimesUp));
        }
        self.phase = Phase::InBreak(run);
        if !run.over {
            fx.push(Effect::UpdateBreak(self.progress(&run, now)));
        }
    }

    /// Your break ends at `end` (monotonic): written with its name, then the rhythm moves on (TYP-4, TYP-8).
    fn finish_own(&mut self, now: Now, end: i64, fx: &mut Vec<Effect>) {
        let Phase::InBreak(run) = self.phase else { return };
        let Some(own) = self.own.take() else { return };
        let end_wall = now.wall - (now.mono - end);
        self.record_own(run.started_wall, end_wall, &own, fx);
        self.after_own(&own);
        if !run.over {
            fx.push(Effect::DismissBreak(End::Completed));
            let showing = !self.locked && !self.asleep;
            if showing {
                fx.push(Effect::PlaySound(Cue::End));
            }
            if run.keep_awake {
                fx.push(Effect::KeepAwake(false));
            }
        }
        self.back_to_work(end, end_wall, fx);
    }

    fn record_own(&self, start: i64, end: i64, own: &OwnRun, fx: &mut Vec<Effect>) {
        let what =
            Segment::Own(OwnBreak { type_id: own.view.id.clone(), label: own.view.name.clone(), counts: own.counts });
        fx.push(Effect::Record(Record::Segment { start, end, what }));
    }

    /// TYP-4: the stretch and snoozes in a row restart; a break as long as the long one restarts the cycle,
    /// a shorter one counts as a short break in it.
    fn after_own(&mut self, own: &OwnRun) {
        self.active = 0;
        self.snoozed_by = None;
        self.snoozes_session = 0;
        self.cycle = if own.restarts_cycle { 0 } else { self.next_cycle(BreakKind::Own) };
    }

    /// TYP-5: as if it never started. Work carries on from the moment it began.
    fn cancel_own(&mut self, now: Now, run: BreakRun, fx: &mut Vec<Effect>) {
        let Some(own) = self.own.take() else { return };
        let b = own.before;
        (self.active, self.cycle, self.snoozes_session) = (b.active, b.cycle, b.snoozes_session);
        if let Some(id) = &b.done {
            self.done.remove(id);
        }
        if let Some(mut r) = b.ready {
            // the reminder it answered comes back as the panel row, without another toast
            (r.shown, r.toast_until) = (true, None);
            self.ready = Some(r);
        }
        fx.push(Effect::DismissBreak(End::Cancelled));
        if run.keep_awake {
            fx.push(Effect::KeepAwake(false));
        }
        self.away_floor = now.mono;
        self.prev_remaining = None;
        self.phase = Phase::Working;
        self.open = None;
        self.set_open(run.started_wall, Some(Segment::Work), fx);
        fx.push(Effect::Persist);
    }

    // ── schedules (TYP-9) ──────────────────────────────────────────────────────────────────────────

    /// The type's schedule, if it's on and scheduled.
    fn schedule_of(&self, id: &str) -> Option<&BreakType> {
        self.s.break_type(id).filter(|t| t.schedule.is_some())
    }

    fn ready_view(&self, id: &str) -> Option<ReadyView> {
        self.s.break_type(id).map(|t| ReadyView {
            id: t.id.clone(),
            name: t.name.trim().to_string(),
            icon: t.icon.clone(),
        })
    }

    /// Today's scheduled types not yet started, skipped or asked about, with their time (moved by "In 10 min").
    /// A time outside work hours doesn't count (SCH-3). Times before 04:00 belong to the end of the day.
    fn scheduled(&self, now: Now) -> Vec<(&BreakType, NaiveDateTime)> {
        let day = now.day();
        let weekday = day.format("%a").to_string();
        self.s
            .break_types
            .iter()
            .filter(|t| t.on && !self.done.contains(&t.id))
            .filter_map(|t| {
                let sc = t.schedule.as_ref()?;
                if !sc.days.iter().any(|d| d.eq_ignore_ascii_case(&weekday)) {
                    return None;
                }
                let tm = parse_hm(&sc.at)?;
                let date = if tm.hour() < DAY_START_HOUR { day + Duration::days(1) } else { day };
                let at = self.later.get(&t.id).copied().unwrap_or(date.and_time(tm));
                self.in_hours(at).then_some((t, at))
            })
            .collect()
    }

    /// SCH-4: why rhythm breaks wait for a scheduled one, if they do: it's less than 10 min away, or its
    /// reminder is on screen.
    fn schedule_quiet(&self, now: Now) -> Option<Text> {
        if let Some(r) = &self.ready
            && r.toast_until.is_some()
        {
            return self
                .ready_view(&r.id)
                .map(|v| Text::new("schedule.ready").arg("name", builtin_name(Some(&v.id), &v.name)));
        }
        self.scheduled(now).into_iter().find(|(_, at)| *at > now.local && ms(*at - now.local) <= SCHEDULE_QUIET).map(
            |(t, at)| {
                Text::new("schedule.at")
                    .arg("name", builtin_name(Some(&t.id), t.name.trim()))
                    .arg("time", Arg::Figures(at.format("%H:%M").to_string()))
            },
        )
    }

    /// The panel says why: the rhythm break would be due but waits for a scheduled one.
    fn waiting_for_schedule(&self, now: Now) -> Option<Text> {
        let at_cap = self.active >= (self.interval() - self.grace()).max(0);
        if self.phase == Phase::Working && at_cap { self.schedule_quiet(now) } else { None }
    }

    /// Reminders: one becomes ready at its time, shows once nothing is in the way, and goes after an hour.
    fn schedules(&mut self, now: Now, fx: &mut Vec<Effect>) {
        if self.ready.as_ref().is_some_and(|r| ms(now.local - r.at) >= READY_FOR) {
            self.clear_ready(fx);
            fx.push(Effect::Persist);
        }
        if let Some(r) = &mut self.ready
            && r.toast_until.is_some_and(|u| now.mono >= u)
        {
            r.toast_until = None;
            fx.push(Effect::HideReady);
        }
        if self.ready.is_none()
            && let Some((t, at)) =
                self.scheduled(now).into_iter().find(|(_, at)| *at <= now.local && ms(now.local - *at) < READY_FOR)
        {
            self.ready = Some(Ready { id: t.id.clone(), at, shown: false, toast_until: None });
            fx.push(Effect::Persist);
        }
        // Smart Pause holds, a running break, a pause, time away or another toast delay it (one toast at a time)
        let free = self.phase == Phase::Working
            && self.holds_on().next().is_none()
            && self.undo.is_none()
            && !self.toast
            && !self.countdown;
        if free
            && let Some(r) = self.ready.as_ref().filter(|r| !r.shown)
            && let Some(view) = self.ready_view(&r.id)
            && let Some(r) = &mut self.ready
        {
            r.shown = true;
            r.toast_until = Some(now.mono + READY_TOAST_FOR);
            fx.push(Effect::ShowReady(view));
            fx.push(Effect::Persist);
        }
    }

    /// The reminder's toast goes; it shows again when the person is back.
    fn hide_ready(&mut self, fx: &mut Vec<Effect>) {
        if let Some(r) = &mut self.ready
            && r.toast_until.take().is_some()
        {
            r.shown = false;
            fx.push(Effect::HideReady);
        }
    }

    fn clear_ready(&mut self, fx: &mut Vec<Effect>) {
        if let Some(r) = self.ready.take()
            && r.toast_until.is_some()
        {
            fx.push(Effect::HideReady);
        }
    }

    // ── intents ────────────────────────────────────────────────────────────────────────────────────

    fn intent(&mut self, now: Now, intent: Intent, fx: &mut Vec<Effect>) {
        let reject = |fx: &mut Vec<Effect>, reason: Text| fx.push(Effect::Reject { intent: intent.clone(), reason });
        // Back late from your break (TYP-7): any action means the person is here, so that break ends now.
        if let Phase::InBreak(run) = self.phase
            && run.over
        {
            self.finish_own(now, now.mono, fx);
        }
        let in_break = match self.phase {
            Phase::InBreak(run) => Some(run),
            _ => None,
        };
        match (&intent, in_break) {
            (Intent::StartNow | Intent::StartLong | Intent::StartAdHoc { .. } | Intent::StartType { .. }, Some(_)) => {
                reject(fx, Text::new("reason.breakRunning"))
            }
            (Intent::StartType { id }, None) if self.s.break_type(id).is_none() => {
                reject(fx, Text::new("reason.noSuchBreak").arg("id", id.as_str()))
            }
            (Intent::StartNow | Intent::StartLong | Intent::StartAdHoc { .. } | Intent::StartType { .. }, None) => {
                if matches!(self.phase, Phase::Paused { .. }) {
                    self.event(now.wall, Event::Resumed, fx);
                }
                match &intent {
                    Intent::StartNow => self.start_break(now, self.next_kind(), self.duration(self.next_kind()), fx),
                    Intent::StartLong => self.start_break(now, BreakKind::Long, self.long_ms(), fx),
                    Intent::StartAdHoc { secs } => self.start_own(now, self.custom_spec((*secs).max(1)), fx),
                    Intent::StartType { id } => {
                        let spec = self.s.break_type(id).map(|t| self.spec_of(t));
                        if let Some(spec) = spec {
                            self.start_own(now, spec, fx);
                        }
                    }
                    _ => unreachable!(),
                }
            }

            // TYP-5: no snooze, skip hold or strictness on your own breaks
            (Intent::Snooze { .. }, Some(run)) if run.own => reject(fx, Text::new("reason.ownNoSnooze")),
            (Intent::Skip, Some(run)) if run.own => reject(fx, Text::new("reason.ownNoSkip")),

            (Intent::Snooze { minutes }, run) => {
                if let Some(reason) = self.snooze_refusal() {
                    return reject(fx, reason);
                }
                let minutes = (*minutes).max(1);
                let near = self.phase == Phase::Working && (self.toast || self.countdown || self.due());
                if run.is_none() && !near {
                    if self.phase != Phase::Working {
                        return reject(fx, Text::new("reason.noBreakToSnooze"));
                    }
                    // Nothing showing yet (menu, shortcut): push the next break back by that much.
                    // `active` may go below zero for this; it counts up from there.
                    let by = i64::from(minutes) * MIN;
                    self.active -= by;
                    return self.count_snooze(now, minutes, -by, fx);
                }
                if run.is_some() {
                    self.end_break(now, End::Snoozed, fx);
                } else {
                    self.hide_prompts(fx);
                }
                self.snooze(now, minutes, fx);
            }

            (Intent::Skip, _) if self.strict() => reject(fx, Text::new("reason.strictNoSkip")),
            (Intent::Skip, Some(run)) => match run.skip_unlocks_at {
                Some(t) if now.mono < t => {
                    reject(fx, Text::new("reason.skipUnlocksIn").arg("secs", secs_up(t - now.mono)))
                }
                _ => self.end_break(now, End::Skipped, fx),
            },
            (Intent::Skip, None) if self.phase == Phase::Working => {
                self.hide_prompts(fx);
                self.event(now.wall, Event::Skipped, fx);
                self.active = 0;
                self.snoozed_by = None;
                self.cycle = self.next_cycle(self.next_kind());
                self.prev_remaining = None;
                fx.push(Effect::Persist);
            }
            (Intent::Skip, None) => reject(fx, Text::new("reason.noBreakToSkip")),

            (Intent::EndEarly | Intent::Done, Some(run)) if run.own => self.finish_own(now, now.mono, fx),
            (Intent::EndEarly | Intent::Done, Some(run)) => {
                if run.overtime || self.progress(&run, now).can_end {
                    self.end_break(now, End::Completed, fx);
                } else {
                    reject(fx, self.end_refusal(run.kind));
                }
            }
            (Intent::EndEarly | Intent::Done, None) => reject(fx, Text::new("reason.noBreakRunning")),

            (Intent::Cancel, Some(run)) if run.own && now.mono - run.started < CANCEL_FOR => {
                self.cancel_own(now, run, fx)
            }
            (Intent::Cancel, Some(run)) if run.own => reject(fx, Text::new("reason.cancelFirstMinute")),
            (Intent::Cancel, _) => reject(fx, Text::new("reason.noOwnBreakRunning")),

            (Intent::Pause { .. }, Some(_)) => reject(fx, Text::new("reason.finishFirst")),
            (Intent::Pause { until }, None) => {
                let until = match *until {
                    PauseFor::Minutes(m) => Some(now.mono + i64::from(m.max(1)) * MIN),
                    PauseFor::UntilTomorrow => {
                        let next_day = (now.day() + Duration::days(1))
                            .and_time(NaiveTime::from_hms_opt(DAY_START_HOUR, 0, 0).expect("valid"));
                        Some(now.mono + ms(next_day - now.local))
                    }
                    PauseFor::UntilResumed => None,
                };
                self.hide_prompts(fx);
                self.hide_ready(fx);
                if !matches!(self.phase, Phase::Paused { .. }) {
                    self.event(now.wall, Event::Paused, fx);
                }
                self.phase = Phase::Paused { until };
                self.delayed_since = None;
                self.set_open(now.wall, Some(Segment::Paused), fx);
                fx.push(Effect::Persist);
            }
            (Intent::Resume, _) if matches!(self.phase, Phase::Paused { .. }) => self.resume(now, fx),
            (Intent::Resume, _) => reject(fx, Text::new("reason.notPaused")),

            (Intent::TakeBreaksAnyway, _) => {
                if std::mem::take(&mut self.notice) {
                    fx.push(Effect::HideSmartNotice);
                }
                let on: Vec<Hold> = self.holds_on().cloned().collect();
                if on.is_empty() {
                    return reject(fx, Text::new("reason.nothingHolding"));
                }
                self.ignored.extend(on);
                // the break comes after the heads-up, as when a hold clears (but without the whole cooldown)
                self.cooldown_until = now.mono + self.grace();
                self.held_since = None;
                self.prev_remaining = None;
                self.sync_held(now, fx);
            }
            (Intent::SmartNoticeOff { .. }, _) => {
                if std::mem::take(&mut self.notice) {
                    fx.push(Effect::HideSmartNotice);
                }
            }
            (Intent::DismissToast, _) => {
                if std::mem::take(&mut self.notice) {
                    fx.push(Effect::HideSmartNotice);
                }
                // the heads-up, if it was up, is what's being dismissed; the welcome back only shows without it
                let heads_up = std::mem::replace(&mut self.toast, false);
                if let Some(r) = &mut self.ready
                    && r.toast_until.take().is_some()
                {
                    fx.push(Effect::HideReady); // the panel row stays
                }
                // "You were away …" → Fresh start, or "was that …?" closed without Yes (No): write it now
                if let Some(u) = self.undo.take_if(|_| !heads_up) {
                    self.write_absence(&u, fx);
                    fx.push(Effect::PlaySound(Cue::Fresh));
                }
                fx.push(Effect::HideToast);
            }
            (Intent::UndoNaturalBreak, _) => match self.undo.take() {
                Some(u) if now.mono < u.expires => {
                    if let Some(a) = &u.ask {
                        fx.push(Effect::Record(Record::Segment {
                            start: a.away.0,
                            end: a.away.1,
                            what: Segment::Away,
                        }));
                    }
                    (self.active, self.cycle, self.snoozes_session, self.snoozed_by) =
                        (u.active, u.cycle, u.snoozes_session, u.snoozed_by);
                    self.prev_remaining = None;
                    fx.push(Effect::PlaySound(Cue::KeepGoing));
                    fx.push(Effect::HideToast); // the answer closes the welcome back, as Fresh start does
                    fx.push(Effect::Persist);
                }
                _ => reject(fx, Text::new("reason.nothingToUndo")),
            },
            (Intent::LabelAbsence { id }, _) => {
                let Some(u) = self.undo.take_if(|u| u.ask.as_ref().is_some_and(|a| a.id == *id)) else {
                    return reject(fx, Text::new("reason.nothingToLabel"));
                };
                let Some((a, t)) = u.ask.as_ref().zip(self.s.break_type(id).cloned()) else { return };
                let spec = self.spec_of(&t);
                let own = OwnRun {
                    restarts_cycle: t.secs.is_none_or(|s| i64::from(s) * SEC >= self.long_ms()),
                    view: spec.view,
                    counts: spec.counts,
                    before: Before { active: 0, cycle: 0, snoozes_session: 0, done: None, ready: None },
                };
                self.record_own(a.away.0, a.away.1, &own, fx);
                self.cycle = u.cycle;
                self.after_own(&own);
                self.done.insert(id.clone());
                if self.ready.as_ref().is_some_and(|r| r.id == *id) {
                    self.clear_ready(fx);
                }
                fx.push(Effect::PlaySound(Cue::Fresh));
                fx.push(Effect::HideToast);
                fx.push(Effect::Persist);
            }

            (Intent::ReadyLater { id }, _) if self.schedule_of(id).is_some() => {
                if self.ready.as_ref().is_some_and(|r| r.id == *id) {
                    self.clear_ready(fx);
                }
                self.later.insert(id.clone(), now.local + Duration::milliseconds(READY_LATER));
                fx.push(Effect::Persist);
            }
            (Intent::SkipToday { id }, _) if self.schedule_of(id).is_some() => {
                if self.ready.as_ref().is_some_and(|r| r.id == *id) {
                    self.clear_ready(fx);
                }
                self.done.insert(id.clone());
                fx.push(Effect::Persist);
            }
            (Intent::ReadyLater { .. } | Intent::SkipToday { .. }, _) => reject(fx, Text::new("reason.notScheduled")),

            (Intent::LockScreen, _) => fx.push(Effect::LockScreen),
        }
    }

    /// BRK-5, DSC-6: why End break isn't there yet.
    fn end_refusal(&self, kind: BreakKind) -> Text {
        match (kind, self.s.end_long_after) {
            (BreakKind::Long, 0) => Text::new("reason.longNoEnd"),
            (BreakKind::Long, pct) => Text::new("reason.endOncePassed").arg("pct", pct),
            _ => Text::new("reason.shortNoEnd"),
        }
    }

    /// DSC-1/2/3: why a snooze isn't allowed, if it isn't.
    fn snooze_refusal(&self) -> Option<Text> {
        if self.strict() {
            Some(Text::new("reason.strictNoSnooze"))
        } else if self.s.snooze_per_day > 0 && self.snoozes_today >= self.s.snooze_per_day {
            Some(Text::new("reason.noSnoozesToday"))
        } else if self.s.snooze_per_session > 0 && self.snoozes_session >= self.s.snooze_per_session {
            Some(Text::new("reason.noSnoozesSession"))
        } else {
            None
        }
    }

    fn snooze(&mut self, now: Now, minutes: u32, fx: &mut Vec<Effect>) {
        // The whole wait, even past one interval (+15 with breaks every 10 min): `active` goes below zero and counts
        // up from there.
        let wait = i64::from(minutes) * MIN;
        let before = self.active;
        self.active = self.interval() - wait;
        self.prev_remaining = Some(wait);
        self.count_snooze(now, minutes, self.active - before, fx);
    }

    /// `by`: how far this snooze moved `active` (kept, summed, until the count starts over).
    fn count_snooze(&mut self, now: Now, minutes: u32, by: i64, fx: &mut Vec<Effect>) {
        self.snoozes_today += 1;
        self.snoozes_session += 1;
        self.snoozed_by = Some(self.snoozed_by.unwrap_or(0) + by);
        self.delayed_since = None;
        self.event(now.wall, Event::Snoozed { minutes }, fx);
        fx.push(Effect::Persist);
    }

    fn resume(&mut self, now: Now, fx: &mut Vec<Effect>) {
        self.event(now.wall, Event::Resumed, fx);
        // Don't resume straight into a break: leave room for the heads-up.
        self.active = self.active.min((self.interval() - self.grace()).max(0));
        self.phase = Phase::Working;
        self.prev_remaining = None;
        self.set_open(now.wall, Some(Segment::Work), fx);
        fx.push(Effect::Persist);
    }
}
