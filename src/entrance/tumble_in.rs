//! `tumble_in` entrance (relationship level 2+, weight 2): Giọt cartwheels in from the side edge (`Pose::Cartwheel`), takes a bow and cheers; the exit cartwheels back out.

use super::{random_spot, Choreo, EntranceCtx, Look, Side, SideScript, Timing, HIDDEN};
use crate::anim::{ease_in_out, ease_out_cubic, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;

const TIMING: Timing = Timing { enter: 1.3, peek: 1.8, exit: 1.1 };
/// Actor widths covered by one wheel.
const WHEEL_WIDTH: f32 = 0.8;
const BOW_S: f32 = 1.0;
const CHEER_PERIOD_S: f32 = 0.5;

pub(super) struct Plan {
    spot: f32,
    dust_sent: bool,
}

pub(super) fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> SideScript<Plan> {
    SideScript::new(Side::random(rng), Plan { spot: random_spot(rng), dust_sent: false })
}

/// Cartwheel phase after `wheels` whole wheels at progress `e` (0..=1): 0 at both ends so she starts and ends upright.
fn wheel_phase(wheels: f32, e: f32) -> f32 {
    if e >= 1.0 {
        0.0
    } else {
        (wheels * e).fract()
    }
}

fn wheels(distance: f32) -> f32 {
    (distance / WHEEL_WIDTH).round().max(2.0)
}

impl Choreo for Plan {
    fn timing(&self) -> Timing {
        TIMING
    }

    fn spot(&self) -> f32 {
        self.spot
    }

    fn enter(&mut self, t: f32) -> Look {
        let e = ease_out_cubic(progress(t, TIMING.enter));
        let mut look = Look::at(lerp(HIDDEN, self.spot, e)).posed(Pose::Cartwheel { phase: wheel_phase(wheels(self.spot - HIDDEN), e) });
        look.expr = Some(Expression::Laughing);
        look
    }

    fn peek(&mut self, t: f32) -> Look {
        let mut look = Look::at(self.spot);
        look.expr = Some(Expression::Elated);
        look.pose = if t < BOW_S { Pose::Bow { phase: progress(t, BOW_S) } } else { Pose::Cheer { phase: ((t - BOW_S) / CHEER_PERIOD_S).fract() } };
        if !self.dust_sent {
            self.dust_sent = true;
            look.bursts.push(Particle::Dust);
        }
        look
    }

    fn exit(&mut self, t: f32, rest: f32) -> Look {
        let e = ease_in_out(progress(t, TIMING.exit));
        let mut look = Look::at(lerp(rest, HIDDEN, e)).posed(Pose::Cartwheel { phase: wheel_phase(wheels(rest - HIDDEN), e) });
        look.away = true;
        look.expr = Some(Expression::Laughing);
        look
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::testkit::*;
    use super::super::{create, EntranceId, Phase, Reaction};
    use crate::frame::Edge;

    #[test]
    fn cartwheels_in_whole_wheels_then_bows() {
        assert_eq!(wheel_phase(3.0, 1.0), 0.0);
        assert!((wheel_phase(3.0, 0.5) - 0.5).abs() < 1e-5);
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = create(EntranceId::TumbleIn, &c, &mut fastrand::Rng::with_seed(8));
        let frames = full_run(e.as_mut(), &c, 0.3, Reaction::Later);
        assert!(frames.iter().filter(|f| f.phase == Phase::Enter).all(|f| matches!(f.d.pose, Pose::Cartwheel { .. })));
        assert!(frames.iter().filter(|f| f.phase == Phase::Peek).any(|f| matches!(f.d.pose, Pose::Bow { .. })));
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_tumble_in", crate::entrance::EntranceId::TumbleIn);
    }
}
