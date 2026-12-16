//! Trí nhớ giọt nước: Simon says with four colored drops: the game lights a growing sequence (one more each round), the player clicks it back. Score = rounds completed; one wrong click ends it. Untimed except `DURATION_S` as a ceiling; sequence length starts at 2.
//! Duration `DURATION_S`; the area, drawing and rules live here only (no other module reads this game's state).

use super::{Ink, draw_drop, draw_ring, draw_text, palette, scaled, Commentary, Core, GameCue, GameId, GameInput, GameResult, GameSetup, GameStatus, Minigame, Placement, PlayArea, STEP_S};
use crate::geom::PointF;
use crate::render::text::{Face, Fonts};
use crate::render::{circle, fill, rgba};
use tiny_skia::{Color, PixmapMut};

pub const DURATION_S: f32 = 60.0;

const SIZE: (f32, f32) = (380.0, 390.0);
const DROPS: usize = 4;
const START_LEN: usize = 2;
const DROP_R: f32 = 34.0;
const HIT_RADIUS: f32 = 62.0;
const LEAD_S: f32 = 0.8;
const GAP_S: f32 = 0.2;
const FLASH_S: f32 = 0.25;
const REWARD_S: f32 = 0.8;

fn center(drop: usize) -> PointF {
    let (col, row) = ((drop % 2) as f32, (drop / 2) as f32);
    PointF::new(SIZE.0 * (0.3 + 0.4 * col), 130.0 + 140.0 * row)
}

fn color(drop: usize) -> Color {
    [palette::pink(), palette::water(), palette::good(), palette::gold()][drop % DROPS]
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Waiting for the next round's sequence to start.
    Lead { until_s: f32 },
    /// Lighting `seq[index]`: lit until `until_s`, then dark for `GAP_S`.
    Show { index: usize, lit: bool, until_s: f32 },
    /// The player has repeated `done` of the sequence.
    Input { done: usize },
}

pub struct MemoryDrops {
    core: Core,
    seq: Vec<usize>,
    phase: Phase,
    flash: Option<(usize, f32)>,
}

impl MemoryDrops {
    pub fn new(setup: &GameSetup) -> MemoryDrops {
        let mut core = Core::new(setup.seed);
        let seq = (0..START_LEN).map(|_| core.rng.usize(0..DROPS)).collect();
        MemoryDrops { core, seq, phase: Phase::Lead { until_s: LEAD_S }, flash: None }
    }

    /// Seconds one drop stays lit: shorter as rounds pass.
    fn lit_s(&self) -> f32 {
        (0.5 - 0.02 * self.core.score as f32).max(0.3)
    }

    fn click(&mut self, at: PointF) {
        let Phase::Input { done } = self.phase else { return };
        let Some(drop) = (0..DROPS).find(|d| center(*d).dist(at) <= HIT_RADIUS) else { return };
        self.flash = Some((drop, self.core.t + FLASH_S));
        if self.seq[done] != drop {
            self.core.miss();
            self.core.finish(GameResult::Finished);
        } else if done + 1 == self.seq.len() {
            self.core.add(1);
            self.core.cheer();
            let next = self.core.rng.usize(0..DROPS);
            self.seq.push(next);
            self.phase = Phase::Lead { until_s: self.core.t + REWARD_S };
        } else {
            self.phase = Phase::Input { done: done + 1 };
        }
    }

    fn step(&mut self) {
        self.core.t += STEP_S;
        let t = self.core.t;
        self.phase = match self.phase {
            Phase::Lead { until_s } if t >= until_s => Phase::Show { index: 0, lit: true, until_s: t + self.lit_s() },
            Phase::Show { index, lit: true, until_s } if t >= until_s => Phase::Show { index, lit: false, until_s: t + GAP_S },
            Phase::Show { index, lit: false, until_s } if t >= until_s && index + 1 == self.seq.len() => Phase::Input { done: 0 },
            Phase::Show { index, lit: false, until_s } if t >= until_s => Phase::Show { index: index + 1, lit: true, until_s: t + self.lit_s() },
            other => other,
        };
        if t >= DURATION_S && self.core.playing() {
            self.core.finish(GameResult::Finished);
        }
    }

    fn lit_drop(&self) -> Option<usize> {
        match self.phase {
            Phase::Show { index, lit: true, .. } => Some(self.seq[index]),
            _ => self.flash.filter(|(_, until)| self.core.t < *until).map(|(drop, _)| drop),
        }
    }
}

impl Minigame for MemoryDrops {
    fn id(&self) -> GameId {
        GameId::MemoryDrops
    }

    fn area(&self) -> PlayArea {
        PlayArea { size: SIZE, placement: Placement::Interior }
    }

    fn update(&mut self, input: &GameInput) -> Vec<GameCue> {
        if !self.core.playing() {
            return Vec::new();
        }
        for click in input.left_clicks() {
            if self.core.playing() {
                self.click(click);
            }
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

    fn draw(&self, pm: &mut PixmapMut<'_>, scale: f32, fonts: &mut Fonts) {
        let ts = scaled(scale);
        let lit = self.lit_drop();
        for drop in 0..DROPS {
            let c = center(drop);
            let base = color(drop);
            if lit == Some(drop) {
                draw_ring(pm, scale, c, DROP_R * 1.5, 4.0, base);
                draw_drop(pm, scale, c, DROP_R * 1.15, base);
            } else {
                let dim = Color::from_rgba(base.red(), base.green(), base.blue(), 0.45).unwrap_or(base);
                draw_drop(pm, scale, c, DROP_R, dim);
            }
        }
        let hint = match self.phase {
            Phase::Input { .. } => "Đến lượt bạn",
            _ => "Nhìn kỹ nhé",
        };
        draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: 15.0, color: palette::ink() }, hint, PointF::new(SIZE.0 * 0.5, 54.0));
        let done = match self.phase {
            Phase::Input { done } => done,
            _ => 0,
        };
        let spacing = 16.0f32.min((SIZE.0 - 40.0) / self.seq.len() as f32);
        let left = SIZE.0 * 0.5 - spacing * (self.seq.len() as f32 - 1.0) * 0.5;
        for i in 0..self.seq.len() {
            if let Some(dot) = circle(left + spacing * i as f32, SIZE.1 - 18.0, 4.5) {
                fill(pm, &dot, if i < done { palette::water_deep() } else { rgba(40, 56, 84, 70) }, ts);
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

    /// Repeats the sequence correctly for `rounds` rounds, then clicks a wrong drop.
    fn play(rounds: u32) -> impl Fn(&MemoryDrops, f32) -> Moves {
        move |game, _| {
            let Phase::Input { done } = game.phase else { return Moves::default() };
            let right = game.seq[done];
            let drop = if game.core.score < rounds { right } else { (right + 1) % DROPS };
            Moves { cursor: None, clicks: vec![center(drop)] }
        }
    }

    #[test]
    fn four_right_rounds_then_a_wrong_click_end_the_same_way_at_30_and_100_fps_and_at_150_percent() {
        let make = || MemoryDrops::new(&harness::setup(4));
        let out = harness::same_at_both_rates(make, 1.0, 90.0, play(4));
        assert_eq!((out.score, out.status), (4, GameStatus::Over(GameResult::Finished)));
        assert_eq!((out.count(GameCue::Cheer), out.count(GameCue::Miss)), (4, 1));
        assert_eq!(harness::same_at_both_rates(make, 1.5, 90.0, play(4)).score, 4);
    }

    #[test]
    fn the_sequence_grows_by_one_and_clicks_while_it_is_shown_are_ignored() {
        let mut game = MemoryDrops::new(&harness::setup(4));
        assert_eq!(game.seq.len(), START_LEN);
        game.update(&harness::input(0.0, 0, PointF::default(), &[center(0)]));
        assert_eq!((game.score(), game.status()), (0, GameStatus::Playing), "nothing to repeat yet");
        harness::run(&mut game, 60, 1.0, 20.0, play(1));
        assert_eq!(game.seq.len(), START_LEN + 1);
        assert_eq!(game.score(), 1);
    }

    #[test]
    fn waiting_forever_ends_at_the_ceiling_with_what_was_won() {
        let out = harness::run(&mut MemoryDrops::new(&harness::setup(4)), 60, 1.0, 90.0, |_, _| Moves::default());
        assert_eq!((out.score, out.status), (0, GameStatus::Over(GameResult::Finished)));
        assert!((out.seconds - DURATION_S).abs() < 0.1);
    }

    #[test]
    #[ignore = "writes review sheets when GIOT_SHEET_DIR is set"]
    fn sheet() {
        let states: Vec<MemoryDrops> = [1.5, 5.0, 8.0]
            .into_iter()
            .map(|until| {
                let mut game = MemoryDrops::new(&harness::setup(4));
                harness::run(&mut game, 60, 1.0, until, play(3));
                game
            })
            .collect();
        let refs: Vec<&dyn Minigame> = states.iter().map(|g| g as &dyn Minigame).collect();
        harness::sheet("minigame_memory_drops", &refs, 1.0);
    }
}
