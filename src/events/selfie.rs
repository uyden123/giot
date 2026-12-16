//! Chụp ảnh tự sướng cùng con trỏ. Giọt walks next to the cursor and takes a selfie (`Pose::Selfie`, `HeldProp::Camera`, `Prop::Flash`); the shot is framed around `EntranceCtx::cursor`.

use super::{actor, Cue, Event, Moment, Script};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::{HeldProp, Pose};
use crate::entrance::{ActorDirective, EntranceCtx};
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec, FLASH_DURATION_S};

const LENGTH_S: f32 = 7.0;
const WALK_FROM_S: f32 = 0.6;
const POSE_FROM_S: f32 = 1.8;
const POSE_S: f32 = 2.6;
/// The pose fires the shutter at 0.6 of its phase.
const FLASH_S: f32 = POSE_FROM_S + POSE_S * 0.6;
const POSE_END_S: f32 = POSE_FROM_S + POSE_S;
/// Distance beside the cursor and the length of the walk-in, in actor widths.
const BESIDE_W: f32 = 0.9;
const WALK_IN_W: f32 = 1.6;
const SHOT_CUE: [(f32, Cue); 1] = [(FLASH_S + 0.1, Cue::Burst(Particle::Sparkle))];

pub struct Selfie {
    from_x: f32,
    to_x: f32,
    cursor_x: f32,
}

impl Selfie {
    pub fn new(ctx: &EntranceCtx<'_>, _rng: &mut fastrand::Rng) -> Event<Selfie> {
        let stage = super::Stage::new(ctx);
        let side = stage.toward_room(ctx.cursor.x);
        let to_x = stage.clamp_x(ctx.cursor.x + side * BESIDE_W * stage.actor.0);
        let from_x = stage.clamp_x(to_x + side * WALK_IN_W * stage.actor.0);
        Event::start(Selfie { from_x, to_x, cursor_x: ctx.cursor.x }, ctx)
    }
}

impl Script for Selfie {
    fn length(&self) -> f32 {
        LENGTH_S
    }

    fn cues(&self) -> &'static [(f32, Cue)] {
        &SHOT_CUE
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective {
        let (st, t) = (m.stage, m.t);
        let x = lerp(self.from_x, self.to_x, ease_in_out(progress(t - WALK_FROM_S, POSE_FROM_S - WALK_FROM_S)));
        let feet = PointF::new(x, st.floor());
        let flip = self.cursor_x < x;
        let posing = (POSE_FROM_S..POSE_END_S).contains(&t);
        let pose = if posing {
            Pose::Selfie { phase: progress(t - POSE_FROM_S, POSE_S) }
        } else if t < POSE_FROM_S && (self.to_x - self.from_x).abs() > 1.0 {
            st.walk(x - self.from_x)
        } else {
            Pose::Stand
        };
        let mut d = actor(feet, pose, if t < POSE_FROM_S { Expression::Curious } else { Expression::Happy }, flip);
        d.held = Some(HeldProp::Camera);
        let since = t - FLASH_S;
        if (0.0..FLASH_DURATION_S).contains(&since) {
            d.props.push(PropSpec { prop: Prop::Flash { t: since }, at: m.anchors(Pose::Selfie { phase: 0.6 }, feet, flip).cup });
        }
        d
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn render_sheet() {
        crate::events::sheet::event_sheet(crate::events::EventKind::Selfie);
    }
}
