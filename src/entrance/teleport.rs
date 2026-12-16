//! `teleport` entrance (relationship level 2+, weight 2). A puddle (`Prop::Puddle`) spreads on the work-area floor, rises into Giọt (`rise` 0..1) with a ripple, and the exit sinks back into it.
//! The shared lifecycle and `react_len` come from `entrance/mod.rs`; Enter and Peek last at most 1.5 s and 2.5 s, Exit at most 1.2 s (§ Entrance contract).

use super::{head_anchor, react_beat, ActorDirective, Beat, Entrance, EntranceCtx, EntranceEvent, Lifecycle, Phase, Reaction, Timing};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::{PI, TAU};

const TIMING: Timing = Timing { enter: 1.2, peek: 1.6, exit: 1.0 };

/// How far below the floor Giọt waits inside the puddle, actor heights (hidden by `clip_in`).
const SUNK: f32 = 0.3;
const SURFACE_AT_S: f32 = 0.3;
const REGROUP_FROM_S: f32 = 0.15;
const REGROUP_S: f32 = 1.05;
/// The puddle prop lingers this long into Peek, then is gone.
const RIPPLE_S: f32 = 0.6;
const SINK_FROM_S: f32 = 0.45;
const SINK_S: f32 = 0.45;
const MELT_S: f32 = 0.7;
/// Puddle pose from here on counts as whole again.
const WHOLE: f32 = 0.97;
const SPOT_MIN: f32 = 0.25;
const SPOT_SPAN: f32 = 0.5;
const SHAKE_DECAY: f32 = 3.0;
const SHAKE_SQUASH: f32 = 0.08;

/// Where Giọt is in the puddle: how far below the floor (actor heights) and how whole.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Gather {
    sunk: f32,
    regroup: f32,
}

pub struct Teleport {
    life: Lifecycle,
    /// Position of the puddle across the work area, 0..1.
    spot: f32,
    flip: bool,
    rest: Gather,
    sparkled: bool,
}

impl Teleport {
    pub fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Teleport {
        Teleport {
            life: Lifecycle::new(),
            spot: SPOT_MIN + SPOT_SPAN * rng.f32(),
            flip: rng.bool(),
            rest: Gather { sunk: SUNK, regroup: 0.0 },
            sparkled: false,
        }
    }
}

impl Entrance for Teleport {
    fn phase(&self) -> Phase {
        self.life.phase()
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.life.tick(dt, TIMING);
        let phase = self.life.phase();
        let t = self.life.t();
        let h = ctx.actor.1;
        let work = ctx.monitor.work;
        let floor = work.bottom;
        let mut expr = None;
        let mut squash = 1.0;
        let mut lift = 0.0;
        let mut rise = 0.0;
        let mut events = self.life.take_events();
        let gather = match phase {
            Phase::Enter => {
                expr = self.life.tease(Expression::Curious);
                rise = ease_in_out(progress(t - SURFACE_AT_S, TIMING.enter - SURFACE_AT_S));
                Gather { sunk: SUNK * (1.0 - ease_in_out(progress(t, SURFACE_AT_S))), regroup: ease_in_out(progress(t - REGROUP_FROM_S, REGROUP_S)) }
            }
            Phase::Peek => {
                expr = self.life.tease(Expression::Elated);
                rise = 1.0 - ease_in_out(progress(t, RIPPLE_S));
                squash = 1.0 + SHAKE_SQUASH * (-SHAKE_DECAY * t).exp() * (TAU * 4.0 * t).sin();
                if !std::mem::replace(&mut self.sparkled, true) {
                    events.push(EntranceEvent::Burst(Particle::Sparkle));
                }
                Gather { sunk: 0.0, regroup: 1.0 }
            }
            Phase::Talk => Gather { sunk: 0.0, regroup: 1.0 },
            Phase::React => {
                let beat = react_beat(self.life.outcome(), t);
                (squash, lift) = (beat.squash, beat.lift);
                self.rest
            }
            Phase::Exit | Phase::Done => {
                let p = if phase == Phase::Done { 1.0 } else { progress(t, TIMING.exit) };
                rise = (PI * p).sin().max(0.0);
                Gather {
                    sunk: lerp(self.rest.sunk, SUNK, ease_in_out(progress(t - SINK_FROM_S, SINK_S))).max(if phase == Phase::Done { SUNK } else { 0.0 }),
                    regroup: self.rest.regroup * (1.0 - ease_in_out(progress(t, MELT_S))),
                }
            }
        };
        if matches!(phase, Phase::Enter | Phase::Peek | Phase::Talk) {
            self.rest = gather;
        }
        let x = work.left + self.spot * work.width();
        let pose = if gather.regroup < WHOLE { Pose::Puddle { regroup: gather.regroup } } else { Pose::Stand };
        let props = if rise > 0.01 { vec![PropSpec { prop: Prop::Puddle { rise }, at: PointF::new(x, floor) }] } else { Vec::new() };
        let beat = Beat { lift, squash, pose: Some(pose) };
        let mut d = ActorDirective {
            pose: beat.pose.unwrap_or(Pose::Stand),
            expr,
            squash: beat.squash,
            flip_x: self.flip,
            props,
            clip_in: Some(work),
            events,
            ..ActorDirective::at(PointF::new(x, floor + (gather.sunk - beat.lift) * h))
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
    use super::super::testkit::*;
    use super::*;
    use crate::frame::Edge;

    fn puddle_rise(d: &ActorDirective) -> Option<f32> {
        d.props.iter().find_map(|p| match p.prop {
            Prop::Puddle { rise } => Some(rise),
            _ => None,
        })
    }

    #[test]
    fn rises_out_of_a_puddle_on_the_floor_and_sinks_back_into_it() {
        for m in all_monitors() {
            let c = ctx(&m, &approx_body);
            let mut e = Teleport::new(&c, &mut fastrand::Rng::with_seed(4));
            let frames = full_run(&mut e, &c, 1.0, Reaction::Later);
            let first = &frames[0].d;
            assert!(first.feet.y > m.work.bottom && matches!(first.pose, Pose::Puddle { regroup } if regroup < 0.05), "starts sunk in the puddle");
            assert!(frames.iter().all(|f| f.d.clip_in == Some(m.work)), "the floor hides what is sunk");
            let enter: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Enter).collect();
            assert!(enter.windows(2).all(|w| w[1].d.feet.y <= w[0].d.feet.y + 1e-3), "rises monotonically");
            let regroups: Vec<f32> = enter.iter().filter_map(|f| if let Pose::Puddle { regroup } = f.d.pose { Some(regroup) } else { None }).collect();
            assert!(regroups.windows(2).all(|w| w[1] >= w[0]) && regroups.last().is_some_and(|r| *r > 0.9), "regathers: {regroups:?}");
            assert!(enter.iter().skip((SURFACE_AT_S / DT) as usize + 2).all(|f| puddle_rise(&f.d).is_some()), "the puddle shows while she rises");
            let talk = frames.iter().find(|f| f.phase == Phase::Talk).expect("talks");
            assert!((talk.d.feet.y - m.work.bottom).abs() < 1e-3 && talk.d.pose == Pose::Stand && puddle_rise(&talk.d).is_none());
            let peek_rise: Vec<f32> = frames.iter().filter(|f| f.phase == Phase::Peek).filter_map(|f| puddle_rise(&f.d)).collect();
            assert!(peek_rise.windows(2).all(|w| w[1] <= w[0]) && peek_rise.len() < (TIMING.peek / DT) as usize, "the puddle drains and goes");
            let last = &frames.last().expect("frames").d;
            assert!(last.feet.y >= m.work.bottom + SUNK * ACTOR.1 - 1e-3, "sunk out of sight at Done");
            let exit: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Exit).collect();
            assert!(exit.iter().any(|f| puddle_rise(&f.d).is_some_and(|r| r > 0.5)), "the puddle rises to take her back");
            assert!(exit.iter().any(|f| matches!(f.d.pose, Pose::Puddle { .. })));
        }
    }

    #[test]
    fn the_puddle_is_where_giot_stands_and_inside_the_floor_span() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        for seed in 0..10 {
            let mut e = Teleport::new(&c, &mut fastrand::Rng::with_seed(seed));
            let frames = full_run(&mut e, &c, 0.5, Reaction::TalkDone);
            for f in &frames {
                if let Some(p) = f.d.props.first() {
                    assert!((p.at.x - f.d.feet.x).abs() < 1e-3 && (p.at.y - m.work.bottom).abs() < 1e-3);
                }
                assert!(f.d.feet.x > m.work.left && f.d.feet.x < m.work.right);
            }
        }
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_teleport", crate::entrance::EntranceId::Teleport);
    }
}
