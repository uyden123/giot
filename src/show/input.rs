//! What the user and the actors do to a running show: bubble clicks, gestures, entrance and physics events, the reminder's one answer and the ignore timeout.

use super::*;
use crate::achievement::Counter;
use crate::character::Pose;
use crate::easter::{self, EggKind};
use crate::physics::Support;
use crate::tuning::{GESTURE_POSE_S, KEEPY_BOUNCE_SPEED_LOGICAL, PUFF_RELAX_S, WHEEL_BURST_GAP_MS, WHEEL_POP_NOTCHES};

/// Casting each cast member's click line on its own source line keeps the speaker next to its ctx for the reachability scan.
const CAST_POKE_VOICES: [(CharacterId, Ctx); 7] = [
    (CharacterId::TraSua, Ctx::CastPoke),
    (CharacterId::CucDa, Ctx::CastPoke),
    (CharacterId::MayMe, Ctx::CastPoke),
    (CharacterId::OngMatTroi, Ctx::CastPoke),
    (CharacterId::MeoMuop, Ctx::CastPoke),
    (CharacterId::BinhGiuNhiet, Ctx::CastPoke),
    (CharacterId::HatMua, Ctx::CastPoke),
];

impl Show {
    pub(super) fn bubble_clicks(&mut self, input: &FrameInput) {
        let now = input.mono_ms;
        for ev in input.mouse.iter().filter(|e| e.layer == LayerId::Bubble && e.kind == MouseKind::LeftDown) {
            if let Some(t) = self.transient.as_mut().filter(|t| t.visible) {
                let was_typed = t.typed(now);
                if t.click(ev.pos, now) && was_typed {
                    self.transient = None;
                }
                self.touched(now);
                continue;
            }
            if let Some(m) = self.main.as_mut().filter(|m| m.visible) {
                if m.click(ev.pos, now) {
                    if let (Some(b), Some(i)) = (self.beat.as_mut(), m.chosen) {
                        b.choice = Some(i);
                    }
                    self.touched(now);
                }
            }
        }
    }

    /// Any interaction restarts the ignore timer and the summon idle timer.
    pub(super) fn touched(&mut self, now_ms: u64) {
        self.last_touch_ms = now_ms;
        if let Some(m) = self.main.as_mut() {
            if m.done_seen.is_some() {
                m.done_seen = Some(now_ms);
            }
        }
    }

    pub(super) fn giot_input(&mut self, input: &FrameInput, core: &mut Core) {
        self.home_click(input, core);
        let Some(g) = self.giot.as_ref().filter(|g| !g.gone()) else {
            self.reset_interaction();
            return;
        };
        let Some(hits) = g.frame.as_ref().map(|f| f.hits) else { return };
        let feet = g.dir.feet;
        self.interaction.set_double_click_ms(input.double_click_ms);
        let mut gestures = Vec::new();
        for ev in input.mouse.iter().filter(|e| e.layer == LayerId::Giot) {
            if ev.kind == MouseKind::LeftDown {
                self.tap_prop(ev.pos, &hits);
            }
            gestures.extend(self.interaction.feed(ev, &hits, feet, self.scale));
        }
        gestures.extend(self.interaction.observe_button(input.left_down, input.cursor, input.mono_ms));
        gestures.extend(self.interaction.observe_cursor(input.cursor, &hits, input.mono_ms));
        if let Some(body) = hits.body {
            for egg in self.easter.observe_cursor(input.cursor, input.mono_ms, body, self.scale) {
                self.egg_found(egg, core);
            }
        }
        for gesture in gestures {
            for egg in self.easter.on_gesture(&gesture, input.mono_ms) {
                self.egg_found(egg, core);
            }
            self.gesture(gesture, core, input);
        }
        self.puff_step(input);
    }

    /// A click that missed every hit region but landed on a clickable prop (soap bubble, leaf, envelope) reaches the running event.
    fn tap_prop(&mut self, at: PointF, hits: &crate::character::HitRegions) {
        if [hits.head, hits.body, hits.cup, hits.hand].into_iter().flatten().any(|r| r.contains(at)) {
            return;
        }
        let scale = self.scale;
        let Some(g) = self.giot.as_mut() else { return };
        let on_prop = g.frame.as_ref().is_some_and(|f| f.props.iter().any(|spec| spec.prop.clickable() && props::bounds(spec, scale).contains(at)));
        if on_prop {
            g.react(Reaction::Tapped { at });
        }
    }

    /// A click on a cast member voices one of its own `cast_poke` lines.
    pub(super) fn cast_input(&mut self, input: &FrameInput, core: &mut Core) {
        for ev in input.mouse.iter().filter(|e| e.layer == LayerId::Cast && e.kind == MouseKind::LeftDown) {
            let Some(o) = self.other.as_ref().filter(|o| !o.gone() && !o.leaving()) else { continue };
            if !o.frame.as_ref().and_then(|f| f.hits.bounds()).is_some_and(|b| b.contains(ev.pos)) {
                continue;
            }
            if let Some((who, ctx)) = CAST_POKE_VOICES.into_iter().find(|(who, _)| *who == o.id) {
                self.touched(input.mono_ms);
                self.say_if_free(core, who, ctx);
            }
        }
    }

    /// A transient line only when none is up (chatty reactions never stack or cut each other off).
    pub(super) fn say_if_free(&mut self, core: &mut Core, who: CharacterId, ctx: Ctx) {
        if self.transient.is_none() {
            self.say(core, who, ctx, BubbleStyle::Speech);
        }
    }

    /// Adds to a lifetime counter (never in a replay or demo) and marks the achievements and count eggs for a check.
    pub(super) fn bump(&mut self, core: &mut Core, counter: Counter, n: u32) {
        if !self.replay {
            core.bump(counter, n, self.now.date);
            self.stats_dirty = true;
        }
    }

    /// Records the achievements `earned` now has that the collection lacks, unlocks their rewards and queues the announcement.
    pub(super) fn check_achievements(&mut self, core: &mut Core) {
        if self.replay {
            return;
        }
        let counters = core.memory.collection.counters;
        for egg in easter::counted(counters.pokes, counters.wheel_notches, core.memory.cups.total) {
            self.egg_found(egg, core);
        }
        let mut any = false;
        for a in achievement::earned(&core.memory, &core.cfg.schedule) {
            if core.memory.record_achievement(a) {
                any = true;
                core.earn(crate::economy::EarnSource::Achievement, self.now.date);
                if let Some(reward) = a.reward() {
                    core.memory.unlock_accessory(reward);
                }
            }
        }
        if any {
            core.after_progress(self.now.date);
            core.save();
            self.announce_pending = true;
        }
    }

    /// A gesture, count or rare egg was found: a first find plays its scene after this show (the show leaves first), a repeat is a sparkle.
    pub(super) fn egg_found(&mut self, egg: EasterEgg, core: &mut Core) {
        if self.replay || core.is_trip_day(self.now.date) {
            return;
        }
        if !core.memory.collection.eggs.contains(&egg) {
            core.queue_egg(egg);
        } else if egg.kind() == EggKind::Gesture {
            let now = self.now_ms;
            if let Some(g) = self.giot.as_mut().filter(|g| !g.gone()) {
                g.burst(Particle::Sparkle, now);
            }
            self.overlay(Who::Actor(CharacterId::Giot), SceneAction::Sparkle, now, 1_000, None);
        }
    }

    /// The egg's scene finished: stored in the collection, announced with the secrets found so far.
    pub(super) fn egg_recorded(&mut self, egg: EasterEgg, core: &mut Core) {
        if core.memory.record_egg(egg) {
            core.earn(crate::economy::EarnSource::EggFound, self.now.date);
        }
        core.quest_event(crate::quests::QuestMetric::EggsFound, 1, self.now.date);
        core.after_progress(self.now.date);
        core.save();
        self.stats_dirty = true;
        self.lines_after_scene.push(Ctx::EggFound);
    }

    /// Plant, pot, pests, friends and weeds of the pot on screen: answers every `GardenEvent` with its counter and line.
    pub(super) fn garden_step(&mut self, input: &FrameInput, core: &mut Core) {
        let Some(base) = self.pot.as_ref().map(|p| p.base) else { return };
        let px = self.pot_px();
        let Some(view) = self.pot.as_ref().map(|p| self.pot_view_of(p, core)) else { return };
        let idle = matches!(self.run.as_ref().map(|r| &r.task), Some(Task::Idle(_)));
        let work_h = self.monitor.work.height();
        self.garden_play.set_giant(core.memory.garden.giant_position(), work_h);
        let events = self.garden_play.update(&GardenInput {
            dt: input.dt,
            mono_ms: input.mono_ms,
            mouse: &input.mouse,
            cursor: input.cursor,
            base,
            scale: px,
            plant: view.plant,
            growth: view.growth,
            fruit: pot_art::fruit_rect_giant(&view, base, px, work_h),
            idle,
        });
        for event in events {
            self.touched(input.mono_ms);
            match event {
                GardenEvent::Rubbed => {
                    self.bump(core, Counter::PlantTouches, 1);
                    self.say_if_free(core, CharacterId::Giot, Ctx::PlantRub);
                }
                GardenEvent::PotClicked => self.say_if_free(core, CharacterId::Giot, Ctx::PotRustle),
                GardenEvent::PestFlicked => {
                    self.bump(core, Counter::PestsFlicked, 1);
                    self.bump(core, Counter::PlantTouches, 1);
                    self.say_if_free(core, CharacterId::Giot, Ctx::PestFlick);
                }
                GardenEvent::FriendWelcomed(_) => {
                    self.bump(core, Counter::FriendsMet, 1);
                    self.say_if_free(core, CharacterId::Giot, Ctx::FriendVisit);
                }
                GardenEvent::WeedPulled => {
                    self.bump(core, Counter::WeedsPulled, 1);
                    self.say_if_free(core, CharacterId::Giot, Ctx::WeedPull);
                }
                GardenEvent::FriendShooed(_) => {}
            }
        }
    }

    /// Giọt is free for a gesture pose: on stage, upright, not in the air or already posing.
    fn can_pose(&self) -> bool {
        self.giot.as_ref().is_some_and(|g| !g.gone() && g.upright() && g.pose_until.is_none() && !matches!(g.driver, Driver::Physics(_)))
    }

    fn force_pose(&mut self, pose: Pose, ms: u64) {
        let now = self.now_ms;
        if let Some(g) = self.giot.as_mut() {
            g.pose_until = Some((pose, now, now + ms));
        }
    }

    /// A click on Giọt while she flies after a throw bounces her back up.
    fn keepy_bounce(&mut self) -> bool {
        let up = KEEPY_BOUNCE_SPEED_LOGICAL * self.scale;
        let Some(Driver::Physics(p)) = self.giot.as_mut().map(|g| &mut g.driver) else { return false };
        if p.held || p.rested || p.body.support != Support::Air {
            return false;
        }
        p.body.vel = PointF::new(p.body.vel.x * 0.5, -up);
        true
    }

    /// Each wheel notch puffs Giọt up; a whole burst of them pops her back to normal.
    fn wheel(&mut self, notches: i32, core: &mut Core, now: u64) {
        self.bump(core, Counter::WheelNotches, notches.unsigned_abs());
        if !self.giot.as_ref().is_some_and(|g| !g.gone() && g.upright()) {
            return;
        }
        let puff = self.puff.get_or_insert(Puff { amount: 0.0, burst: 0, last_ms: now, said: false });
        if now.saturating_sub(puff.last_ms) > WHEEL_BURST_GAP_MS {
            puff.burst = 0;
        }
        puff.burst += notches.max(0);
        puff.last_ms = now;
        puff.amount = (puff.amount + notches as f32 / WHEEL_POP_NOTCHES as f32).clamp(-0.3, 1.0);
        let (popped, first_puff) = (puff.burst >= WHEEL_POP_NOTCHES, !puff.said && puff.amount > 0.2);
        puff.said |= first_puff;
        if popped {
            self.puff = None;
            if let Some(g) = self.giot.as_mut() {
                g.pose_until = None;
                g.burst(Particle::Sparkle, now);
                g.start_overlay(SceneAction::Jump, now, 800, None);
            }
            core.sound(crate::frame::SoundId::Pop);
            self.say(core, CharacterId::Giot, Ctx::PuffPop, BubbleStyle::Speech);
        } else if first_puff {
            self.say_if_free(core, CharacterId::Giot, Ctx::Puff);
        }
    }

    /// The balloon deflates when the wheel rests; the forced pose is refreshed every frame while it lasts.
    fn puff_step(&mut self, input: &FrameInput) {
        let now = input.mono_ms;
        let Some(puff) = self.puff.as_mut() else { return };
        if now.saturating_sub(puff.last_ms) > WHEEL_BURST_GAP_MS {
            let step = input.dt / PUFF_RELAX_S;
            puff.amount = if puff.amount > 0.0 { (puff.amount - step).max(0.0) } else { (puff.amount + step).min(0.0) };
        }
        let amount = puff.amount;
        if amount.abs() < 0.02 {
            self.puff = None;
            return;
        }
        if let Some(g) = self.giot.as_mut().filter(|g| g.pose_until.is_none_or(|(pose, ..)| matches!(pose, Pose::Puff { .. }))) {
            g.pose_until = Some((Pose::Puff { amount }, now, now + 150));
        }
    }

    fn orbit(&mut self, core: &mut Core, now: u64) {
        let dizzy = core.rng.bool();
        if self.can_pose() {
            if dizzy {
                self.force_pose(Pose::Dizzy { phase: 0.0 }, (GESTURE_POSE_S * 2_000.0) as u64);
            } else if let Some(g) = self.giot.as_mut() {
                g.burst(Particle::Heart, now);
            }
        }
        self.say_if_free(core, CharacterId::Giot, Ctx::Orbit);
    }

    pub(super) fn feel(&mut self, core: &mut Core, ev: EmotionEvent) -> bool {
        if self.replay {
            return false;
        }
        let out = core.feel(ev, self.now, self.now_ms);
        out.made_up
    }

    pub(super) fn gesture(&mut self, gesture: Gesture, core: &mut Core, input: &FrameInput) {
        let now = input.mono_ms;
        self.touched(now);
        let level = core.level();
        match gesture {
            Gesture::Click(Region::Cup) => self.cup_drink(core),
            Gesture::Click(region @ (Region::Head | Region::Body)) => {
                if self.keepy_bounce() {
                    self.say_if_free(core, CharacterId::Giot, Ctx::Keepy);
                } else if let Some(g) = self.giot.as_mut() {
                    g.react(Reaction::Clicked(region));
                }
            }
            Gesture::Click(Region::Hand) => {
                if let Some(g) = self.giot.as_mut().filter(|g| matches!(g.driver, Driver::Script { mover: Mover::HideSeek, .. })) {
                    g.react(Reaction::Clicked(Region::Hand));
                }
            }
            Gesture::PetStroke { .. } => {}
            Gesture::RightClick => {
                if self.question_waiting() {
                    self.choose(ChoiceEffect::Later);
                }
            }
            Gesture::Petted => {
                self.bump(core, Counter::Pets, 1);
                let made_up = self.feel(core, EmotionEvent::Pet);
                if !self.replay {
                    core.pet(self.now.date);
                }
                if made_up && !self.made_up_played {
                    self.make_up_in_place(core, now);
                } else {
                    self.say(core, CharacterId::Giot, Ctx::Pet, BubbleStyle::Speech);
                }
            }
            Gesture::PetTooLong => {
                self.feel(core, EmotionEvent::PetTooLong);
                self.say(core, CharacterId::Giot, Ctx::PetTooLong, BubbleStyle::Speech);
            }
            Gesture::Poke { streak } => {
                self.bump(core, Counter::Pokes, 1);
                self.feel(core, EmotionEvent::Poked);
                if let Some(Driver::Physics(p)) = self.giot.as_mut().map(|g| &mut g.driver) {
                    p.body.impulse_squash(0.25);
                } else if let Some(g) = self.giot.as_mut() {
                    g.start_overlay(SceneAction::Pant, now, 400, None);
                }
                if streak == 1 && self.transient.is_none() {
                    self.say(core, CharacterId::Giot, Ctx::Poke, BubbleStyle::Speech);
                }
            }
            Gesture::PokeSulk => {
                if unlocked(Feature::Sulk, level) {
                    self.feel(core, EmotionEvent::PokeSulk);
                    self.say(core, CharacterId::Giot, Ctx::PokeSulk, BubbleStyle::Speech);
                } else {
                    self.feel(core, EmotionEvent::Poked);
                    self.say(core, CharacterId::Giot, Ctx::Poke, BubbleStyle::Speech);
                }
            }
            Gesture::PokeSplit => {
                self.feel(core, EmotionEvent::PokeSplit);
                self.say(core, CharacterId::Giot, Ctx::PokeSplit, BubbleStyle::Speech);
                if let Some(g) = self.giot.as_mut() {
                    g.pose_until = Some((crate::character::Pose::Split { phase: 0.0 }, now, now + crate::tuning::POKE_SPLIT_PLAY_MS));
                }
            }
            Gesture::DragStart => {
                self.feel(core, EmotionEvent::Dragged);
                self.say(core, CharacterId::Giot, Ctx::Drag, BubbleStyle::Speech);
                self.thrown = false;
                if let Some(g) = self.giot.as_mut() {
                    g.react(Reaction::Grabbed);
                    let mut body = crate::physics::Body::new(g.dir.feet);
                    body.hold(g.dir.feet);
                    g.driver = Driver::Physics(actor::Phys { body, held: true, rested: false, splat_until: 0, stand_t: 0.0, stand_seed: 0, ride: None });
                    g.overlay = None;
                }
            }
            Gesture::Drag { feet } => {
                if let Some(Driver::Physics(p)) = self.giot.as_mut().map(|g| &mut g.driver) {
                    p.body.hold(feet);
                    p.held = true;
                }
            }
            Gesture::Release { vel, thrown } => {
                if let Some(Driver::Physics(p)) = self.giot.as_mut().map(|g| &mut g.driver) {
                    p.body.release(vel);
                    p.held = false;
                    p.rested = false;
                }
                self.thrown = thrown;
                if thrown {
                    self.bump(core, Counter::Throws, 1);
                    self.feel(core, EmotionEvent::Thrown);
                    let ctx = if unlocked(Feature::ThrowFun, level) { Ctx::ThrowFun } else { Ctx::ThrowScared };
                    self.say(core, CharacterId::Giot, ctx, BubbleStyle::Speech);
                }
            }
            Gesture::Shake => {
                self.feel(core, EmotionEvent::Shaken);
                self.say(core, CharacterId::Giot, Ctx::Shake, BubbleStyle::Speech);
            }
            Gesture::DoubleClick(_) => {
                self.bump(core, Counter::DoubleClicks, 1);
                if self.can_pose() {
                    let pose = if core.rng.bool() { Pose::Spin { phase: 0.0 } } else { Pose::Backflip { phase: 0.0 } };
                    self.force_pose(pose, (GESTURE_POSE_S * 1_000.0) as u64);
                }
                self.say_if_free(core, CharacterId::Giot, Ctx::DoubleClick);
            }
            Gesture::Wheel { notches } => self.wheel(notches, core, now),
            Gesture::Tickle => {
                self.bump(core, Counter::Tickles, 1);
                if self.can_pose() {
                    self.force_pose(Pose::Giggle { phase: 0.0 }, 1_500);
                }
                self.say_if_free(core, CharacterId::Giot, Ctx::Tickle);
            }
            Gesture::Linger { .. } => {
                if self.can_pose() {
                    if let Some(g) = self.giot.as_mut() {
                        g.start_overlay(SceneAction::Blush, now, 1_500, None);
                    }
                }
                self.say_if_free(core, CharacterId::Giot, Ctx::Linger);
            }
            Gesture::Orbit { .. } => self.orbit(core, now),
            Gesture::TripleClick(_) => self.fun(core, now, 1, Ctx::TripleClick, true, |s| {
                s.force_pose(Pose::Backflip { phase: 0.0 }, 1_000);
                s.giot_burst(Particle::Confetti, now);
            }),
            Gesture::Hold { .. } => self.fun(core, now, 1, Ctx::HoldSqueeze, true, |s| {
                s.force_pose(Pose::Puff { amount: 0.8 }, 900);
                s.giot_burst(Particle::Heart, now);
            }),
            Gesture::Flick { .. } => self.fun(core, now, 2, Ctx::Flick, true, |s| {
                if let Some(g) = s.giot.as_mut() {
                    g.start_overlay(SceneAction::Jump, now, 800, None);
                }
                s.giot_burst(Particle::Exclaim, now);
            }),
            Gesture::CupLinger { .. } => self.fun(core, now, 1, Ctx::CupLinger, true, |s| {
                s.force_pose(Pose::Drink { phase: 0.0 }, 1_300);
                s.giot_burst(Particle::Sparkle, now);
            }),
            Gesture::SlowStroke => self.fun(core, now, 2, Ctx::SlowStroke, true, |s| {
                s.force_pose(Pose::Stretch { phase: 0.0 }, 1_800);
                s.giot_burst(Particle::Heart, now);
            }),
            Gesture::DoubleRightClick => self.fun(core, now, 2, Ctx::DoubleRightClick, true, |s| {
                s.force_pose(Pose::Spin { phase: 0.0 }, 900);
                s.giot_burst(Particle::Sparkle, now);
            }),
            Gesture::RightHold { .. } => self.fun(core, now, 2, Ctx::RightHold, true, |s| {
                s.force_pose(Pose::Wave { phase: 0.0 }, 1_200);
                s.giot_burst(Particle::Question, now);
            }),
            Gesture::DragCircle { .. } => self.fun(core, now, 3, Ctx::DragCircle, false, |s| s.giot_burst(Particle::Stars, now)),
            Gesture::VerticalShake => self.fun(core, now, 3, Ctx::VerticalShake, false, |s| {
                if let Some(Driver::Physics(p)) = s.giot.as_mut().map(|g| &mut g.driver) {
                    p.body.impulse_squash(0.4);
                }
                s.giot_burst(Particle::Exclaim, now);
            }),
            Gesture::HeadRest { .. } => self.fun(core, now, 2, Ctx::HeadRest, true, |s| {
                if let Some(g) = s.giot.as_mut() {
                    g.start_overlay(SceneAction::Blush, now, 1_500, None);
                }
                s.giot_burst(Particle::Heart, now);
            }),
            Gesture::HandTouch => {
                if let Some(g) = self.giot.as_mut() {
                    if let Driver::Script { e, mover: Mover::Activity(ActivityKind::HighFiveOffer), started_ms, .. } = &mut g.driver {
                        e.react(Reaction::HandTouched { elapsed_ms: now.saturating_sub(*started_ms) });
                    }
                }
            }
        }
    }

    /// One of the ten 0.2.0 gestures: from `min_level` on it counts for the quests, plays its reaction (`needs_pose`: only while she is free to pose) and says its own line.
    fn fun(&mut self, core: &mut Core, _now: u64, min_level: u8, ctx: Ctx, needs_pose: bool, react: impl FnOnce(&mut Show)) {
        if core.level() < min_level {
            return;
        }
        self.bump(core, Counter::FunGestures, 1);
        if !needs_pose || self.can_pose() {
            react(self);
        }
        self.say_if_free(core, CharacterId::Giot, ctx);
    }

    fn giot_burst(&mut self, particle: Particle, now: u64) {
        if let Some(g) = self.giot.as_mut() {
            g.burst(particle, now);
        }
    }

    pub(super) fn question_waiting(&self) -> bool {
        self.beat.as_ref().is_some_and(|b| b.started && b.beat.choices.iter().any(|(_, e)| matches!(e, Some(ChoiceEffect::Later))))
            && self.main.as_ref().is_some_and(|m| m.visible && m.wait == Wait::Choice)
    }

    /// The make-up beat said on the spot: the line and a hop.
    fn make_up_in_place(&mut self, core: &mut Core, now_ms: u64) {
        self.made_up_played = true;
        self.say(core, CharacterId::Giot, Ctx::MakeUp, BubbleStyle::Speech);
        if let Some(g) = self.giot.as_mut() {
            g.start_overlay(SceneAction::Jump, now_ms, 800, None);
        }
    }

    /// Clicking the cup: the waiting question's [Uống rồi!], else a drink outside a reminder.
    pub(super) fn cup_drink(&mut self, core: &mut Core) {
        if self.question_waiting() {
            self.choose(ChoiceEffect::Drink);
            return;
        }
        if self.replay || self.answer.is_some() && self.kind == Kind::Reminder {
            return;
        }
        if self.kind == Kind::Reminder {
            self.answer_now(Answer::Drank, core);
            return;
        }
        let made_up = core.drink(self.now, self.now_ms).made_up && !self.made_up_played;
        self.stats_dirty = true;
        if let Some(g) = self.giot.as_mut() {
            g.burst(Particle::Heart, self.now_ms);
        }
        if made_up {
            self.make_up_in_place(core, self.now_ms);
        } else {
            self.say(core, CharacterId::Giot, Ctx::Drank, BubbleStyle::Speech);
        }
    }

    /// Picks the button of the current beat whose effect is `effect` (cup click, right click).
    pub(super) fn choose(&mut self, effect: ChoiceEffect) {
        let Some(b) = self.beat.as_mut() else { return };
        if let Some(i) = b.beat.choices.iter().position(|(_, e)| e.as_ref() == Some(&effect)) {
            b.choice = Some(i);
            if let Some(m) = self.main.as_mut() {
                m.chosen = Some(i);
            }
        }
    }

    /// Menu "Uống rồi!" while a reminder is on screen and unanswered: that reminder's [Uống rồi!].
    pub(crate) fn answer_drink_from_menu(&mut self, core: &mut Core, now: LocalDateTime, mono_ms: u64) -> bool {
        if self.kind != Kind::Reminder || self.answer.is_some() {
            return false;
        }
        self.now = now;
        self.now_ms = mono_ms;
        self.answer_now(Answer::Drank, core);
        true
    }

    /// A cup counted from the menu while another kind of show runs: Giọt, if on stage, cheers in place (hearts and the `drank` line).
    pub(crate) fn cheer_menu_drink(&mut self, core: &mut Core, goal_reached: bool, made_up: bool) {
        self.stats_dirty = true;
        let now = self.now_ms;
        let Some(g) = self.giot.as_mut().filter(|g| !g.gone() && !g.leaving()) else { return };
        g.burst(Particle::Heart, now);
        if made_up && !self.made_up_played {
            self.make_up_in_place(core, now);
            return;
        }
        let ctx = if goal_reached { Ctx::GoalReached } else { Ctx::Drank };
        self.say(core, CharacterId::Giot, ctx, BubbleStyle::Speech);
    }

    /// Answers the reminder and drops the rest of its script (cup click outside the question, menu, ignore).
    pub(super) fn answer_now(&mut self, a: Answer, core: &mut Core) {
        self.answer(a, core);
        self.abandon_script();
        let after = std::mem::take(&mut self.after);
        for t in after.into_iter().rev() {
            self.tasks.push_front(t);
        }
    }

    pub(super) fn abandon_script(&mut self) {
        self.beat = None;
        self.main = None;
        self.paper = None;
        if matches!(self.run.as_ref().map(|r| &r.task), Some(Task::Script { .. } | Task::Idle(_) | Task::Paper(_))) {
            self.run = None;
        }
        self.tasks.retain(|t| !matches!(t, Task::Script { .. } | Task::Leave));
        self.tasks.push_back(Task::Leave);
    }

    /// Pause from the menu: the reminder gets `Leave` and no answer callback; a running game ends as a quit.
    pub(crate) fn leave_unanswered(&mut self, core: &mut Core) {
        self.quit_game(core);
        self.beat = None;
        self.main = None;
        self.run = None;
        self.tasks.clear();
        self.after.clear();
        self.tasks.push_back(Task::Leave);
        if let Some(g) = self.giot.as_mut() {
            g.react(Reaction::Leave);
        }
    }

    /// Exactly one answer per shown reminder, then the tasks that follow it (§ Show/director/scene contract 4/5, 3).
    pub(super) fn answer(&mut self, a: Answer, core: &mut Core) {
        if self.answer.is_some() {
            return;
        }
        self.answer = Some(a);
        let live = !self.replay;
        if live {
            match a {
                Answer::Drank => {
                    self.result = core.drink(self.now, self.now_ms);
                    self.stats_dirty = true;
                }
                Answer::Later => core.later(self.now, self.now_ms),
                Answer::Ignored => core.ignored(self.now, self.now_ms, !self.trip),
            }
        }
        let mut after = VecDeque::new();
        if self.trip {
            if a == Answer::Drank {
                after.push_back(Task::Ice);
            }
            after.push_back(Task::Leave);
            self.after = after;
            return;
        }
        after.push_back(Task::React);
        let high_five = live && a != Answer::Ignored && core.director.high_five_after_answer(core.level());
        match a {
            Answer::Drank => {
                if self.result.made_up && !self.made_up_played {
                    after.push_back(Task::MakeUp);
                }
                if high_five {
                    after.push_back(Task::HighFive);
                }
                after.push_back(Task::Leave);
                self.after = after;
                let (goodbye, harvest) = (self.result.goodbye, self.result.harvest_ready);
                self.queue_after_drink(core, goodbye, harvest);
                return;
            }
            Answer::Later => {
                if high_five {
                    after.push_back(Task::HighFive);
                }
                after.push_back(Task::Leave);
            }
            Answer::Ignored => {
                after.push_back(Task::Leave);
                if live && self.flagged_goodbye && !core.memory.today.end_of_day_done {
                    after.push_back(Task::Goodbye);
                }
            }
        }
        self.after = after;
    }

    /// Post-drink watering, harvest and goodbye, appended to `after` for answers and to `tasks` otherwise.
    pub(super) fn queue_after_drink(&mut self, core: &Core, goodbye: bool, harvest: bool) {
        let target = if self.answer.is_some() { &mut self.after } else { &mut self.tasks };
        if core.cfg.garden.enabled {
            target.push_back(Task::Water { goodbye });
            if harvest {
                target.push_back(Task::Harvest);
            }
        } else if goodbye {
            target.push_back(Task::Goodbye);
        }
    }

    pub(super) fn check_ignore(&mut self, core: &mut Core) {
        let ignore_ms = u64::from(core.cfg.behavior.ignore_timeout_seconds) * 1000;
        let Some(m) = self.main.as_ref() else { return };
        if !(m.visible && m.waiting()) || m.done_seen.is_none_or(|seen| self.now_ms.saturating_sub(seen) < ignore_ms) {
            return;
        }
        if self.kind == Kind::Reminder && self.answer.is_none() {
            self.answer_now(Answer::Ignored, core);
        } else {
            self.abandon_script();
            self.after.clear();
            self.tasks.retain(|t| matches!(t, Task::Leave));
        }
    }

    pub(super) fn drive(&mut self, input: &FrameInput, core: &mut Core) {
        let level = core.level();
        if let Some(g) = self.giot.as_mut() {
            g.plumpness = core.plumpness(self.now);
            g.shiny = core.memory.today.shiny;
        }
        let mut giot = self.giot.take();
        let mut other = self.other.take();
        let (mut entrance_events, mut physics_events) = (Vec::new(), Vec::new());
        {
            let env = self.env(input, level);
            if let Some(g) = giot.as_mut() {
                (entrance_events, physics_events) = g.drive(&*core.giot, &env);
            }
            if let Some(o) = other.as_mut() {
                o.drive(&*core.giot, &env);
            }
        }
        self.giot = giot;
        self.other = other;
        for ev in entrance_events {
            self.entrance_event(ev, core);
        }
        let rested = physics_events.iter().any(|e| matches!(e, PhysicsEvent::Rested));
        for ev in physics_events {
            self.physics_event(ev, core);
        }
        // Only a talking script or the summon idle keeps a landed Giọt on stage; anything else walks off from there.
        if rested && !matches!(self.run.as_ref().map(|r| &r.task), Some(Task::Script { .. } | Task::Idle(_))) {
            self.giot_leave(core, input);
        }
        let now = self.now_ms;
        if let Some(g) = self.giot.as_mut() {
            if let Driver::Script { limit_ms: Some(limit), started_ms, .. } = g.driver {
                if now.saturating_sub(started_ms) > limit {
                    g.react(Reaction::Leave);
                }
            }
        }
    }

    pub(super) fn entrance_event(&mut self, ev: EntranceEvent, core: &mut Core) {
        match ev {
            EntranceEvent::Say { ctx, style } => {
                if ctx == Ctx::EventSay {
                    self.event_said = true;
                }
                let ctx = match ctx {
                    Ctx::GardenWater if self.kind == Kind::Ambient => return,
                    Ctx::GardenWater => self.water_say,
                    other => other,
                };
                self.say(core, CharacterId::Giot, ctx, style);
            }
            EntranceEvent::Emotion(e) => {
                self.feel(core, e);
                if matches!(e, EmotionEvent::HighFive | EmotionEvent::HighFiveHug) && !self.replay {
                    core.memory.cast.met_cursor = true;
                }
            }
            EntranceEvent::Burst(p) => {
                if let Some(g) = self.giot.as_mut() {
                    g.burst(p, self.now_ms);
                }
            }
            EntranceEvent::HandOffToPhysics { .. } => self.reset_interaction(),
            EntranceEvent::Outcome(o) => {
                if !self.replay {
                    core.hide_result(matches!(o, HideOutcome::Found { .. }), self.now.date);
                    self.stats_dirty = true;
                }
            }
        }
    }

    pub(super) fn physics_event(&mut self, ev: PhysicsEvent, core: &mut Core) {
        match ev {
            PhysicsEvent::Landed { high: true, .. } => {
                self.feel(core, EmotionEvent::DroppedHigh);
                self.say(core, CharacterId::Giot, Ctx::DropHigh, BubbleStyle::Speech);
                if let Some(g) = self.giot.as_mut() {
                    g.extra_props.push((Prop::Splash { t: 0.0 }, g.dir.feet, self.now_ms));
                }
            }
            PhysicsEvent::Landed { high: false, .. } if !self.thrown => {
                self.feel(core, EmotionEvent::Dropped);
            }
            PhysicsEvent::Rested if self.thrown => {
                let Some(feet) = self.giot.as_ref().map(|g| g.dir.feet) else { return };
                let trash = self.trash.map(|at| props::bounds(&PropSpec { prop: Prop::TrashBin { lid: 0.0 }, at }, self.scale));
                let pot = self.pot.as_ref().map(|p| pot_art::bounds(p.base, self.pot_px()));
                if let Some(egg) = self.easter.on_landed(feet, trash, pot) {
                    self.egg_found(egg, core);
                }
            }
            _ => {}
        }
    }
}
