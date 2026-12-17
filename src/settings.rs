//! The settings editor's field table (docs/arch/architecture.md § Panel, tab "Cài đặt"): every `config.toml` key with its section, label, and editor kind.
//! `FIELDS` is the single list the panel renders and `config_edit` writes; a test pins it to the keys of `assets/config_default.toml`, so adding a key without a row fails.
//! Lists (`work_days`, `skip_dates`, `entrances`, `peers`, `muted_topics`, `custom`) are shown read-only with an "Mở file cấu hình" button: editing them in place needs no new widget.

use crate::config::{Config, GardenCorner, LanConfig};
use crate::lan::sanitize_text;
use crate::time::TimeOfDay;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldKind {
    Toggle,
    Int { min: i64, max: i64, step: i64 },
    Float { min: f32, max: f32, step: f32 },
    /// HH:MM.
    Time,
    Text { max_chars: usize },
    Choice { options: &'static [&'static str] },
    /// Read-only here; edited in the file.
    List,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub section: &'static str,
    pub key: &'static str,
    pub label_vi: &'static str,
    /// One line shown when the row is hovered: what the setting does.
    pub hint_vi: &'static str,
    pub kind: FieldKind,
}

/// An edited or read value. `Time` is minutes since midnight, `Choice` an index into `options`.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingValue {
    Bool(bool),
    Int(i64),
    Float(f32),
    Time(u16),
    Text(String),
    Choice(usize),
}

pub static FIELDS: &[Field] = &[
    Field { section: "schedule", key: "start", label_vi: "Giờ bắt đầu làm", hint_vi: "Từ giờ này Giọt bắt đầu nhắc uống nước", kind: FieldKind::Time },
    Field { section: "schedule", key: "end", label_vi: "Giờ tan làm", hint_vi: "Sau giờ này Giọt nghỉ, không nhắc nữa", kind: FieldKind::Time },
    Field { section: "schedule", key: "lunch_start", label_vi: "Giờ nghỉ trưa bắt đầu", hint_vi: "Trong giờ nghỉ trưa Giọt không nhắc", kind: FieldKind::Time },
    Field { section: "schedule", key: "lunch_end", label_vi: "Giờ nghỉ trưa kết thúc", hint_vi: "Hết giờ nghỉ trưa Giọt nhắc lại như thường", kind: FieldKind::Time },
    Field { section: "schedule", key: "interval_minutes", label_vi: "Nhắc mỗi (phút)", hint_vi: "Khoảng cách giữa hai lần nhắc", kind: FieldKind::Int { min: 5, max: 240, step: 5 } },
    Field { section: "schedule", key: "jitter_minutes", label_vi: "Lệch ngẫu nhiên (phút)", hint_vi: "Lệch cộng trừ chừng này phút cho đỡ đều đều", kind: FieldKind::Int { min: 0, max: 120, step: 1 } },
    Field { section: "schedule", key: "daily_goal_cups", label_vi: "Mục tiêu mỗi ngày (ly)", hint_vi: "Số ly nước bạn muốn uống mỗi ngày", kind: FieldKind::Int { min: 1, max: 30, step: 1 } },
    Field { section: "schedule", key: "work_days", label_vi: "Ngày làm việc", hint_vi: "Sửa trong file cấu hình", kind: FieldKind::List },
    Field { section: "schedule", key: "skip_dates", label_vi: "Ngày nghỉ riêng", hint_vi: "Ngày lễ Giọt không nhắc, sửa trong file", kind: FieldKind::List },
    Field { section: "behavior", key: "ignore_timeout_seconds", label_vi: "Chờ trả lời (giây)", hint_vi: "Chừng này giây không ai đụng tới thì Giọt dỗi rút đi", kind: FieldKind::Int { min: 5, max: 300, step: 5 } },
    Field { section: "behavior", key: "nag_retry_minutes", label_vi: "Nhắc lại sau (phút)", hint_vi: "Bị lơ thì Giọt nhắc lại sau chừng này phút", kind: FieldKind::Int { min: 1, max: 120, step: 1 } },
    Field { section: "behavior", key: "max_nags", label_vi: "Số lần nhắc lại tối đa", hint_vi: "Nhắc lại tối đa mấy lần rồi im tới chu kỳ sau", kind: FieldKind::Int { min: 0, max: 5, step: 1 } },
    Field { section: "behavior", key: "idle_reset_minutes", label_vi: "Coi là vắng mặt sau (phút)", hint_vi: "Không đụng chuột, phím chừng này phút là bạn đang nghỉ", kind: FieldKind::Int { min: 1, max: 120, step: 1 } },
    Field { section: "behavior", key: "sitting_alert_minutes", label_vi: "Nhắc đứng dậy sau (phút, 0 là tắt)", hint_vi: "Ngồi liền chừng này phút Giọt rủ vươn vai, 0 là tắt", kind: FieldKind::Int { min: 0, max: 480, step: 5 } },
    Field { section: "behavior", key: "respect_fullscreen", label_vi: "Nhường màn hình toàn màn hình", hint_vi: "Không hiện khi trình chiếu, xem phim hay chơi game", kind: FieldKind::Toggle },
    Field { section: "behavior", key: "ambient_moments", label_vi: "Giọt ló ra chơi", hint_vi: "Thỉnh thoảng Giọt ló ra chơi một mình", kind: FieldKind::Toggle },
    Field { section: "behavior", key: "app_reactions", label_vi: "Phản ứng theo loại ứng dụng", hint_vi: "Giọt bình luận theo app đang mở, chỉ đọc tên process", kind: FieldKind::Toggle },
    Field { section: "behavior", key: "sound", label_vi: "Âm thanh", hint_vi: "Tiếng bloop nhẹ khi Giọt xuất hiện", kind: FieldKind::Toggle },
    Field { section: "behavior", key: "fps", label_vi: "Khung hình mỗi giây", hint_vi: "Càng cao càng mượt nhưng tốn CPU hơn", kind: FieldKind::Int { min: 30, max: 100, step: 5 } },
    Field { section: "behavior", key: "ambient_per_day", label_vi: "Lần ló ra mỗi ngày", hint_vi: "Số lần Giọt ló ra chơi mỗi ngày làm việc", kind: FieldKind::Int { min: 0, max: 8, step: 1 } },
    Field { section: "behavior", key: "minigames", label_vi: "Trò chơi nhỏ", hint_vi: "Cho phép chơi trò chơi nhỏ qua menu khay", kind: FieldKind::Toggle },
    Field { section: "behavior", key: "minigame_invites", label_vi: "Giọt tự rủ chơi", hint_vi: "Giọt tự rủ chơi, cần bật trò chơi nhỏ", kind: FieldKind::Toggle },
    Field { section: "behavior", key: "performances", label_vi: "Biểu diễn", hint_vi: "Giọt thỉnh thoảng biểu diễn ảo thuật, moonwalk", kind: FieldKind::Toggle },
    Field { section: "character", key: "skin", label_vi: "Skin PNG (tên thư mục)", hint_vi: "Tên thư mục skin PNG của bạn, giot là Giọt vẽ bằng code", kind: FieldKind::Text { max_chars: 20 } },
    Field { section: "character", key: "scale", label_vi: "Kích thước Giọt", hint_vi: "Phóng to hay thu nhỏ Giọt, 1.0 là chuẩn", kind: FieldKind::Float { min: 0.5, max: 3.0, step: 0.1 } },
    Field { section: "character", key: "entrances", label_vi: "Kiểu xuất hiện", hint_vi: "Các kiểu Giọt xuất hiện, sửa trong file", kind: FieldKind::List },
    Field { section: "character", key: "user_title", label_vi: "Giọt gọi bạn là", hint_vi: "Cách Giọt gọi bạn, để trống thì Giọt hỏi lại", kind: FieldKind::Text { max_chars: 20 } },
    Field { section: "character", key: "side_characters", label_vi: "Bạn bè của Giọt ghé chơi", hint_vi: "Trà Sữa, Cục Đá, Mây Mẹ và bạn bè ghé chơi", kind: FieldKind::Toggle },
    Field { section: "garden", key: "enabled", label_vi: "Chậu cây", hint_vi: "Chậu cây của Giọt, mỗi ly nước là một lần tưới", kind: FieldKind::Toggle },
    Field { section: "garden", key: "corner", label_vi: "Góc đặt chậu", hint_vi: "Chậu đặt gần hay xa góc đồng hồ", kind: FieldKind::Choice { options: &["near_clock", "far_from_clock"] } },
    Field { section: "garden", key: "scale", label_vi: "Kích thước chậu", hint_vi: "Độ lớn của chậu cây", kind: FieldKind::Float { min: 0.8, max: 2.5, step: 0.1 } },
    Field { section: "lan", key: "enabled", label_vi: "Sang nhà hàng xóm (LAN)", hint_vi: "Sang chơi nhà đồng nghiệp cùng mạng nội bộ, mặc định tắt", kind: FieldKind::Toggle },
    Field { section: "lan", key: "nickname", label_vi: "Nickname", hint_vi: "Tên hiện cho hàng xóm, bắt buộc khi bật LAN", kind: FieldKind::Text { max_chars: 20 } },
    Field { section: "lan", key: "room", label_vi: "Mã phòng", hint_vi: "Chỉ máy cùng mã phòng mới thấy nhau", kind: FieldKind::Text { max_chars: 32 } },
    Field { section: "lan", key: "port", label_vi: "Cổng UDP", hint_vi: "Cổng UDP, ít khi cần đổi", kind: FieldKind::Int { min: 1024, max: 65535, step: 1 } },
    Field { section: "lan", key: "peers", label_vi: "IP đồng nghiệp tự điền", hint_vi: "IP đồng nghiệp tự điền, sửa trong file", kind: FieldKind::List },
    Field { section: "progress", key: "quests", label_vi: "Nhiệm vụ mỗi ngày", hint_vi: "Mỗi sáng Giọt giao nhiệm vụ nhỏ, xong được sticker", kind: FieldKind::Toggle },
    Field { section: "progress", key: "diary", label_vi: "Nhật ký tuần", hint_vi: "Chiều thứ Sáu Giọt đưa tờ nhật ký tuần", kind: FieldKind::Toggle },
    Field { section: "facts", key: "enabled", label_vi: "Bạn có biết?", hint_vi: "Giọt kể chuyện hay, thêm bằng menu khay", kind: FieldKind::Toggle },
    Field { section: "facts", key: "per_day", label_vi: "Chuyện hay mỗi ngày", hint_vi: "Số chuyện Giọt tự kể mỗi ngày làm việc", kind: FieldKind::Int { min: 0, max: 12, step: 1 } },
    Field { section: "facts", key: "muted_topics", label_vi: "Chủ đề không nghe", hint_vi: "Chủ đề không muốn nghe, sửa trong file", kind: FieldKind::List },
    Field { section: "house", key: "enabled", label_vi: "Ngôi nhà nhỏ", hint_vi: "Ngôi nhà nhỏ cạnh chậu cây", kind: FieldKind::Toggle },
    Field { section: "house", key: "occupant", label_vi: "Giọt vẫy tay, ngủ trưa trong nhà", hint_vi: "Giọt thỉnh thoảng vẫy tay ở cửa sổ hoặc ngủ trưa", kind: FieldKind::Toggle },
    Field { section: "pomodoro", key: "focus_minutes", label_vi: "Tập trung (phút)", hint_vi: "Một vòng tập trung kéo dài bao lâu", kind: FieldKind::Int { min: 5, max: 90, step: 5 } },
    Field { section: "pomodoro", key: "short_break_minutes", label_vi: "Nghỉ ngắn (phút)", hint_vi: "Nghỉ ngắn giữa các vòng", kind: FieldKind::Int { min: 1, max: 30, step: 1 } },
    Field { section: "pomodoro", key: "long_break_minutes", label_vi: "Nghỉ dài (phút)", hint_vi: "Nghỉ dài sau một chuỗi vòng", kind: FieldKind::Int { min: 5, max: 60, step: 5 } },
    Field { section: "pomodoro", key: "rounds_before_long", label_vi: "Vòng trước khi nghỉ dài", hint_vi: "Sau chừng này vòng thì nghỉ dài", kind: FieldKind::Int { min: 2, max: 8, step: 1 } },
    Field { section: "pomodoro", key: "auto_next", label_vi: "Tự sang vòng sau", hint_vi: "Tự bắt đầu vòng tập trung kế tiếp", kind: FieldKind::Toggle },
    Field { section: "pet", key: "enabled", label_vi: "Chế độ thú cưng", hint_vi: "Giọt mini đi dạo trên thanh taskbar, tốn thêm chút CPU", kind: FieldKind::Toggle },
    Field { section: "pet", key: "fps", label_vi: "Khung hình thú cưng", hint_vi: "Khung hình mỗi giây của Giọt mini", kind: FieldKind::Int { min: 5, max: 30, step: 1 } },
    Field { section: "pet", key: "size", label_vi: "Kích thước thú cưng", hint_vi: "Kích thước Giọt mini so với Giọt thường", kind: FieldKind::Float { min: 0.3, max: 1.0, step: 0.1 } },
    Field { section: "machine", key: "reactions", label_vi: "Nhận xét về máy", hint_vi: "Giọt nhận xét về pin, máy chạy lâu, nhiều màn hình", kind: FieldKind::Toggle },
    Field { section: "machine", key: "battery_low_percent", label_vi: "Pin yếu dưới (%)", hint_vi: "Pin dưới mức này Giọt báo yếu", kind: FieldKind::Int { min: 5, max: 50, step: 5 } },
    Field { section: "machine", key: "long_uptime_hours", label_vi: "Máy chạy lâu sau (giờ)", hint_vi: "Máy bật liên tục chừng này giờ Giọt nhắc nghỉ", kind: FieldKind::Int { min: 12, max: 720, step: 12 } },
    Field { section: "machine", key: "many_monitors", label_vi: "Nhiều màn hình từ", hint_vi: "Từ chừng này màn hình Giọt thấy ngợp", kind: FieldKind::Int { min: 2, max: 8, step: 1 } },
    Field { section: "ui", key: "handle", label_vi: "Tab giọt nước ở góc", hint_vi: "Tab giọt nước ở mép phải để mở sổ tay; chuột phải vào tab để cất nhanh", kind: FieldKind::Toggle },
    Field { section: "update", key: "auto_check", label_vi: "Tự kiểm tra cập nhật", hint_vi: "Tối đa mỗi tuần một lần, chỉ tới github.com", kind: FieldKind::Toggle },
    Field { section: "lines", key: "custom", label_vi: "Câu nhắc riêng", hint_vi: "Câu nhắc riêng của bạn, sửa trong file", kind: FieldKind::List },
];

/// The current value of `field` in `cfg`; `None` for `List` fields.
pub fn read(cfg: &Config, field: &Field) -> Option<SettingValue> {
    use SettingValue::{Bool, Choice, Float, Int, Text, Time};
    let int = |v: u32| Some(Int(i64::from(v)));
    let time = |t: TimeOfDay| Some(Time(t.0));
    match (field.section, field.key) {
        ("schedule", "start") => time(cfg.schedule.start),
        ("schedule", "end") => time(cfg.schedule.end),
        ("schedule", "lunch_start") => time(cfg.schedule.lunch_start),
        ("schedule", "lunch_end") => time(cfg.schedule.lunch_end),
        ("schedule", "interval_minutes") => int(cfg.schedule.interval_minutes),
        ("schedule", "jitter_minutes") => int(cfg.schedule.jitter_minutes),
        ("schedule", "daily_goal_cups") => int(cfg.schedule.daily_goal_cups),
        ("behavior", "ignore_timeout_seconds") => int(cfg.behavior.ignore_timeout_seconds),
        ("behavior", "nag_retry_minutes") => int(cfg.behavior.nag_retry_minutes),
        ("behavior", "max_nags") => int(cfg.behavior.max_nags),
        ("behavior", "idle_reset_minutes") => int(cfg.behavior.idle_reset_minutes),
        ("behavior", "sitting_alert_minutes") => int(cfg.behavior.sitting_alert_minutes),
        ("behavior", "respect_fullscreen") => Some(Bool(cfg.behavior.respect_fullscreen)),
        ("behavior", "ambient_moments") => Some(Bool(cfg.behavior.ambient_moments)),
        ("behavior", "app_reactions") => Some(Bool(cfg.behavior.app_reactions)),
        ("behavior", "sound") => Some(Bool(cfg.behavior.sound)),
        ("behavior", "fps") => int(cfg.behavior.fps),
        ("behavior", "ambient_per_day") => int(cfg.behavior.ambient_per_day),
        ("behavior", "minigames") => Some(Bool(cfg.behavior.minigames)),
        ("behavior", "minigame_invites") => Some(Bool(cfg.behavior.minigame_invites)),
        ("behavior", "performances") => Some(Bool(cfg.behavior.performances)),
        ("character", "skin") => Some(Text(cfg.character.skin.clone())),
        ("character", "scale") => Some(Float(cfg.character.scale)),
        ("character", "user_title") => Some(Text(cfg.character.user_title.clone())),
        ("character", "side_characters") => Some(Bool(cfg.character.side_characters)),
        ("garden", "enabled") => Some(Bool(cfg.garden.enabled)),
        ("garden", "corner") => Some(Choice(usize::from(cfg.garden.corner == GardenCorner::FarFromClock))),
        ("garden", "scale") => Some(Float(cfg.garden.scale)),
        ("lan", "enabled") => Some(Bool(cfg.lan.enabled)),
        ("lan", "nickname") => Some(Text(cfg.lan.nickname.clone())),
        ("lan", "room") => Some(Text(cfg.lan.room.clone())),
        ("lan", "port") => Some(Int(i64::from(cfg.lan.port))),
        ("progress", "quests") => Some(Bool(cfg.progress.quests)),
        ("progress", "diary") => Some(Bool(cfg.progress.diary)),
        ("facts", "enabled") => Some(Bool(cfg.facts.enabled)),
        ("facts", "per_day") => int(cfg.facts.per_day),
        ("house", "enabled") => Some(Bool(cfg.house.enabled)),
        ("house", "occupant") => Some(Bool(cfg.house.occupant)),
        ("pomodoro", "focus_minutes") => int(cfg.pomodoro.focus_minutes),
        ("pomodoro", "short_break_minutes") => int(cfg.pomodoro.short_break_minutes),
        ("pomodoro", "long_break_minutes") => int(cfg.pomodoro.long_break_minutes),
        ("pomodoro", "rounds_before_long") => int(cfg.pomodoro.rounds_before_long),
        ("pomodoro", "auto_next") => Some(Bool(cfg.pomodoro.auto_next)),
        ("pet", "enabled") => Some(Bool(cfg.pet.enabled)),
        ("pet", "fps") => int(cfg.pet.fps),
        ("pet", "size") => Some(Float(cfg.pet.size)),
        ("machine", "reactions") => Some(Bool(cfg.machine.reactions)),
        ("machine", "battery_low_percent") => Some(Int(i64::from(cfg.machine.battery_low_percent))),
        ("machine", "long_uptime_hours") => int(cfg.machine.long_uptime_hours),
        ("machine", "many_monitors") => Some(Int(i64::from(cfg.machine.many_monitors))),
        ("ui", "handle") => Some(Bool(cfg.ui.handle)),
        ("update", "auto_check") => Some(Bool(cfg.update.auto_check)),
        _ => None,
    }
}

/// Clamps `value` into the field's range / length (the same bounds `Config::sanitized` applies), `None` when the kind does not match.
pub fn clamp(field: &Field, value: SettingValue) -> Option<SettingValue> {
    use SettingValue::{Bool, Choice, Float, Int, Text, Time};
    match (field.kind, value) {
        (FieldKind::Toggle, Bool(b)) => Some(Bool(b)),
        (FieldKind::Int { min, .. }, Int(v)) if field.key == "port" && v < min => Some(Int(i64::from(LanConfig::default().port))),
        (FieldKind::Int { min, max, .. }, Int(v)) => {
            let v = v.clamp(min, max);
            let off_or_floor = field.key == "sitting_alert_minutes" && v != 0;
            Some(Int(if off_or_floor { v.max(SITTING_ALERT_FLOOR) } else { v }))
        }
        (FieldKind::Float { min, max, .. }, Float(v)) if v.is_finite() => Some(Float(v.clamp(min, max))),
        (FieldKind::Time, Time(m)) => Some(Time(m.min(MINUTES_PER_DAY - 1))),
        (FieldKind::Text { max_chars }, Text(s)) => {
            let plain: String = s.chars().filter(|c| !matches!(c, '"' | '\\')).collect();
            Some(Text(sanitize_text(&plain, max_chars).unwrap_or_default()))
        }
        (FieldKind::Choice { options }, Choice(i)) => Some(Choice(i.min(options.len().saturating_sub(1)))),
        _ => None,
    }
}

/// `Config::sanitized` raises any non-zero sitting alert to this many minutes.
const SITTING_ALERT_FLOOR: i64 = 15;
const MINUTES_PER_DAY: u16 = 1440;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DEFAULT_TEMPLATE;

    #[test]
    fn the_table_has_unique_keys() {
        let mut keys: Vec<(&str, &str)> = FIELDS.iter().map(|f| (f.section, f.key)).collect();
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), n);
    }

    #[test]
    fn the_table_is_pinned_to_the_template_keys() {
        let doc: toml::Table = DEFAULT_TEMPLATE.parse().expect("template parses");
        let mut template: Vec<(String, String)> = doc
            .iter()
            .flat_map(|(section, body)| body.as_table().into_iter().flat_map(move |t| t.keys().map(move |k| (section.clone(), k.clone()))))
            .collect();
        let mut table: Vec<(String, String)> = FIELDS.iter().map(|f| (f.section.to_string(), f.key.to_string())).collect();
        template.sort_unstable();
        table.sort_unstable();
        assert_eq!(table, template);
    }

    #[test]
    fn every_field_reads_a_value_of_its_own_kind_or_is_a_list() {
        let cfg = Config::default();
        for f in FIELDS {
            match (f.kind, read(&cfg, f)) {
                (FieldKind::List, None) => {}
                (_, Some(v)) => assert_eq!(clamp(f, v.clone()), Some(v), "{}.{} default is inside its own bounds", f.section, f.key),
                (_, None) => panic!("{}.{} has no reader", f.section, f.key),
            }
        }
    }

    #[test]
    fn clamp_matches_what_sanitize_does() {
        let cfg = Config::default();
        for f in FIELDS {
            let (probes, lit): (Vec<SettingValue>, fn(&SettingValue) -> String) = match f.kind {
                FieldKind::Int { min, max, .. } if f.key != "jitter_minutes" => {
                    let mut p = vec![SettingValue::Int(min - 1), SettingValue::Int(min), SettingValue::Int(max)];
                    if f.key != "port" {
                        p.push(SettingValue::Int(max + 1));
                    }
                    p.push(SettingValue::Int(10));
                    (p, |v| if let SettingValue::Int(i) = v { i.to_string() } else { String::new() })
                }
                FieldKind::Float { min, max, .. } => (vec![SettingValue::Float(min - 0.3), SettingValue::Float(max + 0.7)], |v| if let SettingValue::Float(x) = v { format!("{x:?}") } else { String::new() }),
                _ => continue,
            };
            for probe in probes {
                let text = format!("[{}]\n{} = {}\n", f.section, f.key, lit(&probe));
                let Ok(parsed) = Config::parse(&text) else { continue };
                assert_eq!(read(&parsed, f), clamp(f, probe.clone()), "{}.{} for {:?}", f.section, f.key, probe);
            }
        }
        assert!(read(&cfg, &FIELDS[0]).is_some());
    }

    #[test]
    fn clamp_rejects_a_value_of_the_wrong_kind_and_cleans_text() {
        let toggle = FIELDS.iter().find(|f| f.key == "sound").expect("sound");
        assert_eq!(clamp(toggle, SettingValue::Int(1)), None);
        let nick = FIELDS.iter().find(|f| f.key == "nickname").expect("nickname");
        assert_eq!(clamp(nick, SettingValue::Text("  Mi\"nh|\\ ".into())), Some(SettingValue::Text("Minh".into())));
        let long = "x".repeat(40);
        assert_eq!(clamp(nick, SettingValue::Text(long)), Some(SettingValue::Text("x".repeat(20))));
        let corner = FIELDS.iter().find(|f| f.key == "corner").expect("corner");
        assert_eq!(clamp(corner, SettingValue::Choice(9)), Some(SettingValue::Choice(1)));
        let scale = FIELDS.iter().find(|f| f.key == "scale" && f.section == "character").expect("scale");
        assert_eq!(clamp(scale, SettingValue::Float(f32::NAN)), None);
    }
}
