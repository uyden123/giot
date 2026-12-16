//! `edge_slide` entrance (relationship level 2+, weight 2). Slides down the side edge of the work area (rotated 90 degrees, feet on the wall, `Pose::Run`), shoots onto the floor in a skid with dust and stands; the exit slides back up.
//! The shared lifecycle and `react_len` come from `entrance/mod.rs`; Enter and Peek last at most 1.5 s and 2.5 s, Exit at most 1.2 s (§ Entrance contract).

use super::{body_offset, head_anchor, hop, react_beat, ActorDirective, Beat, Entrance, EntranceCtx, EntranceEvent, Lifecycle, Phase, Reaction, Side, Timing};
use crate::anim::{ease_in_out, ease_out_cubic, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::geom::PointF;
use std::f32::consts::{FRAC_PI_2, PI};

const TIMING: Timing = Timing { enter: 1.3, peek: 2.0, exit: 1.1 };

/// Enter: seconds on the wall, then seconds of the swoop onto the floor and the skid.
const WALL_S: f32 = 0.55;
const SWOOP_S: f32 = TIMING.enter - WALL_S;
/// Exit: the same two stretches, shorter.
const EXIT_SWOOP_S: f32 = 0.45;
const EXIT_WALL_S: f32 = TIMING.exit - EXIT_SWOOP_S;
/// Out of sight above the work area, actor widths (the body lies along the wall).
const HIDDEN: f32 = 0.7;
/// Where the swoop leaves the wall, actor heights above the floor.
const SWOOP_FROM: f32 = 0.9;
/// Skid stop distance from the wall, actor widths.
const SPOT_MIN: f32 = 1.3;
const SPOT_SPAN: f32 = 1.1;
const SKID_LEAN: f32 = 0.25;
const STEP_S: f32 = 0.2;
const DUST_GAP_S: f32 = 0.15;
const BALANCE_S: f32 = 1.0;
const BALANCE_CYCLE_S: f32 = 0.5;
const RELIEF_HOP_S: f32 = 1.1;

pub struct EdgeSlide {
    life: Lifecycle,
    side: Side,
    spot: f32,
    dust_sent: usize,
}

impl EdgeSlide {
    pub fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> EdgeSlide {
        EdgeSlide { life: Lifecycle::new(), side: Side::random(rng), spot: SPOT_MIN + SPOT_SPAN * rng.f32(), dust_sent: 0 }
    }
}

/// Quadratic curve from the wall down onto the floor: corner control point, `s` 0..1.
fn swoop_point(from: PointF, corner: PointF, to: PointF, s: f32) -> PointF {
    let (a, b, c) = ((1.0 - s) * (1.0 - s), 2.0 * (1.0 - s) * s, s * s);
    PointF::new(a * from.x + b * corner.x + c * to.x, a * from.y + b * corner.y + c * to.y)
}

impl Entrance for EdgeSlide {
    fn phase(&self) -> Phase {
        self.life.phase()
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.life.tick(dt, TIMING);
        let phase = self.life.phase();
        let t = self.life.t();
        let (w, h) = ctx.actor;
        let work = ctx.monitor.work;
        let inward = self.side.inward();
        let wall_x = self.side.edge_x(&work);
        let floor = work.bottom;
        let (top_out, wall_end) = (work.top - HIDDEN * w, floor - SWOOP_FROM * h);
        let corner = PointF::new(wall_x, floor);
        let stop = PointF::new(self.side.feet_x(&work, self.spot, w), floor);
        let wall_end = PointF::new(wall_x, wall_end);
        let facing_in = self.side.flip_toward_inside(body_offset(ctx, Pose::Stand, |b| b.cup).x);
        let mut flip_x = facing_in;
        let mut expr = None;
        let mut pose = Pose::Stand;
        let mut beat = Beat::REST;
        let mut dust_due = 0;
        // Position, how far the body has turned up off the wall (1 = lying on the wall, 0 = upright), extra lean.
        let (feet, turned, lean) = match phase {
            Phase::Enter => {
                expr = self.life.tease(Expression::Elated);
                let run = Pose::Run { phase: (t / STEP_S).fract() };
                pose = run;
                if t < WALL_S {
                    let u = progress(t, WALL_S);
                    (PointF::new(wall_x, lerp(top_out, wall_end.y, u * u)), 1.0, 0.0)
                } else {
                    let s = ease_out_cubic(progress(t - WALL_S, SWOOP_S));
                    dust_due = 1 + ((t - WALL_S) / DUST_GAP_S) as usize;
                    if s > 0.8 {
                        pose = Pose::Stand;
                    }
                    (swoop_point(wall_end, corner, stop, s), 1.0 - ease_in_out(s), -SKID_LEAN * (PI * s).sin())
                }
            }
            Phase::Peek => {
                if t < BALANCE_S {
                    expr = self.life.tease(Expression::Startled);
                    pose = Pose::Balance { phase: (t / BALANCE_CYCLE_S).fract() };
                } else {
                    expr = self.life.tease(Expression::Happy);
                    beat = hop(t - RELIEF_HOP_S, 0.4, 0.12);
                    pose = beat.pose.unwrap_or(Pose::Stand);
                }
                (stop, 0.0, 0.0)
            }
            Phase::Talk => (stop, 0.0, 0.0),
            Phase::React => {
                beat = react_beat(self.life.outcome(), t);
                pose = beat.pose.unwrap_or(Pose::Stand);
                (stop, 0.0, 0.0)
            }
            Phase::Exit | Phase::Done => {
                flip_x = !facing_in;
                pose = Pose::Run { phase: (t / STEP_S).fract() };
                if phase == Phase::Done {
                    (PointF::new(wall_x, top_out), 1.0, 0.0)
                } else if t < EXIT_SWOOP_S {
                    let s = 1.0 - ease_in_out(progress(t, EXIT_SWOOP_S));
                    (swoop_point(wall_end, corner, stop, s), 1.0 - ease_in_out(s), 0.0)
                } else {
                    let v = progress(t - EXIT_SWOOP_S, EXIT_WALL_S);
                    (PointF::new(wall_x, lerp(wall_end.y, top_out, v * v)), 1.0, 0.0)
                }
            }
        };
        let due = if phase == Phase::Enter { dust_due.min(dust_total()) } else { dust_total() };
        let mut events = self.life.take_events();
        events.extend((self.dust_sent..due).map(|_| EntranceEvent::Burst(Particle::Dust)));
        self.dust_sent = self.dust_sent.max(due);
        let mut d = ActorDirective {
            pose,
            expr,
            rotation: inward * (FRAC_PI_2 * turned + lean),
            squash: beat.squash,
            flip_x,
            clip_in: Some(work),
            events,
            ..ActorDirective::at(PointF::new(feet.x, feet.y - beat.lift * h))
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

/// Puffs of dust over a whole skid.
fn dust_total() -> usize {
    1 + (SWOOP_S / DUST_GAP_S) as usize
}

#[cfg(test)]
mod tests {
    use super::super::posed;
    use super::super::testkit::*;
    use super::*;
    use crate::frame::Edge;

    #[test]
    fn runs_down_the_wall_feet_on_it_then_skids_onto_the_floor_upright() {
        for m in all_monitors() {
            let c = ctx(&m, &approx_body);
            for seed in 0..6 {
                let mut e = EdgeSlide::new(&c, &mut fastrand::Rng::with_seed(seed));
                let frames = full_run(&mut e, &c, 1.0, Reaction::TalkDone);
                let left = frames[0].d.feet.x < m.work.center().x;
                let wall = if left { m.work.left } else { m.work.right };
                let turn = if left { FRAC_PI_2 } else { -FRAC_PI_2 };
                let on_wall: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Enter && (f.d.feet.x - wall).abs() < 1e-3).collect();
                assert!(on_wall.len() as f32 * DT > 0.4, "a good stretch on the wall");
                assert!(on_wall.iter().all(|f| (f.d.rotation - turn).abs() < 1e-4 && matches!(f.d.pose, Pose::Run { .. })), "feet on the wall, body lying toward the screen");
                assert!(on_wall.windows(2).all(|w| w[1].d.feet.y > w[0].d.feet.y), "slides down");
                assert!(frames[0].d.feet.y < m.work.top, "starts out of sight above");
                for f in &on_wall {
                    let feet_up = posed(PointF::new(f.d.feet.x, f.d.feet.y - 1.0), f.d.feet, f.d.flip_x, f.d.rotation);
                    assert!((feet_up.x - f.d.feet.x) * (m.work.center().x - wall) > 0.0, "up points into the screen");
                    let ahead = posed(PointF::new(f.d.feet.x + 1.0, f.d.feet.y), f.d.feet, f.d.flip_x, f.d.rotation);
                    assert!(ahead.y > f.d.feet.y, "faces down the wall");
                }
                let talk = frames.iter().find(|f| f.phase == Phase::Talk).expect("talks");
                assert!(talk.d.rotation == 0.0 && (talk.d.feet.y - m.work.bottom).abs() < 1e-3 && inside_inclusive(&m.work, talk.d.feet));
                let dust = frames.iter().flat_map(|f| &f.d.events).filter(|e| **e == EntranceEvent::Burst(Particle::Dust)).count();
                assert!(dust >= 3, "dust through the skid: {dust}");
                let skid = frames.iter().filter(|f| f.phase == Phase::Enter).map(|f| f.d.rotation.abs()).fold(f32::MAX, f32::min);
                assert!(skid < 0.35, "ends the swoop almost upright: {skid}");
            }
        }
    }

    #[test]
    fn leaving_climbs_back_up_the_same_wall_out_of_sight() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = EdgeSlide::new(&c, &mut fastrand::Rng::with_seed(5));
        let frames = full_run(&mut e, &c, 0.5, Reaction::Ignored);
        let talk_x = frames.iter().find(|f| f.phase == Phase::Talk).map(|f| f.d.feet.x).expect("talks");
        let left = talk_x < m.work.center().x;
        let exit: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Exit).collect();
        let climb: Vec<&&Frame> = exit.iter().filter(|f| (f.d.feet.x - if left { m.work.left } else { m.work.right }).abs() < 1e-3).collect();
        assert!(climb.len() > 5 && climb.windows(2).all(|w| w[1].d.feet.y < w[0].d.feet.y), "climbs the wall");
        let last = &frames.last().expect("frames").d;
        assert!(last.feet.y < m.work.top);
        for f in climb {
            let ahead = posed(PointF::new(f.d.feet.x + 1.0, f.d.feet.y), f.d.feet, f.d.flip_x, f.d.rotation);
            assert!(ahead.y < f.d.feet.y, "faces up the wall");
        }
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_edge_slide", crate::entrance::EntranceId::EdgeSlide);
    }
}
