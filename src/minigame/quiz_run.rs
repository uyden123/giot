//! Đố vui liên hoàn: Five quiz questions in a row from `GameSetup::quiz` (the same `quiz::Question` content as the reminder quiz, two answer buttons each); a wrong answer shows the `explain` line; score = right answers (0..=5). Needs relationship level 2 (the quiz questions are level 2 content).
//! Duration `DURATION_S`; the area, drawing and rules live here only (no other module reads this game's state).

use super::{Ink, draw_button, draw_text, palette, scaled, Commentary, Core, GameCue, GameId, GameInput, GameResult, GameSetup, GameStatus, Minigame, Placement, PlayArea, STEP_S};
use crate::geom::{PointF, RectF};
use crate::quiz::Question;
use crate::render::text::{Face, Fonts};
use crate::render::{fill, rounded_rect};
use tiny_skia::PixmapMut;

pub const DURATION_S: f32 = 60.0;

const SIZE: (f32, f32) = (440.0, 340.0);
const QUESTIONS: usize = 5;
const BUTTONS: [RectF; 2] = [RectF::new(40.0, 134.0, 400.0, 184.0), RectF::new(40.0, 196.0, 400.0, 246.0)];
const TEXT_WIDTH: f32 = 380.0;
const RIGHT_FEEDBACK_S: f32 = 1.6;
const WRONG_FEEDBACK_S: f32 = 2.8;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Asking,
    /// `chosen` is the button (0 top, 1 bottom) the player pressed.
    Feedback { chosen: usize, right: bool, until_s: f32 },
}

pub struct QuizRun {
    core: Core,
    questions: Vec<Question>,
    /// Per question: the two answers are shown in reverse order, so the right one is not always on the same side.
    flipped: Vec<bool>,
    index: usize,
    phase: Phase,
}

impl QuizRun {
    pub fn new(setup: &GameSetup) -> QuizRun {
        let mut core = Core::new(setup.seed);
        let questions: Vec<Question> = setup.quiz.iter().filter(|q| q.choices.len() == 2).take(QUESTIONS).cloned().collect();
        let flipped = questions.iter().map(|_| core.rng.bool()).collect();
        if questions.is_empty() {
            core.finish(GameResult::Finished);
        }
        QuizRun { core, questions, flipped, index: 0, phase: Phase::Asking }
    }

    /// The question's choice shown on button `button`.
    fn choice_on(&self, button: usize) -> usize {
        if self.flipped[self.index] {
            1 - button
        } else {
            button
        }
    }

    fn click(&mut self, at: PointF) {
        let Phase::Asking = self.phase else { return };
        let Some(chosen) = BUTTONS.iter().position(|b| b.contains(at)) else { return };
        let right = self.questions[self.index].is_right(self.choice_on(chosen));
        if right {
            self.core.add(1);
            self.core.cheer();
        } else {
            self.core.miss();
        }
        let hold_s = if right { RIGHT_FEEDBACK_S } else { WRONG_FEEDBACK_S };
        self.phase = Phase::Feedback { chosen, right, until_s: self.core.t + hold_s };
    }

    fn step(&mut self) {
        self.core.t += STEP_S;
        if let Phase::Feedback { until_s, .. } = self.phase {
            if self.core.t >= until_s {
                self.index += 1;
                self.phase = Phase::Asking;
                if self.index == self.questions.len() {
                    self.core.finish(GameResult::Finished);
                }
            }
        }
        if self.core.t >= DURATION_S && self.core.playing() {
            self.core.finish(GameResult::Finished);
        }
    }

    fn draw_lines(&self, pm: &mut PixmapMut<'_>, scale: f32, fonts: &mut Fonts, ink: Ink, text: &str, first_y: f32) {
        let lines = fonts.wrap(ink.face, ink.px * scale, text, TEXT_WIDTH * scale);
        for (i, line) in lines.iter().enumerate() {
            draw_text(pm, fonts, scale, ink, line, PointF::new(SIZE.0 * 0.5, first_y + i as f32 * (ink.px + 6.0)));
        }
    }
}

impl Minigame for QuizRun {
    fn id(&self) -> GameId {
        GameId::QuizRun
    }

    fn area(&self) -> PlayArea {
        PlayArea { size: SIZE, placement: Placement::Interior }
    }

    fn update(&mut self, input: &GameInput) -> Vec<GameCue> {
        if self.core.playing() {
            for click in input.left_clicks() {
                self.click(click);
            }
            for _ in 0..self.core.steps(input.dt) {
                if self.core.playing() {
                    self.step();
                }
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
        let Some(question) = self.questions.get(self.index) else { return };
        let progress = format!("Câu {}/{}", self.index + 1, self.questions.len());
        draw_text(pm, fonts, scale, Ink { face: Face::Ui, px: 13.0, color: palette::ink() }, &progress, PointF::new(SIZE.0 * 0.5, 46.0));
        self.draw_lines(pm, scale, fonts, Ink { face: Face::UiBold, px: 17.0, color: palette::ink() }, &question.text, 72.0);
        for (button, rect) in BUTTONS.iter().enumerate() {
            let label = &question.choices[self.choice_on(button)];
            let color = match self.phase {
                Phase::Feedback { .. } if self.questions[self.index].is_right(self.choice_on(button)) => palette::good(),
                Phase::Feedback { chosen, right: false, .. } if chosen == button => palette::bad(),
                Phase::Feedback { .. } => palette::shade(),
                Phase::Asking => palette::water_deep(),
            };
            draw_button(pm, fonts, scale, *rect, label, color);
        }
        if let Phase::Feedback { right, .. } = self.phase {
            let head = if right { "Đúng rồi!" } else { "Chưa đúng" };
            if let Some(card) = rounded_rect(&RectF::new(30.0, 256.0, SIZE.0 - 30.0, SIZE.1 - 10.0), 12.0) {
                fill(pm, &card, palette::paper(), ts);
            }
            draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: 14.0, color: if right { palette::good() } else { palette::bad() } }, head, PointF::new(SIZE.0 * 0.5, 270.0));
            self.draw_lines(pm, scale, fonts, Ink { face: Face::Ui, px: 13.0, color: palette::ink() }, &question.explain, 290.0);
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

    fn questions(n: usize) -> Vec<Question> {
        (0..n)
            .map(|i| Question {
                id: format!("q{i}"),
                text: format!("Câu hỏi số {i}: nước chiếm bao nhiêu phần cơ thể người lớn?"),
                choices: vec!["Khoảng 60%".to_string(), "Khoảng 10%".to_string()],
                answer: (i % 2) as u8,
                explain: "Nước chiếm phần lớn cơ thể.".to_string(),
                source: "test".to_string(),
                level: 2,
            })
            .collect()
    }

    fn setup(seed: u64, n: usize) -> GameSetup {
        GameSetup { quiz: questions(n), ..harness::setup(seed) }
    }

    fn button_for(game: &QuizRun, right: bool) -> PointF {
        let question = &game.questions[game.index];
        let button = (0..2).find(|b| question.is_right(game.choice_on(*b)) == right).unwrap_or(0);
        BUTTONS[button].center()
    }

    /// Presses the right (or a wrong) button every frame, feedback or not.
    fn answer(right: bool) -> impl Fn(&QuizRun, f32) -> Moves {
        move |game, _| Moves { cursor: None, clicks: if game.index < game.questions.len() { vec![button_for(game, right)] } else { Vec::new() } }
    }

    #[test]
    fn five_right_answers_score_five_at_30_and_100_fps_and_at_150_percent() {
        let make = || QuizRun::new(&setup(7, 5));
        let out = harness::same_at_both_rates(make, 1.0, 90.0, answer(true));
        assert_eq!((out.score, out.status), (5, GameStatus::Over(GameResult::Finished)));
        assert_eq!((out.count(GameCue::Cheer), out.count(GameCue::Miss)), (5, 0));
        assert_eq!(harness::same_at_both_rates(make, 1.5, 90.0, answer(true)).score, 5);
    }

    #[test]
    fn wrong_answers_score_nothing_and_extra_clicks_in_the_feedback_do_not_count() {
        let out = harness::same_at_both_rates(|| QuizRun::new(&setup(7, 5)), 1.0, 90.0, answer(false));
        assert_eq!((out.score, out.count(GameCue::Miss), out.count(GameCue::Lose)), (0, 5, 1));
        assert!(out.seconds > 5.0 * WRONG_FEEDBACK_S - 0.5, "each wrong answer shows its explanation: {out:?}");
    }

    #[test]
    fn fewer_than_five_questions_end_early_and_none_ends_at_once() {
        let out = harness::run(&mut QuizRun::new(&setup(7, 3)), 60, 1.0, 90.0, answer(true));
        assert_eq!(out.score, 3);
        let mut empty = QuizRun::new(&setup(7, 0));
        assert_eq!(empty.status(), GameStatus::Over(GameResult::Finished));
        assert_eq!(empty.update(&harness::input(0.0, 0, PointF::default(), &[])), vec![GameCue::Lose]);
    }

    #[test]
    fn the_answer_order_is_shuffled_by_the_seed_and_the_ceiling_ends_an_idle_game() {
        let flips: Vec<bool> = (0..40).map(|seed| QuizRun::new(&setup(seed, 1)).flipped[0]).collect();
        assert!(flips.iter().any(|f| *f) && flips.iter().any(|f| !*f));
        let out = harness::run(&mut QuizRun::new(&setup(7, 5)), 60, 1.0, 90.0, |_, _| Moves::default());
        assert_eq!((out.score, out.status), (0, GameStatus::Over(GameResult::Finished)));
        assert!((out.seconds - DURATION_S).abs() < 0.1);
    }

    #[test]
    #[ignore = "writes review sheets when GIOT_SHEET_DIR is set"]
    fn sheet() {
        let asking = QuizRun::new(&setup(7, 5));
        let mut right = QuizRun::new(&setup(7, 5));
        let at = button_for(&right, true);
        right.update(&harness::input(0.0, 0, at, &[at]));
        let mut wrong = QuizRun::new(&setup(8, 5));
        let at = button_for(&wrong, false);
        wrong.update(&harness::input(0.0, 0, at, &[at]));
        harness::sheet("minigame_quiz_run", &[&asking, &right, &wrong], 1.0);
    }
}
