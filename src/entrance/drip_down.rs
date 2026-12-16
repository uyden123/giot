//! `drip_down` entrance (relationship level 1+, weight 2): Giọt is lowered from the top of the work area on a thread, lets go, drips the last stretch and lands with a splash; the exit is hauled back up the thread.

use super::{random_spot, wave_pose, Anchor, Choreo, EntranceCtx, Look, PropAt, Side, SideScript, Timing};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::render::props::{Prop, SPLASH_DURATION_S};
use std::f32::consts::PI;

const TIMING: Timing = Timing { enter: 1.25, peek: 1.7, exit: 1.1 };
/// How far above the top edge she starts, actor heights.
const CLEARANCE: f32 = 0.7;
const THREAD_S: f32 = 0.85;
const DROP_FROM: f32 = 0.35;
const LAND_S: f32 = 0.25;
const WAVE_FROM_S: f32 = 0.55;
const DANGLE_PERIOD_S: f32 = 1.0;

pub(super) struct Plan {
    spot: f32,
    /// Lift that puts her out of the top of the work area, actor heights.
    above: f32,
}

pub(super) fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> SideScript<Plan> {
    SideScript::new(Side::random(rng), Plan { spot: random_spot(rng), above: ctx.monitor.work.height() / ctx.actor.1 + CLEARANCE })
}

fn on_thread(spot: f32, lift: f32, t: f32) -> Look {
    let mut look = Look::at(spot).lifted(lift).posed(Pose::Held { swing: (t / DANGLE_PERIOD_S).fract() }).with(PropAt::on(Prop::Rope { top: Default::default() }, Anchor::Hand));
    look.squash = 1.04;
    look
}

impl Choreo for Plan {
    fn timing(&self) -> Timing {
        TIMING
    }

    fn spot(&self) -> f32 {
        self.spot
    }

    fn enter(&mut self, t: f32) -> Look {
        let mut look = if t < THREAD_S {
            on_thread(self.spot, lerp(self.above, DROP_FROM, ease_in_out(progress(t, THREAD_S))), t)
        } else {
            let u = progress(t - THREAD_S, TIMING.enter - THREAD_S);
            let mut falling = Look::at(self.spot).lifted(DROP_FROM * (1.0 - u * u)).posed(Pose::Fall);
            falling.squash = 1.0 + 0.15 * u;
            falling
        };
        look.expr = Some(Expression::Startled);
        look
    }

    fn peek(&mut self, t: f32) -> Look {
        let mut look = Look::at(self.spot);
        look.squash = 1.0 - 0.2 * (PI * progress(t, LAND_S)).sin();
        look.expr = Some(Expression::Happy);
        if t >= WAVE_FROM_S {
            look.pose = wave_pose(t - WAVE_FROM_S);
        }
        if t < SPLASH_DURATION_S {
            look = look.with(PropAt::on(Prop::Splash { t }, Anchor::Feet));
        }
        look
    }

    fn exit(&mut self, t: f32, rest: f32) -> Look {
        let p = progress(t, TIMING.exit);
        on_thread(rest, self.above * p * p, t)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::super::{create, EntranceId, Phase, Reaction};
    use crate::frame::Edge;

    #[test]
    fn comes_down_from_above_the_work_area_on_a_thread() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = create(EntranceId::DripDown, &c, &mut fastrand::Rng::with_seed(1));
        let frames = full_run(e.as_mut(), &c, 0.3, Reaction::Later);
        assert!(frames[0].d.feet.y < m.work.top, "starts above the screen");
        assert!(frames.iter().filter(|f| f.phase == Phase::Enter).any(|f| !f.d.props.is_empty()), "hangs on a thread");
        let ys: Vec<f32> = frames.iter().filter(|f| f.phase == Phase::Enter).map(|f| f.d.feet.y).collect();
        assert!(ys.windows(2).all(|p| p[1] >= p[0] - 0.01), "only ever descends");
        assert!(frames.iter().filter(|f| f.phase == Phase::Peek).any(|f| f.d.props.len() == 1), "a splash on landing");
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_drip_down", crate::entrance::EntranceId::DripDown);
    }
}
