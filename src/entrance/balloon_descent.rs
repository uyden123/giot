//! `balloon_descent` entrance (relationship level 2+, weight 2). Floats down from the top of the screen holding a balloon (`Prop::Balloon`, `Pose::Held`), lands softly, lets the balloon go and it flies away; the exit takes the balloon back up.
//! The shared lifecycle and `react_len` come from `entrance/mod.rs`; Enter and Peek last at most 1.5 s and 2.5 s, Exit at most 1.2 s (§ Entrance contract).

use super::{head_anchor, hop, posed, react_beat, ActorDirective, Entrance, EntranceCtx, Lifecycle, Phase, Reaction, Timing};
use crate::anim::{ease_in_out, ease_out_cubic, lerp, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::{PI, TAU};

const TIMING: Timing = Timing { enter: 1.4, peek: 2.2, exit: 1.2 };

/// Feet height above the work-area top while out of sight, actor heights.
const HIDDEN: f32 = 1.4;
const SWAY_X: f32 = 0.12;
const SWAY_TILT: f32 = 0.1;
const SWAY_PERIOD_S: f32 = 1.3;
const DANGLE_PERIOD_S: f32 = 1.0;
const LAND_S: f32 = 0.25;
const LAND_SQUASH: f32 = 0.15;
/// Seconds into Peek when the balloon is let go, and how long it takes to leave the screen.
const RELEASE_S: f32 = 0.5;
const FLY_S: f32 = 1.2;
const WAVE_START_S: f32 = 0.7;
const HOP_START_S: f32 = 1.5;
/// A balloon drifts this far sideways (actor widths) while it rises out of the top.
const FLY_DRIFT: f32 = 0.8;
/// The replacement balloon drops in over this long at the start of Exit, then lifts her away.
const FETCH_S: f32 = 0.3;
const LIFT_FROM_S: f32 = 0.2;
const BALLOON_BOB_S: f32 = 1.6;

pub struct BalloonDescent {
    life: Lifecycle,
    /// Where she comes down, 0..1 across the work area.
    spot: f32,
    hue: u8,
    clock: f32,
}

impl BalloonDescent {
    pub fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> BalloonDescent {
        BalloonDescent { life: Lifecycle::new(), spot: 0.25 + 0.5 * rng.f32(), hue: rng.u8(0..6), clock: 0.0 }
    }
}

impl Entrance for BalloonDescent {
    fn phase(&self) -> Phase {
        self.life.phase()
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.life.tick(dt, TIMING);
        self.clock += dt.max(0.0);
        let phase = self.life.phase();
        let t = self.life.t();
        let (w, h) = ctx.actor;
        let work = ctx.monitor.work;
        let (floor, hidden_y) = (work.bottom, work.top - HIDDEN * h);
        let x0 = work.left + self.spot * work.width();
        let dangle = Pose::Held { swing: (self.clock / DANGLE_PERIOD_S).fract() };
        let holding = Pose::Wave { phase: 0.25 };
        let mut expr = None;
        let mut pose = Pose::Stand;
        let mut squash = 1.0;
        let mut rotation = 0.0;
        let mut feet = PointF::new(x0, floor);
        let mut balloon: Option<Balloon> = None;
        match phase {
            Phase::Enter => {
                expr = self.life.tease(Expression::Elated);
                let p = progress(t, TIMING.enter);
                let sway = (TAU * t / SWAY_PERIOD_S).sin() * (1.0 - p);
                feet = PointF::new(x0 + SWAY_X * w * sway, lerp(hidden_y, floor, ease_out_cubic(p)));
                (pose, rotation) = (dangle, SWAY_TILT * sway);
                balloon = Some(Balloon::Held);
            }
            Phase::Peek => {
                expr = self.life.tease(Expression::Happy);
                squash = 1.0 - LAND_SQUASH * (PI * progress(t, LAND_S)).sin();
                pose = holding;
                if t >= WAVE_START_S {
                    pose = Pose::Wave { phase: ((t - WAVE_START_S) / super::WAVE_CYCLE_S).fract() };
                }
                if t >= HOP_START_S {
                    let beat = hop(t - HOP_START_S, 0.4, 0.12);
                    (pose, squash, feet.y) = (beat.pose.unwrap_or(Pose::Stand), beat.squash, floor - beat.lift * h);
                }
                balloon = Some(if t < RELEASE_S { Balloon::Held } else { Balloon::Flying(progress(t - RELEASE_S, FLY_S)) });
            }
            Phase::Talk => {}
            Phase::React => {
                let beat = react_beat(self.life.outcome(), t);
                (pose, squash, feet.y) = (beat.pose.unwrap_or(Pose::Stand), beat.squash, floor - beat.lift * h);
            }
            Phase::Exit | Phase::Done => {
                let p = if phase == Phase::Done { 1.0 } else { progress(t - LIFT_FROM_S, TIMING.exit - LIFT_FROM_S) };
                feet.y = lerp(floor, hidden_y, p * p);
                pose = dangle;
                balloon = Some(Balloon::Fetched(progress(t, FETCH_S)));
            }
        }
        let mut d = ActorDirective {
            pose,
            expr,
            rotation,
            squash,
            clip_in: Some(work),
            events: self.life.take_events(),
            ..ActorDirective::at(feet)
        };
        if let Some(balloon) = balloon.filter(|_| phase != Phase::Done) {
            let hand = posed((ctx.body)(d.pose, d.feet).hand, d.feet, d.flip_x, d.rotation);
            let at = match balloon {
                Balloon::Held => hand,
                Balloon::Flying(p) => PointF::new(hand.x + FLY_DRIFT * w * (TAU * 0.5 * p).sin() * p, lerp(hand.y, work.top - h, p * p)),
                Balloon::Fetched(p) => hand.offset(0.0, -(1.0 - ease_in_out(p)) * (hand.y - work.top + h)),
            };
            d.props.push(PropSpec { prop: Prop::Balloon { t: self.clock / BALLOON_BOB_S, hue: self.hue }, at });
        }
        if self.life.speaking() {
            d.bubble_anchor = Some(head_anchor(ctx, &d));
        }
        d
    }

    fn react(&mut self, reaction: Reaction) {
        self.life.react(reaction);
    }
}

/// Where the balloon is relative to her hand.
#[derive(Clone, Copy, Debug)]
enum Balloon {
    Held,
    /// Let go, 0..1 along its flight away.
    Flying(f32),
    /// A new one dropping into her hand, 0..1.
    Fetched(f32),
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::*;
    use crate::frame::Edge;

    fn balloon(d: &ActorDirective) -> Option<PointF> {
        d.props.iter().find_map(|p| matches!(p.prop, Prop::Balloon { .. }).then_some(p.at))
    }

    #[test]
    fn floats_down_holding_the_balloon_by_the_hand_then_lets_it_fly_away() {
        for m in all_monitors() {
            let c = ctx(&m, &approx_body);
            let mut e = BalloonDescent::new(&c, &mut fastrand::Rng::with_seed(6));
            let frames = full_run(&mut e, &c, 1.0, Reaction::TalkDone);
            assert!(frames[0].d.feet.y < m.work.top, "starts above the screen");
            let enter: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Enter).collect();
            assert!(enter.windows(2).all(|w| w[1].d.feet.y >= w[0].d.feet.y - 1e-3), "only goes down");
            for f in &enter {
                assert!(matches!(f.d.pose, Pose::Held { .. }) && f.d.clip_in == Some(m.work));
                let hand = super::posed(approx_body(f.d.pose, f.d.feet).hand, f.d.feet, f.d.flip_x, f.d.rotation);
                assert!(balloon(&f.d).is_some_and(|b| b.dist(hand) < 0.01), "the string ends in her hand");
            }
            let peek: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Peek).collect();
            assert!((peek[0].d.feet.y - m.work.bottom).abs() < 1e-3, "lands on the floor");
            assert!(peek.iter().take(10).any(|f| f.d.squash < 0.95), "lands softly with a squash");
            let held = peek.iter().take_while(|f| balloon(&f.d).is_some_and(|b| b.y > f.d.feet.y - ACTOR.1)).count();
            assert!(held > 5, "holds it a moment first");
            let last_peek = balloon(&peek.last().expect("peek").d).expect("still flying");
            assert!(last_peek.y < m.work.top - 0.5 * ACTOR.1, "the balloon has left the screen: {last_peek:?}");
            let talk = frames.iter().find(|f| f.phase == Phase::Talk).expect("talks");
            assert!(balloon(&talk.d).is_none() && talk.d.pose == Pose::Stand);
        }
    }

    #[test]
    fn exits_with_a_fresh_balloon_up_and_out_of_the_top() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = BalloonDescent::new(&c, &mut fastrand::Rng::with_seed(2));
        let frames = full_run(&mut e, &c, 0.5, Reaction::Later);
        let exit: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Exit).collect();
        assert!(exit.iter().all(|f| balloon(&f.d).is_some()) && exit.iter().all(|f| matches!(f.d.pose, Pose::Held { .. })));
        assert!(exit.windows(2).all(|w| w[1].d.feet.y <= w[0].d.feet.y + 1e-3), "only goes up");
        let last = &frames.last().expect("frames").d;
        assert!(last.feet.y < m.work.top && last.props.is_empty());
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_balloon_descent", crate::entrance::EntranceId::BalloonDescent);
    }
}
