//! Bé Hạt Mưa, Giọt's small rainy-season cousin: a bright raindrop under a leaf umbrella that sways and drips, ripples spreading at her feet.

use super::{anchors, draw_arms, draw_extras, draw_faded, draw_held, face_params, finite_or, fill_vertical, regions, segment, tone, AnchorSpec, ArmSpec, FaceSpec, Rig};
use crate::anim::clamp01;
use crate::character::face::{self, FaceGeom};
use crate::character::{BodyAnchors, Character, CharacterId, DrawParams, HitRegions};
use crate::geom::{PointF, RectF};
use crate::render;
use tiny_skia::{PathBuilder, PixmapMut};

const INK: [u8; 3] = [52, 104, 176];
const DROP_TOP: [u8; 3] = [176, 226, 255];
const DROP_BOTTOM: [u8; 3] = [92, 168, 240];
const RIPPLE: [u8; 3] = [90, 160, 230];
const LEAF: [u8; 3] = [104, 190, 112];
const LEAF_INK: [u8; 3] = [48, 120, 66];
const LEAF_VEIN: [u8; 3] = [168, 222, 164];
const STEM: [u8; 3] = [74, 150, 86];
const WHITE: [u8; 3] = [255, 255, 255];

const TIP: f32 = -76.0;
const BELLY_R: f32 = 28.0;
const STEM_TOP: (f32, f32) = (0.0, -82.0);
const LEAF_HALF_W: f32 = 31.0;
const RIPPLES: usize = 2;
const RIPPLE_Y: f32 = -4.5;

const FACE: FaceSpec = FaceSpec { center: (0.0, -34.0), eye_dx: 10.5, eye_r: 6.5, mouth_dy: 12.0, half_w: 12.0 };
const ARMS: ArmSpec = ArmSpec { shoulder: (25.0, -30.0), len: 13.0, raise: 4.0, face_x: 0.0, eye: (10.5, -34.0), cheek: (19.0, -24.0), front_y: -16.0, hand_r: 4.2 };
const ARM_W: f32 = 6.5;
const ANCHORS: AnchorSpec = AnchorSpec { head_top: (0.0, -91.0), neck: (0.0, -44.0), head_w: 52.0 };
const HEAD: RectF = RectF::new(-22.0, TIP, 22.0, -44.0);
const BODY: RectF = RectF::new(-28.0, -44.0, 28.0, 0.0);
const SEED: u32 = 0x4A1;

#[derive(Clone, Debug, Default)]
pub struct HatMua {}

impl HatMua {
    pub fn new() -> HatMua {
        HatMua {}
    }
}

fn face_geom(rig: &Rig, p: &DrawParams<'_>) -> FaceGeom {
    rig.face(&FACE, tone(INK, 1.0, p.expr.saturation), p.expr.turn)
}

#[cfg(test)]
pub(super) fn face_at(feet: PointF, p: &DrawParams<'_>) -> FaceGeom {
    face_geom(&Rig::new(feet, p, 0.0), p)
}

impl Character for HatMua {
    fn id(&self) -> CharacterId {
        CharacterId::HatMua
    }

    fn logical_size(&self) -> (f32, f32) {
        (66.0, 92.0)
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
    super::draw_ground_shadow(pm, feet, &rig, p, 27.0);
    let t = finite_or(p.t, 0.0);
    let arm_colors = (tone(DROP_BOTTOM, 1.0, p.expr.saturation), tone(INK, 1.0, p.expr.saturation));
    draw_ripples(pm, &rig, p, t);
    draw_arms(pm, &rig, &ARMS, false, ARM_W, arm_colors);
    draw_drop(pm, &rig, p);
    let face = face_geom(&rig, p);
    face::draw_face(pm, &face, &face_params(p), p.look, p.blink, p.t);
    draw_umbrella(pm, &rig, p, t);
    draw_arms(pm, &rig, &ARMS, true, ARM_W, arm_colors);
    if let Some(held) = p.held {
        draw_held(pm, &rig, held, ARMS.hand(rig.motion.right, 1.0), p);
    }
    draw_extras(pm, p, &anchors(&rig, &ANCHORS, &face, &ARMS), &face, None, SEED);
}

/// Rings widen and fade around her feet, one after the other.
fn draw_ripples(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>, t: f32) {
    for i in 0..RIPPLES {
        let k = (t * 0.45 + i as f32 / RIPPLES as f32).rem_euclid(1.0);
        if let Some(ring) = render::ellipse(0.0, RIPPLE_Y, 14.0 + 17.0 * k, 1.6 + 3.0 * k) {
            render::stroke(pm, &ring, tone(RIPPLE, 0.55 * (1.0 - k), p.expr.saturation), 1.4, rig.ts);
        }
    }
}

fn drop_outline() -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, TIP);
    pb.cubic_to(4.0, -62.0, BELLY_R, -50.0, BELLY_R, -BELLY_R);
    pb.cubic_to(BELLY_R, -12.5, 14.5, 0.0, 0.0, 0.0);
    pb.cubic_to(-14.5, 0.0, -BELLY_R, -12.5, -BELLY_R, -BELLY_R);
    pb.cubic_to(-BELLY_R, -50.0, -4.0, -62.0, 0.0, TIP);
    pb.close();
    pb.finish()
}

fn draw_drop(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let sat = p.expr.saturation;
    let gloss = p.expr.gloss.clamp(0.0, 1.0);
    let Some(body) = drop_outline() else { return };
    fill_vertical(pm, &body, rig.ts, (TIP, tone(DROP_TOP, 1.0, sat)), (0.0, tone(DROP_BOTTOM, 1.0, sat)));
    let mut pb = PathBuilder::new();
    pb.move_to(-18.0, -46.0);
    pb.quad_to(-23.0, -34.0, -20.0, -20.0);
    if let Some(shine) = pb.finish() {
        render::stroke(pm, &shine, tone(WHITE, 0.7 * gloss, 1.0), 3.4, rig.ts);
    }
    if let Some(dot) = render::circle(-15.0, -53.0, 1.9) {
        render::fill(pm, &dot, tone(WHITE, 0.7 * gloss, 1.0), rig.ts);
    }
    render::stroke(pm, &body, tone(INK, 1.0, sat), 2.4, rig.ts);
}

/// A leaf held over her head by a stem; it rocks, and now and then a drip rolls off its right edge.
fn draw_umbrella(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>, t: f32) {
    let sat = p.expr.saturation;
    let (sx, sy) = STEM_TOP;
    if let Some(stem) = segment((0.0, -70.0), (sx, sy)) {
        render::stroke(pm, &stem, tone(LEAF_INK, 1.0, sat), 4.2, rig.ts);
        render::stroke(pm, &stem, tone(STEM, 1.0, sat), 2.4, rig.ts);
    }
    let rock = 0.1 * (t * 1.6).sin();
    let ts = rig.ts.pre_translate(sx, sy).pre_rotate(rock.to_degrees());
    let mut pb = PathBuilder::new();
    pb.move_to(-LEAF_HALF_W, 2.0);
    pb.quad_to(0.0, -20.0, LEAF_HALF_W, 2.0);
    pb.quad_to(0.0, -4.0, -LEAF_HALF_W, 2.0);
    pb.close();
    if let Some(leaf) = pb.finish() {
        render::fill(pm, &leaf, tone(LEAF, 1.0, sat), ts);
        if let Some(vein) = segment((-LEAF_HALF_W + 5.0, 1.0), (LEAF_HALF_W - 5.0, 1.0)) {
            render::stroke(pm, &vein, tone(LEAF_VEIN, 1.0, sat), 1.2, ts);
        }
        render::stroke(pm, &leaf, tone(LEAF_INK, 1.0, sat), 2.0, ts);
    }
    let fall = (t * 0.8).rem_euclid(1.0);
    if let Some(drip) = render::ellipse(sx + LEAF_HALF_W - 6.0, sy + 3.0 + 28.0 * fall * fall, 1.5, 2.2) {
        render::fill(pm, &drip, tone(DROP_BOTTOM, 0.9 * (1.0 - fall), sat), rig.ts);
    }
}
