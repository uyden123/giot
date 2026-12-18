//! One module per panel tab. Each exposes `page` (the tab laid out in logical px from the `PanelView` alone, no fonts needed so scroll limits are known without drawing).
//! This file holds what the tabs share: the page model, the flow that stacks rows and tiles, and the painter and hit-tester for a page.

pub mod about;
pub mod collection;
pub mod coworkers;
pub mod garden;
pub mod house;
pub mod inventory;
pub mod quests;
pub mod settings;
pub mod shop;
pub mod style;

use super::theme::{self, Icon, Rgb, INK, INK_SOFT, STAMP_RED};
use super::thumb::Thumb;
use super::widgets::{self, Placed, WidgetKind};
use super::{Panel, PanelAction, PanelView, Tab};
use crate::economy::ItemRef;
use crate::geom::{PointF, RectF};
use crate::render::text::{Face, Fonts};
use crate::unlock::Unlock;
use tiny_skia::PixmapMut;

/// Width of the scrolling content in logical px.
pub const CONTENT_W: f32 = 436.0;
pub const TILE_W: f32 = 82.0;
pub const TILE_H: f32 = 84.0;
const TILE_GAP: f32 = 6.0;
const TILES_PER_ROW: usize = 5;
const ROW_GAP: f32 = 6.0;
const NEIGHBORS_H: f32 = 96.0;
/// Characters of 12 px text that fit one line of the content.
const WRAP_CHARS: usize = 66;

/// What a click on a widget asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    None,
    Do(PanelAction),
    /// An editable setting (`settings::FIELDS` index); the part clicked decides the change.
    Field(usize),
    Goto(Tab),
    DiscardEdits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ink,
    Soft,
    Red,
}

impl Tone {
    fn rgb(self) -> Rgb {
        match self {
            Tone::Ink => INK,
            Tone::Soft => INK_SOFT,
            Tone::Red => STAMP_RED,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Item {
    Heading { y: f32, text: String, tone: usize },
    Text { x: f32, y: f32, text: String, tone: Tone, size: f32, bold: bool, max_w: f32 },
    Widget { rect: RectF, kind: WidgetKind, label: String, hint: String, act: Act, enabled: bool },
    Bar { rect: RectF, frac: f32, tone: usize },
    Icon { x: f32, y: f32, icon: Icon, tint: Rgb, faded: bool, thumb: Option<Thumb> },
    /// A potted plant drawn by `render::garden` in a `w x h` box (the shared tree).
    Plant { rect: RectF, plant: crate::garden::PlantKind, growth: f32, seed: u32 },
    /// Two Giọts waving to each other over a sapling (the empty neighbor list).
    Neighbors { rect: RectF },
}

/// A tab laid out in logical px, origin at the content's top-left, scrolling vertically.
/// The first `pinned` items stay put at the top (`pinned_h` tall) while the rest scrolls under them.
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub items: Vec<Item>,
    pub height: f32,
    pub pinned: usize,
    pub pinned_h: f32,
}

impl Page {
    /// The scroll that applies to item `index`: none for pinned items.
    fn scroll_of(&self, index: usize, scroll: f32) -> f32 {
        if index < self.pinned {
            0.0
        } else {
            scroll
        }
    }

    /// The hint of the widget at item `index`, for the footer line.
    pub fn hint(&self, index: usize) -> Option<&str> {
        match self.items.get(index) {
            Some(Item::Widget { hint, .. }) if !hint.is_empty() => Some(hint),
            _ => None,
        }
    }
}

pub fn page(tab: Tab, view: &PanelView<'_>, panel: &Panel) -> Page {
    match tab {
        Tab::Inventory => inventory::page(view),
        Tab::Style => style::page(view),
        Tab::Garden => garden::page(view),
        Tab::House => house::page(view),
        Tab::Shop => shop::page(view),
        Tab::Quests => quests::page(view),
        Tab::Collection => collection::page(view),
        Tab::Settings => settings::page(view, panel),
        Tab::About => about::page(view),
        Tab::Coworkers => coworkers::page(view),
    }
}

/// A tile to lay out in a grid.
pub struct TileSpec {
    pub label: String,
    pub count: u32,
    pub worn: bool,
    pub icon: Icon,
    pub tint: Rgb,
    pub thumb: Option<Thumb>,
    pub act: Act,
    pub enabled: bool,
    pub hint: String,
}

/// Stacks rows, headings and grids top to bottom.
pub struct Flow {
    items: Vec<Item>,
    y: f32,
    pinned: usize,
    pinned_h: f32,
}

impl Flow {
    pub fn new() -> Flow {
        Flow { items: Vec::new(), y: 4.0, pinned: 0, pinned_h: 0.0 }
    }

    /// Everything laid out so far stays at the top of the window while the rest scrolls under it.
    pub fn pin(&mut self) {
        self.pinned = self.items.len();
        self.pinned_h = self.y;
    }

    pub fn y(&self) -> f32 {
        self.y
    }

    pub fn gap(&mut self, h: f32) {
        self.y += h;
    }

    pub fn heading(&mut self, text: impl Into<String>, tone: usize) {
        self.items.push(Item::Heading { y: self.y, text: text.into(), tone });
        self.y += 30.0;
    }

    pub fn text_at(&mut self, x: f32, text: impl Into<String>, tone: Tone, size: f32, bold: bool, max_w: f32) {
        self.items.push(Item::Text { x, y: self.y, text: text.into(), tone, size, bold, max_w });
    }

    /// Like `text_at` but `dy` below the flow.
    #[allow(clippy::too_many_arguments)]
    pub fn text_at_dy(&mut self, dy: f32, x: f32, text: impl Into<String>, tone: Tone, size: f32, bold: bool, max_w: f32) {
        self.items.push(Item::Text { x, y: self.y + dy, text: text.into(), tone, size, bold, max_w });
    }

    /// One line of body text.
    pub fn line(&mut self, text: impl Into<String>, tone: Tone, bold: bool) {
        self.text_at(3.0, text, tone, 13.0, bold, CONTENT_W - 6.0);
        self.y += 20.0;
    }

    /// Soft small text wrapped greedily by character count.
    pub fn note(&mut self, text: &str, tone: Tone) {
        for l in wrap_chars(text, WRAP_CHARS) {
            self.text_at(3.0, l, tone, 12.0, false, CONTENT_W - 6.0);
            self.y += 17.0;
        }
        self.y += 3.0;
    }

    /// A widget at `(x, y_offset from the flow)` of size `w x h`; does not advance the flow.
    #[allow(clippy::too_many_arguments)]
    pub fn widget_at(&mut self, x: f32, dy: f32, w: f32, h: f32, kind: WidgetKind, label: impl Into<String>, hint: impl Into<String>, act: Act, enabled: bool) -> usize {
        self.items.push(Item::Widget { rect: RectF::from_xywh(x, self.y + dy, w, h), kind, label: label.into(), hint: hint.into(), act, enabled });
        self.items.len() - 1
    }

    /// Buttons side by side on one row (label, hint, action, enabled), each as wide as its label needs.
    pub fn buttons(&mut self, row: Vec<(String, String, Act, bool)>) {
        let mut x = 2.0;
        for (label, hint, act, enabled) in row {
            let w = (label.chars().count() as f32 * 7.4 + 30.0).max(64.0);
            self.widget_at(x, 0.0, w, 30.0, WidgetKind::Button, label, hint, act, enabled);
            x += w + 10.0;
        }
        self.y += 30.0 + ROW_GAP;
    }

    /// Tiles in a grid, five to a row, then the flow moves past it (an empty grid takes no room).
    pub fn grid(&mut self, tiles: Vec<TileSpec>) {
        let n = tiles.len();
        for (i, t) in tiles.into_iter().enumerate() {
            let (col, row) = (i % TILES_PER_ROW, i / TILES_PER_ROW);
            let x = 1.0 + col as f32 * (TILE_W + TILE_GAP);
            let dy = row as f32 * (TILE_H + TILE_GAP);
            self.widget_at(x, dy, TILE_W, TILE_H, WidgetKind::Tile { count: t.count, worn: t.worn, icon: t.icon, tint: t.tint, thumb: t.thumb }, t.label, t.hint, t.act, t.enabled);
        }
        if n > 0 {
            self.y += n.div_ceil(TILES_PER_ROW) as f32 * (TILE_H + TILE_GAP) + 4.0;
        }
    }

    /// Small square slots in rows of as many as fit: (found, icon, tint, hint).
    pub fn cells(&mut self, cells: Vec<(bool, Icon, Rgb, String)>, size: f32, gap: f32) {
        let n = cells.len();
        let per_row = (((CONTENT_W + gap) / (size + gap)) as usize).max(1);
        for (i, (on, icon, tint, hint)) in cells.into_iter().enumerate() {
            let (col, row) = (i % per_row, i / per_row);
            self.widget_at(1.0 + col as f32 * (size + gap), row as f32 * (size + gap), size, size, WidgetKind::Cell { on, icon, tint }, "", hint, Act::None, true);
        }
        if n > 0 {
            self.y += n.div_ceil(per_row) as f32 * (size + gap) + 4.0;
        }
    }

    /// One row of small slots starting at logical `x0`; the flow moves past it.
    pub fn cell_row(&mut self, x0: f32, cells: Vec<(bool, Icon, Rgb, String)>, size: f32, gap: f32) {
        for (i, (on, icon, tint, hint)) in cells.into_iter().enumerate() {
            self.widget_at(x0 + i as f32 * (size + gap), 0.0, size, size, WidgetKind::Cell { on, icon, tint }, "", hint, Act::None, true);
        }
        self.y += size + 8.0;
    }

    /// The empty-neighbors picture across the content width; the flow moves past it.
    pub fn neighbors_picture(&mut self) {
        self.items.push(Item::Neighbors { rect: RectF::from_xywh(CONTENT_W * 0.5 - 110.0, self.y, 220.0, NEIGHBORS_H) });
        self.y += NEIGHBORS_H + ROW_GAP;
    }

    /// A decorative stamp icon centred at `(x, dy from the flow)`.
    pub fn icon_at(&mut self, x: f32, dy: f32, icon: Icon, tint: Rgb, faded: bool) {
        self.items.push(Item::Icon { x, y: self.y + dy, icon, tint, faded, thumb: None });
    }

    /// `item`'s own picture centred at `(x, dy from the flow)` (accessories tried on Giọt in `skin`), its stamp when it has none.
    pub fn item_at(&mut self, x: f32, dy: f32, item: ItemRef, skin: crate::skins::SkinId, faded: bool) {
        self.items.push(Item::Icon { x, y: self.y + dy, icon: item_icon(item), tint: theme::tint(0), faded, thumb: Thumb::of(item, skin) });
    }

    /// A row of height `h`: text on the left (fitted), buttons right-aligned. The flow moves past it.
    pub fn row(&mut self, h: f32, text_dy: f32, text: impl Into<String>, tone: Tone, buttons: Vec<(String, String, Act, bool)>) {
        let n = buttons.len() as f32;
        let bw = 66.0;
        let room = CONTENT_W - 8.0 - n * (bw + 6.0);
        self.items.push(Item::Text { x: 3.0, y: self.y + text_dy, text: text.into(), tone, size: 13.0, bold: false, max_w: room });
        for (i, (label, hint, act, enabled)) in buttons.into_iter().enumerate() {
            let x = CONTENT_W - 2.0 - (n - i as f32) * (bw + 6.0) + 6.0;
            self.widget_at(x, (h - 28.0) * 0.5, bw, 28.0, WidgetKind::Button, label, hint, act, enabled);
        }
        self.y += h;
    }

    /// A progress bar `frac` full with its caption to the right.
    /// A potted plant `h` tall, centered, then the flow moves past it.
    pub fn plant(&mut self, plant: crate::garden::PlantKind, growth: f32, seed: u32, h: f32) {
        let w = h * crate::garden::PLANT_BOX_W / crate::garden::PLANT_BOX_H;
        self.items.push(Item::Plant { rect: RectF::from_xywh((CONTENT_W - w) * 0.5, self.y, w, h), plant, growth, seed });
        self.y += h + ROW_GAP;
    }

    pub fn bar(&mut self, x: f32, w: f32, frac: f32, tone: usize) {
        self.items.push(Item::Bar { rect: RectF::from_xywh(x, self.y, w, 12.0), frac, tone });
    }

    pub fn finish(mut self) -> Page {
        self.y += 8.0;
        Page { items: std::mem::take(&mut self.items), height: self.y, pinned: self.pinned, pinned_h: self.pinned_h }
    }
}

impl Default for Flow {
    fn default() -> Self {
        Flow::new()
    }
}

/// Greedy word wrap by character count (pages are laid out without fonts).
pub fn wrap_chars(text: &str, max: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > max {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// The widgets of `page` in layer px: `content` is the visible window, `scroll` in logical px, `k` layer px per logical px.
pub fn placed_widgets(page: &Page, content: RectF, scroll: f32, k: f32) -> Vec<Placed> {
    (0..page.items.len()).filter_map(|i| placed_widget(page, i, content, scroll, k)).collect()
}

/// Paints `page` into `content` (layer px), which the caller clips by drawing into a pixmap of exactly that size.
/// The pinned items stay at the top: what scrolls up under them is erased (the paper beneath the sheet shows through) and a faint line marks the edge.
#[allow(clippy::too_many_arguments)]
pub fn draw_page(pm: &mut PixmapMut<'_>, page: &Page, content: RectF, scroll: f32, k: f32, hover: Option<usize>, caret_visible: bool, fonts: &mut Fonts) {
    let pinned = page.pinned.min(page.items.len());
    draw_items(pm, page, pinned..page.items.len(), content, scroll, k, hover, caret_visible, fonts);
    if pinned == 0 {
        return;
    }
    if scroll > 0.5 {
        let band_bottom = content.top + page.pinned_h * k;
        if let Some(r) = tiny_skia::Rect::from_ltrb(0.0, 0.0, pm.width() as f32, band_bottom) {
            let paint = tiny_skia::Paint { blend_mode: tiny_skia::BlendMode::Clear, ..tiny_skia::Paint::default() };
            pm.fill_rect(r, &paint, tiny_skia::Transform::identity(), None);
        }
        let ts = theme::frame_ts(k, content.left, content.top);
        if let Some(p) = theme::hand_line(PointF::new(2.0, page.pinned_h - 2.0), PointF::new(CONTENT_W - 2.0, page.pinned_h - 2.0), 91, 0.6) {
            crate::render::stroke(pm, &p, theme::color(INK_SOFT, 90), 0.9, ts);
        }
    }
    draw_items(pm, page, 0..pinned, content, 0.0, k, hover, caret_visible, fonts);
}

#[allow(clippy::too_many_arguments)]
fn draw_items(pm: &mut PixmapMut<'_>, page: &Page, range: std::ops::Range<usize>, content: RectF, scroll: f32, k: f32, hover: Option<usize>, caret_visible: bool, fonts: &mut Fonts) {
    let (top, bottom) = (content.top - 90.0 * k, content.bottom + 10.0 * k);
    let at = |x: f32, y: f32| (content.left + x * k, content.top + (y - scroll) * k);
    for (index, item) in page.items.iter().enumerate().skip(range.start).take(range.len()) {
        match item {
            Item::Heading { y, text, tone } => {
                let (px, py) = at(0.0, *y);
                if py < top || py > bottom {
                    continue;
                }
                let tw = theme::text_w(fonts, Face::UiBold, 14.0, k, text) / k;
                let ts = theme::frame_ts(k, px, py);
                theme::tape(pm, ts, (tw + 22.0) * 0.5, 14.0, tw + 22.0, 20.0, -0.8, theme::TAPES[tone % 3], 200);
                theme::text(pm, fonts, Face::UiBold, 14.0, k, INK, 255, text, px + 11.0 * k, py + 4.0 * k);
                if let Some(p) = theme::hand_line(PointF::new(tw + 30.0, 22.0), PointF::new(CONTENT_W - 4.0, 22.0), *tone as u32 + 40, 0.9) {
                    crate::render::stroke(pm, &p, theme::color(INK_SOFT, 120), 0.9, ts);
                }
            }
            Item::Text { x, y, text, tone, size, bold, max_w } => {
                let (px, py) = at(*x, *y);
                if py < top || py > bottom {
                    continue;
                }
                let face = if *bold { Face::UiBold } else { Face::Ui };
                let shown = theme::fit(fonts, face, *size, k, text, max_w * k);
                theme::text(pm, fonts, face, *size, k, tone.rgb(), 255, &shown, px, py);
            }
            Item::Bar { rect, frac, tone } => {
                let (px, py) = at(rect.left, rect.top);
                if py < top || py > bottom {
                    continue;
                }
                let ts = theme::frame_ts(k, px, py);
                let (w, h) = (rect.width(), rect.height());
                let full = RectF::new(0.0, 0.0, w, h);
                if let Some(p) = theme::rect_path(&RectF::new(0.0, 0.0, w * frac.clamp(0.0, 1.0), h)) {
                    crate::render::fill(pm, &p, theme::color(theme::TAPES[tone % 3], 210), ts);
                }
                if let Some(p) = theme::hand_rect(&full, *tone as u32 + 70, 0.5) {
                    crate::render::stroke(pm, &p, theme::color(INK_SOFT, 220), 1.0, ts);
                }
            }
            Item::Icon { x, y, icon, tint, faded, thumb } => {
                let (px, py) = at(*x, *y);
                if py < top || py > bottom {
                    continue;
                }
                let ts = theme::frame_ts(k, px, py);
                match thumb {
                    Some(t) => super::thumb::draw(pm, ts, *t, 0.0, 19.0, 36.0, None, false),
                    None => {
                        theme::stamp_ring(pm, ts, 0.0, 0.0, 16.0, index as u32 + 5, if *faded { INK_SOFT } else { STAMP_RED }, if *faded { 110 } else { 170 });
                        theme::icon(pm, ts, *icon, 0.0, 0.0, 10.0, if *faded { INK_SOFT } else { INK }, *tint);
                    }
                }
            }
            Item::Plant { rect, plant, growth, seed } => {
                let (px, py) = at(rect.left, rect.top);
                if py + rect.height() * k < top || py > bottom {
                    continue;
                }
                let s = rect.height() / crate::garden::PLANT_BOX_H * k;
                let view = crate::render::garden::PotView {
                    plant: *plant,
                    growth: *growth,
                    freshness: 1.0,
                    look: crate::garden::PlantLook { seed: *seed, rare: crate::garden::RareVariant::None },
                    ..Default::default()
                };
                crate::render::garden::draw(pm, &view, PointF::new(px + rect.width() * 0.5 * k, py + rect.height() * k), s);
            }
            Item::Neighbors { rect } => {
                let (px, py) = at(rect.left, rect.top);
                if py + rect.height() * k < top || py > bottom {
                    continue;
                }
                draw_neighbors(pm, PointF::new(px, py), rect.width() * k, rect.height() * k);
            }
            Item::Widget { label, .. } => {
                let w = placed_widget(page, index, content, scroll, k);
                if let Some(mut w) = w {
                    if let (WidgetKind::TextField { focused, .. }, false) = (w.kind, caret_visible) {
                        w.kind = WidgetKind::TextField { focused, caret: None };
                    }
                    if w.rect.bottom >= top && w.rect.top <= bottom {
                        widgets::draw_widget(pm, &w, label, hover == Some(index), k, fonts);
                    }
                }
            }
        }
    }
}

/// Two Giọts, one in another skin, waving across a sapling: the neighbor list is empty but the idea is visible.
fn draw_neighbors(pm: &mut PixmapMut<'_>, origin: PointF, w: f32, h: f32) {
    use crate::character::{expression, giot::GiotCharacter, Character, DrawParams, Pose};
    let ground = origin.y + h - 4.0;
    let s = h / 150.0;
    let sapling = crate::render::garden::PotView { plant: crate::garden::PlantKind::Apple, growth: 1.6, freshness: 1.0, ..Default::default() };
    crate::render::garden::draw(pm, &sapling, PointF::new(origin.x + 0.5 * w, ground), h * 0.62 / crate::garden::PLANT_BOX_H);
    for (x, flip, skin, phase) in [(0.2, false, crate::skins::SkinId::Classic, 0.25), (0.8, true, crate::skins::SkinId::ALL[3], 0.65)] {
        let p = DrawParams { expr: expression::params(expression::Expression::Happy), flip_x: flip, ..DrawParams::plain(Pose::Wave { phase }, s, 1.0) };
        GiotCharacter::with_skin(skin).draw(pm, PointF::new(origin.x + x * w, ground), &p);
    }
}

pub fn placed_widget(page: &Page, index: usize, content: RectF, scroll: f32, k: f32) -> Option<Placed> {
    let scroll = page.scroll_of(index, scroll);
    match page.items.get(index)? {
        Item::Widget { rect, kind, enabled, .. } => Some(Placed {
            rect: RectF::new(content.left + rect.left * k, content.top + (rect.top - scroll) * k, content.left + rect.right * k, content.top + (rect.bottom - scroll) * k),
            kind: *kind,
            index,
            enabled: *enabled,
        }),
        _ => None,
    }
}

/// The item index and action of the enabled widget under `p`, if the point is inside the visible content window.
pub fn click_target(page: &Page, content: RectF, scroll: f32, k: f32, p: PointF) -> Option<(usize, Act)> {
    let index = widget_under(page, content, scroll, k, p)?;
    match page.items.get(index)? {
        Item::Widget { act, enabled: true, .. } => Some((index, act.clone())),
        _ => None,
    }
}

/// The item index of the widget under `p` for hover, enabled or not.
pub fn hover_target(page: &Page, content: RectF, scroll: f32, k: f32, p: PointF) -> Option<usize> {
    widget_under(page, content, scroll, k, p)
}

/// The topmost visible widget under `p`: inside the pinned band only pinned widgets count, since the rest is hidden under it.
fn widget_under(page: &Page, content: RectF, scroll: f32, k: f32, p: PointF) -> Option<usize> {
    if !content.contains(p) {
        return None;
    }
    let in_band = p.y < content.top + page.pinned_h * k;
    let placed: Vec<Placed> = placed_widgets(page, content, scroll, k).into_iter().filter(|w| !in_band || w.index < page.pinned).collect();
    widgets::hit(&placed, p).map(|i| placed[i].index)
}

// ---- items ---------------------------------------------------------------------------------------------------------

/// Vietnamese name of an item for tiles and rows.
pub fn item_label(item: ItemRef, view: &PanelView<'_>) -> String {
    match item {
        ItemRef::Skin(s) => s.name_vi().to_string(),
        ItemRef::Accessory(a) => crate::wardrobe::name_vi(a).to_string(),
        ItemRef::Pot(p) => p.name_vi().to_string(),
        ItemRef::Seed(p) => format!("Hạt {}", p.name_vi().to_lowercase()),
        ItemRef::Fertilizer(f) => f.name_vi().to_string(),
        ItemRef::Decor(d) => view.catalogs.house.get(d).map_or_else(|| "Đồ trang trí".to_string(), |def| def.name.clone()),
        ItemRef::StickerPack(set) => format!("Gói {}", set.name_vi().to_lowercase()),
    }
}

pub fn item_icon(item: ItemRef) -> Icon {
    match item {
        ItemRef::Skin(_) => Icon::Drop,
        ItemRef::Accessory(_) => Icon::Bow,
        ItemRef::Pot(_) => Icon::Pot,
        ItemRef::Seed(_) => Icon::Packet,
        ItemRef::Fertilizer(_) => Icon::Flask,
        ItemRef::Decor(_) => Icon::Frame,
        ItemRef::StickerPack(_) => Icon::Star,
    }
}

/// What using or equipping the item does, in one line.
pub fn item_hint(item: ItemRef) -> &'static str {
    match item {
        ItemRef::Skin(_) => "Bấm để Giọt đổi sang màu này",
        ItemRef::Accessory(_) => "Bấm để đeo cho Giọt, mỗi chỗ đeo một món",
        ItemRef::Pot(_) => "Bấm để đổi chậu cho khu vườn",
        ItemRef::Seed(_) => "Bấm để chọn: lần thu hoạch tới Giọt trồng đúng loại này",
        ItemRef::Fertilizer(_) => "Bấm để bón cho cây đang trồng",
        ItemRef::Decor(_) => "Bấm để đặt vào nhà hoặc cất đi",
        ItemRef::StickerPack(_) => "Bấm để mở gói, dán sticker mới vào sổ",
    }
}

/// An owned item as a tile; consumables carry their count, the rest a "worn" check.
pub fn owned_tile(item: ItemRef, view: &PanelView<'_>, count: u32, worn: bool, tint: Rgb) -> TileSpec {
    let act = if item.is_consumable() { PanelAction::Use(item) } else { PanelAction::Equip(item) };
    let thumb = Thumb::of(item, view.memory.inventory.skin);
    TileSpec { label: item_label(item, view), count, worn, icon: item_icon(item), tint, thumb, act: Act::Do(act), enabled: true, hint: item_hint(item).to_string() }
}

/// What it takes to earn something, in Vietnamese.
pub fn unlock_vi(rule: Unlock) -> String {
    match rule {
        Unlock::Always => "Có sẵn từ đầu".to_string(),
        Unlock::Level(n) => format!("Thân với Giọt tới bậc {n}"),
        Unlock::TotalCups(n) => format!("Uống tổng cộng {n} ly"),
        Unlock::Streak(n) => format!("Đủ mục tiêu {n} ngày liền"),
        Unlock::QuestsDone(n) => format!("Làm xong {n} nhiệm vụ"),
        Unlock::StickersFound(n) => format!("Dán đủ {n} sticker"),
        Unlock::StickerSetComplete(set) => format!("Dán trọn bộ sticker {}", set.name_vi().to_lowercase()),
        Unlock::Achievement(a) => format!("Đạt thành tựu \"{}\"", a.title_vi()),
        Unlock::Egg(_) => "Tìm ra một bí mật".to_string(),
        Unlock::EggsFound(n) => format!("Tìm ra {n} bí mật"),
        Unlock::Harvest(p) => format!("Thu hoạch một quả {}", p.name_vi().to_lowercase()),
        Unlock::HarvestTotal(n) => format!("Thu hoạch {n} quả"),
        Unlock::GamesPlayed(n) => format!("Chơi {n} ván trò chơi nhỏ"),
        Unlock::GamesWon(n) => format!("Thắng {n} ván trò chơi nhỏ"),
        Unlock::Pomodoros(n) => format!("Xong {n} vòng tập trung"),
        Unlock::Performances(n) => format!("Xem Giọt biểu diễn {n} lần"),
        Unlock::FactsTold(n) => format!("Nghe Giọt kể {n} chuyện hay"),
        Unlock::Chapter(n) => format!("Xem hết chương {n} của câu chuyện"),
        Unlock::Met(_) => "Gặp một người bạn mới của Giọt".to_string(),
        Unlock::DaysKnown(n) => format!("Quen Giọt được {n} ngày"),
    }
}

/// `s` with its first letter in upper case.
pub fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// `n` out of `of`, as a caption.
pub fn fraction(n: usize, of: usize) -> String {
    format!("{n}/{of}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_wrap_by_characters_and_keep_words_whole() {
        let lines = wrap_chars("Sáng mai Giọt sẽ giao nhiệm vụ mới, nhớ ghé xem nha bạn ơi, đừng bỏ lỡ", 30);
        assert!(lines.len() >= 3 && lines.iter().all(|l| l.chars().count() <= 30));
        assert_eq!(lines.join(" "), "Sáng mai Giọt sẽ giao nhiệm vụ mới, nhớ ghé xem nha bạn ơi, đừng bỏ lỡ");
        assert!(wrap_chars("   ", 10).is_empty());
    }

    #[test]
    fn a_grid_fills_five_to_a_row_and_advances_past_its_rows() {
        let mut flow = Flow::new();
        let spec = |i: usize| TileSpec { label: i.to_string(), count: 0, worn: false, icon: Icon::Drop, tint: theme::tint(i), thumb: None, act: Act::None, enabled: true, hint: String::new() };
        let before = flow.y();
        flow.grid((0..7).map(spec).collect());
        assert_eq!(flow.y() - before, 2.0 * (TILE_H + TILE_GAP) + 4.0);
        let page = flow.finish();
        let xs: Vec<f32> = page.items.iter().filter_map(|i| if let Item::Widget { rect, .. } = i { Some(rect.left) } else { None }).collect();
        assert_eq!(xs.len(), 7);
        assert!(xs[5] < xs[1], "the sixth tile starts the second row");
        assert!(page.items.iter().all(|i| !matches!(i, Item::Widget { rect, .. } if rect.right > CONTENT_W)));
    }
}
