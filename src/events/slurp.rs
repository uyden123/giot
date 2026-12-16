//! Hút ống hút. A loud slurp from a cup with a straw (`Pose::Slurp`, `HeldProp::StrawCup`), cheeks puffing.

use super::{actor, Event, Moment, Script};
use crate::character::expression::Expression;
use crate::character::{HeldProp, Pose};
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use std::f32::consts::TAU;

const LENGTH_S: f32 = 6.6;
const SLURP_FROM_S: f32 = 0.6;
const SLURP_END_S: f32 = 5.2;
const GULP_S: f32 = 1.2;
const PUFF: f32 = 0.06;

pub struct Slurp {
    x: f32,
    dir: f32,
}

impl Slurp {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<Slurp> {
        let stage = super::Stage::new(ctx);
        let x = stage.lane_x(rng);
        Event::start(Slurp { x, dir: stage.toward_room(x) }, ctx)
    }
}

impl Script for Slurp {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let t = m.t;
        let feet = PointF::new(self.x, m.stage.floor());
        let flip = self.dir < 0.0;
        let mut d = if t < SLURP_END_S {
            let since = (t - SLURP_FROM_S).max(0.0);
            let mut d = actor(feet, Pose::Slurp { phase: (since / GULP_S).fract() }, Expression::Happy, flip);
            d.squash = 1.0 + PUFF * (TAU * since / GULP_S).sin();
            d
        } else {
            actor(feet, Pose::Stand, Expression::Blissful, flip)
        };
        d.held = Some(HeldProp::StrawCup);
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Slurp);
    }
}
