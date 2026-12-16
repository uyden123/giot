//! Entrances: how Giọt appears for a reminder. Each is a pure state machine (Enter -> Peek -> Talk -> React -> Exit -> Done)
//! implementing `Entrance`; adding one = a new file + a registry line, no edits to existing entrances.
//! Ambient activities and hide-and-seek reuse the same trait (`activity`, `hide_seek`).
//! `EntranceId::min_level` is the unlock table, shared with relationship gating.

pub mod balloon_descent;
pub mod bubble_float;
pub mod cannon_pop;
pub mod drip_down;
pub mod kite_glide;
pub mod paper_boat;
pub mod roll_in;
pub mod snail_ride;
pub mod tumble_in;
pub mod bounce_in;
pub mod cloud_beam;
pub mod doze;
pub mod edge_slide;
pub mod hang_rope;
pub mod parachute;
pub mod peek_side;
pub mod rise_taskbar;
pub mod shy;
pub mod sit_taskbar;
pub mod teleport;
pub mod vine_swing;
pub mod wave_corner;
pub mod window_edge;
pub mod window_ride;

use crate::anim::{ease_in_out, progress};
use crate::bubble::BubbleStyle;
use crate::character::expression::{Expression, Particle};
use crate::character::{BodyAnchors, HeldProp, Pose, Region};
use crate::config::EntranceSel;
use crate::dialogue::Ctx;
use crate::emotion::EmotionEvent;
use crate::frame::{Edge, FrameRequest, MonitorInfo, WindowInfo};
use crate::geom::{PointF, RectF};
use crate::hide_seek::HideOutcome;
use crate::render::props::{Prop, PropSpec};
use crate::time::{LocalDateTime, TimeOfDay};
use crate::tuning::{DOZE_END, DOZE_START, REACTION_HOLD_MS};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntranceId {
    PeekSide,
    RiseTaskbar,
    HangRope,
    WaveCorner,
    SitTaskbar,
    Parachute,
    Shy,
    WindowEdge,
    Doze,
    WindowRide,
    BounceIn,
    Teleport,
    BalloonDescent,
    EdgeSlide,
    VineSwing,
    CloudBeam,
    RollIn,
    DripDown,
    BubbleFloat,
    PaperBoat,
    TumbleIn,
    SnailRide,
    CannonPop,
    KiteGlide,
}

impl EntranceId {
    pub const ALL: [EntranceId; 24] = [
        EntranceId::PeekSide,
        EntranceId::RiseTaskbar,
        EntranceId::HangRope,
        EntranceId::WaveCorner,
        EntranceId::SitTaskbar,
        EntranceId::Parachute,
        EntranceId::Shy,
        EntranceId::WindowEdge,
        EntranceId::Doze,
        EntranceId::WindowRide,
        EntranceId::BounceIn,
        EntranceId::Teleport,
        EntranceId::BalloonDescent,
        EntranceId::EdgeSlide,
        EntranceId::VineSwing,
        EntranceId::CloudBeam,
        EntranceId::RollIn,
        EntranceId::DripDown,
        EntranceId::BubbleFloat,
        EntranceId::PaperBoat,
        EntranceId::TumbleIn,
        EntranceId::SnailRide,
        EntranceId::CannonPop,
        EntranceId::KiteGlide,
    ];

    /// The snake_case id used in config, `--demo <id>` and logs.
    pub fn as_str(self) -> &'static str {
        match self {
            EntranceId::PeekSide => "peek_side",
            EntranceId::RiseTaskbar => "rise_taskbar",
            EntranceId::HangRope => "hang_rope",
            EntranceId::WaveCorner => "wave_corner",
            EntranceId::SitTaskbar => "sit_taskbar",
            EntranceId::Parachute => "parachute",
            EntranceId::Shy => "shy",
            EntranceId::WindowEdge => "window_edge",
            EntranceId::Doze => "doze",
            EntranceId::WindowRide => "window_ride",
            EntranceId::BounceIn => "bounce_in",
            EntranceId::Teleport => "teleport",
            EntranceId::BalloonDescent => "balloon_descent",
            EntranceId::EdgeSlide => "edge_slide",
            EntranceId::VineSwing => "vine_swing",
            EntranceId::CloudBeam => "cloud_beam",
            EntranceId::RollIn => "roll_in",
            EntranceId::DripDown => "drip_down",
            EntranceId::BubbleFloat => "bubble_float",
            EntranceId::PaperBoat => "paper_boat",
            EntranceId::TumbleIn => "tumble_in",
            EntranceId::SnailRide => "snail_ride",
            EntranceId::CannonPop => "cannon_pop",
            EntranceId::KiteGlide => "kite_glide",
        }
    }

    pub fn parse(s: &str) -> Option<EntranceId> {
        EntranceId::ALL.into_iter().find(|e| e.as_str() == s)
    }

    /// Relationship level that unlocks it (§ Mối quan hệ).
    pub fn min_level(self) -> u8 {
        match self {
            EntranceId::PeekSide | EntranceId::Shy | EntranceId::BounceIn | EntranceId::RollIn | EntranceId::DripDown | EntranceId::BubbleFloat => 1,
            EntranceId::RiseTaskbar
            | EntranceId::WaveCorner
            | EntranceId::SitTaskbar
            | EntranceId::Doze
            | EntranceId::Teleport
            | EntranceId::BalloonDescent
            | EntranceId::EdgeSlide
            | EntranceId::PaperBoat
            | EntranceId::TumbleIn
            | EntranceId::SnailRide => 2,
            EntranceId::HangRope
            | EntranceId::Parachute
            | EntranceId::WindowEdge
            | EntranceId::WindowRide
            | EntranceId::VineSwing
            | EntranceId::CloudBeam
            | EntranceId::CannonPop
            | EntranceId::KiteGlide => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    Enter,
    Peek,
    /// Directive carries `bubble_anchor`; the show runs the bubble/scene and answers with a `Reaction`.
    Talk,
    /// The reaction line (drank, later, ignored) plays; `bubble_anchor` may stay `Some` so the line follows the head.
    React,
    Exit,
    Done,
}

/// What the show tells the running entrance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reaction {
    /// Bubble flow finished without a drink/snooze decision.
    TalkDone,
    Drank,
    Later,
    Ignored,
    Clicked(Region),
    /// User grabbed Giọt: the show takes the actor over with physics and drops the entrance (no further calls).
    Grabbed,
    /// Cursor touched the raised hand, `elapsed_ms` after the offer started.
    HandTouched { elapsed_ms: u64 },
    /// A left click on the actor's layer that missed every hit region, so it landed on a prop the actor draws (a soap bubble to pop,
    /// a falling leaf); `at` is the screen position. Entrances that draw nothing clickable ignore it.
    Tapped { at: PointF },
    /// Leave now (summon timeout, demo next, quit).
    Leave,
}

/// Where Giọt waters or harvests the garden pot, screen px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GardenSpot {
    pub pot: RectF,
    /// Feet position to stand at while watering (`render::garden::watering_spot`, computed by the show).
    pub stand: PointF,
}

/// Read-only world for one update. Sizes in physical px; `scale` converts logical art units.
/// The taskbar side is `monitor.taskbar`.
#[derive(Clone, Copy)]
pub struct EntranceCtx<'a> {
    pub monitor: &'a MonitorInfo,
    pub scale: f32,
    /// Actor art box (width, height) in physical px.
    pub actor: (f32, f32),
    pub cursor: PointF,
    pub now: LocalDateTime,
    pub mono_ms: u64,
    pub level: u8,
    pub foreground: Option<&'a WindowInfo>,
    /// Platform candidates; empty unless requested last frame.
    pub windows: &'a [WindowInfo],
    /// Re-read of the window named in the previous directive's `request.track` (`None` inner = closed).
    pub tracked: Option<Option<&'a WindowInfo>>,
    /// Platform chosen by the show with `platform::choose_platform` (window_ride, `WalkRoof`); `None` otherwise.
    pub platform: Option<&'a WindowInfo>,
    /// Garden pot when visible.
    pub garden: Option<GardenSpot>,
    /// Body points of the current actor for a pose standing at `feet` (head top, eyes, hand, cup...). Backed by
    /// `Character::anchors`; tests pass `&|_, feet| BodyAnchors::approx(feet, actor)`.
    pub body: &'a dyn Fn(Pose, PointF) -> BodyAnchors,
}

/// Something an entrance/activity wants the show to do this frame besides placing the actor.
#[derive(Clone, Debug, PartialEq)]
pub enum EntranceEvent {
    /// Transient bubble with a line drawn for Giọt in `ctx` (no buttons; replaces the previous transient bubble).
    /// Doze: `Say { ctx: Doze, style: Thought }`, then `Say { ctx: Wake, .. }` when clicked awake.
    Say { ctx: Ctx, style: BubbleStyle },
    /// Feed the emotion system (window_ride: `FellOffWindow` / `Flung`).
    Emotion(EmotionEvent),
    /// One-shot particle burst at the head (hearts on a drink, sparkles); the show stamps the start time.
    Burst(Particle),
    /// The entrance gives the actor to physics with this launch velocity (px/s) and ends: window_ride's fall
    /// (`vel` zero) and fling. The show runs `physics::Body` and resumes like after `Reaction::Grabbed`.
    HandOffToPhysics { vel: PointF },
    /// Hide-and-seek resolved (`HideSeek` only).
    Outcome(HideOutcome),
}

/// Where and how to draw Giọt this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct ActorDirective {
    /// Feet anchor (bottom-center), screen px.
    pub feet: PointF,
    pub pose: Pose,
    /// Overrides the emotion-resolved expression.
    pub expr: Option<Expression>,
    pub rotation: f32,
    /// Motion squash/stretch, 1 = neutral.
    pub squash: f32,
    pub flip_x: bool,
    /// `None` = default (cup in hand).
    pub held: Option<HeldProp>,
    pub props: Vec<PropSpec>,
    /// Draw only inside this screen rect (peeking from a monitor or taskbar edge).
    pub clip_in: Option<RectF>,
    /// Never draw inside this screen rect (hiding behind a window).
    pub clip_out: Option<RectF>,
    /// Bubble tail target (top of head), screen px; `Some` while talking, and optionally in React for the reaction
    /// line (`None` there leaves the anchor to the show); `None` in every other phase. `None` during Talk hides the
    /// bubble without losing it (shy retreat): typewriter and ignore timer pause until the anchor returns.
    pub bubble_anchor: Option<PointF>,
    pub request: FrameRequest,
    /// Emitted this frame only.
    pub events: Vec<EntranceEvent>,
}

impl ActorDirective {
    /// Standing still at `feet` with defaults.
    pub fn at(feet: PointF) -> ActorDirective {
        ActorDirective {
            feet,
            pose: Pose::Stand,
            expr: None,
            rotation: 0.0,
            squash: 1.0,
            flip_x: false,
            held: None,
            props: Vec::new(),
            clip_in: None,
            clip_out: None,
            bubble_anchor: None,
            request: FrameRequest::default(),
            events: Vec::new(),
        }
    }
}

pub trait Entrance {
    fn phase(&self) -> Phase;
    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective;
    fn react(&mut self, reaction: Reaction);
}

/// Facts that gate availability (doze only 13:30-15:00, window_* need a usable window, level unlocks).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Availability {
    pub level: u8,
    pub now: LocalDateTime,
    pub has_foreground_window: bool,
    pub has_platform: bool,
}

/// Unlocked (`EntranceId::min_level`), allowed by config, preconditions met; when the config allows none of the otherwise available entrances, the config is set aside so the reminder can still appear.
pub fn available(av: &Availability, allowed: &EntranceSel) -> Vec<EntranceId> {
    let open: Vec<EntranceId> =
        EntranceId::ALL.into_iter().filter(|&id| id.min_level() <= av.level && preconditions_met(id, av)).collect();
    let chosen: Vec<EntranceId> = open.iter().copied().filter(|&id| allowed.allows(id)).collect();
    if chosen.is_empty() {
        open
    } else {
        chosen
    }
}

fn preconditions_met(id: EntranceId, av: &Availability) -> bool {
    match id {
        EntranceId::Doze => is_doze_time(av.now.time),
        EntranceId::WindowEdge => av.has_foreground_window,
        EntranceId::WindowRide => av.has_platform,
        _ => true,
    }
}

/// `DOZE_START <= t < DOZE_END` (Giọt only dozes 13:30-15:00).
pub fn is_doze_time(t: TimeOfDay) -> bool {
    (DOZE_START..DOZE_END).contains(&t)
}

/// Relative weight in the random pick.
pub fn weight(id: EntranceId) -> u32 {
    match id {
        EntranceId::PeekSide | EntranceId::RiseTaskbar | EntranceId::WindowRide | EntranceId::BounceIn | EntranceId::RollIn => 3,
        EntranceId::WaveCorner
        | EntranceId::SitTaskbar
        | EntranceId::HangRope
        | EntranceId::Parachute
        | EntranceId::Shy
        | EntranceId::WindowEdge
        | EntranceId::Teleport
        | EntranceId::BalloonDescent
        | EntranceId::EdgeSlide
        | EntranceId::VineSwing
        | EntranceId::CloudBeam
        | EntranceId::DripDown
        | EntranceId::BubbleFloat
        | EntranceId::PaperBoat
        | EntranceId::TumbleIn
        | EntranceId::SnailRide
        | EntranceId::CannonPop
        | EntranceId::KiteGlide => 2,
        // Only available 90 minutes a day, so it gets the heaviest weight inside that window.
        EntranceId::Doze => 5,
    }
}

/// Weighted random, never repeating `last` unless it is the only option.
pub fn pick(available: &[EntranceId], last: Option<EntranceId>, rng: &mut fastrand::Rng) -> Option<EntranceId> {
    let fresh = |id: &&EntranceId| Some(**id) != last;
    let total: u32 = available.iter().filter(fresh).map(|&id| weight(id)).sum();
    if total == 0 {
        return available.first().copied();
    }
    let mut roll = rng.u32(0..total);
    available.iter().filter(fresh).copied().find(|&id| match roll.checked_sub(weight(id)) {
        Some(rest) => {
            roll = rest;
            false
        }
        None => true,
    })
}

/// Registry: builds the state machine for `id` positioned for `ctx`.
pub fn create(id: EntranceId, ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Box<dyn Entrance> {
    match id {
        EntranceId::PeekSide => Box::new(peek_side::PeekSide::new(ctx, rng)),
        EntranceId::RiseTaskbar => Box::new(rise_taskbar::RiseTaskbar::new(ctx, rng)),
        EntranceId::HangRope => Box::new(hang_rope::HangRope::new(ctx, rng)),
        EntranceId::WaveCorner => Box::new(wave_corner::WaveCorner::new(ctx, rng)),
        EntranceId::SitTaskbar => Box::new(sit_taskbar::SitTaskbar::new(ctx, rng)),
        EntranceId::Parachute => Box::new(parachute::Parachute::new(ctx, rng)),
        EntranceId::Shy => Box::new(shy::Shy::new(ctx, rng)),
        EntranceId::WindowEdge => Box::new(window_edge::WindowEdge::new(ctx, rng)),
        EntranceId::Doze => Box::new(doze::Doze::new(ctx, rng)),
        EntranceId::WindowRide => Box::new(window_ride::WindowRide::new(ctx, rng)),
        EntranceId::BounceIn => Box::new(bounce_in::BounceIn::new(ctx, rng)),
        EntranceId::Teleport => Box::new(teleport::Teleport::new(ctx, rng)),
        EntranceId::BalloonDescent => Box::new(balloon_descent::BalloonDescent::new(ctx, rng)),
        EntranceId::EdgeSlide => Box::new(edge_slide::EdgeSlide::new(ctx, rng)),
        EntranceId::VineSwing => Box::new(vine_swing::VineSwing::new(ctx, rng)),
        EntranceId::CloudBeam => Box::new(cloud_beam::CloudBeam::new(ctx, rng)),
        EntranceId::RollIn => Box::new(roll_in::new(ctx, rng)),
        EntranceId::DripDown => Box::new(drip_down::new(ctx, rng)),
        EntranceId::BubbleFloat => Box::new(bubble_float::new(ctx, rng)),
        EntranceId::PaperBoat => Box::new(paper_boat::new(ctx, rng)),
        EntranceId::TumbleIn => Box::new(tumble_in::new(ctx, rng)),
        EntranceId::SnailRide => Box::new(snail_ride::new(ctx, rng)),
        EntranceId::CannonPop => Box::new(cannon_pop::new(ctx, rng)),
        EntranceId::KiteGlide => Box::new(kite_glide::new(ctx, rng)),
    }
}

// Shared machinery of the scripted entrances (peek_side, rise_taskbar, hang_rope, wave_corner, sit_taskbar).
// Rotation follows tiny-skia: positive is clockwise on screen (y down), around the feet, applied after `flip_x`.

/// Seconds a script spends in each timed phase (Talk waits for the show; React length depends on the reaction).
#[derive(Clone, Copy, Debug)]
struct Timing {
    enter: f32,
    peek: f32,
    exit: f32,
}

/// Phase clock and reaction handling common to every scripted entrance.
#[derive(Clone, Debug)]
struct Lifecycle {
    phase: Phase,
    /// Seconds since the current phase began.
    t: f32,
    /// The reaction that ended Talk.
    outcome: Option<Reaction>,
    hearts_due: bool,
    /// Seconds left during which tease expressions yield to the emotion system (a click's reaction shows).
    quiet: f32,
}

impl Lifecycle {
    fn new() -> Lifecycle {
        Lifecycle { phase: Phase::Enter, t: 0.0, outcome: None, hearts_due: false, quiet: 0.0 }
    }

    fn phase(&self) -> Phase {
        self.phase
    }

    fn t(&self) -> f32 {
        self.t
    }

    fn outcome(&self) -> Option<Reaction> {
        self.outcome
    }

    /// Advances the clock; a timed phase that runs out rolls its overflow into the next one.
    fn tick(&mut self, dt: f32, timing: Timing) {
        let dt = dt.max(0.0);
        self.t += dt;
        self.quiet = (self.quiet - dt).max(0.0);
        loop {
            let (limit, next) = match self.phase {
                Phase::Enter => (timing.enter, Phase::Peek),
                Phase::Peek => (timing.peek, Phase::Talk),
                Phase::React => (react_len(self.outcome), Phase::Exit),
                Phase::Exit => (timing.exit, Phase::Done),
                Phase::Talk | Phase::Done => return,
            };
            if self.t < limit {
                return;
            }
            self.t -= limit;
            self.phase = next;
        }
    }

    fn react(&mut self, reaction: Reaction) {
        match reaction {
            Reaction::TalkDone | Reaction::Drank | Reaction::Later | Reaction::Ignored => {
                if matches!(self.phase, Phase::Enter | Phase::Peek | Phase::Talk) {
                    self.phase = Phase::React;
                    self.t = 0.0;
                    self.outcome = Some(reaction);
                    self.hearts_due = reaction == Reaction::Drank;
                }
            }
            Reaction::Clicked(_) | Reaction::HandTouched { .. } | Reaction::Tapped { .. } => self.quiet = REACTION_HOLD_MS as f32 / 1000.0,
            Reaction::Leave => {
                if !matches!(self.phase, Phase::Exit | Phase::Done) {
                    self.phase = Phase::Exit;
                    self.t = 0.0;
                }
            }
            Reaction::Grabbed => self.phase = Phase::Done,
        }
    }

    /// The tease expression unless a click is being reacted to.
    fn tease(&self, expr: Expression) -> Option<Expression> {
        (self.quiet <= 0.0).then_some(expr)
    }

    /// One-shot events due this frame: the hearts of a drink.
    fn take_events(&mut self) -> Vec<EntranceEvent> {
        if std::mem::take(&mut self.hearts_due) {
            vec![EntranceEvent::Burst(Particle::Heart)]
        } else {
            Vec::new()
        }
    }

    /// Talk and the reaction line that follows it are anchored at the head.
    fn speaking(&self) -> bool {
        matches!(self.phase, Phase::Talk | Phase::React)
    }
}

/// How long React plays after the answer that ended Talk, for every entrance (the reaction bubble itself lives until its read deadline).
pub(super) fn react_len(outcome: Option<Reaction>) -> f32 {
    match outcome {
        Some(Reaction::Drank) => 3.0,
        Some(Reaction::Later) => 2.4,
        Some(Reaction::Ignored) => 2.0,
        _ => 0.8,
    }
}

/// Motion layered on an entrance's rest spot: `lift` in actor heights along the actor's up axis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Beat {
    lift: f32,
    squash: f32,
    pose: Option<Pose>,
}

impl Beat {
    const REST: Beat = Beat { lift: 0.0, squash: 1.0, pose: None };
}

const LANDING_S: f32 = 0.2;
const WAVE_CYCLE_S: f32 = 0.4;

/// One hop starting at `t = 0`: a stretched arc of `height` actor heights, then a landing squash.
fn hop(t: f32, air_s: f32, height: f32) -> Beat {
    if t < 0.0 {
        Beat::REST
    } else if t < air_s {
        let p = t / air_s;
        Beat { lift: height * 4.0 * p * (1.0 - p), squash: 1.0 + 0.12 * (PI * p).sin(), pose: Some(Pose::Jump) }
    } else if t < air_s + LANDING_S {
        Beat { lift: 0.0, squash: 1.0 - 0.15 * (PI * (t - air_s) / LANDING_S).sin(), pose: None }
    } else {
        Beat::REST
    }
}

/// React body language: a joyful hop (drink), a goodbye wave (later), deflating a little (ignored).
fn react_beat(outcome: Option<Reaction>, t: f32) -> Beat {
    match outcome {
        Some(Reaction::Drank) => hop(t, 0.55, 0.35),
        Some(Reaction::Later) if t < 1.6 => Beat { pose: Some(Pose::Wave { phase: (t / WAVE_CYCLE_S).fract() }), ..Beat::REST },
        Some(Reaction::Ignored) => Beat { squash: 1.0 - 0.08 * ease_in_out(progress(t, 0.6)), ..Beat::REST },
        _ => Beat::REST,
    }
}

/// `react_beat` for entrances that place their own feet: the gesture pose and its lift in actor heights, when there is one.
pub(super) fn react_gesture(outcome: Option<Reaction>, t: f32) -> Option<(Pose, f32)> {
    let beat = react_beat(outcome, t);
    beat.pose.map(|pose| (pose, beat.lift))
}

fn wave_pose(t: f32) -> Pose {
    Pose::Wave { phase: (t.max(0.0) / WAVE_CYCLE_S).fract() }
}

fn rotate(v: PointF, angle: f32) -> PointF {
    let (s, c) = angle.sin_cos();
    PointF::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// Screen position of a body point computed for an unflipped, unrotated actor at `feet`, once the directive's flip and rotation are applied.
fn posed(p: PointF, feet: PointF, flip_x: bool, rotation: f32) -> PointF {
    let dx = if flip_x { feet.x - p.x } else { p.x - feet.x };
    let v = rotate(PointF::new(dx, p.y - feet.y), rotation);
    feet.offset(v.x, v.y)
}

/// Offset of a body point from the feet for `pose`, unflipped and unrotated.
fn body_offset(ctx: &EntranceCtx<'_>, pose: Pose, point: fn(&BodyAnchors) -> PointF) -> PointF {
    point(&(ctx.body)(pose, PointF::default()))
}

/// Bubble tail target for a directive whose feet, pose, flip and rotation are final.
fn head_anchor(ctx: &EntranceCtx<'_>, d: &ActorDirective) -> PointF {
    posed((ctx.body)(d.pose, d.feet).head_top, d.feet, d.flip_x, d.rotation)
}

/// A left or right work-area edge to peek from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn random(rng: &mut fastrand::Rng) -> Side {
        if rng.bool() {
            Side::Left
        } else {
            Side::Right
        }
    }

    /// +1 when moving away from this edge into the screen increases x.
    fn inward(self) -> f32 {
        match self {
            Side::Left => 1.0,
            Side::Right => -1.0,
        }
    }

    fn edge_x(self, area: &RectF) -> f32 {
        match self {
            Side::Left => area.left,
            Side::Right => area.right,
        }
    }

    /// Flip that turns a body point `dx` px right of the feet (unflipped) toward the screen interior.
    fn flip_toward_inside(self, dx: f32) -> bool {
        dx * self.inward() < 0.0
    }

    /// Screen x of the feet `inward` actor widths in from the edge.
    fn feet_x(self, area: &RectF, inward: f32, w: f32) -> f32 {
        self.edge_x(area) + self.inward() * inward * w
    }
}

/// The work-area edge next to the taskbar (any side, auto-hide included) that rise_taskbar and sit_taskbar stand on, gravity pointing into the taskbar.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TaskbarEdge {
    mid: PointF,
    /// Unit vector of the actor's local +x along the edge.
    along: PointF,
    /// Unit vector from the edge into the work area.
    up: PointF,
    half_len: f32,
    /// Body rotation that stands the actor upright on this edge.
    rotation: f32,
}

impl TaskbarEdge {
    fn of(m: &MonitorInfo) -> TaskbarEdge {
        let w = &m.work;
        let c = w.center();
        let (mid, half_len, rotation) = match m.taskbar {
            Edge::Bottom => (PointF::new(c.x, w.bottom), w.width() * 0.5, 0.0),
            Edge::Top => (PointF::new(c.x, w.top), w.width() * 0.5, PI),
            Edge::Left => (PointF::new(w.left, c.y), w.height() * 0.5, FRAC_PI_2),
            Edge::Right => (PointF::new(w.right, c.y), w.height() * 0.5, -FRAC_PI_2),
        };
        TaskbarEdge { mid, along: rotate(PointF::new(1.0, 0.0), rotation), up: rotate(PointF::new(0.0, -1.0), rotation), half_len, rotation }
    }

    /// Point `s` px along the edge from its middle and `u` px above it (negative = behind the taskbar).
    fn at(&self, s: f32, u: f32) -> PointF {
        self.mid.offset(self.along.x * s + self.up.x * u, self.along.y * s + self.up.y * u)
    }
}

/// Feet distance in from the work-area edge while out of sight, actor widths.
const HIDDEN: f32 = -0.7;
const SPOT_MIN: f32 = 1.4;
const SPOT_SPAN: f32 = 1.4;

/// A resting spot a random 1.4 to 2.8 actor widths in from the edge.
fn random_spot(rng: &mut fastrand::Rng) -> f32 {
    SPOT_MIN + SPOT_SPAN * rng.f32()
}

/// Which body point a `PropAt` hangs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Anchor {
    Feet,
    Hand,
    /// The held item (`BodyAnchors::cup`).
    Item,
}

/// A prop placed relative to the actor: `dx` in actor widths toward the screen interior, `dy` in actor heights downward.
#[derive(Clone, Copy, Debug)]
struct PropAt {
    prop: Prop,
    anchor: Anchor,
    dx: f32,
    dy: f32,
}

impl PropAt {
    fn on(prop: Prop, anchor: Anchor) -> PropAt {
        PropAt { prop, anchor, dx: 0.0, dy: 0.0 }
    }

    fn shifted(self, dx: f32, dy: f32) -> PropAt {
        PropAt { dx, dy, ..self }
    }
}

/// One frame of a side-edge entrance before `SideScript` places it: `inward` actor widths from the work-area edge, `lift` actor heights above the floor
/// (negative = sunk behind the taskbar, above 1 = out of the top), `rotation` clockwise toward the interior.
#[derive(Clone, Debug)]
struct Look {
    inward: f32,
    lift: f32,
    pose: Pose,
    squash: f32,
    rotation: f32,
    expr: Option<Expression>,
    held: Option<HeldProp>,
    props: Vec<PropAt>,
    bursts: Vec<Particle>,
    /// Faces away from the interior (walking out).
    away: bool,
}

impl Look {
    fn at(inward: f32) -> Look {
        Look { inward, lift: 0.0, pose: Pose::Stand, squash: 1.0, rotation: 0.0, expr: None, held: None, props: Vec::new(), bursts: Vec::new(), away: false }
    }

    fn lifted(self, lift: f32) -> Look {
        Look { lift, ..self }
    }

    fn posed(self, pose: Pose) -> Look {
        Look { pose, ..self }
    }

    fn with(mut self, prop: PropAt) -> Look {
        self.props.push(prop);
        self
    }
}

/// The motion of one side-edge entrance, as pure functions of the seconds `t` into each phase; `SideScript` owns the lifecycle and the placement.
trait Choreo {
    fn timing(&self) -> Timing;
    /// Where she stands for Talk (and where `peek` must end), actor widths in from the edge.
    fn spot(&self) -> f32;
    fn enter(&mut self, t: f32) -> Look;
    fn peek(&mut self, t: f32) -> Look;
    /// `rest` is where she stood during Talk.
    fn exit(&mut self, t: f32, rest: f32) -> Look;
}

/// The Entrance state machine shared by the side-edge entrances: phase clock, react gestures, bubble anchor, clip and prop resolution.
struct SideScript<C: Choreo> {
    life: Lifecycle,
    side: Side,
    plan: C,
    rest: f32,
}

impl<C: Choreo> SideScript<C> {
    fn new(side: Side, plan: C) -> SideScript<C> {
        let rest = plan.spot();
        SideScript { life: Lifecycle::new(), side, plan, rest }
    }
}

impl<C: Choreo> Entrance for SideScript<C> {
    fn phase(&self) -> Phase {
        self.life.phase()
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        let timing = self.plan.timing();
        self.life.tick(dt, timing);
        let phase = self.life.phase();
        let t = self.life.t();
        let (w, h) = ctx.actor;
        let work = ctx.monitor.work;
        let look = match phase {
            Phase::Enter => self.plan.enter(t),
            Phase::Peek => self.plan.peek(t),
            Phase::Talk => Look::at(self.plan.spot()),
            Phase::React => {
                let beat = react_beat(self.life.outcome(), t);
                Look { pose: beat.pose.unwrap_or(Pose::Stand), squash: beat.squash, lift: beat.lift, ..Look::at(self.rest) }
            }
            Phase::Exit => self.plan.exit(t, self.rest),
            Phase::Done => self.plan.exit(timing.exit, self.rest),
        };
        if matches!(phase, Phase::Enter | Phase::Peek | Phase::Talk) {
            self.rest = look.inward;
        }
        let facing_in = self.side.flip_toward_inside(body_offset(ctx, Pose::Stand, |b| b.cup).x);
        let feet = PointF::new(self.side.feet_x(&work, look.inward, w), work.bottom - look.lift * h);
        let mut events = self.life.take_events();
        events.extend(look.bursts.iter().map(|p| EntranceEvent::Burst(*p)));
        let mut d = ActorDirective {
            pose: look.pose,
            expr: look.expr.and_then(|e| self.life.tease(e)),
            rotation: self.side.inward() * look.rotation,
            squash: look.squash,
            flip_x: facing_in != look.away,
            held: look.held,
            clip_in: Some(work),
            events,
            ..ActorDirective::at(feet)
        };
        if phase != Phase::Done {
            let anchors = (ctx.body)(d.pose, d.feet);
            for at in &look.props {
                let from = match at.anchor {
                    Anchor::Feet => d.feet,
                    Anchor::Hand => posed(anchors.hand, d.feet, d.flip_x, d.rotation),
                    Anchor::Item => posed(anchors.cup, d.feet, d.flip_x, d.rotation),
                };
                let spot = from.offset(self.side.inward() * at.dx * w, at.dy * h);
                let prop = match at.prop {
                    Prop::Rope { .. } => Prop::Rope { top: PointF::new(spot.x, work.top - 0.5 * h) },
                    other => other,
                };
                d.props.push(PropSpec { prop, at: spot });
            }
        }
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
mod testkit {
    use super::*;
    use crate::time::Date;

    /// Physical art box at 120 dpi (scale 1.25) for a 140 logical px tall Giọt.
    pub const ACTOR: (f32, f32) = (150.0, 175.0);
    pub const DT: f32 = 1.0 / 30.0;

    pub fn approx_body(_pose: Pose, feet: PointF) -> BodyAnchors {
        BodyAnchors::approx(feet, ACTOR)
    }

    /// A 1920x1080 monitor left of and below the primary's origin, so absolute-coordinate slips show up.
    pub fn monitor(taskbar: Edge, autohide: bool) -> MonitorInfo {
        let rect = RectF::new(-1920.0, 200.0, 0.0, 1280.0);
        let band = 60.0;
        let work = match (autohide, taskbar) {
            (true, _) => rect,
            (false, Edge::Bottom) => RectF { bottom: rect.bottom - band, ..rect },
            (false, Edge::Top) => RectF { top: rect.top + band, ..rect },
            (false, Edge::Left) => RectF { left: rect.left + band, ..rect },
            (false, Edge::Right) => RectF { right: rect.right - band, ..rect },
        };
        MonitorInfo { rect, work, dpi: 120, taskbar, taskbar_autohide: autohide }
    }

    pub fn all_monitors() -> Vec<MonitorInfo> {
        [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right]
            .into_iter()
            .flat_map(|e| [monitor(e, false), monitor(e, true)])
            .collect()
    }

    pub fn ten_am() -> LocalDateTime {
        LocalDateTime::at(Date::new(2026, 12, 14).expect("valid date"), TimeOfDay::hm(10, 0))
    }

    pub fn ctx<'a>(monitor: &'a MonitorInfo, body: &'a dyn Fn(Pose, PointF) -> BodyAnchors) -> EntranceCtx<'a> {
        EntranceCtx {
            monitor,
            scale: 1.25,
            actor: ACTOR,
            cursor: monitor.work.center(),
            now: ten_am(),
            mono_ms: 1_000_000,
            level: 4,
            foreground: None,
            windows: &[],
            tracked: None,
            platform: None,
            garden: None,
            body,
        }
    }

    pub struct Frame {
        pub phase: Phase,
        pub d: ActorDirective,
    }

    /// Frames until `stop` holds for the phase after an update, at most `max_s` seconds.
    pub fn run_until(e: &mut dyn Entrance, ctx: &EntranceCtx<'_>, max_s: f32, stop: impl Fn(Phase) -> bool) -> Vec<Frame> {
        let mut frames = Vec::new();
        for _ in 0..(max_s / DT).ceil() as usize {
            let d = e.update(ctx, DT);
            let phase = e.phase();
            frames.push(Frame { phase, d });
            if stop(phase) {
                break;
            }
        }
        frames
    }

    /// Enter until Talk, `talk_s` of Talk, then `reaction` and on until Done.
    pub fn full_run(e: &mut dyn Entrance, ctx: &EntranceCtx<'_>, talk_s: f32, reaction: Reaction) -> Vec<Frame> {
        let mut frames = run_until(e, ctx, 6.0, |p| p == Phase::Talk);
        frames.extend(run_until(e, ctx, talk_s, |_| false));
        e.react(reaction);
        frames.extend(run_until(e, ctx, 8.0, |p| p == Phase::Done));
        frames
    }

    pub fn seconds_in(frames: &[Frame], phase: Phase) -> f32 {
        frames.iter().filter(|f| f.phase == phase).count() as f32 * DT
    }

    pub fn inside_inclusive(r: &RectF, p: PointF) -> bool {
        p.x >= r.left - 0.01 && p.x <= r.right + 0.01 && p.y >= r.top - 0.01 && p.y <= r.bottom + 0.01
    }

    /// Unrotated art box of the actor standing at `feet`.
    pub fn art_box(feet: PointF) -> RectF {
        RectF::new(feet.x - ACTOR.0 * 0.5, feet.y - ACTOR.1, feet.x + ACTOR.0 * 0.5, feet.y)
    }

    pub fn hearts(frames: &[Frame]) -> usize {
        frames.iter().flat_map(|f| &f.d.events).filter(|e| **e == EntranceEvent::Burst(Particle::Heart)).count()
    }

    /// Review sheet of one entrance: six frames of a full run (Enter three times, Peek, Talk, Exit) drawn with the code-drawn Giọt, the
    /// directive's props and `clip_in`, written as `entrance_<name>.png` when `GIOT_SHEET_DIR` is set.
    pub fn save_sheet(name: &str, id: EntranceId) {
        use crate::character::expression::params;
        use crate::character::giot::GiotCharacter;
        use crate::character::{Character, DrawParams};
        use tiny_skia::{Pixmap, PixmapPaint, Transform};

        const SHOT_SCALE: f32 = 0.3;
        const COLS: u32 = 3;
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut e = create(id, &c, &mut fastrand::Rng::with_seed(3));
        let frames = full_run(e.as_mut(), &c, 0.3, Reaction::Drank);
        let of = |phase: Phase| -> Vec<&Frame> { frames.iter().filter(|f| f.phase == phase).collect() };
        fn at<'a>(list: &[&'a Frame], q: f32) -> &'a Frame {
            list[((list.len() - 1) as f32 * q) as usize]
        }
        let (enter, peek, talk, exit) = (of(Phase::Enter), of(Phase::Peek), of(Phase::Talk), of(Phase::Exit));
        let shots = [at(&enter, 0.2), at(&enter, 0.55), at(&enter, 1.0), at(&peek, 0.5), at(&talk, 0.0), at(&exit, 0.5)];
        let (w, h) = (m.work.width(), m.work.height());
        let (cw, ch) = ((w * SHOT_SCALE) as u32, (h * SHOT_SCALE) as u32);
        let rows = (shots.len() as u32).div_ceil(COLS);
        let mut sheet = Pixmap::new(cw * COLS, ch * rows).expect("sheet");
        sheet.fill(tiny_skia::Color::from_rgba8(236, 241, 245, 255));
        let giot = GiotCharacter::new();
        for (i, f) in shots.iter().enumerate() {
            let mut shot = Pixmap::new(w as u32, h as u32).expect("shot");
            let origin = PointF::new(m.work.left, m.work.top);
            let feet = f.d.feet.offset(-origin.x, -origin.y);
            let p = DrawParams {
                pose: f.d.pose,
                expr: params(f.d.expr.unwrap_or(Expression::Happy)),
                t: i as f32 * 0.4,
                look: PointF::new(0.3, -0.1),
                blink: 0.0,
                squash: f.d.squash,
                rotation: f.d.rotation,
                flip_x: f.d.flip_x,
                plumpness: 1.0,
                accessories: &[],
                held: f.d.held,
                tint: None,
                dissolve: 0.0,
                scale: c.scale,
                talking: false,
                leaving: false,
                alive: crate::alive::AliveFrame::NEUTRAL,
            };
            giot.draw(&mut shot.as_mut(), feet, &p);
            for spec in &f.d.props {
                crate::render::props::draw(&mut shot.as_mut(), spec, origin, c.scale);
            }
            if let Some(keep) = f.d.clip_in {
                crate::render::clip_layer(&mut shot.as_mut(), Some(keep.translate(-origin.x, -origin.y)), None);
            }
            let (x, y) = ((i as u32 % COLS) * cw, (i as u32 / COLS) * ch);
            sheet.draw_pixmap(x as i32, y as i32, shot.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..PixmapPaint::default() }, Transform::from_scale(SHOT_SCALE, SHOT_SCALE), None);
        }
        crate::render::save_png_sheet(&sheet, name).expect("sheet written");
    }
}

#[cfg(test)]
mod tests {
    use super::testkit::*;
    use super::*;
    use crate::time::Date;

    const MINE: [EntranceId; 19] = [
        EntranceId::RollIn,
        EntranceId::DripDown,
        EntranceId::BubbleFloat,
        EntranceId::PaperBoat,
        EntranceId::TumbleIn,
        EntranceId::SnailRide,
        EntranceId::CannonPop,
        EntranceId::KiteGlide,
        EntranceId::PeekSide,
        EntranceId::RiseTaskbar,
        EntranceId::HangRope,
        EntranceId::WaveCorner,
        EntranceId::SitTaskbar,
        EntranceId::BounceIn,
        EntranceId::Teleport,
        EntranceId::BalloonDescent,
        EntranceId::EdgeSlide,
        EntranceId::VineSwing,
        EntranceId::CloudBeam,
    ];

    fn av(level: u8, hm: (u16, u16), fg: bool, platform: bool) -> Availability {
        let now = LocalDateTime::at(Date::new(2026, 12, 14).expect("valid date"), TimeOfDay::hm(hm.0, hm.1));
        Availability { level, now, has_foreground_window: fg, has_platform: platform }
    }

    fn ids(v: &[EntranceId]) -> Vec<&'static str> {
        let mut names: Vec<&str> = v.iter().map(|e| e.as_str()).collect();
        names.sort_unstable();
        names
    }

    #[test]
    fn unlock_levels_match_spec() {
        let at = |l: u8| EntranceId::ALL.into_iter().filter(|e| e.min_level() <= l).count();
        assert_eq!((at(1), at(2), at(3), at(4)), (6, 16, 24, 24));
        assert_eq!(EntranceId::parse("window_ride").map(EntranceId::min_level), Some(3));
    }

    #[test]
    fn availability_is_gated_per_level() {
        let all = EntranceSel::All;
        assert_eq!(ids(&available(&av(1, (14, 0), true, true), &all)), ["bounce_in", "bubble_float", "drip_down", "peek_side", "roll_in", "shy"]);
        assert_eq!(
            ids(&available(&av(2, (14, 0), true, true), &all)),
            [
                "balloon_descent",
                "bounce_in",
                "bubble_float",
                "doze",
                "drip_down",
                "edge_slide",
                "paper_boat",
                "peek_side",
                "rise_taskbar",
                "roll_in",
                "shy",
                "sit_taskbar",
                "snail_ride",
                "teleport",
                "tumble_in",
                "wave_corner"
            ]
        );
        assert_eq!(available(&av(3, (14, 0), true, true), &all).len(), 24);
        assert_eq!(available(&av(4, (10, 0), true, true), &all).len(), 23);
        assert!(available(&av(0, (14, 0), true, true), &all).is_empty());
    }

    #[test]
    fn doze_only_between_1330_and_1500() {
        let has_doze = |hm| available(&av(2, hm, false, false), &EntranceSel::All).contains(&EntranceId::Doze);
        assert!(!has_doze((13, 29)));
        assert!(has_doze((13, 30)));
        assert!(has_doze((14, 59)));
        assert!(!has_doze((15, 0)));
        assert!(!has_doze((9, 0)));
        assert!(!available(&av(1, (14, 0), false, false), &EntranceSel::All).contains(&EntranceId::Doze));
    }

    #[test]
    fn window_entrances_need_their_window() {
        let at3 = |fg, platform| available(&av(3, (10, 0), fg, platform), &EntranceSel::All);
        assert!(!at3(false, true).contains(&EntranceId::WindowEdge));
        assert!(at3(true, false).contains(&EntranceId::WindowEdge));
        assert!(!at3(true, false).contains(&EntranceId::WindowRide));
        assert!(at3(false, true).contains(&EntranceId::WindowRide));
    }

    #[test]
    fn config_selection_filters_and_falls_back_when_empty() {
        let list = EntranceSel::List(vec![EntranceId::HangRope, EntranceId::PeekSide, EntranceId::Doze]);
        assert_eq!(ids(&available(&av(3, (10, 0), true, true), &list)), ["hang_rope", "peek_side"]);
        assert_eq!(ids(&available(&av(3, (14, 0), true, true), &list)), ["doze", "hang_rope", "peek_side"]);
        let locked_only = EntranceSel::List(vec![EntranceId::WindowRide]);
        assert_eq!(ids(&available(&av(1, (10, 0), true, true), &locked_only)), ["bounce_in", "bubble_float", "drip_down", "peek_side", "roll_in", "shy"]);
    }

    #[test]
    fn pick_never_repeats_the_last_entrance() {
        let mut rng = fastrand::Rng::with_seed(7);
        let pool = available(&av(3, (14, 0), true, true), &EntranceSel::All);
        let mut last = None;
        for _ in 0..2_000 {
            let next = pick(&pool, last, &mut rng);
            assert!(next.is_some());
            assert_ne!(next, last);
            last = next;
        }
        let pair = [EntranceId::PeekSide, EntranceId::Shy];
        for _ in 0..200 {
            assert_eq!(pick(&pair, Some(EntranceId::Shy), &mut rng), Some(EntranceId::PeekSide));
        }
    }

    #[test]
    fn pick_repeats_only_when_it_is_the_only_option() {
        let mut rng = fastrand::Rng::with_seed(1);
        assert_eq!(pick(&[EntranceId::Shy], Some(EntranceId::Shy), &mut rng), Some(EntranceId::Shy));
        assert_eq!(pick(&[], Some(EntranceId::Shy), &mut rng), None);
        assert_eq!(pick(&[], None, &mut rng), None);
    }

    #[test]
    fn pick_follows_the_weights() {
        let mut rng = fastrand::Rng::with_seed(42);
        let pool = [EntranceId::Doze, EntranceId::PeekSide, EntranceId::Shy];
        let n = 20_000;
        let mut counts = [0u32; 3];
        for _ in 0..n {
            let id = pick(&pool, None, &mut rng);
            if let Some(i) = pool.iter().position(|p| Some(*p) == id) {
                counts[i] += 1;
            }
        }
        let total: u32 = pool.iter().map(|&id| weight(id)).sum();
        for (i, &id) in pool.iter().enumerate() {
            let expected = weight(id) as f32 / total as f32;
            let got = counts[i] as f32 / n as f32;
            assert!((got - expected).abs() < 0.02, "{id:?}: {got} vs {expected}");
        }
        assert!(counts[0] > counts[1] && counts[1] > counts[2]);
    }

    #[test]
    fn registry_builds_each_scripted_entrance_at_enter() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        let mut rng = fastrand::Rng::with_seed(3);
        for id in MINE {
            assert_eq!(create(id, &c, &mut rng).phase(), Phase::Enter, "{id:?}");
        }
    }

    #[test]
    fn every_scripted_entrance_reaches_talk_then_done_within_contract_times() {
        for m in all_monitors() {
            let c = ctx(&m, &approx_body);
            for seed in 0..6 {
                for id in MINE {
                    let mut rng = fastrand::Rng::with_seed(seed);
                    let mut e = create(id, &c, &mut rng);
                    let frames = full_run(e.as_mut(), &c, 2.0, Reaction::Drank);
                    let order: Vec<Phase> = frames.iter().map(|f| f.phase).fold(Vec::new(), |mut v, p| {
                        if v.last() != Some(&p) {
                            v.push(p);
                        }
                        v
                    });
                    assert_eq!(order, [Phase::Enter, Phase::Peek, Phase::Talk, Phase::React, Phase::Exit, Phase::Done], "{id:?}");
                    assert!(seconds_in(&frames, Phase::Enter) <= 1.5 + DT, "{id:?} enter");
                    assert!(seconds_in(&frames, Phase::Peek) <= 2.5 + DT, "{id:?} peek");
                    assert!(seconds_in(&frames, Phase::Exit) <= 1.2 + DT, "{id:?} exit");
                    assert_eq!(hearts(&frames), 1, "{id:?}");
                    for f in &frames {
                        assert_eq!(f.d.bubble_anchor.is_some(), matches!(f.phase, Phase::Talk | Phase::React), "{id:?} {:?}", f.phase);
                        assert_eq!(f.d.request, FrameRequest::default());
                    }
                }
            }
        }
    }

    /// Seconds spent in Enter, Peek, Talk, React and Exit with frames of `dt`, plus the feet at the first Talk frame.
    fn phase_seconds(id: EntranceId, c: &EntranceCtx<'_>, dt: f32) -> ([f32; 5], PointF) {
        let mut e = create(id, c, &mut fastrand::Rng::with_seed(4));
        let mut secs = [0.0f32; 5];
        let mut talk_feet = None;
        let mut talk_s = 0.0;
        for _ in 0..(40.0 / dt) as usize {
            let d = e.update(c, dt);
            let slot = match e.phase() {
                Phase::Enter => 0,
                Phase::Peek => 1,
                Phase::Talk => {
                    talk_feet.get_or_insert(d.feet);
                    talk_s += dt;
                    if talk_s >= 1.0 {
                        e.react(Reaction::Drank);
                    }
                    2
                }
                Phase::React => 3,
                Phase::Exit => 4,
                Phase::Done => break,
            };
            secs[slot] += dt;
        }
        (secs, talk_feet.expect("reaches Talk"))
    }

    #[test]
    fn phase_times_and_resting_spot_do_not_depend_on_the_frame_rate() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        for id in MINE {
            let (reference, rest) = phase_seconds(id, &c, 1.0 / 100.0);
            for fps in [30.0, 60.0] {
                let (secs, feet) = phase_seconds(id, &c, 1.0 / fps);
                for (i, (a, b)) in secs.iter().zip(&reference).enumerate() {
                    assert!((a - b).abs() <= 1.0 / fps + 0.011, "{id:?} {fps} fps: phase {i} lasts {a} s vs {b} s at 100 fps");
                }
                let still_at_talk = !matches!(id, EntranceId::HangRope | EntranceId::PeekSide | EntranceId::SitTaskbar | EntranceId::WaveCorner | EntranceId::RiseTaskbar);
                assert!(!still_at_talk || feet.dist(rest) < 0.5, "{id:?} {fps} fps: rests at {feet:?} vs {rest:?}");
            }
        }
    }

    #[test]
    fn feet_stay_inside_the_monitor_outside_enter_and_exit() {
        for m in all_monitors() {
            let c = ctx(&m, &approx_body);
            for seed in 0..8 {
                for id in MINE {
                    for reaction in [Reaction::Drank, Reaction::Later, Reaction::Ignored, Reaction::TalkDone] {
                        let mut rng = fastrand::Rng::with_seed(seed);
                        let mut e = create(id, &c, &mut rng);
                        for f in full_run(e.as_mut(), &c, 1.0, reaction) {
                            if matches!(f.phase, Phase::Peek | Phase::Talk | Phase::React) {
                                assert!(inside_inclusive(&m.rect, f.d.feet), "{id:?} {:?} {:?} on {:?}", f.phase, f.d.feet, m.taskbar);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn talk_has_no_timeout_and_only_ending_reactions_end_it() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        for id in MINE {
            let mut e = create(id, &c, &mut fastrand::Rng::with_seed(9));
            run_until(e.as_mut(), &c, 6.0, |p| p == Phase::Talk);
            e.react(Reaction::Clicked(Region::Body));
            e.react(Reaction::HandTouched { elapsed_ms: 300 });
            let frames = run_until(e.as_mut(), &c, 60.0, |_| false);
            assert!(frames.iter().all(|f| f.phase == Phase::Talk), "{id:?}");
            e.react(Reaction::Later);
            assert_eq!(e.phase(), Phase::React);
            e.react(Reaction::Drank);
            assert_eq!(hearts(&run_until(e.as_mut(), &c, 8.0, |p| p == Phase::Done)), 0, "{id:?}: a second reaction is ignored");
        }
    }

    #[test]
    fn leave_exits_and_grab_ends_at_once() {
        let m = monitor(Edge::Left, false);
        let c = ctx(&m, &approx_body);
        for id in MINE {
            let mut e = create(id, &c, &mut fastrand::Rng::with_seed(5));
            run_until(e.as_mut(), &c, 6.0, |p| p == Phase::Peek);
            e.react(Reaction::Leave);
            assert_eq!(e.phase(), Phase::Exit);
            let frames = run_until(e.as_mut(), &c, 3.0, |p| p == Phase::Done);
            assert_eq!(frames.last().map(|f| f.phase), Some(Phase::Done));
            assert!(seconds_in(&frames, Phase::Exit) <= 1.2 + DT);
            assert_eq!(hearts(&frames), 0);

            let mut e = create(id, &c, &mut fastrand::Rng::with_seed(5));
            run_until(e.as_mut(), &c, 6.0, |p| p == Phase::Talk);
            e.react(Reaction::Grabbed);
            assert_eq!(e.phase(), Phase::Done);
        }
    }

    #[test]
    fn a_drink_during_the_tease_still_bursts_hearts_and_leaves() {
        let m = monitor(Edge::Bottom, false);
        let c = ctx(&m, &approx_body);
        for id in MINE {
            let mut e = create(id, &c, &mut fastrand::Rng::with_seed(2));
            let mut frames = run_until(e.as_mut(), &c, 0.5, |_| false);
            e.react(Reaction::Drank);
            assert_eq!(e.phase(), Phase::React);
            frames.extend(run_until(e.as_mut(), &c, 8.0, |p| p == Phase::Done));
            assert_eq!(hearts(&frames), 1, "{id:?}");
            assert!(frames.iter().all(|f| f.phase != Phase::Talk), "{id:?}");
            assert_eq!(e.phase(), Phase::Done);
        }
    }

    #[test]
    fn a_click_lets_the_emotion_expression_show_through_the_tease() {
        let mut life = Lifecycle::new();
        assert_eq!(life.tease(Expression::Curious), Some(Expression::Curious));
        life.react(Reaction::Clicked(Region::Head));
        assert_eq!(life.tease(Expression::Curious), None);
        life.tick(REACTION_HOLD_MS as f32 / 1000.0 + 0.01, Timing { enter: 10.0, peek: 10.0, exit: 1.0 });
        assert_eq!(life.tease(Expression::Curious), Some(Expression::Curious));
        assert_eq!(life.phase(), Phase::Enter);
    }

    #[test]
    fn lifecycle_rolls_overflow_into_the_next_phase() {
        let mut life = Lifecycle::new();
        let timing = Timing { enter: 0.5, peek: 0.5, exit: 0.5 };
        life.tick(0.7, timing);
        assert_eq!(life.phase(), Phase::Peek);
        assert!((life.t() - 0.2).abs() < 1e-5);
        life.tick(5.0, timing);
        assert_eq!(life.phase(), Phase::Talk);
        life.tick(-1.0, timing);
        assert_eq!(life.phase(), Phase::Talk);
    }

    #[test]
    fn posed_points_follow_flip_and_rotation() {
        let feet = PointF::new(100.0, 100.0);
        let hand = PointF::new(110.0, 80.0);
        let flipped = posed(hand, feet, true, 0.0);
        assert!((flipped.x - 90.0).abs() < 1e-4 && (flipped.y - 80.0).abs() < 1e-4);
        let head = posed(PointF::new(100.0, 0.0), feet, false, FRAC_PI_2);
        assert!((head.x - 200.0).abs() < 1e-3 && (head.y - 100.0).abs() < 1e-3, "clockwise turns up into right");
    }

    #[test]
    fn taskbar_edge_points_up_away_from_the_taskbar() {
        for m in all_monitors() {
            let edge = TaskbarEdge::of(&m);
            let inside = edge.at(0.0, 10.0);
            let behind = edge.at(0.0, -10.0);
            assert!(m.work.contains(inside), "{:?}", m.taskbar);
            assert!(!m.work.contains(behind), "{:?}", m.taskbar);
            let end = edge.at(edge.half_len, 0.0);
            assert!(inside_inclusive(&m.work, end) && inside_inclusive(&m.work, edge.at(-edge.half_len, 0.0)));
            let head = posed(PointF::new(0.0, -1.0), PointF::default(), false, edge.rotation);
            assert!((head.x - edge.up.x).abs() < 1e-5 && (head.y - edge.up.y).abs() < 1e-5);
        }
    }
}
