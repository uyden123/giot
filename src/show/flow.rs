//! The show's task runner: openings and scenes beat by beat, then what follows an answer (reaction, make-up, high five, leaving, watering, harvest, goodbye, Cục Đá's trip-day watering, activities, summon idle).

use super::*;
use crate::garden::HarvestCtx;
use crate::minigame::session::GameEnd;
use crate::minigame::{GameCue, GameResult};
use crate::tuning::{EVENT_SAY_CHANCE, GAME_LINE_GAP_MS};

impl Show {
    pub(super) fn run_tasks(&mut self, input: &FrameInput, core: &mut Core) {
        let leaving_next = matches!(self.tasks.front(), Some(Task::Leave));
        if self.announce_pending && self.run.is_none() && leaving_next && self.giot.as_ref().is_some_and(|g| !g.gone() && !g.leaving()) {
            self.announce_pending = false;
            self.tasks.push_front(Task::Line(Ctx::AchievementNew));
        }
        for _ in 0..8 {
            if self.run.is_none() {
                let Some(task) = self.tasks.pop_front() else { return };
                self.run = Some(Running { task, started: false, t0: self.now_ms, sub: 0 });
            }
            if !self.poll(input, core) {
                return;
            }
            self.run = None;
        }
    }

    /// Advances the running task; true when it finished this frame.
    pub(super) fn poll(&mut self, input: &FrameInput, core: &mut Core) -> bool {
        let Some(mut run) = self.run.take() else { return true };
        let first = !run.started;
        run.started = true;
        let done = match &mut run.task {
            Task::Script { cursor, completion, role } => {
                let (completion, role) = (*completion, *role);
                let done = self.poll_script(cursor, input, core);
                if done {
                    self.script_done(completion, role, core);
                }
                done
            }
            Task::React => self.poll_react(first, run.t0, core),
            Task::MakeUp => {
                self.made_up_played = true;
                let env = SceneEnv { title_set: !core.memory.profile.title.is_empty() };
                if let Some(scene) = core.scenes.get("make_up") {
                    self.tasks.push_front(Task::Script { cursor: Cursor::scene(scene, env), completion: Completion::None, role: Role::Other });
                }
                true
            }
            Task::HighFive => self.poll_high_five(&mut run.sub, input, core),
            Task::Leave => self.poll_leave(first, input, core),
            Task::Water { goodbye } => {
                let goodbye = *goodbye;
                self.poll_water(&mut run.sub, run.t0, goodbye, input, core)
            }
            Task::Harvest => {
                self.show_pot(core);
                let env = SceneEnv { title_set: !core.memory.profile.title.is_empty() };
                if let Some(scene) = core.scenes.get("harvest") {
                    self.tasks.push_front(Task::Leave);
                    self.tasks.push_front(Task::Script { cursor: Cursor::scene(scene, env), completion: Completion::None, role: Role::Other });
                }
                true
            }
            Task::Goodbye => self.poll_goodbye(&mut run.sub, input, core),
            Task::Ice => self.poll_ice(&mut run.sub, &mut run.t0, core),
            Task::Activity(kind) => {
                let kind = *kind;
                self.poll_activity(first, kind, input, core)
            }
            Task::HideSeek => {
                if first {
                    self.giot = Some(self.new_giot(core, input, Mover::HideSeek, None));
                    self.reset_interaction();
                }
                self.giot.as_ref().is_none_or(|g| g.gone())
            }
            Task::Event(kind) => {
                let kind = *kind;
                self.poll_event(first, kind, &mut run.sub, input, core)
            }
            Task::Game(id) => {
                let id = *id;
                self.poll_game(&mut run.sub, &mut run.t0, id, input, core)
            }
            Task::Line(ctx) => {
                let ctx = *ctx;
                self.poll_line(first, ctx, run.t0, core)
            }
            Task::Idle(ctx) => {
                let ctx = *ctx;
                self.poll_idle(&mut run.sub, ctx, input, core)
            }
            Task::Paper(kind) => {
                let kind = *kind;
                self.poll_paper(&mut run.sub, kind, core)
            }
            Task::Perform(kind) => {
                let kind = *kind;
                self.poll_perform(&mut run.sub, kind, core)
            }
        };
        if !done {
            self.run = Some(run);
        }
        done
    }

    pub(super) fn script_done(&mut self, completion: Completion, role: Role, core: &mut Core) {
        self.beat = None;
        self.main = None;
        if !self.replay {
            let today = self.now.date;
            match completion {
                Completion::None => {}
                Completion::Chapter(id) => core.chapter_told(id, today),
                Completion::Anniversary(days) => core.anniversary_done(days, today),
                Completion::LevelUp(level) => core.level_celebrated(level),
                Completion::Egg(egg) => self.egg_recorded(egg, core),
            }
        }
        for ctx in std::mem::take(&mut self.lines_after_scene).into_iter().rev() {
            self.tasks.push_front(Task::Line(ctx));
        }
        if std::mem::take(&mut self.play_game) {
            if let Some(id) = self.invited_game.take() {
                self.tasks.push_front(Task::Game(id));
            }
        }
        if let Some(o) = self.other.as_ref() {
            if !o.gone() && role != Role::Other {
                self.exit_other();
            }
        }
        self.trash = None;
        self.scene_prop = None;
        let reminder = matches!(self.kind, Kind::Reminder | Kind::Demo(DemoMode::Entrance(_) | DemoMode::AllEntrances | DemoMode::Lan));
        if !reminder || role == Role::Other {
            return;
        }
        if self.answer.is_some() {
            let after = std::mem::take(&mut self.after);
            for t in after.into_iter().rev() {
                self.tasks.push_front(t);
            }
        } else if role == Role::Main {
            let q = self.question_beat(None, false);
            self.tasks.push_front(Task::Script { cursor: Cursor::beats(vec![q]), completion: Completion::None, role: Role::Fallback });
        } else {
            self.tasks.push_front(Task::Leave);
        }
    }

    /// The beat machine: speaker on stage and ready, then text + action, then the bubble's end condition.
    pub(super) fn poll_script(&mut self, cursor: &mut Cursor, input: &FrameInput, core: &mut Core) -> bool {
        if self.beat.is_none() {
            let Some(beat) = cursor.current() else { return true };
            self.beat = Some(BeatRun { beat, started: false, bubbles: VecDeque::new(), hold_until: 0, block_until: 0, choice: None });
        }
        let Some(who) = self.beat.as_ref().map(|b| b.beat.who) else { return true };
        let started = self.beat.as_ref().is_some_and(|b| b.started);
        if !started {
            if !self.speaker_ready(who, core, input) {
                return false;
            }
            self.start_beat(core, input);
            return false;
        }
        let now = self.now_ms;
        let Some(b) = self.beat.as_mut() else { return true };
        if let Some(m) = self.main.as_ref() {
            if !m.finished(now) {
                return false;
            }
            if let Some(next) = b.bubbles.pop_front() {
                let last = b.bubbles.is_empty();
                self.main = Some(self.bubble_for(next, last));
                return false;
            }
        } else if now < b.hold_until {
            return false;
        }
        if now < b.block_until {
            return false;
        }
        let choice = b.choice;
        let quiz = b.beat.quiz.clone();
        self.main = None;
        self.beat = None;
        let effect = cursor.advance(choice);
        if let (Some(id), Some(i)) = (quiz, choice) {
            self.quiz_answered(cursor, core, &id, i);
        }
        if let Some(effect) = effect {
            self.choice_effect(effect, cursor, core);
        }
        cursor.finished()
    }

    pub(super) fn bubble_for(&self, text: String, last: bool) -> Talk {
        let Some(b) = self.beat.as_ref() else { return Talk::new(Who::Actor(CharacterId::Giot), CharacterId::Giot, text, Vec::new(), BubbleStyle::Speech, Wait::Timed) };
        let speaker = match b.beat.who {
            Who::Actor(id) => id,
            Who::Card | Who::House => CharacterId::Giot,
        };
        let (choices, wait) = if last && !b.beat.choices.is_empty() {
            (b.beat.choices.iter().map(|(l, _)| l.clone()).collect(), Wait::Choice)
        } else if b.beat.advance == Advance::Click {
            (Vec::new(), Wait::Click)
        } else {
            (Vec::new(), Wait::Timed)
        };
        Talk::new(b.beat.who, speaker, text, choices, BubbleStyle::Speech, wait)
    }

    pub(super) fn quiz_answered(&mut self, cursor: &mut Cursor, core: &mut Core, id: &str, choice: usize) {
        let Some(q) = core.quiz.questions.iter().find(|q| q.id == id).cloned() else { return };
        let right = q.is_right(choice);
        if !self.replay {
            if right {
                core.quest_event(crate::quests::QuestMetric::QuizRight, 1, self.now.date);
            }
            core.memory.quiz.record_answer(&q.id, right);
            core.memory.today.quiz_done = core.memory.today.quiz_done.saturating_add(1);
            core.save();
        }
        let mut beats = Vec::new();
        if right {
            beats.push(Beat { action: SceneAction::Clap, ..Beat::line(CharacterId::Giot, Ctx::QuizRight) });
        } else {
            beats.push(Beat::line(CharacterId::Giot, Ctx::QuizWrong));
            let explain = core.literal(&q.explain, self.now.date, &self.extra);
            beats.push(Beat { text: BeatText::Bubbles(explain), ..Beat::line(CharacterId::Giot, Ctx::QuizWrong) });
        }
        cursor.insert_next(beats);
    }

    pub(super) fn choice_effect(&mut self, effect: ChoiceEffect, cursor: &mut Cursor, core: &mut Core) {
        let reminder = matches!(self.kind, Kind::Reminder | Kind::Demo(_));
        match effect {
            ChoiceEffect::Drink | ChoiceEffect::Later if reminder => {
                let a = if effect == ChoiceEffect::Drink { Answer::Drank } else { Answer::Later };
                self.answer(a, core);
            }
            ChoiceEffect::Drink => {
                if !self.replay {
                    core.drink(self.now, self.now_ms);
                    if let Some(g) = self.giot.as_mut() {
                        g.burst(Particle::Heart, self.now_ms);
                    }
                }
            }
            ChoiceEffect::Later => {}
            ChoiceEffect::PlayGame => self.play_game = self.invited_game.is_some(),
            ChoiceEffect::TeaseBack | ChoiceEffect::TreeJoin => self.social_choice(&effect, cursor, core),
            ChoiceEffect::TeaChosen => {
                self.feel(core, EmotionEvent::TeaChosen);
                if cursor.scene_id().is_none() {
                    let joke = Beat { expr: Some(Expression::Jealous), ..Beat::line(CharacterId::Giot, Ctx::TeaJoke) };
                    cursor.insert_next(vec![joke, self.question_beat(None, false)]);
                }
            }
            ChoiceEffect::SetTitle(title) => {
                if !self.replay {
                    core.memory.set_title(&title);
                    core.save();
                }
                cursor.title_known();
            }
            ChoiceEffect::Feeling(f) => {
                if !self.replay {
                    core.memory.today.feeling = Some(f);
                    core.quest_event(crate::quests::QuestMetric::MorningAnswered, 1, self.now.date);
                    core.save();
                }
            }
        }
    }

    /// Brings the beat's speaker on stage; true once it can talk.
    pub(super) fn speaker_ready(&mut self, who: Who, core: &mut Core, input: &FrameInput) -> bool {
        match who {
            Who::Card | Who::House => {
                self.show_card(core);
                true
            }
            Who::Actor(CharacterId::Giot) => {
                if self.giot.as_ref().is_none_or(|g| g.gone()) {
                    self.enter_giot(core, input);
                    return false;
                }
                self.giot.as_ref().is_some_and(|g| g.ready(self.now_ms))
            }
            Who::Actor(id) => {
                if self.other.as_ref().is_none_or(|o| o.gone() || o.id != id || o.leaving()) {
                    self.enter_other(id, core);
                    return false;
                }
                self.other.as_ref().is_some_and(|o| o.ready(self.now_ms))
            }
        }
    }

    pub(super) fn start_beat(&mut self, core: &mut Core, input: &FrameInput) {
        let Some(beat) = self.beat.as_ref().map(|b| b.beat.clone()) else { return };
        let who_id = match beat.who {
            Who::Actor(id) => id,
            Who::Card | Who::House => CharacterId::Giot,
        };
        let bubbles: Vec<String> = match &beat.text {
            BeatText::Silent => Vec::new(),
            BeatText::Literal(t) => core.literal(t, self.now.date, &self.extra),
            BeatText::Ctx(ctx) => self.line(core, who_id, *ctx),
            BeatText::Bubbles(b) => b.clone(),
            BeatText::Question { team } => {
                let ctx = self.question_ctx(core);
                let mut lines = self.line(core, who_id, ctx);
                if let Some(team) = team {
                    if team == &Ctx::TeamNudge {
                        self.extra.nick = core.neighbors.recent_drinker(self.now_ms, crate::tuning::TEAM_NUDGE_WINDOW_S * 1000).map(|n| n.packet.nick.clone());
                    }
                    lines.extend(self.line(core, CharacterId::Giot, *team));
                }
                if lines.is_empty() {
                    lines.push("Uống nước nha~".to_string());
                }
                lines
            }
        };
        self.scene_prop = beat.prop.map(|kind| ScenePropRun { kind, since_ms: self.now_ms });
        if beat.prop == Some(crate::scene::ScenePropKind::ConfettiRain) {
            let now = self.now_ms;
            for g in [self.giot.as_mut(), self.other.as_mut()].into_iter().flatten().filter(|a| !a.gone()) {
                g.burst(Particle::Confetti, now);
            }
        }
        let hold = beat.hold_ms.map_or(action_ms(beat.action), u64::from);
        let block = if blocking(beat.action) { action_ms(beat.action) } else { 0 };
        let now = self.now_ms;
        self.start_action(beat.action, beat.who, core, input);
        let mut queue: VecDeque<String> = bubbles.into();
        let first = queue.pop_front();
        if let Some(b) = self.beat.as_mut() {
            b.started = true;
            b.hold_until = now + hold;
            b.block_until = now + block;
            b.bubbles = queue;
        }
        self.main = first.map(|text| {
            let last = self.beat.as_ref().is_none_or(|b| b.bubbles.is_empty());
            self.bubble_for(text, last)
        });
    }

    /// `remind` / `remind_nag`, `app_react` when the first frame found a category, `ride` for window_ride.
    pub(super) fn question_ctx(&self, core: &mut Core) -> Ctx {
        if self.trip {
            return Ctx::Remind;
        }
        let nag = self.nag && self.kind == Kind::Reminder;
        if self.entrance == Some(EntranceId::WindowRide) && unlocked(Feature::WindowPlay, core.level()) {
            return Ctx::Ride;
        }
        if nag {
            return Ctx::RemindNag;
        }
        if self.app.is_some() && core.director.app_react() {
            return Ctx::AppReact;
        }
        Ctx::Remind
    }

    /// Scene actions (§ Show/director/scene contract, Scene actions).
    pub(super) fn start_action(&mut self, action: SceneAction, who: Who, core: &mut Core, input: &FrameInput) {
        let now = self.now_ms;
        let dur = action_ms(action).max(1);
        let subject_is_giot = who == Who::Actor(CharacterId::Giot);
        let live = !self.replay;
        match action {
            SceneAction::None | SceneAction::Enter => {}
            SceneAction::Exit => {
                if subject_is_giot {
                    self.giot_leave(core, input);
                } else {
                    self.exit_other();
                }
            }
            SceneAction::ShowGarden | SceneAction::Rain | SceneAction::Water | SceneAction::PlantSeed | SceneAction::Harvest => {
                self.show_pot(core);
                if let Some(pot) = self.pot.as_mut() {
                    match action {
                        SceneAction::Rain => pot.rain_at = Some(now),
                        SceneAction::Water => pot.sparkle_at = Some(now + 600),
                        SceneAction::PlantSeed => {
                            pot.sparkle_at = Some(now + 600);
                            if pot.picked.take().is_some() && !live {
                                pot.replanted = true;
                            }
                        }
                        _ => {}
                    }
                }
                let held = match action {
                    SceneAction::Harvest => {
                        let plant = core.memory.garden.plant;
                        let ripe = self.pot.as_ref().map(|pot| {
                            let view = self.pot_view_of(pot, core);
                            (view.plant, view.growth)
                        });
                        if live {
                            let ctx = HarvestCtx { level: core.level(), tet: seasonal::flags(self.now.date).tet };
                            let harvest = core.memory.garden.harvest_in(ctx, &mut core.rng);
                            core.harvest_done(&harvest, self.now.date);
                            core.save();
                            self.stats_dirty = true;
                            if harvest.golden {
                                self.lines_after_scene.push(Ctx::GoldenFruit);
                            }
                            if harvest.secret_found {
                                self.lines_after_scene.push(Ctx::PlantSecret);
                            }
                        }
                        if let Some(pot) = self.pot.as_mut() {
                            pot.picked = ripe;
                        }
                        Some(crate::character::HeldProp::Fruit(plant))
                    }
                    _ => None,
                };
                if !matches!(action, SceneAction::ShowGarden | SceneAction::Rain) {
                    self.overlay(who, action, now, dur, held);
                }
            }
            SceneAction::HideGarden => self.pot = None,
            SceneAction::ShowPostcard => self.show_card(core),
            SceneAction::HidePostcard => self.card = None,
            SceneAction::Gift => {
                if let Some(reward) = self.reward {
                    if live && core.memory.unlock_accessory(reward) {
                        core.save();
                    }
                    let mut unlocked = core.memory.accessories.clone();
                    if !unlocked.contains(&reward) {
                        unlocked.push(reward);
                    }
                    let crown = core.memory.today.crown;
                    if let Some(g) = self.giot.as_mut() {
                        g.accessories = seasonal::worn(&unlocked, seasonal::flags(self.now.date), crown);
                    }
                }
                self.feel(core, EmotionEvent::Gift);
                if let Some(g) = self.giot.as_mut() {
                    g.burst(Particle::Sparkle, now);
                }
                self.overlay(who, action, now, dur, None);
            }
            SceneAction::Cry => {
                self.feel(core, EmotionEvent::Moved);
                self.overlay(who, action, now, dur, None);
            }
            SceneAction::HighFive => {
                let partner = self.other.as_ref().filter(|o| !o.gone() && !o.leaving()).map(|o| Who::Actor(o.id));
                if partner.is_none() && live {
                    core.memory.cast.met_cursor = true;
                }
                self.feel(core, EmotionEvent::HighFive);
                for w in [Some(Who::Actor(CharacterId::Giot)), partner].into_iter().flatten() {
                    self.overlay(w, action, now, dur, None);
                }
            }
            SceneAction::Explore => {
                let work = self.monitor.work;
                let pot_x = self.pot.as_ref().map_or_else(|| pot_base(&self.monitor, core.cfg.garden.corner, self.pot_px()).x, |p| p.base.x);
                let pot_right = pot_x > work.center().x;
                let corner_x = if pot_right { work.left + 70.0 * self.scale } else { work.right - 70.0 * self.scale };
                self.trash = Some(PointF::new(corner_x, work.bottom));
                let target = PointF::new(if pot_right { corner_x + 150.0 * self.scale } else { corner_x - 150.0 * self.scale }, work.bottom);
                self.giot_walk(target, dur, Style::Walk);
            }
            SceneAction::Chase => {
                let work = self.monitor.work;
                let Some(o) = self.other.as_mut().filter(|o| !o.gone()) else { return };
                let other_from = PointF::new(o.dir.feet.x, work.bottom);
                let giot_x = self.giot.as_ref().filter(|g| !g.gone()).map_or(other_from.x, |g| g.dir.feet.x);
                // The speaker chases: Giọt after Trà Sữa, Mèo Mướp after Giọt. The one being chased runs ahead, so the lap
                // starts away from the chaser.
                let other_chases = who == Who::Actor(o.id);
                let rightward = if other_chases { giot_x >= other_from.x } else { other_from.x >= giot_x };
                let style = Style::Lap { work, rightward };
                o.driver = Driver::Motion(Motion { from: other_from, to: other_from, start_ms: now, dur_ms: dur, style });
                o.queued = None;
                let giot_from = PointF::new(giot_x, work.bottom);
                self.giot_walk(giot_from, dur, style);
                if let Some(g) = self.giot.as_mut() {
                    g.queued = None;
                }
            }
            SceneAction::Melt
            | SceneAction::Jump
            | SceneAction::Hug
            | SceneAction::Pant
            | SceneAction::Tremble
            | SceneAction::LookAround
            | SceneAction::Wave
            | SceneAction::Sit
            | SceneAction::Sleep
            | SceneAction::Stretch
            | SceneAction::Spin
            | SceneAction::Dance
            | SceneAction::Giggle
            | SceneAction::Blush
            | SceneAction::Sparkle
            | SceneAction::Clap => self.overlay(who, action, now, dur, None),
            SceneAction::Bonk
            | SceneAction::Soak
            | SceneAction::Tickle
            | SceneAction::PlaneHit
            | SceneAction::ThrowPillow
            | SceneAction::ThrowBalloon
            | SceneAction::ThrowFeather
            | SceneAction::ThrowPlane
            | SceneAction::RunOff
            | SceneAction::Dress
            | SceneAction::Selfie
            | SceneAction::Fertilize
            | SceneAction::ShowSeed
            | SceneAction::Shop
            | SceneAction::OpenPack
            | SceneAction::Carry
            | SceneAction::PotShine
            | SceneAction::Cheer
            | SceneAction::ShowFruit
            | SceneAction::ReadNote
            | SceneAction::Focus => self.start_staged(action, who, core),
        }
    }

    /// A staged action (`fx`): projectiles come from (and throws go to) the side of the work area with more room; fertilizing
    /// walks to the pot first; running off leaves through the nearest side edge.
    pub(super) fn start_staged(&mut self, action: SceneAction, who: Who, core: &mut Core) {
        let now = self.now_ms;
        let dur = fx::duration_ms(action);
        let work = self.monitor.work;
        let subject_is_giot = who == Who::Actor(CharacterId::Giot);
        let subject_feet = match who {
            Who::Actor(CharacterId::Giot) => self.giot.as_ref().filter(|g| !g.gone()).map(|g| g.dir.feet),
            Who::Actor(id) => self.other.as_ref().filter(|o| o.id == id && !o.gone()).map(|o| o.dir.feet),
            Who::Card | Who::House => None,
        };
        let Some(feet) = subject_feet else { return };
        let mut side = if feet.x > work.center().x { -1.0 } else { 1.0 };
        let (mut start, mut length, mut held) = (now, dur, None);
        match action {
            SceneAction::RunOff => {
                if !subject_is_giot {
                    self.exit_other();
                    return;
                }
                let half = self.giot.as_ref().map_or(60.0 * self.scale, |g| g.frame.as_ref().map_or(60.0 * self.scale, |f| f.rect.width() * 0.5));
                let edge_x = if feet.x < work.center().x { work.left - half } else { work.right + half };
                if let Some(g) = self.giot.as_mut().filter(|g| !g.gone()) {
                    let from = if g.upright() { g.dir.feet } else { PointF::new(g.dir.feet.x, work.bottom) };
                    g.react(Reaction::Grabbed);
                    g.overlay = None;
                    g.queued = None;
                    g.driver = Driver::Motion(Motion { from, to: PointF::new(edge_x, work.bottom), start_ms: now, dur_ms: dur, style: Style::RunOff });
                    for &(p, delay) in fx::bursts(action) {
                        g.burst(p, now + delay);
                    }
                }
                return;
            }
            SceneAction::Fertilize => {
                self.show_pot(core);
                if let Some(spot) = self.garden_spot() {
                    side = if spot.pot.center().x < spot.stand.x { -1.0 } else { 1.0 };
                    if subject_is_giot && feet.dist(spot.stand) > 8.0 * self.scale {
                        self.giot_walk(spot.stand, fx::FERTILIZE_WALK_MS, Style::Walk);
                    }
                    start = now + fx::FERTILIZE_WALK_MS;
                    length = dur - fx::FERTILIZE_WALK_MS;
                    if let Some(pot) = self.pot.as_mut() {
                        pot.sparkle_at = Some(start + 1_200);
                    }
                }
            }
            SceneAction::Carry | SceneAction::PotShine => {
                self.show_pot(core);
                if let Some(pot) = self.pot.as_mut() {
                    pot.sparkle_at = Some(now + 300);
                }
            }
            SceneAction::ShowFruit => {
                held = match &self.social {
                    Some(crate::coworker::SocialShow::Tree { fruit: Some(plant), .. }) => Some(crate::character::HeldProp::Fruit(*plant)),
                    _ => Some(crate::character::HeldProp::Fruit(core.memory.garden.plant)),
                };
            }
            _ => {}
        }
        let target = match who {
            Who::Actor(CharacterId::Giot) => self.giot.as_mut(),
            Who::Actor(id) => self.other.as_mut().filter(|o| o.id == id),
            Who::Card | Who::House => None,
        };
        if let Some(a) = target {
            a.start_staged(action, start, length, held, side);
        }
    }

    pub(super) fn overlay(&mut self, who: Who, action: SceneAction, now: u64, dur: u64, held: Option<crate::character::HeldProp>) {
        let target = match who {
            Who::Actor(CharacterId::Giot) => self.giot.as_mut(),
            Who::Actor(id) => self.other.as_mut().filter(|o| o.id == id),
            Who::Card | Who::House => None,
        };
        if let Some(a) = target {
            a.start_overlay(action, now, dur, held);
        }
    }

    /// Scripted Giọt walking (explore, chase): the entrance, if any, is dropped at its current feet.
    pub(super) fn giot_walk(&mut self, to: PointF, dur_ms: u64, style: Style) {
        let now = self.now_ms;
        if let Some(g) = self.giot.as_mut().filter(|g| !g.gone()) {
            let from = g.dir.feet;
            let floor = PointF::new(from.x, self.monitor.work.bottom);
            let start = if g.upright() { from } else { floor };
            g.react(Reaction::Grabbed);
            g.driver = Driver::Motion(Motion { from: start, to, start_ms: now, dur_ms, style });
        }
    }

    /// Giọt leaves from wherever she is: an entrance exits its way, anything else walks off with `Leave`.
    pub(super) fn giot_leave(&mut self, core: &mut Core, input: &FrameInput) {
        let answer = self.answer;
        let kind = self.kind;
        let Some(g) = self.giot.as_mut() else { return };
        let feet = g.dir.feet;
        let leave_at = match &mut g.driver {
            Driver::Script { e, mover, .. } => {
                if matches!(e.phase(), Phase::Enter | Phase::Peek | Phase::Talk) {
                    let reaction = match (answer, mover) {
                        (Some(a), Mover::Entrance(_)) => a.reaction(),
                        (_, Mover::Entrance(_)) if matches!(kind, Kind::Summon | Kind::GardenView | Kind::Demo(_)) => Reaction::Leave,
                        (_, Mover::Entrance(_)) => Reaction::TalkDone,
                        _ => Reaction::TalkDone,
                    };
                    e.react(reaction);
                }
                None
            }
            Driver::Physics(p) if p.rested => Some(feet),
            Driver::Physics(_) | Driver::Done => None,
            Driver::Motion(_) | Driver::Perform(_) => Some(feet),
        };
        if let Some(at) = leave_at {
            self.start_activity(ActivityKind::Leave, core, input, Some(at));
        }
    }

    pub(super) fn poll_react(&mut self, first: bool, t0: u64, core: &mut Core) -> bool {
        if first {
            let Some(a) = self.answer else { return true };
            let ctx = match a {
                Answer::Drank if self.result.goal_reached => Ctx::GoalReached,
                Answer::Drank => Ctx::Drank,
                Answer::Later => Ctx::Later,
                Answer::Ignored => Ctx::Ignored,
            };
            let deferred = self.tasks.iter().any(|t| matches!(t, Task::MakeUp | Task::HighFive));
            let high_five = self.tasks.iter().any(|t| matches!(t, Task::HighFive));
            let now = self.now_ms;
            if let Some(g) = self.giot.as_mut().filter(|g| !g.gone()) {
                let scripted = matches!(g.driver, Driver::Script { mover: Mover::Entrance(_), .. });
                if !deferred {
                    g.react(a.reaction());
                }
                if a == Answer::Drank && (!scripted || high_five) {
                    g.burst(Particle::Heart, now);
                    g.burst(Particle::Droplet, now);
                }
                self.say(core, CharacterId::Giot, ctx, BubbleStyle::Speech);
            }
        }
        let now = self.now_ms;
        self.transient.as_ref().is_none_or(|t| t.read_over(now)) || now.saturating_sub(t0) > REACT_WAIT_MAX_MS
    }

    pub(super) fn poll_high_five(&mut self, sub: &mut u8, input: &FrameInput, core: &mut Core) -> bool {
        match *sub {
            0 => {
                let on_stage = self.giot.as_ref().filter(|g| !g.gone()).map(|g| (g.upright() && !g.leaving(), g.dir.feet));
                match on_stage {
                    Some((true, feet)) => {
                        self.start_activity(ActivityKind::HighFiveOffer, core, input, Some(feet));
                        *sub = 2;
                    }
                    Some((false, _)) => {
                        if let (Some(g), Some(a)) = (self.giot.as_mut(), self.answer) {
                            g.react(a.reaction());
                        }
                        *sub = 1;
                    }
                    None => {
                        self.start_activity(ActivityKind::HighFiveOffer, core, input, None);
                        *sub = 2;
                    }
                }
                false
            }
            1 => {
                if self.giot.as_ref().is_none_or(|g| g.gone()) {
                    self.start_activity(ActivityKind::HighFiveOffer, core, input, None);
                    *sub = 2;
                }
                false
            }
            _ => self.giot.as_ref().is_none_or(|g| g.gone()),
        }
    }

    pub(super) fn poll_leave(&mut self, first: bool, input: &FrameInput, core: &mut Core) -> bool {
        if first {
            self.card = None;
            self.paper = None;
            self.main = None;
            self.exit_other();
        }
        let needs_leave = self.giot.as_ref().is_some_and(|g| match &g.driver {
            Driver::Script { e, .. } => matches!(e.phase(), Phase::Enter | Phase::Peek | Phase::Talk),
            Driver::Physics(p) => p.rested,
            Driver::Motion(_) | Driver::Perform(_) => true,
            Driver::Done => false,
        });
        if needs_leave {
            self.giot_leave(core, input);
        }
        let giot_gone = self.giot.as_ref().is_none_or(|g| g.gone());
        let other_gone = self.other.as_ref().is_none_or(|o| o.gone());
        let reading = self.transient.as_ref().is_some_and(|t| !t.read_over(self.now_ms));
        let done = giot_gone && other_gone && !reading;
        if done && !self.tasks.iter().any(|t| matches!(t, Task::Water { .. } | Task::Harvest | Task::Ice | Task::Goodbye)) {
            self.pot = None;
        }
        done
    }

    pub(super) fn poll_water(&mut self, sub: &mut u8, t0: u64, goodbye: bool, input: &FrameInput, core: &mut Core) -> bool {
        if *sub == 0 {
            if self.giot.as_ref().is_some_and(|g| !g.gone()) {
                return false;
            }
            self.show_pot(core);
            let from = self.result.watered_from.take().map(garden::growth_position);
            if let Some(pot) = self.pot.as_mut() {
                pot.from_growth = from;
            }
            self.water_say = if goodbye { Ctx::EndOfDay } else { Ctx::GardenWater };
            if goodbye && !self.replay {
                core.memory.today.end_of_day_done = true;
                core.save();
            }
            self.start_activity(ActivityKind::WaterGarden, core, input, None);
            *sub = 1;
            return false;
        }
        let now = self.now_ms;
        let watering = self.giot.as_ref().is_some_and(|g| matches!(g.dir.pose, crate::character::Pose::Water { .. }));
        if let Some(pot) = self.pot.as_mut() {
            if watering && pot.sparkle_at.is_none() {
                pot.sparkle_at = Some(now);
            }
        }
        let gone = self.giot.as_ref().is_none_or(|g| g.gone());
        let timeout = now.saturating_sub(t0) > GARDEN_WATER_SHOW_MS * 3;
        let reading = self.transient.as_ref().is_some_and(|t| !t.read_over(now));
        if (gone && !reading) || timeout {
            if !self.tasks.iter().any(|t| matches!(t, Task::Harvest)) {
                self.pot = None;
            }
            return true;
        }
        false
    }

    pub(super) fn poll_goodbye(&mut self, sub: &mut u8, input: &FrameInput, core: &mut Core) -> bool {
        if *sub == 0 {
            if self.giot.as_ref().is_some_and(|g| !g.gone()) {
                return false;
            }
            self.show_pot(core);
            if !self.replay {
                core.memory.today.end_of_day_done = true;
                core.save();
            }
            self.start_activity(ActivityKind::Celebrate, core, input, None);
            self.say(core, CharacterId::Giot, Ctx::EndOfDay, BubbleStyle::Speech);
            *sub = 1;
            return false;
        }
        let gone = self.giot.as_ref().is_none_or(|g| g.gone());
        let reading = self.transient.as_ref().is_some_and(|t| !t.read_over(self.now_ms));
        if gone && !reading {
            self.pot = None;
            return true;
        }
        false
    }

    /// Trip day: Cục Đá hops to the pot, says an `ice_keeper` line, waters it and leaves.
    pub(super) fn poll_ice(&mut self, sub: &mut u8, t0: &mut u64, core: &mut Core) -> bool {
        let now = self.now_ms;
        match *sub {
            0 => {
                self.card = None;
                self.show_pot(core);
                let Some(stand) = self.garden_spot().map(|g| g.stand) else { return true };
                let on_stage = self.other.as_ref().is_some_and(|o| o.id == CharacterId::CucDa && !o.gone() && !o.leaving());
                if !on_stage {
                    self.enter_other(CharacterId::CucDa, core);
                }
                if let Some(o) = self.other.as_mut() {
                    let from = if on_stage { o.dir.feet } else { PointF::new(stand.x + 300.0 * self.scale, stand.y) };
                    o.driver = Driver::Motion(Motion { from, to: stand, start_ms: now, dur_ms: 1_100, style: Style::Hop });
                }
                *sub = 1;
                false
            }
            1 => {
                if self.other.as_ref().is_some_and(|o| o.ready(now)) {
                    let pot_x = self.pot.as_ref().map(|p| p.base.x);
                    if let Some(o) = self.other.as_mut() {
                        o.facing_left = pot_x.map(|x| x < o.dir.feet.x);
                        o.start_overlay(SceneAction::Water, now, 2_200, Some(crate::character::HeldProp::WateringCan));
                    }
                    if let Some(pot) = self.pot.as_mut() {
                        pot.sparkle_at = Some(now + 600);
                    }
                    self.say(core, CharacterId::CucDa, Ctx::IceKeeper, BubbleStyle::Speech);
                    *t0 = now;
                    *sub = 2;
                }
                false
            }
            2 => {
                if now.saturating_sub(*t0) >= 2_400 {
                    if let Some(o) = self.other.as_mut() {
                        o.facing_left = None;
                    }
                    self.exit_other();
                    *sub = 3;
                }
                false
            }
            _ => {
                let gone = self.other.as_ref().is_none_or(|o| o.gone());
                let reading = self.transient.as_ref().is_some_and(|t| !t.read_over(now));
                if gone && !reading {
                    self.pot = None;
                    return true;
                }
                false
            }
        }
    }

    pub(super) fn poll_activity(&mut self, first: bool, kind: ActivityKind, input: &FrameInput, core: &mut Core) -> bool {
        if first {
            if kind == ActivityKind::WaterGarden {
                self.show_pot(core);
            }
            self.start_activity(kind, core, input, None);
            if kind == ActivityKind::Celebrate {
                let line = self.celebrate_line;
                self.say(core, CharacterId::Giot, line, BubbleStyle::Speech);
            }
            return false;
        }
        let now = self.now_ms;
        let talk_phase = self.giot.as_ref().is_some_and(|g| g.phase() == Some(Phase::Talk) && g.dir.bubble_anchor.is_some());
        if kind == ActivityKind::Stretch && talk_phase {
            match self.main.as_ref() {
                None => {
                    self.stretch_rest = self.line(core, CharacterId::Giot, Ctx::Stretch).into();
                    if let Some(text) = self.stretch_rest.pop_front() {
                        self.main = Some(Talk::new(Who::Actor(CharacterId::Giot), CharacterId::Giot, text, Vec::new(), BubbleStyle::Speech, Wait::Timed));
                    } else if let Some(g) = self.giot.as_mut() {
                        g.react(Reaction::TalkDone);
                    }
                }
                Some(m) if m.read_over(now) => {
                    if let Some(text) = self.stretch_rest.pop_front() {
                        self.main = Some(Talk::new(Who::Actor(CharacterId::Giot), CharacterId::Giot, text, Vec::new(), BubbleStyle::Speech, Wait::Timed));
                    } else {
                        self.main = None;
                        if let Some(g) = self.giot.as_mut() {
                            g.react(Reaction::TalkDone);
                        }
                    }
                }
                Some(_) => {}
            }
        }
        let gone = self.giot.as_ref().is_none_or(|g| g.gone());
        if gone && kind == ActivityKind::WaterGarden {
            self.pot = None;
        }
        gone
    }

    /// Summon and garden view: one line, then stay until `SUMMON_IDLE_HIDE_MS` pass without interaction.
    pub(super) fn poll_idle(&mut self, sub: &mut u8, ctx: Ctx, input: &FrameInput, core: &mut Core) -> bool {
        let now = self.now_ms;
        let speaker = if self.trip { CharacterId::CucDa } else { CharacterId::Giot };
        match *sub {
            0 => {
                if !self.speaker_ready(Who::Actor(speaker), core, input) {
                    return false;
                }
                if let Some(text) = self.line(core, speaker, ctx).into_iter().next() {
                    self.main = Some(Talk::new(Who::Actor(speaker), speaker, text, Vec::new(), BubbleStyle::Speech, Wait::Timed));
                }
                if self.kind == Kind::Summon && std::mem::take(&mut core.quest_new_pending) {
                    core.remark(Ctx::QuestNew, None, None);
                }
                *sub = 1;
                false
            }
            1 => {
                if self.main.as_ref().is_none_or(|m| m.read_over(now)) {
                    self.main = None;
                    self.last_touch_ms = self.last_touch_ms.max(now);
                    *sub = 2;
                }
                false
            }
            _ => {
                let gone = match speaker {
                    CharacterId::Giot => self.giot.as_ref().is_none_or(|g| g.gone()),
                    _ => self.other.as_ref().is_none_or(|o| o.gone()),
                };
                gone || now.saturating_sub(self.last_touch_ms) >= SUMMON_IDLE_HIDE_MS
            }
        }
    }

    /// One announcement line (an achievement, an egg found, a golden fruit) from Giọt where she stands, until it is read.
    pub(super) fn poll_line(&mut self, first: bool, ctx: Ctx, t0: u64, core: &mut Core) -> bool {
        let now = self.now_ms;
        if first {
            if !self.giot.as_ref().is_some_and(|g| !g.gone() && !g.leaving()) {
                return true;
            }
            self.say(core, CharacterId::Giot, ctx, BubbleStyle::Speech);
            if matches!(ctx, Ctx::AchievementNew | Ctx::EggFound | Ctx::GoldenFruit) {
                core.sound(crate::frame::SoundId::Ding);
            }
            // A new achievement or a found egg is cheered, arms up with confetti, when she stands free.
            let free = self.giot.as_ref().is_some_and(|g| g.upright() && g.overlay.is_none());
            if free && matches!(ctx, Ctx::AchievementNew | Ctx::EggFound) {
                self.start_staged(SceneAction::Cheer, Who::Actor(CharacterId::Giot), core);
            }
        }
        self.transient.as_ref().is_none_or(|t| t.read_over(now)) || now.saturating_sub(t0) > REACT_WAIT_MAX_MS
    }

    /// A random event runs like an activity: no Talk, a safety cap, its own line near the end when it speaks nothing itself.
    pub(super) fn poll_event(&mut self, first: bool, kind: EventKind, sub: &mut u8, input: &FrameInput, core: &mut Core) -> bool {
        if first {
            self.extra.event = Some(kind);
            self.giot = Some(self.new_giot(core, input, Mover::Event(kind), None));
            self.reset_interaction();
            return false;
        }
        let (phase, event_runs) = match self.giot.as_ref().map(|g| (&g.driver, g.phase())) {
            Some((Driver::Script { mover: Mover::Event(_), .. }, phase)) => (phase, true),
            Some((Driver::Done, _)) | None => (None, *sub == 0),
            Some(_) => (None, false),
        };
        if !event_runs {
            *sub = 1;
        }
        if phase == Some(Phase::Exit) && !self.event_say_rolled {
            self.event_say_rolled = true;
            if !self.event_said && core.rng.f32() < EVENT_SAY_CHANCE {
                self.say(core, CharacterId::Giot, Ctx::EventSay, BubbleStyle::Speech);
            }
        }
        let gone = self.giot.as_ref().is_none_or(|g| g.gone());
        let reading = self.transient.as_ref().is_some_and(|t| !t.read_over(self.now_ms));
        if !gone || reading {
            return false;
        }
        if *sub == 0 && !self.replay {
            core.bump(crate::achievement::Counter::EventsSeen, 1, self.now.date);
            self.stats_dirty = true;
            if kind == EventKind::ShootingStar {
                self.egg_found(EasterEgg::ShootingStar, core);
            }
            core.save();
        }
        true
    }

    /// The minigame: build the session, stand Giọt beside the area as commentator, run it frame by frame, record its end, let the last line be read.
    pub(super) fn poll_game(&mut self, sub: &mut u8, t0: &mut u64, id: GameId, input: &FrameInput, core: &mut Core) -> bool {
        let now = self.now_ms;
        match *sub {
            0 => {
                let level = core.level();
                let quiz = if id == GameId::QuizRun { self.quiz_questions(core, level) } else { Vec::new() };
                let best = core.memory.games.best(id);
                let setup = GameSetup { level, seed: core.rng.u64(..), scale: self.scale, best, quiz };
                let session = GameSession::start(id, &setup);
                let rect = game_rect(session.area(), &self.monitor, input.cursor, self.scale);
                self.extra.game = Some(id);
                self.extra.game_best = Some(best);
                self.game = Some(GameRun { session, rect, last_line_ms: 0, last_burst: None });
                self.place_commentator(rect, core);
                *sub = 1;
                false
            }
            1 => {
                if self.game.is_none() || self.game_frame(input, core) {
                    *sub = 2;
                    *t0 = now;
                }
                false
            }
            _ => {
                let reading = self.transient.as_ref().is_some_and(|t| !t.read_over(now));
                !reading || now.saturating_sub(*t0) > REACT_WAIT_MAX_MS
            }
        }
    }

    fn quiz_questions(&self, core: &mut Core, level: u8) -> Vec<crate::quiz::Question> {
        let mut pool: Vec<_> = core.quiz.questions.iter().filter(|q| q.level <= level).cloned().collect();
        core.rng.shuffle(&mut pool);
        pool.truncate(5);
        pool
    }

    /// Giọt stands on the work-area floor beside the play area, on the side facing the screen interior.
    fn place_commentator(&mut self, rect: RectF, core: &mut Core) {
        let work = self.monitor.work;
        let reach = 90.0 * self.scale;
        let area_on_right = rect.center().x > work.center().x;
        let x = if area_on_right { rect.left - reach } else { rect.right + reach };
        let spot = PointF::new(x.clamp(work.left + reach * 0.5, (work.right - reach * 0.5).max(work.left + reach * 0.5)), work.bottom);
        if self.giot.as_ref().is_some_and(|g| !g.gone()) {
            self.giot_walk(spot, 900, Style::Walk);
            return;
        }
        let from = PointF::new(if area_on_right { work.left - reach } else { work.right + reach }, work.bottom);
        let motion = Motion { from, to: spot, start_ms: self.now_ms, dur_ms: 1_200, style: Style::Walk };
        let mut giot = Actor::new(CharacterId::Giot, None, Driver::Motion(motion), from, self.now_ms, &mut core.rng);
        giot.accessories = core.worn(self.now.date);
        giot.plumpness = core.plumpness(self.now);
        giot.shiny = core.memory.today.shiny;
        self.giot = Some(giot);
        self.reset_interaction();
    }

    /// One frame of the running session; true when it ended this frame.
    fn game_frame(&mut self, input: &FrameInput, core: &mut Core) -> bool {
        let now = self.now_ms;
        let scale = self.scale;
        let Some(run) = self.game.as_mut() else { return true };
        let update = run.session.update(&GameInput::from_frame(input, run.rect, scale));
        let commentary = run.session.commentary();
        let rect = run.rect;
        let burst = commentary.burst.filter(|b| run.last_burst != Some(*b));
        run.last_burst = commentary.burst;
        let may_chatter = now.saturating_sub(run.last_line_ms) >= GAME_LINE_GAP_MS && self.transient.is_none();
        if let Some(end) = update.end {
            self.extra.game_score = Some(end.score);
        }
        let line = update.cues.iter().copied().filter(|c| !matches!(c, GameCue::Cheer | GameCue::Miss) || may_chatter).max_by_key(|c| cue_weight(*c));
        if let Some(cue) = line {
            if let Some(run) = self.game.as_mut() {
                run.last_line_ms = now;
            }
            self.say(core, CharacterId::Giot, cue.ctx(), BubbleStyle::Speech);
        }
        self.apply_commentary(commentary, burst, rect);
        match update.end {
            Some(end) => {
                self.finish_game(end, core);
                true
            }
            None => false,
        }
    }

    fn apply_commentary(&mut self, c: Commentary, burst: Option<Particle>, rect: RectF) {
        let now = self.now_ms;
        let Some(g) = self.giot.as_mut().filter(|g| !g.gone()) else { return };
        if g.ready(now) {
            g.facing_left = Some(rect.center().x < g.dir.feet.x);
        }
        g.pose_until = Some((c.pose, now, now + 150));
        g.expr_default = c.expr;
        if let Some(p) = burst {
            g.burst(p, now);
        }
    }

    /// Records the end (a quit counts as played only; only rock-paper-scissors can end `Won`, any other game wins by setting a new best), then clears the layer.
    fn finish_game(&mut self, end: GameEnd, core: &mut Core) {
        self.game = None;
        if let Some(g) = self.giot.as_mut() {
            g.expr_default = None;
            g.pose_until = None;
        }
        if self.replay {
            return;
        }
        let new_best = end.score > 0 && end.score > core.memory.games.best(end.game);
        let won = !end.quit && (end.result == GameResult::Won || (end.result == GameResult::Finished && new_best));
        core.memory.record_game(end.game, end.score, won, end.quit);
        let today = self.now.date;
        core.earn(crate::economy::EarnSource::GamePlayed, today);
        core.quest_event(crate::quests::QuestMetric::GamesPlayed, 1, today);
        if won {
            core.earn(crate::economy::EarnSource::GameWon, today);
            core.quest_event(crate::quests::QuestMetric::GamesWon, 1, today);
        }
        if !core.games_today.contains(&end.game) {
            core.games_today.push(end.game);
        }
        core.quest_set(crate::quests::QuestMetric::GamesDistinct, u32::try_from(core.games_today.len()).unwrap_or(u32::MAX), today);
        core.after_progress(today);
        core.save();
        self.stats_dirty = true;
        if !end.quit && end.result != GameResult::Lost {
            core.sound(crate::frame::SoundId::Ding);
        }
    }

    /// A lock, fullscreen app, away user or pause ends the running game as a quit.
    pub(crate) fn quit_game(&mut self, core: &mut Core) {
        let Some(run) = self.game.take() else { return };
        self.extra.game_score = Some(0);
        self.say(core, CharacterId::Giot, Ctx::GameQuit, BubbleStyle::Speech);
        self.finish_game(GameEnd { game: run.session.id(), score: 0, result: GameResult::Lost, quit: true }, core);
    }
}

fn cue_weight(cue: GameCue) -> u8 {
    match cue {
        GameCue::Best => 6,
        GameCue::Quit => 5,
        GameCue::Win | GameCue::Lose => 4,
        GameCue::Intro => 3,
        GameCue::Miss | GameCue::Cheer => 1,
    }
}

/// The play area on the stage monitor: centered near the cursor inside the work area, or flush with the taskbar side for the edge row.
pub(super) fn game_rect(area: PlayArea, monitor: &MonitorInfo, cursor: PointF, scale: f32) -> RectF {
    let work = monitor.work;
    let (w, h) = ((area.size.0 * scale).ceil().min(work.width()), (area.size.1 * scale).ceil().min(work.height()));
    let left_near = |x: f32| (x - w * 0.5).clamp(work.left, work.right - w).round();
    let top_near = |y: f32| (y - h * 0.5).clamp(work.top, work.bottom - h).round();
    let (left, top) = match (area.placement, monitor.taskbar) {
        (Placement::Interior, _) => (left_near(cursor.x), top_near(cursor.y)),
        (Placement::TaskbarEdge, Edge::Bottom) => (left_near(cursor.x), work.bottom - h),
        (Placement::TaskbarEdge, Edge::Top) => (left_near(cursor.x), work.top),
        (Placement::TaskbarEdge, Edge::Left) => (work.left, top_near(cursor.y)),
        (Placement::TaskbarEdge, Edge::Right) => (work.right - w, top_near(cursor.y)),
    };
    RectF::from_xywh(left, top, w, h)
}
