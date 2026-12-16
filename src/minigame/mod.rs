//! Minigames: pure game logic behind the tray's "Chơi với Giọt" submenu. A game owns a bounded play area drawn on `LayerId::Game`,
//! never full screen; Giọt stands beside it as the commentator. Games run in layer-local px (origin = the area's top-left), see only the
//! `GameInput` built from the frame, and never touch `Memory`: the session reports a `GameEnd` and `Memory::record_game` records it.
//! Contract: docs/arch/architecture.md § Minigames.

pub mod bubble_pop;
pub mod catch_drops;
pub mod cup_shuffle;
pub mod fishing;
pub mod keepy_uppy;
pub mod memory_drops;
pub mod quiz_run;
pub mod reflex;
pub mod rock_paper_scissors;
pub mod whack_tra_sua;
pub mod session;

use crate::character::expression::{Expression, Particle};
use crate::character::Pose;
use crate::dialogue::Ctx;
use crate::frame::{FrameInput, LayerId, MouseKind};
use crate::geom::{PointF, RectF};
use crate::quiz::Question;
use crate::render::text::{Face, Fonts, TextStyle};
use crate::render::{circle, ellipse, fill, rgba, rounded_rect, stroke};
use serde::{Deserialize, Serialize};
use tiny_skia::{Color, PathBuilder, PixmapMut, Transform};

/// Closed list of games; the serde and menu id is `as_str`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameId {
    CatchDrops,
    BubblePop,
    WhackTraSua,
    KeepyUppy,
    MemoryDrops,
    RockPaperScissors,
    CupShuffle,
    Reflex,
    Fishing,
    QuizRun,
}

impl GameId {
    pub const ALL: [GameId; 10] = [GameId::CatchDrops, GameId::BubblePop, GameId::WhackTraSua, GameId::KeepyUppy, GameId::MemoryDrops, GameId::RockPaperScissors, GameId::CupShuffle, GameId::Reflex, GameId::Fishing, GameId::QuizRun];

    /// Position in `ALL` (the tray menu id offset).
    pub fn index(self) -> usize {
        GameId::ALL.iter().position(|g| *g == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> Option<GameId> {
        GameId::ALL.get(i).copied()
    }

    /// The serde name, used in `memory.toml`, the `game` dialogue filter and `--demo-game <id>`.
    pub fn as_str(self) -> &'static str {
        match self {
            GameId::CatchDrops => "catch_drops",
            GameId::BubblePop => "bubble_pop",
            GameId::WhackTraSua => "whack_tra_sua",
            GameId::KeepyUppy => "keepy_uppy",
            GameId::MemoryDrops => "memory_drops",
            GameId::RockPaperScissors => "rock_paper_scissors",
            GameId::CupShuffle => "cup_shuffle",
            GameId::Reflex => "reflex",
            GameId::Fishing => "fishing",
            GameId::QuizRun => "quiz_run",
        }
    }

    pub fn parse(s: &str) -> Option<GameId> {
        GameId::ALL.into_iter().find(|g| g.as_str() == s)
    }

    /// The menu label.
    pub fn name_vi(self) -> &'static str {
        match self {
            GameId::CatchDrops => "Hứng nước",
            GameId::BubblePop => "Bắn bong bóng",
            GameId::WhackTraSua => "Đập Trà Sữa",
            GameId::KeepyUppy => "Tâng Giọt",
            GameId::MemoryDrops => "Trí nhớ giọt nước",
            GameId::RockPaperScissors => "Oẳn tù tì",
            GameId::CupShuffle => "Đoán ly",
            GameId::Reflex => "Phản xạ",
            GameId::Fishing => "Câu cá",
            GameId::QuizRun => "Đố vui liên hoàn",
        }
    }

    /// Lowest relationship level at which the tray offers it: `QuizRun` 2, the others 1.
    pub fn min_level(self) -> u8 {
        match self {
            GameId::QuizRun => 2,
            _ => 1,
        }
    }

    /// Seconds a game lasts at most (the HUD countdown; every game is 20-60 s).
    pub fn duration_s(self) -> u32 {
        match self {
            GameId::CatchDrops => 45,
            GameId::BubblePop => 40,
            GameId::WhackTraSua => 30,
            GameId::KeepyUppy => 45,
            GameId::MemoryDrops => 60,
            GameId::RockPaperScissors => 30,
            GameId::CupShuffle => 45,
            GameId::Reflex => 30,
            GameId::Fishing => 45,
            GameId::QuizRun => 60,
        }
    }
}

/// Where the glue puts the play area on the stage monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// In the work-area interior, centered near the cursor and clamped inside the work area.
    Interior,
    /// Flush against the taskbar side of the work area (the whack-a-mole row).
    TaskbarEdge,
}

/// The bounded play area: logical size (never above `GAME_AREA_MAX_LOGICAL` per edge) and where it sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayArea {
    pub size: (f32, f32),
    pub placement: Placement,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// A click on the game layer, in layer-local px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    pub pos: PointF,
    pub button: Button,
}

/// What a game sees of the frame: layer-local px, physical.
#[derive(Clone, Debug, PartialEq)]
pub struct GameInput {
    pub dt: f32,
    pub mono_ms: u64,
    /// Cursor relative to the area's top-left; may lie outside the area.
    pub cursor: PointF,
    pub cursor_inside: bool,
    pub left_down: bool,
    /// Button presses (not releases) on `LayerId::Game` this frame, in arrival order.
    pub clicks: Vec<Click>,
    /// Wheel notches over the game layer this frame (unused by the shipped games; kept so a game can read it).
    pub wheel: i32,
    /// Physical px per logical px.
    pub scale: f32,
}

impl GameInput {
    /// Left-button presses in logical px.
    pub(crate) fn left_clicks(&self) -> impl Iterator<Item = PointF> + '_ {
        self.clicks.iter().filter(|c| c.button == Button::Left).map(|c| to_logical(c.pos, self.scale))
    }

    /// The cursor in logical px.
    pub(crate) fn cursor_logical(&self) -> PointF {
        to_logical(self.cursor, self.scale)
    }

    /// Builds the input from the shell's frame: `area` is the layer's screen rect, mouse events on other layers are ignored.
    pub fn from_frame(frame: &FrameInput, area: RectF, scale: f32) -> GameInput {
        let local = |p: PointF| PointF::new(p.x - area.left, p.y - area.top);
        let mut clicks = Vec::new();
        let mut wheel = 0;
        for ev in frame.mouse.iter().filter(|e| e.layer == LayerId::Game) {
            match ev.kind {
                MouseKind::LeftDown => clicks.push(Click { pos: local(ev.pos), button: Button::Left }),
                MouseKind::RightDown => clicks.push(Click { pos: local(ev.pos), button: Button::Right }),
                MouseKind::Wheel(n) => wheel += i32::from(n),
                _ => {}
            }
        }
        GameInput {
            dt: frame.dt,
            mono_ms: frame.mono_ms,
            cursor: local(frame.cursor),
            cursor_inside: area.contains(frame.cursor),
            left_down: frame.left_down,
            clicks,
            wheel,
            scale,
        }
    }
}

/// Moments Giọt reacts to; each maps to a dialogue ctx (`GameCue::ctx`) filtered by the game's `game` tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameCue {
    /// The countdown ended: "go".
    Intro,
    /// A point, a combo, a right answer.
    Cheer,
    /// A miss, a wrong pick, a penalty.
    Miss,
    Win,
    Lose,
    /// The score beat the stored best (decided by the session from `GameSetup::best`).
    Best,
    Quit,
}

impl GameCue {
    pub fn ctx(self) -> Ctx {
        match self {
            GameCue::Intro => Ctx::GameIntro,
            GameCue::Cheer => Ctx::GameCheer,
            GameCue::Miss => Ctx::GameMiss,
            GameCue::Win => Ctx::GameWin,
            GameCue::Lose => Ctx::GameLose,
            GameCue::Best => Ctx::GameBest,
            GameCue::Quit => Ctx::GameQuit,
        }
    }
}

/// How Giọt, the commentator, stands this frame (she is drawn by the show beside the area, never inside it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Commentary {
    pub pose: Pose,
    pub expr: Option<Expression>,
    /// A one-shot burst at her head, stamped by the show when it changes.
    pub burst: Option<Particle>,
}

impl Commentary {
    pub const IDLE: Commentary = Commentary { pose: Pose::Stand, expr: None, burst: None };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameResult {
    Won,
    Lost,
    /// Score games with no win condition.
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameStatus {
    Playing,
    Over(GameResult),
}

/// Everything a game needs to start.
#[derive(Clone, Debug)]
pub struct GameSetup {
    pub level: u8,
    pub seed: u64,
    /// Physical px per logical px.
    pub scale: f32,
    /// Stored best score of this game (0 = none), for the `Best` cue.
    pub best: u32,
    /// Questions for `QuizRun` (the world picks up to 5 with `Quiz::pick` for the level); empty for every other game.
    pub quiz: Vec<Question>,
}

pub trait Minigame {
    fn id(&self) -> GameId;

    fn area(&self) -> PlayArea;

    /// Advances `input.dt`, consumes `input.clicks`; returns the cues for this frame. Never reads a clock.
    fn update(&mut self, input: &GameInput) -> Vec<GameCue>;

    fn status(&self) -> GameStatus;

    /// The score so far (the final one once `status` is `Over`).
    fn score(&self) -> u32;

    /// Draws into the area's pixmap (layer-local px, transparent background; the session draws the frame, score and [Thôi]).
    fn draw(&self, pm: &mut PixmapMut<'_>, scale: f32, fonts: &mut Fonts);

    fn commentary(&self) -> Commentary;

    /// Seconds left for the HUD; `None` for untimed games.
    fn time_left_s(&self) -> Option<f32> {
        None
    }
}

/// Builds the game; the registry the session and the demo flags use.
pub fn create(id: GameId, setup: &GameSetup) -> Box<dyn Minigame> {
    match id {
        GameId::CatchDrops => Box::new(catch_drops::CatchDrops::new(setup)),
        GameId::BubblePop => Box::new(bubble_pop::BubblePop::new(setup)),
        GameId::WhackTraSua => Box::new(whack_tra_sua::WhackTraSua::new(setup)),
        GameId::KeepyUppy => Box::new(keepy_uppy::KeepyUppy::new(setup)),
        GameId::MemoryDrops => Box::new(memory_drops::MemoryDrops::new(setup)),
        GameId::RockPaperScissors => Box::new(rock_paper_scissors::RockPaperScissors::new(setup)),
        GameId::CupShuffle => Box::new(cup_shuffle::CupShuffle::new(setup)),
        GameId::Reflex => Box::new(reflex::Reflex::new(setup)),
        GameId::Fishing => Box::new(fishing::Fishing::new(setup)),
        GameId::QuizRun => Box::new(quiz_run::QuizRun::new(setup)),
    }
}

/// Simulation step shared by every game: games advance in fixed steps of simulated time so a run does not depend on the frame rate.
pub(crate) const STEPS_PER_S: u32 = 120;
pub(crate) const STEP_S: f32 = 1.0 / STEPS_PER_S as f32;
/// The band at the top of every area that the session's chrome (score, time bar, [Thôi]) owns, in logical px.
pub(crate) const HUD_H: f32 = 34.0;

/// Turns frame `dt`s into whole `STEP_S` steps, carrying the remainder.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct StepClock {
    total_s: f64,
    done: u64,
}

impl StepClock {
    pub(crate) fn steps(&mut self, dt: f32) -> u32 {
        self.total_s += f64::from(dt.clamp(0.0, 0.25));
        let due = (self.total_s * f64::from(STEPS_PER_S) + 1e-4).floor() as u64;
        let steps = due.saturating_sub(self.done);
        self.done = due;
        steps as u32
    }
}

/// A click or the cursor in the area's logical px.
pub(crate) fn to_logical(p: PointF, scale: f32) -> PointF {
    PointF::new(p.x / scale, p.y / scale)
}

/// The cue a game gives when it ends: a score game with no points reads as a loss.
pub(crate) fn end_cue(result: GameResult, score: u32) -> GameCue {
    match result {
        GameResult::Won => GameCue::Win,
        GameResult::Lost => GameCue::Lose,
        GameResult::Finished if score > 0 => GameCue::Win,
        GameResult::Finished => GameCue::Lose,
    }
}

pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// How long a cheer or a wince shows on Giọt, in simulated seconds.
const MOOD_S: f32 = 1.0;

/// The state every game shares: seeded rng, fixed-step clock, simulated time, score, status, the cues of the frame and Giọt's mood.
pub(crate) struct Core {
    pub(crate) rng: fastrand::Rng,
    clock: StepClock,
    pub(crate) t: f32,
    pub(crate) score: u32,
    pub(crate) status: GameStatus,
    cues: Vec<GameCue>,
    cheer_until: f32,
    wince_until: f32,
}

impl Core {
    pub(crate) fn new(seed: u64) -> Core {
        Core { rng: fastrand::Rng::with_seed(seed), clock: StepClock::default(), t: 0.0, score: 0, status: GameStatus::Playing, cues: Vec::new(), cheer_until: 0.0, wince_until: 0.0 }
    }

    pub(crate) fn playing(&self) -> bool {
        self.status == GameStatus::Playing
    }

    pub(crate) fn steps(&mut self, dt: f32) -> u32 {
        self.clock.steps(dt)
    }

    pub(crate) fn cheer(&mut self) {
        self.cues.push(GameCue::Cheer);
        self.cheer_until = self.t + MOOD_S;
    }

    pub(crate) fn miss(&mut self) {
        self.cues.push(GameCue::Miss);
        self.wince_until = self.t + MOOD_S;
    }

    pub(crate) fn add(&mut self, points: u32) {
        self.score = self.score.saturating_add(points);
    }

    pub(crate) fn sub(&mut self, points: u32) {
        self.score = self.score.saturating_sub(points);
    }

    pub(crate) fn finish(&mut self, result: GameResult) {
        self.status = GameStatus::Over(result);
        self.cues.push(end_cue(result, self.score));
        match end_cue(result, self.score) {
            GameCue::Win => self.cheer_until = self.t + MOOD_S,
            _ => self.wince_until = self.t + MOOD_S,
        }
    }

    pub(crate) fn take_cues(&mut self) -> Vec<GameCue> {
        std::mem::take(&mut self.cues)
    }

    /// Seconds left of a game that lasts `duration_s`.
    pub(crate) fn time_left(&self, duration_s: f32) -> f32 {
        (duration_s - self.t).max(0.0)
    }

    pub(crate) fn commentary(&self) -> Commentary {
        if self.t < self.cheer_until {
            Commentary { pose: Pose::Cheer { phase: (self.t * 1.5).fract() }, expr: Some(Expression::Elated), burst: Some(Particle::Sparkle) }
        } else if self.t < self.wince_until {
            Commentary { pose: Pose::Stand, expr: Some(Expression::Startled), burst: Some(Particle::Sweat) }
        } else {
            Commentary::IDLE
        }
    }
}

/// Palette by role (the games share one look).
pub(crate) mod palette {
    use super::{rgba, Color};

    pub(crate) fn water() -> Color {
        rgba(88, 178, 240, 255)
    }
    pub(crate) fn water_deep() -> Color {
        rgba(52, 128, 205, 255)
    }
    pub(crate) fn highlight() -> Color {
        rgba(255, 255, 255, 190)
    }
    pub(crate) fn gold() -> Color {
        rgba(255, 200, 60, 255)
    }
    pub(crate) fn tea() -> Color {
        rgba(150, 98, 62, 255)
    }
    pub(crate) fn cream() -> Color {
        rgba(247, 232, 208, 255)
    }
    pub(crate) fn good() -> Color {
        rgba(96, 190, 120, 255)
    }
    pub(crate) fn bad() -> Color {
        rgba(236, 100, 100, 255)
    }
    pub(crate) fn pink() -> Color {
        rgba(244, 142, 190, 255)
    }
    pub(crate) fn ink() -> Color {
        rgba(40, 56, 84, 255)
    }
    pub(crate) fn paper() -> Color {
        rgba(255, 255, 255, 235)
    }
    pub(crate) fn shade() -> Color {
        rgba(30, 50, 90, 60)
    }
}

pub(crate) fn scaled(scale: f32) -> Transform {
    Transform::from_scale(scale, scale)
}

/// A teardrop centered at `c` with body radius `r` (logical px), filled as one path so a translucent color does not double up.
pub(crate) fn draw_drop(pm: &mut PixmapMut<'_>, scale: f32, c: PointF, r: f32, body: Color) {
    const ARC: f32 = 0.5523;
    let ts = scaled(scale);
    let (cx, cy) = (c.x, c.y + r * 0.15);
    let top = c.y - r * 1.7;
    let mut drop = PathBuilder::new();
    drop.move_to(cx, top);
    drop.cubic_to(cx + 0.15 * r, top + 0.9 * r, cx + r, cy - 0.7 * r, cx + r, cy);
    drop.cubic_to(cx + r, cy + ARC * r, cx + ARC * r, cy + r, cx, cy + r);
    drop.cubic_to(cx - ARC * r, cy + r, cx - r, cy + ARC * r, cx - r, cy);
    drop.cubic_to(cx - r, cy - 0.7 * r, cx - 0.15 * r, top + 0.9 * r, cx, top);
    drop.close();
    if let Some(path) = drop.finish() {
        fill(pm, &path, body, ts);
    }
    if let Some(shine) = ellipse(c.x - r * 0.38, c.y + r * 0.0, r * 0.2, r * 0.34) {
        fill(pm, &shine, palette::highlight(), ts);
    }
}

/// How a text is set: face, logical font size and color.
#[derive(Clone, Copy)]
pub(crate) struct Ink {
    pub(crate) face: Face,
    pub(crate) px: f32,
    pub(crate) color: Color,
}

/// Text centered on `at` (logical px).
pub(crate) fn draw_text(pm: &mut PixmapMut<'_>, fonts: &mut Fonts, scale: f32, ink: Ink, text: &str, at: PointF) {
    let physical = ink.px * scale;
    let width = fonts.measure(ink.face, physical, text);
    let top = at.y * scale - fonts.line_height(ink.face, physical) * 0.5;
    let origin = PointF::new(at.x * scale - width * 0.5, top + fonts.ascent(ink.face, physical));
    fonts.draw(pm, &TextStyle { face: ink.face, px: physical, color: ink.color }, text, origin);
}

/// A rounded button with a centered bold label (logical px).
pub(crate) fn draw_button(pm: &mut PixmapMut<'_>, fonts: &mut Fonts, scale: f32, rect: RectF, label: &str, color: Color) {
    let ts = scaled(scale);
    if let Some(path) = rounded_rect(&rect.translate(0.0, 2.0), rect.height() * 0.5) {
        fill(pm, &path, palette::shade(), ts);
    }
    if let Some(path) = rounded_rect(&rect, rect.height() * 0.5) {
        fill(pm, &path, color, ts);
        stroke(pm, &path, palette::paper(), 1.5, ts);
    }
    draw_text(pm, fonts, scale, Ink { face: Face::UiBold, px: rect.height() * 0.5, color: palette::paper() }, label, rect.center());
}

/// A soft ring (ripple, pop) of logical radius `r`.
pub(crate) fn draw_ring(pm: &mut PixmapMut<'_>, scale: f32, c: PointF, r: f32, width: f32, color: Color) {
    if let Some(ring) = circle(c.x, c.y, r.max(0.5)) {
        stroke(pm, &ring, color, width, scaled(scale));
    }
}

#[cfg(test)]
pub(crate) mod harness {
    //! Scripted runs shared by the game tests: a bot sees the game before each frame and answers with clicks (logical px).

    use super::*;
    use crate::render::save_png_sheet;
    use tiny_skia::{Pixmap, PixmapPaint};

    #[derive(Default)]
    pub(crate) struct Moves {
        pub(crate) cursor: Option<PointF>,
        pub(crate) clicks: Vec<PointF>,
    }

    #[derive(Debug)]
    pub(crate) struct Outcome {
        pub(crate) score: u32,
        pub(crate) status: GameStatus,
        pub(crate) seconds: f32,
        pub(crate) cues: Vec<GameCue>,
    }

    impl Outcome {
        pub(crate) fn count(&self, cue: GameCue) -> usize {
            self.cues.iter().filter(|c| **c == cue).count()
        }
    }

    pub(crate) fn setup(seed: u64) -> GameSetup {
        GameSetup { level: 2, seed, scale: 1.0, best: 0, quiz: Vec::new() }
    }

    /// A frame at scale 1 with the cursor at `cursor` and left clicks at `clicks`.
    pub(crate) fn input(dt: f32, mono_ms: u64, cursor: PointF, clicks: &[PointF]) -> GameInput {
        GameInput { dt, mono_ms, cursor, cursor_inside: true, left_down: false, clicks: clicks.iter().map(|pos| Click { pos: *pos, button: Button::Left }).collect(), wheel: 0, scale: 1.0 }
    }

    /// Idles `game` for `seconds` in 60 fps frames and returns the cues.
    pub(crate) fn advance(game: &mut dyn Minigame, seconds: f32) -> Vec<GameCue> {
        let frames = (seconds * 60.0).ceil() as u32;
        (0..frames).flat_map(|_| game.update(&input(1.0 / 60.0, 0, PointF::default(), &[]))).collect()
    }

    /// Runs `bot` against `game` at `fps` and `scale` until it ends or `max_s` passes; `bot(game, seconds)` returns this frame's input in logical px.
    pub(crate) fn run<G: Minigame>(game: &mut G, fps: u32, scale: f32, max_s: f32, mut bot: impl FnMut(&G, f32) -> Moves) -> Outcome {
        let dt = 1.0 / fps as f32;
        let mut cursor = PointF::new(0.0, 0.0);
        let mut cues = Vec::new();
        let mut frame = 0u64;
        while game.status() == GameStatus::Playing && (frame as f32) * dt < max_s {
            let seconds = frame as f32 * dt;
            let moves = bot(game, seconds);
            if let Some(c) = moves.cursor {
                cursor = c;
            }
            let at = |p: PointF| PointF::new(p.x * scale, p.y * scale);
            let input = GameInput {
                dt,
                mono_ms: (f64::from(seconds) * 1000.0).round() as u64,
                cursor: at(cursor),
                cursor_inside: true,
                left_down: false,
                clicks: moves.clicks.iter().map(|p| Click { pos: at(*p), button: Button::Left }).collect(),
                wheel: 0,
                scale,
            };
            cues.extend(game.update(&input));
            frame += 1;
        }
        Outcome { score: game.score(), status: game.status(), seconds: frame as f32 * dt, cues }
    }

    /// Same run at 30 and 100 fps: the outcomes must be equal.
    pub(crate) fn same_at_both_rates<G: Minigame>(make: impl Fn() -> G, scale: f32, max_s: f32, bot: impl Fn(&G, f32) -> Moves) -> Outcome {
        let slow = run(&mut make(), 30, scale, max_s, &bot);
        let fast = run(&mut make(), 100, scale, max_s, &bot);
        assert_eq!((slow.score, slow.status, &slow.cues), (fast.score, fast.status, &fast.cues), "30 fps {slow:?} against 100 fps {fast:?}");
        fast
    }

    /// Review sheet of three states side by side on a light backdrop (`GIOT_SHEET_DIR`); a no-op without the variable.
    pub(crate) fn sheet(name: &str, states: &[&dyn Minigame], scale: f32) {
        let area = states[0].area().size;
        let (w, h) = ((area.0 * scale).ceil() as u32, (area.1 * scale).ceil() as u32);
        let gap = (12.0 * scale) as u32;
        let mut out = Pixmap::new(w * states.len() as u32 + gap * (states.len() as u32 + 1), h + gap * 2).expect("sheet size");
        out.fill(Color::from_rgba8(232, 236, 242, 255));
        let mut fonts = Fonts::new();
        for (i, game) in states.iter().enumerate() {
            let mut one = Pixmap::new(w, h).expect("area size");
            game.draw(&mut one.as_mut(), scale, &mut fonts);
            out.draw_pixmap((gap + i as u32 * (w + gap)) as i32, gap as i32, one.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        save_png_sheet(&out, name).expect("sheet written");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_stay_in_menu_range() {
        for (i, g) in GameId::ALL.into_iter().enumerate() {
            assert_eq!(GameId::parse(g.as_str()), Some(g));
            assert_eq!(GameId::from_index(g.index()), Some(g));
            assert_eq!(g.index(), i);
            assert!((20..=60).contains(&g.duration_s()), "{g:?}");
            assert!(!g.name_vi().is_empty());
        }
        assert_eq!(GameId::from_index(GameId::ALL.len()), None);
    }

    #[test]
    fn clicks_are_translated_into_the_area() {
        use crate::frame::MouseEvent;
        use crate::time::{Date, LocalDateTime, TimeOfDay};
        let frame = FrameInput {
            now: LocalDateTime::new(Date::new(2027, 3, 1).unwrap(), TimeOfDay::hm(9, 0), 0),
            mono_ms: 10,
            dt: 0.016,
            cursor: PointF::new(150.0, 260.0),
            double_click_ms: 0,
            left_down: false,
            mouse: vec![
                MouseEvent { layer: LayerId::Game, kind: MouseKind::LeftDown, pos: PointF::new(120.0, 240.0), t_ms: 9 },
                MouseEvent { layer: LayerId::Giot, kind: MouseKind::LeftDown, pos: PointF::new(0.0, 0.0), t_ms: 9 },
                MouseEvent { layer: LayerId::Game, kind: MouseKind::Wheel(-2), pos: PointF::new(120.0, 240.0), t_ms: 9 },
            ],
            monitors: Vec::new(),
            foreground: None,
            windows: None,
            tracked: None,
            app: None,
            fullscreen: false,
        };
        let input = GameInput::from_frame(&frame, RectF::new(100.0, 200.0, 600.0, 600.0), 1.0);
        assert_eq!(input.clicks, vec![Click { pos: PointF::new(20.0, 40.0), button: Button::Left }]);
        assert_eq!(input.wheel, -2);
        assert_eq!(input.cursor, PointF::new(50.0, 60.0));
        assert!(input.cursor_inside);
    }
}
