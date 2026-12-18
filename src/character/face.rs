//! Shared chibi face drawing (eyes, pupils that follow the cursor, blink, mouth, brows, blush) so every actor
//! shows the same expression system, cast drawing included.
//! Sizes derive from `eye_r`: eyes are 0.8 r wide and r tall (radii), brows sit 1.4 r above the eye line,
//! blush 1 r below it, the mouth is about one `eye_r` wide.

use super::expression::{Brows, Eyes, ExpressionParams, Mouth};
use crate::anim::clamp01;
use crate::geom::PointF;
use crate::render::particles::shape;
use crate::render::{fill, kit, stroke};
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, GradientStop, LinearGradient, PathBuilder, PixmapMut, Point, SpreadMode, Transform};

/// Face layout in pixmap px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceGeom {
    /// Midpoint between the eyes.
    pub center: PointF,
    /// Half distance between eye centers.
    pub eye_dx: f32,
    pub eye_r: f32,
    /// Mouth center below `center`.
    pub mouth_dy: f32,
    pub rotation: f32,
    /// Ink color for outlines (each actor passes its own).
    pub ink: Color,
}

/// `look` = pupil direction (-1..=1), `blink` 0 open .. 1 closed, `t` for animated eyes (swirl, star twinkle).
pub fn draw_face(pm: &mut PixmapMut<'_>, g: &FaceGeom, p: &ExpressionParams, look: PointF, blink: f32, t: f32) {
    draw_face_with(pm, g, p, look, blink, t, Transform::identity(), 1.0);
}

/// `draw_face` in the coordinate space of `base` (e.g. an actor's body transform, so the face squashes and flips with
/// the body) with every color multiplied by `alpha`. `look` is in that space too. `Eyes::Glance` pins the pupils to
/// the side of `look.x` (0 counts as +x).
///
/// `p.turn` turns the head toward +x: features wrap around a round head, so the far eye narrows and anything that
/// rotates past the edge is hidden, while the eye midpoint stays at `center`. To seat the turned face on its body an
/// actor moves `center` by `turn_offset`.
#[allow(clippy::too_many_arguments)]
pub fn draw_face_with(
    pm: &mut PixmapMut<'_>,
    g: &FaceGeom,
    p: &ExpressionParams,
    look: PointF,
    blink: f32,
    t: f32,
    base: Transform,
    alpha: f32,
) {
    let r = g.eye_r;
    let finite = [g.center.x, g.center.y, g.eye_dx, g.mouth_dy, g.rotation, t].iter().all(|v| v.is_finite());
    if !(finite && r.is_finite() && r > 0.0) {
        return;
    }
    let alpha = if alpha.is_finite() { clamp01(alpha) } else { 0.0 };
    if alpha <= 0.0 {
        return;
    }
    let ts = base.pre_translate(g.center.x, g.center.y).pre_rotate(g.rotation.to_degrees());
    let f = Face {
        ts,
        r,
        ink: g.ink,
        alpha,
        look: PointF::new(unit(look.x), unit(look.y)),
        blink: if blink.is_finite() { clamp01(blink) } else { 0.0 },
        t,
        head: HeadTurn::new(g.eye_dx, r, p.turn),
    };
    f.cheeks(pm, g.eye_dx, p.blush, p.puff_cheeks);
    for side in [-1.0, 1.0] {
        if let Some(ts) = f.at(side * g.eye_dx, 0.0) {
            f.eye(pm, p.eyes, ts, side);
            f.brow(pm, p.brows, ts, side);
        }
    }
    f.mouth(pm, p.mouth, g.mouth_dy);
}

/// How far `ExpressionParams::turn` carries the eye midpoint toward +x on a round head, in face px.
pub fn turn_offset(eye_dx: f32, eye_r: f32, turn: f32) -> f32 {
    HeadTurn::new(eye_dx, eye_r, turn).mid
}

/// Head radius a turned face wraps around, in units of `eye_dx + eye_r`; a little inside the silhouette so the far
/// eye never crosses the body outline.
const HEAD_ROUND: f32 = 1.3;
/// Head rotation at `turn` 1, radians; the half turn (0.5) is a three-quarter view.
const FULL_TURN: f32 = 1.45;
/// Features whose surface faces the viewer less than this (cosine) have rotated around the back.
const EDGE_COS: f32 = 0.15;

#[derive(Clone, Copy)]
struct HeadTurn {
    angle: f32,
    radius: f32,
    /// Eye midpoint's travel toward +x.
    mid: f32,
}

impl HeadTurn {
    fn new(eye_dx: f32, eye_r: f32, turn: f32) -> HeadTurn {
        let angle = if turn.is_finite() { clamp01(turn) * FULL_TURN } else { 0.0 };
        let radius = HEAD_ROUND * (eye_dx.abs() + eye_r.abs());
        if angle <= 0.0 || !radius.is_finite() || radius <= 0.0 {
            return HeadTurn { angle: 0.0, radius: 1.0, mid: 0.0 };
        }
        let eye = (eye_dx / radius).clamp(-1.0, 1.0).asin();
        HeadTurn { angle, radius, mid: radius * angle.sin() * eye.cos() }
    }
}

fn unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

const WHITE: (u8, u8, u8) = (255, 255, 255);
const BLUSH: (u8, u8, u8) = (255, 118, 150);
const BLUSH_LINE: (u8, u8, u8) = (232, 78, 112);
const PUFF: (u8, u8, u8) = (255, 172, 192);
const MOUTH: (u8, u8, u8) = (122, 36, 58);
const TONGUE: (u8, u8, u8) = (255, 128, 146);
const STAR_GOLD: (u8, u8, u8) = (255, 214, 64);
const TEAR_POOL: (u8, u8, u8) = (168, 220, 255);
const IRIS_GLOW: (u8, u8, u8) = (96, 156, 230);

struct Face {
    ts: Transform,
    r: f32,
    ink: Color,
    alpha: f32,
    look: PointF,
    blink: f32,
    t: f32,
    head: HeadTurn,
}

impl Face {
    /// Frame of a feature authored at face point (`x0`, `y0`), foreshortened by the head turn; `None` once it has
    /// rotated around the back.
    fn at(&self, x0: f32, y0: f32) -> Option<Transform> {
        let h = self.head;
        if h.angle <= 0.0 {
            return Some(self.ts.pre_translate(x0, y0));
        }
        let authored = (x0 / h.radius).clamp(-1.0, 1.0).asin();
        let turned = authored + h.angle;
        if turned.cos() < EDGE_COS {
            return None;
        }
        let squeeze = turned.cos() / authored.cos().max(0.3);
        Some(self.ts.pre_translate(h.radius * turned.sin() - h.mid, y0).pre_scale(squeeze, 1.0))
    }

    fn c(&self, rgb: (u8, u8, u8), a: f32) -> Color {
        let a = clamp01(a * self.alpha);
        Color::from_rgba8(rgb.0, rgb.1, rgb.2, (a * 255.0 + 0.5) as u8)
    }

    fn ink(&self, a: f32) -> Color {
        let mut c = self.ink;
        c.apply_opacity(clamp01(a * self.alpha));
        c
    }

    fn mix_ink(&self, rgb: (u8, u8, u8), k: f32, a: f32) -> Color {
        let m = |ink: f32, v: u8| ((ink * 255.0) * (1.0 - k) + v as f32 * k).clamp(0.0, 255.0) as u8;
        self.c((m(self.ink.red(), rgb.0), m(self.ink.green(), rgb.1), m(self.ink.blue(), rgb.2)), a)
    }

    fn fill_path(&self, pm: &mut PixmapMut<'_>, path: Option<tiny_skia::Path>, color: Color, ts: Transform) {
        if let Some(path) = path {
            fill(pm, &path, color, ts);
        }
    }

    fn stroke_path(&self, pm: &mut PixmapMut<'_>, pb: PathBuilder, color: Color, width: f32, ts: Transform) {
        if let Some(path) = pb.finish() {
            stroke(pm, &path, color, width, ts);
        }
    }

    fn cheeks(&self, pm: &mut PixmapMut<'_>, dx: f32, blush: f32, puff: bool) {
        let r = self.r;
        let b = if blush.is_finite() { clamp01(blush) } else { 0.0 };
        for side in [-1.0, 1.0] {
            let Some(cheek) = self.at(side * (dx + 0.45 * r), r) else { continue };
            if puff {
                self.fill_path(pm, shape::ellipse_at(side * 0.15 * r, -0.1 * r, 0.7 * r, 0.52 * r), self.c(PUFF, 0.55), cheek);
                if let Some(edge) = self.at(side * (dx + 1.2 * r), 0.0) {
                    let mut pb = PathBuilder::new();
                    pb.move_to(side * -0.08 * r, 0.55 * r);
                    pb.quad_to(side * 0.22 * r, 0.95 * r, side * -0.15 * r, 1.35 * r);
                    self.stroke_path(pm, pb, self.ink(0.55), 0.1 * r, edge);
                }
            }
            if b > 0.01 {
                self.fill_path(pm, shape::ellipse_at(0.0, 0.0, 0.62 * r, 0.34 * r), self.c(BLUSH, 0.55 * b), cheek);
            }
            if b >= 0.75 {
                let mut pb = PathBuilder::new();
                for i in 0..3 {
                    let x = -0.28 * r + i as f32 * 0.26 * r;
                    pb.move_to(x + 0.1 * r, -0.16 * r);
                    pb.line_to(x - 0.06 * r, 0.14 * r);
                }
                self.stroke_path(pm, pb, self.c(BLUSH_LINE, 0.8), 0.08 * r, cheek);
            }
        }
    }

    fn eye(&self, pm: &mut PixmapMut<'_>, kind: Eyes, ts: Transform, side: f32) {
        match kind {
            Eyes::Round => self.round_eye(pm, ts, self.blink, side, false),
            Eyes::Teary => self.round_eye(pm, ts, self.blink, side, true),
            Eyes::Sleepy => self.round_eye(pm, ts, self.blink.max(0.52), side, false),
            Eyes::Wide => self.wide_eye(pm, ts, side),
            Eyes::Glance => self.glance_eye(pm, ts, side),
            Eyes::Happy => self.happy_eye(pm, ts),
            Eyes::Closed => self.closed_eye(pm, ts, side),
            Eyes::Swirl => self.swirl_eye(pm, ts, side),
            Eyes::Star if self.blink > 0.6 => self.closed_eye(pm, ts, side),
            Eyes::Star => self.star_eye(pm, ts, side),
        }
    }

    /// Chibi eye: a tall dark oval with a glowing lower crescent and two shines; the lid comes down from the top.
    fn round_eye(&self, pm: &mut PixmapMut<'_>, ts: Transform, lid: f32, side: f32, teary: bool) {
        let r = self.r;
        if lid >= 0.9 {
            return self.closed_eye(pm, ts, side);
        }
        let (rx, ry) = (0.8 * r, r);
        let (ox, oy) = (self.look.x * 0.2 * r, self.look.y * 0.15 * r);
        let cut = -ry + 2.0 * ry * lid;
        if let Some(eye) = shape::lidded_ellipse(ox, oy, rx, ry, cut) {
            let stops = vec![
                GradientStop::new(0.0, self.ink(1.0)),
                GradientStop::new(0.5, self.mix_ink(IRIS_GLOW, 0.22, 1.0)),
                GradientStop::new(1.0, self.mix_ink(IRIS_GLOW, 0.6, 1.0)),
            ];
            match LinearGradient::new(Point::from_xy(0.0, oy - ry), Point::from_xy(0.0, oy + ry), stops, SpreadMode::Pad, Transform::identity()) {
                Some(shader) => kit::fill_with(pm, &eye, shader, ts),
                None => fill(pm, &eye, self.ink(1.0), ts),
            }
        }
        let pupil = shape::lidded_ellipse(ox + self.look.x * 0.06 * r, oy - 0.06 * ry, 0.4 * rx, 0.46 * ry, cut);
        self.fill_path(pm, pupil, self.ink(0.7), ts);
        let glow = shape::lidded_ellipse(ox + self.look.x * 0.05 * r, oy + 0.42 * ry, 0.6 * rx, 0.45 * ry, cut);
        self.fill_path(pm, glow, self.mix_ink(IRIS_GLOW, 0.72, 0.85), ts);
        if cut < 0.1 * ry {
            let mut ring = PathBuilder::new();
            let (a0, a1) = (0.18 * PI, 0.82 * PI);
            ring.move_to(ox + 0.8 * rx * a0.cos(), oy + 0.8 * ry * a0.sin());
            shape::arc(&mut ring, ox, oy, 0.8 * rx, 0.8 * ry, a0, a1);
            self.stroke_path(pm, ring, self.mix_ink(IRIS_GLOW, 0.9, 0.55), 0.07 * r, ts);
        }
        if teary {
            self.fill_path(pm, shape::lidded_ellipse(ox, oy, rx, ry, cut.max(oy + 0.3 * ry)), self.c(TEAR_POOL, 0.5), ts);
            let mut pb = PathBuilder::new();
            pb.move_to(ox - 0.62 * rx, oy + 0.34 * ry);
            for i in 1..=6 {
                let u = i as f32 / 6.0;
                let wob = 0.05 * r * (u * TAU * 1.5 + self.t * 7.0).sin();
                pb.line_to(ox - 0.62 * rx + 1.24 * rx * u, oy + 0.34 * ry + wob);
            }
            self.stroke_path(pm, pb, self.c(WHITE, 0.6), 0.07 * r, ts);
        }
        if lid < 0.72 {
            let sy = (-0.42 * ry).max(cut + 0.32 * r);
            let big = shape::ellipse_at(ox * 0.4 - 0.3 * rx, sy, 0.3 * r, 0.32 * r);
            self.fill_path(pm, big, self.c(WHITE, 0.97), ts);
        }
        if cut < 0.25 * ry {
            let small = shape::ellipse_at(ox * 0.4 + 0.34 * rx, 0.4 * ry, 0.13 * r, 0.13 * r);
            self.fill_path(pm, small, self.c(WHITE, 0.9), ts);
        }
        if teary && lid < 0.6 {
            self.fill_path(pm, shape::ellipse_at(ox * 0.4 + 0.3 * rx, -0.3 * ry, 0.14 * r, 0.14 * r), self.c(WHITE, 0.9), ts);
            let bead = shape::teardrop(side * 0.9 * rx, 0.78 * ry, 0.2 * r, 0.42 * r, 0.2);
            self.fill_path(pm, bead, self.c(TEAR_POOL, 0.95), ts);
        }
        if lid > 0.06 {
            let half = rx * (1.0 - ((cut - oy) / ry).clamp(-1.0, 1.0).powi(2)).max(0.0).sqrt();
            let mut pb = PathBuilder::new();
            pb.move_to(ox - half - 0.12 * r, cut - 0.02 * r);
            pb.line_to(ox + half + 0.12 * r, cut + 0.02 * r * side);
            self.stroke_path(pm, pb, self.ink(1.0), 0.17 * r, ts);
        }
    }

    /// Whites showing, tiny pupils (panic, startle).
    fn wide_eye(&self, pm: &mut PixmapMut<'_>, ts: Transform, side: f32) {
        let r = self.r;
        if self.blink >= 0.9 {
            return self.closed_eye(pm, ts, side);
        }
        let (rx, ry) = (0.82 * r, 1.02 * r);
        let cut = -ry + 2.0 * ry * self.blink;
        if let Some(white) = shape::lidded_ellipse(0.0, 0.0, rx, ry, cut) {
            fill(pm, &white, self.c(WHITE, 1.0), ts);
            stroke(pm, &white, self.ink(1.0), 0.13 * r, ts);
        }
        let (px, py) = (self.look.x * 0.38 * r, self.look.y * 0.3 * r);
        self.fill_path(pm, shape::lidded_ellipse(px, py, 0.3 * r, 0.3 * r, cut), self.ink(1.0), ts);
        if py - 0.1 * r > cut {
            self.fill_path(pm, shape::ellipse_at(px - 0.1 * r, py - 0.1 * r, 0.09 * r, 0.09 * r), self.c(WHITE, 1.0), ts);
        }
    }

    /// Side-eye under a flat heavy lid, pupils pinned toward `look.x`.
    fn glance_eye(&self, pm: &mut PixmapMut<'_>, ts: Transform, side: f32) {
        let r = self.r;
        let lid = self.blink.max(0.38);
        if lid >= 0.9 {
            return self.closed_eye(pm, ts, side);
        }
        let dir = if self.look.x < 0.0 { -1.0 } else { 1.0 };
        let (rx, ry) = (0.86 * r, 0.85 * r);
        let cut = -ry + 2.0 * ry * lid;
        if let Some(white) = shape::lidded_ellipse(0.0, 0.0, rx, ry, cut) {
            fill(pm, &white, self.c(WHITE, 1.0), ts);
            stroke(pm, &white, self.ink(1.0), 0.12 * r, ts);
        }
        let (ix, iy) = (dir * 0.36 * r, 0.12 * r);
        self.fill_path(pm, shape::lidded_ellipse(ix, iy, 0.46 * r, 0.5 * r, cut), self.ink(1.0), ts);
        self.fill_path(pm, shape::ellipse_at(ix - dir * 0.14 * r, iy + 0.05 * r, 0.11 * r, 0.11 * r), self.c(WHITE, 0.95), ts);
        let half = rx * (1.0 - (cut / ry).clamp(-1.0, 1.0).powi(2)).max(0.0).sqrt();
        let mut pb = PathBuilder::new();
        pb.move_to(-half - 0.15 * r, cut);
        pb.line_to(half + 0.15 * r, cut);
        self.stroke_path(pm, pb, self.ink(1.0), 0.24 * r, ts);
    }

    /// ^^
    fn happy_eye(&self, pm: &mut PixmapMut<'_>, ts: Transform) {
        let r = self.r;
        let mut pb = PathBuilder::new();
        pb.move_to(-0.72 * r, 0.22 * r);
        pb.cubic_to(-0.55 * r, -0.62 * r, 0.55 * r, -0.62 * r, 0.72 * r, 0.22 * r);
        self.stroke_path(pm, pb, self.ink(1.0), 0.28 * r, ts);
    }

    /// Peaceful closed lid with a lash at the outer corner.
    fn closed_eye(&self, pm: &mut PixmapMut<'_>, ts: Transform, side: f32) {
        let r = self.r;
        let mut pb = PathBuilder::new();
        pb.move_to(-0.7 * r, 0.0);
        pb.cubic_to(-0.45 * r, 0.5 * r, 0.45 * r, 0.5 * r, 0.7 * r, 0.0);
        pb.move_to(side * 0.7 * r, 0.0);
        pb.line_to(side * 0.95 * r, -0.2 * r);
        self.stroke_path(pm, pb, self.ink(1.0), 0.24 * r, ts);
    }

    /// @_@
    fn swirl_eye(&self, pm: &mut PixmapMut<'_>, ts: Transform, side: f32) {
        let r = self.r;
        self.fill_path(pm, shape::ellipse_at(0.0, 0.0, 0.92 * r, 0.92 * r), self.c(WHITE, 0.85), ts);
        let mut pb = PathBuilder::new();
        let n = 40;
        for i in 0..=n {
            let u = i as f32 / n as f32;
            let a = u * 2.4 * TAU + side * self.t * 6.0;
            let (x, y) = (0.86 * r * u * a.cos(), 0.86 * r * u * a.sin());
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        self.stroke_path(pm, pb, self.ink(1.0), 0.17 * r, ts);
    }

    fn star_eye(&self, pm: &mut PixmapMut<'_>, ts: Transform, side: f32) {
        let r = self.r;
        let tw = 1.0 + 0.08 * (self.t * 7.0 + side).sin();
        if let Some(star) = shape::star(0.0, 0.05 * r, 1.08 * r * tw, 0.5 * r * tw, 0.05 * side, 5) {
            fill(pm, &star, self.c(STAR_GOLD, 1.0), ts);
            stroke(pm, &star, self.ink(1.0), 0.13 * r, ts);
        }
        self.fill_path(pm, shape::ellipse_at(-0.25 * r, -0.2 * r, 0.16 * r, 0.16 * r), self.c(WHITE, 0.95), ts);
    }

    /// Brow over the eye whose frame is `ts`.
    fn brow(&self, pm: &mut PixmapMut<'_>, kind: Brows, ts: Transform, side: f32) {
        let r = self.r;
        let (inner, outer, arch) = match kind {
            Brows::Hidden => return,
            Brows::Relaxed => (-1.45, -1.45, -0.14),
            Brows::Raised => (-1.8, -1.75, -0.22),
            Brows::Worried => (-1.75, -1.3, -0.06),
            Brows::Angry => (-1.22, -1.66, 0.02),
        };
        let mid = 0.5 * (inner + outer) + arch;
        let mut pb = PathBuilder::new();
        pb.move_to(side * 0.42 * r, outer * r);
        pb.quad_to(0.0, mid * r, -side * 0.42 * r, inner * r);
        self.stroke_path(pm, pb, self.ink(1.0), 0.17 * r, ts);
    }

    fn mouth(&self, pm: &mut PixmapMut<'_>, kind: Mouth, dy: f32) {
        let m = self.r;
        let Some(ts) = self.at(0.0, dy) else { return };
        let line = 0.19 * m;
        let mut pb = PathBuilder::new();
        match kind {
            Mouth::Smile => {
                pb.move_to(-0.42 * m, -0.06 * m);
                pb.quad_to(0.0, 0.42 * m, 0.42 * m, -0.06 * m);
            }
            Mouth::Flat => {
                pb.move_to(-0.34 * m, 0.06 * m);
                pb.line_to(0.34 * m, 0.06 * m);
            }
            Mouth::Pout => {
                pb.move_to(-0.16 * m, 0.16 * m);
                pb.quad_to(0.08 * m, -0.14 * m, 0.32 * m, 0.16 * m);
                pb.move_to(0.0, 0.3 * m);
                pb.quad_to(0.08 * m, 0.36 * m, 0.16 * m, 0.3 * m);
            }
            Mouth::Frown => {
                pb.move_to(-0.4 * m, 0.22 * m);
                pb.quad_to(0.0, -0.18 * m, 0.4 * m, 0.22 * m);
            }
            Mouth::Cat => {
                pb.move_to(-0.46 * m, -0.02 * m);
                pb.quad_to(-0.24 * m, 0.38 * m, 0.0, 0.02 * m);
                pb.quad_to(0.24 * m, 0.38 * m, 0.46 * m, -0.02 * m);
            }
            Mouth::Wobbly => {
                let n = 12;
                for i in 0..=n {
                    let u = i as f32 / n as f32;
                    let x = (u - 0.5) * 0.96 * m;
                    let y = 0.1 * m + 0.07 * m * (u * 3.0 * TAU).sin() - 0.08 * m * (u * PI).sin();
                    if i == 0 {
                        pb.move_to(x, y);
                    } else {
                        pb.line_to(x, y);
                    }
                }
            }
            Mouth::Grin => return self.open_mouth(pm, ts, grin_path(m), 0.42, 0.22),
            Mouth::Open => return self.open_mouth(pm, ts, shape::ellipse_at(0.0, 0.12 * m, 0.2 * m, 0.25 * m), 0.0, 0.0),
            Mouth::Yawn => return self.open_mouth(pm, ts, shape::ellipse_at(0.0, 0.2 * m, 0.34 * m, 0.46 * m), 0.46, 0.2),
        }
        self.stroke_path(pm, pb, self.ink(1.0), line, ts);
    }

    /// Dark open mouth with a tongue at `tongue_y` (0 = none) of half-width `tongue_w` (in eye radii).
    fn open_mouth(&self, pm: &mut PixmapMut<'_>, ts: Transform, path: Option<tiny_skia::Path>, tongue_y: f32, tongue_w: f32) {
        let m = self.r;
        let Some(path) = path else { return };
        fill(pm, &path, self.c(MOUTH, 1.0), ts);
        if tongue_y > 0.0 {
            let tongue = shape::lidded_ellipse(0.0, tongue_y * m, tongue_w * m, 0.16 * m, (tongue_y - 0.05) * m);
            self.fill_path(pm, tongue, self.c(TONGUE, 1.0), ts);
        }
        stroke(pm, &path, self.ink(1.0), 0.14 * m, ts);
    }
}

fn grin_path(m: f32) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(-0.52 * m, -0.12 * m);
    pb.quad_to(0.0, -0.02 * m, 0.52 * m, -0.12 * m);
    pb.cubic_to(0.5 * m, 0.35 * m, 0.25 * m, 0.58 * m, 0.0, 0.58 * m);
    pb.cubic_to(-0.25 * m, 0.58 * m, -0.5 * m, 0.35 * m, -0.52 * m, -0.12 * m);
    pb.close();
    pb.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::expression::{params, Expression};
    use tiny_skia::Pixmap;

    fn geom() -> FaceGeom {
        FaceGeom {
            center: PointF::new(60.0, 50.0),
            eye_dx: 21.0,
            eye_r: 13.0,
            mouth_dy: 19.0,
            rotation: 0.0,
            ink: Color::from_rgba8(28, 52, 96, 255),
        }
    }

    fn render(e: Expression, look: PointF, blink: f32) -> Pixmap {
        let mut pm = Pixmap::new(120, 100).unwrap();
        draw_face(&mut pm.as_mut(), &geom(), &params(e), look, blink, 0.4);
        pm
    }

    /// Mean x of dark ink pixels inside one eye's box.
    fn dark_centroid_x(pm: &Pixmap, x0: u32, x1: u32) -> f32 {
        let (mut sum, mut n) = (0.0f32, 0.0f32);
        for y in 30..64 {
            for x in x0..x1 {
                let i = ((y * pm.width() + x) * 4) as usize;
                let px = &pm.data()[i..i + 4];
                if px[3] > 200 && px[0] < 80 && px[1] < 100 {
                    sum += x as f32;
                    n += 1.0;
                }
            }
        }
        sum / n.max(1.0)
    }

    fn ink_count(pm: &Pixmap) -> usize {
        pm.data().chunks_exact(4).filter(|px| px[3] > 200 && px[0] < 80 && px[1] < 100).count()
    }

    #[test]
    fn pupils_follow_look() {
        let left = render(Expression::Neutral, PointF::new(-1.0, 0.0), 0.0);
        let right = render(Expression::Neutral, PointF::new(1.0, 0.0), 0.0);
        assert!(dark_centroid_x(&right, 75, 95) > dark_centroid_x(&left, 75, 95) + 2.0);
        let wl = render(Expression::Startled, PointF::new(-1.0, 0.0), 0.0);
        let wr = render(Expression::Startled, PointF::new(1.0, 0.0), 0.0);
        assert!(dark_centroid_x(&wr, 70, 100) > dark_centroid_x(&wl, 70, 100) + 2.0);
    }

    /// Width in columns of the dark ink inside x0..x1, eye rows only.
    fn ink_span(pm: &Pixmap, x0: u32, x1: u32) -> u32 {
        let cols: Vec<u32> = (x0..x1)
            .filter(|x| {
                (36..64).any(|y| {
                    let i = ((y * pm.width() + x) * 4) as usize;
                    let px = &pm.data()[i..i + 4];
                    px[3] > 200 && px[0] < 80 && px[1] < 100
                })
            })
            .collect();
        cols.last().map_or(0, |last| last - cols[0] + 1)
    }

    #[test]
    fn turn_narrows_the_far_eye() {
        let face = |turn: f32| {
            let mut pm = Pixmap::new(120, 100).unwrap();
            let p = ExpressionParams { turn, ..params(Expression::Neutral) };
            draw_face(&mut pm.as_mut(), &geom(), &p, PointF::default(), 0.0, 0.4);
            pm
        };
        let (front, turned) = (face(0.0), face(0.5));
        let (l0, r0) = (ink_span(&front, 0, 60), ink_span(&front, 60, 120));
        assert!(l0 > 10 && l0.abs_diff(r0) <= 1, "facing: eyes match ({l0} vs {r0})");
        let (near, far) = (ink_span(&turned, 0, 60), ink_span(&turned, 60, 120));
        assert!(far > 0 && (far as f32) < 0.6 * near as f32, "turned: far eye {far} vs near eye {near}");
        assert_eq!(turn_offset(21.0, 13.0, 0.0), 0.0);
        assert!(turn_offset(21.0, 13.0, 0.5) > 20.0 && turn_offset(21.0, 13.0, f32::NAN) == 0.0);
    }

    #[test]
    fn blink_closes_the_eyes() {
        let open = ink_count(&render(Expression::Neutral, PointF::default(), 0.0));
        let half = ink_count(&render(Expression::Neutral, PointF::default(), 0.5));
        let shut = ink_count(&render(Expression::Neutral, PointF::default(), 1.0));
        assert!(open > half && half > shut, "{open} {half} {shut}");
    }

    #[test]
    fn every_expression_draws_a_distinct_face() {
        let faces: Vec<Vec<u8>> =
            Expression::ALL.iter().map(|e| render(*e, PointF::default(), 0.0).data().to_vec()).collect();
        for (i, a) in faces.iter().enumerate() {
            assert!(a.chunks_exact(4).any(|px| px[3] > 0), "{:?} drew nothing", Expression::ALL[i]);
            for (j, b) in faces.iter().enumerate().skip(i + 1) {
                assert_ne!(a, b, "{:?} == {:?}", Expression::ALL[i], Expression::ALL[j]);
            }
        }
    }

    #[test]
    fn alpha_and_bad_geometry() {
        let mut pm = Pixmap::new(120, 100).unwrap();
        let p = params(Expression::Happy);
        draw_face_with(&mut pm.as_mut(), &geom(), &p, PointF::default(), 0.0, 0.0, Transform::identity(), 0.0);
        let bad = FaceGeom { eye_r: f32::NAN, ..geom() };
        draw_face(&mut pm.as_mut(), &bad, &p, PointF::new(f32::NAN, 9.0), f32::NAN, 0.0);
        assert!(pm.data().iter().all(|b| *b == 0));
        let coverage = |alpha: f32| {
            let mut pm = Pixmap::new(120, 100).unwrap();
            draw_face_with(&mut pm.as_mut(), &geom(), &p, PointF::default(), 0.0, 0.0, Transform::identity(), alpha);
            pm.data().chunks_exact(4).map(|px| u64::from(px[3])).sum::<u64>()
        };
        let (half, full) = (coverage(0.5), coverage(1.0));
        assert!(half > 0 && (half as f64) < 0.8 * full as f64, "{half} vs {full}");
    }
}
