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

/// The four seasons of the year by month (northern-hemisphere meteorological: spring Mar-May, summer Jun-Aug, autumn Sep-Nov, winter Dec-Feb);
/// the gate of the seasonal random events, separate from the dialogue `Season` filter (`SUMMER_MONTHS` is the same summer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum YearSeason {
    Spring,
    Summer,
    Autumn,
    Winter,
}

pub fn year_season(date: Date) -> YearSeason {
    match date.month {
        3..=5 => YearSeason::Spring,
        6..=8 => YearSeason::Summer,
        9..=11 => YearSeason::Autumn,
        _ => YearSeason::Winter,
    }
}

/// Single calendar days that dress Giọt up for the day (not seasons): worn only that day, never stored in `Memory::accessories`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DayFlags {
    /// 31/10: pumpkin hat.
    pub halloween: bool,
    /// 14/2: heart headband.
    pub valentine: bool,
    /// 1/4: disguised as a Trà Sữa cup.
    pub april_fools: bool,
    /// The anniversary of the first-met date in a later year: party hat.
    pub birthday: bool,
}

/// `first_met` is `Memory::profile::first_met`; the birthday needs it (same month and day as `first_met`, a year or more later).
pub fn day_flags(date: Date, first_met: Option<Date>) -> DayFlags {
    DayFlags {
        halloween: date.month == 10 && date.day == 31,
        valentine: date.month == 2 && date.day == 14,
        april_fools: date.month == 4 && date.day == 1,
        birthday: first_met.is_some_and(|met| met.year < date.year && met.month == date.month && met.day == date.day),
    }
}

/// Mùng 1 Tết's offset: 0 on mùng 1, 1 on mùng 2, 2 on mùng 3; `None` on other days (the lì xì egg plays on 0..=2).
pub fn tet_day(date: Date) -> Option<i64> {
    tet_date(date.year).map(|tet| tet.days_until(date)).filter(|offset| (0..=2).contains(offset))
}

/// Rằm tháng tám (lunar 15/8, Trung Thu) for `year`, from a verified table in the same way as `tet_date`; `None` outside it.
pub fn trung_thu_date(year: i32) -> Option<Date> {
    TRUNG_THU_TABLE.iter().find(|d| d.year == year).copied()
}

// Rằm tháng tám, Vietnam calendar (UTC+7); sources and the 2034 and 2041 Vietnam/China split: docs/research/tet-table.md.
const TRUNG_THU_TABLE: [Date; 21] = [
    ymd(2025, 10, 6),
    ymd(2026, 9, 25),
    ymd(2027, 9, 15),
    ymd(2028, 10, 3),
    ymd(2029, 9, 22),
    ymd(2030, 9, 12),
    ymd(2031, 10, 1),
    ymd(2032, 9, 19),
    ymd(2033, 9, 8),
    ymd(2034, 9, 26),
    ymd(2035, 9, 16),
    ymd(2036, 10, 4),
    ymd(2037, 9, 24),
    ymd(2038, 9, 13),
    ymd(2039, 10, 2),
    ymd(2040, 9, 20),
    ymd(2041, 9, 9),
    ymd(2042, 9, 28),
    ymd(2043, 9, 17),
    ymd(2044, 10, 5),
    ymd(2045, 9, 25),
];

/// `[Tết - TET_WEEK_DAYS_BEFORE, Tết + TET_WEEK_DAYS_AFTER]`, checking the table of `date.year` and the next year.
pub fn is_tet_week(date: Date) -> bool {
    [date.year, date.year.saturating_add(1)].into_iter().filter_map(tet_date).any(|tet| (-TET_WEEK_DAYS_BEFORE..=TET_WEEK_DAYS_AFTER).contains(&tet.days_until(date)))
}

/// At most one item per slot. Head: Santa hat (Noel) > crown (goal before 15:00 today) > newest unlocked head item.
/// Neck: red scarf in Tết week. Face: sunglasses in summer. Seasonal/daily items in `unlocked` are ignored; result in draw order neck, face, head.
pub fn worn(unlocked: &[AccessoryKind], flags: SeasonFlags, crown_today: bool) -> Vec<AccessoryKind> {
    worn_on(unlocked, flags, DayFlags::default(), crown_today)
}

/// `worn` plus the single-day outfits: the head slot is Santa hat (Noel) > the day's own hat (party hat > pumpkin hat > boba cup > heart band) > crown > newest unlocked head item; neck and face as in `worn`.
pub fn worn_on(unlocked: &[AccessoryKind], flags: SeasonFlags, day: DayFlags, crown_today: bool) -> Vec<AccessoryKind> {
    let seasonal_or_daily = |a: AccessoryKind| {
        a.is_calendar_day() || matches!(a, AccessoryKind::SantaHat | AccessoryKind::Crown | AccessoryKind::RedScarf | AccessoryKind::Sunglasses)
    };
    let day_hat = [
        (day.birthday, AccessoryKind::PartyHat),
        (day.halloween, AccessoryKind::PumpkinHat),
        (day.april_fools, AccessoryKind::BobaCup),
        (day.valentine, AccessoryKind::HeartBand),
    ]
    .into_iter()
    .find_map(|(on, kind)| on.then_some(kind));
    let head = if flags.noel {
        Some(AccessoryKind::SantaHat)
    } else if let Some(hat) = day_hat {
        Some(hat)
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
    fn trung_thu_table_is_plausible_lunar_data() {
        for year in 2025..=2045 {
            let ram = trung_thu_date(year).unwrap_or_else(|| panic!("missing {year}"));
            assert_eq!(Date::new(ram.year, ram.month, ram.day), Some(ram));
            assert!(ram >= d(year, 9, 5) && ram <= d(year, 10, 10), "Trung Thu {ram} outside Sep 5..Oct 10");
            let tet = tet_date(year).unwrap_or_else(|| panic!("missing Tết {year}"));
            let days_after_tet = tet.days_until(ram);
            assert!((217..=252).contains(&days_after_tet), "{year}: {days_after_tet} days after Tết");
        }
        assert_eq!(trung_thu_date(2025), Some(d(2025, 10, 6)));
        assert_eq!(trung_thu_date(2034), Some(d(2034, 9, 26)));
        assert_eq!(trung_thu_date(2041), Some(d(2041, 9, 9)));
        assert_eq!(trung_thu_date(2024), None);
        assert_eq!(trung_thu_date(2046), None);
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
    fn year_seasons_and_day_outfits() {
        assert_eq!(year_season(d(2027, 4, 5)), YearSeason::Spring);
        assert_eq!(year_season(d(2027, 7, 1)), YearSeason::Summer);
        assert_eq!(year_season(d(2027, 11, 30)), YearSeason::Autumn);
        assert_eq!(year_season(d(2027, 2, 28)), YearSeason::Winter);
        assert!(day_flags(d(2027, 10, 31), None).halloween && day_flags(d(2027, 2, 14), None).valentine && day_flags(d(2027, 4, 1), None).april_fools);
        assert!(day_flags(d(2027, 12, 1), Some(d(2026, 12, 1))).birthday);
        assert!(!day_flags(d(2026, 12, 1), Some(d(2026, 12, 1))).birthday, "the day itself is not an anniversary");
        let halloween = DayFlags { halloween: true, ..DayFlags::default() };
        assert_eq!(worn_on(&[AccessoryKind::Bow], SeasonFlags::default(), halloween, false), vec![AccessoryKind::PumpkinHat]);
        assert_eq!(worn_on(&[AccessoryKind::PumpkinHat, AccessoryKind::Bow], SeasonFlags::default(), DayFlags::default(), false), vec![AccessoryKind::Bow]);
        assert_eq!(tet_day(d(2027, 2, 7)), Some(1));
        assert_eq!(tet_day(d(2027, 2, 9)), None);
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
