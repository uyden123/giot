//! Bình Giữ Nhiệt: the stern boss of the bottle gang, a brushed-steel thermos with a navy cap, a loop handle, a teal band and a steady plume of steam.
//! Steam keeps rising whatever the mood; the knitted brows come from the default `Determined` face.

use super::{anchors, draw_arms, draw_extras, draw_faded, draw_held, face_params, finite_or, fill_vertical, regions, rounded_poly, segment, tone, AnchorSpec, ArmSpec, FaceSpec, Rig};
use crate::anim::clamp01;
use crate::character::face::{self, FaceGeom};
use crate::character::{BodyAnchors, Character, CharacterId, DrawParams, HitRegions};
use crate::geom::{PointF, RectF};
use crate::render;
use tiny_skia::{PathBuilder, PixmapMut};

const INK: [u8; 3] = [64, 78, 104];
const STEEL_TOP: [u8; 3] = [226, 232, 240];
const STEEL_BOTTOM: [u8; 3] = [168, 182, 202];
const CAP: [u8; 3] = [58, 74, 112];
const CAP_LIGHT: [u8; 3] = [98, 116, 156];
const BAND: [u8; 3] = [64, 156, 166];
const RUBBER: [u8; 3] = [78, 90, 112];
const STEAM: [u8; 3] = [244, 248, 253];
const WHITE: [u8; 3] = [255, 255, 255];

const HALF_W: f32 = 28.0;
const BODY_TOP: f32 = -98.0;
const CAP_TOP: f32 = -114.0;
const STEAM_BASE: f32 = -116.0;
const STEAM_RISE: f32 = 18.0;
const STEAM_PUFFS: usize = 4;
const HANDLE_X: f32 = 35.0;

const FACE: FaceSpec = FaceSpec { center: (0.0, -76.0), eye_dx: 12.0, eye_r: 5.5, mouth_dy: 14.0, half_w: 14.0 };
const ARMS: ArmSpec = ArmSpec { shoulder: (28.0, -56.0), len: 15.0, raise: 3.0, face_x: 0.0, eye: (12.0, -76.0), cheek: (22.0, -66.0), front_y: -50.0, hand_r: 4.5 };
const ARM_W: f32 = 7.5;
const ANCHORS: AnchorSpec = AnchorSpec { head_top: (0.0, CAP_TOP), neck: (0.0, BODY_TOP), head_w: 56.0 };
const HEAD: RectF = RectF::new(-28.0, CAP_TOP, 28.0, -66.0);
const BODY: RectF = RectF::new(-28.0, -66.0, 28.0, 0.0);
const SEED: u32 = 0xB1_4F;

#[derive(Clone, Debug, Default)]
pub struct BinhGiuNhiet {}

impl BinhGiuNhiet {
    pub fn new() -> BinhGiuNhiet {
        BinhGiuNhiet {}
    }
}

fn face_geom(rig: &Rig, p: &DrawParams<'_>) -> FaceGeom {
    rig.face(&FACE, tone(INK, 1.0, p.expr.saturation), p.expr.turn)
}

#[cfg(test)]
pub(super) fn face_at(feet: PointF, p: &DrawParams<'_>) -> FaceGeom {
    face_geom(&Rig::new(feet, p, 0.0), p)
}

impl Character for BinhGiuNhiet {
    fn id(&self) -> CharacterId {
        CharacterId::BinhGiuNhiet
    }

    fn logical_size(&self) -> (f32, f32) {
        (78.0, 136.0)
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
    super::draw_ground_shadow(pm, feet, &rig, p, 32.0);
    let t = finite_or(p.t, 0.0);
    let sat = p.expr.saturation;
    let arm_colors = (tone(STEEL_BOTTOM, 1.0, sat), tone(INK, 1.0, sat));
    draw_steam(pm, &rig, p, t);
    draw_handle(pm, &rig, p);
    draw_arms(pm, &rig, &ARMS, false, ARM_W, arm_colors);
    draw_flask(pm, &rig, p);
    draw_cap(pm, &rig, p);
    let face = face_geom(&rig, p);
    face::draw_face(pm, &face, &face_params(p), p.look, p.blink, p.t);
    draw_arms(pm, &rig, &ARMS, true, ARM_W, arm_colors);
    if let Some(held) = p.held {
        draw_held(pm, &rig, held, ARMS.hand(rig.motion.right, 1.0), p);
    }
    draw_extras(pm, p, &anchors(&rig, &ANCHORS, &face, &ARMS), &face, None, SEED);
}

/// Puffs climb out of the cap, swell, drift right and thin out; they stay in the band above the cap.
fn draw_steam(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>, t: f32) {
    for i in 0..STEAM_PUFFS {
        let k = (t * 0.4 + i as f32 / STEAM_PUFFS as f32).rem_euclid(1.0);
        let fade = (k * std::f32::consts::PI).sin();
        let x = (t * 1.7 + i as f32 * 2.1).sin() * 5.0 + k * 3.0 - 2.0;
        let r = 2.5 + 1.5 * fade;
        if let Some(puff) = render::circle(x, STEAM_BASE - STEAM_RISE * k, r) {
            render::fill(pm, &puff, tone(STEAM, 0.8 * fade, p.expr.saturation), rig.ts);
        }
    }
}

fn draw_handle(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let sat = p.expr.saturation;
    let mut pb = PathBuilder::new();
    pb.move_to(HALF_W - 3.0, -88.0);
    pb.cubic_to(HANDLE_X + 3.0, -90.0, HANDLE_X + 3.0, -60.0, HALF_W - 3.0, -62.0);
    let Some(handle) = pb.finish() else { return };
    render::stroke(pm, &handle, tone(INK, 1.0, sat), 9.0, rig.ts);
    render::stroke(pm, &handle, tone(STEEL_BOTTOM, 1.0, sat), 5.8, rig.ts);
    if let Some(shine) = segment((HANDLE_X - 0.5, -82.0), (HANDLE_X - 0.5, -70.0)) {
        render::stroke(pm, &shine, tone(WHITE, 0.5 * p.expr.gloss.clamp(0.0, 1.0), 1.0), 1.4, rig.ts);
    }
}

fn draw_flask(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let sat = p.expr.saturation;
    let gloss = p.expr.gloss.clamp(0.0, 1.0);
    let Some(body) = rounded_poly(&[(-HALF_W, 0.0), (HALF_W, 0.0), (HALF_W, BODY_TOP), (-HALF_W, BODY_TOP)], 11.0) else { return };
    fill_vertical(pm, &body, rig.ts, (BODY_TOP, tone(STEEL_TOP, 1.0, sat)), (0.0, tone(STEEL_BOTTOM, 1.0, sat)));
    if let Some(band) = rounded_poly(&[(-HALF_W, -34.0), (HALF_W, -34.0), (HALF_W, -52.0), (-HALF_W, -52.0)], 0.5) {
        render::fill(pm, &band, tone(BAND, 1.0, sat), rig.ts);
        render::stroke(pm, &band, tone(INK, 1.0, sat), 1.6, rig.ts);
    }
    if let Some(flame) = render::ellipse(0.0, -43.0, 3.6, 5.0) {
        render::fill(pm, &flame, tone(WHITE, 0.9, sat), rig.ts);
    }
    if let Some(base) = rounded_poly(&[(-27.0, -7.0), (27.0, -7.0), (27.0, 0.0), (-27.0, 0.0)], 5.0) {
        render::fill(pm, &base, tone(RUBBER, 1.0, sat), rig.ts);
    }
    if let Some(strip) = rounded_poly(&[(-21.0, -92.0), (-16.0, -92.0), (-16.0, -58.0), (-21.0, -58.0)], 2.4) {
        render::fill(pm, &strip, tone(WHITE, 0.45 * gloss, 1.0), rig.ts);
    }
    render::stroke(pm, &body, tone(INK, 1.0, sat), 2.4, rig.ts);
}

fn draw_cap(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let sat = p.expr.saturation;
    let ink = tone(INK, 1.0, sat);
    if let Some(collar) = rounded_poly(&[(-26.0, -97.0), (26.0, -97.0), (26.0, -102.0), (-26.0, -102.0)], 2.0) {
        render::fill(pm, &collar, tone(CAP_LIGHT, 1.0, sat), rig.ts);
        render::stroke(pm, &collar, ink, 1.8, rig.ts);
    }
    let Some(cap) = rounded_poly(&[(-24.0, -101.0), (24.0, -101.0), (23.0, CAP_TOP), (-23.0, CAP_TOP)], 5.0) else { return };
    fill_vertical(pm, &cap, rig.ts, (CAP_TOP, tone(CAP_LIGHT, 1.0, sat)), (-101.0, tone(CAP, 1.0, sat)));
    for x in [-12.0f32, -4.0, 4.0, 12.0] {
        if let Some(ridge) = segment((x, -104.0), (x, -111.0)) {
            render::stroke(pm, &ridge, tone(CAP, 1.0, sat), 1.6, rig.ts);
        }
    }
    render::stroke(pm, &cap, ink, 2.2, rig.ts);
}
