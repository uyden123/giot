//! Phi máy bay giấy. Giọt folds and throws a paper plane (`Pose::Toss`, `Prop::PaperPlane`) that glides across the work area and off the edge.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::{lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::PI;

const LENGTH_S: f32 = 7.6;
const FOLD_S: f32 = 0.6;
const TOSS_FROM_S: f32 = 1.4;
const TOSS_S: f32 = 1.2;
/// The pose releases the plane at half its phase.
const RELEASE_S: f32 = TOSS_FROM_S + TOSS_S * 0.5;
const FLIGHT_S: f32 = 3.6;
const WAVE_FROM_S: f32 = RELEASE_S + FLIGHT_S;
const WAVE_CYCLE_S: f32 = 0.4;
/// The plane goes this far past the work-area edge (logical px) before it is dropped.
const OVERSHOOT_LOGICAL: f32 = 14.0;
const RELEASE_CUE: [(f32, Cue); 1] = [(RELEASE_S, Cue::Burst(Particle::Sparkle))];

pub struct PaperPlane {
    x: f32,
    dir: f32,
}

impl PaperPlane {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<PaperPlane> {
        let stage = super::Stage::new(ctx);
        let x = stage.lane_x(rng);
        Event::start(PaperPlane { x, dir: stage.toward_room(x) }, ctx)
    }

    /// Plane position at flight progress `u`, from the release point `from` to past the edge in the throwing direction.
    fn glide(&self, m: &Moment<'_, '_>, from: PointF, u: f32) -> PointF {
        let st = m.stage;
        let edge = if self.dir > 0.0 { st.work.right } else { st.work.left };
        let to_x = edge + self.dir * OVERSHOOT_LOGICAL * st.scale;
        let rise = 0.5 * st.actor.1 * (PI * u).sin() - 0.9 * st.actor.1 * u * u;
        let y = (from.y - rise).clamp(st.work.top + 12.0 * st.scale, st.floor() - 8.0 * st.scale);
        PointF::new(lerp(from.x, to_x, u), y)
    }
}

impl Script for PaperPlane {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &RELEASE_CUE
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let feet = PointF::new(self.x, st.floor());
        let flip = self.dir < 0.0;
        let release = m.anchors(Pose::Toss { phase: 0.5 }, feet, flip).hand;
        let (pose, expr) = if t < TOSS_FROM_S {
            (Pose::Stand, Expression::Happy)
        } else if t < TOSS_FROM_S + TOSS_S {
            (Pose::Toss { phase: progress(t - TOSS_FROM_S, TOSS_S) }, Expression::Determined)
        } else if t < WAVE_FROM_S {
            (Pose::Stand, Expression::Happy)
        } else {
            (Pose::Wave { phase: ((t - WAVE_FROM_S) / WAVE_CYCLE_S).fract() }, Expression::Happy)
        };
        let mut d = actor(feet, pose, expr, flip);
        d.clip_in = Some(st.work);
        if (FOLD_S..RELEASE_S).contains(&t) {
            let angle = if flip { PI + 0.5 } else { -0.5 };
            d.props.push(PropSpec { prop: Prop::PaperPlane { angle }, at: release });
        } else if (RELEASE_S..WAVE_FROM_S).contains(&t) {
            let u = progress(t - RELEASE_S, FLIGHT_S);
            let (at, ahead) = (self.glide(m, release, u), self.glide(m, release, (u + 0.02).min(1.0)));
            d.props.push(PropSpec { prop: Prop::PaperPlane { angle: (ahead.y - at.y).atan2(ahead.x - at.x) }, at });
        }
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::PaperPlane);
    }
}
