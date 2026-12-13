//! `hang_rope`: swings down on a rope from the top of the work area, upside down, as a damped pendulum (`anim::damped_swing`) gripped at the body's hand anchor; flips upright to leave (`Prop::Rope`, `clip_in` = work area).

use super::{body_offset, head_anchor, react_beat, rotate, ActorDirective, Entrance, EntranceCtx, Lifecycle, Phase, Reaction, Timing};
use crate::anim::{damped_swing, ease_in_out, ease_out_back, lerp, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::PI;

const TIMING: Timing = Timing { enter: 1.3, peek: 2.4, exit: 1.2 };
/// First part of Exit: the body turns upright around the grip before climbing out.
const FLIP_S: f32 = 0.45;

const SWING_AMP: f32 = 0.6;
const SWING_DAMPING: f32 = 0.7;
const SWING_PERIOD_S: f32 = 1.7;

/// Shortest rope, actor heights.
const MIN_ROPE: f32 = 0.6;
/// Gap between the work-area top and the highest body point at rest, actor heights.
const TOP_CLEAR: f32 = 0.25;
/// Out-of-sight margin above the work area, actor heights.
const HIDDEN_MARGIN: f32 = 0.15;
/// A bounce on the rope is gentler than a hop on the floor.
const BOUNCE_SCALE: f32 = 0.5;
/// The rope hangs from somewhere in the middle of the work area, as fractions of its width.
const PIVOT_MIN: f32 = 0.2;
const PIVOT_SPAN: f32 = 0.6;

pub struct HangRope {
    life: Lifecycle,
    pivot: f32,
    /// Seconds since the swing started (Peek onward).
    swing_t: f32,
    /// Descent (0 = out of sight above, 1 = full rope) at the last Enter/Peek/Talk frame.
    rest_drop: f32,
}

/// Hang-pose geometry relative to the grip (the hand anchor), unrotated, physical px.
struct Rig {
    feet: PointF,
    rope: f32,
    /// Farthest body point from the grip, plus the hiding margin.
    reach: f32,
}

impl Rig {
    fn of(ctx: &EntranceCtx<'_>) -> Rig {
        let h = ctx.actor.1;
        let hand = body_offset(ctx, Pose::Hang, |b| b.hand);
        let head_top = body_offset(ctx, Pose::Hang, |b| b.head_top);
        let feet = PointF::new(-hand.x, -hand.y);
        let head = PointF::new(head_top.x - hand.x, head_top.y - hand.y);
        let above_grip = (-feet.y.min(head.y)).max(0.0);
        Rig { feet, rope: (MIN_ROPE * h).max(above_grip + TOP_CLEAR * h), reach: feet.len().max(head.len()) + HIDDEN_MARGIN * h }
    }

    /// Rope length for a descent `drop`; negative while the grip is still above the work area.
    fn length(&self, drop: f32) -> f32 {
        lerp(-self.reach, self.rope, drop)
    }
}

impl HangRope {
    pub fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> HangRope {
        HangRope { life: Lifecycle::new(), pivot: PIVOT_MIN + rng.f32() * PIVOT_SPAN, swing_t: 0.0, rest_drop: 0.0 }
    }
}

impl Entrance for HangRope {
    fn phase(&self) -> Phase {
        self.life.phase()
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.life.tick(dt, TIMING);
        let phase = self.life.phase();
        let t = self.life.t();
        if phase != Phase::Enter {
            self.swing_t += dt.max(0.0);
        }
        let h = ctx.actor.1;
        let work = ctx.monitor.work;
        let rig = Rig::of(ctx);
        let mut theta = damped_swing(SWING_AMP, SWING_DAMPING, SWING_PERIOD_S, self.swing_t + SWING_PERIOD_S * 0.25);
        let mut flip = 0.0;
        let mut squash = 1.0;
        let mut expr = None;
        let length = match phase {
            Phase::Enter => {
                expr = self.life.tease(Expression::Happy);
                self.rest_drop = ease_out_back(progress(t, TIMING.enter));
                rig.length(self.rest_drop)
            }
            Phase::Peek | Phase::Talk => {
                if phase == Phase::Peek {
                    expr = self.life.tease(Expression::Laughing);
                }
                self.rest_drop = 1.0;
                rig.length(1.0)
            }
            Phase::React => {
                let beat = react_beat(self.life.outcome(), t);
                squash = beat.squash;
                rig.length(self.rest_drop) - beat.lift * BOUNCE_SCALE * h
            }
            Phase::Exit | Phase::Done => {
                let (turn, climb) = if phase == Phase::Done {
                    (1.0, 1.0)
                } else {
                    (ease_in_out(progress(t, FLIP_S)), ease_in_out(progress(t - FLIP_S, TIMING.exit - FLIP_S)))
                };
                flip = PI * turn;
                theta *= 1.0 - climb;
                rig.length(lerp(self.rest_drop, 0.0, climb))
            }
        };
        let top = PointF::new(work.left + self.pivot * work.width(), work.top);
        let grip = if length > 0.0 { top.offset(length * theta.sin(), length * theta.cos()) } else { top.offset(0.0, length) };
        let rotation = flip - theta;
        let feet_off = rotate(rig.feet, rotation);
        let feet = grip.offset(feet_off.x, feet_off.y);
        let props = if length > 0.0 { vec![PropSpec { prop: Prop::Rope { top }, at: grip }] } else { Vec::new() };
        let mut d = ActorDirective {
            pose: Pose::Hang,
            expr,
            rotation,
            squash,
            props,
            clip_in: Some(work),
            events: self.life.take_events(),
            ..ActorDirective::at(feet)
        };
        if self.life.speaking() {
            d.bubble_anchor = Some(head_anchor(ctx, &d));
        }
        d
    }

    fn react(&mut self, reaction: Reaction) {
        self.life.react(reaction);
    }
}

#[cfg(test)]
mod tests {
    use super::super::posed;
    use super::super::testkit::*;
    use super::*;
    use crate::frame::Edge;

    fn rope(d: &ActorDirective) -> Option<(PointF, PointF)> {
        d.props.iter().find_map(|p| match p.prop {
            Prop::Rope { top } => Some((top, p.at)),
            _ => None,
        })
    }

    #[test]
    fn the_rope_runs_from_the_work_area_top_to_the_hand() {
        for m in all_monitors() {
            let c = ctx(&m, &approx_body);
            let mut e = HangRope::new(&c, &mut fastrand::Rng::with_seed(11));
            let frames = full_run(&mut e, &c, 2.0, Reaction::Later);
            assert!(frames.iter().all(|f| f.d.clip_in == Some(m.work) && f.d.pose == Pose::Hang));
            for f in frames.iter().filter(|f| matches!(f.phase, Phase::Peek | Phase::Talk | Phase::React)) {
                let (top, at) = rope(&f.d).expect("rope while hanging");
                assert!((top.y - m.work.top).abs() < 1e-3 && top.x > m.work.left && top.x < m.work.right);
                let hand = posed(approx_body(f.d.pose, f.d.feet).hand, f.d.feet, f.d.flip_x, f.d.rotation);
                assert!(hand.dist(at) < 0.01, "gripped at the hand anchor: {hand:?} vs {at:?}");
                assert!(at.y > top.y);
            }
            let first = &frames[0].d;
            assert!(rope(first).is_none() && first.feet.y < m.work.top, "starts above the work area");
            let done = &frames.last().expect("frames").d;
            assert!(rope(done).is_none() && done.feet.y < m.work.top, "climbs back out");
        }
    }

    #[test]
    fn swings_like_a_damped_pendulum_and_flips_upright_to_leave() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = HangRope::new(&c, &mut fastrand::Rng::with_seed(2));
        let frames = full_run(&mut e, &c, 4.0, Reaction::TalkDone);
        let swing = |phase: Phase, skip_s: f32| {
            frames.iter().filter(|f| f.phase == phase).skip((skip_s / DT) as usize).map(|f| f.d.rotation.abs()).fold(0.0, f32::max)
        };
        let early = swing(Phase::Peek, 0.0);
        let late = swing(Phase::Talk, 3.0);
        assert!(early > 0.25, "swings visibly: {early}");
        assert!(late < early * 0.2, "settles: {late} vs {early}");
        let peek: Vec<f32> = frames.iter().filter(|f| f.phase == Phase::Peek).map(|f| f.d.rotation).collect();
        assert!(peek.iter().any(|r| *r > 0.1) && peek.iter().any(|r| *r < -0.1), "swings both ways");
        let exit_turn = frames.iter().filter(|f| f.phase == Phase::Exit).map(|f| f.d.rotation).fold(0.0, f32::max);
        assert!((exit_turn - PI).abs() < 0.1, "turns upright: {exit_turn}");
        assert!(frames.iter().all(|f| !f.d.flip_x));
    }
}
