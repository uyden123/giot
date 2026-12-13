//! Vườn của Giọt: plant growth by cups watered, droop/recovery, harvest and the next plant. Never dies.
//! Pure. Tests: grows with cups, droops when yesterday < half goal, recovers by drinking,
//! harvest switches plant, never dies. Weekends and holidays do not count.
//! `PlantKind::as_str/parse` and `GardenStage::as_str/parse` define the LAN wire format.

use crate::memory::DayRecord;
use crate::time::Date;
use crate::tuning::{DROOP_FRESHNESS, FRESHNESS_PER_CUP, GARDEN_GROWTH_EASE_S, STAGE_THRESHOLDS};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlantKind {
    #[default]
    Watermelon,
    Orange,
    Strawberry,
    Sunflower,
    Cactus,
}

impl PlantKind {
    pub const ALL: [PlantKind; 5] = [PlantKind::Watermelon, PlantKind::Orange, PlantKind::Strawberry, PlantKind::Sunflower, PlantKind::Cactus];

    /// Relationship level that unlocks this plant: watermelon/orange 1, strawberry 2, sunflower 3, cactus 4.
    pub fn min_level(self) -> u8 {
        match self {
            PlantKind::Watermelon | PlantKind::Orange => 1,
            PlantKind::Strawberry => 2,
            PlantKind::Sunflower => 3,
            PlantKind::Cactus => 4,
        }
    }

    /// Vietnamese display name ("dưa hấu", "cam", "dâu", "hướng dương", "xương rồng").
    pub fn name_vi(self) -> &'static str {
        match self {
            PlantKind::Watermelon => "dưa hấu",
            PlantKind::Orange => "cam",
            PlantKind::Strawberry => "dâu",
            PlantKind::Sunflower => "hướng dương",
            PlantKind::Cactus => "xương rồng",
        }
    }

    /// The serde / LAN wire name.
    pub fn as_str(self) -> &'static str {
        match self {
            PlantKind::Watermelon => "watermelon",
            PlantKind::Orange => "orange",
            PlantKind::Strawberry => "strawberry",
            PlantKind::Sunflower => "sunflower",
            PlantKind::Cactus => "cactus",
        }
    }

    pub fn parse(s: &str) -> Option<PlantKind> {
        PlantKind::ALL.into_iter().find(|p| p.as_str() == s)
    }
}

/// Stages at `tuning::STAGE_THRESHOLDS` cups: 0 seed, 8 sprout, 30 sapling, 70 grown, 110 bud, 150 flower, 190 fruit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GardenStage {
    #[default]
    Seed,
    Sprout,
    Sapling,
    Grown,
    Bud,
    Flower,
    Fruit,
}

impl GardenStage {
    pub const ALL: [GardenStage; 7] =
        [GardenStage::Seed, GardenStage::Sprout, GardenStage::Sapling, GardenStage::Grown, GardenStage::Bud, GardenStage::Flower, GardenStage::Fruit];

    /// The serde / LAN wire name.
    pub fn as_str(self) -> &'static str {
        match self {
            GardenStage::Seed => "seed",
            GardenStage::Sprout => "sprout",
            GardenStage::Sapling => "sapling",
            GardenStage::Grown => "grown",
            GardenStage::Bud => "bud",
            GardenStage::Flower => "flower",
            GardenStage::Fruit => "fruit",
        }
    }

    pub fn parse(s: &str) -> Option<GardenStage> {
        GardenStage::ALL.into_iter().find(|g| g.as_str() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BasketEntry {
    pub plant: PlantKind,
    pub count: u32,
}

/// Persisted in memory.toml (`[garden]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GardenState {
    pub plant: PlantKind,
    /// Cups watered to the current plant.
    pub growth: u32,
    /// 1.0 fresh .. `DROOP_FRESHNESS` drooping; never below.
    pub freshness: f32,
    /// "Rổ quả": harvested fruit per plant kind.
    pub basket: Vec<BasketEntry>,
    /// Completed life cycles.
    pub cycles: u32,
    /// Last work day `new_day` evaluated.
    pub last_day: Option<Date>,
}

impl Default for GardenState {
    fn default() -> Self {
        GardenState { plant: PlantKind::Watermelon, growth: 0, freshness: 1.0, basket: Vec::new(), cycles: 0, last_day: None }
    }
}

const FRUIT_GROWTH: u32 = STAGE_THRESHOLDS[STAGE_THRESHOLDS.len() - 1];
const LAST_STAGE_POSITION: f32 = (STAGE_THRESHOLDS.len() - 1) as f32;
/// Absorbs f32 rounding so three `FRESHNESS_PER_CUP` steps from `DROOP_FRESHNESS` read as fully fresh.
const FRESH_EPSILON: f32 = 1e-3;

pub fn stage_for(growth: u32) -> GardenStage {
    STAGE_THRESHOLDS.iter().zip(GardenStage::ALL).rev().find(|(threshold, _)| growth >= **threshold).map_or(GardenStage::Seed, |(_, stage)| stage)
}

/// Continuous stage position 0.0..=6.0 (stage index + fraction to the next threshold) for smooth drawing.
pub fn growth_position(growth: u32) -> f32 {
    for (index, pair) in STAGE_THRESHOLDS.windows(2).enumerate() {
        if let [low, high] = *pair {
            if growth < high {
                return index as f32 + growth.saturating_sub(low) as f32 / (high - low) as f32;
            }
        }
    }
    LAST_STAGE_POSITION
}

/// The drawn growth while a watering plays: still at `from` until the sparkle starts, then eased to `to` over `GARDEN_GROWTH_EASE_S`.
pub fn eased_growth(from: f32, to: f32, since_sparkle_s: Option<f32>) -> f32 {
    let k = since_sparkle_s.map_or(0.0, |s| (s / GARDEN_GROWTH_EASE_S).clamp(0.0, 1.0));
    from + (to - from) * k
}

/// Values loaded from a hand-edited memory file may be NaN or out of range; NaN reads as fresh.
fn clamp_freshness(f: f32) -> f32 {
    if f.is_nan() {
        1.0
    } else {
        f.clamp(DROOP_FRESHNESS, 1.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WaterOutcome {
    pub stage_changed: bool,
    pub ready_to_harvest: bool,
}

impl GardenState {
    /// One cup = one watering: growth +1 (capped at the fruit threshold), freshness += `FRESHNESS_PER_CUP`.
    pub fn water(&mut self) -> WaterOutcome {
        let before = self.stage();
        self.growth = self.growth.saturating_add(1).min(FRUIT_GROWTH);
        let fresher = clamp_freshness(self.freshness) + FRESHNESS_PER_CUP;
        self.freshness = if fresher >= 1.0 - FRESH_EPSILON { 1.0 } else { fresher };
        WaterOutcome { stage_changed: self.stage() != before, ready_to_harvest: self.ready_to_harvest() }
    }

    /// First call on a work day: droop when the previous work day reached < half its goal. Idempotent per day.
    /// A previous day at half its goal or more leaves it fully fresh, no record keeps today's look, a date not after `last_day` is ignored.
    pub fn new_day(&mut self, today: Date, previous_workday: Option<DayRecord>) {
        if self.last_day.is_some_and(|last| last >= today) {
            return;
        }
        self.last_day = Some(today);
        self.freshness = match previous_workday {
            Some(day) if u64::from(day.cups) * 2 < u64::from(day.goal) => DROOP_FRESHNESS,
            Some(_) => 1.0,
            None => clamp_freshness(self.freshness),
        };
    }

    pub fn stage(&self) -> GardenStage {
        stage_for(self.growth)
    }

    pub fn ready_to_harvest(&self) -> bool {
        self.growth >= FRUIT_GROWTH
    }

    pub fn drooping(&self) -> bool {
        self.freshness_level() < 1.0 - FRESH_EPSILON
    }

    /// `freshness` clamped to `DROOP_FRESHNESS..=1.0`, for drawing (`PotView::freshness`).
    pub fn freshness_level(&self) -> f32 {
        clamp_freshness(self.freshness)
    }

    /// Puts one fruit in the basket and sows a different plant unlocked at `level`; returns the new kind.
    /// Kinds never harvested yet are preferred, so a newly unlocked plant comes up next.
    pub fn harvest(&mut self, level: u8, rng: &mut fastrand::Rng) -> PlantKind {
        let current = self.plant;
        match self.basket.iter_mut().find(|entry| entry.plant == current) {
            Some(entry) => entry.count = entry.count.saturating_add(1),
            None => self.basket.push(BasketEntry { plant: current, count: 1 }),
        }
        let others: Vec<PlantKind> = PlantKind::ALL.into_iter().filter(|p| p.min_level() <= level && *p != current).collect();
        let unharvested: Vec<PlantKind> =
            others.iter().copied().filter(|p| !self.basket.iter().any(|entry| entry.plant == *p && entry.count > 0)).collect();
        let pool = if unharvested.is_empty() { others } else { unharvested };
        // Only an invalid level 0 leaves the pool empty: fall back to the other level-1 plant.
        let fallback = if current == PlantKind::Watermelon { PlantKind::Orange } else { PlantKind::Watermelon };
        let next = rng.choice(pool).unwrap_or(fallback);
        self.plant = next;
        self.growth = 0;
        self.cycles = self.cycles.saturating_add(1);
        next
    }

    pub fn fruits_total(&self) -> u32 {
        self.basket.iter().fold(0u32, |total, entry| total.saturating_add(entry.count))
    }
}

#[cfg(test)]
mod wire_tests {
    use super::*;

    #[test]
    fn wire_names_round_trip() {
        for p in PlantKind::ALL {
            assert_eq!(PlantKind::parse(p.as_str()), Some(p));
        }
        for g in GardenStage::ALL {
            assert_eq!(GardenStage::parse(g.as_str()), Some(g));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unicode_normalization::is_nfc;

    fn d(y: i32, m: u8, day: u8) -> Date {
        Date::new(y, m, day).unwrap()
    }

    fn record(date: Date, cups: u32, goal: u32) -> DayRecord {
        DayRecord { date, cups, goal }
    }

    #[test]
    fn plants_unlock_by_level_and_names_are_distinct_nfc() {
        let unlocked = |level: u8| PlantKind::ALL.into_iter().filter(|p| p.min_level() <= level).count();
        assert_eq!((unlocked(1), unlocked(2), unlocked(3), unlocked(4)), (2, 3, 4, 5));
        for (i, a) in PlantKind::ALL.into_iter().enumerate() {
            assert!(!a.name_vi().is_empty() && is_nfc(a.name_vi()), "{a:?}");
            for b in PlantKind::ALL.into_iter().skip(i + 1) {
                assert_ne!(a.name_vi(), b.name_vi());
            }
        }
    }

    #[test]
    fn stage_boundaries() {
        assert_eq!(stage_for(0), GardenStage::Seed);
        assert_eq!(stage_for(7), GardenStage::Seed);
        assert_eq!(stage_for(8), GardenStage::Sprout);
        assert_eq!(stage_for(29), GardenStage::Sprout);
        assert_eq!(stage_for(30), GardenStage::Sapling);
        assert_eq!(stage_for(70), GardenStage::Grown);
        assert_eq!(stage_for(110), GardenStage::Bud);
        assert_eq!(stage_for(149), GardenStage::Bud);
        assert_eq!(stage_for(150), GardenStage::Flower);
        assert_eq!(stage_for(189), GardenStage::Flower);
        assert_eq!(stage_for(190), GardenStage::Fruit);
        assert_eq!(stage_for(u32::MAX), GardenStage::Fruit);
    }

    #[test]
    fn watering_eases_from_the_old_growth_to_the_new() {
        let (from, to) = (growth_position(7), growth_position(8));
        assert_eq!(eased_growth(from, to, None), from);
        assert_eq!(eased_growth(from, to, Some(0.0)), from);
        let mid = eased_growth(from, to, Some(GARDEN_GROWTH_EASE_S / 2.0));
        assert!(mid > from && mid < to);
        assert_eq!(eased_growth(from, to, Some(GARDEN_GROWTH_EASE_S * 3.0)), to);
    }

    #[test]
    fn growth_position_is_smooth_and_matches_stages() {
        assert_eq!(growth_position(0), 0.0);
        assert_eq!(growth_position(8), 1.0);
        assert!((growth_position(19) - 1.5).abs() < 1e-6);
        assert_eq!(growth_position(190), 6.0);
        assert_eq!(growth_position(u32::MAX), 6.0);
        let mut previous = growth_position(0);
        for cups in 1..=200 {
            let p = growth_position(cups);
            assert!(p >= previous && p - previous <= 1.0 / 8.0 + 1e-6, "jump at {cups}: {previous} -> {p}");
            assert_eq!(p.floor() as usize, stage_for(cups) as usize, "cups {cups}");
            previous = p;
        }
    }

    #[test]
    fn grows_with_cups_until_fruit() {
        let mut g = GardenState::default();
        let mut changes = Vec::new();
        for cup in 1..=190u32 {
            let out = g.water();
            assert_eq!(out.ready_to_harvest, cup == 190);
            if out.stage_changed {
                changes.push((cup, g.stage()));
            }
        }
        assert_eq!(
            changes,
            vec![
                (8, GardenStage::Sprout),
                (30, GardenStage::Sapling),
                (70, GardenStage::Grown),
                (110, GardenStage::Bud),
                (150, GardenStage::Flower),
                (190, GardenStage::Fruit)
            ]
        );
        let out = g.water();
        assert_eq!(g.growth, 190);
        assert_eq!(out, WaterOutcome { stage_changed: false, ready_to_harvest: true });
    }

    #[test]
    fn droops_when_previous_workday_below_half_goal() {
        let mut g = GardenState::default();
        g.new_day(d(2027, 3, 2), Some(record(d(2027, 3, 1), 3, 8)));
        assert!(g.drooping());
        assert_eq!(g.freshness_level(), DROOP_FRESHNESS);

        let mut exactly_half = GardenState::default();
        exactly_half.new_day(d(2027, 3, 2), Some(record(d(2027, 3, 1), 4, 8)));
        assert!(!exactly_half.drooping());

        let mut odd_goal = GardenState::default();
        odd_goal.new_day(d(2027, 3, 2), Some(record(d(2027, 3, 1), 3, 7)));
        assert!(odd_goal.drooping());
        let mut odd_goal_met = GardenState::default();
        odd_goal_met.new_day(d(2027, 3, 2), Some(record(d(2027, 3, 1), 4, 7)));
        assert!(!odd_goal_met.drooping());
    }

    #[test]
    fn weekend_between_does_not_count() {
        // Monday is judged by Friday's record (the caller passes the previous work day), not by the empty weekend.
        let mut g = GardenState::default();
        g.new_day(d(2027, 3, 8), Some(record(d(2027, 3, 5), 8, 8)));
        assert!(!g.drooping());
        g.new_day(d(2027, 3, 9), Some(record(d(2027, 3, 8), 1, 8)));
        assert!(g.drooping());
    }

    #[test]
    fn recovers_by_drinking_within_the_day() {
        let mut g = GardenState::default();
        g.new_day(d(2027, 3, 2), Some(record(d(2027, 3, 1), 0, 8)));
        let growth = g.growth;
        g.water();
        g.water();
        assert!(g.drooping());
        g.water();
        assert!(!g.drooping());
        assert_eq!(g.freshness, 1.0);
        assert_eq!(g.growth, growth + 3);
    }

    #[test]
    fn new_day_is_idempotent_and_ignores_clock_set_back() {
        let mut g = GardenState::default();
        g.new_day(d(2027, 3, 2), Some(record(d(2027, 3, 1), 0, 8)));
        for _ in 0..3 {
            g.water();
        }
        g.new_day(d(2027, 3, 2), Some(record(d(2027, 3, 1), 0, 8)));
        assert!(!g.drooping());
        g.new_day(d(2027, 3, 1), Some(record(d(2027, 2, 26), 0, 8)));
        assert!(!g.drooping());
        assert_eq!(g.last_day, Some(d(2027, 3, 2)));
    }

    #[test]
    fn good_previous_day_refreshes_and_missing_record_keeps_look() {
        let mut g = GardenState { freshness: 0.6, ..GardenState::default() };
        g.new_day(d(2027, 3, 3), Some(record(d(2027, 3, 2), 1, 2)));
        assert!(!g.drooping());

        let mut g = GardenState { freshness: DROOP_FRESHNESS, ..GardenState::default() };
        g.new_day(d(2027, 3, 3), None);
        assert!(g.drooping());
        assert_eq!(g.last_day, Some(d(2027, 3, 3)));
    }

    #[test]
    fn never_dies() {
        let mut g = GardenState { growth: 75, ..GardenState::default() };
        let mut day = d(2027, 1, 4);
        for _ in 0..400 {
            let previous = day;
            day = day.add_days(1);
            g.new_day(day, Some(record(previous, 0, 8)));
            assert!(g.freshness_level() >= DROOP_FRESHNESS);
            assert_eq!(g.growth, 75);
            assert_eq!(g.plant, PlantKind::Watermelon);
            assert_eq!(g.stage(), GardenStage::Grown);
        }
        g.water();
        assert_eq!(g.growth, 76);
    }

    #[test]
    fn corrupt_freshness_is_clamped() {
        let mut g = GardenState { freshness: f32::NAN, ..GardenState::default() };
        assert_eq!(g.freshness_level(), 1.0);
        assert!(!g.drooping());
        g.water();
        assert_eq!(g.freshness, 1.0);
        let below = GardenState { freshness: -3.0, ..GardenState::default() };
        assert_eq!(below.freshness_level(), DROOP_FRESHNESS);
    }

    #[test]
    fn harvest_switches_plant_and_fills_basket() {
        let mut rng = fastrand::Rng::with_seed(7);
        let mut g = GardenState { growth: 190, ..GardenState::default() };
        assert!(g.ready_to_harvest());
        assert_eq!(g.harvest(1, &mut rng), PlantKind::Orange);
        assert_eq!((g.plant, g.growth, g.cycles, g.fruits_total()), (PlantKind::Orange, 0, 1, 1));
        assert_eq!(g.stage(), GardenStage::Seed);
        assert_eq!(g.harvest(1, &mut rng), PlantKind::Watermelon);
        assert_eq!(g.harvest(1, &mut rng), PlantKind::Orange);
        assert_eq!(g.basket, vec![BasketEntry { plant: PlantKind::Watermelon, count: 2 }, BasketEntry { plant: PlantKind::Orange, count: 1 }]);
        assert_eq!(g.fruits_total(), 3);
    }

    #[test]
    fn harvest_prefers_newly_unlocked_plants_and_never_repeats() {
        let mut g = GardenState::default();
        let mut rng = fastrand::Rng::with_seed(1);
        g.harvest(1, &mut rng);
        g.harvest(1, &mut rng);
        assert_eq!(g.harvest(2, &mut rng), PlantKind::Strawberry);
        for seed in 0..200 {
            let mut rng = fastrand::Rng::with_seed(seed);
            let mut g = GardenState::default();
            let mut seen = Vec::new();
            for _ in 0..5 {
                let before = g.plant;
                let next = g.harvest(4, &mut rng);
                assert_ne!(next, before);
                seen.push(before);
            }
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), 5, "every kind grows once before any repeats (seed {seed})");
        }
    }

    #[test]
    fn harvest_at_invalid_level_still_sows_a_level_one_plant() {
        let mut rng = fastrand::Rng::with_seed(3);
        let mut g = GardenState { plant: PlantKind::Cactus, ..GardenState::default() };
        let next = g.harvest(0, &mut rng);
        assert_eq!(next.min_level(), 1);
        assert_ne!(next, PlantKind::Cactus);
    }
}
