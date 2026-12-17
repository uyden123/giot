//! Pure director: what to show for a reminder or another moment (opening chain, chances, rate limits, level gates), per architecture.md § Show/director/scene contract.

use crate::activity::ActivityKind;
use crate::ambient::{self, AmbientKind, PickInput};
use crate::cast::rules;
use crate::character::CharacterId;
use crate::config::ScheduleConfig;
use crate::demo::DemoMode;
use crate::dialogue::Ctx;
use crate::easter::EasterEgg;
use crate::events::EventKind;
use crate::machine::MachineEvent;
use crate::minigame::GameId;
use crate::memory::Memory;
use crate::relationship::{unlocked, Feature};
use crate::scheduler::RemindInfo;
use crate::performance::TrickKind;
use crate::time::{Date, TimeOfDay};
use crate::tuning::{
    ABSENT_WORKDAYS_MIN, APP_REACT_CHANCE, CAST_CHANCE, CUC_DA_MIN_DAYS_APART, CUC_DA_MONTHS, GAME_INVITE_CHANCE, GAME_INVITE_MIN_LEVEL, GAME_INVITE_PER_DAY,
    HIGH_FIVE_CHANCE, QUIZ_CHANCE, QUIZ_PER_DAY, RECALL_CHANCE, TEAM_LINE_CHANCE, THIRD_BUTTON_CHANCE, TRA_SUA_MIN_DAYS_APART, VISITS_PER_DAY,
};

/// Decided at a tick or user action; the show resolves entrance, platform, app category and stage monitor on its first frame.
#[derive(Clone, Debug, PartialEq)]
pub enum ShowRequest {
    Reminder(RemindInfo),
    /// Tray left click: "Gọi tui hả?" + progress, garden pot alongside, auto-hide after `SUMMON_IDLE_HIDE_MS`.
    Summon,
    /// Menu "Vườn của Giọt".
    GardenView,
    Ambient(AmbientKind),
    SittingAlert,
    /// Story chapter (`replay` = from the tray menu: purely visual, no `Memory` change at all).
    Story { chapter: u8, replay: bool },
    /// Any scene by id (cast visit, anniversary, level-up, make-up, harvest).
    Scene(String),
    /// Drink recorded: water the garden for `GARDEN_WATER_SHOW_MS`.
    WaterAfterDrink,
    /// Tray "Chơi với Giọt": one minigame on the game layer with Giọt as commentator; blocks every other show until it ends.
    Minigame(GameId),
    /// An ambient slot used for the invitation: the `game_invite` scene with [Chơi!] [Để sau]; [Chơi!] starts a `Minigame`.
    GameInvite,
    /// An easter egg found by a gesture, the calendar, the clock, a count or a roll: plays its scene (`EasterEgg::scene_id`) and records it.
    Egg(EasterEgg),
    /// Menu "Uống rồi!" with no reminder on screen (cup already counted): `Celebrate` + the `drank` line, then the watering.
    Celebrate { goal_reached: bool, made_up: bool },
    /// A paper card on the desk: the quest card, the sticker book, the weekly diary page or a fun fact.
    Card(CardKind),
    /// "Biểu diễn đi!" or an ambient slot: one trick (`None` = Giọt picks an unlocked one that is not the last).
    Perform(Option<TrickKind>),
    /// Giọt pops in to say what the world queued in `Core::remarks` (a purchase, a found update, a Pomodoro start or stop).
    Remark,
    /// A machine remark (battery, uptime, late hours, many monitors).
    Machine(MachineEvent),
    /// The Pomodoro break prompt: round done, water and stretch, then the usual question.
    PomodoroBreak { long_break: bool },
    /// Coworker play (0.3.0): a tease, a visit, the shared tree; literal lines built from the event.
    Social(crate::coworker::SocialShow),
    Demo(DemoMode),
}

/// Which paper card a `ShowRequest::Card` shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    Quests,
    StickerBook,
    /// The weekly diary of the week starting on this Monday.
    Diary(Date),
    Fact,
}

/// What opens a reminder; the first match of the chain wins (§ Show/director/scene contract, Reminder rule 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    /// Trip day: a postcard instead of Giọt.
    Postcard,
    /// Story chapter told instead of the regular line.
    Chapter(u8),
    /// `anniversary_<days>` scene.
    Anniversary(u32),
    /// `level_up_<n>` scene.
    LevelUp(u8),
    /// One line before the regular question: `absent_days` (after its `absent_worry` line), `monday`, `welcome_back` or `recall_ignored`.
    Opener(Ctx),
    MorningAsk,
    /// `tra_sua_visit` or `cuc_da_visit`.
    Cast(CharacterId),
    /// A LAN neighbor's Giọt visits (`visit` scene).
    Visit,
    Quiz,
    Regular,
    /// A finished Pomodoro round: the round line, the break prompt (and a stretch on a long break), then the usual question.
    Pomodoro { long_break: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReminderPlan {
    pub opening: Opening,
    /// A `recall_*` line before the regular question.
    pub recall: Option<Ctx>,
    /// `team` / `team_nudge` after the regular line, before the buttons.
    pub team: Option<Ctx>,
    /// Third button [Trà sữa tính hông?].
    pub joke_button: bool,
}

/// Everything the opening chain reads, gathered by the world from memory, config, story and LAN.
#[derive(Clone, Debug, PartialEq)]
pub struct ReminderFacts {
    pub info: RemindInfo,
    pub level: u8,
    pub today: Date,
    pub trip_day: bool,
    pub chapter_due: Option<u8>,
    pub anniversary_due: Option<u32>,
    pub level_celebrated: u8,
    pub absent_workdays: u32,
    pub after_weekend: bool,
    pub opener_shown: bool,
    pub ignored_last_time: bool,
    pub morning_asked: bool,
    pub cast: CastFacts,
    pub visits_today: u8,
    pub neighbor_online: bool,
    pub quiz_done: u8,
    /// A question fits this level.
    pub quiz_available: bool,
    /// Recall ctxs whose count means something now (`recalls`).
    pub recalls: Vec<Ctx>,
    /// `team` or `team_nudge` when LAN neighbors are online.
    pub team: Option<Ctx>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CastFacts {
    pub level: u8,
    pub today: Date,
    pub time: TimeOfDay,
    pub side_characters: bool,
    pub tra_sua_last: Option<Date>,
    pub cuc_da_last: Option<Date>,
    /// Last visit of each `CharacterId::NEW_CAST` member (`cast::rules::SideFacts::last`).
    pub side_last: [Option<Date>; 4],
    /// Scenes played so far by each of them: picks `<name>_visit_1` then `_2`.
    pub side_visits: [u8; 4],
    /// Bit n = story chapter n told.
    pub chapters_told: u32,
}

/// Cast members whose visit is allowed today (level, config, rate limit, Cục Đá's summer months).
pub fn cast_eligible(f: &CastFacts) -> Vec<CharacterId> {
    if !f.side_characters || !unlocked(Feature::SideCast, f.level) {
        return Vec::new();
    }
    let apart = |last: Option<Date>, days: i64| last.is_none_or(|d| d.days_until(f.today) >= days);
    let mut out = Vec::new();
    if f.level >= CharacterId::TraSua.min_level() && apart(f.tra_sua_last, TRA_SUA_MIN_DAYS_APART) {
        out.push(CharacterId::TraSua);
    }
    if f.level >= CharacterId::CucDa.min_level() && CUC_DA_MONTHS.contains(&f.today.month) && apart(f.cuc_da_last, CUC_DA_MIN_DAYS_APART) {
        out.push(CharacterId::CucDa);
    }
    let side = rules::SideFacts { level: f.level, today: f.today, time: f.time, side_characters: f.side_characters, last: f.side_last, chapters_told: f.chapters_told };
    out.extend(rules::eligible(&side));
    out
}

/// Scene id of a cast visit; the four newer characters play their first scene, then the second, then alternate (`visits` = scenes played so far).
pub fn cast_scene(who: CharacterId, visits: u8) -> &'static str {
    match who {
        CharacterId::CucDa => "cuc_da_visit",
        other => match rules::scene_ids(other) {
            Some(ids) => ids[usize::from(visits % 2)],
            None => "tra_sua_visit",
        },
    }
}

/// Recall ctxs whose count is meaningful now (architecture.md § Data schemas, Recall gating), level-gated by `Ctx::min_level`.
pub fn recalls(memory: &Memory, cfg: &ScheduleConfig, today: Date, level: u8) -> Vec<Ctx> {
    let hide = memory.hide;
    let gates = [
        (Ctx::RecallStreak, memory.current_streak(cfg) >= 2),
        (Ctx::RecallHide, hide.user_wins.saturating_add(hide.giot_wins) >= 1),
        (Ctx::RecallFruits, memory.garden.fruits_total() >= 1),
        (Ctx::RecallBest, memory.cups.best.is_some_and(|b| b.date < today)),
        (Ctx::RecallAbsence, !memory.absences.is_empty()),
        (Ctx::RecallCast, !memory.cast.met.is_empty() || memory.cast.met_cursor),
        (Ctx::RecallYesterday, memory.previous_workday(today, cfg).is_some()),
        (Ctx::RecallTotal, memory.cups.total >= 1),
        (Ctx::RecallMet, memory.days_known(today).is_some_and(|d| d >= 1)),
    ];
    gates.into_iter().filter(|(ctx, ok)| *ok && ctx.min_level() <= level).map(|(ctx, _)| ctx).collect()
}

/// What an ambient slot plays: a Cục Đá visit when eligible and the chance hits, else `ambient::pick`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AmbientFacts {
    pub cast: CastFacts,
    pub hide_done_today: bool,
    pub garden_enabled: bool,
    pub has_taskbar: bool,
    pub last_event: Option<EventKind>,
    /// `behavior.minigames && behavior.minigame_invites`.
    pub invites_enabled: bool,
    /// Invitations already offered today (`DailyFlags::game_invites`).
    pub invites_today: u8,
}

/// Index of a new-cast member in `CastFacts::side_visits`.
pub fn side_index(who: CharacterId) -> Option<usize> {
    CharacterId::NEW_CAST.iter().position(|c| *c == who)
}

#[derive(Clone, Debug)]
pub struct Director {
    rng: fastrand::Rng,
}

impl Director {
    /// Deterministic chances (tests, reproducible demo runs).
    pub fn with_seed(seed: u64) -> Director {
        Director { rng: fastrand::Rng::with_seed(seed) }
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.rng.f32() < p
    }

    /// The opening chain of a reminder, first match wins.
    pub fn plan_reminder(&mut self, f: &ReminderFacts) -> ReminderPlan {
        let joke_button = f.info.nag == 0 && unlocked(Feature::JokeButton, f.level) && self.chance(THIRD_BUTTON_CHANCE);
        let plain = |opening| ReminderPlan { opening, recall: None, team: None, joke_button };
        if f.trip_day {
            return ReminderPlan { joke_button: false, ..plain(Opening::Postcard) };
        }
        if let Some(chapter) = f.chapter_due {
            return plain(Opening::Chapter(chapter));
        }
        if let Some(days) = f.anniversary_due {
            return plain(Opening::Anniversary(days));
        }
        if f.level >= 2 && f.level > f.level_celebrated {
            return plain(Opening::LevelUp(f.level));
        }
        if !f.opener_shown && f.absent_workdays >= ABSENT_WORKDAYS_MIN {
            return plain(Opening::Opener(Ctx::AbsentDays));
        }
        if !f.opener_shown && f.after_weekend && unlocked(Feature::MondayMissYou, f.level) {
            return plain(Opening::Opener(Ctx::Monday));
        }
        if f.info.welcome_back {
            return plain(Opening::Opener(Ctx::WelcomeBack));
        }
        if f.ignored_last_time && Ctx::RecallIgnored.min_level() <= f.level {
            return plain(Opening::Opener(Ctx::RecallIgnored));
        }
        if !f.morning_asked {
            return plain(Opening::MorningAsk);
        }
        let cast = cast_eligible(&f.cast);
        if !cast.is_empty() && self.chance(CAST_CHANCE) {
            if let Some(who) = self.rng.choice(cast) {
                return plain(Opening::Cast(who));
            }
        }
        if f.neighbor_online && f.visits_today < VISITS_PER_DAY {
            return plain(Opening::Visit);
        }
        if unlocked(Feature::Quiz, f.level) && f.quiz_available && f.quiz_done < QUIZ_PER_DAY && self.chance(QUIZ_CHANCE) {
            return plain(Opening::Quiz);
        }
        let recall = if !f.recalls.is_empty() && self.chance(RECALL_CHANCE) { self.rng.choice(f.recalls.iter().copied()) } else { None };
        let team = f.team.filter(|_| self.chance(TEAM_LINE_CHANCE));
        ReminderPlan { opening: Opening::Regular, recall, team, joke_button }
    }

    /// Ambient slot content (§ Show/director/scene contract, Other shows).
    pub fn ambient(&mut self, f: &AmbientFacts) -> ShowRequest {
        let cast = cast_eligible(&f.cast);
        if cast.contains(&CharacterId::CucDa) && self.chance(CAST_CHANCE) {
            return ShowRequest::Scene(cast_scene(CharacterId::CucDa, 0).to_string());
        }
        let newer: Vec<CharacterId> = cast.into_iter().filter(|who| side_index(*who).is_some()).collect();
        if !newer.is_empty() && self.chance(CAST_CHANCE) {
            if let Some(who) = self.rng.choice(newer) {
                let visits = side_index(who).map_or(0, |i| f.cast.side_visits[i]);
                return ShowRequest::Scene(cast_scene(who, visits).to_string());
            }
        }
        if f.invites_enabled && f.cast.level >= GAME_INVITE_MIN_LEVEL && f.invites_today < GAME_INVITE_PER_DAY && self.chance(GAME_INVITE_CHANCE) {
            return ShowRequest::GameInvite;
        }
        let input = PickInput {
            hide_done_today: f.hide_done_today,
            garden_enabled: f.garden_enabled,
            has_taskbar: f.has_taskbar,
            last_event: f.last_event,
            ..PickInput::new(f.cast.level, f.cast.today)
        };
        ShowRequest::Ambient(ambient::pick(input, &mut self.rng))
    }

    /// From level 2, an answered reminder sometimes ends with Con Trỏ's high five.
    pub fn high_five_after_answer(&mut self, level: u8) -> bool {
        unlocked(Feature::HighFive, level) && self.chance(HIGH_FIVE_CHANCE)
    }

    /// `app_react` replaces the regular line when the first frame found a category.
    pub fn app_react(&mut self) -> bool {
        self.chance(APP_REACT_CHANCE)
    }
}

/// Requests a demo mode plays, in order; `--demo` and `--demo-story` cycle through several.
pub fn demo_requests(mode: DemoMode, chapters: &[u8]) -> Vec<ShowRequest> {
    use crate::demo::CastDemo;
    match mode {
        DemoMode::Story => chapters.iter().map(|&chapter| ShowRequest::Story { chapter, replay: true }).collect(),
        DemoMode::Cast(CastDemo::TraSua) => vec![ShowRequest::Scene(cast_scene(CharacterId::TraSua, 0).to_string())],
        DemoMode::Cast(CastDemo::CucDa) => vec![ShowRequest::Scene(cast_scene(CharacterId::CucDa, 0).to_string())],
        DemoMode::Cast(CastDemo::MayMe) => vec![ShowRequest::Scene("anniversary_7".to_string())],
        DemoMode::Cast(CastDemo::ConTro) => vec![ShowRequest::Ambient(AmbientKind::Activity(ActivityKind::HighFiveOffer))],
        DemoMode::Hide => vec![ShowRequest::Ambient(AmbientKind::HideSeek)],
        DemoMode::Game(game) => vec![ShowRequest::Minigame(game)],
        DemoMode::Event(kind) => vec![ShowRequest::Ambient(AmbientKind::Event(kind))],
        DemoMode::Egg(egg) => vec![ShowRequest::Egg(egg)],
        _ => vec![ShowRequest::Demo(mode)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: Date = Date { year: 2026, month: 12, day: 14 };

    /// Facts for the 0.2.0 cast only: noon, no newer character has visited and no chapter is told.
    fn cast_facts(level: u8, today: Date, tra_sua_last: Option<Date>, cuc_da_last: Option<Date>) -> CastFacts {
        CastFacts { level, today, time: TimeOfDay::hm(12, 0), side_characters: true, tra_sua_last, cuc_da_last, side_last: [None; 4], side_visits: [0; 4], chapters_told: 0 }
    }

    fn facts() -> ReminderFacts {
        ReminderFacts {
            info: RemindInfo { nag: 0, welcome_back: false, last_of_shift: false },
            level: 1,
            today: TODAY,
            trip_day: false,
            chapter_due: None,
            anniversary_due: None,
            level_celebrated: 0,
            absent_workdays: 0,
            after_weekend: false,
            opener_shown: false,
            ignored_last_time: false,
            morning_asked: true,
            cast: cast_facts(1, TODAY, None, None),
            visits_today: 0,
            neighbor_online: false,
            quiz_done: 0,
            quiz_available: true,
            recalls: Vec::new(),
            team: None,
        }
    }

    fn opening(f: &ReminderFacts) -> Opening {
        Director::with_seed(7).plan_reminder(f).opening
    }

    #[test]
    fn chain_priority_first_match_wins() {
        let mut f = facts();
        f.trip_day = true;
        f.chapter_due = Some(3);
        assert_eq!(opening(&f), Opening::Postcard);
        f.trip_day = false;
        assert_eq!(opening(&f), Opening::Chapter(3));
        f.chapter_due = None;
        f.anniversary_due = Some(7);
        assert_eq!(opening(&f), Opening::Anniversary(7));
        f.anniversary_due = None;
        f.level = 3;
        f.cast.level = 3;
        f.level_celebrated = 2;
        assert_eq!(opening(&f), Opening::LevelUp(3));
        f.level_celebrated = 3;
        f.absent_workdays = ABSENT_WORKDAYS_MIN;
        f.after_weekend = true;
        assert_eq!(opening(&f), Opening::Opener(Ctx::AbsentDays));
        f.absent_workdays = 0;
        assert_eq!(opening(&f), Opening::Opener(Ctx::Monday));
        f.opener_shown = true;
        f.info.welcome_back = true;
        assert_eq!(opening(&f), Opening::Opener(Ctx::WelcomeBack));
        f.info.welcome_back = false;
        f.ignored_last_time = true;
        assert_eq!(opening(&f), Opening::Opener(Ctx::RecallIgnored));
        f.ignored_last_time = false;
        f.morning_asked = false;
        assert_eq!(opening(&f), Opening::MorningAsk);
    }

    #[test]
    fn level_gates_hold_at_level_one() {
        let mut f = facts();
        f.after_weekend = true;
        f.ignored_last_time = true;
        f.cast.side_characters = true;
        for seed in 0..200 {
            let plan = Director::with_seed(seed).plan_reminder(&f);
            assert_eq!(plan.opening, Opening::Regular, "no Monday line, recall_ignored, cast or quiz at level 1");
            assert!(!plan.joke_button);
        }
    }

    #[test]
    fn visit_needs_a_neighbor_and_respects_the_daily_cap() {
        let mut f = facts();
        f.neighbor_online = true;
        assert_eq!(opening(&f), Opening::Visit);
        f.visits_today = VISITS_PER_DAY;
        assert_eq!(opening(&f), Opening::Regular);
    }

    #[test]
    fn cast_rate_limits_and_summer_only_ice() {
        let first_cast = |c: &CastFacts| cast_eligible(c).into_iter().filter(|who| matches!(who, CharacterId::TraSua | CharacterId::CucDa)).collect::<Vec<_>>();
        let mut c = cast_facts(2, TODAY, Some(TODAY.add_days(-3)), None);
        assert!(first_cast(&c).is_empty(), "Trà Sữa came 3 days ago and December has no Cục Đá");
        c.tra_sua_last = Some(TODAY.add_days(-TRA_SUA_MIN_DAYS_APART));
        assert_eq!(first_cast(&c), vec![CharacterId::TraSua]);
        c.today = Date { year: 2026, month: 7, day: 1 };
        c.tra_sua_last = None;
        assert_eq!(first_cast(&c), vec![CharacterId::TraSua, CharacterId::CucDa]);
        c.cuc_da_last = Some(c.today.add_days(-2));
        assert_eq!(first_cast(&c), vec![CharacterId::TraSua]);
        c.side_characters = false;
        assert!(cast_eligible(&c).is_empty());
    }

    #[test]
    fn the_newer_cast_follows_its_rules_and_alternates_its_two_scenes() {
        let mut c = cast_facts(2, Date { year: 2026, month: 7, day: 1 }, Some(Date { year: 2026, month: 6, day: 30 }), Some(Date { year: 2026, month: 6, day: 30 }));
        c.time = TimeOfDay::hm(11, 0);
        assert_eq!(cast_eligible(&c), vec![CharacterId::OngMatTroi, CharacterId::MeoMuop, CharacterId::HatMua]);
        let cat = side_index(CharacterId::MeoMuop).expect("new cast");
        c.side_last[cat] = Some(c.today.add_days(-2));
        assert!(!cast_eligible(&c).contains(&CharacterId::MeoMuop), "the cat came two days ago");
        assert_eq!(cast_scene(CharacterId::MeoMuop, 0), "cat_visit_1");
        assert_eq!(cast_scene(CharacterId::MeoMuop, 1), "cat_visit_2");
        assert_eq!(cast_scene(CharacterId::MeoMuop, 2), "cat_visit_1");
        assert_eq!(cast_scene(CharacterId::CucDa, 0), "cuc_da_visit");
    }

    #[test]
    fn no_cast_visit_or_ambient_moment_ever_brings_may_me() {
        for level in 1..=4 {
            for month in 1..=12 {
                let cast = cast_facts(level, Date { year: 2026, month, day: 1 }, None, None);
                assert!(!cast_eligible(&cast).contains(&CharacterId::MayMe), "level {level}, month {month}");
                let facts = AmbientFacts { cast, hide_done_today: false, garden_enabled: true, has_taskbar: true, last_event: None, invites_enabled: false, invites_today: 0 };
                for seed in 0..40 {
                    let request = Director::with_seed(seed).ambient(&facts);
                    assert!(matches!(request, ShowRequest::Ambient(_) | ShowRequest::Scene(_)), "{request:?}");
                    if let ShowRequest::Scene(id) = request {
                        assert!(!id.starts_with("anniversary"), "{id}");
                    }
                }
            }
        }
    }

    #[test]
    fn same_seed_same_plan() {
        let mut f = facts();
        f.level = 4;
        f.level_celebrated = 4;
        f.cast.level = 4;
        f.recalls = vec![Ctx::RecallTotal, Ctx::RecallMet];
        f.team = Some(Ctx::Team);
        for seed in 0..50 {
            assert_eq!(Director::with_seed(seed).plan_reminder(&f), Director::with_seed(seed).plan_reminder(&f));
        }
    }

    #[test]
    fn recall_gate_keeps_zero_counts_off_screen() {
        let cfg = ScheduleConfig::default();
        let memory = Memory::fresh();
        assert!(recalls(&memory, &cfg, TODAY, 4).is_empty());
    }

    #[test]
    fn demo_story_lists_every_chapter_as_replays() {
        let reqs = demo_requests(DemoMode::Story, &[0, 1, 2]);
        assert_eq!(reqs, vec![
            ShowRequest::Story { chapter: 0, replay: true },
            ShowRequest::Story { chapter: 1, replay: true },
            ShowRequest::Story { chapter: 2, replay: true }
        ]);
    }

    #[test]
    fn demo_modes_with_their_own_show_stay_demo_requests() {
        use crate::character::expression::Expression;
        use crate::emotion::Mood;
        use crate::entrance::EntranceId;
        for mode in [DemoMode::Garden, DemoMode::Lan, DemoMode::Level(3), DemoMode::Mood(Mood::Sulky), DemoMode::Expression(Expression::Dizzy), DemoMode::Entrance(EntranceId::Doze)] {
            assert_eq!(demo_requests(mode, &[0]), vec![ShowRequest::Demo(mode)], "{mode:?}");
        }
    }
}
