//! Thổi bong bóng xà phòng. Giọt blows soap bubbles with a wand (`HeldProp::BubbleWand`); the bubbles (`Prop::SoapBubble`) drift up and a left click on one pops it (`Reaction::Tapped`), the rest pop on their own at the end.

use super::{actor, Event, Moment, Script};
use crate::anim::ease_out_cubic;
use crate::character::expression::Expression;
use crate::character::{HeldProp, Pose};
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::TAU;

const LENGTH_S: f32 = 8.4;
const COUNT: usize = 10;
const FIRST_BLOW_S: f32 = 1.0;
const BLOW_GAP_S: f32 = 0.55;
/// Bubbles still alive pop together at this second.
const ALL_POP_S: f32 = 7.6;
const SWELL_S: f32 = 0.14;
const RISE_LOGICAL_PER_S: f32 = 40.0;
/// A tap within this many logical px of a bubble's edge pops it.
const TAP_SLACK_LOGICAL: f32 = 8.0;

#[derive(Clone, Copy)]
struct Bubble {
    born: f32,
    life: f32,
    radius: f32,
    popped: Option<f32>,
}

impl Bubble {
    fn pops_at(&self) -> f32 {
        self.popped.unwrap_or((self.born + self.life).min(ALL_POP_S))
    }
}

pub struct SoapBubbles {
    x: f32,
    dir: f32,
    bubbles: [Bubble; COUNT],
    wand: PointF,
    scale: f32,
}

impl SoapBubbles {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<SoapBubbles> {
        let stage = super::Stage::new(ctx);
        let x = stage.lane_x(rng);
        let bubbles = std::array::from_fn(|i| Bubble {
            born: FIRST_BLOW_S + BLOW_GAP_S * i as f32,
            life: 2.6 + rng.f32(),
            radius: 5.0 + 8.0 * rng.f32(),
            popped: None,
        });
        Event::start(SoapBubbles { x, dir: stage.toward_room(x), bubbles, wand: PointF::new(x, stage.floor()), scale: stage.scale }, ctx)
    }

    fn center(&self, i: usize, age: f32) -> PointF {
        let s = self.scale;
        let sway = 12.0 * (1.6 * age + i as f32).sin();
        PointF::new(self.wand.x + self.dir * (10.0 * age + sway) * s, self.wand.y - RISE_LOGICAL_PER_S * age * s)
    }

    /// Drawn radius in logical px, and whether the bubble is still on screen at `t`.
    fn shape(&self, b: &Bubble, t: f32) -> Option<f32> {
        let age = t - b.born;
        let pop = b.pops_at();
        if age < 0.0 || t >= pop + SWELL_S {
            return None;
        }
        let grown = b.radius * (0.45 + 0.55 * ease_out_cubic(age / 0.6));
        Some(if t >= pop { grown * (1.0 + 0.5 * (t - pop) / SWELL_S) } else { grown })
    }
}

impl Script for SoapBubbles {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        self.scale = st.scale;
        let feet = PointF::new(self.x, st.floor());
        let flip = self.dir < 0.0;
        self.wand = m.anchors(Pose::Stand, feet, flip).cup;
        let blowing = t >= FIRST_BLOW_S && t < FIRST_BLOW_S + BLOW_GAP_S * COUNT as f32;
        let mut d = actor(feet, Pose::Stand, if t >= ALL_POP_S { Expression::Elated } else { Expression::Happy }, flip);
        d.held = Some(HeldProp::BubbleWand);
        if blowing {
            d.squash = 1.0 + 0.05 * (TAU * (t - FIRST_BLOW_S) / BLOW_GAP_S).sin();
        }
        for (i, b) in self.bubbles.iter().enumerate() {
            if let Some(radius) = self.shape(b, t) {
                d.props.push(PropSpec { prop: Prop::SoapBubble { t: t - b.born, radius }, at: self.center(i, t - b.born) });
            }
        }
        d
    }

    fn tapped(&mut self, t: f32, at: PointF) {
        let slack = TAP_SLACK_LOGICAL * self.scale;
        let hit = (0..COUNT)
            .filter(|&i| t < self.bubbles[i].pops_at())
            .filter_map(|i| self.shape(&self.bubbles[i], t).map(|r| (i, self.center(i, t - self.bubbles[i].born).dist(at) - r * self.scale)))
            .filter(|(_, gap)| *gap <= slack)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = hit {
            self.bubbles[i].popped = Some(t);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::SoapBubbles);
    }
}
