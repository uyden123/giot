//! Giọt's little house next to the pot (docs/arch/architecture.md § House). Pure: the decoration catalog (`assets/house.toml`, at least 50 pieces unlocked by `Unlock` rules),
//! the layout (Giọt arranges by herself, or the user places pieces from the tray), and who is at home. The art is `render::house`; the layer is `LayerId::House`.
//! Shown only while the pot is shown; it adds nothing to the Tick and never appears on its own.

use crate::time::{LocalDateTime, TimeOfDay};
use crate::tuning::{HOUSE_DECOR_MAX, HOUSE_OCCUPANT_PER_DAY, HOUSE_PLACED_MAX};
use crate::unlock::{Unlock, UnlockFacts};
use serde::{Deserialize, Serialize};

pub const EMBEDDED_HOUSE: &str = include_str!("../assets/house.toml");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecorCategory {
    Furniture,
    Plants,
    Lights,
    Toys,
    Wall,
    Outdoor,
}

impl DecorCategory {
    pub const ALL: [DecorCategory; 6] = [DecorCategory::Furniture, DecorCategory::Plants, DecorCategory::Lights, DecorCategory::Toys, DecorCategory::Wall, DecorCategory::Outdoor];

    pub fn name_vi(self) -> &'static str {
        match self {
            DecorCategory::Furniture => "Đồ nội thất",
            DecorCategory::Plants => "Cây cảnh",
            DecorCategory::Lights => "Đèn",
            DecorCategory::Toys => "Đồ chơi",
            DecorCategory::Wall => "Treo tường",
            DecorCategory::Outdoor => "Ngoài sân",
        }
    }

    /// The part of the house a piece of this category stands in (`Spot`).
    pub fn spot(self) -> Spot {
        match self {
            DecorCategory::Furniture | DecorCategory::Toys => Spot::Floor,
            DecorCategory::Plants | DecorCategory::Lights => Spot::Shelf,
            DecorCategory::Wall => Spot::Wall,
            DecorCategory::Outdoor => Spot::Yard,
        }
    }
}

/// Where in the house a piece can stand. Each spot has `SPOT_SLOTS` positions in house-local logical px (`slot_pos`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Spot {
    Floor,
    Shelf,
    Wall,
    Yard,
}

pub const SPOT_SLOTS: u8 = 3;

const NAME_MAX_CHARS: usize = 24;

/// Where a piece stands, in house-local logical px with y up negative from the house's feet: floor and yard pieces by their feet, shelf pieces by the plank they stand on, wall pieces by their center.
pub fn slot_pos(spot: Spot, slot: u8) -> (f32, f32) {
    let i = usize::from(slot.min(SPOT_SLOTS - 1));
    match spot {
        Spot::Floor => ([-22.0, 14.0, 50.0][i], 8.0),
        Spot::Shelf => ([-34.0, -10.0, 14.0][i], -30.0),
        Spot::Wall => [(-30.0, -98.0), (30.0, -98.0), (0.0, -110.0)][i],
        Spot::Yard => ([-112.0, 112.0, 138.0][i], 0.0),
    }
}

/// A decoration's stable id: its position in house.toml, append-only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DecorId(pub u8);

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecorDef {
    /// Must equal the entry's position in the file.
    pub id: u8,
    /// Art key (`render::house::draw_decor` matches on it), snake_case ASCII.
    pub key: String,
    pub category: DecorCategory,
    /// Tray label, <= 24 chars.
    pub name: String,
    pub unlock: Unlock,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HouseFile {
    #[serde(default, rename = "decor")]
    pub decor: Vec<DecorDef>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    pub decor: Vec<DecorDef>,
}

impl Catalog {
    pub fn parse(text: &str) -> Result<Catalog, String> {
        toml::from_str::<HouseFile>(text).map(|f| Catalog { decor: f.decor }).map_err(|e| e.to_string())
    }

    pub fn embedded() -> Result<Catalog, String> {
        Catalog::parse(EMBEDDED_HOUSE)
    }

    pub fn get(&self, id: DecorId) -> Option<&DecorDef> {
        self.decor.get(usize::from(id.0))
    }

    /// Structural errors: ids equal positions, unique keys, name length, at most `HOUSE_DECOR_MAX`; the 50-piece minimum is `tuning::HOUSE_DECOR_MIN`, checked by a content test.
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        if self.decor.len() > HOUSE_DECOR_MAX {
            errs.push(format!("{} decorations, at most {HOUSE_DECOR_MAX}", self.decor.len()));
        }
        let mut seen = std::collections::HashSet::new();
        for (i, d) in self.decor.iter().enumerate() {
            if usize::from(d.id) != i {
                errs.push(format!("decor #{i}: id {} must equal its position", d.id));
            }
            let key_ok = !d.key.is_empty() && d.key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
            if !key_ok {
                errs.push(format!("decor #{i}: key {:?} must be snake_case ASCII", d.key));
            }
            if !seen.insert(d.key.as_str()) {
                errs.push(format!("decor #{i}: duplicate key {:?}", d.key));
            }
            let chars = d.name.chars().count();
            if chars == 0 || chars > NAME_MAX_CHARS {
                errs.push(format!("decor #{i} ({}): name must be 1..={NAME_MAX_CHARS} chars, has {chars}", d.key));
            }
        }
        errs
    }

    /// Pieces whose rule now holds and that `state` has not unlocked yet.
    pub fn due(&self, facts: &UnlockFacts, state: &HouseState) -> Vec<DecorId> {
        self.decor.iter().filter(|d| !state.unlocked.contains(&d.id) && d.unlock.met(facts)).map(|d| DecorId(d.id)).collect()
    }
}

/// One piece standing at one slot of its category's spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub decor: DecorId,
    pub slot: u8,
}

/// `memory.toml [house]`. Writers: the methods below.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HouseState {
    /// Unlocked pieces, in unlock order.
    pub unlocked: Vec<u8>,
    /// What the user placed (used while `auto` is off).
    pub placed: Vec<Placement>,
    /// Giọt arranges the house herself (`auto_layout`), reshuffled when a piece is unlocked.
    pub auto: bool,
    /// Seeds Giọt's arrangement and the house's colors; rolled once at the first unlock.
    pub seed: u32,
    /// The newest piece, shown with a sparkle the next time the house is up.
    pub newest: Option<u8>,
}

impl Default for HouseState {
    fn default() -> Self {
        HouseState { unlocked: Vec::new(), placed: Vec::new(), auto: true, seed: 0, newest: None }
    }
}

impl HouseState {
    /// Adds a piece to the owned list and marks it newest; false when it was already owned.
    pub fn unlock(&mut self, id: DecorId) -> bool {
        if self.unlocked.contains(&id.0) {
            return false;
        }
        self.unlocked.push(id.0);
        self.newest = Some(id.0);
        if self.seed == 0 {
            self.seed = fastrand::u32(1..);
        }
        true
    }

    /// Toggles a piece in the user's own layout (switches to manual): places it in the first free slot of its spot, or removes it. False when it is not unlocked or the spot is full or `HOUSE_PLACED_MAX` is reached.
    pub fn toggle(&mut self, catalog: &Catalog, id: DecorId) -> bool {
        let Some(def) = catalog.get(id) else { return false };
        if !self.unlocked.contains(&id.0) {
            return false;
        }
        let mut placed = layout(catalog, self);
        if let Some(at) = placed.iter().position(|p| p.decor == id) {
            placed.remove(at);
        } else {
            let spot = def.category.spot();
            let taken = |slot: u8| placed.iter().any(|p| catalog.get(p.decor).is_some_and(|d| d.category.spot() == spot) && p.slot == slot);
            let Some(slot) = (0..SPOT_SLOTS).find(|s| !taken(*s)) else { return false };
            if placed.len() >= HOUSE_PLACED_MAX {
                return false;
            }
            placed.push(Placement { decor: id, slot });
        }
        self.placed = placed;
        self.auto = false;
        true
    }

    pub fn set_auto(&mut self) {
        self.auto = true;
    }
}

/// Giọt's own arrangement: deterministic from `seed`, at most `HOUSE_PLACED_MAX` pieces, never two in one slot.
pub fn auto_layout(catalog: &Catalog, state: &HouseState) -> Vec<Placement> {
    let mut rng = fastrand::Rng::with_seed(u64::from(state.seed) ^ (state.unlocked.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut out: Vec<Placement> = Vec::new();
    for spot in SPOTS {
        let mut owned: Vec<u8> = state.unlocked.iter().copied().filter(|id| catalog.get(DecorId(*id)).is_some_and(|d| d.category.spot() == spot)).collect();
        rng.shuffle(&mut owned);
        if let Some(at) = owned.iter().position(|id| Some(*id) == state.newest) {
            owned.swap(0, at);
        }
        owned.truncate(usize::from(SPOT_SLOTS));
        let mut slots: Vec<u8> = (0..SPOT_SLOTS).collect();
        rng.shuffle(&mut slots);
        out.extend(owned.into_iter().zip(slots).map(|(id, slot)| Placement { decor: DecorId(id), slot }));
    }
    while out.len() > HOUSE_PLACED_MAX {
        let droppable: Vec<usize> = (0..out.len()).filter(|i| Some(out[*i].decor.0) != state.newest).collect();
        out.remove(droppable[rng.usize(..droppable.len())]);
    }
    out
}

const SPOTS: [Spot; 4] = [Spot::Floor, Spot::Shelf, Spot::Wall, Spot::Yard];

/// The layout to draw: `placed` when manual, `auto_layout` otherwise.
pub fn layout(catalog: &Catalog, state: &HouseState) -> Vec<Placement> {
    if state.auto {
        auto_layout(catalog, state)
    } else {
        state.placed.clone()
    }
}

/// Who is at home, decided once per pot appearance (`occupant`), never animated by the Tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occupant {
    Empty,
    /// Waving from the window (the wave loops on `render::house`'s own clock).
    Waving,
    /// Asleep inside, a "z" at the window; lunch only.
    Sleeping,
}

/// Facts for `occupant`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HomeFacts {
    pub now: LocalDateTime,
    pub lunch_start: TimeOfDay,
    pub lunch_end: TimeOfDay,
    /// Appearances of an occupant already today (`tuning::HOUSE_OCCUPANT_PER_DAY` caps them).
    pub shown_today: u8,
    /// A show other than the pot is on screen, or the user is dragging Giọt: the house stays empty.
    pub busy: bool,
}

/// Sleeping inside during lunch, waving now and then otherwise (about one pot appearance in three), empty when `busy` or the daily cap is reached. Silent: it never speaks and never plays a sound.
pub fn occupant(f: &HomeFacts, rng: &mut fastrand::Rng) -> Occupant {
    if f.busy || f.shown_today >= HOUSE_OCCUPANT_PER_DAY {
        return Occupant::Empty;
    }
    if f.now.time >= f.lunch_start && f.now.time < f.lunch_end {
        Occupant::Sleeping
    } else if rng.u8(0..3) == 0 {
        Occupant::Waving
    } else {
        Occupant::Empty
    }
}

/// What `render::house` draws.
#[derive(Clone, Debug, PartialEq)]
pub struct HouseView {
    pub layout: Vec<Placement>,
    pub occupant: Occupant,
    pub seed: u32,
    /// Dusk or night (lights on): after 18:00 or before 06:00.
    pub night: bool,
    /// A freshly unlocked piece sparkles.
    pub newest: Option<DecorId>,
}

/// One decoration row of the panel: id, name, placed.
pub type HouseMenuRow = (DecorId, String, bool);

/// Panel rows for "Nhà": per category the unlocked pieces with whether each is placed, plus the auto switch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HouseMenu {
    pub auto: bool,
    pub unlocked: usize,
    pub total: usize,
    pub categories: Vec<(DecorCategory, Vec<HouseMenuRow>)>,
}

pub fn menu(catalog: &Catalog, state: &HouseState) -> HouseMenu {
    let placed = layout(catalog, state);
    let owned = |d: &&DecorDef| state.unlocked.contains(&d.id);
    let categories = DecorCategory::ALL
        .iter()
        .map(|c| {
            let rows = catalog.decor.iter().filter(|d| d.category == *c).filter(owned).map(|d| (DecorId(d.id), d.name.clone(), placed.iter().any(|p| p.decor.0 == d.id))).collect::<Vec<_>>();
            (*c, rows)
        })
        .filter(|(_, rows)| !rows.is_empty())
        .collect();
    HouseMenu { auto: state.auto, unlocked: catalog.decor.iter().filter(owned).count(), total: catalog.decor.len(), categories }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Date;

    fn state_with(catalog: &Catalog, seed: u32) -> HouseState {
        let mut st = HouseState { seed, ..HouseState::default() };
        for d in &catalog.decor {
            st.unlock(DecorId(d.id));
        }
        st.seed = seed;
        st
    }

    fn slot_key(catalog: &Catalog, p: &Placement) -> (Spot, u8) {
        (catalog.get(p.decor).unwrap().category.spot(), p.slot)
    }

    #[test]
    fn categories_map_to_spots_and_state_defaults_to_auto() {
        assert!(DecorCategory::ALL.iter().all(|c| c.spot() != Spot::Yard || *c == DecorCategory::Outdoor));
        assert!(HouseState::default().auto);
    }

    #[test]
    fn embedded_catalog_is_complete_and_valid() {
        let c = Catalog::embedded().expect("house.toml parses");
        assert!(c.decor.len() >= crate::tuning::HOUSE_DECOR_MIN, "{} decorations", c.decor.len());
        assert_eq!(c.validate(), Vec::<String>::new());
        for cat in DecorCategory::ALL {
            assert!(c.decor.iter().filter(|d| d.category == cat).count() >= 6, "{cat:?}");
        }
        assert!(c.decor.iter().any(|d| d.unlock == Unlock::Always));
    }

    #[test]
    fn layouts_are_deterministic_and_never_share_a_slot() {
        let c = Catalog::embedded().unwrap();
        for seed in 1..40 {
            let st = state_with(&c, seed);
            let a = auto_layout(&c, &st);
            assert_eq!(a, auto_layout(&c, &st));
            assert!(a.len() <= HOUSE_PLACED_MAX && !a.is_empty());
            let mut keys: Vec<_> = a.iter().map(|p| slot_key(&c, p)).collect();
            keys.sort_by_key(|(spot, slot)| (*spot as u8, *slot));
            keys.dedup();
            assert_eq!(keys.len(), a.len());
            assert!(a.iter().all(|p| p.slot < SPOT_SLOTS));
        }
        let (x, y) = (auto_layout(&c, &state_with(&c, 5)), auto_layout(&c, &state_with(&c, 6)));
        assert_ne!(x, y);
    }

    #[test]
    fn the_newest_piece_is_always_placed() {
        let c = Catalog::embedded().unwrap();
        for seed in 1..30 {
            let mut st = state_with(&c, seed);
            st.newest = Some(7);
            assert!(auto_layout(&c, &st).iter().any(|p| p.decor.0 == 7));
        }
    }

    #[test]
    fn toggle_places_removes_and_respects_limits() {
        let c = Catalog::embedded().unwrap();
        let mut st = HouseState::default();
        assert!(!st.toggle(&c, DecorId(0)));
        let furniture: Vec<u8> = c.decor.iter().filter(|d| d.category.spot() == Spot::Floor).map(|d| d.id).collect();
        for id in &furniture {
            st.unlock(DecorId(*id));
        }
        st.auto = false;
        let results: Vec<bool> = furniture.iter().take(4).map(|id| st.toggle(&c, DecorId(*id))).collect();
        assert_eq!(results, [true, true, true, false]);
        assert!(st.toggle(&c, DecorId(furniture[0])) && st.placed.len() == 2);
        assert!(st.toggle(&c, DecorId(furniture[3])) && st.placed.iter().any(|p| p.decor.0 == furniture[3] && p.slot == 0));
        let mut full = state_with(&c, 3);
        full.auto = false;
        full.placed = auto_layout(&c, &full);
        assert_eq!(full.placed.len(), HOUSE_PLACED_MAX);
        let used = |spot: Spot, full: &HouseState| full.placed.iter().filter(|p| slot_key(&c, p).0 == spot).count();
        let free = c.decor.iter().find(|d| !full.placed.iter().any(|p| p.decor.0 == d.id) && used(d.category.spot(), &full) < usize::from(SPOT_SLOTS)).unwrap();
        assert!(!full.toggle(&c, DecorId(free.id)));
    }

    #[test]
    fn toggling_from_auto_keeps_the_current_arrangement() {
        let c = Catalog::embedded().unwrap();
        let mut st = state_with(&c, 9);
        let before = auto_layout(&c, &st);
        let first = before[0].decor;
        assert!(st.toggle(&c, first));
        assert!(!st.auto && st.placed.len() == before.len() - 1);
    }

    #[test]
    fn due_lists_only_new_pieces_whose_rule_holds() {
        let c = Catalog::embedded().unwrap();
        let facts = UnlockFacts::default();
        let mut st = HouseState::default();
        let due = c.due(&facts, &st);
        assert!(!due.is_empty() && due.iter().all(|id| c.get(*id).unwrap().unlock.met(&facts)));
        assert!(st.unlock(due[0]) && !st.unlock(due[0]) && st.seed != 0 && st.newest == Some(due[0].0));
        assert!(!c.due(&facts, &st).contains(&due[0]));
    }

    #[test]
    fn menu_groups_owned_pieces_by_category() {
        let c = Catalog::embedded().unwrap();
        let mut st = HouseState::default();
        st.unlock(DecorId(0));
        let m = menu(&c, &st);
        assert_eq!((m.unlocked, m.total, m.categories.len()), (1, c.decor.len(), 1));
        assert!(m.categories[0].1[0].2);
    }

    fn facts(h: u16, m: u16, shown_today: u8, busy: bool) -> HomeFacts {
        HomeFacts { now: LocalDateTime::at(Date::new(2026, 3, 4).unwrap(), TimeOfDay::hm(h, m)), lunch_start: TimeOfDay::hm(12, 0), lunch_end: TimeOfDay::hm(13, 0), shown_today, busy }
    }

    #[test]
    fn occupant_sleeps_at_lunch_and_is_empty_when_busy_or_capped() {
        let mut rng = fastrand::Rng::with_seed(1);
        assert_eq!(occupant(&facts(12, 30, 0, false), &mut rng), Occupant::Sleeping);
        assert_eq!(occupant(&facts(12, 30, 0, true), &mut rng), Occupant::Empty);
        assert_eq!(occupant(&facts(12, 30, HOUSE_OCCUPANT_PER_DAY, false), &mut rng), Occupant::Empty);
        let waving = (0..3000).filter(|_| occupant(&facts(10, 0, 0, false), &mut rng) == Occupant::Waving).count();
        assert!((800..1200).contains(&waving), "{waving}");
    }
}
