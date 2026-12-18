//! Trà Sữa, the sworn rival: chibi milk-tea cup with a domed lid, a slanted straw like a cowlick, tapioca pearls
//! rolling at the bottom, sunglasses.

use super::{anchors, draw_arms, draw_extras, draw_faded, draw_held, face_params, finite_or, regions, rounded_poly, tone, AnchorSpec, ArmSpec, FaceSpec, Rig};
use crate::anim::clamp01;
use crate::character::accessory::AccessoryKind;
use crate::character::expression::Eyes;
use crate::character::face::{self, FaceGeom};
use crate::character::{BodyAnchors, Character, CharacterId, DrawParams, HitRegions};
use crate::geom::{PointF, RectF};
use crate::render::{self, kit};
use tiny_skia::{GradientStop, LinearGradient, Paint, PathBuilder, PixmapMut, Point, SpreadMode, Transform};

const INK: [u8; 3] = [122, 74, 44];
const TEA: [u8; 3] = [232, 190, 140];
const TEA_DEEP: [u8; 3] = [212, 156, 104];
const FOAM: [u8; 3] = [249, 233, 210];
const PEARL: [u8; 3] = [74, 44, 32];
const PEARL_INK: [u8; 3] = [46, 26, 18];
const PEARL_LIT: [u8; 3] = [140, 96, 74];
const LID: [u8; 3] = [253, 251, 247];
const STRAW: [u8; 3] = [246, 142, 178];
const STRAW_INK: [u8; 3] = [176, 70, 112];
const SHADES: [u8; 3] = [36, 36, 52];
const SHADES_INK: [u8; 3] = [22, 22, 32];
const WHITE: [u8; 3] = [255, 255, 255];

const CUP_TOP: f32 = -72.0;
const CUP_BOTTOM_HW: f32 = 27.0;
const CUP_TOP_HW: f32 = 36.0;
const RIM: RectF = RectF::new(-40.0, -81.0, 40.0, -71.0);
const DOME_Y: f32 = -79.0;
const DOME_RX: f32 = 33.0;
const DOME_RY: f32 = 27.0;
const STRAW_BASE: (f32, f32) = (4.0, -88.0);
const STRAW_LEN: f32 = 48.0;
const PEARL_R: f32 = 5.3;
const PEARLS: [(f32, f32); 7] = [(-18.0, -8.0), (-6.0, -7.0), (6.0, -8.0), (18.0, -7.5), (-12.0, -16.5), (1.0, -16.0), (13.0, -17.0)];
/// Lens tops sit just under the eye centers so the eyes peek over the shades.
const SHADES_Y: f32 = -42.0;

const FACE: FaceSpec = FaceSpec { center: (0.0, -45.0), eye_dx: 13.5, eye_r: 7.0, mouth_dy: 16.0, half_w: 32.0 };
const ARMS: ArmSpec =
    ArmSpec { shoulder: (31.0, -30.0), len: 16.0, raise: 0.0, face_x: 0.0, eye: (13.5, -45.0), cheek: (24.0, -35.0), front_y: -21.0, hand_r: 4.3 };
const ARM_W: f32 = 8.5;
const ANCHORS: AnchorSpec = AnchorSpec { head_top: (0.0, DOME_Y - DOME_RY), neck: (0.0, -76.0), head_w: 70.0 };
const HEAD: RectF = RectF::new(-40.0, DOME_Y - DOME_RY, 40.0, -45.0);
const BODY: RectF = RectF::new(-36.0, -45.0, 36.0, 0.0);
const SEED: u32 = 0x7EA5;

#[derive(Clone, Debug, Default)]
pub struct TraSua {}

impl TraSua {
    pub fn new() -> TraSua {
        TraSua {}
    }
}

fn face_geom(rig: &Rig, p: &DrawParams<'_>) -> FaceGeom {
    rig.face(&FACE, tone(INK, 1.0, p.expr.saturation), p.expr.turn)
}

#[cfg(test)]
pub(super) fn face_at(feet: PointF, p: &DrawParams<'_>) -> FaceGeom {
    face_geom(&Rig::new(feet, p, 0.0), p)
}

fn cup_half_w(y: f32) -> f32 {
    CUP_BOTTOM_HW + (CUP_TOP_HW - CUP_BOTTOM_HW) * clamp01(y / CUP_TOP)
}

/// Pearls roll toward the low side of a tilted cup and hop when it hops, always staying inside the cup.
fn pearl_positions(t: f32, roll: f32, hop: f32) -> [(f32, f32); 7] {
    let (t, roll, hop) = (finite_or(t, 0.0), finite_or(roll, 0.0), finite_or(hop, 0.0));
    std::array::from_fn(|i| {
        let (bx, by) = PEARLS[i];
        let fi = i as f32;
        let x = bx + roll.clamp(-1.0, 1.0) * 9.0 + (t * 1.6 + fi * 1.9).sin() * 1.2;
        let y = by - (t * 2.3 + fi).sin().abs() * 0.6 - hop.clamp(0.0, 10.0) * 0.15;
        let lim = cup_half_w(y) - PEARL_R - 2.2;
        (x.clamp(-lim, lim), y)
    })
}

impl Character for TraSua {
    fn id(&self) -> CharacterId {
        CharacterId::TraSua
    }

    fn logical_size(&self) -> (f32, f32) {
        (84.0, 138.0)
    }

    fn logical_margin(&self) -> f32 {
        34.0
    }

    fn draw(&self, pm: &mut PixmapMut<'_>, feet: PointF, p: &DrawParams<'_>) {
        let reach = (self.logical_size().1 + self.logical_margin()) * finite_or(p.scale, 1.0);
        draw_faded(pm, feet, reach, 1.0 - clamp01(finite_or(p.dissolve, 0.0)), |pm, feet| paint(pm, feet, p));
    }

    fn hit_regions(&self, feet: PointF, p: &DrawParams<'_>) -> HitRegions {
        regions(&Rig::new(feet, p, 0.0), HEAD, BODY, &ARMS, p)
    }

    fn anchors(&self, feet: PointF, p: &DrawParams<'_>) -> BodyAnchors {
        let rig = Rig::new(feet, p, 0.0);
        anchors(&rig, &ANCHORS, &face_geom(&rig, p), &ARMS)
    }
}

fn paint(pm: &mut PixmapMut<'_>, feet: PointF, p: &DrawParams<'_>) {
    let rig = Rig::new(feet, p, 0.0);
    super::draw_ground_shadow(pm, feet, &rig, p, 34.0);
    let ink = tone(INK, 1.0, p.expr.saturation);
    let arm_colors = (tone(TEA, 1.0, p.expr.saturation), ink);
    draw_arms(pm, &rig, &ARMS, false, ARM_W, arm_colors);
    draw_straw(pm, &rig, p);
    draw_cup(pm, &rig, p);
    draw_lid(pm, &rig, p);
    let face = face_geom(&rig, p);
    face::draw_face(pm, &face, &face_params(p), p.look, p.blink, p.t);
    draw_shades(pm, &rig, p);
    draw_arms(pm, &rig, &ARMS, true, ARM_W, arm_colors);
    if let Some(held) = p.held {
        draw_held(pm, &rig, held, ARMS.hand(rig.motion.right, 1.0), p);
    }
    draw_extras(pm, p, &anchors(&rig, &ANCHORS, &face, &ARMS), &face, Some(AccessoryKind::Sunglasses), SEED);
}

/// Cowlick straw: bounces with time, swings back while running.
fn draw_straw(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let m = rig.motion;
    let a = 0.42 + (p.t * 2.1).sin() * 0.05 - m.lean * 0.6 + m.lift * 0.006;
    let (bx, by) = STRAW_BASE;
    let tip = (bx + a.sin() * STRAW_LEN, by - a.cos() * STRAW_LEN);
    let ca = a - 0.2;
    let ctrl = (bx + ca.sin() * STRAW_LEN * 0.6, by - ca.cos() * STRAW_LEN * 0.6);
    let curve = |dx: f32, dy: f32, from: f32| {
        let start = (bx + (ctrl.0 - bx) * from * 2.0, by + (ctrl.1 - by) * from * 2.0);
        let mut pb = PathBuilder::new();
        pb.move_to(start.0 + dx, start.1 + dy);
        pb.quad_to(ctrl.0 + dx, ctrl.1 + dy, tip.0 + dx, tip.1 + dy);
        pb.finish()
    };
    let sat = p.expr.saturation;
    if let Some(path) = curve(0.0, 0.0, 0.0) {
        render::stroke(pm, &path, tone(STRAW_INK, 1.0, sat), 10.6, rig.ts);
        render::stroke(pm, &path, tone(STRAW, 1.0, sat), 8.0, rig.ts);
    }
    let (nx, ny) = (-a.cos() * 2.0, -a.sin() * 2.0);
    if let Some(path) = curve(nx, ny, 0.3) {
        render::stroke(pm, &path, tone(WHITE, 0.55 * p.expr.gloss.clamp(0.0, 1.0), 1.0), 1.8, rig.ts);
    }
}

fn draw_cup(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let sat = p.expr.saturation;
    let c = |rgb: [u8; 3], a: f32| tone(rgb, a, sat);
    let Some(cup) = rounded_poly(&[(-CUP_BOTTOM_HW, 0.0), (CUP_BOTTOM_HW, 0.0), (CUP_TOP_HW, CUP_TOP), (-CUP_TOP_HW, CUP_TOP)], 8.0) else {
        return;
    };
    let stops = vec![
        GradientStop::new(0.0, c(FOAM, 1.0)),
        GradientStop::new(0.15, c(FOAM, 1.0)),
        GradientStop::new(0.21, c(TEA, 1.0)),
        GradientStop::new(1.0, c(TEA_DEEP, 1.0)),
    ];
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    match LinearGradient::new(Point::from_xy(0.0, CUP_TOP), Point::from_xy(0.0, 0.0), stops, SpreadMode::Pad, Transform::identity()) {
        Some(shader) => paint.shader = shader,
        None => paint.set_color(c(TEA, 1.0)),
    }
    pm.fill_path(&cup, &paint, tiny_skia::FillRule::Winding, rig.ts, None);
    let gloss = p.expr.gloss.clamp(0.0, 1.0);
    // Clear plastic: the lit side catches a sheen, the far side sinks into shade.
    let across = vec![
        GradientStop::new(0.0, kit::rgb(WHITE, 0.16 + 0.1 * gloss)),
        GradientStop::new(0.3, kit::rgb(WHITE, 0.0)),
        GradientStop::new(0.7, kit::rgb(kit::SHADOW_TINT, 0.0)),
        GradientStop::new(1.0, kit::rgb(kit::SHADOW_TINT, 0.2)),
    ];
    if let Some(shader) = LinearGradient::new(Point::from_xy(-CUP_TOP_HW, 0.0), Point::from_xy(CUP_TOP_HW, 0.0), across, SpreadMode::Pad, Transform::identity()) {
        kit::fill_with(pm, &cup, shader, rig.ts);
    }

    for (x, y) in pearl_positions(p.t, rig.roll(), rig.motion.lift) {
        if let Some(pearl) = render::circle(x, y, PEARL_R) {
            kit::fill_with(pm, &pearl, kit::sphere_shader(x, y, PEARL_R, c(PEARL_LIT, 1.0), c(PEARL, 1.0), c(PEARL_INK, 1.0)), rig.ts);
            render::stroke(pm, &pearl, c(PEARL_INK, 1.0), 1.0, rig.ts);
        }
        if let Some(shine) = render::circle(x - 1.9, y - 2.1, 1.3) {
            render::fill(pm, &shine, c(WHITE, 0.85), rig.ts);
        }
    }
    if let Some(stripe) = rounded_poly(&[(-30.0, -62.0), (-25.0, -62.0), (-19.5, -24.0), (-23.5, -24.0)], 2.5) {
        render::fill(pm, &stripe, c(WHITE, 0.4 * gloss), rig.ts);
    }
    if let Some(dot) = render::circle(-21.0, -18.5, 1.8) {
        render::fill(pm, &dot, c(WHITE, 0.4 * gloss), rig.ts);
    }
    render::stroke(pm, &cup, c(INK, 1.0), 2.4, rig.ts);
}

fn draw_lid(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let sat = p.expr.saturation;
    let c = |rgb: [u8; 3], a: f32| tone(rgb, a, sat);
    let ink = c(INK, 1.0);
    let k = 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(-DOME_RX, DOME_Y);
    pb.cubic_to(-DOME_RX, DOME_Y - k * DOME_RY, -k * DOME_RX, DOME_Y - DOME_RY, 0.0, DOME_Y - DOME_RY);
    pb.cubic_to(k * DOME_RX, DOME_Y - DOME_RY, DOME_RX, DOME_Y - k * DOME_RY, DOME_RX, DOME_Y);
    pb.close();
    if let Some(dome) = pb.finish() {
        render::fill(pm, &dome, c(LID, 0.8), rig.ts);
        render::stroke(pm, &dome, ink, 2.2, rig.ts);
    }
    let gloss = p.expr.gloss.clamp(0.0, 1.0);
    let arc = |th: f32| (DOME_RX * 0.7 * th.cos(), DOME_Y + DOME_RY * 0.7 * th.sin());
    let (a0, a1, am) = (arc(-2.75), arc(-1.95), arc(-2.35));
    let mut pb = PathBuilder::new();
    pb.move_to(a0.0, a0.1);
    pb.quad_to(2.0 * am.0 - (a0.0 + a1.0) * 0.5, 2.0 * am.1 - (a0.1 + a1.1) * 0.5, a1.0, a1.1);
    if let Some(shine) = pb.finish() {
        render::stroke(pm, &shine, c(WHITE, 0.95 * gloss), 3.2, rig.ts);
    }
    if let Some(rim) = render::rounded_rect(&RIM, 5.0) {
        render::fill(pm, &rim, c(LID, 0.97), rig.ts);
        render::stroke(pm, &rim, ink, 2.2, rig.ts);
    }
    if let Some(line) = super::segment((RIM.left + 6.0, RIM.top + 3.0), (RIM.right - 14.0, RIM.top + 3.0)) {
        render::stroke(pm, &line, c(WHITE, 0.9 * gloss), 1.6, rig.ts);
    }
}

/// Worn low so the eyes peek over the rims; they slip crooked when Trà Sữa panics.
fn draw_shades(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let flustered = matches!(p.expr.eyes, Eyes::Wide | Eyes::Swirl) || p.expr.tremble > 0.0;
    let (tilt, drop) = if flustered { (11.0, 2.5) } else { (0.0, 0.0) };
    let turn = p.expr.turn.clamp(0.0, 0.5);
    let ts = rig
        .ts
        .pre_translate(FACE.center.0 - turn * FACE.half_w * 0.8, SHADES_Y + drop)
        .pre_rotate(tilt)
        .pre_scale(1.0 - turn * 0.7, 1.0);
    let ink = tone(SHADES_INK, 1.0, 1.0);
    let glint = tone(WHITE, 0.8, 1.0);
    for side in [-1.0f32, 1.0] {
        let cx = side * FACE.eye_dx;
        if let Some(temple) = super::segment((cx + side * 9.0, 0.0), (side * 32.5, -1.5)) {
            render::stroke(pm, &temple, ink, 1.8, ts);
        }
        if let Some(lens) = rounded_poly(&[(cx - 9.8, 0.0), (cx + 9.8, 0.0), (cx + 8.2, 9.0), (cx - 8.2, 9.0)], 4.2) {
            render::fill(pm, &lens, tone(SHADES, 0.95, 1.0), ts);
            render::stroke(pm, &lens, ink, 1.6, ts);
        }
        if let Some(shine) = super::segment((cx - 5.5, 6.0), (cx - 1.5, 2.0)) {
            render::stroke(pm, &shine, glint, 1.6, ts);
        }
    }
    let mut pb = PathBuilder::new();
    pb.move_to(-FACE.eye_dx + 9.0, 1.2);
    pb.quad_to(0.0, -1.8, FACE.eye_dx - 9.0, 1.2);
    if let Some(bridge) = pb.finish() {
        render::stroke(pm, &bridge, ink, 2.0, ts);
    }
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::*;
    use crate::character::Pose;

    #[test]
    fn pearls_stay_inside_the_cup_whatever_the_tilt() {
        for i in 0..40 {
            let t = i as f32 * 0.37;
            for roll in [-1.0, -0.4, 0.0, 0.6, 1.0, 5.0] {
                for (x, y) in pearl_positions(t, roll, 8.0) {
                    assert!(x.abs() + PEARL_R <= cup_half_w(y) - 2.0, "pearl at {x},{y} leaves the cup");
                    assert!(y + PEARL_R < 0.0 && y > CUP_TOP * 0.5, "pearls stay at the bottom");
                }
            }
        }
    }

    #[test]
    fn pearls_roll_to_the_low_side() {
        let mean = |roll: f32| pearl_positions(0.0, roll, 0.0).iter().map(|p| p.0).sum::<f32>() / 7.0;
        assert!(mean(0.6) > mean(0.0) + 2.0 && mean(-0.6) < mean(0.0) - 2.0);
        let feet = PointF::new(100.0, 200.0);
        let mut p = params(Pose::Stand, 1.0);
        p.rotation = 0.4;
        assert!(Rig::new(feet, &p, 0.0).roll() > 0.3, "clockwise tilt lowers local +x");
        p.flip_x = true;
        assert!(Rig::new(feet, &p, 0.0).roll() < -0.3, "mirrored body rolls the other way in local space");
    }

    #[test]
    fn straw_sticks_up_above_the_dome_like_a_cowlick() {
        let t = TraSua::new();
        let p = params(Pose::Stand, 1.0);
        let feet = PointF::new(100.0, 200.0);
        let pm = render(&t, &p, (200, 220), feet);
        let dome_top = feet.y + DOME_Y - DOME_RY;
        let straw_px = (0..200).filter(|&x| alpha_at(&pm, PointF::new(x as f32, dome_top - 12.0)) > 128).collect::<Vec<_>>();
        assert!(!straw_px.is_empty(), "straw visible above the dome");
        assert!(straw_px.iter().all(|&x| x as f32 > feet.x + 4.0), "straw leans to one side: {straw_px:?}");
        let a = t.anchors(feet, &p);
        assert!((a.head_top.y - dome_top).abs() < 0.5, "bubble targets the dome, not the straw tip");
    }

    #[test]
    fn panic_knocks_the_shades_crooked() {
        let t = TraSua::new();
        let feet = PointF::new(100.0, 200.0);
        let calm = params(Pose::Stand, 2.0);
        let mut scared = calm;
        scared.expr.eyes = Eyes::Wide;
        let (a, b) = (render(&t, &calm, (200, 300), feet), render(&t, &scared, (200, 300), feet));
        assert_ne!(a.data(), b.data());
    }

    #[test]
    fn worn_sunglasses_are_not_drawn_a_second_time() {
        let t = TraSua::new();
        let feet = PointF::new(100.0, 200.0);
        let plain = params(Pose::Wave { phase: 0.2 }, 1.5);
        let mut worn = plain;
        worn.accessories = &[AccessoryKind::Sunglasses];
        assert_eq!(render(&t, &plain, (200, 300), feet).data(), render(&t, &worn, (200, 300), feet).data());
    }
}
