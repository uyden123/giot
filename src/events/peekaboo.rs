//! Ú òa ba góc màn hình. Giọt peeks out from three screen corners in turn (`clip_in` on the monitor edge), ending with a wave at the third.

use super::{actor, Event, Moment, Script, POP_S};
use crate::anim::{ease_out_back, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use std::f32::consts::PI;

const STOPS: usize = 3;
const STOP_S: f32 = 2.6;
const LENGTH_S: f32 = STOP_S * STOPS as f32;
/// Sliding in and out of each corner.
const SLIDE_S: f32 = POP_S;
/// Feet x offset from the side edge, in actor widths: hidden, and peeking.
const HIDDEN_W: f32 = -0.55;
const PEEK_W: f32 = 0.2;
/// Feet y offset below the top edge when hanging from the third corner, in actor heights: hidden, and peeking.
const HIDDEN_TOP_H: f32 = -1.1;
const PEEK_TOP_H: f32 = -0.5;
const WAVE_CYCLE_S: f32 = 0.4;

pub struct Peekaboo;

impl Peekaboo {
    pub fn new(ctx: &EntranceCtx<'_>, _rng: &mut fastrand::Rng) -> Event<Peekaboo> {
        Event::start(Peekaboo, ctx)
    }
}

/// 0 hidden .. 1 peeking, over one stop: slides in, holds, slides out.
fn shown(local: f32) -> f32 {
    if local < SLIDE_S {
        ease_out_back(progress(local, SLIDE_S))
    } else if local > STOP_S - SLIDE_S {
        let p = progress(local - (STOP_S - SLIDE_S), SLIDE_S);
        1.0 - p * p
    } else {
        1.0
    }
}

impl Script for Peekaboo {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn pops(&self) -> bool {
        false
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let (w, h) = st.actor;
        let stop = ((t / STOP_S) as usize).min(STOPS - 1);
        let local = t - stop as f32 * STOP_S;
        let k = shown(local);
        let reach = HIDDEN_W + (PEEK_W - HIDDEN_W) * k;
        let mut d = match stop {
            0 => actor(PointF::new(st.work.left + reach * w, st.floor()), Pose::Stand, Expression::Curious, false),
            1 => actor(PointF::new(st.work.right - reach * w, st.floor()), Pose::Stand, Expression::Shy, true),
            _ => {
                let drop = HIDDEN_TOP_H + (PEEK_TOP_H - HIDDEN_TOP_H) * k;
                let feet = PointF::new(st.work.right - 0.3 * w, st.work.top - drop * h);
                let mut d = actor(feet, Pose::Wave { phase: (local / WAVE_CYCLE_S).fract() }, Expression::Happy, true);
                d.rotation = PI;
                d
            }
        };
        d.clip_in = Some(st.work);
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Peekaboo);
    }
}
