//! `vine_swing` entrance (relationship level 3+, weight 2). Swings in from the top on a vine (`Prop::Vine`, `Pose::Swing`), lets go at the end of the arc, lands with a squash; the exit climbs the vine.
//! The shared lifecycle and `react_len` come from `entrance/mod.rs`; Enter and Peek last at most 1.5 s and 2.5 s, Exit at most 1.2 s (§ Entrance contract).

use super::{body_offset, head_anchor, posed, react_beat, rotate, ActorDirective, Entrance, EntranceCtx, EntranceEvent, Lifecycle, Phase, Reaction, Timing};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::PI;

const TIMING: Timing = Timing { enter: 1.3, peek: 2.0, exit: 1.2 };

/// Swing angle at the start of Enter (radians from straight down); the vine hangs from a point off to the entry side.
const START_ANGLE: f32 = 1.35;
/// Farthest the apex may swing; the horizontal reach is also capped at this share of the work-area width.
const APEX_ANGLE: f32 = 0.7;
const REACH_SHARE: f32 = 0.45;
const PIVOT_MIN: f32 = 0.3;
const PIVOT_SPAN: f32 = 0.1;
/// Shortest vine, actor heights.
const MIN_VINE: f32 = 0.5;
const FALL_S: f32 = 0.35;
const LAND_S: f32 = 0.3;
const LAND_SQUASH: f32 = 0.18;
const WAVE_FROM_S: f32 = 0.9;
/// The let-go vine whips back and retracts over this long.
const RETRACT_S: f32 = 0.7;
const WHIP_BACK: f32 = 0.3;
const GRAB_S: f32 = 0.25;
/// Feet height above the work-area top once she is out of sight, actor heights.
const OUT_CLEAR: f32 = 0.25;
const KEEP_INSIDE: f32 = 0.6;

pub struct VineSwing {
    life: Lifecycle,
    /// The entry side: she swings in from the left of the vine's anchor.
    from_left: bool,
    pivot: f32,
    landed: bool,
    /// Feet x on the floor after the drop; React, Talk and Exit stay there.
    land_x: f32,
}

/// The vine and the swing, derived from the current frame's body and monitor.
struct Swing {
    top: PointF,
    len: f32,
    /// Feet relative to the grip when hanging straight.
    feet_off: PointF,
    start: f32,
    apex: f32,
}

impl Swing {
    fn of(ctx: &EntranceCtx<'_>, pivot: f32, from_left: bool) -> Swing {
        let work = ctx.monitor.work;
        let h = ctx.actor.1;
        let hand = body_offset(ctx, Pose::Swing { phase: 0.0 }, |b| b.hand);
        let feet_off = PointF::new(-hand.x, -hand.y);
        let len = (work.height() - feet_off.y).max(MIN_VINE * h);
        let side = if from_left { -1.0 } else { 1.0 };
        let apex = APEX_ANGLE.min((REACH_SHARE * work.width() / len).clamp(0.0, 0.95).asin());
        Swing { top: PointF::new(work.left + pivot * work.width(), work.top), len, feet_off, start: side * START_ANGLE, apex: -side * apex }
    }

    fn grip(&self, angle: f32, len: f32) -> PointF {
        self.top.offset(len * angle.sin(), len * angle.cos())
    }

    /// Feet for a body hanging from `grip` with the vine at `angle`.
    fn feet(&self, grip: PointF, angle: f32) -> PointF {
        let v = rotate(self.feet_off, -angle);
        grip.offset(v.x, v.y)
    }
}

impl VineSwing {
    pub fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> VineSwing {
        let from_left = rng.bool();
        let frac = PIVOT_MIN + PIVOT_SPAN * rng.f32();
        VineSwing { life: Lifecycle::new(), from_left, pivot: if from_left { frac } else { 1.0 - frac }, landed: false, land_x: 0.0 }
    }
}

impl Entrance for VineSwing {
    fn phase(&self) -> Phase {
        self.life.phase()
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.life.tick(dt, TIMING);
        let phase = self.life.phase();
        let t = self.life.t();
        let (w, h) = ctx.actor;
        let work = ctx.monitor.work;
        let floor = work.bottom;
        let swing = Swing::of(ctx, self.pivot, self.from_left);
        let apex_feet = swing.feet(swing.grip(swing.apex, swing.len), swing.apex);
        let land_x = apex_feet.x.clamp(work.left + KEEP_INSIDE * w, work.right - KEEP_INSIDE * w);
        let mut events = self.life.take_events();
        let mut expr = None;
        let mut pose = Pose::Stand;
        let mut squash = 1.0;
        let mut rotation = 0.0;
        let mut feet = PointF::new(land_x, floor);
        // The vine as (top point, angle, length) when one is drawn this frame.
        let mut vine: Option<(PointF, f32, f32)> = None;
        match phase {
            Phase::Enter => {
                expr = self.life.tease(Expression::Elated);
                let p = progress(t, TIMING.enter);
                let angle = lerp(swing.start, swing.apex, 0.5 - 0.5 * (PI * p).cos());
                rotation = -angle;
                feet = swing.feet(swing.grip(angle, swing.len), angle);
                pose = Pose::Swing { phase: p };
                vine = Some((swing.top, angle, swing.len));
            }
            Phase::Peek => {
                let fall = progress(t, FALL_S);
                if t < FALL_S {
                    expr = self.life.tease(Expression::Startled);
                    pose = Pose::Fall;
                    squash = 1.05;
                    rotation = -swing.apex * (1.0 - ease_in_out(fall));
                    feet = PointF::new(lerp(apex_feet.x, land_x, fall), lerp(apex_feet.y, floor, fall * fall).min(floor));
                } else {
                    expr = self.life.tease(Expression::Elated);
                    squash = 1.0 - LAND_SQUASH * (PI * progress(t - FALL_S, LAND_S)).sin();
                    if t >= WAVE_FROM_S {
                        pose = Pose::Wave { phase: ((t - WAVE_FROM_S) / super::WAVE_CYCLE_S).fract() };
                    }
                    if !std::mem::replace(&mut self.landed, true) {
                        events.push(EntranceEvent::Burst(Particle::Dust));
                    }
                }
                let q = ease_in_out(progress(t, RETRACT_S));
                if q < 1.0 {
                    vine = Some((swing.top, lerp(swing.apex, -swing.apex * WHIP_BACK, q), swing.len * (1.0 - q)));
                }
            }
            Phase::Talk => {}
            Phase::React => {
                let beat = react_beat(self.life.outcome(), t);
                (pose, squash) = (beat.pose.unwrap_or(Pose::Stand), beat.squash);
                feet.y = floor - beat.lift * h;
            }
            Phase::Exit | Phase::Done => {
                let climb = if phase == Phase::Done { 1.0 } else { ease_in_out(progress(t - GRAB_S, TIMING.exit - GRAB_S)) };
                pose = Pose::Swing { phase: progress(t, TIMING.exit) };
                feet.y = lerp(floor, work.top - OUT_CLEAR * h, climb);
            }
        }
        if matches!(phase, Phase::Peek | Phase::Talk | Phase::React | Phase::Exit | Phase::Done) {
            self.land_x = land_x;
        }
        let mut d = ActorDirective { pose, expr, rotation, squash, clip_in: Some(work), events, ..ActorDirective::at(feet) };
        if matches!(phase, Phase::Exit) {
            let hand = posed((ctx.body)(d.pose, d.feet).hand, d.feet, d.flip_x, d.rotation);
            if hand.y > work.top {
                vine = Some((PointF::new(hand.x, work.top), 0.0, hand.y - work.top));
            }
        }
        if let Some((top, angle, len)) = vine.filter(|(_, _, len)| *len > 0.0) {
            let at = if matches!(phase, Phase::Enter | Phase::Exit) {
                posed((ctx.body)(d.pose, d.feet).hand, d.feet, d.flip_x, d.rotation)
            } else {
                top.offset(len * angle.sin(), len * angle.cos())
            };
            d.props.push(PropSpec { prop: Prop::Vine { top }, at });
        }
        if self.life.speaking() {
            d.bubble_anchor = Some(head_anchor(ctx, &d));
        }
        d
    }

    fn react(&mut self, reaction: Reaction) {
        self.life.react(reaction);
    }
}

#[cfg(test)]
mod tests {
    use super::super::posed;
    use super::super::testkit::*;
    use super::*;
    use crate::frame::Edge;

    fn vine(d: &ActorDirective) -> Option<(PointF, PointF)> {
        d.props.iter().find_map(|p| match p.prop {
            Prop::Vine { top } => Some((top, p.at)),
            _ => None,
        })
    }

    #[test]
    fn swings_in_on_a_vine_gripped_at_the_hand_and_lets_go_at_the_end_of_the_arc() {
        for m in all_monitors() {
            let c = ctx(&m, &approx_body);
            for seed in 0..6 {
                let mut e = VineSwing::new(&c, &mut fastrand::Rng::with_seed(seed));
                let frames = full_run(&mut e, &c, 1.0, Reaction::TalkDone);
                let enter: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Enter).collect();
                for f in &enter {
                    assert!(matches!(f.d.pose, Pose::Swing { .. }) && f.d.clip_in == Some(m.work));
                    let (top, at) = vine(&f.d).expect("vine while swinging");
                    assert!((top.y - m.work.top).abs() < 1e-3 && at.y > top.y);
                    let hand = posed(approx_body(f.d.pose, f.d.feet).hand, f.d.feet, f.d.flip_x, f.d.rotation);
                    assert!(hand.dist(at) < 0.01, "gripped at the hand anchor: {hand:?} vs {at:?}");
                }
                let (first, last) = (&enter[0].d, &enter[enter.len() - 1].d);
                assert!(first.rotation * last.rotation < 0.0, "swings across from one side to the other: {} {}", first.rotation, last.rotation);
                assert!(first.feet.x < m.work.left || first.feet.x > m.work.right, "starts out of sight at the side");
                let peek: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Peek).collect();
                assert_eq!(peek[0].d.pose, Pose::Fall, "lets go");
                assert!(peek.windows(2).take(8).all(|w| w[1].d.feet.y >= w[0].d.feet.y - 1e-3), "drops");
                assert!(peek.iter().any(|f| f.d.squash < 0.9) && peek.iter().all(|f| inside_inclusive(&m.rect, f.d.feet)), "lands with a squash");
                assert!(frames.iter().flat_map(|f| &f.d.events).any(|e| *e == EntranceEvent::Burst(Particle::Dust)));
                assert!(vine(&peek.last().expect("peek").d).is_none(), "the vine has retracted");
                let talk = frames.iter().find(|f| f.phase == Phase::Talk).expect("talks");
                assert!((talk.d.feet.y - m.work.bottom).abs() < 1e-3 && talk.d.rotation == 0.0 && talk.d.pose == Pose::Stand);
            }
        }
    }

    #[test]
    fn grabs_the_vine_again_to_climb_out_of_the_top() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = VineSwing::new(&c, &mut fastrand::Rng::with_seed(8));
        let frames = full_run(&mut e, &c, 0.5, Reaction::Later);
        let exit: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Exit).collect();
        let (top, at) = vine(&exit[0].d).expect("the vine comes down");
        assert!((top.x - at.x).abs() < 1e-3, "hangs straight");
        assert!(exit.windows(2).all(|w| w[1].d.feet.y <= w[0].d.feet.y + 1e-3), "only climbs");
        assert!(frames.last().expect("frames").d.feet.y < m.work.top, "out of sight above");
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_vine_swing", crate::entrance::EntranceId::VineSwing);
    }
}
