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
            if prev_told && !known && input.total_cups >= c.min_cups && input.level >= c.min_level {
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

    /// Structural checks: ids 0..n contiguous, `min_cups`/`min_level` non-decreasing, exactly one `first_run` (chapter
    /// 0), levels 1..=4, scene ids non-empty and unique, `opens_season` above `season`.
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        for (i, c) in self.chapters.iter().enumerate() {
            if c.id as usize != i {
                errs.push(format!("chapter {}: ids must be 0..n in order", c.id));
            }
            if !(1..=4).contains(&c.min_level) {
                errs.push(format!("chapter {}: min_level outside 1..=4", c.id));
            }
            if c.scene.is_empty() || self.chapters.iter().filter(|o| o.scene == c.scene).count() > 1 {
                errs.push(format!("chapter {}: scene id empty or shared", c.id));
            }
            if c.opens_season.is_some_and(|s| s <= c.season) {
                errs.push(format!("chapter {}: opens_season must be above season", c.id));
            }
            if (c.trigger == Trigger::FirstRun) != (i == 0) {
                errs.push(format!("chapter {}: exactly chapter 0 is first_run", c.id));
            }
        }
        for w in self.chapters.windows(2) {
            if w[1].min_cups < w[0].min_cups || w[1].min_level < w[0].min_level {
                errs.push(format!("chapter {}: thresholds must not decrease", w[1].id));
            }
        }
        errs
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
        StoryInput { total_cups, level, today, is_workday: !today.weekday().is_weekend() }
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
}
