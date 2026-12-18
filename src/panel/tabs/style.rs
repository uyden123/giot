//! Panel tab "Trang trí" (docs/arch/architecture.md § Panel): skins, accessories by slot, saved outfits.

use super::{owned_tile, Act, Flow, Page, TileSpec, Tone};
use crate::character::accessory::{AccessoryKind, Slot};
use crate::economy::ItemRef;
use crate::panel::theme::{tint, Icon};
use crate::panel::thumb::Thumb;
use crate::panel::{PanelAction, PanelView};
use crate::skins::SkinId;
use crate::wardrobe::{name_vi, slot_name_vi, OUTFITS_MAX};

const SLOTS: [Slot; 4] = [Slot::Head, Slot::Face, Slot::Neck, Slot::Hand];

pub fn page(view: &PanelView<'_>) -> Page {
    let m = view.memory;
    let mut f = Flow::new();

    f.heading("Màu áo của Giọt", 0);
    let skins = SkinId::ALL
        .iter()
        .map(|s| {
            let body = crate::skins::palette(*s).body_top;
            if m.inventory.skins.contains(s) {
                owned_tile(ItemRef::Skin(*s), view, 0, m.inventory.skin == *s, body)
            } else {
                let thumb = Thumb::of(ItemRef::Skin(*s), m.inventory.skin);
                TileSpec { label: s.name_vi().to_string(), count: 0, worn: false, icon: Icon::Drop, tint: body, thumb, act: Act::None, enabled: false, hint: "Chưa có màu này. Tìm trong Cửa hàng hoặc nhận thưởng nha.".to_string() }
            }
        })
        .collect();
    f.grid(skins);

    f.heading("Phụ kiện", 1);
    if m.wardrobe.auto {
        f.note("Giọt đang tự chọn đồ theo mùa và ngày lễ. Bấm một món để tự chọn thay.", Tone::Soft);
    } else {
        f.buttons(vec![("Theo mùa".to_string(), "Để Giọt tự chọn đồ theo mùa và ngày lễ".to_string(), Act::Do(PanelAction::SetAutoOutfit), true)]);
    }
    for slot in SLOTS {
        let mine: Vec<AccessoryKind> = m.accessories.iter().copied().filter(|a| a.slot() == slot).collect();
        let on = m.wardrobe.worn.iter().find(|a| a.slot() == slot).copied();
        let off = vec![("Cởi".to_string(), format!("Cởi món đang đeo ở {}", slot_name_vi(slot).to_lowercase()), Act::Do(PanelAction::TakeOff(slot)), on.is_some())];
        f.row(34.0, 8.0, format!("{} ({} món)", slot_name_vi(slot), mine.len()), Tone::Ink, if mine.is_empty() { Vec::new() } else { off });
        if mine.is_empty() {
            f.note("Chưa có món nào cho chỗ này.", Tone::Soft);
        } else {
            let tiles = mine.iter().map(|a| owned_tile(ItemRef::Accessory(*a), view, 0, on == Some(*a), tint(*a as usize))).collect();
            f.grid(tiles);
        }
    }

    f.heading("Bộ đồ đã lưu", 2);
    if m.wardrobe.outfits.is_empty() {
        f.note("Chưa lưu bộ nào. Đeo xong một bộ ưng ý thì bấm \"Lưu bộ này\" để lần sau mặc lại một chạm.", Tone::Soft);
    }
    for (i, outfit) in m.wardrobe.outfits.iter().enumerate() {
        let names: Vec<&str> = outfit.items.iter().map(|a| name_vi(*a)).collect();
        let text = if names.is_empty() { format!("Bộ {}: trống", i + 1) } else { format!("Bộ {}: {}", i + 1, names.join(", ")) };
        f.row(
            36.0,
            9.0,
            text,
            Tone::Ink,
            vec![
                ("Mặc".to_string(), "Mặc lại cả bộ này".to_string(), Act::Do(PanelAction::WearOutfit(i)), true),
                ("Xóa".to_string(), "Bỏ bộ này khỏi sổ".to_string(), Act::Do(PanelAction::DeleteOutfit(i)), true),
            ],
        );
    }
    let can_save = m.wardrobe.outfits.len() < OUTFITS_MAX && !m.wardrobe.worn.is_empty();
    let why = if m.wardrobe.worn.is_empty() { "Đeo ít nhất một món rồi mới lưu được" } else if can_save { "Lưu những món đang đeo thành một bộ" } else { "Sổ đã đủ bộ, xóa bớt một bộ nha" };
    f.buttons(vec![("Lưu bộ này".to_string(), why.to_string(), Act::Do(PanelAction::SaveOutfit), can_save)]);
    f.finish()
}
