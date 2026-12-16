//! Sao băng. Rare: a shooting star crosses (`Prop::ShootingStar`); Giọt makes a wish (`Pose::Wish`). Counts as the `shooting_star` egg.

use super::{actor, Cue, Event, Moment, Script};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::PI;

const LENGTH_S: f32 = 7.6;
const STAR_FROM_S: f32 = 1.6;
const STAR_MAX_S: f32 = 4.4;
const WISH_END_S: f32 = 6.4;
const GRANTED_S: f32 = 6.0;
/// `Prop::ShootingStar` flies at this many logical px per second.
const STAR_LOGICAL_PER_S: f32 = 480.0;
/// Start inset from the work-area corner as a fraction of its size, and the end margin above the floor in logical px.
const START_INSET: f32 = 0.06;
const FLOOR_MARGIN_LOGICAL: f32 = 20.0;
const GRANTED: [(f32, Cue); 1] = [(GRANTED_S, Cue::Burst(Particle::Sparkle))];

pub struct ShootingStar {
    x: f32,
    start: PointF,
    angle: f32,
    flight_s: f32,
}

impl ShootingStar {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<ShootingStar> {
        let stage = super::Stage::new(ctx);
        let work = stage.work;
        let rightward = rng.bool();
        let tilt = 0.35 + 0.25 * rng.f32();
        let start = PointF::new(
            if rightward { work.left + START_INSET * work.width() } else { work.right - START_INSET * work.width() },
            work.top + 1.5 * START_INSET * work.height(),
        );
        let angle = if rightward { tilt } else { PI - tilt };
        let speed = STAR_LOGICAL_PER_S * stage.scale;
        let to_edge = (if rightward { work.right } else { work.left } - start.x).abs() / (speed * tilt.cos());
        let to_floor = (work.bottom - FLOOR_MARGIN_LOGICAL * stage.scale - start.y).max(0.0) / (speed * tilt.sin());
        let flight_s = to_edge.min(to_floor).min(STAR_MAX_S);
        Event::start(ShootingStar { x: stage.lane_x(rng), start, angle, flight_s }, ctx)
    }
}

impl Script for ShootingStar {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &GRANTED
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let t = m.t;
        let feet = PointF::new(self.x, m.stage.floor());
        let (pose, expr) = if t < STAR_FROM_S - 0.2 {
            (Pose::Stand, Expression::Curious)
        } else if t < WISH_END_S {
            (Pose::Wish { phase: (t * 0.5).fract() }, if t < GRANTED_S { Expression::Moved } else { Expression::Blissful })
        } else {
            (Pose::Stand, Expression::Happy)
        };
        let mut d = actor(feet, pose, expr, false);
        let flown = t - STAR_FROM_S;
        if (0.0..self.flight_s).contains(&flown) {
            d.props.push(PropSpec { prop: Prop::ShootingStar { t: flown, angle: self.angle }, at: self.start });
        }
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::ShootingStar);
    }
}
