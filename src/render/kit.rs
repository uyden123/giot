//! Shared art kit (docs/arch/architecture.md § Art kit, light and grade): the one light every surface is lit by, the shadow and glow colors,
//! and soft shapes made from gradient falloff, since tiny-skia has no blur. Art modules take their light and shadow from here
//! instead of inventing their own.

use crate::geom::PointF;
use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, PixmapMut, Point, RadialGradient, Shader, SpreadMode, Stroke, Transform};

/// Direction light comes from (unit vector, y down): the upper left.
pub const LIGHT: (f32, f32) = (-0.6, -0.8);
/// Shadows lean cool blue-violet instead of gray, so they read as shade on any desktop color.
pub const SHADOW_TINT: [u8; 3] = [38, 44, 92];
/// Strength of a contact shadow under a standing actor at rest.
pub const CONTACT_ALPHA: f32 = 0.42;

pub fn rgb(c: [u8; 3], alpha: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// `c` with its alpha scaled by `k`.
pub fn fade(c: Color, k: f32) -> Color {
    let mut c = c;
    c.apply_opacity(k.clamp(0.0, 1.0));
    c
}

/// Linear mix of two colors (alpha included).
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let l = |x: f32, y: f32| x + (y - x) * t;
    Color::from_rgba(l(a.red(), b.red()), l(a.green(), b.green()), l(a.blue(), b.blue()), l(a.alpha(), b.alpha())).unwrap_or(a)
}

/// A color darkened toward the shadow tint (`k` 0 = unchanged .. 1 = the tint).
pub fn shade(c: Color, k: f32) -> Color {
    let t = rgb(SHADOW_TINT, c.alpha());
    mix(c, t, k)
}

/// A color lifted toward white (`k` 0 = unchanged .. 1 = white).
pub fn lift(c: Color, k: f32) -> Color {
    mix(c, Color::from_rgba(1.0, 1.0, 1.0, c.alpha()).unwrap_or(c), k)
}

fn fill_unit_circle(pm: &mut PixmapMut<'_>, shader: Shader<'_>, ts: Transform) {
    if let Some(path) = PathBuilder::from_circle(0.0, 0.0, 1.0) {
        let paint = Paint { shader, anti_alias: true, ..Paint::default() };
        pm.fill_path(&path, &paint, FillRule::Winding, ts, None);
    }
}

/// Soft shadow on the ground under something resting at (cx, cy): an ellipse `rx` by `ry` that fades out from its middle.
pub fn contact_shadow(pm: &mut PixmapMut<'_>, ts: Transform, cx: f32, cy: f32, rx: f32, ry: f32, strength: f32) {
    if strength <= 0.01 || rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let a = strength.clamp(0.0, 1.0);
    let stops = vec![
        GradientStop::new(0.0, rgb(SHADOW_TINT, a)),
        GradientStop::new(0.45, rgb(SHADOW_TINT, 0.72 * a)),
        GradientStop::new(1.0, rgb(SHADOW_TINT, 0.0)),
    ];
    if let Some(shader) = RadialGradient::new(Point::zero(), Point::zero(), 1.0, stops, SpreadMode::Pad, Transform::identity()) {
        fill_unit_circle(pm, shader, ts.pre_translate(cx, cy).pre_scale(rx, ry));
    }
}

/// Drop shadow of a sheet of paper (bubble, card) lifted `s`-scaled px off the desktop: a faint copy of `path` nudged down, its edge
/// softened by wider, fainter strokes.
pub fn paper_shadow(pm: &mut PixmapMut<'_>, path: &tiny_skia::Path, ts: Transform, s: f32) {
    let below = ts.pre_translate(0.0, PAPER_SHADOW_DY * s);
    let paint = |alpha: u8| Paint { shader: Shader::SolidColor(Color::from_rgba8(PAPER_SHADOW[0], PAPER_SHADOW[1], PAPER_SHADOW[2], alpha)), anti_alias: true, ..Paint::default() };
    pm.fill_path(path, &paint(PAPER_SHADOW_ALPHA), FillRule::Winding, below, None);
    for (half, alpha) in PAPER_SHADOW_RINGS {
        pm.stroke_path(path, &paint(alpha), &Stroke { width: 2.0 * half * s, ..Stroke::default() }, below, None);
    }
}

/// Room `paper_shadow` needs around its path, in logical px.
pub const PAPER_SHADOW_REACH: f32 = 7.0;
const PAPER_SHADOW: [u8; 3] = [25, 55, 95];
const PAPER_SHADOW_ALPHA: u8 = 28;
const PAPER_SHADOW_DY: f32 = 2.0;
/// Half-widths of the rings that soften the shadow's edge (tiny-skia has no blur), and their alphas.
const PAPER_SHADOW_RINGS: [(f32, u8); 2] = [(2.0, 17), (4.2, 8)];

/// A soft round spot of `color` at (cx, cy) fading out by radius `r`, built from stacked solid discs. It costs a fraction of a
/// gradient (tiny-skia runs gradients through its slow pipeline), so it is the soft shape for art redrawn every frame; the caller
/// keeps the spot inside its shape, since nothing clips it.
pub fn soft_spot(pm: &mut PixmapMut<'_>, ts: Transform, cx: f32, cy: f32, r: f32, color: Color) {
    const DISCS: usize = 6;
    if r <= 0.0 || color.alpha() <= 0.004 {
        return;
    }
    let each = 1.0 - (1.0 - color.alpha().min(0.99)).powf(1.0 / DISCS as f32);
    let mut c = color;
    c.set_alpha(each);
    let paint = Paint { shader: Shader::SolidColor(c), anti_alias: true, ..Paint::default() };
    for i in 0..DISCS {
        if let Some(disc) = PathBuilder::from_circle(cx, cy, r * (DISCS - i) as f32 / DISCS as f32) {
            pm.fill_path(&disc, &paint, FillRule::Winding, ts, None);
        }
    }
}

/// Light bloom around (cx, cy): `color` at `alpha` in the middle falling to nothing at radius `r`. The stand-in for a blur.
pub fn glow(pm: &mut PixmapMut<'_>, ts: Transform, cx: f32, cy: f32, r: f32, color: [u8; 3], alpha: f32) {
    if alpha <= 0.01 || r <= 0.0 {
        return;
    }
    let stops = vec![
        GradientStop::new(0.0, rgb(color, alpha)),
        GradientStop::new(0.35, rgb(color, 0.45 * alpha)),
        GradientStop::new(1.0, rgb(color, 0.0)),
    ];
    if let Some(shader) = RadialGradient::new(Point::zero(), Point::zero(), 1.0, stops, SpreadMode::Pad, Transform::identity()) {
        fill_unit_circle(pm, shader, ts.pre_translate(cx, cy).pre_scale(r, r));
    }
}

/// Paint for a ball of radius `r` at (cx, cy) lit by `LIGHT`: `lit` near the light, `mid` across, `dark` on the far rim.
pub fn sphere_shader(cx: f32, cy: f32, r: f32, lit: Color, mid: Color, dark: Color) -> Shader<'static> {
    let focus = Point::from_xy(cx + LIGHT.0 * 0.42 * r, cy + LIGHT.1 * 0.42 * r);
    let stops = vec![GradientStop::new(0.0, lit), GradientStop::new(0.55, mid), GradientStop::new(1.0, dark)];
    RadialGradient::new(focus, Point::from_xy(cx, cy), 1.25 * r, stops, SpreadMode::Pad, Transform::identity()).unwrap_or(Shader::SolidColor(mid))
}

/// A round-capped stroke from `a` to `b`, `width` wide, shaded across its width as a cylinder lit by `LIGHT`: a `mid` stroke with a
/// `dark` band on the far side and a `lit` band on the near one (solid bands, cheap enough for limbs redrawn every frame).
#[allow(clippy::too_many_arguments)]
pub fn shaded_stroke(pm: &mut PixmapMut<'_>, ts: Transform, a: PointF, b: PointF, width: f32, lit: Color, mid: Color, dark: Color) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = (dx * dx + dy * dy).sqrt();
    let (mut nx, mut ny) = if len > 0.001 { (-dy / len, dx / len) } else { (0.0, 1.0) };
    if nx * LIGHT.0 + ny * LIGHT.1 < 0.0 {
        (nx, ny) = (-nx, -ny);
    }
    for (color, w, off) in [(mid, 1.0, 0.0), (fade(dark, 0.85), 0.4, -0.28), (lit, 0.34, 0.24)] {
        let mut pb = PathBuilder::new();
        pb.move_to(a.x + nx * off * width, a.y + ny * off * width);
        pb.line_to(b.x + nx * off * width, b.y + ny * off * width);
        let Some(path) = pb.finish() else { return };
        let stroke = Stroke { width: w * width, line_cap: tiny_skia::LineCap::Round, ..Stroke::default() };
        let paint = Paint { shader: Shader::SolidColor(color), anti_alias: true, ..Paint::default() };
        pm.stroke_path(&path, &paint, &stroke, ts, None);
    }
}

/// Time-of-day color grade (docs/arch/architecture.md § Art kit, light and grade): a per-channel multiplier over drawn pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    pub mul: [f32; 3],
}

impl Grade {
    pub const NEUTRAL: Grade = Grade { mul: [1.0, 1.0, 1.0] };

    /// The grade for a time of day in minutes after midnight: cool morning, neutral midday, golden late afternoon, dim blue night.
    pub fn at(minute_of_day: u32) -> Grade {
        const KEYS: [(f32, [f32; 3]); 7] = [
            (0.0, [0.9, 0.92, 1.0]),
            (420.0, [0.97, 0.99, 1.03]),
            (600.0, [1.0, 1.0, 1.0]),
            (930.0, [1.0, 1.0, 1.0]),
            (1050.0, [1.05, 0.99, 0.93]),
            (1170.0, [0.92, 0.93, 1.0]),
            (1440.0, [0.9, 0.92, 1.0]),
        ];
        let m = (minute_of_day % 1440) as f32;
        let i = KEYS.iter().rposition(|k| k.0 <= m).unwrap_or(0).min(KEYS.len() - 2);
        let (a, b) = (KEYS[i], KEYS[i + 1]);
        let t = ((m - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        Grade { mul: [0, 1, 2].map(|c| a.1[c] + (b.1[c] - a.1[c]) * t) }
    }

    /// The grade with a faint seasonal accent on top: warm red-gold over Tết week, cool in winter, a touch of sun in summer.
    pub fn seasoned(self, date: crate::time::Date) -> Grade {
        use crate::seasonal::{flags, year_season, YearSeason};
        let accent = if flags(date).tet {
            [1.04, 1.0, 0.95]
        } else {
            match year_season(date) {
                YearSeason::Winter => [0.98, 0.99, 1.03],
                YearSeason::Summer => [1.02, 1.01, 0.98],
                YearSeason::Spring | YearSeason::Autumn => [1.0, 1.0, 1.0],
            }
        };
        Grade { mul: [0, 1, 2].map(|c| self.mul[c] * accent[c]) }
    }

    /// Applies the grade in place to premultiplied RGBA pixels (a channel never exceeds its alpha).
    pub fn apply(&self, pm: &mut PixmapMut<'_>) {
        if *self == Grade::NEUTRAL {
            return;
        }
        let m = self.mul.map(|k| (k.max(0.0) * 256.0) as u32);
        for px in pm.data_mut().chunks_exact_mut(4) {
            let a = px[3] as u32;
            if a == 0 {
                continue;
            }
            for c in 0..3 {
                px[c] = ((px[c] as u32 * m[c]) >> 8).min(a) as u8;
            }
        }
    }
}

/// Fills `path` with `shader` (interior lighting clipped by the shape itself, so no mask is needed).
pub fn fill_with(pm: &mut PixmapMut<'_>, path: &tiny_skia::Path, shader: Shader<'_>, ts: Transform) {
    let paint = Paint { shader, anti_alias: true, ..Paint::default() };
    pm.fill_path(path, &paint, FillRule::Winding, ts, None);
}

/// Fills `path` with a vertical depth gradient: clear at `top` down to `deep` at `bottom`. `upright` maps the gradient into the
/// path's space, so a rotated shape still darkens toward the screen's bottom.
pub fn depth_fill(pm: &mut PixmapMut<'_>, path: &tiny_skia::Path, ts: Transform, upright: Transform, top: f32, bottom: f32, deep: Color) {
    let stops = vec![GradientStop::new(0.0, fade(deep, 0.0)), GradientStop::new(1.0, deep)];
    if let Some(shader) = LinearGradient::new(Point::from_xy(0.0, top), Point::from_xy(0.0, bottom), stops, SpreadMode::Pad, upright) {
        fill_with(pm, path, shader, ts);
    }
}

/// Inside `path`, a pool of `color` at (cx, cy) fading out by radius `r` (light passing through water, a lit cheek).
#[allow(clippy::too_many_arguments)]
pub fn inner_glow(pm: &mut PixmapMut<'_>, path: &tiny_skia::Path, ts: Transform, upright: Transform, cx: f32, cy: f32, r: f32, color: Color) {
    let stops = vec![GradientStop::new(0.0, color), GradientStop::new(0.5, fade(color, 0.45)), GradientStop::new(1.0, fade(color, 0.0))];
    let c = Point::from_xy(cx, cy);
    if let Some(shader) = RadialGradient::new(c, c, r, stops, SpreadMode::Pad, upright) {
        fill_with(pm, path, shader, ts);
    }
}

/// Strokes `path` with a gradient along the light: `lit` on the side facing `LIGHT`, `dark` on the far side, over `extent` around (cx, cy).
#[allow(clippy::too_many_arguments)]
pub fn lit_outline(pm: &mut PixmapMut<'_>, path: &tiny_skia::Path, ts: Transform, upright: Transform, center: (f32, f32), extent: f32, width: f32, lit: Color, dark: Color) {
    let (cx, cy) = center;
    let from = Point::from_xy(cx + LIGHT.0 * extent, cy + LIGHT.1 * extent);
    let to = Point::from_xy(cx - LIGHT.0 * extent, cy - LIGHT.1 * extent);
    let stops = vec![GradientStop::new(0.0, lit), GradientStop::new(0.5, mix(lit, dark, 0.6)), GradientStop::new(1.0, dark)];
    let shader = LinearGradient::new(from, to, stops, SpreadMode::Pad, upright).unwrap_or(Shader::SolidColor(dark));
    let paint = Paint { shader, anti_alias: true, ..Paint::default() };
    let stroke = Stroke { width, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Stroke::default() };
    pm.stroke_path(path, &paint, &stroke, ts, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    #[test]
    fn light_is_a_unit_vector_from_the_upper_left() {
        assert!((LIGHT.0 * LIGHT.0 + LIGHT.1 * LIGHT.1 - 1.0).abs() < 1e-4);
        assert!(LIGHT.0 < 0.0 && LIGHT.1 < 0.0);
    }

    #[test]
    fn contact_shadow_is_darkest_in_the_middle_and_stays_in_its_ellipse() {
        let mut pm = Pixmap::new(100, 40).unwrap();
        contact_shadow(&mut pm.as_mut(), Transform::identity(), 50.0, 20.0, 40.0, 10.0, 0.5);
        let a = |x: u32, y: u32| pm.pixel(x, y).unwrap().alpha();
        assert!(a(50, 20) > a(80, 20));
        assert_eq!(a(5, 20), 0);
        assert_eq!(a(50, 2), 0);
    }

    #[test]
    fn grade_is_neutral_at_midday_and_warm_late_afternoon() {
        assert_eq!(Grade::at(12 * 60), Grade::NEUTRAL);
        let g = Grade::at(17 * 60 + 30);
        assert!(g.mul[0] > g.mul[2]);
        let night = Grade::at(23 * 60);
        assert!(night.mul[2] > night.mul[0]);
    }

    #[test]
    fn tet_warms_the_grade_and_winter_cools_it() {
        use crate::time::Date;
        let noon = Grade::at(12 * 60);
        let tet = noon.seasoned(Date { year: 2027, month: 2, day: 6 });
        assert!(tet.mul[0] > tet.mul[2]);
        let winter = noon.seasoned(Date { year: 2026, month: 12, day: 10 });
        assert!(winter.mul[2] > winter.mul[0]);
        assert_eq!(noon.seasoned(Date { year: 2026, month: 4, day: 10 }), Grade::NEUTRAL);
    }

    #[test]
    fn grade_keeps_premultiplied_channels_under_alpha() {
        let mut pm = Pixmap::new(1, 1).unwrap();
        pm.fill(Color::from_rgba8(200, 200, 200, 128));
        Grade { mul: [1.5, 1.0, 0.5] }.apply(&mut pm.as_mut());
        let p = pm.pixel(0, 0).unwrap();
        assert!(p.red() <= p.alpha() && p.blue() < p.green());
    }
}
