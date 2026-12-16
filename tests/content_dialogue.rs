//! Dialogue content rules (architecture.md § Content style guide).
//! Structural rules plus the coverage minimums over the embedded dialogue.

mod common;

use giot::character::CharacterId;
use giot::dialogue::{validate_lines, AppCategory, Ctx, Feeling, Filter, Line, TimeSlot};
use giot::emotion::Mood;
use giot::events::EventKind;
use giot::garden::PlantKind;
use giot::minigame::GameId;
use giot::seasonal::Season;

#[test]
fn every_line_follows_the_content_rules() {
    let d = common::dialogue();
    let errs = validate_lines(&d.lines);
    assert!(errs.is_empty(), "{}", errs.join("\n"));
}

#[test]
fn after_chapter_names_a_real_chapter() {
    let story = common::story();
    for l in common::dialogue().lines {
        if let Some(c) = l.after_chapter {
            assert!(story.chapter(c).is_some(), "{:?}/{:?} \"{}\": no chapter {c}", l.speaker, l.ctx, l.text);
        }
    }
}

fn eligible_at(l: &Line, level: u8) -> bool {
    l.level <= level && l.max_level.is_none_or(|m| m >= level)
}

/// No targeting besides the ctx's required field, no chapter gate beyond the ctx's own (`Ctx::min_chapter`), not teasing: always pickable once the ctx can be voiced.
fn generic(l: &Line) -> bool {
    let req = l.ctx.required_filter();
    l.mood.is_any()
        && l.time.is_any()
        && l.weekday.is_any()
        && l.season.is_any()
        && (l.feeling.is_any() || req == Some("feeling"))
        && (l.app.is_any() || req == Some("app"))
        && (l.plant.is_any() || req == Some("plant"))
        && l.after_chapter.is_none_or(|c| Some(c) <= l.ctx.min_chapter())
        && !l.teasing
}

fn count(lines: &[Line], f: impl Fn(&Line) -> bool) -> usize {
    lines.iter().filter(|l| f(l)).count()
}

/// Which fallback lines are missing for `ctxs`: for every (speaker, ctx) pair and every level the pair can occur at (from max(ctx, speaker)
/// minimum level), a generic line is eligible; for `required_filter` ctxs, one per value of that field (`plants`, `games`, `events`).
fn missing_fallbacks(ctxs: &[Ctx], plants: &[PlantKind]) -> Vec<String> {
    let lines = common::dialogue().lines;
    let mut missing = Vec::new();
    for &ctx in ctxs {
        for &speaker in ctx.speakers() {
            for level in ctx.min_level().max(speaker.min_level())..=4 {
                let ok = |extra: &dyn Fn(&Line) -> bool| lines.iter().any(|l| l.speaker == speaker && l.ctx == ctx && generic(l) && eligible_at(l, level) && extra(l));
                match ctx.required_filter() {
                    Some("app") => AppCategory::ALL.iter().filter(|a| !ok(&|l| l.app == Filter::Is(**a))).for_each(|a| missing.push(format!("{speaker:?}/{ctx:?} L{level} app {a:?}"))),
                    Some("plant") => plants.iter().filter(|p| !ok(&|l| l.plant == Filter::Is(**p))).for_each(|p| missing.push(format!("{speaker:?}/{ctx:?} L{level} plant {p:?}"))),
                    Some("feeling") => Feeling::ALL.iter().filter(|f| !ok(&|l| l.feeling == Filter::Is(**f))).for_each(|f| missing.push(format!("{speaker:?}/{ctx:?} L{level} feeling {f:?}"))),
                    Some("game") => GameId::ALL.iter().filter(|g| !ok(&|l| l.game == Filter::Is(**g))).for_each(|g| missing.push(format!("{speaker:?}/{ctx:?} L{level} game {g:?}"))),
                    Some("event") => EventKind::ALL.iter().filter(|e| !ok(&|l| l.event == Filter::Is(**e))).for_each(|e| missing.push(format!("{speaker:?}/{ctx:?} L{level} event {e:?}"))),
                    _ if !ok(&|_| true) => missing.push(format!("{speaker:?}/{ctx:?} L{level}")),
                    _ => {}
                }
            }
        }
    }
    missing
}

/// The rule "every Giọt context has a level-1 line", generalized so `Dialogue::pick` never comes back empty, plus the per-ctx line minimums for the 0.2.0 contexts.
#[test]
fn every_speaker_ctx_pair_has_a_fallback_at_every_level() {
    let missing = missing_fallbacks(&Ctx::ALL, &PlantKind::ALL);
    assert!(missing.is_empty(), "no fallback line for:\n{}", missing.join("\n"));
}

#[test]
fn new_ctx_coverage() {
    let lines = common::dialogue().lines;
    let mut short = Vec::new();
    for ctx in Ctx::NEW {
        for &speaker in ctx.speakers() {
            let n = count(&lines, |l| l.speaker == speaker && l.ctx == ctx);
            if n < NEW_CTX_MIN_LINES {
                short.push(format!("{speaker:?}/{ctx:?}: {n} < {NEW_CTX_MIN_LINES}"));
            }
        }
    }
    for g in GameId::ALL {
        let n = count(&lines, |l| l.ctx == Ctx::GameIntro && l.game == Filter::Is(g));
        if n < 2 {
            short.push(format!("game_intro {g:?}: {n} < 2"));
        }
    }
    for e in EventKind::ALL {
        let n = count(&lines, |l| l.ctx == Ctx::EventSay && l.event == Filter::Is(e));
        if n < 2 {
            short.push(format!("event_say {e:?}: {n} < 2"));
        }
    }
    for p in PlantKind::ALL.into_iter().filter(|p| !PlantKind::ORIGINAL.contains(p)) {
        let n = count(&lines, |l| l.ctx == Ctx::PlantIntro && l.plant == Filter::Is(p));
        if n < 2 {
            short.push(format!("plant_intro {p:?}: {n} < 2"));
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
    let giot = count(&lines, |l| l.speaker == CharacterId::Giot);
    assert!(giot >= NEW_GIOT_LINES, "Giọt has {giot} lines < {NEW_GIOT_LINES}");
}

/// Lines per (speaker, new ctx) at least; the event, game and plant filters need two per value on top.
const NEW_CTX_MIN_LINES: usize = 4;
/// Giọt's total once the 0.2.0 content is in (150 before).
const NEW_GIOT_LINES: usize = 450;

#[test]
fn line_count_minimums() {
    let lines = common::dialogue().lines;
    let reachable = common::reachable_pairs();
    let by = |s: CharacterId| count(&lines, |l| l.speaker == s && reachable.contains(&(l.speaker, l.ctx)));
    assert!(by(CharacterId::Giot) >= 150, "Giọt has {} lines", by(CharacterId::Giot));
    for cast in [CharacterId::TraSua, CharacterId::CucDa, CharacterId::MayMe] {
        assert!(by(cast) >= 20, "{cast:?} has {} lines", by(cast));
    }
    assert!(by(CharacterId::Visitor) >= 8, "visitor has {} lines", by(CharacterId::Visitor));
}

#[test]
fn frequent_combinations_have_three_lines() {
    let lines: Vec<Line> = common::dialogue().lines.into_iter().filter(|l| l.speaker == CharacterId::Giot).collect();
    let mut short = Vec::new();
    let mut need = |what: String, n: usize, min: usize| {
        if n < min {
            short.push(format!("{what}: {n} < {min}"));
        }
    };
    let remind = |l: &Line| l.ctx == Ctx::Remind;
    for slot in TimeSlot::ALL {
        need(format!("remind time={slot:?}"), count(&lines, |l| remind(l) && l.time == Filter::Is(slot)), 3);
    }
    for level in 1..=4 {
        need(format!("remind level={level}"), count(&lines, |l| remind(l) && l.level == level), 3);
    }
    for mood in Mood::ALL {
        need(format!("remind mood={mood:?}"), count(&lines, |l| remind(l) && l.mood == Filter::Is(mood)), 3);
    }
    need("drank".into(), count(&lines, |l| l.ctx == Ctx::Drank), 8);
    for ctx in [Ctx::Later, Ctx::Ignored, Ctx::Pet, Ctx::Poke, Ctx::Summon, Ctx::EndOfDay, Ctx::RemindNag, Ctx::GardenWater] {
        need(format!("{ctx:?}"), count(&lines, |l| l.ctx == ctx), 3);
    }
    for f in Feeling::ALL {
        need(format!("morning_reply {f:?}"), count(&lines, |l| l.ctx == Ctx::MorningReply && l.feeling == Filter::Is(f)), 2);
    }
    for s in Season::ALL {
        need(format!("season {s:?}"), count(&lines, |l| l.season == Filter::Is(s)), 3);
    }
    need("after_chapter 8 (season 2)".into(), count(&lines, |l| l.after_chapter == Some(8)), 6);
    assert!(short.is_empty(), "{}", short.join("\n"));
}

/// Every line is gated at or after the chapter that reveals each story fact it names (`common::STORY_FACTS`).
#[test]
fn story_reveals_are_not_voiced_before_their_chapter() {
    let early: Vec<String> = common::dialogue()
        .lines
        .iter()
        .flat_map(|l| common::presumed_facts(&l.text, Some(l.speaker), l.after_chapter.max(l.ctx.min_chapter()), false).into_iter().map(move |fact| format!("{:?}/{:?} \"{}\": {fact}", l.speaker, l.ctx, l.text)))
        .collect();
    assert!(early.is_empty(), "lines naming a story fact before its chapter:\n{}", early.join("\n"));
}

/// Every (speaker, ctx) with lines is voiced by a scene step or by code, so no line counts toward a minimum on paper only.
#[test]
fn every_dialogue_ctx_is_reachable() {
    let reachable = common::reachable_pairs();
    let mut dead: Vec<String> = common::dialogue().lines.iter().filter(|l| !reachable.contains(&(l.speaker, l.ctx))).map(|l| format!("{:?}/{:?}", l.speaker, l.ctx)).collect();
    dead.dedup();
    assert!(dead.is_empty(), "no scene step or code voices:\n{}", dead.join("\n"));
}

#[test]
fn drifted_spellings_are_gone() {
    for l in common::dialogue().lines {
        for bad in ["hổng", "nhen", "Cả nhóm"] {
            assert!(!l.text.contains(bad), "\"{}\" uses \"{bad}\"", l.text);
        }
    }
}
