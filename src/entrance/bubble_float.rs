//! `bubble_float` entrance (relationship level 1+, weight 2): Giọt floats up from behind the taskbar inside a soap bubble that pops; the exit blows a new bubble that carries her away through the top.

use super::{random_spot, wave_pose, Anchor, Choreo, EntranceCtx, Look, PropAt, Side, SideScript, Timing};
use crate::anim::{ease_out_back, ease_out_cubic, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::render::props::Prop;
use std::f32::consts::{PI, TAU};

const TIMING: Timing = Timing { enter: 1.4, peek: 2.0, exit: 1.1 };
const SUNK: f32 = -0.8;
const FLOAT: f32 = 0.22;
const CLEARANCE: f32 = 0.7;
const POP_AT_S: f32 = 0.9;
const FALL_S: f32 = 0.4;
const LAND_S: f32 = 0.25;
const GROW_S: f32 = 0.35;
const BUBBLE_RADIUS: f32 = 86.0;
/// The bubble is centred on the body, actor heights above the feet.
const BUBBLE_RISE: f32 = 0.42;
const BOB_PERIOD_S: f32 = 1.6;

pub(super) struct Plan {
    spot: f32,
    popped: bool,
    /// Lift that puts her out of the top of the work area, actor heights.
    above: f32,
}

pub(super) fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> SideScript<Plan> {
    SideScript::new(Side::random(rng), Plan { spot: random_spot(rng), popped: false, above: ctx.monitor.work.height() / ctx.actor.1 + CLEARANCE })
}

fn floating(inward: f32, lift: f32, t: f32, grow: f32) -> Look {
    let mut look = Look::at(inward).lifted(lift).posed(Pose::Meditate { phase: (t / BOB_PERIOD_S).fract() });
    look.expr = Some(Expression::Blissful);
    look.with(PropAt::on(Prop::SoapBubble { t, radius: BUBBLE_RADIUS * grow }, Anchor::Feet).shifted(0.0, -BUBBLE_RISE))
}

impl Choreo for Plan {
    fn timing(&self) -> Timing {
        TIMING
    }

    fn spot(&self) -> f32 {
        self.spot
    }

    fn enter(&mut self, t: f32) -> Look {
        let p = progress(t, TIMING.enter);
        floating(self.spot + 0.05 * (TAU * t / BOB_PERIOD_S).sin() * (1.0 - p), lerp(SUNK, FLOAT, ease_out_cubic(p)), t, 1.0)
    }

    fn peek(&mut self, t: f32) -> Look {
        if t < POP_AT_S {
            return floating(self.spot, FLOAT + 0.02 * (TAU * t / BOB_PERIOD_S).sin(), t + TIMING.enter, 1.0);
        }
        let u = progress(t - POP_AT_S, FALL_S);
        let mut look = Look::at(self.spot).lifted(FLOAT * (1.0 - u * u)).posed(Pose::Fall);
        look.expr = Some(Expression::Startled);
        if !self.popped {
            self.popped = true;
            look.bursts.push(Particle::Bubble);
        }
        let landed = t - POP_AT_S - FALL_S;
        if landed >= 0.0 {
            look.pose = if landed > LAND_S { wave_pose(landed - LAND_S) } else { Pose::Stand };
            look.squash = 1.0 - 0.15 * (PI * progress(landed, LAND_S)).sin();
            look.expr = Some(Expression::Happy);
        }
        look
    }

    fn exit(&mut self, t: f32, rest: f32) -> Look {
        let grow = ease_out_back(progress(t, GROW_S));
        let rise = progress(t - GROW_S, TIMING.exit - GROW_S);
        floating(rest, lerp(0.0, self.above, rise * rise), t, grow.max(0.05))
    }
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::super::{create, EntranceEvent, EntranceId, Phase, Reaction};
    use crate::character::expression::Particle;
    use crate::frame::Edge;

    #[test]
    fn floats_in_a_bubble_that_pops_before_she_talks() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = create(EntranceId::BubbleFloat, &c, &mut fastrand::Rng::with_seed(5));
        let frames = full_run(e.as_mut(), &c, 0.3, Reaction::TalkDone);
        assert!(frames[0].d.feet.y > m.work.bottom, "starts behind the taskbar");
        assert!(frames.iter().filter(|f| f.phase == Phase::Enter).all(|f| f.d.props.len() == 1), "inside the bubble");
        let pops = frames.iter().flat_map(|f| &f.d.events).filter(|e| **e == EntranceEvent::Burst(Particle::Bubble)).count();
        assert_eq!(pops, 1);
        assert!(frames.iter().find(|f| f.phase == Phase::Talk).is_some_and(|f| f.d.props.is_empty()));
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_bubble_float", crate::entrance::EntranceId::BubbleFloat);
    }
}
