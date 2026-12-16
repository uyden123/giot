//! The session around one game: the 3-2-1 countdown, the shared chrome (frame, score, time bar, [Thôi] button), quitting by right click or [Thôi],
//! the safety cap `GAME_MAX_MS`, and the `GameEnd` the world records. Pure; the show owns one while a game runs and feeds it `GameInput`s.

use super::{Ink, draw_button, draw_text, lerp, palette, scaled, Button, Commentary, GameCue, GameId, GameInput, GameResult, GameSetup, GameStatus, PlayArea, HUD_H};
use crate::geom::{PointF, RectF};
use crate::render::text::{Face, Fonts};
use crate::render::{fill, rounded_rect, stroke};
use crate::tuning::GAME_MAX_MS;
use tiny_skia::PixmapMut;

const COUNTDOWN_S: f32 = 3.0;
const QUIT_BUTTON: RectF = RectF::new(-62.0, 6.0, -8.0, 28.0);
const FRAME_RADIUS: f32 = 14.0;

/// How a game ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameEnd {
    pub game: GameId,
    pub score: u32,
    pub result: GameResult,
    /// The player quit (right click, [Thôi]) or the safety cap hit: recorded as played, never as a win or a best.
    pub quit: bool,
}

/// One frame's outcome: cues for Giọt's lines and, once, the end.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionUpdate {
    pub cues: Vec<GameCue>,
    pub end: Option<GameEnd>,
}

pub struct GameSession {
    game: Box<dyn super::Minigame>,
    best: u32,
    phase: Phase,
    elapsed_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Countdown { left_s: f32 },
    Playing,
    Over,
}

impl GameSession {
    pub fn start(id: GameId, setup: &GameSetup) -> GameSession {
        GameSession { game: super::create(id, setup), best: setup.best, phase: Phase::Countdown { left_s: COUNTDOWN_S }, elapsed_ms: 0.0 }
    }

    pub fn id(&self) -> GameId {
        self.game.id()
    }

    pub fn area(&self) -> PlayArea {
        self.game.area()
    }

    /// Countdown first (clicks ignored), then the game; a right click on the layer or a left click on `quit_rect` ends it as a quit
    /// (cue `Quit`); `GAME_MAX_MS` after the start ends it as a quit too. A `Best` cue follows `Win`/`Finished` when the score beats `GameSetup::best`.
    pub fn update(&mut self, input: &GameInput) -> SessionUpdate {
        if self.phase == Phase::Over {
            return SessionUpdate { cues: Vec::new(), end: None };
        }
        self.elapsed_ms += f64::from(input.dt) * 1000.0;
        let quit_rect = self.quit_rect(input.scale);
        let asked = input.clicks.iter().any(|c| c.button == Button::Right || quit_rect.contains(c.pos));
        if asked || self.elapsed_ms >= GAME_MAX_MS as f64 {
            return self.quit();
        }
        if let Phase::Countdown { left_s } = self.phase {
            let left_s = left_s - input.dt;
            if left_s > 0.0 {
                self.phase = Phase::Countdown { left_s };
                return SessionUpdate { cues: Vec::new(), end: None };
            }
            self.phase = Phase::Playing;
            return SessionUpdate { cues: vec![GameCue::Intro], end: None };
        }
        let mut cues = self.game.update(input);
        let GameStatus::Over(result) = self.game.status() else { return SessionUpdate { cues, end: None } };
        self.phase = Phase::Over;
        let score = self.game.score();
        if result != GameResult::Lost && score > self.best {
            cues.push(GameCue::Best);
        }
        SessionUpdate { cues, end: Some(GameEnd { game: self.game.id(), score, result, quit: false }) }
    }

    fn quit(&mut self) -> SessionUpdate {
        self.phase = Phase::Over;
        SessionUpdate { cues: vec![GameCue::Quit], end: Some(GameEnd { game: self.game.id(), score: self.game.score(), result: GameResult::Lost, quit: true }) }
    }

    pub fn commentary(&self) -> Commentary {
        match self.phase {
            Phase::Playing => self.game.commentary(),
            Phase::Countdown { .. } | Phase::Over => Commentary::IDLE,
        }
    }

    /// Draws the game, then the chrome on top (frame, score, time bar, the countdown digits, the [Thôi] button).
    pub fn draw(&self, pm: &mut PixmapMut<'_>, scale: f32, fonts: &mut Fonts) {
        let (w, h) = self.game.area().size;
        let ts = scaled(scale);
        let panel = rounded_rect(&RectF::new(0.0, 0.0, w, h), FRAME_RADIUS);
        // Nearly invisible but not zero: a layer pixel with alpha 0 does not receive clicks.
        if let Some(panel) = &panel {
            fill(pm, panel, crate::render::rgba(255, 255, 255, 14), ts);
        }
        self.game.draw(pm, scale, fonts);
        if let Some(frame) = rounded_rect(&RectF::new(1.0, 1.0, w - 1.0, h - 1.0), FRAME_RADIUS) {
            stroke(pm, &frame, crate::render::rgba(88, 178, 240, 210), 2.0, ts);
        }
        let score = format!("Điểm: {}", self.game.score());
        let score_width = fonts.measure(Face::UiBold, 15.0 * scale, &score) / scale;
        draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: 15.0, color: palette::ink() }, &score, PointF::new(14.0 + score_width * 0.5, HUD_H * 0.5));
        if let Some(left) = self.game.time_left_s() {
            let ratio = (left / self.game.id().duration_s() as f32).clamp(0.0, 1.0);
            let (x0, x1) = (24.0 + score_width + 40.0, w + QUIT_BUTTON.left - 14.0);
            if let Some(track) = rounded_rect(&RectF::new(x0, 14.0, x1, 20.0), 3.0) {
                fill(pm, &track, palette::shade(), ts);
            }
            if let Some(bar) = rounded_rect(&RectF::new(x0, 14.0, lerp(x0, x1, ratio).max(x0 + 6.0), 20.0), 3.0) {
                fill(pm, &bar, if ratio > 0.2 { palette::water() } else { palette::bad() }, ts);
            }
        }
        draw_button(pm, fonts, scale, self.quit_button(), "Thôi", palette::water_deep());
        if let Phase::Countdown { left_s } = self.phase {
            let digit = left_s.ceil().clamp(1.0, COUNTDOWN_S).to_string();
            let pop = 1.0 - left_s.fract();
            draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: 72.0 + 24.0 * pop, color: palette::water_deep() }, &digit, PointF::new(w * 0.5, h * 0.5));
        }
    }

    fn quit_button(&self) -> RectF {
        let (w, _) = self.game.area().size;
        QUIT_BUTTON.translate(w, 0.0)
    }

    /// The [Thôi] button in layer-local px.
    pub fn quit_rect(&self, scale: f32) -> RectF {
        let r = self.quit_button();
        RectF::new(r.left * scale, r.top * scale, r.right * scale, r.bottom * scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minigame::harness;
    use crate::minigame::{Click, Placement};

    /// A game that never ends and scores what the test says.
    struct Stub {
        score: u32,
        over: Option<GameResult>,
    }

    impl super::super::Minigame for Stub {
        fn id(&self) -> GameId {
            GameId::Reflex
        }
        fn area(&self) -> PlayArea {
            PlayArea { size: (400.0, 300.0), placement: Placement::Interior }
        }
        fn update(&mut self, input: &GameInput) -> Vec<GameCue> {
            self.score += input.clicks.iter().filter(|c| c.button == Button::Left).count() as u32;
            vec![GameCue::Cheer]
        }
        fn status(&self) -> GameStatus {
            self.over.map_or(GameStatus::Playing, GameStatus::Over)
        }
        fn score(&self) -> u32 {
            self.score
        }
        fn draw(&self, _pm: &mut PixmapMut<'_>, _scale: f32, _fonts: &mut Fonts) {}
        fn commentary(&self) -> Commentary {
            Commentary::IDLE
        }
    }

    fn stub_session(best: u32) -> GameSession {
        GameSession { game: Box::new(Stub { score: 0, over: None }), best, phase: Phase::Countdown { left_s: COUNTDOWN_S }, elapsed_ms: 0.0 }
    }

    fn frame(dt: f32, clicks: Vec<Click>, scale: f32) -> GameInput {
        GameInput { dt, mono_ms: 0, cursor: PointF::default(), cursor_inside: true, left_down: false, clicks, wheel: 0, scale }
    }

    fn left(at: PointF) -> Click {
        Click { pos: at, button: Button::Left }
    }

    fn run_until_playing(session: &mut GameSession) -> Vec<GameCue> {
        let mut cues = Vec::new();
        for _ in 0..200 {
            cues.extend(session.update(&frame(1.0 / 60.0, Vec::new(), 1.0)).cues);
            if session.phase == Phase::Playing {
                break;
            }
        }
        cues
    }

    #[test]
    fn the_countdown_ignores_clicks_then_says_intro_and_the_game_starts() {
        let mut session = stub_session(0);
        let at = PointF::new(100.0, 100.0);
        let early = session.update(&frame(1.0, vec![left(at)], 1.0));
        assert!(early.cues.is_empty() && early.end.is_none());
        assert_eq!(session.game.score(), 0, "clicks during the countdown never reach the game");
        assert_eq!(run_until_playing(&mut session), vec![GameCue::Intro]);
        let playing = session.update(&frame(1.0 / 60.0, vec![left(at)], 1.0));
        assert_eq!(playing.cues, vec![GameCue::Cheer]);
        assert_eq!(session.game.score(), 1);
    }

    #[test]
    fn a_right_click_anywhere_quits_even_during_the_countdown() {
        for skip_countdown in [false, true] {
            let mut session = stub_session(0);
            if skip_countdown {
                run_until_playing(&mut session);
            }
            let quit = session.update(&frame(1.0 / 60.0, vec![Click { pos: PointF::new(300.0, 250.0), button: Button::Right }], 1.0));
            assert_eq!(quit.cues, vec![GameCue::Quit]);
            assert_eq!(quit.end, Some(GameEnd { game: GameId::Reflex, score: 0, result: GameResult::Lost, quit: true }));
            let after = session.update(&frame(1.0 / 60.0, Vec::new(), 1.0));
            assert!(after.cues.is_empty() && after.end.is_none(), "the end is reported once");
        }
    }

    #[test]
    fn the_quit_button_ends_the_game_as_a_quit_at_every_scale() {
        for scale in [1.0, 1.5] {
            let mut session = stub_session(0);
            run_until_playing(&mut session);
            session.update(&frame(1.0 / 60.0, vec![left(PointF::new(100.0 * scale, 100.0 * scale))], scale));
            let rect = session.quit_rect(scale);
            assert!(rect.width() > 0.0 && rect.right <= 400.0 * scale && rect.top >= 0.0, "{rect:?}");
            let quit = session.update(&frame(1.0 / 60.0, vec![left(rect.center())], scale));
            assert_eq!(quit.cues, vec![GameCue::Quit]);
            let end = quit.end.expect("the quit ends the session");
            assert!(end.quit && end.result == GameResult::Lost && end.score == 1);
        }
    }

    #[test]
    fn the_safety_cap_ends_a_game_that_never_ends_as_a_quit() {
        let mut session = stub_session(0);
        let mut end = None;
        for _ in 0..1_000 {
            end = session.update(&frame(0.1, Vec::new(), 1.0)).end;
            if end.is_some() {
                break;
            }
        }
        assert!(matches!(end, Some(GameEnd { quit: true, .. })));
        assert!((session.elapsed_ms - GAME_MAX_MS as f64).abs() < 150.0, "{}", session.elapsed_ms);
    }

    #[test]
    fn a_new_best_follows_the_end_but_a_loss_or_a_lower_score_does_not() {
        let finish = |best: u32, result: GameResult| {
            let mut session = stub_session(best);
            run_until_playing(&mut session);
            session.game = Box::new(Stub { score: 5, over: Some(result) });
            session.update(&frame(1.0 / 60.0, Vec::new(), 1.0))
        };
        let better = finish(3, GameResult::Finished);
        assert_eq!(better.cues, vec![GameCue::Cheer, GameCue::Best]);
        assert_eq!(better.end, Some(GameEnd { game: GameId::Reflex, score: 5, result: GameResult::Finished, quit: false }));
        assert_eq!(finish(5, GameResult::Won).cues, vec![GameCue::Cheer]);
        assert_eq!(finish(3, GameResult::Lost).cues, vec![GameCue::Cheer]);
    }

    #[test]
    fn a_real_game_runs_through_the_session_and_reports_its_score() {
        let mut session = GameSession::start(GameId::KeepyUppy, &harness::setup(1));
        run_until_playing(&mut session);
        let mut end = None;
        for _ in 0..600 {
            let update = session.update(&frame(1.0 / 60.0, Vec::new(), 1.0));
            if update.end.is_some() {
                end = update.end;
                break;
            }
        }
        assert_eq!(end, Some(GameEnd { game: GameId::KeepyUppy, score: 0, result: GameResult::Finished, quit: false }));
    }

    #[test]
    #[ignore = "writes review sheets when GIOT_SHEET_DIR is set"]
    fn sheet() {
        use tiny_skia::{Pixmap, PixmapPaint, Transform};
        let mut states = Vec::new();
        for frames in [60, 200, 1_400] {
            let mut session = GameSession::start(GameId::CatchDrops, &harness::setup(11));
            for _ in 0..frames {
                session.update(&frame(1.0 / 60.0, Vec::new(), 1.0));
            }
            states.push(session);
        }
        let (w, h) = states[0].game.area().size;
        let mut out = Pixmap::new(w as u32 * 3 + 48, h as u32 + 24).expect("sheet size");
        out.fill(tiny_skia::Color::from_rgba8(232, 236, 242, 255));
        let mut fonts = Fonts::new();
        for (i, session) in states.iter().enumerate() {
            let mut one = Pixmap::new(w as u32, h as u32).expect("area size");
            session.draw(&mut one.as_mut(), 1.0, &mut fonts);
            out.draw_pixmap(12 + i as i32 * (w as i32 + 12), 12, one.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        crate::render::save_png_sheet(&out, "minigame_session").expect("sheet written");
    }
}
