//! Daily quests and the weekly bonus quest (docs/arch/architecture.md § Progress).
//! Three quests are drawn each morning from the pool in `assets/quests.toml` (at least 60 kinds), varied by relationship level and weekday; progress is fed by `QuestEvent`s
//! the world emits as things happen; a finished quest pastes a sticker (`stickers`). Pure: draws take an rng, events return updates, nothing reads a clock.

use crate::stickers::StickerSet;
use crate::time::{Date, Weekday};
use crate::tuning::{QUESTS_PER_DAY, QUEST_POOL_MIN};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const RECENT_MAX: usize = 12;
const WEEKDAY_FAVOR_WEIGHT: u32 = 3;

pub const EMBEDDED_QUESTS: &str = include_str!("../assets/quests.toml");

/// What a quest counts. One metric per kind of thing the player or Giọt does; a quest is a metric plus a target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestMetric {
    Cups,
    /// Cups drunk before 10:00.
    CupsMorning,
    /// Cups drunk after the lunch break ends.
    CupsAfternoon,
    GoalReached,
    Pets,
    Pokes,
    Tickles,
    DoubleClicks,
    WheelNotches,
    Throws,
    HighFives,
    FunGestures,
    GamesPlayed,
    GamesWon,
    /// Different minigames played today.
    GamesDistinct,
    EventsSeen,
    EggsFound,
    PlantTouches,
    WeedsPulled,
    PestsFlicked,
    FriendsMet,
    Waterings,
    Harvests,
    QuizRight,
    HideSeekPlayed,
    FactsTold,
    FactsLiked,
    Performances,
    Pomodoros,
    Visits,
    /// Teases sent to coworkers (teasing back included).
    Teases,
    /// Our Giọt sent over to a coworker.
    VisitsOut,
    Summons,
    OutfitChanges,
    DecorPlaced,
    StickerBookOpened,
    MorningAnswered,
}

impl QuestMetric {
    fn needs_garden(self) -> bool {
        matches!(self, QuestMetric::PlantTouches | QuestMetric::WeedsPulled | QuestMetric::PestsFlicked | QuestMetric::FriendsMet | QuestMetric::Waterings | QuestMetric::Harvests)
    }

    fn needs_minigames(self) -> bool {
        matches!(self, QuestMetric::GamesPlayed | QuestMetric::GamesWon | QuestMetric::GamesDistinct)
    }

    /// Counted only from coworkers on the LAN.
    fn needs_lan(self) -> bool {
        matches!(self, QuestMetric::Visits | QuestMetric::Teases | QuestMetric::VisitsOut)
    }

    /// False when the feature the metric counts is switched off.
    pub fn is_available(self, facts: &DrawFacts) -> bool {
        (facts.garden || !self.needs_garden()) && (facts.minigames || !self.needs_minigames()) && (facts.lan || !self.needs_lan())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestGroup {
    Drinking,
    Playing,
    Garden,
    Eggs,
    Games,
    Petting,
    Events,
    Social,
    Focus,
    Style,
}

impl QuestGroup {
    /// The sticker set a quest of this group pays from first (`Stickers::draw_quest_reward`).
    pub fn sticker_set(self) -> StickerSet {
        match self {
            QuestGroup::Drinking => StickerSet::Water,
            QuestGroup::Playing => StickerSet::Party,
            QuestGroup::Garden => StickerSet::Garden,
            QuestGroup::Eggs => StickerSet::Sky,
            QuestGroup::Games => StickerSet::Games,
            QuestGroup::Petting => StickerSet::Treats,
            QuestGroup::Events => StickerSet::Seasons,
            QuestGroup::Social => StickerSet::Friends,
            QuestGroup::Focus => StickerSet::Sea,
            QuestGroup::Style => StickerSet::Home,
        }
    }
}

/// One `[[quest]]` of quests.toml. Unknown keys are errors.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestDef {
    /// Stable, stored in memory.
    pub id: String,
    /// The card line, <= 40 chars; `{n}` is replaced by the drawn target.
    pub title: String,
    pub metric: QuestMetric,
    pub group: QuestGroup,
    /// Target per relationship level 1..=4 (a 4-entry list; a single entry repeats for every level).
    pub target: Vec<u32>,
    #[serde(default = "one")]
    pub min_level: u8,
    /// Empty = any weekday.
    #[serde(default)]
    pub weekdays: Vec<Weekday>,
    /// Weekly bonus quest pool instead of the daily pool.
    #[serde(default)]
    pub weekly: bool,
}

fn one() -> u8 {
    1
}

impl QuestDef {
    pub fn target_for(&self, level: u8) -> u32 {
        let i = usize::from(level.clamp(1, 4)) - 1;
        self.target.get(i).or(self.target.last()).copied().unwrap_or(1).max(1)
    }

    /// The card line with `{n}` replaced by `target`.
    pub fn title_for(&self, target: u32) -> String {
        self.title.replace("{n}", &target.to_string())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestFile {
    #[serde(default, rename = "quest")]
    pub quests: Vec<QuestDef>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuestBook {
    pub quests: Vec<QuestDef>,
}

/// What a draw may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawFacts {
    pub level: u8,
    pub today: Date,
    /// The garden is on, minigames are on, LAN is active, the story allows pomodoro: quests that need a switched-off feature are never drawn.
    pub garden: bool,
    pub minigames: bool,
    pub lan: bool,
}

impl QuestBook {
    pub fn parse(text: &str) -> Result<QuestBook, String> {
        toml::from_str::<QuestFile>(text).map(|f| QuestBook { quests: f.quests }).map_err(|e| e.to_string())
    }

    pub fn embedded() -> Result<QuestBook, String> {
        QuestBook::parse(EMBEDDED_QUESTS)
    }

    pub fn get(&self, id: &str) -> Option<&QuestDef> {
        self.quests.iter().find(|q| q.id == id)
    }

    /// Structural errors: unique ids, title length and `{n}` only, 1 or 4 non-decreasing targets, `min_level` 1..=4, no weekday list on a weekly quest; the pool size is a content test.
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        let mut seen = HashSet::new();
        for q in &self.quests {
            let id = &q.id;
            if id.is_empty() || !seen.insert(id.as_str()) {
                errs.push(format!("quest id \"{id}\" is empty or duplicated"));
            }
            let widest = q.target.iter().copied().max().unwrap_or(1);
            let shown = q.title_for(widest);
            if shown.chars().count() > 40 || q.title.trim().is_empty() {
                errs.push(format!("quest {id}: title empty or longer than 40 chars once expanded"));
            }
            if q.title.replace("{n}", "").contains(['{', '}']) {
                errs.push(format!("quest {id}: only the {{n}} placeholder is allowed"));
            }
            if !matches!(q.target.len(), 1 | 4) || q.target.contains(&0) || q.target.windows(2).any(|w| w[0] > w[1]) {
                errs.push(format!("quest {id}: target must be 1 or 4 non-decreasing numbers >= 1"));
            }
            if !(1..=4).contains(&q.min_level) {
                errs.push(format!("quest {id}: min_level {} outside 1..=4", q.min_level));
            }
            if q.weekly && !q.weekdays.is_empty() {
                errs.push(format!("quest {id}: a weekly quest has no weekday list"));
            }
        }
        errs
    }

    /// Daily pool size the contract asks for.
    pub fn daily_count(&self) -> usize {
        self.quests.iter().filter(|q| !q.weekly).count()
    }

    pub fn pool_is_rich(&self) -> bool {
        self.daily_count() >= QUEST_POOL_MIN
    }

    /// Fills `log.today` with `QUESTS_PER_DAY` quests (distinct groups and metrics when the pool allows, none of the last 12, weekday-tagged ones favored on their weekday) and the week's bonus quest on the first draw of a week.
    /// A no-op when `log.date == Some(facts.today)`.
    pub fn draw_day(&self, log: &mut QuestLog, facts: &DrawFacts, rng: &mut fastrand::Rng) {
        if log.date == Some(facts.today) {
            return;
        }
        let yesterday_perfect = log.date.is_some_and(|d| d.add_days(1) == facts.today) && log.all_done_today();
        if !yesterday_perfect {
            log.perfect_streak = 0;
        }
        log.date = Some(facts.today);
        log.bonus_paid = false;
        log.today.clear();
        let weekday = facts.today.weekday();
        let monday = facts.today.add_days(-i64::from(weekday.index()));
        if log.week_start != Some(monday) {
            log.week_start = Some(monday);
            let previous = log.weekly.as_ref().map(|q| q.id.clone());
            log.weekly = self.draw_weekly(facts, previous.as_deref(), rng);
        }
        let pool: Vec<&QuestDef> = self
            .quests
            .iter()
            .filter(|q| !q.weekly && q.min_level <= facts.level && q.metric.is_available(facts) && (q.weekdays.is_empty() || q.weekdays.contains(&weekday)))
            .collect();
        let mut chosen: Vec<&QuestDef> = Vec::with_capacity(QUESTS_PER_DAY);
        for _ in 0..QUESTS_PER_DAY {
            let open: Vec<&QuestDef> = pool.iter().copied().filter(|q| !chosen.iter().any(|c| c.id == q.id)).collect();
            let fresh = |q: &&QuestDef| !log.recent.contains(&q.id);
            let new_group = |q: &&QuestDef| !chosen.iter().any(|c| c.group == q.group);
            let new_metric = |q: &&QuestDef| !chosen.iter().any(|c| c.metric == q.metric);
            let tiers: [Vec<&QuestDef>; 5] = [
                open.iter().copied().filter(|q| fresh(q) && new_group(q) && new_metric(q)).collect(),
                open.iter().copied().filter(|q| fresh(q) && new_group(q)).collect(),
                open.iter().copied().filter(fresh).collect(),
                open.iter().copied().filter(new_group).collect(),
                open,
            ];
            let Some(tier) = tiers.into_iter().find(|t| !t.is_empty()) else { break };
            chosen.push(weighted_pick(&tier, weekday, rng));
        }
        for q in chosen {
            log.recent.push(q.id.clone());
            log.today.push(ActiveQuest { id: q.id.clone(), target: q.target_for(facts.level), progress: 0, done: false });
        }
        let excess = log.recent.len().saturating_sub(RECENT_MAX);
        log.recent.drain(..excess);
    }

    fn draw_weekly(&self, facts: &DrawFacts, previous: Option<&str>, rng: &mut fastrand::Rng) -> Option<ActiveQuest> {
        let all: Vec<&QuestDef> = self.quests.iter().filter(|q| q.weekly && q.min_level <= facts.level && q.metric.is_available(facts)).collect();
        let other: Vec<&QuestDef> = all.iter().copied().filter(|q| Some(q.id.as_str()) != previous).collect();
        let pool = if other.is_empty() { all } else { other };
        let q = *pool.get(rng.usize(..pool.len().max(1)))?;
        Some(ActiveQuest { id: q.id.clone(), target: q.target_for(facts.level), progress: 0, done: false })
    }
}

fn weighted_pick<'a>(tier: &[&'a QuestDef], weekday: Weekday, rng: &mut fastrand::Rng) -> &'a QuestDef {
    let weight = |q: &QuestDef| if q.weekdays.contains(&weekday) { WEEKDAY_FAVOR_WEIGHT } else { 1 };
    let total: u32 = tier.iter().map(|q| weight(q)).sum();
    let mut roll = rng.u32(..total.max(1));
    for q in tier {
        let w = weight(q);
        if roll < w {
            return q;
        }
        roll -= w;
    }
    tier[tier.len() - 1]
}

/// One active quest, as stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveQuest {
    pub id: String,
    pub target: u32,
    pub progress: u32,
    pub done: bool,
}

/// `memory.toml [quests]`. Writers: `QuestBook::draw_day`, `on_event`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuestLog {
    /// The day `today` was drawn for.
    pub date: Option<Date>,
    pub today: Vec<ActiveQuest>,
    /// Monday of the week the weekly quest belongs to.
    pub week_start: Option<Date>,
    pub weekly: Option<ActiveQuest>,
    /// Quest ids used in the last days, newest last, at most 12 (variety).
    pub recent: Vec<String>,
    /// Days on which all three quests were completed.
    pub perfect_days: u32,
    /// The current run of consecutive perfect days.
    pub perfect_streak: u32,
    /// Today's three-of-three bonus sticker was already pasted.
    pub bonus_paid: bool,
}

/// What changed for one quest after an event; the show turns these into `quest_step` / `quest_done` lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestUpdate {
    pub id: String,
    pub weekly: bool,
    pub progress: u32,
    pub target: u32,
    pub just_done: bool,
    /// This update took the quest across half its target without finishing it (`quest_step`, at most once per quest).
    pub half: bool,
    /// This update finished the third daily quest of the day.
    pub all_done: bool,
}

impl QuestLog {
    /// Adds `amount` to every unfinished quest counting `metric` (`GamesDistinct` takes the running distinct count as an absolute value through `set`). Returns the updates.
    pub fn on_event(&mut self, book: &QuestBook, metric: QuestMetric, amount: u32) -> Vec<QuestUpdate> {
        self.apply(book, metric, |progress| progress.saturating_add(amount))
    }

    /// Absolute form of `on_event` for metrics that are counts of distinct things (`GamesDistinct`); progress never goes down.
    pub fn set(&mut self, book: &QuestBook, metric: QuestMetric, value: u32) -> Vec<QuestUpdate> {
        self.apply(book, metric, |progress| progress.max(value))
    }

    pub fn all_done_today(&self) -> bool {
        !self.today.is_empty() && self.today.iter().all(|q| q.done)
    }

    fn apply(&mut self, book: &QuestBook, metric: QuestMetric, next: impl Fn(u32) -> u32) -> Vec<QuestUpdate> {
        let mut updates = Vec::new();
        let weekly = self.weekly.iter_mut().map(|q| (true, q));
        for (is_weekly, q) in self.today.iter_mut().map(|q| (false, q)).chain(weekly) {
            if q.done || book.get(&q.id).map(|d| d.metric) != Some(metric) {
                continue;
            }
            let before = q.progress;
            q.progress = next(before).min(q.target);
            if q.progress == before {
                continue;
            }
            q.done = q.progress >= q.target;
            let half_way = q.target.div_ceil(2);
            updates.push(QuestUpdate {
                id: q.id.clone(),
                weekly: is_weekly,
                progress: q.progress,
                target: q.target,
                just_done: q.done,
                half: !q.done && before < half_way && q.progress >= half_way,
                all_done: false,
            });
        }
        if self.all_done_today() {
            if let Some(last) = updates.iter_mut().rev().find(|u| u.just_done && !u.weekly) {
                last.all_done = true;
                self.perfect_days += 1;
                self.perfect_streak += 1;
            }
        }
        updates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_follow_the_level() {
        let q = QuestDef { id: "x".into(), title: "t".into(), metric: QuestMetric::Cups, group: QuestGroup::Drinking, target: vec![3, 4, 5, 6], min_level: 1, weekdays: vec![], weekly: false };
        assert_eq!((q.target_for(1), q.target_for(4), q.target_for(9)), (3, 6, 6));
        let flat = QuestDef { target: vec![2], ..q };
        assert_eq!(flat.target_for(3), 2);
    }

    fn pool() -> QuestBook {
        let groups = [QuestGroup::Drinking, QuestGroup::Playing, QuestGroup::Garden, QuestGroup::Games, QuestGroup::Petting, QuestGroup::Social];
        let metrics = [QuestMetric::Cups, QuestMetric::Visits, QuestMetric::Waterings, QuestMetric::GamesPlayed, QuestMetric::Pets, QuestMetric::Summons];
        let mut quests: Vec<QuestDef> = (0..24)
            .map(|i| QuestDef { id: format!("q{i}"), title: "Làm {n} lần".into(), metric: metrics[i % 6], group: groups[i % 6], target: vec![2, 3, 4, 5], min_level: 1, weekdays: vec![], weekly: false })
            .collect();
        quests.push(QuestDef { id: "w0".into(), title: "Cả tuần {n} lần".into(), metric: QuestMetric::Cups, group: QuestGroup::Drinking, target: vec![20], min_level: 1, weekdays: vec![], weekly: true });
        QuestBook { quests }
    }

    fn facts(day: u32) -> DrawFacts {
        DrawFacts { level: 2, today: Date::new(2026, 3, 1).unwrap().add_days(i64::from(day)), garden: true, minigames: true, lan: false }
    }

    #[test]
    fn a_draw_is_deterministic_and_never_repeats_the_last_twelve() {
        let book = pool();
        assert!(book.validate().is_empty());
        let (mut a, mut b) = (QuestLog::default(), QuestLog::default());
        let (mut ra, mut rb) = (fastrand::Rng::with_seed(7), fastrand::Rng::with_seed(7));
        let mut used: Vec<Vec<String>> = Vec::new();
        for day in 0..30 {
            book.draw_day(&mut a, &facts(day), &mut ra);
            book.draw_day(&mut b, &facts(day), &mut rb);
            assert_eq!(a, b);
            let ids: Vec<String> = a.today.iter().map(|q| q.id.clone()).collect();
            assert_eq!(ids.len(), QUESTS_PER_DAY);
            let earlier: Vec<&String> = used.iter().rev().take(4).flatten().collect();
            assert!(ids.iter().all(|id| !earlier.contains(&id)), "day {day} repeats {ids:?}");
            used.push(ids);
            assert!(a.recent.len() <= 12);
        }
        let again = a.today.clone();
        book.draw_day(&mut a, &facts(29), &mut ra);
        assert_eq!(a.today, again);
        assert_eq!(a.weekly.as_ref().map(|q| q.id.as_str()), Some("w0"));
    }

    #[test]
    fn switched_off_features_are_never_drawn() {
        let book = pool();
        let mut rng = fastrand::Rng::with_seed(3);
        for day in 0..20 {
            let mut log = QuestLog::default();
            let f = DrawFacts { garden: false, minigames: false, ..facts(day) };
            book.draw_day(&mut log, &f, &mut rng);
            assert!(log.today.iter().all(|q| !matches!(book.get(&q.id).unwrap().metric, QuestMetric::Waterings | QuestMetric::GamesPlayed)));
        }
    }

    #[test]
    fn coworker_quests_come_only_with_the_lan_on() {
        let book = QuestBook::embedded().expect("embedded quests");
        let lan_metric = |log: &QuestLog| log.today.iter().any(|q| matches!(book.get(&q.id).map(|d| d.metric), Some(QuestMetric::Visits | QuestMetric::Teases | QuestMetric::VisitsOut)));
        let (mut off, mut on) = (false, false);
        for day in 0..300 {
            let mut rng = fastrand::Rng::with_seed(u64::from(day));
            let mut log = QuestLog::default();
            book.draw_day(&mut log, &DrawFacts { level: 3, ..facts(day) }, &mut rng);
            off |= lan_metric(&log);
            let mut log = QuestLog::default();
            book.draw_day(&mut log, &DrawFacts { level: 3, lan: true, ..facts(day) }, &mut rng);
            on |= lan_metric(&log);
        }
        assert!(!off, "LAN off: never a quest only coworkers can finish");
        assert!(on, "LAN on: they come up");
    }

    #[test]
    fn a_quest_finishes_once_and_the_third_reports_all_done() {
        let book = pool();
        let mut log = QuestLog::default();
        book.draw_day(&mut log, &facts(0), &mut fastrand::Rng::with_seed(1));
        let mut finished = 0;
        let mut all_done = 0;
        for _ in 0..40 {
            for metric in [QuestMetric::Cups, QuestMetric::Visits, QuestMetric::Waterings, QuestMetric::GamesPlayed, QuestMetric::Pets, QuestMetric::Summons] {
                for u in log.on_event(&book, metric, 1) {
                    finished += usize::from(u.just_done);
                    all_done += usize::from(u.all_done);
                }
            }
        }
        assert!(log.all_done_today());
        assert_eq!((finished, all_done, log.perfect_days, log.perfect_streak), (QUESTS_PER_DAY + 1, 1, 1, 1));
        assert!(log.on_event(&book, QuestMetric::Cups, 5).is_empty());
    }

    #[test]
    fn half_way_is_reported_once_and_set_never_goes_down() {
        let book = pool();
        let mut log = QuestLog { today: vec![ActiveQuest { id: "q0".into(), target: 4, progress: 0, done: false }], ..QuestLog::default() };
        let halves: Vec<bool> = (0..4).flat_map(|_| log.on_event(&book, QuestMetric::Cups, 1)).map(|u| u.half).collect();
        assert_eq!(halves, vec![false, true, false, false]);
        let mut log = QuestLog { today: vec![ActiveQuest { id: "q3".into(), target: 3, progress: 2, done: false }], ..QuestLog::default() };
        assert!(log.set(&book, QuestMetric::GamesPlayed, 1).is_empty());
        assert!(log.set(&book, QuestMetric::GamesPlayed, 3)[0].just_done);
    }
}
