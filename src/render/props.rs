//! Scene props that are not held in hand, drawn into the actor's layer: rope (hang_rope), water-bubble parachute and its "bụp" pop, the big water bottle (sit_taskbar), Zzz bubble (doze), rain drops (ambient), splash, vapor puffs (Cục Đá) and the Thùng Rác (chapter 2). Positions are screen px; `draw` receives the layer origin.
//! Art is authored in logical px relative to `PropSpec::at` and multiplied by `scale`.

use super::{circle, ellipse, rgba, rounded_rect};
use crate::anim::{clamp01, ease_out_cubic, lerp};
use crate::geom::{PointF, RectF};
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, Path, PathBuilder, PixmapMut, Transform};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prop {
    /// From the screen top point `top` down to the actor's hand at `PropSpec::at`.
    Rope { top: PointF },
    /// Bubble canopy above `at` (where its strings meet: the actor's raised hands); `open` 0..1 inflation.
    Parachute { open: f32 },
    /// Burst of the canopy, `t` seconds since the pop; same `at` as the parachute, gone after `POP_DURATION_S`.
    Pop { t: f32 },
    /// Bottle taller than Giọt standing at `at`; `tilt` radians while drinking.
    BigBottle { tilt: f32 },
    /// Sleep bubble near the head: it swells from `at` (the nose) and "z"s drift up and to the right.
    Zzz { t: f32 },
    /// A few drops falling around `at` (the ground point where they land).
    Rain { t: f32 },
    /// Droplets and a ripple thrown up from the impact point `at`; gone after `SPLASH_DURATION_S`.
    Splash { t: f32 },
    /// Cold vapor puffs rising from `at` (Cục Đá melting / leaving); loops while shown.
    Vapor { t: f32 },
    /// Cartoon Thùng Rác standing on the work-area bottom at `at`; `lid` 0 closed .. 1 open ("nuốt" gulp). Drawn on `LayerId::Prop`, in the bottom corner opposite the garden pot, while chapter 2 runs (`explore` shows it).
    TrashBin { lid: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropSpec {
    pub prop: Prop,
    /// Screen px anchor.
    pub at: PointF,
}

/// How long the canopy burst stays visible (`Prop::Pop { t }`).
pub const POP_DURATION_S: f32 = 0.45;
/// How long a splash stays visible (`Prop::Splash { t }`).
pub const SPLASH_DURATION_S: f32 = 0.6;

/// Seconds a one-shot prop stays visible; `None` for props that loop or hold until the show drops them.
pub fn lifetime(prop: &Prop) -> Option<f32> {
    match prop {
        Prop::Pop { .. } => Some(POP_DURATION_S),
        Prop::Splash { .. } => Some(SPLASH_DURATION_S),
        _ => None,
    }
}

/// Screen px added around every extent so anti-aliased edge pixels stay inside `bounds`.
const AA_PAD_PX: f32 = 2.0;

/// Screen-space extent, used to size the layer.
pub fn bounds(spec: &PropSpec, scale: f32) -> RectF {
    let r = match spec.prop {
        Prop::Rope { top } => rope_extent(rope_top_local(top, spec.at, scale)),
        Prop::Parachute { open } => parachute_extent(open),
        Prop::Pop { .. } => pop_extent(),
        Prop::BigBottle { tilt } => bottle_extent(tilt),
        Prop::Zzz { .. } => ZZZ_EXTENT,
        Prop::Rain { .. } => rain_extent(),
        Prop::Splash { .. } => SPLASH_EXTENT,
        Prop::Vapor { .. } => VAPOR_EXTENT,
        Prop::TrashBin { lid } => trash_extent(lid),
    };
    RectF::new(
        spec.at.x + r.left * scale - AA_PAD_PX,
        spec.at.y + r.top * scale - AA_PAD_PX,
        spec.at.x + r.right * scale + AA_PAD_PX,
        spec.at.y + r.bottom * scale + AA_PAD_PX,
    )
}

/// `origin` = screen position of the layer's top-left pixel.
pub fn draw(pm: &mut PixmapMut<'_>, spec: &PropSpec, origin: PointF, scale: f32) {
    let ts = Transform::from_row(scale, 0.0, 0.0, scale, spec.at.x - origin.x, spec.at.y - origin.y);
    let mut ink = Ink { pm, ts };
    match spec.prop {
        Prop::Rope { top } => draw_rope(&mut ink, rope_top_local(top, spec.at, scale)),
        Prop::Parachute { open } => draw_parachute(&mut ink, open),
        Prop::Pop { t } => draw_pop(&mut ink, t),
        Prop::BigBottle { tilt } => draw_bottle(&mut ink, tilt),
        Prop::Zzz { t } => draw_zzz(&mut ink, t),
        Prop::Rain { t } => draw_rain(&mut ink, t),
        Prop::Splash { t } => draw_splash(&mut ink, t),
        Prop::Vapor { t } => draw_vapor(&mut ink, t),
        Prop::TrashBin { lid } => draw_trash_bin(&mut ink, lid),
    }
}

/// Pixmap plus the logical-to-layer transform of the prop being drawn.
struct Ink<'p, 'a> {
    pm: &'p mut PixmapMut<'a>,
    ts: Transform,
}

impl<'a> Ink<'_, 'a> {
    fn with(&mut self, ts: Transform) -> Ink<'_, 'a> {
        Ink { pm: self.pm, ts }
    }

    fn fill(&mut self, path: Option<Path>, color: Color) {
        if let Some(path) = path {
            super::fill(self.pm, &path, color, self.ts);
        }
    }

    fn stroke(&mut self, path: Option<Path>, color: Color, width: f32) {
        if let Some(path) = path {
            super::stroke(self.pm, &path, color, width, self.ts);
        }
    }

    fn fill_outlined(&mut self, path: Option<Path>, fill: Color, line: Color, width: f32) {
        if let Some(path) = path {
            super::fill(self.pm, &path, fill, self.ts);
            super::stroke(self.pm, &path, line, width, self.ts);
        }
    }
}

fn fade(color: Color, opacity: f32) -> Color {
    let mut c = color;
    c.apply_opacity(clamp01(opacity));
    c
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}

fn segment(a: (f32, f32), b: (f32, f32)) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.line_to(b.0, b.1);
    pb.finish()
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Option<Path> {
    tiny_skia::Rect::from_ltrb(left, top, right, bottom).map(PathBuilder::from_rect)
}

fn quad(a: (f32, f32), c: (f32, f32), b: (f32, f32)) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.quad_to(c.0, c.1, b.0, b.1);
    pb.finish()
}

/// Water drop with its round belly centered at (cx, cy), radius `r`, tip 2.2 r straight up.
fn teardrop(cx: f32, cy: f32, r: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - 2.2 * r);
    pb.cubic_to(cx + 0.55 * r, cy - 1.45 * r, cx + r, cy - 0.75 * r, cx + r, cy);
    pb.cubic_to(cx + r, cy + 0.55 * r, cx + 0.55 * r, cy + r, cx, cy + r);
    pb.cubic_to(cx - 0.55 * r, cy + r, cx - r, cy + 0.55 * r, cx - r, cy);
    pb.cubic_to(cx - r, cy - 0.75 * r, cx - 0.55 * r, cy - 1.45 * r, cx, cy - 2.2 * r);
    pb.close();
    pb.finish()
}

/// Glossy water drop whose tip points along `tip_dir` (unit vector), as flying droplets trail.
fn flying_drop(ink: &mut Ink<'_, '_>, x: f32, y: f32, r: f32, tip_dir: (f32, f32), opacity: f32) {
    let deg = (-tip_dir.0).atan2(tip_dir.1).to_degrees();
    let ts = ink.ts.pre_translate(x, y).pre_rotate(deg);
    let mut d = ink.with(ts);
    d.fill_outlined(teardrop(0.0, 0.0, r), fade(rgba(130, 200, 255, 235), opacity), fade(rgba(45, 120, 200, 255), opacity), 0.9);
    d.fill(circle(-0.35 * r, -0.25 * r, 0.3 * r), fade(rgba(255, 255, 255, 230), opacity));
}

fn rotate(p: (f32, f32), angle: f32) -> (f32, f32) {
    let (s, c) = angle.sin_cos();
    (p.0 * c - p.1 * s, p.0 * s + p.1 * c)
}

/// Axis-aligned box of `r` rotated by `angle` radians around `pivot`.
fn rotated_extent(r: RectF, pivot: (f32, f32), angle: f32) -> RectF {
    let corners = [(r.left, r.top), (r.right, r.top), (r.left, r.bottom), (r.right, r.bottom)];
    let mut out = RectF::new(f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y) in corners {
        let (dx, dy) = rotate((x - pivot.0, y - pivot.1), angle);
        let (px, py) = (pivot.0 + dx, pivot.1 + dy);
        out = RectF::new(out.left.min(px), out.top.min(py), out.right.max(px), out.bottom.max(py));
    }
    out
}


const ROPE_W: f32 = 4.2;
const ROPE_TWIST_STEP: f32 = 7.0;
const ROPE_MAX_TWISTS: usize = 600;
/// Masking tape holding the rope at the work-area top.
const TAPE: RectF = RectF::new(-13.0, -6.0, 13.0, 6.0);
const TAPE_TILT_DEG: f32 = -12.0;
const TAPE_REACH: f32 = 16.0;
const KNOT_REACH: f32 = 11.0;

fn rope_top_local(top: PointF, at: PointF, scale: f32) -> (f32, f32) {
    ((top.x - at.x) / scale, (top.y - at.y) / scale)
}

fn rope_extent(top: (f32, f32)) -> RectF {
    let hand = RectF::new(-KNOT_REACH, -KNOT_REACH, KNOT_REACH, KNOT_REACH);
    let tape = RectF::new(top.0 - TAPE_REACH, top.1 - TAPE_REACH, top.0 + TAPE_REACH, top.1 + TAPE_REACH);
    hand.union(&tape)
}

fn draw_rope(ink: &mut Ink<'_, '_>, top: (f32, f32)) {
    let dark = rgba(122, 86, 44, 255);
    let body = rgba(214, 170, 108, 255);
    let len = (top.0 * top.0 + top.1 * top.1).sqrt();
    let (ux, uy) = if len > 0.5 { (top.0 / len, top.1 / len) } else { (0.0, -1.0) };
    let (nx, ny) = (-uy, ux);
    if len > 0.5 {
        ink.stroke(segment((0.0, 0.0), top), dark, ROPE_W + 2.0);
        ink.stroke(segment((0.0, 0.0), top), body, ROPE_W);
        let shine = segment((nx * 0.9, ny * 0.9), (top.0 + nx * 0.9, top.1 + ny * 0.9));
        ink.stroke(shine, rgba(242, 212, 160, 255), 0.9);
        let mut pb = PathBuilder::new();
        let twists = ((len / ROPE_TWIST_STEP) as usize).min(ROPE_MAX_TWISTS);
        for i in 1..twists {
            let d = i as f32 * ROPE_TWIST_STEP;
            let (cx, cy) = (ux * d, uy * d);
            pb.move_to(cx - nx * 1.7 - ux * 1.4, cy - ny * 1.7 - uy * 1.4);
            pb.line_to(cx + nx * 1.7 + ux * 1.4, cy + ny * 1.7 + uy * 1.4);
        }
        ink.stroke(pb.finish(), rgba(150, 108, 60, 255), 1.1);
    }
    let tail = (-ux * 8.0, -uy * 8.0);
    ink.stroke(segment((0.0, 0.0), (tail.0 + nx * 2.2, tail.1 + ny * 2.2)), dark, 2.6);
    ink.stroke(segment((0.0, 0.0), (tail.0 - nx * 2.2, tail.1 - ny * 2.2)), dark, 2.6);
    ink.stroke(segment((0.0, 0.0), (tail.0 + nx * 2.2, tail.1 + ny * 2.2)), body, 1.2);
    ink.stroke(segment((0.0, 0.0), (tail.0 - nx * 2.2, tail.1 - ny * 2.2)), body, 1.2);
    ink.fill_outlined(circle(0.0, 0.0, 4.2), body, dark, 1.4);
    let ts = ink.ts.pre_translate(top.0, top.1).pre_rotate(TAPE_TILT_DEG);
    let mut tape = ink.with(ts);
    tape.fill_outlined(rounded_rect(&TAPE, 2.0), rgba(255, 236, 170, 235), rgba(196, 164, 86, 255), 1.2);
    tape.stroke(segment((-9.0, -2.0), (9.0, -2.0)), rgba(255, 250, 225, 200), 1.0);
}


struct Canopy {
    /// Hem center y (strings converge at the origin below it).
    hem: f32,
    rx: f32,
    ry: f32,
}

fn canopy(open: f32) -> Canopy {
    let o = ease_out_cubic(clamp01(open));
    let rx = 16.0 + 44.0 * o;
    Canopy { hem: -(22.0 + 60.0 * o), rx, ry: rx * 0.8 }
}

const CANOPY_SCALLOPS: usize = 4;
const SCALLOP_DIP: f32 = 0.22;

fn parachute_extent(open: f32) -> RectF {
    let c = canopy(open);
    let reach = c.rx + 3.0;
    RectF::new(-reach, c.hem - c.ry - 3.0, reach, 3.0)
}

fn canopy_path(c: &Canopy) -> Option<Path> {
    let (rx, ry, hem) = (c.rx, c.ry, c.hem);
    let mut pb = PathBuilder::new();
    pb.move_to(-rx, hem);
    pb.cubic_to(-rx, hem - 0.552 * ry, -0.552 * rx, hem - ry, 0.0, hem - ry);
    pb.cubic_to(0.552 * rx, hem - ry, rx, hem - 0.552 * ry, rx, hem);
    let step = 2.0 * rx / CANOPY_SCALLOPS as f32;
    for k in 0..CANOPY_SCALLOPS {
        let x0 = rx - k as f32 * step;
        pb.quad_to(x0 - step * 0.5, hem + SCALLOP_DIP * rx, x0 - step, hem);
    }
    pb.close();
    pb.finish()
}

fn draw_parachute(ink: &mut Ink<'_, '_>, open: f32) {
    let c = canopy(open);
    let (rx, ry, hem) = (c.rx, c.ry, c.hem);
    let step = 2.0 * rx / CANOPY_SCALLOPS as f32;
    let mut strings = PathBuilder::new();
    for k in 0..=CANOPY_SCALLOPS {
        strings.move_to(-rx + k as f32 * step, hem);
        strings.line_to(0.0, 0.0);
    }
    ink.stroke(strings.finish(), rgba(70, 130, 190, 215), 1.2);
    ink.fill(canopy_path(&c), rgba(150, 212, 255, 150));
    ink.fill(ellipse(-0.12 * rx, hem - 0.52 * ry, 0.6 * rx, 0.34 * ry), rgba(255, 255, 255, 55));
    let mut gores = PathBuilder::new();
    for k in 1..CANOPY_SCALLOPS {
        let x = -rx + k as f32 * step;
        gores.move_to(0.0, hem - ry);
        gores.quad_to(x * 0.75, hem - ry * 0.55, x, hem);
    }
    ink.stroke(gores.finish(), rgba(60, 140, 215, 110), 1.2);
    ink.stroke(canopy_path(&c), rgba(52, 128, 205, 235), 2.4);
    let shine = quad((-0.66 * rx, hem - 0.3 * ry), (-0.62 * rx, hem - 0.86 * ry), (-0.18 * rx, hem - 0.9 * ry));
    ink.stroke(shine, rgba(255, 255, 255, 225), (0.08 * rx).max(1.6));
    ink.fill(circle(0.12 * rx, hem - 0.8 * ry, 0.06 * rx), rgba(255, 255, 255, 235));
    ink.fill(circle(0.42 * rx, hem - 0.38 * ry, 0.07 * rx), rgba(255, 255, 255, 120));
    ink.fill(circle(0.58 * rx, hem - 0.18 * ry, 0.045 * rx), rgba(255, 255, 255, 120));
}

const POP_DROPS: usize = 12;
const POP_LINES: usize = 10;
const POP_GRAVITY: f32 = 60.0;
const POP_DROP_R: f32 = 5.0;
/// Uneven flight distances so the droplets do not fly out as a perfect ring.
const POP_DROP_REACH: [f32; 5] = [0.95, 0.7, 0.85, 0.6, 0.9];

fn pop_center() -> (f32, f32, f32) {
    let c = canopy(1.0);
    (0.0, c.hem - c.ry * 0.5, c.rx)
}

fn pop_extent() -> RectF {
    let (cx, cy, r) = pop_center();
    let reach = r * 1.6 + 2.2 * POP_DROP_R + 4.0;
    RectF::new(cx - reach, cy - reach, cx + reach, cy + reach + POP_GRAVITY)
}

fn draw_pop(ink: &mut Ink<'_, '_>, t: f32) {
    let u = t / POP_DURATION_S;
    if !(0.0..1.0).contains(&u) {
        return;
    }
    let (cx, cy, r) = pop_center();
    let e = ease_out_cubic(u);
    let k = 1.0 - u;
    ink.fill(circle(cx, cy, r * (0.75 - 0.35 * u)), rgba(170, 222, 255, (90.0 * k * k) as u8));
    ink.stroke(circle(cx, cy, r * (0.7 + 0.6 * e)), fade(rgba(255, 255, 255, 230), k), 0.6 + 3.0 * k);
    ink.stroke(circle(cx, cy, r * (0.6 + 0.5 * e)), fade(rgba(90, 170, 235, 200), k), 0.5 + 1.6 * k);
    let burst = 1.0 - smoothstep(0.0, 0.6, u);
    if burst > 0.0 {
        let mut pb = PathBuilder::new();
        for i in 0..POP_LINES {
            let a = (i as f32 + 0.5) * TAU / POP_LINES as f32;
            let (dx, dy) = (a.cos(), a.sin());
            let (r0, r1) = (r * (0.95 + 0.3 * e), r * (1.15 + 0.45 * e));
            pb.move_to(cx + dx * r0, cy + dy * r0);
            pb.line_to(cx + dx * r1, cy + dy * r1);
        }
        let lines = pb.finish();
        if let Some(lines) = lines {
            super::stroke(ink.pm, &lines, fade(rgba(255, 255, 255, 240), burst), 4.2, ink.ts);
            super::stroke(ink.pm, &lines, fade(rgba(70, 150, 230, 255), burst), 2.0, ink.ts);
        }
    }
    for i in 0..POP_DROPS {
        let a = (i as f32 + 0.25) * TAU / POP_DROPS as f32;
        let (dx, dy) = (a.cos(), a.sin());
        let dist = r * (0.55 + POP_DROP_REACH[i % POP_DROP_REACH.len()] * e);
        let (x, y) = (cx + dx * dist, cy + dy * dist + POP_GRAVITY * u * u);
        flying_drop(ink, x, y, POP_DROP_R * (1.0 - 0.45 * u), (-dx, -dy), k);
    }
}


const BOTTLE_BOX: RectF = RectF::new(-34.0, -174.0, 34.0, 2.0);
/// Water surface height in bottle coordinates when upright.
const BOTTLE_WATER_Y: f32 = -104.0;
/// Inside wall of the bottle (bottom corners, body, shoulders, neck), clockwise from the bottom left.
const BOTTLE_INSIDE: [(f32, f32); 18] = [
    (-22.0, -2.5),
    (22.0, -2.5),
    (28.5, -6.0),
    (29.5, -10.0),
    (29.5, -108.0),
    (28.0, -116.0),
    (22.0, -122.0),
    (16.0, -128.0),
    (12.5, -136.0),
    (12.5, -146.0),
    (-12.5, -146.0),
    (-12.5, -136.0),
    (-16.0, -128.0),
    (-22.0, -122.0),
    (-28.0, -116.0),
    (-29.5, -108.0),
    (-29.5, -10.0),
    (-28.5, -6.0),
];
const CLIP_MAX: usize = 40;

fn bottle_extent(tilt: f32) -> RectF {
    rotated_extent(BOTTLE_BOX, (0.0, 0.0), tilt)
}

fn bottle_outline() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(-22.0, 0.0);
    pb.line_to(22.0, 0.0);
    pb.quad_to(32.0, 0.0, 32.0, -10.0);
    pb.line_to(32.0, -108.0);
    pb.cubic_to(32.0, -124.0, 15.0, -126.0, 15.0, -136.0);
    pb.line_to(15.0, -146.0);
    pb.line_to(-15.0, -146.0);
    pb.line_to(-15.0, -136.0);
    pb.cubic_to(-15.0, -126.0, -32.0, -124.0, -32.0, -108.0);
    pb.line_to(-32.0, -10.0);
    pb.quad_to(-32.0, 0.0, -22.0, 0.0);
    pb.close();
    pb.finish()
}

/// The part of polygon `poly` below the horizontal line `y = level` (y grows downward), Sutherland-Hodgman.
/// Returns the clipped point count in `out` and the cut points where the outline crosses the line.
fn clip_below(poly: &[(f32, f32)], level: f32, out: &mut [(f32, f32); CLIP_MAX]) -> (usize, [Option<(f32, f32)>; 2]) {
    let mut n = 0;
    let mut cuts = [None; 2];
    let mut ncut = 0;
    let mut push = |p: (f32, f32), n: &mut usize| {
        if let Some(slot) = out.get_mut(*n) {
            *slot = p;
            *n += 1;
        }
    };
    for (&p, &q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (p_in, q_in) = (p.1 >= level, q.1 >= level);
        if p_in {
            push(p, &mut n);
        }
        if p_in != q_in {
            let f = (level - p.1) / (q.1 - p.1);
            let x = (p.0 + (q.0 - p.0) * f, level);
            push(x, &mut n);
            if let Some(slot) = cuts.get_mut(ncut) {
                *slot = Some(x);
            }
            ncut += 1;
        }
    }
    (n, cuts)
}

fn draw_bottle(ink: &mut Ink<'_, '_>, tilt: f32) {
    let deg = tilt.to_degrees();
    let outline = rgba(60, 125, 190, 255);
    ink.with(ink.ts.pre_rotate(deg)).fill(bottle_outline(), rgba(228, 244, 255, 130));
    let mut inside = [(0.0, 0.0); BOTTLE_INSIDE.len()];
    for (dst, &src) in inside.iter_mut().zip(BOTTLE_INSIDE.iter()) {
        *dst = rotate(src, tilt);
    }
    let level = rotate((0.0, BOTTLE_WATER_Y), tilt).1;
    let mut water = [(0.0, 0.0); CLIP_MAX];
    let (n, cuts) = clip_below(&inside, level, &mut water);
    if let Some((first, rest)) = water.get(..n).and_then(|w| w.split_first()) {
        let mut pb = PathBuilder::new();
        pb.move_to(first.0, first.1);
        for p in rest {
            pb.line_to(p.0, p.1);
        }
        pb.close();
        ink.fill(pb.finish(), rgba(70, 160, 245, 165));
    }
    if let [Some(a), Some(b)] = cuts {
        ink.stroke(segment(a, b), rgba(195, 232, 255, 235), 2.0);
    }
    for (x, y, r) in [(-12.0, -30.0, 2.6), (8.0, -58.0, 1.8), (15.0, -22.0, 2.0), (-4.0, -92.0, 1.6)] {
        let (bx, by) = rotate((x, y), tilt);
        if by > level + r + 1.0 {
            ink.stroke(circle(bx, by, r), rgba(225, 245, 255, 200), 1.0);
        }
    }
    let mut b = ink.with(ink.ts.pre_rotate(deg));
    let mut ribs = PathBuilder::new();
    for y in [-16.0, -24.0, -96.0] {
        ribs.move_to(-30.0, y);
        ribs.quad_to(0.0, y + 3.0, 30.0, y);
    }
    b.stroke(ribs.finish(), rgba(120, 170, 215, 150), 1.4);
    b.fill(rounded_rect(&RectF::new(-31.0, -84.0, 31.0, -48.0), 2.0), rgba(255, 255, 255, 240));
    b.fill(rect(-31.0, -84.0, 31.0, -80.0), rgba(60, 140, 230, 255));
    b.fill(rect(-31.0, -52.0, 31.0, -48.0), rgba(60, 140, 230, 255));
    b.fill_outlined(teardrop(0.0, -61.0, 7.0), rgba(80, 170, 250, 255), rgba(40, 110, 200, 255), 1.4);
    b.fill(circle(-2.6, -62.5, 1.9), rgba(255, 255, 255, 240));
    b.stroke(quad((-14.0, -54.0), (0.0, -50.0), (14.0, -54.0)), rgba(80, 170, 250, 255), 1.6);
    b.fill(rounded_rect(&RectF::new(-26.0, -102.0, -20.0, -14.0), 3.0), rgba(255, 255, 255, 150));
    b.stroke(quad((-24.0, -112.0), (-22.0, -124.0), (-11.0, -130.0)), rgba(255, 255, 255, 170), 2.4);
    b.stroke(bottle_outline(), outline, 2.6);
    let cap = RectF::new(-18.0, -162.0, 18.0, -146.0);
    b.fill_outlined(rounded_rect(&cap, 4.0), rgba(45, 125, 225, 255), rgba(25, 80, 160, 255), 2.0);
    let mut grip = PathBuilder::new();
    for x in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        grip.move_to(x, -158.5);
        grip.line_to(x, -149.5);
    }
    b.stroke(grip.finish(), rgba(25, 80, 160, 170), 1.2);
    let nozzle = RectF::new(-8.0, -172.0, 8.0, -161.0);
    b.fill_outlined(rounded_rect(&nozzle, 4.0), rgba(236, 246, 255, 255), rgba(25, 80, 160, 255), 1.8);
    b.stroke(segment((-14.0, -159.0), (-14.0, -150.0)), rgba(255, 255, 255, 150), 1.6);
}


const ZZZ_EXTENT: RectF = RectF::new(-8.0, -83.0, 59.0, 5.0);
const ZZZ_BREATH_S: f32 = 2.6;
const ZZZ_LETTER_S: f32 = 2.4;
const ZZZ_LETTERS: usize = 3;

fn draw_zzz(ink: &mut Ink<'_, '_>, t: f32) {
    let k = 0.5 - 0.5 * (TAU * t / ZZZ_BREATH_S).cos();
    let r = 5.0 + 13.0 * k;
    let (bx, by) = (0.62 * r + 1.0, -0.78 * r - 1.0);
    ink.fill_outlined(circle(bx, by, r), rgba(205, 235, 255, 95), rgba(110, 170, 225, 215), 1.5);
    ink.stroke(quad((bx - 0.62 * r, by - 0.05 * r), (bx - 0.6 * r, by - 0.6 * r), (bx - 0.05 * r, by - 0.66 * r)), rgba(255, 255, 255, 220), 1.4);
    ink.fill(circle(bx + 0.3 * r, by - 0.45 * r, 0.12 * r + 0.5), rgba(255, 255, 255, 230));
    for i in 0..ZZZ_LETTERS {
        let u = (t / ZZZ_LETTER_S + i as f32 / ZZZ_LETTERS as f32).rem_euclid(1.0);
        let alpha = smoothstep(0.0, 0.15, u) * (1.0 - smoothstep(0.7, 1.0, u));
        if alpha <= 0.0 {
            continue;
        }
        let x = 26.0 + 16.0 * u + 2.5 * (TAU * (u + i as f32 * 0.3)).sin();
        let y = -24.0 - 44.0 * u;
        let h = (6.0 + 7.0 * u) * 0.5;
        let mut pb = PathBuilder::new();
        pb.move_to(-h, -h);
        pb.line_to(h, -h);
        pb.line_to(-h, h);
        pb.line_to(h, h);
        let ts = ink.ts.pre_translate(x, y).pre_rotate(-6.0);
        if let Some(z) = pb.finish() {
            super::stroke(ink.pm, &z, fade(rgba(255, 255, 255, 235), alpha), 4.8, ts);
            super::stroke(ink.pm, &z, fade(rgba(72, 84, 170, 255), alpha), 2.4, ts);
        }
    }
}


/// Drops above the ground at `at`: x offset, fall speed (logical px/s), phase, belly radius.
const RAIN_DROPS: [(f32, f32, f32, f32); 6] = [
    (-62.0, 260.0, 0.00, 4.4),
    (-30.0, 300.0, 0.47, 3.9),
    (-4.0, 240.0, 0.21, 4.7),
    (24.0, 280.0, 0.73, 4.2),
    (52.0, 250.0, 0.36, 4.4),
    (74.0, 310.0, 0.88, 3.6),
];
const RAIN_FALL: f32 = 170.0;
const RAIN_SPLASH_S: f32 = 0.3;
const RAIN_STREAK: f32 = 10.0;
const RAIN_RIPPLE: f32 = 17.0;

fn rain_extent() -> RectF {
    let (mut left, mut right) = (0.0f32, 0.0f32);
    for (x, ..) in RAIN_DROPS {
        left = left.min(x);
        right = right.max(x);
    }
    let reach = RAIN_RIPPLE + 2.0;
    let r = RAIN_DROPS.iter().map(|d| d.3).fold(0.0, f32::max);
    RectF::new(left - reach, -RAIN_FALL - 2.2 * r - RAIN_STREAK - 2.0, right + reach, 8.0)
}

fn draw_rain(ink: &mut Ink<'_, '_>, t: f32) {
    for (x, speed, phase, r) in RAIN_DROPS {
        let fall_s = RAIN_FALL / speed;
        let cycle = fall_s + RAIN_SPLASH_S;
        let s = (t / cycle + phase).rem_euclid(1.0) * cycle;
        if s < fall_s {
            let y = -RAIN_FALL + speed * s;
            let alpha = clamp01((y + RAIN_FALL) / 25.0);
            ink.stroke(segment((x, y - 2.2 * r - RAIN_STREAK), (x, y - 2.2 * r - 2.0)), fade(rgba(120, 185, 240, 150), alpha), 1.2);
            let mut d = ink.with(ink.ts);
            d.fill_outlined(teardrop(x, y - r, r), fade(rgba(130, 200, 255, 235), alpha), fade(rgba(45, 120, 200, 255), alpha), 0.9);
            d.fill(circle(x - 0.35 * r, y - 1.25 * r, 0.3 * r), fade(rgba(255, 255, 255, 230), alpha));
        } else {
            let p = (s - fall_s) / RAIN_SPLASH_S;
            let rx = 3.0 + (RAIN_RIPPLE - 3.0) * ease_out_cubic(p);
            ink.stroke(ellipse(x, 0.0, rx, rx * 0.3), fade(rgba(70, 150, 225, 220), 1.0 - p), 1.4);
            let hop = -70.0 * p * RAIN_SPLASH_S + 230.0 * (p * RAIN_SPLASH_S).powi(2);
            for side in [-1.0, 1.0] {
                ink.fill(circle(x + side * (4.0 + 12.0 * p), hop - 1.0, 1.6), fade(rgba(110, 185, 250, 235), 1.0 - p));
            }
        }
    }
}


/// Droplets thrown up from the impact: launch velocity (logical px/s) and radius.
const SPLASH_DROPS: [(f32, f32, f32); 7] = [
    (-110.0, -230.0, 3.2),
    (-70.0, -280.0, 2.6),
    (-30.0, -310.0, 3.0),
    (0.0, -340.0, 2.2),
    (25.0, -300.0, 2.8),
    (65.0, -270.0, 3.2),
    (105.0, -220.0, 2.6),
];
const SPLASH_GRAVITY: f32 = 1100.0;
const SPLASH_RIPPLE: f32 = 65.0;
const SPLASH_EXTENT: RectF = RectF::new(-72.0, -62.0, 72.0, 21.0);

fn draw_splash(ink: &mut Ink<'_, '_>, t: f32) {
    let u = t / SPLASH_DURATION_S;
    if !(0.0..1.0).contains(&u) {
        return;
    }
    let k = 1.0 - u;
    let rx = 10.0 + (SPLASH_RIPPLE - 10.0) * ease_out_cubic(u);
    ink.stroke(ellipse(0.0, 0.0, rx, rx * 0.28), fade(rgba(80, 160, 230, 230), k), 0.6 + 2.0 * k);
    if u > 0.15 {
        let r2 = rx * 0.6;
        ink.stroke(ellipse(0.0, 0.0, r2, r2 * 0.28), fade(rgba(120, 190, 245, 200), k), 0.6 + 1.2 * k);
    }
    if u < 0.4 {
        let h = 26.0 * (PI * u / 0.4).sin();
        let w = 18.0 + 30.0 * u;
        let pts = [
            (-0.8 * w, -0.7 * h),
            (-0.55 * w, -0.42 * h),
            (-0.3 * w, -h),
            (0.0, -0.55 * h),
            (0.3 * w, -h),
            (0.55 * w, -0.42 * h),
            (0.8 * w, -0.7 * h),
        ];
        let mut pb = PathBuilder::new();
        pb.move_to(-w, 0.0);
        for (x, y) in pts {
            pb.line_to(x, y);
        }
        pb.line_to(w, 0.0);
        pb.quad_to(0.0, 0.25 * h, -w, 0.0);
        pb.close();
        let fade_in = clamp01(1.4 - u / 0.4);
        ink.fill_outlined(pb.finish(), fade(rgba(140, 205, 255, 175), fade_in), fade(rgba(60, 140, 215, 255), fade_in), 1.6);
        for (x, y) in [pts[0], pts[2], pts[4], pts[6]] {
            ink.fill(circle(x, y - 2.0, 2.2), fade(rgba(150, 210, 255, 240), fade_in));
        }
    }
    for (vx, vy, r) in SPLASH_DROPS {
        let (x, y) = (vx * t, vy * t + 0.5 * SPLASH_GRAVITY * t * t);
        if y > 0.0 {
            continue;
        }
        let (dx, dy) = (vx, vy + SPLASH_GRAVITY * t);
        let len = (dx * dx + dy * dy).sqrt().max(1e-3);
        flying_drop(ink, x, y, r * (1.0 - 0.4 * u), (-dx / len, -dy / len), 1.0 - u * u);
    }
}


const VAPOR_PUFFS: [f32; 5] = [-14.0, 10.0, -4.0, 16.0, -18.0];
const VAPOR_PERIOD_S: f32 = 1.9;
const VAPOR_RISE: f32 = 96.0;
const VAPOR_EXTENT: RectF = RectF::new(-54.0, -130.0, 54.0, 2.0);

/// Three overlapping lobes; one path so the overlaps do not double the alpha.
fn puff(cx: f32, cy: f32, s: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.push_circle(cx - 0.55 * s, cy + 0.15 * s, 0.62 * s);
    pb.push_circle(cx + 0.5 * s, cy + 0.2 * s, 0.55 * s);
    pb.push_circle(cx, cy - 0.2 * s, 0.75 * s);
    pb.finish()
}

fn sparkle(cx: f32, cy: f32, s: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - s);
    pb.quad_to(cx, cy, cx + s, cy);
    pb.quad_to(cx, cy, cx, cy + s);
    pb.quad_to(cx, cy, cx - s, cy);
    pb.quad_to(cx, cy, cx, cy - s);
    pb.close();
    pb.finish()
}

fn draw_vapor(ink: &mut Ink<'_, '_>, t: f32) {
    for (i, x0) in VAPOR_PUFFS.into_iter().enumerate() {
        let u = (t / VAPOR_PERIOD_S + i as f32 / VAPOR_PUFFS.len() as f32).rem_euclid(1.0);
        let alpha = (PI * u).sin();
        let cx = x0 + 7.0 * (TAU * u * 0.8 + i as f32).sin();
        let cy = -8.0 - VAPOR_RISE * u;
        let s = 8.0 + 14.0 * u;
        ink.fill(puff(cx, cy + 0.6, s * 1.08), fade(rgba(165, 205, 232, 130), alpha));
        ink.fill(puff(cx, cy, s), fade(rgba(242, 251, 255, 215), alpha));
        ink.fill(circle(cx - 0.25 * s, cy - 0.45 * s, 0.18 * s), fade(rgba(255, 255, 255, 230), alpha));
    }
    for j in 0..3 {
        let u = (t / 2.3 + j as f32 * 0.37).rem_euclid(1.0);
        let s = 3.6 * (PI * u).sin();
        let (x, y) = (-20.0 + 20.0 * j as f32 + 5.0 * (TAU * u).sin(), -20.0 - 70.0 * u);
        ink.fill_outlined(sparkle(x, y, s), rgba(225, 245, 255, 240), rgba(110, 175, 230, 220), 0.8);
    }
}


/// Lid hinge (back right of the rim); the lid swings up around it.
const LID_HINGE: (f32, f32) = (54.0, -120.0);
const LID_OPEN_DEG: f32 = 105.0;
/// Lid plus the upper teeth hanging under its rim.
const LID_BOX: RectF = RectF::new(-60.0, -146.0, 60.0, -102.0);
/// Mouth opening seen from slightly above: its front lip runs along the rim band, its back rises above it.
const MOUTH_CENTER_Y: f32 = -122.0;
const MOUTH_RX: f32 = 47.0;
const MOUTH_RY_OPEN: f32 = 11.5;
const BIN_BODY_EXTENT: RectF = RectF::new(-57.0, -136.0, 57.0, 8.0);

fn trash_extent(lid: f32) -> RectF {
    let angle = (clamp01(lid) * LID_OPEN_DEG).to_radians();
    BIN_BODY_EXTENT.union(&rotated_extent(LID_BOX, LID_HINGE, angle))
}

fn bin_body() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(-34.0, 0.0);
    pb.line_to(34.0, 0.0);
    pb.quad_to(42.0, 0.0, 42.4, -8.0);
    pb.line_to(50.0, -112.0);
    pb.line_to(-50.0, -112.0);
    pb.line_to(-42.4, -8.0);
    pb.quad_to(-42.0, 0.0, -34.0, 0.0);
    pb.close();
    pb.finish()
}

fn lid_dome() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(-56.0, -120.0);
    pb.line_to(56.0, -120.0);
    pb.cubic_to(56.0, -131.0, 30.0, -137.0, 0.0, -137.0);
    pb.cubic_to(-30.0, -137.0, -56.0, -131.0, -56.0, -120.0);
    pb.close();
    pb.finish()
}

fn draw_trash_bin(ink: &mut Ink<'_, '_>, lid: f32) {
    let lid = clamp01(lid);
    let k = smoothstep(0.1, 0.7, lid);
    let ink_line = rgba(52, 64, 74, 255);
    let metal = rgba(128, 152, 164, 255);
    ink.fill(ellipse(0.0, 2.0, 54.0, 6.0), rgba(0, 0, 0, 45));
    ink.fill(bin_body(), metal);
    let mut light = PathBuilder::new();
    light.move_to(-40.5, -12.0);
    light.line_to(-31.0, -12.0);
    light.line_to(-37.0, -108.0);
    light.line_to(-47.5, -108.0);
    light.close();
    ink.fill(light.finish(), rgba(170, 192, 203, 255));
    let mut shade = PathBuilder::new();
    shade.move_to(33.0, -6.0);
    shade.line_to(41.5, -8.0);
    shade.line_to(49.0, -108.0);
    shade.line_to(38.0, -108.0);
    shade.close();
    ink.fill(shade.finish(), rgba(102, 124, 138, 255));
    let mut ribs = PathBuilder::new();
    let mut shine = PathBuilder::new();
    for x in [-24.0, -8.0, 8.0, 24.0] {
        ribs.move_to(x * 1.05, -62.0);
        ribs.line_to(x * 0.95, -14.0);
        shine.move_to(x * 1.05 + 2.2, -62.0);
        shine.line_to(x * 0.95 + 2.2, -14.0);
    }
    ink.stroke(ribs.finish(), rgba(92, 114, 128, 255), 2.6);
    ink.stroke(shine.finish(), rgba(168, 189, 200, 255), 1.2);
    ink.stroke(bin_body(), ink_line, 3.0);
    ink.fill_outlined(rounded_rect(&RectF::new(-54.0, -121.0, 54.0, -110.0), 5.0), rgba(108, 130, 143, 255), ink_line, 2.6);
    if lid > 0.02 {
        draw_bin_mouth(ink, ease_out_cubic(clamp01(lid * 1.6)), k);
    }
    if let Some(scrap) = paper_scrap() {
        super::fill(ink.pm, &scrap, rgba(250, 248, 240, 255), ink.ts);
        super::stroke(ink.pm, &scrap, ink_line, 1.6, ink.ts);
        ink.stroke(quad((-41.0, -112.0), (-37.0, -110.0), (-35.0, -106.0)), rgba(150, 150, 140, 255), 1.0);
    }
    draw_bin_eyes(ink, k);
    let ts = ink.ts.pre_rotate_at(lid * LID_OPEN_DEG, LID_HINGE.0, LID_HINGE.1);
    let mut l = ink.with(ts);
    if k > 0.0 {
        let mut teeth = PathBuilder::new();
        for x in [-36.0f32, -18.0, 0.0, 18.0, 36.0] {
            teeth.move_to(x - 6.5, -118.0);
            teeth.line_to(x, -118.0 + 14.0 * k);
            teeth.line_to(x + 6.5, -118.0);
            teeth.close();
        }
        l.fill_outlined(teeth.finish(), rgba(250, 250, 245, 255), ink_line, 1.2);
    }
    l.fill_outlined(lid_dome(), rgba(116, 140, 154, 255), ink_line, 2.8);
    l.fill_outlined(rounded_rect(&RectF::new(-58.0, -124.0, 58.0, -117.0), 3.5), rgba(98, 120, 134, 255), ink_line, 2.4);
    l.stroke(quad((-40.0, -128.0), (-28.0, -134.0), (-10.0, -134.5)), rgba(205, 222, 230, 220), 2.2);
    l.fill_outlined(rounded_rect(&RectF::new(-12.0, -144.0, 12.0, -136.0), 3.5), rgba(92, 112, 125, 255), ink_line, 2.2);
}

/// Dark gaping opening on the rim with a tongue and lower teeth; `gape` 0..1 opens it, `bite` 0..1 grows the teeth.
fn draw_bin_mouth(ink: &mut Ink<'_, '_>, gape: f32, bite: f32) {
    let ink_line = rgba(52, 64, 74, 255);
    let ry = lerp(2.0, MOUTH_RY_OPEN, gape);
    ink.fill(ellipse(0.0, MOUTH_CENTER_Y, MOUTH_RX, ry), rgba(26, 20, 28, 255));
    ink.fill(ellipse(4.0, MOUTH_CENTER_Y + 0.4 * ry, 20.0, 0.4 * ry), rgba(150, 62, 78, 255));
    if bite > 0.0 {
        let mut teeth = PathBuilder::new();
        for x in [-21.0f32, -7.0, 7.0, 21.0] {
            let lip = MOUTH_CENTER_Y + ry * (1.0 - (x / MOUTH_RX).powi(2)).sqrt();
            teeth.move_to(x - 5.5, lip + 0.5);
            teeth.line_to(x, lip - 9.0 * bite);
            teeth.line_to(x + 5.5, lip + 0.5);
            teeth.close();
        }
        ink.fill_outlined(teeth.finish(), rgba(250, 250, 245, 255), ink_line, 1.2);
    }
    ink.stroke(ellipse(0.0, MOUTH_CENTER_Y, MOUTH_RX, ry), ink_line, 2.4);
}

fn paper_scrap() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(-46.0, -121.0);
    pb.line_to(-40.0, -125.0);
    pb.line_to(-33.0, -122.0);
    pb.line_to(-27.0, -124.0);
    pb.line_to(-25.0, -116.0);
    pb.line_to(-29.0, -109.0);
    pb.line_to(-33.0, -103.0);
    pb.line_to(-38.0, -106.0);
    pb.line_to(-43.0, -104.0);
    pb.line_to(-44.0, -112.0);
    pb.close();
    pb.finish()
}

/// Drowsy, innocent eyes while the lid rests; wide hungry eyes under angry brows as it opens (`k` 0..1).
fn draw_bin_eyes(ink: &mut Ink<'_, '_>, k: f32) {
    let ink_line = rgba(40, 48, 56, 255);
    for side in [-1.0f32, 1.0] {
        let (ex, ey) = (side * 17.0, -86.0);
        let (rx, ry) = (8.5 + 1.5 * k, 9.5 + 2.0 * k);
        ink.fill_outlined(ellipse(ex, ey, rx, ry), rgba(255, 255, 255, 255), ink_line, 2.0);
        let pr = lerp(4.8, 3.2, k);
        let px = ex - side * 1.5 * (1.0 - k);
        ink.fill(circle(px, ey + 2.0 * (1.0 - k), pr), rgba(36, 40, 48, 255));
        ink.fill(circle(px - 1.3, ey + 2.0 * (1.0 - k) - 1.5, pr * 0.32), rgba(255, 255, 255, 255));
        let lid_drop = (1.0 - k) * 0.55;
        if lid_drop > 0.02 {
            let top = ey - ry - 1.0;
            let edge = ey - ry + 2.0 * ry * lid_drop;
            let mut pb = PathBuilder::new();
            pb.move_to(ex - rx - 1.2, top);
            pb.line_to(ex + rx + 1.2, top);
            pb.line_to(ex + rx + 1.2, edge);
            pb.quad_to(ex, edge + 2.5, ex - rx - 1.2, edge);
            pb.close();
            ink.fill(pb.finish(), rgba(128, 152, 164, 255));
            ink.stroke(quad((ex - rx, edge), (ex, edge + 2.5), (ex + rx, edge)), ink_line, 2.0);
        }
        if k > 0.0 {
            let brow = segment((ex - side * 2.0, ey - ry - 2.0 + 3.0 * k), (ex + side * 11.0, ey - ry - 6.0 - 2.0 * k));
            ink.stroke(brow, fade(ink_line, k), 3.2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::GIOT_LOGICAL_HEIGHT;
    use tiny_skia::Pixmap;

    const AT: PointF = PointF::new(300.3, 420.7);

    fn every_prop() -> Vec<Prop> {
        let mut v = vec![
            Prop::Rope { top: PointF::new(AT.x, AT.y - 380.0) },
            Prop::Rope { top: PointF::new(AT.x - 210.0, AT.y - 300.0) },
            Prop::Rope { top: PointF::new(AT.x + 260.0, AT.y - 120.5) },
            Prop::Rope { top: AT },
        ];
        for i in 0..=4 {
            let f = i as f32 / 4.0;
            v.push(Prop::Parachute { open: f });
            v.push(Prop::TrashBin { lid: f });
            v.push(Prop::BigBottle { tilt: lerp(-1.4, 1.4, f) });
        }
        for i in 0..24 {
            let t = i as f32 * 0.137;
            v.extend([Prop::Zzz { t }, Prop::Rain { t }, Prop::Vapor { t }]);
            v.push(Prop::Pop { t: i as f32 / 24.0 * POP_DURATION_S });
            v.push(Prop::Splash { t: i as f32 / 24.0 * SPLASH_DURATION_S });
        }
        v
    }

    /// Draws `spec` into a layer with a wide margin around its bounds; returns the layer origin and pixmap.
    fn render(spec: &PropSpec, scale: f32) -> (PointF, Pixmap) {
        let b = bounds(spec, scale);
        let origin = PointF::new((b.left - 40.0).floor(), (b.top - 40.0).floor());
        let mut pm = Pixmap::new((b.width() + 80.0).ceil() as u32, (b.height() + 80.0).ceil() as u32).unwrap();
        draw(&mut pm.as_mut(), spec, origin, scale);
        (origin, pm)
    }

    /// Screen-space centers of every pixel with any coverage.
    fn drawn(origin: PointF, pm: &Pixmap) -> Vec<PointF> {
        let w = pm.width() as usize;
        pm.data()
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, px)| px[3] > 0)
            .map(|(i, _)| PointF::new(origin.x + (i % w) as f32 + 0.5, origin.y + (i / w) as f32 + 0.5))
            .collect()
    }

    #[test]
    fn bounds_contain_every_drawn_pixel() {
        for scale in [1.0, 1.75, 2.5] {
            for prop in every_prop() {
                let spec = PropSpec { prop, at: AT };
                let b = bounds(&spec, scale);
                let (origin, pm) = render(&spec, scale);
                for p in drawn(origin, &pm) {
                    assert!(b.contains(p), "{prop:?} at scale {scale}: pixel {p:?} outside {b:?}");
                }
            }
        }
    }

    #[test]
    fn visible_props_draw_something() {
        for prop in every_prop() {
            let visible = !matches!(prop, Prop::Vapor { .. } | Prop::Zzz { .. } | Prop::Rain { .. });
            if visible {
                let (origin, pm) = render(&PropSpec { prop, at: AT }, 1.0);
                assert!(!drawn(origin, &pm).is_empty(), "{prop:?} drew nothing");
            }
        }
        for prop in [Prop::Vapor { t: 0.5 }, Prop::Zzz { t: 0.5 }, Prop::Rain { t: 0.5 }] {
            let (origin, pm) = render(&PropSpec { prop, at: AT }, 1.0);
            assert!(drawn(origin, &pm).len() > 50, "{prop:?} drew too little");
        }
    }

    #[test]
    fn drawing_is_relative_to_the_layer_origin() {
        for prop in every_prop().into_iter().step_by(3) {
            let spec = PropSpec { prop, at: AT };
            let shift = |p: PointF| p.offset(13.0, -9.0);
            let moved_prop = match prop {
                Prop::Rope { top } => Prop::Rope { top: shift(top) },
                other => other,
            };
            let moved = PropSpec { prop: moved_prop, at: shift(AT) };
            let (origin, a) = render(&spec, 1.5);
            let mut b = Pixmap::new(a.width(), a.height()).unwrap();
            draw(&mut b.as_mut(), &moved, shift(origin), 1.5);
            assert_eq!(a.data(), b.data(), "{prop:?}");
        }
    }

    #[test]
    fn one_shot_props_vanish_after_their_lifetime() {
        for prop in [Prop::Pop { t: 0.0 }, Prop::Splash { t: 0.0 }] {
            let life = lifetime(&prop).unwrap();
            let at = |t: f32| match prop {
                Prop::Pop { .. } => Prop::Pop { t },
                _ => Prop::Splash { t },
            };
            let (o, pm) = render(&PropSpec { prop: at(life * 0.9), at: AT }, 1.0);
            assert!(!drawn(o, &pm).is_empty());
            for t in [life, life + 0.5, -0.1] {
                let (o, pm) = render(&PropSpec { prop: at(t), at: AT }, 1.0);
                assert!(drawn(o, &pm).is_empty(), "{prop:?} still visible at {t}");
            }
        }
        assert_eq!(lifetime(&Prop::Rain { t: 9.0 }), None);
    }

    fn top_of_drawing(prop: Prop, scale: f32) -> f32 {
        let (o, pm) = render(&PropSpec { prop, at: AT }, scale);
        drawn(o, &pm).iter().map(|p| p.y).fold(f32::MAX, f32::min)
    }

    #[test]
    fn trash_bin_lid_swings_up_when_opening() {
        let closed = top_of_drawing(Prop::TrashBin { lid: 0.0 }, 1.0);
        let half = top_of_drawing(Prop::TrashBin { lid: 0.5 }, 1.0);
        let open = top_of_drawing(Prop::TrashBin { lid: 1.0 }, 1.0);
        assert!(half < closed - 20.0, "half-open lid should rise: {half} vs {closed}");
        assert!(open < closed - 50.0, "open lid should stand up: {open} vs {closed}");
    }

    #[test]
    fn trash_bin_gapes_with_a_dark_mouth_above_the_rim() {
        let dark_above_rim = |lid: f32| {
            let (o, pm) = render(&PropSpec { prop: Prop::TrashBin { lid }, at: AT }, 1.0);
            let w = pm.width() as usize;
            pm.data()
                .chunks_exact(4)
                .enumerate()
                .filter(|(i, px)| {
                    let (x, y) = (o.x + (i % w) as f32 + 0.5 - AT.x, o.y + (i / w) as f32 + 0.5 - AT.y);
                    x.abs() < 45.0 && (-134.0..-121.0).contains(&y) && px[3] == 255 && px[..3].iter().all(|&c| c < 60)
                })
                .count()
        };
        assert_eq!(dark_above_rim(0.0), 0, "closed lid hides the mouth");
        assert!(dark_above_rim(1.0) > 500, "open mouth shows only {} dark px above the rim", dark_above_rim(1.0));
        assert!(dark_above_rim(0.5) > dark_above_rim(0.1));
    }

    #[test]
    fn big_bottle_is_taller_than_giot() {
        for scale in [1.0, 2.0] {
            let top = top_of_drawing(Prop::BigBottle { tilt: 0.0 }, scale);
            assert!(AT.y - top > GIOT_LOGICAL_HEIGHT * scale * 1.15, "bottle only {} px tall", AT.y - top);
        }
    }

    #[test]
    fn parachute_canopy_inflates_with_open() {
        let area = |open: f32| {
            let (o, pm) = render(&PropSpec { prop: Prop::Parachute { open }, at: AT }, 1.0);
            drawn(o, &pm).len()
        };
        assert!(area(0.0) < area(0.5));
        assert!(area(0.5) < area(1.0));
        assert!(top_of_drawing(Prop::Parachute { open: 1.0 }, 1.0) < AT.y - 110.0);
    }

    #[test]
    fn rope_reaches_from_the_top_to_the_hand() {
        let top = PointF::new(AT.x - 120.0, AT.y - 400.0);
        let (o, pm) = render(&PropSpec { prop: Prop::Rope { top }, at: AT }, 1.0);
        let px = drawn(o, &pm);
        let near = |q: PointF| px.iter().any(|p| p.dist(q) < 2.0);
        for f in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let q = PointF::new(lerp(AT.x, top.x, f), lerp(AT.y, top.y, f));
            assert!(near(q), "no rope at {q:?}");
        }
    }

    #[test]
    fn water_cut_keeps_the_part_below_the_level() {
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let mut out = [(0.0, 0.0); CLIP_MAX];
        let (n, cuts) = clip_below(&square, 4.0, &mut out);
        let poly = &out[..n];
        assert!(poly.iter().all(|p| p.1 >= 4.0));
        let area = poly.iter().zip(poly.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>().abs() * 0.5;
        assert!((area - 60.0).abs() < 1e-3, "area {area}");
        let mut xs: Vec<f32> = cuts.iter().flatten().map(|c| c.0).collect();
        xs.sort_by(f32::total_cmp);
        assert_eq!(xs, vec![0.0, 10.0]);
        assert!(cuts.iter().flatten().all(|c| c.1 == 4.0));
        let (none, _) = clip_below(&square, 11.0, &mut out);
        assert_eq!(none, 0);
    }

    #[test]
    fn tilted_bottle_keeps_its_water_surface_level() {
        for tilt in [-0.9f32, -0.3, 0.4, 1.1] {
            let mut inside = [(0.0, 0.0); BOTTLE_INSIDE.len()];
            for (d, &s) in inside.iter_mut().zip(BOTTLE_INSIDE.iter()) {
                *d = rotate(s, tilt);
            }
            let level = rotate((0.0, BOTTLE_WATER_Y), tilt).1;
            let mut out = [(0.0, 0.0); CLIP_MAX];
            let (n, cuts) = clip_below(&inside, level, &mut out);
            assert!(n >= 3);
            let [Some(a), Some(b)] = cuts else { panic!("surface must cross the wall twice at tilt {tilt}") };
            assert_eq!(a.1, b.1);
        }
    }

    /// Simple drop silhouette at Giọt's logical height, for scale on the review sheet.
    fn giot_ghost(pm: &mut PixmapMut<'_>, feet: PointF, scale: f32) {
        let ts = Transform::from_row(scale, 0.0, 0.0, scale, feet.x, feet.y);
        let r = GIOT_LOGICAL_HEIGHT * 0.36;
        if let Some(p) = teardrop(0.0, -r, r) {
            super::super::fill(pm, &p, rgba(140, 200, 250, 110), ts);
            super::super::stroke(pm, &p, rgba(70, 130, 200, 180), 2.0, ts);
        }
    }

    fn sheet(name: &str, specs: &[(Prop, bool)], scale: f32) {
        let pad = 16.0;
        let cells: Vec<(PropSpec, RectF)> = specs
            .iter()
            .map(|&(prop, _)| {
                let spec = PropSpec { prop, at: PointF::new(0.0, 0.0) };
                (spec, bounds(&spec, scale))
            })
            .collect();
        let ghost_w = if specs.iter().any(|s| s.1) { GIOT_LOGICAL_HEIGHT * 0.8 * scale + pad } else { 0.0 };
        let w: f32 = cells.iter().map(|(_, b)| b.width() + pad).sum::<f32>() + pad + ghost_w;
        let row_h = cells.iter().map(|(_, b)| b.height()).fold(GIOT_LOGICAL_HEIGHT * scale, f32::max) + 2.0 * pad;
        let mut pm = Pixmap::new(w.ceil() as u32, (row_h * 2.0).ceil() as u32).unwrap();
        for (row, bg) in [(0.0, rgba(236, 240, 244, 255)), (1.0, rgba(36, 40, 48, 255))] {
            let r = tiny_skia::Rect::from_xywh(0.0, row * row_h, w.ceil(), row_h).unwrap();
            pm.fill_rect(r, &super::super::paint(bg), Transform::identity(), None);
            let base = row * row_h + row_h - pad;
            let mut x = pad;
            for (i, (spec, b)) in cells.iter().enumerate() {
                let at = PointF::new(x - b.left, base - b.bottom.max(0.0));
                let placed = PropSpec { prop: shift_prop(spec.prop, at), at };
                draw(&mut pm.as_mut(), &placed, PointF::new(0.0, 0.0), scale);
                let pb = bounds(&placed, scale);
                if let Some(frame) = rounded_rect(&pb, 0.0) {
                    super::super::stroke(&mut pm.as_mut(), &frame, rgba(230, 60, 60, 120), 1.0, Transform::identity());
                }
                if specs[i].1 {
                    giot_ghost(&mut pm.as_mut(), PointF::new(pb.right + GIOT_LOGICAL_HEIGHT * 0.4 * scale + 4.0, at.y), scale);
                }
                x += b.width() + pad + if specs[i].1 { ghost_w } else { 0.0 };
            }
        }
        if let Ok(Some(path)) = crate::render::save_png_sheet(&pm, name) {
            println!("{}", path.display());
        }
    }

    fn shift_prop(prop: Prop, at: PointF) -> Prop {
        match prop {
            Prop::Rope { top } => Prop::Rope { top: PointF::new(at.x + top.x, at.y + top.y) },
            other => other,
        }
    }

    #[test]
    #[ignore]
    fn render_sheet() {
        for scale in [1.0, 2.0] {
            let s = if scale == 1.0 { "" } else { "_2x" };
            let rope = |dx: f32, dy: f32| (Prop::Rope { top: PointF::new(dx, dy) }, false);
            sheet(&format!("props_rope{s}"), &[rope(0.0, -260.0), rope(-90.0, -240.0), rope(120.0, -200.0)], scale);
            let para: Vec<_> = [0.0, 0.2, 0.5, 0.8, 1.0].map(|open| (Prop::Parachute { open }, false)).to_vec();
            sheet(&format!("props_parachute{s}"), &para, scale);
            let pop: Vec<_> = [0.0, 0.06, 0.13, 0.22, 0.32, 0.42].map(|t| (Prop::Pop { t }, false)).to_vec();
            sheet(&format!("props_pop{s}"), &pop, scale);
            let bottle: Vec<_> = [0.0, 0.35, -0.6, 1.2].map(|tilt| (Prop::BigBottle { tilt }, tilt == 0.0)).to_vec();
            sheet(&format!("props_bottle{s}"), &bottle, scale);
            let zzz: Vec<_> = [0.0, 0.5, 1.0, 1.4, 1.9].map(|t| (Prop::Zzz { t }, false)).to_vec();
            sheet(&format!("props_zzz{s}"), &zzz, scale);
            let rain: Vec<_> = [0.0, 0.25, 0.6].map(|t| (Prop::Rain { t }, false)).to_vec();
            sheet(&format!("props_rain{s}"), &rain, scale);
            let splash: Vec<_> = [0.03, 0.1, 0.2, 0.32, 0.45, 0.56].map(|t| (Prop::Splash { t }, false)).to_vec();
            sheet(&format!("props_splash{s}"), &splash, scale);
            let vapor: Vec<_> = [0.0, 0.4, 0.9].map(|t| (Prop::Vapor { t }, false)).to_vec();
            sheet(&format!("props_vapor{s}"), &vapor, scale);
            let bin: Vec<_> = [0.0, 0.3, 0.6, 1.0].map(|lid| (Prop::TrashBin { lid }, lid == 0.0)).to_vec();
            sheet(&format!("props_trash_bin{s}"), &bin, scale);
        }
    }
}
