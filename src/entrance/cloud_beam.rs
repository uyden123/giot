//! `cloud_beam` entrance (relationship level 3+, weight 2). A tiny cloud above the spot opens a beam of light (`Prop::CloudBeam`) and Giọt descends inside it (`Pose::Held`, sparkles), landing as the beam fades; the exit rises back up the beam.
//! The shared lifecycle and `react_len` come from `entrance/mod.rs`; Enter and Peek last at most 1.5 s and 2.5 s, Exit at most 1.2 s (§ Entrance contract).

use super::{head_anchor, react_beat, ActorDirective, Entrance, EntranceCtx, EntranceEvent, Lifecycle, Phase, Reaction, Timing};
use crate::anim::{ease_in_out, ease_out_cubic, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::PI;

const TIMING: Timing = Timing { enter: 1.4, peek: 2.0, exit: 1.2 };

/// Feet height above the work-area top while out of sight, actor heights.
const HIDDEN: f32 = 1.4;
const OPEN_S: f32 = 0.35;
/// Descent starts once the beam is mostly open.
const DESCEND_FROM_S: f32 = 0.2;
const DANGLE_PERIOD_S: f32 = 1.4;
const LAND_S: f32 = 0.3;
const LAND_SQUASH: f32 = 0.12;
/// The beam fades out over this long once she has landed.
const FADE_S: f32 = 0.9;
const LIFT_FROM_S: f32 = 0.25;
const CLOSE_S: f32 = 0.3;
const BEAM_LOOP_S: f32 = 2.0;
const SPOT_MIN: f32 = 0.25;
const SPOT_SPAN: f32 = 0.5;

pub struct CloudBeam {
    life: Lifecycle,
    spot: f32,
    clock: f32,
    sparkled: bool,
}

impl CloudBeam {
    pub fn new(_ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> CloudBeam {
        CloudBeam { life: Lifecycle::new(), spot: SPOT_MIN + SPOT_SPAN * rng.f32(), clock: 0.0, sparkled: false }
    }
}

impl Entrance for CloudBeam {
    fn phase(&self) -> Phase {
        self.life.phase()
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.life.tick(dt, TIMING);
        self.clock += dt.max(0.0);
        let phase = self.life.phase();
        let t = self.life.t();
        let h = ctx.actor.1;
        let work = ctx.monitor.work;
        let (floor, hidden_y) = (work.bottom, work.top - HIDDEN * h);
        let x = work.left + self.spot * work.width();
        let mut events = self.life.take_events();
        let mut expr = None;
        let mut pose = Pose::Stand;
        let mut squash = 1.0;
        let mut feet = PointF::new(x, floor);
        let mut fade = 0.0;
        match phase {
            Phase::Enter => {
                expr = self.life.tease(Expression::Elated);
                fade = ease_in_out(progress(t, OPEN_S));
                feet.y = lerp(hidden_y, floor, ease_out_cubic(progress(t - DESCEND_FROM_S, TIMING.enter - DESCEND_FROM_S)));
                pose = Pose::Held { swing: (self.clock / DANGLE_PERIOD_S).fract() };
            }
            Phase::Peek => {
                expr = self.life.tease(Expression::Blissful);
                fade = 1.0 - ease_in_out(progress(t, FADE_S));
                squash = 1.0 - LAND_SQUASH * (PI * progress(t, LAND_S)).sin();
                if !std::mem::replace(&mut self.sparkled, true) {
                    events.push(EntranceEvent::Burst(Particle::Sparkle));
                }
            }
            Phase::Talk => {}
            Phase::React => {
                let beat = react_beat(self.life.outcome(), t);
                (pose, squash) = (beat.pose.unwrap_or(Pose::Stand), beat.squash);
                feet.y = floor - beat.lift * h;
            }
            Phase::Exit | Phase::Done => {
                let p = if phase == Phase::Done { 1.0 } else { progress(t - LIFT_FROM_S, TIMING.exit - LIFT_FROM_S) };
                fade = ease_in_out(progress(t, CLOSE_S)) * (1.0 - ease_in_out(progress(t - (TIMING.exit - CLOSE_S), CLOSE_S)));
                feet.y = lerp(floor, hidden_y, ease_in_out(p));
                pose = Pose::Held { swing: (self.clock / DANGLE_PERIOD_S).fract() };
            }
        }
        let props = if fade > 0.01 && phase != Phase::Done {
            vec![PropSpec { prop: Prop::CloudBeam { t: self.clock / BEAM_LOOP_S, fade }, at: PointF::new(x, floor) }]
        } else {
            Vec::new()
        };
        let mut d = ActorDirective { pose, expr, squash, props, clip_in: Some(work), events, ..ActorDirective::at(feet) };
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

    fn beam(d: &ActorDirective) -> Option<(f32, PointF)> {
        d.props.iter().find_map(|p| match p.prop {
            Prop::CloudBeam { fade, .. } => Some((fade, p.at)),
            _ => None,
        })
    }

    #[test]
    fn descends_in_a_beam_that_fades_after_landing() {
        for m in all_monitors() {
            let c = ctx(&m, &approx_body);
            let mut e = CloudBeam::new(&c, &mut fastrand::Rng::with_seed(5));
            let frames = full_run(&mut e, &c, 1.0, Reaction::TalkDone);
            assert!(frames[0].d.feet.y < m.work.top, "starts above the screen");
            let enter: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Enter).collect();
            assert!(enter.windows(2).all(|w| w[1].d.feet.y >= w[0].d.feet.y - 1e-3), "only goes down");
            assert!(enter.iter().all(|f| matches!(f.d.pose, Pose::Held { .. }) && f.d.clip_in == Some(m.work)));
            let (_, at) = beam(&enter[enter.len() - 1].d).expect("beam while she arrives");
            assert!((at.x - enter[0].d.feet.x).abs() < 1e-3 && (at.y - m.work.bottom).abs() < 1e-3, "the beam lands where she does");
            let fades: Vec<f32> = enter.iter().filter_map(|f| beam(&f.d)).map(|b| b.0).collect();
            assert!(fades.windows(2).take(6).all(|w| w[1] >= w[0]) && fades.iter().any(|f| *f > 0.99), "opens: {fades:?}");
            let peek: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Peek).collect();
            assert!((peek[0].d.feet.y - m.work.bottom).abs() < 1e-3 && peek[0].d.pose == Pose::Stand, "lands on the floor");
            assert!(peek.iter().take(10).any(|f| f.d.squash < 0.95), "lands softly with a squash");
            let peek_fades: Vec<f32> = peek.iter().filter_map(|f| beam(&f.d)).map(|b| b.0).collect();
            assert!(peek_fades.windows(2).all(|w| w[1] <= w[0]) && peek_fades.len() < peek.len(), "the beam fades out while she lands");
            assert!(frames.iter().flat_map(|f| &f.d.events).any(|e| *e == EntranceEvent::Burst(Particle::Sparkle)));
            let talk = frames.iter().find(|f| f.phase == Phase::Talk).expect("talks");
            assert!(beam(&talk.d).is_none() && talk.d.squash == 1.0);
        }
    }

    #[test]
    fn rises_back_up_the_beam_and_out() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = CloudBeam::new(&c, &mut fastrand::Rng::with_seed(1));
        let frames = full_run(&mut e, &c, 0.5, Reaction::Later);
        let exit: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Exit).collect();
        assert!(exit.iter().all(|f| matches!(f.d.pose, Pose::Held { .. })));
        assert!(exit.iter().any(|f| beam(&f.d).is_some_and(|b| b.0 > 0.9)), "beam fully open while she lifts");
        assert!(exit.windows(2).all(|w| w[1].d.feet.y <= w[0].d.feet.y + 1e-3), "only goes up");
        let last = &frames.last().expect("frames").d;
        assert!(last.feet.y < m.work.top && last.props.is_empty());
    }

    #[test]
    #[ignore]
    fn sheet() {
        save_sheet("entrance_cloud_beam", crate::entrance::EntranceId::CloudBeam);
    }
}
