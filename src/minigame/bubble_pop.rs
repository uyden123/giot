//! Bắn bong bóng: Bubbles rise from the bottom; a left click on one pops it (+1), a click on a brown Trà Sữa bubble costs 2 (score never below 0) and Giọt winces. Spawn rate and rise speed grow with time. Timed; score = points.
//! Duration `DURATION_S`; the area, drawing and rules live here only (no other module reads this game's state).

use super::{draw_ring, lerp, palette, scaled, Commentary, Core, GameCue, GameId, GameInput, GameResult, GameSetup, GameStatus, Minigame, Placement, PlayArea, HUD_H, STEP_S};
use crate::geom::PointF;
use crate::render::text::Fonts;
use crate::render::{circle, fill, rgba, stroke};
use tiny_skia::PixmapMut;

pub const DURATION_S: f32 = 40.0;

const SIZE: (f32, f32) = (460.0, 420.0);
const TEA_CHANCE: f32 = 0.2;
const TEA_PENALTY: u32 = 2;
/// A click this far outside a bubble's edge still pops it.
const FORGIVENESS: f32 = 4.0;
const SWAY_PX: f32 = 12.0;
const POP_FX_S: f32 = 0.3;
/// Pops in a row (no Trà Sữa) that Giọt cheers.
const COMBO: u32 = 5;

struct Bubble {
    home_x: f32,
    pos: PointF,
    r: f32,
    speed: f32,
    phase: f32,
    tea: bool,
}

struct PopFx {
    pos: PointF,
    r: f32,
    age: f32,
    tea: bool,
}

pub struct BubblePop {
    core: Core,
    bubbles: Vec<Bubble>,
    fx: Vec<PopFx>,
    next_spawn_s: f32,
    streak: u32,
}

impl BubblePop {
    pub fn new(setup: &GameSetup) -> BubblePop {
        BubblePop { core: Core::new(setup.seed), bubbles: Vec::new(), fx: Vec::new(), next_spawn_s: 0.3, streak: 0 }
    }

    fn progress(&self) -> f32 {
        (self.core.t / DURATION_S).clamp(0.0, 1.0)
    }

    fn spawn(&mut self) {
        let progress = self.progress();
        let r = 22.0 + 12.0 * self.core.rng.f32();
        let home_x = r + SWAY_PX + self.core.rng.f32() * (SIZE.0 - 2.0 * (r + SWAY_PX));
        let speed = lerp(70.0, 160.0, progress) * (0.8 + 0.4 * self.core.rng.f32());
        let phase = self.core.rng.f32() * std::f32::consts::TAU;
        let tea = self.core.rng.f32() < TEA_CHANCE;
        self.bubbles.push(Bubble { home_x, pos: PointF::new(home_x, SIZE.1 + r), r, speed, phase, tea });
        self.next_spawn_s = self.core.t + lerp(0.7, 0.3, progress) * (0.8 + 0.4 * self.core.rng.f32());
    }

    fn click(&mut self, at: PointF) {
        let nearest = self
            .bubbles
            .iter()
            .enumerate()
            .filter(|(_, b)| b.pos.dist(at) <= b.r + FORGIVENESS)
            .min_by(|(_, a), (_, b)| a.pos.dist(at).total_cmp(&b.pos.dist(at)))
            .map(|(i, _)| i);
        let Some(i) = nearest else { return };
        let bubble = self.bubbles.remove(i);
        self.fx.push(PopFx { pos: bubble.pos, r: bubble.r, age: 0.0, tea: bubble.tea });
        if bubble.tea {
            self.core.sub(TEA_PENALTY);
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
        if self.core.t >= self.next_spawn_s {
            self.spawn();
        }
        let t = self.core.t;
        for bubble in &mut self.bubbles {
            bubble.pos.y -= bubble.speed * STEP_S;
            bubble.pos.x = bubble.home_x + SWAY_PX * (t * 1.5 + bubble.phase).sin();
        }
        self.bubbles.retain(|b| b.pos.y + b.r > HUD_H);
        for fx in &mut self.fx {
            fx.age += STEP_S;
        }
        self.fx.retain(|fx| fx.age < POP_FX_S);
        if self.core.t >= DURATION_S {
            self.core.finish(GameResult::Finished);
        }
    }
}

impl Minigame for BubblePop {
    fn id(&self) -> GameId {
        GameId::BubblePop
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
        for bubble in &self.bubbles {
            let (c, r) = (bubble.pos, bubble.r);
            let Some(body) = circle(c.x, c.y, r) else { continue };
            if bubble.tea {
                fill(pm, &body, rgba(150, 98, 62, 235), ts);
                stroke(pm, &body, palette::cream(), 2.5, ts);
                for (dx, dy) in [(-0.35, 0.3), (0.0, 0.5), (0.35, 0.25), (-0.1, 0.05)] {
                    if let Some(pearl) = circle(c.x + dx * r, c.y + dy * r, r * 0.13) {
                        fill(pm, &pearl, rgba(60, 38, 28, 255), ts);
                    }
                }
            } else {
                fill(pm, &body, rgba(140, 205, 250, 110), ts);
                stroke(pm, &body, rgba(88, 178, 240, 230), 2.0, ts);
            }
            if let Some(shine) = circle(c.x - r * 0.4, c.y - r * 0.4, r * 0.16) {
                fill(pm, &shine, palette::highlight(), ts);
            }
        }
        for fx in &self.fx {
            let k = fx.age / POP_FX_S;
            let color = if fx.tea { rgba(150, 98, 62, 200) } else { rgba(88, 178, 240, 200) };
            let faded = tiny_skia::Color::from_rgba(color.red(), color.green(), color.blue(), color.alpha() * (1.0 - k)).unwrap_or(color);
            draw_ring(pm, scale, fx.pos, fx.r * (1.0 + 0.6 * k), 3.0 * (1.0 - k) + 0.5, faded);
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

    const POP_LINE: f32 = SIZE.1 - 30.0;

    /// Pops every plain bubble as soon as it is on screen and leaves the brown ones.
    fn pop_plain(game: &BubblePop, _t: f32) -> Moves {
        Moves { cursor: None, clicks: game.bubbles.iter().filter(|b| !b.tea && b.pos.y <= POP_LINE).map(|b| b.pos).collect() }
    }

    #[test]
    fn popping_every_plain_bubble_scores_the_same_at_30_and_100_fps_and_at_150_percent() {
        let make = || BubblePop::new(&harness::setup(21));
        let out = harness::same_at_both_rates(make, 1.0, 60.0, pop_plain);
        assert_eq!(out.status, GameStatus::Over(GameResult::Finished));
        assert!((out.seconds - DURATION_S).abs() < 0.1);
        assert!(out.score > 30, "{out:?}");
        assert!(out.count(GameCue::Cheer) >= 5 && out.count(GameCue::Miss) == 0);
        assert_eq!(harness::same_at_both_rates(make, 1.5, 60.0, pop_plain).score, out.score);
    }

    #[test]
    fn a_brown_bubble_costs_two_points_but_never_goes_below_zero() {
        let mut game = BubblePop::new(&harness::setup(21));
        let mut frames = 0;
        let cues = loop {
            game.update(&harness::input(1.0 / 60.0, 0, PointF::default(), &[]));
            frames += 1;
            assert!(frames < 6_000, "no brown bubble appeared");
            if let Some(tea) = game.bubbles.iter().find(|b| b.tea && b.pos.y < POP_LINE).map(|b| b.pos) {
                break game.update(&harness::input(0.0, 0, tea, &[tea]));
            }
        };
        assert_eq!(game.score(), 0);
        assert_eq!(cues, vec![GameCue::Miss]);
        game.core.score = 5;
        game.bubbles.push(Bubble { home_x: 200.0, pos: PointF::new(200.0, 200.0), r: 25.0, speed: 0.0, phase: 0.0, tea: true });
        game.update(&harness::input(0.0, 0, PointF::default(), &[PointF::new(205.0, 200.0)]));
        assert_eq!(game.score(), 3);
    }

    #[test]
    #[ignore = "writes review sheets when GIOT_SHEET_DIR is set"]
    fn sheet() {
        let states: Vec<BubblePop> = [4.0, 20.0, 39.0]
            .into_iter()
            .map(|until| {
                let mut game = BubblePop::new(&harness::setup(21));
                harness::run(&mut game, 60, 1.0, until, pop_plain);
                game
            })
            .collect();
        let refs: Vec<&dyn Minigame> = states.iter().map(|g| g as &dyn Minigame).collect();
        harness::sheet("minigame_bubble_pop", &refs, 1.0);
    }
}
