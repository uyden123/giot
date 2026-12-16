//! Paper cards on `LayerId::Card` (docs/arch/architecture.md § Cards): the daily quest card, the sticker book, the weekly diary page and the "Bạn có biết?" card.
//! Same hand-made look as the trip postcard; text is laid out with `Fonts` (handwriting font when available). Buttons are a button-only bubble above the card, not drawn here.
//! Every card is first laid out into a flat list of `Item`s in card pixels (`build`), so `size` and `draw` can never disagree about how much room the text takes.

use crate::diary::{DiaryPage, Doodle};
use crate::facts::FactTopic;
use crate::geom::{PointF, RectF};
use crate::quests::ActiveQuest;
use crate::render::stickers::draw_sticker;
use crate::render::text::{Face, Fonts, TextStyle};
use crate::render::{circle, fill, rgba, rounded_rect, stroke};
use crate::stickers::{StickerBook, StickerId, StickerSet, Stickers};
use crate::tuning::{STICKERS_PER_SET, STICKER_SETS};
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, Path, PathBuilder, PixmapMut, Transform};

// Geometry in logical px (multiplied by the monitor scale).
const SHADOW: f32 = 8.0;
const CORNER: f32 = 8.0;
const PAD: f32 = 18.0;
const TAPE_W: f32 = 56.0;
const TAPE_H: f32 = 15.0;
const TAPE_TILT_DEG: f32 = -3.0;
const GRID_STEP: f32 = 13.0;
const ROW_PITCH_EM: f32 = 1.4;

const QUEST_W: f32 = 272.0;
const QUEST_PX: f32 = 13.0;
const QUEST_INDENT: f32 = 24.0;
const QUEST_BAR_GAP: f32 = 8.0;
const QUEST_ROW_GAP: f32 = 13.0;

const STICKER_COLS: usize = 4;
const STICKER_CELL_W: f32 = 68.0;
const STICKER_ART: f32 = 54.0;
const STICKER_LABEL_PX: [f32; 3] = [10.0, 9.0, 8.0];
const STICKER_LABEL_LINES: usize = 2;
const STICKER_ROW_GAP: f32 = 8.0;

const DIARY_W: f32 = 296.0;
const DIARY_PAD: f32 = 26.0;
const DIARY_PX: f32 = 12.5;
const DIARY_SENTENCE_GAP: f32 = 3.0;
const CHART_H: f32 = 76.0;
const CHART_LABEL_H: f32 = 13.0;
const DOODLE_R: f32 = 7.0;

const FACT_W: f32 = 288.0;
const FACT_PAD: f32 = 22.0;
const FACT_PX_RANGE: (u32, u32) = (11, 15);
const FACT_TEXT_MAX_H: f32 = 210.0;

const INK: (u8, u8, u8) = (38, 66, 138);
const PENCIL: (u8, u8, u8) = (96, 86, 76);
const TEAL: (u8, u8, u8) = (74, 152, 150);
const CORAL: (u8, u8, u8) = (232, 118, 104);
const MUSTARD: (u8, u8, u8) = (226, 170, 62);
const TAPE_COLORS: [(u8, u8, u8); 3] = [TEAL, CORAL, MUSTARD];

fn color((r, g, b): (u8, u8, u8), a: u8) -> Color {
    rgba(r, g, b, a)
}

/// What a card shows.
#[derive(Clone, Debug)]
pub enum CardSpec {
    /// Today's three quests with progress, the weekly quest, and the dew balance.
    Quests { today: Vec<(String, ActiveQuest)>, weekly: Option<(String, ActiveQuest)>, dew: u32 },
    /// One page of the sticker book (`page` 0-based, 8 stickers a page = one set).
    StickerBook { page: usize, book: StickerBook, defs: Stickers },
    Diary(DiaryPage),
    Fact { topic: FactTopic, text: String },
}

/// One drawn thing, positioned in card pixels (origin at the card's top-left).
enum Item {
    Text { style: TextStyle, x: f32, baseline: f32, text: String },
    Rule { x0: f32, x1: f32, y: f32, color: Color, width: f32 },
    Progress { x: f32, y: f32, w: f32, frac: f32, done: bool },
    Box { cx: f32, cy: f32, r: f32, done: bool },
    Drop { cx: f32, cy: f32, r: f32 },
    Sticker { id: StickerId, rect: RectF, owned: bool, newest: bool },
    Dots { cx: f32, y: f32, count: usize, active: usize },
    Chart { rect: RectF, values: [Option<u32>; 7], goal: u32, best: Option<usize> },
    Doodle { kind: Doodle, cx: f32, cy: f32, r: f32, rot: f32 },
    Tag { rect: RectF, color: Color },
}

struct Built {
    w: f32,
    h: f32,
    tape: Color,
    grid: bool,
    items: Vec<Item>,
}

/// Card size in physical px for the monitor `scale` (the layer rect), measured with `fonts` so the text always fits.
pub fn size(spec: &CardSpec, scale: f32, fonts: &mut Fonts) -> (f32, f32) {
    let card = build(spec, scale, fonts);
    (card.w + 2.0 * SHADOW * scale, card.h + 2.0 * SHADOW * scale)
}

/// Draws the card centered in `rect` (a layer rect of at least `size`); `t` is seconds, used only for small twinkles.
pub fn draw(pm: &mut PixmapMut<'_>, spec: &CardSpec, rect: RectF, scale: f32, t: f32, fonts: &mut Fonts) {
    let card = build(spec, scale, fonts);
    let origin = PointF::new(rect.left + (rect.width() - card.w) * 0.5, rect.top + (rect.height() - card.h) * 0.5);
    draw_paper(pm, &card, origin, scale);
    let ts = Transform::from_translate(origin.x, origin.y);
    for item in &card.items {
        draw_item(pm, item, origin, ts, scale, t, fonts);
    }
}

/// Pages in the sticker book (one per `StickerSet`).
pub fn sticker_pages() -> usize {
    crate::tuning::STICKER_SETS
}

fn build(spec: &CardSpec, s: f32, fonts: &mut Fonts) -> Built {
    match spec {
        CardSpec::Quests { today, weekly, dew } => build_quests(today, weekly.as_ref(), *dew, s, fonts),
        CardSpec::StickerBook { page, book, defs } => build_stickers(*page, book, defs, s, fonts),
        CardSpec::Diary(page) => build_diary(page, s, fonts),
        CardSpec::Fact { topic, text } => build_fact(*topic, text, s, fonts),
    }
}

fn hand(px: f32, c: Color) -> TextStyle {
    TextStyle { face: Face::Hand, px, color: c }
}

fn ui(face: Face, px: f32, c: Color) -> TextStyle {
    TextStyle { face, px, color: c }
}

/// Pushes one line of text whose top sits at `y`; returns the y below it.
fn push_line(items: &mut Vec<Item>, fonts: &mut Fonts, style: TextStyle, x: f32, y: f32, text: &str) -> f32 {
    let baseline = y + fonts.ascent(style.face, style.px);
    items.push(Item::Text { style, x, baseline, text: text.to_string() });
    y + fonts.line_height(style.face, style.px)
}

fn build_quests(today: &[(String, ActiveQuest)], weekly: Option<&(String, ActiveQuest)>, dew: u32, s: f32, fonts: &mut Fonts) -> Built {
    let (w, pad) = (QUEST_W * s, PAD * s);
    let mut items = Vec::new();
    let mut y = pad + TAPE_H * 0.5 * s;
    y = push_line(&mut items, fonts, hand(17.0 * s, color(INK, 255)), pad, y, "Nhiệm vụ hôm nay") + 3.0 * s;
    items.push(Item::Rule { x0: pad, x1: w - pad, y: y - 1.0 * s, color: color(PENCIL, 90), width: 1.0 * s });
    if today.is_empty() {
        y = push_line(&mut items, fonts, hand(QUEST_PX * s, color(INK, 200)), pad, y + 6.0 * s, "Sáng mai Giọt phát nhiệm vụ mới nha.") + 6.0 * s;
    }
    for (title, quest) in today {
        y = push_quest_row(&mut items, fonts, s, w, title, quest, y + 8.0 * s);
    }
    if let Some((title, quest)) = weekly {
        y += 6.0 * s;
        y = push_line(&mut items, fonts, hand(14.0 * s, color(CORAL, 255)), pad, y, "Nhiệm vụ cả tuần") + 2.0 * s;
        y = push_quest_row(&mut items, fonts, s, w, title, quest, y);
    }
    let footer_style = hand(QUEST_PX * s, color(PENCIL, 255));
    let footer_top = y + 6.0 * s;
    items.push(Item::Drop { cx: pad + 5.0 * s, cy: footer_top + fonts.line_height(footer_style.face, footer_style.px) * 0.55, r: 5.0 * s });
    y = push_line(&mut items, fonts, footer_style, pad + 16.0 * s, footer_top, &format!("Giọt sương: {dew}"));
    Built { w, h: y + pad, tape: color(TAPE_COLORS[0], 205), grid: true, items }
}

/// One quest: checkbox, wrapped title, "n/m" on the right and the pencil progress line under it. Returns the y below the row.
fn push_quest_row(items: &mut Vec<Item>, fonts: &mut Fonts, s: f32, w: f32, title: &str, quest: &ActiveQuest, y: f32) -> f32 {
    let (pad, px) = (PAD * s, QUEST_PX * s);
    let text_x = pad + QUEST_INDENT * s;
    let shown = quest.progress.min(quest.target);
    let count = format!("{shown}/{}", quest.target);
    let count_w = fonts.measure(Face::Hand, px, &count);
    let title_w = (w - pad - text_x - count_w - 8.0 * s).max(px * 4.0);
    let style = hand(px, color(INK, if quest.done { 150 } else { 255 }));
    let ascent = fonts.ascent(Face::Hand, px);
    let pitch = px * ROW_PITCH_EM;
    let rows = fonts.wrap(Face::Hand, px, title, title_w);
    let mut last_baseline = y + ascent;
    for (i, row) in rows.iter().enumerate() {
        last_baseline = y + ascent + pitch * i as f32;
        items.push(Item::Text { style, x: text_x, baseline: last_baseline, text: row.clone() });
    }
    let first_baseline = y + ascent;
    items.push(Item::Text { style: hand(px, color(if quest.done { TEAL } else { PENCIL }, 255)), x: w - pad - count_w, baseline: first_baseline, text: count });
    items.push(Item::Box { cx: pad + 7.0 * s, cy: first_baseline - px * 0.32, r: 6.5 * s, done: quest.done });
    let bar_y = last_baseline + QUEST_BAR_GAP * s;
    let frac = if quest.target == 0 { 1.0 } else { shown as f32 / quest.target as f32 };
    items.push(Item::Progress { x: text_x, y: bar_y, w: w - pad - text_x, frac, done: quest.done });
    bar_y + QUEST_ROW_GAP * s
}

/// The label under a sticker: at most two lines, shrunk, then cut with an ellipsis.
fn fit_label(fonts: &mut Fonts, text: &str, width: f32, s: f32) -> (f32, Vec<String>) {
    for px in STICKER_LABEL_PX {
        let rows = fonts.wrap(Face::Ui, px * s, text, width);
        if rows.len() <= STICKER_LABEL_LINES {
            return (px * s, rows);
        }
    }
    let px = STICKER_LABEL_PX[STICKER_LABEL_PX.len() - 1] * s;
    let mut rows = fonts.wrap(Face::Ui, px, text, width);
    rows.truncate(STICKER_LABEL_LINES);
    if let Some(last) = rows.last_mut() {
        while !last.is_empty() && fonts.measure(Face::Ui, px, &format!("{last}…")) > width {
            last.pop();
        }
        last.push('…');
    }
    (px, rows)
}

fn build_stickers(page: usize, book: &StickerBook, defs: &Stickers, s: f32, fonts: &mut Fonts) -> Built {
    let page = page % STICKER_SETS;
    let set = StickerSet::ALL[page];
    let (cell, pad) = (STICKER_CELL_W * s, PAD * s);
    let w = cell * STICKER_COLS as f32 + 2.0 * pad;
    let mut items = Vec::new();
    let mut y = pad + TAPE_H * 0.5 * s;
    let head_style = hand(16.0 * s, color(INK, 255));
    let owned = book.count_in(set);
    let counter = format!("{owned}/{STICKERS_PER_SET}");
    let counter_x = w - pad - fonts.measure(Face::Hand, 14.0 * s, &counter);
    items.push(Item::Text { style: hand(14.0 * s, color(CORAL, 255)), x: counter_x, baseline: y + fonts.ascent(Face::Hand, 14.0 * s) + 2.0 * s, text: counter });
    y = push_line(&mut items, fonts, head_style, pad, y, &format!("Sổ sticker: {}", set.name_vi())) + 6.0 * s;
    let art = STICKER_ART * s;
    let label_h = STICKER_LABEL_LINES as f32 * STICKER_LABEL_PX[0] * s * 1.3;
    for slot in 0..STICKERS_PER_SET {
        let (col, row) = (slot % STICKER_COLS, slot / STICKER_COLS);
        let cell_left = pad + col as f32 * cell;
        let top = y + row as f32 * (art + label_h + STICKER_ROW_GAP * s);
        let id = StickerId(u8::try_from(page * STICKERS_PER_SET + slot).unwrap_or(0));
        let have = book.has(id);
        let rect = RectF::from_xywh(cell_left + (cell - art) * 0.5, top, art, art);
        items.push(Item::Sticker { id, rect, owned: have, newest: book.newest == Some(id.0) });
        let name = if have { defs.get(id).map_or("Sticker", |d| d.name.as_str()) } else { "???" };
        let (px, rows) = fit_label(fonts, name, cell - 4.0 * s, s);
        let ink = if have { color(INK, 255) } else { color(PENCIL, 150) };
        for (i, text) in rows.into_iter().enumerate() {
            let width = fonts.measure(Face::Ui, px, &text);
            let baseline = top + art + 3.0 * s + fonts.ascent(Face::Ui, px) + px * 1.25 * i as f32;
            items.push(Item::Text { style: ui(Face::Ui, px, ink), x: cell_left + (cell - width) * 0.5, baseline, text });
        }
    }
    y += 2.0 * (art + label_h + STICKER_ROW_GAP * s);
    items.push(Item::Dots { cx: w * 0.5, y: y + 2.0 * s, count: STICKER_SETS, active: page });
    Built { w, h: y + 4.0 * s + pad, tape: color(TAPE_COLORS[1], 205), grid: true, items }
}

fn build_diary(page: &DiaryPage, s: f32, fonts: &mut Fonts) -> Built {
    let (w, pad, px) = (DIARY_W * s, DIARY_PAD * s, DIARY_PX * s);
    let text_w = w - 2.0 * pad;
    let mut items = Vec::new();
    let mut y = pad * 0.6 + TAPE_H * 0.5 * s;
    y = push_line(&mut items, fonts, hand(16.0 * s, color(INK, 255)), pad, y, "Nhật ký tuần của Giọt");
    y = push_line(&mut items, fonts, hand(12.0 * s, color(CORAL, 255)), pad, y, &page.heading) + 4.0 * s;
    let text_top = y;
    let pitch = px * ROW_PITCH_EM;
    let ascent = fonts.ascent(Face::Hand, px);
    for sentence in &page.lines {
        for row in fonts.wrap(Face::Hand, px, sentence, text_w) {
            let baseline = y + ascent;
            items.push(Item::Rule { x0: pad, x1: w - pad, y: baseline + 3.0 * s, color: color((150, 182, 214), 120), width: 0.8 * s });
            items.push(Item::Text { style: hand(px, color(INK, 255)), x: pad, baseline, text: row });
            y += pitch;
        }
        y += DIARY_SENTENCE_GAP * s;
    }
    let text_h = y - text_top;
    y += 8.0 * s;
    items.push(Item::Chart { rect: RectF::from_xywh(pad, y, text_w, CHART_H * s), values: page.chart, goal: page.goal, best: page.best_index });
    y += CHART_H * s + 6.0 * s;
    if let Some(note) = &page.chart_note {
        let note_px = px * 0.9;
        let ascent = fonts.ascent(Face::Hand, note_px);
        for row in fonts.wrap(Face::Hand, note_px, note, text_w) {
            items.push(Item::Text { style: hand(note_px, color(PENCIL, 255)), x: pad, baseline: y + ascent, text: row });
            y += note_px * ROW_PITCH_EM;
        }
    }
    y += 4.0 * s;
    let h = y + pad * 0.6;
    let r = DOODLE_R * s;
    let edge = pad * 0.5;
    let slots = [
        (w - 15.0 * s, 16.0 * s),
        (w - edge, text_top + text_h * 0.28),
        (edge, text_top + text_h * 0.5),
        (w - edge, text_top + text_h * 0.74),
        (edge, text_top + text_h * 0.12),
        (w - 17.0 * s, h - 15.0 * s),
        (17.0 * s, h - 15.0 * s),
    ];
    for (i, (kind, (cx, cy))) in page.doodles.iter().zip(slots).enumerate() {
        let rot = (((i * 37) % 50) as f32 - 25.0).to_radians();
        items.push(Item::Doodle { kind: *kind, cx, cy, r, rot });
    }
    Built { w, h, tape: color(TAPE_COLORS[2], 205), grid: false, items }
}

fn build_fact(topic: FactTopic, text: &str, s: f32, fonts: &mut Fonts) -> Built {
    let (w, pad) = (FACT_W * s, FACT_PAD * s);
    let mut items = Vec::new();
    let mut y = pad * 0.6 + TAPE_H * 0.5 * s;
    let head_top = y;
    y = push_line(&mut items, fonts, hand(21.0 * s, color(CORAL, 255)), pad, y, "Bạn có biết?") + 4.0 * s;
    items.push(Item::Doodle { kind: Doodle::Sparkle, cx: w - pad - 6.0 * s, cy: head_top + 13.0 * s, r: 8.0 * s, rot: 0.2 });
    let name_style = ui(Face::UiBold, 10.5 * s, color((255, 255, 255), 255));
    let tag_w = fonts.measure(Face::UiBold, name_style.px, topic.name_vi()) + 16.0 * s;
    let tag_h = 17.0 * s;
    let tag_color = color(TAPE_COLORS[topic.index() % TAPE_COLORS.len()], 235);
    items.push(Item::Tag { rect: RectF::from_xywh(pad, y, tag_w, tag_h), color: tag_color });
    let name_baseline = y + (tag_h + fonts.ascent(Face::UiBold, name_style.px) - fonts.line_height(Face::UiBold, name_style.px) * 0.5) * 0.5 + 1.0 * s;
    items.push(Item::Text { style: name_style, x: pad + 8.0 * s, baseline: name_baseline, text: topic.name_vi().to_string() });
    y += tag_h + 10.0 * s;
    let text_w = w - 2.0 * pad;
    let (mut px, mut rows) = (0.0, Vec::new());
    for size in (FACT_PX_RANGE.0..=FACT_PX_RANGE.1).rev() {
        px = size as f32 * s;
        rows = fonts.wrap(Face::Hand, px, text, text_w);
        if rows.len() as f32 * px * ROW_PITCH_EM <= FACT_TEXT_MAX_H * s {
            break;
        }
    }
    let ascent = fonts.ascent(Face::Hand, px);
    for row in rows {
        items.push(Item::Text { style: hand(px, color(INK, 255)), x: pad, baseline: y + ascent, text: row });
        y += px * ROW_PITCH_EM;
    }
    Built { w, h: y + pad * 0.8, tape: color(TAPE_COLORS[2], 205), grid: true, items }
}

fn draw_paper(pm: &mut PixmapMut<'_>, card: &Built, origin: PointF, s: f32) {
    let ts = Transform::from_translate(origin.x, origin.y);
    let body = RectF::from_xywh(0.0, 0.0, card.w, card.h);
    let Some(path) = rounded_rect(&body, CORNER * s) else { return };
    fill(pm, &path, rgba(20, 40, 70, 28), ts.pre_translate(0.0, 1.0 * s));
    fill(pm, &path, rgba(20, 40, 70, 40), ts.pre_translate(0.0, 2.5 * s));
    fill(pm, &path, rgba(255, 250, 238, 255), ts);
    if card.grid {
        let step = GRID_STEP * s;
        let mut lines = PathBuilder::new();
        let mut x = step;
        while x < card.w - step * 0.5 {
            lines.move_to(x, step * 0.5);
            lines.line_to(x, card.h - step * 0.5);
            x += step;
        }
        let mut y = step;
        while y < card.h - step * 0.5 {
            lines.move_to(step * 0.5, y);
            lines.line_to(card.w - step * 0.5, y);
            y += step;
        }
        if let Some(lines) = lines.finish() {
            stroke(pm, &lines, rgba(150, 182, 214, 52), 0.6 * s, ts);
        }
    }
    stroke(pm, &path, rgba(222, 206, 178, 255), 1.0 * s, ts);
    let tape = RectF::from_xywh(-TAPE_W * 0.5 * s, -TAPE_H * 0.5 * s, TAPE_W * s, TAPE_H * s);
    if let Some(tape_path) = rounded_rect(&tape, 1.5 * s) {
        let tape_ts = Transform::from_translate(origin.x + card.w * 0.5, origin.y + 3.0 * s).pre_rotate(TAPE_TILT_DEG);
        fill(pm, &tape_path, card.tape, tape_ts);
        stroke(pm, &tape_path, rgba(255, 255, 255, 90), 0.8 * s, tape_ts);
    }
}

fn draw_item(pm: &mut PixmapMut<'_>, item: &Item, origin: PointF, ts: Transform, s: f32, t: f32, fonts: &mut Fonts) {
    match item {
        Item::Text { style, x, baseline, text } => fonts.draw(pm, style, text, PointF::new(origin.x + x, origin.y + baseline)),
        Item::Rule { x0, x1, y, color, width } => {
            if let Some(path) = pencil_path(*x0, *x1, *y, 0.9 * s, s, (*y * 7.0) as u32) {
                stroke(pm, &path, *color, *width, ts);
            }
        }
        Item::Progress { x, y, w, frac, done } => draw_progress(pm, ts, s, (*x, *y, *w), *frac, *done),
        Item::Box { cx, cy, r, done } => draw_box(pm, ts, s, (*cx, *cy, *r), *done),
        Item::Drop { cx, cy, r } => {
            if let Some(path) = drop_path(*cx, *cy, *r) {
                fill(pm, &path, rgba(120, 190, 232, 235), ts);
                stroke(pm, &path, rgba(60, 120, 190, 255), 1.0 * s, ts);
            }
        }
        Item::Sticker { id, rect, owned, newest } => {
            let moved = RectF::new(rect.left + origin.x, rect.top + origin.y, rect.right + origin.x, rect.bottom + origin.y);
            draw_sticker(pm, *id, moved, *owned, t);
            if *newest {
                draw_new_mark(pm, ts, s, t, rect);
            }
        }
        Item::Dots { cx, y, count, active } => {
            for i in 0..*count {
                let x = cx + (i as f32 - (*count as f32 - 1.0) * 0.5) * 11.0 * s;
                let c = if i == *active { color(CORAL, 255) } else { color(PENCIL, 80) };
                if let Some(dot) = circle(x, *y, if i == *active { 3.2 * s } else { 2.4 * s }) {
                    fill(pm, &dot, c, ts);
                }
            }
        }
        Item::Chart { rect, values, goal, best } => draw_chart(pm, ts, s, t, fonts, origin, rect, values, *goal, *best),
        Item::Doodle { kind, cx, cy, r, rot } => draw_doodle(pm, *kind, Transform::from_translate(origin.x + cx, origin.y + cy).pre_rotate(rot.to_degrees()), *r),
        Item::Tag { rect, color } => {
            if let Some(path) = rounded_rect(rect, 3.0 * s) {
                fill(pm, &path, *color, ts);
            }
        }
    }
}

fn hash01(seed: u32) -> f32 {
    f32::from((seed.wrapping_mul(2_654_435_761) >> 12 & 0xffff) as u16) / 65_535.0
}

/// A hand-drawn horizontal line: a polyline with small deterministic wobble.
fn pencil_path(x0: f32, x1: f32, y: f32, amp: f32, s: f32, seed: u32) -> Option<Path> {
    let steps = (((x1 - x0) / (10.0 * s)).ceil() as u32).max(1);
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y + (hash01(seed) - 0.5) * amp);
    for k in 1..=steps {
        pb.line_to(x0 + (x1 - x0) * k as f32 / steps as f32, y + (hash01(seed.wrapping_add(k)) - 0.5) * amp);
    }
    pb.finish()
}

fn draw_progress(pm: &mut PixmapMut<'_>, ts: Transform, s: f32, (x, y, w): (f32, f32, f32), frac: f32, done: bool) {
    if let Some(track) = pencil_path(x, x + w, y, 1.2 * s, s, 11) {
        stroke(pm, &track, color(PENCIL, 70), 1.5 * s, ts);
    }
    let frac = frac.clamp(0.0, 1.0);
    if frac <= 0.0 {
        return;
    }
    let ink = if done { MUSTARD } else { TEAL };
    if let Some(bar) = pencil_path(x, x + w * frac, y, 1.2 * s, s, 11) {
        stroke(pm, &bar, color(ink, 235), 2.8 * s, ts);
    }
    let mut tick = PathBuilder::new();
    tick.move_to(x + w * frac, y - 3.5 * s);
    tick.line_to(x + w * frac, y + 3.5 * s);
    if let Some(tick) = tick.finish() {
        stroke(pm, &tick, color(ink, 255), 1.6 * s, ts);
    }
}

fn draw_box(pm: &mut PixmapMut<'_>, ts: Transform, s: f32, (cx, cy, r): (f32, f32, f32), done: bool) {
    if let Some(ring) = circle(cx, cy, r) {
        stroke(pm, &ring, color(if done { TEAL } else { PENCIL }, 220), 1.3 * s, ts);
    }
    if done {
        let mut tick = PathBuilder::new();
        tick.move_to(cx - r * 0.5, cy + r * 0.05);
        tick.line_to(cx - r * 0.1, cy + r * 0.5);
        tick.line_to(cx + r * 0.75, cy - r * 0.55);
        if let Some(tick) = tick.finish() {
            stroke(pm, &tick, color(TEAL, 255), 2.2 * s, ts);
        }
    }
}

/// A coral ring and a twinkling spark on the newest sticker.
fn draw_new_mark(pm: &mut PixmapMut<'_>, ts: Transform, s: f32, t: f32, rect: &RectF) {
    if let Some(ring) = rounded_rect(&RectF::new(rect.left - 2.0 * s, rect.top - 2.0 * s, rect.right + 2.0 * s, rect.bottom + 2.0 * s), 7.0 * s) {
        stroke(pm, &ring, color(CORAL, 200), 1.4 * s, ts);
    }
    let r = (4.5 + (t * 4.0).sin()) * s;
    if let Some(spark) = sparkle_path(r) {
        fill(pm, &spark, color(MUSTARD, 255), ts.pre_translate(rect.right - 1.0 * s, rect.top + 1.0 * s));
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_chart(pm: &mut PixmapMut<'_>, ts: Transform, s: f32, t: f32, fonts: &mut Fonts, origin: PointF, rect: &RectF, values: &[Option<u32>; 7], goal: u32, best: Option<usize>) {
    let label_px = 9.5 * s;
    let floor_y = rect.bottom - CHART_LABEL_H * s;
    let top_y = rect.top + 21.0 * s;
    let peak = values.iter().flatten().copied().chain([goal]).max().unwrap_or(1).max(1) as f32;
    let height_of = |v: u32| (floor_y - top_y) * v as f32 / peak;
    let cell = rect.width() / 7.0;
    let mut axis = PathBuilder::new();
    axis.move_to(rect.left, floor_y);
    axis.line_to(rect.right, floor_y);
    if let Some(axis) = axis.finish() {
        stroke(pm, &axis, color(PENCIL, 150), 1.1 * s, ts);
    }
    if goal > 0 {
        let gy = floor_y - height_of(goal);
        let mut dashes = PathBuilder::new();
        let mut x = rect.left;
        while x < rect.right {
            dashes.move_to(x, gy);
            dashes.line_to((x + 5.0 * s).min(rect.right), gy);
            x += 9.0 * s;
        }
        if let Some(dashes) = dashes.finish() {
            stroke(pm, &dashes, color(CORAL, 230), 1.2 * s, ts);
        }
    }
    const DAY_LABELS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];
    for (i, (value, label)) in values.iter().zip(DAY_LABELS).enumerate() {
        let cx = rect.left + cell * (i as f32 + 0.5);
        let label_w = fonts.measure(Face::Ui, label_px, label);
        let is_best = best == Some(i);
        let label_style = ui(if is_best { Face::UiBold } else { Face::Ui }, label_px, color(if is_best { CORAL } else { PENCIL }, 255));
        fonts.draw(pm, &label_style, label, PointF::new(origin.x + cx - label_w * 0.5, origin.y + rect.bottom - 2.0 * s));
        match value {
            Some(v) if *v > 0 => {
                let bar = RectF::new(cx - cell * 0.27, floor_y - height_of(*v), cx + cell * 0.27, floor_y);
                if let Some(path) = rounded_rect(&bar, 2.0 * s) {
                    fill(pm, &path, color(if is_best { MUSTARD } else { TEAL }, 215), ts);
                    stroke(pm, &path, color(PENCIL, 120), 0.9 * s, ts);
                }
                let text = v.to_string();
                let text_w = fonts.measure(Face::Ui, label_px, &text);
                fonts.draw(pm, &ui(Face::Ui, label_px, color(INK, 255)), &text, PointF::new(origin.x + cx - text_w * 0.5, origin.y + bar.top - 2.5 * s));
                if is_best {
                    if let Some(star) = star_path(4.4 * s * (1.0 + 0.12 * (t * 3.0).sin())) {
                        fill(pm, &star, color(MUSTARD, 255), ts.pre_translate(cx, rect.top + 4.5 * s));
                    }
                }
            }
            Some(_) => {
                if let Some(dot) = circle(cx, floor_y - 1.5 * s, 1.6 * s) {
                    fill(pm, &dot, color(PENCIL, 150), ts);
                }
            }
            None => {
                let mut dots = PathBuilder::new();
                dots.push_circle(cx, floor_y - 1.2 * s, 0.9 * s);
                if let Some(dots) = dots.finish() {
                    fill(pm, &dots, color(PENCIL, 70), ts);
                }
            }
        }
    }
}

fn drop_path(cx: f32, cy: f32, r: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - r * 1.55);
    pb.cubic_to(cx + r * 0.35, cy - r * 0.9, cx + r, cy - r * 0.45, cx + r, cy + r * 0.1);
    pb.cubic_to(cx + r, cy + r * 0.7, cx + r * 0.55, cy + r, cx, cy + r);
    pb.cubic_to(cx - r * 0.55, cy + r, cx - r, cy + r * 0.7, cx - r, cy + r * 0.1);
    pb.cubic_to(cx - r, cy - r * 0.45, cx - r * 0.35, cy - r * 0.9, cx, cy - r * 1.55);
    pb.close();
    pb.finish()
}

/// Five-point star around the origin.
fn star_path(r: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for i in 0..10 {
        let radius = if i % 2 == 0 { r } else { r * 0.45 };
        let a = -PI / 2.0 + i as f32 * PI / 5.0;
        let (x, y) = (a.cos() * radius, a.sin() * radius);
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb.finish()
}

/// Four-point twinkle around the origin.
fn sparkle_path(r: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for i in 0..8 {
        let radius = if i % 2 == 0 { r } else { r * 0.2 };
        let a = i as f32 * TAU / 8.0;
        let (x, y) = (a.cos() * radius, a.sin() * radius);
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb.finish()
}

/// One margin doodle at `ts` (translation and rotation), sized by `r`, in colored pencil.
fn draw_doodle(pm: &mut PixmapMut<'_>, kind: Doodle, ts: Transform, r: f32) {
    let line = r * 0.2;
    let pencil = color(PENCIL, 220);
    let mut shape = PathBuilder::new();
    let (tint, outline): (Color, Color) = match kind {
        Doodle::Heart => {
            shape.move_to(0.0, r * 0.85);
            shape.cubic_to(-r * 1.5, -r * 0.1, -r * 0.8, -r * 1.3, 0.0, -r * 0.4);
            shape.cubic_to(r * 0.8, -r * 1.3, r * 1.5, -r * 0.1, 0.0, r * 0.85);
            (color(CORAL, 215), pencil)
        }
        Doodle::Star => {
            return paint_path(pm, star_path(r), color(MUSTARD, 235), pencil, line, ts);
        }
        Doodle::Drop => {
            return paint_path(pm, drop_path(0.0, r * 0.2, r * 0.7), rgba(120, 190, 232, 225), rgba(60, 120, 190, 255), line, ts);
        }
        Doodle::Flower => {
            for i in 0..5 {
                let a = i as f32 * TAU / 5.0;
                shape.push_circle(a.cos() * r * 0.55, a.sin() * r * 0.55, r * 0.42);
            }
            paint_path(pm, shape.finish(), color(CORAL, 190), pencil, line * 0.8, ts);
            return paint_path(pm, circle(0.0, 0.0, r * 0.3), color(MUSTARD, 255), pencil, line * 0.7, ts);
        }
        Doodle::Cloud => {
            for (dx, dy, cr) in [(-0.6, 0.15, 0.5), (0.0, -0.2, 0.66), (0.62, 0.12, 0.52)] {
                shape.push_circle(r * dx, r * dy, r * cr);
            }
            (rgba(236, 244, 252, 255), rgba(110, 140, 176, 255))
        }
        Doodle::Sun => {
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                shape.move_to(a.cos() * r * 0.7, a.sin() * r * 0.7);
                shape.line_to(a.cos() * r * 1.05, a.sin() * r * 1.05);
            }
            if let Some(rays) = shape.finish() {
                stroke(pm, &rays, color(MUSTARD, 255), line, ts);
            }
            return paint_path(pm, circle(0.0, 0.0, r * 0.5), color(MUSTARD, 255), pencil, line * 0.7, ts);
        }
        Doodle::Squiggle => {
            shape.move_to(-r, 0.0);
            for i in 1..=12 {
                let x = -r + 2.0 * r * i as f32 / 12.0;
                shape.line_to(x, (i as f32 * 1.1).sin() * r * 0.4);
            }
            if let Some(path) = shape.finish() {
                stroke(pm, &path, color(CORAL, 240), line * 1.1, ts);
            }
            return;
        }
        Doodle::Cup => {
            shape.move_to(-r * 0.6, -r * 0.55);
            shape.line_to(r * 0.6, -r * 0.55);
            shape.line_to(r * 0.42, r * 0.7);
            shape.line_to(-r * 0.42, r * 0.7);
            shape.close();
            let mut handle = PathBuilder::new();
            handle.move_to(r * 0.58, -r * 0.2);
            handle.cubic_to(r * 1.15, -r * 0.2, r * 1.1, r * 0.4, r * 0.48, r * 0.4);
            if let Some(handle) = handle.finish() {
                stroke(pm, &handle, pencil, line, ts);
            }
            (rgba(206, 232, 248, 255), pencil)
        }
        Doodle::Smile => {
            paint_path(pm, circle(0.0, 0.0, r * 0.85), color(MUSTARD, 225), pencil, line * 0.8, ts);
            for dx in [-0.3, 0.3] {
                if let Some(eye) = circle(r * dx, -r * 0.2, r * 0.09) {
                    fill(pm, &eye, pencil, ts);
                }
            }
            shape.move_to(-r * 0.4, r * 0.15);
            shape.quad_to(0.0, r * 0.65, r * 0.4, r * 0.15);
            if let Some(mouth) = shape.finish() {
                stroke(pm, &mouth, pencil, line * 0.8, ts);
            }
            return;
        }
        Doodle::Arrow => {
            shape.move_to(-r, r * 0.5);
            shape.quad_to(0.0, -r * 0.7, r * 0.9, -r * 0.1);
            shape.move_to(r * 0.9, -r * 0.1);
            shape.line_to(r * 0.5, -r * 0.5);
            shape.move_to(r * 0.9, -r * 0.1);
            shape.line_to(r * 0.45, r * 0.15);
            if let Some(path) = shape.finish() {
                stroke(pm, &path, color(INK, 235), line * 1.1, ts);
            }
            return;
        }
        Doodle::Sparkle => {
            return paint_path(pm, sparkle_path(r), color(MUSTARD, 255), pencil, line * 0.6, ts);
        }
        Doodle::Leaf => {
            shape.move_to(-r, r * 0.6);
            shape.quad_to(-r * 0.2, -r * 1.05, r, -r * 0.6);
            shape.quad_to(r * 0.2, r * 1.0, -r, r * 0.6);
            if let Some(vein) = {
                let mut v = PathBuilder::new();
                v.move_to(-r * 0.8, r * 0.5);
                v.line_to(r * 0.7, -r * 0.5);
                v.finish()
            } {
                paint_path(pm, shape.finish(), rgba(120, 176, 112, 225), pencil, line * 0.8, ts);
                stroke(pm, &vein, pencil, line * 0.6, ts);
            }
            return;
        }
    };
    paint_path(pm, shape.finish(), tint, outline, line, ts);
}

fn paint_path(pm: &mut PixmapMut<'_>, path: Option<Path>, tint: Color, outline: Color, line: f32, ts: Transform) {
    if let Some(path) = path {
        fill(pm, &path, tint, ts);
        stroke(pm, &path, outline, line, ts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diary::DiaryPage;
    use crate::time::Date;
    use tiny_skia::Pixmap;

    fn quest(progress: u32, target: u32) -> ActiveQuest {
        ActiveQuest { id: "x".into(), target, progress, done: progress >= target }
    }

    fn quests() -> CardSpec {
        CardSpec::Quests {
            today: vec![
                ("Uống 5 ly nước trước giờ nghỉ trưa".into(), quest(2, 5)),
                ("Chơi một ván minigame cùng Giọt".into(), quest(1, 1)),
                ("Vuốt ve Giọt 10 lần liên tiếp mà không bị giật mình hay trốn mất".into(), quest(0, 10)),
            ],
            weekly: Some(("Đạt mục tiêu uống nước 4 ngày trong tuần".into(), quest(3, 4))),
            dew: 1234,
        }
    }

    fn diary(lines: usize, doodles: usize) -> CardSpec {
        let sentences = ["Tuần này bạn uống nước đều lắm, Giọt vui xỉu luôn đó nha", "Tổng cộng 31 ly, ngày cao nhất là thứ ba với 9 ly", "Giọt bị chọc 12 lần, nhột muốn chảy luôn", "Hẹn tuần sau, nhớ uống nước nha"];
        let all = [Doodle::Heart, Doodle::Star, Doodle::Drop, Doodle::Flower, Doodle::Cloud, Doodle::Sun, Doodle::Squiggle, Doodle::Cup, Doodle::Smile, Doodle::Arrow, Doodle::Sparkle, Doodle::Leaf];
        CardSpec::Diary(DiaryPage {
            week_start: Date::new(2026, 12, 14).expect("valid date"),
            heading: "Thứ sáu, 18/12".into(),
            lines: sentences.iter().cycle().take(lines).map(|s| s.to_string()).collect(),
            chart: [Some(6), Some(9), Some(0), Some(8), Some(8), None, None],
            goal: 8,
            best_index: Some(1),
            chart_note: Some("Cột cao nhất là hôm nay đó.".to_string()),
            doodles: all.iter().copied().take(doodles).collect(),
        })
    }

    fn fact(text: &str, topic: FactTopic) -> CardSpec {
        CardSpec::Fact { topic, text: text.to_string() }
    }

    fn drawable_specs() -> Vec<CardSpec> {
        let long = "Con bạch tuộc có ba trái tim: hai trái bơm máu qua mang và một trái bơm máu đi khắp cơ thể, nên khi bơi thì trái tim chính tạm ngừng đập.".repeat(2);
        vec![
            quests(),
            CardSpec::Quests { today: vec![], weekly: None, dew: 0 },
            diary(4, 7),
            diary(0, 0),
            fact("Nước nóng đôi khi đóng băng nhanh hơn nước lạnh.", FactTopic::Nuoc),
            fact(&long, FactTopic::ThoiTiet),
        ]
    }

    fn sticker_spec(page: usize) -> CardSpec {
        let mut book = StickerBook::default();
        for id in [0u8, 3, 5, 9] {
            book.paste(StickerId(id));
        }
        CardSpec::StickerBook { page, book, defs: Stickers::default() }
    }

    fn assert_inside_rect(spec: &CardSpec, scale: f32, fonts: &mut Fonts) {
        let (w, h) = size(spec, scale, fonts);
        assert!(w > 100.0 * scale && h > 60.0 * scale && w < 700.0 * scale && h < 1100.0 * scale, "{spec:?} sized {w}x{h}");
        let mut pm = Pixmap::new(w.ceil() as u32, h.ceil() as u32).expect("pixmap");
        let rect = RectF::new(0.0, 0.0, pm.width() as f32, pm.height() as f32);
        draw(&mut pm.as_mut(), spec, rect, scale, 0.4, fonts);
        let (pw, ph) = (pm.width() as usize, pm.height() as usize);
        let alpha = |x: usize, y: usize| pm.data()[(y * pw + x) * 4 + 3];
        let edge_hit = (0..pw).any(|x| alpha(x, 0) > 0 || alpha(x, ph - 1) > 0) || (0..ph).any(|y| alpha(0, y) > 0 || alpha(pw - 1, y) > 0);
        assert!(!edge_hit, "{spec:?} reaches the layer edge at scale {scale}");
        assert!(alpha(pw / 2, ph / 2) > 0, "{spec:?} drew nothing at the center");
    }

    #[test]
    fn every_card_is_sized_and_drawn_inside_its_rect_at_both_scales() {
        let mut fonts = Fonts::new();
        for scale in [1.0, 1.5] {
            for spec in drawable_specs() {
                assert_inside_rect(&spec, scale, &mut fonts);
            }
        }
    }

    #[test]
    fn a_bigger_scale_gives_a_bigger_card_and_longer_text_a_taller_one() {
        let mut fonts = Fonts::new();
        let (w1, h1) = size(&quests(), 1.0, &mut fonts);
        let (w2, h2) = size(&quests(), 1.5, &mut fonts);
        assert!(w2 > w1 * 1.4 && h2 > h1 * 1.3);
        let (_, short) = size(&fact("Ngắn.", FactTopic::Bien), 1.0, &mut fonts);
        let (_, long) = size(&fact(&"Một sự thật khá dài. ".repeat(12), FactTopic::Bien), 1.0, &mut fonts);
        assert!(long > short);
        let (_, few) = size(&diary(1, 4), 1.0, &mut fonts);
        let (_, many) = size(&diary(4, 4), 1.0, &mut fonts);
        assert!(many > few);
    }

    #[test]
    fn every_sticker_page_is_sized_for_any_page_number() {
        let mut fonts = Fonts::new();
        let first = size(&sticker_spec(0), 1.0, &mut fonts);
        for page in [1, STICKER_SETS - 1, STICKER_SETS, 99] {
            let (w, h) = size(&sticker_spec(page), 1.0, &mut fonts);
            assert!((w - first.0).abs() < 0.5 && (h - first.1).abs() < 8.0, "page {page}");
        }
        assert_eq!(sticker_pages(), STICKER_SETS);
    }

    #[test]
    fn sticker_page_draws_inside_its_rect_at_both_scales() {
        let mut fonts = Fonts::new();
        for scale in [1.0, 1.5] {
            for page in [0, 3] {
                assert_inside_rect(&sticker_spec(page), scale, &mut fonts);
            }
        }
    }

    fn sheet(name: &str, spec: &CardSpec, fonts: &mut Fonts) {
        let (w, h) = size(spec, 1.5, fonts);
        let mut pm = Pixmap::new(w.ceil() as u32, h.ceil() as u32).expect("pixmap");
        draw(&mut pm.as_mut(), spec, RectF::new(0.0, 0.0, w, h), 1.5, 0.4, fonts);
        crate::render::save_png_sheet(&pm, name).expect("sheet written");
    }

    #[test]
    #[ignore = "review sheet: set GIOT_SHEET_DIR"]
    fn card_quests() {
        sheet("card_quests", &quests(), &mut Fonts::new());
    }

    #[test]
    #[ignore = "review sheet: set GIOT_SHEET_DIR"]
    fn card_stickers_pages() {
        let mut fonts = Fonts::new();
        for page in 0..STICKER_SETS {
            sheet(&format!("card_stickers_{page}"), &sticker_spec(page), &mut fonts);
        }
    }

    #[test]
    #[ignore = "review sheet: set GIOT_SHEET_DIR"]
    fn card_diary() {
        let mut fonts = Fonts::new();
        for (i, (lines, doodles)) in [(4, 7), (3, 5), (2, 4)].into_iter().enumerate() {
            sheet(&format!("card_diary_{i}"), &diary(lines, doodles), &mut fonts);
        }
    }

    #[test]
    #[ignore = "review sheet: set GIOT_SHEET_DIR"]
    fn card_fact() {
        let mut fonts = Fonts::new();
        let facts = [
            ("Nước nóng đôi khi đóng băng nhanh hơn nước lạnh, hiện tượng này gọi là hiệu ứng Mpemba.", FactTopic::Nuoc),
            ("Bạch tuộc có ba trái tim và máu màu xanh.", FactTopic::DongVat),
            ("Mặt trời chiếm khoảng 99,86 phần trăm khối lượng của toàn bộ Hệ Mặt Trời.", FactTopic::VuTru),
        ];
        for (i, (text, topic)) in facts.into_iter().enumerate() {
            sheet(&format!("card_fact_{i}"), &fact(text, topic), &mut fonts);
        }
    }
}
