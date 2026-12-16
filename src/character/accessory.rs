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
    /// 31/10 only (`easter::EasterEgg::Halloween`).
    PumpkinHat,
    /// The birthday (first-met date) only.
    PartyHat,
    /// 14/2 only.
    HeartBand,
    /// 1/4 only: Giọt disguised as a Trà Sữa cup.
    BobaCup,
    /// Achievement reward `egg_complete`.
    Halo,
    /// Achievement reward `egg_hunter_15`.
    Headphones,
    /// Achievement reward `game_master`.
    Cap,
    /// Achievement reward `streak_30`.
    FlowerCrown,
    // 0.2.0 wardrobe items (unlock rules: `wardrobe::unlock_rule`). Head:
    StrawHat,
    Beret,
    WizardHat,
    ChefHat,
    BunnyEars,
    CatEars,
    Sprout,
    // Face:
    RoundGlasses,
    HeartGlasses,
    Moustache,
    // Neck:
    BowTie,
    Bell,
    Medal,
    // Hand (a wrist item; the cup stays in the hand):
    Bracelet,
    Watch,
    FriendshipBand,
    // Added with the shop (Head: Tiara, PirateHat, Beanie; Face: StarGlasses; Neck: Pearls, Lei):
    Tiara,
    PirateHat,
    Beanie,
    StarGlasses,
    Pearls,
    Lei,
}

impl AccessoryKind {
    /// Worn for one calendar day only, never unlocked: `seasonal::worn` picks them from the day's flags.
    pub fn is_calendar_day(self) -> bool {
        matches!(self, AccessoryKind::PumpkinHat | AccessoryKind::PartyHat | AccessoryKind::HeartBand | AccessoryKind::BobaCup)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Head,
    Face,
    Neck,
    /// Worn on the wrist at `BodyAnchors::hand`.
    Hand,
}

impl AccessoryKind {
    /// The 22 items added in 0.2.0. They never travel in a LAN packet (`lan::encode` sends `none` for them), so an older neighbor never sees an unknown name.
    pub const NEW3: [AccessoryKind; 22] = [
        AccessoryKind::StrawHat,
        AccessoryKind::Beret,
        AccessoryKind::WizardHat,
        AccessoryKind::ChefHat,
        AccessoryKind::BunnyEars,
        AccessoryKind::CatEars,
        AccessoryKind::Sprout,
        AccessoryKind::RoundGlasses,
        AccessoryKind::HeartGlasses,
        AccessoryKind::Moustache,
        AccessoryKind::BowTie,
        AccessoryKind::Bell,
        AccessoryKind::Medal,
        AccessoryKind::Bracelet,
        AccessoryKind::Watch,
        AccessoryKind::FriendshipBand,
        AccessoryKind::Tiara,
        AccessoryKind::PirateHat,
        AccessoryKind::Beanie,
        AccessoryKind::StarGlasses,
        AccessoryKind::Pearls,
        AccessoryKind::Lei,
    ];

    /// Every wearable: `ALL` then `NEW3`, 40 items (the wardrobe needs at least `tuning::WARDROBE_ITEMS_MIN`).
    pub const EVERY: [AccessoryKind; 40] = {
        let mut out = [AccessoryKind::WaterStar; 40];
        let mut i = 0;
        while i < 18 {
            out[i] = AccessoryKind::ALL[i];
            i += 1;
        }
        while i < 40 {
            out[i] = AccessoryKind::NEW3[i - 18];
            i += 1;
        }
        out
    };

    pub const ALL: [AccessoryKind; 18] = [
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
        AccessoryKind::PumpkinHat,
        AccessoryKind::PartyHat,
        AccessoryKind::HeartBand,
        AccessoryKind::BobaCup,
        AccessoryKind::Halo,
        AccessoryKind::Headphones,
        AccessoryKind::Cap,
        AccessoryKind::FlowerCrown,
    ];

    pub fn slot(self) -> Slot {
        match self {
            AccessoryKind::Sunglasses | AccessoryKind::RoundGlasses | AccessoryKind::HeartGlasses | AccessoryKind::Moustache | AccessoryKind::StarGlasses => Slot::Face,
            AccessoryKind::RedScarf | AccessoryKind::BowTie | AccessoryKind::Bell | AccessoryKind::Medal | AccessoryKind::Pearls | AccessoryKind::Lei => Slot::Neck,
            AccessoryKind::Bracelet | AccessoryKind::Watch | AccessoryKind::FriendshipBand => Slot::Hand,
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
            AccessoryKind::PumpkinHat => "pumpkin_hat",
            AccessoryKind::PartyHat => "party_hat",
            AccessoryKind::HeartBand => "heart_band",
            AccessoryKind::BobaCup => "boba_cup",
            AccessoryKind::Halo => "halo",
            AccessoryKind::Headphones => "headphones",
            AccessoryKind::Cap => "cap",
            AccessoryKind::FlowerCrown => "flower_crown",
            AccessoryKind::StrawHat => "straw_hat",
            AccessoryKind::Beret => "beret",
            AccessoryKind::WizardHat => "wizard_hat",
            AccessoryKind::ChefHat => "chef_hat",
            AccessoryKind::BunnyEars => "bunny_ears",
            AccessoryKind::CatEars => "cat_ears",
            AccessoryKind::Sprout => "sprout",
            AccessoryKind::RoundGlasses => "round_glasses",
            AccessoryKind::HeartGlasses => "heart_glasses",
            AccessoryKind::Moustache => "moustache",
            AccessoryKind::BowTie => "bow_tie",
            AccessoryKind::Bell => "bell",
            AccessoryKind::Medal => "medal",
            AccessoryKind::Bracelet => "bracelet",
            AccessoryKind::Watch => "watch",
            AccessoryKind::FriendshipBand => "friendship_band",
            AccessoryKind::Tiara => "tiara",
            AccessoryKind::PirateHat => "pirate_hat",
            AccessoryKind::Beanie => "beanie",
            AccessoryKind::StarGlasses => "star_glasses",
            AccessoryKind::Pearls => "pearls",
            AccessoryKind::Lei => "lei",
        }
    }

    pub fn parse(s: &str) -> Option<AccessoryKind> {
        AccessoryKind::EVERY.into_iter().find(|a| a.as_str() == s)
    }
}

/// Draws `kind` at the wearer's anchors (pixmap px).
pub fn draw(pm: &mut PixmapMut<'_>, kind: AccessoryKind, at: &BodyAnchors, scale: f32, t: f32) {
    let anchor = match kind.slot() {
        Slot::Head => at.head_top,
        Slot::Face => at.eyes,
        Slot::Neck => at.neck,
        Slot::Hand => at.hand,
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
        AccessoryKind::PumpkinHat => pumpkin_hat(pm, &k, t),
        AccessoryKind::PartyHat => party_hat(pm, &k, t),
        AccessoryKind::HeartBand => heart_band(pm, &k, t),
        AccessoryKind::BobaCup => boba_cup(pm, &k, t),
        AccessoryKind::Halo => halo(pm, &k, t),
        AccessoryKind::Headphones => headphones(pm, &k, t),
        AccessoryKind::Cap => cap(pm, &k),
        AccessoryKind::FlowerCrown => flower_crown(pm, &k, t),
        AccessoryKind::StrawHat => straw_hat(pm, &k),
        AccessoryKind::Beret => beret(pm, &k, t),
        AccessoryKind::WizardHat => wizard_hat(pm, &k, t),
        AccessoryKind::ChefHat => chef_hat(pm, &k, t),
        AccessoryKind::BunnyEars => bunny_ears(pm, &k, t),
        AccessoryKind::CatEars => cat_ears(pm, &k, t),
        AccessoryKind::Sprout => sprout(pm, &k, t),
        AccessoryKind::RoundGlasses => round_glasses(pm, &k),
        AccessoryKind::HeartGlasses => heart_glasses(pm, &k, t),
        AccessoryKind::Moustache => moustache(pm, &k, t),
        AccessoryKind::BowTie => bow_tie(pm, &k, t),
        AccessoryKind::Bell => bell(pm, &k, t),
        AccessoryKind::Medal => medal(pm, &k, t),
        AccessoryKind::Bracelet => bracelet(pm, &k, t),
        AccessoryKind::Watch => watch(pm, &k, t),
        AccessoryKind::FriendshipBand => friendship_band(pm, &k, t),
        AccessoryKind::Tiara => tiara(pm, &k, t),
        AccessoryKind::PirateHat => pirate_hat(pm, &k),
        AccessoryKind::Beanie => beanie(pm, &k, t),
        AccessoryKind::StarGlasses => star_glasses(pm, &k, t),
        AccessoryKind::Pearls => pearls(pm, &k, t),
        AccessoryKind::Lei => lei(pm, &k, t),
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

fn pumpkin_hat(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.035, 0.05 * (1.2 * t).sin());
    let (orange, ink) = ((255, 146, 38), (176, 84, 10));
    for x in [-0.1, 0.1] {
        k.shape(pm, shape::ellipse_at(x, -0.05, 0.1, 0.135), (238, 126, 28), ink, 1.5, ts);
    }
    k.shape(pm, shape::ellipse_at(0.0, -0.05, 0.115, 0.145), orange, ink, 1.5, ts);
    let mut ribs = PathBuilder::new();
    for x in [-0.055, 0.055] {
        ribs.move_to(x, -0.185);
        ribs.quad_to(x * 1.5, -0.05, x, 0.085);
    }
    k.line(pm, ribs, ca((176, 84, 10), 0.55), 1.2, ts);
    k.shape(pm, polygon(&[(-0.022, -0.185), (0.026, -0.188), (0.04, -0.262), (-0.004, -0.27)]), (88, 152, 62), (50, 106, 40), 1.3, ts);
    let mut curl = PathBuilder::new();
    curl.move_to(0.03, -0.235);
    curl.quad_to(0.1, -0.245, 0.085, -0.3);
    k.line(pm, curl, c((88, 152, 62)), 1.6, ts);
    let glow = 0.75 + 0.25 * (3.0 * t).sin();
    for x in [-0.05, 0.05] {
        k.shape(pm, polygon(&[(x - 0.025, -0.07), (x + 0.025, -0.07), (x, -0.115)]), (255, 226, 96), (120, 56, 0), 1.0, ts);
    }
    let mouth = polygon(&[(-0.065, -0.03), (-0.03, -0.045), (-0.01, -0.025), (0.01, -0.045), (0.03, -0.025), (0.065, -0.04), (0.05, 0.02), (-0.05, 0.02)]);
    if let Some(p) = mouth {
        fill(pm, &p, ca((255, 226, 96), glow), ts);
        stroke(pm, &p, c((120, 56, 0)), 1.2 * k.lw, ts);
    }
}

fn party_hat(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.05, 0.12);
    let sway = 0.012 * (2.2 * t).sin();
    let (pink, ink) = ((255, 112, 190), (190, 52, 130));
    let tip = (0.03 + sway, -0.33);
    k.shape(pm, polygon(&[(-0.145, 0.0), (0.145, 0.0), tip]), pink, ink, 1.5, ts);
    let mut stripes = PathBuilder::new();
    for (y, hw) in [(-0.07, 0.085), (-0.15, 0.055), (-0.23, 0.028)] {
        stripes.move_to(-hw + 0.03 * (-y / 0.33), y);
        stripes.line_to(hw + 0.03 * (-y / 0.33), y + 0.03);
    }
    k.line(pm, stripes, c((255, 226, 96)), 2.2, ts);
    for (x, y, col) in [(-0.07, -0.02, (96, 196, 255)), (0.06, -0.03, (255, 226, 96)), (0.0, -0.12, (96, 196, 255)), (0.045, -0.18, (255, 255, 255))] {
        k.shape(pm, shape::ellipse_at(x, y, 0.012, 0.012), col, col, 0.0, ts);
    }
    k.shape(pm, rounded_rect(&crate::geom::RectF::new(-0.15, -0.012, 0.15, 0.028), 0.015), (255, 226, 96), (200, 150, 30), 1.2, ts);
    k.shape(pm, shape::ellipse_at(tip.0, tip.1, 0.034, 0.034), (255, 226, 96), (200, 150, 30), 1.3, ts);
    if let Some(p) = shape::ellipse_at(tip.0 - 0.01, tip.1 - 0.011, 0.01, 0.007) {
        fill(pm, &p, ca(WHITE, 0.8), ts);
    }
}

fn heart_band(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.ts;
    let mut band = PathBuilder::new();
    band.move_to(-0.14, 0.14);
    band.quad_to(0.0, -0.12, 0.14, 0.14);
    k.line(pm, band, c((196, 52, 100)), 5.0, ts);
    let mut band = PathBuilder::new();
    band.move_to(-0.14, 0.14);
    band.quad_to(0.0, -0.12, 0.14, 0.14);
    k.line(pm, band, c((255, 120, 164)), 3.0, ts);
    for (side, phase) in [(-1.0f32, 0.0f32), (1.0, 1.4)] {
        let bob = 0.012 * (3.0 * t + phase).sin();
        let (bx, by) = (side * 0.08, 0.02);
        let (hx, hy) = (side * 0.13 + bob, -0.15);
        let mut stem = PathBuilder::new();
        stem.move_to(bx, by);
        stem.quad_to(side * 0.12, -0.06, hx, hy + 0.03);
        k.line(pm, stem, c((196, 52, 100)), 1.6, ts);
        k.shape(pm, shape::heart(hx, hy, 0.062), (255, 80, 122), (176, 28, 74), 1.4, ts);
        if let Some(p) = shape::ellipse_at(hx - 0.027, hy - 0.025, 0.014, 0.01) {
            fill(pm, &p, ca(WHITE, 0.85), ts);
        }
    }
}

fn boba_cup(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.04, 0.05 * (1.5 * t).sin());
    let (milk, tea, ink) = ((250, 226, 196), (206, 150, 100), (122, 78, 44));
    let mut straw = PathBuilder::new();
    straw.move_to(0.025, -0.15);
    straw.line_to(0.075, -0.335);
    k.line(pm, straw, c((196, 40, 60)), 4.2, ts);
    let mut straw = PathBuilder::new();
    straw.move_to(0.025, -0.15);
    straw.line_to(0.075, -0.335);
    k.line(pm, straw, c((255, 100, 120)), 2.4, ts);
    let cup = polygon(&[(-0.135, -0.15), (0.135, -0.15), (0.1, 0.075), (-0.1, 0.075)]);
    k.shape(pm, cup, milk, ink, 1.6, ts);
    k.shape(pm, polygon(&[(-0.122, -0.04), (0.122, -0.04), (0.1, 0.075), (-0.1, 0.075)]), tea, tea, 0.0, ts);
    for (x, y) in [(-0.06, 0.05), (-0.02, 0.055), (0.025, 0.05), (0.065, 0.052), (-0.04, 0.025), (0.01, 0.03), (0.05, 0.027)] {
        k.shape(pm, shape::ellipse_at(x, y, 0.017, 0.017), (60, 36, 28), (30, 18, 14), 0.8, ts);
    }
    k.shape(pm, shape::ellipse_at(0.0, -0.15, 0.145, 0.032), (252, 244, 232), ink, 1.5, ts);
    k.shape(pm, rounded_rect(&crate::geom::RectF::new(-0.075, -0.11, 0.075, -0.07), 0.012), (255, 255, 255), (230, 210, 180), 1.0, ts);
    k.shape(pm, shape::heart(0.0, -0.09, 0.022), (255, 100, 130), (255, 100, 130), 0.0, ts);
    let mut shine = PathBuilder::new();
    shine.move_to(-0.105, -0.12);
    shine.line_to(-0.085, 0.04);
    k.line(pm, shine, ca(WHITE, 0.7), 2.0, ts);
}

fn halo(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, -0.2 + 0.012 * (2.0 * t).sin(), 0.06 * (1.1 * t).sin());
    let ring = shape::ellipse_at(0.0, 0.0, 0.17, 0.05);
    if let Some(p) = &ring {
        stroke(pm, p, ca((255, 236, 140), 0.35), 9.0 * k.lw, ts);
        stroke(pm, p, c((226, 160, 24)), 5.0 * k.lw, ts);
        stroke(pm, p, c((255, 214, 64)), 3.2 * k.lw, ts);
    }
    let mut glint = PathBuilder::new();
    shape::arc(&mut glint, 0.0, 0.0, 0.17, 0.05, PI * 1.1, PI * 1.45);
    k.line(pm, glint, ca((255, 252, 220), 0.9), 1.6, ts);
    let tw = (2.6 * t).sin().max(0.0);
    if tw > 0.05 {
        k.shape(pm, shape::sparkle(0.15, -0.035, 0.032 * tw), (255, 250, 205), (255, 250, 205), 0.0, ts);
    }
}

fn headphones(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.ts;
    let beat = 1.0 + 0.05 * (6.0 * t).sin().max(0.0);
    let arc = || {
        let mut b = PathBuilder::new();
        b.move_to(-0.15, 0.09);
        b.cubic_to(-0.15, -0.2, 0.15, -0.2, 0.15, 0.09);
        b
    };
    k.line(pm, arc(), c((26, 30, 44)), 6.0, ts);
    k.line(pm, arc(), c((72, 80, 106)), 3.8, ts);
    let mut shine = PathBuilder::new();
    shine.move_to(-0.13, -0.05);
    shine.quad_to(-0.07, -0.11, -0.02, -0.115);
    k.line(pm, shine, ca(WHITE, 0.45), 1.6, ts);
    for side in [-1.0f32, 1.0] {
        let cup = ts.pre_translate(side * 0.15, 0.085).pre_scale(beat, beat);
        k.shape(pm, shape::ellipse_at(0.0, 0.0, 0.05, 0.068), (62, 70, 96), (26, 30, 44), 1.6, cup);
        k.shape(pm, shape::ellipse_at(side * 0.012, 0.0, 0.03, 0.046), (236, 84, 96), (160, 40, 56), 1.0, cup);
        if let Some(p) = shape::ellipse_at(-0.015, -0.03, 0.012, 0.018) {
            fill(pm, &p, ca(WHITE, 0.6), cup);
        }
    }
}

fn cap(pm: &mut PixmapMut<'_>, k: &Kit) {
    let ts = k.at(0.0, 0.0, -0.1);
    let (blue, ink) = ((66, 134, 230), (28, 76, 160));
    let mut dome = PathBuilder::new();
    dome.move_to(-0.16, 0.07);
    dome.cubic_to(-0.17, -0.17, 0.17, -0.17, 0.16, 0.07);
    dome.close();
    k.shape(pm, dome.finish(), blue, ink, 1.6, ts);
    let mut seams = PathBuilder::new();
    seams.move_to(0.0, -0.132);
    seams.quad_to(-0.05, -0.04, -0.04, 0.07);
    seams.move_to(0.0, -0.132);
    seams.quad_to(0.06, -0.04, 0.06, 0.07);
    k.line(pm, seams, ca((28, 76, 160), 0.7), 1.2, ts);
    k.shape(pm, shape::ellipse_at(0.0, -0.135, 0.016, 0.016), (40, 96, 190), ink, 1.0, ts);
    let brim = polygon(&[(0.07, 0.05), (0.31, 0.065), (0.32, 0.098), (0.07, 0.092)]);
    k.shape(pm, brim, (40, 100, 200), ink, 1.5, ts);
    k.shape(pm, rounded_rect(&crate::geom::RectF::new(-0.165, 0.045, 0.16, 0.088), 0.02), (40, 100, 200), ink, 1.4, ts);
    k.shape(pm, shape::star(-0.0, -0.03, 0.045, 0.02, 0.0, 5), (255, 206, 64), (180, 118, 18), 1.0, ts);
    let mut shine = PathBuilder::new();
    shine.move_to(-0.12, -0.02);
    shine.quad_to(-0.1, -0.08, -0.06, -0.105);
    k.line(pm, shine, ca(WHITE, 0.55), 1.8, ts);
}

fn flower_crown(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.0, 0.03 * (1.1 * t).sin());
    let along = |u: f32| (0.16 * u, 0.08 - 0.19 * (1.0 - u * u));
    let mut vine = PathBuilder::new();
    vine.move_to(-0.16, 0.08);
    vine.quad_to(0.0, -0.3, 0.16, 0.08);
    k.line(pm, vine, c((60, 140, 60)), 3.2, ts);
    let petals: [(Rgb, Rgb); 5] = [
        ((255, 150, 190), (214, 84, 132)),
        ((255, 255, 255), (206, 190, 214)),
        ((255, 214, 84), (214, 150, 30)),
        ((190, 160, 255), (120, 88, 206)),
        ((255, 176, 138), (214, 108, 72)),
    ];
    for (i, (u, (petal, rim))) in [-1.0f32, -0.5, 0.0, 0.5, 1.0].into_iter().zip(petals).enumerate() {
        let (x, y) = along(u);
        let leaf = ts.pre_translate(x, y).pre_rotate(if u < 0.0 { -50.0 } else { 50.0 });
        k.shape(pm, shape::ellipse_at(0.0, 0.035, 0.016, 0.033), (112, 196, 100), (60, 140, 60), 1.0, leaf);
        let bloom = ts.pre_translate(x, y).pre_scale(1.0 + 0.1 * (2.0 * t + i as f32).sin().max(0.0), 1.0 + 0.1 * (2.0 * t + i as f32).sin().max(0.0));
        for j in 0..5 {
            let petal_ts = bloom.pre_rotate(j as f32 * 72.0);
            k.shape(pm, shape::ellipse_at(0.0, -0.028, 0.02, 0.028), petal, rim, 1.0, petal_ts);
        }
        k.shape(pm, shape::ellipse_at(0.0, 0.0, 0.016, 0.016), (255, 206, 60), (214, 140, 30), 0.9, bloom);
    }
}

fn sway(t: f32, rate: f32, phase: f32) -> f32 {
    (rate * t + phase).sin()
}

fn straw_hat(pm: &mut PixmapMut<'_>, k: &Kit) {
    let ts = k.at(0.0, 0.0, -0.05);
    let (straw, ink) = ((238, 204, 124), (160, 120, 52));
    let mut dome = PathBuilder::new();
    dome.move_to(-0.17, 0.035);
    dome.cubic_to(-0.19, -0.24, 0.19, -0.24, 0.17, 0.035);
    dome.close();
    k.shape(pm, shape::ellipse_at(0.0, 0.04, 0.34, 0.062), (228, 190, 108), ink, 1.5, ts);
    k.shape(pm, dome.finish(), straw, ink, 1.5, ts);
    k.shape(pm, rounded_rect(&crate::geom::RectF::new(-0.175, -0.03, 0.175, 0.03), 0.01), (222, 72, 64), (150, 36, 40), 1.2, ts);
    let mut weave = PathBuilder::new();
    for y in [-0.1, -0.15] {
        weave.move_to(-0.1, y);
        weave.quad_to(0.0, y - 0.03, 0.1, y);
    }
    k.line(pm, weave, ca(ink, 0.6), 1.0, ts);
}

fn beret(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.04, -0.045, -0.18 + 0.01 * sway(t, 1.4, 0.0));
    let (wool, ink) = ((196, 52, 78), (120, 24, 46));
    k.shape(pm, shape::ellipse_at(0.0, 0.0, 0.21, 0.085), wool, ink, 1.6, ts);
    k.shape(pm, shape::ellipse_at(0.0, 0.035, 0.17, 0.04), (170, 40, 66), (170, 40, 66), 0.0, ts);
    k.shape(pm, rounded_rect(&crate::geom::RectF::new(-0.012, -0.12, 0.012, -0.065), 0.008), (150, 34, 58), ink, 1.2, ts);
    if let Some(p) = shape::ellipse_at(-0.08, -0.03, 0.05, 0.016) {
        fill(pm, &p, ca(WHITE, 0.4), ts.pre_rotate(-12.0));
    }
}

fn wizard_hat(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.0, 0.03 * sway(t, 1.2, 0.0));
    let (felt, ink) = ((100, 74, 176), (56, 36, 116));
    let mut cone = PathBuilder::new();
    cone.move_to(-0.19, 0.05);
    cone.cubic_to(-0.12, -0.08, -0.02, -0.22, 0.1, -0.33);
    cone.cubic_to(0.1, -0.22, 0.17, -0.1, 0.19, 0.05);
    cone.close();
    k.shape(pm, shape::ellipse_at(0.0, 0.05, 0.27, 0.05), (84, 58, 156), ink, 1.5, ts);
    k.shape(pm, cone.finish(), felt, ink, 1.5, ts);
    k.shape(pm, rounded_rect(&crate::geom::RectF::new(-0.2, 0.0, 0.2, 0.055), 0.01), (244, 196, 64), (170, 120, 20), 1.2, ts);
    k.shape(pm, shape::star(-0.03, -0.1, 0.045, 0.02, 0.0, 5), (255, 226, 110), (190, 140, 30), 1.0, ts);
    k.shape(pm, shape::star(0.08, -0.17, 0.03, 0.013, 0.3, 5), (255, 226, 110), (190, 140, 30), 0.9, ts);
    let tw = sway(t, 2.4, 0.0).max(0.0);
    if tw > 0.05 {
        k.shape(pm, shape::sparkle(0.13, -0.3, 0.03 * tw), (255, 252, 214), (255, 252, 214), 0.0, ts);
    }
}

fn chef_hat(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.0, 0.02 * sway(t, 1.1, 0.0));
    let (white, ink) = ((252, 252, 254), (190, 196, 210));
    for (x, y, r) in [(-0.1, -0.15, 0.09), (0.1, -0.15, 0.09), (0.0, -0.23, 0.1)] {
        k.shape(pm, shape::ellipse_at(x, y, r, r), white, ink, 1.4, ts);
    }
    k.shape(pm, rounded_rect(&crate::geom::RectF::new(-0.15, -0.12, 0.15, 0.065), 0.02), white, ink, 1.4, ts);
    let mut pleats = PathBuilder::new();
    for x in [-0.07, 0.0, 0.07] {
        pleats.move_to(x, -0.1);
        pleats.line_to(x, 0.05);
    }
    k.line(pm, pleats, ca(ink, 0.8), 1.1, ts);
}

fn bunny_ears(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    for (side, phase) in [(-1.0f32, 0.0f32), (1.0, 1.7)] {
        let ts = k.at(side * 0.1, 0.03, side * (0.2 + 0.05 * sway(t, 1.8, phase)));
        k.shape(pm, shape::ellipse_at(0.0, -0.16, 0.055, 0.155), (252, 250, 252), (178, 170, 190), 1.5, ts);
        k.shape(pm, shape::ellipse_at(0.0, -0.15, 0.028, 0.11), (255, 178, 198), (255, 178, 198), 0.0, ts);
    }
}

fn cat_ears(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    for (side, phase) in [(-1.0f32, 0.0f32), (1.0, 2.2)] {
        let ts = k.at(side * 0.12, 0.05, side * 0.08 * sway(t, 3.0, phase).max(0.6));
        k.shape(pm, polygon(&[(-0.075, 0.0), (0.0, -0.2), (0.075, 0.0)]), (82, 78, 96), (40, 38, 52), 1.5, ts);
        k.shape(pm, polygon(&[(-0.04, -0.005), (0.0, -0.13), (0.04, -0.005)]), (255, 168, 188), (255, 168, 188), 0.0, ts);
    }
    let mut band = PathBuilder::new();
    band.move_to(-0.15, 0.05);
    band.quad_to(0.0, 0.0, 0.15, 0.05);
    k.line(pm, band, c((60, 56, 74)), 3.0, k.ts);
}

fn sprout(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.03, 0.12 * sway(t, 1.6, 0.0));
    let mut stem = PathBuilder::new();
    stem.move_to(0.0, 0.0);
    stem.quad_to(-0.02, -0.1, 0.0, -0.17);
    k.line(pm, stem, c((70, 150, 70)), 3.2, ts);
    for (side, grow) in [(-1.0f32, 0.9f32), (1.0, 1.1)] {
        let leaf = ts.pre_translate(0.0, -0.16).pre_rotate(side * 58.0 + 6.0 * sway(t, 2.0, side));
        k.shape(pm, shape::leaf(0.075 * grow, 0.5).and_then(|p| p.transform(Transform::from_translate(0.0, -0.07))), (116, 204, 100), (56, 130, 60), 1.3, leaf);
    }
}

fn tiara(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.0, 0.0);
    let (silver, ink) = ((226, 232, 246), (130, 140, 172));
    k.shape(pm, polygon(&[(-0.15, 0.065), (-0.15, 0.0), (-0.1, -0.05), (-0.05, -0.0), (0.0, -0.12), (0.05, 0.0), (0.1, -0.05), (0.15, 0.0), (0.15, 0.065)]), silver, ink, 1.5, ts);
    for (x, y, r, col) in [(0.0, -0.045, 0.03, (255, 100, 150)), (-0.09, -0.005, 0.02, (110, 190, 250)), (0.09, -0.005, 0.02, (110, 190, 250))] {
        k.shape(pm, shape::ellipse_at(x, y, r, r), col, (120, 40, 80), 1.0, ts);
    }
    for x in [-0.1, 0.0, 0.1] {
        k.shape(pm, shape::ellipse_at(x, if x == 0.0 { -0.13 } else { -0.06 }, 0.014, 0.014), (255, 244, 200), ink, 0.8, ts);
    }
    let tw = sway(t, 2.2, 0.0).max(0.0);
    if tw > 0.05 {
        k.shape(pm, shape::sparkle(0.07, -0.1, 0.035 * tw), WHITE, WHITE, 0.0, ts);
    }
}

fn pirate_hat(pm: &mut PixmapMut<'_>, k: &Kit) {
    let ts = k.at(0.0, 0.0, -0.04);
    let (black, ink) = ((38, 36, 48), (14, 14, 20));
    let mut hat = PathBuilder::new();
    hat.move_to(-0.32, 0.03);
    hat.cubic_to(-0.26, -0.1, -0.12, -0.2, 0.0, -0.19);
    hat.cubic_to(0.12, -0.2, 0.26, -0.1, 0.32, 0.03);
    hat.cubic_to(0.2, 0.07, -0.2, 0.07, -0.32, 0.03);
    hat.close();
    k.shape(pm, hat.finish(), black, ink, 1.6, ts);
    let mut edge = PathBuilder::new();
    edge.move_to(-0.3, 0.025);
    edge.cubic_to(-0.2, 0.055, 0.2, 0.055, 0.3, 0.025);
    k.line(pm, edge, c((226, 188, 70)), 1.6, ts);
    k.shape(pm, shape::ellipse_at(0.0, -0.075, 0.04, 0.036), (246, 244, 238), (150, 146, 140), 1.0, ts);
    for x in [-0.014, 0.014] {
        if let Some(p) = shape::ellipse_at(x, -0.08, 0.009, 0.009) {
            fill(pm, &p, c((30, 30, 40)), ts);
        }
    }
    let mut bones = PathBuilder::new();
    bones.move_to(-0.06, -0.035);
    bones.line_to(0.06, 0.0);
    bones.move_to(0.06, -0.035);
    bones.line_to(-0.06, 0.0);
    k.line(pm, bones, c((246, 244, 238)), 1.6, ts);
}

fn beanie(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.0, -0.04);
    let (wool, ink) = ((64, 168, 170), (28, 100, 108));
    let mut dome = PathBuilder::new();
    dome.move_to(-0.18, 0.04);
    dome.cubic_to(-0.2, -0.26, 0.2, -0.26, 0.18, 0.04);
    dome.close();
    k.shape(pm, dome.finish(), wool, ink, 1.5, ts);
    let mut stripes = PathBuilder::new();
    for y in [-0.1, -0.16] {
        stripes.move_to(-0.1, y);
        stripes.quad_to(0.0, y - 0.04, 0.1, y);
    }
    k.line(pm, stripes, c((250, 226, 150)), 2.4, ts);
    k.shape(pm, rounded_rect(&crate::geom::RectF::new(-0.195, -0.03, 0.195, 0.075), 0.03), (46, 138, 144), ink, 1.5, ts);
    let mut ribs = PathBuilder::new();
    for i in 0..7 {
        let x = -0.15 + 0.05 * i as f32;
        ribs.move_to(x, -0.015);
        ribs.line_to(x, 0.06);
    }
    k.line(pm, ribs, ca(ink, 0.7), 1.0, ts);
    let bob = 0.008 * sway(t, 2.0, 0.0);
    k.shape(pm, shape::ellipse_at(0.0, -0.2 + bob, 0.055, 0.055), (252, 252, 254), (180, 186, 200), 1.3, ts);
}

fn round_glasses(pm: &mut PixmapMut<'_>, k: &Kit) {
    let ts = k.ts;
    let frame = (92, 62, 44);
    for cx in [-0.18, 0.18] {
        if let Some(p) = shape::ellipse_at(cx, 0.0, 0.135, 0.135) {
            fill(pm, &p, ca((200, 232, 255), 0.35), ts);
            stroke(pm, &p, c(frame), 2.6 * k.lw, ts);
        }
        let mut shine = PathBuilder::new();
        shine.move_to(cx - 0.08, -0.03);
        shine.quad_to(cx - 0.07, -0.08, cx - 0.03, -0.095);
        k.line(pm, shine, ca(WHITE, 0.8), 1.8, ts);
    }
    let mut parts = PathBuilder::new();
    parts.move_to(-0.045, -0.02);
    parts.quad_to(0.0, -0.06, 0.045, -0.02);
    parts.move_to(-0.315, -0.02);
    parts.line_to(-0.43, -0.04);
    parts.move_to(0.315, -0.02);
    parts.line_to(0.43, -0.04);
    k.line(pm, parts, c(frame), 2.4, ts);
}

fn heart_glasses(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.ts;
    let pulse = 1.0 + 0.04 * sway(t, 4.0, 0.0);
    for cx in [-0.19, 0.19] {
        let lens = ts.pre_translate(cx, 0.0).pre_scale(pulse, pulse);
        k.shape(pm, shape::heart(0.0, 0.0, 0.15), (255, 96, 140), (176, 28, 74), 1.8, lens);
        if let Some(p) = shape::ellipse_at(-0.06, -0.06, 0.03, 0.017) {
            fill(pm, &p, ca(WHITE, 0.85), lens);
        }
    }
    let mut parts = PathBuilder::new();
    parts.move_to(-0.06, -0.06);
    parts.quad_to(0.0, -0.1, 0.06, -0.06);
    parts.move_to(-0.335, -0.05);
    parts.line_to(-0.43, -0.07);
    parts.move_to(0.335, -0.05);
    parts.line_to(0.43, -0.07);
    k.line(pm, parts, c((176, 28, 74)), 2.2, ts);
}

fn moustache(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.1, 0.015 * sway(t, 1.5, 0.0));
    let ink = (40, 28, 24);
    let half = |side: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(0.0, -0.01);
        pb.cubic_to(side * 0.06, -0.05, side * 0.14, -0.03, side * 0.17, 0.02);
        pb.cubic_to(side * 0.2, 0.05, side * 0.23, 0.0, side * 0.2, -0.03);
        pb.cubic_to(side * 0.22, 0.07, side * 0.12, 0.07, side * 0.06, 0.035);
        pb.cubic_to(side * 0.03, 0.025, side * 0.01, 0.03, 0.0, 0.04);
        pb.close();
        pb.finish()
    };
    for side in [-1.0f32, 1.0] {
        k.shape(pm, half(side), (74, 52, 44), ink, 1.3, ts);
    }
}

fn star_glasses(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.ts;
    for (i, cx) in [-0.2f32, 0.2].into_iter().enumerate() {
        let lens = ts.pre_translate(cx, 0.0).pre_rotate(6.0 * sway(t, 1.3, i as f32));
        k.shape(pm, shape::star(0.0, 0.01, 0.17, 0.085, 0.0, 5), (255, 206, 64), (180, 110, 20), 1.8, lens);
        k.shape(pm, shape::star(0.0, 0.01, 0.1, 0.05, 0.0, 5), (255, 150, 190), (255, 150, 190), 0.0, lens);
    }
    let mut parts = PathBuilder::new();
    parts.move_to(-0.06, -0.03);
    parts.quad_to(0.0, -0.07, 0.06, -0.03);
    parts.move_to(-0.36, -0.04);
    parts.line_to(-0.44, -0.06);
    parts.move_to(0.36, -0.04);
    parts.line_to(0.44, -0.06);
    k.line(pm, parts, c((180, 110, 20)), 2.2, ts);
}

fn bow_tie(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.07, 0.04 * sway(t, 1.3, 0.0));
    let (blue, ink) = ((60, 100, 200), (28, 52, 120));
    for side in [-1.0f32, 1.0] {
        k.shape(pm, polygon(&[(side * 0.02, 0.0), (side * 0.17, -0.065), (side * 0.17, 0.065)]), blue, ink, 1.5, ts);
        for (x, y) in [(0.085, -0.02), (0.11, 0.02), (0.14, -0.005)] {
            if let Some(p) = shape::ellipse_at(side * x, y, 0.009, 0.009) {
                fill(pm, &p, ca(WHITE, 0.85), ts);
            }
        }
    }
    k.shape(pm, rounded_rect(&crate::geom::RectF::new(-0.032, -0.036, 0.032, 0.036), 0.016), (80, 124, 224), ink, 1.4, ts);
}

fn bell(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.ts;
    let mut collar = PathBuilder::new();
    collar.move_to(-0.42, -0.04);
    collar.quad_to(0.0, 0.1, 0.42, -0.04);
    k.line(pm, collar, c((140, 24, 36)), 6.0, ts);
    let mut collar = PathBuilder::new();
    collar.move_to(-0.42, -0.04);
    collar.quad_to(0.0, 0.1, 0.42, -0.04);
    k.line(pm, collar, c((224, 52, 66)), 3.6, ts);
    let ring = k.at(0.0, 0.13, 0.12 * sway(t, 3.2, 0.0));
    k.shape(pm, shape::ellipse_at(0.0, 0.05, 0.07, 0.07), (255, 208, 70), (170, 118, 16), 1.5, ring);
    let mut slit = PathBuilder::new();
    slit.move_to(-0.06, 0.07);
    slit.line_to(0.06, 0.07);
    k.line(pm, slit, c((150, 100, 14)), 1.4, ring);
    k.shape(pm, shape::ellipse_at(0.0, 0.095, 0.014, 0.014), (150, 100, 14), (150, 100, 14), 0.0, ring);
    if let Some(p) = shape::ellipse_at(-0.025, 0.025, 0.014, 0.022) {
        fill(pm, &p, ca(WHITE, 0.7), ring);
    }
}

fn medal(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.ts;
    k.shape(pm, polygon(&[(-0.14, -0.06), (-0.06, -0.06), (0.03, 0.12), (-0.04, 0.14)]), (224, 52, 66), (140, 24, 36), 1.3, ts);
    k.shape(pm, polygon(&[(0.14, -0.06), (0.06, -0.06), (-0.03, 0.12), (0.04, 0.14)]), (70, 120, 220), (36, 66, 140), 1.3, ts);
    let hang = k.at(0.0, 0.19, 0.06 * sway(t, 1.8, 0.0));
    k.shape(pm, shape::ellipse_at(0.0, 0.0, 0.1, 0.1), (255, 206, 60), (176, 116, 16), 1.6, hang);
    k.shape(pm, shape::ellipse_at(0.0, 0.0, 0.072, 0.072), (255, 230, 120), (214, 150, 30), 1.0, hang);
    k.shape(pm, shape::star(0.0, 0.0, 0.05, 0.022, 0.0, 5), (240, 170, 40), (176, 116, 16), 0.9, hang);
}

fn necklace_point(u: f32) -> (f32, f32) {
    (0.42 * u, 0.2 * (1.0 - u * u) - 0.015)
}

fn pearls(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.ts;
    let mut string = PathBuilder::new();
    let (x0, y0) = necklace_point(-1.0);
    string.move_to(x0, y0);
    string.quad_to(0.0, 0.39, -x0, y0);
    k.line(pm, string, ca((190, 170, 170), 0.9), 1.0, ts);
    for i in 0..11 {
        let u = -1.0 + 0.2 * i as f32;
        let (x, y) = necklace_point(u);
        let r = if i == 5 { 0.045 } else { 0.036 };
        k.shape(pm, shape::ellipse_at(x, y, r, r), (252, 246, 242), (190, 176, 182), 1.0, ts);
        if let Some(p) = shape::ellipse_at(x - r * 0.3, y - r * 0.3, r * 0.28, r * 0.2) {
            fill(pm, &p, c(WHITE), ts);
        }
    }
    let tw = sway(t, 2.0, 0.0).max(0.0);
    if tw > 0.05 {
        k.shape(pm, shape::sparkle(0.0, 0.17, 0.04 * tw), WHITE, WHITE, 0.0, ts);
    }
}

fn lei(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.ts;
    let mut vine = PathBuilder::new();
    let (x0, y0) = necklace_point(-1.0);
    vine.move_to(x0, y0);
    vine.quad_to(0.0, 0.39, -x0, y0);
    k.line(pm, vine, c((70, 150, 70)), 2.6, ts);
    let blooms: [(Rgb, Rgb); 4] = [((255, 120, 170), (200, 60, 110)), ((255, 170, 70), (200, 100, 20)), ((255, 230, 100), (200, 160, 30)), ((255, 255, 255), (190, 180, 200))];
    for i in 0..9 {
        let u = -1.0 + 0.25 * i as f32;
        let (x, y) = necklace_point(u);
        let (petal, rim) = blooms[i % 4];
        let bloom = ts.pre_translate(x, y).pre_rotate(20.0 * i as f32 + 5.0 * sway(t, 1.5, i as f32));
        for j in 0..5 {
            k.shape(pm, shape::ellipse_at(0.0, -0.032, 0.022, 0.03), petal, rim, 0.9, bloom.pre_rotate(72.0 * j as f32));
        }
        k.shape(pm, shape::ellipse_at(0.0, 0.0, 0.016, 0.016), (255, 214, 70), (200, 140, 30), 0.8, bloom);
    }
}

fn bracelet(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.0, -0.2);
    if let Some(p) = shape::ellipse_at(0.0, 0.0, 0.13, 0.065) {
        stroke(pm, &p, c((120, 70, 90)), 4.4 * k.lw, ts);
    }
    let beads = [(255, 120, 160), (255, 214, 80), (110, 200, 220), (160, 130, 230), (130, 210, 130), (255, 150, 90)];
    for i in 0..10 {
        let a = i as f32 * PI / 5.0 + 0.4 * sway(t, 0.8, 0.0);
        let (x, y) = (0.13 * a.cos(), 0.065 * a.sin());
        if y > -0.02 {
            k.shape(pm, shape::ellipse_at(x, y, 0.028, 0.028), beads[i % beads.len()], (90, 60, 70), 1.0, ts);
        }
    }
    if let Some(p) = shape::ellipse_at(0.0, 0.0, 0.13, 0.065) {
        stroke(pm, &p, c((255, 214, 80)), 1.2 * k.lw, ts);
    }
}

fn watch(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.0, -0.15);
    let strap = (66, 78, 110);
    k.shape(pm, rounded_rect(&crate::geom::RectF::new(-0.15, -0.035, 0.15, 0.05), 0.03), strap, (34, 42, 66), 1.4, ts);
    for x in [-0.11, 0.11] {
        k.shape(pm, shape::ellipse_at(x, 0.008, 0.008, 0.008), (180, 190, 214), (34, 42, 66), 0.6, ts);
    }
    k.shape(pm, shape::ellipse_at(0.0, 0.0, 0.085, 0.085), (230, 232, 240), (90, 96, 120), 1.8, ts);
    k.shape(pm, shape::ellipse_at(0.0, 0.0, 0.066, 0.066), (252, 252, 252), (200, 204, 216), 0.8, ts);
    let a = 0.9 * t;
    let mut hands = PathBuilder::new();
    hands.move_to(0.0, 0.0);
    hands.line_to(0.0, -0.045);
    hands.move_to(0.0, 0.0);
    hands.line_to(0.03 * a.cos(), 0.03 * a.sin());
    k.line(pm, hands, c((40, 44, 60)), 1.4, ts);
    if let Some(p) = shape::ellipse_at(0.092, -0.01, 0.012, 0.018) {
        fill(pm, &p, c((200, 168, 70)), ts);
    }
}

fn friendship_band(pm: &mut PixmapMut<'_>, k: &Kit, t: f32) {
    let ts = k.at(0.0, 0.0, -0.18);
    let cols = [(255, 120, 150), (255, 214, 80), (100, 196, 220)];
    for (j, col) in cols.into_iter().enumerate() {
        let shift = 0.012 * (j as f32 - 1.0);
        if let Some(p) = shape::ellipse_at(0.0, shift, 0.13, 0.06) {
            stroke(pm, &p, c((70, 50, 70)), 3.6 * k.lw, ts);
            stroke(pm, &p, c(col), 2.2 * k.lw, ts);
        }
    }
    let mut twist = PathBuilder::new();
    for i in 0..7 {
        let x = -0.12 + 0.04 * i as f32;
        twist.move_to(x, -0.045);
        twist.line_to(x + 0.025, 0.05);
    }
    k.line(pm, twist, ca(WHITE, 0.55), 1.0, ts);
    let tag = ts.pre_translate(0.1, 0.07).pre_rotate(10.0 * sway(t, 2.0, 0.0));
    k.shape(pm, shape::heart(0.0, 0.0, 0.05), (255, 96, 140), (176, 28, 74), 1.2, tag);
}

/// Where an accessory of `kind` is drawn relative to its slot anchor, in head-width units (for layout checks).
pub fn extent(kind: AccessoryKind) -> crate::geom::RectF {
    use crate::geom::RectF;
    match kind.slot() {
        Slot::Head => RectF::new(-0.36, -0.37, 0.36, 0.16),
        Slot::Face => RectF::new(-0.46, -0.2, 0.46, 0.2),
        Slot::Neck => RectF::new(-0.52, -0.08, 0.52, 0.3),
        Slot::Hand => RectF::new(-0.2, -0.16, 0.2, 0.16),
    }
}

/// Anchor of `kind`'s slot.
pub fn slot_anchor(kind: AccessoryKind, at: &BodyAnchors) -> PointF {
    match kind.slot() {
        Slot::Head => at.head_top,
        Slot::Face => at.eyes,
        Slot::Neck => at.neck,
        Slot::Hand => at.hand,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    #[test]
    fn wire_names_round_trip() {
        for a in AccessoryKind::EVERY {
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
        for kind in AccessoryKind::EVERY {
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
        let all: Vec<_> = AccessoryKind::EVERY.iter().map(|k| render(*k, 0.0)).collect();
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
            for kind in AccessoryKind::EVERY {
                draw(&mut pm.as_mut(), kind, &anchors(hw, 0.0), 1.0, 0.0);
            }
        }
        let mut nan = anchors(108.0, 0.0);
        nan.head_top = PointF::new(f32::NAN, 1.0);
        draw(&mut pm.as_mut(), AccessoryKind::Crown, &nan, f32::NAN, f32::NAN);
        assert!(pm.data().iter().all(|b| *b == 0));
    }

    #[test]
    #[ignore]
    fn accessory_sheet() {
        use crate::character::expression::{params, Expression};
        use crate::character::giot::GiotCharacter;
        use crate::character::{Character, DrawParams, Pose};
        let (cw, ch, cols) = (150u32, 170u32, 8u32);
        let mut sheet = Pixmap::new(cw * cols, ch * 5).unwrap();
        sheet.fill(Color::from_rgba8(236, 241, 245, 255));
        for (i, kind) in AccessoryKind::EVERY.iter().enumerate() {
            let (x, y) = ((i as u32 % cols) * cw, (i as u32 / cols) * ch);
            let feet = PointF::new(x as f32 + cw as f32 / 2.0, y as f32 + ch as f32 - 24.0);
            let p = DrawParams {
                pose: Pose::Stand,
                expr: params(Expression::Happy),
                t: 0.7,
                look: PointF::new(0.0, 0.0),
                blink: 0.0,
                squash: 1.0,
                rotation: 0.0,
                flip_x: false,
                plumpness: 1.0,
                accessories: &[],
                held: None,
                tint: None,
                dissolve: 0.0,
                scale: 1.0,
                talking: false,
                leaving: false,
                alive: crate::alive::AliveFrame::NEUTRAL,
            };
            GiotCharacter::new().draw(&mut sheet.as_mut(), feet, &p);
            let a = GiotCharacter::new().anchors(feet, &p);
            draw(&mut sheet.as_mut(), *kind, &a, 1.0, 0.7);
        }
        let _ = crate::render::save_png_sheet(&sheet, "accessories").unwrap();
    }
}
