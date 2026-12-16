//! Easing and interpolation shared by every motion script (entrances, activities, hide-and-seek, scene actions).
//! `t` is a phase in 0..=1 unless stated.

use crate::geom::PointF;

pub fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn lerp_point(a: PointF, b: PointF, t: f32) -> PointF {
    PointF::new(lerp(a.x, b.x, t), lerp(a.y, b.y, t))
}

/// Overshoots then settles (the "ease-out-back" pop-out). 0 -> 0, 1 -> 1, peak ~1.1.
pub fn ease_out_back(t: f32) -> f32 {
    const C1: f32 = 1.701_58;
    const C3: f32 = C1 + 1.0;
    let u = clamp01(t) - 1.0;
    1.0 + C3 * u * u * u + C1 * u * u
}

pub fn ease_in_out(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * (3.0 - 2.0 * t)
}

/// Slow start with a small wind-up, overshoot at the end, settle (symmetric "ease-in-out-back"): 0 -> 0, 1 -> 1.
pub fn ease_in_out_back(t: f32) -> f32 {
    const C1: f32 = 1.701_58;
    const C2: f32 = C1 * 1.525;
    let t = clamp01(t);
    if t < 0.5 {
        (2.0 * t).powi(2) * ((C2 + 1.0) * 2.0 * t - C2) / 2.0
    } else {
        ((2.0 * t - 2.0).powi(2) * ((C2 + 1.0) * (2.0 * t - 2.0) + C2) + 2.0) / 2.0
    }
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - clamp01(t);
    1.0 - u * u * u
}

/// Phase of `elapsed` within a step of `duration` (both in the same unit), clamped to 0..=1.
pub fn progress(elapsed: f32, duration: f32) -> f32 {
    if duration <= 0.0 {
        1.0
    } else {
        clamp01(elapsed / duration)
    }
}

/// Damped oscillation for a swing (rope pendulum, sway): `amplitude * e^(-damping * t) * cos(2π t / period)`.
pub fn damped_swing(amplitude: f32, damping: f32, period_s: f32, t_s: f32) -> f32 {
    amplitude * (-damping * t_s).exp() * (std::f32::consts::TAU * t_s / period_s).cos()
}

/// One step of a damped spring chasing `target` (`omega` rad/s, `zeta` damping ratio), integrated in fixed substeps so the result barely depends on `dt`. Returns (position, velocity).
pub fn spring_step(pos: f32, vel: f32, target: f32, omega: f32, zeta: f32, dt: f32) -> (f32, f32) {
    const SUBSTEP_S: f32 = 1.0 / 240.0;
    let n = (dt.max(0.0) / SUBSTEP_S).ceil().max(1.0);
    let h = dt.max(0.0) / n;
    let (mut x, mut v) = (pos, vel);
    for _ in 0..n as usize {
        v += (omega * omega * (target - x) - 2.0 * zeta * omega * v) * h;
        x += v * h;
    }
    (x, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easings_hit_their_endpoints() {
        for f in [ease_out_back, ease_in_out, ease_out_cubic] {
            assert!(f(0.0).abs() < 1e-5);
            assert!((f(1.0) - 1.0).abs() < 1e-5);
        }
        assert!((0..=100).map(|i| ease_out_back(i as f32 / 100.0)).fold(0.0f32, f32::max) > 1.05);
        assert_eq!(progress(5.0, 0.0), 1.0);
        assert!(damped_swing(1.0, 1.0, 1.0, 3.0).abs() < 0.06);
    }

    #[test]
    fn back_ease_winds_up_overshoots_and_ends_at_one() {
        assert!(ease_in_out_back(0.0).abs() < 1e-5 && (ease_in_out_back(1.0) - 1.0).abs() < 1e-5);
        assert!((0..=100).map(|i| ease_in_out_back(i as f32 / 100.0)).fold(f32::MAX, f32::min) < -0.02);
        assert!((0..=100).map(|i| ease_in_out_back(i as f32 / 100.0)).fold(0.0f32, f32::max) > 1.02);
    }

    #[test]
    fn the_spring_settles_the_same_at_30_60_and_100_fps() {
        let at = |fps: f32| {
            let (mut x, mut v) = (0.0, 0.0);
            for _ in 0..(fps * 0.5) as usize {
                (x, v) = spring_step(x, v, 1.0, 14.0, 0.6, 1.0 / fps);
            }
            x
        };
        assert!((at(30.0) - at(100.0)).abs() < 0.02 && (at(60.0) - at(100.0)).abs() < 0.02);
        let (x, _) = (0..400).fold((0.0, 0.0), |(x, v), _| spring_step(x, v, 1.0, 14.0, 0.6, 0.01));
        assert!((x - 1.0).abs() < 0.01, "settles on the target");
    }
}
