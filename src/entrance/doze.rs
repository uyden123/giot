//! `doze`: only 13:30-15:00: dozes in a bottom corner with a "Zzz" thought bubble (`Say { ctx: Doze, style: Thought }`); a click (`Reaction::Clicked`) startles it awake (`Expression::Startled`, `Say { ctx: Wake, style: Speech }`) before Talk.

use super::{react_gesture, react_len, ActorDirective, Entrance, EntranceCtx, EntranceEvent, Phase, Reaction};
use crate::anim::{ease_in_out, lerp, progress};
use crate::bubble::BubbleStyle;
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::dialogue::Ctx;
use crate::geom::PointF;
use crate::render::props::{Prop, PropSpec};
use std::f32::consts::{PI, TAU};

const ENTER_S: f32 = 1.4;
/// Dozing part of Peek, long enough to notice the Zzz and click (the doze exception to the 2.5 s Peek cap in architecture.md § Entrance contract); a click ends it early, otherwise Giọt wakes up by itself.
const DOZE_S: f32 = 6.0;
/// Waking part of Peek, before Talk.
const WAKE_S: f32 = 0.9;
const EXIT_S: f32 = 1.1;
/// Feet distance from the side edge of the work area, in actor widths.
const CORNER_WIDTHS: f32 = 0.9;
const OFFSCREEN_WIDTHS: f32 = 0.6;
const STEP_PERIOD_S: f32 = 0.7;
const NOD_RAD: f32 = 0.12;
const NOD_PERIOD_S: f32 = 1.8;
const JOLT_S: f32 = 0.4;
const JOLT_HEIGHTS: f32 = 0.2;

pub struct Doze {
    phase: Phase,
    t: f32,
    from_right: bool,
    /// Peek time when Giọt woke up, and whether a click did it.
    wake: Option<(f32, bool)>,
    /// Events to hand out with the next directive.
    pending: Vec<EntranceEvent>,
    reaction: Option<Reaction>,
}

impl Doze {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Doze {
        let mid = ctx.monitor.work.center().x;
        let from_right = ctx.garden.map_or_else(|| rng.bool(), |g| g.pot.center().x < mid);
        Doze { phase: Phase::Enter, t: 0.0, from_right, wake: None, pending: Vec::new(), reaction: None }
    }

    /// (corner spot, off-screen start) feet x.
    fn xs(&self, ctx: &EntranceCtx<'_>) -> (f32, f32) {
        let work = ctx.monitor.work;
        let w = ctx.actor.0;
        if self.from_right {
            (work.right - CORNER_WIDTHS * w, work.right + OFFSCREEN_WIDTHS * w)
        } else {
            (work.left + CORNER_WIDTHS * w, work.left - OFFSCREEN_WIDTHS * w)
        }
    }

    /// Pins a self-wake to `DOZE_S`; a click only comes earlier, so Peek always ends by `DOZE_S + WAKE_S`.
    fn wake_up(&mut self, clicked: bool) {
        self.wake = Some((self.t.min(DOZE_S), clicked));
        if clicked {
            self.pending.push(EntranceEvent::Say { ctx: Ctx::Wake, style: BubbleStyle::Speech });
        }
    }

    fn tick(&mut self, dt: f32) {
        self.t += dt;
        let next = match self.phase {
            Phase::Enter if self.t >= ENTER_S => Phase::Peek,
            Phase::Peek => match self.wake {
                None if self.t >= DOZE_S => {
                    self.wake_up(false);
                    return;
                }
                Some((at, _)) if self.t - at >= WAKE_S => Phase::Talk,
                _ => return,
            },
            Phase::React if self.t >= react_len(self.reaction) => Phase::Exit,
            Phase::Exit if self.t >= EXIT_S => Phase::Done,
            _ => return,
        };
        if next == Phase::Peek {
            self.pending.push(EntranceEvent::Say { ctx: Ctx::Doze, style: BubbleStyle::Thought });
        }
        self.phase = next;
        self.t = 0.0;
    }
}

impl Entrance for Doze {
    fn phase(&self) -> Phase {
        self.phase
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        self.tick(dt.max(0.0));
        let (spot_x, off_x) = self.xs(ctx);
        let floor = ctx.monitor.work.bottom;
        let h = ctx.actor.1;
        let spot = PointF::new(spot_x, floor);
        let mut d = ActorDirective::at(spot);
        d.flip_x = self.from_right;
        match self.phase {
            Phase::Enter => {
                d.feet = PointF::new(lerp(off_x, spot_x, ease_in_out(progress(self.t, ENTER_S))), floor);
                d.pose = Pose::Walk { phase: (self.t / STEP_PERIOD_S).fract() };
                d.expr = Some(Expression::Yawning);
                d.clip_in = Some(ctx.monitor.work);
            }
            Phase::Peek => match self.wake.map(|(at, clicked)| (self.t - at, clicked)) {
                None => {
                    d.pose = Pose::Sit { swing: 0.0 };
                    d.expr = Some(Expression::Sleeping);
                    d.rotation = NOD_RAD * (0.5 + 0.5 * (TAU * self.t / NOD_PERIOD_S).sin());
                    d.props.push(PropSpec { prop: Prop::Zzz { t: self.t }, at: (ctx.body)(d.pose, spot).head_top });
                }
                Some((w, true)) => {
                    if w < JOLT_S {
                        d.feet = spot.offset(0.0, -JOLT_HEIGHTS * h * (PI * w / JOLT_S).sin());
                        d.pose = Pose::Jump;
                    }
                    d.expr = Some(Expression::Startled);
                }
                Some((w, false)) => {
                    d.pose = Pose::Stretch { phase: progress(w, WAKE_S) };
                    d.expr = Some(Expression::Yawning);
                }
            },
            Phase::Talk => {}
            Phase::React => {
                if let Some((pose, lift)) = react_gesture(self.reaction, self.t) {
                    d.feet = spot.offset(0.0, -lift * h);
                    d.pose = pose;
                }
            }
            Phase::Exit | Phase::Done => {
                let p = if self.phase == Phase::Done { 1.0 } else { progress(self.t, EXIT_S) };
                d.feet = PointF::new(lerp(spot_x, off_x, ease_in_out(p)), floor);
                d.pose = Pose::Walk { phase: (self.t / STEP_PERIOD_S).fract() };
                d.flip_x = !self.from_right;
                d.clip_in = Some(ctx.monitor.work);
            }
        }
        if matches!(self.phase, Phase::Peek | Phase::Talk | Phase::React) {
            d.bubble_anchor = Some((ctx.body)(d.pose, d.feet).head_top);
        }
        d.events = std::mem::take(&mut self.pending);
        d
    }

    fn react(&mut self, reaction: Reaction) {
        match reaction {
            Reaction::Grabbed => self.phase = Phase::Done,
            Reaction::Clicked(_) if self.phase == Phase::Peek && self.wake.is_none() => self.wake_up(true),
            Reaction::Leave if !matches!(self.phase, Phase::Exit | Phase::Done) => {
                self.phase = Phase::Exit;
                self.t = 0.0;
            }
            Reaction::TalkDone | Reaction::Drank | Reaction::Later | Reaction::Ignored
                if matches!(self.phase, Phase::Enter | Phase::Peek | Phase::Talk) =>
            {
                self.phase = Phase::React;
                self.t = 0.0;
                self.reaction = Some(reaction);
                if reaction == Reaction::Drank {
                    self.pending.push(EntranceEvent::Burst(Particle::Heart));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::{BodyAnchors, Region};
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
        let now = LocalDateTime::at(Date::new(2026, 12, 14).expect("valid date"), TimeOfDay::hm(14, 0));
        EntranceCtx {
            monitor: m,
            scale: 1.0,
            actor: ACTOR,
            cursor: PointF::new(960.0, 500.0),
            now,
            mono_ms: 0,
            level: 2,
            foreground: None,
            windows: &[],
            tracked: None,
            platform: None,
            garden: None,
            body: &body,
        }
    }

    /// Runs until the phase changes; returns the seconds spent and every event emitted.
    fn run_phase(e: &mut Doze, c: &EntranceCtx<'_>) -> (f32, Vec<EntranceEvent>) {
        let start = e.phase();
        let mut events = Vec::new();
        let mut t = 0.0;
        while e.phase() == start && t < 30.0 {
            events.extend(e.update(c, DT).events);
            t += DT;
        }
        (t, events)
    }

    const DOZE_SAY: EntranceEvent = EntranceEvent::Say { ctx: Ctx::Doze, style: BubbleStyle::Thought };
    const WAKE_SAY: EntranceEvent = EntranceEvent::Say { ctx: Ctx::Wake, style: BubbleStyle::Speech };

    #[test]
    fn walks_into_a_bottom_corner_and_dozes_with_a_zzz_bubble() {
        let m = monitor();
        let c = ctx(&m);
        let mut e = Doze::new(&c, &mut fastrand::Rng::with_seed(1));
        let (enter_s, enter_events) = run_phase(&mut e, &c);
        assert!(enter_s <= 1.5 + DT);
        assert_eq!(enter_events, vec![DOZE_SAY], "the Zzz thought bubble starts with the doze");
        let doze = e.update(&c, DT);
        assert_eq!(doze.expr, Some(Expression::Sleeping));
        assert!(doze.props.iter().any(|p| matches!(p.prop, Prop::Zzz { .. })));
        assert!(doze.bubble_anchor.is_some(), "the thought bubble needs an anchor");
        assert_eq!(doze.feet.y, m.work.bottom);
        let corner = doze.feet.x.min(m.work.right - doze.feet.x);
        assert!(corner <= ACTOR.0, "sits in a corner, {corner} px from the side");
        assert!(e.update(&c, DT).events.is_empty(), "Zzz said once");
    }

    #[test]
    fn click_startles_it_awake_with_the_wake_line_before_talk() {
        let m = monitor();
        let c = ctx(&m);
        let mut e = Doze::new(&c, &mut fastrand::Rng::with_seed(2));
        e.react(Reaction::Clicked(Region::Head));
        assert!(e.update(&c, DT).events.is_empty(), "a click while walking in does not wake anything");
        run_phase(&mut e, &c);
        for _ in 0..20 {
            e.update(&c, DT);
        }
        e.react(Reaction::Clicked(Region::Body));
        let woke = e.update(&c, DT);
        assert_eq!(woke.events, vec![WAKE_SAY]);
        assert_eq!(woke.expr, Some(Expression::Startled));
        assert!(woke.feet.y < m.work.bottom, "jolts up");
        assert_eq!(e.phase(), Phase::Peek, "the wake line comes before Talk");
        let (wake_s, rest) = run_phase(&mut e, &c);
        assert!(wake_s <= WAKE_S + DT && rest.is_empty());
        assert_eq!(e.phase(), Phase::Talk);
        e.react(Reaction::Clicked(Region::Head));
        let talk = e.update(&c, DT);
        assert!(talk.events.is_empty() && talk.expr.is_none() && talk.bubble_anchor.is_some());
    }

    #[test]
    fn wakes_by_itself_without_the_wake_line() {
        let m = monitor();
        let c = ctx(&m);
        let mut e = Doze::new(&c, &mut fastrand::Rng::with_seed(3));
        run_phase(&mut e, &c);
        let (peek_s, events) = run_phase(&mut e, &c);
        assert!(peek_s <= DOZE_S + WAKE_S + DT, "peek took {peek_s}");
        assert!(!events.contains(&WAKE_SAY));
        assert_eq!(e.phase(), Phase::Talk);
    }

    #[test]
    fn a_click_on_the_last_dozing_frame_still_talks_within_the_peek_cap() {
        let m = monitor();
        let c = ctx(&m);
        let mut e = Doze::new(&c, &mut fastrand::Rng::with_seed(5));
        run_phase(&mut e, &c);
        let mut dozing_s = 0.0;
        while e.t + DT < DOZE_S {
            e.update(&c, DT);
            dozing_s += DT;
        }
        assert!(e.wake.is_none(), "still dozing");
        e.react(Reaction::Clicked(Region::Head));
        let (waking_s, events) = run_phase(&mut e, &c);
        assert_eq!(events, vec![WAKE_SAY]);
        assert_eq!(e.phase(), Phase::Talk);
        assert!(dozing_s + waking_s <= DOZE_S + WAKE_S + DT, "peek took {}", dozing_s + waking_s);
    }

    #[test]
    fn picks_the_corner_away_from_the_garden_pot_and_walks_back_out() {
        let m = monitor();
        let mut c = ctx(&m);
        let pot = RectF::new(1700.0, 960.0, 1800.0, 1040.0);
        c.garden = Some(GardenSpot { pot, stand: PointF::new(1660.0, 1040.0) });
        for seed in 0..10 {
            assert!(!Doze::new(&c, &mut fastrand::Rng::with_seed(seed)).from_right);
        }
        let mut e = Doze::new(&c, &mut fastrand::Rng::with_seed(4));
        run_phase(&mut e, &c);
        run_phase(&mut e, &c);
        e.react(Reaction::Drank);
        assert_eq!(e.update(&c, DT).events, vec![EntranceEvent::Burst(Particle::Heart)]);
        run_phase(&mut e, &c);
        let (exit_s, _) = run_phase(&mut e, &c);
        assert!(exit_s <= 1.2 + DT);
        let gone = e.update(&c, DT);
        assert!(gone.feet.x + ACTOR.0 * 0.5 < m.work.left && gone.clip_in == Some(m.work));
        assert_eq!(e.phase(), Phase::Done);
    }
}
