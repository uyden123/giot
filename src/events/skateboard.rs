//! Trượt ván dọc thanh taskbar. Giọt rides a skateboard (`Pose::Skate`, `Prop::Skateboard`, `Particle::Dust`) along the taskbar side of the work area, turns at the end and rolls off.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::{lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::PI;

const LENGTH_S: f32 = 8.0;
/// Rolling in from the edge, and rolling out past it.
const ENTER_S: f32 = 0.8;
const OUT_END_S: f32 = 4.4;
const TURN_END_S: f32 = 5.2;
const TURN_FLIP_S: f32 = 4.8;
/// How far the actor starts outside the work area, in actor widths.
const OFFSCREEN_W: f32 = 0.6;
/// Skateboard wheel circumference and the stride of the riding pose, in logical px.
const WHEEL_LOGICAL: f32 = 22.6;
const RIDE_STRIDE_LOGICAL: f32 = 64.0;
const HOP_H: f32 = 0.25;
const LANDING_DUST: [(f32, Cue); 1] = [(TURN_END_S, Cue::Burst(Particle::Dust))];

pub struct Skateboard {
    /// +1 rolls rightward first.
    dir: f32,
}

impl Skateboard {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<Skateboard> {
        Event::start(Skateboard { dir: if rng.bool() { 1.0 } else { -1.0 } }, ctx)
    }

    /// Feet x and the distance rolled so far at second `t`: in from the start edge to the far end, back, and out past the start edge.
    fn track(&self, m: &Moment<'_, '_>, t: f32) -> (f32, f32) {
        let st = m.stage;
        let (lo, hi) = st.lane();
        let off = OFFSCREEN_W * st.actor.0;
        let (start, far) = if self.dir > 0.0 { (st.work.left - off, hi) } else { (st.work.right + off, lo) };
        let leg = (far - start).abs();
        if t < OUT_END_S {
            let u = progress(t, OUT_END_S);
            let x = lerp(start, far, u * (2.0 - u));
            (x, (x - start).abs())
        } else if t < TURN_END_S {
            (far, leg)
        } else {
            let u = progress(t - TURN_END_S, LENGTH_S - TURN_END_S);
            let x = lerp(far, start, u * u);
            (x, leg + (far - x).abs())
        }
    }
}

impl Script for Skateboard {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn enter(&self) -> f32 {
        ENTER_S
    }

    fn exit(&self) -> f32 {
        ENTER_S
    }

    fn pops(&self) -> bool {
        false
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &LANDING_DUST
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let (x, travelled) = self.track(m, t);
        let turning = (OUT_END_S..TURN_END_S).contains(&t);
        let lift = if turning { HOP_H * st.actor.1 * (PI * progress(t - OUT_END_S, TURN_END_S - OUT_END_S)).sin() } else { 0.0 };
        let feet = PointF::new(x, st.floor() - lift);
        let heading = if t < TURN_FLIP_S { self.dir } else { -self.dir };
        let pose = if turning { Pose::Jump } else { Pose::Skate { phase: (travelled / (RIDE_STRIDE_LOGICAL * st.scale)).fract() } };
        let mut d = actor(feet, pose, if turning { Expression::Elated } else { Expression::Happy }, heading < 0.0);
        d.clip_in = Some(st.work);
        let roll = (travelled / (WHEEL_LOGICAL * st.scale)).fract();
        d.props.push(PropSpec { prop: Prop::Skateboard { roll }, at: feet });
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Skateboard);
    }
}
