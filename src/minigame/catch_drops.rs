//! Hứng nước: Drops fall from the top of the area while a cup slides along the bottom following the cursor's x; a caught drop scores 1, a golden drop 3, a missed drop nothing. Timed (`DURATION_S`); score = points. Cursor only, no clicks. Giọt cheers on combos of 5 caught in a row.
//! Duration `DURATION_S`; the area, drawing and rules live here only (no other module reads this game's state).

use super::{draw_drop, palette, scaled, Commentary, Core, GameCue, GameId, GameInput, GameResult, GameSetup, GameStatus, Minigame, Placement, PlayArea, HUD_H, STEP_S};
use crate::geom::{PointF, RectF};
use crate::render::text::Fonts;
use crate::render::{fill, rounded_rect, stroke};
use tiny_skia::{PathBuilder, PixmapMut};

pub const DURATION_S: f32 = 45.0;

const SIZE: (f32, f32) = (420.0, 440.0);
const CUP_W: f32 = 76.0;
const CUP_H: f32 = 46.0;
const CUP_MARGIN: f32 = 12.0;
const CUP_SPEED: f32 = 1_400.0;
const DROP_R: f32 = 11.0;
const GOLDEN_CHANCE: f32 = 0.12;
const GOLDEN_POINTS: u32 = 3;
/// Drops caught in a row that Giọt cheers.
const COMBO: u32 = 5;
/// Drops missed in a row that Giọt winces at.
const MISS_RUN: u32 = 3;

struct Drop {
    pos: PointF,
    speed: f32,
    golden: bool,
}

pub struct CatchDrops {
    core: Core,
    cup_x: f32,
    target_x: f32,
    drops: Vec<Drop>,
    next_spawn_s: f32,
    streak: u32,
    missed_run: u32,
    caught: u32,
}

impl CatchDrops {
    pub fn new(setup: &GameSetup) -> CatchDrops {
        CatchDrops { core: Core::new(setup.seed), cup_x: SIZE.0 * 0.5, target_x: SIZE.0 * 0.5, drops: Vec::new(), next_spawn_s: 0.6, streak: 0, missed_run: 0, caught: 0 }
    }

    fn progress(&self) -> f32 {
        (self.core.t / DURATION_S).clamp(0.0, 1.0)
    }

    fn mouth_y() -> f32 {
        SIZE.1 - CUP_MARGIN - CUP_H
    }

    fn spawn(&mut self) {
        let progress = self.progress();
        let golden = self.core.rng.f32() < GOLDEN_CHANCE;
        let x = DROP_R + self.core.rng.f32() * (SIZE.0 - 2.0 * DROP_R);
        let base = 160.0 + 140.0 * progress + 30.0 * self.core.rng.f32();
        self.drops.push(Drop { pos: PointF::new(x, HUD_H), speed: if golden { base * 1.15 } else { base }, golden });
        let interval = super::lerp(0.9, 0.45, progress);
        self.next_spawn_s = self.core.t + interval * (0.8 + 0.4 * self.core.rng.f32());
    }

    fn step(&mut self) {
        self.core.t += STEP_S;
        let reach = CUP_SPEED * STEP_S;
        self.cup_x += (self.target_x - self.cup_x).clamp(-reach, reach);
        if self.core.t >= self.next_spawn_s {
            self.spawn();
        }
        let mouth = Self::mouth_y();
        let mut kept = Vec::with_capacity(self.drops.len());
        for mut drop in std::mem::take(&mut self.drops) {
            drop.pos.y += drop.speed * STEP_S;
            let in_mouth = drop.pos.y + DROP_R >= mouth && drop.pos.y <= mouth + CUP_H * 0.6 && (drop.pos.x - self.cup_x).abs() <= CUP_W * 0.5 - 2.0;
            if in_mouth {
                self.catch(drop.golden);
            } else if drop.pos.y > SIZE.1 + DROP_R {
                self.lose();
            } else {
                kept.push(drop);
            }
        }
        self.drops = kept;
        if self.core.t >= DURATION_S {
            self.core.finish(GameResult::Finished);
        }
    }

    fn catch(&mut self, golden: bool) {
        self.core.add(if golden { GOLDEN_POINTS } else { 1 });
        self.caught += 1;
        self.streak += 1;
        self.missed_run = 0;
        if self.streak.is_multiple_of(COMBO) {
            self.core.cheer();
        }
    }

    fn lose(&mut self) {
        self.streak = 0;
        self.missed_run += 1;
        if self.missed_run == MISS_RUN {
            self.core.miss();
        }
    }
}

impl Minigame for CatchDrops {
    fn id(&self) -> GameId {
        GameId::CatchDrops
    }

    fn area(&self) -> PlayArea {
        PlayArea { size: SIZE, placement: Placement::Interior }
    }

    fn update(&mut self, input: &GameInput) -> Vec<GameCue> {
        if !self.core.playing() {
            return Vec::new();
        }
        self.target_x = input.cursor_logical().x.clamp(CUP_W * 0.5, SIZE.0 - CUP_W * 0.5);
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
        for drop in &self.drops {
            let color = if drop.golden { palette::gold() } else { palette::water() };
            draw_drop(pm, scale, drop.pos, DROP_R, color);
        }
        let (left, top) = (self.cup_x - CUP_W * 0.5, Self::mouth_y());
        let level = (self.caught % 10) as f32 / 10.0 * 0.75;
        let inset = 8.0;
        if level > 0.0 {
            let water_top = top + CUP_H * (1.0 - level);
            let shrink = inset * (water_top - top) / CUP_H;
            let mut water = PathBuilder::new();
            water.move_to(left + shrink + 2.0, water_top);
            water.line_to(left + CUP_W - shrink - 2.0, water_top);
            water.line_to(left + CUP_W - inset - 2.0, top + CUP_H - 3.0);
            water.line_to(left + inset + 2.0, top + CUP_H - 3.0);
            water.close();
            if let Some(path) = water.finish() {
                fill(pm, &path, palette::water(), ts);
            }
        }
        let mut glass = PathBuilder::new();
        glass.move_to(left, top);
        glass.line_to(left + CUP_W, top);
        glass.line_to(left + CUP_W - inset, top + CUP_H);
        glass.line_to(left + inset, top + CUP_H);
        glass.close();
        if let Some(path) = glass.finish() {
            fill(pm, &path, crate::render::rgba(255, 255, 255, 60), ts);
            stroke(pm, &path, palette::water_deep(), 3.0, ts);
        }
        if let Some(rim) = rounded_rect(&RectF::new(left - 3.0, top - 3.0, left + CUP_W + 3.0, top + 3.0), 3.0) {
            fill(pm, &rim, palette::water_deep(), ts);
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

    /// Keeps the cup under the lowest drop.
    fn follow_lowest(game: &CatchDrops, _t: f32) -> Moves {
        let lowest = game.drops.iter().max_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
        Moves { cursor: Some(PointF::new(lowest.map_or(SIZE.0 * 0.5, |d| d.pos.x), 300.0)), clicks: Vec::new() }
    }

    #[test]
    fn a_cup_that_follows_the_drops_scores_the_same_at_30_and_100_fps_and_at_150_percent() {
        let make = || CatchDrops::new(&harness::setup(11));
        let out = harness::same_at_both_rates(make, 1.0, 60.0, follow_lowest);
        assert_eq!(out.status, GameStatus::Over(GameResult::Finished));
        assert!((out.seconds - DURATION_S).abs() < 0.1);
        assert!(out.score > 40, "{out:?}");
        assert!(out.count(GameCue::Cheer) >= 5 && out.count(GameCue::Win) == 1);
        let large = harness::same_at_both_rates(make, 1.5, 60.0, follow_lowest);
        assert_eq!(large.score, out.score);
    }

    #[test]
    fn an_idle_cup_scores_little_and_the_same_seed_repeats() {
        let idle = |_: &CatchDrops, _: f32| Moves::default();
        let a = harness::run(&mut CatchDrops::new(&harness::setup(5)), 60, 1.0, 60.0, idle);
        let b = harness::run(&mut CatchDrops::new(&harness::setup(5)), 60, 1.0, 60.0, idle);
        assert_eq!((a.score, a.status), (b.score, b.status));
        assert!(a.score < 35, "{a:?}");
        assert!(a.count(GameCue::Miss) >= 1);
    }

    #[test]
    #[ignore = "writes review sheets when GIOT_SHEET_DIR is set"]
    fn sheet() {
        let states: Vec<CatchDrops> = [4.0, 20.0, 44.0]
            .into_iter()
            .map(|until| {
                let mut game = CatchDrops::new(&harness::setup(11));
                harness::run(&mut game, 60, 1.0, until, follow_lowest);
                game
            })
            .collect();
        let refs: Vec<&dyn Minigame> = states.iter().map(|g| g as &dyn Minigame).collect();
        harness::sheet("minigame_catch_drops", &refs, 1.0);
    }
}
