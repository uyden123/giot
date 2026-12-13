//! Tray icon art: a glass whose water level rises with today's progress, a small "z" outside work hours.
//! Drawn at the exact `GetSystemMetricsForDpi(SM_CXSMICON)` size (16/20/24/32...).
//! Every shape is whole-pixel spans (pixel art), so edges stay crisp at 16 px instead of blurring into anti-aliasing.

use super::{paint, rgba};
use tiny_skia::{Color, Pixmap, Rect, Transform};

/// Sizes outside this range are clamped; 256 covers `SM_CXSMICON` at every Windows scaling step.
pub const MIN_SIZE_PX: u32 = 1;
pub const MAX_SIZE_PX: u32 = 256;

/// `fill` = cups_today / goal clamped to 0..=1; `sleeping` = outside work hours.
pub fn draw(size_px: u32, fill: f32, sleeping: bool) -> Pixmap {
    let n = size_px.clamp(MIN_SIZE_PX, MAX_SIZE_PX);
    let fill = if fill.is_finite() { fill.clamp(0.0, 1.0) } else { 0.0 };
    let mut pm = Pixmap::new(n, n).expect("tray icon size is clamped to a valid pixmap size");
    let mut px = Pixels { pm: &mut pm };
    let z = sleeping.then(|| ZMark::for_size(n));
    if let Some(z) = &z {
        z.paint(&mut px, Layer::Halo);
    }
    draw_glass(&mut px, &Glass::for_size(n), fill);
    if let Some(z) = &z {
        z.paint(&mut px, Layer::Ink);
    }
    pm
}

struct Pixels<'a> {
    pm: &'a mut Pixmap,
}

impl Pixels<'_> {
    fn span(&mut self, x0: i32, x1: i32, y: i32, color: Color) {
        self.rect(x0, y, x1 - x0, 1, color);
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        if let Some(r) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) {
            self.pm.fill_rect(r, &paint(color), Transform::identity(), None);
        }
    }
}

/// Glass geometry in whole pixels for one icon size.
struct Glass {
    /// Outer left / right (exclusive) edges at the rim.
    left: i32,
    right: i32,
    /// Inward step of each side from rim to foot.
    taper: i32,
    /// Rim row and the row past the foot.
    top: i32,
    bottom: i32,
    wall: i32,
    /// Foot rows (outline included).
    base: i32,
}

impl Glass {
    fn for_size(n: u32) -> Glass {
        let u = n as f32 / 16.0;
        let at = |v: f32| (v * u).round() as i32;
        let n = n as i32;
        Glass {
            left: at(1.0),
            right: at(11.0).max(at(1.0) + 3),
            taper: at(1.5).max(1),
            top: at(3.0),
            bottom: n - at(0.5),
            wall: (u * 0.9).round().max(1.0) as i32,
            base: (u * 0.9).round().max(1.0) as i32 + at(1.0).max(1),
        }
    }

    /// Outer edges of row `y`: the sides step inward toward the foot.
    fn edges(&self, y: i32) -> (i32, i32) {
        let span = (self.bottom - 1 - self.top).max(1) as f32;
        let step = ((y - self.top) as f32 / span * self.taper as f32).round() as i32;
        (self.left + step, self.right - step)
    }

    /// Rows strictly between the rim and the foot.
    fn inner_rows(&self) -> i32 {
        (self.bottom - self.base - self.top - 1).max(0)
    }
}

fn draw_glass(px: &mut Pixels<'_>, g: &Glass, fill: f32) {
    let outline = rgba(24, 74, 140, 255);
    let glass = rgba(226, 242, 255, 215);
    let rim = rgba(176, 214, 246, 255);
    let foot = rgba(160, 205, 240, 255);
    let water = rgba(40, 145, 250, 255);
    let surface = rgba(150, 212, 255, 255);
    let shine = rgba(255, 255, 255, 170);
    let rows = g.inner_rows();
    let water_rows = water_row_count(fill, rows);
    let water_top = g.bottom - g.base - water_rows;
    for y in g.top..g.bottom {
        let (l, r) = g.edges(y);
        let inner = (l + g.wall, r - g.wall);
        if y >= g.bottom - g.base {
            let color = if y == g.bottom - 1 { outline } else { foot };
            px.span(l, r, y, outline);
            px.span(inner.0, inner.1, y, color);
            continue;
        }
        px.span(l, l + g.wall, y, outline);
        px.span(r - g.wall, r, y, outline);
        let color = if y == g.top {
            rim
        } else if y == water_top && water_rows >= 2 {
            surface
        } else if y >= water_top {
            water
        } else {
            glass
        };
        px.span(inner.0, inner.1, y, color);
    }
    if g.right - g.left >= 12 {
        let shine_end = g.top + 1 + (rows as f32 * 0.65).round() as i32;
        for y in g.top + 2..shine_end {
            let (l, _) = g.edges(y);
            px.span(l + g.wall + 1, l + g.wall + 2, y, shine);
        }
    }
}

/// Any positive fill shows at least one row, so the first cup of a large goal still changes the icon.
fn water_row_count(fill: f32, rows: i32) -> i32 {
    if fill <= 0.0 {
        return 0;
    }
    ((fill * rows as f32).round() as i32).max(1).min(rows)
}

/// Pixel "z" in the top-right corner. Its light halo is painted under the glass so it only separates the z from the taskbar (light or dark), never eats into the glass outline.
struct ZMark {
    x0: i32,
    side: usize,
    mask: Vec<bool>,
}

enum Layer {
    Halo,
    Ink,
}

impl ZMark {
    fn for_size(n: u32) -> ZMark {
        let u = n as f32 / 16.0;
        let size = ((5.0 * u).round() as i32).max(3);
        let thick = ((0.8 * u).round() as i32).max(1);
        let side = (size + 2) as usize;
        let mut mask = vec![false; side * side];
        for r in 0..size {
            let (from, width) = if r < thick || r >= size - thick {
                (0, size)
            } else {
                (((size - 1 - r) * (size - thick)) / (size - 1).max(1), thick)
            };
            for c in from..from + width {
                if let Some(m) = mask.get_mut((r + 1) as usize * side + (c + 1) as usize) {
                    *m = true;
                }
            }
        }
        ZMark { x0: n as i32 - size, side, mask }
    }

    fn lit(&self, x: i32, y: i32) -> bool {
        let side = self.side as i32;
        (0..side).contains(&x) && (0..side).contains(&y) && self.mask.get((y * side + x) as usize).copied().unwrap_or(false)
    }

    fn paint(&self, px: &mut Pixels<'_>, layer: Layer) {
        let side = self.side as i32;
        for y in 0..side {
            for x in 0..side {
                let paint = match layer {
                    Layer::Ink => self.lit(x, y).then(|| rgba(70, 52, 150, 255)),
                    Layer::Halo => (-1..=1)
                        .any(|dy| (-1..=1).any(|dx| self.lit(x + dx, y + dy)))
                        .then(|| rgba(255, 255, 255, 240)),
                };
                if let Some(color) = paint {
                    px.rect(self.x0 + x - 1, y - 1, 1, 1, color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [u32; 6] = [16, 20, 24, 32, 40, 48];

    /// Indices of pixels that differ from the empty glass.
    fn water_pixels(size: u32, fill: f32) -> Vec<usize> {
        let empty = draw(size, 0.0, false);
        let full = draw(size, fill, false);
        empty.data().chunks_exact(4).zip(full.data().chunks_exact(4)).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect()
    }

    #[test]
    fn icon_has_the_requested_size_and_clamps_extremes() {
        for size in SIZES {
            let pm = draw(size, 0.5, false);
            assert_eq!((pm.width(), pm.height()), (size, size));
        }
        assert_eq!(draw(0, 0.5, true).width(), MIN_SIZE_PX);
        assert_eq!(draw(10_000, 0.5, true).width(), MAX_SIZE_PX);
    }

    #[test]
    fn water_level_rises_monotonically_with_fill() {
        for size in SIZES {
            let mut previous: Vec<usize> = Vec::new();
            for step in 0..=40 {
                let fill = step as f32 / 40.0;
                let now = water_pixels(size, fill);
                assert!(now.len() >= previous.len(), "size {size}: fewer water pixels at fill {fill}");
                assert!(previous.iter().all(|i| now.binary_search(i).is_ok()), "size {size}: water vanished at fill {fill}");
                previous = now;
            }
            assert!(water_pixels(size, 0.5).len() > water_pixels(size, 0.15).len());
            assert!(water_pixels(size, 1.0).len() > water_pixels(size, 0.5).len());
            for tiny in [f32::MIN_POSITIVE, 0.001, 1.0 / 30.0, 0.05] {
                assert!(!water_pixels(size, tiny).is_empty(), "size {size}: fill {tiny} looks like an empty glass");
            }
        }
    }

    #[test]
    fn water_rises_from_the_bottom() {
        for size in SIZES {
            let rows = |fill: f32| water_pixels(size, fill).iter().map(|i| i / size as usize).collect::<Vec<_>>();
            let low = rows(0.3);
            let high = rows(0.9);
            let top = |r: &[usize]| r.iter().copied().min().unwrap_or(usize::MAX);
            assert!(top(&high) < top(&low), "size {size}");
            assert!(low.iter().all(|&y| y > size as usize / 2), "size {size}: 30% water reaches the upper half");
        }
    }

    #[test]
    fn out_of_range_fill_is_clamped() {
        for size in [16, 32] {
            assert_eq!(draw(size, -2.0, false).data(), draw(size, 0.0, false).data());
            assert_eq!(draw(size, 3.0, false).data(), draw(size, 1.0, false).data());
            assert_eq!(draw(size, f32::NAN, false).data(), draw(size, 0.0, false).data());
        }
    }

    #[test]
    fn sleeping_adds_a_z_in_the_top_right_corner_only() {
        for size in SIZES {
            for fill in [0.0, 0.6, 1.0] {
                let awake = draw(size, fill, false);
                let asleep = draw(size, fill, true);
                let changed: Vec<(u32, u32)> = awake
                    .data()
                    .chunks_exact(4)
                    .zip(asleep.data().chunks_exact(4))
                    .enumerate()
                    .filter(|(_, (a, b))| a != b)
                    .map(|(i, _)| (i as u32 % size, i as u32 / size))
                    .collect();
                assert!(changed.len() >= 5, "size {size}: no z drawn");
                assert!(changed.iter().all(|&(x, y)| x >= size / 2 && y < size / 2), "size {size}: z leaves the corner");
            }
        }
    }

    #[test]
    fn glass_is_opaque_enough_to_read_on_any_taskbar() {
        for size in SIZES {
            let pm = draw(size, 0.0, false);
            let solid = pm.data().chunks_exact(4).filter(|p| p[3] >= 200).count();
            let area = (size * size) as usize;
            assert!(solid * 3 > area, "size {size}: only {solid} solid pixels");
        }
    }

    /// Nearest-neighbor enlargement so single pixels are visible on the review sheet.
    fn enlarge(src: &Pixmap, k: u32, bg: Color) -> Pixmap {
        let mut out = Pixmap::new(src.width() * k, src.height() * k).unwrap();
        out.fill(bg);
        let mut px = Pixels { pm: &mut out };
        for y in 0..src.height() {
            for x in 0..src.width() {
                let p = src.pixel(x, y).unwrap().demultiply();
                if p.alpha() > 0 {
                    px.rect((x * k) as i32, (y * k) as i32, k as i32, k as i32, rgba(p.red(), p.green(), p.blue(), p.alpha()));
                }
            }
        }
        out
    }

    #[test]
    #[ignore]
    fn render_sheet() {
        let fills = [0.0, 0.25, 0.5, 0.75, 1.0];
        let backgrounds = [rgba(243, 243, 243, 255), rgba(32, 32, 32, 255), rgba(0, 90, 158, 255)];
        for size in [16u32, 20, 24, 32] {
            let k = 160 / size;
            let cell = size * k + 8;
            let mut sheet = Pixmap::new(cell * fills.len() as u32 * 2 + 8, cell * backgrounds.len() as u32 + 8).unwrap();
            sheet.fill(rgba(128, 128, 128, 255));
            for (row, &bg) in backgrounds.iter().enumerate() {
                for (col, &fill) in fills.iter().enumerate() {
                    for (half, sleeping) in [false, true].into_iter().enumerate() {
                        let big = enlarge(&draw(size, fill, sleeping), k, bg);
                        let x = 8 + (col as u32 * 2 + half as u32) * cell;
                        let y = 8 + row as u32 * cell;
                        sheet.draw_pixmap(x as i32, y as i32, big.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
                    }
                }
            }
            if let Ok(Some(path)) = crate::render::save_png_sheet(&sheet, &format!("tray_icon_{size}")) {
                println!("{}", path.display());
            }
        }
        let mut actual = Pixmap::new(4 * 40 + 8, 2 * 40 + 8).unwrap();
        for (row, bg) in [rgba(243, 243, 243, 255), rgba(32, 32, 32, 255)].into_iter().enumerate() {
            let r = Rect::from_xywh(0.0, row as f32 * 44.0, actual.width() as f32, 44.0).unwrap();
            actual.fill_rect(r, &paint(bg), Transform::identity(), None);
            for (i, size) in [16u32, 20, 24, 32].into_iter().enumerate() {
                let icon = draw(size, 0.6, row == 1);
                actual.draw_pixmap(8 + i as i32 * 40, 6 + row as i32 * 44, icon.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
            }
        }
        if let Ok(Some(path)) = crate::render::save_png_sheet(&actual, "tray_icon_actual_size") {
            println!("{}", path.display());
        }
    }
}
