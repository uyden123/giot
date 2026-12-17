//! Panel tab "Nhiệm vụ" (docs/arch/architecture.md § Panel): today's quests, the weekly quest and the sticker book.

use super::{fraction, Act, Flow, Page, Tone, CONTENT_W};
use crate::panel::theme::{tint, Icon};
use crate::panel::{PanelAction, PanelView, Tab};
use crate::quests::ActiveQuest;
use crate::stickers::{StickerId, StickerSet};
use crate::tuning::{STICKERS_PER_SET, STICKER_COUNT};

const QUEST_H: f32 = 44.0;

fn quest_row(f: &mut Flow, view: &PanelView<'_>, q: &ActiveQuest, tone: usize) {
    let title = view.catalogs.quests.get(&q.id).map_or_else(|| "Nhiệm vụ của Giọt".to_string(), |d| d.title_for(q.target));
    f.icon_at(20.0, QUEST_H * 0.5 - 2.0, if q.done { Icon::Check } else { Icon::Star }, tint(tone), !q.done);
    f.text_at(44.0, title, Tone::Ink, 13.0, true, CONTENT_W - 44.0 - 70.0);
    if q.done {
        f.text_at(CONTENT_W - 62.0, "XONG", Tone::Red, 13.0, true, 60.0);
    }
    f.gap(19.0);
    f.bar(44.0, 250.0, q.progress as f32 / q.target.max(1) as f32, tone);
    f.text_at(304.0, fraction(q.progress.min(q.target) as usize, q.target as usize), Tone::Soft, 12.0, false, 70.0);
    f.gap(QUEST_H - 19.0);
}

pub fn page(view: &PanelView<'_>) -> Page {
    let m = view.memory;
    let mut f = Flow::new();

    f.heading("Nhiệm vụ hôm nay", 0);
    if !view.cfg.progress.quests {
        f.note("Nhiệm vụ đang tắt. Bật ở tab Cài đặt thì mỗi sáng Giọt sẽ giao ba việc nhỏ.", Tone::Soft);
        f.buttons(vec![("Tới Cài đặt".to_string(), "Mở các tùy chọn của Giọt".to_string(), Act::Goto(Tab::Settings), true)]);
    } else if m.quests.today.is_empty() {
        f.note("Sáng mai Giọt sẽ giao nhiệm vụ mới. Làm xong thì được dán sticker và nhận giọt sương.", Tone::Soft);
    } else {
        for (i, q) in m.quests.today.iter().enumerate() {
            quest_row(&mut f, view, q, i);
        }
        if m.quests.perfect_streak > 0 {
            f.line(format!("Làm xong cả ba việc {} ngày liền", m.quests.perfect_streak), Tone::Soft, false);
        }
    }
    if let Some(weekly) = &m.quests.weekly {
        f.heading("Nhiệm vụ cả tuần", 1);
        quest_row(&mut f, view, weekly, 1);
    }

    f.heading("Sổ sticker", 2);
    let owned = m.stickers.owned.len();
    let sets_done = StickerSet::ALL.iter().filter(|s| m.stickers.set_complete(**s)).count();
    f.line(format!("Đã dán {} sticker, trọn {} bộ", fraction(owned, STICKER_COUNT), sets_done), Tone::Ink, true);
    let packs: u32 = m.inventory.sticker_packs.iter().map(|(_, n)| n).sum();
    if packs > 0 {
        f.note(&format!("Bạn có {packs} gói sticker chưa mở. Mở ở tab Túi đồ."), Tone::Red);
    }
    let mut row = vec![("Mở cuốn sổ".to_string(), "Mở cuốn sổ sticker lớn trên màn hình".to_string(), Act::Do(PanelAction::OpenStickerBook), true)];
    if packs > 0 {
        row.push(("Mở gói".to_string(), "Sang Túi đồ để mở gói sticker".to_string(), Act::Goto(Tab::Inventory), true));
    }
    f.buttons(row);
    for (si, set) in StickerSet::ALL.iter().enumerate() {
        f.text_at(3.0, set.name_vi(), Tone::Ink, 13.0, true, 74.0);
        let got = m.stickers.count_in(*set);
        f.text_at(CONTENT_W - 44.0, fraction(got, STICKERS_PER_SET), Tone::Soft, 12.0, false, 44.0);
        let cells = (0..STICKERS_PER_SET)
            .map(|slot| {
                let id = StickerId((si * STICKERS_PER_SET + slot) as u8);
                let def = view.catalogs.stickers.get(id);
                let have = m.stickers.has(id);
                let hint = match (have, def) {
                    (true, Some(d)) => format!("{}: sticker bộ {}", d.name, set.name_vi().to_lowercase()),
                    (true, None) => format!("Sticker bộ {}", set.name_vi().to_lowercase()),
                    (false, Some(d)) => match d.earn {
                        Some(rule) => format!("Chưa có. {}.", super::unlock_vi(rule)),
                        None => "Chưa có. Nhận từ nhiệm vụ hoặc gói sticker.".to_string(),
                    },
                    (false, None) => "Chưa có. Nhận từ nhiệm vụ hoặc gói sticker.".to_string(),
                };
                (have, Icon::Star, tint(si), hint)
            })
            .collect();
        f.cell_row(80.0, cells, 24.0, 4.0);
    }
    f.finish()
}
