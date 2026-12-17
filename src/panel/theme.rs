//! Theme "Sổ tay của Giọt" (docs/arch/architecture.md § Panel theme): cream paper with a faint squared grid (vở ô ly), hand-drawn borders with a deterministic wobble, washi-tape tabs in muted teal, coral and mustard,
//! stamp-style icons and doodles drawn in code, ink-blue text, a hand-lettered title font when the system has one covering Vietnamese (Segoe Print, else Segoe UI), a soft paper shadow.
//! Not allowed: glassmorphism, purple or blue gradients, emoji icons, generic flat cards, default system widgets. Colors are tokens named by role (`pattern.A7`).
//! Every drawing function works in logical px and takes the logical-to-layer `Transform`; text is the exception (layer px, see `text`).

use crate::geom::{PointF, RectF};
use crate::render::text::{Face, Fonts, TextStyle};
use crate::render::{circle, ellipse, fill, rgba, stroke};
use std::sync::OnceLock;
use tiny_skia::{Color, Path, PathBuilder, PixmapMut, Transform};

pub type Rgb = [u8; 3];

pub const PAPER: Rgb = [250, 244, 228];
pub const PAPER_EDGE: Rgb = [236, 226, 200];
pub const PAPER_DIM: Rgb = [226, 215, 186];
pub const GRID_LINE: Rgb = [196, 214, 218];
pub const INK: Rgb = [38, 58, 112];
pub const INK_SOFT: Rgb = [92, 108, 146];
pub const TAPE_TEAL: Rgb = [118, 168, 160];
pub const TAPE_CORAL: Rgb = [226, 132, 112];
pub const TAPE_MUSTARD: Rgb = [220, 178, 84];
pub const STAMP_RED: Rgb = [196, 76, 64];
pub const LEAF: Rgb = [108, 156, 112];
pub const SHADOW: Rgb = [92, 78, 52];
pub const TAPES: [Rgb; 3] = [TAPE_TEAL, TAPE_CORAL, TAPE_MUSTARD];

/// Grid cell of the notebook paper in logical px.
pub const GRID_CELL: f32 = 14.0;
/// The sheet of paper inside the layer (logical px); the margin around it holds the shadow.
pub const PAPER_RECT: RectF = RectF::new(6.0, 6.0, 470.0, 570.0);
/// Fonts the title may use, first one that has every Vietnamese diacritic in `TITLE_GLYPH_PROBE` wins; the body font is always the app's normal font.
pub const TITLE_FONT_CANDIDATES: [&str; 3] = ["segoepr.ttf", "segoescb.ttf", "segoeui.ttf"];
pub const TITLE_GLYPH_PROBE: &str = "ạảãàáâậầấẩẫăặằắẳẵẹẻẽèéêệềếểễịỉĩìíọỏõòóôộồốổỗơợờớởỡụủũùúưựừứửữỵỷỹỳýđ";

/// Deterministic wobble for hand-drawn lines: the same `(seed, i)` always gives the same offset in -1..=1.
pub fn wobble(seed: u32, i: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ i.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 32767.5 - 1.0
}

pub fn color(c: Rgb, alpha: u8) -> Color {
    rgba(c[0], c[1], c[2], alpha)
}

/// Logical-to-layer transform: `k` px per logical px, origin at `(ox, oy)` in the layer.
pub fn frame_ts(k: f32, ox: f32, oy: f32) -> Transform {
    Transform::from_translate(ox, oy).pre_scale(k, k)
}

/// A muted pastel per index, for things that need their own tint without a palette (skins, plants).
pub fn tint(i: usize) -> Rgb {
    const BASE: [Rgb; 8] = [[142, 190, 212], [170, 204, 150], [232, 170, 170], [214, 190, 130], [190, 172, 206], [150, 196, 184], [236, 186, 140], [176, 188, 220]];
    BASE[i % BASE.len()]
}

// ---- hand-drawn outlines -------------------------------------------------------------------------------------------

const EDGE_STEP: f32 = 16.0;

fn edge_points(a: PointF, b: PointF, seed: u32, amp: f32, out: &mut Vec<PointF>) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let n = ((len / EDGE_STEP).round() as u32).max(1);
    let (nx, ny) = (-dy / len, dx / len);
    for j in 0..n {
        let t = j as f32 / n as f32;
        let i = out.len() as u32;
        let off = if j == 0 { 0.0 } else { wobble(seed, i) * amp };
        let jitter = if j == 0 { wobble(seed ^ 0x55, i) * amp * 0.5 } else { 0.0 };
        out.push(PointF::new(a.x + dx * t + nx * off + jitter, a.y + dy * t + ny * off - jitter));
    }
}

/// A closed rectangle whose edges are subdivided and nudged: ruled by hand, never twice the same, always the same for one `seed`.
pub fn hand_rect(r: &RectF, seed: u32, amp: f32) -> Option<Path> {
    let corners = [PointF::new(r.left, r.top), PointF::new(r.right, r.top), PointF::new(r.right, r.bottom), PointF::new(r.left, r.bottom)];
    let mut pts = Vec::new();
    for i in 0..4 {
        edge_points(corners[i], corners[(i + 1) % 4], seed, amp, &mut pts);
    }
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].x, pts[0].y);
    for p in &pts[1..] {
        pb.line_to(p.x, p.y);
    }
    pb.close();
    pb.finish()
}

pub fn hand_line(a: PointF, b: PointF, seed: u32, amp: f32) -> Option<Path> {
    let mut pts = Vec::new();
    edge_points(a, b, seed, amp, &mut pts);
    pts.push(b);
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].x, pts[0].y);
    for p in &pts[1..] {
        pb.line_to(p.x, p.y);
    }
    pb.finish()
}

/// A hand-drawn circle (a rubber stamp ring): a polygon with a wobbling radius.
pub fn hand_circle(cx: f32, cy: f32, r: f32, seed: u32) -> Option<Path> {
    const N: u32 = 28;
    let mut pb = PathBuilder::new();
    for i in 0..N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        let rr = r * (1.0 + wobble(seed, i) * 0.05);
        let (x, y) = (cx + a.cos() * rr, cy + a.sin() * rr);
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb.finish()
}

pub fn rect_path(r: &RectF) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(r.left, r.top);
    pb.line_to(r.right, r.top);
    pb.line_to(r.right, r.bottom);
    pb.line_to(r.left, r.bottom);
    pb.close();
    pb.finish()
}

fn stroke_dashed(pm: &mut PixmapMut<'_>, path: &Path, c: Color, width: f32, dash: f32, ts: Transform) {
    let mut paint = crate::render::paint(c);
    paint.anti_alias = true;
    let s = tiny_skia::Stroke { width, line_cap: tiny_skia::LineCap::Round, dash: tiny_skia::StrokeDash::new(vec![dash, dash * 0.8], 0.0), ..tiny_skia::Stroke::default() };
    pm.stroke_path(path, &paint, &s, ts, None);
}

/// A dashed hand-drawn outline: the "not yet" look of a slot waiting to be filled.
pub fn dashed_box(pm: &mut PixmapMut<'_>, ts: Transform, r: &RectF, seed: u32, c: Rgb) {
    if let Some(p) = hand_rect(r, seed, 0.5) {
        stroke_dashed(pm, &p, color(c, 150), 1.1, 3.0, ts);
    }
}

// ---- paper ---------------------------------------------------------------------------------------------------------

/// Soft paper shadow: a few offset, widening, faint copies of the sheet.
pub fn draw_shadow(pm: &mut PixmapMut<'_>, ts: Transform) {
    let p = PAPER_RECT;
    for (i, (grow, alpha)) in [(0.0, 54u8), (1.5, 30), (3.0, 16)].into_iter().enumerate() {
        let r = RectF::new(p.left + 3.0 - grow, p.top + 4.0 - grow, p.right + 3.0 + grow, p.bottom + 4.5 + grow);
        if let Some(path) = hand_rect(&r, 91 + i as u32, 0.6) {
            fill(pm, &path, color(SHADOW, alpha), ts);
        }
    }
}

/// The squared paper restricted to `area` (so a scrolled page can be covered above and below its window).
pub fn draw_paper(pm: &mut PixmapMut<'_>, ts: Transform, area: RectF) {
    let Some(a) = area.intersection(&PAPER_RECT) else { return };
    if let Some(p) = rect_path(&a) {
        fill(pm, &p, color(PAPER, 255), ts);
    }
    let mut pb = PathBuilder::new();
    let first_x = ((a.left - PAPER_RECT.left) / GRID_CELL).ceil();
    let mut x = PAPER_RECT.left + first_x * GRID_CELL;
    while x < a.right {
        pb.move_to(x, a.top);
        pb.line_to(x, a.bottom);
        x += GRID_CELL;
    }
    let first_y = ((a.top - PAPER_RECT.top) / GRID_CELL).ceil();
    let mut y = PAPER_RECT.top + first_y * GRID_CELL;
    while y < a.bottom {
        pb.move_to(a.left, y);
        pb.line_to(a.right, y);
        y += GRID_CELL;
    }
    if let Some(p) = pb.finish() {
        stroke(pm, &p, color(GRID_LINE, 150), 0.6, ts);
    }
    let mut y = PAPER_RECT.top + 34.0;
    while y < PAPER_RECT.bottom - 20.0 {
        if y > a.top - 6.0 && y < a.bottom + 6.0 {
            if let Some(hole) = ellipse(PAPER_RECT.left + 9.0, y, 3.6, 3.2) {
                fill(pm, &hole, color(PAPER_DIM, 255), ts);
                stroke(pm, &hole, color(SHADOW, 90), 0.8, ts);
            }
        }
        y += 56.0;
    }
}

/// The hand-ruled outline of the sheet, drawn last so spilled content never covers it.
pub fn draw_paper_border(pm: &mut PixmapMut<'_>, ts: Transform) {
    for (seed, amp, a) in [(5u32, 0.7f32, 150u8), (6, 0.9, 80)] {
        if let Some(p) = hand_rect(&PAPER_RECT, seed, amp) {
            stroke(pm, &p, color(SHADOW, a), 1.2, ts);
        }
    }
}

/// A taped-on card: filled paper with a wobbly ink edge and a short paper shadow.
pub fn card(pm: &mut PixmapMut<'_>, ts: Transform, r: &RectF, seed: u32, tone: Rgb, lift: f32) {
    if let Some(p) = hand_rect(&r.translate(1.5 + lift, 2.0 + lift), seed ^ 0x77, 0.5) {
        fill(pm, &p, color(SHADOW, 46), ts);
    }
    if let Some(p) = hand_rect(r, seed, 0.7) {
        fill(pm, &p, color(tone, 255), ts);
        stroke(pm, &p, color(INK_SOFT, 190), 1.1, ts);
    }
}

/// A strip of washi tape across `(cx, cy)`, `angle` degrees off level, with cut zigzag ends and faint stripes.
#[allow(clippy::too_many_arguments)]
pub fn tape(pm: &mut PixmapMut<'_>, ts: Transform, cx: f32, cy: f32, w: f32, h: f32, angle: f32, tone: Rgb, alpha: u8) {
    let ts = ts.pre_translate(cx, cy).pre_rotate(angle);
    let (hw, hh) = (w * 0.5, h * 0.5);
    let teeth = (h / 3.0).round().max(2.0) as u32;
    let mut pb = PathBuilder::new();
    pb.move_to(-hw, -hh);
    pb.line_to(hw, -hh);
    for i in 0..teeth {
        let y = -hh + h * (i as f32 + 0.5) / teeth as f32;
        pb.line_to(hw - 1.4, y);
        pb.line_to(hw, -hh + h * (i as f32 + 1.0) / teeth as f32);
    }
    pb.line_to(-hw, hh);
    for i in (0..teeth).rev() {
        let y = -hh + h * (i as f32 + 0.5) / teeth as f32;
        pb.line_to(-hw + 1.4, y);
        pb.line_to(-hw, -hh + h * i as f32 / teeth as f32);
    }
    pb.close();
    let Some(p) = pb.finish() else { return };
    fill(pm, &p, color(tone, alpha), ts);
    let mut stripes = PathBuilder::new();
    let mut x = -hw + 4.0;
    while x < hw - 2.0 {
        stripes.move_to(x, -hh + 0.5);
        stripes.line_to(x - h * 0.4, hh - 0.5);
        x += 6.0;
    }
    if let Some(s) = stripes.finish() {
        stroke(pm, &s, color([255, 255, 255], 64), 0.9, ts);
    }
}

// ---- icons and doodles ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Bag,
    Bow,
    Sprout,
    House,
    Coin,
    Star,
    Cup,
    Gear,
    Info,
    Close,
    Drop,
    Pot,
    Packet,
    Flask,
    Frame,
    Check,
    Lock,
    Heart,
    Leaf,
    Sparkle,
    Squiggle,
}

impl Icon {
    pub const TABS: [Icon; 10] = [Icon::Bag, Icon::Bow, Icon::Sprout, Icon::House, Icon::Coin, Icon::Star, Icon::Cup, Icon::Gear, Icon::Info, Icon::Heart];
}

type Pt = (f32, f32);

fn poly(pts: &[Pt], close: bool, at: Pt, s: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        let (px, py) = (at.0 + x * s, at.1 + y * s);
        if i == 0 {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
    if close {
        pb.close();
    }
    pb.finish()
}

fn curve(at: Pt, s: f32, f: impl FnOnce(&mut PathBuilder, &dyn Fn(f32, f32) -> Pt)) -> Option<Path> {
    let map = move |x: f32, y: f32| (at.0 + x * s, at.1 + y * s);
    let mut pb = PathBuilder::new();
    f(&mut pb, &map);
    pb.finish()
}

/// A stamp-style icon centred at `(cx, cy)`, `s` = half size (logical px): an ink outline over a soft `accent` fill.
#[allow(clippy::too_many_arguments)]
pub fn icon(pm: &mut PixmapMut<'_>, ts: Transform, kind: Icon, cx: f32, cy: f32, s: f32, ink: Rgb, accent: Rgb) {
    let at = (cx, cy);
    let line = (s * 0.17).clamp(1.0, 2.4);
    let inkc = color(ink, 255);
    let acc = color(accent, 220);
    let shape = |pm: &mut PixmapMut<'_>, p: Option<Path>, filled: bool| {
        if let Some(p) = p {
            if filled {
                fill(pm, &p, acc, ts);
            }
            stroke(pm, &p, inkc, line, ts);
        }
    };
    match kind {
        Icon::Bag => {
            shape(pm, poly(&[(-0.7, -0.3), (0.7, -0.3), (0.88, 0.9), (-0.88, 0.9)], true, at, s), true);
            shape(pm, curve(at, s, |pb, m| {
                let (a, c, b) = (m(-0.4, -0.3), m(0.0, -1.3), m(0.4, -0.3));
                pb.move_to(a.0, a.1);
                pb.quad_to(c.0, c.1, b.0, b.1);
            }), false);
        }
        Icon::Bow => {
            shape(pm, poly(&[(0.0, 0.0), (-0.95, -0.62), (-0.95, 0.62)], true, at, s), true);
            shape(pm, poly(&[(0.0, 0.0), (0.95, -0.62), (0.95, 0.62)], true, at, s), true);
            shape(pm, poly(&[(-0.12, 0.2), (-0.42, 0.95)], false, at, s), false);
            shape(pm, poly(&[(0.12, 0.2), (0.42, 0.95)], false, at, s), false);
            if let Some(k) = circle(cx, cy, s * 0.22) {
                fill(pm, &k, inkc, ts);
            }
        }
        Icon::Sprout => {
            shape(pm, poly(&[(0.0, 0.95), (0.0, 0.0)], false, at, s), false);
            for (sx, top) in [(-1.0f32, -0.45f32), (1.0, -0.95)] {
                shape(pm, curve(at, s, |pb, m| {
                    let (a, c1, e1, c2) = (m(0.0, top * 0.5 + 0.3), m(sx * 0.2, top - 0.2), m(sx * 0.95, top), m(sx * 0.95, top + 0.9));
                    pb.move_to(a.0, a.1);
                    pb.quad_to(c1.0, c1.1, e1.0, e1.1);
                    pb.quad_to(c2.0, c2.1, a.0, a.1);
                }), true);
            }
        }
        Icon::House => {
            shape(pm, poly(&[(-0.8, 0.9), (-0.8, -0.1), (0.0, -0.92), (0.8, -0.1), (0.8, 0.9)], true, at, s), true);
            shape(pm, poly(&[(-0.2, 0.9), (-0.2, 0.28), (0.22, 0.28), (0.22, 0.9)], false, at, s), false);
        }
        Icon::Coin => {
            shape(pm, circle(cx, cy, s * 0.92), true);
            shape(pm, circle(cx, cy, s * 0.56), false);
            shape(pm, poly(&[(0.0, -0.3), (0.0, 0.3)], false, at, s), false);
        }
        Icon::Star => {
            let pts: Vec<Pt> = (0..10).map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 1.0 } else { 0.44 };
                (a.cos() * r, a.sin() * r)
            }).collect();
            shape(pm, poly(&pts, true, at, s), true);
        }
        Icon::Cup => {
            shape(pm, poly(&[(-0.62, -0.85), (0.62, -0.85), (0.5, 0.1), (0.0, 0.45), (-0.5, 0.1)], true, at, s), true);
            shape(pm, poly(&[(0.0, 0.45), (0.0, 0.8)], false, at, s), false);
            shape(pm, poly(&[(-0.45, 0.93), (0.45, 0.93)], false, at, s), false);
            for sx in [-1.0f32, 1.0] {
                shape(pm, curve(at, s, |pb, m| {
                    let (a, c, b) = (m(sx * 0.62, -0.62), m(sx * 1.25, -0.3), m(sx * 0.52, 0.02));
                    pb.move_to(a.0, a.1);
                    pb.quad_to(c.0, c.1, b.0, b.1);
                }), false);
            }
        }
        Icon::Gear => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                shape(pm, poly(&[(a.cos() * 0.72, a.sin() * 0.72), (a.cos() * 1.0, a.sin() * 1.0)], false, at, s), false);
            }
            shape(pm, circle(cx, cy, s * 0.58), true);
            if let Some(k) = circle(cx, cy, s * 0.2) {
                fill(pm, &k, inkc, ts);
            }
        }
        Icon::Info => {
            shape(pm, circle(cx, cy, s * 0.95), true);
            shape(pm, poly(&[(0.0, -0.08), (0.0, 0.5)], false, at, s), false);
            if let Some(k) = circle(cx, cy - s * 0.46, s * 0.12) {
                fill(pm, &k, inkc, ts);
            }
        }
        Icon::Close => {
            shape(pm, poly(&[(-0.55, -0.55), (0.55, 0.55)], false, at, s), false);
            shape(pm, poly(&[(0.55, -0.55), (-0.55, 0.55)], false, at, s), false);
        }
        Icon::Drop => {
            let p = curve(at, s, |pb, m| {
                let st = m(0.0, -1.0);
                pb.move_to(st.0, st.1);
                let mut c = |a: Pt, b: Pt, e: Pt| pb.cubic_to(a.0, a.1, b.0, b.1, e.0, e.1);
                c(m(0.25, -0.5), m(0.85, 0.0), m(0.85, 0.4));
                c(m(0.85, 0.85), m(0.45, 1.0), m(0.0, 1.0));
                c(m(-0.45, 1.0), m(-0.85, 0.85), m(-0.85, 0.4));
                c(m(-0.85, 0.0), m(-0.25, -0.5), st);
            });
            shape(pm, p, true);
            if let Some(g) = ellipse(cx - s * 0.35, cy + s * 0.3, s * 0.1, s * 0.2) {
                fill(pm, &g, color([255, 255, 255], 150), ts);
            }
        }
        Icon::Pot => {
            shape(pm, poly(&[(-0.72, -0.1), (0.72, -0.1), (0.52, 0.95), (-0.52, 0.95)], true, at, s), true);
            shape(pm, poly(&[(-0.9, -0.58), (0.9, -0.58), (0.9, -0.1), (-0.9, -0.1)], true, at, s), true);
        }
        Icon::Packet => {
            shape(pm, poly(&[(-0.62, -0.92), (-0.31, -0.78), (0.0, -0.92), (0.31, -0.78), (0.62, -0.92), (0.62, 0.92), (-0.62, 0.92)], true, at, s), true);
            shape(pm, circle(cx, cy + s * 0.12, s * 0.3), false);
        }
        Icon::Flask => {
            shape(pm, poly(&[(-0.25, -0.92), (0.25, -0.92), (0.25, -0.3), (0.88, 0.82), (-0.88, 0.82), (-0.25, -0.3)], true, at, s), true);
            shape(pm, poly(&[(-0.5, 0.3), (0.5, 0.3)], false, at, s), false);
        }
        Icon::Frame => {
            shape(pm, poly(&[(-0.88, -0.72), (0.88, -0.72), (0.88, 0.72), (-0.88, 0.72)], true, at, s), true);
            shape(pm, poly(&[(-0.55, 0.45), (-0.1, -0.15), (0.2, 0.45)], false, at, s), false);
            shape(pm, circle(cx + s * 0.45, cy - s * 0.3, s * 0.17), false);
        }
        Icon::Check => {
            let c = color(ink, 255);
            if let Some(p) = poly(&[(-0.7, 0.0), (-0.2, 0.55), (0.8, -0.6)], false, at, s) {
                stroke(pm, &p, c, line * 1.5, ts);
            }
        }
        Icon::Lock => {
            shape(pm, poly(&[(-0.6, -0.1), (0.6, -0.1), (0.6, 0.88), (-0.6, 0.88)], true, at, s), true);
            shape(pm, curve(at, s, |pb, m| {
                let (a, c, b) = (m(-0.36, -0.1), m(0.0, -1.35), m(0.36, -0.1));
                pb.move_to(a.0, a.1);
                pb.quad_to(c.0, c.1, b.0, b.1);
            }), false);
        }
        Icon::Heart => {
            let p = curve(at, s, |pb, m| {
                let st = m(0.0, 0.9);
                pb.move_to(st.0, st.1);
                let (a, b, e) = (m(-1.25, 0.0), m(-0.8, -0.95), m(0.0, -0.32));
                pb.cubic_to(a.0, a.1, b.0, b.1, e.0, e.1);
                let (a, b, e) = (m(0.8, -0.95), m(1.25, 0.0), m(0.0, 0.9));
                pb.cubic_to(a.0, a.1, b.0, b.1, e.0, e.1);
            });
            shape(pm, p, true);
        }
        Icon::Leaf => {
            let p = curve(at, s, |pb, m| {
                let (st, c1, e1, c2, e2) = (m(-0.8, 0.8), m(-0.9, -0.5), m(0.85, -0.85), m(0.9, 0.55), m(-0.8, 0.8));
                pb.move_to(st.0, st.1);
                pb.quad_to(c1.0, c1.1, e1.0, e1.1);
                pb.quad_to(c2.0, c2.1, e2.0, e2.1);
            });
            shape(pm, p, true);
            shape(pm, poly(&[(-0.8, 0.8), (0.3, -0.3)], false, at, s), false);
        }
        Icon::Sparkle => {
            for (a, b) in [((0.0, -1.0), (0.0, 1.0)), ((-1.0, 0.0), (1.0, 0.0)), ((-0.5, -0.5), (0.5, 0.5)), ((0.5, -0.5), (-0.5, 0.5))] {
                shape(pm, poly(&[a, b], false, at, s * 0.9), false);
            }
        }
        Icon::Squiggle => {
            let pts: Vec<Pt> = (0..16).map(|i| (-1.0 + i as f32 / 7.5, (i as f32 * 1.1).sin() * 0.35)).collect();
            shape(pm, poly(&pts, false, at, s), false);
        }
    }
}

/// A rubber-stamp ring around a spot (tab icons, badges).
#[allow(clippy::too_many_arguments)]
pub fn stamp_ring(pm: &mut PixmapMut<'_>, ts: Transform, cx: f32, cy: f32, r: f32, seed: u32, tone: Rgb, alpha: u8) {
    if let Some(p) = hand_circle(cx, cy, r, seed) {
        stroke(pm, &p, color(tone, alpha), 1.4, ts);
    }
}

// ---- text ----------------------------------------------------------------------------------------------------------

/// The face for the title: `Hand` (Segoe Print) when that font has every Vietnamese diacritic, else the bold UI face. Decided once.
pub fn title_face() -> Face {
    static FACE: OnceLock<Face> = OnceLock::new();
    *FACE.get_or_init(|| match first_covering_font(&crate::render::text::font_dir()) {
        Some(name) if name == crate::render::text::HAND_FONTS[0] => Face::Hand,
        _ => Face::UiBold,
    })
}

fn first_covering_font(dir: &std::path::Path) -> Option<&'static str> {
    TITLE_FONT_CANDIDATES.into_iter().find(|name| {
        let Ok(bytes) = std::fs::read(dir.join(name)) else { return false };
        let Ok(font) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) else { return false };
        TITLE_GLYPH_PROBE.chars().all(|c| font.lookup_glyph_index(c) != 0)
    })
}

/// Draws `s` with its top at `y` and its left at `x` (layer px); `size` is the logical font size, `k` the layer scale.
#[allow(clippy::too_many_arguments)]
pub fn text(pm: &mut PixmapMut<'_>, fonts: &mut Fonts, face: Face, size: f32, k: f32, c: Rgb, alpha: u8, s: &str, x: f32, y: f32) {
    let px = size * k;
    let style = TextStyle { face, px, color: color(c, alpha) };
    let baseline = y + fonts.ascent(face, px);
    fonts.draw(pm, &style, s, PointF::new(x, baseline));
}

/// Width of `s` in layer px.
pub fn text_w(fonts: &mut Fonts, face: Face, size: f32, k: f32, s: &str) -> f32 {
    fonts.measure(face, size * k, s)
}

/// `s` cut with "..." so it is at most `max_w` layer px wide.
pub fn fit(fonts: &mut Fonts, face: Face, size: f32, k: f32, s: &str, max_w: f32) -> String {
    if text_w(fonts, face, size, k, s) <= max_w {
        return s.to_string();
    }
    let mut out: Vec<char> = s.chars().collect();
    while out.len() > 1 {
        out.pop();
        let cut: String = out.iter().collect::<String>().trim_end().to_string() + "...";
        if text_w(fonts, face, size, k, &cut) <= max_w {
            return cut;
        }
    }
    "...".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wobble_is_stable_and_bounded() {
        assert_eq!(wobble(7, 3), wobble(7, 3));
        assert!((0..200).all(|i| wobble(11, i).abs() <= 1.0));
        assert_ne!(wobble(7, 3), wobble(7, 4));
    }

    #[test]
    fn a_hand_drawn_outline_is_the_same_every_time() {
        let r = RectF::new(0.0, 0.0, 120.0, 40.0);
        let a = hand_rect(&r, 3, 0.7).map(|p| p.bounds());
        assert_eq!(a, hand_rect(&r, 3, 0.7).map(|p| p.bounds()));
        assert_ne!(a, hand_rect(&r, 4, 0.7).map(|p| p.bounds()));
    }
}
