//! Preview flags. Demo runs never take the single-instance mutex, never write memory/config, never open sockets.

use crate::character::expression::Expression;
use crate::easter::EasterEgg;
use crate::emotion::Mood;
use crate::entrance::EntranceId;
use crate::events::EventKind;
use crate::minigame::GameId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastDemo {
    TraSua,
    CucDa,
    MayMe,
    ConTro,
}

impl CastDemo {
    pub const ALL: [CastDemo; 4] = [CastDemo::TraSua, CastDemo::CucDa, CastDemo::MayMe, CastDemo::ConTro];

    pub fn as_str(self) -> &'static str {
        match self {
            CastDemo::TraSua => "tra_sua",
            CastDemo::CucDa => "cuc_da",
            CastDemo::MayMe => "may_me",
            CastDemo::ConTro => "con_tro",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoMode {
    /// `--demo`: every entrance in turn, 5 s apart.
    AllEntrances,
    /// `--demo <id>`.
    Entrance(EntranceId),
    /// `--demo-story`: every chapter.
    Story,
    /// `--demo-level <1-4>`.
    Level(u8),
    /// `--demo-mood <name>`: a `Mood` name (resolved like a live mood) ...
    Mood(Mood),
    /// ... or any `Expression` name (shown as-is), so every face can be previewed at runtime.
    Expression(Expression),
    /// `--demo-garden`: one plant life cycle fast-forwarded, seed to harvest.
    Garden,
    /// `--demo-cast <tra_sua|cuc_da|may_me|con_tro>`.
    Cast(CastDemo),
    /// `--demo-hide`.
    Hide,
    /// `--demo-lan`: three simulated neighbors, no network.
    Lan,
    /// `--demo-game <id>`: one minigame, nothing recorded.
    Game(GameId),
    /// `--demo-event <id>`: one random event, nothing recorded.
    Event(EventKind),
    /// `--demo-egg <id>`: one easter egg scene, nothing recorded.
    Egg(EasterEgg),
}

/// Seconds between entrances in `--demo`.
pub const DEMO_GAP_S: u64 = 5;

const USAGE: &str = "Dùng --demo [kiểu], --demo-story, --demo-level <1-4>, --demo-mood <tên>, --demo-garden, --demo-cast <nhân vật>, --demo-hide, --demo-lan, --demo-game <id>, --demo-event <id> hoặc --demo-egg <id>.";

/// `args` excludes argv[0]. `Ok(None)` = normal run; `Err` = a message for the log and a balloon (then `fallback` decides the run).
pub fn parse_args(args: &[String]) -> Result<Option<DemoMode>, String> {
    let mut rest = args.iter().map(|a| a.trim()).filter(|a| !a.is_empty());
    let Some(flag) = rest.next() else { return Ok(None) };
    let value = rest.next();
    let mode = match flag {
        "--demo" => match value {
            None => DemoMode::AllEntrances,
            Some(v) => DemoMode::Entrance(EntranceId::parse(&wire_name(v)).ok_or_else(|| unknown_entrance(v))?),
        },
        "--demo-story" => bare(flag, value, DemoMode::Story)?,
        "--demo-garden" => bare(flag, value, DemoMode::Garden)?,
        "--demo-hide" => bare(flag, value, DemoMode::Hide)?,
        "--demo-lan" => bare(flag, value, DemoMode::Lan)?,
        "--demo-level" => DemoMode::Level(value.and_then(|v| v.parse::<u8>().ok()).filter(|n| (1..=4).contains(n)).ok_or("--demo-level cần một số từ 1 đến 4.")?),
        "--demo-mood" => mood(value.ok_or("--demo-mood cần tên một cảm xúc (happy, neutral, sad, sulky, sleepy, dry) hoặc một biểu cảm.")?)?,
        "--demo-game" => {
            let v = value.ok_or("--demo-game cần tên một trò chơi.")?;
            DemoMode::Game(GameId::parse(&wire_name(v)).ok_or_else(|| format!("Hông có trò chơi \"{v}\". Có: {}.", names(GameId::ALL.iter().map(|g| g.as_str()))))?)
        }
        "--demo-event" => {
            let v = value.ok_or("--demo-event cần tên một sự kiện.")?;
            DemoMode::Event(EventKind::parse(&wire_name(v)).ok_or_else(|| format!("Hông có sự kiện \"{v}\". Tên các sự kiện nằm ở mục Random events trong docs/arch/architecture.md."))?)
        }
        "--demo-egg" => {
            let v = value.ok_or("--demo-egg cần tên một bí mật.")?;
            DemoMode::Egg(EasterEgg::parse(&wire_name(v)).ok_or_else(|| format!("Hông có bí mật \"{v}\". Tên các bí mật nằm ở mục Easter eggs trong docs/arch/architecture.md."))?)
        }
        "--demo-cast" => {
            let v = value.ok_or("--demo-cast cần tra_sua, cuc_da, may_me hoặc con_tro.")?;
            let name = wire_name(v);
            DemoMode::Cast(CastDemo::ALL.into_iter().find(|c| c.as_str() == name).ok_or_else(|| format!("Hông có nhân vật \"{v}\": --demo-cast cần tra_sua, cuc_da, may_me hoặc con_tro."))?)
        }
        other => return Err(format!("Tham số lạ \"{other}\". {USAGE}")),
    };
    match rest.next() {
        Some(extra) => Err(format!("Thừa tham số \"{extra}\" sau {flag}: mỗi lần chỉ xem trước một thứ.")),
        None => Ok(Some(mode)),
    }
}

/// The run after a parse error: a mistyped preview flag still previews (`--demo`), so nothing is written; anything else runs normally.
pub fn fallback(args: &[String]) -> Option<DemoMode> {
    args.iter().any(|a| a.trim().starts_with("--demo")).then_some(DemoMode::AllEntrances)
}

/// Names are matched case-insensitively, with `-` accepted for `_`.
fn wire_name(v: &str) -> String {
    v.to_ascii_lowercase().replace('-', "_")
}

fn bare(flag: &str, value: Option<&str>, mode: DemoMode) -> Result<DemoMode, String> {
    match value {
        None => Ok(mode),
        Some(v) => Err(format!("{flag} hông nhận thêm \"{v}\".")),
    }
}

fn mood(v: &str) -> Result<DemoMode, String> {
    let name = wire_name(v);
    Mood::parse(&name)
        .map(DemoMode::Mood)
        .or_else(|| Expression::parse(&name).map(DemoMode::Expression))
        .ok_or_else(|| format!("Hông biết cảm xúc \"{v}\": dùng happy, neutral, sad, sulky, sleepy, dry hoặc tên một biểu cảm (vd. elated, shy, dizzy)."))
}

fn names<'a>(all: impl Iterator<Item = &'a str>) -> String {
    all.collect::<Vec<_>>().join(", ")
}

fn unknown_entrance(v: &str) -> String {
    let head = format!("Hông có kiểu xuất hiện \"{v}\". Có: ");
    let mut text = head;
    for (i, id) in EntranceId::ALL.iter().enumerate() {
        let next = if i == 0 { id.as_str().to_owned() } else { format!(", {}", id.as_str()) };
        if text.encode_utf16().count() + next.encode_utf16().count() + 6 > 250 {
            text.push_str(", ...");
            break;
        }
        text.push_str(&next);
    }
    text.push('.');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Option<DemoMode>, String> {
        let args: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        parse_args(&args)
    }

    fn mode(line: &str) -> DemoMode {
        match parse(line) {
            Ok(Some(m)) => m,
            other => panic!("{line:?} -> {other:?}"),
        }
    }

    fn error(line: &str) -> String {
        match parse(line) {
            Err(e) => e,
            other => panic!("{line:?} should fail, got {other:?}"),
        }
    }

    #[test]
    fn no_arguments_is_a_normal_run() {
        assert_eq!(parse(""), Ok(None));
        assert_eq!(parse_args(&["  ".to_string()]), Ok(None));
    }

    #[test]
    fn bare_demo_plays_every_entrance_and_an_id_plays_one() {
        assert_eq!(mode("--demo"), DemoMode::AllEntrances);
        for id in EntranceId::ALL {
            assert_eq!(mode(&format!("--demo {}", id.as_str())), DemoMode::Entrance(id));
        }
        assert_eq!(mode("--demo Hang-Rope"), DemoMode::Entrance(EntranceId::HangRope));
        let e = error("--demo cartwheel");
        assert!(e.contains("cartwheel") && e.contains("window_ride"), "{e}");
    }

    #[test]
    fn flags_without_a_value_reject_one() {
        assert_eq!(mode("--demo-story"), DemoMode::Story);
        assert_eq!(mode("--demo-garden"), DemoMode::Garden);
        assert_eq!(mode("--demo-hide"), DemoMode::Hide);
        assert_eq!(mode("--demo-lan"), DemoMode::Lan);
        assert!(error("--demo-hide now").contains("now"));
    }

    #[test]
    fn level_takes_one_to_four() {
        for n in 1..=4u8 {
            assert_eq!(mode(&format!("--demo-level {n}")), DemoMode::Level(n));
        }
        for bad in ["--demo-level", "--demo-level 0", "--demo-level 5", "--demo-level two", "--demo-level -1"] {
            assert!(error(bad).contains("1 đến 4"), "{bad}");
        }
    }

    #[test]
    fn mood_names_win_over_expression_names_and_every_face_is_reachable() {
        for m in Mood::ALL {
            assert_eq!(mode(&format!("--demo-mood {}", m.as_str())), DemoMode::Mood(m));
        }
        for e in Expression::ALL {
            let got = mode(&format!("--demo-mood {}", e.as_str()));
            match Mood::parse(e.as_str()) {
                Some(m) => assert_eq!(got, DemoMode::Mood(m)),
                None => assert_eq!(got, DemoMode::Expression(e)),
            }
        }
        assert_eq!(mode("--demo-mood ELATED"), DemoMode::Expression(Expression::Elated));
        assert!(error("--demo-mood grumpy").contains("grumpy"));
        assert!(error("--demo-mood").contains("cảm xúc"));
    }

    #[test]
    fn cast_takes_the_four_names() {
        for c in CastDemo::ALL {
            assert_eq!(mode(&format!("--demo-cast {}", c.as_str())), DemoMode::Cast(c));
        }
        assert_eq!(mode("--demo-cast tra-sua"), DemoMode::Cast(CastDemo::TraSua));
        assert!(error("--demo-cast bubble_tea").contains("bubble_tea"));
        assert!(error("--demo-cast").contains("con_tro"));
    }

    #[test]
    fn unknown_or_repeated_flags_are_errors() {
        assert!(error("--demo-levl 3").contains("--demo-levl"));
        assert!(error("--verbose").contains("--demo-story"));
        assert!(error("--demo-hide --demo-lan").contains("--demo-lan"));
        assert!(error("--demo-level 2 extra").contains("extra"));
        assert!(error("--demo peek_side shy").contains("shy"));
    }

    #[test]
    fn a_broken_preview_still_previews_and_stray_arguments_run_normally() {
        let args = |line: &str| line.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        assert_eq!(fallback(&args("--demo-levl 3")), Some(DemoMode::AllEntrances));
        assert_eq!(fallback(&args("--demo-mood grumpy")), Some(DemoMode::AllEntrances));
        assert_eq!(fallback(&args("notes.txt")), None);
    }

    #[test]
    fn every_error_fits_a_balloon() {
        let lines = ["--demo cartwheel_with_a_very_long_name", "--demo-levl", "--demo-mood grumpy", "--demo-cast x", "--demo-level", "--demo-story x", "--demo-hide --demo-lan", "--demo-game", "--demo-game zzz", "--demo-event zzz", "--demo-egg zzz"];
        for line in lines {
            let units = error(line).encode_utf16().count();
            assert!(units <= 255, "{line}: {units} UTF-16 units");
        }
    }
}
