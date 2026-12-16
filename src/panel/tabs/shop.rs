//! Panel tab "Cửa hàng" (docs/arch/architecture.md § Panel): the balance, today's stock, the basics that are always for sale, and reward-only items with how to get them.

use super::{item_icon, item_label, Act, Flow, Page, Tone};
use crate::economy;
use crate::panel::theme::tint;
use crate::panel::{PanelAction, PanelView};
use crate::shop::{ShopEntry, Stock};

const ROW_H: f32 = 48.0;

pub fn page(view: &PanelView<'_>) -> Page {
    let m = view.memory;
    let mut f = Flow::new();

    f.heading("Giọt sương của bạn", 2);
    f.line(format!("Đang có {} giọt sương", m.wallet.dew), Tone::Ink, true);
    f.note("Giọt sương kiếm được khi uống nước, làm nhiệm vụ, chăm vườn và chơi trò chơi nhỏ. Mỗi ngày có một mức tối đa để không ai phải cày.", Tone::Soft);

    let stock = view.catalogs.shop.stock_for(view.now.date, &view.facts, m);
    let daily: Vec<&&ShopEntry> = stock.iter().filter(|e| e.stock == Stock::Daily).collect();
    let basic: Vec<&&ShopEntry> = stock.iter().filter(|e| e.stock == Stock::Basic).collect();
    f.heading("Hôm nay có", 0);
    if daily.is_empty() {
        f.note("Hôm nay chưa có món đổi mới. Mai ghé lại nha.", Tone::Soft);
    }
    for e in daily {
        sale_row(&mut f, view, e);
    }
    f.heading("Luôn có", 1);
    if basic.is_empty() {
        f.note("Chưa có món bán sẵn nào.", Tone::Soft);
    }
    for e in basic {
        sale_row(&mut f, view, e);
    }

    let rewards: Vec<&ShopEntry> = view.catalogs.shop.entries.iter().filter(|e| e.stock == Stock::RewardOnly).collect();
    if !rewards.is_empty() {
        f.heading("Chỉ nhận được qua thưởng", 2);
        for e in rewards {
            let owned = !e.item.is_consumable() && economy::has(m, e.item);
            f.icon_at(20.0, ROW_H * 0.5, item_icon(e.item), tint(0), !owned);
            f.text_at(44.0, item_label(e.item, view), Tone::Ink, 13.0, true, 270.0);
            f.gap(18.0);
            f.text_at(44.0, e.how.clone(), Tone::Soft, 12.0, false, 300.0);
            if owned {
                f.text_at(super::CONTENT_W - 70.0, "ĐÃ CÓ", Tone::Red, 12.0, true, 70.0);
            }
            f.gap(ROW_H - 18.0);
        }
    }
    f.finish()
}

fn sale_row(f: &mut Flow, view: &PanelView<'_>, e: &ShopEntry) {
    let m = view.memory;
    let name = item_label(e.item, view);
    let owned = !e.item.is_consumable() && economy::has(m, e.item);
    let bought = e.stock == Stock::Daily && m.inventory.bought_date == Some(view.now.date) && m.inventory.bought_today.contains(&e.item);
    let short = e.price.saturating_sub(m.wallet.dew);
    let (label, hint, enabled) = if owned {
        ("Đã có", format!("{name}: bạn có rồi."), false)
    } else if bought {
        ("Đã mua", format!("{name}: hôm nay mua rồi, mai có thể có món khác."), false)
    } else if short > 0 {
        ("Mua", format!("{name}: cần thêm {short} giọt sương."), false)
    } else {
        ("Mua", format!("Mua {name} với {} giọt sương. {}", e.price, e.how), true)
    };
    f.icon_at(20.0, ROW_H * 0.5, item_icon(e.item), tint(0), owned || bought);
    f.text_at(44.0, name, Tone::Ink, 13.0, true, 230.0);
    f.gap(18.0);
    f.text_at(44.0, e.how.clone(), Tone::Soft, 12.0, false, 250.0);
    f.gap(-18.0);
    let price_tone = if short > 0 && !owned && !bought { Tone::Red } else { Tone::Ink };
    f.text_at(292.0, format!("{} giọt", e.price), price_tone, 13.0, true, 60.0);
    f.widget_at(356.0, 10.0, 78.0, 28.0, super::WidgetKind::Button, label, hint, Act::Do(PanelAction::Buy(e.item)), enabled);
    f.gap(ROW_H);
}
