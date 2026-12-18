//! Text with fontdue, fonts read at runtime from `%WINDIR%\Fonts` (never embedded): UI = segoeui -> tahoma -> arial, handwriting (postcard) = segoepr -> UI. Loaded lazily, dropped by `release()` when everything hides.
//! Every string is NFC-normalized before layout (fontdue does not position combining marks). Per-glyph fallback to the next face when `lookup_glyph_index == 0`. No emoji.
//! Layout tests assert invariants (never wider than the limit, buttons inside the body), never exact break points: Segoe UI metrics differ between Windows builds.

use crate::geom::PointF;
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use tiny_skia::{Color, PixmapMut, PremultipliedColorU8};
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::{is_nfc_quick, IsNormalized, UnicodeNormalization};

/// Last resort when `WINDIR` is unset.
pub const FALLBACK_FONT_DIR: &str = r"C:\Windows\Fonts";
pub const UI_FONTS: [&str; 3] = ["segoeui.ttf", "tahoma.ttf", "arial.ttf"];
pub const UI_BOLD_FONTS: [&str; 3] = ["segoeuib.ttf", "tahomabd.ttf", "arialbd.ttf"];
pub const HAND_FONTS: [&str; 1] = ["segoepr.ttf"];

/// fontdue pre-builds outlines optimized for this em size; UI text is drawn at roughly 12-30 px.
const OUTLINE_OPTIMIZED_PX: f32 = 24.0;
/// The raster cache is dropped wholesale past this many glyphs (a bubble needs about a hundred).
const GLYPH_CACHE_MAX: usize = 1024;
/// Layout estimates used only when no font file could be read, so bubbles keep a sane size.
const NO_FONT_ADVANCE_EM: f32 = 0.5;
const NO_FONT_LINE_EM: f32 = 1.3;
const NO_FONT_ASCENT_EM: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Ui,
    UiBold,
    Hand,
}

impl Face {
    fn index(self) -> usize {
        match self {
            Face::Ui => 0,
            Face::UiBold => 1,
            Face::Hand => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub face: Face,
    /// Font size in physical px.
    pub px: f32,
    pub color: Color,
}

enum FontSource {
    File(PathBuf),
    /// Caller-provided bytes, kept so a released font can be parsed again.
    Bytes(Vec<u8>),
}

struct FontSlot {
    source: FontSource,
    font: Option<fontdue::Font>,
    /// Reading or parsing failed: not retried (a blocking read every frame) until `release`.
    failed: bool,
}

impl FontSlot {
    fn file(path: PathBuf) -> FontSlot {
        FontSlot { source: FontSource::File(path), font: None, failed: false }
    }

    fn from_bytes(bytes: Vec<u8>) -> Result<FontSlot, String> {
        let font = parse(&bytes)?;
        Ok(FontSlot { source: FontSource::Bytes(bytes), font: Some(font), failed: false })
    }

    fn get(&mut self) -> Option<&fontdue::Font> {
        if self.font.is_none() && !self.failed {
            let loaded = match &self.source {
                FontSource::File(path) => std::fs::read(path).ok().and_then(|b| parse(&b).ok()),
                FontSource::Bytes(b) => parse(b).ok(),
            };
            self.failed = loaded.is_none();
            self.font = loaded;
        }
        self.font.as_ref()
    }
}

fn parse(bytes: &[u8]) -> Result<fontdue::Font, String> {
    let settings = fontdue::FontSettings { scale: OUTLINE_OPTIMIZED_PX, load_substitutions: false, ..fontdue::FontSettings::default() };
    fontdue::Font::from_bytes(bytes, settings).map_err(str::to_string)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    slot: usize,
    index: u16,
    px_bits: u32,
}

struct Glyph {
    left: i32,
    /// Bitmap bottom relative to the baseline, positive up (fontdue `ymin`).
    bottom: i32,
    width: usize,
    height: usize,
    coverage: Vec<u8>,
}

/// One glyph of a shaped line: pen x relative to the line origin.
#[derive(Clone, Copy)]
struct Placed {
    slot: usize,
    index: u16,
    x: f32,
}

/// Lazy font set + glyph cache. Holds nothing until first use.
pub struct Fonts {
    slots: Vec<FontSlot>,
    /// Slots tried per `Face` (by `Face::index`): primary first, then per-glyph fallbacks.
    chains: [Vec<usize>; 3],
    glyphs: HashMap<GlyphKey, Glyph>,
    /// Reused between calls so measuring and drawing a line allocates nothing once warm.
    scratch: Vec<Placed>,
}

impl Default for Fonts {
    fn default() -> Fonts {
        Fonts::new()
    }
}

/// `%WINDIR%\Fonts` (Windows may live on another drive), else `FALLBACK_FONT_DIR`.
pub fn font_dir() -> PathBuf {
    std::env::var_os("WINDIR").map_or_else(|| PathBuf::from(FALLBACK_FONT_DIR), |w| PathBuf::from(w).join("Fonts"))
}

impl Fonts {
    /// Lazy system loader: nothing is read until the first measure/draw.
    pub fn new() -> Fonts {
        let dir = font_dir();
        let slots = UI_FONTS.iter().chain(&UI_BOLD_FONTS).chain(&HAND_FONTS).map(|f| FontSlot::file(dir.join(f))).collect();
        let ui: Vec<usize> = (0..UI_FONTS.len()).collect();
        let bold_start = UI_FONTS.len();
        let hand_start = bold_start + UI_BOLD_FONTS.len();
        let bold = (bold_start..hand_start).chain(ui.iter().copied()).collect();
        let hand = (hand_start..hand_start + HAND_FONTS.len()).chain(ui.iter().copied()).collect();
        Fonts { slots, chains: [ui, bold, hand], glyphs: HashMap::new(), scratch: Vec::new() }
    }

    /// Explicit faces (tests, or a caller that already holds font bytes); missing bold/hand fall back to `ui`.
    pub fn from_faces(ui: Vec<u8>, bold: Option<Vec<u8>>, hand: Option<Vec<u8>>) -> Result<Fonts, String> {
        let mut slots = vec![FontSlot::from_bytes(ui)?];
        let mut chain_for = |bytes: Option<Vec<u8>>| -> Result<Vec<usize>, String> {
            match bytes {
                None => Ok(vec![0]),
                Some(b) => {
                    slots.push(FontSlot::from_bytes(b)?);
                    Ok(vec![slots.len() - 1, 0])
                }
            }
        };
        let bold = chain_for(bold)?;
        let hand = chain_for(hand)?;
        Ok(Fonts { slots, chains: [vec![0], bold, hand], glyphs: HashMap::new(), scratch: Vec::new() })
    }

    pub fn is_loaded(&self) -> bool {
        self.slots.iter().any(|s| s.font.is_some())
    }

    /// Drops fonts and caches (idle RAM target).
    pub fn release(&mut self) {
        for slot in &mut self.slots {
            slot.font = None;
            slot.failed = false;
        }
        self.glyphs = HashMap::new();
        self.scratch = Vec::new();
    }

    /// Advance width of NFC(`text`) in px.
    pub fn measure(&mut self, face: Face, px: f32, text: &str) -> f32 {
        let text = nfc_cow(text);
        if self.primary(face).is_none() {
            return text.chars().filter(|c| !c.is_control()).count() as f32 * px * NO_FONT_ADVANCE_EM;
        }
        let mut placed = std::mem::take(&mut self.scratch);
        let width = self.shape(face, px, &text, &mut placed);
        self.scratch = placed;
        width
    }

    /// Ascent - descent + line gap, in px.
    pub fn line_height(&mut self, face: Face, px: f32) -> f32 {
        self.primary(face).and_then(|f| f.horizontal_line_metrics(px)).map_or(px * NO_FONT_LINE_EM, |m| m.new_line_size)
    }

    /// Distance from the top of a line box to its baseline, in px.
    pub fn ascent(&mut self, face: Face, px: f32) -> f32 {
        self.primary(face).and_then(|f| f.horizontal_line_metrics(px)).map_or(px * NO_FONT_ASCENT_EM, |m| m.ascent)
    }

    /// Greedy word wrap of NFC(`text`) to `max_width` px; breaks inside a word only when it alone is too wide.
    pub fn wrap(&mut self, face: Face, px: f32, text: &str, max_width: f32) -> Vec<String> {
        let text = nfc_cow(text);
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                if !line.is_empty() {
                    let kept = line.len();
                    line.push(' ');
                    line.push_str(word);
                    if self.measure(face, px, &line) <= max_width {
                        continue;
                    }
                    line.truncate(kept);
                    lines.push(std::mem::take(&mut line));
                }
                if self.measure(face, px, word) <= max_width {
                    line.push_str(word);
                } else {
                    line = self.break_word(face, px, word, max_width, &mut lines);
                }
            }
            if !line.is_empty() {
                lines.push(line);
            }
        }
        lines
    }

    /// Pushes full-width pieces of an over-long word and returns the remainder; never splits off a combining mark.
    fn break_word(&mut self, face: Face, px: f32, word: &str, max_width: f32, lines: &mut Vec<String>) -> String {
        let mut piece = String::new();
        for c in word.chars() {
            piece.push(c);
            let starts_cluster = !is_combining_mark(c);
            if starts_cluster && piece.chars().count() > 1 && self.measure(face, px, &piece) > max_width {
                piece.pop();
                lines.push(std::mem::take(&mut piece));
                piece.push(c);
            }
        }
        piece
    }

    /// Draws one line whose baseline starts at `origin` (pixmap px), alpha-blended in premultiplied space.
    pub fn draw(&mut self, pm: &mut PixmapMut<'_>, style: &TextStyle, text: &str, origin: PointF) {
        let text = nfc_cow(text);
        let mut placed = std::mem::take(&mut self.scratch);
        self.shape(style.face, style.px, &text, &mut placed);
        let color = style.color.premultiply().to_color_u8();
        let baseline = origin.y.round() as i32;
        for p in &placed {
            if let Some(g) = self.glyph(p.slot, p.index, style.px) {
                let left = (origin.x + p.x).round() as i32 + g.left;
                let top = baseline - g.bottom - g.height as i32;
                blit(pm, g, left, top, color);
            }
        }
        self.scratch = placed;
    }

    fn primary(&mut self, face: Face) -> Option<&fontdue::Font> {
        let chain = &self.chains[face.index()];
        let slot = chain.iter().copied().find(|&s| self.slots.get_mut(s).is_some_and(|slot| slot.get().is_some()))?;
        self.slots.get(slot).and_then(|s| s.font.as_ref())
    }

    /// First font in the face's chain that has a glyph for `c` (fallback fonts are loaded on first need).
    fn resolve(&mut self, face: Face, c: char) -> Option<(usize, u16)> {
        let chain = &self.chains[face.index()];
        for &slot in chain {
            let Some(font) = self.slots.get_mut(slot).and_then(FontSlot::get) else { continue };
            let index = font.lookup_glyph_index(c);
            if index != 0 {
                return Some((slot, index));
            }
        }
        None
    }

    /// Lays `text` out into `out` (glyphs missing from every font are skipped) and returns the advance width.
    fn shape(&mut self, face: Face, px: f32, text: &str, out: &mut Vec<Placed>) -> f32 {
        out.clear();
        let mut x = 0.0;
        let mut prev: Option<(usize, u16)> = None;
        for c in text.chars().filter(|c| !c.is_control()) {
            let Some((slot, index)) = self.resolve(face, c) else { continue };
            let Some(font) = self.slots.get(slot).and_then(|s| s.font.as_ref()) else { continue };
            if let Some((prev_slot, prev_index)) = prev {
                if prev_slot == slot {
                    x += font.horizontal_kern_indexed(prev_index, index, px).unwrap_or(0.0);
                }
            }
            out.push(Placed { slot, index, x });
            x += font.metrics_indexed(index, px).advance_width;
            prev = Some((slot, index));
        }
        x
    }

    fn glyph(&mut self, slot: usize, index: u16, px: f32) -> Option<&Glyph> {
        let key = GlyphKey { slot, index, px_bits: px.to_bits() };
        if !self.glyphs.contains_key(&key) {
            if self.glyphs.len() >= GLYPH_CACHE_MAX {
                self.glyphs.clear();
            }
            let font = self.slots.get(slot)?.font.as_ref()?;
            let (m, mut coverage) = font.rasterize_indexed(index, px);
            firm_up(&mut coverage);
            self.glyphs.insert(key, Glyph { left: m.xmin, bottom: m.ymin, width: m.width, height: m.height, coverage });
        }
        self.glyphs.get(&key)
    }
}

/// NFC normalization (unicode-normalization).
pub fn nfc(s: &str) -> String {
    s.nfc().collect()
}

/// `nfc` that skips the allocation for text already in NFC (every frame redraws the same lines).
fn nfc_cow(s: &str) -> Cow<'_, str> {
    match is_nfc_quick(s.chars()) {
        IsNormalized::Yes => Cow::Borrowed(s),
        _ => Cow::Owned(nfc(s)),
    }
}

/// Blending coverage linearly in sRGB leaves thin stems pale; raising it on a curve, once per cached glyph, gives them the weight
/// the system's own text has. Full and empty coverage stay put.
fn firm_up(coverage: &mut [u8]) {
    for c in coverage {
        *c = ((f32::from(*c) / 255.0).powf(STEM_GAMMA) * 255.0 + 0.5) as u8;
    }
}

const STEM_GAMMA: f32 = 0.78;

fn mul255(a: u8, b: u8) -> u32 {
    (a as u32 * b as u32 + 127) / 255
}

/// Source-over of `color` scaled by the glyph coverage, in premultiplied RGBA; clipped to the pixmap.
fn blit(pm: &mut PixmapMut<'_>, g: &Glyph, left: i32, top: i32, color: PremultipliedColorU8) {
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let x0 = left.max(0);
    let x1 = (left + g.width as i32).min(pw);
    if g.width == 0 || x0 >= x1 {
        return;
    }
    let data = pm.data_mut();
    for (row, coverage) in g.coverage.chunks_exact(g.width).enumerate() {
        let y = top + row as i32;
        if y < 0 || y >= ph {
            continue;
        }
        let start = ((y * pw + x0) * 4) as usize;
        let end = ((y * pw + x1) * 4) as usize;
        let (Some(dst), Some(src)) = (data.get_mut(start..end), coverage.get((x0 - left) as usize..(x1 - left) as usize)) else { continue };
        for (px, &cov) in dst.chunks_exact_mut(4).zip(src) {
            let a = mul255(color.alpha(), cov);
            if a == 0 {
                continue;
            }
            let keep = 255 - a as u8;
            let channels = [color.red(), color.green(), color.blue(), color.alpha()];
            for (d, s) in px.iter_mut().zip(channels) {
                *d = (mul255(s, cov) + mul255(*d, keep)).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    /// The first UI font this machine has (tests run on Windows, where Segoe UI ships).
    pub(crate) fn system_fonts() -> Fonts {
        let dir = font_dir();
        let ui = UI_FONTS.iter().find_map(|f| std::fs::read(dir.join(f)).ok()).expect("a UI font in %WINDIR%\\Fonts");
        let bold = UI_BOLD_FONTS.iter().find_map(|f| std::fs::read(dir.join(f)).ok());
        let hand = HAND_FONTS.iter().find_map(|f| std::fs::read(dir.join(f)).ok());
        Fonts::from_faces(ui, bold, hand).expect("system fonts parse")
    }

    const LONG: &str = "Ăn trưa xong rồi, tráng miệng bằng ly nước nè! Thận của bạn nhờ tui nhắn: uống nước đi mà~";

    #[test]
    fn wrap_never_exceeds_width_and_keeps_every_char() {
        let mut fonts = system_fonts();
        for width in [60.0, 90.0, 140.0, 216.0, 400.0] {
            let lines = fonts.wrap(Face::Ui, 15.0, LONG, width);
            assert!(!lines.is_empty());
            for line in &lines {
                assert!(fonts.measure(Face::Ui, 15.0, line) <= width, "{line:?} wider than {width}");
                assert!(!line.starts_with(' ') && !line.ends_with(' '));
            }
            let joined: String = lines.concat().chars().filter(|c| !c.is_whitespace()).collect();
            let original: String = nfc(LONG).chars().filter(|c| !c.is_whitespace()).collect();
            assert_eq!(joined, original);
        }
    }

    #[test]
    fn wrap_breaks_inside_a_word_only_when_it_alone_is_too_wide() {
        let mut fonts = system_fonts();
        let word = "Uốnggggggggggggggggggggggggggggggg";
        let lines = fonts.wrap(Face::Ui, 15.0, &format!("ê {word}"), 80.0);
        assert_eq!(lines.first().map(String::as_str), Some("ê"));
        assert!(lines.len() > 2);
        assert!(lines.iter().all(|l| fonts.measure(Face::Ui, 15.0, l) <= 80.0));
        assert_eq!(fonts.wrap(Face::Ui, 15.0, "a b c", 1000.0), vec!["a b c".to_string()]);
        assert!(fonts.wrap(Face::Ui, 15.0, "   ", 100.0).is_empty());
    }

    #[test]
    fn decomposed_text_measures_like_precomposed() {
        let mut fonts = system_fonts();
        let composed = "Giọt uống nước";
        let decomposed: String = composed.nfd().collect();
        assert_ne!(composed, decomposed);
        let a = fonts.measure(Face::Ui, 15.0, composed);
        assert!(a > 0.0);
        assert_eq!(a, fonts.measure(Face::Ui, 15.0, &decomposed));
        assert_eq!(fonts.wrap(Face::Ui, 15.0, &decomposed, 1000.0), vec![composed.to_string()]);
    }

    #[test]
    fn missing_glyph_falls_back_to_the_ui_face() {
        let dir = font_dir();
        let (Ok(ui), Ok(hand)) = (std::fs::read(dir.join("segoeui.ttf")), std::fs::read(dir.join("segoepr.ttf"))) else {
            panic!("segoeui.ttf and segoepr.ttf ship with Windows 10/11");
        };
        let ui_font = parse(&ui).unwrap();
        let hand_font = parse(&hand).unwrap();
        let missing = ui_font
            .chars()
            .keys()
            .copied()
            .filter(|&c| !c.is_control() && !c.is_whitespace() && !is_combining_mark(c))
            .filter(|&c| hand_font.lookup_glyph_index(c) == 0 && ui_font.metrics(c, 20.0).advance_width > 0.0)
            .min()
            .expect("Segoe UI covers a char Segoe Print lacks");
        let mut fonts = Fonts::from_faces(ui, None, Some(hand)).unwrap();
        let s = missing.to_string();
        assert!(fonts.measure(Face::Hand, 20.0, &s) > 0.0);
        assert_eq!(fonts.measure(Face::Hand, 20.0, &s), fonts.measure(Face::Ui, 20.0, &s));
        assert_ne!(fonts.measure(Face::Hand, 20.0, "Giọt"), fonts.measure(Face::Ui, 20.0, "Giọt"));
    }

    #[test]
    fn missing_bold_and_hand_use_the_ui_font() {
        let ui = UI_FONTS.iter().find_map(|f| std::fs::read(font_dir().join(f)).ok()).unwrap();
        let mut only_ui = Fonts::from_faces(ui, None, None).unwrap();
        let w = only_ui.measure(Face::Ui, 15.0, "Uống rồi!");
        assert_eq!(only_ui.measure(Face::UiBold, 15.0, "Uống rồi!"), w);
        assert_eq!(only_ui.measure(Face::Hand, 15.0, "Uống rồi!"), w);
        assert!(Fonts::from_faces(b"not a font".to_vec(), None, None).is_err());
    }

    #[test]
    fn system_loader_is_lazy_and_release_drops_everything() {
        let mut fonts = Fonts::new();
        assert!(!fonts.is_loaded());
        let before = fonts.measure(Face::Ui, 15.0, "Cốc cốc~");
        assert!(fonts.is_loaded());
        let mut pm = Pixmap::new(80, 30).unwrap();
        let style = TextStyle { face: Face::Ui, px: 15.0, color: Color::BLACK };
        fonts.draw(&mut pm.as_mut(), &style, "Cốc cốc~", PointF::new(2.0, 20.0));
        assert!(!fonts.glyphs.is_empty());
        fonts.release();
        assert!(!fonts.is_loaded());
        assert!(fonts.glyphs.is_empty());
        assert_eq!(fonts.measure(Face::Ui, 15.0, "Cốc cốc~"), before);
    }

    #[test]
    fn unreadable_font_dir_degrades_without_panicking() {
        let mut fonts = Fonts::new();
        for slot in &mut fonts.slots {
            slot.source = FontSource::File(PathBuf::from(r"Z:\no\such\dir\x.ttf"));
        }
        assert!(fonts.measure(Face::Ui, 10.0, "abcd") > 0.0);
        assert!(fonts.line_height(Face::Ui, 10.0) > 10.0);
        let mut pm = Pixmap::new(40, 20).unwrap();
        let style = TextStyle { face: Face::Ui, px: 10.0, color: Color::BLACK };
        fonts.draw(&mut pm.as_mut(), &style, "abcd", PointF::new(0.0, 15.0));
        assert!(pm.data().iter().all(|&b| b == 0));
        assert_eq!(fonts.wrap(Face::Ui, 10.0, "ab cd", 20.0).len(), 2);
    }

    #[test]
    fn line_metrics_are_positive_and_ordered() {
        let mut fonts = system_fonts();
        let lh = fonts.line_height(Face::Ui, 15.0);
        let asc = fonts.ascent(Face::Ui, 15.0);
        assert!(lh > 15.0 && asc > 0.0 && asc < lh);
        assert!(fonts.line_height(Face::Ui, 30.0) > lh);
    }

    #[test]
    fn draw_blends_premultiplied_and_clips() {
        let mut fonts = system_fonts();
        let mut pm = Pixmap::new(60, 24).unwrap();
        let style = TextStyle { face: Face::Ui, px: 16.0, color: Color::from_rgba8(200, 40, 40, 200) };
        fonts.draw(&mut pm.as_mut(), &style, "Giọt Giọt Giọt Giọt", PointF::new(-10.0, 18.0));
        let px: Vec<&[u8]> = pm.data().chunks_exact(4).collect();
        assert!(px.iter().any(|p| p[3] > 0));
        assert!(px.iter().all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3] && p[3] <= 200));

        let mut white = Pixmap::new(60, 24).unwrap();
        white.fill(Color::WHITE);
        fonts.draw(&mut white.as_mut(), &style, "Giọt", PointF::new(4.0, 18.0));
        let px: Vec<&[u8]> = white.data().chunks_exact(4).collect();
        assert!(px.iter().all(|p| p[3] == 255));
        assert!(px.iter().any(|p| p[1] < 120 && p[0] > p[1]));
    }

    #[test]
    fn draw_width_matches_measure() {
        let mut fonts = system_fonts();
        let text = "Uống rồi!";
        let w = fonts.measure(Face::UiBold, 20.0, text);
        let mut pm = Pixmap::new(200, 30).unwrap();
        let style = TextStyle { face: Face::UiBold, px: 20.0, color: Color::BLACK };
        fonts.draw(&mut pm.as_mut(), &style, text, PointF::new(10.0, 22.0));
        let inked: Vec<usize> = (0..200).filter(|&x| (0..30).any(|y| pm.data()[(y * 200 + x) * 4 + 3] > 0)).collect();
        let (first, last) = (inked[0] as f32, *inked.last().unwrap() as f32);
        assert!((9.0..14.0).contains(&first));
        assert!((last - (10.0 + w)).abs() < 4.0, "ink ends at {last}, measure says {}", 10.0 + w);
    }
}
