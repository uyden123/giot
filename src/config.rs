//! `%APPDATA%\giot\config.toml`: typed config with the product defaults; created from the embedded Vietnamese template.
//! Every struct is `#[serde(default)]` so a partial file works; a parse error falls back to defaults (never crash).

use crate::entrance::EntranceId;
use crate::lan::sanitize_text;
use crate::time::{Date, TimeOfDay, Weekday};
use crate::tuning::{NICK_MAX_CHARS, ROOM_MAX_CHARS};
use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::ops::RangeInclusive;
use std::path::Path;

/// The template written on first run; must parse to `Config::default()` (tests/schema.rs).
pub const DEFAULT_TEMPLATE: &str = include_str!("../assets/config_default.toml");

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Config {
    pub schedule: ScheduleConfig,
    pub behavior: BehaviorConfig,
    pub character: CharacterConfig,
    pub garden: GardenConfig,
    pub lan: LanConfig,
    pub lines: LinesConfig,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct ScheduleConfig {
    pub work_days: Vec<Weekday>,
    pub start: TimeOfDay,
    pub end: TimeOfDay,
    pub lunch_start: TimeOfDay,
    pub lunch_end: TimeOfDay,
    pub interval_minutes: u32,
    pub jitter_minutes: u32,
    pub daily_goal_cups: u32,
    pub skip_dates: Vec<Date>,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        ScheduleConfig {
            work_days: vec![Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri],
            start: TimeOfDay::hm(8, 0),
            end: TimeOfDay::hm(17, 30),
            lunch_start: TimeOfDay::hm(12, 0),
            lunch_end: TimeOfDay::hm(13, 0),
            interval_minutes: 45,
            jitter_minutes: 5,
            daily_goal_cups: 8,
            skip_dates: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct BehaviorConfig {
    pub ignore_timeout_seconds: u32,
    pub nag_retry_minutes: u32,
    pub max_nags: u32,
    pub idle_reset_minutes: u32,
    pub sitting_alert_minutes: u32,
    pub respect_fullscreen: bool,
    pub ambient_moments: bool,
    pub app_reactions: bool,
    pub sound: bool,
}

impl Default for BehaviorConfig {
    fn default() -> Self {
        BehaviorConfig {
            ignore_timeout_seconds: 20,
            nag_retry_minutes: 10,
            max_nags: 2,
            idle_reset_minutes: 5,
            sitting_alert_minutes: 90,
            respect_fullscreen: true,
            ambient_moments: true,
            app_reactions: false,
            sound: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct CharacterConfig {
    /// "giot" (code-drawn) or the name of a folder under `%APPDATA%\giot\skins\`.
    pub skin: String,
    pub scale: f32,
    pub entrances: EntranceSel,
    /// Empty = ask in chapter 0.
    pub user_title: String,
    pub side_characters: bool,
}

impl Default for CharacterConfig {
    fn default() -> Self {
        CharacterConfig { skin: "giot".into(), scale: 1.0, entrances: EntranceSel::All, user_title: String::new(), side_characters: true }
    }
}

/// `entrances = "all"` or a list of entrance ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum EntranceSel {
    #[default]
    All,
    List(Vec<EntranceId>),
}

impl EntranceSel {
    pub fn allows(&self, id: EntranceId) -> bool {
        match self {
            EntranceSel::All => true,
            EntranceSel::List(v) => v.contains(&id),
        }
    }
}

impl<'de> Deserialize<'de> for EntranceSel {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Word(String),
            List(Vec<EntranceId>),
        }
        match Repr::deserialize(d)? {
            Repr::Word(w) if w == "all" => Ok(EntranceSel::All),
            Repr::Word(w) => Err(D::Error::custom(format!("entrances: expected \"all\" or a list of ids, got \"{w}\""))),
            Repr::List(v) => Ok(EntranceSel::List(v)),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GardenCorner {
    #[default]
    NearClock,
    FarFromClock,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct GardenConfig {
    pub enabled: bool,
    pub corner: GardenCorner,
}

impl Default for GardenConfig {
    fn default() -> Self {
        GardenConfig { enabled: true, corner: GardenCorner::NearClock }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct LanConfig {
    pub enabled: bool,
    pub nickname: String,
    pub room: String,
    pub port: u16,
}

impl Default for LanConfig {
    fn default() -> Self {
        LanConfig { enabled: false, nickname: String::new(), room: "default".into(), port: 47231 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LinesConfig {
    /// Extra Giọt `remind` lines (any length: runtime splits >60 chars into bubbles).
    pub custom: Vec<String>,
}

/// Result of loading config at startup or on "Tải lại cấu hình".
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigLoad {
    pub config: Config,
    /// Parse/IO error to show in a tray balloon; `config` is then the defaults.
    pub error: Option<String>,
    /// The template was just written (first run).
    pub created: bool,
}

impl Config {
    /// Parses TOML text and sanitizes it. Errors carry a short Vietnamese-friendly message with line info.
    pub fn parse(text: &str) -> Result<Config, String> {
        parse_toml::<Config>(text).map(Config::sanitized)
    }

    /// Creates the file from `DEFAULT_TEMPLATE` when missing, then parses it; never fails.
    pub fn load_or_create(path: &Path) -> ConfigLoad {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return match write_template(path) {
                    // tests/schema.rs pins the template to `Config::default()`, so there is nothing to parse.
                    Ok(()) => ConfigLoad { config: Config::default(), error: None, created: true },
                    Err(e) => fallback(format!("Tui hông tạo được file cấu hình, tạm dùng mặc định nha. {e}")),
                };
            }
            Err(e) => return fallback(format!("Tui hông đọc được file cấu hình, tạm dùng mặc định nha. {e}")),
        };
        match Config::parse(&text) {
            Ok(config) => ConfigLoad { config, error: None, created: false },
            Err(e) => fallback(format!("File cấu hình bị lỗi, tui tạm dùng mặc định nha. {e}")),
        }
    }

    /// Clamps out-of-range values (goal >= 1, interval >= 5, jitter < interval, scale in 0.5..=3, lunch inside work hours, nickname/room length...).
    pub fn sanitized(self) -> Config {
        Config {
            schedule: sanitize_schedule(self.schedule),
            behavior: sanitize_behavior(self.behavior),
            character: sanitize_character(self.character),
            garden: self.garden,
            lan: sanitize_lan(self.lan),
            lines: LinesConfig { custom: self.lines.custom.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).map(str::to_string).collect() },
        }
    }

    /// LAN is usable only when enabled and a nickname is set.
    pub fn lan_active(&self) -> bool {
        self.lan.enabled && !self.lan.nickname.trim().is_empty()
    }
}

/// TOML into `T`; the error names the 1-based line of the offending span.
pub fn parse_toml<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    toml::from_str(text).map_err(|e| {
        let msg = e.message().trim();
        match e.span() {
            Some(span) => {
                let line = text.as_bytes().iter().take(span.start).filter(|b| **b == b'\n').count() + 1;
                format!("Dòng {line}: {msg}")
            }
            None => msg.to_string(),
        }
    })
}

const INTERVAL_MINUTES: RangeInclusive<u32> = 5..=240;
const DAILY_GOAL_CUPS: RangeInclusive<u32> = 1..=30;
const IGNORE_TIMEOUT_SECONDS: RangeInclusive<u32> = 5..=300;
const NAG_RETRY_MINUTES: RangeInclusive<u32> = 1..=120;
const MAX_NAGS: u32 = 5;
const IDLE_RESET_MINUTES: RangeInclusive<u32> = 1..=120;
/// 0 turns the sitting alert off; any other value is clamped into this range.
const SITTING_ALERT_MINUTES: RangeInclusive<u32> = 15..=480;
const SCALE: RangeInclusive<f32> = 0.5..=3.0;
const USER_TITLE_MAX_CHARS: usize = 20;
/// Ports below this are privileged or well-known services.
const LAN_PORT_MIN: u16 = 1024;
/// Characters Windows forbids in a folder name, plus separators that would escape `skins\`.
const SKIN_FORBIDDEN: &str = r#"<>:"/\|?*"#;

fn fallback(error: String) -> ConfigLoad {
    ConfigLoad { config: Config::default(), error: Some(error), created: false }
}

/// `create_new` so a file that appeared meanwhile is never overwritten.
fn write_template(path: &Path) -> io::Result<()> {
    OpenOptions::new().write(true).create_new(true).open(path)?.write_all(DEFAULT_TEMPLATE.as_bytes())
}

fn clamp_u32(v: u32, range: RangeInclusive<u32>) -> u32 {
    v.clamp(*range.start(), *range.end())
}

fn dedup_keep_order<T: PartialEq>(items: Vec<T>) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(items.len());
    for item in items {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

fn sanitize_schedule(mut s: ScheduleConfig) -> ScheduleConfig {
    let defaults = ScheduleConfig::default();
    s.work_days = dedup_keep_order(s.work_days);
    s.skip_dates = dedup_keep_order(s.skip_dates);
    if s.end <= s.start {
        s.start = defaults.start;
        s.end = defaults.end;
    }
    let lunch_fits = s.start <= s.lunch_start && s.lunch_start <= s.lunch_end && s.lunch_end <= s.end;
    if !lunch_fits {
        // No lunch, but `lunch_start` still splits the morning from the afternoon time slot, so keep it inside the shift.
        let split = if (s.start..=s.end).contains(&s.lunch_start) { s.lunch_start } else { TimeOfDay((s.start.0 + s.end.0) / 2) };
        s.lunch_start = split;
        s.lunch_end = split;
    }
    s.interval_minutes = clamp_u32(s.interval_minutes, INTERVAL_MINUTES);
    s.jitter_minutes = s.jitter_minutes.min(s.interval_minutes / 2);
    s.daily_goal_cups = clamp_u32(s.daily_goal_cups, DAILY_GOAL_CUPS);
    s
}

fn sanitize_behavior(mut b: BehaviorConfig) -> BehaviorConfig {
    b.ignore_timeout_seconds = clamp_u32(b.ignore_timeout_seconds, IGNORE_TIMEOUT_SECONDS);
    b.nag_retry_minutes = clamp_u32(b.nag_retry_minutes, NAG_RETRY_MINUTES);
    b.max_nags = b.max_nags.min(MAX_NAGS);
    b.idle_reset_minutes = clamp_u32(b.idle_reset_minutes, IDLE_RESET_MINUTES);
    if b.sitting_alert_minutes != 0 {
        b.sitting_alert_minutes = clamp_u32(b.sitting_alert_minutes, SITTING_ALERT_MINUTES);
    }
    b
}

fn sanitize_character(mut c: CharacterConfig) -> CharacterConfig {
    let defaults = CharacterConfig::default();
    let skin = c.skin.trim();
    let skin_ok = !skin.is_empty() && skin != "." && skin != ".." && !skin.chars().any(|ch| ch.is_control() || SKIN_FORBIDDEN.contains(ch));
    c.skin = if skin_ok { skin.to_string() } else { defaults.skin };
    c.scale = if c.scale.is_finite() { c.scale.clamp(*SCALE.start(), *SCALE.end()) } else { defaults.scale };
    c.entrances = match c.entrances {
        // An empty list is a typo far more often than a wish for no entrance at all.
        EntranceSel::List(ids) if ids.is_empty() => EntranceSel::All,
        EntranceSel::List(ids) => EntranceSel::List(dedup_keep_order(ids)),
        EntranceSel::All => EntranceSel::All,
    };
    c.user_title = sanitize_text(&c.user_title, USER_TITLE_MAX_CHARS).unwrap_or_default();
    c
}

fn sanitize_lan(mut l: LanConfig) -> LanConfig {
    let defaults = LanConfig::default();
    l.nickname = sanitize_text(&l.nickname, NICK_MAX_CHARS).unwrap_or_default();
    l.room = sanitize_text(&l.room, ROOM_MAX_CHARS).unwrap_or(defaults.room);
    if l.port < LAN_PORT_MIN {
        l.port = defaults.port;
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::TempDir;

    fn parse(text: &str) -> Config {
        Config::parse(text).expect("valid config")
    }

    #[test]
    fn template_parses_to_defaults() {
        assert_eq!(Config::parse(DEFAULT_TEMPLATE), Ok(Config::default()));
    }

    #[test]
    fn partial_file_keeps_defaults_for_missing_keys() {
        let c = parse("[schedule]\ndaily_goal_cups = 10\n[lan]\nenabled = true\nnickname = \"Minh\"\n");
        assert_eq!(c.schedule.daily_goal_cups, 10);
        assert_eq!(c.schedule.start, TimeOfDay::hm(8, 0));
        assert_eq!(c.behavior, BehaviorConfig::default());
        assert!(c.lan_active());
    }

    #[test]
    fn parse_error_names_the_line() {
        let err = Config::parse("[schedule]\nstart = \"08:00\"\nend = \"5pm\"\n").expect_err("bad time");
        assert!(err.starts_with("Dòng 3:"), "{err}");
        assert!(err.contains("5pm"), "{err}");
        let err = Config::parse("[garden]\ncorner = \"left\"\n").expect_err("unknown corner");
        assert!(err.starts_with("Dòng 2:"), "{err}");
        assert!(Config::parse("[schedule\n").is_err());
        assert!(Config::parse("[character]\nentrances = \"some\"\n").is_err());
    }

    #[test]
    fn numbers_are_clamped_into_their_ranges() {
        let low = parse(
            "[schedule]\ninterval_minutes = 1\ndaily_goal_cups = 0\n[behavior]\nignore_timeout_seconds = 0\nnag_retry_minutes = 0\nidle_reset_minutes = 0\nsitting_alert_minutes = 10\n[character]\nscale = 0.1\n",
        );
        assert_eq!(low.schedule.interval_minutes, 5);
        assert_eq!(low.schedule.jitter_minutes, 2, "jitter capped at half the interval");
        assert_eq!(low.schedule.daily_goal_cups, 1);
        assert_eq!(low.behavior.ignore_timeout_seconds, 5);
        assert_eq!(low.behavior.nag_retry_minutes, 1);
        assert_eq!(low.behavior.idle_reset_minutes, 1);
        assert_eq!(low.behavior.sitting_alert_minutes, 15);
        assert_eq!(low.character.scale, 0.5);
        let high = parse(
            "[schedule]\ninterval_minutes = 1000\njitter_minutes = 900\ndaily_goal_cups = 99\n[behavior]\nignore_timeout_seconds = 9999\nnag_retry_minutes = 500\nmax_nags = 50\nidle_reset_minutes = 500\nsitting_alert_minutes = 1000\n[character]\nscale = 9.0\n",
        );
        assert_eq!(high.schedule.interval_minutes, 240);
        assert_eq!(high.schedule.jitter_minutes, 120);
        assert_eq!(high.schedule.daily_goal_cups, 30);
        assert_eq!(high.behavior.ignore_timeout_seconds, 300);
        assert_eq!(high.behavior.nag_retry_minutes, 120);
        assert_eq!(high.behavior.max_nags, 5);
        assert_eq!(high.behavior.idle_reset_minutes, 120);
        assert_eq!(high.behavior.sitting_alert_minutes, 480);
        assert_eq!(high.character.scale, 3.0);
        assert_eq!(parse("[behavior]\nsitting_alert_minutes = 0\n").behavior.sitting_alert_minutes, 0, "0 = off");
        assert_eq!(parse("[character]\nscale = nan\n").character.scale, 1.0);
    }

    #[test]
    fn shift_and_lunch_are_repaired() {
        let c = parse("[schedule]\nstart = \"18:00\"\nend = \"09:00\"\n");
        assert_eq!((c.schedule.start, c.schedule.end), (TimeOfDay::hm(8, 0), TimeOfDay::hm(17, 30)));
        let late = parse("[schedule]\nstart = \"13:00\"\nend = \"21:00\"\n");
        assert_eq!(late.schedule.lunch_start, late.schedule.lunch_end, "12:00 lunch is outside the shift");
        assert_eq!(late.schedule.lunch_start, TimeOfDay::hm(17, 0));
        let overrun = parse("[schedule]\nlunch_start = \"12:00\"\nlunch_end = \"18:00\"\n");
        assert_eq!((overrun.schedule.lunch_start, overrun.schedule.lunch_end), (TimeOfDay::hm(12, 0), TimeOfDay::hm(12, 0)));
        let reversed = parse("[schedule]\nlunch_start = \"13:00\"\nlunch_end = \"12:00\"\n");
        assert_eq!(reversed.schedule.lunch_start, reversed.schedule.lunch_end);
        let fine = parse("[schedule]\nlunch_start = \"11:30\"\nlunch_end = \"12:15\"\n");
        assert_eq!((fine.schedule.lunch_start, fine.schedule.lunch_end), (TimeOfDay::hm(11, 30), TimeOfDay::hm(12, 15)));
    }

    #[test]
    fn lists_are_deduplicated_and_blank_lines_dropped() {
        let c = parse(
            "[schedule]\nwork_days = [\"Mon\", \"Tue\", \"Mon\"]\nskip_dates = [\"2027-01-01\", \"2027-01-01\"]\n[character]\nentrances = [\"shy\", \"doze\", \"shy\"]\n[lines]\ncustom = [\"  Uống đi {ten}!  \", \"   \", \"\"]\n",
        );
        assert_eq!(c.schedule.work_days, vec![Weekday::Mon, Weekday::Tue]);
        assert_eq!(c.schedule.skip_dates.len(), 1);
        assert_eq!(c.character.entrances, EntranceSel::List(vec![EntranceId::Shy, EntranceId::Doze]));
        assert_eq!(c.lines.custom, vec!["Uống đi {ten}!".to_string()]);
        assert_eq!(parse("[character]\nentrances = []\n").character.entrances, EntranceSel::All);
        assert!(Config::parse("[schedule]\nskip_dates = [\"2027-13-01\"]\n").is_err());
    }

    #[test]
    fn text_fields_are_cleaned() {
        let c = parse(
            "[character]\nskin = \"..\\\\windows\"\nuser_title = \"   Anh Minh đẹp trai nhất phòng kế toán   \"\n[lan]\nnickname = \"  Minh|Béo\\u0007 với một cái tên rất là dài  \"\nroom = \"   \"\nport = 80\n",
        );
        assert_eq!(c.character.skin, "giot");
        assert_eq!(c.character.user_title, "Anh Minh đẹp trai nh");
        assert_eq!(c.lan.nickname, "MinhBéo với một cái", "pipe and control chars removed, 20 chars, trimmed");
        assert_eq!(c.lan.room, "default");
        assert_eq!(c.lan.port, 47231);
        assert_eq!(parse("[character]\nskin = \" meo_chibi \"\n").character.skin, "meo_chibi");
        assert_eq!(parse("[character]\nskin = \"a/b\"\n").character.skin, "giot");
        assert_eq!(parse("[lan]\nport = 50000\n").lan.port, 50000);
    }

    #[test]
    fn lan_needs_enabled_and_a_nickname() {
        let mut c = Config::default();
        assert!(!c.lan_active());
        c.lan.enabled = true;
        assert!(!c.lan_active(), "enabled without a nickname");
        c.lan.nickname = "Minh".into();
        assert!(c.lan_active());
        c.lan.enabled = false;
        assert!(!c.lan_active());
        assert!(!parse("[lan]\nenabled = true\nnickname = \" | \"\n").lan_active());
    }

    #[test]
    fn first_run_writes_the_template_and_never_overwrites() {
        let tmp = TempDir::new("config-create");
        let path = tmp.0.join("config.toml");
        let first = Config::load_or_create(&path);
        assert_eq!(first, ConfigLoad { config: Config::default(), error: None, created: true });
        assert_eq!(fs::read_to_string(&path).expect("written"), DEFAULT_TEMPLATE);
        let second = Config::load_or_create(&path);
        assert!(!second.created);
        assert_eq!(second.config, Config::default());

        let broken = "[schedule]\ninterval_minutes = \"often\"\n";
        fs::write(&path, broken).expect("user edit");
        let load = Config::load_or_create(&path);
        assert_eq!(load.config, Config::default());
        let error = load.error.expect("balloon text");
        assert!(error.starts_with("File cấu hình bị lỗi, tui tạm dùng mặc định nha. Dòng 2:"), "{error}");
        assert_eq!(fs::read_to_string(&path).expect("kept"), broken, "the user's file is never overwritten");

        fs::write(&path, "[schedule]\ndaily_goal_cups = 12\n").expect("user edit");
        assert_eq!(Config::load_or_create(&path).config.schedule.daily_goal_cups, 12);
    }

    #[test]
    fn missing_directory_falls_back_to_defaults() {
        let tmp = TempDir::new("config-nodir");
        let load = Config::load_or_create(&tmp.0.join("absent").join("config.toml"));
        assert_eq!(load.config, Config::default());
        assert!(!load.created);
        assert!(load.error.is_some());
    }
}
