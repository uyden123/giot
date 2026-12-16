//! Đập Trà Sữa: Five holes along the bottom edge of the area (the game sits along the taskbar, `Placement::TaskbarEdge`); Trà Sữa pops out of a random hole for 0.5-1.2 s, shorter as time passes, and a left click on her scores 1; a click on a decoy Giọt drop costs 2. Timed; score = points.
//! Duration `DURATION_S`; the area, drawing and rules live here only (no other module reads this game's state).

use super::{draw_drop, lerp, palette, scaled, Commentary, Core, GameCue, GameId, GameInput, GameResult, GameSetup, GameStatus, Minigame, Placement, PlayArea, STEP_S};
use crate::geom::{PointF, RectF};
use crate::render::text::Fonts;
use crate::render::{circle, ellipse, fill, rgba, rounded_rect};
use tiny_skia::{PathBuilder, PixmapMut};

pub const DURATION_S: f32 = 30.0;

const SIZE: (f32, f32) = (520.0, 170.0);
const HOLES: usize = 5;
const GROUND_Y: f32 = SIZE.1 - 24.0;
const HIT_RADIUS: f32 = 34.0;
/// How high the sprite's center rises above the ground at full height.
const RISE_PX: f32 = 30.0;
/// Seconds to rise out of the hole and to sink back.
const RISE_S: f32 = 0.12;
/// A sprite lower than this fraction of its rise cannot be hit.
const MIN_HIT_RISE: f32 = 0.3;
const DECOY_CHANCE: f32 = 0.25;
const DECOY_PENALTY: u32 = 2;
const COMBO: u32 = 5;
const SINK_AFTER_HIT_S: f32 = 0.15;

#[derive(Clone, Copy, Debug)]
struct Pop {
    hole: usize,
    decoy: bool,
    start_s: f32,
    life_s: f32,
    hit_at_s: Option<f32>,
}

impl Pop {
    /// 0 hidden .. 1 fully out.
    fn rise(&self, t: f32) -> f32 {
        let age = t - self.start_s;
        let natural = (age / RISE_S).min((self.life_s - age) / RISE_S).clamp(0.0, 1.0);
        match self.hit_at_s {
            Some(hit) => natural.min(1.0 - (t - hit) / SINK_AFTER_HIT_S).clamp(0.0, 1.0),
            None => natural,
        }
    }

    fn center(&self, t: f32) -> PointF {
        PointF::new(hole_x(self.hole), GROUND_Y - RISE_PX * self.rise(t))
    }
}

fn hole_x(hole: usize) -> f32 {
    SIZE.0 / HOLES as f32 * (hole as f32 + 0.5)
}

pub struct WhackTraSua {
    core: Core,
    pop: Option<Pop>,
    next_pop_s: f32,
    streak: u32,
}

impl WhackTraSua {
    pub fn new(setup: &GameSetup) -> WhackTraSua {
        WhackTraSua { core: Core::new(setup.seed), pop: None, next_pop_s: 0.6, streak: 0 }
    }

    fn start_pop(&mut self) {
        let progress = (self.core.t / DURATION_S).clamp(0.0, 1.0);
        let life_s = (lerp(1.2, 0.5, progress) + 0.1 * (self.core.rng.f32() - 0.5)).clamp(0.5, 1.2);
        let hole = self.core.rng.usize(0..HOLES);
        let decoy = self.core.rng.f32() < DECOY_CHANCE;
        self.pop = Some(Pop { hole, decoy, start_s: self.core.t, life_s, hit_at_s: None });
        let gap = 0.15 + 0.25 * self.core.rng.f32();
        self.next_pop_s = self.core.t + life_s + gap;
    }

    fn click(&mut self, at: PointF) {
        let t = self.core.t;
        let Some(pop) = self.pop.as_mut() else { return };
        if pop.hit_at_s.is_some() || pop.rise(t) < MIN_HIT_RISE || pop.center(t).dist(at) > HIT_RADIUS {
            return;
        }
        pop.hit_at_s = Some(t);
        if pop.decoy {
            self.core.sub(DECOY_PENALTY);
            self.streak = 0;
            self.core.miss();
        } else {
            self.core.add(1);
            self.streak += 1;
            if self.streak.is_multiple_of(COMBO) {
                self.core.cheer();
            }
        }
    }

    fn step(&mut self) {
        self.core.t += STEP_S;
        if self.pop.is_some_and(|p| self.core.t >= p.start_s + p.life_s) {
            self.pop = None;
        }
        if self.core.t >= self.next_pop_s {
            self.start_pop();
        }
        if self.core.t >= DURATION_S {
            self.core.finish(GameResult::Finished);
        }
    }
}

impl Minigame for WhackTraSua {
    fn id(&self) -> GameId {
        GameId::WhackTraSua
    }

    fn area(&self) -> PlayArea {
        PlayArea { size: SIZE, placement: Placement::TaskbarEdge }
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
        if let Some(pop) = self.pop.filter(|p| p.rise(self.core.t) > 0.0) {
            let c = pop.center(self.core.t);
            if pop.decoy {
                draw_drop(pm, scale, c, 20.0, palette::water());
                draw_face(pm, scale, PointF::new(c.x, c.y + 2.0), 20.0, false);
            } else {
                draw_tea_cup(pm, scale, c, pop.hit_at_s.is_some());
            }
        }
        if let Some(ground) = rounded_rect(&RectF::new(4.0, GROUND_Y, SIZE.0 - 4.0, SIZE.1 - 2.0), 10.0) {
            fill(pm, &ground, rgba(120, 84, 58, 240), ts);
        }
        for hole in 0..HOLES {
            if let Some(mouth) = ellipse(hole_x(hole), GROUND_Y + 1.0, 36.0, 9.0) {
                fill(pm, &mouth, rgba(48, 32, 26, 255), ts);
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

fn draw_face(pm: &mut PixmapMut<'_>, scale: f32, c: PointF, size: f32, angry: bool) {
    let ts = scaled(scale);
    let eye = rgba(40, 56, 84, 255);
    for dx in [-0.34, 0.34] {
        if let Some(e) = circle(c.x + dx * size, c.y - 0.1 * size, size * 0.09) {
            fill(pm, &e, eye, ts);
        }
    }
    let mut smile = PathBuilder::new();
    smile.move_to(c.x - 0.2 * size, c.y + 0.22 * size);
    let bend = if angry { -0.12 } else { 0.14 };
    smile.quad_to(c.x, c.y + (0.22 + bend) * size, c.x + 0.2 * size, c.y + 0.22 * size);
    if let Some(path) = smile.finish() {
        crate::render::stroke(pm, &path, eye, 1.6, ts);
    }
}

/// The Trà Sữa cup: straw, lid, tea body with pearls, a face.
fn draw_tea_cup(pm: &mut PixmapMut<'_>, scale: f32, c: PointF, bonked: bool) {
    let ts = scaled(scale);
    if let Some(straw) = rounded_rect(&RectF::new(c.x + 4.0, c.y - 40.0, c.x + 9.0, c.y - 14.0), 2.0) {
        fill(pm, &straw, palette::pink(), ts);
    }
    let mut body = PathBuilder::new();
    body.move_to(c.x - 22.0, c.y - 16.0);
    body.line_to(c.x + 22.0, c.y - 16.0);
    body.line_to(c.x + 16.0, c.y + 30.0);
    body.line_to(c.x - 16.0, c.y + 30.0);
    body.close();
    if let Some(path) = body.finish() {
        fill(pm, &path, palette::tea(), ts);
    }
    if let Some(lid) = rounded_rect(&RectF::new(c.x - 24.0, c.y - 22.0, c.x + 24.0, c.y - 14.0), 4.0) {
        fill(pm, &lid, palette::cream(), ts);
    }
    for dx in [-9.0, 0.0, 9.0] {
        if let Some(pearl) = circle(c.x + dx, c.y + 25.0, 3.2) {
            fill(pm, &pearl, rgba(52, 34, 26, 255), ts);
        }
    }
    draw_face(pm, scale, PointF::new(c.x, c.y + 4.0), 30.0, !bonked);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minigame::harness::{self, Moves};

    /// Hits every Trà Sữa once it is out of the hole and leaves the blue decoys alone.
    fn whack_tea(game: &WhackTraSua, _t: f32) -> Moves {
        let t = game.core.t;
        let target = game.pop.filter(|p| !p.decoy && p.hit_at_s.is_none() && p.rise(t) > 0.6).map(|p| p.center(t));
        Moves { cursor: None, clicks: target.into_iter().collect() }
    }

    #[test]
    fn hitting_every_tea_cup_scores_the_same_at_30_and_100_fps_and_at_150_percent() {
        let make = || WhackTraSua::new(&harness::setup(8));
        let out = harness::same_at_both_rates(make, 1.0, 40.0, whack_tea);
        assert_eq!(out.status, GameStatus::Over(GameResult::Finished));
        assert!((out.seconds - DURATION_S).abs() < 0.1);
        assert!(out.score >= 15, "{out:?}");
        assert_eq!(out.count(GameCue::Miss), 0);
        assert_eq!(harness::same_at_both_rates(make, 1.5, 40.0, whack_tea).score, out.score);
    }

    #[test]
    fn a_decoy_costs_two_points_and_a_hole_that_is_still_low_cannot_be_hit() {
        let mut game = WhackTraSua::new(&harness::setup(8));
        game.core.score = 1;
        game.pop = Some(Pop { hole: 2, decoy: true, start_s: 0.0, life_s: 1.0, hit_at_s: None });
        game.core.t = 0.02;
        let low = game.pop.map(|p| p.center(0.02)).unwrap_or_default();
        assert!(game.update(&harness::input(0.0, 0, low, &[low])).is_empty(), "still sinking out of the hole");
        game.core.t = 0.5;
        let up = game.pop.map(|p| p.center(0.5)).unwrap_or_default();
        let cues = game.update(&harness::input(0.0, 0, up, &[up]));
        assert_eq!((game.score(), cues), (0, vec![GameCue::Miss]));
        assert!(game.update(&harness::input(0.0, 0, up, &[up])).is_empty(), "a bonked sprite is hit once");
    }

    #[test]
    #[ignore = "writes review sheets when GIOT_SHEET_DIR is set"]
    fn sheet() {
        let states: Vec<WhackTraSua> = [3.0, 12.0, 29.5]
            .into_iter()
            .map(|until| {
                let mut game = WhackTraSua::new(&harness::setup(8));
                harness::run(&mut game, 60, 1.0, until, whack_tea);
                game
            })
            .collect();
        let refs: Vec<&dyn Minigame> = states.iter().map(|g| g as &dyn Minigame).collect();
        harness::sheet("minigame_whack_tra_sua", &refs, 1.0);
    }
}
