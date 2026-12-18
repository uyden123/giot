//! Cục Đá, Giọt's cousin: a crystal-clear ice cube with a deadpan face; melts by `DrawParams::dissolve` and leaves
//! in a puff of cold vapor.

use super::{anchors, draw_arms, draw_extras, draw_faded, draw_held, face_params, finite_or, regions, rounded_poly, segment, smooth, tone, AnchorSpec, ArmSpec, FaceSpec, Rig};
use crate::anim::clamp01;
use crate::character::face::{self, FaceGeom};
use crate::character::{BodyAnchors, Character, CharacterId, DrawParams, HitRegions};
use crate::geom::{PointF, RectF};
use crate::render::{self, kit};
use tiny_skia::{PathBuilder, PixmapMut, Transform};

const EDGE: [u8; 3] = [86, 164, 206];
const FRONT: [u8; 3] = [204, 239, 255];
const TOP: [u8; 3] = [240, 252, 255];
const SIDE: [u8; 3] = [158, 212, 240];
const INK: [u8; 3] = [40, 98, 134];
const PUDDLE: [u8; 3] = [176, 224, 248];
const WHITE: [u8; 3] = [255, 255, 255];

/// Front face of the solid cube, logical px; the top and right faces add the depth offset.
const W: f32 = 64.0;
const H: f32 = 62.0;
const DX: f32 = 10.0;
const DY: f32 = 13.0;
const ARM_W: f32 = 8.0;
const ARM_LEN: f32 = 11.0;
const SEED: u32 = 0x1CE;

#[derive(Clone, Debug, Default)]
pub struct CucDa {}

impl CucDa {
    pub fn new() -> CucDa {
        CucDa {}
    }
}

/// Cube outline at melt `m` (0 solid .. 1 gone): it slumps lower and wider, its corners round off, its arms melt in.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cube {
    w: f32,
    h: f32,
    dx: f32,
    dy: f32,
    r: f32,
    /// Left edge of the front face (the whole silhouette is centered on the feet).
    left: f32,
    m: f32,
}

impl Cube {
    fn at(dissolve: f32) -> Cube {
        let m = clamp01(finite_or(dissolve, 0.0));
        let (w, h) = (W * (1.0 + 0.16 * m), H * (1.0 - 0.62 * m));
        let (dx, dy) = (DX * (1.0 - 0.45 * m), DY * (1.0 - 0.7 * m));
        let r = (8.0 + 12.0 * m).min(w.min(h) * 0.45);
        Cube { w, h, dx, dy, r, left: -(w + dx) * 0.5, m }
    }

    fn right(&self) -> f32 {
        self.left + self.w
    }

    fn face(&self) -> FaceSpec {
        FaceSpec { center: (self.left + self.w * 0.5, -self.h * 0.5 + 1.0), eye_dx: 11.5, eye_r: 5.6, mouth_dy: 11.5, half_w: self.w * 0.5 }
    }

    fn arms(&self) -> ArmSpec {
        let f = self.face();
        ArmSpec {
            shoulder: ((self.w + self.dx) * 0.5 - 1.5, -self.h * 0.42),
            len: ARM_LEN * (1.0 - 0.6 * self.m),
            raise: 0.0,
            face_x: f.center.0,
            eye: (f.eye_dx, f.center.1),
            cheek: (f.eye_dx + 7.0, f.center.1 + 6.0),
            front_y: f.center.1 + 15.0,
            hand_r: 4.0,
        }
    }

    fn arm_w(&self) -> f32 {
        ARM_W * (1.0 - 0.4 * self.m)
    }

    fn anchor_spec(&self) -> AnchorSpec {
        AnchorSpec { head_top: (0.0, -self.h - self.dy), neck: (self.left + self.w * 0.5, -self.h * 0.2), head_w: self.w }
    }

    fn head(&self) -> RectF {
        RectF::new(self.left, -self.h - self.dy, self.right() + self.dx, -self.h * 0.5)
    }

    fn body(&self) -> RectF {
        RectF::new(self.left, -self.h * 0.5, self.right() + self.dx, 0.0)
    }

    /// Fully faded once the melt passes 0.85.
    fn opacity(&self) -> f32 {
        1.0 - smooth((self.m - 0.85) / 0.15)
    }

    /// Puddle and drips fade in over the first bit of melting.
    fn wet(&self) -> f32 {
        smooth(self.m / 0.12)
    }
}

fn face_geom(rig: &Rig, p: &DrawParams<'_>, cube: &Cube) -> FaceGeom {
    rig.face(&cube.face(), tone(INK, 1.0, p.expr.saturation), p.expr.turn)
}

#[cfg(test)]
pub(super) fn face_at(feet: PointF, p: &DrawParams<'_>) -> FaceGeom {
    face_geom(&Rig::new(feet, p, 0.0), p, &Cube::at(p.dissolve))
}

impl Character for CucDa {
    fn id(&self) -> CharacterId {
        CharacterId::CucDa
    }

    fn logical_size(&self) -> (f32, f32) {
        (90.0, 76.0)
    }

    fn logical_margin(&self) -> f32 {
        34.0
    }

    fn draw(&self, pm: &mut PixmapMut<'_>, feet: PointF, p: &DrawParams<'_>) {
        let cube = Cube::at(p.dissolve);
        let reach = (self.logical_size().0 + self.logical_margin()) * finite_or(p.scale, 1.0);
        draw_faded(pm, feet, reach, cube.opacity(), |pm, feet| paint(pm, feet, p, &cube));
    }

    fn hit_regions(&self, feet: PointF, p: &DrawParams<'_>) -> HitRegions {
        let cube = Cube::at(p.dissolve);
        regions(&Rig::new(feet, p, 0.0), cube.head(), cube.body(), &cube.arms(), p)
    }

    fn anchors(&self, feet: PointF, p: &DrawParams<'_>) -> BodyAnchors {
        let cube = Cube::at(p.dissolve);
        let rig = Rig::new(feet, p, 0.0);
        anchors(&rig, &cube.anchor_spec(), &face_geom(&rig, p, &cube), &cube.arms())
    }
}

fn paint(pm: &mut PixmapMut<'_>, feet: PointF, p: &DrawParams<'_>, cube: &Cube) {
    let rig = Rig::new(feet, p, 0.0);
    super::draw_ground_shadow(pm, feet, &rig, p, (cube.w + cube.dx) * 0.5 + 3.0);
    let sat = p.expr.saturation;
    let arms = cube.arms();
    let arm_colors = (tone(FRONT, 0.95, sat), tone(EDGE, 1.0, sat));
    draw_puddle(pm, &rig, cube, sat);
    draw_arms(pm, &rig, &arms, false, cube.arm_w(), arm_colors);
    draw_cube(pm, &rig, cube, p);
    let face = face_geom(&rig, p, cube);
    face::draw_face(pm, &face, &face_params(p), p.look, p.blink, p.t);
    draw_arms(pm, &rig, &arms, true, cube.arm_w(), arm_colors);
    if let Some(held) = p.held {
        draw_held(pm, &rig, held, arms.hand(rig.motion.right, 1.0), p);
    }
    draw_extras(pm, p, &anchors(&rig, &cube.anchor_spec(), &face, &arms), &face, None, SEED);
}

fn draw_puddle(pm: &mut PixmapMut<'_>, rig: &Rig, cube: &Cube, sat: f32) {
    let wet = cube.wet();
    if wet <= 0.0 {
        return;
    }
    let rx = (cube.w + cube.dx) * 0.5 + 4.0 + 22.0 * cube.m;
    let ry = 2.6 + 3.4 * cube.m;
    if let Some(puddle) = render::ellipse(0.0, -ry * 0.55, rx, ry) {
        render::fill(pm, &puddle, tone(PUDDLE, 0.55 * wet, sat), rig.ts);
        render::stroke(pm, &puddle, tone(EDGE, 0.5 * wet, sat), 1.1, rig.ts);
    }
    if let Some(glint) = render::ellipse(-rx * 0.45, -ry * 0.75, rx * 0.22, ry * 0.25) {
        render::fill(pm, &glint, tone(WHITE, 0.7 * wet, 1.0), rig.ts);
    }
}

fn draw_cube(pm: &mut PixmapMut<'_>, rig: &Rig, cube: &Cube, p: &DrawParams<'_>) {
    let sat = p.expr.saturation;
    let c = |rgb: [u8; 3], a: f32| tone(rgb, a, sat);
    let white = |a: f32| tone(WHITE, a, 1.0);
    let Cube { h, dx, dy, r, left, .. } = *cube;
    let (fr, top) = (cube.right(), -h);
    let Some(outline) = rounded_poly(&[(left, 0.0), (fr, 0.0), (fr + dx, -dy), (fr + dx, top - dy), (left + dx, top - dy), (left, top)], r) else {
        return;
    };
    render::fill(pm, &outline, c(FRONT, 0.86), rig.ts);
    kit::depth_fill(pm, &outline, rig.ts, Transform::identity(), top - dy, 0.0, kit::fade(kit::shade(c(SIDE, 1.0), 0.3), 0.55));
    kit::inner_glow(pm, &outline, rig.ts, Transform::identity(), fr - 15.0, -11.0, 24.0, white(0.6));
    let i = r * 0.55;
    if let Some(lid) = rounded_poly(&[(left + i, top - 0.6), (fr - 0.6, top - 0.6), (fr + dx - i, top - dy + 1.4), (left + dx + i, top - dy + 1.4)], r * 0.35) {
        render::fill(pm, &lid, c(TOP, 0.95), rig.ts);
    }
    if let Some(side) = rounded_poly(&[(fr + 0.6, -i), (fr + 0.6, top + 0.6), (fr + dx - 1.4, top - dy + i), (fr + dx - 1.4, -dy - i * 0.3)], r * 0.35) {
        render::fill(pm, &side, c(SIDE, 0.92), rig.ts);
    }
    let crease = c(EDGE, 0.55);
    if let Some(edge) = segment((left + r * 0.8, top), (fr, top)) {
        render::stroke(pm, &edge, crease, 1.2, rig.ts);
    }
    if let Some(edge) = segment((fr, top), (fr, -r * 0.8)) {
        render::stroke(pm, &edge, crease, 1.2, rig.ts);
    }
    if let Some(edge) = segment((left + r * 0.8, top + 1.8), (fr - 1.8, top + 1.8)) {
        render::stroke(pm, &edge, white(0.9), 1.4, rig.ts);
    }
    let gloss = p.expr.gloss.clamp(0.0, 1.0) * (1.0 + 0.4 * cube.m);
    if let Some(bevel) = render::rounded_rect(&RectF::new(left + 5.5, top + 6.0, fr - 5.5, -5.0), r * 0.7) {
        render::stroke(pm, &bevel, white(0.32), 1.3, rig.ts);
    }
    let band = [(left + 6.0, -9.0), (left + 13.0, -9.0), (fr - 9.0, top + 9.0), (fr - 16.0, top + 9.0)];
    if let Some(band) = rounded_poly(&band, 2.0) {
        render::fill(pm, &band, white(0.16 * gloss), rig.ts);
    }
    let streak = (h * 0.28).min(10.0);
    if let Some(s) = segment((left + 7.5, top + 8.0 + streak), (left + 7.5 + streak, top + 8.0)) {
        render::stroke(pm, &s, white(0.85 * gloss.min(1.0)), 3.4, rig.ts);
    }
    if let Some(dot) = render::circle(left + 11.5 + streak, top + 6.5, 1.6) {
        render::fill(pm, &dot, white(0.85 * gloss.min(1.0)), rig.ts);
    }
    for (bx, by, br) in [(fr - 12.0, -10.0f32, 2.2), (fr - 17.5, -6.5, 1.4), (fr - 9.0, -16.0, 1.2)] {
        if let Some(bubble) = render::circle(bx, by.max(top + 6.0), br) {
            render::stroke(pm, &bubble, white(0.6), 0.9, rig.ts);
        }
    }
    draw_drips(pm, rig, cube, p.t);
    let edge = c(EDGE, 1.0);
    let span = cube.w + dx;
    kit::lit_outline(pm, &outline, rig.ts, Transform::identity(), (left + span * 0.5, (top - dy) * 0.5), span * 0.6, 2.2, kit::mix(edge, c(TOP, 1.0), 0.45), kit::shade(edge, 0.3));
}

/// Meltwater beads sliding down the front face.
fn draw_drips(pm: &mut PixmapMut<'_>, rig: &Rig, cube: &Cube, t: f32) {
    let wet = cube.wet();
    if wet <= 0.0 {
        return;
    }
    let span = (cube.h - 12.0).max(2.0);
    for k in 0..2 {
        let x = cube.left + cube.w * (0.3 + 0.42 * k as f32);
        let phase = (finite_or(t, 0.0) * 0.45 + 0.5 * k as f32).rem_euclid(1.0);
        let y = -cube.h + 8.0 + span * phase;
        let mut pb = PathBuilder::new();
        pb.move_to(x, y - 4.5);
        pb.quad_to(x + 2.6, y + 0.6, x, y + 2.2);
        pb.quad_to(x - 2.6, y + 0.6, x, y - 4.5);
        pb.close();
        if let Some(drop) = pb.finish() {
            render::fill(pm, &drop, tone(PUDDLE, 0.9 * wet, 1.0), rig.ts);
            render::stroke(pm, &drop, tone(EDGE, 0.7 * wet, 1.0), 0.9, rig.ts);
        }
        if let Some(trail) = segment((x, (y - 12.0).max(-cube.h + 4.0)), (x, y - 5.0)) {
            render::stroke(pm, &trail, tone(WHITE, 0.45 * wet, 1.0), 1.2, rig.ts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::*;
    use crate::character::Pose;

    #[test]
    fn melting_shrinks_the_cube_and_its_hit_regions() {
        let c = CucDa::new();
        let feet = PointF::new(150.0, 200.0);
        let mut p = params(Pose::Stand, 1.0);
        let mut last_cov = u64::MAX;
        let mut last_top = f32::MIN;
        for d in [0.0, 0.2, 0.4, 0.6, 0.8] {
            p.dissolve = d;
            let cov = coverage(&render(&c, &p, (300, 240), feet));
            let head = c.hit_regions(feet, &p).head.expect("head");
            assert!(head.top > last_top, "melt {d}: head top must sink");
            if d > 0.2 {
                assert!(cov < last_cov, "melt {d}: less ice ({cov} vs {last_cov})");
            }
            last_cov = cov;
            last_top = head.top;
            assert!(c.anchors(feet, &p).head_top.y >= head.top - 1e-3);
        }
        assert!(last_cov > 0, "still visible at the scene's 0.8 melt");
    }

    #[test]
    fn fully_melted_ice_draws_nothing_but_keeps_regions() {
        let c = CucDa::new();
        let mut p = params(Pose::Stand, 1.0);
        p.dissolve = 1.0;
        let pm = render(&c, &p, (300, 240), PointF::new(150.0, 200.0));
        assert_eq!(coverage(&pm), 0);
        let r = c.hit_regions(PointF::new(150.0, 200.0), &p);
        assert!(r.head.is_some() && r.body.is_some());
    }

    #[test]
    fn puddle_appears_only_while_melting() {
        let c = CucDa::new();
        let feet = PointF::new(150.0, 200.0);
        let mut p = params(Pose::Stand, 1.0);
        let beside = PointF::new(feet.x + 52.0, feet.y - 2.0);
        assert_eq!(alpha_at(&render(&c, &p, (300, 240), feet), beside), 0);
        p.dissolve = 0.5;
        assert!(alpha_at(&render(&c, &p, (300, 240), feet), beside) > 0, "puddle spreads past the ice");
    }

    #[test]
    fn melted_arms_never_reach_below_the_feet() {
        let c = CucDa::new();
        let feet = PointF::new(150.0, 200.0);
        let mut p = params(Pose::Stand, 1.0);
        for d in [0.0, 0.4, 0.8] {
            p.dissolve = d;
            let hand = c.anchors(feet, &p).hand;
            assert!(hand.y < feet.y - 2.0, "melt {d}: hand at {hand:?}");
        }
    }

    #[test]
    fn melt_is_smooth() {
        let c = CucDa::new();
        let feet = PointF::new(150.0, 200.0);
        let mut p = params(Pose::Stand, 1.0);
        let solid = coverage(&render(&c, &p, (300, 240), feet)) as f64;
        for i in 0..100 {
            p.dissolve = i as f32 * 0.01;
            let a = coverage(&render(&c, &p, (300, 240), feet)) as f64;
            p.dissolve += 0.01;
            let b = coverage(&render(&c, &p, (300, 240), feet)) as f64;
            assert!((a - b).abs() <= solid * 0.08, "jump at melt {}: {a} -> {b}", p.dissolve);
        }
    }
}
