//! Garden interactions: a pure state machine fed by the mouse events on `LayerId::Garden`, turning clicks, rubs, flicks and drags into
//! `GardenFx` (what `render::garden` draws on top of the plant) and `GardenEvent`s (what the show answers with a line, a counter or a reward).
//! The plant never suffers: pests are cute and leave on their own, weeds only crowd the soil visually, and nothing here writes `Memory`.
//! Coordinates in `GardenFx` are pot-local logical px (origin = the pot's base center, y down), like `render::garden`.

use crate::anim::clamp01;
use crate::frame::{LayerId, MouseEvent, MouseKind};
use crate::garden::{giant_half_width_logical, giant_height_logical, PlantKind};
use crate::geom::{PointF, RectF};

pub const MAX_PESTS: usize = 3;
pub const MAX_FRIENDS: usize = 2;
pub const MAX_WEEDS: usize = 3;

/// A visitor to keep: clicking it shoos it away ("oops", a sad line), leaving it alone earns a happy line when it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Friend {
    Bee,
    Ladybug,
    Snail,
}

/// An aphid on a leaf: a left click or a quick flick of the cursor across it sends it flying.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PestFx {
    pub at: PointF,
    /// Seconds since it was flicked; `None` while it still sits there.
    pub flicked: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FriendFx {
    pub kind: Friend,
    pub at: PointF,
    /// Seconds since it arrived.
    pub t: f32,
}

/// A weed in the soil: press on it and drag it away from the pot to pull it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeedFx {
    pub at: PointF,
    /// 0 rooted .. 1 pulled out (gone at 1).
    pub pull: f32,
}

/// Everything the plant drawing needs besides the plant itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GardenFx {
    /// Leaf rustle amplitude 0..1 (decays on its own); a click or a rub sets it, a passing cursor adds a little.
    pub rustle: f32,
    /// Fruit or flower wobble 0..1 (decays).
    pub wobble: f32,
    /// Leaves lean away from a cursor that passes near, -1 (cursor on the left) .. 1 (on the right).
    pub lean: f32,
    /// The sunflower's head turns toward the cursor, -1..1; 0 for every other plant.
    pub face: f32,
    /// Seconds since a rustle shook loose petals or a leaf; `None` when nothing falls.
    pub falling: Option<f32>,
    pub pests: [Option<PestFx>; MAX_PESTS],
    pub friends: [Option<FriendFx>; MAX_FRIENDS],
    pub weeds: [Option<WeedFx>; MAX_WEEDS],
}

/// What the show reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GardenEvent {
    /// A click or a rub on the leaves (`Ctx::PlantRub`, counter `PlantTouches`).
    Rubbed,
    /// The pot itself was clicked: rustle and a butterfly flies off (`Ctx::PotRustle`).
    PotClicked,
    PestFlicked,
    /// A friend came and left unharmed (`Ctx::FriendVisit`, counter `FriendsMet`).
    FriendWelcomed(Friend),
    /// A friend was shooed away by a click.
    FriendShooed(Friend),
    WeedPulled,
}

/// What `update` reads each frame.
#[derive(Clone, Debug)]
pub struct GardenInput<'a> {
    pub dt: f32,
    pub mono_ms: u64,
    /// This frame's mouse events on `LayerId::Garden`, in arrival order (screen px).
    pub mouse: &'a [MouseEvent],
    pub cursor: PointF,
    /// The pot's base center, screen px.
    pub base: PointF,
    /// Physical px per logical px, the garden scale included.
    pub scale: f32,
    pub plant: PlantKind,
    /// `garden::growth_position`, 0.0..=6.0.
    pub growth: f32,
    /// The ripe fruit's screen rect (`render::garden::fruit_rect`), for wobbling it.
    pub fruit: Option<RectF>,
    /// Pests, friends and weeds appear only while this is true (a show with the pot up and Giọt not busy).
    pub idle: bool,
}

const RUSTLE_DECAY_S: f32 = 0.45;
const WOBBLE_DECAY_S: f32 = 0.6;
const FOLLOW_RATE: f32 = 8.0;
const FALL_S: f32 = 1.6;
const PEST_FLY_S: f32 = 0.8;
const PEST_STAY_S: f32 = 40.0;
/// Seconds a visiting friend stays before it leaves on its own.
pub const FRIEND_STAY_S: f32 = 6.0;
const WEED_PULL_PX: f32 = 28.0;
const WEED_REGROW_PER_S: f32 = 1.5;
const FLICK_SPEED: f32 = 520.0;
const RUB_STEP_PX: f32 = 70.0;
const RUB_COOLDOWN_S: f32 = 1.5;
const PEST_REACH: f32 = 8.0;
const FRIEND_REACH: f32 = 10.0;
const WEED_REACH: f32 = 8.0;
const POT_HALF_W: f32 = 31.0;
/// Half the width of the leaf region of an ordinary plant; a giant's grows with its spread.
const LEAF_REACH: f32 = 42.0;
/// Share of a giant's extra half-width its leaf region covers.
const GIANT_LEAF_SHARE: f32 = 0.85;
const SOIL_Y: f32 = -50.0;
const PEST_EVERY_S: (f32, f32) = (22.0, 44.0);
const FRIEND_EVERY_S: (f32, f32) = (40.0, 80.0);
const WEED_EVERY_S: (f32, f32) = (30.0, 60.0);
/// Leaves exist from here on, so pests may settle.
const PEST_MIN_GROWTH: f32 = 1.5;

/// Rough height of the plant above the soil in logical px, for placing hit areas and visitors.
fn plant_height(plant: PlantKind, growth: f32) -> f32 {
    let full = match plant {
        PlantKind::Bamboo | PlantKind::CoconutPalm => 120.0,
        PlantKind::Sunflower | PlantKind::Orange | PlantKind::Apple | PlantKind::Mango | PlantKind::Tomato => 96.0,
        PlantKind::Strawberry | PlantKind::Mushroom | PlantKind::FourLeafClover | PlantKind::Pineapple | PlantKind::Lotus => 48.0,
        _ => 76.0,
    };
    let g = if growth.is_finite() { growth.clamp(0.0, 6.0) } else { 0.0 };
    12.0 + (full - 12.0) * clamp01(g / 4.5)
}

fn in_range((lo, hi): (f32, f32), rng: &mut fastrand::Rng) -> f32 {
    lo + (hi - lo) * rng.f32()
}

fn within(a: PointF, b: PointF, reach: f32) -> bool {
    a.dist(b) <= reach
}

/// Pure state machine of one pot show. Deterministic given its seed and the inputs; resets with each show.
#[derive(Clone, Debug)]
pub struct GardenPlay {
    rng: fastrand::Rng,
    fx: GardenFx,
    /// Seconds each pest has sat there, parallel to `fx.pests`.
    pest_age_s: [f32; MAX_PESTS],
    pest_next_s: f32,
    friend_next_s: f32,
    weed_next_s: f32,
    last_move: Option<(PointF, u64)>,
    rub_path: f32,
    rub_cooldown_s: f32,
    /// The weed being dragged and where the press started (logical px).
    drag: Option<(usize, PointF)>,
    /// `GardenState::giant_position` and the work area height in px the giant's height is capped by.
    giant: f32,
    work_height_px: f32,
    /// Half the width of the leaf region this frame, logical px.
    reach: f32,
}

impl GardenPlay {
    pub fn new(seed: u64) -> GardenPlay {
        let mut play = GardenPlay {
            rng: fastrand::Rng::with_seed(seed),
            fx: GardenFx::default(),
            pest_age_s: [0.0; MAX_PESTS],
            pest_next_s: 0.0,
            friend_next_s: 0.0,
            weed_next_s: 0.0,
            last_move: None,
            rub_path: 0.0,
            rub_cooldown_s: 0.0,
            drag: None,
            giant: 0.0,
            work_height_px: 0.0,
            reach: LEAF_REACH,
        };
        play.reset();
        play
    }

    /// The plant's giant stage and the work area height in px: hit areas, pests and visitors then cover the giant's `bounds_giant`.
    pub fn set_giant(&mut self, giant: f32, work_height_px: f32) {
        self.giant = if giant.is_finite() { giant.max(0.0) } else { 0.0 };
        self.work_height_px = work_height_px;
    }

    /// Advances timers by `dt` (dt-based, identical at 30 and 100 fps), consumes the mouse events and spawns pests, friends and weeds at a low rate.
    pub fn update(&mut self, input: &GardenInput<'_>) -> Vec<GardenEvent> {
        let mut events = Vec::new();
        let dt = if input.dt.is_finite() { input.dt.clamp(0.0, 1.0) } else { 0.0 };
        let scale = if input.scale.is_finite() && input.scale > 0.0 { input.scale } else { 1.0 };
        let growth = if input.growth.is_finite() { input.growth.clamp(0.0, 6.0) } else { 0.0 };
        let (height, reach) = self.shape(input.plant, growth, scale);
        self.reach = reach;
        let local = |p: PointF| PointF::new((p.x - input.base.x) / scale, (p.y - input.base.y) / scale);
        self.advance(dt, input, local(input.cursor), height, growth);
        self.friends_leaving(&mut events);
        for e in input.mouse.iter().filter(|e| e.layer == LayerId::Garden) {
            let at = local(e.pos);
            match e.kind {
                MouseKind::LeftDown => self.press(at, input, scale, height, &mut events),
                MouseKind::Move => self.hover(at, e.t_ms, height, &mut events),
                MouseKind::LeftUp | MouseKind::CaptureLost => self.drag = None,
                MouseKind::Leave => {
                    self.drag = None;
                    self.last_move = None;
                    self.rub_path = 0.0;
                }
                MouseKind::RightDown | MouseKind::RightUp | MouseKind::Wheel(_) => {}
            }
        }
        self.drag_weed(local(input.cursor), &mut events);
        if input.idle {
            self.spawn(dt, growth, height);
        }
        events
    }

    /// Height above the soil and half-width of the leaf region, logical px.
    fn shape(&self, plant: PlantKind, growth: f32, scale: f32) -> (f32, f32) {
        if self.giant <= 0.0 {
            return (plant_height(plant, growth), LEAF_REACH);
        }
        let total = giant_height_logical(self.giant, self.work_height_px, scale);
        (total + SOIL_Y, LEAF_REACH + (giant_half_width_logical(total) - crate::garden::PLANT_BOX_W * 0.5) * GIANT_LEAF_SHARE)
    }

    pub fn fx(&self) -> GardenFx {
        self.fx
    }

    /// New pot show: everything at rest.
    pub fn reset(&mut self) {
        self.fx = GardenFx::default();
        self.pest_age_s = [0.0; MAX_PESTS];
        self.pest_next_s = in_range(PEST_EVERY_S, &mut self.rng);
        self.friend_next_s = in_range(FRIEND_EVERY_S, &mut self.rng);
        self.weed_next_s = in_range(WEED_EVERY_S, &mut self.rng);
        self.last_move = None;
        self.rub_path = 0.0;
        self.rub_cooldown_s = 0.0;
        self.drag = None;
    }

    fn advance(&mut self, dt: f32, input: &GardenInput<'_>, cursor: PointF, height: f32, growth: f32) {
        let fx = &mut self.fx;
        fx.rustle *= (-dt / RUSTLE_DECAY_S).exp();
        fx.wobble *= (-dt / WOBBLE_DECAY_S).exp();
        if fx.rustle < 1e-3 {
            fx.rustle = 0.0;
        }
        if fx.wobble < 1e-3 {
            fx.wobble = 0.0;
        }
        fx.falling = fx.falling.map(|t| t + dt).filter(|t| *t < FALL_S);
        self.rub_cooldown_s = (self.rub_cooldown_s - dt).max(0.0);
        let half = self.reach - 2.0;
        let near = cursor.x.abs() < 2.0 * half && cursor.y < 10.0 && cursor.y > SOIL_Y - height - 24.0;
        let lean_target = if near { (cursor.x / half).clamp(-1.0, 1.0) * (1.0 - clamp01((cursor.x.abs() - half) / half)) } else { 0.0 };
        let face_target = if input.plant == PlantKind::Sunflower && growth >= 3.4 { (cursor.x / (2.0 * half)).clamp(-1.0, 1.0) } else { 0.0 };
        let k = 1.0 - (-dt * FOLLOW_RATE).exp();
        fx.lean += (lean_target - fx.lean) * k;
        fx.face += (face_target - fx.face) * k;
        for (slot, age) in fx.pests.iter_mut().zip(&mut self.pest_age_s) {
            *age += dt;
            if let Some(pest) = slot {
                match pest.flicked {
                    Some(t) if t + dt >= PEST_FLY_S => *slot = None,
                    Some(t) => pest.flicked = Some(t + dt),
                    None if *age >= PEST_STAY_S => *slot = None,
                    None => {}
                }
            }
        }
        for friend in fx.friends.iter_mut().flatten() {
            friend.t += dt;
        }
        let dragged = self.drag.map(|(i, _)| i);
        for (i, weed) in fx.weeds.iter_mut().enumerate() {
            if let Some(weed) = weed.as_mut().filter(|_| dragged != Some(i)) {
                weed.pull = (weed.pull - WEED_REGROW_PER_S * dt).max(0.0);
            }
        }
    }

    fn friends_leaving(&mut self, events: &mut Vec<GardenEvent>) {
        for slot in &mut self.fx.friends {
            if let Some(friend) = slot.filter(|f| f.t >= FRIEND_STAY_S) {
                *slot = None;
                events.push(GardenEvent::FriendWelcomed(friend.kind));
            }
        }
    }

    fn in_leaves(&self, at: PointF, height: f32) -> bool {
        at.x.abs() < self.reach && at.y < SOIL_Y + 4.0 && at.y > SOIL_Y - height - 10.0
    }

    fn rustle(&mut self, amount: f32) {
        self.fx.rustle = self.fx.rustle.max(amount);
    }

    fn press(&mut self, at: PointF, input: &GardenInput<'_>, scale: f32, height: f32, events: &mut Vec<GardenEvent>) {
        for slot in &mut self.fx.friends {
            if let Some(friend) = slot.filter(|f| within(f.at, at, FRIEND_REACH)) {
                *slot = None;
                events.push(GardenEvent::FriendShooed(friend.kind));
                return;
            }
        }
        if self.flick_pest_at(at, events) {
            return;
        }
        if let Some(i) = self.fx.weeds.iter().position(|w| w.is_some_and(|w| within(w.at, at, WEED_REACH))) {
            self.drag = Some((i, at));
            return;
        }
        let on_fruit = input.fruit.is_some_and(|r| r.contains(PointF::new(input.base.x + at.x * scale, input.base.y + at.y * scale)));
        if at.x.abs() <= POT_HALF_W && at.y > SOIL_Y && at.y <= 0.0 {
            self.rustle(1.0);
            self.fx.falling = None;
            events.push(GardenEvent::PotClicked);
        } else if on_fruit || self.in_leaves(at, height) {
            self.shake_leaves(1.0);
            events.push(GardenEvent::Rubbed);
        }
    }

    fn shake_leaves(&mut self, amount: f32) {
        self.rustle(amount);
        self.fx.wobble = 1.0;
        self.fx.falling = Some(0.0);
    }

    fn hover(&mut self, at: PointF, t_ms: u64, height: f32, events: &mut Vec<GardenEvent>) {
        let previous = self.last_move.replace((at, t_ms));
        let Some((from, from_ms)) = previous else { return };
        let step = from.dist(at);
        let elapsed_s = t_ms.saturating_sub(from_ms) as f32 / 1000.0;
        if elapsed_s > 0.0 && step / elapsed_s >= FLICK_SPEED {
            self.flick_pest_at(at, events);
        }
        if self.drag.is_some() || !self.in_leaves(at, height) {
            self.rub_path = 0.0;
            return;
        }
        self.rustle(0.2);
        self.rub_path += step;
        if self.rub_path >= RUB_STEP_PX && self.rub_cooldown_s <= 0.0 {
            self.rub_path = 0.0;
            self.rub_cooldown_s = RUB_COOLDOWN_S;
            self.shake_leaves(0.7);
            events.push(GardenEvent::Rubbed);
        }
    }

    fn flick_pest_at(&mut self, at: PointF, events: &mut Vec<GardenEvent>) -> bool {
        let Some(pest) = self.fx.pests.iter_mut().flatten().find(|p| p.flicked.is_none() && within(p.at, at, PEST_REACH)) else { return false };
        pest.flicked = Some(0.0);
        events.push(GardenEvent::PestFlicked);
        true
    }

    fn drag_weed(&mut self, cursor: PointF, events: &mut Vec<GardenEvent>) {
        let Some((i, start)) = self.drag else { return };
        let Some(weed) = self.fx.weeds[i].as_mut() else {
            self.drag = None;
            return;
        };
        weed.pull = weed.pull.max(clamp01(cursor.dist(start) / WEED_PULL_PX));
        if weed.pull >= 1.0 {
            self.fx.weeds[i] = None;
            self.drag = None;
            events.push(GardenEvent::WeedPulled);
        }
    }

    fn spawn(&mut self, dt: f32, growth: f32, height: f32) {
        self.pest_next_s -= dt;
        self.friend_next_s -= dt;
        self.weed_next_s -= dt;
        if self.pest_next_s <= 0.0 {
            self.pest_next_s = in_range(PEST_EVERY_S, &mut self.rng);
            if growth >= PEST_MIN_GROWTH {
                let side = if self.rng.bool() { 1.0 } else { -1.0 };
                let at = PointF::new(side * (8.0 + (self.reach - 24.0) * self.rng.f32()), SOIL_Y - height * (0.3 + 0.5 * self.rng.f32()));
                if let Some(i) = self.fx.pests.iter().position(|p| p.is_none()) {
                    self.fx.pests[i] = Some(PestFx { at, flicked: None });
                    self.pest_age_s[i] = 0.0;
                }
            }
        }
        if self.friend_next_s <= 0.0 {
            self.friend_next_s = in_range(FRIEND_EVERY_S, &mut self.rng);
            let kind = [Friend::Bee, Friend::Ladybug, Friend::Snail][self.rng.usize(..3)];
            let side = if self.rng.bool() { 1.0 } else { -1.0 };
            let at = match kind {
                Friend::Bee => PointF::new(side * (self.reach - 12.0), SOIL_Y - height * 0.6),
                Friend::Ladybug => PointF::new(side * 10.0 * self.reach / LEAF_REACH, SOIL_Y - height * 0.4),
                Friend::Snail => PointF::new(side * 24.0, SOIL_Y - 2.0),
            };
            if let Some(slot) = self.fx.friends.iter_mut().find(|f| f.is_none()) {
                *slot = Some(FriendFx { kind, at, t: 0.0 });
            }
        }
        if self.weed_next_s <= 0.0 {
            self.weed_next_s = in_range(WEED_EVERY_S, &mut self.rng);
            let at = PointF::new(-24.0 + 48.0 * self.rng.f32(), SOIL_Y + 1.0);
            if let Some(slot) = self.fx.weeds.iter_mut().find(|w| w.is_none()) {
                *slot = Some(WeedFx { at, pull: 0.0 });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: PointF = PointF { x: 500.0, y: 500.0 };
    const SCALE: f32 = 1.6;
    /// A cursor position (pot-local) far from the plant.
    const FAR: PointF = PointF { x: 600.0, y: 0.0 };

    fn screen(local: PointF) -> PointF {
        PointF::new(BASE.x + local.x * SCALE, BASE.y + local.y * SCALE)
    }

    fn mouse(kind: MouseKind, local: PointF, t_ms: u64) -> MouseEvent {
        MouseEvent { layer: LayerId::Garden, kind, pos: screen(local), t_ms }
    }

    fn input<'a>(dt: f32, mouse: &'a [MouseEvent], cursor: PointF, plant: PlantKind, idle: bool) -> GardenInput<'a> {
        GardenInput { dt, mono_ms: 0, mouse, cursor: screen(cursor), base: BASE, scale: SCALE, plant, growth: 4.0, fruit: None, idle }
    }

    fn step(play: &mut GardenPlay, dt: f32, mouse: &[MouseEvent], cursor: PointF, idle: bool) -> Vec<GardenEvent> {
        play.update(&input(dt, mouse, cursor, PlantKind::Orange, idle))
    }

    /// Idles in 0.1 s steps until `found` holds.
    fn idle_until(play: &mut GardenPlay, found: impl Fn(&GardenFx) -> bool) {
        for _ in 0..4000 {
            step(play, 0.1, &[], FAR, true);
            if found(&play.fx()) {
                return;
            }
        }
        panic!("never appeared");
    }

    #[test]
    fn the_default_fx_changes_nothing() {
        let fx = GardenFx::default();
        assert!(fx.pests.iter().all(|p| p.is_none()));
        assert!(fx.friends.iter().all(|f| f.is_none()) && fx.weeds.iter().all(|w| w.is_none()));
        assert_eq!((fx.rustle, fx.wobble, fx.lean, fx.face, fx.falling), (0.0, 0.0, 0.0, 0.0, None));
    }

    #[test]
    fn a_click_on_the_leaves_rustles_once_and_everything_rests_again() {
        let mut play = GardenPlay::new(1);
        let click = [mouse(MouseKind::LeftDown, PointF::new(0.0, -90.0), 10)];
        assert_eq!(step(&mut play, 0.016, &click, FAR, false), vec![GardenEvent::Rubbed]);
        let fx = play.fx();
        assert!(fx.rustle > 0.9 && fx.wobble > 0.9 && fx.falling.is_some());
        assert!(step(&mut play, 0.016, &[], FAR, false).is_empty());
        for _ in 0..400 {
            step(&mut play, 0.016, &[], FAR, false);
        }
        assert_eq!(play.fx(), GardenFx::default());
    }

    #[test]
    fn a_click_on_the_pot_rustles_it_and_is_not_a_rub() {
        let mut play = GardenPlay::new(1);
        let click = [mouse(MouseKind::LeftDown, PointF::new(5.0, -20.0), 10)];
        assert_eq!(step(&mut play, 0.016, &click, FAR, false), vec![GardenEvent::PotClicked]);
        assert!(play.fx().rustle > 0.9);
    }

    #[test]
    fn other_layers_and_empty_air_do_nothing() {
        let mut play = GardenPlay::new(1);
        let mut other = mouse(MouseKind::LeftDown, PointF::new(0.0, -90.0), 10);
        other.layer = LayerId::Giot;
        let air = mouse(MouseKind::LeftDown, PointF::new(300.0, -90.0), 20);
        assert!(step(&mut play, 0.016, &[other, air], FAR, false).is_empty());
        assert_eq!(play.fx().rustle, 0.0);
    }

    #[test]
    fn rubbing_across_the_leaves_fires_once_per_stretch() {
        let mut play = GardenPlay::new(1);
        let moves: Vec<MouseEvent> = (0..60).map(|i| mouse(MouseKind::Move, PointF::new(-30.0 + i as f32 * 1.2, -70.0), 100 + i * 30)).collect();
        assert_eq!(step(&mut play, 0.016, &moves, FAR, false), vec![GardenEvent::Rubbed]);
        assert!(play.fx().rustle > 0.5);
    }

    #[test]
    fn a_pest_is_flicked_by_a_click_or_a_quick_pass_and_flies_off() {
        for quick in [false, true] {
            let mut play = GardenPlay::new(2);
            idle_until(&mut play, |fx| fx.pests.iter().any(Option::is_some));
            let at = play.fx().pests.iter().flatten().next().expect("pest").at;
            let events = if quick {
                let pass = [mouse(MouseKind::Move, PointF::new(at.x - 12.0, at.y), 1000), mouse(MouseKind::Move, PointF::new(at.x + 1.0, at.y), 1010)];
                step(&mut play, 0.016, &pass, FAR, false)
            } else {
                step(&mut play, 0.016, &[mouse(MouseKind::LeftDown, at, 1000)], FAR, false)
            };
            assert_eq!(events, vec![GardenEvent::PestFlicked], "quick={quick}");
            assert!(play.fx().pests.iter().flatten().all(|p| p.flicked.is_some()));
            let again = [mouse(MouseKind::LeftDown, at, 1100)];
            assert!(!step(&mut play, 0.016, &again, FAR, false).contains(&GardenEvent::PestFlicked), "a flicked pest cannot be flicked twice");
            for _ in 0..60 {
                step(&mut play, 0.016, &[], FAR, false);
            }
            assert!(play.fx().pests.iter().all(Option::is_none));
        }
    }

    #[test]
    fn a_slow_pass_leaves_the_pest_alone() {
        let mut play = GardenPlay::new(2);
        idle_until(&mut play, |fx| fx.pests.iter().any(Option::is_some));
        let at = play.fx().pests.iter().flatten().next().expect("pest").at;
        let pass = [mouse(MouseKind::Move, PointF::new(at.x - 3.0, at.y), 1000), mouse(MouseKind::Move, at, 1500)];
        assert!(!step(&mut play, 0.016, &pass, FAR, false).contains(&GardenEvent::PestFlicked));
    }

    #[test]
    fn a_friend_that_is_left_alone_is_welcomed_and_one_that_is_clicked_is_shooed() {
        let mut play = GardenPlay::new(3);
        idle_until(&mut play, |fx| fx.friends.iter().any(Option::is_some));
        let friend = play.fx().friends.iter().flatten().next().copied().expect("friend");
        let mut welcomed = Vec::new();
        for _ in 0..(FRIEND_STAY_S * 12.0) as usize {
            welcomed.extend(step(&mut play, 0.1, &[], FAR, false));
        }
        assert_eq!(welcomed, vec![GardenEvent::FriendWelcomed(friend.kind)]);
        assert!(play.fx().friends.iter().all(Option::is_none));

        let mut play = GardenPlay::new(3);
        idle_until(&mut play, |fx| fx.friends.iter().any(Option::is_some));
        let friend = play.fx().friends.iter().flatten().next().copied().expect("friend");
        let events = step(&mut play, 0.016, &[mouse(MouseKind::LeftDown, friend.at, 5)], FAR, false);
        assert_eq!(events, vec![GardenEvent::FriendShooed(friend.kind)]);
        assert!(play.fx().friends.iter().all(Option::is_none));
    }

    #[test]
    fn a_weed_is_pulled_out_by_dragging_it_away_and_springs_back_if_let_go() {
        let mut play = GardenPlay::new(4);
        idle_until(&mut play, |fx| fx.weeds.iter().any(Option::is_some));
        let at = play.fx().weeds.iter().flatten().next().expect("weed").at;
        assert!(step(&mut play, 0.016, &[mouse(MouseKind::LeftDown, at, 5)], at, false).is_empty());
        step(&mut play, 0.016, &[], at.offset(0.0, -14.0), false);
        assert!(play.fx().weeds.iter().flatten().next().expect("weed").pull > 0.3);
        step(&mut play, 0.016, &[mouse(MouseKind::LeftUp, at, 50)], at.offset(0.0, -14.0), false);
        for _ in 0..80 {
            step(&mut play, 0.016, &[], at, false);
        }
        assert_eq!(play.fx().weeds.iter().flatten().next().expect("weed").pull, 0.0);
        step(&mut play, 0.016, &[mouse(MouseKind::LeftDown, at, 5)], at, false);
        assert_eq!(step(&mut play, 0.016, &[], at.offset(5.0, -40.0), false), vec![GardenEvent::WeedPulled]);
        assert!(play.fx().weeds.iter().all(Option::is_none));
        assert!(step(&mut play, 0.016, &[], at.offset(5.0, -80.0), false).is_empty());
    }

    #[test]
    fn the_sunflower_faces_the_cursor_and_the_leaves_lean_away_from_it() {
        let mut play = GardenPlay::new(5);
        let near = PointF::new(-30.0, -60.0);
        for _ in 0..40 {
            play.update(&GardenInput { growth: 5.0, ..input(0.1, &[], near, PlantKind::Sunflower, false) });
        }
        let fx = play.fx();
        assert!(fx.face < -0.3 && fx.lean < -0.3, "{fx:?}");
        for _ in 0..80 {
            play.update(&GardenInput { growth: 5.0, ..input(0.1, &[], near, PlantKind::Cactus, false) });
        }
        assert!(play.fx().face.abs() < 1e-3, "no other plant turns");
        for _ in 0..80 {
            step(&mut play, 0.1, &[], FAR, false);
        }
        assert!(play.fx().lean.abs() < 1e-3);
    }

    #[test]
    fn nothing_spawns_unless_idle_and_the_caps_hold() {
        let mut play = GardenPlay::new(6);
        for _ in 0..3000 {
            step(&mut play, 0.1, &[], FAR, false);
        }
        assert_eq!(play.fx(), GardenFx::default());
        let mut most = (0, 0, 0);
        for _ in 0..40_000 {
            step(&mut play, 0.25, &[], FAR, true);
            let fx = play.fx();
            most = (most.0.max(fx.pests.iter().flatten().count()), most.1.max(fx.friends.iter().flatten().count()), most.2.max(fx.weeds.iter().flatten().count()));
        }
        assert!(most.0 >= 1 && most.1 >= 1 && most.2 >= 1, "{most:?}");
        assert!(most.0 <= MAX_PESTS && most.1 <= MAX_FRIENDS && most.2 <= MAX_WEEDS);
    }

    #[test]
    fn results_are_the_same_at_30_60_and_100_fps() {
        let run = |fps: usize| {
            let mut play = GardenPlay::new(7);
            let click = [mouse(MouseKind::LeftDown, PointF::new(0.0, -90.0), 10)];
            let mut events = step(&mut play, 0.0, &click, PointF::new(-20.0, -60.0), true);
            for _ in 0..fps {
                events.extend(step(&mut play, 1.0 / fps as f32, &[], PointF::new(-20.0, -60.0), true));
            }
            (play.fx(), events)
        };
        let (base, base_events) = run(30);
        for fps in [60, 100] {
            let (fx, events) = run(fps);
            assert_eq!(events, base_events);
            for (a, b) in [(fx.rustle, base.rustle), (fx.wobble, base.wobble), (fx.lean, base.lean), (fx.face, base.face)] {
                assert!((a - b).abs() < 2e-3, "fps {fps}: {a} vs {b}");
            }
            assert!((fx.falling.unwrap_or(9.0) - base.falling.unwrap_or(9.0)).abs() < 0.05);
        }
        let long = |fps: usize| {
            let mut play = GardenPlay::new(7);
            let mut events = Vec::new();
            for _ in 0..fps * 150 {
                events.extend(step(&mut play, 1.0 / fps as f32, &[], FAR, true));
            }
            (play.fx().weeds.map(|w| w.map(|w| w.at)), events)
        };
        assert_eq!(long(30), long(100));
    }

    #[test]
    fn reset_puts_everything_at_rest() {
        let mut play = GardenPlay::new(8);
        idle_until(&mut play, |fx| fx.weeds.iter().any(Option::is_some));
        step(&mut play, 0.016, &[mouse(MouseKind::LeftDown, PointF::new(0.0, -90.0), 10)], FAR, false);
        play.reset();
        assert_eq!(play.fx(), GardenFx::default());
    }

    #[test]
    fn a_giant_widens_the_hit_areas_and_keeps_visitors_inside_its_layer() {
        let work = 1000.0;
        let (h, w) = {
            let h = giant_height_logical(6.0, work, SCALE);
            (h, giant_half_width_logical(h))
        };
        let high_click = [mouse(MouseKind::LeftDown, PointF::new(w * 0.6, -h * 0.6), 10)];
        let mut ordinary = GardenPlay::new(1);
        assert!(step(&mut ordinary, 0.016, &high_click, FAR, false).is_empty());
        let mut giant = GardenPlay::new(1);
        giant.set_giant(6.0, work);
        assert_eq!(giant.update(&GardenInput { growth: 6.0, ..input(0.016, &high_click, FAR, PlantKind::Orange, false) }), vec![GardenEvent::Rubbed]);
        let m = 24.0;
        let mut giant = GardenPlay::new(6);
        giant.set_giant(6.0, work);
        let mut seen = (false, false);
        for _ in 0..40_000 {
            giant.update(&GardenInput { growth: 6.0, ..input(0.25, &[], FAR, PlantKind::Orange, true) });
            let fx = giant.fx();
            for at in fx.pests.iter().flatten().map(|p| p.at).chain(fx.friends.iter().flatten().map(|f| f.at)) {
                assert!(at.x.abs() <= w + m && at.y >= -(h + m) && at.y <= 0.0, "{at:?} outside {w} x {h}");
                seen = (seen.0 || at.y < -200.0, seen.1 || at.x.abs() > 60.0);
            }
        }
        assert_eq!(seen, (true, true), "visitors reach the upper and outer parts of the giant");
    }
}
