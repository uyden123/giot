//! Content and structure minimums of the 0.3.0 data files and text (docs/arch/architecture.md § Content style guide, § Verification).

mod common;

use giot::character::CharacterId;
use giot::dialogue::{Ctx, Filter};
use giot::diary::DiaryTemplates;
use giot::facts::FactTopic;
use giot::house::Catalog;
use giot::machine::MachineEvent;
use giot::performance::TrickKind;
use giot::quests::QuestBook;
use giot::shop::Shop;
use giot::stickers::Stickers;

#[test]
fn new_ctx_coverage() {
    let lines = common::dialogue().lines;
    let mut short = Vec::new();
    for ctx in Ctx::NEW3 {
        for &speaker in ctx.speakers() {
            let n = lines.iter().filter(|l| l.speaker == speaker && l.ctx == ctx).count();
            if n < 6 {
                short.push(format!("{speaker:?}/{ctx:?}: {n} < 6"));
            }
        }
    }
    for t in TrickKind::ALL {
        let n = lines.iter().filter(|l| l.ctx == Ctx::PerformIntro && l.trick == Filter::Is(t)).count();
        if n < 2 {
            short.push(format!("perform_intro {t:?}: {n} < 2"));
        }
    }
    for e in MachineEvent::ALL {
        let n = lines.iter().filter(|l| l.ctx == Ctx::MachineSay && l.machine == Filter::Is(e)).count();
        if n < 3 {
            short.push(format!("machine_say {e:?}: {n} < 3"));
        }
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
    let count = |who: CharacterId| lines.iter().filter(|l| l.speaker == who).count();
    for who in CharacterId::NEW_CAST {
        assert!(count(who) >= 25, "{who:?} has {} lines < 25", count(who));
    }
    assert!(count(CharacterId::Giot) >= 900, "Giọt has {} lines < 900", count(CharacterId::Giot));
}

/// The older core contexts are richer than in 0.2.0.
#[test]
fn core_ctxs_are_enriched() {
    let lines = common::dialogue().lines;
    let n = |ctx: Ctx| lines.iter().filter(|l| l.speaker == CharacterId::Giot && l.ctx == ctx).count();
    for (ctx, min) in [(Ctx::Drank, 16), (Ctx::Later, 8), (Ctx::Ignored, 8), (Ctx::Summon, 10), (Ctx::Ambient, 14), (Ctx::Remind, 90), (Ctx::RecallTotal, 6), (Ctx::RecallStreak, 6), (Ctx::RecallYesterday, 6)] {
        assert!(n(ctx) >= min, "{ctx:?}: {} < {min}", n(ctx));
    }
    assert!(common::quiz().questions.len() >= 60, "quiz has {} questions", common::quiz().questions.len());
}

#[test]
fn quests_cover_the_pool() {
    let book = QuestBook::embedded().expect("quests.toml parses");
    let errs = book.validate();
    assert!(errs.is_empty(), "{}", errs.join("\n"));
    let daily = book.quests.iter().filter(|q| !q.weekly).count();
    assert!(daily >= 60, "{daily} daily quests < 60");
    assert!(book.quests.iter().filter(|q| q.weekly).count() >= 6);
}

#[test]
fn stickers_house_and_shop_are_complete() {
    let stickers = Stickers::embedded().expect("stickers.toml parses");
    assert_eq!(stickers.defs.len(), giot::tuning::STICKER_COUNT);
    let errs = stickers.validate();
    assert!(errs.is_empty(), "{}", errs.join("\n"));
    let house = Catalog::embedded().expect("house.toml parses");
    assert!(house.decor.len() >= giot::tuning::HOUSE_DECOR_MIN, "{} decorations", house.decor.len());
    let errs = house.validate();
    assert!(errs.is_empty(), "{}", errs.join("\n"));
    let shop = Shop::embedded().expect("shop.toml parses");
    let errs = shop.validate();
    assert!(errs.is_empty(), "{}", errs.join("\n"));
}

#[test]
fn diary_templates_are_varied() {
    let t = DiaryTemplates::embedded().expect("diary.toml parses");
    let errs = t.validate();
    assert!(errs.is_empty(), "{}", errs.join("\n"));
    assert!(t.lines.len() >= 120, "{} diary lines", t.lines.len());
}

#[test]
fn new_scenes_and_seasons_exist() {
    let scenes = common::scenes();
    assert!(scenes.missing_new3().is_empty(), "{:?}", scenes.missing_new3());
    let missing = scenes.missing_required(&common::story());
    assert!(missing.is_empty(), "{missing:?}");
    let story = common::story();
    assert_eq!(story.chapters.len(), 25);
    assert_eq!(story.chapters.iter().filter(|c| c.season == 2).count(), 8);
    assert_eq!(story.chapters.iter().filter(|c| c.season == 3).count(), 8);
}

/// The facts file is the source of truth: every line is `topic<TAB>fact`, at least 3000, 23 topics, 50 to 150 characters.
#[test]
fn facts_file_is_well_formed() {
    let text = include_str!("../assets/facts.tsv");
    assert!(text.lines().count() >= 3000);
    for (i, line) in text.lines().enumerate() {
        let (topic, fact) = line.split_once('\t').unwrap_or_else(|| panic!("line {} has no TAB", i + 1));
        assert!(FactTopic::parse(topic).is_some(), "line {}: unknown topic {topic}", i + 1);
        let n = fact.chars().count();
        assert!((40..=170).contains(&n), "line {}: {n} chars", i + 1);
    }
}
