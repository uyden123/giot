//! `wave_corner`: in a top corner a small hand pokes out and waves first, then the head peeks out (`clip_in` = work area).

use super::{
    body_offset, head_anchor, react_beat, wave_pose, ActorDirective, Beat, Entrance, EntranceCtx, Lifecycle, Phase, Reaction, Side, Timing,
};
use crate::anim::{ease_in_out, ease_out_back, ease_out_cubic, lerp, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::geom::PointF;
use std::f32::consts::PI;

const TIMING: Timing = Timing { enter: 1.5, peek: 2.2, exit: 0.9 };

// Enter beats, seconds.
const HAND_IN_S: f32 = 0.4;
const HEAD_START: f32 = 1.1;

// Peek beats, seconds.
const HELLO_END: f32 = 0.7;
const TILT_END: f32 = 1.5;
const TILT: f32 = 0.15;

/// Feet in from the edge while the head peeks out, actor widths.
const HEAD_OUT: f32 = 0.12;
/// How far the raised hand reaches past the edge during the first wave, actor widths.
const HAND_SHOWN: f32 = 0.2;
/// Room above the head for the raised hand, actor heights.
const TOP_GAP: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    inward: f32,
    lean: f32,
}

pub struct WaveCorner {
    life: Lifecycle,
    side: Side,
    /// Last Enter/Peek/Talk spot; React and Exit start from it.
    rest: Spot,
}

impl WaveCorner {
    pub fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> WaveCorner {
        WaveCorner { life: Lifecycle::new(), side: Side::random(rng), rest: Spot { inward: -1.0, lean: 0.0 } }
    }
}

/// Spot, pose and expression of the Enter script: the hand pokes out, waves, then the head follows.
fn enter(t: f32, hand_out: f32, hidden: f32) -> (Spot, Pose, Expression) {
    let inward = if t < HAND_IN_S {
        lerp(hidden, hand_out, ease_out_cubic(t / HAND_IN_S))
    } else if t < HEAD_START {
        hand_out
    } else {
        lerp(hand_out, HEAD_OUT, ease_out_back(progress(t - HEAD_START, TIMING.enter - HEAD_START)))
    };
    (Spot { inward, lean: 0.0 }, wave_pose(t - HAND_IN_S), Expression::Happy)
}

/// With the head out: wave hello, tilt the head curiously, then smile.
fn tease(t: f32) -> (Spot, Pose, Expression) {
    if t < HELLO_END {
        (Spot { inward: HEAD_OUT, lean: 0.0 }, wave_pose(t), Expression::Happy)
    } else if t < TILT_END {
        let lean = TILT * (PI * progress(t - HELLO_END, TILT_END - HELLO_END)).sin();
        (Spot { inward: HEAD_OUT, lean }, Pose::Stand, Expression::Curious)
    } else {
        (Spot { inward: HEAD_OUT, lean: 0.0 }, Pose::Stand, Expression::Happy)
    }
}

impl Entrance for WaveCorner {
    fn phase(&self) -> Phase {
        self.life.phase()
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.life.tick(dt, TIMING);
        let phase = self.life.phase();
        let t = self.life.t();
        let (w, h) = ctx.actor;
        let work = ctx.monitor.work;
        let hand_dx = body_offset(ctx, Pose::Wave { phase: 0.0 }, |b| b.hand).x;
        let hand_out = HAND_SHOWN - hand_dx.abs() / w;
        let hidden = (hand_out - HAND_SHOWN - 0.15).min(-0.7);
        let mut pose = Pose::Stand;
        let mut expr = None;
        let (spot, beat) = match phase {
            Phase::Enter | Phase::Peek => {
                let (spot, p, e) = if phase == Phase::Enter { enter(t, hand_out, hidden) } else { tease(t) };
                pose = p;
                expr = self.life.tease(e);
                (spot, Beat::REST)
            }
            Phase::Talk => (Spot { inward: HEAD_OUT, lean: 0.0 }, Beat::REST),
            Phase::React => (self.rest, react_beat(self.life.outcome(), t)),
            Phase::Exit | Phase::Done => {
                let p = if phase == Phase::Done { 1.0 } else { ease_in_out(progress(t, TIMING.exit)) };
                (Spot { inward: lerp(self.rest.inward, hidden, p), lean: self.rest.lean * (1.0 - p) }, Beat::REST)
            }
        };
        if matches!(phase, Phase::Enter | Phase::Peek | Phase::Talk) {
            self.rest = spot;
        }
        let feet = PointF::new(self.side.feet_x(&work, spot.inward, w), work.top + (1.0 + TOP_GAP - beat.lift) * h);
        let mut d = ActorDirective {
            pose: beat.pose.unwrap_or(pose),
            expr,
            rotation: self.side.inward() * spot.lean,
            squash: beat.squash,
            flip_x: self.side.flip_toward_inside(hand_dx),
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
    use crate::character::BodyAnchors;

    fn screen(d: &ActorDirective, point: fn(&BodyAnchors) -> PointF) -> PointF {
        posed(point(&approx_body(d.pose, d.feet)), d.feet, d.flip_x, d.rotation)
    }

    #[test]
    fn the_hand_waves_before_the_head_peeks_out_of_a_top_corner() {
        for m in all_monitors() {
            let c = ctx(&m, &approx_body);
            for seed in 0..6 {
                let mut e = WaveCorner::new(&c, &mut fastrand::Rng::with_seed(seed));
                let frames = full_run(&mut e, &c, 1.0, Reaction::Ignored);
                assert!(frames.iter().all(|f| f.d.clip_in == Some(m.work)));
                assert!(!m.work.contains(screen(&frames[0].d, |b| b.hand)), "starts hidden");

                let waving: Vec<&ActorDirective> = frames
                    .iter()
                    .filter(|f| f.phase == Phase::Enter)
                    .map(|f| &f.d)
                    .filter(|d| m.work.contains(screen(d, |b| b.hand)) && !m.work.contains(screen(d, |b| b.eyes)))
                    .collect();
                assert!(waving.len() as f32 * DT > 0.5, "hand alone for a while on {:?}", m.taskbar);
                assert!(waving.iter().all(|d| matches!(d.pose, Pose::Wave { .. })));
                let phases: Vec<f32> =
                    waving.iter().filter_map(|d| if let Pose::Wave { phase } = d.pose { Some(phase) } else { None }).collect();
                assert!(phases.windows(2).any(|p| p[1] < p[0]), "waves more than once");

                let talk = frames.iter().find(|f| f.phase == Phase::Talk).map(|f| f.d.clone()).expect("talks");
                assert!(m.work.contains(screen(&talk, |b| b.eyes)), "head out in Talk");
                let top_gap = screen(&talk, |b| b.head_top).y - m.work.top;
                assert!(top_gap > 0.0 && top_gap < 0.5 * ACTOR.1, "in a top corner: {top_gap}");
                let corner_gap = (talk.feet.x - m.work.left).min(m.work.right - talk.feet.x);
                assert!(corner_gap < 0.5 * ACTOR.0, "against a side edge: {corner_gap}");
                assert!(!m.work.contains(screen(&frames.last().expect("frames").d, |b| b.hand)), "gone at Done");
            }
        }
    }
}
