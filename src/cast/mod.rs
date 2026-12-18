//! Side characters, one file each, same chibi style, same `Character` trait and expression system.
//! Con Trỏ is the user's real cursor: never drawn, never hidden or replaced (its high five lives in `activity`).
//! Each cast member derives drawing, hit regions and anchors from one `Rig` (feet + `DrawParams`), so the three always agree.
//! Cast hands are empty unless `held` says otherwise (`None` is not a cup here).

pub mod binh_giu_nhiet;
pub mod cuc_da;
pub mod hat_mua;
pub mod may_me;
pub mod meo_muop;
pub mod ong_mat_troi;
pub mod rules;
pub mod tra_sua;

use crate::anim::clamp01;
use crate::character::accessory::{self, AccessoryKind};
use crate::character::expression::{Expression, ExpressionParams, Hands, Particle};
use crate::character::face::FaceGeom;
use crate::character::{BodyAnchors, Character, CharacterId, DrawParams, HeldProp, HitRegions, Pose};
use crate::geom::{PointF, RectF};
use crate::render::{self, garden, particles};
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, Path, PathBuilder, Pixmap, PixmapMut, PixmapPaint, Point, Transform};

/// Art for a cast member; `None` for Giọt and the visitor (use `character::load` / `GiotCharacter`).
pub fn create(id: CharacterId) -> Option<Box<dyn Character>> {
    match id {
        CharacterId::TraSua => Some(Box::new(tra_sua::TraSua::new())),
        CharacterId::CucDa => Some(Box::new(cuc_da::CucDa::new())),
        CharacterId::MayMe => Some(Box::new(may_me::MayMe::new())),
        CharacterId::OngMatTroi => Some(Box::new(ong_mat_troi::OngMatTroi::new())),
        CharacterId::MeoMuop => Some(Box::new(meo_muop::MeoMuop::new())),
        CharacterId::BinhGiuNhiet => Some(Box::new(binh_giu_nhiet::BinhGiuNhiet::new())),
        CharacterId::HatMua => Some(Box::new(hat_mua::HatMua::new())),
        CharacterId::Giot | CharacterId::Visitor => None,
    }
}

/// The expression a cast member wears when no directive or scene step overrides it; `None` for Giọt and the visitor (`emotion::expression` decides theirs).
pub fn default_expression(id: CharacterId) -> Option<Expression> {
    match id {
        CharacterId::TraSua => Some(Expression::Smug),
        CharacterId::CucDa => Some(Expression::Neutral),
        CharacterId::MayMe => Some(Expression::Blissful),
        CharacterId::OngMatTroi => Some(Expression::Smug),
        CharacterId::MeoMuop => Some(Expression::Curious),
        CharacterId::BinhGiuNhiet => Some(Expression::Determined),
        CharacterId::HatMua => Some(Expression::Happy),
        CharacterId::Giot | CharacterId::Visitor => None,
    }
}

/// Where one stubby arm points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Arm {
    /// Radians from hanging straight down: positive swings out and up (PI = straight up), negative crosses in front.
    Swing(f32),
    /// Hand over the eye on its own side.
    Eye,
    Cheek,
    /// Hands in front under the mouth; 0 = touching, 1 = one arm length apart.
    Front(f32),
}

impl Arm {
    /// Drawn over the body (face, cheeks, clasped) rather than tucked behind its outline.
    pub fn in_front(self) -> bool {
        !matches!(self, Arm::Swing(a) if a >= 0.0)
    }
}

/// Body motion a pose asks for, in logical px and radians before mirroring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Motion {
    /// Body raised off the feet (hops).
    pub lift: f32,
    /// Lean toward the facing side.
    pub lean: f32,
    /// Vertical scale from the pose; 1 neutral.
    pub stretch: f32,
    pub left: Arm,
    pub right: Arm,
    /// The right hand is up as a touch target (`Pose::Wave`, `Pose::HighFive`).
    pub hand_up: bool,
    /// Extra whole-body turn (`Pose::Hang` is upside down).
    pub turn: f32,
}

pub(crate) fn motion(p: &DrawParams<'_>) -> Motion {
    let idle = (p.t * 1.3).sin() * 0.08;
    let both = |a: f32| (Arm::Swing(a), Arm::Swing(a));
    let mut m = Motion { lift: 0.0, lean: 0.0, stretch: 1.0, left: Arm::Swing(0.35 + idle), right: Arm::Swing(0.35 - idle), hand_up: false, turn: 0.0 };
    let arms = match p.pose {
        Pose::Stand | Pose::Split { .. } => None,
        Pose::Moonwalk { .. } | Pose::Magic { .. } | Pose::Beatbox { .. } | Pose::Puppet { .. } | Pose::Cartwheel { .. } | Pose::Bow { .. } | Pose::Focus { .. } => None,
        Pose::Walk { phase } => {
            let s = (phase * TAU).sin();
            m.lift = s.abs() * 4.0;
            m.lean = 0.05 + s * 0.06;
            Some((Arm::Swing(0.35 + s * 0.45), Arm::Swing(0.35 - s * 0.45)))
        }
        Pose::Run { phase } => {
            let s = (phase * TAU).sin();
            m.lift = s.abs() * 8.0;
            m.lean = 0.16;
            m.stretch = 1.0 + s.abs() * 0.05;
            Some((Arm::Swing(1.7 + s * 0.6), Arm::Swing(1.7 - s * 0.6)))
        }
        Pose::Sit { swing } => {
            m.stretch = 0.93;
            m.lean = swing * 0.05;
            Some(both(0.55))
        }
        Pose::LieDown => {
            m.stretch = 0.8;
            Some(both(1.5))
        }
        Pose::Hang => {
            m.turn = PI;
            Some(both(2.8))
        }
        Pose::Held { swing } => {
            m.lean = swing * 0.25;
            m.stretch = 1.06;
            Some(both(2.5))
        }
        Pose::Fall => {
            m.stretch = 1.08;
            let flail = (p.t * 20.0).sin() * 0.2;
            Some((Arm::Swing(2.6 + flail), Arm::Swing(2.6 - flail)))
        }
        Pose::Jump => {
            m.stretch = 1.1;
            Some(both(2.3))
        }
        Pose::Squashed { amount } => {
            m.stretch = 1.0 - 0.5 * clamp01(amount);
            Some(both(1.4))
        }
        Pose::Puddle { regroup } => {
            m.stretch = 0.35 + 0.65 * clamp01(regroup);
            Some(both(1.5))
        }
        Pose::Stretch { phase } => {
            let k = (clamp01(phase) * PI).sin();
            m.stretch = 1.0 + 0.1 * k;
            Some(both(0.4 + 2.5 * k))
        }
        Pose::Drink { .. } => Some((Arm::Front(0.15), Arm::Front(0.15))),
        Pose::Water { phase } => {
            m.lean = 0.06;
            Some((Arm::Swing(0.3), Arm::Swing(1.45 + 0.1 * (phase * TAU).sin())))
        }
        Pose::Wave { phase } => {
            m.hand_up = true;
            Some((Arm::Swing(0.3), Arm::Swing(2.3 + (phase * TAU * 2.0).sin() * 0.35)))
        }
        Pose::HighFive => {
            m.hand_up = true;
            m.lean = 0.05;
            Some((Arm::Swing(0.3), Arm::Swing(2.45)))
        }
        Pose::Hug => {
            m.lean = 0.08;
            Some(both(1.75))
        }
        Pose::Sleep => {
            m.stretch = 0.95;
            m.lean = -0.06;
            Some(both(0.12))
        }
        Pose::Clap { phase } => {
            let k = (phase * TAU * 2.0).cos().abs();
            Some((Arm::Front(k * 0.6), Arm::Front(k * 0.6)))
        }
        Pose::Cheer { phase } => {
            m.lift = 8.0 * (phase * TAU * 2.0).sin().abs();
            m.stretch = 1.04;
            Some(both(2.5))
        }
        Pose::Spin { phase } => {
            m.lift = 3.0 * (clamp01(phase) * PI).sin();
            Some(both(1.5))
        }
        Pose::Backflip { phase } => {
            let air = clamp01((phase - 0.14) / 0.72);
            let tuck = (air * PI).sin();
            let crouch = (1.0 - phase / 0.14).max(0.0) + ((phase - 0.86) / 0.14).max(0.0);
            m.lift = 22.0 * tuck;
            m.stretch = 1.0 + 0.05 * tuck - 0.1 * crouch;
            Some(if tuck > 0.05 { (Arm::Front(0.2), Arm::Front(0.2)) } else { both(0.8) })
        }
        Pose::Giggle { phase } => {
            let a = phase * TAU;
            m.lean = 0.06 * (2.0 * a).sin();
            m.lift = 1.5 * (6.0 * a).sin().abs();
            Some((Arm::Front(0.1), Arm::Front(0.1)))
        }
        Pose::Dance { phase } => {
            let a = 2.0 * phase * TAU;
            m.lean = 0.1 * a.sin();
            m.lift = 4.0 * a.cos().abs();
            Some((Arm::Swing(2.4 + 0.5 * a.sin()), Arm::Swing(2.4 - 0.5 * a.sin())))
        }
        Pose::Skate { .. } => {
            m.lean = 0.12;
            m.stretch = 0.95;
            Some((Arm::Swing(1.2), Arm::Swing(1.4)))
        }
        Pose::Fish { .. } => {
            m.stretch = 0.93;
            m.lean = 0.02;
            Some((Arm::Swing(0.4), Arm::Swing(1.2)))
        }
        Pose::Read { .. } => {
            m.stretch = 0.93;
            Some((Arm::Front(0.2), Arm::Front(0.2)))
        }
        Pose::Meditate { phase } => {
            m.stretch = 0.96;
            m.lift = 6.0 + 2.0 * (phase * TAU).sin();
            Some(both(0.55))
        }
        Pose::Juggle { phase } => {
            let a = 2.0 * phase * TAU;
            Some((Arm::Swing(2.0 + 0.3 * a.sin()), Arm::Swing(2.0 - 0.3 * a.sin())))
        }
        Pose::Sneeze { phase } => {
            let phase = clamp01(phase);
            if phase < 0.7 {
                let wind = smooth(phase / 0.7);
                m.lean = -0.1 * wind;
                m.stretch = 1.0 + 0.05 * wind;
                Some((Arm::Swing(0.3), Arm::Cheek))
            } else {
                m.lean = 0.1 * (1.0 - (phase - 0.7) / 0.3);
                Some((Arm::Swing(0.3), Arm::Swing(0.5)))
            }
        }
        Pose::Faceplant { phase } => {
            let phase = clamp01(phase);
            let fall = clamp01((phase - 0.12) / 0.33).powi(2);
            let bounce = if phase > 0.45 { (1.0 - (phase - 0.45) / 0.15).max(0.0) } else { 0.0 };
            m.lean = 0.3 * fall;
            m.stretch = 1.0 - 0.1 * bounce;
            Some(both(2.6))
        }
        Pose::Balance { phase } => {
            m.lean = 0.04 * (phase * TAU * 2.0).sin();
            Some(both(1.6))
        }
        Pose::Selfie { .. } => Some((Arm::Swing(2.6), Arm::Swing(1.5))),
        Pose::Slurp { .. } => Some((Arm::Front(0.15), Arm::Front(0.15))),
        Pose::Sunbathe { .. } => {
            m.lean = -0.25;
            m.stretch = 0.85;
            Some(both(2.9))
        }
        Pose::Puff { amount } => {
            let a = if amount.is_finite() { amount.clamp(-0.3, 1.0) } else { 0.0 };
            m.stretch = if a >= 0.0 { 1.0 - 0.12 * a } else { 1.0 - 0.1 * a };
            Some(both(0.9 + 0.6 * a.max(0.0)))
        }
        Pose::Reach { phase } => {
            m.lift = 3.0 + 2.0 * (phase * TAU).sin();
            m.stretch = 1.04;
            Some(both(2.8))
        }
        Pose::Toss { phase } => {
            let phase = clamp01(phase);
            m.lean = if phase < 0.45 { -0.08 * smooth(phase / 0.45) } else { 0.1 * (1.0 - smooth((phase - 0.45) / 0.55)) };
            let throw = if phase < 0.4 { 2.7 } else if phase < 0.5 { 1.5 } else { 0.6 };
            Some((Arm::Swing(0.3), Arm::Swing(throw)))
        }
        Pose::Wish { phase } => {
            m.lean = -0.05;
            m.lift = 2.0 + 1.5 * (phase * TAU).sin();
            Some((Arm::Front(0.0), Arm::Front(0.0)))
        }
        Pose::Dizzy { phase } => {
            let a = phase * TAU;
            m.lean = 0.14 * a.sin();
            Some(both(1.5 + 0.4 * (2.0 * a).sin()))
        }
        Pose::Swing { phase } => {
            m.lean = 0.2 * (phase * TAU).sin();
            Some(both(2.9))
        }
    };
    if let Some((l, r)) = arms {
        m.left = l;
        m.right = r;
    }
    if !m.hand_up {
        let by_hands = match p.expr.hands {
            Hands::Auto => None,
            Hands::CoverFace => Some((Arm::Eye, Arm::Eye)),
            Hands::Clasped => Some((Arm::Front(0.0), Arm::Front(0.0))),
            Hands::Raised => Some(both(2.7)),
            Hands::OnCheeks => Some((Arm::Cheek, Arm::Cheek)),
        };
        if let Some((l, r)) = by_hands {
            m.left = l;
            m.right = r;
        }
    }
    m
}

/// Face layout in local logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FaceSpec {
    pub center: (f32, f32),
    pub eye_dx: f32,
    pub eye_r: f32,
    pub mouth_dy: f32,
    /// How far the face may slide sideways when the body turns away.
    pub half_w: f32,
}

/// Arm attachment and hand targets in local logical px; the right side is given, the left mirrors it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ArmSpec {
    /// Right shoulder; the left one is mirrored around x = 0.
    pub shoulder: (f32, f32),
    pub len: f32,
    /// Extra reach as the hand rises above the shoulder, so a raised hand stands clear of a wide body.
    pub raise: f32,
    /// Face targets mirror around this x.
    pub face_x: f32,
    /// Right eye (dx from `face_x`, y).
    pub eye: (f32, f32),
    pub cheek: (f32, f32),
    pub front_y: f32,
    pub hand_r: f32,
}

impl ArmSpec {
    /// Hand position for `side` (-1 left, 1 right).
    pub fn hand(&self, arm: Arm, side: f32) -> (f32, f32) {
        match arm {
            Arm::Swing(a) => {
                let len = self.len + self.raise * (-a.cos()).max(0.0);
                (side * (self.shoulder.0 + a.sin() * len), self.shoulder.1 + a.cos() * len)
            }
            Arm::Eye => (self.face_x + side * self.eye.0, self.eye.1),
            Arm::Cheek => (self.face_x + side * self.cheek.0, self.cheek.1),
            Arm::Front(spread) => (self.face_x + side * (self.hand_r * 0.9 + clamp01(spread) * self.len), self.front_y),
        }
    }
}

/// The contact shadow under a cast member standing on the ground, `half_w` logical px either side of the feet at rest.
pub(super) fn draw_ground_shadow(pm: &mut PixmapMut<'_>, feet: PointF, rig: &Rig, p: &DrawParams<'_>, half_w: f32) {
    if let Some(k) = crate::character::ground_contact(p.pose, rig.motion.lift) {
        let ground = Transform::from_translate(feet.x, feet.y).pre_scale(rig.scale, rig.scale);
        render::kit::contact_shadow(pm, ground, 0.0, -3.5, half_w * (1.0 - 0.3 * (1.0 - k)), 5.5, render::kit::CONTACT_ALPHA * k);
    }
}

/// Local logical px (origin at the feet, y down) to pixmap px for one frame of one actor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rig {
    pub ts: Transform,
    pub motion: Motion,
    pub sx: f32,
    pub sy: f32,
    /// Whole-body rotation as drawn, radians.
    pub rot: f32,
    pub flip: f32,
    pub scale: f32,
}

impl Rig {
    /// `float` raises the art above the feet (Mây Mẹ hovers).
    pub fn new(feet: PointF, p: &DrawParams<'_>, float: f32) -> Rig {
        let m = motion(p);
        let s = if p.scale.is_finite() { p.scale.max(0.01) } else { 1.0 };
        let breath = 1.0 + 0.012 * (p.t * TAU / 2.8).sin();
        let sy = finite_or(p.squash * p.expr.squash * m.stretch * breath, 1.0).clamp(0.3, 1.6);
        let sx = if sy < 1.0 { 1.0 + (1.0 - sy) * 0.6 } else { 1.0 / sy.sqrt() };
        let flip = if p.flip_x { -1.0 } else { 1.0 };
        let rot = finite_or(p.rotation + m.turn + flip * (p.expr.tilt + m.lean), 0.0);
        let shiver = finite_or(p.expr.tremble * s * (p.t * 70.0).sin(), 0.0);
        let ts = Transform::from_translate(feet.x + shiver, feet.y)
            .pre_rotate(rot.to_degrees())
            .pre_scale(flip * s * sx, s * sy)
            .pre_translate(0.0, -(m.lift + float));
        Rig { ts, motion: m, sx, sy, rot, flip, scale: s }
    }

    pub fn pt(&self, x: f32, y: f32) -> PointF {
        let mut q = Point::from_xy(x, y);
        self.ts.map_point(&mut q);
        PointF::new(q.x, q.y)
    }

    /// Bounding box of a local rect after the transform.
    pub fn rect(&self, r: RectF) -> RectF {
        let corners = [self.pt(r.left, r.top), self.pt(r.right, r.top), self.pt(r.left, r.bottom), self.pt(r.right, r.bottom)];
        let first = RectF::new(corners[0].x, corners[0].y, corners[0].x, corners[0].y);
        corners.iter().fold(first, |acc, c| RectF::new(acc.left.min(c.x), acc.top.min(c.y), acc.right.max(c.x), acc.bottom.max(c.y)))
    }

    /// `turn` 0..0.5 slides the face toward the back side and narrows it; draw it with `face_params`.
    pub fn face(&self, f: &FaceSpec, ink: Color, turn: f32) -> FaceGeom {
        let turn = finite_or(turn, 0.0).clamp(0.0, 0.5);
        FaceGeom {
            center: self.pt(f.center.0 - turn * f.half_w * 0.8, f.center.1),
            eye_dx: f.eye_dx * (1.0 - turn * 0.7) * self.scale * self.sx,
            eye_r: f.eye_r * self.scale * self.sx.min(self.sy),
            mouth_dy: f.mouth_dy * self.scale * self.sy,
            rotation: self.rot,
            ink,
        }
    }

    /// Gravity along the body's local +x (-1..=1): loose contents slide that way.
    pub fn roll(&self) -> f32 {
        self.flip * self.rot.sin()
    }
}

/// Expression for `face::draw_face`: `Rig::face` already seats the turned face, so `draw_face` must not turn it again.
pub(crate) fn face_params(p: &DrawParams<'_>) -> ExpressionParams {
    ExpressionParams { turn: 0.0, ..p.expr }
}

pub(crate) fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

/// Smoothstep of `x` clamped to 0..=1.
pub(crate) fn smooth(x: f32) -> f32 {
    let k = clamp01(x);
    k * k * (3.0 - 2.0 * k)
}

/// Paints at full strength, then composites at `opacity` so overlapping parts fade as one shape; only a fading actor pays for the scratch pixmap. `reach` = px around the feet the art can cover in any pose.
pub(crate) fn draw_faded(pm: &mut PixmapMut<'_>, feet: PointF, reach: f32, opacity: f32, paint: impl FnOnce(&mut PixmapMut<'_>, PointF)) {
    let opacity = finite_or(opacity, 1.0);
    if opacity >= 1.0 {
        paint(pm, feet);
        return;
    }
    if opacity <= 0.0 || !reach.is_finite() || !feet.x.is_finite() || !feet.y.is_finite() {
        return;
    }
    let canvas = RectF::new(0.0, 0.0, pm.width() as f32, pm.height() as f32);
    let Some(area) = RectF::new(feet.x - reach, feet.y - reach, feet.x + reach, feet.y + reach).intersection(&canvas) else { return };
    let area = area.to_rect_i();
    let Some(mut scratch) = Pixmap::new(area.width().max(1) as u32, area.height().max(1) as u32) else { return };
    paint(&mut scratch.as_mut(), feet.offset(-area.left as f32, -area.top as f32));
    pm.draw_pixmap(area.left, area.top, scratch.as_ref(), &PixmapPaint { opacity, ..PixmapPaint::default() }, Transform::identity(), None);
}

/// `rgb` desaturated toward its own gray by `1 - sat`.
pub(crate) fn tone(rgb: [u8; 3], alpha: f32, sat: f32) -> Color {
    let [r, g, b] = rgb.map(f32::from);
    let gray = 0.3 * r + 0.59 * g + 0.11 * b;
    let s = clamp01(finite_or(sat, 1.0));
    let c = |v: f32| ((gray + (v - gray) * s) / 255.0).clamp(0.0, 1.0);
    Color::from_rgba(c(r), c(g), c(b), clamp01(finite_or(alpha, 0.0))).unwrap_or(Color::TRANSPARENT)
}

/// Fills `path` with a vertical gradient between two (local y, color) stops; a degenerate span falls back to the top color.
pub(crate) fn fill_vertical(pm: &mut PixmapMut<'_>, path: &Path, ts: Transform, top: (f32, Color), bottom: (f32, Color)) {
    let mut paint = tiny_skia::Paint { anti_alias: true, ..tiny_skia::Paint::default() };
    let stops = vec![tiny_skia::GradientStop::new(0.0, top.1), tiny_skia::GradientStop::new(1.0, bottom.1)];
    match tiny_skia::LinearGradient::new(Point::from_xy(0.0, top.0), Point::from_xy(0.0, bottom.0), stops, tiny_skia::SpreadMode::Pad, Transform::identity()) {
        Some(shader) => paint.shader = shader,
        None => paint.set_color(top.1),
    }
    pm.fill_path(path, &paint, tiny_skia::FillRule::Winding, ts, None);
}

/// Closed polygon with every corner rounded by up to `radius` (clamped to half of each adjacent edge).
pub(crate) fn rounded_poly(pts: &[(f32, f32)], radius: f32) -> Option<Path> {
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let mut pb = PathBuilder::new();
    for (i, &(vx, vy)) in pts.iter().enumerate() {
        let toward = |(ax, ay): (f32, f32)| {
            let (dx, dy) = (ax - vx, ay - vy);
            let len = (dx * dx + dy * dy).sqrt();
            let k = if len > 0.0 { radius.max(0.0).min(len * 0.5) / len } else { 0.0 };
            (vx + dx * k, vy + dy * k)
        };
        let a = toward(pts[(i + n - 1) % n]);
        let b = toward(pts[(i + 1) % n]);
        if i == 0 {
            pb.move_to(a.0, a.1);
        } else {
            pb.line_to(a.0, a.1);
        }
        pb.quad_to(vx, vy, b.0, b.1);
    }
    pb.close();
    pb.finish()
}

pub(crate) fn segment(a: (f32, f32), b: (f32, f32)) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.line_to(b.0, b.1);
    pb.finish()
}

pub(crate) fn draw_arm(pm: &mut PixmapMut<'_>, rig: &Rig, shoulder: (f32, f32), hand: (f32, f32), width: f32, colors: (Color, Color)) {
    let hand = if shoulder == hand { (hand.0 + 0.01, hand.1) } else { hand };
    if let Some(path) = segment(shoulder, hand) {
        render::stroke(pm, &path, colors.1, width + 2.4, rig.ts);
        render::stroke(pm, &path, colors.0, width, rig.ts);
    }
}

/// `front` = arms brought forward (face, cheeks, clasped), drawn foreshortened from inside the body; else the ones tucked behind the outline. `colors` = (fill, ink).
pub(crate) fn draw_arms(pm: &mut PixmapMut<'_>, rig: &Rig, spec: &ArmSpec, front: bool, width: f32, colors: (Color, Color)) {
    for (arm, side) in [(rig.motion.left, -1.0), (rig.motion.right, 1.0)] {
        if arm.in_front() == front {
            let hand = spec.hand(arm, side);
            let shoulder = (side * spec.shoulder.0, spec.shoulder.1);
            let start = if front { ((shoulder.0 + hand.0) * 0.5, (shoulder.1 + hand.1) * 0.5) } else { shoulder };
            draw_arm(pm, rig, start, hand, width, colors);
        }
    }
}

/// The prop in the right hand, in the rig's local space (mirrors with the body).
pub(crate) fn draw_held(pm: &mut PixmapMut<'_>, rig: &Rig, held: HeldProp, hand: (f32, f32), p: &DrawParams<'_>) {
    let ts = rig.ts.pre_translate(hand.0, hand.1);
    let c = |rgb: [u8; 3], a: f32| tone(rgb, a, 1.0);
    match held {
        HeldProp::WateringCan => {
            let tilt = match p.pose {
                Pose::Water { phase } => 0.45 + 0.12 * (phase * TAU).sin(),
                _ => 0.0,
            };
            let ts = ts.pre_rotate(tilt.to_degrees());
            let (fill, ink) = (c([132, 208, 182], 1.0), c([58, 128, 106], 1.0));
            let mut handle = PathBuilder::new();
            handle.move_to(-6.0, 5.0);
            handle.quad_to(0.0, -7.0, 7.0, 5.0);
            if let Some(path) = handle.finish() {
                render::stroke(pm, &path, ink, 4.2, ts);
                render::stroke(pm, &path, fill, 2.2, ts);
            }
            let mut spout = PathBuilder::new();
            spout.move_to(7.0, 12.0);
            spout.line_to(19.0, 4.0);
            if let Some(path) = spout.finish() {
                render::stroke(pm, &path, ink, 5.0, ts);
                render::stroke(pm, &path, fill, 2.8, ts);
            }
            if let Some(rose) = render::ellipse(20.0, 3.4, 2.4, 3.4) {
                let rts = ts.pre_rotate_at(-35.0, 20.0, 3.4);
                render::fill(pm, &rose, fill, rts);
                render::stroke(pm, &rose, ink, 1.2, rts);
            }
            if let Some(body) = render::rounded_rect(&RectF::new(-8.0, 4.0, 9.0, 18.0), 4.0) {
                render::fill(pm, &body, fill, ts);
                render::stroke(pm, &body, ink, 1.6, ts);
            }
            if let Some(shine) = segment((-5.0, 8.0), (-5.0, 14.0)) {
                render::stroke(pm, &shine, c([255, 255, 255], 0.6), 1.6, ts);
            }
            if matches!(p.pose, Pose::Water { .. }) {
                for k in 0..4 {
                    let fall = (p.t * 55.0 + k as f32 * 6.0).rem_euclid(22.0);
                    let alpha = 0.9 * (1.0 - fall / 22.0);
                    if let Some(drop) = render::ellipse(22.0 + k as f32 * 1.3 - 1.5, 6.0 + fall, 1.1, 1.8) {
                        render::fill(pm, &drop, c([110, 186, 250], alpha), ts);
                    }
                }
            }
        }
        HeldProp::Fruit(kind) => garden::draw_fruit(pm, ts, kind, &garden::Fruit { c: (4.0, 3.0), rx: 8.0, ry: 8.0 }, 1.0),
        HeldProp::Seed => {
            if let Some(seed) = render::ellipse(3.0, 2.0, 3.2, 2.2) {
                render::fill(pm, &seed, c([164, 112, 66], 1.0), ts);
                render::stroke(pm, &seed, c([96, 62, 36], 1.0), 1.0, ts);
            }
        }
        HeldProp::Cup | HeldProp::StrawCup => {
            if let Some(glass) = rounded_poly(&[(-5.0, 9.0), (5.0, 9.0), (6.5, -6.0), (-6.5, -6.0)], 1.5) {
                render::fill(pm, &glass, c([214, 240, 255], 0.75), ts);
                if let Some(water) = rounded_poly(&[(-4.6, 8.0), (4.6, 8.0), (5.6, -1.0), (-5.6, -1.0)], 1.2) {
                    render::fill(pm, &water, c([110, 186, 250], 0.85), ts);
                }
                render::stroke(pm, &glass, c([70, 130, 180], 1.0), 1.3, ts);
            }
        }
        _ => {}
    }
}

/// Hit rects from local head/body rects; `hand` only while the right hand is up, `cup` only while holding a cup.
pub(crate) fn regions(rig: &Rig, head: RectF, body: RectF, spec: &ArmSpec, p: &DrawParams<'_>) -> HitRegions {
    let hand = spec.hand(rig.motion.right, 1.0);
    let around = |r: f32| rig.rect(RectF::new(hand.0 - r, hand.1 - r, hand.0 + r, hand.1 + r));
    HitRegions {
        head: Some(rig.rect(head)),
        body: Some(rig.rect(body)),
        cup: (p.held == Some(HeldProp::Cup) && p.expr.hands == Hands::Auto).then(|| around(9.0)),
        hand: rig.motion.hand_up.then(|| around(spec.hand_r + 8.0)),
    }
}

/// Body points in local logical px mapped through the rig.
pub(crate) struct AnchorSpec {
    pub head_top: (f32, f32),
    pub neck: (f32, f32),
    pub head_w: f32,
}

/// `face` is the geometry handed to `face::draw_face`, so the eye anchor is where the face is drawn.
pub(crate) fn anchors(rig: &Rig, a: &AnchorSpec, face: &FaceGeom, spec: &ArmSpec) -> BodyAnchors {
    let hand = spec.hand(rig.motion.right, 1.0);
    let hand = rig.pt(hand.0, hand.1);
    BodyAnchors {
        head_top: rig.pt(a.head_top.0, a.head_top.1),
        eyes: face.center,
        hand,
        cup: hand,
        neck: rig.pt(a.neck.0, a.neck.1),
        head_w: a.head_w * rig.scale * rig.sx,
        rotation: rig.rot,
    }
}

/// Accessories (minus one the character already wears as part of its art) and the expression's particle: tears run from under each eye, the rest float at the head top.
pub(crate) fn draw_extras(pm: &mut PixmapMut<'_>, p: &DrawParams<'_>, at: &BodyAnchors, face: &FaceGeom, built_in: Option<AccessoryKind>, seed: u32) {
    for &kind in p.accessories.iter().filter(|&&k| Some(k) != built_in) {
        accessory::draw(pm, kind, at, p.scale, p.t);
    }
    match p.expr.particle {
        Some(Particle::Tear) => {
            let (sin, cos) = face.rotation.sin_cos();
            for side in [-1.0f32, 1.0] {
                let (x, y) = (side * (face.eye_dx + 3.0 * p.scale), 0.85 * face.eye_r);
                let o = face.center.offset(x * cos - y * sin, x * sin + y * cos);
                particles::draw(pm, Particle::Tear, o, p.t + 0.37 * (side + 1.0), p.scale, seed);
            }
        }
        Some(kind) => particles::draw(pm, kind, at.head_top, p.t, p.scale, seed),
        None => {}
    }
}

#[cfg(test)]
pub(crate) mod testkit {
    use crate::character::expression::{Brows, ExpressionParams, Eyes, Hands, Mouth};
    use crate::character::{Character, DrawParams, Pose};
    use crate::geom::{PointF, RectF};
    use tiny_skia::Pixmap;

    pub fn expr() -> ExpressionParams {
        ExpressionParams {
            eyes: Eyes::Round,
            mouth: Mouth::Smile,
            brows: Brows::Relaxed,
            blush: 0.3,
            puff_cheeks: false,
            squash: 1.0,
            tilt: 0.0,
            turn: 0.0,
            gloss: 1.0,
            saturation: 1.0,
            tremble: 0.0,
            hands: Hands::Auto,
            particle: None,
        }
    }

    pub fn params(pose: Pose, scale: f32) -> DrawParams<'static> {
        DrawParams {
            pose,
            expr: expr(),
            t: 0.0,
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
            scale,
            talking: false,
            leaving: false,
            alive: crate::alive::AliveFrame::NEUTRAL,
        }
    }

    pub fn render(c: &dyn Character, p: &DrawParams<'_>, size: (u32, u32), feet: PointF) -> Pixmap {
        let mut pm = Pixmap::new(size.0, size.1).expect("test pixmap");
        c.draw(&mut pm.as_mut(), feet, p);
        pm
    }

    pub fn alpha_at(pm: &Pixmap, p: PointF) -> u8 {
        if p.x < 0.0 || p.y < 0.0 {
            return 0;
        }
        pm.pixel(p.x as u32, p.y as u32).map_or(0, |c| c.alpha())
    }

    /// Tight box around every pixel with alpha above `min`.
    pub fn alpha_bbox(pm: &Pixmap, min: u8) -> Option<RectF> {
        let w = pm.width() as usize;
        let mut bb: Option<RectF> = None;
        for (i, px) in pm.pixels().iter().enumerate() {
            if px.alpha() > min {
                let (x, y) = ((i % w) as f32, (i / w) as f32);
                let r = RectF::new(x, y, x + 1.0, y + 1.0);
                bb = Some(bb.map_or(r, |b| b.union(&r)));
            }
        }
        bb
    }

    pub fn coverage(pm: &Pixmap) -> u64 {
        pm.pixels().iter().map(|p| u64::from(p.alpha())).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::testkit::*;
    use super::*;
    use crate::character::expression::{Eyes, Particle};
    use crate::character::Region;
    use tiny_skia::Pixmap;

    const CAST: [CharacterId; 7] = [
        CharacterId::TraSua,
        CharacterId::CucDa,
        CharacterId::MayMe,
        CharacterId::OngMatTroi,
        CharacterId::MeoMuop,
        CharacterId::BinhGiuNhiet,
        CharacterId::HatMua,
    ];

    fn cast(id: CharacterId) -> Box<dyn Character> {
        create(id).expect("cast member")
    }

    fn face_of(id: CharacterId, feet: PointF, p: &DrawParams<'_>) -> FaceGeom {
        match id {
            CharacterId::TraSua => tra_sua::face_at(feet, p),
            CharacterId::CucDa => cuc_da::face_at(feet, p),
            CharacterId::OngMatTroi => ong_mat_troi::face_at(feet, p),
            CharacterId::MeoMuop => meo_muop::face_at(feet, p),
            CharacterId::BinhGiuNhiet => binh_giu_nhiet::face_at(feet, p),
            CharacterId::HatMua => hat_mua::face_at(feet, p),
            _ => may_me::face_at(feet, p),
        }
    }

    #[test]
    fn create_builds_each_cast_member_and_nothing_else() {
        for id in CAST {
            assert_eq!(cast(id).id(), id);
        }
        for id in CharacterId::ALL {
            assert_eq!(create(id).is_some(), default_expression(id).is_some(), "{id:?}: every cast member, and only they, bring a default expression");
        }
        assert!(create(CharacterId::Giot).is_none());
        assert!(create(CharacterId::Visitor).is_none());
    }

    #[test]
    fn face_is_drawn_at_the_eye_anchor_and_sits_on_the_body() {
        let looks: [fn(&mut DrawParams<'_>); 6] = [
            |_| {},
            |p| p.expr.turn = 0.5,
            |p| p.rotation = 0.3,
            |p| {
                p.flip_x = true;
                p.expr.tilt = 0.18;
            },
            |p| p.pose = Pose::Wave { phase: 0.3 },
            |p| {
                p.pose = Pose::Sit { swing: 0.5 };
                p.t = 1.1;
            },
        ];
        let feet = PointF::new(150.0, 220.0);
        for id in CAST {
            let c = cast(id);
            for (i, look) in looks.iter().enumerate() {
                let mut p = params(Pose::Stand, 1.0);
                look(&mut p);
                let g = face_of(id, feet, &p);
                let a = c.anchors(feet, &p);
                assert!(g.center.dist(a.eyes) < 1e-3 && (g.rotation - a.rotation).abs() < 1e-4, "{id:?} look {i}: face {g:?} vs anchors {a:?}");
                let pm = render(c.as_ref(), &p, (300, 240), feet);
                let (cos, sin) = (g.rotation.cos(), g.rotation.sin());
                let on_face = |along: f32, down: f32| PointF::new(g.center.x + along * cos - down * sin, g.center.y + along * sin + down * cos);
                for side in [-1.0, 1.0] {
                    for edge in [-g.eye_r, 0.0, g.eye_r] {
                        let at = on_face(side * g.eye_dx + edge, 0.0);
                        assert!(alpha_at(&pm, at) > 128, "{id:?} look {i}: eye at {at:?} falls off the body");
                    }
                }
                assert!(alpha_at(&pm, on_face(0.0, g.mouth_dy)) > 128, "{id:?} look {i}: mouth falls off the body");
            }
        }
    }

    #[test]
    fn standing_art_fills_its_logical_box_and_stays_inside_the_margin() {
        for id in CAST {
            let c = cast(id);
            let (w, h) = c.logical_size();
            let m = c.logical_margin();
            let size = ((w + 2.0 * m + 20.0) as u32, (h + 2.0 * m + 20.0) as u32);
            let feet = PointF::new(size.0 as f32 * 0.5, h + m + 10.0);
            let pm = render(c.as_ref(), &params(Pose::Stand, 1.0), size, feet);
            let bb = alpha_bbox(&pm, 8).expect("something drawn");
            let art = RectF::new(feet.x - w * 0.5, feet.y - h, feet.x + w * 0.5, feet.y);
            assert!(art.inflate(2.0).contains(PointF::new(bb.left, bb.top)), "{id:?} {bb:?} vs {art:?}");
            assert!(bb.right <= art.right + 2.0 && bb.bottom <= art.bottom + 2.0, "{id:?} {bb:?} vs {art:?}");
            assert!(bb.height() > 0.9 * h && bb.width() > 0.8 * w, "{id:?} art box too loose: {bb:?} vs {art:?}");
        }
    }

    /// Scene poses only: splats and puddles come from Giọt's physics, which never drives the cast.
    #[test]
    fn every_pose_stays_inside_box_plus_margin() {
        let poses = [
            Pose::Walk { phase: 0.25 },
            Pose::Run { phase: 0.25 },
            Pose::Sit { swing: 1.0 },
            Pose::Jump,
            Pose::Fall,
            Pose::Sleep,
            Pose::Wave { phase: 0.3 },
            Pose::HighFive,
            Pose::Hug,
            Pose::Clap { phase: 0.0 },
            Pose::Stretch { phase: 0.5 },
            Pose::Water { phase: 0.2 },
        ];
        for id in CAST {
            let c = cast(id);
            let (w, h) = c.logical_size();
            let m = c.logical_margin();
            let size = ((w + 2.0 * m + 40.0) as u32, (h + 2.0 * m + 40.0) as u32);
            let feet = PointF::new(size.0 as f32 * 0.5, h + m + 20.0);
            let layer = RectF::new(feet.x - w * 0.5 - m, feet.y - h - m, feet.x + w * 0.5 + m, feet.y + m);
            for pose in poses {
                let mut p = params(pose, 1.0);
                p.held = matches!(pose, Pose::Water { .. } | Pose::Walk { .. }).then_some(HeldProp::WateringCan);
                let bb = alpha_bbox(&render(c.as_ref(), &p, size, feet), 8).expect("drawn");
                assert!(layer.inflate(1.0).intersection(&bb) == Some(bb), "{id:?} {pose:?} {bb:?} outside {layer:?}");
            }
        }
    }

    /// Poses added in 0.2.0: arms and body motion for every cast member stay inside box plus margin.
    #[test]
    fn every_new_pose_stays_inside_box_plus_margin() {
        let looped: [fn(f32) -> Pose; 21] = [
            |phase| Pose::Cheer { phase },
            |phase| Pose::Spin { phase },
            |phase| Pose::Backflip { phase },
            |phase| Pose::Giggle { phase },
            |phase| Pose::Dance { phase },
            |phase| Pose::Skate { phase },
            |phase| Pose::Fish { phase },
            |phase| Pose::Read { phase },
            |phase| Pose::Meditate { phase },
            |phase| Pose::Juggle { phase },
            |phase| Pose::Sneeze { phase },
            |phase| Pose::Faceplant { phase },
            |phase| Pose::Balance { phase },
            |phase| Pose::Selfie { phase },
            |phase| Pose::Slurp { phase },
            |phase| Pose::Sunbathe { phase },
            |phase| Pose::Reach { phase },
            |phase| Pose::Toss { phase },
            |phase| Pose::Wish { phase },
            |phase| Pose::Dizzy { phase },
            |phase| Pose::Swing { phase },
        ];
        let poses: Vec<Pose> = looped.iter().flat_map(|make| [0.0, 0.2, 0.45, 0.7, 0.95].map(make)).chain([-0.3, 0.5, 1.0].map(|amount| Pose::Puff { amount })).collect();
        for id in CAST {
            let c = cast(id);
            let (w, h) = c.logical_size();
            let m = c.logical_margin();
            let size = ((w + 2.0 * m + 40.0) as u32, (h + 2.0 * m + 40.0) as u32);
            let feet = PointF::new(size.0 as f32 * 0.5, h + m + 20.0);
            let layer = RectF::new(feet.x - w * 0.5 - m, feet.y - h - m, feet.x + w * 0.5 + m, feet.y + m);
            for pose in &poses {
                for flip in [false, true] {
                    let mut p = params(*pose, 1.0);
                    p.flip_x = flip;
                    p.t = 0.9;
                    let bb = alpha_bbox(&render(c.as_ref(), &p, size, feet), 8).expect("drawn");
                    assert!(layer.inflate(1.0).intersection(&bb) == Some(bb), "{id:?} {pose:?} flip {flip}: {bb:?} outside {layer:?}");
                    let h = c.hit_regions(feet, &p);
                    assert!(h.head.is_some() && h.body.is_some() && h.hand.is_none(), "{id:?} {pose:?}");
                    for r in [h.head, h.body].into_iter().flatten() {
                        assert!(layer.inflate(1.0).intersection(&r) == Some(r), "{id:?} {pose:?}: region {r:?} outside {layer:?}");
                    }
                    let a = c.anchors(feet, &p);
                    assert!([a.head_top, a.eyes, a.hand, a.neck].iter().all(|q| layer.inflate(1.0).contains(*q)), "{id:?} {pose:?}: anchors {a:?} outside {layer:?}");
                }
            }
        }
    }

    #[test]
    fn new_poses_move_the_arms_apart_from_standing() {
        for id in CAST {
            let c = cast(id);
            let feet = PointF::new(200.0, 220.0);
            let rest = c.anchors(feet, &params(Pose::Stand, 1.0)).hand;
            for pose in [Pose::Cheer { phase: 0.1 }, Pose::Reach { phase: 0.3 }, Pose::Swing { phase: 0.5 }, Pose::Toss { phase: 0.3 }] {
                let hand = c.anchors(feet, &params(pose, 1.0)).hand;
                assert!(hand.y < rest.y - 20.0, "{id:?} {pose:?}: raised hand {hand:?} vs resting {rest:?}");
            }
        }
    }

    /// The default face and every expression a scene may set stay inside box plus margin (the stage sizes particles).
    #[test]
    fn every_real_expression_stays_inside_box_plus_margin() {
        for id in CAST {
            let c = cast(id);
            let (w, h) = c.logical_size();
            let m = c.logical_margin();
            let size = ((w + 2.0 * m + 40.0) as u32, (h + 2.0 * m + 40.0) as u32);
            let feet = PointF::new(size.0 as f32 * 0.5, h + m + 20.0);
            let layer = RectF::new(feet.x - w * 0.5 - m, feet.y - h - m, feet.x + w * 0.5 + m, feet.y + m);
            let default = default_expression(id).expect("cast default");
            for e in std::iter::once(default).chain(Expression::ALL) {
                let expr = ExpressionParams { particle: None, ..crate::character::expression::params(e) };
                let p = DrawParams { expr, ..params(Pose::Stand, 1.0) };
                let bb = alpha_bbox(&render(c.as_ref(), &p, size, feet), 8).expect("drawn");
                assert!(layer.inflate(1.0).intersection(&bb) == Some(bb), "{id:?} {e:?} {bb:?} outside {layer:?}");
            }
        }
    }

    #[test]
    fn background_stays_transparent() {
        for id in CAST {
            let c = cast(id);
            let pm = render(c.as_ref(), &params(Pose::Stand, 1.0), (300, 240), PointF::new(150.0, 200.0));
            for (x, y) in [(0, 0), (299, 0), (0, 239), (299, 239), (150, 2)] {
                assert_eq!(alpha_at(&pm, PointF::new(x as f32, y as f32)), 0, "{id:?} at {x},{y}");
            }
        }
    }

    #[test]
    fn hit_regions_sit_on_drawn_pixels_with_head_above_body() {
        for id in CAST {
            let c = cast(id);
            let p = params(Pose::Stand, 1.5);
            let feet = PointF::new(200.0, 260.0);
            let r = c.hit_regions(feet, &p);
            let (head, body) = (r.head.expect("head"), r.body.expect("body"));
            assert!(head.top < body.top && head.center().y < body.center().y, "{id:?}");
            assert!(r.cup.is_none() && r.hand.is_none(), "{id:?} no cup or hand while standing empty-handed");
            let pm = render(c.as_ref(), &p, (400, 300), feet);
            assert!(alpha_at(&pm, head.center()) > 128, "{id:?} head center not drawn");
            assert!(alpha_at(&pm, body.center()) > 128, "{id:?} body center not drawn");
            assert_eq!(r.hit(head.center()), Some(Region::Head));
            assert_eq!(r.hit(body.center()), Some(Region::Body));
            assert_eq!(r.hit(PointF::new(feet.x, feet.y - 300.0)), None);
        }
    }

    #[test]
    fn raised_hand_is_the_touch_target() {
        for id in CAST {
            let c = cast(id);
            for pose in [Pose::HighFive, Pose::Wave { phase: 0.1 }] {
                let p = params(pose, 1.0);
                let feet = PointF::new(150.0, 220.0);
                let r = c.hit_regions(feet, &p);
                let a = c.anchors(feet, &p);
                let hand = r.hand.expect("hand region while raised");
                assert!(hand.contains(a.hand), "{id:?} {pose:?}");
                assert_eq!(r.hit(a.hand), Some(Region::Hand), "{id:?} hand outranks head/body");
                let resting = c.anchors(feet, &params(Pose::Stand, 1.0)).hand;
                assert!(a.hand.y < resting.y - 10.0, "{id:?} {pose:?} hand is up");
            }
            let mut held = params(Pose::Stand, 1.0);
            held.held = Some(HeldProp::Cup);
            assert!(c.hit_regions(PointF::new(0.0, 0.0), &held).cup.is_some(), "{id:?} cup region while holding one");
            held.expr.hands = Hands::CoverFace;
            assert!(c.hit_regions(PointF::new(0.0, 0.0), &held).cup.is_none(), "{id:?} hands busy");
        }
    }

    #[test]
    fn geometry_translates_and_scales_with_feet_and_scale() {
        for id in CAST {
            let c = cast(id);
            let p1 = params(Pose::Wave { phase: 0.4 }, 1.0);
            let a = c.hit_regions(PointF::new(100.0, 200.0), &p1);
            let b = c.hit_regions(PointF::new(130.0, 170.0), &p1);
            let moved = a.translate(30.0, -30.0);
            for (x, y) in [(moved.head, b.head), (moved.body, b.body), (moved.hand, b.hand)] {
                let (x, y) = (x.expect("region"), y.expect("region"));
                assert!((x.left - y.left).abs() < 1e-3 && (x.bottom - y.bottom).abs() < 1e-3, "{id:?}");
            }
            let p2 = params(Pose::Wave { phase: 0.4 }, 2.0);
            let small = c.anchors(PointF::new(0.0, 0.0), &p1);
            let big = c.anchors(PointF::new(0.0, 0.0), &p2);
            assert!((big.head_top.y - 2.0 * small.head_top.y).abs() < 1e-2, "{id:?}");
            assert!((big.head_w - 2.0 * small.head_w).abs() < 1e-2, "{id:?}");
        }
    }

    #[test]
    fn anchors_are_ordered_and_land_on_the_art() {
        for id in CAST {
            let c = cast(id);
            let p = params(Pose::Stand, 1.0);
            let feet = PointF::new(150.0, 220.0);
            let a = c.anchors(feet, &p);
            let (w, h) = c.logical_size();
            assert!(a.head_top.y < a.eyes.y && a.eyes.y < feet.y, "{id:?}");
            assert!(a.head_top.y >= feet.y - h - 1.0, "{id:?} head top inside the art box");
            assert!(a.neck.y > a.head_top.y && a.neck.y < feet.y, "{id:?}");
            assert!(a.head_w > 0.3 * w && a.head_w <= w, "{id:?}");
            let pm = render(c.as_ref(), &p, (300, 240), feet);
            assert!(alpha_at(&pm, a.eyes) > 128, "{id:?} eyes on the body");
            assert!(alpha_at(&pm, a.head_top.offset(0.0, 4.0)) > 64, "{id:?} head top on the outline");
            assert!(c.hit_regions(feet, &p).head.expect("head").contains(a.eyes) || c.hit_regions(feet, &p).body.expect("body").contains(a.eyes));
        }
    }

    #[test]
    fn flip_mirrors_around_the_feet() {
        for id in CAST {
            let c = cast(id);
            let mut p = params(Pose::HighFive, 1.0);
            let feet = PointF::new(150.0, 220.0);
            let a = c.anchors(feet, &p);
            p.flip_x = true;
            let b = c.anchors(feet, &p);
            for (u, v) in [(a.hand, b.hand), (a.eyes, b.eyes), (a.head_top, b.head_top)] {
                assert!((u.x - feet.x + (v.x - feet.x)).abs() < 1e-2 && (u.y - v.y).abs() < 1e-2, "{id:?} {u:?} {v:?}");
            }
            assert!((a.rotation + b.rotation).abs() < 1e-4, "{id:?} lean mirrors too");
        }
    }

    #[test]
    fn tilt_and_rotation_turn_the_anchors() {
        for id in CAST {
            let c = cast(id);
            let mut p = params(Pose::Stand, 1.0);
            let feet = PointF::new(150.0, 220.0);
            let upright = c.anchors(feet, &p);
            p.rotation = 0.3;
            let tilted = c.anchors(feet, &p);
            assert!((tilted.rotation - 0.3).abs() < 1e-4);
            assert!(tilted.head_top.x > upright.head_top.x + 5.0, "{id:?} clockwise turn moves the head right");
        }
    }

    #[test]
    fn dissolve_fades_tea_and_cloud_out() {
        for id in CAST.into_iter().filter(|id| *id != CharacterId::CucDa) {
            let c = cast(id);
            let mut p = params(Pose::Stand, 1.0);
            let feet = PointF::new(150.0, 220.0);
            let full = coverage(&render(c.as_ref(), &p, (300, 240), feet));
            p.dissolve = 0.5;
            let half = coverage(&render(c.as_ref(), &p, (300, 240), feet));
            p.dissolve = 1.0;
            let gone = coverage(&render(c.as_ref(), &p, (300, 240), feet));
            assert!(half < full && gone == 0, "{id:?} {full} {half} {gone}");
        }
    }

    #[test]
    fn new_cast_dissolve_never_brings_art_back() {
        for id in CharacterId::NEW_CAST {
            let c = cast(id);
            let feet = PointF::new(150.0, 220.0);
            let mut last = u64::MAX;
            for step in 0..=8 {
                let mut p = params(Pose::Stand, 1.0);
                p.dissolve = step as f32 / 8.0;
                let now = coverage(&render(c.as_ref(), &p, (300, 240), feet));
                assert!(now <= last, "{id:?} dissolve {step}/8: {now} after {last}");
                last = now;
            }
            assert_eq!(last, 0, "{id:?} fully dissolved leaves nothing");
        }
    }

    #[test]
    fn fading_composites_the_actor_as_one_shape() {
        for id in CAST {
            let c = cast(id);
            let mut p = params(Pose::Stand, 1.0);
            p.dissolve = if id == CharacterId::CucDa { 0.925 } else { 0.5 };
            let pm = render(c.as_ref(), &p, (300, 240), PointF::new(150.0, 200.0));
            let max = pm.pixels().iter().map(|px| px.alpha()).max().unwrap_or(0);
            assert!(max > 60 && max <= 130, "{id:?}: overlapping parts must not stack alpha (max {max})");
        }
    }

    #[test]
    fn faded_drawing_clips_to_the_canvas() {
        let mut pm = Pixmap::new(40, 40).expect("pixmap");
        let mut seen = None;
        draw_faded(&mut pm.as_mut(), PointF::new(-5.0, 30.0), 20.0, 0.5, |inner, feet| {
            seen = Some((inner.width(), inner.height(), feet));
        });
        let (w, h, feet) = seen.expect("painted");
        assert_eq!((w, h), (15, 30));
        assert_eq!(feet, PointF::new(-5.0, 20.0));
        let mut called = false;
        draw_faded(&mut pm.as_mut(), PointF::new(500.0, 500.0), 20.0, 0.5, |_, _| called = true);
        assert!(!called, "nothing on screen, nothing painted");
    }

    #[test]
    fn hands_override_arms_unless_a_hand_is_raised() {
        let mut p = params(Pose::Stand, 1.0);
        p.expr.hands = Hands::CoverFace;
        assert_eq!(motion(&p).left, Arm::Eye);
        p.pose = Pose::HighFive;
        let m = motion(&p);
        assert!(m.hand_up && matches!(m.right, Arm::Swing(a) if a > 2.0));
        p.pose = Pose::Stand;
        p.expr.hands = Hands::Clasped;
        assert_eq!(motion(&p).right, Arm::Front(0.0));
    }

    #[test]
    fn rounded_poly_rejects_degenerate_input() {
        assert!(rounded_poly(&[(0.0, 0.0), (1.0, 1.0)], 2.0).is_none());
        let p = rounded_poly(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], 50.0).expect("square");
        let b = p.bounds();
        assert!(b.left() >= 0.0 && b.right() <= 10.0, "radius clamps to half an edge");
    }

    #[test]
    fn tone_desaturates() {
        let gray = tone([255, 0, 0], 1.0, 0.0);
        assert!((gray.red() - gray.green()).abs() < 1e-4);
        assert!((tone([255, 0, 0], 1.0, 1.0).red() - 1.0).abs() < 1e-4);
        assert_eq!(tone([10, 20, 30], f32::NAN, 1.0).alpha(), 0.0);
    }

    #[test]
    fn non_finite_params_do_not_panic_or_paint_garbage() {
        for id in CAST {
            let c = cast(id);
            let mut p = params(Pose::Stand, f32::NAN);
            p.rotation = f32::INFINITY;
            p.squash = f32::NAN;
            p.t = f32::NAN;
            let _ = c.hit_regions(PointF::new(10.0, 10.0), &p);
            let mut pm = Pixmap::new(64, 64).expect("pixmap");
            c.draw(&mut pm.as_mut(), PointF::new(32.0, 60.0), &p);
        }
    }

    /// Review sheet: every cast member through poses, expression knobs and props. Faces come from `face::draw_face`.
    #[test]
    #[ignore]
    fn sheet_cast() {
        use crate::garden::PlantKind;
        let poses: [(Pose, Option<HeldProp>); 12] = [
            (Pose::Stand, None),
            (Pose::Walk { phase: 0.25 }, None),
            (Pose::Run { phase: 0.3 }, None),
            (Pose::Jump, None),
            (Pose::Sit { swing: 0.5 }, None),
            (Pose::Wave { phase: 0.2 }, None),
            (Pose::HighFive, None),
            (Pose::Hug, None),
            (Pose::Clap { phase: 0.1 }, None),
            (Pose::Water { phase: 0.3 }, Some(HeldProp::WateringCan)),
            (Pose::Stand, Some(HeldProp::Fruit(PlantKind::Strawberry))),
            (Pose::Sleep, None),
        ];
        let knobs: [fn(&mut DrawParams<'_>); 8] = [
            |p| p.expr.tilt = 0.18,
            |p| p.expr.turn = 0.5,
            |p| {
                p.expr.tremble = 2.0;
                p.expr.eyes = Eyes::Wide;
            },
            |p| p.expr.hands = Hands::CoverFace,
            |p| p.expr.hands = Hands::Clasped,
            |p| p.expr.hands = Hands::OnCheeks,
            |p| {
                p.expr.saturation = 0.25;
                p.expr.gloss = 0.3;
                p.expr.squash = 0.9;
            },
            |p| {
                p.flip_x = true;
                p.expr.particle = Some(Particle::Sparkle);
            },
        ];
        for id in CAST {
            let c = cast(id);
            let (w, h) = c.logical_size();
            let m = c.logical_margin();
            let (cw, ch) = (w + 2.0 * m, h + 2.0 * m);
            let cols = 6usize;
            let cells = poses.len() + knobs.len() + 6;
            let rows = cells.div_ceil(cols);
            let mut sheet = Pixmap::new((cw * cols as f32) as u32, (ch * rows as f32) as u32).expect("sheet");
            sheet.fill(tiny_skia::Color::from_rgba8(236, 240, 244, 255));
            let mut cell = 0usize;
            let mut put = |p: &DrawParams<'_>| {
                let (col, row) = (cell % cols, cell / cols);
                let feet = PointF::new(cw * (col as f32 + 0.5), ch * row as f32 + m + h);
                c.draw(&mut sheet.as_mut(), feet, p);
                cell += 1;
            };
            for (pose, held) in poses {
                let mut p = params(pose, 1.0);
                p.t = 0.7;
                p.held = held;
                put(&p);
            }
            for knob in knobs {
                let mut p = params(Pose::Stand, 1.0);
                p.t = 1.3;
                knob(&mut p);
                put(&p);
            }
            for d in [0.15, 0.35, 0.55, 0.8, 0.95] {
                let mut p = params(Pose::Stand, 1.0);
                p.dissolve = d;
                p.t = d * 3.0;
                put(&p);
            }
            let mut p = params(Pose::Stand, 1.0);
            p.rotation = 0.35;
            put(&p);
            let file = match id {
                CharacterId::TraSua => "cast_tra_sua",
                CharacterId::CucDa => "cast_cuc_da",
                CharacterId::OngMatTroi => "cast_ong_mat_troi",
                CharacterId::MeoMuop => "cast_meo_muop",
                CharacterId::BinhGiuNhiet => "cast_binh_giu_nhiet",
                CharacterId::HatMua => "cast_hat_mua",
                _ => "cast_may_me",
            };
            render::save_png_sheet(&sheet, file).expect("sheet written");
            let mut faces = Pixmap::new((cw * 7.0) as u32, (ch * 3.0) as u32).expect("faces");
            faces.fill(tiny_skia::Color::from_rgba8(236, 240, 244, 255));
            for (i, e) in Expression::ALL.iter().enumerate() {
                let mut p = params(Pose::Stand, 1.0);
                p.expr = crate::character::expression::params(*e);
                p.t = 0.6;
                c.draw(&mut faces.as_mut(), PointF::new(cw * ((i % 7) as f32 + 0.5), ch * (i / 7) as f32 + m + h), &p);
            }
            render::save_png_sheet(&faces, &format!("{file}_expr")).expect("sheet written");
            let mut big = Pixmap::new((w * 2.0 + 2.0 * m) as u32, (h * 2.0 + 2.0 * m) as u32).expect("big");
            big.fill(tiny_skia::Color::from_rgba8(236, 240, 244, 255));
            let mut p = params(Pose::Stand, 2.0);
            p.t = 0.4;
            c.draw(&mut big.as_mut(), PointF::new(w + m, h * 2.0 + m * 0.5), &p);
            render::save_png_sheet(&big, &format!("{file}_x2")).expect("sheet written");
        }
    }
}
