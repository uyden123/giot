//! `peek_side`: slides in from the left or right work-area edge showing half a face, tilts the head, ducks back one beat, then comes fully out holding up the cup (`clip_in` = work area, so nothing spills onto a neighbor monitor or a side taskbar).

use super::{
    body_offset, head_anchor, hop, react_beat, ActorDirective, Beat, Entrance, EntranceCtx, Lifecycle, Phase, Reaction, Side, Timing,
};
use crate::anim::{ease_in_out, ease_out_back, ease_out_cubic, lerp, progress};
use crate::character::expression::Expression;
use crate::character::Pose;
use crate::geom::PointF;

const TIMING: Timing = Timing { enter: 0.9, peek: 2.4, exit: 0.9 };

// Feet distance in from the edge, actor widths.
const HIDDEN: f32 = -0.7;
const HALF_FACE: f32 = 0.06;
const DUCKED: f32 = 0.02;
const OUT: f32 = 0.9;

// Lean around the feet, radians; positive tips the head toward the screen.
const TILT: f32 = 0.14;
const DUCK: f32 = -0.45;

// Peek beats, seconds into Peek.
const TILT_END: f32 = 0.6;
const DUCK_END: f32 = 0.95;
const POP_START: f32 = 1.3;
const POP_S: f32 = 0.75;

const STEP_S: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    inward: f32,
    lean: f32,
}

pub struct PeekSide {
    life: Lifecycle,
    side: Side,
    /// Last Enter/Peek/Talk spot; React and Exit start from it.
    rest: Spot,
}

impl PeekSide {
    pub fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> PeekSide {
        PeekSide { life: Lifecycle::new(), side: Side::random(rng), rest: Spot { inward: HIDDEN, lean: 0.0 } }
    }

    fn tease(t: f32) -> (Spot, Beat, Expression) {
        if t < TILT_END {
            (Spot { inward: HALF_FACE, lean: TILT * ease_in_out(t / TILT_END) }, Beat::REST, Expression::Curious)
        } else if t < DUCK_END {
            let p = ease_in_out(progress(t - TILT_END, DUCK_END - TILT_END));
            (Spot { inward: lerp(HALF_FACE, DUCKED, p), lean: lerp(TILT, DUCK, p) }, Beat::REST, Expression::Curious)
        } else if t < POP_START {
            (Spot { inward: DUCKED, lean: DUCK }, Beat::REST, Expression::Curious)
        } else {
            let p = progress(t - POP_START, POP_S);
            let spot = Spot { inward: lerp(DUCKED, OUT, ease_out_back(p)), lean: lerp(DUCK, 0.0, ease_out_cubic(p)) };
            (spot, hop(t - POP_START, POP_S * 0.7, 0.15), Expression::Happy)
        }
    }
}

impl Entrance for PeekSide {
    fn phase(&self) -> Phase {
        self.life.phase()
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.life.tick(dt, TIMING);
        let phase = self.life.phase();
        let t = self.life.t();
        let (w, h) = ctx.actor;
        let work = ctx.monitor.work;
        let facing_in = self.side.flip_toward_inside(body_offset(ctx, Pose::Stand, |b| b.cup).x);
        let mut flip_x = facing_in;
        let mut pose = Pose::Stand;
        let mut expr = None;
        let (spot, beat) = match phase {
            Phase::Enter => {
                expr = self.life.tease(Expression::Curious);
                (Spot { inward: lerp(HIDDEN, HALF_FACE, ease_out_cubic(progress(t, TIMING.enter))), lean: 0.0 }, Beat::REST)
            }
            Phase::Peek => {
                let (spot, beat, e) = PeekSide::tease(t);
                expr = self.life.tease(e);
                (spot, beat)
            }
            Phase::Talk => (Spot { inward: OUT, lean: 0.0 }, Beat::REST),
            Phase::React => (self.rest, react_beat(self.life.outcome(), t)),
            Phase::Exit | Phase::Done => {
                let p = if phase == Phase::Done { 1.0 } else { ease_in_out(progress(t, TIMING.exit)) };
                flip_x = !facing_in;
                pose = Pose::Walk { phase: (t / STEP_S).fract() };
                (Spot { inward: lerp(self.rest.inward, HIDDEN, p), lean: self.rest.lean * (1.0 - p) }, Beat::REST)
            }
        };
        if matches!(phase, Phase::Enter | Phase::Peek | Phase::Talk) {
            self.rest = spot;
        }
        let feet = PointF::new(self.side.feet_x(&work, spot.inward, w), work.bottom - beat.lift * h);
        let mut d = ActorDirective {
            pose: beat.pose.unwrap_or(pose),
            expr,
            rotation: self.side.inward() * spot.lean,
            squash: beat.squash,
            flip_x,
            clip_in: Some(work),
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
    use super::super::posed;
    use super::*;
    use crate::frame::Edge;

    #[test]
    fn hides_then_shows_half_a_face_ducks_back_and_comes_fully_out() {
        let m = monitor(Edge::Left, false);
        let c = ctx(&m, &approx_body);
        let mut sides_seen = (false, false);
        for seed in 0..12 {
            let mut e = PeekSide::new(&c, &mut fastrand::Rng::with_seed(seed));
            let frames = full_run(&mut e, &c, 1.0, Reaction::TalkDone);
            let talk = frames.iter().find(|f| f.phase == Phase::Talk).map(|f| f.d.clone()).expect("talks");
            let left = talk.feet.x < m.work.center().x;
            if left {
                sides_seen.0 = true;
            } else {
                sides_seen.1 = true;
            }
            let edge = if left { m.work.left } else { m.work.right };
            let outside = |x: f32| if left { x <= edge } else { x >= edge };

            let first = art_box(frames[0].d.feet);
            assert!(outside(if left { first.right } else { first.left }), "starts out of sight");

            let half = frames.iter().rfind(|f| f.phase == Phase::Enter).map(|f| f.d.feet).expect("enter frames");
            assert!((half.x - edge).abs() < 0.1 * ACTOR.0, "ends Enter with the face split by the edge");

            let ducked = frames.iter().filter(|f| f.phase == Phase::Peek).nth(((DUCK_END + 0.1) / DT) as usize).expect("peek frames");
            let head = posed(approx_body(ducked.d.pose, ducked.d.feet).head_top, ducked.d.feet, ducked.d.flip_x, ducked.d.rotation);
            assert!(outside(head.x), "ducked head behind the edge: {head:?}");

            let full = art_box(talk.feet);
            assert!(m.work.contains(PointF::new(full.left, full.top)) && full.right <= m.work.right, "fully out in Talk");
            assert_eq!(talk.pose, Pose::Stand);
            assert!(frames.iter().all(|f| f.d.clip_in == Some(m.work)));

            let cup = posed(approx_body(talk.pose, talk.feet).cup, talk.feet, talk.flip_x, talk.rotation);
            assert!((cup.x - talk.feet.x) * (m.work.center().x - talk.feet.x) > 0.0, "cup held toward the screen");
        }
        assert_eq!(sides_seen, (true, true));
    }

    #[test]
    fn leaving_walks_back_out_of_the_same_edge() {
        let m = monitor(Edge::Bottom, true);
        let c = ctx(&m, &approx_body);
        let mut e = PeekSide::new(&c, &mut fastrand::Rng::with_seed(4));
        let frames = full_run(&mut e, &c, 0.5, Reaction::Later);
        let talk_x = frames.iter().find(|f| f.phase == Phase::Talk).map(|f| f.d.feet.x).expect("talks");
        let last = frames.last().map(|f| art_box(f.d.feet)).expect("frames");
        assert!(last.right <= m.work.left || last.left >= m.work.right, "gone at Done");
        assert_eq!(last.center().x < m.work.center().x, talk_x < m.work.center().x);
        assert!(frames.iter().any(|f| f.phase == Phase::React && matches!(f.d.pose, Pose::Wave { .. })), "waves before leaving");
    }
}
