//! Chapter 7 trip-day postcard: a sea scene with Giọt in sunglasses and a few handwritten lines (Segoe Print, UI fallback).
//! The card has no buttons: on a trip-day reminder the show pairs it with a button-only bubble (`BubbleSpec` with empty text) whose `speaker_box` is the card.

use crate::character::accessory::AccessoryKind;
use crate::character::expression::{self, Expression, ExpressionParams};
use crate::character::{Character, DrawParams, Pose};
use crate::geom::{PointF, RectF};
use crate::render::text::{Face, Fonts, TextStyle};
use crate::render::{circle, fill, rgba, rounded_rect, stroke};
use std::f32::consts::TAU;
use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, PixmapMut, Point, SpreadMode, Transform};

// Card geometry in logical px.
const CARD_W: f32 = 300.0;
const CARD_H: f32 = 226.0;
/// Room around the card for its shadow.
const MARGIN: f32 = 6.0;
const PHOTO_INSET: f32 = 10.0;
const PHOTO_W: f32 = CARD_W - 2.0 * PHOTO_INSET;
const PHOTO_H: f32 = 128.0;
const HORIZON: f32 = 0.5;
/// Sun ray tips, from the sun's center.
const SUN_REACH: f32 = 21.5;
/// Cloud puffs (dx, dy, r) around a center that sways sideways by up to `CLOUD_SWAY`.
const CLOUD_PUFFS: [(f32, f32, f32); 5] = [(-11.0, 2.0, 7.0), (0.0, -3.0, 9.0), (11.0, 1.0, 7.5), (4.0, 4.0, 6.0), (-4.0, 4.0, 6.0)];
const CLOUD_SWAY: f32 = 3.0;
const GULL_HALF_W: f32 = 5.5;
/// Gull centers stay in this band (shares of the photo): above the umbrella's crown and left of the stamp.
const GULL_BAND_X: (f32, f32) = (0.04, 0.8);
const GULL_BAND_Y: (f32, f32) = (0.08, 0.18);
const GULL_SPACING: f32 = 14.0;
/// Clear sky kept between a gull's wing tip and the sun's rays or the cloud.
const SKY_GAP: f32 = 2.0;
const SHORE: f32 = 0.76;
/// Giọt's height as a share of the photo height.
const GIOT_HEIGHT: f32 = 0.6;
const TEXT_INSET_X: f32 = 18.0;
const TEXT_GAP_TOP: f32 = 7.0;
const TEXT_GAP_BOTTOM: f32 = 9.0;
const TEXT_PX_MAX: f32 = 15.0;
const TEXT_PX_MIN: f32 = 9.0;
/// Segoe Print's own line gap is loose; rows sit closer, like handwriting on ruled lines.
const ROW_PITCH_EM: f32 = 1.45;
const BASELINE_IN_ROW: f32 = 0.74;

const SUNGLASSES: [AccessoryKind; 1] = [AccessoryKind::Sunglasses];
/// Umbrella stripe pairs (color, white).
const UMBRELLAS: [[u8; 3]; 3] = [[236, 94, 96], [74, 146, 228], [246, 182, 52]];

#[derive(Clone, Debug, PartialEq)]
pub struct PostcardSpec {
    /// 1..=3 short lines, already expanded and NFC.
    pub lines: Vec<String>,
    /// Varies waves/sun/gulls between postcards.
    pub seed: u32,
}

/// Handwriting fitted at one scale: build it once per card and scale with `layout` (wrapping allocates), draw every frame with `draw_with_layout`.
#[derive(Clone, Debug, PartialEq)]
pub struct PostcardLayout {
    /// Handwriting size in px.
    pub px: f32,
    pub rows: Vec<String>,
    pub scale: f32,
}

/// Card size in logical px (width, height).
pub fn logical_size() -> (f32, f32) {
    (CARD_W + 2.0 * MARGIN, CARD_H + 2.0 * MARGIN)
}

/// Draws the whole card at `scale` filling the pixmap; `giot` is drawn with sunglasses via its own `draw`.
pub fn draw(pm: &mut PixmapMut<'_>, spec: &PostcardSpec, giot: &dyn Character, fonts: &mut Fonts, scale: f32, t: f32) {
    let layout = layout(spec, fonts, scale);
    draw_with_layout(pm, spec, &layout, giot, fonts, t);
}

/// The lines of `spec` at the largest handwriting size (down to `TEXT_PX_MIN`) whose rows fit the card's text area; rows that still do not fit at the minimum size are dropped.
pub fn layout(spec: &PostcardSpec, fonts: &mut Fonts, scale: f32) -> PostcardLayout {
    let area = text_rect();
    let (px, rows) = fit_rows(fonts, &spec.lines, area.width() * scale, area.height() * scale, scale);
    PostcardLayout { px, rows, scale }
}

/// `draw` with the handwriting already fitted by `layout`: nothing is wrapped and the text path allocates nothing once the glyph cache is warm.
pub fn draw_with_layout(pm: &mut PixmapMut<'_>, spec: &PostcardSpec, layout: &PostcardLayout, giot: &dyn Character, fonts: &mut Fonts, t: f32) {
    draw_card(pm, spec, layout, giot, expression::params(Expression::Happy), fonts, t);
}

fn card_rect() -> RectF {
    RectF::from_xywh(MARGIN, MARGIN, CARD_W, CARD_H)
}

fn photo_rect() -> RectF {
    let card = card_rect();
    RectF::from_xywh(card.left + PHOTO_INSET, card.top + PHOTO_INSET, CARD_W - 2.0 * PHOTO_INSET, PHOTO_H)
}

fn text_rect() -> RectF {
    let card = card_rect();
    RectF::new(card.left + TEXT_INSET_X, photo_rect().bottom + TEXT_GAP_TOP, card.right - TEXT_INSET_X, card.bottom - TEXT_GAP_BOTTOM)
}

/// Per-postcard choices drawn from the seed (the same card looks the same every frame).
/// Positions are shares of the photo width; the umbrella stays left because the stamp holds the top-right corner.
struct Scenery {
    sun_x: f32,
    cloud_x: f32,
    umbrella_x: f32,
    umbrella: [u8; 3],
    giot_x: f32,
    gulls: [(f32, f32); 3],
    gull_count: usize,
    wave_phase: f32,
    starfish_x: f32,
}

impl Scenery {
    fn new(seed: u32) -> Scenery {
        let mut rng = fastrand::Rng::with_seed(seed as u64);
        let mut between = |lo: f32, hi: f32| lo + rng.f32() * (hi - lo);
        let sun_x = between(0.3, 0.58);
        let cloud_x = if sun_x > 0.44 { between(0.09, 0.2) } else { between(0.54, 0.64) };
        let umbrella_x = between(0.12, 0.18);
        let giot_x = between(0.45, 0.53);
        let starfish_x = between(0.68, 0.8);
        let wave_phase = between(0.0, TAU);
        let sun_clear = (SUN_REACH + SKY_GAP + GULL_HALF_W) / PHOTO_W;
        let cloud_clear = (cloud_half_width() + CLOUD_SWAY + SKY_GAP + GULL_HALF_W) / PHOTO_W;
        let (lo, hi) = widest_gap(GULL_BAND_X, [(sun_x - sun_clear, sun_x + sun_clear), (cloud_x - cloud_clear, cloud_x + cloud_clear)]);
        let spacing = GULL_SPACING / PHOTO_W;
        let fits = ((hi - lo) / spacing).floor() as usize + 1;
        let wanted = if between(0.0, 1.0) < 0.5 { 2 } else { 3 };
        let gull_count = fits.min(wanted);
        let first = between(lo, hi - spacing * (gull_count - 1) as f32);
        let mut gulls = [(0.0, 0.0); 3];
        for (i, g) in gulls.iter_mut().enumerate() {
            *g = (first + spacing * i as f32, between(GULL_BAND_Y.0, GULL_BAND_Y.1));
        }
        let umbrella = UMBRELLAS[rng.usize(..UMBRELLAS.len())];
        Scenery { sun_x, cloud_x, umbrella_x, umbrella, giot_x, gulls, gull_count, wave_phase, starfish_x }
    }
}

fn cloud_half_width() -> f32 {
    CLOUD_PUFFS.iter().map(|&(dx, _, r)| dx.abs() + r).fold(0.0, f32::max)
}

/// The widest stretch of `band` that no `blocked` interval covers.
fn widest_gap(band: (f32, f32), mut blocked: [(f32, f32); 2]) -> (f32, f32) {
    blocked.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best = (band.0, band.0);
    let mut from = band.0;
    for (lo, hi) in blocked.into_iter().chain([(band.1, band.1)]) {
        let gap = (from, lo.min(band.1));
        if gap.1 - gap.0 > best.1 - best.0 {
            best = gap;
        }
        from = from.max(hi);
    }
    best
}

fn draw_card(pm: &mut PixmapMut<'_>, spec: &PostcardSpec, layout: &PostcardLayout, giot: &dyn Character, expr: ExpressionParams, fonts: &mut Fonts, t: f32) {
    let scale = layout.scale;
    let ts = Transform::from_scale(scale, scale);
    let scene = Scenery::new(spec.seed);
    let card = card_rect();
    if let Some(path) = rounded_rect(&card, 8.0) {
        fill(pm, &path, rgba(20, 40, 70, 28), ts.pre_translate(0.0, 1.0));
        fill(pm, &path, rgba(20, 40, 70, 40), ts.pre_translate(0.0, 2.5));
        fill(pm, &path, rgba(255, 250, 238, 255), ts);
        stroke(pm, &path, rgba(222, 206, 178, 255), 1.0, ts);
    }
    let photo = photo_rect();
    draw_sky(pm, &photo, &scene, ts, t);
    draw_sea(pm, &photo, &scene, ts, t);
    draw_beach(pm, &photo, &scene, ts, t);
    draw_giot(pm, &photo, &scene, giot, expr, scale, t);
    if let Some(r) = tiny_skia::Rect::from_ltrb(photo.left, photo.top, photo.right, photo.bottom) {
        stroke(pm, &PathBuilder::from_rect(r), rgba(60, 50, 40, 40), 0.8, ts);
    }
    draw_stamp(pm, &photo, ts);
    draw_handwriting(pm, layout, fonts);
    let card = card_rect();
    if let Some(heart) = heart(card.right - 11.0, card.bottom - 11.0, 4.0) {
        fill(pm, &heart, rgba(236, 112, 128, 230), ts);
    }
}

fn vertical_gradient(pm: &mut PixmapMut<'_>, rect: &RectF, top: Color, bottom: Color, ts: Transform) {
    let Some(r) = tiny_skia::Rect::from_ltrb(rect.left, rect.top, rect.right, rect.bottom) else { return };
    let path = PathBuilder::from_rect(r);
    let stops = vec![GradientStop::new(0.0, top), GradientStop::new(1.0, bottom)];
    match LinearGradient::new(Point::from_xy(0.0, rect.top), Point::from_xy(0.0, rect.bottom), stops, SpreadMode::Pad, Transform::identity()) {
        Some(shader) => {
            let paint = Paint { shader, anti_alias: true, ..Paint::default() };
            pm.fill_path(&path, &paint, FillRule::Winding, ts, None);
        }
        None => fill(pm, &path, top, ts),
    }
}

fn draw_sky(pm: &mut PixmapMut<'_>, photo: &RectF, scene: &Scenery, ts: Transform, t: f32) {
    let horizon = photo.top + photo.height() * HORIZON;
    vertical_gradient(pm, &RectF::new(photo.left, photo.top, photo.right, horizon), rgba(104, 184, 236, 255), rgba(204, 236, 250, 255), ts);

    let sun = PointF::new(photo.left + photo.width() * scene.sun_x, photo.top + 30.0);
    if let Some(glow) = circle(sun.x, sun.y, 21.0) {
        fill(pm, &glow, rgba(255, 255, 255, 80), ts);
    }
    let mut rays = PathBuilder::new();
    for i in 0..8 {
        let a = i as f32 * TAU / 8.0 + t * 0.35;
        rays.move_to(sun.x + a.cos() * 16.5, sun.y + a.sin() * 16.5);
        rays.line_to(sun.x + a.cos() * SUN_REACH, sun.y + a.sin() * SUN_REACH);
    }
    if let Some(rays) = rays.finish() {
        stroke(pm, &rays, rgba(255, 200, 80, 230), 2.2, ts);
    }
    if let Some(disc) = circle(sun.x, sun.y, 12.5) {
        fill(pm, &disc, rgba(255, 204, 78, 255), ts);
    }

    let cloud = PointF::new(photo.left + photo.width() * scene.cloud_x + (t * 0.3).sin() * CLOUD_SWAY, photo.top + 24.0);
    let mut puff = PathBuilder::new();
    for (dx, dy, r) in CLOUD_PUFFS {
        puff.push_circle(cloud.x + dx, cloud.y + dy, r);
    }
    if let Some(puff) = puff.finish() {
        fill(pm, &puff, rgba(255, 255, 255, 235), ts);
    }

    let mut gulls = PathBuilder::new();
    for (i, &(gx, gy)) in scene.gulls.iter().take(scene.gull_count).enumerate() {
        let (x, y) = (photo.left + photo.width() * gx, photo.top + photo.height() * gy + (t * 1.3 + i as f32).sin() * 1.5);
        let lift = 3.0 + (t * 5.0 + i as f32 * 1.7).sin() * 1.3;
        gulls.move_to(x - GULL_HALF_W, y - 0.5);
        gulls.quad_to(x - 2.8, y - lift, x, y + 0.6);
        gulls.quad_to(x + 2.8, y - lift, x + GULL_HALF_W, y - 0.5);
    }
    if let Some(gulls) = gulls.finish() {
        stroke(pm, &gulls, rgba(70, 84, 110, 215), 1.3, ts);
    }
}

fn draw_sea(pm: &mut PixmapMut<'_>, photo: &RectF, scene: &Scenery, ts: Transform, t: f32) {
    let horizon = photo.top + photo.height() * HORIZON;
    let shore = photo.top + photo.height() * SHORE;
    vertical_gradient(pm, &RectF::new(photo.left, horizon, photo.right, shore + 4.0), rgba(52, 138, 206, 255), rgba(106, 196, 228, 255), ts);
    let mut line = PathBuilder::new();
    line.move_to(photo.left, horizon + 0.5);
    line.line_to(photo.right, horizon + 0.5);
    if let Some(line) = line.finish() {
        stroke(pm, &line, rgba(255, 255, 255, 120), 1.0, ts);
    }
    let mut wavelets = PathBuilder::new();
    for (row, (dy, spacing, half, speed)) in [(6.0, 22.0, 3.0, 3.0), (13.0, 26.0, 4.0, 4.5), (21.0, 31.0, 5.0, 6.0)].into_iter().enumerate() {
        let y = horizon + dy;
        let shift = (t * speed + scene.wave_phase * 7.0 + row as f32 * 9.0).rem_euclid(spacing);
        let mut x = photo.left + shift - spacing;
        while x < photo.right {
            if x - half > photo.left + 1.0 && x + half < photo.right - 1.0 {
                wavelets.move_to(x - half, y);
                wavelets.quad_to(x, y + half * 0.6, x + half, y);
            }
            x += spacing;
        }
    }
    if let Some(w) = wavelets.finish() {
        stroke(pm, &w, rgba(255, 255, 255, 160), 1.1, ts);
    }
}

fn shore_y(photo: &RectF, scene: &Scenery, t: f32, x: f32) -> f32 {
    photo.top + photo.height() * SHORE + (x * 0.07 + scene.wave_phase + t * 1.1).sin() * 2.2
}

/// The wavy waterline, left to right in 4 px steps; `close_below` turns it into the sand polygon.
fn shoreline(photo: &RectF, scene: &Scenery, t: f32, close_below: bool) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let mut x = photo.left;
    pb.move_to(x, shore_y(photo, scene, t, x));
    while x < photo.right {
        x = (x + 4.0).min(photo.right);
        pb.line_to(x, shore_y(photo, scene, t, x));
    }
    if close_below {
        pb.line_to(photo.right, photo.bottom);
        pb.line_to(photo.left, photo.bottom);
        pb.close();
    }
    pb.finish()
}

fn draw_beach(pm: &mut PixmapMut<'_>, photo: &RectF, scene: &Scenery, ts: Transform, t: f32) {
    if let Some(sand) = shoreline(photo, scene, t, true) {
        fill(pm, &sand, rgba(247, 226, 178, 255), ts);
    }
    if let Some(edge) = shoreline(photo, scene, t, false) {
        stroke(pm, &edge, rgba(214, 190, 140, 110), 3.0, ts.pre_translate(0.0, 2.0));
        stroke(pm, &edge, rgba(255, 255, 255, 235), 2.0, ts);
    }

    let mut rng = fastrand::Rng::with_seed(scene.wave_phase.to_bits() as u64);
    let mut grains = PathBuilder::new();
    let top = photo.top + photo.height() * SHORE + 6.0;
    for _ in 0..14 {
        grains.push_circle(photo.left + 4.0 + rng.f32() * (photo.width() - 8.0), top + rng.f32() * (photo.bottom - top - 3.0), 0.7);
    }
    if let Some(grains) = grains.finish() {
        fill(pm, &grains, rgba(214, 184, 128, 200), ts);
    }
    if let Some(star) = starfish(photo.left + photo.width() * scene.starfish_x, photo.bottom - 11.0, 5.5) {
        fill(pm, &star, rgba(244, 138, 106, 255), ts);
    }
    draw_umbrella(pm, photo, scene, ts);
}

fn draw_umbrella(pm: &mut PixmapMut<'_>, photo: &RectF, scene: &Scenery, ts: Transform) {
    let cx = photo.left + photo.width() * scene.umbrella_x;
    let rim = photo.top + photo.height() * 0.4;
    let (half, rise) = (30.0, 22.0);
    let mut pole = PathBuilder::new();
    pole.move_to(cx, rim - rise + 2.0);
    pole.line_to(cx + 1.5, photo.bottom - 9.0);
    if let Some(pole) = pole.finish() {
        stroke(pm, &pole, rgba(150, 108, 78, 255), 2.2, ts);
    }
    let rim_x = |i: usize| cx - half + 2.0 * half * i as f32 / 5.0;
    let scallops = |pb: &mut PathBuilder, from: usize, to: usize| {
        for i in (to..from).rev() {
            let (a, b) = (rim_x(i + 1), rim_x(i));
            pb.quad_to((a + b) * 0.5, rim + 4.0, b, rim);
        }
    };
    let mut dome = PathBuilder::new();
    dome.move_to(cx - half, rim);
    dome.cubic_to(cx - half, rim - rise * 0.7, cx - half * 0.45, rim - rise, cx, rim - rise);
    dome.cubic_to(cx + half * 0.45, rim - rise, cx + half, rim - rise * 0.7, cx + half, rim);
    scallops(&mut dome, 5, 0);
    dome.close();
    let [r, g, b] = scene.umbrella;
    if let Some(dome) = dome.finish() {
        fill(pm, &dome, rgba(r, g, b, 255), ts);
    }
    let mut stripes = PathBuilder::new();
    for i in [1usize, 3] {
        stripes.move_to(cx, rim - rise);
        stripes.line_to(rim_x(i), rim);
        let (a, bx) = (rim_x(i), rim_x(i + 1));
        stripes.quad_to((a + bx) * 0.5, rim + 4.0, bx, rim);
        stripes.close();
    }
    if let Some(stripes) = stripes.finish() {
        fill(pm, &stripes, rgba(255, 255, 255, 245), ts);
    }
    if let Some(knob) = circle(cx, rim - rise - 1.0, 1.8) {
        fill(pm, &knob, rgba(150, 108, 78, 255), ts);
    }
}

fn draw_giot(pm: &mut PixmapMut<'_>, photo: &RectF, scene: &Scenery, giot: &dyn Character, expr: ExpressionParams, scale: f32, t: f32) {
    let x = photo.left + photo.width() * scene.giot_x;
    let feet = PointF::new(x * scale, (photo.bottom - 7.0) * scale);
    let art_h = giot.logical_size().1.max(1.0);
    let params = DrawParams {
        pose: Pose::Wave { phase: (t * 0.9).fract() },
        expr,
        t,
        look: PointF::new(0.0, 0.0),
        blink: 0.0,
        squash: 1.0,
        rotation: 0.0,
        flip_x: false,
        plumpness: 1.0,
        accessories: &SUNGLASSES,
        held: None,
        tint: None,
        dissolve: 0.0,
        scale: scale * photo.height() * GIOT_HEIGHT / art_h,
        talking: false,
        leaving: false,
        alive: crate::alive::AliveFrame::NEUTRAL,
    };
    giot.draw(pm, feet, &params);
}

fn draw_stamp(pm: &mut PixmapMut<'_>, photo: &RectF, ts: Transform) {
    let (cx, cy) = (photo.right - 24.0, photo.top + 26.0);
    let stamp = RectF::from_xywh(cx - 15.0, cy - 18.0, 30.0, 36.0);
    let tilt = ts.pre_concat(Transform::from_rotate_at(6.0, cx, cy));
    let mut paper = PathBuilder::new();
    if let Some(r) = tiny_skia::Rect::from_ltrb(stamp.left, stamp.top, stamp.right, stamp.bottom) {
        paper.push_rect(r);
    }
    let step = 4.0;
    let mut k = 0.0;
    while k <= stamp.width() {
        paper.push_circle(stamp.left + k, stamp.top, 1.6);
        paper.push_circle(stamp.left + k, stamp.bottom, 1.6);
        k += step;
    }
    k = step;
    while k < stamp.height() {
        paper.push_circle(stamp.left, stamp.top + k, 1.6);
        paper.push_circle(stamp.right, stamp.top + k, 1.6);
        k += step;
    }
    if let Some(paper) = paper.finish() {
        fill(pm, &paper, rgba(30, 50, 80, 45), tilt.pre_translate(0.6, 1.2));
        fill(pm, &paper, rgba(255, 255, 252, 255), tilt);
    }
    let inner = stamp.inflate(-3.5);
    if let Some(r) = tiny_skia::Rect::from_ltrb(inner.left, inner.top, inner.right, inner.bottom) {
        let path = PathBuilder::from_rect(r);
        fill(pm, &path, rgba(255, 232, 196, 255), tilt);
        stroke(pm, &path, rgba(232, 150, 110, 255), 0.8, tilt);
    }
    if let Some(drop) = water_drop(cx, cy + 2.0, 7.5) {
        fill(pm, &drop, rgba(104, 178, 236, 255), tilt);
    }
    let mut eyes = PathBuilder::new();
    eyes.push_circle(cx - 2.6, cy + 3.0, 1.1);
    eyes.push_circle(cx + 2.6, cy + 3.0, 1.1);
    if let Some(eyes) = eyes.finish() {
        fill(pm, &eyes, rgba(40, 60, 90, 255), tilt);
    }
    let ink = rgba(64, 72, 120, 120);
    let mark = PointF::new(stamp.left - 4.0, stamp.bottom - 2.0);
    let mut rings = PathBuilder::new();
    rings.push_circle(mark.x, mark.y, 12.0);
    rings.push_circle(mark.x, mark.y, 9.0);
    if let Some(rings) = rings.finish() {
        stroke(pm, &rings, ink, 1.1, ts);
    }
    let mut waves = PathBuilder::new();
    for row in 0..3 {
        let y = mark.y - 5.0 + row as f32 * 5.0;
        waves.move_to(mark.x - 34.0, y);
        let mut x = mark.x - 34.0;
        while x < mark.x - 13.0 {
            waves.quad_to(x + 2.5, y - 2.0, x + 5.0, y);
            waves.quad_to(x + 7.5, y + 2.0, x + 10.0, y);
            x += 10.0;
        }
    }
    if let Some(waves) = waves.finish() {
        stroke(pm, &waves, ink, 1.0, ts);
    }
}

fn fit_rows(fonts: &mut Fonts, lines: &[String], width: f32, height: f32, scale: f32) -> (f32, Vec<String>) {
    let mut size = TEXT_PX_MAX;
    loop {
        let px = size * scale;
        let mut rows: Vec<String> = lines.iter().flat_map(|l| fonts.wrap(Face::Hand, px, l, width)).collect();
        let fit = (height / (px * ROW_PITCH_EM)).floor().max(1.0) as usize;
        if rows.len() <= fit || size <= TEXT_PX_MIN {
            rows.truncate(fit);
            return (px, rows);
        }
        size -= 1.0;
    }
}

fn draw_handwriting(pm: &mut PixmapMut<'_>, layout: &PostcardLayout, fonts: &mut Fonts) {
    let (scale, px) = (layout.scale, layout.px);
    let area = text_rect();
    let pitch = px * ROW_PITCH_EM;
    let top = area.top * scale + ((area.height() * scale - layout.rows.len() as f32 * pitch) * 0.5).max(0.0);
    let left = area.left * scale;
    let style = TextStyle { face: Face::Hand, px, color: rgba(38, 66, 138, 255) };
    let mut rules = PathBuilder::new();
    for (i, row) in layout.rows.iter().enumerate() {
        let baseline = top + pitch * (i as f32 + BASELINE_IN_ROW);
        rules.move_to(left, baseline + 3.0 * scale);
        rules.line_to(area.right * scale, baseline + 3.0 * scale);
        fonts.draw(pm, &style, row, PointF::new(left, baseline));
    }
    if let Some(rules) = rules.finish() {
        stroke(pm, &rules, rgba(150, 182, 214, 110), 0.8 * scale, Transform::identity());
    }
}

fn heart(cx: f32, cy: f32, r: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy + r);
    pb.cubic_to(cx - r * 1.6, cy - r * 0.1, cx - r * 0.9, cy - r * 1.4, cx, cy - r * 0.5);
    pb.cubic_to(cx + r * 0.9, cy - r * 1.4, cx + r * 1.6, cy - r * 0.1, cx, cy + r);
    pb.close();
    pb.finish()
}

fn water_drop(cx: f32, cy: f32, r: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - r * 1.55);
    pb.cubic_to(cx + r * 0.35, cy - r * 0.9, cx + r, cy - r * 0.45, cx + r, cy + r * 0.1);
    pb.cubic_to(cx + r, cy + r * 0.7, cx + r * 0.55, cy + r, cx, cy + r);
    pb.cubic_to(cx - r * 0.55, cy + r, cx - r, cy + r * 0.7, cx - r, cy + r * 0.1);
    pb.cubic_to(cx - r, cy - r * 0.45, cx - r * 0.35, cy - r * 0.9, cx, cy - r * 1.55);
    pb.close();
    pb.finish()
}

fn starfish(cx: f32, cy: f32, r: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for i in 0..10 {
        let a = -TAU / 4.0 + i as f32 * TAU / 10.0;
        let rad = if i % 2 == 0 { r } else { r * 0.45 };
        let (x, y) = (cx + a.cos() * rad, cy + a.sin() * rad * 0.8);
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::expression::{Brows, Eyes, Hands, Mouth};
    use crate::character::{BodyAnchors, CharacterId, HitRegions};
    use crate::render::text::tests::system_fonts;
    use std::cell::RefCell;
    use tiny_skia::Pixmap;

    /// Records every draw and paints a plain drop (with dark lenses when sunglasses are worn).
    #[derive(Default)]
    struct StubGiot {
        calls: RefCell<Vec<(PointF, f32, Vec<AccessoryKind>)>>,
    }

    impl Character for StubGiot {
        fn id(&self) -> CharacterId {
            CharacterId::Giot
        }

        fn logical_size(&self) -> (f32, f32) {
            (110.0, 140.0)
        }

        fn logical_margin(&self) -> f32 {
            12.0
        }

        fn draw(&self, pm: &mut PixmapMut<'_>, feet: PointF, p: &DrawParams<'_>) {
            self.calls.borrow_mut().push((feet, p.scale, p.accessories.to_vec()));
            let s = p.scale;
            if let Some(body) = water_drop(feet.x, feet.y - 52.0 * s, 52.0 * s) {
                fill(pm, &body, rgba(110, 186, 240, 255), Transform::identity());
                stroke(pm, &body, rgba(52, 120, 190, 255), 3.0 * s, Transform::identity());
            }
            if p.accessories.contains(&AccessoryKind::Sunglasses) {
                let mut lenses = PathBuilder::new();
                lenses.push_oval(tiny_skia::Rect::from_xywh(feet.x - 36.0 * s, feet.y - 70.0 * s, 30.0 * s, 20.0 * s).unwrap());
                lenses.push_oval(tiny_skia::Rect::from_xywh(feet.x + 6.0 * s, feet.y - 70.0 * s, 30.0 * s, 20.0 * s).unwrap());
                fill(pm, &lenses.finish().unwrap(), rgba(30, 34, 48, 255), Transform::identity());
            }
        }

        fn hit_regions(&self, feet: PointF, p: &DrawParams<'_>) -> HitRegions {
            let s = p.scale;
            HitRegions { head: Some(RectF::new(feet.x - 50.0 * s, feet.y - 140.0 * s, feet.x + 50.0 * s, feet.y - 70.0 * s)), body: Some(RectF::new(feet.x - 52.0 * s, feet.y - 70.0 * s, feet.x + 52.0 * s, feet.y)), cup: None, hand: None }
        }

        fn anchors(&self, feet: PointF, p: &DrawParams<'_>) -> BodyAnchors {
            BodyAnchors::approx(feet, (110.0 * p.scale, 140.0 * p.scale))
        }
    }

    fn happy() -> ExpressionParams {
        ExpressionParams {
            eyes: Eyes::Happy,
            mouth: Mouth::Smile,
            brows: Brows::Relaxed,
            blush: 0.6,
            puff_cheeks: false,
            squash: 1.0,
            tilt: 0.0,
            turn: 0.0,
            gloss: 1.0,
            saturation: 1.0,
            tremble: 0.0,
            hands: Hands::Auto,
            particle: None,
        }
    }

    fn render(spec: &PostcardSpec, giot: &StubGiot, fonts: &mut Fonts, scale: f32, t: f32) -> Pixmap {
        let (w, h) = logical_size();
        let mut pm = Pixmap::new((w * scale).ceil() as u32, (h * scale).ceil() as u32).unwrap();
        let fitted = layout(spec, fonts, scale);
        draw_card(&mut pm.as_mut(), spec, &fitted, giot, happy(), fonts, t);
        pm
    }

    fn lines(text: &[&str]) -> Vec<String> {
        text.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn giot_is_drawn_once_in_sunglasses_standing_in_the_photo() {
        let mut fonts = system_fonts();
        for scale in [1.0, 1.5, 2.0] {
            let giot = StubGiot::default();
            render(&PostcardSpec { lines: lines(&["Biển đẹp lắm nè!"]), seed: 7 }, &giot, &mut fonts, scale, 0.4);
            let calls = giot.calls.borrow();
            assert_eq!(calls.len(), 1);
            let (feet, giot_scale, worn) = &calls[0];
            assert_eq!(worn, &vec![AccessoryKind::Sunglasses]);
            let photo = photo_rect();
            let photo_px = RectF::new(photo.left * scale, photo.top * scale, photo.right * scale, photo.bottom * scale);
            assert!(photo_px.contains(*feet), "feet {feet:?} outside {photo_px:?}");
            let art_h = 140.0 * giot_scale;
            assert!(feet.y - art_h > photo_px.top && art_h < photo_px.height());
        }
    }

    #[test]
    fn card_fills_its_box_and_leaves_the_margin_corners_clear() {
        let mut fonts = system_fonts();
        let pm = render(&PostcardSpec { lines: lines(&["Nhớ uống nước nha!"]), seed: 1 }, &StubGiot::default(), &mut fonts, 1.0, 0.0);
        assert_eq!(pm.pixel(0, 0).map(|c| c.alpha()), Some(0));
        assert_eq!(pm.pixel(pm.width() - 1, 0).map(|c| c.alpha()), Some(0));
        let card = card_rect();
        for (x, y) in [(card.left + 3.0, card.top + 3.0), (card.right - 3.0, card.bottom - 3.0), (card.center().x, card.center().y)] {
            assert_eq!(pm.pixel(x as u32, y as u32).map(|c| c.alpha()), Some(255));
        }
    }

    #[test]
    fn handwriting_lands_in_the_text_area() {
        let mut fonts = system_fonts();
        let giot = StubGiot::default();
        let blank = render(&PostcardSpec { lines: Vec::new(), seed: 3 }, &giot, &mut fonts, 1.0, 0.0);
        let written = render(&PostcardSpec { lines: lines(&["Biển đẹp lắm, uống nước đi nha!", "Tui nhớ bạn ghê~"]), seed: 3 }, &giot, &mut fonts, 1.0, 0.0);
        let w = blank.width() as usize;
        let changed: Vec<(usize, usize)> = blank.data().chunks_exact(4).zip(written.data().chunks_exact(4)).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| (i % w, i / w)).collect();
        assert!(changed.len() > 200);
        let area = text_rect();
        assert!(changed.iter().all(|&(x, y)| area.inflate(3.0).contains(PointF::new(x as f32, y as f32))));
    }

    #[test]
    fn long_lines_shrink_until_every_row_fits() {
        let mut fonts = system_fonts();
        let area = text_rect();
        let long = "Biển ở đây xanh lắm, sóng vỗ rì rào, tui nhớ bạn ghê luôn á~";
        for scale in [1.0, 2.0] {
            let (w, h) = (area.width() * scale, area.height() * scale);
            let short = layout(&PostcardSpec { lines: lines(&["Nhớ uống nước nha!"]), seed: 0 }, &mut fonts, scale);
            assert_eq!((short.px, short.rows.len(), short.scale), (TEXT_PX_MAX * scale, 1, scale));
            let crowded = layout(&PostcardSpec { lines: lines(&[long, long, long]), seed: 0 }, &mut fonts, scale);
            let px = crowded.px;
            assert!(px < TEXT_PX_MAX * scale && px >= TEXT_PX_MIN * scale);
            assert!(crowded.rows.len() as f32 * px * ROW_PITCH_EM <= h + 0.01);
            assert!(crowded.rows.iter().all(|r| fonts.measure(Face::Hand, px, r) <= w));
        }
    }

    #[test]
    fn gulls_keep_clear_of_the_sun_and_the_cloud() {
        let sun_clear = SUN_REACH + GULL_HALF_W;
        let cloud_clear = cloud_half_width() + CLOUD_SWAY + GULL_HALF_W;
        let mut thirds = 0;
        for seed in 0..2_000 {
            let scene = Scenery::new(seed);
            assert!((2..=3).contains(&scene.gull_count), "seed {seed}: {} gulls", scene.gull_count);
            thirds += usize::from(scene.gull_count == 3);
            let flock = &scene.gulls[..scene.gull_count];
            for &(gx, gy) in flock {
                let x = gx * PHOTO_W;
                assert!((x - scene.sun_x * PHOTO_W).abs() >= sun_clear, "seed {seed}: gull at {x} by the sun at {}", scene.sun_x * PHOTO_W);
                assert!((x - scene.cloud_x * PHOTO_W).abs() >= cloud_clear, "seed {seed}: gull at {x} by the cloud at {}", scene.cloud_x * PHOTO_W);
                assert!((GULL_BAND_X.0..=GULL_BAND_X.1).contains(&gx) && (GULL_BAND_Y.0..=GULL_BAND_Y.1).contains(&gy), "seed {seed}: {gx} {gy}");
            }
            assert!(flock.windows(2).all(|w| (w[1].0 - w[0].0) * PHOTO_W > 2.0 * GULL_HALF_W));
        }
        assert!(thirds > 200, "a third gull should still show up often: {thirds}");
    }

    #[test]
    fn the_cloud_never_leaves_the_photo() {
        let reach = cloud_half_width() + CLOUD_SWAY;
        for seed in 0..2_000 {
            let x = Scenery::new(seed).cloud_x * PHOTO_W;
            assert!(x - reach >= 0.0 && x + reach <= PHOTO_W, "seed {seed}: cloud at {x}");
        }
    }

    #[test]
    fn seed_and_time_vary_the_scene() {
        let mut fonts = system_fonts();
        let giot = StubGiot::default();
        let spec = |seed| PostcardSpec { lines: lines(&["Biển nè!"]), seed };
        let a = render(&spec(1), &giot, &mut fonts, 1.0, 0.0);
        assert_eq!(a.data(), render(&spec(1), &giot, &mut fonts, 1.0, 0.0).data());
        assert_ne!(a.data(), render(&spec(2), &giot, &mut fonts, 1.0, 0.0).data());
        assert_ne!(a.data(), render(&spec(1), &giot, &mut fonts, 1.0, 0.7).data());
    }

    #[test]
    #[ignore]
    fn render_sheet() {
        use crate::bubble::{self, BubbleSpec, BubbleStyle};
        use tiny_skia::PixmapPaint;
        let mut fonts = system_fonts();
        for scale in [1.0f32, 2.0] {
            let (cw, ch) = logical_size();
            let (cw, ch) = ((cw * scale).ceil(), (ch * scale).ceil());
            let mut sheet = Pixmap::new((cw * 3.0 + 80.0 * scale) as u32, (ch * 2.0 + 140.0 * scale) as u32).unwrap();
            sheet.fill(rgba(58, 96, 128, 255));
            let cards = [
                PostcardSpec { lines: lines(&["Biển đẹp lắm, nhưng nhớ uống nước nha!"]), seed: 11 },
                PostcardSpec { lines: lines(&["Hôm nay bạn uống 3/8 ly rồi á!", "Tui gửi bạn một vỏ sò nè~", "Uống thêm ly nữa nha (^_^)"]), seed: 4 },
                PostcardSpec { lines: lines(&["Nắng biển chói ghê, bạn nhớ uống nước nha~"]), seed: 23 },
                PostcardSpec { lines: lines(&["Tui đang ngắm sóng nè!", "Bạn uống ly nước giùm tui nha."]), seed: 57 },
                PostcardSpec { lines: lines(&["Mai tui về rồi á (^o^)/"]), seed: 90 },
                PostcardSpec { lines: lines(&["Cục Đá trông vườn giỏi hông?", "Nhớ uống nước đều đều nha!"]), seed: 1234 },
            ];
            for (i, spec) in cards.iter().enumerate() {
                let mut card = Pixmap::new(cw as u32, ch as u32).unwrap();
                let fitted = layout(spec, &mut fonts, scale);
                draw_card(&mut card.as_mut(), spec, &fitted, &StubGiot::default(), happy(), &mut fonts, 0.3);
                let (col, row) = ((i % 3) as f32, (i / 3) as f32);
                let (x, y) = (20.0 * scale + col * (cw + 20.0 * scale), 100.0 * scale + row * (ch + 20.0 * scale));
                sheet.draw_pixmap(x as i32, y as i32, card.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                if row > 0.0 {
                    continue;
                }
                let card_box = RectF::from_xywh(x, y, cw, ch);
                let strip = BubbleSpec { text: String::new(), choices: vec!["Uống rồi!".into(), "Lát nữa".into()], speaker: CharacterId::Giot, style: BubbleStyle::Speech };
                let l = bubble::layout(&strip, &mut fonts, scale);
                let work = RectF::new(0.0, 0.0, sheet.width() as f32, sheet.height() as f32);
                let p = bubble::place(l.size, PointF::new(card_box.center().x, card_box.top), card_box, work, scale);
                let mut layer = Pixmap::new(p.rect.width() as u32, p.rect.height() as u32).unwrap();
                bubble::draw(&mut layer.as_mut(), &strip, &l, &p, l.chars, None, 1.0, &mut fonts);
                sheet.draw_pixmap(p.rect.left as i32, p.rect.top as i32, layer.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            }
            crate::render::save_png_sheet(&sheet, &format!("render_text_postcard_{scale}x")).unwrap();
        }
    }
}
