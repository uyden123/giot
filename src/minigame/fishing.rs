//! Câu cá: Giọt's rod floats a bobber; at random moments it dips for 0.6 s and a left click then hooks a fish (small +1, big +3); a click while it floats scares the fish away (nothing). Timed; score = points.
//! Duration `DURATION_S`; the area, drawing and rules live here only (no other module reads this game's state).

use super::{draw_ring, lerp, palette, scaled, Commentary, Core, GameCue, GameId, GameInput, GameResult, GameSetup, GameStatus, Minigame, Placement, PlayArea, STEP_S};
use crate::character::Pose;
use crate::geom::{PointF, RectF};
use crate::render::text::Fonts;
use crate::render::{circle, ellipse, fill, rgba, rounded_rect, stroke};
use tiny_skia::{PathBuilder, PixmapMut};

pub const DURATION_S: f32 = 45.0;

const SIZE: (f32, f32) = (440.0, 360.0);
const WATER_Y: f32 = 150.0;
const ROD_TIP: PointF = PointF::new(28.0, 64.0);
const BOBBER_X: f32 = 300.0;
const BOBBER_R: f32 = 9.0;
const DIP_PX: f32 = 14.0;
const WAIT_MIN_S: f32 = 1.5;
const WAIT_SPAN_S: f32 = 3.0;
const DIP_S: f32 = 0.6;
const BIG_FISH_CHANCE: f32 = 0.3;
const SMALL_POINTS: u32 = 1;
const BIG_POINTS: u32 = 3;
const CATCH_FX_S: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Floating; the fish bites at `bite_at_s`, unless a click scared it.
    Floating { bite_at_s: f32, big: bool, scared: bool },
    /// The bobber is down until `until_s`; `hooked` once a click caught it.
    Dipping { until_s: f32, big: bool, hooked: bool },
}

pub struct Fishing {
    core: Core,
    phase: Phase,
    /// The last catch: when and whether it was big, for the jump animation.
    caught: Option<(f32, bool)>,
}

impl Fishing {
    pub fn new(setup: &GameSetup) -> Fishing {
        let mut core = Core::new(setup.seed);
        let phase = Self::next_floating(&mut core, 0.0);
        Fishing { core, phase, caught: None }
    }

    /// Wait and fish size are drawn together at the start of every cycle so the schedule never depends on the clicks.
    fn next_floating(core: &mut Core, now_s: f32) -> Phase {
        let bite_at_s = now_s + WAIT_MIN_S + WAIT_SPAN_S * core.rng.f32();
        Phase::Floating { bite_at_s, big: core.rng.f32() < BIG_FISH_CHANCE, scared: false }
    }

    fn click(&mut self) {
        match self.phase {
            Phase::Floating { bite_at_s, big, scared: false } => {
                self.phase = Phase::Floating { bite_at_s, big, scared: true };
                self.core.miss();
            }
            Phase::Dipping { until_s, big, hooked: false } => {
                self.phase = Phase::Dipping { until_s, big, hooked: true };
                self.core.add(if big { BIG_POINTS } else { SMALL_POINTS });
                self.caught = Some((self.core.t, big));
                self.core.cheer();
            }
            Phase::Floating { scared: true, .. } | Phase::Dipping { hooked: true, .. } => {}
        }
    }

    fn step(&mut self) {
        self.core.t += STEP_S;
        let t = self.core.t;
        match self.phase {
            Phase::Floating { bite_at_s, big, scared } if t >= bite_at_s => {
                self.phase = if scared { Self::next_floating(&mut self.core, t) } else { Phase::Dipping { until_s: t + DIP_S, big, hooked: false } };
            }
            Phase::Dipping { until_s, hooked, .. } if t >= until_s => {
                if !hooked {
                    self.core.miss();
                }
                self.phase = Self::next_floating(&mut self.core, t);
            }
            _ => {}
        }
        if t >= DURATION_S && self.core.playing() {
            self.core.finish(GameResult::Finished);
        }
    }

    /// 0 floating .. 1 fully dipped.
    fn dip(&self) -> f32 {
        match self.phase {
            Phase::Dipping { until_s, hooked: false, .. } => {
                let age = DIP_S - (until_s - self.core.t);
                (age / 0.1).min((DIP_S - age) / 0.1).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }
}

impl Minigame for Fishing {
    fn id(&self) -> GameId {
        GameId::Fishing
    }

    fn area(&self) -> PlayArea {
        PlayArea { size: SIZE, placement: Placement::Interior }
    }

    fn update(&mut self, input: &GameInput) -> Vec<GameCue> {
        if !self.core.playing() {
            return Vec::new();
        }
        for _ in input.left_clicks() {
            self.click();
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
        if let Some(pond) = rounded_rect(&RectF::new(8.0, WATER_Y, SIZE.0 - 8.0, SIZE.1 - 8.0), 16.0) {
            fill(pm, &pond, rgba(88, 178, 240, 120), ts);
            stroke(pm, &pond, rgba(52, 128, 205, 200), 2.0, ts);
        }
        let bobber = PointF::new(BOBBER_X, WATER_Y + DIP_PX * self.dip());
        let mut line = PathBuilder::new();
        line.move_to(ROD_TIP.x, ROD_TIP.y);
        line.quad_to((ROD_TIP.x + bobber.x) * 0.5, ROD_TIP.y - 14.0, bobber.x, bobber.y - BOBBER_R);
        if let Some(path) = line.finish() {
            stroke(pm, &path, rgba(40, 56, 84, 200), 1.2, ts);
        }
        let ripple_phase = (self.core.t * 0.8).fract();
        draw_ring(pm, scale, PointF::new(BOBBER_X, WATER_Y + 2.0), 8.0 + 18.0 * ripple_phase, 1.5, rgba(255, 255, 255, (150.0 * (1.0 - ripple_phase)) as u8));
        if let Some(float) = circle(bobber.x, bobber.y, BOBBER_R) {
            fill(pm, &float, palette::bad(), ts);
        }
        if let Some(cap) = circle(bobber.x, bobber.y - BOBBER_R * 0.45, BOBBER_R * 0.55) {
            fill(pm, &cap, palette::paper(), ts);
        }
        if let Phase::Dipping { hooked: false, .. } = self.phase {
            draw_ring(pm, scale, PointF::new(BOBBER_X, WATER_Y + 4.0), 16.0 + 10.0 * self.dip(), 2.5, rgba(255, 255, 255, 220));
        }
        if let Some((at, big)) = self.caught.filter(|(at, _)| self.core.t - at < CATCH_FX_S) {
            let k = (self.core.t - at) / CATCH_FX_S;
            let arc = (k * std::f32::consts::PI).sin();
            draw_fish(pm, scale, PointF::new(lerp(BOBBER_X, 120.0, k), WATER_Y - 70.0 * arc), if big { 1.5 } else { 1.0 }, big);
        }
    }

    fn commentary(&self) -> Commentary {
        let mood = self.core.commentary();
        if mood != Commentary::IDLE {
            return mood;
        }
        let phase = match self.phase {
            Phase::Floating { .. } => (self.core.t * 0.25).fract() * 0.6,
            Phase::Dipping { until_s, .. } => 0.75 + 0.25 * (1.0 - (until_s - self.core.t) / DIP_S).clamp(0.0, 1.0),
        };
        Commentary { pose: Pose::Fish { phase }, expr: None, burst: None }
    }

    fn time_left_s(&self) -> Option<f32> {
        Some(self.core.time_left(DURATION_S))
    }
}

fn draw_fish(pm: &mut PixmapMut<'_>, scale: f32, c: PointF, size: f32, big: bool) {
    let ts = scaled(scale);
    let body_color = if big { palette::gold() } else { rgba(255, 140, 90, 255) };
    if let Some(body) = ellipse(c.x, c.y, 17.0 * size, 9.0 * size) {
        fill(pm, &body, body_color, ts);
    }
    let mut tail = PathBuilder::new();
    tail.move_to(c.x + 14.0 * size, c.y);
    tail.line_to(c.x + 27.0 * size, c.y - 9.0 * size);
    tail.line_to(c.x + 27.0 * size, c.y + 9.0 * size);
    tail.close();
    if let Some(path) = tail.finish() {
        fill(pm, &path, body_color, ts);
    }
    if let Some(eye) = circle(c.x - 9.0 * size, c.y - 2.0 * size, 1.8 * size) {
        fill(pm, &eye, palette::ink(), ts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minigame::harness::{self, Moves};

    fn click() -> Vec<PointF> {
        vec![PointF::new(BOBBER_X, WATER_Y + 40.0)]
    }

    /// Hooks every bite as soon as the bobber dips.
    fn hook_bites(game: &Fishing, _t: f32) -> Moves {
        Moves { cursor: None, clicks: if matches!(game.phase, Phase::Dipping { hooked: false, .. }) { click() } else { Vec::new() } }
    }

    #[test]
    fn hooking_every_bite_scores_the_same_at_30_and_100_fps_and_at_150_percent() {
        let make = || Fishing::new(&harness::setup(12));
        let out = harness::same_at_both_rates(make, 1.0, 60.0, hook_bites);
        assert_eq!(out.status, GameStatus::Over(GameResult::Finished));
        assert!((out.seconds - DURATION_S).abs() < 0.1);
        assert!(out.score >= 10, "{out:?}");
        assert_eq!(out.count(GameCue::Miss), 0);
        assert_eq!(harness::same_at_both_rates(make, 1.5, 60.0, hook_bites).score, out.score);
    }

    #[test]
    fn clicking_while_it_floats_scares_the_fish_and_never_scores() {
        let spam = |_: &Fishing, _: f32| Moves { cursor: None, clicks: click() };
        let out = harness::same_at_both_rates(|| Fishing::new(&harness::setup(12)), 1.0, 60.0, spam);
        assert_eq!(out.score, 0);
        assert!(out.count(GameCue::Miss) > 0);
        let idle = harness::run(&mut Fishing::new(&harness::setup(12)), 60, 1.0, 60.0, |_, _| Moves::default());
        assert_eq!(idle.score, 0);
        assert!(idle.count(GameCue::Miss) >= 5, "every bite that passes is a miss");
    }

    #[test]
    fn a_catch_is_one_or_three_points_and_only_the_first_click_of_a_bite_counts() {
        let mut game = Fishing::new(&harness::setup(12));
        game.phase = Phase::Dipping { until_s: game.core.t + DIP_S, big: true, hooked: false };
        let cues = game.update(&harness::input(0.0, 0, PointF::default(), &[click()[0], click()[0]]));
        assert_eq!((game.score(), cues), (BIG_POINTS, vec![GameCue::Cheer]));
        game.phase = Phase::Dipping { until_s: game.core.t + DIP_S, big: false, hooked: false };
        game.update(&harness::input(0.0, 0, PointF::default(), &click()));
        assert_eq!(game.score(), BIG_POINTS + SMALL_POINTS);
    }

    #[test]
    #[ignore = "writes review sheets when GIOT_SHEET_DIR is set"]
    fn sheet() {
        let mut floating = Fishing::new(&harness::setup(12));
        harness::advance(&mut floating, 0.5);
        let mut dipping = Fishing::new(&harness::setup(12));
        while !matches!(dipping.phase, Phase::Dipping { .. }) {
            dipping.update(&harness::input(1.0 / 60.0, 0, PointF::default(), &[]));
        }
        harness::advance(&mut dipping, 0.2);
        let mut caught = Fishing::new(&harness::setup(12));
        while !matches!(caught.phase, Phase::Dipping { .. }) {
            caught.update(&harness::input(1.0 / 60.0, 0, PointF::default(), &[]));
        }
        caught.update(&harness::input(0.0, 0, PointF::default(), &click()));
        harness::advance(&mut caught, 0.3);
        harness::sheet("minigame_fishing", &[&floating, &dipping, &caught], 1.0);
    }
}
