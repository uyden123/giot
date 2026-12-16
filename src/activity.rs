//! Non-reminder motions for Giọt, reusing the `Entrance` trait (Talk phase optional): ambient moments (water the garden,
//! slide down a screen edge, stroll on a window top, chase the cursor a few steps, ask Con Trỏ for a high five, yawn,
//! exercise, watch a few raindrops), the sitting-alert stretch, the post-drink garden watering, celebrating, and a
//! generic leave after physics took over. Ambient ones end within `AMBIENT_MAX_MS`.

use crate::anim;
use crate::bubble::BubbleStyle;
use crate::character::expression::{Expression, Particle};
use crate::character::{HeldProp, Pose};
use crate::dialogue::Ctx;
use crate::emotion::EmotionEvent;
use crate::entrance::{ActorDirective, Entrance, EntranceCtx, EntranceEvent, Phase, Reaction};
use crate::frame::{Edge, FrameRequest, WindowInfo, WindowKey};
use crate::geom::{PointF, RectF};
use crate::platform::{top_stand, Ride, RideOutcome};
use crate::render::props::{Prop, PropSpec};
use crate::tuning::{
    BUBBLE_MAX_CHARS, BUBBLE_READ_MIN_MS, BUBBLE_READ_MS_PER_CHAR, FRAME_DT_MAX_S, GARDEN_WATER_SHOW_MS, HIGH_FIVE_HUG_MS,
    HIGH_FIVE_WINDOW_MS, TOP_CYCLE_S, TOP_REST_S, TYPEWRITER_CHARS_PER_S,
};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActivityKind {
    WaterGarden,
    SlideEdge,
    WalkRoof,
    ChaseCursor,
    /// Con Trỏ high five: raise a hand (`Pose::HighFive`, so `HitRegions::hand` exists), wait `HIGH_FIVE_WINDOW_MS`
    /// for `Reaction::HandTouched`; "Bép!" (`Say { HighFive }`, `Emotion(HighFive)`) on touch, run over and hug the
    /// cursor (`HighFiveHug`) if touched within `HIGH_FIVE_HUG_MS`, `HighFiveMiss` after the window.
    HighFiveOffer,
    /// `Expression::Yawning`.
    Yawn,
    Exercise,
    WatchRain,
    /// Sitting alert: Giọt stretches and invites the user to stretch.
    Stretch,
    /// Happy hop in place (level-up, goal reached).
    Celebrate,
    /// Leave the screen from wherever Giọt is (walk to the nearest edge / sink into the taskbar).
    Leave,
}

impl ActivityKind {
    /// Kinds `ambient::pick` may choose.
    pub const AMBIENT: [ActivityKind; 8] = [
        ActivityKind::WaterGarden,
        ActivityKind::SlideEdge,
        ActivityKind::WalkRoof,
        ActivityKind::ChaseCursor,
        ActivityKind::HighFiveOffer,
        ActivityKind::Yawn,
        ActivityKind::Exercise,
        ActivityKind::WatchRain,
    ];
}

/// Builds the motion; `WaterGarden` stands at `ctx.garden.stand` (falls back to `Yawn` without a garden), `WalkRoof`
/// rides `ctx.platform` with `platform::Ride` (falls back to `Yawn` without one). Events go out through
/// `ActorDirective::events`.
///
/// `Say` lines: `GardenWater` (WaterGarden); `HighFiveOffer`, then `HighFive` + `HighFiveHug` or `HighFiveMiss`; `RideFall`/`RideFling` with the `WalkRoof` hand-off; at most one `Ambient` murmur for the other ambient kinds.
/// Only `Stretch` has a Talk phase (the show runs its `stretch` bubble and ends Talk with a reaction); nothing else waits on the show.
/// `Leave` needs the actor's position: from `create` it ends unseen after a short sink, so use `create_at`.
pub fn create(kind: ActivityKind, ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Box<dyn Entrance> {
    Box::new(Activity::new(kind, ctx, rng, None))
}

/// `create` from the actor's current feet (screen px): in-place kinds skip the pop-up and stay there; `WaterGarden`, `SlideEdge` and `WalkRoof` first sink at `feet`, then reappear at their own spot.
pub fn create_at(kind: ActivityKind, ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng, feet: PointF) -> Box<dyn Entrance> {
    Box::new(Activity::new(kind, ctx, rng, Some(feet)))
}

/// Upper bound for the show's safety timeout.
pub fn max_duration_ms(kind: ActivityKind) -> u64 {
    let yawn = POP_S + YAWN_S + DROWSY_S + POP_S;
    let seconds = match kind {
        ActivityKind::WaterGarden => (POP_S + POP_S + WATER_S + POP_S).max(yawn),
        ActivityKind::SlideEdge => POP_S + SLIDE_IN_S + SLIDE_S + SLIDE_LAND_S + WALK_OUT_MAX_S,
        ActivityKind::WalkRoof => (POP_S + POP_S + ROOF_WALK_S + ROOF_REST_S + POP_S).max(yawn),
        ActivityKind::ChaseCursor => POP_S + CHASE_MAX_S + CHASE_END_S + POP_S,
        ActivityKind::HighFiveOffer => {
            let missed = HIGH_FIVE_WINDOW_S + FRAME_DT_MAX_S + MISS_S.max(BEP_S) + POP_S;
            let hugged = HIGH_FIVE_HUG_MS as f32 / 1000.0 + BEP_S + HUG_RUN_S + HUG_S + POP_S;
            missed.max(hugged)
        }
        ActivityKind::Yawn => yawn,
        ActivityKind::Exercise => POP_S + REP_S * REPS + PANT_S + POP_S,
        ActivityKind::WatchRain => POP_S + RAIN_S + POP_S,
        ActivityKind::Stretch => POP_S + stretch_talk_bound_s() + STRETCH_END_S + POP_S,
        ActivityKind::Celebrate => POP_S + HOP_S * HOPS + POP_S,
        ActivityKind::Leave => WALK_OUT_MAX_S.max(POP_S),
    };
    (seconds * 1000.0).ceil() as u64 + (2.0 * FRAME_DT_MAX_S * 1000.0) as u64
}

/// Two timed bubbles of the longest line (an expanded `{ten}` can split one line in two).
fn stretch_talk_bound_s() -> f32 {
    let typing = BUBBLE_MAX_CHARS as f32 / TYPEWRITER_CHARS_PER_S;
    let reading = (BUBBLE_MAX_CHARS as u64 * BUBBLE_READ_MS_PER_CHAR).max(BUBBLE_READ_MIN_MS) as f32 / 1000.0;
    2.0 * (typing + reading)
}

/// Rising from a surface line or sinking back behind it.
const POP_S: f32 = 0.6;
/// Depth below the surface, in actor heights, at which nothing shows (raised hand included).
const HIDE_DEPTH: f32 = 1.3;
const WATER_S: f32 = GARDEN_WATER_SHOW_MS as f32 / 1000.0 - 2.0 * POP_S;
const SLIDE_IN_S: f32 = 0.7;
const SLIDE_S: f32 = 1.6;
const SLIDE_LAND_S: f32 = 1.0;
const SLIDE_LEAN_RAD: f32 = 0.18;
/// The whole roof stand is one `platform::top_stand` cycle, split in two steps so the murmur lands when the rest starts.
const ROOF_REST_S: f32 = TOP_REST_S;
const ROOF_WALK_S: f32 = TOP_CYCLE_S - TOP_REST_S;
const CHASE_MAX_S: f32 = 3.0;
const CHASE_END_S: f32 = 0.8;
const HIGH_FIVE_WINDOW_S: f32 = HIGH_FIVE_WINDOW_MS as f32 / 1000.0;
const BEP_S: f32 = 0.9;
const HUG_RUN_S: f32 = 0.5;
const HUG_S: f32 = 1.2;
const MISS_S: f32 = 1.0;
const YAWN_S: f32 = 2.0;
const DROWSY_S: f32 = 0.8;
const REP_S: f32 = 0.8;
const REPS: f32 = 4.0;
const PANT_S: f32 = 0.7;
const RAIN_S: f32 = 4.6;
const STRETCH_CYCLE_S: f32 = 2.4;
const STRETCH_END_S: f32 = 1.2;
const HOP_S: f32 = 0.6;
const HOPS: f32 = 3.0;
/// Hop height in actor heights.
const HOP_H: f32 = 0.3;
/// A walk-out speeds up into a run rather than take longer than this.
const WALK_OUT_MAX_S: f32 = 2.5;
const WALK_SPEED_LOGICAL: f32 = 140.0;
const CHASE_SPEED_LOGICAL: f32 = 260.0;
const STRIDE_LOGICAL: f32 = 48.0;
/// Chase start distance from the cursor and catch distance, in actor widths.
const CHASE_GAP: f32 = 3.0;
const CATCH_DIST: f32 = 0.3;
/// High-five start distance from the cursor and the farthest hug dash, in actor widths.
const OFFER_GAP: f32 = 1.2;
const HUG_REACH: f32 = 1.5;
/// Started on a window top, the chase stays within this many actor widths of the start.
const LEDGE_CHASE: f32 = 1.5;
const MURMUR_CHANCE: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Sinks where the actor stood before reappearing at the kind's own spot.
    Duck { from: PointF },
    Rise,
    Water,
    SlideIn,
    Slide,
    SlideLand,
    RoofWalk,
    RoofRest,
    Chase,
    ChaseEnd { caught: bool },
    Offer,
    Bep { hug: bool },
    HugRun { from_x: f32, to_x: f32 },
    Hug,
    Miss,
    Yawn,
    Drowsy,
    Reps,
    Pant,
    Rain,
    StretchTalk,
    StretchEnd,
    Hops,
    /// `dy0` = feet height above `home` when the sink began (mid-hop).
    Sink { dy0: f32 },
    WalkOut { from_x: f32, to_x: f32, dur: f32, run: bool },
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Script {
    Plain,
    /// `sign` = -1 for the left edge.
    Slide { sign: f32, edge_x: f32, out_x: f32, top_y: f32 },
    Roof { ride: Ride, frame: RectF, base: f32, clock: f32, seed: u32, pose: Pose, sway: f32 },
    Chase { lo: f32, hi: f32 },
}

struct Activity {
    kind: ActivityKind,
    script: Script,
    step: Step,
    step_t: f32,
    life: f32,
    work: RectF,
    actor: (f32, f32),
    scale: f32,
    taskbar: Edge,
    /// Standing spot of the main motion; its y is the surface line Giọt rises from and sinks behind.
    home: PointF,
    feet: PointF,
    cursor: PointF,
    flip_x: bool,
    expr: Option<Expression>,
    held: Option<HeldProp>,
    murmur: bool,
    stride: f32,
    events: Vec<EntranceEvent>,
}

fn clamp_between(x: f32, lo: f32, hi: f32) -> f32 {
    if lo <= hi {
        x.max(lo).min(hi)
    } else {
        (lo + hi) * 0.5
    }
}

fn mirrored(p: PointF, feet: PointF, flip_x: bool) -> PointF {
    if flip_x {
        PointF::new(2.0 * feet.x - p.x, p.y)
    } else {
        p
    }
}

fn location_bound(kind: ActivityKind) -> bool {
    matches!(kind, ActivityKind::WaterGarden | ActivityKind::SlideEdge | ActivityKind::WalkRoof)
}

fn murmurs(kind: ActivityKind) -> bool {
    matches!(
        kind,
        ActivityKind::SlideEdge
            | ActivityKind::WalkRoof
            | ActivityKind::ChaseCursor
            | ActivityKind::Yawn
            | ActivityKind::Exercise
            | ActivityKind::WatchRain
    )
}

impl Activity {
    fn new(kind: ActivityKind, ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng, at: Option<PointF>) -> Activity {
        let kind = match kind {
            ActivityKind::WaterGarden if ctx.garden.is_none() => ActivityKind::Yawn,
            ActivityKind::WalkRoof if ctx.platform.is_none() => ActivityKind::Yawn,
            k => k,
        };
        let work = ctx.monitor.work;
        let (w, h) = ctx.actor;
        let floor = work.bottom;
        let (expr, held) = Activity::opening_look(kind);
        let mut a = Activity {
            kind,
            script: Script::Plain,
            step: Step::Done,
            step_t: 0.0,
            life: 0.0,
            work,
            actor: ctx.actor,
            scale: ctx.scale.max(0.1),
            taskbar: ctx.monitor.taskbar,
            home: PointF::new(work.center().x, floor),
            feet: PointF::new(work.center().x, floor),
            cursor: ctx.cursor,
            flip_x: false,
            expr,
            held,
            murmur: murmurs(kind) && rng.f32() < MURMUR_CHANCE,
            stride: 0.0,
            events: Vec::new(),
        };
        let (lo, hi) = a.floor_range();
        let toward_room = |x: f32| if x - work.left > work.right - x { -1.0 } else { 1.0 };
        match kind {
            ActivityKind::WaterGarden => {
                if let Some(g) = ctx.garden {
                    a.home = g.stand;
                    a.flip_x = g.pot.center().x < g.stand.x;
                }
            }
            ActivityKind::SlideEdge => {
                let sign = if rng.bool() { -1.0 } else { 1.0 };
                let edge_x = if sign < 0.0 { work.left + 0.5 * w } else { work.right - 0.5 * w };
                let top_y = (work.top + 1.1 * h).min(floor);
                a.script = Script::Slide { sign, edge_x, out_x: edge_x + sign * 1.1 * w, top_y };
                a.home = PointF::new(edge_x, floor);
                a.flip_x = sign > 0.0;
            }
            ActivityKind::WalkRoof => {
                if let Some(p) = ctx.platform {
                    let f = p.frame;
                    let (rlo, rhi) = ((f.left + 0.75 * w).max(work.left + 0.5 * w), (f.right - 0.75 * w).min(work.right - 0.5 * w));
                    let x = if rlo < rhi { rlo + (rhi - rlo) * rng.f32() } else { f.center().x };
                    let ride = Ride::start(p, x);
                    a.home = ride.feet(&f);
                    a.script = Script::Roof { ride, frame: f, base: ride.offset_x, clock: 0.0, seed: rng.u32(..), pose: Pose::Stand, sway: 0.0 };
                }
            }
            ActivityKind::ChaseCursor => {
                let (clo, chi) = match at {
                    Some(p) if !a.on_floor(p) => ((p.x - LEDGE_CHASE * w).max(lo), (p.x + LEDGE_CHASE * w).min(hi)),
                    _ => (lo, hi),
                };
                let start = ctx.cursor.x + toward_room(ctx.cursor.x) * CHASE_GAP * w;
                a.home = PointF::new(clamp_between(start, clo, chi), floor);
                a.script = Script::Chase { lo: clo, hi: chi };
            }
            ActivityKind::HighFiveOffer => {
                let x = ctx.cursor.x + toward_room(ctx.cursor.x) * OFFER_GAP * w;
                a.home = PointF::new(clamp_between(x, lo, hi), floor);
            }
            _ => a.home = PointF::new(lo + (hi - lo).max(0.0) * rng.f32(), floor),
        }
        if let Some(p) = at {
            if !location_bound(kind) {
                a.home = p;
            }
        }
        match kind {
            ActivityKind::HighFiveOffer | ActivityKind::ChaseCursor => a.flip_x = ctx.cursor.x < a.home.x,
            ActivityKind::WatchRain => a.flip_x = toward_room(a.home.x) < 0.0,
            _ => {}
        }
        a.feet = match (at, a.script) {
            (Some(p), _) => p,
            (None, Script::Slide { out_x, top_y, .. }) => PointF::new(out_x, top_y),
            (None, _) => PointF::new(a.home.x, a.home.y + h * HIDE_DEPTH),
        };
        let first = match at {
            Some(from) if location_bound(kind) => Step::Duck { from },
            Some(_) if kind == ActivityKind::Leave => a.exit_step(),
            Some(_) => a.main_step(),
            None if kind == ActivityKind::Leave => a.exit_step(),
            None if kind == ActivityKind::SlideEdge => Step::SlideIn,
            None => Step::Rise,
        };
        a.go(first);
        if kind == ActivityKind::HighFiveOffer {
            a.events.push(EntranceEvent::Say { ctx: Ctx::HighFiveOffer, style: BubbleStyle::Speech });
        }
        a
    }

    fn opening_look(kind: ActivityKind) -> (Option<Expression>, Option<HeldProp>) {
        match kind {
            ActivityKind::WaterGarden => (Some(Expression::Happy), Some(HeldProp::WateringCan)),
            ActivityKind::SlideEdge | ActivityKind::WalkRoof | ActivityKind::ChaseCursor => (Some(Expression::Curious), None),
            ActivityKind::HighFiveOffer | ActivityKind::WatchRain | ActivityKind::Stretch => (Some(Expression::Happy), None),
            ActivityKind::Yawn => (Some(Expression::Sleepy), None),
            ActivityKind::Exercise => (Some(Expression::Determined), None),
            ActivityKind::Celebrate => (Some(Expression::Elated), None),
            ActivityKind::Leave => (None, None),
        }
    }

    fn floor_range(&self) -> (f32, f32) {
        let pad = 0.7 * self.actor.0;
        let (lo, hi) = (self.work.left + pad, self.work.right - pad);
        if lo <= hi {
            (lo, hi)
        } else {
            let c = self.work.center().x;
            (c, c)
        }
    }

    fn on_floor(&self, p: PointF) -> bool {
        (p.y - self.work.bottom).abs() <= 0.1 * self.actor.1
    }

    /// Screen area above a surface line, inside the work area.
    fn above(&self, y: f32) -> RectF {
        RectF::new(self.work.left, self.work.top, self.work.right, y)
    }

    fn main_step(&self) -> Step {
        match self.kind {
            ActivityKind::WaterGarden => Step::Water,
            ActivityKind::SlideEdge => Step::SlideIn,
            ActivityKind::WalkRoof => Step::RoofWalk,
            ActivityKind::ChaseCursor => Step::Chase,
            ActivityKind::HighFiveOffer => Step::Offer,
            ActivityKind::Yawn => Step::Yawn,
            ActivityKind::Exercise => Step::Reps,
            ActivityKind::WatchRain => Step::Rain,
            ActivityKind::Stretch => Step::StretchTalk,
            ActivityKind::Celebrate => Step::Hops,
            ActivityKind::Leave => self.exit_step(),
        }
    }

    fn exit_step(&self) -> Step {
        if let Script::Slide { out_x, .. } = self.script {
            return self.walk_out(out_x);
        }
        if self.kind != ActivityKind::Leave || !self.on_floor(self.feet) {
            return Step::Sink { dy0: self.feet.y - self.home.y };
        }
        let w = self.actor.0;
        let (left, right) = (self.work.left - w, self.work.right + w);
        match self.taskbar {
            Edge::Bottom => Step::Sink { dy0: self.feet.y - self.home.y },
            Edge::Left => self.walk_out(left),
            Edge::Right => self.walk_out(right),
            Edge::Top if self.feet.x - self.work.left < self.work.right - self.feet.x => self.walk_out(left),
            Edge::Top => self.walk_out(right),
        }
    }

    fn walk_out(&self, to_x: f32) -> Step {
        let dist = (to_x - self.feet.x).abs();
        let walk = WALK_SPEED_LOGICAL * self.scale;
        let speed = walk.max(dist / WALK_OUT_MAX_S);
        Step::WalkOut { from_x: self.feet.x, to_x, dur: dist / speed, run: speed > 1.6 * walk }
    }

    fn hug_target(&self) -> f32 {
        let reach = HUG_REACH * self.actor.0;
        let (lo, hi) = self.floor_range();
        clamp_between(self.cursor.x.max(self.home.x - reach).min(self.home.x + reach), lo, hi)
    }

    /// Enters `step` and queues its opening events; the caller owns `step_t`.
    fn go(&mut self, step: Step) {
        self.step = step;
        let say = |ctx| EntranceEvent::Say { ctx, style: BubbleStyle::Speech };
        match step {
            Step::Water => self.events.push(say(Ctx::GardenWater)),
            Step::Miss => self.events.push(say(Ctx::HighFiveMiss)),
            Step::Hug => self.events.extend([
                say(Ctx::HighFiveHug),
                EntranceEvent::Emotion(EmotionEvent::HighFiveHug),
                EntranceEvent::Burst(Particle::Heart),
            ]),
            Step::SlideLand => {
                self.events.push(EntranceEvent::Burst(Particle::Sparkle));
                self.murmur_once();
            }
            Step::ChaseEnd { caught } => {
                self.events.push(EntranceEvent::Burst(if caught { Particle::Heart } else { Particle::Sweat }));
                self.murmur_once();
            }
            Step::Pant => {
                self.events.push(EntranceEvent::Burst(Particle::Sweat));
                self.murmur_once();
            }
            Step::Hops => self.events.push(EntranceEvent::Burst(Particle::Sparkle)),
            Step::RoofRest | Step::Drowsy | Step::Rain => self.murmur_once(),
            _ => {}
        }
    }

    fn murmur_once(&mut self) {
        if std::mem::take(&mut self.murmur) {
            self.events.push(EntranceEvent::Say { ctx: Ctx::Ambient, style: BubbleStyle::Speech });
        }
    }

    /// Seconds the current step lasts; `None` = until a reaction (Talk) or finished.
    fn limit(&self) -> Option<f32> {
        Some(match self.step {
            Step::Duck { .. } | Step::Rise | Step::Sink { .. } => POP_S,
            Step::Water => WATER_S,
            Step::SlideIn => SLIDE_IN_S,
            Step::Slide => SLIDE_S,
            Step::SlideLand => SLIDE_LAND_S,
            Step::RoofWalk => ROOF_WALK_S,
            Step::RoofRest => ROOF_REST_S,
            Step::Chase => CHASE_MAX_S,
            Step::ChaseEnd { .. } => CHASE_END_S,
            Step::Offer => (HIGH_FIVE_WINDOW_S - (self.life - self.step_t)).max(0.0),
            Step::Bep { .. } => BEP_S,
            Step::HugRun { .. } => HUG_RUN_S,
            Step::Hug => HUG_S,
            Step::Miss => MISS_S,
            Step::Yawn => YAWN_S,
            Step::Drowsy => DROWSY_S,
            Step::Reps => REP_S * REPS,
            Step::Pant => PANT_S,
            Step::Rain => RAIN_S,
            Step::StretchEnd => STRETCH_END_S,
            Step::Hops => HOP_S * HOPS,
            Step::WalkOut { dur, .. } => dur,
            Step::StretchTalk | Step::Done => return None,
        })
    }

    fn next(&mut self) {
        let next = match self.step {
            Step::Duck { .. } => {
                if let Script::Roof { ride, frame, .. } = self.script {
                    self.home = ride.feet(&frame);
                }
                self.feet = PointF::new(self.home.x, self.home.y + self.actor.1 * HIDE_DEPTH);
                if self.kind == ActivityKind::SlideEdge {
                    if let Script::Slide { out_x, top_y, .. } = self.script {
                        self.feet = PointF::new(out_x, top_y);
                    }
                    Step::SlideIn
                } else {
                    Step::Rise
                }
            }
            Step::Rise => self.main_step(),
            Step::SlideIn => Step::Slide,
            Step::Slide => Step::SlideLand,
            Step::RoofWalk => Step::RoofRest,
            Step::Chase => Step::ChaseEnd { caught: false },
            Step::Offer => Step::Miss,
            Step::Bep { hug: true } => Step::HugRun { from_x: self.home.x, to_x: self.hug_target() },
            Step::HugRun { .. } => Step::Hug,
            Step::Yawn => Step::Drowsy,
            Step::Reps => Step::Pant,
            Step::Water => {
                self.events.push(EntranceEvent::Burst(Particle::Sparkle));
                self.exit_step()
            }
            Step::SlideLand
            | Step::RoofRest
            | Step::ChaseEnd { .. }
            | Step::Bep { hug: false }
            | Step::Hug
            | Step::Miss
            | Step::Drowsy
            | Step::Pant
            | Step::Rain
            | Step::StretchEnd
            | Step::Hops => self.exit_step(),
            Step::StretchTalk => Step::StretchTalk,
            Step::Sink { .. } | Step::WalkOut { .. } | Step::Done => Step::Done,
        };
        self.go(next);
    }

    /// Re-reads the ridden window; `Some` = the activity ended this frame (hand-off to physics).
    fn track_roof(&mut self, tracked: Option<Option<&WindowInfo>>, dt: f32) -> Option<ActorDirective> {
        let current = tracked?;
        let outcome = match &mut self.script {
            Script::Roof { ride, .. } => ride.track(current, dt, self.scale),
            _ => return None,
        };
        let ducking = matches!(self.step, Step::Duck { .. });
        match outcome {
            RideOutcome::Steady { feet, sway } => {
                if let Script::Roof { frame, sway: s, .. } = &mut self.script {
                    if let Some(w) = current {
                        *frame = w.frame;
                    }
                    *s = sway;
                }
                if !ducking {
                    self.home = feet;
                }
                None
            }
            _ if ducking => {
                self.abandon_roof();
                None
            }
            _ if matches!(self.step, Step::Sink { .. }) => None,
            RideOutcome::Flung { feet, vel } => Some(self.fall(feet, vel, EmotionEvent::Flung, Ctx::RideFling)),
            RideOutcome::Lost { feet, .. } => Some(self.fall(feet, PointF::default(), EmotionEvent::FellOffWindow, Ctx::RideFall)),
        }
    }

    /// The window went before Giọt got there: an in-place yawn on the floor instead.
    fn abandon_roof(&mut self) {
        let (lo, hi) = self.floor_range();
        self.kind = ActivityKind::Yawn;
        self.script = Script::Plain;
        self.home = PointF::new(clamp_between(self.home.x, lo, hi), self.work.bottom);
        (self.expr, self.held) = Activity::opening_look(ActivityKind::Yawn);
    }

    fn fall(&mut self, feet: PointF, vel: PointF, emotion: EmotionEvent, line: Ctx) -> ActorDirective {
        self.step = Step::Done;
        self.feet = feet;
        self.events.extend([
            EntranceEvent::Emotion(emotion),
            EntranceEvent::Say { ctx: line, style: BubbleStyle::Speech },
            EntranceEvent::HandOffToPhysics { vel },
        ]);
        let mut d = ActorDirective::at(feet);
        d.pose = Pose::Fall;
        d.expr = Some(if emotion == EmotionEvent::Flung { Expression::Panicked } else { Expression::Startled });
        d.flip_x = self.flip_x;
        d.events = std::mem::take(&mut self.events);
        d
    }

    fn motion(&mut self, dt: f32) {
        let stride_px = STRIDE_LOGICAL * self.scale;
        match (self.step, self.script) {
            (Step::Chase, Script::Chase { lo, hi }) => {
                let dx = clamp_between(self.cursor.x, lo, hi) - self.home.x;
                if dx.abs() <= CATCH_DIST * self.actor.0 {
                    self.go(Step::ChaseEnd { caught: true });
                    self.step_t = 0.0;
                } else {
                    let step = (CHASE_SPEED_LOGICAL * self.scale * dt).min(dx.abs());
                    self.home.x += step * dx.signum();
                    self.stride += step / stride_px;
                    self.flip_x = dx < 0.0;
                }
            }
            (Step::RoofWalk | Step::RoofRest, Script::Roof { .. }) => {
                let (w, work, scale) = (self.actor.0, self.work, self.scale);
                if let Script::Roof { ride, frame, base, clock, seed, pose, .. } = &mut self.script {
                    *clock += dt;
                    let stand = top_stand(*clock, Ride::span(frame, &work, w), *base, *seed, scale);
                    ride.offset_x = stand.x;
                    *pose = stand.pose;
                    self.flip_x = stand.flip_x;
                    self.home = ride.feet(frame);
                }
            }
            _ => {}
        }
    }

    fn directive(&mut self, ctx: &EntranceCtx<'_>) -> ActorDirective {
        let (w, h) = self.actor;
        let t = self.step_t;
        let p = self.limit().map_or(0.0, |l| anim::progress(t, l));
        let home = self.home;
        let mut feet = home;
        let mut pose = Pose::Stand;
        let mut squash = 1.0;
        let mut rotation = 0.0;
        let mut clip_in = None;
        let mut props = Vec::new();
        let mut bubble_anchor = None;
        let breathe = 1.0 + 0.04 * (t * TAU * 2.0).sin();
        let swing = 0.5 + 0.5 * (t * 2.6).sin();
        let sway = match self.script {
            Script::Roof { sway, .. } => sway,
            _ => 0.0,
        };
        match self.step {
            Step::Duck { from } => {
                feet = PointF::new(from.x, from.y + h * HIDE_DEPTH * p * p);
                clip_in = Some(self.above(from.y));
            }
            Step::Rise => {
                feet.y = home.y + h * HIDE_DEPTH * (1.0 - anim::ease_out_back(p));
                clip_in = Some(self.above(home.y));
                if self.kind == ActivityKind::HighFiveOffer {
                    pose = Pose::HighFive;
                }
                rotation = sway;
            }
            Step::Water => pose = Pose::Water { phase: p },
            Step::SlideIn | Step::Slide => {
                if let Script::Slide { sign, edge_x, out_x, top_y } = self.script {
                    feet = if self.step == Step::SlideIn {
                        PointF::new(anim::lerp(out_x, edge_x, anim::ease_out_cubic(p)), top_y)
                    } else {
                        self.expr = Some(Expression::Elated);
                        PointF::new(edge_x, anim::lerp(top_y, home.y, p * p))
                    };
                    pose = Pose::Sit { swing: 0.5 };
                    rotation = sign * SLIDE_LEAN_RAD;
                    clip_in = Some(self.work);
                }
            }
            Step::SlideLand => {
                pose = if p < 0.3 { Pose::Squashed { amount: 0.6 * (1.0 - p / 0.3) } } else { Pose::Stand };
                self.expr = Some(Expression::Laughing);
            }
            Step::RoofWalk | Step::RoofRest => {
                if let Script::Roof { pose: roof_pose, .. } = self.script {
                    pose = roof_pose;
                }
                self.expr = Some(if pose == Pose::LieDown { Expression::Curious } else { Expression::Happy });
                rotation = sway;
            }
            Step::Chase => {
                pose = Pose::Run { phase: self.stride.fract() };
                self.expr = Some(Expression::Happy);
            }
            Step::ChaseEnd { caught: true } => {
                let air = if p < 0.6 { (PI * p / 0.6).sin() } else { 0.0 };
                feet.y -= HOP_H * h * air;
                pose = if air > 0.2 { Pose::Jump } else { Pose::Stand };
                self.expr = Some(Expression::Laughing);
            }
            Step::ChaseEnd { caught: false } | Step::Pant => {
                squash = breathe;
                self.expr = Some(Expression::Happy);
            }
            Step::Offer => {
                pose = Pose::HighFive;
                self.flip_x = self.cursor.x < home.x;
                self.expr = Some(Expression::Happy);
            }
            Step::Bep { .. } => {
                feet.y -= 0.8 * HOP_H * h * (PI * p).sin();
                pose = if p < 0.3 { Pose::HighFive } else { Pose::Jump };
                self.expr = Some(Expression::Elated);
            }
            Step::HugRun { from_x, to_x } => {
                self.home.x = anim::lerp(from_x, to_x, anim::ease_in_out(p));
                feet = self.home;
                pose = Pose::Run { phase: (p * 2.0).fract() };
                self.flip_x = to_x < from_x;
            }
            Step::Hug => {
                pose = Pose::Hug;
                self.expr = Some(Expression::Blissful);
            }
            Step::Miss => self.expr = Some(Expression::Sad),
            Step::Yawn => {
                pose = Pose::Stretch { phase: p };
                squash = 1.0 + 0.06 * (PI * p).sin();
                self.expr = Some(Expression::Yawning);
            }
            Step::Drowsy => {
                squash = 0.97;
                self.expr = Some(Expression::Sleepy);
            }
            Step::Reps => {
                let u = (t / REP_S).fract();
                if u < 0.5 {
                    let air = (TAU * u).sin();
                    feet.y -= 0.6 * HOP_H * h * air;
                    pose = if air > 0.2 { Pose::Jump } else { Pose::Stand };
                    squash = if air > 0.2 { 1.05 } else { 0.9 };
                } else {
                    pose = Pose::Stretch { phase: (u - 0.5) * 2.0 };
                }
            }
            Step::Rain => {
                pose = Pose::Sit { swing };
                let side = if self.flip_x { -1.0 } else { 1.0 };
                props.push(PropSpec { prop: Prop::Rain { t }, at: PointF::new(home.x + side * 0.9 * w, home.y) });
            }
            Step::StretchTalk => {
                pose = Pose::Stretch { phase: (t / STRETCH_CYCLE_S).fract() };
                bubble_anchor = Some(mirrored((ctx.body)(pose, feet).head_top, feet, self.flip_x));
            }
            Step::StretchEnd => {
                pose = Pose::Stretch { phase: p };
                self.expr = Some(Expression::Blissful);
            }
            Step::Hops => {
                let air = (PI * (t / HOP_S).fract()).sin();
                feet.y -= HOP_H * h * air;
                pose = if air > 0.25 { Pose::Jump } else { Pose::Stand };
                squash = if air > 0.25 { 1.06 } else { 0.86 };
            }
            Step::Sink { dy0 } => {
                feet.y = home.y + anim::lerp(dy0, h * HIDE_DEPTH, p * p);
                clip_in = Some(self.above(home.y));
                rotation = sway;
            }
            Step::WalkOut { from_x, to_x, run, .. } => {
                feet.x = anim::lerp(from_x, to_x, p);
                let phase = ((feet.x - from_x).abs() / (STRIDE_LOGICAL * self.scale)).fract();
                pose = if run { Pose::Run { phase } } else { Pose::Walk { phase } };
                self.flip_x = to_x < from_x;
                clip_in = Some(self.work);
            }
            Step::Done => {
                feet = self.feet;
                clip_in = Some(RectF::new(feet.x, feet.y, feet.x, feet.y));
            }
        }
        self.feet = feet;
        let mut d = ActorDirective::at(feet);
        d.pose = pose;
        d.expr = self.expr;
        d.rotation = rotation;
        d.squash = squash;
        d.flip_x = self.flip_x;
        d.held = self.held;
        d.props = props;
        d.clip_in = clip_in;
        d.bubble_anchor = bubble_anchor;
        d.request = FrameRequest { track: self.tracked_key(), ..FrameRequest::default() };
        d.events = std::mem::take(&mut self.events);
        d
    }

    fn tracked_key(&self) -> Option<WindowKey> {
        match self.script {
            Script::Roof { ride, .. } if self.step != Step::Done => Some(ride.key),
            _ => None,
        }
    }

    fn touched(&mut self, elapsed_ms: u64) {
        let open = matches!(self.step, Step::Rise | Step::Offer) || (self.step == Step::Miss && self.step_t <= FRAME_DT_MAX_S);
        if self.kind != ActivityKind::HighFiveOffer || !open || elapsed_ms > HIGH_FIVE_WINDOW_MS {
            return;
        }
        self.events.extend([
            EntranceEvent::Say { ctx: Ctx::HighFive, style: BubbleStyle::Speech },
            EntranceEvent::Emotion(EmotionEvent::HighFive),
            EntranceEvent::Burst(Particle::Sparkle),
        ]);
        self.go(Step::Bep { hug: elapsed_ms < HIGH_FIVE_HUG_MS });
        self.step_t = 0.0;
    }

    fn leave_now(&mut self) {
        match self.step {
            Step::Duck { from } => {
                self.script = Script::Plain;
                self.home = from;
                self.step = Step::Sink { dy0: 0.0 };
            }
            Step::Sink { .. } | Step::WalkOut { .. } | Step::Done => {}
            _ => {
                let exit = self.exit_step();
                self.go(exit);
                self.step_t = 0.0;
            }
        }
    }
}

impl Entrance for Activity {
    fn phase(&self) -> Phase {
        match self.step {
            Step::Duck { .. } | Step::Rise | Step::SlideIn => Phase::Enter,
            Step::Water
            | Step::Slide
            | Step::SlideLand
            | Step::RoofWalk
            | Step::RoofRest
            | Step::Chase
            | Step::Offer
            | Step::Yawn
            | Step::Drowsy
            | Step::Reps
            | Step::Rain
            | Step::Hops => Phase::Peek,
            Step::StretchTalk => Phase::Talk,
            Step::ChaseEnd { .. } | Step::Bep { .. } | Step::HugRun { .. } | Step::Hug | Step::Miss | Step::Pant | Step::StretchEnd => {
                Phase::React
            }
            Step::Sink { .. } | Step::WalkOut { .. } => Phase::Exit,
            Step::Done => Phase::Done,
        }
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        let dt = dt.max(0.0);
        self.cursor = ctx.cursor;
        if self.step != Step::Done {
            if let Some(ended) = self.track_roof(ctx.tracked, dt) {
                return ended;
            }
            self.life += dt;
            self.step_t += dt;
            while let Some(limit) = self.limit() {
                if self.step_t < limit {
                    break;
                }
                self.step_t -= limit;
                self.next();
            }
            self.motion(dt);
        }
        self.directive(ctx)
    }

    fn react(&mut self, reaction: Reaction) {
        match reaction {
            Reaction::Grabbed => self.step = Step::Done,
            Reaction::Leave => self.leave_now(),
            Reaction::HandTouched { elapsed_ms } => self.touched(elapsed_ms),
            Reaction::TalkDone | Reaction::Drank | Reaction::Later | Reaction::Ignored => {
                if self.step == Step::StretchTalk {
                    self.go(Step::StretchEnd);
                    self.step_t = 0.0;
                }
            }
            Reaction::Clicked(_) | Reaction::Tapped { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::BodyAnchors;
    use crate::entrance::GardenSpot;
    use crate::frame::MonitorInfo;
    use crate::time::{Date, LocalDateTime, TimeOfDay};
    use crate::tuning::AMBIENT_MAX_MS;

    const ACTOR: (f32, f32) = (100.0, 140.0);
    const DT: f32 = 1.0 / 30.0;
    const SCREEN: RectF = RectF::new(0.0, 0.0, 1920.0, 1080.0);

    fn monitor(taskbar: Edge) -> MonitorInfo {
        let work = match taskbar {
            Edge::Bottom => RectF::new(0.0, 0.0, 1920.0, 1040.0),
            Edge::Top => RectF::new(0.0, 40.0, 1920.0, 1080.0),
            Edge::Left => RectF::new(60.0, 0.0, 1920.0, 1080.0),
            Edge::Right => RectF::new(0.0, 0.0, 1860.0, 1080.0),
        };
        MonitorInfo::new(SCREEN, work, 96)
    }

    fn approx(_: Pose, feet: PointF) -> BodyAnchors {
        BodyAnchors::approx(feet, ACTOR)
    }

    fn ctx(m: &MonitorInfo) -> EntranceCtx<'_> {
        EntranceCtx {
            monitor: m,
            scale: 1.0,
            actor: ACTOR,
            cursor: PointF::new(900.0, 600.0),
            now: LocalDateTime::new(Date { year: 2026, month: 12, day: 14 }, TimeOfDay::hm(10, 0), 0),
            mono_ms: 0,
            level: 3,
            foreground: None,
            windows: &[],
            tracked: None,
            platform: None,
            garden: None,
            body: &approx,
        }
    }

    fn window(frame: RectF) -> WindowInfo {
        WindowInfo { key: WindowKey(7), frame, visible: true, minimized: false, maximized: false, cloaked: false, foreground: true, z: 0 }
    }

    const GARDEN: GardenSpot = GardenSpot { pot: RectF::new(1800.0, 980.0, 1860.0, 1040.0), stand: PointF::new(1740.0, 1040.0) };

    struct Frame {
        t: f32,
        phase: Phase,
        d: ActorDirective,
    }

    fn drive(e: &mut dyn Entrance, c: &EntranceCtx<'_>, dt: f32, limit_s: f32) -> Vec<Frame> {
        let mut out = Vec::new();
        let mut t = 0.0;
        while t < limit_s {
            t += dt;
            let d = e.update(c, dt);
            let phase = e.phase();
            out.push(Frame { t, phase, d });
            if phase == Phase::Done {
                break;
            }
        }
        out
    }

    fn events(frames: &[Frame]) -> Vec<EntranceEvent> {
        frames.iter().flat_map(|f| f.d.events.iter().cloned()).collect()
    }

    fn says(frames: &[Frame], line: Ctx) -> usize {
        events(frames).iter().filter(|e| matches!(e, EntranceEvent::Say { ctx, .. } if *ctx == line)).count()
    }

    fn end(frames: &[Frame]) -> (f32, Phase) {
        frames.last().map_or((0.0, Phase::Enter), |f| (f.t, f.phase))
    }

    #[test]
    fn ambient_moments_end_within_the_ambient_cap() {
        let m = monitor(Edge::Bottom);
        let roof = window(RectF::new(400.0, 500.0, 1400.0, 900.0));
        for dt in [DT, FRAME_DT_MAX_S] {
            for at in [None, Some(PointF::new(800.0, 1040.0))] {
                for seed in 0..6 {
                    for kind in ActivityKind::AMBIENT {
                        let mut c = ctx(&m);
                        c.platform = Some(&roof);
                        c.garden = Some(GARDEN);
                        let mut rng = fastrand::Rng::with_seed(seed);
                        let mut e = match at {
                            None => create(kind, &c, &mut rng),
                            Some(p) => create_at(kind, &c, &mut rng, p),
                        };
                        let frames = drive(e.as_mut(), &c, dt, 30.0);
                        let (t, phase) = end(&frames);
                        assert_eq!(phase, Phase::Done, "{kind:?} {at:?}");
                        assert!(max_duration_ms(kind) <= AMBIENT_MAX_MS, "{kind:?}");
                        assert!(t * 1000.0 <= max_duration_ms(kind) as f32, "{kind:?} took {t}");
                        assert!(frames.iter().all(|f| f.phase != Phase::Talk), "{kind:?} must not wait on a bubble");
                    }
                }
            }
        }
    }

    #[test]
    fn every_kind_finishes_within_its_safety_bound() {
        let all = [ActivityKind::AMBIENT.as_slice(), &[ActivityKind::Stretch, ActivityKind::Celebrate, ActivityKind::Leave]].concat();
        for taskbar in [Edge::Bottom, Edge::Left, Edge::Right, Edge::Top] {
            let m = monitor(taskbar);
            for kind in &all {
                let c = ctx(&m);
                let mut rng = fastrand::Rng::with_seed(3);
                let mut e = create(*kind, &c, &mut rng);
                let mut t = 0.0;
                while e.phase() != Phase::Done && t < 60.0 {
                    if e.phase() == Phase::Talk && t > 4.0 {
                        e.react(Reaction::TalkDone);
                    }
                    e.update(&c, DT);
                    t += DT;
                }
                assert_eq!(e.phase(), Phase::Done, "{kind:?}");
                assert!(t * 1000.0 <= max_duration_ms(*kind) as f32, "{kind:?} took {t}");
            }
        }
    }

    #[test]
    fn quick_high_five_hugs_the_cursor() {
        let m = monitor(Edge::Bottom);
        let c = ctx(&m);
        let mut e = create(ActivityKind::HighFiveOffer, &c, &mut fastrand::Rng::with_seed(1));
        let mut frames = drive(e.as_mut(), &c, DT, 0.5);
        assert!(frames.iter().all(|f| f.d.pose == Pose::HighFive), "hand is raised from the start");
        e.react(Reaction::HandTouched { elapsed_ms: 500 });
        frames.extend(drive(e.as_mut(), &c, DT, 10.0));
        assert_eq!(says(&frames, Ctx::HighFiveOffer), 1);
        assert_eq!(says(&frames, Ctx::HighFive), 1);
        assert_eq!(says(&frames, Ctx::HighFiveHug), 1);
        assert_eq!(says(&frames, Ctx::HighFiveMiss), 0);
        let ev = events(&frames);
        assert!(ev.contains(&EntranceEvent::Emotion(EmotionEvent::HighFive)));
        assert!(ev.contains(&EntranceEvent::Emotion(EmotionEvent::HighFiveHug)));
        let hug_x = frames.iter().find(|f| f.d.pose == Pose::Hug).map(|f| f.d.feet.x);
        let start_x = frames.first().map(|f| f.d.feet.x);
        assert!(matches!((hug_x, start_x), (Some(h), Some(s)) if (h - c.cursor.x).abs() < (s - c.cursor.x).abs()), "runs toward the cursor");
        assert_eq!(end(&frames).1, Phase::Done);
    }

    #[test]
    fn high_five_at_one_second_is_not_a_hug() {
        let m = monitor(Edge::Bottom);
        let c = ctx(&m);
        let mut e = create(ActivityKind::HighFiveOffer, &c, &mut fastrand::Rng::with_seed(1));
        let mut frames = drive(e.as_mut(), &c, DT, 1.0);
        e.react(Reaction::HandTouched { elapsed_ms: HIGH_FIVE_HUG_MS });
        frames.extend(drive(e.as_mut(), &c, DT, 10.0));
        assert_eq!(says(&frames, Ctx::HighFive), 1);
        assert_eq!(says(&frames, Ctx::HighFiveHug), 0);
        assert!(frames.iter().all(|f| f.d.pose != Pose::Hug));
        assert!(!events(&frames).contains(&EntranceEvent::Emotion(EmotionEvent::HighFiveHug)));
    }

    #[test]
    fn high_five_missed_after_the_window_and_late_touch_ignored() {
        let m = monitor(Edge::Bottom);
        let c = ctx(&m);
        let mut e = create_at(ActivityKind::HighFiveOffer, &c, &mut fastrand::Rng::with_seed(2), PointF::new(700.0, 1040.0));
        let frames = drive(e.as_mut(), &c, DT, 10.0);
        let miss_at = frames.iter().find(|f| f.d.events.iter().any(|ev| matches!(ev, EntranceEvent::Say { ctx: Ctx::HighFiveMiss, .. }))).map(|f| f.t);
        assert!(miss_at.is_some_and(|t| (HIGH_FIVE_WINDOW_S..HIGH_FIVE_WINDOW_S + 2.0 * DT).contains(&t)), "{miss_at:?}");
        assert!(frames.iter().filter(|f| f.t < HIGH_FIVE_WINDOW_S).all(|f| f.d.pose == Pose::HighFive && f.phase == Phase::Peek));
        assert_eq!(says(&frames, Ctx::HighFive), 0);

        let mut late = create(ActivityKind::HighFiveOffer, &c, &mut fastrand::Rng::with_seed(2));
        let mut frames = drive(late.as_mut(), &c, DT, 5.5);
        late.react(Reaction::HandTouched { elapsed_ms: 5_500 });
        frames.extend(drive(late.as_mut(), &c, DT, 10.0));
        assert_eq!(says(&frames, Ctx::HighFive), 0);
        assert_eq!(says(&frames, Ctx::HighFiveMiss), 1);
    }

    #[test]
    fn touch_in_the_same_frame_as_the_timeout_still_counts() {
        let m = monitor(Edge::Bottom);
        let c = ctx(&m);
        let mut e = create(ActivityKind::HighFiveOffer, &c, &mut fastrand::Rng::with_seed(4));
        let mut frames = drive(e.as_mut(), &c, DT, HIGH_FIVE_WINDOW_S + DT);
        assert_eq!(says(&frames, Ctx::HighFiveMiss), 1);
        e.react(Reaction::HandTouched { elapsed_ms: HIGH_FIVE_WINDOW_MS });
        frames.extend(drive(e.as_mut(), &c, DT, 10.0));
        assert_eq!(says(&frames, Ctx::HighFive), 1);
    }

    #[test]
    fn water_garden_waters_at_the_stand_else_yawns() {
        let m = monitor(Edge::Bottom);
        let mut c = ctx(&m);
        c.garden = Some(GARDEN);
        let mut e = create(ActivityKind::WaterGarden, &c, &mut fastrand::Rng::with_seed(1));
        let frames = drive(e.as_mut(), &c, DT, 10.0);
        let watering: Vec<&Frame> = frames.iter().filter(|f| matches!(f.d.pose, Pose::Water { .. })).collect();
        assert!(!watering.is_empty());
        assert!(watering.iter().all(|f| f.d.feet == GARDEN.stand && f.d.held == Some(HeldProp::WateringCan) && !f.d.flip_x));
        assert_eq!(says(&frames, Ctx::GardenWater), 1);
        let total = end(&frames).0 * 1000.0;
        assert!((total - GARDEN_WATER_SHOW_MS as f32).abs() <= 2.0 * DT * 1000.0, "{total}");
        assert!(frames.iter().filter(|f| f.phase == Phase::Enter).all(|f| f.d.clip_in == Some(RectF::new(0.0, 0.0, 1920.0, GARDEN.stand.y))));

        c.garden = None;
        let mut e = create(ActivityKind::WaterGarden, &c, &mut fastrand::Rng::with_seed(1));
        let frames = drive(e.as_mut(), &c, DT, 10.0);
        assert!(frames.iter().any(|f| f.d.expr == Some(Expression::Yawning)));
        assert!(frames.iter().all(|f| f.d.held.is_none()));
    }

    #[test]
    fn walk_roof_rides_the_window_and_falls_when_it_goes() {
        let m = monitor(Edge::Bottom);
        let mut w = window(RectF::new(400.0, 500.0, 1400.0, 900.0));
        let first = w;
        let mut c = ctx(&m);
        c.platform = Some(&first);
        let mut e = create(ActivityKind::WalkRoof, &c, &mut fastrand::Rng::with_seed(5));
        let d = e.update(&c, DT);
        assert_eq!(d.request.track, Some(w.key));
        assert_eq!(d.clip_in, Some(RectF::new(0.0, 0.0, 1920.0, 500.0)), "rises from behind the window top");
        for _ in 0..40 {
            w.frame = w.frame.translate(1.0, 2.0);
            let moved = w;
            let mut c2 = c;
            c2.tracked = Some(Some(&moved));
            let d = e.update(&c2, DT);
            assert!(d.feet.x >= moved.frame.left && d.feet.x <= moved.frame.right);
            if e.phase() == Phase::Peek {
                assert_eq!(d.feet.y, moved.frame.top, "stands on the moved top edge");
            }
        }
        let mut c3 = c;
        c3.tracked = Some(None);
        let d = e.update(&c3, DT);
        assert_eq!(e.phase(), Phase::Done);
        assert!(d.events.contains(&EntranceEvent::HandOffToPhysics { vel: PointF::default() }));
        assert!(d.events.contains(&EntranceEvent::Emotion(EmotionEvent::FellOffWindow)));
        assert!(d.events.contains(&EntranceEvent::Say { ctx: Ctx::RideFall, style: BubbleStyle::Speech }));
        assert!(d.clip_in.is_none(), "the falling actor stays visible");

        let c4 = ctx(&m);
        let mut fallback = create(ActivityKind::WalkRoof, &c4, &mut fastrand::Rng::with_seed(5));
        let frames = drive(fallback.as_mut(), &c4, DT, 10.0);
        assert!(frames.iter().any(|f| f.d.expr == Some(Expression::Yawning)));
        assert!(frames.iter().all(|f| f.d.request.track.is_none()));
    }

    #[test]
    fn walk_roof_walks_back_and_forth_sits_and_sometimes_lies_on_the_roof() {
        let m = monitor(Edge::Bottom);
        let half = 0.5 * ACTOR.0;
        let play = |frame: RectF, seed: u64| -> Vec<(Pose, f32, bool)> {
            let roof = window(frame);
            let mut c = ctx(&m);
            c.platform = Some(&roof);
            let mut e = create(ActivityKind::WalkRoof, &c, &mut fastrand::Rng::with_seed(seed));
            drive(e.as_mut(), &c, DT, 10.0).iter().filter(|f| f.d.feet.y == frame.top).map(|f| (f.d.pose, f.d.feet.x, f.d.flip_x)).collect()
        };
        let mut lay_down = false;
        for seed in 0..8 {
            let wide = RectF::new(400.0, 500.0, 1400.0, 900.0);
            let run = play(wide, seed);
            assert!(run.iter().all(|(_, x, _)| (wide.left + half..=wide.right - half).contains(x)), "seed {seed}: stays on the roof");
            let walking: Vec<_> = run.iter().filter(|(p, ..)| matches!(p, Pose::Walk { .. })).collect();
            assert!(walking.iter().any(|(.., flip)| *flip) != walking.iter().all(|(.., flip)| *flip), "seed {seed}: walks out and back");
            assert!(run.iter().any(|(p, ..)| matches!(p, Pose::Sit { .. })), "seed {seed}: sits swinging");
            lay_down |= run.iter().any(|(p, ..)| *p == Pose::LieDown);

            let narrow = RectF::new(800.0, 500.0, 1000.0, 900.0);
            let run = play(narrow, seed);
            assert!(run.iter().all(|(_, x, _)| (narrow.left + half..=narrow.right - half).contains(x)), "seed {seed}: stays on the narrow roof");
        }
        assert!(lay_down, "now and then she lies down");
    }

    #[test]
    fn walk_roof_flung_by_a_hard_drag() {
        let m = monitor(Edge::Bottom);
        let mut w = window(RectF::new(400.0, 500.0, 1400.0, 900.0));
        let first = w;
        let mut c = ctx(&m);
        c.platform = Some(&first);
        let mut e = create(ActivityKind::WalkRoof, &c, &mut fastrand::Rng::with_seed(5));
        let mut flung = None;
        for i in 0..30 {
            w.frame = w.frame.translate(if i > 20 { 400.0 } else { 0.0 }, 0.0);
            let moved = w;
            let mut c2 = c;
            c2.tracked = Some(Some(&moved));
            let d = e.update(&c2, DT);
            if e.phase() == Phase::Done {
                flung = d.events.iter().find_map(|ev| match ev {
                    EntranceEvent::HandOffToPhysics { vel } => Some(*vel),
                    _ => None,
                });
                assert!(d.events.contains(&EntranceEvent::Emotion(EmotionEvent::Flung)));
                break;
            }
        }
        assert!(matches!(flung, Some(v) if v.x > 0.0), "{flung:?}");
    }

    #[test]
    fn leave_follows_the_taskbar_side_from_the_floor() {
        for (taskbar, way) in [(Edge::Bottom, Edge::Bottom), (Edge::Left, Edge::Left), (Edge::Right, Edge::Right)] {
            let m = monitor(taskbar);
            let c = ctx(&m);
            let start = PointF::new(800.0, m.work.bottom);
            let mut e = create_at(ActivityKind::Leave, &c, &mut fastrand::Rng::with_seed(1), start);
            assert_eq!(e.phase(), Phase::Exit);
            let frames = drive(e.as_mut(), &c, DT, 10.0);
            assert_eq!(end(&frames).1, Phase::Done);
            let last = frames.iter().rev().find(|f| f.phase == Phase::Exit).map(|f| f.d.feet);
            match (way, last) {
                (Edge::Bottom, Some(p)) => assert!(p.y > start.y + ACTOR.1 && p.x == start.x, "{taskbar:?} sinks: {p:?}"),
                (Edge::Left, Some(p)) => assert!(p.x < m.work.left && p.y == start.y, "{taskbar:?} walks left: {p:?}"),
                (_, Some(p)) => assert!(p.x > m.work.right && p.y == start.y, "{taskbar:?} walks right: {p:?}"),
                (_, None) => panic!("no exit frames"),
            }
            assert!(frames.iter().filter(|f| f.phase == Phase::Exit).all(|f| f.d.clip_in.is_some()));
        }
    }

    #[test]
    fn leave_from_a_window_top_sinks_behind_it() {
        let m = monitor(Edge::Left);
        let c = ctx(&m);
        let on_roof = PointF::new(900.0, 500.0);
        let mut e = create_at(ActivityKind::Leave, &c, &mut fastrand::Rng::with_seed(1), on_roof);
        let frames = drive(e.as_mut(), &c, DT, 5.0);
        assert!(frames.iter().filter(|f| f.phase == Phase::Exit).all(|f| f.d.feet.x == on_roof.x && f.d.clip_in.map(|r| r.bottom) == Some(500.0)));
        assert_eq!(end(&frames).1, Phase::Done);
    }

    #[test]
    fn leave_without_a_position_ends_unseen() {
        let m = monitor(Edge::Bottom);
        let c = ctx(&m);
        let mut e = create(ActivityKind::Leave, &c, &mut fastrand::Rng::with_seed(1));
        let frames = drive(e.as_mut(), &c, DT, 5.0);
        assert_eq!(end(&frames).1, Phase::Done);
        assert!(frames.iter().all(|f| f.d.clip_in.is_some_and(|clip| clip.is_empty() || f.d.feet.y - ACTOR.1 >= clip.bottom)), "never drawn");
    }

    #[test]
    fn grab_ends_at_once_and_leave_exits_early() {
        let m = monitor(Edge::Bottom);
        let c = ctx(&m);
        let mut grabbed = create(ActivityKind::Exercise, &c, &mut fastrand::Rng::with_seed(1));
        drive(grabbed.as_mut(), &c, DT, 1.0);
        grabbed.react(Reaction::Grabbed);
        assert_eq!(grabbed.phase(), Phase::Done);

        let mut left = create(ActivityKind::WatchRain, &c, &mut fastrand::Rng::with_seed(1));
        drive(left.as_mut(), &c, DT, 1.5);
        assert_eq!(left.phase(), Phase::Peek);
        left.react(Reaction::Leave);
        assert_eq!(left.phase(), Phase::Exit);
        let frames = drive(left.as_mut(), &c, DT, 5.0);
        let (t, phase) = end(&frames);
        assert_eq!(phase, Phase::Done);
        assert!(t <= POP_S + 2.0 * DT, "{t}");
        assert!(frames.iter().all(|f| f.d.props.is_empty() || f.phase != Phase::Exit), "rain stops once leaving");
    }

    #[test]
    fn stretch_waits_in_talk_until_the_show_answers() {
        let m = monitor(Edge::Bottom);
        let c = ctx(&m);
        let mut e = create(ActivityKind::Stretch, &c, &mut fastrand::Rng::with_seed(1));
        let frames = drive(e.as_mut(), &c, DT, 30.0);
        assert_eq!(e.phase(), Phase::Talk, "no timeout inside Talk");
        let talking: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Talk).collect();
        assert!(talking.iter().all(|f| matches!(f.d.pose, Pose::Stretch { .. }) && f.d.bubble_anchor == Some(PointF::new(f.d.feet.x, f.d.feet.y - ACTOR.1))));
        assert!(talking.windows(2).all(|w| w[0].d.feet == w[1].d.feet), "still enough to read");
        e.react(Reaction::Ignored);
        assert_eq!(e.phase(), Phase::React);
        let frames = drive(e.as_mut(), &c, DT, 10.0);
        assert!(frames.iter().all(|f| f.d.bubble_anchor.is_none()));
        assert_eq!(end(&frames).1, Phase::Done);
    }

    #[test]
    fn chase_runs_after_the_cursor_and_catches_it() {
        let m = monitor(Edge::Bottom);
        let c = ctx(&m);
        let mut e = create(ActivityKind::ChaseCursor, &c, &mut fastrand::Rng::with_seed(9));
        let frames = drive(e.as_mut(), &c, DT, 10.0);
        let running: Vec<f32> = frames.iter().filter(|f| matches!(f.d.pose, Pose::Run { .. })).map(|f| (f.d.feet.x - c.cursor.x).abs()).collect();
        assert!(running.len() > 3);
        assert!(running.windows(2).all(|w| w[1] <= w[0]), "always closing in");
        assert!(events(&frames).contains(&EntranceEvent::Burst(Particle::Heart)), "caught it");
        assert!(frames.iter().all(|f| f.d.feet.y >= m.work.bottom - HOP_H * ACTOR.1 - 0.5));
    }

    #[test]
    fn slide_edge_comes_down_the_side_to_the_floor() {
        let m = monitor(Edge::Bottom);
        let c = ctx(&m);
        for seed in 0..4 {
            let mut e = create(ActivityKind::SlideEdge, &c, &mut fastrand::Rng::with_seed(seed));
            let frames = drive(e.as_mut(), &c, DT, 10.0);
            let slide: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Peek && matches!(f.d.pose, Pose::Sit { .. })).collect();
            assert!(slide.windows(2).all(|w| w[1].d.feet.y >= w[0].d.feet.y), "only goes down");
            let x = slide.first().map(|f| f.d.feet.x).unwrap_or_default();
            assert!(x == m.work.left + 0.5 * ACTOR.0 || x == m.work.right - 0.5 * ACTOR.0, "hugs a side edge: {x}");
            assert!(frames.iter().any(|f| f.phase == Phase::Peek && f.d.feet == PointF::new(x, m.work.bottom)), "lands on the floor");
            let through_edge = |f: &&Frame| matches!(f.phase, Phase::Enter | Phase::Exit);
            assert!(frames.iter().filter(through_edge).all(|f| f.d.clip_in == Some(m.work)), "enters and leaves through the edge");
        }
    }

    #[test]
    fn ambient_murmur_is_at_most_one_line() {
        let m = monitor(Edge::Bottom);
        let c = ctx(&m);
        let mut heard = 0;
        for seed in 0..20 {
            for kind in [ActivityKind::WatchRain, ActivityKind::Yawn, ActivityKind::Exercise, ActivityKind::ChaseCursor] {
                let mut e = create(kind, &c, &mut fastrand::Rng::with_seed(seed));
                let n = says(&drive(e.as_mut(), &c, DT, 10.0), Ctx::Ambient);
                assert!(n <= 1, "{kind:?}");
                heard += n;
            }
        }
        assert!(heard > 0);
    }
}
