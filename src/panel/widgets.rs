//! The panel's own toolkit (no system widgets): every widget is a pure `draw` plus a hit rect, laid out in layer px; its look is drawn in logical px inside the rect.
//! Widgets are stateless; `Panel` holds hover, scroll and the text-field caret. Hand-drawn look comes from `theme::wobble`.

use super::theme::{self, color, frame_ts, Icon, Rgb, INK, INK_SOFT, PAPER, PAPER_DIM, PAPER_EDGE, STAMP_RED, TAPES, TAPE_CORAL, TAPE_TEAL};
use super::thumb::{self, Thumb};
use crate::geom::{PointF, RectF};
use crate::render::text::{Face, Fonts};
use crate::render::{fill, stroke};
use tiny_skia::{PathBuilder, PixmapMut};

/// Width of one "-" or "+" box of a stepper, in logical px.
pub const STEP_BOX: f32 = 24.0;
/// Gap between the hour and minute halves of a time picker, in logical px.
const TIME_GAP: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WidgetKind {
    /// A taped label button.
    Button,
    /// Stamp-style on/off.
    Toggle { on: bool },
    /// "- 45 +" stepper within `min..=max` (the label is the text shown).
    Stepper { value: i64, min: i64, max: i64 },
    /// A HH:MM picker (two steppers).
    TimePicker { minutes: u16 },
    /// A single-line text field; `caret` is the char index to draw the caret at (`None` while it blinks off or the field is not focused).
    TextField { focused: bool, caret: Option<usize> },
    /// A choice among a few labels, joined by `|` in the label.
    Choice { selected: usize, count: usize },
    /// An item tile with a count badge and an optional "worn" stamp; `thumb` replaces the stamp icon with the item's own picture.
    Tile { count: u32, worn: bool, icon: Icon, tint: Rgb, thumb: Option<Thumb> },
    /// A small square slot (a sticker, a secret): `on` is found.
    Cell { on: bool, icon: Icon, tint: Rgb },
    /// A taped index tab at the top of the sheet.
    Tab { active: bool, icon: Icon, tone: usize },
    /// The stamp that closes the panel.
    Close,
}

/// One placed widget: where it sits (layer px) and which index of the tab's list it answers to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub rect: RectF,
    pub kind: WidgetKind,
    pub index: usize,
    /// A disabled widget is drawn faded and ignores clicks (it still answers hover so its hint can say why).
    pub enabled: bool,
}

/// Which part of a compound widget a click landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Whole,
    Dec,
    Inc,
    HourDec,
    HourInc,
    MinDec,
    MinInc,
    Pick(usize),
}

/// The part of `kind` under `p` (layer px), `k` = layer px per logical px.
pub fn part_at(kind: &WidgetKind, rect: RectF, p: PointF, k: f32) -> Part {
    let x = (p.x - rect.left) / k;
    let w = rect.width() / k;
    let step = |x: f32, w: f32, dec: Part, inc: Part| match x {
        x if x < STEP_BOX => dec,
        x if x > w - STEP_BOX => inc,
        _ => Part::Whole,
    };
    match kind {
        WidgetKind::Stepper { .. } => step(x, w, Part::Dec, Part::Inc),
        WidgetKind::TimePicker { .. } => {
            let half = (w - TIME_GAP) * 0.5;
            if x < half {
                step(x, half, Part::HourDec, Part::HourInc)
            } else if x > half + TIME_GAP {
                step(x - half - TIME_GAP, half, Part::MinDec, Part::MinInc)
            } else {
                Part::Whole
            }
        }
        WidgetKind::Choice { count, .. } if *count > 0 => Part::Pick(((x / (w / *count as f32)) as usize).min(count - 1)),
        _ => Part::Whole,
    }
}

/// Text placed in a widget's local logical coordinates.
struct Pen {
    k: f32,
    ox: f32,
    oy: f32,
}

impl Pen {
    #[allow(clippy::too_many_arguments)]
    fn put(&self, pm: &mut PixmapMut<'_>, fonts: &mut Fonts, face: Face, size: f32, c: Rgb, alpha: u8, s: &str, x: f32, y: f32) {
        theme::text(pm, fonts, face, size, self.k, c, alpha, s, self.ox + x * self.k, self.oy + y * self.k);
    }

    fn width(&self, fonts: &mut Fonts, face: Face, size: f32, s: &str) -> f32 {
        theme::text_w(fonts, face, size, self.k, s) / self.k
    }

    /// Draws `s` centred on `cx`, vertically centred in a box of height `h`, fitted to `max_w`.
    #[allow(clippy::too_many_arguments)]
    fn centred(&self, pm: &mut PixmapMut<'_>, fonts: &mut Fonts, face: Face, size: f32, c: Rgb, alpha: u8, s: &str, cx: f32, top: f32, h: f32, max_w: f32) {
        let text = theme::fit(fonts, face, size, self.k, s, max_w * self.k);
        let w = self.width(fonts, face, size, &text);
        let line = fonts.line_height(face, size * self.k) / self.k;
        self.put(pm, fonts, face, size, c, alpha, &text, cx - w * 0.5, top + (h - line) * 0.5);
    }
}

pub fn draw_widget(pm: &mut PixmapMut<'_>, w: &Placed, label: &str, hover: bool, scale: f32, fonts: &mut Fonts) {
    let k = scale;
    let ts = frame_ts(k, w.rect.left, w.rect.top);
    let pen = Pen { k, ox: w.rect.left, oy: w.rect.top };
    let (bw, bh) = (w.rect.width() / k, w.rect.height() / k);
    let local = RectF::new(0.0, 0.0, bw, bh);
    let seed = w.index as u32 * 7 + 3;
    let a: u8 = if w.enabled { 255 } else { 110 };
    let live = hover && w.enabled;
    match w.kind {
        WidgetKind::Button => {
            let r = local.translate(0.0, if live { -1.0 } else { 0.0 });
            theme::card(pm, ts, &r, seed, if live { PAPER_EDGE } else { PAPER }, 0.0);
            theme::tape(pm, ts, 9.0, r.top + 1.5, 20.0, 8.0, -24.0, TAPES[w.index % 3], if w.enabled { 220 } else { 110 });
            pen.centred(pm, fonts, Face::UiBold, 13.0, INK, a, label, bw * 0.5 + 3.0, r.top, bh, bw - 22.0);
        }
        WidgetKind::Toggle { on } => {
            let rot = ts.pre_rotate_at(if on { -3.0 } else { 0.0 }, bw * 0.5, bh * 0.5);
            let r = local.inflate(-1.5);
            if on {
                if let Some(p) = theme::hand_rect(&r, seed, 0.6) {
                    fill(pm, &p, color(STAMP_RED, if live { 60 } else { 34 }), rot);
                    stroke(pm, &p, color(STAMP_RED, a), 1.8, rot);
                }
                if let Some(p) = theme::hand_rect(&r.inflate(-3.0), seed + 1, 0.4) {
                    stroke(pm, &p, color(STAMP_RED, a / 2), 0.8, rot);
                }
                pen.centred(pm, fonts, Face::UiBold, 12.0, STAMP_RED, a, "BẬT", bw * 0.5, 0.0, bh, bw);
            } else {
                theme::dashed_box(pm, rot, &r, seed, if live { INK } else { INK_SOFT });
                pen.centred(pm, fonts, Face::Ui, 12.0, INK_SOFT, a, "TẮT", bw * 0.5, 0.0, bh, bw);
            }
        }
        WidgetKind::Stepper { value, min, max } => {
            step_box(pm, fonts, &pen, 0.0, bw, bh, label, value > min, value < max, live, a, seed);
        }
        WidgetKind::TimePicker { minutes } => {
            let half = (bw - TIME_GAP) * 0.5;
            let (h, m) = (minutes / 60, minutes % 60);
            step_box(pm, fonts, &pen, 0.0, half, bh, &format!("{h:02}"), true, true, live, a, seed);
            step_box(pm, fonts, &pen, half + TIME_GAP, half, bh, &format!("{m:02}"), true, true, live, a, seed + 1);
            pen.centred(pm, fonts, Face::UiBold, 15.0, INK, a, ":", half + TIME_GAP * 0.5, 0.0, bh, TIME_GAP);
        }
        WidgetKind::TextField { focused, caret } => {
            let ground = RectF::new(0.0, 3.0, bw, bh - 1.0);
            if let Some(p) = theme::rect_path(&ground) {
                fill(pm, &p, color(if focused { PAPER } else { PAPER_DIM }, if focused { 255 } else { 150 }), ts);
            }
            if let Some(p) = theme::hand_line(PointF::new(0.0, bh - 1.0), PointF::new(bw, bh - 1.0), seed, 0.5) {
                stroke(pm, &p, color(if focused { TAPE_TEAL } else { INK_SOFT }, a), if focused { 2.2 } else { 1.2 }, ts);
            }
            let chars: Vec<char> = label.chars().collect();
            let inner = bw - 10.0;
            let caret_at = caret.map_or(chars.len(), |c| c.min(chars.len()));
            let (start, end) = visible_window(fonts, &pen, &chars, caret_at, inner);
            let shown: String = chars[start..end].iter().collect();
            let line = fonts.line_height(Face::Ui, 13.0 * k) / k;
            let ty = 3.0 + (bh - 3.0 - line) * 0.5;
            pen.put(pm, fonts, Face::Ui, 13.0, INK, a, &shown, 5.0, ty);
            if caret.is_some() {
                let before: String = chars[start..caret_at.max(start)].iter().collect();
                let cx = 5.0 + pen.width(fonts, Face::Ui, 13.0, &before);
                if let Some(p) = theme::hand_line(PointF::new(cx, ty), PointF::new(cx, ty + line), seed, 0.2) {
                    stroke(pm, &p, color(STAMP_RED, 255), 1.3, ts);
                }
            }
        }
        WidgetKind::Choice { selected, count } => {
            let names: Vec<&str> = label.split('|').collect();
            let cell = bw / count.max(1) as f32;
            for i in 0..count {
                let r = RectF::new(i as f32 * cell + 1.5, 1.5, (i as f32 + 1.0) * cell - 1.5, bh - 1.5);
                if i == selected {
                    if let Some(p) = theme::hand_rect(&r, seed + i as u32, 0.5) {
                        fill(pm, &p, color(TAPES[i % 3], if w.enabled { 230 } else { 110 }), ts);
                        stroke(pm, &p, color(INK, a), 1.2, ts);
                    }
                } else {
                    theme::dashed_box(pm, ts, &r, seed + i as u32, if live { INK } else { INK_SOFT });
                }
                let face = if i == selected { Face::UiBold } else { Face::Ui };
                pen.centred(pm, fonts, face, 12.0, INK, a, names.get(i).copied().unwrap_or(""), (r.left + r.right) * 0.5, 0.0, bh, cell - 8.0);
            }
        }
        WidgetKind::Tile { count, worn, icon, tint, thumb } => {
            let r = local.translate(0.0, if live { -1.5 } else { 0.0 });
            if w.enabled {
                theme::card(pm, ts, &r, seed, if live { PAPER_EDGE } else { PAPER }, 0.0);
            } else {
                theme::dashed_box(pm, ts, &r, seed, INK_SOFT);
            }
            let (cx, cy) = (bw * 0.5, r.top + 26.0);
            match thumb {
                Some(t) => {
                    if worn {
                        theme::stamp_ring(pm, ts, cx, cy, 21.0, seed, STAMP_RED, 150);
                    }
                    thumb::draw(pm, ts, t, cx, cy + 19.0, 36.0, (!w.enabled).then_some(INK_SOFT), live);
                }
                None if w.enabled => {
                    theme::stamp_ring(pm, ts, cx, cy, 19.0, seed, if worn { STAMP_RED } else { INK_SOFT }, 150);
                    theme::icon(pm, ts, icon, cx, cy, 13.0, INK, tint);
                }
                None => theme::icon(pm, ts, icon, cx, cy, 13.0, INK_SOFT, PAPER_DIM),
            }
            let ink = if w.enabled { INK } else { INK_SOFT };
            let mut lines = fonts.wrap(Face::Ui, 12.0 * k, label, (bw - 8.0) * k);
            if lines.len() > 2 {
                let rest = lines.split_off(1).join(" ");
                lines.push(theme::fit(fonts, Face::Ui, 12.0, k, &rest, (bw - 8.0) * k));
            }
            let block_top = r.top + 49.0 + (32.0 - lines.len() as f32 * 16.0) * 0.5;
            for (i, line) in lines.iter().enumerate() {
                pen.centred(pm, fonts, Face::Ui, 12.0, ink, a, line, cx, block_top + i as f32 * 16.0, 16.0, bw - 6.0);
            }
            if count > 0 {
                let (bx, by) = (bw - 11.0, r.top + 11.0);
                if let Some(p) = theme::hand_circle(bx, by, 9.5, seed + 9) {
                    fill(pm, &p, color(TAPE_CORAL, 255), ts);
                    stroke(pm, &p, color(INK, 220), 1.0, ts);
                }
                pen.centred(pm, fonts, Face::UiBold, 11.0, INK, 255, &count.to_string(), bx, by - 9.5, 19.0, 18.0);
            }
            if worn {
                theme::icon(pm, ts, Icon::Check, 13.0, r.top + 12.0, 8.0, STAMP_RED, STAMP_RED);
            }
        }
        WidgetKind::Cell { on, icon, tint } => {
            let r = local.translate(0.0, if live { -1.0 } else { 0.0 });
            if on {
                theme::card(pm, ts, &r, seed, if live { PAPER_EDGE } else { PAPER }, 0.0);
                theme::icon(pm, ts, icon, bw * 0.5, r.top + bh * 0.5, bh.min(bw) * 0.32, INK, tint);
            } else {
                theme::dashed_box(pm, ts, &r.inflate(-1.0), seed, if live { INK } else { INK_SOFT });
            }
        }
        WidgetKind::Tab { active, icon, tone } => {
            let tone_c = TAPES[tone % 3];
            let r = if active { local } else { RectF::new(0.0, 3.0, bw, bh) };
            theme::card(pm, ts, &r, seed, if active { tone_c } else if live { PAPER_EDGE } else { PAPER }, 0.0);
            if !active {
                theme::tape(pm, ts, bw * 0.5, r.top + 0.5, 26.0, 7.0, if tone % 2 == 0 { -3.0 } else { 3.0 }, tone_c, 215);
            }
            theme::icon(pm, ts, icon, 12.0, r.top + (bh - r.top) * 0.5 + 1.0, 6.5, INK, if active { PAPER } else { tone_c });
            let face = if active { Face::UiBold } else { Face::Ui };
            let shown = theme::fit(fonts, face, 11.5, k, label, (bw - 25.0) * k);
            let line = fonts.line_height(face, 11.5 * k) / k;
            pen.put(pm, fonts, face, 11.5, INK, 255, &shown, 21.0, r.top + (bh - r.top - line) * 0.5 + 1.0);
        }
        WidgetKind::Close => {
            theme::stamp_ring(pm, ts, bw * 0.5, bh * 0.5, bw.min(bh) * 0.46, seed, STAMP_RED, if live { 255 } else { 190 });
            theme::icon(pm, ts, Icon::Close, bw * 0.5, bh * 0.5, bw.min(bh) * 0.3, STAMP_RED, STAMP_RED);
        }
    }
}

/// One "- value +" group inside a widget, starting at logical `x0`.
#[allow(clippy::too_many_arguments)]
fn step_box(pm: &mut PixmapMut<'_>, fonts: &mut Fonts, pen: &Pen, x0: f32, w: f32, h: f32, text: &str, dec_on: bool, inc_on: bool, live: bool, alpha: u8, seed: u32) {
    let ts = frame_ts(pen.k, pen.ox, pen.oy);
    for (i, (left, glyph, on)) in [(x0, "-", dec_on), (x0 + w - STEP_BOX, "+", inc_on)].into_iter().enumerate() {
        let r = RectF::new(left, 0.5, left + STEP_BOX, h - 0.5);
        theme::card(pm, ts, &r, seed + i as u32 * 3, if live && on { PAPER_EDGE } else { PAPER }, 0.0);
        pen.centred(pm, fonts, Face::UiBold, 16.0, INK, if on { alpha } else { alpha / 3 }, glyph, (r.left + r.right) * 0.5, 0.0, h, STEP_BOX);
    }
    pen.centred(pm, fonts, Face::UiBold, 14.0, INK, alpha, text, x0 + w * 0.5, 0.0, h, w - STEP_BOX * 2.0);
}

/// The slice of `chars` that fits `max_w` logical px and keeps the caret in view.
fn visible_window(fonts: &mut Fonts, pen: &Pen, chars: &[char], caret: usize, max_w: f32) -> (usize, usize) {
    let width = |fonts: &mut Fonts, a: usize, b: usize| pen.width(fonts, Face::Ui, 13.0, &chars[a..b].iter().collect::<String>());
    let mut start = 0;
    while start < caret && width(fonts, start, caret) > max_w {
        start += 1;
    }
    let mut end = caret;
    while end < chars.len() && width(fonts, start, end + 1) <= max_w {
        end += 1;
    }
    (start, end)
}

/// Index of the topmost widget under `p`.
pub fn hit(widgets: &[Placed], p: PointF) -> Option<usize> {
    widgets.iter().rposition(|w| w.rect.contains(p))
}

/// Scroll bar (a hand-drawn ruler on the right edge) for `content_h` inside `view_h`; `track` is in layer px and its width sets the scale.
pub fn draw_scrollbar(pm: &mut PixmapMut<'_>, track: RectF, content_h: f32, view_h: f32, scroll: f32, tone: Rgb) {
    if content_h <= view_h + 0.5 {
        return;
    }
    let u = track.width() / 8.0;
    let ts = frame_ts(u, track.left, track.top);
    let (w, h) = (8.0, track.height() / u);
    let body = RectF::new(0.5, 0.0, w - 0.5, h);
    if let Some(p) = theme::hand_rect(&body, 11, 0.3) {
        fill(pm, &p, color(PAPER_DIM, 200), ts);
        stroke(pm, &p, color(INK_SOFT, 190), 0.7, ts);
    }
    let mut ticks = PathBuilder::new();
    let mut y = 3.0;
    let mut i = 0;
    while y < h - 2.0 {
        let len = if i % 4 == 0 { 4.5 } else { 2.5 };
        ticks.move_to(w - 0.5 - len, y);
        ticks.line_to(w - 0.5, y);
        y += 5.0;
        i += 1;
    }
    if let Some(p) = ticks.finish() {
        stroke(pm, &p, color(INK_SOFT, 170), 0.6, ts);
    }
    let range = content_h - view_h;
    let thumb_h = (h * view_h / content_h).max(14.0);
    let top = (h - thumb_h) * (scroll / range).clamp(0.0, 1.0);
    let thumb = RectF::new(0.0, top, w, top + thumb_h);
    theme::tape(pm, ts, w * 0.5, top + thumb_h * 0.5, w + 1.0, thumb_h, 0.0, tone, 205);
    let _ = thumb;
}

/// Clamps a scroll offset to `0..=max(content_h - view_h, 0)`.
pub fn clamp_scroll(scroll: f32, content_h: f32, view_h: f32) -> f32 {
    scroll.clamp(0.0, (content_h - view_h).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_stays_inside_the_content() {
        assert_eq!(clamp_scroll(50.0, 100.0, 80.0), 20.0);
        assert_eq!(clamp_scroll(-5.0, 100.0, 80.0), 0.0);
        assert_eq!(clamp_scroll(9.0, 50.0, 80.0), 0.0);
    }

    #[test]
    fn compound_widgets_answer_by_the_part_clicked() {
        let r = RectF::new(100.0, 10.0, 220.0, 36.0);
        let at = |x: f32| PointF::new(x, 20.0);
        let stepper = WidgetKind::Stepper { value: 5, min: 0, max: 9 };
        assert_eq!((part_at(&stepper, r, at(105.0), 1.0), part_at(&stepper, r, at(160.0), 1.0), part_at(&stepper, r, at(215.0), 1.0)), (Part::Dec, Part::Whole, Part::Inc));
        let time = WidgetKind::TimePicker { minutes: 480 };
        assert_eq!((part_at(&time, r, at(101.0), 1.0), part_at(&time, r, at(127.0), 1.0), part_at(&time, r, at(219.0), 1.0)), (Part::HourDec, Part::Whole, Part::MinInc));
        let choice = WidgetKind::Choice { selected: 0, count: 2 };
        assert_eq!((part_at(&choice, r, at(110.0), 1.0), part_at(&choice, r, at(210.0), 1.0)), (Part::Pick(0), Part::Pick(1)));
        assert_eq!(part_at(&stepper, r, at(105.0), 2.0), Part::Dec, "k scales the box width");
        assert_eq!(part_at(&WidgetKind::Close, r, at(105.0), 1.0), Part::Whole);
    }

    #[test]
    fn the_topmost_widget_wins_a_hit() {
        let mk = |l: f32, r: f32| Placed { rect: RectF::new(l, 0.0, r, 10.0), kind: WidgetKind::Button, index: 0, enabled: true };
        let ws = [mk(0.0, 10.0), mk(5.0, 20.0)];
        assert_eq!(hit(&ws, PointF::new(7.0, 5.0)), Some(1));
        assert_eq!(hit(&ws, PointF::new(2.0, 5.0)), Some(0));
        assert_eq!(hit(&ws, PointF::new(30.0, 5.0)), None);
    }
}
