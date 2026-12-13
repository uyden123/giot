//! Garden pot drawn in code: parametric plant per kind and continuous growth (no stage jumps), leaves swaying,
//! drooping by freshness, the odd butterfly, sparkles after watering, Mây Mẹ's rain, Tết apricot branch.
//! Every plant part is a continuous function of `growth`: parts fade or grow in from zero size, never pop.

use crate::anim::{clamp01, lerp};
use crate::cast::{draw_faded, rounded_poly, segment, smooth};
use crate::garden::PlantKind;
use crate::geom::{PointF, RectF};
use crate::render;
use crate::tuning::{DROOP_FRESHNESS, GARDEN_WATER_SHOW_MS};
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, GradientStop, LinearGradient, Paint, Path, PathBuilder, PixmapMut, Point, SpreadMode, Transform};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PotView {
    pub plant: PlantKind,
    /// `garden::growth_position`, 0.0..=6.0.
    pub growth: f32,
    /// 1 fresh .. `DROOP_FRESHNESS` drooping.
    pub freshness: f32,
    /// Seconds since the pot appeared.
    pub t: f32,
    /// Seconds since the last watering, for the sparkle burst.
    pub sparkle: Option<f32>,
    /// Seconds since Mây Mẹ's rain started.
    pub rain: Option<f32>,
    pub apricot_branch: bool,
    pub butterfly: bool,
}

const BOX_W: f32 = 112.0;
const BOX_H: f32 = 156.0;
/// The butterfly flies this far outside the plant box.
const BUTTERFLY_MARGIN: f32 = 24.0;
/// Center of the soil surface; every plant grows from here.
const SOIL: (f32, f32) = (0.0, -50.0);
/// Giọt's feet stand this far beside the pot so the can's spout reaches over the soil.
const WATER_STAND_DX: f32 = 88.0;
const SPARKLE_STARS: usize = 8;
const SPARKLE_LIFE_S: f32 = 0.9;
const SPARKLE_STAGGER_S: f32 = 0.09;
const RAIN_DROPS: usize = 14;
const RAIN_SPEED: f32 = 150.0;
const BUTTERFLY_CYCLE_S: f32 = 9.0;
/// One crossing fits a watering show, so a butterfly shown with the pot enters and leaves while the pot is up.
const BUTTERFLY_FLIGHT_S: f32 = GARDEN_WATER_SHOW_MS as f32 / 1000.0;
/// Share of a crossing spent fading in at the entry edge, and again fading out at the exit edge.
const BUTTERFLY_FADE: f32 = 0.18;
/// Logical px around the butterfly's center that its wings and antennae can reach.
const BUTTERFLY_REACH: f32 = 14.0;

const POT: [u8; 3] = [214, 118, 74];
const POT_LIGHT: [u8; 3] = [234, 146, 100];
const POT_DARK: [u8; 3] = [186, 94, 58];
const POT_RIM: [u8; 3] = [232, 138, 94];
const POT_INK: [u8; 3] = [136, 66, 38];
const DIRT: [u8; 3] = [104, 68, 48];
const DIRT_LIGHT: [u8; 3] = [138, 96, 68];
const SEED_BROWN: [u8; 3] = [168, 116, 70];
const OUT: [u8; 3] = [60, 120, 50];
const LEAF: [u8; 3] = [114, 196, 80];
const LEAF_DEEP: [u8; 3] = [84, 164, 66];
const STEM: [u8; 3] = [98, 172, 76];
const WILT: [u8; 3] = [178, 170, 94];
const WOOD: [u8; 3] = [150, 104, 66];
const WOOD_INK: [u8; 3] = [96, 62, 38];
const UNRIPE: [u8; 3] = [140, 196, 86];
const YELLOW: [u8; 3] = [255, 210, 64];
const AMBER: [u8; 3] = [244, 156, 44];
const WHITE: [u8; 3] = [255, 255, 255];
const PETAL_INK: [u8; 3] = [196, 170, 120];
const WATER: [u8; 3] = [110, 186, 250];
const WATER_INK: [u8; 3] = [54, 128, 196];

/// Pot + tallest plant box in logical px (width, height), excluding the butterfly margin.
pub fn logical_size() -> (f32, f32) {
    (BOX_W, BOX_H)
}

/// Everything `draw` may touch, butterfly included, in px.
pub fn bounds(base: PointF, scale: f32) -> RectF {
    let m = BUTTERFLY_MARGIN;
    RectF::new(base.x - (BOX_W * 0.5 + m) * scale, base.y - (BOX_H + m) * scale, base.x + (BOX_W * 0.5 + m) * scale, base.y + 2.0 * scale)
}

/// `base` = bottom-center of the pot in pixmap px.
pub fn draw(pm: &mut PixmapMut<'_>, view: &PotView, base: PointF, scale: f32) {
    let Some(ts) = local(base, scale) else { return };
    let gr = Grow::new(view);
    draw_pot(pm, ts);
    draw_seed(pm, ts, &gr);
    if view.apricot_branch {
        draw_apricot(pm, ts, gr.t);
    }
    match view.plant {
        PlantKind::Watermelon => draw_watermelon(pm, ts, &gr),
        PlantKind::Orange => draw_orange(pm, ts, &gr),
        PlantKind::Strawberry => draw_strawberry(pm, ts, &gr),
        PlantKind::Sunflower => draw_sunflower(pm, ts, &gr),
        PlantKind::Cactus => draw_cactus(pm, ts, &gr),
    }
    if view.butterfly {
        draw_butterfly(pm, ts, gr.t);
    }
    if let Some(s) = view.sparkle.filter(|s| s.is_finite()) {
        draw_sparkles(pm, ts, view.plant, &gr, s);
    }
    if let Some(r) = view.rain.filter(|r| r.is_finite()) {
        draw_rain(pm, ts, r);
    }
}

/// Where Giọt stands to water / harvest, relative to `base` (px), and the fruit's rect for the harvest pick.
/// This is the spot left of the pot; `watering_spot_on` gives either side.
pub fn watering_spot(base: PointF, scale: f32) -> PointF {
    watering_spot_on(base, scale, true)
}

/// Feet position beside the pot: `left` = toward smaller x (use the side facing the screen's interior).
pub fn watering_spot_on(base: PointF, scale: f32, left: bool) -> PointF {
    let dx = WATER_STAND_DX * scale;
    base.offset(if left { -dx } else { dx }, 0.0)
}

pub fn fruit_rect(view: &PotView, base: PointF, scale: f32) -> Option<RectF> {
    let f = main_fruit(view.plant, &Grow::new(view))?;
    Some(RectF::new(base.x + (f.c.0 - f.rx) * scale, base.y + (f.c.1 - f.ry) * scale, base.x + (f.c.0 + f.rx) * scale, base.y + (f.c.1 + f.ry) * scale))
}

fn local(base: PointF, scale: f32) -> Option<Transform> {
    (base.x.is_finite() && base.y.is_finite() && scale.is_finite() && scale > 0.0).then(|| Transform::from_translate(base.x, base.y).pre_scale(scale, scale))
}

/// A fruit's ellipse in pot-local logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fruit {
    pub c: (f32, f32),
    pub rx: f32,
    pub ry: f32,
}

/// Growth state sampled once per frame.
#[derive(Clone, Copy, Debug)]
struct Grow {
    g: f32,
    /// 0 fresh .. 1 fully drooping.
    droop: f32,
    /// Sideways tip offset from the breeze, logical px.
    sway: f32,
    t: f32,
}

impl Grow {
    fn new(v: &PotView) -> Grow {
        let g = if v.growth.is_finite() { v.growth.clamp(0.0, 6.0) } else { 0.0 };
        let fresh = if v.freshness.is_finite() { v.freshness } else { 1.0 };
        let droop = clamp01((1.0 - fresh) / (1.0 - DROOP_FRESHNESS));
        let t = if v.t.is_finite() { v.t } else { 0.0 };
        let sway = ((t * 1.5).sin() * 1.2 + (t * 2.6 + 1.0).sin() * 0.5) * (1.0 - 0.5 * droop);
        Grow { g, droop, sway, t }
    }

    fn ramp(&self, a: f32, b: f32) -> f32 {
        clamp01((self.g - a) / (b - a))
    }

    fn ease(&self, a: f32, b: f32) -> f32 {
        smooth(self.ramp(a, b))
    }

    /// Per-part flutter, radians.
    fn jitter(&self, k: f32) -> f32 {
        (self.t * 2.2 + k * 1.3).sin() * 0.06 * (1.0 - 0.6 * self.droop)
    }

    fn leaf(&self, rgb: [u8; 3]) -> Brush {
        Brush { fill: col(mix(rgb, WILT, 0.45 * self.droop), 1.0), ink: col(OUT, 1.0) }
    }
}

#[derive(Clone, Copy, Debug)]
struct Brush {
    fill: Color,
    ink: Color,
}

/// Bud -> open flower -> petals falling as the fruit sets, each 0..=1.
#[derive(Clone, Copy, Debug)]
struct Bloom {
    bud: f32,
    open: f32,
    wilt: f32,
}

fn col(rgb: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(rgb[0], rgb[1], rgb[2], (clamp01(a) * 255.0).round() as u8)
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = clamp01(t);
    [0, 1, 2].map(|i| lerp(f32::from(a[i]), f32::from(b[i]), t).round() as u8)
}

fn add(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    (a.0 + b.0, a.1 + b.1)
}

/// Point `len` away from `at` at `angle` radians clockwise from straight up.
fn toward(at: (f32, f32), angle: f32, len: f32) -> (f32, f32) {
    (at.0 + angle.sin() * len, at.1 - angle.cos() * len)
}

/// `p` turned by `angle` radians clockwise around `pivot`.
fn turn(p: (f32, f32), pivot: (f32, f32), angle: f32) -> (f32, f32) {
    let (dx, dy) = (p.0 - pivot.0, p.1 - pivot.1);
    let (s, c) = angle.sin_cos();
    (pivot.0 + dx * c - dy * s, pivot.1 + dx * s + dy * c)
}

#[derive(Clone, Copy, Debug)]
struct Curve {
    a: (f32, f32),
    c: (f32, f32),
    b: (f32, f32),
}

impl Curve {
    fn at(&self, u: f32) -> (f32, f32) {
        let v = 1.0 - u;
        (v * v * self.a.0 + 2.0 * u * v * self.c.0 + u * u * self.b.0, v * v * self.a.1 + 2.0 * u * v * self.c.1 + u * u * self.b.1)
    }

    /// Tangent direction at `u`, radians clockwise from straight up.
    fn angle_at(&self, u: f32) -> f32 {
        let dx = 2.0 * (1.0 - u) * (self.c.0 - self.a.0) + 2.0 * u * (self.b.0 - self.c.0);
        let dy = 2.0 * (1.0 - u) * (self.c.1 - self.a.1) + 2.0 * u * (self.b.1 - self.c.1);
        dx.atan2(-dy)
    }

    fn chord(&self) -> f32 {
        ((self.b.0 - self.a.0).powi(2) + (self.b.1 - self.a.1).powi(2)).sqrt()
    }

    /// The curve from its start up to `u` (de Casteljau split).
    fn path_to(&self, u: f32) -> Option<Path> {
        let u = clamp01(u);
        if u <= 0.0 {
            return None;
        }
        let c = (lerp(self.a.0, self.c.0, u), lerp(self.a.1, self.c.1, u));
        let end = self.at(u);
        let mut pb = PathBuilder::new();
        pb.move_to(self.a.0, self.a.1);
        pb.quad_to(c.0, c.1, end.0, end.1);
        pb.finish()
    }
}

/// Stroke width factor for a stalk `len` long, so a newborn stalk starts as a hair instead of a round dot.
fn taper(len: f32) -> f32 {
    clamp01(len / 6.0)
}

/// Outlined stroke (ink underneath, color on top).
fn stalk(pm: &mut PixmapMut<'_>, ts: Transform, path: Option<Path>, width: f32, brush: Brush) {
    if let Some(path) = path {
        render::stroke(pm, &path, brush.ink, width + 1.8, ts);
        render::stroke(pm, &path, brush.fill, width, ts);
    }
}

/// Pointed leaf from `at`; `wid` is the bulge control (the leaf is about half that wide).
fn leaf(pm: &mut PixmapMut<'_>, ts: Transform, at: (f32, f32), angle: f32, len: f32, wid: f32, brush: Brush) {
    if len < 0.25 {
        return;
    }
    let (s, c) = angle.sin_cos();
    let dir = (s, -c);
    let n = (c, s);
    let tip = (at.0 + dir.0 * len, at.1 + dir.1 * len);
    let mid = (at.0 + dir.0 * len * 0.45, at.1 + dir.1 * len * 0.45);
    let mut pb = PathBuilder::new();
    pb.move_to(at.0, at.1);
    pb.quad_to(mid.0 + n.0 * wid, mid.1 + n.1 * wid, tip.0, tip.1);
    pb.quad_to(mid.0 - n.0 * wid, mid.1 - n.1 * wid, at.0, at.1);
    pb.close();
    if let Some(path) = pb.finish() {
        render::fill(pm, &path, brush.fill, ts);
        render::stroke(pm, &path, brush.ink, 1.2, ts);
    }
    let vein_end = (at.0 + dir.0 * len * 0.72, at.1 + dir.1 * len * 0.72);
    if let Some(vein) = segment(at, vein_end) {
        let mut ink = brush.ink;
        ink.apply_opacity(0.45);
        render::stroke(pm, &vein, ink, 0.8, ts);
    }
}

fn ellipse_at(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), r: (f32, f32), angle: f32, brush: Option<Brush>, fill: Color) {
    if r.0 < 0.05 || r.1 < 0.05 {
        return;
    }
    let Some(path) = render::ellipse(0.0, 0.0, r.0, r.1) else { return };
    let ts = ts.pre_translate(c.0, c.1).pre_rotate(angle.to_degrees());
    render::fill(pm, &path, fill, ts);
    if let Some(b) = brush {
        render::stroke(pm, &path, b.ink, 1.0, ts);
    }
}

/// Bud, petals and heart at `c`, `size` = petal length when fully open.
fn blossom(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), size: f32, bloom: Bloom, colors: ([u8; 3], [u8; 3]), petals: usize) {
    if bloom.bud <= 0.0 {
        return;
    }
    let (petal, heart) = colors;
    let bud_r = size * 0.42 * bloom.bud;
    let bud_a = 1.0 - bloom.open;
    if bud_a > 0.0 {
        ellipse_at(pm, ts, c, (bud_r * 0.8, bud_r), 0.0, Some(Brush { fill: col(OUT, bud_a), ink: col(OUT, bud_a) }), col(mix(LEAF, petal, 0.55 * bloom.bud), bud_a));
    }
    let len = size * bloom.open * (1.0 - 0.6 * bloom.wilt);
    let alpha = 1.0 - 0.85 * bloom.wilt;
    if len > 0.2 && alpha > 0.0 {
        let ink = Brush { fill: col(petal, alpha), ink: col(mix(petal, PETAL_INK, 0.5), alpha * 0.8) };
        for i in 0..petals {
            let a = i as f32 * TAU / petals as f32 + 0.3;
            let pc = toward(c, a, len * 0.55);
            ellipse_at(pm, ts, pc, (len * 0.36, len * 0.55), a, Some(ink), ink.fill);
        }
        ellipse_at(pm, ts, c, (len * 0.3, len * 0.3), 0.0, None, col(heart, alpha));
    }
}

/// Four-point sparkle.
fn star(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), r: f32, color: Color) {
    if r < 0.1 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(c.0, c.1 - r);
    pb.quad_to(c.0, c.1, c.0 + r, c.1);
    pb.quad_to(c.0, c.1, c.0, c.1 + r);
    pb.quad_to(c.0, c.1, c.0 - r, c.1);
    pb.quad_to(c.0, c.1, c.0, c.1 - r);
    pb.close();
    if let Some(path) = pb.finish() {
        render::fill(pm, &path, color, ts);
    }
}

fn hash01(i: usize, k: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65_535.0
}

fn draw_pot(pm: &mut PixmapMut<'_>, ts: Transform) {
    if let Some(shadow) = render::ellipse(0.0, -2.2, 36.0, 3.2) {
        render::fill(pm, &shadow, Color::from_rgba8(40, 30, 30, 36), ts);
    }
    let ink = col(POT_INK, 1.0);
    if let Some(body) = rounded_poly(&[(-25.0, 0.0), (25.0, 0.0), (31.0, -40.0), (-31.0, -40.0)], 5.0) {
        let stops = vec![GradientStop::new(0.0, col(POT_LIGHT, 1.0)), GradientStop::new(0.55, col(POT, 1.0)), GradientStop::new(1.0, col(POT_DARK, 1.0))];
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        match LinearGradient::new(Point::from_xy(-31.0, 0.0), Point::from_xy(31.0, 0.0), stops, SpreadMode::Pad, Transform::identity()) {
            Some(shader) => paint.shader = shader,
            None => paint.set_color(col(POT, 1.0)),
        }
        pm.fill_path(&body, &paint, tiny_skia::FillRule::Winding, ts, None);
        if let Some(stripe) = rounded_poly(&[(-22.0, -6.0), (-17.5, -6.0), (-21.0, -34.0), (-25.5, -34.0)], 2.0) {
            render::fill(pm, &stripe, col(WHITE, 0.22), ts);
        }
        draw_drop_emblem(pm, ts.pre_translate(0.0, -20.0));
        render::stroke(pm, &body, ink, 2.2, ts);
    }
    let rim = RectF::new(-35.0, -50.0, 35.0, -38.0);
    if let (Some(rim_ink), Some(top_ink)) = (render::rounded_rect(&rim.inflate(1.2), 6.0), render::ellipse(SOIL.0, SOIL.1, 37.2, 7.2)) {
        render::fill(pm, &rim_ink, ink, ts);
        render::fill(pm, &top_ink, ink, ts);
    }
    if let (Some(rim), Some(top)) = (render::rounded_rect(&rim, 5.0), render::ellipse(SOIL.0, SOIL.1, 36.0, 6.0)) {
        render::fill(pm, &rim, col(POT_RIM, 1.0), ts);
        render::fill(pm, &top, col(POT_RIM, 1.0), ts);
    }
    if let Some(line) = segment((-29.0, -41.5), (20.0, -41.5)) {
        render::stroke(pm, &line, col(WHITE, 0.3), 1.6, ts);
    }
    if let Some(dirt) = render::ellipse(SOIL.0, SOIL.1 - 0.3, 30.5, 4.3) {
        render::fill(pm, &dirt, col(DIRT, 1.0), ts);
    }
    for (x, y, r) in [(-16.0, -50.8, 1.1), (-6.0, -48.8, 0.9), (12.0, -51.6, 1.0), (21.0, -49.4, 0.8)] {
        if let Some(grain) = render::circle(x, y, r) {
            render::fill(pm, &grain, col(DIRT_LIGHT, 1.0), ts);
        }
    }
}

/// Giọt's own little drop painted on the pot.
fn draw_drop_emblem(pm: &mut PixmapMut<'_>, ts: Transform) {
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, -6.5);
    pb.cubic_to(1.8, -3.8, 4.8, -1.2, 4.8, 1.8);
    pb.cubic_to(4.8, 4.6, 2.6, 6.4, 0.0, 6.4);
    pb.cubic_to(-2.6, 6.4, -4.8, 4.6, -4.8, 1.8);
    pb.cubic_to(-4.8, -1.2, -1.8, -3.8, 0.0, -6.5);
    pb.close();
    if let Some(drop) = pb.finish() {
        render::fill(pm, &drop, col(WATER, 1.0), ts);
        render::stroke(pm, &drop, col(WATER_INK, 1.0), 1.1, ts);
    }
    if let Some(shine) = render::ellipse(-1.9, 1.0, 1.1, 1.9) {
        render::fill(pm, &shine, col(WHITE, 0.85), ts);
    }
}

/// The seed on the soil, fading as the sprout takes over.
fn draw_seed(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let a = 1.0 - gr.ease(0.3, 1.2);
    if a <= 0.0 {
        return;
    }
    let brush = Brush { fill: col(SEED_BROWN, a), ink: col(WOOD_INK, a) };
    ellipse_at(pm, ts, (5.0, -51.0), (4.4, 2.9), 0.35, Some(brush), brush.fill);
    ellipse_at(pm, ts, (3.8, -52.0), (1.4, 0.8), 0.35, None, col(WHITE, 0.5 * a));
}

/// Round seed leaves at the top of a young stem; they wither away once true leaves take over at `fade_from`.
fn draw_seedling(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, tip: (f32, f32), fade_from: f32) {
    let k = gr.ease(0.1, 0.9) * (1.0 - gr.ease(fade_from, fade_from + 1.0));
    if k <= 0.0 {
        return;
    }
    let spread = 1.05 + gr.droop * 0.55;
    let brush = gr.leaf(LEAF);
    leaf(pm, ts, tip, -spread + gr.jitter(0.0), 8.5 * k, 8.5 * k, brush);
    leaf(pm, ts, tip, spread + gr.jitter(1.0), 8.5 * k, 8.5 * k, brush);
}

fn stem_brush(gr: &Grow) -> Brush {
    Brush { fill: col(mix(STEM, WILT, 0.4 * gr.droop), 1.0), ink: col(OUT, 1.0) }
}

fn main_fruit(kind: PlantKind, gr: &Grow) -> Option<Fruit> {
    let f = match kind {
        PlantKind::Watermelon => melon_fruit(gr),
        PlantKind::Orange => orange_fruits(gr)[0],
        PlantKind::Strawberry => berries(gr)[1].1,
        PlantKind::Sunflower => sunflower_head(gr).fruit,
        PlantKind::Cactus => cactus_fruit(gr),
    };
    f.filter(|f| f.rx > 0.0 && f.ry > 0.0)
}

/// One ripe-or-ripening fruit; `ripe` 0 green .. 1 ready.
pub(crate) fn draw_fruit(pm: &mut PixmapMut<'_>, ts: Transform, kind: PlantKind, f: &Fruit, ripe: f32) {
    if f.rx < 0.2 || f.ry < 0.2 {
        return;
    }
    let ripe = clamp01(ripe);
    let (cx, cy) = f.c;
    let (rx, ry) = (f.rx, f.ry);
    match kind {
        PlantKind::Watermelon => {
            let ink = col([46, 110, 52], 1.0);
            ellipse_at(pm, ts, f.c, (rx, ry), 0.0, Some(Brush { fill: ink, ink }), col([152, 208, 98], 1.0));
            for k in [-0.62f32, -0.2, 0.2, 0.62] {
                let mut pb = PathBuilder::new();
                pb.move_to(cx + k * rx * 0.3, cy - ry * 0.95);
                pb.quad_to(cx + k * rx * 1.3, cy, cx + k * rx * 0.3, cy + ry * 0.95);
                if let Some(stripe) = pb.finish() {
                    render::stroke(pm, &stripe, col([54, 132, 60], 1.0), (rx * 0.16).max(0.6), ts);
                }
            }
            ellipse_at(pm, ts, (cx - rx * 0.4, cy - ry * 0.45), (rx * 0.25, ry * 0.16), -0.4, None, col(WHITE, 0.5));
        }
        PlantKind::Orange => {
            let ink = col([170, 100, 30], 1.0);
            ellipse_at(pm, ts, f.c, (rx, ry), 0.0, Some(Brush { fill: ink, ink }), col(mix(UNRIPE, [250, 152, 44], ripe), 1.0));
            ellipse_at(pm, ts, (cx - rx * 0.35, cy - ry * 0.35), (rx * 0.25, ry * 0.2), -0.6, None, col(WHITE, 0.55));
            leaf(pm, ts, (cx + rx * 0.1, cy - ry * 0.9), 0.9, rx * 0.8, rx * 0.5, Brush { fill: col(LEAF, 1.0), ink: col(OUT, 1.0) });
        }
        PlantKind::Strawberry => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx, cy - ry * 0.6);
            pb.cubic_to(cx + rx * 0.7, cy - ry * 1.05, cx + rx * 1.2, cy - ry * 0.5, cx + rx * 0.85, cy + ry * 0.1);
            pb.cubic_to(cx + rx * 0.6, cy + ry * 0.6, cx + rx * 0.2, cy + ry, cx, cy + ry);
            pb.cubic_to(cx - rx * 0.2, cy + ry, cx - rx * 0.6, cy + ry * 0.6, cx - rx * 0.85, cy + ry * 0.1);
            pb.cubic_to(cx - rx * 1.2, cy - ry * 0.5, cx - rx * 0.7, cy - ry * 1.05, cx, cy - ry * 0.6);
            pb.close();
            if let Some(berry) = pb.finish() {
                render::fill(pm, &berry, col(mix([226, 240, 196], [236, 62, 76], ripe), 1.0), ts);
                render::stroke(pm, &berry, col(mix(OUT, [160, 36, 52], ripe), 1.0), 1.1, ts);
            }
            for (sx, sy) in [(-0.4, -0.15), (0.0, -0.25), (0.4, -0.15), (-0.25, 0.25), (0.25, 0.25), (0.0, 0.6)] {
                ellipse_at(pm, ts, (cx + sx * rx, cy + sy * ry), (rx * 0.07 + 0.3, ry * 0.08 + 0.3), 0.0, None, col([252, 222, 112], 1.0));
            }
            let calyx = Brush { fill: col(LEAF_DEEP, 1.0), ink: col(OUT, 1.0) };
            for k in [-1.2f32, -0.4, 0.4, 1.2] {
                leaf(pm, ts, (cx, cy - ry * 0.62), k, rx * 0.55, rx * 0.35, calyx);
            }
        }
        PlantKind::Sunflower => {
            let petals = Brush { fill: col(YELLOW, 1.0), ink: col(PETAL_INK, 1.0) };
            for i in 0..12 {
                let ang = i as f32 * TAU / 12.0;
                ellipse_at(pm, ts, toward(f.c, ang, rx * 1.15), (rx * 0.22, rx * 0.4), ang, Some(petals), petals.fill);
            }
            ellipse_at(pm, ts, f.c, (rx, ry), 0.0, Some(Brush { fill: col([70, 44, 26], 1.0), ink: col([70, 44, 26], 1.0) }), col([110, 70, 38], 1.0));
            seed_spiral(pm, ts, f.c, rx, 1.0);
        }
        PlantKind::Cactus => {
            let ink = col([150, 40, 86], 1.0);
            ellipse_at(pm, ts, f.c, (rx, ry), 0.0, Some(Brush { fill: ink, ink }), col(mix(UNRIPE, [230, 72, 124], ripe), 1.0));
            for (k, (sx, sy)) in [(-0.45f32, -0.2f32), (0.4, 0.1), (-0.1, 0.5), (0.3, -0.5)].into_iter().enumerate() {
                star(pm, ts, (cx + sx * rx, cy + sy * ry), 1.3 + 0.2 * k as f32, col([255, 236, 160], 1.0));
            }
            for k in [-0.6f32, 0.0, 0.6] {
                leaf(pm, ts, (cx + k * rx * 0.6, cy - ry * 0.85), k * 0.8, ry * 0.35, ry * 0.25, Brush { fill: col(mix(LEAF, [230, 72, 124], 0.3), 1.0), ink: col(OUT, 1.0) });
            }
            ellipse_at(pm, ts, (cx - rx * 0.4, cy - ry * 0.3), (rx * 0.2, ry * 0.15), -0.5, None, col(WHITE, 0.45));
        }
    }
}

fn seed_spiral(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), r: f32, a: f32) {
    for i in 0..18 {
        let rr = r * 0.82 * ((i as f32 + 0.5) / 18.0).sqrt();
        let ang = i as f32 * 2.399_963;
        ellipse_at(pm, ts, (c.0 + rr * ang.cos(), c.1 + rr * ang.sin()), (0.85, 0.85), 0.0, None, col([196, 150, 90], a));
    }
}

// --- Watermelon: a vine that spills over the rim, yellow flowers, a striped melon resting in the pot.

fn melon_stem(gr: &Grow) -> Curve {
    let h = 8.0 * gr.ease(0.1, 1.0) + 24.0 * gr.ramp(1.0, 3.0) + 10.0 * gr.ramp(3.0, 4.5);
    let tip = (SOIL.0 + gr.sway * h / 42.0 + gr.droop * 9.0, SOIL.1 - h * (1.0 - 0.16 * gr.droop));
    Curve { a: SOIL, c: (SOIL.0 - 7.0, SOIL.1 - h * 0.55), b: tip }
}

fn melon_vine(gr: &Grow) -> Curve {
    Curve { a: (2.0, -51.0), c: (34.0 + gr.sway * 0.3, -74.0 + gr.droop * 10.0), b: (46.0, -34.0 + gr.droop * 4.0) }
}

fn melon_fruit(gr: &Grow) -> Option<Fruit> {
    let f = gr.ease(5.0, 6.0);
    (f > 0.0).then_some(Fruit { c: (-15.0, SOIL.1 - 4.0 * f), rx: 17.0 * f, ry: 13.5 * f })
}

fn lobed_leaf(pm: &mut PixmapMut<'_>, ts: Transform, at: (f32, f32), angle: f32, size: f32, brush: Brush) {
    leaf(pm, ts, at, angle - 0.55, size * 0.72, size * 0.55, brush);
    leaf(pm, ts, at, angle + 0.55, size * 0.72, size * 0.55, brush);
    leaf(pm, ts, at, angle, size, size * 0.62, brush);
}

fn draw_watermelon(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let stem = melon_stem(gr);
    let vine = melon_vine(gr);
    let v = gr.ease(2.4, 4.2);
    let brush = gr.leaf(LEAF);
    stalk(pm, ts, vine.path_to(v), 2.0 * taper(v * 60.0), stem_brush(gr));
    if v > 0.0 {
        let end = vine.at(v);
        let k = 4.0 * v;
        let mut pb = PathBuilder::new();
        pb.move_to(end.0, end.1);
        pb.quad_to(end.0 + k, end.1 - k, end.0 + 1.5 * k, end.1);
        pb.quad_to(end.0 + k, end.1 + 0.8 * k, end.0 + 0.7 * k, end.1 + 0.1 * k);
        if let Some(curl) = pb.finish() {
            render::stroke(pm, &curl, col(OUT, 1.0), 1.0, ts);
        }
        let vine_leaf = 11.0 * gr.ease(3.3, 4.3);
        lobed_leaf(pm, ts, vine.at(0.5), 1.0 + gr.droop * 0.5 + gr.jitter(7.0), vine_leaf, brush);
    }
    stalk(pm, ts, stem.path_to(1.0), (2.4 + 1.0 * gr.ramp(1.0, 3.0)) * taper(stem.chord()), stem_brush(gr));
    for (i, &(u, side, thr)) in [(0.45, -1.0, 1.0), (0.6, 1.0, 1.5), (0.78, -1.0, 2.1), (0.92, 1.0, 2.7), (0.3, 1.0, 3.3), (0.18, -1.0, 3.8)].iter().enumerate() {
        let size = 16.0 * gr.ease(thr, thr + 1.0);
        let angle = side * (1.2 + 0.45 * gr.droop) + gr.jitter(i as f32);
        lobed_leaf(pm, ts, stem.at(u), angle, size, brush);
    }
    draw_seedling(pm, ts, gr, stem.b, 3.0);
    let bloom = Bloom { bud: gr.ease(3.6, 4.4), open: gr.ease(4.4, 5.2), wilt: gr.ease(5.4, 6.0) };
    blossom(pm, ts, add(stem.b, (0.0, -2.0)), 6.0, bloom, (YELLOW, AMBER), 5);
    blossom(pm, ts, vine.at(v.min(0.85)), 5.0, bloom, (YELLOW, AMBER), 5);
    if let Some(f) = melon_fruit(gr) {
        draw_fruit(pm, ts, PlantKind::Watermelon, &f, 1.0);
    }
}

// --- Orange: a little tree, a round canopy, white blossoms, oranges ripening from green.

const CANOPY: [(f32, f32, f32); 6] = [(0.0, 0.0, 1.0), (-0.55, 0.25, 0.7), (0.55, 0.25, 0.7), (-0.35, -0.45, 0.68), (0.4, -0.45, 0.66), (0.0, 0.45, 0.6)];
const ORANGE_SPOTS: [(f32, f32); 3] = [(0.08, 0.5), (-0.55, 0.05), (0.55, -0.15)];
const BLOSSOM_SPOTS: [(f32, f32); 5] = [(-0.45, -0.2), (0.35, -0.4), (0.08, 0.3), (0.62, 0.22), (-0.15, -0.65)];

fn orange_trunk(gr: &Grow) -> Curve {
    let h = 8.0 * gr.ease(0.1, 1.0) + 28.0 * gr.ramp(1.0, 3.0) + 10.0 * gr.ramp(3.0, 5.0);
    let tip = (SOIL.0 + gr.sway * h / 46.0 + gr.droop * 6.0, SOIL.1 - h * (1.0 - 0.08 * gr.droop));
    Curve { a: SOIL, c: (SOIL.0 + 2.0, SOIL.1 - h * 0.5), b: tip }
}

/// Canopy center and radius.
fn orange_canopy(gr: &Grow) -> ((f32, f32), f32) {
    let tip = orange_trunk(gr).b;
    let r = 22.0 * gr.ease(1.8, 3.6) + 7.0 * gr.ramp(3.6, 5.0);
    ((tip.0 + gr.sway * 0.4, tip.1 - r * 0.5 + gr.droop * 3.0), r)
}

fn orange_fruits(gr: &Grow) -> [Option<Fruit>; 3] {
    let f = gr.ease(5.0, 6.0);
    let (c, r) = orange_canopy(gr);
    ORANGE_SPOTS.map(|(sx, sy)| (f > 0.0).then_some(Fruit { c: (c.0 + sx * r, c.1 + sy * r + gr.droop * 2.0), rx: 7.5 * f, ry: 7.5 * f }))
}

fn draw_orange(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let trunk = orange_trunk(gr);
    let wood = gr.ramp(1.6, 3.2);
    let bark = Brush { fill: col(mix(mix(STEM, WILT, 0.4 * gr.droop), WOOD, wood), 1.0), ink: col(mix(OUT, WOOD_INK, wood), 1.0) };
    stalk(pm, ts, trunk.path_to(1.0), (2.2 + 3.5 * gr.ramp(1.5, 4.5)) * taper(trunk.chord()), bark);
    let brush = gr.leaf(LEAF);
    for (i, &(u, side, thr)) in [(0.55, -1.0, 1.0), (0.75, 1.0, 1.4), (0.92, -1.0, 1.9)].iter().enumerate() {
        let size = 10.0 * gr.ease(thr, thr + 0.8);
        leaf(pm, ts, trunk.at(u), side * (0.9 + 0.6 * gr.droop) + gr.jitter(i as f32), size, size * 0.6, brush);
    }
    draw_seedling(pm, ts, gr, trunk.b, 2.2);
    let (c, r) = orange_canopy(gr);
    if r > 0.3 {
        let deep = gr.leaf(LEAF_DEEP);
        for (i, k) in [0.0f32, 1.1, 2.2, 3.1, 4.0, 5.0, 5.8].into_iter().enumerate() {
            let at = toward(c, k, r * 0.92);
            leaf(pm, ts, at, k + gr.jitter(i as f32 + 3.0), r * 0.28, r * 0.2, deep);
        }
        for &(ox, oy, rr) in &CANOPY {
            ellipse_at(pm, ts, (c.0 + ox * r, c.1 + oy * r), (rr * r + 1.3, rr * r + 1.3), 0.0, None, deep.ink);
        }
        for &(ox, oy, rr) in &CANOPY {
            ellipse_at(pm, ts, (c.0 + ox * r, c.1 + oy * r), (rr * r, rr * r), 0.0, None, deep.fill);
        }
        let light = gr.leaf(LEAF);
        for &(ox, oy, rr) in &CANOPY[..5] {
            ellipse_at(pm, ts, (c.0 + ox * r - rr * r * 0.2, c.1 + oy * r - rr * r * 0.25), (rr * r * 0.62, rr * r * 0.55), 0.0, None, light.fill);
        }
    }
    let bloom = Bloom { bud: gr.ease(3.8, 4.6), open: gr.ease(4.6, 5.3), wilt: gr.ease(5.3, 5.9) };
    for &(sx, sy) in &BLOSSOM_SPOTS {
        blossom(pm, ts, (c.0 + sx * r, c.1 + sy * r), 4.6, bloom, (WHITE, YELLOW), 5);
    }
    let ripe = gr.ramp(5.5, 6.0);
    for f in orange_fruits(gr).iter().rev().flatten() {
        draw_fruit(pm, ts, PlantKind::Orange, f, ripe);
    }
}

// --- Strawberry: a low rosette of trifoliate leaves, white flowers on arching stalks, berries hanging over the rim.

const STRAWBERRY_LEAVES: [(f32, f32, f32); 7] = [(-1.15, 22.0, 0.9), (1.1, 22.0, 1.3), (-0.45, 30.0, 1.7), (0.5, 29.0, 2.2), (0.02, 34.0, 2.8), (-0.85, 26.0, 3.3), (0.82, 25.0, 3.7)];
const BERRY_ENDS: [(f32, f32); 3] = [(-34.0, -42.0), (14.0, -34.0), (35.0, -41.0)];

fn berry_stalk(gr: &Grow, end: (f32, f32)) -> Curve {
    let end = (end.0 + gr.sway * 0.6, end.1 + gr.droop * 3.0);
    Curve { a: (end.0.signum() * 2.0, SOIL.1 - 1.0), c: (end.0 * 0.55, SOIL.1 - 30.0 + gr.droop * 8.0), b: end }
}

/// Stalk, flower spot and berry for each of the three stalks.
fn berries(gr: &Grow) -> [(Curve, Option<Fruit>); 3] {
    let f = gr.ease(4.9, 6.0);
    BERRY_ENDS.map(|end| {
        let stalk = berry_stalk(gr, end);
        let s = gr.ease(3.3, 4.2);
        let at = stalk.at(s);
        (stalk, (f > 0.0).then_some(Fruit { c: (at.0, at.1 + 9.0 * f), rx: 7.0 * f, ry: 8.5 * f }))
    })
}

fn draw_strawberry(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let tip = (SOIL.0 + gr.sway * 0.3, SOIL.1 - 7.0 * gr.ease(0.1, 1.0));
    let crown = Curve { a: SOIL, c: SOIL, b: tip };
    stalk(pm, ts, crown.path_to(1.0), 1.8 * taper(crown.chord()), stem_brush(gr));
    draw_seedling(pm, ts, gr, tip, 2.0);
    let brush = gr.leaf(LEAF);
    for (i, &(a, len, thr)) in STRAWBERRY_LEAVES.iter().enumerate() {
        let l = len * gr.ease(thr, thr + 1.1) * (1.0 - 0.1 * gr.droop);
        if l < 0.3 {
            continue;
        }
        let a = a + a.signum() * gr.droop * 0.5 + gr.jitter(i as f32);
        let end = add(toward(SOIL, a, l), (gr.sway * l / 34.0, 0.0));
        let ctrl = toward(SOIL, a * 0.6, l * 0.55);
        let petiole = Curve { a: SOIL, c: ctrl, b: end };
        stalk(pm, ts, petiole.path_to(1.0), 1.4 * taper(l), stem_brush(gr));
        let k = l * 0.42;
        let dir = petiole.angle_at(1.0);
        leaf(pm, ts, end, dir - 0.75, k * 0.85, k * 0.8, brush);
        leaf(pm, ts, end, dir + 0.75, k * 0.85, k * 0.8, brush);
        leaf(pm, ts, end, dir, k, k * 0.85, brush);
    }
    let s = gr.ease(3.3, 4.2);
    let bloom = Bloom { bud: gr.ease(3.6, 4.4), open: gr.ease(4.4, 5.2), wilt: gr.ease(5.3, 5.9) };
    let ripe = gr.ramp(5.4, 6.0);
    for (curve, fruit) in berries(gr) {
        stalk(pm, ts, curve.path_to(s), 1.2 * taper(s * 40.0), stem_brush(gr));
        blossom(pm, ts, curve.at(s), 6.0, bloom, (WHITE, YELLOW), 5);
        if let Some(f) = fruit {
            draw_fruit(pm, ts, PlantKind::Strawberry, &f, ripe);
        }
    }
}

// --- Sunflower: one tall stem, big leaves, a head that opens, then turns into a seed head.

fn sun_stem(gr: &Grow) -> Curve {
    let h = 12.0 * gr.ease(0.1, 1.0) + 36.0 * gr.ramp(1.0, 3.0) + 28.0 * gr.ramp(3.0, 5.0);
    let tip = (SOIL.0 + gr.sway * 1.3 * h / 76.0 + gr.droop * 12.0, SOIL.1 - h * (1.0 - 0.1 * gr.droop));
    Curve { a: SOIL, c: (SOIL.0 - 3.0, SOIL.1 - h * 0.5), b: tip }
}

#[derive(Clone, Copy, Debug)]
struct Head {
    c: (f32, f32),
    tilt: f32,
    disk: f32,
    bloom: Bloom,
    seedy: f32,
    /// The seed head, once it starts forming.
    fruit: Option<Fruit>,
}

fn sunflower_head(gr: &Grow) -> Head {
    let tip = sun_stem(gr).b;
    let bloom = Bloom { bud: gr.ease(3.4, 4.4), open: gr.ease(4.4, 5.2), wilt: 0.0 };
    let seedy = gr.ease(5.2, 6.0);
    let disk = 4.5 * bloom.bud + 4.5 * bloom.open + 3.5 * seedy;
    let tilt = 0.22 + gr.droop * 0.9 + gr.jitter(9.0);
    let c = toward(tip, tilt, disk * 0.55);
    let fruit = (seedy > 0.0).then_some(Fruit { c, rx: disk, ry: disk });
    Head { c, tilt, disk, bloom, seedy, fruit }
}

fn draw_sunflower(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let stem = sun_stem(gr);
    stalk(pm, ts, stem.path_to(1.0), (2.6 + 2.4 * gr.ramp(1.0, 4.0)) * taper(stem.chord()), stem_brush(gr));
    let brush = gr.leaf(LEAF);
    for (i, &(u, side, thr)) in [(0.28, -1.0, 1.0), (0.46, 1.0, 1.6), (0.64, -1.0, 2.3), (0.8, 1.0, 3.0)].iter().enumerate() {
        let size = 17.0 * gr.ease(thr, thr + 1.0);
        leaf(pm, ts, stem.at(u), side * (1.0 + 0.6 * gr.droop) + gr.jitter(i as f32), size, size * 0.8, brush);
    }
    draw_seedling(pm, ts, gr, stem.b, 3.4);
    let h = sunflower_head(gr);
    if h.bloom.bud <= 0.0 {
        return;
    }
    let hts = ts.pre_translate(h.c.0, h.c.1).pre_rotate(h.tilt.to_degrees());
    let sepal = gr.leaf(LEAF_DEEP);
    for i in 0..10 {
        let a = i as f32 * TAU / 10.0 + 0.15;
        leaf(pm, hts, toward((0.0, 0.0), a, h.disk * 0.6), a, 5.5 * h.bloom.bud, 3.5 * h.bloom.bud, sepal);
    }
    let len = 12.0 * h.bloom.open * (1.0 - 0.25 * h.seedy);
    if len > 0.2 {
        let petal = Brush { fill: col(mix(YELLOW, AMBER, 0.5 * h.seedy), 1.0), ink: col(PETAL_INK, 1.0) };
        for i in 0..13 {
            let a = i as f32 * TAU / 13.0;
            ellipse_at(pm, hts, toward((0.0, 0.0), a, h.disk * 0.85 + len * 0.5), (3.6 * h.bloom.open, len * 0.5), a, Some(petal), petal.fill);
        }
    }
    let disk_rgb = mix(mix(LEAF_DEEP, [140, 92, 46], h.bloom.open), [92, 58, 32], h.seedy);
    ellipse_at(pm, hts, (0.0, 0.0), (h.disk, h.disk), 0.0, Some(Brush { fill: col(WOOD_INK, 1.0), ink: col(WOOD_INK, 1.0) }), col(disk_rgb, 1.0));
    seed_spiral(pm, hts, (0.0, 0.0), h.disk, h.bloom.open * (0.35 + 0.65 * h.seedy));
    let cover = 1.0 - h.bloom.open;
    if cover > 0.0 {
        ellipse_at(pm, hts, (0.0, 0.0), (h.disk + 1.2, h.disk + 1.2), 0.0, Some(Brush { fill: col(OUT, cover), ink: col(OUT, cover) }), col(LEAF_DEEP, cover));
        for k in [-0.5f32, 0.0, 0.5] {
            leaf(pm, hts, (0.0, h.disk * 0.9), k, h.disk * 1.5, h.disk * 0.7, Brush { fill: col(LEAF, cover), ink: col(OUT, cover) });
        }
    }
}

// --- Cactus: a round nub that becomes a ribbed column with arms, a pink flower, then a pink fruit on top.

#[derive(Clone, Copy, Debug)]
struct Column {
    h: f32,
    half_w: f32,
    lean: f32,
}

fn cactus_column(gr: &Grow) -> Column {
    Column {
        h: 7.0 * gr.ease(0.05, 1.0) + 20.0 * gr.ramp(1.0, 3.0) + 15.0 * gr.ramp(3.0, 4.5),
        half_w: 4.5 * gr.ease(0.05, 1.0) + 6.0 * gr.ramp(1.0, 2.5) + 4.0 * gr.ramp(2.5, 4.0),
        lean: gr.sway * 0.012 + gr.droop * 0.1,
    }
}

fn cactus_fruit(gr: &Grow) -> Option<Fruit> {
    let f = gr.ease(5.0, 6.0);
    let col = cactus_column(gr);
    (f > 0.0).then(|| {
        let c = turn((SOIL.0, SOIL.1 - col.h - col.half_w - 6.5 * f), SOIL, col.lean);
        Fruit { c, rx: 6.5 * f, ry: 8.0 * f }
    })
}

fn draw_cactus(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let column = cactus_column(gr);
    if column.half_w < 0.3 {
        return;
    }
    let cts = ts.pre_translate(SOIL.0, SOIL.1).pre_rotate(column.lean.to_degrees());
    let green = mix([96, 176, 104], WILT, 0.35 * gr.droop);
    let skin = Brush { fill: col(green, 1.0), ink: col(OUT, 1.0) };
    let (h, bw) = (column.h, column.half_w);
    for (side, y, out, up, w, a) in [(1.0f32, 0.42, 8.0, 13.0, 0.9, gr.ease(2.2, 3.4)), (-1.0, 0.62, 6.5, 10.0, 0.8, gr.ease(2.8, 4.0))] {
        if a <= 0.0 {
            continue;
        }
        let base = (side * bw * 0.6, -h * y);
        let elbow = (side * (bw + out * a), -h * y);
        let tip = (elbow.0, elbow.1 - up * a);
        let mut pb = PathBuilder::new();
        pb.move_to(base.0, base.1);
        pb.line_to(elbow.0 - side * 2.0 * a, elbow.1);
        pb.quad_to(elbow.0, elbow.1, elbow.0, elbow.1 - 2.0 * a);
        pb.line_to(tip.0, tip.1);
        if let Some(arm) = pb.finish() {
            render::stroke(pm, &arm, skin.ink, bw * w + 2.4, cts);
            render::stroke(pm, &arm, skin.fill, bw * w, cts);
        }
        spine(pm, cts, (tip.0, tip.1 - bw * w * 0.5), 0.0, 2.6 * a);
        spine(pm, cts, (elbow.0 + side * bw * w * 0.5, elbow.1 - 3.0 * a), side * 1.4, 2.2 * a);
    }
    let body = RectF::new(-bw, -h - bw, bw, bw * 0.4);
    if let Some(path) = render::rounded_rect(&body, bw) {
        render::fill(pm, &path, skin.fill, cts);
        if let Some(shine) = render::rounded_rect(&RectF::new(-bw * 0.75, -h - bw * 0.7, -bw * 0.4, -h * 0.25), bw * 0.2) {
            render::fill(pm, &shine, col(WHITE, 0.2), cts);
        }
        for x in [-0.45f32, 0.45] {
            let mut pb = PathBuilder::new();
            pb.move_to(x * bw, -h - bw * 0.45);
            pb.quad_to(x * bw * 1.25, -h * 0.5, x * bw, -1.0);
            if let Some(rib) = pb.finish() {
                render::stroke(pm, &rib, col(mix(green, OUT, 0.5), 0.8), 1.0, cts);
            }
        }
        render::stroke(pm, &path, skin.ink, 1.4, cts);
    }
    let k = gr.ease(0.8, 2.0);
    for (fx, fy) in [(-1.0f32, 0.25f32), (1.0, 0.35), (-1.0, 0.62), (1.0, 0.75), (-0.45, 0.15), (0.45, 0.45), (-0.45, 0.82), (0.45, 0.92), (0.0, 0.55)] {
        let at = (fx * bw, -(h + bw * 0.6) * fy);
        spine(pm, cts, at, fx * 1.3, 2.4 * k);
    }
    let top = (0.0, -h - bw);
    let bloom = Bloom { bud: gr.ease(3.6, 4.5), open: gr.ease(4.5, 5.2), wilt: gr.ease(5.2, 5.8) };
    blossom(pm, cts, (top.0, top.1 - 1.0), 7.0, bloom, ([255, 128, 176], [255, 222, 120]), 8);
    if let Some(f) = cactus_fruit(gr) {
        draw_fruit(pm, ts, PlantKind::Cactus, &f, gr.ramp(5.4, 6.0));
    }
}

/// A little tuft of three pale needles.
fn spine(pm: &mut PixmapMut<'_>, ts: Transform, at: (f32, f32), angle: f32, len: f32) {
    if len < 0.2 {
        return;
    }
    let mut pb = PathBuilder::new();
    for d in [-0.5f32, 0.0, 0.5] {
        let end = toward(at, angle + d, len);
        pb.move_to(at.0, at.1);
        pb.line_to(end.0, end.1);
    }
    if let Some(path) = pb.finish() {
        render::stroke(pm, &path, col([250, 246, 220], 0.95), 0.8, ts);
    }
}

/// Cành mai for Tết: a twig stuck in the soil with yellow apricot blossoms and a tiny red envelope.
fn draw_apricot(pm: &mut PixmapMut<'_>, ts: Transform, t: f32) {
    let ts = ts.pre_translate(-12.0, SOIL.1).pre_rotate((t * 1.1).sin() * 1.2);
    let main = Curve { a: (0.0, 0.0), c: (-14.0, -44.0), b: (-26.0, -78.0) };
    let twig_a = Curve { a: main.at(0.5), c: (-30.0, -50.0), b: (-36.0, -58.0) };
    let twig_b = Curve { a: main.at(0.72), c: (-12.0, -66.0), b: (-6.0, -78.0) };
    let bark = Brush { fill: col(WOOD, 1.0), ink: col(WOOD_INK, 1.0) };
    stalk(pm, ts, main.path_to(1.0), 2.4, bark);
    stalk(pm, ts, twig_a.path_to(1.0), 1.5, bark);
    stalk(pm, ts, twig_b.path_to(1.0), 1.5, bark);
    let string_top = twig_a.at(0.55);
    if let Some(string) = segment(string_top, (string_top.0, string_top.1 + 5.0)) {
        render::stroke(pm, &string, col([200, 40, 40], 1.0), 0.8, ts);
    }
    let env = RectF::from_xywh(string_top.0 - 3.5, string_top.1 + 5.0, 7.0, 10.0);
    if let Some(card) = render::rounded_rect(&env, 1.2) {
        render::fill(pm, &card, col([222, 44, 44], 1.0), ts);
        render::stroke(pm, &card, col([150, 20, 24], 1.0), 0.8, ts);
    }
    ellipse_at(pm, ts, (env.center().x, env.top + 4.0), (1.4, 1.4), 0.0, None, col([252, 206, 70], 1.0));
    let open = Bloom { bud: 1.0, open: 1.0, wilt: 0.0 };
    let flowers = [main.b, twig_a.b, twig_b.b, add(main.at(0.35), (4.0, -2.0)), add(main.at(0.6), (-5.0, 0.0)), add(twig_a.at(0.45), (1.0, -4.0)), add(main.at(0.86), (5.0, -1.0))];
    for c in flowers {
        blossom(pm, ts, c, 4.6, open, ([255, 206, 40], [236, 120, 30]), 5);
    }
    for c in [add(main.at(0.2), (-3.0, 0.0)), add(twig_b.at(0.5), (3.0, 0.0)), add(twig_a.at(0.85), (0.0, 3.0))] {
        ellipse_at(pm, ts, c, (1.8, 2.2), 0.0, Some(Brush { fill: col([232, 160, 20], 1.0), ink: col([200, 130, 20], 1.0) }), col([255, 206, 40], 1.0));
    }
}

/// Crosses the plant box every `BUTTERFLY_CYCLE_S` from the pot's first frame, alternating direction, fading in and out at the edges.
fn draw_butterfly(pm: &mut PixmapMut<'_>, ts: Transform, t: f32) {
    let n = (t / BUTTERFLY_CYCLE_S).floor();
    let u = (t - n * BUTTERFLY_CYCLE_S) / BUTTERFLY_FLIGHT_S;
    if !(0.0..1.0).contains(&u) {
        return;
    }
    let dir = if n.rem_euclid(2.0) < 1.0 { 1.0 } else { -1.0 };
    let half = BOX_W * 0.5 + BUTTERFLY_MARGIN * 0.5;
    let x = dir * lerp(-half, half, u);
    let y = -BOX_H * 0.66 + (u * TAU * 1.5).sin() * 14.0 + (t * 5.0).sin() * 2.5;
    let opacity = smooth(u / BUTTERFLY_FADE) * smooth((1.0 - u) / BUTTERFLY_FADE);
    let flap = 0.3 + 0.7 * (t * 13.0).sin().abs();
    let mut at = Point::from_xy(x, y);
    ts.map_point(&mut at);
    draw_faded(pm, PointF::new(at.x, at.y), BUTTERFLY_REACH * ts.sy, opacity, |pm, c| {
        paint_butterfly(pm, Transform::from_translate(c.x, c.y).pre_scale(ts.sx, ts.sy).pre_rotate(dir * 12.0), dir * flap);
    });
}

/// `ts` centers the butterfly; `flap` squeezes the wings toward the body (negative mirrors them).
fn paint_butterfly(pm: &mut PixmapMut<'_>, ts: Transform, flap: f32) {
    let wings = ts.pre_scale(flap, 1.0);
    let ink = Brush { fill: col([150, 88, 128], 1.0), ink: col([150, 88, 128], 1.0) };
    for side in [-1.0f32, 1.0] {
        ellipse_at(pm, wings, (side * 4.6, -2.2), (4.8, 3.6), side * 0.5, Some(ink), col([255, 184, 214], 1.0));
        ellipse_at(pm, wings, (side * 3.4, 2.6), (3.2, 2.6), -side * 0.4, Some(ink), col([255, 224, 128], 1.0));
        ellipse_at(pm, wings, (side * 5.4, -2.8), (1.1, 1.1), 0.0, None, col(WHITE, 0.9));
    }
    if let Some(body) = segment((0.0, -3.0), (0.0, 4.0)) {
        render::stroke(pm, &body, col([90, 60, 80], 1.0), 1.8, ts);
    }
    let mut pb = PathBuilder::new();
    for side in [-1.0f32, 1.0] {
        pb.move_to(0.0, -3.4);
        pb.quad_to(side * 0.6, -6.0, side * 2.4, -7.2);
    }
    if let Some(antennae) = pb.finish() {
        render::stroke(pm, &antennae, col([90, 60, 80], 1.0), 0.7, ts);
    }
}

/// Rough plant height above the soil, for placing effects around it.
fn plant_top(kind: PlantKind, g: f32) -> f32 {
    let full = match kind {
        PlantKind::Watermelon => 60.0,
        PlantKind::Orange => 96.0,
        PlantKind::Strawberry => 44.0,
        PlantKind::Sunflower => 100.0,
        PlantKind::Cactus => 70.0,
    };
    let r = |a: f32, b: f32| clamp01((g - a) / (b - a));
    full * (0.12 * r(0.0, 1.0) + 0.5 * r(1.0, 3.0) + 0.38 * r(3.0, 5.0)) + 6.0
}

/// Burst after watering: stars pop around the plant one after another, rise a little and fade.
fn draw_sparkles(pm: &mut PixmapMut<'_>, ts: Transform, kind: PlantKind, gr: &Grow, s: f32) {
    let top = plant_top(kind, gr.g);
    let cy = SOIL.1 - (top * 0.55).max(10.0);
    let spread = (top * 0.5).clamp(16.0, 40.0);
    for i in 0..SPARKLE_STARS {
        let u = (s - i as f32 * SPARKLE_STAGGER_S) / SPARKLE_LIFE_S;
        if !(0.0..1.0).contains(&u) {
            continue;
        }
        let ang = i as f32 * TAU / SPARKLE_STARS as f32 + 0.4;
        let rr = spread * (0.65 + 0.35 * hash01(i, 7));
        let c = (ang.cos() * rr, cy + ang.sin() * rr * 0.8 - u * 7.0);
        let size = (u * PI).sin() * 5.5;
        let tint = if i % 2 == 0 { [255, 240, 140] } else { [186, 230, 255] };
        star(pm, ts, c, size, col(tint, 1.0 - 0.6 * u * u));
        star(pm, ts, c, size * 0.45, col(WHITE, 1.0 - u * u));
    }
}

/// Mây Mẹ's sparkly rain falling from the top of the box onto the soil.
fn draw_rain(pm: &mut PixmapMut<'_>, ts: Transform, r: f32) {
    let a = smooth(r / 0.4);
    if a <= 0.0 {
        return;
    }
    let top = -BOX_H;
    let floor = SOIL.1 - 1.0;
    let fall = floor - top;
    for i in 0..RAIN_DROPS {
        let x = -40.0 + 80.0 * hash01(i, 1);
        let y = top + (r * RAIN_SPEED + hash01(i, 2) * fall).rem_euclid(fall);
        let mut pb = PathBuilder::new();
        pb.move_to(x, y - 5.0);
        pb.quad_to(x + 2.2, y + 0.5, x, y + 2.0);
        pb.quad_to(x - 2.2, y + 0.5, x, y - 5.0);
        pb.close();
        if let Some(drop) = pb.finish() {
            render::fill(pm, &drop, col(WATER, 0.9 * a), ts);
            render::stroke(pm, &drop, col(WATER_INK, 0.6 * a), 0.7, ts);
        }
        ellipse_at(pm, ts, (x - 0.6, y - 0.5), (0.6, 1.0), 0.0, None, col(WHITE, 0.85 * a));
        if floor - y < 6.0 {
            let k = 1.0 - (floor - y) / 6.0;
            if let Some(ring) = render::ellipse(x, floor, 1.5 + 3.0 * k, 0.6 + 0.8 * k) {
                render::stroke(pm, &ring, col(WATER, 0.8 * a * (1.0 - k)), 0.8, ts);
            }
        }
        if i % 3 == 0 {
            star(pm, ts, (x + 3.5, y - 5.0), 2.6 * (r * 9.0 + i as f32).sin().abs(), col([236, 246, 255], a));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    const SCALE: f32 = 1.0;

    fn view(plant: PlantKind, growth: f32) -> PotView {
        PotView { plant, growth, freshness: 1.0, t: 0.8, sparkle: None, rain: None, apricot_branch: false, butterfly: false }
    }

    fn canvas() -> (Pixmap, PointF) {
        let b = bounds(PointF::new(0.0, 0.0), SCALE);
        let pm = Pixmap::new(b.width().ceil() as u32 + 4, b.height().ceil() as u32 + 4).expect("pixmap");
        (pm, PointF::new(-b.left + 2.0, -b.top + 2.0))
    }

    fn paint(v: &PotView) -> (Pixmap, PointF) {
        let (mut pm, base) = canvas();
        draw(&mut pm.as_mut(), v, base, SCALE);
        (pm, base)
    }

    fn bbox(pm: &Pixmap) -> Option<RectF> {
        let w = pm.width() as usize;
        pm.pixels().iter().enumerate().filter(|(_, p)| p.alpha() > 8).fold(None, |acc: Option<RectF>, (i, _)| {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let r = RectF::new(x, y, x + 1.0, y + 1.0);
            Some(acc.map_or(r, |a| a.union(&r)))
        })
    }

    /// Mean absolute channel difference per pixel.
    fn diff(a: &Pixmap, b: &Pixmap) -> f64 {
        let sum: u64 = a.data().iter().zip(b.data()).map(|(x, y)| u64::from(x.abs_diff(*y))).sum();
        sum as f64 / (a.width() * a.height()) as f64
    }

    fn alpha(pm: &Pixmap, x: f32, y: f32) -> u8 {
        pm.pixel(x as u32, y as u32).map_or(0, |c| c.alpha())
    }

    #[test]
    fn every_plant_and_stage_stays_inside_the_logical_box() {
        let (w, h) = logical_size();
        for kind in PlantKind::ALL {
            for i in 0..=24 {
                for fresh in [1.0, DROOP_FRESHNESS] {
                    let mut v = view(kind, i as f32 * 0.25);
                    v.freshness = fresh;
                    v.apricot_branch = true;
                    let (pm, base) = paint(&v);
                    let bb = bbox(&pm).expect("pot drawn");
                    let boxr = RectF::new(base.x - w * 0.5, base.y - h, base.x + w * 0.5, base.y + 1.0).inflate(1.5);
                    assert_eq!(boxr.intersection(&bb), Some(bb), "{kind:?} g={} fresh={fresh}: {bb:?} vs {boxr:?}", v.growth);
                }
            }
        }
    }

    #[test]
    fn effects_stay_inside_bounds_and_background_stays_clear() {
        for kind in PlantKind::ALL {
            for t in [0.0, 1.3, 2.9, 4.4, 6.1, 8.8] {
                let mut v = view(kind, 6.0);
                v.t = t;
                v.butterfly = true;
                v.sparkle = Some(t * 0.3);
                v.rain = Some(t);
                v.apricot_branch = true;
                let (pm, base) = paint(&v);
                let b = bounds(base, SCALE).inflate(1.0);
                let bb = bbox(&pm).expect("drawn");
                assert_eq!(b.intersection(&bb), Some(bb), "{kind:?} t={t}");
                for (x, y) in [(0.0, 0.0), (pm.width() as f32 - 1.0, 0.0), (0.0, pm.height() as f32 - 1.0), (pm.width() as f32 - 1.0, pm.height() as f32 - 1.0)] {
                    assert_eq!(alpha(&pm, x, y), 0, "{kind:?} corner {x},{y}");
                }
            }
        }
    }

    /// A part that pops in makes a 0.02 growth step look as big as a 0.1 step; smooth growth keeps it near a fifth.
    #[test]
    fn growth_is_continuous_across_every_stage_boundary() {
        const STEP: f32 = 0.02;
        for kind in PlantKind::ALL {
            let frames: Vec<Pixmap> = (0..=300).map(|i| paint(&view(kind, i as f32 * STEP)).0).collect();
            for i in 2..frames.len() - 3 {
                let small = diff(&frames[i], &frames[i + 1]);
                let wide = diff(&frames[i - 2], &frames[i + 3]);
                assert!(small <= 0.6 * wide + 0.12, "{kind:?} jumps near g={:.2}: step {small:.3} vs window {wide:.3}", i as f32 * STEP);
            }
            let far = diff(&frames[100], &frames[250]);
            assert!(far > 5.0, "{kind:?}: growth must visibly change the plant ({far:.3})");
        }
    }

    #[test]
    fn plants_get_taller_as_they_grow() {
        for kind in PlantKind::ALL {
            let mut last = f32::MAX;
            for g in [0.0, 1.0, 2.0, 3.0, 4.0] {
                let (pm, _) = paint(&view(kind, g));
                let top = bbox(&pm).expect("drawn").top;
                assert!(top <= last + 0.5, "{kind:?} shrank at {g}: {top} after {last}");
                last = top;
            }
            let (seed, _) = paint(&view(kind, 0.0));
            let (grown, _) = paint(&view(kind, 6.0));
            assert!(bbox(&grown).expect("drawn").top < bbox(&seed).expect("drawn").top - 30.0, "{kind:?} visibly grows");
        }
    }

    #[test]
    fn drooping_lowers_and_dulls_the_plant() {
        for kind in [PlantKind::Watermelon, PlantKind::Orange, PlantKind::Sunflower, PlantKind::Strawberry] {
            let fresh = view(kind, 3.5);
            let mut sad = fresh;
            sad.freshness = DROOP_FRESHNESS;
            let (a, _) = paint(&fresh);
            let (b, _) = paint(&sad);
            assert!(diff(&a, &b) > 0.5, "{kind:?} droop visible");
            assert!(bbox(&b).expect("drawn").top > bbox(&a).expect("drawn").top, "{kind:?} drooping plant sags lower");
        }
        let mut cactus = view(PlantKind::Cactus, 3.5);
        let a = paint(&cactus).0;
        cactus.freshness = DROOP_FRESHNESS;
        assert!(diff(&a, &paint(&cactus).0) > 0.1, "even the cactus shows thirst");
    }

    #[test]
    fn fruit_rect_exists_only_once_fruit_sets_and_covers_drawn_fruit() {
        for kind in PlantKind::ALL {
            let base = PointF::new(100.0, 200.0);
            assert!(fruit_rect(&view(kind, 4.8), base, 1.0).is_none(), "{kind:?} no fruit before stage 5");
            let ripe = view(kind, 6.0);
            let r = fruit_rect(&ripe, base, 1.0).expect("ripe fruit");
            let r2 = fruit_rect(&ripe, base.offset(10.0, -5.0), 2.0).expect("ripe fruit");
            assert!((r2.width() - 2.0 * r.width()).abs() < 1e-3 && (r2.center().x - base.x - 10.0 - 2.0 * (r.center().x - base.x)).abs() < 1e-3);
            assert!(r.width() > 8.0 && r.height() > 8.0, "{kind:?} pickable size");
            let (pm, b) = paint(&ripe);
            let r = fruit_rect(&ripe, b, SCALE).expect("ripe fruit");
            assert!(alpha(&pm, r.center().x, r.center().y) > 200, "{kind:?} fruit drawn at its rect");
            assert!(bounds(b, SCALE).intersection(&r) == Some(r), "{kind:?} inside the layer");
        }
    }

    #[test]
    fn watering_spot_is_beside_the_pot_on_the_ground() {
        let base = PointF::new(500.0, 300.0);
        for scale in [1.0, 1.5] {
            let l = watering_spot(base, scale);
            let r = watering_spot_on(base, scale, false);
            assert_eq!(l.y, base.y);
            assert!(base.x - l.x > (BOX_W * 0.5) * scale, "Giọt clears the pot");
            assert!((r.x - base.x - (base.x - l.x)).abs() < 1e-3, "mirror spot");
        }
        assert!((watering_spot(base, 2.0).x - base.x - 2.0 * (watering_spot(base, 1.0).x - base.x)).abs() < 1e-3);
    }

    #[test]
    fn extras_draw_only_when_asked() {
        let plain = view(PlantKind::Orange, 3.0);
        let (a, _) = paint(&plain);
        let changes: [fn(&mut PotView); 4] = [
            |v: &mut PotView| v.apricot_branch = true,
            |v: &mut PotView| {
                v.butterfly = true;
                v.t = 1.0;
            },
            |v: &mut PotView| v.sparkle = Some(0.5),
            |v: &mut PotView| v.rain = Some(1.0),
        ];
        for change in changes {
            let mut v = plain;
            change(&mut v);
            let mut same_t = plain;
            same_t.t = v.t;
            assert!(diff(&paint(&same_t).0, &paint(&v).0) > 0.05);
        }
        let mut late = plain;
        late.sparkle = Some(SPARKLE_LIFE_S + SPARKLE_STAGGER_S * SPARKLE_STARS as f32 + 0.1);
        assert_eq!(paint(&late).0.data(), a.data(), "sparkle burst is over");
    }

    #[test]
    fn rain_lands_on_the_soil_only_after_falling() {
        let mut v = view(PlantKind::Cactus, 1.0);
        v.rain = Some(0.0);
        assert_eq!(paint(&v).0.data(), paint(&view(PlantKind::Cactus, 1.0)).0.data(), "fades in from nothing");
        v.rain = Some(2.0);
        let (pm, base) = paint(&v);
        let above = (0..pm.width()).flat_map(|x| (0..60).map(move |dy| (x, dy))).filter(|&(x, dy)| alpha(&pm, x as f32, base.y - BOX_H + dy as f32) > 0).count();
        assert!(above > 0, "drops in the air above the plant");
    }

    /// (strongest alpha, mean x relative to the pot's base) of the pixels the butterfly changes at `t`; `None` if it draws nothing.
    fn butterfly_at(t: f32) -> Option<(u8, f32)> {
        let mut v = view(PlantKind::Strawberry, 2.0);
        v.t = t;
        let (plain, base) = paint(&v);
        v.butterfly = true;
        let (with, _) = paint(&v);
        let w = with.width() as usize;
        let changed: Vec<(usize, u8)> = with.pixels().iter().zip(plain.pixels()).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, _))| (i % w, a.alpha())).collect();
        let strongest = changed.iter().map(|&(_, a)| a).max()?;
        Some((strongest, changed.iter().map(|&(x, _)| x as f32).sum::<f32>() / changed.len() as f32 - base.x))
    }

    #[test]
    fn butterfly_enters_at_the_edge_and_fades_in_from_the_first_frame() {
        assert_eq!(butterfly_at(0.0), None, "nothing on the pot's first frame");
        let (faint, x) = butterfly_at(0.04 * BUTTERFLY_FLIGHT_S).expect("entering");
        let (half, _) = butterfly_at(0.08 * BUTTERFLY_FLIGHT_S).expect("entering");
        let (full, _) = butterfly_at(0.5 * BUTTERFLY_FLIGHT_S).expect("crossing");
        assert!(faint < half && half < full && faint < 128 && full > 240, "fades in: {faint} {half} {full}");
        assert!(x < -BOX_W * 0.4, "enters at the left edge of the box, not mid-pot: {x}");
    }

    #[test]
    fn butterfly_crosses_and_leaves() {
        let xs: Vec<f32> = [0.25, 0.5, 0.75].iter().map(|&u| butterfly_at(u * BUTTERFLY_FLIGHT_S).expect("crossing").1).collect();
        assert!(xs[0] < xs[1] && xs[1] < xs[2], "flies one way: {xs:?}");
        let (gone, _) = butterfly_at(0.99 * BUTTERFLY_FLIGHT_S).unwrap_or((0, 0.0));
        assert!(gone < 16, "faded out at the far edge: {gone}");
        assert_eq!(butterfly_at(BUTTERFLY_FLIGHT_S + 0.5), None, "rests between crossings");
        let back: Vec<f32> = [0.3, 0.7].iter().map(|&u| butterfly_at(BUTTERFLY_CYCLE_S + u * BUTTERFLY_FLIGHT_S).expect("second crossing").1).collect();
        assert!(back[0] > back[1], "the next crossing flies back: {back:?}");
    }

    #[test]
    fn bad_numbers_never_panic() {
        let mut v = view(PlantKind::Sunflower, f32::NAN);
        v.freshness = f32::INFINITY;
        v.t = f32::NAN;
        v.sparkle = Some(f32::NAN);
        v.rain = Some(f32::NEG_INFINITY);
        let (mut pm, base) = canvas();
        draw(&mut pm.as_mut(), &v, base, SCALE);
        draw(&mut pm.as_mut(), &v, base, 0.0);
        assert!(fruit_rect(&v, base, 1.0).is_none());
        v.growth = 99.0;
        assert!(fruit_rect(&v, base, 1.0).is_some(), "clamped to ripe");
    }

    /// Review sheet: every plant across growth, drooping, extras, and held fruit.
    #[test]
    #[ignore]
    fn sheet_garden() {
        let stages = [0.0, 0.5, 1.0, 1.6, 2.2, 3.0, 3.6, 4.2, 4.8, 5.3, 5.7, 6.0];
        let (cw, ch) = (BOX_W + 16.0, BOX_H + 16.0);
        for kind in PlantKind::ALL {
            let mut sheet = Pixmap::new((cw * stages.len() as f32) as u32, (ch * 2.0) as u32).expect("sheet");
            sheet.fill(Color::from_rgba8(236, 240, 244, 255));
            for (i, &g) in stages.iter().enumerate() {
                for (row, fresh) in [1.0, DROOP_FRESHNESS].into_iter().enumerate() {
                    let mut v = view(kind, g);
                    v.freshness = fresh;
                    let base = PointF::new(cw * (i as f32 + 0.5), ch * (row as f32 + 1.0) - 8.0);
                    draw(&mut sheet.as_mut(), &v, base, 1.0);
                }
            }
            render::save_png_sheet(&sheet, &format!("garden_{}", kind.as_str())).expect("sheet written");
        }
        let b = bounds(PointF::new(0.0, 0.0), 2.0);
        let mut extras = Pixmap::new((b.width() * 4.0) as u32, b.height() as u32 + 4).expect("sheet");
        extras.fill(Color::from_rgba8(236, 240, 244, 255));
        let looks = [
            PotView { butterfly: true, t: 2.0, ..view(PlantKind::Sunflower, 6.0) },
            PotView { sparkle: Some(0.45), ..view(PlantKind::Orange, 4.9) },
            PotView { rain: Some(1.2), ..view(PlantKind::Strawberry, 6.0) },
            PotView { apricot_branch: true, ..view(PlantKind::Watermelon, 6.0) },
        ];
        for (i, v) in looks.iter().enumerate() {
            draw(&mut extras.as_mut(), v, PointF::new(-b.left + b.width() * i as f32, -b.top), 2.0);
        }
        render::save_png_sheet(&extras, "garden_extras_x2").expect("sheet written");
        let mut fruit = Pixmap::new(5 * 60, 60).expect("sheet");
        fruit.fill(Color::from_rgba8(236, 240, 244, 255));
        for (i, kind) in PlantKind::ALL.into_iter().enumerate() {
            let ts = Transform::from_translate(30.0 + 60.0 * i as f32, 30.0).pre_scale(2.5, 2.5);
            draw_fruit(&mut fruit.as_mut(), ts, kind, &Fruit { c: (0.0, 0.0), rx: 8.0, ry: 8.0 }, 1.0);
        }
        render::save_png_sheet(&fruit, "garden_fruit_x2").expect("sheet written");
        let mut cactus = Pixmap::new((cw * 2.0) as u32 * 2, (ch * 2.0) as u32).expect("sheet");
        cactus.fill(Color::from_rgba8(236, 240, 244, 255));
        for (i, kind) in [PlantKind::Cactus, PlantKind::Sunflower].into_iter().enumerate() {
            draw(&mut cactus.as_mut(), &view(kind, 5.0), PointF::new(cw * (2.0 * i as f32 + 1.0), ch * 2.0 - 8.0), 2.0);
        }
        render::save_png_sheet(&cactus, "garden_bloom_x2").expect("sheet written");
    }
}
