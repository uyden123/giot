//! Wardrobe ("Tủ đồ", docs/arch/architecture.md § Progress and § Rewards economy; 40 items, bought in the shop or earned): what Giọt owns, what she wears, saved outfits.
//! Owned = `memory.accessories` (the one list story rewards, anniversary gifts and achievements already write); this module adds the unlock table for the 0.2.0 items and the choice state.
//! `Wardrobe::auto` (default) keeps today's behavior: `seasonal::worn_on` picks the outfit. A manual choice sets `auto = false` and `worn` decides, day outfits included, until "Tự chọn theo mùa" turns `auto` back on.

use crate::character::accessory::{AccessoryKind, Slot};
use crate::stickers::StickerSet;
use crate::tuning::WARDROBE_OUTFITS_MAX;
use crate::unlock::{Unlock, UnlockFacts};
use serde::{Deserialize, Serialize};

/// How a wearable is earned when it is not sold: items that already had a source (story, gifts, achievements, single-day outfits) answer `None`, and so do items only the shop sells (`shop.toml` is the map). `Some` = reward-only items (sticker sets, quests, pomodoro, performances, facts).
pub fn unlock_rule(kind: AccessoryKind) -> Option<Unlock> {
    match kind {
        AccessoryKind::Sprout => Some(Unlock::HarvestTotal(1)),
        AccessoryKind::ChefHat => Some(Unlock::StickerSetComplete(StickerSet::Treats)),
        AccessoryKind::WizardHat => Some(Unlock::Performances(10)),
        AccessoryKind::Medal => Some(Unlock::Pomodoros(10)),
        AccessoryKind::Watch => Some(Unlock::Pomodoros(30)),
        AccessoryKind::Bell => Some(Unlock::QuestsDone(40)),
        AccessoryKind::HeartGlasses => Some(Unlock::FactsTold(50)),
        AccessoryKind::RoundGlasses => Some(Unlock::FactsTold(120)),
        AccessoryKind::Bracelet => Some(Unlock::StickerSetComplete(StickerSet::Water)),
        AccessoryKind::FriendshipBand => Some(Unlock::StickerSetComplete(StickerSet::Friends)),
        AccessoryKind::Tiara => Some(Unlock::StickerSetComplete(StickerSet::Party)),
        AccessoryKind::Pearls => Some(Unlock::StickerSetComplete(StickerSet::Sea)),
        AccessoryKind::Lei => Some(Unlock::StickerSetComplete(StickerSet::Garden)),
        _ => None,
    }
}

/// New wearables whose rule now holds and that `owned` lacks, in `AccessoryKind::NEW3` order. The caller unlocks them with `Memory::unlock_accessory`.
pub fn due_unlocks(facts: &UnlockFacts, owned: &[AccessoryKind]) -> Vec<AccessoryKind> {
    AccessoryKind::NEW3.into_iter().filter(|kind| !owned.contains(kind) && unlock_rule(*kind).is_some_and(|rule| rule.met(facts))).collect()
}

const SLOT_ORDER: [Slot; 4] = [Slot::Head, Slot::Face, Slot::Neck, Slot::Hand];

/// A saved outfit: at most one item per slot.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outfit {
    pub items: Vec<AccessoryKind>,
}

/// `memory.toml [wardrobe]`. Writers: the methods below.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wardrobe {
    /// The season and calendar pick the outfit (`seasonal::worn_on`).
    pub auto: bool,
    /// The manual choice, at most one per slot.
    pub worn: Vec<AccessoryKind>,
    /// At most `WARDROBE_OUTFITS_MAX`, in the order saved.
    pub outfits: Vec<Outfit>,
}

impl Default for Wardrobe {
    fn default() -> Self {
        Wardrobe { auto: true, worn: Vec::new(), outfits: Vec::new() }
    }
}

impl Wardrobe {
    /// Puts `kind` on (replacing the item in its slot) when `owned` has it; switches to manual. False when not owned.
    pub fn wear(&mut self, kind: AccessoryKind, owned: &[AccessoryKind]) -> bool {
        if !owned.contains(&kind) {
            return false;
        }
        self.auto = false;
        self.worn.retain(|worn| worn.slot() != kind.slot());
        self.worn.push(kind);
        true
    }

    /// Takes off whatever is in `slot`; switches to manual.
    pub fn take_off(&mut self, slot: Slot) {
        self.auto = false;
        self.worn.retain(|worn| worn.slot() != slot);
    }

    /// Back to the season's choice.
    pub fn set_auto(&mut self) {
        self.auto = true;
        self.worn.clear();
    }

    /// Saves the current manual items as a new outfit (the oldest goes when full); `false` when nothing is worn.
    pub fn save_outfit(&mut self) -> bool {
        if self.worn.is_empty() {
            return false;
        }
        let mut items = self.worn.clone();
        items.sort_by_key(|kind| SLOT_ORDER.iter().position(|slot| *slot == kind.slot()));
        let outfit = Outfit { items };
        if self.outfits.contains(&outfit) {
            return true;
        }
        if self.outfits.len() >= WARDROBE_OUTFITS_MAX {
            self.outfits.remove(0);
        }
        self.outfits.push(outfit);
        true
    }

    /// Wears outfit `index`, skipping items no longer owned.
    pub fn apply_outfit(&mut self, index: usize, owned: &[AccessoryKind]) -> bool {
        let Some(outfit) = self.outfits.get(index) else { return false };
        let items: Vec<AccessoryKind> = outfit.items.iter().copied().filter(|kind| owned.contains(kind)).collect();
        if items.is_empty() {
            return false;
        }
        self.auto = false;
        self.worn = items;
        true
    }

    pub fn delete_outfit(&mut self, index: usize) {
        if index < self.outfits.len() {
            self.outfits.remove(index);
        }
    }

    /// The accessories to draw: the manual choice, or `seasonal` when automatic.
    pub fn resolve(&self, seasonal: Vec<AccessoryKind>) -> Vec<AccessoryKind> {
        if self.auto {
            seasonal
        } else {
            self.worn.clone()
        }
    }
}

/// The tray's view of the wardrobe: every owned item grouped by slot with whether it is worn, plus outfit names ("Bộ 1" ..).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WardrobeMenu {
    pub auto: bool,
    pub slots: Vec<(Slot, Vec<(AccessoryKind, bool)>)>,
    pub outfits: usize,
    pub can_save: bool,
}

pub fn menu(wardrobe: &Wardrobe, owned: &[AccessoryKind], worn_now: &[AccessoryKind]) -> WardrobeMenu {
    let slots = SLOT_ORDER
        .iter()
        .filter_map(|slot| {
            let items: Vec<(AccessoryKind, bool)> = AccessoryKind::EVERY.iter().copied().filter(|kind| kind.slot() == *slot && owned.contains(kind)).map(|kind| (kind, worn_now.contains(&kind))).collect();
            (!items.is_empty()).then_some((*slot, items))
        })
        .collect();
    WardrobeMenu { auto: wardrobe.auto, slots, outfits: wardrobe.outfits.len(), can_save: !wardrobe.worn.is_empty() }
}

/// Vietnamese name of an item for the tray and the "tủ đồ có đồ mới" line.
pub fn name_vi(kind: AccessoryKind) -> &'static str {
    match kind {
        AccessoryKind::WaterStar => "Sao nước",
        AccessoryKind::Seashell => "Vỏ sò",
        AccessoryKind::Crown => "Vương miện",
        AccessoryKind::SantaHat => "Mũ ông già Noel",
        AccessoryKind::RedScarf => "Khăn đỏ",
        AccessoryKind::Sunglasses => "Kính râm",
        AccessoryKind::Bow => "Nơ",
        AccessoryKind::Flower => "Bông hoa",
        AccessoryKind::LeafHat => "Mũ lá",
        AccessoryKind::Rainbow => "Cầu vồng",
        AccessoryKind::PumpkinHat => "Mũ bí ngô",
        AccessoryKind::PartyHat => "Mũ sinh nhật",
        AccessoryKind::HeartBand => "Băng đô trái tim",
        AccessoryKind::BobaCup => "Ly trà sữa",
        AccessoryKind::Halo => "Vòng hào quang",
        AccessoryKind::Headphones => "Tai nghe",
        AccessoryKind::Cap => "Mũ lưỡi trai",
        AccessoryKind::FlowerCrown => "Vòng hoa",
        AccessoryKind::StrawHat => "Nón rơm",
        AccessoryKind::Beret => "Mũ nồi",
        AccessoryKind::WizardHat => "Mũ phù thủy",
        AccessoryKind::ChefHat => "Mũ đầu bếp",
        AccessoryKind::BunnyEars => "Tai thỏ",
        AccessoryKind::CatEars => "Tai mèo",
        AccessoryKind::Sprout => "Mầm cây",
        AccessoryKind::RoundGlasses => "Kính tròn",
        AccessoryKind::HeartGlasses => "Kính trái tim",
        AccessoryKind::Moustache => "Ria mép",
        AccessoryKind::BowTie => "Nơ cổ",
        AccessoryKind::Bell => "Chuông nhỏ",
        AccessoryKind::Medal => "Huy chương",
        AccessoryKind::Bracelet => "Vòng tay",
        AccessoryKind::Watch => "Đồng hồ",
        AccessoryKind::FriendshipBand => "Dây tình bạn",
        AccessoryKind::Tiara => "Vương miện nhỏ",
        AccessoryKind::PirateHat => "Mũ cướp biển",
        AccessoryKind::Beanie => "Mũ len",
        AccessoryKind::StarGlasses => "Kính ngôi sao",
        AccessoryKind::Pearls => "Chuỗi ngọc trai",
        AccessoryKind::Lei => "Vòng hoa cổ",
    }
}

pub fn slot_name_vi(slot: Slot) -> &'static str {
    match slot {
        Slot::Head => "Đầu",
        Slot::Face => "Mặt",
        Slot::Neck => "Cổ",
        Slot::Hand => "Tay",
    }
}

/// `WARDROBE_OUTFITS_MAX` is the cap `save_outfit` enforces.
pub const OUTFITS_MAX: usize = WARDROBE_OUTFITS_MAX;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_by_default_and_names_cover_every_item() {
        let w = Wardrobe::default();
        assert!(w.auto);
        assert_eq!(w.resolve(vec![AccessoryKind::Bow]), vec![AccessoryKind::Bow]);
        assert!(AccessoryKind::EVERY.iter().all(|k| !name_vi(*k).is_empty()));
    }
}
