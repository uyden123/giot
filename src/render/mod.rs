//! Pure tiny-skia drawing. Thin shared helpers used by every art module live here; submodules hold the art.

pub mod cards;
pub mod garden;
pub mod house;
pub mod kit;
pub mod particles;
pub mod postcard;
pub mod props;
pub mod stickers;
pub mod text;
pub mod tray_icon;

use crate::geom::RectF;
use std::path::PathBuf;
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, PixmapMut, Rect, Stroke, Transform};

pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::from_rgba8(r, g, b, a)
}

/// Anti-aliased solid paint.
pub fn paint(color: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color);
    p.anti_alias = true;
    p
}

pub fn circle(cx: f32, cy: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(cx, cy, r)
}

pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
    Rect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0).and_then(PathBuilder::from_oval)
}

pub fn rounded_rect(r: &RectF, radius: f32) -> Option<Path> {
    let rad = radius.min(r.width() * 0.5).min(r.height() * 0.5).max(0.0);
    let mut pb = PathBuilder::new();
    pb.move_to(r.left + rad, r.top);
    pb.line_to(r.right - rad, r.top);
    pb.quad_to(r.right, r.top, r.right, r.top + rad);
    pb.line_to(r.right, r.bottom - rad);
    pb.quad_to(r.right, r.bottom, r.right - rad, r.bottom);
    pb.line_to(r.left + rad, r.bottom);
    pb.quad_to(r.left, r.bottom, r.left, r.bottom - rad);
    pb.line_to(r.left, r.top + rad);
    pb.quad_to(r.left, r.top, r.left + rad, r.top);
    pb.close();
    pb.finish()
}

pub fn fill(pm: &mut PixmapMut<'_>, path: &Path, color: Color, ts: Transform) {
    pm.fill_path(path, &paint(color), FillRule::Winding, ts, None);
}

pub fn stroke(pm: &mut PixmapMut<'_>, path: &Path, color: Color, width: f32, ts: Transform) {
    let s = Stroke { width, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Stroke::default() };
    pm.stroke_path(path, &paint(color), &s, ts, None);
}

/// tiny-skia premultiplied RGBA -> GDI premultiplied BGRA (swap R and B). `dst.len() == src.len()`.
pub fn rgba_to_bgra(src: &[u8], dst: &mut [u8]) {
    for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = s[3];
    }
}

/// Clears pixels outside `keep_inside` and inside `cut_out` (layer px).
/// Used for peeking from screen edges (draw only inside the monitor) and hiding behind a window (draw only outside its frame).
pub fn clip_layer(pm: &mut PixmapMut<'_>, keep_inside: Option<RectF>, cut_out: Option<RectF>) {
    if keep_inside.is_none() && cut_out.is_none() {
        return;
    }
    let w = pm.width() as usize;
    let data = pm.data_mut();
    for (i, px) in data.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
        let p = crate::geom::PointF::new(x, y);
        let outside = keep_inside.is_some_and(|r| !r.contains(p));
        let inside_cut = cut_out.is_some_and(|r| r.contains(p));
        if outside || inside_cut {
            px.fill(0);
        }
    }
}

/// Review sheet: writes `pm` as `$GIOT_SHEET_DIR/<name>.png` (straight alpha); `Ok(None)` when the variable is unset.
/// Every art module ships an in-module `#[test] #[ignore]` that draws its pieces through this; tests/render_sheet.rs assembles the full sheet.
pub fn save_png_sheet(pm: &Pixmap, name: &str) -> Result<Option<PathBuf>, String> {
    let Some(dir) = std::env::var_os("GIOT_SHEET_DIR") else { return Ok(None) };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{name}.png"));
    let mut rgba = pm.data().to_vec();
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut px[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    let file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), pm.width(), pm.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(&rgba).map_err(|e| e.to_string())?;
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_is_skipped_without_dir() {
        if std::env::var_os("GIOT_SHEET_DIR").is_none() {
            assert_eq!(save_png_sheet(&Pixmap::new(2, 2).unwrap(), "probe"), Ok(None));
        }
    }

    #[test]
    fn swaps_red_and_blue_only() {
        let src = [10u8, 20, 30, 40, 1, 2, 3, 4];
        let mut dst = [0u8; 8];
        rgba_to_bgra(&src, &mut dst);
        assert_eq!(dst, [30, 20, 10, 40, 3, 2, 1, 4]);
    }

    #[test]
    fn clip_clears_outside() {
        let mut pm = tiny_skia::Pixmap::new(4, 1).unwrap();
        pm.fill(Color::WHITE);
        clip_layer(&mut pm.as_mut(), Some(RectF::new(0.0, 0.0, 2.0, 1.0)), None);
        assert_eq!(pm.data()[3], 255);
        assert_eq!(pm.data()[11], 0);
    }
}
