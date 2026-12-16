//! Weekly diary (docs/arch/architecture.md § Diary): on Friday afternoon (or the first appearance after) Giọt hands over a hand-written card summing up the week from `Memory`:
//! cups per day as a mini chart, the best day, funny counts (pokes, tickles, games, eggs, harvests), doodles. Many template sentences (`assets/diary.toml`) so no two weeks read alike.
//! Pure: `summarize` reads `Memory`, `compose` fills templates with an rng; the card art is `render::cards` (`CardSpec::Diary`).

use crate::achievement::Counters;
use crate::config::ScheduleConfig;
use crate::dialogue::check_text;
use crate::memory::Memory;
use crate::scheduler::is_work_day;
use crate::time::{Date, LocalDateTime, Weekday};
use crate::tuning::{DIARY_FROM_HOUR, DIARY_MIN_WORK_DAYS};
use serde::{Deserialize, Serialize};

pub const EMBEDDED_DIARY: &str = include_str!("../assets/diary.toml");

/// Which part of the card a template sentence belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiaryKind {
    /// "Tuần này...": one opener.
    Opening,
    /// The week's total, `{tong}`.
    Cups,
    /// `{ngay_tot}` (weekday name) and `{ly}`.
    BestDay,
    /// The chart caption.
    ChartNote,
    /// Days that reached the goal, `{ngay_du}`.
    GoalDays,
    /// The streak, `{ngay}`.
    Streak,
    /// Funny counts: only drawn when the count is above zero.
    Pokes,
    Tickles,
    Games,
    Eggs,
    Harvests,
    Pets,
    /// A week with almost nothing to count.
    QuietWeek,
    /// The sign-off, `{ten}`.
    Closing,
}

/// One `[[line]]` of diary.toml. `text` <= 60 chars; placeholders are `DiaryVar` tokens plus `{ten}`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiaryTemplate {
    pub kind: DiaryKind,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiaryFile {
    #[serde(default, rename = "line")]
    pub lines: Vec<DiaryTemplate>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiaryTemplates {
    pub lines: Vec<DiaryTemplate>,
}

impl DiaryTemplates {
    pub fn parse(text: &str) -> Result<DiaryTemplates, String> {
        toml::from_str::<DiaryFile>(text).map(|f| DiaryTemplates { lines: f.lines }).map_err(|e| e.to_string())
    }

    pub fn embedded() -> Result<DiaryTemplates, String> {
        DiaryTemplates::parse(EMBEDDED_DIARY)
    }

    /// Length, placeholders valid for the kind, no dash characters (`dialogue::check_text`).
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        for line in &self.lines {
            let at = format!("diary {:?} \"{}\"", line.kind, line.text);
            let mut masked = line.text.clone();
            for var in DiaryVar::ALL {
                if line.text.contains(var.token()) {
                    if !line.kind.vars().contains(&var) {
                        errs.push(format!("{at}: {} not allowed here", var.token()));
                    }
                    masked = masked.replace(var.token(), &"x".repeat(var.token().chars().count()));
                }
            }
            errs.extend(check_text(&masked, &[], DIARY_LINE_MAX_CHARS).into_iter().map(|e| format!("{at}: {e}")));
        }
        errs
    }
}

const DIARY_LINE_MAX_CHARS: usize = 60;

/// The placeholders a diary sentence may carry besides `{ten}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DiaryVar {
    Tong,
    NgayTot,
    Ly,
    NgayDu,
    Ngay,
    So,
}

impl DiaryVar {
    const ALL: [DiaryVar; 6] = [DiaryVar::Tong, DiaryVar::NgayTot, DiaryVar::Ly, DiaryVar::NgayDu, DiaryVar::Ngay, DiaryVar::So];

    fn token(self) -> &'static str {
        match self {
            DiaryVar::Tong => "{tong}",
            DiaryVar::NgayTot => "{ngay_tot}",
            DiaryVar::Ly => "{ly}",
            DiaryVar::NgayDu => "{ngay_du}",
            DiaryVar::Ngay => "{ngay}",
            DiaryVar::So => "{so}",
        }
    }
}

impl DiaryKind {
    /// The count placeholders this kind has a number for.
    fn vars(self) -> &'static [DiaryVar] {
        match self {
            DiaryKind::Cups => &[DiaryVar::Tong],
            DiaryKind::BestDay => &[DiaryVar::NgayTot, DiaryVar::Ly],
            DiaryKind::GoalDays => &[DiaryVar::NgayDu],
            DiaryKind::Streak => &[DiaryVar::Ngay],
            DiaryKind::Pokes | DiaryKind::Tickles | DiaryKind::Games | DiaryKind::Eggs | DiaryKind::Harvests | DiaryKind::Pets => &[DiaryVar::So],
            DiaryKind::Opening | DiaryKind::ChartNote | DiaryKind::QuietWeek | DiaryKind::Closing => &[],
        }
    }
}

/// `memory.toml [diary]`. Writers: `roll_week`, `mark_sent`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiaryLog {
    /// Monday of the week the baselines below belong to.
    pub week_start: Option<Date>,
    /// Lifetime counters, eggs found and fruits harvested at the start of that week; the week's own counts are the difference.
    pub base: Counters,
    pub base_eggs: u32,
    pub base_harvests: u32,
    /// Monday of the last week whose card was shown.
    pub sent_week: Option<Date>,
    /// The baseline of the week before `week_start`, so a card skipped on Friday can still be written on the next work day.
    pub prev: Option<PrevWeek>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrevWeek {
    pub week_start: Date,
    pub base: Counters,
    pub base_eggs: u32,
    pub base_harvests: u32,
}

/// The week in numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeekSummary {
    pub week_start: Date,
    /// Monday..Sunday; `None` for a day with no record (not a work day, or before the first meeting).
    pub cups_per_day: [Option<u32>; 7],
    pub goal: u32,
    pub total: u32,
    pub best_day: Option<(Weekday, u32)>,
    pub goal_days: u32,
    pub streak: u32,
    pub pokes: u32,
    pub tickles: u32,
    pub pets: u32,
    pub games: u32,
    pub eggs: u32,
    pub harvests: u32,
}

fn week_monday(date: Date) -> Date {
    date.add_days(-i64::from(date.weekday().index()))
}

/// The lifetime numbers a week's counts are differences of.
#[derive(Clone, Copy)]
struct Tally {
    counters: Counters,
    eggs: u32,
    harvests: u32,
}

impl Tally {
    fn now(memory: &Memory) -> Tally {
        Tally {
            counters: memory.collection.counters,
            eggs: u32::try_from(memory.collection.eggs.len()).unwrap_or(u32::MAX),
            harvests: memory.garden.fruits_total(),
        }
    }
}

/// Starts a new baseline when `today` is in a later week than `memory.diary.week_start` (Monday-based).
pub fn roll_week(memory: &mut Memory, today: Date) {
    let monday = week_monday(today);
    if memory.diary.week_start.is_some_and(|started| started >= monday) {
        return;
    }
    let now = Tally::now(memory);
    let log = &mut memory.diary;
    log.prev = log.week_start.map(|week_start| PrevWeek { week_start, base: log.base, base_eggs: log.base_eggs, base_harvests: log.base_harvests });
    log.week_start = Some(monday);
    log.base = now.counters;
    log.base_eggs = now.eggs;
    log.base_harvests = now.harvests;
}

/// What happened during the week starting `monday`, from its baseline and the next one (or now), when the log holds them.
fn week_tallies(memory: &Memory, monday: Date) -> Option<(Tally, Tally)> {
    let log = &memory.diary;
    let base_of = |base: Counters, eggs: u32, harvests: u32| Tally { counters: base, eggs, harvests };
    if log.week_start == Some(monday) {
        return Some((base_of(log.base, log.base_eggs, log.base_harvests), Tally::now(memory)));
    }
    let prev = log.prev.as_ref().filter(|p| p.week_start == monday && log.week_start == Some(monday.add_days(7)))?;
    Some((base_of(prev.base, prev.base_eggs, prev.base_harvests), base_of(log.base, log.base_eggs, log.base_harvests)))
}

fn goal_reached(cups: u32, goal: u32) -> bool {
    goal > 0 && cups >= goal
}

/// Reads the week containing `today` (cups from `cups.history` and `cups.today`, counts as deltas from the baseline).
pub fn summarize(memory: &Memory, cfg: &ScheduleConfig, today: Date) -> WeekSummary {
    let week_start = week_monday(today);
    let live_goal = if memory.cups.goal > 0 { memory.cups.goal } else { cfg.daily_goal_cups };
    let mut cups_per_day = [None; 7];
    let mut day_goals = [0u32; 7];
    for (slot, offset) in cups_per_day.iter_mut().zip(0i64..) {
        let date = week_start.add_days(offset);
        let live = memory.cups.date == Some(date) && (memory.cups.today > 0 || is_work_day(cfg, date));
        let record = memory.cups.history.iter().find(|r| r.date == date);
        if live {
            *slot = Some(memory.cups.today);
            day_goals[offset as usize] = live_goal;
        } else if let Some(r) = record {
            *slot = Some(r.cups);
            day_goals[offset as usize] = r.goal;
        }
    }
    let total = cups_per_day.iter().flatten().sum();
    let best_day = cups_per_day
        .iter()
        .enumerate()
        .filter_map(|(i, c)| c.filter(|c| *c > 0).map(|c| (i, c)))
        .fold(None, |best: Option<(usize, u32)>, (i, c)| if best.is_none_or(|(_, b)| c > b) { Some((i, c)) } else { best })
        .map(|(i, c)| (Weekday::from_index(i as u8), c));
    let goal_days = cups_per_day.iter().zip(day_goals).filter(|(c, g)| c.is_some_and(|c| goal_reached(c, *g))).count() as u32;
    let (mut pokes, mut tickles, mut pets, mut games, mut eggs, mut harvests) = (0, 0, 0, 0, 0, 0);
    if let Some((from, to)) = week_tallies(memory, week_start) {
        let gained = |a: u32, b: u32| b.saturating_sub(a);
        pokes = gained(from.counters.pokes, to.counters.pokes);
        tickles = gained(from.counters.tickles, to.counters.tickles);
        pets = gained(from.counters.pets, to.counters.pets);
        games = gained(from.counters.games_played, to.counters.games_played);
        eggs = gained(from.eggs, to.eggs);
        harvests = gained(from.harvests, to.harvests);
    }
    WeekSummary { week_start, cups_per_day, goal: live_goal, total, best_day, goal_days, streak: memory.current_streak(cfg), pokes, tickles, pets, games, eggs, harvests }
}

/// The week whose card is due now, or `None`: from `DIARY_FROM_HOUR` on Friday, or at the first appearance on a later day before the next Friday, once per week (`sent_week`), and only when the week has at least `DIARY_MIN_WORK_DAYS` recorded days.
pub fn due_week(memory: &Memory, cfg: &ScheduleConfig, now: LocalDateTime) -> Option<Date> {
    let this_week = week_monday(now.date);
    let friday_card_open = match now.date.weekday() {
        Weekday::Fri => now.time.hour() >= DIARY_FROM_HOUR,
        Weekday::Sat | Weekday::Sun => true,
        _ => false,
    };
    let week = if friday_card_open { this_week } else { this_week.add_days(-7) };
    if memory.diary.sent_week.is_some_and(|sent| sent >= week) {
        return None;
    }
    let readable = (week == this_week && memory.diary.week_start == Some(week)) || memory.diary.prev.as_ref().is_some_and(|p| p.week_start == week);
    let recorded = summarize(memory, cfg, week).cups_per_day.iter().flatten().count() as u32;
    (readable && recorded >= DIARY_MIN_WORK_DAYS).then_some(week)
}

pub fn mark_sent(memory: &mut Memory, week_start: Date) {
    memory.diary.sent_week = Some(week_start);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Doodle {
    Heart,
    Star,
    Drop,
    Flower,
    Cloud,
    Sun,
    Squiggle,
    Cup,
    Smile,
    Arrow,
    Sparkle,
    Leaf,
}

/// What the card shows: the handwritten sentences, the chart and the doodles scattered in the margins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiaryPage {
    pub week_start: Date,
    /// Date line, "Thứ sáu, 12/12".
    pub heading: String,
    pub lines: Vec<String>,
    pub chart: [Option<u32>; 7],
    pub goal: u32,
    pub best_index: Option<usize>,
    /// One handwritten remark under the chart (`DiaryKind::ChartNote`), when the templates have one.
    pub chart_note: Option<String>,
    pub doodles: Vec<Doodle>,
}

const WEEKDAY_NAMES_VI: [&str; 7] = ["thứ hai", "thứ ba", "thứ tư", "thứ năm", "thứ sáu", "thứ bảy", "chủ nhật"];
const FUNNY_LINES_MAX: usize = 3;
const DOODLES_MIN: usize = 4;
const DOODLES_EXTRA_MAX: usize = 3;
/// A streak shorter than this is not worth a line.
const STREAK_LINE_MIN: u32 = 2;

const DOODLES: [Doodle; 12] = [
    Doodle::Heart,
    Doodle::Star,
    Doodle::Drop,
    Doodle::Flower,
    Doodle::Cloud,
    Doodle::Sun,
    Doodle::Squiggle,
    Doodle::Cup,
    Doodle::Smile,
    Doodle::Arrow,
    Doodle::Sparkle,
    Doodle::Leaf,
];

fn weekday_name_vi(day: Weekday) -> &'static str {
    WEEKDAY_NAMES_VI[usize::from(day.index())]
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// Replaces every placeholder with its value (`so` is this line's count) and removes any leftover `{...}`, so a malformed template never prints a raw token.
fn fill(text: &str, summary: &WeekSummary, title: &str, so: u32) -> String {
    let (best_name, best_cups) = summary.best_day.map_or(("", 0), |(day, cups)| (weekday_name_vi(day), cups));
    let filled = text
        .replace("{ten}", title)
        .replace("{tong}", &summary.total.to_string())
        .replace("{ngay_tot}", best_name)
        .replace("{ly}", &best_cups.to_string())
        .replace("{ngay_du}", &summary.goal_days.to_string())
        .replace("{ngay}", &summary.streak.to_string())
        .replace("{so}", &so.to_string());
    let mut out = String::with_capacity(filled.len());
    let mut rest = filled.as_str();
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = rest[open..].find('}').map_or("", |close| &rest[open + close + 1..]);
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// Fills one opener, the cups and best-day lines, up to three funny lines whose counts are above zero (or the quiet-week line), the streak and goal-day lines when they apply, and a closing.
pub fn compose(summary: &WeekSummary, templates: &DiaryTemplates, title: &str, today: Date, rng: &mut fastrand::Rng) -> DiaryPage {
    let mut lines = Vec::new();
    let mut say = |kind: DiaryKind, so: u32, rng: &mut fastrand::Rng| {
        let pool: Vec<&DiaryTemplate> = templates.lines.iter().filter(|l| l.kind == kind).collect();
        if let Some(template) = rng.choice(pool.iter()) {
            let line = fill(&template.text, summary, title, so);
            if !line.is_empty() {
                lines.push(line);
            }
        }
    };
    say(DiaryKind::Opening, 0, rng);
    say(DiaryKind::Cups, 0, rng);
    if summary.best_day.is_some() {
        say(DiaryKind::BestDay, 0, rng);
    }
    if summary.goal_days > 0 {
        say(DiaryKind::GoalDays, 0, rng);
    }
    if summary.streak >= STREAK_LINE_MIN {
        say(DiaryKind::Streak, 0, rng);
    }
    let mut funny = [
        (DiaryKind::Pokes, summary.pokes),
        (DiaryKind::Tickles, summary.tickles),
        (DiaryKind::Games, summary.games),
        (DiaryKind::Eggs, summary.eggs),
        (DiaryKind::Harvests, summary.harvests),
        (DiaryKind::Pets, summary.pets),
    ];
    rng.shuffle(&mut funny);
    let counted: Vec<(DiaryKind, u32)> = funny.into_iter().filter(|(_, n)| *n > 0).take(FUNNY_LINES_MAX).collect();
    if counted.is_empty() {
        say(DiaryKind::QuietWeek, 0, rng);
    }
    for (kind, n) in counted {
        say(kind, n, rng);
    }
    say(DiaryKind::Closing, 0, rng);
    let notes: Vec<&DiaryTemplate> = templates.lines.iter().filter(|l| l.kind == DiaryKind::ChartNote).collect();
    let chart_note = rng.choice(notes.iter()).map(|t| fill(&t.text, summary, title, 0)).filter(|note| !note.is_empty());

    let mut doodles = DOODLES.to_vec();
    rng.shuffle(&mut doodles);
    doodles.truncate(DOODLES_MIN + rng.usize(..=DOODLES_EXTRA_MAX));
    DiaryPage {
        week_start: summary.week_start,
        heading: format!("{}, {}/{}", capitalized(weekday_name_vi(today.weekday())), today.day, today.month),
        lines,
        chart: summary.cups_per_day,
        goal: summary.goal,
        best_index: summary.best_day.map(|(day, _)| usize::from(day.index())),
        chart_note,
        doodles,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::DayRecord;
    use crate::time::TimeOfDay;

    fn date(day: u8) -> Date {
        Date::new(2026, 12, day).expect("valid date")
    }

    fn at(day: u8, hour: u16, minute: u16) -> LocalDateTime {
        LocalDateTime::at(date(day), TimeOfDay::hm(hour, minute))
    }

    fn template(kind: DiaryKind, text: &str) -> DiaryTemplate {
        DiaryTemplate { kind, text: text.to_string() }
    }

    fn memory_with_days(days: &[u8]) -> Memory {
        let mut m = Memory::default();
        m.cups.history = days.iter().map(|d| DayRecord { date: date(*d), cups: 5, goal: 8 }).collect();
        m
    }

    #[test]
    fn mark_sent_records_the_week() {
        let mut m = Memory::default();
        mark_sent(&mut m, date(14));
        assert_eq!(m.diary.sent_week, Some(date(14)));
    }

    #[test]
    fn week_boundaries_are_monday_based_and_baselines_are_kept() {
        let mut m = Memory::default();
        m.collection.counters.pokes = 10;
        roll_week(&mut m, date(20));
        assert_eq!((m.diary.week_start, m.diary.base.pokes, m.diary.prev.clone()), (Some(date(14)), 10, None));
        m.collection.counters.pokes = 14;
        roll_week(&mut m, date(18));
        assert_eq!(m.diary.base.pokes, 10, "same week keeps its baseline");
        roll_week(&mut m, date(21));
        assert_eq!((m.diary.week_start, m.diary.base.pokes), (Some(date(21)), 14));
        assert_eq!(m.diary.prev.as_ref().map(|p| (p.week_start, p.base.pokes)), Some((date(14), 10)));
        roll_week(&mut m, date(13));
        assert_eq!(m.diary.week_start, Some(date(21)), "a clock set back never rewinds the baseline");
        let s = summarize(&m, &ScheduleConfig::default(), date(16));
        assert_eq!((s.week_start, s.pokes), (date(14), 4), "last week's count is the next baseline minus its own");
    }

    #[test]
    fn summarize_reads_cups_best_day_and_goal_days() {
        let mut m = memory_with_days(&[14, 15]);
        m.cups.history[1].cups = 9;
        m.cups.date = Some(date(16));
        m.cups.today = 4;
        m.cups.goal = 8;
        roll_week(&mut m, date(16));
        m.collection.counters.games_played = 3;
        let s = summarize(&m, &ScheduleConfig::default(), date(16));
        assert_eq!(s.cups_per_day, [Some(5), Some(9), Some(4), None, None, None, None]);
        assert_eq!((s.total, s.best_day, s.goal_days, s.games), (18, Some((Weekday::Tue, 9)), 1, 3));
    }

    #[test]
    fn due_week_matrix() {
        let cfg = ScheduleConfig::default();
        let mut m = memory_with_days(&[14, 15, 16]);
        roll_week(&mut m, date(14));
        assert_eq!(due_week(&m, &cfg, at(18, 14, 59)), None, "Friday before 15:00");
        assert_eq!(due_week(&m, &cfg, at(18, 15, 0)), Some(date(14)));
        assert_eq!(due_week(&m, &cfg, at(19, 9, 0)), Some(date(14)), "Saturday is the first appearance after");
        assert_eq!(due_week(&memory_with_days(&[14]), &cfg, at(18, 16, 0)), None, "fewer than two recorded days");
        let mut sent = m.clone();
        mark_sent(&mut sent, date(14));
        assert_eq!(due_week(&sent, &cfg, at(18, 16, 0)), None, "once per week");
        roll_week(&mut m, date(21));
        for (day, hour, expected) in [(21, 9, Some(date(14))), (24, 17, Some(date(14))), (25, 14, Some(date(14))), (25, 15, None)] {
            assert_eq!(due_week(&m, &cfg, at(day, hour, 0)), expected, "day {day} hour {hour}");
        }
        let mut forgotten = memory_with_days(&[14, 15]);
        roll_week(&mut forgotten, date(21));
        assert_eq!(due_week(&forgotten, &cfg, at(21, 9, 0)), None, "no baseline for the missed week");
    }

    #[test]
    fn templates_validate_kinds_length_and_dashes() {
        let ok = DiaryTemplates { lines: vec![template(DiaryKind::Cups, "{ten} ơi, {tong} ly nè"), template(DiaryKind::Closing, "Hẹn tuần sau nha {ten}")] };
        assert!(ok.validate().is_empty());
        let bad = DiaryTemplates {
            lines: vec![template(DiaryKind::Opening, "{so} lần"), template(DiaryKind::Cups, "ly \u{2013} ly"), template(DiaryKind::Pokes, &"a".repeat(61)), template(DiaryKind::Eggs, "{zzz}")],
        };
        assert_eq!(bad.validate().len(), 4);
    }

    #[test]
    fn compose_never_prints_a_placeholder_and_varies_between_weeks() {
        let templates = DiaryTemplates {
            lines: [DiaryKind::Opening, DiaryKind::Cups, DiaryKind::BestDay, DiaryKind::GoalDays, DiaryKind::Streak, DiaryKind::Pokes, DiaryKind::Games, DiaryKind::Closing]
                .into_iter()
                .flat_map(|k| (0..4).map(move |i| template(k, &format!("{k:?} {i} {{ten}} {{tong}} {{ngay_tot}} {{ly}} {{ngay_du}} {{ngay}} {{so}} {{zzz}} {{unclosed"))))
                .collect(),
        };
        let mut m = memory_with_days(&[14, 15, 16]);
        roll_week(&mut m, date(14));
        m.collection.counters.pokes = 7;
        m.collection.counters.games_played = 2;
        m.cups.streak = 3;
        let summary = summarize(&m, &ScheduleConfig::default(), date(18));
        let mut seen = std::collections::HashSet::new();
        for seed in 0..20 {
            let page = compose(&summary, &templates, "Anh", date(18), &mut fastrand::Rng::with_seed(seed));
            assert!(page.lines.iter().all(|l| !l.contains('{') && !l.contains('}')), "{:?}", page.lines);
            assert_eq!((page.heading.as_str(), page.lines.len()), ("Thứ sáu, 18/12", 7), "opener, cups, best day, streak, two funny, closing");
            assert!((DOODLES_MIN..=DOODLES_MIN + DOODLES_EXTRA_MAX).contains(&page.doodles.len()));
            seen.insert(page.lines.join("|"));
        }
        assert!(seen.len() > 5, "weeks must read differently");
        let quiet = WeekSummary { pokes: 0, games: 0, ..summary };
        let quiet_templates = DiaryTemplates { lines: vec![template(DiaryKind::QuietWeek, "Tuần yên ắng"), template(DiaryKind::Pokes, "chọc {so}")] };
        assert_eq!(compose(&quiet, &quiet_templates, "x", date(18), &mut fastrand::Rng::with_seed(1)).lines, ["Tuần yên ắng"]);
    }
}
