//! "Cửa sổ là sân chơi": choosing a window top as a floor (pure) and riding it while it moves.
//! `window_ride`, `WalkRoof` and landing depend on it, so its validity rules are stable.
//! Tests: picks the valid window; rejects maximized, minimized, cloaked, too close to the top.

use crate::character::Pose;
use crate::frame::{WindowInfo, WindowKey};
use crate::geom::{PointF, RectF};
use crate::tuning::{
    PLATFORM_HEADROOM, RIDE_FLING_ACCEL_LOGICAL, TOP_CYCLE_S, TOP_LIE_CHANCE, TOP_REST_S, TOP_SIT_S, TOP_STEP_PERIOD_S, TOP_SWING_PERIOD_S, TOP_WALK_S,
    TOP_WALK_SPEED_LOGICAL, TOP_WALK_SPEED_MIN_SHARE,
};
use std::f32::consts::TAU;

/// Visible, not minimized/maximized/cloaked, top edge at least `PLATFORM_HEADROOM * actor_h` below the work-area
/// top and above its bottom, at least `actor_w` of the top edge inside the work area, and the middle of that
/// stretch not covered by a higher-z window. A monitor-sized window (desktop host, borderless fullscreen) fails the
/// headroom rule.
pub fn is_valid_platform(w: &WindowInfo, all: &[WindowInfo], work: RectF, actor: (f32, f32)) -> bool {
    if !w.visible || w.minimized || w.maximized || w.cloaked || w.frame.is_empty() {
        return false;
    }
    let top = w.frame.top;
    if top - work.top < PLATFORM_HEADROOM * actor.1 || top >= work.bottom {
        return false;
    }
    let (left, right) = (w.frame.left.max(work.left), w.frame.right.min(work.right));
    if right - left < actor.0 {
        return false;
    }
    let probe = PointF::new((left + right) * 0.5, top + 1.0);
    !all.iter().any(|o| o.key != w.key && o.z < w.z && o.visible && !o.minimized && !o.cloaked && o.frame.contains(probe))
}

/// Best platform: the foreground window when valid, else the highest-z (lowest `z`) valid one.
pub fn choose_platform(windows: &[WindowInfo], work: RectF, actor: (f32, f32)) -> Option<WindowInfo> {
    let valid = |w: &&WindowInfo| is_valid_platform(w, windows, work, actor);
    windows.iter().filter(valid).find(|w| w.foreground).or_else(|| windows.iter().filter(valid).min_by_key(|w| w.z)).copied()
}

/// While falling from `prev_feet` to `feet`, the valid window whose top edge was crossed (the highest edge first).
pub fn landing(windows: &[WindowInfo], work: RectF, actor: (f32, f32), prev_feet: PointF, feet: PointF) -> Option<WindowInfo> {
    if feet.y <= prev_feet.y {
        return None;
    }
    windows
        .iter()
        .filter(|w| prev_feet.y <= w.frame.top && feet.y >= w.frame.top && feet.x >= w.frame.left && feet.x < w.frame.right)
        .filter(|w| is_valid_platform(w, windows, work, actor))
        .min_by(|a, b| a.frame.top.total_cmp(&b.frame.top))
        .copied()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LostReason {
    Closed,
    Minimized,
    Maximized,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RideOutcome {
    /// Standing; `sway` in radians follows the window's acceleration.
    Steady { feet: PointF, sway: f32 },
    /// Window accelerated past `RIDE_FLING_ACCEL_LOGICAL`: launched with `vel` ("{ten} lái ẩu quá!").
    Flung { feet: PointF, vel: PointF },
    /// Floor vanished ("Ủa? Sàn đâu rồi?!").
    Lost { feet: PointF, reason: LostReason },
}

/// Weight of the newest frame in the smoothed window velocity (frame re-reads are jittery).
const VEL_SMOOTHING: f32 = 0.5;
const MAX_SWAY_RAD: f32 = 0.5;

/// Riding state on one window; feet x is kept relative to the window's left edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    pub key: WindowKey,
    /// Feet x minus frame.left.
    pub offset_x: f32,
    last_frame: RectF,
    vel: PointF,
    sway: f32,
    seen_frames: u32,
}

impl Ride {
    pub fn start(w: &WindowInfo, feet_x: f32) -> Ride {
        Ride { key: w.key, offset_x: feet_x - w.frame.left, last_frame: w.frame, vel: PointF::default(), sway: 0.0, seen_frames: 0 }
    }

    /// `current` = this frame's re-read of the window (`None` = closed).
    pub fn track(&mut self, current: Option<&WindowInfo>, dt: f32, scale: f32) -> RideOutcome {
        let lost = |frame: &RectF, reason| RideOutcome::Lost { feet: PointF::new(frame.left + self.offset_x, frame.top), reason };
        let Some(w) = current else { return lost(&self.last_frame, LostReason::Closed) };
        if w.minimized {
            return lost(&self.last_frame, LostReason::Minimized);
        }
        if w.maximized {
            return lost(&self.last_frame, LostReason::Maximized);
        }
        if !w.visible || w.cloaked {
            return lost(&self.last_frame, LostReason::Hidden);
        }
        let feet = self.feet(&w.frame);
        if dt > 0.0 {
            let raw = PointF::new((w.frame.left - self.last_frame.left) / dt, (w.frame.top - self.last_frame.top) / dt);
            let vel = PointF::new(self.vel.x + (raw.x - self.vel.x) * VEL_SMOOTHING, self.vel.y + (raw.y - self.vel.y) * VEL_SMOOTHING);
            let accel = PointF::new((vel.x - self.vel.x) / dt, (vel.y - self.vel.y) / dt);
            self.vel = vel;
            self.last_frame = w.frame;
            self.seen_frames += 1;
            let limit = RIDE_FLING_ACCEL_LOGICAL * scale;
            if self.seen_frames > 1 && accel.len() > limit {
                return RideOutcome::Flung { feet, vel };
            }
            let target = (-accel.x / limit * MAX_SWAY_RAD).clamp(-MAX_SWAY_RAD, MAX_SWAY_RAD);
            self.sway += (target - self.sway) * (dt * 10.0).min(1.0);
        }
        RideOutcome::Steady { feet, sway: self.sway }
    }

    pub fn feet(&self, frame: &RectF) -> PointF {
        PointF::new(frame.left + self.offset_x, frame.top)
    }

    /// Feet offsets (from `frame.left`) that keep the whole actor on the window top and inside the work area.
    pub fn span(frame: &RectF, work: &RectF, actor_w: f32) -> (f32, f32) {
        let half = actor_w * 0.5;
        ((work.left + half - frame.left).max(half), (work.right - half - frame.left).min(frame.width() - half))
    }
}

/// One frame of standing on a window top (`top_stand`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TopStand {
    pub x: f32,
    /// Where the cycle's walk starts and ends (`base` pulled into the span): a bubble anchored here stays put while she walks.
    pub home: f32,
    pub pose: Pose,
    pub flip_x: bool,
}

/// A stable pseudo-random value in `[0, 1)` for one (seed, cycle, purpose).
fn roll(seed: u32, cycle: u32, salt: u32) -> f32 {
    let mut z = (u64::from(seed) << 32 | u64::from(cycle)).wrapping_add(u64::from(salt).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// Mirrors `u` back into `[lo, hi]` like a ball between two walls; the second value is -1 while the unfolded path runs against the real direction.
fn fold(u: f32, lo: f32, hi: f32) -> (f32, f32) {
    let len = hi - lo;
    let m = (u - lo).rem_euclid(2.0 * len);
    if m <= len {
        (lo + m, 1.0)
    } else {
        (lo + 2.0 * len - m, -1.0)
    }
}

/// Standing on a window top `t` seconds after settling, as a pure schedule shared by every path that stands there: each `TOP_CYCLE_S` cycle walks out, sits swinging, walks back to `base`, then rests sitting or lying on the belly.
/// `span` and `base` are in one coordinate (feet x, or an offset from the window's left edge); the walk turns at the span ends. `scale` converts the logical walking speed.
pub fn top_stand(t: f32, span: (f32, f32), base: f32, seed: u32, scale: f32) -> TopStand {
    let (lo, hi) = span;
    let t = t.max(0.0);
    let cycle = (t / TOP_CYCLE_S).floor();
    let local = t - cycle * TOP_CYCLE_S;
    let n = cycle as u32;
    let swing = Pose::Sit { swing: (TAU * t / TOP_SWING_PERIOD_S).sin() };
    if hi - lo < 1.0 {
        let x = (lo + hi) * 0.5;
        let lying = local >= TOP_CYCLE_S - TOP_REST_S && roll(seed, n, 2) < TOP_LIE_CHANCE;
        return TopStand { x, home: x, pose: if lying { Pose::LieDown } else { swing }, flip_x: false };
    }
    let home = base.clamp(lo, hi);
    let dir = if roll(seed, n, 0) < 0.5 { -1.0 } else { 1.0 };
    let speed = TOP_WALK_SPEED_LOGICAL * scale * (TOP_WALK_SPEED_MIN_SHARE + (1.0 - TOP_WALK_SPEED_MIN_SHARE) * roll(seed, n, 1));
    let reach = speed * TOP_WALK_S;
    let at = |reach_now: f32, heading: f32, pose: Pose| {
        let (x, side) = fold(home + dir * reach_now, lo, hi);
        TopStand { x, home, pose, flip_x: heading * side < 0.0 }
    };
    let walking = |tau: f32| Pose::Walk { phase: (tau / TOP_STEP_PERIOD_S).fract() };
    let back_from = TOP_WALK_S + TOP_SIT_S;
    if local < TOP_WALK_S {
        at(speed * local, dir, walking(local))
    } else if local < back_from {
        at(reach, dir, swing)
    } else if local < back_from + TOP_WALK_S {
        let tau = local - back_from;
        at(reach - speed * tau, -dir, walking(tau))
    } else if roll(seed, n, 2) < TOP_LIE_CHANCE {
        at(0.0, -dir, Pose::LieDown)
    } else {
        at(0.0, -dir, swing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: RectF = RectF::new(0.0, 0.0, 1920.0, 1040.0);
    const ACTOR: (f32, f32) = (100.0, 140.0);

    fn win(key: isize, frame: RectF, z: u16) -> WindowInfo {
        WindowInfo { key: WindowKey(key), frame, visible: true, minimized: false, maximized: false, cloaked: false, foreground: false, z }
    }

    #[test]
    fn picks_valid_window_and_rejects_bad_ones() {
        let good = win(1, RectF::new(200.0, 400.0, 900.0, 900.0), 3);
        let elsewhere = RectF::new(1000.0, 500.0, 1800.0, 900.0);
        let mut maxed = win(2, elsewhere, 0);
        maxed.maximized = true;
        let mut mini = win(3, elsewhere, 1);
        mini.minimized = true;
        let mut cloaked = win(4, elsewhere, 2);
        cloaked.cloaked = true;
        let near_top = win(5, RectF::new(1000.0, 100.0, 1800.0, 900.0), 4);
        let all = [good, maxed, mini, cloaked, near_top];
        assert_eq!(choose_platform(&all, WORK, ACTOR).map(|w| w.key), Some(WindowKey(1)));
        for w in &all[1..] {
            assert!(!is_valid_platform(w, &all, WORK, ACTOR), "{:?}", w.key);
        }
    }

    #[test]
    fn foreground_wins_and_covered_top_is_rejected() {
        let mut fg = win(1, RectF::new(1000.0, 500.0, 1600.0, 900.0), 2);
        fg.foreground = true;
        let top = win(2, RectF::new(100.0, 400.0, 600.0, 900.0), 0);
        let covered = win(3, RectF::new(150.0, 450.0, 550.0, 950.0), 1);
        let all = [fg, top, covered];
        assert_eq!(choose_platform(&all, WORK, ACTOR).map(|w| w.key), Some(WindowKey(1)));
        assert!(!is_valid_platform(&covered, &all, WORK, ACTOR));
        let desktop = win(9, RectF::new(0.0, 0.0, 1920.0, 1080.0), 5);
        assert!(!is_valid_platform(&desktop, &[desktop], WORK, ACTOR));
    }

    #[test]
    fn lands_on_crossed_top_edge() {
        let w = win(1, RectF::new(200.0, 500.0, 900.0, 900.0), 0);
        assert_eq!(landing(&[w], WORK, ACTOR, PointF::new(400.0, 480.0), PointF::new(400.0, 520.0)).map(|w| w.key), Some(WindowKey(1)));
        assert_eq!(landing(&[w], WORK, ACTOR, PointF::new(100.0, 480.0), PointF::new(100.0, 520.0)), None);
        assert_eq!(landing(&[w], WORK, ACTOR, PointF::new(400.0, 520.0), PointF::new(400.0, 480.0)), None);
    }

    #[test]
    fn ride_follows_loses_and_flings() {
        let mut w = win(1, RectF::new(200.0, 500.0, 900.0, 900.0), 0);
        let mut ride = Ride::start(&w, 300.0);
        assert!(matches!(ride.track(Some(&w), 0.033, 1.0), RideOutcome::Steady { feet, .. } if feet == PointF::new(300.0, 500.0)));
        w.frame = w.frame.translate(2.0, 0.0);
        assert!(matches!(ride.track(Some(&w), 0.033, 1.0), RideOutcome::Steady { .. }));
        w.frame = w.frame.translate(400.0, 0.0);
        assert!(matches!(ride.track(Some(&w), 0.033, 1.0), RideOutcome::Flung { .. }));
        w.minimized = true;
        assert!(matches!(ride.track(Some(&w), 0.033, 1.0), RideOutcome::Lost { reason: LostReason::Minimized, .. }));
        assert!(matches!(ride.track(None, 0.033, 1.0), RideOutcome::Lost { reason: LostReason::Closed, .. }));
    }

    fn valid(w: &WindowInfo, all: &[WindowInfo]) -> bool {
        is_valid_platform(w, all, WORK, ACTOR)
    }

    #[test]
    fn no_valid_window_means_no_platform() {
        let frame = RectF::new(200.0, 400.0, 900.0, 900.0);
        let mut hidden = win(1, frame, 0);
        hidden.visible = false;
        let mut maxed = win(2, frame, 1);
        maxed.maximized = true;
        let empty = win(3, RectF::new(500.0, 500.0, 500.0, 900.0), 2);
        assert_eq!(choose_platform(&[hidden, maxed, empty], WORK, ACTOR), None);
        assert_eq!(choose_platform(&[], WORK, ACTOR), None);
    }

    #[test]
    fn too_close_to_the_top_is_rejected_at_the_headroom_boundary() {
        let headroom = PLATFORM_HEADROOM * ACTOR.1;
        let at = |work: RectF, top: f32| win(1, RectF::new(work.left + 200.0, top, work.left + 900.0, top + 300.0), 0);
        let top_taskbar = RectF::new(-1280.0, 40.0, 0.0, 1024.0);
        for work in [WORK, top_taskbar] {
            let ok = at(work, work.top + headroom);
            assert!(is_valid_platform(&ok, &[ok], work, ACTOR), "{work:?}");
            let close = at(work, work.top + headroom - 1.0);
            assert!(!is_valid_platform(&close, &[close], work, ACTOR), "{work:?}");
        }
        let below_work = at(WORK, WORK.bottom);
        assert!(!valid(&below_work, &[below_work]), "top edge under the taskbar");
    }

    #[test]
    fn needs_an_actor_wide_stretch_of_top_edge_on_screen() {
        let mostly_off = win(1, RectF::new(-600.0, 400.0, WORK.left + ACTOR.0 - 1.0, 900.0), 0);
        assert!(!valid(&mostly_off, &[mostly_off]));
        let just_enough = win(2, RectF::new(-600.0, 400.0, WORK.left + ACTOR.0, 900.0), 0);
        assert!(valid(&just_enough, &[just_enough]));
        let narrow = win(3, RectF::new(500.0, 400.0, 500.0 + ACTOR.0 - 1.0, 900.0), 0);
        assert!(!valid(&narrow, &[narrow]));
    }

    #[test]
    fn only_a_visible_higher_window_over_the_middle_covers_the_top() {
        let base = win(1, RectF::new(100.0, 400.0, 700.0, 900.0), 2);
        let over = RectF::new(300.0, 350.0, 500.0, 600.0);
        let cover = win(2, over, 0);
        assert!(!valid(&base, &[base, cover]));
        let mut mini = cover;
        mini.minimized = true;
        let mut cloaked = cover;
        cloaked.cloaked = true;
        let mut hidden = cover;
        hidden.visible = false;
        let behind = win(2, over, 3);
        let at_the_end = win(2, RectF::new(100.0, 350.0, 200.0, 600.0), 0);
        for other in [mini, cloaked, hidden, behind, at_the_end] {
            assert!(valid(&base, &[base, other]), "{other:?}");
        }
    }

    #[test]
    fn invalid_foreground_falls_back_to_the_topmost_valid_window() {
        let mut fg = win(1, RectF::new(100.0, 300.0, 700.0, 900.0), 0);
        fg.foreground = true;
        fg.maximized = true;
        let lower = win(2, RectF::new(800.0, 400.0, 1200.0, 900.0), 4);
        let higher = win(3, RectF::new(1300.0, 500.0, 1800.0, 900.0), 1);
        assert_eq!(choose_platform(&[fg, lower, higher], WORK, ACTOR).map(|w| w.key), Some(WindowKey(3)));
        fg.maximized = false;
        assert_eq!(choose_platform(&[lower, higher, fg], WORK, ACTOR).map(|w| w.key), Some(WindowKey(1)));
    }

    #[test]
    fn landing_takes_the_highest_crossed_valid_edge() {
        let upper = win(1, RectF::new(200.0, 500.0, 900.0, 900.0), 1);
        let lower = win(2, RectF::new(350.0, 520.0, 450.0, 950.0), 0);
        let all = [lower, upper];
        let fall = |all: &[WindowInfo], from: f32, to: f32, x: f32| landing(all, WORK, ACTOR, PointF::new(x, from), PointF::new(x, to)).map(|w| w.key);
        assert_eq!(fall(&all, 490.0, 530.0, 400.0), Some(WindowKey(1)));
        let mut maxed = upper;
        maxed.maximized = true;
        assert_eq!(fall(&[lower, maxed], 490.0, 530.0, 400.0), Some(WindowKey(2)));
        assert_eq!(fall(&all, 500.0, 501.0, 600.0), Some(WindowKey(1)), "starting exactly on the edge");
        assert_eq!(fall(&all, 490.0, 510.0, 900.0), None, "right edge is exclusive");
        assert_eq!(fall(&all, 501.0, 515.0, 600.0), None, "already below the edge");
    }

    #[test]
    fn ride_follows_gentle_moves_and_reports_every_loss() {
        let mut w = win(1, RectF::new(200.0, 500.0, 900.0, 900.0), 0);
        let mut ride = Ride::start(&w, 300.0);
        for _ in 0..10 {
            w.frame = w.frame.translate(5.0, -3.0);
            let RideOutcome::Steady { feet, .. } = ride.track(Some(&w), 0.033, 1.0) else { panic!("gentle move lost the rider") };
            assert_eq!(feet, PointF::new(w.frame.left + 100.0, w.frame.top));
        }
        let last = w.frame;
        let lost = |mutate: fn(&mut WindowInfo)| {
            let mut ride = ride;
            let mut gone = w;
            mutate(&mut gone);
            gone.frame = gone.frame.translate(300.0, 300.0);
            ride.track(Some(&gone), 0.033, 1.0)
        };
        assert_eq!(lost(|g| g.maximized = true), RideOutcome::Lost { feet: PointF::new(last.left + 100.0, last.top), reason: LostReason::Maximized });
        assert!(matches!(lost(|g| g.cloaked = true), RideOutcome::Lost { reason: LostReason::Hidden, .. }));
        assert!(matches!(lost(|g| g.visible = false), RideOutcome::Lost { reason: LostReason::Hidden, .. }));
    }

    #[test]
    fn first_reading_never_flings_and_sway_leans_against_acceleration() {
        let mut w = win(1, RectF::new(200.0, 500.0, 900.0, 900.0), 0);
        let mut ride = Ride::start(&w, 300.0);
        w.frame = w.frame.translate(400.0, 0.0);
        assert!(matches!(ride.track(Some(&w), 0.033, 1.0), RideOutcome::Steady { .. }), "no velocity history yet");

        let mut w = win(1, RectF::new(200.0, 500.0, 900.0, 900.0), 0);
        let mut ride = Ride::start(&w, 300.0);
        ride.track(Some(&w), 0.033, 1.0);
        w.frame = w.frame.translate(4.0, 0.0);
        let RideOutcome::Steady { sway, .. } = ride.track(Some(&w), 0.033, 1.0) else { panic!("gentle push flung") };
        assert!(sway < 0.0 && sway > -MAX_SWAY_RAD, "sway {sway}");
        let RideOutcome::Flung { .. } = ride.track(Some(&w), 0.033, 0.01) else { panic!("a tiny scale makes any change a fling") };
    }

    const FRAME: f32 = 1.0 / 30.0;

    fn stand_run(span: (f32, f32), base: f32, seed: u32, seconds: f32) -> Vec<TopStand> {
        (0..(seconds / FRAME) as usize).map(|i| top_stand(i as f32 * FRAME, span, base, seed, 1.0)).collect()
    }

    #[test]
    fn top_stand_walks_sits_swinging_and_now_and_then_lies_down() {
        let run = stand_run((50.0, 650.0), 300.0, 1, 10.0 * TOP_CYCLE_S);
        assert!(run.iter().any(|s| matches!(s.pose, Pose::Walk { .. })));
        assert!(run.iter().any(|s| matches!(s.pose, Pose::Sit { .. })));
        let lying = run.iter().filter(|s| s.pose == Pose::LieDown).count();
        assert!(lying > 0 && lying < run.len() / 2, "lies down sometimes, mostly not: {lying} of {}", run.len());
        let first_cycle = &run[..(TOP_CYCLE_S / FRAME) as usize - 1];
        assert!(first_cycle.iter().any(|s| matches!(s.pose, Pose::Walk { .. })) && first_cycle.iter().any(|s| matches!(s.pose, Pose::Sit { .. })));
    }

    #[test]
    fn top_stand_walks_out_and_back_and_stays_inside_the_span() {
        let span = (50.0, 650.0);
        let run = stand_run(span, 300.0, 3, 6.0 * TOP_CYCLE_S);
        assert!(run.iter().all(|s| (span.0..=span.1).contains(&s.x)));
        let walking: Vec<&TopStand> = run.iter().filter(|s| matches!(s.pose, Pose::Walk { .. })).collect();
        assert!(walking.iter().any(|s| s.flip_x) && walking.iter().any(|s| !s.flip_x), "both headings");
        let xs: Vec<f32> = run.iter().map(|s| s.x).collect();
        assert!(xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min) > 20.0);
        let cycle_end = top_stand(TOP_CYCLE_S - 0.001, span, 300.0, 3, 1.0);
        assert!((cycle_end.x - 300.0).abs() < 0.5, "back where the cycle began");
        assert!(run.iter().all(|s| s.home == 300.0));
    }

    #[test]
    fn top_stand_turns_at_the_ends_of_a_narrow_span() {
        let span = (100.0, 150.0);
        let mut turned_mid_walk = false;
        for seed in 0..12 {
            let run = stand_run(span, 125.0, seed, 3.0 * TOP_CYCLE_S);
            assert!(run.iter().all(|s| (span.0..=span.1).contains(&s.x)), "seed {seed}");
            turned_mid_walk |= run.windows(2).any(|p| matches!(p[0].pose, Pose::Walk { .. }) && matches!(p[1].pose, Pose::Walk { .. }) && p[0].flip_x != p[1].flip_x);
        }
        assert!(turned_mid_walk, "a walk longer than the span reverses at the wall");
        let pinned = stand_run((200.0, 200.0), 500.0, 1, TOP_CYCLE_S);
        assert!(pinned.iter().all(|s| s.x == 200.0 && !matches!(s.pose, Pose::Walk { .. })), "no room: stays put");
    }

    #[test]
    fn top_stand_is_deterministic_per_seed_and_varies_between_seeds() {
        let a = stand_run((50.0, 650.0), 300.0, 7, 4.0 * TOP_CYCLE_S);
        assert_eq!(a, stand_run((50.0, 650.0), 300.0, 7, 4.0 * TOP_CYCLE_S));
        assert_ne!(a, stand_run((50.0, 650.0), 300.0, 8, 4.0 * TOP_CYCLE_S));
    }

    #[test]
    fn top_span_keeps_the_actor_on_the_window_and_the_work_area() {
        let work = RectF::new(0.0, 0.0, 1000.0, 800.0);
        assert_eq!(Ride::span(&RectF::new(200.0, 300.0, 900.0, 700.0), &work, 100.0), (50.0, 650.0));
        assert_eq!(Ride::span(&RectF::new(-300.0, 300.0, 1200.0, 700.0), &work, 100.0), (350.0, 1250.0));
    }
}
