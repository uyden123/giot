//! `window_ride`: stands on top of `ctx.platform` (chosen by the show), plays the shared window-top cycle (`platform::top_stand`: walks back and forth, sits swinging its legs, now and then lies down looking over), and reminds from there (ctx `ride`); follows window moves with sway (`platform::Ride::track` on `ctx.tracked`). Flung (`RideOutcome::Flung`): emits `Say { RideFling }`, `Emotion(Flung)`, `HandOffToPhysics { vel }`. Lost (minimized/closed/maximized): `Say { RideFall }`, `Emotion(FellOffWindow)`, `HandOffToPhysics { vel: 0 }`. The show's physics then lands on another valid window or the floor.

use super::{react_gesture, react_len, ActorDirective, Entrance, EntranceCtx, EntranceEvent, Phase, Reaction};
use crate::anim::{damped_swing, lerp, progress};
use crate::bubble::BubbleStyle;
use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::dialogue::Ctx;
use crate::emotion::EmotionEvent;
use crate::frame::{WindowInfo, WindowKey};
use crate::geom::{PointF, RectF};
use crate::platform::{top_stand, Ride, RideOutcome};

const FALL_S: f32 = 0.6;
const LAND_S: f32 = 0.35;
const ENTER_S: f32 = FALL_S + LAND_S;
const PEEK_S: f32 = 2.4;
const EXIT_S: f32 = 0.9;
/// Exit sinks the feet this many actor heights below the top edge, behind the window.
const SINK_HEIGHTS: f32 = 1.05;

pub struct WindowRide {
    phase: Phase,
    t: f32,
    /// The platform as last re-read; without a platform, a fixed slab right under the work area.
    floor: WindowInfo,
    /// Whether `floor` is a real window to re-read every frame.
    tracks: bool,
    /// Holds the feet offset from the start; restarted on landing so the fall does not count as window motion.
    ride: Ride,
    /// Seconds on the window top (Peek and Talk) driving `top_stand`, which starts from `stand_base`.
    stand_t: f32,
    stand_base: f32,
    stand_seed: u32,
    /// Where the last `top_stand` cycle starts and ends; Talk and React both anchor the bubble here.
    stand_home: f32,
    /// Last feet y relative to the floor's top edge (negative while still falling in).
    rel_y: f32,
    /// Exit starts from this `rel_y`.
    exit_from: f32,
    /// An answer that arrived mid-fall; played once Giọt has landed.
    deferred: Option<Reaction>,
    reaction: Option<Reaction>,
    pending: Vec<EntranceEvent>,
}

/// Window states that make the platform vanish from under Giọt (`platform::LostReason`).
fn gone(w: Option<&WindowInfo>) -> bool {
    w.is_none_or(|w| w.minimized || w.maximized || !w.visible || w.cloaked)
}

impl WindowRide {
    pub fn new(ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> WindowRide {
        let work = ctx.monitor.work;
        let (w, h) = ctx.actor;
        let floor = ctx.platform.copied().unwrap_or(WindowInfo {
            key: WindowKey(0),
            frame: RectF::new(work.left, work.bottom, work.right, work.bottom + h),
            visible: true,
            minimized: false,
            maximized: false,
            cloaked: false,
            foreground: false,
            z: u16::MAX,
        });
        let (lo, hi) = (floor.frame.left.max(work.left) + 0.5 * w, floor.frame.right.min(work.right) - 0.5 * w);
        let x = if lo < hi { lerp(lo, hi, 0.2 + 0.6 * rng.f32()) } else { floor.frame.center().x };
        let ride = Ride::start(&floor, x);
        WindowRide {
            phase: Phase::Enter,
            t: 0.0,
            floor,
            tracks: ctx.platform.is_some(),
            stand_base: ride.offset_x,
            stand_seed: rng.u32(..),
            stand_t: 0.0,
            stand_home: ride.offset_x,
            ride,
            rel_y: work.top - floor.frame.top,
            exit_from: 0.0,
            deferred: None,
            reaction: None,
            pending: Vec::new(),
        }
    }

    fn start_react(&mut self, reaction: Reaction) {
        self.phase = Phase::React;
        self.t = 0.0;
        self.reaction = Some(reaction);
        if reaction == Reaction::Drank {
            self.pending.push(EntranceEvent::Burst(Particle::Heart));
        }
    }

    fn start_exit(&mut self) {
        self.exit_from = self.rel_y;
        self.phase = Phase::Exit;
        self.t = 0.0;
    }

    fn tick(&mut self, dt: f32) {
        self.t += dt;
        let next = match self.phase {
            Phase::Enter if self.t >= ENTER_S => Phase::Peek,
            Phase::Peek if self.t >= PEEK_S => Phase::Talk,
            Phase::React if self.t >= react_len(self.reaction) => Phase::Exit,
            Phase::Exit if self.t >= EXIT_S => Phase::Done,
            _ => return,
        };
        match next {
            Phase::Peek => self.ride = Ride::start(&self.floor, self.floor.frame.left + self.ride.offset_x),
            Phase::Exit => self.exit_from = self.rel_y,
            _ => {}
        }
        self.phase = next;
        self.t = 0.0;
        if next == Phase::Peek {
            if let Some(r) = self.deferred.take() {
                self.start_react(r);
            }
        }
    }

    /// The floor gave way or threw Giọt: hand the actor to the show's physics and end.
    fn hand_off(&mut self, feet: PointF, line: Ctx, emotion: EmotionEvent, vel: PointF) -> ActorDirective {
        self.phase = Phase::Done;
        let mut d = ActorDirective::at(feet);
        d.pose = Pose::Fall;
        d.expr = Some(Expression::Startled);
        d.events = std::mem::take(&mut self.pending);
        d.events.push(EntranceEvent::Say { ctx: line, style: BubbleStyle::Speech });
        d.events.push(EntranceEvent::Emotion(emotion));
        d.events.push(EntranceEvent::HandOffToPhysics { vel });
        d
    }

    fn lost(&mut self, feet: PointF) -> ActorDirective {
        self.hand_off(feet, Ctx::RideFall, EmotionEvent::FellOffWindow, PointF::default())
    }

    fn standing_pose(&self) -> Pose {
        match self.phase {
            Phase::React => react_gesture(self.reaction, self.t).map_or(Pose::Sit { swing: 0.0 }, |(pose, _)| pose),
            Phase::Enter | Phase::Peek | Phase::Talk | Phase::Exit | Phase::Done => Pose::Stand,
        }
    }
}

impl Entrance for WindowRide {
    fn phase(&self) -> Phase {
        self.phase
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        let dt = dt.max(0.0);
        let reread = if self.tracks { ctx.tracked.map(|w| w.copied()) } else { None };
        let work = ctx.monitor.work;
        let (w, h) = ctx.actor;
        let was_falling = self.phase == Phase::Enter;
        self.tick(dt);

        let mut sway = 0.0;
        if was_falling {
            if let Some(cur) = reread {
                if gone(cur.as_ref()) {
                    let at_y = self.floor.frame.top + self.rel_y;
                    return self.lost(PointF::new(self.floor.frame.left + self.ride.offset_x, at_y));
                }
                if let Some(cur) = cur {
                    self.floor = cur;
                    if self.phase == Phase::Peek {
                        self.ride = Ride::start(&cur, cur.frame.left + self.ride.offset_x);
                    }
                }
            }
        } else if self.phase != Phase::Done {
            if let Some(cur) = reread {
                match self.ride.track(cur.as_ref(), dt, ctx.scale) {
                    RideOutcome::Steady { sway: s, .. } => sway = s,
                    RideOutcome::Lost { .. } | RideOutcome::Flung { .. } if self.phase == Phase::Exit => {
                        self.phase = Phase::Done;
                        return ActorDirective::at(self.ride.feet(&self.floor.frame).offset(0.0, self.rel_y));
                    }
                    RideOutcome::Lost { feet, .. } => return self.lost(feet),
                    RideOutcome::Flung { feet, vel } => return self.hand_off(feet, Ctx::RideFling, EmotionEvent::Flung, vel),
                }
                if let Some(cur) = cur {
                    self.floor = cur;
                }
            }
        }

        let frame = self.floor.frame;
        let mut stand = None;
        if matches!(self.phase, Phase::Peek | Phase::Talk) {
            self.stand_t += dt;
            let s = top_stand(self.stand_t, Ride::span(&frame, &work, w), self.stand_base, self.stand_seed, ctx.scale);
            self.ride.offset_x = s.x;
            self.stand_home = s.home;
            stand = Some(s);
        }
        let mut d = ActorDirective::at(self.ride.feet(&frame));
        d.pose = stand.map_or_else(|| self.standing_pose(), |s| s.pose);
        if let Some(s) = stand {
            d.flip_x = s.flip_x;
            if s.pose == Pose::LieDown {
                d.expr = Some(Expression::Curious);
            }
        }
        d.rotation = sway;
        match self.phase {
            Phase::Enter if self.t < FALL_S => {
                d.feet.y = lerp(work.top, frame.top, progress(self.t, FALL_S).powi(2));
                d.pose = Pose::Fall;
                d.clip_in = Some(work);
            }
            Phase::Enter => d.squash = 1.0 - damped_swing(0.25, 7.0, 0.35, self.t - FALL_S),
            Phase::React => d.feet.y -= react_gesture(self.reaction, self.t).map_or(0.0, |(_, lift)| lift) * h,
            Phase::Exit | Phase::Done => {
                let p = if self.phase == Phase::Done { 1.0 } else { progress(self.t, EXIT_S) };
                d.feet.y = frame.top + lerp(self.exit_from, SINK_HEIGHTS * h, p * p);
                d.clip_out = Some(frame);
                d.clip_in = Some(RectF::new(work.left, work.top, work.right, frame.bottom.min(work.bottom)));
            }
            _ => {}
        }
        if matches!(self.phase, Phase::Talk | Phase::React) {
            let at = PointF::new(frame.left + self.stand_home, d.feet.y);
            d.bubble_anchor = Some((ctx.body)(d.pose, at).head_top);
        }
        if self.tracks && self.phase != Phase::Done {
            d.request.track = Some(self.floor.key);
        }
        self.rel_y = d.feet.y - frame.top;
        d.events = std::mem::take(&mut self.pending);
        d
    }

    fn react(&mut self, reaction: Reaction) {
        match reaction {
            Reaction::Grabbed => self.phase = Phase::Done,
            Reaction::Leave if !matches!(self.phase, Phase::Exit | Phase::Done) => self.start_exit(),
            Reaction::TalkDone | Reaction::Drank | Reaction::Later | Reaction::Ignored => match self.phase {
                Phase::Enter => self.deferred = Some(reaction),
                Phase::Peek | Phase::Talk => self.start_react(reaction),
                _ => {}
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::BodyAnchors;
    use crate::frame::MonitorInfo;
    use crate::time::{Date, LocalDateTime, TimeOfDay};

    const ACTOR: (f32, f32) = (100.0, 140.0);
    const DT: f32 = 1.0 / 30.0;
    const KEY: WindowKey = WindowKey(7);

    fn monitor() -> MonitorInfo {
        MonitorInfo::new(RectF::new(0.0, 0.0, 1920.0, 1080.0), RectF::new(0.0, 0.0, 1920.0, 1040.0), 96)
    }

    fn body(_: Pose, feet: PointF) -> BodyAnchors {
        BodyAnchors::approx(feet, ACTOR)
    }

    fn window(frame: RectF) -> WindowInfo {
        WindowInfo { key: KEY, frame, visible: true, minimized: false, maximized: false, cloaked: false, foreground: true, z: 0 }
    }

    fn ctx<'a>(m: &'a MonitorInfo, platform: Option<&'a WindowInfo>, tracked: Option<Option<&'a WindowInfo>>) -> EntranceCtx<'a> {
        let now = LocalDateTime::at(Date::new(2026, 12, 14).expect("valid date"), TimeOfDay::hm(10, 0));
        EntranceCtx {
            monitor: m,
            scale: 1.0,
            actor: ACTOR,
            cursor: PointF::new(960.0, 500.0),
            now,
            mono_ms: 0,
            level: 3,
            foreground: platform,
            windows: &[],
            tracked,
            platform,
            garden: None,
            body: &body,
        }
    }

    /// Runs until the phase changes; returns the seconds spent and every directive seen.
    fn run_phase(e: &mut WindowRide, c: &EntranceCtx<'_>) -> (f32, Vec<ActorDirective>) {
        let start = e.phase();
        let mut seen = Vec::new();
        let mut t = 0.0;
        while e.phase() == start && t < 30.0 {
            seen.push(e.update(c, DT));
            t += DT;
        }
        (t, seen)
    }

    fn riding(m: &MonitorInfo, win: &WindowInfo, seed: u64) -> WindowRide {
        let c = ctx(m, Some(win), Some(Some(win)));
        let mut e = WindowRide::new(&c, &mut fastrand::Rng::with_seed(seed));
        run_phase(&mut e, &c);
        run_phase(&mut e, &c);
        assert_eq!(e.phase(), Phase::Talk);
        e
    }

    fn lost_events(vel: PointF) -> Vec<EntranceEvent> {
        vec![
            EntranceEvent::Say { ctx: Ctx::RideFall, style: BubbleStyle::Speech },
            EntranceEvent::Emotion(EmotionEvent::FellOffWindow),
            EntranceEvent::HandOffToPhysics { vel },
        ]
    }

    #[test]
    fn drops_onto_the_window_walks_along_the_top_then_talks_from_there() {
        let m = monitor();
        let win = window(RectF::new(200.0, 400.0, 900.0, 900.0));
        let c = ctx(&m, Some(&win), Some(Some(&win)));
        let mut e = WindowRide::new(&c, &mut fastrand::Rng::with_seed(1));
        let (enter_s, enter) = run_phase(&mut e, &c);
        assert!(enter_s <= 1.5 + DT);
        assert!(enter.iter().all(|d| d.request.track == Some(KEY)));
        assert!(enter[0].feet.y < win.frame.top && enter[0].pose == Pose::Fall);
        assert!(enter.iter().any(|d| d.feet.y == win.frame.top && d.squash < 1.0), "lands with a squash");
        let (peek_s, peek) = run_phase(&mut e, &c);
        assert!(peek_s <= 2.5 + DT);
        assert!(peek.iter().any(|d| matches!(d.pose, Pose::Walk { .. })));
        let xs: Vec<f32> = peek.iter().map(|d| d.feet.x).collect();
        assert!(xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min) > 20.0, "walks along the top");
        assert!(peek.iter().all(|d| d.feet.y == win.frame.top && d.feet.x - ACTOR.0 * 0.5 >= win.frame.left && d.feet.x + ACTOR.0 * 0.5 <= win.frame.right));
        let talk = e.update(&c, DT);
        assert!(matches!(talk.pose, Pose::Sit { .. }));
        assert_eq!(talk.feet.y, win.frame.top);
        assert!(talk.feet.x - ACTOR.0 * 0.5 >= win.frame.left && talk.feet.x + ACTOR.0 * 0.5 <= win.frame.right);
        assert!(talk.bubble_anchor.is_some() && talk.request.track == Some(KEY));
    }

    #[test]
    fn talking_walks_back_and_forth_sits_and_now_and_then_lies_down_under_a_steady_bubble() {
        let m = monitor();
        let win = window(RectF::new(200.0, 400.0, 900.0, 900.0));
        let c = ctx(&m, Some(&win), Some(Some(&win)));
        let mut e = riding(&m, &win, 1);
        let talk: Vec<ActorDirective> = (0..(10.0 * crate::tuning::TOP_CYCLE_S / DT) as usize).map(|_| e.update(&c, DT)).collect();
        assert_eq!(e.phase(), Phase::Talk);
        assert!(talk.iter().any(|d| matches!(d.pose, Pose::Walk { .. })) && talk.iter().any(|d| matches!(d.pose, Pose::Sit { .. })) && talk.iter().any(|d| d.pose == Pose::LieDown));
        assert!(talk.iter().filter(|d| d.pose == Pose::LieDown).count() < talk.len() / 2, "mostly not lying");
        let walking: Vec<&ActorDirective> = talk.iter().filter(|d| matches!(d.pose, Pose::Walk { .. })).collect();
        assert!(walking.iter().any(|d| d.flip_x) && walking.iter().any(|d| !d.flip_x), "back and forth");
        let xs: Vec<f32> = talk.iter().map(|d| d.feet.x).collect();
        assert!(xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min) > 20.0, "walks along the top while talking");
        assert!(talk.iter().all(|d| d.feet.y == win.frame.top && d.feet.x - ACTOR.0 * 0.5 >= win.frame.left && d.feet.x + ACTOR.0 * 0.5 <= win.frame.right));
        let anchors: Vec<PointF> = talk.iter().map(|d| d.bubble_anchor.expect("bubble anchor")).collect();
        assert!(anchors.windows(2).all(|p| p[0].x == p[1].x), "the bubble stays put while she walks");
    }

    #[test]
    fn the_bubble_stays_at_the_same_anchor_from_talk_into_react() {
        let m = monitor();
        let win = window(RectF::new(200.0, 400.0, 900.0, 900.0));
        let c = ctx(&m, Some(&win), Some(Some(&win)));
        let mut e = riding(&m, &win, 1);
        let mut before = e.update(&c, DT);
        for _ in 0..200 {
            before = e.update(&c, DT);
        }
        e.react(Reaction::Drank);
        assert_eq!(e.phase(), Phase::React);
        let after = e.update(&c, DT);
        assert_eq!(after.bubble_anchor.map(|a| a.x), before.bubble_anchor.map(|a| a.x));
    }

    #[test]
    fn walking_on_top_follows_the_window_and_still_gets_flung() {
        let m = monitor();
        let mut win = window(RectF::new(200.0, 400.0, 900.0, 900.0));
        let mut e = riding(&m, &win, 2);
        let mut offsets = Vec::new();
        for _ in 0..90 {
            win.frame = win.frame.translate(2.0, 0.0);
            let d = e.update(&ctx(&m, Some(&win), Some(Some(&win))), DT);
            assert!(d.events.is_empty() && d.feet.y == win.frame.top);
            offsets.push(d.feet.x - win.frame.left);
        }
        assert!(offsets.iter().cloned().fold(f32::MIN, f32::max) - offsets.iter().cloned().fold(f32::MAX, f32::min) > 20.0, "walks relative to the moving window");
        win.frame = win.frame.translate(400.0, 0.0);
        let d = e.update(&ctx(&m, Some(&win), Some(Some(&win))), DT);
        assert_eq!(e.phase(), Phase::Done);
        let vel = d.events.iter().find_map(|ev| if let EntranceEvent::HandOffToPhysics { vel } = ev { Some(*vel) } else { None });
        assert!(vel.is_some_and(|v| v.x > 1000.0), "flung along the yank: {vel:?}");
    }

    #[test]
    fn follows_a_moving_window_and_sways() {
        let m = monitor();
        let mut win = window(RectF::new(200.0, 400.0, 900.0, 900.0));
        let mut e = riding(&m, &win, 2);
        let start = e.update(&ctx(&m, Some(&win), Some(Some(&win))), DT);
        let mut last = start.clone();
        for _ in 0..10 {
            win.frame = win.frame.translate(4.0, 1.0);
            last = e.update(&ctx(&m, Some(&win), Some(Some(&win))), DT);
            assert!(last.events.is_empty());
        }
        assert!((last.feet.y - start.feet.y - 10.0).abs() < 0.01);
        assert!(last.feet.x - ACTOR.0 * 0.5 >= win.frame.left && last.feet.x + ACTOR.0 * 0.5 <= win.frame.right, "rides along with the window");
        for _ in 0..3 {
            win.frame = win.frame.translate(-12.0, 0.0);
            last = e.update(&ctx(&m, Some(&win), Some(Some(&win))), DT);
        }
        assert!(last.rotation.abs() > 0.01, "sways when the window changes direction");
        assert_eq!(e.phase(), Phase::Talk);
    }

    #[test]
    fn minimized_or_closed_window_drops_giot_with_the_fall_line() {
        let m = monitor();
        let win = window(RectF::new(200.0, 400.0, 900.0, 900.0));
        let mut e = riding(&m, &win, 3);
        let mut mini = win;
        mini.minimized = true;
        let d = e.update(&ctx(&m, None, Some(Some(&mini))), DT);
        assert_eq!(d.events, lost_events(PointF::default()));
        assert_eq!(d.feet.y, win.frame.top);
        assert_eq!(e.phase(), Phase::Done);

        let mut e = riding(&m, &win, 3);
        let d = e.update(&ctx(&m, None, Some(None)), DT);
        assert_eq!(d.events, lost_events(PointF::default()));
        assert_eq!(e.phase(), Phase::Done);

        let mut e = riding(&m, &win, 3);
        let mut maxed = win;
        maxed.maximized = true;
        assert_eq!(e.update(&ctx(&m, None, Some(Some(&maxed))), DT).events, lost_events(PointF::default()));
    }

    #[test]
    fn yanked_window_flings_giot_with_its_velocity() {
        let m = monitor();
        let mut win = window(RectF::new(200.0, 400.0, 900.0, 900.0));
        let mut e = riding(&m, &win, 4);
        e.update(&ctx(&m, Some(&win), Some(Some(&win))), DT);
        win.frame = win.frame.translate(400.0, 0.0);
        let d = e.update(&ctx(&m, Some(&win), Some(Some(&win))), DT);
        assert_eq!(e.phase(), Phase::Done);
        let [say, emotion, EntranceEvent::HandOffToPhysics { vel }] = d.events.as_slice() else { panic!("events: {:?}", d.events) };
        assert_eq!(*say, EntranceEvent::Say { ctx: Ctx::RideFling, style: BubbleStyle::Speech });
        assert_eq!(*emotion, EntranceEvent::Emotion(EmotionEvent::Flung));
        assert!(vel.x > 1000.0, "launched along the yank: {vel:?}");
    }

    #[test]
    fn window_lost_mid_fall_also_hands_off() {
        let m = monitor();
        let win = window(RectF::new(200.0, 400.0, 900.0, 900.0));
        let c = ctx(&m, Some(&win), Some(Some(&win)));
        let mut e = WindowRide::new(&c, &mut fastrand::Rng::with_seed(5));
        e.update(&c, DT);
        let d = e.update(&ctx(&m, None, Some(None)), DT);
        assert_eq!(d.events, lost_events(PointF::default()));
        assert!(d.feet.y < win.frame.top);
        assert_eq!(e.phase(), Phase::Done);
    }

    #[test]
    fn drink_then_sinks_behind_the_window() {
        let m = monitor();
        let win = window(RectF::new(200.0, 400.0, 900.0, 900.0));
        let c = ctx(&m, Some(&win), Some(Some(&win)));
        let mut e = riding(&m, &win, 6);
        e.react(Reaction::Drank);
        let hop = e.update(&c, DT);
        assert_eq!(hop.events, vec![EntranceEvent::Burst(Particle::Heart)]);
        assert!(hop.feet.y < win.frame.top);
        run_phase(&mut e, &c);
        let (exit_s, exit) = run_phase(&mut e, &c);
        assert!(exit_s <= 1.2 + DT);
        let last = exit.last().expect("frames");
        assert_eq!(last.clip_out, Some(win.frame));
        assert!(last.feet.y - ACTOR.1 > win.frame.top, "head below the top edge, hidden by clip_out");
        assert_eq!(e.phase(), Phase::Done);
    }

    #[test]
    fn without_a_platform_it_rides_the_floor_and_tracks_nothing() {
        let m = monitor();
        let c = ctx(&m, None, None);
        let mut e = WindowRide::new(&c, &mut fastrand::Rng::with_seed(8));
        let (_, enter) = run_phase(&mut e, &c);
        assert!(enter.iter().all(|d| d.request.track.is_none()));
        run_phase(&mut e, &c);
        let talk = e.update(&c, DT);
        assert_eq!(talk.feet.y, m.work.bottom);
        assert!(talk.bubble_anchor.is_some());
        e.react(Reaction::Leave);
        let (_, exit) = run_phase(&mut e, &c);
        let last = exit.last().expect("frames");
        assert!(last.feet.y - ACTOR.1 >= m.work.bottom && last.clip_in.is_some_and(|r| r.bottom <= m.work.bottom));
    }

    #[test]
    fn answer_mid_fall_waits_for_the_landing() {
        let m = monitor();
        let win = window(RectF::new(200.0, 400.0, 900.0, 900.0));
        let c = ctx(&m, Some(&win), Some(Some(&win)));
        let mut e = WindowRide::new(&c, &mut fastrand::Rng::with_seed(9));
        e.update(&c, DT);
        e.react(Reaction::Later);
        assert_eq!(e.phase(), Phase::Enter);
        run_phase(&mut e, &c);
        assert_eq!(e.phase(), Phase::React);
        let d = e.update(&c, DT);
        assert_eq!(d.feet.y, win.frame.top);
        assert!(matches!(d.pose, Pose::Wave { .. }));
    }
}
