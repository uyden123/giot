//! When the four 0.2.0 side characters may visit and which scene each plays (docs/arch/architecture.md § Side characters).
//! Pure: facts in, ids out. `director::cast_eligible` chains `eligible` after the 0.2.0 cast.

use crate::character::CharacterId;
use crate::time::{Date, TimeOfDay};

/// What the rules read; built by the world from `Memory` and `Config`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SideFacts {
    pub level: u8,
    pub today: Date,
    pub time: TimeOfDay,
    pub side_characters: bool,
    /// Last visit per `CharacterId::NEW_CAST` entry, in that order (`CastMemory::side_last`).
    pub last: [Option<Date>; 4],
    /// Chapters told (bit n = chapter n); some visits belong to a season.
    pub chapters_told: u32,
}

/// Visits of the same character are at least this many days apart.
pub const SIDE_MIN_DAYS_APART: [i64; 4] = [3, 7, 10, 5];

/// Level gates come from `CharacterId::min_level`. Ông Mặt Trời: June-August, 10:00-15:00, level 2. Mèo Mướp: any month, level 2. Bình Giữ Nhiệt: level 3, in the cool months (November-February, the thermos is in season). Bé Hạt Mưa: May-October, level 1.
pub fn eligible(f: &SideFacts) -> Vec<CharacterId> {
    if !f.side_characters {
        return Vec::new();
    }
    let month = f.today.month;
    let hour = f.time.hour();
    CharacterId::NEW_CAST
        .into_iter()
        .enumerate()
        .filter(|&(i, who)| {
            let in_season = match who {
                CharacterId::OngMatTroi => (6..=8).contains(&month) && (10..15).contains(&hour),
                CharacterId::BinhGiuNhiet => matches!(month, 11 | 12 | 1 | 2),
                CharacterId::HatMua => (5..=10).contains(&month),
                _ => true,
            };
            let rested = f.last[i].is_none_or(|last| last.days_until(f.today) >= SIDE_MIN_DAYS_APART[i]);
            in_season && rested && f.level >= who.min_level()
        })
        .map(|(_, who)| who)
        .collect()
}

/// The two scenes a character plays (`<name>_visit_1`, `<name>_visit_2`); the second needs the first told once (`CastMemory::met`).
pub fn scene_ids(who: CharacterId) -> Option<[&'static str; 2]> {
    match who {
        CharacterId::OngMatTroi => Some(["sun_visit_1", "sun_visit_2"]),
        CharacterId::MeoMuop => Some(["cat_visit_1", "cat_visit_2"]),
        CharacterId::BinhGiuNhiet => Some(["flask_visit_1", "flask_visit_2"]),
        CharacterId::HatMua => Some(["rain_visit_1", "rain_visit_2"]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(level: u8, month: u8, hour: u16) -> SideFacts {
        SideFacts { level, today: Date::new(2027, month, 15).expect("date"), time: TimeOfDay::hm(hour, 0), side_characters: true, last: [None; 4], chapters_told: 0 }
    }

    #[test]
    fn months_hours_and_levels_pick_who_may_come() {
        use CharacterId::{BinhGiuNhiet, HatMua, MeoMuop, OngMatTroi};
        assert_eq!(eligible(&facts(4, 7, 11)), vec![OngMatTroi, MeoMuop, HatMua]);
        assert_eq!(eligible(&facts(4, 7, 15)), vec![MeoMuop, HatMua], "the sun is gone from 15:00");
        assert_eq!(eligible(&facts(4, 7, 9)), vec![MeoMuop, HatMua], "and not up before 10:00");
        assert_eq!(eligible(&facts(4, 12, 11)), vec![MeoMuop, BinhGiuNhiet]);
        assert_eq!(eligible(&facts(4, 1, 11)), vec![MeoMuop, BinhGiuNhiet]);
        assert_eq!(eligible(&facts(4, 3, 11)), vec![MeoMuop]);
        assert_eq!(eligible(&facts(4, 5, 11)), vec![MeoMuop, HatMua]);
        assert_eq!(eligible(&facts(4, 11, 11)), vec![MeoMuop, BinhGiuNhiet]);
        assert_eq!(eligible(&facts(2, 7, 11)), vec![OngMatTroi, MeoMuop, HatMua]);
        assert_eq!(eligible(&facts(2, 12, 11)), vec![MeoMuop], "the thermos needs level 3");
        assert_eq!(eligible(&facts(1, 6, 11)), vec![HatMua], "level 1 only meets the rain cousin");
        assert!(eligible(&facts(1, 3, 11)).is_empty());
    }

    #[test]
    fn a_visit_waits_its_days_apart_and_the_switch_turns_everyone_off() {
        let mut f = facts(4, 7, 11);
        let today = f.today;
        f.last = [Some(today.add_days(-2)), Some(today.add_days(-6)), None, Some(today.add_days(-4))];
        assert!(eligible(&f).is_empty(), "every gap is one day short");
        f.last = [Some(today.add_days(-3)), Some(today.add_days(-7)), None, Some(today.add_days(-5))];
        assert_eq!(eligible(&f), vec![CharacterId::OngMatTroi, CharacterId::MeoMuop, CharacterId::HatMua]);
        f.today = Date::new(2027, 12, 15).expect("date");
        f.last = [None, None, Some(f.today.add_days(-9)), None];
        assert!(!eligible(&f).contains(&CharacterId::BinhGiuNhiet));
        f.last[2] = Some(f.today.add_days(-10));
        assert!(eligible(&f).contains(&CharacterId::BinhGiuNhiet));
        f.side_characters = false;
        assert!(eligible(&f).is_empty());
    }

    #[test]
    fn each_new_character_has_two_scenes_and_nobody_else_does() {
        for who in CharacterId::NEW_CAST {
            let [first, second] = scene_ids(who).expect("two scenes");
            assert_ne!(first, second);
            assert!(first.ends_with("_visit_1") && second.ends_with("_visit_2"));
        }
        assert_eq!(scene_ids(CharacterId::Giot), None);
        assert_eq!(scene_ids(CharacterId::TraSua), None);
    }
}
