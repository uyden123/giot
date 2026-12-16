//! Mouse gesture recognition on actor layers: click, pet (hover strokes over the head), poke streaks, drag, throw,
//! shake, hand touch (high five). Pure: fed screen-space `MouseEvent`s and hit regions.
//! Per frame the caller feeds this actor layer's events in arrival order, then `observe_button(input.left_down, ..)`, then `observe_cursor`.

use crate::character::{HitRegions, Region};
use crate::frame::{MouseEvent, MouseKind};
use crate::geom::PointF;
use crate::tuning::{
    CUP_LINGER_MS, DOUBLE_CLICK_MS_FALLBACK, DOUBLE_CLICK_SLOP_LOGICAL, DRAG_CIRCLE_TURNS, DRAG_START_LOGICAL, FLICK_MIN_SPEED_LOGICAL, HEAD_REST_MS, HOLD_MS,
    LINGER_MS, LINGER_SLOP_LOGICAL, ORBIT_RADIUS_LOGICAL, ORBIT_TURNS, PET_DIRECTION_CHANGES, PET_TOO_LONG_MS, POKE_SPLIT_STREAK, POKE_SPLIT_WINDOW_MS,
    POKE_STREAK_GAP_MS, POKE_SULK_STREAK, RIGHT_HOLD_MS, SHAKE_REVERSALS, SHAKE_WINDOW_MS, SLOW_STROKE_MAX_SPEED_LOGICAL, SLOW_STROKE_REVERSALS,
    THROW_MIN_SPEED_LOGICAL, TICKLE_MAX_SWING_LOGICAL, TICKLE_REVERSALS, TICKLE_WINDOW_MS, VSHAKE_REVERSALS,
};
use std::f32::consts::{PI, TAU};

// Feel values, logical px and ms.
const PET_MIN_SWING_LOGICAL: f32 = 10.0;
/// The head rect grows by this fraction of its width so strokes that overshoot its edge still count.
const PET_ZONE_MARGIN: f32 = 0.25;
const PET_IDLE_END_MS: u64 = 1_200;
const SHAKE_MIN_SWING_LOGICAL: f32 = 14.0;
/// Time constant of the smoothed drag velocity.
const VELOCITY_TAU_MS: f32 = 30.0;
/// A tickle swing shorter than this is hand jitter.
const TICKLE_MIN_SWING_LOGICAL: f32 = 5.0;
/// Frames further apart than this break a rest or an orbit (the cursor was not watched in between).
const OBSERVE_MAX_GAP_MS: u64 = 1_000;
/// Turns not completed within this time start over.
const ORBIT_WINDOW_MS: u64 = 12_000;
/// A flick is one cursor step this long (logical px) and this recent, so a lagging jump is not a stroke.
const FLICK_MIN_STEP_LOGICAL: f32 = 6.0;
const FLICK_MAX_STEP_MS: u64 = 80;
const FLICK_COOLDOWN_MS: u64 = 600;
/// A massage stroke is a swing at least this long; shorter wiggles belong to the tickle.
const SLOW_STROKE_MIN_SWING_LOGICAL: f32 = 30.0;
const SLOW_STROKE_WINDOW_MS: u64 = 10_000;
const SLOW_STROKE_IDLE_MS: u64 = 1_500;
/// Drag path samples are this far apart (logical px); a turn sharper than `CIRCLE_MAX_TURN` is a reversal, not a circle.
const CIRCLE_STEP_LOGICAL: f32 = 8.0;
const CIRCLE_MAX_TURN: f32 = 2.2;
const CIRCLE_WINDOW_MS: u64 = 5_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// Left click without drag on a region (cup click = drink). A body click is followed by `Poke`.
    Click(Region),
    RightClick,
    /// Head stroke counted (one per hover direction change); `strokes` since petting began.
    PetStroke { strokes: u32 },
    /// Petting reached `PET_DIRECTION_CHANGES` strokes (once per petting session).
    Petted,
    /// Still stroking `PET_TOO_LONG_MS` after the session began (once per session).
    PetTooLong,
    /// Body click; `streak` within `POKE_STREAK_GAP_MS`.
    Poke { streak: u32 },
    /// The streak reached `POKE_SULK_STREAK`.
    PokeSulk,
    /// The last `POKE_SPLIT_STREAK` pokes fit in `POKE_SPLIT_WINDOW_MS`; the streak starts over.
    PokeSplit,
    /// Pointer moved past `DRAG_START_LOGICAL` with the button down (the overlay already holds capture).
    DragStart,
    /// Feet position while held, screen px (the grab offset is kept, so the body never jumps to the cursor).
    Drag { feet: PointF },
    /// Button released after a drag (after a final `Drag` at the release point); `thrown` when speed >= `THROW_MIN_SPEED_LOGICAL`.
    Release { vel: PointF, thrown: bool },
    /// `SHAKE_REVERSALS` direction reversals within `SHAKE_WINDOW_MS` while dragging.
    Shake,
    /// Cursor entered the hand region.
    HandTouch,
    /// Two left clicks on the same region within the system double-click time (`set_double_click_ms`) and `DOUBLE_CLICK_SLOP_LOGICAL`;
    /// emitted after the second `Click`, once per pair (a third click starts a new pair). Spin or backflip.
    DoubleClick(Region),
    /// Mouse wheel over Giọt (head, body or cup): signed notches, positive = wheel forward. Puffs her up like a balloon.
    Wheel { notches: i32 },
    /// Small fast circles or zigzags on the body: `TICKLE_REVERSALS` direction reversals within `TICKLE_WINDOW_MS`, each swing under
    /// `TICKLE_MAX_SWING_LOGICAL`; once per session (a pause of `TICKLE_WINDOW_MS` ends it). The giggle fit.
    Tickle,
    /// The cursor stayed on the body, still within `LINGER_SLOP_LOGICAL`, for `LINGER_MS` (once per rest): the shy blush.
    Linger { ms: u64 },
    /// The cursor circled Giọt outside her body within `ORBIT_RADIUS_LOGICAL` for `ORBIT_TURNS` turns (once per circling); `clockwise` on screen.
    Orbit { clockwise: bool },
    // The ten 0.2.0 gestures (docs/arch/architecture.md § Interactions); thresholds are `tuning::` constants, each recognizer has its own test.
    /// Three left clicks on one region, each within the double-click time of the last (emitted after the third `Click`).
    TripleClick(Region),
    /// Left button held still on the body for `HOLD_MS` without dragging (once per press): a squeeze.
    Hold { ms: u64 },
    /// A fast short stroke across the body or head with no button down (speed over `FLICK_MIN_SPEED_LOGICAL`): a flick; `dir` is the unit direction.
    Flick { dir: PointF },
    /// The cursor rested on the cup for `CUP_LINGER_MS`: Giọt offers a sip.
    CupLinger { ms: u64 },
    /// Slow back-and-forth strokes (under `SLOW_STROKE_MAX_SPEED_LOGICAL`) across the body, `SLOW_STROKE_REVERSALS` times: a massage.
    SlowStroke,
    /// Two right clicks on Giọt within the double-click time.
    DoubleRightClick,
    /// Right button held on Giọt for `RIGHT_HOLD_MS`.
    RightHold { ms: u64 },
    /// While dragging, the cursor circled `DRAG_CIRCLE_TURNS` turns around the grab point: a spin ride.
    DragCircle { clockwise: bool },
    /// While dragging, `VSHAKE_REVERSALS` vertical reversals within `SHAKE_WINDOW_MS`: a boing.
    VerticalShake,
    /// The cursor rested on the head (not the body) for `HEAD_REST_MS`: leaning on the cursor.
    HeadRest { ms: u64 },
}

#[derive(Clone, Debug, Default)]
pub struct Interaction {
    press: Option<Press>,
    right_press: Option<RightPress>,
    pokes: Pokes,
    pet: Option<Pet>,
    in_hand: bool,
    /// System double-click time in ms; 0 = `tuning::DOUBLE_CLICK_MS_FALLBACK`.
    double_click_ms: u32,
    last_click: Option<LastClick>,
    tickle: Option<Tickle>,
    rest: Option<Rest>,
    orbit: Option<Orbit>,
    flick_prev: Option<(PointF, u64)>,
    flick_ready_at: u64,
    slow: Option<SlowStroke>,
    last_right: Option<(u64, PointF)>,
    /// Physical px per logical px; 0 until `feed` or `set_scale` tells (read as 1).
    scale: f32,
}

impl Interaction {
    pub fn new() -> Interaction {
        Interaction::default()
    }

    /// `hits` and `feet` are the actor's current screen-space hit regions and feet anchor; `scale` converts logical thresholds.
    pub fn feed(&mut self, ev: &MouseEvent, hits: &HitRegions, feet: PointF, scale: f32) -> Vec<Gesture> {
        self.scale = scale;
        let mut out = Vec::new();
        let (p, t) = (ev.pos, ev.t_ms);
        match ev.kind {
            MouseKind::Move => self.on_move(p, t, hits, scale, &mut out),
            MouseKind::LeftDown => self.on_left_down(p, t, hits, feet, scale, &mut out),
            MouseKind::LeftUp => self.end_press(p, t, &mut out),
            MouseKind::CaptureLost if self.dragging() => self.end_press(p, t, &mut out),
            MouseKind::CaptureLost => {}
            MouseKind::RightDown => self.right_press = (self.press.is_none() && hits.hit(p).is_some()).then_some(RightPress { held_fired: false, t }),
            MouseKind::RightUp => {
                let held = self.right_press.take();
                if held.is_some_and(|r| !r.held_fired) && self.press.is_none() && hits.hit(p).is_some() {
                    out.push(Gesture::RightClick);
                    self.double_right_click(p, t, &mut out);
                }
            }
            MouseKind::Leave => {
                self.in_hand = false;
                self.flick_prev = None;
            }
            MouseKind::Wheel(notches) => {
                if notches != 0 && hits.hit(p).is_some() {
                    out.push(Gesture::Wheel { notches: i32::from(notches) });
                }
            }
        }
        out
    }

    /// Per-frame `FrameInput::left_down`: released while pressed means no layer saw the `LeftUp`, so the press ends at `cursor` as a `LeftUp` would (drag -> `Release`, press -> `Click`).
    pub fn observe_button(&mut self, left_down: bool, cursor: PointF, t_ms: u64) -> Vec<Gesture> {
        let mut out = Vec::new();
        if !left_down {
            self.end_press(cursor, t_ms, &mut out);
        }
        out
    }

    /// Per-frame cursor observation (hover-only effects such as `HandTouch`).
    pub fn observe_cursor(&mut self, cursor: PointF, hits: &HitRegions, t_ms: u64) -> Vec<Gesture> {
        let mut out = Vec::new();
        self.hold_timers(cursor, t_ms, &mut out);
        if self.press.is_none() {
            self.expire_pet(t_ms);
            self.touch_hand(cursor, hits, &mut out);
            self.linger(cursor, hits, t_ms, &mut out);
            self.orbit(cursor, hits, t_ms, &mut out);
        } else {
            self.rest = None;
            self.orbit = None;
        }
        out
    }

    /// The two held-button gestures count time, so they fire from the per-frame observation.
    fn hold_timers(&mut self, cursor: PointF, t: u64, out: &mut Vec<Gesture>) {
        if let Some(press) = self.press.as_mut().filter(|p| p.drag.is_none() && p.region == Region::Body && !p.hold_fired) {
            let ms = t.saturating_sub(press.t);
            if ms >= HOLD_MS && cursor.dist(press.origin) < DRAG_START_LOGICAL * press.scale {
                press.hold_fired = true;
                out.push(Gesture::Hold { ms });
            }
        }
        if let Some(right) = self.right_press.as_mut().filter(|r| !r.held_fired) {
            let ms = t.saturating_sub(right.t);
            if ms >= RIGHT_HOLD_MS {
                right.held_fired = true;
                out.push(Gesture::RightHold { ms });
            }
        }
    }

    /// The actor's scale for the cursor-only gestures (`Linger`, `Orbit`), which have no event to carry it; `feed` sets it too.
    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
    }

    /// The system double-click time (`FrameInput::double_click_ms`), set before the frame's events are fed; 0 uses the fallback.
    pub fn set_double_click_ms(&mut self, ms: u32) {
        self.double_click_ms = ms;
    }

    pub fn dragging(&self) -> bool {
        self.press.as_ref().is_some_and(|p| p.drag.is_some())
    }

    /// New appearance: forget every gesture in progress without emitting anything.
    pub fn reset(&mut self) {
        *self = Interaction::default();
    }

    fn on_move(&mut self, p: PointF, t: u64, hits: &HitRegions, scale: f32, out: &mut Vec<Gesture>) {
        let Some(press) = self.press.as_mut() else {
            self.expire_pet(t);
            self.touch_hand(p, hits, out);
            self.flick(p, t, hits, scale, out);
            self.stroke(p, t, hits, scale, out);
            self.tickle(p, t, hits, scale, out);
            self.slow_stroke(p, t, hits, scale, out);
            return;
        };
        press.velocity.sample(p, t);
        let feet = p.offset(press.grab.x, press.grab.y);
        match press.drag.as_mut() {
            Some(motion) => {
                out.push(Gesture::Drag { feet });
                match motion.swing(p, t, press.scale) {
                    DragMotion::Shake => out.push(Gesture::Shake),
                    DragMotion::Vertical => out.push(Gesture::VerticalShake),
                    DragMotion::Circle { clockwise } => out.push(Gesture::DragCircle { clockwise }),
                    DragMotion::None => {}
                }
            }
            None if p.dist(press.origin) >= DRAG_START_LOGICAL * press.scale => {
                let mut shake = Shake::default();
                shake.swing(press.origin, t, press.scale);
                shake.swing(p, t, press.scale);
                press.drag = Some(shake);
                self.pokes = Pokes::default();
                self.last_click = None;
                out.push(Gesture::DragStart);
                out.push(Gesture::Drag { feet });
            }
            None => {}
        }
    }

    fn on_left_down(&mut self, p: PointF, t: u64, hits: &HitRegions, feet: PointF, scale: f32, out: &mut Vec<Gesture>) {
        if self.dragging() {
            self.end_press(p, t, out);
        }
        self.right_press = None;
        self.pet = None;
        self.flick_prev = None;
        self.press = hits.hit(p).map(|region| Press {
            region,
            origin: p,
            grab: PointF::new(feet.x - p.x, feet.y - p.y),
            scale,
            velocity: Velocity::at(p, t),
            drag: None,
            hold_fired: false,
            t,
        });
    }

    fn end_press(&mut self, p: PointF, t: u64, out: &mut Vec<Gesture>) {
        let Some(mut press) = self.press.take() else { return };
        if press.hold_fired {
            return;
        }
        if press.drag.is_none() {
            out.push(Gesture::Click(press.region));
            self.double_click(&press, out);
            if press.region == Region::Body {
                self.poke(t, out);
            }
            return;
        }
        press.velocity.sample(p, t);
        let vel = press.velocity.vel;
        out.push(Gesture::Drag { feet: p.offset(press.grab.x, press.grab.y) });
        out.push(Gesture::Release { vel, thrown: vel.len() >= THROW_MIN_SPEED_LOGICAL * press.scale });
    }

    fn double_click(&mut self, press: &Press, out: &mut Vec<Gesture>) {
        let limit = u64::from(if self.double_click_ms == 0 { DOUBLE_CLICK_MS_FALLBACK } else { self.double_click_ms });
        let slop = DOUBLE_CLICK_SLOP_LOGICAL * press.scale;
        let chain = self
            .last_click
            .take()
            .filter(|prev| prev.region == press.region && press.t.saturating_sub(prev.t) <= limit && prev.pos.dist(press.origin) <= slop)
            .map_or(1, |prev| prev.count + 1);
        match chain {
            2 => out.push(Gesture::DoubleClick(press.region)),
            3 => out.push(Gesture::TripleClick(press.region)),
            _ => {}
        }
        let next_count = if chain >= 3 { 1 } else { chain };
        self.last_click = Some(LastClick { region: press.region, t: press.t, pos: press.origin, count: next_count });
    }

    fn double_right_click(&mut self, p: PointF, t: u64, out: &mut Vec<Gesture>) {
        let limit = u64::from(if self.double_click_ms == 0 { DOUBLE_CLICK_MS_FALLBACK } else { self.double_click_ms });
        let paired = self.last_right.take().is_some_and(|(prev_t, prev)| t.saturating_sub(prev_t) <= limit && prev.dist(p) <= DOUBLE_CLICK_SLOP_LOGICAL * self.scale());
        if paired {
            out.push(Gesture::DoubleRightClick);
        } else {
            self.last_right = Some((t, p));
        }
    }

    /// A fast short stroke across the body or head with no button down: one cursor step over the speed limit, then a short cooldown.
    fn flick(&mut self, p: PointF, t: u64, hits: &HitRegions, scale: f32, out: &mut Vec<Gesture>) {
        let on_her = |q: PointF| matches!(hits.hit(q), Some(Region::Body | Region::Head));
        let Some((q, qt)) = self.flick_prev.replace((p, t)) else { return };
        let dt = t.saturating_sub(qt);
        let step = p.dist(q);
        if dt == 0 || dt > FLICK_MAX_STEP_MS || t < self.flick_ready_at || step < FLICK_MIN_STEP_LOGICAL * scale || !on_her(p) || !on_her(q) {
            return;
        }
        if step * 1000.0 / dt as f32 >= FLICK_MIN_SPEED_LOGICAL * scale {
            self.flick_ready_at = t + FLICK_COOLDOWN_MS;
            out.push(Gesture::Flick { dir: PointF::new((p.x - q.x) / step, (p.y - q.y) / step) });
        }
    }

    /// Slow long strokes on the body: `SLOW_STROKE_REVERSALS` reversals without ever moving faster than `SLOW_STROKE_MAX_SPEED_LOGICAL`.
    fn slow_stroke(&mut self, p: PointF, t: u64, hits: &HitRegions, scale: f32, out: &mut Vec<Gesture>) {
        if hits.hit(p) != Some(Region::Body) {
            self.slow = None;
            return;
        }
        let mut s = self.slow.filter(|s| t.saturating_sub(s.last_t) <= SLOW_STROKE_IDLE_MS).unwrap_or_else(|| SlowStroke::at(p, t));
        let dt = t.saturating_sub(s.last_t);
        let too_fast = dt > 0 && p.dist(s.last) * 1000.0 / dt as f32 > SLOW_STROKE_MAX_SPEED_LOGICAL * scale;
        (s.last, s.last_t) = (p, t);
        if too_fast {
            s.reversals = Recent::default();
        } else {
            let min = SLOW_STROKE_MIN_SWING_LOGICAL * scale;
            for reversed in [s.x.push(p.x, min), s.y.push(p.y, min)] {
                if reversed {
                    s.reversals.push(t);
                }
            }
        }
        if !s.fired && s.reversals.spans_within(SLOW_STROKE_WINDOW_MS) {
            s.fired = true;
            out.push(Gesture::SlowStroke);
        }
        self.slow = Some(s);
    }

    fn tickle(&mut self, p: PointF, t: u64, hits: &HitRegions, scale: f32, out: &mut Vec<Gesture>) {
        if !hits.body.is_some_and(|body| body.contains(p)) {
            self.tickle = None;
            return;
        }
        let mut tickle = self.tickle.filter(|s| t.saturating_sub(s.last_t) <= TICKLE_WINDOW_MS).unwrap_or_default();
        tickle.last_t = t;
        let (min, max) = (TICKLE_MIN_SWING_LOGICAL * scale, TICKLE_MAX_SWING_LOGICAL * scale);
        for swing in [tickle.x.push_swing(p.x, min), tickle.y.push_swing(p.y, min)] {
            match swing {
                Some(len) if len <= max => tickle.reversals.push(t),
                Some(_) => tickle.reversals = Recent::default(),
                None => {}
            }
        }
        if !tickle.fired && tickle.reversals.spans_within(TICKLE_WINDOW_MS) {
            tickle.fired = true;
            out.push(Gesture::Tickle);
        }
        self.tickle = Some(tickle);
    }

    fn linger(&mut self, p: PointF, hits: &HitRegions, t: u64, out: &mut Vec<Gesture>) {
        let (region, needed) = match hits.hit(p) {
            Some(Region::Body) => (Region::Body, LINGER_MS),
            Some(Region::Cup) => (Region::Cup, CUP_LINGER_MS),
            Some(Region::Head) => (Region::Head, HEAD_REST_MS),
            _ => {
                self.rest = None;
                return;
            }
        };
        let slop = LINGER_SLOP_LOGICAL * self.scale();
        let mut rest = self
            .rest
            .filter(|r| r.region == region && p.dist(r.anchor) <= slop && t.saturating_sub(r.last_t) <= OBSERVE_MAX_GAP_MS)
            .unwrap_or(Rest { region, anchor: p, since: t, last_t: t, fired: false });
        rest.last_t = t;
        let ms = t.saturating_sub(rest.since);
        if !rest.fired && ms >= needed {
            rest.fired = true;
            out.push(match region {
                Region::Cup => Gesture::CupLinger { ms },
                Region::Head => Gesture::HeadRest { ms },
                _ => Gesture::Linger { ms },
            });
        }
        self.rest = Some(rest);
    }

    fn orbit(&mut self, p: PointF, hits: &HitRegions, t: u64, out: &mut Vec<Gesture>) {
        let Some(center) = hits.bounds().map(|b| b.center()) else {
            self.orbit = None;
            return;
        };
        let (dx, dy) = (p.x - center.x, p.y - center.y);
        let dist = dx.hypot(dy);
        if hits.hit(p).is_some() || dist < 1.0 || dist > ORBIT_RADIUS_LOGICAL * self.scale() {
            self.orbit = None;
            return;
        }
        let angle = dy.atan2(dx);
        let mut orbit = self
            .orbit
            .filter(|o| t.saturating_sub(o.last_t) <= OBSERVE_MAX_GAP_MS)
            .unwrap_or(Orbit { prev: angle, sum: 0.0, started: t, last_t: t, fired: false });
        if t.saturating_sub(orbit.started) > ORBIT_WINDOW_MS {
            orbit = Orbit { sum: 0.0, started: t, ..orbit };
        }
        orbit.sum += (angle - orbit.prev + PI).rem_euclid(TAU) - PI;
        orbit.prev = angle;
        orbit.last_t = t;
        if !orbit.fired && orbit.sum.abs() >= ORBIT_TURNS * TAU {
            orbit.fired = true;
            out.push(Gesture::Orbit { clockwise: orbit.sum > 0.0 });
        }
        self.orbit = Some(orbit);
    }

    fn scale(&self) -> f32 {
        if self.scale > 0.0 {
            self.scale
        } else {
            1.0
        }
    }

    fn poke(&mut self, t: u64, out: &mut Vec<Gesture>) {
        if self.pokes.last_t.is_none_or(|last| t.saturating_sub(last) > POKE_STREAK_GAP_MS) {
            self.pokes = Pokes::default();
        }
        let pokes = &mut self.pokes;
        pokes.streak += 1;
        pokes.last_t = Some(t);
        pokes.recent.push(t);
        out.push(Gesture::Poke { streak: pokes.streak });
        if pokes.streak == POKE_SULK_STREAK {
            out.push(Gesture::PokeSulk);
        }
        if pokes.recent.spans_within(POKE_SPLIT_WINDOW_MS) {
            out.push(Gesture::PokeSplit);
            self.pokes = Pokes::default();
        }
    }

    fn stroke(&mut self, p: PointF, t: u64, hits: &HitRegions, scale: f32, out: &mut Vec<Gesture>) {
        let Some(head) = hits.head else { return };
        if !head.inflate(head.width() * PET_ZONE_MARGIN).contains(p) {
            return;
        }
        let pet = self.pet.get_or_insert_with(|| Pet::new(t));
        pet.last_t = t;
        if !pet.swing.push(p.x, PET_MIN_SWING_LOGICAL * scale) {
            return;
        }
        pet.strokes += 1;
        out.push(Gesture::PetStroke { strokes: pet.strokes });
        if !pet.petted && pet.strokes >= PET_DIRECTION_CHANGES {
            pet.petted = true;
            out.push(Gesture::Petted);
        }
        if pet.petted && !pet.too_long && t.saturating_sub(pet.started) >= PET_TOO_LONG_MS {
            pet.too_long = true;
            out.push(Gesture::PetTooLong);
        }
    }

    fn expire_pet(&mut self, t: u64) {
        if self.pet.is_some_and(|pet| t.saturating_sub(pet.last_t) > PET_IDLE_END_MS) {
            self.pet = None;
        }
    }

    fn touch_hand(&mut self, p: PointF, hits: &HitRegions, out: &mut Vec<Gesture>) {
        let inside = hits.hand.is_some_and(|hand| hand.contains(p));
        if inside && !self.in_hand {
            out.push(Gesture::HandTouch);
        }
        self.in_hand = inside;
    }
}

/// Left button went down on a region and has not come up yet.
#[derive(Clone, Copy, Debug)]
struct Press {
    region: Region,
    origin: PointF,
    /// Feet minus cursor at the press.
    grab: PointF,
    scale: f32,
    velocity: Velocity,
    /// `Some` once the pointer moved past the drag threshold.
    drag: Option<Shake>,
    /// `Hold` fired: the release is no click.
    hold_fired: bool,
    /// Time of the press.
    t: u64,
}

#[derive(Clone, Copy, Debug)]
struct RightPress {
    held_fired: bool,
    t: u64,
}

/// Slow strokes on the body so far.
#[derive(Clone, Copy, Debug)]
struct SlowStroke {
    x: Swing,
    y: Swing,
    reversals: Recent<{ SLOW_STROKE_REVERSALS as usize }>,
    last: PointF,
    last_t: u64,
    fired: bool,
}

impl SlowStroke {
    fn at(p: PointF, t: u64) -> SlowStroke {
        SlowStroke { x: Swing::default(), y: Swing::default(), reversals: Recent::default(), last: p, last_t: t, fired: false }
    }
}

/// The previous click, kept to pair a second one with it.
#[derive(Clone, Copy, Debug)]
struct LastClick {
    region: Region,
    t: u64,
    pos: PointF,
    /// Clicks in the chain so far (1 = a lone click, 2 = a double).
    count: u8,
}

#[derive(Clone, Copy, Debug, Default)]
struct Tickle {
    x: Swing,
    y: Swing,
    reversals: Recent<{ TICKLE_REVERSALS as usize }>,
    last_t: u64,
    fired: bool,
}

/// The cursor resting on Giọt since `since`.
#[derive(Clone, Copy, Debug)]
struct Rest {
    region: Region,
    anchor: PointF,
    since: u64,
    last_t: u64,
    fired: bool,
}

/// The cursor circling Giọt: `sum` is the signed angle swept (positive = clockwise on screen).
#[derive(Clone, Copy, Debug)]
struct Orbit {
    prev: f32,
    sum: f32,
    started: u64,
    last_t: u64,
    fired: bool,
}

/// Exponentially smoothed pointer velocity, px/s; a pause before release decays it toward zero.
#[derive(Clone, Copy, Debug)]
struct Velocity {
    last: PointF,
    last_t: u64,
    vel: PointF,
}

impl Velocity {
    fn at(p: PointF, t: u64) -> Velocity {
        Velocity { last: p, last_t: t, vel: PointF::default() }
    }

    fn sample(&mut self, p: PointF, t: u64) {
        let dt_ms = t.saturating_sub(self.last_t);
        if dt_ms == 0 {
            // Keep the older anchor: the next sample then spans both moves.
            return;
        }
        let dt = dt_ms as f32;
        let a = 1.0 - (-dt / VELOCITY_TAU_MS).exp();
        let inst = PointF::new((p.x - self.last.x) * 1000.0 / dt, (p.y - self.last.y) * 1000.0 / dt);
        self.vel = PointF::new(self.vel.x + (inst.x - self.vel.x) * a, self.vel.y + (inst.y - self.vel.y) * a);
        self.last = p;
        self.last_t = t;
    }
}

/// What one drag sample made of the path so far.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DragMotion {
    None,
    Shake,
    Vertical,
    Circle { clockwise: bool },
}

/// The drag path: horizontal reversals (shake), vertical reversals (boing) and the turning of its heading (spin ride). One sample yields at most one of them.
#[derive(Clone, Copy, Debug, Default)]
struct Shake {
    x: Swing,
    y: Swing,
    reversals: Recent<{ SHAKE_REVERSALS as usize }>,
    vertical: Recent<{ VSHAKE_REVERSALS as usize }>,
    circle: Circle,
}

/// Signed heading change summed along the path (positive = clockwise on screen).
#[derive(Clone, Copy, Debug, Default)]
struct Circle {
    last: Option<PointF>,
    heading: Option<f32>,
    sum: f32,
    started: u64,
}

impl Circle {
    /// The turns swept so far, in radians, after taking `p` into the path.
    fn push(&mut self, p: PointF, t: u64, scale: f32) -> f32 {
        let Some(last) = self.last else {
            self.last = Some(p);
            self.started = t;
            return self.sum;
        };
        if p.dist(last) < CIRCLE_STEP_LOGICAL * scale {
            return self.sum;
        }
        let heading = (p.y - last.y).atan2(p.x - last.x);
        if let Some(prev) = self.heading {
            let turn = (heading - prev + PI).rem_euclid(TAU) - PI;
            if turn.abs() > CIRCLE_MAX_TURN || t.saturating_sub(self.started) > CIRCLE_WINDOW_MS {
                (self.sum, self.started) = (0.0, t);
            } else {
                self.sum += turn;
            }
        }
        (self.last, self.heading) = (Some(p), Some(heading));
        self.sum
    }
}

impl Shake {
    fn swing(&mut self, p: PointF, t: u64, scale: f32) -> DragMotion {
        let swept = self.circle.push(p, t, scale);
        let min = SHAKE_MIN_SWING_LOGICAL * scale;
        let (x_reversed, y_reversed) = (self.x.push(p.x, min), self.y.push(p.y, min));
        if swept.abs() >= PI {
            self.reversals = Recent::default();
            self.vertical = Recent::default();
            if swept.abs() >= DRAG_CIRCLE_TURNS * TAU {
                self.circle.sum = 0.0;
                return DragMotion::Circle { clockwise: swept > 0.0 };
            }
            return DragMotion::None;
        }
        if x_reversed {
            self.reversals.push(t);
        }
        if y_reversed {
            self.vertical.push(t);
        }
        let shaken = self.reversals.spans_within(SHAKE_WINDOW_MS);
        let boinged = self.vertical.spans_within(SHAKE_WINDOW_MS);
        if shaken || boinged {
            self.reversals = Recent::default();
            self.vertical = Recent::default();
        }
        match (shaken, boinged) {
            (true, _) => DragMotion::Shake,
            (false, true) => DragMotion::Vertical,
            _ => DragMotion::None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Pokes {
    streak: u32,
    last_t: Option<u64>,
    recent: Recent<{ POKE_SPLIT_STREAK as usize }>,
}

#[derive(Clone, Copy, Debug)]
struct Pet {
    swing: Swing,
    strokes: u32,
    started: u64,
    last_t: u64,
    petted: bool,
    too_long: bool,
}

impl Pet {
    fn new(t: u64) -> Pet {
        Pet { swing: Swing::default(), strokes: 0, started: t, last_t: t, petted: false, too_long: false }
    }
}

/// Direction along one axis; a reversal is a move back by at least `min_swing` from the furthest point reached.
#[derive(Clone, Copy, Debug, Default)]
struct Swing {
    primed: bool,
    /// -1, 0 (no direction yet) or 1.
    dir: f32,
    /// Furthest point in `dir`, or the first sample while `dir` is 0.
    extreme: f32,
    /// Where the current run began (the previous turning point).
    start: f32,
}

impl Swing {
    /// `true` when `v` reverses the direction.
    fn push(&mut self, v: f32, min_swing: f32) -> bool {
        self.push_swing(v, min_swing).is_some()
    }

    /// The length of the run that `v` just ended by reversing the direction.
    fn push_swing(&mut self, v: f32, min_swing: f32) -> Option<f32> {
        if !self.primed {
            *self = Swing { primed: true, dir: 0.0, extreme: v, start: v };
            return None;
        }
        let d = v - self.extreme;
        if self.dir == 0.0 {
            if d.abs() >= min_swing {
                self.dir = d.signum();
                self.extreme = v;
            }
            return None;
        }
        if d * self.dir > 0.0 {
            self.extreme = v;
            return None;
        }
        if -d * self.dir < min_swing {
            return None;
        }
        let length = (self.extreme - self.start).abs();
        self.dir = -self.dir;
        self.start = self.extreme;
        self.extreme = v;
        Some(length)
    }
}

/// The last `N` timestamps, oldest first.
#[derive(Clone, Copy, Debug)]
struct Recent<const N: usize> {
    times: [u64; N],
    len: usize,
}

impl<const N: usize> Default for Recent<N> {
    fn default() -> Self {
        Recent { times: [0; N], len: 0 }
    }
}

impl<const N: usize> Recent<N> {
    fn push(&mut self, t: u64) {
        if self.len == N {
            self.times.rotate_left(1);
            self.len -= 1;
        }
        self.times[self.len] = t;
        self.len += 1;
    }

    /// All `N` slots filled, oldest to newest within `window_ms`.
    fn spans_within(&self, window_ms: u64) -> bool {
        match (self.times.first(), self.times.last()) {
            (Some(oldest), Some(newest)) if self.len == N => newest.saturating_sub(*oldest) <= window_ms,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::LayerId;
    use crate::geom::RectF;
    use MouseKind::{CaptureLost, LeftDown, LeftUp, Move, RightDown, RightUp};

    const FEET: PointF = PointF::new(150.0, 240.0);
    const HEAD: (f32, f32) = (150.0, 140.0);
    const BODY: (f32, f32) = (150.0, 210.0);
    const CUP: (f32, f32) = (205.0, 210.0);

    fn hits() -> HitRegions {
        HitRegions {
            head: Some(RectF::new(100.0, 100.0, 200.0, 180.0)),
            body: Some(RectF::new(110.0, 180.0, 190.0, 240.0)),
            cup: Some(RectF::new(190.0, 190.0, 220.0, 230.0)),
            hand: None,
        }
    }

    fn feed_at(i: &mut Interaction, kind: MouseKind, (x, y): (f32, f32), t: u64, scale: f32) -> Vec<Gesture> {
        i.feed(&MouseEvent { layer: LayerId::Giot, kind, pos: PointF::new(x, y), t_ms: t }, &hits(), FEET, scale)
    }

    fn feed(i: &mut Interaction, kind: MouseKind, at: (f32, f32), t: u64) -> Vec<Gesture> {
        feed_at(i, kind, at, t, 1.0)
    }

    fn click(i: &mut Interaction, at: (f32, f32), t: u64) -> Vec<Gesture> {
        let mut g = feed(i, LeftDown, at, t);
        g.extend(feed(i, LeftUp, at, t + 50));
        g
    }

    fn count(gestures: &[Gesture], want: Gesture) -> usize {
        gestures.iter().filter(|g| **g == want).count()
    }

    fn release(gestures: &[Gesture]) -> Option<(PointF, bool)> {
        gestures.iter().find_map(|g| if let Gesture::Release { vel, thrown } = *g { Some((vel, thrown)) } else { None })
    }

    /// Press on the body and move straight to the right past the drag threshold.
    fn start_drag(i: &mut Interaction, t: u64) {
        feed(i, LeftDown, BODY, t);
        assert_eq!(feed(i, Move, (BODY.0 + 20.0, BODY.1), t + 10)[0], Gesture::DragStart);
    }

    #[test]
    fn clicks_map_to_regions_and_only_body_clicks_poke() {
        let mut i = Interaction::new();
        assert_eq!(click(&mut i, CUP, 0), vec![Gesture::Click(Region::Cup)]);
        assert_eq!(click(&mut i, HEAD, 5_000), vec![Gesture::Click(Region::Head)]);
        assert_eq!(click(&mut i, BODY, 10_000), vec![Gesture::Click(Region::Body), Gesture::Poke { streak: 1 }]);
        assert!(click(&mut i, (400.0, 400.0), 15_000).is_empty());
    }

    #[test]
    fn five_pokes_in_a_row_sulk_and_a_pause_restarts_the_streak() {
        let mut i = Interaction::new();
        let mut all = Vec::new();
        for k in 0..5 {
            all.extend(click(&mut i, BODY, k * POKE_STREAK_GAP_MS));
        }
        assert_eq!(count(&all, Gesture::Poke { streak: POKE_SULK_STREAK }), 1);
        assert_eq!(count(&all, Gesture::PokeSulk), 1);
        let last_poke = 4 * POKE_STREAK_GAP_MS + 50;
        let after_pause = click(&mut i, BODY, last_poke + POKE_STREAK_GAP_MS - 50 + 1);
        assert_eq!(after_pause, vec![Gesture::Click(Region::Body), Gesture::Poke { streak: 1 }]);
    }

    #[test]
    fn ten_fast_pokes_split_but_ten_slow_ones_only_sulk() {
        let mut fast = Interaction::new();
        let gestures: Vec<_> = (0..10).flat_map(|k| click(&mut fast, BODY, k * 250)).collect();
        assert_eq!(count(&gestures, Gesture::PokeSulk), 1);
        assert_eq!(count(&gestures, Gesture::PokeSplit), 1);
        assert_eq!(gestures.last(), Some(&Gesture::PokeSplit));
        assert!(click(&mut fast, BODY, 2_600).contains(&Gesture::Poke { streak: 1 }), "a split starts a new streak");

        let mut slow = Interaction::new();
        let gestures: Vec<_> = (0..12).flat_map(|k| click(&mut slow, BODY, k * 1_000)).collect();
        assert_eq!(count(&gestures, Gesture::PokeSulk), 1);
        assert_eq!(count(&gestures, Gesture::PokeSplit), 0);
        assert!(gestures.contains(&Gesture::Poke { streak: 12 }));
    }

    #[test]
    fn drag_starts_past_the_scaled_threshold_and_keeps_the_grab_offset() {
        let mut i = Interaction::new();
        assert!(feed(&mut i, LeftDown, BODY, 0).is_empty());
        assert!(feed(&mut i, Move, (BODY.0 + 3.0, BODY.1 + 2.0), 10).is_empty());
        assert!(!i.dragging());
        let g = feed(&mut i, Move, (BODY.0 + 10.0, BODY.1), 20);
        assert_eq!(g, vec![Gesture::DragStart, Gesture::Drag { feet: PointF::new(FEET.x + 10.0, FEET.y) }]);
        assert!(i.dragging());
        assert_eq!(feed(&mut i, Move, (400.0, 100.0), 30), vec![Gesture::Drag { feet: PointF::new(400.0, 130.0) }]);

        let mut hi_dpi = Interaction::new();
        feed_at(&mut hi_dpi, LeftDown, BODY, 0, 2.0);
        assert!(feed_at(&mut hi_dpi, Move, (BODY.0 + 10.0, BODY.1), 20, 2.0).is_empty());
        assert_eq!(feed_at(&mut hi_dpi, Move, (BODY.0 + 13.0, BODY.1), 30, 2.0)[0], Gesture::DragStart);
    }

    #[test]
    fn press_outside_every_region_neither_clicks_nor_drags() {
        let mut i = Interaction::new();
        feed(&mut i, LeftDown, (400.0, 400.0), 0);
        assert!(feed(&mut i, Move, (600.0, 400.0), 20).is_empty());
        assert!(!i.dragging());
        assert!(feed(&mut i, LeftUp, (600.0, 400.0), 40).is_empty());
    }

    #[test]
    fn fast_release_is_a_throw_and_a_paused_release_is_a_drop() {
        let flick = |pause_ms: u64| {
            let mut i = Interaction::new();
            start_drag(&mut i, 0);
            let mut x = BODY.0 + 20.0;
            for k in 1..=10 {
                x += 25.0;
                feed(&mut i, Move, (x, BODY.1), 10 + k * 10);
            }
            let g = feed(&mut i, LeftUp, (x, BODY.1), 110 + pause_ms);
            assert!(!i.dragging());
            assert_eq!(g.first(), Some(&Gesture::Drag { feet: PointF::new(x, FEET.y) }));
            release(&g).expect("no release")
        };
        let (vel, thrown) = flick(5);
        assert!(thrown, "vel {vel:?}");
        assert!(vel.x > THROW_MIN_SPEED_LOGICAL && vel.y.abs() < 1.0);
        let (vel, thrown) = flick(400);
        assert!(!thrown && vel.len() < 50.0, "vel {vel:?}");
    }

    #[test]
    fn slow_drag_release_is_not_a_throw() {
        let mut i = Interaction::new();
        start_drag(&mut i, 0);
        for k in 1..=10 {
            feed(&mut i, Move, (BODY.0 + 20.0 + k as f32 * 3.0, BODY.1), 10 + k * 10);
        }
        let (vel, thrown) = release(&feed(&mut i, LeftUp, (BODY.0 + 50.0, BODY.1), 115)).expect("no release");
        assert!(!thrown && vel.x > 0.0);
    }

    #[test]
    fn shaking_back_and_forth_fast_makes_giot_dizzy() {
        let shake_every = |gap_ms: u64, swing: f32| {
            let mut i = Interaction::new();
            feed(&mut i, LeftDown, BODY, 0);
            let mut gestures = Vec::new();
            for k in 1..=9u64 {
                let x = if k % 2 == 1 { BODY.0 + swing } else { BODY.0 };
                gestures.extend(feed(&mut i, Move, (x, BODY.1), k * gap_ms));
            }
            assert!(i.dragging());
            gestures
        };
        assert_eq!(count(&shake_every(60, 40.0), Gesture::Shake), 2, "8 reversals = two shakes");
        assert_eq!(count(&shake_every(400, 40.0), Gesture::Shake), 0, "too slow");
        assert_eq!(count(&shake_every(60, 10.0), Gesture::Shake), 0, "jitter below the swing threshold");
    }

    #[test]
    fn hover_strokes_on_the_head_pet_giot_once_then_too_long() {
        let mut i = Interaction::new();
        let mut gestures = Vec::new();
        let mut t = 0;
        while t <= PET_TOO_LONG_MS + 200 {
            let x = if (t / 100) % 2 == 0 { 120.0 } else { 180.0 };
            let g = feed(&mut i, Move, (x, HEAD.1), t);
            if t == 400 {
                assert_eq!(g, vec![Gesture::PetStroke { strokes: 3 }, Gesture::Petted]);
            }
            gestures.extend(g);
            t += 100;
        }
        assert_eq!(count(&gestures, Gesture::PetStroke { strokes: 1 }), 1);
        assert_eq!(count(&gestures, Gesture::Petted), 1);
        assert_eq!(count(&gestures, Gesture::PetTooLong), 1);
        let too_long_at = gestures.iter().position(|g| *g == Gesture::PetTooLong);
        let strokes_before = gestures[..too_long_at.unwrap_or(0)].iter().filter(|g| matches!(g, Gesture::PetStroke { .. })).count() as u64;
        assert_eq!(strokes_before, PET_TOO_LONG_MS / 100 - 1, "fires on the first stroke at PET_TOO_LONG_MS");

        assert!(i.observe_cursor(PointF::new(120.0, HEAD.1), &hits(), t + PET_IDLE_END_MS + 1).is_empty());
        let resumed: Vec<_> = (0..3).flat_map(|k| feed(&mut i, Move, (if k % 2 == 0 { 120.0 } else { 180.0 }, HEAD.1), t + 2_000 + k * 100)).collect();
        assert_eq!(resumed, vec![Gesture::PetStroke { strokes: 1 }], "a new session counts from 1");
        assert_eq!(feed(&mut i, Move, (180.0, HEAD.1), t + 2_300), vec![Gesture::PetStroke { strokes: 2 }]);
        assert_eq!(feed(&mut i, Move, (120.0, HEAD.1), t + 2_400), vec![Gesture::PetStroke { strokes: 3 }, Gesture::Petted]);
    }

    #[test]
    fn hovering_the_body_or_tiny_wiggles_do_not_pet() {
        let mut i = Interaction::new();
        let body: Vec<_> = (0..10).flat_map(|k| feed(&mut i, Move, (if k % 2 == 0 { 120.0 } else { 180.0 }, 235.0), k * 100)).collect();
        assert!(body.is_empty());
        let wiggle: Vec<_> = (0..10).flat_map(|k| feed(&mut i, Move, (150.0 + (k % 2) as f32 * 5.0, HEAD.1), 2_000 + k * 100)).collect();
        assert!(wiggle.is_empty());
    }

    #[test]
    fn entering_the_raised_hand_touches_once_per_entry() {
        let mut h = hits();
        let mut i = Interaction::new();
        assert!(i.observe_cursor(PointF::new(240.0, 160.0), &h, 0).is_empty(), "no raised hand");
        h.hand = Some(RectF::new(220.0, 150.0, 250.0, 180.0));
        assert_eq!(i.observe_cursor(PointF::new(240.0, 160.0), &h, 33), vec![Gesture::HandTouch]);
        assert!(i.observe_cursor(PointF::new(245.0, 165.0), &h, 66).is_empty());
        assert!(i.observe_cursor(PointF::new(300.0, 300.0), &h, 99).is_empty());
        let ev = MouseEvent { layer: LayerId::Giot, kind: Move, pos: PointF::new(230.0, 170.0), t_ms: 110 };
        assert_eq!(i.feed(&ev, &h, FEET, 1.0), vec![Gesture::HandTouch]);
        assert!(i.observe_cursor(PointF::new(231.0, 170.0), &h, 132).is_empty(), "same entry seen twice");
        let leave = MouseEvent { kind: MouseKind::Leave, ..ev };
        assert!(i.feed(&leave, &h, FEET, 1.0).is_empty());
        assert_eq!(i.observe_cursor(PointF::new(231.0, 170.0), &h, 165), vec![Gesture::HandTouch]);
    }

    #[test]
    fn capture_lost_after_left_up_is_a_no_op() {
        let mut i = Interaction::new();
        click(&mut i, BODY, 0);
        assert!(feed(&mut i, CaptureLost, BODY, 60).is_empty());
        start_drag(&mut i, 1_000);
        assert!(release(&feed(&mut i, LeftUp, (300.0, 300.0), 1_100)).is_some());
        assert!(feed(&mut i, CaptureLost, (300.0, 300.0), 1_101).is_empty());
        assert!(!i.dragging());
        assert_eq!(click(&mut i, BODY, 1_200), vec![Gesture::Click(Region::Body), Gesture::Poke { streak: 1 }], "the drag broke the poke streak");
    }

    #[test]
    fn capture_lost_or_an_unseen_release_ends_the_drag() {
        let mut i = Interaction::new();
        start_drag(&mut i, 0);
        let g = feed(&mut i, CaptureLost, (500.0, 300.0), 40);
        assert_eq!(g.first(), Some(&Gesture::Drag { feet: PointF::new(500.0, 330.0) }));
        assert!(release(&g).is_some() && !i.dragging());

        start_drag(&mut i, 1_000);
        assert!(i.observe_button(true, PointF::new(500.0, 300.0), 1_033).is_empty());
        assert!(i.dragging());
        let g = i.observe_button(false, PointF::new(520.0, 300.0), 1_066);
        assert!(release(&g).is_some() && !i.dragging());
        assert!(i.observe_button(false, PointF::new(520.0, 300.0), 1_100).is_empty());

        feed(&mut i, LeftDown, CUP, 2_000);
        assert_eq!(i.observe_button(false, PointF::new(CUP.0, CUP.1), 2_033), vec![Gesture::Click(Region::Cup)]);
        assert!(feed(&mut i, LeftUp, CUP, 2_040).is_empty(), "the late LeftUp finds nothing to end");
    }

    #[test]
    fn a_new_press_during_a_drag_releases_it_first() {
        let mut i = Interaction::new();
        start_drag(&mut i, 0);
        let g = feed(&mut i, LeftDown, BODY, 500);
        assert!(release(&g).is_some());
        assert!(!i.dragging());
        assert_eq!(feed(&mut i, LeftUp, BODY, 550), vec![Gesture::Click(Region::Body), Gesture::Poke { streak: 1 }]);
    }

    #[test]
    fn right_click_needs_down_and_up_on_giot() {
        let mut i = Interaction::new();
        assert!(feed(&mut i, RightDown, BODY, 0).is_empty());
        assert_eq!(feed(&mut i, RightUp, HEAD, 50), vec![Gesture::RightClick]);
        feed(&mut i, RightDown, (400.0, 400.0), 100);
        assert!(feed(&mut i, RightUp, BODY, 150).is_empty());
        feed(&mut i, RightDown, BODY, 200);
        assert!(feed(&mut i, RightUp, (400.0, 400.0), 250).is_empty());
        assert!(feed(&mut i, RightUp, BODY, 300).is_empty(), "one down, one click");
    }

    #[test]
    fn reset_forgets_everything_silently() {
        let mut i = Interaction::new();
        click(&mut i, BODY, 0);
        start_drag(&mut i, 100);
        i.reset();
        assert!(!i.dragging());
        assert!(feed(&mut i, LeftUp, BODY, 200).is_empty());
        assert_eq!(click(&mut i, BODY, 300), vec![Gesture::Click(Region::Body), Gesture::Poke { streak: 1 }]);
    }

    #[test]
    fn two_quick_clicks_on_one_region_double_click_once() {
        let mut i = Interaction::new();
        assert_eq!(click(&mut i, BODY, 0), vec![Gesture::Click(Region::Body), Gesture::Poke { streak: 1 }]);
        let pair = click(&mut i, BODY, 300);
        assert_eq!(pair, vec![Gesture::Click(Region::Body), Gesture::DoubleClick(Region::Body), Gesture::Poke { streak: 2 }]);
        assert!(!click(&mut i, BODY, 600).contains(&Gesture::DoubleClick(Region::Body)), "a third click starts a new pair");
        assert!(click(&mut i, BODY, 800).contains(&Gesture::DoubleClick(Region::Body)));

        let mut slow = Interaction::new();
        click(&mut slow, BODY, 0);
        assert!(!click(&mut slow, BODY, 700).contains(&Gesture::DoubleClick(Region::Body)), "past the fallback double-click time");
        let mut tight = Interaction::new();
        tight.set_double_click_ms(200);
        click(&mut tight, BODY, 0);
        assert!(!click(&mut tight, BODY, 300).contains(&Gesture::DoubleClick(Region::Body)), "past the system double-click time");
        let mut apart = Interaction::new();
        click(&mut apart, BODY, 0);
        assert!(!click(&mut apart, (BODY.0 + 20.0, BODY.1), 200).contains(&Gesture::DoubleClick(Region::Body)), "beyond the slop");
        let mut mixed = Interaction::new();
        click(&mut mixed, BODY, 0);
        assert!(!click(&mut mixed, HEAD, 200).iter().any(|g| matches!(g, Gesture::DoubleClick(_))), "other region");
    }

    #[test]
    fn wheel_counts_only_over_giot() {
        let mut i = Interaction::new();
        assert_eq!(feed(&mut i, MouseKind::Wheel(2), BODY, 0), vec![Gesture::Wheel { notches: 2 }]);
        assert_eq!(feed(&mut i, MouseKind::Wheel(-3), HEAD, 10), vec![Gesture::Wheel { notches: -3 }]);
        assert!(feed(&mut i, MouseKind::Wheel(1), (400.0, 400.0), 20).is_empty());
    }

    #[test]
    fn small_fast_zigzag_on_the_body_tickles_once() {
        let zigzag = |swing: f32, gap_ms: u64, moves: u64| {
            let mut i = Interaction::new();
            (0..moves).flat_map(|k| feed(&mut i, Move, (BODY.0 + if k % 2 == 0 { 0.0 } else { swing }, BODY.1), k * gap_ms)).collect::<Vec<_>>()
        };
        assert_eq!(count(&zigzag(12.0, 60, 30), Gesture::Tickle), 1);
        assert_eq!(count(&zigzag(3.0, 60, 30), Gesture::Tickle), 0, "jitter below the swing threshold");
        assert_eq!(count(&zigzag(40.0, 60, 30), Gesture::Tickle), 0, "strokes too wide");
        assert_eq!(count(&zigzag(12.0, 400, 30), Gesture::Tickle), 0, "too slow");

        let mut i = Interaction::new();
        let off_body: Vec<_> = (0..30).flat_map(|k| feed(&mut i, Move, (400.0 + if k % 2 == 0 { 0.0 } else { 12.0 }, 400.0), k * 60)).collect();
        assert!(off_body.is_empty());
    }

    #[test]
    fn resting_the_cursor_on_giot_lingers_once() {
        let mut i = Interaction::new();
        let at = PointF::new(BODY.0, BODY.1);
        let fired: Vec<_> = (0..40u64).flat_map(|k| i.observe_cursor(at, &hits(), k * 100)).collect();
        assert_eq!(fired.len(), 1);
        assert!(matches!(fired[0], Gesture::Linger { ms } if ms >= LINGER_MS));

        let mut drifting = Interaction::new();
        let none: Vec<_> = (0..60u64).flat_map(|k| drifting.observe_cursor(PointF::new(BODY.0 + k as f32 * 2.0 % 40.0, BODY.1), &hits(), k * 100)).collect();
        assert!(none.is_empty(), "a moving cursor never lingers");

        let mut away = Interaction::new();
        let none: Vec<_> = (0..60u64).flat_map(|k| away.observe_cursor(PointF::new(400.0, 400.0), &hits(), k * 100)).collect();
        assert!(none.is_empty());
        let late = away.observe_cursor(at, &hits(), 100_000);
        assert!(late.is_empty(), "a long unobserved gap does not count as resting");
    }

    #[test]
    fn circling_giot_orbits_once_and_jitter_does_not() {
        let center = hits().bounds().map(|b| b.center()).unwrap();
        let on_circle = |radius: f32, turns: f32, steps_per_turn: u32, dir: f32| {
            let mut i = Interaction::new();
            let total = (turns * steps_per_turn as f32) as u32;
            (0..total)
                .flat_map(|k| {
                    let a = dir * k as f32 / steps_per_turn as f32 * std::f32::consts::TAU;
                    i.observe_cursor(PointF::new(center.x + radius * a.cos(), center.y + radius * a.sin()), &hits(), k as u64 * 33)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(on_circle(150.0, 3.0, 36, 1.0), vec![Gesture::Orbit { clockwise: true }]);
        assert_eq!(on_circle(150.0, 2.0, 36, -1.0), vec![Gesture::Orbit { clockwise: false }]);
        assert!(on_circle(150.0, 1.2, 36, 1.0).is_empty(), "not enough turns");
        assert!(on_circle(400.0, 3.0, 36, 1.0).is_empty(), "beyond the orbit radius");
        assert!(on_circle(20.0, 3.0, 36, 1.0).is_empty(), "on her body");

        let mut i = Interaction::new();
        let jitter: Vec<_> = (0..200u64).flat_map(|k| i.observe_cursor(PointF::new(center.x + 150.0 + (k % 2) as f32 * 4.0, center.y), &hits(), k * 33)).collect();
        assert!(jitter.is_empty());
    }

    fn moves(i: &mut Interaction, points: &[(f32, f32)], gap_ms: u64, t0: u64) -> Vec<Gesture> {
        points.iter().enumerate().flat_map(|(k, at)| feed(i, Move, *at, t0 + k as u64 * gap_ms)).collect()
    }

    fn observed(i: &mut Interaction, at: (f32, f32), until_ms: u64) -> Vec<Gesture> {
        (0..=until_ms / 50).flat_map(|k| i.observe_cursor(PointF::new(at.0, at.1), &hits(), k * 50)).collect()
    }

    #[test]
    fn three_quick_clicks_triple_click_with_one_double_click_before_it() {
        let mut i = Interaction::new();
        let all: Vec<Gesture> = [0, 200, 400].into_iter().flat_map(|t| click(&mut i, BODY, t)).collect();
        assert_eq!(count(&all, Gesture::DoubleClick(Region::Body)), 1);
        assert_eq!(count(&all, Gesture::TripleClick(Region::Body)), 1);
        let mut slow = Interaction::new();
        let all: Vec<Gesture> = [0, 200, 900].into_iter().flat_map(|t| click(&mut slow, BODY, t)).collect();
        assert_eq!(count(&all, Gesture::TripleClick(Region::Body)), 0, "the third click came too late");
    }

    #[test]
    fn holding_the_body_squeezes_once_and_the_release_is_no_click() {
        let mut i = Interaction::new();
        feed(&mut i, LeftDown, BODY, 0);
        let held: Vec<Gesture> = (0..=30u64).flat_map(|k| i.observe_cursor(PointF::new(BODY.0, BODY.1), &hits(), k * 50)).collect();
        assert_eq!(held.len(), 1);
        assert!(matches!(held[0], Gesture::Hold { ms } if ms >= HOLD_MS));
        assert!(feed(&mut i, LeftUp, BODY, 1_600).is_empty(), "no Click or Poke after a squeeze");
        let mut head = Interaction::new();
        feed(&mut head, LeftDown, HEAD, 0);
        assert!(observed_press(&mut head).is_empty(), "only the body is squeezed");
        let mut dragged = Interaction::new();
        start_drag(&mut dragged, 0);
        assert!(dragged.observe_cursor(PointF::new(BODY.0 + 20.0, BODY.1), &hits(), 2_000).is_empty(), "a drag is not a hold");
    }

    fn observed_press(i: &mut Interaction) -> Vec<Gesture> {
        (0..=30u64).flat_map(|k| i.observe_cursor(PointF::new(HEAD.0, HEAD.1), &hits(), k * 50)).collect()
    }

    #[test]
    fn a_fast_stroke_across_her_flicks_and_never_drags() {
        let path: Vec<(f32, f32)> = (0..8).map(|k| (112.0 + 10.0 * k as f32, BODY.1)).collect();
        let mut i = Interaction::new();
        let fast = moves(&mut i, &path, 5, 0);
        assert_eq!(fast, vec![Gesture::Flick { dir: PointF::new(1.0, 0.0) }], "one flick per stroke, no drag");
        let mut slow = Interaction::new();
        assert!(moves(&mut slow, &path, 100, 0).is_empty());
        let mut away = Interaction::new();
        let off: Vec<(f32, f32)> = (0..8).map(|k| (300.0 + 10.0 * k as f32, 300.0)).collect();
        assert!(moves(&mut away, &off, 5, 0).is_empty(), "off her body");
    }

    #[test]
    fn resting_on_the_cup_or_the_head_has_its_own_gesture() {
        let mut cup = Interaction::new();
        let fired = observed(&mut cup, CUP, 3_500);
        assert_eq!(fired.len(), 1);
        assert!(matches!(fired[0], Gesture::CupLinger { ms } if ms >= CUP_LINGER_MS));
        let mut head = Interaction::new();
        let fired = observed(&mut head, HEAD, 3_500);
        assert_eq!(fired.len(), 1);
        assert!(matches!(fired[0], Gesture::HeadRest { ms } if ms >= HEAD_REST_MS));
        let mut short = Interaction::new();
        assert!(observed(&mut short, CUP, 1_000).is_empty());
    }

    #[test]
    fn slow_long_strokes_on_the_body_massage_once() {
        let strokes: Vec<(f32, f32)> = (0..9).map(|k| (BODY.0 + if k % 2 == 0 { -20.0 } else { 20.0 }, BODY.1)).collect();
        let mut i = Interaction::new();
        let slow = moves(&mut i, &strokes, 400, 0);
        assert_eq!(count(&slow, Gesture::SlowStroke), 1);
        let mut quick = Interaction::new();
        assert_eq!(count(&moves(&mut quick, &strokes, 60, 0), Gesture::SlowStroke), 0, "too fast for a massage");
        let mut wiggle = Interaction::new();
        let small: Vec<(f32, f32)> = (0..20).map(|k| (BODY.0 + if k % 2 == 0 { 0.0 } else { 10.0 }, BODY.1)).collect();
        assert_eq!(count(&moves(&mut wiggle, &small, 400, 0), Gesture::SlowStroke), 0, "short wiggles are not strokes");
    }

    #[test]
    fn two_quick_right_clicks_double_right_click() {
        let mut i = Interaction::new();
        let right = |i: &mut Interaction, t: u64| {
            let mut g = feed(i, RightDown, BODY, t);
            g.extend(feed(i, RightUp, BODY, t + 40));
            g
        };
        assert_eq!(right(&mut i, 0), vec![Gesture::RightClick]);
        assert_eq!(right(&mut i, 300), vec![Gesture::RightClick, Gesture::DoubleRightClick]);
        assert_eq!(right(&mut i, 600), vec![Gesture::RightClick], "a third starts a new pair");
        let mut slow = Interaction::new();
        right(&mut slow, 0);
        assert!(!right(&mut slow, 900).contains(&Gesture::DoubleRightClick));
    }

    #[test]
    fn holding_the_right_button_fires_once_and_the_release_is_no_click() {
        let mut i = Interaction::new();
        feed(&mut i, RightDown, BODY, 0);
        let held: Vec<Gesture> = (0..=20u64).flat_map(|k| i.observe_cursor(PointF::new(BODY.0, BODY.1), &hits(), k * 50)).collect();
        assert_eq!(held.len(), 1);
        assert!(matches!(held[0], Gesture::RightHold { ms } if ms >= RIGHT_HOLD_MS));
        assert!(feed(&mut i, RightUp, BODY, 1_100).is_empty());
        let mut miss = Interaction::new();
        feed(&mut miss, RightDown, (400.0, 400.0), 0);
        assert!(miss.observe_cursor(PointF::new(400.0, 400.0), &hits(), 1_000).is_empty());
    }

    #[test]
    fn circling_while_dragging_is_a_spin_ride_not_a_shake() {
        let circle = |dir: f32| {
            let mut i = Interaction::new();
            feed(&mut i, LeftDown, BODY, 0);
            let path: Vec<(f32, f32)> = (0..=48).map(|k| (BODY.0 + 40.0 - 40.0 * (TAU * k as f32 / 32.0).cos(), BODY.1 + 40.0 * dir * (TAU * k as f32 / 32.0).sin())).collect();
            moves(&mut i, &path, 40, 10)
        };
        let cw = circle(-1.0);
        assert_eq!(count(&cw, Gesture::DragCircle { clockwise: true }), 1);
        assert_eq!(count(&circle(1.0), Gesture::DragCircle { clockwise: false }), 1);
        assert!(!cw.contains(&Gesture::Shake) && !cw.contains(&Gesture::VerticalShake));
    }

    #[test]
    fn shaking_up_and_down_boings_and_sideways_still_shakes() {
        let zigzag = |vertical: bool| {
            let mut i = Interaction::new();
            feed(&mut i, LeftDown, BODY, 0);
            let path: Vec<(f32, f32)> = (1..=9).map(|k| {
                let d = if k % 2 == 1 { 40.0 } else { 0.0 };
                if vertical { (BODY.0, BODY.1 + d) } else { (BODY.0 + d, BODY.1) }
            }).collect();
            moves(&mut i, &path, 60, 60)
        };
        let up_down = zigzag(true);
        assert!(count(&up_down, Gesture::VerticalShake) >= 1 && count(&up_down, Gesture::Shake) == 0);
        let sideways = zigzag(false);
        assert!(count(&sideways, Gesture::Shake) >= 1 && count(&sideways, Gesture::VerticalShake) == 0);
    }
}
