//! Đoán ly: Three cups, one hides a drop; the cups swap in an animated shuffle that speeds up each of five rounds; a left click on the cup that hides the drop scores 1. Score = correct guesses (0..=5); the shuffle is a pure schedule of the seed.
//! Duration `DURATION_S`; the area, drawing and rules live here only (no other module reads this game's state).

use super::{Ink, draw_drop, draw_text, lerp, palette, scaled, Commentary, Core, GameCue, GameId, GameInput, GameResult, GameSetup, GameStatus, Minigame, Placement, PlayArea, STEP_S};
use crate::geom::{PointF, RectF};
use crate::render::text::{Face, Fonts};
use crate::render::{ellipse, fill, rgba, stroke};
use tiny_skia::{PathBuilder, PixmapMut};

pub const DURATION_S: f32 = 45.0;

const SIZE: (f32, f32) = (420.0, 320.0);
const CUPS: usize = 3;
const ROUNDS: usize = 5;
const CUP_W: f32 = 74.0;
const CUP_H: f32 = 84.0;
const BASE_Y: f32 = 230.0;
const LIFT_PX: f32 = 46.0;
const REVEAL_S: f32 = 1.0;
const COVER_S: f32 = 0.5;
const RESULT_S: f32 = 1.0;
const SWAP_ARC_PX: f32 = 28.0;

fn slot_x(slot: usize) -> f32 {
    SIZE.0 * (0.2 + 0.3 * slot as f32)
}

/// How many swaps round `round` shuffles.
fn swap_count(round: usize) -> usize {
    3 + round
}

/// Seconds one swap takes in round `round`: it speeds up each round.
fn swap_s(round: usize) -> f32 {
    (0.55 - 0.07 * round as f32).max(0.22)
}

/// The cup (0..3) that starts over the drop and the swapped slot pairs of round `round`: a pure function of the seed.
fn plan(seed: u64, round: usize) -> (usize, Vec<(usize, usize)>) {
    let mut rng = fastrand::Rng::with_seed(seed ^ (round as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let ball = rng.usize(0..CUPS);
    let swaps = (0..swap_count(round))
        .map(|_| {
            let a = rng.usize(0..CUPS);
            (a, (a + 1 + rng.usize(0..CUPS - 1)) % CUPS)
        })
        .collect();
    (ball, swaps)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Reveal { until_s: f32 },
    Cover { until_s: f32 },
    Shuffle { swap: usize, start_s: f32 },
    Guess,
    Result { chosen: usize, right: bool, until_s: f32 },
}

pub struct CupShuffle {
    core: Core,
    seed: u64,
    round: usize,
    /// Which cup (identity) stands in each slot.
    cup_in_slot: [usize; CUPS],
    ball_cup: usize,
    swaps: Vec<(usize, usize)>,
    phase: Phase,
}

impl CupShuffle {
    pub fn new(setup: &GameSetup) -> CupShuffle {
        let (ball_cup, swaps) = plan(setup.seed, 0);
        CupShuffle { core: Core::new(setup.seed), seed: setup.seed, round: 0, cup_in_slot: [0, 1, 2], ball_cup, swaps, phase: Phase::Reveal { until_s: REVEAL_S } }
    }

    fn next_round(&mut self) {
        self.round += 1;
        let (ball_cup, swaps) = plan(self.seed, self.round);
        self.cup_in_slot = [0, 1, 2];
        self.ball_cup = ball_cup;
        self.swaps = swaps;
        self.phase = Phase::Reveal { until_s: self.core.t + REVEAL_S };
    }

    fn click(&mut self, at: PointF) {
        if self.phase != Phase::Guess {
            return;
        }
        let hit = (0..CUPS).find(|slot| RectF::new(slot_x(*slot) - CUP_W * 0.5, BASE_Y - CUP_H, slot_x(*slot) + CUP_W * 0.5, BASE_Y).contains(at));
        let Some(slot) = hit else { return };
        let chosen = self.cup_in_slot[slot];
        let right = chosen == self.ball_cup;
        if right {
            self.core.add(1);
            self.core.cheer();
        } else {
            self.core.miss();
        }
        self.phase = Phase::Result { chosen, right, until_s: self.core.t + RESULT_S };
    }

    fn step(&mut self) {
        self.core.t += STEP_S;
        let t = self.core.t;
        match self.phase {
            Phase::Reveal { until_s } if t >= until_s => self.phase = Phase::Cover { until_s: t + COVER_S },
            Phase::Cover { until_s } if t >= until_s => self.phase = Phase::Shuffle { swap: 0, start_s: t },
            Phase::Shuffle { swap, start_s } if t >= start_s + swap_s(self.round) => {
                let (a, b) = self.swaps[swap];
                self.cup_in_slot.swap(a, b);
                self.phase = if swap + 1 == self.swaps.len() { Phase::Guess } else { Phase::Shuffle { swap: swap + 1, start_s: t } };
            }
            Phase::Result { until_s, .. } if t >= until_s => {
                if self.round + 1 == ROUNDS {
                    self.core.finish(GameResult::Finished);
                } else {
                    self.next_round();
                }
            }
            _ => {}
        }
        if t >= DURATION_S && self.core.playing() {
            self.core.finish(GameResult::Finished);
        }
    }

    /// Where `cup` stands now and how far it is lifted (0..1).
    fn cup_state(&self, cup: usize) -> (PointF, f32) {
        let slot = self.cup_in_slot.iter().position(|c| *c == cup).unwrap_or(0);
        let mut x = slot_x(slot);
        let mut y = BASE_Y;
        if let Phase::Shuffle { swap, start_s } = self.phase {
            let (a, b) = self.swaps[swap];
            let k = ((self.core.t - start_s) / swap_s(self.round)).clamp(0.0, 1.0);
            let arc = SWAP_ARC_PX * (k * std::f32::consts::PI).sin();
            if slot == a || slot == b {
                let (from, to, side) = if slot == a { (a, b, 1.0) } else { (b, a, -1.0) };
                x = lerp(slot_x(from), slot_x(to), k);
                y -= side * arc;
            }
        }
        let t = self.core.t;
        let lift = match self.phase {
            Phase::Reveal { .. } => 1.0,
            Phase::Cover { until_s } => ((until_s - t) / COVER_S).clamp(0.0, 1.0),
            Phase::Result { chosen, .. } if cup == chosen || cup == self.ball_cup => 1.0,
            _ => 0.0,
        };
        (PointF::new(x, y), lift)
    }
}

impl Minigame for CupShuffle {
    fn id(&self) -> GameId {
        GameId::CupShuffle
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

    fn draw(&self, pm: &mut PixmapMut<'_>, scale: f32, fonts: &mut Fonts) {
        let ts = scaled(scale);
        let hint = match self.phase {
            Phase::Reveal { .. } | Phase::Cover { .. } => "Nhớ chỗ của Giọt nhé".to_string(),
            Phase::Shuffle { .. } => "Theo dõi nào".to_string(),
            Phase::Guess => "Giọt ở dưới ly nào?".to_string(),
            Phase::Result { right: true, .. } => "Đúng rồi!".to_string(),
            Phase::Result { right: false, .. } => "Chưa đúng, thử lại ván sau".to_string(),
        };
        draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: 15.0, color: palette::ink() }, &hint, PointF::new(SIZE.0 * 0.5, 54.0));
        draw_text(pm, fonts, scale, Ink { face: Face::Ui, px: 13.0, color: palette::ink() }, &format!("Vòng {}/{}", self.round + 1, ROUNDS), PointF::new(SIZE.0 * 0.5, SIZE.1 - 18.0));
        if let Some(floor) = ellipse(SIZE.0 * 0.5, BASE_Y + 6.0, SIZE.0 * 0.45, 9.0) {
            fill(pm, &floor, palette::shade(), ts);
        }
        let showing_ball = matches!(self.phase, Phase::Reveal { .. } | Phase::Cover { .. } | Phase::Result { .. });
        if showing_ball {
            let (at, _) = self.cup_state(self.ball_cup);
            draw_drop(pm, scale, PointF::new(at.x, BASE_Y - 12.0), 13.0, palette::water());
        }
        for cup in 0..CUPS {
            let (at, lift) = self.cup_state(cup);
            let base = at.y - lift * LIFT_PX;
            let mut body = PathBuilder::new();
            body.move_to(at.x - CUP_W * 0.5, base);
            body.line_to(at.x - CUP_W * 0.36, base - CUP_H);
            body.line_to(at.x + CUP_W * 0.36, base - CUP_H);
            body.line_to(at.x + CUP_W * 0.5, base);
            body.close();
            if let Some(path) = body.finish() {
                fill(pm, &path, palette::tea(), ts);
                stroke(pm, &path, palette::cream(), 3.0, ts);
            }
            if let Some(band) = ellipse(at.x, base - CUP_H * 0.45, CUP_W * 0.38, 6.0) {
                fill(pm, &band, rgba(247, 232, 208, 200), ts);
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

    fn click_slot(slot: usize) -> Moves {
        Moves { cursor: None, clicks: vec![PointF::new(slot_x(slot), BASE_Y - CUP_H * 0.5)] }
    }

    /// Follows the drop's cup and picks it (`right`) or another one.
    fn guess(right: bool) -> impl Fn(&CupShuffle, f32) -> Moves {
        move |game, _| {
            if game.phase != Phase::Guess {
                return Moves::default();
            }
            let slot = game.cup_in_slot.iter().position(|c| *c == game.ball_cup).unwrap_or(0);
            click_slot(if right { slot } else { (slot + 1) % CUPS })
        }
    }

    #[test]
    fn following_the_drop_scores_five_the_same_at_30_and_100_fps_and_at_150_percent() {
        let make = || CupShuffle::new(&harness::setup(6));
        let out = harness::same_at_both_rates(make, 1.0, 60.0, guess(true));
        assert_eq!((out.score, out.status), (5, GameStatus::Over(GameResult::Finished)));
        assert!(out.seconds < DURATION_S, "{out:?}");
        assert_eq!(out.count(GameCue::Cheer), 5);
        assert_eq!(harness::same_at_both_rates(make, 1.5, 60.0, guess(true)).score, 5);
    }

    #[test]
    fn always_picking_a_wrong_cup_scores_zero_and_idling_ends_at_the_ceiling() {
        let out = harness::same_at_both_rates(|| CupShuffle::new(&harness::setup(6)), 1.0, 60.0, guess(false));
        assert_eq!((out.score, out.status, out.count(GameCue::Miss)), (0, GameStatus::Over(GameResult::Finished), 5));
        let idle = harness::run(&mut CupShuffle::new(&harness::setup(6)), 60, 1.0, 90.0, |_, _| Moves::default());
        assert_eq!((idle.score, idle.status), (0, GameStatus::Over(GameResult::Finished)));
        assert!((idle.seconds - DURATION_S).abs() < 0.1);
    }

    #[test]
    fn the_shuffle_is_a_pure_schedule_of_the_seed_that_grows_and_speeds_up() {
        for round in 0..ROUNDS {
            let (ball, swaps) = plan(77, round);
            assert_eq!(plan(77, round), (ball, swaps.clone()));
            assert_eq!(swaps.len(), swap_count(round));
            assert!(ball < CUPS && swaps.iter().all(|(a, b)| a != b && *a < CUPS && *b < CUPS));
        }
        assert_ne!(plan(77, 3).1, plan(78, 3).1);
        assert!(swap_s(4) < swap_s(0) && swap_s(4) >= 0.22);
    }

    #[test]
    fn clicks_on_a_covered_cup_before_the_shuffle_ends_do_nothing() {
        let mut game = CupShuffle::new(&harness::setup(6));
        let cues = game.update(&harness::input(0.0, 0, PointF::default(), &[PointF::new(slot_x(0), BASE_Y - 20.0)]));
        assert!(cues.is_empty() && game.score() == 0 && matches!(game.phase, Phase::Reveal { .. }));
    }

    #[test]
    #[ignore = "writes review sheets when GIOT_SHEET_DIR is set"]
    fn sheet() {
        let states: Vec<CupShuffle> = [0.5, 2.3, 8.0]
            .into_iter()
            .map(|until| {
                let mut game = CupShuffle::new(&harness::setup(6));
                harness::run(&mut game, 60, 1.0, until, guess(true));
                game
            })
            .collect();
        let refs: Vec<&dyn Minigame> = states.iter().map(|g| g as &dyn Minigame).collect();
        harness::sheet("minigame_cup_shuffle", &refs, 1.0);
    }
}
