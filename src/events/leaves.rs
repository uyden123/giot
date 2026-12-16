//! Rượt lá mùa thu. Autumn: leaves fall (`Prop::FallingLeaves`, `Particle::Leaf`); Giọt catches one and wears it as a hat.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::progress;
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::PI;

const LENGTH_S: f32 = 9.0;
const WATCH_END_S: f32 = 3.0;
const CATCH_END_S: f32 = 3.8;
const CATCH_H: f32 = 0.35;
const TAP_HOP_S: f32 = 0.5;
const CATCH_CUE: [(f32, Cue); 1] = [(3.4, Cue::Burst(Particle::Leaf))];

pub struct Leaves {
    x: f32,
    tapped_at: Option<f32>,
    cheer: bool,
}

impl Leaves {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<Leaves> {
        let x = super::Stage::new(ctx).lane_x(rng);
        Event::start(Leaves { x, tapped_at: None, cheer: false }, ctx)
    }
}

impl Script for Leaves {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &CATCH_CUE
    }

    fn tapped(&mut self, t: f32, _at: PointF) {
        if self.tapped_at.is_none_or(|from| t - from >= TAP_HOP_S) {
            self.tapped_at = Some(t);
            self.cheer = true;
        }
    }

    fn burst_now(&mut self) -> Option<Particle> {
        std::mem::take(&mut self.cheer).then_some(Particle::Leaf)
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let h = st.actor.1;
        let ground = PointF::new(self.x, st.floor());
        let tap_hop = self.tapped_at.filter(|from| t - from < TAP_HOP_S).map(|from| (PI * progress(t - from, TAP_HOP_S)).sin());
        let catching = (WATCH_END_S..CATCH_END_S).contains(&t);
        let lift = if catching { CATCH_H * h * (PI * progress(t - WATCH_END_S, CATCH_END_S - WATCH_END_S)).sin() } else { tap_hop.map_or(0.0, |s| 0.2 * h * s) };
        let feet = ground.offset(0.0, -lift);
        let (pose, expr) = if lift > 0.05 * h {
            (Pose::Jump, Expression::Elated)
        } else if t < WATCH_END_S {
            (Pose::Reach { phase: (t * 0.9).fract() }, Expression::Curious)
        } else {
            (Pose::Stand, Expression::Happy)
        };
        let mut d = actor(feet, pose, expr, false);
        d.props.push(PropSpec { prop: Prop::FallingLeaves { t }, at: ground });
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Leaves);
    }
}
