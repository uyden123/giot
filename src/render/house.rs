//! House art (docs/arch/architecture.md § House): the little house, its window and the 50+ decorations, all code-drawn.
//! The house stands on the work-area edge beside the pot; `bounds` is its layer rect source like `render::garden::bounds`.
//! Every piece is a function of `t` (seconds since the house appeared) and a per-house seed that picks its color variant; none keeps state.

use crate::geom::{PointF, RectF};
use crate::house::{slot_pos, DecorId, HouseView, Occupant, Placement, Spot};
use crate::render::{circle, ellipse, fill, rgba, rounded_rect, stroke};
use std::f32::consts::{PI, TAU};
use tiny_skia::{PathBuilder, PixmapMut, Transform};

/// The house body is this wide each side of its center; the yard extends past it.
const REACH_X: f32 = 170.0;
const REACH_UP: f32 = 190.0;
const REACH_DOWN: f32 = 18.0;
/// Half the garden pot's box, so the house stands clear of the pot.
const POT_HALF_W: f32 = 60.0;
const POT_GAP: f32 = 8.0;
const YARD_NEAR_POT: f32 = 128.0;

/// Layer bounds of the house with its yard and roof decorations, `base` = the house's feet point.
pub fn bounds(base: PointF, scale: f32) -> RectF {
    RectF::new(base.x - REACH_X * scale, base.y - REACH_UP * scale, base.x + REACH_X * scale, base.y + REACH_DOWN * scale)
}

/// Where the house stands beside the pot: on the side of the pot away from Giọt's watering spot.
pub fn base_beside_pot(pot_base: PointF, pot_scale: f32, scale: f32, left_of_pot: bool) -> PointF {
    let dx = POT_HALF_W * pot_scale + POT_GAP + YARD_NEAR_POT * scale;
    PointF::new(pot_base.x + if left_of_pot { -dx } else { dx }, pot_base.y)
}

pub fn draw(pm: &mut PixmapMut<'_>, base: PointF, scale: f32, view: &HouseView, t: f32) {
    let Some(ts) = local(base, scale) else { return };
    let t = if t.is_finite() { t.max(0.0) } else { 0.0 };
    let mut pen = Pen { pm, ts };
    draw_house(&mut pen, view, t);
    for spot in [Spot::Wall, Spot::Shelf, Spot::Floor, Spot::Yard] {
        for at in view.layout.iter().filter(|p| ART.get(usize::from(p.decor.0)).is_some_and(|a| a.spot == spot)) {
            pen.piece(at, view.seed, t);
        }
    }
    if let Some(at) = view.newest.and_then(|id| view.layout.iter().find(|p| p.decor == id)) {
        let Some(art) = ART.get(usize::from(at.decor.0)) else { return };
        let (x, y) = slot_pos(art.spot, at.slot);
        let lift = if art.spot == Spot::Wall { 0.0 } else { -14.0 };
        for k in 0..3 {
            let ph = (t * 0.8 + k as f32 / 3.0).fract();
            let (a, r) = (k as f32 * TAU / 3.0 + t * 0.6, 12.0 + 4.0 * ph);
            pen.star(x + a.cos() * r, y + lift + a.sin() * r * 0.8, 2.5 + 2.5 * (ph * PI).sin(), al(SPARK, (255.0 * (ph * PI).sin()) as u8));
        }
    }
}

/// One decoration at `slot` of its spot (house-local px, `house::Spot` / `SPOT_SLOTS`).
pub fn draw_decor(pm: &mut PixmapMut<'_>, key: &str, at: &Placement, base: PointF, scale: f32, seed: u32, t: f32) {
    let (Some(ts), Some(index)) = (local(base, scale), ART.iter().position(|a| a.key == key)) else { return };
    let mut pen = Pen { pm, ts };
    pen.piece(&Placement { decor: DecorId(index as u8), slot: at.slot }, seed, if t.is_finite() { t.max(0.0) } else { 0.0 });
}

/// One decoration by itself standing on `feet` (a notebook picture): shelf pieces on their little board, wall pieces lifted to stand
/// on the same line as floor pieces.
pub fn draw_decor_alone(pm: &mut PixmapMut<'_>, id: DecorId, feet: PointF, scale: f32) {
    let (Some(ts), Some(art)) = (local(feet, scale), ART.get(usize::from(id.0))) else { return };
    let lift = if art.spot == Spot::Wall { -DECOR_ART_H * 0.5 } else { 0.0 };
    let mut pen = Pen { pm, ts: ts.pre_translate(0.0, lift) };
    if art.spot == Spot::Shelf {
        pen.rect(-11.0, 0.0, 22.0, 3.0, 1.2, WOOD_L);
    }
    (art.draw)(&mut pen, &Look { t: 1.3, v: 0 });
}

/// Height of a typical decoration piece, logical px.
pub const DECOR_ART_H: f32 = 30.0;

/// The art key of the decoration with this id (the table order is `assets/house.toml`'s); empty for an id past the table.
pub fn key_of(id: DecorId) -> &'static str {
    ART.get(usize::from(id.0)).map_or("", |a| a.key)
}

fn local(base: PointF, scale: f32) -> Option<Transform> {
    (base.x.is_finite() && base.y.is_finite() && scale.is_finite() && scale > 0.0).then(|| Transform::from_translate(base.x, base.y).pre_scale(scale, scale))
}

type Col = [u8; 4];

const fn c3(r: u8, g: u8, b: u8) -> Col {
    [r, g, b, 255]
}

fn al(c: Col, a: u8) -> Col {
    [c[0], c[1], c[2], a]
}

fn mix(a: Col, b: Col, k: f32) -> Col {
    let m = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * k.clamp(0.0, 1.0)) as u8;
    [m(0), m(1), m(2), a[3]]
}

const WOOD: Col = c3(176, 124, 78);
const WOOD_D: Col = c3(128, 86, 54);
const WOOD_L: Col = c3(216, 166, 114);
const CREAM: Col = c3(252, 242, 220);
const WHITE: Col = c3(255, 255, 255);
const RED: Col = c3(224, 88, 80);
const PINK: Col = c3(244, 160, 182);
const BLUE: Col = c3(96, 168, 224);
const YELLOW: Col = c3(252, 208, 74);
const GREEN: Col = c3(112, 188, 92);
const GREEN_D: Col = c3(70, 140, 72);
const GRAY: Col = c3(176, 182, 192);
const GRAY_D: Col = c3(108, 114, 128);
const INK: Col = c3(66, 54, 58);
const ORANGE: Col = c3(240, 148, 62);
const PURPLE: Col = c3(160, 122, 204);
const TERRACOTTA: Col = c3(212, 120, 80);
const GLOW: Col = c3(255, 214, 120);
const SPARK: Col = c3(255, 236, 150);
const DROP: Col = c3(116, 196, 244);

struct Pen<'a, 'b> {
    pm: &'a mut PixmapMut<'b>,
    ts: Transform,
}

/// What a piece's drawing reads: time, and a color variant `0..3` that stays the same for one house.
struct Look {
    t: f32,
    v: usize,
}

impl Look {
    fn pick(&self, set: [Col; 3]) -> Col {
        set[self.v % 3]
    }
}

impl Pen<'_, '_> {
    fn paint(&mut self, path: Option<tiny_skia::Path>, c: Col) {
        if let Some(p) = path {
            fill(self.pm, &p, rgba(c[0], c[1], c[2], c[3]), self.ts);
        }
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Col) {
        self.paint(rounded_rect(&RectF::from_xywh(x, y, w, h), r), c);
    }

    fn ell(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Col) {
        self.paint(ellipse(cx, cy, rx, ry), c);
    }

    fn circ(&mut self, cx: f32, cy: f32, r: f32, c: Col) {
        self.paint(circle(cx, cy, r), c);
    }

    fn poly(&mut self, pts: &[(f32, f32)], c: Col) {
        let mut pb = PathBuilder::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            if i == 0 {
                pb.move_to(*x, *y);
            } else {
                pb.line_to(*x, *y);
            }
        }
        pb.close();
        self.paint(pb.finish(), c);
    }

    fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, w: f32, c: Col) {
        let mut pb = PathBuilder::new();
        pb.move_to(x1, y1);
        pb.line_to(x2, y2);
        self.edge(pb.finish(), w, c);
    }

    fn curve(&mut self, from: (f32, f32), via: (f32, f32), to: (f32, f32), w: f32, c: Col) {
        let mut pb = PathBuilder::new();
        pb.move_to(from.0, from.1);
        pb.quad_to(via.0, via.1, to.0, to.1);
        self.edge(pb.finish(), w, c);
    }

    fn ring(&mut self, cx: f32, cy: f32, r: f32, w: f32, c: Col) {
        self.edge(circle(cx, cy, r), w, c);
    }

    fn edge(&mut self, path: Option<tiny_skia::Path>, w: f32, c: Col) {
        if let Some(p) = path {
            stroke(self.pm, &p, rgba(c[0], c[1], c[2], c[3]), w, self.ts);
        }
    }

    fn pie(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, c: Col) {
        let mut pts = vec![(cx, cy)];
        pts.extend((0..=6).map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / 6.0;
            (cx + a.cos() * r, cy + a.sin() * r)
        }));
        self.poly(&pts, c);
    }

    /// Soft light: nested translucent discs, `k` 0..1 is the strength.
    fn glow(&mut self, cx: f32, cy: f32, r: f32, c: Col, k: f32) {
        for i in 0..4 {
            let f = 1.0 - i as f32 * 0.24;
            self.circ(cx, cy, r * f, al(c, (k * 26.0) as u8));
        }
    }

    fn star(&mut self, cx: f32, cy: f32, r: f32, c: Col) {
        let q = r * 0.28;
        self.poly(&[(cx, cy - r), (cx + q, cy - q), (cx + r, cy), (cx + q, cy + q), (cx, cy + r), (cx - q, cy + q), (cx - r, cy), (cx - q, cy - q)], c);
    }

    fn turned(&mut self, deg: f32, ox: f32, oy: f32, f: impl FnOnce(&mut Self)) {
        let saved = self.ts;
        self.ts = saved.pre_translate(ox, oy).pre_rotate(deg).pre_translate(-ox, -oy);
        f(self);
        self.ts = saved;
    }

    fn pot(&mut self, w: f32, h: f32, c: Col) {
        self.poly(&[(-w / 2.0, -h), (w / 2.0, -h), (w / 2.0 - 1.5, 0.0), (-w / 2.0 + 1.5, 0.0)], c);
        self.rect(-w / 2.0 - 1.0, -h - 1.5, w + 2.0, 3.0, 1.2, mix(c, WHITE, 0.25));
    }

    fn piece(&mut self, at: &Placement, seed: u32, t: f32) {
        let Some(art) = ART.get(usize::from(at.decor.0)) else { return };
        let (x, y) = slot_pos(art.spot, at.slot);
        let saved = self.ts;
        self.ts = saved.pre_translate(x, y);
        if art.spot == Spot::Shelf {
            self.rect(-11.0, 0.0, 22.0, 3.0, 1.2, WOOD_L);
            self.line(-8.0, 3.0, -8.0, 6.0, 1.6, WOOD_D);
            self.line(8.0, 3.0, 8.0, 6.0, 1.6, WOOD_D);
        }
        (art.draw)(self, &Look { t, v: (hash(seed, at.decor.0) % 3) as usize });
        self.ts = saved;
    }
}

fn hash(seed: u32, i: u8) -> u32 {
    let mut h = seed.wrapping_mul(0x85EB_CA6B) ^ u32::from(i).wrapping_mul(0x9E37_79B1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

struct Palette {
    wall: Col,
    roof: Col,
    door: Col,
}

const PALETTES: [Palette; 4] = [
    Palette { wall: c3(252, 238, 210), roof: c3(206, 98, 76), door: c3(96, 150, 200) },
    Palette { wall: c3(214, 238, 222), roof: c3(92, 126, 176), door: c3(232, 128, 108) },
    Palette { wall: c3(255, 240, 184), roof: c3(104, 166, 110), door: c3(176, 92, 84) },
    Palette { wall: c3(252, 222, 226), roof: c3(150, 100, 156), door: c3(84, 176, 170) },
];

const DUSK: Col = c3(40, 48, 96);
const WINDOW_X: f32 = 30.0;
const WINDOW_Y: f32 = -74.0;
const WINDOW_W: f32 = 34.0;
const WINDOW_H: f32 = 34.0;

fn draw_house(p: &mut Pen, view: &HouseView, t: f32) {
    let pal = &PALETTES[(view.seed % 4) as usize];
    // The world's time-of-day grade already darkens the house at night; this only adds the dusk tint, so it stays light.
    let dim = |c: Col| if view.night { mix(c, DUSK, 0.12) } else { c };
    let (wall, roof, door) = (dim(pal.wall), dim(pal.roof), dim(pal.door));
    super::kit::contact_shadow(p.pm, p.ts, 0.0, -1.0, 96.0, 6.0, 0.45);
    draw_chimney(p, t, roof);
    p.poly(&[(-78.0, 0.0), (78.0, 0.0), (78.0, -84.0), (0.0, -130.0), (-78.0, -84.0)], wall);
    for i in 1..6 {
        p.line(-78.0, -(i as f32) * 14.0, 78.0, -(i as f32) * 14.0, 0.8, al(INK, 22));
    }
    p.rect(-80.0, -9.0, 160.0, 9.0, 2.0, dim(c3(150, 150, 158)));
    for i in 0..9 {
        p.line(-72.0 + i as f32 * 18.0, -9.0, -72.0 + i as f32 * 18.0, 0.0, 0.8, al(INK, 40));
    }
    p.line(-90.0, -80.0, 0.0, -134.0, 9.0, roof);
    p.line(90.0, -80.0, 0.0, -134.0, 9.0, roof);
    p.line(-88.0, -76.0, 0.0, -129.0, 2.0, al(INK, 60));
    p.line(88.0, -76.0, 0.0, -129.0, 2.0, al(INK, 60));
    p.circ(0.0, -134.0, 4.0, mix(roof, WHITE, 0.3));
    p.rect(-70.0, -50.0, 24.0, 50.0, 5.0, door);
    p.rect(-66.0, -44.0, 16.0, 18.0, 3.0, al(WHITE, 60));
    p.circ(-50.0, -22.0, 2.2, c3(240, 196, 80));
    draw_window(p, view, t);
}

fn draw_chimney(p: &mut Pen, t: f32, roof: Col) {
    p.rect(32.0, -146.0, 14.0, 44.0, 1.5, mix(roof, INK, 0.25));
    p.rect(30.0, -150.0, 18.0, 5.0, 1.5, mix(roof, WHITE, 0.2));
    for k in 0..3 {
        let ph = (t * 0.3 + k as f32 / 3.0).fract();
        p.circ(39.0 + (ph * TAU).sin() * 4.0 + ph * 12.0, -156.0 - ph * 36.0, 3.0 + ph * 6.0, al(c3(246, 246, 250), ((1.0 - ph) * 150.0) as u8));
    }
}

fn draw_window(p: &mut Pen, view: &HouseView, t: f32) {
    let (x, y, w, h) = (WINDOW_X, WINDOW_Y, WINDOW_W, WINDOW_H);
    if view.night {
        p.glow(x + w / 2.0, y + h / 2.0, 46.0, GLOW, 1.0);
    }
    p.rect(x - 3.0, y - 3.0, w + 6.0, h + 6.0, 4.0, WHITE);
    p.rect(x, y, w, h, 2.5, if view.night { c3(255, 222, 140) } else { c3(176, 218, 242) });
    if !view.night {
        p.line(x + 5.0, y + 12.0, x + 14.0, y + 3.0, 2.0, al(WHITE, 130));
        p.line(x + 10.0, y + 18.0, x + 22.0, y + 6.0, 2.0, al(WHITE, 90));
    }
    let (cx, cy) = (x + w / 2.0, y + h / 2.0 + 4.0);
    match view.occupant {
        Occupant::Empty => {}
        Occupant::Waving => {
            let wave = (t * 7.0).sin();
            p.poly(&[(cx, cy - 18.0), (cx - 9.0, cy - 4.0), (cx + 9.0, cy - 4.0)], DROP);
            p.circ(cx, cy, 11.0, DROP);
            p.circ(cx - 4.0, cy - 1.0, 1.6, INK);
            p.circ(cx + 4.0, cy - 1.0, 1.6, INK);
            p.curve((cx - 3.0, cy + 3.0), (cx, cy + 6.0), (cx + 3.0, cy + 3.0), 1.2, INK);
            p.circ(cx - 7.0, cy + 2.5, 2.0, al(PINK, 160));
            p.circ(cx + 7.0, cy + 2.5, 2.0, al(PINK, 160));
            p.line(cx + 9.0, cy + 2.0, cx + 14.0 + wave * 2.0, cy - 8.0, 3.0, DROP);
            p.circ(cx + 14.0 + wave * 3.0, cy - 9.0, 2.6, DROP);
        }
        Occupant::Sleeping => {
            p.ell(cx, cy + 6.0, 12.0, 8.0, DROP);
            p.circ(cx - 5.0, cy + 6.0, 6.0, DROP);
            p.line(cx - 8.0, cy + 5.0, cx - 4.0, cy + 5.0, 1.2, INK);
            p.line(cx - 3.0, cy + 5.0, cx + 1.0, cy + 5.0, 1.2, INK);
            for k in 0..2 {
                let ph = (t * 0.5 + k as f32 * 0.5).fract();
                let (zx, zy, s) = (cx + 8.0 + ph * 10.0, y - 4.0 - ph * 12.0, 2.5 + ph * 2.5);
                let c = al(WHITE, ((1.0 - ph) * 230.0) as u8);
                p.line(zx - s, zy - s, zx + s, zy - s, 1.3, c);
                p.line(zx + s, zy - s, zx - s, zy + s, 1.3, c);
                p.line(zx - s, zy + s, zx + s, zy + s, 1.3, c);
            }
        }
    }
    p.rect(x - 5.0, y + h - 1.0, w + 10.0, 4.0, 1.5, WOOD_L);
    p.poly(&[(x, y), (x + 8.0, y), (x, y + 24.0)], al(PINK, 220));
    p.poly(&[(x + w, y), (x + w - 8.0, y), (x + w, y + 24.0)], al(PINK, 220));
}

struct Art {
    key: &'static str,
    spot: Spot,
    draw: fn(&mut Pen, &Look),
}

const fn art(key: &'static str, spot: Spot, draw: fn(&mut Pen, &Look)) -> Art {
    Art { key, spot, draw }
}

/// Same order as `assets/house.toml`; a test keeps the two in step.
const ART: [Art; 54] = [
    art("armchair", Spot::Floor, armchair),
    art("mini_bed", Spot::Floor, mini_bed),
    art("bookcase", Spot::Floor, bookcase),
    art("tea_table", Spot::Floor, tea_table),
    art("rocking_chair", Spot::Floor, rocking_chair),
    art("rug_round", Spot::Floor, rug_round),
    art("wardrobe", Spot::Floor, wardrobe),
    art("fireplace", Spot::Floor, fireplace),
    art("bean_bag", Spot::Floor, bean_bag),
    art("cup_stand", Spot::Floor, cup_stand),
    art("teddy", Spot::Floor, teddy),
    art("building_blocks", Spot::Floor, building_blocks),
    art("toy_train", Spot::Floor, toy_train),
    art("rubber_duck", Spot::Floor, rubber_duck),
    art("beach_ball", Spot::Floor, beach_ball),
    art("rocking_horse", Spot::Floor, rocking_horse),
    art("spinning_top", Spot::Floor, spinning_top),
    art("toy_robot", Spot::Floor, toy_robot),
    art("paper_boat", Spot::Floor, paper_boat),
    art("cactus_pot", Spot::Shelf, cactus_pot),
    art("fern_pot", Spot::Shelf, fern_pot),
    art("bonsai_mini", Spot::Shelf, bonsai_mini),
    art("rose_pot", Spot::Shelf, rose_pot),
    art("daisy_jar", Spot::Shelf, daisy_jar),
    art("succulent", Spot::Shelf, succulent),
    art("bamboo_stalk", Spot::Shelf, bamboo_stalk),
    art("mushroom_pot", Spot::Shelf, mushroom_pot),
    art("clover_pot", Spot::Shelf, clover_pot),
    art("table_lamp", Spot::Shelf, table_lamp),
    art("candle", Spot::Shelf, candle),
    art("paper_lantern", Spot::Shelf, paper_lantern),
    art("star_lamp", Spot::Shelf, star_lamp),
    art("fairy_jar", Spot::Shelf, fairy_jar),
    art("lava_lamp", Spot::Shelf, lava_lamp),
    art("moon_lamp", Spot::Shelf, moon_lamp),
    art("oil_lamp", Spot::Shelf, oil_lamp),
    art("wall_clock", Spot::Wall, wall_clock),
    art("wreath", Spot::Wall, wreath),
    art("painting_hills", Spot::Wall, painting_hills),
    art("bunting", Spot::Wall, bunting),
    art("heart_sign", Spot::Wall, heart_sign),
    art("round_mirror", Spot::Wall, round_mirror),
    art("calendar", Spot::Wall, calendar),
    art("carp_banner", Spot::Wall, carp_banner),
    art("wind_chime", Spot::Wall, wind_chime),
    art("mailbox", Spot::Yard, mailbox),
    art("garden_bench", Spot::Yard, garden_bench),
    art("bird_bath", Spot::Yard, bird_bath),
    art("gnome", Spot::Yard, gnome),
    art("windmill", Spot::Yard, windmill),
    art("lamp_post", Spot::Yard, lamp_post),
    art("flower_bed", Spot::Yard, flower_bed),
    art("fish_pond", Spot::Yard, fish_pond),
    art("wishing_well", Spot::Yard, wishing_well),
];

const SEATS: [Col; 3] = [c3(224, 120, 104), c3(104, 176, 200), c3(150, 188, 108)];
const FABRICS: [Col; 3] = [c3(240, 160, 176), c3(246, 200, 96), c3(150, 130, 210)];

fn armchair(p: &mut Pen, l: &Look) {
    let c = l.pick(SEATS);
    p.rect(-11.0, -26.0, 22.0, 20.0, 6.0, mix(c, INK, 0.12));
    p.rect(-14.0, -17.0, 5.0, 15.0, 2.5, mix(c, INK, 0.22));
    p.rect(9.0, -17.0, 5.0, 15.0, 2.5, mix(c, INK, 0.22));
    p.rect(-10.0, -13.0, 20.0, 9.0, 3.5, c);
    p.line(-6.0, -22.0, 6.0, -22.0, 1.0, al(WHITE, 90));
    p.rect(-11.0, -3.0, 3.0, 3.0, 1.0, WOOD_D);
    p.rect(8.0, -3.0, 3.0, 3.0, 1.0, WOOD_D);
}

fn mini_bed(p: &mut Pen, l: &Look) {
    p.rect(-15.0, -24.0, 4.0, 24.0, 1.5, WOOD_D);
    p.rect(11.0, -15.0, 4.0, 15.0, 1.5, WOOD_D);
    p.rect(-13.0, -9.0, 26.0, 7.0, 1.5, WOOD);
    p.rect(-12.0, -15.0, 24.0, 8.0, 3.0, CREAM);
    p.ell(-6.0, -16.0, 6.0, 3.0, WHITE);
    p.rect(-1.0, -17.0, 13.0, 9.0, 3.0, l.pick(FABRICS));
    p.line(2.0, -16.0, 2.0, -9.0, 0.9, al(WHITE, 110));
    p.line(6.0, -16.0, 6.0, -9.0, 0.9, al(WHITE, 110));
}

fn bookcase(p: &mut Pen, l: &Look) {
    p.rect(-12.0, -32.0, 24.0, 32.0, 2.0, WOOD_D);
    let shades = [RED, BLUE, YELLOW, GREEN, PURPLE, ORANGE];
    for row in 0..3 {
        let top = -29.0 + row as f32 * 10.0;
        p.rect(-10.0, top, 20.0, 8.0, 1.0, mix(WOOD_D, INK, 0.3));
        let mut x = -9.0;
        for i in 0..6 {
            let w = 2.2 + ((i + row + l.v) % 3) as f32 * 0.7;
            let h = 5.5 + ((i * 2 + row) % 3) as f32;
            p.rect(x, top + 8.0 - h, w, h, 0.5, shades[(i + row * 2 + l.v) % 6]);
            x += w + 0.4;
        }
    }
}

fn tea_table(p: &mut Pen, l: &Look) {
    p.line(0.0, -11.0, 0.0, -2.0, 3.0, WOOD);
    p.ell(0.0, -1.5, 7.0, 2.0, WOOD_D);
    p.ell(0.0, -13.0, 13.0, 3.5, WOOD_L);
    p.circ(-4.0, -19.0, 4.2, WHITE);
    p.rect(-6.0, -24.0, 4.0, 2.0, 1.0, WHITE);
    p.line(-8.0, -20.0, -11.0, -22.0, 1.6, WHITE);
    p.rect(4.0, -18.0, 5.0, 5.0, 1.5, l.pick(FABRICS));
    for k in 0..2 {
        let ph = (l.t * 0.4 + k as f32 * 0.5).fract();
        p.circ(6.5 + (ph * TAU * 1.5).sin() * 1.2, -20.0 - ph * 8.0, 1.2 + ph, al(WHITE, ((1.0 - ph) * 150.0) as u8));
    }
}

fn rocking_chair(p: &mut Pen, l: &Look) {
    let tilt = (l.t * 1.4).sin() * 4.0;
    p.turned(tilt, 0.0, 0.0, |p| {
        p.curve((-13.0, -1.5), (0.0, 3.5), (13.0, -1.5), 2.2, WOOD_D);
        p.line(-7.0, -2.0, -9.0, -27.0, 3.0, WOOD);
        p.line(-9.0, -10.0, 9.0, -10.0, 3.6, WOOD_L);
        p.line(8.0, -10.0, 9.0, -2.0, 2.4, WOOD);
        p.line(-7.0, -10.0, -7.0, -2.0, 2.4, WOOD);
        p.line(-9.0, -20.0, 6.0, -17.0, 2.0, WOOD);
        p.line(7.0, -10.0, 9.0, -17.0, 2.0, WOOD);
        p.rect(-9.0, -13.0, 16.0, 3.0, 1.5, RED);
    });
}

fn rug_round(p: &mut Pen, l: &Look) {
    let c = l.pick([c3(232, 140, 150), c3(120, 190, 190), c3(240, 190, 96)]);
    p.ell(0.0, -2.0, 17.0, 4.0, c);
    p.ell(0.0, -2.0, 12.0, 2.8, mix(c, WHITE, 0.45));
    p.ell(0.0, -2.0, 6.5, 1.5, mix(c, INK, 0.15));
    for i in 0..8 {
        let a = i as f32 * TAU / 8.0;
        p.circ(a.cos() * 17.5, -2.0 + a.sin() * 4.2, 0.9, mix(c, WHITE, 0.7));
    }
}

fn wardrobe(p: &mut Pen, l: &Look) {
    let c = l.pick([WOOD, c3(150, 176, 190), c3(196, 150, 160)]);
    p.rect(-12.0, -32.0, 24.0, 31.0, 2.0, c);
    p.rect(-13.0, -34.0, 26.0, 3.5, 1.2, mix(c, INK, 0.25));
    p.rect(-10.0, -28.0, 9.0, 24.0, 1.5, mix(c, WHITE, 0.15));
    p.rect(1.0, -28.0, 9.0, 24.0, 1.5, mix(c, WHITE, 0.15));
    p.circ(-3.0, -16.0, 1.2, YELLOW);
    p.circ(3.0, -16.0, 1.2, YELLOW);
    p.rect(-11.0, -2.0, 3.0, 2.0, 0.8, WOOD_D);
    p.rect(8.0, -2.0, 3.0, 2.0, 0.8, WOOD_D);
}

fn fireplace(p: &mut Pen, l: &Look) {
    let brick = c3(190, 100, 84);
    p.rect(-15.0, -28.0, 30.0, 28.0, 2.0, brick);
    for r in 0..5 {
        p.line(-15.0, -r as f32 * 5.6, 15.0, -r as f32 * 5.6, 0.7, al(WHITE, 60));
    }
    p.rect(-17.0, -31.0, 34.0, 4.0, 1.5, WOOD_L);
    p.rect(-9.0, -18.0, 18.0, 18.0, 6.0, INK);
    p.glow(0.0, -7.0, 14.0, c3(255, 150, 60), 0.9);
    for (i, dx) in [-4.0, 0.0, 4.0].into_iter().enumerate() {
        let h = 8.0 + 3.0 * (l.t * 7.0 + i as f32 * 2.0).sin() + if i == 1 { 3.0 } else { 0.0 };
        p.poly(&[(dx - 3.0, -2.0), (dx + (l.t * 5.0 + i as f32).sin(), -2.0 - h), (dx + 3.0, -2.0)], if i == 1 { YELLOW } else { ORANGE });
    }
    p.line(-7.0, -2.0, 7.0, -1.5, 2.4, WOOD_D);
}

fn bean_bag(p: &mut Pen, l: &Look) {
    let c = l.pick(SEATS);
    p.ell(0.0, -8.0, 14.0, 8.5, c);
    p.ell(0.0, -16.0, 9.0, 6.5, mix(c, WHITE, 0.15));
    p.curve((-6.0, -20.0), (0.0, -14.0), (6.0, -20.0), 1.2, al(INK, 70));
    p.line(-10.0, -8.0, -6.0, -2.0, 0.9, al(WHITE, 90));
}

fn cup_stand(p: &mut Pen, l: &Look) {
    p.ell(0.0, -1.5, 9.0, 2.5, WOOD_D);
    p.line(0.0, -2.0, 0.0, -26.0, 2.6, WOOD);
    p.line(0.0, -20.0, -9.0, -22.0, 1.8, WOOD);
    p.line(0.0, -20.0, 9.0, -22.0, 1.8, WOOD);
    p.line(0.0, -12.0, -8.0, -14.0, 1.8, WOOD);
    p.line(0.0, -12.0, 8.0, -14.0, 1.8, WOOD);
    p.rect(-12.0, -22.0, 6.0, 6.0, 1.5, l.pick(FABRICS));
    p.rect(6.0, -22.0, 6.0, 6.0, 1.5, BLUE);
    p.rect(-11.0, -14.0, 6.0, 6.0, 1.5, YELLOW);
    p.rect(5.0, -14.0, 6.0, 6.0, 1.5, PINK);
    p.rect(-3.0, -32.0, 6.0, 6.0, 1.5, WHITE);
}

fn teddy(p: &mut Pen, l: &Look) {
    let fur = l.pick([c3(190, 136, 88), c3(236, 206, 170), c3(206, 170, 190)]);
    let light = mix(fur, WHITE, 0.4);
    p.ell(0.0, -9.0, 8.5, 9.0, fur);
    p.ell(0.0, -8.0, 4.5, 5.5, light);
    p.ell(-5.0, -2.5, 4.0, 3.0, fur);
    p.ell(5.0, -2.5, 4.0, 3.0, fur);
    p.ell(-9.0, -10.0, 2.8, 4.5, fur);
    p.ell(9.0, -10.0, 2.8, 4.5, fur);
    p.circ(-6.0, -29.0, 3.0, fur);
    p.circ(6.0, -29.0, 3.0, fur);
    p.circ(0.0, -23.0, 7.5, fur);
    p.circ(-6.0, -29.0, 1.5, light);
    p.circ(6.0, -29.0, 1.5, light);
    p.ell(0.0, -21.0, 3.6, 2.8, light);
    p.circ(0.0, -22.0, 1.2, INK);
    let eye = if (l.t * 0.4).fract() < 0.05 { 0.2 } else { 1.2 };
    p.ell(-3.0, -25.0, 0.9, eye, INK);
    p.ell(3.0, -25.0, 0.9, eye, INK);
    p.poly(&[(0.0, -15.0), (-4.5, -17.0), (-4.5, -13.0)], RED);
    p.poly(&[(0.0, -15.0), (4.5, -17.0), (4.5, -13.0)], RED);
}

fn building_blocks(p: &mut Pen, l: &Look) {
    let cs = [RED, BLUE, YELLOW, GREEN, PINK];
    p.rect(-13.0, -10.0, 12.0, 10.0, 1.0, cs[l.v % 5]);
    p.rect(1.0, -10.0, 12.0, 10.0, 1.0, cs[(l.v + 1) % 5]);
    p.rect(-6.0, -20.0, 12.0, 10.0, 1.0, cs[(l.v + 2) % 5]);
    p.poly(&[(-6.0, -20.0), (6.0, -20.0), (0.0, -29.0)], cs[(l.v + 3) % 5]);
    for (x, y) in [(-7.0, -5.0), (7.0, -5.0), (0.0, -15.0)] {
        p.circ(x, y, 2.4, al(WHITE, 140));
    }
}

fn toy_train(p: &mut Pen, l: &Look) {
    let c = l.pick([RED, BLUE, GREEN]);
    p.rect(-14.0, -13.0, 18.0, 9.0, 2.0, c);
    p.rect(2.0, -18.0, 9.0, 14.0, 2.0, mix(c, WHITE, 0.15));
    p.rect(-11.0, -19.0, 5.0, 7.0, 1.0, INK);
    p.rect(13.0, -11.0, 13.0, 7.0, 1.5, YELLOW);
    p.line(11.0, -6.0, 13.0, -6.0, 1.4, GRAY_D);
    for x in [-9.0, -1.0, 6.0, 16.0, 23.0] {
        p.circ(x, -3.5, 3.0, GRAY_D);
        p.circ(x, -3.5, 1.1, GRAY);
    }
    let ph = (l.t * 0.6).fract();
    p.circ(-9.0 + ph * 3.0, -24.0 - ph * 7.0, 2.0 + ph * 3.0, al(WHITE, ((1.0 - ph) * 180.0) as u8));
    p.rect(4.0, -16.0, 5.0, 4.0, 1.0, c3(190, 226, 250));
}

fn rubber_duck(p: &mut Pen, l: &Look) {
    let bob = (l.t * 2.0).sin() * 0.8;
    p.ell(0.0, -2.0, 14.0, 2.4, al(BLUE, 90));
    p.ell(-1.0, -8.0 + bob, 11.0, 7.0, YELLOW);
    p.poly(&[(-10.0, -10.0 + bob), (-15.0, -15.0 + bob), (-8.0, -13.0 + bob)], YELLOW);
    p.circ(7.0, -17.0 + bob, 5.8, YELLOW);
    p.poly(&[(11.0, -17.0 + bob), (17.0, -15.5 + bob), (11.0, -14.0 + bob)], ORANGE);
    p.circ(8.0, -18.5 + bob, 1.0, INK);
    p.curve((-8.0, -9.0 + bob), (-2.0, -4.0 + bob), (5.0, -9.0 + bob), 1.2, al(ORANGE, 160));
}

fn beach_ball(p: &mut Pen, l: &Look) {
    let spin = l.t * 0.5;
    p.circ(0.0, -12.0, 12.0, WHITE);
    for (i, c) in [RED, YELLOW, BLUE].into_iter().enumerate() {
        let a = spin + i as f32 * TAU / 3.0;
        p.pie(0.0, -12.0, 12.0, a, a + PI / 3.0, c);
    }
    p.circ(0.0, -12.0, 2.0, WHITE);
    p.ring(0.0, -12.0, 11.7, 0.8, al(INK, 50));
    p.circ(-4.0, -17.0, 2.4, al(WHITE, 140));
}

fn rocking_horse(p: &mut Pen, l: &Look) {
    let c = l.pick([c3(204, 150, 96), c3(236, 226, 214), c3(150, 120, 90)]);
    p.turned((l.t * 2.0).sin() * 5.0, 0.0, 0.0, |p| {
        p.curve((-14.0, -3.0), (0.0, 4.0), (14.0, -3.0), 2.4, WOOD_D);
        p.line(-8.0, -4.0, -7.0, -11.0, 2.2, c);
        p.line(8.0, -4.0, 7.0, -11.0, 2.2, c);
        p.ell(0.0, -14.0, 11.0, 5.5, c);
        p.poly(&[(6.0, -16.0), (12.0, -26.0), (16.0, -23.0), (11.0, -12.0)], c);
        p.ell(14.0, -24.0, 5.0, 3.6, c);
        p.circ(15.0, -26.0, 0.9, INK);
        p.curve((8.0, -27.0), (5.0, -22.0), (7.0, -16.0), 2.0, RED);
        p.curve((-10.0, -16.0), (-16.0, -14.0), (-14.0, -7.0), 2.2, RED);
        p.rect(-3.0, -21.0, 7.0, 3.0, 1.2, RED);
    });
}

fn spinning_top(p: &mut Pen, l: &Look) {
    let c = l.pick([RED, BLUE, GREEN]);
    p.turned((l.t * 4.0).sin() * 4.0, 0.0, 0.0, |p| {
        p.poly(&[(0.0, -1.0), (-9.0, -16.0), (9.0, -16.0)], c);
        let sh = (l.t * 9.0).cos() * 4.0;
        p.ell(sh, -11.0, 2.0, 3.5, YELLOW);
        p.ell(-sh, -11.0, 2.0, 3.5, WHITE);
        p.ell(0.0, -16.5, 11.0, 3.2, mix(c, WHITE, 0.3));
        p.rect(-1.2, -27.0, 2.4, 10.0, 1.0, WOOD_L);
        p.circ(0.0, -28.0, 2.2, WOOD);
    });
}

fn toy_robot(p: &mut Pen, l: &Look) {
    let blink = (l.t * 1.3).fract() < 0.1;
    p.rect(-7.0, -17.0, 14.0, 12.0, 2.0, GRAY);
    p.rect(-6.0, -28.0, 12.0, 10.0, 2.0, mix(GRAY, WHITE, 0.3));
    p.rect(-4.5, -25.0, 3.0, 3.0, 0.6, if blink { GRAY_D } else { YELLOW });
    p.rect(1.5, -25.0, 3.0, 3.0, 0.6, if blink { GRAY_D } else { YELLOW });
    p.line(-2.0, -20.5, 2.0, -20.5, 1.0, INK);
    p.line(0.0, -28.0, 0.0, -33.0, 1.0, GRAY_D);
    p.circ(0.0, -34.0, 1.8, if (l.t * 2.0).fract() < 0.5 { RED } else { c3(140, 50, 50) });
    p.rect(-11.0, -16.0, 4.0, 9.0, 1.5, GRAY_D);
    p.rect(7.0, -16.0, 4.0, 9.0, 1.5, GRAY_D);
    p.rect(-6.0, -5.0, 5.0, 5.0, 1.0, GRAY_D);
    p.rect(1.0, -5.0, 5.0, 5.0, 1.0, GRAY_D);
    for (i, c) in [RED, GREEN, BLUE].into_iter().enumerate() {
        p.circ(-3.5 + i as f32 * 3.5, -11.5, 1.1, c);
    }
}

fn paper_boat(p: &mut Pen, l: &Look) {
    let bob = (l.t * 1.8).sin() * 1.2;
    p.turned((l.t * 1.8 + 1.0).sin() * 3.0, 0.0, -2.0, |p| {
        p.poly(&[(-13.0, -10.0 + bob), (13.0, -10.0 + bob), (8.0, -3.0 + bob), (-8.0, -3.0 + bob)], WHITE);
        p.poly(&[(-1.0, -11.0 + bob), (-1.0, -27.0 + bob), (10.0, -11.0 + bob)], l.pick([c3(250, 214, 220), c3(214, 232, 250), c3(250, 240, 190)]));
        p.line(-13.0, -10.0 + bob, 13.0, -10.0 + bob, 0.8, al(INK, 50));
    });
    p.ell(0.0, -1.5, 16.0, 2.2, al(BLUE, 110));
    p.curve((-12.0, -2.0), (-8.0, -4.0 + (l.t * 3.0).sin()), (-4.0, -2.0), 0.9, al(WHITE, 160));
}

fn terracotta_pot(p: &mut Pen, l: &Look) {
    p.pot(12.0, 7.0, l.pick([TERRACOTTA, c3(230, 170, 190), c3(150, 190, 214)]));
}

fn cactus_pot(p: &mut Pen, l: &Look) {
    terracotta_pot(p, l);
    p.rect(-3.0, -21.0, 6.0, 15.0, 3.0, GREEN);
    p.line(-3.0, -12.0, -7.5, -12.0, 3.0, GREEN);
    p.line(-7.5, -12.0, -7.5, -17.0, 3.0, GREEN);
    p.line(3.0, -9.0, 7.0, -9.0, 3.0, GREEN);
    p.line(7.0, -9.0, 7.0, -13.0, 3.0, GREEN);
    p.line(0.0, -19.0, 0.0, -8.0, 0.8, GREEN_D);
    p.circ(0.0, -22.0, 2.2, PINK);
    p.circ(0.0, -22.0, 0.8, YELLOW);
}

fn fern_pot(p: &mut Pen, l: &Look) {
    terracotta_pot(p, l);
    for i in 0..7 {
        let a = -1.2 + i as f32 * 0.4;
        let sway = (l.t * 1.2 + i as f32).sin() * 1.2;
        let (x, y) = (a.sin() * 11.0 + sway, -9.0 - a.cos() * 11.0);
        p.curve((0.0, -7.0), (a.sin() * 3.0, -7.0 - a.cos() * 12.0), (x, y), 1.5, if i % 2 == 0 { GREEN } else { GREEN_D });
        p.circ(x, y, 1.5, GREEN);
    }
}

fn bonsai_mini(p: &mut Pen, l: &Look) {
    p.pot(14.0, 4.0, l.pick([c3(110, 150, 200), c3(180, 120, 150), c3(120, 170, 130)]));
    p.curve((0.0, -4.0), (-5.0, -10.0), (1.0, -16.0), 2.4, WOOD_D);
    let sw = (l.t * 1.1).sin() * 0.8;
    p.circ(-5.0 + sw, -15.0, 5.0, GREEN_D);
    p.circ(4.0 + sw, -18.0, 5.5, GREEN);
    p.circ(-1.0 + sw, -22.0, 4.5, c3(138, 204, 104));
}

fn rose_pot(p: &mut Pen, l: &Look) {
    terracotta_pot(p, l);
    let c = l.pick([RED, PINK, c3(250, 250, 232)]);
    for (x, h) in [(-4.0, 17.0), (3.0, 20.0)] {
        let sw = (l.t * 1.3 + x).sin() * 0.8;
        p.curve((x * 0.5, -7.0), (x, -7.0 - h * 0.5), (x + sw, -7.0 - h), 1.2, GREEN_D);
        p.circ(x + sw, -8.0 - h, 3.6, c);
        p.ring(x + sw, -8.0 - h, 1.8, 0.8, mix(c, INK, 0.35));
        p.ell(x * 0.7 - 2.0, -12.0, 3.0, 1.4, GREEN);
    }
}

fn daisy_jar(p: &mut Pen, l: &Look) {
    p.rect(-5.5, -10.0, 11.0, 10.0, 2.5, al(c3(200, 230, 246), 150));
    p.rect(-5.5, -4.0, 11.0, 4.0, 2.0, al(BLUE, 110));
    for (x, h, ph) in [(-3.0, 18.0, 0.0), (2.0, 22.0, 1.3), (5.0, 15.0, 2.2)] {
        let sw = (l.t * 1.4 + ph).sin() * 0.8;
        p.line(x * 0.4, -4.0, x + sw, -h, 1.0, GREEN_D);
        for k in 0..6 {
            let a = k as f32 * TAU / 6.0;
            p.ell(x + sw + a.cos() * 2.6, -h + a.sin() * 2.6, 1.6, 1.0, WHITE);
        }
        p.circ(x + sw, -h, 1.4, l.pick([YELLOW, ORANGE, YELLOW]));
    }
}

fn succulent(p: &mut Pen, l: &Look) {
    p.pot(12.0, 6.0, l.pick([PINK, c3(250, 236, 200), c3(180, 210, 230)]));
    let leaf = l.pick([c3(130, 200, 150), c3(150, 190, 170), c3(170, 205, 130)]);
    for ring in 0..2 {
        let n = 8 - ring * 2;
        for i in 0..n {
            let a = i as f32 * TAU / n as f32 + ring as f32 * 0.4;
            let r = 6.0 - ring as f32 * 3.0;
            p.ell(a.cos() * r, -11.0 - ring as f32 * 2.0 + a.sin() * r * 0.4, 3.0 - ring as f32 * 0.6, 1.6, mix(leaf, WHITE, ring as f32 * 0.25));
        }
    }
    p.circ(0.0, -13.5, 1.6, mix(leaf, YELLOW, 0.5));
}

fn bamboo_stalk(p: &mut Pen, l: &Look) {
    p.rect(-6.0, -10.0, 12.0, 10.0, 3.0, al(c3(204, 234, 246), 160));
    p.rect(-6.0, -5.0, 12.0, 5.0, 2.5, al(BLUE, 100));
    for (x, h) in [(-3.0, 22.0), (0.5, 26.0), (4.0, 19.0)] {
        p.line(x, -2.0, x, -h, 2.2, GREEN);
        for n in 0..3 {
            p.line(x - 1.5, -6.0 - n as f32 * 6.0, x + 1.5, -6.0 - n as f32 * 6.0, 0.8, GREEN_D);
        }
    }
    let sw = (l.t * 1.5).sin();
    p.ell(7.0 + sw, -22.0, 4.0, 1.4, GREEN);
    p.ell(-7.0 - sw, -19.0, 4.0, 1.4, GREEN);
    p.line(-6.0, -9.0, 6.0, -9.0, 1.6, RED);
}

fn mushroom_pot(p: &mut Pen, l: &Look) {
    terracotta_pot(p, l);
    p.rect(-4.0, -15.0, 3.0, 8.0, 1.2, CREAM);
    p.pie(-2.5, -14.0, 6.0, PI, TAU, RED);
    p.rect(2.0, -12.0, 2.5, 5.0, 1.0, CREAM);
    p.pie(3.2, -11.0, 4.0, PI, TAU, ORANGE);
    for (x, y) in [(-5.0, -17.0), (-1.0, -18.0), (3.0, -13.5)] {
        p.circ(x, y, 0.9, WHITE);
    }
    let tw = (l.t * 2.0).sin() * 0.5 + 0.5;
    p.star(7.0, -19.0, 1.0 + tw * 1.6, al(SPARK, (80.0 + 160.0 * tw) as u8));
}

fn clover_pot(p: &mut Pen, l: &Look) {
    p.pot(12.0, 6.0, l.pick([c3(160, 200, 160), TERRACOTTA, c3(190, 170, 220)]));
    p.line(0.0, -6.0, 0.0, -14.0, 1.2, GREEN_D);
    for i in 0..4 {
        let a = i as f32 * PI / 2.0 + PI / 4.0;
        p.circ(a.cos() * 3.4, -17.0 + a.sin() * 3.4, 3.0, if i % 2 == 0 { GREEN } else { c3(132, 204, 100) });
    }
    p.circ(0.0, -17.0, 1.0, GREEN_D);
    let tw = (l.t * 1.6).sin() * 0.5 + 0.5;
    p.star(7.0, -22.0, 1.0 + tw * 1.8, al(SPARK, (90.0 + 150.0 * tw) as u8));
}

fn table_lamp(p: &mut Pen, l: &Look) {
    p.glow(0.0, -17.0, 20.0, GLOW, 0.7);
    p.ell(0.0, -2.0, 6.0, 2.0, l.pick([WOOD_D, GRAY_D, c3(150, 100, 130)]));
    p.line(0.0, -3.0, 0.0, -12.0, 2.0, WOOD);
    p.poly(&[(-4.0, -12.0), (4.0, -12.0), (8.0, -24.0), (-8.0, -24.0)], l.pick([c3(250, 224, 170), c3(250, 200, 200), c3(200, 230, 240)]));
    p.line(-6.0, -18.0, 6.0, -18.0, 0.8, al(WHITE, 100));
}

fn candle(p: &mut Pen, l: &Look) {
    let fl = (l.t * 9.0).sin() * 0.8 + (l.t * 5.3).sin() * 0.5;
    p.glow(0.0, -15.0, 16.0, GLOW, 0.8 + fl * 0.1);
    p.ell(0.0, -1.5, 8.0, 2.0, l.pick([c3(200, 220, 236), c3(236, 214, 190), c3(214, 200, 236)]));
    p.rect(-3.0, -12.0, 6.0, 10.0, 1.5, CREAM);
    p.line(0.0, -12.0, 0.0, -14.0, 0.8, INK);
    p.poly(&[(-2.2, -14.0), (fl * 0.4, -21.0 - fl * 0.6), (2.2, -14.0)], ORANGE);
    p.poly(&[(-1.1, -14.0), (fl * 0.2, -18.5), (1.1, -14.0)], YELLOW);
}

fn paper_lantern(p: &mut Pen, l: &Look) {
    let c = l.pick([RED, ORANGE, c3(230, 100, 150)]);
    p.glow(0.0, -14.0, 20.0, c, 0.7);
    p.rect(-4.0, -1.5, 8.0, 2.0, 1.0, WOOD_D);
    p.rect(-3.0, -25.0, 6.0, 3.0, 1.0, WOOD_D);
    p.ell(0.0, -13.0, 9.0, 10.0, c);
    for k in [-5.0, -2.0, 2.0, 5.0] {
        p.curve((k * 0.4, -23.0), (k * 1.5, -13.0), (k * 0.4, -3.0), 0.8, al(INK, 60));
    }
    p.ell(0.0, -13.0, 9.0, 10.0, al(GLOW, 70));
    p.line(0.0, -3.0, (l.t * 2.0).sin(), 0.5, 0.8, YELLOW);
}

fn star_lamp(p: &mut Pen, l: &Look) {
    let tw = 1.0 + (l.t * 2.4).sin() * 0.08;
    p.glow(0.0, -17.0, 18.0, YELLOW, 0.8);
    p.rect(-1.2, -9.0, 2.4, 8.0, 1.0, WOOD_D);
    p.ell(0.0, -1.5, 6.0, 1.8, WOOD_D);
    let c = l.pick([YELLOW, c3(250, 190, 210), c3(190, 220, 250)]);
    let pts: Vec<(f32, f32)> = (0..10)
        .map(|i| {
            let a = -PI / 2.0 + i as f32 * PI / 5.0;
            let r = if i % 2 == 0 { 10.0 * tw } else { 4.4 * tw };
            (a.cos() * r, -17.0 + a.sin() * r)
        })
        .collect();
    p.poly(&pts, c);
    p.circ(-1.0, -18.0, 2.0, al(WHITE, 130));
}

fn fairy_jar(p: &mut Pen, l: &Look) {
    p.glow(0.0, -10.0, 16.0, c3(190, 255, 170), 0.6);
    p.rect(-6.0, -17.0, 12.0, 16.0, 3.5, al(c3(214, 240, 250), 120));
    p.rect(-5.0, -20.0, 10.0, 3.5, 1.2, WOOD_D);
    for i in 0..6 {
        let a = l.t * (0.9 + i as f32 * 0.15) + i as f32 * 1.7;
        let (x, y) = (a.sin() * 3.5, -9.0 + (a * 1.3).cos() * 5.0);
        let pulse = ((l.t * 2.0 + i as f32).sin() * 0.5 + 0.5) * 200.0;
        p.circ(x, y, 1.9, al(c3(220, 255, 140), (40.0 + pulse * 0.4) as u8));
        p.circ(x, y, 0.8, al(WHITE, (100.0 + pulse * 0.5) as u8));
    }
}

fn lava_lamp(p: &mut Pen, l: &Look) {
    let wax = l.pick([c3(240, 90, 130), c3(250, 150, 60), c3(150, 110, 240)]);
    p.glow(0.0, -13.0, 16.0, wax, 0.7);
    p.poly(&[(-5.0, -4.0), (5.0, -4.0), (3.0, -23.0), (-3.0, -23.0)], mix(wax, INK, 0.45));
    for i in 0..3 {
        let a = l.t * (0.5 + i as f32 * 0.17) + i as f32 * 2.3;
        p.circ((a * 1.3).sin() * 1.6, -13.0 + a.sin() * 7.0, 2.0 + i as f32 * 0.4, wax);
    }
    p.poly(&[(-6.0, 0.0), (6.0, 0.0), (5.0, -5.0), (-5.0, -5.0)], GRAY_D);
    p.poly(&[(-3.5, -23.0), (3.5, -23.0), (1.5, -27.0), (-1.5, -27.0)], GRAY_D);
    p.line(-2.5, -20.0, -3.5, -8.0, 1.0, al(WHITE, 90));
}

fn moon_lamp(p: &mut Pen, l: &Look) {
    let tw = 0.85 + (l.t * 1.1).sin() * 0.12;
    p.glow(0.0, -14.0, 20.0, c3(255, 240, 180), tw);
    p.ell(0.0, -1.5, 6.0, 1.8, WOOD_D);
    p.circ(0.0, -14.0, 9.5, l.pick([c3(255, 242, 190), c3(220, 232, 255), c3(255, 220, 200)]));
    for (x, y, r) in [(-3.0, -17.0, 2.0), (3.0, -12.0, 2.6), (-2.0, -9.0, 1.4)] {
        p.circ(x, y, r, al(INK, 36));
    }
    p.circ(-3.5, -18.0, 2.0, al(WHITE, 130));
}

fn oil_lamp(p: &mut Pen, l: &Look) {
    let fl = (l.t * 8.0).sin() * 0.5;
    p.glow(0.0, -14.0, 16.0, GLOW, 0.8);
    p.ell(0.0, -2.0, 7.0, 2.2, c3(190, 150, 70));
    p.ell(0.0, -8.0, 7.0, 6.0, al(c3(214, 240, 250), 140));
    p.rect(-3.0, -22.0, 6.0, 12.0, 2.0, al(c3(214, 240, 250), 130));
    p.poly(&[(-1.5, -9.0), (fl * 0.4, -15.5), (1.5, -9.0)], ORANGE);
    p.poly(&[(-0.8, -9.0), (0.0, -12.5), (0.8, -9.0)], YELLOW);
    p.ring(8.5, -8.0, 3.0, 1.0, c3(190, 150, 70));
    p.rect(-3.5, -24.0, 7.0, 2.4, 1.0, c3(190, 150, 70));
}

fn wall_clock(p: &mut Pen, l: &Look) {
    p.circ(0.0, 0.0, 10.5, l.pick([WOOD_D, c3(210, 90, 90), c3(70, 120, 170)]));
    p.circ(0.0, 0.0, 8.8, CREAM);
    for i in 0..12 {
        let a = i as f32 * TAU / 12.0;
        p.line(a.cos() * 7.2, a.sin() * 7.2, a.cos() * 8.2, a.sin() * 8.2, 0.7, INK);
    }
    let (m, h, s) = (l.t * 0.105 - PI / 2.0, l.t * 0.0087 + 1.0 - PI / 2.0, l.t * 1.05 - PI / 2.0);
    p.line(0.0, 0.0, h.cos() * 4.2, h.sin() * 4.2, 1.5, INK);
    p.line(0.0, 0.0, m.cos() * 6.2, m.sin() * 6.2, 1.0, INK);
    p.line(0.0, 0.0, s.cos() * 7.0, s.sin() * 7.0, 0.6, RED);
    p.circ(0.0, 0.0, 1.0, INK);
}

fn wreath(p: &mut Pen, l: &Look) {
    p.ring(0.0, 0.0, 7.5, 4.6, GREEN_D);
    for i in 0..10 {
        let a = i as f32 * TAU / 10.0;
        p.circ(a.cos() * 7.5, a.sin() * 7.5, 1.8, if i % 2 == 0 { GREEN } else { c3(140, 206, 110) });
    }
    for i in 0..5 {
        let a = 0.5 + i as f32 * TAU / 5.0;
        p.circ(a.cos() * 8.2, a.sin() * 8.2, 1.2, l.pick([RED, c3(250, 190, 70), c3(150, 130, 220)]));
    }
    p.poly(&[(0.0, 8.0), (-5.0, 11.0), (-4.0, 6.0)], RED);
    p.poly(&[(0.0, 8.0), (5.0, 11.0), (4.0, 6.0)], RED);
    p.circ(0.0, 8.0, 1.5, mix(RED, INK, 0.2));
}

fn painting_hills(p: &mut Pen, l: &Look) {
    p.rect(-11.0, -9.0, 22.0, 18.0, 1.5, WOOD);
    p.rect(-9.0, -7.0, 18.0, 14.0, 0.8, l.pick([c3(176, 220, 244), c3(250, 214, 170), c3(206, 190, 240)]));
    p.circ(4.0, -2.0, 2.6, YELLOW);
    p.pie(-5.0, 7.0, 8.0, PI, TAU, GREEN_D);
    p.pie(4.0, 7.0, 7.0, PI, TAU, GREEN);
    p.line(0.0, -9.0, 0.0, -11.5, 0.8, WOOD_D);
}

fn bunting(p: &mut Pen, l: &Look) {
    p.curve((-12.0, -6.0), (0.0, 3.0), (12.0, -6.0), 1.0, INK);
    let sw = (l.t * 1.8).sin() * 0.8;
    for (i, c) in [RED, YELLOW, BLUE, GREEN, PINK].into_iter().enumerate() {
        let u = (i as f32 + 0.5) / 5.0;
        let (x, y) = (-12.0 + 24.0 * u, -6.0 + 9.0 * u * (1.0 - u) * 4.0 * 0.75);
        p.poly(&[(x - 2.6, y), (x + 2.6, y), (x + sw * (0.4 + (i % 2) as f32 * 0.4), y + 7.0)], if i % 2 == 0 { c } else { mix(c, WHITE, 0.2) });
    }
}

fn heart_sign(p: &mut Pen, l: &Look) {
    p.line(-4.0, -9.0, -4.0, -4.0, 0.8, INK);
    p.line(4.0, -9.0, 4.0, -4.0, 0.8, INK);
    p.rect(-10.0, -5.0, 20.0, 14.0, 2.0, WOOD_L);
    let beat = 1.0 + (l.t * 3.0).sin().max(0.0) * 0.12;
    let c = l.pick([RED, PINK, c3(232, 120, 190)]);
    p.circ(-2.6 * beat, 1.0, 3.2 * beat, c);
    p.circ(2.6 * beat, 1.0, 3.2 * beat, c);
    p.poly(&[(-5.6 * beat, 2.0), (5.6 * beat, 2.0), (0.0, 8.0 * beat)], c);
}

fn round_mirror(p: &mut Pen, l: &Look) {
    p.circ(0.0, 0.0, 10.0, l.pick([c3(214, 172, 80), WOOD, c3(220, 190, 200)]));
    p.circ(0.0, 0.0, 8.0, c3(206, 232, 246));
    let g = ((l.t * 0.4).fract() * 2.0 - 0.5) * 12.0;
    p.line(g - 3.0, 4.0, g + 3.0, -4.0, 2.0, al(WHITE, 170));
    p.line(-5.0, 3.0, -2.0, -1.0, 1.2, al(WHITE, 120));
}

fn calendar(p: &mut Pen, l: &Look) {
    p.rect(-9.0, -10.0, 18.0, 20.0, 1.5, WHITE);
    p.rect(-9.0, -10.0, 18.0, 6.0, 1.5, l.pick([RED, BLUE, GREEN]));
    for x in [-5.0, 0.0, 5.0] {
        p.circ(x, -10.0, 1.1, INK);
    }
    for r in 0..3 {
        for c in 0..4 {
            p.rect(-7.0 + c as f32 * 4.0, -1.0 + r as f32 * 4.2, 2.6, 2.6, 0.5, al(INK, 90));
        }
    }
    p.circ(-3.0 + 4.0 * ((l.t * 0.1) as u32 % 3) as f32, 3.2, 2.4, al(RED, 160));
}

fn carp_banner(p: &mut Pen, l: &Look) {
    p.line(-9.0, -9.0, -9.0, 9.0, 1.2, WOOD_D);
    let c = l.pick([ORANGE, BLUE, RED]);
    let w = (l.t * 3.0).sin();
    p.poly(&[(-9.0, -5.0), (3.0, -6.0), (9.0, -3.0 + w * 2.0), (9.0, 3.0 + w * 2.0), (3.0, 6.0), (-9.0, 5.0)], c);
    p.poly(&[(9.0, -3.0 + w * 2.0), (13.0, -6.0 + w * 3.0), (13.0, 6.0 + w * 3.0), (9.0, 3.0 + w * 2.0)], mix(c, WHITE, 0.25));
    for i in 0..3 {
        p.ring(-2.0 + i as f32 * 4.0, 0.0, 3.0, 0.7, al(WHITE, 140));
    }
    p.circ(-5.0, -1.5, 1.5, WHITE);
    p.circ(-5.2, -1.5, 0.7, INK);
}

fn wind_chime(p: &mut Pen, l: &Look) {
    p.rect(-9.0, -10.0, 18.0, 2.4, 1.0, WOOD);
    let c = l.pick([c3(200, 226, 250), c3(250, 220, 170), c3(210, 250, 220)]);
    for i in 0..5 {
        let len = 9.0 + ((i * 3) % 5) as f32 * 1.6;
        let sw = (l.t * 1.9 + i as f32 * 0.7).sin() * 1.8;
        let x = -7.0 + i as f32 * 3.5;
        p.line(x, -8.0, x + sw * 0.4, -3.0, 0.6, INK);
        p.rect(x + sw * 0.4 - 1.1, -3.0, 2.2, len * 0.9, 1.0, c);
    }
    p.circ((l.t * 1.9).sin() * 1.5, 3.0, 1.6, WOOD_D);
}

fn mailbox(p: &mut Pen, l: &Look) {
    let c = l.pick([RED, BLUE, GREEN]);
    p.rect(-2.0, -34.0, 4.0, 34.0, 1.2, WOOD);
    p.rect(-9.0, -46.0, 18.0, 13.0, 5.0, c);
    p.rect(-9.0, -40.0, 18.0, 7.0, 2.0, mix(c, INK, 0.12));
    p.line(-4.0, -37.0, 4.0, -37.0, 0.8, al(INK, 90));
    let up = if (l.t * 0.15).fract() < 0.5 { 4.0 } else { 0.0 };
    p.rect(9.0, -46.0 - up, 1.8, 9.0, 0.6, YELLOW);
    p.rect(9.0, -47.0 - up, 5.0, 3.0, 0.8, YELLOW);
    p.ell(0.0, -0.5, 9.0, 1.8, al(INK, 40));
}

fn garden_bench(p: &mut Pen, l: &Look) {
    let c = l.pick([WOOD, c3(150, 190, 150), c3(120, 160, 200)]);
    p.rect(-17.0, -22.0, 34.0, 3.0, 1.2, c);
    p.rect(-17.0, -16.0, 34.0, 3.0, 1.2, c);
    p.rect(-17.0, -11.0, 34.0, 4.0, 1.5, mix(c, WHITE, 0.15));
    p.rect(-15.0, -22.0, 3.0, 22.0, 1.0, mix(c, INK, 0.3));
    p.rect(12.0, -22.0, 3.0, 22.0, 1.0, mix(c, INK, 0.3));
    p.line(-15.0, -7.0, -15.0, 0.0, 2.0, mix(c, INK, 0.3));
    p.line(15.0, -7.0, 15.0, 0.0, 2.0, mix(c, INK, 0.3));
    p.circ(-8.0, -13.5, 1.6, PINK);
}

fn bird_bath(p: &mut Pen, l: &Look) {
    p.ell(0.0, -1.5, 9.0, 2.2, GRAY_D);
    p.poly(&[(-3.0, -2.0), (3.0, -2.0), (2.0, -22.0), (-2.0, -22.0)], GRAY);
    p.pie(0.0, -23.0, 14.0, 0.0, PI, GRAY);
    p.ell(0.0, -23.0, 14.0, 3.6, mix(GRAY, WHITE, 0.3));
    p.ell(0.0, -23.0, 11.5, 2.6, c3(150, 206, 244));
    let r = (l.t * 0.8).fract();
    p.ring(-3.0, -23.0, 1.0 + r * 7.0, 0.8, al(WHITE, ((1.0 - r) * 180.0) as u8));
    let hop = (l.t * 2.6).sin().max(0.0) * 1.5;
    p.ell(8.0, -29.0 - hop, 3.6, 3.0, BLUE);
    p.circ(11.0, -31.0 - hop, 2.2, BLUE);
    p.poly(&[(13.0, -31.0 - hop), (15.5, -30.5 - hop), (13.0, -29.8 - hop)], ORANGE);
    p.poly(&[(5.0, -29.0 - hop), (1.0, -31.0 - hop), (4.5, -27.0 - hop)], mix(BLUE, INK, 0.25));
    p.circ(11.6, -31.4 - hop, 0.6, INK);
}

fn gnome(p: &mut Pen, l: &Look) {
    let sw = (l.t * 1.3).sin() * 1.2;
    p.ell(0.0, -0.5, 9.0, 1.8, al(INK, 40));
    p.ell(-4.0, -2.5, 3.8, 2.4, WOOD_D);
    p.ell(4.0, -2.5, 3.8, 2.4, WOOD_D);
    p.poly(&[(-8.0, -4.0), (8.0, -4.0), (5.0, -22.0), (-5.0, -22.0)], l.pick([BLUE, GREEN, c3(150, 110, 200)]));
    p.rect(-8.0, -12.0, 16.0, 2.4, 1.0, INK);
    p.circ(-8.0, -12.0, 2.2, c3(250, 210, 190));
    p.circ(8.0, -12.0, 2.2, c3(250, 210, 190));
    p.poly(&[(-6.0, -18.0), (6.0, -18.0), (0.0, -9.0)], WHITE);
    p.circ(0.0, -19.0, 4.2, c3(250, 210, 190));
    p.circ(0.0, -18.5, 1.5, c3(240, 150, 140));
    p.poly(&[(-6.0, -22.0), (6.0, -22.0), (3.0 + sw, -40.0), (sw, -42.0)], RED);
    p.circ(-1.5, -21.0, 0.6, INK);
    p.circ(1.5, -21.0, 0.6, INK);
}

fn windmill(p: &mut Pen, l: &Look) {
    let body = l.pick([c3(244, 232, 210), c3(236, 206, 190), c3(204, 226, 240)]);
    p.poly(&[(-9.0, 0.0), (9.0, 0.0), (5.5, -34.0), (-5.5, -34.0)], body);
    p.poly(&[(-6.5, -34.0), (6.5, -34.0), (0.0, -44.0)], RED);
    p.rect(-3.0, -10.0, 6.0, 10.0, 3.0, WOOD_D);
    p.rect(-2.0, -26.0, 4.0, 5.0, 1.0, c3(176, 218, 242));
    for k in 0..4 {
        p.turned(l.t * 70.0 + k as f32 * 90.0, 0.0, -36.0, |p| {
            p.line(0.0, -36.0, 0.0, -56.0, 1.4, WOOD_D);
            p.rect(0.5, -56.0, 6.0, 12.0, 0.8, al(WHITE, 235));
        });
    }
    p.circ(0.0, -36.0, 2.2, WOOD_D);
}

fn lamp_post(p: &mut Pen, l: &Look) {
    p.glow(0.0, -52.0, 28.0, GLOW, 0.9 + (l.t * 3.0).sin() * 0.05);
    p.ell(0.0, -1.0, 6.0, 1.8, GRAY_D);
    p.rect(-2.0, -46.0, 4.0, 46.0, 1.2, l.pick([INK, c3(40, 90, 70), c3(80, 60, 110)]));
    p.rect(-4.0, -12.0, 8.0, 3.0, 1.0, GRAY_D);
    p.poly(&[(-6.0, -46.0), (6.0, -46.0), (8.0, -58.0), (-8.0, -58.0)], al(c3(255, 236, 170), 230));
    p.poly(&[(-9.0, -58.0), (9.0, -58.0), (0.0, -65.0)], GRAY_D);
    p.circ(0.0, -52.0, 2.4, c3(255, 250, 220));
}

fn flower_bed(p: &mut Pen, l: &Look) {
    p.rect(-17.0, -9.0, 34.0, 9.0, 2.0, WOOD);
    p.rect(-15.0, -10.0, 30.0, 4.0, 1.5, c3(110, 76, 54));
    for (x, h, ph) in [(-9.0, 26.0, 0.0), (0.0, 34.0, 1.1), (9.0, 22.0, 2.3)] {
        let sw = (l.t * 1.2 + ph).sin() * 1.3;
        p.curve((x, -8.0), (x + sw * 0.3, -8.0 - h * 0.5), (x + sw, -8.0 - h), 1.8, GREEN_D);
        p.ell(x - 4.0, -8.0 - h * 0.4, 4.0, 1.6, GREEN);
        for k in 0..10 {
            let a = k as f32 * TAU / 10.0;
            p.ell(x + sw + a.cos() * 5.0, -8.0 - h + a.sin() * 5.0, 2.8, 1.5, l.pick([YELLOW, c3(250, 170, 60), c3(250, 226, 110)]));
        }
        p.circ(x + sw, -8.0 - h, 3.4, c3(120, 80, 50));
    }
}

fn fish_pond(p: &mut Pen, l: &Look) {
    p.ell(0.0, -3.0, 26.0, 8.0, c3(150, 150, 160));
    p.ell(0.0, -3.5, 23.0, 6.4, c3(110, 190, 236));
    for i in 0..9 {
        let a = i as f32 * TAU / 9.0;
        p.ell(a.cos() * 25.0, -3.0 + a.sin() * 7.5, 3.2, 2.4, if i % 2 == 0 { GRAY } else { GRAY_D });
    }
    p.ell(8.0, -3.0, 5.0, 2.0, GREEN);
    p.circ(8.5, -3.6, 1.2, PINK);
    for k in 0..2 {
        let a = l.t * (0.7 + k as f32 * 0.25) + k as f32 * 3.0;
        let (x, y) = (a.cos() * 13.0, -3.5 + a.sin() * 3.0);
        let dir = if a.sin() <= 0.0 { 1.0 } else { -1.0 };
        p.ell(x, y, 3.6, 1.8, l.pick([ORANGE, RED, c3(250, 190, 90)]));
        p.poly(&[(x - dir * 3.0, y), (x - dir * 6.0, y - 1.8), (x - dir * 6.0, y + 1.8)], ORANGE);
    }
    let r = (l.t * 0.6).fract();
    p.ring(-10.0, -3.0, 1.0 + r * 5.0, 0.6, al(WHITE, ((1.0 - r) * 150.0) as u8));
}

fn wishing_well(p: &mut Pen, l: &Look) {
    let stone = l.pick([c3(180, 184, 192), c3(196, 170, 150), c3(160, 190, 170)]);
    let bucket = -28.0 + (l.t * 1.0).sin() * 1.5;
    p.rect(-13.0, -16.0, 26.0, 16.0, 2.0, stone);
    for r in 0..3 {
        p.line(-13.0, -(r as f32) * 5.3 - 5.0, 13.0, -(r as f32) * 5.3 - 5.0, 0.7, al(INK, 50));
    }
    p.ell(0.0, -16.0, 13.0, 3.2, mix(stone, WHITE, 0.3));
    p.ell(0.0, -16.0, 10.0, 2.2, c3(70, 110, 160));
    p.rect(-12.0, -40.0, 2.6, 25.0, 1.0, WOOD_D);
    p.rect(9.4, -40.0, 2.6, 25.0, 1.0, WOOD_D);
    p.poly(&[(-16.0, -39.0), (16.0, -39.0), (0.0, -50.0)], l.pick([RED, c3(70, 130, 190), GREEN_D]));
    p.line(0.0, -39.0, 0.0, bucket, 0.8, INK);
    p.rect(-3.0, bucket, 6.0, 5.0, 1.0, WOOD);
    let tw = (l.t * 1.6).sin() * 0.5 + 0.5;
    p.star(10.0, -26.0, 1.0 + 1.8 * tw, al(SPARK, (80.0 + 170.0 * tw) as u8));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::house::{auto_layout, Catalog, HouseState, SPOT_SLOTS};
    use tiny_skia::{Color, Pixmap};

    #[test]
    fn art_table_matches_the_catalog() {
        let c = Catalog::embedded().unwrap();
        assert_eq!(c.decor.len(), ART.len());
        for d in &c.decor {
            let a = &ART[usize::from(d.id)];
            assert_eq!((a.key, a.spot), (d.key.as_str(), d.category.spot()), "decor {}", d.id);
            assert_eq!(key_of(DecorId(d.id)), d.key);
        }
        assert_eq!(key_of(DecorId(200)), "");
    }

    fn inked(pm: &Pixmap) -> impl Iterator<Item = (u32, u32)> + '_ {
        (0..pm.height()).flat_map(move |y| (0..pm.width()).map(move |x| (x, y))).filter(|(x, y)| pm.pixel(*x, *y).unwrap().alpha() > 0)
    }

    #[test]
    fn every_piece_draws_inside_the_layer_bounds() {
        let (base, s) = (PointF::new(200.0, 220.0), 1.0);
        let b = bounds(base, s);
        let c = Catalog::embedded().unwrap();
        for d in &c.decor {
            for slot in 0..SPOT_SLOTS {
                let mut pm = Pixmap::new(400, 260).unwrap();
                draw_decor(&mut pm.as_mut(), &d.key, &Placement { decor: DecorId(d.id), slot }, base, s, 3, 1.7);
                assert!(inked(&pm).next().is_some(), "{} draws nothing", d.key);
                let out = inked(&pm).find(|(x, y)| !b.contains(PointF::new(*x as f32 + 0.5, *y as f32 + 0.5)));
                assert!(out.is_none(), "{} slot {slot} leaves the layer at {out:?}", d.key);
            }
        }
    }

    #[test]
    fn house_stands_clear_of_the_pot_on_the_chosen_side() {
        let pot = PointF::new(500.0, 300.0);
        let (l, r) = (base_beside_pot(pot, 1.0, 1.0, true), base_beside_pot(pot, 1.0, 1.0, false));
        assert!(l.x < pot.x && r.x > pot.x && bounds(l, 1.0).right - pot.x < REACH_X);
    }

    fn all_slots(c: &Catalog) -> Vec<Placement> {
        let mut used = std::collections::HashMap::new();
        let mut out = Vec::new();
        for d in &c.decor {
            let n = used.entry(d.category.spot() as u8).or_insert(0u8);
            if *n < SPOT_SLOTS {
                out.push(Placement { decor: DecorId(d.id), slot: *n });
                *n += 1;
            }
        }
        out
    }

    fn sheet(name: &str, occupant: Occupant, night: bool, full: bool) {
        let c = Catalog::embedded().unwrap();
        let st = HouseState { seed: 7, ..HouseState::default() };
        let layout = if full { all_slots(&c) } else { auto_layout(&c, &st) };
        let view = HouseView { layout, occupant, seed: 7, night, newest: full.then_some(DecorId(3)) };
        let mut pm = Pixmap::new(340, 230).unwrap();
        pm.fill(if night { Color::from_rgba8(34, 40, 70, 255) } else { Color::from_rgba8(236, 241, 245, 255) });
        draw(&mut pm.as_mut(), PointF::new(170.0, 205.0), 1.0, &view, 1.3);
        crate::render::save_png_sheet(&pm, name).unwrap();
    }

    #[test]
    #[ignore]
    fn house_sheets() {
        sheet("house_empty", Occupant::Empty, false, false);
        sheet("house_full", Occupant::Empty, false, true);
        sheet("house_waving", Occupant::Waving, false, false);
        sheet("house_sleeping", Occupant::Sleeping, false, false);
        sheet("house_night", Occupant::Waving, true, true);
    }

    #[test]
    #[ignore]
    fn decor_catalog_sheet() {
        let cols = 9u32;
        let mut pm = Pixmap::new(cols * 110, (ART.len() as u32).div_ceil(cols) * 110).unwrap();
        pm.fill(Color::from_rgba8(236, 241, 245, 255));
        for (i, art) in ART.iter().enumerate() {
            let (cx, cy) = ((i as u32 % cols) as f32 * 110.0 + 55.0, (i as u32 / cols) as f32 * 110.0 + 90.0);
            let mut pen = Pen { pm: &mut pm.as_mut(), ts: Transform::from_translate(cx, cy).pre_scale(1.4, 1.4) };
            if art.spot == Spot::Shelf {
                pen.rect(-11.0, 0.0, 22.0, 3.0, 1.2, WOOD_L);
            }
            (art.draw)(&mut pen, &Look { t: 1.3, v: i % 3 });
        }
        crate::render::save_png_sheet(&pm, "house_decor").unwrap();
    }
}
