//! Random events: short scripted moments (<= `EVENT_MAX_MS`, silent or one line) Giọt plays at an ambient slot. Each kind is one file holding a `Script` (a pure function of the seconds since it began)
//! that `Event` runs as an `Entrance` (phases Enter, Peek, Exit, Done: an event never waits on a bubble), so kinds can be added without touching `activity`.
//! One table (`TABLE`) holds every kind's level gate, season gate, needs and weight; `pick` is the only reader. Contract: docs/arch/architecture.md § Random events.

pub mod balloon_float;
pub mod bird_on_head;
pub mod butterfly_chase;
pub mod dance_notes;
pub mod fishing;
pub mod juggle;
pub mod kite;
pub mod leaves;
pub mod li_xi;
pub mod meditate;
pub mod paper_plane;
pub mod peekaboo;
pub mod rain_umbrella;
pub mod read_book;
pub mod selfie;
pub mod shooting_star;
pub mod skateboard;
pub mod slurp;
pub mod sneeze;
pub mod snowman;
pub mod soap_bubbles;
pub mod sunbathe;
pub mod tightrope;
pub mod trip_fall;

use crate::anim::{ease_out_back, progress};
use crate::bubble::BubbleStyle;
use crate::character::expression::{Expression, Particle};
use crate::character::{BodyAnchors, Pose};
use crate::dialogue::Ctx;
use crate::entrance::{ActorDirective, Entrance, EntranceCtx, EntranceEvent, Phase, Reaction};
use crate::geom::{PointF, RectF};
use crate::seasonal::{self, SeasonFlags, YearSeason};
use crate::time::Date;
use crate::tuning::EVENT_MAX_MS;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    ButterflyChase,
    SoapBubbles,
    PaperPlane,
    Juggle,
    DanceNotes,
    Skateboard,
    Fishing,
    RainUmbrella,
    Sneeze,
    ReadBook,
    Meditate,
    BalloonFloat,
    Tightrope,
    BirdOnHead,
    Selfie,
    Slurp,
    TripFall,
    Peekaboo,
    ShootingStar,
    Kite,
    Sunbathe,
    Leaves,
    Snowman,
    LiXi,
}

impl EventKind {
    pub const ALL: [EventKind; 24] = [EventKind::ButterflyChase, EventKind::SoapBubbles, EventKind::PaperPlane, EventKind::Juggle, EventKind::DanceNotes, EventKind::Skateboard, EventKind::Fishing, EventKind::RainUmbrella, EventKind::Sneeze, EventKind::ReadBook, EventKind::Meditate, EventKind::BalloonFloat, EventKind::Tightrope, EventKind::BirdOnHead, EventKind::Selfie, EventKind::Slurp, EventKind::TripFall, EventKind::Peekaboo, EventKind::ShootingStar, EventKind::Kite, EventKind::Sunbathe, EventKind::Leaves, EventKind::Snowman, EventKind::LiXi];

    /// The serde name, the `event` dialogue filter and `--demo-event <id>`.
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::ButterflyChase => "butterfly_chase",
            EventKind::SoapBubbles => "soap_bubbles",
            EventKind::PaperPlane => "paper_plane",
            EventKind::Juggle => "juggle",
            EventKind::DanceNotes => "dance_notes",
            EventKind::Skateboard => "skateboard",
            EventKind::Fishing => "fishing",
            EventKind::RainUmbrella => "rain_umbrella",
            EventKind::Sneeze => "sneeze",
            EventKind::ReadBook => "read_book",
            EventKind::Meditate => "meditate",
            EventKind::BalloonFloat => "balloon_float",
            EventKind::Tightrope => "tightrope",
            EventKind::BirdOnHead => "bird_on_head",
            EventKind::Selfie => "selfie",
            EventKind::Slurp => "slurp",
            EventKind::TripFall => "trip_fall",
            EventKind::Peekaboo => "peekaboo",
            EventKind::ShootingStar => "shooting_star",
            EventKind::Kite => "kite",
            EventKind::Sunbathe => "sunbathe",
            EventKind::Leaves => "leaves",
            EventKind::Snowman => "snowman",
            EventKind::LiXi => "li_xi",
        }
    }

    pub fn parse(s: &str) -> Option<EventKind> {
        EventKind::ALL.into_iter().find(|e| e.as_str() == s)
    }

    /// What the event is, for logs and the demo list.
    pub fn name_vi(self) -> &'static str {
        match self {
            EventKind::ButterflyChase => "Đuổi bướm",
            EventKind::SoapBubbles => "Thổi bong bóng xà phòng",
            EventKind::PaperPlane => "Phi máy bay giấy",
            EventKind::Juggle => "Tung hứng giọt nước",
            EventKind::DanceNotes => "Nhảy theo nhạc",
            EventKind::Skateboard => "Trượt ván dọc thanh taskbar",
            EventKind::Fishing => "Câu cá bên mép taskbar",
            EventKind::RainUmbrella => "Mưa riêng dưới ô",
            EventKind::Sneeze => "Hắt xì",
            EventKind::ReadBook => "Đọc sách",
            EventKind::Meditate => "Thiền lơ lửng",
            EventKind::BalloonFloat => "Bay lên theo bóng bay",
            EventKind::Tightrope => "Đi trên dây trên đầu cửa sổ",
            EventKind::BirdOnHead => "Chim đậu trên đầu",
            EventKind::Selfie => "Chụp ảnh tự sướng cùng con trỏ",
            EventKind::Slurp => "Hút ống hút",
            EventKind::TripFall => "Vấp ngã úp mặt",
            EventKind::Peekaboo => "Ú òa ba góc màn hình",
            EventKind::ShootingStar => "Sao băng",
            EventKind::Kite => "Thả diều",
            EventKind::Sunbathe => "Tắm nắng",
            EventKind::Leaves => "Rượt lá mùa thu",
            EventKind::Snowman => "Đắp người tuyết",
            EventKind::LiXi => "Lì xì ngày Tết",
        }
    }

    pub fn spec(self) -> &'static EventSpec {
        TABLE.iter().find(|s| s.kind == self).unwrap_or(&TABLE[0])
    }
}

/// When in the year a kind may play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeasonGate {
    Any,
    Spring,
    Summer,
    Autumn,
    Winter,
    /// Tết week (`SeasonFlags::tet`).
    Tet,
}

impl SeasonGate {
    pub fn allows(self, date: Date, flags: SeasonFlags) -> bool {
        match self {
            SeasonGate::Any => true,
            SeasonGate::Tet => flags.tet,
            SeasonGate::Spring => seasonal::year_season(date) == YearSeason::Spring,
            SeasonGate::Summer => seasonal::year_season(date) == YearSeason::Summer,
            SeasonGate::Autumn => seasonal::year_season(date) == YearSeason::Autumn,
            SeasonGate::Winter => seasonal::year_season(date) == YearSeason::Winter,
        }
    }
}

/// What the stage must offer for the event to make sense.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    None,
    /// A window top (`EntranceCtx::platform`).
    Platform,
    /// A real taskbar edge to stand or roll along (`MonitorInfo::taskbar`; not an auto-hidden one).
    Taskbar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventSpec {
    pub kind: EventKind,
    /// Relationship level that unlocks it: gentle kinds from 1, more from 2 and 3.
    pub min_level: u8,
    /// Relative weight in the pick, in the same pool as the L3 activities (`ambient::weight`).
    pub weight: u32,
    pub season: SeasonGate,
    pub needs: Needs,
}

/// The one table: level gate, season gate, needs and weight per kind, in `EventKind::ALL` order.
pub const TABLE: [EventSpec; 24] = [
    EventSpec { kind: EventKind::ButterflyChase, min_level: 1, weight: 3, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::SoapBubbles, min_level: 1, weight: 3, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::PaperPlane, min_level: 1, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::Juggle, min_level: 2, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::DanceNotes, min_level: 1, weight: 3, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::Skateboard, min_level: 3, weight: 2, season: SeasonGate::Any, needs: Needs::Taskbar },
    EventSpec { kind: EventKind::Fishing, min_level: 2, weight: 2, season: SeasonGate::Any, needs: Needs::Taskbar },
    EventSpec { kind: EventKind::RainUmbrella, min_level: 1, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::Sneeze, min_level: 1, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::ReadBook, min_level: 2, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::Meditate, min_level: 2, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::BalloonFloat, min_level: 2, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::Tightrope, min_level: 3, weight: 2, season: SeasonGate::Any, needs: Needs::Platform },
    EventSpec { kind: EventKind::BirdOnHead, min_level: 1, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::Selfie, min_level: 2, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::Slurp, min_level: 1, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::TripFall, min_level: 2, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::Peekaboo, min_level: 2, weight: 2, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::ShootingStar, min_level: 1, weight: 1, season: SeasonGate::Any, needs: Needs::None },
    EventSpec { kind: EventKind::Kite, min_level: 1, weight: 4, season: SeasonGate::Spring, needs: Needs::None },
    EventSpec { kind: EventKind::Sunbathe, min_level: 1, weight: 4, season: SeasonGate::Summer, needs: Needs::None },
    EventSpec { kind: EventKind::Leaves, min_level: 1, weight: 4, season: SeasonGate::Autumn, needs: Needs::None },
    EventSpec { kind: EventKind::Snowman, min_level: 1, weight: 4, season: SeasonGate::Winter, needs: Needs::None },
    EventSpec { kind: EventKind::LiXi, min_level: 1, weight: 6, season: SeasonGate::Tet, needs: Needs::None },
];

/// What `pick` filters on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EventGate {
    pub level: u8,
    pub date: Date,
    pub season: SeasonFlags,
    pub has_platform: bool,
    pub has_taskbar: bool,
}

/// Kinds allowed by level, season and needs right now.
pub fn available(gate: &EventGate) -> Vec<EventKind> {
    TABLE
        .iter()
        .filter(|s| s.min_level <= gate.level && s.season.allows(gate.date, gate.season))
        .filter(|s| match s.needs {
            Needs::None => true,
            Needs::Platform => gate.has_platform,
            Needs::Taskbar => gate.has_taskbar,
        })
        .map(|s| s.kind)
        .collect()
}

/// Weighted random among `available`, never repeating `last` unless it is the only one; `None` when nothing is allowed.
pub fn pick(gate: &EventGate, last: Option<EventKind>, rng: &mut fastrand::Rng) -> Option<EventKind> {
    let all = available(gate);
    let fresh: Vec<EventKind> = all.iter().copied().filter(|k| Some(*k) != last).collect();
    let pool = if fresh.is_empty() { all } else { fresh };
    let total: u32 = pool.iter().map(|k| k.spec().weight).sum();
    if total == 0 {
        return None;
    }
    let mut roll = rng.u32(0..total);
    pool.into_iter().find(|k| match roll.checked_sub(k.spec().weight) {
        Some(rest) => {
            roll = rest;
            false
        }
        None => true,
    })
}

/// Registry: builds the state machine for `kind` positioned for `ctx`.
pub fn create(kind: EventKind, ctx: &EntranceCtx<'_>, rng: &mut fastrand::Rng) -> Box<dyn Entrance> {
    match kind {
        EventKind::ButterflyChase => Box::new(butterfly_chase::ButterflyChase::new(ctx, rng)),
        EventKind::SoapBubbles => Box::new(soap_bubbles::SoapBubbles::new(ctx, rng)),
        EventKind::PaperPlane => Box::new(paper_plane::PaperPlane::new(ctx, rng)),
        EventKind::Juggle => Box::new(juggle::Juggle::new(ctx, rng)),
        EventKind::DanceNotes => Box::new(dance_notes::DanceNotes::new(ctx, rng)),
        EventKind::Skateboard => Box::new(skateboard::Skateboard::new(ctx, rng)),
        EventKind::Fishing => Box::new(fishing::Fishing::new(ctx, rng)),
        EventKind::RainUmbrella => Box::new(rain_umbrella::RainUmbrella::new(ctx, rng)),
        EventKind::Sneeze => Box::new(sneeze::Sneeze::new(ctx, rng)),
        EventKind::ReadBook => Box::new(read_book::ReadBook::new(ctx, rng)),
        EventKind::Meditate => Box::new(meditate::Meditate::new(ctx, rng)),
        EventKind::BalloonFloat => Box::new(balloon_float::BalloonFloat::new(ctx, rng)),
        EventKind::Tightrope => Box::new(tightrope::Tightrope::new(ctx, rng)),
        EventKind::BirdOnHead => Box::new(bird_on_head::BirdOnHead::new(ctx, rng)),
        EventKind::Selfie => Box::new(selfie::Selfie::new(ctx, rng)),
        EventKind::Slurp => Box::new(slurp::Slurp::new(ctx, rng)),
        EventKind::TripFall => Box::new(trip_fall::TripFall::new(ctx, rng)),
        EventKind::Peekaboo => Box::new(peekaboo::Peekaboo::new(ctx, rng)),
        EventKind::ShootingStar => Box::new(shooting_star::ShootingStar::new(ctx, rng)),
        EventKind::Kite => Box::new(kite::Kite::new(ctx, rng)),
        EventKind::Sunbathe => Box::new(sunbathe::Sunbathe::new(ctx, rng)),
        EventKind::Leaves => Box::new(leaves::Leaves::new(ctx, rng)),
        EventKind::Snowman => Box::new(snowman::Snowman::new(ctx, rng)),
        EventKind::LiXi => Box::new(li_xi::LiXi::new(ctx, rng)),
    }
}

/// Seconds of the shared rise from, and sink behind, the surface line a script stands on.
pub const POP_S: f32 = 0.6;
/// A script is at most this long: the cap minus a second of headroom for a slow frame.
pub const MAX_LENGTH_S: f32 = EVENT_MAX_MS as f32 / 1000.0 - 1.0;
/// Depth below the surface line, in actor heights, at which nothing shows.
const HIDE_DEPTH: f32 = 1.3;
const STRIDE_LOGICAL: f32 = 48.0;
/// Fraction of the actor width kept between the feet and the work-area edge.
const LANE_PAD: f32 = 0.7;

/// The monitor facts a script needs, copied once so `look` stays a pure function of time.
#[derive(Clone, Copy, Debug)]
pub struct Stage {
    pub work: RectF,
    pub rect: RectF,
    pub actor: (f32, f32),
    pub scale: f32,
}

impl Stage {
    pub fn new(ctx: &EntranceCtx<'_>) -> Stage {
        Stage { work: ctx.monitor.work, rect: ctx.monitor.rect, actor: ctx.actor, scale: ctx.scale.max(0.1) }
    }

    /// The floor line: the bottom of the work area.
    pub fn floor(&self) -> f32 {
        self.work.bottom
    }

    /// Feet x range that keeps the whole actor inside the work area (one point on a narrow screen).
    pub fn lane(&self) -> (f32, f32) {
        let pad = LANE_PAD * self.actor.0;
        let (lo, hi) = (self.work.left + pad, self.work.right - pad);
        if lo <= hi {
            (lo, hi)
        } else {
            let c = self.work.center().x;
            (c, c)
        }
    }

    pub fn clamp_x(&self, x: f32) -> f32 {
        let (lo, hi) = self.lane();
        x.clamp(lo, hi)
    }

    pub fn lane_x(&self, rng: &mut fastrand::Rng) -> f32 {
        let (lo, hi) = self.lane();
        lo + (hi - lo) * rng.f32()
    }

    /// -1 or +1: the direction with more room to the work-area edge.
    pub fn toward_room(&self, x: f32) -> f32 {
        if x - self.work.left > self.work.right - x {
            -1.0
        } else {
            1.0
        }
    }

    /// `Pose::Walk` for `dist` px travelled in total.
    pub fn walk(&self, dist: f32) -> Pose {
        Pose::Walk { phase: (dist.abs() / (STRIDE_LOGICAL * self.scale)).fract() }
    }

    /// `Pose::Run` for `dist` px travelled in total.
    pub fn run(&self, dist: f32) -> Pose {
        Pose::Run { phase: (dist.abs() / (STRIDE_LOGICAL * self.scale)).fract() }
    }
}

/// One frame of a script's clock plus what it may read.
pub struct Moment<'a, 'c> {
    /// Seconds since the event began.
    pub t: f32,
    pub ctx: &'a EntranceCtx<'c>,
    pub stage: &'a Stage,
}

impl Moment<'_, '_> {
    /// Body anchors for `pose` standing at `feet`, mirrored when `flip` faces the actor left.
    pub fn anchors(&self, pose: Pose, feet: PointF, flip: bool) -> BodyAnchors {
        let a = (self.ctx.body)(pose, feet);
        if !flip {
            return a;
        }
        let mirror = |p: PointF| PointF::new(2.0 * feet.x - p.x, p.y);
        BodyAnchors { head_top: mirror(a.head_top), eyes: mirror(a.eyes), hand: mirror(a.hand), cup: mirror(a.cup), neck: mirror(a.neck), ..a }
    }
}

/// A one-shot the runner fires when a script's clock passes its time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// The event's one `EventSay` line.
    Say,
    Burst(Particle),
}

/// A pose, expression and flip with nothing else set.
pub fn actor(feet: PointF, pose: Pose, expr: Expression, flip_x: bool) -> ActorDirective {
    ActorDirective { pose, expr: Some(expr), flip_x, ..ActorDirective::at(feet) }
}

/// One event: where Giọt and the props are at second `m.t`. Never reads a clock.
pub trait Script {
    /// Total seconds, at most `MAX_LENGTH_S`; Enter is the first `enter()` of it, Exit the last `exit()`.
    fn length(&self) -> f32;

    fn enter(&self) -> f32 {
        POP_S
    }

    fn exit(&self) -> f32 {
        POP_S
    }

    /// Whether the runner rises Giọt from behind her surface line during Enter and sinks her during Exit. A script that makes its own entrance returns false.
    fn pops(&self) -> bool {
        true
    }

    /// Whether props stay on screen while she rises and sinks (world props); body-held props are hidden then.
    fn props_while_popping(&self) -> bool {
        false
    }

    fn look(&mut self, m: &Moment<'_, '_>) -> ActorDirective;

    fn cues(&self) -> &'static [(f32, Cue)] {
        &[]
    }

    /// A click on the body or hands at event second `t`.
    fn clicked(&mut self, _t: f32) {}

    /// A left click on a drawn prop at screen point `at` and event second `t`.
    fn tapped(&mut self, _t: f32, _at: PointF) {}

    /// A particle burst owed because of a click, taken once per frame.
    fn burst_now(&mut self) -> Option<Particle> {
        None
    }
}

/// Runs a `Script` as an `Entrance`: the clock, the phases, the rise and sink, the cues, `Leave` and `Grabbed`.
pub struct Event<S: Script> {
    script: S,
    stage: Stage,
    t: f32,
    cued: f32,
    done: bool,
}

impl<S: Script> Event<S> {
    pub fn start(script: S, ctx: &EntranceCtx<'_>) -> Event<S> {
        Event { script, stage: Stage::new(ctx), t: 0.0, cued: -1.0, done: false }
    }

    fn exit_from(&self) -> f32 {
        self.script.length() - self.script.exit()
    }

    fn due_cues(&mut self) -> Vec<EntranceEvent> {
        let (from, to) = (self.cued, self.t);
        self.cued = to;
        self.script
            .cues()
            .iter()
            .filter(|(at, _)| *at > from && *at <= to)
            .map(|(_, cue)| match cue {
                Cue::Say => EntranceEvent::Say { ctx: Ctx::EventSay, style: BubbleStyle::Speech },
                Cue::Burst(p) => EntranceEvent::Burst(*p),
            })
            .collect()
    }

    /// Rise during Enter and sink during Exit: feet below the surface line, clipped to what is above it.
    fn pop(&self, d: &mut ActorDirective) {
        let (enter, exit_from) = (self.script.enter(), self.exit_from());
        let sink = if self.t < enter {
            1.0 - ease_out_back(progress(self.t, enter))
        } else if self.t >= exit_from {
            let p = progress(self.t - exit_from, self.script.exit());
            p * p
        } else {
            return;
        };
        let line = d.feet.y;
        d.feet.y += self.stage.actor.1 * HIDE_DEPTH * sink;
        d.clip_in = Some(RectF::new(self.stage.work.left, self.stage.work.top, self.stage.work.right, line));
        if !self.script.props_while_popping() {
            d.props.clear();
        }
    }
}

impl<S: Script> Entrance for Event<S> {
    fn phase(&self) -> Phase {
        if self.done {
            Phase::Done
        } else if self.t < self.script.enter() {
            Phase::Enter
        } else if self.t >= self.exit_from() {
            Phase::Exit
        } else {
            Phase::Peek
        }
    }

    fn update(&mut self, ctx: &EntranceCtx<'_>, dt: f32) -> ActorDirective {
        let length = self.script.length();
        if !self.done {
            self.t += if dt.is_finite() { dt.max(0.0) } else { 0.0 };
            if self.t >= length {
                self.t = length;
                self.done = true;
            }
        }
        let m = Moment { t: self.t, ctx, stage: &self.stage };
        let mut d = self.script.look(&m);
        if self.script.pops() {
            self.pop(&mut d);
        }
        d.events.extend(self.due_cues());
        if let Some(particle) = self.script.burst_now() {
            d.events.push(EntranceEvent::Burst(particle));
        }
        if self.done {
            d.props.clear();
            let corner = PointF::new(self.stage.rect.left, self.stage.rect.top);
            d.clip_in = Some(RectF::new(corner.x, corner.y, corner.x, corner.y));
        }
        d
    }

    fn react(&mut self, reaction: Reaction) {
        match reaction {
            Reaction::Leave => {
                let exit_from = self.exit_from();
                if self.t < exit_from {
                    self.t = exit_from;
                    self.cued = exit_from;
                }
            }
            Reaction::Grabbed => self.done = true,
            Reaction::Clicked(_) | Reaction::HandTouched { .. } => self.script.clicked(self.t),
            Reaction::Tapped { at } => self.script.tapped(self.t, at),
            Reaction::TalkDone | Reaction::Drank | Reaction::Later | Reaction::Ignored => {}
        }
    }
}

/// Review sheets and the harness every event test shares.
#[cfg(test)]
pub(crate) mod sheet {
    use super::*;
    use crate::character::expression::params;
    use crate::character::giot::GiotCharacter;
    use crate::character::{Character, DrawParams};
    use crate::frame::{MonitorInfo, WindowInfo, WindowKey};
    use crate::render::{self, particles, props};
    use crate::time::{LocalDateTime, TimeOfDay};
    use tiny_skia::Pixmap;

    pub const SCREEN: RectF = RectF::new(0.0, 0.0, 1920.0, 1080.0);
    pub const WORK: RectF = RectF::new(0.0, 0.0, 1920.0, 1040.0);
    pub const CURSOR: PointF = PointF::new(1200.0, 700.0);
    const CROP: f32 = 300.0;
    const FRAMES: usize = 8;
    const DT: f32 = 1.0 / 30.0;

    pub fn monitor() -> MonitorInfo {
        MonitorInfo::new(SCREEN, WORK, 96)
    }

    pub fn roof() -> WindowInfo {
        WindowInfo { key: WindowKey(7), frame: RectF::new(500.0, 420.0, 1400.0, 900.0), visible: true, minimized: false, maximized: false, cloaked: false, foreground: true, z: 0 }
    }

    /// A context for an actor `scale` times its logical size on `monitor`, with `body` giving the anchors.
    pub fn ctx_with<'a>(monitor: &'a MonitorInfo, scale: f32, platform: Option<&'a WindowInfo>, body: &'a dyn Fn(Pose, PointF) -> BodyAnchors) -> EntranceCtx<'a> {
        EntranceCtx {
            monitor,
            scale,
            actor: (100.0 * scale, 140.0 * scale),
            cursor: CURSOR,
            now: LocalDateTime::new(Date { year: 2026, month: 12, day: 14 }, TimeOfDay::hm(10, 0), 0),
            mono_ms: 0,
            level: 3,
            foreground: None,
            windows: &[],
            tracked: None,
            platform,
            garden: None,
            body,
        }
    }

    /// `ctx_with` using the approximate anchors, handed to `f`.
    pub fn with_ctx<R>(monitor: &MonitorInfo, scale: f32, platform: Option<&WindowInfo>, f: impl FnOnce(&EntranceCtx<'_>) -> R) -> R {
        let actor = (100.0 * scale, 140.0 * scale);
        let body = move |_: Pose, feet: PointF| BodyAnchors::approx(feet, actor);
        f(&ctx_with(monitor, scale, platform, &body))
    }

    fn draw_params(pose: Pose, expr: Expression, d: &ActorDirective) -> DrawParams<'static> {
        DrawParams {
            pose,
            expr: params(expr),
            t: 0.7,
            look: PointF::new(0.3, -0.2),
            blink: 0.0,
            squash: d.squash,
            rotation: d.rotation,
            flip_x: d.flip_x,
            plumpness: 1.0,
            accessories: &[],
            held: d.held,
            tint: None,
            dissolve: 0.0,
            scale: 1.0,
            talking: false,
            leaving: false,
            alive: crate::alive::AliveFrame::NEUTRAL,
        }
    }

    /// Writes `event_<kind>.png`: eight frames of the event around the actor, with the real art, props, bursts and clipping.
    pub fn event_sheet(kind: EventKind) {
        let giot = GiotCharacter::new();
        let (w, h) = giot.logical_size();
        let monitor = monitor();
        let roof = roof();
        let body = |pose: Pose, feet: PointF| giot.anchors(feet, &draw_params(pose, Expression::Neutral, &ActorDirective::at(feet)));
        let mut ctx = ctx_with(&monitor, 1.0, Some(&roof), &body);
        ctx.actor = (w, h);
        let mut rng = fastrand::Rng::with_seed(7);
        let mut event = create(kind, &ctx, &mut rng);
        let mut frames: Vec<(f32, ActorDirective)> = Vec::new();
        let mut t = 0.0;
        while event.phase() != Phase::Done && t < 12.0 {
            t += DT;
            frames.push((t, event.update(&ctx, DT)));
        }
        let bursts: Vec<(f32, Particle)> = frames.iter().flat_map(|(t, d)| d.events.iter().filter_map(move |e| if let EntranceEvent::Burst(p) = e { Some((*t, *p)) } else { None })).collect();
        let mut pm = Pixmap::new((CROP * 4.0) as u32, (CROP * 2.0) as u32).expect("sheet size");
        pm.fill(tiny_skia::Color::from_rgba8(236, 241, 245, 255));
        for i in 0..FRAMES {
            let (ft, d) = &frames[((i as f32 + 0.5) / FRAMES as f32 * frames.len() as f32) as usize];
            let mut cell = Pixmap::new(CROP as u32, CROP as u32).expect("cell size");
            let origin = PointF::new(d.feet.x - CROP * 0.5, d.feet.y - CROP * 0.78);
            let local = PointF::new(d.feet.x - origin.x, d.feet.y - origin.y);
            for spec in &d.props {
                props::draw(&mut cell.as_mut(), spec, origin, 1.0);
            }
            let p = draw_params(d.pose, d.expr.unwrap_or(Expression::Neutral), d);
            giot.draw(&mut cell.as_mut(), local, &p);
            let head = giot.anchors(local, &p).head_top;
            for (start, particle) in &bursts {
                particles::draw_burst(&mut cell.as_mut(), *particle, head, ft - start, 1.0, 3);
            }
            let shift = |r: RectF| r.translate(-origin.x, -origin.y);
            render::clip_layer(&mut cell.as_mut(), d.clip_in.map(shift), None);
            let (col, row) = ((i % 4) as f32, (i / 4) as f32);
            pm.draw_pixmap((col * CROP) as i32, (row * CROP) as i32, cell.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        }
        if let Ok(Some(path)) = render::save_png_sheet(&pm, &format!("event_{}", kind.as_str())) {
            println!("{}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use super::sheet::{monitor, roof, with_ctx, WORK};
    use crate::tuning::EVENT_MAX_MS;

    const FPS: [f32; 3] = [1.0 / 30.0, 1.0 / 60.0, 1.0 / 100.0];

    struct Run {
        end_s: f32,
        frames: Vec<(f32, Phase, ActorDirective)>,
    }

    fn run(kind: EventKind, seed: u64, dt: f32, scale: f32, platform: bool, mut script: impl FnMut(f32, &mut dyn Entrance)) -> Run {
        let (m, w) = (monitor(), roof());
        with_ctx(&m, scale, platform.then_some(&w), |ctx| {
            let mut e = create(kind, ctx, &mut fastrand::Rng::with_seed(seed));
            let mut frames = Vec::new();
            let mut t = 0.0;
            while t < 15.0 {
                t += dt;
                script(t, e.as_mut());
                let d = e.update(ctx, dt);
                let phase = e.phase();
                frames.push((t, phase, d));
                if phase == Phase::Done {
                    break;
                }
            }
            Run { end_s: t, frames }
        })
    }

    fn quiet(_: f32, _: &mut dyn Entrance) {}

    #[test]
    fn every_event_ends_within_the_cap_at_the_same_second_at_any_frame_rate() {
        for kind in EventKind::ALL {
            for seed in 0..3 {
                let ends: Vec<f32> = FPS.iter().map(|&dt| run(kind, seed, dt, 1.0, true, quiet).end_s).collect();
                for (end, dt) in ends.iter().zip(FPS) {
                    assert!(*end <= EVENT_MAX_MS as f32 / 1000.0, "{kind:?} seed {seed} ends at {end}");
                    assert!((end - ends[0]).abs() <= 0.04, "{kind:?} seed {seed}: {ends:?} (dt {dt})");
                }
            }
        }
    }

    #[test]
    fn events_never_talk_never_wait_and_say_at_most_their_one_line() {
        for kind in EventKind::ALL {
            let r = run(kind, 1, FPS[0], 1.0, true, quiet);
            let mut last = Phase::Enter;
            let order = |p: Phase| [Phase::Enter, Phase::Peek, Phase::Exit, Phase::Done].iter().position(|q| *q == p).expect("an event phase");
            let mut says = 0;
            for (_, phase, d) in &r.frames {
                assert!(order(*phase) >= order(last), "{kind:?} went back from {last:?} to {phase:?}");
                last = *phase;
                assert!(d.bubble_anchor.is_none() && !d.request.windows && d.request.track.is_none(), "{kind:?}");
                for e in &d.events {
                    match e {
                        EntranceEvent::Say { ctx, .. } => {
                            assert_eq!(*ctx, Ctx::EventSay, "{kind:?}");
                            says += 1;
                        }
                        EntranceEvent::Burst(_) => {}
                        other => panic!("{kind:?} sent {other:?}"),
                    }
                }
            }
            let speaks = matches!(kind, EventKind::ButterflyChase | EventKind::Sneeze | EventKind::LiXi);
            assert_eq!(says, usize::from(speaks), "{kind:?}");
            assert_eq!(last, Phase::Done, "{kind:?}");
        }
    }

    #[test]
    fn events_stay_inside_the_work_area() {
        let m = monitor();
        for kind in EventKind::ALL {
            for (scale, platform) in [(1.0, true), (1.75, false), (2.5, true)] {
                for seed in 0..3 {
                    for (t, _, d) in run(kind, seed, FPS[1], scale, platform, quiet).frames {
                        let visible = WORK.inflate(0.5).contains(d.feet) || d.clip_in.is_some();
                        assert!(visible, "{kind:?} t={t} scale={scale}: feet {:?} outside the work area and not clipped", d.feet);
                        if let Some(c) = d.clip_in {
                            assert!(c.left >= m.rect.left && c.right <= m.rect.right && c.top >= m.rect.top && c.bottom <= m.rect.bottom, "{kind:?} t={t}: clip {c:?}");
                        }
                        let stage = m.rect.inflate(0.65 * 100.0 * scale);
                        for spec in &d.props {
                            assert!(stage.contains(spec.at), "{kind:?} t={t} scale={scale}: prop {:?} at {:?}", spec.prop, spec.at);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn leave_exits_within_the_exit_window_and_grab_ends_at_once() {
        for kind in EventKind::ALL {
            let left = run(kind, 2, FPS[0], 1.0, true, |t, e| {
                if (t - 3.0).abs() < 0.02 {
                    e.react(Reaction::Leave);
                }
            });
            assert!(left.end_s <= 3.0 + 1.0, "{kind:?} left at {}", left.end_s);
            let grabbed = run(kind, 2, FPS[0], 1.0, true, |t, e| {
                if (t - 2.0).abs() < 0.02 {
                    e.react(Reaction::Grabbed);
                }
            });
            let (t, phase, _) = grabbed.frames.last().expect("frames");
            assert_eq!(*phase, Phase::Done, "{kind:?}");
            assert!(*t <= 2.1, "{kind:?} kept running after Grabbed until {t}");
        }
    }

    #[test]
    fn clicks_and_taps_never_break_an_event() {
        for kind in EventKind::ALL {
            let r = run(kind, 4, FPS[0], 1.0, true, |t, e| {
                let at = PointF::new(300.0 + 100.0 * t, 900.0 - 40.0 * t);
                if (t * 3.0).fract() < 0.05 {
                    e.react(Reaction::Tapped { at });
                    e.react(Reaction::Clicked(crate::character::Region::Body));
                }
            });
            assert!(r.end_s <= EVENT_MAX_MS as f32 / 1000.0, "{kind:?}");
        }
    }

    #[test]
    fn a_tap_pops_a_soap_bubble_and_leaves_the_rest() {
        let m = monitor();
        with_ctx(&m, 1.0, None, |ctx| {
            let mut tapped = create(EventKind::SoapBubbles, ctx, &mut fastrand::Rng::with_seed(5));
            let mut twin = create(EventKind::SoapBubbles, ctx, &mut fastrand::Rng::with_seed(5));
            let (mut a, mut b) = (tapped.update(ctx, 0.0), twin.update(ctx, 0.0));
            for _ in 0..(4.0 / FPS[1]) as usize {
                (a, b) = (tapped.update(ctx, FPS[1]), twin.update(ctx, FPS[1]));
            }
            let target = a.props.first().expect("a bubble is up by 4 s").at;
            tapped.react(Reaction::Tapped { at: target });
            for _ in 0..(0.3 / FPS[1]) as usize {
                (a, b) = (tapped.update(ctx, FPS[1]), twin.update(ctx, FPS[1]));
            }
            assert_eq!(a.props.len() + 1, b.props.len(), "exactly the tapped bubble is gone");
        });
    }

    fn gate(level: u8, date: Date) -> EventGate {
        EventGate { level, date, season: seasonal::flags(date), has_platform: true, has_taskbar: true }
    }

    #[test]
    fn table_covers_every_kind_once_in_order() {
        for (spec, kind) in TABLE.iter().zip(EventKind::ALL) {
            assert_eq!(spec.kind, kind);
            assert!((1..=4).contains(&spec.min_level) && spec.weight > 0);
            assert_eq!(EventKind::parse(kind.as_str()), Some(kind));
            assert!(!kind.name_vi().is_empty());
        }
    }

    #[test]
    fn level_one_gets_only_gentle_kinds_and_season_gates_hold() {
        let summer = Date::new(2027, 7, 14).unwrap();
        let l1 = available(&gate(1, summer));
        assert!(l1.contains(&EventKind::SoapBubbles) && l1.contains(&EventKind::Sunbathe));
        assert!(!l1.contains(&EventKind::Juggle) && !l1.contains(&EventKind::Skateboard));
        assert!(!l1.contains(&EventKind::Kite) && !l1.contains(&EventKind::Snowman) && !l1.contains(&EventKind::LiXi));
        let winter = Date::new(2027, 1, 5).unwrap();
        assert!(available(&gate(1, winter)).contains(&EventKind::Snowman));
        let tet = Date::new(2027, 2, 6).unwrap();
        assert!(available(&gate(1, tet)).contains(&EventKind::LiXi));
    }

    #[test]
    fn needs_filter_the_stage_dependent_kinds() {
        let d = Date::new(2027, 4, 5).unwrap();
        let bare = EventGate { has_platform: false, has_taskbar: false, ..gate(4, d) };
        let kinds = available(&bare);
        assert!(!kinds.contains(&EventKind::Tightrope) && !kinds.contains(&EventKind::Fishing) && !kinds.contains(&EventKind::Skateboard));
        assert!(available(&gate(4, d)).contains(&EventKind::Tightrope));
    }

    #[test]
    fn pick_never_repeats_unless_alone() {
        let g = gate(4, Date::new(2027, 4, 5).unwrap());
        let mut rng = fastrand::Rng::with_seed(3);
        for _ in 0..200 {
            let k = pick(&g, Some(EventKind::SoapBubbles), &mut rng).expect("something is allowed");
            assert_ne!(k, EventKind::SoapBubbles);
        }
    }
}
