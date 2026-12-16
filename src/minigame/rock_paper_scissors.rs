//! Oẳn tù tì: Best of three against Giọt with three bubble buttons (kéo, búa, bao). Giọt's pick is uniform random drawn before the click, never influenced by the click or its timing. Score = rounds won + 1 for winning the match; ties replay the round.
//! Duration `DURATION_S`; the area, drawing and rules live here only (no other module reads this game's state).

use super::{Ink, draw_text, palette, scaled, Commentary, Core, GameCue, GameId, GameInput, GameResult, GameSetup, GameStatus, Minigame, Placement, PlayArea, STEP_S};
use crate::geom::{PointF, RectF};
use crate::render::text::{Face, Fonts};
use crate::render::{circle, fill, rgba, rounded_rect, stroke};
use tiny_skia::{PathBuilder, PixmapMut};

pub const DURATION_S: f32 = 30.0;

const SIZE: (f32, f32) = (400.0, 300.0);
const HANDS: usize = 3;
const NAMES: [&str; HANDS] = ["Kéo", "Búa", "Bao"];
const BUTTON_Y: f32 = 234.0;
const BUTTON_R: f32 = 42.0;
const ROUNDS_TO_WIN: u32 = 2;
const REVEAL_S: f32 = 1.3;

fn button_center(hand: usize) -> PointF {
    PointF::new(SIZE.0 * (0.2 + 0.3 * hand as f32), BUTTON_Y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Round {
    Won,
    Lost,
    Tie,
}

/// Kéo (0) beats bao (2), búa (1) beats kéo, bao beats búa.
fn judge(user: usize, giot: usize) -> Round {
    if user == giot {
        Round::Tie
    } else if giot == (user + 2) % HANDS {
        Round::Won
    } else {
        Round::Lost
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Pick,
    Reveal { user: usize, round: Round, until_s: f32 },
}

pub struct RockPaperScissors {
    core: Core,
    /// Drawn when the round starts, before any click, and shown only at the reveal.
    giot_hand: usize,
    user_wins: u32,
    giot_wins: u32,
    phase: Phase,
}

impl RockPaperScissors {
    pub fn new(setup: &GameSetup) -> RockPaperScissors {
        let mut core = Core::new(setup.seed);
        let giot_hand = core.rng.usize(0..HANDS);
        RockPaperScissors { core, giot_hand, user_wins: 0, giot_wins: 0, phase: Phase::Pick }
    }

    fn click(&mut self, at: PointF) {
        let Phase::Pick = self.phase else { return };
        let Some(user) = (0..HANDS).find(|h| button_center(*h).dist(at) <= BUTTON_R) else { return };
        let round = judge(user, self.giot_hand);
        match round {
            Round::Won => {
                self.user_wins += 1;
                self.core.add(1);
                self.core.cheer();
            }
            Round::Lost => {
                self.giot_wins += 1;
                self.core.miss();
            }
            Round::Tie => {}
        }
        self.phase = Phase::Reveal { user, round, until_s: self.core.t + REVEAL_S };
    }

    fn end_match(&mut self, won: bool) {
        if won {
            self.core.add(1);
        }
        self.core.finish(if won { GameResult::Won } else { GameResult::Lost });
    }

    fn step(&mut self) {
        self.core.t += STEP_S;
        if let Phase::Reveal { until_s, .. } = self.phase {
            if self.core.t >= until_s {
                self.phase = Phase::Pick;
                self.giot_hand = self.core.rng.usize(0..HANDS);
                if self.user_wins == ROUNDS_TO_WIN || self.giot_wins == ROUNDS_TO_WIN {
                    self.end_match(self.user_wins == ROUNDS_TO_WIN);
                }
            }
        }
        if self.core.t >= DURATION_S && self.core.playing() {
            self.end_match(self.user_wins > self.giot_wins);
        }
    }
}

impl Minigame for RockPaperScissors {
    fn id(&self) -> GameId {
        GameId::RockPaperScissors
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
        let tally = format!("Bạn {} - {} Giọt", self.user_wins, self.giot_wins);
        draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: 15.0, color: palette::ink() }, &tally, PointF::new(SIZE.0 * 0.5, 54.0));
        let stage = RectF::new(SIZE.0 * 0.5 - 70.0, 66.0, SIZE.0 * 0.5 + 70.0, 150.0);
        if let Some(card) = rounded_rect(&stage, 18.0) {
            fill(pm, &card, palette::paper(), ts);
            stroke(pm, &card, palette::water(), 2.5, ts);
        }
        match self.phase {
            Phase::Pick => draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: 44.0, color: palette::water_deep() }, "?", stage.center()),
            Phase::Reveal { round, .. } => {
                draw_hand(pm, scale, self.giot_hand, stage.center(), 34.0);
                let (line, color) = match round {
                    Round::Won => ("Bạn thắng vòng này!", palette::good()),
                    Round::Lost => ("Giọt thắng vòng này", palette::bad()),
                    Round::Tie => ("Hòa, chơi lại nào", palette::ink()),
                };
                draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: 15.0, color }, line, PointF::new(SIZE.0 * 0.5, 168.0));
            }
        }
        for (hand, name) in NAMES.iter().enumerate() {
            let c = button_center(hand);
            let picked = matches!(self.phase, Phase::Reveal { user, .. } if user == hand);
            if let Some(disc) = circle(c.x, c.y, BUTTON_R) {
                fill(pm, &disc, if picked { palette::water() } else { rgba(140, 205, 250, 150) }, ts);
                stroke(pm, &disc, palette::paper(), 3.0, ts);
            }
            draw_hand(pm, scale, hand, c, 24.0);
            draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: 13.0, color: palette::ink() }, name, PointF::new(c.x, c.y + BUTTON_R + 11.0));
        }
    }

    fn commentary(&self) -> Commentary {
        self.core.commentary()
    }

    fn time_left_s(&self) -> Option<f32> {
        Some(self.core.time_left(DURATION_S))
    }
}

/// Kéo, búa or bao as a simple pictogram of half-size `r`.
fn draw_hand(pm: &mut PixmapMut<'_>, scale: f32, hand: usize, c: PointF, r: f32) {
    let ts = scaled(scale);
    let ink = palette::ink();
    match hand {
        0 => {
            for dir in [-1.0f32, 1.0] {
                let mut blade = PathBuilder::new();
                blade.move_to(c.x - dir * r * 0.35, c.y + r * 0.45);
                blade.line_to(c.x + dir * r * 0.5, c.y - r * 0.9);
                if let Some(path) = blade.finish() {
                    stroke(pm, &path, ink, r * 0.2, ts);
                }
                if let Some(ring) = circle(c.x - dir * r * 0.42, c.y + r * 0.62, r * 0.26) {
                    stroke(pm, &ring, ink, r * 0.14, ts);
                }
            }
        }
        1 => {
            if let Some(fist) = circle(c.x, c.y, r * 0.78) {
                fill(pm, &fist, ink, ts);
            }
            for dx in [-0.36, 0.0, 0.36] {
                if let Some(knuckle) = circle(c.x + dx * r, c.y - r * 0.32, r * 0.1) {
                    fill(pm, &knuckle, palette::paper(), ts);
                }
            }
        }
        _ => {
            if let Some(palm) = rounded_rect(&RectF::new(c.x - r * 0.62, c.y - r * 0.2, c.x + r * 0.62, c.y + r * 0.85), r * 0.25) {
                fill(pm, &palm, ink, ts);
            }
            for dx in [-0.45, -0.15, 0.15, 0.45] {
                if let Some(finger) = rounded_rect(&RectF::new(c.x + (dx - 0.1) * r, c.y - r * 0.95, c.x + (dx + 0.1) * r, c.y - r * 0.1), r * 0.1) {
                    fill(pm, &finger, ink, ts);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minigame::harness::{self, Moves};

    /// Always shows bao as soon as a round is open.
    fn always_bao(game: &RockPaperScissors, _t: f32) -> Moves {
        Moves { cursor: None, clicks: if game.phase == Phase::Pick { vec![button_center(2)] } else { Vec::new() } }
    }

    #[test]
    fn a_fixed_hand_plays_the_same_match_at_30_and_100_fps_and_at_150_percent() {
        let make = || RockPaperScissors::new(&harness::setup(3));
        let out = harness::same_at_both_rates(make, 1.0, 40.0, always_bao);
        assert_eq!((out.score, out.status), (3, GameStatus::Over(GameResult::Won)));
        assert!(out.seconds < DURATION_S);
        assert_eq!(harness::same_at_both_rates(make, 1.5, 40.0, always_bao).score, out.score);
    }

    #[test]
    fn rounds_are_judged_and_a_won_match_scores_its_rounds_plus_one() {
        assert_eq!((judge(0, 2), judge(1, 0), judge(2, 1)), (Round::Won, Round::Won, Round::Won));
        assert_eq!((judge(0, 1), judge(1, 2), judge(2, 0)), (Round::Lost, Round::Lost, Round::Lost));
        assert!((0..HANDS).all(|h| judge(h, h) == Round::Tie));
        let mut game = RockPaperScissors::new(&harness::setup(3));
        for _ in 0..2 {
            game.giot_hand = 2;
            game.update(&harness::input(0.0, 0, PointF::default(), &[button_center(0)]));
            harness::advance(&mut game, REVEAL_S + 0.1);
        }
        assert_eq!((game.score(), game.status()), (3, GameStatus::Over(GameResult::Won)));
    }

    #[test]
    fn a_tie_replays_the_round_and_losing_twice_loses_the_match() {
        let mut game = RockPaperScissors::new(&harness::setup(3));
        game.giot_hand = 1;
        game.update(&harness::input(0.0, 0, PointF::default(), &[button_center(1)]));
        assert!(matches!(game.phase, Phase::Reveal { round: Round::Tie, .. }));
        game.update(&harness::input(0.0, 0, PointF::default(), &[button_center(0)]));
        harness::advance(&mut game, REVEAL_S + 0.1);
        assert_eq!((game.phase, game.score(), game.status()), (Phase::Pick, 0, GameStatus::Playing));
        for _ in 0..2 {
            game.giot_hand = 1;
            game.update(&harness::input(0.0, 0, PointF::default(), &[button_center(0)]));
            harness::advance(&mut game, REVEAL_S + 0.1);
        }
        assert_eq!((game.score(), game.status()), (0, GameStatus::Over(GameResult::Lost)));
    }

    #[test]
    fn giots_hand_is_set_before_the_click_and_is_uniform() {
        let mut counts = [0u32; HANDS];
        for seed in 0..3_000 {
            counts[RockPaperScissors::new(&harness::setup(seed)).giot_hand] += 1;
        }
        assert!(counts.iter().all(|c| (850..=1150).contains(c)), "{counts:?}");
        let (mut early, mut late) = (RockPaperScissors::new(&harness::setup(9)), RockPaperScissors::new(&harness::setup(9)));
        early.update(&harness::input(0.0, 0, PointF::default(), &[button_center(0)]));
        harness::advance(&mut late, 5.0);
        late.update(&harness::input(0.0, 0, PointF::default(), &[button_center(2)]));
        assert_eq!(early.giot_hand, late.giot_hand, "neither the pick nor its timing moves Giọt's hand");
    }

    #[test]
    fn idling_ends_the_match_at_the_ceiling_as_a_loss() {
        let out = harness::run(&mut RockPaperScissors::new(&harness::setup(3)), 60, 1.0, 60.0, |_, _| Moves::default());
        assert_eq!((out.score, out.status), (0, GameStatus::Over(GameResult::Lost)));
        assert!((out.seconds - DURATION_S).abs() < 0.1);
    }

    #[test]
    #[ignore = "writes review sheets when GIOT_SHEET_DIR is set"]
    fn sheet() {
        let mut open = RockPaperScissors::new(&harness::setup(3));
        let mut revealed = RockPaperScissors::new(&harness::setup(3));
        revealed.update(&harness::input(0.1, 0, PointF::default(), &[button_center(2)]));
        let mut later = RockPaperScissors::new(&harness::setup(3));
        later.giot_hand = 0;
        later.update(&harness::input(0.1, 0, PointF::default(), &[button_center(2)]));
        let _ = &mut open;
        harness::sheet("minigame_rock_paper_scissors", &[&open, &revealed, &later], 1.0);
    }
}
