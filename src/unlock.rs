//! One closed vocabulary for "what the player has done" that gates stickers, wardrobe items, house decorations, performance tricks and story chapters
//! (docs/arch/architecture.md § Progress). Data files name a rule with `unlock = { level = 3 }`; code checks it with `Unlock::met`.
//! Pure: `UnlockFacts` is a small `Copy` snapshot of `Memory`, so a rule check never walks the memory itself.

use crate::achievement::Achievement;
use crate::character::CharacterId;
use crate::config::ScheduleConfig;
use crate::easter::EasterEgg;
use crate::garden::PlantKind;
use crate::memory::Memory;
use crate::relationship;
use crate::stickers::StickerSet;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unlock {
    /// Available from the start.
    Always,
    Level(u8),
    TotalCups(u64),
    /// The spoken streak (`Memory::current_streak`).
    Streak(u32),
    QuestsDone(u32),
    StickersFound(u32),
    StickerSetComplete(StickerSet),
    Achievement(Achievement),
    Egg(EasterEgg),
    EggsFound(u32),
    /// At least one fruit of this plant harvested.
    Harvest(PlantKind),
    HarvestTotal(u32),
    GamesPlayed(u32),
    GamesWon(u32),
    Pomodoros(u32),
    Performances(u32),
    FactsTold(u32),
    /// A story chapter told (any season).
    Chapter(u8),
    /// A side character met (`CastMemory::met`).
    Met(CharacterId),
    DaysKnown(u32),
}

/// Everything `Unlock::met` reads. Bit masks index the catalogs: `Achievement::ALL`, `EasterEgg::ALL`, `PlantKind::ALL`, `StickerSet::ALL`, `CharacterId::ALL`, story chapter ids (0..=31).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnlockFacts {
    pub level: u8,
    pub total_cups: u64,
    pub streak: u32,
    pub quests_done: u32,
    pub stickers_found: u32,
    pub sticker_sets_complete: u16,
    pub achievements: u64,
    pub eggs: u64,
    pub eggs_found: u32,
    pub plants_harvested: u32,
    pub harvest_total: u32,
    pub games_played: u32,
    pub games_won: u32,
    pub pomodoros: u32,
    pub performances: u32,
    pub facts_told: u32,
    pub chapters_told: u32,
    pub met: u16,
    pub days_known: u32,
}

impl UnlockFacts {
    /// Reads `Memory` as of `today`; the sticker and quest counts come from the 0.2.0 sub-structs.
    pub fn from_memory(memory: &Memory, cfg: &ScheduleConfig, today: crate::time::Date) -> UnlockFacts {
        let bit = |present: bool, index: usize| if present { 1u64 << index } else { 0 };
        let counters = &memory.collection.counters;
        let mut facts = UnlockFacts {
            level: relationship::level_for(memory.profile.affection),
            total_cups: memory.cups.total,
            streak: memory.current_streak(cfg),
            quests_done: counters.quests_done,
            stickers_found: memory.stickers.owned.len() as u32,
            eggs_found: memory.collection.eggs.len() as u32,
            harvest_total: memory.garden.basket.iter().map(|e| e.count).sum(),
            games_played: counters.games_played,
            games_won: counters.games_won,
            pomodoros: counters.pomodoros,
            performances: counters.performances,
            facts_told: counters.facts_told,
            days_known: memory.days_known(today).unwrap_or(0),
            ..UnlockFacts::default()
        };
        facts.sticker_sets_complete = StickerSet::ALL.iter().enumerate().fold(0, |m, (i, set)| m | (u16::from(memory.stickers.set_complete(*set)) << i));
        facts.achievements = Achievement::ALL.iter().enumerate().fold(0, |m, (i, a)| m | bit(memory.collection.achievements.contains(a), i));
        facts.eggs = EasterEgg::ALL.iter().enumerate().fold(0, |m, (i, e)| m | bit(memory.collection.eggs.contains(e), i));
        facts.plants_harvested = PlantKind::ALL.iter().enumerate().fold(0, |m, (i, p)| m | (u32::from(memory.garden.basket.iter().any(|e| e.plant == *p && e.count > 0)) << i));
        facts.chapters_told = memory.story.told.iter().filter(|c| **c < 32).fold(0, |m, c| m | (1u32 << c));
        facts.met = memory.cast.met.iter().fold(0, |m, who| m | (1u16 << who.index()));
        facts
    }
}

impl Unlock {
    pub fn met(self, f: &UnlockFacts) -> bool {
        let has = |mask: u64, index: Option<usize>| index.is_some_and(|i| mask & (1u64 << i) != 0);
        match self {
            Unlock::Always => true,
            Unlock::Level(n) => f.level >= n,
            Unlock::TotalCups(n) => f.total_cups >= n,
            Unlock::Streak(n) => f.streak >= n,
            Unlock::QuestsDone(n) => f.quests_done >= n,
            Unlock::StickersFound(n) => f.stickers_found >= n,
            Unlock::StickerSetComplete(set) => f.sticker_sets_complete & (1 << set.index()) != 0,
            Unlock::Achievement(a) => has(f.achievements, Achievement::ALL.iter().position(|x| *x == a)),
            Unlock::Egg(e) => has(f.eggs, EasterEgg::ALL.iter().position(|x| *x == e)),
            Unlock::EggsFound(n) => f.eggs_found >= n,
            Unlock::Harvest(p) => has(u64::from(f.plants_harvested), PlantKind::ALL.iter().position(|x| *x == p)),
            Unlock::HarvestTotal(n) => f.harvest_total >= n,
            Unlock::GamesPlayed(n) => f.games_played >= n,
            Unlock::GamesWon(n) => f.games_won >= n,
            Unlock::Pomodoros(n) => f.pomodoros >= n,
            Unlock::Performances(n) => f.performances >= n,
            Unlock::FactsTold(n) => f.facts_told >= n,
            Unlock::Chapter(c) => c < 32 && f.chapters_told & (1u32 << c) != 0,
            Unlock::Met(who) => f.met & (1u16 << who.index()) != 0,
            Unlock::DaysKnown(n) => f.days_known >= n,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_read_the_snapshot() {
        let f = UnlockFacts { level: 3, total_cups: 120, chapters_told: 0b101, met: 1 << CharacterId::MeoMuop.index(), ..UnlockFacts::default() };
        assert!(Unlock::Always.met(&f) && Unlock::Level(3).met(&f) && !Unlock::Level(4).met(&f));
        assert!(Unlock::TotalCups(100).met(&f) && Unlock::Chapter(2).met(&f) && !Unlock::Chapter(1).met(&f));
        assert!(Unlock::Met(CharacterId::MeoMuop).met(&f) && !Unlock::Met(CharacterId::HatMua).met(&f));
    }

    #[test]
    fn rules_parse_from_toml_inline_tables() {
        #[derive(Deserialize)]
        struct Row {
            unlock: Unlock,
        }
        let row: Row = toml::from_str("unlock = { level = 3 }").unwrap();
        assert_eq!(row.unlock, Unlock::Level(3));
        let row: Row = toml::from_str("unlock = \"always\"").unwrap();
        assert_eq!(row.unlock, Unlock::Always);
        let row: Row = toml::from_str("unlock = { achievement = \"streak_7\" }").unwrap();
        assert_eq!(row.unlock, Unlock::Achievement(Achievement::Streak7));
    }
}
