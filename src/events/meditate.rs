//! Thiền lơ lửng. Giọt floats cross-legged a little above the ground (`Pose::Meditate`) with slow sparkles, then settles.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::{ease_in_out, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use std::f32::consts::TAU;

const LENGTH_S: f32 = 9.0;
const RISE_FROM_S: f32 = 0.6;
const FLOAT_FROM_S: f32 = 2.0;
const SETTLE_FROM_S: f32 = 7.0;
const SETTLE_END_S: f32 = 8.4;
/// Hover height in actor heights, and the slow bob on top of it.
const HOVER_H: f32 = 0.18;
const BOB_H: f32 = 0.02;
const BOB_PERIOD_S: f32 = 3.0;
const SPARKLE: Cue = Cue::Burst(Particle::Sparkle);
const SPARKLES: [(f32, Cue); 3] = [(2.0, SPARKLE), (4.0, SPARKLE), (6.0, SPARKLE)];

pub struct Meditate {
    x: f32,
}

impl Meditate {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<Meditate> {
        let x = super::Stage::new(ctx).lane_x(rng);
        Event::start(Meditate { x }, ctx)
    }
}

impl Script for Meditate {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &SPARKLES
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let h = st.actor.1;
        let lift = if t < FLOAT_FROM_S {
            ease_in_out(progress(t - RISE_FROM_S, FLOAT_FROM_S - RISE_FROM_S))
        } else if t < SETTLE_FROM_S {
            1.0
        } else {
            1.0 - ease_in_out(progress(t - SETTLE_FROM_S, SETTLE_END_S - SETTLE_FROM_S))
        };
        let bob = BOB_H * (TAU * t / BOB_PERIOD_S).sin() * lift;
        let feet = PointF::new(self.x, st.floor() - h * (HOVER_H * lift + bob));
        if t < RISE_FROM_S || lift <= 0.0 {
            return actor(feet, Pose::Stand, Expression::Blissful, false);
        }
        actor(feet, Pose::Meditate { phase: (t / BOB_PERIOD_S).fract() }, Expression::Blissful, false)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Meditate);
    }
}
