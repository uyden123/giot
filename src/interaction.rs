//! Mouse gesture recognition on actor layers: click, pet (hover strokes over the head), poke streaks, drag, throw,
//! shake, hand touch (high five). Pure: fed screen-space `MouseEvent`s and hit regions.
//! Per frame the caller feeds this actor layer's events in arrival order, then `observe_button(input.left_down, ..)`, then `observe_cursor`.

use crate::character::{HitRegions, Region};
use crate::frame::{MouseEvent, MouseKind};
use crate::geom::PointF;
use crate::tuning::{
    DRAG_START_LOGICAL, PET_DIRECTION_CHANGES, PET_TOO_LONG_MS, POKE_SPLIT_STREAK, POKE_SPLIT_WINDOW_MS, POKE_STREAK_GAP_MS,
    POKE_SULK_STREAK, SHAKE_REVERSALS, SHAKE_WINDOW_MS, THROW_MIN_SPEED_LOGICAL,
};

// Feel values, logical px and ms.
const PET_MIN_SWING_LOGICAL: f32 = 10.0;
/// The head rect grows by this fraction of its width so strokes that overshoot its edge still count.
const PET_ZONE_MARGIN: f32 = 0.25;
const PET_IDLE_END_MS: u64 = 1_200;
const SHAKE_MIN_SWING_LOGICAL: f32 = 14.0;
/// Time constant of the smoothed drag velocity.
const VELOCITY_TAU_MS: f32 = 30.0;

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
}

#[derive(Clone, Debug, Default)]
pub struct Interaction {
    press: Option<Press>,
    right_press: bool,
    pokes: Pokes,
    pet: Option<Pet>,
    in_hand: bool,
}

impl Interaction {
    pub fn new() -> Interaction {
        Interaction::default()
    }

    /// `hits` and `feet` are the actor's current screen-space hit regions and feet anchor; `scale` converts logical thresholds.
    pub fn feed(&mut self, ev: &MouseEvent, hits: &HitRegions, feet: PointF, scale: f32) -> Vec<Gesture> {
        let mut out = Vec::new();
        let (p, t) = (ev.pos, ev.t_ms);
        match ev.kind {
            MouseKind::Move => self.on_move(p, t, hits, scale, &mut out),
            MouseKind::LeftDown => self.on_left_down(p, t, hits, feet, scale, &mut out),
            MouseKind::LeftUp => self.end_press(p, t, &mut out),
            MouseKind::CaptureLost if self.dragging() => self.end_press(p, t, &mut out),
            MouseKind::CaptureLost => {}
            MouseKind::RightDown => self.right_press = self.press.is_none() && hits.hit(p).is_some(),
            MouseKind::RightUp => {
                if std::mem::take(&mut self.right_press) && self.press.is_none() && hits.hit(p).is_some() {
                    out.push(Gesture::RightClick);
                }
            }
            MouseKind::Leave => self.in_hand = false,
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
        if self.press.is_none() {
            self.expire_pet(t_ms);
            self.touch_hand(cursor, hits, &mut out);
        }
        out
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
            self.stroke(p, t, hits, scale, out);
            return;
        };
        press.velocity.sample(p, t);
        let feet = p.offset(press.grab.x, press.grab.y);
        match press.drag.as_mut() {
            Some(shake) => {
                out.push(Gesture::Drag { feet });
                if shake.swing(p, t, press.scale) {
                    out.push(Gesture::Shake);
                }
            }
            None if p.dist(press.origin) >= DRAG_START_LOGICAL * press.scale => {
                let mut shake = Shake::default();
                shake.swing(press.origin, t, press.scale);
                shake.swing(p, t, press.scale);
                press.drag = Some(shake);
                self.pokes = Pokes::default();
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
        self.right_press = false;
        self.pet = None;
        self.press = hits.hit(p).map(|region| Press {
            region,
            origin: p,
            grab: PointF::new(feet.x - p.x, feet.y - p.y),
            scale,
            velocity: Velocity::at(p, t),
            drag: None,
        });
    }

    fn end_press(&mut self, p: PointF, t: u64, out: &mut Vec<Gesture>) {
        let Some(mut press) = self.press.take() else { return };
        if press.drag.is_none() {
            out.push(Gesture::Click(press.region));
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

#[derive(Clone, Copy, Debug, Default)]
struct Shake {
    x: Swing,
    y: Swing,
    reversals: Recent<{ SHAKE_REVERSALS as usize }>,
}

impl Shake {
    /// `true` when this sample completes `SHAKE_REVERSALS` reversals (either axis) within `SHAKE_WINDOW_MS`.
    fn swing(&mut self, p: PointF, t: u64, scale: f32) -> bool {
        let min = SHAKE_MIN_SWING_LOGICAL * scale;
        for reversed in [self.x.push(p.x, min), self.y.push(p.y, min)] {
            if reversed {
                self.reversals.push(t);
            }
        }
        if !self.reversals.spans_within(SHAKE_WINDOW_MS) {
            return false;
        }
        self.reversals = Recent::default();
        true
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
}

impl Swing {
    /// `true` when `v` reverses the direction.
    fn push(&mut self, v: f32, min_swing: f32) -> bool {
        if !self.primed {
            *self = Swing { primed: true, dir: 0.0, extreme: v };
            return false;
        }
        let d = v - self.extreme;
        if self.dir == 0.0 {
            if d.abs() >= min_swing {
                self.dir = d.signum();
                self.extreme = v;
            }
            return false;
        }
        if d * self.dir > 0.0 {
            self.extreme = v;
            return false;
        }
        if -d * self.dir < min_swing {
            return false;
        }
        self.dir = -self.dir;
        self.extreme = v;
        true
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
}
