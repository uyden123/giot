//! Trốn tìm: Giọt hides behind a window edge (drawn only outside the window frame via `clip_out`) or at a screen edge
//! (`clip_in`), showing just one eye that blinks or one hand that beckons. Found by a click within
//! `HIDE_SEEK_TIMEOUT_MS` -> giggles out (ctx `hide_found`); otherwise pops out itself (ctx `hide_timeout`).
//! The peek point is `ctx.body` (`eyes` / `hand` of the hiding pose); the result leaves as
//! `EntranceEvent::Outcome`, the show records it with `Memory::record_hide`.

use crate::anim;
use crate::bubble::BubbleStyle;
use crate::character::expression::Expression;
use crate::character::{BodyAnchors, Pose};
use crate::dialogue::Ctx;
use crate::emotion::EmotionEvent;
use crate::entrance::{ActorDirective, Entrance, EntranceCtx, EntranceEvent, Phase, Reaction};
use crate::frame::{Edge, FrameRequest, WindowInfo, WindowKey};
use crate::geom::{PointF, RectF};
use crate::platform::{self, Ride, RideOutcome};
use crate::tuning::HIDE_SEEK_TIMEOUT_MS;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HideSpot {
    BehindWindow { key: WindowKey, side: Edge },
    /// `along` = 0..1 position on that screen edge.
    ScreenEdge { edge: Edge, along: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Peek {
    Eye,
    Hand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HideOutcome {
    Found { elapsed_ms: u64 },
    Timeout,
}

/// Window height (left/right sides) Giọt needs to hide its whole body, in actor heights.
const SPAN_MIN: f32 = 1.1;
/// Window width Giọt needs to hide behind, in actor widths.
const WIDTH_MIN: f32 = 1.2;
/// Room on the open side of a window edge to jump out into, in actor widths.
const ROOM_MIN: f32 = 1.3;
/// Feet sit this far (actor heights) above a window's bottom so nothing pokes out below it.
const FEET_INSET: f32 = 0.05;
/// Eye height above the feet in actor heights (upright chibi), for the cover probe.
const EYE_HEIGHT: f32 = 0.55;
/// Screen-edge spots keep away from the corners.
const EDGE_ALONG_MIN: f32 = 0.15;
/// How far the peek anchor sticks out past the edge: eye midpoint sideways (head widths), eyes over a top or bottom edge and the hand (actor heights).
const EYE_REACH_SIDE: f32 = 0.04;
const EYE_REACH_UP: f32 = 0.1;
const HAND_REACH: f32 = 0.12;
const TUCK_MARGIN: f32 = 0.05;
const SNEAK_S: f32 = 1.0;
const REVEAL_S: f32 = 0.8;
/// Arc height of the jump out, in actor heights.
const REVEAL_ARC: f32 = 0.45;
const GLOAT_S: f32 = 3.0;
const SINK_S: f32 = 0.6;
const RETREAT_S: f32 = 0.5;
const SINK_DEPTH: f32 = 1.3;
/// Landing distance from the edge after jumping out, in actor widths.
const LAND_GAP: f32 = 0.65;
/// The eye leans a little further out now and then (actor size fraction).
const LEAN: f32 = 0.08;
const LEAN_PERIOD_S: f32 = 3.2;
const LEAN_S: f32 = 0.8;
const LEAN_LEAD_S: f32 = 1.6;
const BECKON_PERIOD_S: f32 = 3.0;
const BECKON_S: f32 = 1.2;

/// Pure: a valid window side with room inside the work area, else a random screen edge.
pub fn choose_spot(windows: &[WindowInfo], work: RectF, actor: (f32, f32), rng: &mut fastrand::Rng) -> HideSpot {
    let sides = [Edge::Left, Edge::Right, Edge::Top];
    let candidates: Vec<(WindowKey, Edge)> = windows
        .iter()
        .flat_map(|w| sides.into_iter().filter(move |&s| side_has_room(w, s, windows, work, actor)).map(move |s| (w.key, s)))
        .collect();
    if !candidates.is_empty() {
        if let Some(&(key, side)) = candidates.get(rng.usize(..candidates.len())) {
            return HideSpot::BehindWindow { key, side };
        }
    }
    let edges = [Edge::Left, Edge::Right, Edge::Bottom];
    let edge = edges.get(rng.usize(..edges.len())).copied().unwrap_or(Edge::Bottom);
    HideSpot::ScreenEdge { edge, along: EDGE_ALONG_MIN + (1.0 - 2.0 * EDGE_ALONG_MIN) * rng.f32() }
}

fn usable(w: &WindowInfo) -> bool {
    w.visible && !w.minimized && !w.maximized && !w.cloaked && !w.frame.is_empty()
}

fn side_feet_y(frame: RectF, work: RectF, h: f32) -> f32 {
    frame.bottom.min(work.bottom) - FEET_INSET * h
}

/// Giọt fits behind `w` at `side`, a higher window does not cover the edge, and the open side has room in the work area; a top edge must also be a valid platform (Giọt jumps out onto it).
fn side_has_room(w: &WindowInfo, side: Edge, all: &[WindowInfo], work: RectF, actor: (f32, f32)) -> bool {
    let (aw, ah) = actor;
    let f = w.frame;
    if !usable(w) {
        return false;
    }
    match side {
        Edge::Left | Edge::Right => {
            let span = f.bottom.min(work.bottom) - f.top.max(work.top);
            if span < SPAN_MIN * ah || f.width() < WIDTH_MIN * aw {
                return false;
            }
            let (edge_x, out) = if side == Edge::Left { (f.left, -1.0) } else { (f.right, 1.0) };
            let far = edge_x + out * ROOM_MIN * aw;
            let inside = |x: f32| x >= work.left && x <= work.right;
            if !inside(edge_x) || !inside(far) {
                return false;
            }
            let eye_y = side_feet_y(f, work, ah) - EYE_HEIGHT * ah;
            let probes = [PointF::new(edge_x + out * 0.25 * aw, eye_y), PointF::new(edge_x - out * 0.25 * aw, eye_y)];
            !all.iter().any(|o| {
                o.key != w.key && o.z < w.z && o.visible && !o.minimized && !o.cloaked && probes.iter().any(|p| o.frame.contains(*p))
            })
        }
        Edge::Top => f.height() >= ah && platform::is_valid_platform(w, all, work, actor),
        Edge::Bottom => false,
    }
}

fn clamp_between(x: f32, lo: f32, hi: f32) -> f32 {
    if lo <= hi {
        x.max(lo).min(hi)
    } else {
        (lo + hi) * 0.5
    }
}

fn dot(a: PointF, b: PointF) -> f32 {
    a.x * b.x + a.y * b.y
}

/// Anchors of the art drawn with `flip_x` (the `ctx.body` closure knows no flip).
fn mirrored(a: BodyAnchors, feet: PointF, flip_x: bool) -> BodyAnchors {
    if !flip_x {
        return a;
    }
    let m = |p: PointF| PointF::new(2.0 * feet.x - p.x, p.y);
    BodyAnchors { head_top: m(a.head_top), eyes: m(a.eyes), hand: m(a.hand), cup: m(a.cup), neck: m(a.neck), ..a }
}

fn fallback_cover(side: Edge) -> Cover {
    let edge = match side {
        Edge::Left | Edge::Right => side,
        Edge::Top | Edge::Bottom => Edge::Bottom,
    };
    Cover::Screen { edge, along: 0.5 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cover {
    /// `info` = the window's latest re-read.
    Window { info: WindowInfo, side: Edge },
    Screen { edge: Edge, along: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct HideEdge {
    at: PointF,
    outward: PointF,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Sneak,
    /// Sneaking in again at the fallback screen edge after the window went.
    Relocate,
    Hide,
    Reveal { from: PointF, to: PointF },
    Gloat { at: PointF },
    Sink { at: PointF },
    /// Leave while hiding: back out of sight, no outcome.
    Retreat { from: PointF },
    Done,
}

/// Losing the window mid-game (closed, minimized, maximized, cloaked) moves the game to the screen edge on that side with the clock still running.
/// After jumping out over a window top Giọt stands on that window and falls off with `HandOffToPhysics` when it goes or is dragged too hard.
pub struct HideSeek {
    cover: Cover,
    peek: Peek,
    pose: Pose,
    flip_x: bool,
    /// Peek anchor (eyes or hand) relative to the feet, as drawn.
    anchor_off: PointF,
    reach: f32,
    /// Inward shift from the peek position at which nothing shows.
    tuck: f32,
    /// Position along a window's top edge, 0..1.
    top_along: f32,
    work: RectF,
    actor: (f32, f32),
    step: Step,
    step_t: f32,
    life: f32,
    feet: PointF,
    ride: Option<Ride>,
    sway: f32,
    outcome: Option<HideOutcome>,
    announced: bool,
    events: Vec<EntranceEvent>,
}

impl HideSeek {
    /// A `BehindWindow` spot whose window is missing from `ctx` (windows, foreground, platform, tracked) or unusable becomes the screen edge on that side.
    /// A hand can only show alone from a side edge: over a top or bottom edge Giọt peeks with an eye.
    pub fn new(spot: HideSpot, peek: Peek, ctx: &EntranceCtx<'_>) -> HideSeek {
        let cover = match spot {
            HideSpot::BehindWindow { key, side } => {
                let found = ctx
                    .windows
                    .iter()
                    .find(|w| w.key == key)
                    .or(ctx.foreground.filter(|w| w.key == key))
                    .or(ctx.platform.filter(|w| w.key == key))
                    .or(ctx.tracked.flatten().filter(|w| w.key == key));
                match found {
                    Some(w) if usable(w) => Cover::Window { info: *w, side },
                    _ => fallback_cover(side),
                }
            }
            HideSpot::ScreenEdge { edge, along } => Cover::Screen { edge, along: if along.is_finite() { along.clamp(0.0, 1.0) } else { 0.5 } },
        };
        let top_along = match cover {
            Cover::Window { info, .. } if ctx.cursor.x > info.frame.center().x => 0.25,
            _ => 0.75,
        };
        let mut hs = HideSeek {
            cover,
            peek,
            pose: Pose::Stand,
            flip_x: false,
            anchor_off: PointF::default(),
            reach: 0.0,
            tuck: 0.0,
            top_along,
            work: ctx.monitor.work,
            actor: ctx.actor,
            step: Step::Sneak,
            step_t: 0.0,
            life: 0.0,
            feet: PointF::default(),
            ride: None,
            sway: 0.0,
            outcome: None,
            announced: false,
            events: Vec::new(),
        };
        hs.rig(peek, ctx.body);
        hs
    }

    /// Set when a click or the timeout settles the game and emitted once as `EntranceEvent::Outcome` by the next update; a grab before that update ends the game without a result.
    pub fn outcome(&self) -> Option<HideOutcome> {
        self.outcome
    }

    /// Fits the peek to the current cover and puts Giọt out of sight behind it.
    fn rig(&mut self, requested: Peek, body: &dyn Fn(Pose, PointF) -> BodyAnchors) {
        let (w, h) = self.actor;
        let edge = self.hide_edge();
        let sideways = edge.outward.x != 0.0;
        self.peek = if sideways { requested } else { Peek::Eye };
        self.pose = match self.peek {
            _ if edge.outward.y > 0.0 => Pose::Hang,
            Peek::Hand => Pose::Wave { phase: 0.0 },
            Peek::Eye => Pose::Stand,
        };
        self.flip_x = match self.peek {
            Peek::Eye => edge.outward.x > 0.0,
            Peek::Hand => edge.outward.x < 0.0,
        };
        let at_edge = mirrored(body(self.pose, edge.at), edge.at, self.flip_x);
        let anchor = if self.peek == Peek::Hand { at_edge.hand } else { at_edge.eyes };
        self.anchor_off = PointF::new(anchor.x - edge.at.x, anchor.y - edge.at.y);
        self.reach = match self.peek {
            Peek::Eye if sideways => EYE_REACH_SIDE * at_edge.head_w,
            Peek::Eye => EYE_REACH_UP * h,
            Peek::Hand => HAND_REACH * h,
        };
        let feet = self.peek_feet(edge);
        let a = mirrored(body(self.pose, feet), feet, self.flip_x);
        let (top, bottom) = if a.head_top.y > feet.y { (feet.y, feet.y + h) } else { (feet.y - h, feet.y) };
        let line = dot(edge.at, edge.outward);
        let protrusion = [
            PointF::new(feet.x - 0.5 * w, top),
            PointF::new(feet.x + 0.5 * w, top),
            PointF::new(feet.x - 0.5 * w, bottom),
            PointF::new(feet.x + 0.5 * w, bottom),
            a.head_top,
            a.eyes,
            a.hand,
            a.cup,
        ]
        .into_iter()
        .map(|p| dot(p, edge.outward) - line)
        .fold(0.0, f32::max);
        self.tuck = protrusion + TUCK_MARGIN * if sideways { w } else { h };
        self.feet = self.hidden_feet(edge);
    }

    fn hide_edge(&self) -> HideEdge {
        let (w, h) = self.actor;
        let work = self.work;
        let x_along = |left: f32, right: f32, along: f32| clamp_between(anim::lerp(left, right, along), left + 0.5 * w, right - 0.5 * w);
        let edge = |at: PointF, x: f32, y: f32| HideEdge { at, outward: PointF::new(x, y) };
        match self.cover {
            Cover::Window { info, side } => {
                let f = info.frame;
                let feet_y = side_feet_y(f, work, h);
                let (left, right) = (f.left.max(work.left), f.right.min(work.right));
                match side {
                    Edge::Left => edge(PointF::new(f.left, feet_y), -1.0, 0.0),
                    Edge::Right => edge(PointF::new(f.right, feet_y), 1.0, 0.0),
                    Edge::Top => edge(PointF::new(x_along(left, right, self.top_along), f.top), 0.0, -1.0),
                    Edge::Bottom => edge(PointF::new(x_along(left, right, self.top_along), f.bottom), 0.0, 1.0),
                }
            }
            Cover::Screen { edge: screen_edge, along } => {
                let y = anim::lerp(work.top + SPAN_MIN * h, work.bottom, along).min(work.bottom);
                match screen_edge {
                    Edge::Left => edge(PointF::new(work.left, y), 1.0, 0.0),
                    Edge::Right => edge(PointF::new(work.right, y), -1.0, 0.0),
                    Edge::Bottom => edge(PointF::new(x_along(work.left, work.right, along), work.bottom), 0.0, -1.0),
                    Edge::Top => edge(PointF::new(x_along(work.left, work.right, along), work.top), 0.0, 1.0),
                }
            }
        }
    }

    fn peek_feet(&self, edge: HideEdge) -> PointF {
        if edge.outward.x != 0.0 {
            PointF::new(edge.at.x + edge.outward.x * self.reach - self.anchor_off.x, edge.at.y)
        } else {
            PointF::new(edge.at.x, edge.at.y + edge.outward.y * self.reach - self.anchor_off.y)
        }
    }

    fn hidden_feet(&self, edge: HideEdge) -> PointF {
        let p = self.peek_feet(edge);
        PointF::new(p.x - edge.outward.x * self.tuck, p.y - edge.outward.y * self.tuck)
    }

    fn hide_feet(&self, edge: HideEdge) -> PointF {
        let p = self.peek_feet(edge);
        if self.peek == Peek::Hand {
            return p;
        }
        let size = if edge.outward.x != 0.0 { self.actor.0 } else { self.actor.1 };
        let u = (self.step_t + LEAN_LEAD_S) % LEAN_PERIOD_S;
        let lean = if u < LEAN_S { LEAN * size * (PI * u / LEAN_S).sin() } else { 0.0 };
        PointF::new(p.x + edge.outward.x * lean, p.y + edge.outward.y * lean)
    }

    fn hide_pose(&self) -> Pose {
        match self.pose {
            Pose::Wave { .. } => {
                let u = self.step_t % BECKON_PERIOD_S;
                Pose::Wave { phase: if u < BECKON_S { (2.0 * u / BECKON_S).fract() } else { 0.0 } }
            }
            pose => pose,
        }
    }

    fn landing(&self, from: PointF) -> PointF {
        let (w, h) = self.actor;
        let work = self.work;
        let floor = work.bottom;
        let x = |x: f32| clamp_between(x, work.left + 0.5 * w, work.right - 0.5 * w);
        match self.cover {
            Cover::Window { info, side: Edge::Left } => PointF::new(x(info.frame.left - LAND_GAP * w), floor),
            Cover::Window { info, side: Edge::Right } => PointF::new(x(info.frame.right + LAND_GAP * w), floor),
            Cover::Window { info, side: Edge::Top } => PointF::new(x(from.x), clamp_between(info.frame.top, work.top + h, floor)),
            Cover::Screen { edge: Edge::Left, .. } => PointF::new(x(work.left + LAND_GAP * w), floor),
            Cover::Screen { edge: Edge::Right, .. } => PointF::new(x(work.right - LAND_GAP * w), floor),
            _ => PointF::new(x(from.x), floor),
        }
    }

    fn hiding(&self) -> bool {
        matches!(self.step, Step::Sneak | Step::Relocate | Step::Hide)
    }

    fn drawn_behind_cover(&self) -> bool {
        self.hiding() || matches!(self.step, Step::Reveal { .. } | Step::Retreat { .. })
    }

    fn tracks_cover(&self) -> bool {
        matches!(self.cover, Cover::Window { .. }) && self.step != Step::Done && (self.drawn_behind_cover() || self.ride.is_some())
    }

    fn elapsed_ms(&self) -> u64 {
        (self.life * 1000.0) as u64
    }

    /// `Some` = Giọt fell off the window top it stood on, which ends the entrance this frame.
    fn follow_cover(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> Option<ActorDirective> {
        let (Some(seen), Cover::Window { info, side }) = (ctx.tracked, self.cover) else { return None };
        if !self.tracks_cover() {
            return None;
        }
        let Some(w) = seen.filter(|w| usable(w)) else { return self.lose_cover(side, ctx) };
        self.cover = Cover::Window { info: *w, side };
        let outcome = self.ride.as_mut()?.track(Some(w), dt, ctx.scale);
        self.move_with_window(w.frame.left - info.frame.left, w.frame.top - info.frame.top);
        match outcome {
            RideOutcome::Steady { sway, .. } => self.sway = sway,
            RideOutcome::Flung { vel, .. } if !matches!(self.step, Step::Sink { .. }) => {
                return Some(self.fall(ctx, vel, EmotionEvent::Flung, Ctx::RideFling));
            }
            _ => {}
        }
        None
    }

    fn move_with_window(&mut self, dx: f32, dy: f32) {
        let by = |p: PointF| PointF::new(p.x + dx, p.y + dy);
        self.feet = by(self.feet);
        self.step = match self.step {
            Step::Reveal { from, to } => Step::Reveal { from: by(from), to: by(to) },
            Step::Gloat { at } => Step::Gloat { at: by(at) },
            Step::Sink { at } => Step::Sink { at: by(at) },
            step => step,
        };
    }

    fn lose_cover(&mut self, side: Edge, ctx: &EntranceCtx<'_>) -> Option<ActorDirective> {
        self.cover = fallback_cover(side);
        self.sway = 0.0;
        let stood_on_it = self.ride.take().is_some();
        match self.step {
            Step::Reveal { .. } | Step::Gloat { .. } if stood_on_it => {
                return Some(self.fall(ctx, PointF::default(), EmotionEvent::FellOffWindow, Ctx::RideFall));
            }
            Step::Sneak | Step::Relocate | Step::Hide => {
                self.rig(self.peek, ctx.body);
                self.step = Step::Relocate;
                self.step_t = 0.0;
            }
            Step::Retreat { .. } => {
                self.step = Step::Sink { at: self.feet };
                self.step_t = 0.0;
            }
            _ => {}
        }
        None
    }

    fn fall(&mut self, ctx: &EntranceCtx<'_>, vel: PointF, emotion: EmotionEvent, line: Ctx) -> ActorDirective {
        self.step = Step::Done;
        self.ride = None;
        self.events.extend([
            EntranceEvent::Emotion(emotion),
            EntranceEvent::Say { ctx: line, style: BubbleStyle::Speech },
            EntranceEvent::HandOffToPhysics { vel },
        ]);
        let mut d = ActorDirective::at(self.feet);
        d.pose = Pose::Fall;
        d.expr = Some(if emotion == EmotionEvent::Flung { Expression::Panicked } else { Expression::Startled });
        d.flip_x = ctx.cursor.x < self.feet.x;
        d.events = std::mem::take(&mut self.events);
        d
    }

    fn announce(&mut self, outcome: HideOutcome) {
        self.announced = true;
        let emotion = match outcome {
            HideOutcome::Found { .. } => EmotionEvent::HideFound,
            HideOutcome::Timeout => EmotionEvent::HideTimeout,
        };
        self.events.extend([EntranceEvent::Outcome(outcome), EntranceEvent::Emotion(emotion)]);
        let from = self.feet;
        let to = self.landing(from);
        if let Cover::Window { info, side: Edge::Top } = self.cover {
            self.ride = Some(Ride::start(&info, to.x));
        }
        self.step = Step::Reveal { from, to };
        self.step_t = 0.0;
    }

    fn limit(&self) -> Option<f32> {
        match self.step {
            Step::Sneak | Step::Relocate => Some(SNEAK_S),
            Step::Reveal { .. } => Some(REVEAL_S),
            Step::Gloat { .. } => Some(GLOAT_S),
            Step::Sink { .. } => Some(SINK_S),
            Step::Retreat { .. } => Some(RETREAT_S),
            Step::Hide | Step::Done => None,
        }
    }

    fn next(&mut self) {
        self.step = match self.step {
            Step::Sneak | Step::Relocate => Step::Hide,
            Step::Reveal { to, .. } => {
                let line = if self.outcome == Some(HideOutcome::Timeout) { Ctx::HideTimeout } else { Ctx::HideFound };
                self.events.push(EntranceEvent::Say { ctx: line, style: BubbleStyle::Speech });
                Step::Gloat { at: to }
            }
            Step::Gloat { at } => Step::Sink { at },
            Step::Hide | Step::Sink { .. } | Step::Retreat { .. } | Step::Done => Step::Done,
        };
    }

    fn found(&mut self) {
        if self.hiding() {
            let elapsed_ms = self.elapsed_ms();
            self.outcome.get_or_insert(HideOutcome::Found { elapsed_ms });
        }
    }

    fn directive(&mut self, ctx: &EntranceCtx<'_>) -> ActorDirective {
        let h = self.actor.1;
        let edge = self.hide_edge();
        let t = self.step_t;
        let p = self.limit().map_or(0.0, |l| anim::progress(t, l));
        let window = match self.cover {
            Cover::Window { info, .. } => Some(info),
            Cover::Screen { .. } => None,
        };
        let gloat = match self.outcome {
            Some(HideOutcome::Timeout) => Expression::Smug,
            Some(HideOutcome::Found { .. }) => Expression::Laughing,
            None => Expression::Happy,
        };
        let mut d = ActorDirective::at(self.feet);
        d.flip_x = self.flip_x;
        d.clip_in = Some(self.work);
        d.clip_out = window.filter(|_| self.drawn_behind_cover()).map(|w| w.frame);
        d.expr = Some(Expression::Happy);
        match self.step {
            Step::Sneak | Step::Relocate => {
                d.feet = anim::lerp_point(self.hidden_feet(edge), self.peek_feet(edge), anim::ease_out_cubic(p));
                d.pose = self.pose;
            }
            Step::Hide => {
                d.feet = self.hide_feet(edge);
                d.pose = self.hide_pose();
            }
            Step::Reveal { from, to } => {
                let y = anim::lerp(from.y, to.y, p) - REVEAL_ARC * h * 4.0 * p * (1.0 - p);
                d.feet = PointF::new(anim::lerp(from.x, to.x, anim::ease_in_out(p)), y);
                d.pose = if p < 0.85 { Pose::Jump } else { Pose::Stand };
                d.expr = Some(gloat);
                d.flip_x = to.x < from.x;
            }
            Step::Gloat { at } => {
                d.feet = at;
                d.pose = if gloat == Expression::Laughing { Pose::Clap { phase: (t * 2.5).fract() } } else { Pose::Stand };
                d.squash = 1.0 + 0.04 * (t * TAU * 3.0).sin();
                d.rotation = self.sway;
                d.expr = Some(gloat);
                d.flip_x = ctx.cursor.x < at.x;
            }
            Step::Sink { at } => {
                d.feet = PointF::new(at.x, at.y + SINK_DEPTH * h * p * p);
                d.clip_in = Some(RectF::new(self.work.left, self.work.top, self.work.right, at.y));
                d.rotation = self.sway;
                d.expr = Some(gloat);
                d.flip_x = ctx.cursor.x < at.x;
            }
            Step::Retreat { from } => {
                d.feet = anim::lerp_point(from, self.hidden_feet(edge), anim::ease_in_out(p));
                d.pose = self.pose;
            }
            Step::Done => d.clip_in = Some(RectF::new(self.feet.x, self.feet.y, self.feet.x, self.feet.y)),
        }
        d.request = FrameRequest { track: window.filter(|_| self.tracks_cover()).map(|w| w.key), ..FrameRequest::default() };
        self.feet = d.feet;
        d.events = std::mem::take(&mut self.events);
        d
    }
}

impl Entrance for HideSeek {
    fn phase(&self) -> Phase {
        match self.step {
            Step::Sneak => Phase::Enter,
            Step::Relocate | Step::Hide => Phase::Peek,
            Step::Reveal { .. } | Step::Gloat { .. } => Phase::React,
            Step::Sink { .. } | Step::Retreat { .. } => Phase::Exit,
            Step::Done => Phase::Done,
        }
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        if self.step != Step::Done {
            let dt = dt.max(0.0);
            self.life += dt;
            self.step_t += dt;
            if let Some(fell) = self.follow_cover(ctx, dt) {
                return fell;
            }
            if self.hiding() {
                if self.outcome.is_none() && self.elapsed_ms() >= HIDE_SEEK_TIMEOUT_MS {
                    self.outcome = Some(HideOutcome::Timeout);
                }
                if let Some(outcome) = self.outcome.filter(|_| !self.announced) {
                    self.announce(outcome);
                }
            }
            while let Some(limit) = self.limit() {
                if self.step_t < limit {
                    break;
                }
                self.step_t -= limit;
                self.next();
            }
        }
        self.directive(ctx)
    }

    fn react(&mut self, reaction: Reaction) {
        match reaction {
            Reaction::Clicked(_) => self.found(),
            Reaction::Grabbed => {
                if !self.announced {
                    self.outcome = None;
                }
                self.step = Step::Done;
            }
            Reaction::Leave => match self.step {
                Step::Sneak | Step::Relocate | Step::Hide => {
                    self.step = Step::Retreat { from: self.feet };
                    self.step_t = 0.0;
                }
                Step::Reveal { to: at, .. } | Step::Gloat { at } => {
                    self.step = Step::Sink { at };
                    self.step_t = 0.0;
                }
                Step::Sink { .. } | Step::Retreat { .. } | Step::Done => {}
            },
            Reaction::HandTouched { .. } | Reaction::Tapped { .. } | Reaction::TalkDone | Reaction::Drank | Reaction::Later | Reaction::Ignored => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::Region;
    use crate::frame::MonitorInfo;
    use crate::time::{Date, LocalDateTime, TimeOfDay};

    const WORK: RectF = RectF::new(0.0, 0.0, 1920.0, 1040.0);
    const ACTOR: (f32, f32) = (100.0, 140.0);
    const DT: f32 = 1.0 / 30.0;

    fn monitor() -> MonitorInfo {
        MonitorInfo::new(RectF::new(0.0, 0.0, 1920.0, 1080.0), WORK, 96)
    }

    fn approx(_: Pose, feet: PointF) -> BodyAnchors {
        BodyAnchors::approx(feet, ACTOR)
    }

    fn ctx<'a>(m: &'a MonitorInfo, windows: &'a [WindowInfo]) -> EntranceCtx<'a> {
        EntranceCtx {
            monitor: m,
            scale: 1.0,
            actor: ACTOR,
            cursor: PointF::new(300.0, 300.0),
            now: LocalDateTime::new(Date { year: 2026, month: 12, day: 14 }, TimeOfDay::hm(10, 0), 0),
            mono_ms: 0,
            level: 3,
            foreground: None,
            windows,
            tracked: None,
            platform: None,
            garden: None,
            body: &approx,
        }
    }

    fn win(key: isize, frame: RectF, z: u16) -> WindowInfo {
        WindowInfo { key: WindowKey(key), frame, visible: true, minimized: false, maximized: false, cloaked: false, foreground: false, z }
    }

    fn inside(r: RectF, p: PointF) -> bool {
        p.x >= r.left && p.x <= r.right && p.y >= r.top && p.y <= r.bottom
    }

    fn peek_point(d: &ActorDirective) -> PointF {
        let a = mirrored(BodyAnchors::approx(d.feet, ACTOR), d.feet, d.flip_x);
        if matches!(d.pose, Pose::Wave { .. }) {
            a.hand
        } else {
            a.eyes
        }
    }

    struct Frame {
        t: f32,
        phase: Phase,
        d: ActorDirective,
    }

    fn drive(e: &mut HideSeek, c: &EntranceCtx<'_>, limit_s: f32) -> Vec<Frame> {
        let mut out = Vec::new();
        let mut t = 0.0;
        while t < limit_s {
            t += DT;
            let d = e.update(c, DT);
            let phase = e.phase();
            out.push(Frame { t, phase, d });
            if phase == Phase::Done {
                break;
            }
        }
        out
    }

    fn update_seeing<'a>(e: &mut HideSeek, c: &EntranceCtx<'a>, seen: Option<&'a WindowInfo>) -> ActorDirective {
        let mut c2 = *c;
        c2.tracked = Some(seen);
        e.update(&c2, DT)
    }

    fn events(frames: &[Frame]) -> Vec<EntranceEvent> {
        frames.iter().flat_map(|f| f.d.events.iter().cloned()).collect()
    }

    fn outcomes(frames: &[Frame]) -> Vec<HideOutcome> {
        events(frames)
            .into_iter()
            .filter_map(|e| match e {
                EntranceEvent::Outcome(o) => Some(o),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn hides_behind_a_window_side_with_room() {
        let windows = [win(1, RectF::new(600.0, 300.0, 1300.0, 800.0), 0)];
        let mut sides = Vec::new();
        for seed in 0..80 {
            match choose_spot(&windows, WORK, ACTOR, &mut fastrand::Rng::with_seed(seed)) {
                HideSpot::BehindWindow { key, side } => {
                    assert_eq!(key, WindowKey(1));
                    sides.push(side);
                }
                other => panic!("{other:?}"),
            }
        }
        for side in [Edge::Left, Edge::Right, Edge::Top] {
            assert!(sides.contains(&side), "{side:?} never chosen");
        }
    }

    #[test]
    fn unusable_windows_fall_back_to_a_screen_edge() {
        let mid = RectF::new(600.0, 300.0, 1300.0, 800.0);
        let mut maxed = win(1, mid, 0);
        maxed.maximized = true;
        let mut mini = win(2, mid, 1);
        mini.minimized = true;
        let mut cloaked = win(3, mid, 2);
        cloaked.cloaked = true;
        let mut hidden = win(4, mid, 3);
        hidden.visible = false;
        let tiny = win(5, RectF::new(900.0, 500.0, 940.0, 540.0), 4);
        let fills_work = win(6, WORK, 5);
        let windows = [maxed, mini, cloaked, hidden, tiny, fills_work];
        let mut edges = Vec::new();
        for seed in 0..60 {
            match choose_spot(&windows, WORK, ACTOR, &mut fastrand::Rng::with_seed(seed)) {
                HideSpot::ScreenEdge { edge, along } => {
                    assert!((EDGE_ALONG_MIN..=1.0 - EDGE_ALONG_MIN).contains(&along), "{along}");
                    edges.push(edge);
                }
                other => panic!("{other:?}"),
            }
        }
        assert!(!edges.contains(&Edge::Top), "an upright drop cannot peek down from the top");
        for edge in [Edge::Left, Edge::Right, Edge::Bottom] {
            assert!(edges.contains(&edge), "{edge:?} never chosen");
        }
    }

    #[test]
    fn covered_or_cramped_sides_are_skipped() {
        let target = win(1, RectF::new(600.0, 300.0, 1300.0, 800.0), 1);
        let over_left_edge = win(2, RectF::new(450.0, 200.0, 700.0, 900.0), 0);
        let windows = [target, over_left_edge];
        for seed in 0..80 {
            let spot = choose_spot(&windows, WORK, ACTOR, &mut fastrand::Rng::with_seed(seed));
            assert_ne!(spot, HideSpot::BehindWindow { key: WindowKey(1), side: Edge::Left });
        }
        let hugging_left = [win(1, RectF::new(50.0, 300.0, 700.0, 800.0), 0)];
        for seed in 0..40 {
            let spot = choose_spot(&hugging_left, WORK, ACTOR, &mut fastrand::Rng::with_seed(seed));
            assert_ne!(spot, HideSpot::BehindWindow { key: WindowKey(1), side: Edge::Left }, "no room to jump out on the left");
        }
    }

    #[test]
    fn chosen_spot_peeks_and_lands_inside_the_work_area() {
        let m = monitor();
        let mut behind = [0; 3];
        for seed in 0..300 {
            let mut rng = fastrand::Rng::with_seed(seed);
            let windows: Vec<WindowInfo> = (0..rng.usize(0..4))
                .map(|i| {
                    let (x, y) = (rng.f32() * 2100.0 - 200.0, rng.f32() * 1200.0 - 100.0);
                    let mut w = win(i as isize + 1, RectF::from_xywh(x, y, 80.0 + rng.f32() * 1200.0, 80.0 + rng.f32() * 900.0), i as u16);
                    w.minimized = rng.f32() < 0.1;
                    w
                })
                .collect();
            let spot = choose_spot(&windows, WORK, ACTOR, &mut rng);
            match spot {
                HideSpot::BehindWindow { side: Edge::Top, .. } => behind[0] += 1,
                HideSpot::BehindWindow { .. } => behind[1] += 1,
                HideSpot::ScreenEdge { .. } => behind[2] += 1,
            }
            for peek in [Peek::Eye, Peek::Hand] {
                let c = ctx(&m, &windows);
                let mut e = HideSeek::new(spot, peek, &c);
                let hiding = drive(&mut e, &c, 6.0);
                for f in hiding.iter().filter(|f| f.phase == Phase::Peek) {
                    assert!(WORK.contains(peek_point(&f.d)), "seed {seed} {spot:?} {peek:?}: {:?}", peek_point(&f.d));
                }
                e.react(Reaction::Clicked(Region::Head));
                let rest = drive(&mut e, &c, 10.0);
                let landed = rest.iter().find(|f| matches!(f.d.pose, Pose::Clap { .. })).map(|f| f.d.feet);
                assert!(landed.is_some_and(|p| inside(WORK, p)), "seed {seed} {spot:?}: {landed:?}");
            }
        }
        assert!(behind.iter().all(|n| *n > 10), "window tops, window sides and screen edges all exercised: {behind:?}");
    }

    #[test]
    fn found_by_a_click_is_reported_once() {
        let m = monitor();
        let c = ctx(&m, &[]);
        let mut e = HideSeek::new(HideSpot::ScreenEdge { edge: Edge::Left, along: 0.5 }, Peek::Eye, &c);
        let mut frames = drive(&mut e, &c, 10.0);
        assert!(e.outcome().is_none());
        e.react(Reaction::Clicked(Region::Head));
        e.react(Reaction::Clicked(Region::Body));
        assert!(matches!(e.outcome(), Some(HideOutcome::Found { elapsed_ms }) if (9_950..=10_050).contains(&elapsed_ms)));
        frames.extend(drive(&mut e, &c, 15.0));
        assert_eq!(outcomes(&frames), e.outcome().into_iter().collect::<Vec<_>>());
        let ev = events(&frames);
        assert!(ev.contains(&EntranceEvent::Emotion(EmotionEvent::HideFound)));
        assert_eq!(ev.iter().filter(|e| matches!(e, EntranceEvent::Say { ctx: Ctx::HideFound, .. })).count(), 1);
        assert!(!ev.iter().any(|e| matches!(e, EntranceEvent::Say { ctx: Ctx::HideTimeout, .. })));
        let phases: Vec<Phase> = frames.iter().map(|f| f.phase).collect();
        assert!(phases.contains(&Phase::React) && phases.contains(&Phase::Exit));
        assert_eq!(phases.last(), Some(&Phase::Done));
        assert!(frames.iter().any(|f| f.d.expr == Some(Expression::Laughing)));
    }

    #[test]
    fn a_click_on_the_peeking_hand_finds_giot() {
        let m = monitor();
        let c = ctx(&m, &[]);
        let mut e = HideSeek::new(HideSpot::ScreenEdge { edge: Edge::Bottom, along: 0.3 }, Peek::Hand, &c);
        drive(&mut e, &c, 5.0);
        e.react(Reaction::Clicked(Region::Hand));
        assert!(matches!(e.outcome(), Some(HideOutcome::Found { .. })));
    }

    #[test]
    fn nobody_finds_giot_so_it_pops_out_after_the_timeout() {
        let m = monitor();
        let c = ctx(&m, &[]);
        let mut e = HideSeek::new(HideSpot::ScreenEdge { edge: Edge::Bottom, along: 0.3 }, Peek::Hand, &c);
        let frames = drive(&mut e, &c, 45.0);
        assert_eq!(outcomes(&frames), vec![HideOutcome::Timeout]);
        let at = frames.iter().find(|f| !f.d.events.is_empty() && f.d.events.contains(&EntranceEvent::Outcome(HideOutcome::Timeout))).map(|f| f.t);
        let limit = HIDE_SEEK_TIMEOUT_MS as f32 / 1000.0;
        assert!(matches!(at, Some(t) if t >= limit - 1e-3 && t < limit + 2.0 * DT), "{at:?}");
        assert!(frames.iter().filter(|f| f.t < limit - 1e-3).all(|f| matches!(f.phase, Phase::Enter | Phase::Peek)));
        let ev = events(&frames);
        assert!(ev.contains(&EntranceEvent::Emotion(EmotionEvent::HideTimeout)));
        assert_eq!(ev.iter().filter(|e| matches!(e, EntranceEvent::Say { ctx: Ctx::HideTimeout, .. })).count(), 1);
        assert_eq!(e.phase(), Phase::Done);
        e.react(Reaction::Clicked(Region::Head));
        assert_eq!(e.outcome(), Some(HideOutcome::Timeout));
    }

    #[test]
    fn behind_a_window_only_the_outside_shows_and_it_follows_the_window() {
        let m = monitor();
        let mut w = win(1, RectF::new(600.0, 300.0, 1300.0, 800.0), 0);
        let windows = [w];
        let c = ctx(&m, &windows);
        let mut e = HideSeek::new(HideSpot::BehindWindow { key: w.key, side: Edge::Left }, Peek::Eye, &c);
        let first = e.update(&c, DT);
        assert_eq!(first.clip_out, Some(w.frame));
        assert_eq!(first.request.track, Some(w.key));
        assert!(first.feet.x - 0.5 * ACTOR.0 >= w.frame.left - 2.0, "starts behind the window");
        let frames = drive(&mut e, &c, 2.0);
        let hiding = frames.iter().rev().find(|f| f.phase == Phase::Peek).map(|f| f.d.clone());
        let Some(d) = hiding else { panic!("never hid") };
        let visible = w.frame.left - (d.feet.x - 0.5 * ACTOR.0);
        assert!(visible > 0.0 && visible < 0.7 * ACTOR.0, "half a face with one eye: {visible}");
        assert!(peek_point(&d).x < w.frame.left, "eye past the edge");

        w.frame = w.frame.translate(-40.0, 25.0);
        let moved = w;
        let mut c2 = c;
        c2.tracked = Some(Some(&moved));
        let d2 = e.update(&c2, DT);
        assert_eq!(d2.clip_out, Some(moved.frame));
        assert!((d2.feet.y - (d.feet.y + 25.0)).abs() < 1e-3);
        assert!(peek_point(&d2).x < moved.frame.left);
    }

    #[test]
    fn a_lost_window_moves_the_game_to_the_screen_edge() {
        let m = monitor();
        let w = win(1, RectF::new(600.0, 300.0, 1300.0, 800.0), 0);
        let mut minimized = w;
        minimized.minimized = true;
        let windows = [w];
        let c = ctx(&m, &windows);
        for gone in [None, Some(&minimized)] {
            let mut e = HideSeek::new(HideSpot::BehindWindow { key: w.key, side: Edge::Left }, Peek::Eye, &c);
            let mut frames = drive(&mut e, &c, 3.0);
            let d = update_seeing(&mut e, &c, gone);
            assert_eq!(e.outcome(), None, "losing the cover is not a find");
            assert!(d.events.is_empty());
            assert_eq!((d.clip_out, d.request.track, e.phase()), (None, None, Phase::Peek));
            assert!(d.feet.x + 0.5 * ACTOR.0 <= WORK.left, "out of sight while switching: {:?}", d.feet);
            let after = drive(&mut e, &c, 3.0);
            let hiding: Vec<&Frame> = after.iter().filter(|f| f.t > SNEAK_S + DT).collect();
            assert!(!hiding.is_empty() && hiding.iter().all(|f| f.phase == Phase::Peek));
            assert!(hiding.iter().all(|f| (WORK.left..WORK.left + ACTOR.0).contains(&peek_point(&f.d).x)), "peeks from the left screen edge");
            frames.extend(after);
            frames.extend(drive(&mut e, &c, 40.0));
            assert_eq!(outcomes(&frames), vec![HideOutcome::Timeout], "the game runs on to its own end");
            assert_eq!(e.phase(), Phase::Done);
        }
    }

    #[test]
    fn a_grab_ends_the_game_with_no_unreported_result() {
        let m = monitor();
        let c = ctx(&m, &[]);
        let spot = HideSpot::ScreenEdge { edge: Edge::Left, along: 0.5 };
        let hidden = || {
            let mut e = HideSeek::new(spot, Peek::Eye, &c);
            drive(&mut e, &c, 3.0);
            e
        };

        let mut e = hidden();
        e.react(Reaction::Grabbed);
        assert_eq!((e.phase(), e.outcome()), (Phase::Done, None));

        let mut e = hidden();
        e.react(Reaction::Clicked(Region::Head));
        e.react(Reaction::Grabbed);
        assert_eq!((e.phase(), e.outcome()), (Phase::Done, None), "no update emitted the click");

        let mut e = hidden();
        e.react(Reaction::Clicked(Region::Head));
        let frames = drive(&mut e, &c, 0.5);
        e.react(Reaction::Grabbed);
        assert_eq!(e.phase(), Phase::Done);
        assert!(e.outcome().is_some());
        assert_eq!(outcomes(&frames), e.outcome().into_iter().collect::<Vec<_>>());
    }

    #[test]
    fn jumping_out_from_a_window_side_clips_to_the_live_frame_then_stops_clipping() {
        let m = monitor();
        let mut w = win(1, RectF::new(600.0, 300.0, 1300.0, 800.0), 0);
        let windows = [w];
        let c = ctx(&m, &windows);
        let mut e = HideSeek::new(HideSpot::BehindWindow { key: w.key, side: Edge::Left }, Peek::Eye, &c);
        drive(&mut e, &c, 2.0);
        e.react(Reaction::Clicked(Region::Head));
        let (mut revealed, mut gloated) = (false, false);
        for _ in 0..200 {
            w.frame = w.frame.translate(4.0, 1.0);
            let d = update_seeing(&mut e, &c, Some(&w));
            match e.step {
                Step::Reveal { .. } => {
                    revealed = true;
                    assert_eq!((d.clip_out, d.request.track), (Some(w.frame), Some(w.key)));
                }
                Step::Gloat { .. } | Step::Sink { .. } => {
                    gloated = true;
                    assert_eq!((d.clip_out, d.request.track), (None, None), "out in the open");
                }
                Step::Done => break,
                _ => {}
            }
        }
        assert!(revealed && gloated);
    }

    #[test]
    fn a_window_top_carries_giot_after_the_reveal_and_drops_it_when_it_goes() {
        let m = monitor();
        let start = win(1, RectF::new(600.0, 300.0, 1300.0, 800.0), 0);
        let windows = [start];
        let c = ctx(&m, &windows);
        for jerk in [false, true] {
            let mut w = start;
            let mut e = HideSeek::new(HideSpot::BehindWindow { key: w.key, side: Edge::Top }, Peek::Eye, &c);
            drive(&mut e, &c, 2.0);
            e.react(Reaction::Clicked(Region::Head));
            let mut offset = None;
            for _ in 0..60 {
                w.frame = w.frame.translate(3.0, -2.0);
                let d = update_seeing(&mut e, &c, Some(&w));
                if matches!(e.step, Step::Gloat { .. }) {
                    assert_eq!(d.feet.y, w.frame.top, "stands on the moving top edge");
                    assert_eq!((d.clip_out, d.request.track), (None, Some(w.key)));
                    let x = d.feet.x - w.frame.left;
                    assert!(offset.is_none_or(|o: f32| (o - x).abs() < 1e-3), "moves with the window");
                    offset = Some(x);
                }
            }
            assert!(offset.is_some(), "landed on the window top");
            let d = if jerk {
                w.frame = w.frame.translate(400.0, 0.0);
                update_seeing(&mut e, &c, Some(&w))
            } else {
                update_seeing(&mut e, &c, None)
            };
            assert_eq!(e.phase(), Phase::Done);
            let (emotion, line) = if jerk { (EmotionEvent::Flung, Ctx::RideFling) } else { (EmotionEvent::FellOffWindow, Ctx::RideFall) };
            assert!(d.events.contains(&EntranceEvent::Emotion(emotion)));
            assert!(d.events.contains(&EntranceEvent::Say { ctx: line, style: BubbleStyle::Speech }));
            let vel = d.events.iter().find_map(|ev| match ev {
                EntranceEvent::HandOffToPhysics { vel } => Some(*vel),
                _ => None,
            });
            assert!(vel.is_some_and(|v| if jerk { v.x > 0.0 } else { v == PointF::default() }), "{vel:?}");
        }
    }

    #[test]
    fn leaving_from_behind_a_window_follows_it_and_sinks_if_it_goes() {
        let m = monitor();
        let start = win(1, RectF::new(600.0, 300.0, 1300.0, 800.0), 0);
        let windows = [start];
        let c = ctx(&m, &windows);
        for lose in [false, true] {
            let mut w = start;
            let mut e = HideSeek::new(HideSpot::BehindWindow { key: w.key, side: Edge::Left }, Peek::Eye, &c);
            drive(&mut e, &c, 2.0);
            e.react(Reaction::Leave);
            let mut events = Vec::new();
            let mut last_exit = None;
            for i in 0..40 {
                w.frame = w.frame.translate(-6.0, 3.0);
                let d = update_seeing(&mut e, &c, if lose && i == 5 { None } else { Some(&w) });
                events.extend(d.events.iter().cloned());
                match e.step {
                    Step::Retreat { .. } => {
                        assert_eq!((d.clip_out, d.request.track), (Some(w.frame), Some(w.key)), "backs out behind the window where it is now");
                        last_exit = Some(d.feet);
                    }
                    Step::Sink { .. } => assert!(lose && d.clip_out.is_none() && d.request.track.is_none()),
                    _ => {}
                }
            }
            assert_eq!(e.phase(), Phase::Done);
            assert!(events.is_empty() && e.outcome().is_none());
            if !lose {
                assert!(last_exit.is_some_and(|p| p.x - 0.5 * ACTOR.0 > w.frame.left), "ends tucked behind the moved window: {last_exit:?}");
            }
        }
    }

    #[test]
    fn hand_beckons_from_a_side_and_an_eye_peeks_over_top_edges() {
        let m = monitor();
        let c = ctx(&m, &[]);
        let mut side = HideSeek::new(HideSpot::ScreenEdge { edge: Edge::Right, along: 0.5 }, Peek::Hand, &c);
        let frames = drive(&mut side, &c, 8.0);
        let phases: Vec<f32> = frames
            .iter()
            .filter(|f| f.phase == Phase::Peek)
            .filter_map(|f| match f.d.pose {
                Pose::Wave { phase } => Some(phase),
                _ => None,
            })
            .collect();
        assert!(phases.iter().any(|p| *p > 0.3) && phases.contains(&0.0), "beckons now and then");
        assert!(frames.iter().filter(|f| f.phase == Phase::Peek).all(|f| peek_point(&f.d).x < WORK.right && f.d.flip_x), "hand on the open side");

        let windows = [win(1, RectF::new(600.0, 300.0, 1300.0, 800.0), 0)];
        let c = ctx(&m, &windows);
        let mut top = HideSeek::new(HideSpot::BehindWindow { key: WindowKey(1), side: Edge::Top }, Peek::Hand, &c);
        let frames = drive(&mut top, &c, 3.0);
        let hiding: Vec<&Frame> = frames.iter().filter(|f| f.phase == Phase::Peek).collect();
        assert!(!hiding.is_empty());
        for f in hiding {
            assert_eq!(f.d.pose, Pose::Stand);
            let eyes = peek_point(&f.d);
            assert!(eyes.y < 300.0 && eyes.y > 300.0 - 0.3 * ACTOR.1, "eyes just over the top edge: {eyes:?}");
        }
    }

    #[test]
    fn leave_while_hiding_backs_out_without_an_outcome() {
        let m = monitor();
        let c = ctx(&m, &[]);
        let mut e = HideSeek::new(HideSpot::ScreenEdge { edge: Edge::Bottom, along: 0.5 }, Peek::Eye, &c);
        drive(&mut e, &c, 3.0);
        e.react(Reaction::Leave);
        assert_eq!(e.phase(), Phase::Exit);
        let frames = drive(&mut e, &c, 3.0);
        assert_eq!(e.phase(), Phase::Done);
        assert!(outcomes(&frames).is_empty() && e.outcome().is_none());
        let last_exit = frames.iter().rev().find(|f| f.phase == Phase::Exit).map(|f| f.d.feet.y - ACTOR.1);
        assert!(last_exit.is_some_and(|head| head > WORK.bottom - 0.1 * ACTOR.1), "{last_exit:?}");
    }

    #[test]
    fn missing_window_falls_back_to_the_screen_edge() {
        let m = monitor();
        let c = ctx(&m, &[]);
        let mut e = HideSeek::new(HideSpot::BehindWindow { key: WindowKey(42), side: Edge::Right }, Peek::Eye, &c);
        let d = e.update(&c, DT);
        assert_eq!(d.clip_out, None);
        assert_eq!(d.request.track, None);
        let frames = drive(&mut e, &c, 2.0);
        assert!(frames.iter().filter(|f| f.phase == Phase::Peek).all(|f| (peek_point(&f.d).x - WORK.right).abs() < ACTOR.0));
    }
}
