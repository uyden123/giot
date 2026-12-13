//! `rise_taskbar`: rises from the taskbar's inner edge (any taskbar side; "up" points away from the taskbar): crown and eyes first, glances left and right, then pops up with ease-out-back (`clip_in` = work area).

use super::{
    body_offset, head_anchor, hop, react_beat, ActorDirective, Beat, Entrance, EntranceCtx, Lifecycle, Phase, Reaction, TaskbarEdge,
    Timing,
};
use crate::anim::{ease_in_out, ease_out_back, ease_out_cubic, lerp, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use std::f32::consts::PI;

const TIMING: Timing = Timing { enter: 1.5, peek: 1.0, exit: 0.9 };

// Enter beats, seconds.
const RISE_S: f32 = 0.45;
const GLANCE_S: f32 = 0.3;
const POP_START: f32 = RISE_S + 2.0 * GLANCE_S;

const GLANCE_TILT: f32 = 0.15;
/// Eyes clear of the edge while peeking, actor heights.
const EYES_CLEAR: f32 = 0.1;
/// Out of sight behind the taskbar, actor heights below the edge (room for a hat).
const HIDDEN_DEPTH: f32 = 1.25;
/// Where along the edge Giọt rises, as a fraction of its half length either side of the middle.
const ALONG_SPAN: f32 = 0.6;

pub struct RiseTaskbar {
    life: Lifecycle,
    along: f32,
    /// Height above the edge (actor heights) at the last Enter/Peek/Talk frame; React and Exit start from it.
    rest: f32,
}

impl RiseTaskbar {
    pub fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> RiseTaskbar {
        RiseTaskbar { life: Lifecycle::new(), along: (rng.f32() * 2.0 - 1.0) * ALONG_SPAN, rest: -HIDDEN_DEPTH }
    }
}

/// Height, lean, flip, beat and expression of the Enter script: rise to the eyes, glance both ways, pop out.
fn enter(t: f32, peek_rise: f32) -> (f32, f32, bool, Beat, Expression) {
    if t < RISE_S {
        (lerp(-HIDDEN_DEPTH, peek_rise, ease_out_cubic(t / RISE_S)), 0.0, false, Beat::REST, Expression::Curious)
    } else if t < POP_START {
        let looking_back = t >= RISE_S + GLANCE_S;
        let q = ((t - RISE_S) / GLANCE_S).fract();
        let lean = GLANCE_TILT * (PI * q).sin() * if looking_back { -1.0 } else { 1.0 };
        (peek_rise, lean, looking_back, Beat::REST, Expression::Curious)
    } else {
        let p = progress(t - POP_START, TIMING.enter - POP_START);
        let beat = Beat { lift: 0.0, squash: 1.0 + 0.15 * (PI * p).sin(), pose: (p < 0.8).then_some(Pose::Jump) };
        (lerp(peek_rise, 0.0, ease_out_back(p)), 0.0, false, beat, Expression::Happy)
    }
}

/// The landing squash of the pop, then one small hop of joy.
fn ta_da(t: f32) -> Beat {
    if t < 0.2 {
        Beat { squash: 1.0 - 0.15 * (PI * t / 0.2).sin(), ..Beat::REST }
    } else {
        hop(t - 0.35, 0.4, 0.12)
    }
}

impl Entrance for RiseTaskbar {
    fn phase(&self) -> Phase {
        self.life.phase()
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.life.tick(dt, TIMING);
        let phase = self.life.phase();
        let t = self.life.t();
        let h = ctx.actor.1;
        let edge = TaskbarEdge::of(ctx.monitor);
        let eyes_height = -body_offset(ctx, Pose::Stand, |b| b.eyes).y / h;
        let mut lean = 0.0;
        let mut flip_x = false;
        let mut expr = None;
        let (rise, beat) = match phase {
            Phase::Enter => {
                let (rise, l, f, beat, e) = enter(t, EYES_CLEAR - eyes_height);
                (lean, flip_x, expr) = (l, f, self.life.tease(e));
                (rise, beat)
            }
            Phase::Peek => {
                expr = self.life.tease(Expression::Happy);
                (0.0, ta_da(t))
            }
            Phase::Talk => (0.0, Beat::REST),
            Phase::React => (self.rest, react_beat(self.life.outcome(), t)),
            Phase::Exit | Phase::Done => {
                let p = if phase == Phase::Done { 1.0 } else { ease_in_out(progress(t, TIMING.exit)) };
                (lerp(self.rest, -HIDDEN_DEPTH, p), Beat::REST)
            }
        };
        if matches!(phase, Phase::Enter | Phase::Peek | Phase::Talk) {
            self.rest = rise;
        }
        let feet = edge.at(self.along * edge.half_len, (rise + beat.lift) * h);
        let mut d = ActorDirective {
            pose: beat.pose.unwrap_or(Pose::Stand),
            expr,
            rotation: edge.rotation + lean,
            squash: beat.squash,
            flip_x,
            clip_in: Some(ctx.monitor.work),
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
    use super::super::posed;
    use super::super::testkit::*;
    use super::*;
    use crate::frame::Edge;
    use crate::geom::PointF;

    fn screen(d: &ActorDirective, point: fn(&crate::character::BodyAnchors) -> PointF) -> PointF {
        posed(point(&approx_body(d.pose, d.feet)), d.feet, d.flip_x, d.rotation)
    }

    #[test]
    fn rises_out_of_whichever_side_holds_the_taskbar() {
        for m in all_monitors() {
            let c = ctx(&m, &approx_body);
            for seed in 0..4 {
                let mut e = RiseTaskbar::new(&c, &mut fastrand::Rng::with_seed(seed));
                let frames = full_run(&mut e, &c, 1.0, Reaction::Drank);
                assert!(frames.iter().all(|f| f.d.clip_in == Some(m.work)));

                let first = &frames[0].d;
                assert!(!m.work.contains(screen(first, |b| b.head_top)), "starts behind the taskbar on {:?}", m.taskbar);

                let peeking = &frames[(RISE_S / DT) as usize].d;
                assert!(m.work.contains(screen(peeking, |b| b.eyes)), "eyes up first on {:?}", m.taskbar);
                assert!(!m.work.contains(screen(peeking, |b| b.neck)), "body still hidden on {:?}", m.taskbar);

                let talk = frames.iter().find(|f| f.phase == Phase::Talk).map(|f| f.d.clone()).expect("talks");
                let on_edge = match m.taskbar {
                    Edge::Bottom => talk.feet.y - m.work.bottom,
                    Edge::Top => talk.feet.y - m.work.top,
                    Edge::Left => talk.feet.x - m.work.left,
                    Edge::Right => talk.feet.x - m.work.right,
                };
                assert!(on_edge.abs() < 0.5, "stands on the inner edge of {:?}", m.taskbar);
                let anchor = talk.bubble_anchor.expect("anchor while talking");
                assert!(m.work.contains(anchor), "head points into the work area on {:?}", m.taskbar);
                assert!(!m.work.contains(screen(&frames.last().expect("frames").d, |b| b.head_top)), "sinks back out of sight");
            }
        }
    }

    #[test]
    fn glances_both_ways_before_popping_up() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = RiseTaskbar::new(&c, &mut fastrand::Rng::with_seed(0));
        let enter = run_until(&mut e, &c, 2.0, |p| p != Phase::Enter);
        let glance: Vec<&ActorDirective> =
            enter.iter().map(|f| &f.d).filter(|d| d.feet.y > m.work.bottom && d.rotation.abs() > 0.05).collect();
        assert!(glance.iter().any(|d| d.rotation > 0.0 && !d.flip_x));
        assert!(glance.iter().any(|d| d.rotation < 0.0 && d.flip_x));
        let peak = enter.iter().map(|f| m.work.bottom - f.d.feet.y).fold(f32::MIN, f32::max);
        assert!(peak > 0.0, "ease-out-back overshoots above the edge");
    }
}
