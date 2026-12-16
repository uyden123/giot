//! Pomodoro companion (docs/arch/architecture.md § Pomodoro): focus rounds with breaks, Giọt sitting quietly at the edge on the companion layer at low fps.
//! Pure: `Pomodoro` is a session state machine in RAM driven by `update(mono_ms)` from the companion frames and the Tick; the persisted part is `PomodoroLog`.
//! Giọt says nothing while focus runs (no bubble, no sound); a break opens with a water and stretch prompt through the normal reminder machinery.

use crate::config::PomodoroConfig;
use crate::time::Date;
use serde::{Deserialize, Serialize};

const MS_PER_MIN: u64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PomoPhase {
    Focus,
    ShortBreak,
    LongBreak,
}

/// What the world reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PomoEvent {
    /// A focus round began (the first one or after a break).
    FocusStarted { round: u32 },
    /// Focus ended: `PomodoroLog::record_round`, then a break prompt (`pomo_break`, water + stretch).
    FocusEnded { round: u32, long_break: bool },
    /// The break is over and the next round is not started automatically (`auto_next` off): `pomo_done`-style nudge.
    BreakEnded,
    /// The user stopped the session.
    Stopped { minutes_focused: u32 },
}

/// A running session. `None` in the world means no Pomodoro.
#[derive(Clone, Debug, PartialEq)]
pub struct Pomodoro {
    pub settings: PomodoroConfig,
    pub phase: PomoPhase,
    pub phase_started_ms: u64,
    /// 1-based round within the cycle of `settings.rounds_before_long`.
    pub round: u32,
    /// Rounds finished in this session.
    pub finished: u32,
    pub waiting_for_next: bool,
}

impl Pomodoro {
    pub fn start(settings: PomodoroConfig, now_ms: u64) -> Pomodoro {
        Pomodoro { settings, phase: PomoPhase::Focus, phase_started_ms: now_ms, round: 1, finished: 0, waiting_for_next: false }
    }

    /// Advances the clock: returns the events that happened since the last call (at most one phase change per call).
    pub fn update(&mut self, now_ms: u64) -> Vec<PomoEvent> {
        if self.waiting_for_next || self.elapsed_ms(now_ms) < self.phase_ms() {
            return Vec::new();
        }
        match self.phase {
            PomoPhase::Focus => {
                self.finished += 1;
                let long_break = self.round >= self.settings.rounds_before_long;
                self.phase = if long_break { PomoPhase::LongBreak } else { PomoPhase::ShortBreak };
                self.phase_started_ms = now_ms;
                vec![PomoEvent::FocusEnded { round: self.round, long_break }]
            }
            PomoPhase::ShortBreak | PomoPhase::LongBreak if self.settings.auto_next => self.begin_focus(now_ms),
            PomoPhase::ShortBreak | PomoPhase::LongBreak => {
                self.waiting_for_next = true;
                vec![PomoEvent::BreakEnded]
            }
        }
    }

    /// Starts the next focus round after a break when `auto_next` is off.
    pub fn next_round(&mut self, now_ms: u64) -> Vec<PomoEvent> {
        if self.waiting_for_next {
            self.begin_focus(now_ms)
        } else {
            Vec::new()
        }
    }

    /// Ends the session now.
    pub fn stop(self, now_ms: u64) -> PomoEvent {
        let running_focus = if self.phase == PomoPhase::Focus && !self.waiting_for_next {
            (self.elapsed_ms(now_ms) / MS_PER_MIN).min(u64::from(self.settings.focus_minutes)) as u32
        } else {
            0
        };
        PomoEvent::Stopped { minutes_focused: self.finished * self.settings.focus_minutes + running_focus }
    }

    /// Seconds left in the current phase.
    pub fn remaining_s(&self, now_ms: u64) -> u32 {
        if self.waiting_for_next {
            return 0;
        }
        let left_ms = self.phase_ms().saturating_sub(self.elapsed_ms(now_ms));
        left_ms.div_ceil(1000) as u32
    }

    fn begin_focus(&mut self, now_ms: u64) -> Vec<PomoEvent> {
        self.round = if self.phase == PomoPhase::LongBreak { 1 } else { self.round + 1 };
        self.phase = PomoPhase::Focus;
        self.phase_started_ms = now_ms;
        self.waiting_for_next = false;
        vec![PomoEvent::FocusStarted { round: self.round }]
    }

    fn elapsed_ms(&self, now_ms: u64) -> u64 {
        now_ms.saturating_sub(self.phase_started_ms)
    }

    fn phase_ms(&self) -> u64 {
        let minutes = match self.phase {
            PomoPhase::Focus => self.settings.focus_minutes,
            PomoPhase::ShortBreak => self.settings.short_break_minutes,
            PomoPhase::LongBreak => self.settings.long_break_minutes,
        };
        u64::from(minutes) * MS_PER_MIN
    }
}

/// `memory.toml [pomodoro]`. Writer: `record_round`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PomodoroLog {
    pub rounds_total: u32,
    pub focus_minutes_total: u32,
    /// The day `rounds_today` counts.
    pub date: Option<Date>,
    pub rounds_today: u32,
    pub best_day_rounds: u32,
}

impl PomodoroLog {
    /// One finished focus round of `minutes` on `today`; rolls the day counter.
    pub fn record_round(&mut self, today: Date, minutes: u32) {
        if self.date != Some(today) {
            self.date = Some(today);
            self.rounds_today = 0;
        }
        self.rounds_today = self.rounds_today.saturating_add(1);
        self.rounds_total = self.rounds_total.saturating_add(1);
        self.focus_minutes_total = self.focus_minutes_total.saturating_add(minutes);
        self.best_day_rounds = self.best_day_rounds.max(self.rounds_today);
    }
}

/// The tray's view: a status row and the stats rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PomodoroMenu {
    /// "Đang tập trung, còn 18 phút" / "Nghỉ giải lao, còn 3 phút" / empty when idle.
    pub status: String,
    pub running: bool,
    pub rounds_today: u32,
    pub rounds_total: u32,
    pub focus_minutes_total: u32,
}

pub fn menu(session: Option<&Pomodoro>, log: &PomodoroLog, today: Date, now_ms: u64) -> PomodoroMenu {
    let status = session.map(|p| status_line(p, now_ms)).unwrap_or_default();
    PomodoroMenu {
        status,
        running: session.is_some(),
        rounds_today: if log.date == Some(today) { log.rounds_today } else { 0 },
        rounds_total: log.rounds_total,
        focus_minutes_total: log.focus_minutes_total,
    }
}

fn status_line(p: &Pomodoro, now_ms: u64) -> String {
    if p.waiting_for_next {
        return "Nghỉ xong rồi, sẵn sàng vòng mới".to_owned();
    }
    let minutes = p.remaining_s(now_ms).div_ceil(60);
    match p.phase {
        PomoPhase::Focus => format!("Đang tập trung, còn {minutes} phút"),
        PomoPhase::ShortBreak => format!("Nghỉ giải lao, còn {minutes} phút"),
        PomoPhase::LongBreak => format!("Nghỉ dài, còn {minutes} phút"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = MS_PER_MIN;

    fn cfg(auto_next: bool) -> PomodoroConfig {
        PomodoroConfig { focus_minutes: 25, short_break_minutes: 5, long_break_minutes: 15, rounds_before_long: 4, auto_next }
    }

    fn day(d: u8) -> Date {
        Date::new(2026, 3, d).unwrap()
    }

    #[test]
    fn auto_next_runs_four_rounds_then_a_long_break() {
        let mut p = Pomodoro::start(cfg(true), 0);
        let mut now = 0;
        let mut phases = Vec::new();
        for _ in 0..4 {
            now += 25 * MIN;
            let ev = p.update(now);
            phases.push(ev[0]);
            now += if p.phase == PomoPhase::LongBreak { 15 } else { 5 } * MIN;
            p.update(now);
        }
        let long: Vec<bool> = phases.iter().map(|e| matches!(e, PomoEvent::FocusEnded { long_break: true, .. })).collect();
        assert_eq!(long, [false, false, false, true]);
        assert_eq!((p.phase, p.round, p.finished), (PomoPhase::Focus, 1, 4));
    }

    #[test]
    fn manual_next_waits_for_the_user() {
        let mut p = Pomodoro::start(cfg(false), 0);
        p.update(25 * MIN);
        assert_eq!(p.update(30 * MIN), vec![PomoEvent::BreakEnded]);
        assert!(p.update(99 * MIN).is_empty() && p.remaining_s(99 * MIN) == 0);
        assert_eq!(p.next_round(100 * MIN), vec![PomoEvent::FocusStarted { round: 2 }]);
        assert!(p.next_round(101 * MIN).is_empty());
    }

    #[test]
    fn stop_reports_finished_and_running_minutes() {
        let mut p = Pomodoro::start(cfg(true), 0);
        p.update(25 * MIN);
        p.update(30 * MIN);
        assert_eq!(p.remaining_s(30 * MIN), 25 * 60);
        assert_eq!(p.stop(40 * MIN), PomoEvent::Stopped { minutes_focused: 35 });
    }

    #[test]
    fn stats_roll_over_midnight_and_keep_the_best_day() {
        let mut log = PomodoroLog::default();
        for _ in 0..3 {
            log.record_round(day(1), 25);
        }
        log.record_round(day(2), 25);
        assert_eq!((log.rounds_today, log.rounds_total, log.best_day_rounds, log.focus_minutes_total), (1, 4, 3, 100));
        assert_eq!(menu(None, &log, day(3), 0).rounds_today, 0);
        assert_eq!(menu(None, &log, day(2), 0).rounds_today, 1);
    }

    #[test]
    fn status_reads_in_vietnamese() {
        let p = Pomodoro::start(cfg(true), 0);
        let m = menu(Some(&p), &PomodoroLog::default(), day(1), 7 * MIN);
        assert!(m.running && m.status == "Đang tập trung, còn 18 phút");
    }
}
