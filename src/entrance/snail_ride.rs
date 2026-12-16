//! `snail_ride` entrance (relationship level 2+, weight 2): Giọt arrives riding a snail, slides off at her spot and waves it goodbye as it crawls back out; the exit is a brisk walk.

use super::{hop, random_spot, wave_pose, Anchor, Choreo, EntranceCtx, Look, PropAt, Side, SideScript, Timing, HIDDEN};
use crate::anim::{ease_in_out, ease_out_cubic, lerp, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::render::props::Prop;

const TIMING: Timing = Timing { enter: 1.4, peek: 2.2, exit: 1.1 };
/// Height of the shell top above the ground, actor heights.
const SHELL: f32 = 0.38;
const SNAIL_OUT: f32 = HIDDEN - 0.5;
const STEP_OFF: f32 = 0.55;
const SLIDE_S: f32 = 0.5;
const SLIDE_HOP: f32 = 0.12;
const TURN_AT_S: f32 = 0.5;
const WALK_CYCLES_PER_S: f32 = 1.4;
const LEAN: f32 = 0.05;

pub(super) struct Plan {
    side: Side,
    snail_spot: f32,
}

pub(super) fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> SideScript<Plan> {
    let side = Side::random(rng);
    SideScript::new(side, Plan { side, snail_spot: random_spot(rng) })
}

impl Plan {
    /// The snail at `at` actor widths in from the edge, facing the interior when `inbound`; `dy` is how far above her feet the ground lies (negative: below).
    fn snail(&self, look: Look, at: f32, inbound: bool, t: f32) -> Look {
        let dir = if inbound { self.side.inward() } else { -self.side.inward() };
        let dx = at - look.inward;
        let dy = look.lift;
        look.with(PropAt::on(Prop::Snail { t, dir }, Anchor::Feet).shifted(dx, dy))
    }
}

impl Choreo for Plan {
    fn timing(&self) -> Timing {
        TIMING
    }

    fn spot(&self) -> f32 {
        self.snail_spot + STEP_OFF
    }

    fn enter(&mut self, t: f32) -> Look {
        let x = lerp(HIDDEN, self.snail_spot, ease_out_cubic(progress(t, TIMING.enter)));
        let mut look = Look::at(x).lifted(SHELL + 0.008 * (6.0 * t).sin()).posed(wave_pose(t));
        look.rotation = LEAN;
        look.expr = Some(Expression::Elated);
        self.snail(look, x, true, t)
    }

    fn peek(&mut self, t: f32) -> Look {
        let slide = progress(t, SLIDE_S);
        let beat = hop(t, SLIDE_S, SLIDE_HOP);
        let mut look = Look::at(lerp(self.snail_spot, self.spot(), ease_in_out(slide))).lifted(lerp(SHELL, 0.0, slide * slide) + beat.lift);
        look.squash = beat.squash;
        look.pose = if t < SLIDE_S { Pose::Jump } else { wave_pose(t - SLIDE_S) };
        look.expr = Some(Expression::Happy);
        let crawl = progress(t - TURN_AT_S, TIMING.peek - TURN_AT_S);
        let at = lerp(self.snail_spot, SNAIL_OUT, ease_in_out(crawl));
        self.snail(look, at, t < TURN_AT_S, t + TIMING.enter)
    }

    fn exit(&mut self, t: f32, rest: f32) -> Look {
        let e = ease_in_out(progress(t, TIMING.exit));
        let mut look = Look::at(lerp(rest, HIDDEN, e)).posed(Pose::Walk { phase: (t * WALK_CYCLES_PER_S).fract() });
        look.away = true;
        look
    }
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::super::{create, EntranceId, Phase, Reaction};
    use crate::frame::Edge;
    use crate::render::props::Prop;

    #[test]
    fn rides_in_on_the_snail_then_the_snail_crawls_off() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = create(EntranceId::SnailRide, &c, &mut fastrand::Rng::with_seed(6));
        let frames = full_run(e.as_mut(), &c, 0.3, Reaction::Drank);
        let enter: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Enter).collect();
        assert!(enter.iter().all(|f| matches!(f.d.props[0].prop, Prop::Snail { .. }) && f.d.feet.y < m.work.bottom), "she sits on the shell");
        let peek: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Peek).collect();
        let (first, last) = (peek[0].d.props[0].at.x, peek[peek.len() - 1].d.props[0].at.x);
        let talk = frames.iter().find(|f| f.phase == Phase::Talk).expect("talks");
        assert!(talk.d.props.is_empty() && talk.d.feet.y == m.work.bottom);
        assert!((first - talk.d.feet.x).abs() < (last - talk.d.feet.x).abs(), "the snail ends up further from her than it began");
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_snail_ride", crate::entrance::EntranceId::SnailRide);
    }
}
