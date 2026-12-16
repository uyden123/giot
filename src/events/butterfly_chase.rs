//! Đuổi bướm. A butterfly flutters across; Giọt reaches for it with `Pose::Reach`, follows a few steps and lets it go (`Prop::Butterfly`, one murmur).

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};

const LENGTH_S: f32 = 8.4;
const WATCH_END_S: f32 = 1.8;
const FOLLOW_END_S: f32 = 4.8;
const LUNGE_END_S: f32 = 6.4;
const AWAY_FROM_S: f32 = 6.0;
const GONE_S: f32 = 7.6;
const FLAPS_PER_S: f32 = 3.5;
/// How far she follows, in actor widths.
const FOLLOW_W: f32 = 2.0;
const MURMUR_S: f32 = 6.2;

pub struct ButterflyChase {
    from_x: f32,
    to_x: f32,
    dir: f32,
}

impl ButterflyChase {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<ButterflyChase> {
        let stage = super::Stage::new(ctx);
        let from_x = stage.lane_x(rng);
        let dir = stage.toward_room(from_x);
        let to_x = stage.clamp_x(from_x + dir * FOLLOW_W * stage.actor.0);
        Event::start(ButterflyChase { from_x, to_x, dir }, ctx)
    }
}

impl Script for ButterflyChase {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &[(MURMUR_S, Cue::Say)]
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let (w, h) = st.actor;
        let x = lerp(self.from_x, self.to_x, ease_in_out(progress(t - WATCH_END_S, FOLLOW_END_S - WATCH_END_S)));
        let feet = PointF::new(x, st.floor());
        let flip = self.dir < 0.0;
        let (pose, expr) = if (WATCH_END_S..FOLLOW_END_S).contains(&t) {
            (st.walk(x - self.from_x), Expression::Happy)
        } else if t < LUNGE_END_S {
            (Pose::Reach { phase: (t * 1.3).fract() }, if t < WATCH_END_S { Expression::Curious } else { Expression::Happy })
        } else {
            (Pose::Stand, Expression::Happy)
        };
        let mut d = actor(feet, pose, expr, flip);
        if t < GONE_S {
            let away = progress(t - AWAY_FROM_S, GONE_S - AWAY_FROM_S);
            let bx = x + self.dir * (0.55 * w + 0.3 * w * (2.0 * t).sin() + 0.8 * w * away);
            let by = st.floor() - h * (1.05 + 0.12 * (2.7 * t).sin() + 1.6 * away * away);
            let at = PointF::new(bx.clamp(st.work.left + 10.0 * st.scale, st.work.right - 10.0 * st.scale), by.max(st.work.top + 16.0 * st.scale));
            d.props.push(PropSpec { prop: Prop::Butterfly { flap: (t * FLAPS_PER_S).fract() }, at });
        }
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::ButterflyChase);
    }
}
