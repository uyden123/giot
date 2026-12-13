//! Gravity, bounce, throw inertia, wall splat and squash/stretch spring, stepped inside the ANIM tick.
//! Pure; positions are physical screen px, constants are logical px scaled by `World::scale`.
//! While held, call `Body::hold` every frame instead of `step`; after `release`, `step` every frame until `Rested`, passing the platform windows while the support is a window.

use crate::frame::{Edge, WindowInfo, WindowKey};
use crate::geom::{PointF, RectF};
use crate::platform;
use crate::tuning::{FRAME_DT_MAX_S, HIGH_DROP_LOGICAL};

// Feel values, logical px and seconds.
const GRAVITY_LOGICAL: f32 = 2_600.0;
const MAX_SPEED_LOGICAL: f32 = 4_000.0;
const BOUNCE_RESTITUTION: f32 = 0.35;
const BOUNCE_MIN_SPEED_LOGICAL: f32 = 260.0;
const GROUND_FRICTION_PER_S: f32 = 7.0;
const STOP_SPEED_LOGICAL: f32 = 15.0;
const WALL_SPLAT_MIN_SPEED_LOGICAL: f32 = 500.0;
const WALL_SLIDE_ACCEL_LOGICAL: f32 = 300.0;
const WALL_SLIDE_MAX_LOGICAL: f32 = 320.0;
/// Impact speed that produces the deepest landing squash / wall stretch.
const IMPACT_FULL_SQUASH_LOGICAL: f32 = 2_000.0;
const LAND_SQUASH_MAX: f32 = 0.45;
const WALL_STRETCH_MAX: f32 = 0.35;
const FALL_STRETCH_MAX: f32 = 0.12;
const SQUASH_STIFFNESS: f32 = 320.0;
const SQUASH_DAMPING: f32 = 11.0;
/// A high drop flattens to `PUDDLE_SQUASH`, gathers slowly up to `PUDDLE_POP_SQUASH`, then the spring pops it back.
const PUDDLE_SQUASH: f32 = 0.25;
const PUDDLE_POP_SQUASH: f32 = 0.5;
const PUDDLE_GATHER_PER_S: f32 = 0.3;
/// Keeps `squash` positive even when a kick lands on the deepest landing squash.
const IMPULSE_SQUASH_MAX: f32 = 0.5;
const SETTLE_SQUASH: f32 = 0.01;
const SETTLE_SQUASH_VEL: f32 = 0.05;
/// Substeps keep the spring stable and edge crossings exact at `FRAME_DT_MAX_S`.
const SUBSTEP_S: f32 = 1.0 / 240.0;

/// What Giọt is standing on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Support {
    Air,
    /// Bottom of the work area.
    Floor,
    /// Top edge of another app's window (level >= 3).
    Window(WindowKey),
    /// Stuck to a screen edge after a throw, sliding down.
    Wall(Edge),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Feet anchor (bottom-center), screen px.
    pub feet: PointF,
    /// px/s.
    pub vel: PointF,
    /// `Floor`/`Window` also while bouncing on it: the landing already happened.
    pub support: Support,
    /// 1.0 = neutral; < 1 squashed, > 1 stretched. Feed into `ActorDirective::squash`.
    pub squash: f32,
    pub squash_vel: f32,
    /// Highest feet y of the current fall, for `Landed::high`; the support height while standing.
    pub fall_from_y: f32,
    /// Flattened by a high drop and still gathering: the spring is off until `PUDDLE_POP_SQUASH`.
    puddle: bool,
}

/// Static world for one step.
#[derive(Clone, Copy, Debug)]
pub struct World<'a> {
    pub work: RectF,
    /// Platform candidates (only consulted when `land_on_windows`).
    pub windows: &'a [WindowInfo],
    pub scale: f32,
    /// Actor size in physical px (width, height) for edge collisions and platform validity.
    pub actor: (f32, f32),
    pub land_on_windows: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PhysicsEvent {
    /// First contact of a fall (bounces on the same support are silent); `impact` = vertical speed px/s; `high` = fell more than `tuning::HIGH_DROP_LOGICAL` (puddle + "...tui ổn").
    Landed { support: Support, impact: f32, high: bool },
    /// Splat against a screen edge (throw): stuck to a side edge and sliding down, or bounced off the top.
    HitWall { edge: Edge, speed: f32 },
    /// Finished sliding down a wall onto the floor (or a window top touching that wall).
    SlidDown,
    /// Squash spring and velocity settled.
    Rested,
}

impl Body {
    /// Motionless in the air at `feet`.
    pub fn new(feet: PointF) -> Body {
        Body { feet, vel: PointF::default(), support: Support::Air, squash: 1.0, squash_vel: 0.0, fall_from_y: feet.y, puddle: false }
    }

    /// Let go after a drag/throw with this velocity (px/s).
    pub fn release(&mut self, vel: PointF) {
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        self.vel = PointF::new(finite(vel.x), finite(vel.y));
        self.support = Support::Air;
        self.fall_from_y = self.feet.y;
    }

    /// Held by the cursor: follow `feet` exactly, no gravity.
    pub fn hold(&mut self, feet: PointF) {
        *self = Body::new(feet);
    }

    /// Kicks the squash spring (e.g. jump, poke jiggle): positive squashes first, negative stretches first; `amount` is about the peak deflection, clamped to `±IMPULSE_SQUASH_MAX` (non-finite = no kick).
    pub fn impulse_squash(&mut self, amount: f32) {
        let amount = if amount.is_finite() { amount.clamp(-IMPULSE_SQUASH_MAX, IMPULSE_SQUASH_MAX) } else { 0.0 };
        self.squash_vel -= amount * SQUASH_STIFFNESS.sqrt();
    }

    pub fn step(&mut self, world: &World, dt: f32) -> Vec<PhysicsEvent> {
        let mut events = Vec::new();
        if dt.is_nan() || dt <= 0.0 {
            return events;
        }
        let was_rest = self.at_rest();
        let mut left = dt.min(FRAME_DT_MAX_S);
        while left > 0.0 {
            let h = left.min(SUBSTEP_S);
            match self.support {
                Support::Floor | Support::Window(_) => self.ground(world, h, &mut events),
                Support::Wall(edge @ (Edge::Left | Edge::Right)) => self.slide(world, edge, h, &mut events),
                Support::Air | Support::Wall(_) => self.fly(world, h, &mut events),
            }
            self.spring(world.scale, h);
            left -= h;
        }
        if !was_rest && self.settled(world) {
            self.vel = PointF::default();
            self.squash = 1.0;
            self.squash_vel = 0.0;
            events.push(PhysicsEvent::Rested);
        }
        events
    }

    /// While a high-drop puddle gathers: 0 = flat .. 1 = about to pop back, for `Pose::Puddle { regroup }`; `None` otherwise.
    pub fn puddle_regroup(&self) -> Option<f32> {
        self.puddle.then(|| ((self.squash - PUDDLE_SQUASH) / (PUDDLE_POP_SQUASH - PUDDLE_SQUASH)).clamp(0.0, 1.0))
    }

    pub fn at_rest(&self) -> bool {
        matches!(self.support, Support::Floor | Support::Window(_)) && self.vel == PointF::default() && self.squash == 1.0 && self.squash_vel == 0.0
    }

    fn fly(&mut self, w: &World, h: f32, events: &mut Vec<PhysicsEvent>) {
        self.support = Support::Air;
        let s = w.scale;
        let prev = self.feet;
        self.vel.y += GRAVITY_LOGICAL * s * h;
        let (speed, max) = (self.vel.len(), MAX_SPEED_LOGICAL * s);
        if speed > max {
            self.vel = PointF::new(self.vel.x * max / speed, self.vel.y * max / speed);
        }
        self.feet = self.feet.offset(self.vel.x * h, self.vel.y * h);
        if self.hit_side(w, events) {
            return;
        }
        self.hit_top(w, events);
        self.fall_from_y = self.fall_from_y.min(self.feet.y);
        let window = if w.land_on_windows { platform::landing(w.windows, w.work, w.actor, prev, self.feet) } else { None };
        match window {
            Some(win) => self.land(Support::Window(win.key), win.frame.top, s, events),
            None if self.feet.y >= w.work.bottom => self.land(Support::Floor, w.work.bottom, s, events),
            None => {}
        }
    }

    /// On the floor or a window top: bounce out, skid with friction, fall off when the support is gone.
    fn ground(&mut self, w: &World, h: f32, events: &mut Vec<PhysicsEvent>) {
        let Some(surface) = self.surface(w) else {
            self.fall_from_y = self.feet.y;
            return self.fly(w, h, events);
        };
        let s = w.scale;
        self.fall_from_y = surface;
        if self.vel.y != 0.0 || self.feet.y < surface {
            self.vel.y += GRAVITY_LOGICAL * s * h;
            self.feet.y += self.vel.y * h;
            if self.feet.y >= surface {
                let impact = self.vel.y.max(0.0);
                self.feet.y = surface;
                self.vel.y = rebound(impact, s);
                self.kick_squash(impact, s);
            }
        } else {
            self.feet.y = surface;
            self.vel.x *= (-GROUND_FRICTION_PER_S * h).exp();
            if self.vel.x.abs() < STOP_SPEED_LOGICAL * s {
                self.vel.x = 0.0;
            }
        }
        self.feet.x += self.vel.x * h;
        self.hit_side(w, events);
    }

    fn slide(&mut self, w: &World, edge: Edge, h: f32, events: &mut Vec<PhysicsEvent>) {
        let s = w.scale;
        let half = w.actor.0 * 0.5;
        self.feet.x = if edge == Edge::Left { w.work.left + half } else { w.work.right - half };
        let prev = self.feet;
        self.vel = PointF::new(0.0, (self.vel.y + WALL_SLIDE_ACCEL_LOGICAL * s * h).min(WALL_SLIDE_MAX_LOGICAL * s));
        self.feet.y += self.vel.y * h;
        let window = if w.land_on_windows { platform::landing(w.windows, w.work, w.actor, prev, self.feet) } else { None };
        let (support, surface) = match window {
            Some(win) => (Support::Window(win.key), win.frame.top),
            None if self.feet.y >= w.work.bottom => (Support::Floor, w.work.bottom),
            None => return,
        };
        self.feet.y = surface;
        self.vel = PointF::default();
        self.support = support;
        self.fall_from_y = surface;
        events.push(PhysicsEvent::SlidDown);
    }

    /// Keeps the actor inside the work area horizontally; `true` when a fast hit stuck it to the wall.
    fn hit_side(&mut self, w: &World, events: &mut Vec<PhysicsEvent>) -> bool {
        let half = w.actor.0 * 0.5;
        let (edge, x, outward) = if self.feet.x - half < w.work.left {
            (Edge::Left, w.work.left + half, -self.vel.x)
        } else if self.feet.x + half > w.work.right {
            (Edge::Right, w.work.right - half, self.vel.x)
        } else {
            return false;
        };
        self.feet.x = x;
        if outward <= 0.0 {
            return false;
        }
        self.vel.x = 0.0;
        if outward < WALL_SPLAT_MIN_SPEED_LOGICAL * w.scale {
            return false;
        }
        self.vel.y = 0.0;
        self.support = Support::Wall(edge);
        self.squash = 1.0 + impact_ratio(outward, w.scale) * WALL_STRETCH_MAX;
        self.squash_vel = 0.0;
        events.push(PhysicsEvent::HitWall { edge, speed: outward });
        true
    }

    fn hit_top(&mut self, w: &World, events: &mut Vec<PhysicsEvent>) {
        let ceiling = w.work.top + w.actor.1;
        if self.feet.y >= ceiling || self.vel.y >= 0.0 {
            return;
        }
        let speed = -self.vel.y;
        self.feet.y = ceiling;
        self.vel.y = 0.0;
        if speed >= WALL_SPLAT_MIN_SPEED_LOGICAL * w.scale {
            self.kick_squash(speed, w.scale);
            events.push(PhysicsEvent::HitWall { edge: Edge::Top, speed });
        }
    }

    fn land(&mut self, support: Support, surface: f32, scale: f32, events: &mut Vec<PhysicsEvent>) {
        let impact = self.vel.y.max(0.0);
        let high = surface - self.fall_from_y > HIGH_DROP_LOGICAL * scale;
        self.feet.y = surface;
        self.support = support;
        self.fall_from_y = surface;
        if high {
            self.vel = PointF::default();
            self.squash = PUDDLE_SQUASH;
            self.squash_vel = 0.0;
            self.puddle = true;
        } else {
            self.vel.y = rebound(impact, scale);
            self.kick_squash(impact, scale);
        }
        events.push(PhysicsEvent::Landed { support, impact, high });
    }

    /// Flattens on impact unless already flatter (a deeper squash or the puddle wins).
    fn kick_squash(&mut self, impact: f32, scale: f32) {
        let squash = 1.0 - impact_ratio(impact, scale) * LAND_SQUASH_MAX;
        if squash < self.squash {
            self.squash = squash;
            self.squash_vel = 0.0;
        }
    }

    fn spring(&mut self, scale: f32, h: f32) {
        if self.puddle {
            self.squash += PUDDLE_GATHER_PER_S * h;
            self.squash_vel = 0.0;
            self.puddle = self.squash < PUDDLE_POP_SQUASH;
            return;
        }
        let target = match self.support {
            Support::Air => 1.0 + impact_ratio(self.vel.y.abs(), scale) * FALL_STRETCH_MAX,
            _ => 1.0,
        };
        let accel = -SQUASH_STIFFNESS * (self.squash - target) - SQUASH_DAMPING * self.squash_vel;
        self.squash_vel += accel * h;
        self.squash += self.squash_vel * h;
    }

    /// Feet y of the current support (the landing height when no window list is given); `None` in the air or when the window is gone, moved away or invalid.
    fn surface(&self, w: &World) -> Option<f32> {
        match self.support {
            Support::Floor => Some(w.work.bottom),
            Support::Window(key) if !w.windows.is_empty() => w
                .windows
                .iter()
                .find(|win| win.key == key)
                .filter(|win| self.feet.x >= win.frame.left && self.feet.x < win.frame.right)
                .filter(|win| platform::is_valid_platform(win, w.windows, w.work, w.actor))
                .map(|win| win.frame.top),
            Support::Window(_) => Some(self.fall_from_y),
            Support::Air | Support::Wall(_) => None,
        }
    }

    fn settled(&self, w: &World) -> bool {
        self.surface(w).is_some_and(|y| self.feet.y >= y)
            && self.vel == PointF::default()
            && (self.squash - 1.0).abs() < SETTLE_SQUASH
            && self.squash_vel.abs() < SETTLE_SQUASH_VEL
    }
}

fn impact_ratio(speed: f32, scale: f32) -> f32 {
    (speed / (IMPACT_FULL_SQUASH_LOGICAL * scale)).min(1.0)
}

/// Upward velocity after a contact at `impact` px/s; 0 when the bounce would be too small to see.
fn rebound(impact: f32, scale: f32) -> f32 {
    let up = impact * BOUNCE_RESTITUTION;
    if up >= BOUNCE_MIN_SPEED_LOGICAL * scale { -up } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: RectF = RectF::new(0.0, 0.0, 1920.0, 1040.0);
    const ACTOR: (f32, f32) = (100.0, 140.0);
    const DT: f32 = 0.033;

    fn world(windows: &[WindowInfo], land_on_windows: bool, scale: f32) -> World<'_> {
        World { work: WORK, windows, scale, actor: ACTOR, land_on_windows }
    }

    fn win(key: isize, frame: RectF, z: u16) -> WindowInfo {
        WindowInfo { key: WindowKey(key), frame, visible: true, minimized: false, maximized: false, cloaked: false, foreground: false, z }
    }

    fn dropped(x: f32, y: f32, vel: PointF) -> Body {
        let mut b = Body::new(PointF::new(x, y));
        b.release(vel);
        b
    }

    fn run(b: &mut Body, w: &World, secs: f32) -> Vec<PhysicsEvent> {
        (0..(secs / DT).ceil() as usize).flat_map(|_| b.step(w, DT)).collect()
    }

    fn landings(events: &[PhysicsEvent]) -> Vec<(Support, bool)> {
        events.iter().filter_map(|e| if let PhysicsEvent::Landed { support, high, .. } = *e { Some((support, high)) } else { None }).collect()
    }

    #[test]
    fn low_drop_lands_once_on_the_floor_and_rests() {
        let w = world(&[], false, 1.0);
        let mut b = dropped(500.0, WORK.bottom - 100.0, PointF::default());
        let events = run(&mut b, &w, 3.0);
        assert_eq!(landings(&events), vec![(Support::Floor, false)]);
        assert_eq!(events.last(), Some(&PhysicsEvent::Rested));
        assert_eq!(events.iter().filter(|e| **e == PhysicsEvent::Rested).count(), 1);
        assert!(b.at_rest());
        assert_eq!(b.feet, PointF::new(500.0, WORK.bottom));
    }

    #[test]
    fn medium_drop_squashes_then_bounces_without_a_second_landing() {
        let w = world(&[], false, 1.0);
        let mut b = dropped(500.0, WORK.bottom - 350.0, PointF::default());
        let mut landed_at = None;
        let mut min_squash = 1.0f32;
        let mut rose_after_landing = false;
        let mut events = Vec::new();
        for i in 0..90 {
            let ev = b.step(&w, DT);
            if landed_at.is_none() && ev.iter().any(|e| matches!(e, PhysicsEvent::Landed { .. })) {
                landed_at = Some(i);
            }
            if landed_at.is_some() {
                min_squash = min_squash.min(b.squash);
                rose_after_landing |= b.feet.y < WORK.bottom - 5.0;
            }
            events.extend(ev);
        }
        assert_eq!(landings(&events), vec![(Support::Floor, false)]);
        assert!(min_squash < 0.8, "landing squash {min_squash}");
        assert!(rose_after_landing, "no bounce");
        assert!(b.at_rest());
    }

    #[test]
    fn high_drop_is_a_puddle_that_gathers_back() {
        let w = world(&[], false, 1.0);
        let mut b = dropped(500.0, WORK.bottom - HIGH_DROP_LOGICAL - 100.0, PointF::new(300.0, 0.0));
        let mut events = Vec::new();
        while !events.iter().any(|e| matches!(e, PhysicsEvent::Landed { .. })) {
            events.extend(b.step(&w, DT));
        }
        assert_eq!(landings(&events), vec![(Support::Floor, true)]);
        assert!(b.puddle && b.squash < PUDDLE_POP_SQUASH);
        let first = b.puddle_regroup().expect("puddle regroup while flat");
        let x = b.feet.x;
        let rest = run(&mut b, &w, 0.3);
        assert_eq!(b.feet, PointF::new(x, WORK.bottom), "a puddle neither bounces nor skids");
        assert!(b.squash < PUDDLE_POP_SQUASH + 0.01 && !rest.contains(&PhysicsEvent::Rested));
        assert!(b.puddle_regroup().is_some_and(|later| later > first && later <= 1.0), "regroup rises while gathering");
        let rest = run(&mut b, &w, 3.0);
        assert!(rest.contains(&PhysicsEvent::Rested) && b.squash == 1.0 && !b.puddle);
        assert_eq!(b.puddle_regroup(), None);
    }

    #[test]
    fn hard_kick_on_a_landing_squash_wobbles_without_becoming_a_puddle() {
        let w = world(&[], false, 1.0);
        let mut b = dropped(500.0, WORK.bottom - 50.0, PointF::new(0.0, 2_500.0));
        let mut events = Vec::new();
        while !events.iter().any(|e| matches!(e, PhysicsEvent::Landed { .. })) {
            events.extend(b.step(&w, SUBSTEP_S));
        }
        assert_eq!(landings(&events), vec![(Support::Floor, false)]);
        let mut capped = b;
        capped.impulse_squash(IMPULSE_SQUASH_MAX);
        b.impulse_squash(50.0);
        assert_eq!(b, capped, "impulse is clamped");
        let mut lo = b.squash;
        for _ in 0..(2.0 / DT) as usize {
            events.extend(b.step(&w, DT));
            lo = lo.min(b.squash);
            assert!(!b.puddle && (b.squash >= PUDDLE_POP_SQUASH || b.squash_vel != 0.0), "a poke is not a high drop: no slow gather");
        }
        assert!(lo > 0.2 && lo < PUDDLE_POP_SQUASH, "dip {lo}");
        assert_eq!(events.iter().filter(|e| **e == PhysicsEvent::Rested).count(), 1);
        assert!(b.at_rest());
    }

    #[test]
    fn drop_height_thresholds_scale_with_dpi() {
        let height = HIGH_DROP_LOGICAL * 1.5;
        for (scale, high) in [(1.0, true), (2.0, false)] {
            let w = world(&[], false, scale);
            let mut b = dropped(500.0, WORK.bottom - height, PointF::default());
            assert_eq!(landings(&run(&mut b, &w, 3.0)), vec![(Support::Floor, high)], "scale {scale}");
        }
    }

    #[test]
    fn throw_splats_on_the_side_wall_and_slides_down() {
        let w = world(&[], false, 1.0);
        let mut b = dropped(1500.0, 500.0, PointF::new(3_000.0, -200.0));
        let mut events = Vec::new();
        for _ in 0..30 {
            if b.support != Support::Air {
                break;
            }
            events.extend(b.step(&w, DT));
        }
        let hit = events.iter().find_map(|e| if let PhysicsEvent::HitWall { edge, speed } = *e { Some((edge, speed)) } else { None });
        let (edge, speed) = hit.expect("no wall hit");
        assert_eq!(edge, Edge::Right);
        assert!(speed >= WALL_SPLAT_MIN_SPEED_LOGICAL);
        assert_eq!(b.support, Support::Wall(Edge::Right));
        assert!(b.squash > 1.0, "splat stretches against the wall");
        let wall_x = WORK.right - ACTOR.0 * 0.5;
        let mut last_y = b.feet.y;
        while b.support == Support::Wall(Edge::Right) {
            events.extend(b.step(&w, DT));
            assert_eq!(b.feet.x, wall_x);
            assert!(b.feet.y >= last_y);
            last_y = b.feet.y;
        }
        events.extend(run(&mut b, &w, 2.0));
        let pos = |want: PhysicsEvent| events.iter().position(|e| *e == want);
        assert!(pos(PhysicsEvent::SlidDown).is_some() && pos(PhysicsEvent::SlidDown) < pos(PhysicsEvent::Rested));
        assert!(landings(&events).is_empty());
        assert_eq!(b.feet, PointF::new(wall_x, WORK.bottom));
        assert!(b.at_rest());
    }

    #[test]
    fn slow_drift_into_a_wall_does_not_splat() {
        let w = world(&[], false, 1.0);
        let mut b = dropped(1860.0, WORK.bottom - 20.0, PointF::new(200.0, 0.0));
        let events = run(&mut b, &w, 2.0);
        assert!(!events.iter().any(|e| matches!(e, PhysicsEvent::HitWall { .. })));
        assert_eq!(b.feet.x, WORK.right - ACTOR.0 * 0.5);
        assert!(b.at_rest());
    }

    #[test]
    fn thrown_up_into_the_top_edge_splats_then_falls_high() {
        let w = world(&[], false, 1.0);
        let mut b = dropped(960.0, 700.0, PointF::new(0.0, -4_000.0));
        let events = run(&mut b, &w, 4.0);
        assert!(events.iter().any(|e| matches!(e, PhysicsEvent::HitWall { edge: Edge::Top, .. })));
        assert_eq!(landings(&events), vec![(Support::Floor, true)]);
    }

    #[test]
    fn lands_on_a_window_top_while_falling_only_when_allowed() {
        let windows = [win(7, RectF::new(200.0, 500.0, 900.0, 900.0), 0)];
        let mut b = dropped(400.0, 300.0, PointF::default());
        let events = run(&mut b, &world(&windows, true, 1.0), 3.0);
        assert_eq!(landings(&events), vec![(Support::Window(WindowKey(7)), false)]);
        assert_eq!(b.feet, PointF::new(400.0, 500.0));
        assert!(b.at_rest());

        let mut b = dropped(400.0, 300.0, PointF::default());
        assert_eq!(landings(&run(&mut b, &world(&windows, false, 1.0), 3.0)), vec![(Support::Floor, true)]);
    }

    #[test]
    fn released_inside_a_window_falls_through_it() {
        let windows = [win(7, RectF::new(200.0, 500.0, 900.0, 900.0), 0)];
        let mut b = dropped(400.0, 700.0, PointF::default());
        assert_eq!(landings(&run(&mut b, &world(&windows, true, 1.0), 3.0)), vec![(Support::Floor, false)]);
    }

    #[test]
    fn standing_on_a_window_that_vanishes_falls_to_the_floor() {
        let mut windows = [win(7, RectF::new(200.0, 500.0, 900.0, 900.0), 0)];
        let mut b = dropped(400.0, 400.0, PointF::default());
        run(&mut b, &world(&windows, true, 1.0), 3.0);
        assert_eq!(b.support, Support::Window(WindowKey(7)));
        assert!(run(&mut b, &world(&[], true, 1.0), 1.0).is_empty(), "no window list: keep standing");
        assert_eq!(b.feet.y, 500.0);
        windows[0].minimized = true;
        let events = run(&mut b, &world(&windows, true, 1.0), 4.0);
        assert_eq!(landings(&events), vec![(Support::Floor, true)]);
        assert_eq!(events.last(), Some(&PhysicsEvent::Rested), "the re-fall announces rest again");
        assert_eq!(b.feet.y, WORK.bottom);
    }

    #[test]
    fn riding_window_moving_down_carries_the_body() {
        let mut windows = [win(7, RectF::new(200.0, 500.0, 900.0, 900.0), 0)];
        let mut b = dropped(400.0, 450.0, PointF::default());
        run(&mut b, &world(&windows, true, 1.0), 3.0);
        windows[0].frame = windows[0].frame.translate(0.0, 30.0);
        let events = run(&mut b, &world(&windows, true, 1.0), 2.0);
        assert_eq!(events, vec![PhysicsEvent::Rested], "settles again without a new landing");
        assert_eq!(b.feet.y, 530.0);
        assert_eq!(b.support, Support::Window(WindowKey(7)));
    }

    #[test]
    fn floor_dropping_under_a_resting_body_rests_again() {
        let mut b = dropped(500.0, WORK.bottom, PointF::default());
        run(&mut b, &world(&[], false, 1.0), 2.0);
        assert!(b.at_rest());
        for drop in [40.0, 0.01] {
            let lower = World { work: RectF::new(0.0, 0.0, WORK.right, b.feet.y + drop), ..world(&[], false, 1.0) };
            assert_eq!(run(&mut b, &lower, 2.0), vec![PhysicsEvent::Rested], "drop {drop}");
            assert!(b.at_rest() && b.feet.y == lower.work.bottom);
        }
    }

    #[test]
    fn skids_to_a_stop_on_the_floor() {
        let w = world(&[], false, 1.0);
        let mut b = dropped(300.0, WORK.bottom, PointF::new(800.0, 0.0));
        let events = run(&mut b, &w, 3.0);
        assert!(b.at_rest() && events.contains(&PhysicsEvent::Rested));
        assert!(b.feet.x > 350.0 && b.feet.x < 600.0, "skid distance {}", b.feet.x - 300.0);
    }

    #[test]
    fn falling_fast_stretches() {
        let w = world(&[], false, 1.0);
        let mut b = dropped(500.0, 100.0, PointF::default());
        run(&mut b, &w, 0.4);
        assert_eq!(b.support, Support::Air);
        assert!(b.squash > 1.03, "squash {}", b.squash);
    }

    #[test]
    fn squash_impulse_jiggles_then_settles() {
        let w = world(&[], false, 1.0);
        let mut b = dropped(500.0, WORK.bottom, PointF::default());
        run(&mut b, &w, 2.0);
        assert!(b.at_rest());
        assert!(run(&mut b, &w, 1.0).is_empty(), "resting stays silent");
        b.impulse_squash(0.3);
        let (mut lo, mut hi, mut events) = (1.0f32, 1.0f32, Vec::new());
        for _ in 0..60 {
            events.extend(b.step(&w, DT));
            lo = lo.min(b.squash);
            hi = hi.max(b.squash);
        }
        assert!(lo < 0.85 && hi > 1.02, "jelly wobble {lo}..{hi}");
        assert_eq!(events, vec![PhysicsEvent::Rested]);
        assert!(b.at_rest());
    }

    #[test]
    fn hold_follows_the_cursor_and_bad_steps_do_nothing() {
        let w = world(&[], false, 1.0);
        let mut b = dropped(500.0, 300.0, PointF::new(100.0, 0.0));
        b.hold(PointF::new(800.0, 200.0));
        assert_eq!((b.feet, b.vel, b.support, b.squash), (PointF::new(800.0, 200.0), PointF::default(), Support::Air, 1.0));
        let before = b;
        for dt in [0.0, -1.0, f32::NAN] {
            assert!(b.step(&w, dt).is_empty());
            assert_eq!(b, before);
        }
        for amount in [f32::NAN, f32::INFINITY] {
            b.impulse_squash(amount);
            assert_eq!(b, before);
        }
        b.release(PointF::new(f32::NAN, f32::INFINITY));
        assert_eq!(b.vel, PointF::default());
    }
}
