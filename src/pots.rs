//! Pot styles (docs/arch/architecture.md § Rewards economy): 30 code-drawn pots for the garden. The pot standing in the garden is `memory.garden.pot`; owned pots are `memory.inventory.pots`.
//! Art: `render::garden::draw_pot(pm, pot, ..)`. Ids are append-only (position in `NAMES`).

use serde::{Deserialize, Serialize};

pub const POT_COUNT: usize = 30;

/// A pot style, `0..POT_COUNT`; 0 is the original terracotta pot every garden starts with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PotId(pub u8);

impl PotId {
    pub fn is_valid(self) -> bool {
        usize::from(self.0) < POT_COUNT
    }

    pub fn name_vi(self) -> &'static str {
        NAMES.get(usize::from(self.0)).copied().unwrap_or(NAMES[0])
    }

    pub fn all() -> impl Iterator<Item = PotId> {
        (0..POT_COUNT as u8).map(PotId)
    }
}

pub const NAMES: [&str; POT_COUNT] = [
    "Đất nung",
    "Sứ trắng",
    "Men xanh",
    "Men ngọc",
    "Gỗ thông",
    "Gỗ óc chó",
    "Tre đan",
    "Mây đan",
    "Xi măng",
    "Đá cuội",
    "Đá phiến",
    "Thủy tinh",
    "Hộp thiếc",
    "Xô nhựa",
    "Ấm trà cũ",
    "Giày ống",
    "Ly giấy",
    "Hộp bánh",
    "Chậu mây",
    "Chậu sao",
    "Chậu mây trời",
    "Chậu hoa văn",
    "Chậu kẻ ô",
    "Chậu chấm bi",
    "Chậu vân cẩm thạch",
    "Chậu vàng",
    "Chậu bạc",
    "Chậu cầu vồng",
    "Chậu pha lê",
    "Chậu thiên hà",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thirty_named_pots_and_the_default_is_first() {
        assert_eq!(PotId::all().count(), 30);
        assert_eq!(PotId::default().name_vi(), "Đất nung");
        assert!(!PotId(30).is_valid());
    }
}
