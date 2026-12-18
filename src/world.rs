//! The whole pure state of Giọt's world and its event handlers: the shell passes snapshots in and executes the returned `Effect`s; call order per architecture.md § Call protocols.

use crate::achievement::Achievement;
use crate::ambient::{self, AmbientGate, AmbientPlan};
use crate::easter::{self, CalendarFacts, EasterEgg};
use crate::events::EventKind;
use crate::minigame::GameId;
use crate::character::accessory::{AccessoryKind, Slot};
use crate::character::expression::Expression;
use crate::character::giot::GiotCharacter;
use crate::character::{Character, CharacterId};
use crate::config::Config;
use crate::demo::{DemoMode, DEMO_GAP_S};
use crate::dialogue::{expand, split_bubbles, time_slot, AppCategory, Ctx, Dialogue, Query, Speaker, Vars};
use crate::director::{self, AmbientFacts, CardKind, CastFacts, Director, ReminderFacts, ReminderPlan, ShowRequest};
use crate::economy::{self, EarnSource};
use crate::emotion::{self, ApplyOutcome, EmotionEvent, Mood};
use crate::entrance::EntranceId;
use crate::event::{MenuCmd, TrayEvent};
use crate::geom::PointF;
use crate::frame::{self, Effect, FrameInput, FrameOutput, FrameRequest, LanInbox, LayerId, MonitorInfo, SoundId};
use crate::diary::DiaryTemplates;
use crate::lan::{self, LanStats, Neighbors, Packet, SelfId};
use crate::machine::MachineWatch;
use crate::panel::Catalogs;
use crate::pomodoro::Pomodoro;
use crate::update::{UpdateStatus, Version};
use crate::memory::Memory;
use crate::quiz::Quiz;
use crate::relationship::{self, AffectionSource};
use crate::render::text::Fonts;
use crate::scene::Scenes;
use crate::scheduler::{self, is_work_day, work_phase, Decision, RemindInfo, TickInput, TimerPlan, WorkPhase};
use crate::seasonal;
use crate::show::{Companion, Show};
use crate::story::{Story, StoryInput};
use crate::performance::TrickKind;
use crate::quests::QuestMetric;
use crate::time::{Date, LocalDateTime, TimeOfDay};
use crate::tray::{self, CollectionView, MenuState, TrayView};
use crate::tuning::{AMBIENT_REMIND_GAP_MIN, BUBBLE_MAX_CHARS, LAN_SEND_INTERVAL_S, MAY_ME_FIRST_CHAPTER, TEAM_NUDGE_WINDOW_S};
use std::cell::Cell;
use std::collections::VecDeque;
use tiny_skia::PixmapMut;

mod coworker;
mod panel;
mod progress;

/// The companion polls this slowly while an app is fullscreen, just to notice when it ends.
const FULLSCREEN_POLL_FPS: u32 = 2;
/// Share of ambient slots that tell a fun fact while today's facts budget lasts.
const FACT_AMBIENT_CHANCE: f32 = 0.3;
/// A tray click this soon after the panel lost the foreground closed it (the press itself took the foreground); it does not reopen it.
const TRAY_CLOSE_CLICK_MS: u64 = 800;

/// What a counted drink changed, for the show that follows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DrinkResult {
    pub goal_reached: bool,
    /// It ended a sulk: the `make_up` scene plays in this appearance.
    pub made_up: bool,
    pub harvest_ready: bool,
    /// Garden growth before this cup's watering (`None` with the garden off), so the pot can ease to the new value.
    pub watered_from: Option<u32>,
    /// The shift's last appearance (`is_last_of_shift` and no goodbye yet today).
    pub goodbye: bool,
}

/// Values a line needs besides memory: the first frame's app category, a LAN neighbor.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LineExtra {
    pub app: Option<AppCategory>,
    pub nick: Option<String>,
    /// The visiting neighbor's (cups, goal).
    pub visitor: Option<(u32, u32)>,
    /// The minigame whose line is asked for (`Query::game`).
    pub game: Option<crate::minigame::GameId>,
    /// The random event whose line is asked for (`Query::event`).
    pub event: Option<crate::events::EventKind>,
    /// The score and the stored best of the game whose win, lose or best line is asked for.
    pub game_score: Option<u32>,
    pub game_best: Option<u32>,
    /// The performance and the machine remark whose line is asked for.
    pub trick: Option<crate::performance::TrickKind>,
    pub machine: Option<crate::machine::MachineEvent>,
    /// `{ly}` and `{muc_tieu}` for the 0.2.0 ctxs (`Ctx::vars`).
    pub number: Option<u32>,
    pub number2: Option<u32>,
}

/// A line Giọt owes the player the next time she is on stage (a finished quest, a new sticker, a purchase); `Show` says it, a show that ends first drops it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Remark {
    pub ctx: Ctx,
    pub extra: LineExtra,
    /// What it is about (a skin, a fertilizer, a sticker pack, a seed ...): picks the show's animation (`show::remark`).
    pub item: Option<crate::economy::ItemRef>,
    /// A literal line instead of one drawn for `ctx` (a seed chosen, a new pot: no ctx of their own).
    pub say: Option<String>,
}

/// A Pomodoro round just ended: the break prompt waits for the stage to be free.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PomoBreak {
    pub long_break: bool,
    pub rounds_today: u32,
}

/// Domain state shared by the world handlers and the running show; every memory writer is called from here.
pub(crate) struct Core {
    pub cfg: Config,
    pub memory: Memory,
    pub dialogue: Dialogue,
    pub scenes: Scenes,
    pub story: Story,
    pub quiz: Quiz,
    pub rng: fastrand::Rng,
    pub director: Director,
    pub neighbors: Neighbors,
    pub demo: Option<DemoMode>,
    pub giot: Box<dyn Character>,
    pub effects: Vec<Effect>,
    pub last_entrance: Option<EntranceId>,
    pub ambient_plan: AmbientPlan,
    /// Eggs found during a show; the first one plays as its own show once the stage is free.
    pub egg_queue: VecDeque<EasterEgg>,
    /// The kind of the last random event, so two in a row differ.
    pub last_event: Option<EventKind>,
    /// Quests, stickers, shop, house, diary templates: parsed once, read by the panel, the cards and the unlock rules.
    pub catalogs: Catalogs,
    pub diary_templates: DiaryTemplates,
    pub remarks: VecDeque<Remark>,
    pub machine_watch: MachineWatch,
    /// The machine snapshot of the last Tick (what a remark's number comes from).
    pub machine_state: crate::machine::MachineState,
    pub pomodoro: Option<Pomodoro>,
    pub pomo_break: Option<PomoBreak>,
    pub update: UpdateStatus,
    /// The version Giọt already announced this run.
    pub update_announced: Option<Version>,
    /// The morning's quests were just drawn and Giọt has not said so yet.
    pub quest_new_pending: bool,
    /// Minigames played today, for the "different games" quests (RAM only).
    pub games_today: Vec<GameId>,
    games_date: Option<Date>,
    /// Counters of the socket that just closed, for the shell's close log line.
    pub lan_closed: Option<LanStats>,
    /// When the last performance started, for `PERFORM_MIN_GAP_MIN`.
    pub last_perform: Option<LocalDateTime>,
    day: Option<Date>,
    last_drift: LocalDateTime,
    lan_open: Option<u16>,
    last_send_ms: Option<u64>,
    /// Coworker play in RAM: the flood gate, tease cooldowns, the visit timer and the shows waiting for the stage.
    pub cowork: coworker::CoworkRun,
}

impl Core {
    pub fn level(&self) -> u8 {
        match self.demo {
            Some(DemoMode::Level(n)) => n.clamp(1, relationship::MAX_LEVEL),
            _ => relationship::level_for(self.memory.profile.affection),
        }
    }

    /// "Bộ sưu tập": secrets found of the catalog and every achievement as a row (title once earned, `???` and the hint before).
    pub fn collection_view(&self) -> CollectionView {
        let found = &self.memory.collection;
        CollectionView {
            eggs_found: found.eggs.len(),
            eggs_total: EasterEgg::ALL.len(),
            achievements: Achievement::ALL
                .into_iter()
                .map(|a| {
                    let earned = found.achievements.contains(&a);
                    (if earned { a.title_vi().to_owned() } else { format!("???: {}", a.hint_vi()) }, earned)
                })
                .collect(),
        }
    }

    /// A sound effect, only with `[behavior] sound` and never in a demo.
    pub fn sound(&mut self, id: SoundId) {
        if self.cfg.behavior.sound && self.demo.is_none() {
            self.effects.push(Effect::PlaySound(id));
        }
    }

    pub fn queue_egg(&mut self, egg: EasterEgg) {
        if !self.egg_queue.contains(&egg) {
            self.egg_queue.push_back(egg);
        }
    }

    pub fn is_trip_day(&self, today: Date) -> bool {
        self.story.is_trip_day(&self.memory.story, today)
    }

    /// Whether the chapter that introduces Mây Mẹ has been told; before it she never appears in normal play.
    pub fn may_me_introduced(&self) -> bool {
        self.memory.story.told.contains(&MAY_ME_FIRST_CHAPTER)
    }

    /// § Day step: roll the day, droop the plant on a new work day, re-plan ambient moments, refresh the story queue.
    pub fn day_step(&mut self, now: LocalDateTime) {
        let today = now.date;
        let before = (self.memory.cups.date, self.memory.today.date);
        self.memory.roll_day(today, &self.cfg.schedule);
        let rolled = before != (self.memory.cups.date, self.memory.today.date);
        if self.day != Some(today) {
            self.day = Some(today);
            if is_work_day(&self.cfg.schedule, today) {
                let previous = self.memory.previous_workday(today, &self.cfg.schedule);
                self.memory.garden.new_day(today, previous);
            }
            self.plan_ambient(now);
        }
        if self.demo.is_none() {
            crate::diary::roll_week(&mut self.memory, today);
            self.morning_draw(today);
            if self.games_date != Some(today) {
                self.games_date = Some(today);
                self.games_today.clear();
            }
        }
        self.refresh_story(today);
        if rolled {
            self.save();
        }
    }

    fn plan_ambient(&mut self, now: LocalDateTime) {
        self.ambient_plan = ambient::plan_day(&self.cfg.schedule, self.cfg.behavior.ambient_per_day as u8, now.date, &mut self.rng);
        self.ambient_plan.slots.retain(|slot| *slot >= now);
    }

    pub fn refresh_story(&mut self, today: Date) {
        let input = self.story_input(today);
        self.story.refresh(&mut self.memory.story, input);
    }

    fn story_input(&self, today: Date) -> StoryInput {
        StoryInput {
            total_cups: self.memory.cups.total,
            level: self.level(),
            today,
            is_workday: is_work_day(&self.cfg.schedule, today),
            facts: crate::unlock::UnlockFacts::from_memory(&self.memory, &self.cfg.schedule, today),
        }
    }

    /// Joy drift with the minutes since the previous drift; a clock set back drifts nothing.
    fn drift(&mut self, now: LocalDateTime) {
        let minutes = self.last_drift.seconds_until(now).max(0) as f32 / 60.0;
        self.memory.emotion.drift(minutes);
        self.last_drift = now;
    }

    pub fn cups_today(&self, today: Date) -> u32 {
        if self.memory.cups.date == Some(today) {
            self.memory.cups.today
        } else {
            0
        }
    }

    pub fn goal(&self) -> u32 {
        if self.memory.cups.goal > 0 {
            self.memory.cups.goal
        } else {
            self.cfg.schedule.daily_goal_cups
        }
    }

    pub fn plumpness(&self, now: LocalDateTime) -> f32 {
        let expected = if is_work_day(&self.cfg.schedule, now.date) { emotion::expected_progress(&self.cfg.schedule, now.time) } else { 0.0 };
        emotion::plumpness(self.cups_today(now.date), self.goal(), expected)
    }

    pub fn mood(&self, now: LocalDateTime) -> Mood {
        if let Some(DemoMode::Mood(m)) = self.demo {
            return m;
        }
        let energy = emotion::energy(now, self.memory.emotion.boost_until);
        emotion::mood(&self.memory.emotion, self.plumpness(now), energy, now)
    }

    /// Giọt's emotion-resolved face (directives and scene steps override it).
    pub fn expression(&self, now: LocalDateTime, mono_ms: u64) -> Expression {
        if let Some(DemoMode::Expression(e)) = self.demo {
            return e;
        }
        emotion::expression(&self.memory.emotion, self.mood(now), mono_ms, self.level())
    }

    /// What Giọt wears: the wardrobe's own choice, or the season's pick while it is automatic.
    pub fn worn(&self, today: Date) -> Vec<AccessoryKind> {
        let seasonal = seasonal::worn(&self.memory.accessories, seasonal::flags(today), self.memory.today.crown && self.memory.today.date == Some(today));
        self.memory.wardrobe.resolve(seasonal)
    }

    fn query(&self, speaker: Speaker, ctx: Ctx, now: LocalDateTime, extra: &LineExtra) -> Query {
        Query {
            speaker,
            ctx,
            // A ctx shown below its own level or chapter (demo, forced trip-day lines) speaks in that level's and chapter's register.
            level: self.level().max(ctx.min_level()),
            mood: self.mood(now),
            time: time_slot(&self.cfg.schedule, now.time),
            weekday: now.date.weekday(),
            season: seasonal::flags(now.date),
            feeling: self.memory.today.feeling,
            app: extra.app,
            plant: Some(self.memory.garden.plant),
            game: extra.game,
            event: extra.event,
            trick: extra.trick,
            machine: extra.machine,
            chapter_told: self.memory.story.told.last().copied().max(ctx.min_chapter()),
        }
    }

    /// A line for `(speaker, ctx)`, expanded and split into bubbles (empty when none fits); `scratch` picks from a copy of today's used lines so nothing is marked.
    pub fn line(&mut self, speaker: Speaker, ctx: Ctx, now: LocalDateTime, extra: &LineExtra, scratch: bool) -> Vec<String> {
        let q = self.query(speaker, ctx, now, extra);
        let today = now.date;
        let text = if scratch || self.demo.is_some() {
            let mut used = self.memory.dialogue.clone();
            self.dialogue.pick(&q, &mut used, today, &mut self.rng).map(|l| l.text.clone())
        } else {
            self.dialogue.pick(&q, &mut self.memory.dialogue, today, &mut self.rng).map(|l| l.text.clone())
        };
        let Some(text) = text else { return Vec::new() };
        let vars = self.vars(ctx, today, extra);
        split_bubbles(&expand(&text, &vars), BUBBLE_MAX_CHARS)
    }

    /// Literal scene text (`scene::literal_vars`): own cups and goal, days known, the visitor's nick.
    pub fn literal(&self, text: &str, today: Date, extra: &LineExtra) -> Vec<String> {
        let vars = Vars {
            ten: self.memory.profile.title.clone(),
            ly: Some(self.cups_today(today)),
            muc_tieu: Some(self.goal()),
            so_ngay: self.memory.days_known(today),
            nick: extra.nick.clone(),
        };
        split_bubbles(&expand(text, &vars), BUBBLE_MAX_CHARS)
    }

    /// Placeholder values per ctx (architecture.md § Data schemas, ctx table).
    fn vars(&self, ctx: Ctx, today: Date, extra: &LineExtra) -> Vars {
        let m = &self.memory;
        let mut v = Vars { ten: m.profile.title.clone(), nick: extra.nick.clone(), ..Vars::default() };
        let cups = self.cups_today(today);
        let hide = m.hide;
        match ctx {
            Ctx::Remind | Ctx::RemindNag | Ctx::Drank | Ctx::GoalReached | Ctx::EndOfDay | Ctx::Summon | Ctx::Ride | Ctx::GardenWater | Ctx::TeaChased | Ctx::Postcard => {
                v.ly = Some(cups);
                v.muc_tieu = Some(self.goal());
            }
            Ctx::Later => v.ly = Some(self.cfg.behavior.nag_retry_minutes),
            Ctx::AbsentDays => v.so_ngay = Some(m.today.absent_workdays),
            Ctx::RecallStreak => v.so_ngay = Some(m.current_streak(&self.cfg.schedule)),
            Ctx::RecallMet | Ctx::CloudThanks => v.so_ngay = m.days_known(today),
            Ctx::RecallAbsence => v.so_ngay = m.absences.last().map(|a| a.workdays),
            Ctx::HideFound | Ctx::HideTimeout | Ctx::RecallHide => {
                v.ly = Some(hide.user_wins);
                v.so_ngay = Some(hide.giot_wins);
            }
            Ctx::RecallBest => {
                v.ly = m.cups.best.map(|b| b.cups);
                v.so_ngay = m.cups.best.map(|b| u32::try_from(b.date.days_until(today).max(0)).unwrap_or(u32::MAX));
            }
            Ctx::RecallYesterday => {
                let previous = m.previous_workday(today, &self.cfg.schedule);
                v.ly = previous.map(|r| r.cups);
                v.muc_tieu = previous.map(|r| r.goal);
            }
            Ctx::GardenHarvest | Ctx::RecallFruits => v.ly = Some(m.garden.fruits_total()),
            Ctx::RecallTotal => v.ly = Some(u32::try_from(m.cups.total).unwrap_or(u32::MAX)),
            Ctx::Team => v.ly = Some(self.neighbors.room_total(cups)),
            Ctx::GameWin | Ctx::GameLose | Ctx::GameBest => {
                v.ly = extra.game_score;
                v.so_ngay = extra.game_best;
            }
            Ctx::EggFound => {
                v.ly = u32::try_from(m.collection.eggs.len()).ok();
                v.muc_tieu = u32::try_from(EasterEgg::ALL.len()).ok();
            }
            Ctx::Visit => {
                v.ly = extra.visitor.map(|(cups, _)| cups);
                v.muc_tieu = extra.visitor.map(|(_, goal)| goal);
            }
            _ => {
                v.ly = extra.number;
                v.muc_tieu = extra.number2;
            }
        }
        v
    }

    /// The drink path (§ Show/director/scene contract, rule 4), in protocol order.
    pub fn drink(&mut self, now: LocalDateTime, mono_ms: u64) -> DrinkResult {
        self.day_step(now);
        let today = now.date;
        let level = self.level();
        let in_shift = matches!(work_phase(&self.cfg.schedule, now), WorkPhase::Working | WorkPhase::Lunch);
        let goodbye = in_shift && scheduler::is_last_of_shift(&self.cfg.schedule, now) && !self.memory.today.end_of_day_done;
        let drank = self.memory.record_drink(now, self.cfg.schedule.daily_goal_cups);
        let applied = self.memory.emotion.apply(EmotionEvent::Drank, now, mono_ms, level);
        self.memory.scheduler.on_drink(&self.cfg.schedule, now, &mut self.rng);
        let watered_from = self.cfg.garden.enabled.then_some(self.memory.garden.growth);
        let water = self.cfg.garden.enabled.then(|| self.memory.garden.water());
        self.earn(EarnSource::Cup, today);
        self.quest_event(QuestMetric::Cups, 1, today);
        let (start, lunch_end) = (self.cfg.schedule.start, self.cfg.schedule.lunch_end);
        if now.time < TimeOfDay::hm(10, 0) && now.time >= start {
            self.quest_event(QuestMetric::CupsMorning, 1, today);
        } else if now.time >= lunch_end {
            self.quest_event(QuestMetric::CupsAfternoon, 1, today);
        }
        if drank.goal_reached_now {
            self.earn(EarnSource::GoalDay, today);
            self.quest_event(QuestMetric::GoalReached, 1, today);
        }
        if let Some(w) = &water {
            self.watered(w.giant_stage, today);
        }
        self.water_shared_tree();
        self.refresh_story(today);
        self.after_progress(today);
        self.save();
        self.effects.push(Effect::UpdateTray);
        DrinkResult { goal_reached: drank.goal_reached_now, made_up: applied.made_up, harvest_ready: water.is_some_and(|w| w.ready_to_harvest), watered_from, goodbye }
    }

    pub fn later(&mut self, now: LocalDateTime, mono_ms: u64) {
        let level = self.level();
        self.memory.emotion.apply(EmotionEvent::Later, now, mono_ms, level);
        self.memory.scheduler.on_later(&self.cfg.behavior, now);
        self.save();
        self.effects.push(Effect::UpdateTray);
    }

    /// `with_emotion` is false on the trip day (Giọt is not there to sulk).
    pub fn ignored(&mut self, now: LocalDateTime, mono_ms: u64, with_emotion: bool) {
        if with_emotion {
            let level = self.level();
            self.memory.emotion.apply(EmotionEvent::Ignored, now, mono_ms, level);
        }
        self.memory.scheduler.on_ignored(&self.cfg.schedule, &self.cfg.behavior, now, &mut self.rng);
        self.save();
        self.effects.push(Effect::UpdateTray);
    }

    pub fn feel(&mut self, ev: EmotionEvent, now: LocalDateTime, mono_ms: u64) -> ApplyOutcome {
        let level = self.level();
        self.memory.emotion.apply(ev, now, mono_ms, level)
    }

    pub fn pet(&mut self, today: Date) {
        if self.memory.record_pet() > 0 {
            self.refresh_story(today);
        }
    }

    pub fn hide_result(&mut self, user_won: bool, today: Date) {
        self.memory.record_hide(user_won);
        self.quest_event(QuestMetric::HideSeekPlayed, 1, today);
        self.refresh_story(today);
        self.save();
    }

    /// Completion of `story_<id>` (never on replay): marks it told, unlocks its accessories and items, pays its dew.
    pub fn chapter_told(&mut self, id: u8, today: Date) {
        let first = !self.memory.story.told.contains(&id);
        let chapter = self.story.chapter(id).cloned();
        for reward in self.story.mark_told(&mut self.memory.story, id, today) {
            self.memory.unlock_accessory(reward);
        }
        if let (true, Some(chapter)) = (first, chapter) {
            for item in &chapter.items {
                economy::grant(&mut self.memory, *item);
            }
            let amount = if chapter.dew > 0 { chapter.dew } else { economy::earn_amount(EarnSource::Chapter, self.level()) };
            self.memory.wallet.earn(today, amount);
        }
        self.refresh_story(today);
        self.after_progress(today);
        self.save();
        self.effects.push(Effect::UpdateTray);
    }

    pub fn anniversary_done(&mut self, days: u32, today: Date) {
        self.memory.celebrate_anniversary(days);
        self.memory.add_affection(relationship::award(AffectionSource::Anniversary(days), 0));
        self.refresh_story(today);
        self.save();
    }

    pub fn level_celebrated(&mut self, level: u8) {
        self.memory.celebrate_level(level);
        self.save();
    }

    pub fn save(&mut self) {
        if self.demo.is_none() {
            self.effects.push(Effect::SaveMemory);
        }
    }

    pub fn reminder_facts(&self, info: RemindInfo, now: LocalDateTime, mono_ms: u64) -> ReminderFacts {
        let today = now.date;
        let level = self.level();
        let m = &self.memory;
        let input = self.story_input(today);
        let first_met = m.profile.first_met.unwrap_or(today);
        let lan = self.cfg.lan_active() || self.demo == Some(DemoMode::Lan);
        let team = (lan && !self.neighbors.is_empty()).then(|| {
            let nudge = self.neighbors.recent_drinker(mono_ms, TEAM_NUDGE_WINDOW_S * 1000).is_some();
            if nudge {
                Ctx::TeamNudge
            } else {
                Ctx::Team
            }
        });
        ReminderFacts {
            info,
            level,
            today,
            trip_day: self.is_trip_day(today),
            chapter_due: self.story.next_to_tell(&m.story, input),
            anniversary_due: relationship::anniversary_due(first_met, today, &m.anniversaries),
            level_celebrated: m.profile.level_celebrated,
            absent_workdays: m.today.absent_workdays,
            after_weekend: m.today.after_weekend,
            opener_shown: m.today.opener_shown,
            ignored_last_time: m.emotion.ignored_last_time,
            morning_asked: m.today.morning_asked,
            cast: self.cast_facts(now),
            visits_today: m.today.visits,
            neighbor_online: lan && !self.neighbors.is_empty(),
            quiz_done: m.today.quiz_done,
            quiz_available: self.quiz.questions.iter().any(|q| q.level <= level),
            recalls: director::recalls(m, &self.cfg.schedule, today, level),
            team,
        }
    }

    pub fn plan_reminder(&mut self, info: RemindInfo, now: LocalDateTime, mono_ms: u64) -> ReminderPlan {
        let facts = self.reminder_facts(info, now, mono_ms);
        self.director.plan_reminder(&facts)
    }

    pub fn cast_facts(&self, now: LocalDateTime) -> CastFacts {
        let side = |who: CharacterId| self.memory.cast.side.iter().find(|s| s.who == who);
        let told = self.memory.story.told.iter().filter(|&&n| n < 32).fold(0u32, |bits, n| bits | (1 << n));
        CastFacts {
            level: self.level(),
            today: now.date,
            time: now.time,
            side_characters: self.cfg.character.side_characters,
            tra_sua_last: self.memory.cast.tra_sua_last,
            cuc_da_last: self.memory.cast.cuc_da_last,
            side_last: CharacterId::NEW_CAST.map(|who| side(who).map(|s| s.last)),
            side_visits: CharacterId::NEW_CAST.map(|who| side(who).map_or(0, |s| s.visits)),
            chapters_told: told,
        }
    }

    fn lan_packet(&self, now: LocalDateTime) -> Packet {
        let stage = self.memory.garden.stage();
        Packet {
            room: self.cfg.lan.room.clone(),
            nick: self.cfg.lan.nickname.clone(),
            level: self.level(),
            cups: self.cups_today(now.date),
            goal: self.goal(),
            mood: self.mood(now),
            accessory: self.worn(now.date).into_iter().find(|a| a.slot() == Slot::Head),
            plant: self.memory.garden.plant,
            stage,
        }
    }

    /// `LanOpen` when LAN is active and the shift is on; the world never touches the socket itself.
    fn lan_open_if_in_shift(&mut self, now: LocalDateTime) {
        if self.demo.is_some() || !self.cfg.lan_active() || !in_shift(&self.cfg, now) {
            return;
        }
        let port = self.cfg.lan.port;
        if self.lan_open != Some(port) {
            self.effects.push(Effect::LanOpen { port });
            self.lan_open = Some(port);
            self.last_send_ms = None;
        }
    }

    fn lan_close(&mut self) {
        if self.lan_open.take().is_some() {
            self.effects.push(Effect::LanClose);
            self.lan_closed = Some(self.neighbors.take_stats());
        }
        self.neighbors.clear();
    }

    fn lan_tick(&mut self, now: LocalDateTime, mono_ms: u64, inbox: &LanInbox) {
        if self.demo == Some(DemoMode::Lan) {
            self.neighbors = lan::demo_neighbors(mono_ms);
            return;
        }
        if self.demo.is_some() || !self.cfg.lan_active() {
            return;
        }
        if !in_shift(&self.cfg, now) {
            self.lan_close();
            return;
        }
        self.lan_open_if_in_shift(now);
        self.lan_receive(mono_ms, inbox);
        self.neighbors.expire(mono_ms);
        let send = self.last_send_ms.is_none_or(|t| mono_ms.saturating_sub(t) >= LAN_SEND_INTERVAL_S * 1000);
        if send {
            self.effects.push(Effect::LanSend(lan::encode(&self.lan_packet(now))));
            self.last_send_ms = Some(mono_ms);
        }
        self.coworker_tick(now, mono_ms, send);
    }

    /// Every datagram of `inbox`: status packets first, then the social ones. Runs on each Tick and on each
    /// `World::on_lan` poll between them, so a tease shows within seconds, not at the next Tick.
    fn lan_receive(&mut self, mono_ms: u64, inbox: &LanInbox) {
        if inbox.datagrams.is_empty() || self.lan_open.is_none() {
            return;
        }
        let me = SelfId { nick: self.cfg.lan.nickname.clone(), ips: inbox.own_ips.clone(), nets: inbox.nets.clone() };
        for (src, bytes) in inbox.datagrams.iter().filter(|(_, b)| !b.starts_with(crate::coworker::SOCIAL_PREFIX)) {
            // A rejected datagram is dropped silently, never logged per packet (§ LAN packet).
            let _ = self.neighbors.accept(*src, bytes, &self.cfg.lan.room, &me, mono_ms);
        }
        self.coworker_receive(mono_ms, inbox);
    }

    /// Drains the effects of one handler, keeping the first of each repeated bookkeeping effect.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        let mut out: Vec<Effect> = Vec::with_capacity(self.effects.len());
        for e in self.effects.drain(..) {
            let bookkeeping = matches!(e, Effect::SaveMemory | Effect::UpdateTray | Effect::Reschedule | Effect::TrimMemory);
            if !(bookkeeping && out.contains(&e)) {
                out.push(e);
            }
        }
        out
    }
}

/// Row of `settings::FIELDS` for a config key.
fn setting_index(section: &str, key: &str) -> Option<usize> {
    crate::settings::FIELDS.iter().position(|f| f.section == section && f.key == key)
}

/// Layers that stand in the world and take the time-of-day grade (docs/arch/architecture.md § Art kit, light and grade); bubbles, cards and the notebook keep their colors.
pub(crate) fn takes_daylight(layer: LayerId) -> bool {
    matches!(layer, LayerId::Giot | LayerId::Cast | LayerId::Visitor | LayerId::Garden | LayerId::House | LayerId::Prop | LayerId::Companion)
}

fn in_shift(cfg: &Config, now: LocalDateTime) -> bool {
    matches!(work_phase(&cfg.schedule, now), WorkPhase::Working | WorkPhase::Lunch)
}

pub struct World {
    core: Core,
    show: Option<Show>,
    pending: Option<ShowRequest>,
    demo_queue: VecDeque<ShowRequest>,
    demo_wait_until: Option<u64>,
    autostart: Cell<bool>,
    /// The room rows of the last tray menu built, so a `MenuCmd::Coworker` index finds its nickname.
    menu_room: std::cell::RefCell<Vec<String>>,
    last_plan: Option<TimerPlan>,
    last_tray: Option<TrayView>,
    /// The small walking Giọt of pet mode and the focused Giọt of the Pomodoro.
    companion: Companion,
    /// The corner panel while the user has it open.
    panel: Option<panel::PanelRun>,
    /// When the panel last lost the foreground (and so closed): a click on the tray icon takes the foreground from it first,
    /// and that click must not open it again right away.
    panel_blurred_ms: Option<u64>,
    /// The last Tick's snapshot: coworker shows started between Ticks (a LAN poll, a show just ended) follow its rules.
    last_tick: Option<TickInput>,
    /// The last frame's clock and monitor, for the panel and the companion between frames.
    last_now: LocalDateTime,
    last_mono_ms: u64,
    last_monitor: Option<MonitorInfo>,
    /// An app is fullscreen or presenting (`FrameInput::fullscreen` of the last frame).
    fullscreen: bool,
}

impl World {
    pub fn new(config: Config, memory: Memory, demo: Option<DemoMode>, now: LocalDateTime, mono_ms: u64) -> World {
        World::with_seed(config, memory, demo, now, mono_ms, fastrand::u64(..))
    }

    /// `new` with every random choice (scheduler jitter, lines, entrances, chances) derived from `seed`.
    pub fn with_seed(config: Config, mut memory: Memory, demo: Option<DemoMode>, now: LocalDateTime, mono_ms: u64, seed: u64) -> World {
        let mut dialogue = Dialogue::embedded().unwrap_or_default();
        dialogue.add_custom(&config.lines.custom);
        if !config.character.user_title.trim().is_empty() {
            memory.set_title(&config.character.user_title);
        }
        let skin = memory.inventory.skin;
        let story = Story::embedded().unwrap_or_default();
        let chapters: Vec<u8> = story.chapters.iter().map(|c| c.id).collect();
        let core = Core {
            cfg: config,
            memory,
            dialogue,
            scenes: Scenes::embedded().unwrap_or_default(),
            story,
            quiz: Quiz::embedded().unwrap_or_default(),
            rng: fastrand::Rng::with_seed(seed),
            director: Director::with_seed(seed ^ 0x9E37_79B9_7F4A_7C15),
            neighbors: if demo == Some(DemoMode::Lan) { lan::demo_neighbors(mono_ms) } else { Neighbors::default() },
            demo,
            giot: Box::new(GiotCharacter::with_skin(skin)),
            effects: Vec::new(),
            last_entrance: None,
            ambient_plan: AmbientPlan::default(),
            egg_queue: VecDeque::new(),
            last_event: None,
            catalogs: Catalogs {
                house: crate::house::Catalog::embedded().unwrap_or_default(),
                shop: crate::shop::Shop::embedded().unwrap_or_default(),
                stickers: crate::stickers::Stickers::embedded().unwrap_or_default(),
                quests: crate::quests::QuestBook::embedded().unwrap_or_default(),
            },
            diary_templates: DiaryTemplates::embedded().unwrap_or_default(),
            remarks: VecDeque::new(),
            machine_watch: MachineWatch::default(),
            machine_state: Default::default(),
            pomodoro: None,
            pomo_break: None,
            update: UpdateStatus::default(),
            update_announced: None,
            quest_new_pending: false,
            games_today: Vec::new(),
            games_date: None,
            lan_closed: None,
            last_perform: None,
            day: None,
            last_drift: now,
            lan_open: None,
            last_send_ms: None,
            cowork: coworker::CoworkRun::default(),
        };
        let mut core = core;
        if core.memory.house.seed == 0 {
            core.memory.house.seed = core.rng.u32(1..);
        }
        let demo_queue = demo.map(|mode| demo_queue(mode, &chapters)).unwrap_or_default();
        World {
            core,
            show: None,
            pending: None,
            demo_queue,
            demo_wait_until: None,
            autostart: Cell::new(false),
            menu_room: std::cell::RefCell::new(Vec::new()),
            last_plan: None,
            last_tray: None,
            companion: Companion::new(seed ^ 0x51F1_5EED),
            panel: None,
            panel_blurred_ms: None,
            last_tick: None,
            last_now: now,
            last_mono_ms: mono_ms,
            last_monitor: None,
            fullscreen: false,
        }
    }

    /// Giọt's art from `character::load` (the shell reads the skin files at startup and on config reload).
    pub fn set_character(&mut self, giot: Box<dyn Character>) {
        self.core.giot = giot;
    }

    /// Giọt's art for the configured skin: a PNG folder from `skins_dir`, else the code-drawn body in the shop skin she wears.
    pub fn load_character(&self, skins_dir: Option<&std::path::Path>) -> Box<dyn Character> {
        let configured = self.core.cfg.character.skin.trim();
        if configured.is_empty() || configured.eq_ignore_ascii_case(crate::character::CODE_DRAWN_SKIN) {
            return self.code_drawn_character();
        }
        crate::character::load(configured, skins_dir)
    }

    /// The code-drawn Giọt in her shop skin (what a full release puts back so PNG frames are freed).
    pub fn code_drawn_character(&self) -> Box<dyn Character> {
        Box::new(GiotCharacter::with_skin(self.core.memory.inventory.skin))
    }

    /// Counters of the LAN socket that just closed, for the shell's close log line (`Some` once per close).
    pub fn take_lan_closed(&mut self) -> Option<LanStats> {
        self.core.lan_closed.take()
    }

    /// Neighbors known and the verdict counters, for the diagnostics view.
    pub fn lan_snapshot(&self) -> (usize, LanStats) {
        (self.core.neighbors.len(), self.core.neighbors.stats().clone())
    }

    /// One TICK: day step, joy drift, LAN in/out, scheduler decision, Pomodoro clock, machine remarks, the diary and ambient slots (a due show resolves on its first frame).
    pub fn on_tick(&mut self, input: &TickInput, mono_ms: u64, lan: &LanInbox) -> Vec<Effect> {
        let now = input.now;
        self.last_now = now;
        self.last_mono_ms = mono_ms;
        self.last_tick = Some(*input);
        self.core.day_step(now);
        self.core.drift(now);
        self.core.lan_tick(now, mono_ms, lan);
        if self.core.demo.is_none() && self.game_must_stop(input) {
            if let Some(show) = self.show.as_mut() {
                show.quit_game(&mut self.core);
            }
        }
        if self.core.demo.is_none() {
            let before = self.core.memory.scheduler.clone();
            self.pomodoro_step(input.now, mono_ms, Some(input));
            self.pomo_break_ready();
            let machine = self.core.observe_machine(input);
            let c = &mut self.core;
            let decision = c.memory.scheduler.tick(&c.cfg.schedule, &c.cfg.behavior, input, &mut c.rng);
            let trip = c.is_trip_day(now.date);
            let focusing = c.focusing();
            let idle = self.show.is_none() && self.pending.is_none();
            match decision {
                Decision::Remind(info) if idle && !focusing => self.pending = Some(ShowRequest::Reminder(info)),
                Decision::SittingAlert if idle && !trip && !focusing => self.pending = Some(ShowRequest::SittingAlert),
                _ => {}
            }
            if self.show.is_none() && self.pending.is_none() && !trip && !focusing {
                let quiet = self.quiet(input);
                match machine {
                    Some(event) if quiet => self.pending = Some(self.core.start_machine(event, input.now)),
                    _ if self.diary_due(input, quiet) => {}
                    _ => self.ambient_tick(input),
                }
            }
            if !trip && !focusing {
                self.egg_tick(input);
            }
            self.core.visit_tick(mono_ms);
            self.social_ready(Some(input));
            self.core.after_progress(now.date);
            if self.show.is_none() {
                self.core.remarks.clear();
            }
            if self.core.memory.scheduler != before {
                self.core.save();
            }
        }
        self.update_tick(input);
        self.sync(now);
        self.core.take_effects()
    }

    /// Nothing near a reminder and the ambient do-not-disturb rules hold.
    fn quiet(&self, input: &TickInput) -> bool {
        let c = &self.core;
        let sched = &c.memory.scheduler;
        let near_reminder = [sched.last_remind, sched.next_remind].into_iter().flatten().any(|at| input.now.seconds_until(at).abs() < AMBIENT_REMIND_GAP_MIN * 60);
        sched.can_interrupt(&c.cfg.schedule, &c.cfg.behavior, input) && !near_reminder
    }

    /// The Friday diary card (or the first appearance after it) when it is due and the moment is quiet.
    fn diary_due(&mut self, input: &TickInput, quiet: bool) -> bool {
        let c = &self.core;
        if !quiet || !c.cfg.progress.diary {
            return false;
        }
        let Some(week) = crate::diary::due_week(&c.memory, &c.cfg.schedule, input.now) else { return false };
        self.pending = Some(ShowRequest::Card(CardKind::Diary(week)));
        true
    }

    /// Advances the Pomodoro clock: a lock, a fullscreen app or the end of the shift drops the session; a finished round is paid and queues the break prompt.
    fn pomodoro_step(&mut self, now: LocalDateTime, mono_ms: u64, tick: Option<&TickInput>) {
        let c = &mut self.core;
        if c.pomodoro.is_none() {
            return;
        }
        if tick.is_some_and(|t| t.locked || t.busy) || !in_shift(&c.cfg, now) {
            c.pomodoro = None;
            return;
        }
        let events = c.pomodoro.as_mut().map(|p| p.update(mono_ms)).unwrap_or_default();
        for event in events {
            match event {
                crate::pomodoro::PomoEvent::FocusEnded { long_break, .. } => {
                    c.memory.pomodoro.record_round(now.date, c.cfg.pomodoro.focus_minutes);
                    c.bump(crate::achievement::Counter::Pomodoros, 1, now.date);
                    c.earn(EarnSource::Pomodoro, now.date);
                    c.after_progress(now.date);
                    c.pomo_break = Some(PomoBreak { long_break, rounds_today: c.memory.pomodoro.rounds_today });
                    c.save();
                }
                crate::pomodoro::PomoEvent::BreakEnded => {
                    c.effects.push(Effect::Balloon { title: "Giọt".to_string(), text: "Hết giờ nghỉ rồi, mình vào vòng tiếp theo nha? Bấm \"Vòng tiếp theo\" trong mục Tập trung.".to_string() });
                }
                crate::pomodoro::PomoEvent::FocusStarted { .. } | crate::pomodoro::PomoEvent::Stopped { .. } => {}
            }
        }
    }

    /// The break prompt starts as soon as the stage is free.
    fn pomo_break_ready(&mut self) {
        if self.show.is_none() && self.pending.is_none() {
            if let Some(b) = self.core.pomo_break.take() {
                self.pending = Some(ShowRequest::PomodoroBreak { long_break: b.long_break });
            }
        }
    }

    /// The weekly auto check (`[update] auto_check`) and nothing else: the only network use besides LAN.
    fn update_tick(&mut self, input: &TickInput) {
        let c = &mut self.core;
        let busy = matches!(c.update, UpdateStatus::Checking | UpdateStatus::Downloading { .. });
        if c.demo.is_some() || busy || !crate::update::auto_check_due(c.cfg.update.auto_check, in_shift(&c.cfg, input.now), c.memory.update.last_check, input.now.date) {
            return;
        }
        c.memory.update.last_check = Some(input.now.date);
        c.update = UpdateStatus::Checking;
        c.effects.push(Effect::UpdateCheck);
        c.save();
    }

    /// The update thread left a step: the panel shows the new status; the first newer version found is announced once.
    pub fn on_update_step(&mut self, status: UpdateStatus, now: LocalDateTime) -> Vec<Effect> {
        let c = &mut self.core;
        let announce = match &status {
            UpdateStatus::Available { version } | UpdateStatus::ReadyToInstall { version } => c.update_announced != Some(*version),
            _ => false,
        };
        if let UpdateStatus::Available { version } | UpdateStatus::ReadyToInstall { version } = &status {
            c.update_announced = Some(*version);
        }
        if !matches!(status, UpdateStatus::Failed(_)) || matches!(c.update, UpdateStatus::Checking | UpdateStatus::Downloading { .. }) {
            c.update = status;
        }
        if announce {
            c.remark(Ctx::UpdateFound, None, None);
            self.flush_remarks();
        }
        self.sync(now);
        self.core.take_effects()
    }

    /// The installer failed (the exe is untouched): the reason shows in the panel.
    pub fn on_update_failed(&mut self, why: String) {
        self.core.update = UpdateStatus::Failed(why);
    }

    pub fn update_status(&self) -> &UpdateStatus {
        &self.core.update
    }

    /// A lock, a fullscreen or presenting app, or an away user ends a running game as a quit.
    fn game_must_stop(&self, input: &TickInput) -> bool {
        let away_s = u64::from(self.core.cfg.behavior.idle_reset_minutes) * 60;
        input.locked || input.busy || u64::from(input.idle_seconds) >= away_s
    }

    /// Calendar, clock and rare eggs, checked once per Tick under the ambient do-not-disturb rules; the shiny roll is once a day whatever the rules say.
    fn egg_tick(&mut self, input: &TickInput) {
        let c = &mut self.core;
        let now = input.now;
        let mut due = easter::calendar_due(&CalendarFacts { now, first_met: c.memory.profile.first_met }, &mut c.rng);
        let rolled_shiny = due.contains(&EasterEgg::ShinyDay);
        due.retain(|egg| *egg != EasterEgg::ShinyDay);
        if !c.memory.today.shiny_rolled {
            c.memory.today.shiny_rolled = true;
            c.memory.today.shiny |= rolled_shiny;
            c.save();
        }
        if c.memory.today.shiny {
            due.push(EasterEgg::ShinyDay);
        }
        let sched = &c.memory.scheduler;
        let near_reminder = [sched.last_remind, sched.next_remind].into_iter().flatten().any(|at| now.seconds_until(at).abs() < AMBIENT_REMIND_GAP_MIN * 60);
        let quiet = sched.can_interrupt(&c.cfg.schedule, &c.cfg.behavior, input) && !near_reminder;
        if !quiet || self.show.is_some() || self.pending.is_some() {
            return;
        }
        if let Some(egg) = due.into_iter().find(|egg| !c.memory.today.eggs.contains(egg)) {
            self.pending = Some(ShowRequest::Egg(egg));
        }
    }

    fn ambient_tick(&mut self, input: &TickInput) {
        let c = &mut self.core;
        let sched = &c.memory.scheduler;
        let gate = AmbientGate {
            now: input.now,
            last_remind: sched.last_remind,
            next_remind: sched.next_remind,
            can_interrupt: sched.can_interrupt(&c.cfg.schedule, &c.cfg.behavior, input),
            level: c.level(),
            enabled: c.cfg.behavior.ambient_moments,
            done_today: c.memory.today.ambient_done,
            per_day: c.cfg.behavior.ambient_per_day as u8,
        };
        if !ambient::due(&mut c.ambient_plan, &gate) {
            return;
        }
        let facts_left = c.cfg.facts.enabled && u32::from(c.memory.today.facts_told) < c.cfg.facts.per_day;
        let perform_gap_ok = c.last_perform.is_none_or(|at| at.seconds_until(input.now) >= crate::tuning::PERFORM_MIN_GAP_MIN * 60);
        let own_slot = |c: &mut Core| c.memory.today.ambient_done = c.memory.today.ambient_done.saturating_add(1);
        self.pending = Some(if facts_left && c.director.chance(FACT_AMBIENT_CHANCE) {
            own_slot(c);
            ShowRequest::Card(CardKind::Fact)
        } else if c.cfg.behavior.performances && perform_gap_ok && c.director.chance(crate::tuning::PERFORM_AMBIENT_CHANCE) && !c.performable(input.now.date).is_empty() {
            own_slot(c);
            ShowRequest::Perform(None)
        } else {
            let facts = AmbientFacts {
                cast: c.cast_facts(input.now),
                hide_done_today: c.memory.today.hide_done,
                garden_enabled: c.cfg.garden.enabled,
                has_taskbar: true,
                last_event: c.last_event,
                invites_enabled: c.cfg.behavior.minigames && c.cfg.behavior.minigame_invites,
                invites_today: c.memory.today.game_invites,
            };
            c.director.ambient(&facts)
        });
    }

    /// What the shell must gather for the next `FrameInput` (first frame of a show included).
    pub fn frame_request(&self) -> FrameRequest {
        if let Some(show) = &self.show {
            return show.request();
        }
        let Some(req) = self.next_request() else { return FrameRequest::default() };
        let windows_unlocked = self.core.level() >= EntranceId::WindowRide.min_level();
        let windows = match req {
            ShowRequest::Ambient(_) => true,
            ShowRequest::Reminder(_) | ShowRequest::PomodoroBreak { .. } | ShowRequest::Summon | ShowRequest::GardenView | ShowRequest::Story { .. } | ShowRequest::Scene(_) => windows_unlocked,
            ShowRequest::Demo(_) => true,
            ShowRequest::SittingAlert | ShowRequest::WaterAfterDrink | ShowRequest::Celebrate { .. } => false,
            ShowRequest::Minigame(_) | ShowRequest::GameInvite | ShowRequest::Egg(_) => false,
            ShowRequest::Card(_) | ShowRequest::Perform(_) | ShowRequest::Remark | ShowRequest::Machine(_) | ShowRequest::Social(_) => false,
        };
        let app = matches!(req, ShowRequest::Reminder(_)) && self.core.cfg.behavior.app_reactions && self.core.demo.is_none();
        FrameRequest { windows, track: None, app }
    }

    fn next_request(&self) -> Option<&ShowRequest> {
        self.pending.as_ref().or_else(|| if self.demo_wait_until.is_none() { self.demo_queue.front() } else { None })
    }

    /// Fonts are needed here for bubble/postcard layout (sizes and button hit rects); drawing happens in `render`.
    pub fn on_frame(&mut self, input: &FrameInput, fonts: &mut Fonts) -> FrameOutput {
        let mut out = FrameOutput::default();
        self.last_now = input.now;
        self.last_mono_ms = input.mono_ms;
        self.fullscreen = input.fullscreen;
        if let Some(m) = frame::monitor_at(&input.monitors, input.cursor) {
            self.last_monitor = Some(m);
        }
        if let Some(show) = self.show.as_mut() {
            out = show.update(input, &mut self.core, fonts);
            if show.finished() {
                out.layers.clear();
                self.show = None;
                self.core.remarks.clear();
                self.core.save();
                self.core.effects.push(Effect::UpdateTray);
                self.core.effects.push(Effect::TrimMemory);
                if self.core.demo.is_some() {
                    self.demo_wait_until = Some(input.mono_ms + DEMO_GAP_S * 1000);
                } else if self.pending.is_none() {
                    self.pending = self.core.egg_queue.pop_front().map(ShowRequest::Egg);
                    // A coworker show waiting for the stage goes on now, not at the next Tick.
                    let tick = self.last_tick;
                    self.social_ready(tick.as_ref());
                }
            }
        } else {
            if self.demo_wait_until.is_some_and(|t| input.mono_ms >= t) {
                self.demo_wait_until = None;
            }
            let request = match self.pending.take() {
                Some(r) => Some(r),
                None if self.demo_wait_until.is_none() => self.demo_queue.pop_front(),
                None => None,
            };
            if let Some(request) = request {
                self.core.day_step(input.now);
                self.show = Some(Show::start(request, &mut self.core, input));
            }
        }
        if self.core.demo.is_none() {
            self.pomodoro_step(input.now, input.mono_ms, None);
            self.pomo_break_ready();
            let busy = self.show.is_some() || self.pending.is_some();
            out.layers.extend(self.companion.update(input, &mut self.core, busy, fonts));
            self.panel_frame(input, &mut out);
        }
        out.effects.extend(self.core.take_effects());
        out
    }

    pub fn render(&self, layer: LayerId, pm: &mut PixmapMut<'_>, fonts: &mut Fonts) {
        match layer {
            LayerId::Companion => self.companion.render(pm, fonts, &self.core),
            LayerId::Panel => self.render_panel(pm, fonts),
            LayerId::Bubble if self.show.is_none() => self.companion.render_bubble(pm, fonts, self.last_mono_ms, PointF::new(f32::MIN, f32::MIN)),
            _ => {
                if let Some(show) = &self.show {
                    show.render(layer, pm, fonts, &self.core);
                }
            }
        }
        if takes_daylight(layer) {
            crate::render::kit::Grade::at(u32::from(self.last_now.time.minutes())).seasoned(self.last_now.date).apply(pm);
        }
    }

    pub fn on_tray(&mut self, ev: TrayEvent, now: LocalDateTime, mono_ms: u64) -> Vec<Effect> {
        self.core.day_step(now);
        match ev {
            TrayEvent::LeftClick => match self.panel {
                Some(_) => self.close_panel(),
                // The press on the icon took the foreground, so the open notebook just closed itself: this click meant "close".
                None if self.panel_blurred_ms.is_some_and(|at| mono_ms.saturating_sub(at) < TRAY_CLOSE_CLICK_MS) => {}
                None => self.open_panel(0, mono_ms),
            },
            TrayEvent::RightClick { x, y } => self.core.effects.push(Effect::ShowTrayMenu { x, y }),
            TrayEvent::BalloonClick => {}
        }
        self.sync(now);
        self.core.take_effects()
    }

    pub fn on_menu(&mut self, cmd: MenuCmd, now: LocalDateTime, mono_ms: u64) -> Vec<Effect> {
        self.core.day_step(now);
        match cmd {
            MenuCmd::Drink => self.menu_drink(now, mono_ms),
            MenuCmd::Garden if self.core.cfg.garden.enabled => self.request_if_idle(ShowRequest::GardenView),
            MenuCmd::Garden => {}
            MenuCmd::Play(game) => {
                let c = &self.core;
                if c.cfg.behavior.minigames && game.min_level() <= c.level() && c.demo.is_none() && !c.is_trip_day(now.date) {
                    self.request_if_idle(ShowRequest::Minigame(game));
                }
            }
            MenuCmd::Retell(chapter) => {
                if self.core.memory.story.told.contains(&chapter) {
                    self.request_if_idle(ShowRequest::Story { chapter, replay: true });
                }
            }
            MenuCmd::Pause1h | MenuCmd::PauseToday => {
                let c = &mut self.core;
                if cmd == MenuCmd::Pause1h {
                    c.memory.scheduler.pause_for(now, 60);
                } else {
                    c.memory.scheduler.pause_rest_of_day(&c.cfg.schedule, now);
                }
                if let Some(show) = self.show.as_mut() {
                    show.leave_unanswered(&mut self.core);
                }
                self.core.effects.push(Effect::Reschedule);
                self.core.save();
                self.core.effects.push(Effect::UpdateTray);
            }
            MenuCmd::ToggleAutostart => self.core.effects.push(Effect::SetAutostart(!self.autostart.get())),
            MenuCmd::OpenConfig => self.core.effects.push(Effect::OpenConfigFile),
            MenuCmd::ReloadConfig => self.core.effects.push(Effect::ReloadConfig),
            MenuCmd::OpenPanel(tab) => self.open_panel(usize::from(tab), mono_ms),
            MenuCmd::Perform(index) if !self.core.is_trip_day(now.date) => {
                let trick = TrickKind::from_index(usize::from(index)).filter(|t| self.core.performable(now.date).contains(t));
                if trick.is_some() {
                    self.request_if_idle(ShowRequest::Perform(trick));
                }
            }
            MenuCmd::PerformRandom if !self.core.is_trip_day(now.date) => {
                if !self.core.performable(now.date).is_empty() {
                    self.request_if_idle(ShowRequest::Perform(None));
                }
            }
            MenuCmd::Perform(_) | MenuCmd::PerformRandom => {}
            MenuCmd::PomodoroToggle => self.pomodoro_toggle(now, mono_ms),
            MenuCmd::PomodoroNext => {
                if let Some(p) = self.core.pomodoro.as_mut() {
                    p.next_round(mono_ms);
                }
            }
            MenuCmd::Fact if self.core.cfg.facts.enabled && !self.core.is_trip_day(now.date) => self.request_if_idle(ShowRequest::Card(CardKind::Fact)),
            MenuCmd::QuestCard if self.core.cfg.progress.quests && !self.core.is_trip_day(now.date) => self.request_if_idle(ShowRequest::Card(CardKind::Quests)),
            MenuCmd::StickerBook if !self.core.is_trip_day(now.date) => self.request_if_idle(ShowRequest::Card(CardKind::StickerBook)),
            MenuCmd::Fact | MenuCmd::QuestCard | MenuCmd::StickerBook => {}
            MenuCmd::LanDiag if self.core.cfg.lan.enabled => self.core.effects.push(Effect::ShowLanDiag),
            MenuCmd::LanDiag => {}
            MenuCmd::TogglePetMode => {
                let on = !self.core.cfg.pet.enabled;
                if let Some(edit) = setting_index("pet", "enabled") {
                    self.core.effects.push(Effect::SaveSettings(vec![(edit, crate::settings::SettingValue::Bool(on))]));
                }
            }
            MenuCmd::ToggleHandle => self.set_handle(!self.core.cfg.ui.handle),
            MenuCmd::Coworker { who, act } => {
                let to = self.menu_room.borrow().get(usize::from(who)).cloned();
                let act = to.and_then(|to| match act {
                    0..=3 => Some(crate::coworker::CoworkerAct::Tease { to, kind: crate::coworker::TeaseKind::ALL[usize::from(act)] }),
                    4 => Some(crate::coworker::CoworkerAct::Visit { to }),
                    5 => Some(crate::coworker::CoworkerAct::InviteTree { to }),
                    _ => None,
                });
                if let Some(act) = act {
                    return self.coworker(act, now, mono_ms);
                }
            }
            MenuCmd::Summon => return self.on_summon(now, mono_ms),
            MenuCmd::CheckUpdate => self.check_update(),
            MenuCmd::Quit => {
                let mut effects = self.on_end_session(now);
                effects.push(Effect::Quit);
                return effects;
            }
        }
        self.sync(now);
        self.core.take_effects()
    }

    /// Menu "Uống rồi!": a waiting reminder gets its [Uống rồi!]; otherwise the cup counts and Giọt celebrates.
    fn menu_drink(&mut self, now: LocalDateTime, mono_ms: u64) {
        if self.show.as_mut().is_some_and(|show| show.answer_drink_from_menu(&mut self.core, now, mono_ms)) {
            return;
        }
        if self.core.demo.is_some() {
            return;
        }
        let result = self.core.drink(now, mono_ms);
        match self.show.as_mut() {
            Some(show) => show.cheer_menu_drink(&mut self.core, result.goal_reached, result.made_up),
            None => self.request_if_idle(ShowRequest::Celebrate { goal_reached: result.goal_reached, made_up: result.made_up }),
        }
    }

    fn request_if_idle(&mut self, request: ShowRequest) {
        if self.show.is_none() && self.pending.is_none() {
            self.pending = Some(request);
        }
    }

    /// Lines queued outside a show (a purchase in the panel, a found update) get a short appearance of their own.
    pub(crate) fn flush_remarks(&mut self) {
        if !self.core.remarks.is_empty() && self.show.is_none() && self.pending.is_none() && !self.core.is_trip_day(self.last_now.date) {
            self.pending = Some(ShowRequest::Remark);
        }
    }

    fn pomodoro_toggle(&mut self, now: LocalDateTime, mono_ms: u64) {
        let c = &mut self.core;
        if c.demo.is_some() {
            return;
        }
        match c.pomodoro.take() {
            Some(session) => {
                let _ = session.stop(mono_ms);
                c.pomo_break = None;
                c.remark(Ctx::PomoStop, None, None);
            }
            None if in_shift(&c.cfg, now) => {
                c.pomodoro = Some(Pomodoro::start(c.cfg.pomodoro, mono_ms));
                c.remark(Ctx::PomoStart, None, None);
            }
            None => {}
        }
        self.flush_remarks();
    }

    /// "Kiểm tra cập nhật": the one manual network use; a running check is not restarted.
    fn check_update(&mut self) {
        let c = &mut self.core;
        if matches!(c.update, UpdateStatus::Available { .. } | UpdateStatus::ReadyToInstall { .. }) {
            let about = crate::panel::Tab::ALL.iter().position(|t| *t == crate::panel::Tab::About).unwrap_or(0);
            self.open_panel(about, self.last_mono_ms);
            return;
        }
        if c.demo.is_some() || matches!(c.update, UpdateStatus::Checking | UpdateStatus::Downloading { .. }) {
            return;
        }
        c.update = UpdateStatus::Checking;
        c.memory.update.last_check = Some(self.last_now.date);
        c.effects.push(Effect::UpdateCheck);
        c.save();
    }

    /// Startup, WM_TIMECHANGE, resume, unlock, Wake.
    pub fn on_clock_jump(&mut self, now: LocalDateTime) -> Vec<Effect> {
        self.core.day_step(now);
        self.core.drift(now);
        let c = &mut self.core;
        c.memory.scheduler.recompute(&c.cfg.schedule, now, &mut c.rng);
        c.effects.push(Effect::Reschedule);
        if in_shift(&c.cfg, now) {
            c.lan_open_if_in_shift(now);
        } else {
            c.lan_close();
        }
        c.save();
        c.effects.push(Effect::UpdateTray);
        self.sync(now);
        self.core.take_effects()
    }

    /// A second launch of the exe, or the menu's "Gọi Giọt ra": Giọt pops out with the day's progress.
    pub fn on_summon(&mut self, now: LocalDateTime, _mono_ms: u64) -> Vec<Effect> {
        self.core.day_step(now);
        if self.show.is_none() && self.pending.is_none() && self.core.demo.is_none() && !self.core.is_trip_day(now.date) {
            self.core.quest_event(QuestMetric::Summons, 1, now.date);
        }
        self.request_if_idle(ShowRequest::Summon);
        self.sync(now);
        self.core.take_effects()
    }

    /// Writes `[ui] handle`; the shell shows or drops the tab when the saved config comes back.
    pub fn set_handle(&mut self, on: bool) {
        if let Some(edit) = setting_index("ui", "handle") {
            self.core.effects.push(Effect::SaveSettings(vec![(edit, crate::settings::SettingValue::Bool(on))]));
        }
    }

    /// "Tải lại cấu hình" with the config the shell just re-loaded (defaults when the file was broken).
    pub fn apply_config(&mut self, config: Config, now: LocalDateTime) -> Vec<Effect> {
        let lan_changed = config.lan != self.core.cfg.lan;
        let pet_changed = (config.pet.enabled != self.core.cfg.pet.enabled).then_some(config.pet.enabled);
        let c = &mut self.core;
        c.cfg = config;
        if let Some(on) = pet_changed {
            c.remark(if on { Ctx::PetModeOn } else { Ctx::PetModeOff }, None, None);
        }
        c.dialogue = Dialogue::embedded().unwrap_or_default();
        c.dialogue.add_custom(&c.cfg.lines.custom);
        if !c.cfg.character.user_title.trim().is_empty() {
            let title = c.cfg.character.user_title.clone();
            c.memory.set_title(&title);
        }
        c.day = None;
        c.day_step(now);
        c.memory.scheduler.recompute(&c.cfg.schedule, now, &mut c.rng);
        c.effects.push(Effect::Reschedule);
        if lan_changed || !c.cfg.lan_active() {
            c.lan_close();
        }
        c.lan_open_if_in_shift(now);
        c.save();
        c.effects.push(Effect::UpdateTray);
        self.flush_remarks();
        self.sync(now);
        self.core.take_effects()
    }

    /// Logoff/shutdown/quit: ends the show without side effects and returns `SaveMemory` (not in demo) + `LanClose`.
    pub fn on_end_session(&mut self, _now: LocalDateTime) -> Vec<Effect> {
        self.show = None;
        self.pending = None;
        self.panel = None;
        self.demo_queue.clear();
        self.core.effects.clear();
        self.core.save();
        self.core.lan_close();
        self.core.take_effects()
    }

    pub fn timer_plan(&self, now: LocalDateTime) -> TimerPlan {
        self.core.memory.scheduler.timer_plan(&self.core.cfg.schedule, now, self.core.demo.is_some())
    }

    pub fn tray_view(&self, now: LocalDateTime) -> TrayView {
        let c = &self.core;
        let cups = c.cups_today(now.date);
        let goal = c.goal();
        let sched = &c.memory.scheduler;
        TrayView {
            fill: if goal == 0 { 0.0 } else { (cups as f32 / goal as f32).clamp(0.0, 1.0) },
            sleeping: !in_shift(&c.cfg, now),
            tooltip: tray::tooltip(c.mood(now), cups, goal, sched.next_remind_time(), sched.is_paused(now)),
        }
    }

    /// `autostart` is the shell's reading of the Run key (`autostart::is_enabled`).
    pub fn menu_state(&self, autostart: bool) -> MenuState {
        self.autostart.set(autostart);
        let c = &self.core;
        *self.menu_room.borrow_mut() = c.neighbors.sorted_by_nick().into_iter().map(|n| n.packet.nick.clone()).collect();
        let lan = (c.cfg.lan_active() && c.demo.is_none()) || c.demo == Some(DemoMode::Lan);
        MenuState {
            autostart,
            garden: c.cfg.garden.enabled,
            chapters: c.story.told_titles(&c.memory.story),
            room: lan.then(|| c.neighbors.sorted_by_nick().into_iter().map(|n| (n.packet.nick.clone(), n.packet.cups)).collect()),
            coworkers: c.lan_ready(),
            games: if c.cfg.behavior.minigames && c.demo.is_none() {
                GameId::ALL.into_iter().filter(|g| g.min_level() <= c.level()).map(|g| (g, c.memory.games.best(g))).collect()
            } else {
                Vec::new()
            },
            collection: c.demo.is_none().then(|| c.collection_view()),
            quests: c.quest_rows(),
            tricks: c.performable(self.last_now.date).into_iter().map(|t| (t.index() as u8, t.name_vi().to_string())).collect(),
            pomodoro: (c.demo.is_none() && in_shift(&c.cfg, self.last_now)).then(|| crate::pomodoro::menu(c.pomodoro.as_ref(), &c.memory.pomodoro, self.last_now.date, self.last_mono_ms)),
            lan_enabled: c.cfg.lan.enabled,
            facts: c.cfg.facts.enabled,
            pet_mode: c.cfg.pet.enabled,
            handle: c.cfg.ui.handle,
            dew: c.memory.wallet.dew,
            update: match &c.update {
                UpdateStatus::Available { version } | UpdateStatus::ReadyToInstall { version } => Some(format!("Cập nhật lên {version}")),
                _ => None,
            },
        }
    }

    /// For `Effect::SaveMemory`.
    pub fn memory(&self) -> &Memory {
        &self.core.memory
    }

    pub fn config(&self) -> &Config {
        &self.core.cfg
    }

    /// True while any layer is visible or a show waits for its first frame (ANIM must run): a show, the open panel, or the companion (pet mode, a Pomodoro focus).
    pub fn wants_frames(&self) -> bool {
        self.show.is_some() || self.pending.is_some() || !self.demo_queue.is_empty() || self.panel.is_some() || self.companion.active(&self.core)
    }

    /// Frames per second the Anim timer runs at: `[behavior] fps` with a show up, `PANEL_FPS` for the panel alone, `[pet] fps` for the companion alone (a trickle while an app is fullscreen).
    pub fn anim_fps(&self) -> u32 {
        let full = self.core.cfg.behavior.fps;
        let stage = self.show.is_some() || self.pending.is_some() || !self.demo_queue.is_empty();
        match (stage, self.panel.is_some()) {
            (true, _) => full,
            (false, true) => crate::panel::PANEL_FPS.min(full),
            (false, false) if self.fullscreen => FULLSCREEN_POLL_FPS,
            (false, false) => self.core.cfg.pet.fps.clamp(crate::tuning::PET_FPS_MIN, crate::tuning::PET_FPS_MAX),
        }
    }

    /// True while the panel is open (the shell hides the docked handle).
    pub fn panel_open(&self) -> bool {
        self.panel.is_some()
    }

    /// `Reschedule` when the timer plan changed, `UpdateTray` when the tray view changed.
    fn sync(&mut self, now: LocalDateTime) {
        let plan = self.timer_plan(now);
        if self.last_plan != Some(plan) {
            self.last_plan = Some(plan);
            self.core.effects.push(Effect::Reschedule);
        }
        let view = self.tray_view(now);
        if self.last_tray.as_ref() != Some(&view) {
            self.last_tray = Some(view);
            self.core.effects.push(Effect::UpdateTray);
        }
    }
}

fn demo_queue(mode: DemoMode, chapters: &[u8]) -> VecDeque<ShowRequest> {
    match mode {
        DemoMode::AllEntrances => EntranceId::ALL.into_iter().map(|id| ShowRequest::Demo(DemoMode::Entrance(id))).collect(),
        _ => director::demo_requests(mode, chapters).into(),
    }
}

#[cfg(test)]
mod tests;
