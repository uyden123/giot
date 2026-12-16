//! Performances (docs/arch/architecture.md § Performances): tray "Biểu diễn đi!" and now and then at an ambient slot, Giọt does one of 15 tricks unlocked by level and progress.
//! Pure: a trick is a `Routine` (a list of `Beat`s) and `RoutineRun` plays it frame by frame into a `PerformFrame` the show draws. Poses are in `character::Pose` (the new ones are drawn by `character/giot.rs`),
//! props in `render::props`, bursts in `render::particles`. A performance is silent except an optional `perform_intro` line first and a `perform_end` line after.

use crate::character::expression::{Expression, Particle};
use crate::achievement::Achievement;
use crate::character::{HeldProp, Pose};
use crate::unlock::{Unlock, UnlockFacts};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrickKind {
    Moonwalk,
    MagicTrick,
    JugglingShow,
    BeatboxBubbles,
    Ventriloquism,
    Breakdance,
    Ballet,
    Disco,
    Cartwheels,
    RobotDance,
    TapDance,
    AirGuitar,
    WaterFountain,
    RainDance,
    ShadowPuppets,
}

impl TrickKind {
    pub const ALL: [TrickKind; 15] = [
        TrickKind::Moonwalk,
        TrickKind::MagicTrick,
        TrickKind::JugglingShow,
        TrickKind::BeatboxBubbles,
        TrickKind::Ventriloquism,
        TrickKind::Breakdance,
        TrickKind::Ballet,
        TrickKind::Disco,
        TrickKind::Cartwheels,
        TrickKind::RobotDance,
        TrickKind::TapDance,
        TrickKind::AirGuitar,
        TrickKind::WaterFountain,
        TrickKind::RainDance,
        TrickKind::ShadowPuppets,
    ];

    /// Wire name (serde, dialogue `trick` filter, tray id).
    pub fn as_str(self) -> &'static str {
        match self {
            TrickKind::Moonwalk => "moonwalk",
            TrickKind::MagicTrick => "magic_trick",
            TrickKind::JugglingShow => "juggling_show",
            TrickKind::BeatboxBubbles => "beatbox_bubbles",
            TrickKind::Ventriloquism => "ventriloquism",
            TrickKind::Breakdance => "breakdance",
            TrickKind::Ballet => "ballet",
            TrickKind::Disco => "disco",
            TrickKind::Cartwheels => "cartwheels",
            TrickKind::RobotDance => "robot_dance",
            TrickKind::TapDance => "tap_dance",
            TrickKind::AirGuitar => "air_guitar",
            TrickKind::WaterFountain => "water_fountain",
            TrickKind::RainDance => "rain_dance",
            TrickKind::ShadowPuppets => "shadow_puppets",
        }
    }

    pub fn parse(s: &str) -> Option<TrickKind> {
        TrickKind::ALL.into_iter().find(|t| t.as_str() == s)
    }

    pub fn index(self) -> usize {
        TrickKind::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> Option<TrickKind> {
        TrickKind::ALL.get(i).copied()
    }

    /// The tray label.
    pub fn name_vi(self) -> &'static str {
        match self {
            TrickKind::Moonwalk => "Đi moonwalk",
            TrickKind::MagicTrick => "Ảo thuật",
            TrickKind::JugglingShow => "Tung hứng",
            TrickKind::BeatboxBubbles => "Beatbox bong bóng",
            TrickKind::Ventriloquism => "Nói bụng với cái ly",
            TrickKind::Breakdance => "Nhảy breakdance",
            TrickKind::Ballet => "Múa ba lê",
            TrickKind::Disco => "Nhảy disco",
            TrickKind::Cartwheels => "Lộn vòng",
            TrickKind::RobotDance => "Nhảy robot",
            TrickKind::TapDance => "Nhảy tap",
            TrickKind::AirGuitar => "Đàn guitar gió",
            TrickKind::WaterFountain => "Đài phun nước",
            TrickKind::RainDance => "Múa gọi mưa",
            TrickKind::ShadowPuppets => "Bóng tay",
        }
    }

    /// What unlocks it: the first five at level 1, then level, achievement and progress rules up to the last one at level 4.
    pub fn unlock(self) -> Unlock {
        match self {
            TrickKind::Moonwalk | TrickKind::MagicTrick | TrickKind::JugglingShow | TrickKind::BeatboxBubbles | TrickKind::Ventriloquism => Unlock::Level(1),
            TrickKind::Breakdance => Unlock::Level(2),
            TrickKind::Ballet => Unlock::Streak(3),
            TrickKind::Disco => Unlock::Performances(5),
            TrickKind::Cartwheels => Unlock::Level(3),
            TrickKind::RobotDance => Unlock::GamesPlayed(5),
            TrickKind::TapDance => Unlock::Achievement(Achievement::Streak7),
            TrickKind::AirGuitar => Unlock::QuestsDone(10),
            TrickKind::WaterFountain => Unlock::TotalCups(120),
            TrickKind::RainDance => Unlock::HarvestTotal(3),
            TrickKind::ShadowPuppets => Unlock::Level(4),
        }
    }
}

/// Tricks whose rule holds, in `ALL` order.
pub fn unlocked(facts: &UnlockFacts) -> Vec<TrickKind> {
    TrickKind::ALL.into_iter().filter(|t| t.unlock().met(facts)).collect()
}

/// One step of a routine, played for `ms`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub ms: u32,
    pub pose: Pose,
    pub held: Option<HeldProp>,
    pub expr: Option<Expression>,
    /// Horizontal travel over the beat in logical px, positive = the way Giọt faces (moonwalk goes backward: negative).
    pub travel: f32,
    /// A one-shot burst at the start of the beat.
    pub burst: Option<Particle>,
    /// A scene prop raised for this beat (`render::props::Prop`), by the name the prop table uses.
    pub prop: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Routine {
    pub beats: Vec<Beat>,
}

impl Routine {
    pub fn total_ms(&self) -> u32 {
        self.beats.iter().map(|b| b.ms).sum()
    }
}

impl Beat {
    fn holding(mut self, held: HeldProp) -> Beat {
        self.held = Some(held);
        self
    }

    fn going(mut self, travel: f32) -> Beat {
        self.travel = travel;
        self
    }

    fn bursting(mut self, burst: Particle) -> Beat {
        self.burst = Some(burst);
        self
    }

    fn raising(mut self, prop: &'static str) -> Beat {
        self.prop = Some(prop);
        self
    }
}

fn beat(ms: u32, pose: Pose, expr: Expression) -> Beat {
    Beat { ms, pose, held: None, expr: Some(expr), travel: 0.0, burst: None, prop: None }
}

fn bow(expr: Expression) -> Beat {
    beat(1000, Pose::Bow { phase: 0.0 }, expr)
}

/// The choreography of a trick: 3 to 8 beats, at most `PERFORM_MAX_MS` in total, ending in `Pose::Bow`. Pose phases here are placeholders; `RoutineRun` fills them from the clock.
pub fn routine(kind: TrickKind) -> Routine {
    use Expression::{Blissful, Curious, Determined, Dizzy, Elated, Happy, Laughing, Neutral, Smug, Startled};
    use HeldProp::{Cup, Lantern, MagicWand, TopHat, Umbrella};
    use Particle::{Bubble, Confetti, Droplet, Dust, Exclaim, Heart, Note, Petal, Question, Sparkle, Stars};
    let ph = 0.0;
    let beats = match kind {
        TrickKind::Moonwalk => vec![
            beat(700, Pose::Wave { phase: ph }, Smug),
            beat(2000, Pose::Moonwalk { phase: ph }, Smug).going(-60.0),
            beat(900, Pose::Spin { phase: ph }, Elated).bursting(Sparkle),
            beat(2000, Pose::Moonwalk { phase: ph }, Smug).going(-60.0).bursting(Note),
            beat(900, Pose::Cheer { phase: ph }, Elated).bursting(Sparkle),
            bow(Happy),
        ],
        TrickKind::MagicTrick => vec![
            beat(700, Pose::Stand, Smug).holding(TopHat),
            beat(2200, Pose::Magic { phase: ph }, Determined).holding(MagicWand).bursting(Sparkle).raising("flash"),
            beat(1900, Pose::Magic { phase: ph }, Elated).holding(MagicWand).bursting(Confetti),
            beat(1000, Pose::Cheer { phase: ph }, Elated).holding(TopHat).bursting(Heart),
            bow(Happy).holding(TopHat),
        ],
        TrickKind::JugglingShow => vec![
            beat(800, Pose::Reach { phase: ph }, Curious),
            beat(2600, Pose::Juggle { phase: ph }, Determined).raising("juggle_drops"),
            beat(2400, Pose::Juggle { phase: ph }, Elated).raising("juggle_drops").going(30.0),
            beat(1300, Pose::Backflip { phase: ph }, Laughing).bursting(Droplet),
            bow(Happy),
        ],
        TrickKind::BeatboxBubbles => vec![
            beat(600, Pose::Stand, Smug),
            beat(2400, Pose::Beatbox { phase: ph }, Determined).bursting(Bubble),
            beat(2000, Pose::Beatbox { phase: ph }, Elated).bursting(Bubble),
            beat(1800, Pose::Dance { phase: ph }, Happy).going(30.0).bursting(Note),
            bow(Smug),
        ],
        TrickKind::Ventriloquism => vec![
            beat(700, Pose::Stand, Curious).holding(Cup),
            beat(2400, Pose::Puppet { phase: ph }, Smug).holding(Cup),
            beat(2200, Pose::Puppet { phase: ph }, Startled).holding(Cup).bursting(Exclaim),
            beat(1300, Pose::Giggle { phase: ph }, Laughing).holding(Cup).bursting(Heart),
            bow(Happy).holding(Cup),
        ],
        TrickKind::Breakdance => vec![
            beat(600, Pose::Stand, Determined),
            beat(1500, Pose::Dance { phase: ph }, Determined).bursting(Dust),
            beat(1800, Pose::Spin { phase: ph }, Elated).bursting(Dust),
            beat(1300, Pose::Backflip { phase: ph }, Laughing),
            beat(1400, Pose::Dizzy { phase: ph }, Dizzy).bursting(Stars),
            beat(900, Pose::Cheer { phase: ph }, Elated),
            bow(Smug),
        ],
        TrickKind::Ballet => vec![
            beat(1000, Pose::Stretch { phase: ph }, Blissful),
            beat(1700, Pose::Balance { phase: ph }, Blissful).going(24.0).bursting(Petal),
            beat(1800, Pose::Spin { phase: ph }, Elated).bursting(Sparkle),
            beat(800, Pose::Jump, Happy),
            beat(900, Pose::Wave { phase: ph }, Blissful),
            bow(Blissful),
        ],
        TrickKind::Disco => vec![
            beat(700, Pose::Wave { phase: ph }, Smug),
            beat(2000, Pose::Dance { phase: ph }, Elated).bursting(Note).raising("lantern"),
            beat(2000, Pose::Dance { phase: ph }, Laughing).going(40.0).bursting(Confetti).raising("lantern"),
            beat(900, Pose::Spin { phase: ph }, Elated).bursting(Sparkle),
            beat(1600, Pose::Dance { phase: ph }, Elated).going(-40.0).bursting(Note),
            bow(Smug),
        ],
        TrickKind::Cartwheels => vec![
            beat(500, Pose::Stand, Determined),
            beat(2200, Pose::Cartwheel { phase: ph }, Elated).going(90.0).bursting(Dust),
            beat(1100, Pose::Cartwheel { phase: ph }, Laughing).going(-45.0),
            beat(1300, Pose::Backflip { phase: ph }, Elated).bursting(Sparkle),
            beat(900, Pose::Cheer { phase: ph }, Elated),
            bow(Happy),
        ],
        TrickKind::RobotDance => vec![
            beat(700, Pose::Stand, Neutral),
            beat(1200, Pose::Walk { phase: ph }, Determined).going(30.0),
            beat(1200, Pose::Clap { phase: ph }, Neutral).bursting(Sparkle),
            beat(1400, Pose::Balance { phase: ph }, Determined),
            beat(1600, Pose::Dance { phase: ph }, Neutral).bursting(Note),
            beat(1200, Pose::Walk { phase: ph }, Determined).going(-30.0),
            bow(Neutral),
        ],
        TrickKind::TapDance => vec![
            beat(600, Pose::Stand, Smug).holding(TopHat),
            beat(1400, Pose::Walk { phase: ph }, Happy).holding(TopHat).going(40.0).bursting(Dust),
            beat(2000, Pose::Dance { phase: ph }, Elated).holding(TopHat).bursting(Note),
            beat(600, Pose::Jump, Elated).holding(TopHat),
            beat(1600, Pose::Dance { phase: ph }, Happy).holding(TopHat).going(-40.0).bursting(Note),
            bow(Smug).holding(TopHat),
        ],
        TrickKind::AirGuitar => vec![
            beat(600, Pose::Stand, Smug),
            beat(2000, Pose::Dance { phase: ph }, Determined).bursting(Note),
            beat(1600, Pose::Wish { phase: ph }, Blissful).bursting(Sparkle),
            beat(1600, Pose::Dance { phase: ph }, Laughing).going(30.0).bursting(Note),
            beat(900, Pose::Cheer { phase: ph }, Elated).bursting(Confetti),
            bow(Smug),
        ],
        TrickKind::WaterFountain => vec![
            beat(600, Pose::Stand, Curious),
            beat(1400, Pose::Stretch { phase: ph }, Determined).bursting(Droplet),
            beat(700, Pose::Jump, Elated).bursting(Droplet).raising("splash"),
            beat(1800, Pose::Cheer { phase: ph }, Elated).bursting(Droplet).raising("splash"),
            beat(1200, Pose::Stretch { phase: ph }, Blissful).bursting(Droplet).raising("splash"),
            beat(900, Pose::Spin { phase: ph }, Laughing).bursting(Droplet),
            bow(Happy),
        ],
        TrickKind::RainDance => vec![
            beat(1400, Pose::Wish { phase: ph }, Blissful).bursting(Sparkle),
            beat(2200, Pose::Dance { phase: ph }, Determined).bursting(Droplet).raising("rain_cloud"),
            beat(1800, Pose::Spin { phase: ph }, Elated).bursting(Droplet).raising("rain_cloud"),
            beat(1400, Pose::Cheer { phase: ph }, Laughing).bursting(Droplet).raising("rain_cloud"),
            beat(1000, Pose::Wave { phase: ph }, Happy).holding(Umbrella),
            bow(Happy).holding(Umbrella),
        ],
        TrickKind::ShadowPuppets => vec![
            beat(700, Pose::Stand, Curious).holding(Lantern),
            beat(1700, Pose::Reach { phase: ph }, Smug).holding(Lantern).bursting(Question),
            beat(1700, Pose::Wave { phase: ph }, Happy).holding(Lantern),
            beat(1500, Pose::Giggle { phase: ph }, Laughing).holding(Lantern).bursting(Heart),
            beat(1700, Pose::Reach { phase: ph }, Elated).holding(Lantern).bursting(Exclaim),
            bow(Happy).holding(Lantern),
        ],
    };
    Routine { beats }
}

/// What to draw right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerformFrame {
    pub pose: Pose,
    pub held: Option<HeldProp>,
    pub expr: Option<Expression>,
    /// Feet offset from where the trick began, logical px (x only).
    pub dx: f32,
    pub burst: Option<Particle>,
    pub prop: Option<&'static str>,
    pub done: bool,
}

/// Plays a routine by elapsed time (dt-based: the same at 30 and 100 fps).
#[derive(Clone, Debug, PartialEq)]
pub struct RoutineRun {
    routine: Routine,
    elapsed_ms: f32,
    last_beat: Option<usize>,
}

/// The pose with its phase filled from the clock: looping poses cycle every period, one-shot ones sweep 0..1 over the beat.
fn animate(pose: Pose, beat_ms: f32, progress: f32) -> Pose {
    let cycle = |period_ms: f32| (beat_ms / period_ms).rem_euclid(1.0);
    match pose {
        Pose::Walk { .. } => Pose::Walk { phase: cycle(640.0) },
        Pose::Moonwalk { .. } => Pose::Moonwalk { phase: cycle(1000.0) },
        Pose::Dance { .. } => Pose::Dance { phase: cycle(1300.0) },
        Pose::Juggle { .. } => Pose::Juggle { phase: cycle(1100.0) },
        Pose::Beatbox { .. } => Pose::Beatbox { phase: cycle(760.0) },
        Pose::Puppet { .. } => Pose::Puppet { phase: cycle(900.0) },
        Pose::Clap { .. } => Pose::Clap { phase: cycle(700.0) },
        Pose::Giggle { .. } => Pose::Giggle { phase: cycle(800.0) },
        Pose::Cheer { .. } => Pose::Cheer { phase: cycle(900.0) },
        Pose::Balance { .. } => Pose::Balance { phase: cycle(1400.0) },
        Pose::Wish { .. } => Pose::Wish { phase: cycle(2400.0) },
        Pose::Reach { .. } => Pose::Reach { phase: cycle(1300.0) },
        Pose::Dizzy { .. } => Pose::Dizzy { phase: cycle(1100.0) },
        Pose::Cartwheel { .. } => Pose::Cartwheel { phase: cycle(1100.0) },
        Pose::Backflip { .. } => Pose::Backflip { phase: cycle(1300.0) },
        Pose::Spin { .. } => Pose::Spin { phase: cycle(900.0) },
        Pose::Stretch { .. } => Pose::Stretch { phase: progress },
        Pose::Magic { .. } => Pose::Magic { phase: progress },
        Pose::Bow { .. } => Pose::Bow { phase: progress },
        other => other,
    }
}

impl RoutineRun {
    pub fn new(kind: TrickKind) -> RoutineRun {
        RoutineRun { routine: routine(kind), elapsed_ms: 0.0, last_beat: None }
    }

    /// `dt` in seconds; a non-finite or negative step counts as zero.
    pub fn update(&mut self, dt: f32) -> PerformFrame {
        if dt.is_finite() && dt > 0.0 {
            self.elapsed_ms += dt * 1000.0;
        }
        let beats = &self.routine.beats;
        let total: f32 = beats.iter().map(|b| b.ms as f32).sum();
        let travelled = |upto: usize| beats[..upto].iter().map(|b| b.travel).sum::<f32>();
        let Some(last) = beats.last() else {
            return PerformFrame { pose: Pose::Stand, held: None, expr: None, dx: 0.0, burst: None, prop: None, done: true };
        };
        if self.elapsed_ms >= total {
            return PerformFrame { pose: Pose::Bow { phase: 1.0 }, held: last.held, expr: last.expr, dx: travelled(beats.len()), burst: None, prop: None, done: true };
        }
        let mut start = 0.0;
        let mut index = 0;
        for (i, b) in beats.iter().enumerate() {
            index = i;
            if self.elapsed_ms < start + b.ms as f32 {
                break;
            }
            start += b.ms as f32;
        }
        let b = &beats[index];
        let local = self.elapsed_ms - start;
        let progress = (local / b.ms.max(1) as f32).clamp(0.0, 1.0);
        let burst = if self.last_beat == Some(index) { None } else { b.burst };
        self.last_beat = Some(index);
        PerformFrame { pose: animate(b.pose, local, progress), held: b.held, expr: b.expr, dx: travelled(index) + b.travel * progress, burst, prop: b.prop, done: false }
    }
}

/// An ambient pick: an unlocked trick that is not the last one done, so a trick never repeats back to back; `None` when nothing else is unlocked.
pub fn pick_ambient(unlocked: &[TrickKind], last: Option<TrickKind>, rng: &mut fastrand::Rng) -> Option<TrickKind> {
    let fresh: Vec<TrickKind> = unlocked.iter().copied().filter(|t| Some(*t) != last).collect();
    (!fresh.is_empty()).then(|| fresh[rng.usize(..fresh.len())])
}

/// `memory.toml [perform]`. Writer: `record`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformLog {
    /// Times each trick was done, `TrickKind::ALL` order, shorter reads as zero.
    pub counts: Vec<u32>,
    pub last: Option<TrickKind>,
}

impl PerformLog {
    pub fn record(&mut self, kind: TrickKind) {
        let i = kind.index();
        if self.counts.len() <= i {
            self.counts.resize(i + 1, 0);
        }
        self.counts[i] = self.counts[i].saturating_add(1);
        self.last = Some(kind);
    }

    pub fn count(&self, kind: TrickKind) -> u32 {
        self.counts.get(kind.index()).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tricks_have_unique_wire_names_and_the_log_counts() {
        let mut names: Vec<&str> = TrickKind::ALL.iter().map(|t| t.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 15);
        let mut log = PerformLog::default();
        log.record(TrickKind::Disco);
        log.record(TrickKind::Disco);
        assert_eq!((log.count(TrickKind::Disco), log.count(TrickKind::Moonwalk), log.last), (2, 0, Some(TrickKind::Disco)));
    }

    fn all_facts() -> UnlockFacts {
        UnlockFacts {
            level: 4,
            total_cups: 10_000,
            streak: 30,
            quests_done: 100,
            achievements: u64::MAX,
            games_played: 50,
            harvest_total: 40,
            performances: 50,
            ..UnlockFacts::default()
        }
    }

    #[test]
    fn every_routine_is_short_ends_in_a_bow_and_uses_known_props() {
        for kind in TrickKind::ALL {
            let r = routine(kind);
            assert!((3..=8).contains(&r.beats.len()), "{kind:?}: {} beats", r.beats.len());
            assert!(u64::from(r.total_ms()) <= crate::tuning::PERFORM_MAX_MS, "{kind:?}: {} ms", r.total_ms());
            assert!(matches!(r.beats.last().map(|b| b.pose), Some(Pose::Bow { .. })), "{kind:?} ends in a bow");
            assert!(r.beats.iter().all(|b| b.ms >= 300 && b.expr.is_some()), "{kind:?}");
            let props = ["flash", "juggle_drops", "lantern", "splash", "rain_cloud"];
            assert!(r.beats.iter().filter_map(|b| b.prop).all(|p| props.contains(&p)), "{kind:?}");
        }
    }

    #[test]
    fn a_routine_takes_the_same_time_at_any_frame_rate() {
        for kind in TrickKind::ALL {
            let total = routine(kind).total_ms() as f32 / 1000.0;
            let finish = |dt: f32| {
                let mut run = RoutineRun::new(kind);
                let (mut t, mut frames) = (0.0, 0);
                loop {
                    let f = run.update(dt);
                    t += dt;
                    frames += 1;
                    if f.done {
                        break (t, f.dx);
                    }
                    assert!(frames < 100_000, "{kind:?} never ends");
                }
            };
            let (slow, slow_dx) = finish(1.0 / 30.0);
            let (fast, fast_dx) = finish(1.0 / 100.0);
            assert!(slow >= total - 1e-3 && slow < total + 1.0 / 30.0 + 1e-3, "{kind:?} {slow} vs {total}");
            assert!(fast >= total - 1e-3 && fast < total + 1.0 / 100.0 + 1e-3, "{kind:?} {fast} vs {total}");
            assert!((slow_dx - fast_dx).abs() < 1e-3, "{kind:?}: travel does not depend on fps");
        }
    }

    #[test]
    fn bursts_fire_once_per_beat_and_a_finished_run_stays_finished() {
        let mut run = RoutineRun::new(TrickKind::Moonwalk);
        let bursts = (0..800).filter_map(|_| run.update(0.01).burst).count();
        let expected = routine(TrickKind::Moonwalk).beats.iter().filter(|b| b.burst.is_some()).count();
        assert_eq!(bursts, expected);
        let end = run.update(1.0);
        assert!(end.done && matches!(end.pose, Pose::Bow { phase } if phase == 1.0) && run.update(f32::NAN).done);
    }

    #[test]
    fn unlock_only_grows_with_progress_and_starts_with_the_first_five() {
        let start = UnlockFacts { level: 1, ..UnlockFacts::default() };
        assert_eq!(unlocked(&start), TrickKind::ALL[..5].to_vec());
        assert_eq!(unlocked(&all_facts()), TrickKind::ALL.to_vec());
        let steps = [
            start,
            UnlockFacts { level: 2, ..start },
            UnlockFacts { level: 3, total_cups: 130, streak: 3, games_played: 6, ..start },
            UnlockFacts { level: 3, total_cups: 130, streak: 3, games_played: 6, quests_done: 10, performances: 5, harvest_total: 3, achievements: u64::MAX, ..start },
            all_facts(),
        ];
        let sizes: Vec<usize> = steps.iter().map(|f| unlocked(f).len()).collect();
        assert!(sizes.windows(2).all(|w| w[0] <= w[1]) && sizes[0] < sizes[4], "{sizes:?}");
        for w in steps.windows(2) {
            let (before, after) = (unlocked(&w[0]), unlocked(&w[1]));
            assert!(before.iter().all(|t| after.contains(t)), "a trick was lost between {w:?}");
        }
        assert_eq!(TrickKind::ShadowPuppets.unlock(), Unlock::Level(4));
    }

    #[test]
    fn ambient_pick_never_repeats_the_last_trick() {
        let mut rng = fastrand::Rng::with_seed(7);
        let pool = unlocked(&all_facts());
        let mut last = None;
        let mut seen = std::collections::HashSet::new();
        for _ in 0..200 {
            let pick = pick_ambient(&pool, last, &mut rng).expect("something unlocked");
            assert_ne!(Some(pick), last);
            seen.insert(pick);
            last = Some(pick);
        }
        assert!(seen.len() > 10, "variety: {}", seen.len());
        assert_eq!(pick_ambient(&[], None, &mut rng), None);
        assert_eq!(pick_ambient(&[TrickKind::Disco], Some(TrickKind::Disco), &mut rng), None);
        assert_eq!(pick_ambient(&[TrickKind::Disco], None, &mut rng), Some(TrickKind::Disco));
    }

    /// Review sheet: eight frames of each trick through Giọt's own art (props are the stage's job).
    #[test]
    #[ignore]
    fn sheet_tricks() {
        use crate::cast::testkit::params;
        use crate::character::giot::GiotCharacter;
        use crate::character::Character;
        use crate::geom::PointF;
        let giot = GiotCharacter::new();
        let (cell_w, cell_h) = (190.0f32, 170.0f32);
        for kind in TrickKind::ALL {
            let total = routine(kind).total_ms() as f32 / 1000.0;
            let mut sheet = tiny_skia::Pixmap::new((cell_w * 8.0) as u32, cell_h as u32).expect("sheet");
            sheet.fill(tiny_skia::Color::from_rgba8(236, 240, 244, 255));
            let mut run = RoutineRun::new(kind);
            let mut now = 0.0f32;
            for i in 0..8 {
                let target = total * (i as f32 + 0.5) / 8.0;
                let frame = run.update(target - now);
                now = target;
                let mut p = params(frame.pose, 1.0);
                p.held = frame.held;
                p.t = now;
                if let Some(e) = frame.expr {
                    p.expr = crate::character::expression::params(e);
                }
                giot.draw(&mut sheet.as_mut(), PointF::new(cell_w * (i as f32 + 0.5) + frame.dx * 0.4, cell_h - 24.0), &p);
            }
            crate::render::save_png_sheet(&sheet, &format!("trick_{}", kind.as_str())).expect("sheet written");
        }
    }
}
