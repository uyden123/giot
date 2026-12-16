//! Ông Mặt Trời: a round, smug sun with a slowly spinning crown of rays and a warm halo; his heat makes Giọt sweat and threatens to evaporate her (hot season).
//! The rays flicker harder when he frowns and shrink when he is drained of color.

use super::{anchors, draw_arms, draw_extras, draw_faded, draw_held, face_params, finite_or, fill_vertical, regions, tone, AnchorSpec, ArmSpec, FaceSpec, Rig};
use crate::anim::clamp01;
use crate::character::expression::Brows;
use crate::character::face::{self, FaceGeom};
use crate::character::{BodyAnchors, Character, CharacterId, DrawParams, HitRegions};
use crate::geom::{PointF, RectF};
use crate::render;
use std::f32::consts::TAU;
use tiny_skia::{PathBuilder, PixmapMut};

const INK: [u8; 3] = [176, 98, 24];
const RAY: [u8; 3] = [255, 198, 66];
const GLOW: [u8; 3] = [255, 228, 140];
const TOP: [u8; 3] = [255, 226, 104];
const BOTTOM: [u8; 3] = [255, 168, 48];
const WHITE: [u8; 3] = [255, 255, 255];

const CENTER: (f32, f32) = (0.0, -45.0);
const BODY_R: f32 = 30.0;
const RAY_COUNT: usize = 16;
const RAY_TIP: f32 = 44.0;
const RAY_TIP_SHORT: f32 = 38.0;
const RAY_BASE: f32 = 27.0;
const RAY_HALF_WIDTH: f32 = 0.19;
const SPIN_RAD_PER_S: f32 = 0.32;
const HALO: [(f32, f32); 2] = [(38.0, 0.16), (41.5, 0.1)];

const FACE: FaceSpec = FaceSpec { center: (0.0, -47.0), eye_dx: 11.5, eye_r: 6.0, mouth_dy: 13.0, half_w: 22.0 };
const ARMS: ArmSpec = ArmSpec { shoulder: (27.0, -40.0), len: 15.0, raise: 4.0, face_x: 0.0, eye: (11.5, -47.0), cheek: (20.0, -36.0), front_y: -24.0, hand_r: 4.5 };
const ARM_W: f32 = 7.5;
const ANCHORS: AnchorSpec = AnchorSpec { head_top: (0.0, -75.0), neck: (0.0, -18.0), head_w: 60.0 };
const HEAD: RectF = RectF::new(-27.0, -75.0, 27.0, -52.0);
const BODY: RectF = RectF::new(-30.0, -58.0, 30.0, -16.0);
const SEED: u32 = 0x50_17;

#[derive(Clone, Debug, Default)]
pub struct OngMatTroi {}

impl OngMatTroi {
    pub fn new() -> OngMatTroi {
        OngMatTroi {}
    }
}

fn face_geom(rig: &Rig, p: &DrawParams<'_>) -> FaceGeom {
    rig.face(&FACE, tone(INK, 1.0, p.expr.saturation), p.expr.turn)
}

#[cfg(test)]
pub(super) fn face_at(feet: PointF, p: &DrawParams<'_>) -> FaceGeom {
    face_geom(&Rig::new(feet, p, 0.0), p)
}

impl Character for OngMatTroi {
    fn id(&self) -> CharacterId {
        CharacterId::OngMatTroi
    }

    fn logical_size(&self) -> (f32, f32) {
        (90.0, 90.0)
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
    let t = finite_or(p.t, 0.0);
    let ink = tone(INK, 1.0, p.expr.saturation);
    let arm_colors = (tone(BOTTOM, 1.0, p.expr.saturation), ink);
    draw_halo(pm, &rig, p, t);
    draw_rays(pm, &rig, p, t);
    draw_arms(pm, &rig, &ARMS, false, ARM_W, arm_colors);
    draw_disc(pm, &rig, p);
    let face = face_geom(&rig, p);
    face::draw_face(pm, &face, &face_params(p), p.look, p.blink, p.t);
    draw_arms(pm, &rig, &ARMS, true, ARM_W, arm_colors);
    if let Some(held) = p.held {
        draw_held(pm, &rig, held, ARMS.hand(rig.motion.right, 1.0), p);
    }
    draw_extras(pm, p, &anchors(&rig, &ANCHORS, &face, &ARMS), &face, None, SEED);
}

fn draw_halo(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>, t: f32) {
    let pulse = 1.0 + 0.04 * (t * 2.0).sin();
    for (i, (r, alpha)) in HALO.into_iter().enumerate() {
        let beat = 1.0 + 0.2 * (t * 1.6 + i as f32).sin();
        if let Some(ring) = render::circle(CENTER.0, CENTER.1, r * pulse) {
            render::fill(pm, &ring, tone(GLOW, alpha * beat, p.expr.saturation), rig.ts);
        }
    }
}

/// Long and short rays alternate; the crown turns slowly and each ray breathes a little out of step.
fn draw_rays(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>, t: f32) {
    let calm = 0.86 + 0.14 * clamp01(finite_or(p.expr.saturation, 1.0));
    let flicker = if p.expr.brows == Brows::Angry { 0.07 } else { 0.035 };
    let at = |radius: f32, angle: f32| (CENTER.0 + radius * angle.cos(), CENTER.1 + radius * angle.sin());
    for i in 0..RAY_COUNT {
        let angle = t * SPIN_RAD_PER_S + i as f32 * TAU / RAY_COUNT as f32;
        let reach = if i % 2 == 0 { RAY_TIP } else { RAY_TIP_SHORT };
        let tip = reach * calm * (1.0 - flicker * (0.5 + 0.5 * (t * 3.1 + i as f32 * 1.7).sin()));
        let (left, top, right) = (at(RAY_BASE, angle - RAY_HALF_WIDTH), at(tip, angle), at(RAY_BASE, angle + RAY_HALF_WIDTH));
        let mut pb = PathBuilder::new();
        pb.move_to(left.0, left.1);
        pb.line_to(top.0, top.1);
        pb.line_to(right.0, right.1);
        pb.close();
        if let Some(ray) = pb.finish() {
            render::fill(pm, &ray, tone(RAY, 1.0, p.expr.saturation), rig.ts);
            render::stroke(pm, &ray, tone(INK, 1.0, p.expr.saturation), 2.0, rig.ts);
        }
    }
}

fn draw_disc(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let sat = p.expr.saturation;
    let gloss = p.expr.gloss.clamp(0.0, 1.0);
    let Some(disc) = render::circle(CENTER.0, CENTER.1, BODY_R) else { return };
    fill_vertical(pm, &disc, rig.ts, (CENTER.1 - BODY_R, tone(TOP, 1.0, sat)), (CENTER.1 + BODY_R, tone(BOTTOM, 1.0, sat)));
    let mut pb = PathBuilder::new();
    pb.move_to(CENTER.0 - 19.0, CENTER.1 - 17.0);
    pb.quad_to(CENTER.0 - 25.0, CENTER.1 - 8.0, CENTER.0 - 22.0, CENTER.1 + 3.0);
    if let Some(shine) = pb.finish() {
        render::stroke(pm, &shine, tone(WHITE, 0.55 * gloss, 1.0), 3.2, rig.ts);
    }
    if let Some(dot) = render::circle(CENTER.0 - 14.0, CENTER.1 - 22.0, 1.8) {
        render::fill(pm, &dot, tone(WHITE, 0.6 * gloss, 1.0), rig.ts);
    }
    render::stroke(pm, &disc, tone(INK, 1.0, sat), 2.4, rig.ts);
}
