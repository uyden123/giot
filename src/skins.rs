//! Giọt color/material themes ("skin" in the shop; not the PNG skins of `[character] skin`): 21 code-drawn looks, the free classic plus 20 to collect.
//! The chosen one is `memory.inventory.skin`; `GiotCharacter::with_skin` draws it (palette and a small pattern layer) and everything else (face, poses, accessories) is unchanged.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkinId {
    #[default]
    Classic,
    Ocean,
    Matcha,
    Sakura,
    Galaxy,
    Ice,
    LavaLamp,
    Golden,
    Watercolor,
    Sunset,
    Mint,
    Lavender,
    Peach,
    Cola,
    Lemon,
    Marble,
    Neon,
    Jelly,
    Rainbow,
    Chocolate,
    Moonlight,
}

impl SkinId {
    pub const ALL: [SkinId; 21] = [
        SkinId::Classic,
        SkinId::Ocean,
        SkinId::Matcha,
        SkinId::Sakura,
        SkinId::Galaxy,
        SkinId::Ice,
        SkinId::LavaLamp,
        SkinId::Golden,
        SkinId::Watercolor,
        SkinId::Sunset,
        SkinId::Mint,
        SkinId::Lavender,
        SkinId::Peach,
        SkinId::Cola,
        SkinId::Lemon,
        SkinId::Marble,
        SkinId::Neon,
        SkinId::Jelly,
        SkinId::Rainbow,
        SkinId::Chocolate,
        SkinId::Moonlight,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            SkinId::Classic => "classic",
            SkinId::Ocean => "ocean",
            SkinId::Matcha => "matcha",
            SkinId::Sakura => "sakura",
            SkinId::Galaxy => "galaxy",
            SkinId::Ice => "ice",
            SkinId::LavaLamp => "lava_lamp",
            SkinId::Golden => "golden",
            SkinId::Watercolor => "watercolor",
            SkinId::Sunset => "sunset",
            SkinId::Mint => "mint",
            SkinId::Lavender => "lavender",
            SkinId::Peach => "peach",
            SkinId::Cola => "cola",
            SkinId::Lemon => "lemon",
            SkinId::Marble => "marble",
            SkinId::Neon => "neon",
            SkinId::Jelly => "jelly",
            SkinId::Rainbow => "rainbow",
            SkinId::Chocolate => "chocolate",
            SkinId::Moonlight => "moonlight",
        }
    }

    pub fn name_vi(self) -> &'static str {
        match self {
            SkinId::Classic => "Giọt nước",
            SkinId::Ocean => "Đại dương",
            SkinId::Matcha => "Matcha",
            SkinId::Sakura => "Hoa anh đào",
            SkinId::Galaxy => "Thiên hà",
            SkinId::Ice => "Băng giá",
            SkinId::LavaLamp => "Đèn dung nham",
            SkinId::Golden => "Vàng ròng",
            SkinId::Watercolor => "Màu nước",
            SkinId::Sunset => "Hoàng hôn",
            SkinId::Mint => "Bạc hà",
            SkinId::Lavender => "Oải hương",
            SkinId::Peach => "Đào chín",
            SkinId::Cola => "Cô-la",
            SkinId::Lemon => "Chanh vàng",
            SkinId::Marble => "Cẩm thạch",
            SkinId::Neon => "Đèn neon",
            SkinId::Jelly => "Thạch rau câu",
            SkinId::Rainbow => "Cầu vồng",
            SkinId::Chocolate => "Sô-cô-la",
            SkinId::Moonlight => "Ánh trăng",
        }
    }
}

/// What `GiotCharacter::with_skin` paints with: body gradient, gloss, outline and the pattern laid over the body; `cheek` is also the pattern's accent color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinPalette {
    pub body_top: [u8; 3],
    pub body_bottom: [u8; 3],
    pub outline: [u8; 3],
    pub cheek: [u8; 3],
    pub gloss: f32,
    pub pattern: SkinPattern,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinPattern {
    None,
    Sparkles,
    Waves,
    Swirl,
    Stars,
    Blossoms,
    Bubbles,
    Veins,
    Stripes,
    Blobs,
}

/// The palette of a skin (`Classic` = the original colors).
pub fn palette(id: SkinId) -> SkinPalette {
    use SkinPattern as P;
    let look = |body_top, body_bottom, outline, cheek, gloss, pattern| SkinPalette { body_top, body_bottom, outline, cheek, gloss, pattern };
    match id {
        SkinId::Classic => look([186, 227, 251], [59, 146, 196], [37, 91, 122], [255, 150, 170], 1.0, P::None),
        SkinId::Ocean => look([150, 225, 240], [20, 100, 170], [10, 60, 110], [215, 246, 255], 1.0, P::Waves),
        SkinId::Matcha => look([200, 225, 150], [85, 130, 60], [50, 85, 35], [244, 248, 222], 0.35, P::Swirl),
        SkinId::Sakura => look([255, 228, 236], [240, 150, 182], [170, 80, 112], [255, 170, 200], 0.8, P::Blossoms),
        SkinId::Galaxy => look([128, 96, 206], [26, 20, 74], [15, 10, 46], [255, 240, 180], 0.9, P::Stars),
        SkinId::Ice => look([238, 251, 255], [130, 190, 236], [80, 130, 182], [196, 232, 255], 1.0, P::Veins),
        SkinId::LavaLamp => look([255, 204, 92], [222, 50, 72], [132, 20, 52], [255, 236, 122], 0.8, P::Blobs),
        SkinId::Golden => look([255, 238, 154], [206, 140, 22], [130, 86, 10], [255, 255, 224], 0.95, P::Sparkles),
        SkinId::Watercolor => look([204, 234, 250], [246, 178, 200], [120, 140, 176], [255, 226, 150], 0.15, P::Blobs),
        SkinId::Sunset => look([255, 214, 124], [200, 70, 132], [120, 30, 82], [255, 242, 204], 0.7, P::None),
        SkinId::Mint => look([208, 252, 232], [70, 190, 160], [30, 120, 100], [255, 255, 255], 0.9, P::Bubbles),
        SkinId::Lavender => look([238, 224, 255], [150, 110, 212], [90, 60, 150], [255, 255, 255], 0.7, P::Swirl),
        SkinId::Peach => look([255, 228, 204], [250, 140, 112], [170, 80, 62], [255, 244, 238], 0.6, P::Blossoms),
        SkinId::Cola => look([150, 62, 44], [34, 10, 10], [22, 6, 6], [244, 206, 156], 0.8, P::Bubbles),
        SkinId::Lemon => look([255, 250, 164], [236, 202, 34], [152, 126, 12], [255, 255, 255], 0.8, P::Stripes),
        SkinId::Marble => look([246, 246, 251], [150, 156, 172], [90, 96, 112], [108, 114, 136], 0.6, P::Veins),
        SkinId::Neon => look([124, 255, 232], [255, 60, 200], [32, 10, 62], [255, 255, 124], 1.0, P::Waves),
        SkinId::Jelly => look([255, 174, 204], [222, 62, 112], [152, 26, 72], [255, 255, 255], 1.0, P::Sparkles),
        SkinId::Rainbow => look([255, 222, 238], [150, 172, 255], [96, 92, 170], [255, 255, 255], 0.9, P::Stripes),
        SkinId::Chocolate => look([176, 114, 72], [70, 34, 20], [44, 22, 12], [255, 232, 204], 0.75, P::Swirl),
        SkinId::Moonlight => look([228, 238, 255], [90, 112, 182], [50, 66, 122], [255, 250, 204], 0.9, P::Stars),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_one_unique_skins() {
        let mut names: Vec<&str> = SkinId::ALL.iter().map(|s| s.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 21);
    }

    #[test]
    fn palettes_differ_pairwise() {
        for (i, a) in SkinId::ALL.iter().enumerate() {
            for b in &SkinId::ALL[i + 1..] {
                let (pa, pb) = (palette(*a), palette(*b));
                assert!(pa.body_top != pb.body_top || pa.body_bottom != pb.body_bottom, "{a:?} and {b:?}");
            }
        }
    }
}
