//! Panel tab "Nhà" (docs/arch/architecture.md § Panel): the decorations unlocked so far, grouped by category, click to place or put away.

use super::{fraction, unlock_vi, Act, Flow, Page, TileSpec, Tone};
use crate::house::{DecorCategory, DecorId};
use crate::panel::theme::{tint, Icon};
use crate::panel::thumb::Thumb;
use crate::panel::{PanelAction, PanelView};

pub fn page(view: &PanelView<'_>) -> Page {
    let state = &view.memory.house;
    let catalog = &view.catalogs.house;
    let mut f = Flow::new();

    f.heading("Ngôi nhà nhỏ", 0);
    if !view.cfg.house.enabled {
        f.note("Ngôi nhà đang tắt trong Cài đặt, nên Giọt chưa hiện nhà cạnh chậu cây.", Tone::Soft);
    }
    let unlocked = catalog.decor.iter().filter(|d| state.unlocked.contains(&d.id)).count();
    f.line(format!("Đã có {} món trang trí", fraction(unlocked, catalog.decor.len())), Tone::Ink, true);
    let hint = if state.auto { "Giọt đang tự bày nhà. Bấm một món để tự tay đặt." } else { "Bấm để Giọt tự bày lại cả nhà" };
    f.buttons(vec![("Giọt tự sắp xếp".to_string(), hint.to_string(), Act::Do(PanelAction::AutoHouse), !state.auto)]);
    if state.auto {
        f.note("Giọt đang tự sắp xếp nhà. Bấm một món bên dưới thì nhà chuyển sang do bạn đặt.", Tone::Soft);
    }

    if catalog.decor.is_empty() {
        f.note("Chưa có món trang trí nào trong danh mục.", Tone::Soft);
    }
    for (c, cat) in DecorCategory::ALL.into_iter().enumerate() {
        let mine: Vec<_> = catalog.decor.iter().filter(|d| d.category == cat).collect();
        if mine.is_empty() {
            continue;
        }
        let got = mine.iter().filter(|d| state.unlocked.contains(&d.id)).count();
        f.heading(format!("{} ({})", cat.name_vi(), fraction(got, mine.len())), c + 1);
        let tiles = mine
            .iter()
            .map(|d| {
                let id = DecorId(d.id);
                if state.unlocked.contains(&d.id) {
                    let placed = state.placed.iter().any(|p| p.decor == id);
                    let hint = if placed { format!("{}: đang đặt trong nhà. Bấm để cất đi.", d.name) } else { format!("{}: bấm để đặt vào nhà.", d.name) };
                    TileSpec { label: d.name.clone(), count: 0, worn: placed, icon: Icon::Frame, tint: tint(usize::from(d.id)), thumb: Some(Thumb::Decor(id)), act: Act::Do(PanelAction::PlaceDecor(id)), enabled: true, hint }
                } else {
                    TileSpec { label: d.name.clone(), count: 0, worn: false, icon: Icon::Frame, tint: tint(usize::from(d.id)), thumb: Some(Thumb::Decor(id)), act: Act::None, enabled: false, hint: format!("Chưa có. {}.", unlock_vi(d.unlock)) }
                }
            })
            .collect();
        f.grid(tiles);
    }
    f.finish()
}
