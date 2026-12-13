//! Seasonal easter eggs: Noel (20-26/12, Santa hat), Tết Nguyên Đán week (red scarf, Tết wishes, apricot branch on the pot),
//! summer (June-August, sunglasses). Also decides which accessories are worn. Pure.
//! The Tết table must be verified against the Vietnamese lunar calendar (UTC+7), not copied from a Chinese table.

use crate::character::accessory::{AccessoryKind, Slot};
use crate::time::Date;
use crate::tuning::{NOEL_FIRST_DAY, NOEL_LAST_DAY, SUMMER_MONTHS, TET_WEEK_DAYS_AFTER, TET_WEEK_DAYS_BEFORE};
use serde::{Deserialize, Serialize};

/// Dialogue `season` filter values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    Noel,
    Tet,
    Summer,
}

impl Season {
    pub const ALL: [Season; 3] = [Season::Noel, Season::Tet, Season::Summer];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeasonFlags {
    pub noel: bool,
    pub tet: bool,
    pub summer: bool,
}

impl SeasonFlags {
    pub fn has(&self, s: Season) -> bool {
        match s {
            Season::Noel => self.noel,
            Season::Tet => self.tet,
            Season::Summer => self.summer,
        }
    }
}

const fn ymd(year: i32, month: u8, day: u8) -> Date {
    Date { year, month, day }
}

// Mùng 1 Tết, Vietnam calendar (UTC+7); sources and the 2030 Vietnam/China split: docs/research/tet-table.md.
const TET_TABLE: [Date; 21] = [
    ymd(2025, 1, 29),
    ymd(2026, 2, 17),
    ymd(2027, 2, 6),
    ymd(2028, 1, 26),
    ymd(2029, 2, 13),
    ymd(2030, 2, 2),
    ymd(2031, 1, 23),
    ymd(2032, 2, 11),
    ymd(2033, 1, 31),
    ymd(2034, 2, 19),
    ymd(2035, 2, 8),
    ymd(2036, 1, 28),
    ymd(2037, 2, 15),
    ymd(2038, 2, 4),
    ymd(2039, 1, 24),
    ymd(2040, 2, 12),
    ymd(2041, 2, 1),
    ymd(2042, 1, 22),
    ymd(2043, 2, 10),
    ymd(2044, 1, 30),
    ymd(2045, 2, 17),
];

pub fn flags(date: Date) -> SeasonFlags {
    SeasonFlags {
        noel: date.month == 12 && (NOEL_FIRST_DAY..=NOEL_LAST_DAY).contains(&date.day),
        tet: is_tet_week(date),
        summer: SUMMER_MONTHS.contains(&date.month),
    }
}

/// Mùng 1 Tết for `year`, from a verified table covering at least 2025..=2045; `None` outside the table.
pub fn tet_date(year: i32) -> Option<Date> {
    TET_TABLE.iter().find(|tet| tet.year == year).copied()
}

/// `[Tết - TET_WEEK_DAYS_BEFORE, Tết + TET_WEEK_DAYS_AFTER]`, checking the table of `date.year` and the next year.
pub fn is_tet_week(date: Date) -> bool {
    [date.year, date.year.saturating_add(1)].into_iter().filter_map(tet_date).any(|tet| (-TET_WEEK_DAYS_BEFORE..=TET_WEEK_DAYS_AFTER).contains(&tet.days_until(date)))
}

/// At most one item per slot. Head: Santa hat (Noel) > crown (goal before 15:00 today) > newest unlocked head item.
/// Neck: red scarf in Tết week. Face: sunglasses in summer. Seasonal/daily items in `unlocked` are ignored; result in draw order neck, face, head.
pub fn worn(unlocked: &[AccessoryKind], flags: SeasonFlags, crown_today: bool) -> Vec<AccessoryKind> {
    let seasonal_or_daily = |a: AccessoryKind| matches!(a, AccessoryKind::SantaHat | AccessoryKind::Crown | AccessoryKind::RedScarf | AccessoryKind::Sunglasses);
    let head = if flags.noel {
        Some(AccessoryKind::SantaHat)
    } else if crown_today {
        Some(AccessoryKind::Crown)
    } else {
        unlocked.iter().rev().copied().find(|a| a.slot() == Slot::Head && !seasonal_or_daily(*a))
    };
    let neck = flags.tet.then_some(AccessoryKind::RedScarf);
    let face = flags.summer.then_some(AccessoryKind::Sunglasses);
    [neck, face, head].into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u8, day: u8) -> Date {
        Date::new(y, m, day).unwrap()
    }

    #[test]
    fn tet_table_is_plausible_lunar_data() {
        // Sources and the 2030 Vietnam/China split: docs/research/tet-table.md.
        for year in 2025..=2045 {
            let tet = tet_date(year).unwrap_or_else(|| panic!("missing {year}"));
            assert_eq!(Date::new(tet.year, tet.month, tet.day), Some(tet));
            assert!(tet >= d(year, 1, 21) && tet <= d(year, 2, 20), "Tết {tet} outside Jan 21..Feb 20");
            if let Some(next) = tet_date(year + 1) {
                let lunar_year_days = tet.days_until(next);
                assert!((353..=355).contains(&lunar_year_days) || (383..=385).contains(&lunar_year_days), "{year}: {lunar_year_days} days");
            }
        }
        assert_eq!(tet_date(2026), Some(d(2026, 2, 17)));
        assert_eq!(tet_date(2027), Some(d(2027, 2, 6)));
        assert_eq!(tet_date(2030), Some(d(2030, 2, 2)));
        assert_eq!(tet_date(2045), Some(d(2045, 2, 17)));
        assert_eq!(tet_date(2024), None);
        assert_eq!(tet_date(2046), None);
    }

    #[test]
    fn tet_week_boundaries() {
        assert!(!is_tet_week(d(2027, 2, 2)));
        assert!(is_tet_week(d(2027, 2, 3)));
        assert!(is_tet_week(d(2027, 2, 6)));
        assert!(is_tet_week(d(2027, 2, 9)));
        assert!(!is_tet_week(d(2027, 2, 10)));
        assert!(is_tet_week(d(2030, 2, 5)));
        assert!(!is_tet_week(d(2030, 2, 6)));
        assert!(is_tet_week(d(2042, 1, 19)));
        assert!(!is_tet_week(d(2026, 12, 31)));
        assert!(!is_tet_week(d(2050, 2, 1)));
        assert!(flags(d(2028, 1, 26)).tet);
    }

    #[test]
    fn noel_and_summer_boundaries() {
        assert!(!flags(d(2026, 12, 19)).noel);
        assert!(flags(d(2026, 12, 20)).noel);
        assert!(flags(d(2026, 12, 26)).noel);
        assert!(!flags(d(2026, 12, 27)).noel);
        assert!(!flags(d(2027, 1, 20)).noel);
        assert!(!flags(d(2027, 5, 31)).summer);
        assert!(flags(d(2027, 6, 1)).summer);
        assert!(flags(d(2027, 8, 31)).summer);
        assert!(!flags(d(2027, 9, 1)).summer);
        assert_eq!(flags(d(2027, 10, 15)), SeasonFlags::default());
        let noel = flags(d(2026, 12, 24));
        assert!(Season::ALL.into_iter().filter(|s| noel.has(*s)).eq([Season::Noel]));
    }

    #[test]
    fn head_slot_priority() {
        let unlocked = [AccessoryKind::Bow, AccessoryKind::WaterStar, AccessoryKind::Flower];
        let noel = SeasonFlags { noel: true, ..SeasonFlags::default() };
        assert_eq!(worn(&unlocked, noel, true), vec![AccessoryKind::SantaHat]);
        assert_eq!(worn(&unlocked, SeasonFlags::default(), true), vec![AccessoryKind::Crown]);
        assert_eq!(worn(&unlocked, SeasonFlags::default(), false), vec![AccessoryKind::Flower]);
        assert_eq!(worn(&[], SeasonFlags::default(), false), Vec::<AccessoryKind>::new());
    }

    #[test]
    fn seasonal_items_only_in_season() {
        let unlocked = [AccessoryKind::Seashell, AccessoryKind::SantaHat, AccessoryKind::Sunglasses, AccessoryKind::RedScarf, AccessoryKind::Crown];
        assert_eq!(worn(&unlocked, SeasonFlags::default(), false), vec![AccessoryKind::Seashell]);
        let all = SeasonFlags { noel: false, tet: true, summer: true };
        assert_eq!(worn(&unlocked, all, false), vec![AccessoryKind::RedScarf, AccessoryKind::Sunglasses, AccessoryKind::Seashell]);
    }

    #[test]
    fn at_most_one_item_per_slot() {
        let every = AccessoryKind::ALL;
        let flags = SeasonFlags { noel: true, tet: true, summer: true };
        for crown in [false, true] {
            let items = worn(&every, flags, crown);
            for slot in [Slot::Head, Slot::Face, Slot::Neck] {
                assert_eq!(items.iter().filter(|a| a.slot() == slot).count(), 1, "{slot:?} in {items:?}");
            }
        }
    }
}
