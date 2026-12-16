//! `bounce_in` entrance (relationship level 1+, weight 3). Hops in from off screen along the taskbar in three springy bounces (`Pose::Jump` with squash on each landing, `Particle::Dust`), settles with a small wiggle for the Talk phase.
//! The shared lifecycle and `react_len` come from `entrance/mod.rs`; Enter and Peek last at most 1.5 s and 2.5 s, Exit at most 1.2 s (§ Entrance contract).

use super::{body_offset, head_anchor, hop, react_beat, ActorDirective, Beat, Entrance, EntranceCtx, EntranceEvent, Lifecycle, Phase, Reaction, Side, Timing, LANDING_S};
use crate::anim::{lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::geom::PointF;
use std::f32::consts::TAU;

const AIR_S: f32 = 0.28;
const HOP_S: f32 = AIR_S + LANDING_S;
/// Height of each hop in actor heights, tallest first.
const HOP_HEIGHTS: [f32; 3] = [0.5, 0.32, 0.18];
const EXIT_HOPS: usize = 2;
const TIMING: Timing = Timing { enter: HOP_HEIGHTS.len() as f32 * HOP_S, peek: 1.6, exit: EXIT_HOPS as f32 * HOP_S };

/// Feet distance in from the edge when out of sight, actor widths.
const HIDDEN: f32 = -0.7;
const SPOT_MIN: f32 = 1.4;
const SPOT_SPAN: f32 = 1.4;
const WIGGLE_DECAY: f32 = 2.5;
const WIGGLE_SQUASH: f32 = 0.07;
const WIGGLE_LEAN: f32 = 0.07;

pub struct BounceIn {
    life: Lifecycle,
    side: Side,
    /// Where the hops end, actor widths in from the edge.
    spot: f32,
    /// Distance in at the last Enter/Peek/Talk frame; React and Exit start from it.
    rest: f32,
    dust_sent: usize,
}

impl BounceIn {
    pub fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> BounceIn {
        BounceIn { life: Lifecycle::new(), side: Side::random(rng), spot: SPOT_MIN + SPOT_SPAN * rng.f32(), rest: HIDDEN, dust_sent: 0 }
    }
}

/// Hop `i` of `heights` at `t` seconds into a run of hops: the beat and how far along the whole run the feet are (0..1).
fn bounce(t: f32, heights: &[f32]) -> (Beat, f32) {
    let i = ((t / HOP_S) as usize).min(heights.len() - 1);
    let local = t - i as f32 * HOP_S;
    (hop(local, AIR_S, heights[i]), (i as f32 + progress(local, AIR_S)) / heights.len() as f32)
}

impl Entrance for BounceIn {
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
        let mut expr = None;
        let mut lean = 0.0;
        let mut landed = self.dust_sent;
        let (inward, beat) = match phase {
            Phase::Enter => {
                expr = self.life.tease(Expression::Happy);
                let (beat, along) = bounce(t, &HOP_HEIGHTS);
                landed = (0..HOP_HEIGHTS.len()).filter(|i| t >= *i as f32 * HOP_S + AIR_S).count();
                (lerp(HIDDEN, self.spot, along), beat)
            }
            Phase::Peek => {
                expr = self.life.tease(Expression::Happy);
                landed = HOP_HEIGHTS.len();
                let fade = (-WIGGLE_DECAY * t).exp();
                lean = WIGGLE_LEAN * fade * (TAU * 2.2 * t).sin();
                (self.spot, Beat { squash: 1.0 + WIGGLE_SQUASH * fade * (TAU * 3.0 * t).sin(), ..Beat::REST })
            }
            Phase::Talk => (self.spot, Beat::REST),
            Phase::React => (self.rest, react_beat(self.life.outcome(), t)),
            Phase::Exit | Phase::Done => {
                flip_x = !facing_in;
                let (beat, along) = if phase == Phase::Done { (Beat::REST, 1.0) } else { bounce(t, &[0.3, 0.2]) };
                (lerp(self.rest, HIDDEN, along), beat)
            }
        };
        if matches!(phase, Phase::Enter | Phase::Peek | Phase::Talk) {
            self.rest = inward;
        }
        let mut events = self.life.take_events();
        events.extend((self.dust_sent..landed).map(|_| EntranceEvent::Burst(Particle::Dust)));
        self.dust_sent = landed.max(self.dust_sent);
        let feet = PointF::new(self.side.feet_x(&work, inward, w), work.bottom - beat.lift * h);
        let mut d = ActorDirective {
            pose: beat.pose.unwrap_or(Pose::Stand),
            expr,
            rotation: self.side.inward() * lean,
            squash: beat.squash,
            flip_x,
            clip_in: Some(work),
            events,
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
    use crate::frame::Edge;

    #[test]
    fn three_decreasing_hops_with_dust_land_inside_the_work_area() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        for seed in 0..6 {
            let mut e = BounceIn::new(&c, &mut fastrand::Rng::with_seed(seed));
            let frames = full_run(&mut e, &c, 1.0, Reaction::TalkDone);
            let enter: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Enter).collect();
            let mut peaks = Vec::new();
            let mut rising = false;
            let mut best = f32::MAX;
            for pair in enter.windows(2) {
                let (a, b) = (pair[0].d.feet.y, pair[1].d.feet.y);
                best = best.min(b);
                if b > a && rising {
                    peaks.push(m.work.bottom - best);
                    rising = false;
                    best = f32::MAX;
                }
                rising |= b < a;
            }
            assert_eq!(peaks.len(), 3, "seed {seed}: three arcs: {peaks:?}");
            assert!(peaks[0] > peaks[1] && peaks[1] > peaks[2], "each hop is lower than the last: {peaks:?}");
            let dust = frames.iter().flat_map(|f| &f.d.events).filter(|e| **e == EntranceEvent::Burst(Particle::Dust)).count();
            assert_eq!(dust, 3, "one puff per landing");
            assert!(enter.iter().any(|f| f.d.pose == Pose::Jump) && enter.iter().any(|f| f.d.squash < 0.9), "springy: airborne stretch and landing squash");
            assert!(enter[0].d.feet.x < m.work.left || enter[0].d.feet.x > m.work.right, "starts out of sight");
            let talk = frames.iter().find(|f| f.phase == Phase::Talk).expect("talks");
            assert!(inside_inclusive(&m.work, talk.d.feet) && talk.d.feet.y == m.work.bottom && talk.d.squash == 1.0 && talk.d.rotation == 0.0);
        }
    }

    #[test]
    fn hops_back_out_of_the_same_edge() {
        let m = monitor(Edge::Left, false);
        let c = ctx(&m, &approx_body);
        let mut e = BounceIn::new(&c, &mut fastrand::Rng::with_seed(3));
        let frames = full_run(&mut e, &c, 0.5, Reaction::Later);
        let talk_x = frames.iter().find(|f| f.phase == Phase::Talk).map(|f| f.d.feet.x).expect("talks");
        let last = frames.last().map(|f| f.d.feet).expect("frames");
        assert_eq!(last.x < m.work.center().x, talk_x < m.work.center().x);
        assert!(last.x < m.work.left || last.x > m.work.right, "gone at Done");
        let exit: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Exit).collect();
        assert!(exit.iter().any(|f| f.d.pose == Pose::Jump));
        assert_ne!(exit[0].d.flip_x, frames.iter().find(|f| f.phase == Phase::Talk).expect("talks").d.flip_x, "turns to leave");
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_bounce_in", crate::entrance::EntranceId::BounceIn);
    }
}
