//! Tung hứng giọt nước. Giọt juggles three droplets (`Pose::Juggle`, `Prop::JuggleDrops`), drops one and laughs.

use super::{actor, Cue, Event, Moment, Script};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};

const LENGTH_S: f32 = 8.0;
const JUGGLE_FROM_S: f32 = 0.6;
const DROP_S: f32 = 5.4;
/// Seconds per full circle of the drops; `Prop::JuggleDrops` turns at 0.9 circles per second.
const CIRCLES_PER_S: f32 = 0.9;
/// Height of the juggling circle's anchor above the feet, in actor heights.
const HANDS_H: f32 = 0.33;
const DROP_CUE: [(f32, Cue); 1] = [(DROP_S, Cue::Burst(Particle::Droplet))];

pub struct Juggle {
    x: f32,
}

impl Juggle {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<Juggle> {
        let x = super::Stage::new(ctx).lane_x(rng);
        Event::start(Juggle { x }, ctx)
    }
}

impl Script for Juggle {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &DROP_CUE
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let feet = PointF::new(self.x, st.floor());
        if t < DROP_S {
            let mut d = actor(feet, Pose::Juggle { phase: (t * CIRCLES_PER_S).fract() }, Expression::Determined, false);
            if t >= JUGGLE_FROM_S {
                d.props.push(PropSpec { prop: Prop::JuggleDrops { t }, at: feet.offset(0.0, -HANDS_H * st.actor.1) });
            }
            return d;
        }
        let since = t - DROP_S;
        let mut d = actor(feet, Pose::Giggle { phase: (since * 2.5).fract() }, Expression::Laughing, false);
        if since < 1.6 {
            d.props.push(PropSpec { prop: Prop::Rain { t: since }, at: feet });
        }
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Juggle);
    }
}
