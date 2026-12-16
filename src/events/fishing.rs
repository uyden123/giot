//! Câu cá bên mép taskbar. Giọt sits on the taskbar edge and fishes (`Pose::Fish`, `HeldProp::FishingRod`, `Prop::Bobber`); a tug, a small fish, a happy hop.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::{HeldProp, Pose};
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec, Prop::Splash};
use std::f32::consts::{PI, TAU};

const LENGTH_S: f32 = 8.4;
const WAIT_END_S: f32 = 2.2;
const TUG_END_S: f32 = 3.4;
const REEL_END_S: f32 = 4.4;
const CATCH_END_S: f32 = 5.0;
const HOP_END_S: f32 = 6.6;
const HOP_S: f32 = 0.55;
const HOP_H: f32 = 0.3;
/// The bobber floats this far out from the feet (actor widths) and this far below the surface line (actor heights).
const CAST_W: f32 = 1.15;
const SEA_DEPTH_H: f32 = 0.3;
const CATCH_CUE: [(f32, Cue); 1] = [(CATCH_END_S, Cue::Burst(Particle::Sparkle))];

pub struct Fishing {
    x: f32,
    dir: f32,
}

impl Fishing {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Event<Fishing> {
        let stage = super::Stage::new(ctx);
        let x = stage.lane_x(rng);
        Event::start(Fishing { x, dir: stage.toward_room(x) }, ctx)
    }
}

impl Script for Fishing {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &CATCH_CUE
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let (w, h) = st.actor;
        let flip = self.dir < 0.0;
        let hop = (CATCH_END_S..HOP_END_S).contains(&t);
        let since_catch = t - CATCH_END_S;
        let up = if hop { HOP_H * h * (PI * (since_catch / HOP_S).fract()).sin() } else { 0.0 };
        let feet = PointF::new(self.x, st.floor() - up);
        let fish_phase = if t < WAIT_END_S {
            0.3 * progress(t, WAIT_END_S)
        } else if t < TUG_END_S {
            lerp(0.3, 0.6, progress(t - WAIT_END_S, TUG_END_S - WAIT_END_S))
        } else {
            lerp(0.6, 0.9, progress(t - TUG_END_S, REEL_END_S - TUG_END_S))
        };
        let (pose, expr) = if hop {
            (if up > 0.05 * h { Pose::Jump } else { Pose::Stand }, Expression::Elated)
        } else if t >= HOP_END_S {
            (Pose::Stand, Expression::Happy)
        } else {
            (Pose::Fish { phase: fish_phase.clamp(0.0, 1.0) }, if (WAIT_END_S..REEL_END_S).contains(&t) { Expression::Startled } else { Expression::Curious })
        };
        let mut d = actor(feet, pose, expr, flip);
        d.held = Some(HeldProp::FishingRod);
        d.clip_in = Some(st.rect);
        if t < CATCH_END_S {
            let tip = m.anchors(Pose::Fish { phase: fish_phase.clamp(0.0, 1.0) }, feet, flip).cup.offset(self.dir * 0.55 * w, -0.3 * h);
            let sea = (st.floor() + SEA_DEPTH_H * h).min(st.rect.bottom - 14.0 * st.scale);
            let out = self.x + self.dir * CAST_W * w;
            let reeled = ease_in_out(progress(t - TUG_END_S, REEL_END_S - TUG_END_S));
            let dip = if t < WAIT_END_S {
                0.06 * (1.0 + (TAU * t).sin())
            } else if t < REEL_END_S {
                0.9 * (TAU * 3.5 * (t - WAIT_END_S)).sin().abs()
            } else {
                0.0
            };
            let at = PointF::new(lerp(out, self.x + self.dir * 0.5 * w, reeled), sea);
            d.props.push(PropSpec { prop: Prop::Bobber { dip, from: tip }, at });
        } else if since_catch < crate::render::props::SPLASH_DURATION_S {
            let sea = (st.floor() + SEA_DEPTH_H * h).min(st.rect.bottom - 14.0 * st.scale);
            d.props.push(PropSpec { prop: Splash { t: since_catch }, at: PointF::new(self.x + self.dir * 0.5 * w, sea) });
        }
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Fishing);
    }
}
