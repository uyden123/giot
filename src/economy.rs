//! Rewards economy (docs/arch/architecture.md § Rewards economy): the currency "giọt sương", the inventory, and the one place that grants or checks an item.
//! Earn amounts are a table (`earn_amount`) balanced so a regular user (8 cups a work day, three quests) can buy something every few days; a daily soft cap (`DEW_DAILY_CAP`) stops grinding.
//! Pure: every function takes the pieces of `Memory` it changes; the world calls them and emits `SaveMemory`.

use crate::character::accessory::AccessoryKind;
use crate::garden::{FertilizerKind, PlantKind};
use crate::house::DecorId;
use crate::memory::Memory;
use crate::pots::PotId;
use crate::skins::SkinId;
use crate::stickers::{StickerId, StickerSet};
use crate::tuning::STICKERS_PER_SET;
use crate::time::Date;
use serde::{Deserialize, Serialize};

/// A thing that can be owned, bought, won or equipped. The wire form is the externally-tagged enum (`{ skin = "ocean" }`), shared by memory.toml, shop.toml and the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemRef {
    Skin(SkinId),
    Accessory(AccessoryKind),
    Pot(PotId),
    /// A seed packet: planted next instead of a random plant.
    Seed(PlantKind),
    Fertilizer(FertilizerKind),
    Decor(DecorId),
    /// A pack of stickers from one set (opens into `STICKERS_PER_PACK` unowned stickers of that set).
    StickerPack(StickerSet),
}

impl ItemRef {
    /// Seeds, fertilizers and packs are used up; the rest are owned for good.
    pub fn is_consumable(self) -> bool {
        matches!(self, ItemRef::Seed(_) | ItemRef::Fertilizer(_) | ItemRef::StickerPack(_))
    }
}

pub const STICKERS_PER_PACK: usize = 3;

/// Why dew was earned; the amount is `earn_amount`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EarnSource {
    Cup,
    GoalDay,
    Quest,
    AllQuestsDay,
    WeeklyQuest,
    GamePlayed,
    GameWon,
    Harvest,
    GoldenHarvest,
    GiantStage,
    EggFound,
    Achievement,
    Pomodoro,
    FactLiked,
    Performance,
    Chapter,
    Sticker,
}

/// Dew for one event at relationship `level`; every value is small (1 to 40) so prices of 20 to 600 span days to weeks.
pub fn earn_amount(source: EarnSource, _level: u8) -> u32 {
    match source {
        EarnSource::Cup | EarnSource::GamePlayed | EarnSource::FactLiked | EarnSource::Sticker => 1,
        EarnSource::Performance => 2,
        EarnSource::GameWon | EarnSource::Pomodoro => 3,
        EarnSource::Quest => 4,
        EarnSource::GoalDay | EarnSource::AllQuestsDay => 6,
        EarnSource::Harvest => 20,
        EarnSource::EggFound => 10,
        EarnSource::GiantStage => 12,
        EarnSource::Achievement | EarnSource::Chapter => 15,
        EarnSource::WeeklyQuest => 20,
        EarnSource::GoldenHarvest => 40,
    }
}

/// Daily soft cap on earned dew; once reached, further earning that day pays half (rounded down).
pub const DEW_DAILY_CAP: u32 = 60;

/// `memory.toml [wallet]`. Writers: `earn`, `spend`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wallet {
    pub dew: u32,
    pub earned_total: u64,
    pub spent_total: u64,
    /// The day `earned_today` counts.
    pub date: Option<Date>,
    pub earned_today: u32,
}

impl Wallet {
    /// Adds `amount` (after the daily cap) and returns what was actually paid.
    pub fn earn(&mut self, today: Date, amount: u32) -> u32 {
        if self.date != Some(today) {
            self.date = Some(today);
            self.earned_today = 0;
        }
        let full_rate = amount.min(DEW_DAILY_CAP.saturating_sub(self.earned_today));
        let paid = full_rate + (amount - full_rate) / 2;
        self.earned_today = self.earned_today.saturating_add(paid);
        self.dew = self.dew.saturating_add(paid);
        self.earned_total = self.earned_total.saturating_add(u64::from(paid));
        paid
    }

    /// Takes `price`; false (and nothing changes) when the balance is short.
    pub fn spend(&mut self, price: u32) -> bool {
        if self.dew < price {
            return false;
        }
        self.dew -= price;
        self.spent_total = self.spent_total.saturating_add(u64::from(price));
        true
    }
}

/// `memory.toml [inventory]`: what is not already stored elsewhere. Decorations live in `house.unlocked`, accessories in `memory.accessories`, stickers in `stickers.owned`, the pot standing in the garden in `garden.pot`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Inventory {
    /// Skins owned (always contains `Classic`), and the one Giọt wears.
    pub skins: Vec<SkinId>,
    pub skin: SkinId,
    /// Pots owned (always contains pot 0).
    pub pots: Vec<PotId>,
    /// Consumables with counts.
    pub seeds: Vec<(PlantKind, u32)>,
    pub fertilizers: Vec<(FertilizerKind, u32)>,
    pub sticker_packs: Vec<(StickerSet, u32)>,
    /// Daily shop items already bought, for the day in `bought_date` (a rotating stock is single-purchase).
    pub bought_today: Vec<ItemRef>,
    pub bought_date: Option<Date>,
}

impl Default for Inventory {
    fn default() -> Self {
        Inventory {
            skins: vec![SkinId::Classic],
            skin: SkinId::Classic,
            pots: vec![PotId(0)],
            seeds: Vec::new(),
            fertilizers: Vec::new(),
            sticker_packs: Vec::new(),
            bought_today: Vec::new(),
            bought_date: None,
        }
    }
}

/// Owned and not consumable, or at least one in stock when consumable.
pub fn has(memory: &Memory, item: ItemRef) -> bool {
    count(memory, item) > 0
}

/// How many of a consumable are in stock (1 or 0 for the rest).
pub fn count(memory: &Memory, item: ItemRef) -> u32 {
    let inv = &memory.inventory;
    match item {
        ItemRef::Skin(skin) => u32::from(skin == SkinId::Classic || inv.skins.contains(&skin)),
        ItemRef::Accessory(kind) => u32::from(memory.accessories.contains(&kind)),
        ItemRef::Pot(pot) => u32::from(pot == PotId(0) || inv.pots.contains(&pot)),
        ItemRef::Decor(id) => u32::from(memory.house.unlocked.contains(&id.0)),
        ItemRef::Seed(plant) => stock(&inv.seeds, plant),
        ItemRef::Fertilizer(kind) => stock(&inv.fertilizers, kind),
        ItemRef::StickerPack(set) => stock(&inv.sticker_packs, set),
    }
}

fn stock<K: PartialEq>(rows: &[(K, u32)], key: K) -> u32 {
    rows.iter().find(|(k, _)| *k == key).map_or(0, |(_, n)| *n)
}

fn add_stock<K: PartialEq>(rows: &mut Vec<(K, u32)>, key: K) {
    match rows.iter_mut().find(|(k, _)| *k == key) {
        Some((_, n)) => *n = n.saturating_add(1),
        None => rows.push((key, 1)),
    }
}

/// True when one was in stock and is now used up.
fn take_stock<K: PartialEq>(rows: &mut Vec<(K, u32)>, key: K) -> bool {
    let Some(i) = rows.iter().position(|(k, n)| *k == key && *n > 0) else { return false };
    rows[i].1 -= 1;
    if rows[i].1 == 0 {
        rows.remove(i);
    }
    true
}

/// Puts one `item` into the right place (inventory, `accessories`, `house.unlocked`, ...). False when a non-consumable was already owned.
pub fn grant(memory: &mut Memory, item: ItemRef) -> bool {
    if !item.is_consumable() && has(memory, item) {
        return false;
    }
    let inv = &mut memory.inventory;
    match item {
        ItemRef::Skin(skin) => inv.skins.push(skin),
        ItemRef::Pot(pot) if pot.is_valid() => inv.pots.push(pot),
        ItemRef::Pot(_) => return false,
        ItemRef::Accessory(kind) => return memory.unlock_accessory(kind),
        ItemRef::Decor(id) => return memory.house.unlock(id),
        ItemRef::Seed(plant) => add_stock(&mut inv.seeds, plant),
        ItemRef::Fertilizer(kind) => add_stock(&mut inv.fertilizers, kind),
        ItemRef::StickerPack(set) => add_stock(&mut inv.sticker_packs, set),
    }
    true
}

/// Uses up one consumable (seed -> `garden.chosen_seed`, fertilizer -> `GardenState::fertilize`, pack -> pastes stickers). False when none in stock or it cannot be used now.
pub fn use_item(memory: &mut Memory, item: ItemRef, rng: &mut fastrand::Rng) -> UseOutcome {
    if !item.is_consumable() || count(memory, item) == 0 {
        return UseOutcome::NotOwned;
    }
    match item {
        ItemRef::Seed(plant) => {
            if memory.garden.chosen_seed.is_some() {
                return UseOutcome::CannotNow;
            }
            take_stock(&mut memory.inventory.seeds, plant);
            memory.garden.chosen_seed = Some(plant);
            UseOutcome::Used
        }
        ItemRef::Fertilizer(kind) => {
            if !memory.garden.fertilize(kind) {
                return UseOutcome::CannotNow;
            }
            take_stock(&mut memory.inventory.fertilizers, kind);
            UseOutcome::Used
        }
        ItemRef::StickerPack(set) => open_pack(memory, set, rng),
        _ => UseOutcome::NotOwned,
    }
}

fn open_pack(memory: &mut Memory, set: StickerSet, rng: &mut fastrand::Rng) -> UseOutcome {
    let first = (set.index() * STICKERS_PER_SET) as u8;
    let mut missing: Vec<u8> = (first..first + STICKERS_PER_SET as u8).filter(|id| !memory.stickers.owned.contains(id)).collect();
    if missing.is_empty() {
        return UseOutcome::CannotNow;
    }
    rng.shuffle(&mut missing);
    take_stock(&mut memory.inventory.sticker_packs, set);
    let pasted: Vec<StickerId> = missing.into_iter().take(STICKERS_PER_PACK).map(StickerId).filter(|id| memory.stickers.paste(*id)).collect();
    UseOutcome::Opened(pasted)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UseOutcome {
    NotOwned,
    /// The garden cannot take it now (a giant fertilizer before the fruit stage, a seed while one is chosen).
    CannotNow,
    Used,
    /// A sticker pack opened: the stickers pasted.
    Opened(Vec<StickerId>),
}

/// Equips an owned skin, pot (replaces the garden's pot) or accessory (through the wardrobe). False when not owned.
pub fn equip(memory: &mut Memory, item: ItemRef) -> bool {
    if !has(memory, item) {
        return false;
    }
    match item {
        ItemRef::Skin(skin) => memory.inventory.skin = skin,
        ItemRef::Pot(pot) => memory.garden.pot = pot,
        ItemRef::Accessory(kind) => return memory.wardrobe.wear(kind, &memory.accessories),
        _ => return false,
    }
    true
}

/// Vietnamese name of any item (catalogs for skins, pots, fertilizers, plants, accessories, stickers sets; decor from the house catalog).
pub fn item_name_vi(item: ItemRef, house: &crate::house::Catalog) -> String {
    match item {
        ItemRef::Skin(skin) => skin.name_vi().to_string(),
        ItemRef::Accessory(kind) => crate::wardrobe::name_vi(kind).to_string(),
        ItemRef::Pot(pot) => pot.name_vi().to_string(),
        ItemRef::Seed(plant) => format!("Hạt giống {}", plant.name_vi()),
        ItemRef::Fertilizer(kind) => kind.name_vi().to_string(),
        ItemRef::Decor(id) => house.get(id).map_or_else(|| format!("Đồ trang trí số {}", id.0 + 1), |def| def.name.clone()),
        ItemRef::StickerPack(set) => format!("Gói sticker {}", set.name_vi()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spending_needs_the_balance_and_consumables_are_known() {
        let mut w = Wallet { dew: 30, ..Wallet::default() };
        assert!(!w.spend(31) && w.dew == 30);
        assert!(w.spend(10) && w.dew == 20 && w.spent_total == 10);
        assert!(ItemRef::Seed(PlantKind::Orange).is_consumable() && !ItemRef::Skin(SkinId::Ocean).is_consumable());
        let inv = Inventory::default();
        assert_eq!((inv.skin, inv.pots.len()), (SkinId::Classic, 1));
    }

    use crate::character::accessory::AccessoryKind;
    use crate::house::DecorId;

    fn day() -> Date {
        Date::new(2026, 5, 4).unwrap()
    }

    #[test]
    fn earning_stops_at_full_rate_after_the_daily_cap() {
        let mut w = Wallet::default();
        assert_eq!(w.earn(day(), 58), 58);
        assert_eq!(w.earn(day(), 6), 2 + 2);
        assert_eq!(w.earn(day(), 9), 4);
        assert_eq!((w.dew, w.earned_today), (66, 66));
        assert_eq!(w.earn(day().add_days(1), 10), 10);
        assert_eq!((w.earned_today, w.earned_total), (10, 76));
        assert_eq!(earn_amount(EarnSource::WeeklyQuest, 1), 20);
    }

    #[test]
    fn grant_has_and_count_round_trip_for_every_kind() {
        let mut m = Memory::default();
        let owned_for_good = [ItemRef::Skin(SkinId::Ocean), ItemRef::Accessory(AccessoryKind::Beret), ItemRef::Pot(PotId(7))];
        for item in owned_for_good {
            assert!(!has(&m, item));
            assert!(grant(&mut m, item) && has(&m, item) && count(&m, item) == 1);
            assert!(!grant(&mut m, item));
        }
        let consumables = [ItemRef::Seed(PlantKind::Tomato), ItemRef::Fertilizer(FertilizerKind::Giant), ItemRef::StickerPack(StickerSet::Sea)];
        for item in consumables {
            assert!(grant(&mut m, item) && grant(&mut m, item));
            assert_eq!(count(&m, item), 2);
        }
        assert!(has(&m, ItemRef::Skin(SkinId::Classic)) && has(&m, ItemRef::Pot(PotId(0))));
        assert!(!grant(&mut m, ItemRef::Pot(PotId(99))));
        m.house.unlocked.push(4);
        assert!(has(&m, ItemRef::Decor(DecorId(4))) && !has(&m, ItemRef::Decor(DecorId(5))));
    }

    #[test]
    fn seeds_and_packs_are_used_up_and_a_fertilizer_needs_stock() {
        let mut m = Memory::default();
        let mut rng = fastrand::Rng::with_seed(5);
        assert_eq!(use_item(&mut m, ItemRef::Seed(PlantKind::Rose), &mut rng), UseOutcome::NotOwned);
        assert_eq!(use_item(&mut m, ItemRef::Fertilizer(FertilizerKind::Fast), &mut rng), UseOutcome::NotOwned);
        grant(&mut m, ItemRef::Seed(PlantKind::Rose));
        grant(&mut m, ItemRef::Seed(PlantKind::Lotus));
        assert_eq!(use_item(&mut m, ItemRef::Seed(PlantKind::Rose), &mut rng), UseOutcome::Used);
        assert_eq!((m.garden.chosen_seed, count(&m, ItemRef::Seed(PlantKind::Rose))), (Some(PlantKind::Rose), 0));
        assert_eq!(use_item(&mut m, ItemRef::Seed(PlantKind::Lotus), &mut rng), UseOutcome::CannotNow);
        assert_eq!(count(&m, ItemRef::Seed(PlantKind::Lotus)), 1);
        let pack = ItemRef::StickerPack(StickerSet::Games);
        grant(&mut m, pack);
        let UseOutcome::Opened(ids) = use_item(&mut m, pack, &mut rng) else { panic!("pack did not open") };
        assert_eq!(ids.len(), STICKERS_PER_PACK);
        assert!(ids.iter().all(|id| id.set() == StickerSet::Games && m.stickers.has(*id)));
        assert_eq!(count(&m, pack), 0);
    }

    #[test]
    fn equip_needs_ownership_and_changes_the_right_place() {
        let mut m = Memory::default();
        assert!(!equip(&mut m, ItemRef::Skin(SkinId::Neon)) && !equip(&mut m, ItemRef::Seed(PlantKind::Rose)));
        grant(&mut m, ItemRef::Skin(SkinId::Neon));
        grant(&mut m, ItemRef::Pot(PotId(3)));
        grant(&mut m, ItemRef::Accessory(AccessoryKind::Tiara));
        assert!(equip(&mut m, ItemRef::Skin(SkinId::Neon)) && equip(&mut m, ItemRef::Pot(PotId(3))) && equip(&mut m, ItemRef::Accessory(AccessoryKind::Tiara)));
        assert_eq!((m.inventory.skin, m.garden.pot, m.wardrobe.worn.clone(), m.wardrobe.auto), (SkinId::Neon, PotId(3), vec![AccessoryKind::Tiara], false));
        assert_eq!(item_name_vi(ItemRef::Seed(PlantKind::Tomato), &crate::house::Catalog::default()), "Hạt giống cà chua");
    }
}
