//! Speech bubble: rounded body, tail toward the speaker, flips to stay on screen, word wrap, typewriter reveal, 0-3 buttons with hover, hit testing, and the visitor's name tag.
//! Pure (fonts passed in).

use crate::anim::{ease_in_out, ease_out_back};
use crate::character::CharacterId;
use crate::geom::{PointF, RectF};
use crate::render::text::{Face, Fonts, TextStyle};
use crate::render::{fill, kit, rgba, rounded_rect, stroke};
use crate::tuning::{BUBBLE_FONT_LOGICAL_PX, BUBBLE_MAX_WIDTH_LOGICAL, BUBBLE_READ_MIN_MS, BUBBLE_READ_MS_PER_CHAR, TYPEWRITER_CHARS_PER_S};
use tiny_skia::{Color, FilterQuality, Path, PathBuilder, Pixmap, PixmapMut, PixmapPaint, Transform};

// Geometry in logical px (multiplied by the layout scale).
const PAD_X: f32 = 14.0;
const PAD_Y: f32 = 10.0;
/// Padding of a button-only strip (no text).
const STRIP_PAD: f32 = 7.0;
/// Extra inset that keeps text clear of a Thought bubble's cloud bumps.
const THOUGHT_PAD: f32 = 9.0;
const THOUGHT_BUMP_R: f32 = 15.0;
/// Bump spacing in radii: wider spacing cuts deeper notches between the bumps.
const THOUGHT_BUMP_STEP: f32 = 1.7;
const MIN_BODY_W: f32 = 46.0;
const MIN_BODY_H: f32 = 36.0;
const CORNER_R: f32 = 14.0;
const OUTLINE_W: f32 = 2.0;
const BUTTON_FONT_PX: f32 = 13.0;
const BUTTON_H: f32 = 26.0;
const BUTTON_PAD_X: f32 = 13.0;
const BUTTON_MIN_W: f32 = 58.0;
const BUTTON_GAP: f32 = 6.0;
const BUTTONS_TOP_GAP: f32 = 9.0;
/// A hovered button rises off its shadow by this much.
const BUTTON_LIFT: f32 = 1.0;
const TAIL_LEN: f32 = 13.0;
const TAIL_HALF_W: f32 = 7.0;
const SPEAKER_GAP: f32 = 3.0;
/// Room kept around body and tail for the drop shadow and anti-aliasing.
const SHADOW_MARGIN: f32 = kit::PAPER_SHADOW_REACH;
/// A side tail aims this fraction of the speaker's height below the anchor (the face, not the hair).
const SIDE_TAIL_AIM: f32 = 0.25;
const NAME_TAG_FONT_PX: f32 = 12.0;
const NAME_TAG_PAD_X: f32 = 8.0;
const NAME_TAG_PAD_Y: f32 = 2.0;

type Rgb = [u8; 3];
const INK: Rgb = [45, 55, 78];
const PAPER: Rgb = [255, 255, 255];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BubbleStyle {
    Speech,
    /// Cloud-shaped (doze "Zzz", thinking).
    Thought,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BubbleSpec {
    /// Expanded, NFC, <= `BUBBLE_MAX_CHARS` chars.
    /// Empty only with choices: a button strip (the trip-day postcard's [Uống rồi!] [Lát nữa], anchored to the card); the typewriter is then done at once.
    pub text: String,
    /// 0..=3 labels.
    pub choices: Vec<String>,
    pub speaker: CharacterId,
    pub style: BubbleStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TailDir {
    /// Bubble above the speaker, tail pointing down.
    Down,
    Up,
    Left,
    Right,
}

/// Size-dependent layout, computed once per bubble (not per frame).
#[derive(Clone, Debug, PartialEq)]
pub struct BubbleLayout {
    /// Body size in px (without tail).
    pub size: (f32, f32),
    pub lines: Vec<String>,
    pub font_px: f32,
    pub line_height: f32,
    /// Button rects relative to the body's top-left.
    pub buttons: Vec<RectF>,
    /// Total chars, for the typewriter.
    pub chars: usize,
    pub scale: f32,
}

/// Where the bubble sits this frame (screen px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Layer rect: body + tail + shadow margin.
    pub rect: RectF,
    pub body: RectF,
    pub tail: TailDir,
    pub tail_tip: PointF,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BubbleHit {
    Outside,
    Body,
    Button(usize),
}

struct ButtonRow {
    start: usize,
    end: usize,
    width: f32,
}

pub fn layout(spec: &BubbleSpec, fonts: &mut Fonts, scale: f32) -> BubbleLayout {
    let s = scale;
    let has_text = !spec.text.trim().is_empty();
    let (pad_x, pad_y) = pads(spec.style, has_text, s);
    let font_px = BUBBLE_FONT_LOGICAL_PX * s;
    let content_max = BUBBLE_MAX_WIDTH_LOGICAL * s - 2.0 * pad_x;
    let lines = if has_text { fonts.wrap(Face::Ui, font_px, &spec.text, content_max) } else { Vec::new() };
    let line_height = fonts.line_height(Face::Ui, font_px);
    let text_w = lines.iter().map(|l| fonts.measure(Face::Ui, font_px, l)).fold(0.0, f32::max);

    let gap = BUTTON_GAP * s;
    let widths: Vec<f32> = spec.choices.iter().map(|label| button_width(fonts, label, s, content_max)).collect();
    let rows = button_rows(&widths, content_max.max(text_w), gap);
    let rows_w = rows.iter().map(|r| r.width).fold(0.0, f32::max);
    let button_h = (BUTTON_H * s).round();
    let buttons_h = if rows.is_empty() { 0.0 } else { rows.len() as f32 * (button_h + gap) - gap };
    let between = if lines.is_empty() || rows.is_empty() { 0.0 } else { BUTTONS_TOP_GAP * s };

    let body_w = (text_w.max(rows_w) + 2.0 * pad_x).max(MIN_BODY_W * s).ceil();
    let body_h = (lines.len() as f32 * line_height + between + buttons_h + 2.0 * pad_y).max(MIN_BODY_H * s).ceil();

    let mut buttons = Vec::with_capacity(widths.len());
    let mut y = body_h - pad_y - buttons_h;
    for row in &rows {
        let mut x = (body_w - row.width) * 0.5;
        for &w in widths.get(row.start..row.end).unwrap_or_default() {
            buttons.push(RectF::from_xywh(x.round(), y.round(), w, button_h));
            x += w + gap;
        }
        y += button_h + gap;
    }

    let chars = lines.iter().map(|l| l.chars().count()).sum();
    BubbleLayout { size: (body_w, body_h), lines, font_px, line_height, buttons, chars, scale: s }
}

fn pads(style: BubbleStyle, has_text: bool, s: f32) -> (f32, f32) {
    let (x, y) = if has_text { (PAD_X, PAD_Y) } else { (STRIP_PAD, STRIP_PAD) };
    let extra = if style == BubbleStyle::Thought { THOUGHT_PAD } else { 0.0 };
    ((x + extra) * s, (y + extra) * s)
}

/// Capped at `max_w` so one long label cannot push the body past the max width; `label_fit` then shrinks the label.
fn button_width(fonts: &mut Fonts, label: &str, s: f32, max_w: f32) -> f32 {
    (fonts.measure(Face::UiBold, BUTTON_FONT_PX * s, label) + 2.0 * BUTTON_PAD_X * s).max(BUTTON_MIN_W * s).ceil().min(max_w)
}

/// Label (font px, width): `BUTTON_FONT_PX`, scaled down when the label is wider than its button's text room.
fn label_fit(fonts: &mut Fonts, label: &str, button_w: f32, s: f32) -> (f32, f32) {
    let px = BUTTON_FONT_PX * s;
    let room = button_w - 2.0 * BUTTON_PAD_X * s;
    let natural = fonts.measure(Face::UiBold, px, label);
    if natural <= room {
        (px, natural)
    } else {
        (px * room / natural, room)
    }
}

/// Greedy rows of buttons no wider than `max_w` (a button wider than that gets a row of its own).
fn button_rows(widths: &[f32], max_w: f32, gap: f32) -> Vec<ButtonRow> {
    let mut rows: Vec<ButtonRow> = Vec::new();
    for (i, &w) in widths.iter().enumerate() {
        match rows.last_mut() {
            Some(row) if row.width + gap + w <= max_w => {
                row.end = i + 1;
                row.width += gap + w;
            }
            _ => rows.push(ButtonRow { start: i, end: i + 1, width: w }),
        }
    }
    rows
}

/// Prefers above the speaker's head (`anchor`), flips below/left/right to stay inside `work`, never covering `speaker_box`.
/// The "speaker" may be any box: an actor's art box, or the postcard.
pub fn place(size: (f32, f32), anchor: PointF, speaker_box: RectF, work: RectF, scale: f32) -> Placement {
    let (w, h) = size;
    let margin = (SHADOW_MARGIN * scale).ceil();
    let area = work.inflate(-margin);
    let reach = (TAIL_LEN + SPEAKER_GAP) * scale;
    let aim_y = clamp_lo(anchor.y + SIDE_TAIL_AIM * speaker_box.height(), speaker_box.top, speaker_box.bottom);
    let candidate = |tail: TailDir| -> RectF {
        let centered_x = clamp_lo(anchor.x - w * 0.5, area.left, area.right - w);
        let centered_y = clamp_lo(aim_y - h * 0.5, area.top, area.bottom - h);
        match tail {
            TailDir::Down => RectF::from_xywh(centered_x, anchor.y.min(speaker_box.top) - reach - h, w, h),
            TailDir::Up => RectF::from_xywh(centered_x, anchor.y.max(speaker_box.bottom) + reach, w, h),
            TailDir::Left => RectF::from_xywh(speaker_box.right + reach, centered_y, w, h),
            TailDir::Right => RectF::from_xywh(speaker_box.left - reach - w, centered_y, w, h),
        }
    };
    let sides = if area.right - speaker_box.right >= speaker_box.left - area.left { [TailDir::Left, TailDir::Right] } else { [TailDir::Right, TailDir::Left] };
    let mut best = (f32::INFINITY, TailDir::Down, candidate(TailDir::Down));
    for tail in [TailDir::Down, TailDir::Up, sides[0], sides[1]] {
        let body = candidate(tail);
        let over = overflow(&body, &area);
        if over <= 0.0 {
            return finish_placement(tail, body, anchor, aim_y, area, margin, scale);
        }
        if over < best.0 {
            best = (over, tail, body);
        }
    }
    let (_, tail, body) = best;
    finish_placement(tail, body.shift_inside(&area), anchor, aim_y, area, margin, scale)
}

/// Snaps the body to whole px (rounding away from the speaker so it never creeps onto it) and adds tail and margin.
fn finish_placement(tail: TailDir, body: RectF, anchor: PointF, aim_y: f32, area: RectF, margin: f32, scale: f32) -> Placement {
    let (left, top) = match tail {
        TailDir::Down => (body.left.round(), body.top.floor()),
        TailDir::Up => (body.left.round(), body.top.ceil()),
        TailDir::Left => (body.left.ceil(), body.top.round()),
        TailDir::Right => (body.left.floor(), body.top.round()),
    };
    let body = RectF::from_xywh(left, top, body.width(), body.height());
    let len = TAIL_LEN * scale;
    let tip = match tail {
        TailDir::Down => PointF::new(clamp_lo(anchor.x, body.left, body.right), body.bottom + len),
        TailDir::Up => PointF::new(clamp_lo(anchor.x, body.left, body.right), body.top - len),
        TailDir::Left => PointF::new(body.left - len, clamp_lo(aim_y, body.top, body.bottom)),
        TailDir::Right => PointF::new(body.right + len, clamp_lo(aim_y, body.top, body.bottom)),
    };
    let tip = PointF::new(clamp_lo(tip.x, area.left, area.right), clamp_lo(tip.y, area.top, area.bottom));
    let r = body.union(&RectF::new(tip.x, tip.y, tip.x, tip.y)).inflate(margin);
    let rect = RectF::new(r.left.floor(), r.top.floor(), r.right.ceil(), r.bottom.ceil());
    Placement { rect, body, tail, tail_tip: tip }
}

fn overflow(r: &RectF, area: &RectF) -> f32 {
    (area.left - r.left).max(0.0) + (r.right - area.right).max(0.0) + (area.top - r.top).max(0.0) + (r.bottom - area.bottom).max(0.0)
}

/// `v` limited to `lo..=hi`; `lo` wins when the range is empty.
fn clamp_lo(v: f32, lo: f32, hi: f32) -> f32 {
    v.min(hi).max(lo)
}

/// `v` limited to `lo..=hi`; the midpoint when the range is empty.
fn clamp_mid(v: f32, lo: f32, hi: f32) -> f32 {
    if hi < lo {
        (lo + hi) * 0.5
    } else {
        v.clamp(lo, hi)
    }
}

fn corner_radius(body: &RectF, s: f32) -> f32 {
    (CORNER_R * s).min(body.width() * 0.5).min(body.height() * 0.5)
}

/// Where the tail leaves the body: its two base corners on the facing edge (clockwise path order).
fn tail_base(body: &RectF, tail: TailDir, tip: PointF, s: f32) -> (PointF, PointF) {
    let half = TAIL_HALF_W * s;
    let inset = corner_radius(body, s) + half;
    let along_x = clamp_mid(tip.x, body.left + inset, body.right - inset);
    let along_y = clamp_mid(tip.y, body.top + inset, body.bottom - inset);
    match tail {
        TailDir::Down => (PointF::new(along_x + half, body.bottom), PointF::new(along_x - half, body.bottom)),
        TailDir::Up => (PointF::new(along_x - half, body.top), PointF::new(along_x + half, body.top)),
        TailDir::Left => (PointF::new(body.left, along_y + half), PointF::new(body.left, along_y - half)),
        TailDir::Right => (PointF::new(body.right, along_y - half), PointF::new(body.right, along_y + half)),
    }
}

/// `p` in screen px.
/// Buttons are hit geometrically: the caller ignores `Button` until the typewriter is done (they are not drawn before).
pub fn hit(layout: &BubbleLayout, placement: &Placement, p: PointF) -> BubbleHit {
    let body = placement.body;
    if let Some(i) = layout.buttons.iter().position(|b| b.translate(body.left, body.top).contains(p)) {
        return BubbleHit::Button(i);
    }
    let (a, b) = tail_base(&body, placement.tail, placement.tail_tip, layout.scale);
    if body.contains(p) || in_triangle(p, a, b, placement.tail_tip) {
        BubbleHit::Body
    } else {
        BubbleHit::Outside
    }
}

fn in_triangle(p: PointF, a: PointF, b: PointF, c: PointF) -> bool {
    let side = |u: PointF, v: PointF| (v.x - u.x) * (p.y - u.y) - (v.y - u.y) * (p.x - u.x);
    let (d1, d2, d3) = (side(a, b), side(b, c), side(c, a));
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_neg && has_pos)
}

/// Draws into a pixmap the size of `placement.rect`; `revealed` = chars typed so far; buttons appear once fully typed.
/// `pop` is the entrance phase (0 = just appeared, 1 = settled): the bubble grows out of its tail tip with a small overshoot that stays
/// inside `SHADOW_MARGIN`.
#[allow(clippy::too_many_arguments)]
pub fn draw(pm: &mut PixmapMut<'_>, spec: &BubbleSpec, layout: &BubbleLayout, placement: &Placement, revealed: usize, hover: Option<usize>, pop: f32, fonts: &mut Fonts) {
    if pop >= 1.0 {
        return draw_settled(pm, spec, layout, placement, revealed, hover, fonts);
    }
    let Some(mut settled) = Pixmap::new(pm.width(), pm.height()) else { return };
    draw_settled(&mut settled.as_mut(), spec, layout, placement, revealed, hover, fonts);
    let tip = placement.tail_tip.offset(-placement.rect.left, -placement.rect.top);
    let k = 0.82 + 0.18 * ease_out_back(pop);
    let ts = Transform::from_translate(tip.x, tip.y).pre_scale(k, k).pre_translate(-tip.x, -tip.y);
    let paint = PixmapPaint { opacity: ease_in_out(pop / 0.5), quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    pm.draw_pixmap(0, 0, settled.as_ref(), &paint, ts, None);
}

fn draw_settled(pm: &mut PixmapMut<'_>, spec: &BubbleSpec, layout: &BubbleLayout, placement: &Placement, revealed: usize, hover: Option<usize>, fonts: &mut Fonts) {
    let s = layout.scale;
    let (ox, oy) = (placement.rect.left, placement.rect.top);
    let body = placement.body.translate(-ox, -oy);
    let tip = placement.tail_tip.offset(-ox, -oy);
    let accent = accent(spec.speaker);
    let outline = match spec.style {
        BubbleStyle::Speech => speech_path(&body, placement.tail, tip, s),
        BubbleStyle::Thought => thought_path(&body, placement.tail, tip, s),
    };
    if let Some(path) = outline {
        kit::paper_shadow(pm, &path, Transform::identity(), s);
        match spec.style {
            BubbleStyle::Speech => {
                fill(pm, &path, color(PAPER, 255), Transform::identity());
                stroke(pm, &path, color(accent, 255), OUTLINE_W * s, Transform::identity());
            }
            BubbleStyle::Thought => {
                // The fill hides the inner half of the stroke and every arc where bumps overlap.
                stroke(pm, &path, color(accent, 255), 2.0 * OUTLINE_W * s, Transform::identity());
                fill(pm, &path, color(PAPER, 255), Transform::identity());
            }
        }
    }
    draw_text(pm, spec.style, layout, &body, revealed, fonts);
    if revealed >= layout.chars {
        draw_buttons(pm, &spec.choices, layout, &body, hover, accent, fonts);
    }
}

fn speech_path(body: &RectF, tail: TailDir, tip: PointF, s: f32) -> Option<Path> {
    let (l, t, r, b) = (body.left, body.top, body.right, body.bottom);
    let rad = corner_radius(body, s);
    let (from, to) = tail_base(body, tail, tip, s);
    let mut pb = PathBuilder::new();
    pb.move_to(l + rad, t);
    if tail == TailDir::Up {
        tail_to(&mut pb, from, tip, to);
    }
    pb.line_to(r - rad, t);
    pb.quad_to(r, t, r, t + rad);
    if tail == TailDir::Right {
        tail_to(&mut pb, from, tip, to);
    }
    pb.line_to(r, b - rad);
    pb.quad_to(r, b, r - rad, b);
    if tail == TailDir::Down {
        tail_to(&mut pb, from, tip, to);
    }
    pb.line_to(l + rad, b);
    pb.quad_to(l, b, l, b - rad);
    if tail == TailDir::Left {
        tail_to(&mut pb, from, tip, to);
    }
    pb.line_to(l, t + rad);
    pb.quad_to(l, t, l + rad, t);
    pb.close();
    pb.finish()
}

/// Tail sides bow inward slightly, which reads softer than a straight wedge.
fn tail_to(pb: &mut PathBuilder, from: PointF, tip: PointF, to: PointF) {
    let mid = PointF::new((from.x + to.x) * 0.5, (from.y + to.y) * 0.5);
    let bow = |a: PointF| {
        let half_way = PointF::new((a.x + tip.x) * 0.5, (a.y + tip.y) * 0.5);
        PointF::new(half_way.x + (mid.x - half_way.x) * 0.3, half_way.y + (mid.y - half_way.y) * 0.3)
    };
    let (c1, c2) = (bow(from), bow(to));
    pb.line_to(from.x, from.y);
    pb.quad_to(c1.x, c1.y, tip.x, tip.y);
    pb.quad_to(c2.x, c2.y, to.x, to.y);
}

/// Cloud of overlapping bumps inside `body` plus two shrinking dots trailing toward the tip, as one union path.
fn thought_path(body: &RectF, tail: TailDir, tip: PointF, s: f32) -> Option<Path> {
    let r = (THOUGHT_BUMP_R * s).min(body.height() * 0.3).min(body.width() * 0.3);
    let inner = body.inflate(-r);
    let mut pb = PathBuilder::new();
    let core = inner.inflate(r * 0.4);
    if let Some(core) = tiny_skia::Rect::from_ltrb(core.left, core.top, core.right, core.bottom) {
        pb.push_rect(core);
    }
    let bump = |i: usize| if i.is_multiple_of(2) { r } else { r * 0.8 };
    let nx = ((inner.width() / (r * THOUGHT_BUMP_STEP)).ceil() as usize).max(1);
    for i in 0..=nx {
        let x = inner.left + inner.width() * i as f32 / nx as f32;
        pb.push_circle(x, inner.top, bump(i));
        pb.push_circle(x, inner.bottom, bump(i + nx));
    }
    let ny = ((inner.height() / (r * THOUGHT_BUMP_STEP)).ceil() as usize).max(1);
    for j in 1..ny {
        let y = inner.top + inner.height() * j as f32 / ny as f32;
        pb.push_circle(inner.left, y, bump(j));
        pb.push_circle(inner.right, y, bump(j + ny));
    }
    let (a, b) = tail_base(body, tail, tip, s);
    let start = PointF::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
    let len = start.dist(tip).max(1.0);
    for (dist, radius) in [(5.0, 3.4), (11.0, 2.2)] {
        let f = (dist * s / len).min(1.0);
        pb.push_circle(start.x + (tip.x - start.x) * f, start.y + (tip.y - start.y) * f, radius * s);
    }
    pb.finish()
}

fn draw_text(pm: &mut PixmapMut<'_>, style: BubbleStyle, layout: &BubbleLayout, body: &RectF, revealed: usize, fonts: &mut Fonts) {
    let s = layout.scale;
    let (_, pad_y) = pads(style, !layout.lines.is_empty(), s);
    let area_bottom = layout.buttons.iter().map(|b| b.top - BUTTONS_TOP_GAP * s).fold(layout.size.1 - pad_y, f32::min);
    let block_h = layout.lines.len() as f32 * layout.line_height;
    let top = body.top + pad_y + ((area_bottom - pad_y - block_h) * 0.5).max(0.0);
    let ascent = fonts.ascent(Face::Ui, layout.font_px);
    let text_style = TextStyle { face: Face::Ui, px: layout.font_px, color: color(INK, 255) };
    let mut left = revealed;
    for (i, line) in layout.lines.iter().enumerate() {
        if left == 0 {
            break;
        }
        let shown = prefix(line, left);
        left = left.saturating_sub(line.chars().count());
        let x = (body.center().x - fonts.measure(Face::Ui, layout.font_px, line) * 0.5).round();
        fonts.draw(pm, &text_style, shown, PointF::new(x, top + ascent + i as f32 * layout.line_height));
    }
}

/// The first `n` chars of `s`.
fn prefix(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |(i, _)| &s[..i])
}

fn draw_buttons(pm: &mut PixmapMut<'_>, labels: &[String], layout: &BubbleLayout, body: &RectF, hover: Option<usize>, accent: Rgb, fonts: &mut Fonts) {
    let s = layout.scale;
    for (i, (rect, label)) in layout.buttons.iter().zip(labels).enumerate() {
        let r = rect.translate(body.left, body.top);
        let (px, label_w) = label_fit(fonts, label, r.width(), s);
        let hovered = hover == Some(i);
        let (face_rgb, edge, ink) = if hovered { (accent, shade(accent, 0.75), PAPER) } else { (mix(accent, PAPER, 0.85), accent, shade(accent, 0.55)) };
        let lift = if hovered { BUTTON_LIFT * s } else { 0.0 };
        if let Some(path) = rounded_rect(&r, r.height() * 0.5) {
            fill(pm, &path, color(shade(accent, 0.8), if hovered { 95 } else { 70 }), Transform::from_translate(0.0, 1.5 * s));
            fill(pm, &path, color(face_rgb, 255), Transform::from_translate(0.0, -lift));
            stroke(pm, &path, color(edge, 255), 1.5 * s, Transform::from_translate(0.0, -lift));
        }
        let r = r.translate(0.0, -lift);
        let x = (r.center().x - label_w * 0.5).round();
        let baseline = r.top + (r.height() - fonts.line_height(Face::UiBold, px)) * 0.5 + fonts.ascent(Face::UiBold, px);
        fonts.draw(pm, &TextStyle { face: Face::UiBold, px, color: color(ink, 255) }, label, PointF::new(x, baseline));
    }
}

fn accent(speaker: CharacterId) -> Rgb {
    match speaker {
        CharacterId::Giot => [74, 150, 214],
        CharacterId::TraSua => [196, 132, 82],
        CharacterId::CucDa => [92, 176, 204],
        CharacterId::MayMe => [150, 140, 196],
        CharacterId::Visitor => [84, 172, 136],
        CharacterId::OngMatTroi => [226, 150, 48],
        CharacterId::MeoMuop => [176, 120, 72],
        CharacterId::BinhGiuNhiet => [120, 132, 148],
        CharacterId::HatMua => [96, 160, 220],
    }
}

fn color(c: Rgb, a: u8) -> Color {
    rgba(c[0], c[1], c[2], a)
}

/// `a` moved toward `b` by `t`.
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

fn shade(c: Rgb, k: f32) -> Rgb {
    mix([0, 0, 0], c, k)
}

/// Typewriter reveal at `TYPEWRITER_CHARS_PER_S`; a click on the body completes it instantly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Typewriter {
    pub start_ms: u64,
    pub total: usize,
    pub finished: bool,
}

impl Typewriter {
    pub fn new(start_ms: u64, total: usize) -> Typewriter {
        Typewriter { start_ms, total, finished: total == 0 }
    }

    pub fn revealed(&self, now_ms: u64) -> usize {
        if self.finished {
            return self.total;
        }
        let elapsed = now_ms.saturating_sub(self.start_ms) as f64;
        ((elapsed * TYPEWRITER_CHARS_PER_S as f64 / 1000.0).floor() as usize).min(self.total)
    }

    pub fn done(&self, now_ms: u64) -> bool {
        self.revealed(now_ms) >= self.total
    }

    pub fn finish(&mut self) {
        self.finished = true;
    }

    /// When a button-less bubble should auto-advance (`BUBBLE_READ_*`).
    pub fn read_deadline_ms(&self) -> u64 {
        let typing = (self.total as f64 * 1000.0 / TYPEWRITER_CHARS_PER_S as f64).ceil() as u64;
        let reading = (self.total as u64).saturating_mul(BUBBLE_READ_MS_PER_CHAR).max(BUBBLE_READ_MIN_MS);
        self.start_ms.saturating_add(typing).saturating_add(reading)
    }
}

/// Small rounded tag with the visitor's nickname, centered at `center` (pixmap px).
pub fn draw_name_tag(pm: &mut PixmapMut<'_>, fonts: &mut Fonts, text: &str, center: PointF, scale: f32) {
    let (w, h) = name_tag_size(fonts, text, scale);
    let rect = RectF::from_xywh((center.x - w * 0.5).round(), (center.y - h * 0.5).round(), w, h);
    let pill = rect.inflate(-scale);
    let accent = accent(CharacterId::Visitor);
    if let Some(path) = rounded_rect(&pill, pill.height() * 0.5) {
        fill(pm, &path, color(PAPER, 240), Transform::identity());
        stroke(pm, &path, color(accent, 255), 1.5 * scale, Transform::identity());
    }
    let px = NAME_TAG_FONT_PX * scale;
    let x = (rect.center().x - fonts.measure(Face::UiBold, px, text) * 0.5).round();
    let baseline = rect.top + (h - fonts.line_height(Face::UiBold, px)) * 0.5 + fonts.ascent(Face::UiBold, px);
    fonts.draw(pm, &TextStyle { face: Face::UiBold, px, color: color(shade(accent, 0.5), 255) }, text, PointF::new(x, baseline));
}

/// Tag size in px for layer sizing.
pub fn name_tag_size(fonts: &mut Fonts, text: &str, scale: f32) -> (f32, f32) {
    let px = NAME_TAG_FONT_PX * scale;
    let w = fonts.measure(Face::UiBold, px, text) + 2.0 * NAME_TAG_PAD_X * scale;
    let h = fonts.line_height(Face::UiBold, px) + 2.0 * NAME_TAG_PAD_Y * scale;
    (w.ceil(), h.ceil())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::text::nfc;
    use crate::render::text::tests::system_fonts;
    use tiny_skia::Pixmap;

    const WORK: RectF = RectF::new(0.0, 0.0, 1920.0, 1040.0);

    fn spec(text: &str, choices: &[&str]) -> BubbleSpec {
        BubbleSpec { text: text.to_string(), choices: choices.iter().map(|c| c.to_string()).collect(), speaker: CharacterId::Giot, style: BubbleStyle::Speech }
    }

    fn speaker_at(feet_x: f32, feet_y: f32) -> (PointF, RectF) {
        let speaker = RectF::new(feet_x - 50.0, feet_y - 140.0, feet_x + 50.0, feet_y);
        (PointF::new(feet_x, speaker.top), speaker)
    }

    fn inside(inner: &RectF, outer: &RectF) -> bool {
        inner.left >= outer.left && inner.top >= outer.top && inner.right <= outer.right && inner.bottom <= outer.bottom
    }

    #[test]
    fn layout_wraps_within_the_max_width_and_keeps_buttons_inside_the_body() {
        let mut fonts = system_fonts();
        let long = "Ê... bạn uống nước chưa đó? Tui chờ nãy giờ á, uống một ngụm thôi nha!";
        let choice_sets: [&[&str]; 4] = [&[], &["Uống rồi!", "Lát nữa"], &["Uống rồi!", "Lát nữa", "Trà sữa tính hông?"], &["Tuyệt!", "Bình thường", "Mệt quá"]];
        for scale in [1.0, 1.25, 2.0] {
            for choices in choice_sets {
                for text in ["Mát.", long] {
                    let l = layout(&spec(text, choices), &mut fonts, scale);
                    let body = RectF::from_xywh(0.0, 0.0, l.size.0, l.size.1);
                    assert!(l.size.0 <= BUBBLE_MAX_WIDTH_LOGICAL * scale + 1.0, "{scale} {choices:?}: width {}", l.size.0);
                    for line in &l.lines {
                        assert!(fonts.measure(Face::Ui, l.font_px, line) <= l.size.0 - 2.0 * PAD_X * scale);
                        assert!(!line.starts_with(' ') && !line.ends_with(' ') && !line.contains("  "), "{line:?}");
                    }
                    let given: String = nfc(text).chars().filter(|c| !c.is_whitespace()).collect();
                    let kept: String = l.lines.concat().chars().filter(|c| !c.is_whitespace()).collect();
                    assert_eq!(kept, given);
                    let word_gaps: usize = l.lines.iter().map(|x| x.matches(' ').count()).sum();
                    assert_eq!(l.chars, given.chars().count() + word_gaps);
                    assert_eq!(l.buttons.len(), choices.len());
                    for (i, b) in l.buttons.iter().enumerate() {
                        assert!(inside(b, &body), "button {b:?} outside {body:?}");
                        for other in &l.buttons[i + 1..] {
                            assert!(!b.intersects(other));
                        }
                    }
                    let text_bottom = PAD_Y * scale + l.lines.len() as f32 * l.line_height;
                    assert!(l.buttons.iter().all(|b| b.top >= text_bottom));
                    assert_eq!(l.chars, l.lines.iter().map(|x| x.chars().count()).sum::<usize>());
                }
            }
        }
        assert!(layout(&spec(long, &[]), &mut fonts, 1.0).lines.len() >= 2);
    }

    #[test]
    fn an_over_wide_label_shrinks_inside_a_capped_button() {
        let mut fonts = system_fonts();
        let label = "Nút này có cái nhãn dài thiệt là dài luôn đó nha";
        for scale in [1.0, 1.25, 2.0] {
            let natural = fonts.measure(Face::UiBold, BUTTON_FONT_PX * scale, label) + 2.0 * BUTTON_PAD_X * scale;
            assert!(natural > BUBBLE_MAX_WIDTH_LOGICAL * scale, "the label must overflow to exercise the cap");
            for (text, style) in [("Mát.", BubbleStyle::Speech), ("", BubbleStyle::Speech), ("Zzz...", BubbleStyle::Thought)] {
                let l = layout(&BubbleSpec { style, ..spec(text, &[label, "Lát nữa"]) }, &mut fonts, scale);
                assert!(l.size.0 <= BUBBLE_MAX_WIDTH_LOGICAL * scale + 1.0, "{scale} {style:?}: width {}", l.size.0);
                let body = RectF::from_xywh(0.0, 0.0, l.size.0, l.size.1);
                assert!(l.buttons.iter().all(|b| inside(b, &body)));
                let wide = l.buttons[0];
                let (px, w) = label_fit(&mut fonts, label, wide.width(), scale);
                assert!(px < BUTTON_FONT_PX * scale);
                assert!(fonts.measure(Face::UiBold, px, label) <= wide.width() - 2.0 * BUTTON_PAD_X * scale + 0.01);
                assert!((w - fonts.measure(Face::UiBold, px, label)).abs() < 0.5);
                assert_eq!(label_fit(&mut fonts, "Lát nữa", l.buttons[1].width(), scale).0, BUTTON_FONT_PX * scale);
            }
        }
    }

    #[test]
    fn empty_text_with_choices_is_a_button_strip() {
        let mut fonts = system_fonts();
        let strip = layout(&spec("", &["Uống rồi!", "Lát nữa"]), &mut fonts, 1.0);
        assert!(strip.lines.is_empty());
        assert_eq!(strip.chars, 0);
        assert!(Typewriter::new(0, strip.chars).done(0));
        assert_eq!(strip.buttons.len(), 2);
        assert_eq!(strip.buttons[0].top, strip.buttons[1].top);
        let with_text = layout(&spec("Uống nước nha!", &["Uống rồi!", "Lát nữa"]), &mut fonts, 1.0);
        assert!(strip.size.1 < with_text.size.1);
    }

    #[test]
    fn thought_bubbles_leave_room_for_the_cloud() {
        let mut fonts = system_fonts();
        let speech = layout(&spec("Zzz...", &[]), &mut fonts, 1.0);
        let thought = layout(&BubbleSpec { style: BubbleStyle::Thought, ..spec("Zzz...", &[]) }, &mut fonts, 1.0);
        assert_eq!(speech.lines, thought.lines);
        assert!(thought.size.0 > speech.size.0 && thought.size.1 > speech.size.1);
    }

    #[test]
    fn bubble_sits_above_the_head_when_there_is_room() {
        let (anchor, speaker) = speaker_at(900.0, 1040.0);
        let p = place((200.0, 80.0), anchor, speaker, WORK, 1.0);
        assert_eq!(p.tail, TailDir::Down);
        assert!(p.body.bottom <= speaker.top);
        assert!((p.body.center().x - anchor.x).abs() <= 1.0);
        assert!(p.tail_tip.y > p.body.bottom && p.tail_tip.y < speaker.top);
        assert!(inside(&p.rect, &WORK) && inside(&p.body, &p.rect));
    }

    #[test]
    fn placement_flips_at_each_work_area_edge() {
        let size = (220.0, 90.0);
        // Top edge: no room above the head -> below.
        let (anchor, speaker) = speaker_at(900.0, 150.0);
        let p = place(size, anchor, speaker, WORK, 1.0);
        assert_eq!(p.tail, TailDir::Up);
        assert!(p.body.top >= speaker.bottom);
        // A speaker as tall as the work area: beside it, on the roomier side.
        let tall = RectF::new(1700.0, 20.0, 1800.0, 1020.0);
        let p = place(size, PointF::new(1750.0, 20.0), tall, WORK, 1.0);
        assert_eq!(p.tail, TailDir::Right);
        assert!(p.body.right <= tall.left);
        let tall = RectF::new(100.0, 20.0, 200.0, 1020.0);
        let p = place(size, PointF::new(150.0, 20.0), tall, WORK, 1.0);
        assert_eq!(p.tail, TailDir::Left);
        assert!(p.body.left >= tall.right);
        // Left and right edges: the body slides inside, the tail still points at the speaker.
        for feet_x in [10.0, 1910.0] {
            let (anchor, speaker) = speaker_at(feet_x, 1040.0);
            let p = place(size, anchor, speaker, WORK, 1.0);
            assert_eq!(p.tail, TailDir::Down);
            assert!(inside(&p.rect, &WORK));
            assert!((p.tail_tip.x - anchor.x).abs() < (p.body.center().x - anchor.x).abs());
        }
    }

    #[test]
    fn placement_never_covers_the_speaker_and_stays_in_the_work_area() {
        let works = [WORK, RectF::new(-1920.0, 0.0, 0.0, 1080.0), RectF::new(0.0, 48.0, 1366.0, 768.0), RectF::new(62.0, 0.0, 2560.0, 1440.0)];
        for work in works {
            for scale in [1.0, 1.5, 2.0] {
                let size = (220.0 * scale, 90.0 * scale);
                for fx in [0.05, 0.3, 0.5, 0.95] {
                    for fy in [0.1, 0.25, 0.6, 1.0] {
                        let feet = PointF::new(work.left + work.width() * fx, work.top + work.height() * fy);
                        let speaker = RectF::new(feet.x - 50.0 * scale, feet.y - 140.0 * scale, feet.x + 50.0 * scale, feet.y);
                        let p = place(size, PointF::new(feet.x, speaker.top), speaker, work, scale);
                        assert!(!p.body.intersects(&speaker), "{work:?} {feet:?}: {p:?}");
                        assert!(inside(&p.rect, &work), "{work:?} {feet:?}: {p:?}");
                        assert_eq!((p.body.width(), p.body.height()), size);
                    }
                }
            }
        }
    }

    #[test]
    fn button_strip_avoids_the_postcard() {
        let card = RectF::from_xywh(800.0, 400.0, 312.0, 222.0);
        let p = place((180.0, 40.0), PointF::new(card.center().x, card.top), card, WORK, 1.0);
        assert!(!p.body.intersects(&card));
        let card_at_top = RectF::from_xywh(800.0, 10.0, 312.0, 222.0);
        let p = place((180.0, 40.0), PointF::new(card_at_top.center().x, card_at_top.top), card_at_top, WORK, 1.0);
        assert_eq!(p.tail, TailDir::Up);
        assert!(!p.body.intersects(&card_at_top));
    }

    #[test]
    fn hit_finds_buttons_body_tail_and_outside() {
        let mut fonts = system_fonts();
        let l = layout(&spec("Uống nước đi mà~", &["Uống rồi!", "Lát nữa"]), &mut fonts, 1.0);
        let (anchor, speaker) = speaker_at(900.0, 1040.0);
        let p = place(l.size, anchor, speaker, WORK, 1.0);
        for (i, b) in l.buttons.iter().enumerate() {
            assert_eq!(hit(&l, &p, b.translate(p.body.left, p.body.top).center()), BubbleHit::Button(i));
        }
        assert_eq!(hit(&l, &p, PointF::new(p.body.center().x, p.body.top + 4.0)), BubbleHit::Body);
        assert_eq!(hit(&l, &p, PointF::new(p.tail_tip.x, p.tail_tip.y - 3.0)), BubbleHit::Body);
        assert_eq!(hit(&l, &p, PointF::new(p.body.left - 10.0, p.body.top)), BubbleHit::Outside);
        assert_eq!(hit(&l, &p, anchor.offset(0.0, 5.0)), BubbleHit::Outside);
    }

    #[test]
    fn typewriter_reveals_at_the_configured_speed() {
        let mut tw = Typewriter::new(1_000, 45);
        assert_eq!(tw.revealed(0), 0);
        assert_eq!(tw.revealed(1_000), 0);
        let one_second = (TYPEWRITER_CHARS_PER_S as usize).min(45);
        assert_eq!(tw.revealed(2_000), one_second);
        assert!(tw.revealed(1_500) <= tw.revealed(1_700));
        assert_eq!(tw.revealed(u64::MAX), 45);
        assert!(!tw.done(1_500));
        let typed_at = 1_000 + (45.0 * 1000.0 / TYPEWRITER_CHARS_PER_S).ceil() as u64;
        assert!(tw.done(typed_at) && !tw.done(typed_at - 1));
        tw.finish();
        assert!(tw.done(1_001));
        assert_eq!(tw.revealed(1_001), 45);
    }

    #[test]
    fn read_deadline_follows_typing_plus_reading_time() {
        let short = Typewriter::new(500, 4);
        let typed = 500 + (4.0 * 1000.0 / TYPEWRITER_CHARS_PER_S).ceil() as u64;
        assert_eq!(short.read_deadline_ms(), typed + BUBBLE_READ_MIN_MS);
        let long = Typewriter::new(500, 60);
        let typed = 500 + (60.0 * 1000.0 / TYPEWRITER_CHARS_PER_S).ceil() as u64;
        assert_eq!(long.read_deadline_ms(), typed + (60 * BUBBLE_READ_MS_PER_CHAR).max(BUBBLE_READ_MIN_MS));
        assert!(long.read_deadline_ms() > short.read_deadline_ms());
        let mut clicked = long;
        clicked.finish();
        assert_eq!(clicked.read_deadline_ms(), long.read_deadline_ms());
    }

    #[test]
    fn buttons_are_drawn_only_once_fully_typed() {
        let mut fonts = system_fonts();
        let s = spec("Uống nước nha!", &["Uống rồi!", "Lát nữa"]);
        let l = layout(&s, &mut fonts, 1.0);
        let (anchor, speaker) = speaker_at(900.0, 1040.0);
        let p = place(l.size, anchor, speaker, WORK, 1.0);
        let render = |revealed: usize, hover: Option<usize>, fonts: &mut Fonts| {
            let mut pm = Pixmap::new(p.rect.width() as u32, p.rect.height() as u32).unwrap();
            draw(&mut pm.as_mut(), &s, &l, &p, revealed, hover, 1.0, fonts);
            pm
        };
        let button = l.buttons[0].translate(p.body.left - p.rect.left, p.body.top - p.rect.top);
        let probe = |pm: &Pixmap| {
            let (x, y) = (button.left as u32 + 3, button.center().y as u32);
            pm.pixel(x, y).map(|c| (c.red(), c.green(), c.blue(), c.alpha()))
        };
        let typing = render(3, None, &mut fonts);
        let typed = render(l.chars, None, &mut fonts);
        let hovered = render(l.chars, Some(0), &mut fonts);
        assert!(probe(&typing).is_some_and(|(r, g, b, a)| r.min(g).min(b) >= 236 && a == 255), "bare paper under the button: {:?}", probe(&typing));
        assert_ne!(probe(&typed), probe(&typing));
        assert_ne!(probe(&hovered), probe(&typed));
        assert_ne!(typing.data(), render(l.chars - 1, None, &mut fonts).data());
        let corner = typed.pixel(0, 0).map(|c| c.alpha());
        assert_eq!(corner, Some(0));
    }

    #[test]
    fn a_new_bubble_grows_out_of_its_tail_and_settles() {
        let mut fonts = system_fonts();
        let s = spec("Uống nước nha!", &[]);
        let l = layout(&s, &mut fonts, 1.0);
        let (anchor, speaker) = speaker_at(900.0, 1040.0);
        let p = place(l.size, anchor, speaker, WORK, 1.0);
        let mut render = |pop: f32| {
            let mut pm = Pixmap::new(p.rect.width() as u32, p.rect.height() as u32).unwrap();
            draw(&mut pm.as_mut(), &s, &l, &p, l.chars, None, pop, &mut fonts);
            pm
        };
        let ink = |pm: &Pixmap| pm.pixels().iter().filter(|c| c.alpha() > 0).count();
        let (start, early, settled) = (render(0.0), render(0.25), render(1.0));
        assert_eq!(ink(&start), 0);
        assert!(ink(&early) > 0 && ink(&early) < ink(&settled));
        assert_eq!(render(1.5).data(), settled.data());
    }

    #[test]
    fn name_tag_fits_its_size_and_grows_with_the_text() {
        let mut fonts = system_fonts();
        let (w1, h1) = name_tag_size(&mut fonts, "Mi", 1.0);
        let (w2, h2) = name_tag_size(&mut fonts, "Mèo Mướp Lầu Ba", 1.0);
        assert!(w2 > w1 && h1 == h2 && h1 > NAME_TAG_FONT_PX);
        let mut pm = Pixmap::new(w2 as u32 + 2, h2 as u32 + 2).unwrap();
        let center = PointF::new(pm.width() as f32 * 0.5, pm.height() as f32 * 0.5);
        draw_name_tag(&mut pm.as_mut(), &mut fonts, "Mèo Mướp Lầu Ba", center, 1.0);
        let w = pm.width() as usize;
        let opaque: Vec<usize> = pm.data().chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 0).map(|(i, _)| i % w).collect();
        assert!(!opaque.is_empty());
        assert!(opaque.iter().all(|&x| x >= 1 && x <= w2 as usize));
        let (w3, h3) = name_tag_size(&mut fonts, "Mi", 2.0);
        assert!(w3 >= 1.8 * w1 && w3 <= 2.2 * w1 && h3 >= 1.8 * h1 && h3 <= 2.2 * h1);
    }

    #[test]
    #[ignore]
    fn render_sheet() {
        let sheet = sheet::bubbles(1.0);
        crate::render::save_png_sheet(&sheet, "render_text_bubbles_1x").unwrap();
        let sheet = sheet::bubbles(2.0);
        crate::render::save_png_sheet(&sheet, "render_text_bubbles_2x").unwrap();
    }
}

#[cfg(test)]
mod sheet {
    use super::*;
    use crate::render::text::tests::system_fonts;
    use tiny_skia::{Pixmap, PixmapPaint};

    struct Case {
        spec: BubbleSpec,
        revealed: Option<usize>,
        hover: Option<usize>,
        pop: f32,
        /// Speaker feet in logical sheet px.
        feet: (f32, f32),
    }

    fn case(text: &str, choices: &[&str], speaker: CharacterId, style: BubbleStyle, feet: (f32, f32)) -> Case {
        let spec = BubbleSpec { text: text.to_string(), choices: choices.iter().map(|c| c.to_string()).collect(), speaker, style };
        Case { spec, revealed: None, hover: None, pop: 1.0, feet }
    }

    /// Every bubble variant around placeholder speakers on a desktop-colored background.
    pub(super) fn bubbles(scale: f32) -> Pixmap {
        let (w, h) = (1300.0, 840.0);
        let mut pm = Pixmap::new((w * scale) as u32, (h * scale) as u32).unwrap();
        pm.fill(rgba(58, 96, 128, 255));
        let mut fonts = system_fonts();
        let work = RectF::new(0.0, 0.0, w * scale, h * scale);
        let mut cases = vec![
            case("Ê... bạn uống nước chưa đó?", &["Uống rồi!", "Lát nữa"], CharacterId::Giot, BubbleStyle::Speech, (130.0, 300.0)),
            case("Thận của bạn nhờ tui nhắn: uống nước đi mà~ (^_^)", &["Uống rồi!", "Lát nữa", "Trà sữa tính hông?"], CharacterId::Giot, BubbleStyle::Speech, (430.0, 330.0)),
            case("Ăn trưa xong rồi, tráng miệng bằng ly nước nè!", &[], CharacterId::Giot, BubbleStyle::Speech, (740.0, 300.0)),
            case("Zzz...", &[], CharacterId::Giot, BubbleStyle::Thought, (1010.0, 300.0)),
            case("Bé xíu ở góc trên nè", &[], CharacterId::Giot, BubbleStyle::Speech, (1240.0, 150.0)),
            case("Hôm nay bạn thấy sao nè?", &["Tuyệt!", "Bình thường", "Mệt quá"], CharacterId::Giot, BubbleStyle::Speech, (700.0, 570.0)),
            case("Ê cưng~ uống tui hông, ngọt lắm nè", &["Uống Trà Sữa", "Đuổi đi"], CharacterId::TraSua, BubbleStyle::Speech, (140.0, 800.0)),
            case("Mát.", &[], CharacterId::CucDa, BubbleStyle::Speech, (390.0, 800.0)),
            case("Con ơi... {ten} chăm con giỏi ghê...", &[], CharacterId::MayMe, BubbleStyle::Thought, (640.0, 800.0)),
            case("Chủ tui uống 5 ly rồi á!", &[], CharacterId::Visitor, BubbleStyle::Speech, (930.0, 800.0)),
            case("", &["Uống rồi!", "Lát nữa"], CharacterId::Giot, BubbleStyle::Speech, (1170.0, 800.0)),
            case("Nhãn dài quá thì chữ trên nút thu nhỏ lại nè", &["Nút này có cái nhãn dài thiệt là dài luôn đó nha", "Lát nữa"], CharacterId::Giot, BubbleStyle::Speech, (250.0, 570.0)),
        ];
        cases[0].hover = Some(0);
        cases[2].revealed = Some(19);
        cases[8].pop = 0.45;
        cases[5].hover = Some(2);
        let speakers: Vec<(PointF, RectF)> = cases
            .iter()
            .map(|c| {
                let feet = PointF::new(c.feet.0 * scale, c.feet.1 * scale);
                (feet, RectF::new(feet.x - 45.0 * scale, feet.y - 120.0 * scale, feet.x + 45.0 * scale, feet.y))
            })
            .collect();
        for (_, speaker) in &speakers {
            if let Some(path) = rounded_rect(speaker, 30.0 * scale) {
                fill(&mut pm.as_mut(), &path, rgba(140, 200, 240, 150), Transform::identity());
            }
        }
        for (c, (feet, speaker)) in cases.iter().zip(&speakers) {
            let l = layout(&c.spec, &mut fonts, scale);
            let p = place(l.size, PointF::new(feet.x, speaker.top), *speaker, work, scale);
            let mut layer = Pixmap::new(p.rect.width() as u32, p.rect.height() as u32).unwrap();
            draw(&mut layer.as_mut(), &c.spec, &l, &p, c.revealed.unwrap_or(l.chars), c.hover, c.pop, &mut fonts);
            pm.draw_pixmap(p.rect.left as i32, p.rect.top as i32, layer.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        let tag_center = PointF::new(930.0 * scale, 815.0 * scale);
        let (tw, th) = name_tag_size(&mut fonts, "Mèo Mướp", scale);
        let mut tag = Pixmap::new(tw as u32, th as u32).unwrap();
        draw_name_tag(&mut tag.as_mut(), &mut fonts, "Mèo Mướp", PointF::new(tw * 0.5, th * 0.5), scale);
        pm.draw_pixmap((tag_center.x - tw * 0.5) as i32, (tag_center.y - th * 0.5) as i32, tag.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        pm
    }
}
