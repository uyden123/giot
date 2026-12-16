//! Always-alive state: the pure springs, smoothing and schedules that keep an actor moving when nothing is scripted. Pure: no clock reads (every step takes `dt`), no drawing.
//! The show owns one `Alive` and one `ExprSmoother` per actor and feeds the result to the character through `DrawParams::alive` and `DrawParams::expr`; the character art only reads `AliveFrame`.
//! Every integration here is dt-based and stable at 30, 60 and 100 fps (§ Frame contract).

use crate::anim::clamp01;
use crate::character::expression::{self, Brows, Expression, ExpressionParams, Eyes, Hands, Mouth, Particle};
use crate::geom::PointF;
use crate::tuning::{
    EXPRESSION_BLEND_TAU_S, FIDGET_MAX_GAP_S, FIDGET_MIN_GAP_S, FRAME_DT_MAX_S, HEAD_TILT_NEAR_LOGICAL, STARTLE_CURSOR_SPEED_LOGICAL, TRAIL_MIN_SPEED_LOGICAL,
};

/// Body deformation around the feet from the jelly spring: `sx`/`sy` scale the body (volume-ish: stretch tall = thinner), `shear` leans the top in x (logical px at the head), 1/1/0 = neutral.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jelly {
    pub sx: f32,
    pub sy: f32,
    pub shear: f32,
}

impl Jelly {
    pub const NEUTRAL: Jelly = Jelly { sx: 1.0, sy: 1.0, shear: 0.0 };
}

impl Default for Jelly {
    fn default() -> Self {
        Jelly::NEUTRAL
    }
}

/// Idle fidgets Giọt plays while waiting in Talk, at a random gap of `FIDGET_MIN_GAP_S..FIDGET_MAX_GAP_S`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fidget {
    LookAround,
    /// A sip from the cup.
    Sip,
    TapFoot,
    Sway,
    AdjustAccessory,
    /// Eyes follow the cursor for a beat.
    GlanceCursor,
    /// One slow happy blink.
    SlowBlink,
    DoubleBlink,
}

impl Fidget {
    pub const ALL: [Fidget; 8] =
        [Fidget::LookAround, Fidget::Sip, Fidget::TapFoot, Fidget::Sway, Fidget::AdjustAccessory, Fidget::GlanceCursor, Fidget::SlowBlink, Fidget::DoubleBlink];

    /// Seconds the fidget plays.
    pub fn duration_s(self) -> f32 {
        match self {
            Fidget::LookAround => 2.4,
            Fidget::Sip => 1.6,
            Fidget::TapFoot => 1.4,
            Fidget::Sway => 2.6,
            Fidget::AdjustAccessory => 1.2,
            Fidget::GlanceCursor => 1.2,
            Fidget::SlowBlink => 0.7,
            Fidget::DoubleBlink => 0.5,
        }
    }
}

/// A fidget in progress, `phase` 0..1 over its duration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FidgetPose {
    pub kind: Fidget,
    pub phase: f32,
}

/// What the character art reads each frame; `AliveFrame::NEUTRAL` draws exactly what the art drew before this module existed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AliveFrame {
    pub jelly: Jelly,
    /// Head tilt toward a nearby cursor, radians (clockwise on screen), within +-0.25.
    pub head_tilt: f32,
    /// Water surface tilt in the cup, radians; follows horizontal acceleration and settles with a wobble.
    pub slosh: f32,
    /// Highlight shimmer phase 0..1 (loops about every 4 s).
    pub shimmer: f32,
    pub fidget: Option<FidgetPose>,
    /// Droplet trail strength 0..1 while moving fast (`TRAIL_MIN_SPEED_LOGICAL`); 0 = none.
    pub trail: f32,
    /// Seconds since the last landing, while its ripple ring plays (about 0.6 s); `None` otherwise.
    pub ripple: Option<f32>,
    /// A sudden cursor dart: eyes wide for a beat (the expression stays; only the pupils and a small hop).
    pub startle: f32,
    /// Shiny golden Giọt (the rare day): golden body tint, strong gloss, sparkles.
    pub shiny: bool,
}

impl AliveFrame {
    pub const NEUTRAL: AliveFrame =
        AliveFrame { jelly: Jelly::NEUTRAL, head_tilt: 0.0, slosh: 0.0, shimmer: 0.0, fidget: None, trail: 0.0, ripple: None, startle: 0.0, shiny: false };
}

impl Default for AliveFrame {
    fn default() -> Self {
        AliveFrame::NEUTRAL
    }
}

/// One frame of facts about the actor, in physical px and seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AliveInput {
    pub dt: f32,
    pub mono_ms: u64,
    pub feet: PointF,
    pub cursor: PointF,
    /// Physical px per logical px.
    pub scale: f32,
    /// The actor waits in Talk (a bubble is up and it is not typing or moving): the only time fidgets run.
    pub idle_in_talk: bool,
    /// The actor stands on something (a landing since the last frame starts the ripple and a squash impulse).
    pub grounded: bool,
    /// Accessories are worn (`AdjustAccessory` only plays then).
    pub has_accessory: bool,
    pub shiny: bool,
}

/// Internal integration step; every spring runs in substeps no longer than this so the result barely depends on the frame rate.
const SUBSTEP_S: f32 = 1.0 / 240.0;
const SPRING_OMEGA: f32 = 20.0;
const SPRING_ZETA: f32 = 0.22;
const SLOSH_OMEGA: f32 = 14.0;
const SLOSH_ZETA: f32 = 0.18;
/// Kick given to the vertical spring per unit of `impulse`.
const IMPULSE_VELOCITY: f32 = 4.2;
const JELLY_STRETCH_PER_ACCEL: f32 = 0.02;
const JELLY_SHEAR_PER_ACCEL: f32 = 1.6;
const SLOSH_PER_ACCEL: f32 = 0.0196;
const JELLY_Y_RANGE: f32 = 0.25;
const JELLY_SHEAR_MAX: f32 = 10.0;
const SLOSH_MAX: f32 = 0.5;
/// Largest acceleration (logical px/s^2) the springs react to.
const ACCEL_MAX: f32 = 8_000.0;
/// A single-frame move farther than this (logical px) is a teleport: no velocity is derived from it.
const TELEPORT_LOGICAL: f32 = 600.0;
const VELOCITY_TAU_S: f32 = 0.04;
const HEAD_TILT_MAX: f32 = 0.25;
const HEAD_TILT_TAU_S: f32 = 0.12;
const HEAD_CENTER_LOGICAL: f32 = 70.0;
const STARTLE_DECAY_S: f32 = 0.5;
/// Seconds a landing ripple ring plays.
pub const RIPPLE_S: f32 = 0.6;
const SHIMMER_PERIOD_MS: u64 = 4_000;
const FALL_SPEED_FULL_LOGICAL: f32 = 1_500.0;

#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    fn step(&mut self, dt: f32, omega: f32, zeta: f32, force: f32) {
        let n = (dt / SUBSTEP_S).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as u32 {
            self.v += (force - omega * omega * self.x - 2.0 * zeta * omega * self.v) * h;
            self.x += self.v * h;
        }
    }
}

/// Jelly spring, slosh, head tilt, startle and the fidget schedule of one actor. Deterministic given its seed and the inputs.
#[derive(Clone, Debug)]
pub struct Alive {
    rng: u64,
    stretch: Spring,
    shear: Spring,
    slosh: Spring,
    last_feet: Option<PointF>,
    last_cursor: Option<PointF>,
    was_grounded: Option<bool>,
    /// Smoothed body velocity, logical px/s.
    vel: PointF,
    head_tilt: f32,
    startle: f32,
    ripple: Option<f32>,
    fidget: Option<(Fidget, f32)>,
    /// Seconds of waiting in Talk left before the next fidget.
    fidget_in_s: f32,
    /// Calms timer jitter in the frame step the springs integrate with.
    dt_smoother: crate::smooth::DtSmoother,
}

impl Alive {
    pub fn new(seed: u64) -> Alive {
        let mut a = Alive {
            rng: (seed ^ 0x9E37_79B9_7F4A_7C15) | 1,
            stretch: Spring::default(),
            shear: Spring::default(),
            slosh: Spring::default(),
            last_feet: None,
            last_cursor: None,
            was_grounded: None,
            vel: PointF::default(),
            head_tilt: 0.0,
            startle: 0.0,
            ripple: None,
            fidget: None,
            fidget_in_s: 0.0,
            dt_smoother: crate::smooth::DtSmoother::default(),
        };
        a.fidget_in_s = a.fidget_gap();
        a
    }

    /// Advances every spring and timer by `input.dt` (clamped by the caller to `FRAME_DT_MAX_S`) and returns the frame to draw.
    /// The body velocity is derived from the feet delta between calls; the first call after `reset` has none.
    pub fn update(&mut self, input: &AliveInput) -> AliveFrame {
        let dt = if input.dt.is_finite() { input.dt.clamp(0.0, FRAME_DT_MAX_S) } else { 0.0 };
        let dt = if dt > 0.0 { self.dt_smoother.step(dt) } else { dt };
        let scale = if input.scale.is_finite() && input.scale > 0.0 { input.scale } else { 1.0 };
        let accel = self.follow_feet(input.feet, dt, scale);
        self.land(input.grounded, dt);
        self.watch_cursor(input, dt, scale);
        if dt > 0.0 {
            self.stretch.step(dt, SPRING_OMEGA, SPRING_ZETA, -JELLY_STRETCH_PER_ACCEL * accel.y);
            self.shear.step(dt, SPRING_OMEGA, SPRING_ZETA, -JELLY_SHEAR_PER_ACCEL * accel.x);
            self.slosh.step(dt, SLOSH_OMEGA, SLOSH_ZETA, SLOSH_PER_ACCEL * accel.x);
            self.stretch.x = self.stretch.x.clamp(-JELLY_Y_RANGE, JELLY_Y_RANGE);
            self.shear.x = self.shear.x.clamp(-JELLY_SHEAR_MAX, JELLY_SHEAR_MAX);
            self.slosh.x = self.slosh.x.clamp(-SLOSH_MAX, SLOSH_MAX);
        }
        self.run_fidgets(input, dt);
        let sy = 1.0 + self.stretch.x;
        AliveFrame {
            jelly: Jelly { sx: 1.0 / sy.sqrt(), sy, shear: self.shear.x },
            head_tilt: self.head_tilt,
            slosh: self.slosh.x,
            shimmer: (input.mono_ms % SHIMMER_PERIOD_MS) as f32 / SHIMMER_PERIOD_MS as f32,
            fidget: self.fidget.map(|(kind, elapsed)| FidgetPose { kind, phase: clamp01(elapsed / kind.duration_s()) }),
            trail: clamp01((self.vel.len() - TRAIL_MIN_SPEED_LOGICAL) / TRAIL_MIN_SPEED_LOGICAL),
            ripple: self.ripple,
            startle: self.startle,
            shiny: input.shiny,
        }
    }

    /// A one-off kick to the jelly (poke, landing, pop-in): `amount` -1..1, positive stretches tall then wobbles.
    pub fn impulse(&mut self, amount: f32) {
        if amount.is_finite() {
            let amount = amount.clamp(-1.0, 1.0);
            self.stretch.v += amount * IMPULSE_VELOCITY;
            self.slosh.v += amount * 3.0;
        }
    }

    /// New appearance or teleport: springs at rest, schedules re-drawn, no velocity carried over.
    pub fn reset(&mut self) {
        self.stretch = Spring::default();
        self.shear = Spring::default();
        self.slosh = Spring::default();
        self.last_feet = None;
        self.last_cursor = None;
        self.was_grounded = None;
        self.vel = PointF::default();
        self.head_tilt = 0.0;
        self.startle = 0.0;
        self.ripple = None;
        self.fidget = None;
        self.fidget_in_s = self.fidget_gap();
        self.dt_smoother = crate::smooth::DtSmoother::default();
    }

    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    fn fidget_gap(&mut self) -> f32 {
        FIDGET_MIN_GAP_S + (FIDGET_MAX_GAP_S - FIDGET_MIN_GAP_S) * self.random()
    }

    /// Updates the smoothed velocity and returns the acceleration (logical px/s^2) to feed the springs.
    fn follow_feet(&mut self, feet: PointF, dt: f32, scale: f32) -> PointF {
        let mut accel = PointF::default();
        if !(feet.x.is_finite() && feet.y.is_finite()) {
            return accel;
        }
        if let Some(prev) = self.last_feet.filter(|_| dt > 0.0) {
            let step = PointF::new((feet.x - prev.x) / scale, (feet.y - prev.y) / scale);
            if step.len() > TELEPORT_LOGICAL {
                self.vel = PointF::default();
            } else {
                let raw = PointF::new(step.x / dt, step.y / dt);
                let k = approach_k(dt, VELOCITY_TAU_S);
                let next = PointF::new(self.vel.x + (raw.x - self.vel.x) * k, self.vel.y + (raw.y - self.vel.y) * k);
                accel = PointF::new(
                    ((next.x - self.vel.x) / dt).clamp(-ACCEL_MAX, ACCEL_MAX),
                    ((next.y - self.vel.y) / dt).clamp(-ACCEL_MAX, ACCEL_MAX),
                );
                self.vel = next;
            }
        }
        self.last_feet = Some(feet);
        accel
    }

    fn land(&mut self, grounded: bool, dt: f32) {
        if self.was_grounded == Some(false) && grounded {
            let fall = clamp01(self.vel.y / FALL_SPEED_FULL_LOGICAL);
            self.impulse(-(0.5 + 0.5 * fall));
            self.ripple = Some(0.0);
        }
        self.was_grounded = Some(grounded);
        self.ripple = self.ripple.map(|t| t + dt).filter(|t| *t < RIPPLE_S);
    }

    fn watch_cursor(&mut self, input: &AliveInput, dt: f32, scale: f32) {
        let (feet, cursor) = (input.feet, input.cursor);
        let known = [feet.x, feet.y, cursor.x, cursor.y].iter().all(|v| v.is_finite());
        let near_px = HEAD_TILT_NEAR_LOGICAL * scale;
        let head = PointF::new(feet.x, feet.y - HEAD_CENTER_LOGICAL * scale);
        let dist = if known { head.dist(cursor) } else { f32::MAX };
        let aim = if dist < near_px { (cursor.x - feet.x) / near_px * (1.0 - dist / near_px).sqrt() * 2.0 * HEAD_TILT_MAX } else { 0.0 };
        self.head_tilt += (aim.clamp(-HEAD_TILT_MAX, HEAD_TILT_MAX) - self.head_tilt) * approach_k(dt, HEAD_TILT_TAU_S);
        if let Some(prev) = self.last_cursor.filter(|_| known && dt > 0.0) {
            let speed = prev.dist(cursor) / (dt * scale);
            if dist < near_px && speed > STARTLE_CURSOR_SPEED_LOGICAL && self.startle < 0.2 {
                self.startle = 1.0;
                self.impulse(0.35);
            }
        }
        self.startle = (self.startle - dt / STARTLE_DECAY_S).max(0.0);
        if known {
            self.last_cursor = Some(cursor);
        }
    }

    fn run_fidgets(&mut self, input: &AliveInput, dt: f32) {
        if !input.idle_in_talk {
            if self.fidget.take().is_some() {
                self.fidget_in_s = self.fidget_gap();
            }
            return;
        }
        if let Some((kind, elapsed)) = self.fidget {
            let elapsed = elapsed + dt;
            if elapsed >= kind.duration_s() {
                self.fidget = None;
                self.fidget_in_s = self.fidget_gap();
            } else {
                self.fidget = Some((kind, elapsed));
            }
            return;
        }
        self.fidget_in_s -= dt;
        if self.fidget_in_s <= 0.0 {
            let pool: Vec<Fidget> = Fidget::ALL.into_iter().filter(|f| input.has_accessory || *f != Fidget::AdjustAccessory).collect();
            let pick = (self.random() * pool.len() as f32) as usize;
            self.fidget = Some((pool[pick.min(pool.len() - 1)], 0.0));
        }
    }
}

/// Smooth expression transitions: eases the numeric fields of `ExpressionParams` toward the target over ~150 ms
/// (`EXPRESSION_BLEND_TAU_S`) and switches the discrete ones (eyes, mouth, brows, hands, particle) at the midpoint, so a face never snaps.
#[derive(Clone, Copy, Debug)]
pub struct ExprSmoother {
    current: Option<ExpressionParams>,
    /// The target whose discrete fields wait for the midpoint, and how far its blend has run (0..1).
    pending: ExpressionParams,
    blend: f32,
}

type DiscreteFace = (Eyes, Mouth, Brows, Hands, Option<Particle>, bool);

fn discrete(e: &ExpressionParams) -> DiscreteFace {
    (e.eyes, e.mouth, e.brows, e.hands, e.particle, e.puff_cheeks)
}

impl ExprSmoother {
    pub fn new() -> ExprSmoother {
        ExprSmoother { current: None, pending: expression::params(Expression::Neutral), blend: 1.0 }
    }

    /// The first call returns `target` as is (no blend from nothing); later calls ease toward it.
    pub fn step(&mut self, target: ExpressionParams, dt: f32) -> ExpressionParams {
        let Some(mut cur) = self.current else {
            (self.current, self.pending, self.blend) = (Some(target), target, 1.0);
            return target;
        };
        let k = approach_k(if dt.is_finite() { dt } else { 0.0 }, EXPRESSION_BLEND_TAU_S);
        if discrete(&self.pending) != discrete(&target) {
            (self.pending, self.blend) = (target, 0.0);
        }
        self.blend += (1.0 - self.blend) * k;
        let ease = |from: f32, to: f32| if (to - from).abs() < 1e-3 { to } else { from + (to - from) * k };
        cur.blush = ease(cur.blush, target.blush);
        cur.squash = ease(cur.squash, target.squash);
        cur.tilt = ease(cur.tilt, target.tilt);
        cur.turn = ease(cur.turn, target.turn);
        cur.gloss = ease(cur.gloss, target.gloss);
        cur.saturation = ease(cur.saturation, target.saturation);
        cur.tremble = ease(cur.tremble, target.tremble);
        if self.blend >= 0.5 {
            (cur.eyes, cur.mouth, cur.brows, cur.hands, cur.particle, cur.puff_cheeks) = discrete(&target);
        }
        self.current = Some(cur);
        cur
    }

    /// Next `step` snaps to its target (a new actor, a scene cut).
    pub fn reset(&mut self) {
        self.current = None;
    }
}

impl Default for ExprSmoother {
    fn default() -> Self {
        ExprSmoother::new()
    }
}

/// Frame-rate independent exponential approach: the fraction of the remaining distance covered in `dt` for time constant `tau_s`.
pub fn approach_k(dt: f32, tau_s: f32) -> f32 {
    if tau_s <= 0.0 {
        return 1.0;
    }
    1.0 - (-dt.max(0.0) / tau_s).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approach_is_frame_rate_independent() {
        let after = |fps: u32| {
            let mut v = 0.0f32;
            for _ in 0..fps / 2 {
                v += (1.0 - v) * approach_k(1.0 / fps as f32, 0.1);
            }
            v
        };
        assert!((after(30) - after(100)).abs() < 1e-3);
        assert!((after(60) - after(100)).abs() < 1e-3);
    }

    #[test]
    fn the_neutral_frame_changes_nothing() {
        assert_eq!(AliveFrame::default(), AliveFrame::NEUTRAL);
        assert_eq!(Jelly::default(), Jelly::NEUTRAL);
    }

    #[test]
    fn fidgets_fit_the_schedule_gap() {
        for f in Fidget::ALL {
            assert!(f.duration_s() > 0.0 && f.duration_s() < crate::tuning::FIDGET_MIN_GAP_S);
        }
    }

    fn input(dt: f32, feet: PointF) -> AliveInput {
        AliveInput {
            dt,
            mono_ms: 0,
            feet,
            cursor: PointF::new(5_000.0, 5_000.0),
            scale: 1.0,
            idle_in_talk: false,
            grounded: true,
            has_accessory: true,
            shiny: false,
        }
    }

    fn path(t: f32) -> PointF {
        PointF::new(400.0 + 300.0 * (std::f32::consts::PI * t).sin(), 600.0 - 80.0 * (4.4 * t).sin())
    }

    /// Runs `secs` of the same smooth path at `fps` and samples the frame at each whole `marks` second.
    fn trajectory(fps: u32, marks: &[u32]) -> Vec<AliveFrame> {
        let mut alive = Alive::new(7);
        let mut out = Vec::new();
        for frame in 1..=fps * marks[marks.len() - 1] {
            let f = alive.update(&input(1.0 / fps as f32, path(frame as f32 / fps as f32)));
            if marks.iter().any(|m| frame == m * fps) {
                out.push(f);
            }
        }
        out
    }

    #[test]
    fn the_same_trajectory_plays_at_30_60_and_100_fps() {
        let marks = [1, 2, 3];
        let reference = trajectory(100, &marks);
        for fps in [30, 60] {
            for (a, b) in trajectory(fps, &marks).iter().zip(&reference) {
                assert!((a.jelly.sy - b.jelly.sy).abs() < 0.02, "{fps} fps: sy {} vs {}", a.jelly.sy, b.jelly.sy);
                assert!((a.jelly.shear - b.jelly.shear).abs() < 0.4, "{fps} fps: shear {} vs {}", a.jelly.shear, b.jelly.shear);
                assert!((a.slosh - b.slosh).abs() < 0.02, "{fps} fps: slosh {} vs {}", a.slosh, b.slosh);
            }
        }
        assert!(reference.iter().any(|f| f.jelly.shear.abs() > 0.5), "the path must move the jelly at all");
    }

    #[test]
    fn an_impulse_wobbles_then_settles() {
        for fps in [30u32, 60, 100] {
            let mut alive = Alive::new(1);
            let still = PointF::new(300.0, 500.0);
            alive.update(&input(1.0 / fps as f32, still));
            alive.impulse(1.0);
            let mut peak = 0.0f32;
            let mut last = AliveFrame::NEUTRAL;
            for _ in 0..fps * 3 {
                last = alive.update(&input(1.0 / fps as f32, still));
                peak = peak.max((last.jelly.sy - 1.0).abs());
            }
            assert!(peak > 0.1, "{fps} fps: impulse peak {peak}");
            assert!((last.jelly.sy - 1.0).abs() < 0.01 && last.slosh.abs() < 0.01 && last.jelly.shear.abs() < 0.01, "{fps} fps: not settled {last:?}");
        }
    }

    #[test]
    fn a_landing_ripples_for_a_short_while_and_squashes() {
        let mut alive = Alive::new(2);
        let at = PointF::new(300.0, 500.0);
        let mut air = input(0.016, at);
        air.grounded = false;
        alive.update(&air);
        let landed = alive.update(&input(0.016, at));
        assert!(landed.ripple.is_some());
        let squashed = (0..10).map(|_| alive.update(&input(0.016, at)).jelly.sy).fold(f32::MAX, f32::min);
        assert!(squashed < 0.95, "landing squash {squashed}");
        for _ in 0..60 {
            alive.update(&input(0.016, at));
        }
        assert_eq!(alive.update(&input(0.016, at)).ripple, None);
    }

    #[test]
    fn fast_cursor_startles_and_a_near_cursor_tilts_the_head() {
        let mut alive = Alive::new(3);
        let feet = PointF::new(500.0, 600.0);
        let mut i = input(0.016, feet);
        i.cursor = PointF::new(700.0, 520.0);
        let mut f = alive.update(&i);
        for _ in 0..30 {
            f = alive.update(&i);
        }
        assert!(f.head_tilt > 0.05 && f.head_tilt <= 0.25 && f.startle == 0.0, "{f:?}");
        i.cursor = PointF::new(740.0, 520.0);
        let f = alive.update(&i);
        assert!(f.startle > 0.9, "a 40 px hop in one frame is a dart: {f:?}");
        i.cursor = PointF::new(feet.x - 150.0, 520.0);
        for _ in 0..60 {
            alive.update(&i);
        }
        assert!(alive.update(&i).head_tilt < -0.05);
        i.cursor = PointF::new(9_000.0, 600.0);
        for _ in 0..120 {
            alive.update(&i);
        }
        assert!(alive.update(&i).head_tilt.abs() < 0.01, "a far cursor leaves the head level");
    }

    #[test]
    fn the_trail_needs_speed() {
        let mut alive = Alive::new(4);
        let mut f = AliveFrame::NEUTRAL;
        for n in 0..60 {
            f = alive.update(&input(0.016, PointF::new(100.0 + 12.0 * n as f32, 500.0)));
        }
        assert!(f.trail > 0.3, "{:.0} px/s should trail: {f:?}", 12.0 / 0.016);
        for n in 0..120 {
            f = alive.update(&input(0.016, PointF::new(900.0 + 0.2 * n as f32, 500.0)));
        }
        assert_eq!(f.trail, 0.0);
    }

    #[test]
    fn fidgets_run_only_while_waiting_in_talk_and_end() {
        let mut alive = Alive::new(5);
        let feet = PointF::new(300.0, 500.0);
        let mut idle = input(0.05, feet);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..4_000 {
            idle.idle_in_talk = true;
            if let Some(f) = alive.update(&idle).fidget {
                assert!((0.0..=1.0).contains(&f.phase));
                seen.insert(f.kind);
            }
        }
        assert!(seen.len() >= 6, "variety over 200 s: {seen:?}");
        idle.idle_in_talk = false;
        assert_eq!(alive.update(&idle).fidget, None);
        let mut bare = Alive::new(5);
        idle.idle_in_talk = true;
        idle.has_accessory = false;
        for _ in 0..4_000 {
            assert_ne!(bare.update(&idle).fidget.map(|f| f.kind), Some(Fidget::AdjustAccessory));
        }
    }

    #[test]
    fn first_gap_follows_the_schedule_and_reset_forgets_motion() {
        let mut alive = Alive::new(6);
        let feet = PointF::new(300.0, 500.0);
        let mut idle = input(0.05, feet);
        idle.idle_in_talk = true;
        let first = (0..).map(|n| (n, alive.update(&idle).fidget)).find(|(_, f)| f.is_some()).map(|(n, _)| n as f32 * 0.05).unwrap();
        assert!((FIDGET_MIN_GAP_S..=FIDGET_MAX_GAP_S + 0.2).contains(&first), "first fidget at {first}");
        alive.impulse(1.0);
        alive.reset();
        let f = alive.update(&input(0.016, PointF::new(2_000.0, 100.0)));
        assert_eq!((f.jelly, f.slosh, f.fidget), (Jelly::NEUTRAL, 0.0, None));
    }

    #[test]
    fn same_seed_same_schedule() {
        let run = |seed| {
            let mut a = Alive::new(seed);
            let mut i = input(0.05, PointF::new(1.0, 1.0));
            i.idle_in_talk = true;
            (0..400).map(|_| a.update(&i).fidget.map(|f| f.kind)).collect::<Vec<_>>()
        };
        assert_eq!(run(9), run(9));
        assert_ne!(run(9), run(10));
    }

    #[test]
    fn smoother_starts_at_the_target_and_blends_in_150_ms_at_any_frame_rate() {
        let calm = expression::params(Expression::Neutral);
        let shy = expression::params(Expression::Shy);
        for fps in [30u32, 60, 100] {
            let mut s = ExprSmoother::new();
            assert_eq!(s.step(calm, 0.016), calm);
            let after = |frames: u32, s: &mut ExprSmoother| (0..frames).map(|_| s.step(shy, 1.0 / fps as f32)).last().unwrap();
            let early = after(1, &mut s);
            assert_eq!(early.eyes, calm.eyes, "{fps} fps: the face holds before the midpoint");
            let mut s2 = ExprSmoother::new();
            s2.step(calm, 0.016);
            let mid = after(fps * 3 / 20, &mut s2);
            assert_eq!((mid.eyes, mid.mouth, mid.hands), (shy.eyes, shy.mouth, shy.hands), "{fps} fps: discrete fields switched");
            assert!((mid.blush - shy.blush).abs() < 0.05 * (shy.blush - calm.blush).abs() + 0.02, "{fps} fps: blush {}", mid.blush);
            let done = after(fps * 2, &mut s2);
            assert_eq!(done, shy);
        }
    }

    #[test]
    fn smoother_reset_snaps_and_never_overshoots() {
        let (a, b) = (expression::params(Expression::Happy), expression::params(Expression::Sad));
        let mut s = ExprSmoother::new();
        s.step(a, 0.016);
        for _ in 0..20 {
            let e = s.step(b, 0.016);
            assert!(e.squash >= b.squash - 1e-4 && e.squash <= a.squash + 1e-4);
        }
        s.reset();
        assert_eq!(s.step(a, 0.016), a);
    }
}
