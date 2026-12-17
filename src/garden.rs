//! Vườn của Giọt: plant growth by cups watered, droop/recovery, harvest and the next plant. Never dies.
//! Pure. Tests: grows with cups, droops when yesterday < half goal, recovers by drinking,
//! harvest switches plant, never dies. Weekends and holidays do not count.
//! `PlantKind::as_str/parse` and `GardenStage::as_str/parse` define the LAN wire format.

use crate::memory::DayRecord;
use crate::pots::PotId;
use crate::time::Date;
use crate::tuning::{DROOP_FRESHNESS, FRESHNESS_PER_CUP, GARDEN_GROWTH_EASE_S, GOLDEN_FRUIT_CHANCE, RAINBOW_BLOOM_CHANCE, SECRET_PLANT_CHANCE, STAGE_THRESHOLDS};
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
    Tomato,
    Chili,
    Rose,
    Apple,
    Bamboo,
    PeachBlossom,
    Lotus,
    Mango,
    Pineapple,
    GrapeVine,
    CoconutPalm,
    BonsaiPine,
    MoneyTree,
    Mushroom,
    FourLeafClover,
    CrystalPlant,
}

impl PlantKind {
    pub const ALL: [PlantKind; 21] = [
        PlantKind::Watermelon,
        PlantKind::Orange,
        PlantKind::Strawberry,
        PlantKind::Sunflower,
        PlantKind::Cactus,
        PlantKind::Tomato,
        PlantKind::Chili,
        PlantKind::Rose,
        PlantKind::Apple,
        PlantKind::Bamboo,
        PlantKind::PeachBlossom,
        PlantKind::Lotus,
        PlantKind::Mango,
        PlantKind::Pineapple,
        PlantKind::GrapeVine,
        PlantKind::CoconutPalm,
        PlantKind::BonsaiPine,
        PlantKind::MoneyTree,
        PlantKind::Mushroom,
        PlantKind::FourLeafClover,
        PlantKind::CrystalPlant,
    ];

    /// The five plants of 0.1.0.
    pub const ORIGINAL: [PlantKind; 5] = [PlantKind::Watermelon, PlantKind::Orange, PlantKind::Strawberry, PlantKind::Sunflower, PlantKind::Cactus];

    /// Plants that are never in the random pool: each is found by its own rule (`GardenState::secret_rule_holds`).
    pub const SECRET: [PlantKind; 3] = [PlantKind::Mushroom, PlantKind::FourLeafClover, PlantKind::CrystalPlant];

    pub fn is_secret(self) -> bool {
        PlantKind::SECRET.contains(&self)
    }

    /// Only sown during Tết week (`HarvestCtx::tet`): the peach blossom.
    pub fn tet_only(self) -> bool {
        self == PlantKind::PeachBlossom
    }

    /// Relationship level that unlocks this plant. L1: watermelon, orange, tomato, chili. L2: strawberry, rose, apple, bamboo, peach blossom
    /// (Tết only). L3: sunflower, lotus, mango, pineapple, grape vine. L4: cactus, coconut palm, bonsai pine, money tree. Secret plants: 1
    /// (their own rule gates them, not the level).
    pub fn min_level(self) -> u8 {
        match self {
            PlantKind::Watermelon | PlantKind::Orange | PlantKind::Tomato | PlantKind::Chili => 1,
            PlantKind::Strawberry | PlantKind::Rose | PlantKind::Apple | PlantKind::Bamboo | PlantKind::PeachBlossom => 2,
            PlantKind::Sunflower | PlantKind::Lotus | PlantKind::Mango | PlantKind::Pineapple | PlantKind::GrapeVine => 3,
            PlantKind::Cactus | PlantKind::CoconutPalm | PlantKind::BonsaiPine | PlantKind::MoneyTree => 4,
            PlantKind::Mushroom | PlantKind::FourLeafClover | PlantKind::CrystalPlant => 1,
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
            PlantKind::Tomato => "cà chua",
            PlantKind::Chili => "ớt",
            PlantKind::Rose => "hoa hồng",
            PlantKind::Apple => "táo",
            PlantKind::Bamboo => "tre",
            PlantKind::PeachBlossom => "đào",
            PlantKind::Lotus => "sen",
            PlantKind::Mango => "xoài",
            PlantKind::Pineapple => "dứa",
            PlantKind::GrapeVine => "nho",
            PlantKind::CoconutPalm => "dừa",
            PlantKind::BonsaiPine => "tùng bonsai",
            PlantKind::MoneyTree => "cây kim tiền",
            PlantKind::Mushroom => "nấm",
            PlantKind::FourLeafClover => "cỏ bốn lá",
            PlantKind::CrystalPlant => "cây pha lê",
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
            PlantKind::Tomato => "tomato",
            PlantKind::Chili => "chili",
            PlantKind::Rose => "rose",
            PlantKind::Apple => "apple",
            PlantKind::Bamboo => "bamboo",
            PlantKind::PeachBlossom => "peach_blossom",
            PlantKind::Lotus => "lotus",
            PlantKind::Mango => "mango",
            PlantKind::Pineapple => "pineapple",
            PlantKind::GrapeVine => "grape_vine",
            PlantKind::CoconutPalm => "coconut_palm",
            PlantKind::BonsaiPine => "bonsai_pine",
            PlantKind::MoneyTree => "money_tree",
            PlantKind::Mushroom => "mushroom",
            PlantKind::FourLeafClover => "four_leaf_clover",
            PlantKind::CrystalPlant => "crystal_plant",
        }
    }

    pub fn parse(s: &str) -> Option<PlantKind> {
        PlantKind::ALL.into_iter().find(|p| p.as_str() == s)
    }
}

/// Stages at `tuning::STAGE_THRESHOLDS` cups: 0 seed, 3 sprout, 10 sapling, 22 grown, 36 bud, 50 flower, 65 fruit.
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
    /// Of `count`, the golden fruits. Old files have none.
    #[serde(default)]
    pub golden: u32,
}

/// The rare look of the current plant, rolled once when it is sown and kept until the harvest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RareVariant {
    #[default]
    None,
    /// Golden fruit (`GOLDEN_FRUIT_CHANCE`, about 1 in 40 life cycles).
    Golden,
    /// Rainbow flowers (`RAINBOW_BLOOM_CHANCE`); plants without showy flowers draw it as a rainbow shimmer on the leaves.
    Rainbow,
}

/// What makes this plant unlike every other of its kind; persisted so it stays the same across restarts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlantLook {
    /// Seeds leaf count, lean, shade and fruit positions in `render::garden`.
    pub seed: u32,
    pub rare: RareVariant,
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
    /// Variation seed of the current plant (0 for a plant sown before 0.2.0: the look is then the original drawing).
    pub seed: u32,
    /// Rare look of the current plant.
    pub rare: RareVariant,
    /// Secret plants found (sown at least once), in finding order.
    pub secrets: Vec<PlantKind>,
    /// Giant stage of the current plant, `0` = ordinary, `1..=GIANT_STAGES_MAX` once it keeps growing past the fruit stage (§ Giant plants).
    #[serde(default)]
    pub giant: u8,
    /// Cups watered into the current giant stage.
    #[serde(default)]
    pub giant_cups: u32,
    /// The fertilizer working now, if any.
    #[serde(default)]
    pub fertilizer: Option<ActiveFertilizer>,
    /// The pot style standing in the garden (`pots::PotId`).
    #[serde(default)]
    pub pot: PotId,
    /// A seed the user picked for the next sowing (`Inventory` holds the stock); consumed by `harvest_in`.
    #[serde(default)]
    pub chosen_seed: Option<PlantKind>,
    /// Tallest giant stage reached per plant, for the album.
    #[serde(default)]
    pub best_giant: Vec<(PlantKind, u8)>,
}

/// Giant stages past the fruit stage; the drawn height is also capped by the work area (`giant_height_logical`).
pub const GIANT_STAGES_MAX: u8 = 6;
/// Width and height in logical px of the box an ordinary plant and its pot fill; `render::garden` draws inside it.
pub const PLANT_BOX_W: f32 = 120.0;
pub const PLANT_BOX_H: f32 = 172.0;
/// Height of a top-stage giant when the screen is tall enough not to cap it.
pub const GIANT_MAX_HEIGHT_LOGICAL: f32 = 760.0;
/// Sideways growth of a giant per logical px of height it gained over the ordinary box.
const GIANT_SPREAD_PER_HEIGHT: f32 = 0.42;
/// Cups to reach each next giant stage without a fertilizer (a giant fertilizer skips stages).
pub const GIANT_CUPS_PER_STAGE: u32 = 30;

/// Fertilizers: bought in the shop or won; one is spread on the current plant and works for a number of cups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FertilizerKind {
    Basic,
    Fast,
    Super,
    GoldenChance,
    Giant,
    Rainbow,
    Everbloom,
    Lucky,
}

impl FertilizerKind {
    pub const ALL: [FertilizerKind; 8] = [
        FertilizerKind::Basic,
        FertilizerKind::Fast,
        FertilizerKind::Super,
        FertilizerKind::GoldenChance,
        FertilizerKind::Giant,
        FertilizerKind::Rainbow,
        FertilizerKind::Everbloom,
        FertilizerKind::Lucky,
    ];

    pub fn name_vi(self) -> &'static str {
        match self {
            FertilizerKind::Basic => "Phân thường",
            FertilizerKind::Fast => "Phân mau lớn",
            FertilizerKind::Super => "Phân siêu tốc",
            FertilizerKind::GoldenChance => "Phân quả vàng",
            FertilizerKind::Giant => "Phân khổng lồ",
            FertilizerKind::Rainbow => "Phân cầu vồng",
            FertilizerKind::Everbloom => "Phân nở quanh năm",
            FertilizerKind::Lucky => "Phân may mắn",
        }
    }

    /// The table: growth per cup and chance bonuses last `cups` cups of watering, the giant fertilizer is instant.
    pub fn effect(self) -> FertilizerEffect {
        let (extra_growth_per_cup, cups, golden_bonus, rainbow_bonus, giant_steps) = match self {
            FertilizerKind::Basic => (1, 4, 0.0, 0.0, 0),
            FertilizerKind::Fast => (1, 10, 0.0, 0.0, 0),
            FertilizerKind::Super => (2, 12, 0.0, 0.0, 0),
            FertilizerKind::GoldenChance => (1, 15, 0.30, 0.0, 0),
            FertilizerKind::Giant => (0, 0, 0.0, 0.0, 2),
            FertilizerKind::Rainbow => (1, 15, 0.0, 0.30, 0),
            FertilizerKind::Everbloom => (1, 20, 0.05, 0.10, 0),
            FertilizerKind::Lucky => (1, 10, 0.15, 0.15, 0),
        };
        FertilizerEffect { extra_growth_per_cup, cups, golden_bonus, rainbow_bonus, giant_steps }
    }
}

/// What a fertilizer does while it lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FertilizerEffect {
    /// Extra growth points per cup.
    pub extra_growth_per_cup: u32,
    /// How many cups it works for.
    pub cups: u32,
    /// Added, when the plant is harvested, to `GOLDEN_FRUIT_CHANCE` / `RAINBOW_BLOOM_CHANCE` when the next harvest rolls.
    pub golden_bonus: f32,
    pub rainbow_bonus: f32,
    /// Giant stages gained at once (also needs the plant to be at the fruit stage or beyond).
    pub giant_steps: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveFertilizer {
    pub kind: FertilizerKind,
    /// Cups of extra growth still to come; at 0 the chance bonuses still wait for the harvest.
    pub cups_left: u32,
}

impl Default for GardenState {
    fn default() -> Self {
        GardenState {
            plant: PlantKind::Watermelon,
            growth: 0,
            freshness: 1.0,
            basket: Vec::new(),
            cycles: 0,
            last_day: None,
            seed: 0,
            rare: RareVariant::None,
            secrets: Vec::new(),
            giant: 0,
            giant_cups: 0,
            fertilizer: None,
            pot: PotId::default(),
            chosen_seed: None,
            best_giant: Vec::new(),
        }
    }
}

/// What a harvest may pick next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HarvestCtx {
    pub level: u8,
    /// Tết week: the peach blossom joins the pool.
    pub tet: bool,
}

/// What `GardenState::harvest_in` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Harvest {
    pub picked: PlantKind,
    /// The picked fruit was golden (`rare` was `Golden`).
    pub golden: bool,
    pub next: PlantKind,
    /// `next` is a secret plant found for the first time.
    pub secret_found: bool,
    /// Fruits the harvest paid: `1 + giant`.
    pub fruits: u32,
    /// The giant stage the picked plant had reached.
    pub giant: u8,
}

const FRUIT_GROWTH: u32 = STAGE_THRESHOLDS[STAGE_THRESHOLDS.len() - 1];
const LAST_STAGE_POSITION: f32 = (STAGE_THRESHOLDS.len() - 1) as f32;
/// Absorbs f32 rounding so three `FRESHNESS_PER_CUP` steps from `DROOP_FRESHNESS` read as fully fresh.
const FRESH_EPSILON: f32 = 1e-3;

pub fn stage_for(growth: u32) -> GardenStage {
    STAGE_THRESHOLDS.iter().zip(GardenStage::ALL).rev().find(|(threshold, _)| growth >= **threshold).map_or(GardenStage::Seed, |(_, stage)| stage)
}

/// Drawn height of a giant plant in logical px: it grows with `giant_position` but never past `GIANT_WORK_AREA_SHARE` of the work area height (`work_height_px / scale`), so a giant never leaves the screen. An ordinary plant (position 0) keeps the box height.
pub fn giant_height_logical(giant_position: f32, work_height_px: f32, scale: f32) -> f32 {
    let p = if giant_position.is_finite() { giant_position.clamp(0.0, f32::from(GIANT_STAGES_MAX)) } else { 0.0 };
    if p <= 0.0 {
        return PLANT_BOX_H;
    }
    let cap = if work_height_px.is_finite() && scale.is_finite() && scale > 0.0 { GIANT_WORK_AREA_SHARE * work_height_px / scale } else { PLANT_BOX_H };
    let top = GIANT_MAX_HEIGHT_LOGICAL.min(cap).max(PLANT_BOX_H);
    PLANT_BOX_H + (top - PLANT_BOX_H) * p / f32::from(GIANT_STAGES_MAX)
}

/// Half the width in logical px a plant of drawn `height` may spread over (pot and butterfly margin excluded).
pub fn giant_half_width_logical(height: f32) -> f32 {
    PLANT_BOX_W * 0.5 + (height - PLANT_BOX_H).max(0.0) * GIANT_SPREAD_PER_HEIGHT
}

/// Share of the work area height a giant plant may reach at most.
pub const GIANT_WORK_AREA_SHARE: f32 = 0.8;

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
    /// The giant stage reached by this cup, if it moved up.
    pub giant_stage: Option<u8>,
}

impl GardenState {
    /// Spreads `kind` on the current plant (replaces a working one); giant steps apply at once. False when the plant cannot take it (a giant fertilizer before the fruit stage or at the top stage).
    pub fn fertilize(&mut self, kind: FertilizerKind) -> bool {
        let effect = kind.effect();
        if effect.giant_steps > 0 {
            if !self.ready_to_harvest() || self.giant >= GIANT_STAGES_MAX {
                return false;
            }
            self.giant = self.giant.saturating_add(effect.giant_steps).min(GIANT_STAGES_MAX);
            self.giant_cups = 0;
            self.record_best_giant();
        }
        if effect.cups > 0 || effect.golden_bonus > 0.0 || effect.rainbow_bonus > 0.0 {
            self.fertilizer = Some(ActiveFertilizer { kind, cups_left: effect.cups });
        }
        true
    }

    /// Giant progress for drawing: `giant` plus the fraction of the next stage, 0.0..=`GIANT_STAGES_MAX`.
    pub fn giant_position(&self) -> f32 {
        if self.giant >= GIANT_STAGES_MAX {
            return f32::from(GIANT_STAGES_MAX);
        }
        f32::from(self.giant) + (self.giant_cups as f32 / GIANT_CUPS_PER_STAGE as f32).min(0.999)
    }

    fn record_best_giant(&mut self) {
        let (plant, giant) = (self.plant, self.giant);
        match self.best_giant.iter_mut().find(|(p, _)| *p == plant) {
            Some(best) => best.1 = best.1.max(giant),
            None if giant > 0 => self.best_giant.push((plant, giant)),
            None => {}
        }
    }

    /// One cup = one watering: growth +1 (plus a working fertilizer's extra), freshness += `FRESHNESS_PER_CUP`. Past the fruit stage the cups feed the giant stages instead.
    pub fn water(&mut self) -> WaterOutcome {
        let before = self.stage();
        let step = 1 + match self.fertilizer.as_mut() {
            Some(active) if active.cups_left > 0 => {
                active.cups_left -= 1;
                active.kind.effect().extra_growth_per_cup
            }
            _ => 0,
        };
        let total = self.growth.saturating_add(step);
        self.growth = total.min(FRUIT_GROWTH);
        let mut giant_stage = None;
        if self.growth >= FRUIT_GROWTH && self.giant < GIANT_STAGES_MAX {
            self.giant_cups = self.giant_cups.saturating_add(total - self.growth);
            let from = self.giant;
            while self.giant_cups >= GIANT_CUPS_PER_STAGE && self.giant < GIANT_STAGES_MAX {
                self.giant_cups -= GIANT_CUPS_PER_STAGE;
                self.giant += 1;
            }
            if self.giant >= GIANT_STAGES_MAX {
                self.giant_cups = 0;
            }
            if self.giant > from {
                self.record_best_giant();
                giant_stage = Some(self.giant);
            }
        }
        let fresher = clamp_freshness(self.freshness) + FRESHNESS_PER_CUP;
        self.freshness = if fresher >= 1.0 - FRESH_EPSILON { 1.0 } else { fresher };
        WaterOutcome { stage_changed: self.stage() != before, ready_to_harvest: self.ready_to_harvest(), giant_stage }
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

    /// The plain form: counts the fruit and sows a different plant unlocked at `level`, never a secret or the Tết-only one; returns the new kind.
    /// Kinds never harvested yet are preferred, so a newly unlocked plant comes up next.
    pub fn harvest(&mut self, level: u8, rng: &mut fastrand::Rng) -> PlantKind {
        self.harvest_with(HarvestCtx { level, tet: false }, rng, false).next
    }

    /// The full harvest of 0.2.0: counts the fruit (golden when the plant's `rare` was `Golden`), then sows the next plant from the pool allowed
    /// by `ctx` (level, Tết-only peach blossom in Tết week), sometimes a secret plant whose rule holds (`SECRET_PLANT_CHANCE`, a not-yet-found one
    /// first), rolls its `seed` and `rare` (`GOLDEN_FRUIT_CHANCE`, `RAINBOW_BLOOM_CHANCE`) and records a found secret in `secrets`.
    pub fn harvest_in(&mut self, ctx: HarvestCtx, rng: &mut fastrand::Rng) -> Harvest {
        self.harvest_with(ctx, rng, true)
    }

    /// Adds `n` fruits of `plant` to the basket without touching the plant in the pot (a shared tree's harvest).
    pub fn add_to_basket(&mut self, plant: PlantKind, n: u32) {
        match self.basket.iter_mut().find(|entry| entry.plant == plant) {
            Some(entry) => entry.count = entry.count.saturating_add(n),
            None => self.basket.push(BasketEntry { plant, count: n, golden: 0 }),
        }
    }

    fn harvest_with(&mut self, ctx: HarvestCtx, rng: &mut fastrand::Rng, secrets: bool) -> Harvest {
        let picked = self.plant;
        let golden = self.rare == RareVariant::Golden;
        let picked_giant = self.giant;
        let fruits = 1 + u32::from(picked_giant);
        let golden_fruits = if golden { fruits } else { 0 };
        match self.basket.iter_mut().find(|entry| entry.plant == picked) {
            Some(entry) => {
                entry.count = entry.count.saturating_add(fruits);
                entry.golden = entry.golden.saturating_add(golden_fruits);
            }
            None => self.basket.push(BasketEntry { plant: picked, count: fruits, golden: golden_fruits }),
        }
        self.record_best_giant();
        let (golden_bonus, rainbow_bonus) = self.fertilizer.take().map_or((0.0, 0.0), |f| {
            let effect = f.kind.effect();
            (effect.golden_bonus, effect.rainbow_bonus)
        });
        self.giant = 0;
        self.giant_cups = 0;
        self.cycles = self.cycles.saturating_add(1);
        let others: Vec<PlantKind> =
            PlantKind::ALL.into_iter().filter(|p| !p.is_secret() && (!p.tet_only() || ctx.tet) && p.min_level() <= ctx.level && *p != picked).collect();
        let unharvested: Vec<PlantKind> = others.iter().copied().filter(|p| self.collected(*p) == 0).collect();
        let pool = if unharvested.is_empty() { others } else { unharvested };
        // Only an invalid level 0 leaves the pool empty: fall back to the other level-1 plant.
        let fallback = if picked == PlantKind::Watermelon { PlantKind::Orange } else { PlantKind::Watermelon };
        let mut next = rng.choice(pool).unwrap_or(fallback);
        let chosen = self.chosen_seed.take().filter(|p| !p.is_secret() && (!p.tet_only() || ctx.tet));
        if let Some(seed) = chosen {
            next = seed;
        } else if secrets {
            let ready: Vec<PlantKind> = PlantKind::SECRET.into_iter().filter(|p| *p != picked && self.secret_rule_holds(*p, ctx.level)).collect();
            let unfound: Vec<PlantKind> = ready.iter().copied().filter(|p| !self.secrets.contains(p)).collect();
            let candidates = if unfound.is_empty() { ready } else { unfound };
            if !candidates.is_empty() && rng.f32() < SECRET_PLANT_CHANCE {
                next = rng.choice(candidates).unwrap_or(next);
            }
        }
        let secret_found = next.is_secret() && !self.secrets.contains(&next);
        if secret_found {
            self.secrets.push(next);
        }
        self.plant = next;
        self.growth = 0;
        self.seed = rng.u32(1..);
        let golden_roll = rng.f32() < GOLDEN_FRUIT_CHANCE + golden_bonus;
        let rainbow_roll = rng.f32() < RAINBOW_BLOOM_CHANCE + rainbow_bonus;
        self.rare = if golden_roll {
            RareVariant::Golden
        } else if rainbow_roll {
            RareVariant::Rainbow
        } else {
            RareVariant::None
        };
        Harvest { picked, golden, next, secret_found, fruits, giant: picked_giant }
    }

    /// Whether the rule that gates a secret plant holds now: mushroom after 2 life cycles, four-leaf clover after 3 cycles at level 2+,
    /// crystal plant once ten different plants were harvested. Always false for a plant that is not secret.
    pub fn secret_rule_holds(&self, plant: PlantKind, level: u8) -> bool {
        match plant {
            PlantKind::Mushroom => self.cycles >= 2,
            PlantKind::FourLeafClover => self.cycles >= 3 && level >= 2,
            PlantKind::CrystalPlant => self.species_collected() >= 10,
            _ => false,
        }
    }

    /// The look of the current plant for drawing.
    pub fn look(&self) -> PlantLook {
        PlantLook { seed: self.seed, rare: self.rare }
    }

    /// Fruits of one species in the basket (the garden view's collection count).
    pub fn collected(&self, plant: PlantKind) -> u32 {
        self.basket.iter().find(|e| e.plant == plant).map_or(0, |e| e.count)
    }

    /// Distinct species harvested at least once.
    pub fn species_collected(&self) -> usize {
        self.basket.iter().filter(|e| e.count > 0).count()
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
        let unlocked = |level: u8| PlantKind::ALL.into_iter().filter(|p| !p.is_secret() && p.min_level() <= level).count();
        assert_eq!((unlocked(1), unlocked(2), unlocked(3), unlocked(4)), (4, 9, 14, 18));
        assert_eq!(PlantKind::ALL.len(), 21);
        assert!(PlantKind::ORIGINAL.iter().all(|p| !p.is_secret()) && PlantKind::SECRET.iter().all(|p| p.is_secret()));
        for (i, a) in PlantKind::ALL.into_iter().enumerate() {
            assert!(!a.name_vi().is_empty() && is_nfc(a.name_vi()), "{a:?}");
            for b in PlantKind::ALL.into_iter().skip(i + 1) {
                assert_ne!(a.name_vi(), b.name_vi());
            }
        }
    }

    #[test]
    fn stage_boundaries() {
        assert_eq!(STAGE_THRESHOLDS, [0, 3, 10, 22, 36, 50, 65], "about 65 cups from seed to fruit");
        for (i, &at) in STAGE_THRESHOLDS.iter().enumerate() {
            assert_eq!(stage_for(at), GardenStage::ALL[i], "{at}");
            if i > 0 {
                assert_eq!(stage_for(at - 1), GardenStage::ALL[i - 1], "{at} - 1");
            }
        }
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
        for (i, &at) in STAGE_THRESHOLDS.iter().enumerate() {
            assert_eq!(growth_position(at), i as f32, "{at}");
        }
        assert_eq!(growth_position(u32::MAX), 6.0);
        let narrowest = STAGE_THRESHOLDS.windows(2).map(|w| w[1] - w[0]).min().unwrap_or(1) as f32;
        let mut previous = growth_position(0);
        for cups in 1..=FRUIT_GROWTH + 10 {
            let p = growth_position(cups);
            assert!(p >= previous && p - previous <= 1.0 / narrowest + 1e-6, "jump at {cups}: {previous} -> {p}");
            assert_eq!(p.floor() as usize, stage_for(cups) as usize, "cups {cups}");
            previous = p;
        }
    }

    #[test]
    fn grows_with_cups_until_fruit() {
        let mut g = GardenState::default();
        let mut changes = Vec::new();
        for cup in 1..=FRUIT_GROWTH {
            let out = g.water();
            assert_eq!(out.ready_to_harvest, cup == FRUIT_GROWTH);
            if out.stage_changed {
                changes.push((cup, g.stage()));
            }
        }
        let expected: Vec<(u32, GardenStage)> = STAGE_THRESHOLDS.iter().copied().zip(GardenStage::ALL).skip(1).collect();
        assert_eq!(changes, expected);
        let out = g.water();
        assert_eq!(g.growth, FRUIT_GROWTH);
        assert_eq!(out, WaterOutcome { stage_changed: false, ready_to_harvest: true, giant_stage: None });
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
        let mut g = GardenState { growth: 25, ..GardenState::default() };
        let mut day = d(2027, 1, 4);
        for _ in 0..400 {
            let previous = day;
            day = day.add_days(1);
            g.new_day(day, Some(record(previous, 0, 8)));
            assert!(g.freshness_level() >= DROOP_FRESHNESS);
            assert_eq!(g.growth, 25);
            assert_eq!(g.plant, PlantKind::Watermelon);
            assert_eq!(g.stage(), GardenStage::Grown);
        }
        g.water();
        assert_eq!(g.growth, 26);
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
        let next = g.harvest(1, &mut rng);
        assert_ne!(next, PlantKind::Watermelon);
        assert!(next.min_level() == 1 && !next.is_secret());
        assert_eq!((g.plant, g.growth, g.cycles, g.fruits_total()), (next, 0, 1, 1));
        assert_eq!(g.stage(), GardenStage::Seed);
        assert_eq!(g.basket, vec![BasketEntry { plant: PlantKind::Watermelon, count: 1, golden: 0 }]);
        assert_eq!((g.collected(PlantKind::Watermelon), g.collected(next), g.species_collected()), (1, 0, 1));
    }

    #[test]
    fn harvest_never_repeats_and_every_unlocked_kind_grows_once_before_any_repeats() {
        for seed in 0..200 {
            let mut rng = fastrand::Rng::with_seed(seed);
            let mut g = GardenState::default();
            let mut seen = Vec::new();
            for _ in 0..17 {
                let before = g.plant;
                let next = g.harvest(4, &mut rng);
                assert_ne!(next, before);
                assert!(!next.is_secret() && !next.tet_only());
                seen.push(before);
            }
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), 17, "every kind of the pool grows once before any repeats (seed {seed})");
        }
    }

    #[test]
    fn a_new_plant_gets_its_own_seed_and_no_rare_look() {
        let mut rng = fastrand::Rng::with_seed(5);
        let mut g = GardenState { growth: 190, rare: RareVariant::Golden, ..GardenState::default() };
        g.harvest(1, &mut rng);
        assert_ne!(g.seed, 0);
        assert_eq!(g.look(), PlantLook { seed: g.seed, rare: RareVariant::None });
    }

    #[test]
    fn old_garden_state_loads_without_the_new_fields() {
        let old = "plant = \"orange\"\ngrowth = 12\nfreshness = 0.8\ncycles = 1\n[[basket]]\nplant = \"watermelon\"\ncount = 2\n";
        let g: GardenState = toml::from_str(old).expect("0.1.0 garden parses");
        assert_eq!((g.plant, g.growth, g.seed, g.rare, g.secrets.len()), (PlantKind::Orange, 12, 0, RareVariant::None, 0));
        assert_eq!(g.basket, vec![BasketEntry { plant: PlantKind::Watermelon, count: 2, golden: 0 }]);
    }

    #[test]
    fn harvest_at_invalid_level_still_sows_a_level_one_plant() {
        let mut rng = fastrand::Rng::with_seed(3);
        let mut g = GardenState { plant: PlantKind::Cactus, ..GardenState::default() };
        let next = g.harvest(0, &mut rng);
        assert_eq!(next.min_level(), 1);
        assert_ne!(next, PlantKind::Cactus);
    }

    fn ripe(plant: PlantKind) -> GardenState {
        GardenState { plant, growth: 190, ..GardenState::default() }
    }

    #[test]
    fn the_harvest_pool_has_no_secrets_and_the_peach_blossom_only_in_tet() {
        let (mut peach_in_tet, mut peach_outside) = (0, 0);
        for seed in 0..400 {
            let mut g = ripe(PlantKind::Watermelon);
            let next = g.harvest_in(HarvestCtx { level: 4, tet: false }, &mut fastrand::Rng::with_seed(seed)).next;
            assert!(!next.is_secret(), "no rule holds on the first cycle");
            peach_outside += usize::from(next.tet_only());
            let mut g = ripe(PlantKind::Watermelon);
            let next = g.harvest_in(HarvestCtx { level: 4, tet: true }, &mut fastrand::Rng::with_seed(seed)).next;
            peach_in_tet += usize::from(next.tet_only());
            assert!(next.min_level() <= 4);
        }
        assert_eq!(peach_outside, 0);
        assert!(peach_in_tet > 0, "the peach blossom joins the pool in Tết week");
        let mut low = ripe(PlantKind::Watermelon);
        assert!(low.harvest_in(HarvestCtx { level: 1, tet: true }, &mut fastrand::Rng::with_seed(1)).next.min_level() <= 1);
    }

    #[test]
    fn each_secret_plant_waits_for_its_rule() {
        let mut g = GardenState::default();
        for p in PlantKind::SECRET {
            assert!(!g.secret_rule_holds(p, 4));
        }
        assert!(!g.secret_rule_holds(PlantKind::Cactus, 4));
        g.cycles = 2;
        assert!(g.secret_rule_holds(PlantKind::Mushroom, 1));
        assert!(!g.secret_rule_holds(PlantKind::FourLeafClover, 4));
        g.cycles = 3;
        assert!(g.secret_rule_holds(PlantKind::FourLeafClover, 2) && !g.secret_rule_holds(PlantKind::FourLeafClover, 1));
        g.basket = PlantKind::ALL.into_iter().take(9).map(|plant| BasketEntry { plant, count: 1, golden: 0 }).collect();
        assert!(!g.secret_rule_holds(PlantKind::CrystalPlant, 4));
        g.basket.push(BasketEntry { plant: PlantKind::ALL[9], count: 1, golden: 0 });
        assert!(g.secret_rule_holds(PlantKind::CrystalPlant, 4));
    }

    #[test]
    fn a_ready_secret_is_rolled_near_its_chance_and_recorded_once() {
        let (mut found, mut sown) = (0, 0);
        for seed in 0..800 {
            let mut g = GardenState { cycles: 2, ..ripe(PlantKind::Watermelon) };
            let out = g.harvest_in(HarvestCtx { level: 1, tet: false }, &mut fastrand::Rng::with_seed(seed));
            if out.next.is_secret() {
                sown += 1;
                assert!(out.secret_found && g.secrets == vec![out.next]);
                found += 1;
            } else {
                assert!(!out.secret_found && g.secrets.is_empty());
            }
        }
        assert!((60..=140).contains(&sown), "about 1 in 8 of 800: {sown}");
        assert_eq!(found, sown);
        let mut again = GardenState { cycles: 2, secrets: vec![PlantKind::Mushroom], ..ripe(PlantKind::Watermelon) };
        let mut rng = fastrand::Rng::with_seed(0);
        for _ in 0..200 {
            again.plant = PlantKind::Watermelon;
            let out = again.harvest_in(HarvestCtx { level: 1, tet: false }, &mut rng);
            assert!(!out.secret_found || out.next != PlantKind::Mushroom);
        }
        assert_eq!(again.secrets, vec![PlantKind::Mushroom]);
    }

    #[test]
    fn golden_fruits_are_counted_and_rare_near_one_in_forty() {
        let mut g = GardenState { rare: RareVariant::Golden, ..ripe(PlantKind::Orange) };
        let out = g.harvest_in(HarvestCtx { level: 2, tet: false }, &mut fastrand::Rng::with_seed(3));
        assert!(out.golden && out.picked == PlantKind::Orange);
        assert_eq!(g.basket, vec![BasketEntry { plant: PlantKind::Orange, count: 1, golden: 1 }]);
        let plain = ripe(PlantKind::Orange).harvest_in(HarvestCtx { level: 2, tet: false }, &mut fastrand::Rng::with_seed(3));
        assert!(!plain.golden);
        let (mut golden, mut rainbow) = (0, 0);
        for seed in 0..8000 {
            let mut g = ripe(PlantKind::Orange);
            g.harvest_in(HarvestCtx { level: 2, tet: false }, &mut fastrand::Rng::with_seed(seed));
            golden += usize::from(g.rare == RareVariant::Golden);
            rainbow += usize::from(g.rare == RareVariant::Rainbow);
        }
        assert!((150..=260).contains(&golden), "about 200 of 8000: {golden}");
        assert!((220..=420).contains(&rainbow), "about 320 of 8000: {rainbow}");
    }

    fn at_fruit() -> GardenState {
        GardenState { growth: FRUIT_GROWTH, ..GardenState::default() }
    }

    #[test]
    fn fertilizers_change_growth_as_documented() {
        let plain = |cups: u32| (0..cups).fold(GardenState::default(), |mut g, _| (g.water(), g).1).growth;
        assert_eq!(plain(10), 10);
        for (kind, per_cup, cups) in [(FertilizerKind::Basic, 2, 4), (FertilizerKind::Fast, 2, 10), (FertilizerKind::Super, 3, 12), (FertilizerKind::Everbloom, 2, 20)] {
            let mut g = GardenState::default();
            assert!(g.fertilize(kind));
            assert_eq!(g.fertilizer, Some(ActiveFertilizer { kind, cups_left: cups }));
            for _ in 0..cups {
                g.water();
            }
            assert_eq!(g.growth, per_cup * cups, "{kind:?}");
            g.water();
            assert_eq!(g.growth, per_cup * cups + 1, "{kind:?} stops after its cups");
        }
        let mut g = GardenState::default();
        g.fertilize(FertilizerKind::Fast);
        g.fertilize(FertilizerKind::Super);
        assert_eq!(g.fertilizer.map(|f| f.kind), Some(FertilizerKind::Super), "a new fertilizer replaces the working one");
    }

    #[test]
    fn chance_fertilizers_raise_the_odds_at_the_harvest_and_are_spent() {
        let roll = |kind: Option<FertilizerKind>| {
            let (mut golden, mut rainbow) = (0, 0);
            for seed in 0..4000 {
                let mut g = ripe(PlantKind::Orange);
                if let Some(kind) = kind {
                    g.fertilize(kind);
                }
                g.harvest_in(HarvestCtx { level: 2, tet: false }, &mut fastrand::Rng::with_seed(seed));
                assert_eq!(g.fertilizer, None);
                golden += usize::from(g.rare == RareVariant::Golden);
                rainbow += usize::from(g.rare == RareVariant::Rainbow);
            }
            (golden, rainbow)
        };
        let (base_golden, base_rainbow) = roll(None);
        let (golden, _) = roll(Some(FertilizerKind::GoldenChance));
        let (_, rainbow) = roll(Some(FertilizerKind::Rainbow));
        let (lucky_golden, lucky_rainbow) = roll(Some(FertilizerKind::Lucky));
        assert!(golden > base_golden * 5 && rainbow > base_rainbow * 3, "{golden} {rainbow}");
        assert!(lucky_golden > base_golden * 3 && lucky_rainbow > base_rainbow * 2, "{lucky_golden} {lucky_rainbow}");
    }

    #[test]
    fn giant_stages_advance_by_cups_and_stop_at_the_top() {
        let mut g = at_fruit();
        assert_eq!(g.giant_position(), 0.0);
        for cup in 1..=GIANT_CUPS_PER_STAGE * u32::from(GIANT_STAGES_MAX) + 20 {
            let out = g.water();
            let expected = (cup / GIANT_CUPS_PER_STAGE).min(u32::from(GIANT_STAGES_MAX)) as u8;
            assert_eq!(g.giant, expected, "cup {cup}");
            assert_eq!(out.giant_stage, (cup % GIANT_CUPS_PER_STAGE == 0 && cup <= 180).then_some(expected), "cup {cup}");
            assert!(g.giant_position() <= f32::from(GIANT_STAGES_MAX) && out.ready_to_harvest);
        }
        assert_eq!((g.giant_position(), g.giant_cups, g.growth), (6.0, 0, FRUIT_GROWTH));
        assert_eq!(g.best_giant, vec![(PlantKind::Watermelon, 6)]);
        let mut half = at_fruit();
        for _ in 0..GIANT_CUPS_PER_STAGE / 2 {
            half.water();
        }
        assert!((half.giant_position() - 0.5).abs() < 0.01);
    }

    #[test]
    fn fertilizer_cups_overflow_into_the_giant_stage() {
        let mut g = GardenState { growth: FRUIT_GROWTH - 1, ..GardenState::default() };
        g.fertilize(FertilizerKind::Super);
        g.water();
        assert_eq!((g.growth, g.giant_cups), (FRUIT_GROWTH, 2));
        let mut fast = at_fruit();
        fast.fertilize(FertilizerKind::Super);
        for _ in 0..12 {
            fast.water();
        }
        assert_eq!((fast.giant, fast.giant_cups), (1, 6), "12 cups of three make one stage of thirty and six over");
    }

    #[test]
    fn a_giant_fertilizer_needs_the_fruit_stage_and_skips_two_stages() {
        let mut young = GardenState { growth: FRUIT_GROWTH - 10, ..GardenState::default() };
        assert!(!young.fertilize(FertilizerKind::Giant) && young.giant == 0 && young.fertilizer.is_none());
        let mut g = at_fruit();
        g.fertilize(FertilizerKind::Fast);
        assert!(g.fertilize(FertilizerKind::Giant));
        assert_eq!((g.giant, g.fertilizer.map(|f| f.kind)), (2, Some(FertilizerKind::Fast)));
        assert!(g.fertilize(FertilizerKind::Giant) && g.fertilize(FertilizerKind::Giant) && g.giant == GIANT_STAGES_MAX);
        assert!(!g.fertilize(FertilizerKind::Giant));
        assert_eq!(g.best_giant, vec![(PlantKind::Watermelon, 6)]);
    }

    #[test]
    fn the_giant_height_never_passes_the_work_area_share_at_any_size() {
        for work in [300.0f32, 600.0, 900.0, 1080.0, 1440.0, 2160.0, 5000.0] {
            for scale in [0.8f32, 1.0, 1.6, 2.4, 4.0] {
                let mut last = PLANT_BOX_H;
                for step in 0..=24 {
                    let h = giant_height_logical(step as f32 * 0.25, work, scale);
                    assert!(h >= last - 1e-3 && h >= PLANT_BOX_H);
                    assert!(h * scale <= GIANT_WORK_AREA_SHARE * work + 1e-2 || h == PLANT_BOX_H, "work {work} scale {scale}: {h}");
                    last = h;
                }
            }
        }
        assert_eq!(giant_height_logical(0.0, 1080.0, 1.6), PLANT_BOX_H);
        assert_eq!(giant_height_logical(f32::NAN, 1080.0, 1.6), PLANT_BOX_H);
        assert!(giant_height_logical(6.0, 1080.0, 1.6) > 3.0 * PLANT_BOX_H);
        assert!(giant_half_width_logical(PLANT_BOX_H) == PLANT_BOX_W * 0.5 && giant_half_width_logical(600.0) > PLANT_BOX_W);
    }

    #[test]
    fn a_giant_never_droops_away_and_a_harvest_pays_one_plus_giant_fruits() {
        let mut g = GardenState { giant: 3, giant_cups: 10, ..at_fruit() };
        let mut day = d(2027, 1, 4);
        for _ in 0..30 {
            let previous = day;
            day = day.add_days(1);
            g.new_day(day, Some(record(previous, 0, 8)));
        }
        assert!(g.drooping() && g.giant == 3 && g.growth == FRUIT_GROWTH);
        g.water();
        assert_eq!(g.giant_cups, 11);
        g.rare = RareVariant::Golden;
        let out = g.harvest_in(HarvestCtx { level: 2, tet: false }, &mut fastrand::Rng::with_seed(1));
        assert_eq!((out.fruits, out.giant, out.golden), (4, 3, true));
        assert_eq!(g.basket, vec![BasketEntry { plant: PlantKind::Watermelon, count: 4, golden: 4 }]);
        assert_eq!((g.giant, g.giant_cups, g.growth, g.cycles), (0, 0, 0, 1));
        assert_eq!(g.best_giant, vec![(PlantKind::Watermelon, 3)]);
        let plain = ripe(PlantKind::Orange).harvest_in(HarvestCtx { level: 2, tet: false }, &mut fastrand::Rng::with_seed(1));
        assert_eq!((plain.fruits, plain.giant), (1, 0));
    }

    #[test]
    fn a_chosen_seed_is_sown_once_instead_of_the_random_plant() {
        let mut g = GardenState { chosen_seed: Some(PlantKind::Rose), cycles: 5, ..ripe(PlantKind::Orange) };
        let out = g.harvest_in(HarvestCtx { level: 1, tet: false }, &mut fastrand::Rng::with_seed(2));
        assert_eq!((out.next, g.plant, g.chosen_seed), (PlantKind::Rose, PlantKind::Rose, None));
        let mut secret = GardenState { chosen_seed: Some(PlantKind::Mushroom), ..ripe(PlantKind::Orange) };
        assert_ne!(secret.harvest_in(HarvestCtx { level: 1, tet: false }, &mut fastrand::Rng::with_seed(2)).next, PlantKind::Mushroom);
        assert_eq!(secret.chosen_seed, None);
    }

    #[test]
    fn a_giant_garden_survives_a_save_and_a_0_2_0_file_loads_unchanged() {
        let mut g = GardenState { plant: PlantKind::Mango, pot: PotId(7), chosen_seed: Some(PlantKind::Tomato), ..at_fruit() };
        g.fertilize(FertilizerKind::Lucky);
        g.fertilize(FertilizerKind::Giant);
        g.water();
        let text = toml::to_string(&g).expect("serializes");
        assert_eq!(toml::from_str::<GardenState>(&text).expect("parses back"), g);
        let old = "plant = \"apple\"\ngrowth = 190\nfreshness = 1.0\ncycles = 3\nseed = 9\nrare = \"golden\"\nsecrets = [\"mushroom\"]\n[[basket]]\nplant = \"watermelon\"\ncount = 2\ngolden = 1\n";
        let loaded: GardenState = toml::from_str(old).expect("0.2.0 garden parses");
        assert_eq!((loaded.plant, loaded.growth, loaded.seed, loaded.rare), (PlantKind::Apple, 190, 9, RareVariant::Golden));
        assert_eq!((loaded.giant, loaded.giant_cups, loaded.fertilizer, loaded.pot, loaded.chosen_seed, loaded.best_giant.len()), (0, 0, None, PotId(0), None, 0));
        assert_eq!(loaded.giant_position(), 0.0);
    }
}
