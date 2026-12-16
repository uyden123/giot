//! "Hành trình về biển": chapter metadata (`assets/story.toml`) and the unlock/queue rules.
//! Chapter dialogue lives in scenes.toml (`story_<id>`), so a new season is data only.
//! Tests: unlock order and chapter queue. `parse`, `embedded`, `chapter` and `validate` are what the content tests depend on.

use crate::character::accessory::AccessoryKind;
use crate::time::Date;
use serde::{Deserialize, Serialize};

pub const EMBEDDED_STORY: &str = include_str!("../assets/story.toml");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// Told at the very first appearance (chapter 0).
    FirstRun,
    /// Eligible when `min_cups` and `min_level` are met and the previous chapter was told; told at the next appearance.
    Threshold,
    /// Becomes eligible like `Threshold` on day D; told at the first appearance on the first work day after D.
    NextWorkday,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayMode {
    /// Giọt is away all day: reminders become postcards, Cục Đá keeps the garden.
    Trip,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chapter {
    pub id: u8,
    pub title: String,
    pub season: u8,
    /// Lifetime cups required.
    pub min_cups: u64,
    pub min_level: u8,
    pub trigger: Trigger,
    /// Scene id in scenes.toml.
    pub scene: String,
    /// Accessories unlocked when told for the first time (not on replay).
    #[serde(default)]
    pub rewards: Vec<AccessoryKind>,
    /// Applies to the whole day the chapter is told.
    #[serde(default)]
    pub day_mode: Option<DayMode>,
    /// Season that becomes active after this chapter.
    #[serde(default)]
    pub opens_season: Option<u8>,
    /// Extra unlock rules besides `min_cups` and `min_level`; every one must hold (seasons 2 and 3: streaks, stickers, harvests, a side character met...).
    #[serde(default)]
    pub requires: Vec<crate::unlock::Unlock>,
    /// Cast the chapter brings (informational: `Story::validate` checks each is in the chapter's scene).
    #[serde(default)]
    pub cast: Vec<crate::character::CharacterId>,
    /// Dew paid when the chapter is told for the first time (`economy::EarnSource::Chapter` base); 0 = the default amount.
    #[serde(default)]
    pub dew: u32,
    /// Items granted with the accessories in `rewards` on the first full telling (pots, seeds, fertilizers, decorations, skins).
    #[serde(default)]
    pub items: Vec<crate::economy::ItemRef>,
}

impl Chapter {
    /// Every extra rule in `requires` holds for `facts` (vacuously true when there are none).
    pub fn requires_met(&self, facts: &crate::unlock::UnlockFacts) -> bool {
        self.requires.iter().all(|rule| rule.met(facts))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoryFile {
    #[serde(default, rename = "chapter")]
    pub chapters: Vec<Chapter>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingChapter {
    pub id: u8,
    pub eligible_on: Date,
}

/// Persisted in memory.toml (`[story]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoryProgress {
    /// Chapters told at least once, ascending.
    pub told: Vec<u8>,
    /// Eligible, not yet told, in order.
    pub queue: Vec<PendingChapter>,
    /// Date of the trip day (chapter with `day_mode = trip`), if it is today or was.
    pub trip_day: Option<Date>,
    /// Active season (1 until chapter 8 opens season 2).
    pub season: u8,
}

impl Default for StoryProgress {
    fn default() -> Self {
        StoryProgress { told: Vec::new(), queue: Vec::new(), trip_day: None, season: 1 }
    }
}

/// Facts the unlock rule needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoryInput {
    pub total_cups: u64,
    pub level: u8,
    pub today: Date,
    pub is_workday: bool,
    /// The snapshot `Chapter::requires` is checked against (`UnlockFacts::from_memory`).
    pub facts: crate::unlock::UnlockFacts,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Story {
    pub chapters: Vec<Chapter>,
}

impl Story {
    pub fn parse(text: &str) -> Result<Story, String> {
        toml::from_str::<StoryFile>(text).map(|f| Story { chapters: f.chapters }).map_err(|e| e.to_string())
    }

    pub fn embedded() -> Result<Story, String> {
        Story::parse(EMBEDDED_STORY)
    }

    pub fn chapter(&self, id: u8) -> Option<&Chapter> {
        self.chapters.iter().find(|c| c.id == id)
    }

    /// Appends newly eligible chapters to `progress.queue` (strict id order, one predecessor at a time). Returns the ids added.
    pub fn refresh(&self, progress: &mut StoryProgress, input: StoryInput) -> Vec<u8> {
        progress.queue.retain(|p| self.chapter(p.id).is_some() && !progress.told.contains(&p.id));
        let mut added = Vec::new();
        let mut prev: Option<&Chapter> = None;
        for c in &self.chapters {
            let prev_told = prev.is_none_or(|p| progress.told.contains(&p.id));
            let known = progress.told.contains(&c.id) || progress.queue.iter().any(|p| p.id == c.id);
            if prev_told && !known && input.total_cups >= c.min_cups && input.level >= c.min_level && c.requires_met(&input.facts) {
                // A late refresh must not push the chapter after a trip one day further than "the work day after the trip".
                let eligible_on = match (prev.and_then(|p| p.day_mode), progress.trip_day) {
                    (Some(DayMode::Trip), Some(trip)) if trip <= input.today => trip,
                    _ => input.today,
                };
                progress.queue.push(PendingChapter { id: c.id, eligible_on });
                added.push(c.id);
            }
            prev = Some(c);
        }
        added
    }

    /// Chapter to tell at this appearance, honoring `NextWorkday` (only on a work day after `eligible_on`). Nothing on the trip day.
    pub fn next_to_tell(&self, progress: &StoryProgress, input: StoryInput) -> Option<u8> {
        if self.is_trip_day(progress, input.today) {
            return None;
        }
        let pending = progress.queue.iter().find(|p| !progress.told.contains(&p.id))?;
        let chapter = self.chapter(pending.id)?;
        if !chapter.requires_met(&input.facts) {
            return None;
        }
        match chapter.trigger {
            Trigger::NextWorkday if !(input.is_workday && input.today > pending.eligible_on) => None,
            _ => Some(chapter.id),
        }
    }

    /// Called only when the chapter's scene ran to its end (an abandoned telling stays queued). Marks told,
    /// dequeues, sets `trip_day` / `season`; returns the first-time rewards. Never called for a replay.
    pub fn mark_told(&self, progress: &mut StoryProgress, id: u8, today: Date) -> Vec<AccessoryKind> {
        let Some(chapter) = self.chapter(id) else { return Vec::new() };
        progress.queue.retain(|p| p.id != id);
        if progress.told.contains(&id) {
            return Vec::new();
        }
        let at = progress.told.partition_point(|&t| t < id);
        progress.told.insert(at, id);
        if chapter.day_mode == Some(DayMode::Trip) {
            progress.trip_day = Some(today);
        }
        if let Some(season) = chapter.opens_season {
            progress.season = progress.season.max(season);
        }
        chapter.rewards.clone()
    }

    pub fn is_trip_day(&self, progress: &StoryProgress, today: Date) -> bool {
        progress.trip_day == Some(today)
    }

    /// (id, title) of told chapters for "Kể chuyện lại ▸", in story order.
    pub fn told_titles(&self, progress: &StoryProgress) -> Vec<(u8, String)> {
        self.chapters.iter().filter(|c| progress.told.contains(&c.id)).map(|c| (c.id, c.title.clone())).collect()
    }

    /// Structural checks: exactly chapters 0..=24 in order, season by id range (1: 0..=8, 2: 9..=16, 3: 17..=24), `opens_season` only on 8 and 16
    /// and always the next season, `min_cups`/`min_level` non-decreasing, exactly one `first_run` (chapter 0), levels 1..=4, scene `story_<id>`,
    /// titles of 1..=`TITLE_MAX_CHARS` chars, valid and non-repeating `items`/`rewards`, `requires` never naming a chapter at or after itself.
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        if self.chapters.len() != CHAPTER_COUNT {
            errs.push(format!("story needs {CHAPTER_COUNT} chapters (0..={}), has {}", CHAPTER_COUNT - 1, self.chapters.len()));
        }
        for (i, c) in self.chapters.iter().enumerate() {
            let mut bad = |what: &str| errs.push(format!("chapter {}: {what}", c.id));
            if c.id as usize != i {
                bad("ids must be 0..n in order");
            }
            if !(1..=4).contains(&c.min_level) {
                bad("min_level outside 1..=4");
            }
            if c.scene != format!("story_{}", c.id) {
                bad("scene must be story_<id>");
            }
            if c.season != season_of(c.id) {
                bad("season does not match its id range");
            }
            if c.opens_season != opens_season_of(c.id) {
                bad("opens_season belongs only on chapter 8 (season 2) and 16 (season 3)");
            }
            if (c.trigger == Trigger::FirstRun) != (i == 0) {
                bad("exactly chapter 0 is first_run");
            }
            let title_chars = c.title.chars().count();
            if title_chars == 0 || title_chars > TITLE_MAX_CHARS {
                bad("title must be 1..=30 chars");
            }
            if c.requires.iter().any(|r| matches!(r, crate::unlock::Unlock::Chapter(n) if *n >= c.id)) {
                bad("requires names a chapter that is not told before it");
            }
            if has_repeat(&c.rewards) || has_repeat(&c.items) {
                bad("rewards and items must not repeat");
            }
            if c.items.iter().any(|item| !item_is_valid(*item)) {
                bad("items names a pot or decoration that does not exist");
            }
        }
        for w in self.chapters.windows(2) {
            if w[1].min_cups < w[0].min_cups || w[1].min_level < w[0].min_level {
                errs.push(format!("chapter {}: thresholds must not decrease", w[1].id));
            }
        }
        errs
    }

    /// Chapters whose scene exists but does not list every actor in `cast`; a missing scene is `Scenes::missing_required`'s to report.
    pub fn validate_cast(&self, scenes: &crate::scene::Scenes) -> Vec<String> {
        let mut errs = Vec::new();
        for c in &self.chapters {
            let Some(scene) = scenes.get(&c.scene) else { continue };
            for who in c.cast.iter().filter(|who| !scene.cast.contains(who)) {
                errs.push(format!("chapter {}: cast {who:?} is not in scene {}", c.id, c.scene));
            }
        }
        errs
    }
}

pub const CHAPTER_COUNT: usize = 25;
pub const TITLE_MAX_CHARS: usize = 30;

/// Season 1 is chapters 0..=8, season 2 is 9..=16, season 3 is 17..=24.
fn season_of(id: u8) -> u8 {
    match id {
        0..=8 => 1,
        9..=16 => 2,
        _ => 3,
    }
}

fn opens_season_of(id: u8) -> Option<u8> {
    match id {
        8 => Some(2),
        16 => Some(3),
        _ => None,
    }
}

fn has_repeat<T: PartialEq>(list: &[T]) -> bool {
    list.iter().enumerate().any(|(i, a)| list[..i].contains(a))
}

fn item_is_valid(item: crate::economy::ItemRef) -> bool {
    use crate::economy::ItemRef;
    match item {
        ItemRef::Pot(pot) => pot.is_valid(),
        ItemRef::Decor(decor) => usize::from(decor.0) < crate::tuning::HOUSE_DECOR_MAX,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_story_is_valid() {
        let s = Story::embedded().expect("story.toml parses");
        assert_eq!(s.validate(), Vec::<String>::new());
        assert_eq!(s.chapter(4).map(|c| c.rewards.clone()), Some(vec![AccessoryKind::WaterStar]));
    }

    fn story() -> Story {
        Story::embedded().expect("story.toml parses")
    }

    /// 2027-03-01 is a Monday.
    fn day(d: u8) -> Date {
        Date::new(2027, 3, d).expect("valid test date")
    }

    fn input(total_cups: u64, level: u8, today: Date) -> StoryInput {
        StoryInput { total_cups, level, today, is_workday: !today.weekday().is_weekend(), facts: Default::default() }
    }

    fn told_through(last: u8) -> StoryProgress {
        StoryProgress { told: (0..=last).collect(), ..StoryProgress::default() }
    }

    #[test]
    fn chapters_unlock_one_at_a_time_in_strict_order() {
        let s = story();
        let mut p = StoryProgress::default();
        let rich = input(10_000, 4, day(2));
        for id in 0..=6u8 {
            assert_eq!(s.refresh(&mut p, rich), vec![id], "only the chapter after the last told one is queued");
            assert_eq!(s.refresh(&mut p, rich), Vec::<u8>::new(), "a queued chapter is not queued twice");
            assert_eq!(s.next_to_tell(&p, rich), Some(id));
            s.mark_told(&mut p, id, rich.today);
            assert!(p.queue.is_empty());
        }
        assert_eq!(p.told, (0..=6).collect::<Vec<u8>>());
    }

    #[test]
    fn thresholds_need_both_cups_and_level() {
        let s = story();
        let mut p = told_through(1);
        assert!(s.refresh(&mut p, input(29, 2, day(2))).is_empty(), "chapter 2 needs 30 cups");
        assert!(s.refresh(&mut p, input(30, 1, day(2))).is_empty(), "chapter 2 needs level 2");
        assert_eq!(s.refresh(&mut p, input(30, 2, day(2))), vec![2]);
        assert_eq!(p.queue, vec![PendingChapter { id: 2, eligible_on: day(2) }]);
    }

    #[test]
    fn first_appearance_tells_chapter_zero() {
        let s = story();
        let mut p = StoryProgress::default();
        let first = input(0, 1, day(1));
        assert_eq!(s.refresh(&mut p, first), vec![0]);
        assert_eq!(s.next_to_tell(&p, first), Some(0));
    }

    #[test]
    fn an_abandoned_telling_stays_queued_until_it_finishes() {
        let s = story();
        let mut p = told_through(0);
        let at = input(12, 1, day(2));
        s.refresh(&mut p, at);
        assert_eq!(s.next_to_tell(&p, at), Some(1));
        let later = input(14, 1, day(3));
        assert!(s.refresh(&mut p, later).is_empty());
        assert_eq!(s.next_to_tell(&p, later), Some(1), "still owed after an unfinished telling");
        assert_eq!(p.queue.len(), 1);
    }

    #[test]
    fn trip_waits_for_the_next_workday_and_the_return_follows_the_trip() {
        let s = story();
        let mut p = told_through(6);
        let fri = input(300, 4, day(5));
        assert_eq!(s.refresh(&mut p, fri), vec![7]);
        assert_eq!(s.next_to_tell(&p, fri), None, "not on the day it became eligible");
        assert_eq!(s.next_to_tell(&p, input(300, 4, day(6))), None, "not on a weekend");
        let mon = input(305, 4, day(8));
        assert_eq!(s.next_to_tell(&p, mon), Some(7));
        assert!(s.mark_told(&mut p, 7, mon.today).is_empty());
        assert!(s.is_trip_day(&p, day(8)));
        assert!(!s.is_trip_day(&p, day(9)) && !s.is_trip_day(&p, day(5)));

        assert_eq!(s.refresh(&mut p, mon), vec![8]);
        assert_eq!(s.next_to_tell(&p, mon), None, "nothing else is told on the trip day");
        let tue = input(310, 4, day(9));
        assert_eq!(s.next_to_tell(&p, tue), Some(8));
        assert_eq!(s.mark_told(&mut p, 8, tue.today), vec![AccessoryKind::Seashell]);
        assert_eq!(p.season, 2);
        assert_eq!(s.refresh(&mut p, tue), Vec::<u8>::new(), "season 1 has no chapter after 8");
    }

    #[test]
    fn a_late_refresh_still_brings_giot_back_the_workday_after_the_trip() {
        let s = story();
        let mut p = told_through(6);
        s.refresh(&mut p, input(300, 4, day(4)));
        s.mark_told(&mut p, 7, day(5));
        let mon = input(300, 4, day(8));
        assert_eq!(s.refresh(&mut p, mon), vec![8]);
        assert_eq!(p.queue[0].eligible_on, day(5), "eligibility dates from the trip day, not from the late refresh");
        assert_eq!(s.next_to_tell(&p, mon), Some(8));
    }

    #[test]
    fn rewards_come_only_with_the_first_telling() {
        let s = story();
        let mut p = told_through(3);
        assert_eq!(s.mark_told(&mut p, 4, day(2)), vec![AccessoryKind::WaterStar]);
        assert!(s.mark_told(&mut p, 4, day(3)).is_empty());
        assert!(s.mark_told(&mut p, 42, day(3)).is_empty(), "unknown chapters change nothing");
        assert_eq!(p.told, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn stale_queue_entries_from_disk_are_dropped() {
        let s = story();
        let mut p = told_through(2);
        p.queue = vec![PendingChapter { id: 1, eligible_on: day(1) }, PendingChapter { id: 99, eligible_on: day(1) }];
        assert_eq!(s.refresh(&mut p, input(60, 2, day(2))), vec![3]);
        assert_eq!(p.queue.iter().map(|q| q.id).collect::<Vec<_>>(), vec![3]);
    }

    #[test]
    fn told_titles_follow_story_order() {
        let s = story();
        let p = StoryProgress { told: vec![2, 0, 1], ..StoryProgress::default() };
        let titles = s.told_titles(&p);
        assert_eq!(titles.iter().map(|(id, _)| *id).collect::<Vec<_>>(), vec![0, 1, 2]);
        assert_eq!(titles[0].1, "Xin chào");
    }

    #[test]
    fn fresh_progress_is_in_season_one() {
        assert_eq!(StoryProgress::default().season, 1);
        let parsed: StoryProgress = toml::from_str("told = [0]").expect("partial [story] parses");
        assert_eq!((parsed.season, parsed.told), (1, vec![0]));
    }

    fn full_facts() -> crate::unlock::UnlockFacts {
        crate::unlock::UnlockFacts {
            level: 4,
            total_cups: 100_000,
            streak: 99,
            quests_done: 999,
            stickers_found: 999,
            sticker_sets_complete: u16::MAX,
            achievements: u64::MAX,
            eggs: u64::MAX,
            eggs_found: 99,
            plants_harvested: u32::MAX,
            harvest_total: 999,
            games_played: 999,
            games_won: 999,
            pomodoros: 99,
            performances: 99,
            facts_told: 999,
            chapters_told: u32::MAX,
            met: u16::MAX,
            days_known: 9999,
        }
    }

    #[test]
    fn the_embedded_story_has_chapters_zero_to_twenty_four_in_three_seasons() {
        let s = story();
        assert_eq!(s.chapters.iter().map(|c| c.id).collect::<Vec<_>>(), (0..=24).collect::<Vec<u8>>());
        assert_eq!(s.chapters.iter().filter(|c| c.season == 2).map(|c| c.id).collect::<Vec<_>>(), (9..=16).collect::<Vec<u8>>());
        assert_eq!(s.chapters.iter().filter(|c| c.season == 3).map(|c| c.id).collect::<Vec<_>>(), (17..=24).collect::<Vec<u8>>());
        assert_eq!((s.chapter(9).map(|c| c.min_cups), s.chapter(16).map(|c| c.min_cups)), (Some(400), Some(1500)));
        assert_eq!((s.chapter(17).map(|c| c.min_cups), s.chapter(24).map(|c| c.min_cups)), (Some(1600), Some(3500)));
        assert_eq!((s.chapter(8).and_then(|c| c.opens_season), s.chapter(16).and_then(|c| c.opens_season)), (Some(2), Some(3)));
        assert!(s.chapters[9..].iter().all(|c| c.dew > 0 && !c.items.is_empty() && !c.cast.is_empty()));
    }

    #[test]
    fn requires_gate_both_the_queue_and_the_telling() {
        let s = story();
        let gated = s.chapters.iter().find(|c| !c.requires.is_empty()).expect("a season 2 chapter has requires");
        let mut p = told_through(gated.id - 1);
        let rich_cups = input(100_000, 4, day(2));
        assert!(s.refresh(&mut p, rich_cups).is_empty(), "cups and level alone do not open it");
        let with_facts = StoryInput { facts: full_facts(), ..rich_cups };
        assert_eq!(s.refresh(&mut p, with_facts), vec![gated.id]);
        assert_eq!(s.next_to_tell(&p, rich_cups), None, "queued, but the rule no longer holds");
        assert_eq!(s.next_to_tell(&p, with_facts), Some(gated.id));
    }

    #[test]
    fn validate_catches_misplaced_seasons_titles_items_and_casts() {
        let mut s = story();
        s.chapters[12].season = 3;
        s.chapters[16].opens_season = None;
        s.chapters[10].title = "x".repeat(31);
        s.chapters[11].items = vec![crate::economy::ItemRef::Pot(crate::pots::PotId(200))];
        s.chapters[13].rewards = vec![AccessoryKind::Bell, AccessoryKind::Bell];
        s.chapters[14].requires = vec![crate::unlock::Unlock::Chapter(14)];
        let errs = s.validate().join("\n");
        for expected in ["chapter 12: season", "chapter 16: opens_season", "chapter 10: title", "chapter 11: items", "chapter 13: rewards", "chapter 14: requires"] {
            assert!(errs.contains(expected), "{expected} not reported in {errs}");
        }
        s.chapters.pop();
        assert!(s.validate().iter().any(|e| e.contains("25 chapters")));
    }

    #[test]
    fn cast_must_be_listed_in_the_chapter_scene() {
        use crate::scene::{Advance, Scene, Scenes};
        let s = story();
        let scene_for = |c: &Chapter, cast| Scene { id: c.scene.clone(), cast, advance: Advance::default(), steps: Vec::new() };
        let full = Scenes { scenes: s.chapters.iter().map(|c| scene_for(c, c.cast.clone())).collect() };
        assert_eq!(s.validate_cast(&full), Vec::<String>::new());
        let sun = s.chapters.iter().find(|c| c.cast.contains(&crate::character::CharacterId::OngMatTroi)).expect("a sun chapter");
        let short = Scenes { scenes: vec![scene_for(sun, Vec::new())] };
        assert_eq!(s.validate_cast(&short).len(), sun.cast.len());
        assert!(s.validate_cast(&Scenes::default()).is_empty(), "missing scenes are reported elsewhere");
    }
}
