//! Panel tab "Cài đặt" (docs/arch/architecture.md § Panel): every config key as a toggle, stepper, time picker, text field or choice, each with a line saying what it does.
//! Edits are kept in `Panel::edits` until "Lưu thay đổi"; `apply_part` is the one place a click on a control becomes a new value.

use super::{Act, Flow, Page, Tone, CONTENT_W};
use crate::panel::widgets::{Part, WidgetKind};
use crate::panel::{Panel, PanelAction, PanelView};
use crate::settings::{clamp, read, Field, FieldKind, SettingValue, FIELDS};

const ROW_H: f32 = 48.0;
const CONTROL_H: f32 = 28.0;

fn section_title(section: &str) -> &'static str {
    match section {
        "schedule" => "Giờ giấc",
        "behavior" => "Cách Giọt cư xử",
        "character" => "Giọt và skin",
        "garden" => "Chậu cây",
        "lan" => "Sang nhà hàng xóm (LAN)",
        "progress" => "Nhiệm vụ và nhật ký",
        "facts" => "Bạn có biết?",
        "house" => "Ngôi nhà nhỏ",
        "pomodoro" => "Pomodoro",
        "pet" => "Chế độ thú cưng",
        "machine" => "Nhận xét về máy",
        "ui" => "Giao diện",
        "update" => "Cập nhật",
        _ => "Câu nhắc riêng",
    }
}

fn choice_labels(field: &Field, options: &[&str]) -> String {
    match (field.section, field.key) {
        ("garden", "corner") => "Gần đồng hồ|Xa đồng hồ".to_string(),
        _ => options.join("|"),
    }
}

/// The value shown for a field: the pending edit if there is one, else the loaded config.
pub fn current(view: &PanelView<'_>, edits: &[(usize, SettingValue)], index: usize) -> Option<SettingValue> {
    edits.iter().find(|(i, _)| *i == index).map(|(_, v)| v.clone()).or_else(|| read(view.cfg, &FIELDS[index]))
}

/// Stores `value` as the pending edit of field `index`, or drops the edit when it equals what is loaded.
pub fn set_edit(view: &PanelView<'_>, edits: &mut Vec<(usize, SettingValue)>, index: usize, value: SettingValue) {
    edits.retain(|(i, _)| *i != index);
    if read(view.cfg, &FIELDS[index]).as_ref() != Some(&value) {
        edits.push((index, value));
    }
}

/// What a click on `part` of a control does to its value; `None` when nothing changes.
pub fn apply_part(field: &Field, value: &SettingValue, part: Part) -> Option<SettingValue> {
    match (field.kind, value, part) {
        (FieldKind::Toggle, SettingValue::Bool(b), Part::Whole) => Some(SettingValue::Bool(!b)),
        (FieldKind::Int { min, max, step }, SettingValue::Int(v), Part::Dec | Part::Inc) => {
            let dec = part == Part::Dec;
            let moved = clamp(field, SettingValue::Int(if dec { v - step } else { v + step }))?;
            let SettingValue::Int(n) = moved else { return None };
            let stuck = if dec { n >= *v } else { n <= *v };
            Some(SettingValue::Int(if stuck { if dec { min } else { max } } else { n })).filter(|n| n != value)
        }
        (FieldKind::Float { min, max, step }, SettingValue::Float(v), Part::Dec | Part::Inc) => {
            let ticks = (v / step).round() + if part == Part::Dec { -1.0 } else { 1.0 };
            let n = ((ticks * step * 100.0).round() / 100.0).clamp(min, max);
            Some(SettingValue::Float(n)).filter(|n| n != value)
        }
        (FieldKind::Time, SettingValue::Time(t), Part::HourDec | Part::HourInc | Part::MinDec | Part::MinInc) => {
            let (h, m) = (i32::from(*t / 60), i32::from(*t % 60));
            let (h, m) = match part {
                Part::HourDec => ((h + 23) % 24, m),
                Part::HourInc => ((h + 1) % 24, m),
                Part::MinDec => (h, (m + 55) % 60),
                _ => (h, (m + 5) % 60),
            };
            Some(SettingValue::Time((h * 60 + m) as u16))
        }
        (FieldKind::Choice { .. }, SettingValue::Choice(c), Part::Pick(i)) => Some(SettingValue::Choice(i)).filter(|n| n != &SettingValue::Choice(*c)),
        _ => None,
    }
}

pub fn page(view: &PanelView<'_>, panel: &Panel) -> Page {
    let mut f = Flow::new();
    let n = panel.edits.len();

    f.heading("Cài đặt của Giọt", 2);
    let save_hint = if n == 0 { "Chưa sửa gì nên chưa có gì để lưu" } else { "Ghi vào config.toml, giữ nguyên ghi chú của bạn, rồi áp dụng ngay" };
    f.buttons(vec![
        (if n == 0 { "Lưu".to_string() } else { format!("Lưu ({n})") }, save_hint.to_string(), Act::Do(PanelAction::SaveSettings(panel.edits.clone())), n > 0),
        ("Bỏ sửa".to_string(), "Quay về giá trị đang dùng".to_string(), Act::DiscardEdits, n > 0),
        ("Mở file".to_string(), "Mở config.toml, nơi sửa các mục dạng danh sách".to_string(), Act::Do(PanelAction::OpenConfigFile), true),
    ]);
    if n > 0 {
        f.note(&format!("Có {n} thay đổi chưa lưu (chữ đỏ). Đóng sổ mà chưa bấm Lưu thì các thay đổi này sẽ mất."), Tone::Red);
    } else {
        f.note("Bấm - và + để chỉnh số, bấm ô BẬT hoặc TẮT để đổi. Chỉnh xong bấm Lưu.", Tone::Soft);
    }
    f.pin();

    let mut last_section = "";
    for (index, field) in FIELDS.iter().enumerate() {
        if field.section != last_section {
            last_section = field.section;
            f.heading(section_title(field.section), index % 3);
        }
        let edited = panel.edits.iter().any(|(i, _)| *i == index);
        f.text_at_dy(7.0, 3.0, field.label_vi, if edited { Tone::Red } else { Tone::Ink }, 13.0, true, 232.0);
        let focused = panel.focus_field == Some(index);
        let value = current(view, &panel.edits, index);
        let (w, kind, label): (f32, WidgetKind, String) = match (field.kind, value) {
            (FieldKind::Toggle, Some(SettingValue::Bool(on))) => (58.0, WidgetKind::Toggle { on }, String::new()),
            (FieldKind::Int { min, max, .. }, Some(SettingValue::Int(v))) => (128.0, WidgetKind::Stepper { value: v, min, max }, v.to_string()),
            (FieldKind::Float { min, max, step }, Some(SettingValue::Float(v))) => {
                let scaled = |x: f32| (x / step).round() as i64;
                (128.0, WidgetKind::Stepper { value: scaled(v), min: scaled(min), max: scaled(max) }, format!("{v:.1}"))
            }
            (FieldKind::Time, Some(SettingValue::Time(t))) => (156.0, WidgetKind::TimePicker { minutes: t }, String::new()),
            (FieldKind::Text { .. }, Some(SettingValue::Text(s))) => (196.0, WidgetKind::TextField { focused, caret: focused.then_some(panel.caret) }, s),
            (FieldKind::Choice { options }, Some(SettingValue::Choice(i))) => (196.0, WidgetKind::Choice { selected: i, count: options.len() }, choice_labels(field, options)),
            _ => {
                f.widget_at(CONTENT_W - 110.0, 0.0, 110.0, CONTROL_H, WidgetKind::Button, "Sửa trong file", field.hint_vi, Act::Do(PanelAction::OpenConfigFile), true);
                f.gap(CONTROL_H + 1.0);
                f.text_at(3.0, field.hint_vi, Tone::Soft, 12.0, false, CONTENT_W - 6.0);
                f.gap(ROW_H - CONTROL_H - 1.0);
                continue;
            }
        };
        f.widget_at(CONTENT_W - w, 0.0, w, CONTROL_H, kind, label, field.hint_vi, Act::Field(index), true);
        f.gap(CONTROL_H + 1.0);
        f.text_at(3.0, field.hint_vi, Tone::Soft, 12.0, false, CONTENT_W - 6.0);
        f.gap(ROW_H - CONTROL_H - 1.0);
    }
    f.finish()
}
