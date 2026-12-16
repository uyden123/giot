//! Panel tab "Túi đồ" (docs/arch/architecture.md § Panel): what can be used now (seeds, fertilizers, sticker packs) and how much of every collection the user owns.

use super::{fraction, owned_tile, Act, Flow, Page, Tone, TileSpec, CONTENT_W};
use crate::character::accessory::AccessoryKind;
use crate::economy::ItemRef;
use crate::garden::PlantKind;
use crate::panel::theme::tint;
use crate::panel::{PanelView, Tab};
use crate::skins::SkinId;
use crate::tuning::STICKER_COUNT;

/// Every consumable the user holds, as tiles that use one when clicked; `keep` picks the kinds.
pub fn consumable_tiles(view: &PanelView<'_>, keep: fn(ItemRef) -> bool) -> Vec<TileSpec> {
    let inv = &view.memory.inventory;
    let seeds = inv.seeds.iter().map(|(p, n)| (ItemRef::Seed(*p), *n, PlantKind::ALL.iter().position(|x| x == p).unwrap_or(0)));
    let ferts = inv.fertilizers.iter().enumerate().map(|(i, (f, n))| (ItemRef::Fertilizer(*f), *n, i + 3));
    let packs = inv.sticker_packs.iter().map(|(s, n)| (ItemRef::StickerPack(*s), *n, s.index()));
    seeds.chain(ferts).chain(packs).filter(|(item, n, _)| *n > 0 && keep(*item)).map(|(item, n, i)| owned_tile(item, view, n, false, tint(i))).collect()
}

pub fn page(view: &PanelView<'_>) -> Page {
    let mut f = Flow::new();
    f.heading("Dùng được ngay", 0);
    let tiles = consumable_tiles(view, |_| true);
    if tiles.is_empty() {
        f.note("Túi chưa có hạt giống, phân bón hay gói sticker nào. Ghé Cửa hàng, hoặc làm nhiệm vụ để nhận nha.", Tone::Soft);
        f.buttons(vec![("Tới Cửa hàng".to_string(), "Xem hôm nay Giọt bán gì".to_string(), Act::Goto(Tab::Shop), true)]);
    } else {
        f.note("Bấm vào món để dùng một cái. Số trên góc là còn bao nhiêu.", Tone::Soft);
        f.grid(tiles);
    }

    f.heading("Bộ sưu tập của Giọt", 1);
    let m = view.memory;
    let skins = m.inventory.skins.len();
    let accessories = m.accessories.len();
    let pots = m.inventory.pots.len();
    let decor = (m.house.unlocked.len(), view.catalogs.house.decor.len());
    let plants = m.garden.species_collected();
    let rows = [
        ("Màu áo (skin)", skins, SkinId::ALL.len(), "Đổi ở tab Trang trí"),
        ("Phụ kiện", accessories, AccessoryKind::ALL.len() + AccessoryKind::NEW3.len(), "Đeo ở tab Trang trí"),
        ("Chậu cây", pots, crate::pots::POT_COUNT, "Đổi ở tab Vườn"),
        ("Đồ trang trí nhà", decor.0, decor.1, "Đặt ở tab Nhà"),
        ("Sticker", m.stickers.owned.len(), STICKER_COUNT, "Dán từ nhiệm vụ và gói sticker"),
        ("Loại cây đã hái", plants, PlantKind::ALL.len(), "Xem sổ cây ở tab Vườn"),
    ];
    for (i, (name, have, of, how)) in rows.into_iter().enumerate() {
        f.text_at(3.0, name, Tone::Ink, 13.0, false, 150.0);
        f.bar(160.0, CONTENT_W - 160.0 - 60.0, if of == 0 { 0.0 } else { have as f32 / of as f32 }, i);
        f.text_at(CONTENT_W - 52.0, fraction(have, of), Tone::Ink, 13.0, true, 50.0);
        f.gap(17.0);
        f.text_at(3.0, how, Tone::Soft, 12.0, false, CONTENT_W - 6.0);
        f.gap(22.0);
    }
    f.finish()
}
