//! Giọt's emotion system: pure functions of state + events + injected time.
//! Tests: drinking ends sulk, being ignored starts sulk, joy drifts back to base.

use crate::anim::lerp;
use crate::character::expression::Expression;
use crate::config::ScheduleConfig;
use crate::relationship::{unlocked, Feature};
use crate::time::{LocalDateTime, TimeOfDay};
use crate::tuning::{
    ENERGY_BOOST, ENERGY_BOOST_MINUTES, ENERGY_CURVE, ENERGY_LOW, ENERGY_SLEEPY, JOY_BASE, JOY_DRIFT_PER_MIN, JOY_DRINK,
    JOY_ELATED, JOY_HAPPY, JOY_IGNORED, JOY_MAX, JOY_MIN, JOY_PET, JOY_PET_MAX_PER_SHOW, JOY_ROUGH, JOY_SAD,
    LOW_ENERGY_END, LOW_ENERGY_START, PLUMPNESS_DRY, PLUMPNESS_MIN, REACTION_HOLD_MS, SULK_MINUTES,
};
use serde::{Deserialize, Serialize};

/// Resolved mood; also the dialogue `mood` filter values and the LAN packet field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    Happy,
    Neutral,
    Sad,
    Sulky,
    Sleepy,
    Dry,
}

impl Mood {
    pub const ALL: [Mood; 6] = [Mood::Happy, Mood::Neutral, Mood::Sad, Mood::Sulky, Mood::Sleepy, Mood::Dry];

    pub fn as_str(self) -> &'static str {
        match self {
            Mood::Happy => "happy",
            Mood::Neutral => "neutral",
            Mood::Sad => "sad",
            Mood::Sulky => "sulky",
            Mood::Sleepy => "sleepy",
            Mood::Dry => "dry",
        }
    }

    pub fn parse(s: &str) -> Option<Mood> {
        Mood::ALL.into_iter().find(|m| m.as_str() == s)
    }
}

/// Everything that moves emotion. Rough handling reacts by relationship level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EmotionEvent {
    Drank,
    Pet,
    PetTooLong,
    Ignored,
    Later,
    Poked,
    PokeSulk,
    PokeSplit,
    Dragged,
    Dropped,
    DroppedHigh,
    Thrown,
    Shaken,
    /// Platform vanished under Giọt (minimized/closed/maximized).
    FellOffWindow,
    /// Window dragged too hard.
    Flung,
    TeaChosen,
    HideFound,
    HideTimeout,
    HighFive,
    HighFiveHug,
    Gift,
    LevelUp,
    Startled,
    Scared,
    Moved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecentEvent {
    pub event: EmotionEvent,
    pub at_ms: u64,
}

/// Persisted in memory.toml (`[emotion]`) so mood continues across appearances; transient fields are skipped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmotionState {
    pub joy: f32,
    pub sulk_until: Option<LocalDateTime>,
    /// Temporary energy boost after a drink.
    pub boost_until: Option<LocalDateTime>,
    /// The previous appearance ended by ignore timeout (next appearance opens with `recall_ignored`).
    pub ignored_last_time: bool,
    #[serde(skip)]
    pub pets_this_show: u8,
    #[serde(skip)]
    pub recent: Option<RecentEvent>,
}

impl Default for EmotionState {
    fn default() -> Self {
        EmotionState { joy: JOY_BASE, sulk_until: None, boost_until: None, ignored_last_time: false, pets_this_show: 0, recent: None }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ApplyOutcome {
    /// Drink or pet while sulking: play the make-up scene.
    pub made_up: bool,
    pub started_sulk: bool,
    pub joy_delta: f32,
}

impl EmotionState {
    /// Applies one event. Sulk only exists from level 2 (`relationship::Feature::Sulk`).
    pub fn apply(&mut self, ev: EmotionEvent, now: LocalDateTime, mono_ms: u64, level: u8) -> ApplyOutcome {
        let was_sulking = self.is_sulking(now);
        if !was_sulking {
            self.sulk_until = None;
        }
        let rough_unless_fun = if unlocked(Feature::ThrowFun, level) { 0.0 } else { JOY_ROUGH };
        let mut out = ApplyOutcome::default();
        let delta = match ev {
            EmotionEvent::Drank => {
                self.boost_until = Some(now.add_minutes(ENERGY_BOOST_MINUTES));
                self.ignored_last_time = false;
                out.made_up = was_sulking;
                JOY_DRINK
            }
            EmotionEvent::Pet => {
                out.made_up = was_sulking;
                if self.pets_this_show < JOY_PET_MAX_PER_SHOW {
                    self.pets_this_show += 1;
                    JOY_PET
                } else {
                    0.0
                }
            }
            EmotionEvent::Ignored => {
                self.ignored_last_time = true;
                out.started_sulk = self.sulk(now, level);
                JOY_IGNORED
            }
            EmotionEvent::Later => {
                self.ignored_last_time = false;
                0.0
            }
            EmotionEvent::PokeSulk | EmotionEvent::Flung => {
                out.started_sulk = self.sulk(now, level);
                JOY_ROUGH
            }
            EmotionEvent::Shaken => JOY_ROUGH,
            EmotionEvent::Thrown | EmotionEvent::DroppedHigh => rough_unless_fun,
            EmotionEvent::PetTooLong
            | EmotionEvent::Poked
            | EmotionEvent::PokeSplit
            | EmotionEvent::Dragged
            | EmotionEvent::Dropped
            | EmotionEvent::FellOffWindow
            | EmotionEvent::TeaChosen
            | EmotionEvent::HideFound
            | EmotionEvent::HideTimeout
            | EmotionEvent::HighFive
            | EmotionEvent::HighFiveHug
            | EmotionEvent::Gift
            | EmotionEvent::LevelUp
            | EmotionEvent::Startled
            | EmotionEvent::Scared
            | EmotionEvent::Moved => 0.0,
        };
        if out.made_up {
            self.sulk_until = None;
            self.ignored_last_time = false;
        }
        let before = settle_joy(self.joy);
        self.joy = settle_joy(before + delta);
        out.joy_delta = self.joy - before;
        if reaction_expression(ev, level).is_some() {
            self.recent = Some(RecentEvent { event: ev, at_ms: mono_ms });
        }
        out
    }

    /// Joy drifts toward `JOY_BASE`; call with elapsed minutes (between appearances too).
    pub fn drift(&mut self, minutes: f32) {
        let joy = settle_joy(self.joy);
        self.joy = if minutes > 0.0 { JOY_BASE + (joy - JOY_BASE) * (1.0 - JOY_DRIFT_PER_MIN).powf(minutes) } else { joy };
    }

    pub fn is_sulking(&self, now: LocalDateTime) -> bool {
        self.sulk_until.is_some_and(|until| remaining_within(now, until, SULK_MINUTES).is_some())
    }

    /// New appearance: reset per-show counters (pet cap).
    pub fn begin_show(&mut self) {
        self.pets_this_show = 0;
    }

    /// Starts or extends a sulk when the level allows it; true only when a new sulk began. Expects `sulk_until` cleared when not sulking (done at the top of `apply`).
    fn sulk(&mut self, now: LocalDateTime, level: u8) -> bool {
        if !unlocked(Feature::Sulk, level) {
            return false;
        }
        let until = now.add_minutes(SULK_MINUTES);
        let started = self.sulk_until.is_none();
        self.sulk_until = Some(self.sulk_until.map_or(until, |t| t.max(until)));
        started
    }
}

/// Persisted joy is external input: a hand-edited or corrupt file may hold NaN or out-of-range values.
fn settle_joy(joy: f32) -> f32 {
    if joy.is_finite() {
        joy.clamp(JOY_MIN, JOY_MAX)
    } else {
        JOY_BASE
    }
}

/// Seconds left until `until` when it is ahead of `now` by at most `max_minutes`; a deadline further out can only come from a clock set backwards or an edited file, and is treated as expired.
fn remaining_within(now: LocalDateTime, until: LocalDateTime, max_minutes: i64) -> Option<i64> {
    let left = now.seconds_until(until);
    (left > 0 && left <= max_minutes * 60).then_some(left)
}

/// 0..=1: high in the morning, low 13:30-15:00, boosted temporarily after drinking.
pub fn energy(now: LocalDateTime, boost_until: Option<LocalDateTime>) -> f32 {
    let base = if (LOW_ENERGY_START..LOW_ENERGY_END).contains(&now.time) { ENERGY_LOW } else { curve_energy(now.time) };
    let boost = boost_until
        .and_then(|until| remaining_within(now, until, ENERGY_BOOST_MINUTES))
        .map_or(0.0, |left| ENERGY_BOOST * left as f32 / (ENERGY_BOOST_MINUTES * 60) as f32);
    (base + boost).clamp(0.0, 1.0)
}

fn curve_energy(t: TimeOfDay) -> f32 {
    let m = t.minutes();
    let mut prev = ENERGY_CURVE[0];
    for (at, value) in ENERGY_CURVE {
        if m <= at {
            let span = at - prev.0;
            return if span == 0 { value } else { lerp(prev.1, value, f32::from(m - prev.0) / f32::from(span)) };
        }
        prev = (at, value);
    }
    ENERGY_CURVE[0].1
}

/// Fraction of the daily goal that should be done by `now` (0 before start, 1 at end, flat during lunch).
pub fn expected_progress(cfg: &ScheduleConfig, now: TimeOfDay) -> f32 {
    let (start, end) = (cfg.start.minutes(), cfg.end.minutes());
    let now = now.minutes();
    let all_or_nothing = if now < start { 0.0 } else { 1.0 };
    if end <= start {
        return all_or_nothing;
    }
    let lunch_start = cfg.lunch_start.minutes().clamp(start, end);
    let lunch_end = cfg.lunch_end.minutes().clamp(lunch_start, end);
    let worked = |t: u16| {
        let t = t.clamp(start, end);
        (t - start) - (t.clamp(lunch_start, lunch_end) - lunch_start)
    };
    let total = worked(end);
    if total == 0 {
        return all_or_nothing;
    }
    f32::from(worked(now)) / f32::from(total)
}

/// Body fullness `PLUMPNESS_MIN..=1.0` from today's cups vs expected progress; resets each morning.
pub fn plumpness(cups_today: u32, goal: u32, expected: f32) -> f32 {
    if goal == 0 || expected.is_nan() {
        return 1.0;
    }
    let done = (cups_today as f32 / goal as f32).min(1.0);
    let deficit = (expected.clamp(0.0, 1.0) - done).max(0.0);
    (1.0 - (1.0 - PLUMPNESS_MIN) * deficit).clamp(PLUMPNESS_MIN, 1.0)
}

/// Priority: sulk > dry > sleepy > joy level.
pub fn mood(state: &EmotionState, plumpness: f32, energy: f32, now: LocalDateTime) -> Mood {
    let joy = settle_joy(state.joy);
    if state.is_sulking(now) {
        Mood::Sulky
    } else if plumpness < PLUMPNESS_DRY {
        Mood::Dry
    } else if energy < ENERGY_SLEEPY {
        Mood::Sleepy
    } else if joy >= JOY_HAPPY {
        Mood::Happy
    } else if joy < JOY_SAD {
        Mood::Sad
    } else {
        Mood::Neutral
    }
}

/// Expression = event reaction (within `REACTION_HOLD_MS`) > mood.
pub fn expression(state: &EmotionState, mood: Mood, mono_ms: u64, level: u8) -> Expression {
    state
        .recent
        .filter(|r| mono_ms.saturating_sub(r.at_ms) < REACTION_HOLD_MS)
        .and_then(|r| reaction_expression(r.event, level))
        .unwrap_or_else(|| mood_expression(mood, state.joy))
}

fn mood_expression(mood: Mood, joy: f32) -> Expression {
    match mood {
        Mood::Happy if settle_joy(joy) >= JOY_ELATED => Expression::Elated,
        Mood::Happy => Expression::Happy,
        Mood::Neutral => Expression::Neutral,
        Mood::Sad => Expression::Sad,
        Mood::Sulky => Expression::Sulky,
        Mood::Sleepy => Expression::Sleepy,
        Mood::Dry => Expression::Withered,
    }
}

/// Immediate reaction face for an event; throws are scary below level 3 and fun from level 3.
pub fn reaction_expression(ev: EmotionEvent, level: u8) -> Option<Expression> {
    use EmotionEvent as E;
    use Expression as X;
    let sulks = unlocked(Feature::Sulk, level);
    let playful = unlocked(Feature::Teasing, level);
    let fun_throws = unlocked(Feature::ThrowFun, level);
    let face = match ev {
        E::Later => return None,
        E::Drank | E::Gift | E::LevelUp => X::Elated,
        E::Pet | E::HighFiveHug => X::Blissful,
        E::PetTooLong => X::Shy,
        E::Ignored if sulks => X::Sulky,
        E::Ignored => X::Sad,
        E::Poked if playful => X::Laughing,
        E::Poked => X::Startled,
        E::PokeSulk if sulks => X::Sulky,
        E::PokeSulk => X::Pleading,
        E::Flung if sulks => X::Sulky,
        E::Flung => X::Panicked,
        E::Thrown if fun_throws => X::Laughing,
        E::Thrown | E::Dragged | E::Scared => X::Panicked,
        E::PokeSplit | E::HideFound | E::HighFive => X::Laughing,
        E::Dropped | E::FellOffWindow | E::Startled => X::Startled,
        E::DroppedHigh | E::Shaken => X::Dizzy,
        E::TeaChosen => X::Jealous,
        E::HideTimeout => X::Smug,
        E::Moved => X::Moved,
    };
    Some(face)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Date;

    const L1: u8 = 1;
    const L2: u8 = 2;
    const L3: u8 = 3;

    fn at(h: u16, m: u16) -> LocalDateTime {
        LocalDateTime::at(Date::new(2027, 3, 10).unwrap(), TimeOfDay::hm(h, m))
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn sulking_at_l2(now: LocalDateTime) -> EmotionState {
        let mut s = EmotionState::default();
        assert!(s.apply(EmotionEvent::Ignored, now, 0, L2).started_sulk);
        s
    }

    #[test]
    fn drink_ends_sulk_and_makes_up() {
        let t0 = at(10, 0);
        let mut s = sulking_at_l2(t0);
        assert!(s.is_sulking(t0.add_minutes(5)));
        let joy_before = s.joy;
        let out = s.apply(EmotionEvent::Drank, t0.add_minutes(5), 1_000, L2);
        assert!(out.made_up);
        assert!(!s.is_sulking(t0.add_minutes(5)));
        assert_eq!(s.sulk_until, None);
        assert!(approx(out.joy_delta, JOY_DRINK));
        assert!(approx(s.joy, joy_before + JOY_DRINK));
        assert!(!s.ignored_last_time, "the make-up settles the grudge");
        assert_eq!(s.boost_until, Some(t0.add_minutes(5 + ENERGY_BOOST_MINUTES)));
    }

    #[test]
    fn drink_without_sulk_is_not_a_make_up() {
        let mut s = EmotionState::default();
        let out = s.apply(EmotionEvent::Drank, at(9, 0), 0, L2);
        assert!(!out.made_up && !out.started_sulk);
    }

    #[test]
    fn ignore_sulks_from_level_2_only() {
        let t0 = at(10, 0);
        let mut stranger = EmotionState::default();
        let out = stranger.apply(EmotionEvent::Ignored, t0, 0, L1);
        assert!(!out.started_sulk);
        assert!(!stranger.is_sulking(t0));
        assert!(approx(out.joy_delta, JOY_IGNORED), "joy drops at every level");
        assert!(stranger.ignored_last_time);
        assert_eq!(reaction_expression(EmotionEvent::Ignored, L1), Some(Expression::Sad));

        let friend = sulking_at_l2(t0);
        assert!(friend.is_sulking(t0));
        assert!(friend.is_sulking(t0.add_minutes(SULK_MINUTES - 1)));
        assert!(!friend.is_sulking(t0.add_minutes(SULK_MINUTES)), "the sulk is time-limited");
        assert_eq!(mood(&friend, 1.0, 1.0, t0), Mood::Sulky);
    }

    #[test]
    fn ignored_again_extends_without_restarting() {
        let t0 = at(10, 0);
        let mut s = sulking_at_l2(t0);
        let out = s.apply(EmotionEvent::Ignored, t0.add_minutes(10), 0, L2);
        assert!(!out.started_sulk);
        assert_eq!(s.sulk_until, Some(t0.add_minutes(10 + SULK_MINUTES)));
    }

    #[test]
    fn expired_sulk_starts_fresh_and_drink_is_no_make_up() {
        let t0 = at(10, 0);
        let mut s = sulking_at_l2(t0);
        let later = t0.add_minutes(SULK_MINUTES + 5);
        assert!(!s.apply(EmotionEvent::Drank, later, 0, L2).made_up);
        assert!(s.apply(EmotionEvent::Ignored, later, 0, L2).started_sulk);
    }

    #[test]
    fn later_and_drink_clear_the_ignored_flag() {
        let t0 = at(10, 0);
        let mut s = EmotionState::default();
        s.apply(EmotionEvent::Ignored, t0, 0, L1);
        s.apply(EmotionEvent::Later, t0.add_minutes(10), 0, L1);
        assert!(!s.ignored_last_time);
        s.apply(EmotionEvent::Ignored, t0.add_minutes(20), 0, L1);
        s.apply(EmotionEvent::Drank, t0.add_minutes(30), 0, L1);
        assert!(!s.ignored_last_time);
    }

    #[test]
    fn joy_drifts_back_to_base() {
        let (halfway_up, halfway_down) = ((JOY_MAX - JOY_BASE) / 2.0, (JOY_MIN - JOY_BASE) / 2.0);
        for start in [JOY_MAX, JOY_MIN, JOY_BASE + halfway_up, JOY_BASE + halfway_down] {
            let mut s = EmotionState { joy: start, ..EmotionState::default() };
            s.drift(30.0);
            assert!((s.joy - JOY_BASE).abs() < (start - JOY_BASE).abs(), "moves toward base from {start}");
            assert_eq!(s.joy > JOY_BASE, start > JOY_BASE, "never overshoots from {start}");
            s.drift(24.0 * 60.0);
            assert!(approx(s.joy, JOY_BASE), "settles at base from {start}");
        }
        let mut s = EmotionState { joy: JOY_BASE + halfway_up, ..EmotionState::default() };
        s.drift(1.0);
        assert!(approx(s.joy, JOY_BASE + halfway_up * (1.0 - JOY_DRIFT_PER_MIN)));
    }

    #[test]
    fn drift_ignores_non_positive_time_and_repairs_bad_joy() {
        let mut s = EmotionState { joy: 90.0, ..EmotionState::default() };
        s.drift(0.0);
        s.drift(-30.0);
        s.drift(f32::NAN);
        assert_eq!(s.joy, 90.0);
        let mut bad = EmotionState { joy: f32::NAN, ..EmotionState::default() };
        bad.drift(1.0);
        assert_eq!(bad.joy, JOY_BASE);
        let mut over = EmotionState { joy: 400.0, ..EmotionState::default() };
        over.drift(0.0);
        assert_eq!(over.joy, JOY_MAX);
    }

    #[test]
    fn joy_stays_in_range_and_reports_applied_delta() {
        let near_top = JOY_MAX - JOY_DRINK / 2.0;
        let mut s = EmotionState { joy: near_top, ..EmotionState::default() };
        let out = s.apply(EmotionEvent::Drank, at(9, 0), 0, L1);
        assert_eq!(s.joy, JOY_MAX);
        assert!(approx(out.joy_delta, JOY_MAX - near_top));
        let mut low = EmotionState { joy: JOY_MIN - JOY_IGNORED / 2.0, ..EmotionState::default() };
        low.apply(EmotionEvent::Ignored, at(9, 0), 0, L1);
        assert_eq!(low.joy, JOY_MIN);
    }

    #[test]
    fn pet_joy_is_capped_per_show() {
        let now = at(10, 0);
        let mut s = EmotionState { joy: 10.0, ..EmotionState::default() };
        let gained: f32 = (0..JOY_PET_MAX_PER_SHOW + 3).map(|_| s.apply(EmotionEvent::Pet, now, 0, L1).joy_delta).sum();
        assert!(approx(gained, JOY_PET * f32::from(JOY_PET_MAX_PER_SHOW)));
        assert_eq!(s.apply(EmotionEvent::Pet, now, 0, L1).joy_delta, 0.0);
        s.begin_show();
        assert!(approx(s.apply(EmotionEvent::Pet, now, 0, L1).joy_delta, JOY_PET));
    }

    #[test]
    fn pet_while_sulking_makes_up_even_past_the_cap() {
        let t0 = at(10, 0);
        let mut s = sulking_at_l2(t0);
        s.pets_this_show = JOY_PET_MAX_PER_SHOW;
        let out = s.apply(EmotionEvent::Pet, t0.add_minutes(1), 0, L2);
        assert!(out.made_up);
        assert_eq!(out.joy_delta, 0.0);
        assert!(!s.is_sulking(t0.add_minutes(1)));
    }

    #[test]
    fn rough_handling_depends_on_level() {
        let now = at(10, 0);
        let mut shy = EmotionState::default();
        assert!(approx(shy.apply(EmotionEvent::Thrown, now, 0, L2).joy_delta, JOY_ROUGH));
        assert_eq!(expression(&shy, Mood::Neutral, 100, L2), Expression::Panicked);
        let mut close = EmotionState::default();
        assert_eq!(close.apply(EmotionEvent::Thrown, now, 0, L3).joy_delta, 0.0);
        assert_eq!(expression(&close, Mood::Neutral, 100, L3), Expression::Laughing);

        let mut stranger = EmotionState::default();
        assert!(!stranger.apply(EmotionEvent::PokeSulk, now, 0, L1).started_sulk);
        assert_eq!(reaction_expression(EmotionEvent::PokeSulk, L1), Some(Expression::Pleading));
        let mut friend = EmotionState::default();
        let out = friend.apply(EmotionEvent::PokeSulk, now, 0, L2);
        assert!(out.started_sulk && approx(out.joy_delta, JOY_ROUGH));

        let mut rider = EmotionState::default();
        assert!(rider.apply(EmotionEvent::Flung, now, 0, L3).started_sulk);
        assert_eq!(reaction_expression(EmotionEvent::Flung, L3), Some(Expression::Sulky));
        assert!(approx(EmotionState::default().apply(EmotionEvent::Shaken, now, 0, L3).joy_delta, JOY_ROUGH));
        assert_eq!(EmotionState::default().apply(EmotionEvent::FellOffWindow, now, 0, L3).joy_delta, 0.0);
    }

    #[test]
    fn mood_priority_is_sulk_dry_sleepy_joy() {
        let now = at(10, 0);
        let sulky = sulking_at_l2(now);
        let calm = EmotionState::default();
        let (dry, fresh) = (PLUMPNESS_DRY - 0.01, 1.0);
        let (sleepy, awake) = (ENERGY_SLEEPY - 0.01, 1.0);
        assert_eq!(mood(&sulky, dry, sleepy, now), Mood::Sulky);
        assert_eq!(mood(&calm, dry, sleepy, now), Mood::Dry);
        assert_eq!(mood(&calm, fresh, sleepy, now), Mood::Sleepy);
        assert_eq!(mood(&calm, fresh, awake, now), Mood::Neutral);
        let with_joy = |joy| mood(&EmotionState { joy, ..EmotionState::default() }, fresh, awake, now);
        assert_eq!(with_joy(JOY_HAPPY), Mood::Happy);
        assert_eq!(with_joy(JOY_HAPPY - 0.1), Mood::Neutral);
        assert_eq!(with_joy(JOY_SAD), Mood::Neutral);
        assert_eq!(with_joy(JOY_SAD - 0.1), Mood::Sad);
        assert_eq!(mood(&calm, PLUMPNESS_DRY, ENERGY_SLEEPY, now), Mood::Neutral, "thresholds are exclusive");
    }

    #[test]
    fn reaction_outranks_mood_only_while_held() {
        let mut s = EmotionState::default();
        s.apply(EmotionEvent::Pet, at(10, 0), 5_000, L2);
        assert_eq!(expression(&s, Mood::Sulky, 5_000, L2), Expression::Blissful);
        assert_eq!(expression(&s, Mood::Sulky, 5_000 + REACTION_HOLD_MS - 1, L2), Expression::Blissful);
        assert_eq!(expression(&s, Mood::Sulky, 5_000 + REACTION_HOLD_MS, L2), Expression::Sulky);
    }

    #[test]
    fn faceless_event_keeps_the_running_reaction() {
        let mut s = EmotionState::default();
        s.apply(EmotionEvent::Shaken, at(10, 0), 1_000, L2);
        s.apply(EmotionEvent::Later, at(10, 0), 1_500, L2);
        assert_eq!(expression(&s, Mood::Neutral, 2_000, L2), Expression::Dizzy);
    }

    #[test]
    fn mood_maps_to_default_faces() {
        let s = EmotionState::default();
        assert_eq!(expression(&s, Mood::Neutral, 0, L1), Expression::Neutral);
        assert_eq!(expression(&s, Mood::Sad, 0, L1), Expression::Sad);
        assert_eq!(expression(&s, Mood::Sleepy, 0, L1), Expression::Sleepy);
        assert_eq!(expression(&s, Mood::Dry, 0, L1), Expression::Withered);
        assert_eq!(expression(&s, Mood::Sulky, 0, L2), Expression::Sulky);
        let happy = EmotionState { joy: JOY_HAPPY, ..EmotionState::default() };
        assert_eq!(expression(&happy, Mood::Happy, 0, L1), Expression::Happy);
        let elated = EmotionState { joy: JOY_ELATED, ..EmotionState::default() };
        assert_eq!(expression(&elated, Mood::Happy, 0, L1), Expression::Elated);
    }

    #[test]
    fn energy_is_high_in_the_morning_and_low_after_lunch() {
        let morning = energy(at(9, 0), None);
        let slump = energy(at(14, 0), None);
        assert!(morning > 0.9);
        assert!(slump < ENERGY_SLEEPY);
        assert!(energy(at(13, 29), None) >= ENERGY_SLEEPY);
        assert!(energy(at(13, 30), None) < ENERGY_SLEEPY);
        assert!(energy(at(14, 59), None) < ENERGY_SLEEPY);
        assert!(energy(at(15, 0), None) >= ENERGY_SLEEPY);
        assert!(energy(at(23, 0), None) < ENERGY_SLEEPY, "late at night Giọt is sleepy");
        for minute in 0..1440 {
            let e = energy(LocalDateTime::at(Date::new(2027, 3, 10).unwrap(), TimeOfDay(minute)), None);
            assert!((0.0..=1.0).contains(&e), "minute {minute}: {e}");
        }
    }

    #[test]
    fn drinking_boosts_energy_temporarily() {
        let drank = at(14, 0);
        let mut s = EmotionState::default();
        s.apply(EmotionEvent::Drank, drank, 0, L1);
        let boosted = energy(drank, s.boost_until);
        assert!(boosted >= ENERGY_SLEEPY, "a drink wakes Giọt up in the slump");
        let fading = energy(drank.add_minutes(ENERGY_BOOST_MINUTES / 2), s.boost_until);
        assert!(fading < boosted && fading > energy(drank, None));
        assert_eq!(energy(drank.add_minutes(ENERGY_BOOST_MINUTES), s.boost_until), energy(drank.add_minutes(ENERGY_BOOST_MINUTES), None));
        assert_eq!(mood(&s, 1.0, boosted, drank), Mood::Happy);
    }

    #[test]
    fn deadlines_far_in_the_future_are_stale() {
        let now = at(14, 0);
        let tomorrow = now.add_minutes(24 * 60);
        assert_eq!(energy(now, Some(tomorrow)), energy(now, None));
        let s = EmotionState { sulk_until: Some(tomorrow), ..EmotionState::default() };
        assert!(!s.is_sulking(now));
    }

    #[test]
    fn expected_progress_follows_the_shift() {
        let cfg = ScheduleConfig::default();
        assert_eq!(expected_progress(&cfg, TimeOfDay::hm(7, 0)), 0.0);
        assert_eq!(expected_progress(&cfg, cfg.start), 0.0);
        assert_eq!(expected_progress(&cfg, cfg.end), 1.0);
        assert_eq!(expected_progress(&cfg, TimeOfDay::hm(20, 0)), 1.0);
        let total = f32::from(cfg.end.minutes() - cfg.start.minutes() - (cfg.lunch_end.minutes() - cfg.lunch_start.minutes()));
        assert!(approx(expected_progress(&cfg, TimeOfDay::hm(10, 0)), 120.0 / total));
        let lunch = expected_progress(&cfg, cfg.lunch_start);
        assert_eq!(expected_progress(&cfg, TimeOfDay::hm(12, 30)), lunch, "flat during lunch");
        assert_eq!(expected_progress(&cfg, cfg.lunch_end), lunch);
        assert!(expected_progress(&cfg, TimeOfDay::hm(13, 1)) > lunch);
    }

    #[test]
    fn expected_progress_handles_odd_schedules() {
        let no_lunch = ScheduleConfig { lunch_start: TimeOfDay::hm(12, 0), lunch_end: TimeOfDay::hm(12, 0), ..ScheduleConfig::default() };
        assert!(approx(expected_progress(&no_lunch, TimeOfDay::hm(12, 45)), 285.0 / 570.0));
        let reversed_lunch = ScheduleConfig { lunch_start: TimeOfDay::hm(13, 0), lunch_end: TimeOfDay::hm(12, 0), ..ScheduleConfig::default() };
        assert!(approx(expected_progress(&reversed_lunch, TimeOfDay::hm(12, 45)), 285.0 / 570.0));
        let inverted = ScheduleConfig { start: TimeOfDay::hm(17, 0), end: TimeOfDay::hm(8, 0), ..ScheduleConfig::default() };
        assert_eq!(expected_progress(&inverted, TimeOfDay::hm(9, 0)), 0.0);
        assert_eq!(expected_progress(&inverted, TimeOfDay::hm(18, 0)), 1.0);
        let all_lunch = ScheduleConfig { lunch_start: TimeOfDay::hm(7, 0), lunch_end: TimeOfDay::hm(19, 0), ..ScheduleConfig::default() };
        assert_eq!(expected_progress(&all_lunch, TimeOfDay::hm(12, 0)), 1.0);
    }

    #[test]
    fn plumpness_shrinks_with_the_deficit_and_never_below_min() {
        assert_eq!(plumpness(0, 8, 0.0), 1.0, "every morning starts full");
        assert_eq!(plumpness(4, 8, 0.5), 1.0);
        assert_eq!(plumpness(8, 8, 0.3), 1.0, "ahead of schedule");
        assert!(approx(plumpness(0, 8, 1.0), PLUMPNESS_MIN));
        assert!(approx(plumpness(2, 8, 0.75), 1.0 - (1.0 - PLUMPNESS_MIN) * 0.5));
        assert!(plumpness(3, 8, 0.75) > plumpness(2, 8, 0.75));
        assert_eq!(plumpness(0, 0, 1.0), 1.0);
        assert_eq!(plumpness(0, 8, f32::NAN), 1.0);
        assert!(approx(plumpness(0, 8, 5.0), PLUMPNESS_MIN));
        let cfg = ScheduleConfig::default();
        let forgot = plumpness(0, cfg.daily_goal_cups, expected_progress(&cfg, TimeOfDay::hm(16, 0)));
        assert!(forgot < PLUMPNESS_DRY, "a forgotten afternoon reads as dry");
    }

    #[test]
    fn throws_are_scary_before_level_3_and_fun_after() {
        assert_eq!(reaction_expression(EmotionEvent::Thrown, L1), Some(Expression::Panicked));
        assert_eq!(reaction_expression(EmotionEvent::Thrown, L2), Some(Expression::Panicked));
        assert_eq!(reaction_expression(EmotionEvent::Thrown, L3), Some(Expression::Laughing));
        assert_eq!(reaction_expression(EmotionEvent::Thrown, 4), Some(Expression::Laughing));
        assert_eq!(reaction_expression(EmotionEvent::Later, 4), None);
    }

    #[test]
    fn mood_names_round_trip() {
        for m in Mood::ALL {
            assert_eq!(Mood::parse(m.as_str()), Some(m));
        }
        assert_eq!(Mood::parse("angry"), None);
    }
}
