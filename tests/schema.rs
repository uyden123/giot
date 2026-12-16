//! Schema gate: every embedded asset parses with the published serde types, and the config
//! template is exactly the product defaults. Content rules (counts, lengths, coverage) live in the content tests.

use giot::config::{Config, DEFAULT_TEMPLATE};
use giot::dialogue::{DialogueFile, EMBEDDED_DIALOGUE};
use giot::quiz::{QuizFile, EMBEDDED_QUIZ};
use giot::scene::{SceneFile, EMBEDDED_SCENES};
use giot::story::{StoryFile, EMBEDDED_STORY};

#[test]
fn config_template_equals_defaults() {
    let parsed: Config = toml::from_str(DEFAULT_TEMPLATE).expect("config_default.toml parses");
    assert_eq!(parsed, Config::default());
}

#[test]
fn dialogue_parses() {
    let f: DialogueFile = toml::from_str(EMBEDDED_DIALOGUE).expect("dialogue.toml parses");
    assert!(!f.lines.is_empty());
}

#[test]
fn scenes_parse() {
    let f: SceneFile = toml::from_str(EMBEDDED_SCENES).expect("scenes.toml parses");
    assert!(!f.scenes.is_empty());
}

#[test]
fn story_parses_with_three_seasons() {
    let f: StoryFile = toml::from_str(EMBEDDED_STORY).expect("story.toml parses");
    let ids: Vec<u8> = f.chapters.iter().map(|c| c.id).collect();
    assert_eq!(ids, (0..=24).collect::<Vec<u8>>());
    let seasons: Vec<usize> = (1..=3).map(|s| f.chapters.iter().filter(|c| c.season == s).count()).collect();
    assert_eq!(seasons, [9, 8, 8]);
}

#[test]
fn quiz_parses() {
    let f: QuizFile = toml::from_str(EMBEDDED_QUIZ).expect("quiz.toml parses");
    assert!(!f.questions.is_empty());
}

#[test]
fn typo_in_closed_vocabulary_fails() {
    let bad = "[[line]]\nspeaker = \"giot\"\nctx = \"remindd\"\ntext = \"x\"\n";
    assert!(toml::from_str::<DialogueFile>(bad).is_err());
    let bad_mood = "[[line]]\nspeaker = \"giot\"\nctx = \"remind\"\nmood = \"hapy\"\ntext = \"x\"\n";
    assert!(toml::from_str::<DialogueFile>(bad_mood).is_err());
}

#[test]
fn memory_schema_round_trips_through_toml() {
    use giot::memory::{Absence, DayRecord, Memory};
    use giot::time::{Date, LocalDateTime, TimeOfDay};
    let d = Date::new(2027, 3, 1).unwrap();
    let mut m = Memory { version: giot::memory::MEMORY_VERSION, ..Default::default() };
    m.profile.first_met = Some(d);
    m.cups.history.push(DayRecord { date: d, cups: 8, goal: 8 });
    m.cups.last_drink = Some(LocalDateTime::new(d, TimeOfDay::hm(9, 15), 0));
    m.accessories.push(giot::character::accessory::AccessoryKind::WaterStar);
    m.absences.push(Absence { from: d, workdays: 3 });
    m.anniversaries.push(7);
    m.dialogue.ids.push(u32::MAX);
    m.story.queue.push(giot::story::PendingChapter { id: 7, eligible_on: d });
    m.today.absent_workdays = 3;
    m.today.after_weekend = true;
    m.cast.met_cursor = true;
    m.collection.eggs.extend(giot::easter::EasterEgg::ALL);
    m.collection.achievements.extend(giot::achievement::Achievement::ALL);
    m.collection.counters.pokes = 7;
    m.record_game(giot::minigame::GameId::Reflex, 88, true, false);
    m.today.eggs.push(giot::easter::EasterEgg::Valentine);
    m.garden.seed = 1234;
    m.garden.rare = giot::garden::RareVariant::Golden;
    m.garden.secrets.push(giot::garden::PlantKind::Mushroom);
    m.garden.plant = giot::garden::PlantKind::FourLeafClover;
    let text = toml::to_string(&m).expect("memory serializes");
    let back: Memory = toml::from_str(&text).expect("memory parses back");
    assert_eq!(back, m);
}

/// A memory.toml written by 0.1.0 (none of the 0.2.0 keys) still loads, and every new field takes its default.
#[test]
fn memory_from_0_1_0_loads_with_new_fields_defaulted() {
    use giot::memory::Memory;
    let old = r#"
version = 1
accessories = ["water_star"]

[profile]
first_met = "2026-12-01"
title = "bạn"
affection = 60

[cups]
total = 40
today = 3

[today]
date = "2026-12-14"
ambient_done = 1

[garden]
plant = "sunflower"
growth = 75
freshness = 1.0
cycles = 2
[[garden.basket]]
plant = "watermelon"
count = 1

[cast]
met = ["tra_sua"]
met_cursor = true
"#;
    let m: Memory = toml::from_str(old).expect("0.1.0 memory parses");
    assert_eq!(m.profile.affection, 60);
    assert_eq!(m.garden.plant, giot::garden::PlantKind::Sunflower);
    assert_eq!((m.garden.seed, m.garden.rare), (0, giot::garden::RareVariant::None));
    assert_eq!(m.garden.basket[0].golden, 0);
    assert!(m.collection.eggs.is_empty() && m.collection.achievements.is_empty());
    assert_eq!(m.collection.counters, Default::default());
    assert!(m.games.entries.is_empty());
    assert_eq!((m.today.game_points, m.today.game_invites, m.today.eggs.len(), m.today.shiny), (0, 0, 0, false));
}

/// The template carries the 0.2.0 keys at their defaults, so a fresh config.toml documents them.
#[test]
fn config_template_documents_the_new_keys() {
    for key in ["fps = 60", "ambient_per_day = 3", "minigames = true", "minigame_invites = true", "scale = 1.6"] {
        assert!(DEFAULT_TEMPLATE.contains(key), "{key}");
    }
}

/// The template documents every 0.3.0 section, so a fresh config.toml shows the new switches.
#[test]
fn config_template_documents_the_new_sections() {
    for section in ["[progress]", "[facts]", "[house]", "[pomodoro]", "[pet]", "[machine]", "[ui]", "[update]"] {
        assert!(DEFAULT_TEMPLATE.contains(section), "{section}");
    }
}

/// A 0.2.0-era memory.toml (none of the 0.3.0 keys) and a config.toml without the new sections still load with every new field at its default.
#[test]
fn files_from_before_0_3_0_load_with_new_fields_defaulted() {
    use giot::config::Config;
    use giot::memory::Memory;
    let m: Memory = toml::from_str("version = 1\n[profile]\naffection = 60\n[garden]\nplant = \"tomato\"\ngrowth = 40\n").expect("old memory parses");
    assert_eq!((m.garden.giant, m.garden.pot, m.garden.fertilizer.is_none()), (0, Default::default(), true));
    assert!(m.quests.today.is_empty() && m.stickers.owned.is_empty() && m.house.auto && m.wardrobe.auto && m.facts.seen.is_empty());
    assert_eq!((m.wallet.dew, m.inventory.skin, m.inventory.pots.len()), (0, Default::default(), 1));
    assert!(m.today.machine.is_empty() && m.cast.side.is_empty() && m.update.last_check.is_none());
    let c = Config::parse("[schedule]\ndaily_goal_cups = 6\n").expect("old config parses");
    assert_eq!(c.schedule.daily_goal_cups, 6);
    assert!(!c.pet.enabled && !c.update.auto_check && c.ui.handle && c.lan.peers.is_empty() && c.behavior.performances);
}
