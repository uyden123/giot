//! Nhảy theo nhạc. Giọt dances (`Pose::Dance`) while notes float up (`Particle::Note`); a click joins in with a spin.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::progress;
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use std::f32::consts::TAU;

const LENGTH_S: f32 = 8.4;
const DANCE_FROM_S: f32 = 0.6;
const BEATS_PER_S: f32 = 1.4;
const SPIN_S: f32 = 0.9;
/// Sideways sway while dancing, in logical px.
const SWAY_LOGICAL: f32 = 6.0;
const NOTE: Cue = Cue::Burst(Particle::Note);
const NOTES: [(f32, Cue); 10] = [(1.0, NOTE), (1.7, NOTE), (2.4, NOTE), (3.1, NOTE), (3.8, NOTE), (4.5, NOTE), (5.2, NOTE), (5.9, NOTE), (6.6, NOTE), (7.3, NOTE)];

pub struct DanceNotes {
    x: f32,
    spin_from: Option<f32>,
}

impl DanceNotes {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<DanceNotes> {
        let x = super::Stage::new(ctx).lane_x(rng);
        Event::start(DanceNotes { x, spin_from: None }, ctx)
    }
}

impl Script for DanceNotes {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &NOTES
    }

    fn clicked(&mut self, t: f32) {
        if t >= DANCE_FROM_S && self.spin_from.is_none_or(|from| t - from >= SPIN_S) {
            self.spin_from = Some(t);
        }
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let x = self.x + SWAY_LOGICAL * st.scale * (TAU * t * BEATS_PER_S * 0.5).sin();
        let feet = PointF::new(x, st.floor());
        let spinning = self.spin_from.filter(|from| t - from < SPIN_S);
        match spinning {
            Some(from) => actor(feet, Pose::Spin { phase: progress(t - from, SPIN_S) }, Expression::Elated, false),
            None => actor(feet, Pose::Dance { phase: (t * BEATS_PER_S).fract() }, Expression::Happy, false),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::DanceNotes);
    }
}
