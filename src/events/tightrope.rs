//! Đi trên dây trên đầu cửa sổ. Giọt balances along a wire (`Pose::Balance`, `Prop::Wire`) strung over the platform window's top edge (`EntranceCtx::platform`), wobbles, makes it across.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::progress;
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{wire_point, Prop, PropSpec};
use std::f32::consts::TAU;

const LENGTH_S: f32 = 9.0;
const WALK_FROM_S: f32 = 0.6;
const WALK_END_S: f32 = 7.0;
const WOBBLE_FROM_S: f32 = 3.0;
const WOBBLE_END_S: f32 = 4.6;
const CALM_WOBBLE: f32 = 0.08;
const BIG_WOBBLE: f32 = 0.5;
const WOBBLE_HZ: f32 = 1.6;
/// The wire hangs this far above the window's top edge, in logical px.
const WIRE_LIFT_LOGICAL: f32 = 6.0;
/// Narrowest wire, in actor widths, when the window top is too short to span.
const MIN_SPAN_W: f32 = 1.5;
const DONE_CUE: [(f32, Cue); 1] = [(WALK_END_S, Cue::Burst(Particle::Sparkle))];

pub struct Tightrope {
    start: PointF,
    end: PointF,
}

impl Tightrope {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<Tightrope> {
        let stage = super::Stage::new(ctx);
        let (w, scale) = (stage.actor.0, stage.scale);
        let (left, right, top) = ctx.platform.map_or((stage.work.left, stage.work.right, stage.floor()), |p| (p.frame.left, p.frame.right, p.frame.top));
        let (mut lo, mut hi) = ((left.max(stage.work.left) + 0.6 * w), (right.min(stage.work.right) - 0.6 * w));
        if hi - lo < MIN_SPAN_W * w {
            let mid = (left.max(stage.work.left) + right.min(stage.work.right)) * 0.5;
            (lo, hi) = (mid - 0.5 * MIN_SPAN_W * w, mid + 0.5 * MIN_SPAN_W * w);
        }
        let y = top - WIRE_LIFT_LOGICAL * scale;
        let (a, b) = (PointF::new(lo, y), PointF::new(hi, y));
        let (start, end) = if rng.bool() { (a, b) } else { (b, a) };
        Event::start(Tightrope { start, end }, ctx)
    }

    fn wobble(t: f32) -> f32 {
        let big = (WOBBLE_FROM_S..WOBBLE_END_S).contains(&t);
        (if big { BIG_WOBBLE } else { CALM_WOBBLE }) * (TAU * WOBBLE_HZ * t).sin()
    }
}

impl Script for Tightrope {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn props_while_popping(&self) -> bool {
        true
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &DONE_CUE
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let wobble = Tightrope::wobble(t);
        let s = progress(t - WALK_FROM_S, WALK_END_S - WALK_FROM_S);
        let on_wire = wire_point(self.start, self.end, wobble, s, st.scale);
        let feet = PointF::new(on_wire.x, on_wire.y.min(st.floor()));
        let flip = self.end.x < self.start.x;
        let shaky = (WOBBLE_FROM_S..WOBBLE_END_S).contains(&t);
        let (pose, expr) = if t >= WALK_END_S {
            (Pose::Cheer { phase: ((t - WALK_END_S) * 1.5).fract() }, Expression::Elated)
        } else {
            (Pose::Balance { phase: (t * 1.2).fract() }, if shaky { Expression::Panicked } else { Expression::Determined })
        };
        let mut d = actor(feet, pose, expr, flip);
        d.rotation = if t < WALK_END_S { 0.5 * wobble } else { 0.0 };
        d.props.push(PropSpec { prop: Prop::Wire { to: self.end, wobble }, at: self.start });
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Tightrope);
    }
}
