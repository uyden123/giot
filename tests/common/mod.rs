//! The embedded content the content tests check: dialogue, scenes, quiz and story as compiled into the exe.
#![allow(dead_code)] // each test crate uses a subset

use giot::dialogue::Dialogue;
use giot::quiz::Quiz;
use giot::scene::Scenes;
use giot::story::Story;

pub fn dialogue() -> Dialogue {
    Dialogue::embedded().expect("assets/dialogue.toml parses")
}

pub fn scenes() -> Scenes {
    Scenes::embedded().expect("assets/scenes.toml parses")
}

pub fn quiz() -> Quiz {
    Quiz::embedded().expect("assets/quiz.toml parses")
}

pub fn story() -> Story {
    Story::embedded().expect("assets/story.toml parses")
}

use giot::character::CharacterId;
use giot::dialogue::Ctx;
use std::path::Path;

/// A story fact a chapter reveals; non-chapter content naming it must be gated at or after `chapter` (scene and quiz text cannot be gated, so it must not name it at all).
pub struct StoryFact {
    pub what: &'static str,
    /// Word sequences, matched on whole lowercase words.
    pub words: &'static [&'static str],
    /// Restricts the match to one speaker's dialogue lines (a cloud calling Giọt "con" presumes the mother fact).
    pub speaker: Option<CharacterId>,
    pub chapter: u8,
    /// False for words that are also plain science in the quiz ("biển").
    pub in_quiz: bool,
}

pub const STORY_FACTS: &[StoryFact] = &[
    StoryFact { what: "Giọt's origin: the forgotten glass, the keyboard", words: &["bỏ quên", "năm ấy", "bàn phím", "giọt cuối"], speaker: None, chapter: 1, in_quiz: true },
    StoryFact { what: "Con Trỏ and Giọt are friends; the Thùng Rác fear", words: &["con trỏ", "thùng rác"], speaker: None, chapter: 2, in_quiz: true },
    StoryFact { what: "Mây Mẹ is Giọt's mother; the water-cycle fairy tale", words: &["mẹ", "nhà máy"], speaker: None, chapter: 3, in_quiz: true },
    StoryFact { what: "Mây Mẹ calls Giọt \"con\"", words: &["con"], speaker: Some(CharacterId::MayMe), chapter: 3, in_quiz: true },
    StoryFact { what: "the water star gift", words: &["ngôi sao nước"], speaker: None, chapter: 4, in_quiz: true },
    StoryFact { what: "Giọt's fear of being forgotten", words: &["bị quên"], speaker: None, chapter: 5, in_quiz: true },
    StoryFact { what: "the sea dream", words: &["biển", "ước mơ"], speaker: None, chapter: 6, in_quiz: false },
    StoryFact { what: "the trip: postcard, Cục Đá keeping the garden", words: &["bưu thiếp", "trông vườn"], speaker: None, chapter: 7, in_quiz: true },
    StoryFact { what: "Giọt's sunglasses from the postcard", words: &["kính râm"], speaker: Some(CharacterId::Giot), chapter: 7, in_quiz: true },
    StoryFact { what: "the return: the seashell", words: &["vỏ sò"], speaker: None, chapter: 8, in_quiz: true },
    StoryFact { what: "season 2 opens", words: &["mùa 2"], speaker: None, chapter: 8, in_quiz: true },
];

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn contains_phrase(text: &[String], phrase: &str) -> bool {
    let phrase: Vec<&str> = phrase.split(' ').collect();
    text.windows(phrase.len()).any(|w| w.iter().zip(&phrase).all(|(a, b)| a == b))
}

/// Facts whose chapter is above `told_from` (the chapter gating the text, or none) that `text` names.
pub fn presumed_facts(text: &str, speaker: Option<CharacterId>, told_from: Option<u8>, quiz: bool) -> Vec<&'static str> {
    let text = words(text);
    STORY_FACTS
        .iter()
        .filter(|f| f.speaker.is_none() || f.speaker == speaker)
        .filter(|f| !quiz || f.in_quiz)
        .filter(|f| told_from < Some(f.chapter))
        .filter(|f| f.words.iter().any(|w| contains_phrase(&text, w)))
        .map(|f| f.what)
        .collect()
}

/// (speaker, ctx) pairs that something can actually voice: a scene step, or code naming the ctx (the speaker written
/// before it on the same line, else Giọt). Code means `src/` outside `dialogue.rs`, each file up to its `mod tests`.
pub fn reachable_pairs() -> Vec<(CharacterId, Ctx)> {
    let mut pairs: Vec<(CharacterId, Ctx)> = scenes().scenes.iter().flat_map(|sc| sc.steps.iter().filter_map(|st| st.ctx.map(|c| (st.speaker, c)))).collect();
    let mut files = Vec::new();
    collect_sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    for file in files.iter().filter(|f| !f.ends_with("dialogue.rs")) {
        let src = std::fs::read_to_string(file).expect("source file reads");
        let code = src.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
        for line in code.lines().filter(|l| !l.trim_start().starts_with("//")) {
            for (at, _) in line.match_indices("Ctx::") {
                let name: String = line[at + 5..].chars().take_while(|c| c.is_alphanumeric()).collect();
                let Some(ctx) = Ctx::ALL.into_iter().find(|c| format!("{c:?}") == name) else { continue };
                pairs.push((speaker_before(&line[..at]), ctx));
            }
        }
    }
    pairs
}

fn speaker_before(prefix: &str) -> CharacterId {
    let tail = prefix.rsplit("CharacterId::").next().filter(|_| prefix.contains("CharacterId::")).unwrap_or("Giot");
    let name: String = tail.chars().take_while(|c| c.is_alphanumeric()).collect();
    [CharacterId::Giot, CharacterId::TraSua, CharacterId::CucDa, CharacterId::MayMe, CharacterId::Visitor].into_iter().find(|c| format!("{c:?}") == name).unwrap_or(CharacterId::Giot)
}

fn collect_sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("src dir reads") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect_sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}
