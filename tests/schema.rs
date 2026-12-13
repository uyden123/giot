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
fn story_parses_with_nine_chapters() {
    let f: StoryFile = toml::from_str(EMBEDDED_STORY).expect("story.toml parses");
    let ids: Vec<u8> = f.chapters.iter().map(|c| c.id).collect();
    assert_eq!(ids, (0..=8).collect::<Vec<u8>>());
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
    let text = toml::to_string(&m).expect("memory serializes");
    let back: Memory = toml::from_str(&text).expect("memory parses back");
    assert_eq!(back, m);
}
