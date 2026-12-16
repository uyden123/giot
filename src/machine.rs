//! Machine-state reactions (docs/arch/architecture.md § Machine state): battery, shift, uptime and monitor count, never anything personal.
//! The shell probes the machine once per Tick (`win::power::probe`: `GetSystemPowerStatus`, `GetTickCount64`, the cached monitor count) into `MachineState`, which rides in `scheduler::TickInput`.
//! `MachineWatch::observe` compares it with the previous Tick and returns at most one `MachineEvent`; the world turns it into a `machine_say` line and, for a few, a tiny scene. Nothing is stored beyond today's flags.

use crate::config::MachineConfig;
use crate::time::{LocalDateTime, TimeOfDay};
use crate::tuning::{MACHINE_EARLY_BEFORE, MACHINE_GAP_MIN, MACHINE_LATE_AFTER_END_MIN};
use serde::{Deserialize, Serialize};

/// A battery reading; `None` in `MachineState` on a desktop or when the probe fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    /// 0..=100.
    pub percent: u8,
    pub charging: bool,
    /// Plugged in (AC line online).
    pub on_ac: bool,
}

/// One Tick's snapshot of the machine; `Default` = nothing known (no reaction fires).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MachineState {
    pub battery: Option<Battery>,
    /// Hours since boot (`GetTickCount64`), floored.
    pub uptime_hours: u32,
    /// Attached monitors (the cached `sysinfo::monitors` length).
    pub monitors: u8,
}

/// The closed list of remarks; the wire name is the dialogue `machine` filter and the `machine_say` line key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineEvent {
    /// Battery under `MachineConfig::battery_low_percent` and not charging.
    BatteryLow,
    /// Battery under 10% and not charging.
    BatteryCritical,
    /// The charger was plugged in since the last Tick.
    PluggedIn,
    /// The charger was unplugged since the last Tick.
    Unplugged,
    /// Charging reached 100%.
    BatteryFull,
    /// Still here `MACHINE_LATE_AFTER_END_MIN` minutes after the shift end on a work day.
    WorkingLate,
    /// The first Tick of the day is before `MACHINE_EARLY_BEFORE`.
    EarlyStart,
    /// Uptime above `long_uptime_hours`.
    LongUptime,
    /// `many_monitors` or more screens.
    ManyMonitors,
}

impl MachineEvent {
    pub const ALL: [MachineEvent; 9] = [
        MachineEvent::BatteryLow,
        MachineEvent::BatteryCritical,
        MachineEvent::PluggedIn,
        MachineEvent::Unplugged,
        MachineEvent::BatteryFull,
        MachineEvent::WorkingLate,
        MachineEvent::EarlyStart,
        MachineEvent::LongUptime,
        MachineEvent::ManyMonitors,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            MachineEvent::BatteryLow => "battery_low",
            MachineEvent::BatteryCritical => "battery_critical",
            MachineEvent::PluggedIn => "plugged_in",
            MachineEvent::Unplugged => "unplugged",
            MachineEvent::BatteryFull => "battery_full",
            MachineEvent::WorkingLate => "working_late",
            MachineEvent::EarlyStart => "early_start",
            MachineEvent::LongUptime => "long_uptime",
            MachineEvent::ManyMonitors => "many_monitors",
        }
    }

    pub fn index(self) -> usize {
        MachineEvent::ALL.iter().position(|e| *e == self).unwrap_or(0)
    }
}

/// Under this percent and unplugged the remark is `BatteryCritical` rather than `BatteryLow` (never above the configured low threshold).
const BATTERY_CRITICAL_PERCENT: u8 = 10;
const FULL_PERCENT: u8 = 100;

/// Facts the rules need besides the state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WatchInput {
    pub now: LocalDateTime,
    pub shift_end: TimeOfDay,
    pub is_work_day: bool,
    /// Events already said today (`memory.today.machine`); each kind at most once a day.
    pub said_today: [bool; 9],
    /// Minutes since the last machine remark, `None` when none yet today (`tuning::MACHINE_GAP_MIN` applies).
    pub minutes_since_last: Option<i64>,
}

/// Remembers the previous snapshot to see changes (plugged, unplugged, full).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MachineWatch {
    prev: Option<MachineState>,
}

impl MachineWatch {
    /// The one remark this Tick deserves, if any, honoring `cfg.reactions`, the once-a-day and gap rules, and a first Tick (no previous snapshot: only the state rules fire, never a change). Pure; the caller records the event in `memory.today.machine`.
    pub fn observe(&mut self, state: MachineState, input: &WatchInput, cfg: &MachineConfig) -> Option<MachineEvent> {
        let prev = self.prev.replace(state);
        if !cfg.reactions || input.minutes_since_last.is_some_and(|m| m < MACHINE_GAP_MIN) {
            return None;
        }
        let first_tick = prev.is_none();
        let prev_battery = prev.and_then(|p| p.battery);
        let critical_below = BATTERY_CRITICAL_PERCENT.min(cfg.battery_low_percent);
        let unplugged_now = state.battery.filter(|b| !b.charging && !b.on_ac);
        let minutes_now = u32::from(input.now.time.minutes());
        let late_from = u32::from(input.shift_end.minutes()) + MACHINE_LATE_AFTER_END_MIN;
        let fires = |event: MachineEvent| match event {
            MachineEvent::BatteryCritical => unplugged_now.is_some_and(|b| b.percent < critical_below),
            MachineEvent::Unplugged => matches!((prev_battery, state.battery), (Some(was), Some(is)) if was.on_ac && !is.on_ac),
            MachineEvent::PluggedIn => matches!((prev_battery, state.battery), (Some(was), Some(is)) if !was.on_ac && is.on_ac),
            MachineEvent::BatteryLow => unplugged_now.is_some_and(|b| (critical_below..cfg.battery_low_percent).contains(&b.percent)),
            MachineEvent::BatteryFull => matches!((prev_battery, state.battery), (Some(was), Some(is)) if was.percent < FULL_PERCENT && is.percent >= FULL_PERCENT && is.on_ac),
            MachineEvent::WorkingLate => input.is_work_day && minutes_now >= late_from,
            MachineEvent::EarlyStart => first_tick && input.is_work_day && input.now.time < MACHINE_EARLY_BEFORE,
            MachineEvent::LongUptime => state.uptime_hours > cfg.long_uptime_hours,
            MachineEvent::ManyMonitors => state.monitors >= cfg.many_monitors,
        };
        const PRIORITY: [MachineEvent; 9] = [
            MachineEvent::BatteryCritical,
            MachineEvent::Unplugged,
            MachineEvent::PluggedIn,
            MachineEvent::BatteryLow,
            MachineEvent::BatteryFull,
            MachineEvent::WorkingLate,
            MachineEvent::EarlyStart,
            MachineEvent::LongUptime,
            MachineEvent::ManyMonitors,
        ];
        PRIORITY.into_iter().find(|event| !input.said_today[event.index()] && fires(*event))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Date;

    fn input(hour: u16, minute: u16) -> WatchInput {
        let date = Date::new(2026, 12, 16).expect("valid date");
        WatchInput { now: LocalDateTime::at(date, TimeOfDay::hm(hour, minute)), shift_end: TimeOfDay::hm(17, 30), is_work_day: true, said_today: [false; 9], minutes_since_last: None }
    }

    fn battery(percent: u8, charging: bool, on_ac: bool) -> MachineState {
        MachineState { battery: Some(Battery { percent, charging, on_ac }), uptime_hours: 1, monitors: 1 }
    }

    fn watch_after(first: MachineState) -> MachineWatch {
        let mut watch = MachineWatch::default();
        let cfg = MachineConfig::default();
        watch.observe(first, &input(10, 0), &cfg);
        watch
    }

    #[test]
    fn the_event_list_has_unique_wire_names() {
        let mut names: Vec<&str> = MachineEvent::ALL.iter().map(|e| e.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), MachineEvent::ALL.len());
    }

    #[test]
    fn state_rules_fire_on_any_tick() {
        let cfg = MachineConfig::default();
        let observe = |state: MachineState, at: WatchInput| watch_after(MachineState::default()).observe(state, &at, &cfg);
        assert_eq!(observe(battery(15, false, false), input(10, 0)), Some(MachineEvent::BatteryLow));
        assert_eq!(observe(battery(8, false, false), input(10, 0)), Some(MachineEvent::BatteryCritical));
        assert_eq!(observe(battery(15, true, true), input(10, 0)), None, "charging is not low");
        assert_eq!(observe(battery(15, false, true), input(10, 0)), None, "plugged in is not low");
        assert_eq!(observe(battery(50, false, false), input(10, 0)), None);
        assert_eq!(observe(MachineState { uptime_hours: 73, ..MachineState::default() }, input(10, 0)), Some(MachineEvent::LongUptime));
        assert_eq!(observe(MachineState { uptime_hours: 72, ..MachineState::default() }, input(10, 0)), None);
        assert_eq!(observe(MachineState { monitors: 3, ..MachineState::default() }, input(10, 0)), Some(MachineEvent::ManyMonitors));
        assert_eq!(observe(MachineState { monitors: 2, ..MachineState::default() }, input(10, 0)), None);
        assert_eq!(observe(MachineState::default(), input(18, 0)), Some(MachineEvent::WorkingLate));
        assert_eq!(observe(MachineState::default(), input(17, 59)), None, "30 minutes past 17:30 is 18:00");
        assert_eq!(observe(MachineState::default(), WatchInput { is_work_day: false, ..input(19, 0) }), None);
    }

    #[test]
    fn change_rules_need_a_previous_snapshot() {
        let cfg = MachineConfig::default();
        let mut cold = MachineWatch::default();
        assert_eq!(cold.observe(battery(60, true, true), &input(10, 0), &cfg), None, "a first snapshot is not a change");
        assert_eq!(watch_after(battery(60, false, false)).observe(battery(60, true, true), &input(10, 1), &cfg), Some(MachineEvent::PluggedIn));
        assert_eq!(watch_after(battery(60, true, true)).observe(battery(60, false, false), &input(10, 1), &cfg), Some(MachineEvent::Unplugged));
        assert_eq!(watch_after(battery(99, true, true)).observe(battery(100, false, true), &input(10, 1), &cfg), Some(MachineEvent::BatteryFull));
        assert_eq!(watch_after(battery(100, false, true)).observe(battery(100, false, true), &input(10, 1), &cfg), None);
    }

    #[test]
    fn early_start_is_the_first_tick_before_the_cutoff_on_a_work_day() {
        let cfg = MachineConfig::default();
        assert_eq!(MachineWatch::default().observe(MachineState::default(), &input(6, 29), &cfg), Some(MachineEvent::EarlyStart));
        assert_eq!(MachineWatch::default().observe(MachineState::default(), &input(6, 30), &cfg), None);
        assert_eq!(MachineWatch::default().observe(MachineState::default(), &WatchInput { is_work_day: false, ..input(6, 0) }, &cfg), None);
        assert_eq!(watch_after(MachineState::default()).observe(MachineState::default(), &input(6, 0), &cfg), None, "only the first Tick of a run");
    }

    #[test]
    fn once_a_day_gap_and_switch_are_honored() {
        let cfg = MachineConfig::default();
        let low = battery(15, false, false);
        let mut said = input(10, 0);
        said.said_today[MachineEvent::BatteryLow.index()] = true;
        assert_eq!(watch_after(low).observe(low, &said, &cfg), None, "said today");
        let soon = WatchInput { minutes_since_last: Some(MACHINE_GAP_MIN - 1), ..input(10, 0) };
        assert_eq!(watch_after(low).observe(low, &soon, &cfg), None, "too soon after the last remark");
        let later = WatchInput { minutes_since_last: Some(MACHINE_GAP_MIN), ..input(10, 0) };
        assert_eq!(watch_after(low).observe(low, &later, &cfg), Some(MachineEvent::BatteryLow));
        let off = MachineConfig { reactions: false, ..cfg };
        assert_eq!(watch_after(low).observe(low, &input(10, 0), &off), None);
        let strict = MachineConfig { battery_low_percent: 30, ..cfg };
        assert_eq!(watch_after(battery(25, false, false)).observe(battery(25, false, false), &input(10, 0), &strict), Some(MachineEvent::BatteryLow));
    }
}
