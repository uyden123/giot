//! Long-term affection and the four relationship levels (affection never decreases).
//! Nearly every module gates on levels; the gating table is documented in architecture.md § Tuning constants and § Entrance contract.

use crate::time::Date;
use crate::tuning::{
    AFFECTION_CUP, AFFECTION_GAME, AFFECTION_GAME_DAILY_CAP, AFFECTION_GOAL_DAY, AFFECTION_HIDE_WIN, AFFECTION_PET, AFFECTION_PET_DAILY_CAP, ANNIVERSARIES,
    LEVEL_THRESHOLDS,
};

pub const MAX_LEVEL: u8 = 4;

/// 1 = người lạ, 2 = người quen, 3 = bạn thân, 4 = tri kỷ.
pub fn level_for(affection: u32) -> u8 {
    LEVEL_THRESHOLDS.iter().filter(|t| affection >= **t).count() as u8
}

/// Affection needed for the next level; `None` at level 4.
pub fn next_threshold(affection: u32) -> Option<u32> {
    LEVEL_THRESHOLDS.iter().copied().find(|t| *t > affection)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AffectionSource {
    Cup,
    GoalDay,
    Pet,
    HideWin,
    /// A finished minigame (not a quit); capped per day by `AFFECTION_GAME_DAILY_CAP`.
    Game,
    /// Days since first meeting (7, 30, 100, 365).
    Anniversary(u32),
}

/// Points for one source; pets and games are capped per day (`awarded_today` = points of that capped source already given today).
pub fn award(src: AffectionSource, awarded_today: u32) -> u32 {
    match src {
        AffectionSource::Cup => AFFECTION_CUP,
        AffectionSource::GoalDay => AFFECTION_GOAL_DAY,
        AffectionSource::Pet => AFFECTION_PET.min(AFFECTION_PET_DAILY_CAP.saturating_sub(awarded_today)),
        AffectionSource::Game => AFFECTION_GAME.min(AFFECTION_GAME_DAILY_CAP.saturating_sub(awarded_today)),
        AffectionSource::HideWin => AFFECTION_HIDE_WIN,
        AffectionSource::Anniversary(days) => ANNIVERSARIES.iter().find(|a| a.days == days).map_or(0, |a| a.affection_bonus),
    }
}

/// Adds points; returns the new level when a threshold was crossed.
pub fn add(affection: &mut u32, points: u32) -> Option<u8> {
    let before = level_for(*affection);
    *affection = affection.saturating_add(points);
    let after = level_for(*affection);
    (after > before).then_some(after)
}

/// Level-gated behaviors (§ Mối quan hệ).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Feature {
    Sulk,
    HighFive,
    SideCast,
    Quiz,
    /// Third joke button on reminders.
    JokeButton,
    Teasing,
    ThrowFun,
    Ambient,
    HideSeek,
    /// Landing on window tops after a drop/throw.
    WindowPlay,
    MondayMissYou,
    Confide,
}

impl Feature {
    pub fn min_level(self) -> u8 {
        match self {
            Feature::Sulk | Feature::HighFive | Feature::SideCast | Feature::Quiz | Feature::JokeButton => 2,
            Feature::Teasing | Feature::ThrowFun | Feature::Ambient | Feature::HideSeek | Feature::WindowPlay | Feature::MondayMissYou => 3,
            Feature::Confide => 4,
        }
    }
}

pub fn unlocked(feature: Feature, level: u8) -> bool {
    level >= feature.min_level()
}

/// Smallest milestone (`tuning::ANNIVERSARIES`) already reached and not yet celebrated. One per call: the caller marks
/// it celebrated, so milestones missed while away play on successive appearances and every gift is still given.
pub fn anniversary_due(first_met: Date, today: Date, celebrated: &[u32]) -> Option<u32> {
    let known = first_met.days_until(today);
    ANNIVERSARIES.iter().map(|a| a.days).find(|d| i64::from(*d) <= known && !celebrated.contains(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_thresholds() {
        assert_eq!(level_for(0), 1);
        assert_eq!(level_for(LEVEL_THRESHOLDS[1] - 1), 1);
        assert_eq!(level_for(LEVEL_THRESHOLDS[1]), 2);
        assert_eq!(level_for(LEVEL_THRESHOLDS[2]), 3);
        assert_eq!(level_for(u32::MAX), MAX_LEVEL);
        assert_eq!(next_threshold(0), Some(LEVEL_THRESHOLDS[1]));
        assert_eq!(next_threshold(LEVEL_THRESHOLDS[3]), None);
    }

    #[test]
    fn game_award_is_capped_per_day() {
        assert_eq!(award(AffectionSource::Game, 0), AFFECTION_GAME);
        assert_eq!(award(AffectionSource::Game, AFFECTION_GAME_DAILY_CAP), 0);
    }

    #[test]
    fn add_reports_level_up_once() {
        let mut a = LEVEL_THRESHOLDS[1] - 1;
        assert_eq!(add(&mut a, 1), Some(2));
        assert_eq!(add(&mut a, 1), None);
    }

    #[test]
    fn pet_award_is_capped_per_day() {
        assert_eq!(award(AffectionSource::Pet, 0), AFFECTION_PET);
        assert_eq!(award(AffectionSource::Pet, AFFECTION_PET_DAILY_CAP), 0);
        assert_eq!(award(AffectionSource::Anniversary(7), 0), ANNIVERSARIES[0].affection_bonus);
        assert_eq!(award(AffectionSource::Anniversary(8), 0), 0);
    }

    /// Calendar day (since first meeting) and work-day count at which each level 1..=4 was first reached.
    type Milestones = [Option<(i64, u32)>; 4];

    /// Regular drinker on the default schedule: full goal each work day, `pet_tries` pettings (daily cap applies), anniversaries on the next work day, nothing on weekends.
    fn simulate(first_met: Date, pet_tries: u32, days: i64) -> Milestones {
        let schedule = crate::config::ScheduleConfig::default();
        let mut reached: Milestones = [Some((0, 0)), None, None, None];
        let (mut affection, mut workdays, mut celebrated) = (0u32, 0u32, Vec::new());
        for day in 0..days {
            let today = first_met.add_days(day);
            if !schedule.work_days.contains(&today.weekday()) {
                continue;
            }
            workdays += 1;
            let mut gains = Vec::new();
            while let Some(milestone) = anniversary_due(first_met, today, &celebrated) {
                celebrated.push(milestone);
                gains.push(award(AffectionSource::Anniversary(milestone), 0));
            }
            gains.extend((0..schedule.daily_goal_cups).map(|_| award(AffectionSource::Cup, 0)));
            gains.push(award(AffectionSource::GoalDay, 0));
            let mut pet_points = 0;
            for _ in 0..pet_tries {
                let points = award(AffectionSource::Pet, pet_points);
                pet_points += points;
                gains.push(points);
            }
            for points in gains {
                if let Some(level) = add(&mut affection, points) {
                    reached[usize::from(level - 1)].get_or_insert((day, workdays));
                }
            }
        }
        reached
    }

    #[test]
    fn regular_drinker_calibration() {
        let monday = Date::new(2027, 1, 4).unwrap();
        for start_offset in 0..5 {
            let first_met = monday.add_days(start_offset);
            for pet_tries in [0, 4] {
                let reached = simulate(first_met, pet_tries, 120);
                let case = format!("first met {first_met}, {pet_tries} pettings a day: {reached:?}");
                let (_, l2_workdays) = reached[1].expect(&case);
                let (l3_day, _) = reached[2].expect(&case);
                let (l4_day, _) = reached[3].expect(&case);
                assert!((3..=5).contains(&l2_workdays), "level 2 after 3-5 days of use; {case}");
                assert!((14..=21).contains(&l3_day), "level 3 after 2-3 weeks; {case}");
                assert!((49..=70).contains(&l4_day), "level 4 after about 2 months; {case}");
            }
        }
    }

    #[test]
    fn anniversary_bonuses_are_part_of_the_climb() {
        let first_met = Date::new(2027, 1, 4).unwrap();
        let reached = simulate(first_met, 4, 120);
        let mut celebrated = Vec::new();
        while let Some(milestone) = anniversary_due(first_met, first_met.add_days(reached[3].unwrap().0), &celebrated) {
            celebrated.push(milestone);
        }
        assert_eq!(celebrated, [7, 30], "level 4 arrives after the 7- and 30-day bonuses, before the 100-day one");
    }

    #[test]
    fn stranger_has_no_gated_behavior() {
        let all = [
            Feature::Sulk,
            Feature::HighFive,
            Feature::SideCast,
            Feature::Quiz,
            Feature::JokeButton,
            Feature::Teasing,
            Feature::ThrowFun,
            Feature::Ambient,
            Feature::HideSeek,
            Feature::WindowPlay,
            Feature::MondayMissYou,
            Feature::Confide,
        ];
        assert!(all.iter().all(|f| !unlocked(*f, 1)), "level 1 is shy and polite: no sulks, no teasing");
        assert!(all.iter().all(|f| unlocked(*f, MAX_LEVEL)), "level 4 has everything");
        for f in all {
            for level in 1..MAX_LEVEL {
                assert!(!unlocked(f, level) || unlocked(f, level + 1), "{f:?} never locks again after level {level}");
            }
        }
    }

    #[test]
    fn levels_unlock_the_spec_behaviors() {
        let acquaintance = [Feature::Sulk, Feature::HighFive, Feature::SideCast, Feature::Quiz, Feature::JokeButton];
        let close_friend = [Feature::Teasing, Feature::ThrowFun, Feature::Ambient, Feature::HideSeek, Feature::WindowPlay, Feature::MondayMissYou];
        assert!(acquaintance.iter().all(|f| unlocked(*f, 2)));
        assert!(close_friend.iter().all(|f| !unlocked(*f, 2) && unlocked(*f, 3)));
        assert!(!unlocked(Feature::Confide, 3) && unlocked(Feature::Confide, 4));
    }

    #[test]
    fn affection_never_decreases() {
        let mut a = u32::MAX - 1;
        assert_eq!(add(&mut a, 5), None);
        assert_eq!(a, u32::MAX);
        let mut b = 10;
        add(&mut b, 0);
        assert_eq!(b, 10);
    }

    #[test]
    fn overdue_anniversaries_come_one_at_a_time() {
        let met = Date::new(2027, 1, 1).unwrap();
        assert_eq!(anniversary_due(met, met.add_days(6), &[]), None);
        assert_eq!(anniversary_due(met, met.add_days(40), &[]), Some(7));
        assert_eq!(anniversary_due(met, met.add_days(40), &[7]), Some(30));
        assert_eq!(anniversary_due(met, met.add_days(40), &[7, 30]), None);
    }
}
