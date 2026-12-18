//! Panel tab "Hàng xóm" (docs/arch/architecture.md § Hàng xóm): the shared tree, then every coworker online with the teases,
//! the visit and the tree invitation.

use super::{fraction, Act, Flow, Page, Tone, CONTENT_W};
use crate::coworker::{CoworkerAct, TeaseKind};
use crate::garden::GardenStage;
use crate::panel::{PanelAction, PanelView, Tab};

const PLANT_H: f32 = 150.0;

pub fn stage_vi(stage: GardenStage) -> &'static str {
    match stage {
        GardenStage::Seed => "Mới gieo hạt",
        GardenStage::Sprout => "Nảy mầm",
        GardenStage::Sapling => "Cây con",
        GardenStage::Grown => "Lớn rồi",
        GardenStage::Bud => "Ra nụ",
        GardenStage::Flower => "Ra hoa",
        GardenStage::Fruit => "Có quả",
    }
}

fn tree_section(f: &mut Flow, view: &PanelView<'_>) {
    f.heading("Cây chung", 0);
    let c = &view.memory.coworker;
    let Some(tree) = &c.tree else {
        f.note("Chưa có cây chung. Rủ một đồng nghiệp ở dưới: mỗi ly nước của bất kỳ ai trong nhóm là một lần tưới, đủ 100 lần thì cả nhóm cùng hái rồi gieo cây mới.", Tone::Soft);
        return;
    };
    f.plant(tree.plant_now(), tree.growth(), tree.seed.wrapping_add(tree.seasons()), PLANT_H);
    let title = format!("Cây {} chung, mùa {}", tree.plant_now().name_vi(), tree.seasons() + 1);
    f.line(title, Tone::Ink, true);
    f.text_at(3.0, stage_vi(tree.stage()), Tone::Soft, 12.0, false, 110.0);
    let (into, need) = tree.progress();
    f.bar(118.0, 220.0, into as f32 / need.max(1) as f32, 1);
    let left = need - into;
    let next = if tree.stage() == GardenStage::Fruit { format!("{left} lần nữa là hái") } else { format!("{left} lần tưới nữa") };
    f.text_at(348.0, next, Tone::Soft, 12.0, false, CONTENT_W - 348.0);
    f.gap(24.0);
    let most = tree.members.iter().map(|m| m.waterings).max().unwrap_or(1).max(1);
    for (i, m) in tree.members.iter().enumerate() {
        f.text_at(3.0, m.nick.clone(), Tone::Ink, 13.0, false, 120.0);
        f.gap(3.0);
        f.bar(130.0, 210.0, m.waterings as f32 / most as f32, i);
        f.text_at(350.0, fraction(m.waterings as usize, tree.total() as usize), Tone::Soft, 12.0, false, CONTENT_W - 350.0);
        f.gap(19.0);
    }
    if c.tree_harvests > 0 {
        f.note(&format!("Cả nhóm đã cùng nhau hái {} mùa.", c.tree_harvests), Tone::Soft);
    }
    if !c.invited.is_empty() {
        f.note(&format!("Đang chờ gật đầu: {}", c.invited.join(", ")), Tone::Soft);
    }
    let leave = if view.coworkers.leave_armed { "Bấm lần nữa để rời" } else { "Rời cây chung" };
    f.buttons(vec![(leave.to_string(), "Bỏ cây này (bấm hai lần). Phần nước đã tưới vẫn còn ở máy các bạn kia.".to_string(), Act::Do(PanelAction::Coworker(CoworkerAct::LeaveTree)), true)]);
}

pub fn page(view: &PanelView<'_>) -> Page {
    let mut f = Flow::new();
    let cw = &view.coworkers;
    tree_section(&mut f, view);

    f.heading("Đồng nghiệp đang online", 1);
    if !cw.lan_on {
        f.neighbors_picture();
        f.note("Bật \"Sang nhà hàng xóm (LAN)\" và đặt Nickname trong Cài đặt để trêu, sang chơi và trồng cây chung với đồng nghiệp cùng mạng.", Tone::Soft);
        f.buttons(vec![("Tới Cài đặt".to_string(), "Mở các tùy chọn của Giọt".to_string(), Act::Goto(Tab::Settings), true)]);
        return f.finish();
    }
    if !cw.ready {
        f.note("Ngoài giờ làm Giọt nghỉ, không nói chuyện với hàng xóm. Vào giờ làm sẽ thấy lại.", Tone::Soft);
        return f.finish();
    }
    if cw.neighbors.is_empty() {
        f.neighbors_picture();
        f.note("Chưa thấy ai cùng mã phòng. Đồng nghiệp cần bật LAN, cùng Mã phòng, và dùng Giọt 0.2.0 trở lên (trêu và cây chung cần cả hai bên dùng 0.3.1 trở lên).", Tone::Soft);
        recent_section(&mut f, cw);
        return f.finish();
    }
    if let Some(host) = &cw.away {
        f.note(&format!("Giọt đang ở chỗ {host}, lát về."), Tone::Red);
    }
    let has_tree = view.memory.coworker.tree.as_ref();
    for (nick, cups, goal) in &cw.neighbors {
        f.text_at(3.0, nick.clone(), Tone::Ink, 13.0, true, 240.0);
        f.text_at(250.0, format!("{} ly hôm nay", fraction(*cups as usize, *goal as usize)), Tone::Soft, 12.0, false, CONTENT_W - 250.0);
        f.gap(22.0);
        let teases = TeaseKind::ALL
            .iter()
            .map(|k| (k.label_vi().to_string(), format!("{} {nick}: Giọt bên đó sẽ hiện ra phản ứng", k.label_vi()), Act::Do(PanelAction::Coworker(CoworkerAct::Tease { to: nick.clone(), kind: *k })), true))
            .collect();
        f.buttons(teases);
        let in_tree = has_tree.is_some_and(|t| t.has(nick));
        f.buttons(vec![
            ("Sang chơi".to_string(), format!("Giọt sang màn hình của {nick} chơi một lúc rồi về"), Act::Do(PanelAction::Coworker(CoworkerAct::Visit { to: nick.clone() })), cw.away.is_none()),
            (
                if in_tree { "Đang trồng chung".to_string() } else { "Rủ trồng cây chung".to_string() },
                format!("Mời {nick} cùng nuôi cây chung"),
                Act::Do(PanelAction::Coworker(CoworkerAct::InviteTree { to: nick.clone() })),
                !in_tree,
            ),
        ]);
    }
    f.note("Hàng xóm nhận được sau vài giây (bên kia còn bản cũ thì tới nửa phút). Mỗi người chỉ bị trêu vài lần mỗi mười phút.", Tone::Soft);
    recent_section(&mut f, cw);
    f.finish()
}

/// What was sent and received lately, and what waits for Giọt to be free.
fn recent_section(f: &mut Flow, cw: &crate::panel::CoworkerView) {
    if cw.recent.is_empty() && cw.waiting == 0 {
        return;
    }
    f.heading("Gần đây", 2);
    if cw.waiting > 0 {
        f.note(&format!("{} việc đang chờ Giọt rảnh để hiện ra (không hiện khi máy khóa, đang tạm dừng, đang tập trung Pomodoro, có app toàn màn hình hoặc sắp tới giờ nhắc).", cw.waiting), Tone::Soft);
    }
    for line in &cw.recent {
        f.line(line.clone(), Tone::Ink, false);
    }
}
