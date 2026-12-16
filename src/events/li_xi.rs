//! Lì xì ngày Tết. Tết week only: Giọt holds out a red envelope (`HeldProp::RedEnvelope`, `Prop::LiXi`, `Particle::Coin`) toward the cursor with a Tết wish.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::{HeldProp, Pose};
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};

const LENGTH_S: f32 = 8.0;
const WALK_FROM_S: f32 = 0.6;
const OFFER_FROM_S: f32 = 1.8;
const OFFER_END_S: f32 = 6.4;
const WAVE_CYCLE_S: f32 = 0.4;
/// Distance beside the cursor and the length of the walk-in, in actor widths.
const BESIDE_W: f32 = 1.0;
const WALK_IN_W: f32 = 1.4;
const COIN: Cue = Cue::Burst(Particle::Coin);
const BLESSING: [(f32, Cue); 4] = [(2.0, Cue::Say), (2.4, COIN), (3.2, Cue::Burst(Particle::Sparkle)), (4.0, COIN)];

pub struct LiXi {
    from_x: f32,
    to_x: f32,
    cursor_x: f32,
    tapped: bool,
}

impl LiXi {
    pub fn new(ctx: &EntranceCtx<'_>, _rng: &mut fastrand::Rng) -> Event<LiXi> {
        let stage = super::Stage::new(ctx);
        let side = stage.toward_room(ctx.cursor.x);
        let to_x = stage.clamp_x(ctx.cursor.x + side * BESIDE_W * stage.actor.0);
        let from_x = stage.clamp_x(to_x + side * WALK_IN_W * stage.actor.0);
        Event::start(LiXi { from_x, to_x, cursor_x: ctx.cursor.x, tapped: false }, ctx)
    }
}

impl Script for LiXi {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &BLESSING
    }

    fn tapped(&mut self, _t: f32, _at: PointF) {
        self.tapped = true;
    }

    fn burst_now(&mut self) -> Option<Particle> {
        std::mem::take(&mut self.tapped).then_some(Particle::Coin)
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let x = lerp(self.from_x, self.to_x, ease_in_out(progress(t - WALK_FROM_S, OFFER_FROM_S - WALK_FROM_S)));
        let feet = PointF::new(x, st.floor());
        let flip = self.cursor_x < x;
        let (pose, expr) = if t < OFFER_FROM_S {
            let moving = t >= WALK_FROM_S && (self.to_x - self.from_x).abs() > 1.0;
            (if moving { st.walk(x - self.from_x) } else { Pose::Stand }, Expression::Happy)
        } else if t < OFFER_END_S {
            (Pose::HighFive, Expression::Elated)
        } else {
            (Pose::Wave { phase: ((t - OFFER_END_S) / WAVE_CYCLE_S).fract() }, Expression::Happy)
        };
        let mut d = actor(feet, pose, expr, flip);
        d.held = Some(HeldProp::RedEnvelope);
        if t >= OFFER_FROM_S {
            d.props.push(PropSpec { prop: Prop::LiXi { t }, at: feet });
        }
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::LiXi);
    }
}
