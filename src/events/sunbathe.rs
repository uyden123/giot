//! Tắm nắng. Summer: Giọt lies on a towel (`Prop::Towel`, `Prop::Sun`, `Pose::Sunbathe`) with sunglasses, fanning herself.

use super::{actor, Event, Moment, Script};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};

const LENGTH_S: f32 = 9.0;
const FANS_PER_S: f32 = 0.5;
/// The towel lies this many logical px under the feet so the body is not hidden by it.
const TOWEL_DROP_LOGICAL: f32 = 4.0;
/// The sun hangs this far above the floor (actor heights) and beside her (actor widths); `Prop::Sun` is drawn this many logical px above its anchor.
const SUN_H: f32 = 2.3;
const SUN_BESIDE_W: f32 = 1.3;
const SUN_CENTER_LOGICAL: f32 = 48.0;
const SUN_TOP_MARGIN_LOGICAL: f32 = 60.0;

pub struct Sunbathe {
    x: f32,
    dir: f32,
}

impl Sunbathe {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<Sunbathe> {
        let stage = super::Stage::new(ctx);
        let x = stage.lane_x(rng);
        Event::start(Sunbathe { x, dir: stage.toward_room(x) }, ctx)
    }
}

impl Script for Sunbathe {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn props_while_popping(&self) -> bool {
        true
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let (w, h) = st.actor;
        let feet = PointF::new(self.x, st.floor());
        let mut d = actor(feet, Pose::Sunbathe { phase: (t * FANS_PER_S).fract() }, Expression::Blissful, self.dir < 0.0);
        d.props.push(PropSpec { prop: Prop::Towel, at: feet.offset(0.0, TOWEL_DROP_LOGICAL * st.scale) });
        let sun_y = (st.floor() - SUN_H * h).max(st.work.top + SUN_TOP_MARGIN_LOGICAL * st.scale);
        let sun_x = (self.x + self.dir * SUN_BESIDE_W * w).clamp(st.work.left, st.work.right);
        d.props.push(PropSpec { prop: Prop::Sun { t }, at: PointF::new(sun_x, sun_y + SUN_CENTER_LOGICAL * st.scale) });
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Sunbathe);
    }
}
