//! Optional PNG skin: `%APPDATA%\giot\skins\<name>\` with `<state>_<frame>.png` (transparent) and `skin.toml` (fps, anchor). Loaded only when selected; frames are premultiplied once at load.

use super::expression::{self, Expression, ExpressionParams, Hands};
use super::{accessory, BodyAnchors, Character, CharacterId, DrawParams, HeldProp, HitRegions, Pose};
use crate::anim::{clamp01, lerp};
use crate::geom::{PointF, RectF};
use crate::render::particles;
use crate::tuning::GIOT_LOGICAL_HEIGHT;
use serde::Deserialize;
use std::f32::consts::{PI, TAU};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapMut, PixmapPaint, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkinState {
    Peek,
    Idle,
    Talk,
    Happy,
    Pout,
    Leave,
}

impl SkinState {
    pub const ALL: [SkinState; 6] =
        [SkinState::Peek, SkinState::Idle, SkinState::Talk, SkinState::Happy, SkinState::Pout, SkinState::Leave];

    /// File name prefix: `<as_str>_<n>.png`.
    pub fn as_str(self) -> &'static str {
        match self {
            SkinState::Peek => "peek",
            SkinState::Idle => "idle",
            SkinState::Talk => "talk",
            SkinState::Happy => "happy",
            SkinState::Pout => "pout",
            SkinState::Leave => "leave",
        }
    }

    fn slot(self) -> usize {
        match self {
            SkinState::Peek => 0,
            SkinState::Idle => 1,
            SkinState::Talk => 2,
            SkinState::Happy => 3,
            SkinState::Pout => 4,
            SkinState::Leave => 5,
        }
    }
}

/// `skin.toml`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkinManifest {
    pub fps: f32,
    /// Feet anchor inside each frame, in frame px: [x, y].
    pub anchor: [f32; 2],
    /// Logical height the frames represent (defaults to `GIOT_LOGICAL_HEIGHT`).
    #[serde(default)]
    pub logical_height: Option<f32>,
}

impl SkinManifest {
    fn check(&self) -> Result<(), String> {
        if !(self.fps.is_finite() && self.fps > 0.0) {
            return Err(format!("fps must be a positive number, got {}", self.fps));
        }
        if !self.anchor.iter().all(|v| v.is_finite()) {
            return Err("anchor must be two finite numbers".to_string());
        }
        match self.logical_height {
            Some(h) if !(h.is_finite() && (MIN_LOGICAL_HEIGHT..=MAX_LOGICAL_HEIGHT).contains(&h)) => {
                Err(format!("logical_height must be within {MIN_LOGICAL_HEIGHT}..={MAX_LOGICAL_HEIGHT}, got {h}"))
            }
            _ => Ok(()),
        }
    }
}

pub const MAX_FPS: f32 = 60.0;
pub const MAX_FRAMES_PER_STATE: usize = 64;
pub const MAX_FRAME_PX: u32 = 1024;
/// Decoded RGBA budget for one skin; a folder of huge frames is refused instead of eating the RAM target.
pub const MAX_SKIN_BYTES: usize = 64 << 20;
const MIN_LOGICAL_HEIGHT: f32 = 16.0;
const MAX_LOGICAL_HEIGHT: f32 = 1_000.0;
/// Extra room around the art box as a fraction of its height (squash, particles, accessories).
const MARGIN_OF_HEIGHT: f32 = 0.2;
const BREATH_PERIOD_S: f32 = 3.2;
const BREATH_AMPLITUDE: f32 = 0.02;
const TREMBLE_HZ: f32 = 7.5;

pub struct PngSkin {
    frames: [Vec<Pixmap>; 6],
    fps: f32,
    anchor: (f32, f32),
    /// Logical px per frame px.
    px_to_logical: f32,
    /// Art box in logical px.
    size: (f32, f32),
    /// Table the resolved `DrawParams::expr` is matched against to recover its expression (tests substitute one).
    expression_table: fn(Expression) -> ExpressionParams,
}

impl PngSkin {
    /// Reads skin.toml and every `<state>_<n>.png` (n from 0, contiguous); requires at least `idle_0.png`.
    pub fn load(dir: &Path) -> Result<PngSkin, String> {
        PngSkin::load_within(dir, MAX_SKIN_BYTES)
    }

    /// `load` with `limit` bytes of decoded RGBA for all frames together.
    fn load_within(dir: &Path, limit: usize) -> Result<PngSkin, String> {
        let manifest_path = dir.join("skin.toml");
        let at = |e: &dyn std::fmt::Display| format!("{}: {e}", manifest_path.display());
        let text = std::fs::read_to_string(&manifest_path).map_err(|e| at(&e))?;
        let manifest: SkinManifest = toml::from_str(&text).map_err(|e| at(&e))?;
        manifest.check().map_err(|e| at(&e))?;
        let mut budget = limit;
        let mut frames: [Vec<Pixmap>; 6] = Default::default();
        for state in SkinState::ALL {
            let list = &mut frames[state.slot()];
            for n in 0..MAX_FRAMES_PER_STATE {
                let path = dir.join(format!("{}_{n}.png", state.as_str()));
                if !path.is_file() {
                    break;
                }
                list.push(decode_premultiplied(&path, &mut budget, limit)?);
            }
        }
        let idle = frames[SkinState::Idle.slot()]
            .first()
            .ok_or_else(|| format!("{}: idle_0.png is required", dir.display()))?;
        let logical_h = manifest.logical_height.unwrap_or(GIOT_LOGICAL_HEIGHT);
        let px_to_logical = logical_h / idle.height() as f32;
        let size = (idle.width() as f32 * px_to_logical, logical_h);
        Ok(PngSkin {
            frames,
            fps: manifest.fps.min(MAX_FPS),
            anchor: (manifest.anchor[0], manifest.anchor[1]),
            px_to_logical,
            size,
            expression_table: expression::params,
        })
    }

    /// Frames of `state`, falling back to idle when the skin has none for it.
    fn frames_of(&self, state: SkinState) -> &[Pixmap] {
        let own = &self.frames[state.slot()];
        if own.is_empty() {
            &self.frames[SkinState::Idle.slot()]
        } else {
            own
        }
    }

    fn frame_at(&self, state: SkinState, t: f32) -> Option<&Pixmap> {
        let frames = self.frames_of(state);
        frames.get(frame_index(frames.len(), self.fps, t))
    }

    fn state_for(&self, p: &DrawParams<'_>) -> SkinState {
        skin_state(p.pose, closest_expression(&p.expr, self.expression_table), p.talking, p.leaving)
    }

    fn placement(&self, feet: PointF, p: &DrawParams<'_>) -> Placement {
        let pose_squash = match p.pose {
            Pose::Squashed { amount } => lerp(1.0, 0.45, clamp01(amount)),
            Pose::Puddle { regroup } => lerp(0.25, 1.0, clamp01(regroup)),
            _ => 1.0,
        };
        let breath = 1.0 + BREATH_AMPLITUDE * (p.t * TAU / BREATH_PERIOD_S).sin();
        let sy = (p.squash * p.expr.squash * pose_squash * breath).max(0.1);
        let sx = 1.0 / sy.sqrt();
        let size = p.scale * p.plumpness;
        let flip = if p.flip_x { -1.0 } else { 1.0 };
        let hang = if matches!(p.pose, Pose::Hang) { PI } else { 0.0 };
        let shiver = p.expr.tremble * p.scale * (p.t * TAU * TREMBLE_HZ).sin();
        Placement { feet: feet.offset(shiver, 0.0), angle: p.rotation + p.expr.tilt + hang, sx: size * sx * flip, sy: size * sy }
    }

    fn draw_state(&self, pm: &mut PixmapMut<'_>, feet: PointF, p: &DrawParams<'_>, state: SkinState) {
        let opacity = 1.0 - clamp01(p.dissolve);
        if opacity <= 0.0 {
            return;
        }
        let pl = self.placement(feet, p);
        if let Some(frame) = self.frame_at(state, p.t) {
            let k = self.px_to_logical;
            let ts = Transform::from_translate(pl.feet.x, pl.feet.y)
                .pre_rotate(pl.angle.to_degrees())
                .pre_scale(pl.sx * k, pl.sy * k)
                .pre_translate(-self.anchor.0, -self.anchor.1);
            let paint = PixmapPaint { opacity, quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
            pm.draw_pixmap(0, 0, frame.as_ref(), &paint, ts, None);
        }
        let anchors = self.anchors(feet, p);
        for &kind in p.accessories {
            accessory::draw(pm, kind, &anchors, p.scale, p.t);
        }
        if let Some(particle) = p.expr.particle {
            particles::draw(pm, particle, anchors.head_top, p.t, p.scale, 0);
        }
    }
}

/// Where the art box lands: feet anchor, rotation and signed per-axis scale (logical px -> pixmap px).
struct Placement {
    feet: PointF,
    angle: f32,
    sx: f32,
    sy: f32,
}

impl Placement {
    /// `local` is in logical px relative to the feet, y down.
    fn map(&self, local: PointF) -> PointF {
        let (x, y) = (local.x * self.sx, local.y * self.sy);
        let (s, c) = self.angle.sin_cos();
        self.feet.offset(x * c - y * s, x * s + y * c)
    }

    fn map_rect(&self, r: RectF) -> RectF {
        let corners = [(r.left, r.top), (r.right, r.top), (r.left, r.bottom), (r.right, r.bottom)].map(|(x, y)| self.map(PointF::new(x, y)));
        let first = RectF::new(corners[0].x, corners[0].y, corners[0].x, corners[0].y);
        corners.iter().fold(first, |acc, p| RectF::new(acc.left.min(p.x), acc.top.min(p.y), acc.right.max(p.x), acc.bottom.max(p.y)))
    }
}

fn frame_index(len: usize, fps: f32, t: f32) -> usize {
    if len == 0 {
        return 0;
    }
    let n = (t.max(0.0) * fps).floor();
    if n.is_finite() {
        (n as u64 % len as u64) as usize
    } else {
        0
    }
}

/// The expression whose table entry shares the most parameters with `p`: exact for untouched table output, and still the right one when the show adjusted a field. Ties keep the earlier expression in `Expression::ALL`.
fn closest_expression(p: &ExpressionParams, table: fn(Expression) -> ExpressionParams) -> Expression {
    let score = |e: Expression| shared_params(p, &table(e));
    Expression::ALL.into_iter().fold(Expression::ALL[0], |best, e| if score(e) > score(best) { e } else { best })
}

fn shared_params(a: &ExpressionParams, b: &ExpressionParams) -> usize {
    let ExpressionParams { eyes, mouth, brows, blush, puff_cheeks, squash, tilt, turn, gloss, saturation, tremble, hands, particle } = *b;
    [
        a.eyes == eyes,
        a.mouth == mouth,
        a.brows == brows,
        a.blush == blush,
        a.puff_cheeks == puff_cheeks,
        a.squash == squash,
        a.tilt == tilt,
        a.turn == turn,
        a.gloss == gloss,
        a.saturation == saturation,
        a.tremble == tremble,
        a.hands == hands,
        a.particle == particle,
    ]
    .into_iter()
    .filter(|&same| same)
    .count()
}

/// `budget` = decoded bytes still allowed for this skin, `limit` = the skin's whole allowance (for the message).
fn decode_premultiplied(path: &Path, budget: &mut usize, limit: usize) -> Result<Pixmap, String> {
    let at = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = File::open(path).map_err(|e| at(&e))?;
    let limits = png::Limits { bytes: (*budget).max(1 << 20) };
    let mut decoder = png::Decoder::new_with_limits(BufReader::new(file), limits);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| at(&e))?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w == 0 || h == 0 || w > MAX_FRAME_PX || h > MAX_FRAME_PX {
        return Err(at(&format!("frame is {w}x{h} px, allowed 1..={MAX_FRAME_PX} per side")));
    }
    let rgba_len = w as usize * h as usize * 4;
    if rgba_len > *budget {
        return Err(at(&format!("skin frames exceed {:.1} MiB decoded", limit as f64 / f64::from(1 << 20))));
    }
    let mut buf = vec![0; reader.output_buffer_size().ok_or_else(|| at(&"image too large"))?];
    let info = reader.next_frame(&mut buf).map_err(|e| at(&e))?;
    if info.bit_depth != png::BitDepth::Eight {
        return Err(at(&"unsupported bit depth"));
    }
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err(at(&"palette image was not expanded")),
    };
    let mut rgba = Vec::with_capacity(rgba_len);
    for y in 0..h as usize {
        let start = y * info.line_size;
        let row = buf.get(start..start + w as usize * channels).ok_or_else(|| at(&"truncated image data"))?;
        for px in row.chunks_exact(channels) {
            let (r, g, b, a) = match *px {
                [v] => (v, v, v, 255),
                [v, a] => (v, v, v, a),
                [r, g, b] => (r, g, b, 255),
                [r, g, b, a] => (r, g, b, a),
                _ => (0, 0, 0, 0),
            };
            rgba.extend_from_slice(&[premultiply(r, a), premultiply(g, a), premultiply(b, a), a]);
        }
    }
    *budget -= rgba_len;
    let size = IntSize::from_wh(w, h).ok_or_else(|| at(&"empty frame"))?;
    Pixmap::from_vec(rgba, size).ok_or_else(|| at(&"frame does not fit a pixmap"))
}

fn premultiply(c: u8, a: u8) -> u8 {
    ((c as u16 * a as u16 + 127) / 255) as u8
}

/// Maps the live pose/expression to the closest skin state.
pub fn skin_state(pose: Pose, expr: Expression, talking: bool, leaving: bool) -> SkinState {
    use Expression as E;
    if leaving {
        return SkinState::Leave;
    }
    if matches!(expr, E::Sulky | E::Jealous) {
        return SkinState::Pout;
    }
    if talking {
        return SkinState::Talk;
    }
    let glad = matches!(expr, E::Elated | E::Blissful | E::Laughing | E::Smug | E::Moved);
    let cheering = matches!(pose, Pose::Jump | Pose::Clap { .. } | Pose::HighFive | Pose::Hug | Pose::Wave { .. });
    if glad || cheering {
        return SkinState::Happy;
    }
    if matches!(expr, E::Sad | E::Pleading | E::Withered) {
        return SkinState::Pout;
    }
    let wary = matches!(expr, E::Curious | E::Shy | E::Startled | E::Panicked);
    if wary || matches!(pose, Pose::LieDown | Pose::Hang) {
        return SkinState::Peek;
    }
    SkinState::Idle
}

impl Character for PngSkin {
    fn id(&self) -> CharacterId {
        CharacterId::Giot
    }

    fn logical_size(&self) -> (f32, f32) {
        self.size
    }

    fn logical_margin(&self) -> f32 {
        self.size.1 * MARGIN_OF_HEIGHT
    }

    fn draw(&self, pm: &mut PixmapMut<'_>, feet: PointF, p: &DrawParams<'_>) {
        self.draw_state(pm, feet, p, self.state_for(p));
    }

    fn hit_regions(&self, feet: PointF, p: &DrawParams<'_>) -> HitRegions {
        let pl = self.placement(feet, p);
        let (w, h) = self.size;
        let around = |c: PointF, r: f32| RectF::new(c.x - r, c.y - r, c.x + r, c.y + r);
        let approx = BodyAnchors::approx(PointF::new(0.0, 0.0), self.size);
        let holds_cup = matches!(p.held, None | Some(HeldProp::Cup)) && p.expr.hands == Hands::Auto;
        let hand_up = matches!(p.pose, Pose::HighFive | Pose::Wave { .. });
        HitRegions {
            head: Some(pl.map_rect(RectF::new(-0.42 * w, -h, 0.42 * w, -0.5 * h))),
            body: Some(pl.map_rect(RectF::new(-0.5 * w, -0.55 * h, 0.5 * w, 0.0))),
            cup: holds_cup.then(|| pl.map_rect(around(approx.cup, 0.13 * w))),
            hand: hand_up.then(|| pl.map_rect(around(approx.hand, 0.12 * w))),
        }
    }

    fn anchors(&self, feet: PointF, p: &DrawParams<'_>) -> BodyAnchors {
        let pl = self.placement(feet, p);
        let a = BodyAnchors::approx(PointF::new(0.0, 0.0), self.size);
        BodyAnchors {
            head_top: pl.map(a.head_top),
            eyes: pl.map(a.eyes),
            hand: pl.map(a.hand),
            cup: pl.map(a.cup),
            neck: pl.map(a.neck),
            head_w: a.head_w * pl.sx.abs(),
            rotation: pl.angle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::expression::{Brows, Eyes, Mouth};
    use std::path::PathBuf;

    struct TempSkin(PathBuf);

    impl TempSkin {
        fn new(tag: &str) -> TempSkin {
            let dir = std::env::temp_dir().join(format!("giot-skin-test-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TempSkin(dir)
        }

        fn manifest(&self, text: &str) -> &Self {
            std::fs::write(self.0.join("skin.toml"), text).unwrap();
            self
        }

        fn png(&self, name: &str, w: u32, h: u32, color: png::ColorType, data: &[u8]) -> &Self {
            let file = std::fs::File::create(self.0.join(name)).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            enc.set_color(color);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(data).unwrap();
            self
        }

        fn solid(&self, name: &str, w: u32, h: u32, rgba: [u8; 4]) -> &Self {
            let data: Vec<u8> = (0..w * h).flat_map(|_| rgba).collect();
            self.png(name, w, h, png::ColorType::Rgba, &data)
        }
    }

    impl Drop for TempSkin {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const MANIFEST: &str = "fps = 4.0\nanchor = [10.0, 20.0]\nlogical_height = 70.0\n";

    fn neutral() -> ExpressionParams {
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

    fn params(pose: Pose) -> DrawParams<'static> {
        DrawParams {
            pose,
            expr: neutral(),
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
            scale: 1.0,
            talking: false,
            leaving: false,
            alive: crate::alive::AliveFrame::NEUTRAL,
        }
    }

    /// Stand-in for the expression table: faces (eyes, mouth, brows) repeat every six expressions, so a face-only lookup would confuse them; `squash` tells them apart.
    fn colliding_table(e: Expression) -> ExpressionParams {
        let i = Expression::ALL.iter().position(|&x| x == e).unwrap();
        let eyes = [Eyes::Round, Eyes::Happy, Eyes::Teary][i % 3];
        let mouth = [Mouth::Smile, Mouth::Pout][i % 2];
        ExpressionParams { eyes, mouth, squash: 0.8 + i as f32 * 0.02, ..neutral() }
    }

    /// 20x20 solid frames whose feet anchor is the bottom center, one logical px per frame px.
    fn solid_skin(tag: &str, frames: &[(&str, [u8; 4])]) -> (TempSkin, PngSkin) {
        let dir = TempSkin::new(tag);
        dir.manifest("fps = 2.0\nanchor = [10.0, 20.0]\nlogical_height = 20.0\n");
        for &(name, color) in frames {
            dir.solid(name, 20, 20, color);
        }
        let mut skin = PngSkin::load(&dir.0).unwrap();
        skin.expression_table = colliding_table;
        (dir, skin)
    }

    fn red_skin(tag: &str) -> (TempSkin, PngSkin) {
        solid_skin(tag, &[("idle_0.png", [220, 30, 30, 255])])
    }

    fn rgb_at(pm: &Pixmap, x: u32, y: u32) -> [u8; 3] {
        let p = pm.pixel(x, y).unwrap();
        [p.red(), p.green(), p.blue()]
    }

    fn alpha_at(pm: &Pixmap, x: u32, y: u32) -> u8 {
        pm.pixel(x, y).unwrap().alpha()
    }

    #[test]
    fn loads_frames_premultiplied_and_sized_from_the_manifest() {
        let dir = TempSkin::new("load");
        let mut idle = vec![0u8; 20 * 20 * 4];
        idle[..4].copy_from_slice(&[200, 100, 50, 128]);
        let rgb: Vec<u8> = (0..20 * 20).flat_map(|_| [10u8, 20, 30]).collect();
        dir.manifest(MANIFEST)
            .png("idle_0.png", 20, 20, png::ColorType::Rgba, &idle)
            .solid("idle_1.png", 20, 20, [0, 0, 255, 255])
            .png("talk_0.png", 20, 20, png::ColorType::Rgb, &rgb);
        let skin = PngSkin::load(&dir.0).unwrap();
        let counts: Vec<usize> = SkinState::ALL.iter().map(|s| skin.frames[s.slot()].len()).collect();
        assert_eq!(counts, vec![0, 2, 1, 0, 0, 0]);
        assert_eq!(skin.logical_size(), (70.0, 70.0));
        assert_eq!(skin.frames[SkinState::Idle.slot()][0].data()[..4], [100, 50, 25, 128]);
        assert_eq!(skin.frames[SkinState::Talk.slot()][0].data()[..4], [10, 20, 30, 255]);
        assert_eq!(skin.fps, 4.0);
        assert_eq!(skin.anchor, (10.0, 20.0));
    }

    #[test]
    fn gray_frames_load_premultiplied() {
        let dir = TempSkin::new("gray");
        dir.manifest(MANIFEST)
            .png("idle_0.png", 2, 2, png::ColorType::Grayscale, &[0, 100, 200, 255])
            .png("happy_0.png", 2, 1, png::ColorType::GrayscaleAlpha, &[200, 128, 50, 0]);
        let skin = PngSkin::load(&dir.0).unwrap();
        assert_eq!(skin.frames[SkinState::Idle.slot()][0].data(), [0, 0, 0, 255, 100, 100, 100, 255, 200, 200, 200, 255, 255, 255, 255, 255]);
        assert_eq!(skin.frames[SkinState::Happy.slot()][0].data(), [100, 100, 100, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn decoded_size_budget_refuses_a_skin() {
        let dir = TempSkin::new("budget");
        dir.manifest(MANIFEST);
        for name in ["idle_0.png", "idle_1.png", "talk_0.png"] {
            dir.solid(name, 16, 16, [5, 6, 7, 255]);
        }
        let all = 3 * 16 * 16 * 4;
        assert!(PngSkin::load_within(&dir.0, all).is_ok());
        let err = PngSkin::load_within(&dir.0, all - 1).err().unwrap();
        assert!(err.contains("talk_0.png") && err.contains("exceed"), "{err}");
        assert!(PngSkin::load(&dir.0).is_ok());
    }

    #[test]
    fn frames_past_the_per_state_cap_are_ignored() {
        let dir = TempSkin::new("cap");
        dir.manifest(MANIFEST);
        for n in 0..=MAX_FRAMES_PER_STATE {
            dir.solid(&format!("idle_{n}.png"), 1, 1, [n as u8, 0, 0, 255]);
        }
        let skin = PngSkin::load(&dir.0).unwrap();
        let idle = &skin.frames[SkinState::Idle.slot()];
        assert_eq!(idle.len(), MAX_FRAMES_PER_STATE);
        assert_eq!(idle.last().map(|f| f.data()[0]), Some((MAX_FRAMES_PER_STATE - 1) as u8));
    }

    #[test]
    fn logical_height_defaults_to_giot() {
        let dir = TempSkin::new("default-height");
        dir.manifest("fps = 8.0\nanchor = [5.0, 40.0]\n").solid("idle_0.png", 10, 40, [1, 2, 3, 255]);
        let skin = PngSkin::load(&dir.0).unwrap();
        assert_eq!(skin.logical_size(), (GIOT_LOGICAL_HEIGHT * 0.25, GIOT_LOGICAL_HEIGHT));
        assert!(skin.logical_margin() > 0.0);
    }

    #[test]
    fn missing_idle_0_is_rejected() {
        let dir = TempSkin::new("no-idle");
        dir.manifest(MANIFEST).solid("idle_1.png", 8, 8, [0, 0, 0, 255]).solid("talk_0.png", 8, 8, [0, 0, 0, 255]);
        let err = PngSkin::load(&dir.0).err().unwrap();
        assert!(err.contains("idle_0.png"), "{err}");
    }

    #[test]
    fn bad_manifest_or_frames_are_rejected() {
        let cases = [
            ("fps = 0.0\nanchor = [1.0, 1.0]\n", true),
            ("fps = -3.0\nanchor = [1.0, 1.0]\n", true),
            ("fps = 6.0\nanchor = [1.0, nan]\n", true),
            ("fps = 6.0\nanchor = [1.0, 1.0]\nlogical_height = 0.0\n", true),
            ("fps = 6.0\nanchor = [1.0, 1.0]\nspeed = 2\n", true),
            ("fps = 6.0\n", true),
            ("fps = 6.0\nanchor = [1.0, 1.0]\n", false),
        ];
        for (i, (manifest, bad)) in cases.into_iter().enumerate() {
            let dir = TempSkin::new(&format!("manifest-{i}"));
            dir.manifest(manifest).solid("idle_0.png", 4, 4, [9, 9, 9, 255]);
            assert_eq!(PngSkin::load(&dir.0).is_err(), bad, "{manifest}");
        }
        let no_manifest = TempSkin::new("no-manifest");
        no_manifest.solid("idle_0.png", 4, 4, [9, 9, 9, 255]);
        assert!(PngSkin::load(&no_manifest.0).is_err());
        let corrupt = TempSkin::new("corrupt");
        corrupt.manifest(MANIFEST);
        std::fs::write(corrupt.0.join("idle_0.png"), b"\x89PNG\r\n\x1a\nnot really").unwrap();
        assert!(PngSkin::load(&corrupt.0).is_err());
        let huge = TempSkin::new("huge");
        huge.manifest(MANIFEST).solid("idle_0.png", MAX_FRAME_PX + 1, 1, [0, 0, 0, 255]);
        assert!(PngSkin::load(&huge.0).is_err());
    }

    #[test]
    fn frames_stop_at_the_first_gap_and_missing_states_fall_back_to_idle() {
        let dir = TempSkin::new("gap");
        dir.manifest(MANIFEST).solid("idle_0.png", 4, 4, [1, 1, 1, 255]).solid("idle_2.png", 4, 4, [2, 2, 2, 255]);
        let skin = PngSkin::load(&dir.0).unwrap();
        assert_eq!(skin.frames[SkinState::Idle.slot()].len(), 1);
        assert_eq!(skin.frames_of(SkinState::Happy).len(), 1);
        assert_eq!(skin.frame_at(SkinState::Leave, 3.0).map(|f| f.data()[0]), Some(1));
    }

    #[test]
    fn frames_advance_at_the_manifest_fps() {
        assert_eq!(frame_index(3, 4.0, 0.0), 0);
        assert_eq!(frame_index(3, 4.0, 0.24), 0);
        assert_eq!(frame_index(3, 4.0, 0.26), 1);
        assert_eq!(frame_index(3, 4.0, 0.51), 2);
        assert_eq!(frame_index(3, 4.0, 0.76), 0);
        assert_eq!(frame_index(3, 4.0, -1.0), 0);
        assert_eq!(frame_index(3, 4.0, f32::INFINITY), 0);
        assert_eq!(frame_index(1, 60.0, 1234.5), 0);
    }

    #[test]
    fn skin_state_follows_pose_expression_and_speech() {
        use Expression as E;
        assert_eq!(skin_state(Pose::Stand, E::Happy, true, true), SkinState::Leave);
        assert_eq!(skin_state(Pose::Stand, E::Sulky, true, false), SkinState::Pout);
        assert_eq!(skin_state(Pose::Stand, E::Jealous, false, false), SkinState::Pout);
        assert_eq!(skin_state(Pose::Stand, E::Elated, true, false), SkinState::Talk);
        assert_eq!(skin_state(Pose::Stand, E::Sad, true, false), SkinState::Talk);
        assert_eq!(skin_state(Pose::Stand, E::Elated, false, false), SkinState::Happy);
        assert_eq!(skin_state(Pose::Jump, E::Neutral, false, false), SkinState::Happy);
        assert_eq!(skin_state(Pose::HighFive, E::Neutral, false, false), SkinState::Happy);
        assert_eq!(skin_state(Pose::Stand, E::Sad, false, false), SkinState::Pout);
        assert_eq!(skin_state(Pose::Stand, E::Curious, false, false), SkinState::Peek);
        assert_eq!(skin_state(Pose::LieDown, E::Neutral, false, false), SkinState::Peek);
        assert_eq!(skin_state(Pose::Stand, E::Happy, false, false), SkinState::Idle);
        assert_eq!(skin_state(Pose::Walk { phase: 0.3 }, E::Neutral, false, false), SkinState::Idle);
    }

    #[test]
    fn drawn_state_round_trips_through_the_expression_table() {
        let (_dir, skin) = red_skin("round-trip");
        let poses = [Pose::Stand, Pose::Jump, Pose::LieDown, Pose::Hang, Pose::Walk { phase: 0.3 }, Pose::Clap { phase: 0.5 }];
        for e in Expression::ALL {
            for pose in poses {
                let p = DrawParams { expr: colliding_table(e), ..params(pose) };
                assert_eq!(skin.state_for(&p), skin_state(pose, e, false, false), "{e:?} in {pose:?}");
            }
        }
    }

    #[test]
    fn adjusted_params_still_find_their_expression() {
        for e in Expression::ALL {
            let shaken = ExpressionParams { tremble: 0.7, ..colliding_table(e) };
            assert_eq!(closest_expression(&shaken, colliding_table), e);
        }
    }

    #[test]
    fn real_expression_table_round_trips() {
        for e in Expression::ALL {
            let found = closest_expression(&expression::params(e), expression::params);
            for pose in [Pose::Stand, Pose::Jump, Pose::LieDown] {
                assert_eq!(skin_state(pose, found, false, false), skin_state(pose, e, false, false), "{e:?} read back as {found:?}");
            }
        }
    }

    #[test]
    fn each_state_draws_its_own_frames() {
        let (_dir, skin) = solid_skin(
            "states",
            &[("idle_0.png", [200, 0, 0, 255]), ("talk_0.png", [0, 200, 0, 255]), ("leave_0.png", [0, 0, 200, 255]), ("pout_0.png", [200, 200, 0, 255])],
        );
        let feet = PointF::new(50.0, 80.0);
        let shown = |state: SkinState| {
            let mut pm = Pixmap::new(100, 120).unwrap();
            skin.draw_state(&mut pm.as_mut(), feet, &params(Pose::Stand), state);
            rgb_at(&pm, 50, 70)
        };
        assert_eq!(shown(skin_state(Pose::Stand, Expression::Neutral, true, false)), [0, 200, 0]);
        assert_eq!(shown(skin_state(Pose::Stand, Expression::Neutral, false, true)), [0, 0, 200]);
        assert_eq!(shown(SkinState::Happy), [200, 0, 0], "missing state falls back to idle");
        let mut pm = Pixmap::new(100, 120).unwrap();
        skin.draw(&mut pm.as_mut(), feet, &DrawParams { expr: colliding_table(Expression::Sulky), ..params(Pose::Stand) });
        assert_eq!(rgb_at(&pm, 50, 70), [200, 200, 0], "draw picks the pout frames for a sulky face");
        let drawn = |p: DrawParams<'_>| {
            let mut pm = Pixmap::new(100, 120).unwrap();
            skin.draw(&mut pm.as_mut(), feet, &p);
            rgb_at(&pm, 50, 70)
        };
        assert_eq!(drawn(DrawParams { talking: true, ..params(Pose::Stand) }), [0, 200, 0], "draw shows talk frames while talking");
        assert_eq!(drawn(DrawParams { leaving: true, ..params(Pose::Stand) }), [0, 0, 200], "draw shows leave frames while leaving");
    }

    #[test]
    fn draw_puts_the_anchor_on_the_feet() {
        let (_dir, skin) = red_skin("draw");
        let mut pm = Pixmap::new(100, 120).unwrap();
        skin.draw(&mut pm.as_mut(), PointF::new(50.0, 80.0), &params(Pose::Stand));
        assert_eq!(alpha_at(&pm, 50, 70), 255);
        assert_eq!(alpha_at(&pm, 45, 62), 255);
        assert_eq!(alpha_at(&pm, 50, 83), 0);
        assert_eq!(alpha_at(&pm, 35, 70), 0);
        assert_eq!(alpha_at(&pm, 50, 57), 0);
        let mut hung = Pixmap::new(100, 120).unwrap();
        skin.draw(&mut hung.as_mut(), PointF::new(50.0, 80.0), &params(Pose::Hang));
        assert_eq!(alpha_at(&hung, 50, 90), 255);
        assert_eq!(alpha_at(&hung, 50, 70), 0);
    }

    #[test]
    fn dissolve_fades_the_frame_out() {
        let (_dir, skin) = red_skin("dissolve");
        let draw_alpha = |dissolve: f32| {
            let mut pm = Pixmap::new(100, 120).unwrap();
            skin.draw(&mut pm.as_mut(), PointF::new(50.0, 80.0), &DrawParams { dissolve, ..params(Pose::Stand) });
            alpha_at(&pm, 50, 70)
        };
        assert_eq!(draw_alpha(0.0), 255);
        assert!((100..160).contains(&draw_alpha(0.5)));
        assert_eq!(draw_alpha(1.0), 0);
    }

    #[test]
    fn hit_regions_and_anchors_follow_the_drawn_art() {
        let (_dir, skin) = red_skin("hits");
        let feet = PointF::new(50.0, 80.0);
        let p = params(Pose::Stand);
        let hits = skin.hit_regions(feet, &p);
        assert!(hits.head.unwrap().contains(PointF::new(50.0, 62.0)));
        assert!(hits.body.unwrap().contains(PointF::new(50.0, 78.0)));
        assert!(hits.cup.is_some());
        assert!(hits.hand.is_none());
        let reach = RectF::new(40.0, 60.0, 60.0, 80.0).inflate(skin.logical_margin());
        assert_eq!(hits.bounds().unwrap().intersection(&reach), hits.bounds());
        let can = DrawParams { held: Some(HeldProp::WateringCan), ..p };
        assert!(skin.hit_regions(feet, &can).cup.is_none());
        let hidden = DrawParams { expr: ExpressionParams { hands: Hands::CoverFace, ..neutral() }, ..p };
        assert!(skin.hit_regions(feet, &hidden).cup.is_none());
        assert!(skin.hit_regions(feet, &params(Pose::HighFive)).hand.is_some());
        let a = skin.anchors(feet, &p);
        assert!(a.head_top.dist(PointF::new(50.0, 60.0)) < 0.01);
        assert!(a.cup.x > 50.0);
        let flipped = skin.anchors(feet, &DrawParams { flip_x: true, ..p });
        assert!(flipped.cup.x < 50.0);
        let hung = skin.anchors(feet, &params(Pose::Hang));
        assert!(hung.head_top.y > feet.y + 19.0, "hanging head is below the feet");
        let big = skin.anchors(feet, &DrawParams { scale: 2.0, ..p });
        assert!((big.head_w - 2.0 * a.head_w).abs() < 1e-3);
    }

    /// Synthetic skin frames: a rounded blob whose color and face tell the state apart.
    fn sample_frame(state: SkinState, n: usize) -> Vec<u8> {
        use crate::render::{circle, ellipse, fill, rgba, stroke};
        let mut pm = Pixmap::new(64, 80).unwrap();
        let body = match state {
            SkinState::Peek => rgba(150, 200, 120, 255),
            SkinState::Idle => rgba(110, 180, 250, 255),
            SkinState::Talk => rgba(90, 160, 240, 255),
            SkinState::Happy => rgba(250, 200, 80, 255),
            SkinState::Pout => rgba(240, 120, 120, 255),
            SkinState::Leave => rgba(180, 160, 230, 255),
        };
        let bob = n as f32 * 2.0;
        let ts = Transform::identity();
        let mut m = pm.as_mut();
        if let Some(p) = ellipse(32.0, 50.0 - bob, 26.0, 28.0) {
            fill(&mut m, &p, body, ts);
            stroke(&mut m, &p, rgba(40, 60, 90, 255), 2.5, ts);
        }
        for x in [24.0, 40.0] {
            if let Some(p) = circle(x, 44.0 - bob, 3.5) {
                fill(&mut m, &p, rgba(30, 30, 40, 255), ts);
            }
        }
        let mouth = if n % 2 == 1 && state == SkinState::Talk { 4.0 } else { 1.5 };
        if let Some(p) = ellipse(32.0, 56.0 - bob, 4.0, mouth) {
            fill(&mut m, &p, rgba(120, 40, 50, 255), ts);
        }
        let mut straight = pm.data().to_vec();
        for px in straight.chunks_exact_mut(4) {
            let a = px[3] as u32;
            for c in &mut px[..3] {
                if let Some(v) = (*c as u32 * 255 + a / 2).checked_div(a) {
                    *c = v.min(255) as u8;
                }
            }
        }
        straight
    }

    #[test]
    #[ignore]
    fn render_sheet() {
        use crate::render::{paint, rgba};
        let dir = TempSkin::new("sheet");
        dir.manifest("fps = 6.0\nanchor = [32.0, 78.0]\n");
        for state in SkinState::ALL {
            for n in 0..2 {
                dir.png(&format!("{}_{n}.png", state.as_str()), 64, 80, png::ColorType::Rgba, &sample_frame(state, n));
            }
        }
        let skin = PngSkin::load(&dir.0).unwrap();
        let cell = 150.0;
        let mut sheet = Pixmap::new((cell * 6.0) as u32, (cell * 2.0 + 40.0) as u32).unwrap();
        sheet.fill(rgba(236, 240, 244, 255));
        for (i, state) in SkinState::ALL.into_iter().enumerate() {
            let feet = PointF::new(cell * (i as f32 + 0.5), cell - 4.0);
            skin.draw_state(&mut sheet.as_mut(), feet, &params(Pose::Stand), state);
        }
        let variants = [
            DrawParams { flip_x: true, t: 0.2, ..params(Pose::Stand) },
            DrawParams { rotation: 0.35, ..params(Pose::Stand) },
            params(Pose::Squashed { amount: 0.8 }),
            params(Pose::Puddle { regroup: 0.2 }),
            DrawParams { plumpness: 0.8, ..params(Pose::Stand) },
            DrawParams { dissolve: 0.5, ..params(Pose::Stand) },
        ];
        for (i, p) in variants.iter().enumerate() {
            let feet = PointF::new(cell * (i as f32 + 0.5), cell * 2.0 - 4.0);
            skin.draw_state(&mut sheet.as_mut(), feet, p, SkinState::Idle);
            let hits = skin.hit_regions(feet, p);
            for r in [hits.head, hits.body, hits.cup].into_iter().flatten() {
                if let Some(path) = crate::render::rounded_rect(&r, 0.0) {
                    crate::render::stroke(&mut sheet.as_mut(), &path, rgba(230, 60, 60, 160), 1.0, Transform::identity());
                }
            }
        }
        let hang_feet = PointF::new(cell * 0.5, cell * 2.0 + 2.0);
        let band = tiny_skia::Rect::from_xywh(0.0, cell * 2.0, cell * 6.0, 40.0).unwrap();
        sheet.fill_rect(band, &paint(rgba(200, 205, 210, 255)), Transform::identity(), None);
        skin.draw_state(&mut sheet.as_mut(), hang_feet, &DrawParams { scale: 0.4, ..params(Pose::Hang) }, SkinState::Peek);
        if let Ok(Some(path)) = crate::render::save_png_sheet(&sheet, "skin_states") {
            println!("{}", path.display());
        }
    }
}
