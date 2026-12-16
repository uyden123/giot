//! Hắt xì. A wind-up and a big sneeze (`Pose::Sneeze`, `Particle::Droplet`) that squashes and stretches her; she says "hắt xì" once.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::progress;
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use std::f32::consts::PI;

const LENGTH_S: f32 = 5.4;
const SNEEZE_FROM_S: f32 = 0.8;
const SNEEZE_S: f32 = 1.8;
/// The pose lets go at 0.7 of its phase.
const BURST_S: f32 = SNEEZE_FROM_S + SNEEZE_S * 0.7;
const SNEEZE_END_S: f32 = SNEEZE_FROM_S + SNEEZE_S;
const RECOIL_RAD: f32 = 0.14;
const RECOIL_DECAY_PER_S: f32 = 3.5;
const BURST: [(f32, Cue); 2] = [(BURST_S, Cue::Say), (BURST_S, Cue::Burst(Particle::Droplet))];

pub struct Sneeze {
    x: f32,
    dir: f32,
}

impl Sneeze {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<Sneeze> {
        let stage = super::Stage::new(ctx);
        let x = stage.lane_x(rng);
        Event::start(Sneeze { x, dir: stage.toward_room(x) }, ctx)
    }
}

impl Script for Sneeze {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &BURST
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let t = m.t;
        let feet = PointF::new(self.x, m.stage.floor());
        if t < SNEEZE_FROM_S {
            return actor(feet, Pose::Stand, Expression::Curious, self.dir < 0.0);
        }
        if t >= SNEEZE_END_S {
            return actor(feet, Pose::Stand, Expression::Shy, self.dir < 0.0);
        }
        let phase = progress(t - SNEEZE_FROM_S, SNEEZE_S);
        let mut d = actor(feet, Pose::Sneeze { phase }, Expression::Startled, self.dir < 0.0);
        if t < BURST_S {
            d.squash = 1.0 + 0.1 * progress(t - SNEEZE_FROM_S, BURST_S - SNEEZE_FROM_S);
        } else {
            let since = t - BURST_S;
            d.squash = 1.0 - 0.14 * (-RECOIL_DECAY_PER_S * since).exp() * (PI * since * 2.0).cos().abs();
            d.rotation = -self.dir * RECOIL_RAD * (-RECOIL_DECAY_PER_S * since).exp();
        }
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Sneeze);
    }
}
