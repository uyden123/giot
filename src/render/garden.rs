//! Garden pot drawn in code: parametric plant per kind and continuous growth (no stage jumps), leaves swaying,
//! drooping by freshness, the odd butterfly, sparkles after watering, Mây Mẹ's rain, Tết apricot branch.
//! Each plant is unique: `PlantLook::seed` varies leaf count, lean, shade and fruit positions (seed 0 = the original drawing), `rare` adds golden fruit or rainbow flowers.
//! Every plant part is a continuous function of `growth`: parts fade or grow in from zero size, never pop.

use crate::anim::{clamp01, lerp};
use crate::cast::{draw_faded, rounded_poly, segment, smooth};
use crate::garden::{PlantKind, RareVariant};
use crate::garden_play::FRIEND_STAY_S;
use crate::geom::{PointF, RectF};
use crate::render;
use crate::tuning::{DROOP_FRESHNESS, GARDEN_WATER_SHOW_MS};
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, PixmapMut, Point, RadialGradient, SpreadMode, Transform};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
    /// What makes this plant unlike others of its kind (leaf count, lean, shade, fruit positions from `seed`; golden fruit or rainbow flowers from `rare`).
    /// The default (seed 0, no rare) draws the original 0.1.0 plant.
    pub look: crate::garden::PlantLook,
    /// Interaction effects on top of the plant: rustle, lean, sunflower facing, pests, friends, weeds.
    pub fx: crate::garden_play::GardenFx,
    /// The pot style (`pots::PotId`).
    pub pot: crate::pots::PotId,
    /// `GardenState::giant_position`: 0 = ordinary plant, up to `GIANT_STAGES_MAX`. The art adds detail (more branches, bigger fruit, flowers) and grows past the pot; `bounds` includes it.
    pub giant: f32,
}

const BOX_W: f32 = crate::garden::PLANT_BOX_W;
const BOX_H: f32 = crate::garden::PLANT_BOX_H;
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

/// `bounds` for a giant plant: the box grows upward by the giant's extra height (`garden::giant_height_logical` against `work_height_px`), sideways by its spread. With `giant == 0.0` it equals `bounds`; the layer rect and every hit test use this one.
pub fn bounds_giant(base: PointF, scale: f32, giant: f32, work_height_px: f32) -> RectF {
    let h = crate::garden::giant_height_logical(giant, work_height_px, scale);
    let w = crate::garden::giant_half_width_logical(h);
    let m = BUTTERFLY_MARGIN;
    RectF::new(base.x - (w + m) * scale, base.y - (h + m) * scale, base.x + (w + m) * scale, base.y + 2.0 * scale)
}

/// `base` = bottom-center of the pot in pixmap px. A giant fills the pixmap's height above `base` (the layer is `bounds_giant`), up to its nominal height.
pub fn draw(pm: &mut PixmapMut<'_>, view: &PotView, base: PointF, scale: f32) {
    let Some(ts) = local(base, scale) else { return };
    let gr = Grow::new(view);
    draw_pot_style(pm, ts, view.pot, gr.t);
    let giant = is_giant(view).then(|| Giant::new(view.plant, view.giant, giant_height_for(view, base.y, scale)));
    let body = giant.as_ref().map_or(ts, |gi| ts.pre_translate(SOIL.0, SOIL.1).pre_scale(gi.k, gi.k).pre_translate(-SOIL.0, -SOIL.1));
    if let Some(gi) = &giant {
        giant_back(pm, ts, &gr, gi);
    } else {
        draw_seed(pm, ts, &gr);
    }
    if view.apricot_branch {
        draw_apricot(pm, ts, gr.t);
    }
    draw_plant(pm, body, &gr);
    if let Some(gi) = &giant {
        let fruit = main_fruit(view.plant, &gr).unwrap_or(Fruit { c: SOIL, rx: 7.0, ry: 7.0 });
        giant_front(pm, ts, &gr, gi, &fruit);
    }
    draw_fx(pm, ts, &gr, &view.fx);
    if view.butterfly {
        draw_butterfly(pm, ts, gr.t);
    }
    if let Some(s) = view.sparkle.filter(|s| s.is_finite()) {
        draw_sparkles(pm, body, view.plant, &gr, s);
    }
    if let Some(r) = view.rain.filter(|r| r.is_finite()) {
        let (top, half) = giant.as_ref().map_or((-BOX_H, 40.0), |gi| (-gi.h, gi.w * 0.8));
        draw_rain(pm, ts, r, top, half);
    }
}

fn is_giant(view: &PotView) -> bool {
    view.giant.is_finite() && view.giant > 0.0
}

fn draw_plant(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    match gr.kind {
        PlantKind::Watermelon => draw_watermelon(pm, ts, gr),
        PlantKind::Orange => draw_orange(pm, ts, gr),
        PlantKind::Strawberry => draw_strawberry(pm, ts, gr),
        PlantKind::Sunflower => draw_sunflower(pm, ts, gr),
        PlantKind::Cactus => draw_cactus(pm, ts, gr),
        PlantKind::Tomato => draw_tomato(pm, ts, gr),
        PlantKind::Chili => draw_chili(pm, ts, gr),
        PlantKind::Rose => draw_rose(pm, ts, gr),
        PlantKind::Apple => draw_apple(pm, ts, gr),
        PlantKind::Bamboo => draw_bamboo(pm, ts, gr),
        PlantKind::PeachBlossom => draw_peach(pm, ts, gr),
        PlantKind::Lotus => draw_lotus(pm, ts, gr),
        PlantKind::Mango => draw_mango(pm, ts, gr),
        PlantKind::Pineapple => draw_pineapple(pm, ts, gr),
        PlantKind::GrapeVine => draw_grape(pm, ts, gr),
        PlantKind::CoconutPalm => draw_palm(pm, ts, gr),
        PlantKind::BonsaiPine => draw_bonsai(pm, ts, gr),
        PlantKind::MoneyTree => draw_money_tree(pm, ts, gr),
        PlantKind::Mushroom => draw_mushrooms(pm, ts, gr),
        PlantKind::FourLeafClover => draw_clover(pm, ts, gr),
        PlantKind::CrystalPlant => draw_crystal(pm, ts, gr),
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
    fruit_rect_giant(view, base, scale, NO_CAP_PX * scale)
}

/// `fruit_rect` for a giant whose height is capped by `work_height_px`; the main fruit rides on the scaled body.
pub fn fruit_rect_giant(view: &PotView, base: PointF, scale: f32, work_height_px: f32) -> Option<RectF> {
    let mut f = main_fruit(view.plant, &Grow::new(view))?;
    if is_giant(view) {
        let k = Giant::new(view.plant, view.giant, crate::garden::giant_height_logical(view.giant, work_height_px, scale)).k;
        f = Fruit { c: (SOIL.0 + (f.c.0 - SOIL.0) * k, SOIL.1 + (f.c.1 - SOIL.1) * k), rx: f.rx * k, ry: f.ry * k };
    }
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
    /// Sideways tip offset from the breeze, the plant's own lean and the cursor's push, logical px.
    sway: f32,
    t: f32,
    kind: PlantKind,
    seed: u32,
    rare: RareVariant,
    /// This plant's own leaf shade -1..1 (0 for seed 0).
    shade: f32,
    /// Sunflower head turn toward the cursor, -1..1.
    face: f32,
    /// Sideways wobble of hanging fruit and flowers, logical px.
    wob: f32,
    rustle: f32,
}

impl Grow {
    fn new(v: &PotView) -> Grow {
        let g = if is_giant(v) {
            6.0
        } else if v.growth.is_finite() {
            v.growth.clamp(0.0, 6.0)
        } else {
            0.0
        };
        let fresh = if v.freshness.is_finite() { v.freshness } else { 1.0 };
        let droop = clamp01((1.0 - fresh) / (1.0 - DROOP_FRESHNESS));
        let t = if v.t.is_finite() { v.t } else { 0.0 };
        let unit = |x: f32| if x.is_finite() { x.clamp(-1.0, 1.0) } else { 0.0 };
        let (rustle, wobble, lean, face) = (unit(v.fx.rustle).max(0.0), unit(v.fx.wobble).max(0.0), unit(v.fx.lean), unit(v.fx.face));
        let seed = v.look.seed;
        let own = |k: usize| if seed == 0 { 0.0 } else { hash01(k, seed) * 2.0 - 1.0 };
        let breeze = ((t * 1.5).sin() * 1.2 + (t * 2.6 + 1.0).sin() * 0.5) * (1.0 - 0.5 * droop);
        let sway = breeze + own(1) * 2.5 - lean * 3.0 + (t * 19.0).sin() * 3.0 * rustle;
        Grow { g, droop, sway, t, kind: v.plant, seed, rare: v.look.rare, shade: own(2), face, wob: (t * 24.0).sin() * 2.2 * wobble, rustle }
    }

    /// A per-plant offset in `-amp..=amp`; always 0 for seed 0 so the original drawing stays exact.
    fn jit(&self, i: usize, amp: f32) -> f32 {
        if self.seed == 0 {
            0.0
        } else {
            (hash01(i + 100, self.seed) * 2.0 - 1.0) * amp
        }
    }

    /// Whether the `i`-th optional leaf is drawn; a plant with another seed has a few leaves fewer.
    fn keeps(&self, i: usize) -> bool {
        self.seed == 0 || hash01(i + 200, self.seed) > 0.22
    }

    /// Rainbow plants cycle part of the color through the hues.
    fn sheen(&self, rgb: [u8; 3], k: f32, hue_offset: f32) -> [u8; 3] {
        if self.rare == RareVariant::Rainbow {
            mix(rgb, rainbow(self.t * 0.25 + hue_offset), k)
        } else {
            rgb
        }
    }

    /// The transform for hanging fruit and flowers: a rustle makes them swing.
    fn swing(&self, ts: Transform) -> Transform {
        ts.pre_translate(self.wob, 0.0)
    }

    fn bloom(&self, bud: (f32, f32), open: (f32, f32), wilt: (f32, f32)) -> Bloom {
        Bloom { bud: self.ease(bud.0, bud.1), open: self.ease(open.0, open.1), wilt: self.ease(wilt.0, wilt.1), rainbow: self.rare == RareVariant::Rainbow }
    }

    fn ramp(&self, a: f32, b: f32) -> f32 {
        clamp01((self.g - a) / (b - a))
    }

    fn ease(&self, a: f32, b: f32) -> f32 {
        smooth(self.ramp(a, b))
    }

    /// Per-part flutter, radians.
    fn jitter(&self, k: f32) -> f32 {
        (self.t * 2.2 + k * 1.3).sin() * 0.06 * (1.0 - 0.6 * self.droop) + (self.t * 21.0 + k).sin() * 0.22 * self.rustle
    }

    fn leaf(&self, rgb: [u8; 3]) -> Brush {
        let shaded = if self.seed == 0 { rgb } else { shade_rgb(rgb, self.shade) };
        Brush { fill: col(mix(self.sheen(shaded, 0.3, 0.0), WILT, 0.45 * self.droop), 1.0), ink: col(OUT, 1.0) }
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
    /// Petals take every hue (`RareVariant::Rainbow`).
    rainbow: bool,
}

fn col(rgb: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(rgb[0], rgb[1], rgb[2], (clamp01(a) * 255.0).round() as u8)
}

/// `rgb` greener (`shade` > 0) or bluer and darker (`shade` < 0).
fn shade_rgb(rgb: [u8; 3], shade: f32) -> [u8; 3] {
    let at = |v: u8, d: f32| (f32::from(v) + d * shade).clamp(0.0, 255.0).round() as u8;
    [at(rgb[0], -10.0), at(rgb[1], 20.0), at(rgb[2], -14.0)]
}

/// A soft rainbow color for `h` (any number; 1.0 = one full turn).
fn rainbow(h: f32) -> [u8; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    [r, g, b].map(|v| (255.0 * (0.45 + 0.55 * v)).round() as u8)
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

/// Light falls from the upper left (0.3.0 art): a surface whose normal points this way is lit.
const LIGHT: (f32, f32) = (-0.6, -0.8);

/// `c` lighter toward a warm white (`k` > 0) or darker (`k` < 0), alpha kept.
fn tone(c: Color, k: f32) -> Color {
    let f = |v: f32| if k >= 0.0 { v + (1.0 - v) * k } else { v * (1.0 + k) };
    Color::from_rgba(f(c.red()).clamp(0.0, 1.0), f(c.green()).clamp(0.0, 1.0), f(c.blue() * if k > 0.0 { 0.96 } else { 1.0 }).clamp(0.0, 1.0), c.alpha()).unwrap_or(c)
}

/// Outlined stroke drawn as a lit cylinder: ink underneath, a shaded body, a highlight down its sunny side.
fn stalk(pm: &mut PixmapMut<'_>, ts: Transform, path: Option<Path>, width: f32, brush: Brush) {
    if let Some(path) = path {
        render::stroke(pm, &path, brush.ink, width + 1.5, ts);
        if width < 1.6 {
            render::stroke(pm, &path, brush.fill, width, ts);
            return;
        }
        render::stroke(pm, &path, tone(brush.fill, -0.14), width, ts);
        render::stroke(pm, &path, brush.fill, width * 0.62, ts.pre_translate(-width * 0.12, 0.0));
        render::stroke(pm, &path, tone(brush.fill, 0.22), width * 0.22, ts.pre_translate(-width * 0.24, 0.0));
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
    let Some(path) = pb.finish() else { return };
    // A thin outline under the leaf, then the leaf folded along its midrib: the half facing the light is brighter.
    render::stroke(pm, &path, brush.ink, 1.5, ts);
    render::fill(pm, &path, tone(brush.fill, -0.16), ts);
    let lit = if n.0 * LIGHT.0 + n.1 * LIGHT.1 >= 0.0 { 1.0 } else { -1.0 };
    let mut half = PathBuilder::new();
    half.move_to(at.0, at.1);
    half.quad_to(mid.0 + n.0 * wid * lit, mid.1 + n.1 * wid * lit, tip.0, tip.1);
    half.close();
    if let Some(half) = half.finish() {
        render::fill(pm, &half, tone(brush.fill, 0.12), ts);
    }
    if len >= 3.0 {
        let vein_end = (at.0 + dir.0 * len * 0.86, at.1 + dir.1 * len * 0.86);
        if let Some(vein) = segment(at, vein_end) {
            let mut v = tone(brush.fill, 0.5);
            v.apply_opacity(0.6);
            render::stroke(pm, &vein, v, (wid * 0.06).clamp(0.35, 0.7), ts);
        }
    }
}

/// How a canopy's leaves look: base color, leaf length and width as fractions of the canopy's smaller half axis, and a salt for the stamp positions.
#[derive(Clone, Copy, Debug)]
struct Foliage {
    rgb: [u8; 3],
    len: f32,
    wid: f32,
    salt: usize,
}

/// A 0.3.0 canopy: twigs reaching into it, a shadowed mass with a thin outline, then leaves stamped over every blob (back leaves darker,
/// front ones lit from the upper left). `blobs` are (x, y, half x, half y) in units of `half`; `twigs` grow from that point.
#[allow(clippy::too_many_arguments)]
fn canopy(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, c: (f32, f32), half: (f32, f32), blobs: &[(f32, f32, f32, f32)], look: Foliage, twigs: Option<((f32, f32), Brush, f32)>) {
    if half.0 < 0.3 || half.1 < 0.3 {
        return;
    }
    let base = gr.leaf(look.rgb);
    let at = |b: &(f32, f32, f32, f32)| ((c.0 + b.0 * half.0, c.1 + b.1 * half.1), (b.2 * half.0, b.3 * half.1));
    for b in blobs {
        let (bc, r) = at(b);
        ellipse_at(pm, ts, bc, (r.0 * 0.84 + 1.0, r.1 * 0.84 + 1.0), 0.0, None, base.ink);
    }
    for b in blobs {
        let (bc, r) = at(b);
        ellipse_at(pm, ts, bc, (r.0 * 0.84, r.1 * 0.84), 0.0, None, tone(base.fill, -0.32));
    }
    if let Some((from, bark, w)) = twigs.filter(|t| t.2 > 0.2) {
        for (i, b) in blobs.iter().enumerate().take(5) {
            let (bc, _) = at(b);
            let end = (from.0 + (bc.0 - from.0) * 0.8, from.1 + (bc.1 - from.1) * 0.8);
            let twig = Curve { a: from, c: (from.0 + (end.0 - from.0) * 0.3, end.1 + (from.1 - end.1) * 0.35), b: end };
            stalk(pm, ts, twig.path_to(1.0), w * (if i == 0 { 1.0 } else { 0.75 }), bark);
        }
    }
    let unit = half.0.min(half.1);
    let len = (unit * look.len).clamp(1.5, 11.0);
    let reach = half.0.max(half.1);
    for layer in 0..2 {
        for (bi, b) in blobs.iter().enumerate() {
            let (bc, r) = at(b);
            let n = ((r.0 * r.1) / (len * len) * if layer == 0 { 2.4 } else { 1.3 }).clamp(2.0, 40.0) as usize;
            for k in 0..n {
                let h = |j: usize| hash01(look.salt * 1000 + bi * 131 + k * 17 + j + layer * 7919, gr.seed ^ 0x5EED);
                let a = h(0) * TAU;
                let d = h(1).sqrt() * if layer == 0 { 1.0 } else { 0.82 };
                let p = (bc.0 + a.cos() * r.0 * d, bc.1 + a.sin() * r.1 * d - layer as f32 * 1.2);
                let out = (p.0 - c.0).atan2(-(p.1 - c.1));
                let angle = out + (h(2) - 0.5) * 1.3 + gr.jitter(k as f32 + bi as f32 * 3.0);
                let lit = ((p.0 - c.0) * LIGHT.0 + (p.1 - c.1) * LIGHT.1) / reach;
                let k_tone = lit * 0.32 + (h(3) - 0.5) * 0.14 + if layer == 0 { -0.14 } else { 0.08 };
                let size = len * (0.8 + 0.4 * h(4));
                leaf(pm, ts, p, angle, size, size * look.wid, Brush { fill: tone(base.fill, k_tone), ink: base.ink });
            }
        }
    }
}

/// Round shading over a fruit: a soft highlight up left, the far side falling into shadow.
fn fruit_shade(pm: &mut PixmapMut<'_>, ts: Transform, f: &Fruit) {
    let Some(path) = render::ellipse(f.c.0, f.c.1, f.rx * 0.97, f.ry * 0.97) else { return };
    let focus = Point::from_xy(f.c.0 - f.rx * 0.38, f.c.1 - f.ry * 0.42);
    let stops = vec![
        GradientStop::new(0.0, col(WHITE, 0.42)),
        GradientStop::new(0.28, col(WHITE, 0.0)),
        GradientStop::new(0.72, col([0, 0, 0], 0.0)),
        GradientStop::new(1.0, col([40, 10, 0], 0.34)),
    ];
    let radius = f.rx.max(f.ry) * 1.42;
    if let Some(shader) = RadialGradient::new(focus, focus, radius, stops, SpreadMode::Pad, Transform::identity()) {
        let paint = Paint { shader, anti_alias: true, ..Paint::default() };
        pm.fill_path(&path, &paint, FillRule::Winding, ts, None);
    }
}

/// Fruits whose body is round enough for `fruit_shade`.
fn round_fruit(kind: PlantKind) -> bool {
    matches!(kind, PlantKind::Orange | PlantKind::Apple | PlantKind::Tomato | PlantKind::Watermelon | PlantKind::Mango | PlantKind::PeachBlossom | PlantKind::CoconutPalm | PlantKind::Cactus | PlantKind::Lotus)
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
            let ink = if bloom.rainbow { Brush { fill: col(rainbow(i as f32 / petals as f32), alpha), ink: ink.ink } } else { ink };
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

// --- Pot styles: 30 pots drawn from one table of shapes, tones and patterns; the terracotta pot (id 0) keeps its own drawing.

const POT_TOP_Y: f32 = -40.0;

/// A pattern painted on the pot body; positions are fractions of the half width at each height so they follow the outline.
#[derive(Clone, Copy)]
enum Pat {
    Bands(&'static [(f32, f32, [u8; 3])]),
    Rainbow,
    Dots([u8; 3], f32),
    Plaid([u8; 3]),
    Stars([u8; 3]),
    Clouds([u8; 3]),
    Marble([u8; 3]),
    Planks([u8; 3]),
    Weave([u8; 3]),
    Canes([u8; 3]),
    Pebbles,
    Slate,
    Diamonds([u8; 3]),
    Drips([u8; 3]),
    Speckle([u8; 3]),
    Label([u8; 3], [u8; 3]),
    Ribs,
    Gloss,
    Facets,
    Galaxy,
    Glass,
    Sleeve([u8; 3]),
    Ears,
    Teapot,
    Boot,
}

#[derive(Clone, Copy)]
struct PotSpec {
    foot: f32,
    shoulder: f32,
    bulge: f32,
    /// Light, middle and dark tone of the body gradient.
    tones: [[u8; 3]; 3],
    ink: [u8; 3],
    rim: [u8; 3],
    rim_w: f32,
    alpha: f32,
    pats: &'static [Pat],
}

const fn spec(foot: f32, shoulder: f32, bulge: f32, tones: [[u8; 3]; 3], ink: [u8; 3], rim: [u8; 3], pats: &'static [Pat]) -> PotSpec {
    PotSpec { foot, shoulder, bulge, tones, ink, rim, rim_w: 35.0, alpha: 1.0, pats }
}

fn pot_spec(id: u8) -> PotSpec {
    const BLUE: [u8; 3] = [64, 112, 196];
    const GOLD: [u8; 3] = [250, 214, 96];
    const WHITE_SOFT: [u8; 3] = [255, 252, 244];
    match id {
        1 => spec(24.0, 30.0, 1.0, [[255, 255, 255], [240, 244, 248], [205, 214, 226]], [110, 130, 160], [250, 252, 255], &[Pat::Bands(&[(-39.0, -36.0, BLUE), (-5.0, -2.0, BLUE)]), Pat::Diamonds(BLUE)]),
        2 => spec(25.0, 31.0, 1.0, [[96, 164, 226], [58, 118, 196], [34, 84, 160]], [24, 56, 110], [86, 150, 214], &[Pat::Drips([226, 240, 252]), Pat::Gloss]),
        3 => spec(23.0, 30.0, 3.0, [[150, 226, 196], [96, 196, 160], [56, 150, 120]], [34, 100, 80], [136, 214, 184], &[Pat::Gloss, Pat::Bands(&[(-14.0, -12.0, [226, 250, 238])])]),
        4 => spec(26.0, 29.0, 2.0, [[240, 208, 140], [222, 180, 106], [190, 144, 78]], [120, 80, 40], [236, 200, 130], &[Pat::Planks([150, 104, 56]), Pat::Bands(&[(-35.0, -32.0, [170, 120, 66]), (-9.0, -6.0, [170, 120, 66])])]),
        5 => spec(26.0, 29.0, 2.0, [[150, 102, 70], [112, 74, 50], [78, 50, 34]], [44, 28, 20], [136, 92, 62], &[Pat::Planks([52, 32, 22]), Pat::Bands(&[(-35.0, -32.0, [140, 146, 156]), (-9.0, -6.0, [140, 146, 156])])]),
        6 => spec(26.0, 27.0, 0.0, [[196, 222, 120], [160, 196, 84], [116, 156, 54]], [70, 100, 40], [180, 210, 104], &[Pat::Canes([84, 120, 44])]),
        7 => spec(22.0, 31.0, 2.0, [[236, 196, 128], [212, 162, 92], [170, 120, 60]], [110, 72, 36], [226, 184, 116], &[Pat::Weave([128, 84, 40])]),
        8 => spec(25.0, 30.0, 0.0, [[208, 208, 206], [170, 172, 170], [130, 132, 132]], [84, 86, 88], [196, 198, 196], &[Pat::Speckle([96, 98, 100]), Pat::Bands(&[(-24.0, -23.0, [110, 112, 114])])]),
        9 => spec(24.0, 31.0, 2.0, [[196, 184, 168], [158, 146, 132], [120, 110, 98]], [80, 70, 60], [176, 166, 150], &[Pat::Pebbles]),
        10 => spec(26.0, 29.0, 0.0, [[120, 132, 148], [88, 98, 114], [60, 68, 82]], [34, 40, 52], [104, 116, 132], &[Pat::Slate]),
        11 => PotSpec { alpha: 0.4, ..spec(25.0, 29.0, 1.0, [[220, 244, 255], [180, 226, 246], [140, 196, 226]], [74, 130, 170], [214, 238, 250], &[Pat::Glass]) },
        12 => spec(27.0, 27.0, 0.0, [[226, 230, 236], [184, 190, 200], [140, 148, 160]], [70, 78, 92], [208, 214, 224], &[Pat::Label([250, 236, 196], [200, 60, 50]), Pat::Ribs]),
        13 => spec(21.0, 31.0, 0.0, [[255, 168, 92], [240, 122, 52], [196, 86, 34]], [120, 50, 24], [255, 160, 84], &[Pat::Ribs, Pat::Bands(&[(-30.0, -26.0, [255, 244, 224])]), Pat::Ears]),
        14 => PotSpec { rim_w: 33.0, ..spec(27.0, 31.0, 4.0, [[255, 248, 226], [240, 226, 190], [206, 188, 150]], [84, 72, 100], [248, 238, 208], &[Pat::Teapot]) },
        15 => PotSpec { rim_w: 33.0, ..spec(28.0, 28.0, 0.0, [[255, 224, 92], [246, 196, 40], [200, 150, 20]], [112, 74, 8], [255, 214, 72], &[Pat::Boot]) },
        16 => spec(19.0, 31.0, 0.0, WHITE_TONES, [124, 100, 80], [250, 246, 236], &[Pat::Sleeve([176, 124, 84])]),
        17 => spec(28.0, 28.0, 0.0, [[244, 120, 130], [220, 70, 92], [168, 40, 64]], [100, 24, 40], [250, 200, 120], &[Pat::Bands(&[(-38.0, -34.0, GOLD), (-6.0, -2.0, GOLD)]), Pat::Diamonds(WHITE_SOFT)]),
        18 => spec(22.0, 31.0, 3.0, [[236, 244, 255], [204, 222, 246], [166, 190, 226]], [104, 128, 168], [240, 246, 255], &[Pat::Clouds([255, 255, 255])]),
        19 => spec(24.0, 31.0, 1.0, [[72, 86, 150], [44, 56, 112], [26, 34, 78]], [14, 18, 48], [58, 70, 132], &[Pat::Stars(GOLD)]),
        20 => spec(24.0, 31.0, 1.0, [[150, 214, 255], [106, 186, 250], [70, 150, 228]], [40, 98, 168], [130, 204, 252], &[Pat::Bands(&[(-9.0, 0.0, [255, 196, 150])]), Pat::Clouds([255, 255, 255])]),
        21 => spec(24.0, 31.0, 2.0, [[96, 188, 176], [56, 150, 142], [34, 110, 104]], [18, 70, 66], [90, 180, 170], &[Pat::Bands(&[(-37.0, -35.0, GOLD), (-5.0, -3.0, GOLD)]), Pat::Diamonds(GOLD)]),
        22 => spec(25.0, 30.0, 0.0, [[250, 244, 228], [236, 226, 200], [204, 190, 158]], [90, 80, 60], [244, 236, 212], &[Pat::Plaid([70, 110, 190])]),
        23 => spec(24.0, 31.0, 1.0, [[255, 214, 226], [250, 176, 198], [226, 128, 160]], [140, 60, 86], [255, 200, 216], &[Pat::Dots(WHITE_SOFT, 2.8)]),
        24 => spec(23.0, 30.0, 2.0, [[246, 246, 248], [224, 226, 232], [188, 192, 204]], [90, 96, 112], [236, 238, 244], &[Pat::Marble([96, 104, 128]), Pat::Gloss]),
        25 => spec(23.0, 31.0, 2.0, [[255, 238, 150], [240, 196, 64], [184, 130, 24]], [112, 76, 12], [255, 226, 110], &[Pat::Gloss, Pat::Bands(&[(-20.0, -18.0, [150, 100, 16])]), Pat::Diamonds([255, 248, 200])]),
        26 => spec(23.0, 31.0, 2.0, [[250, 252, 255], [196, 204, 216], [128, 138, 156]], [66, 74, 92], [232, 238, 246], &[Pat::Gloss, Pat::Bands(&[(-20.0, -18.0, [100, 110, 130])]), Pat::Diamonds([255, 255, 255])]),
        27 => spec(24.0, 31.0, 1.0, [[255, 255, 255], [240, 240, 240], [200, 200, 200]], [80, 70, 90], [250, 244, 250], &[Pat::Rainbow]),
        28 => spec(20.0, 30.0, 0.0, [[230, 244, 255], [170, 206, 255], [120, 150, 236]], [64, 80, 170], [214, 232, 255], &[Pat::Facets]),
        29 => spec(24.0, 31.0, 1.0, [[96, 64, 170], [56, 34, 124], [26, 16, 70]], [14, 8, 40], [90, 60, 160], &[Pat::Galaxy]),
        _ => spec(25.0, 31.0, 0.0, [[234, 146, 100], [214, 118, 74], [186, 94, 58]], POT_INK, POT_RIM, &[]),
    }
}

const WHITE_TONES: [[u8; 3]; 3] = [[255, 250, 240], [240, 232, 216], [206, 196, 176]];

impl PotSpec {
    /// Half width of the body at height `y` (0 = foot, `POT_TOP_Y` = shoulder).
    fn half(&self, y: f32) -> f32 {
        let u = clamp01(-y / -POT_TOP_Y);
        self.foot + (self.shoulder - self.foot) * u + self.bulge * (PI * u).sin()
    }

    fn at(&self, f: f32, y: f32) -> (f32, f32) {
        (f * self.half(y), y)
    }

    fn outline(&self) -> Vec<(f32, f32)> {
        let levels = if self.bulge == 0.0 { 1 } else { 5 };
        let right: Vec<(f32, f32)> = (0..=levels).map(|k| {
            let y = POT_TOP_Y * k as f32 / levels as f32;
            (self.half(y), y)
        }).collect();
        let mut pts = vec![(-right[0].0, 0.0)];
        pts.extend(right.iter().copied());
        pts.extend(right.iter().skip(1).rev().map(|&(x, y)| (-x, y)));
        pts
    }

    /// The strip between fractions `f0` and `f1` of the half width, from `y0` up to `y1`.
    fn strip(&self, f0: f32, f1: f32, y0: f32, y1: f32) -> Vec<(f32, f32)> {
        let ys = [y0, (y0 + y1) * 0.5, y1];
        ys.iter().map(|&y| self.at(f1, y)).chain(ys.iter().rev().map(|&y| self.at(f0, y))).collect()
    }
}

/// The pot standing in the garden: its body, pattern, rim and soil. `t` animates the shimmering styles.
fn draw_pot_style(pm: &mut PixmapMut<'_>, ts: Transform, pot: crate::pots::PotId, t: f32) {
    if pot.0 == 0 || !pot.is_valid() {
        draw_pot(pm, ts);
        return;
    }
    let sp = pot_spec(pot.0);
    let (shadow_x, shadow_rx) = if pot.0 == 15 { (-12.0, 44.0) } else { (0.0, sp.shoulder.max(sp.foot) + 11.0) };
    if let Some(shadow) = render::ellipse(shadow_x, -2.2, shadow_rx, 3.2) {
        render::fill(pm, &shadow, Color::from_rgba8(40, 30, 30, 36), ts);
    }
    let ink = col(sp.ink, 1.0);
    if sp.pats.iter().any(|p| matches!(p, Pat::Teapot)) {
        return draw_teapot(pm, ts, &sp);
    }
    if sp.pats.iter().any(|p| matches!(p, Pat::Boot)) {
        return draw_boot(pm, ts, &sp);
    }
    if sp.pats.iter().any(|p| matches!(p, Pat::Ears)) {
        for side in [-1.0f32, 1.0] {
            if let Some(ear) = render::ellipse(side * (sp.shoulder + 5.0), -33.0, 4.4, 5.6) {
                render::stroke(pm, &ear, ink, 3.6, ts);
                render::stroke(pm, &ear, col(sp.tones[1], 1.0), 1.6, ts);
            }
        }
    }
    let Some(body) = rounded_poly(&sp.outline(), 5.0) else { return };
    let stops = vec![GradientStop::new(0.0, col(sp.tones[0], sp.alpha)), GradientStop::new(0.55, col(sp.tones[1], sp.alpha)), GradientStop::new(1.0, col(sp.tones[2], sp.alpha))];
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    let reach = sp.shoulder + sp.bulge;
    match LinearGradient::new(Point::from_xy(-reach, 0.0), Point::from_xy(reach, 0.0), stops, SpreadMode::Pad, Transform::identity()) {
        Some(shader) => paint.shader = shader,
        None => paint.set_color(col(sp.tones[1], sp.alpha)),
    }
    pm.fill_path(&body, &paint, tiny_skia::FillRule::Winding, ts, None);
    for pat in sp.pats {
        paint_pattern(pm, ts, &sp, *pat, t);
    }
    if sp.alpha >= 1.0 {
        if let Some(stripe) = rounded_poly(&sp.strip(-0.9, -0.7, -5.0, -35.0), 2.0) {
            render::fill(pm, &stripe, col(WHITE, 0.2), ts);
        }
    }
    render::stroke(pm, &body, ink, 2.2, ts);
    draw_rim_and_soil(pm, ts, &sp);
}

fn draw_rim_and_soil(pm: &mut PixmapMut<'_>, ts: Transform, sp: &PotSpec) {
    let ink = col(sp.ink, 1.0);
    let rim = RectF::new(-sp.rim_w, -50.0, sp.rim_w, -38.0);
    if let (Some(rim_ink), Some(top_ink)) = (render::rounded_rect(&rim.inflate(1.2), 6.0), render::ellipse(SOIL.0, SOIL.1, sp.rim_w + 2.2, 7.2)) {
        render::fill(pm, &rim_ink, ink, ts);
        render::fill(pm, &top_ink, ink, ts);
    }
    if let (Some(path), Some(top)) = (render::rounded_rect(&rim, 5.0), render::ellipse(SOIL.0, SOIL.1, sp.rim_w + 1.0, 6.0)) {
        render::fill(pm, &path, col(sp.rim, 1.0), ts);
        render::fill(pm, &top, col(sp.rim, 1.0), ts);
    }
    if let Some(line) = segment((-sp.rim_w + 6.0, -41.5), (sp.rim_w - 15.0, -41.5)) {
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

fn line(pm: &mut PixmapMut<'_>, ts: Transform, a: (f32, f32), b: (f32, f32), rgb: [u8; 3], alpha: f32, width: f32) {
    if let Some(path) = segment(a, b) {
        render::stroke(pm, &path, col(rgb, alpha), width, ts);
    }
}

fn dot(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), r: f32, rgb: [u8; 3], alpha: f32) {
    ellipse_at(pm, ts, c, (r, r), 0.0, None, col(rgb, alpha));
}

fn paint_pattern(pm: &mut PixmapMut<'_>, ts: Transform, sp: &PotSpec, pat: Pat, t: f32) {
    match pat {
        Pat::Bands(bands) => {
            for &(y0, y1, rgb) in bands {
                polygon(pm, ts, &sp.strip(-1.0, 1.0, y0, y1), col(rgb, 1.0), None);
            }
        }
        Pat::Rainbow => {
            for i in 0..7 {
                let (f0, f1) = (-1.0 + 2.0 * i as f32 / 7.0, -1.0 + 2.0 * (i + 1) as f32 / 7.0);
                polygon(pm, ts, &sp.strip(f0, f1, -1.0, -39.0), col(rainbow(i as f32 / 7.0 + t * 0.08), 1.0), None);
            }
            let glint = (t * 0.7).rem_euclid(2.0) - 1.0;
            polygon(pm, ts, &sp.strip(glint - 0.12, glint + 0.12, -1.0, -39.0), col(WHITE, 0.28), None);
        }
        Pat::Dots(rgb, r) => {
            for (row, y) in [-33.0f32, -22.0, -11.0].into_iter().enumerate() {
                for k in 0..4 {
                    let f = -0.66 + 0.44 * k as f32 + if row % 2 == 0 { 0.0 } else { 0.22 };
                    if f.abs() < 0.8 {
                        dot(pm, ts, sp.at(f, y), r, rgb, 0.95);
                    }
                }
            }
        }
        Pat::Plaid(rgb) => {
            for (a, b) in [(-0.75f32, -0.5f32), (-0.15, 0.1), (0.45, 0.7)] {
                polygon(pm, ts, &sp.strip(a, b, -1.0, -39.0), col(rgb, 0.42), None);
            }
            for (a, b) in [(-34.0f32, -28.0f32), (-20.0, -14.0), (-8.0, -3.0)] {
                polygon(pm, ts, &sp.strip(-1.0, 1.0, a, b), col(rgb, 0.42), None);
            }
            for f in [-0.62f32, 0.0, 0.58] {
                line(pm, ts, sp.at(f, -2.0), sp.at(f, -38.0), [255, 255, 255], 0.5, 0.7);
            }
        }
        Pat::Stars(rgb) => {
            for (i, &(f, y, r)) in [(-0.55f32, -12.0f32, 3.0f32), (0.1, -22.0, 4.0), (0.6, -10.0, 2.6), (-0.25, -33.0, 2.8), (0.55, -32.0, 3.2), (-0.7, -26.0, 2.0)].iter().enumerate() {
                star(pm, ts, sp.at(f, y), r * (0.8 + 0.2 * (t * 2.0 + i as f32 * 1.7).sin()), col(rgb, 1.0));
            }
        }
        Pat::Clouds(rgb) => {
            for &(f, y, s) in &[(-0.35f32, -27.0f32, 1.0f32), (0.4, -13.0, 0.85)] {
                let c = sp.at(f, y);
                for (dx, dy, rx, ry) in [(-5.5f32, 1.5f32, 5.0f32, 4.0f32), (0.5, -1.5, 6.5, 5.5), (6.0, 1.5, 5.0, 4.0), (0.0, 3.0, 9.5, 3.0)] {
                    ellipse_at(pm, ts, (c.0 + dx * s, c.1 + dy * s), (rx * s, ry * s), 0.0, None, col(rgb, 0.95));
                }
            }
        }
        Pat::Marble(rgb) => {
            for (i, &(f0, y0, f1, y1, bend)) in [(-0.9f32, -35.0f32, 0.3f32, -3.0f32, 0.5f32), (-0.1, -39.0, 0.9, -18.0, -0.4), (-0.7, -8.0, 0.8, -30.0, 0.2)].iter().enumerate() {
                let (a, b) = (sp.at(f0, y0), sp.at(f1, y1));
                let mut pb = PathBuilder::new();
                pb.move_to(a.0, a.1);
                pb.quad_to((a.0 + b.0) * 0.5 + bend * 18.0, (a.1 + b.1) * 0.5 - bend * 8.0, b.0, b.1);
                if let Some(vein) = pb.finish() {
                    render::stroke(pm, &vein, col(rgb, 0.55), 1.0 + 0.4 * i as f32, ts);
                }
            }
            ellipse_at(pm, ts, (-8.0, -26.0), (9.0, 5.0), 0.5, None, col(rgb, 0.12));
        }
        Pat::Planks(rgb) => {
            for f in [-0.5f32, 0.0, 0.5] {
                line(pm, ts, sp.at(f, -1.0), sp.at(f, -39.0), rgb, 0.7, 1.0);
            }
            for (f, y) in [(-0.75f32, -26.0f32), (-0.25, -15.0), (0.25, -30.0), (0.75, -12.0)] {
                let c = sp.at(f, y);
                line(pm, ts, (c.0, c.1 - 4.0), (c.0 + 1.0, c.1 + 4.0), rgb, 0.35, 0.8);
            }
            ellipse_at(pm, ts, sp.at(0.28, -22.0), (2.6, 3.6), 0.0, Some(ink_brush(rgb, rgb)), col(mix(rgb, WHITE, 0.15), 0.5));
        }
        Pat::Weave(rgb) => {
            for k in 0..7 {
                let f = -1.2 + 0.4 * k as f32;
                for (a, b) in [(f, f + 0.7), (f + 0.7, f)] {
                    if a.abs() <= 1.0 && b.abs() <= 1.0 {
                        line(pm, ts, sp.at(a, -2.0), sp.at(b, -38.0), rgb, 0.75, 1.1);
                    }
                }
            }
            polygon(pm, ts, &sp.strip(-1.0, 1.0, -36.0, -32.0), col(mix(rgb, WHITE, 0.2), 0.8), None);
            polygon(pm, ts, &sp.strip(-1.0, 1.0, -8.0, -4.0), col(mix(rgb, WHITE, 0.2), 0.8), None);
        }
        Pat::Canes(rgb) => {
            for f in [-0.66f32, -0.22, 0.22, 0.66] {
                line(pm, ts, sp.at(f, -1.0), sp.at(f, -39.0), rgb, 0.8, 1.1);
            }
            for y in [-13.0f32, -27.0] {
                polygon(pm, ts, &sp.strip(-1.0, 1.0, y - 1.6, y + 1.6), col(mix(rgb, [255, 255, 200], 0.2), 0.95), None);
                for f in [-0.66f32, -0.22, 0.22, 0.66] {
                    dot(pm, ts, sp.at(f, y), 1.3, rgb, 0.9);
                }
            }
        }
        Pat::Pebbles => {
            for (row, y) in [-33.0f32, -21.0, -9.0].into_iter().enumerate() {
                for k in 0..3 {
                    let f = -0.6 + 0.6 * k as f32 + if row % 2 == 0 { 0.0 } else { 0.3 };
                    if f.abs() > 0.75 {
                        continue;
                    }
                    let h = hash01(row * 3 + k, 21);
                    let tone = mix([208, 196, 178], [150, 138, 126], h);
                    ellipse_at(pm, ts, sp.at(f, y), (7.2 + 1.6 * h, 5.2 + 1.2 * h), h - 0.5, Some(ink_brush(tone, sp.ink)), col(tone, 1.0));
                }
            }
        }
        Pat::Slate => {
            for (i, y) in [-30.0f32, -20.0, -10.0].into_iter().enumerate() {
                let off = if i % 2 == 0 { 6.0 } else { -6.0 };
                line(pm, ts, sp.at(-1.0, y), sp.at(1.0, y), [30, 36, 48], 0.8, 1.0);
                line(pm, ts, sp.at(0.0, y), (sp.at(0.0, y).0 + off, y + 10.0), [30, 36, 48], 0.6, 0.9);
                polygon(pm, ts, &sp.strip(-1.0, 1.0, y - 1.0, y - 3.0), col(WHITE, 0.12), None);
            }
        }
        Pat::Diamonds(rgb) => {
            for f in [-0.66f32, -0.22, 0.22, 0.66] {
                let c = sp.at(f, -21.0);
                polygon(pm, ts, &[(c.0, c.1 - 6.0), (c.0 + 4.0, c.1), (c.0, c.1 + 6.0), (c.0 - 4.0, c.1)], col(rgb, 0.95), None);
            }
        }
        Pat::Drips(rgb) => {
            for (f, len) in [(-0.72f32, 10.0f32), (-0.28, 17.0), (0.18, 8.0), (0.62, 14.0)] {
                let c = sp.at(f, POT_TOP_Y + 1.0);
                if let Some(drip) = render::rounded_rect(&RectF::new(c.0 - 3.2, c.1, c.0 + 3.2, c.1 + len), 3.2) {
                    render::fill(pm, &drip, col(rgb, 0.92), ts);
                }
            }
            polygon(pm, ts, &sp.strip(-1.0, 1.0, POT_TOP_Y, -36.0), col(rgb, 0.92), None);
        }
        Pat::Speckle(rgb) => {
            for i in 0..16usize {
                dot(pm, ts, sp.at(hash01(i, 31) * 1.7 - 0.85, -3.0 - 34.0 * hash01(i, 32)), 0.6 + 0.7 * hash01(i, 33), rgb, 0.6);
            }
        }
        Pat::Label(paper, mark) => {
            polygon(pm, ts, &sp.strip(-0.86, 0.86, -31.0, -9.0), col(paper, 1.0), Some(col(sp.ink, 0.6)));
            polygon(pm, ts, &sp.strip(-0.86, 0.86, -17.0, -13.0), col(mark, 0.9), None);
            for (f0, f1, y) in [(-0.6f32, 0.6f32, -26.0f32), (-0.4, 0.4, -22.0)] {
                line(pm, ts, sp.at(f0, y), sp.at(f1, y), sp.ink, 0.7, 1.2);
            }
            dot(pm, ts, sp.at(0.0, -11.0), 1.5, mark, 0.9);
        }
        Pat::Ribs => {
            for f in [-0.7f32, -0.35, 0.0, 0.35, 0.7] {
                line(pm, ts, sp.at(f, -4.0), sp.at(f, -36.0), sp.ink, 0.22, 1.0);
            }
            for y in [-37.0f32, -4.0] {
                line(pm, ts, sp.at(-1.0, y), sp.at(1.0, y), sp.ink, 0.5, 1.2);
            }
        }
        Pat::Gloss => {
            polygon(pm, ts, &sp.strip(-0.78, -0.5, -4.0, -36.0), col(WHITE, 0.38), None);
            polygon(pm, ts, &sp.strip(-0.38, -0.3, -8.0, -32.0), col(WHITE, 0.2), None);
            polygon(pm, ts, &sp.strip(0.62, 0.7, -6.0, -30.0), col(WHITE, 0.12), None);
        }
        Pat::Facets => {
            for i in 0..6 {
                let (f0, f1) = (-1.0 + i as f32 / 3.0, -1.0 + (i + 1) as f32 / 3.0);
                let rgb = if i % 2 == 0 { [236, 248, 255] } else { [96, 130, 226] };
                polygon(pm, ts, &sp.strip(f0, f1, -1.0, -39.0), col(rgb, 0.4), Some(col(sp.ink, 0.35)));
            }
            let glint = ((t * 1.3).sin() * 0.5 + 0.5) * 0.7;
            star(pm, ts, sp.at(-0.35, -28.0), 5.0 * glint, col(WHITE, 0.95));
            star(pm, ts, sp.at(0.45, -12.0), 3.0 * (1.0 - glint), col(WHITE, 0.9));
        }
        Pat::Galaxy => {
            ellipse_at(pm, ts, (-8.0, -26.0), (16.0, 8.0), 0.5, None, col([236, 90, 200], 0.38));
            ellipse_at(pm, ts, (10.0, -14.0), (15.0, 7.0), -0.4, None, col([80, 200, 255], 0.3));
            ellipse_at(pm, ts, (0.0, -20.0), (8.0, 4.0), 0.1, None, col([255, 230, 255], 0.2));
            let mut pb = PathBuilder::new();
            pb.move_to(-18.0, -8.0);
            pb.quad_to(-4.0, -42.0, 18.0, -30.0);
            if let Some(arm) = pb.finish() {
                render::stroke(pm, &arm, col([255, 236, 255], 0.35), 1.2, ts);
            }
            for i in 0..14usize {
                let r = (0.6 + 1.2 * hash01(i, 41)) * (0.7 + 0.3 * (t * 2.4 + i as f32 * 2.1).sin());
                star(pm, ts, sp.at(hash01(i, 42) * 1.7 - 0.85, -3.0 - 34.0 * hash01(i, 43)), r * 1.6, col(WHITE, 0.95));
            }
        }
        Pat::Glass => {
            polygon(pm, ts, &sp.strip(-0.9, 0.9, -3.0, -28.0), col([112, 76, 52], 0.85), None);
            for (i, &(f, y, r)) in [(-0.5f32, -6.0f32, 3.4f32), (0.3, -5.0, 2.8), (0.0, -9.5, 2.4), (0.62, -11.0, 2.0), (-0.3, -14.0, 1.8)].iter().enumerate() {
                dot(pm, ts, sp.at(f, y), r, [[196, 188, 170], [170, 150, 130], [214, 206, 190]][i % 3], 0.95);
            }
            polygon(pm, ts, &sp.strip(-0.8, -0.62, -4.0, -36.0), col(WHITE, 0.5), None);
            line(pm, ts, sp.at(-0.9, -28.0), sp.at(0.9, -28.0), [150, 110, 80], 0.9, 1.0);
        }
        Pat::Sleeve(rgb) => {
            polygon(pm, ts, &sp.strip(-1.0, 1.0, -31.0, -12.0), col(rgb, 1.0), Some(col(mix(rgb, [60, 40, 20], 0.5), 0.9)));
            for f in [-0.6f32, -0.2, 0.2, 0.6] {
                line(pm, ts, sp.at(f, -29.0), sp.at(f, -14.0), mix(rgb, [60, 40, 20], 0.4), 0.8, 0.8);
            }
            let c = sp.at(0.0, -21.5);
            ellipse_at(pm, ts, (c.0, c.1 + 1.0), (3.4, 3.4), 0.0, None, col(WHITE_SOFT_RGB, 0.95));
            polygon(pm, ts, &[(c.0, c.1 - 6.0), (c.0 + 2.4, c.1 - 1.5), (c.0 - 2.4, c.1 - 1.5)], col(WHITE_SOFT_RGB, 0.95), None);
        }
        Pat::Ears | Pat::Teapot | Pat::Boot => {}
    }
}

const WHITE_SOFT_RGB: [u8; 3] = [255, 252, 244];

fn draw_teapot(pm: &mut PixmapMut<'_>, ts: Transform, sp: &PotSpec) {
    let ink = col(sp.ink, 1.0);
    let cream = col(sp.tones[1], 1.0);
    if let Some(spout) = rounded_poly(&[(-30.0, -10.0), (-34.0, -28.0), (-52.0, -50.0), (-58.0, -47.0), (-46.0, -24.0), (-40.0, -7.0)], 2.0) {
        render::fill(pm, &spout, cream, ts);
        render::stroke(pm, &spout, ink, 2.0, ts);
    }
    if let Some(handle) = render::ellipse(35.0, -22.0, 11.0, 14.0) {
        render::stroke(pm, &handle, ink, 5.4, ts);
        render::stroke(pm, &handle, cream, 3.0, ts);
    }
    if let Some(body) = rounded_poly(&[(-27.0, 0.0), (27.0, 0.0), (35.0, -14.0), (35.0, -30.0), (31.0, -40.0), (-31.0, -40.0), (-35.0, -30.0), (-35.0, -14.0)], 7.0) {
        let stops = vec![GradientStop::new(0.0, col(sp.tones[0], 1.0)), GradientStop::new(0.6, col(sp.tones[1], 1.0)), GradientStop::new(1.0, col(sp.tones[2], 1.0))];
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        match LinearGradient::new(Point::from_xy(-35.0, 0.0), Point::from_xy(35.0, 0.0), stops, SpreadMode::Pad, Transform::identity()) {
            Some(shader) => paint.shader = shader,
            None => paint.set_color(cream),
        }
        pm.fill_path(&body, &paint, tiny_skia::FillRule::Winding, ts, None);
        let blue = [64, 112, 196];
        polygon(pm, ts, &[(-34.0, -30.0), (34.0, -30.0), (34.0, -26.0), (-34.0, -26.0)], col(blue, 0.9), None);
        for (i, x) in [-18.0f32, 0.0, 18.0].into_iter().enumerate() {
            for a in 0..5 {
                let ang = a as f32 * TAU / 5.0 + i as f32;
                ellipse_at(pm, ts, toward((x, -14.0), ang, 3.4), (1.8, 1.8), 0.0, None, col(blue, 0.9));
            }
            dot(pm, ts, (x, -14.0), 1.5, [250, 214, 96], 1.0);
        }
        for (a, b) in [((14.0f32, -38.0f32), (11.0f32, -33.0f32)), ((11.0, -33.0), (14.0, -30.0))] {
            line(pm, ts, a, b, sp.ink, 0.6, 0.9);
        }
        ellipse_at(pm, ts, (-18.0, -6.0), (9.0, 3.0), 0.2, None, col([170, 130, 80], 0.18));
        polygon(pm, ts, &[(-30.0, -34.0), (-26.0, -34.0), (-28.0, -8.0), (-32.0, -8.0)], col(WHITE, 0.3), None);
        render::stroke(pm, &body, ink, 2.2, ts);
    }
    draw_rim_and_soil(pm, ts, sp);
}

fn draw_boot(pm: &mut PixmapMut<'_>, ts: Transform, sp: &PotSpec) {
    let ink = col(sp.ink, 1.0);
    let Some(body) = rounded_poly(&[(30.0, 0.0), (30.0, -40.0), (-28.0, -40.0), (-28.0, -19.0), (-46.0, -16.0), (-54.0, -7.0), (-52.0, 0.0)], 6.0) else { return };
    let stops = vec![GradientStop::new(0.0, col(sp.tones[0], 1.0)), GradientStop::new(0.55, col(sp.tones[1], 1.0)), GradientStop::new(1.0, col(sp.tones[2], 1.0))];
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    match LinearGradient::new(Point::from_xy(-54.0, 0.0), Point::from_xy(30.0, 0.0), stops, SpreadMode::Pad, Transform::identity()) {
        Some(shader) => paint.shader = shader,
        None => paint.set_color(col(sp.tones[1], 1.0)),
    }
    pm.fill_path(&body, &paint, tiny_skia::FillRule::Winding, ts, None);
    let dark = [86, 70, 56];
    if let Some(sole) = rounded_poly(&[(-54.0, 0.0), (31.0, 0.0), (31.0, -5.5), (-55.0, -5.5)], 2.0) {
        render::fill(pm, &sole, col(dark, 1.0), ts);
    }
    for k in 0..8 {
        line(pm, ts, (-50.0 + 11.0 * k as f32, -0.5), (-50.0 + 11.0 * k as f32, -3.5), [30, 24, 20], 0.8, 1.6);
    }
    polygon(pm, ts, &[(-28.0, -40.0), (30.0, -40.0), (30.0, -33.0), (-28.0, -33.0)], col([255, 244, 170], 0.85), None);
    if let Some(cap) = render::ellipse(-47.0, -9.0, 8.0, 7.0) {
        render::fill(pm, &cap, col([224, 170, 20], 0.9), ts);
        render::stroke(pm, &cap, col(sp.ink, 0.5), 0.9, ts);
    }
    for (a, b) in [((-24.0f32, -30.0f32), (-14.0f32, -28.0f32)), ((-24.0, -24.0), (-14.0, -22.0)), ((-26.0, -18.0), (-16.0, -17.0))] {
        line(pm, ts, a, b, [120, 90, 20], 0.8, 1.2);
    }
    polygon(pm, ts, &[(20.0, -36.0), (24.0, -36.0), (24.0, -8.0), (20.0, -8.0)], col(WHITE, 0.25), None);
    render::stroke(pm, &body, ink, 2.2, ts);
    draw_rim_and_soil(pm, ts, sp);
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
        PlantKind::Tomato => tomato_fruits(gr)[0],
        PlantKind::Chili => chili_fruits(gr)[0],
        PlantKind::Rose => rose_fruit(gr),
        PlantKind::Apple => apple_fruits(gr)[0],
        PlantKind::Bamboo => bamboo_fruit(gr),
        PlantKind::PeachBlossom => peach_fruits(gr)[0],
        PlantKind::Lotus => lotus_fruit(gr),
        PlantKind::Mango => mango_fruits(gr)[0],
        PlantKind::Pineapple => pineapple_fruit(gr),
        PlantKind::GrapeVine => grape_fruits(gr)[1],
        PlantKind::CoconutPalm => palm_fruits(gr)[0],
        PlantKind::BonsaiPine => bonsai_fruits(gr)[0],
        PlantKind::MoneyTree => money_fruits(gr)[0],
        PlantKind::Mushroom => mushroom_fruit(gr),
        PlantKind::FourLeafClover => clover_fruit(gr),
        PlantKind::CrystalPlant => crystal_fruit(gr),
    };
    f.filter(|f| f.rx > 0.0 && f.ry > 0.0)
}

/// One ripe-or-ripening fruit; `ripe` 0 green .. 1 ready.
pub(crate) fn draw_fruit(pm: &mut PixmapMut<'_>, ts: Transform, kind: PlantKind, f: &Fruit, ripe: f32) {
    draw_fruit_as(pm, ts, kind, f, ripe, false);
}

/// `draw_fruit`, golden when the plant's `rare` is `RareVariant::Golden`.
pub(crate) fn draw_fruit_as(pm: &mut PixmapMut<'_>, ts: Transform, kind: PlantKind, f: &Fruit, ripe: f32, golden: bool) {
    if f.rx < 0.2 || f.ry < 0.2 {
        return;
    }
    if golden {
        draw_golden(pm, ts, kind, f, ripe);
    } else {
        paint_fruit(pm, ts, kind, f, ripe);
    }
    if round_fruit(kind) {
        fruit_shade(pm, ts, f);
    }
}

fn paint_fruit(pm: &mut PixmapMut<'_>, ts: Transform, kind: PlantKind, f: &Fruit, ripe: f32) {
    let ripe = clamp01(ripe);
    let (cx, cy) = f.c;
    let (rx, ry) = (f.rx, f.ry);
    match kind {
        PlantKind::Watermelon => {
            let ink = col([46, 110, 52], 1.0);
            ellipse_at(pm, ts, f.c, (rx, ry), 0.0, Some(Brush { fill: ink, ink }), col([152, 208, 98], 1.0));
            for k in [-0.86f32, -0.5, -0.17, 0.17, 0.5, 0.86] {
                let stripe = Curve { a: (cx + k * rx * 0.3, cy - ry * 0.95), c: (cx + k * rx * 1.25, cy), b: (cx + k * rx * 0.3, cy + ry * 0.95) };
                let mut pb = PathBuilder::new();
                for j in 0..=10 {
                    let u = j as f32 / 10.0;
                    let p = stripe.at(u);
                    let zig = if j % 2 == 0 { -1.0 } else { 1.0 } * rx * 0.05 * (1.0 - (2.0 * u - 1.0).abs()).sqrt();
                    if j == 0 {
                        pb.move_to(p.0, p.1);
                    } else {
                        pb.line_to(p.0 + zig, p.1);
                    }
                }
                if let Some(stripe) = pb.finish() {
                    render::stroke(pm, &stripe, col([40, 104, 46], 0.95), (rx * 0.13).max(0.6), ts);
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
        other => paint_new_fruit(pm, ts, other, f, ripe),
    }
}

/// Seeds packed at the golden angle like a real sunflower disk, florets ringing the rim, a soft shine up left.
fn seed_spiral(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), r: f32, a: f32) {
    if r < 0.5 || a <= 0.0 {
        return;
    }
    let n = ((r * r * 1.4) as usize).clamp(18, 150);
    let dot = (r * 0.82 / (n as f32).sqrt() * 0.55).clamp(0.3, 0.9);
    for i in 1..n {
        let rr = r * 0.8 * (i as f32 / n as f32).sqrt();
        let ang = i as f32 * 2.399_963;
        let rgb = if i % 3 == 0 { [150, 104, 52] } else { [52, 30, 14] };
        ellipse_at(pm, ts, (c.0 + rr * ang.cos(), c.1 + rr * ang.sin()), (dot, dot), 0.0, None, col(rgb, a));
    }
    if r >= 4.0 {
        let ring = ((r * 2.6) as usize).clamp(10, 36);
        for i in 0..ring {
            let ang = i as f32 * TAU / ring as f32;
            ellipse_at(pm, ts, (c.0 + r * 0.9 * ang.cos(), c.1 + r * 0.9 * ang.sin()), (dot * 1.1, dot * 1.1), 0.0, None, col([226, 164, 30], a));
        }
    }
    ellipse_at(pm, ts, (c.0 - r * 0.3, c.1 - r * 0.35), (r * 0.35, r * 0.2), -0.5, None, col(WHITE, 0.1 * a));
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
    (f > 0.0).then_some(Fruit { c: (-15.0 + gr.jit(1, 4.0), SOIL.1 - 4.0 * f), rx: 17.0 * f, ry: 13.5 * f })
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
        if !gr.keeps(i) {
            continue;
        }
        let size = 16.0 * gr.ease(thr, thr + 1.0);
        let angle = side * (1.2 + 0.45 * gr.droop) + gr.jitter(i as f32);
        lobed_leaf(pm, ts, stem.at(u), angle, size, brush);
    }
    draw_seedling(pm, ts, gr, stem.b, 3.0);
    let bloom = gr.bloom((3.6, 4.4), (4.4, 5.2), (5.4, 6.0));
    blossom(pm, ts, add(stem.b, (0.0, -2.0)), 6.0, bloom, (YELLOW, AMBER), 5);
    blossom(pm, ts, vine.at(v.min(0.85)), 5.0, bloom, (YELLOW, AMBER), 5);
    if let Some(f) = melon_fruit(gr) {
        draw_fruit_as(pm, ts, PlantKind::Watermelon, &f, 1.0, gr.rare == RareVariant::Golden);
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
    std::array::from_fn(|i| {
        let (sx, sy) = ORANGE_SPOTS[i];
        (f > 0.0).then_some(Fruit { c: (c.0 + (sx + gr.jit(i, 0.1)) * r, c.1 + (sy + gr.jit(i + 10, 0.1)) * r + gr.droop * 2.0), rx: 7.5 * f, ry: 7.5 * f })
    })
}

fn draw_orange(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let trunk = orange_trunk(gr);
    let wood = gr.ramp(1.6, 3.2);
    let bark = Brush { fill: col(mix(mix(STEM, WILT, 0.4 * gr.droop), WOOD, wood), 1.0), ink: col(mix(OUT, WOOD_INK, wood), 1.0) };
    stalk(pm, ts, trunk.path_to(1.0), (2.2 + 3.5 * gr.ramp(1.5, 4.5)) * taper(trunk.chord()), bark);
    let brush = gr.leaf(LEAF);
    for (i, &(u, side, thr)) in [(0.55, -1.0, 1.0), (0.75, 1.0, 1.4), (0.92, -1.0, 1.9)].iter().enumerate() {
        if !gr.keeps(i + 3) {
            continue;
        }
        let size = 10.0 * gr.ease(thr, thr + 0.8);
        leaf(pm, ts, trunk.at(u), side * (0.9 + 0.6 * gr.droop) + gr.jitter(i as f32), size, size * 0.6, brush);
    }
    draw_seedling(pm, ts, gr, trunk.b, 2.2);
    let (c, r) = orange_canopy(gr);
    let blobs = CANOPY.map(|(x, y, k)| (x, y, k, k));
    let look = Foliage { rgb: [78, 158, 62], len: 0.3, wid: 0.58, salt: 1 };
    canopy(pm, ts, gr, c, (r, r), &blobs, look, Some((trunk.b, bark, 2.0 * gr.ramp(2.6, 4.2))));
    let bloom = gr.bloom((3.8, 4.6), (4.6, 5.3), (5.3, 5.9));
    for &(sx, sy) in &BLOSSOM_SPOTS {
        blossom(pm, ts, (c.0 + sx * r, c.1 + sy * r), 4.6, bloom, (WHITE, YELLOW), 5);
    }
    let ripe = gr.ramp(5.5, 6.0);
    for f in orange_fruits(gr).iter().rev().flatten() {
        draw_fruit_as(pm, gr.swing(ts), PlantKind::Orange, f, ripe, gr.rare == RareVariant::Golden);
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
    std::array::from_fn(|i| {
        let end = (BERRY_ENDS[i].0 + gr.jit(i + 30, 3.0), BERRY_ENDS[i].1);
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
        if l < 0.3 || !gr.keeps(i + 40) {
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
    let bloom = gr.bloom((3.6, 4.4), (4.4, 5.2), (5.3, 5.9));
    let ripe = gr.ramp(5.4, 6.0);
    for (curve, fruit) in berries(gr) {
        stalk(pm, ts, curve.path_to(s), 1.2 * taper(s * 40.0), stem_brush(gr));
        blossom(pm, ts, curve.at(s), 6.0, bloom, (WHITE, YELLOW), 5);
        if let Some(f) = fruit {
            draw_fruit_as(pm, gr.swing(ts), PlantKind::Strawberry, &f, ripe, gr.rare == RareVariant::Golden);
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
    let bloom = gr.bloom((3.4, 4.4), (4.4, 5.2), (9.0, 10.0));
    let seedy = gr.ease(5.2, 6.0);
    let disk = 4.5 * bloom.bud + 4.5 * bloom.open + 3.5 * seedy;
    let tilt = 0.22 + gr.droop * 0.9 + gr.jitter(9.0) + gr.face * 0.7 + gr.jit(9, 0.12);
    let c = toward(tip, tilt, disk * 0.55);
    let fruit = (seedy > 0.0).then_some(Fruit { c, rx: disk, ry: disk });
    Head { c, tilt, disk, bloom, seedy, fruit }
}

fn draw_sunflower(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let stem = sun_stem(gr);
    stalk(pm, ts, stem.path_to(1.0), (2.6 + 2.4 * gr.ramp(1.0, 4.0)) * taper(stem.chord()), stem_brush(gr));
    let brush = gr.leaf(LEAF);
    for (i, &(u, side, thr)) in [(0.28, -1.0, 1.0), (0.46, 1.0, 1.6), (0.64, -1.0, 2.3), (0.8, 1.0, 3.0)].iter().enumerate() {
        if !gr.keeps(i + 50) {
            continue;
        }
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
        let gold = if gr.rare == RareVariant::Golden { 0.7 * h.seedy } else { 0.0 };
        let petal = Brush { fill: col(mix(mix(YELLOW, AMBER, 0.5 * h.seedy), [255, 238, 140], gold), 1.0), ink: col(PETAL_INK, 1.0) };
        for layer in 0..2 {
            for i in 0..13 {
                let a = (i as f32 + if layer == 0 { 0.5 } else { 0.0 }) * TAU / 13.0;
                let petal = if h.bloom.rainbow { Brush { fill: col(rainbow(i as f32 / 13.0), 1.0), ..petal } } else { petal };
                let (fill, reach) = if layer == 0 { (tone(petal.fill, -0.18), len * 0.92) } else { (petal.fill, len) };
                let c = toward((0.0, 0.0), a, h.disk * 0.8 + reach * 0.5);
                ellipse_at(pm, hts, c, (3.4 * h.bloom.open, reach * 0.5), a, Some(petal), fill);
                if layer == 1 && reach > 4.0 {
                    let base = toward((0.0, 0.0), a, h.disk * 0.85);
                    if let Some(crease) = segment(base, toward(base, a, reach * 0.8)) {
                        render::stroke(pm, &crease, tone(fill, -0.2), 0.5, hts);
                    }
                }
            }
        }
    }
    let disk_rgb = mix(mix(LEAF_DEEP, [140, 92, 46], h.bloom.open), mix([92, 58, 32], [214, 164, 52], if gr.rare == RareVariant::Golden { 0.85 } else { 0.0 }), h.seedy);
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
    let green = mix(gr.sheen([96, 176, 104], 0.3, 0.0), WILT, 0.35 * gr.droop);
    let skin = Brush { fill: col(green, 1.0), ink: col(OUT, 1.0) };
    let (h, bw) = (column.h, column.half_w);
    for (side, y, out, up, w, a) in [(1.0f32, 0.42 + gr.jit(70, 0.06), 8.0, 13.0, 0.9, gr.ease(2.2, 3.4)), (-1.0, 0.62 + gr.jit(71, 0.06), 6.5, 10.0, 0.8, gr.ease(2.8, 4.0))] {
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
        for (i, x) in [-0.72f32, -0.36, 0.0, 0.36, 0.72].into_iter().enumerate() {
            let mut pb = PathBuilder::new();
            pb.move_to(x * bw * 0.8, -h - bw * 0.6);
            pb.quad_to(x * bw * 1.15, -h * 0.5, x * bw, -1.0);
            if let Some(rib) = pb.finish() {
                render::stroke(pm, &rib, col(mix(green, OUT, 0.55), 0.75), 1.0, cts);
                let lit_ts = cts.pre_translate(-0.9, 0.0);
                render::stroke(pm, &rib, col(mix(green, WHITE, 0.4), if i < 3 { 0.55 } else { 0.3 }), 0.6, lit_ts);
            }
        }
        let stops = vec![GradientStop::new(0.0, col(WHITE, 0.2)), GradientStop::new(0.35, col(WHITE, 0.0)), GradientStop::new(0.65, col([0, 0, 0], 0.0)), GradientStop::new(1.0, col([10, 30, 10], 0.3))];
        if let Some(shader) = LinearGradient::new(Point::from_xy(-bw, 0.0), Point::from_xy(bw, 0.0), stops, SpreadMode::Pad, Transform::identity()) {
            let paint = Paint { shader, anti_alias: true, ..Paint::default() };
            pm.fill_path(&path, &paint, FillRule::Winding, cts, None);
        }
        render::stroke(pm, &path, skin.ink, 1.4, cts);
    }
    let k = gr.ease(0.8, 2.0);
    for (fx, fy) in [(-1.0f32, 0.25f32), (1.0, 0.35), (-1.0, 0.62), (1.0, 0.75), (-0.45, 0.15), (0.45, 0.45), (-0.45, 0.82), (0.45, 0.92), (0.0, 0.55)] {
        let at = (fx * bw, -(h + bw * 0.6) * fy);
        spine(pm, cts, at, fx * 1.3, 2.4 * k);
    }
    let top = (0.0, -h - bw);
    let bloom = gr.bloom((3.6, 4.5), (4.5, 5.2), (5.2, 5.8));
    blossom(pm, cts, (top.0, top.1 - 1.0), 7.0, bloom, ([255, 128, 176], [255, 222, 120]), 8);
    if let Some(f) = cactus_fruit(gr) {
        draw_fruit_as(pm, ts, PlantKind::Cactus, &f, gr.ramp(5.4, 6.0), gr.rare == RareVariant::Golden);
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

// --- Shared pieces of the 0.2.0 plants.

const RED: [u8; 3] = [232, 64, 52];
const RED_INK: [u8; 3] = [150, 32, 34];
const PINK: [u8; 3] = [255, 158, 196];
const PINK_INK: [u8; 3] = [200, 92, 134];
const GOLD: [u8; 3] = [250, 202, 62];
const GOLD_INK: [u8; 3] = [170, 118, 22];
const BARK: [u8; 3] = [132, 90, 58];
const NEEDLE: [u8; 3] = [64, 134, 96];
const PURPLE: [u8; 3] = [124, 72, 156];
const CREAM: [u8; 3] = [255, 244, 214];
const SKY: [u8; 3] = [126, 214, 244];

fn wood_brush() -> Brush {
    Brush { fill: col(WOOD, 1.0), ink: col(WOOD_INK, 1.0) }
}

fn ink_brush(fill: [u8; 3], ink: [u8; 3]) -> Brush {
    Brush { fill: col(fill, 1.0), ink: col(ink, 1.0) }
}

fn fruit_at(c: (f32, f32), rx: f32, ry: f32) -> Option<Fruit> {
    (rx > 0.0 && ry > 0.0).then_some(Fruit { c, rx, ry })
}

/// A stem from `from` that is `h` tall with its tip swaying `sway_reach` px per full height and sagging `droop_reach` px when thirsty.
fn stem_to(gr: &Grow, from: (f32, f32), h: f32, bend: f32, sway_reach: f32, droop_reach: f32) -> Curve {
    let tip = (from.0 + gr.sway * h / sway_reach + gr.droop * droop_reach * h / 60.0, from.1 - h * (1.0 - 0.1 * gr.droop));
    Curve { a: from, c: (from.0 + bend, from.1 - h * 0.5), b: tip }
}

/// A thin line from a branch down to a hanging fruit.
fn string(pm: &mut PixmapMut<'_>, ts: Transform, from: (f32, f32), to: (f32, f32)) {
    if let Some(line) = segment(from, to) {
        render::stroke(pm, &line, col(OUT, 1.0), 1.0, ts);
    }
}

fn polygon(pm: &mut PixmapMut<'_>, ts: Transform, pts: &[(f32, f32)], fill: Color, ink: Option<Color>) {
    let mut pb = PathBuilder::new();
    for (i, p) in pts.iter().enumerate() {
        if i == 0 {
            pb.move_to(p.0, p.1);
        } else {
            pb.line_to(p.0, p.1);
        }
    }
    pb.close();
    if let Some(path) = pb.finish() {
        render::fill(pm, &path, fill, ts);
        if let Some(ink) = ink {
            render::stroke(pm, &path, ink, 1.0, ts);
        }
    }
}

/// A leaf stalk with `pairs` leaflets along it and one at the end.
fn compound_leaf(pm: &mut PixmapMut<'_>, ts: Transform, at: (f32, f32), angle: f32, len: f32, pairs: usize, brush: Brush) {
    if len < 1.0 {
        return;
    }
    if let Some(rachis) = segment(at, toward(at, angle, len)) {
        render::stroke(pm, &rachis, brush.ink, 1.1, ts);
    }
    for k in 1..=pairs {
        let u = k as f32 / (pairs as f32 + 1.0) * 0.85;
        let base = toward(at, angle, len * u);
        let size = len * 0.34 * (1.0 - 0.35 * u);
        leaf(pm, ts, base, angle - 0.95, size, size * 0.55, brush);
        leaf(pm, ts, base, angle + 0.95, size, size * 0.55, brush);
    }
    leaf(pm, ts, toward(at, angle, len * 0.78), angle, len * 0.3, len * 0.17, brush);
}

/// Five leaflets fanned from one point.
fn palmate_leaf(pm: &mut PixmapMut<'_>, ts: Transform, at: (f32, f32), angle: f32, size: f32, brush: Brush) {
    for (da, k) in [(-0.95f32, 0.72f32), (-0.48, 0.9), (0.0, 1.0), (0.48, 0.9), (0.95, 0.72)] {
        leaf(pm, ts, at, angle + da, size * k, size * 0.3, brush);
    }
}

/// Heart pointing at `at`, its lobes `angle` away.
fn heart(pm: &mut PixmapMut<'_>, ts: Transform, at: (f32, f32), angle: f32, s: f32, brush: Brush) {
    if s < 0.3 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, 0.0);
    pb.cubic_to(-0.2 * s, -0.35 * s, -0.95 * s, -0.55 * s, -0.8 * s, -s);
    pb.cubic_to(-0.6 * s, -1.3 * s, -0.15 * s, -1.15 * s, 0.0, -0.85 * s);
    pb.cubic_to(0.15 * s, -1.15 * s, 0.6 * s, -1.3 * s, 0.8 * s, -s);
    pb.cubic_to(0.95 * s, -0.55 * s, 0.2 * s, -0.35 * s, 0.0, 0.0);
    pb.close();
    if let Some(path) = pb.finish() {
        let ts = ts.pre_translate(at.0, at.1).pre_rotate(angle.to_degrees());
        render::fill(pm, &path, brush.fill, ts);
        render::stroke(pm, &path, brush.ink, 1.0, ts);
        if let Some(mark) = segment((0.0, -0.2 * s), (0.0, -0.75 * s)) {
            render::stroke(pm, &mark, col(WHITE, 0.55), 0.8, ts);
        }
    }
}

fn clover_leaf(pm: &mut PixmapMut<'_>, ts: Transform, at: (f32, f32), turn: f32, s: f32, brush: Brush) {
    for k in 0..4 {
        heart(pm, ts, at, turn + k as f32 * PI * 0.5, s, brush);
    }
}

/// A rose seen from the front: closed bud at `open` 0, full bloom at 1.
fn rose_head(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), r: f32, open: f32) {
    if r < 0.3 {
        return;
    }
    let closed = 1.0 - smooth(clamp01(open * 1.6));
    let bud = Brush { fill: col(RED, closed), ink: col(RED_INK, closed) };
    if closed > 0.0 {
        ellipse_at(pm, ts, (c.0, c.1 - r * 0.15), (r * 0.62, r * 0.95), 0.0, Some(bud), bud.fill);
        let sepal = Brush { fill: col(LEAF_DEEP, closed), ink: col(OUT, closed) };
        for k in [-0.9f32, 0.0, 0.9] {
            leaf(pm, ts, (c.0, c.1 + r * 0.55), k + PI, r * 0.7, r * 0.3, sepal);
        }
    }
    let a = 1.0 - closed;
    if a <= 0.0 {
        return;
    }
    let k = 0.55 + 0.45 * open;
    let outer = Brush { fill: col([222, 52, 78], a), ink: col(RED_INK, a) };
    ellipse_at(pm, ts, c, (r * k, r * 0.92 * k), 0.0, Some(outer), outer.fill);
    for (s, dx, dy, tone) in [(0.74f32, 0.0f32, 0.04f32, [206, 40, 66]), (0.52, 0.08, -0.05, [188, 30, 58]), (0.3, -0.06, 0.03, [166, 22, 50])] {
        let ring = Brush { fill: col(tone, a), ink: col(RED_INK, a) };
        ellipse_at(pm, ts, (c.0 + dx * r, c.1 + dy * r), (r * k * s, r * k * s * 0.9), 0.0, Some(ring), ring.fill);
    }
    ellipse_at(pm, ts, (c.0 - r * 0.3, c.1 - r * 0.38), (r * 0.18, r * 0.1), -0.5, None, col(WHITE, 0.4 * a));
}

/// A lotus flower: closed bud at `open` 0, spread petals at 1.
fn lotus_head(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), size: f32, open: f32, alpha: f32, rainbow_petals: bool) {
    if size < 0.5 || alpha <= 0.0 {
        return;
    }
    for (i, (a, k, tone)) in [(-1.25f32, 0.8f32, 0.0f32), (1.25, 0.8, 0.0), (-0.8, 0.95, 0.0), (0.8, 0.95, 0.0), (-0.4, 1.0, 0.5), (0.4, 1.0, 0.5), (0.0, 1.05, 1.0)].into_iter().enumerate() {
        let base = if rainbow_petals { rainbow(i as f32 / 7.0) } else { mix([255, 214, 232], [250, 150, 190], tone) };
        let brush = Brush { fill: col(base, alpha), ink: col(PINK_INK, alpha) };
        leaf(pm, ts, c, a * open, size * k, size * 0.3, brush);
    }
}

// --- Fruits of the 0.2.0 plants.

fn draw_golden(pm: &mut PixmapMut<'_>, ts: Transform, kind: PlantKind, f: &Fruit, ripe: f32) {
    let reach = (f.rx.max(f.ry) * 1.6 + 3.0) * ts.sx.abs().max(ts.sy.abs());
    let mut center = Point::from_xy(f.c.0, f.c.1);
    ts.map_point(&mut center);
    if !(center.x.is_finite() && center.y.is_finite() && reach.is_finite()) || reach > 400.0 {
        return;
    }
    let (x0, y0) = ((center.x - reach).floor(), (center.y - reach).floor());
    let size = (reach * 2.0).ceil() as u32 + 2;
    let Some(mut scratch) = tiny_skia::Pixmap::new(size, size) else { return };
    paint_fruit(&mut scratch.as_mut(), ts.post_translate(-x0, -y0), kind, f, ripe);
    for px in scratch.pixels_mut() {
        let a = px.alpha();
        if a == 0 {
            continue;
        }
        let unit = |v: u8| f32::from(v) / f32::from(a);
        let light = (0.3 * unit(px.red()) + 0.59 * unit(px.green()) + 0.11 * unit(px.blue())).clamp(0.0, 1.0);
        let gold = mix([150, 92, 8], [255, 240, 130], light.powf(0.7));
        let af = f32::from(a) / 255.0;
        *px = tiny_skia::PremultipliedColorU8::from_rgba((f32::from(gold[0]) * af) as u8, (f32::from(gold[1]) * af) as u8, (f32::from(gold[2]) * af) as u8, a).unwrap_or(*px);
    }
    pm.draw_pixmap(x0 as i32, y0 as i32, scratch.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
    let (cx, cy) = f.c;
    star(pm, ts, (cx + f.rx * 0.75, cy - f.ry * 0.75), f.rx * 0.38, col(WHITE, 0.95));
    star(pm, ts, (cx - f.rx * 0.85, cy + f.ry * 0.3), f.rx * 0.22, col([255, 250, 200], 0.9));
}

fn paint_new_fruit(pm: &mut PixmapMut<'_>, ts: Transform, kind: PlantKind, f: &Fruit, ripe: f32) {
    let (cx, cy) = f.c;
    let (rx, ry) = (f.rx, f.ry);
    let shine = |pm: &mut PixmapMut<'_>| ellipse_at(pm, ts, (cx - rx * 0.4, cy - ry * 0.4), (rx * 0.22, ry * 0.16), -0.6, None, col(WHITE, 0.55));
    let calyx = |pm: &mut PixmapMut<'_>, at: (f32, f32), n: usize, len: f32| {
        for k in 0..n {
            let a = (k as f32 - (n as f32 - 1.0) * 0.5) * 0.9;
            leaf(pm, ts, at, a, len, len * 0.4, ink_brush(LEAF_DEEP, OUT));
        }
    };
    match kind {
        PlantKind::Tomato => {
            ellipse_at(pm, ts, f.c, (rx, ry * 0.92), 0.0, Some(ink_brush(RED_INK, RED_INK)), col(mix(UNRIPE, [236, 66, 48], ripe), 1.0));
            shine(pm);
            calyx(pm, (cx, cy - ry * 0.85), 5, rx * 0.75);
        }
        PlantKind::Chili => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - rx * 0.7, cy - ry);
            pb.cubic_to(cx + rx * 1.3, cy - ry * 0.9, cx + rx * 0.9, cy + ry * 0.3, cx + rx * 0.5, cy + ry);
            pb.cubic_to(cx + rx * 0.1, cy + ry * 0.2, cx - rx * 0.9, cy - ry * 0.2, cx - rx * 0.7, cy - ry);
            pb.close();
            if let Some(path) = pb.finish() {
                render::fill(pm, &path, col(mix(UNRIPE, [226, 36, 36], ripe), 1.0), ts);
                render::stroke(pm, &path, col(mix(OUT, RED_INK, ripe), 1.0), 1.1, ts);
            }
            ellipse_at(pm, ts, (cx - rx * 0.15, cy - ry * 0.35), (rx * 0.14, ry * 0.2), 0.2, None, col(WHITE, 0.5));
            calyx(pm, (cx - rx * 0.7, cy - ry * 0.95), 3, rx * 0.9);
        }
        PlantKind::Rose => rose_head(pm, ts, f.c, rx, 1.0),
        PlantKind::Apple => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx, cy - ry * 0.7);
            pb.cubic_to(cx + rx * 0.5, cy - ry * 1.1, cx + rx * 1.2, cy - ry * 0.3, cx + rx * 0.85, cy + ry * 0.4);
            pb.cubic_to(cx + rx * 0.6, cy + ry * 0.95, cx + rx * 0.2, cy + ry * 0.95, cx, cy + ry * 0.8);
            pb.cubic_to(cx - rx * 0.2, cy + ry * 0.95, cx - rx * 0.6, cy + ry * 0.95, cx - rx * 0.85, cy + ry * 0.4);
            pb.cubic_to(cx - rx * 1.2, cy - ry * 0.3, cx - rx * 0.5, cy - ry * 1.1, cx, cy - ry * 0.7);
            pb.close();
            if let Some(path) = pb.finish() {
                render::fill(pm, &path, col(mix(UNRIPE, [226, 40, 46], ripe), 1.0), ts);
                render::stroke(pm, &path, col(mix(OUT, RED_INK, ripe), 1.0), 1.1, ts);
            }
            shine(pm);
            if let Some(stem) = segment((cx, cy - ry * 0.6), (cx + rx * 0.2, cy - ry * 1.15)) {
                render::stroke(pm, &stem, col(WOOD_INK, 1.0), 1.2, ts);
            }
            leaf(pm, ts, (cx + rx * 0.15, cy - ry * 0.95), 1.0, rx * 0.7, rx * 0.4, ink_brush(LEAF, OUT));
        }
        PlantKind::Bamboo => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - rx, cy + ry);
            pb.quad_to(cx - rx * 1.05, cy - ry * 0.2, cx, cy - ry);
            pb.quad_to(cx + rx * 1.05, cy - ry * 0.2, cx + rx, cy + ry);
            pb.close();
            if let Some(path) = pb.finish() {
                render::fill(pm, &path, col(mix([200, 220, 150], [226, 214, 140], ripe), 1.0), ts);
                render::stroke(pm, &path, col([112, 120, 60], 1.0), 1.1, ts);
            }
            for k in 0..4 {
                let y = cy + ry * (0.75 - 0.5 * k as f32);
                let w = rx * (0.95 - 0.22 * k as f32);
                if let Some(scale) = segment((cx - w, y), (cx + w * 0.2, y - ry * 0.28)) {
                    render::stroke(pm, &scale, col([142, 126, 64], 0.9), 1.0, ts);
                }
            }
        }
        PlantKind::PeachBlossom => {
            ellipse_at(pm, ts, f.c, (rx, ry), 0.0, Some(ink_brush([200, 90, 90], [200, 90, 90])), col(mix(UNRIPE, [255, 178, 140], ripe), 1.0));
            ellipse_at(pm, ts, (cx + rx * 0.3, cy), (rx * 0.55, ry * 0.85), 0.0, None, col([255, 120, 130], 0.45 * ripe));
            if let Some(cleft) = segment((cx, cy - ry * 0.8), (cx - rx * 0.1, cy + ry * 0.7)) {
                render::stroke(pm, &cleft, col([196, 100, 96], 0.8), 1.0, ts);
            }
            shine(pm);
            leaf(pm, ts, (cx, cy - ry * 0.85), 0.9, rx * 0.8, rx * 0.4, ink_brush(LEAF, OUT));
        }
        PlantKind::Lotus => {
            if let Some(stalk_line) = segment((cx, cy), (cx, cy + ry * 1.4)) {
                render::stroke(pm, &stalk_line, col(OUT, 1.0), 2.2, ts);
            }
            ellipse_at(pm, ts, f.c, (rx, ry), 0.0, Some(ink_brush([150, 190, 90], OUT)), col([176, 208, 104], 1.0));
            ellipse_at(pm, ts, (cx, cy - ry * 0.1), (rx * 0.82, ry * 0.7), 0.0, None, col([214, 224, 130], 1.0));
            for (sx, sy) in [(0.0f32, 0.0f32), (-0.45, -0.1), (0.45, -0.1), (-0.22, 0.28), (0.22, 0.28), (-0.22, -0.32), (0.22, -0.32)] {
                ellipse_at(pm, ts, (cx + sx * rx, cy + sy * ry), (rx * 0.14 + 0.3, ry * 0.18 + 0.3), 0.0, Some(ink_brush([96, 70, 40], [60, 44, 26])), col([96, 70, 40], 1.0));
            }
        }
        PlantKind::Mango => {
            ellipse_at(pm, ts, f.c, (rx, ry), 0.5, Some(ink_brush([176, 110, 30], [176, 110, 30])), col(mix(UNRIPE, [255, 188, 54], ripe), 1.0));
            ellipse_at(pm, ts, (cx + rx * 0.3, cy + ry * 0.2), (rx * 0.5, ry * 0.6), 0.5, None, col([250, 110, 60], 0.5 * ripe));
            shine(pm);
            leaf(pm, ts, (cx - rx * 0.2, cy - ry * 0.9), -0.7, rx * 0.9, rx * 0.45, ink_brush(LEAF, OUT));
        }
        PlantKind::Pineapple => {
            ellipse_at(pm, ts, (cx, cy + ry * 0.12), (rx, ry * 0.88), 0.0, Some(ink_brush(GOLD_INK, GOLD_INK)), col(mix([200, 210, 110], [250, 190, 50], ripe), 1.0));
            for k in -2..=2 {
                let x = cx + k as f32 * rx * 0.36;
                if let (Some(a), Some(b)) = (segment((x - rx * 0.5, cy - ry * 0.6), (x + rx * 0.5, cy + ry * 0.8)), segment((x + rx * 0.5, cy - ry * 0.6), (x - rx * 0.5, cy + ry * 0.8))) {
                    render::stroke(pm, &a, col([176, 112, 30], 0.7), 0.8, ts);
                    render::stroke(pm, &b, col([176, 112, 30], 0.7), 0.8, ts);
                }
            }
            for k in [-1.0f32, -0.45, 0.0, 0.45, 1.0] {
                leaf(pm, ts, (cx, cy - ry * 0.7), k * 0.75, ry * (0.8 - 0.15 * k.abs()), rx * 0.3, ink_brush([92, 168, 100], OUT));
            }
        }
        PlantKind::GrapeVine => {
            let grape = ink_brush(mix(UNRIPE, PURPLE, ripe), [70, 34, 90]);
            for (i, (sx, sy)) in [(0.0f32, 0.1f32), (-0.5, -0.45), (0.5, -0.45), (-0.25, 0.4), (0.25, 0.4), (0.0, 0.75), (-0.0, -0.8), (-0.75, -0.0), (0.75, 0.0)].into_iter().enumerate() {
                let r = rx * 0.34;
                ellipse_at(pm, ts, (cx + sx * rx, cy + sy * ry), (r, r), 0.0, Some(grape), if i % 2 == 0 { grape.fill } else { col(mix(UNRIPE, [146, 86, 176], ripe), 1.0) });
            }
            ellipse_at(pm, ts, (cx - rx * 0.1, cy - ry * 0.05), (rx * 0.1, ry * 0.07), -0.5, None, col(WHITE, 0.6));
            leaf(pm, ts, (cx, cy - ry * 0.9), 0.0, rx * 0.8, rx * 0.5, ink_brush(LEAF, OUT));
        }
        PlantKind::CoconutPalm => {
            ellipse_at(pm, ts, f.c, (rx, ry), 0.0, Some(ink_brush([84, 56, 34], [84, 56, 34])), col(mix([120, 170, 80], [150, 104, 62], ripe), 1.0));
            ellipse_at(pm, ts, (cx - rx * 0.25, cy - ry * 0.3), (rx * 0.5, ry * 0.4), -0.4, None, col(WHITE, 0.18));
            for (sx, sy) in [(-0.3f32, 0.1f32), (0.3, 0.1), (0.0, 0.5)] {
                ellipse_at(pm, ts, (cx + sx * rx, cy + sy * ry), (rx * 0.13, ry * 0.13), 0.0, None, col([54, 34, 22], 1.0));
            }
        }
        PlantKind::BonsaiPine => {
            ellipse_at(pm, ts, f.c, (rx * 0.85, ry), 0.0, Some(ink_brush([96, 62, 36], [96, 62, 36])), col([168, 120, 74], 1.0));
            for k in 0..4 {
                for j in -1..=1 {
                    let y = cy - ry * 0.7 + k as f32 * ry * 0.45;
                    let x = cx + j as f32 * rx * 0.5 + if k % 2 == 0 { 0.0 } else { rx * 0.25 };
                    polygon(pm, ts, &[(x, y - ry * 0.18), (x + rx * 0.3, y + ry * 0.08), (x, y + ry * 0.3), (x - rx * 0.3, y + ry * 0.08)], col([128, 84, 48], 0.9), Some(col([84, 54, 32], 0.8)));
                }
            }
        }
        PlantKind::MoneyTree => {
            ellipse_at(pm, ts, f.c, (rx, ry), 0.0, Some(ink_brush(GOLD_INK, GOLD_INK)), col(mix([220, 200, 120], GOLD, ripe), 1.0));
            ellipse_at(pm, ts, f.c, (rx * 0.78, ry * 0.78), 0.0, None, col([255, 226, 110], 1.0));
            ellipse_at(pm, ts, f.c, (rx * 0.3, ry * 0.3), 0.0, Some(ink_brush(GOLD_INK, GOLD_INK)), col(GOLD_INK, 1.0));
            ellipse_at(pm, ts, (cx - rx * 0.45, cy - ry * 0.45), (rx * 0.2, ry * 0.12), -0.7, None, col(WHITE, 0.7));
        }
        PlantKind::Mushroom => toadstool(pm, ts, (cx, cy + ry), (rx, ry * 1.75), (1.0, 1.0), mix([200, 180, 90], [236, 70, 70], ripe), 0.0),
        PlantKind::FourLeafClover => clover_leaf(pm, ts, (cx, cy), 0.785, rx * 0.95, ink_brush(mix([150, 214, 100], [70, 176, 90], ripe), OUT)),
        PlantKind::CrystalPlant => {
            let top = (cx, cy - ry);
            let (left, right) = ((cx - rx, cy - ry * 0.25), (cx + rx, cy - ry * 0.25));
            let bottom = (cx, cy + ry);
            let ink = col([60, 86, 150], 1.0);
            polygon(pm, ts, &[top, left, bottom], col([110, 170, 236], 1.0), Some(ink));
            polygon(pm, ts, &[top, right, bottom], col([170, 150, 244], 1.0), Some(ink));
            polygon(pm, ts, &[top, left, (cx, cy - ry * 0.25), right], col([196, 240, 255], 0.92), Some(ink));
            star(pm, ts, (cx - rx * 0.1, cy - ry * 0.55), rx * 0.3, col(WHITE, 0.9));
        }
        _ => {}
    }
}

// --- Interaction effects: falling petals, aphids, visitors and weeds.

fn petal_tone(kind: PlantKind) -> [u8; 3] {
    match kind {
        PlantKind::PeachBlossom | PlantKind::Rose | PlantKind::Lotus | PlantKind::Apple => PINK,
        PlantKind::Orange | PlantKind::Strawberry | PlantKind::Chili | PlantKind::Mango | PlantKind::FourLeafClover => WHITE,
        PlantKind::Sunflower | PlantKind::Tomato | PlantKind::Watermelon | PlantKind::MoneyTree => YELLOW,
        PlantKind::CrystalPlant => SKY,
        _ => LEAF,
    }
}

fn draw_fx(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, fx: &crate::garden_play::GardenFx) {
    let finite = |p: PointF| p.x.is_finite() && p.y.is_finite();
    if let Some(s) = fx.falling.filter(|s| s.is_finite() && *s >= 0.0) {
        let top = plant_top(gr.kind, gr.g);
        let tone = if gr.rare == RareVariant::Rainbow { None } else { Some(petal_tone(gr.kind)) };
        for i in 0..6usize {
            let x0 = -22.0 + 9.0 * i as f32 + 6.0 * hash01(i, 3);
            let y0 = SOIL.1 - top * (0.45 + 0.45 * hash01(i, 4));
            let y = (y0 + s * (22.0 + 12.0 * hash01(i, 5))).min(SOIL.1 - 3.0);
            let alpha = clamp01(1.0 - s / 1.6);
            let rgb = tone.unwrap_or_else(|| rainbow(i as f32 / 6.0));
            ellipse_at(pm, ts, (x0 + (s * 5.0 + i as f32).sin() * 5.0, y), (1.6, 2.6), s * 4.0 + i as f32, None, col(rgb, alpha));
        }
    }
    for pest in fx.pests.iter().flatten().filter(|p| finite(p.at)) {
        let (side, fly) = (if pest.at.x < 0.0 { -1.0 } else { 1.0 }, pest.flicked.filter(|f| f.is_finite()).unwrap_or(0.0));
        let at = (pest.at.x + side * fly * 55.0, pest.at.y - fly * 40.0 + fly * fly * 70.0);
        let alpha = clamp01(1.0 - fly / 0.8);
        let body = Brush { fill: col([142, 214, 96], alpha), ink: col([52, 110, 50], alpha) };
        let wiggle = (gr.t * 5.0 + pest.at.x).sin() * 0.4;
        for k in [-1.0f32, 0.0, 1.0] {
            if let Some(leg) = segment((at.0 + k * 1.4, at.1 + 1.2), (at.0 + k * 2.6, at.1 + 3.4 + wiggle * k)) {
                render::stroke(pm, &leg, col([52, 110, 50], alpha), 0.6, ts);
            }
        }
        ellipse_at(pm, ts, at, (3.0, 2.2), fly * 6.0, Some(body), body.fill);
        ellipse_at(pm, ts, (at.0 + 1.6, at.1 - 0.6), (0.6, 0.6), 0.0, None, col([30, 40, 30], alpha));
        ellipse_at(pm, ts, (at.0 - 1.0, at.1 + 0.4), (0.5, 0.5), 0.0, None, col([30, 40, 30], alpha));
    }
    for friend in fx.friends.iter().flatten().filter(|f| finite(f.at) && f.t.is_finite()) {
        let alpha = smooth(clamp01(friend.t / 0.4)) * smooth(clamp01((FRIEND_STAY_S - friend.t) / 0.5));
        let (x, y) = (friend.at.x, friend.at.y);
        match friend.kind {
            crate::garden_play::Friend::Bee => {
                let at = (x + (friend.t * 3.0).cos() * 6.0, y + (friend.t * 4.2).sin() * 3.0);
                let flap = 0.5 + 0.5 * (friend.t * 40.0).sin().abs();
                ellipse_at(pm, ts, (at.0 - 1.5, at.1 - 3.0), (2.0 * flap, 3.4), -0.5, None, col([226, 244, 255], 0.8 * alpha));
                ellipse_at(pm, ts, (at.0 + 1.5, at.1 - 3.0), (2.0 * flap, 3.4), 0.5, None, col([226, 244, 255], 0.8 * alpha));
                let body = Brush { fill: col(YELLOW, alpha), ink: col([90, 60, 20], alpha) };
                ellipse_at(pm, ts, at, (4.4, 3.2), 0.0, Some(body), body.fill);
                for dx in [-1.2f32, 1.0] {
                    if let Some(stripe) = segment((at.0 + dx, at.1 - 2.6), (at.0 + dx, at.1 + 2.6)) {
                        render::stroke(pm, &stripe, col([60, 40, 20], alpha), 1.1, ts);
                    }
                }
                ellipse_at(pm, ts, (at.0 + 3.8, at.1), (0.7, 0.7), 0.0, None, col([30, 20, 20], alpha));
            }
            crate::garden_play::Friend::Ladybug => {
                let at = (x + (friend.t * 0.8).sin() * 3.0, y);
                let shell = Brush { fill: col([226, 52, 48], alpha), ink: col([100, 24, 24], alpha) };
                ellipse_at(pm, ts, (at.0 + 3.2, at.1 - 0.3), (1.8, 1.6), 0.0, None, col([36, 30, 30], alpha));
                ellipse_at(pm, ts, at, (3.6, 3.0), 0.0, Some(shell), shell.fill);
                if let Some(mid) = segment((at.0, at.1 - 3.0), (at.0, at.1 + 3.0)) {
                    render::stroke(pm, &mid, col([60, 20, 20], alpha), 0.6, ts);
                }
                for (dx, dy) in [(-1.6f32, -1.0f32), (1.4, -1.2), (-1.4, 1.2), (1.5, 1.1)] {
                    ellipse_at(pm, ts, (at.0 + dx, at.1 + dy), (0.6, 0.6), 0.0, None, col([36, 30, 30], alpha));
                }
            }
            crate::garden_play::Friend::Snail => {
                let at = (x + friend.t * 1.5, y);
                let body = Brush { fill: col([236, 214, 170], alpha), ink: col([140, 110, 70], alpha) };
                ellipse_at(pm, ts, (at.0, at.1 + 1.6), (6.0, 1.9), 0.0, Some(body), body.fill);
                ellipse_at(pm, ts, (at.0 + 5.4, at.1 - 0.4), (1.7, 2.2), -0.2, Some(body), body.fill);
                let shell = Brush { fill: col([196, 140, 90], alpha), ink: col([110, 70, 40], alpha) };
                ellipse_at(pm, ts, (at.0 - 1.0, at.1 - 1.8), (4.0, 4.0), 0.0, Some(shell), shell.fill);
                ellipse_at(pm, ts, (at.0 - 1.0, at.1 - 1.8), (2.0, 2.0), 0.0, Some(Brush { fill: shell.fill, ink: shell.ink }), col([226, 176, 120], alpha));
            }
        }
    }
    for weed in fx.weeds.iter().flatten().filter(|w| finite(w.at) && w.pull.is_finite()) {
        let pull = clamp01(weed.pull);
        let alpha = if pull > 0.9 { (1.0 - pull) / 0.1 } else { 1.0 };
        let (x, y) = (weed.at.x, weed.at.y - pull * 9.0);
        let brush = Brush { fill: col([88, 150, 60], alpha), ink: col([44, 90, 40], alpha) };
        for (a, l) in [(-0.7f32, 6.5f32), (0.0, 9.0), (0.65, 7.0)] {
            leaf(pm, ts, (x, y), a * (1.0 + pull * 0.4) + (gr.t * 3.0 + x).sin() * 0.05, l, 2.0, brush);
        }
        if pull > 0.1 {
            for dx in [-1.5f32, 0.0, 1.5] {
                if let Some(root) = segment((x, y), (x + dx * (1.0 + pull), y + 4.0 * pull)) {
                    render::stroke(pm, &root, col(WOOD_INK, alpha), 0.7, ts);
                }
            }
        }
    }
}

// --- Tomato: a staked vine with feathery leaves, yellow star flowers and red tomatoes hanging in a row.

const TOMATO_FRUIT_AT: [(f32, f32); 3] = [(0.5, -1.0), (0.68, 1.0), (0.86, -1.0)];

fn tomato_stem(gr: &Grow) -> Curve {
    stem_to(gr, SOIL, 8.0 * gr.ease(0.1, 1.0) + 28.0 * gr.ramp(1.0, 3.0) + 44.0 * gr.ramp(3.0, 5.0), 3.0, 80.0, 8.0)
}

fn tomato_fruits(gr: &Grow) -> [Option<Fruit>; 3] {
    let (f, stem) = (gr.ease(5.0, 6.0), tomato_stem(gr));
    std::array::from_fn(|i| {
        let (u, side) = TOMATO_FRUIT_AT[i];
        let at = stem.at(u + gr.jit(i + 30, 0.04));
        fruit_at((at.0 + side * 9.0, at.1 + 7.0 + gr.droop * 3.0), 6.8 * f, 6.8 * f)
    })
}

fn draw_tomato(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let stem = tomato_stem(gr);
    let stake_x = SOIL.0 + 8.0;
    if gr.g > 0.8 {
        stalk(pm, ts, segment((stake_x, SOIL.1 + 2.0), (stake_x, SOIL.1 + 2.0 - 88.0 * gr.ease(0.8, 2.2))), 2.6, wood_brush());
    }
    stalk(pm, ts, stem.path_to(1.0), (1.8 + 1.2 * gr.ramp(1.0, 4.0)) * taper(stem.chord()), stem_brush(gr));
    let tie = gr.ease(1.2, 2.0);
    for u in [0.3f32, 0.55, 0.8] {
        let p = stem.at(u);
        if let Some(twine) = segment(p, (stake_x, p.1 - 2.0)) {
            render::stroke(pm, &twine, col(WOOD_INK, tie), 0.9, ts);
        }
    }
    let brush = gr.leaf(LEAF);
    for (i, &(u, side, thr)) in [(0.3f32, -1.0f32, 1.0f32), (0.45, 1.0, 1.5), (0.6, -1.0, 2.1), (0.75, 1.0, 2.7), (0.9, -1.0, 3.3)].iter().enumerate() {
        if gr.keeps(i + 60) {
            compound_leaf(pm, ts, stem.at(u), side * (1.15 + 0.4 * gr.droop) + gr.jitter(i as f32), 18.0 * gr.ease(thr, thr + 1.1), 2, brush);
        }
    }
    draw_seedling(pm, ts, gr, stem.b, 2.2);
    let bloom = gr.bloom((3.6, 4.4), (4.4, 5.2), (5.3, 5.9));
    for (u, side) in [(0.58f32, 1.0f32), (0.74, -1.0), (0.9, 1.0)] {
        let at = stem.at(u);
        blossom(pm, gr.swing(ts), (at.0 + side * 6.0, at.1 - 3.0), 5.2, bloom, (YELLOW, AMBER), 5);
    }
    let ripe = gr.ramp(5.4, 6.0);
    for (i, f) in tomato_fruits(gr).iter().enumerate() {
        let Some(f) = f else { continue };
        string(pm, ts, stem.at(TOMATO_FRUIT_AT[i].0), (f.c.0, f.c.1 - f.ry * 0.8));
        draw_fruit_as(pm, gr.swing(ts), PlantKind::Tomato, f, ripe, gr.rare == RareVariant::Golden);
    }
}

// --- Chili: a small bush that forks into slim branches, dark narrow leaves, white flowers and red peppers hanging down.

const CHILI_BRANCHES: [(f32, f32, f32, f32); 4] = [(0.45, -0.85, 22.0, 1.4), (0.55, 0.9, 22.0, 1.8), (0.8, -0.5, 20.0, 2.4), (0.85, 0.55, 20.0, 2.8)];

fn chili_stem(gr: &Grow) -> Curve {
    stem_to(gr, SOIL, 10.0 * gr.ease(0.1, 1.0) + 18.0 * gr.ramp(1.0, 3.0) + 14.0 * gr.ramp(3.0, 5.0), 2.0, 40.0, 6.0)
}

fn chili_branch(gr: &Grow, stem: &Curve, i: usize) -> Curve {
    let (u, a, len, thr) = CHILI_BRANCHES[i];
    let (from, k) = (stem.at(u), gr.ease(thr, thr + 1.6));
    let a = a + a.signum() * gr.droop * 0.35 + gr.jit(i + 40, 0.12);
    Curve { a: from, c: toward(from, a * 0.35, len * 0.55 * k), b: toward(from, a, len * k) }
}

fn chili_fruits(gr: &Grow) -> [Option<Fruit>; 4] {
    let (f, stem) = (gr.ease(5.0, 6.0), chili_stem(gr));
    std::array::from_fn(|i| {
        let end = chili_branch(gr, &stem, i).b;
        fruit_at((end.0, end.1 + 10.0 * f + 1.0), 4.8 * f, 10.0 * f)
    })
}

fn draw_chili(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let stem = chili_stem(gr);
    let brush = gr.leaf(LEAF_DEEP);
    stalk(pm, ts, stem.path_to(1.0), (2.0 + 1.0 * gr.ramp(1.0, 4.0)) * taper(stem.chord()), stem_brush(gr));
    let branches: Vec<Curve> = (0..CHILI_BRANCHES.len()).map(|i| chili_branch(gr, &stem, i)).collect();
    for (i, branch) in branches.iter().enumerate() {
        stalk(pm, ts, branch.path_to(1.0), 1.5 * taper(branch.chord()), stem_brush(gr));
        for (j, u) in [0.55f32, 0.9].into_iter().enumerate() {
            if gr.keeps(i * 2 + j + 70) {
                let size = 11.0 * gr.ease(CHILI_BRANCHES[i].3 + 0.4, CHILI_BRANCHES[i].3 + 1.6);
                let side = if j == 0 { -1.0 } else { 1.0 };
                leaf(pm, ts, branch.at(u), branch.angle_at(u) + side * 0.9 + gr.jitter(i as f32), size, size * 0.2, brush);
            }
        }
    }
    for (i, thr) in [1.2f32, 2.0, 2.6].into_iter().enumerate() {
        let size = 10.0 * gr.ease(thr, thr + 1.2);
        leaf(pm, ts, stem.at(0.3 + 0.2 * i as f32), if i % 2 == 0 { -1.1 } else { 1.1 } + gr.jitter(i as f32 + 5.0), size, size * 0.22, brush);
    }
    leaf(pm, ts, stem.b, 0.0 + gr.jitter(8.0), 12.0 * gr.ease(2.0, 3.2), 3.0, brush);
    draw_seedling(pm, ts, gr, stem.b, 2.0);
    let bloom = gr.bloom((3.5, 4.3), (4.3, 5.0), (5.2, 5.8));
    let ripe = gr.ramp(5.4, 6.0);
    for (i, f) in chili_fruits(gr).iter().enumerate() {
        blossom(pm, gr.swing(ts), add(branches[i].b, (0.0, -1.0)), 4.2, bloom, (WHITE, YELLOW), 5);
        if let Some(f) = f {
            string(pm, ts, branches[i].b, (f.c.0 - f.rx * 0.7, f.c.1 - f.ry));
            draw_fruit_as(pm, gr.swing(ts), PlantKind::Chili, f, ripe, gr.rare == RareVariant::Golden);
        }
    }
}

// --- Rose: one thorny stem with three-leaflet leaves and a big layered bloom on top.

fn rose_stem(gr: &Grow) -> Curve {
    stem_to(gr, SOIL, 8.0 * gr.ease(0.1, 1.0) + 30.0 * gr.ramp(1.0, 3.0) + 32.0 * gr.ramp(3.0, 5.0), 3.0, 70.0, 7.0)
}

/// Center, radius and openness of the bloom on top of the stem.
fn rose_bloom(gr: &Grow) -> ((f32, f32), f32, f32) {
    let r = 5.5 * gr.ease(3.2, 4.2) + 3.0 * gr.ease(4.4, 5.2) + 3.8 * gr.ease(5.0, 6.0);
    let tip = rose_stem(gr).b;
    ((tip.0, tip.1 - r * 0.55), r, gr.ease(4.3, 5.2))
}

fn rose_fruit(gr: &Grow) -> Option<Fruit> {
    let (c, r, _) = rose_bloom(gr);
    (gr.ease(5.0, 6.0) > 0.0).then_some(Fruit { c, rx: r, ry: r })
}

fn draw_rose(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let stem = rose_stem(gr);
    stalk(pm, ts, stem.path_to(1.0), (2.0 + 1.2 * gr.ramp(1.0, 4.0)) * taper(stem.chord()), stem_brush(gr));
    let thorn = gr.ease(2.0, 3.0);
    for (i, u) in [0.22f32, 0.4, 0.58, 0.76].into_iter().enumerate() {
        let (p, side) = (stem.at(u), if i % 2 == 0 { 1.0 } else { -1.0 });
        polygon(pm, ts, &[(p.0, p.1), (p.0 + side * 3.6 * thorn, p.1 - 1.0 * thorn), (p.0, p.1 - 2.6 * thorn)], col(WOOD_INK, 1.0), None);
    }
    let brush = gr.leaf(LEAF);
    for (i, &(u, side, thr)) in [(0.35f32, -1.0f32, 1.2f32), (0.5, 1.0, 1.7), (0.65, -1.0, 2.3), (0.8, 1.0, 2.9)].iter().enumerate() {
        if gr.keeps(i + 80) {
            compound_leaf(pm, ts, stem.at(u), side * (1.05 + 0.45 * gr.droop) + gr.jitter(i as f32), 15.0 * gr.ease(thr, thr + 1.0), 1, brush);
        }
    }
    draw_seedling(pm, ts, gr, stem.b, 2.4);
    let k = gr.ease(3.4, 4.4);
    let from = stem.at(0.55);
    let side_stem = Curve { a: from, c: (from.0 + 9.0, from.1 - 2.0), b: (from.0 + 12.0 + gr.sway * 0.3, from.1 - 15.0) };
    stalk(pm, ts, side_stem.path_to(k), 1.3 * taper(k * 20.0), stem_brush(gr));
    rose_head(pm, gr.swing(ts), side_stem.at(k), 3.4 * k, 0.0);
    let (c, r, open) = rose_bloom(gr);
    match rose_fruit(gr).filter(|_| gr.rare == RareVariant::Golden) {
        Some(f) => draw_fruit_as(pm, gr.swing(ts), PlantKind::Rose, &f, 1.0, true),
        None => rose_head(pm, gr.swing(ts), c, r, open),
    }
    if gr.rare == RareVariant::Rainbow && r > 0.5 {
        ellipse_at(pm, gr.swing(ts), c, (r * 0.8, r * 0.72), 0.0, None, col(rainbow(gr.t * 0.25), 0.4 * open));
    }
}

// --- Apple: a broad flat-topped tree on a forked trunk, pink-white blossom and red apples.

const APPLE_BLOBS: [(f32, f32, f32, f32); 5] = [(0.0, 0.0, 1.0, 0.7), (-0.8, 0.2, 0.62, 0.52), (0.8, 0.2, 0.62, 0.52), (-0.45, -0.45, 0.6, 0.5), (0.45, -0.45, 0.6, 0.5)];
const APPLE_SPOTS: [(f32, f32); 3] = [(-0.55, 0.42), (0.5, 0.36), (0.02, 0.55)];

fn apple_trunk(gr: &Grow) -> Curve {
    stem_to(gr, SOIL, 6.0 * gr.ease(0.1, 1.0) + 22.0 * gr.ramp(1.0, 3.0) + 10.0 * gr.ramp(3.0, 5.0), 2.0, 40.0, 5.0)
}

/// Canopy center and size factor.
fn apple_canopy(gr: &Grow) -> ((f32, f32), f32) {
    let tip = apple_trunk(gr).b;
    let r = 24.0 * gr.ease(1.8, 3.6) + 7.0 * gr.ramp(3.6, 5.0);
    ((tip.0 + gr.sway * 0.4, tip.1 - r * 0.4 + gr.droop * 3.0), r)
}

fn apple_fruits(gr: &Grow) -> [Option<Fruit>; 3] {
    let (f, (c, r)) = (gr.ease(5.0, 6.0), apple_canopy(gr));
    std::array::from_fn(|i| {
        let (sx, sy) = APPLE_SPOTS[i];
        fruit_at((c.0 + (sx + gr.jit(i + 50, 0.1)) * r, c.1 + sy * r + gr.droop * 2.0), 7.8 * f, 7.8 * f)
    })
}

fn draw_apple(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let trunk = apple_trunk(gr);
    let wood = gr.ramp(1.4, 3.0);
    let bark = Brush { fill: col(mix(mix(STEM, WILT, 0.4 * gr.droop), BARK, wood), 1.0), ink: col(mix(OUT, WOOD_INK, wood), 1.0) };
    stalk(pm, ts, trunk.path_to(1.0), (2.4 + 3.6 * gr.ramp(1.5, 4.5)) * taper(trunk.chord()), bark);
    let k = gr.ease(2.2, 3.6);
    for side in [-1.0f32, 1.0] {
        let tip = trunk.b;
        let fork = Curve { a: tip, c: (tip.0 + side * 6.0 * k, tip.1 - 6.0 * k), b: (tip.0 + side * 22.0 * k, tip.1 - 16.0 * k) };
        stalk(pm, ts, fork.path_to(1.0), 2.4 * k, bark);
    }
    draw_seedling(pm, ts, gr, trunk.b, 2.2);
    let (c, r) = apple_canopy(gr);
    let look = Foliage { rgb: [96, 170, 70], len: 0.3, wid: 0.62, salt: 2 };
    canopy(pm, ts, gr, c, (r, r), &APPLE_BLOBS, look, Some((trunk.b, bark, 1.8 * gr.ramp(2.6, 4.2))));
    let bloom = gr.bloom((3.6, 4.4), (4.4, 5.1), (5.2, 5.8));
    for &(sx, sy) in BLOSSOM_SPOTS.iter().enumerate().filter(|(i, _)| gr.keeps(i + 90)).map(|(_, spot)| spot) {
        blossom(pm, gr.swing(ts), (c.0 + sx * r * 1.3, c.1 + sy * r * 0.8), 4.6, bloom, (WHITE, PINK), 5);
    }
    let ripe = gr.ramp(5.4, 6.0);
    for f in apple_fruits(gr).iter().rev().flatten() {
        draw_fruit_as(pm, gr.swing(ts), PlantKind::Apple, f, ripe, gr.rare == RareVariant::Golden);
    }
}

// --- Bamboo: three jointed canes with leaf tufts at the nodes, and a pale shoot pushing up beside them.

const BAMBOO_CULMS: [(f32, f32, f32, f32); 3] = [(-10.0, 0.8, 1.0, -3.0), (2.0, 1.0, 0.1, 2.0), (14.0, 0.88, 1.5, 3.0)];

fn bamboo_culm(gr: &Grow, i: usize) -> Curve {
    let (x, hf, thr, bend) = BAMBOO_CULMS[i];
    let h = (hf + gr.jit(i + 110, 0.06)) * (6.0 * gr.ease(thr, thr + 0.9) + 36.0 * gr.ramp(thr + 0.9, 3.0) + 60.0 * gr.ramp(3.0, 5.0));
    stem_to(gr, (SOIL.0 + x, SOIL.1), h, bend, 70.0, 5.0)
}

fn bamboo_fruit(gr: &Grow) -> Option<Fruit> {
    let f = gr.ease(5.0, 6.0);
    fruit_at((23.0 + gr.jit(120, 2.0), SOIL.1 - 1.0 - 11.0 * f), 6.5 * f, 11.0 * f)
}

fn draw_bamboo(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let brush = gr.leaf(LEAF_DEEP);
    let cane = Brush { fill: col(mix(gr.sheen([150, 204, 92], 0.35, 0.3), WILT, 0.4 * gr.droop), 1.0), ink: col([70, 112, 50], 1.0) };
    for i in 0..BAMBOO_CULMS.len() {
        let culm = bamboo_culm(gr, i);
        let w = 3.6 * taper(culm.chord());
        stalk(pm, ts, culm.path_to(1.0), w, cane);
        for k in 1..=6usize {
            let p = culm.at(k as f32 / 7.0);
            if let Some(ring) = segment((p.0 - w * 0.75, p.1), (p.0 + w * 0.75, p.1)) {
                render::stroke(pm, &ring, col([70, 112, 50], 0.9), 1.0, ts);
            }
            let thr = 2.0 + 0.25 * k as f32;
            if k >= 3 && gr.keeps(i * 6 + k + 130) {
                let size = 12.0 * gr.ease(thr, thr + 1.2);
                let side = if (i + k) % 2 == 0 { -1.0 } else { 1.0 };
                leaf(pm, ts, p, side * (1.15 + 0.3 * gr.droop) + gr.jitter(k as f32), size, size * 0.18, brush);
                leaf(pm, ts, p, side * 0.55 + gr.jitter(k as f32 + 3.0), size * 0.8, size * 0.15, brush);
            }
        }
        let size = 13.0 * gr.ease(2.6, 3.8);
        for a in [-0.7f32, 0.0, 0.7] {
            leaf(pm, ts, culm.b, a + gr.jitter(a + i as f32), size, size * 0.17, brush);
        }
    }
    let bloom = gr.bloom((3.8, 4.5), (4.5, 5.2), (5.4, 6.0));
    for (i, u) in [0.97f32, 0.88].into_iter().enumerate() {
        let at = bamboo_culm(gr, 1).at(u);
        blossom(pm, gr.swing(ts), (at.0 + 3.0 - 6.0 * i as f32, at.1 + 1.0), 3.8, bloom, ([214, 226, 126], [236, 196, 84]), 5);
    }
    if let Some(f) = bamboo_fruit(gr) {
        draw_fruit_as(pm, ts, PlantKind::Bamboo, &f, gr.ramp(5.4, 6.0), gr.rare == RareVariant::Golden);
    }
}

// --- Peach blossom: a bare, zigzag tree whose twigs burst into pink blossom, then little peaches.

const PEACH_BRANCHES: [(f32, f32, f32, f32); 3] = [(0.5, -0.95, 26.0, 1.8), (0.72, 1.0, 26.0, 2.2), (1.0, -0.2, 24.0, 2.6)];

fn peach_trunk(gr: &Grow) -> Curve {
    stem_to(gr, SOIL, 8.0 * gr.ease(0.1, 1.0) + 24.0 * gr.ramp(1.0, 3.0) + 16.0 * gr.ramp(3.0, 5.0), 5.0, 48.0, 5.0)
}

fn peach_branch(gr: &Grow, trunk: &Curve, i: usize) -> Curve {
    let (u, a, len, thr) = PEACH_BRANCHES[i];
    let (from, k) = (trunk.at(u), gr.ease(thr, thr + 1.6));
    let a = a + gr.jit(i + 140, 0.15);
    Curve { a: from, c: toward(from, a * 0.3, len * 0.6 * k), b: toward(from, a, len * k) }
}

fn peach_twig(gr: &Grow, branch: &Curve, i: usize) -> Curve {
    let from = branch.at(0.62);
    let a = PEACH_BRANCHES[i].1 * 0.3 - PEACH_BRANCHES[i].1.signum() * 0.5;
    let k = gr.ease(PEACH_BRANCHES[i].3 + 0.6, PEACH_BRANCHES[i].3 + 2.0);
    Curve { a: from, c: toward(from, a * 0.5, 7.0 * k), b: toward(from, a, 15.0 * k) }
}

fn peach_fruits(gr: &Grow) -> [Option<Fruit>; 2] {
    let (f, trunk) = (gr.ease(5.0, 6.0), peach_trunk(gr));
    std::array::from_fn(|i| {
        let end = peach_branch(gr, &trunk, i).b;
        fruit_at((end.0, end.1 + 8.0 * f), 6.6 * f, 6.6 * f)
    })
}

fn draw_peach(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let trunk = peach_trunk(gr);
    let bark = Brush { fill: col(mix(BARK, WILT, 0.2 * gr.droop), 1.0), ink: col(WOOD_INK, 1.0) };
    stalk(pm, ts, trunk.path_to(1.0), (2.2 + 2.6 * gr.ramp(1.5, 4.5)) * taper(trunk.chord()), bark);
    let mut spots = Vec::new();
    for i in 0..PEACH_BRANCHES.len() {
        let branch = peach_branch(gr, &trunk, i);
        let twig = peach_twig(gr, &branch, i);
        stalk(pm, ts, branch.path_to(1.0), 2.0 * taper(branch.chord()), bark);
        stalk(pm, ts, twig.path_to(1.0), 1.4 * taper(twig.chord()), bark);
        spots.extend([branch.b, twig.b, branch.at(0.35)]);
    }
    draw_seedling(pm, ts, gr, trunk.b, 2.2);
    let leaf_k = gr.ease(4.6, 5.6);
    let brush = gr.leaf(LEAF);
    for (i, p) in spots.iter().enumerate().filter(|(i, _)| i % 3 != 2) {
        leaf(pm, ts, *p, if i % 2 == 0 { 0.9 } else { -0.9 }, 9.0 * leaf_k, 2.6, brush);
    }
    let bloom = gr.bloom((3.4, 4.3), (4.3, 5.1), (5.2, 5.9));
    for p in spots.iter().enumerate().filter(|(i, _)| gr.keeps(i + 150)).map(|(_, spot)| spot) {
        blossom(pm, gr.swing(ts), add(*p, (0.0, -1.0)), 5.2, bloom, (PINK, [255, 226, 120]), 5);
    }
    let ripe = gr.ramp(5.4, 6.0);
    for f in peach_fruits(gr).iter().flatten() {
        draw_fruit_as(pm, gr.swing(ts), PlantKind::PeachBlossom, f, ripe, gr.rare == RareVariant::Golden);
    }
}

// --- Lotus: flat pads on the water, two umbrella leaves on stalks and one tall pink flower that ends as a seed pod.

const LOTUS_PADS: [(f32, f32, f32, f32, f32); 3] = [(-19.0, -49.5, 15.0, 4.4, 0.8), (21.0, -49.0, 13.0, 4.0, 1.2), (2.0, -45.5, 11.0, 3.4, 1.6)];
/// Umbrella leaves: stalk base x, end offset (dx, dy), pad half width, growth threshold.
const LOTUS_UMBRELLAS: [(f32, f32, f32, f32, f32); 2] = [(-13.0, -11.0, -24.0, 14.0, 1.6), (14.0, 12.0, -32.0, 12.0, 2.2)];

fn lotus_stem(gr: &Grow) -> Curve {
    let h = 14.0 * gr.ease(0.5, 2.0) + 52.0 * gr.ramp(2.0, 4.5);
    Curve { a: (3.0, SOIL.1), c: (-1.0, SOIL.1 - h * 0.5), b: (3.0 + gr.sway * h / 66.0 * 1.2, SOIL.1 - h * (1.0 - 0.08 * gr.droop)) }
}

fn lotus_fruit(gr: &Grow) -> Option<Fruit> {
    let f = gr.ease(5.0, 6.0);
    let tip = lotus_stem(gr).b;
    fruit_at((tip.0, tip.1 - 4.0 * f), 8.0 * f, 6.2 * f)
}

fn lotus_pad(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), rx: f32, ry: f32, tilt: f32, brush: Brush) {
    if rx < 0.3 {
        return;
    }
    ellipse_at(pm, ts, c, (rx, ry), tilt, Some(brush), brush.fill);
    ellipse_at(pm, ts, (c.0, c.1 - ry * 0.12), (rx * 0.7, ry * 0.6), tilt, None, col(mix([114, 196, 80], WHITE, 0.15), 0.45));
    for k in 0..6 {
        let a = k as f32 * TAU / 6.0;
        if let Some(vein) = segment(c, (c.0 + a.cos() * rx * 0.85, c.1 + a.sin() * ry * 0.85)) {
            render::stroke(pm, &vein, col(OUT, 0.4), 0.7, ts);
        }
    }
}

fn draw_lotus(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let deep = gr.leaf(LEAF_DEEP);
    for (i, &(x, y, rx, ry, thr)) in LOTUS_PADS.iter().enumerate() {
        let k = gr.ease(thr, thr + 1.2);
        lotus_pad(pm, ts, (x + gr.jit(i + 160, 3.0), y), rx * k, ry * k, 0.0, deep);
    }
    let stem = lotus_stem(gr);
    stalk(pm, ts, stem.path_to(1.0), 2.4 * taper(stem.chord()), stem_brush(gr));
    for (i, &(x0, dx, dy, rx, thr)) in LOTUS_UMBRELLAS.iter().enumerate() {
        let k = gr.ease(thr, thr + 1.6);
        let end = (x0 + dx * k + gr.sway * 0.5, SOIL.1 + dy * k + gr.droop * 4.0);
        let sk = Curve { a: (x0, SOIL.1), c: (x0 + dx * 0.2, SOIL.1 + dy * 0.6 * k), b: end };
        stalk(pm, ts, sk.path_to(1.0), 1.7 * taper(sk.chord()), stem_brush(gr));
        lotus_pad(pm, ts, end, rx * k, rx * 0.34 * k, (if i == 0 { -0.12 } else { 0.1 }) + gr.jitter(i as f32) * 0.5, gr.leaf(LEAF));
    }
    draw_seedling(pm, ts, gr, stem.b, 1.6);
    let size = 12.0 * gr.ease(3.3, 4.2);
    let open = gr.ease(4.4, 5.2);
    let wilt = gr.ease(5.2, 6.0);
    if let Some(f) = lotus_fruit(gr) {
        draw_fruit_as(pm, gr.swing(ts), PlantKind::Lotus, &f, gr.ramp(5.4, 6.0), gr.rare == RareVariant::Golden);
    }
    lotus_head(pm, gr.swing(ts), add(stem.b, (0.0, -1.0)), size, open, 1.0 - wilt, gr.rare == RareVariant::Rainbow);
}

// --- Mango: a tall oval tree whose long leaves hang like a fringe, with golden mangoes on strings.

const MANGO_SPOTS: [(f32, f32); 3] = [(-0.45, 0.0), (0.1, 0.0), (0.55, 0.0)];

fn mango_trunk(gr: &Grow) -> Curve {
    stem_to(gr, SOIL, 8.0 * gr.ease(0.1, 1.0) + 24.0 * gr.ramp(1.0, 3.0) + 12.0 * gr.ramp(3.0, 5.0), 1.5, 56.0, 4.0)
}

/// Canopy center and half axes.
fn mango_canopy(gr: &Grow) -> ((f32, f32), f32, f32) {
    let tip = mango_trunk(gr).b;
    let rx = 18.0 * gr.ease(1.8, 3.6) + 4.0 * gr.ramp(3.6, 5.0);
    let ry = rx * 1.3;
    ((tip.0 + gr.sway * 0.4, tip.1 - ry * 0.6 + gr.droop * 3.0), rx, ry)
}

fn mango_fruits(gr: &Grow) -> [Option<Fruit>; 3] {
    let (f, (c, rx, ry)) = (gr.ease(5.0, 6.0), mango_canopy(gr));
    std::array::from_fn(|i| {
        let x = MANGO_SPOTS[i].0 + gr.jit(i + 170, 0.1);
        let bottom = c.1 + ry * (1.0 - x * x).max(0.0).sqrt();
        fruit_at((c.0 + x * rx, bottom + 9.0 + 7.0 * f + gr.droop * 2.0), 6.3 * f, 8.3 * f)
    })
}

fn draw_mango(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let trunk = mango_trunk(gr);
    let wood = gr.ramp(1.4, 3.0);
    let bark = Brush { fill: col(mix(mix(STEM, WILT, 0.4 * gr.droop), BARK, wood), 1.0), ink: col(mix(OUT, WOOD_INK, wood), 1.0) };
    stalk(pm, ts, trunk.path_to(1.0), (2.4 + 3.0 * gr.ramp(1.5, 4.5)) * taper(trunk.chord()), bark);
    draw_seedling(pm, ts, gr, trunk.b, 2.2);
    let (c, rx, ry) = mango_canopy(gr);
    if rx > 0.3 {
        let deep = gr.leaf(LEAF_DEEP);
        let lobes = [(0.0f32, 0.0f32, 1.0f32, 1.0f32), (-0.5, -0.45, 0.62, 0.55), (0.5, -0.4, 0.6, 0.55), (0.0, -0.75, 0.55, 0.45)];
        let look = Foliage { rgb: [70, 146, 66], len: 0.55, wid: 0.3, salt: 3 };
        canopy(pm, ts, gr, c, (rx, ry), &lobes, look, Some((trunk.b, bark, 1.8 * gr.ramp(2.6, 4.2))));
        for i in 0..9usize {
            if gr.keeps(i + 180) {
                let a = 1.9 + i as f32 * 0.33;
                let at = (c.0 + a.sin() * rx * 0.95, c.1 - a.cos() * ry * 0.95);
                leaf(pm, ts, at, PI + a.sin() * 0.3 + gr.jitter(i as f32), 13.0 * gr.ease(2.2, 3.6), 3.0, deep);
            }
        }
    }
    let bloom = gr.bloom((3.6, 4.4), (4.4, 5.1), (5.2, 5.8));
    for &(sx, sy) in BLOSSOM_SPOTS.iter() {
        blossom(pm, gr.swing(ts), (c.0 + sx * rx * 0.9, c.1 + sy * ry * 0.8 - ry * 0.1), 3.4, bloom, ([255, 232, 200], [255, 150, 110]), 5);
    }
    let ripe = gr.ramp(5.4, 6.0);
    for f in mango_fruits(gr).iter().flatten() {
        string(pm, ts, (f.c.0, f.c.1 - f.ry - 8.0), (f.c.0, f.c.1 - f.ry * 0.9));
        draw_fruit_as(pm, gr.swing(ts), PlantKind::Mango, f, ripe, gr.rare == RareVariant::Golden);
    }
}

// --- Pineapple: a spiky rosette with a fruit crowned in leaves rising from its heart.

const PINEAPPLE_LEAVES: [(f32, f32, f32); 9] =
    [(-1.45, 20.0, 1.0), (1.4, 21.0, 1.2), (-1.0, 26.0, 1.5), (1.0, 27.0, 1.8), (-0.55, 31.0, 2.1), (0.55, 32.0, 2.4), (0.0, 34.0, 2.7), (-0.25, 29.0, 3.0), (0.3, 28.0, 3.2)];

fn pineapple_heart(gr: &Grow, rise: f32) -> (f32, f32) {
    (gr.sway * 0.25, SOIL.1 - rise)
}

fn pineapple_fruit(gr: &Grow) -> Option<Fruit> {
    let f = gr.ease(5.0, 6.0);
    fruit_at(pineapple_heart(gr, 26.0 + 10.0 * f), 8.5 * f, 11.0 * f)
}

fn draw_pineapple(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    draw_seedling(pm, ts, gr, (SOIL.0, SOIL.1 - 6.0 * gr.ease(0.1, 1.0)), 3.0);
    let brush = gr.leaf([88, 166, 118]);
    for (i, &(a, len, thr)) in PINEAPPLE_LEAVES.iter().enumerate().filter(|(i, _)| gr.keeps(i + 190)) {
        let l = len * gr.ease(thr, thr + 1.3);
        let a = a + a.signum() * gr.droop * 0.4 + gr.jitter(i as f32) + gr.sway * 0.02;
        leaf(pm, ts, (SOIL.0, SOIL.1 + 1.0), a, l, 3.4, brush);
    }
    let rise = 26.0 + 10.0 * gr.ease(5.0, 6.0);
    let heart = pineapple_heart(gr, rise);
    let stalk_k = gr.ease(3.0, 4.0);
    stalk(pm, ts, segment((SOIL.0, SOIL.1), (heart.0, SOIL.1 - (rise - 6.0) * stalk_k)), 3.0, stem_brush(gr));
    let (bud, open, f) = (gr.ease(3.4, 4.4), gr.ease(4.4, 5.2), gr.ease(5.0, 6.0));
    if bud > 0.0 && f < 1.0 {
        let spike = mix(mix(LEAF_DEEP, [230, 70, 110], bud), [150, 70, 190], open);
        let a = 1.0 - f;
        ellipse_at(pm, gr.swing(ts), heart, (4.2 * bud, 6.5 * bud), 0.0, Some(Brush { fill: col(spike, a), ink: col(OUT, a) }), col(spike, a));
        for k in [-0.6f32, 0.0, 0.6] {
            leaf(pm, gr.swing(ts), (heart.0, heart.1 - 3.0 * bud), k, 6.0 * open, 1.8, Brush { fill: col([196, 110, 220], a), ink: col(OUT, a) });
        }
    }
    if let Some(fruit) = pineapple_fruit(gr) {
        draw_fruit_as(pm, gr.swing(ts), PlantKind::Pineapple, &fruit, gr.ramp(5.4, 6.0), gr.rare == RareVariant::Golden);
    }
}

// --- Grape vine: a trellis arch with a twining vine, lobed leaves and hanging purple bunches.

const TRELLIS_X: f32 = 28.0;
const TRELLIS_TOP: f32 = -80.0;

fn grape_vine_up(gr: &Grow) -> Curve {
    Curve { a: (-6.0, SOIL.1), c: (-30.0 + gr.sway * 0.3, SOIL.1 - 46.0), b: (-TRELLIS_X + 1.0, SOIL.1 + TRELLIS_TOP) }
}

fn grape_vine_over(gr: &Grow) -> Curve {
    let sag = gr.droop * 8.0;
    Curve { a: (-TRELLIS_X + 1.0, SOIL.1 + TRELLIS_TOP), c: (gr.sway * 0.4, SOIL.1 + TRELLIS_TOP - 22.0 + sag), b: (TRELLIS_X, SOIL.1 + TRELLIS_TOP + sag * 0.5) }
}

const GRAPE_AT: [f32; 3] = [0.25, 0.5, 0.75];

fn grape_fruits(gr: &Grow) -> [Option<Fruit>; 3] {
    let (f, over) = (gr.ease(5.0, 6.0), grape_vine_over(gr));
    std::array::from_fn(|i| {
        let at = over.at(GRAPE_AT[i] + gr.jit(i + 200, 0.04));
        fruit_at((at.0 + gr.sway * 0.3, at.1 + 10.0 + 10.0 * f + gr.droop * 3.0), 8.0 * f, 10.5 * f)
    })
}

fn draw_grape(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let (post, bar) = (gr.ease(0.8, 2.2), gr.ease(1.6, 2.8));
    if post > 0.0 {
        for x in [-TRELLIS_X, TRELLIS_X] {
            stalk(pm, ts, segment((x, SOIL.1 + 2.0), (x, SOIL.1 + 2.0 + (TRELLIS_TOP - 2.0) * post)), 3.0, wood_brush());
        }
    }
    if bar > 0.0 {
        stalk(pm, ts, segment((-TRELLIS_X - 3.0, SOIL.1 + TRELLIS_TOP), (-TRELLIS_X - 3.0 + (2.0 * TRELLIS_X + 6.0) * bar, SOIL.1 + TRELLIS_TOP)), 2.6, wood_brush());
    }
    let (up, over) = (grape_vine_up(gr), grape_vine_over(gr));
    let (v1, v2) = (gr.ramp(1.0, 3.2), gr.ramp(3.0, 4.6));
    stalk(pm, ts, up.path_to(v1), 2.2 * taper(v1 * 50.0), stem_brush(gr));
    stalk(pm, ts, over.path_to(v2), 1.8 * taper(v2 * 50.0), stem_brush(gr));
    let brush = gr.leaf(LEAF);
    for (i, &(u, side, thr)) in [(0.45f32, -1.0f32, 1.6f32), (0.8, 1.0, 2.2)].iter().enumerate() {
        if gr.keeps(i + 210) {
            lobed_leaf(pm, ts, up.at(u), side * (1.2 + 0.4 * gr.droop) + gr.jitter(i as f32), 12.0 * gr.ease(thr, thr + 1.2), brush);
        }
    }
    for (i, &(u, side, thr)) in [(0.12f32, -1.0f32, 3.4f32), (0.38, 1.0, 3.7), (0.62, -1.0, 3.9), (0.88, 1.0, 4.1)].iter().enumerate() {
        if gr.keeps(i + 220) {
            lobed_leaf(pm, ts, over.at(u), side * 0.5 + gr.jitter(i as f32 + 2.0), 12.0 * gr.ease(thr, thr + 1.0), brush);
        }
    }
    draw_seedling(pm, ts, gr, up.at(0.02), 1.8);
    let bloom = gr.bloom((3.8, 4.5), (4.5, 5.2), (5.3, 5.9));
    for u in GRAPE_AT {
        let at = over.at(u);
        blossom(pm, gr.swing(ts), (at.0, at.1 + 3.0), 3.4, bloom, ([208, 230, 134], [240, 236, 160]), 5);
    }
    let ripe = gr.ramp(5.4, 6.0);
    for (i, f) in grape_fruits(gr).iter().enumerate() {
        let Some(f) = f else { continue };
        string(pm, ts, over.at(GRAPE_AT[i]), (f.c.0, f.c.1 - f.ry));
        draw_fruit_as(pm, gr.swing(ts), PlantKind::GrapeVine, f, ripe, gr.rare == RareVariant::Golden);
    }
}

// --- Coconut palm: a tall leaning trunk with ring marks, a crown of feathered fronds and coconuts under it.

const PALM_FRONDS: [(f32, f32); 8] = [(-1.8, 2.2), (-1.25, 2.0), (-0.75, 2.4), (-0.3, 2.8), (0.3, 2.8), (0.75, 2.4), (1.25, 2.0), (1.8, 2.2)];

fn palm_trunk(gr: &Grow) -> Curve {
    let h = 8.0 * gr.ease(0.1, 1.0) + 26.0 * gr.ramp(1.0, 3.0) + 46.0 * gr.ramp(3.0, 5.0);
    let tip = (SOIL.0 + 12.0 * gr.ramp(1.0, 5.0) + gr.sway * h / 70.0 * 1.4 + gr.droop * 6.0, SOIL.1 - h * (1.0 - 0.08 * gr.droop));
    Curve { a: SOIL, c: (SOIL.0 + 1.0, SOIL.1 - h * 0.55), b: tip }
}

fn palm_fruits(gr: &Grow) -> [Option<Fruit>; 3] {
    let (f, tip) = (gr.ease(5.0, 6.0), palm_trunk(gr).b);
    std::array::from_fn(|i| {
        let (dx, dy) = [(-5.5f32, 6.0f32), (5.5, 7.0), (0.0, 10.5)][i];
        fruit_at((tip.0 + dx + gr.jit(i + 230, 1.0), tip.1 + dy + gr.droop * 2.0), 5.6 * f, 5.6 * f)
    })
}

fn draw_palm(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let trunk = palm_trunk(gr);
    let bark = Brush { fill: col(mix(BARK, WILT, 0.25 * gr.droop), 1.0), ink: col(WOOD_INK, 1.0) };
    let w = (3.0 + 2.2 * gr.ramp(1.0, 4.0)) * taper(trunk.chord());
    stalk(pm, ts, trunk.path_to(1.0), w, bark);
    for k in 1..=9 {
        let p = trunk.at(k as f32 / 10.0);
        if let Some(ring) = segment((p.0 - w * 0.8, p.1 + 0.9), (p.0 + w * 0.8, p.1 - 0.9)) {
            render::stroke(pm, &ring, col(WOOD_INK, 0.7), 0.8, ts);
        }
    }
    draw_seedling(pm, ts, gr, trunk.b, 2.4);
    let tip = trunk.b;
    let frond_brush = gr.leaf(LEAF);
    for (i, &(a, thr)) in PALM_FRONDS.iter().enumerate().filter(|(i, _)| gr.keeps(i + 240)) {
        let k = gr.ease(thr, thr + 1.4);
        let len = 32.0 * k;
        if len < 0.5 {
            continue;
        }
        let a = a + gr.jitter(i as f32 + 1.0) * 1.5;
        let end = add(toward(tip, a, len), (0.0, len * 0.3 * (a.abs() / 1.8) + gr.droop * 6.0));
        let frond = Curve { a: tip, c: toward(tip, a * 0.55, len * 0.8), b: end };
        let mut pb = PathBuilder::new();
        for step in 1..=8 {
            let u = 0.12 + step as f32 * 0.105;
            let (p, dir) = (frond.at(u), frond.angle_at(u));
            for side in [-1.0f32, 1.0] {
                let tipp = toward(p, dir + side * 1.25, 8.0 * (1.0 - 0.5 * u) * k);
                pb.move_to(p.0, p.1);
                pb.line_to(tipp.0, tipp.1);
            }
        }
        if let Some(leaflets) = pb.finish() {
            render::stroke(pm, &leaflets, frond_brush.ink, 2.6, ts);
            render::stroke(pm, &leaflets, frond_brush.fill, 1.4, ts);
        }
        stalk(pm, ts, frond.path_to(1.0), 1.3, stem_brush(gr));
    }
    let bloom = gr.bloom((3.8, 4.5), (4.5, 5.1), (5.2, 5.8));
    for dx in [-4.0f32, 4.0] {
        blossom(pm, gr.swing(ts), (tip.0 + dx, tip.1 + 4.0), 3.4, bloom, (YELLOW, AMBER), 5);
    }
    let ripe = gr.ramp(5.4, 6.0);
    for f in palm_fruits(gr).iter().rev().flatten() {
        draw_fruit_as(pm, gr.swing(ts), PlantKind::CoconutPalm, f, ripe, gr.rare == RareVariant::Golden);
    }
}

// --- Bonsai pine: a short gnarled trunk carrying flat clouds of needles, with small cones underneath.

/// Pad: trunk position, offset (dx, dy), half width, growth threshold.
const BONSAI_PADS: [(f32, f32, f32, f32, f32); 3] = [(0.5, -21.0, -4.0, 17.0, 1.5), (0.78, 19.0, -7.0, 15.0, 2.1), (1.0, 0.0, -9.0, 19.0, 2.7)];

fn bonsai_trunk(gr: &Grow) -> Curve {
    let h = 6.0 * gr.ease(0.1, 1.0) + 18.0 * gr.ramp(1.0, 3.0) + 14.0 * gr.ramp(3.0, 5.0);
    Curve { a: SOIL, c: (SOIL.0 + 14.0 * gr.ramp(1.0, 3.0), SOIL.1 - h * 0.4), b: (SOIL.0 - 3.0 + gr.sway * h / 45.0 * 0.8 + gr.droop * 4.0, SOIL.1 - h) }
}

/// Pad center and half axes.
fn bonsai_pad(gr: &Grow, trunk: &Curve, i: usize) -> ((f32, f32), f32, f32) {
    let (u, dx, dy, rx, thr) = BONSAI_PADS[i];
    let k = gr.ease(thr, thr + 1.2);
    let from = trunk.at(u);
    ((from.0 + dx * k, from.1 + dy * k + gr.droop * 2.0), (rx + gr.jit(i + 250, 2.0)) * k, rx * 0.5 * k)
}

fn bonsai_fruits(gr: &Grow) -> [Option<Fruit>; 2] {
    let (f, trunk) = (gr.ease(5.0, 6.0), bonsai_trunk(gr));
    std::array::from_fn(|i| {
        let (c, rx, ry) = bonsai_pad(gr, &trunk, i * 2);
        fruit_at((c.0 + rx * 0.3, c.1 + ry + 5.0 * f), 4.8 * f, 6.8 * f)
    })
}

fn draw_bonsai(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let trunk = bonsai_trunk(gr);
    let bark = Brush { fill: col(mix(BARK, WILT, 0.2 * gr.droop), 1.0), ink: col(WOOD_INK, 1.0) };
    let w = (2.6 + 3.4 * gr.ramp(1.0, 4.0)) * taper(trunk.chord());
    stalk(pm, ts, trunk.path_to(1.0), w, bark);
    for k in 1..=4 {
        let p = trunk.at(k as f32 / 5.0);
        if let Some(line) = segment((p.0 - w * 0.4, p.1 + 1.5), (p.0 + w * 0.3, p.1 - 1.5)) {
            render::stroke(pm, &line, col(WOOD_INK, 0.7), 0.8, ts);
        }
    }
    draw_seedling(pm, ts, gr, trunk.b, 2.0);
    let needles = gr.leaf(NEEDLE);
    let lobes = [(0.0f32, 0.0f32, 1.0f32, 1.0f32), (-0.55, 0.1, 0.6, 0.8), (0.55, 0.1, 0.6, 0.8), (-0.2, -0.35, 0.7, 0.6), (0.3, -0.3, 0.6, 0.6)];
    for (i, pad) in BONSAI_PADS.iter().enumerate() {
        let (c, rx, ry) = bonsai_pad(gr, &trunk, i);
        if rx < 0.4 {
            continue;
        }
        let from = trunk.at(pad.0);
        let limb = Curve { a: from, c: (from.0 + (c.0 - from.0) * 0.2, from.1 + (c.1 - from.1) * 0.7), b: c };
        stalk(pm, ts, limb.path_to(1.0), 2.2 * taper(rx), bark);
        for &(ox, oy, kx, ky) in &lobes {
            ellipse_at(pm, ts, (c.0 + ox * rx, c.1 + oy * ry), (kx * rx + 1.2, ky * ry + 1.2), 0.0, None, needles.ink);
        }
        for &(ox, oy, kx, ky) in &lobes {
            ellipse_at(pm, ts, (c.0 + ox * rx, c.1 + oy * ry), (kx * rx, ky * ry), 0.0, None, tone(needles.fill, -0.3));
        }
        // Needle tufts fanning upward over the pad: darker underneath, sunlit on top.
        let tufts = ((rx * ry) / 5.0).clamp(4.0, 40.0) as usize;
        for j in 0..tufts {
            let h = |k: usize| hash01(i * 4001 + j * 13 + k + 600, gr.seed ^ 0xB0A5);
            let a = h(0) * TAU;
            let d = h(1).sqrt() * 0.9;
            let p = (c.0 + a.cos() * rx * d, c.1 + a.sin() * ry * d * 0.8 - ry * 0.1);
            let lit = ((p.0 - c.0) / rx * LIGHT.0 + (p.1 - c.1) / ry * LIGHT.1) * 0.35;
            let shade = tone(gr.leaf(mix(NEEDLE, mix(NEEDLE, YELLOW, 0.3), clamp01(0.5 - (p.1 - c.1) / ry))).fill, lit);
            let mut pb = PathBuilder::new();
            for n in 0..7 {
                let ang = -PI * 0.92 + n as f32 * PI * 0.14 + (h(2) - 0.5) * 0.3 + gr.jitter(j as f32) * 0.5;
                let ln = (2.2 + 1.4 * h(3 + n)).min(rx * 0.5);
                pb.move_to(p.0, p.1);
                pb.line_to(p.0 + ang.cos() * ln, p.1 + ang.sin() * ln);
            }
            if let Some(path) = pb.finish() {
                render::stroke(pm, &path, shade, 0.6, ts);
            }
        }
        let mut pb = PathBuilder::new();
        for j in 0..9 {
            let a = -PI + (j as f32 + 0.5) * PI / 9.0;
            let from = (c.0 + a.cos() * rx * 0.95, c.1 + a.sin() * ry * 0.95);
            let to = (from.0 + a.cos() * 3.2, from.1 + a.sin() * 3.2);
            pb.move_to(from.0, from.1);
            pb.line_to(to.0, to.1);
        }
        if let Some(path) = pb.finish() {
            render::stroke(pm, &path, needles.ink, 0.9, ts);
        }
    }
    let bloom = gr.bloom((3.6, 4.4), (4.4, 5.1), (5.2, 5.8));
    for i in [0usize, 2] {
        let (c, rx, ry) = bonsai_pad(gr, &trunk, i);
        blossom(pm, gr.swing(ts), (c.0 - rx * 0.4, c.1 - ry * 0.7), 3.2, bloom, (YELLOW, AMBER), 5);
    }
    let ripe = gr.ramp(5.4, 6.0);
    for f in bonsai_fruits(gr).iter().flatten() {
        draw_fruit_as(pm, gr.swing(ts), PlantKind::BonsaiPine, f, ripe, gr.rare == RareVariant::Golden);
    }
}

// --- Money tree: a braided trunk under umbrellas of five-fingered leaves, a brush flower, and gold coins hanging.

fn money_trunk(gr: &Grow) -> Curve {
    stem_to(gr, SOIL, 6.0 * gr.ease(0.1, 1.0) + 22.0 * gr.ramp(1.0, 3.0) + 18.0 * gr.ramp(3.0, 5.0), 3.0, 46.0, 6.0)
}

fn money_fruits(gr: &Grow) -> [Option<Fruit>; 2] {
    let (f, tip) = (gr.ease(5.0, 6.0), money_trunk(gr).b);
    std::array::from_fn(|i| {
        let (dx, dy) = [(-16.0f32, 13.0f32), (17.0, 16.0)][i];
        fruit_at((tip.0 + dx + gr.jit(i + 260, 1.5), tip.1 + dy + gr.droop * 2.0), 7.0 * f, 7.0 * f)
    })
}

fn draw_money_tree(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let trunk = money_trunk(gr);
    let bark = Brush { fill: col(mix(mix(STEM, WILT, 0.4 * gr.droop), BARK, gr.ramp(1.2, 3.0)), 1.0), ink: col(WOOD_INK, 1.0) };
    let w = (3.4 + 2.2 * gr.ramp(1.0, 4.0)) * taper(trunk.chord());
    stalk(pm, ts, trunk.path_to(1.0), w, bark);
    for k in 1..=5 {
        let p = trunk.at(k as f32 / 6.0);
        if let Some(braid) = segment((p.0 - w * 0.5, p.1 + 2.0), (p.0 + w * 0.5, p.1 - 2.0)) {
            render::stroke(pm, &braid, col(WOOD_INK, 0.8), 0.9, ts);
        }
    }
    draw_seedling(pm, ts, gr, trunk.b, 2.2);
    let brush = gr.leaf(LEAF);
    let tip = trunk.b;
    let low = trunk.at(0.82);
    for (i, &(from, a, size, thr)) in [(low, -1.85f32, 12.0f32, 3.0f32), (low, 1.85, 12.0, 3.2), (tip, -1.15, 16.0, 2.4), (tip, 1.15, 16.0, 2.6), (tip, 0.0, 18.0, 2.0)].iter().enumerate() {
        if gr.keeps(i + 270) {
            let a = a + a.signum() * gr.droop * 0.25 + gr.jitter(i as f32);
            if let Some(petiole) = segment(from, toward(from, a, 4.0)) {
                render::stroke(pm, &petiole, brush.ink, 1.1, ts);
            }
            palmate_leaf(pm, ts, toward(from, a, 4.0), a, size * gr.ease(thr, thr + 1.2), brush);
        }
    }
    let bloom = gr.bloom((3.8, 4.5), (4.5, 5.2), (5.3, 5.9));
    let keep = 1.0 - 0.8 * bloom.wilt;
    if bloom.bud > 0.0 {
        let c = (tip.0 + 1.0, tip.1 - 5.0);
        let fts = gr.swing(ts);
        for j in 0..9 {
            let a = -1.0 + j as f32 * 0.25;
            let end = toward(c, a, 10.0 * bloom.open * keep);
            if let Some(line) = segment(c, end) {
                render::stroke(pm, &line, col(CREAM, 1.0), 0.9, fts);
            }
            let dot = if bloom.rainbow { rainbow(j as f32 / 9.0) } else { GOLD };
            ellipse_at(pm, fts, end, (1.2 * bloom.open, 1.2 * bloom.open), 0.0, None, col(dot, 1.0));
        }
        ellipse_at(pm, fts, c, (2.8 * bloom.bud, 4.6 * bloom.bud), 0.0, Some(ink_brush(CREAM, [196, 170, 120])), col(CREAM, 1.0));
    }
    let ripe = gr.ramp(5.4, 6.0);
    for f in money_fruits(gr).iter().flatten() {
        string(pm, ts, (tip.0 + (f.c.0 - tip.0) * 0.5, tip.1 + 2.0), (f.c.0, f.c.1 - f.ry));
        draw_fruit_as(pm, gr.swing(ts), PlantKind::MoneyTree, f, ripe, gr.rare == RareVariant::Golden);
    }
}

// --- Mushrooms: a little ring of spotted toadstools that grows from nothing, puffing spores when it blooms.

/// Toadstool: base x, cap half width, total height, growth threshold, cap color.
const MUSHROOMS: [(f32, f32, f32, f32, [u8; 3]); 3] = [(6.0, 13.0, 40.0, 0.6, [226, 58, 58]), (-20.0, 9.0, 26.0, 1.2, [244, 160, 60]), (24.0, 7.0, 18.0, 1.8, [176, 110, 210])];

fn mushroom_fruit(gr: &Grow) -> Option<Fruit> {
    let f = gr.ease(5.0, 6.0);
    fruit_at((-5.0 + gr.jit(280, 2.0), SOIL.1 + 2.0 - 12.0 * f), 9.0 * f, 12.0 * f)
}

/// One toadstool standing on `base`; `ks` grows the stem, `kc` the cap.
fn toadstool(pm: &mut PixmapMut<'_>, ts: Transform, base: (f32, f32), size: (f32, f32), grown: (f32, f32), cap_rgb: [u8; 3], lean: f32) {
    let ((cap_rx, total_h), (ks, kc)) = (size, grown);
    let ts = ts.pre_translate(base.0, base.1).pre_rotate(lean.to_degrees());
    let stem_h = total_h * 0.55 * ks;
    let (rx, ry) = (cap_rx * kc, total_h * 0.5 * kc);
    if stem_h > 0.3 {
        let w = cap_rx * 0.3 * ks.max(0.4);
        if let Some(path) = render::rounded_rect(&RectF::new(-w, -stem_h, w, 1.0), w * 0.6) {
            render::fill(pm, &path, col(CREAM, 1.0), ts);
            render::stroke(pm, &path, col([176, 150, 118], 1.0), 1.0, ts);
        }
    }
    if rx < 0.4 || ry < 0.4 {
        return;
    }
    let yc = -stem_h;
    let mut pb = PathBuilder::new();
    pb.move_to(-rx, yc);
    pb.quad_to(-rx * 0.95, yc - ry * 1.5, 0.0, yc - ry * 1.15);
    pb.quad_to(rx * 0.95, yc - ry * 1.5, rx, yc);
    pb.quad_to(0.0, yc + ry * 0.35, -rx, yc);
    pb.close();
    if let Some(path) = pb.finish() {
        render::fill(pm, &path, col(cap_rgb, 1.0), ts);
        render::stroke(pm, &path, col(mix(cap_rgb, [60, 20, 30], 0.6), 1.0), 1.2, ts);
    }
    for (sx, sy, k) in [(-0.45f32, -0.35f32, 0.2f32), (0.35, -0.55, 0.17), (0.05, -0.15, 0.15), (0.62, -0.1, 0.12)] {
        ellipse_at(pm, ts, (sx * rx, yc + sy * ry * 1.1), (rx * k, rx * k), 0.0, None, col(WHITE, 0.95));
    }
}

fn draw_mushrooms(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    for (i, &(x, cap_rx, h, thr, rgb)) in MUSHROOMS.iter().enumerate() {
        let (ks, kc) = (gr.ease(thr, thr + 1.2), gr.ease(thr + 0.6, thr + 2.0));
        let rgb = gr.sheen(mix(rgb, WILT, 0.3 * gr.droop), 0.5, i as f32 * 0.3);
        toadstool(pm, gr.swing(ts), (x + gr.jit(i + 290, 3.0), SOIL.1 + 1.0), (cap_rx + gr.jit(i + 300, 1.5), h), (ks, kc), rgb, gr.sway * 0.01 + gr.jit(i + 310, 0.1));
    }
    let spores = gr.ease(3.6, 4.4) * (1.0 - gr.ease(5.2, 5.8));
    if spores > 0.0 {
        for i in 0..6usize {
            let rise = (gr.t * 9.0 + i as f32 * 7.0).rem_euclid(24.0);
            let x = 6.0 + (i as f32 * 2.1 + gr.t).sin() * 9.0;
            ellipse_at(pm, ts, (x, SOIL.1 - 48.0 - rise), (1.4, 1.4), 0.0, None, col(WHITE, spores * (1.0 - rise / 24.0) * 0.9));
        }
    }
    if let Some(f) = mushroom_fruit(gr) {
        let (base, cap) = ((f.c.0, f.c.1 + f.ry), mix([200, 180, 90], [236, 70, 70], gr.ramp(5.4, 6.0)));
        if gr.rare == RareVariant::Golden {
            draw_fruit_as(pm, ts, PlantKind::Mushroom, &f, 1.0, true);
        } else {
            toadstool(pm, gr.swing(ts), base, (f.rx, f.ry * 1.75), (1.0, 1.0), cap, 0.0);
        }
    }
}

// --- Four-leaf clover: a low mat of lucky clovers, white pompom flowers, and one big lucky leaf held up high.

const CLOVER_LEAVES: [(f32, f32, f32); 7] = [(-1.25, 16.0, 0.9), (1.2, 18.0, 1.2), (-0.75, 26.0, 1.6), (0.7, 28.0, 2.0), (-0.3, 34.0, 2.4), (0.3, 24.0, 2.8), (1.55, 14.0, 3.1)];
const CLOVER_FLOWERS: [(f32, f32, f32); 3] = [(-0.5, 38.0, 3.0), (0.5, 42.0, 3.2), (0.05, 46.0, 3.4)];

fn clover_fruit(gr: &Grow) -> Option<Fruit> {
    let f = gr.ease(5.0, 6.0);
    fruit_at((gr.sway * 0.35 + gr.jit(320, 3.0), SOIL.1 - 38.0 - 4.0 * f), 10.0 * f, 10.0 * f)
}

fn draw_clover(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let brush = gr.leaf(LEAF);
    let bright = gr.leaf([86, 190, 96]);
    draw_seedling(pm, ts, gr, (SOIL.0, SOIL.1 - 7.0 * gr.ease(0.1, 1.0)), 1.6);
    for (i, &(a, len, thr)) in CLOVER_LEAVES.iter().enumerate().filter(|(i, _)| gr.keeps(i + 330)) {
        let l = len * gr.ease(thr - 0.3, thr + 1.0) * (1.0 - 0.1 * gr.droop);
        if l < 0.3 {
            continue;
        }
        let a = a + a.signum() * gr.droop * 0.4 + gr.jitter(i as f32);
        let end = add(toward(SOIL, a, l), (gr.sway * l / 40.0, 0.0));
        let stem = Curve { a: SOIL, c: toward(SOIL, a * 0.6, l * 0.55), b: end };
        stalk(pm, ts, stem.path_to(1.0), 1.3 * taper(l), stem_brush(gr));
        clover_leaf(pm, ts, end, 0.785 + gr.jitter(i as f32 + 4.0), 9.5 * gr.ease(thr, thr + 1.2), if i % 2 == 0 { brush } else { bright });
    }
    let bloom = gr.bloom((3.6, 4.4), (4.4, 5.2), (5.3, 5.9));
    for (i, &(a, len, thr)) in CLOVER_FLOWERS.iter().enumerate() {
        let k = gr.ease(thr - 1.2, thr + 0.6);
        let end = add(toward(SOIL, a, len * k), (gr.sway * k * 0.8 + gr.droop * 3.0, 0.0));
        let stem = Curve { a: SOIL, c: toward(SOIL, a * 0.5, len * k * 0.6), b: end };
        stalk(pm, ts, stem.path_to(1.0), 1.2 * taper(len * k), stem_brush(gr));
        if bloom.bud <= 0.0 {
            continue;
        }
        let r = 4.0 * bloom.bud + 2.0 * bloom.open;
        let fts = gr.swing(ts);
        ellipse_at(pm, fts, end, (r, r), 0.0, Some(ink_brush(mix(LEAF, WHITE, 0.6 * bloom.open), [150, 150, 120])), col(mix(LEAF, WHITE, 0.85 * bloom.open), 1.0));
        for j in 0..7 {
            let a = j as f32 * TAU / 7.0 + i as f32;
            let tone = if bloom.rainbow { rainbow(j as f32 / 7.0) } else { mix(WHITE, PINK, 0.3) };
            ellipse_at(pm, fts, toward(end, a, r * 0.7), (r * 0.36, r * 0.36), 0.0, None, col(tone, bloom.open * (1.0 - 0.6 * bloom.wilt)));
        }
    }
    if let Some(f) = clover_fruit(gr) {
        let stem = Curve { a: (2.0, SOIL.1), c: (3.0 + f.c.0 * 0.3, SOIL.1 - 22.0), b: (f.c.0, f.c.1 + f.ry * 0.7) };
        stalk(pm, ts, stem.path_to(1.0), 1.6, stem_brush(gr));
        draw_fruit_as(pm, gr.swing(ts), PlantKind::FourLeafClover, &f, gr.ramp(5.4, 6.0), gr.rare == RareVariant::Golden);
    }
}

// --- Crystal plant: a cluster of faceted shards that glow, with a gem hovering over the middle.

/// Shard: x, half width, height, tilt, growth threshold, tone.
const SHARDS: [(f32, f32, f32, f32, f32, usize); 7] =
    [(0.0, 5.5, 54.0, 0.0, 1.0, 0), (-11.0, 4.5, 38.0, -0.3, 1.4, 1), (11.0, 4.5, 42.0, 0.28, 1.8, 2), (-20.0, 3.6, 24.0, -0.6, 2.4, 1), (20.0, 3.6, 28.0, 0.55, 2.8, 0), (-5.0, 3.0, 26.0, -0.15, 3.2, 2), (6.0, 3.0, 22.0, 0.2, 3.5, 1)];
const SHARD_TONES: [[[u8; 3]; 3]; 3] = [
    [[96, 176, 240], [148, 218, 255], [210, 242, 255]],
    [[150, 120, 236], [196, 172, 255], [232, 218, 255]],
    [[236, 126, 214], [255, 176, 236], [255, 222, 246]],
];

fn crystal_fruit(gr: &Grow) -> Option<Fruit> {
    let f = gr.ease(5.0, 6.0);
    fruit_at((gr.sway * 0.3, SOIL.1 - 66.0 + (gr.t * 2.0).sin() * 1.5), 8.0 * f, 10.5 * f)
}

fn draw_crystal(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow) {
    let glow = gr.ease(3.6, 4.6);
    if glow > 0.0 {
        let a = 0.22 * glow * (0.75 + 0.25 * (gr.t * 3.0).sin());
        ellipse_at(pm, ts, (0.0, SOIL.1 - 26.0), (30.0 * glow, 34.0 * glow), 0.0, None, col(SKY, a));
    }
    let ink = col([64, 80, 150], 1.0);
    for (i, &(x, hw, h, tilt, thr, tone)) in SHARDS.iter().enumerate().filter(|(i, _)| *i == 0 || gr.keeps(i + 340)) {
        let k = gr.ease(thr - 0.8, thr + 1.6);
        let (w, h) = (hw * (0.6 + 0.4 * k), (h + gr.jit(i + 350, 3.0)) * k);
        if h < 1.0 {
            continue;
        }
        let cts = ts.pre_translate(x + gr.jit(i + 360, 2.0), SOIL.1 + 1.0).pre_rotate((tilt + gr.sway * 0.01).to_degrees());
        let [dark, mid, light] = SHARD_TONES[tone].map(|t| mix(gr.sheen(t, 0.6, i as f32 / 7.0), WILT, 0.15 * gr.droop));
        let shoulder = -0.78 * h;
        polygon(pm, cts, &[(-w, 0.0), (-w, shoulder), (0.0, -h), (0.0, 0.0)], col(dark, 1.0), Some(ink));
        polygon(pm, cts, &[(0.0, 0.0), (0.0, -h), (w, shoulder), (w, 0.0)], col(mid, 1.0), Some(ink));
        polygon(pm, cts, &[(-w, shoulder), (0.0, -h), (w, shoulder), (0.0, -0.62 * h)], col(light, 0.95), Some(ink));
    }
    let twinkle = gr.ease(4.0, 4.8);
    if twinkle > 0.0 {
        for i in 0..5usize {
            let a = ((gr.t * 1.7 + i as f32 * 1.3).sin() * 0.5 + 0.5) * twinkle;
            star(pm, ts, (-24.0 + 12.0 * i as f32 + gr.jit(i + 370, 2.0), SOIL.1 - 14.0 - 34.0 * hash01(i, 11)), 3.8 * a, col(WHITE, 0.95));
        }
    }
    if let Some(f) = crystal_fruit(gr) {
        draw_fruit_as(pm, ts, PlantKind::CrystalPlant, &f, 1.0, gr.rare == RareVariant::Golden);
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
    let open = Bloom { bud: 1.0, open: 1.0, wilt: 0.0, rainbow: false };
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
        PlantKind::Tomato => 90.0,
        PlantKind::Chili => 52.0,
        PlantKind::Rose => 78.0,
        PlantKind::Apple => 86.0,
        PlantKind::Bamboo | PlantKind::Mango | PlantKind::Pineapple => 108.0,
        PlantKind::PeachBlossom | PlantKind::CrystalPlant | PlantKind::Lotus => 68.0,
        PlantKind::GrapeVine => 96.0,
        PlantKind::CoconutPalm => 112.0,
        PlantKind::BonsaiPine => 62.0,
        PlantKind::MoneyTree => 72.0,
        PlantKind::Mushroom => 46.0,
        PlantKind::FourLeafClover => 56.0,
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
fn draw_rain(pm: &mut PixmapMut<'_>, ts: Transform, r: f32, top: f32, half: f32) {
    let a = smooth(r / 0.4);
    if a <= 0.0 {
        return;
    }
    let floor = SOIL.1 - 1.0;
    let fall = floor - top;
    for i in 0..RAIN_DROPS {
        let x = -half + 2.0 * half * hash01(i, 1);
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

// --- Giant plants: the ordinary plant at full growth scaled up as the body, a leader and limbs around it, and flowers, fruit and a crown that arrive stage by stage.

/// Pixel budget that stands for "no work area cap" when only the position is known.
const NO_CAP_PX: f32 = 1.0e9;
const LIMBS: usize = 12;
/// How far the body of a top-stage giant is scaled, before the layer's size limits it.
const GIANT_BODY_SCALE: f32 = 3.2;
const BODY_HEIGHT: f32 = BOX_H + SOIL.1;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Tree,
    Vine,
    Culms,
    Arms,
    Heads,
    Fronds,
    Pads,
    Caps,
    Shards,
    Tufts,
}

#[derive(Clone, Copy)]
struct GiantSpec {
    form: Form,
    limb: [u8; 3],
    limb_ink: [u8; 3],
    leaf: [u8; 3],
    bloom: [u8; 3],
    heart: [u8; 3],
    petals: usize,
}

const fn gs(form: Form, limb: [u8; 3], limb_ink: [u8; 3], leaf: [u8; 3], bloom: [u8; 3], heart: [u8; 3], petals: usize) -> GiantSpec {
    GiantSpec { form, limb, limb_ink, leaf, bloom, heart, petals }
}

fn giant_spec(kind: PlantKind) -> GiantSpec {
    let green = [96, 176, 104];
    match kind {
        PlantKind::Watermelon => gs(Form::Vine, STEM, OUT, LEAF, YELLOW, AMBER, 5),
        PlantKind::Orange => gs(Form::Tree, WOOD, WOOD_INK, LEAF_DEEP, WHITE, YELLOW, 5),
        PlantKind::Strawberry => gs(Form::Vine, STEM, OUT, LEAF, WHITE, YELLOW, 5),
        PlantKind::Sunflower => gs(Form::Heads, STEM, OUT, LEAF, YELLOW, [140, 92, 46], 13),
        PlantKind::Cactus => gs(Form::Arms, green, OUT, green, [255, 128, 176], [255, 222, 120], 8),
        PlantKind::Tomato => gs(Form::Tree, STEM, OUT, LEAF, YELLOW, AMBER, 5),
        PlantKind::Chili => gs(Form::Tree, STEM, OUT, LEAF_DEEP, WHITE, YELLOW, 5),
        PlantKind::Rose => gs(Form::Tree, [112, 150, 76], OUT, LEAF_DEEP, RED, YELLOW, 5),
        PlantKind::Apple => gs(Form::Tree, WOOD, WOOD_INK, LEAF, PINK, YELLOW, 5),
        PlantKind::Bamboo => gs(Form::Culms, [150, 204, 92], [70, 112, 50], LEAF_DEEP, [214, 226, 126], [236, 196, 84], 5),
        PlantKind::PeachBlossom => gs(Form::Tree, [120, 80, 60], WOOD_INK, LEAF, PINK, YELLOW, 5),
        PlantKind::Lotus => gs(Form::Pads, STEM, OUT, LEAF_DEEP, PINK, YELLOW, 8),
        PlantKind::Mango => gs(Form::Tree, WOOD, WOOD_INK, LEAF_DEEP, [255, 236, 160], AMBER, 5),
        PlantKind::Pineapple => gs(Form::Tufts, [120, 172, 70], OUT, [104, 172, 72], [236, 150, 60], YELLOW, 6),
        PlantKind::GrapeVine => gs(Form::Vine, [140, 100, 70], WOOD_INK, LEAF, [210, 240, 170], YELLOW, 5),
        PlantKind::CoconutPalm => gs(Form::Fronds, BARK, WOOD_INK, LEAF, YELLOW, AMBER, 5),
        PlantKind::BonsaiPine => gs(Form::Tree, [110, 80, 56], WOOD_INK, [64, 132, 84], [216, 200, 120], AMBER, 5),
        PlantKind::MoneyTree => gs(Form::Tree, [140, 110, 70], WOOD_INK, [96, 180, 90], YELLOW, AMBER, 5),
        PlantKind::Mushroom => gs(Form::Caps, CREAM, [176, 150, 118], LEAF, WHITE, YELLOW, 5),
        PlantKind::FourLeafClover => gs(Form::Tufts, STEM, OUT, LEAF, WHITE, PINK, 7),
        PlantKind::CrystalPlant => gs(Form::Shards, SKY, [64, 80, 150], LEAF, SKY, WHITE, 5),
    }
}

/// How far parts of the ordinary plant hang below the soil line at full growth, logical px; scaling the body must not push them under the pot.
fn hang_below_soil(kind: PlantKind) -> f32 {
    match kind {
        PlantKind::Strawberry => 34.0,
        PlantKind::Watermelon => 19.0,
        _ => 10.0,
    }
}

/// The size of a giant in logical px: total height `h` (capped by whatever room the layer has), the half width that follows from it and the body scale.
#[derive(Clone, Copy)]
struct Giant {
    p: f32,
    h: f32,
    w: f32,
    k: f32,
    kind: PlantKind,
    spec: GiantSpec,
}

impl Giant {
    fn new(kind: PlantKind, giant: f32, h: f32) -> Giant {
        let p = if giant.is_finite() { giant.clamp(0.0, f32::from(crate::garden::GIANT_STAGES_MAX)) } else { 0.0 };
        let w = crate::garden::giant_half_width_logical(h);
        let k = (1.0 + (GIANT_BODY_SCALE - 1.0) * p / f32::from(crate::garden::GIANT_STAGES_MAX)).min((h + SOIL.1) * 0.78 / BODY_HEIGHT).min((w - 4.0) / (BOX_W * 0.5)).min(-SOIL.1 * 0.92 / hang_below_soil(kind)).max(1.0);
        Giant { p, h, w, k, kind, spec: giant_spec(kind) }
    }

    fn reach(&self) -> f32 {
        (self.w - 46.0).max(10.0)
    }

    fn top(&self) -> f32 {
        self.h - 64.0
    }

    fn body_h(&self) -> f32 {
        BODY_HEIGHT * self.k
    }

    fn grown(&self, i: usize) -> f32 {
        smooth(clamp01(self.p * 2.1 - i as f32 * 0.85))
    }

    fn lead_k(&self) -> f32 {
        smooth(clamp01(self.p / 1.2))
    }

    fn crown_open(&self) -> f32 {
        smooth(clamp01((self.p - 0.7) / 1.0))
    }

    fn crown(&self, gr: &Grow) -> (f32, f32) {
        let frond_rise = if self.spec.form == Form::Fronds { (36.0 + 16.0 * self.p).min(self.reach() * 0.9) + 12.0 } else { 0.0 };
        (self.tip_sway(gr, 1.0), lerp(SOIL.1, -(self.h - 44.0 - frond_rise), self.lead_k()))
    }

    fn tip_sway(&self, gr: &Grow, share: f32) -> f32 {
        gr.sway * (self.h / BOX_H).min(3.0) * 0.5 * share
    }

    fn leader(&self, gr: &Grow) -> Curve {
        let b = self.crown(gr);
        Curve { a: SOIL, c: (b.0 * 0.2 + 6.0 * self.lead_k(), (SOIL.1 + b.1) * 0.5), b }
    }

    fn level(&self, gr: &Grow, i: usize) -> f32 {
        (0.12 + 0.618_034 * i as f32 + 0.17 * hash01(i + 400, gr.seed)).fract()
    }

    /// Where limb `i` runs, from the central axis to its tip; for the arms of a cactus `c` is the elbow, for the fronds `a` is the crown.
    fn limb(&self, gr: &Grow, i: usize) -> Curve {
        let side = if i.is_multiple_of(2) { -1.0 } else { 1.0 };
        let (lv, hv) = (self.level(gr, i), hash01(i + 410, gr.seed));
        let (reach, top, h) = (self.reach(), self.top(), self.h);
        let sway = self.tip_sway(gr, lv);
        let up = |from: f32| -(from + (top - from) * lv) * (1.0 - 0.08 * gr.droop);
        let axis = |f: f32| SOIL.1 - self.body_h() * f;
        let slot = ((i / 2) as f32 + 0.5) / 6.0;
        match self.spec.form {
            Form::Tree => {
                let (a, b) = ((0.0, axis(0.2 + 0.5 * lv)), (side * reach * (0.34 + 0.66 * (1.0 - 0.5 * lv)) * (0.8 + 0.2 * hv) + sway, up(h * 0.3)));
                Curve { a, c: (a.0 + (b.0 - a.0) * 0.6, a.1 + (b.1 - a.1) * 0.15), b }
            }
            Form::Vine => {
                let (a, b) = ((0.0, axis(0.05 + 0.2 * lv)), (side * reach * (0.45 + 0.55 * hv) + sway * 0.5, -(h * 0.12 + (top - h * 0.12) * lv * lv)));
                Curve { a, c: (a.0 + (b.0 - a.0) * 0.85, a.1 - 6.0), b }
            }
            Form::Culms => {
                let x = side * (8.0 + (reach - 6.0) * slot);
                let b = (x + side * (4.0 + 10.0 * hv) + sway, up(h * 0.42));
                Curve { a: (x, SOIL.1), c: (x + side * 2.0, (SOIL.1 + b.1) * 0.5), b }
            }
            Form::Arms => {
                let a = (side * self.column_w() * 0.4, axis(0.15 + 0.5 * lv));
                let elbow = (side * (self.column_w() * 0.5 + 10.0 + reach * (0.12 + 0.3 * (1.0 - lv))), a.1);
                Curve { a, c: elbow, b: (elbow.0, (a.1 - 40.0 - 90.0 * hv - 24.0 * self.p).max(-top)) }
            }
            Form::Heads => {
                let (a, b) = ((side * 3.0, axis(0.1 + 0.4 * lv)), (side * reach * (0.22 + 0.55 * lv * hv) + sway, up(h * 0.4)));
                Curve { a, c: (a.0, (a.1 + b.1) * 0.5), b }
            }
            Form::Pads => {
                let (a, b) = ((side * (6.0 + 16.0 * hv), SOIL.1), (side * reach * (0.18 + 0.7 * hv) + sway * 0.3, -(h * 0.1 + (top * 0.75 - h * 0.1) * lv)));
                Curve { a, c: (b.0 * 0.3, (a.1 + b.1) * 0.55), b }
            }
            Form::Tufts => {
                let (a, b) = ((side * 3.0, SOIL.1), (side * reach * (0.2 + 0.65 * hv) + sway * 0.4, -(h * 0.14 + (top * 0.8 - h * 0.14) * lv)));
                Curve { a, c: (a.0, (a.1 + b.1) * 0.6), b }
            }
            Form::Caps => {
                let x = side * (10.0 + (reach - 10.0) * slot);
                let b = (x + sway * 0.3, -(h * 0.18 + (top * 0.8 - h * 0.18) * lv));
                Curve { a: (x, SOIL.1), c: (x, (SOIL.1 + b.1) * 0.5), b }
            }
            Form::Shards => {
                let x = side * (6.0 + (reach - 24.0).max(0.0) * slot);
                let a = (x * 0.8, SOIL.1 + 1.0);
                let b = toward(a, side * (0.16 + 0.9 * x.abs() / reach), h * (0.2 + 0.5 * lv));
                Curve { a, c: a, b: (b.0.clamp(-reach, reach), b.1.max(-top)) }
            }
            Form::Fronds => {
                let a = self.crown(gr);
                let angle = -2.0 + 4.0 * i as f32 / (LIMBS as f32 - 1.0) + gr.jitter(i as f32) * 1.5;
                let len = (36.0 + 16.0 * self.p).min(reach * 0.9);
                Curve { a, c: toward(a, angle * 0.55, len * 0.8), b: add(toward(a, angle, len), (0.0, len * 0.3 * (angle.abs() / 1.8) + gr.droop * 6.0)) }
            }
        }
    }

    /// The end of the part of limb `c` grown so far.
    fn tip(&self, c: &Curve, g: f32) -> (f32, f32) {
        c.at(g)
    }

    /// Width of the saguaro column; it matches the scaled ordinary cactus it grows out of.
    fn column_w(&self) -> f32 {
        14.0 + 11.0 * self.p
    }

    /// A fruit size factor that keeps the fruit within `cap` px of radius.
    fn fruit_size(&self, fruit: &Fruit, want: f32, cap: f32) -> f32 {
        want.min(cap / fruit.rx.max(fruit.ry).max(1.0))
    }
}

fn giant_height_for(view: &PotView, base_y: f32, scale: f32) -> f32 {
    let nominal = crate::garden::giant_height_logical(view.giant, NO_CAP_PX, 1.0);
    nominal.min(base_y / scale - BUTTERFLY_MARGIN).max(BOX_H)
}

fn limb_brush(gr: &Grow, gi: &Giant) -> Brush {
    Brush { fill: col(mix(gi.spec.limb, WILT, 0.3 * gr.droop), 1.0), ink: col(gi.spec.limb_ink, 1.0) }
}

/// Everything of a giant that stands behind the scaled plant: the leader and the stalks of the limbs.
fn giant_back(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant) {
    let brush = limb_brush(gr, gi);
    giant_ground(pm, ts, gr, gi);
    let lead = gi.leader(gr);
    let lw = (4.0 + 3.6 * gi.p).min(26.0);
    match gi.spec.form {
        Form::Caps | Form::Shards | Form::Fronds | Form::Arms => {}
        form => {
            stalk(pm, ts, lead.path_to(1.0), lw, brush);
            let rings = if form == Form::Culms { 9 } else { 6 };
            for k in 1..=rings {
                let (p, ang) = (lead.at(k as f32 / (rings as f32 + 1.0)), lead.angle_at(k as f32 / (rings as f32 + 1.0)));
                if let Some(ring) = segment(toward(p, ang + PI * 0.5, lw * 0.8), toward(p, ang - PI * 0.5, lw * 0.8)) {
                    render::stroke(pm, &ring, col(gi.spec.limb_ink, 0.7), 0.9, ts);
                }
            }
        }
    }
    if gi.spec.form == Form::Fronds {
        let trunk = Curve { a: SOIL, c: (lead.c.0 + 8.0, lead.c.1), b: lead.b };
        stalk(pm, ts, trunk.path_to(1.0), lw * 1.3, brush);
        for k in 1..=18 {
            let (p, ang) = (trunk.at(k as f32 / 19.0), trunk.angle_at(k as f32 / 19.0));
            if let Some(ring) = segment(toward(p, ang + PI * 0.5 + 0.3, lw * 1.1), toward(p, ang - PI * 0.5 + 0.3, lw * 1.1)) {
                render::stroke(pm, &ring, col(WOOD_INK, 0.65), 0.9, ts);
            }
        }
    }
    if gi.spec.form == Form::Arms {
        let cw = gi.column_w();
        if let Some(column) = lead.path_to(1.0) {
            saguaro_stroke(pm, ts, &column, cw, gr, gi);
        }
    }
    for i in 0..LIMBS {
        let g = gi.grown(i);
        if g <= 0.0 {
            continue;
        }
        let c = gi.limb(gr, i);
        let w = ((2.2 + 1.0 * gi.p) * (1.0 - 0.05 * i as f32)).max(1.6);
        match gi.spec.form {
            Form::Arms => {
                if let Some(arm) = c.path_to(g) {
                    saguaro_stroke(pm, ts, &arm, gi.column_w() * 0.42 * (1.0 - 0.04 * i as f32), gr, gi);
                }
            }
            Form::Caps | Form::Shards | Form::Fronds => {}
            Form::Culms => {
                stalk(pm, ts, c.path_to(g), w * 1.8, brush);
                for k in 1..=5usize {
                    let (p, ang) = (c.at(g * k as f32 / 6.0), c.angle_at(g * k as f32 / 6.0));
                    if let Some(ring) = segment(toward(p, ang + PI * 0.5, w * 1.5), toward(p, ang - PI * 0.5, w * 1.5)) {
                        render::stroke(pm, &ring, col(gi.spec.limb_ink, 0.85), 1.0, ts);
                    }
                }
            }
            _ => stalk(pm, ts, c.path_to(g), w, brush),
        }
    }
}

/// A column or arm with a lit left edge, a shaded right edge and ribs.
fn saguaro_stroke(pm: &mut PixmapMut<'_>, ts: Transform, path: &Path, width: f32, gr: &Grow, gi: &Giant) {
    let skin = ink_brush(mix(gi.spec.limb, WILT, 0.35 * gr.droop), gi.spec.limb_ink);
    render::stroke(pm, path, skin.ink, width + 2.4, ts);
    render::stroke(pm, path, skin.fill, width, ts);
    render::stroke(pm, path, col(mix(gi.spec.limb, WHITE, 0.35), 0.55), width * 0.22, ts.pre_translate(-width * 0.22, 0.0));
    render::stroke(pm, path, col(mix(gi.spec.limb, gi.spec.limb_ink, 0.6), 0.45), width * 0.2, ts.pre_translate(width * 0.32, 0.0));
    for dx in [-0.38f32, 0.0, 0.38] {
        render::stroke(pm, path, col(gi.spec.limb_ink, 0.3), 0.9, ts.pre_translate(dx * width, 0.0));
    }
}

/// A rounded leaf cluster of radius `r`: dark underside, mid body, light top and a few rim leaves.
fn puff(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), r: f32, rgb: [u8; 3]) {
    let under = mix(rgb, OUT, 0.55);
    ellipse_at(pm, ts, (c.0, c.1 + r * 0.24), (r, r * 0.78), 0.0, None, col(under, 1.0));
    ellipse_at(pm, ts, c, (r * 0.95, r * 0.76), 0.0, None, col(mix(rgb, OUT, 0.15), 1.0));
    ellipse_at(pm, ts, (c.0 - r * 0.1, c.1 - r * 0.28), (r * 0.66, r * 0.42), 0.0, None, col(mix(rgb, WHITE, 0.26), 1.0));
    ellipse_at(pm, ts, (c.0 - r * 0.22, c.1 - r * 0.38), (r * 0.3, r * 0.17), 0.0, None, col(mix(rgb, WHITE, 0.5), 0.8));
    let brush = Brush { fill: col(rgb, 1.0), ink: col(under, 1.0) };
    for a in [-1.4f32, -0.7, 0.0, 0.7, 1.4] {
        leaf(pm, ts, toward(c, a, r * 0.62), a, r * 0.55, r * 0.24, brush);
    }
}

/// The layers that stand behind everything else: a bamboo grove, lotus pads, a tuft's leaves, a crystal glow.
fn giant_ground(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant) {
    let (p, reach) = (gi.p, gi.reach());
    let leaves = gr.leaf(gi.spec.leaf);
    match gi.spec.form {
        Form::Culms => {
            let brush = Brush { fill: col(mix(gi.spec.limb, OUT, 0.3), 1.0), ink: col(gi.spec.limb_ink, 1.0) };
            let n = (4.0 + 2.0 * p) as usize;
            for j in 0..n {
                let g = smooth(clamp01(p * 0.9 - j as f32 * 0.07));
                if g <= 0.0 {
                    continue;
                }
                let (hx, hh) = (hash01(j + 500, gr.seed), hash01(j + 520, gr.seed));
                let x = reach * (2.0 * hx - 1.0) * 0.95;
                let sway = gi.tip_sway(gr, 0.6);
                let b = (x + (hx - 0.5) * 10.0 + sway, -gi.top() * (0.3 + 0.4 * hh));
                let c = Curve { a: (x, SOIL.1), c: (x, (SOIL.1 + b.1) * 0.5), b };
                let w = (2.2 + 1.0 * p) * 0.8;
                stalk(pm, ts, c.path_to(g), w * 1.8, brush);
                for k in 1..=4usize {
                    let (q, ang) = (c.at(g * k as f32 / 5.0), c.angle_at(g * k as f32 / 5.0));
                    if let Some(ring) = segment(toward(q, ang + PI * 0.5, w * 1.5), toward(q, ang - PI * 0.5, w * 1.5)) {
                        render::stroke(pm, &ring, col(gi.spec.limb_ink, 0.85), 1.0, ts);
                    }
                }
                let tip = c.at(g);
                for a in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
                    leaf(pm, ts, tip, a + 0.2 * (hx - 0.5), (11.0 + 2.2 * p) * g, (2.6 + 0.4 * p) * g, leaves);
                }
            }
        }
        Form::Pads => {
            let n = (3.0 + 2.0 * p) as usize;
            for j in 0..n {
                let g = smooth(clamp01(p * 0.9 - j as f32 * 0.07));
                let (hx, hy) = (hash01(j + 540, gr.seed), hash01(j + 560, gr.seed));
                let rx = (10.0 + 2.6 * p) * (0.6 + 0.6 * hy) * g;
                lotus_pad(pm, ts, ((2.0 * hx - 1.0) * (reach - rx * 0.5).max(0.0), SOIL.1 - 1.0 - 9.0 * hy), rx, rx * 0.38, 0.06 * (hx - 0.5), leaves);
            }
        }
        Form::Tufts => {
            let n = (7.0 + p) as usize;
            for k in 0..n {
                let hv = hash01(k + 580, gr.seed);
                let a = -1.45 + 2.9 * k as f32 / (n as f32 - 1.0) + 0.1 * (hv - 0.5);
                let len = ((24.0 + 9.0 * p) * (0.75 + 0.4 * hv) * smooth(clamp01(p * 1.4))).min(reach * 0.95);
                let from = (a * 4.0, SOIL.1);
                if kind_is_clover(gi.kind) {
                    let tip = toward(from, a, len);
                    stalk(pm, ts, segment(from, tip), 2.2 + 0.3 * p, limb_brush(gr, gi));
                    clover_leaf(pm, ts, tip, a * 0.5 + 0.785, (7.0 + 1.8 * p) * smooth(clamp01(p * 1.4)), leaves);
                } else {
                    leaf(pm, ts, from, a, len, len * 0.13, leaves);
                }
            }
        }
        Form::Shards => {
            let glow = smooth(clamp01(p / 1.5));
            for (k, a) in [(1.0f32, 0.1f32), (0.7, 0.1), (0.4, 0.1)] {
                let ry = gi.h * 0.3 * k;
                ellipse_at(pm, ts, (0.0, SOIL.1 - ry * 0.9), (reach * 0.9 * k, ry), 0.0, None, col(SKY, a * glow));
            }
        }
        _ => {}
    }
}

/// Leaf clusters along every limb, the crown and the leader, so a tree reads as a crown rather than bare sticks.
fn giant_foliage(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant) {
    if !matches!(gi.spec.form, Form::Tree | Form::Vine | Form::Tufts) {
        return;
    }
    let rgb = mix(gr.sheen(gi.spec.leaf, 0.3, 0.0), WILT, 0.45 * gr.droop);
    let p = gi.p;
    let lead = gi.leader(gr);
    if matches!(gi.spec.form, Form::Tree | Form::Vine) {
        let k = smooth(clamp01((p - 1.0) / 1.0));
        for (n, u) in [0.5f32, 0.65, 0.8].into_iter().enumerate() {
            let side = if n % 2 == 0 { -1.0 } else { 1.0 };
            puff(pm, ts, add(lead.at(u * gi.lead_k()), (side * (6.0 + 2.4 * p), 0.0)), (10.0 + 3.6 * p) * k, rgb);
        }
    }
    for i in 0..LIMBS {
        let g = gi.grown(i);
        if g <= 0.0 {
            continue;
        }
        let c = gi.limb(gr, i);
        for (n, u) in [0.35f32, 0.55, 0.75, 1.0].into_iter().enumerate() {
            let hv = hash01(i * 4 + n + 600, gr.seed);
            let r = (9.0 + 4.0 * p) * (0.75 + 0.4 * hv) * (0.7 + 0.3 * u) * g;
            puff(pm, ts, add(c.at(u * g), ((hv - 0.5) * r * 0.8, -r * 0.1)), r, rgb);
        }
    }
    let open = gi.crown_open();
    if open > 0.0 {
        let (cx, cy) = gi.crown(gr);
        let ring = 8.0 + 3.0 * p;
        for k in 0..7 {
            let a = k as f32 * TAU / 7.0 + 0.4;
            let r = (13.0 + 4.0 * p) * open * (0.8 + 0.2 * hash01(k + 640, gr.seed));
            puff(pm, ts, (cx + a.cos() * ring * open, cy + 4.0 * open + a.sin() * ring * 0.55 * open), r, rgb);
        }
        puff(pm, ts, (cx, cy - 2.0 * open), (16.0 + 4.6 * p) * open, rgb);
    }
    if p >= 4.4 && matches!(gi.spec.form, Form::Tree | Form::Vine) {
        let k = smooth(clamp01((p - 4.4) / 0.8));
        let at = add(gi.limb(gr, 4).at(0.75 * gi.grown(4)), (0.0, -3.0 * k));
        ellipse_at(pm, ts, at, (9.0 * k, 3.6 * k), 0.0, Some(ink_brush(BARK, WOOD_INK)), col(BARK, 1.0));
        for dx in [-3.5f32, 0.0, 3.5] {
            ellipse_at(pm, ts, (at.0 + dx * k, at.1 - 2.6 * k), (2.3 * k, 3.0 * k), 0.0, None, col([190, 230, 245], 1.0));
        }
    }
    if p >= 5.0 {
        let k = smooth(clamp01((p - 5.0) / 0.8));
        for i in (0..LIMBS).step_by(3) {
            let g = gi.grown(i);
            let at = add(gi.limb(gr, i).at(0.9 * g), (3.0, -(5.0 + 1.5 * p)));
            star(pm, ts, at, (2.2 + (gr.t * 3.0 + i as f32).sin()).max(0.5) * k * g, col(WHITE, 0.9));
        }
    }
}

/// One palm frond: leaflets in pairs along the curve, over its midrib.
fn palm_frond(pm: &mut PixmapMut<'_>, ts: Transform, c: &Curve, g: f32, p: f32, leaves: Brush, brush: Brush) {
    let mut pb = PathBuilder::new();
    for step in 1..=9 {
        let u = 0.1 + step as f32 * 0.095;
        let (q, dir) = (c.at(u * g), c.angle_at(u * g));
        for s in [-1.0f32, 1.0] {
            let end = toward(q, dir + s * 1.25, (11.0 + 1.6 * p) * (1.0 - 0.5 * u) * g);
            pb.move_to(q.0, q.1);
            pb.line_to(end.0, end.1);
        }
    }
    if let Some(leaflets) = pb.finish() {
        render::stroke(pm, &leaflets, leaves.ink, 4.4, ts.pre_translate(0.0, 2.5));
        render::stroke(pm, &leaflets, leaves.ink, 3.6, ts);
        render::stroke(pm, &leaflets, leaves.fill, 2.2, ts);
    }
    stalk(pm, ts, c.path_to(g), 2.2, brush);
}

fn big_flower(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant, c: (f32, f32), size: f32) {
    let bloom = Bloom { bud: 1.0, open: 1.0, wilt: 0.0, rainbow: gr.rare == RareVariant::Rainbow };
    match gi.kind {
        PlantKind::Rose => rose_head(pm, ts, c, size * 0.7, 1.0),
        PlantKind::Lotus => lotus_head(pm, ts, c, size * 0.9, 1.0, 1.0, bloom.rainbow),
        PlantKind::Sunflower => sun_head(pm, ts, c, size * 0.8, 0.0, gr),
        _ => blossom(pm, ts, c, size, bloom, (gi.spec.bloom, gi.spec.heart), gi.spec.petals),
    }
}

/// A sunflower head of radius `r` seen from the front, tilted by `tilt`.
fn sun_head(pm: &mut PixmapMut<'_>, ts: Transform, c: (f32, f32), r: f32, tilt: f32, gr: &Grow) {
    let hts = ts.pre_translate(c.0, c.1).pre_rotate(tilt.to_degrees());
    let petal = ink_brush(YELLOW, PETAL_INK);
    for i in 0..13 {
        let a = i as f32 * TAU / 13.0;
        let petal = if gr.rare == RareVariant::Rainbow { Brush { fill: col(rainbow(i as f32 / 13.0), 1.0), ..petal } } else { petal };
        ellipse_at(pm, hts, toward((0.0, 0.0), a, r * 1.15), (r * 0.28, r * 0.5), a, Some(petal), petal.fill);
    }
    ellipse_at(pm, hts, (0.0, 0.0), (r, r), 0.0, Some(ink_brush(WOOD_INK, WOOD_INK)), col([120, 78, 40], 1.0));
    seed_spiral(pm, hts, (0.0, 0.0), r, 1.0);
}

fn fruit_art(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant, c: (f32, f32), fruit: &Fruit, size: f32) {
    let f = Fruit { c, rx: fruit.rx * size, ry: fruit.ry * size };
    draw_fruit_as(pm, gr.swing(ts), gi.kind, &f, 1.0, gr.rare == RareVariant::Golden);
}

/// A tall stalked mushroom: the stem stands on `base`, the cap sits on top of it.
fn giant_toadstool(pm: &mut PixmapMut<'_>, ts: Transform, base: (f32, f32), stem_h: f32, cap: (f32, f32), rgb: [u8; 3]) {
    let w = (cap.0 * 0.3).max(2.0) + stem_h * 0.012;
    if let Some(path) = render::rounded_rect(&RectF::new(base.0 - w, base.1 - stem_h, base.0 + w, base.1 + 1.0), w * 0.6) {
        render::fill(pm, &path, col(CREAM, 1.0), ts);
        render::stroke(pm, &path, col([176, 150, 118], 1.0), 1.0, ts);
        ellipse_at(pm, ts, (base.0 + w * 0.5, base.1 - stem_h * 0.5), (w * 0.35, stem_h * 0.5), 0.0, None, col([176, 150, 118], 0.35));
        ellipse_at(pm, ts, (base.0, base.1 - stem_h * 0.62), (w * 1.35, w * 0.4), 0.0, Some(ink_brush(CREAM, [176, 150, 118])), col(CREAM, 1.0));
    }
    let (rx, ry, yc) = (cap.0, cap.1, base.1 - stem_h);
    ellipse_at(pm, ts, (base.0, yc + ry * 0.05), (rx * 0.97, ry * 0.3), 0.0, None, col([196, 160, 124], 1.0));
    let mut pb = PathBuilder::new();
    pb.move_to(base.0 - rx, yc);
    pb.quad_to(base.0 - rx * 0.95, yc - ry * 1.5, base.0, yc - ry * 1.15);
    pb.quad_to(base.0 + rx * 0.95, yc - ry * 1.5, base.0 + rx, yc);
    pb.quad_to(base.0, yc + ry * 0.35, base.0 - rx, yc);
    pb.close();
    if let Some(path) = pb.finish() {
        render::fill(pm, &path, col(rgb, 1.0), ts);
        render::stroke(pm, &path, col(mix(rgb, [60, 20, 30], 0.6), 1.0), 1.2, ts);
    }
    ellipse_at(pm, ts, (base.0 - rx * 0.3, yc - ry * 0.7), (rx * 0.5, ry * 0.3), -0.25, None, col(mix(rgb, WHITE, 0.4), 0.7));
    for (sx, sy, k) in [(-0.45f32, -0.35f32, 0.2f32), (0.35, -0.55, 0.17), (0.05, -0.15, 0.15), (0.62, -0.1, 0.12), (-0.7, -0.1, 0.1), (-0.1, -0.75, 0.11), (0.7, -0.45, 0.09)] {
        ellipse_at(pm, ts, (base.0 + sx * rx, yc + sy * ry * 1.1), (rx * k, rx * k), 0.0, None, col(WHITE, 0.95));
    }
}

/// A crystal spire from `a` to `b`, `w` wide at the foot.
fn giant_shard(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, a: (f32, f32), b: (f32, f32), w: f32, tone: usize) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let h = (dx * dx + dy * dy).sqrt();
    if h < 1.0 {
        return;
    }
    let cts = ts.pre_translate(a.0, a.1).pre_rotate(dx.atan2(-dy).to_degrees());
    let ink = col([64, 80, 150], 1.0);
    let [dark, mid, light] = SHARD_TONES[tone % 3].map(|t| mix(gr.sheen(t, 0.6, tone as f32 / 3.0), WILT, 0.15 * gr.droop));
    let shoulder = -0.78 * h;
    polygon(pm, cts, &[(-w, 0.0), (-w, shoulder), (0.0, -h), (0.0, 0.0)], col(dark, 1.0), Some(ink));
    polygon(pm, cts, &[(0.0, 0.0), (0.0, -h), (w, shoulder), (w, 0.0)], col(mid, 1.0), Some(ink));
    polygon(pm, cts, &[(-w, shoulder), (0.0, -h), (w, shoulder), (0.0, -0.62 * h)], col(light, 0.95), Some(ink));
}

/// The leaves, flowers and fruit that grow in front of the scaled plant, stage by stage.
fn giant_front(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant, fruit: &Fruit) {
    let leaves = gr.leaf(gi.spec.leaf);
    let brush = limb_brush(gr, gi);
    let p = gi.p;
    let form = gi.spec.form;
    let (fruit_k, flower_k) = (smooth(clamp01((p - 2.2) / 1.0)), smooth(clamp01((p - 1.4) / 1.0)));
    let fruit_size = gi.fruit_size(fruit, 0.9 + 0.3 * p, 24.0) * fruit_k;
    giant_foliage(pm, ts, gr, gi);
    for i in 0..LIMBS {
        let g = gi.grown(i);
        if g <= 0.0 {
            continue;
        }
        let c = gi.limb(gr, i);
        let tip = gi.tip(&c, g);
        let odd = i % 2 == 1;
        let side = if odd { 1.0 } else { -1.0 };
        let leaf_len = (9.0 + 2.2 * p) * g * if form == Form::Heads { 1.6 } else { 1.0 };
        let pairs = 2 + (p * 0.7) as usize;
        if !matches!(form, Form::Caps | Form::Shards | Form::Fronds | Form::Arms) {
            for j in 0..pairs {
                let u = g * (0.3 + 0.7 * (j + 1) as f32 / pairs as f32);
                let (at, ang) = (c.at(u), c.angle_at(u));
                leaf(pm, ts, at, ang - 1.0 + gr.jitter(i as f32 + j as f32), leaf_len, leaf_len * 0.55, leaves);
                leaf(pm, ts, at, ang + 1.0 + gr.jitter(i as f32 - j as f32), leaf_len, leaf_len * 0.55, leaves);
            }
        }
        if form == Form::Arms && g > 0.5 {
            for (k, u) in [0.3f32, 0.6, 0.9].into_iter().enumerate() {
                spine(pm, ts, c.at(u * g), side * 1.2, 2.6 + 0.2 * k as f32 + 0.2 * p);
            }
        }
        match form {
            Form::Tree | Form::Vine | Form::Arms | Form::Tufts if kind_is_clover(gi.kind) => {
                clover_leaf(pm, ts, tip, 0.785 + gr.jitter(i as f32), (6.0 + 1.5 * p) * g, leaves);
                if odd && flower_k > 0.0 {
                    let r = (4.0 + 0.8 * p) * flower_k;
                    ellipse_at(pm, gr.swing(ts), (tip.0, tip.1 - 7.0 * g), (r, r), 0.0, Some(ink_brush(WHITE, [150, 150, 120])), col(WHITE, 1.0));
                }
            }
            Form::Tree | Form::Vine | Form::Arms | Form::Tufts => {
                if odd && flower_k > 0.0 {
                    big_flower(pm, gr.swing(ts), gr, gi, tip, (5.0 + 1.4 * p) * flower_k * g);
                } else if !odd && fruit_size > 0.0 {
                    let hang = matches!(form, Form::Tree | Form::Vine);
                    let dy = fruit.ry * fruit_size * if hang { 0.9 } else { -0.7 };
                    if hang {
                        string(pm, ts, tip, (tip.0, tip.1 + dy * 0.4));
                    }
                    fruit_art(pm, ts, gr, gi, (tip.0, tip.1 + dy), fruit, fruit_size * g);
                }
            }
            Form::Heads => {
                let r = (6.0 + 2.6 * p) * g;
                if p >= 2.5 {
                    sun_head(pm, ts, add(tip, (-side * r * 1.1, r * 0.9)), r * 0.6, -0.3 * side, gr);
                }
                sun_head(pm, ts, tip, r, 0.2 * side + gr.face * 0.5, gr);
            }
            Form::Culms => {
                let size = (12.0 + 3.0 * p) * g;
                for a in [-1.1f32, -0.55, 0.0, 0.55, 1.1] {
                    leaf(pm, ts, tip, a + gr.jitter(a + i as f32), size, size * 0.17, leaves);
                }
                if odd && flower_k > 0.0 {
                    big_flower(pm, gr.swing(ts), gr, gi, add(tip, (side * 4.0, 2.0)), 4.0 * flower_k * g);
                }
            }
            Form::Pads => {
                let (rx, ry) = ((16.0 + 3.5 * p) * g, (6.0 + 1.4 * p) * g);
                lotus_pad(pm, ts, add(tip, (0.0, ry * 0.4)), rx, ry, 0.05 * side, leaves);
                if odd && flower_k > 0.0 {
                    big_flower(pm, gr.swing(ts), gr, gi, add(tip, (0.0, -9.0 * flower_k)), (6.0 + 1.5 * p) * flower_k * g);
                }
            }
            Form::Caps => {
                let rgb = gr.sheen(mix([[226, 58, 58], [244, 160, 60], [176, 110, 210]][i % 3], WILT, 0.3 * gr.droop), 0.5, i as f32 * 0.3);
                let cap = ((14.0 + 4.0 * p) * g, (11.0 + 2.2 * p) * g);
                giant_toadstool(pm, gr.swing(ts), c.a, ((SOIL.1 - tip.1) - cap.1 * 1.2).max(1.0), cap, rgb);
            }
            Form::Shards => {
                let w = (4.0 + 1.6 * p) * g;
                giant_shard(pm, ts, gr, c.a, tip, w, i);
                if p >= 2.8 {
                    star(pm, ts, add(tip, (0.0, 3.0)), (2.4 + (gr.t * 3.0 + i as f32).sin()).max(0.5) * g, col(WHITE, 0.95));
                }
            }
            Form::Fronds => {
                if c.chord() * g > 2.0 {
                    let dark = col(mix(gi.spec.leaf, OUT, 0.5), 0.9);
                    let under = Curve { a: c.a, c: add(c.a, ((c.c.0 - c.a.0) * 0.7, (c.c.1 - c.a.1) * 0.7 - 14.0)), b: add(c.a, ((c.b.0 - c.a.0) * 0.72, (c.b.1 - c.a.1) * 0.6 - 18.0)) };
                    palm_frond(pm, ts, &under, g, p * 0.8, Brush { fill: dark, ink: leaves.ink }, brush);
                    palm_frond(pm, ts, &c, g, p, leaves, brush);
                }
            }
        }
        let nest_r = (9.0 + 4.0 * p) * 0.85 * g;
        if form == Form::Tree && fruit_size > 0.0 && p >= 2.8 {
            fruit_art(pm, ts, gr, gi, add(c.at(0.75 * g), (side * nest_r * 0.25, nest_r * 0.35)), fruit, fruit_size * 0.55 * g);
        }
        if matches!(form, Form::Tree | Form::Vine | Form::Tufts) && !kind_is_clover(gi.kind) && flower_k > 0.0 && !odd {
            big_flower(pm, gr.swing(ts), gr, gi, add(c.at(0.55 * g), (-side * nest_r * 0.2, -nest_r * 0.15)), (3.6 + 1.0 * p) * flower_k * g);
        }
        if form == Form::Vine && p >= 1.2 {
            let k = smooth(clamp01((p - 1.2) / 0.8)) * g;
            let from = c.at(0.5 * g);
            let end = add(from, (side * 5.0 * k, (22.0 + 8.0 * p) * k));
            let end = (end.0, end.1.min(SOIL.1 - 8.0));
            let strand = Curve { a: from, c: add(from, (-side * 10.0 * k, 12.0 * k)), b: end };
            stalk(pm, ts, strand.path_to(1.0), 1.6, brush);
            for a in [-0.9f32, 0.9] {
                leaf(pm, ts, strand.at(0.6), a + 1.57 * side, 8.0 * k, 4.0 * k, leaves);
            }
            ellipse_at(pm, ts, add(end, (0.0, 2.5 * k)), (2.5 * k, 2.5 * k), 0.0, Some(brush), col(WHITE, 0.0));
        }
        if p >= 3.4 && !matches!(form, Form::Caps | Form::Shards | Form::Fronds | Form::Arms) {
            let k = smooth(clamp01((p - 3.4) / 0.9)) * g;
            let from = c.at(0.55 * g);
            let twig = Curve { a: from, c: add(from, (side * 8.0 * k, -12.0 * k)), b: add(from, (-side * 6.0 * k, -26.0 * k)) };
            stalk(pm, ts, twig.path_to(1.0), 1.2, brush);
            for a in [-0.8f32, 0.8] {
                leaf(pm, ts, twig.b, a, 9.0 * k, 5.0 * k, leaves);
            }
            if fruit_size > 0.0 && !matches!(form, Form::Heads | Form::Pads) {
                fruit_art(pm, ts, gr, gi, add(twig.b, (0.0, -fruit.ry * fruit_size * 0.35 * k)), fruit, fruit_size * 0.5 * k);
            }
        }
        if p >= 4.6 && i % 3 == 0 && matches!(form, Form::Tree | Form::Vine) {
            let k = smooth(clamp01((p - 4.6) / 0.8)) * g;
            let from = c.at(0.8 * g);
            let size = fruit_size * 0.6 * k;
            string(pm, ts, from, (from.0, from.1 + 22.0 * k));
            fruit_art(pm, ts, gr, gi, (from.0, from.1 + 22.0 * k + fruit.ry * size), fruit, size);
        }
        if p >= 3.8 && !matches!(form, Form::Caps | Form::Shards | Form::Fronds | Form::Arms) {
            let k = smooth(clamp01((p - 3.8) / 0.8)) * g;
            let at = c.at(0.9 * g);
            for a in [-1.1f32, -0.55, 0.0, 0.55, 1.1] {
                leaf(pm, ts, at, a + 0.3 * side, 16.0 * k, 8.5 * k, leaves);
            }
        }
    }
    giant_crown(pm, ts, gr, gi, fruit);
}

fn kind_is_clover(kind: PlantKind) -> bool {
    kind == PlantKind::FourLeafClover
}

/// The top of the leader: the biggest fruit or flower, with a glow and orbiting stars at the last stages.
fn giant_crown(pm: &mut PixmapMut<'_>, ts: Transform, gr: &Grow, gi: &Giant, fruit: &Fruit) {
    let open = gi.crown_open();
    if open <= 0.0 {
        return;
    }
    let (cx, cy) = gi.crown(gr);
    let p = gi.p;
    let leaves = gr.leaf(gi.spec.leaf);
    let size = gi.fruit_size(fruit, 1.0 + 0.4 * p, 34.0) * open;
    if p >= 5.2 {
        let glow = smooth(clamp01((p - 5.2) / 0.8)) * (0.75 + 0.25 * (gr.t * 2.0).sin());
        let tone = if gr.rare == RareVariant::Golden { [255, 226, 120] } else { [255, 244, 190] };
        for (k, a) in [(1.0f32, 0.1f32), (1.7, 0.07), (2.4, 0.05)] {
            ellipse_at(pm, ts, (cx, cy), (22.0 * k, 22.0 * k), 0.0, None, col(tone, a * glow));
        }
    }
    match gi.spec.form {
        Form::Heads => sun_head(pm, ts, (cx, cy), (8.0 + 3.0 * p) * open, 0.25 + gr.face * 0.6, gr),
        Form::Pads => {
            lotus_pad(pm, ts, (cx, cy + 6.0 * open), (16.0 + 3.0 * p) * open, (7.0 + 1.2 * p) * open, 0.0, leaves);
            big_flower(pm, gr.swing(ts), gr, gi, (cx, cy - 4.0 * open), (10.0 + 2.2 * p) * open);
        }
        Form::Fronds => {
            for (dx, dy) in [(-6.0f32, 8.0f32), (6.0, 9.0), (0.0, 14.0)] {
                fruit_art(pm, ts, gr, gi, (cx + dx * (0.6 + 0.2 * p) * open, cy + dy * (0.6 + 0.2 * p) * open), fruit, size * 0.75);
            }
        }
        Form::Caps => {
            let rgb = gr.sheen(mix([226, 58, 58], WILT, 0.3 * gr.droop), 0.5, 0.2);
            giant_toadstool(pm, gr.swing(ts), (cx, SOIL.1), SOIL.1 - cy, ((20.0 + 5.5 * p) * open, (14.0 + 2.6 * p) * open), rgb);
        }
        Form::Shards => {
            let b = (cx, cy);
            giant_shard(pm, ts, gr, (0.0, SOIL.1 + 1.0), b, (7.0 + 2.6 * p) * open, 0);
            let gem = Fruit { c: (cx, cy - 22.0 * open), rx: fruit.rx, ry: fruit.ry };
            fruit_art(pm, ts, gr, gi, gem.c, &gem, size * 0.7);
        }
        Form::Culms => {
            for a in [-0.9f32, -0.45, 0.0, 0.45, 0.9] {
                leaf(pm, ts, (cx, cy), a, (14.0 + 2.4 * p) * open, (3.0 + 0.4 * p) * open, leaves);
            }
            big_flower(pm, gr.swing(ts), gr, gi, (cx, cy - 6.0 * open), 5.0 * open);
        }
        _ if kind_is_clover(gi.kind) => {
            clover_leaf(pm, ts, (cx, cy), 0.785, (9.0 + 2.4 * p) * open, leaves);
        }
        _ => {
            for a in [-1.2f32, -0.6, 0.0, 0.6, 1.2] {
                leaf(pm, ts, (cx, cy + 6.0 * open), a, (13.0 + 2.6 * p) * open, (6.0 + 1.0 * p) * open, leaves);
            }
            let hang = if gi.spec.form == Form::Arms { -0.6 } else { 0.5 };
            fruit_art(pm, ts, gr, gi, (cx, cy + fruit.ry * size * hang), fruit, size);
        }
    }
    if p >= 5.2 {
        let k = smooth(clamp01((p - 5.2) / 0.8));
        for i in 0..4 {
            let a = gr.t * 0.8 + i as f32 * TAU / 4.0;
            star(pm, ts, (cx + a.cos() * 34.0, cy + a.sin() * 22.0), (3.0 + (gr.t * 3.0 + i as f32).sin()) * k, col(if i % 2 == 0 { [255, 240, 140] } else { [186, 230, 255] }, 0.95));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garden::RareVariant;
    use tiny_skia::Pixmap;

    const SCALE: f32 = 1.0;

    fn view(plant: PlantKind, growth: f32) -> PotView {
        PotView { plant, growth, freshness: 1.0, t: 0.8, sparkle: None, rain: None, apricot_branch: false, butterfly: false, ..PotView::default() }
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

    fn looked(kind: PlantKind, growth: f32, seed: u32, rare: RareVariant) -> PotView {
        PotView { look: crate::garden::PlantLook { seed, rare }, ..view(kind, growth) }
    }

    fn busy_fx() -> crate::garden_play::GardenFx {
        use crate::garden_play::{Friend, FriendFx, GardenFx, PestFx, WeedFx};
        GardenFx {
            rustle: 1.0,
            wobble: 1.0,
            lean: -0.7,
            face: 0.8,
            falling: Some(0.5),
            pests: [Some(PestFx { at: PointF::new(-20.0, -80.0), flicked: None }), Some(PestFx { at: PointF::new(22.0, -70.0), flicked: Some(0.4) }), None],
            friends: [Some(FriendFx { kind: Friend::Bee, at: PointF::new(30.0, -90.0), t: 2.0 }), Some(FriendFx { kind: Friend::Snail, at: PointF::new(-24.0, -52.0), t: 3.0 })],
            weeds: [Some(WeedFx { at: PointF::new(-10.0, -49.0), pull: 0.0 }), Some(WeedFx { at: PointF::new(12.0, -49.0), pull: 0.6 }), None],
        }
    }

    #[test]
    fn every_plant_stage_and_seed_draws_inside_the_layer_bounds() {
        let looks = [(0, RareVariant::None), (1, RareVariant::None), (0xDEAD_BEEF, RareVariant::None), (77, RareVariant::Golden), (5, RareVariant::Rainbow)];
        for kind in PlantKind::ALL {
            for i in 0..=12 {
                for (seed, rare) in looks {
                    for with_fx in [false, true] {
                        let mut v = looked(kind, i as f32 * 0.5, seed, rare);
                        v.freshness = if i % 2 == 0 { 1.0 } else { DROOP_FRESHNESS };
                        if with_fx {
                            v.fx = busy_fx();
                        }
                        let (pm, base) = paint(&v);
                        let bb = bbox(&pm).expect("drawn");
                        let layer = bounds(base, SCALE);
                        assert_eq!(layer.intersection(&bb), Some(bb), "{kind:?} g={} seed={seed} {rare:?} fx={with_fx}: {bb:?} vs {layer:?}", v.growth);
                    }
                }
            }
        }
    }

    #[test]
    fn the_seed_changes_the_picture_and_seed_zero_is_the_plain_look() {
        for kind in PlantKind::ALL {
            for g in [3.0, 6.0] {
                let plain = paint(&view(kind, g)).0;
                assert_eq!(plain.data(), paint(&looked(kind, g, 0, RareVariant::None)).0.data(), "{kind:?}: seed 0 is the original drawing");
                let (a, b) = (paint(&looked(kind, g, 7, RareVariant::None)).0, paint(&looked(kind, g, 4242, RareVariant::None)).0);
                assert!(diff(&plain, &a) > 0.02 && diff(&a, &b) > 0.02, "{kind:?} g={g}: seeds look alike ({:.3}, {:.3})", diff(&plain, &a), diff(&a, &b));
            }
        }
    }

    #[test]
    fn rare_variants_look_different() {
        for kind in PlantKind::ALL {
            let plain = paint(&looked(kind, 6.0, 9, RareVariant::None)).0;
            let golden = paint(&looked(kind, 6.0, 9, RareVariant::Golden)).0;
            let rainbow = paint(&looked(kind, 6.0, 9, RareVariant::Rainbow)).0;
            assert!(diff(&plain, &golden) > 0.05, "{kind:?} golden fruit");
            assert!(diff(&plain, &rainbow) > 0.05, "{kind:?} rainbow");
            assert!(diff(&golden, &rainbow) > 0.05, "{kind:?} golden vs rainbow");
        }
    }

    #[test]
    fn interaction_effects_draw_and_rest_when_the_fx_is_empty() {
        for kind in PlantKind::ALL {
            let plain = view(kind, 5.0);
            let mut busy = plain;
            busy.fx = busy_fx();
            assert!(diff(&paint(&plain).0, &paint(&busy).0) > 0.1, "{kind:?} fx visible");
            let mut rest = plain;
            rest.fx = crate::garden_play::GardenFx::default();
            assert_eq!(paint(&plain).0.data(), paint(&rest).0.data());
        }
        let mut sun = view(PlantKind::Sunflower, 5.5);
        let straight = paint(&sun).0;
        sun.fx.face = -1.0;
        assert!(diff(&straight, &paint(&sun).0) > 0.1, "the sunflower turns its head");
    }

    #[test]
    fn bad_fx_and_look_numbers_never_panic() {
        let nan = f32::NAN;
        let mut v = looked(PlantKind::Rose, 6.0, 3, RareVariant::Golden);
        v.fx = crate::garden_play::GardenFx { rustle: nan, wobble: f32::INFINITY, lean: nan, face: f32::NEG_INFINITY, falling: Some(nan), ..busy_fx() };
        v.fx.pests[0] = Some(crate::garden_play::PestFx { at: PointF::new(nan, nan), flicked: Some(nan) });
        v.fx.weeds[0] = Some(crate::garden_play::WeedFx { at: PointF::new(0.0, -49.0), pull: nan });
        v.fx.friends[0] = None;
        for kind in PlantKind::ALL {
            v.plant = kind;
            let (mut pm, base) = canvas();
            draw(&mut pm.as_mut(), &v, base, SCALE);
            draw(&mut pm.as_mut(), &v, base, f32::NAN);
            assert!(fruit_rect(&v, base, 1.0).is_some());
        }
    }

    #[test]
    fn the_layer_fits_the_biggest_plant_at_the_largest_garden_scale() {
        let top = PointF::new(0.0, 0.0);
        let b = bounds(top, 2.5);
        assert!(b.height() >= (BOX_H + BUTTERFLY_MARGIN) * 2.5 && b.width() >= (BOX_W + 2.0 * BUTTERFLY_MARGIN) * 2.5);
        let mut v = view(PlantKind::Bamboo, 6.0);
        v.butterfly = true;
        let mut pm = Pixmap::new(b.width().ceil() as u32 + 4, b.height().ceil() as u32 + 4).expect("pixmap");
        let base = PointF::new(-b.left + 2.0, -b.top + 2.0);
        draw(&mut pm.as_mut(), &v, base, 2.5);
        let bb = bbox(&pm).expect("drawn");
        assert_eq!(bounds(base, 2.5).inflate(1.0).intersection(&bb), Some(bb));
        let rect = fruit_rect(&v, base, 2.5).expect("shoot");
        assert_eq!(bounds(base, 2.5).intersection(&rect), Some(rect));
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

    fn fingerprint(pm: &Pixmap) -> u64 {
        pm.data().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
    }

    fn golden_view(kind: PlantKind) -> PotView {
        PotView { butterfly: true, sparkle: Some(0.4), t: 1.7, fx: busy_fx(), ..looked(kind, 5.6, 11, RareVariant::None) }
    }

    /// Fingerprints of the 0.3.0 art (lit leaves, leaf canopies, shaded fruit); update them only for a deliberate change of the plant art.
    const GOLDEN: [u64; 21] = [
        0x9adc21fafd47446c, 0x159a65001089eeca, 0xfa8eb9d5b8a5b09b, 0xbd3c54d2316a4be0, 0xd0f6701f713d4594, 0x28bd48576a013a8b, 0x94de43a37cd8c7b6,
        0x7073a09413159060, 0xd7031b8fee5022f6, 0x93737d6566cc9695, 0x2836a1abad92c8ec, 0x89731a2108173a00, 0x594e41caa3408fce, 0x0b7e091dcbba04b1,
        0x3d13622b595adc58, 0xccfe06a54ac4ac46, 0xc9d955276c78b54a, 0x15a74b62edf56a20, 0xdb2d247d0f92629c, 0xbe6db00fe3e6a34f, 0x67169a88ecb384c0,
    ];

    #[test]
    fn giant_zero_draws_byte_identical_to_the_ordinary_plant() {
        for (kind, golden) in PlantKind::ALL.into_iter().zip(GOLDEN) {
            assert_eq!(fingerprint(&paint(&golden_view(kind)).0), golden, "{kind:?}");
        }
        let b = bounds(PointF::new(40.0, 300.0), 1.6);
        assert_eq!(bounds_giant(PointF::new(40.0, 300.0), 1.6, 0.0, 1000.0), b);
    }

    const WORK_PX: f32 = 700.0;

    /// A canvas the size of the giant's own layer; returns the pixmap, the pot base inside it and the layer rect around that base.
    fn giant_canvas(giant: f32, scale: f32) -> (Pixmap, PointF, RectF) {
        let b = bounds_giant(PointF::new(0.0, 0.0), scale, giant, WORK_PX);
        let pm = Pixmap::new(b.width().ceil() as u32 + 4, b.height().ceil() as u32 + 4).expect("pixmap");
        let base = PointF::new(-b.left + 2.0, -b.top + 2.0);
        (pm, base, bounds_giant(base, scale, giant, WORK_PX))
    }

    fn paint_giant(v: &PotView, scale: f32) -> (Pixmap, PointF, RectF) {
        let (mut pm, base, layer) = giant_canvas(v.giant, scale);
        draw(&mut pm.as_mut(), v, base, scale);
        (pm, base, layer)
    }

    #[test]
    fn every_plant_at_every_giant_stage_draws_inside_the_layer() {
        for kind in PlantKind::ALL {
            for giant in [0.3, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0] {
                for scale in [1.0, 1.6] {
                    let v = PotView { giant, butterfly: true, sparkle: Some(0.5), rain: Some(1.0), t: 2.3, fx: busy_fx(), ..looked(kind, 6.0, 7, RareVariant::Rainbow) };
                    let (pm, _, layer) = paint_giant(&v, scale);
                    let bb = bbox(&pm).expect("drawn");
                    assert_eq!(layer.inflate(1.0).intersection(&bb), Some(bb), "{kind:?} giant {giant} scale {scale}: {bb:?} vs {layer:?}");
                }
            }
        }
    }

    #[test]
    fn a_giant_grows_taller_and_gains_detail_with_every_stage() {
        for kind in PlantKind::ALL {
            let mut previous: Option<(Pixmap, f32)> = None;
            for giant in [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0] {
                let v = PotView { giant, ..looked(kind, 6.0, 7, RareVariant::None) };
                let (pm, base, _) = paint_giant(&v, 1.0);
                let top = base.y - bbox(&pm).expect("drawn").top;
                if let Some((before, before_top)) = &previous {
                    assert!(top >= *before_top - 0.5, "{kind:?} giant {giant} shrank: {top} after {before_top}");
                    let (a, b) = (before.data(), pm.data());
                    let changed = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(x, y)| x != y).count();
                    assert!(changed > 400 || a.len() != b.len(), "{kind:?} giant {giant} adds visible detail ({changed} px)");
                }
                previous = Some((pm, top));
            }
            let (top_stage, _) = previous.expect("drawn");
            let (ordinary, _) = paint(&view(kind, 6.0));
            assert!(top_stage.height() > ordinary.height() + 200, "{kind:?}: a top giant towers over the pot");
        }
    }

    #[test]
    fn the_layer_of_a_giant_never_passes_the_work_area_share() {
        for work in [500.0f32, 800.0, 1080.0, 1600.0, 2400.0] {
            for scale in [1.0f32, 1.6, 2.4] {
                let b = bounds_giant(PointF::new(0.0, 0.0), scale, 6.0, work);
                let drawn = -b.top / scale - BUTTERFLY_MARGIN;
                let cap = (crate::garden::GIANT_WORK_AREA_SHARE * work / scale).max(BOX_H);
                assert!(drawn <= cap + 1e-3, "work {work} scale {scale}: {drawn} vs {cap}");
                let mut last = BOX_H;
                for giant in [0.0, 1.0, 2.5, 4.0, 6.0] {
                    let h = -bounds_giant(PointF::new(0.0, 0.0), scale, giant, work).top / scale - BUTTERFLY_MARGIN;
                    assert!(h >= last - 1e-3);
                    last = h;
                }
            }
        }
    }

    #[test]
    fn the_main_fruit_of_a_giant_is_inside_its_layer_and_drawn() {
        for kind in PlantKind::ALL {
            let v = PotView { giant: 4.0, ..view(kind, 6.0) };
            let (pm, base, layer) = paint_giant(&v, 1.0);
            let r = fruit_rect_giant(&v, base, 1.0, WORK_PX).expect("ripe fruit");
            assert_eq!(layer.intersection(&r), Some(r), "{kind:?}");
            assert!(r.width() > fruit_rect(&view(kind, 6.0), base, 1.0).expect("ripe fruit").width(), "{kind:?} bigger than an ordinary fruit");
            assert!(alpha(&pm, r.center().x, r.center().y) > 200, "{kind:?}");
        }
    }

    #[test]
    fn thirty_pots_draw_inside_the_box_and_each_looks_different() {
        let (w, h) = logical_size();
        let pots: Vec<Pixmap> = crate::pots::PotId::all()
            .map(|pot| {
                let (pm, base) = paint(&PotView { pot, t: 1.3, ..view(PlantKind::Watermelon, 0.0) });
                let bb = bbox(&pm).expect("pot drawn");
                let boxr = RectF::new(base.x - w * 0.5, base.y - h, base.x + w * 0.5, base.y + 1.0).inflate(1.5);
                assert_eq!(boxr.intersection(&bb), Some(bb), "pot {pot:?}: {bb:?}");
                pm
            })
            .collect();
        for (i, a) in pots.iter().enumerate() {
            for (j, b) in pots.iter().enumerate().skip(i + 1) {
                assert!(diff(a, b) > 0.15, "pots {i} and {j} look alike");
            }
        }
    }

    /// Review sheet: the 30 pots in a grid, animated styles at two moments.
    #[test]
    #[ignore]
    fn garden_pots() {
        let (cw, ch) = (BOX_W + 8.0, 70.0);
        let mut sheet = Pixmap::new((cw * 10.0) as u32, (ch * 3.0) as u32 + 8).expect("sheet");
        sheet.fill(Color::from_rgba8(236, 240, 244, 255));
        for pot in crate::pots::PotId::all() {
            let (col_i, row) = (usize::from(pot.0) % 10, usize::from(pot.0) / 10);
            let v = PotView { pot, t: 0.9 + 1.7 * (col_i % 2) as f32, ..view(PlantKind::Watermelon, 0.0) };
            draw(&mut sheet.as_mut(), &v, PointF::new(cw * (col_i as f32 + 0.5), ch * (row as f32 + 1.0)), 1.0);
        }
        render::save_png_sheet(&sheet, "garden_pots").expect("sheet written");
    }

    /// Review sheet for one plant at giant 0, 2, 4 and 6 (scale 0.5).
    fn giant_sheet(kind: PlantKind) {
        let scale = 0.5;
        let stages = [0.0, 2.0, 4.0, 6.0];
        let cells: Vec<(Pixmap, f32)> = stages
            .iter()
            .map(|&giant| {
                let v = PotView { giant, pot: crate::pots::PotId(u8::try_from(kind as usize % 30).unwrap_or(0)), ..looked(kind, 6.0, 9, RareVariant::None) };
                let (pm, _, _) = paint_giant(&v, scale);
                (pm, giant)
            })
            .collect();
        let (w, h) = (cells.iter().map(|(pm, _)| pm.width()).sum::<u32>() + 8, cells.iter().map(|(pm, _)| pm.height()).max().unwrap_or(1));
        let mut sheet = Pixmap::new(w, h).expect("sheet");
        sheet.fill(Color::from_rgba8(236, 240, 244, 255));
        let mut x = 4;
        for (pm, _) in &cells {
            sheet.draw_pixmap(x, (h - pm.height()) as i32, pm.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
            x += pm.width() as i32;
        }
        render::save_png_sheet(&sheet, &format!("garden_giant_{}", kind.as_str())).expect("sheet written");
    }

    #[test]
    #[ignore]
    fn garden_giant_sheets() {
        for kind in PlantKind::ALL {
            giant_sheet(kind);
        }
    }

    /// Review sheet: every plant at the seven stages for seed 0, two other seeds, golden and rainbow; plus overviews, extras, held fruit and an interaction frame.
    #[test]
    #[ignore]
    fn sheet_garden() {
        let stages = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let (cw, ch) = (BOX_W + 16.0, BOX_H + 16.0);
        let looks = [(0, RareVariant::None), (11, RareVariant::None), (222, RareVariant::None), (33, RareVariant::Golden), (44, RareVariant::Rainbow)];
        for kind in PlantKind::ALL {
            let mut sheet = Pixmap::new((cw * stages.len() as f32) as u32, (ch * looks.len() as f32) as u32).expect("sheet");
            sheet.fill(Color::from_rgba8(236, 240, 244, 255));
            for (i, &g) in stages.iter().enumerate() {
                for (row, &(seed, rare)) in looks.iter().enumerate() {
                    let base = PointF::new(cw * (i as f32 + 0.5), ch * (row as f32 + 1.0) - 8.0);
                    draw(&mut sheet.as_mut(), &looked(kind, g, seed, rare), base, 1.0);
                }
            }
            render::save_png_sheet(&sheet, &format!("garden_{}", kind.as_str())).expect("sheet written");
        }
        let overview_g = [1.5, 3.0, 4.6, 6.0];
        for (part, kinds) in [PlantKind::ALL[..11].to_vec(), PlantKind::ALL[11..].to_vec()].into_iter().enumerate() {
            let rows = overview_g.len() + 2;
            let mut sheet = Pixmap::new((cw * kinds.len() as f32) as u32, (ch * rows as f32) as u32).expect("sheet");
            sheet.fill(Color::from_rgba8(236, 240, 244, 255));
            for (col_i, &kind) in kinds.iter().enumerate() {
                for (row, &g) in overview_g.iter().enumerate() {
                    draw(&mut sheet.as_mut(), &view(kind, g), PointF::new(cw * (col_i as f32 + 0.5), ch * (row as f32 + 1.0) - 8.0), 1.0);
                }
                for (row, rare) in [RareVariant::Golden, RareVariant::Rainbow].into_iter().enumerate() {
                    let base = PointF::new(cw * (col_i as f32 + 0.5), ch * ((overview_g.len() + row) as f32 + 1.0) - 8.0);
                    draw(&mut sheet.as_mut(), &looked(kind, 6.0, 5, rare), base, 1.0);
                }
            }
            render::save_png_sheet(&sheet, &format!("garden_overview_{part}")).expect("sheet written");
        }
        let mut interaction = Pixmap::new((cw * 3.0) as u32, ch as u32).expect("sheet");
        interaction.fill(Color::from_rgba8(236, 240, 244, 255));
        for (i, kind) in [PlantKind::Orange, PlantKind::Sunflower, PlantKind::Rose].into_iter().enumerate() {
            let v = PotView { fx: busy_fx(), ..view(kind, 5.5) };
            draw(&mut interaction.as_mut(), &v, PointF::new(cw * (i as f32 + 0.5), ch - 8.0), 1.0);
        }
        render::save_png_sheet(&interaction, "garden_interaction").expect("sheet written");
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
        let mut fruit = Pixmap::new(PlantKind::ALL.len() as u32 * 60, 60).expect("sheet");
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
