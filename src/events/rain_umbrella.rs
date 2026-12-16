//! Mưa riêng dưới ô. A tiny raincloud (`Prop::RainCloud`) follows Giọt, who holds an umbrella (`HeldProp::Umbrella`); the cloud gives up and floats away.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::{HeldProp, Pose};
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};

const LENGTH_S: f32 = 8.0;
const CLOUD_IN_END_S: f32 = 1.6;
const WALK_FROM_S: f32 = 1.6;
const WALK_END_S: f32 = 4.2;
const LEAVE_FROM_S: f32 = 5.0;
const LEAVE_END_S: f32 = 6.4;
/// The cloud trails the walker by this many seconds.
const CLOUD_LAG_S: f32 = 0.3;
const WALK_W: f32 = 2.2;
/// The cloud's rain lands on the umbrella: this far above the head, in actor heights.
const CANOPY_H: f32 = 0.1;
/// Logical px between the anchor and the top of a full-size cloud (`RAIN_CLOUD_EXTENT`).
const CLOUD_TOP_LOGICAL: f32 = 110.0;
const DRIFT_W: f32 = 1.5;
const DRIFT_UP_LOGICAL: f32 = 40.0;
const GONE_CUE: [(f32, Cue); 1] = [(LEAVE_END_S, Cue::Burst(Particle::Sparkle))];

pub struct RainUmbrella {
    from_x: f32,
    to_x: f32,
    dir: f32,
}

impl RainUmbrella {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<RainUmbrella> {
        let stage = super::Stage::new(ctx);
        let from_x = stage.lane_x(rng);
        let dir = stage.toward_room(from_x);
        let to_x = stage.clamp_x(from_x + dir * WALK_W * stage.actor.0);
        Event::start(RainUmbrella { from_x, to_x, dir }, ctx)
    }

    fn walked(&self, t: f32, lag: f32) -> f32 {
        lerp(self.from_x, self.to_x, ease_in_out(progress(t - lag - WALK_FROM_S, WALK_END_S - WALK_FROM_S)))
    }
}

impl Script for RainUmbrella {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &GONE_CUE
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let (w, h) = st.actor;
        let x = self.walked(t, 0.0);
        let feet = PointF::new(x, st.floor());
        let walking = (WALK_FROM_S..WALK_END_S).contains(&t) && (self.to_x - self.from_x).abs() > 1.0;
        let pose = if walking { st.walk(x - self.from_x) } else { Pose::Stand };
        let expr = if t < LEAVE_END_S { Expression::Happy } else { Expression::Smug };
        let mut d = actor(feet, pose, expr, self.dir < 0.0);
        d.held = Some(HeldProp::Umbrella);
        let grow = (progress(t, CLOUD_IN_END_S) - progress(t - LEAVE_FROM_S, LEAVE_END_S - LEAVE_FROM_S)).clamp(0.0, 1.0);
        if grow > 0.0 {
            let drift = progress(t - LEAVE_FROM_S, LEAVE_END_S - LEAVE_FROM_S);
            let canopy = m.anchors(pose, feet, self.dir < 0.0).head_top.y - CANOPY_H * h;
            let cx = self.walked(t, CLOUD_LAG_S) + self.dir * DRIFT_W * w * drift;
            let cy = (canopy - DRIFT_UP_LOGICAL * st.scale * drift).max(st.work.top + CLOUD_TOP_LOGICAL * st.scale);
            let at = PointF::new(cx.clamp(st.work.left, st.work.right), cy);
            d.props.push(PropSpec { prop: Prop::RainCloud { t, fade: grow }, at });
        }
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::RainUmbrella);
    }
}
