//! Đắp người tuyết. Winter: snowfall (`Prop::Snowfall`) and Giọt builds a small snowman (`Prop::Snowman` with `build` 0..1), then bows to it.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::progress;
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::PI;

const LENGTH_S: f32 = 9.0;
const BUILD_FROM_S: f32 = 1.0;
const BUILD_END_S: f32 = 6.0;
const BOW_END_S: f32 = 7.6;
const BOW_RAD: f32 = 0.4;
/// The snowman stands this many actor widths beside her; the snowfall is centered between them.
const BESIDE_W: f32 = 1.2;
const DONE: [(f32, Cue); 2] = [(BUILD_END_S, Cue::Burst(Particle::Snow)), (BUILD_END_S + 0.3, Cue::Burst(Particle::Sparkle))];

pub struct Snowman {
    x: f32,
    dir: f32,
    man_x: f32,
}

impl Snowman {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<Snowman> {
        let stage = super::Stage::new(ctx);
        let x = stage.lane_x(rng);
        let dir = stage.toward_room(x);
        Event::start(Snowman { x, dir, man_x: stage.clamp_x(x + dir * BESIDE_W * stage.actor.0) }, ctx)
    }
}

impl Script for Snowman {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn props_while_popping(&self) -> bool {
        true
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &DONE
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let ground = PointF::new(self.x, st.floor());
        let (pose, expr) = if (BUILD_FROM_S..BUILD_END_S).contains(&t) {
            (Pose::Reach { phase: (t * 1.5).fract() }, Expression::Determined)
        } else if (BUILD_END_S..BOW_END_S).contains(&t) {
            (Pose::Stand, Expression::Happy)
        } else {
            (Pose::Stand, if t < BUILD_FROM_S { Expression::Curious } else { Expression::Elated })
        };
        let mut d = actor(ground, pose, expr, self.dir < 0.0);
        if (BUILD_END_S..BOW_END_S).contains(&t) {
            d.rotation = self.dir * BOW_RAD * (PI * progress(t - BUILD_END_S, BOW_END_S - BUILD_END_S)).sin();
        }
        let build = progress(t - BUILD_FROM_S, BUILD_END_S - BUILD_FROM_S);
        d.props.push(PropSpec { prop: Prop::Snowfall { t }, at: PointF::new((self.x + self.man_x) * 0.5, st.floor()) });
        d.props.push(PropSpec { prop: Prop::Snowman { build }, at: PointF::new(self.man_x, st.floor()) });
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Snowman);
    }
}
