//! Mây Mẹ, Giọt's mother: a soft white cloud with a gentle face that floats above Giọt and sprinkles sparkly rain.
//! `feet` is the cloud's bottom-center.

use super::{anchors, draw_extras, draw_faded, draw_held, face_params, finite_or, regions, smooth, tone, AnchorSpec, Arm, ArmSpec, FaceSpec, Rig};
use crate::anim::clamp01;
use crate::character::face::{self, FaceGeom};
use crate::character::{BodyAnchors, Character, CharacterId, DrawParams, HitRegions};
use crate::geom::{PointF, RectF};
use crate::render::{self, kit};
use std::f32::consts::TAU;
use tiny_skia::{GradientStop, LinearGradient, Paint, Path, PathBuilder, PixmapMut, Point, SpreadMode, Transform};

const INK: [u8; 3] = [150, 170, 204];
const FACE_INK: [u8; 3] = [92, 106, 148];
const WHITE: [u8; 3] = [255, 255, 255];
const SHADE: [u8; 3] = [212, 224, 244];
const SEAM: [u8; 3] = [200, 214, 238];
const UNDERSIDE: [u8; 3] = [206, 214, 242];
const HAND_INK: [u8; 3] = [126, 148, 192];
const HAND_SHADE: [u8; 3] = [192, 208, 238];
const HAND_SHADOW: [u8; 3] = [178, 196, 230];

/// (cx, cy, r) puffs over a flat rounded base, logical px.
const PUFFS: [(f32, f32, f32); 6] =
    [(-58.0, -34.0, 27.0), (-28.0, -60.0, 33.0), (16.0, -66.0, 34.0), (54.0, -40.0, 28.0), (-2.0, -40.0, 38.0), (32.0, -32.0, 30.0)];
/// The big middle puff the face sits on.
const FACE_PUFF: usize = 4;
const BASE: RectF = RectF::new(-80.0, -42.0, 80.0, 0.0);
const BASE_R: f32 = 21.0;
const TOP: f32 = -100.0;
const OUTLINE: f32 = 2.4;
const HAND_R: f32 = 11.0;
const HAND_RIM: f32 = 2.6;
/// Swing angles over which a resting hand lifts off the cloud and becomes a puff of its own.
const LIFT_FROM: f32 = 1.2;
const LIFT_SPAN: f32 = 0.7;
/// Small puffs along an arm reaching out to a lifted hand: (fraction of the way to the hand, radius).
const WISPS: [(f32, f32); 2] = [(0.55, 9.5), (0.8, 8.5)];
/// Hover height above the feet, swinging between 0 and twice this.
const FLOAT: f32 = 1.5;
const FLOAT_PERIOD_S: f32 = 3.4;

const FACE: FaceSpec = FaceSpec { center: (0.0, -46.0), eye_dx: 19.0, eye_r: 7.5, mouth_dy: 14.0, half_w: 60.0 };
const ARMS: ArmSpec =
    ArmSpec { shoulder: (70.0, -40.0), len: 22.0, raise: 20.0, face_x: 0.0, eye: (19.0, -46.0), cheek: (40.0, -31.0), front_y: -22.0, hand_r: HAND_R };
const ANCHORS: AnchorSpec = AnchorSpec { head_top: (0.0, TOP + 3.0), neck: (0.0, -16.0), head_w: 80.0 };
const HEAD: RectF = RectF::new(-84.0, TOP, 84.0, -46.0);
const BODY: RectF = RectF::new(-86.0, -46.0, 86.0, 0.0);
const SEED: u32 = 0xC10D;

#[derive(Clone, Debug, Default)]
pub struct MayMe {}

impl MayMe {
    pub fn new() -> MayMe {
        MayMe {}
    }
}

fn hover(t: f32) -> f32 {
    FLOAT * (1.0 + (finite_or(t, 0.0) * TAU / FLOAT_PERIOD_S).sin())
}

fn rig(feet: PointF, p: &DrawParams<'_>) -> Rig {
    Rig::new(feet, p, hover(p.t))
}

fn face_geom(rig: &Rig, p: &DrawParams<'_>) -> FaceGeom {
    rig.face(&FACE, tone(FACE_INK, 1.0, p.expr.saturation), p.expr.turn)
}

#[cfg(test)]
pub(super) fn face_at(feet: PointF, p: &DrawParams<'_>) -> FaceGeom {
    face_geom(&rig(feet, p), p)
}

/// 0 = a hand resting at the side, part of the cloud's silhouette; 1 = a puff of its own (raised, or brought in front).
fn lifted(arm: Arm) -> f32 {
    match arm {
        Arm::Swing(a) => smooth((a - LIFT_FROM) / LIFT_SPAN),
        Arm::Eye | Arm::Cheek | Arm::Front(_) => 1.0,
    }
}

fn arms(rig: &Rig) -> [(Arm, f32); 2] {
    [(rig.motion.left, -1.0), (rig.motion.right, 1.0)]
}

/// Every blob of the silhouette grown by `grow`: puffs, base, swinging hands and the wisps of an arm reaching out.
/// Wisps scale with the lift, outline included, so an arm grows out of the cloud without popping.
fn blobs(rig: &Rig, grow: f32) -> Vec<Path> {
    let mut circles: Vec<(f32, f32, f32)> = PUFFS.iter().map(|&(x, y, r)| (x, y, r + grow)).collect();
    for (arm, side) in arms(rig).into_iter().filter(|(arm, _)| matches!(arm, Arm::Swing(_))) {
        let (hx, hy) = ARMS.hand(arm, side);
        circles.push((hx, hy, HAND_R + grow));
        let (sx, sy) = (side * ARMS.shoulder.0, ARMS.shoulder.1);
        let k = lifted(arm);
        circles.extend(WISPS.iter().map(|&(f, r)| (sx + (hx - sx) * f, sy + (hy - sy) * f, (r + grow) * k)));
    }
    circles.into_iter().filter(|c| c.2 > 0.05).filter_map(|(x, y, r)| render::circle(x, y, r)).chain(render::rounded_rect(&BASE.inflate(grow), BASE_R + grow)).collect()
}

fn cloud_paint(sat: f32) -> Paint<'static> {
    let stops = vec![GradientStop::new(0.0, tone(WHITE, 1.0, sat)), GradientStop::new(0.55, tone(WHITE, 1.0, sat)), GradientStop::new(1.0, tone(SHADE, 1.0, sat))];
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    match LinearGradient::new(Point::from_xy(0.0, TOP), Point::from_xy(0.0, 0.0), stops, SpreadMode::Pad, Transform::identity()) {
        Some(shader) => paint.shader = shader,
        None => paint.set_color(tone(WHITE, 1.0, sat)),
    }
    paint
}

fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Option<Path> {
    let p = |a: f32| (cx + r * a.cos(), cy + r * a.sin());
    let (a0, a1, am) = (p(from), p(to), p((from + to) * 0.5));
    let mut pb = PathBuilder::new();
    pb.move_to(a0.0, a0.1);
    pb.quad_to(2.0 * am.0 - (a0.0 + a1.0) * 0.5, 2.0 * am.1 - (a0.1 + a1.1) * 0.5, a1.0, a1.1);
    pb.finish()
}

impl Character for MayMe {
    fn id(&self) -> CharacterId {
        CharacterId::MayMe
    }

    fn logical_size(&self) -> (f32, f32) {
        (182.0, 106.0)
    }

    fn logical_margin(&self) -> f32 {
        30.0
    }

    fn draw(&self, pm: &mut PixmapMut<'_>, feet: PointF, p: &DrawParams<'_>) {
        let reach = (self.logical_size().0 * 0.5 + self.logical_margin()) * finite_or(p.scale, 1.0);
        draw_faded(pm, feet, reach, 1.0 - clamp01(finite_or(p.dissolve, 0.0)), |pm, feet| paint(pm, feet, p));
    }

    fn hit_regions(&self, feet: PointF, p: &DrawParams<'_>) -> HitRegions {
        regions(&rig(feet, p), HEAD, BODY, &ARMS, p)
    }

    fn anchors(&self, feet: PointF, p: &DrawParams<'_>) -> BodyAnchors {
        let rig = rig(feet, p);
        anchors(&rig, &ANCHORS, &face_geom(&rig, p), &ARMS)
    }
}

fn paint(pm: &mut PixmapMut<'_>, feet: PointF, p: &DrawParams<'_>) {
    let rig = rig(feet, p);
    let sat = p.expr.saturation;
    let ink = tone(INK, 1.0, sat);
    for blob in blobs(&rig, OUTLINE) {
        render::fill(pm, &blob, ink, rig.ts);
    }
    let paint = cloud_paint(sat);
    for blob in blobs(&rig, 0.0) {
        pm.fill_path(&blob, &paint, tiny_skia::FillRule::Winding, rig.ts, None);
    }
    // Each puff is a lit ball: white where the light hits, cool lavender underneath, and the front puffs' edges show over the back ones.
    let (white, under) = (tone(WHITE, 1.0, sat), tone(UNDERSIDE, 1.0, sat));
    // The face puff last, so no other puff's edge crosses the face.
    for &(x, y, r) in PUFFS.iter().enumerate().filter(|(i, _)| *i != FACE_PUFF).chain([(FACE_PUFF, &PUFFS[FACE_PUFF])]).map(|(_, p)| p) {
        if let Some(puff) = render::circle(x, y, r) {
            kit::fill_with(pm, &puff, kit::sphere_shader(x, y, r, white, white, under), rig.ts);
        }
    }
    let shine = tone(SEAM, 0.9 * p.expr.gloss.clamp(0.0, 1.0), sat);
    for (cx, cy, r, from, to) in [(-28.0, -60.0, 24.0, 3.55, 4.35), (16.0, -66.0, 25.0, 4.25, 4.75)] {
        if let Some(a) = arc(cx, cy, r, from, to) {
            render::stroke(pm, &a, shine, 2.2, rig.ts);
        }
    }
    let face = face_geom(&rig, p);
    face::draw_face(pm, &face, &face_params(p), p.look, p.blink, p.t);
    for (arm, side) in arms(&rig) {
        draw_hand(pm, &rig, ARMS.hand(arm, side), lifted(arm), !matches!(arm, Arm::Swing(_)), sat);
    }
    if let Some(held) = p.held {
        draw_held(pm, &rig, held, ARMS.hand(rig.motion.right, 1.0), p);
    }
    draw_extras(pm, p, &anchors(&rig, &ANCHORS, &face, &ARMS), &face, None, SEED);
}

/// A lifted hand at strength `k`: a darker rim and its own top-lit shading set it apart from the cloud, and a hand
/// brought over the body (`on_body`) casts a soft shadow on it.
fn draw_hand(pm: &mut PixmapMut<'_>, rig: &Rig, (x, y): (f32, f32), k: f32, on_body: bool, sat: f32) {
    if k <= 0.0 {
        return;
    }
    if on_body {
        if let Some(shadow) = render::ellipse(x + 1.5, y + HAND_R * 0.6, HAND_R * 1.05, HAND_R * 0.7) {
            render::fill(pm, &shadow, tone(HAND_SHADOW, 0.6 * k, sat), rig.ts);
        }
    }
    let (Some(rim), Some(puff)) = (render::circle(x, y, HAND_R + HAND_RIM), render::circle(x, y, HAND_R)) else { return };
    render::fill(pm, &rim, tone(HAND_INK, k, sat), rig.ts);
    let stops = vec![GradientStop::new(0.0, tone(WHITE, k, sat)), GradientStop::new(0.45, tone(WHITE, k, sat)), GradientStop::new(1.0, tone(HAND_SHADE, k, sat))];
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    match LinearGradient::new(Point::from_xy(x, y - HAND_R), Point::from_xy(x, y + HAND_R), stops, SpreadMode::Pad, Transform::identity()) {
        Some(shader) => paint.shader = shader,
        None => paint.set_color(tone(WHITE, k, sat)),
    }
    pm.fill_path(&puff, &paint, tiny_skia::FillRule::Winding, rig.ts, None);
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::*;
    use crate::cast::motion;
    use crate::character::expression::Hands;
    use crate::character::Pose;

    /// Px between a hand puff's edge and the nearest edge of the cloud's own puffs and base (negative = overlapping).
    fn gap_to_cloud((x, y): (f32, f32)) -> f32 {
        let inner = BASE.inflate(-BASE_R);
        let (dx, dy) = ((inner.left - x).max(x - inner.right).max(0.0), (inner.top - y).max(y - inner.bottom).max(0.0));
        PUFFS.iter().map(|&(cx, cy, r)| (x - cx).hypot(y - cy) - r).chain([dx.hypot(dy) - BASE_R]).fold(f32::MAX, f32::min) - HAND_R
    }

    #[test]
    fn raised_hand_stands_clear_of_the_cloud() {
        for pose in [Pose::HighFive, Pose::Wave { phase: 0.0 }, Pose::Wave { phase: 0.125 }, Pose::Wave { phase: 0.375 }] {
            let arm = motion(&params(pose, 1.0)).right;
            let gap = gap_to_cloud(ARMS.hand(arm, 1.0));
            assert!(gap >= 0.45 * HAND_R, "{pose:?}: the hand is only {gap} px clear of the cloud");
            assert_eq!(lifted(arm), 1.0, "{pose:?}: a raised hand is a puff of its own");
        }
    }

    #[test]
    fn hands_at_rest_belong_to_the_cloud_and_lift_smoothly() {
        for pose in [Pose::Stand, Pose::Walk { phase: 0.25 }, Pose::Walk { phase: 0.75 }, Pose::Sit { swing: 0.5 }, Pose::Sleep] {
            let m = motion(&params(pose, 1.0));
            assert_eq!((lifted(m.left), lifted(m.right)), (0.0, 0.0), "{pose:?}: no stray hand ring inside the cloud");
        }
        for hands in [Hands::CoverFace, Hands::Clasped, Hands::OnCheeks] {
            let mut p = params(Pose::Stand, 1.0);
            p.expr.hands = hands;
            assert_eq!(lifted(motion(&p).left), 1.0, "{hands:?}: hands over the body stand out");
        }
        let lift = |phase: f32| lifted(motion(&params(Pose::Stretch { phase }, 1.0)).right);
        assert!((0..100).all(|i| (lift((i + 1) as f32 * 0.005) - lift(i as f32 * 0.005)).abs() < 0.08), "lifting an arm never pops");
    }

    #[test]
    fn floats_gently_without_sinking_below_the_feet() {
        let c = MayMe::new();
        let feet = PointF::new(150.0, 200.0);
        let mut p = params(Pose::Stand, 2.0);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in 0..68 {
            p.t = i as f32 * 0.05;
            let body = c.hit_regions(feet, &p).body.expect("body");
            assert!(body.bottom <= feet.y + 1e-3, "never dips under the feet");
            lo = lo.min(body.bottom);
            hi = hi.max(body.bottom);
        }
        let swing = 2.0 * FLOAT * 2.0;
        assert!(hi - lo > swing * 0.9 && hi - lo <= swing * 1.02, "bob range {lo}..{hi} (breathing adds at most 2%)");
    }

    #[test]
    fn anchors_follow_the_float() {
        let c = MayMe::new();
        let feet = PointF::new(150.0, 200.0);
        let mut p = params(Pose::Stand, 1.0);
        let a = c.anchors(feet, &p);
        p.t = FLOAT_PERIOD_S * 0.25;
        let b = c.anchors(feet, &p);
        assert!(b.head_top.y < a.head_top.y && b.eyes.y < a.eyes.y, "risen at the top of the bob");
    }

    #[test]
    fn hands_over_the_face_cover_the_eyes() {
        let c = MayMe::new();
        let feet = PointF::new(150.0, 200.0);
        let mut p = params(Pose::Stand, 1.0);
        let open = render(&c, &p, (300, 240), feet);
        p.expr.hands = Hands::CoverFace;
        let shy = render(&c, &p, (300, 240), feet);
        let eyes = c.anchors(feet, &p).eyes;
        let rim = PointF::new(eyes.x + FACE.eye_dx + HAND_R + 1.2, eyes.y);
        assert_ne!(open.pixel(rim.x as u32, rim.y as u32), shy.pixel(rim.x as u32, rim.y as u32), "puff hand outline over the eye");
        let resting_hand = PointF::new(feet.x + ARMS.shoulder.0 + 14.0, feet.y - 18.0);
        assert!(alpha_at(&open, resting_hand) > 0 && alpha_at(&shy, resting_hand) == 0, "the hand left its resting place");
    }
}
