//! `parachute`: descends under a water-bubble parachute with gentle sway; on landing the canopy pops "bụp" (`Prop::Parachute` then `Prop::Pop`).

use super::{react_gesture, react_len, ActorDirective, Entrance, EntranceCtx, EntranceEvent, Phase, Reaction};
use crate::anim::{damped_swing, ease_in_out, ease_out_cubic, lerp, progress};
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::{PI, TAU};

const ENTER_S: f32 = 1.4;
const GLIDE_S: f32 = 1.5;
const SETTLE_S: f32 = 0.9;
const PEEK_S: f32 = GLIDE_S + SETTLE_S;
const EXIT_S: f32 = 1.0;
/// Exit sinks the feet this many actor heights below the floor, out of the work area.
const SINK_HEIGHTS: f32 = 1.05;
/// Enter ends this many actor heights above the floor; the slow glide covers the rest.
const GLIDE_HEIGHTS: f32 = 1.5;
const SWAY_RAD: f32 = 0.12;
const SWAY_PERIOD_S: f32 = 1.4;
const DRIFT_WIDTHS: f32 = 0.15;
const POP_VISIBLE_S: f32 = 0.8;
const STARTLED_BY_POP_S: f32 = 0.35;

pub struct Parachute {
    phase: Phase,
    /// Seconds into the current phase.
    t: f32,
    /// Seconds since creation; drives the sway so it stays continuous across phases.
    clock: f32,
    land_x: f32,
    reaction: Option<Reaction>,
    /// An answer that arrived mid-air; played once Giọt has landed.
    pending: Option<Reaction>,
    /// Feet y when told to leave mid-air: the exit floats back up instead of sinking into the floor.
    float_from: Option<f32>,
    last_y: f32,
    burst_pending: bool,
}

impl Parachute {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Parachute {
        let work = ctx.monitor.work;
        let w = ctx.actor.0;
        let pot = ctx.garden.map(|g| (g.pot.left - w, g.pot.right + w));
        let land_x = landing_x(work.left + w, work.right - w, pot, rng.f32()).unwrap_or(work.center().x);
        Parachute { phase: Phase::Enter, t: 0.0, clock: 0.0, land_x, reaction: None, pending: None, float_from: None, last_y: work.top, burst_pending: false }
    }

    fn airborne(&self) -> bool {
        self.phase == Phase::Enter || (self.phase == Phase::Peek && self.t < GLIDE_S)
    }

    fn start_react(&mut self, reaction: Reaction) {
        self.phase = Phase::React;
        self.t = 0.0;
        self.reaction = Some(reaction);
        self.burst_pending = reaction == Reaction::Drank;
    }

    fn tick(&mut self, dt: f32) {
        self.t += dt;
        self.clock += dt;
        let next = match self.phase {
            Phase::Enter if self.t >= ENTER_S => Phase::Peek,
            Phase::Peek if self.t >= PEEK_S => Phase::Talk,
            Phase::React if self.t >= react_len(self.reaction) => Phase::Exit,
            Phase::Exit if self.t >= EXIT_S => Phase::Done,
            _ => return,
        };
        self.phase = next;
        self.t = 0.0;
        if next == Phase::Talk {
            if let Some(r) = self.pending.take() {
                self.start_react(r);
            }
        }
    }

    fn feet_y(&self, ctx: &EntranceCtx<'_>) -> f32 {
        let work = ctx.monitor.work;
        let hover_y = (work.bottom - GLIDE_HEIGHTS * ctx.actor.1).max(work.top);
        match self.phase {
            Phase::Enter => lerp(work.top, hover_y, ease_out_cubic(progress(self.t, ENTER_S))),
            Phase::Peek if self.t < GLIDE_S => lerp(hover_y, work.bottom, ease_in_out(progress(self.t, GLIDE_S))),
            _ => work.bottom,
        }
    }

    /// Feet while hanging under the canopy; `fade` 1 = full sway .. 0 = straight above the landing spot.
    fn hanging(&self, ctx: &EntranceCtx<'_>, y: f32, fade: f32) -> ActorDirective {
        let swing = (TAU * self.clock / SWAY_PERIOD_S).sin();
        let drift = (TAU * self.clock / SWAY_PERIOD_S + PI * 0.5).sin() * DRIFT_WIDTHS * ctx.actor.0 * fade;
        let feet = PointF::new(self.land_x + drift, y);
        let pose = Pose::Held { swing };
        let mut d = ActorDirective::at(feet);
        d.pose = pose;
        d.rotation = SWAY_RAD * swing * fade;
        d.expr = Some(Expression::Elated);
        d.clip_in = Some(ctx.monitor.work);
        let open = if self.phase == Phase::Enter { lerp(0.35, 1.0, ease_out_cubic(progress(self.t * 1.6, ENTER_S))) } else { 1.0 };
        d.props.push(PropSpec { prop: Prop::Parachute { open }, at: (ctx.body)(pose, feet).head_top });
        d
    }
}

/// Uniform pick (`r` in 0..1) over `lo..hi` minus the `blocked` band; the band is ignored when it leaves no room.
fn landing_x(lo: f32, hi: f32, blocked: Option<(f32, f32)>, r: f32) -> Option<f32> {
    if lo >= hi {
        return None;
    }
    let segments = match blocked {
        Some((b0, b1)) => [(lo, b0.min(hi)), (b1.max(lo), hi)],
        None => [(lo, hi), (hi, hi)],
    };
    let total: f32 = segments.iter().map(|(a, b)| (b - a).max(0.0)).sum();
    if total <= 0.0 {
        return Some(lerp(lo, hi, r));
    }
    let mut left = r.clamp(0.0, 1.0) * total;
    let mut last = lo;
    for (a, b) in segments {
        let len = (b - a).max(0.0);
        if len > 0.0 {
            if left <= len {
                return Some(a + left);
            }
            left -= len;
            last = b;
        }
    }
    Some(last)
}

impl Entrance for Parachute {
    fn phase(&self) -> Phase {
        self.phase
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.tick(dt.max(0.0));
        let work = ctx.monitor.work;
        let h = ctx.actor.1;
        let land = PointF::new(self.land_x, work.bottom);
        let mut d = match self.phase {
            Phase::Enter => self.hanging(ctx, self.feet_y(ctx), 1.0),
            Phase::Peek if self.t < GLIDE_S => self.hanging(ctx, self.feet_y(ctx), 1.0 - ease_in_out(progress(self.t, GLIDE_S))),
            Phase::Peek => {
                let s = self.t - GLIDE_S;
                let mut d = ActorDirective::at(land);
                d.squash = 1.0 - damped_swing(0.25, 6.0, 0.4, s);
                d.expr = Some(if s < STARTLED_BY_POP_S { Expression::Startled } else { Expression::Happy });
                if s < POP_VISIBLE_S {
                    let canopy = (ctx.body)(Pose::Held { swing: 0.0 }, land).head_top;
                    d.props.push(PropSpec { prop: Prop::Pop { t: s }, at: canopy });
                }
                d
            }
            Phase::Talk => {
                let mut d = ActorDirective::at(land);
                d.bubble_anchor = Some((ctx.body)(Pose::Stand, land).head_top);
                d
            }
            Phase::React => {
                let mut d = ActorDirective::at(land);
                if let Some((pose, lift)) = react_gesture(self.reaction, self.t) {
                    d.feet = land.offset(0.0, -lift * h);
                    d.pose = pose;
                }
                d.bubble_anchor = Some((ctx.body)(d.pose, d.feet).head_top);
                d
            }
            Phase::Exit | Phase::Done => {
                let p = if self.phase == Phase::Done { 1.0 } else { progress(self.t, EXIT_S) };
                match self.float_from {
                    Some(y) => self.hanging(ctx, lerp(y, work.top, p * p), 1.0),
                    None => {
                        let mut d = ActorDirective::at(land.offset(0.0, SINK_HEIGHTS * h * p * p));
                        d.clip_in = Some(work);
                        d
                    }
                }
            }
        };
        if self.burst_pending {
            self.burst_pending = false;
            d.events.push(EntranceEvent::Burst(Particle::Heart));
        }
        self.last_y = d.feet.y;
        d
    }

    fn react(&mut self, reaction: Reaction) {
        match reaction {
            Reaction::Grabbed => self.phase = Phase::Done,
            Reaction::Leave if !matches!(self.phase, Phase::Exit | Phase::Done) => {
                self.float_from = self.airborne().then_some(self.last_y);
                self.phase = Phase::Exit;
                self.t = 0.0;
            }
            Reaction::TalkDone | Reaction::Drank | Reaction::Later | Reaction::Ignored if self.airborne() => self.pending = Some(reaction),
            Reaction::TalkDone | Reaction::Drank | Reaction::Later | Reaction::Ignored
                if matches!(self.phase, Phase::Peek | Phase::Talk) =>
            {
                self.start_react(reaction)
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::BodyAnchors;
    use crate::entrance::GardenSpot;
    use crate::frame::MonitorInfo;
    use crate::geom::RectF;
    use crate::time::{Date, LocalDateTime, TimeOfDay};

    const ACTOR: (f32, f32) = (100.0, 140.0);
    const DT: f32 = 1.0 / 30.0;

    fn monitor() -> MonitorInfo {
        MonitorInfo::new(RectF::new(0.0, 0.0, 1920.0, 1080.0), RectF::new(0.0, 0.0, 1920.0, 1040.0), 96)
    }

    fn body(_: Pose, feet: PointF) -> BodyAnchors {
        BodyAnchors::approx(feet, ACTOR)
    }

    fn ctx(m: &MonitorInfo) -> EntranceCtx<'_> {
        let now = LocalDateTime::at(Date::new(2026, 12, 14).expect("valid date"), TimeOfDay::hm(10, 0));
        EntranceCtx {
            monitor: m,
            scale: 1.0,
            actor: ACTOR,
            cursor: PointF::new(5.0, 5.0),
            now,
            mono_ms: 0,
            level: 3,
            foreground: None,
            windows: &[],
            tracked: None,
            platform: None,
            garden: None,
            body: &body,
        }
    }

    /// Runs until the phase changes; returns the seconds spent and every directive seen.
    fn run_phase(e: &mut Parachute, c: &EntranceCtx<'_>) -> (f32, Vec<ActorDirective>) {
        let start = e.phase();
        let mut seen = Vec::new();
        let mut t = 0.0;
        while e.phase() == start && t < 30.0 {
            seen.push(e.update(c, DT));
            t += DT;
        }
        (t, seen)
    }

    #[test]
    fn descends_lands_with_pop_and_talks_on_the_floor() {
        let m = monitor();
        let c = ctx(&m);
        let mut e = Parachute::new(&c, &mut fastrand::Rng::with_seed(7));
        assert_eq!(e.phase(), Phase::Enter);
        let (enter_s, enter) = run_phase(&mut e, &c);
        assert!(enter_s <= 1.5 + DT, "enter took {enter_s}");
        assert!(enter.iter().all(|d| d.props.iter().any(|p| matches!(p.prop, Prop::Parachute { .. }))));
        assert!(enter.windows(2).all(|w| w[1].feet.y >= w[0].feet.y), "only descends");
        assert!(enter[0].feet.y - ACTOR.1 < m.work.top, "drops in from above the work area");
        assert!(enter.iter().all(|d| d.clip_in == Some(m.work)));
        assert_eq!(e.phase(), Phase::Peek);

        let (peek_s, peek) = run_phase(&mut e, &c);
        assert!(peek_s <= 2.5 + DT, "peek took {peek_s}");
        let pop_at = peek.iter().position(|d| d.props.iter().any(|p| matches!(p.prop, Prop::Pop { .. }))).expect("canopy pops");
        assert!(peek[..pop_at].iter().all(|d| d.props.iter().any(|p| matches!(p.prop, Prop::Parachute { .. }))));
        assert_eq!(peek[pop_at].feet.y, m.work.bottom, "pops on touch-down");
        assert!(peek[pop_at].squash < 1.0, "landing squash");
        assert_eq!(e.phase(), Phase::Talk);

        let talk = e.update(&c, DT);
        assert_eq!(talk.feet.y, m.work.bottom);
        assert!(talk.feet.x >= m.work.left + ACTOR.0 && talk.feet.x <= m.work.right - ACTOR.0);
        assert_eq!(talk.bubble_anchor, Some(talk.feet.offset(0.0, -ACTOR.1)));
        assert!(talk.props.is_empty() && talk.clip_in.is_none());
        for _ in 0..600 {
            e.update(&c, DT);
        }
        assert_eq!(e.phase(), Phase::Talk, "no timeout inside Talk");
    }

    #[test]
    fn drink_hops_with_hearts_then_sinks_away() {
        let m = monitor();
        let c = ctx(&m);
        let mut e = Parachute::new(&c, &mut fastrand::Rng::with_seed(3));
        run_phase(&mut e, &c);
        run_phase(&mut e, &c);
        e.react(Reaction::Drank);
        assert_eq!(e.phase(), Phase::React);
        let first = e.update(&c, DT);
        assert_eq!(first.events, vec![EntranceEvent::Burst(Particle::Heart)]);
        assert!(first.feet.y < m.work.bottom && first.pose == Pose::Jump);
        assert!(e.update(&c, DT).events.is_empty(), "burst once");
        run_phase(&mut e, &c);
        assert_eq!(e.phase(), Phase::Exit);
        let (exit_s, exit) = run_phase(&mut e, &c);
        assert!(exit_s <= 1.2 + DT);
        assert!(exit.last().is_some_and(|d| d.feet.y - ACTOR.1 > m.work.bottom - 10.0 && d.clip_in == Some(m.work)));
        assert_eq!(e.phase(), Phase::Done);
    }

    #[test]
    fn leave_and_grab_cut_the_show_short() {
        let m = monitor();
        let c = ctx(&m);
        let mut e = Parachute::new(&c, &mut fastrand::Rng::with_seed(1));
        e.update(&c, DT);
        e.react(Reaction::Leave);
        assert_eq!(e.phase(), Phase::Exit);
        e.react(Reaction::Drank);
        assert_eq!(e.phase(), Phase::Exit, "a late answer does not reopen the show");
        let mut g = Parachute::new(&c, &mut fastrand::Rng::with_seed(1));
        g.react(Reaction::Grabbed);
        assert_eq!(g.phase(), Phase::Done);
    }

    #[test]
    fn mid_air_answer_waits_for_landing_and_mid_air_leave_floats_up() {
        let m = monitor();
        let c = ctx(&m);
        let mut e = Parachute::new(&c, &mut fastrand::Rng::with_seed(5));
        for _ in 0..10 {
            e.update(&c, DT);
        }
        e.react(Reaction::Later);
        assert_eq!(e.phase(), Phase::Enter, "keeps descending");
        run_phase(&mut e, &c);
        let (_, peek) = run_phase(&mut e, &c);
        assert!(peek.iter().any(|d| d.props.iter().any(|p| matches!(p.prop, Prop::Pop { .. }))), "still lands and pops");
        assert_eq!(e.phase(), Phase::React);

        let mut f = Parachute::new(&c, &mut fastrand::Rng::with_seed(5));
        let y = (0..20).map(|_| f.update(&c, DT).feet.y).last().unwrap_or_default();
        f.react(Reaction::Leave);
        let exit: Vec<ActorDirective> = (0..40).map(|_| f.update(&c, DT)).collect();
        assert_eq!(f.phase(), Phase::Done);
        assert!(exit.iter().all(|d| d.feet.y <= y + 0.01 && d.props.iter().any(|p| matches!(p.prop, Prop::Parachute { .. }))));
        assert!(exit.last().is_some_and(|d| d.feet.y <= m.work.top + 0.01), "floats off the top");
    }

    #[test]
    fn landing_pick_skips_the_blocked_band() {
        assert_eq!(landing_x(100.0, 1000.0, None, 0.0), Some(100.0));
        assert_eq!(landing_x(100.0, 1000.0, None, 1.0), Some(1000.0));
        let near = |got: Option<f32>, want: f32| got.is_some_and(|x| (x - want).abs() < 0.01);
        assert!(near(landing_x(100.0, 1000.0, Some((300.0, 900.0)), 0.5), 250.0));
        assert!(near(landing_x(100.0, 1000.0, Some((300.0, 900.0)), 0.9), 970.0));
        assert_eq!(landing_x(100.0, 1000.0, Some((0.0, 2000.0)), 0.5), Some(550.0), "a band covering everything is ignored");
        assert_eq!(landing_x(500.0, 400.0, None, 0.5), None);
    }

    #[test]
    fn lands_beside_the_garden_pot() {
        let m = monitor();
        let mut c = ctx(&m);
        let pot = RectF::new(800.0, 960.0, 900.0, 1040.0);
        c.garden = Some(GardenSpot { pot, stand: PointF::new(760.0, 1040.0) });
        for seed in 0..50 {
            let e = Parachute::new(&c, &mut fastrand::Rng::with_seed(seed));
            assert!(e.land_x >= m.work.left + ACTOR.0 && e.land_x <= m.work.right - ACTOR.0);
            let overlaps = e.land_x + ACTOR.0 * 0.5 >= pot.left && e.land_x - ACTOR.0 * 0.5 <= pot.right;
            assert!(!overlaps, "seed {seed} landed on the pot at {}", e.land_x);
        }
    }
}
