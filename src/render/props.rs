//! Scene props that are not held in hand, drawn into the actor's layer: rope (hang_rope), water-bubble parachute and its "bụp" pop, the big water bottle (sit_taskbar), Zzz bubble (doze), rain drops (ambient), splash, vapor puffs (Cục Đá), the Thùng Rác (chapter 2), and the 0.2.0 set for events, seasons and entrances (butterfly, soap bubble, paper plane, juggled drops, raincloud, skateboard, bobber, wire, balloon, bird, shooting star, kite, leaves, snowman, towel, lantern, lì xì, firework, cake, cloud beam, puddle, vine, flash, snowfall, sun). Positions are screen px; `draw` receives the layer origin.
//! Art is authored in logical px relative to `PropSpec::at` and multiplied by `scale`.

use super::{circle, ellipse, rgba, rounded_rect};
use crate::anim::{clamp01, ease_out_back, ease_out_cubic, lerp};
use crate::geom::{PointF, RectF};
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, Path, PathBuilder, PixmapMut, Transform};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prop {
    /// From the screen top point `top` down to the actor's hand at `PropSpec::at`.
    Rope { top: PointF },
    /// Bubble canopy above `at` (where its strings meet: the actor's raised hands); `open` 0..1 inflation.
    Parachute { open: f32 },
    /// Burst of the canopy, `t` seconds since the pop; same `at` as the parachute, gone after `POP_DURATION_S`.
    Pop { t: f32 },
    /// Bottle taller than Giọt standing at `at`; `tilt` radians while drinking.
    BigBottle { tilt: f32 },
    /// Sleep bubble near the head: it swells from `at` (the nose) and "z"s drift up and to the right.
    Zzz { t: f32 },
    /// A few drops falling around `at` (the ground point where they land).
    Rain { t: f32 },
    /// Droplets and a ripple thrown up from the impact point `at`; gone after `SPLASH_DURATION_S`.
    Splash { t: f32 },
    /// Cold vapor puffs rising from `at` (Cục Đá melting / leaving); loops while shown.
    Vapor { t: f32 },
    /// Cartoon Thùng Rác standing on the work-area bottom at `at`; `lid` 0 closed .. 1 open ("nuốt" gulp). Drawn on `LayerId::Prop`, in the bottom corner opposite the garden pot, while chapter 2 runs (`explore` shows it).
    TrashBin { lid: f32 },
    /// Butterfly crossing at `at`; `flap` 0..1 loops (`butterfly_chase`).
    Butterfly { flap: f32 },
    /// One soap bubble of `radius` logical px at `at`, `t` seconds since it was blown; clickable (`Reaction::Tapped`).
    SoapBubble { t: f32, radius: f32 },
    /// Paper plane at `at` pointing along `angle` (radians, clockwise on screen).
    PaperPlane { angle: f32 },
    /// Three juggled droplets circling above `at`; `t` loops.
    JuggleDrops { t: f32 },
    /// Tiny raincloud above `at` with a few drops under it; `t` loops, `fade` 0..1 grows it in and out.
    RainCloud { t: f32, fade: f32 },
    /// Skateboard under `at`; `roll` 0..1 turns the wheels.
    Skateboard { roll: f32 },
    /// Fishing bobber floating at `at`; `dip` 0..1 sinks it; the line runs up to the rod tip `from`.
    Bobber { dip: f32, from: PointF },
    /// Wire from `at` to `to`, sagging a little; `wobble` radians of sway.
    Wire { to: PointF, wobble: f32 },
    /// Balloon `hue` (0..=5) above `at` on a string that ends at `at`; `t` loops.
    Balloon { t: f32, hue: u8 },
    /// Small bird at `at`; `flap` 0..1 loops, `perched` stops the wings.
    Bird { flap: f32, perched: bool },
    /// Shooting star with a tail crossing from `at` along `angle`; `t` seconds since it started.
    ShootingStar { t: f32, angle: f32 },
    /// Kite above `at` on a string that ends at `at`; `t` loops with the wind.
    Kite { t: f32 },
    /// Autumn leaves falling around `at`; `t` loops.
    FallingLeaves { t: f32 },
    /// Snowman standing on `at`; `build` 0..1 stacks the three balls and adds the face.
    Snowman { build: f32 },
    /// Beach towel lying at `at`.
    Towel,
    /// Hanging lantern at `at` (Trung thu); `t` loops (glow and sway).
    Lantern { t: f32 },
    /// Floating red envelopes around `at`; `t` loops.
    LiXi { t: f32 },
    /// Firework burst at `at`, `t` seconds since it started, gone after `FIREWORK_DURATION_S`; `seed` varies colors.
    Firework { t: f32, seed: u32 },
    /// Birthday cake with candles standing on `at`; `lit` 0..1 flame strength.
    Cake { lit: f32 },
    /// Soft beam of light from above down to `at`; `t` loops, `fade` 0..1.
    CloudBeam { t: f32, fade: f32 },
    /// Puddle on the floor at `at`; `rise` 0..1 raises the splash column (teleport).
    Puddle { rise: f32 },
    /// Vine hanging from the screen top point `top` down to the actor's hand at `at`.
    Vine { top: PointF },
    /// Camera flash: white burst around `at`, `t` seconds since it fired, gone after `FLASH_DURATION_S`.
    Flash { t: f32 },
    /// Snow falling around `at`; `t` loops.
    Snowfall { t: f32 },
    /// Sun in the corner above `at` with rays; `t` loops.
    Sun { t: f32 },
    /// Paper boat floating with its waterline at `at` (`paper_boat`); `t` loops (bob and ripples).
    PaperBoat { t: f32 },
    /// Snail crawling on the ground at `at`, head toward `dir` (+1 right, -1 left); `t` loops (eye stalks, shell shine).
    Snail { t: f32, dir: f32 },
    /// Small cannon standing on `at`, barrel aimed up and toward `dir` (+1 right, -1 left); `fired` is seconds since the shot (negative = loaded).
    Cannon { dir: f32, fired: f32 },
    /// A thrown pillow centered on `at`, turned `angle` radians; `fade` 0..1 (a coworker's `pillow` tease).
    Pillow { angle: f32, fade: f32 },
    /// A water balloon centered on `at`; `squish` -0.2..0.2 wobbles it in flight; `fade` 0..1.
    WaterBalloon { squish: f32, fade: f32 },
    /// A feather centered on `at`, quill to tip along `angle`; `fade` 0..1 (`tickle`).
    Feather { angle: f32, fade: f32 },
    /// The dressing cloud around an actor standing on `at`: puffs in, churns with twinkles, bursts open at
    /// `DRESS_CLOUD_BURST_S` and is gone `DRESS_CLOUD_FADE_S` later; `t` seconds since it started.
    DressCloud { t: f32 },
    /// Three stickers shooting up out of a torn pack at `at` and fading; `t` seconds since the tear.
    StickerFly { t: f32 },
}

impl Prop {
    /// The props added in 0.2.0 (every one has art in `draw`; the original nine are not listed).
    pub fn is_new(&self) -> bool {
        !matches!(
            self,
            Prop::Rope { .. }
                | Prop::Parachute { .. }
                | Prop::Pop { .. }
                | Prop::BigBottle { .. }
                | Prop::Zzz { .. }
                | Prop::Rain { .. }
                | Prop::Splash { .. }
                | Prop::Vapor { .. }
                | Prop::TrashBin { .. }
        )
    }

    /// Whether a left click on the prop's pixels is meant to reach the event that draws it (`Reaction::Tapped`): soap bubbles, leaves, envelopes.
    pub fn clickable(&self) -> bool {
        matches!(self, Prop::SoapBubble { .. } | Prop::FallingLeaves { .. } | Prop::LiXi { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropSpec {
    pub prop: Prop,
    /// Screen px anchor.
    pub at: PointF,
}

/// How long the canopy burst stays visible (`Prop::Pop { t }`).
pub const POP_DURATION_S: f32 = 0.45;
/// How long a splash stays visible (`Prop::Splash { t }`).
pub const SPLASH_DURATION_S: f32 = 0.6;

/// How long a firework burst stays visible (`Prop::Firework { t, .. }`).
pub const FIREWORK_DURATION_S: f32 = 1.6;
/// How long the camera flash stays visible (`Prop::Flash { t }`).
pub const FLASH_DURATION_S: f32 = 0.3;

/// Seconds a one-shot prop stays visible; `None` for props that loop or hold until the show drops them.
pub fn lifetime(prop: &Prop) -> Option<f32> {
    match prop {
        Prop::Pop { .. } => Some(POP_DURATION_S),
        Prop::Splash { .. } => Some(SPLASH_DURATION_S),
        Prop::Firework { .. } => Some(FIREWORK_DURATION_S),
        Prop::Flash { .. } => Some(FLASH_DURATION_S),
        _ => None,
    }
}

/// Screen px added around every extent so anti-aliased edge pixels stay inside `bounds`.
const AA_PAD_PX: f32 = 2.0;

/// Screen-space extent, used to size the layer.
pub fn bounds(spec: &PropSpec, scale: f32) -> RectF {
    let r = match spec.prop {
        Prop::Rope { top } => rope_extent(local_of(top, spec.at, scale)),
        Prop::Parachute { open } => parachute_extent(open),
        Prop::Pop { .. } => pop_extent(),
        Prop::BigBottle { tilt } => bottle_extent(tilt),
        Prop::Zzz { .. } => ZZZ_EXTENT,
        Prop::Rain { .. } => rain_extent(),
        Prop::Splash { .. } => SPLASH_EXTENT,
        Prop::Vapor { .. } => VAPOR_EXTENT,
        Prop::TrashBin { lid } => trash_extent(lid),
        Prop::Butterfly { .. } => BUTTERFLY_EXTENT,
        Prop::SoapBubble { radius, .. } => bubble_extent(radius),
        Prop::PaperPlane { angle } => rotated_extent(PLANE_BOX, (0.0, 0.0), angle),
        Prop::JuggleDrops { .. } => JUGGLE_EXTENT,
        Prop::RainCloud { .. } => RAIN_CLOUD_EXTENT,
        Prop::Skateboard { .. } => SKATE_EXTENT,
        Prop::Bobber { from, .. } => bobber_extent(local_of(from, spec.at, scale)),
        Prop::Wire { to, .. } => wire_extent(local_of(to, spec.at, scale)),
        Prop::Balloon { .. } => BALLOON_EXTENT,
        Prop::Bird { .. } => BIRD_EXTENT,
        Prop::ShootingStar { t, angle } => star_extent(t, angle),
        Prop::Kite { .. } => KITE_EXTENT,
        Prop::FallingLeaves { .. } => LEAVES_EXTENT,
        Prop::Snowman { .. } => SNOWMAN_EXTENT,
        Prop::Towel => TOWEL_EXTENT,
        Prop::Lantern { .. } => lantern_extent(),
        Prop::LiXi { .. } => LIXI_EXTENT,
        Prop::Firework { .. } => FIREWORK_EXTENT,
        Prop::Cake { .. } => CAKE_EXTENT,
        Prop::CloudBeam { .. } => BEAM_EXTENT,
        Prop::Puddle { .. } => PUDDLE_EXTENT,
        Prop::Vine { top } => rope_extent(local_of(top, spec.at, scale)),
        Prop::Flash { .. } => FLASH_EXTENT,
        Prop::Snowfall { .. } => SNOWFALL_EXTENT,
        Prop::Sun { .. } => SUN_EXTENT,
        Prop::PaperBoat { .. } => BOAT_EXTENT,
        Prop::Snail { .. } => SNAIL_EXTENT,
        Prop::Cannon { .. } => CANNON_EXTENT,
        Prop::Pillow { angle, .. } => rotated_extent(PILLOW_BOX, (0.0, 0.0), angle),
        Prop::WaterBalloon { .. } => BALLOON_W_EXTENT,
        Prop::Feather { angle, .. } => rotated_extent(FEATHER_BOX, (0.0, 0.0), angle),
        Prop::DressCloud { .. } => DRESS_CLOUD_EXTENT,
        Prop::StickerFly { .. } => STICKER_FLY_EXTENT,
    };
    RectF::new(
        spec.at.x + r.left * scale - AA_PAD_PX,
        spec.at.y + r.top * scale - AA_PAD_PX,
        spec.at.x + r.right * scale + AA_PAD_PX,
        spec.at.y + r.bottom * scale + AA_PAD_PX,
    )
}

/// `origin` = screen position of the layer's top-left pixel.
pub fn draw(pm: &mut PixmapMut<'_>, spec: &PropSpec, origin: PointF, scale: f32) {
    let ts = Transform::from_row(scale, 0.0, 0.0, scale, spec.at.x - origin.x, spec.at.y - origin.y);
    let mut ink = Ink { pm, ts };
    match spec.prop {
        Prop::Rope { top } => draw_rope(&mut ink, local_of(top, spec.at, scale)),
        Prop::Parachute { open } => draw_parachute(&mut ink, open),
        Prop::Pop { t } => draw_pop(&mut ink, t),
        Prop::BigBottle { tilt } => draw_bottle(&mut ink, tilt),
        Prop::Zzz { t } => draw_zzz(&mut ink, t),
        Prop::Rain { t } => draw_rain(&mut ink, t),
        Prop::Splash { t } => draw_splash(&mut ink, t),
        Prop::Vapor { t } => draw_vapor(&mut ink, t),
        Prop::TrashBin { lid } => draw_trash_bin(&mut ink, lid),
        Prop::Butterfly { flap } => draw_butterfly(&mut ink, flap),
        Prop::SoapBubble { t, radius } => draw_soap_bubble(&mut ink, t, radius),
        Prop::PaperPlane { angle } => draw_paper_plane(&mut ink, angle),
        Prop::JuggleDrops { t } => draw_juggle_drops(&mut ink, t),
        Prop::RainCloud { t, fade } => draw_rain_cloud(&mut ink, t, fade),
        Prop::Skateboard { roll } => draw_skateboard(&mut ink, roll),
        Prop::Bobber { dip, from } => draw_bobber(&mut ink, dip, local_of(from, spec.at, scale)),
        Prop::Wire { to, wobble } => draw_wire(&mut ink, local_of(to, spec.at, scale), wobble),
        Prop::Balloon { t, hue } => draw_balloon(&mut ink, t, hue),
        Prop::Bird { flap, perched } => draw_bird(&mut ink, flap, perched),
        Prop::ShootingStar { t, angle } => draw_shooting_star(&mut ink, t, angle),
        Prop::Kite { t } => draw_kite(&mut ink, t),
        Prop::FallingLeaves { t } => draw_falling_leaves(&mut ink, t),
        Prop::Snowman { build } => draw_snowman(&mut ink, build),
        Prop::Towel => draw_towel(&mut ink),
        Prop::Lantern { t } => draw_lantern(&mut ink, t),
        Prop::LiXi { t } => draw_lixi(&mut ink, t),
        Prop::Firework { t, seed } => draw_firework(&mut ink, t, seed),
        Prop::Cake { lit } => draw_cake(&mut ink, lit),
        Prop::CloudBeam { t, fade } => draw_cloud_beam(&mut ink, t, fade),
        Prop::Puddle { rise } => draw_puddle(&mut ink, rise),
        Prop::Vine { top } => draw_vine(&mut ink, local_of(top, spec.at, scale)),
        Prop::Flash { t } => draw_flash(&mut ink, t),
        Prop::Snowfall { t } => draw_snowfall(&mut ink, t),
        Prop::Sun { t } => draw_sun(&mut ink, t),
        Prop::PaperBoat { t } => draw_paper_boat(&mut ink, t),
        Prop::Snail { t, dir } => draw_snail(&mut ink, t, dir),
        Prop::Cannon { dir, fired } => draw_cannon(&mut ink, dir, fired),
        Prop::Pillow { angle, fade } => draw_pillow(&mut ink, angle, fade),
        Prop::WaterBalloon { squish, fade } => draw_water_balloon(&mut ink, squish, fade),
        Prop::Feather { angle, fade } => draw_feather(&mut ink, angle, fade),
        Prop::DressCloud { t } => draw_dress_cloud(&mut ink, t),
        Prop::StickerFly { t } => draw_sticker_fly(&mut ink, t),
    }
}

/// Pixmap plus the logical-to-layer transform of the prop being drawn.
struct Ink<'p, 'a> {
    pm: &'p mut PixmapMut<'a>,
    ts: Transform,
}

impl<'a> Ink<'_, 'a> {
    fn with(&mut self, ts: Transform) -> Ink<'_, 'a> {
        Ink { pm: self.pm, ts }
    }

    fn fill(&mut self, path: Option<Path>, color: Color) {
        if let Some(path) = path {
            super::fill(self.pm, &path, color, self.ts);
        }
    }

    fn stroke(&mut self, path: Option<Path>, color: Color, width: f32) {
        if let Some(path) = path {
            super::stroke(self.pm, &path, color, width, self.ts);
        }
    }

    /// Soft contact shadow of something standing on the ground line (y = 0 at `at`).
    fn ground_shadow(&mut self, cy: f32, rx: f32, ry: f32) {
        super::kit::contact_shadow(self.pm, self.ts, 0.0, cy, rx, ry, 0.36);
    }

    fn fill_outlined(&mut self, path: Option<Path>, fill: Color, line: Color, width: f32) {
        if let Some(path) = path {
            super::fill(self.pm, &path, fill, self.ts);
            super::stroke(self.pm, &path, line, width, self.ts);
        }
    }
}

fn fade(color: Color, opacity: f32) -> Color {
    let mut c = color;
    c.apply_opacity(clamp01(opacity));
    c
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}

fn segment(a: (f32, f32), b: (f32, f32)) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.line_to(b.0, b.1);
    pb.finish()
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Option<Path> {
    tiny_skia::Rect::from_ltrb(left, top, right, bottom).map(PathBuilder::from_rect)
}

fn quad(a: (f32, f32), c: (f32, f32), b: (f32, f32)) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.quad_to(c.0, c.1, b.0, b.1);
    pb.finish()
}

/// Water drop with its round belly centered at (cx, cy), radius `r`, tip 2.2 r straight up.
fn teardrop(cx: f32, cy: f32, r: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - 2.2 * r);
    pb.cubic_to(cx + 0.55 * r, cy - 1.45 * r, cx + r, cy - 0.75 * r, cx + r, cy);
    pb.cubic_to(cx + r, cy + 0.55 * r, cx + 0.55 * r, cy + r, cx, cy + r);
    pb.cubic_to(cx - 0.55 * r, cy + r, cx - r, cy + 0.55 * r, cx - r, cy);
    pb.cubic_to(cx - r, cy - 0.75 * r, cx - 0.55 * r, cy - 1.45 * r, cx, cy - 2.2 * r);
    pb.close();
    pb.finish()
}

/// Glossy water drop whose tip points along `tip_dir` (unit vector), as flying droplets trail.
fn flying_drop(ink: &mut Ink<'_, '_>, x: f32, y: f32, r: f32, tip_dir: (f32, f32), opacity: f32) {
    let deg = (-tip_dir.0).atan2(tip_dir.1).to_degrees();
    let ts = ink.ts.pre_translate(x, y).pre_rotate(deg);
    let mut d = ink.with(ts);
    d.fill_outlined(teardrop(0.0, 0.0, r), fade(rgba(130, 200, 255, 235), opacity), fade(rgba(45, 120, 200, 255), opacity), 0.9);
    d.fill(circle(-0.35 * r, -0.25 * r, 0.3 * r), fade(rgba(255, 255, 255, 230), opacity));
}

fn rotate(p: (f32, f32), angle: f32) -> (f32, f32) {
    let (s, c) = angle.sin_cos();
    (p.0 * c - p.1 * s, p.0 * s + p.1 * c)
}

/// Axis-aligned box of `r` rotated by `angle` radians around `pivot`.
fn rotated_extent(r: RectF, pivot: (f32, f32), angle: f32) -> RectF {
    let corners = [(r.left, r.top), (r.right, r.top), (r.left, r.bottom), (r.right, r.bottom)];
    let mut out = RectF::new(f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y) in corners {
        let (dx, dy) = rotate((x - pivot.0, y - pivot.1), angle);
        let (px, py) = (pivot.0 + dx, pivot.1 + dy);
        out = RectF::new(out.left.min(px), out.top.min(py), out.right.max(px), out.bottom.max(py));
    }
    out
}


const ROPE_W: f32 = 4.2;
const ROPE_TWIST_STEP: f32 = 7.0;
const ROPE_MAX_TWISTS: usize = 600;
/// Masking tape holding the rope at the work-area top.
const TAPE: RectF = RectF::new(-13.0, -6.0, 13.0, 6.0);
const TAPE_TILT_DEG: f32 = -12.0;
const TAPE_REACH: f32 = 16.0;
const KNOT_REACH: f32 = 11.0;

fn local_of(top: PointF, at: PointF, scale: f32) -> (f32, f32) {
    ((top.x - at.x) / scale, (top.y - at.y) / scale)
}

fn rope_extent(top: (f32, f32)) -> RectF {
    let hand = RectF::new(-KNOT_REACH, -KNOT_REACH, KNOT_REACH, KNOT_REACH);
    let tape = RectF::new(top.0 - TAPE_REACH, top.1 - TAPE_REACH, top.0 + TAPE_REACH, top.1 + TAPE_REACH);
    hand.union(&tape)
}

fn draw_rope(ink: &mut Ink<'_, '_>, top: (f32, f32)) {
    let dark = rgba(122, 86, 44, 255);
    let body = rgba(214, 170, 108, 255);
    let len = (top.0 * top.0 + top.1 * top.1).sqrt();
    let (ux, uy) = if len > 0.5 { (top.0 / len, top.1 / len) } else { (0.0, -1.0) };
    let (nx, ny) = (-uy, ux);
    if len > 0.5 {
        ink.stroke(segment((0.0, 0.0), top), dark, ROPE_W + 2.0);
        ink.stroke(segment((0.0, 0.0), top), body, ROPE_W);
        let shine = segment((nx * 0.9, ny * 0.9), (top.0 + nx * 0.9, top.1 + ny * 0.9));
        ink.stroke(shine, rgba(242, 212, 160, 255), 0.9);
        let mut pb = PathBuilder::new();
        let twists = ((len / ROPE_TWIST_STEP) as usize).min(ROPE_MAX_TWISTS);
        for i in 1..twists {
            let d = i as f32 * ROPE_TWIST_STEP;
            let (cx, cy) = (ux * d, uy * d);
            pb.move_to(cx - nx * 1.7 - ux * 1.4, cy - ny * 1.7 - uy * 1.4);
            pb.line_to(cx + nx * 1.7 + ux * 1.4, cy + ny * 1.7 + uy * 1.4);
        }
        ink.stroke(pb.finish(), rgba(150, 108, 60, 255), 1.1);
    }
    let tail = (-ux * 8.0, -uy * 8.0);
    ink.stroke(segment((0.0, 0.0), (tail.0 + nx * 2.2, tail.1 + ny * 2.2)), dark, 2.6);
    ink.stroke(segment((0.0, 0.0), (tail.0 - nx * 2.2, tail.1 - ny * 2.2)), dark, 2.6);
    ink.stroke(segment((0.0, 0.0), (tail.0 + nx * 2.2, tail.1 + ny * 2.2)), body, 1.2);
    ink.stroke(segment((0.0, 0.0), (tail.0 - nx * 2.2, tail.1 - ny * 2.2)), body, 1.2);
    ink.fill_outlined(circle(0.0, 0.0, 4.2), body, dark, 1.4);
    let ts = ink.ts.pre_translate(top.0, top.1).pre_rotate(TAPE_TILT_DEG);
    let mut tape = ink.with(ts);
    tape.fill_outlined(rounded_rect(&TAPE, 2.0), rgba(255, 236, 170, 235), rgba(196, 164, 86, 255), 1.2);
    tape.stroke(segment((-9.0, -2.0), (9.0, -2.0)), rgba(255, 250, 225, 200), 1.0);
}


struct Canopy {
    /// Hem center y (strings converge at the origin below it).
    hem: f32,
    rx: f32,
    ry: f32,
}

fn canopy(open: f32) -> Canopy {
    let o = ease_out_cubic(clamp01(open));
    let rx = 16.0 + 44.0 * o;
    Canopy { hem: -(22.0 + 60.0 * o), rx, ry: rx * 0.8 }
}

const CANOPY_SCALLOPS: usize = 4;
const SCALLOP_DIP: f32 = 0.22;

fn parachute_extent(open: f32) -> RectF {
    let c = canopy(open);
    let reach = c.rx + 3.0;
    RectF::new(-reach, c.hem - c.ry - 3.0, reach, 3.0)
}

fn canopy_path(c: &Canopy) -> Option<Path> {
    let (rx, ry, hem) = (c.rx, c.ry, c.hem);
    let mut pb = PathBuilder::new();
    pb.move_to(-rx, hem);
    pb.cubic_to(-rx, hem - 0.552 * ry, -0.552 * rx, hem - ry, 0.0, hem - ry);
    pb.cubic_to(0.552 * rx, hem - ry, rx, hem - 0.552 * ry, rx, hem);
    let step = 2.0 * rx / CANOPY_SCALLOPS as f32;
    for k in 0..CANOPY_SCALLOPS {
        let x0 = rx - k as f32 * step;
        pb.quad_to(x0 - step * 0.5, hem + SCALLOP_DIP * rx, x0 - step, hem);
    }
    pb.close();
    pb.finish()
}

fn draw_parachute(ink: &mut Ink<'_, '_>, open: f32) {
    let c = canopy(open);
    let (rx, ry, hem) = (c.rx, c.ry, c.hem);
    let step = 2.0 * rx / CANOPY_SCALLOPS as f32;
    let mut strings = PathBuilder::new();
    for k in 0..=CANOPY_SCALLOPS {
        strings.move_to(-rx + k as f32 * step, hem);
        strings.line_to(0.0, 0.0);
    }
    ink.stroke(strings.finish(), rgba(70, 130, 190, 215), 1.2);
    ink.fill(canopy_path(&c), rgba(150, 212, 255, 150));
    ink.fill(ellipse(-0.12 * rx, hem - 0.52 * ry, 0.6 * rx, 0.34 * ry), rgba(255, 255, 255, 55));
    let mut gores = PathBuilder::new();
    for k in 1..CANOPY_SCALLOPS {
        let x = -rx + k as f32 * step;
        gores.move_to(0.0, hem - ry);
        gores.quad_to(x * 0.75, hem - ry * 0.55, x, hem);
    }
    ink.stroke(gores.finish(), rgba(60, 140, 215, 110), 1.2);
    ink.stroke(canopy_path(&c), rgba(52, 128, 205, 235), 2.4);
    let shine = quad((-0.66 * rx, hem - 0.3 * ry), (-0.62 * rx, hem - 0.86 * ry), (-0.18 * rx, hem - 0.9 * ry));
    ink.stroke(shine, rgba(255, 255, 255, 225), (0.08 * rx).max(1.6));
    ink.fill(circle(0.12 * rx, hem - 0.8 * ry, 0.06 * rx), rgba(255, 255, 255, 235));
    ink.fill(circle(0.42 * rx, hem - 0.38 * ry, 0.07 * rx), rgba(255, 255, 255, 120));
    ink.fill(circle(0.58 * rx, hem - 0.18 * ry, 0.045 * rx), rgba(255, 255, 255, 120));
}

const POP_DROPS: usize = 12;
const POP_LINES: usize = 10;
const POP_GRAVITY: f32 = 60.0;
const POP_DROP_R: f32 = 5.0;
/// Uneven flight distances so the droplets do not fly out as a perfect ring.
const POP_DROP_REACH: [f32; 5] = [0.95, 0.7, 0.85, 0.6, 0.9];

fn pop_center() -> (f32, f32, f32) {
    let c = canopy(1.0);
    (0.0, c.hem - c.ry * 0.5, c.rx)
}

fn pop_extent() -> RectF {
    let (cx, cy, r) = pop_center();
    let reach = r * 1.6 + 2.2 * POP_DROP_R + 4.0;
    RectF::new(cx - reach, cy - reach, cx + reach, cy + reach + POP_GRAVITY)
}

fn draw_pop(ink: &mut Ink<'_, '_>, t: f32) {
    let u = t / POP_DURATION_S;
    if !(0.0..1.0).contains(&u) {
        return;
    }
    let (cx, cy, r) = pop_center();
    let e = ease_out_cubic(u);
    let k = 1.0 - u;
    ink.fill(circle(cx, cy, r * (0.75 - 0.35 * u)), rgba(170, 222, 255, (90.0 * k * k) as u8));
    ink.stroke(circle(cx, cy, r * (0.7 + 0.6 * e)), fade(rgba(255, 255, 255, 230), k), 0.6 + 3.0 * k);
    ink.stroke(circle(cx, cy, r * (0.6 + 0.5 * e)), fade(rgba(90, 170, 235, 200), k), 0.5 + 1.6 * k);
    let burst = 1.0 - smoothstep(0.0, 0.6, u);
    if burst > 0.0 {
        let mut pb = PathBuilder::new();
        for i in 0..POP_LINES {
            let a = (i as f32 + 0.5) * TAU / POP_LINES as f32;
            let (dx, dy) = (a.cos(), a.sin());
            let (r0, r1) = (r * (0.95 + 0.3 * e), r * (1.15 + 0.45 * e));
            pb.move_to(cx + dx * r0, cy + dy * r0);
            pb.line_to(cx + dx * r1, cy + dy * r1);
        }
        let lines = pb.finish();
        if let Some(lines) = lines {
            super::stroke(ink.pm, &lines, fade(rgba(255, 255, 255, 240), burst), 4.2, ink.ts);
            super::stroke(ink.pm, &lines, fade(rgba(70, 150, 230, 255), burst), 2.0, ink.ts);
        }
    }
    for i in 0..POP_DROPS {
        let a = (i as f32 + 0.25) * TAU / POP_DROPS as f32;
        let (dx, dy) = (a.cos(), a.sin());
        let dist = r * (0.55 + POP_DROP_REACH[i % POP_DROP_REACH.len()] * e);
        let (x, y) = (cx + dx * dist, cy + dy * dist + POP_GRAVITY * u * u);
        flying_drop(ink, x, y, POP_DROP_R * (1.0 - 0.45 * u), (-dx, -dy), k);
    }
}


const BOTTLE_BOX: RectF = RectF::new(-34.0, -174.0, 34.0, 2.0);
/// Water surface height in bottle coordinates when upright.
const BOTTLE_WATER_Y: f32 = -104.0;
/// Inside wall of the bottle (bottom corners, body, shoulders, neck), clockwise from the bottom left.
const BOTTLE_INSIDE: [(f32, f32); 18] = [
    (-22.0, -2.5),
    (22.0, -2.5),
    (28.5, -6.0),
    (29.5, -10.0),
    (29.5, -108.0),
    (28.0, -116.0),
    (22.0, -122.0),
    (16.0, -128.0),
    (12.5, -136.0),
    (12.5, -146.0),
    (-12.5, -146.0),
    (-12.5, -136.0),
    (-16.0, -128.0),
    (-22.0, -122.0),
    (-28.0, -116.0),
    (-29.5, -108.0),
    (-29.5, -10.0),
    (-28.5, -6.0),
];
const CLIP_MAX: usize = 40;

fn bottle_extent(tilt: f32) -> RectF {
    rotated_extent(BOTTLE_BOX, (0.0, 0.0), tilt)
}

fn bottle_outline() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(-22.0, 0.0);
    pb.line_to(22.0, 0.0);
    pb.quad_to(32.0, 0.0, 32.0, -10.0);
    pb.line_to(32.0, -108.0);
    pb.cubic_to(32.0, -124.0, 15.0, -126.0, 15.0, -136.0);
    pb.line_to(15.0, -146.0);
    pb.line_to(-15.0, -146.0);
    pb.line_to(-15.0, -136.0);
    pb.cubic_to(-15.0, -126.0, -32.0, -124.0, -32.0, -108.0);
    pb.line_to(-32.0, -10.0);
    pb.quad_to(-32.0, 0.0, -22.0, 0.0);
    pb.close();
    pb.finish()
}

/// The part of polygon `poly` below the horizontal line `y = level` (y grows downward), Sutherland-Hodgman.
/// Returns the clipped point count in `out` and the cut points where the outline crosses the line.
fn clip_below(poly: &[(f32, f32)], level: f32, out: &mut [(f32, f32); CLIP_MAX]) -> (usize, [Option<(f32, f32)>; 2]) {
    let mut n = 0;
    let mut cuts = [None; 2];
    let mut ncut = 0;
    let mut push = |p: (f32, f32), n: &mut usize| {
        if let Some(slot) = out.get_mut(*n) {
            *slot = p;
            *n += 1;
        }
    };
    for (&p, &q) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (p_in, q_in) = (p.1 >= level, q.1 >= level);
        if p_in {
            push(p, &mut n);
        }
        if p_in != q_in {
            let f = (level - p.1) / (q.1 - p.1);
            let x = (p.0 + (q.0 - p.0) * f, level);
            push(x, &mut n);
            if let Some(slot) = cuts.get_mut(ncut) {
                *slot = Some(x);
            }
            ncut += 1;
        }
    }
    (n, cuts)
}

fn draw_bottle(ink: &mut Ink<'_, '_>, tilt: f32) {
    let deg = tilt.to_degrees();
    let outline = rgba(60, 125, 190, 255);
    ink.with(ink.ts.pre_rotate(deg)).fill(bottle_outline(), rgba(228, 244, 255, 130));
    let mut inside = [(0.0, 0.0); BOTTLE_INSIDE.len()];
    for (dst, &src) in inside.iter_mut().zip(BOTTLE_INSIDE.iter()) {
        *dst = rotate(src, tilt);
    }
    let level = rotate((0.0, BOTTLE_WATER_Y), tilt).1;
    let mut water = [(0.0, 0.0); CLIP_MAX];
    let (n, cuts) = clip_below(&inside, level, &mut water);
    if let Some((first, rest)) = water.get(..n).and_then(|w| w.split_first()) {
        let mut pb = PathBuilder::new();
        pb.move_to(first.0, first.1);
        for p in rest {
            pb.line_to(p.0, p.1);
        }
        pb.close();
        ink.fill(pb.finish(), rgba(70, 160, 245, 165));
    }
    if let [Some(a), Some(b)] = cuts {
        ink.stroke(segment(a, b), rgba(195, 232, 255, 235), 2.0);
    }
    for (x, y, r) in [(-12.0, -30.0, 2.6), (8.0, -58.0, 1.8), (15.0, -22.0, 2.0), (-4.0, -92.0, 1.6)] {
        let (bx, by) = rotate((x, y), tilt);
        if by > level + r + 1.0 {
            ink.stroke(circle(bx, by, r), rgba(225, 245, 255, 200), 1.0);
        }
    }
    let mut b = ink.with(ink.ts.pre_rotate(deg));
    let mut ribs = PathBuilder::new();
    for y in [-16.0, -24.0, -96.0] {
        ribs.move_to(-30.0, y);
        ribs.quad_to(0.0, y + 3.0, 30.0, y);
    }
    b.stroke(ribs.finish(), rgba(120, 170, 215, 150), 1.4);
    b.fill(rounded_rect(&RectF::new(-31.0, -84.0, 31.0, -48.0), 2.0), rgba(255, 255, 255, 240));
    b.fill(rect(-31.0, -84.0, 31.0, -80.0), rgba(60, 140, 230, 255));
    b.fill(rect(-31.0, -52.0, 31.0, -48.0), rgba(60, 140, 230, 255));
    b.fill_outlined(teardrop(0.0, -61.0, 7.0), rgba(80, 170, 250, 255), rgba(40, 110, 200, 255), 1.4);
    b.fill(circle(-2.6, -62.5, 1.9), rgba(255, 255, 255, 240));
    b.stroke(quad((-14.0, -54.0), (0.0, -50.0), (14.0, -54.0)), rgba(80, 170, 250, 255), 1.6);
    b.fill(rounded_rect(&RectF::new(-26.0, -102.0, -20.0, -14.0), 3.0), rgba(255, 255, 255, 150));
    b.stroke(quad((-24.0, -112.0), (-22.0, -124.0), (-11.0, -130.0)), rgba(255, 255, 255, 170), 2.4);
    b.stroke(bottle_outline(), outline, 2.6);
    let cap = RectF::new(-18.0, -162.0, 18.0, -146.0);
    b.fill_outlined(rounded_rect(&cap, 4.0), rgba(45, 125, 225, 255), rgba(25, 80, 160, 255), 2.0);
    let mut grip = PathBuilder::new();
    for x in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        grip.move_to(x, -158.5);
        grip.line_to(x, -149.5);
    }
    b.stroke(grip.finish(), rgba(25, 80, 160, 170), 1.2);
    let nozzle = RectF::new(-8.0, -172.0, 8.0, -161.0);
    b.fill_outlined(rounded_rect(&nozzle, 4.0), rgba(236, 246, 255, 255), rgba(25, 80, 160, 255), 1.8);
    b.stroke(segment((-14.0, -159.0), (-14.0, -150.0)), rgba(255, 255, 255, 150), 1.6);
}


const ZZZ_EXTENT: RectF = RectF::new(-8.0, -83.0, 59.0, 5.0);
const ZZZ_BREATH_S: f32 = 2.6;
const ZZZ_LETTER_S: f32 = 2.4;
const ZZZ_LETTERS: usize = 3;

fn draw_zzz(ink: &mut Ink<'_, '_>, t: f32) {
    let k = 0.5 - 0.5 * (TAU * t / ZZZ_BREATH_S).cos();
    let r = 5.0 + 13.0 * k;
    let (bx, by) = (0.62 * r + 1.0, -0.78 * r - 1.0);
    ink.fill_outlined(circle(bx, by, r), rgba(205, 235, 255, 95), rgba(110, 170, 225, 215), 1.5);
    ink.stroke(quad((bx - 0.62 * r, by - 0.05 * r), (bx - 0.6 * r, by - 0.6 * r), (bx - 0.05 * r, by - 0.66 * r)), rgba(255, 255, 255, 220), 1.4);
    ink.fill(circle(bx + 0.3 * r, by - 0.45 * r, 0.12 * r + 0.5), rgba(255, 255, 255, 230));
    for i in 0..ZZZ_LETTERS {
        let u = (t / ZZZ_LETTER_S + i as f32 / ZZZ_LETTERS as f32).rem_euclid(1.0);
        let alpha = smoothstep(0.0, 0.15, u) * (1.0 - smoothstep(0.7, 1.0, u));
        if alpha <= 0.0 {
            continue;
        }
        let x = 26.0 + 16.0 * u + 2.5 * (TAU * (u + i as f32 * 0.3)).sin();
        let y = -24.0 - 44.0 * u;
        let h = (6.0 + 7.0 * u) * 0.5;
        let mut pb = PathBuilder::new();
        pb.move_to(-h, -h);
        pb.line_to(h, -h);
        pb.line_to(-h, h);
        pb.line_to(h, h);
        let ts = ink.ts.pre_translate(x, y).pre_rotate(-6.0);
        if let Some(z) = pb.finish() {
            super::stroke(ink.pm, &z, fade(rgba(255, 255, 255, 235), alpha), 4.8, ts);
            super::stroke(ink.pm, &z, fade(rgba(72, 84, 170, 255), alpha), 2.4, ts);
        }
    }
}


/// Drops above the ground at `at`: x offset, fall speed (logical px/s), phase, belly radius.
const RAIN_DROPS: [(f32, f32, f32, f32); 6] = [
    (-62.0, 260.0, 0.00, 4.4),
    (-30.0, 300.0, 0.47, 3.9),
    (-4.0, 240.0, 0.21, 4.7),
    (24.0, 280.0, 0.73, 4.2),
    (52.0, 250.0, 0.36, 4.4),
    (74.0, 310.0, 0.88, 3.6),
];
const RAIN_FALL: f32 = 170.0;
const RAIN_SPLASH_S: f32 = 0.3;
const RAIN_STREAK: f32 = 10.0;
const RAIN_RIPPLE: f32 = 17.0;

fn rain_extent() -> RectF {
    let (mut left, mut right) = (0.0f32, 0.0f32);
    for (x, ..) in RAIN_DROPS {
        left = left.min(x);
        right = right.max(x);
    }
    let reach = RAIN_RIPPLE + 2.0;
    let r = RAIN_DROPS.iter().map(|d| d.3).fold(0.0, f32::max);
    RectF::new(left - reach, -RAIN_FALL - 2.2 * r - RAIN_STREAK - 2.0, right + reach, 8.0)
}

fn draw_rain(ink: &mut Ink<'_, '_>, t: f32) {
    for (x, speed, phase, r) in RAIN_DROPS {
        let fall_s = RAIN_FALL / speed;
        let cycle = fall_s + RAIN_SPLASH_S;
        let s = (t / cycle + phase).rem_euclid(1.0) * cycle;
        if s < fall_s {
            let y = -RAIN_FALL + speed * s;
            let alpha = clamp01((y + RAIN_FALL) / 25.0);
            ink.stroke(segment((x, y - 2.2 * r - RAIN_STREAK), (x, y - 2.2 * r - 2.0)), fade(rgba(120, 185, 240, 150), alpha), 1.2);
            let mut d = ink.with(ink.ts);
            d.fill_outlined(teardrop(x, y - r, r), fade(rgba(130, 200, 255, 235), alpha), fade(rgba(45, 120, 200, 255), alpha), 0.9);
            d.fill(circle(x - 0.35 * r, y - 1.25 * r, 0.3 * r), fade(rgba(255, 255, 255, 230), alpha));
        } else {
            let p = (s - fall_s) / RAIN_SPLASH_S;
            let rx = 3.0 + (RAIN_RIPPLE - 3.0) * ease_out_cubic(p);
            ink.stroke(ellipse(x, 0.0, rx, rx * 0.3), fade(rgba(70, 150, 225, 220), 1.0 - p), 1.4);
            let hop = -70.0 * p * RAIN_SPLASH_S + 230.0 * (p * RAIN_SPLASH_S).powi(2);
            for side in [-1.0, 1.0] {
                ink.fill(circle(x + side * (4.0 + 12.0 * p), hop - 1.0, 1.6), fade(rgba(110, 185, 250, 235), 1.0 - p));
            }
        }
    }
}


/// Droplets thrown up from the impact: launch velocity (logical px/s) and radius.
const SPLASH_DROPS: [(f32, f32, f32); 7] = [
    (-110.0, -230.0, 3.2),
    (-70.0, -280.0, 2.6),
    (-30.0, -310.0, 3.0),
    (0.0, -340.0, 2.2),
    (25.0, -300.0, 2.8),
    (65.0, -270.0, 3.2),
    (105.0, -220.0, 2.6),
];
const SPLASH_GRAVITY: f32 = 1100.0;
const SPLASH_RIPPLE: f32 = 65.0;
const SPLASH_EXTENT: RectF = RectF::new(-72.0, -62.0, 72.0, 21.0);

fn draw_splash(ink: &mut Ink<'_, '_>, t: f32) {
    let u = t / SPLASH_DURATION_S;
    if !(0.0..1.0).contains(&u) {
        return;
    }
    let k = 1.0 - u;
    let rx = 10.0 + (SPLASH_RIPPLE - 10.0) * ease_out_cubic(u);
    ink.stroke(ellipse(0.0, 0.0, rx, rx * 0.28), fade(rgba(80, 160, 230, 230), k), 0.6 + 2.0 * k);
    if u > 0.15 {
        let r2 = rx * 0.6;
        ink.stroke(ellipse(0.0, 0.0, r2, r2 * 0.28), fade(rgba(120, 190, 245, 200), k), 0.6 + 1.2 * k);
    }
    if u < 0.4 {
        let h = 26.0 * (PI * u / 0.4).sin();
        let w = 18.0 + 30.0 * u;
        let pts = [
            (-0.8 * w, -0.7 * h),
            (-0.55 * w, -0.42 * h),
            (-0.3 * w, -h),
            (0.0, -0.55 * h),
            (0.3 * w, -h),
            (0.55 * w, -0.42 * h),
            (0.8 * w, -0.7 * h),
        ];
        let mut pb = PathBuilder::new();
        pb.move_to(-w, 0.0);
        for (x, y) in pts {
            pb.line_to(x, y);
        }
        pb.line_to(w, 0.0);
        pb.quad_to(0.0, 0.25 * h, -w, 0.0);
        pb.close();
        let fade_in = clamp01(1.4 - u / 0.4);
        ink.fill_outlined(pb.finish(), fade(rgba(140, 205, 255, 175), fade_in), fade(rgba(60, 140, 215, 255), fade_in), 1.6);
        for (x, y) in [pts[0], pts[2], pts[4], pts[6]] {
            ink.fill(circle(x, y - 2.0, 2.2), fade(rgba(150, 210, 255, 240), fade_in));
        }
    }
    for (vx, vy, r) in SPLASH_DROPS {
        let (x, y) = (vx * t, vy * t + 0.5 * SPLASH_GRAVITY * t * t);
        if y > 0.0 {
            continue;
        }
        let (dx, dy) = (vx, vy + SPLASH_GRAVITY * t);
        let len = (dx * dx + dy * dy).sqrt().max(1e-3);
        flying_drop(ink, x, y, r * (1.0 - 0.4 * u), (-dx / len, -dy / len), 1.0 - u * u);
    }
}


const VAPOR_PUFFS: [f32; 5] = [-14.0, 10.0, -4.0, 16.0, -18.0];
const VAPOR_PERIOD_S: f32 = 1.9;
const VAPOR_RISE: f32 = 96.0;
const VAPOR_EXTENT: RectF = RectF::new(-54.0, -130.0, 54.0, 2.0);

/// Three overlapping lobes; one path so the overlaps do not double the alpha.
fn puff(cx: f32, cy: f32, s: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.push_circle(cx - 0.55 * s, cy + 0.15 * s, 0.62 * s);
    pb.push_circle(cx + 0.5 * s, cy + 0.2 * s, 0.55 * s);
    pb.push_circle(cx, cy - 0.2 * s, 0.75 * s);
    pb.finish()
}

fn sparkle(cx: f32, cy: f32, s: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - s);
    pb.quad_to(cx, cy, cx + s, cy);
    pb.quad_to(cx, cy, cx, cy + s);
    pb.quad_to(cx, cy, cx - s, cy);
    pb.quad_to(cx, cy, cx, cy - s);
    pb.close();
    pb.finish()
}

fn draw_vapor(ink: &mut Ink<'_, '_>, t: f32) {
    for (i, x0) in VAPOR_PUFFS.into_iter().enumerate() {
        let u = (t / VAPOR_PERIOD_S + i as f32 / VAPOR_PUFFS.len() as f32).rem_euclid(1.0);
        let alpha = (PI * u).sin();
        let cx = x0 + 7.0 * (TAU * u * 0.8 + i as f32).sin();
        let cy = -8.0 - VAPOR_RISE * u;
        let s = 8.0 + 14.0 * u;
        ink.fill(puff(cx, cy + 0.6, s * 1.08), fade(rgba(165, 205, 232, 130), alpha));
        ink.fill(puff(cx, cy, s), fade(rgba(242, 251, 255, 215), alpha));
        ink.fill(circle(cx - 0.25 * s, cy - 0.45 * s, 0.18 * s), fade(rgba(255, 255, 255, 230), alpha));
    }
    for j in 0..3 {
        let u = (t / 2.3 + j as f32 * 0.37).rem_euclid(1.0);
        let s = 3.6 * (PI * u).sin();
        let (x, y) = (-20.0 + 20.0 * j as f32 + 5.0 * (TAU * u).sin(), -20.0 - 70.0 * u);
        ink.fill_outlined(sparkle(x, y, s), rgba(225, 245, 255, 240), rgba(110, 175, 230, 220), 0.8);
    }
}


/// Lid hinge (back right of the rim); the lid swings up around it.
const LID_HINGE: (f32, f32) = (54.0, -120.0);
const LID_OPEN_DEG: f32 = 105.0;
/// Lid plus the upper teeth hanging under its rim.
const LID_BOX: RectF = RectF::new(-60.0, -146.0, 60.0, -102.0);
/// Mouth opening seen from slightly above: its front lip runs along the rim band, its back rises above it.
const MOUTH_CENTER_Y: f32 = -122.0;
const MOUTH_RX: f32 = 47.0;
const MOUTH_RY_OPEN: f32 = 11.5;
const BIN_BODY_EXTENT: RectF = RectF::new(-57.0, -136.0, 57.0, 8.0);

fn trash_extent(lid: f32) -> RectF {
    let angle = (clamp01(lid) * LID_OPEN_DEG).to_radians();
    BIN_BODY_EXTENT.union(&rotated_extent(LID_BOX, LID_HINGE, angle))
}

fn bin_body() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(-34.0, 0.0);
    pb.line_to(34.0, 0.0);
    pb.quad_to(42.0, 0.0, 42.4, -8.0);
    pb.line_to(50.0, -112.0);
    pb.line_to(-50.0, -112.0);
    pb.line_to(-42.4, -8.0);
    pb.quad_to(-42.0, 0.0, -34.0, 0.0);
    pb.close();
    pb.finish()
}

fn lid_dome() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(-56.0, -120.0);
    pb.line_to(56.0, -120.0);
    pb.cubic_to(56.0, -131.0, 30.0, -137.0, 0.0, -137.0);
    pb.cubic_to(-30.0, -137.0, -56.0, -131.0, -56.0, -120.0);
    pb.close();
    pb.finish()
}

fn draw_trash_bin(ink: &mut Ink<'_, '_>, lid: f32) {
    let lid = clamp01(lid);
    let k = smoothstep(0.1, 0.7, lid);
    let ink_line = rgba(52, 64, 74, 255);
    let metal = rgba(128, 152, 164, 255);
    ink.ground_shadow(2.0, 54.0, 6.0);
    ink.fill(bin_body(), metal);
    let mut light = PathBuilder::new();
    light.move_to(-40.5, -12.0);
    light.line_to(-31.0, -12.0);
    light.line_to(-37.0, -108.0);
    light.line_to(-47.5, -108.0);
    light.close();
    ink.fill(light.finish(), rgba(170, 192, 203, 255));
    let mut shade = PathBuilder::new();
    shade.move_to(33.0, -6.0);
    shade.line_to(41.5, -8.0);
    shade.line_to(49.0, -108.0);
    shade.line_to(38.0, -108.0);
    shade.close();
    ink.fill(shade.finish(), rgba(102, 124, 138, 255));
    let mut ribs = PathBuilder::new();
    let mut shine = PathBuilder::new();
    for x in [-24.0, -8.0, 8.0, 24.0] {
        ribs.move_to(x * 1.05, -62.0);
        ribs.line_to(x * 0.95, -14.0);
        shine.move_to(x * 1.05 + 2.2, -62.0);
        shine.line_to(x * 0.95 + 2.2, -14.0);
    }
    ink.stroke(ribs.finish(), rgba(92, 114, 128, 255), 2.6);
    ink.stroke(shine.finish(), rgba(168, 189, 200, 255), 1.2);
    ink.stroke(bin_body(), ink_line, 3.0);
    ink.fill_outlined(rounded_rect(&RectF::new(-54.0, -121.0, 54.0, -110.0), 5.0), rgba(108, 130, 143, 255), ink_line, 2.6);
    if lid > 0.02 {
        draw_bin_mouth(ink, ease_out_cubic(clamp01(lid * 1.6)), k);
    }
    if let Some(scrap) = paper_scrap() {
        super::fill(ink.pm, &scrap, rgba(250, 248, 240, 255), ink.ts);
        super::stroke(ink.pm, &scrap, ink_line, 1.6, ink.ts);
        ink.stroke(quad((-41.0, -112.0), (-37.0, -110.0), (-35.0, -106.0)), rgba(150, 150, 140, 255), 1.0);
    }
    draw_bin_eyes(ink, k);
    let ts = ink.ts.pre_rotate_at(lid * LID_OPEN_DEG, LID_HINGE.0, LID_HINGE.1);
    let mut l = ink.with(ts);
    if k > 0.0 {
        let mut teeth = PathBuilder::new();
        for x in [-36.0f32, -18.0, 0.0, 18.0, 36.0] {
            teeth.move_to(x - 6.5, -118.0);
            teeth.line_to(x, -118.0 + 14.0 * k);
            teeth.line_to(x + 6.5, -118.0);
            teeth.close();
        }
        l.fill_outlined(teeth.finish(), rgba(250, 250, 245, 255), ink_line, 1.2);
    }
    l.fill_outlined(lid_dome(), rgba(116, 140, 154, 255), ink_line, 2.8);
    l.fill_outlined(rounded_rect(&RectF::new(-58.0, -124.0, 58.0, -117.0), 3.5), rgba(98, 120, 134, 255), ink_line, 2.4);
    l.stroke(quad((-40.0, -128.0), (-28.0, -134.0), (-10.0, -134.5)), rgba(205, 222, 230, 220), 2.2);
    l.fill_outlined(rounded_rect(&RectF::new(-12.0, -144.0, 12.0, -136.0), 3.5), rgba(92, 112, 125, 255), ink_line, 2.2);
}

/// Dark gaping opening on the rim with a tongue and lower teeth; `gape` 0..1 opens it, `bite` 0..1 grows the teeth.
fn draw_bin_mouth(ink: &mut Ink<'_, '_>, gape: f32, bite: f32) {
    let ink_line = rgba(52, 64, 74, 255);
    let ry = lerp(2.0, MOUTH_RY_OPEN, gape);
    ink.fill(ellipse(0.0, MOUTH_CENTER_Y, MOUTH_RX, ry), rgba(26, 20, 28, 255));
    ink.fill(ellipse(4.0, MOUTH_CENTER_Y + 0.4 * ry, 20.0, 0.4 * ry), rgba(150, 62, 78, 255));
    if bite > 0.0 {
        let mut teeth = PathBuilder::new();
        for x in [-21.0f32, -7.0, 7.0, 21.0] {
            let lip = MOUTH_CENTER_Y + ry * (1.0 - (x / MOUTH_RX).powi(2)).sqrt();
            teeth.move_to(x - 5.5, lip + 0.5);
            teeth.line_to(x, lip - 9.0 * bite);
            teeth.line_to(x + 5.5, lip + 0.5);
            teeth.close();
        }
        ink.fill_outlined(teeth.finish(), rgba(250, 250, 245, 255), ink_line, 1.2);
    }
    ink.stroke(ellipse(0.0, MOUTH_CENTER_Y, MOUTH_RX, ry), ink_line, 2.4);
}

fn paper_scrap() -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(-46.0, -121.0);
    pb.line_to(-40.0, -125.0);
    pb.line_to(-33.0, -122.0);
    pb.line_to(-27.0, -124.0);
    pb.line_to(-25.0, -116.0);
    pb.line_to(-29.0, -109.0);
    pb.line_to(-33.0, -103.0);
    pb.line_to(-38.0, -106.0);
    pb.line_to(-43.0, -104.0);
    pb.line_to(-44.0, -112.0);
    pb.close();
    pb.finish()
}

/// Drowsy, innocent eyes while the lid rests; wide hungry eyes under angry brows as it opens (`k` 0..1).
fn draw_bin_eyes(ink: &mut Ink<'_, '_>, k: f32) {
    let ink_line = rgba(40, 48, 56, 255);
    for side in [-1.0f32, 1.0] {
        let (ex, ey) = (side * 17.0, -86.0);
        let (rx, ry) = (8.5 + 1.5 * k, 9.5 + 2.0 * k);
        ink.fill_outlined(ellipse(ex, ey, rx, ry), rgba(255, 255, 255, 255), ink_line, 2.0);
        let pr = lerp(4.8, 3.2, k);
        let px = ex - side * 1.5 * (1.0 - k);
        ink.fill(circle(px, ey + 2.0 * (1.0 - k), pr), rgba(36, 40, 48, 255));
        ink.fill(circle(px - 1.3, ey + 2.0 * (1.0 - k) - 1.5, pr * 0.32), rgba(255, 255, 255, 255));
        let lid_drop = (1.0 - k) * 0.55;
        if lid_drop > 0.02 {
            let top = ey - ry - 1.0;
            let edge = ey - ry + 2.0 * ry * lid_drop;
            let mut pb = PathBuilder::new();
            pb.move_to(ex - rx - 1.2, top);
            pb.line_to(ex + rx + 1.2, top);
            pb.line_to(ex + rx + 1.2, edge);
            pb.quad_to(ex, edge + 2.5, ex - rx - 1.2, edge);
            pb.close();
            ink.fill(pb.finish(), rgba(128, 152, 164, 255));
            ink.stroke(quad((ex - rx, edge), (ex, edge + 2.5), (ex + rx, edge)), ink_line, 2.0);
        }
        if k > 0.0 {
            let brow = segment((ex - side * 2.0, ey - ry - 2.0 + 3.0 * k), (ex + side * 11.0, ey - ry - 6.0 - 2.0 * k));
            ink.stroke(brow, fade(ink_line, k), 3.2);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// 0.2.0 props: random events, seasonal scenes and the new entrances.

fn water_line() -> Color {
    rgba(45, 120, 200, 255)
}

fn bbox(points: &[(f32, f32)]) -> RectF {
    points.iter().fold(RectF::new(f32::MAX, f32::MAX, f32::MIN, f32::MIN), |r, p| {
        RectF::new(r.left.min(p.0), r.top.min(p.1), r.right.max(p.0), r.bottom.max(p.1))
    })
}

fn upright_drop(ink: &mut Ink<'_, '_>, x: f32, y: f32, r: f32, opacity: f32) {
    flying_drop(ink, x, y, r, (0.0, 1.0), opacity);
}

const BUTTERFLY_EXTENT: RectF = RectF::new(-17.0, -15.0, 17.0, 15.0);

fn draw_butterfly(ink: &mut Ink<'_, '_>, flap: f32) {
    let beat = 0.3 + 0.7 * (TAU * flap).cos().abs();
    let edge = rgba(120, 58, 24, 255);
    for side in [-1.0f32, 1.0] {
        let mut w = ink.with(ink.ts.pre_translate(side * 6.5 * beat, -5.5).pre_rotate(side * 22.0));
        w.fill_outlined(ellipse(0.0, 0.0, 6.8 * beat + 0.4, 8.0), rgba(255, 166, 64, 255), edge, 1.0);
        w.fill(circle(0.0, -2.5, 1.6 * beat), rgba(255, 250, 235, 235));
        let mut w = ink.with(ink.ts.pre_translate(side * 4.5 * beat, 5.0).pre_rotate(side * -18.0));
        w.fill_outlined(ellipse(0.0, 0.0, 4.6 * beat + 0.4, 5.6), rgba(255, 208, 98, 255), edge, 1.0);
        ink.stroke(quad((0.0, -6.0), (side * 2.0, -11.0), (side * 5.0, -13.5)), rgba(60, 34, 24, 255), 0.8);
    }
    ink.fill_outlined(ellipse(0.0, 0.0, 1.7, 6.8), rgba(70, 40, 30, 255), rgba(36, 20, 14, 255), 0.6);
}

fn bubble_radius(radius: f32) -> f32 {
    if radius.is_finite() {
        radius.clamp(2.0, 90.0)
    } else {
        2.0
    }
}

fn bubble_extent(radius: f32) -> RectF {
    let r = bubble_radius(radius) * 1.1 + 1.0;
    RectF::new(-r, -r, r, r)
}

fn draw_soap_bubble(ink: &mut Ink<'_, '_>, t: f32, radius: f32) {
    let r = bubble_radius(radius);
    let wob = 1.0 + 0.045 * (TAU * 1.3 * t).sin();
    let (rx, ry) = (r * wob, r / wob);
    let line = 0.8 + 0.025 * r;
    ink.fill(ellipse(0.0, 0.0, rx, ry), rgba(200, 228, 255, 48));
    ink.fill(ellipse(0.12 * rx, 0.2 * ry, 0.8 * rx, 0.74 * ry), rgba(255, 190, 225, 30));
    ink.stroke(ellipse(0.0, 0.0, rx, ry), rgba(110, 180, 240, 205), line);
    ink.stroke(quad((0.15 * rx, 0.9 * ry), (0.85 * rx, 0.75 * ry), (0.93 * rx, 0.05 * ry)), rgba(255, 150, 205, 150), line * 1.2);
    ink.stroke(quad((-0.9 * rx, -0.1 * ry), (-0.8 * rx, -0.8 * ry), (-0.1 * rx, -0.93 * ry)), rgba(140, 235, 200, 140), line * 1.2);
    ink.stroke(quad((-0.62 * rx, -0.28 * ry), (-0.58 * rx, -0.72 * ry), (-0.2 * rx, -0.76 * ry)), rgba(255, 255, 255, 235), (0.09 * r).max(1.4));
    ink.fill(circle(0.4 * rx, -0.42 * ry, (0.05 * r).max(0.9)), rgba(255, 255, 255, 220));
}

const PLANE_BOX: RectF = RectF::new(-15.0, -10.0, 16.0, 10.0);

fn draw_paper_plane(ink: &mut Ink<'_, '_>, angle: f32) {
    let mut p = ink.with(ink.ts.pre_rotate(angle.to_degrees()));
    let edge = rgba(96, 118, 150, 255);
    let mut upper = PathBuilder::new();
    upper.move_to(15.0, 0.0);
    upper.line_to(-13.0, -9.0);
    upper.line_to(-6.0, -0.5);
    upper.close();
    let mut lower = PathBuilder::new();
    lower.move_to(15.0, 0.0);
    lower.line_to(-13.0, 9.0);
    lower.line_to(-6.0, 0.5);
    lower.close();
    p.fill_outlined(lower.finish(), rgba(206, 220, 242, 255), edge, 1.0);
    p.fill_outlined(upper.finish(), rgba(252, 254, 255, 255), edge, 1.0);
    p.stroke(segment((15.0, 0.0), (-9.0, 0.0)), rgba(150, 170, 200, 255), 0.9);
}

const JUGGLE_CENTER: (f32, f32) = (0.0, -34.0);
const JUGGLE_RADII: (f32, f32) = (28.0, 20.0);
const JUGGLE_DROP_R: f32 = 4.4;
const JUGGLE_EXTENT: RectF = RectF::new(-34.0, -67.0, 34.0, -8.0);

fn draw_juggle_drops(ink: &mut Ink<'_, '_>, t: f32) {
    for i in 0..3 {
        let a = TAU * (t * 0.9 + i as f32 / 3.0);
        let (x, y) = (JUGGLE_CENTER.0 + JUGGLE_RADII.0 * a.sin(), JUGGLE_CENTER.1 + JUGGLE_RADII.1 * a.cos());
        upright_drop(ink, x, y, JUGGLE_DROP_R, 1.0);
    }
}

const RAIN_CLOUD_EXTENT: RectF = RectF::new(-36.0, -110.0, 36.0, 4.0);
const RAIN_CLOUD_DROPS: [(f32, f32); 5] = [(-20.0, 0.0), (-9.0, 0.37), (2.0, 0.71), (12.0, 0.18), (22.0, 0.55)];

fn draw_rain_cloud(ink: &mut Ink<'_, '_>, t: f32, grow: f32) {
    let k = clamp01(grow);
    if k <= 0.0 {
        return;
    }
    let s = 26.0 * ease_out_cubic(k);
    let alpha = smoothstep(0.0, 0.4, k);
    for (x, phase) in RAIN_CLOUD_DROPS {
        let u = (t * 1.5 + phase).rem_euclid(1.0);
        let y = -70.0 + 68.0 * u;
        let a = alpha * smoothstep(0.0, 0.12, u) * (1.0 - smoothstep(0.9, 1.0, u));
        ink.stroke(segment((x, y - 8.0), (x, y - 3.5)), fade(rgba(120, 185, 240, 160), a), 1.1);
        upright_drop(ink, x, y, 2.6, a);
    }
    let y = -80.0;
    ink.fill(puff(0.0, y + 1.2, s * 1.04), fade(rgba(96, 112, 140, 255), alpha));
    ink.fill(puff(0.0, y, s), fade(rgba(176, 190, 212, 255), alpha));
    ink.fill(puff(-0.15 * s, y - 0.18 * s, s * 0.7), fade(rgba(206, 216, 232, 255), alpha));
    ink.stroke(quad((-0.45 * s, y - 0.3 * s), (-0.3 * s, y - 0.8 * s), (0.05 * s, y - 0.85 * s)), fade(rgba(255, 255, 255, 190), alpha), 1.4);
}

const SKATE_EXTENT: RectF = RectF::new(-33.0, -18.0, 33.0, 2.0);

fn draw_skateboard(ink: &mut Ink<'_, '_>, roll: f32) {
    let mut deck = PathBuilder::new();
    deck.move_to(-29.0, -13.0);
    deck.quad_to(-26.0, -8.5, -20.0, -8.5);
    deck.line_to(20.0, -8.5);
    deck.quad_to(26.0, -8.5, 29.0, -13.0);
    let deck = deck.finish();
    ink.stroke(deck.clone(), rgba(120, 40, 30, 255), 6.0);
    ink.stroke(deck, rgba(232, 96, 72, 255), 4.0);
    ink.stroke(segment((-16.0, -9.8), (16.0, -9.8)), rgba(255, 222, 200, 230), 0.9);
    for x in [-15.0, 15.0] {
        ink.fill(rect(x - 3.0, -7.0, x + 3.0, -5.0), rgba(120, 124, 136, 255));
        ink.fill_outlined(circle(x, -3.6, 3.6), rgba(250, 236, 200, 255), rgba(90, 70, 50, 255), 1.0);
        for k in 0..2 {
            let (s, c) = (TAU * roll + k as f32 * PI / 2.0).sin_cos();
            ink.stroke(segment((x - c * 2.6, -3.6 - s * 2.6), (x + c * 2.6, -3.6 + s * 2.6)), rgba(120, 90, 60, 255), 0.8);
        }
    }
}

const BOBBER_BOX: RectF = RectF::new(-20.0, -16.0, 20.0, 11.0);
const BOBBER_R: f32 = 5.0;
const BOBBER_SINK: f32 = 7.0;

fn bobber_sag(from: (f32, f32)) -> (f32, f32) {
    let top = (0.0, -BOBBER_R - 4.0);
    let len = ((from.0 - top.0).powi(2) + (from.1 - top.1).powi(2)).sqrt();
    ((from.0 + top.0) * 0.5, (from.1 + top.1) * 0.5 + 0.08 * len + 3.0)
}

fn bobber_extent(from: (f32, f32)) -> RectF {
    let line = bbox(&[from, (0.0, -BOBBER_R - 4.0), bobber_sag(from)]).inflate(3.0);
    BOBBER_BOX.union(&line)
}

fn draw_bobber(ink: &mut Ink<'_, '_>, dip: f32, from: (f32, f32)) {
    let d = clamp01(dip);
    let cy = -3.0 + BOBBER_SINK * d;
    let sag = bobber_sag(from);
    let mut line = PathBuilder::new();
    line.move_to(from.0, from.1);
    line.quad_to(sag.0, sag.1, 0.0, cy - BOBBER_R - 2.0);
    let line = line.finish();
    ink.stroke(line.clone(), rgba(90, 100, 112, 160), 1.5);
    ink.stroke(line, rgba(240, 244, 248, 235), 0.7);
    ink.stroke(ellipse(0.0, 1.0, 9.0 + 3.0 * d, 2.6 + 0.8 * d), rgba(110, 180, 240, 210), 1.0);
    if d > 0.15 {
        ink.stroke(ellipse(0.0, 1.0, 13.0 + 5.0 * d, 3.8 + 1.2 * d), fade(rgba(150, 205, 250, 200), d), 0.8);
    }
    ink.fill_outlined(circle(0.0, cy, BOBBER_R), rgba(255, 252, 248, 255), rgba(120, 60, 50, 255), 0.9);
    let mut cap = PathBuilder::new();
    cap.move_to(-BOBBER_R, cy);
    super::particles::shape::arc(&mut cap, 0.0, cy, BOBBER_R, BOBBER_R, PI, TAU);
    cap.close();
    ink.fill_outlined(cap.finish(), rgba(236, 62, 60, 255), rgba(120, 30, 30, 255), 0.9);
    ink.stroke(segment((0.0, cy - BOBBER_R), (0.0, cy - BOBBER_R - 2.6)), rgba(120, 60, 50, 255), 1.2);
    ink.fill(circle(-1.8, cy - 2.2, 0.9), rgba(255, 255, 255, 220));
}

const WIRE_MAX_WOBBLE: f32 = 0.6;

fn wire_sag(len: f32) -> f32 {
    2.0 * (2.0 + 0.012 * len)
}

fn wire_control(to: (f32, f32), wobble: f32) -> (f32, f32) {
    let len = (to.0 * to.0 + to.1 * to.1).sqrt().max(1e-3);
    let mut n = (-to.1 / len, to.0 / len);
    if n.1 < 0.0 {
        n = (-n.0, -n.1);
    }
    let dip = wire_sag(len) + len * 0.2 * wobble.clamp(-WIRE_MAX_WOBBLE, WIRE_MAX_WOBBLE);
    (to.0 * 0.5 + n.0 * dip, to.1 * 0.5 + n.1 * dip)
}

/// Screen point at curve parameter `s` (0 at `at`, 1 at `to`) of the wire drawn for `Prop::Wire { to, wobble }`: where a walker stands on it.
pub fn wire_point(at: PointF, to: PointF, wobble: f32, s: f32, scale: f32) -> PointF {
    let end = local_of(to, at, scale);
    let c = wire_control(end, wobble);
    let u = 1.0 - s;
    PointF::new(at.x + scale * (2.0 * u * s * c.0 + s * s * end.0), at.y + scale * (2.0 * u * s * c.1 + s * s * end.1))
}

fn wire_extent(to: (f32, f32)) -> RectF {
    let len = (to.0 * to.0 + to.1 * to.1).sqrt();
    let reach = wire_sag(len) + len * 0.2 * WIRE_MAX_WOBBLE;
    let mid = (to.0 * 0.5, to.1 * 0.5);
    bbox(&[(0.0, 0.0), to, (mid.0 - reach, mid.1 - reach), (mid.0 + reach, mid.1 + reach)]).inflate(6.0)
}

fn draw_wire(ink: &mut Ink<'_, '_>, to: (f32, f32), wobble: f32) {
    let c = wire_control(to, wobble);
    let mut wire = PathBuilder::new();
    wire.move_to(0.0, 0.0);
    wire.quad_to(c.0, c.1, to.0, to.1);
    let wire = wire.finish();
    ink.stroke(wire.clone(), rgba(50, 54, 64, 255), 2.6);
    ink.stroke(wire, rgba(176, 182, 196, 255), 1.0);
    for (x, y) in [(0.0, 0.0), to] {
        ink.fill_outlined(circle(x, y, 3.6), rgba(210, 214, 224, 255), rgba(50, 54, 64, 255), 1.2);
    }
}

const BALLOON_EXTENT: RectF = RectF::new(-26.0, -88.0, 26.0, 4.0);
/// Fill and outline colors.
type Duo = ((u8, u8, u8), (u8, u8, u8));

const BALLOON_COLORS: [Duo; 6] = [
    ((240, 80, 100), (150, 30, 50)),
    ((250, 180, 60), (160, 100, 20)),
    ((90, 190, 120), (30, 110, 60)),
    ((80, 160, 235), (30, 90, 160)),
    ((170, 110, 230), (96, 50, 150)),
    ((255, 130, 180), (170, 60, 110)),
];

fn draw_balloon(ink: &mut Ink<'_, '_>, t: f32, hue: u8) {
    let ((r, g, b), (ir, ig, ib)) = BALLOON_COLORS[usize::from(hue) % BALLOON_COLORS.len()];
    let (bx, by) = (5.0 * (0.9 * t).sin(), -64.0 + 3.0 * (1.3 * t).sin());
    let mut string = PathBuilder::new();
    string.move_to(bx, by + 20.0);
    string.cubic_to(bx - 6.0 * (1.7 * t).sin(), by + 34.0, bx + 6.0 * (1.1 * t).sin(), by + 48.0, 0.0, 0.0);
    ink.stroke(string.finish(), rgba(90, 90, 100, 230), 0.9);
    let mut knot = PathBuilder::new();
    knot.move_to(bx, by + 17.5);
    knot.line_to(bx - 2.6, by + 21.5);
    knot.line_to(bx + 2.6, by + 21.5);
    knot.close();
    ink.fill_outlined(knot.finish(), rgba(r, g, b, 255), rgba(ir, ig, ib, 255), 0.8);
    ink.fill_outlined(ellipse(bx, by, 15.0, 18.0), rgba(r, g, b, 255), rgba(ir, ig, ib, 255), 1.3);
    ink.stroke(quad((bx - 10.0, by - 2.0), (bx - 10.0, by - 12.0), (bx - 3.0, by - 14.5)), rgba(255, 255, 255, 215), 2.0);
    ink.fill(circle(bx - 4.0, by - 9.5, 1.2), rgba(255, 255, 255, 235));
}

const BIRD_EXTENT: RectF = RectF::new(-18.0, -27.0, 17.0, 2.0);

fn draw_bird(ink: &mut Ink<'_, '_>, flap: f32, perched: bool) {
    let (body, belly, wing, line) = (rgba(120, 178, 240, 255), rgba(238, 244, 252, 255), rgba(82, 140, 220, 255), rgba(40, 80, 150, 255));
    for x in [-2.5, 2.5] {
        ink.stroke(segment((x, -3.0), (x, -0.5)), rgba(230, 150, 60, 255), 1.1);
    }
    let mut tail = PathBuilder::new();
    tail.move_to(-6.0, -10.0);
    tail.line_to(-16.0, -13.0);
    tail.line_to(-15.0, -6.5);
    tail.close();
    ink.fill_outlined(tail.finish(), wing, line, 0.9);
    ink.fill_outlined(ellipse(0.0, -9.0, 8.5, 6.5), body, line, 1.0);
    ink.fill(ellipse(1.5, -6.8, 5.5, 3.6), belly);
    let lift = if perched { -8.0 } else { -55.0 * (TAU * flap).sin() };
    let mut w = ink.with(ink.ts.pre_translate(-1.0, -11.0).pre_rotate(lift));
    w.fill_outlined(ellipse(-4.0, 0.0, 6.2, 3.0), wing, line, 0.9);
    ink.fill_outlined(circle(6.0, -15.0, 4.6), body, line, 1.0);
    let mut beak = PathBuilder::new();
    beak.move_to(10.2, -16.2);
    beak.line_to(15.0, -14.6);
    beak.line_to(10.2, -13.2);
    beak.close();
    ink.fill_outlined(beak.finish(), rgba(255, 196, 70, 255), rgba(170, 110, 20, 255), 0.7);
    ink.fill(circle(7.4, -16.0, 1.0), rgba(30, 30, 40, 255));
}

const STAR_SPEED: f32 = 480.0;
const STAR_TAIL: f32 = 90.0;
const STAR_R: f32 = 7.0;
const STAR_TAIL_SEGMENTS: usize = 18;

fn star_head(t: f32, angle: f32) -> (f32, f32) {
    let d = STAR_SPEED * t.max(0.0);
    (d * angle.cos(), d * angle.sin())
}

fn star_extent(t: f32, angle: f32) -> RectF {
    let head = star_head(t, angle);
    let tail = (head.0 - STAR_TAIL * angle.cos(), head.1 - STAR_TAIL * angle.sin());
    bbox(&[head, tail]).inflate(14.0)
}

fn draw_shooting_star(ink: &mut Ink<'_, '_>, t: f32, angle: f32) {
    if t < 0.0 {
        return;
    }
    let head = star_head(t, angle);
    let (dx, dy) = (angle.cos(), angle.sin());
    let along = |f: f32| (head.0 - dx * STAR_TAIL * f, head.1 - dy * STAR_TAIL * f);
    for k in 0..STAR_TAIL_SEGMENTS {
        let (f0, f1) = (k as f32 / STAR_TAIL_SEGMENTS as f32, (k + 1) as f32 / STAR_TAIL_SEGMENTS as f32);
        let a = (1.0 - f0).powf(1.5);
        ink.stroke(segment(along(f0), along(f1)), rgba(190, 220, 255, (150.0 * a) as u8), 7.0 * (1.0 - f0) + 1.0);
        ink.stroke(segment(along(f0), along(f1)), rgba(255, 252, 235, (230.0 * a) as u8), 3.0 * (1.0 - f0) + 0.6);
    }
    for j in 0..3 {
        let twinkle = (TAU * (t * 3.0 + j as f32 * 0.33)).sin().abs();
        let (x, y) = along(0.25 + 0.25 * j as f32);
        let off = 4.0 - 4.0 * j as f32;
        ink.fill(sparkle(x - dy * off, y + dx * off, 3.2 * twinkle), rgba(255, 246, 200, 235));
    }
    ink.fill(circle(head.0, head.1, 12.0), rgba(255, 240, 180, 70));
    let star = super::particles::shape::star(head.0, head.1, STAR_R, 0.45 * STAR_R, t * 3.0, 5);
    ink.fill_outlined(star, rgba(255, 224, 98, 255), rgba(205, 135, 20, 255), 1.1);
}

const KITE_EXTENT: RectF = RectF::new(-62.0, -154.0, 62.0, 4.0);
const KITE_TAIL_LEN: f32 = 36.0;

fn kite_tail_point(bottom: (f32, f32), f: f32, t: f32) -> (f32, f32) {
    (bottom.0 + 7.0 * (f * TAU * 1.5 + 3.0 * t).sin() * f, bottom.1 + KITE_TAIL_LEN * f)
}

fn draw_kite(ink: &mut Ink<'_, '_>, t: f32) {
    let (kx, ky) = (26.0 * (0.9 * t).sin(), -112.0 + 14.0 * (1.7 * t + 1.0).sin());
    let tilt = 0.35 * (0.9 * t + 0.6).cos();
    let down = rotate((0.0, 20.0), tilt);
    let bottom = (kx + down.0, ky + down.1);
    ink.stroke(quad((0.0, 0.0), (bottom.0 * 0.4, bottom.1 * 0.5 + 10.0), bottom), rgba(80, 70, 60, 200), 0.9);
    let mut wave = PathBuilder::new();
    wave.move_to(bottom.0, bottom.1);
    for i in 1..=8 {
        let p = kite_tail_point(bottom, i as f32 / 8.0, t);
        wave.line_to(p.0, p.1);
    }
    ink.stroke(wave.finish(), rgba(120, 70, 50, 230), 1.1);
    let bows = [rgba(240, 84, 84, 255), rgba(255, 214, 80, 255), rgba(84, 170, 240, 255)];
    for (f, color) in [0.3f32, 0.55, 0.8].into_iter().zip(bows) {
        let (x, y) = kite_tail_point(bottom, f, t);
        ink.fill_outlined(circle(x, y, 3.2), color, rgba(90, 50, 40, 255), 0.7);
    }
    let mut k = ink.with(ink.ts.pre_translate(kx, ky).pre_rotate(tilt.to_degrees()));
    let (top, right, low, left, mid) = ((0.0, -20.0), (15.0, -3.0), (0.0, 20.0), (-15.0, -3.0), (0.0, -3.0));
    let panels = [
        ([top, right, mid], rgba(240, 84, 84, 255)),
        ([right, low, mid], rgba(255, 214, 80, 255)),
        ([low, left, mid], rgba(84, 170, 240, 255)),
        ([left, top, mid], rgba(110, 200, 130, 255)),
    ];
    for (pts, color) in panels {
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        pb.line_to(pts[1].0, pts[1].1);
        pb.line_to(pts[2].0, pts[2].1);
        pb.close();
        k.fill(pb.finish(), color);
    }
    let mut frame = PathBuilder::new();
    frame.move_to(top.0, top.1);
    for p in [right, low, left] {
        frame.line_to(p.0, p.1);
    }
    frame.close();
    let spar = rgba(90, 50, 40, 255);
    k.stroke(frame.finish(), spar, 1.3);
    k.stroke(segment(top, low), spar, 0.9);
    k.stroke(segment(left, right), spar, 0.9);
}

const LEAVES_EXTENT: RectF = RectF::new(-96.0, -156.0, 96.0, 16.0);
const LEAF_LANES: [f32; 7] = [-62.0, -36.0, -12.0, 14.0, 40.0, 64.0, -2.0];
const LEAF_COLORS: [Duo; 4] = [
    ((236, 132, 40), (150, 70, 24)),
    ((214, 70, 44), (130, 36, 24)),
    ((246, 188, 60), (160, 110, 24)),
    ((178, 98, 40), (110, 56, 24)),
];
const LEAF_FALL_S: f32 = 4.0;

fn draw_falling_leaves(ink: &mut Ink<'_, '_>, t: f32) {
    for (i, x0) in LEAF_LANES.into_iter().enumerate() {
        let phase = i as f32 * 0.31;
        let u = (t / LEAF_FALL_S + phase).rem_euclid(1.0);
        let a = smoothstep(0.0, 0.08, u) * (1.0 - smoothstep(0.9, 1.0, u));
        let (x, y) = (x0 + 18.0 * (TAU * u * 1.3 + phase * 6.0).sin(), -140.0 + 140.0 * u);
        let ((r, g, b), (ir, ig, ib)) = LEAF_COLORS[i % LEAF_COLORS.len()];
        let mut leaf = ink.with(ink.ts.pre_translate(x, y).pre_rotate((TAU * u * 1.5 + phase * 5.0).to_degrees()));
        let mut body = PathBuilder::new();
        body.move_to(0.0, -10.0);
        body.cubic_to(8.0, -5.0, 8.0, 5.0, 0.0, 10.0);
        body.cubic_to(-8.0, 5.0, -8.0, -5.0, 0.0, -10.0);
        body.close();
        leaf.fill_outlined(body.finish(), fade(rgba(r, g, b, 255), a), fade(rgba(ir, ig, ib, 255), a), 1.0);
        leaf.stroke(segment((0.0, -8.0), (0.0, 13.0)), fade(rgba(ir, ig, ib, 255), a), 0.9);
    }
}

const SNOWMAN_EXTENT: RectF = RectF::new(-34.0, -80.0, 34.0, 4.0);
/// Ball center y, radius, and the `build` span over which it grows.
const SNOW_BALLS: [(f32, f32, f32, f32); 3] = [(-17.0, 17.0, 0.0, 0.35), (-44.0, 13.0, 0.3, 0.65), (-64.0, 10.0, 0.6, 0.9)];

fn draw_snowman(ink: &mut Ink<'_, '_>, build: f32) {
    let b = clamp01(build);
    let (white, shade, edge) = (rgba(250, 252, 255, 255), rgba(206, 224, 244, 255), rgba(120, 164, 208, 255));
    ink.ground_shadow(0.0, 30.0 * ease_out_cubic(smoothstep(0.0, 0.35, b)), 3.5);
    for (cy, r, from, to) in SNOW_BALLS {
        let k = ease_out_back(smoothstep(from, to, b)).max(0.0);
        if k <= 0.0 {
            continue;
        }
        let mut ball = ink.with(ink.ts.pre_translate(0.0, cy).pre_scale(k, k));
        ball.fill_outlined(circle(0.0, 0.0, r), white, edge, 1.3);
        ball.fill(ellipse(0.3 * r, 0.35 * r, 0.62 * r, 0.5 * r), fade(shade, 0.8));
        ball.fill(circle(-0.4 * r, -0.4 * r, 0.2 * r), rgba(255, 255, 255, 255));
    }
    let face = smoothstep(0.88, 1.0, b);
    if face <= 0.0 {
        return;
    }
    let (scarf, coal) = (rgba(220, 50, 60, 255), rgba(40, 44, 56, 255));
    for side in [-1.0f32, 1.0] {
        let twig = quad((side * 11.0, -46.0), (side * 22.0, -50.0), (side * 31.0, -58.0));
        ink.stroke(twig, fade(rgba(110, 76, 44, 255), face), 1.8);
    }
    ink.stroke(quad((-9.0, -56.0), (0.0, -52.0), (9.0, -56.0)), fade(scarf, face), 3.2);
    ink.fill(rect(4.0, -56.0, 8.0, -46.0), fade(scarf, face));
    for x in [-3.6, 3.6] {
        ink.fill(circle(x, -66.0, 1.3), fade(coal, face));
    }
    let mut nose = PathBuilder::new();
    nose.move_to(0.0, -63.4);
    nose.line_to(8.5, -62.0);
    nose.line_to(0.0, -60.6);
    nose.close();
    ink.fill(nose.finish(), fade(rgba(255, 140, 40, 255), face));
    for i in 0..4 {
        let a = PI * (0.2 + 0.2 * i as f32);
        ink.fill(circle(-a.cos() * 3.6, -59.0 + a.sin() * 1.8, 0.7), fade(coal, face));
    }
    for y in [-47.0, -40.0] {
        ink.fill(circle(0.0, y, 1.4), fade(coal, face));
    }
}

const TOWEL_EXTENT: RectF = RectF::new(-67.0, -11.0, 67.0, 5.0);
const TOWEL_STRIPES: usize = 8;
/// Far edge and near edge of the towel as (left x, right x, y).
const TOWEL_FAR: (f32, f32, f32) = (-52.0, 52.0, -8.0);
const TOWEL_NEAR: (f32, f32, f32) = (-62.0, 62.0, 2.0);

fn draw_towel(ink: &mut Ink<'_, '_>) {
    let colors = [rgba(240, 100, 100, 255), rgba(255, 250, 245, 255), rgba(100, 180, 235, 255), rgba(255, 250, 245, 255)];
    let (far, near) = (TOWEL_FAR, TOWEL_NEAR);
    for i in 0..TOWEL_STRIPES {
        let (f0, f1) = (i as f32 / TOWEL_STRIPES as f32, (i + 1) as f32 / TOWEL_STRIPES as f32);
        let mut pb = PathBuilder::new();
        pb.move_to(lerp(far.0, far.1, f0), far.2);
        pb.line_to(lerp(far.0, far.1, f1), far.2);
        pb.line_to(lerp(near.0, near.1, f1), near.2);
        pb.line_to(lerp(near.0, near.1, f0), near.2);
        pb.close();
        ink.fill(pb.finish(), colors[i % colors.len()]);
    }
    let mut outline = PathBuilder::new();
    outline.move_to(far.0, far.2);
    outline.line_to(far.1, far.2);
    outline.line_to(near.1, near.2);
    outline.line_to(near.0, near.2);
    outline.close();
    ink.stroke(outline.finish(), rgba(120, 90, 90, 255), 1.1);
    for k in 0..6 {
        let y = -7.0 + 1.6 * k as f32;
        let f = (y - far.2) / (near.2 - far.2);
        let (l, r) = (lerp(far.0, near.0, f), lerp(far.1, near.1, f));
        ink.stroke(segment((l, y), (l - 4.0, y + 0.4)), rgba(255, 244, 236, 255), 0.7);
        ink.stroke(segment((r, y), (r + 4.0, y + 0.4)), rgba(255, 244, 236, 255), 0.7);
    }
}

const LANTERN_SWAY: f32 = 0.12;

fn lantern_extent() -> RectF {
    let base = RectF::new(-36.0, -4.0, 36.0, 76.0);
    rotated_extent(base, (0.0, 0.0), LANTERN_SWAY).union(&rotated_extent(base, (0.0, 0.0), -LANTERN_SWAY))
}

fn draw_lantern(ink: &mut Ink<'_, '_>, t: f32) {
    let sway = LANTERN_SWAY * (TAU * t / 3.0).sin();
    let mut l = ink.with(ink.ts.pre_rotate(sway.to_degrees()));
    let glow = 0.8 + 0.2 * (TAU * t / 1.7).sin();
    for (r, a) in [(34.0, 24.0), (26.0, 34.0)] {
        l.fill(circle(0.0, 32.0, r), rgba(255, 196, 90, (a * glow) as u8));
    }
    let (red, gold, line) = (rgba(224, 54, 54, 255), rgba(255, 206, 64, 255), rgba(120, 24, 24, 255));
    let brass = rgba(150, 100, 20, 255);
    l.stroke(segment((0.0, 0.0), (0.0, 12.0)), rgba(110, 70, 40, 255), 1.1);
    l.fill_outlined(rounded_rect(&RectF::new(-7.0, 11.0, 7.0, 16.0), 1.5), gold, brass, 1.0);
    l.fill_outlined(ellipse(0.0, 31.0, 17.0, 16.0), red, line, 1.3);
    l.fill(ellipse(0.0, 31.0, 10.0, 12.0), rgba(255, 214, 120, (150.0 * glow) as u8));
    for k in [-1.0f32, 1.0] {
        l.stroke(quad((0.0, 15.5), (k * 18.0, 31.0), (0.0, 46.5)), fade(line, 0.7), 0.8);
    }
    l.fill_outlined(rounded_rect(&RectF::new(-9.0, 45.0, 9.0, 51.0), 1.5), gold, brass, 1.0);
    for x in [-4.0f32, 0.0, 4.0] {
        l.stroke(quad((x, 51.0), (x + 1.4, 58.0), (x - 0.6, 66.0)), rgba(255, 196, 70, 255), 1.1);
    }
    l.fill(circle(0.0, 67.0, 1.8), gold);
}

const LIXI_EXTENT: RectF = RectF::new(-62.0, -96.0, 62.0, -14.0);
const LIXI_COUNT: usize = 4;

fn draw_lixi(ink: &mut Ink<'_, '_>, t: f32) {
    let (red, dark, gold) = (rgba(214, 40, 48, 255), rgba(150, 20, 30, 255), rgba(255, 206, 64, 255));
    for i in 0..LIXI_COUNT {
        let a = TAU * (t / 5.0 + i as f32 / LIXI_COUNT as f32);
        let (x, y) = (44.0 * a.cos(), -56.0 + 20.0 * a.sin() + 4.0 * (TAU * t * 0.7 + i as f32).sin());
        let mut e = ink.with(ink.ts.pre_translate(x, y).pre_rotate((0.25 * a.sin()).to_degrees()));
        e.fill_outlined(rounded_rect(&RectF::new(-8.0, -11.0, 8.0, 11.0), 2.0), red, dark, 1.1);
        let mut flap = PathBuilder::new();
        flap.move_to(-8.0, -11.0);
        flap.line_to(0.0, -2.0);
        flap.line_to(8.0, -11.0);
        flap.close();
        e.fill_outlined(flap.finish(), rgba(236, 70, 72, 255), dark, 0.9);
        e.stroke(segment((-5.0, 7.0), (5.0, 7.0)), gold, 1.2);
        e.fill_outlined(circle(0.0, -2.0, 2.8), gold, rgba(190, 130, 20, 255), 0.8);
    }
}

const FIREWORK_R: f32 = 56.0;
const FIREWORK_DROOP: f32 = 24.0;
const FIREWORK_EXTENT: RectF = RectF::new(-64.0, -64.0, 64.0, 84.0);
const FIREWORK_COLORS: [(u8, u8, u8); 5] = [(255, 92, 138), (255, 206, 64), (110, 210, 150), (110, 180, 250), (190, 130, 240)];

fn draw_firework(ink: &mut Ink<'_, '_>, t: f32, seed: u32) {
    let u = t / FIREWORK_DURATION_S;
    if !(0.0..1.0).contains(&u) {
        return;
    }
    let reach = ease_out_cubic(clamp01(u / 0.7));
    let alpha = 1.0 - smoothstep(0.55, 1.0, u);
    let droop = FIREWORK_DROOP * u * u;
    if u < 0.2 {
        ink.fill(circle(0.0, 0.0, 14.0 * (1.0 - u / 0.2) + 3.0), fade(rgba(255, 255, 255, 235), 1.0 - u / 0.2));
    }
    for (ring, (count, scale)) in [(14usize, 1.0f32), (8, 0.58)].into_iter().enumerate() {
        let (r, g, b) = FIREWORK_COLORS[(seed as usize).wrapping_add(ring * 2) % FIREWORK_COLORS.len()];
        let mut trails = PathBuilder::new();
        for i in 0..count {
            let a = TAU * (i as f32 + 0.5 * ring as f32) / count as f32;
            let head = (a.cos() * FIREWORK_R * scale * reach, a.sin() * FIREWORK_R * scale * reach + droop * scale);
            let back = (head.0 - a.cos() * 16.0 * scale * (1.0 - u), head.1 - a.sin() * 16.0 * scale * (1.0 - u));
            trails.move_to(back.0, back.1);
            trails.line_to(head.0, head.1);
            ink.fill(circle(head.0, head.1, 2.4 * scale + 0.6), fade(rgba(255, 252, 235, 255), alpha));
        }
        ink.stroke(trails.finish(), fade(rgba(r, g, b, 255), alpha), 3.0 * scale);
    }
}

const CAKE_EXTENT: RectF = RectF::new(-42.0, -76.0, 42.0, 6.0);

fn draw_cake(ink: &mut Ink<'_, '_>, lit: f32) {
    let (cream, pink, line) = (rgba(255, 244, 214, 255), rgba(255, 170, 196, 255), rgba(150, 80, 90, 255));
    ink.ground_shadow(2.0, 41.0, 4.0);
    ink.fill_outlined(ellipse(0.0, 1.0, 41.0, 4.5), rgba(214, 220, 230, 255), rgba(110, 120, 140, 255), 1.0);
    ink.fill_outlined(rounded_rect(&RectF::new(-34.0, -24.0, 34.0, 0.0), 3.0), rgba(255, 224, 236, 255), line, 1.2);
    ink.fill_outlined(rounded_rect(&RectF::new(-22.0, -42.0, 22.0, -24.0), 3.0), cream, line, 1.2);
    for (left, right, y, n) in [(-34.0f32, 34.0f32, -24.0f32, 6usize), (-22.0, 22.0, -42.0, 4)] {
        let step = (right - left) / n as f32;
        let mut icing = PathBuilder::new();
        icing.move_to(left, y - 1.0);
        icing.line_to(right, y - 1.0);
        for k in 0..n {
            let x1 = right - k as f32 * step;
            icing.quad_to(x1 - step * 0.5, y + 9.0, x1 - step, y - 1.0);
        }
        icing.close();
        ink.fill_outlined(icing.finish(), pink, line, 1.0);
    }
    for x in [-26.0, -13.0, 0.0, 13.0, 26.0] {
        ink.fill_outlined(circle(x, -12.0, 2.6), rgba(255, 90, 110, 255), rgba(150, 30, 50, 255), 0.8);
    }
    let flame = clamp01(lit);
    for (i, x) in [-12.0f32, 0.0, 12.0].into_iter().enumerate() {
        let stripe = if i % 2 == 0 { rgba(120, 190, 240, 255) } else { rgba(255, 150, 190, 255) };
        ink.fill_outlined(rect(x - 1.8, -56.0, x + 1.8, -42.0), stripe, line, 0.8);
        ink.stroke(segment((x, -56.0), (x, -58.0)), rgba(60, 50, 50, 255), 0.8);
        if flame > 0.0 {
            ink.fill(circle(x, -62.0, 7.0 * flame), rgba(255, 200, 80, (70.0 * flame) as u8));
            ink.fill_outlined(teardrop(x, -61.5, 2.6 * flame), rgba(255, 170, 40, 255), rgba(220, 90, 20, 255), 0.7);
            ink.fill(teardrop(x, -61.0, 1.2 * flame), rgba(255, 244, 190, 255));
        }
    }
}

const BEAM_TOP: f32 = -260.0;
const BEAM_EXTENT: RectF = RectF::new(-62.0, BEAM_TOP - 4.0, 62.0, 12.0);

fn beam_cone(half_top: f32, half_bottom: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(-half_top, BEAM_TOP);
    pb.line_to(half_top, BEAM_TOP);
    pb.line_to(half_bottom, 0.0);
    pb.line_to(-half_bottom, 0.0);
    pb.close();
    pb.finish()
}

fn draw_cloud_beam(ink: &mut Ink<'_, '_>, t: f32, grow: f32) {
    let k = clamp01(grow);
    if k <= 0.0 {
        return;
    }
    for (half_top, half_bottom, strength) in [(34.0, 58.0, 0.55), (24.0, 42.0, 0.8)] {
        let stops = vec![
            tiny_skia::GradientStop::new(0.0, rgba(255, 250, 225, 0)),
            tiny_skia::GradientStop::new(0.45, rgba(255, 250, 225, (50.0 * strength * k) as u8)),
            tiny_skia::GradientStop::new(1.0, rgba(255, 248, 215, (150.0 * strength * k) as u8)),
        ];
        let shader = tiny_skia::LinearGradient::new(
            tiny_skia::Point::from_xy(0.0, BEAM_TOP),
            tiny_skia::Point::from_xy(0.0, 0.0),
            stops,
            tiny_skia::SpreadMode::Pad,
            Transform::identity(),
        );
        if let (Some(path), Some(shader)) = (beam_cone(half_top, half_bottom), shader) {
            let paint = tiny_skia::Paint { shader, anti_alias: true, ..tiny_skia::Paint::default() };
            ink.pm.fill_path(&path, &paint, tiny_skia::FillRule::Winding, ink.ts, None);
        }
    }
    ink.fill(ellipse(0.0, 0.0, 58.0, 8.5), fade(rgba(255, 246, 205, 150), k));
    ink.fill(ellipse(0.0, 0.0, 36.0, 5.0), fade(rgba(255, 255, 240, 190), k));
    for i in 0..7 {
        let u = (t / 3.0 + i as f32 * 0.143).rem_euclid(1.0);
        let y = -8.0 + (BEAM_TOP + 30.0) * u;
        let half = lerp(40.0, 26.0, u) * 0.6;
        let x = half * ((i as f32 * 2.3).sin() + 0.2 * (TAU * u * 2.0 + i as f32).sin());
        ink.fill(sparkle(x, y, 2.8), fade(rgba(255, 252, 230, 245), k * (PI * u).sin()));
    }
}

const PUDDLE_EXTENT: RectF = RectF::new(-58.0, -142.0, 58.0, 12.0);
const PUDDLE_COLUMN_H: f32 = 120.0;

fn draw_puddle(ink: &mut Ink<'_, '_>, rise: f32) {
    let k = clamp01(rise);
    ink.fill_outlined(ellipse(0.0, 0.0, 50.0, 9.0), rgba(120, 190, 245, 205), water_line(), 1.3);
    ink.stroke(ellipse(0.0, 0.0, 30.0, 5.0), rgba(255, 255, 255, 150), 0.9);
    ink.fill(ellipse(-20.0, -2.0, 8.0, 1.8), rgba(255, 255, 255, 200));
    if k <= 0.0 {
        return;
    }
    let h = PUDDLE_COLUMN_H * ease_out_cubic(k);
    let w = 13.0 + 3.0 * (PI * k).sin();
    ink.fill_outlined(rounded_rect(&RectF::new(-w, -h, w, 2.0), w.min(h * 0.5)), rgba(130, 200, 250, 235), water_line(), 1.6);
    ink.stroke(segment((-0.45 * w, -h + 8.0), (-0.45 * w, -6.0)), rgba(255, 255, 255, 215), 1.8);
    for (i, dx) in [-0.9f32, -0.3, 0.4, 1.0].into_iter().enumerate() {
        let lift = 6.0 + 5.0 * (i % 2) as f32;
        upright_drop(ink, dx * (w + 8.0), -h - lift - 2.0 * (1.0 - k), 3.0, k);
    }
}

fn draw_vine(ink: &mut Ink<'_, '_>, top: (f32, f32)) {
    let (dark, body, leaf) = (rgba(48, 98, 44, 255), rgba(88, 158, 70, 255), rgba(120, 200, 90, 255));
    let len = (top.0 * top.0 + top.1 * top.1).sqrt();
    let (ux, uy) = if len > 0.5 { (top.0 / len, top.1 / len) } else { (0.0, -1.0) };
    let (nx, ny) = (-uy, ux);
    if len > 0.5 {
        ink.stroke(segment((0.0, 0.0), top), dark, 4.6);
        ink.stroke(segment((0.0, 0.0), top), body, 3.0);
        let leaves = ((len / 14.0) as usize).min(ROPE_MAX_TWISTS);
        for i in 1..leaves {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let d = i as f32 * 14.0;
            let (bx, by) = (ux * d, uy * d);
            let tip = (bx + side * nx * 9.0 + ux * 3.0, by + side * ny * 9.0 + uy * 3.0);
            let mid = (bx + side * nx * 5.0 + ux * 6.0, by + side * ny * 5.0 + uy * 6.0);
            let mut pb = PathBuilder::new();
            pb.move_to(bx, by);
            pb.quad_to(mid.0 + nx * side * 2.5, mid.1 + ny * side * 2.5, tip.0, tip.1);
            pb.quad_to(mid.0 - nx * side * 2.5, mid.1 - ny * side * 2.5, bx, by);
            pb.close();
            ink.fill_outlined(pb.finish(), leaf, dark, 0.9);
        }
    }
    for k in 0..3 {
        let a = (k as f32 - 1.0) * 52.0;
        let mut tuft = ink.with(ink.ts.pre_translate(top.0, top.1).pre_rotate(a));
        let mut pb = PathBuilder::new();
        pb.move_to(0.0, 0.0);
        pb.quad_to(6.0, -7.0, 0.0, -13.0);
        pb.quad_to(-6.0, -7.0, 0.0, 0.0);
        pb.close();
        tuft.fill_outlined(pb.finish(), leaf, dark, 0.9);
    }
    ink.fill_outlined(circle(0.0, 0.0, 4.0), body, dark, 1.3);
}

const FLASH_EXTENT: RectF = RectF::new(-64.0, -64.0, 64.0, 64.0);

fn draw_flash(ink: &mut Ink<'_, '_>, t: f32) {
    let u = t / FLASH_DURATION_S;
    if !(0.0..1.0).contains(&u) {
        return;
    }
    let k = 1.0 - u;
    let r = 14.0 + 40.0 * ease_out_cubic(u);
    ink.fill(circle(0.0, 0.0, r), fade(rgba(255, 255, 255, 235), k * k));
    ink.fill(sparkle(0.0, 0.0, r * 1.15), fade(rgba(255, 252, 220, 255), k));
    let mut rays = PathBuilder::new();
    for i in 0..8 {
        let a = TAU * (i as f32 + 0.5) / 8.0;
        rays.move_to(a.cos() * r * 0.7, a.sin() * r * 0.7);
        rays.line_to(a.cos() * r * 1.1, a.sin() * r * 1.1);
    }
    ink.stroke(rays.finish(), fade(rgba(255, 255, 255, 255), k), 2.4);
}

const SNOWFALL_EXTENT: RectF = RectF::new(-116.0, -176.0, 116.0, 6.0);
const SNOWFALL_FLAKES: usize = 16;

fn draw_snowfall(ink: &mut Ink<'_, '_>, t: f32) {
    for i in 0..SNOWFALL_FLAKES {
        let f = i as f32;
        let period = 5.0 + (i % 3) as f32;
        let u = (t / period + f * 0.37).rem_euclid(1.0);
        let a = smoothstep(0.0, 0.1, u) * (1.0 - smoothstep(0.92, 1.0, u));
        let x = -100.0 + 200.0 * (f * 0.618).fract() + 8.0 * (TAU * u * 2.0 + f).sin();
        let y = -170.0 + 170.0 * u;
        let r = 1.8 + 1.6 * (f * 0.41).fract();
        ink.fill_outlined(circle(x, y, r), fade(rgba(255, 255, 255, 255), a), fade(rgba(150, 190, 232, 255), a), 0.8);
        if i % 3 == 0 {
            ink.stroke(segment((x - r - 1.5, y), (x + r + 1.5, y)), fade(rgba(170, 205, 238, 255), a), 0.7);
        }
    }
}

const SUN_EXTENT: RectF = RectF::new(-42.0, -90.0, 42.0, -6.0);
const SUN_CENTER_Y: f32 = -48.0;
const SUN_RAYS: usize = 12;

fn draw_sun(ink: &mut Ink<'_, '_>, t: f32) {
    let mut s = ink.with(ink.ts.pre_translate(0.0, SUN_CENTER_Y));
    s.fill(circle(0.0, 0.0, 40.0), rgba(255, 226, 120, 46));
    s.fill(circle(0.0, 0.0, 30.0), rgba(255, 226, 120, 50));
    let spin = TAU * t / 12.0;
    let mut rays = PathBuilder::new();
    for i in 0..SUN_RAYS {
        let a = spin + TAU * i as f32 / SUN_RAYS as f32;
        let pulse = 1.0 + 0.1 * (TAU * t * 0.8 + i as f32).sin();
        rays.move_to(a.cos() * 25.0, a.sin() * 25.0);
        rays.line_to(a.cos() * 33.0 * pulse, a.sin() * 33.0 * pulse);
    }
    let rays = rays.finish();
    s.stroke(rays.clone(), rgba(240, 150, 20, 255), 5.0);
    s.stroke(rays, rgba(255, 214, 64, 255), 3.0);
    s.fill_outlined(circle(0.0, 0.0, 20.0), rgba(255, 214, 64, 255), rgba(240, 150, 20, 255), 1.6);
    s.fill(circle(-6.5, -2.0, 1.7), rgba(120, 70, 20, 255));
    s.fill(circle(6.5, -2.0, 1.7), rgba(120, 70, 20, 255));
    s.fill(ellipse(-11.0, 4.5, 3.4, 2.0), rgba(255, 150, 110, 170));
    s.fill(ellipse(11.0, 4.5, 3.4, 2.0), rgba(255, 150, 110, 170));
    s.stroke(quad((-5.0, 5.0), (0.0, 10.0), (5.0, 5.0)), rgba(120, 70, 20, 255), 1.3);
    s.stroke(quad((-12.0, -10.0), (-8.0, -15.0), (-2.0, -16.0)), rgba(255, 255, 255, 190), 1.6);
}

const BOAT_EXTENT: RectF = RectF::new(-64.0, -46.0, 64.0, 12.0);

fn polygon(points: &[(f32, f32)]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 {
            pb.move_to(*x, *y);
        } else {
            pb.line_to(*x, *y);
        }
    }
    pb.close();
    pb.finish()
}

fn draw_paper_boat(ink: &mut Ink<'_, '_>, t: f32) {
    let (paper, shade, edge) = (rgba(252, 252, 255, 255), rgba(214, 224, 242, 255), rgba(96, 118, 150, 255));
    let rock = 0.05 * (TAU * 0.8 * t).sin();
    let mut b = ink.with(ink.ts.pre_translate(0.0, 2.0 * (TAU * 0.8 * t + 1.0).sin()).pre_rotate(rock.to_degrees()));
    b.fill_outlined(polygon(&[(-34.0, -4.0), (34.0, -4.0), (46.0, -18.0), (-46.0, -18.0)]), shade, edge, 1.2);
    b.fill_outlined(polygon(&[(-46.0, -18.0), (-12.0, -18.0), (0.0, -42.0), (12.0, -18.0), (46.0, -18.0), (34.0, 0.0), (-34.0, 0.0)]), paper, edge, 1.2);
    b.stroke(segment((0.0, -42.0), (0.0, -18.0)), edge, 0.9);
    b.stroke(segment((-12.0, -18.0), (-20.0, -4.0)), edge, 0.7);
    b.stroke(segment((12.0, -18.0), (20.0, -4.0)), edge, 0.7);
    for (i, x) in [-30.0f32, 0.0, 30.0].into_iter().enumerate() {
        let u = (0.5 * t + i as f32 * 0.33).rem_euclid(1.0);
        let a = smoothstep(0.0, 0.2, u) * (1.0 - smoothstep(0.7, 1.0, u));
        ink.stroke(quad((x - 16.0 - 6.0 * u, 5.0), (x, 9.0), (x + 16.0 + 6.0 * u, 5.0)), fade(rgba(110, 180, 240, 255), 0.9 * a), 1.4);
    }
}

const SNAIL_EXTENT: RectF = RectF::new(-74.0, -76.0, 74.0, 6.0);

fn draw_snail(ink: &mut Ink<'_, '_>, t: f32, dir: f32) {
    let mut s = ink.with(ink.ts.pre_scale(if dir < 0.0 { -1.0 } else { 1.0 }, 1.0));
    s.ground_shadow(2.0, 52.0, 4.0);
    let (skin, skin_edge) = (rgba(240, 214, 160, 255), rgba(150, 110, 60, 255));
    let crawl = 0.6 * (TAU * 1.1 * t).sin();
    let mut body = PathBuilder::new();
    body.move_to(-46.0, 4.0);
    body.quad_to(-50.0, -8.0, -34.0, -9.0);
    body.line_to(26.0, -11.0);
    body.quad_to(48.0, -12.0 + crawl, 54.0, -26.0);
    body.quad_to(58.0, -32.0, 52.0, 0.0);
    body.quad_to(50.0, 5.0, 40.0, 4.0);
    body.close();
    s.fill_outlined(body.finish(), skin, skin_edge, 1.4);
    for (i, x) in [48.0f32, 56.0].into_iter().enumerate() {
        let sway = 3.0 * (TAU * 0.9 * t + i as f32 * 1.4).sin();
        s.stroke(quad((x, -26.0), (x + 2.0 + sway * 0.4, -38.0), (x + 3.0 + sway, -46.0)), skin_edge, 2.4);
        s.fill_outlined(circle(x + 3.0 + sway, -47.0, 3.2), rgba(255, 255, 255, 255), skin_edge, 1.0);
        s.fill(circle(x + 4.0 + sway, -47.0, 1.3), rgba(30, 40, 70, 255));
    }
    s.stroke(quad((50.0, -14.0), (53.0, -11.0), (56.0, -14.0)), skin_edge, 1.0);
    s.fill_outlined(circle(-6.0, -34.0, 28.0), rgba(210, 130, 70, 255), rgba(120, 66, 34, 255), 1.6);
    let mut spiral = PathBuilder::new();
    for k in 0..=36 {
        let u = k as f32 / 36.0;
        let (r, a) = (3.0 + 21.0 * u, 3.2 * PI * u);
        let (x, y) = (-6.0 + r * a.cos(), -34.0 + r * a.sin());
        if k == 0 {
            spiral.move_to(x, y);
        } else {
            spiral.line_to(x, y);
        }
    }
    s.stroke(spiral.finish(), rgba(120, 66, 34, 255), 1.8);
    let glint = smoothstep(0.0, 1.0, (0.4 * t).rem_euclid(1.0));
    s.stroke(quad((-22.0, -42.0), (-20.0, -52.0), (-10.0, -56.0)), fade(rgba(255, 255, 255, 255), 0.8 - 0.4 * glint), 2.4);
}

const CANNON_EXTENT: RectF = RectF::new(-96.0, -100.0, 96.0, 6.0);
const CANNON_ANGLE: f32 = 0.9;
const SMOKE_S: f32 = 0.9;

fn draw_cannon(ink: &mut Ink<'_, '_>, dir: f32, fired: f32) {
    let sign = if dir < 0.0 { -1.0 } else { 1.0 };
    let mut c = ink.with(ink.ts.pre_scale(sign, 1.0));
    c.ground_shadow(1.0, 56.0, 5.0);
    let (iron, iron_edge, wood) = (rgba(74, 82, 104, 255), rgba(30, 34, 52, 255), rgba(186, 122, 66, 255));
    let kick = if (0.0..0.25).contains(&fired) { 7.0 * (1.0 - fired / 0.25) } else { 0.0 };
    let mut barrel = c.with(c.ts.pre_translate(-kick * CANNON_ANGLE.cos(), -26.0 + kick * CANNON_ANGLE.sin()).pre_rotate(-CANNON_ANGLE.to_degrees()));
    barrel.fill_outlined(polygon(&[(-26.0, -13.0), (30.0, -17.0), (30.0, 17.0), (-26.0, 13.0)]), iron, iron_edge, 1.6);
    barrel.fill_outlined(rounded_rect(&RectF::new(26.0, -20.0, 38.0, 20.0), 3.0), rgba(96, 106, 130, 255), iron_edge, 1.4);
    barrel.fill(rounded_rect(&RectF::new(-18.0, -9.0, 22.0, -5.0), 2.0), rgba(255, 255, 255, 60));
    c.fill_outlined(circle(-4.0, -26.0, 11.0), iron, iron_edge, 1.4);
    c.fill_outlined(circle(0.0, -12.0, 13.0), wood, rgba(110, 66, 30, 255), 1.6);
    c.fill(circle(0.0, -12.0, 3.0), rgba(110, 66, 30, 255));
    for i in 0..6 {
        let a = TAU * i as f32 / 6.0;
        c.stroke(segment((0.0, -12.0), (11.0 * a.cos(), -12.0 + 11.0 * a.sin())), rgba(110, 66, 30, 255), 1.4);
    }
    if (0.0..SMOKE_S).contains(&fired) {
        let u = fired / SMOKE_S;
        let mouth = (30.0 * CANNON_ANGLE.cos() + 14.0, -26.0 - 30.0 * CANNON_ANGLE.sin() - 4.0);
        for k in 0..4 {
            let spread = k as f32 - 1.5;
            let r = (5.0 + 12.0 * ease_out_cubic(u)) * (0.8 + 0.1 * k as f32);
            let (x, y) = (mouth.0 + 10.0 * spread * u + 12.0 * u, mouth.1 - 14.0 * u - 5.0 * (k % 2) as f32);
            c.fill(circle(x, y, r), fade(rgba(236, 236, 242, 255), 0.85 * (1.0 - u)));
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// 0.4.1 staged actions (`show::fx`): what a coworker throws, the dressing cloud and the stickers out of a pack.

const PILLOW_BOX: RectF = RectF::new(-24.0, -18.0, 24.0, 18.0);

/// Puffy pillow: pinched corners with tassels, edges bulging out, a seam and a soft fold.
fn draw_pillow(ink: &mut Ink<'_, '_>, angle: f32, fade_k: f32) {
    if fade_k <= 0.0 {
        return;
    }
    let mut p = ink.with(ink.ts.pre_rotate(angle.to_degrees()));
    let (w, h, bulge) = (19.0, 12.5, 5.5);
    let body = |k: f32| {
        let (w, h, b) = (w * k, h * k, bulge * k);
        let mut pb = PathBuilder::new();
        pb.move_to(-w, -h);
        pb.quad_to(0.0, -h - b, w, -h);
        pb.quad_to(w + b, 0.0, w, h);
        pb.quad_to(0.0, h + b, -w, h);
        pb.quad_to(-w - b, 0.0, -w, -h);
        pb.close();
        pb.finish()
    };
    let (cloth, ink_c) = (rgba(255, 228, 238, 255), rgba(196, 116, 150, 255));
    p.fill_outlined(body(1.0), fade(cloth, fade_k), fade(ink_c, fade_k), 1.4);
    p.fill(ellipse(4.0, 5.0, 14.0, 6.0), fade(rgba(236, 170, 198, 150), fade_k));
    p.fill(ellipse(-7.0, -5.0, 8.0, 3.6), fade(rgba(255, 255, 255, 200), fade_k));
    p.stroke(body(0.74), fade(rgba(214, 140, 172, 170), fade_k), 0.9);
    for (x, y) in [(-w, -h), (w, -h), (w, h), (-w, h)] {
        p.fill_outlined(circle(x * 1.08, y * 1.12, 2.4), fade(rgba(255, 196, 120, 255), fade_k), fade(rgba(190, 120, 60, 255), fade_k), 0.8);
    }
}

const BALLOON_W_EXTENT: RectF = RectF::new(-18.0, -18.0, 18.0, 28.0);

/// Round blue water balloon with a knot and a curl of string; the water inside shows as a darker belly.
fn draw_water_balloon(ink: &mut Ink<'_, '_>, squish: f32, fade_k: f32) {
    if fade_k <= 0.0 {
        return;
    }
    let q = squish.clamp(-0.25, 0.25);
    let (rx, ry) = (11.5 * (1.0 + q), 12.5 * (1.0 - q));
    let line = fade(rgba(40, 112, 196, 255), fade_k);
    ink.fill_outlined(poly3((-2.6, ry + 3.6), (2.6, ry + 3.6), (0.0, ry - 0.6)), fade(rgba(80, 160, 236, 255), fade_k), line, 0.9);
    ink.stroke(quad((0.0, ry + 3.6), (4.0, ry + 7.0), (-1.0, ry + 9.5)), fade(rgba(120, 140, 170, 255), fade_k), 0.9);
    ink.fill_outlined(ellipse(0.0, 0.0, rx, ry), fade(rgba(122, 196, 255, 235), fade_k), line, 1.3);
    ink.fill(ellipse(1.5, 0.35 * ry, 0.75 * rx, 0.5 * ry), fade(rgba(70, 150, 230, 120), fade_k));
    ink.fill(ellipse(-0.38 * rx, -0.42 * ry, 0.26 * rx, 0.2 * ry), fade(rgba(255, 255, 255, 230), fade_k));
    ink.fill(circle(0.3 * rx, -0.55 * ry, 1.2), fade(rgba(255, 255, 255, 200), fade_k));
}

fn poly3(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.line_to(b.0, b.1);
    pb.line_to(c.0, c.1);
    pb.close();
    pb.finish()
}

const FEATHER_SIZE: f32 = 1.4;
const FEATHER_BOX: RectF = RectF::new(-20.0 * FEATHER_SIZE, -8.0 * FEATHER_SIZE, 20.0 * FEATHER_SIZE, 8.0 * FEATHER_SIZE);

/// Soft white feather with a blue tip: the vane curves around a quill running from -x (quill) to +x (tip).
fn draw_feather(ink: &mut Ink<'_, '_>, angle: f32, fade_k: f32) {
    if fade_k <= 0.0 {
        return;
    }
    let mut p = ink.with(ink.ts.pre_rotate(angle.to_degrees()).pre_scale(FEATHER_SIZE, FEATHER_SIZE));
    let mut vane = PathBuilder::new();
    vane.move_to(-12.0, 0.0);
    vane.cubic_to(-8.0, -7.5, 8.0, -7.0, 18.0, -0.5);
    vane.cubic_to(9.0, 6.5, -6.0, 6.5, -12.0, 0.0);
    vane.close();
    p.fill_outlined(vane.finish(), fade(rgba(250, 252, 255, 250), fade_k), fade(rgba(150, 170, 205, 255), fade_k), 1.0);
    let mut tip = PathBuilder::new();
    tip.move_to(8.0, -4.6);
    tip.cubic_to(12.0, -4.0, 16.0, -2.2, 18.0, -0.5);
    tip.cubic_to(15.0, 2.0, 11.0, 3.6, 8.0, 4.0);
    tip.quad_to(10.0, 0.0, 8.0, -4.6);
    tip.close();
    p.fill(tip.finish(), fade(rgba(150, 200, 255, 230), fade_k));
    for x in [-6.0f32, -1.0, 4.0] {
        p.stroke(segment((x, 0.0), (x + 3.5, -4.8)), fade(rgba(190, 205, 230, 220), fade_k), 0.7);
        p.stroke(segment((x, 0.0), (x + 3.5, 4.6)), fade(rgba(190, 205, 230, 220), fade_k), 0.7);
    }
    p.stroke(quad((-19.0, 0.6), (0.0, -0.8), (17.0, -0.4)), fade(rgba(140, 150, 175, 255), fade_k), 1.1);
}

/// When the dressing cloud bursts open (seconds after it starts) and how long the burst takes to clear.
pub const DRESS_CLOUD_BURST_S: f32 = 1.15;
pub const DRESS_CLOUD_FADE_S: f32 = 0.45;
const DRESS_CLOUD_C: (f32, f32) = (0.0, -68.0);
/// Puffs around the cloud's middle: (angle, distance, radius).
const DRESS_PUFFS: [(f32, f32, f32); 9] = [
    (0.0, 50.0, 28.0),
    (0.7, 52.0, 26.0),
    (1.4, 56.0, 30.0),
    (2.1, 52.0, 27.0),
    (2.8, 50.0, 28.0),
    (3.5, 54.0, 26.0),
    (4.2, 56.0, 31.0),
    (4.9, 50.0, 29.0),
    (5.6, 52.0, 27.0),
];
const DRESS_CLOUD_EXTENT: RectF = RectF::new(-122.0, -194.0, 122.0, 58.0);

/// Pastel cloud with twinkles that hides whoever stands inside; it churns, then bursts outward and fades.
fn draw_dress_cloud(ink: &mut Ink<'_, '_>, t: f32) {
    let grow = ease_out_back(clamp01(t / 0.3));
    let burst = clamp01((t - DRESS_CLOUD_BURST_S) / DRESS_CLOUD_FADE_S);
    if grow <= 0.0 || burst >= 1.0 {
        return;
    }
    let alpha = 1.0 - burst * burst;
    let spread = 1.0 + 0.35 * ease_out_cubic(burst);
    let (cx, cy) = DRESS_CLOUD_C;
    let core_r = 46.0 * grow * spread;
    ink.fill(ellipse(cx, cy, core_r, core_r * 1.12), fade(rgba(246, 240, 255, 250), alpha));
    for (i, (a, dist, r)) in DRESS_PUFFS.into_iter().enumerate() {
        let wob = 3.0 * (t * 7.0 + i as f32 * 1.3).sin();
        let ang = a + 0.35 * t;
        let (x, y) = (cx + (dist + wob) * spread * grow * ang.cos(), cy + (dist * 1.15 + wob) * spread * grow * ang.sin());
        let rr = (r + 1.5 * (t * 5.0 + i as f32).cos()) * grow;
        ink.fill(circle(x + 2.0, y + 3.0, rr), fade(rgba(205, 190, 236, 200), alpha));
        ink.fill_outlined(circle(x, y, rr), fade(rgba(252, 248, 255, 255), alpha), fade(rgba(196, 176, 232, 200), alpha), 1.2);
        ink.fill(circle(x - 0.35 * rr, y - 0.35 * rr, 0.3 * rr), fade(rgba(255, 255, 255, 220), alpha));
    }
    ink.fill(ellipse(cx, cy, core_r * 0.9, core_r), fade(rgba(252, 248, 255, 255), alpha));
    let twinkles = [(-30.0f32, -40.0f32, 0.0f32), (26.0, -30.0, 0.4), (-8.0, 22.0, 0.8), (34.0, 18.0, 1.2), (-38.0, 6.0, 1.6)];
    for (x, y, ph) in twinkles {
        let k = (PI * ((t * 1.6 + ph) % 1.0)).sin();
        let size = (4.0 + 4.0 * k) * grow;
        ink.fill(sparkle(cx + x * spread, cy + y * spread, size), fade(rgba(255, 214, 92, 255), alpha * (0.4 + 0.6 * k)));
    }
    // Two hearts and a bow twirl out of the top while it churns.
    for (i, hue) in [rgba(255, 120, 160, 255), rgba(140, 170, 255, 255)].into_iter().enumerate() {
        let u = ((t * 0.9 + i as f32 * 0.5) % 1.0) * (1.0 - burst);
        let (x, y) = (cx + (if i == 0 { -1.0 } else { 1.0 }) * (20.0 + 26.0 * u), cy - 60.0 * grow - 40.0 * u);
        let mut pb = PathBuilder::new();
        let r = 4.0 * grow;
        pb.move_to(x, y + r * 1.2);
        pb.cubic_to(x - r * 2.0, y - r * 0.2, x - r * 0.8, y - r * 1.6, x, y - r * 0.5);
        pb.cubic_to(x + r * 0.8, y - r * 1.6, x + r * 2.0, y - r * 0.2, x, y + r * 1.2);
        pb.close();
        ink.fill(pb.finish(), fade(hue, alpha * (1.0 - u)));
    }
}

/// Stickers out of a pack: (launch velocity x, y) logical px/s, spin rad/s, art kind.
const STICKERS: [(f32, f32, f32, u8); 3] = [(-62.0, -230.0, -2.6, 0), (4.0, -275.0, 1.4, 1), (66.0, -225.0, 2.9, 2)];
const STICKER_GRAVITY: f32 = 210.0;
const STICKER_LIFE_S: f32 = 1.5;
const STICKER_FLY_EXTENT: RectF = RectF::new(-118.0, -196.0, 118.0, 18.0);

/// Three die-cut stickers (a star, a heart, a drop) shoot up, turn and fade.
fn draw_sticker_fly(ink: &mut Ink<'_, '_>, t: f32) {
    if !(0.0..STICKER_LIFE_S).contains(&t) {
        return;
    }
    let pop = 0.3 + 0.7 * ease_out_back(clamp01(t / 0.25));
    let alpha = 1.0 - smoothstep(STICKER_LIFE_S - 0.45, STICKER_LIFE_S, t);
    for (vx, vy, spin, kind) in STICKERS {
        let (x, y) = (vx * t, vy * t + 0.5 * STICKER_GRAVITY * t * t);
        let mut p = ink.with(ink.ts.pre_translate(x, y).pre_rotate((spin * t).to_degrees()).pre_scale(pop, pop));
        let card = RectF::new(-10.0, -10.0, 10.0, 10.0);
        p.fill(rounded_rect(&card.translate(1.2, 1.6), 4.0), fade(rgba(60, 50, 90, 60), alpha));
        p.fill_outlined(rounded_rect(&card, 4.0), fade(rgba(255, 255, 255, 255), alpha), fade(rgba(190, 196, 214, 255), alpha), 1.0);
        match kind {
            0 => p.fill_outlined(sparkle(0.0, 0.0, 7.0), fade(rgba(255, 206, 60, 255), alpha), fade(rgba(204, 140, 20, 255), alpha), 0.8),
            1 => {
                let mut pb = PathBuilder::new();
                pb.move_to(0.0, 6.0);
                pb.cubic_to(-9.0, -1.0, -4.0, -8.0, 0.0, -3.0);
                pb.cubic_to(4.0, -8.0, 9.0, -1.0, 0.0, 6.0);
                pb.close();
                p.fill_outlined(pb.finish(), fade(rgba(255, 110, 150, 255), alpha), fade(rgba(190, 50, 90, 255), alpha), 0.8);
            }
            _ => p.fill_outlined(teardrop(0.0, 2.0, 4.6), fade(rgba(110, 190, 255, 255), alpha), fade(rgba(40, 120, 200, 255), alpha), 0.8),
        }
        p.fill(circle(-5.0, -5.5, 1.4), fade(rgba(255, 255, 255, 230), alpha));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::GIOT_LOGICAL_HEIGHT;
    use tiny_skia::Pixmap;

    const AT: PointF = PointF::new(300.3, 420.7);

    fn every_prop() -> Vec<Prop> {
        let mut v = vec![
            Prop::Rope { top: PointF::new(AT.x, AT.y - 380.0) },
            Prop::Rope { top: PointF::new(AT.x - 210.0, AT.y - 300.0) },
            Prop::Rope { top: PointF::new(AT.x + 260.0, AT.y - 120.5) },
            Prop::Rope { top: AT },
        ];
        for i in 0..=4 {
            let f = i as f32 / 4.0;
            v.push(Prop::Parachute { open: f });
            v.push(Prop::TrashBin { lid: f });
            v.push(Prop::BigBottle { tilt: lerp(-1.4, 1.4, f) });
        }
        for i in 0..24 {
            let t = i as f32 * 0.137;
            v.extend([Prop::Zzz { t }, Prop::Rain { t }, Prop::Vapor { t }]);
            v.push(Prop::Pop { t: i as f32 / 24.0 * POP_DURATION_S });
            v.push(Prop::Splash { t: i as f32 / 24.0 * SPLASH_DURATION_S });
        }
        v.extend(new_props());
        v
    }

    /// The 0.2.0 props over a sweep of their time, size and angle parameters.
    fn new_props() -> Vec<Prop> {
        let mut v = vec![Prop::Towel];
        for i in 0..24 {
            let f = i as f32 / 23.0;
            let t = i as f32 * 0.137;
            let spread = lerp(-1.0, 1.0, f);
            v.extend([
                Prop::Butterfly { flap: f },
                Prop::SoapBubble { t, radius: 4.0 + 40.0 * f },
                Prop::PaperPlane { angle: lerp(-PI, PI, f) },
                Prop::JuggleDrops { t },
                Prop::RainCloud { t, fade: lerp(0.25, 1.0, f) },
                Prop::Skateboard { roll: f },
                Prop::Bobber { dip: f, from: PointF::new(AT.x + 90.0 * spread, AT.y - 120.0) },
                Prop::Wire { to: PointF::new(AT.x + 260.0 * spread, AT.y - 40.0 * spread), wobble: 0.5 * spread },
                Prop::Balloon { t, hue: (i % 7) as u8 },
                Prop::Bird { flap: f, perched: i % 2 == 0 },
                Prop::ShootingStar { t: f * 1.6, angle: lerp(0.2, 2.9, f) },
                Prop::Kite { t },
                Prop::FallingLeaves { t },
                Prop::Snowman { build: lerp(0.1, 1.0, f) },
                Prop::Lantern { t },
                Prop::LiXi { t },
                Prop::Firework { t: f * 0.8 * FIREWORK_DURATION_S, seed: i },
                Prop::Cake { lit: f },
                Prop::CloudBeam { t, fade: lerp(0.25, 1.0, f) },
                Prop::Puddle { rise: f },
                Prop::Vine { top: PointF::new(AT.x + 140.0 * spread, AT.y - 300.0) },
                Prop::Flash { t: f * 0.99 * FLASH_DURATION_S },
                Prop::Snowfall { t },
                Prop::Sun { t },
                Prop::PaperBoat { t },
                Prop::Snail { t, dir: if i % 2 == 0 { 1.0 } else { -1.0 } },
                Prop::Cannon { dir: if i % 2 == 0 { 1.0 } else { -1.0 }, fired: if i < 6 { -1.0 } else { f * SMOKE_S * 1.2 } },
                Prop::Pillow { angle: lerp(-PI, PI, f), fade: lerp(0.3, 1.0, f) },
                Prop::WaterBalloon { squish: lerp(-0.25, 0.25, f), fade: lerp(0.3, 1.0, f) },
                Prop::Feather { angle: lerp(-PI, PI, f), fade: lerp(0.3, 1.0, f) },
                Prop::DressCloud { t: 0.04 + f * (DRESS_CLOUD_BURST_S + DRESS_CLOUD_FADE_S) * 0.95 },
                Prop::StickerFly { t: f * STICKER_LIFE_S * 0.98 },
            ]);
        }
        v
    }

    /// Draws `spec` into a layer with a wide margin around its bounds; returns the layer origin and pixmap.
    fn render(spec: &PropSpec, scale: f32) -> (PointF, Pixmap) {
        let b = bounds(spec, scale);
        let origin = PointF::new((b.left - 40.0).floor(), (b.top - 40.0).floor());
        let mut pm = Pixmap::new((b.width() + 80.0).ceil() as u32, (b.height() + 80.0).ceil() as u32).unwrap();
        draw(&mut pm.as_mut(), spec, origin, scale);
        (origin, pm)
    }

    /// Screen-space centers of every pixel with any coverage.
    fn drawn(origin: PointF, pm: &Pixmap) -> Vec<PointF> {
        let w = pm.width() as usize;
        pm.data()
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, px)| px[3] > 0)
            .map(|(i, _)| PointF::new(origin.x + (i % w) as f32 + 0.5, origin.y + (i / w) as f32 + 0.5))
            .collect()
    }

    #[test]
    fn bounds_contain_every_drawn_pixel() {
        for scale in [1.0, 1.75, 2.5] {
            for prop in every_prop() {
                let spec = PropSpec { prop, at: AT };
                let b = bounds(&spec, scale);
                let (origin, pm) = render(&spec, scale);
                for p in drawn(origin, &pm) {
                    assert!(b.contains(p), "{prop:?} at scale {scale}: pixel {p:?} outside {b:?}");
                }
            }
        }
    }

    #[test]
    fn visible_props_draw_something() {
        for prop in every_prop() {
            let visible = !matches!(prop, Prop::Vapor { .. } | Prop::Zzz { .. } | Prop::Rain { .. });
            if visible {
                let (origin, pm) = render(&PropSpec { prop, at: AT }, 1.0);
                assert!(!drawn(origin, &pm).is_empty(), "{prop:?} drew nothing");
            }
        }
        for prop in [Prop::Vapor { t: 0.5 }, Prop::Zzz { t: 0.5 }, Prop::Rain { t: 0.5 }] {
            let (origin, pm) = render(&PropSpec { prop, at: AT }, 1.0);
            assert!(drawn(origin, &pm).len() > 50, "{prop:?} drew too little");
        }
    }

    #[test]
    fn drawing_is_relative_to_the_layer_origin() {
        for prop in every_prop().into_iter().step_by(3) {
            let spec = PropSpec { prop, at: AT };
            let shift = |p: PointF| p.offset(13.0, -9.0);
            let moved = PropSpec { prop: shift_prop(prop, PointF::new(13.0, -9.0)), at: shift(AT) };
            let (origin, a) = render(&spec, 1.5);
            let mut b = Pixmap::new(a.width(), a.height()).unwrap();
            draw(&mut b.as_mut(), &moved, shift(origin), 1.5);
            assert_eq!(a.data(), b.data(), "{prop:?}");
        }
    }

    #[test]
    fn one_shot_props_vanish_after_their_lifetime() {
        for prop in [Prop::Pop { t: 0.0 }, Prop::Splash { t: 0.0 }, Prop::Firework { t: 0.0, seed: 3 }, Prop::Flash { t: 0.0 }] {
            let life = lifetime(&prop).unwrap();
            let at = |t: f32| match prop {
                Prop::Pop { .. } => Prop::Pop { t },
                Prop::Splash { .. } => Prop::Splash { t },
                Prop::Firework { seed, .. } => Prop::Firework { t, seed },
                _ => Prop::Flash { t },
            };
            let (o, pm) = render(&PropSpec { prop: at(life * 0.9), at: AT }, 1.0);
            assert!(!drawn(o, &pm).is_empty());
            for t in [life, life + 0.5, -0.1] {
                let (o, pm) = render(&PropSpec { prop: at(t), at: AT }, 1.0);
                assert!(drawn(o, &pm).is_empty(), "{prop:?} still visible at {t}");
            }
        }
        assert_eq!(lifetime(&Prop::Rain { t: 9.0 }), None);
    }

    fn top_of_drawing(prop: Prop, scale: f32) -> f32 {
        let (o, pm) = render(&PropSpec { prop, at: AT }, scale);
        drawn(o, &pm).iter().map(|p| p.y).fold(f32::MAX, f32::min)
    }

    #[test]
    fn trash_bin_lid_swings_up_when_opening() {
        let closed = top_of_drawing(Prop::TrashBin { lid: 0.0 }, 1.0);
        let half = top_of_drawing(Prop::TrashBin { lid: 0.5 }, 1.0);
        let open = top_of_drawing(Prop::TrashBin { lid: 1.0 }, 1.0);
        assert!(half < closed - 20.0, "half-open lid should rise: {half} vs {closed}");
        assert!(open < closed - 50.0, "open lid should stand up: {open} vs {closed}");
    }

    #[test]
    fn trash_bin_gapes_with_a_dark_mouth_above_the_rim() {
        let dark_above_rim = |lid: f32| {
            let (o, pm) = render(&PropSpec { prop: Prop::TrashBin { lid }, at: AT }, 1.0);
            let w = pm.width() as usize;
            pm.data()
                .chunks_exact(4)
                .enumerate()
                .filter(|(i, px)| {
                    let (x, y) = (o.x + (i % w) as f32 + 0.5 - AT.x, o.y + (i / w) as f32 + 0.5 - AT.y);
                    x.abs() < 45.0 && (-134.0..-121.0).contains(&y) && px[3] == 255 && px[..3].iter().all(|&c| c < 60)
                })
                .count()
        };
        assert_eq!(dark_above_rim(0.0), 0, "closed lid hides the mouth");
        assert!(dark_above_rim(1.0) > 500, "open mouth shows only {} dark px above the rim", dark_above_rim(1.0));
        assert!(dark_above_rim(0.5) > dark_above_rim(0.1));
    }

    #[test]
    fn big_bottle_is_taller_than_giot() {
        for scale in [1.0, 2.0] {
            let top = top_of_drawing(Prop::BigBottle { tilt: 0.0 }, scale);
            assert!(AT.y - top > GIOT_LOGICAL_HEIGHT * scale * 1.15, "bottle only {} px tall", AT.y - top);
        }
    }

    #[test]
    fn parachute_canopy_inflates_with_open() {
        let area = |open: f32| {
            let (o, pm) = render(&PropSpec { prop: Prop::Parachute { open }, at: AT }, 1.0);
            drawn(o, &pm).len()
        };
        assert!(area(0.0) < area(0.5));
        assert!(area(0.5) < area(1.0));
        assert!(top_of_drawing(Prop::Parachute { open: 1.0 }, 1.0) < AT.y - 110.0);
    }

    #[test]
    fn rope_reaches_from_the_top_to_the_hand() {
        let top = PointF::new(AT.x - 120.0, AT.y - 400.0);
        let (o, pm) = render(&PropSpec { prop: Prop::Rope { top }, at: AT }, 1.0);
        let px = drawn(o, &pm);
        let near = |q: PointF| px.iter().any(|p| p.dist(q) < 2.0);
        for f in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let q = PointF::new(lerp(AT.x, top.x, f), lerp(AT.y, top.y, f));
            assert!(near(q), "no rope at {q:?}");
        }
    }

    #[test]
    fn water_cut_keeps_the_part_below_the_level() {
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let mut out = [(0.0, 0.0); CLIP_MAX];
        let (n, cuts) = clip_below(&square, 4.0, &mut out);
        let poly = &out[..n];
        assert!(poly.iter().all(|p| p.1 >= 4.0));
        let area = poly.iter().zip(poly.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>().abs() * 0.5;
        assert!((area - 60.0).abs() < 1e-3, "area {area}");
        let mut xs: Vec<f32> = cuts.iter().flatten().map(|c| c.0).collect();
        xs.sort_by(f32::total_cmp);
        assert_eq!(xs, vec![0.0, 10.0]);
        assert!(cuts.iter().flatten().all(|c| c.1 == 4.0));
        let (none, _) = clip_below(&square, 11.0, &mut out);
        assert_eq!(none, 0);
    }

    #[test]
    fn tilted_bottle_keeps_its_water_surface_level() {
        for tilt in [-0.9f32, -0.3, 0.4, 1.1] {
            let mut inside = [(0.0, 0.0); BOTTLE_INSIDE.len()];
            for (d, &s) in inside.iter_mut().zip(BOTTLE_INSIDE.iter()) {
                *d = rotate(s, tilt);
            }
            let level = rotate((0.0, BOTTLE_WATER_Y), tilt).1;
            let mut out = [(0.0, 0.0); CLIP_MAX];
            let (n, cuts) = clip_below(&inside, level, &mut out);
            assert!(n >= 3);
            let [Some(a), Some(b)] = cuts else { panic!("surface must cross the wall twice at tilt {tilt}") };
            assert_eq!(a.1, b.1);
        }
    }

    /// Simple drop silhouette at Giọt's logical height, for scale on the review sheet.
    fn giot_ghost(pm: &mut PixmapMut<'_>, feet: PointF, scale: f32) {
        let ts = Transform::from_row(scale, 0.0, 0.0, scale, feet.x, feet.y);
        let r = GIOT_LOGICAL_HEIGHT * 0.36;
        if let Some(p) = teardrop(0.0, -r, r) {
            super::super::fill(pm, &p, rgba(140, 200, 250, 110), ts);
            super::super::stroke(pm, &p, rgba(70, 130, 200, 180), 2.0, ts);
        }
    }

    fn sheet(name: &str, specs: &[(Prop, bool)], scale: f32) {
        let pad = 16.0;
        let cells: Vec<(PropSpec, RectF)> = specs
            .iter()
            .map(|&(prop, _)| {
                let spec = PropSpec { prop, at: PointF::new(0.0, 0.0) };
                (spec, bounds(&spec, scale))
            })
            .collect();
        let ghost_w = if specs.iter().any(|s| s.1) { GIOT_LOGICAL_HEIGHT * 0.8 * scale + pad } else { 0.0 };
        let w: f32 = cells.iter().map(|(_, b)| b.width() + pad).sum::<f32>() + pad + ghost_w;
        let row_h = cells.iter().map(|(_, b)| b.height()).fold(GIOT_LOGICAL_HEIGHT * scale, f32::max) + 2.0 * pad;
        let mut pm = Pixmap::new(w.ceil() as u32, (row_h * 2.0).ceil() as u32).unwrap();
        for (row, bg) in [(0.0, rgba(236, 240, 244, 255)), (1.0, rgba(36, 40, 48, 255))] {
            let r = tiny_skia::Rect::from_xywh(0.0, row * row_h, w.ceil(), row_h).unwrap();
            pm.fill_rect(r, &super::super::paint(bg), Transform::identity(), None);
            let base = row * row_h + row_h - pad;
            let mut x = pad;
            for (i, (spec, b)) in cells.iter().enumerate() {
                let at = PointF::new(x - b.left, base - b.bottom.max(0.0));
                let placed = PropSpec { prop: shift_prop(spec.prop, at), at };
                draw(&mut pm.as_mut(), &placed, PointF::new(0.0, 0.0), scale);
                let pb = bounds(&placed, scale);
                if let Some(frame) = rounded_rect(&pb, 0.0) {
                    super::super::stroke(&mut pm.as_mut(), &frame, rgba(230, 60, 60, 120), 1.0, Transform::identity());
                }
                if specs[i].1 {
                    giot_ghost(&mut pm.as_mut(), PointF::new(pb.right + GIOT_LOGICAL_HEIGHT * 0.4 * scale + 4.0, at.y), scale);
                }
                x += b.width() + pad + if specs[i].1 { ghost_w } else { 0.0 };
            }
        }
        if let Ok(Some(path)) = crate::render::save_png_sheet(&pm, name) {
            println!("{}", path.display());
        }
    }

    /// Translates the screen points a prop carries (rope top, vine top, line start, wire end) by `at`.
    fn shift_prop(prop: Prop, at: PointF) -> Prop {
        let moved = |p: PointF| PointF::new(at.x + p.x, at.y + p.y);
        match prop {
            Prop::Rope { top } => Prop::Rope { top: moved(top) },
            Prop::Vine { top } => Prop::Vine { top: moved(top) },
            Prop::Bobber { dip, from } => Prop::Bobber { dip, from: moved(from) },
            Prop::Wire { to, wobble } => Prop::Wire { to: moved(to), wobble },
            other => other,
        }
    }

    #[test]
    fn clickable_props_have_solid_pixels_to_hit() {
        for prop in new_props().into_iter().filter(|p| p.clickable() && !matches!(p, Prop::SoapBubble { radius, .. } if *radius < 12.0)) {
            let (origin, pm) = render(&PropSpec { prop, at: AT }, 1.0);
            assert!(drawn(origin, &pm).len() > 100, "{prop:?} is too faint to click");
        }
    }

    #[test]
    fn snowman_grows_with_build() {
        let area = |build: f32| {
            let (o, pm) = render(&PropSpec { prop: Prop::Snowman { build }, at: AT }, 1.0);
            drawn(o, &pm).len()
        };
        assert!(area(0.2) < area(0.5) && area(0.5) < area(0.8) && area(0.8) < area(1.0));
    }

    #[test]
    fn wire_and_line_reach_their_far_end() {
        let far = PointF::new(AT.x + 200.0, AT.y - 30.0);
        for prop in [Prop::Wire { to: far, wobble: 0.2 }, Prop::Bobber { dip: 0.0, from: far }] {
            let (o, pm) = render(&PropSpec { prop, at: AT }, 1.0);
            let px = drawn(o, &pm);
            assert!(px.iter().any(|p| p.dist(far) < 6.0), "{prop:?} stops short of {far:?}");
        }
    }

    #[test]
    #[ignore]
    fn render_sheet() {
        for scale in [1.0, 2.0] {
            let s = if scale == 1.0 { "" } else { "_2x" };
            let rope = |dx: f32, dy: f32| (Prop::Rope { top: PointF::new(dx, dy) }, false);
            sheet(&format!("props_rope{s}"), &[rope(0.0, -260.0), rope(-90.0, -240.0), rope(120.0, -200.0)], scale);
            let para: Vec<_> = [0.0, 0.2, 0.5, 0.8, 1.0].map(|open| (Prop::Parachute { open }, false)).to_vec();
            sheet(&format!("props_parachute{s}"), &para, scale);
            let pop: Vec<_> = [0.0, 0.06, 0.13, 0.22, 0.32, 0.42].map(|t| (Prop::Pop { t }, false)).to_vec();
            sheet(&format!("props_pop{s}"), &pop, scale);
            let bottle: Vec<_> = [0.0, 0.35, -0.6, 1.2].map(|tilt| (Prop::BigBottle { tilt }, tilt == 0.0)).to_vec();
            sheet(&format!("props_bottle{s}"), &bottle, scale);
            let zzz: Vec<_> = [0.0, 0.5, 1.0, 1.4, 1.9].map(|t| (Prop::Zzz { t }, false)).to_vec();
            sheet(&format!("props_zzz{s}"), &zzz, scale);
            let rain: Vec<_> = [0.0, 0.25, 0.6].map(|t| (Prop::Rain { t }, false)).to_vec();
            sheet(&format!("props_rain{s}"), &rain, scale);
            let splash: Vec<_> = [0.03, 0.1, 0.2, 0.32, 0.45, 0.56].map(|t| (Prop::Splash { t }, false)).to_vec();
            sheet(&format!("props_splash{s}"), &splash, scale);
            let vapor: Vec<_> = [0.0, 0.4, 0.9].map(|t| (Prop::Vapor { t }, false)).to_vec();
            sheet(&format!("props_vapor{s}"), &vapor, scale);
            let bin: Vec<_> = [0.0, 0.3, 0.6, 1.0].map(|lid| (Prop::TrashBin { lid }, lid == 0.0)).to_vec();
            sheet(&format!("props_trash_bin{s}"), &bin, scale);
            let far = |dx: f32, dy: f32| PointF::new(dx, dy);
            let row = |name: &str, props: &[Prop], ghost: bool| {
                let cells: Vec<_> = props.iter().map(|&p| (p, ghost)).collect();
                sheet(&format!("props_{name}{s}"), &cells, scale);
            };
            row("small", &[Prop::Butterfly { flap: 0.0 }, Prop::Butterfly { flap: 0.25 }, Prop::SoapBubble { t: 0.0, radius: 12.0 }, Prop::SoapBubble { t: 0.3, radius: 26.0 }, Prop::PaperPlane { angle: -0.3 }, Prop::PaperPlane { angle: 0.5 }, Prop::JuggleDrops { t: 0.0 }, Prop::JuggleDrops { t: 0.4 }, Prop::Bird { flap: 0.0, perched: true }, Prop::Bird { flap: 0.25, perched: false }, Prop::Bird { flap: 0.75, perched: false }], false);
            row("scene_a", &[Prop::RainCloud { t: 0.0, fade: 1.0 }, Prop::RainCloud { t: 0.5, fade: 0.4 }, Prop::Skateboard { roll: 0.0 }, Prop::Skateboard { roll: 0.2 }, Prop::Bobber { dip: 0.0, from: far(60.0, -80.0) }, Prop::Bobber { dip: 0.9, from: far(60.0, -80.0) }, Prop::Wire { to: far(150.0, -10.0), wobble: 0.0 }, Prop::Wire { to: far(150.0, -10.0), wobble: 0.4 }], true);
            row("scene_b", &[Prop::Balloon { t: 0.0, hue: 0 }, Prop::Balloon { t: 1.0, hue: 3 }, Prop::Balloon { t: 2.0, hue: 4 }, Prop::Kite { t: 0.0 }, Prop::Kite { t: 2.0 }, Prop::ShootingStar { t: 0.2, angle: 0.4 }, Prop::ShootingStar { t: 0.7, angle: 0.4 }, Prop::Flash { t: 0.05 }, Prop::Flash { t: 0.2 }], true);
            row("scene_c", &[Prop::Snowman { build: 0.2 }, Prop::Snowman { build: 0.55 }, Prop::Snowman { build: 0.8 }, Prop::Snowman { build: 1.0 }, Prop::Towel, Prop::Sun { t: 0.0 }, Prop::Lantern { t: 0.0 }, Prop::Lantern { t: 1.0 }, Prop::Cake { lit: 0.0 }, Prop::Cake { lit: 1.0 }], true);
            row("scene_d", &[Prop::FallingLeaves { t: 0.5 }, Prop::FallingLeaves { t: 2.0 }, Prop::LiXi { t: 0.0 }, Prop::LiXi { t: 1.5 }, Prop::Snowfall { t: 2.0 }, Prop::Firework { t: 0.1, seed: 1 }, Prop::Firework { t: 0.5, seed: 2 }, Prop::Firework { t: 1.2, seed: 3 }], false);
            row("staged", &[Prop::Pillow { angle: 0.0, fade: 1.0 }, Prop::Pillow { angle: 0.8, fade: 1.0 }, Prop::WaterBalloon { squish: 0.0, fade: 1.0 }, Prop::WaterBalloon { squish: 0.2, fade: 1.0 }, Prop::Feather { angle: 0.0, fade: 1.0 }, Prop::Feather { angle: -0.6, fade: 1.0 }, Prop::StickerFly { t: 0.15 }, Prop::StickerFly { t: 0.6 }], false);
            row("dress_cloud", &[Prop::DressCloud { t: 0.12 }, Prop::DressCloud { t: 0.5 }, Prop::DressCloud { t: 0.9 }, Prop::DressCloud { t: 1.25 }, Prop::DressCloud { t: 1.45 }], true);
            row("scene_e", &[Prop::CloudBeam { t: 0.0, fade: 1.0 }, Prop::CloudBeam { t: 1.0, fade: 0.5 }, Prop::Puddle { rise: 0.0 }, Prop::Puddle { rise: 0.5 }, Prop::Puddle { rise: 1.0 }, Prop::Vine { top: far(40.0, -200.0) }, Prop::Vine { top: far(-60.0, -160.0) }], false);
        }
    }
}
