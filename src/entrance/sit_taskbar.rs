//! `sit_taskbar`: walks in along the taskbar's inner edge dragging a water bottle taller than itself, sits on the edge swinging its legs and drinks "ực ực" (`Prop::BigBottle`, `Pose::Sit`/`Pose::Drink`). On a side or top taskbar that edge is its floor (gravity toward the taskbar). `clip_in` = monitor rect: the dangling legs may cover the taskbar, nothing reaches a neighbor monitor.

use super::{head_anchor, react_beat, ActorDirective, Entrance, EntranceCtx, Lifecycle, Phase, Reaction, TaskbarEdge, Timing};
use crate::anim::{ease_in_out, lerp, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::PI;

const TIMING: Timing = Timing { enter: 1.5, peek: 2.5, exit: 1.2 };

// Peek beats, seconds.
const SIT_DOWN_S: f32 = 0.35;
const DRINK_START: f32 = 1.25;
/// Part of the drink spent raising (and lowering) the bottle.
const BOTTLE_RAISE: f32 = 0.2;

const SWING_CYCLE_S: f32 = 0.6;
const TALK_SWING_CYCLE_S: f32 = 1.2;
const STEP_S: f32 = 0.3;
const STAND_UP_S: f32 = 0.25;

/// Bottle base distance from the feet, toward the end Giọt came from, actor widths.
const BOTTLE_GAP: f32 = 0.9;
/// Feet beyond the edge end when out of sight, actor widths (the bottle trails further out).
const HIDDEN: f32 = 0.65;
/// Sitting spot measured from the entry end, actor widths.
const SPOT_MIN: f32 = 1.3;
const SPOT_SPAN: f32 = 1.1;

// Bottle tilt toward Giọt, radians.
const DRAG_TILT: f32 = 0.3;
const DRINK_TILT: f32 = 0.55;

pub struct SitTaskbar {
    life: Lifecycle,
    /// Walks in from the edge's start (its local -x end) rather than its end.
    from_start: bool,
    spot: f32,
    /// Distance from the entry end (actor widths) at the last Enter/Peek/Talk frame.
    rest: f32,
}

impl SitTaskbar {
    pub fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> SitTaskbar {
        SitTaskbar { life: Lifecycle::new(), from_start: rng.bool(), spot: SPOT_MIN + rng.f32() * SPOT_SPAN, rest: -HIDDEN }
    }
}

/// Bottle raised to the mouth over the middle of the drink.
fn drink_tilt(p: f32) -> f32 {
    DRINK_TILT * ease_in_out(p / BOTTLE_RAISE).min(ease_in_out((1.0 - p) / BOTTLE_RAISE))
}

impl Entrance for SitTaskbar {
    fn phase(&self) -> Phase {
        self.life.phase()
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.life.tick(dt, TIMING);
        let phase = self.life.phase();
        let t = self.life.t();
        let (w, h) = ctx.actor;
        let edge = TaskbarEdge::of(ctx.monitor);
        let dir = if self.from_start { 1.0 } else { -1.0 };
        let spot = self.spot.min((2.0 * edge.half_len / w - 1.0).max(0.0));
        let walking = Pose::Walk { phase: (t / STEP_S).fract() };
        let sitting = Pose::Sit { swing: (t / TALK_SWING_CYCLE_S).fract() };
        let toward_bottle = dir > 0.0;
        let mut flip_x = !toward_bottle;
        let mut bottle_tilt = 0.0;
        let mut squash = 1.0;
        let mut lift = 0.0;
        let mut expr = None;
        let (dist, pose) = match phase {
            Phase::Enter => {
                expr = self.life.tease(Expression::Determined);
                bottle_tilt = DRAG_TILT;
                (lerp(-HIDDEN, spot, ease_in_out(progress(t, TIMING.enter))), walking)
            }
            Phase::Peek => {
                expr = self.life.tease(Expression::Happy);
                let pose = if t < SIT_DOWN_S {
                    squash = 1.0 - 0.1 * (PI * t / SIT_DOWN_S).sin();
                    Pose::Sit { swing: 0.0 }
                } else if t < DRINK_START {
                    Pose::Sit { swing: ((t - SIT_DOWN_S) / SWING_CYCLE_S).fract() }
                } else {
                    let p = progress(t - DRINK_START, TIMING.peek - DRINK_START);
                    flip_x = toward_bottle;
                    bottle_tilt = drink_tilt(p);
                    Pose::Drink { phase: p }
                };
                (spot, pose)
            }
            Phase::Talk => (spot, sitting),
            Phase::React => {
                let beat = react_beat(self.life.outcome(), t);
                (squash, lift) = (beat.squash, beat.lift);
                (self.rest, beat.pose.unwrap_or(sitting))
            }
            Phase::Exit | Phase::Done => {
                if phase == Phase::Exit && t < STAND_UP_S {
                    (self.rest, Pose::Stand)
                } else {
                    let p = if phase == Phase::Done { 1.0 } else { ease_in_out(progress(t - STAND_UP_S, TIMING.exit - STAND_UP_S)) };
                    flip_x = toward_bottle;
                    bottle_tilt = DRAG_TILT;
                    (lerp(self.rest, -HIDDEN, p), walking)
                }
            }
        };
        if matches!(phase, Phase::Enter | Phase::Peek | Phase::Talk) {
            self.rest = dist;
        }
        let along = |d: f32| -dir * edge.half_len + dir * d * w;
        let feet = edge.at(along(dist), lift * h);
        let bottle = PropSpec { prop: Prop::BigBottle { tilt: edge.rotation + dir * bottle_tilt }, at: edge.at(along(dist - BOTTLE_GAP), 0.0) };
        let mut d = ActorDirective {
            pose,
            expr,
            rotation: edge.rotation,
            squash,
            flip_x,
            props: vec![bottle],
            clip_in: Some(ctx.monitor.rect),
            events: self.life.take_events(),
            ..ActorDirective::at(feet)
        };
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
    use super::super::testkit::*;
    use super::*;
    use crate::geom::PointF;

    fn bottle(d: &ActorDirective) -> Option<(f32, PointF)> {
        d.props.iter().find_map(|p| match p.prop {
            Prop::BigBottle { tilt } => Some((tilt, p.at)),
            _ => None,
        })
    }

    #[test]
    fn walks_in_with_the_bottle_sits_swings_and_drinks_on_any_taskbar() {
        for m in all_monitors() {
            let c = ctx(&m, &approx_body);
            let edge = TaskbarEdge::of(&m);
            for seed in 0..6 {
                let mut e = SitTaskbar::new(&c, &mut fastrand::Rng::with_seed(seed));
                let frames = full_run(&mut e, &c, 1.0, Reaction::Drank);
                assert!(frames.iter().all(|f| f.d.clip_in == Some(m.rect) && f.d.rotation == edge.rotation));
                for f in &frames {
                    let (_, at) = bottle(&f.d).expect("bottle every frame");
                    let height = (at.x - edge.mid.x) * edge.up.x + (at.y - edge.mid.y) * edge.up.y;
                    assert!(height.abs() < 1e-2, "bottle stands on the edge of {:?}", m.taskbar);
                }
                let first = &frames[0].d;
                assert!(!m.rect.contains(first.feet), "walks in from beyond the monitor on {:?}", m.taskbar);
                assert!(frames.iter().filter(|f| f.phase == Phase::Enter).all(|f| matches!(f.d.pose, Pose::Walk { .. })));

                let peek: Vec<&ActorDirective> = frames.iter().filter(|f| f.phase == Phase::Peek).map(|f| &f.d).collect();
                let swings: Vec<f32> = peek.iter().filter_map(|d| if let Pose::Sit { swing } = d.pose { Some(swing) } else { None }).collect();
                assert!(swings.iter().any(|s| *s > 0.4), "legs swing");
                let drinking: Vec<&&ActorDirective> = peek.iter().filter(|d| matches!(d.pose, Pose::Drink { .. })).collect();
                assert!(drinking.len() as f32 * DT > 0.8, "drinks ực ực");
                assert!(drinking.iter().any(|d| bottle(d).is_some_and(|(tilt, _)| (tilt - edge.rotation).abs() > 0.4)), "bottle tipped");
                assert!(drinking.iter().all(|d| d.flip_x != peek[0].flip_x), "turns to the bottle");

                let talk = frames.iter().find(|f| f.phase == Phase::Talk).map(|f| f.d.clone()).expect("talks");
                assert!(matches!(talk.pose, Pose::Sit { .. }));
                let off_edge = (talk.feet.x - edge.mid.x) * edge.up.x + (talk.feet.y - edge.mid.y) * edge.up.y;
                assert!(off_edge.abs() < 1e-2, "sits on the edge of {:?}", m.taskbar);
                assert!(m.work.contains(talk.bubble_anchor.expect("anchor")), "head points into the work area on {:?}", m.taskbar);
                assert!(frames.iter().any(|f| f.phase == Phase::React && f.d.pose == Pose::Jump), "hops for the drink");
                assert!(!m.rect.contains(frames.last().expect("frames").d.feet), "walks back out");
            }
        }
    }
}
