//! Scene, story and quiz content rules (architecture.md § Show/director/scene contract, § Content style guide).
//! Structural rules plus cross-file coverage (scenes started by code or story, ctx steps, chapter gifts, quiz size).

mod common;

use giot::character::CharacterId;
use giot::dialogue::Ctx;
use giot::easter::EasterEgg;
use giot::scene::{Advance, ChoiceEffect, Scene, SceneAction, GAME_INVITE_SCENE};
use giot::tuning::{ANNIVERSARIES, MAY_ME_FIRST_CHAPTER};

#[test]
fn scenes_are_structurally_valid() {
    let errs = common::scenes().validate();
    assert!(errs.is_empty(), "{}", errs.join("\n"));
}

#[test]
fn story_is_structurally_valid() {
    let errs = common::story().validate();
    assert!(errs.is_empty(), "{}", errs.join("\n"));
}

#[test]
fn quiz_is_structurally_valid() {
    let errs = common::quiz().validate();
    assert!(errs.is_empty(), "{}", errs.join("\n"));
}

#[test]
fn every_started_scene_exists() {
    let missing = common::scenes().missing_required(&common::story());
    assert!(missing.is_empty(), "missing scenes: {missing:?}");
}

/// The 0.2.0 scenes: the game invitation and one scene per easter egg.
#[test]
fn every_new_scene_exists_and_is_short() {
    let scenes = common::scenes();
    let missing = scenes.missing_new();
    assert!(missing.is_empty(), "missing scenes: {missing:?}");
    let mut errs = Vec::new();
    for egg in EasterEgg::ALL {
        let Some(sc) = scenes.get(&egg.scene_id()) else { continue };
        if !(1..=4).contains(&bubbles(sc)) {
            errs.push(format!("{}: {} bubbles, eggs have 1-4", sc.id, bubbles(sc)));
        }
        if sc.advance != Advance::Timed {
            errs.push(format!("{}: eggs advance on a timer", sc.id));
        }
        if gifts(sc) != 0 || sc.cast.contains(&CharacterId::MayMe) {
            errs.push(format!("{}: no gift and no Mây Mẹ in an egg", sc.id));
        }
    }
    if let Some(sc) = scenes.get(GAME_INVITE_SCENE) {
        let labels: Vec<(&str, Option<&ChoiceEffect>)> = sc.steps.iter().flat_map(|st| st.choices.iter().map(|c| (c.label.as_str(), c.effect.as_ref()))).collect();
        if !labels.contains(&("Chơi!", Some(&ChoiceEffect::PlayGame))) || !labels.iter().any(|(l, _)| *l == "Để sau") {
            errs.push(format!("{GAME_INVITE_SCENE}: needs [Chơi!] with the play_game effect and [Để sau]: {labels:?}"));
        }
    }
    assert!(errs.is_empty(), "{}", errs.join("\n"));
}

/// Every ctx-drawn step has at least one line for its speaker (any level, any filters).
#[test]
fn every_ctx_step_has_lines() {
    let lines = common::dialogue().lines;
    let has = |speaker: CharacterId, ctx: Ctx| lines.iter().any(|l| l.speaker == speaker && l.ctx == ctx);
    let mut missing = Vec::new();
    for sc in common::scenes().scenes {
        for st in &sc.steps {
            if let Some(ctx) = st.ctx.filter(|c| !has(st.speaker, *c)) {
                missing.push(format!("{}/{}: no {:?} line for {ctx:?}", sc.id, st.id, st.speaker));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

fn bubbles(sc: &Scene) -> usize {
    sc.steps.iter().filter(|s| s.text.is_some() || s.ctx.is_some()).count()
}

fn gifts(sc: &Scene) -> usize {
    sc.steps.iter().filter(|s| s.action == SceneAction::Gift).count()
}

/// Chapters: 3-6 bubbles, click to advance, exactly one `gift` when the chapter has rewards (none otherwise).
/// Anniversaries: exactly one `gift`. No other scene gives gifts (a gift's accessory always comes from the data).
#[test]
fn chapters_and_gifts_follow_the_data() {
    let scenes = common::scenes();
    let story = common::story();
    let mut errs = Vec::new();
    for ch in &story.chapters {
        let Some(sc) = scenes.get(&ch.scene) else { continue };
        if !(3..=6).contains(&bubbles(sc)) {
            errs.push(format!("{}: {} bubbles, chapters have 3-6", sc.id, bubbles(sc)));
        }
        if sc.advance != Advance::Click {
            errs.push(format!("{}: chapters use advance = \"click\"", sc.id));
        }
        if gifts(sc) != usize::from(!ch.rewards.is_empty()) {
            errs.push(format!("{}: {} gift steps for rewards {:?}", sc.id, gifts(sc), ch.rewards));
        }
    }
    for a in ANNIVERSARIES {
        for id in [a.scene, a.solo_scene] {
            if scenes.get(id).is_some_and(|sc| gifts(sc) != 1) {
                errs.push(format!("{id}: needs exactly one gift step"));
            }
        }
    }
    let gift_owners: Vec<&str> = story.chapters.iter().map(|c| c.scene.as_str()).chain(ANNIVERSARIES.iter().flat_map(|a| [a.scene, a.solo_scene])).collect();
    for sc in scenes.scenes.iter().filter(|sc| gifts(sc) > 0 && !gift_owners.contains(&sc.id.as_str())) {
        errs.push(format!("{}: only chapter and anniversary scenes give gifts", sc.id));
    }
    errs.extend(story.validate_cast(&scenes));
    assert!(errs.is_empty(), "{}", errs.join("\n"));
}

/// Scene literals and quiz text cannot be gated, so outside the chapters they must not name a story fact at all, except in scenes that only play once Mây Mẹ is introduced.
#[test]
fn scenes_and_quiz_do_not_name_story_facts() {
    let story = common::story();
    let mut early = Vec::new();
    for sc in common::scenes().scenes.iter().filter(|sc| !story.chapters.iter().any(|c| c.scene == sc.id)) {
        let told_from = sc.cast.contains(&CharacterId::MayMe).then_some(MAY_ME_FIRST_CHAPTER);
        for st in &sc.steps {
            for fact in st.text.iter().flat_map(|t| common::presumed_facts(t, Some(st.speaker), told_from, false)) {
                early.push(format!("{}/{}: {fact}", sc.id, st.id));
            }
        }
    }
    for q in common::quiz().questions {
        for fact in common::presumed_facts(&q.text, None, None, true).into_iter().chain(common::presumed_facts(&q.explain, None, None, true)) {
            early.push(format!("quiz {}: {fact}", q.id));
        }
    }
    assert!(early.is_empty(), "{}", early.join("\n"));
}

#[test]
fn quiz_has_enough_questions() {
    let n = common::quiz().questions.len();
    assert!(n >= 15, "{n} questions < 15");
}

/// `QuizRun` plays five questions per game and the reminder quiz keeps drawing from the same pool.
#[test]
fn quiz_has_the_extra_questions() {
    let n = common::quiz().questions.len();
    assert!(n >= 30, "{n} questions < 30");
}

#[test]
fn story_5_keeps_the_spec_button_label() {
    let scenes = common::scenes();
    let labels: Vec<&str> = scenes.get("story_5").expect("story_5").steps.iter().flat_map(|st| st.choices.iter().map(|c| c.label.as_str())).collect();
    assert!(labels.contains(&"Không quên Giọt đâu!") && labels.contains(&"Hứa luôn!"), "{labels:?}");
}

#[test]
fn cuc_da_always_says_the_spec_goodbye() {
    let scenes = common::scenes();
    let last = scenes.get("cuc_da_visit").expect("cuc_da_visit").steps.iter().rev().find(|st| st.speaker == CharacterId::CucDa).expect("a Cục Đá step");
    assert_eq!((last.action, last.text.as_deref()), (SceneAction::Exit, Some("Đi đây.")));
}

/// Before chapter 3 every anniversary is celebrated by Giọt alone: a Giọt-only scene of 2-4 bubbles with its own gift and no cloud rain.
#[test]
fn every_anniversary_has_a_solo_scene_without_may_me() {
    let scenes = common::scenes();
    let mut errs = Vec::new();
    for a in ANNIVERSARIES {
        let Some(sc) = scenes.get(a.solo_scene) else {
            errs.push(format!("{}: missing", a.solo_scene));
            continue;
        };
        if sc.cast != [CharacterId::Giot] || sc.steps.iter().any(|st| st.speaker != CharacterId::Giot) {
            errs.push(format!("{}: cast must be giot only", sc.id));
        }
        if !(2..=4).contains(&bubbles(sc)) {
            errs.push(format!("{}: {} bubbles, solo anniversaries have 2-4", sc.id, bubbles(sc)));
        }
        if sc.steps.iter().any(|st| st.action == SceneAction::Rain) {
            errs.push(format!("{}: rain belongs to Mây Mẹ", sc.id));
        }
        if sc.steps.iter().any(|st| st.ctx.is_some()) {
            errs.push(format!("{}: solo scenes use literal text only", sc.id));
        }
    }
    assert!(errs.is_empty(), "{}", errs.join("\n"));
}

/// Every scene that can put Mây Mẹ on screen: her chapter, the later chapters that bring her back and the anniversaries with her; nothing else casts her.
const MAY_ME_CHAPTERS: [u8; 4] = [15, 21, 22, 24];

#[test]
fn may_me_is_cast_only_in_her_chapters_and_the_anniversaries_with_her() {
    let story = common::story();
    let chapter_scene = |id: u8| story.chapter(id).expect("a chapter that casts her").scene.as_str();
    let allowed: Vec<&str> = std::iter::once(chapter_scene(MAY_ME_FIRST_CHAPTER)).chain(MAY_ME_CHAPTERS.map(chapter_scene)).chain(ANNIVERSARIES.iter().map(|a| a.scene)).collect();
    let scenes = common::scenes();
    let mut casting: Vec<&str> = scenes.scenes.iter().filter(|sc| sc.cast.contains(&CharacterId::MayMe)).map(|sc| sc.id.as_str()).collect();
    casting.sort_unstable();
    let mut expected = allowed.clone();
    expected.sort_unstable();
    assert_eq!(casting, expected);
}
