//! Effect particles (hearts, sweat, Zzz, anger #, sparkles, tears, dizzy stars) as pure functions of time: no particle
//! state is stored, so a frame is fully determined by (kind, t, seed).
//! Layout is authored in logical px around `origin` (y down) and multiplied by `scale`. `bounds` covers both the
//! looping emitter and the one-shot burst of a kind; a test renders every kind over time and checks it.

use crate::anim::{clamp01, ease_out_back, ease_out_cubic};
use crate::character::expression::Particle;
use crate::geom::{PointF, RectF};
use crate::render::{fill, rgba, stroke};
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, PixmapMut, Transform};

type Rgb = (u8, u8, u8);

const HEART: Rgb = (255, 92, 138);
const HEART_INK: Rgb = (196, 38, 92);
const WATER: Rgb = (150, 215, 255);
const WATER_INK: Rgb = (58, 140, 210);
const ZZZ: Rgb = (72, 92, 150);
const ANGER: Rgb = (232, 60, 72);
const SPARK: Rgb = (255, 246, 182);
const SPARK_INK: Rgb = (240, 180, 40);
const STAR: Rgb = (255, 214, 64);
const STAR_INK: Rgb = (205, 135, 20);
const WHITE: Rgb = (255, 255, 255);

const HEART_PERIOD_S: f32 = 1.8;
const SWEAT_PERIOD_S: f32 = 1.6;
const ZZZ_PERIOD_S: f32 = 2.4;
const TEAR_PERIOD_S: f32 = 1.0;
const STARS_PERIOD_S: f32 = 1.3;

const HEART_BURST_S: f32 = 1.4;
const SPARKLE_BURST_S: f32 = 1.0;
const OTHER_BURST_S: f32 = 0.9;

/// Looping emitter around `origin` (pixmap px, usually above the head), `t` seconds since it started.
pub fn draw(pm: &mut PixmapMut<'_>, kind: Particle, origin: PointF, t: f32, scale: f32, seed: u32) {
    let Some(ts) = frame(origin, scale) else { return };
    if !t.is_finite() {
        return;
    }
    let t = t.max(0.0);
    match kind {
        Particle::Heart => loop_hearts(pm, ts, t, seed),
        Particle::Sweat => {
            let u = (t / SWEAT_PERIOD_S).fract();
            let s = 5.5 * (1.0 + 0.06 * (u * 2.0 * TAU).sin());
            glyph(pm, ts, Particle::Sweat, 24.0, 12.0 + 7.0 * smooth(u), s, 0.0, fade(u, 0.12, 0.2));
        }
        Particle::Zzz => {
            for i in 0..3 {
                let u = (t / ZZZ_PERIOD_S + i as f32 / 3.0).fract();
                let x = 4.0 + 30.0 * u + 2.5 * (u * TAU).sin();
                glyph(pm, ts, Particle::Zzz, x, -2.0 - 42.0 * u, 3.5 + 3.5 * u, 0.0, fade(u, 0.15, 0.3));
            }
        }
        Particle::Anger => {
            let s = 7.0 * (1.0 + 0.15 * (6.0 * t).sin().abs());
            glyph(pm, ts, Particle::Anger, 20.0, 4.0, s, 0.0, 1.0);
        }
        Particle::Sparkle => {
            for i in 0..4 {
                let ang = -PI + PI * (i as f32 + 0.5) / 4.0 + (rnd(seed, i, 1) - 0.5) * 0.4;
                let rad = 14.0 + 16.0 * rnd(seed, i, 2);
                let tw = (4.5 * t + rnd(seed, i, 3) * TAU).sin().max(0.0).powf(0.6);
                glyph(pm, ts, Particle::Sparkle, ang.cos() * rad, ang.sin() * rad - 4.0, 7.0 * tw, 0.0, 1.0);
            }
        }
        Particle::Tear => {
            for i in 0..2 {
                let u = (t / TEAR_PERIOD_S + 0.5 * i as f32).fract();
                glyph(pm, ts, Particle::Tear, 1.5 * u, 3.0 + 22.0 * u * u, 3.4, 0.0, fade(u, 0.1, 0.35));
            }
        }
        Particle::Stars => {
            for i in 0..3 {
                let th = TAU * t / STARS_PERIOD_S + i as f32 * TAU / 3.0;
                glyph(pm, ts, Particle::Stars, 24.0 * th.cos(), -4.0 + 7.0 * th.sin(), 5.2, th, 1.0);
            }
        }
    }
}

/// One-shot burst (e.g. sparkles when the plant grows), fading out by `burst_duration(kind)`.
pub fn draw_burst(pm: &mut PixmapMut<'_>, kind: Particle, origin: PointF, t: f32, scale: f32, seed: u32) {
    let Some(ts) = frame(origin, scale) else { return };
    if !t.is_finite() || t < 0.0 || t >= burst_duration(kind) {
        return;
    }
    let u = t / burst_duration(kind);
    match kind {
        Particle::Heart => {
            for i in 0..7 {
                let ang = (i as f32 - 3.0) * 0.36 + (rnd(seed, i, 4) - 0.5) * 0.16;
                let dist = 44.0 * ease_out_cubic(u);
                let s = (5.0 + 3.0 * rnd(seed, i, 5)) * ease_out_back((u * 4.0).min(1.0));
                let a = 1.0 - smooth(((u - 0.55) / 0.45).max(0.0));
                glyph(pm, ts, Particle::Heart, ang.sin() * dist, -ang.cos() * dist - 10.0 * u, s, 0.0, a);
            }
        }
        Particle::Sparkle => {
            for i in 0..8 {
                let ang = TAU * i as f32 / 8.0 + (rnd(seed, i, 6) - 0.5) * 0.3;
                let dist = 36.0 * ease_out_cubic(u);
                let tw = 0.6 + 0.4 * (18.0 * t + rnd(seed, i, 7) * TAU).sin().abs();
                let s = (3.0 + 5.0 * (1.0 - u)) * tw;
                let a = 1.0 - smooth(((u - 0.5) / 0.5).max(0.0));
                glyph(pm, ts, Particle::Sparkle, ang.cos() * dist, ang.sin() * dist, s, 0.0, a);
            }
        }
        other => {
            for i in 0..5 {
                let ang = (i as f32 - 2.0) * 0.55 + (rnd(seed, i, 8) - 0.5) * 0.1;
                let dist = 30.0 * ease_out_cubic(u);
                let s = 4.5 * ease_out_back((u * 3.0).min(1.0)).min(1.0);
                let a = 1.0 - smooth(((u - 0.5) / 0.5).max(0.0));
                glyph(pm, ts, other, ang.sin() * dist, -ang.cos() * dist, s, ang, a);
            }
        }
    }
}

/// Seconds.
pub fn burst_duration(kind: Particle) -> f32 {
    match kind {
        Particle::Heart => HEART_BURST_S,
        Particle::Sparkle => SPARKLE_BURST_S,
        Particle::Sweat | Particle::Zzz | Particle::Anger | Particle::Tear | Particle::Stars => OTHER_BURST_S,
    }
}

/// Extent of the emitter relative to `origin`, in px, so layers can reserve room.
pub fn bounds(kind: Particle, scale: f32) -> RectF {
    let s = if scale.is_finite() && scale > 0.0 { scale } else { 0.0 };
    let (l, t, r, b) = match kind {
        Particle::Heart => (-53.0, -67.0, 53.0, 11.0),
        Particle::Sweat => (-43.0, -45.0, 43.0, 29.0),
        Particle::Zzz => (-43.0, -53.0, 47.0, 10.0),
        Particle::Anger => (-43.0, -45.0, 43.0, 18.0),
        Particle::Sparkle => (-48.0, -48.0, 48.0, 48.0),
        Particle::Tear => (-43.0, -45.0, 43.0, 32.0),
        Particle::Stars => (-43.0, -45.0, 43.0, 12.0),
    };
    RectF::new(l * s, t * s, r * s, b * s)
}

fn frame(origin: PointF, scale: f32) -> Option<Transform> {
    let ok = origin.x.is_finite() && origin.y.is_finite() && scale.is_finite() && scale > 0.0 && scale < 64.0;
    ok.then(|| Transform::from_translate(origin.x, origin.y).pre_scale(scale, scale))
}

fn loop_hearts(pm: &mut PixmapMut<'_>, ts: Transform, t: f32, seed: u32) {
    for i in 0..3u32 {
        let cycle = t / HEART_PERIOD_S + i as f32 / 3.0;
        let u = cycle.fract();
        let n = cycle.floor() as u32;
        let x0 = (rnd(seed, i.wrapping_mul(97).wrapping_add(n), 1) - 0.5) * 24.0;
        let x = x0 + 4.0 * (u * TAU + i as f32).sin();
        let s = 6.0 + 3.0 * ease_out_cubic(u);
        glyph(pm, ts, Particle::Heart, x, -6.0 - 40.0 * u, s, 0.0, fade(u, 0.15, 0.3));
    }
}

/// One particle glyph of size `s` (logical half-size) centered at (x, y); `rot` radians for stars.
#[allow(clippy::too_many_arguments)]
fn glyph(pm: &mut PixmapMut<'_>, ts: Transform, kind: Particle, x: f32, y: f32, s: f32, rot: f32, a: f32) {
    if a <= 0.01 || s <= 0.05 {
        return;
    }
    match kind {
        Particle::Heart => {
            if let Some(p) = shape::heart(x, y, s) {
                fill(pm, &p, col(HEART, a), ts);
                stroke(pm, &p, col(HEART_INK, a), 1.3, ts);
            }
            if let Some(p) = shape::ellipse_at(x - 0.45 * s, y - 0.4 * s, 0.22 * s, 0.16 * s) {
                fill(pm, &p, col(WHITE, 0.85 * a), ts);
            }
        }
        Particle::Sweat | Particle::Tear => {
            if let Some(p) = shape::teardrop(x, y, s, 2.3 * s, 0.2) {
                fill(pm, &p, col(WATER, 0.95 * a), ts);
                stroke(pm, &p, col(WATER_INK, a), 1.1, ts);
            }
            if let Some(p) = shape::ellipse_at(x - 0.35 * s, y - 0.25 * s, 0.2 * s, 0.32 * s) {
                fill(pm, &p, col(WHITE, 0.9 * a), ts);
            }
        }
        Particle::Zzz => {
            let mut pb = tiny_skia::PathBuilder::new();
            pb.move_to(x - s, y - s);
            pb.line_to(x + s, y - s);
            pb.line_to(x - s, y + s);
            pb.line_to(x + s, y + s);
            if let Some(p) = pb.finish() {
                stroke(pm, &p, col(WHITE, 0.9 * a), 4.0, ts);
                stroke(pm, &p, col(ZZZ, a), 2.0, ts);
            }
        }
        Particle::Anger => {
            let mut pb = tiny_skia::PathBuilder::new();
            for q in 0..4 {
                let (sn, cs) = (q as f32 * PI / 2.0).sin_cos();
                let pt = |u: f32, v: f32| (x + (u * cs - v * sn) * s, y + (u * sn + v * cs) * s);
                let (ax, ay) = pt(0.25, 0.95);
                let (bx, by) = pt(0.25, 0.25);
                let (cx, cy) = pt(0.95, 0.25);
                pb.move_to(ax, ay);
                pb.quad_to(bx, by, cx, cy);
            }
            if let Some(p) = pb.finish() {
                stroke(pm, &p, col(WHITE, 0.9 * a), 4.4, ts);
                stroke(pm, &p, col(ANGER, a), 2.4, ts);
            }
        }
        Particle::Sparkle => {
            if let Some(p) = shape::sparkle(x, y, s) {
                fill(pm, &p, col(SPARK, a), ts);
                stroke(pm, &p, col(SPARK_INK, a), 1.0, ts);
            }
        }
        Particle::Stars => {
            if let Some(p) = shape::star(x, y, s, 0.45 * s, rot, 5) {
                fill(pm, &p, col(STAR, a), ts);
                stroke(pm, &p, col(STAR_INK, a), 1.1, ts);
            }
        }
    }
}

fn col(c: Rgb, a: f32) -> Color {
    rgba(c.0, c.1, c.2, (clamp01(a) * 255.0 + 0.5) as u8)
}

fn smooth(u: f32) -> f32 {
    let u = clamp01(u);
    u * u * (3.0 - 2.0 * u)
}

/// Alpha envelope over a 0..1 life: fades in over `fin`, out over the last `fout`.
fn fade(u: f32, fin: f32, fout: f32) -> f32 {
    clamp01(u / fin).min(clamp01((1.0 - u) / fout))
}

/// Stateless hash noise in 0..1 for particle `i`, channel `k`.
fn rnd(seed: u32, i: u32, k: u32) -> f32 {
    let mut h = seed ^ i.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Path primitives shared by the character art (body, face, accessories) and the particles.
pub(crate) mod shape {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    use tiny_skia::{Path, PathBuilder, Rect};

    pub(crate) fn ellipse_at(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
        Rect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0).and_then(PathBuilder::from_oval)
    }

    /// Appends an elliptical arc from angle `a0` to `a1` (radians, y down) as cubics; the pen must be at its start.
    pub(crate) fn arc(pb: &mut PathBuilder, cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32) {
        let sweep = a1 - a0;
        if !sweep.is_finite() {
            return;
        }
        let n = ((sweep.abs() / FRAC_PI_2).ceil() as usize).clamp(1, 16);
        let d = sweep / n as f32;
        let k = 4.0 / 3.0 * (d / 4.0).tan();
        let mut a = a0;
        for _ in 0..n {
            let b = a + d;
            let (sa, ca) = a.sin_cos();
            let (sb, cb) = b.sin_cos();
            pb.cubic_to(
                cx + rx * (ca - k * sa),
                cy + ry * (sa + k * ca),
                cx + rx * (cb + k * sb),
                cy + ry * (sb - k * cb),
                cx + rx * cb,
                cy + ry * sb,
            );
            a = b;
        }
    }

    /// The part of an ellipse below the horizontal line `cut_y` (an eye under its lid); `None` when fully covered.
    pub(crate) fn lidded_ellipse(cx: f32, cy: f32, rx: f32, ry: f32, cut_y: f32) -> Option<Path> {
        if rx.is_nan() || ry.is_nan() || rx <= 0.0 || ry <= 0.0 {
            return None;
        }
        if cut_y <= cy - ry {
            return ellipse_at(cx, cy, rx, ry);
        }
        if cut_y >= cy + ry * 0.98 {
            return None;
        }
        let a0 = ((cut_y - cy) / ry).clamp(-1.0, 1.0).asin();
        let mut pb = PathBuilder::new();
        pb.move_to(cx + rx * a0.cos(), cy + ry * a0.sin());
        arc(&mut pb, cx, cy, rx, ry, a0, PI - a0);
        pb.close();
        pb.finish()
    }

    /// `points`-pointed star, first point at angle `rot` from straight up.
    pub(crate) fn star(cx: f32, cy: f32, r_out: f32, r_in: f32, rot: f32, points: u32) -> Option<Path> {
        let n = points.max(2) * 2;
        let mut pb = PathBuilder::new();
        for i in 0..n {
            let r = if i % 2 == 0 { r_out } else { r_in };
            let a = rot - FRAC_PI_2 + TAU * i as f32 / n as f32;
            let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        pb.close();
        pb.finish()
    }

    /// Heart of half-width `s`: spans x ±s, y from -0.95 s to +0.85 s around (cx, cy).
    pub(crate) fn heart(cx: f32, cy: f32, s: f32) -> Option<Path> {
        let p = |x: f32, y: f32| (cx + x * s, cy + y * s);
        let mut pb = PathBuilder::new();
        let (x, y) = p(0.0, 0.85);
        pb.move_to(x, y);
        for seg in [
            [(-0.15, 0.6), (-1.0, 0.15), (-1.0, -0.35)],
            [(-1.0, -0.85), (-0.4, -1.0), (0.0, -0.55)],
            [(0.4, -1.0), (1.0, -0.85), (1.0, -0.35)],
            [(1.0, 0.15), (0.15, 0.6), (0.0, 0.85)],
        ] {
            let (ax, ay) = p(seg[0].0, seg[0].1);
            let (bx, by) = p(seg[1].0, seg[1].1);
            let (ex, ey) = p(seg[2].0, seg[2].1);
            pb.cubic_to(ax, ay, bx, by, ex, ey);
        }
        pb.close();
        pb.finish()
    }

    /// Water drop: round part of radius `r` centered at (cx, cy), point `tip` above the center. `bulge` 0 = straight
    /// sides tangent to the circle, up to ~1 = plump sides that meet the circle higher up.
    pub(crate) fn teardrop(cx: f32, cy: f32, r: f32, tip: f32, bulge: f32) -> Option<Path> {
        if r.is_nan() || r <= 0.0 {
            return None;
        }
        let tip = tip.max(r * 1.05);
        let a_t = -FRAC_PI_2 + (r / tip).clamp(-1.0, 1.0).acos();
        let a_j = a_t - 0.35 * bulge.clamp(0.0, 1.0);
        let (sj, cj) = a_j.sin_cos();
        let (jx, jy) = (cx + r * cj, cy + r * sj);
        let (tx, ty) = (cx, cy - tip);
        let d = 0.45 * ((jx - tx).powi(2) + (jy - ty).powi(2)).sqrt();
        let (tw, th) = (0.12 * r, 0.25 * (jy - ty));
        let mut pb = PathBuilder::new();
        pb.move_to(tx, ty);
        pb.cubic_to(tx + tw, ty + th, jx + d * sj, jy - d * cj, jx, jy);
        arc(&mut pb, cx, cy, r, r, a_j, PI - a_j);
        let lx = 2.0 * cx - jx;
        pb.cubic_to(lx - d * sj, jy - d * cj, tx - tw, ty + th, tx, ty);
        pb.close();
        pb.finish()
    }

    /// Four-pointed twinkle of half-size `s`.
    pub(crate) fn sparkle(cx: f32, cy: f32, s: f32) -> Option<Path> {
        let c = 0.12 * s;
        let mut pb = PathBuilder::new();
        pb.move_to(cx, cy - s);
        pb.quad_to(cx + c, cy - c, cx + s, cy);
        pb.quad_to(cx + c, cy + c, cx, cy + s);
        pb.quad_to(cx - c, cy + c, cx - s, cy);
        pb.quad_to(cx - c, cy - c, cx, cy - s);
        pb.close();
        pb.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    const KINDS: [Particle; 7] =
        [Particle::Heart, Particle::Sweat, Particle::Zzz, Particle::Anger, Particle::Sparkle, Particle::Tear, Particle::Stars];

    fn painted(pm: &Pixmap) -> Vec<(u32, u32)> {
        let w = pm.width();
        pm.data()
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, px)| px[3] > 0)
            .map(|(i, _)| (i as u32 % w, i as u32 / w))
            .collect()
    }

    fn render(kind: Particle, t: f32, scale: f32, burst: bool, seed: u32) -> (Pixmap, PointF) {
        let size = (240.0 * scale) as u32;
        let mut pm = Pixmap::new(size, size).unwrap();
        let origin = PointF::new(size as f32 * 0.5, size as f32 * 0.55);
        if burst {
            draw_burst(&mut pm.as_mut(), kind, origin, t, scale, seed);
        } else {
            draw(&mut pm.as_mut(), kind, origin, t, scale, seed);
        }
        (pm, origin)
    }

    #[test]
    fn every_pixel_stays_inside_bounds() {
        for kind in KINDS {
            for scale in [1.0, 1.75] {
                let b = bounds(kind, scale).inflate(1.0);
                let samples = (0..90).map(|i| (i as f32 * 0.037, false));
                let bursts = (0..40).map(|i| (i as f32 * burst_duration(kind) / 40.0, true));
                for (t, burst) in samples.chain(bursts) {
                    let (pm, o) = render(kind, t, scale, burst, 7);
                    for (x, y) in painted(&pm) {
                        let p = PointF::new(x as f32 + 0.5 - o.x, y as f32 + 0.5 - o.y);
                        assert!(b.contains(p), "{kind:?} t={t} burst={burst} scale={scale} pixel {p:?} outside {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_kind_draws_and_burst_ends() {
        for kind in KINDS {
            let lit = (0..30).any(|i| !painted(&render(kind, i as f32 * 0.1, 1.0, false, 3).0).is_empty());
            assert!(lit, "{kind:?} loop never drew");
            let mid = render(kind, burst_duration(kind) * 0.3, 1.0, true, 3).0;
            assert!(!painted(&mid).is_empty(), "{kind:?} burst drew nothing");
            let after = render(kind, burst_duration(kind) + 0.01, 1.0, true, 3).0;
            assert!(painted(&after).is_empty(), "{kind:?} burst outlived its duration");
        }
    }

    #[test]
    fn stateless_and_seeded() {
        let a = render(Particle::Sparkle, 1.3, 1.0, false, 11).0;
        let b = render(Particle::Sparkle, 1.3, 1.0, false, 11).0;
        let c = render(Particle::Sparkle, 1.3, 1.0, false, 12).0;
        assert_eq!(a.data(), b.data());
        assert_ne!(a.data(), c.data());
    }

    #[test]
    fn hearts_rise_over_time() {
        let mean_y = |t: f32| {
            let (pm, o) = render(Particle::Heart, t, 1.0, true, 5);
            let px = painted(&pm);
            px.iter().map(|&(_, y)| y as f32 - o.y).sum::<f32>() / px.len().max(1) as f32
        };
        assert!(mean_y(0.9) < mean_y(0.2) - 10.0);
    }

    #[test]
    fn degenerate_input_draws_nothing() {
        let mut pm = Pixmap::new(64, 64).unwrap();
        for (t, s) in [(f32::NAN, 1.0), (1.0, 0.0), (1.0, f32::INFINITY), (1.0, -2.0)] {
            draw(&mut pm.as_mut(), Particle::Heart, PointF::new(32.0, 32.0), t, s, 1);
            draw_burst(&mut pm.as_mut(), Particle::Sparkle, PointF::new(32.0, 32.0), t, s, 1);
        }
        draw(&mut pm.as_mut(), Particle::Zzz, PointF::new(f32::NAN, 3.0), 1.0, 1.0, 1);
        assert!(painted(&pm).is_empty());
        assert_eq!(bounds(Particle::Heart, f32::NAN), RectF::new(0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn lidded_ellipse_shrinks_as_lid_closes() {
        let area = |cut: f32| {
            let mut pm = Pixmap::new(40, 40).unwrap();
            if let Some(p) = shape::lidded_ellipse(20.0, 20.0, 10.0, 14.0, cut) {
                fill(&mut pm.as_mut(), &p, Color::BLACK, Transform::identity());
            }
            painted(&pm).len()
        };
        let (open, half, shut) = (area(0.0), area(20.0), area(34.0));
        assert!(open > half && half > shut);
        assert!((half as f32 / open as f32 - 0.5).abs() < 0.08);
        assert_eq!(shut, 0);
    }
}
