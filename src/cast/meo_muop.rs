//! Mèo Mướp: a chubby orange tabby who thinks Giọt is a drink. Ears that flick, whiskers that twitch, a tail that swishes (and droops when she is sad), paws that reach.

use super::{anchors, draw_arms, draw_extras, draw_faded, draw_held, face_params, finite_or, fill_vertical, regions, rounded_poly, segment, tone, AnchorSpec, Arm, ArmSpec, FaceSpec, Rig};
use crate::anim::clamp01;
use crate::character::face::{self, FaceGeom};
use crate::character::{BodyAnchors, Character, CharacterId, DrawParams, HitRegions};
use crate::geom::{PointF, RectF};
use crate::render;
use tiny_skia::{PathBuilder, PixmapMut, Transform};

const INK: [u8; 3] = [120, 64, 32];
const FUR: [u8; 3] = [244, 176, 96];
const FUR_DEEP: [u8; 3] = [226, 144, 68];
const STRIPE: [u8; 3] = [196, 108, 48];
const CREAM: [u8; 3] = [255, 238, 214];
const PINK: [u8; 3] = [250, 156, 160];
const WHITE: [u8; 3] = [255, 255, 255];

const HEAD_C: (f32, f32) = (0.0, -62.0);
const HEAD_RX: f32 = 37.0;
const HEAD_RY: f32 = 29.0;
const BODY_C: (f32, f32) = (0.0, -24.0);
const BODY_RX: f32 = 25.0;
const BODY_RY: f32 = 24.0;
const EAR: [(f32, f32); 3] = [(-35.0, -72.0), (-31.0, -102.0), (-10.0, -86.0)];
const EAR_INNER: [(f32, f32); 3] = [(-31.0, -77.0), (-29.0, -95.0), (-16.0, -85.0)];
const EAR_PIVOT: (f32, f32) = (-23.0, -78.0);
const TAIL_BASE: (f32, f32) = (16.0, -12.0);
const TAIL_LEN: f32 = 32.0;
const TAIL_WIDTH: f32 = 8.0;
const PAW_R: f32 = 5.4;

const FACE: FaceSpec = FaceSpec { center: (0.0, -62.0), eye_dx: 15.0, eye_r: 7.0, mouth_dy: 11.0, half_w: 24.0 };
const ARMS: ArmSpec = ArmSpec { shoulder: (22.0, -34.0), len: 14.0, raise: 8.0, face_x: 0.0, eye: (15.0, -62.0), cheek: (28.0, -52.0), front_y: -36.0, hand_r: PAW_R };
const ARM_W: f32 = 8.0;
const ANCHORS: AnchorSpec = AnchorSpec { head_top: (0.0, -91.0), neck: (0.0, -46.0), head_w: 74.0 };
const HEAD: RectF = RectF::new(-37.0, -102.0, 37.0, -48.0);
const BODY: RectF = RectF::new(-26.0, -48.0, 26.0, 0.0);
const SEED: u32 = 0x3E0;

#[derive(Clone, Debug, Default)]
pub struct MeoMuop {}

impl MeoMuop {
    pub fn new() -> MeoMuop {
        MeoMuop {}
    }
}

fn face_geom(rig: &Rig, p: &DrawParams<'_>) -> FaceGeom {
    rig.face(&FACE, tone(INK, 1.0, p.expr.saturation), p.expr.turn)
}

#[cfg(test)]
pub(super) fn face_at(feet: PointF, p: &DrawParams<'_>) -> FaceGeom {
    face_geom(&Rig::new(feet, p, 0.0), p)
}

impl Character for MeoMuop {
    fn id(&self) -> CharacterId {
        CharacterId::MeoMuop
    }

    fn logical_size(&self) -> (f32, f32) {
        (92.0, 104.0)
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
    super::draw_ground_shadow(pm, feet, &rig, p, 40.0);
    let t = finite_or(p.t, 0.0);
    let sat = p.expr.saturation;
    let arm_colors = (tone(FUR, 1.0, sat), tone(INK, 1.0, sat));
    draw_tail(pm, &rig, p, t);
    draw_arms(pm, &rig, &ARMS, false, ARM_W, arm_colors);
    draw_paws(pm, &rig, p, false);
    draw_body(pm, &rig, p);
    draw_ears(pm, &rig, p, t);
    draw_head(pm, &rig, p);
    let face = face_geom(&rig, p);
    draw_muzzle(pm, &rig, p);
    face::draw_face(pm, &face, &face_params(p), p.look, p.blink, p.t);
    draw_whiskers(pm, &rig, p, t);
    draw_arms(pm, &rig, &ARMS, true, ARM_W, arm_colors);
    draw_paws(pm, &rig, p, true);
    if let Some(held) = p.held {
        draw_held(pm, &rig, held, ARMS.hand(rig.motion.right, 1.0), p);
    }
    draw_extras(pm, p, &anchors(&rig, &ANCHORS, &face, &ARMS), &face, None, SEED);
}

/// Local transform of the face-attached details: they slide and narrow with the turned face like `Rig::face`.
fn face_ts(rig: &Rig, p: &DrawParams<'_>) -> Transform {
    let turn = p.expr.turn.clamp(0.0, 0.5);
    rig.ts.pre_translate(-turn * FACE.half_w * 0.8, 0.0).pre_scale(1.0 - turn * 0.7, 1.0)
}

/// Swishes by the clock; a sad (squashed) cat lets it hang low.
fn draw_tail(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>, t: f32) {
    let sat = p.expr.saturation;
    let droop = (1.0 - finite_or(p.expr.squash, 1.0)).max(0.0) * 3.0;
    let swish = (0.55 + 0.15 * (t * 2.4).sin() - rig.motion.lean * 0.8 - droop).clamp(-0.1, 0.7);
    let (bx, by) = TAIL_BASE;
    let tip = (bx + swish.sin() * TAIL_LEN, by - swish.cos() * TAIL_LEN);
    let curl = swish + 0.9;
    let ctrl = (bx + curl.sin() * TAIL_LEN * 0.55, by - curl.cos() * TAIL_LEN * 0.55);
    let mut pb = PathBuilder::new();
    pb.move_to(bx, by);
    pb.quad_to(ctrl.0, ctrl.1, tip.0, tip.1);
    let Some(tail) = pb.finish() else { return };
    render::stroke(pm, &tail, tone(INK, 1.0, sat), TAIL_WIDTH + 2.6, rig.ts);
    render::stroke(pm, &tail, tone(FUR, 1.0, sat), TAIL_WIDTH, rig.ts);
    for s in [0.38f32, 0.62, 0.86] {
        let u = 1.0 - s;
        let x = u * u * bx + 2.0 * u * s * ctrl.0 + s * s * tip.0;
        let y = u * u * by + 2.0 * u * s * ctrl.1 + s * s * tip.1;
        let (dx, dy) = (2.0 * u * (ctrl.0 - bx) + 2.0 * s * (tip.0 - ctrl.0), 2.0 * u * (ctrl.1 - by) + 2.0 * s * (tip.1 - ctrl.1));
        let norm = (dx * dx + dy * dy).sqrt().max(0.001);
        let (nx, ny) = (-dy / norm * TAIL_WIDTH * 0.5, dx / norm * TAIL_WIDTH * 0.5);
        if let Some(ring) = segment((x - nx, y - ny), (x + nx, y + ny)) {
            render::stroke(pm, &ring, tone(STRIPE, 1.0, sat), 2.4, rig.ts);
        }
    }
}

fn draw_body(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let sat = p.expr.saturation;
    let Some(body) = render::ellipse(BODY_C.0, BODY_C.1, BODY_RX, BODY_RY) else { return };
    fill_vertical(pm, &body, rig.ts, (BODY_C.1 - BODY_RY, tone(FUR, 1.0, sat)), (BODY_C.1 + BODY_RY, tone(FUR_DEEP, 1.0, sat)));
    if let Some(belly) = render::ellipse(0.0, -20.0, 14.0, 15.0) {
        render::fill(pm, &belly, tone(CREAM, 1.0, sat), rig.ts);
    }
    for (x, y) in [(-19.0f32, -30.0f32), (-21.0, -20.0), (19.0, -30.0), (21.0, -20.0)] {
        if let Some(bar) = segment((x, y), (x * 0.78, y + 1.5)) {
            render::stroke(pm, &bar, tone(STRIPE, 1.0, sat), 2.6, rig.ts);
        }
    }
    for side in [-1.0f32, 1.0] {
        if let Some(foot) = render::ellipse(side * 12.0, -4.5, 9.0, 4.0) {
            render::fill(pm, &foot, tone(CREAM, 1.0, sat), rig.ts);
            render::stroke(pm, &foot, tone(INK, 1.0, sat), 1.6, rig.ts);
        }
    }
    render::stroke(pm, &body, tone(INK, 1.0, sat), 2.4, rig.ts);
}

/// An ear flicks now and then: a quick burst of trembling in between long still spells.
fn draw_ears(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>, t: f32) {
    let sat = p.expr.saturation;
    for (side, offset) in [(-1.0f32, 0.0f32), (1.0, 1.7)] {
        let burst = (((t + offset) * 0.9).sin().max(0.9) - 0.9) * 10.0;
        let angle = burst * ((t + offset) * 40.0).sin() * 0.12;
        let ts = rig.ts.pre_scale(side, 1.0).pre_rotate_at(angle.to_degrees() * side, EAR_PIVOT.0, EAR_PIVOT.1);
        if let Some(ear) = rounded_poly(&EAR, 3.0) {
            render::fill(pm, &ear, tone(FUR, 1.0, sat), ts);
            render::stroke(pm, &ear, tone(INK, 1.0, sat), 2.4, ts);
        }
        if let Some(inner) = rounded_poly(&EAR_INNER, 2.0) {
            render::fill(pm, &inner, tone(PINK, 1.0, sat), ts);
        }
    }
}

fn draw_head(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let sat = p.expr.saturation;
    let gloss = p.expr.gloss.clamp(0.0, 1.0);
    let Some(head) = render::ellipse(HEAD_C.0, HEAD_C.1, HEAD_RX, HEAD_RY) else { return };
    fill_vertical(pm, &head, rig.ts, (HEAD_C.1 - HEAD_RY, tone(FUR, 1.0, sat)), (HEAD_C.1 + HEAD_RY, tone(FUR_DEEP, 1.0, sat)));
    let stripe = tone(STRIPE, 1.0, sat);
    for (x0, x1) in [(0.0f32, 0.0f32), (-8.0, -6.5), (8.0, 6.5)] {
        if let Some(bar) = segment((x0, -90.0), (x1, -80.5)) {
            render::stroke(pm, &bar, stripe, 3.0, rig.ts);
        }
    }
    for side in [-1.0f32, 1.0] {
        for (y, len) in [(-66.0f32, 8.0f32), (-59.0, 6.0)] {
            if let Some(bar) = segment((side * 36.0, y), (side * (36.0 - len), y + 1.0)) {
                render::stroke(pm, &bar, stripe, 2.6, rig.ts);
            }
        }
    }
    if let Some(shine) = render::ellipse(-22.0, -80.0, 6.0, 2.6) {
        let ts = rig.ts.pre_rotate_at(-25.0, -22.0, -80.0);
        render::fill(pm, &shine, tone(WHITE, 0.35 * gloss, 1.0), ts);
    }
    render::stroke(pm, &head, tone(INK, 1.0, sat), 2.4, rig.ts);
}

fn draw_muzzle(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>) {
    let sat = p.expr.saturation;
    let ts = face_ts(rig, p);
    if let Some(muzzle) = render::ellipse(0.0, -53.0, 13.0, 9.0) {
        render::fill(pm, &muzzle, tone(CREAM, 1.0, sat), ts);
    }
    if let Some(nose) = rounded_poly(&[(-3.2, -59.0), (3.2, -59.0), (0.0, -55.0)], 1.2) {
        render::fill(pm, &nose, tone(PINK, 1.0, sat), ts);
        render::stroke(pm, &nose, tone(INK, 1.0, sat), 1.0, ts);
    }
}

fn draw_whiskers(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>, t: f32) {
    let ts = face_ts(rig, p);
    let color = tone(INK, 0.7, p.expr.saturation);
    for side in [-1.0f32, 1.0] {
        for (i, dy) in [-4.0f32, 0.0, 4.0].into_iter().enumerate() {
            let twitch = (t * 5.0 + i as f32 * 1.3 + side).sin() * 0.6;
            if let Some(hair) = segment((side * 26.0, -56.0 + i as f32 * 4.0), (side * 43.0, -56.0 + i as f32 * 4.0 + dy + twitch)) {
                render::stroke(pm, &hair, color, 1.2, ts);
            }
        }
    }
}

/// Cream mitts with pink pads at the end of each arm; they swell a little while reaching up.
fn draw_paws(pm: &mut PixmapMut<'_>, rig: &Rig, p: &DrawParams<'_>, front: bool) {
    let sat = p.expr.saturation;
    for (arm, side) in [(rig.motion.left, -1.0f32), (rig.motion.right, 1.0)] {
        if arm.in_front() != front {
            continue;
        }
        let (x, y) = ARMS.hand(arm, side);
        let reach = if matches!(arm, Arm::Swing(a) if a > 2.0) { 1.15 } else { 1.0 };
        if let Some(paw) = render::circle(x, y, PAW_R * reach) {
            render::fill(pm, &paw, tone(CREAM, 1.0, sat), rig.ts);
            render::stroke(pm, &paw, tone(INK, 1.0, sat), 1.6, rig.ts);
        }
        if let Some(pad) = render::circle(x, y + 0.8, 1.9 * reach) {
            render::fill(pm, &pad, tone(PINK, 1.0, sat), rig.ts);
        }
    }
}
