//! Bé Giọt drawn entirely in code: translucent blue drop, darker rim, highlight, big glossy eyes, pink cheeks,
//! stubby arms, usually holding a small cup; ~140 logical px tall. Also draws the visitor (tint) and the split easter egg.
//!
//! Every pose is first resolved into a `Rig` (logical px, feet at the origin, y down, facing +x), which `draw`,
//! `hit_regions` and `anchors` all map through the same transforms, so geometry and pixels cannot drift apart.
//! The expression particle is drawn at `head_top`, except tears, which fall from each eye.

use super::accessory::{self, Slot};
use super::expression::{Eyes, ExpressionParams, Hands};
use super::face::{draw_face_with, turn_offset, FaceGeom};
use super::{BodyAnchors, Character, CharacterId, DrawParams, HeldProp, HitRegions, Pose, Tint};
use crate::anim::{clamp01, ease_in_out, lerp};
use crate::garden::PlantKind;
use crate::geom::{PointF, RectF};
use crate::render::particles::{self, shape};
use crate::render::{fill, rounded_rect, stroke};
use crate::tuning::{GIOT_LOGICAL_HEIGHT, PLUMPNESS_MIN};
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, GradientStop, Paint, Path, PathBuilder, PixmapMut, Point, RadialGradient, SpreadMode, Transform};

const ART_W: f32 = 124.0;
/// Room for a head accessory on a fully stretched Giọt (`MAX_STRETCH`) and for splats, held props and the ground cup.
const MARGIN: f32 = 60.0;
/// Caps on the combined pose, motion, expression and breathing scale so the art always fits the layer box.
const MAX_STRETCH: f32 = 1.2;
const MAX_WIDEN: f32 = 1.75;
const BODY_R: f32 = 54.0;
const BODY_CY: f32 = -58.0;
const TIP_LEN: f32 = GIOT_LOGICAL_HEIGHT + BODY_CY;
const TIP_BULGE: f32 = 0.55;
const FACE_Y: f32 = -64.0;
const EYE_DX: f32 = 22.5;
const EYE_R: f32 = 14.5;
const MOUTH_DY: f32 = 19.0;
const NECK_BELOW_CENTER: f32 = 26.0;
/// Head/body boundary for hit testing: just above the eyes, so petting the upper drop counts as the head.
const HEAD_SPLIT_Y: f32 = -78.0;
const ARM_W: f32 = 11.0;
const HAND_R: f32 = 6.8;
const PALM_R: f32 = 8.8;
const RIM_W: f32 = 3.4;
const LIMB_RIM_W: f32 = 2.2;
const CUP_HALF: (f32, f32) = (11.0, 12.5);
const ITEM_HALF_H: f32 = 14.0;
/// Fruit and can are drawn this much larger than authored so they read in a 140 px hand.
const ITEM_SCALE: f32 = 1.25;
const SEED_SCALE: f32 = 1.6;
/// Hands that reach in front of the body show only this much forearm.
const FOREARM: f32 = 17.0;
const HAND_TOUCH_HALF: f32 = 16.0;
const CUP_TOUCH_PAD: f32 = 3.0;

/// Giọt's own body color; visitors get `visitor_tint` instead.
pub const GIOT_BLUE: Tint = Tint { r: 74, g: 182, b: 245 };
const INK: (u8, u8, u8) = (28, 52, 96);

#[derive(Clone, Debug, Default)]
pub struct GiotCharacter {}

impl GiotCharacter {
    pub fn new() -> GiotCharacter {
        GiotCharacter {}
    }
}

impl Character for GiotCharacter {
    fn id(&self) -> CharacterId {
        CharacterId::Giot
    }

    fn logical_size(&self) -> (f32, f32) {
        (ART_W, GIOT_LOGICAL_HEIGHT)
    }

    fn logical_margin(&self) -> f32 {
        MARGIN
    }

    fn draw(&self, pm: &mut PixmapMut<'_>, feet: PointF, p: &DrawParams<'_>) {
        if !sane(feet, p) {
            return;
        }
        let rig = rig(p);
        let tf = Tf::new(feet, p, &rig);
        let anchors = anchors_of(&rig, &tf);
        let alpha = 1.0 - clamp01(finite_or(p.dissolve, 0.0));
        let dry = dryness(p.plumpness);
        let pal = Palette::new(p.tint.unwrap_or(GIOT_BLUE), p.expr.saturation * (1.0 - 0.4 * dry), dry, alpha);
        let gloss = clamp01(finite_or(p.expr.gloss, 1.0)) * (1.0 - 0.55 * dry);
        let blink = clamp01(finite_or(p.blink, 0.0)).max(0.34 * dry);
        let look = local_look(p, &tf, &rig);
        let worn = |slot: Slot| p.accessories.iter().copied().filter(move |a| a.slot() == slot);
        let s = Scene { tf: &tf, pal: &pal, expr: &p.expr, t: finite_or(p.t, 0.0), look, blink, gloss };

        match rig.mode {
            Mode::Split { phase } => s.split(pm, &rig, phase),
            Mode::Puddle { e } => {
                s.puddle(pm, e);
                s.figure(pm, &rig, tf.body);
            }
            Mode::Body => s.figure(pm, &rig, tf.body),
        }
        if alpha > 0.4 {
            for kind in worn(Slot::Neck).chain(worn(Slot::Face)) {
                accessory::draw(pm, kind, &anchors, tf.k, s.t);
            }
        }
        if !matches!(rig.mode, Mode::Split { .. }) {
            s.limbs_front(pm, &rig);
        }
        if alpha > 0.4 {
            for kind in worn(Slot::Head) {
                accessory::draw(pm, kind, &anchors, tf.k, s.t);
            }
        }
        if let Some(kind) = p.expr.particle {
            let seed = p.tint.map_or(0x61, |c| u32::from(c.r) << 16 | u32::from(c.g) << 8 | u32::from(c.b));
            if kind == super::expression::Particle::Tear {
                for side in [-1.0, 1.0] {
                    let o = map(&tf.face(&rig), PointF::new(side * (EYE_DX + 3.0), 0.85 * EYE_R));
                    particles::draw(pm, kind, o, s.t + 0.37 * (side + 1.0), tf.k, seed);
                }
            } else {
                particles::draw(pm, kind, anchors.head_top, s.t, tf.k, seed);
            }
        }
    }

    fn hit_regions(&self, feet: PointF, p: &DrawParams<'_>) -> HitRegions {
        if !sane(feet, p) {
            let dot = Some(RectF::new(feet.x, feet.y, feet.x, feet.y));
            return HitRegions { head: dot, body: dot, cup: None, hand: None };
        }
        let rig = rig(p);
        let tf = Tf::new(feet, p, &rig);
        let cup = match rig.item {
            Some((HeldProp::Cup, place)) => {
                let (w, h) = CUP_HALF;
                let r = RectF::new(-w, -h, w, h).inflate(CUP_TOUCH_PAD);
                Some(aabb(&tf.item(place, CUP_HALF.1), r))
            }
            _ => None,
        };
        let hand = rig.raised.and_then(|i| rig.arms[i]).map(|a| {
            let h = HAND_TOUCH_HALF;
            aabb(&tf.body, RectF::new(a.hand.x - h, a.hand.y - h, a.hand.x + h, a.hand.y + h))
        });
        HitRegions { head: Some(aabb(&tf.body, rig.head)), body: Some(aabb(&tf.body, rig.body)), cup, hand }
    }

    fn anchors(&self, feet: PointF, p: &DrawParams<'_>) -> BodyAnchors {
        if !sane(feet, p) {
            return BodyAnchors::approx(feet, (0.0, 0.0));
        }
        let rig = rig(p);
        anchors_of(&rig, &Tf::new(feet, p, &rig))
    }
}

fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

fn sane(feet: PointF, p: &DrawParams<'_>) -> bool {
    feet.x.is_finite() && feet.y.is_finite() && p.scale.is_finite() && p.scale > 0.0 && p.scale < 64.0
}

/// 0 at full plumpness .. 1 at `PLUMPNESS_MIN`.
fn dryness(plumpness: f32) -> f32 {
    clamp01((1.0 - finite_or(plumpness, 1.0)) / (1.0 - PLUMPNESS_MIN))
}

fn pt(x: f32, y: f32) -> PointF {
    PointF::new(x, y)
}

fn map(ts: &Transform, p: PointF) -> PointF {
    let mut q = Point::from_xy(p.x, p.y);
    ts.map_point(&mut q);
    PointF::new(q.x, q.y)
}

fn aabb(ts: &Transform, r: RectF) -> RectF {
    let c = [pt(r.left, r.top), pt(r.right, r.top), pt(r.left, r.bottom), pt(r.right, r.bottom)].map(|p| map(ts, p));
    c.iter().fold(RectF::new(f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, p| {
        RectF::new(a.left.min(p.x), a.top.min(p.y), a.right.max(p.x), a.bottom.max(p.y))
    })
}

/// Direction of local "up" after `ts`, as a rotation in radians.
fn up_angle(ts: &Transform) -> f32 {
    (-ts.kx).atan2(ts.sy)
}

fn rotate(v: PointF, a: f32) -> PointF {
    let (s, c) = a.sin_cos();
    pt(v.x * c - v.y * s, v.x * s + v.y * c)
}

// ---------------------------------------------------------------------------------------------------------------
// Rig: one pose resolved into body parts (logical px, feet at the origin, facing +x).

#[derive(Clone, Copy, Debug, PartialEq)]
struct Arm {
    shoulder: PointF,
    hand: PointF,
    palm: bool,
    /// Drawn behind the body (the far arm of a turned Giọt).
    behind: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Foot {
    at: PointF,
    angle: f32,
    /// Dangling leg drawn from this hip point (sitting, held).
    hip: Option<PointF>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Hand { at: PointF, angle: f32 },
    /// Standing on the ground line at this x.
    Ground { x: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Body,
    Puddle { e: f32 },
    Split { phase: f32 },
}

#[derive(Clone, Copy, Debug)]
struct Rig {
    mode: Mode,
    /// Vertical bob of everything attached to the body (not the feet); baked in by `finish`.
    dy: f32,
    body_c: PointF,
    tip_angle: f32,
    face_c: PointF,
    face_rot: f32,
    look_down: bool,
    arms: [Option<Arm>; 2],
    feet: [Option<Foot>; 2],
    feet_front: bool,
    item: Option<(HeldProp, Place)>,
    /// Water drips from the held cup or can.
    pour: bool,
    /// Arm whose hand is the high-five / wave target.
    raised: Option<usize>,
    /// Arm whose hand is `BodyAnchors::hand`.
    grip: usize,
    pose_rot: f32,
    squash: (f32, f32),
    head: RectF,
    body: RectF,
}

const LEFT: usize = 0;
const RIGHT: usize = 1;

fn arm(sx: f32, sy: f32, hx: f32, hy: f32) -> Option<Arm> {
    Some(Arm { shoulder: pt(sx, sy), hand: pt(hx, hy), palm: false, behind: false })
}

fn foot(x: f32, y: f32, angle: f32) -> Option<Foot> {
    Some(Foot { at: pt(x, y), angle, hip: None })
}

fn dangling(hip: PointF, swing: f32, len: f32) -> Option<Foot> {
    Some(Foot { at: hip.offset(len * swing.sin(), len * swing.cos()), angle: -swing * 0.6, hip: Some(hip) })
}

fn in_hand(x: f32, y: f32, angle: f32) -> Option<(HeldProp, Place)> {
    Some((HeldProp::Cup, Place::Hand { at: pt(x, y), angle }))
}

fn on_ground(x: f32) -> Option<(HeldProp, Place)> {
    Some((HeldProp::Cup, Place::Ground { x }))
}

impl Rig {
    fn upright(t: f32) -> Rig {
        Rig {
            mode: Mode::Body,
            dy: 0.0,
            body_c: pt(0.0, BODY_CY),
            tip_angle: 0.035 * (1.6 * t).sin(),
            face_c: pt(0.0, FACE_Y),
            face_rot: 0.0,
            look_down: false,
            arms: [arm(-45.0, -40.0, -57.0, -27.0 + 1.2 * (2.0 * t).sin()), arm(45.0, -40.0, 56.0, -36.0)],
            feet: [foot(-17.0, -5.5, 0.15), foot(17.0, -5.5, -0.15)],
            feet_front: false,
            item: in_hand(66.0, -44.0, 0.0),
            pour: false,
            raised: None,
            grip: LEFT,
            pose_rot: 0.0,
            squash: (1.0, 1.0),
            head: RectF::new(-42.0, -GIOT_LOGICAL_HEIGHT, 42.0, HEAD_SPLIT_Y),
            body: RectF::new(-BODY_R - 1.0, HEAD_SPLIT_Y, BODY_R + 1.0, 0.0),
        }
    }

    /// Walking/running feet, bob and arm swing; `stride` and `lift` in logical px.
    fn stride(&mut self, phase: f32, stride: f32, lift: f32, bob: f32) {
        let a = TAU * phase;
        let (s, c) = a.sin_cos();
        self.dy = -bob * s.abs();
        self.feet = [
            foot(-17.0 + stride * c, -5.5 - lift * s.max(0.0), 0.15 - 0.3 * s.max(0.0)),
            foot(17.0 - stride * c, -5.5 - lift * (-s).max(0.0), -0.15 + 0.3 * (-s).max(0.0)),
        ];
        if let Some(l) = &mut self.arms[LEFT] {
            l.hand = pt(-57.0 - 0.6 * stride * c, -29.0 + 0.3 * stride * s);
        }
    }

    fn expression_hands(&mut self, hands: Hands) {
        let pair = |l: (f32, f32, f32, f32), r: (f32, f32, f32, f32)| [arm(l.0, l.1, l.2, l.3), arm(r.0, r.1, r.2, r.3)];
        self.arms = match hands {
            Hands::Auto => return,
            Hands::CoverFace => pair((-42.0, -46.0, -19.0, -66.0), (42.0, -46.0, 19.0, -66.0)),
            Hands::Clasped => pair((-40.0, -36.0, -5.0, -28.0), (40.0, -36.0, 5.0, -28.0)),
            Hands::Raised => pair((-42.0, -58.0, -58.0, -84.0), (42.0, -58.0, 58.0, -84.0)),
            Hands::OnCheeks => pair((-46.0, -36.0, -38.0, -50.0), (46.0, -36.0, 38.0, -50.0)),
        };
        self.item = None;
    }

    /// Half turned away by `k` 0..1 (sulking): the near arm hangs over the front of the body, the cup arm tucks behind
    /// it, the feet and the tip follow the turn.
    fn turn_away(&mut self, k: f32) {
        self.tip_angle += 0.16 * k;
        self.arms[LEFT] = arm(lerp(-45.0, -41.0, k), lerp(-40.0, -44.0, k), lerp(-57.0, -33.0, k), lerp(-27.0, -19.0, k));
        let tucked = Arm { shoulder: pt(lerp(45.0, 32.0, k), -42.0), hand: pt(lerp(56.0, 55.0, k), -37.0), palm: false, behind: true };
        self.arms[RIGHT] = Some(tucked);
        self.feet = [foot(lerp(-17.0, -4.0, k), -5.5, lerp(0.15, -0.05, k)), foot(lerp(17.0, 26.0, k), -5.5, lerp(-0.15, -0.3, k))];
    }

    /// Bakes `dy` into every body-attached point.
    fn finish(mut self) -> Rig {
        let dy = self.dy;
        self.body_c.y += dy;
        self.face_c.y += dy;
        for a in self.arms.iter_mut().flatten() {
            a.shoulder.y += dy;
            a.hand.y += dy;
        }
        if let Some((_, Place::Hand { at, .. })) = &mut self.item {
            at.y += dy;
        }
        self.head = self.head.translate(0.0, dy);
        self.body = RectF::new(self.body.left, self.body.top + dy, self.body.right, self.body.bottom);
        self.dy = 0.0;
        self
    }
}

fn rig(p: &DrawParams<'_>) -> Rig {
    let t = finite_or(p.t, 0.0);
    let ph = |v: f32| clamp01(finite_or(v, 0.0));
    let mut r = Rig::upright(t);
    match p.pose {
        Pose::Stand => {}
        Pose::Walk { phase } => {
            r.stride(ph(phase), 6.0, 6.0, 2.5);
            r.tip_angle = -0.07 + 0.03 * (2.0 * TAU * ph(phase)).sin();
        }
        Pose::Run { phase } => {
            r.stride(ph(phase), 9.0, 9.0, 4.5);
            r.tip_angle = -0.2;
            r.pose_rot = 0.12;
            let a = TAU * ph(phase);
            r.arms[LEFT] = arm(-44.0, -42.0, -52.0 - 7.0 * a.cos(), -34.0 + 5.0 * a.sin());
            r.arms[RIGHT] = arm(44.0, -42.0, 54.0 + 4.0 * a.cos(), -40.0);
            r.item = in_hand(63.0 + 4.0 * a.cos(), -48.0, 0.0);
        }
        Pose::Sit { swing } => {
            let a = 0.45 * (TAU * finite_or(swing, 0.0)).sin();
            let b = 0.45 * (TAU * finite_or(swing, 0.0) + 0.6 * PI).sin();
            r.dy = 4.0;
            r.feet = [dangling(pt(-13.0, -2.0), a, 13.0), dangling(pt(13.0, -2.0), b, 13.0)];
            r.feet_front = true;
            r.arms = [arm(-46.0, -34.0, -58.0, -12.0), arm(46.0, -36.0, 56.0, -22.0)];
            r.item = in_hand(64.0, -30.0, 0.0);
        }
        Pose::LieDown => {
            let k = (3.0 * t).sin();
            r.body_c = pt(10.0, -BODY_R);
            r.tip_angle = -1.3 + 0.03 * (1.6 * t).sin();
            r.face_c = pt(20.0, -56.0);
            r.look_down = true;
            r.arms = [arm(-4.0, -26.0, 8.0, -14.0), arm(46.0, -26.0, 34.0, -13.0)];
            let kick = |hip: PointF, a: f32| Some(Foot { at: hip.offset(14.0 * a.sin(), -14.0 * a.cos()), angle: a + 1.2, hip: Some(hip) });
            r.feet = [kick(pt(-30.0, -84.0), -0.5 + 0.35 * k), kick(pt(-18.0, -92.0), -0.1 - 0.35 * k)];
            r.item = on_ground(82.0);
            r.head = RectF::new(-34.0, -110.0, 66.0, -64.0);
            r.body = RectF::new(-76.0, -88.0, 66.0, 0.0);
        }
        Pose::Hang => {
            r.pose_rot = PI;
            r.squash = (1.0, 1.04);
            r.arms = [arm(-44.0, -46.0, -54.0, -66.0), arm(40.0, -22.0, 18.0, 4.0)];
            r.grip = RIGHT;
            r.item = in_hand(-58.0, -80.0, 0.0);
        }
        Pose::Held { swing } => {
            let w = TAU * finite_or(swing, 0.0);
            r.squash = (0.97, 1.04);
            r.arms = [arm(-44.0, -50.0, -58.0, -70.0 + 3.0 * (13.0 * t).sin()), arm(44.0, -50.0, 56.0, -72.0)];
            r.feet = [dangling(pt(-13.0, -6.0), 0.5 * w.sin(), 11.0), dangling(pt(13.0, -6.0), 0.5 * (w + 2.0).sin(), 11.0)];
            r.feet_front = true;
            r.item = in_hand(64.0, -84.0 + 3.0 * (13.0 * t + 1.0).sin(), 0.15);
        }
        Pose::Fall => {
            r.squash = (0.95, 1.06);
            r.arms = [arm(-44.0, -56.0, -60.0, -80.0), arm(44.0, -56.0, 58.0, -82.0)];
            r.feet = [foot(-22.0, -3.0, 0.5), foot(22.0, -3.0, -0.5)];
            r.item = in_hand(64.0, -94.0, 0.2);
        }
        Pose::Jump => {
            r.squash = (0.96, 1.05);
            r.arms = [arm(-42.0, -58.0, -58.0, -84.0), arm(42.0, -58.0, 56.0, -84.0)];
            r.feet = [foot(-14.0, -9.0, 0.4), foot(14.0, -9.0, -0.4)];
            r.item = in_hand(62.0, -96.0, 0.0);
        }
        Pose::Squashed { amount } => {
            let a = ph(amount);
            r.squash = (1.0 + 0.45 * a, 1.0 - 0.5 * a);
            r.arms = [arm(-44.0, -26.0, -56.0, -10.0), arm(44.0, -26.0, 56.0, -10.0)];
            r.feet = [foot(-26.0, -4.0, 0.5), foot(26.0, -4.0, -0.5)];
            r.item = on_ground(70.0 + 22.0 * a);
        }
        Pose::Puddle { regroup } => {
            let e = ease_in_out(ph(regroup));
            r.mode = Mode::Puddle { e };
            r.squash = (lerp(1.5, 1.0, e), lerp(0.24, 1.0, e));
            if e < 0.55 {
                r.arms = [None, None];
            }
            if e < 0.7 {
                r.feet = [None, None];
            }
            r.item = on_ground(92.0);
        }
        Pose::Stretch { phase } => {
            let s = (PI * ph(phase)).sin();
            r.squash = (1.0 - 0.05 * s, 1.0 + 0.1 * s);
            let sh = |x: f32| (lerp(x, x * 0.71, s), lerp(-40.0, -100.0, s));
            let ((lx, ly), (rx, ry)) = (sh(-45.0), sh(45.0));
            r.arms = [arm(lx, ly, lerp(-57.0, -14.0, s), lerp(-27.0, -132.0, s)), arm(rx, ry, lerp(56.0, 14.0, s), lerp(-36.0, -132.0, s))];
            r.item = on_ground(82.0);
        }
        Pose::Drink { phase } => {
            let g = (2.0 * TAU * ph(phase)).sin();
            r.squash = (1.0, 1.0 + 0.025 * g);
            r.arms = [arm(-36.0, -34.0, -2.0, -38.0), arm(38.0, -34.0, 22.0, -42.0)];
            r.item = in_hand(10.0, -46.0, -0.6 - 0.12 * (0.5 + 0.5 * g));
        }
        Pose::Water { phase } => {
            let tilt = 0.44 + 0.12 * (TAU * ph(phase)).sin();
            r.arms = [arm(-42.0, -38.0, -30.0, -30.0), arm(44.0, -40.0, 54.0, -36.0)];
            r.item = Some((HeldProp::Cup, Place::Hand { at: pt(66.0, -40.0), angle: tilt }));
            r.pour = true;
        }
        Pose::Wave { phase } => {
            let w = TAU * ph(phase);
            r.arms[LEFT] = arm(-42.0, -62.0, -58.0 + 6.0 * w.sin(), -88.0 + 2.0 * w.cos());
            r.raised = Some(LEFT);
        }
        Pose::HighFive => {
            r.arms[LEFT] = Some(Arm { shoulder: pt(-42.0, -64.0), hand: pt(-60.0, -94.0), palm: true, behind: false });
            r.raised = Some(LEFT);
        }
        Pose::Hug => {
            r.tip_angle = 0.1;
            r.arms = [arm(-44.0, -50.0, -64.0, -62.0), arm(44.0, -50.0, 64.0, -62.0)];
            r.item = on_ground(84.0);
        }
        Pose::Sleep => {
            r.squash = (1.03, 0.95);
            r.tip_angle = 0.22 + 0.04 * (0.9 * t).sin();
            r.face_rot = 0.12;
            r.arms = [arm(-40.0, -32.0, -14.0, -22.0), arm(40.0, -32.0, 14.0, -24.0)];
            r.item = in_hand(0.0, -24.0, 0.0);
        }
        Pose::Clap { phase } => {
            let c = 0.5 + 0.5 * (2.0 * TAU * ph(phase)).cos();
            r.arms = [arm(-40.0, -38.0, -3.0 - 20.0 * c, -40.0), arm(40.0, -38.0, 3.0 + 20.0 * c, -40.0)];
            r.item = on_ground(82.0);
        }
        Pose::Split { phase } => {
            let phase = ph(phase);
            r.mode = Mode::Split { phase };
            r.arms = [None, None];
            r.feet = [None, None];
            r.item = on_ground(0.0);
            let (half_w, top, bottom) = split_extent(phase);
            let mid = top + 0.45 * (bottom - top);
            r.head = RectF::new(-half_w, top, half_w, mid);
            r.body = RectF::new(-half_w, mid, half_w, bottom);
        }
    }
    let calm = matches!(p.pose, Pose::Stand | Pose::Walk { .. } | Pose::Sit { .. } | Pose::Sleep);
    if calm {
        r.expression_hands(p.expr.hands);
    }
    let kind = p.held.unwrap_or(HeldProp::Cup);
    if let Some((held, place)) = &mut r.item {
        *held = kind;
        if let Place::Ground { x } = place {
            *x = x.min(ART_W / 2.0 + MARGIN - 2.0 - item_reach(kind));
        }
    }
    if kind == HeldProp::Cup && p.expr.hands != Hands::Auto {
        r.item = None;
    }
    let turn = clamp01(finite_or(p.expr.turn, 0.0));
    r.face_c.x += turn_offset(EYE_DX, EYE_R, turn);
    if turn > 0.0 && p.pose == Pose::Stand && p.expr.hands == Hands::Auto {
        r.turn_away(clamp01(2.0 * turn));
    }
    r.finish()
}

// ---------------------------------------------------------------------------------------------------------------
// Transforms: logical rig -> pixmap px.

struct Tf {
    /// Body parts (with squash, tilt, tremble and pose rotation).
    body: Transform,
    /// Ground line items (rotation, scale and flip only).
    ground: Transform,
    rot: f32,
    k: f32,
    flip: f32,
    sx: f32,
    sy: f32,
    tilt: f32,
    pose_rot: f32,
}

impl Tf {
    fn new(feet: PointF, p: &DrawParams<'_>, rig: &Rig) -> Tf {
        let t = finite_or(p.t, 0.0);
        let e = &p.expr;
        let size = lerp(PLUMPNESS_MIN, 1.0, 1.0 - dryness(p.plumpness));
        let k = p.scale * size * (1.0 - 0.35 * clamp01(finite_or(p.dissolve, 0.0)));
        let flip = if p.flip_x { -1.0 } else { 1.0 };
        let (amp, period) = if matches!(p.pose, Pose::Sleep) { (0.035, 3.6) } else { (0.018, 2.6) };
        let breath = 1.0 + amp * (TAU * t / period).sin();
        let base = finite_or(p.squash, 1.0).clamp(0.3, 1.8) * finite_or(e.squash, 1.0).clamp(0.5, 1.5) * breath;
        let sy = (base * rig.squash.1).clamp(0.15, MAX_STRETCH);
        let sx = ((1.0 / base.sqrt()).clamp(0.75, 1.5) * rig.squash.0).clamp(0.6, MAX_WIDEN);
        let swirl = if e.eyes == Eyes::Swirl { 0.1 * (3.1 * t).sin() } else { 0.0 };
        let upright = rig.squash.1.min(1.0).powi(2);
        let tilt = (finite_or(e.tilt, 0.0).clamp(-0.6, 0.6) + swirl) * upright;
        let shiver = 0.8 * (47.0 * t).sin() + 0.2 * (31.0 * t).cos();
        let tremble = finite_or(e.tremble, 0.0).clamp(0.0, 6.0) * shiver * upright;
        let rot = finite_or(p.rotation, 0.0);
        let ground = Transform::from_translate(feet.x, feet.y).pre_rotate(rot.to_degrees()).pre_scale(k * flip, k);
        let body = ground
            .pre_rotate(tilt.to_degrees())
            .pre_scale(sx, sy)
            .pre_translate(tremble, 0.0)
            .pre_rotate(rig.pose_rot.to_degrees());
        Tf { body, ground, rot, k, flip, sx, sy, tilt, pose_rot: rig.pose_rot }
    }

    fn face(&self, rig: &Rig) -> Transform {
        face_space(self.body, rig, self.sx, self.sy)
    }

    /// Item space (center at the origin, kept upright on screen).
    fn item(&self, place: Place, half_h: f32) -> Transform {
        let (at, angle) = match place {
            Place::Hand { at, angle } => (map(&self.body, at), angle),
            Place::Ground { x } => (map(&self.ground, pt(x, -half_h)), 0.0),
        };
        Transform::from_translate(at.x, at.y)
            .pre_rotate(self.rot.to_degrees())
            .pre_scale(self.k * self.flip, self.k)
            .pre_rotate(angle.to_degrees())
    }

    fn tip(&self, rig: &Rig) -> Transform {
        self.body.pre_translate(rig.body_c.x, rig.body_c.y).pre_rotate(rig.tip_angle.to_degrees())
    }
}

/// Face space: centered on the rig's face, squash softened so eyes stay readable on a splat.
fn face_space(base: Transform, rig: &Rig, sx: f32, sy: f32) -> Transform {
    base.pre_translate(rig.face_c.x, rig.face_c.y)
        .pre_scale(1.0 / sx.sqrt(), 1.0 / sy.sqrt())
        .pre_rotate(rig.face_rot.to_degrees())
}

/// How far an item's art reaches toward +x from its center, logical px.
fn item_reach(kind: HeldProp) -> f32 {
    match kind {
        HeldProp::Cup => CUP_HALF.0,
        HeldProp::WateringCan => 36.0 * ITEM_SCALE,
        HeldProp::Fruit(_) => 14.0 * ITEM_SCALE,
        HeldProp::Seed => 11.0 * SEED_SCALE,
    }
}

fn item_half_h(kind: HeldProp) -> f32 {
    if kind == HeldProp::Cup {
        CUP_HALF.1
    } else {
        ITEM_HALF_H
    }
}

/// Cursor direction expressed in the face's own (unflipped, untilted) frame.
fn local_look(p: &DrawParams<'_>, tf: &Tf, rig: &Rig) -> PointF {
    if p.expr.eyes == Eyes::Glance {
        return pt(-1.0, 0.1);
    }
    let raw = pt(finite_or(p.look.x, 0.0), finite_or(p.look.y, 0.0));
    let mut v = rotate(raw, -tf.rot);
    v.x *= tf.flip;
    v = rotate(v, -(tf.tilt + tf.pose_rot + rig.face_rot));
    let v = pt(v.x.clamp(-1.0, 1.0), v.y.clamp(-1.0, 1.0));
    if rig.look_down {
        pt(0.4 * v.x, v.y.max(0.85))
    } else {
        v
    }
}

fn anchors_of(rig: &Rig, tf: &Tf) -> BodyAnchors {
    if let Mode::Split { phase } = rig.mode {
        let (_, top, _) = split_extent(phase);
        let ms = split_scale(phase);
        let hand = map(&tf.body, pt(-BODY_R * ms, -40.0));
        let cup = map(&tf.item(Place::Ground { x: 0.0 }, CUP_HALF.1), PointF::default());
        return BodyAnchors {
            head_top: map(&tf.body, pt(0.0, top)),
            eyes: map(&tf.body, pt(0.0, FACE_Y * ms)),
            hand,
            cup,
            neck: map(&tf.body, pt(0.0, (BODY_CY + NECK_BELOW_CENTER) * ms)),
            head_w: 2.0 * BODY_R * tf.k * ms,
            rotation: up_angle(&tf.body),
        };
    }
    let tip = tf.tip(rig);
    let hand_local = rig.arms[rig.grip].map_or(pt(-BODY_R, -34.0), |a| a.hand);
    let cup = match rig.item {
        Some((kind, place)) => map(&tf.item(place, item_half_h(kind)), PointF::default()),
        None => map(&tf.body, rig.arms[RIGHT].map_or(pt(56.0, -36.0), |a| a.hand)),
    };
    BodyAnchors {
        head_top: map(&tip, pt(0.0, -TIP_LEN)),
        eyes: map(&tf.face(rig), PointF::default()),
        hand: map(&tf.body, hand_local),
        cup,
        neck: map(&tf.body, rig.body_c.offset(0.0, NECK_BELOW_CENTER)),
        head_w: 2.0 * BODY_R * tf.k * tf.sx,
        rotation: up_angle(&tip),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Split easter egg: three mini drops running around a circle, then merging back.

const SPLIT_ORBIT: (f32, f32) = (48.0, 18.0);
const SPLIT_LAPS: f32 = 3.0;

/// 0 merged .. 1 fully apart.
fn split_spread(phase: f32) -> f32 {
    let p = clamp01(phase);
    ease_in_out(p / 0.15).min(ease_in_out((1.0 - p) / 0.15))
}

fn split_scale(phase: f32) -> f32 {
    lerp(1.0, 0.5, split_spread(phase))
}

/// (half width, top, bottom) of the area the mini drops cover, local px.
fn split_extent(phase: f32) -> (f32, f32, f32) {
    let (sp, ms) = (split_spread(phase), split_scale(phase));
    (SPLIT_ORBIT.0 * sp + 58.0 * ms, -(GIOT_LOGICAL_HEIGHT * ms + SPLIT_ORBIT.1 * sp) - 2.0, SPLIT_ORBIT.1 * sp)
}

/// Feet point, facing (+1 / -1) and depth of each mini drop.
fn split_drops(phase: f32) -> [(PointF, f32, f32); 3] {
    let sp = split_spread(phase);
    [0.0, 1.0, 2.0].map(|i| {
        let th = TAU * (SPLIT_LAPS * phase + i / 3.0);
        let feet = pt(SPLIT_ORBIT.0 * sp * th.cos(), SPLIT_ORBIT.1 * sp * th.sin());
        let facing = if th.sin() > 0.0 && sp > 0.5 { -1.0 } else { 1.0 };
        (feet, facing, th.sin())
    })
}

// ---------------------------------------------------------------------------------------------------------------
// Drawing.

#[derive(Clone, Copy)]
struct Palette {
    light: Color,
    mid: Color,
    deep: Color,
    rim: Color,
    limb: Color,
    alpha: f32,
}

type Rgbf = (f32, f32, f32);

fn mix(a: Rgbf, b: Rgbf, t: f32) -> Rgbf {
    (lerp(a.0, b.0, t), lerp(a.1, b.1, t), lerp(a.2, b.2, t))
}

fn scale_rgb(a: Rgbf, k: f32) -> Rgbf {
    (a.0 * k, a.1 * k, a.2 * k)
}

impl Palette {
    fn new(base: Tint, saturation: f32, dry: f32, alpha: f32) -> Palette {
        let s = clamp01(finite_or(saturation, 1.0));
        let b = (f32::from(base.r) / 255.0, f32::from(base.g) / 255.0, f32::from(base.b) / 255.0);
        let grade = |c: Rgbf| {
            let lum = 0.299 * c.0 + 0.587 * c.1 + 0.114 * c.2;
            mix(mix((lum, lum, lum), c, s), (0.86, 0.9, 0.93), 0.3 * dry)
        };
        let col = |c: Rgbf, a: f32| {
            let c = grade(c);
            Color::from_rgba(clamp01(c.0), clamp01(c.1), clamp01(c.2), clamp01(a * alpha)).unwrap_or(Color::TRANSPARENT)
        };
        Palette {
            light: col(mix(b, (1.0, 1.0, 1.0), 0.62), 0.96),
            mid: col(b, 0.93),
            deep: col(scale_rgb(b, 0.8), 0.95),
            rim: col(scale_rgb(b, 0.5), 1.0),
            limb: col(mix(b, scale_rgb(b, 0.8), 0.45), 1.0),
            alpha,
        }
    }

    fn white(&self, a: f32) -> Color {
        Color::from_rgba(1.0, 1.0, 1.0, clamp01(a * self.alpha)).unwrap_or(Color::TRANSPARENT)
    }

    fn rgb(&self, c: (u8, u8, u8), a: f32) -> Color {
        Color::from_rgba8(c.0, c.1, c.2, (clamp01(a * self.alpha) * 255.0 + 0.5) as u8)
    }
}

struct Scene<'a> {
    tf: &'a Tf,
    pal: &'a Palette,
    expr: &'a ExpressionParams,
    t: f32,
    look: PointF,
    blink: f32,
    gloss: f32,
}

fn fill_opt(pm: &mut PixmapMut<'_>, path: Option<Path>, color: Color, ts: Transform) {
    if let Some(p) = path {
        fill(pm, &p, color, ts);
    }
}

fn stroke_pb(pm: &mut PixmapMut<'_>, pb: PathBuilder, color: Color, width: f32, ts: Transform) {
    if let Some(p) = pb.finish() {
        stroke(pm, &p, color, width, ts);
    }
}

impl Scene<'_> {
    fn figure(&self, pm: &mut PixmapMut<'_>, rig: &Rig, base: Transform) {
        if !rig.feet_front {
            self.feet(pm, rig, base);
        }
        self.arms(pm, &rig.arms, rig.body_c, base, true);
        self.body(pm, rig, base);
        self.face(pm, rig, base, self.expr, self.look);
    }

    fn limbs_front(&self, pm: &mut PixmapMut<'_>, rig: &Rig) {
        if rig.feet_front {
            self.feet(pm, rig, self.tf.body);
        }
        let ground_item = matches!(rig.item, Some((_, Place::Ground { .. })));
        if !ground_item {
            self.item(pm, rig);
        }
        self.arms(pm, &rig.arms, rig.body_c, self.tf.body, false);
        if ground_item {
            self.item(pm, rig);
        }
    }

    fn body(&self, pm: &mut PixmapMut<'_>, rig: &Rig, base: Transform) {
        let center = base.pre_translate(rig.body_c.x, rig.body_c.y);
        let tip = center.pre_rotate(rig.tip_angle.to_degrees());
        let Some(drop) = shape::teardrop(0.0, 0.0, BODY_R, TIP_LEN, TIP_BULGE) else { return };
        let r = BODY_R;
        let stops = vec![
            GradientStop::new(0.0, self.pal.light),
            GradientStop::new(0.5, self.pal.mid),
            GradientStop::new(1.0, self.pal.deep),
        ];
        let unrotate = Transform::from_rotate(-rig.tip_angle.to_degrees());
        let focus = Point::from_xy(-0.32 * r, -0.45 * r);
        match RadialGradient::new(focus, focus, 1.45 * r, stops, SpreadMode::Pad, unrotate) {
            Some(shader) => {
                let paint = Paint { shader, anti_alias: true, ..Paint::default() };
                pm.fill_path(&drop, &paint, tiny_skia::FillRule::Winding, tip, None);
            }
            None => fill(pm, &drop, self.pal.mid, tip),
        }
        let g = self.gloss;
        if g > 0.02 {
            let mut streak = PathBuilder::new();
            let rr = 0.74 * r;
            streak.move_to(rr * (PI * 1.02).cos(), rr * (PI * 1.02).sin());
            shape::arc(&mut streak, 0.0, 0.0, rr, rr, PI * 1.02, PI * 1.27);
            stroke_pb(pm, streak, self.pal.white(0.85 * g), 6.5, center);
            fill_opt(pm, shape::ellipse_at(-0.78 * r, 0.2 * r, 2.6, 2.6), self.pal.white(0.7 * g), center);
            let glint = tip.pre_translate(-0.24 * r, -1.08 * r).pre_rotate(-24.0);
            fill_opt(pm, shape::ellipse_at(0.0, 0.0, 2.8, 7.0), self.pal.white(0.8 * g), glint);
            let mut low = PathBuilder::new();
            let lr = 0.8 * r;
            low.move_to(lr * 0.35f32.cos(), lr * 0.35f32.sin());
            shape::arc(&mut low, 0.0, 0.0, lr, lr, 0.35, 1.2);
            stroke_pb(pm, low, self.pal.white(0.38 * g), 4.0, center);
        }
        stroke(pm, &drop, self.pal.rim, RIM_W, tip);
    }

    fn face(&self, pm: &mut PixmapMut<'_>, rig: &Rig, base: Transform, expr: &ExpressionParams, look: PointF) {
        let g = FaceGeom {
            center: PointF::default(),
            eye_dx: EYE_DX,
            eye_r: EYE_R,
            mouth_dy: MOUTH_DY,
            rotation: 0.0,
            ink: self.pal.rgb(INK, 1.0),
        };
        let ts = face_space(base, rig, self.tf.sx, self.tf.sy);
        draw_face_with(pm, &g, expr, look, self.blink, self.t, ts, self.pal.alpha);
    }

    fn feet(&self, pm: &mut PixmapMut<'_>, rig: &Rig, base: Transform) {
        for f in rig.feet.iter().flatten() {
            if let Some(hip) = f.hip {
                let mut leg = PathBuilder::new();
                leg.move_to(hip.x, hip.y);
                leg.line_to(f.at.x, f.at.y);
                if let Some(path) = leg.finish() {
                    stroke(pm, &path, self.pal.rim, 8.0 + 2.0 * LIMB_RIM_W, base);
                    stroke(pm, &path, self.pal.limb, 8.0, base);
                }
            }
            let ts = base.pre_translate(f.at.x, f.at.y).pre_rotate(f.angle.to_degrees());
            if let Some(path) = shape::ellipse_at(0.0, 0.0, 11.5, 6.5) {
                fill(pm, &path, self.pal.limb, ts);
                stroke(pm, &path, self.pal.rim, LIMB_RIM_W, ts);
            }
        }
    }

    /// A hand reaching in front of the body shows only a forearm stub, so arms never cross the belly like a bar.
    fn arms(&self, pm: &mut PixmapMut<'_>, arms: &[Option<Arm>; 2], body_c: PointF, base: Transform, behind: bool) {
        let path = |a: &Arm| {
            let len = a.hand.dist(a.shoulder);
            let in_front = a.hand.dist(body_c) < BODY_R - 6.0 && len > FOREARM;
            let from = if in_front {
                let k = FOREARM / len;
                pt(a.hand.x + (a.shoulder.x - a.hand.x) * k, a.hand.y + (a.shoulder.y - a.hand.y) * k)
            } else {
                a.shoulder
            };
            let mut pb = PathBuilder::new();
            pb.move_to(from.x, from.y);
            pb.line_to(a.hand.x, a.hand.y);
            pb.finish()
        };
        let hand_r = |a: &Arm| if a.palm { PALM_R } else { HAND_R };
        let layer = || arms.iter().flatten().filter(|a| a.behind == behind);
        for a in layer() {
            if let Some(p) = path(a) {
                stroke(pm, &p, self.pal.rim, ARM_W + 2.0 * LIMB_RIM_W, base);
            }
            fill_opt(pm, shape::ellipse_at(a.hand.x, a.hand.y, hand_r(a) + LIMB_RIM_W, hand_r(a) + LIMB_RIM_W), self.pal.rim, base);
        }
        for a in layer() {
            if let Some(p) = path(a) {
                stroke(pm, &p, self.pal.limb, ARM_W, base);
            }
            let r = hand_r(a);
            fill_opt(pm, shape::ellipse_at(a.hand.x, a.hand.y, r, r), self.pal.limb, base);
            fill_opt(pm, shape::ellipse_at(a.hand.x - 0.3 * r, a.hand.y - 0.35 * r, 0.3 * r, 0.22 * r), self.pal.white(0.55), base);
        }
    }

    fn item(&self, pm: &mut PixmapMut<'_>, rig: &Rig) {
        let Some((kind, place)) = rig.item else { return };
        let ts = self.tf.item(place, item_half_h(kind));
        draw_item(pm, ts, kind, self.t, self.pal);
        let spout = match kind {
            HeldProp::Cup => pt(CUP_HALF.0, -CUP_HALF.1),
            HeldProp::WateringCan => pt(31.0 * ITEM_SCALE, -15.0 * ITEM_SCALE),
            HeldProp::Fruit(_) | HeldProp::Seed => return,
        };
        if rig.pour {
            self.pour(pm, map(&ts, spout));
        }
    }

    /// Drops falling from a tilted can or cup lip at `from` (pixmap px).
    fn pour(&self, pm: &mut PixmapMut<'_>, from: PointF) {
        let k = self.tf.k;
        for i in 0..3 {
            let u = (2.2 * self.t + i as f32 / 3.0).fract();
            let (x, y) = (from.x + self.tf.flip * (2.0 + 3.0 * u) * k, from.y + (4.0 + 24.0 * u) * k);
            let a = (1.0 - u) * clamp01(u / 0.1);
            if let Some(p) = shape::teardrop(x, y, 2.6 * k, 6.0 * k, 0.2) {
                fill(pm, &p, self.pal.rgb((120, 200, 255), 0.9 * a), Transform::identity());
            }
        }
    }

    fn puddle(&self, pm: &mut PixmapMut<'_>, e: f32) {
        let spread = 1.0 - e;
        if spread <= 0.01 {
            return;
        }
        let ring = shape::ellipse_at(0.0, -3.0, 20.0 + 70.0 * spread, 2.5 + 6.0 * spread);
        if let Some(p) = ring {
            fill(pm, &p, self.pal.mid, self.tf.ground);
            stroke(pm, &p, self.pal.rim, RIM_W * 0.8, self.tf.ground);
        }
        for (i, side) in [(0.0f32, -1.0f32), (1.0, 1.0), (2.0, 1.0)] {
            let x = side * (62.0 - 14.0 * i) * spread + side * 8.0;
            let y = -4.0 - 18.0 * e - 6.0 * i;
            if let Some(p) = shape::teardrop(x, y, 3.2, 7.0, 0.2) {
                fill(pm, &p, self.pal.mid, self.tf.ground);
                stroke(pm, &p, self.pal.rim, 1.4, self.tf.ground);
            }
        }
    }

    fn split(&self, pm: &mut PixmapMut<'_>, rig: &Rig, phase: f32) {
        let ms = split_scale(phase);
        let mut drops = split_drops(phase);
        drops.sort_by(|a, b| a.2.total_cmp(&b.2));
        let sp = split_spread(phase);
        let mini = |facing: f32, step: f32| {
            let mut r = Rig::upright(self.t);
            let (s, c) = (TAU * step).sin_cos();
            let (st, lift) = (7.0 * sp, 7.0 * sp);
            r.feet = [foot(-17.0 + st * c, -5.5 - lift * s.max(0.0), 0.2), foot(17.0 - st * c, -5.5 - lift * (-s).max(0.0), -0.2)];
            r.tip_angle = -0.2 * sp;
            r.arms = [arm(-44.0, -44.0, -56.0 - 4.0 * c * sp, -30.0 + 3.0 * s * sp), arm(44.0, -44.0, 56.0 + 4.0 * c * sp, -32.0 - 3.0 * s * sp)];
            r.item = None;
            r.face_c.x += turn_offset(EYE_DX, EYE_R, self.expr.turn);
            (r, facing)
        };
        let cup_drawn = |pm: &mut PixmapMut<'_>| self.item(pm, rig);
        let mut cup_done = false;
        for (i, (feet, facing, depth)) in drops.iter().enumerate() {
            if !cup_done && *depth >= 0.0 {
                cup_drawn(pm);
                cup_done = true;
            }
            let (r, facing) = mini(*facing, phase * 14.0 + i as f32 * 0.33);
            let base = self.tf.body.pre_translate(feet.x, feet.y).pre_scale(ms * facing, ms);
            self.feet(pm, &r, base);
            self.body(pm, &r, base);
            let look = pt(self.look.x * facing, self.look.y);
            self.face(pm, &r, base, self.expr, look);
            self.arms(pm, &r.arms, r.body_c, base, false);
        }
        if !cup_done {
            cup_drawn(pm);
        }
    }
}

const CUP_GLASS: (u8, u8, u8) = (232, 246, 255);
const CUP_LINE: (u8, u8, u8) = (70, 122, 166);
const WATER: (u8, u8, u8) = (96, 190, 255);

/// Held prop in its own upright frame (origin = center, logical px).
fn draw_item(pm: &mut PixmapMut<'_>, ts: Transform, kind: HeldProp, t: f32, pal: &Palette) {
    let poly = |pts: &[(f32, f32)]| {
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
    };
    let ts = match kind {
        HeldProp::Cup => ts,
        HeldProp::Seed => ts.pre_scale(SEED_SCALE, SEED_SCALE),
        HeldProp::WateringCan | HeldProp::Fruit(_) => ts.pre_scale(ITEM_SCALE, ITEM_SCALE),
    };
    let shade = |pm: &mut PixmapMut<'_>, path: Option<Path>, body: (u8, u8, u8), ink: (u8, u8, u8), w: f32| {
        if let Some(p) = path {
            fill(pm, &p, pal.rgb(body, 1.0), ts);
            stroke(pm, &p, pal.rgb(ink, 1.0), w, ts);
        }
    };
    match kind {
        HeldProp::Cup => {
            let (w, h) = CUP_HALF;
            let glass = poly(&[(-w, -h), (w, -h), (0.78 * w, h), (-0.78 * w, h)]);
            if let Some(p) = &glass {
                fill(pm, p, pal.rgb(CUP_GLASS, 0.55), ts);
            }
            let water = poly(&[(-0.9 * w, -0.1 * h), (0.9 * w, -0.1 * h), (0.72 * w, 0.88 * h), (-0.72 * w, 0.88 * h)]);
            fill_opt(pm, water, pal.rgb(WATER, 0.88), ts);
            fill_opt(pm, shape::ellipse_at(0.0, -0.1 * h, 0.9 * w, 2.0), pal.rgb((190, 236, 255), 0.95), ts);
            if let Some(p) = &glass {
                stroke(pm, p, pal.rgb(CUP_LINE, 1.0), 1.8, ts);
            }
            if let Some(p) = shape::ellipse_at(0.0, -h, w, 2.4) {
                stroke(pm, &p, pal.rgb(CUP_LINE, 1.0), 1.4, ts);
            }
            let mut shine = PathBuilder::new();
            shine.move_to(-0.62 * w, -0.6 * h);
            shine.line_to(-0.5 * w, 0.6 * h);
            stroke_pb(pm, shine, pal.white(0.85), 2.2, ts);
        }
        HeldProp::WateringCan => {
            let (can, ink) = ((96, 192, 170), (38, 112, 100));
            let mut handle = PathBuilder::new();
            handle.move_to(-11.0, -9.0);
            handle.cubic_to(-12.0, -24.0, 6.0, -24.0, 5.0, -9.0);
            if let Some(p) = handle.finish() {
                stroke(pm, &p, pal.rgb(ink, 1.0), 5.6, ts);
                stroke(pm, &p, pal.rgb(can, 1.0), 3.2, ts);
            }
            shade(pm, poly(&[(8.0, 2.0), (27.0, -17.0), (31.0, -12.0), (11.0, 9.0)]), can, ink, 1.6);
            let rose = ts.pre_translate(30.0, -15.5).pre_rotate(-45.0);
            if let Some(p) = shape::ellipse_at(0.0, 0.0, 3.5, 5.5) {
                fill(pm, &p, pal.rgb(can, 1.0), rose);
                stroke(pm, &p, pal.rgb(ink, 1.0), 1.4, rose);
            }
            shade(pm, rounded_rect(&RectF::new(-15.0, -10.0, 12.0, 12.0), 4.5), can, ink, 1.8);
            fill_opt(pm, rounded_rect(&RectF::new(-15.0, -1.0, 12.0, 3.5), 1.0), pal.rgb((150, 222, 204), 1.0), ts);
            let mut glint = PathBuilder::new();
            glint.move_to(-11.0, -6.0);
            glint.line_to(-11.0, 7.0);
            stroke_pb(pm, glint, pal.white(0.7), 2.0, ts);
        }
        HeldProp::Fruit(plant) => draw_fruit(pm, ts, plant, t, pal),
        HeldProp::Seed => {
            shade(pm, shape::teardrop(0.0, 2.0, 4.2, 8.0, 0.4), (156, 104, 52), (96, 60, 26), 1.4);
            fill_opt(pm, shape::ellipse_at(-1.4, 0.4, 1.1, 1.8), pal.white(0.7), ts);
            let tw = (3.0 * t).sin().max(0.0);
            if tw > 0.05 {
                fill_opt(pm, shape::sparkle(7.0, -7.0, 4.0 * tw), pal.rgb((255, 244, 170), 1.0), ts);
            }
        }
    }
}

fn draw_fruit(pm: &mut PixmapMut<'_>, ts: Transform, plant: PlantKind, t: f32, pal: &Palette) {
    let shade = |pm: &mut PixmapMut<'_>, path: Option<Path>, body: (u8, u8, u8), ink: (u8, u8, u8), w: f32, ts: Transform| {
        if let Some(p) = path {
            fill(pm, &p, pal.rgb(body, 1.0), ts);
            stroke(pm, &p, pal.rgb(ink, 1.0), w, ts);
        }
    };
    let glint = |pm: &mut PixmapMut<'_>, x: f32, y: f32| fill_opt(pm, shape::ellipse_at(x, y, 2.2, 1.6), pal.white(0.8), ts);
    match plant {
        PlantKind::Watermelon => {
            shade(pm, shape::ellipse_at(0.0, 0.0, 12.5, 10.5), (84, 178, 86), (34, 104, 48), 1.6, ts);
            let mut stripes = PathBuilder::new();
            for x in [-6.0f32, 0.0, 6.0] {
                stripes.move_to(x * 1.1, -9.5);
                stripes.quad_to(x * 1.6 + 1.0, 0.0, x * 1.1, 9.5);
            }
            stroke_pb(pm, stripes, pal.rgb((40, 120, 56), 1.0), 2.2, ts);
            glint(pm, -6.0, -5.0);
        }
        PlantKind::Orange => {
            shade(pm, shape::ellipse_at(0.0, 1.0, 10.5, 10.0), (255, 160, 42), (206, 110, 22), 1.6, ts);
            shade(pm, shape::ellipse_at(4.0, -9.5, 5.0, 2.4), (96, 176, 76), (52, 120, 50), 1.2, ts.pre_rotate_at(-25.0, 4.0, -9.5));
            for (x, y) in [(3.0f32, 3.0f32), (-2.0, 6.0), (5.0, -2.0)] {
                fill_opt(pm, shape::ellipse_at(x, y, 0.8, 0.8), pal.rgb((224, 128, 30), 1.0), ts);
            }
            glint(pm, -4.5, -3.5);
        }
        PlantKind::Strawberry => {
            let mut berry = PathBuilder::new();
            berry.move_to(0.0, 12.0);
            berry.cubic_to(-8.0, 8.0, -12.0, -2.0, -9.0, -6.0);
            berry.cubic_to(-6.0, -10.0, 6.0, -10.0, 9.0, -6.0);
            berry.cubic_to(12.0, -2.0, 8.0, 8.0, 0.0, 12.0);
            berry.close();
            shade(pm, berry.finish(), (236, 62, 82), (164, 30, 50), 1.6, ts);
            for (x, y) in [(-4.0f32, -2.0f32), (2.0, -3.0), (5.0, 2.0), (-2.0, 4.0), (1.0, 8.0), (-6.0, 3.0)] {
                fill_opt(pm, shape::ellipse_at(x, y, 0.9, 1.3), pal.rgb((255, 226, 120), 1.0), ts);
            }
            shade(pm, shape::star(0.0, -8.5, 6.5, 2.5, 0.0, 5), (92, 180, 80), (48, 120, 50), 1.2, ts);
        }
        PlantKind::Sunflower => {
            let spin = 0.15 * (1.2 * t).sin();
            for i in 0..10 {
                let petal = ts.pre_rotate((spin + i as f32 * TAU / 10.0).to_degrees());
                shade(pm, shape::ellipse_at(0.0, -8.5, 3.2, 5.0), (255, 206, 42), (214, 150, 20), 1.0, petal);
            }
            shade(pm, shape::ellipse_at(0.0, 0.0, 6.0, 6.0), (124, 78, 32), (82, 48, 18), 1.2, ts);
            for (x, y) in [(-2.0f32, -2.0f32), (2.0, -1.0), (0.0, 2.5), (-2.5, 1.5), (2.5, 2.0)] {
                fill_opt(pm, shape::ellipse_at(x, y, 0.8, 0.8), pal.rgb((60, 34, 12), 1.0), ts);
            }
        }
        PlantKind::Cactus => {
            shade(pm, shape::ellipse_at(0.0, 1.0, 8.5, 11.0), (240, 92, 152), (176, 46, 104), 1.6, ts);
            for (x, y) in [(-4.0f32, -5.0f32), (4.0, -3.0), (-3.0, 4.0), (3.5, 6.0)] {
                fill_opt(pm, shape::ellipse_at(x, y, 1.1, 1.1), pal.rgb((255, 236, 170), 1.0), ts);
            }
            let mut tufts = PathBuilder::new();
            for x in [-4.0f32, 0.0, 4.0] {
                tufts.move_to(x * 0.6, -9.0);
                tufts.line_to(x, -14.0);
            }
            stroke_pb(pm, tufts, pal.rgb((92, 176, 80), 1.0), 2.4, ts);
            glint(pm, -3.5, -2.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::accessory::AccessoryKind;
    use crate::character::expression::{params, Expression};
    use tiny_skia::Pixmap;

    const POSES: [Pose; 20] = [
        Pose::Stand,
        Pose::Walk { phase: 0.3 },
        Pose::Run { phase: 0.6 },
        Pose::Sit { swing: 0.2 },
        Pose::LieDown,
        Pose::Hang,
        Pose::Held { swing: 0.4 },
        Pose::Fall,
        Pose::Jump,
        Pose::Squashed { amount: 1.0 },
        Pose::Puddle { regroup: 0.0 },
        Pose::Stretch { phase: 0.5 },
        Pose::Drink { phase: 0.3 },
        Pose::Water { phase: 0.25 },
        Pose::Wave { phase: 0.3 },
        Pose::HighFive,
        Pose::Hug,
        Pose::Sleep,
        Pose::Clap { phase: 0.1 },
        Pose::Split { phase: 0.5 },
    ];

    fn dp(pose: Pose, e: Expression, scale: f32) -> DrawParams<'static> {
        DrawParams {
            pose,
            expr: params(e),
            t: 0.7,
            look: PointF::new(0.3, -0.2),
            blink: 0.0,
            squash: 1.0,
            rotation: 0.0,
            flip_x: false,
            plumpness: 1.0,
            accessories: &[],
            held: None,
            tint: None,
            dissolve: 0.0,
            scale,
            talking: false,
            leaving: false,
        }
    }

    /// Layer rect of an upright actor: art box plus margin around the feet.
    fn layer_box(feet: PointF, scale: f32) -> RectF {
        let g = GiotCharacter::new();
        let (w, h) = g.logical_size();
        let m = g.logical_margin();
        RectF::new(feet.x - (w / 2.0 + m) * scale, feet.y - (h + m) * scale, feet.x + (w / 2.0 + m) * scale, feet.y + m * scale)
    }

    fn mirrored_vertically(b: RectF, feet: PointF) -> RectF {
        RectF::new(b.left, 2.0 * feet.y - b.bottom, b.right, 2.0 * feet.y - b.top)
    }

    fn inside(outer: &RectF, r: &RectF) -> bool {
        r.left >= outer.left - 0.01 && r.top >= outer.top - 0.01 && r.right <= outer.right + 0.01 && r.bottom <= outer.bottom + 0.01
    }

    fn render(p: &DrawParams<'_>) -> (Pixmap, PointF) {
        let upright = layer_box(PointF::default(), p.scale);
        let b = if p.pose == Pose::Hang { mirrored_vertically(upright, PointF::default()) } else { upright };
        let mut pm = Pixmap::new(b.width().ceil() as u32, b.height().ceil() as u32).unwrap();
        let feet = PointF::new(-b.left, -b.top);
        GiotCharacter::new().draw(&mut pm.as_mut(), feet, p);
        (pm, feet)
    }

    fn alpha_at(pm: &Pixmap, p: PointF) -> u8 {
        let (x, y) = (p.x.floor() as i64, p.y.floor() as i64);
        if x < 0 || y < 0 || x >= pm.width() as i64 || y >= pm.height() as i64 {
            return 0;
        }
        pm.data()[((y as u32 * pm.width() + x as u32) * 4 + 3) as usize]
    }

    #[test]
    fn regions_and_anchors_stay_in_the_layer_box() {
        let g = GiotCharacter::new();
        let feet = PointF::new(400.0, 600.0);
        for scale in [0.5, 1.0, 1.5, 2.25, 3.0] {
            for pose in POSES {
                for (plump, flip, squash) in [(1.0, false, 1.0), (PLUMPNESS_MIN, true, 0.5), (1.0, true, 1.3)] {
                    let mut p = dp(pose, Expression::Happy, scale);
                    (p.plumpness, p.flip_x, p.squash) = (plump, flip, squash);
                    let upright = layer_box(feet, scale);
                    let bx = if pose == Pose::Hang { mirrored_vertically(upright, feet) } else { upright };
                    let h = g.hit_regions(feet, &p);
                    for r in [h.head, h.body, h.cup, h.hand].into_iter().flatten() {
                        assert!(inside(&bx, &r), "{pose:?} scale {scale}: region {r:?} outside {bx:?}");
                    }
                    let a = g.anchors(feet, &p);
                    for q in [a.head_top, a.eyes, a.hand, a.cup, a.neck] {
                        assert!(bx.contains(q), "{pose:?} scale {scale}: anchor {q:?} outside {bx:?}");
                    }
                    assert!(a.head_w > 0.0);
                }
            }
        }
    }

    #[test]
    fn head_and_body_always_present_hand_only_when_raised() {
        let g = GiotCharacter::new();
        for pose in POSES {
            let h = g.hit_regions(PointF::new(100.0, 200.0), &dp(pose, Expression::Neutral, 1.0));
            assert!(h.head.is_some() && h.body.is_some(), "{pose:?}");
            let raised = matches!(pose, Pose::HighFive | Pose::Wave { .. });
            assert_eq!(h.hand.is_some(), raised, "{pose:?}");
        }
    }

    #[test]
    fn cup_region_follows_held_prop_and_hands() {
        let g = GiotCharacter::new();
        let feet = PointF::new(100.0, 200.0);
        for pose in POSES {
            let mut p = dp(pose, Expression::Happy, 1.0);
            assert!(g.hit_regions(feet, &p).cup.is_some(), "{pose:?} default cup");
            p.held = Some(HeldProp::Cup);
            assert!(g.hit_regions(feet, &p).cup.is_some(), "{pose:?} explicit cup");
            for held in [HeldProp::WateringCan, HeldProp::Seed, HeldProp::Fruit(PlantKind::Orange)] {
                p.held = Some(held);
                assert!(g.hit_regions(feet, &p).cup.is_none(), "{pose:?} {held:?}");
            }
            for e in [Expression::Shy, Expression::Pleading, Expression::Moved] {
                assert!(g.hit_regions(feet, &dp(pose, e, 1.0)).cup.is_none(), "{pose:?} {e:?}");
            }
        }
    }

    #[test]
    fn hit_priority_on_the_drawn_parts() {
        let g = GiotCharacter::new();
        let feet = PointF::new(200.0, 300.0);
        let p = dp(Pose::HighFive, Expression::Happy, 1.0);
        let h = g.hit_regions(feet, &p);
        let a = g.anchors(feet, &p);
        assert_eq!(h.hit(a.cup), Some(super::super::Region::Cup));
        assert_eq!(h.hit(a.hand), Some(super::super::Region::Hand));
        assert_eq!(h.hit(a.head_top.offset(0.0, 12.0)), Some(super::super::Region::Head));
        assert_eq!(h.hit(feet.offset(0.0, -20.0)), Some(super::super::Region::Body));
        assert_eq!(h.hit(feet.offset(0.0, -400.0)), None);
    }

    #[test]
    fn anchors_land_on_drawn_pixels() {
        let g = GiotCharacter::new();
        for scale in [1.0, 2.0] {
            for pose in [Pose::Stand, Pose::HighFive, Pose::Wave { phase: 0.2 }, Pose::Sit { swing: 0.0 }, Pose::Hang, Pose::Jump] {
                let p = dp(pose, Expression::Neutral, scale);
                let (pm, feet) = render(&p);
                let a = g.anchors(feet, &p);
                assert!(alpha_at(&pm, a.cup) > 100, "{pose:?} cup anchor not on the cup");
                assert!(alpha_at(&pm, a.hand) > 100, "{pose:?} hand anchor not on a hand");
                assert!(alpha_at(&pm, a.eyes) > 100, "{pose:?} eyes anchor off the body");
                assert!(alpha_at(&pm, a.neck) > 100, "{pose:?} neck anchor off the body");
                let toward_body = if pose == Pose::Hang { -3.0 } else { 3.0 } * scale;
                assert!(alpha_at(&pm, a.head_top.offset(0.0, toward_body)) > 100, "{pose:?} head top not on the tip");
                assert_eq!(alpha_at(&pm, a.head_top.offset(0.0, -2.0 * toward_body)), 0, "{pose:?} art above the head top");
            }
        }
    }

    #[test]
    fn corners_are_transparent_for_click_through() {
        for pose in POSES {
            for e in Expression::ALL {
                let (pm, _) = render(&dp(pose, e, 1.0));
                let (w, h) = (pm.width() as f32 - 1.0, pm.height() as f32 - 1.0);
                for c in [PointF::new(0.0, 0.0), PointF::new(w, 0.0), PointF::new(0.0, h), PointF::new(w, h)] {
                    assert_eq!(alpha_at(&pm, c), 0, "{pose:?} {e:?} corner {c:?}");
                }
            }
        }
    }

    #[test]
    fn accessories_fit_the_layer_box_even_fully_stretched() {
        for a in AccessoryKind::ALL {
            for (pose, squash) in [(Pose::Jump, 1.4), (Pose::Stretch { phase: 0.5 }, 1.3), (Pose::Squashed { amount: 1.0 }, 0.3)] {
                for scale in [1.0, 2.0] {
                    let p = DrawParams { squash, accessories: std::slice::from_ref(&a), ..dp(pose, Expression::Happy, scale) };
                    let (pm, _) = render(&p);
                    let (w, h) = (pm.width(), pm.height());
                    let edge = |x: u32, y: u32| pm.data()[((y * w + x) * 4 + 3) as usize];
                    assert!((0..w).all(|x| edge(x, 0) == 0 && edge(x, h - 1) == 0), "{a:?} {pose:?} touches top/bottom");
                    assert!((0..h).all(|y| edge(0, y) == 0 && edge(w - 1, y) == 0), "{a:?} {pose:?} touches a side");
                }
            }
        }
    }

    fn painted_rows(pm: &Pixmap) -> (u32, u32) {
        let w = pm.width();
        let rows: Vec<u32> =
            pm.data().chunks_exact(4).enumerate().filter(|(_, px)| px[3] > 128).map(|(i, _)| i as u32 / w).collect();
        (rows.iter().copied().min().unwrap_or(0), rows.iter().copied().max().unwrap_or(0))
    }

    fn mean_saturation(pm: &Pixmap) -> f32 {
        let (mut sum, mut n) = (0.0f32, 0.0f32);
        for px in pm.data().chunks_exact(4).filter(|px| px[3] > 200) {
            let (mx, mn) = (px[0].max(px[1]).max(px[2]) as f32, px[0].min(px[1]).min(px[2]) as f32);
            sum += if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
            n += 1.0;
        }
        sum / n.max(1.0)
    }

    #[test]
    fn plumpness_shrinks_and_pales_but_never_vanishes() {
        let full = dp(Pose::Stand, Expression::Neutral, 1.0);
        let dry = DrawParams { plumpness: PLUMPNESS_MIN, ..full };
        let (a, b) = (render(&full).0, render(&dry).0);
        let (ta, ba) = painted_rows(&a);
        let (tb, bb) = painted_rows(&b);
        let ratio = (bb - tb) as f32 / (ba - ta) as f32;
        assert!((ratio - PLUMPNESS_MIN).abs() < 0.05, "height ratio {ratio}");
        assert!(mean_saturation(&b) < mean_saturation(&a) - 0.05);
        let below = DrawParams { plumpness: 0.1, ..full };
        assert_eq!(render(&below).0.data(), b.data(), "clamped at PLUMPNESS_MIN");
    }

    #[test]
    fn sad_deflates_and_withered_is_pale() {
        let g = GiotCharacter::new();
        let feet = PointF::new(100.0, 200.0);
        let top = |e| g.anchors(feet, &DrawParams { t: 0.0, ..dp(Pose::Stand, e, 1.0) }).head_top.y;
        assert!(top(Expression::Sad) > top(Expression::Neutral) + 10.0);
        let sat = |e| mean_saturation(&render(&dp(Pose::Stand, e, 1.0)).0);
        assert!(sat(Expression::Withered) < sat(Expression::Neutral) - 0.1);
    }

    #[test]
    fn alive_breathing_blink_and_gaze() {
        let p = dp(Pose::Stand, Expression::Neutral, 1.0);
        assert_ne!(render(&p).0.data(), render(&DrawParams { t: 1.35, ..p }).0.data(), "breathing");
        assert_ne!(render(&p).0.data(), render(&DrawParams { blink: 1.0, ..p }).0.data(), "blink");
        let left = render(&DrawParams { look: PointF::new(-1.0, 0.0), ..p }).0;
        let right = render(&DrawParams { look: PointF::new(1.0, 0.0), ..p }).0;
        assert_ne!(left.data(), right.data(), "gaze");
        let g = GiotCharacter::new();
        let feet = PointF::new(100.0, 200.0);
        let flipped = DrawParams { flip_x: true, ..p };
        assert!((g.anchors(feet, &flipped).cup.x - feet.x) < 0.0 && (g.anchors(feet, &p).cup.x - feet.x) > 0.0);
        let rolled = g.anchors(feet, &DrawParams { rotation: PI / 2.0, ..p });
        assert!(rolled.head_top.x > feet.x + 100.0 && (rolled.rotation - PI / 2.0).abs() < 0.1);
        let squashed = g.anchors(feet, &DrawParams { squash: 0.6, ..p });
        assert!(squashed.head_top.y > g.anchors(feet, &p).head_top.y + 30.0);
        let hang = g.anchors(feet, &dp(Pose::Hang, Expression::Neutral, 1.0));
        assert!(hang.head_top.y > feet.y + 100.0 && hang.hand.y < feet.y);
    }

    #[test]
    fn visitor_tint_recolors_the_body() {
        let p = dp(Pose::Stand, Expression::Neutral, 1.0);
        let pink = DrawParams { tint: Some(Tint { r: 255, g: 140, b: 185 }), ..p };
        let (a, b) = (render(&p).0, render(&pink).0);
        let red_minus_blue = |pm: &Pixmap| pm.data().chunks_exact(4).filter(|px| px[3] > 200).map(|px| px[0] as i64 - px[2] as i64).sum::<i64>();
        assert!(red_minus_blue(&b) > red_minus_blue(&a));
    }

    fn lit(pm: &Pixmap) -> usize {
        pm.data().chunks_exact(4).filter(|px| px[3] > 0).count()
    }

    #[test]
    fn every_pose_expression_prop_and_accessory_draws() {
        let props = [None, Some(HeldProp::WateringCan), Some(HeldProp::Seed)]
            .into_iter()
            .chain(PlantKind::ALL.iter().map(|k| Some(HeldProp::Fruit(*k))));
        for held in props {
            for pose in POSES {
                let p = DrawParams { held, ..dp(pose, Expression::Happy, 1.0) };
                assert!(lit(&render(&p).0) > 2000, "{pose:?} {held:?}");
            }
        }
        let bare = render(&dp(Pose::Stand, Expression::Happy, 1.0)).0;
        for a in AccessoryKind::ALL {
            for e in Expression::ALL {
                let p = DrawParams { accessories: std::slice::from_ref(&a), ..dp(Pose::Stand, e, 1.0) };
                assert!(lit(&render(&p).0) > 2000, "{a:?} {e:?}");
            }
            let p = DrawParams { accessories: std::slice::from_ref(&a), ..dp(Pose::Stand, Expression::Happy, 1.0) };
            assert_ne!(render(&p).0.data(), bare.data(), "{a:?} invisible");
        }
    }

    #[test]
    fn watering_always_tilts_and_pours() {
        for i in 0..=20 {
            let r = rig(&dp(Pose::Water { phase: i as f32 / 20.0 }, Expression::Happy, 1.0));
            let tilt = match r.item {
                Some((_, Place::Hand { angle, .. })) => angle,
                other => panic!("watering holds nothing in hand: {other:?}"),
            };
            assert!(r.pour && tilt >= 0.3, "phase {i}/20: tilt {tilt}");
        }
        for pose in POSES.into_iter().filter(|p| !matches!(p, Pose::Water { .. })) {
            assert!(!rig(&dp(pose, Expression::Happy, 1.0)).pour, "{pose:?}");
        }
    }

    #[test]
    fn held_props_and_pouring_stay_inside_the_layer_box() {
        let held = [None, Some(HeldProp::WateringCan), Some(HeldProp::Seed)]
            .into_iter()
            .chain(PlantKind::ALL.iter().map(|k| Some(HeldProp::Fruit(*k))));
        let watering = (0..10).map(|i| Pose::Water { phase: i as f32 / 10.0 });
        let poses: Vec<Pose> = POSES.into_iter().chain(watering).collect();
        for held in held {
            for pose in &poses {
                for (scale, t) in [(1.0, 0.7), (2.0, 1.13)] {
                    let (pm, _) = render(&DrawParams { held, t, ..dp(*pose, Expression::Happy, scale) });
                    let (w, h) = (pm.width(), pm.height());
                    let edge = |x: u32, y: u32| pm.data()[((y * w + x) * 4 + 3) as usize];
                    let clear = (0..w).all(|x| edge(x, 0) == 0 && edge(x, h - 1) == 0) && (0..h).all(|y| edge(0, y) == 0 && edge(w - 1, y) == 0);
                    assert!(clear, "{pose:?} {held:?} scale {scale} touches the layer edge");
                }
            }
        }
    }

    #[test]
    fn sulky_turns_half_away() {
        let g = GiotCharacter::new();
        let feet = PointF::new(300.0, 300.0);
        let sulky = dp(Pose::Stand, Expression::Sulky, 1.0);
        let (front, turned) = (g.anchors(feet, &dp(Pose::Stand, Expression::Neutral, 1.0)), g.anchors(feet, &sulky));
        assert!(turned.eyes.x > front.eyes.x + 25.0, "face toward the side: {} vs {}", turned.eyes.x, front.eyes.x);
        assert!(turned.hand.x > front.hand.x + 20.0, "near arm comes in over the front");
        assert!(rig(&sulky).arms[RIGHT].is_some_and(|a| a.behind), "cup arm tucks behind the body");
        let mirrored = g.anchors(feet, &DrawParams { flip_x: true, ..sulky });
        assert!((mirrored.eyes.x - feet.x + turned.eyes.x - feet.x).abs() < 0.5, "flip mirrors the turn");
        let (pm, at) = render(&sulky);
        assert!(alpha_at(&pm, g.anchors(at, &sulky).eyes) > 100, "turned face stays on the body");
    }

    #[test]
    fn split_runs_apart_then_merges() {
        let g = GiotCharacter::new();
        let feet = PointF::new(300.0, 300.0);
        let width = |phase| {
            let h = g.hit_regions(feet, &dp(Pose::Split { phase }, Expression::Laughing, 1.0));
            h.body.map_or(0.0, |r| r.width())
        };
        assert!(width(0.5) > width(0.0) + 20.0);
        assert!((width(1.0) - width(0.0)).abs() < 1.0);
    }

    #[test]
    fn garbage_params_never_panic() {
        let g = GiotCharacter::new();
        let mut pm = Pixmap::new(64, 64).unwrap();
        for v in [f32::NAN, f32::INFINITY, -f32::INFINITY, -1.0, 0.0, 1e9] {
            let mut p = dp(Pose::Squashed { amount: v }, Expression::Dizzy, 1.0);
            (p.t, p.blink, p.squash, p.rotation, p.plumpness, p.dissolve) = (v, v, v, v, v, v);
            p.look = PointF::new(v, v);
            g.draw(&mut pm.as_mut(), PointF::new(32.0, 60.0), &p);
            assert!(g.hit_regions(PointF::new(32.0, 60.0), &p).body.is_some());
            assert!(g.anchors(PointF::new(32.0, 60.0), &p).head_w.is_finite());
            p.scale = v;
            g.draw(&mut pm.as_mut(), PointF::new(v, 60.0), &p);
            let h = g.hit_regions(PointF::new(32.0, 60.0), &p);
            assert!(h.head.is_some() && h.body.is_some());
        }
    }

    #[test]
    #[ignore]
    fn render_sheet() {
        sheet::write_all();
    }

    mod sheet {
        use super::*;
        use crate::render::particles::{draw as particle, draw_burst, burst_duration};
        use crate::render::save_png_sheet;

        const CELL: (u32, u32) = (232, 250);

        struct Grid {
            pm: Pixmap,
            cols: u32,
            scale: f32,
        }

        impl Grid {
            fn new(cols: u32, rows: u32, scale: f32, dark: bool) -> Grid {
                let (cw, ch) = cell(scale);
                let mut pm = Pixmap::new(cols * cw, rows * ch).unwrap();
                pm.fill(if dark { Color::from_rgba8(43, 47, 54, 255) } else { Color::from_rgba8(236, 241, 245, 255) });
                Grid { pm, cols, scale }
            }

            fn feet(&self, i: u32) -> PointF {
                let (cw, ch) = cell(self.scale);
                let (cx, cy) = (i % self.cols, i / self.cols);
                PointF::new(cx as f32 * cw as f32 + cw as f32 / 2.0, (cy + 1) as f32 * ch as f32 - 46.0 * self.scale)
            }

            fn put(&mut self, i: u32, p: &DrawParams<'_>) {
                let mut f = self.feet(i);
                if p.pose == Pose::Hang {
                    f.y -= (CELL.1 as f32 - 92.0) * self.scale;
                }
                GiotCharacter::new().draw(&mut self.pm.as_mut(), f, p);
            }

            fn save(&self, name: &str) {
                save_png_sheet(&self.pm, name).unwrap();
            }
        }

        fn cell(scale: f32) -> (u32, u32) {
            ((CELL.0 as f32 * scale) as u32, (CELL.1 as f32 * scale) as u32)
        }

        pub fn write_all() {
            for (scale, dark, name) in [(1.0, false, "giot_expressions"), (2.0, false, "giot_expressions_2x"), (1.0, true, "giot_expressions_dark")] {
                let mut g = Grid::new(7, 3, scale, dark);
                for (i, e) in Expression::ALL.iter().enumerate() {
                    g.put(i as u32, &dp(Pose::Stand, *e, scale));
                }
                g.save(name);
            }
            let mut g = Grid::new(7, 3, 1.0, false);
            for (i, pose) in POSES.iter().enumerate() {
                let e = match pose {
                    Pose::Held { .. } | Pose::Fall => Expression::Panicked,
                    Pose::Sleep => Expression::Sleeping,
                    Pose::Puddle { .. } | Pose::Squashed { .. } => Expression::Dizzy,
                    Pose::Split { .. } | Pose::Jump | Pose::Clap { .. } => Expression::Laughing,
                    Pose::Drink { .. } => Expression::Blissful,
                    _ => Expression::Happy,
                };
                let mut p = dp(*pose, e, 1.0);
                if matches!(pose, Pose::Water { .. }) {
                    p.held = Some(HeldProp::WateringCan);
                }
                g.put(i as u32, &p);
            }
            g.save("giot_poses");

            let mut g = Grid::new(6, 2, 1.5, false);
            for (i, a) in AccessoryKind::ALL.iter().enumerate() {
                g.put(i as u32, &DrawParams { accessories: std::slice::from_ref(a), ..dp(Pose::Stand, Expression::Happy, 1.5) });
            }
            let combo = [AccessoryKind::SantaHat, AccessoryKind::RedScarf, AccessoryKind::Sunglasses];
            g.put(10, &DrawParams { accessories: &combo, ..dp(Pose::Stand, Expression::Smug, 1.5) });
            let combo2 = [AccessoryKind::Crown, AccessoryKind::Sunglasses];
            g.put(11, &DrawParams { accessories: &combo2, flip_x: true, ..dp(Pose::Wave { phase: 0.2 }, Expression::Elated, 1.5) });
            g.save("giot_accessories");

            let mut g = Grid::new(6, 4, 1.0, false);
            let mut i = 0;
            for plump in [1.0, 0.9, PLUMPNESS_MIN] {
                g.put(i, &DrawParams { plumpness: plump, ..dp(Pose::Stand, Expression::Neutral, 1.0) });
                i += 1;
            }
            let flower = [AccessoryKind::Flower];
            for nick in ["Lan", "Minh", "Tuấn"] {
                let tint = Some(crate::character::visitor_tint(nick));
                g.put(i, &DrawParams { tint, accessories: &flower, ..dp(Pose::Wave { phase: 0.4 }, Expression::Happy, 1.0) });
                i += 1;
            }
            for held in [HeldProp::WateringCan, HeldProp::Seed]
                .into_iter()
                .chain(PlantKind::ALL.iter().map(|k| HeldProp::Fruit(*k)))
            {
                g.put(i, &DrawParams { held: Some(held), ..dp(Pose::Stand, Expression::Happy, 1.0) });
                i += 1;
            }
            for (look, blink) in [(PointF::new(-1.0, 0.0), 0.0), (PointF::new(1.0, 1.0), 0.0), (PointF::new(0.0, 0.0), 0.6)] {
                g.put(i, &DrawParams { look, blink, ..dp(Pose::Stand, Expression::Neutral, 1.0) });
                i += 1;
            }
            g.put(i, &DrawParams { rotation: 0.5, ..dp(Pose::Fall, Expression::Startled, 1.0) });
            for pose in [Pose::LieDown, Pose::Hug, Pose::Puddle { regroup: 0.0 }, Pose::Squashed { amount: 1.0 }, Pose::Water { phase: 0.75 }] {
                i += 1;
                g.put(i, &DrawParams { held: Some(HeldProp::WateringCan), ..dp(pose, Expression::Happy, 1.0) });
            }
            g.save("giot_misc");

            let mut g = Grid::new(8, 3, 1.0, false);
            for (i, phase) in [0.0, 0.08, 0.15, 0.3, 0.5, 0.7, 0.9, 1.0].iter().enumerate() {
                g.put(i as u32, &dp(Pose::Split { phase: *phase }, Expression::Laughing, 1.0));
            }
            for (i, r) in [0.0, 0.2, 0.4, 0.55, 0.7, 0.85, 0.95, 1.0].iter().enumerate() {
                g.put(8 + i as u32, &dp(Pose::Puddle { regroup: *r }, Expression::Dizzy, 1.0));
            }
            for (i, ph) in [0.0, 0.15, 0.3, 0.45, 0.6, 0.75, 0.9, 1.0].iter().enumerate() {
                g.put(16 + i as u32, &dp(Pose::Walk { phase: *ph }, Expression::Happy, 1.0));
            }
            g.save("giot_motion");

            use crate::character::expression::Particle as P;
            let kinds = [P::Heart, P::Sweat, P::Zzz, P::Anger, P::Sparkle, P::Tear, P::Stars];
            let mut pm = Pixmap::new(7 * 150, 3 * 150).unwrap();
            pm.fill(Color::from_rgba8(236, 241, 245, 255));
            for (i, k) in kinds.iter().enumerate() {
                let o = |row: f32| PointF::new(i as f32 * 150.0 + 75.0, row * 150.0 + 95.0);
                particle(&mut pm.as_mut(), *k, o(0.0), 0.8, 1.0, 9);
                particle(&mut pm.as_mut(), *k, o(1.0), 1.9, 1.0, 9);
                draw_burst(&mut pm.as_mut(), *k, o(2.0), burst_duration(*k) * 0.35, 1.0, 9);
            }
            save_png_sheet(&pm, "particles").unwrap();
        }
    }
}
