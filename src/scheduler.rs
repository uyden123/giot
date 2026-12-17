//! Smart reminder schedule: pure functions of config + injected time (no Win32, no clock reads).
//! Tests: off hours, lunch, weekend, skip_dates, jitter bounds, idle reset.
//! The work-day helpers (`is_work_day`, `work_phase`, `previous_work_day`, `work_days_between`, `ms_until`) are
//! shared by memory, ambient and story, so their semantics are stable.

use crate::config::{BehaviorConfig, ScheduleConfig};
use crate::time::{Date, LocalDateTime, TimeOfDay};
use crate::tuning::{RETURN_GREET_DELAY_MAX_S, RETURN_GREET_DELAY_MIN_S};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkPhase {
    /// Not a work day (weekend, not in `work_days`, or in `skip_dates`).
    DayOff,
    BeforeWork,
    Working,
    Lunch,
    AfterWork,
}

/// Listed in `work_days` and not in `skip_dates`.
pub fn is_work_day(cfg: &ScheduleConfig, date: Date) -> bool {
    cfg.work_days.contains(&date.weekday()) && !cfg.skip_dates.contains(&date)
}

/// `[start, end)` is the shift; lunch is `[lunch_start, lunch_end)` and exists only when `lunch_start < lunch_end`.
pub fn work_phase(cfg: &ScheduleConfig, now: LocalDateTime) -> WorkPhase {
    let t = now.time;
    if !is_work_day(cfg, now.date) {
        WorkPhase::DayOff
    } else if t < cfg.start {
        WorkPhase::BeforeWork
    } else if t >= cfg.end {
        WorkPhase::AfterWork
    } else if cfg.lunch_start < cfg.lunch_end && t >= cfg.lunch_start && t < cfg.lunch_end {
        WorkPhase::Lunch
    } else {
        WorkPhase::Working
    }
}

/// First instant >= `t` that is inside work hours and not lunch; `None` when no work day exists in the next 370 days.
pub fn next_working_instant(cfg: &ScheduleConfig, t: LocalDateTime) -> Option<LocalDateTime> {
    (0..=WORK_DAY_SEARCH_DAYS).find_map(|n| {
        let from = if n == 0 { t } else { LocalDateTime::at(t.date.add_days(n), TimeOfDay::MIDNIGHT) };
        working_instant_same_day(cfg, from)
    })
}

/// Each step jumps forward to `start` or `lunch_end`, so the walk ends after at most three phases.
fn working_instant_same_day(cfg: &ScheduleConfig, from: LocalDateTime) -> Option<LocalDateTime> {
    let mut t = from;
    loop {
        match work_phase(cfg, t) {
            WorkPhase::Working => return Some(t),
            WorkPhase::BeforeWork => t = LocalDateTime::at(t.date, cfg.start),
            WorkPhase::Lunch => t = LocalDateTime::at(t.date, cfg.lunch_end),
            WorkPhase::DayOff | WorkPhase::AfterWork => return None,
        }
    }
}

/// Start of the next shift strictly after `now`'s current shift (for the WAKE timer and LAN silence).
pub fn next_shift_start(cfg: &ScheduleConfig, now: LocalDateTime) -> Option<LocalDateTime> {
    (0..=WORK_DAY_SEARCH_DAYS)
        .map(|n| LocalDateTime::at(now.date.add_days(n), cfg.start))
        .find(|start| *start > now && is_work_day(cfg, start.date))
}

/// Latest work day strictly before `date`, searching back at most `WORK_DAY_SEARCH_DAYS`.
pub fn previous_work_day(cfg: &ScheduleConfig, date: Date) -> Option<Date> {
    (1..=WORK_DAY_SEARCH_DAYS).map(|n| date.add_days(-n)).find(|d| is_work_day(cfg, *d))
}

/// Bound for every day-by-day search (a year plus slack, so one yearly holiday list cannot hide a work day).
pub const WORK_DAY_SEARCH_DAYS: i64 = 370;

/// Number of work days d with `from < d < to`.
pub fn work_days_between(cfg: &ScheduleConfig, from: Date, to: Date) -> u32 {
    (1..from.days_until(to)).filter(|n| is_work_day(cfg, from.add_days(*n))).count() as u32
}

/// Uniform in `[-jitter_minutes, +jitter_minutes]`.
pub fn jitter(cfg: &ScheduleConfig, rng: &mut fastrand::Rng) -> i64 {
    let max = i64::from(cfg.jitter_minutes);
    rng.i64(-max..=max)
}

/// `from + interval + jitter`, pushed forward out of lunch / off hours to the next working instant.
pub fn next_reminder(cfg: &ScheduleConfig, from: LocalDateTime, jitter_min: i64) -> Option<LocalDateTime> {
    // An unsanitized interval/jitter pair must still move forward, or a reminder would re-fire on the spot.
    let gap = (i64::from(cfg.interval_minutes) + jitter_min).max(1);
    next_working_instant(cfg, from.add_minutes(gap))
}

/// True when no further reminder fits before today's end after one shown at `now`, judged with the maximum jitter (the cycle after such a reminder starts at the next shift, so the flag never lies).
pub fn is_last_of_shift(cfg: &ScheduleConfig, now: LocalDateTime) -> bool {
    next_reminder(cfg, now, i64::from(cfg.jitter_minutes)).is_none_or(|next| next.date != now.date)
}

/// Milliseconds from `now` until `at` (0 when `at` is not in the future), for `SetTimer`.
pub fn ms_until(now: LocalDateTime, at: LocalDateTime) -> u64 {
    now.seconds_until(at).max(0) as u64 * 1000
}

/// End of the cycle that starts at `from`: the next shift once `from` is the last reminder of its shift.
fn cycle_end(cfg: &ScheduleConfig, from: LocalDateTime, jitter_min: i64) -> Option<LocalDateTime> {
    if is_last_of_shift(cfg, from) {
        next_shift_start(cfg, from).and_then(|start| next_working_instant(cfg, start))
    } else {
        next_reminder(cfg, from, jitter_min)
    }
}

fn next_cycle(cfg: &ScheduleConfig, from: LocalDateTime, rng: &mut fastrand::Rng) -> Option<LocalDateTime> {
    cycle_end(cfg, from, jitter(cfg, rng))
}

fn after_greet_delay(now: LocalDateTime, rng: &mut fastrand::Rng) -> LocalDateTime {
    now.add_seconds(i64::from(rng.u32(RETURN_GREET_DELAY_MIN_S..=RETURN_GREET_DELAY_MAX_S)))
}

/// The screen is locked or nobody touched mouse or keyboard for `idle_reset_minutes`.
pub(crate) fn is_away(beh: &BehaviorConfig, input: &TickInput) -> bool {
    input.locked || input.idle_seconds >= beh.idle_reset_minutes.saturating_mul(60)
}

fn nag_cap(beh: &BehaviorConfig) -> u8 {
    u8::try_from(beh.max_nags).unwrap_or(u8::MAX)
}

/// Shell snapshot for one 30 s TICK.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TickInput {
    pub now: LocalDateTime,
    /// From `GetLastInputInfo`.
    pub idle_seconds: u32,
    /// Session locked (`WTSRegisterSessionNotification`).
    pub locked: bool,
    /// `SHQueryUserNotificationState != QUNS_ACCEPTS_NOTIFICATIONS` (presentation, fullscreen, game).
    pub busy: bool,
    /// A show is currently on screen.
    pub showing: bool,
    /// The machine probe (`win::power::probe`); `MachineState::default()` = nothing known.
    pub machine: crate::machine::MachineState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemindInfo {
    /// 0 = regular cycle, 1..=max_nags = re-reminder after being ignored.
    pub nag: u8,
    /// User just came back from an absence >= interval (greet first).
    pub welcome_back: bool,
    /// The day's goodbye (end-of-day summary): the first reminder once no further cycle fits today; nags and "Lát nữa" after it are not flagged.
    pub last_of_shift: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Nothing,
    Remind(RemindInfo),
    /// Continuous activity >= `sitting_alert_minutes`.
    SittingAlert,
}

/// What the app window timers should do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerPlan {
    /// Keep the 30 s TICK running.
    Tick,
    /// Kill TICK; one-shot WAKE at this instant.
    WakeAt(LocalDateTime),
    /// Nothing scheduled (no work days configured).
    Off,
}

/// Persisted in memory.toml (`[scheduler]`); `recompute` sanitizes it at startup.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SchedulerState {
    /// Absolute instant of the next reminder.
    pub next_remind: Option<LocalDateTime>,
    pub nags: u8,
    pub last_remind: Option<LocalDateTime>,
    pub paused_until: Option<LocalDateTime>,
    /// Start of the current absence (idle or locked); `None` while present.
    pub away_since: Option<LocalDateTime>,
    /// Welcome-back reminder due at this instant.
    pub return_due: Option<LocalDateTime>,
    /// Start of continuous activity, for the sitting alert.
    pub active_since: Option<LocalDateTime>,
    pub sitting_alerted: bool,
}

impl SchedulerState {
    /// One heartbeat. Never returns `Remind` while showing, paused, busy (when `respect_fullscreen`), away, or off hours.
    pub fn tick(&mut self, cfg: &ScheduleConfig, beh: &BehaviorConfig, input: &TickInput, rng: &mut fastrand::Rng) -> Decision {
        let now = input.now;
        if self.next_remind.is_none() {
            let next = next_cycle(cfg, now, rng);
            self.schedule(cfg, next);
        }
        self.next_remind = self.next_remind.and_then(|t| next_working_instant(cfg, t));
        if is_away(beh, input) {
            if self.away_since.is_none() {
                self.away_since = Some(now.add_seconds(-i64::from(input.idle_seconds)));
            }
            self.active_since = None;
            self.sitting_alerted = false;
            return Decision::Nothing;
        }
        if let Some(since) = self.away_since.take() {
            self.on_return(cfg, now, since, rng);
        }
        let active_since = *self.active_since.get_or_insert(now);
        if self.is_quiet(cfg, beh, input) {
            return Decision::Nothing;
        }
        if let Some(due) = self.return_due {
            return if now >= due { self.remind(cfg, beh, now, true) } else { Decision::Nothing };
        }
        if self.next_remind.is_some_and(|t| t <= now) {
            return self.remind(cfg, beh, now, false);
        }
        if self.sitting_alert_due(beh, now, active_since) {
            // Giọt never prompts twice within `nag_retry_minutes`: the reminder waits behind the stretch, unless that pushes it out of its day (it may be the goodbye), then the stretch waits instead.
            let spaced = now.add_minutes(i64::from(beh.nag_retry_minutes));
            match self.next_remind.map(|t| next_working_instant(cfg, t.max(spaced)).filter(|p| p.date == t.date)) {
                Some(None) => {}
                pushed => {
                    self.next_remind = pushed.flatten();
                    self.sitting_alerted = true;
                    return Decision::SittingAlert;
                }
            }
        }
        Decision::Nothing
    }

    /// A cup was recorded: new cycle from `now`, nags reset. Once `is_last_of_shift(now)`, no reminder follows today, so this drink's own appearance is the shift's last.
    pub fn on_drink(&mut self, cfg: &ScheduleConfig, now: LocalDateTime, rng: &mut fastrand::Rng) {
        self.nags = 0;
        self.return_due = None;
        let next = next_cycle(cfg, now, rng);
        self.schedule(cfg, next);
    }

    /// "Lát nữa": come back after `nag_retry_minutes` without counting a nag.
    pub fn on_later(&mut self, beh: &BehaviorConfig, now: LocalDateTime) {
        self.return_due = None;
        self.next_remind = Some(now.add_minutes(i64::from(beh.nag_retry_minutes)));
    }

    /// Ignore timeout: nag after `nag_retry_minutes` up to `max_nags`, then silence until the next cycle.
    pub fn on_ignored(&mut self, cfg: &ScheduleConfig, beh: &BehaviorConfig, now: LocalDateTime, rng: &mut fastrand::Rng) {
        self.return_due = None;
        let next = if self.nags < nag_cap(beh) {
            self.nags += 1;
            next_working_instant(cfg, now.add_minutes(i64::from(beh.nag_retry_minutes)))
        } else {
            self.nags = 0;
            next_cycle(cfg, now, rng)
        };
        self.schedule(cfg, next);
    }

    /// A reminder was actually shown at `now`; `next_remind` stays empty until its answer schedules the next one.
    pub fn on_shown(&mut self, now: LocalDateTime) {
        self.last_remind = Some(now);
        self.return_due = None;
        self.next_remind = None;
    }

    pub fn pause_for(&mut self, now: LocalDateTime, minutes: u32) {
        let until = now.add_minutes(i64::from(minutes));
        self.pause_until(until);
        self.next_remind = self.next_remind.map(|t| t.max(until));
    }

    pub fn pause_rest_of_day(&mut self, cfg: &ScheduleConfig, now: LocalDateTime) {
        self.pause_until(LocalDateTime::at(now.date.add_days(1), TimeOfDay::MIDNIGHT));
        self.schedule(cfg, self.next_remind);
    }

    pub fn is_paused(&self, now: LocalDateTime) -> bool {
        self.paused_until.is_some_and(|until| now < until)
    }

    /// Startup, `WM_TIMECHANGE`, resume, config reload: drop stale instants and schedule from `now`.
    pub fn recompute(&mut self, cfg: &ScheduleConfig, now: LocalDateTime, rng: &mut fastrand::Rng) {
        self.last_remind = self.last_remind.filter(|t| *t <= now);
        self.away_since = self.away_since.filter(|t| *t <= now);
        self.paused_until = self.paused_until.filter(|t| *t > now);
        let greet_limit = now.add_seconds(i64::from(RETURN_GREET_DELAY_MAX_S));
        self.return_due = self.return_due.filter(|t| t.date == now.date && *t <= greet_limit);
        // Nothing tells whether the user kept working across a suspend, lock or clock jump: the streak restarts.
        self.active_since = None;
        self.sitting_alerted = false;
        let resume = self.paused_until.unwrap_or(now);
        let latest = cycle_end(cfg, resume, i64::from(cfg.jitter_minutes));
        let next = match self.next_remind {
            Some(t) if t >= now && latest.is_some_and(|latest| t <= latest) => next_working_instant(cfg, t),
            Some(t) if t >= now => {
                self.nags = 0;
                next_cycle(cfg, resume, rng)
            }
            _ => next_working_instant(cfg, after_greet_delay(now, rng)),
        };
        self.schedule(cfg, next);
    }

    /// Ambient moments and hide-and-seek obey the same do-not-disturb rules as reminders.
    pub fn can_interrupt(&self, cfg: &ScheduleConfig, beh: &BehaviorConfig, input: &TickInput) -> bool {
        !is_away(beh, input) && self.away_since.is_none() && self.return_due.is_none() && !self.is_quiet(cfg, beh, input)
    }

    /// Tick inside the shift (Working or Lunch on a work day), otherwise WakeAt the next shift start.
    /// `keep_ticking` = a demo is running (Tick regardless of hours). LAN never needs Tick off hours: it is silent there.
    pub fn timer_plan(&self, cfg: &ScheduleConfig, now: LocalDateTime, keep_ticking: bool) -> TimerPlan {
        if keep_ticking {
            return TimerPlan::Tick;
        }
        match work_phase(cfg, now) {
            WorkPhase::Working | WorkPhase::Lunch => TimerPlan::Tick,
            WorkPhase::DayOff | WorkPhase::BeforeWork | WorkPhase::AfterWork => {
                next_shift_start(cfg, now).map_or(TimerPlan::Off, TimerPlan::WakeAt)
            }
        }
    }

    /// Next reminder time for the tooltip ("nhắc lúc 14:35").
    pub fn next_remind_time(&self) -> Option<TimeOfDay> {
        self.return_due.or(self.next_remind).map(|t| t.time)
    }

    fn remind(&mut self, cfg: &ScheduleConfig, beh: &BehaviorConfig, now: LocalDateTime, welcome_back: bool) -> Decision {
        // A nag re-reminds a reminder shown earlier today; it never carries into another day or past a return.
        if welcome_back || self.last_remind.is_none_or(|last| last.date != now.date) {
            self.nags = 0;
        }
        let last_of_shift = is_last_of_shift(cfg, now) && !self.said_goodbye(cfg, now);
        Decision::Remind(RemindInfo { nag: self.nags.min(nag_cap(beh)), welcome_back, last_of_shift })
    }

    /// `is_last_of_shift` stays true from its first instant to the end of the day, so a reminder shown past it today was the goodbye or followed it.
    fn said_goodbye(&self, cfg: &ScheduleConfig, now: LocalDateTime) -> bool {
        self.last_remind.is_some_and(|last| last.date == now.date && is_last_of_shift(cfg, last))
    }

    /// An absence that began before today's shift is an arrival: delayed like a return, never greeted as one.
    fn on_return(&mut self, cfg: &ScheduleConfig, now: LocalDateTime, since: LocalDateTime, rng: &mut fastrand::Rng) {
        if self.is_paused(now) {
            return;
        }
        let due = after_greet_delay(now, rng);
        if since < LocalDateTime::at(now.date, cfg.start) {
            self.nags = 0;
            self.return_due = None;
            self.next_remind = Some(self.next_remind.map_or(due, |t| t.max(due)));
        } else if self.return_due.is_some() || since.minutes_until(now) >= i64::from(cfg.interval_minutes) {
            self.nags = 0;
            self.return_due = Some(due);
        }
    }

    fn is_quiet(&self, cfg: &ScheduleConfig, beh: &BehaviorConfig, input: &TickInput) -> bool {
        input.showing
            || self.is_paused(input.now)
            || (beh.respect_fullscreen && input.busy)
            || work_phase(cfg, input.now) != WorkPhase::Working
    }

    fn sitting_alert_due(&self, beh: &BehaviorConfig, now: LocalDateTime, active_since: LocalDateTime) -> bool {
        let prompt_gap = i64::from(beh.nag_retry_minutes);
        beh.sitting_alert_minutes > 0
            && !self.sitting_alerted
            && active_since.add_minutes(i64::from(beh.sitting_alert_minutes)) <= now
            && self.last_remind.is_none_or(|last| last.add_minutes(prompt_gap) <= now)
    }

    fn pause_until(&mut self, until: LocalDateTime) {
        self.paused_until = Some(until);
        self.nags = 0;
        self.return_due = None;
    }

    /// Sets the next reminder, moved past a running pause.
    fn schedule(&mut self, cfg: &ScheduleConfig, next: Option<LocalDateTime>) {
        self.next_remind = match (next, self.paused_until) {
            (Some(t), Some(until)) if t < until => next_working_instant(cfg, until),
            _ => next,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i32, m: u8, d: u8, h: u16, min: u16) -> LocalDateTime {
        LocalDateTime::at(Date::new(y, m, d).unwrap(), TimeOfDay::hm(h, min))
    }

    /// January 2027: 1 = Fri, 2-3 = weekend, 4 = Mon, 8 = Fri, 11 = Mon.
    fn jan(d: u8, h: u16, min: u16) -> LocalDateTime {
        at(2027, 1, d, h, min)
    }

    fn present(now: LocalDateTime) -> TickInput {
        TickInput { now, idle_seconds: 0, locked: false, busy: false, showing: false, machine: crate::machine::MachineState::default() }
    }

    fn due_at(t: LocalDateTime) -> SchedulerState {
        SchedulerState { next_remind: Some(t), ..SchedulerState::default() }
    }

    fn remind(nag: u8, welcome_back: bool, last_of_shift: bool) -> Decision {
        Decision::Remind(RemindInfo { nag, welcome_back, last_of_shift })
    }

    fn setup() -> (ScheduleConfig, BehaviorConfig, fastrand::Rng) {
        (ScheduleConfig::default(), BehaviorConfig::default(), fastrand::Rng::with_seed(7))
    }

    #[test]
    fn work_day_helpers() {
        let mut cfg = ScheduleConfig::default();
        cfg.skip_dates.push(Date::new(2027, 1, 1).unwrap());
        assert_eq!(work_phase(&cfg, at(2027, 1, 1, 9, 0)), WorkPhase::DayOff);
        assert_eq!(work_phase(&cfg, at(2027, 1, 2, 9, 0)), WorkPhase::DayOff);
        assert_eq!(work_phase(&cfg, at(2027, 1, 4, 7, 59)), WorkPhase::BeforeWork);
        assert_eq!(work_phase(&cfg, at(2027, 1, 4, 12, 30)), WorkPhase::Lunch);
        assert_eq!(work_phase(&cfg, at(2027, 1, 4, 13, 0)), WorkPhase::Working);
        assert_eq!(work_phase(&cfg, at(2027, 1, 4, 17, 30)), WorkPhase::AfterWork);
        let mon = Date::new(2027, 1, 4).unwrap();
        assert_eq!(previous_work_day(&cfg, mon), Date::new(2026, 12, 31));
        assert_eq!(work_days_between(&cfg, Date::new(2026, 12, 30).unwrap(), mon), 1);
        assert_eq!(ms_until(at(2027, 1, 4, 9, 0), at(2027, 1, 4, 8, 0)), 0);
        assert_eq!(ms_until(at(2027, 1, 4, 9, 0), at(2027, 1, 4, 9, 1)), 60_000);
    }

    #[test]
    fn next_working_instant_skips_off_hours_lunch_and_days_off() {
        let cfg = ScheduleConfig::default();
        assert_eq!(next_working_instant(&cfg, jan(4, 7, 0)), Some(jan(4, 8, 0)));
        let mid_shift = LocalDateTime::new(Date::new(2027, 1, 4).unwrap(), TimeOfDay::hm(9, 10), 30);
        assert_eq!(next_working_instant(&cfg, mid_shift), Some(mid_shift));
        assert_eq!(next_working_instant(&cfg, jan(4, 12, 0)), Some(jan(4, 13, 0)));
        assert_eq!(next_working_instant(&cfg, jan(4, 17, 30)), Some(jan(5, 8, 0)));
        assert_eq!(next_working_instant(&cfg, jan(8, 17, 45)), Some(jan(11, 8, 0)));
        assert_eq!(next_working_instant(&cfg, jan(2, 10, 0)), Some(jan(4, 8, 0)));

        let mut lunch_first = cfg.clone();
        lunch_first.lunch_start = TimeOfDay::hm(8, 0);
        lunch_first.lunch_end = TimeOfDay::hm(8, 30);
        assert_eq!(next_working_instant(&lunch_first, jan(4, 6, 0)), Some(jan(4, 8, 30)));

        let mut no_days = cfg.clone();
        no_days.work_days.clear();
        assert_eq!(next_working_instant(&no_days, jan(4, 9, 0)), None);
        let mut empty_shift = cfg;
        empty_shift.end = empty_shift.start;
        assert_eq!(next_working_instant(&empty_shift, jan(4, 9, 0)), None);
    }

    #[test]
    fn next_shift_start_is_strictly_after_the_current_shift() {
        let cfg = ScheduleConfig::default();
        assert_eq!(next_shift_start(&cfg, jan(4, 7, 0)), Some(jan(4, 8, 0)));
        assert_eq!(next_shift_start(&cfg, jan(4, 8, 0)), Some(jan(5, 8, 0)));
        assert_eq!(next_shift_start(&cfg, jan(4, 12, 30)), Some(jan(5, 8, 0)));
        assert_eq!(next_shift_start(&cfg, jan(8, 18, 0)), Some(jan(11, 8, 0)));
        assert_eq!(next_shift_start(&cfg, jan(3, 23, 59)), Some(jan(4, 8, 0)));
    }

    #[test]
    fn off_hours_never_remind_and_push_to_the_next_shift() {
        let (cfg, beh, mut rng) = setup();
        assert_eq!(next_reminder(&cfg, jan(4, 17, 0), 0), Some(jan(5, 8, 0)));
        assert_eq!(next_reminder(&cfg, jan(4, 6, 0), 0), Some(jan(4, 8, 0)));
        for now in [jan(4, 7, 59), jan(4, 17, 30), jan(4, 22, 0)] {
            let mut s = due_at(jan(4, 7, 0));
            assert_eq!(s.tick(&cfg, &beh, &present(now), &mut rng), Decision::Nothing, "{now}");
        }
        let mut s = due_at(jan(4, 7, 0));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 8, 0)), &mut rng), remind(0, false, false));
    }

    #[test]
    fn lunch_is_skipped_and_resumes_at_lunch_end() {
        let (cfg, beh, mut rng) = setup();
        assert_eq!(next_reminder(&cfg, jan(4, 11, 30), 0), Some(jan(4, 13, 0)));
        assert_eq!(next_reminder(&cfg, jan(4, 11, 10), 0), Some(jan(4, 11, 55)));
        let mut s = due_at(jan(4, 11, 50));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 12, 0)), &mut rng), Decision::Nothing);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 12, 59)), &mut rng), Decision::Nothing);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 13, 0)), &mut rng), remind(0, false, false));

        let mut later = due_at(jan(4, 11, 0));
        later.on_later(&beh, jan(4, 11, 55));
        assert_eq!(later.tick(&cfg, &beh, &present(jan(4, 12, 0)), &mut rng), Decision::Nothing);
        assert_eq!(later.next_remind_time(), Some(TimeOfDay::hm(13, 0)));
    }

    #[test]
    fn weekend_is_silent_and_friday_evening_waits_for_monday() {
        let (cfg, beh, mut rng) = setup();
        assert_eq!(work_phase(&cfg, jan(2, 10, 0)), WorkPhase::DayOff);
        assert_eq!(next_reminder(&cfg, jan(8, 17, 0), 0), Some(jan(11, 8, 0)));
        let mut s = due_at(jan(1, 16, 0));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(2, 10, 0)), &mut rng), Decision::Nothing);
        s.on_drink(&cfg, jan(2, 10, 0), &mut rng);
        assert_eq!(s.next_remind, Some(jan(4, 8, 0)));
    }

    #[test]
    fn skip_dates_are_treated_as_holidays() {
        let (mut cfg, beh, mut rng) = setup();
        cfg.skip_dates.push(Date::new(2027, 1, 1).unwrap());
        assert_eq!(next_reminder(&cfg, at(2026, 12, 31, 17, 0), 0), Some(jan(4, 8, 0)));
        let mut s = due_at(jan(1, 9, 0));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(1, 10, 0)), &mut rng), Decision::Nothing);
        assert_eq!(s.timer_plan(&cfg, at(2026, 12, 31, 18, 0), false), TimerPlan::WakeAt(jan(4, 8, 0)));
    }

    #[test]
    fn jitter_stays_within_bounds_and_reaches_both_ends() {
        let (mut cfg, _, mut rng) = setup();
        let samples: Vec<i64> = (0..2_000).map(|_| jitter(&cfg, &mut rng)).collect();
        assert!(samples.iter().all(|j| (-5..=5).contains(j)));
        assert!(samples.contains(&-5) && samples.contains(&5));
        let window = jan(4, 9, 40)..=jan(4, 9, 50);
        for _ in 0..300 {
            let mut s = SchedulerState::default();
            s.on_drink(&cfg, jan(4, 9, 0), &mut rng);
            assert!(s.next_remind.is_some_and(|t| window.contains(&t)), "{:?}", s.next_remind);
        }
        cfg.jitter_minutes = 0;
        assert!((0..100).all(|_| jitter(&cfg, &mut rng) == 0));
        cfg.interval_minutes = 0;
        assert_eq!(next_reminder(&cfg, jan(4, 9, 0), -3), Some(jan(4, 9, 1)));
    }

    #[test]
    fn idle_past_the_reset_starts_a_break_and_a_short_one_releases_the_due_reminder() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 10, 0));
        let barely_idle = TickInput { idle_seconds: 299, ..present(jan(4, 10, 0)) };
        assert_eq!(s.clone().tick(&cfg, &beh, &barely_idle, &mut rng), remind(0, false, false));

        s.active_since = Some(jan(4, 9, 0));
        let idle = TickInput { idle_seconds: 300, ..present(jan(4, 10, 0)) };
        assert_eq!(s.tick(&cfg, &beh, &idle, &mut rng), Decision::Nothing);
        assert_eq!(s.away_since, Some(jan(4, 9, 55)));
        assert_eq!(s.active_since, None);
        assert!(!s.can_interrupt(&cfg, &beh, &idle));

        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 10, 20)), &mut rng), remind(0, false, false));
        assert_eq!(s.away_since, None);
        assert_eq!(s.active_since, Some(jan(4, 10, 20)));
    }

    #[test]
    fn long_absence_greets_one_to_two_minutes_after_return() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 9, 30));
        s.nags = 1;
        s.last_remind = Some(jan(4, 9, 0));
        let idle = TickInput { idle_seconds: 300, ..present(jan(4, 9, 5)) };
        assert_eq!(s.tick(&cfg, &beh, &idle, &mut rng), Decision::Nothing);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 10, 0)), &mut rng), Decision::Nothing);
        let due = s.return_due.expect("welcome back scheduled");
        assert!((jan(4, 10, 1)..=jan(4, 10, 2)).contains(&due), "{due}");
        assert_eq!(s.next_remind_time(), Some(due.time));
        assert!(!s.can_interrupt(&cfg, &beh, &present(jan(4, 10, 0))));
        assert_eq!(s.tick(&cfg, &beh, &present(due.add_seconds(-1)), &mut rng), Decision::Nothing);
        assert_eq!(s.tick(&cfg, &beh, &present(due), &mut rng), remind(0, true, false));
        s.on_shown(due);
        assert_eq!(s.return_due, None);
    }

    #[test]
    fn lock_counts_as_away() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 14, 0));
        let locked = TickInput { locked: true, ..present(jan(4, 14, 0)) };
        assert_eq!(s.tick(&cfg, &beh, &locked, &mut rng), Decision::Nothing);
        assert_eq!(s.away_since, Some(jan(4, 14, 0)));
        assert!(!s.can_interrupt(&cfg, &beh, &locked));
    }

    #[test]
    fn morning_arrival_is_delayed_but_not_greeted_as_a_return() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 8, 0));
        let overnight = TickInput { idle_seconds: 15 * 3600, ..present(jan(4, 8, 0)) };
        assert_eq!(s.tick(&cfg, &beh, &overnight, &mut rng), Decision::Nothing);
        assert_eq!(s.away_since, Some(jan(3, 17, 0)));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 8, 20)), &mut rng), Decision::Nothing);
        assert_eq!(s.return_due, None);
        let first = s.next_remind.expect("first reminder planned");
        assert!((jan(4, 8, 21)..=jan(4, 8, 22)).contains(&first), "{first}");
        assert_eq!(s.tick(&cfg, &beh, &present(first), &mut rng), remind(0, false, false));
    }

    #[test]
    fn nags_are_capped_then_silence_until_the_next_cycle() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 10, 0));
        let mut now = jan(4, 10, 0);
        let mut timeout = now;
        let mut nags = Vec::new();
        for _ in 0..=beh.max_nags {
            match s.tick(&cfg, &beh, &present(now), &mut rng) {
                Decision::Remind(info) => nags.push(info.nag),
                other => panic!("expected a reminder at {now}, got {other:?}"),
            }
            s.on_shown(now);
            timeout = now.add_seconds(20);
            s.on_ignored(&cfg, &beh, timeout, &mut rng);
            assert_eq!(s.tick(&cfg, &beh, &present(timeout.add_minutes(5)), &mut rng), Decision::Nothing);
            now = s.next_remind.expect("next reminder planned");
            if nags.len() <= 2 {
                assert_eq!(now, timeout.add_minutes(10));
            }
        }
        assert_eq!(nags, [0, 1, 2]);
        assert_eq!(s.nags, 0);
        assert!(now >= timeout.add_minutes(40), "silence until the next cycle, got {now}");

        let no_nags = BehaviorConfig { max_nags: 0, ..beh };
        let mut quiet = due_at(jan(4, 10, 0));
        quiet.on_shown(jan(4, 10, 0));
        quiet.on_ignored(&cfg, &no_nags, jan(4, 10, 0), &mut rng);
        assert!(quiet.next_remind.is_some_and(|t| t >= jan(4, 10, 40)));
    }

    #[test]
    fn a_nag_never_carries_into_the_next_day() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 17, 20));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 17, 20)), &mut rng), remind(0, false, true));
        s.on_shown(jan(4, 17, 20));
        s.on_ignored(&cfg, &beh, jan(4, 17, 25), &mut rng);
        assert_eq!(s.next_remind, Some(jan(5, 8, 0)));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(5, 8, 0)), &mut rng), remind(0, false, false));
    }

    #[test]
    fn later_returns_after_the_retry_without_counting_a_nag() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 10, 0));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 10, 0)), &mut rng), remind(0, false, false));
        s.on_shown(jan(4, 10, 0));
        s.on_later(&beh, jan(4, 10, 1));
        assert_eq!(s.next_remind, Some(jan(4, 10, 11)));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 10, 5)), &mut rng), Decision::Nothing);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 10, 11)), &mut rng), remind(0, false, false));
    }

    #[test]
    fn last_of_shift_is_flagged_and_ends_the_day() {
        let (mut cfg, beh, mut rng) = setup();
        assert!(!is_last_of_shift(&cfg, jan(4, 10, 0)));
        assert!(!is_last_of_shift(&cfg, jan(4, 11, 30)));
        assert!(!is_last_of_shift(&cfg, jan(4, 16, 39)));
        assert!(is_last_of_shift(&cfg, jan(4, 16, 40)));
        assert!(is_last_of_shift(&cfg, jan(8, 17, 0)));

        let mut s = due_at(jan(4, 16, 45));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 16, 45)), &mut rng), remind(0, false, true));
        s.on_shown(jan(4, 16, 45));
        s.on_drink(&cfg, jan(4, 16, 46), &mut rng);
        assert_eq!(s.next_remind, Some(jan(5, 8, 0)));

        cfg.jitter_minutes = 0;
        assert!(!is_last_of_shift(&cfg, jan(4, 16, 44)));
        assert!(is_last_of_shift(&cfg, jan(4, 16, 45)));
    }

    #[derive(Clone, Copy)]
    enum Answer {
        Drink,
        Later,
        Ignore,
    }

    type Shown = Vec<(LocalDateTime, RemindInfo)>;

    /// One present, undisturbed Monday on 30 s ticks; every reminder is answered the moment it appears.
    fn simulate_monday(answer: fn(LocalDateTime, &RemindInfo) -> Answer) -> (SchedulerState, Shown, u32) {
        let (cfg, beh, mut rng) = setup();
        let mut s = SchedulerState::default();
        s.recompute(&cfg, jan(4, 7, 30), &mut rng);
        let mut shown = Vec::new();
        let mut stretches = 0;
        let mut now = jan(4, 7, 30);
        while now < jan(4, 18, 0) {
            match s.tick(&cfg, &beh, &present(now), &mut rng) {
                Decision::Remind(info) => {
                    shown.push((now, info));
                    s.on_shown(now);
                    match answer(now, &info) {
                        Answer::Drink => s.on_drink(&cfg, now, &mut rng),
                        Answer::Later => s.on_later(&beh, now),
                        Answer::Ignore => s.on_ignored(&cfg, &beh, now, &mut rng),
                    }
                }
                Decision::SittingAlert => stretches += 1,
                Decision::Nothing => {}
            }
            now = now.add_seconds(30);
        }
        (s, shown, stretches)
    }

    /// Exactly one goodbye, on the first reminder past the threshold; the day ends with nothing left before tomorrow's shift.
    fn assert_goodbye_once(cfg: &ScheduleConfig, s: &SchedulerState, shown: &[(LocalDateTime, RemindInfo)]) {
        assert!(shown.iter().all(|(t, _)| work_phase(cfg, *t) == WorkPhase::Working));
        let goodbyes: Vec<usize> = shown.iter().enumerate().filter(|(_, (_, info))| info.last_of_shift).map(|(i, _)| i).collect();
        assert_eq!(goodbyes.len(), 1, "{shown:?}");
        let (before, from_goodbye) = shown.split_at(goodbyes[0]);
        assert!(before.iter().all(|(t, _)| !is_last_of_shift(cfg, *t)), "{shown:?}");
        assert!(from_goodbye.iter().all(|(t, _)| is_last_of_shift(cfg, *t)), "{shown:?}");
        assert_eq!(s.next_remind, Some(jan(5, 8, 0)));
    }

    #[test]
    fn a_full_day_reminds_only_in_working_hours_and_says_goodbye_once() {
        let cfg = ScheduleConfig::default();
        let (s, shown, stretches) = simulate_monday(|_, _| Answer::Drink);
        assert_eq!(shown.first().map(|(t, _)| *t), Some(jan(4, 8, 0)));
        assert!(shown.len() >= 9, "{} reminders", shown.len());
        assert!(shown.windows(2).all(|w| w[0].0.minutes_until(w[1].0) >= 40));
        assert!(shown.last().is_some_and(|(_, info)| info.last_of_shift));
        assert!(shown.iter().all(|(_, info)| info.nag == 0 && !info.welcome_back));
        assert_eq!(stretches, 1);
        assert_goodbye_once(&cfg, &s, &shown);

        let strategies: [fn(LocalDateTime, &RemindInfo) -> Answer; 3] = [
            |_, _| Answer::Ignore,
            |t, _| if is_last_of_shift(&ScheduleConfig::default(), t) { Answer::Ignore } else { Answer::Drink },
            |_, info| if info.last_of_shift { Answer::Later } else { Answer::Drink },
        ];
        for answer in strategies {
            let (s, shown, _) = simulate_monday(answer);
            assert_goodbye_once(&cfg, &s, &shown);
            assert!(shown.windows(2).all(|w| w[0].0.minutes_until(w[1].0) >= 10), "{shown:?}");
            assert!(shown.iter().all(|(_, info)| info.nag <= 2 && !info.welcome_back));
        }
    }

    #[test]
    fn an_ignored_or_snoozed_goodbye_is_not_said_twice() {
        let (cfg, beh, mut rng) = setup();
        let mut ignored = due_at(jan(4, 16, 45));
        assert_eq!(ignored.tick(&cfg, &beh, &present(jan(4, 16, 45)), &mut rng), remind(0, false, true));
        ignored.on_shown(jan(4, 16, 45));
        ignored.on_ignored(&cfg, &beh, jan(4, 16, 46), &mut rng);
        assert_eq!(ignored.tick(&cfg, &beh, &present(jan(4, 16, 56)), &mut rng), remind(1, false, false));

        let mut snoozed = due_at(jan(4, 16, 45));
        assert_eq!(snoozed.tick(&cfg, &beh, &present(jan(4, 16, 45)), &mut rng), remind(0, false, true));
        snoozed.on_shown(jan(4, 16, 45));
        snoozed.on_later(&beh, jan(4, 16, 46));
        assert_eq!(snoozed.tick(&cfg, &beh, &present(jan(4, 16, 56)), &mut rng), remind(0, false, false));

        let mut crossing = due_at(jan(4, 16, 35));
        let mut now = jan(4, 16, 35);
        let mut flags = Vec::new();
        for _ in 0..=beh.max_nags {
            match crossing.tick(&cfg, &beh, &present(now), &mut rng) {
                Decision::Remind(info) => flags.push((info.nag, info.last_of_shift)),
                other => panic!("expected a reminder at {now}, got {other:?}"),
            }
            crossing.on_shown(now);
            crossing.on_ignored(&cfg, &beh, now, &mut rng);
            now = crossing.next_remind.expect("next reminder planned");
        }
        assert_eq!(flags, [(0, false), (1, true), (2, false)]);
        assert_eq!(crossing.next_remind, Some(jan(5, 8, 0)));
    }

    #[test]
    fn a_drink_past_the_threshold_ends_the_day_without_another_reminder() {
        let (cfg, _, mut rng) = setup();
        let mut s = due_at(jan(4, 17, 10));
        s.last_remind = Some(jan(4, 16, 25));
        assert!(is_last_of_shift(&cfg, jan(4, 16, 50)));
        s.on_drink(&cfg, jan(4, 16, 50), &mut rng);
        assert_eq!(s.next_remind, Some(jan(5, 8, 0)));
    }

    #[test]
    fn fullscreen_postpones_until_it_ends() {
        let (cfg, mut beh, mut rng) = setup();
        let mut s = due_at(jan(4, 10, 0));
        let busy = TickInput { busy: true, ..present(jan(4, 10, 0)) };
        assert_eq!(s.tick(&cfg, &beh, &busy, &mut rng), Decision::Nothing);
        assert!(!s.can_interrupt(&cfg, &beh, &busy));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 10, 30)), &mut rng), remind(0, false, false));

        let showing = TickInput { showing: true, ..present(jan(4, 10, 0)) };
        assert_eq!(due_at(jan(4, 10, 0)).tick(&cfg, &beh, &showing, &mut rng), Decision::Nothing);

        beh.respect_fullscreen = false;
        assert_eq!(due_at(jan(4, 10, 0)).tick(&cfg, &beh, &busy, &mut rng), remind(0, false, false));
        assert!(SchedulerState::default().can_interrupt(&cfg, &beh, &busy));
    }

    #[test]
    fn pause_for_an_hour_holds_reminders_until_it_ends() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 10, 30));
        s.nags = 2;
        s.pause_for(jan(4, 10, 0), 60);
        assert_eq!(s.nags, 0);
        assert_eq!(s.next_remind, Some(jan(4, 11, 0)));
        assert!(s.is_paused(jan(4, 10, 59)));
        assert!(!s.is_paused(jan(4, 11, 0)));
        s.on_drink(&cfg, jan(4, 10, 10), &mut rng);
        assert_eq!(s.next_remind, Some(jan(4, 11, 0)));
        assert!(!s.can_interrupt(&cfg, &beh, &present(jan(4, 10, 30))));
        s.next_remind = Some(jan(4, 10, 20));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 10, 40)), &mut rng), Decision::Nothing);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 11, 0)), &mut rng), remind(0, false, false));
    }

    #[test]
    fn pause_rest_of_day_resumes_at_the_next_shift() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 10, 30));
        s.pause_rest_of_day(&cfg, jan(4, 10, 0));
        assert_eq!(s.paused_until, Some(jan(5, 0, 0)));
        assert_eq!(s.next_remind, Some(jan(5, 8, 0)));
        assert!(s.is_paused(jan(4, 23, 59)));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 16, 0)), &mut rng), Decision::Nothing);
        s.recompute(&cfg, jan(4, 16, 5), &mut rng);
        assert_eq!(s.next_remind, Some(jan(5, 8, 0)));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(5, 8, 0)), &mut rng), remind(0, false, false));

        let mut friday = due_at(jan(8, 15, 0));
        friday.pause_rest_of_day(&cfg, jan(8, 14, 0));
        assert_eq!(friday.next_remind, Some(jan(11, 8, 0)));
    }

    #[test]
    fn sitting_alert_fires_once_per_streak_and_resets_on_a_break() {
        let (cfg, mut beh, mut rng) = setup();
        let mut s = due_at(jan(4, 16, 0));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 8, 0)), &mut rng), Decision::Nothing);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 9, 29)), &mut rng), Decision::Nothing);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 9, 30)), &mut rng), Decision::SittingAlert);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 10, 30)), &mut rng), Decision::Nothing);
        let idle = TickInput { idle_seconds: 300, ..present(jan(4, 10, 40)) };
        assert_eq!(s.tick(&cfg, &beh, &idle, &mut rng), Decision::Nothing);
        assert!(!s.sitting_alerted);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 10, 45)), &mut rng), Decision::Nothing);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 12, 14)), &mut rng), Decision::Nothing);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 12, 15)), &mut rng), Decision::Nothing, "lunch is quiet");
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 13, 0)), &mut rng), Decision::SittingAlert);

        beh.sitting_alert_minutes = 0;
        let mut off = due_at(jan(4, 16, 0));
        off.active_since = Some(jan(4, 8, 0));
        assert_eq!(off.tick(&cfg, &beh, &present(jan(4, 11, 0)), &mut rng), Decision::Nothing);
    }

    #[test]
    fn sitting_alert_keeps_its_distance_from_reminders() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 9, 40));
        s.active_since = Some(jan(4, 8, 0));
        s.last_remind = Some(jan(4, 9, 25));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 9, 30)), &mut rng), Decision::Nothing);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 9, 35)), &mut rng), Decision::SittingAlert);
        assert_eq!(s.next_remind, Some(jan(4, 9, 45)));
    }

    #[test]
    fn a_late_stretch_never_pushes_the_goodbye_out_of_the_shift() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 17, 27));
        s.last_remind = Some(jan(4, 16, 39));
        s.active_since = Some(jan(4, 15, 50));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 17, 20)), &mut rng), Decision::Nothing);
        assert_eq!(s.next_remind, Some(jan(4, 17, 27)));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 17, 27)), &mut rng), remind(0, false, true));
        s.on_shown(jan(4, 17, 27));
        s.on_drink(&cfg, jan(4, 17, 27), &mut rng);
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 17, 29)), &mut rng), Decision::Nothing);

        let mut earlier = due_at(jan(4, 17, 12));
        earlier.last_remind = Some(jan(4, 16, 30));
        earlier.active_since = Some(jan(4, 15, 35));
        assert_eq!(earlier.tick(&cfg, &beh, &present(jan(4, 17, 5)), &mut rng), Decision::SittingAlert);
        assert_eq!(earlier.next_remind, Some(jan(4, 17, 15)));
        assert_eq!(earlier.tick(&cfg, &beh, &present(jan(4, 17, 15)), &mut rng), remind(0, false, true));
    }

    #[test]
    fn recompute_drops_stale_instants_after_clock_jumps() {
        let (cfg, _, mut rng) = setup();
        let mut set_back = due_at(jan(4, 15, 40));
        set_back.nags = 1;
        set_back.last_remind = Some(jan(4, 15, 0));
        set_back.away_since = Some(jan(4, 15, 10));
        set_back.return_due = Some(jan(4, 15, 12));
        set_back.recompute(&cfg, jan(4, 9, 0), &mut rng);
        assert!(set_back.next_remind.is_some_and(|t| (jan(4, 9, 40)..=jan(4, 9, 50)).contains(&t)));
        assert_eq!((set_back.nags, set_back.last_remind, set_back.away_since, set_back.return_due), (0, None, None, None));

        let mut overdue = due_at(jan(4, 9, 0));
        overdue.active_since = Some(jan(4, 8, 0));
        overdue.sitting_alerted = true;
        overdue.paused_until = Some(jan(4, 9, 30));
        overdue.recompute(&cfg, jan(4, 10, 0), &mut rng);
        assert!(overdue.next_remind.is_some_and(|t| (jan(4, 10, 1)..=jan(4, 10, 2)).contains(&t)));
        assert_eq!((overdue.active_since, overdue.sitting_alerted, overdue.paused_until), (None, false, None));

        let mut near = due_at(jan(4, 10, 20));
        near.away_since = Some(jan(4, 9, 50));
        near.recompute(&cfg, jan(4, 10, 0), &mut rng);
        assert_eq!((near.next_remind, near.away_since), (Some(jan(4, 10, 20)), Some(jan(4, 9, 50))));

        let mut paused = due_at(jan(4, 10, 20));
        paused.paused_until = Some(jan(4, 11, 0));
        paused.recompute(&cfg, jan(4, 10, 0), &mut rng);
        assert_eq!(paused.next_remind, Some(jan(4, 11, 0)));
    }

    #[test]
    fn first_run_reminds_soon_inside_the_shift() {
        let (cfg, _, mut rng) = setup();
        let mut s = SchedulerState::default();
        s.recompute(&cfg, jan(4, 10, 0), &mut rng);
        assert!(s.next_remind.is_some_and(|t| (jan(4, 10, 1)..=jan(4, 10, 2)).contains(&t)));
        let mut evening = SchedulerState::default();
        evening.recompute(&cfg, jan(4, 18, 0), &mut rng);
        assert_eq!(evening.next_remind, Some(jan(5, 8, 0)));
    }

    #[test]
    fn a_shown_reminder_without_answer_restarts_the_cycle_instead_of_repeating() {
        let (cfg, beh, mut rng) = setup();
        let mut s = due_at(jan(4, 10, 0));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 10, 0)), &mut rng), remind(0, false, false));
        s.on_shown(jan(4, 10, 0));
        let showing = TickInput { showing: true, ..present(jan(4, 10, 0).add_seconds(30)) };
        assert_eq!(s.tick(&cfg, &beh, &showing, &mut rng), Decision::Nothing);
        assert!(s.next_remind.is_some_and(|t| t >= jan(4, 10, 40)));
        assert_eq!(s.tick(&cfg, &beh, &present(jan(4, 10, 2)), &mut rng), Decision::Nothing);
    }

    #[test]
    fn can_interrupt_only_while_working_and_undisturbed() {
        let (cfg, beh, _) = setup();
        let s = SchedulerState::default();
        assert!(s.can_interrupt(&cfg, &beh, &present(jan(4, 10, 0))));
        assert!(!s.can_interrupt(&cfg, &beh, &present(jan(4, 12, 30))));
        assert!(!s.can_interrupt(&cfg, &beh, &present(jan(4, 18, 0))));
        assert!(!s.can_interrupt(&cfg, &beh, &present(jan(2, 10, 0))));
        assert!(!s.can_interrupt(&cfg, &beh, &TickInput { showing: true, ..present(jan(4, 10, 0)) }));
        let paused = SchedulerState { paused_until: Some(jan(4, 11, 0)), ..SchedulerState::default() };
        assert!(!paused.can_interrupt(&cfg, &beh, &present(jan(4, 10, 0))));
        let greeting = SchedulerState { return_due: Some(jan(4, 10, 1)), ..SchedulerState::default() };
        assert!(!greeting.can_interrupt(&cfg, &beh, &present(jan(4, 10, 0))));
    }

    #[test]
    fn timer_plan_ticks_in_the_shift_and_wakes_at_the_next_one() {
        let (cfg, _, _) = setup();
        let s = SchedulerState::default();
        assert_eq!(s.timer_plan(&cfg, jan(4, 7, 0), false), TimerPlan::WakeAt(jan(4, 8, 0)));
        assert_eq!(s.timer_plan(&cfg, jan(4, 10, 0), false), TimerPlan::Tick);
        assert_eq!(s.timer_plan(&cfg, jan(4, 12, 30), false), TimerPlan::Tick);
        assert_eq!(s.timer_plan(&cfg, jan(4, 17, 30), false), TimerPlan::WakeAt(jan(5, 8, 0)));
        assert_eq!(s.timer_plan(&cfg, jan(8, 18, 0), false), TimerPlan::WakeAt(jan(11, 8, 0)));
        assert_eq!(s.timer_plan(&cfg, jan(2, 10, 0), true), TimerPlan::Tick);
        let mut no_days = cfg;
        no_days.work_days.clear();
        assert_eq!(s.timer_plan(&no_days, jan(4, 10, 0), false), TimerPlan::Off);
    }

    #[test]
    fn next_remind_time_prefers_a_pending_welcome_back() {
        assert_eq!(SchedulerState::default().next_remind_time(), None);
        let mut s = due_at(jan(4, 14, 35));
        assert_eq!(s.next_remind_time(), Some(TimeOfDay::hm(14, 35)));
        s.return_due = Some(jan(4, 10, 1));
        assert_eq!(s.next_remind_time(), Some(TimeOfDay::hm(10, 1)));
    }

    #[test]
    fn state_round_trips_through_toml() {
        let mut s = due_at(jan(4, 14, 35));
        s.nags = 2;
        s.paused_until = Some(jan(5, 0, 0));
        let text = toml::to_string(&s).expect("serializes");
        assert!(text.contains("next_remind = \"2027-01-04T14:35:00\""), "{text}");
        assert_eq!(toml::from_str::<SchedulerState>(&text).expect("parses"), s);
        assert_eq!(toml::from_str::<SchedulerState>("").expect("empty table"), SchedulerState::default());
    }
}
