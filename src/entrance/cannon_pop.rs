//! `cannon_pop` entrance (relationship level 3+, weight 2): a small cannon at the edge shoots Giọt across the work area with confetti; she lands, waves, and on the way out dives back into the barrel.

use super::{random_spot, wave_pose, Anchor, Choreo, EntranceCtx, Look, PropAt, Side, SideScript, Timing, HIDDEN};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::render::props::Prop;
use std::f32::consts::{PI, TAU};

const TIMING: Timing = Timing { enter: 1.1, peek: 2.0, exit: 1.0 };
/// Cannon centre in from the edge (actor widths) and its muzzle: widths in from the edge, heights above the floor.
const CANNON_AT: f32 = 0.55;
const MUZZLE: (f32, f32) = (0.85, 0.4);
const LOAD_S: f32 = 0.3;
const FLIGHT_S: f32 = 0.8;
const ARC_PEAK: f32 = 0.55;
const LAND_S: f32 = 0.3;
const WAVE_FROM_S: f32 = 0.6;
const DIVE_S: f32 = 0.7;
const DIVE_ARC: f32 = 0.3;
const DIVE_SQUASH: f32 = 0.5;

pub(super) struct Plan {
    side: Side,
    spot: f32,
    shots: u8,
}

pub(super) fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> SideScript<Plan> {
    let side = Side::random(rng);
    SideScript::new(side, Plan { side, spot: random_spot(rng) + 0.4, shots: 0 })
}

impl Plan {
    /// Adds the cannon standing on the floor, `fired` seconds after the shot (negative while loaded).
    fn cannon(&self, look: Look, fired: f32) -> Look {
        let (dx, dy) = (CANNON_AT - look.inward, look.lift);
        look.with(PropAt::on(Prop::Cannon { dir: self.side.inward(), fired }, Anchor::Feet).shifted(dx, dy))
    }
}

impl Choreo for Plan {
    fn timing(&self) -> Timing {
        TIMING
    }

    fn spot(&self) -> f32 {
        self.spot
    }

    fn enter(&mut self, t: f32) -> Look {
        if t < LOAD_S {
            return self.cannon(Look::at(HIDDEN), -1.0);
        }
        let u = progress(t - LOAD_S, FLIGHT_S);
        let mut look = Look::at(lerp(MUZZLE.0, self.spot, u)).lifted(lerp(MUZZLE.1, 0.0, u) + ARC_PEAK * 4.0 * u * (1.0 - u)).posed(Pose::Jump);
        look.rotation = TAU * u;
        look.expr = Some(Expression::Startled);
        if self.shots == 0 {
            self.shots = 1;
            look.bursts.push(Particle::Confetti);
        }
        self.cannon(look, t - LOAD_S)
    }

    fn peek(&mut self, t: f32) -> Look {
        let mut look = Look::at(self.spot);
        look.squash = 1.0 - 0.18 * (PI * progress(t, LAND_S)).sin();
        look.expr = Some(Expression::Elated);
        if t >= WAVE_FROM_S {
            look.pose = wave_pose(t - WAVE_FROM_S);
        }
        if self.shots == 1 {
            self.shots = 2;
            look.bursts.extend([Particle::Dust, Particle::Confetti]);
        }
        self.cannon(look, FLIGHT_S + t)
    }

    fn exit(&mut self, t: f32, rest: f32) -> Look {
        if t >= DIVE_S {
            return self.cannon(Look::at(HIDDEN), t - DIVE_S);
        }
        let u = progress(t, DIVE_S);
        let mut look = Look::at(lerp(rest, MUZZLE.0, ease_in_out(u))).lifted(lerp(0.0, MUZZLE.1, u * u) + DIVE_ARC * 4.0 * u * (1.0 - u)).posed(Pose::Jump);
        look.squash = 1.0 - DIVE_SQUASH * u * u;
        look.rotation = -TAU * u;
        look.away = true;
        self.cannon(look, -1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::super::{create, EntranceEvent, EntranceId, Phase, Reaction};
    use crate::character::expression::Particle;
    use crate::frame::Edge;
    use crate::render::props::Prop;

    #[test]
    fn shot_from_the_cannon_with_confetti_and_lands_at_her_spot() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = create(EntranceId::CannonPop, &c, &mut fastrand::Rng::with_seed(4));
        let frames = full_run(e.as_mut(), &c, 0.3, Reaction::TalkDone);
        assert!(frames.iter().all(|f| f.phase == Phase::Done || f.d.props.iter().all(|p| matches!(p.prop, Prop::Cannon { .. }))));
        let confetti = frames.iter().flat_map(|f| &f.d.events).filter(|ev| **ev == EntranceEvent::Burst(Particle::Confetti)).count();
        assert_eq!(confetti, 2, "one at the muzzle, one on landing");
        let peak = frames.iter().filter(|f| f.phase == Phase::Enter).map(|f| m.work.bottom - f.d.feet.y).fold(0.0f32, f32::max);
        assert!(peak > 0.4 * ACTOR.1, "an arc through the air");
        let talk = frames.iter().find(|f| f.phase == Phase::Talk).expect("talks");
        assert!(talk.d.feet.y == m.work.bottom && talk.d.rotation == 0.0);
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_cannon_pop", crate::entrance::EntranceId::CannonPop);
    }
}
