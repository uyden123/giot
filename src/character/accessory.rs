//! Head/face/neck accessories drawn in code. Which ones are worn is decided by `seasonal::worn`.
//! `as_str`/`parse` define the LAN wire format.
//! Geometry is authored in units of `BodyAnchors::head_w` around the slot's anchor, rotated by `BodyAnchors::rotation`:
//! head items sit on `head_top` (seated 0.06 below it, reaching at most 0.36 above it), sunglasses span ±0.43 around
//! `eyes`, the scarf spans ±0.5 around `neck` with tails 0.26 below it.

use super::BodyAnchors;
use crate::anim::clamp01;
use crate::geom::PointF;
use crate::render::particles::shape;
use crate::render::{fill, rounded_rect, stroke};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;
use tiny_skia::{Color, Path, PathBuilder, PixmapMut, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessoryKind {
    /// Chapter 4 gift.
    WaterStar,
    /// Chapter 8 souvenir.
    Seashell,
    /// Goal reached before 15:00 (today only).
    Crown,
    /// 20-26 December.
    SantaHat,
    /// Tết week.
    RedScarf,
    /// June-August (and the postcard).
    Sunglasses,
    /// Anniversary gifts: 7 / 30 / 100 / 365 days (`tuning::ANNIVERSARIES`).
    Bow,
    Flower,
    LeafHat,
    Rainbow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Head,
    Face,
    Neck,
}

impl AccessoryKind {
    pub const ALL: [AccessoryKind; 10] = [
        AccessoryKind::WaterStar,
        AccessoryKind::Seashell,
        AccessoryKind::Crown,
        AccessoryKind::SantaHat,
        AccessoryKind::RedScarf,
        AccessoryKind::Sunglasses,
        AccessoryKind::Bow,
        AccessoryKind::Flower,
        AccessoryKind::LeafHat,
        AccessoryKind::Rainbow,
    ];

    pub fn slot(self) -> Slot {
        match self {
            AccessoryKind::Sunglasses => Slot::Face,
            AccessoryKind::RedScarf => Slot::Neck,
            _ => Slot::Head,
        }
    }

    /// The serde / LAN wire name.
    pub fn as_str(self) -> &'static str {
        match self {
            AccessoryKind::WaterStar => "water_star",
            AccessoryKind::Seashell => "seashell",
            AccessoryKind::Crown => "crown",
            AccessoryKind::SantaHat => "santa_hat",
            AccessoryKind::RedScarf => "red_scarf",
            AccessoryKind::Sunglasses => "sunglasses",
            AccessoryKind::Bow => "bow",
            AccessoryKind::Flower => "flower",
            AccessoryKind::LeafHat => "leaf_hat",
            AccessoryKind::Rainbow => "rainbow",
        }
    }

    pub fn parse(s: &str) -> Option<AccessoryKind> {
        AccessoryKind::ALL.into_iter().find(|a| a.as_str() == s)
    }
}

/// Draws `kind` at the wearer's anchors (pixmap px).
pub fn draw(pm: &mut PixmapMut<'_>, kind: AccessoryKind, at: &BodyAnchors, scale: f32, t: f32) {
    let anchor = match kind.slot() {
        Slot::Head => at.head_top,
        Slot::Face => at.eyes,
        Slot::Neck => at.neck,
    };
    let hw = at.head_w;
    let ok = [anchor.x, anchor.y, at.rotation, hw].iter().all(|v| v.is_finite()) && hw > 1.0 && hw < 10_000.0;
    if !ok {
        return;
    }
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { hw / 108.0 };
    let t = if t.is_finite() { t } else { 0.0 };
    let ts = Transform::from_translate(anchor.x, anchor.y).pre_rotate(at.rotation.to_degrees()).pre_scale(hw, hw);
    let k = Kit { ts, lw: scale / hw };
    match kind {
        AccessoryKind::WaterStar => water_star(pm, &k, t),
        AccessoryKind::Seashell => seashell(pm, &k),
        AccessoryKind::Crown => crown(pm, &k, t),
        AccessoryKind::SantaHat => santa_hat(pm, &k, t),
        AccessoryKind::RedScarf => red_scarf(pm, &k, t),
        AccessoryKind::Sunglasses => sunglasses(pm, &k),
        AccessoryKind::Bow => bow(pm, &k),
        AccessoryKind::Flower => flower(pm, &k, t),
        AccessoryKind::LeafHat => leaf_hat(pm, &k, t),
        AccessoryKind::Rainbow => rainbow(pm, &k, t),
    }
}

/// Drawing context: `ts` maps head-width units to pixmap px, `lw` is one logical px in those units.
struct Kit {
    ts: Transform,
    lw: f32,
}

impl Kit {
    fn at(&self, x: f32, y: f32, rot: f32) -> Transform {
        self.ts.pre_translate(x, y).pre_rotate(rot.to_degrees())
    }

    fn shape(&self, pm: &mut PixmapMut<'_>, path: Option<Path>, body: Rgb, ink: Rgb, outline_px: f32, ts: Transform) {
        if let Some(p) = path {
            fill(pm, &p, c(body), ts);
            if outline_px > 0.0 {
                stroke(pm, &p, c(ink), outline_px * self.lw, ts);
            }
        }
    }

    fn line(&self, pm: &mut PixmapMut<'_>, pb: PathBuilder, color: Color, px: f32, ts: Transform) {
        if let Some(p) = pb.finish() {
            stroke(pm, &p, color, px * self.lw, ts);
        }
    }
}

type Rgb = (u8, u8, u8);

fn c(rgb: Rgb) -> Color {
    Color::from_rgba8(rgb.0, rgb.1, rgb.2, 255)
}

fn ca(rgb: Rgb, a: f32) -> Color {
    Color::from_rgba8(rgb.0, rgb.1, rgb.2, (clamp01(a) * 255.0 + 0.5) as u8)
}

const WHITE: Rgb = (255, 255, 255);

fn polygon(pts: &[(f32, f32)]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        if i == 0 {
            pb.move_to(*x, *y);
        } else {
            pb.line_to(*x, *y);
        }
    }
    pb.close();
    pb.finish()
}

fn water_star(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.15, 0.0, -0.3 + 0.06 * (1.8 * t).sin());
    k.shape(pm, shape::star(0.0, 0.0, 0.11, 0.05, 0.0, 5), (130, 210, 255), (40, 120, 205), 1.6, ts);
    if let Some(p) = shape::star(-0.012, -0.012, 0.06, 0.028, 0.0, 5) {
        fill(pm, &p, ca((220, 246, 255), 0.9), ts);
    }
    if let Some(p) = shape::ellipse_at(-0.03, -0.035, 0.013, 0.013) {
        fill(pm, &p, c(WHITE), ts);
    }
    let tw = (2.3 * t).sin().max(0.0);
    if tw > 0.05 {
        if let Some(p) = shape::sparkle(0.09, -0.09, 0.035 * tw) {
            fill(pm, &p, ca((255, 250, 205), 0.95), ts);
        }
    }
}

fn seashell(pm: &mut PixmapMut<'_>, k: &Kit) {
    let ts = k.at(0.0, 0.0, -0.14);
    let (hx, hy, r) = (0.0, 0.07, 0.19);
    let deg = |d: f32| d * PI / 180.0;
    let rim = |a: f32, rr: f32| (hx + rr * a.cos(), hy + rr * a.sin());
    let mut pb = PathBuilder::new();
    pb.move_to(-0.035, 0.075);
    let (x0, y0) = rim(deg(205.0), r);
    pb.line_to(x0, y0);
    for j in 0..5 {
        let a0 = deg(205.0 + 26.0 * j as f32);
        let (cx, cy) = rim(a0 + deg(13.0), r * 1.24);
        let (ex, ey) = rim(a0 + deg(26.0), r);
        pb.quad_to(cx, cy, ex, ey);
    }
    pb.line_to(0.035, 0.075);
    pb.close();
    k.shape(pm, pb.finish(), (255, 196, 178), (205, 112, 102), 1.6, ts);
    let mut ridges = PathBuilder::new();
    for j in 1..5 {
        let (ex, ey) = rim(deg(205.0 + 26.0 * j as f32), r * 0.92);
        ridges.move_to(hx, hy - 0.01);
        ridges.line_to(ex, ey);
    }
    k.line(pm, ridges, c((222, 132, 118)), 1.2, ts);
    let ears = rounded_rect(&crate::geom::RectF::new(-0.055, 0.055, 0.055, 0.095), 0.015);
    k.shape(pm, ears, (255, 186, 166), (205, 112, 102), 1.3, ts);
    if let Some(p) = shape::ellipse_at(-0.07, -0.05, 0.02, 0.035) {
        fill(pm, &p, ca(WHITE, 0.7), ts.pre_rotate(-25.0));
    }
}

fn crown(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.0, 0.1 + 0.02 * (2.0 * t).sin());
    let body = polygon(&[
        (-0.155, 0.065),
        (-0.165, -0.035),
        (-0.17, -0.115),
        (-0.085, -0.045),
        (0.0, -0.14),
        (0.085, -0.045),
        (0.17, -0.115),
        (0.165, -0.035),
        (0.155, 0.065),
    ]);
    k.shape(pm, body, (255, 206, 64), (180, 118, 18), 1.6, ts);
    let band = rounded_rect(&crate::geom::RectF::new(-0.158, 0.0, 0.158, 0.065), 0.01);
    k.shape(pm, band, (242, 176, 38), (180, 118, 18), 1.2, ts);
    k.shape(pm, shape::ellipse_at(0.0, 0.033, 0.024, 0.024), (232, 60, 84), (150, 30, 50), 1.0, ts);
    for x in [-0.095, 0.095] {
        k.shape(pm, shape::ellipse_at(x, 0.033, 0.016, 0.016), (80, 160, 245), (30, 90, 170), 1.0, ts);
    }
    for (x, y) in [(-0.17, -0.115), (0.0, -0.14), (0.17, -0.115)] {
        k.shape(pm, shape::ellipse_at(x, y, 0.021, 0.021), (255, 242, 176), (180, 118, 18), 1.1, ts);
    }
    let mut glint = PathBuilder::new();
    glint.move_to(-0.12, -0.03);
    glint.line_to(-0.118, -0.075);
    k.line(pm, glint, ca(WHITE, 0.85), 2.0, ts);
}

fn santa_hat(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.045, -0.05);
    let sway = 0.015 * (2.0 * t).sin();
    let (tx, ty) = (0.21 + sway, -0.27);
    let mut pb = PathBuilder::new();
    pb.move_to(-0.165, 0.02);
    pb.cubic_to(-0.15, -0.16, -0.02, -0.3, tx, ty);
    pb.cubic_to(0.12, -0.2, 0.13, -0.1, 0.165, 0.02);
    pb.close();
    k.shape(pm, pb.finish(), (226, 40, 56), (148, 20, 34), 1.6, ts);
    let mut shade = PathBuilder::new();
    shade.move_to(0.12, -0.02);
    shade.quad_to(0.1, -0.13, tx - 0.04, ty + 0.04);
    k.line(pm, shade, ca((176, 24, 40), 0.8), 2.4, ts);
    let brim = rounded_rect(&crate::geom::RectF::new(-0.2, -0.005, 0.2, 0.085), 0.045);
    k.shape(pm, brim, (252, 252, 252), (196, 202, 214), 1.4, ts);
    k.shape(pm, shape::ellipse_at(tx, ty, 0.055, 0.055), (252, 252, 252), (196, 202, 214), 1.4, ts);
}

fn red_scarf(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.ts;
    let (red, ink, gold) = ((222, 42, 52), (146, 20, 32), (255, 204, 72));
    let f1 = 0.015 * (3.0 * t).sin();
    let f2 = 0.012 * (3.0 * t + 1.3).sin();
    k.shape(pm, polygon(&[(0.22, 0.07), (0.29, 0.07), (0.33 + f2, 0.21), (0.26 + f2, 0.225)]), (200, 32, 44), ink, 1.4, ts);
    let mut band = PathBuilder::new();
    band.move_to(-0.46, -0.055);
    band.quad_to(0.0, 0.0, 0.46, -0.055);
    band.quad_to(0.5, 0.005, 0.46, 0.06);
    band.quad_to(0.0, 0.12, -0.46, 0.06);
    band.quad_to(-0.5, 0.005, -0.46, -0.055);
    band.close();
    k.shape(pm, band.finish(), red, ink, 1.6, ts);
    let mut stripe = PathBuilder::new();
    stripe.move_to(-0.45, 0.024);
    stripe.quad_to(0.0, 0.078, 0.45, 0.024);
    k.line(pm, stripe, c(gold), 1.4, ts);
    k.shape(pm, polygon(&[(0.16, 0.07), (0.235, 0.07), (0.215 + f1, 0.255), (0.135 + f1, 0.245)]), red, ink, 1.4, ts);
    let knot = rounded_rect(&crate::geom::RectF::new(0.15, -0.005, 0.26, 0.09), 0.03);
    k.shape(pm, knot, (204, 32, 44), ink, 1.4, ts);
    let mut fringe = PathBuilder::new();
    fringe.move_to(0.14 + f1, 0.225);
    fringe.line_to(0.214 + f1, 0.233);
    fringe.move_to(0.262 + f2, 0.2);
    fringe.line_to(0.324 + f2, 0.188);
    k.line(pm, fringe, c(gold), 1.6, ts);
}

fn sunglasses(pm: &mut PixmapMut<'_>, k: &Kit) {
    let ts = k.ts;
    let mut temples = PathBuilder::new();
    temples.move_to(-0.33, -0.04);
    temples.line_to(-0.43, -0.06);
    temples.move_to(0.33, -0.04);
    temples.line_to(0.43, -0.06);
    k.line(pm, temples, c((20, 20, 28)), 2.2, ts);
    for cx in [-0.195, 0.195] {
        let lens = rounded_rect(&crate::geom::RectF::new(cx - 0.145, -0.13, cx + 0.145, 0.14), 0.09);
        if let Some(p) = lens {
            fill(pm, &p, ca((30, 34, 52), 0.95), ts);
            stroke(pm, &p, c((14, 14, 20)), 2.2 * k.lw, ts);
        }
        let mut shine = PathBuilder::new();
        shine.move_to(cx - 0.09, -0.02);
        shine.line_to(cx - 0.04, -0.075);
        shine.move_to(cx - 0.085, 0.04);
        shine.line_to(cx - 0.065, 0.018);
        k.line(pm, shine, ca(WHITE, 0.55), 2.2, ts);
    }
    let mut bridge = PathBuilder::new();
    bridge.move_to(-0.06, -0.05);
    bridge.quad_to(0.0, -0.085, 0.06, -0.05);
    k.line(pm, bridge, c((14, 14, 20)), 2.4, ts);
}

fn bow(pm: &mut PixmapMut<'_>, k: &Kit) {
    let ts = k.at(0.0, 0.02, 0.18);
    let (pink, ink) = ((255, 122, 172), (200, 62, 118));
    k.shape(pm, polygon(&[(-0.02, 0.01), (0.01, 0.02), (-0.04, 0.13), (-0.08, 0.11)]), pink, ink, 1.3, ts);
    k.shape(pm, polygon(&[(0.0, 0.02), (0.03, 0.01), (0.09, 0.11), (0.05, 0.125)]), pink, ink, 1.3, ts);
    for side in [-1.0f32, 1.0] {
        let mut pb = PathBuilder::new();
        pb.move_to(0.0, 0.0);
        pb.cubic_to(side * 0.06, -0.1, side * 0.19, -0.09, side * 0.17, 0.0);
        pb.cubic_to(side * 0.18, 0.08, side * 0.06, 0.07, 0.0, 0.0);
        pb.close();
        k.shape(pm, pb.finish(), pink, ink, 1.5, ts);
        let mut fold = PathBuilder::new();
        fold.move_to(side * 0.03, 0.0);
        fold.quad_to(side * 0.09, -0.02, side * 0.13, 0.0);
        k.line(pm, fold, c((222, 88, 140)), 1.2, ts);
        if let Some(p) = shape::ellipse_at(side * 0.11, -0.04, 0.016, 0.01) {
            fill(pm, &p, ca(WHITE, 0.8), ts);
        }
    }
    k.shape(pm, shape::ellipse_at(0.0, 0.0, 0.036, 0.032), (240, 96, 150), ink, 1.3, ts);
}

fn flower(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.12, 0.02, 0.2 + 0.05 * (1.3 * t).sin()).pre_scale(1.35, 1.35);
    k.shape(pm, shape::ellipse_at(-0.06, 0.07, 0.045, 0.02), (112, 196, 100), (62, 140, 62), 1.1, ts.pre_rotate_at(-30.0, -0.06, 0.07));
    for i in 0..5 {
        let a = i as f32 * 72.0;
        let petal = ts.pre_rotate(a);
        k.shape(pm, shape::ellipse_at(0.0, -0.05, 0.03, 0.043), (255, 240, 248), (238, 138, 180), 1.2, petal);
    }
    k.shape(pm, shape::ellipse_at(0.0, 0.0, 0.028, 0.028), (255, 206, 60), (218, 148, 30), 1.1, ts);
}

fn leaf_hat(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.0, -0.18 + 0.04 * (1.4 * t).sin());
    let (green, dark) = ((122, 206, 96), (60, 140, 60));
    let mut stem = PathBuilder::new();
    stem.move_to(-0.23, 0.045);
    stem.quad_to(-0.3, 0.02, -0.29, -0.045);
    k.line(pm, stem, c(dark), 2.2, ts);
    let mut leaf = PathBuilder::new();
    leaf.move_to(-0.24, 0.05);
    leaf.cubic_to(-0.15, -0.14, 0.15, -0.16, 0.26, -0.05);
    leaf.cubic_to(0.15, 0.06, -0.12, 0.1, -0.24, 0.05);
    leaf.close();
    k.shape(pm, leaf.finish(), green, dark, 1.6, ts);
    let mut rib = PathBuilder::new();
    rib.move_to(-0.22, 0.04);
    rib.quad_to(0.0, -0.03, 0.245, -0.05);
    for (x, y, dy) in [(-0.1, 0.012, -0.06), (0.02, -0.012, -0.06), (0.13, -0.032, -0.05), (-0.08, 0.008, 0.05), (0.05, -0.016, 0.05)] {
        rib.move_to(x, y);
        rib.line_to(x + 0.05, y + dy);
    }
    k.line(pm, rib, c((72, 152, 66)), 1.3, ts);
    let mut shine = PathBuilder::new();
    shine.move_to(-0.13, -0.035);
    shine.quad_to(0.0, -0.105, 0.12, -0.095);
    k.line(pm, shine, ca((196, 240, 168), 0.8), 2.0, ts);
}

fn rainbow(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.03 + 0.01 * (2.0 * t).sin(), 0.0);
    let bands: [Rgb; 5] = [(255, 112, 122), (255, 178, 92), (255, 228, 112), (132, 214, 132), (112, 180, 255)];
    let step = 0.032;
    for (i, color) in bands.iter().enumerate() {
        let r = 0.3 - step * (i as f32 + 0.5);
        let mut pb = PathBuilder::new();
        pb.move_to(-r, 0.0);
        shape::arc(&mut pb, 0.0, 0.0, r, r, PI, 2.0 * PI);
        if let Some(p) = pb.finish() {
            let s = tiny_skia::Stroke { width: step * 1.04, ..tiny_skia::Stroke::default() };
            pm.stroke_path(&p, &crate::render::paint(c(*color)), &s, ts, None);
        }
    }
    for side in [-1.0f32, 1.0] {
        for (dx, dy, r) in [(-0.045, 0.012, 0.04), (0.045, 0.012, 0.036), (0.0, -0.01, 0.05)] {
            let cx = side * 0.235 + dx;
            k.shape(pm, shape::ellipse_at(cx, dy, r, r * 0.9), (210, 220, 238), (210, 220, 238), 2.4, ts);
        }
        for (dx, dy, r) in [(-0.045, 0.012, 0.04), (0.045, 0.012, 0.036), (0.0, -0.01, 0.05)] {
            let cx = side * 0.235 + dx;
            k.shape(pm, shape::ellipse_at(cx, dy, r, r * 0.9), WHITE, WHITE, 0.0, ts);
        }
    }
}

/// Where an accessory of `kind` is drawn relative to its slot anchor, in head-width units (for layout checks).
pub fn extent(kind: AccessoryKind) -> crate::geom::RectF {
    use crate::geom::RectF;
    match kind.slot() {
        Slot::Head => RectF::new(-0.36, -0.37, 0.36, 0.16),
        Slot::Face => RectF::new(-0.46, -0.2, 0.46, 0.2),
        Slot::Neck => RectF::new(-0.52, -0.08, 0.52, 0.3),
    }
}

/// Anchor of `kind`'s slot.
pub fn slot_anchor(kind: AccessoryKind, at: &BodyAnchors) -> PointF {
    match kind.slot() {
        Slot::Head => at.head_top,
        Slot::Face => at.eyes,
        Slot::Neck => at.neck,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    #[test]
    fn wire_names_round_trip() {
        for a in AccessoryKind::ALL {
            assert_eq!(AccessoryKind::parse(a.as_str()), Some(a));
        }
    }

    fn anchors(hw: f32, rotation: f32) -> BodyAnchors {
        BodyAnchors {
            head_top: PointF::new(150.0, 90.0),
            eyes: PointF::new(150.0, 160.0),
            hand: PointF::new(100.0, 180.0),
            cup: PointF::new(210.0, 180.0),
            neck: PointF::new(150.0, 195.0),
            head_w: hw,
            rotation,
        }
    }

    #[test]
    fn every_kind_draws_inside_its_extent() {
        for kind in AccessoryKind::ALL {
            for (hw, scale, t) in [(108.0, 1.0, 0.0), (162.0, 1.5, 1.7), (54.0, 0.5, 3.1)] {
                let mut pm = Pixmap::new(300, 300).unwrap();
                let at = anchors(hw, 0.0);
                draw(&mut pm.as_mut(), kind, &at, scale, t);
                let a = slot_anchor(kind, &at);
                let e = extent(kind);
                let mut lit = 0;
                for (i, px) in pm.data().chunks_exact(4).enumerate() {
                    if px[3] == 0 {
                        continue;
                    }
                    lit += 1;
                    let p = PointF::new(((i % 300) as f32 + 0.5 - a.x) / hw, ((i / 300) as f32 + 0.5 - a.y) / hw);
                    assert!(e.inflate(2.0 / hw).contains(p), "{kind:?} hw={hw} pixel {p:?} outside {e:?}");
                }
                assert!(lit > 20, "{kind:?} drew {lit} pixels");
            }
        }
    }

    #[test]
    fn kinds_look_different_and_rotation_turns_them() {
        let render = |kind, rot| {
            let mut pm = Pixmap::new(300, 300).unwrap();
            draw(&mut pm.as_mut(), kind, &anchors(108.0, rot), 1.0, 0.0);
            pm.data().to_vec()
        };
        let all: Vec<_> = AccessoryKind::ALL.iter().map(|k| render(*k, 0.0)).collect();
        for i in 0..all.len() {
            for j in i + 1..all.len() {
                assert_ne!(all[i], all[j]);
            }
        }
        assert_ne!(render(AccessoryKind::Crown, 0.0), render(AccessoryKind::Crown, PI));
    }

    #[test]
    fn degenerate_anchors_draw_nothing() {
        let mut pm = Pixmap::new(64, 64).unwrap();
        for hw in [0.0, -5.0, f32::NAN, f32::INFINITY] {
            for kind in AccessoryKind::ALL {
                draw(&mut pm.as_mut(), kind, &anchors(hw, 0.0), 1.0, 0.0);
            }
        }
        let mut nan = anchors(108.0, 0.0);
        nan.head_top = PointF::new(f32::NAN, 1.0);
        draw(&mut pm.as_mut(), AccessoryKind::Crown, &nan, f32::NAN, f32::NAN);
        assert!(pm.data().iter().all(|b| *b == 0));
    }
}
