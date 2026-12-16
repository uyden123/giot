//! Vấp ngã úp mặt. Giọt trips over nothing (`Pose::Faceplant`, `Particle::Dust`, `Particle::Stars`), lies a moment and gets up pretending nothing happened.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;

const LENGTH_S: f32 = 6.8;
const WALK_FROM_S: f32 = 0.6;
const TRIP_FROM_S: f32 = 2.2;
const FALL_S: f32 = 1.0;
const LIE_END_S: f32 = 4.4;
const RISE_S: f32 = 0.8;
const STAND_FROM_S: f32 = LIE_END_S + RISE_S;
/// How far she walks before the trip, in actor widths.
const WALK_W: f32 = 1.4;
const IMPACT_S: f32 = TRIP_FROM_S + 0.5 * FALL_S;
const IMPACT: [(f32, Cue); 2] = [(IMPACT_S, Cue::Burst(Particle::Dust)), (IMPACT_S, Cue::Burst(Particle::Stars))];

pub struct TripFall {
    from_x: f32,
    to_x: f32,
    dir: f32,
}

impl TripFall {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<TripFall> {
        let stage = super::Stage::new(ctx);
        let from_x = stage.lane_x(rng);
        let dir = stage.toward_room(from_x);
        Event::start(TripFall { from_x, to_x: stage.clamp_x(from_x + dir * WALK_W * stage.actor.0), dir }, ctx)
    }
}

impl Script for TripFall {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &IMPACT
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let x = lerp(self.from_x, self.to_x, ease_in_out(progress(t - WALK_FROM_S, TRIP_FROM_S - WALK_FROM_S)));
        let feet = PointF::new(x, st.floor());
        let flip = self.dir < 0.0;
        let (pose, expr) = if t < TRIP_FROM_S {
            let moving = t >= WALK_FROM_S && (self.to_x - self.from_x).abs() > 1.0;
            (if moving { st.walk(x - self.from_x) } else { Pose::Stand }, Expression::Happy)
        } else if t < TRIP_FROM_S + FALL_S {
            (Pose::Faceplant { phase: progress(t - TRIP_FROM_S, FALL_S) }, Expression::Startled)
        } else if t < LIE_END_S {
            (Pose::Faceplant { phase: 1.0 }, Expression::Dizzy)
        } else if t < STAND_FROM_S {
            (Pose::Faceplant { phase: 1.0 - progress(t - LIE_END_S, RISE_S) }, Expression::Shy)
        } else {
            (Pose::Stand, Expression::Smug)
        };
        actor(feet, pose, expr, flip)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::TripFall);
    }
}
