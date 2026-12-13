//! `shy`: peeks out; when the cursor comes within `SHY_CURSOR_NEAR_LOGICAL` it startles and ducks back (`bubble_anchor: None` hides the pending bubble meanwhile), returning a few seconds later; after `SHY_MAX_RETREATS` retreats it stays and talks.

use super::{react_gesture, react_len, ActorDirective, Entrance, EntranceCtx, EntranceEvent, Phase, Reaction};
use crate::anim::{ease_in_out, ease_out_back, ease_out_cubic, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::geom::{PointF, RectF};
use crate::tuning::{SHY_CURSOR_NEAR_LOGICAL, SHY_MAX_RETREATS};
use std::f32::consts::TAU;

const ENTER_S: f32 = 0.7;
const PEEK_S: f32 = 1.8;
/// The last part of Peek, when Giọt shuffles fully out.
const POP_OUT_S: f32 = 0.5;
const EXIT_S: f32 = 0.6;
/// How far out while peeking (0 hidden .. 1 fully out): about half the body past the edge.
const HALF_OUT: f32 = 0.45;
const DUCK_S: f32 = 0.25;
const HIDE_MIN_S: f32 = 2.0;
const HIDE_SPREAD_S: f32 = 1.0;
const RETURN_S: f32 = 0.6;
const TILT_RAD: f32 = 0.15;
const TILT_PERIOD_S: f32 = 1.2;
const CLAP_S: f32 = 1.0;

pub struct Shy {
    phase: Phase,
    /// Seconds into the current phase. A retreat never pauses it: one that outlasts Peek carries on into Talk, where it hides the bubble.
    t: f32,
    from_right: bool,
    /// Seconds into the current retreat (duck, stay hidden, come back).
    retreat: Option<f32>,
    retreats: u8,
    hide_s: f32,
    /// Sampled only while a retreat can start, so a cursor already near when Giọt first peeks (it came close during Enter) startles it.
    was_near: bool,
    /// Last out amount (0 hidden .. 1 fully out), where React and Exit start from.
    amount: f32,
    from_amount: f32,
    reaction: Option<Reaction>,
    burst_pending: bool,
}

impl Shy {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Shy {
        Shy {
            phase: Phase::Enter,
            t: 0.0,
            from_right: ctx.cursor.x < ctx.monitor.work.center().x,
            retreat: None,
            retreats: 0,
            hide_s: HIDE_MIN_S + rng.f32() * HIDE_SPREAD_S,
            was_near: false,
            amount: 0.0,
            from_amount: 0.0,
            reaction: None,
            burst_pending: false,
        }
    }

    fn feet(&self, ctx: &EntranceCtx<'_>, amount: f32) -> PointF {
        let work = ctx.monitor.work;
        let w = ctx.actor.0;
        let (hidden, out) =
            if self.from_right { (work.right + 0.5 * w + 1.0, work.right - 0.75 * w) } else { (work.left - 0.5 * w - 1.0, work.left + 0.75 * w) };
        PointF::new(lerp(hidden, out, amount), work.bottom)
    }

    /// Approach is measured against the spot where Giọt stands fully out, so ducking away does not end the approach.
    fn cursor_near(&self, ctx: &EntranceCtx<'_>) -> bool {
        let (w, h) = ctx.actor;
        let feet = self.feet(ctx, 1.0);
        let spot = RectF::new(feet.x - 0.5 * w, feet.y - h, feet.x + 0.5 * w, feet.y);
        let dx = (spot.left - ctx.cursor.x).max(0.0).max(ctx.cursor.x - spot.right);
        let dy = (spot.top - ctx.cursor.y).max(0.0).max(ctx.cursor.y - spot.bottom);
        (dx * dx + dy * dy).sqrt() < SHY_CURSOR_NEAR_LOGICAL * ctx.scale
    }

    fn retreat_len(&self) -> f32 {
        DUCK_S + self.hide_s + RETURN_S
    }

    fn retreat_factor(&self, r: f32) -> f32 {
        if r < DUCK_S {
            1.0 - ease_in_out(r / DUCK_S)
        } else if r < DUCK_S + self.hide_s {
            0.0
        } else {
            ease_out_back(progress(r - DUCK_S - self.hide_s, RETURN_S))
        }
    }

    fn phase_amount(&self) -> f32 {
        let hold = PEEK_S - POP_OUT_S;
        match self.phase {
            Phase::Enter => HALF_OUT * ease_out_cubic(progress(self.t, ENTER_S)),
            Phase::Peek if self.t < hold => HALF_OUT,
            Phase::Peek => lerp(HALF_OUT, 1.0, ease_out_back(progress(self.t - hold, POP_OUT_S))),
            Phase::Talk => 1.0,
            Phase::React => lerp(self.from_amount, 1.0, ease_out_back(progress(self.t, POP_OUT_S))),
            Phase::Exit => self.from_amount * (1.0 - ease_in_out(progress(self.t, EXIT_S))),
            Phase::Done => 0.0,
        }
    }

    fn startle_on_approach(&mut self, ctx: &EntranceCtx<'_>) {
        if self.retreat.is_some() || !matches!(self.phase, Phase::Peek | Phase::Talk) {
            return;
        }
        let near = self.cursor_near(ctx);
        if near && !self.was_near && self.retreats < SHY_MAX_RETREATS {
            self.retreat = Some(0.0);
            self.retreats += 1;
        }
        self.was_near = near;
    }

    fn tick(&mut self, dt: f32) {
        if let Some(r) = self.retreat {
            let r = r + dt;
            self.retreat = (r < self.retreat_len()).then_some(r);
        }
        self.t += dt;
        let next = match self.phase {
            Phase::Enter if self.t >= ENTER_S => Phase::Peek,
            Phase::Peek if self.t >= PEEK_S => Phase::Talk,
            Phase::React if self.t >= react_len(self.reaction) => Phase::Exit,
            Phase::Exit if self.t >= EXIT_S => Phase::Done,
            _ => return,
        };
        if next == Phase::Exit {
            self.from_amount = self.amount;
        }
        self.phase = next;
        self.t = 0.0;
    }
}

impl Entrance for Shy {
    fn phase(&self) -> Phase {
        self.phase
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.startle_on_approach(ctx);
        self.tick(dt.max(0.0));

        self.amount = self.phase_amount() * self.retreat.map_or(1.0, |r| self.retreat_factor(r));
        let mut d = ActorDirective::at(self.feet(ctx, self.amount));
        d.flip_x = self.from_right;
        d.clip_in = Some(ctx.monitor.work);
        let peeking = self.phase == Phase::Peek && self.t < PEEK_S - POP_OUT_S;
        d.expr = match self.retreat {
            Some(r) if r < DUCK_S + self.hide_s => Some(Expression::Startled),
            Some(_) => Some(Expression::Shy),
            None if self.phase == Phase::Enter || peeking => Some(Expression::Curious),
            None if self.phase == Phase::Peek => Some(Expression::Shy),
            None => None,
        };
        if peeking && self.retreat.is_none() {
            d.rotation = TILT_RAD * (TAU * self.t / TILT_PERIOD_S).sin();
        }
        if self.phase == Phase::React {
            match self.reaction {
                Some(Reaction::Drank) if self.t < CLAP_S => d.pose = Pose::Clap { phase: (self.t / CLAP_S * 3.0).fract() },
                Some(Reaction::Later) => d.pose = react_gesture(self.reaction, self.t).map_or(d.pose, |(wave, _)| wave),
                _ => {}
            }
        }
        if matches!(self.phase, Phase::Talk | Phase::React) && self.retreat.is_none() {
            d.bubble_anchor = Some((ctx.body)(d.pose, d.feet).head_top);
        }
        if self.burst_pending {
            self.burst_pending = false;
            d.events.push(EntranceEvent::Burst(Particle::Heart));
        }
        d
    }

    fn react(&mut self, reaction: Reaction) {
        match reaction {
            Reaction::Grabbed => self.phase = Phase::Done,
            Reaction::Leave if !matches!(self.phase, Phase::Exit | Phase::Done) => {
                self.from_amount = self.amount;
                self.retreat = None;
                self.phase = Phase::Exit;
                self.t = 0.0;
            }
            Reaction::TalkDone | Reaction::Drank | Reaction::Later | Reaction::Ignored
                if matches!(self.phase, Phase::Enter | Phase::Peek | Phase::Talk) =>
            {
                let back_out = DUCK_S + self.hide_s;
                self.retreat = self.retreat.map(|r| r.max(back_out));
                self.from_amount = if self.retreat.is_some() { 1.0 } else { self.amount };
                self.phase = Phase::React;
                self.t = 0.0;
                self.reaction = Some(reaction);
                self.burst_pending = reaction == Reaction::Drank;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::BodyAnchors;
    use crate::frame::MonitorInfo;
    use crate::time::{Date, LocalDateTime, TimeOfDay};

    const ACTOR: (f32, f32) = (100.0, 140.0);
    const DT: f32 = 1.0 / 30.0;
    const FAR: PointF = PointF::new(1500.0, 300.0);
    /// 25 px right of the left-edge spot where Giọt stands fully out.
    const NEAR: PointF = PointF::new(150.0, 950.0);

    fn monitor() -> MonitorInfo {
        MonitorInfo::new(RectF::new(0.0, 0.0, 1920.0, 1080.0), RectF::new(0.0, 0.0, 1920.0, 1040.0), 96)
    }

    fn body(_: Pose, feet: PointF) -> BodyAnchors {
        BodyAnchors::approx(feet, ACTOR)
    }

    fn ctx(m: &MonitorInfo, cursor: PointF) -> EntranceCtx<'_> {
        let now = LocalDateTime::at(Date::new(2026, 12, 14).expect("valid date"), TimeOfDay::hm(10, 0));
        EntranceCtx {
            monitor: m,
            scale: 1.0,
            actor: ACTOR,
            cursor,
            now,
            mono_ms: 0,
            level: 1,
            foreground: None,
            windows: &[],
            tracked: None,
            platform: None,
            garden: None,
            body: &body,
        }
    }

    fn run_until(e: &mut Shy, c: &EntranceCtx<'_>, phase: Phase) -> f32 {
        let mut t = 0.0;
        while e.phase() != phase && t < 30.0 {
            e.update(c, DT);
            t += DT;
        }
        t
    }

    fn hidden(d: &ActorDirective, m: &MonitorInfo) -> bool {
        d.feet.x + ACTOR.0 * 0.5 < m.work.left
    }

    #[test]
    fn peeks_from_the_side_away_from_the_cursor_within_phase_caps() {
        let m = monitor();
        let far = ctx(&m, FAR);
        let mut e = Shy::new(&far, &mut fastrand::Rng::with_seed(2));
        assert!(!e.from_right);
        let enter_s = run_until(&mut e, &far, Phase::Peek);
        assert!(enter_s <= 1.5 + DT);
        let half = e.update(&far, DT);
        assert!(half.feet.x - ACTOR.0 * 0.5 < m.work.left && half.feet.x + ACTOR.0 * 0.5 > m.work.left, "half the body past the edge");
        assert_eq!(half.clip_in, Some(m.work));
        assert_eq!(half.bubble_anchor, None);
        let peek_s = run_until(&mut e, &far, Phase::Talk) + DT;
        assert!(peek_s <= 2.5 + DT);
        let talk = e.update(&far, DT);
        assert!(talk.feet.x - ACTOR.0 * 0.5 >= m.work.left, "fully out to talk");
        assert!(talk.bubble_anchor.is_some());
        let mirrored = Shy::new(&ctx(&m, PointF::new(100.0, 500.0)), &mut fastrand::Rng::with_seed(2));
        assert!(mirrored.from_right);
    }

    #[test]
    fn retreats_hide_the_bubble_at_most_three_times_then_it_stays() {
        let m = monitor();
        let (far, near) = (ctx(&m, FAR), ctx(&m, NEAR));
        let mut e = Shy::new(&far, &mut fastrand::Rng::with_seed(9));
        run_until(&mut e, &far, Phase::Talk);
        for n in 1..=SHY_MAX_RETREATS {
            assert!(e.update(&far, DT).bubble_anchor.is_some());
            let startled = e.update(&near, DT);
            assert_eq!(startled.bubble_anchor, None, "approach {n} hides the bubble");
            assert_eq!(startled.expr, Some(Expression::Startled));
            let gone = (0..20).map(|_| e.update(&near, DT)).last().expect("frames");
            assert!(hidden(&gone, &m), "ducked out of sight on approach {n}");
            assert_eq!(gone.bubble_anchor, None);
            let mut back = 0;
            while e.update(&near, DT).bubble_anchor.is_none() {
                back += 1;
                assert!(back < 200, "comes back within a few seconds");
            }
            assert_eq!(e.phase(), Phase::Talk);
        }
        e.update(&far, DT);
        let brave = e.update(&near, DT);
        assert!(brave.bubble_anchor.is_some() && !hidden(&brave, &m), "stays after {SHY_MAX_RETREATS} retreats");
        assert_eq!(e.retreats, SHY_MAX_RETREATS);
    }

    #[test]
    fn a_retreat_during_peek_keeps_the_peek_cap_and_hides_the_bubble_into_talk() {
        let m = monitor();
        let (far, near) = (ctx(&m, FAR), ctx(&m, NEAR));
        let mut e = Shy::new(&far, &mut fastrand::Rng::with_seed(4));
        run_until(&mut e, &far, Phase::Peek);
        let startled = e.update(&near, DT);
        assert_eq!(startled.expr, Some(Expression::Startled));
        let peek_s = DT + run_until(&mut e, &near, Phase::Talk);
        assert!(peek_s <= 2.5 + DT, "peek took {peek_s} with a retreat in it");
        assert!(e.retreat.is_some(), "Talk starts while Giọt is still hiding");
        let hiding = e.update(&near, DT);
        assert!(hidden(&hiding, &m));
        assert_eq!(hiding.bubble_anchor, None, "the question waits until Giọt is back");
        let mut back = 0;
        while e.update(&near, DT).bubble_anchor.is_none() {
            back += 1;
            assert!(back < 200, "comes back within a few seconds");
        }
        assert_eq!((e.phase(), e.retreats), (Phase::Talk, 1));
    }

    #[test]
    fn a_cursor_that_came_near_during_enter_startles_it_on_the_first_peek() {
        let m = monitor();
        let (far, near) = (ctx(&m, FAR), ctx(&m, NEAR));
        let mut e = Shy::new(&far, &mut fastrand::Rng::with_seed(3));
        e.update(&far, DT);
        run_until(&mut e, &near, Phase::Peek);
        assert_eq!(e.retreats, 0, "no retreat while still entering");
        let first_peek = e.update(&near, DT);
        assert_eq!(first_peek.expr, Some(Expression::Startled));
        assert_eq!(e.retreats, 1);
    }

    #[test]
    fn answer_during_a_retreat_brings_giot_back_then_it_leaves() {
        let m = monitor();
        let (far, near) = (ctx(&m, FAR), ctx(&m, NEAR));
        let mut e = Shy::new(&far, &mut fastrand::Rng::with_seed(6));
        run_until(&mut e, &far, Phase::Talk);
        e.update(&near, DT);
        for _ in 0..15 {
            e.update(&near, DT);
        }
        e.react(Reaction::Drank);
        assert_eq!(e.phase(), Phase::React);
        let first = e.update(&near, DT);
        assert_eq!(first.events, vec![EntranceEvent::Burst(Particle::Heart)]);
        let out = (0..30).map(|_| e.update(&near, DT)).last().expect("frames");
        assert!(!hidden(&out, &m) && out.bubble_anchor.is_some(), "back out for the reaction");
        run_until(&mut e, &near, Phase::Exit);
        let exit_s = run_until(&mut e, &near, Phase::Done);
        assert!(exit_s <= 1.2 + DT);
        let last = e.update(&near, DT);
        assert!(hidden(&last, &m));
        let mut g = Shy::new(&far, &mut fastrand::Rng::with_seed(6));
        g.react(Reaction::Grabbed);
        assert_eq!(g.phase(), Phase::Done);
    }
}
