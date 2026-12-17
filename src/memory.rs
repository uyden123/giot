//! `%APPDATA%\giot\memory.toml`: everything Giọt remembers. Atomic save (tmp + sync_all + rename);
//! a corrupt file is kept as `memory.toml.bad` and memory starts fresh. Nothing about LAN neighbors is ever stored.
//! Sub-structs owned by other modules are embedded here; every struct is `#[serde(default)]`.
//! Writers: every field below is changed only by the method named in its doc (the world calls those methods and
//! never assigns fields directly), except the sub-structs owned by other modules (`emotion`, `scheduler`, `story`,
//! `garden`, `dialogue`, `quiz`), which change only through their own methods.

use crate::achievement::{Achievement, Counter, Counters};
use crate::character::accessory::AccessoryKind;
use crate::easter::EasterEgg;
use crate::minigame::GameId;
use crate::character::CharacterId;
use crate::config::{parse_toml, ScheduleConfig};
use crate::dialogue::{Feeling, UsedLines};
use crate::emotion::EmotionState;
use crate::garden::GardenState;
use crate::paths::with_suffix;
use crate::quiz::QuizProgress;
use crate::relationship::{self, AffectionSource};
use crate::render::text::nfc;
use crate::scheduler::{is_work_day, previous_work_day, work_days_between, SchedulerState};
use crate::story::StoryProgress;
use crate::time::{Date, LocalDateTime};
use crate::tuning::{CROWN_DEADLINE, HISTORY_DAYS};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const MEMORY_VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub version: u32,
    pub profile: Profile,
    pub cups: CupLog,
    pub today: DailyFlags,
    pub emotion: EmotionState,
    pub scheduler: SchedulerState,
    pub story: StoryProgress,
    pub garden: GardenState,
    pub dialogue: UsedLines,
    pub quiz: QuizProgress,
    /// Unlocked permanent accessories (story rewards, anniversary gifts), in unlock order. Writer: `unlock_accessory`.
    pub accessories: Vec<AccessoryKind>,
    pub cast: CastMemory,
    pub hide: HideScore,
    /// Best score, plays and wins per minigame, and the day's invitation count. Writer: `record_game`.
    pub games: GameLog,
    /// Easter eggs found, achievements earned and the lifetime counters. Writers: `record_egg`, `record_achievement`, `bump`.
    pub collection: Collection,
    /// Recent absences of >= 1 work day, newest last, at most `tuning::HISTORY_DAYS`. Writer: `roll_day`.
    pub absences: Vec<Absence>,
    /// Anniversary milestones already celebrated (7, 30, 100, 365). Writer: `celebrate_anniversary`, when the scene
    /// finished.
    pub anniversaries: Vec<u32>,
    /// Daily and weekly quests. Writers: `quests::QuestBook::draw_day`, `QuestLog::on_event`.
    pub quests: crate::quests::QuestLog,
    /// Stickers found. Writer: `StickerBook::paste`.
    pub stickers: crate::stickers::StickerBook,
    /// What Giọt wears. Writers: the `Wardrobe` methods.
    pub wardrobe: crate::wardrobe::Wardrobe,
    /// The little house. Writers: the `HouseState` methods.
    pub house: crate::house::HouseState,
    /// Weekly diary baselines. Writers: `diary::roll_week`, `mark_sent`.
    pub diary: crate::diary::DiaryLog,
    /// Fun facts seen and liked. Writers: the `FactsLog` methods.
    pub facts: crate::facts::FactsLog,
    /// Pomodoro totals. Writer: `PomodoroLog::record_round`.
    pub pomodoro: crate::pomodoro::PomodoroLog,
    /// Performances done. Writer: `PerformLog::record`.
    pub perform: crate::performance::PerformLog,
    /// Dew balance. Writers: `Wallet::earn`, `spend`.
    pub wallet: crate::economy::Wallet,
    /// Skins, pots, seeds, fertilizers, sticker packs. Writers: `economy::grant`, `use_item`, `equip`, `Shop::buy`.
    pub inventory: crate::economy::Inventory,
    /// Last update check. Writer: the shell.
    pub update: crate::update::UpdateLog,
    /// The shared tree and the coworker tallies (0.3.0). Writers: the world's coworker handlers.
    pub coworker: crate::coworker::CoworkerMemory,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// Writer: `touch` (first appearance ever).
    pub first_met: Option<Date>,
    /// `{ten}`: chosen in chapter 0 or copied from `config.character.user_title`. Writer: `set_title`.
    pub title: String,
    /// Writers: `add_affection`, `record_drink`, `record_pet`, `record_hide`.
    pub affection: u32,
    /// Highest level whose celebration scene has played. Writer: `celebrate_level`, when the scene finished.
    pub level_celebrated: u8,
    /// Last day Giọt was seen by the user (any appearance), for absence detection. Writer: `touch`.
    pub last_seen: Option<Date>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayRecord {
    pub date: Date,
    pub cups: u32,
    pub goal: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CupLog {
    pub total: u64,
    pub today: u32,
    /// Day `today` refers to.
    pub date: Option<Date>,
    /// Goal in effect today (config may change mid-day).
    pub goal: u32,
    /// Consecutive closed work days with the goal reached; today joins it only when `roll_day` closes it. What the
    /// user hears is `Memory::current_streak`.
    pub streak: u32,
    pub best: Option<DayRecord>,
    /// Last `tuning::HISTORY_DAYS` days with any activity, oldest first.
    pub history: Vec<DayRecord>,
    pub last_drink: Option<LocalDateTime>,
}

/// Per-day flags, reset and filled by `roll_day` on the first call of a new day. They survive restarts, so the
/// director reads them (never the transient `DayRollover`) to decide openers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DailyFlags {
    pub date: Option<Date>,
    /// Morning answer; writer: the `feeling` choice effect (not on replay).
    pub feeling: Option<Feeling>,
    pub morning_asked: bool,
    /// Affection points already granted for petting today. Writer: `record_pet`.
    pub pet_points: u32,
    pub ambient_done: u8,
    pub hide_done: bool,
    pub visits: u8,
    pub quiz_done: u8,
    pub end_of_day_done: bool,
    /// Writer: `record_drink` (with the `GoalDay` affection).
    pub goal_awarded: bool,
    /// Goal reached before `tuning::CROWN_DEADLINE`. Writer: `record_drink`.
    pub crown: bool,
    /// Work days missed before today (0 = none). Writer: `roll_day`.
    pub absent_workdays: u32,
    /// First work day after a non-work stretch that contained a weekend. Writer: `roll_day`.
    pub after_weekend: bool,
    /// Today's opener (`absent_days` or `monday`) was shown; set by the show that played it, so a restart neither
    /// loses nor repeats it.
    pub opener_shown: bool,
    /// Affection points already granted for minigames today. Writer: `record_game`.
    pub game_points: u32,
    /// Game invitations offered today (the `game_invite` scene started). Writer: the show.
    pub game_invites: u8,
    /// Calendar, clock and rare eggs already played today, so each plays once a day. Writer: `record_egg`.
    pub eggs: Vec<EasterEgg>,
    /// The once-a-day shiny roll was made (`easter::calendar_due`). Writer: the show.
    pub shiny_rolled: bool,
    /// Today is a shiny golden day.
    pub shiny: bool,
    /// Machine remarks already made today (`machine::MachineEvent`) and when the last one was. Writer: the world.
    pub machine: Vec<crate::machine::MachineEvent>,
    pub machine_last: Option<LocalDateTime>,
    /// Facts Giọt told by herself today. Writer: the show.
    pub facts_told: u8,
    /// Performances done today (ambient ones are capped). Writer: the show.
    pub perform_done: u8,
    /// Times Giọt waved from or slept in the house today (`tuning::HOUSE_OCCUPANT_PER_DAY`). Writer: the show.
    pub house_occupant: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CastMemory {
    /// Writer: `meet`.
    pub met: Vec<CharacterId>,
    /// Con Trỏ (the cursor) is not a `CharacterId`; set by the first high five (story chapter 2 or any later one).
    pub met_cursor: bool,
    pub tra_sua_last: Option<Date>,
    pub cuc_da_last: Option<Date>,
    /// Last visit and visit count of each `CharacterId::NEW_CAST` member that came by (`cast::rules` reads it). Writer: the show.
    pub side: Vec<SideSeen>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SideSeen {
    pub who: CharacterId,
    pub last: Date,
    /// Scenes played so far; picks `<name>_visit_1` then `_2`.
    pub visits: u8,
}

/// One minigame's record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameEntry {
    pub game: GameId,
    pub best: u32,
    pub played: u32,
    pub wins: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameLog {
    pub entries: Vec<GameEntry>,
}

impl GameLog {
    pub fn entry(&self, game: GameId) -> Option<&GameEntry> {
        self.entries.iter().find(|e| e.game == game)
    }

    /// Stored best score, 0 when never played.
    pub fn best(&self, game: GameId) -> u32 {
        self.entry(game).map_or(0, |e| e.best)
    }

    pub fn played(&self, game: GameId) -> u32 {
        self.entry(game).map_or(0, |e| e.played)
    }

    /// Games with at least one play.
    pub fn distinct_played(&self) -> usize {
        self.entries.iter().filter(|e| e.played > 0).count()
    }
}

/// What `Memory::record_game` changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameRecord {
    pub new_best: bool,
    /// Affection added (0 for a quit or past the daily cap).
    pub affection: u32,
}

/// The collection: found eggs in finding order, earned achievements, and the counters both read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Collection {
    pub eggs: Vec<EasterEgg>,
    pub achievements: Vec<Achievement>,
    pub counters: Counters,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HideScore {
    pub user_wins: u32,
    pub giot_wins: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Absence {
    /// First missed work day.
    pub from: Date,
    pub workdays: u32,
}

/// What changed when a new day started, for the caller of `roll_day` in the same tick (garden droop, logging).
/// Openers are read from the persisted `DailyFlags`, not from this transient value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DayRollover {
    /// Record of the last active work day before today.
    pub previous: Option<DayRecord>,
    /// Work days between `profile.last_seen` and today with no appearance.
    pub absent_workdays: u32,
    /// Today is the first work day of the week and the previous day seen was in an earlier week.
    pub after_weekend: bool,
    pub streak_broken: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrinkOutcome {
    pub cups_today: u32,
    /// This cup reached the goal (first time today).
    pub goal_reached_now: bool,
    /// ... and it happened before `CROWN_DEADLINE`.
    pub crown_now: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LoadOutcome {
    Fresh(Memory),
    Loaded(Memory),
    /// Unparseable or unreadable file moved (or copied) aside; memory starts fresh.
    Corrupt { memory: Memory, backup: PathBuf, error: String },
    /// memory.toml exists but neither loads nor could be backed up (locked, access denied): the session runs on the
    /// fresh `memory` and must never save, or it would overwrite the user's real file.
    Unavailable { memory: Memory, error: String },
}

impl Memory {
    /// Empty memory stamped with `MEMORY_VERSION` (first run, or after a corrupt file).
    pub fn fresh() -> Memory {
        Memory { version: MEMORY_VERSION, ..Memory::default() }
    }

    pub fn load(path: &Path) -> LoadOutcome {
        let (state, error) = match fs::read_to_string(path) {
            Ok(text) => match Memory::from_toml(&text) {
                Ok(mut memory) => {
                    if memory.version == 0 {
                        memory.version = MEMORY_VERSION;
                    }
                    return LoadOutcome::Loaded(memory);
                }
                Err(error) => ("corrupt", error),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => return LoadOutcome::Fresh(Memory::fresh()),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => ("corrupt", e.to_string()),
            // Locked or access denied: the content may be perfectly fine.
            Err(e) => ("unreadable", format!("read failed: {e}")),
        };
        let backup = with_suffix(path, ".bad");
        match move_aside(path, &backup) {
            Ok(()) => {
                crate::log::error(&format!("memory.toml {state}, starting fresh: {error}"));
                LoadOutcome::Corrupt { memory: Memory::fresh(), backup, error }
            }
            Err(e) => {
                let error = format!("{error} (backup to {} failed: {e})", backup.display());
                crate::log::error(&format!("memory.toml {state} and left untouched, this session will not save: {error}"));
                LoadOutcome::Unavailable { memory: Memory::fresh(), error }
            }
        }
    }

    /// Writes `memory.toml.tmp`, `sync_all`, renames over `memory.toml`.
    pub fn save_atomic(&self, path: &Path) -> Result<(), String> {
        let text = self.to_toml()?;
        let tmp = with_suffix(path, ".tmp");
        write_synced(&tmp, text.as_bytes()).and_then(|()| fs::rename(&tmp, path)).map_err(|e| {
            // The previous memory.toml is still intact; only the half-written temp file goes.
            let _ = fs::remove_file(&tmp);
            format!("save {}: {e}", path.display())
        })
    }

    pub fn to_toml(&self) -> Result<String, String> {
        toml::to_string(self).map_err(|e| e.to_string())
    }

    pub fn from_toml(text: &str) -> Result<Memory, String> {
        parse_toml(text)
    }

    /// Idempotent per day (a second call the same day returns `DayRollover::default()` and changes nothing):
    /// archives the previous day into history, updates streak (work days only: a non-work day neither extends nor
    /// breaks it), best day, absences; resets `today` and fills `absent_workdays` / `after_weekend`; sets `cups.date`,
    /// `cups.today = 0`, `cups.goal`. A clock set back archives the day it leaves without settling it; the replayed
    /// days settle nothing when the clock comes forward again, so the excursion leaves the streak as it was.
    /// Call before `touch(today)`: absence, weekend and activity detection read the previous `last_seen`.
    pub fn roll_day(&mut self, today: Date, cfg: &ScheduleConfig) -> DayRollover {
        let cups_stale = self.cups.date != Some(today);
        let flags_stale = self.today.date != Some(today);
        if !cups_stale && !flags_stale {
            return DayRollover::default();
        }
        let mut out = DayRollover::default();
        if cups_stale {
            let streak_before = self.cups.streak;
            if let Some(previous) = self.cups.date {
                self.close_day(previous, today, cfg);
            }
            out.streak_broken = streak_before > 0 && self.cups.streak == 0;
            self.cups.date = Some(today);
            self.cups.today = 0;
            self.cups.goal = cfg.daily_goal_cups;
        }
        if flags_stale {
            out.absent_workdays = self.record_absence(today, cfg);
            out.after_weekend = self.is_after_weekend(today, cfg);
            self.today = DailyFlags { date: Some(today), absent_workdays: out.absent_workdays, after_weekend: out.after_weekend, ..DailyFlags::default() };
        }
        out.previous = self.previous_workday(today, cfg);
        out
    }

    /// One cup, on any day (non-work days count toward total, today and the garden): `cups.total/today/last_drink`,
    /// affection `Cup`, and on the cup that reaches the goal `GoalDay` + `today.goal_awarded` (+ `today.crown` before
    /// `CROWN_DEADLINE`). Returns what changed; the level-up (if any) is read with `relationship::level_for`.
    /// Call after `roll_day(now.date)`, so the cup lands on the right day.
    pub fn record_drink(&mut self, now: LocalDateTime, goal: u32) -> DrinkOutcome {
        self.cups.total = self.cups.total.saturating_add(1);
        self.cups.today = self.cups.today.saturating_add(1);
        self.cups.goal = goal;
        self.cups.last_drink = Some(now);
        self.gain(AffectionSource::Cup);
        let goal_reached_now = !self.today.goal_awarded && self.cups.today >= goal;
        let crown_now = goal_reached_now && now.time < CROWN_DEADLINE;
        if goal_reached_now {
            self.today.goal_awarded = true;
            self.gain(AffectionSource::GoalDay);
        }
        if crown_now {
            self.today.crown = true;
        }
        DrinkOutcome { cups_today: self.cups.today, goal_reached_now, crown_now }
    }

    /// Petting: adds `relationship::award(Pet, today.pet_points)` (daily cap) and bumps `today.pet_points`.
    /// Returns the points added.
    pub fn record_pet(&mut self) -> u32 {
        let points = self.gain(AffectionSource::Pet);
        self.today.pet_points += points;
        points
    }

    /// Hide-and-seek result: updates `hide` and, on a user win, adds `HideWin` affection. Returns the points added.
    pub fn record_hide(&mut self, user_won: bool) -> u32 {
        if user_won {
            self.hide.user_wins = self.hide.user_wins.saturating_add(1);
            self.gain(AffectionSource::HideWin)
        } else {
            self.hide.giot_wins = self.hide.giot_wins.saturating_add(1);
            0
        }
    }

    /// Any other affection source (anniversary bonus). Returns the new level when one was crossed.
    pub fn add_affection(&mut self, points: u32) -> Option<u8> {
        relationship::add(&mut self.profile.affection, points)
    }

    /// Giọt appeared today: `last_seen = today`, `first_met` set if empty.
    pub fn touch(&mut self, today: Date) {
        self.profile.last_seen = Some(today);
        self.profile.first_met.get_or_insert(today);
    }

    /// Stores `{ten}` (trimmed, lowercase for the four pronouns, as typed for `user_title`).
    pub fn set_title(&mut self, title: &str) {
        let title = nfc(title.trim());
        let lower = title.to_lowercase();
        self.profile.title = if PRONOUNS.contains(&lower.as_str()) { lower } else { title };
    }

    pub fn celebrate_level(&mut self, level: u8) {
        self.profile.level_celebrated = self.profile.level_celebrated.max(level);
    }

    pub fn celebrate_anniversary(&mut self, days: u32) {
        push_unique(&mut self.anniversaries, days);
    }

    /// Record of the last work day before `today` (for "kết quả hôm qua" and garden droop).
    /// Only days with a cup or an appearance count, so a day off with the PC left on never reads as a dry day.
    pub fn previous_workday(&self, today: Date, cfg: &ScheduleConfig) -> Option<DayRecord> {
        let live = self.cups.date.map(|date| DayRecord { date, cups: self.cups.today, goal: self.cups.goal }).filter(|r| self.was_active(r));
        self.cups.history.iter().copied().chain(live).filter(|r| r.date < today && is_work_day(cfg, r.date)).max_by_key(|r| r.date)
    }

    /// A finished (or quit) minigame. A quit counts as played only; a finish updates plays, wins (`won`) and the best score, and
    /// adds `AffectionSource::Game` affection (daily cap `AFFECTION_GAME_DAILY_CAP`, tracked in `today.game_points`).
    pub fn record_game(&mut self, game: GameId, score: u32, won: bool, quit: bool) -> GameRecord {
        if !self.games.entries.iter().any(|e| e.game == game) {
            self.games.entries.push(GameEntry { game, best: 0, played: 0, wins: 0 });
        }
        let Some(entry) = self.games.entries.iter_mut().find(|e| e.game == game) else { return GameRecord::default() };
        entry.played = entry.played.saturating_add(1);
        self.collection.counters.add(Counter::GamesPlayed, 1);
        if quit {
            return GameRecord::default();
        }
        let new_best = score > entry.best;
        if new_best {
            entry.best = score;
        }
        if won {
            entry.wins = entry.wins.saturating_add(1);
            self.collection.counters.add(Counter::GamesWon, 1);
        }
        let affection = self.gain(AffectionSource::Game);
        self.today.game_points += affection;
        GameRecord { new_best, affection }
    }

    /// Stores a found egg; true when it is new to the collection. Also marks it played today.
    pub fn record_egg(&mut self, egg: EasterEgg) -> bool {
        push_unique(&mut self.today.eggs, egg);
        push_unique(&mut self.collection.eggs, egg)
    }

    /// Stores an earned achievement; true when it is new.
    pub fn record_achievement(&mut self, a: Achievement) -> bool {
        push_unique(&mut self.collection.achievements, a)
    }

    /// Adds `n` to a lifetime counter (saturating).
    pub fn bump(&mut self, counter: Counter, n: u32) {
        self.collection.counters.add(counter, n);
    }

    pub fn unlock_accessory(&mut self, a: AccessoryKind) -> bool {
        push_unique(&mut self.accessories, a)
    }

    /// Adds to `cast.met`; true when this was the first meeting.
    pub fn meet(&mut self, who: CharacterId) -> bool {
        push_unique(&mut self.cast.met, who)
    }

    /// The streak as spoken (`recall_streak`): `cups.streak` plus today once today's goal is met on a work day.
    pub fn current_streak(&self, cfg: &ScheduleConfig) -> u32 {
        let today_met = self.cups.date.is_some_and(|date| is_work_day(cfg, date)) && goal_met(self.cups.today, self.cups.goal);
        self.cups.streak.saturating_add(u32::from(today_met))
    }

    pub fn days_known(&self, today: Date) -> Option<u32> {
        self.profile.first_met.map(|met| u32::try_from(met.days_until(today).max(0)).unwrap_or(u32::MAX))
    }

    fn gain(&mut self, source: AffectionSource) -> u32 {
        let spent = match source {
            AffectionSource::Pet => self.today.pet_points,
            AffectionSource::Game => self.today.game_points,
            _ => 0,
        };
        let points = relationship::award(source, spent);
        relationship::add(&mut self.profile.affection, points);
        points
    }

    fn was_active(&self, record: &DayRecord) -> bool {
        record.cups > 0 || self.profile.last_seen == Some(record.date)
    }

    /// Archives the day `cups` still describes and settles streak and best day for it.
    fn close_day(&mut self, day: Date, today: Date, cfg: &ScheduleConfig) {
        // An archived day after `day` (and not after `today`) means the clock went back and `day` was a replay:
        // the streak was already settled up to that newest day, so only the gap after it can still break it.
        let replayed_until = self.cups.history.last().map(|r| r.date).filter(|newest| day < *newest && *newest <= today);
        let record = self.archive(day);
        if record.cups > 0 && self.cups.best.is_none_or(|best| record.cups > best.cups) {
            self.cups.best = Some(record);
        }
        if replayed_until.is_none() && day < today && is_work_day(cfg, day) {
            self.cups.streak = if goal_met(record.cups, record.goal) { self.cups.streak.saturating_add(1) } else { 0 };
        }
        if work_days_between(cfg, replayed_until.unwrap_or(day), today) > 0 {
            self.cups.streak = 0;
        }
    }

    /// Adds the live day to history, merged into the record an earlier visit of the same date left there (a clock
    /// excursion), and returns the merged record. A day with no cup and no appearance is not archived.
    fn archive(&mut self, day: Date) -> DayRecord {
        let live = DayRecord { date: day, cups: self.cups.today, goal: self.cups.goal };
        let active = self.was_active(&live);
        let history = &mut self.cups.history;
        if let Some(kept) = history.iter_mut().find(|r| r.date == day) {
            kept.cups = kept.cups.saturating_add(live.cups);
            kept.goal = live.goal;
            return *kept;
        }
        if active {
            history.push(live);
            history.sort_by_key(|r| r.date);
            let excess = history.len().saturating_sub(HISTORY_DAYS);
            history.drain(..excess);
        }
        live
    }

    /// Work days strictly between `last_seen` and `today`; rollovers before the user returns extend the same absence.
    fn record_absence(&mut self, today: Date, cfg: &ScheduleConfig) -> u32 {
        let Some(seen) = self.profile.last_seen.filter(|seen| *seen < today) else {
            return 0;
        };
        let mut missed = (1..seen.days_until(today)).map(|n| seen.add_days(n)).filter(|d| is_work_day(cfg, *d));
        let Some(from) = missed.next() else {
            return 0;
        };
        let workdays = 1 + missed.count() as u32;
        match self.absences.last_mut() {
            Some(last) if last.from == from => last.workdays = workdays,
            _ => self.absences.push(Absence { from, workdays }),
        }
        let excess = self.absences.len().saturating_sub(HISTORY_DAYS);
        self.absences.drain(..excess);
        workdays
    }

    /// First work day after a non-work stretch containing a weekend, with Giọt last seen before that stretch.
    fn is_after_weekend(&self, today: Date, cfg: &ScheduleConfig) -> bool {
        if !is_work_day(cfg, today) {
            return false;
        }
        let (Some(previous), Some(seen)) = (previous_work_day(cfg, today), self.profile.last_seen) else {
            return false;
        };
        seen <= previous && (1..previous.days_until(today)).any(|n| previous.add_days(n).weekday().is_weekend())
    }
}

/// Pronoun choices from chapter 0, stored lowercase; anything else is a name and stays as typed.
const PRONOUNS: [&str; 4] = ["bạn", "cậu", "sếp", "đại ca"];

/// A goal of 0 (an old file) never counts as met by a dry day.
fn goal_met(cups: u32, goal: u32) -> bool {
    cups >= goal.max(1)
}

fn push_unique<T: PartialEq>(items: &mut Vec<T>, item: T) -> bool {
    let new = !items.contains(&item);
    if new {
        items.push(item);
    }
    new
}

/// Rename keeps the bytes for inspection; a copy is the fallback when the file cannot be moved.
fn move_aside(path: &Path, backup: &Path) -> io::Result<()> {
    fs::rename(path, backup).or_else(|_| fs::copy(path, backup).map(|_| ()))
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::TempDir;
    use crate::time::TimeOfDay;
    use crate::tuning::{AFFECTION_CUP, AFFECTION_GOAL_DAY, AFFECTION_HIDE_WIN, AFFECTION_PET_DAILY_CAP, LEVEL_THRESHOLDS};

    /// March 2027: the 1st is a Monday, so the 6th/7th and 13th/14th are weekends.
    fn d(day: u8) -> Date {
        Date::new(2027, 3, day).expect("valid March date")
    }

    fn at(day: u8, hour: u16, minute: u16) -> LocalDateTime {
        LocalDateTime::at(d(day), TimeOfDay::hm(hour, minute))
    }

    fn cfg() -> ScheduleConfig {
        ScheduleConfig::default()
    }

    /// A day the user is at the desk: rollover, appearance, then `cups` drinks in the morning.
    fn live_day(m: &mut Memory, day: u8, cups: u32) -> DayRollover {
        let roll = m.roll_day(d(day), &cfg());
        m.touch(d(day));
        for _ in 0..cups {
            m.record_drink(at(day, 9, 0), cfg().daily_goal_cups);
        }
        roll
    }

    #[test]
    fn second_rollover_on_the_same_day_changes_nothing() {
        let mut m = Memory::fresh();
        live_day(&mut m, 1, 8);
        live_day(&mut m, 2, 3);
        m.record_pet();
        let before = m.clone();
        assert_eq!(m.roll_day(d(2), &cfg()), DayRollover::default());
        assert_eq!(m, before);
    }

    #[test]
    fn new_day_resets_counters_and_flags() {
        let mut m = Memory::fresh();
        live_day(&mut m, 1, 8);
        m.record_pet();
        m.today.morning_asked = true;
        let mut wide = cfg();
        wide.daily_goal_cups = 10;
        m.roll_day(d(2), &wide);
        assert_eq!(m.cups.today, 0);
        assert_eq!(m.cups.goal, 10);
        assert_eq!(m.cups.date, Some(d(2)));
        assert_eq!(m.cups.total, 8);
        assert_eq!(m.today, DailyFlags { date: Some(d(2)), ..DailyFlags::default() });
        assert_eq!(m.cups.history, vec![DayRecord { date: d(1), cups: 8, goal: 8 }]);
    }

    #[test]
    fn streak_counts_work_days_only() {
        let mut m = Memory::fresh();
        for day in 1..=5 {
            live_day(&mut m, day, 8);
        }
        live_day(&mut m, 6, 12);
        assert_eq!(m.cups.streak, 5, "Mon..Fri reached the goal");
        live_day(&mut m, 7, 0);
        assert_eq!(m.cups.streak, 5, "a weekend drink neither extends the streak");
        let monday = live_day(&mut m, 8, 8);
        assert_eq!(m.cups.streak, 5, "nor does a dry weekend break it");
        assert!(!monday.streak_broken);
        live_day(&mut m, 9, 0);
        assert_eq!(m.cups.streak, 6);
    }

    #[test]
    fn missing_the_goal_or_a_whole_work_day_breaks_the_streak() {
        let mut m = Memory::fresh();
        live_day(&mut m, 1, 8);
        live_day(&mut m, 2, 8);
        live_day(&mut m, 3, 3);
        let thursday = live_day(&mut m, 4, 8);
        assert_eq!(m.cups.streak, 0);
        assert!(thursday.streak_broken);
        let friday = live_day(&mut m, 5, 0);
        assert_eq!(m.cups.streak, 1);
        assert!(!friday.streak_broken);
        let tuesday = live_day(&mut m, 9, 8);
        assert_eq!(m.cups.streak, 0, "Friday had no cup and Monday was skipped entirely");
        assert!(tuesday.streak_broken);
        let mut n = Memory::fresh();
        live_day(&mut n, 1, 8);
        live_day(&mut n, 3, 0);
        assert_eq!(n.cups.streak, 0, "Tuesday with the PC off breaks it");
    }

    #[test]
    fn a_clock_set_back_and_restored_keeps_the_streak_and_every_cup() {
        let cups_on_record = |m: &Memory| m.cups.history.iter().map(|r| u64::from(r.cups)).sum::<u64>() + u64::from(m.cups.today);
        let mut m = Memory::fresh();
        for day in 1..=3 {
            live_day(&mut m, day, 8);
        }
        live_day(&mut m, 4, 5);
        assert_eq!(m.cups.streak, 3);
        let back = m.roll_day(d(2), &cfg());
        assert_eq!((m.cups.streak, back.streak_broken), (3, false), "going back settles nothing");
        assert_eq!(m.cups.history.last(), Some(&DayRecord { date: d(4), cups: 5, goal: 8 }));
        m.record_drink(at(2, 10, 0), 8);
        let restored = m.roll_day(d(4), &cfg());
        assert_eq!((m.cups.streak, restored.streak_broken), (3, false), "nor does coming back");
        for _ in 0..3 {
            m.record_drink(at(4, 16, 0), 8);
        }
        m.roll_day(d(5), &cfg());
        assert_eq!(m.cups.streak, 4, "Thursday settles once, with the cups of both visits");
        let days: Vec<(Date, u32)> = m.cups.history.iter().map(|r| (r.date, r.cups)).collect();
        assert_eq!(days, vec![(d(1), 8), (d(2), 9), (d(3), 8), (d(4), 8)]);
        assert_eq!(cups_on_record(&m), m.cups.total, "no cup lost or counted twice");

        let mut away = Memory::fresh();
        for day in 1..=4 {
            live_day(&mut away, day, 8);
        }
        away.roll_day(d(2), &cfg());
        let tuesday = away.roll_day(d(9), &cfg());
        assert!(tuesday.streak_broken, "Friday and Monday were still missed after Thursday");
        assert_eq!(away.cups.streak, 0);

        let mut ahead = Memory::fresh();
        live_day(&mut ahead, 1, 8);
        live_day(&mut ahead, 2, 8);
        live_day(&mut ahead, 24, 0);
        for day in 3..=5 {
            live_day(&mut ahead, day, 8);
        }
        live_day(&mut ahead, 8, 0);
        assert_eq!(ahead.cups.streak, 3, "after a clock set ahead and corrected, days count again");
    }

    #[test]
    fn current_streak_counts_today_once_the_goal_is_met_on_a_work_day() {
        let mut m = Memory::fresh();
        live_day(&mut m, 1, 8);
        live_day(&mut m, 2, 7);
        assert_eq!((m.cups.streak, m.current_streak(&cfg())), (1, 1), "Tuesday is one cup short");
        m.record_drink(at(2, 16, 0), 8);
        assert_eq!((m.cups.streak, m.current_streak(&cfg())), (1, 2));
        m.roll_day(d(3), &cfg());
        assert_eq!((m.cups.streak, m.current_streak(&cfg())), (2, 2), "the same count once Tuesday closes");
        let mut weekend = Memory::fresh();
        live_day(&mut weekend, 6, 8);
        assert_eq!(weekend.current_streak(&cfg()), 0, "a Saturday goal is not a streak day");
    }

    #[test]
    fn history_keeps_the_last_30_active_days_oldest_first() {
        let mut m = Memory::fresh();
        let start = d(1);
        for n in 0..40 {
            let day = start.add_days(n);
            m.roll_day(day, &cfg());
            m.touch(day);
            m.record_drink(LocalDateTime::at(day, TimeOfDay::hm(10, 0)), 8);
        }
        m.roll_day(start.add_days(40), &cfg());
        assert_eq!(m.cups.history.len(), HISTORY_DAYS);
        assert_eq!(m.cups.history.first().map(|r| r.date), Some(start.add_days(10)));
        assert_eq!(m.cups.history.last().map(|r| r.date), Some(start.add_days(39)));
        assert!(m.cups.history.windows(2).all(|w| w[0].date < w[1].date));
    }

    #[test]
    fn idle_days_with_the_pc_on_are_not_archived() {
        let mut m = Memory::fresh();
        live_day(&mut m, 5, 2);
        m.roll_day(d(6), &cfg());
        m.roll_day(d(7), &cfg());
        m.roll_day(d(8), &cfg());
        m.touch(d(8));
        m.roll_day(d(9), &cfg());
        let dates: Vec<Date> = m.cups.history.iter().map(|r| r.date).collect();
        assert_eq!(dates, vec![d(5), d(8)], "a seen day with no cup still counts, an unseen dry day does not");
    }

    #[test]
    fn best_day_only_moves_up() {
        let mut m = Memory::fresh();
        live_day(&mut m, 1, 5);
        live_day(&mut m, 2, 9);
        live_day(&mut m, 3, 7);
        live_day(&mut m, 4, 9);
        live_day(&mut m, 5, 0);
        assert_eq!(m.cups.best, Some(DayRecord { date: d(2), cups: 9, goal: 8 }));
        live_day(&mut m, 6, 10);
        live_day(&mut m, 7, 0);
        assert_eq!(m.cups.best.map(|b| (b.date, b.cups)), Some((d(6), 10)), "non-work days count for the best day");
    }

    #[test]
    fn absence_counts_missed_work_days_once() {
        let mut m = Memory::fresh();
        live_day(&mut m, 3, 4);
        let saturday = m.roll_day(d(6), &cfg());
        assert_eq!(saturday.absent_workdays, 2, "Thursday and Friday");
        m.roll_day(d(7), &cfg());
        let monday = m.roll_day(d(8), &cfg());
        assert_eq!(monday.absent_workdays, 2);
        let tuesday = live_day(&mut m, 9, 0);
        assert_eq!(tuesday.absent_workdays, 3);
        assert_eq!(m.today.absent_workdays, 3);
        assert_eq!(m.absences, vec![Absence { from: d(4), workdays: 3 }], "one absence, extended in place");
        let wednesday = live_day(&mut m, 10, 0);
        assert_eq!(wednesday.absent_workdays, 0);
        assert_eq!(m.today.absent_workdays, 0);
    }

    #[test]
    fn absences_skip_holidays_and_stay_capped() {
        let mut holidays = cfg();
        holidays.skip_dates = vec![d(4), d(5)];
        let mut m = Memory::fresh();
        m.roll_day(d(3), &holidays);
        m.touch(d(3));
        let monday = m.roll_day(d(8), &holidays);
        assert_eq!(monday.absent_workdays, 0, "Thursday and Friday were holidays");
        let mut n = Memory::fresh();
        let start = d(1);
        for week in 0..(HISTORY_DAYS as i64 + 5) {
            let seen = start.add_days(week * 7);
            n.roll_day(seen, &cfg());
            n.touch(seen);
        }
        assert_eq!(n.absences.len(), HISTORY_DAYS);
        assert!(n.absences.iter().all(|a| a.workdays == 4));
    }

    #[test]
    fn after_weekend_marks_the_first_work_day_back() {
        let mut m = Memory::fresh();
        assert!(!m.roll_day(d(1), &cfg()).after_weekend, "first run: nobody to miss yet");
        m.touch(d(1));
        live_day(&mut m, 5, 8);
        let monday = live_day(&mut m, 8, 8);
        assert!(monday.after_weekend);
        assert!(m.today.after_weekend);
        assert!(!live_day(&mut m, 9, 8).after_weekend);

        let mut summoned = Memory::fresh();
        live_day(&mut summoned, 5, 8);
        live_day(&mut summoned, 6, 0);
        assert!(!live_day(&mut summoned, 8, 8).after_weekend, "seen on Saturday, not alone all weekend");

        let mut long_weekend = cfg();
        long_weekend.skip_dates = vec![d(8)];
        let mut holiday = Memory::fresh();
        holiday.roll_day(d(5), &long_weekend);
        holiday.touch(d(5));
        assert!(!holiday.roll_day(d(8), &long_weekend).after_weekend, "holiday Monday is not a work day");
        assert!(holiday.roll_day(d(9), &long_weekend).after_weekend);
    }

    #[test]
    fn previous_workday_is_the_last_active_one() {
        let mut m = Memory::fresh();
        live_day(&mut m, 4, 3);
        live_day(&mut m, 5, 6);
        assert_eq!(m.previous_workday(d(8), &cfg()), Some(DayRecord { date: d(5), cups: 6, goal: 8 }), "live record before the rollover");
        let monday = m.roll_day(d(8), &cfg());
        assert_eq!(monday.previous, Some(DayRecord { date: d(5), cups: 6, goal: 8 }));
        m.roll_day(d(9), &cfg());
        assert_eq!(m.previous_workday(d(10), &cfg()).map(|r| r.date), Some(d(5)), "unseen Monday and Tuesday are skipped");
        live_day(&mut m, 13, 9);
        assert_eq!(m.previous_workday(d(15), &cfg()).map(|r| r.date), Some(d(5)), "Saturday is not a work day");
        assert_eq!(Memory::fresh().previous_workday(d(8), &cfg()), None);
    }

    #[test]
    fn drinks_award_cups_goal_and_crown_once() {
        let mut m = Memory::fresh();
        m.roll_day(d(1), &cfg());
        let first = m.record_drink(at(1, 9, 0), 3);
        assert_eq!(first, DrinkOutcome { cups_today: 1, goal_reached_now: false, crown_now: false });
        m.record_drink(at(1, 10, 0), 3);
        let goal = m.record_drink(at(1, 14, 59), 3);
        assert_eq!(goal, DrinkOutcome { cups_today: 3, goal_reached_now: true, crown_now: true });
        assert!(m.today.goal_awarded && m.today.crown);
        let extra = m.record_drink(at(1, 16, 0), 3);
        assert_eq!(extra, DrinkOutcome { cups_today: 4, goal_reached_now: false, crown_now: false });
        assert_eq!(m.profile.affection, 4 * AFFECTION_CUP + AFFECTION_GOAL_DAY);
        assert_eq!(m.cups.total, 4);
        assert_eq!(m.cups.last_drink, Some(at(1, 16, 0)));

        let mut late = Memory::fresh();
        late.roll_day(d(6), &cfg());
        let goal = late.record_drink(at(6, 15, 0), 1);
        assert!(goal.goal_reached_now && !goal.crown_now, "no crown from 15:00; Saturday still counts");
        assert!(late.today.goal_awarded && !late.today.crown);
    }

    #[test]
    fn petting_is_capped_per_day() {
        let mut m = Memory::fresh();
        m.roll_day(d(1), &cfg());
        let points: Vec<u32> = (0..4).map(|_| m.record_pet()).collect();
        assert_eq!(points.iter().sum::<u32>(), AFFECTION_PET_DAILY_CAP);
        assert_eq!(points.last(), Some(&0));
        assert_eq!(m.today.pet_points, AFFECTION_PET_DAILY_CAP);
        assert_eq!(m.profile.affection, AFFECTION_PET_DAILY_CAP);
        m.roll_day(d(2), &cfg());
        assert!(m.record_pet() > 0, "the cap resets with the day");
    }

    #[test]
    fn hide_and_seek_score_and_affection() {
        let mut m = Memory::fresh();
        assert_eq!(m.record_hide(true), AFFECTION_HIDE_WIN);
        assert_eq!(m.record_hide(false), 0);
        assert_eq!(m.record_hide(true), AFFECTION_HIDE_WIN);
        assert_eq!(m.hide, HideScore { user_wins: 2, giot_wins: 1 });
        assert_eq!(m.profile.affection, 2 * AFFECTION_HIDE_WIN);
    }

    #[test]
    fn affection_reports_level_ups() {
        let mut m = Memory::fresh();
        m.profile.affection = LEVEL_THRESHOLDS[1] - 1;
        assert_eq!(m.add_affection(1), Some(2));
        assert_eq!(m.add_affection(1), None);
        m.profile.affection = u32::MAX - 1;
        assert_eq!(m.add_affection(10), None);
        assert_eq!(m.profile.affection, u32::MAX);
    }

    #[test]
    fn touch_sets_first_met_once() {
        let mut m = Memory::fresh();
        m.touch(d(1));
        m.touch(d(9));
        assert_eq!(m.profile.first_met, Some(d(1)));
        assert_eq!(m.profile.last_seen, Some(d(9)));
        assert_eq!(m.days_known(d(8)), Some(7));
        assert_eq!(m.days_known(d(1).add_days(-3)), Some(0), "a clock set back never goes negative");
        assert_eq!(Memory::fresh().days_known(d(1)), None);
    }

    #[test]
    fn titles_keep_names_and_lowercase_pronouns() {
        let mut m = Memory::fresh();
        m.set_title("  Đại Ca ");
        assert_eq!(m.profile.title, "đại ca");
        m.set_title("Sếp");
        assert_eq!(m.profile.title, "sếp");
        m.set_title("  Chị Lan  ");
        assert_eq!(m.profile.title, "Chị Lan");
        m.set_title("Ba\u{0323}n");
        assert_eq!(m.profile.title, "bạn", "decomposed input is NFC-normalized before matching");
    }

    #[test]
    fn unlocks_meetings_and_celebrations_are_recorded_once() {
        let mut m = Memory::fresh();
        assert!(m.unlock_accessory(AccessoryKind::WaterStar));
        assert!(!m.unlock_accessory(AccessoryKind::WaterStar));
        assert!(m.unlock_accessory(AccessoryKind::Seashell));
        assert_eq!(m.accessories, vec![AccessoryKind::WaterStar, AccessoryKind::Seashell]);
        assert!(m.meet(CharacterId::TraSua));
        assert!(!m.meet(CharacterId::TraSua));
        assert_eq!(m.cast.met, vec![CharacterId::TraSua]);
        m.celebrate_anniversary(7);
        m.celebrate_anniversary(7);
        m.celebrate_anniversary(30);
        assert_eq!(m.anniversaries, vec![7, 30]);
        m.celebrate_level(3);
        m.celebrate_level(2);
        assert_eq!(m.profile.level_celebrated, 3);
    }

    #[test]
    fn atomic_save_round_trips_and_leaves_no_temp_file() {
        let tmp = TempDir::new("memory-save");
        let path = tmp.0.join("memory.toml");
        let mut m = Memory::fresh();
        live_day(&mut m, 1, 8);
        live_day(&mut m, 2, 3);
        m.set_title("cậu");
        m.unlock_accessory(AccessoryKind::Bow);
        m.save_atomic(&path).expect("first save");
        m.record_drink(at(2, 11, 0), 8);
        m.save_atomic(&path).expect("save over an existing file");
        assert!(!with_suffix(&path, ".tmp").exists());
        assert_eq!(Memory::load(&path), LoadOutcome::Loaded(m));
    }

    #[test]
    fn save_into_a_missing_directory_fails_cleanly() {
        let tmp = TempDir::new("memory-nodir");
        let path = tmp.0.join("absent").join("memory.toml");
        assert!(Memory::fresh().save_atomic(&path).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn missing_file_starts_fresh() {
        let tmp = TempDir::new("memory-missing");
        assert_eq!(Memory::load(&tmp.0.join("memory.toml")), LoadOutcome::Fresh(Memory::fresh()));
    }

    #[test]
    fn corrupt_file_is_moved_aside_and_memory_starts_fresh() {
        let tmp = TempDir::new("memory-corrupt");
        let path = tmp.0.join("memory.toml");
        let garbage = "[profile]\naffection = 12\n[cups\ntotal = ";
        fs::write(&path, garbage).expect("write garbage");
        match Memory::load(&path) {
            LoadOutcome::Corrupt { memory, backup, error } => {
                assert_eq!(memory, Memory::fresh());
                assert_eq!(backup, tmp.0.join("memory.toml.bad"));
                assert!(error.starts_with("Dòng 3:"), "{error}");
                assert_eq!(fs::read_to_string(&backup).expect("backup kept"), garbage);
            }
            other => panic!("expected Corrupt, got {other:?}"),
        }
        assert!(!path.exists());
        fs::write(&path, [0xff_u8, 0xfe, 0x00]).expect("write binary");
        assert!(matches!(Memory::load(&path), LoadOutcome::Corrupt { .. }), "invalid UTF-8 is corrupt too");
    }

    /// Another process holding the file open: `FILE_SHARE_READ` blocks a rename but not a copy, 0 blocks both.
    fn hold_open(path: &Path, share_mode: u32) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new().read(true).share_mode(share_mode).open(path).expect("hold the file open")
    }

    const FILE_SHARE_READ: u32 = 1;

    #[test]
    fn a_corrupt_file_that_cannot_be_renamed_is_copied_aside() {
        let tmp = TempDir::new("memory-copy");
        let path = tmp.0.join("memory.toml");
        let garbage = "[cups\n";
        fs::write(&path, garbage).expect("write garbage");
        let reader = hold_open(&path, FILE_SHARE_READ);
        let outcome = Memory::load(&path);
        drop(reader);
        let LoadOutcome::Corrupt { memory, backup, error } = outcome else { panic!("expected Corrupt, got {outcome:?}") };
        assert_eq!(memory, Memory::fresh());
        assert!(error.starts_with("Dòng 1:") && !error.contains("failed"), "{error}");
        assert_eq!(fs::read_to_string(&backup).expect("copy kept"), garbage);
        assert!(path.exists(), "the original stays where it was");
    }

    #[test]
    fn a_locked_file_is_reported_unreadable_and_left_untouched() {
        let tmp = TempDir::new("memory-locked");
        let path = tmp.0.join("memory.toml");
        let mut m = Memory::fresh();
        live_day(&mut m, 1, 3);
        m.save_atomic(&path).expect("save");
        let saved = fs::read(&path).expect("saved bytes");
        let lock = hold_open(&path, 0);
        let outcome = Memory::load(&path);
        drop(lock);
        let LoadOutcome::Unavailable { memory, error } = outcome else { panic!("expected Unavailable, got {outcome:?}") };
        assert_eq!(memory, Memory::fresh());
        assert!(error.starts_with("read failed:") && error.contains("backup to"), "{error}");
        assert!(!with_suffix(&path, ".bad").exists());
        assert_eq!(fs::read(&path).expect("still there"), saved, "the real memory is neither moved nor changed");
        assert_eq!(Memory::load(&path), LoadOutcome::Loaded(m), "it loads again once the lock is gone");
    }

    #[test]
    fn old_files_without_version_or_new_fields_still_load() {
        let tmp = TempDir::new("memory-old");
        let path = tmp.0.join("memory.toml");
        fs::write(&path, "[profile]\naffection = 70\ntitle = \"sếp\"\n").expect("write");
        let LoadOutcome::Loaded(m) = Memory::load(&path) else { panic!("partial file loads") };
        assert_eq!(m.version, MEMORY_VERSION);
        assert_eq!(m.profile.affection, 70);
        assert_eq!(m.cups, CupLog::default());
        assert!(Memory::from_toml("[cups]\ntotal = -1\n").is_err(), "negative counts are rejected");
    }
}
