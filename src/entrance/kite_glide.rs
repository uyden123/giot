//! `kite_glide` entrance (relationship level 3+, weight 2): Giọt glides down from the top holding a kite, lands softly, waves and lets the kite fly off; the exit grabs a new kite that lifts her away.

use super::{random_spot, wave_pose, Anchor, Choreo, EntranceCtx, Look, PropAt, Side, SideScript, Timing};
use crate::anim::{ease_in_out, ease_out_cubic, lerp, progress};
use crate::character::expression::Expression;
use crate::character::{HeldProp, Pose};
use crate::render::props::Prop;
use std::f32::consts::{PI, TAU};

const TIMING: Timing = Timing { enter: 1.4, peek: 2.0, exit: 1.1 };
const CLEARANCE: f32 = 0.6;
/// She starts this far toward the edge from her spot, actor widths.
const DRIFT: f32 = 0.9;
const SWAY_PERIOD_S: f32 = 1.1;
const SWAY_TILT: f32 = 0.12;
const DANGLE_PERIOD_S: f32 = 1.0;
const LAND_S: f32 = 0.25;
const RELEASE_AT_S: f32 = 1.0;
const FLY_S: f32 = 1.0;
const KITE_RISE: f32 = 1.8;
const KITE_DRIFT: f32 = 0.6;
const LIFT_AWAY_DRIFT: f32 = 0.3;

pub(super) struct Plan {
    spot: f32,
    /// Lift that puts her out of the top of the work area, actor heights.
    above: f32,
}

pub(super) fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> SideScript<Plan> {
    SideScript::new(Side::random(rng), Plan { spot: random_spot(rng), above: ctx.monitor.work.height() / ctx.actor.1 + CLEARANCE })
}

fn holding(look: Look, t: f32) -> Look {
    let look = Look { held: Some(HeldProp::KiteHandle), ..look };
    look.with(PropAt::on(Prop::Kite { t }, Anchor::Item))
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
        let sway = (TAU * t / SWAY_PERIOD_S).sin() * (1.0 - p);
        let mut look = Look::at(lerp(self.spot - DRIFT, self.spot, ease_in_out(p)) + 0.08 * sway).lifted(self.above * (1.0 - ease_out_cubic(p))).posed(Pose::Held { swing: (t / DANGLE_PERIOD_S).fract() });
        look.rotation = SWAY_TILT * sway;
        look.expr = Some(Expression::Elated);
        holding(look, t)
    }

    fn peek(&mut self, t: f32) -> Look {
        let mut look = Look::at(self.spot);
        look.squash = 1.0 - 0.15 * (PI * progress(t, LAND_S)).sin();
        look.expr = Some(Expression::Happy);
        let clock = t + TIMING.enter;
        if t < RELEASE_AT_S {
            return holding(look, clock);
        }
        look.pose = wave_pose(t - RELEASE_AT_S);
        let fly = progress(t - RELEASE_AT_S, FLY_S);
        look.with(PropAt::on(Prop::Kite { t: clock }, Anchor::Feet).shifted(KITE_DRIFT * fly, -0.6 - KITE_RISE * fly * fly))
    }

    fn exit(&mut self, t: f32, rest: f32) -> Look {
        let p = progress(t, TIMING.exit);
        let mut look = Look::at(rest + LIFT_AWAY_DRIFT * p).lifted(self.above * p * p).posed(Pose::Held { swing: (t / DANGLE_PERIOD_S).fract() });
        look.expr = Some(Expression::Happy);
        holding(look, t + TIMING.enter)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::super::{create, EntranceId, Phase, Reaction};
    use crate::character::HeldProp;
    use crate::frame::Edge;

    #[test]
    fn glides_down_holding_a_kite_and_lands_softly() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = create(EntranceId::KiteGlide, &c, &mut fastrand::Rng::with_seed(7));
        let frames = full_run(e.as_mut(), &c, 0.3, Reaction::Later);
        assert!(frames[0].d.feet.y < m.work.top, "starts above the screen");
        let enter: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Enter).collect();
        assert!(enter.iter().all(|f| f.d.held == Some(HeldProp::KiteHandle) && f.d.props.len() == 1));
        let steps: Vec<f32> = enter.windows(2).map(|p| p[1].d.feet.y - p[0].d.feet.y).collect();
        assert!(steps.iter().all(|s| *s >= -0.01) && steps[steps.len() - 1] < steps[0], "slows toward the landing");
        let talk = frames.iter().find(|f| f.phase == Phase::Talk).expect("talks");
        assert!(talk.d.feet.y == m.work.bottom);
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_kite_glide", crate::entrance::EntranceId::KiteGlide);
    }
}
