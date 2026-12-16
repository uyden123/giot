//! "Cửa hàng Giọt" (docs/arch/architecture.md § Rewards economy): permanent basics plus a daily rotating stock, bought with dew.
//! The catalog is `assets/shop.toml`; some items are never sold (`Stock::RewardOnly`: quests, eggs, achievements, story). Pure: stock for a day is a function of the date, so nothing about it is stored.

use crate::character::accessory::AccessoryKind;
use crate::economy::{grant, has, ItemRef, Wallet};
use crate::garden::{FertilizerKind, PlantKind};
use crate::house::DecorId;
use crate::pots::PotId;
use crate::skins::SkinId;
use crate::stickers::StickerSet;
use crate::tuning::HOUSE_DECOR_MIN;
use std::collections::HashSet;
use crate::memory::Memory;
use crate::time::Date;
use crate::unlock::{Unlock, UnlockFacts};
use serde::Deserialize;

pub const EMBEDDED_SHOP: &str = include_str!("../assets/shop.toml");

/// Items offered per day from the rotating pool.
pub const DAILY_SLOTS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stock {
    /// Always for sale.
    Basic,
    /// Part of the daily rotation.
    Daily,
    /// Never sold; the item is listed so the panel can say how to get it (`how`).
    RewardOnly,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopEntry {
    pub item: ItemRef,
    /// Dew; 0 for `RewardOnly`.
    #[serde(default)]
    pub price: u32,
    pub stock: Stock,
    /// Hidden from the shop until the rule holds.
    #[serde(default)]
    pub unlock: Option<Unlock>,
    /// One line, <= 40 chars: what it is or (reward-only) how to get it.
    pub how: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopFile {
    #[serde(default, rename = "entry")]
    pub entries: Vec<ShopEntry>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shop {
    pub entries: Vec<ShopEntry>,
}

/// Why a purchase did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuyError {
    NotForSale,
    NotInStockToday,
    AlreadyOwned,
    TooExpensive,
    Locked,
}

impl Shop {
    pub fn parse(text: &str) -> Result<Shop, String> {
        toml::from_str::<ShopFile>(text).map(|f| Shop { entries: f.entries }).map_err(|e| e.to_string())
    }

    pub fn embedded() -> Result<Shop, String> {
        Shop::parse(EMBEDDED_SHOP)
    }

    /// Structural errors: a price on every sold entry and none on reward-only, `how` length, no duplicate items, every skin / accessory / pot / fertilizer / decoration listed once, a seed for every ordinary plant and a pack for every sticker set (the shop is the single map of how each item is obtained).
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        let mut seen: HashSet<ItemRef> = HashSet::new();
        for e in &self.entries {
            let how = e.how.chars().count();
            if how == 0 || how > 40 {
                errs.push(format!("{:?}: how is empty or longer than 40 chars", e.item));
            }
            match e.stock {
                Stock::RewardOnly if e.price != 0 => errs.push(format!("{:?}: a reward-only item has no price", e.item)),
                Stock::Basic | Stock::Daily if e.price == 0 => errs.push(format!("{:?}: a sold item needs a price", e.item)),
                _ => {}
            }
            if !seen.insert(e.item) {
                errs.push(format!("{:?}: listed twice", e.item));
            }
            if matches!(e.item, ItemRef::Pot(pot) if !pot.is_valid()) {
                errs.push(format!("{:?}: no such pot", e.item));
            }
        }
        let missing = |item: ItemRef, errs: &mut Vec<String>| {
            if !seen.contains(&item) {
                errs.push(format!("{item:?}: not listed"));
            }
        };
        SkinId::ALL.iter().for_each(|s| missing(ItemRef::Skin(*s), &mut errs));
        AccessoryKind::EVERY.iter().for_each(|a| missing(ItemRef::Accessory(*a), &mut errs));
        PotId::all().for_each(|p| missing(ItemRef::Pot(p), &mut errs));
        FertilizerKind::ALL.iter().for_each(|f| missing(ItemRef::Fertilizer(*f), &mut errs));
        StickerSet::ALL.iter().for_each(|s| missing(ItemRef::StickerPack(*s), &mut errs));
        PlantKind::ALL.iter().filter(|p| !p.is_secret() && !p.tet_only()).for_each(|p| missing(ItemRef::Seed(*p), &mut errs));
        (0..HOUSE_DECOR_MIN as u8).for_each(|n| missing(ItemRef::Decor(DecorId(n)), &mut errs));
        errs
    }

    /// The entries on sale on `day`: every `Basic` entry whose rule holds, plus `DAILY_SLOTS` of the `Daily` pool taken in a date-seeded shuffled order, skipping locked entries and non-consumables already owned (one bought today stays on the shelf).
    pub fn stock_for(&self, day: Date, facts: &UnlockFacts, memory: &Memory) -> Vec<&ShopEntry> {
        let open = |e: &ShopEntry| e.unlock.is_none_or(|rule| rule.met(facts));
        let owned_for_good = |e: &ShopEntry| !e.item.is_consumable() && has(memory, e.item) && !bought_today(memory, day, e.item);
        let mut stock: Vec<&ShopEntry> = self.entries.iter().filter(|e| e.stock == Stock::Basic && open(e) && !owned_for_good(e)).collect();
        let mut pool: Vec<&ShopEntry> = self.entries.iter().filter(|e| e.stock == Stock::Daily).collect();
        fastrand::Rng::with_seed(day_seed(day)).shuffle(&mut pool);
        stock.extend(pool.into_iter().filter(|e| open(e) && !owned_for_good(e)).take(DAILY_SLOTS));
        stock
    }

    /// Reward-only entries with a rule that now holds and that `memory` does not own yet; the caller grants them with `economy::grant`.
    pub fn due_rewards(&self, facts: &UnlockFacts, memory: &Memory) -> Vec<ItemRef> {
        self.entries.iter().filter(|e| e.stock == Stock::RewardOnly && e.unlock.is_some_and(|rule| rule.met(facts)) && !has(memory, e.item)).map(|e| e.item).collect()
    }

    /// Buys one `item` on `day`: checks stock, ownership, rule and balance, then grants and spends; nothing changes on an error. A daily-stock item can be bought once that day.
    pub fn buy(&self, memory: &mut Memory, facts: &UnlockFacts, day: Date, item: ItemRef) -> Result<(), BuyError> {
        let entry = self.entries.iter().find(|e| e.item == item).filter(|e| e.stock != Stock::RewardOnly).ok_or(BuyError::NotForSale)?;
        if entry.stock == Stock::Daily {
            if bought_today(memory, day, item) {
                return Err(if item.is_consumable() { BuyError::NotInStockToday } else { BuyError::AlreadyOwned });
            }
            if !self.stock_for(day, facts, memory).iter().any(|e| e.item == item) {
                return Err(BuyError::NotInStockToday);
            }
        }
        if !item.is_consumable() && has(memory, item) {
            return Err(BuyError::AlreadyOwned);
        }
        if entry.unlock.is_some_and(|rule| !rule.met(facts)) {
            return Err(BuyError::Locked);
        }
        if memory.wallet.dew < entry.price {
            return Err(BuyError::TooExpensive);
        }
        if !grant(memory, item) {
            return Err(BuyError::AlreadyOwned);
        }
        memory.wallet.spend(entry.price);
        if entry.stock == Stock::Daily {
            let inv = &mut memory.inventory;
            if inv.bought_date != Some(day) {
                inv.bought_date = Some(day);
                inv.bought_today.clear();
            }
            inv.bought_today.push(item);
        }
        Ok(())
    }
}

fn bought_today(memory: &Memory, day: Date, item: ItemRef) -> bool {
    memory.inventory.bought_date == Some(day) && memory.inventory.bought_today.contains(&item)
}

fn day_seed(day: Date) -> u64 {
    (day.to_days() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x61C8_8647
}

/// Whole-day countdown for the panel: hours left until the stock rotates is not needed; the stock changes at local midnight.
pub fn wallet_line(wallet: &Wallet) -> String {
    format!("{} giọt sương", wallet.dew)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::accessory::AccessoryKind;
    use crate::skins::SkinId;
    use crate::wardrobe;

    fn day() -> Date {
        Date::new(2026, 5, 4).unwrap()
    }

    fn facts() -> UnlockFacts {
        UnlockFacts { level: 1, ..UnlockFacts::default() }
    }

    #[test]
    fn the_embedded_shop_is_valid_and_agrees_with_the_wardrobe() {
        let shop = Shop::embedded().unwrap();
        let errs = shop.validate();
        assert!(errs.is_empty(), "{}", errs.join("\n"));
        for kind in AccessoryKind::NEW3 {
            if let Some(rule) = wardrobe::unlock_rule(kind) {
                let e = shop.entries.iter().find(|e| e.item == ItemRef::Accessory(kind)).unwrap();
                assert_eq!((e.stock, e.unlock), (Stock::RewardOnly, Some(rule)), "{kind:?}");
            }
        }
    }

    #[test]
    fn stock_is_a_pure_function_of_the_date_with_six_daily_items() {
        let shop = Shop::embedded().unwrap();
        let m = Memory::default();
        let today = shop.stock_for(day(), &facts(), &m);
        assert_eq!(today, shop.stock_for(day(), &facts(), &m));
        assert_eq!(today.iter().filter(|e| e.stock == Stock::Daily).count(), DAILY_SLOTS);
        assert!(today.iter().all(|e| e.stock != Stock::RewardOnly));
        let others = (1..8).filter(|n| shop.stock_for(day().add_days(*n), &facts(), &m) != today).count();
        assert!(others >= 6);
    }

    #[test]
    fn a_purchase_pays_once_and_every_error_leaves_memory_alone() {
        let shop = Shop::embedded().unwrap();
        let pot = ItemRef::Pot(crate::pots::PotId(1));
        let mut m = Memory::default();
        let snapshot = m.clone();
        assert_eq!(shop.buy(&mut m, &facts(), day(), pot), Err(BuyError::TooExpensive));
        assert_eq!(shop.buy(&mut m, &facts(), day(), ItemRef::Accessory(AccessoryKind::Medal)), Err(BuyError::NotForSale));
        assert_eq!(shop.buy(&mut m, &facts(), day(), ItemRef::Skin(SkinId::Classic)), Err(BuyError::NotForSale));
        m.wallet.dew = 10_000;
        let funded = m.clone();
        let seed_l2 = ItemRef::Seed(crate::garden::PlantKind::Rose);
        assert_eq!(shop.buy(&mut m, &facts(), day(), seed_l2), Err(BuyError::Locked));
        let stocked = shop.stock_for(day(), &facts(), &m);
        let off_shelf = shop.entries.iter().find(|e| e.stock == Stock::Daily && !stocked.iter().any(|s| s.item == e.item)).unwrap().item;
        assert_eq!(shop.buy(&mut m, &facts(), day(), off_shelf), Err(BuyError::NotInStockToday));
        assert_eq!(m, funded);
        assert_eq!(snapshot.wallet.dew, 0);
        assert_eq!(shop.buy(&mut m, &facts(), day(), pot), Ok(()));
        assert!(has(&m, pot) && m.wallet.dew == 10_000 - 45);
        let bought = m.clone();
        assert_eq!(shop.buy(&mut m, &facts(), day(), pot), Err(BuyError::AlreadyOwned));
        assert_eq!(m, bought);
    }

    #[test]
    fn a_daily_item_is_bought_once_that_day() {
        let shop = Shop::embedded().unwrap();
        let mut m = Memory::default();
        m.wallet.dew = 10_000;
        let daily = shop.stock_for(day(), &facts(), &m).into_iter().find(|e| e.stock == Stock::Daily && e.item.is_consumable()).map(|e| e.item);
        let Some(item) = daily else { return };
        assert_eq!(shop.buy(&mut m, &facts(), day(), item), Ok(()));
        let after = m.clone();
        assert_eq!(shop.buy(&mut m, &facts(), day(), item), Err(BuyError::NotInStockToday));
        assert_eq!(m, after);
    }
}
