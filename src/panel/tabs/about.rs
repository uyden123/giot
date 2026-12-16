//! Panel tab "Giới thiệu" (docs/arch/architecture.md § Panel): version, update check and install, and where the config file is.

use super::{Act, Flow, Page, Tone};
use crate::panel::{PanelAction, PanelView};
use crate::update::UpdateStatus;

pub fn page(view: &PanelView<'_>) -> Page {
    let m = view.memory;
    let mut f = Flow::new();

    f.heading("Giọt", 0);
    f.line(format!("Phiên bản {}", view.version), Tone::Ink, true);
    f.note("Giọt là chú giọt nước chibi sống trên màn hình, nhắc bạn uống nước và chơi cùng bạn. Mọi thứ Giọt nhớ đều nằm trên máy của bạn.", Tone::Soft);
    f.line(format!("Quen nhau {} ngày, bạn đã uống {} ly", view.facts.days_known, m.cups.total), Tone::Ink, false);
    if view.facts.streak > 0 {
        f.line(format!("Đang đủ mục tiêu {} ngày liền", view.facts.streak), Tone::Soft, false);
    }

    f.heading("Cập nhật", 1);
    let (status, install): (String, Option<(&str, &str)>) = match view.update {
        UpdateStatus::Idle => ("Chưa kiểm tra lần nào trong lần mở này.".to_string(), None),
        UpdateStatus::Checking => ("Đang hỏi github.com có bản mới không...".to_string(), None),
        UpdateStatus::UpToDate => ("Bạn đang dùng bản mới nhất.".to_string(), None),
        UpdateStatus::Available { version } => (format!("Có bản mới {version}."), Some(("Tải về và cài", "Tải bản mới, kiểm tra rồi hỏi bạn trước khi khởi động lại"))),
        UpdateStatus::Downloading { percent } => (format!("Đang tải bản mới, được {percent}%."), None),
        UpdateStatus::ReadyToInstall { version } => (format!("Bản {version} đã tải và kiểm tra xong."), Some(("Khởi động lại để cài", "Giọt tắt, thay bản mới rồi mở lại"))),
        UpdateStatus::Failed(why) => (format!("Chưa được: {why}"), None),
    };
    f.line(status, if matches!(view.update, UpdateStatus::Failed(_)) { Tone::Red } else { Tone::Ink }, false);
    let busy = matches!(view.update, UpdateStatus::Checking | UpdateStatus::Downloading { .. });
    let mut row = vec![("Kiểm tra cập nhật".to_string(), "Hỏi github.com xem có bản mới không".to_string(), Act::Do(PanelAction::CheckUpdate), !busy)];
    if let Some((label, hint)) = install {
        row.push((label.to_string(), hint.to_string(), Act::Do(PanelAction::InstallUpdate), true));
    }
    f.buttons(row);
    f.note("Kiểm tra cập nhật là lúc duy nhất Giọt kết nối Internet, và chỉ tới github.com. Giọt không gửi gì về bạn.", Tone::Soft);

    f.heading("Tệp cấu hình", 2);
    f.note("Các mục dạng danh sách (ngày đi làm, ngày nghỉ, câu nhắc riêng...) sửa trong file. Ghi chú của bạn trong file được giữ nguyên khi lưu từ Cài đặt.", Tone::Soft);
    f.buttons(vec![("Mở file cấu hình".to_string(), "Mở config.toml bằng trình soạn thảo mặc định".to_string(), Act::Do(PanelAction::OpenConfigFile), true)]);
    f.finish()
}
