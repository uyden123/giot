//! Panel tab "Thành tựu" (docs/arch/architecture.md § Panel): achievements with how to earn them, and the little secrets Giọt hides.

use super::{fraction, Flow, Page, Tone, CONTENT_W};
use crate::achievement::Achievement;
use crate::easter::EasterEgg;
use crate::garden::PlantKind;
use crate::panel::theme::{tint, Icon};
use crate::panel::PanelView;

const ROW_H: f32 = 40.0;

pub fn page(view: &PanelView<'_>) -> Page {
    let c = &view.memory.collection;
    let mut f = Flow::new();

    f.heading(format!("Thành tựu ({})", fraction(c.achievements.len(), Achievement::ALL.len())), 0);
    f.note("Làm những việc nhỏ cùng Giọt là có thành tựu. Món nào có quà thì quà tự vào tủ đồ.", Tone::Soft);
    for (i, a) in Achievement::ALL.iter().enumerate() {
        let got = c.achievements.contains(a);
        f.icon_at(20.0, ROW_H * 0.5, Icon::Cup, tint(i), !got);
        f.text_at(44.0, a.title_vi(), if got { Tone::Ink } else { Tone::Soft }, 13.0, true, CONTENT_W - 44.0 - 60.0);
        if got {
            f.text_at(CONTENT_W - 44.0, "ĐẠT", Tone::Red, 13.0, true, 44.0);
        }
        f.gap(18.0);
        f.text_at(44.0, a.hint_vi(), Tone::Soft, 12.0, false, CONTENT_W - 50.0);
        f.gap(ROW_H - 18.0);
    }

    let found = c.eggs.len();
    f.heading(format!("Bí mật nhỏ ({})", fraction(found, EasterEgg::ALL.len())), 1);
    f.note("Giọt giấu những phản ứng riêng khi bạn làm điều lạ với nó. Ô sáng là đã tìm ra, rê chuột vào để xem cách làm.", Tone::Soft);
    let eggs = EasterEgg::ALL
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let on = c.eggs.contains(e);
            let hint = if on { format!("{}.", e.hint_vi()) } else { "Chưa tìm ra. Thử vài trò lạ với Giọt xem.".to_string() };
            (on, Icon::Sparkle, tint(i), hint)
        })
        .collect();
    f.cells(eggs, 30.0, 6.0);

    let secrets = &view.memory.garden.secrets;
    f.heading(format!("Cây bí mật ({})", fraction(secrets.len(), PlantKind::SECRET.len())), 2);
    let plants = PlantKind::SECRET
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let on = secrets.contains(p);
            let hint = if on { format!("{}: đã mọc trong vườn.", p.name_vi()) } else { "Một loại cây bí mật, chưa mọc lần nào.".to_string() };
            (on, Icon::Leaf, tint(i), hint)
        })
        .collect();
    f.cells(plants, 30.0, 6.0);
    f.finish()
}
