//! The whole pure state of Giọt's world and its event handlers: the shell passes snapshots in and executes the returned `Effect`s; call order per architecture.md § Call protocols.

use crate::ambient::{self, AmbientGate, AmbientPlan};
use crate::character::accessory::{AccessoryKind, Slot};
use crate::character::expression::Expression;
use crate::character::giot::GiotCharacter;
use crate::character::Character;
use crate::config::Config;
use crate::demo::{DemoMode, DEMO_GAP_S};
use crate::dialogue::{expand, split_bubbles, time_slot, AppCategory, Ctx, Dialogue, Query, Speaker, Vars};
use crate::director::{self, AmbientFacts, CastFacts, Director, ReminderFacts, ReminderPlan, ShowRequest};
use crate::emotion::{self, ApplyOutcome, EmotionEvent, Mood};
use crate::entrance::EntranceId;
use crate::event::{MenuCmd, TrayEvent};
use crate::frame::{Effect, FrameInput, FrameOutput, FrameRequest, LanInbox, LayerId};
use crate::lan::{self, Neighbors, Packet, SelfId};
use crate::memory::Memory;
use crate::quiz::Quiz;
use crate::relationship::{self, AffectionSource};
use crate::render::text::Fonts;
use crate::scene::Scenes;
use crate::scheduler::{self, is_work_day, work_phase, Decision, RemindInfo, TickInput, TimerPlan, WorkPhase};
use crate::seasonal;
use crate::show::Show;
use crate::story::{Story, StoryInput};
use crate::time::{Date, LocalDateTime};
use crate::tray::{self, MenuState, TrayView};
use crate::tuning::{BUBBLE_MAX_CHARS, LAN_SEND_INTERVAL_S, MAY_ME_FIRST_CHAPTER, TEAM_NUDGE_WINDOW_S};
use std::cell::Cell;
use std::collections::VecDeque;
use tiny_skia::PixmapMut;

#[cfg(test)]
mod tests;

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
    day: Option<Date>,
    last_drift: LocalDateTime,
    lan_open: Option<u16>,
    last_send_ms: Option<u64>,
}

impl Core {
    pub fn level(&self) -> u8 {
        match self.demo {
            Some(DemoMode::Level(n)) => n.clamp(1, relationship::MAX_LEVEL),
            _ => relationship::level_for(self.memory.profile.affection),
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
        self.refresh_story(today);
        if rolled {
            self.save();
        }
    }

    fn plan_ambient(&mut self, now: LocalDateTime) {
        self.ambient_plan = ambient::plan_day(&self.cfg.schedule, now.date, &mut self.rng);
        self.ambient_plan.slots.retain(|slot| *slot >= now);
    }

    pub fn refresh_story(&mut self, today: Date) {
        let input = self.story_input(today);
        self.story.refresh(&mut self.memory.story, input);
    }

    fn story_input(&self, today: Date) -> StoryInput {
        StoryInput { total_cups: self.memory.cups.total, level: self.level(), today, is_workday: is_work_day(&self.cfg.schedule, today) }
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

    pub fn worn(&self, today: Date) -> Vec<AccessoryKind> {
        seasonal::worn(&self.memory.accessories, seasonal::flags(today), self.memory.today.crown && self.memory.today.date == Some(today))
    }

    fn query(&self, speaker: Speaker, ctx: Ctx, now: LocalDateTime, app: Option<AppCategory>) -> Query {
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
            app,
            plant: Some(self.memory.garden.plant),
            chapter_told: self.memory.story.told.last().copied().max(ctx.min_chapter()),
        }
    }

    /// A line for `(speaker, ctx)`, expanded and split into bubbles (empty when none fits); `scratch` picks from a copy of today's used lines so nothing is marked.
    pub fn line(&mut self, speaker: Speaker, ctx: Ctx, now: LocalDateTime, extra: &LineExtra, scratch: bool) -> Vec<String> {
        let q = self.query(speaker, ctx, now, extra.app);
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
            Ctx::Visit => {
                v.ly = extra.visitor.map(|(cups, _)| cups);
                v.muc_tieu = extra.visitor.map(|(_, goal)| goal);
            }
            _ => {}
        }
        v
    }

    /// The drink path (§ Show/director/scene contract, rule 4), in protocol order.
    pub fn drink(&mut self, now: LocalDateTime, mono_ms: u64) -> DrinkResult {
        self.day_step(now);
        let level = self.level();
        let cfg = &self.cfg;
        let in_shift = matches!(work_phase(&cfg.schedule, now), WorkPhase::Working | WorkPhase::Lunch);
        let goodbye = in_shift && scheduler::is_last_of_shift(&cfg.schedule, now) && !self.memory.today.end_of_day_done;
        let drank = self.memory.record_drink(now, cfg.schedule.daily_goal_cups);
        let applied = self.memory.emotion.apply(EmotionEvent::Drank, now, mono_ms, level);
        self.memory.scheduler.on_drink(&self.cfg.schedule, now, &mut self.rng);
        let watered_from = self.cfg.garden.enabled.then_some(self.memory.garden.growth);
        let water = self.cfg.garden.enabled.then(|| self.memory.garden.water());
        self.refresh_story(now.date);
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
        self.refresh_story(today);
        self.save();
    }

    /// Completion of `story_<id>` (never on replay): marks it told and unlocks its rewards.
    pub fn chapter_told(&mut self, id: u8, today: Date) {
        for reward in self.story.mark_told(&mut self.memory.story, id, today) {
            self.memory.unlock_accessory(reward);
        }
        self.refresh_story(today);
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
            cast: self.cast_facts(today),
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

    pub fn cast_facts(&self, today: Date) -> CastFacts {
        CastFacts {
            level: self.level(),
            today,
            side_characters: self.cfg.character.side_characters,
            tra_sua_last: self.memory.cast.tra_sua_last,
            cuc_da_last: self.memory.cast.cuc_da_last,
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
        let me = SelfId { nick: self.cfg.lan.nickname.clone(), ips: inbox.own_ips.clone() };
        for (src, bytes) in &inbox.datagrams {
            // A rejected datagram is dropped silently, never logged per packet (§ LAN packet).
            let _ = self.neighbors.accept(*src, bytes, &self.cfg.lan.room, &me, mono_ms);
        }
        self.neighbors.expire(mono_ms);
        if self.last_send_ms.is_none_or(|t| mono_ms.saturating_sub(t) >= LAN_SEND_INTERVAL_S * 1000) {
            self.effects.push(Effect::LanSend(lan::encode(&self.lan_packet(now))));
            self.last_send_ms = Some(mono_ms);
        }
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
    last_plan: Option<TimerPlan>,
    last_tray: Option<TrayView>,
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
            giot: Box::new(GiotCharacter::new()),
            effects: Vec::new(),
            last_entrance: None,
            ambient_plan: AmbientPlan::default(),
            day: None,
            last_drift: now,
            lan_open: None,
            last_send_ms: None,
        };
        let demo_queue = demo.map(|mode| demo_queue(mode, &chapters)).unwrap_or_default();
        World { core, show: None, pending: None, demo_queue, demo_wait_until: None, autostart: Cell::new(false), last_plan: None, last_tray: None }
    }

    /// Giọt's art from `character::load` (the shell reads the skin files at startup and on config reload).
    pub fn set_character(&mut self, giot: Box<dyn Character>) {
        self.core.giot = giot;
    }

    /// One TICK: day step, joy drift, LAN in/out, scheduler decision and ambient slot (a due show resolves on its first frame).
    pub fn on_tick(&mut self, input: &TickInput, mono_ms: u64, lan: &LanInbox) -> Vec<Effect> {
        let now = input.now;
        self.core.day_step(now);
        self.core.drift(now);
        self.core.lan_tick(now, mono_ms, lan);
        if self.core.demo.is_none() {
            let before = self.core.memory.scheduler.clone();
            let c = &mut self.core;
            let decision = c.memory.scheduler.tick(&c.cfg.schedule, &c.cfg.behavior, input, &mut c.rng);
            let trip = c.is_trip_day(now.date);
            let idle = self.show.is_none() && self.pending.is_none();
            match decision {
                Decision::Remind(info) if idle => self.pending = Some(ShowRequest::Reminder(info)),
                Decision::SittingAlert if idle && !trip => self.pending = Some(ShowRequest::SittingAlert),
                _ => {}
            }
            if self.show.is_none() && self.pending.is_none() && !trip {
                self.ambient_tick(input);
            }
            if self.core.memory.scheduler != before {
                self.core.save();
            }
        }
        self.sync(now);
        self.core.take_effects()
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
        };
        if ambient::due(&mut c.ambient_plan, &gate) {
            let facts = AmbientFacts { cast: c.cast_facts(input.now.date), hide_done_today: c.memory.today.hide_done, garden_enabled: c.cfg.garden.enabled };
            self.pending = Some(c.director.ambient(&facts));
        }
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
            ShowRequest::Reminder(_) | ShowRequest::Summon | ShowRequest::GardenView | ShowRequest::Story { .. } | ShowRequest::Scene(_) => windows_unlocked,
            ShowRequest::Demo(_) => true,
            ShowRequest::SittingAlert | ShowRequest::WaterAfterDrink | ShowRequest::Celebrate { .. } => false,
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
        if let Some(show) = self.show.as_mut() {
            out = show.update(input, &mut self.core, fonts);
            if show.finished() {
                out.layers.clear();
                self.show = None;
                self.core.save();
                self.core.effects.push(Effect::UpdateTray);
                self.core.effects.push(Effect::TrimMemory);
                if self.core.demo.is_some() {
                    self.demo_wait_until = Some(input.mono_ms + DEMO_GAP_S * 1000);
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
        out.effects.extend(self.core.take_effects());
        out
    }

    pub fn render(&self, layer: LayerId, pm: &mut PixmapMut<'_>, fonts: &mut Fonts) {
        if let Some(show) = &self.show {
            show.render(layer, pm, fonts, &self.core);
        }
    }

    pub fn on_tray(&mut self, ev: TrayEvent, now: LocalDateTime, _mono_ms: u64) -> Vec<Effect> {
        self.core.day_step(now);
        match ev {
            TrayEvent::LeftClick => self.request_if_idle(ShowRequest::Summon),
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
                    show.leave_unanswered();
                }
                self.core.effects.push(Effect::Reschedule);
                self.core.save();
                self.core.effects.push(Effect::UpdateTray);
            }
            MenuCmd::ToggleAutostart => self.core.effects.push(Effect::SetAutostart(!self.autostart.get())),
            MenuCmd::OpenConfig => self.core.effects.push(Effect::OpenConfigFile),
            MenuCmd::ReloadConfig => self.core.effects.push(Effect::ReloadConfig),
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

    pub fn on_summon(&mut self, now: LocalDateTime, mono_ms: u64) -> Vec<Effect> {
        self.on_tray(TrayEvent::LeftClick, now, mono_ms)
    }

    /// "Tải lại cấu hình" with the config the shell just re-loaded (defaults when the file was broken).
    pub fn apply_config(&mut self, config: Config, now: LocalDateTime) -> Vec<Effect> {
        let lan_changed = config.lan != self.core.cfg.lan;
        let c = &mut self.core;
        c.cfg = config;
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
        self.sync(now);
        self.core.take_effects()
    }

    /// Logoff/shutdown/quit: ends the show without side effects and returns `SaveMemory` (not in demo) + `LanClose`.
    pub fn on_end_session(&mut self, _now: LocalDateTime) -> Vec<Effect> {
        self.show = None;
        self.pending = None;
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
        let lan = (c.cfg.lan_active() && c.demo.is_none()) || c.demo == Some(DemoMode::Lan);
        MenuState {
            autostart,
            garden: c.cfg.garden.enabled,
            chapters: c.story.told_titles(&c.memory.story),
            room: lan.then(|| c.neighbors.sorted_by_nick().into_iter().map(|n| (n.packet.nick.clone(), n.packet.cups)).collect()),
        }
    }

    /// For `Effect::SaveMemory`.
    pub fn memory(&self) -> &Memory {
        &self.core.memory
    }

    pub fn config(&self) -> &Config {
        &self.core.cfg
    }

    /// True while any layer is visible or a show waits for its first frame (ANIM must run).
    pub fn wants_frames(&self) -> bool {
        self.show.is_some() || self.pending.is_some() || !self.demo_queue.is_empty()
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
