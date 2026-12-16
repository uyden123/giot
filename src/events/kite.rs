//! Thả diều. Spring: Giọt flies a kite (`Prop::Kite`, `HeldProp::KiteHandle`) that dips and soars with the wind.

use super::{actor, Event, Moment, Script};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::Expression;
use crate::character::{HeldProp, Pose};
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::TAU;

const LENGTH_S: f32 = 9.0;
const RUN_FROM_S: f32 = 0.6;
const RUN_END_S: f32 = 2.4;
const RUN_W: f32 = 2.0;
const LEAN_RAD: f32 = 0.06;
const GUST_PERIOD_S: f32 = 4.8;

pub struct Kite {
    from_x: f32,
    to_x: f32,
    dir: f32,
}

impl Kite {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<Kite> {
        let stage = super::Stage::new(ctx);
        let from_x = stage.lane_x(rng);
        let dir = stage.toward_room(from_x);
        Event::start(Kite { from_x, to_x: stage.clamp_x(from_x + dir * RUN_W * stage.actor.0), dir }, ctx)
    }
}

impl Script for Kite {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let x = lerp(self.from_x, self.to_x, ease_in_out(progress(t - RUN_FROM_S, RUN_END_S - RUN_FROM_S)));
        let feet = PointF::new(x, st.floor());
        let flip = self.dir < 0.0;
        let running = (RUN_FROM_S..RUN_END_S).contains(&t) && (self.to_x - self.from_x).abs() > 1.0;
        let pose = if running { st.run(x - self.from_x) } else { Pose::Stand };
        let mut d = actor(feet, pose, if running { Expression::Elated } else { Expression::Happy }, flip);
        d.held = Some(HeldProp::KiteHandle);
        if !running {
            d.rotation = -self.dir * LEAN_RAD * (TAU * t / GUST_PERIOD_S).sin();
        }
        d.props.push(PropSpec { prop: Prop::Kite { t }, at: m.anchors(pose, feet, flip).cup });
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Kite);
    }
}
