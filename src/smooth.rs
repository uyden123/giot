//! Pure helpers for smoother animation (docs/arch/architecture.md § Smooth motion): a stable layer rect, sub-pixel placement inside it, and a calmer `dt`.
//! The jank they remove: a layer that is re-sized every frame (its content bounds change with the pose) is a new bitmap and a new window size each time,
//! and an actor placed at integer pixels steps instead of gliding.

use crate::geom::{PointF, RectF, RectI};
use crate::tuning::{DT_SMOOTH_TAU_S, LAYER_GRID_PX, LAYER_SHRINK_DELAY_S};

/// Snaps `wanted` outward to a screen-aligned grid of `grid` px: the left/top edges round down, the right/bottom edges up, so the rect only changes when the content crosses a grid line.
pub fn quantize_rect(wanted: RectF, grid: i32) -> RectI {
    let g = grid.max(1) as f32;
    RectI::new(
        (wanted.left / g).floor() as i32 * grid.max(1),
        (wanted.top / g).floor() as i32 * grid.max(1),
        (wanted.right / g).ceil() as i32 * grid.max(1),
        (wanted.bottom / g).ceil() as i32 * grid.max(1),
    )
}

/// Where to draw an actor inside its layer: `world - origin` in f32, so a feet position keeps its fractional part while the window sits on whole pixels.
pub fn layer_local(world: PointF, rect: RectI) -> PointF {
    PointF::new(world.x - rect.left as f32, world.y - rect.top as f32)
}

/// One layer's rect over time: grid-snapped, growing at once (never clip content), shrinking only after `LAYER_SHRINK_DELAY_S` of being smaller.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayerFit {
    current: Option<RectI>,
    smaller_for_s: f32,
}

impl LayerFit {
    /// The rect to use this frame for content that needs `wanted`.
    pub fn fit(&mut self, wanted: RectF, dt: f32) -> RectI {
        let snapped = quantize_rect(wanted, LAYER_GRID_PX);
        let Some(current) = self.current else {
            self.current = Some(snapped);
            self.smaller_for_s = 0.0;
            return snapped;
        };
        let covers = current.left as f32 <= wanted.left
            && current.top as f32 <= wanted.top
            && current.right as f32 >= wanted.right
            && current.bottom as f32 >= wanted.bottom;
        if !covers {
            self.current = Some(snapped);
            self.smaller_for_s = 0.0;
            return snapped;
        }
        if snapped == current {
            self.smaller_for_s = 0.0;
            return current;
        }
        self.smaller_for_s += dt.max(0.0);
        if self.smaller_for_s >= LAYER_SHRINK_DELAY_S {
            self.current = Some(snapped);
            self.smaller_for_s = 0.0;
            return snapped;
        }
        current
    }

    /// The layer was hidden: the next `fit` starts fresh.
    pub fn reset(&mut self) {
        *self = LayerFit::default();
    }
}

/// Exponentially smoothed `dt` for motion integration: timer jitter (a 16 ms timer delivering 12 then 20 ms) stops showing as stutter, while a real stall still passes through
/// (a step above 3x the smoothed value is taken as it is).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DtSmoother {
    smoothed: f32,
}

impl Default for DtSmoother {
    fn default() -> Self {
        DtSmoother { smoothed: 0.0 }
    }
}

impl DtSmoother {
    pub fn step(&mut self, dt: f32) -> f32 {
        let dt = dt.max(0.0);
        if self.smoothed <= 0.0 || dt > self.smoothed * 3.0 {
            self.smoothed = dt;
            return dt;
        }
        let k = 1.0 - (-dt / DT_SMOOTH_TAU_S).exp();
        self.smoothed += (dt - self.smoothed) * k;
        self.smoothed
    }
}

/// `LAYER_GRID_PX`, `LAYER_SHRINK_DELAY_S` and `DT_SMOOTH_TAU_S` are the tuning values; kept referenced here so the contract is in one place.
pub const TUNING: (i32, f32, f32) = (LAYER_GRID_PX, LAYER_SHRINK_DELAY_S, DT_SMOOTH_TAU_S);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_placement_keeps_the_fraction() {
        let p = layer_local(PointF::new(100.25, 50.75), RectI::new(64, 32, 200, 100));
        assert!((p.x - 36.25).abs() < 1e-4 && (p.y - 18.75).abs() < 1e-4);
    }

    #[test]
    fn quantized_rect_contains_input_and_is_grid_aligned() {
        let w = RectF::new(-5.5, 10.2, 70.1, 99.9);
        let q = quantize_rect(w, 32);
        assert!(q.left as f32 <= w.left && q.top as f32 <= w.top && q.right as f32 >= w.right && q.bottom as f32 >= w.bottom);
        assert!([q.left, q.top, q.right, q.bottom].iter().all(|v| v % 32 == 0));
        assert_eq!(quantize_rect(RectF::new(32.0, 0.0, 64.0, 32.0), 32), RectI::new(32, 0, 64, 32));
    }

    #[test]
    fn fit_grows_at_once_and_shrinks_after_the_delay() {
        let mut fit = LayerFit::default();
        let small = RectF::new(0.0, 0.0, 40.0, 40.0);
        let big = RectF::new(0.0, 0.0, 100.0, 100.0);
        let a = fit.fit(small, 0.016);
        let b = fit.fit(big, 0.016);
        assert!(b.right > a.right && b.right >= 100);
        assert_eq!(fit.fit(small, 0.1), b);
        let mut r = b;
        for _ in 0..60 {
            r = fit.fit(small, 0.016);
        }
        assert_eq!(r, a);
    }

    #[test]
    fn dt_smoother_passes_a_stall_and_damps_jitter() {
        let mut s = DtSmoother::default();
        for _ in 0..200 {
            s.step(0.016);
        }
        assert!((s.step(0.5) - 0.5).abs() < 1e-6);
        let mut s = DtSmoother::default();
        for _ in 0..200 {
            s.step(0.016);
        }
        let (mut lo, mut hi) = (f32::MAX, 0.0f32);
        for i in 0..100 {
            let v = s.step(if i % 2 == 0 { 0.012 } else { 0.020 });
            lo = lo.min(v);
            hi = hi.max(v);
        }
        assert!(hi - lo < 0.004);
    }
}
