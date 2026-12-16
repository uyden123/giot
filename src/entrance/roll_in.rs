//! `roll_in` entrance (relationship level 1+, weight 3): Giọt rolls in from the side edge as a curled ball and uncurls at her spot.
//! Rolling without slipping: the feet are placed so the body centre travels in a line while the body turns a whole number of times.

use super::{random_spot, wave_pose, Choreo, EntranceCtx, Look, Side, SideScript, Timing, HIDDEN};
use crate::anim::{ease_in_out, ease_out_back, ease_out_cubic, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use std::f32::consts::TAU;

const TIMING: Timing = Timing { enter: 1.3, peek: 1.5, exit: 1.0 };
/// Height of the body centre above the feet, actor heights.
const CENTER: f32 = 0.4;
const CURL: f32 = 0.35;
const UNCURL_FROM: f32 = 0.8;
const CURL_S: f32 = 0.25;
const WAVE_FROM_S: f32 = 0.7;

pub(super) struct Plan {
    spot: f32,
    /// Body centre height over the actor width, to turn distance into angle.
    center_w: f32,
    dust_sent: bool,
}

pub(super) fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> SideScript<Plan> {
    let (w, h) = ctx.actor;
    SideScript::new(Side::random(rng), Plan { spot: random_spot(rng), center_w: CENTER * h / w, dust_sent: false })
}

impl Plan {
    /// Whole turns that roll `distance` actor widths, at least one.
    fn turns(&self, distance: f32) -> f32 {
        (distance / (TAU * self.center_w)).round().max(1.0)
    }

    /// The ball at `inward` turned by `angle`: the feet sit under the rolling centre.
    fn ball(&self, center_x: f32, angle: f32, curl: f32) -> Look {
        let mut look = Look::at(center_x - self.center_w * angle.sin()).lifted(CENTER * (1.0 - angle.cos())).posed(Pose::Squashed { amount: curl });
        look.rotation = angle;
        look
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
        let p = progress(t, TIMING.enter);
        let e = ease_out_cubic(p);
        let angle = TAU * self.turns(self.spot - HIDDEN) * e;
        let curl = CURL * (1.0 - ease_in_out(progress(p - UNCURL_FROM, 1.0 - UNCURL_FROM)));
        let mut look = self.ball(lerp(HIDDEN, self.spot, e), angle, curl);
        look.expr = Some(Expression::Happy);
        look
    }

    fn peek(&mut self, t: f32) -> Look {
        let pop = ease_out_back(progress(t, 0.35));
        let mut look = Look::at(self.spot);
        look.squash = 1.0 + 0.1 * (1.0 - pop).abs() * (TAU * 2.5 * t).cos() * (-3.0 * t).exp();
        look.expr = Some(Expression::Happy);
        if t >= WAVE_FROM_S {
            look.pose = wave_pose(t - WAVE_FROM_S);
        }
        if !self.dust_sent {
            self.dust_sent = true;
            look.bursts.push(Particle::Dust);
        }
        look
    }

    fn exit(&mut self, t: f32, rest: f32) -> Look {
        let curl = CURL * ease_in_out(progress(t, CURL_S));
        let p = progress(t - CURL_S, TIMING.exit - CURL_S);
        let e = p * p;
        self.ball(lerp(rest, HIDDEN, e), -TAU * self.turns(rest - HIDDEN) * e, curl)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::super::{create, EntranceId, Phase, Reaction};
    use crate::frame::Edge;

    #[test]
    fn rolls_in_curled_and_stands_upright_at_the_spot() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = create(EntranceId::RollIn, &c, &mut fastrand::Rng::with_seed(2));
        let frames = full_run(e.as_mut(), &c, 0.5, Reaction::TalkDone);
        let enter: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Enter).collect();
        assert!(enter.iter().any(|f| f.d.rotation.abs() > 1.0), "the body turns while rolling");
        assert!(enter.iter().any(|f| f.d.feet.y < m.work.bottom - 5.0), "the ball rides up on its roll");
        let talk = frames.iter().find(|f| f.phase == Phase::Talk).expect("talks");
        assert!(talk.d.rotation.abs() < 1e-3 && talk.d.feet.y == m.work.bottom, "uncurled and on the floor");
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_roll_in", crate::entrance::EntranceId::RollIn);
    }
}
