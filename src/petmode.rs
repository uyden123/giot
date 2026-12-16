//! Pet mode (docs/arch/architecture.md § Pet mode): opt-in (`[pet] enabled`, default off). A small Giọt keeps walking along the taskbar edge on `LayerId::Companion` at `[pet] fps`,
//! sits and naps now and then, answers a click and hides while an app is fullscreen. It is the only feature that keeps the animation timer running while nothing else is shown,
//! so the cost is documented in the README (a few percent of one core at 15 fps) and it never starts by itself.
//! Pure: `PetWalker::update` is a function of its state, `dt` and `PetInput`.

use crate::character::expression::Expression;
use crate::character::Pose;
use crate::frame::Edge;
use crate::geom::{PointF, RectF};
use std::f32::consts::TAU;

/// What the pet reads each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PetInput {
    pub cursor: PointF,
    /// The work area of the stage monitor and the taskbar side feet stand on.
    pub work: RectF,
    pub taskbar: Edge,
    /// Physical px per logical px for the pet's own size (`[pet] size` times the monitor scale).
    pub scale: f32,
    /// A left click landed on the pet this frame.
    pub clicked: bool,
    /// An app is fullscreen or presenting (`FrameInput::fullscreen`): the pet is hidden and parked.
    pub fullscreen: bool,
    /// Giọt herself is on stage (a show or the Pomodoro focus): the pet steps aside.
    pub stage_busy: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PetState {
    Walking,
    Sitting,
    Napping,
    Waving,
    /// Reacting to a click (hop and hearts).
    Delighted,
}

/// What to draw this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PetFrame {
    pub visible: bool,
    pub feet: PointF,
    pub pose: Pose,
    pub flip_x: bool,
    pub expr: Option<Expression>,
    /// A heart burst this frame (a click).
    pub heart: bool,
    /// The click earns one `pet_mode_chat` line (rate-limited by the world).
    pub chat: bool,
}

/// Logical px of one walking step cycle, speed and body size at `scale` 1.
const STRIDE_LOGICAL: f32 = 40.0;
const WALK_SPEED: f32 = 34.0;
const HALF_WIDTH: f32 = 26.0;
const BODY_HEIGHT: f32 = 96.0;
const HOP_HEIGHT: f32 = 16.0;
/// A heart burst and a chat line at most this often.
const REACT_GAP_S: f32 = 20.0;
const DELIGHTED_S: f32 = 1.1;
const WAVE_S: f32 = 2.0;
const NEAR_CURSOR: f32 = 90.0;
/// Longest step that is simulated at once; a stalled frame never teleports the pet.
const MAX_DT: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PetWalker {
    state: PetState,
    x: f32,
    dir: f32,
    t_in_state: f32,
    state_len: f32,
    clock: f32,
    since_react: f32,
    rng: u64,
    feet_y: f32,
    /// Distance walked so far (px), which drives the stride so the legs follow the ground.
    walked: f32,
}

impl PetWalker {
    pub fn new(seed: u64) -> PetWalker {
        let mut w = PetWalker { state: PetState::Walking, x: f32::NAN, dir: 1.0, t_in_state: 0.0, state_len: 0.0, clock: 0.0, since_react: REACT_GAP_S, rng: seed ^ 0x9E37_79B9_7F4A_7C15, feet_y: 0.0, walked: 0.0 };
        w.dir = if w.next_unit() < 0.5 { -1.0 } else { 1.0 };
        w.state_len = w.pick_len(PetState::Walking);
        w
    }

    pub fn update(&mut self, dt: f32, input: &PetInput) -> PetFrame {
        let dt = if dt.is_finite() { dt.clamp(0.0, MAX_DT) } else { 0.0 };
        let (min_x, max_x) = Self::range(input);
        self.feet_y = if input.taskbar == Edge::Top { input.work.top + BODY_HEIGHT * input.scale } else { input.work.bottom };
        if !self.x.is_finite() {
            self.x = min_x + (max_x - min_x) * self.next_unit();
        }
        self.x = self.x.clamp(min_x, max_x);
        if input.fullscreen || input.stage_busy {
            return PetFrame { visible: false, feet: PointF::new(self.x, self.feet_y), pose: Pose::Stand, flip_x: self.dir < 0.0, expr: None, heart: false, chat: false };
        }
        self.clock += dt;
        self.since_react += dt;
        let (mut heart, mut chat) = (false, false);
        if input.clicked {
            if self.since_react >= REACT_GAP_S {
                heart = true;
                chat = true;
                self.since_react = 0.0;
            }
            self.enter(PetState::Delighted);
        }
        let mut left = dt;
        while left > 0.0 {
            let step = left.min((self.state_len - self.t_in_state).max(0.0));
            if self.state == PetState::Walking {
                let d = WALK_SPEED * input.scale * step;
                self.x += self.dir * d;
                self.walked += d;
                if self.x <= min_x || self.x >= max_x {
                    self.x = self.x.clamp(min_x, max_x);
                    self.dir = -self.dir;
                }
            }
            self.t_in_state += step;
            left -= step;
            if self.t_in_state >= self.state_len {
                let next = self.pick_next();
                self.enter(next);
            } else if step <= 0.0 {
                break;
            }
        }
        self.frame(input, heart, chat)
    }

    pub fn state(&self) -> PetState {
        self.state
    }

    fn range(input: &PetInput) -> (f32, f32) {
        let half = HALF_WIDTH * input.scale;
        let (lo, hi) = (input.work.left + half, input.work.right - half);
        if lo <= hi {
            (lo, hi)
        } else {
            let mid = input.work.center().x;
            (mid, mid)
        }
    }

    fn frame(&self, input: &PetInput, heart: bool, chat: bool) -> PetFrame {
        let s = input.scale;
        let progress = if self.state_len > 0.0 { (self.t_in_state / self.state_len).clamp(0.0, 1.0) } else { 0.0 };
        let near = (input.cursor.x - self.x).abs() < NEAR_CURSOR * s && (input.cursor.y - self.feet_y).abs() < (BODY_HEIGHT + 24.0) * s;
        let mut hop = 0.0;
        let (pose, expr) = match self.state {
            PetState::Walking => (Pose::Walk { phase: (self.walked / (STRIDE_LOGICAL * s)).fract() }, Some(Expression::Happy)),
            PetState::Sitting => (Pose::Sit { swing: (self.clock * 2.2).sin() * 0.5 }, Some(Expression::Neutral)),
            PetState::Napping => (Pose::Sleep, Some(Expression::Sleeping)),
            PetState::Waving => (Pose::Wave { phase: (self.t_in_state / WAVE_S * 2.0).fract() }, Some(Expression::Elated)),
            PetState::Delighted => {
                hop = (progress * TAU * 1.5).sin().abs() * HOP_HEIGHT * s * (1.0 - progress);
                (Pose::Jump, Some(Expression::Laughing))
            }
        };
        let expr = if near && matches!(self.state, PetState::Walking | PetState::Sitting) { Some(Expression::Curious) } else { expr };
        PetFrame { visible: true, feet: PointF::new(self.x, self.feet_y - hop), pose, flip_x: self.dir < 0.0, expr, heart, chat }
    }

    fn enter(&mut self, state: PetState) {
        self.state = state;
        self.t_in_state = 0.0;
        self.state_len = self.pick_len(state);
        if state == PetState::Walking && self.next_unit() < 0.5 {
            self.dir = -self.dir;
        }
    }

    fn pick_len(&mut self, state: PetState) -> f32 {
        let u = self.next_unit();
        match state {
            PetState::Walking => 5.0 + 6.0 * u,
            PetState::Sitting => 3.0 + 4.0 * u,
            PetState::Napping => 8.0 + 8.0 * u,
            PetState::Waving => WAVE_S,
            PetState::Delighted => DELIGHTED_S,
        }
    }

    fn pick_next(&mut self) -> PetState {
        let u = self.next_unit();
        match self.state {
            PetState::Walking if u < 0.45 => PetState::Sitting,
            PetState::Walking if u < 0.6 => PetState::Waving,
            PetState::Walking => PetState::Walking,
            PetState::Sitting if u < 0.3 => PetState::Napping,
            PetState::Sitting if u < 0.45 => PetState::Waving,
            PetState::Napping | PetState::Sitting | PetState::Waving | PetState::Delighted => PetState::Walking,
        }
    }

    /// xorshift64*, mapped to 0..1; consumed only at state changes, so the path does not depend on the frame rate.
    fn next_unit(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> PetInput {
        PetInput { cursor: PointF::new(-9999.0, -9999.0), work: RectF::new(0.0, 0.0, 1200.0, 800.0), taskbar: Edge::Bottom, scale: 0.5, clicked: false, fullscreen: false, stage_busy: false }
    }

    fn run(fps: f32, seconds: f32) -> (PetWalker, PetFrame) {
        let mut w = PetWalker::new(7);
        let n = (fps * seconds).round() as u32;
        let mut f = w.update(0.0, &input());
        for _ in 0..n {
            f = w.update(1.0 / fps, &input());
        }
        (w, f)
    }

    #[test]
    fn same_trajectory_at_any_frame_rate() {
        let (_, a) = run(30.0, 40.0);
        let (_, b) = run(60.0, 40.0);
        let (_, c) = run(100.0, 40.0);
        assert!((a.feet.x - b.feet.x).abs() < 1.0 && (b.feet.x - c.feet.x).abs() < 1.0, "{} {} {}", a.feet.x, b.feet.x, c.feet.x);
    }

    #[test]
    fn stays_on_the_work_edge() {
        let mut w = PetWalker::new(3);
        let i = input();
        for _ in 0..6000 {
            let f = w.update(1.0 / 15.0, &i);
            assert!(f.feet.x >= i.work.left && f.feet.x <= i.work.right && f.feet.y <= i.work.bottom && f.feet.y > i.work.bottom - 20.0);
        }
    }

    #[test]
    fn hidden_while_fullscreen_or_busy_and_parked() {
        let mut w = PetWalker::new(1);
        let mut i = input();
        let before = w.update(0.1, &i).feet;
        i.fullscreen = true;
        let f = w.update(5.0, &i);
        assert!(!f.visible && f.feet == before);
        i.fullscreen = false;
        i.stage_busy = true;
        assert!(!w.update(0.1, &i).visible);
    }

    #[test]
    fn click_hearts_once_per_gap_and_hops() {
        let mut w = PetWalker::new(2);
        let mut i = input();
        w.update(0.1, &i);
        i.clicked = true;
        let f = w.update(0.05, &i);
        assert!(f.heart && f.chat && w.state() == PetState::Delighted);
        let again = w.update(0.05, &i);
        assert!(!again.heart && !again.chat);
    }

    #[test]
    #[ignore]
    fn pet_sheet() {
        use crate::character::expression::params;
        use crate::character::{Character, DrawParams};
        let giot = crate::character::giot::GiotCharacter::new();
        let poses = [Pose::Walk { phase: 0.1 }, Pose::Walk { phase: 0.6 }, Pose::Sit { swing: 0.3 }, Pose::Sleep, Pose::Wave { phase: 0.25 }, Pose::Jump];
        let exprs = [Expression::Happy, Expression::Happy, Expression::Neutral, Expression::Sleeping, Expression::Elated, Expression::Laughing];
        let mut pm = tiny_skia::Pixmap::new(poses.len() as u32 * 90, 120).unwrap();
        pm.fill(tiny_skia::Color::from_rgba8(236, 241, 245, 255));
        for (i, (pose, expr)) in poses.iter().zip(exprs).enumerate() {
            let p = DrawParams {
                pose: *pose,
                expr: params(expr),
                t: 0.7,
                look: PointF::new(0.0, 0.0),
                blink: 0.0,
                squash: 1.0,
                rotation: 0.0,
                flip_x: false,
                plumpness: 1.0,
                accessories: &[],
                held: None,
                tint: None,
                dissolve: 0.0,
                scale: 0.5,
                talking: false,
                leaving: false,
                alive: crate::alive::AliveFrame::NEUTRAL,
            };
            giot.draw(&mut pm.as_mut(), PointF::new(i as f32 * 90.0 + 45.0, 100.0), &p);
        }
        crate::render::save_png_sheet(&pm, "pet_frames").unwrap();
    }
}
