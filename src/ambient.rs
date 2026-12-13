//! Khoảnh khắc đời thường (level >= 3, `ambient_moments`): 1-2 random moments per work day, never within 15 minutes
//! of a reminder, same do-not-disturb rules; hide-and-seek counts as one of them, max once a day. Pure.

use crate::activity::ActivityKind;
use crate::config::ScheduleConfig;
use crate::relationship::{unlocked, Feature};
use crate::scheduler::{work_phase, WorkPhase};
use crate::time::{Date, LocalDateTime, TimeOfDay};
use crate::tuning::{AMBIENT_PER_DAY_MAX, AMBIENT_PER_DAY_MIN, AMBIENT_REMIND_GAP_MIN};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmbientKind {
    Activity(ActivityKind),
    HideSeek,
}

/// Today's planned instants (not persisted; re-planned on startup with `done` from memory).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AmbientPlan {
    pub date: Option<Date>,
    pub slots: Vec<LocalDateTime>,
}

/// Minimum distance between two moments of the same day, planned or slid.
const SLOT_GAP_MIN: i64 = 30;
const MINUTES_PER_DAY: u16 = 24 * 60;

const _: () = assert!(AMBIENT_PER_DAY_MIN <= AMBIENT_PER_DAY_MAX);

fn working_minutes(cfg: &ScheduleConfig, date: Date) -> impl Iterator<Item = TimeOfDay> + '_ {
    (0..MINUTES_PER_DAY).map(TimeOfDay).filter(move |t| work_phase(cfg, LocalDateTime::at(date, *t)) == WorkPhase::Working)
}

/// `AMBIENT_PER_DAY_MIN..=MAX` instants inside work hours, outside lunch, at least 30 min apart.
/// Fewer when the shift is too short for the spacing; none on a day off.
pub fn plan_day(cfg: &ScheduleConfig, date: Date, rng: &mut fastrand::Rng) -> AmbientPlan {
    let available = working_minutes(cfg, date).count();
    let gap = SLOT_GAP_MIN as usize;
    let mut count = usize::from(rng.u8(AMBIENT_PER_DAY_MIN..=AMBIENT_PER_DAY_MAX));
    while count > 1 && available <= (count - 1) * gap {
        count -= 1;
    }
    if available == 0 {
        count = 0;
    }
    let free_span = available.saturating_sub(count.saturating_sub(1) * gap);
    let mut offsets: Vec<usize> = (0..count).map(|_| rng.usize(..free_span)).collect();
    offsets.sort_unstable();
    let slots = offsets
        .iter()
        .enumerate()
        .filter_map(|(i, offset)| working_minutes(cfg, date).nth(offset + i * gap))
        .map(|t| LocalDateTime::at(date, t))
        .collect();
    AmbientPlan { date: Some(date), slots }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmbientGate {
    pub now: LocalDateTime,
    pub last_remind: Option<LocalDateTime>,
    pub next_remind: Option<LocalDateTime>,
    /// `SchedulerState::can_interrupt` for this tick's `TickInput` (`showing` set while anything is on screen).
    /// It is false outside `WorkPhase::Working`, which keeps a slot slid by the 15-minute rule out of lunch and after-work (`due` has no schedule).
    pub can_interrupt: bool,
    pub level: u8,
    pub enabled: bool,
    pub done_today: u8,
}

/// First instant at which no reminder is within `AMBIENT_REMIND_GAP_MIN` of `now`, when one is.
fn reminder_quiet_from(gate: &AmbientGate) -> Option<LocalDateTime> {
    let gap_s = AMBIENT_REMIND_GAP_MIN * 60;
    [gate.last_remind, gate.next_remind]
        .into_iter()
        .flatten()
        .filter(|remind| gate.now.seconds_until(*remind).abs() < gap_s)
        .map(|remind| remind.add_minutes(AMBIENT_REMIND_GAP_MIN))
        .max()
}

/// Consumes and reports a due slot. A slot blocked by the 15-minute rule slides forward instead of being lost.
/// A due slot waiting on `can_interrupt` stays due; after a moment fires the remaining slots keep 30 min distance.
pub fn due(plan: &mut AmbientPlan, gate: &AmbientGate) -> bool {
    if !gate.enabled || !unlocked(Feature::Ambient, gate.level) || gate.done_today >= AMBIENT_PER_DAY_MAX || plan.date != Some(gate.now.date) {
        return false;
    }
    let Some((index, _)) = plan.slots.iter().enumerate().filter(|(_, slot)| **slot <= gate.now).min_by_key(|(_, slot)| **slot) else {
        return false;
    };
    if let Some(quiet) = reminder_quiet_from(gate) {
        for slot in plan.slots.iter_mut().filter(|slot| **slot < quiet) {
            *slot = quiet;
        }
        return false;
    }
    if !gate.can_interrupt {
        return false;
    }
    plan.slots.remove(index);
    let spaced = gate.now.add_minutes(SLOT_GAP_MIN);
    for slot in plan.slots.iter_mut().filter(|slot| **slot < spaced) {
        *slot = spaced;
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickInput {
    pub level: u8,
    pub hide_done_today: bool,
    pub has_platform: bool,
    pub garden_enabled: bool,
}

fn candidates() -> impl Iterator<Item = AmbientKind> {
    ActivityKind::AMBIENT.into_iter().map(AmbientKind::Activity).chain(std::iter::once(AmbientKind::HideSeek))
}

fn weight(kind: AmbientKind) -> u32 {
    match kind {
        AmbientKind::HideSeek => 4,
        AmbientKind::Activity(ActivityKind::WaterGarden | ActivityKind::WalkRoof) => 3,
        AmbientKind::Activity(ActivityKind::Yawn) => 1,
        AmbientKind::Activity(_) => 2,
    }
}

fn allowed(kind: AmbientKind, input: PickInput) -> bool {
    match kind {
        AmbientKind::HideSeek => !input.hide_done_today && unlocked(Feature::HideSeek, input.level),
        AmbientKind::Activity(ActivityKind::WalkRoof) => input.has_platform,
        AmbientKind::Activity(ActivityKind::WaterGarden) => input.garden_enabled,
        AmbientKind::Activity(ActivityKind::HighFiveOffer) => unlocked(Feature::HighFive, input.level),
        AmbientKind::Activity(_) => true,
    }
}

/// Weighted pick among the allowed kinds (window walk only with a platform, hide-and-seek once a day).
pub fn pick(input: PickInput, rng: &mut fastrand::Rng) -> AmbientKind {
    let fallback = AmbientKind::Activity(ActivityKind::Yawn);
    let total: u32 = candidates().filter(|k| allowed(*k, input)).map(weight).sum();
    if total == 0 {
        return fallback;
    }
    let mut roll = rng.u32(..total);
    for kind in candidates().filter(|k| allowed(*k, input)) {
        let w = weight(kind);
        if roll < w {
            return kind;
        }
        roll -= w;
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Weekday;

    fn d(y: i32, m: u8, day: u8) -> Date {
        Date::new(y, m, day).unwrap()
    }

    fn at(date: Date, h: u16, m: u16) -> LocalDateTime {
        LocalDateTime::at(date, TimeOfDay::hm(h, m))
    }

    /// Monday.
    const WORK_DAY: Date = Date { year: 2027, month: 3, day: 1 };

    fn gate(now: LocalDateTime) -> AmbientGate {
        AmbientGate { now, last_remind: None, next_remind: None, can_interrupt: true, level: 3, enabled: true, done_today: 0 }
    }

    fn plan(slots: &[LocalDateTime]) -> AmbientPlan {
        AmbientPlan { date: Some(WORK_DAY), slots: slots.to_vec() }
    }

    #[test]
    fn plan_stays_in_work_hours_outside_lunch_and_spaced() {
        let cfg = ScheduleConfig::default();
        assert_eq!(WORK_DAY.weekday(), Weekday::Mon);
        let mut counts = [0usize; 3];
        for seed in 0..500 {
            let p = plan_day(&cfg, WORK_DAY, &mut fastrand::Rng::with_seed(seed));
            assert_eq!(p.date, Some(WORK_DAY));
            assert!((1..=2).contains(&p.slots.len()), "seed {seed}: {:?}", p.slots);
            counts[p.slots.len()] += 1;
            for slot in &p.slots {
                assert_eq!(slot.date, WORK_DAY);
                assert_eq!(work_phase(&cfg, *slot), WorkPhase::Working, "seed {seed}: {slot}");
            }
            for pair in p.slots.windows(2) {
                assert!(pair[0].minutes_until(pair[1]) >= SLOT_GAP_MIN, "seed {seed}: {:?}", p.slots);
            }
        }
        assert!(counts[1] > 0 && counts[2] > 0, "both daily counts occur: {counts:?}");
    }

    #[test]
    fn plan_reaches_both_ends_of_the_shift() {
        let cfg = ScheduleConfig::default();
        let slots: Vec<LocalDateTime> = (0..2000).flat_map(|seed| plan_day(&cfg, WORK_DAY, &mut fastrand::Rng::with_seed(seed)).slots).collect();
        assert!(slots.iter().any(|s| s.time < TimeOfDay::hm(9, 0)));
        assert!(slots.iter().any(|s| s.time >= TimeOfDay::hm(16, 30)));
        assert!(slots.iter().any(|s| s.time >= TimeOfDay::hm(13, 0) && s.time < TimeOfDay::hm(14, 0)));
    }

    #[test]
    fn no_plan_on_days_off() {
        let mut cfg = ScheduleConfig::default();
        let saturday = d(2027, 3, 6);
        assert!(plan_day(&cfg, saturday, &mut fastrand::Rng::with_seed(1)).slots.is_empty());
        cfg.skip_dates.push(WORK_DAY);
        let p = plan_day(&cfg, WORK_DAY, &mut fastrand::Rng::with_seed(1));
        assert_eq!(p, AmbientPlan { date: Some(WORK_DAY), slots: Vec::new() });
    }

    #[test]
    fn short_shift_gets_fewer_slots() {
        let cfg = ScheduleConfig {
            start: TimeOfDay::hm(8, 0),
            end: TimeOfDay::hm(8, 20),
            lunch_start: TimeOfDay::hm(8, 0),
            lunch_end: TimeOfDay::hm(8, 0),
            ..ScheduleConfig::default()
        };
        for seed in 0..100 {
            let p = plan_day(&cfg, WORK_DAY, &mut fastrand::Rng::with_seed(seed));
            assert_eq!(p.slots.len(), 1);
            assert!(p.slots.iter().all(|s| s.time < TimeOfDay::hm(8, 20)));
        }
        let all_lunch = ScheduleConfig {
            start: TimeOfDay::hm(12, 0),
            end: TimeOfDay::hm(13, 0),
            lunch_start: TimeOfDay::hm(12, 0),
            lunch_end: TimeOfDay::hm(13, 0),
            ..ScheduleConfig::default()
        };
        assert!(plan_day(&all_lunch, WORK_DAY, &mut fastrand::Rng::with_seed(2)).slots.is_empty());
    }

    #[test]
    fn due_fires_once_when_slot_passed() {
        let mut p = plan(&[at(WORK_DAY, 10, 0)]);
        assert!(!due(&mut p, &gate(at(WORK_DAY, 9, 59))));
        assert!(due(&mut p, &gate(at(WORK_DAY, 10, 0))));
        assert!(p.slots.is_empty());
        assert!(!due(&mut p, &gate(at(WORK_DAY, 10, 1))));
    }

    #[test]
    fn reminder_gap_slides_slot_forward_and_never_loses_it() {
        let mut p = plan(&[at(WORK_DAY, 10, 0)]);
        let remind = at(WORK_DAY, 10, 10);
        let g = AmbientGate { next_remind: Some(remind), ..gate(at(WORK_DAY, 10, 0)) };
        assert!(!due(&mut p, &g));
        assert_eq!(p.slots, vec![at(WORK_DAY, 10, 25)]);
        let after = AmbientGate { last_remind: Some(remind), next_remind: Some(at(WORK_DAY, 10, 55)), ..gate(at(WORK_DAY, 10, 24)) };
        assert!(!due(&mut p, &after));
        let after = AmbientGate { now: at(WORK_DAY, 10, 25), ..after };
        assert!(due(&mut p, &after));
    }

    #[test]
    fn fifteen_minute_rule_both_sides() {
        let base = at(WORK_DAY, 10, 0);
        let blocked = |last: Option<LocalDateTime>, next: Option<LocalDateTime>| {
            let mut p = plan(&[base]);
            !due(&mut p, &AmbientGate { last_remind: last, next_remind: next, ..gate(base) })
        };
        assert!(blocked(Some(base.add_minutes(-14)), None));
        assert!(!blocked(Some(base.add_minutes(-15)), None));
        assert!(blocked(None, Some(base.add_minutes(14))));
        assert!(!blocked(None, Some(base.add_minutes(15))));
        assert!(blocked(None, Some(base.add_seconds(-30))));
        assert!(!blocked(None, Some(base.add_minutes(-40))));
    }

    #[test]
    fn slot_waits_for_do_not_disturb_to_clear() {
        let mut p = plan(&[at(WORK_DAY, 10, 0)]);
        let busy = AmbientGate { can_interrupt: false, ..gate(at(WORK_DAY, 10, 0)) };
        assert!(!due(&mut p, &busy));
        assert!(!due(&mut p, &AmbientGate { now: at(WORK_DAY, 11, 30), ..busy }));
        assert_eq!(p.slots.len(), 1);
        assert!(due(&mut p, &gate(at(WORK_DAY, 11, 31))));
    }

    #[test]
    fn slot_slid_into_lunch_waits_for_work_to_resume() {
        let cfg = ScheduleConfig::default();
        let remind_gate = |now: LocalDateTime, last_remind: Option<LocalDateTime>, next_remind: Option<LocalDateTime>| AmbientGate {
            last_remind,
            next_remind,
            can_interrupt: work_phase(&cfg, now) == WorkPhase::Working,
            ..gate(now)
        };
        let remind = at(WORK_DAY, 11, 55);
        let mut p = plan(&[at(WORK_DAY, 11, 50)]);
        assert!(!due(&mut p, &remind_gate(at(WORK_DAY, 11, 50), None, Some(remind))));
        assert_eq!(p.slots, vec![at(WORK_DAY, 12, 10)]);
        assert!(!due(&mut p, &remind_gate(at(WORK_DAY, 12, 10), Some(remind), None)));
        assert!(!due(&mut p, &remind_gate(at(WORK_DAY, 12, 59), Some(remind), None)));
        assert_eq!(p.slots.len(), 1);
        assert!(due(&mut p, &remind_gate(at(WORK_DAY, 13, 0), Some(remind), None)));
    }

    #[test]
    fn remaining_slots_keep_their_distance_after_a_late_moment() {
        let mut p = plan(&[at(WORK_DAY, 9, 0), at(WORK_DAY, 9, 40)]);
        assert!(due(&mut p, &gate(at(WORK_DAY, 9, 45))));
        assert_eq!(p.slots, vec![at(WORK_DAY, 10, 15)]);
        assert!(!due(&mut p, &gate(at(WORK_DAY, 9, 46))));
        assert!(due(&mut p, &AmbientGate { done_today: 1, ..gate(at(WORK_DAY, 10, 15)) }));
    }

    #[test]
    fn gate_conditions_keep_the_slot() {
        let now = at(WORK_DAY, 10, 0);
        for g in [
            AmbientGate { level: 2, ..gate(now) },
            AmbientGate { enabled: false, ..gate(now) },
            AmbientGate { done_today: AMBIENT_PER_DAY_MAX, ..gate(now) },
            gate(LocalDateTime::at(WORK_DAY.add_days(1), TimeOfDay::hm(10, 0))),
        ] {
            let mut p = plan(&[at(WORK_DAY, 9, 0)]);
            assert!(!due(&mut p, &g), "{g:?}");
            assert_eq!(p.slots.len(), 1);
        }
    }

    #[test]
    fn pick_respects_platform_garden_and_hide_limit() {
        let input = PickInput { level: 3, hide_done_today: true, has_platform: false, garden_enabled: false };
        for seed in 0..2000 {
            let kind = pick(input, &mut fastrand::Rng::with_seed(seed));
            assert_ne!(kind, AmbientKind::Activity(ActivityKind::WalkRoof));
            assert_ne!(kind, AmbientKind::Activity(ActivityKind::WaterGarden));
            assert_ne!(kind, AmbientKind::HideSeek);
            assert!(matches!(kind, AmbientKind::Activity(a) if ActivityKind::AMBIENT.contains(&a)));
        }
    }

    #[test]
    fn pick_reaches_every_allowed_kind() {
        let input = PickInput { level: 3, hide_done_today: false, has_platform: true, garden_enabled: true };
        let mut rng = fastrand::Rng::with_seed(9);
        let picks: Vec<AmbientKind> = (0..3000).map(|_| pick(input, &mut rng)).collect();
        for kind in candidates() {
            assert!(picks.contains(&kind), "{kind:?} never picked");
        }
        let hide = picks.iter().filter(|k| **k == AmbientKind::HideSeek).count();
        let yawn = picks.iter().filter(|k| **k == AmbientKind::Activity(ActivityKind::Yawn)).count();
        assert!(hide > yawn, "weights: hide {hide} vs yawn {yawn}");
    }

    #[test]
    fn hide_and_seek_needs_level_three() {
        let input = PickInput { level: 2, hide_done_today: false, has_platform: true, garden_enabled: true };
        let mut rng = fastrand::Rng::with_seed(4);
        assert!((0..2000).all(|_| pick(input, &mut rng) != AmbientKind::HideSeek));
    }
}
