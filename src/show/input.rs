//! What the user and the actors do to a running show: bubble clicks, gestures, entrance and physics events, the reminder's one answer and the ignore timeout.

use super::*;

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
        let Some(g) = self.giot.as_ref().filter(|g| !g.gone()) else {
            self.interaction.reset();
            return;
        };
        let Some(hits) = g.frame.as_ref().map(|f| f.hits) else { return };
        let feet = g.dir.feet;
        let mut gestures = Vec::new();
        for ev in input.mouse.iter().filter(|e| e.layer == LayerId::Giot) {
            gestures.extend(self.interaction.feed(ev, &hits, feet, self.scale));
        }
        gestures.extend(self.interaction.observe_button(input.left_down, input.cursor, input.mono_ms));
        gestures.extend(self.interaction.observe_cursor(input.cursor, &hits, input.mono_ms));
        for gesture in gestures {
            self.gesture(gesture, core, input);
        }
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
                if let Some(g) = self.giot.as_mut() {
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
                    self.feel(core, EmotionEvent::Thrown);
                    let ctx = if unlocked(Feature::ThrowFun, level) { Ctx::ThrowFun } else { Ctx::ThrowScared };
                    self.say(core, CharacterId::Giot, ctx, BubbleStyle::Speech);
                }
            }
            Gesture::Shake => {
                self.feel(core, EmotionEvent::Shaken);
                self.say(core, CharacterId::Giot, Ctx::Shake, BubbleStyle::Speech);
            }
            Gesture::HandTouch => {
                if let Some(g) = self.giot.as_mut() {
                    if let Driver::Script { e, mover: Mover::Activity(ActivityKind::HighFiveOffer), started_ms, .. } = &mut g.driver {
                        e.react(Reaction::HandTouched { elapsed_ms: now.saturating_sub(*started_ms) });
                    }
                }
            }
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
        if matches!(self.run.as_ref().map(|r| &r.task), Some(Task::Script { .. }) | Some(Task::Idle(_))) {
            self.run = None;
        }
        self.tasks.retain(|t| !matches!(t, Task::Script { .. } | Task::Leave));
        self.tasks.push_back(Task::Leave);
    }

    /// Pause from the menu: the reminder gets `Leave` and no answer callback.
    pub(crate) fn leave_unanswered(&mut self) {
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
                Answer::Drank => self.result = core.drink(self.now, self.now_ms),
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
            EntranceEvent::HandOffToPhysics { .. } => self.interaction.reset(),
            EntranceEvent::Outcome(o) => {
                if !self.replay {
                    core.hide_result(matches!(o, HideOutcome::Found { .. }), self.now.date);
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
            _ => {}
        }
    }
}
