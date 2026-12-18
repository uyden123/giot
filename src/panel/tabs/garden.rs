//! Panel tab "Vườn" (docs/arch/architecture.md § Panel): the plant growing now, pots, seeds and fertilizer, and the album of plants harvested so far.

use super::inventory::consumable_tiles;
use super::{capitalized, fraction, owned_tile, Act, Flow, Page, TileSpec, Tone};
use crate::economy::ItemRef;
use crate::garden::{PlantKind, GIANT_STAGES_MAX};
use crate::panel::theme::{tint, Icon};
use crate::panel::thumb::Thumb;
use crate::panel::PanelView;
use crate::pots::{PotId, POT_COUNT};

pub fn page(view: &PanelView<'_>) -> Page {
    let g = &view.memory.garden;
    let mut f = Flow::new();

    f.heading("Cây đang trồng", 0);
    f.line(format!("{}, đã tưới {} ly", capitalized(g.plant.name_vi()), g.growth), Tone::Ink, true);
    if g.giant > 0 {
        f.line(format!("Cây đã cao thêm {}/{} tầng", g.giant, GIANT_STAGES_MAX), Tone::Soft, false);
    }
    if let Some(active) = g.fertilizer {
        f.line(format!("Đang bón {}, còn {} ly", active.kind.name_vi().to_lowercase(), active.cups_left), Tone::Soft, false);
    }
    if let Some(seed) = g.chosen_seed {
        f.line(format!("Lần trồng tới sẽ là {}", seed.name_vi().to_lowercase()), Tone::Soft, false);
    }
    f.note("Mỗi ly bạn uống là một lần Giọt tưới cây. Đủ ly thì cây lớn, ra quả và vào sổ cây bên dưới.", Tone::Soft);

    f.heading("Chậu cây", 1);
    let pots: Vec<TileSpec> = PotId::all().filter(|p| view.memory.inventory.pots.contains(p)).map(|p| owned_tile(ItemRef::Pot(p), view, 0, g.pot == p, tint(usize::from(p.0)))).collect();
    let have = pots.len();
    f.grid(pots);
    if have < POT_COUNT {
        f.note(&format!("Còn {} kiểu chậu chưa có, xem Cửa hàng nha.", POT_COUNT - have), Tone::Soft);
    }

    f.heading("Hạt giống và phân bón", 2);
    let supplies = consumable_tiles(view, |i| matches!(i, ItemRef::Seed(_) | ItemRef::Fertilizer(_)));
    if supplies.is_empty() {
        f.note("Chưa có hạt giống hay phân bón. Mua ở Cửa hàng hoặc nhận từ thưởng. Bấm hạt để chọn loại cây lần trồng tới, bấm phân bón để bón ngay.", Tone::Soft);
    } else {
        f.note("Bấm hạt để chọn loại cây lần trồng tới, bấm phân bón để bón cho cây đang trồng.", Tone::Soft);
        f.grid(supplies);
    }

    f.heading("Sổ cây", 0);
    f.line(format!("Đã hái {} loại, {} quả", fraction(g.species_collected(), PlantKind::ALL.len()), g.fruits_total()), Tone::Ink, false);
    let album = PlantKind::ALL
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let entry = g.basket.iter().find(|e| e.plant == *p).filter(|e| e.count > 0);
            match entry {
                Some(e) => {
                    let tall = g.best_giant.iter().find(|(k, _)| k == p).map_or(0, |(_, h)| *h);
                    let mut hint = format!("{}: đã hái {} quả", p.name_vi(), e.count);
                    if e.golden > 0 {
                        hint.push_str(&format!(", {} quả vàng", e.golden));
                    }
                    if tall > 0 {
                        hint.push_str(&format!(", cao nhất {tall} tầng"));
                    }
                    TileSpec { label: p.name_vi().to_string(), count: e.count, worn: false, icon: Icon::Leaf, tint: tint(i), thumb: Some(Thumb::Fruit(*p)), act: Act::None, enabled: true, hint }
                }
                None if p.is_secret() && !g.secrets.contains(p) => TileSpec { label: "???".to_string(), count: 0, worn: false, icon: Icon::Leaf, tint: tint(i), thumb: None, act: Act::None, enabled: false, hint: "Một loại cây bí mật, chưa ai thấy. Thỉnh thoảng nó mọc ra khi bạn chăm vườn đều.".to_string() },
                None => {
                    let hint = if p.min_level() > 1 { format!("Chưa hái quả nào. Mở khi thân với Giọt tới bậc {}.", p.min_level()) } else { "Chưa hái quả nào.".to_string() };
                    TileSpec { label: p.name_vi().to_string(), count: 0, worn: false, icon: Icon::Leaf, tint: tint(i), thumb: Some(Thumb::Fruit(*p)), act: Act::None, enabled: false, hint }
                }
            }
        })
        .collect();
    f.grid(album);
    f.finish()
}
