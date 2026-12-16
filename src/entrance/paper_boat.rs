//! `paper_boat` entrance (relationship level 2+, weight 2): Giọt sails in along the taskbar edge on a paper boat, hops off at her spot and waves the boat away; the exit hops aboard a boat that sails back in.

use super::{hop, random_spot, wave_pose, Anchor, Choreo, EntranceCtx, Look, PropAt, Side, SideScript, Timing, HIDDEN};
use crate::anim::{ease_in_out, ease_out_cubic, lerp, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::render::props::Prop;
use std::f32::consts::TAU;

const TIMING: Timing = Timing { enter: 1.4, peek: 2.2, exit: 1.1 };
/// Height of the hull deck above the water, actor heights.
const DECK: f32 = 0.11;
const BOAT_OUT: f32 = HIDDEN - 0.5;
/// She steps this far further in when she hops off.
const STEP_OFF: f32 = 0.5;
const HOP_S: f32 = 0.4;
const HOP_HEIGHT: f32 = 0.18;
const WAVE_FROM_S: f32 = 0.6;
const BOAT_IN_S: f32 = 0.45;
const BOARD_AT_S: f32 = 0.45;
const BOB_PERIOD_S: f32 = 1.25;

pub(super) struct Plan {
    boat_spot: f32,
}

pub(super) fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> SideScript<Plan> {
    SideScript::new(Side::random(rng), Plan { boat_spot: random_spot(rng) })
}

/// A boat on the floor whose centre is `boat` actor widths in from the edge.
fn boat_at(look: Look, boat: f32, t: f32) -> Look {
    let (dx, dy) = (boat - look.inward, look.lift);
    look.with(PropAt::on(Prop::PaperBoat { t }, Anchor::Feet).shifted(dx, dy))
}

impl Choreo for Plan {
    fn timing(&self) -> Timing {
        TIMING
    }

    fn spot(&self) -> f32 {
        self.boat_spot + STEP_OFF
    }

    fn enter(&mut self, t: f32) -> Look {
        let p = progress(t, TIMING.enter);
        let x = lerp(HIDDEN, self.boat_spot, ease_out_cubic(p));
        let mut look = Look::at(x).lifted(DECK + 0.01 * (TAU * t / BOB_PERIOD_S).sin());
        look.rotation = 0.05 * (TAU * t / BOB_PERIOD_S + 1.0).sin();
        look.expr = Some(Expression::Happy);
        boat_at(look, x, t)
    }

    fn peek(&mut self, t: f32) -> Look {
        let beat = hop(t, HOP_S, HOP_HEIGHT);
        let off = ease_in_out(progress(t, HOP_S));
        let mut look = Look::at(lerp(self.boat_spot, self.spot(), off)).lifted(lerp(DECK, 0.0, off) + beat.lift);
        look.pose = beat.pose.unwrap_or(Pose::Stand);
        look.squash = beat.squash;
        look.expr = Some(Expression::Happy);
        if t >= WAVE_FROM_S {
            look.pose = wave_pose(t - WAVE_FROM_S);
        }
        let leaving = progress(t - HOP_S, TIMING.peek - HOP_S);
        let boat = lerp(self.boat_spot, BOAT_OUT, leaving * leaving);
        boat_at(look, boat, t + TIMING.enter)
    }

    fn exit(&mut self, t: f32, rest: f32) -> Look {
        let hop_t = t - BOARD_AT_S;
        let beat = hop(hop_t, HOP_S, HOP_HEIGHT);
        let aboard = ease_in_out(progress(hop_t, HOP_S));
        let sail = progress(t - BOARD_AT_S - HOP_S, TIMING.exit - BOARD_AT_S - HOP_S);
        let boat_pos = if t < BOARD_AT_S { lerp(BOAT_OUT, rest - STEP_OFF, ease_out_cubic(progress(t, BOAT_IN_S))) } else { lerp(rest - STEP_OFF, BOAT_OUT, sail * sail) };
        let mut look = Look::at(if t < BOARD_AT_S { rest } else { lerp(rest, boat_pos, aboard) });
        look.lift = lerp(0.0, DECK, aboard) + beat.lift;
        look.pose = beat.pose.unwrap_or(Pose::Stand);
        look.squash = beat.squash;
        look.away = t >= BOARD_AT_S + HOP_S;
        boat_at(look, boat_pos, t)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::super::{create, EntranceId, Phase, Reaction};
    use crate::frame::Edge;

    #[test]
    fn she_hops_off_the_boat_and_the_boat_sails_away() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = create(EntranceId::PaperBoat, &c, &mut fastrand::Rng::with_seed(3));
        let frames = full_run(e.as_mut(), &c, 0.3, Reaction::Drank);
        let boat_x = |f: &Frame| f.d.props.first().map(|p| p.at.x);
        let enter_end = frames.iter().rev().find(|f| f.phase == Phase::Enter).expect("enter");
        assert!(frames.iter().filter(|f| f.phase == Phase::Enter).all(|f| f.d.feet.y < m.work.bottom), "she stands on the deck");
        let peek_end = frames.iter().rev().find(|f| f.phase == Phase::Peek).expect("peek");
        assert!(boat_x(enter_end).is_some() && boat_x(peek_end).is_some());
        let side_left = enter_end.d.feet.x < m.work.center().x;
        let away = |a: f32, b: f32| if side_left { b < a } else { b > a };
        assert!(away(boat_x(enter_end).unwrap(), boat_x(peek_end).unwrap()), "the boat heads back to the edge");
        assert!(frames.iter().find(|f| f.phase == Phase::Talk).is_some_and(|f| f.d.feet.y == m.work.bottom));
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_paper_boat", crate::entrance::EntranceId::PaperBoat);
    }
}
