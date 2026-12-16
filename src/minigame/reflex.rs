//! Phản xạ: Five attempts: after a random wait of 1-4 s the "Bắn!" button appears and the player clicks it as fast as possible; a click before it appears is a false start (attempt scored 0). Score = `(1000 - average ms).max(0) / 10`, so 0..=100, higher is faster. Reaction time is measured on `GameInput::mono_ms`.
//! Duration `DURATION_S`; the area, drawing and rules live here only (no other module reads this game's state).

use super::{Ink, draw_button, draw_text, palette, scaled, Commentary, Core, GameCue, GameId, GameInput, GameResult, GameSetup, GameStatus, Minigame, Placement, PlayArea, STEP_S};
use crate::geom::{PointF, RectF};
use crate::render::text::{Face, Fonts};
use crate::render::{circle, fill};
use tiny_skia::PixmapMut;

pub const DURATION_S: f32 = 30.0;

const SIZE: (f32, f32) = (360.0, 260.0);
const ATTEMPTS: usize = 5;
/// An attempt that is missed or false-started counts as this many ms.
const WORST_MS: u32 = 1_000;
const WAIT_MIN_S: f32 = 1.0;
const WAIT_SPAN_S: f32 = 3.0;
/// The button stays this long before the attempt counts as too slow.
const GO_WINDOW_S: f32 = 1.0;
const RESULT_S: f32 = 0.8;
/// A reaction under this many ms is cheered.
const QUICK_MS: u32 = 300;
const GO_BUTTON: RectF = RectF::new(90.0, 110.0, 270.0, 176.0);

/// Score from the five attempts' total: `(1000 - average ms) / 10`, never below 0.
fn score_from(total_ms: u32) -> u32 {
    (WORST_MS.saturating_sub(total_ms / ATTEMPTS as u32)) / 10
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Waiting { go_at_s: f32 },
    /// `shown_ms` is `GameInput::mono_ms` of the first frame that showed the button.
    Go { shown_ms: Option<u64>, deadline_s: f32 },
    Result { ms: u32, until_s: f32 },
}

pub struct Reflex {
    core: Core,
    attempts: Vec<u32>,
    phase: Phase,
}

impl Reflex {
    pub fn new(setup: &GameSetup) -> Reflex {
        let mut core = Core::new(setup.seed);
        let go_at_s = WAIT_MIN_S + WAIT_SPAN_S * core.rng.f32();
        Reflex { core, attempts: Vec::new(), phase: Phase::Waiting { go_at_s } }
    }

    fn total_ms(&self) -> u32 {
        self.attempts.iter().sum::<u32>() + WORST_MS * (ATTEMPTS - self.attempts.len()) as u32
    }

    fn settle(&mut self, ms: u32) {
        self.attempts.push(ms);
        self.core.score = score_from(self.total_ms());
        if ms < QUICK_MS {
            self.core.cheer();
        } else if ms >= WORST_MS {
            self.core.miss();
        }
        self.phase = Phase::Result { ms, until_s: self.core.t + RESULT_S };
    }

    fn click(&mut self, at: PointF, mono_ms: u64) {
        match self.phase {
            Phase::Waiting { .. } => self.settle(WORST_MS),
            Phase::Go { shown_ms: Some(shown), .. } if GO_BUTTON.contains(at) => {
                let ms = u32::try_from(mono_ms.saturating_sub(shown)).unwrap_or(WORST_MS).min(WORST_MS);
                self.settle(ms);
            }
            Phase::Go { .. } | Phase::Result { .. } => {}
        }
    }

    fn step(&mut self) {
        self.core.t += STEP_S;
        let t = self.core.t;
        match self.phase {
            Phase::Waiting { go_at_s } if t >= go_at_s => self.phase = Phase::Go { shown_ms: None, deadline_s: t + GO_WINDOW_S },
            Phase::Go { deadline_s, .. } if t >= deadline_s => self.settle(WORST_MS),
            Phase::Result { until_s, .. } if t >= until_s => {
                if self.attempts.len() == ATTEMPTS {
                    self.core.finish(GameResult::Finished);
                } else {
                    self.phase = Phase::Waiting { go_at_s: t + WAIT_MIN_S + WAIT_SPAN_S * self.core.rng.f32() };
                }
            }
            _ => {}
        }
        if t >= DURATION_S && self.core.playing() {
            self.core.finish(GameResult::Finished);
        }
    }
}

impl Minigame for Reflex {
    fn id(&self) -> GameId {
        GameId::Reflex
    }

    fn area(&self) -> PlayArea {
        PlayArea { size: SIZE, placement: Placement::Interior }
    }

    fn update(&mut self, input: &GameInput) -> Vec<GameCue> {
        if !self.core.playing() {
            return Vec::new();
        }
        for click in input.left_clicks() {
            self.click(click, input.mono_ms);
        }
        for _ in 0..self.core.steps(input.dt) {
            if self.core.playing() {
                self.step();
            }
        }
        if let Phase::Go { shown_ms: None, deadline_s } = self.phase {
            self.phase = Phase::Go { shown_ms: Some(input.mono_ms), deadline_s };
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
        for i in 0..ATTEMPTS {
            let color = match self.attempts.get(i) {
                Some(ms) if *ms < WORST_MS => palette::good(),
                Some(_) => palette::bad(),
                None => palette::shade(),
            };
            if let Some(dot) = circle(SIZE.0 * 0.5 + (i as f32 - 2.0) * 22.0, 56.0, 7.0) {
                fill(pm, &dot, color, ts);
            }
        }
        let center = GO_BUTTON.center();
        match self.phase {
            Phase::Waiting { .. } => {
                draw_button(pm, fonts, scale, GO_BUTTON, "Chờ...", palette::bad());
                draw_text(pm, fonts, scale, Ink { face: Face::Ui, px: 14.0, color: palette::ink() }, "Đợi nút xanh rồi mới bấm", PointF::new(center.x, 206.0));
            }
            Phase::Go { .. } => {
                draw_button(pm, fonts, scale, GO_BUTTON, "Bắn!", palette::good());
                draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: 14.0, color: palette::ink() }, "Bấm ngay!", PointF::new(center.x, 206.0));
            }
            Phase::Result { ms, .. } => {
                let (line, color) = if ms >= WORST_MS { ("Trượt rồi".to_string(), palette::bad()) } else { (format!("{ms} ms"), palette::water_deep()) };
                draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: 34.0, color }, &line, center);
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

    fn button() -> PointF {
        GO_BUTTON.center()
    }

    /// Clicks `delay_ms` after the button showed.
    fn react(delay_ms: u64) -> impl Fn(&Reflex, f32) -> Moves {
        move |game, seconds| match game.phase {
            Phase::Go { shown_ms: Some(shown), .. } if (f64::from(seconds) * 1000.0).round() as u64 >= shown + delay_ms => Moves { cursor: None, clicks: vec![button()] },
            _ => Moves::default(),
        }
    }

    #[test]
    fn a_steady_300_ms_reaction_scores_about_70_at_every_frame_rate_and_scale() {
        let run = |fps, scale| harness::run(&mut Reflex::new(&harness::setup(5)), fps, scale, 60.0, react(300));
        let (slow, fast, large) = (run(30, 1.0), run(100, 1.0), run(100, 1.5));
        for out in [&slow, &fast, &large] {
            assert_eq!(out.status, GameStatus::Over(GameResult::Finished), "{out:?}");
            assert!((65..=70).contains(&out.score), "{out:?}");
        }
        assert_eq!(fast.score, large.score);
        assert!(slow.score.abs_diff(fast.score) <= 4, "a frame of 33 ms moves the score by at most 3: {slow:?} {fast:?}");
        assert_eq!(slow.cues, fast.cues);
    }

    #[test]
    fn a_click_before_the_button_is_a_false_start_and_a_late_one_times_out() {
        let early = harness::run(&mut Reflex::new(&harness::setup(5)), 60, 1.0, 60.0, |game, _| Moves { cursor: None, clicks: if matches!(game.phase, Phase::Waiting { .. }) { vec![button()] } else { Vec::new() } });
        assert_eq!((early.score, early.status, early.count(GameCue::Miss)), (0, GameStatus::Over(GameResult::Finished), 5));
        let idle = harness::run(&mut Reflex::new(&harness::setup(5)), 60, 1.0, 60.0, |_, _| Moves::default());
        assert_eq!((idle.score, idle.status), (0, GameStatus::Over(GameResult::Finished)));
        assert!(idle.seconds <= DURATION_S + 0.1);
    }

    #[test]
    fn the_score_is_a_thousand_minus_the_average_over_ten() {
        assert_eq!((score_from(0), score_from(5 * 300), score_from(5 * 1_000)), (100, 70, 0));
        assert_eq!(score_from(5 * 342), 65);
    }

    #[test]
    fn a_click_next_to_the_button_when_it_shows_does_not_count() {
        let mut game = Reflex::new(&harness::setup(5));
        while !matches!(game.phase, Phase::Go { .. }) {
            game.update(&harness::input(1.0 / 60.0, 1_000, PointF::default(), &[]));
        }
        game.update(&harness::input(1.0 / 60.0, 1_050, PointF::default(), &[PointF::new(5.0, 5.0)]));
        assert!(game.attempts.is_empty());
    }

    #[test]
    #[ignore = "writes review sheets when GIOT_SHEET_DIR is set"]
    fn sheet() {
        let mut waiting = Reflex::new(&harness::setup(5));
        harness::advance(&mut waiting, 0.3);
        let mut go = Reflex::new(&harness::setup(5));
        while !matches!(go.phase, Phase::Go { .. }) {
            go.update(&harness::input(1.0 / 60.0, 0, PointF::default(), &[]));
        }
        let mut result = Reflex::new(&harness::setup(5));
        harness::run(&mut result, 60, 1.0, 6.0, react(250));
        harness::sheet("minigame_reflex", &[&waiting, &go, &result], 1.0);
    }
}
