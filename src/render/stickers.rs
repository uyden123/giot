//! Sticker art (docs/arch/architecture.md § Progress): 80 code-drawn stickers, 8 per themed set. A sticker is drawn into a square `rect` with a die-cut white border and a slight tilt from the id.
//! Motifs are authored in a 100 x 100 box centered on the origin (y down); `motif` picks one by `(set, slot)`.

use crate::geom::RectF;
use crate::render::particles::shape;
use crate::render::{fill, rounded_rect, stroke};
use crate::stickers::{StickerId, StickerSet};
use std::f32::consts::PI;
use tiny_skia::{Color, Path, PathBuilder, PixmapMut, Transform};

type Rgb = (u8, u8, u8);
type Pt = (f32, f32);

const WHITE: Rgb = (255, 255, 255);
const INK: Rgb = (52, 44, 60);
const SILHOUETTE_EDGE: Rgb = (112, 118, 130);
const SILHOUETTE_PLATE: (Rgb, Rgb) = ((204, 208, 216), (222, 225, 231));
const FULL_TURN: f32 = 2.0 * PI - 0.01;

/// Plate color and the lighter glow behind the motif, per set in `StickerSet::ALL` order.
const PLATES: [(Rgb, Rgb); 10] = [
    ((184, 224, 250), (226, 244, 255)),
    ((196, 232, 168), (236, 250, 218)),
    ((255, 218, 186), (255, 242, 224)),
    ((255, 206, 224), (255, 238, 246)),
    ((206, 198, 248), (240, 236, 255)),
    ((255, 228, 166), (255, 246, 214)),
    ((170, 208, 252), (222, 238, 255)),
    ((158, 228, 222), (214, 246, 242)),
    ((238, 216, 188), (250, 238, 220)),
    ((255, 196, 212), (255, 232, 238)),
];

const BLUE: Rgb = (86, 170, 236);
const GREEN: Rgb = (96, 184, 98);
const RED: Rgb = (232, 70, 78);
const YELLOW: Rgb = (255, 214, 70);
const ORANGE: Rgb = (255, 160, 64);
const PINK: Rgb = (255, 150, 188);
const BROWN: Rgb = (168, 112, 70);
const CREAM: Rgb = (255, 240, 214);
const PALE: Rgb = (240, 246, 255);

/// Draws sticker `id` filling `rect`; `owned == false` draws its grey silhouette with a "?" (the book shows the whole set).
pub fn draw_sticker(pm: &mut PixmapMut<'_>, id: StickerId, rect: RectF, owned: bool, t: f32) {
    let side = rect.width().min(rect.height());
    if !(side.is_finite() && side > 2.0 && rect.left.is_finite() && rect.top.is_finite() && id.is_valid()) {
        return;
    }
    let t = if t.is_finite() { t } else { 0.0 };
    let tilt = ((usize::from(id.0) * 5 + 2) % 9) as f32 - 4.0;
    let c = rect.center();
    let ts = Transform::from_translate(c.x, c.y).pre_rotate(tilt).pre_scale(side * 0.0094, side * 0.0094);
    let (plate, glow) = if owned { PLATES[id.set().index()] } else { SILHOUETTE_PLATE };
    let mut pen = Pen { pm, ts, grey: !owned, bg: plate };
    pen.backing((usize::from(id.0) * 5 + 1) % 3, plate, glow, id);
    motif(&mut pen, id.set(), id.slot());
    if owned {
        let tw = (1.7 * t + f32::from(id.0)).sin().max(0.0);
        if tw > 0.05 {
            pen.flat(shape::sparkle(33.0, -33.0, 7.0 * tw), WHITE, 0.95);
        }
    } else {
        pen.question_badge();
    }
}

struct Pen<'a, 'b> {
    pm: &'a mut PixmapMut<'b>,
    ts: Transform,
    grey: bool,
    /// The plate color, for cut-outs (a bite, a donut hole).
    bg: Rgb,
}

impl Pen<'_, '_> {
    fn tone(&self, c: Rgb) -> Rgb {
        if self.grey {
            let l = (u32::from(c.0) * 3 + u32::from(c.1) * 6 + u32::from(c.2)) / 10;
            let g = (150 + l / 10) as u8;
            (g, g.saturating_add(4), g.saturating_add(12))
        } else {
            c
        }
    }

    fn edge(&self, c: Rgb) -> Rgb {
        if self.grey {
            SILHOUETTE_EDGE
        } else {
            (c.0 / 2, c.1 / 2, c.2 / 2)
        }
    }

    fn color(&self, c: Rgb, alpha: f32) -> Color {
        let c = self.tone(c);
        Color::from_rgba8(c.0, c.1, c.2, (alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
    }

    fn at(&mut self, x: f32, y: f32, deg: f32, f: impl FnOnce(&mut Pen<'_, '_>)) {
        let old = self.ts;
        self.ts = old.pre_translate(x, y).pre_rotate(deg);
        f(self);
        self.ts = old;
    }

    fn flat(&mut self, path: Option<Path>, col: Rgb, alpha: f32) {
        if let Some(p) = path {
            let c = self.color(col, alpha);
            fill(self.pm, &p, c, self.ts);
        }
    }

    fn line_path(&mut self, path: Option<Path>, col: Rgb, w: f32) {
        if let Some(p) = path {
            let c = self.color(col, 1.0);
            stroke(self.pm, &p, c, w, self.ts);
        }
    }

    /// A filled shape with its darker outline.
    fn shape(&mut self, path: Option<Path>, body: Rgb) {
        if let Some(p) = path {
            let (b, e) = (self.color(body, 1.0), self.edge(body));
            fill(self.pm, &p, b, self.ts);
            stroke(self.pm, &p, Color::from_rgba8(e.0, e.1, e.2, 255), 2.0, self.ts);
        }
    }

    /// Several overlapping shapes drawn as one outlined silhouette.
    fn blob(&mut self, parts: Vec<Option<Path>>, body: Rgb) {
        let e = self.edge(body);
        let edge = Color::from_rgba8(e.0, e.1, e.2, 255);
        for p in parts.iter().flatten() {
            stroke(self.pm, p, edge, 4.0, self.ts);
        }
        let b = self.color(body, 1.0);
        for p in parts.iter().flatten() {
            fill(self.pm, p, b, self.ts);
        }
    }

    fn c(&mut self, x: f32, y: f32, r: f32, col: Rgb) {
        self.shape(shape::ellipse_at(x, y, r, r), col);
    }

    fn e(&mut self, x: f32, y: f32, rx: f32, ry: f32, col: Rgb) {
        self.shape(shape::ellipse_at(x, y, rx, ry), col);
    }

    fn r(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rad: f32, col: Rgb) {
        self.shape(rounded_rect(&RectF::new(x0, y0, x1, y1), rad), col);
    }

    fn poly(&mut self, pts: &[Pt], col: Rgb) {
        self.shape(polygon(pts), col);
    }

    fn dot(&mut self, x: f32, y: f32, r: f32, col: Rgb) {
        self.flat(shape::ellipse_at(x, y, r, r), col, 1.0);
    }

    fn ln(&mut self, pts: &[Pt], w: f32, col: Rgb) {
        let mut pb = PathBuilder::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            if i == 0 {
                pb.move_to(*x, *y);
            } else {
                pb.line_to(*x, *y);
            }
        }
        self.line_path(pb.finish(), col, w);
    }

    fn q(&mut self, a: Pt, ctl: Pt, b: Pt, w: f32, col: Rgb) {
        let mut pb = PathBuilder::new();
        pb.move_to(a.0, a.1);
        pb.quad_to(ctl.0, ctl.1, b.0, b.1);
        self.line_path(pb.finish(), col, w);
    }

    /// A circular arc stroke around `center` from angle `span.0` to `span.1` (radians, y down).
    fn arc(&mut self, center: Pt, r: f32, span: Pt, w: f32, col: Rgb) {
        let mut pb = PathBuilder::new();
        pb.move_to(center.0 + r * span.0.cos(), center.1 + r * span.0.sin());
        shape::arc(&mut pb, center.0, center.1, r, r, span.0, span.1);
        self.line_path(pb.finish(), col, w);
    }

    fn heart(&mut self, x: f32, y: f32, s: f32, col: Rgb) {
        self.shape(shape::heart(x, y, s), col);
    }

    fn star(&mut self, x: f32, y: f32, ro: f32, ri: f32, n: u32, col: Rgb) {
        self.shape(shape::star(x, y, ro, ri, 0.0, n), col);
    }

    fn drop(&mut self, x: f32, y: f32, r: f32, tip: f32, col: Rgb) {
        self.shape(shape::teardrop(x, y, r, tip, 0.5), col);
    }

    fn leaf(&mut self, x: f32, y: f32, s: f32, deg: f32, col: Rgb) {
        self.at(x, y, deg, |p| p.shape(shape::leaf(s, 0.5), col));
    }

    fn glint(&mut self, x: f32, y: f32, rx: f32, ry: f32) {
        self.at(x, y, -28.0, |p| p.flat(shape::ellipse_at(0.0, 0.0, rx, ry), WHITE, 0.75));
    }

    /// A small happy face centered at (x, y), half-width `s`.
    fn face(&mut self, x: f32, y: f32, s: f32) {
        for side in [-1.0f32, 1.0] {
            self.dot(x + side * 0.42 * s, y, 0.16 * s, INK);
            self.dot(x + side * 0.42 * s - 0.05 * s, y - 0.06 * s, 0.05 * s, WHITE);
            self.flat(shape::ellipse_at(x + side * 0.72 * s, y + 0.34 * s, 0.2 * s, 0.12 * s), (255, 130, 150), 0.6);
        }
        let mut pb = PathBuilder::new();
        pb.move_to(x - 0.2 * s, y + 0.3 * s);
        pb.quad_to(x, y + 0.55 * s, x + 0.2 * s, y + 0.3 * s);
        self.line_path(pb.finish(), INK, (0.12 * s).max(1.1));
    }

    fn question_badge(&mut self) {
        self.at(31.0, 31.0, 0.0, |p| {
            p.flat(shape::ellipse_at(0.0, 0.0, 10.5, 10.5), WHITE, 1.0);
            p.flat(shape::ellipse_at(0.0, 0.0, 8.5, 8.5), (150, 156, 170), 1.0);
            let mut pb = PathBuilder::new();
            pb.move_to(-3.4, -3.2);
            pb.cubic_to(-3.4, -9.0, 4.2, -9.0, 4.2, -3.8);
            pb.cubic_to(4.2, -1.0, 0.2, -1.2, 0.2, 2.2);
            p.line_path(pb.finish(), WHITE, 2.4);
            p.flat(shape::ellipse_at(0.2, 5.6, 1.5, 1.5), WHITE, 1.0);
        });
    }

    /// Shadow, white die-cut border, the plate, the glow behind the motif and a few specks.
    fn backing(&mut self, kind: usize, plate: Rgb, glow: Rgb, id: StickerId) {
        let outline = |half: f32| match kind {
            0 => rounded_rect(&RectF::new(-half, -half, half, half), half * 0.34),
            1 => shape::ellipse_at(0.0, 0.0, half, half),
            _ => rounded_rect(&RectF::new(-half, -half, half, half), half * 0.15),
        };
        if let Some(p) = outline(46.5) {
            fill(self.pm, &p, Color::from_rgba8(30, 24, 40, 46), self.ts.post_concat(Transform::from_translate(1.6, 2.6)));
            fill(self.pm, &p, Color::WHITE, self.ts);
            stroke(self.pm, &p, Color::from_rgba8(206, 210, 220, 255), 1.2, self.ts);
        }
        self.flat(outline(40.0), plate, 1.0);
        self.flat(shape::ellipse_at(0.0, 0.0, 33.0, 31.0), glow, 0.8);
        let n = usize::from(id.0);
        for (i, (x, y)) in [(-27.0f32, -28.0f32), (28.0, -22.0), (-28.0, 26.0)].into_iter().enumerate() {
            let r = 1.6 + ((n + i) % 3) as f32 * 0.7;
            self.flat(shape::ellipse_at(x, y, r, r), WHITE, 0.8);
        }
    }
}

fn polygon(pts: &[Pt]) -> Option<Path> {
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

/// A dome of half-width `rx` and height `ry` standing on the line `y`.
fn dome(x: f32, y: f32, rx: f32, ry: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(x - rx, y);
    shape::arc(&mut pb, x, y, rx, ry, PI, 2.0 * PI);
    pb.close();
    pb.finish()
}

fn cloud(p: &mut Pen<'_, '_>, scale: f32, col: Rgb) {
    let s = scale;
    p.blob(
        vec![shape::ellipse_at(-13.0 * s, 6.0 * s, 12.0 * s, 11.0 * s), shape::ellipse_at(2.0 * s, -6.0 * s, 16.0 * s, 15.0 * s), shape::ellipse_at(16.0 * s, 6.0 * s, 12.0 * s, 10.0 * s), rounded_rect(&RectF::new(-24.0 * s, 6.0 * s, 26.0 * s, 17.0 * s), 6.0 * s)],
        col,
    );
}

fn motif(p: &mut Pen<'_, '_>, set: StickerSet, slot: usize) {
    match set {
        StickerSet::Water => water(p, slot),
        StickerSet::Garden => garden(p, slot),
        StickerSet::Seasons => seasons(p, slot),
        StickerSet::Friends => friends(p, slot),
        StickerSet::Games => games(p, slot),
        StickerSet::Treats => treats(p, slot),
        StickerSet::Sky => sky(p, slot),
        StickerSet::Sea => sea(p, slot),
        StickerSet::Home => home(p, slot),
        StickerSet::Party => party(p, slot),
    }
}

fn water(p: &mut Pen<'_, '_>, slot: usize) {
    match slot {
        0 => {
            p.drop(0.0, 5.0, 20.0, 36.0, BLUE);
            p.glint(-8.0, 0.0, 3.5, 7.0);
            p.face(0.0, 8.0, 10.0);
        }
        1 => {
            p.poly(&[(-18.0, -16.0), (18.0, -16.0), (14.0, 28.0), (-14.0, 28.0)], (226, 242, 254));
            p.flat(polygon(&[(-16.0, 0.0), (16.0, 0.0), (14.0, 28.0), (-14.0, 28.0)]), BLUE, 1.0);
            p.e(0.0, -16.0, 18.0, 4.5, (206, 232, 250));
            p.dot(-5.0, 10.0, 2.4, (200, 234, 255));
            p.dot(5.0, 16.0, 1.8, (200, 234, 255));
            p.ln(&[(-12.0, -10.0), (-10.0, 18.0)], 2.0, WHITE);
        }
        2 => {
            for (x, y) in [(-12.0, 17.0), (0.0, 25.0), (12.0, 17.0)] {
                p.drop(x, y, 3.8, 9.0, BLUE);
            }
            p.at(0.0, -4.0, 0.0, |p| cloud(p, 1.0, (232, 238, 248)));
        }
        3 => {
            p.r(-11.0, -10.0, 11.0, 30.0, 7.0, (170, 220, 250));
            p.r(-5.5, -22.0, 5.5, -9.0, 2.0, (190, 230, 252));
            p.r(-7.0, -29.0, 7.0, -21.0, 2.5, (240, 120, 70));
            p.flat(rounded_rect(&RectF::new(-9.5, 4.0, 9.5, 18.0), 2.0), WHITE, 0.9);
            p.drop(0.0, 12.0, 3.4, 7.0, BLUE);
            p.ln(&[(-7.0, -4.0), (-7.0, 22.0)], 2.0, WHITE);
        }
        4 => {
            for (x, y, r) in [(-9.0, 6.0, 15.0), (14.0, -12.0, 9.0), (15.0, 17.0, 6.0)] {
                p.c(x, y, r, (206, 236, 255));
                p.glint(x - r * 0.35, y - r * 0.35, r * 0.2, r * 0.32);
            }
        }
        5 => {
            p.r(-28.0, -18.0, 4.0, -8.0, 3.0, (170, 182, 196));
            p.r(-6.0, -18.0, 6.0, 4.0, 3.0, (150, 162, 178));
            p.r(-19.0, -27.0, -9.0, -18.0, 3.0, RED);
            p.drop(0.0, 12.0, 4.4, 10.0, BLUE);
            p.drop(0.0, 27.0, 3.4, 8.0, BLUE);
        }
        6 => {
            p.drop(0.0, -10.0, 7.0, 16.0, BLUE);
            p.e(0.0, 14.0, 29.0, 11.0, BLUE);
            p.e(0.0, 14.0, 18.0, 6.0, (120, 192, 244));
            p.e(0.0, 14.0, 9.0, 3.0, (170, 218, 250));
        }
        _ => {
            let mut pb = PathBuilder::new();
            pb.move_to(-28.0, 2.0);
            shape::arc(&mut pb, 0.0, 2.0, 28.0, 26.0, PI, 2.0 * PI);
            for i in 0..4 {
                let x = 28.0 - 14.0 * i as f32;
                pb.quad_to(x - 3.5, 8.0, x - 7.0, 2.0);
            }
            pb.close();
            p.shape(pb.finish(), RED);
            for (x0, x1) in [(0.0, 0.0), (-14.0, -9.0), (14.0, 9.0)] {
                p.ln(&[(x0, if x0 == 0.0 { -24.0 } else { -17.0 }), (x1, 2.0)], 2.0, (150, 30, 40));
            }
            p.q((0.0, 2.0), (0.0, 22.0), (-9.0, 22.0), 3.0, (90, 70, 60));
            p.drop(-20.0, 20.0, 2.6, 6.0, BLUE);
            p.drop(18.0, 22.0, 2.6, 6.0, BLUE);
        }
    }
}

fn garden(p: &mut Pen<'_, '_>, slot: usize) {
    let soil = (126, 84, 56);
    match slot {
        0 => {
            p.e(0.0, 28.0, 30.0, 8.0, soil);
            p.at(-8.0, 4.0, 24.0, |p| {
                p.e(0.0, 0.0, 10.0, 16.0, (170, 120, 70));
                p.ln(&[(0.0, -12.0), (0.0, 12.0)], 1.8, (112, 76, 44));
            });
            p.at(12.0, 10.0, -18.0, |p| p.e(0.0, 0.0, 8.0, 13.0, (190, 140, 84)));
        }
        1 => {
            p.e(0.0, 26.0, 28.0, 9.0, soil);
            p.q((0.0, 24.0), (-2.0, 8.0), (0.0, -6.0), 4.0, (70, 150, 70));
            p.leaf(-12.0, -10.0, 11.0, -62.0, GREEN);
            p.leaf(12.0, -14.0, 13.0, 58.0, (130, 210, 110));
        }
        2 => {
            p.ln(&[(0.0, 4.0), (0.0, 32.0)], 4.5, (70, 150, 70));
            p.leaf(11.0, 22.0, 9.0, 70.0, GREEN);
            for i in 0..12 {
                p.at(0.0, -6.0, 30.0 * i as f32, |p| p.e(0.0, -17.0, 5.2, 10.0, YELLOW));
            }
            p.c(0.0, -6.0, 11.0, (120, 76, 44));
            for (x, y) in [(-4.0, -9.0), (3.0, -3.0), (4.0, -10.0), (-3.0, -2.0)] {
                p.dot(x, y, 1.3, (70, 44, 28));
            }
        }
        3 => {
            p.c(0.0, 7.0, 22.0, (232, 66, 58));
            p.glint(-10.0, -2.0, 4.0, 8.0);
            p.star(0.0, -13.0, 11.0, 4.0, 5, GREEN);
            p.ln(&[(0.0, -14.0), (2.0, -24.0)], 3.0, (80, 150, 70));
        }
        4 => {
            p.at(-14.0, -15.0, -35.0, |p| p.e(0.0, 0.0, 7.0, 12.0, (214, 238, 252)));
            p.at(2.0, -20.0, 10.0, |p| p.e(0.0, 0.0, 7.0, 12.0, (214, 238, 252)));
            p.e(3.0, 6.0, 21.0, 15.0, YELLOW);
            p.flat(shape::ellipse_at(-1.0, 6.0, 3.5, 13.0), (60, 46, 40), 1.0);
            p.flat(shape::ellipse_at(10.0, 6.0, 3.5, 11.5), (60, 46, 40), 1.0);
            p.c(-16.0, 4.0, 9.0, (250, 196, 56));
            p.dot(-19.0, 2.0, 1.8, INK);
            p.poly(&[(22.0, 4.0), (30.0, 6.0), (22.0, 10.0)], (60, 46, 40));
        }
        5 => {
            p.q((0.0, -2.0), (-3.0, -12.0), (0.0, -16.0), 3.0, (70, 150, 70));
            for i in 0..5 {
                p.at(0.0, -20.0, 72.0 * i as f32, |p| p.e(0.0, -7.0, 5.2, 8.0, PINK));
            }
            p.c(0.0, -20.0, 5.0, YELLOW);
            p.poly(&[(-16.0, 4.0), (16.0, 4.0), (12.0, 29.0), (-12.0, 29.0)], (214, 120, 80));
            p.r(-19.0, -3.0, 19.0, 7.0, 3.0, (226, 138, 96));
        }
        6 => {
            p.arc((-17.0, 6.0), 10.0, (PI * 0.5, PI * 1.5), 3.4, (70, 130, 160));
            p.poly(&[(8.0, 4.0), (26.0, -14.0), (31.0, -9.0), (12.0, 14.0)], (96, 170, 210));
            p.r(-18.0, -8.0, 10.0, 22.0, 5.0, (96, 170, 210));
            p.e(30.0, -13.0, 5.0, 3.0, (130, 196, 226));
            p.flat(rounded_rect(&RectF::new(-14.0, -2.0, -8.0, 14.0), 2.0), WHITE, 0.6);
            for (x, y) in [(33.0, 0.0), (28.0, 6.0)] {
                p.drop(x, y, 2.2, 5.0, BLUE);
            }
        }
        _ => {
            p.q((0.0, 2.0), (4.0, 18.0), (-2.0, 32.0), 3.2, (70, 150, 70));
            for deg in [0.0f32, 90.0, 180.0, 270.0] {
                p.at(0.0, 0.0, deg, |p| p.heart(0.0, -11.0, 10.5, (96, 196, 96)));
            }
            p.glint(-8.0, -12.0, 2.2, 4.0);
        }
    }
}

fn seasons(p: &mut Pen<'_, '_>, slot: usize) {
    match slot {
        0 => {
            for i in 0..5 {
                p.at(0.0, 0.0, 72.0 * i as f32, |p| p.e(0.0, -14.0, 9.0, 13.0, (255, 182, 208)));
            }
            p.c(0.0, 0.0, 6.5, YELLOW);
            for deg in [20.0f32, 100.0, 170.0, 240.0, 310.0] {
                p.at(0.0, 0.0, deg, |p| p.dot(0.0, -3.4, 0.9, (190, 100, 60)));
            }
            p.leaf(18.0, 24.0, 7.0, 40.0, GREEN);
        }
        1 => {
            for i in 0..10 {
                p.at(0.0, 0.0, 36.0 * i as f32, |p| p.poly(&[(-4.0, -19.0), (4.0, -19.0), (0.0, -31.0)], ORANGE));
            }
            p.c(0.0, 0.0, 18.0, YELLOW);
            p.r(-14.0, -7.0, -2.0, 2.0, 3.0, INK);
            p.r(2.0, -7.0, 14.0, 2.0, 3.0, INK);
            p.ln(&[(-2.0, -4.0), (2.0, -4.0)], 1.8, INK);
            p.q((-6.0, 8.0), (0.0, 13.0), (6.0, 8.0), 2.0, (170, 70, 40));
        }
        2 => {
            p.star(0.0, 3.0, 29.0, 15.0, 5, (234, 100, 46));
            p.ln(&[(0.0, 4.0), (0.0, 18.0)], 2.0, (150, 60, 30));
            p.ln(&[(0.0, 4.0), (-14.0, -8.0)], 1.6, (150, 60, 30));
            p.ln(&[(0.0, 4.0), (14.0, -8.0)], 1.6, (150, 60, 30));
            p.ln(&[(0.0, 22.0), (0.0, 30.0)], 3.0, (120, 70, 40));
        }
        3 => {
            let arms = |p: &mut Pen<'_, '_>, w: f32, col: Rgb| {
                for deg in [0.0f32, 60.0, 120.0] {
                    p.at(0.0, 0.0, deg, |p| {
                        p.ln(&[(0.0, -28.0), (0.0, 28.0)], w, col);
                        for y in [-17.0f32, 17.0] {
                            p.ln(&[(-8.0, y - 8.0), (0.0, y), (8.0, y - 8.0)], w, col);
                        }
                    });
                }
            };
            arms(p, 6.0, (96, 156, 226));
            arms(p, 3.0, PALE);
            p.dot(0.0, 0.0, 4.0, WHITE);
        }
        4 => {
            p.r(-18.0, -27.0, 18.0, 27.0, 4.0, (224, 54, 62));
            p.poly(&[(-18.0, -27.0), (18.0, -27.0), (0.0, -6.0)], (192, 36, 48));
            p.c(0.0, -3.0, 7.5, (255, 208, 80));
            p.ln(&[(-13.0, 18.0), (13.0, 18.0)], 2.0, (255, 208, 80));
            p.ln(&[(-13.0, 22.0), (13.0, 22.0)], 1.4, (255, 208, 80));
        }
        5 => {
            p.r(-4.0, 20.0, 4.0, 30.0, 1.0, BROWN);
            p.poly(&[(0.0, -20.0), (14.0, -2.0), (-14.0, -2.0)], (70, 160, 84));
            p.poly(&[(0.0, -10.0), (20.0, 12.0), (-20.0, 12.0)], (60, 146, 76));
            p.poly(&[(0.0, 0.0), (26.0, 22.0), (-26.0, 22.0)], (50, 130, 68));
            p.star(0.0, -26.0, 7.0, 3.0, 5, YELLOW);
            for (x, y, col) in [(-8.0, 12.0, RED), (9.0, 6.0, (80, 150, 240)), (4.0, 17.0, YELLOW), (-3.0, -3.0, PINK)] {
                p.c(x, y, 2.6, col);
            }
        }
        6 => {
            p.r(-22.0, -22.0, 22.0, 22.0, 5.0, (92, 156, 74));
            p.ln(&[(-22.0, -11.0), (22.0, -11.0)], 1.2, (140, 200, 110));
            p.ln(&[(-22.0, 11.0), (22.0, 11.0)], 1.2, (140, 200, 110));
            p.ln(&[(-22.0, 0.0), (22.0, 0.0)], 3.0, (214, 184, 100));
            p.ln(&[(0.0, -22.0), (0.0, 22.0)], 3.0, (214, 184, 100));
            p.dot(0.0, 0.0, 3.4, (214, 184, 100));
        }
        _ => {
            p.c(0.0, 15.0, 16.0, PALE);
            p.c(0.0, -12.0, 11.5, PALE);
            p.r(-12.0, -26.0, 12.0, -22.0, 1.0, INK);
            p.r(-8.0, -36.0, 8.0, -25.0, 2.0, INK);
            p.dot(-4.0, -14.0, 1.6, INK);
            p.dot(4.0, -14.0, 1.6, INK);
            p.poly(&[(0.0, -11.0), (11.0, -9.0), (0.0, -7.0)], ORANGE);
            p.r(-12.0, -3.0, 12.0, 2.0, 2.0, RED);
            p.dot(0.0, 10.0, 1.8, INK);
            p.dot(0.0, 18.0, 1.8, INK);
            p.ln(&[(-16.0, 12.0), (-28.0, 4.0)], 2.4, BROWN);
            p.ln(&[(16.0, 12.0), (28.0, 4.0)], 2.4, BROWN);
        }
    }
}

fn friends(p: &mut Pen<'_, '_>, slot: usize) {
    match slot {
        0 => {
            p.q((3.0, -14.0), (8.0, -26.0), (13.0, -32.0), 3.4, (230, 70, 100));
            p.poly(&[(-17.0, -14.0), (17.0, -14.0), (13.0, 28.0), (-13.0, 28.0)], (250, 226, 196));
            p.flat(polygon(&[(-15.5, 2.0), (15.5, 2.0), (13.0, 28.0), (-13.0, 28.0)]), (206, 150, 100), 1.0);
            p.e(0.0, -14.0, 18.0, 4.5, (252, 244, 232));
            p.face(0.0, 8.0, 10.0);
            for (x, y) in [(-7.0, 24.0), (0.0, 25.0), (7.0, 24.0)] {
                p.dot(x, y, 2.2, (60, 36, 28));
            }
        }
        1 => {
            p.r(-21.0, -21.0, 21.0, 21.0, 9.0, (190, 236, 250));
            p.flat(rounded_rect(&RectF::new(-17.0, -17.0, -6.0, -4.0), 4.0), WHITE, 0.55);
            p.face(0.0, 2.0, 12.0);
            p.ln(&[(8.0, -13.0), (14.0, -7.0)], 1.6, WHITE);
        }
        2 => {
            p.at(0.0, -1.0, 0.0, |p| cloud(p, 1.0, (244, 246, 254)));
            p.face(1.0, 3.0, 12.0);
        }
        3 => {
            for i in 0..12 {
                let len = if i % 2 == 0 { 31.0 } else { 27.0 };
                p.at(0.0, 0.0, 30.0 * i as f32, |p| p.poly(&[(-3.6, -20.0), (3.6, -20.0), (0.0, -len)], (255, 120, 50)));
            }
            p.c(0.0, 0.0, 19.0, (255, 176, 60));
            p.r(-14.0, -8.0, -2.0, 1.0, 3.0, INK);
            p.r(2.0, -8.0, 14.0, 1.0, 3.0, INK);
            p.ln(&[(-2.0, -5.0), (2.0, -5.0)], 1.8, INK);
            p.q((-8.0, 6.0), (0.0, 15.0), (8.0, 6.0), 2.2, (150, 60, 30));
        }
        4 => {
            p.poly(&[(-22.0, -4.0), (-18.0, -26.0), (-4.0, -14.0)], (232, 170, 100));
            p.poly(&[(22.0, -4.0), (18.0, -26.0), (4.0, -14.0)], (232, 170, 100));
            p.poly(&[(-18.0, -9.0), (-16.0, -19.0), (-10.0, -13.0)], PINK);
            p.poly(&[(18.0, -9.0), (16.0, -19.0), (10.0, -13.0)], PINK);
            p.e(0.0, 4.0, 24.0, 21.0, (232, 170, 100));
            for x in [-6.0f32, 0.0, 6.0] {
                p.ln(&[(x, -15.0), (x, -9.0)], 2.0, (150, 90, 50));
            }
            p.face(0.0, 4.0, 11.0);
            p.poly(&[(-2.0, 10.0), (2.0, 10.0), (0.0, 13.0)], PINK);
            for side in [-1.0f32, 1.0] {
                p.ln(&[(side * 14.0, 10.0), (side * 30.0, 6.0)], 1.2, (90, 70, 60));
                p.ln(&[(side * 14.0, 13.0), (side * 30.0, 15.0)], 1.2, (90, 70, 60));
            }
        }
        5 => {
            p.r(-14.0, -14.0, 14.0, 30.0, 7.0, (150, 172, 194));
            p.r(-12.0, -27.0, 12.0, -13.0, 4.0, (62, 74, 96));
            p.ln(&[(-14.0, 0.0), (14.0, 0.0)], 2.2, (96, 116, 142));
            p.face(0.0, 14.0, 9.0);
            p.glint(-8.0, 8.0, 2.0, 7.0);
        }
        6 => {
            p.drop(0.0, 11.0, 16.0, 28.0, (140, 210, 250));
            p.glint(-7.0, 7.0, 2.6, 5.0);
            p.face(0.0, 14.0, 8.0);
            p.shape(dome(0.0, -14.0, 17.0, 14.0), YELLOW);
            p.ln(&[(0.0, -28.0), (0.0, -6.0)], 1.4, (190, 150, 30));
        }
        _ => {
            p.drop(0.0, 8.0, 22.0, 38.0, BLUE);
            p.glint(-9.0, 2.0, 3.6, 8.0);
            p.face(0.0, 10.0, 12.0);
            p.heart(21.0, -18.0, 5.0, (255, 100, 130));
            p.flat(shape::sparkle(-22.0, -20.0, 5.0), YELLOW, 1.0);
        }
    }
}

fn games(p: &mut Pen<'_, '_>, slot: usize) {
    match slot {
        0 => {
            p.blob(vec![rounded_rect(&RectF::new(-29.0, -14.0, 29.0, 12.0), 12.0), shape::ellipse_at(-20.0, 14.0, 9.0, 9.0), shape::ellipse_at(20.0, 14.0, 9.0, 9.0)], (112, 112, 204));
            p.r(-21.0, -4.0, -9.0, 0.0, 1.0, (40, 40, 80));
            p.r(-17.0, -8.0, -13.0, 4.0, 1.0, (40, 40, 80));
            p.c(10.0, -2.0, 3.6, RED);
            p.c(18.0, -6.0, 3.6, YELLOW);
            p.c(16.0, 5.0, 3.6, (90, 200, 120));
            p.ln(&[(-5.0, -2.0), (3.0, -2.0)], 2.0, (210, 210, 245));
        }
        1 => {
            p.arc((-14.0, -12.0), 8.0, (PI * 0.5, PI * 1.5), 3.0, (210, 150, 30));
            p.arc((14.0, -12.0), 8.0, (-PI * 0.5, PI * 0.5), 3.0, (210, 150, 30));
            p.poly(&[(-16.0, -24.0), (16.0, -24.0), (13.0, 0.0), (0.0, 8.0), (-13.0, 0.0)], (255, 204, 60));
            p.r(-3.5, 6.0, 3.5, 18.0, 1.0, (240, 180, 40));
            p.r(-12.0, 18.0, 12.0, 27.0, 3.0, (150, 100, 50));
            p.star(0.0, -12.0, 6.0, 2.6, 5, (255, 244, 180));
        }
        2 => {
            p.at(0.0, 0.0, -12.0, |p| {
                p.r(-20.0, -20.0, 20.0, 20.0, 7.0, (250, 250, 252));
                for (x, y) in [(-10.0, -10.0), (10.0, -10.0), (0.0, 0.0), (-10.0, 10.0), (10.0, 10.0)] {
                    p.dot(x, y, 3.6, INK);
                }
            });
        }
        3 => {
            p.blob(vec![rounded_rect(&RectF::new(-22.0, -12.0, 12.0, 22.0), 3.0), shape::ellipse_at(-5.0, -17.0, 6.5, 6.5), shape::ellipse_at(17.0, 5.0, 6.5, 6.5)], (170, 120, 226));
            let bg = p.bg;
            p.flat(shape::ellipse_at(-22.0, 5.0, 5.0, 5.0), bg, 1.0);
            p.flat(rounded_rect(&RectF::new(-17.0, -8.0, -4.0, -3.0), 2.0), WHITE, 0.4);
        }
        4 => {
            p.c(0.0, 0.0, 24.0, (240, 140, 50));
            p.ln(&[(0.0, -24.0), (0.0, 24.0)], 2.0, (110, 56, 30));
            p.ln(&[(-24.0, 0.0), (24.0, 0.0)], 2.0, (110, 56, 30));
            p.arc((-34.0, 0.0), 22.0, (-0.9, 0.9), 2.0, (110, 56, 30));
            p.arc((34.0, 0.0), 22.0, (PI - 0.9, PI + 0.9), 2.0, (110, 56, 30));
            p.glint(-10.0, -12.0, 3.0, 6.0);
        }
        5 => {
            p.poly(&[(-8.0, 12.0), (-16.0, 28.0), (6.0, 12.0)], (250, 250, 255));
            p.r(-27.0, -24.0, 27.0, 14.0, 13.0, (250, 250, 255));
            let mut pb = PathBuilder::new();
            pb.move_to(-7.0, -14.0);
            pb.cubic_to(-7.0, -24.0, 8.0, -24.0, 8.0, -14.0);
            pb.cubic_to(8.0, -8.0, 0.0, -8.0, 0.0, -1.0);
            p.line_path(pb.finish(), (120, 100, 210), 4.4);
            p.dot(0.0, 6.0, 2.8, (120, 100, 210));
        }
        6 => {
            p.c(0.0, -14.0, 8.5, (104, 80, 160));
            p.r(-9.0, -7.0, 9.0, -2.0, 2.0, (126, 100, 186));
            p.poly(&[(-6.0, -2.0), (6.0, -2.0), (11.0, 18.0), (-11.0, 18.0)], (104, 80, 160));
            p.r(-15.0, 17.0, 15.0, 27.0, 3.5, (126, 100, 186));
            p.glint(-3.0, -17.0, 1.8, 3.0);
        }
        _ => {
            p.poly(&[(-14.0, -30.0), (-3.0, -30.0), (3.0, -6.0), (-6.0, -6.0)], RED);
            p.poly(&[(14.0, -30.0), (3.0, -30.0), (-3.0, -6.0), (6.0, -6.0)], (70, 130, 226));
            p.c(0.0, 9.0, 18.0, (255, 204, 60));
            p.c(0.0, 9.0, 12.0, (255, 226, 120));
            p.star(0.0, 9.0, 9.0, 4.0, 5, (240, 170, 40));
        }
    }
}

fn treats(p: &mut Pen<'_, '_>, slot: usize) {
    match slot {
        0 => {
            p.q((4.0, -14.0), (10.0, -26.0), (15.0, -33.0), 3.8, (230, 70, 100));
            p.poly(&[(-16.0, -8.0), (16.0, -8.0), (12.0, 29.0), (-12.0, 29.0)], (236, 214, 180));
            p.flat(polygon(&[(-14.0, 4.0), (14.0, 4.0), (12.0, 29.0), (-12.0, 29.0)]), (190, 130, 86), 1.0);
            p.shape(dome(0.0, -8.0, 17.0, 10.0), (252, 246, 238));
            for (x, y) in [(-7.0, 24.0), (0.0, 25.0), (7.0, 24.0), (-4.0, 18.0), (4.0, 18.0), (0.0, 11.0)] {
                p.dot(x, y, 2.5, (60, 36, 28));
            }
        }
        1 => {
            p.poly(&[(-12.0, 2.0), (12.0, 2.0), (0.0, 32.0)], (230, 180, 100));
            p.ln(&[(-8.0, 8.0), (6.0, 20.0)], 1.2, (170, 120, 60));
            p.ln(&[(8.0, 8.0), (-6.0, 20.0)], 1.2, (170, 120, 60));
            p.c(0.0, -4.0, 14.0, PINK);
            p.c(0.0, -16.0, 11.5, (255, 244, 220));
            p.c(0.0, -29.0, 3.4, RED);
        }
        2 => {
            p.c(0.0, 0.0, 23.0, (224, 172, 102));
            for (x, y) in [(-8.0, -9.0), (6.0, -12.0), (10.0, 3.0), (-11.0, 5.0), (0.0, 9.0), (-1.0, -1.0)] {
                p.dot(x, y, 3.3, (96, 60, 40));
            }
            let bg = p.bg;
            for (x, y) in [(18.0, -16.0), (24.0, -9.0), (21.0, -2.0)] {
                p.flat(shape::ellipse_at(x, y, 5.5, 5.5), bg, 1.0);
            }
        }
        3 => {
            let mut rind = PathBuilder::new();
            rind.move_to(-27.0, -8.0);
            shape::arc(&mut rind, 0.0, -8.0, 27.0, 32.0, PI, 0.0);
            rind.close();
            p.shape(rind.finish(), (96, 180, 88));
            let mut flesh = PathBuilder::new();
            flesh.move_to(-23.0, -8.0);
            shape::arc(&mut flesh, 0.0, -8.0, 23.0, 27.0, PI, 0.0);
            flesh.close();
            p.flat(flesh.finish(), (244, 82, 96), 1.0);
            for (x, y) in [(-12.0, 4.0), (0.0, 10.0), (12.0, 4.0), (-5.0, 16.0), (6.0, 17.0)] {
                p.at(x, y, 12.0, |p| p.flat(shape::ellipse_at(0.0, 0.0, 1.8, 3.0), INK, 1.0));
            }
        }
        4 => {
            p.c(0.0, 0.0, 25.0, (230, 168, 96));
            p.c(0.0, 0.0, 21.0, (255, 150, 190));
            let bg = p.bg;
            p.c(0.0, 0.0, 8.0, bg);
            for (i, col) in [WHITE, YELLOW, (90, 190, 240), (120, 210, 120), WHITE, YELLOW, (90, 190, 240), (120, 210, 120)].into_iter().enumerate() {
                let a = i as f32 * PI / 4.0 + 0.3;
                p.at(15.0 * a.cos(), 15.0 * a.sin(), a.to_degrees(), |p| p.ln(&[(-2.6, 0.0), (2.6, 0.0)], 2.0, col));
            }
        }
        5 => {
            p.q((-6.0, -14.0), (-12.0, -22.0), (-6.0, -30.0), 2.0, (170, 170, 190));
            p.q((6.0, -14.0), (0.0, -22.0), (6.0, -30.0), 2.0, (170, 170, 190));
            p.arc((19.0, 6.0), 8.0, (-PI * 0.5, PI * 0.5), 3.4, (230, 226, 218));
            p.poly(&[(-20.0, -6.0), (20.0, -6.0), (15.0, 24.0), (-15.0, 24.0)], (250, 246, 240));
            p.e(0.0, -6.0, 20.0, 5.0, (104, 66, 44));
            p.e(0.0, 28.0, 27.0, 5.0, (226, 220, 212));
        }
        6 => {
            p.at(0.0, 3.0, -18.0, |p| {
                p.e(0.0, 0.0, 29.0, 13.0, (224, 164, 84));
                for x in [-12.0f32, 0.0, 12.0] {
                    p.ln(&[(x - 3.0, -8.0), (x + 3.0, 8.0)], 2.4, (246, 206, 130));
                }
            });
        }
        _ => {
            p.ln(&[(0.0, 12.0), (0.0, 32.0)], 3.4, (240, 236, 230));
            p.c(0.0, -8.0, 19.0, WHITE);
            for (r, col) in [(15.0, PINK), (10.0, WHITE), (5.0, PINK)] {
                p.arc((0.0, -8.0), r, (0.0, FULL_TURN), 3.4, col);
            }
            p.poly(&[(-3.0, 12.0), (3.0, 12.0), (8.0, 18.0), (-8.0, 18.0)], (255, 120, 170));
        }
    }
}

fn sky(p: &mut Pen<'_, '_>, slot: usize) {
    match slot {
        0 => {
            for i in 0..10 {
                p.at(-6.0, -8.0, 36.0 * i as f32, |p| p.poly(&[(-3.4, -15.0), (3.4, -15.0), (0.0, -25.0)], ORANGE));
            }
            p.c(-6.0, -8.0, 14.0, YELLOW);
            p.at(8.0, 12.0, 0.0, |p| cloud(p, 0.6, PALE));
        }
        1 => {
            let mut pb = PathBuilder::new();
            pb.move_to(8.0, -26.0);
            pb.cubic_to(-30.0, -26.0, -30.0, 26.0, 8.0, 26.0);
            pb.cubic_to(-12.0, 14.0, -12.0, -14.0, 8.0, -26.0);
            p.shape(pb.finish(), (255, 232, 140));
            p.star(18.0, -12.0, 5.0, 2.0, 5, YELLOW);
            p.star(22.0, 8.0, 3.5, 1.5, 5, YELLOW);
            p.q((-18.0, 0.0), (-16.0, 3.0), (-13.0, 2.0), 1.6, (150, 110, 30));
        }
        2 => {
            p.star(0.0, 2.0, 29.0, 14.0, 5, (255, 214, 64));
            p.glint(-8.0, -8.0, 2.6, 5.0);
            p.face(0.0, 4.0, 8.0);
        }
        3 => {
            cloud(p, 1.0, PALE);
            p.ln(&[(-14.0, 14.0), (10.0, 14.0)], 1.6, (206, 220, 240));
        }
        4 => {
            for (i, col) in [RED, ORANGE, YELLOW, GREEN, BLUE, (150, 100, 220)].into_iter().enumerate() {
                p.arc((0.0, 14.0), 26.0 - 3.6 * i as f32, (PI, 2.0 * PI), 4.2, col);
            }
            for x in [-1.0f32, 1.0] {
                p.blob(vec![shape::ellipse_at(x * 24.0, 16.0, 7.0, 6.0), shape::ellipse_at(x * 17.0, 17.0, 6.0, 5.0)], PALE);
            }
        }
        5 => {
            p.flat(polygon(&[(-28.0, 26.0), (6.0, -8.0), (12.0, -2.0)]), (255, 236, 160), 0.8);
            p.ln(&[(-22.0, 10.0), (-4.0, -4.0)], 2.0, WHITE);
            p.ln(&[(-14.0, 22.0), (2.0, 8.0)], 2.0, WHITE);
            p.star(15.0, -12.0, 16.0, 7.0, 5, (255, 214, 64));
        }
        6 => {
            p.ln(&[(-11.0, 14.0), (-6.0, 22.0)], 1.6, (90, 70, 60));
            p.ln(&[(11.0, 14.0), (6.0, 22.0)], 1.6, (90, 70, 60));
            p.r(-7.0, 21.0, 7.0, 30.0, 2.0, BROWN);
            p.c(0.0, -8.0, 22.0, RED);
            p.flat(shape::ellipse_at(0.0, -8.0, 9.0, 22.0), YELLOW, 1.0);
            p.flat(shape::ellipse_at(0.0, -8.0, 3.0, 22.0), (90, 160, 230), 1.0);
            p.arc((0.0, -8.0), 22.0, (0.0, FULL_TURN), 2.0, (130, 40, 50));
        }
        _ => {
            p.q((0.0, 22.0), (14.0, 26.0), (2.0, 34.0), 1.6, (120, 90, 70));
            for (x, y) in [(8.0, 27.0), (4.0, 31.0)] {
                p.poly(&[(x - 3.0, y - 2.0), (x + 3.0, y - 2.0), (x, y + 2.0)], RED);
            }
            p.poly(&[(0.0, -30.0), (18.0, -6.0), (0.0, 22.0), (-18.0, -6.0)], (255, 120, 150));
            p.flat(polygon(&[(0.0, -30.0), (18.0, -6.0), (0.0, -6.0)]), (255, 214, 90), 1.0);
            p.ln(&[(0.0, -30.0), (0.0, 22.0)], 1.6, (130, 50, 80));
            p.ln(&[(-18.0, -6.0), (18.0, -6.0)], 1.6, (130, 50, 80));
        }
    }
}

fn sea(p: &mut Pen<'_, '_>, slot: usize) {
    match slot {
        0 => {
            p.poly(&[(14.0, 0.0), (30.0, -12.0), (30.0, 12.0)], (255, 120, 60));
            p.e(-3.0, 0.0, 21.0, 13.0, (255, 150, 70));
            p.poly(&[(-4.0, -11.0), (6.0, -20.0), (10.0, -9.0)], (255, 120, 60));
            for x in [-2.0f32, 6.0] {
                p.ln(&[(x, -9.0), (x, 9.0)], 2.2, (255, 214, 190));
            }
            p.c(-14.0, -3.0, 3.6, WHITE);
            p.dot(-15.0, -3.0, 1.8, INK);
        }
        1 => {
            p.star(0.0, 2.0, 30.0, 13.0, 5, (255, 128, 108));
            for (x, y) in [(0.0, -10.0), (-9.0, 3.0), (9.0, 3.0), (-5.0, 12.0), (5.0, 12.0), (0.0, 0.0)] {
                p.dot(x, y, 1.8, (255, 206, 180));
            }
        }
        2 => {
            let mut pb = PathBuilder::new();
            pb.move_to(0.0, 26.0);
            pb.line_to(-26.0, 0.0);
            shape::arc(&mut pb, 0.0, 2.0, 26.0, 28.0, PI, 2.0 * PI);
            pb.close();
            p.shape(pb.finish(), (255, 196, 178));
            for i in 1..5 {
                let a = PI + PI * i as f32 / 5.0;
                p.ln(&[(0.0, 26.0), (26.0 * a.cos(), 2.0 + 28.0 * a.sin())], 1.6, (222, 132, 118));
            }
            p.r(-8.0, 22.0, 8.0, 29.0, 2.5, (255, 186, 166));
        }
        3 => {
            let bg = p.bg;
            for side in [-1.0f32, 1.0] {
                for y in [8.0f32, 14.0, 20.0] {
                    p.ln(&[(side * 14.0, y - 2.0), (side * 28.0, y + 2.0)], 2.6, (190, 50, 44));
                }
                p.ln(&[(side * 9.0, -6.0), (side * 9.0, -16.0)], 2.0, (190, 50, 44));
                p.dot(side * 9.0, -17.0, 4.2, WHITE);
                p.dot(side * 9.0, -17.0, 1.8, INK);
                p.c(side * 24.0, -4.0, 8.0, (232, 70, 60));
                p.flat(polygon(&[(side * 24.0, -4.0), (side * 30.0, -14.0), (side * 19.0, -12.0)]), bg, 1.0);
            }
            p.e(0.0, 8.0, 21.0, 13.0, (232, 70, 60));
            p.q((-7.0, 12.0), (0.0, 17.0), (7.0, 12.0), 2.0, (130, 30, 30));
        }
        4 => {
            p.at(0.0, 0.0, -18.0, |p| {
                p.poly(&[(18.0, 2.0), (31.0, -10.0), (30.0, 12.0)], (96, 144, 200));
                p.poly(&[(-4.0, -10.0), (6.0, -22.0), (10.0, -9.0)], (96, 144, 200));
                p.e(0.0, 0.0, 24.0, 12.0, (112, 164, 216));
                p.e(-22.0, 3.0, 9.0, 4.0, (112, 164, 216));
                p.flat(shape::ellipse_at(-1.0, 6.0, 18.0, 5.0), (226, 238, 250), 1.0);
                p.dot(-14.0, -3.0, 2.2, INK);
            });
            p.drop(-26.0, -18.0, 2.6, 6.0, (170, 218, 250));
        }
        5 => {
            for (i, x) in [-14.0f32, -5.0, 5.0, 14.0].into_iter().enumerate() {
                let sway = if i % 2 == 0 { 4.0 } else { -4.0 };
                let mut pb = PathBuilder::new();
                pb.move_to(x, 4.0);
                pb.cubic_to(x + sway, 12.0, x - sway, 20.0, x + sway * 0.5, 30.0);
                p.line_path(pb.finish(), (190, 150, 230), 3.0);
            }
            p.shape(dome(0.0, 6.0, 24.0, 28.0), (214, 176, 244));
            p.face(0.0, -6.0, 8.0);
            p.dot(-14.0, -14.0, 1.6, WHITE);
            p.dot(13.0, -12.0, 1.6, WHITE);
        }
        6 => {
            p.ln(&[(0.0, -30.0), (0.0, 16.0)], 2.4, (110, 76, 50));
            p.poly(&[(2.0, -28.0), (24.0, 10.0), (2.0, 10.0)], WHITE);
            p.poly(&[(-2.0, -20.0), (-20.0, 10.0), (-2.0, 10.0)], (240, 100, 100));
            p.poly(&[(-24.0, 14.0), (24.0, 14.0), (16.0, 26.0), (-16.0, 26.0)], (170, 108, 64));
            p.flat(polygon(&[(0.0, -30.0), (9.0, -27.0), (0.0, -24.0)]), RED, 1.0);
            p.q((-30.0, 28.0), (-15.0, 22.0), (0.0, 28.0), 2.2, BLUE);
            p.q((0.0, 28.0), (15.0, 34.0), (30.0, 28.0), 2.2, BLUE);
        }
        _ => {
            let coral = (240, 100, 120);
            for (w, col) in [(10.0f32, (140, 40, 60)), (6.5, coral)] {
                p.ln(&[(0.0, 30.0), (0.0, 4.0), (-14.0, -14.0)], w, col);
                p.ln(&[(0.0, 4.0), (14.0, -10.0)], w, col);
                p.ln(&[(-8.0, 30.0), (-20.0, 14.0), (-26.0, 4.0)], w, col);
                p.ln(&[(9.0, 30.0), (20.0, 18.0), (26.0, 8.0)], w, col);
            }
            p.dot(-14.0, -14.0, 3.0, (255, 170, 180));
            p.dot(14.0, -10.0, 3.0, (255, 170, 180));
        }
    }
}

fn home(p: &mut Pen<'_, '_>, slot: usize) {
    match slot {
        0 => {
            p.r(10.0, -22.0, 18.0, -6.0, 1.0, (170, 90, 70));
            p.r(-20.0, -4.0, 20.0, 27.0, 2.0, (255, 230, 190));
            p.poly(&[(-27.0, -3.0), (0.0, -27.0), (27.0, -3.0)], (206, 94, 72));
            p.r(-6.0, 9.0, 6.0, 27.0, 2.0, BROWN);
            p.r(8.0, 3.0, 16.0, 12.0, 1.0, (170, 218, 250));
            p.r(-17.0, 3.0, -9.0, 12.0, 1.0, (170, 218, 250));
            p.dot(3.0, 19.0, 1.2, YELLOW);
        }
        1 => {
            p.r(-14.0, -27.0, 14.0, -2.0, 3.0, (196, 136, 84));
            for x in [-7.0f32, 0.0, 7.0] {
                p.ln(&[(x, -23.0), (x, -6.0)], 2.2, (150, 98, 58));
            }
            p.r(-17.0, -2.0, 17.0, 7.0, 3.0, (214, 156, 100));
            for x in [-15.0f32, 11.0] {
                p.r(x, 7.0, x + 4.0, 29.0, 1.5, (170, 112, 68));
            }
        }
        2 => {
            p.flat(shape::ellipse_at(0.0, -14.0, 31.0, 24.0), (255, 240, 170), 0.35);
            p.r(-2.5, -2.0, 2.5, 22.0, 1.0, (120, 100, 90));
            p.e(0.0, 25.0, 12.0, 4.5, (150, 120, 100));
            p.poly(&[(-13.0, -24.0), (13.0, -24.0), (21.0, -2.0), (-21.0, -2.0)], (255, 220, 120));
            p.flat(polygon(&[(-9.0, -22.0), (-5.0, -22.0), (-9.0, -5.0), (-14.0, -5.0)]), WHITE, 0.5);
        }
        3 => {
            p.at(0.0, 0.0, -8.0, |p| {
                p.r(-25.0, -15.0, 25.0, 15.0, 9.0, (255, 196, 214));
                p.ln(&[(-16.0, -10.0), (-16.0, 10.0)], 1.4, (230, 140, 170));
                p.ln(&[(16.0, -10.0), (16.0, 10.0)], 1.4, (230, 140, 170));
                p.heart(0.0, 0.0, 7.0, (255, 100, 140));
                for x in [-27.0f32, 27.0] {
                    p.dot(x, -17.0, 2.0, (230, 140, 170));
                    p.dot(x, 17.0, 2.0, (230, 140, 170));
                }
            });
        }
        4 => {
            p.q((-6.0, -18.0), (-12.0, -26.0), (-6.0, -32.0), 2.0, (170, 170, 190));
            p.q((6.0, -18.0), (0.0, -26.0), (6.0, -32.0), 2.0, (170, 170, 190));
            p.arc((19.0, 6.0), 9.0, (-PI * 0.5, PI * 0.5), 3.8, (96, 176, 156));
            p.blob(vec![shape::ellipse_at(-2.0, 7.0, 20.0, 17.0), polygon(&[(-18.0, 4.0), (-30.0, -8.0), (-26.0, -11.0), (-12.0, 0.0)])], (110, 190, 170));
            p.e(-2.0, -10.0, 9.0, 3.4, (150, 214, 196));
            p.c(-2.0, -14.0, 3.0, (240, 220, 140));
            p.flat(shape::ellipse_at(-10.0, 3.0, 3.0, 8.0), WHITE, 0.45);
        }
        5 => {
            p.at(0.0, 0.0, -6.0, |p| {
                p.r(-17.0, -26.0, 17.0, 26.0, 3.0, (64, 112, 194));
                p.r(13.0, -24.0, 17.0, 24.0, 1.0, (250, 244, 228));
                p.c(-1.0, -6.0, 8.0, (240, 196, 70));
                p.ln(&[(-10.0, 12.0), (6.0, 12.0)], 2.0, (240, 196, 70));
                p.ln(&[(-10.0, 18.0), (2.0, 18.0)], 2.0, (240, 196, 70));
                p.poly(&[(-8.0, 26.0), (-3.0, 26.0), (-3.0, 33.0), (-5.5, 30.0), (-8.0, 33.0)], RED);
            });
        }
        6 => {
            p.at(0.0, 0.0, 35.0, |p| {
                let bg = p.bg;
                p.c(-18.0, 0.0, 11.0, (244, 196, 64));
                p.c(-18.0, 0.0, 5.0, bg);
                p.r(-8.0, -3.4, 26.0, 3.4, 2.0, (244, 196, 64));
                p.r(15.0, 3.0, 20.0, 11.0, 1.5, (244, 196, 64));
                p.r(21.0, 3.0, 26.0, 8.0, 1.5, (244, 196, 64));
            });
        }
        _ => {
            p.r(-9.0, -31.0, 9.0, -24.0, 3.0, (180, 120, 80));
            p.c(0.0, 2.0, 24.0, (226, 188, 130));
            p.c(0.0, 2.0, 19.0, CREAM);
            for i in 0..12 {
                let tick = if i % 3 == 0 { -13.0 } else { -15.0 };
                p.at(0.0, 2.0, 30.0 * i as f32, |p| p.ln(&[(0.0, -17.0), (0.0, tick)], 1.4, INK));
            }
            p.ln(&[(0.0, 2.0), (-7.0, -6.0)], 2.6, INK);
            p.ln(&[(0.0, 2.0), (10.0, -6.0)], 1.8, INK);
            p.dot(0.0, 2.0, 2.0, RED);
        }
    }
}

fn party(p: &mut Pen<'_, '_>, slot: usize) {
    match slot {
        0 => {
            p.q((-9.0, 8.0), (-2.0, 20.0), (0.0, 32.0), 1.4, (110, 90, 100));
            p.q((12.0, 12.0), (4.0, 22.0), (0.0, 32.0), 1.4, (110, 90, 100));
            p.e(-9.0, -8.0, 12.0, 15.0, RED);
            p.e(12.0, -4.0, 11.0, 14.0, (80, 150, 240));
            p.poly(&[(-11.0, 7.0), (-7.0, 7.0), (-9.0, 11.0)], (170, 40, 50));
            p.poly(&[(10.0, 10.0), (14.0, 10.0), (12.0, 14.0)], (40, 100, 190));
            p.glint(-13.0, -14.0, 2.4, 5.0);
            p.glint(8.0, -9.0, 2.2, 4.5);
        }
        1 => {
            p.r(-23.0, 6.0, 23.0, 27.0, 4.0, (255, 190, 210));
            p.r(-16.0, -8.0, 16.0, 7.0, 4.0, (255, 236, 210));
            for x in [-18.0f32, -6.0, 6.0, 18.0] {
                p.dot(x, 7.0, 4.2, (255, 190, 210));
            }
            for (x, col) in [(-8.0f32, YELLOW), (0.0, RED), (8.0, (90, 190, 240))] {
                p.r(x - 1.7, -20.0, x + 1.7, -8.0, 0.8, col);
                p.drop(x, -24.0, 2.2, 6.0, ORANGE);
            }
            p.c(0.0, 17.0, 3.0, RED);
        }
        2 => {
            for (x, y, col) in [(10.0, -24.0, RED), (22.0, -8.0, (80, 150, 240)), (-2.0, -20.0, YELLOW), (24.0, -22.0, (110, 200, 120)), (14.0, -14.0, PINK)] {
                p.at(x, y, x * 4.0, |p| p.flat(rounded_rect(&RectF::new(-2.6, -1.4, 2.6, 1.4), 0.6), col, 1.0));
            }
            p.q((6.0, 0.0), (22.0, -6.0), (28.0, 6.0), 1.8, (120, 200, 240));
            p.poly(&[(-22.0, 27.0), (-6.0, -4.0), (10.0, 12.0)], (255, 196, 70));
            p.ln(&[(-16.0, 16.0), (0.0, 16.0)], 2.2, RED);
            p.ln(&[(-10.0, 5.0), (3.0, 12.0)], 2.2, RED);
        }
        3 => {
            p.r(-20.0, -4.0, 20.0, 28.0, 3.0, (150, 110, 220));
            p.r(-4.0, -4.0, 4.0, 28.0, 0.5, (255, 214, 80));
            p.r(-23.0, -14.0, 23.0, -3.0, 3.0, (170, 130, 236));
            p.r(-4.0, -14.0, 4.0, -3.0, 0.5, (255, 214, 80));
            p.at(-1.0, -14.0, -30.0, |p| p.e(-6.0, -4.0, 8.0, 5.0, (255, 214, 80)));
            p.at(1.0, -14.0, 30.0, |p| p.e(6.0, -4.0, 8.0, 5.0, (255, 214, 80)));
            p.c(0.0, -14.0, 3.2, (240, 180, 40));
        }
        4 => {
            p.poly(&[(-19.0, 25.0), (19.0, 25.0), (0.0, -22.0)], (255, 120, 170));
            p.ln(&[(-12.0, 12.0), (12.0, 12.0)], 3.0, YELLOW);
            p.ln(&[(-6.0, -2.0), (6.0, -2.0)], 3.0, YELLOW);
            for (x, y) in [(-7.0, 20.0), (6.0, 19.0), (0.0, 7.0), (-2.0, 21.0)] {
                p.dot(x, y, 1.8, (90, 190, 240));
            }
            p.e(0.0, 26.0, 21.0, 4.0, (255, 150, 190));
            for i in 0..6 {
                p.at(0.0, -26.0, 60.0 * i as f32, |p| p.ln(&[(0.0, -3.0), (0.0, -6.0)], 1.6, YELLOW));
            }
            p.c(0.0, -26.0, 4.4, YELLOW);
        }
        5 => {
            p.ln(&[(0.0, -32.0), (0.0, -20.0)], 1.8, (120, 120, 140));
            p.c(0.0, 2.0, 22.0, (196, 204, 224));
            let tiles = [RED, YELLOW, (90, 190, 240), (130, 210, 120), PINK];
            for gy in -3i32..=3 {
                for gx in -3i32..=3 {
                    let (x, y) = (gx as f32 * 6.0, gy as f32 * 6.0);
                    if x * x + y * y < 17.0 * 17.0 {
                        let col = tiles[((gx + gy * 2 + 9) % 5) as usize];
                        p.flat(rounded_rect(&RectF::new(x - 2.4, 2.0 + y - 2.4, x + 2.4, 2.0 + y + 2.4), 0.8), col, 1.0);
                    }
                }
            }
            p.flat(shape::sparkle(14.0, -12.0, 5.0), WHITE, 1.0);
        }
        6 => {
            p.arc((8.0, 2.0), 15.0, (PI * 0.2, PI * 1.9), 7.0, (200, 60, 110));
            p.arc((8.0, 2.0), 15.0, (PI * 0.2, PI * 1.9), 4.4, (255, 110, 160));
            p.r(-30.0, 10.0, -12.0, 17.0, 3.0, (240, 200, 70));
            p.ln(&[(-14.0, 14.0), (-4.0, 12.0)], 3.0, (255, 110, 160));
            for (x, y, col) in [(-22.0, -14.0, YELLOW), (-10.0, -24.0, (90, 190, 240)), (6.0, -28.0, RED), (-26.0, 0.0, (130, 210, 120))] {
                p.dot(x, y, 2.2, col);
            }
        }
        _ => {
            let cols = [YELLOW, RED, (90, 190, 240), (130, 210, 120), PINK, ORANGE, WHITE, YELLOW];
            for (i, col) in cols.into_iter().enumerate() {
                p.at(0.0, -2.0, 45.0 * i as f32, |p| {
                    p.ln(&[(0.0, -7.0), (0.0, -22.0)], 3.0, col);
                    p.dot(0.0, -27.0, 2.6, col);
                });
            }
            p.dot(0.0, -2.0, 3.2, YELLOW);
            p.flat(shape::sparkle(-24.0, 22.0, 5.0), YELLOW, 1.0);
            p.flat(shape::sparkle(25.0, 24.0, 3.5), PINK, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::STICKER_COUNT;
    use tiny_skia::Pixmap;

    fn render(id: u8, owned: bool, t: f32) -> Pixmap {
        let mut pm = Pixmap::new(128, 128).unwrap();
        draw_sticker(&mut pm.as_mut(), StickerId(id), RectF::new(16.0, 16.0, 112.0, 112.0), owned, t);
        pm
    }

    fn lit(pm: &Pixmap) -> usize {
        pm.data().chunks_exact(4).filter(|px| px[3] > 0).count()
    }

    #[test]
    fn every_sticker_draws_inside_its_rect_and_differs() {
        let owned: Vec<Pixmap> = (0..STICKER_COUNT as u8).map(|id| render(id, true, 0.0)).collect();
        for (id, pm) in owned.iter().enumerate() {
            assert!(lit(pm) > 3000, "sticker {id} drew {} pixels", lit(pm));
            for (i, px) in pm.data().chunks_exact(4).enumerate() {
                let (x, y) = ((i % 128) as i32, (i / 128) as i32);
                assert!(px[3] == 0 || ((15..=113).contains(&x) && (15..=113).contains(&y)), "sticker {id} paints outside its rect at ({x}, {y})");
            }
        }
        for i in 0..owned.len() {
            for j in i + 1..owned.len() {
                assert_ne!(owned[i].data(), owned[j].data(), "stickers {i} and {j} look the same");
            }
        }
    }

    #[test]
    fn a_missing_sticker_is_a_grey_silhouette() {
        for id in [0u8, 17, 40, 79] {
            let (own, missing) = (render(id, true, 0.0), render(id, false, 0.0));
            assert_ne!(own.data(), missing.data());
            assert!(lit(&missing) > 3000);
            let colorful = missing.data().chunks_exact(4).filter(|px| px[3] == 255 && i32::from(px[2]) - i32::from(px[0]) > 40).count();
            assert_eq!(colorful, 0, "silhouette {id} has colored pixels");
        }
    }

    #[test]
    fn degenerate_rects_draw_nothing() {
        let mut pm = Pixmap::new(32, 32).unwrap();
        for rect in [RectF::new(0.0, 0.0, 1.0, 1.0), RectF::new(f32::NAN, 0.0, 20.0, 20.0)] {
            draw_sticker(&mut pm.as_mut(), StickerId(3), rect, true, 0.0);
        }
        draw_sticker(&mut pm.as_mut(), StickerId(200), RectF::new(0.0, 0.0, 30.0, 30.0), true, 0.0);
        assert!(pm.data().iter().all(|b| *b == 0));
    }

    #[test]
    #[ignore]
    fn sticker_sheet() {
        let cell = 96u32;
        let mut sheet = Pixmap::new(cell * 8, cell * 20).unwrap();
        sheet.fill(Color::from_rgba8(250, 246, 238, 255));
        for id in 0..STICKER_COUNT as u8 {
            let (row, col) = (u32::from(id) / 8, u32::from(id) % 8);
            for (half, owned) in [(0, true), (10, false)] {
                let r = RectF::from_xywh((col * cell) as f32 + 4.0, ((row + half) * cell) as f32 + 4.0, cell as f32 - 8.0, cell as f32 - 8.0);
                draw_sticker(&mut sheet.as_mut(), StickerId(id), r, owned, 0.4);
            }
        }
        let _ = crate::render::save_png_sheet(&sheet, "stickers").unwrap();
    }
}
