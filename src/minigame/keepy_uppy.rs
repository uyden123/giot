//! Tâng Giọt: A droplet falls under gravity; a left click under it (within its radius) bounces it up with a push away from the click point. Score = bounces; the game ends when the drop touches the floor or at `DURATION_S`. Gravity and bounce are dt-based, identical at 30 and 100 fps.
//! Duration `DURATION_S`; the area, drawing and rules live here only (no other module reads this game's state).

use super::{draw_drop, draw_ring, palette, scaled, Commentary, Core, GameCue, GameId, GameInput, GameResult, GameSetup, GameStatus, Minigame, Placement, PlayArea, HUD_H, STEP_S};
use crate::geom::{PointF, RectF};
use crate::render::text::Fonts;
use crate::render::{ellipse, fill, rgba, rounded_rect};
use tiny_skia::PixmapMut;

pub const DURATION_S: f32 = 45.0;

const SIZE: (f32, f32) = (380.0, 460.0);
const DROP_R: f32 = 20.0;
const GRAVITY: f32 = 900.0;
const FLOOR_Y: f32 = SIZE.1 - 8.0;
/// A click within this many radii of the drop's center counts.
const REACH_RADII: f32 = 1.7;
const PUSH_SPEED: f32 = 640.0;
const MIN_LIFT_SPEED: f32 = 420.0;
const MAX_SIDE_SPEED: f32 = 320.0;
const COMBO: u32 = 5;
const BOUNCE_FX_S: f32 = 0.25;

pub struct KeepyUppy {
    core: Core,
    pos: PointF,
    vel: PointF,
    last_bounce: Option<(PointF, f32)>,
}

impl KeepyUppy {
    pub fn new(setup: &GameSetup) -> KeepyUppy {
        KeepyUppy { core: Core::new(setup.seed), pos: PointF::new(SIZE.0 * 0.5, 120.0), vel: PointF::default(), last_bounce: None }
    }

    fn click(&mut self, at: PointF) {
        if self.pos.dist(at) > DROP_R * REACH_RADII {
            return;
        }
        let away = PointF::new(self.pos.x - at.x, self.pos.y - at.y);
        let len = away.len();
        let dir = if len < 0.001 { PointF::new(0.0, -1.0) } else { PointF::new(away.x / len, away.y / len) };
        self.vel = PointF::new((dir.x * PUSH_SPEED).clamp(-MAX_SIDE_SPEED, MAX_SIDE_SPEED), (dir.y * PUSH_SPEED).min(-MIN_LIFT_SPEED));
        self.last_bounce = Some((at, self.core.t));
        self.core.add(1);
        if self.core.score.is_multiple_of(COMBO) {
            self.core.cheer();
        }
    }

    fn step(&mut self) {
        self.core.t += STEP_S;
        self.vel.y += GRAVITY * STEP_S;
        self.pos = PointF::new(self.pos.x + self.vel.x * STEP_S, self.pos.y + self.vel.y * STEP_S);
        if self.pos.x < DROP_R || self.pos.x > SIZE.0 - DROP_R {
            self.pos.x = self.pos.x.clamp(DROP_R, SIZE.0 - DROP_R);
            self.vel.x = -self.vel.x;
        }
        if self.pos.y < HUD_H + DROP_R {
            self.pos.y = HUD_H + DROP_R;
            self.vel.y = self.vel.y.abs() * 0.5;
        }
        if self.pos.y + DROP_R >= FLOOR_Y {
            self.pos.y = FLOOR_Y - DROP_R;
            self.core.finish(GameResult::Finished);
        } else if self.core.t >= DURATION_S {
            self.core.finish(GameResult::Finished);
        }
    }
}

impl Minigame for KeepyUppy {
    fn id(&self) -> GameId {
        GameId::KeepyUppy
    }

    fn area(&self) -> PlayArea {
        PlayArea { size: SIZE, placement: Placement::Interior }
    }

    fn update(&mut self, input: &GameInput) -> Vec<GameCue> {
        if !self.core.playing() {
            return Vec::new();
        }
        for click in input.left_clicks() {
            self.click(click);
        }
        for _ in 0..self.core.steps(input.dt) {
            if self.core.playing() {
                self.step();
            }
        }
        self.core.take_cues()
    }

    fn status(&self) -> GameStatus {
        self.core.status
    }

    fn score(&self) -> u32 {
        self.core.score
    }

    fn draw(&self, pm: &mut PixmapMut<'_>, scale: f32, _fonts: &mut Fonts) {
        let ts = scaled(scale);
        let height = ((FLOOR_Y - self.pos.y) / SIZE.1).clamp(0.0, 1.0);
        if let Some(shadow) = ellipse(self.pos.x, FLOOR_Y - 2.0, DROP_R * (1.4 - 0.7 * height), 5.0 * (1.2 - 0.6 * height)) {
            fill(pm, &shadow, palette::shade(), ts);
        }
        if let Some(floor) = rounded_rect(&RectF::new(6.0, FLOOR_Y, SIZE.0 - 6.0, SIZE.1 - 2.0), 3.0) {
            fill(pm, &floor, palette::bad(), ts);
        }
        if let Some((at, t)) = self.last_bounce.filter(|(_, t)| self.core.t - t < BOUNCE_FX_S) {
            let k = (self.core.t - t) / BOUNCE_FX_S;
            draw_ring(pm, scale, at, DROP_R * (0.6 + k), 3.0 * (1.0 - k) + 0.5, rgba(88, 178, 240, (220.0 * (1.0 - k)) as u8));
        }
        let squash = (self.vel.y.abs() / 900.0).min(0.2);
        draw_drop(pm, scale, self.pos, DROP_R * (1.0 - squash * 0.2), palette::water());
        let eye = rgba(40, 56, 84, 255);
        for dx in [-6.0, 6.0] {
            if let Some(e) = crate::render::circle(self.pos.x + dx, self.pos.y + 2.0, 2.2) {
                fill(pm, &e, eye, ts);
            }
        }
    }

    fn commentary(&self) -> Commentary {
        self.core.commentary()
    }

    fn time_left_s(&self) -> Option<f32> {
        Some(self.core.time_left(DURATION_S))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minigame::harness::{self, Moves};

    /// Bounces the falling drop from just under it, `bounces` times, then lets it fall.
    fn bounce(bounces: u32) -> impl Fn(&KeepyUppy, f32) -> Moves {
        move |game, _| {
            let ready = game.core.score < bounces && game.vel.y > 0.0 && game.pos.y > 260.0;
            Moves { cursor: None, clicks: if ready { vec![PointF::new(game.pos.x, game.pos.y + 8.0)] } else { Vec::new() } }
        }
    }

    #[test]
    fn six_bounces_then_the_floor_end_the_same_way_at_30_and_100_fps_and_at_150_percent() {
        let make = || KeepyUppy::new(&harness::setup(1));
        let out = harness::same_at_both_rates(make, 1.0, 60.0, bounce(6));
        assert_eq!((out.score, out.status), (6, GameStatus::Over(GameResult::Finished)));
        assert!(out.seconds < DURATION_S);
        assert_eq!(out.count(GameCue::Cheer), 1);
        assert_eq!(harness::same_at_both_rates(make, 1.5, 60.0, bounce(6)).score, 6);
    }

    #[test]
    fn never_clicking_drops_the_drop_and_a_far_click_does_nothing() {
        let mut game = KeepyUppy::new(&harness::setup(1));
        let far = PointF::new(game.pos.x + 90.0, game.pos.y);
        game.update(&harness::input(0.0, 0, far, &[far]));
        assert_eq!(game.score(), 0);
        let out = harness::run(&mut game, 60, 1.0, 60.0, |_, _| Moves::default());
        assert_eq!((out.score, out.status), (0, GameStatus::Over(GameResult::Finished)));
        assert!(out.seconds < 1.5, "{out:?}");
        assert_eq!(out.count(GameCue::Lose), 1);
    }

    #[test]
    fn a_click_to_the_side_pushes_the_drop_the_other_way_and_walls_bounce_it_back() {
        let mut game = KeepyUppy::new(&harness::setup(1));
        game.pos = PointF::new(60.0, 300.0);
        let at = PointF::new(game.pos.x + 20.0, game.pos.y + 10.0);
        game.update(&harness::input(0.0, 0, at, &[at]));
        assert!(game.vel.x < 0.0 && game.vel.y < 0.0);
        for _ in 0..40 {
            game.update(&harness::input(1.0 / 60.0, 0, at, &[]));
        }
        assert!(game.pos.x > DROP_R && game.vel.x >= 0.0, "{:?} {:?}", game.pos, game.vel);
    }

    #[test]
    #[ignore = "writes review sheets when GIOT_SHEET_DIR is set"]
    fn sheet() {
        let states: Vec<KeepyUppy> = [0.2, 3.0, 6.0]
            .into_iter()
            .map(|until| {
                let mut game = KeepyUppy::new(&harness::setup(1));
                harness::run(&mut game, 60, 1.0, until, bounce(8));
                game
            })
            .collect();
        let refs: Vec<&dyn Minigame> = states.iter().map(|g| g as &dyn Minigame).collect();
        harness::sheet("minigame_keepy_uppy", &refs, 1.0);
    }
}
