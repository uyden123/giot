//! Bay lên theo bóng bay. Giọt holds a balloon (`Prop::Balloon`), floats up (`Pose::Held`), drifts and comes back down.

use super::{actor, Event, Moment, Script};
use crate::anim::{ease_in_out, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::{PI, TAU};

const LENGTH_S: f32 = 8.6;
const HOLD_END_S: f32 = 1.4;
const RISE_END_S: f32 = 3.4;
const DRIFT_END_S: f32 = 6.0;
const DESCEND_END_S: f32 = 7.8;
/// Highest lift in actor heights, further capped so the balloon stays below the work-area top.
const MAX_LIFT_H: f32 = 1.6;
const DRIFT_W: f32 = 0.9;
/// Logical px from the hand to the top of the balloon (`BALLOON_EXTENT`).
const BALLOON_TOP_LOGICAL: f32 = 88.0;
const SWING_PERIOD_S: f32 = 1.2;

pub struct BalloonFloat {
    x: f32,
    dir: f32,
    hue: u8,
}

impl BalloonFloat {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<BalloonFloat> {
        let stage = super::Stage::new(ctx);
        let x = stage.lane_x(rng);
        Event::start(BalloonFloat { x, dir: stage.toward_room(x), hue: rng.u8(0..6) }, ctx)
    }
}

impl Script for BalloonFloat {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let h = st.actor.1;
        let swing = Pose::Held { swing: 0.6 * (TAU * t / SWING_PERIOD_S).sin() };
        let ground = PointF::new(self.x, st.floor());
        let room = m.anchors(swing, ground, false).hand.y - BALLOON_TOP_LOGICAL * st.scale - st.work.top;
        let top = (MAX_LIFT_H * h).min(room.max(0.0));
        let lift = if t < HOLD_END_S {
            0.0
        } else if t < RISE_END_S {
            ease_in_out(progress(t - HOLD_END_S, RISE_END_S - HOLD_END_S))
        } else if t < DRIFT_END_S {
            1.0
        } else {
            1.0 - ease_in_out(progress(t - DRIFT_END_S, DESCEND_END_S - DRIFT_END_S))
        };
        let drift = (PI * progress(t - HOLD_END_S, DESCEND_END_S - HOLD_END_S)).sin();
        let x = st.clamp_x(self.x + self.dir * DRIFT_W * st.actor.0 * drift);
        let feet = PointF::new(x, st.floor() - top * lift);
        let airborne = lift > 0.0;
        let pose = if airborne { swing } else { Pose::Stand };
        let mut d = actor(feet, pose, if airborne { Expression::Elated } else { Expression::Happy }, self.dir < 0.0);
        let hand = m.anchors(pose, feet, self.dir < 0.0).hand;
        d.props.push(PropSpec { prop: Prop::Balloon { t, hue: self.hue }, at: hand });
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::BalloonFloat);
    }
}
