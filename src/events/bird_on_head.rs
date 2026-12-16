//! Chim đậu trên đầu. A small bird (`Prop::Bird`) lands on Giọt's head; she holds still (`Pose::Reach` then `Stand`), blushes, hearts, the bird flies off.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::{ease_out_cubic, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};

const LENGTH_S: f32 = 7.4;
const ARRIVE_FROM_S: f32 = 0.8;
const PERCH_FROM_S: f32 = 1.8;
const LEAVE_FROM_S: f32 = 5.6;
const LEAVE_END_S: f32 = 6.8;
const FLAPS_PER_S: f32 = 5.0;
/// Where the bird comes from and goes to, relative to the head: actor widths sideways, actor heights up.
const AWAY_W: f32 = 3.0;
const AWAY_H: f32 = 1.5;
const HEARTS: [(f32, Cue); 2] = [(2.4, Cue::Burst(Particle::Heart)), (3.8, Cue::Burst(Particle::Heart))];

pub struct BirdOnHead {
    x: f32,
    dir: f32,
}

impl BirdOnHead {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<BirdOnHead> {
        let stage = super::Stage::new(ctx);
        let x = stage.lane_x(rng);
        Event::start(BirdOnHead { x, dir: stage.toward_room(x) }, ctx)
    }
}

impl Script for BirdOnHead {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &HEARTS
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let (w, h) = st.actor;
        let feet = PointF::new(self.x, st.floor());
        let flip = self.dir < 0.0;
        let (pose, expr) = if t < PERCH_FROM_S {
            (Pose::Reach { phase: (t * 1.1).fract() }, Expression::Curious)
        } else if t < LEAVE_FROM_S {
            (Pose::Stand, Expression::Shy)
        } else {
            (Pose::Reach { phase: (t * 1.1).fract() }, Expression::Happy)
        };
        let mut d = actor(feet, pose, expr, flip);
        let head = m.anchors(Pose::Stand, feet, flip).head_top;
        let away = |u: f32| PointF::new(head.x + self.dir * AWAY_W * w * u, (head.y - AWAY_H * h * u).max(st.work.top + 30.0 * st.scale));
        let flap = (t * FLAPS_PER_S).fract();
        if (ARRIVE_FROM_S..PERCH_FROM_S).contains(&t) {
            let u = 1.0 - ease_out_cubic(progress(t - ARRIVE_FROM_S, PERCH_FROM_S - ARRIVE_FROM_S));
            d.props.push(PropSpec { prop: Prop::Bird { flap, perched: false }, at: away(u) });
        } else if (PERCH_FROM_S..LEAVE_FROM_S).contains(&t) {
            d.props.push(PropSpec { prop: Prop::Bird { flap, perched: true }, at: head });
        } else if (LEAVE_FROM_S..LEAVE_END_S).contains(&t) {
            let u = progress(t - LEAVE_FROM_S, LEAVE_END_S - LEAVE_FROM_S);
            d.props.push(PropSpec { prop: Prop::Bird { flap, perched: false }, at: away(lerp(0.0, 1.0, u * u)) });
        }
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::BirdOnHead);
    }
}
