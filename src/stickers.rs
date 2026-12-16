//! Sticker book (docs/arch/architecture.md § Progress): 80 code-drawn stickers in 10 themed sets of 8, pasted into a book view.
//! Definitions live in `assets/stickers.toml` (name, set, how it is earned); the art is `render::stickers`; the owned list is `memory.stickers`.
//! Ids are append-only: a sticker's id is its position in the file and never changes, so a saved book stays right when stickers are added later.

use crate::tuning::{STICKERS_PER_SET, STICKER_COUNT, STICKER_SETS};
use crate::unlock::{Unlock, UnlockFacts};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const EMBEDDED_STICKERS: &str = include_str!("../assets/stickers.toml");

/// The themed sets, in book order. Set `n` owns ids `n * 8 .. n * 8 + 8`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StickerSet {
    /// Cups, drops, rain.
    Water,
    Garden,
    /// Spring, summer, autumn, winter, Tết, Noel.
    Seasons,
    /// Trà Sữa, Cục Đá, Mây Mẹ and the 0.2.0 cast.
    Friends,
    Games,
    /// Snacks and drinks.
    Treats,
    Sky,
    Sea,
    Home,
    Party,
}

impl StickerSet {
    pub const ALL: [StickerSet; STICKER_SETS] = [
        StickerSet::Water,
        StickerSet::Garden,
        StickerSet::Seasons,
        StickerSet::Friends,
        StickerSet::Games,
        StickerSet::Treats,
        StickerSet::Sky,
        StickerSet::Sea,
        StickerSet::Home,
        StickerSet::Party,
    ];

    pub fn index(self) -> usize {
        StickerSet::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    pub fn name_vi(self) -> &'static str {
        match self {
            StickerSet::Water => "Nước",
            StickerSet::Garden => "Vườn",
            StickerSet::Seasons => "Bốn mùa",
            StickerSet::Friends => "Bạn bè",
            StickerSet::Games => "Trò chơi",
            StickerSet::Treats => "Đồ ngon",
            StickerSet::Sky => "Bầu trời",
            StickerSet::Sea => "Biển",
            StickerSet::Home => "Nhà cửa",
            StickerSet::Party => "Tiệc tùng",
        }
    }
}

/// A sticker's stable id: `0..STICKER_COUNT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StickerId(pub u8);

impl StickerId {
    pub fn set(self) -> StickerSet {
        StickerSet::ALL[usize::from(self.0) / STICKERS_PER_SET % STICKER_SETS]
    }

    /// Position inside its set, `0..STICKERS_PER_SET`; the art picks its motif from `(set, slot)`.
    pub fn slot(self) -> usize {
        usize::from(self.0) % STICKERS_PER_SET
    }

    pub fn is_valid(self) -> bool {
        usize::from(self.0) < STICKER_COUNT
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StickerDef {
    /// Must equal the entry's position in the file.
    pub id: u8,
    pub set: StickerSet,
    /// Shown under the sticker once found, <= 24 chars.
    pub name: String,
    /// Absent: pasted as a quest reward (drawn at random from the sticker's set). Present: pasted when the rule first holds.
    #[serde(default)]
    pub earn: Option<Unlock>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StickerFile {
    #[serde(default, rename = "sticker")]
    pub stickers: Vec<StickerDef>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stickers {
    pub defs: Vec<StickerDef>,
}

impl Stickers {
    pub fn parse(text: &str) -> Result<Stickers, String> {
        toml::from_str::<StickerFile>(text).map(|f| Stickers { defs: f.stickers }).map_err(|e| e.to_string())
    }

    pub fn embedded() -> Result<Stickers, String> {
        Stickers::parse(EMBEDDED_STICKERS)
    }

    pub fn get(&self, id: StickerId) -> Option<&StickerDef> {
        self.defs.get(usize::from(id.0))
    }

    /// Structural errors: exactly `STICKER_COUNT` defs, ids equal positions, set matches `id / 8`, name length, unique names, earn rules that can hold (not `Always`, not the own set's completion), a quest reward in every set.
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        if self.defs.len() != STICKER_COUNT {
            errs.push(format!("{} stickers, expected {STICKER_COUNT}", self.defs.len()));
        }
        let mut names = HashSet::new();
        for (pos, def) in self.defs.iter().enumerate() {
            if usize::from(def.id) != pos {
                errs.push(format!("sticker at position {pos} has id {}", def.id));
            }
            if StickerId(def.id).set() != def.set {
                errs.push(format!("sticker {pos}: set {:?} does not match its id", def.set));
            }
            let len = def.name.chars().count();
            if len == 0 || len > 24 || !names.insert(def.name.as_str()) {
                errs.push(format!("sticker {pos}: name \"{}\" is empty, over 24 chars or duplicated", def.name));
            }
            if matches!(def.earn, Some(Unlock::Always)) || def.earn == Some(Unlock::StickerSetComplete(def.set)) {
                errs.push(format!("sticker {pos}: earn rule can never be a useful trigger"));
            }
        }
        for set in StickerSet::ALL {
            if !self.defs.iter().any(|d| d.set == set && d.earn.is_none()) {
                errs.push(format!("set {set:?} has no quest-reward sticker"));
            }
        }
        errs
    }

    /// Stickers whose own `earn` rule now holds and that the book does not have yet.
    pub fn due_by_rule(&self, facts: &UnlockFacts, book: &StickerBook) -> Vec<StickerId> {
        self.defs.iter().filter(|d| d.earn.is_some_and(|rule| rule.met(facts)) && !book.has(StickerId(d.id))).map(|d| StickerId(d.id)).collect()
    }

    /// One quest reward: a random sticker without an `earn` rule that the book lacks, preferring `prefer` when it still has any; `None` when every quest sticker is owned.
    pub fn draw_quest_reward(&self, book: &StickerBook, prefer: Option<StickerSet>, rng: &mut fastrand::Rng) -> Option<StickerId> {
        let open: Vec<&StickerDef> = self.defs.iter().filter(|d| d.earn.is_none() && !book.has(StickerId(d.id))).collect();
        let preferred: Vec<&StickerDef> = open.iter().copied().filter(|d| Some(d.set) == prefer).collect();
        let pool = if preferred.is_empty() { open } else { preferred };
        (!pool.is_empty()).then(|| StickerId(pool[rng.usize(..pool.len())].id))
    }
}

/// `memory.toml [stickers]`. Writer: `paste`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StickerBook {
    /// Ids in the order they were found.
    pub owned: Vec<u8>,
    /// The newest sticker, highlighted on the next book view.
    pub newest: Option<u8>,
}

impl StickerBook {
    /// True when the sticker was new.
    pub fn paste(&mut self, id: StickerId) -> bool {
        if !id.is_valid() || self.owned.contains(&id.0) {
            return false;
        }
        self.owned.push(id.0);
        self.newest = Some(id.0);
        true
    }

    pub fn has(&self, id: StickerId) -> bool {
        self.owned.contains(&id.0)
    }

    pub fn count_in(&self, set: StickerSet) -> usize {
        self.owned.iter().filter(|id| StickerId(**id).set() == set).count()
    }

    pub fn set_complete(&self, set: StickerSet) -> bool {
        self.count_in(set) >= STICKERS_PER_SET
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_map_to_sets_and_paste_is_once() {
        assert_eq!(StickerId(0).set(), StickerSet::Water);
        assert_eq!(StickerId(79).set(), StickerSet::Party);
        assert_eq!(StickerId(11).slot(), 3);
        let mut book = StickerBook::default();
        assert!(book.paste(StickerId(3)) && !book.paste(StickerId(3)) && !book.paste(StickerId(80)));
        assert_eq!(book.count_in(StickerSet::Water), 1);
    }
}
