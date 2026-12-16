//! Đọc sách. Giọt sits and reads (`Pose::Read`, `HeldProp::Book`), turns a page, glances at the cursor.

use super::{actor, Event, Moment, Script};
use crate::character::expression::Expression;
use crate::character::{HeldProp, Pose};
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;

const LENGTH_S: f32 = 9.0;
const READ_FROM_S: f32 = 0.6;
const PAGE_S: f32 = 3.5;
const GLANCE_FROM_S: f32 = 5.4;
const GLANCE_END_S: f32 = 6.6;

pub struct ReadBook {
    x: f32,
    dir: f32,
}

impl ReadBook {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<ReadBook> {
        let stage = super::Stage::new(ctx);
        let x = stage.lane_x(rng);
        Event::start(ReadBook { x, dir: stage.toward_room(x) }, ctx)
    }
}

impl Script for ReadBook {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let t = m.t;
        let feet = PointF::new(self.x, m.stage.floor());
        let glancing = (GLANCE_FROM_S..GLANCE_END_S).contains(&t);
        let flip = if glancing { m.ctx.cursor.x < self.x } else { self.dir < 0.0 };
        let phase = ((t - READ_FROM_S).max(0.0) / PAGE_S).fract();
        let mut d = actor(feet, Pose::Read { phase }, if glancing { Expression::Curious } else { Expression::Happy }, flip);
        d.held = Some(HeldProp::Book);
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::ReadBook);
    }
}
