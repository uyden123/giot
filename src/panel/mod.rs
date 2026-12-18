//! The corner panel "Sổ tay của Giọt" (docs/arch/architecture.md § Panel): a notebook-styled panel anchored bottom-right of the work area, opened from a small handle (`[ui] handle`) or the tray's "Mở sổ tay".
//! Pure: `Panel` is a state machine fed `PanelEvent`s and a read-only `PanelView` of the world; it answers with `PanelAction`s (the world applies them) and draws itself with tiny-skia in layer px.
//! The shell owns the window (`LayerId::Panel`, the one layer that may take focus because the user opened it) and the handle (`handle_rect`, `draw_handle`); the theme is `theme`, the toolkit `widgets`, one file per tab in `tabs`.

pub mod tabs;
pub mod theme;
pub mod thumb;
pub mod widgets;

use crate::config::Config;
use crate::economy::ItemRef;
use crate::frame::{Edge, MouseEvent, MouseKind};
use crate::geom::{PointF, RectF, RectI};
use crate::house::{Catalog, DecorId};
use crate::memory::Memory;
use crate::quests::QuestBook;
use crate::render::text::{Face, Fonts};
use crate::settings::{clamp, FieldKind, SettingValue, FIELDS};
use theme::Icon;
use widgets::{Part, Placed, WidgetKind};
use crate::shop::Shop;
use crate::stickers::Stickers;
use crate::time::LocalDateTime;
use crate::unlock::UnlockFacts;
use crate::update::UpdateStatus;
use tiny_skia::PixmapMut;

/// Panel size in logical px (multiplied by the monitor scale, never by `[character] scale`); the handle is a tab on the right edge.
pub const PANEL_W_LOGICAL: f32 = 480.0;
pub const PANEL_H_LOGICAL: f32 = 580.0;
pub const HANDLE_W_LOGICAL: f32 = 26.0;
pub const HANDLE_H_LOGICAL: f32 = 60.0;
/// Frame rate while the panel is open and nothing else runs (hover and scroll only).
pub const PANEL_FPS: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    /// Túi đồ: counts, use, equip.
    Inventory,
    /// Trang trí: skins, accessories, outfits.
    Style,
    /// Vườn: pots, seeds, fertilizer, plant album.
    Garden,
    /// Nhà: decoration placement.
    House,
    Shop,
    /// Nhiệm vụ & sticker.
    Quests,
    /// Thành tựu & bí mật.
    Collection,
    Settings,
    /// Giới thiệu: version, update check.
    About,
    /// Hàng xóm (0.3.0): coworkers online, teases, visits and the shared tree.
    Coworkers,
}

impl Tab {
    pub const ALL: [Tab; 10] = [Tab::Inventory, Tab::Style, Tab::Garden, Tab::House, Tab::Shop, Tab::Quests, Tab::Collection, Tab::Settings, Tab::About, Tab::Coworkers];

    pub fn label_vi(self) -> &'static str {
        match self {
            Tab::Inventory => "Túi đồ",
            Tab::Style => "Trang trí",
            Tab::Garden => "Vườn",
            Tab::House => "Nhà",
            Tab::Shop => "Cửa hàng",
            Tab::Quests => "Nhiệm vụ",
            Tab::Collection => "Thành tựu",
            Tab::Settings => "Cài đặt",
            Tab::About => "Giới thiệu",
            Tab::Coworkers => "Hàng xóm",
        }
    }
}

/// Catalogs the panel reads besides `Memory` and `Config`; built once by the world.
#[derive(Clone, Debug, Default)]
pub struct Catalogs {
    pub house: Catalog,
    pub shop: Shop,
    pub stickers: Stickers,
    pub quests: QuestBook,
}

/// Everything a frame of the panel may read.
pub struct PanelView<'a> {
    pub memory: &'a Memory,
    pub cfg: &'a Config,
    pub catalogs: &'a Catalogs,
    pub facts: UnlockFacts,
    pub now: LocalDateTime,
    pub update: &'a UpdateStatus,
    /// The running version (`CARGO_PKG_VERSION`).
    pub version: &'a str,
    /// Who is online and what our Giọt is up to with them.
    pub coworkers: CoworkerView,
}

/// The "Hàng xóm" tab's live facts (the shared tree itself is in `Memory::coworker`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CoworkerView {
    /// `[lan] enabled` with a nickname.
    pub lan_on: bool,
    /// The socket is open (in shift) and we can send.
    pub ready: bool,
    /// Online neighbors sorted by name: (nick, cups today, goal).
    pub neighbors: Vec<(String, u32, u32)>,
    /// Our Giọt is visiting this neighbor.
    pub away: Option<String>,
    /// What was sent and received lately, newest first ("11:30 Minh → bạn: Ném gối").
    pub recent: Vec<String>,
    /// Coworker appearances waiting for a free moment.
    pub waiting: usize,
    /// "Rời cây chung" was clicked once and waits for the second click.
    pub leave_armed: bool,
}

/// Keys the panel gets while it is open (text fields only; everything else is mouse). Mapped from `WM_KEYDOWN`/`WM_CHAR` by the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKey {
    Char(char),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Enter,
    Esc,
    Tab,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PanelEvent {
    Mouse(MouseEvent),
    Key(PanelKey),
    /// The panel lost the foreground (a click outside): it closes.
    FocusLost,
}

/// What the panel asks for; the world applies each and replies through the next `PanelView`.
#[derive(Clone, Debug, PartialEq)]
pub enum PanelAction {
    Close,
    Use(ItemRef),
    Equip(ItemRef),
    Buy(ItemRef),
    TakeOff(crate::character::accessory::Slot),
    SetAutoOutfit,
    SaveOutfit,
    WearOutfit(usize),
    DeleteOutfit(usize),
    PlaceDecor(DecorId),
    AutoHouse,
    /// Writes the edited values into config.toml in place (`config_edit`) and reloads the config.
    SaveSettings(Vec<(usize, SettingValue)>),
    OpenConfigFile,
    CheckUpdate,
    InstallUpdate,
    OpenStickerBook,
    Coworker(crate::coworker::CoworkerAct),
}

/// The panel's own state: tab, scroll, hover, the text field being edited and the unsaved setting edits.
#[derive(Clone, Debug)]
pub struct Panel {
    pub tab: Tab,
    pub scroll: [f32; 10],
    pub edits: Vec<(usize, SettingValue)>,
    pub focus_field: Option<usize>,
    pub caret: usize,
    /// The page widget under the mouse (item index of the current tab's page).
    pub hover: Option<usize>,
    /// The tab or close stamp under the mouse (`header_widgets` index).
    pub hover_head: Option<usize>,
    pub opened_ms: u64,
    /// Time of the last `update`, which stamps the motions it starts.
    clock_ms: u64,
    /// The page slides in from this side (-1 left, 1 right) since this time after a tab switch.
    slide: Option<(f32, u64)>,
    dew: Option<DewCount>,
}

/// The dew total in the footer counts up (or down) to a new value instead of jumping.
#[derive(Clone, Copy, Debug)]
struct DewCount {
    from: u32,
    to: u32,
    at_ms: u64,
}

impl DewCount {
    fn shown(&self, now_ms: u64) -> u32 {
        let u = crate::anim::ease_out_cubic(now_ms.saturating_sub(self.at_ms) as f32 / DEW_COUNT_MS);
        (self.from as f32 + (self.to as f32 - self.from as f32) * u).round() as u32
    }
}

// Layout in logical px (the layer is `PANEL_W_LOGICAL x PANEL_H_LOGICAL`).
const CONTENT: RectF = RectF::new(20.0, 124.0, 456.0, 540.0);
const SCROLL_TRACK: RectF = RectF::new(459.0, 124.0, 467.0, 540.0);
const TAB_W: f32 = 84.0;
const TAB_H: f32 = 32.0;
const TAB_GAP: f32 = 4.0;
const TABS_PER_ROW: usize = 5;
const CLOSE_INDEX: usize = 10;
const WHEEL_STEP: f32 = 54.0;
const CARET_BLINK_MS: u64 = 530;
const TAB_SLIDE_MS: f32 = 180.0;
/// How far a new page slides in from, logical px.
const TAB_SLIDE_PX: f32 = 18.0;
const DEW_COUNT_MS: f32 = 650.0;
const DEFAULT_HINT: &str = "Rê chuột vào một món để xem nó làm gì.";

/// Layer px per logical px for a layer of `w x h` px.
fn unit(w: f32, h: f32) -> f32 {
    (w / PANEL_W_LOGICAL).min(h / PANEL_H_LOGICAL)
}

fn tab_index(tab: Tab) -> usize {
    Tab::ALL.iter().position(|t| *t == tab).unwrap_or(0)
}

/// The ten index tabs and the close stamp, in layer px.
fn header_widgets(active: Tab, k: f32) -> Vec<Placed> {
    let mut out: Vec<Placed> = Tab::ALL
        .iter()
        .enumerate()
        .map(|(i, tab)| {
            let (col, row) = (i % TABS_PER_ROW, i / TABS_PER_ROW);
            let x = CONTENT.left + col as f32 * (TAB_W + TAB_GAP);
            let y = 48.0 + row as f32 * (TAB_H + TAB_GAP);
            Placed { rect: RectF::from_xywh(x * k, y * k, TAB_W * k, TAB_H * k), kind: WidgetKind::Tab { active: *tab == active, icon: Icon::TABS[i], tone: i }, index: i, enabled: true }
        })
        .collect();
    out.push(Placed { rect: RectF::from_xywh(434.0 * k, 14.0 * k, 28.0 * k, 28.0 * k), kind: WidgetKind::Close, index: CLOSE_INDEX, enabled: true });
    out
}

fn scaled(r: RectF, k: f32) -> RectF {
    RectF::new(r.left * k, r.top * k, r.right * k, r.bottom * k)
}

impl Panel {
    pub fn new(now_ms: u64) -> Panel {
        Panel { tab: Tab::Inventory, scroll: [0.0; 10], edits: Vec::new(), focus_field: None, caret: 0, hover: None, hover_head: None, opened_ms: now_ms, clock_ms: now_ms, slide: None, dew: None }
    }

    fn scroll_mut(&mut self) -> &mut f32 {
        &mut self.scroll[tab_index(self.tab)]
    }

    fn switch_to(&mut self, tab: Tab) {
        if tab != self.tab {
            let side = if tab_index(tab) > tab_index(self.tab) { 1.0 } else { -1.0 };
            self.slide = Some((side, self.clock_ms));
        }
        self.tab = tab;
        self.focus_field = None;
        self.hover = None;
    }

    /// Handles this frame's events (mouse in screen px, `rect` = the panel's screen rect) and returns the actions.
    pub fn update(&mut self, events: &[PanelEvent], view: &PanelView<'_>, rect: RectI, _scale: f32, now_ms: u64) -> Vec<PanelAction> {
        let k = unit(rect.width() as f32, rect.height() as f32);
        self.clock_ms = now_ms;
        let dew = view.memory.wallet.dew;
        self.dew = match self.dew {
            Some(d) if d.to == dew => Some(d),
            Some(d) => Some(DewCount { from: d.shown(now_ms), to: dew, at_ms: now_ms }),
            None => Some(DewCount { from: dew, to: dew, at_ms: now_ms }),
        };
        let mut actions = Vec::new();
        for ev in events {
            match *ev {
                PanelEvent::FocusLost => actions.push(PanelAction::Close),
                PanelEvent::Key(key) => self.on_key(key, view, &mut actions),
                PanelEvent::Mouse(m) => self.on_mouse(m, view, rect, k, &mut actions),
            }
            if actions.contains(&PanelAction::Close) {
                break;
            }
        }
        let height = tabs::page(self.tab, view, self).height;
        let view_h = CONTENT.height();
        let scroll = self.scroll_mut();
        *scroll = widgets::clamp_scroll(*scroll, height, view_h);
        actions
    }

    fn on_mouse(&mut self, m: MouseEvent, view: &PanelView<'_>, rect: RectI, k: f32, actions: &mut Vec<PanelAction>) {
        let p = PointF::new(m.pos.x - rect.left as f32, m.pos.y - rect.top as f32);
        let inside = p.x >= 0.0 && p.y >= 0.0 && p.x < rect.width() as f32 && p.y < rect.height() as f32;
        let content = scaled(CONTENT, k);
        let head = header_widgets(self.tab, k);
        match m.kind {
            MouseKind::Move => {
                self.hover_head = widgets::hit(&head, p).map(|i| head[i].index);
                let page = tabs::page(self.tab, view, self);
                self.hover = tabs::hover_target(&page, content, self.scroll[tab_index(self.tab)], k, p);
            }
            MouseKind::Leave => {
                self.hover = None;
                self.hover_head = None;
            }
            MouseKind::Wheel(notches) if inside => {
                let page_h = tabs::page(self.tab, view, self).height;
                let scroll = self.scroll_mut();
                *scroll = widgets::clamp_scroll(*scroll - f32::from(notches) * WHEEL_STEP, page_h, CONTENT.height());
            }
            MouseKind::LeftDown if !inside => actions.push(PanelAction::Close),
            MouseKind::LeftDown => self.on_click(view, k, p, actions),
            _ => {}
        }
    }

    fn on_click(&mut self, view: &PanelView<'_>, k: f32, p: PointF, actions: &mut Vec<PanelAction>) {
        let head = header_widgets(self.tab, k);
        if let Some(i) = widgets::hit(&head, p) {
            match head[i].index {
                CLOSE_INDEX => actions.push(PanelAction::Close),
                n => self.switch_to(Tab::ALL[n]),
            }
            return;
        }
        let page = tabs::page(self.tab, view, self);
        let scroll = self.scroll[tab_index(self.tab)];
        let content = scaled(CONTENT, k);
        let Some((index, act)) = tabs::click_target(&page, content, scroll, k, p) else {
            self.focus_field = None;
            return;
        };
        if !matches!(act, tabs::Act::Field(_)) {
            self.focus_field = None;
        }
        match act {
            tabs::Act::None => {}
            tabs::Act::Do(PanelAction::SaveSettings(edits)) => {
                let valid: Vec<(usize, SettingValue)> = edits.into_iter().filter_map(|(i, v)| clamp(FIELDS.get(i)?, v).map(|v| (i, v))).collect();
                self.edits.clear();
                actions.push(PanelAction::SaveSettings(valid));
            }
            tabs::Act::Do(action) => actions.push(action),
            tabs::Act::Goto(tab) => self.switch_to(tab),
            tabs::Act::DiscardEdits => self.edits.clear(),
            tabs::Act::Field(field) => {
                let Some(w) = tabs::placed_widget(&page, index, content, scroll, k) else { return };
                self.click_field(view, field, widgets::part_at(&w.kind, w.rect, p, k));
            }
        }
    }

    fn click_field(&mut self, view: &PanelView<'_>, index: usize, part: Part) {
        let field = &FIELDS[index];
        let Some(value) = tabs::settings::current(view, &self.edits, index) else { return };
        if let (FieldKind::Text { .. }, SettingValue::Text(s)) = (field.kind, &value) {
            self.focus_field = Some(index);
            self.caret = s.chars().count();
            return;
        }
        self.focus_field = None;
        if let Some(next) = tabs::settings::apply_part(field, &value, part) {
            tabs::settings::set_edit(view, &mut self.edits, index, next);
        }
    }

    fn on_key(&mut self, key: PanelKey, view: &PanelView<'_>, actions: &mut Vec<PanelAction>) {
        let Some(index) = self.focus_field else {
            if key == PanelKey::Esc {
                actions.push(PanelAction::Close);
            }
            return;
        };
        let (FieldKind::Text { max_chars }, Some(SettingValue::Text(text))) = (FIELDS[index].kind, tabs::settings::current(view, &self.edits, index)) else {
            self.focus_field = None;
            return;
        };
        let mut chars: Vec<char> = text.chars().collect();
        self.caret = self.caret.min(chars.len());
        match key {
            PanelKey::Char(c) if !c.is_control() && !matches!(c, '"' | '\\' | '|') && chars.len() < max_chars => {
                chars.insert(self.caret, c);
                self.caret += 1;
            }
            PanelKey::Backspace if self.caret > 0 => {
                self.caret -= 1;
                chars.remove(self.caret);
            }
            PanelKey::Delete if self.caret < chars.len() => {
                chars.remove(self.caret);
            }
            PanelKey::Left => self.caret = self.caret.saturating_sub(1),
            PanelKey::Right => self.caret = (self.caret + 1).min(chars.len()),
            PanelKey::Home => self.caret = 0,
            PanelKey::End => self.caret = chars.len(),
            PanelKey::Enter | PanelKey::Tab | PanelKey::Esc => self.focus_field = None,
            _ => {}
        }
        tabs::settings::set_edit(view, &mut self.edits, index, SettingValue::Text(chars.into_iter().collect()));
    }

    /// Draws the panel into a layer of `rect`'s size.
    pub fn draw(&self, pm: &mut PixmapMut<'_>, view: &PanelView<'_>, _scale: f32, now_ms: u64, fonts: &mut Fonts) {
        let k = unit(pm.width() as f32, pm.height() as f32);
        let ts = theme::frame_ts(k, 0.0, 0.0);
        let page = tabs::page(self.tab, view, self);
        let scroll = widgets::clamp_scroll(self.scroll[tab_index(self.tab)], page.height, CONTENT.height());
        let content = scaled(CONTENT, k);

        theme::draw_shadow(pm, ts);
        theme::draw_paper(pm, ts, theme::PAPER_RECT);
        let blink_on = (now_ms.saturating_sub(self.opened_ms) / CARET_BLINK_MS).is_multiple_of(2);
        if let Some(mut sheet) = tiny_skia::Pixmap::new(content.width().round() as u32, content.height().round() as u32) {
            let (dx, opacity) = self.slide_at(now_ms);
            let window = RectF::new(0.0, 0.0, sheet.width() as f32, sheet.height() as f32).translate(dx * k, 0.0);
            tabs::draw_page(&mut sheet.as_mut(), &page, window, scroll, k, self.hover, blink_on, fonts);
            let paint = tiny_skia::PixmapPaint { opacity, ..tiny_skia::PixmapPaint::default() };
            pm.draw_pixmap(content.left.round() as i32, content.top.round() as i32, sheet.as_ref(), &paint, tiny_skia::Transform::identity(), None);
        }
        theme::draw_paper_border(pm, ts);
        self.draw_header(pm, ts, k, view, fonts);
        widgets::draw_scrollbar(pm, scaled(SCROLL_TRACK, k), page.height, CONTENT.height(), scroll, theme::TAPE_MUSTARD);
        self.draw_footer(pm, &page, view, k, now_ms, fonts);
    }

    /// The page's sideways offset (logical px) and opacity while it slides in after a tab switch.
    fn slide_at(&self, now_ms: u64) -> (f32, f32) {
        let Some((side, at)) = self.slide else { return (0.0, 1.0) };
        let u = (now_ms.saturating_sub(at) as f32 / TAB_SLIDE_MS).min(1.0);
        let rest = 1.0 - crate::anim::ease_out_cubic(u);
        (side * TAB_SLIDE_PX * rest, 1.0 - 0.6 * rest)
    }

    fn draw_header(&self, pm: &mut PixmapMut<'_>, ts: tiny_skia::Transform, k: f32, _view: &PanelView<'_>, fonts: &mut Fonts) {
        theme::tape(pm, ts, 17.0, 14.0, 50.0, 16.0, -38.0, theme::TAPE_TEAL, 205);
        theme::tape(pm, ts, 460.0, 563.0, 50.0, 16.0, -38.0, theme::TAPE_CORAL, 205);
        theme::icon(pm, ts, Icon::Drop, 44.0, 30.0, 10.0, theme::INK, theme::TAPE_TEAL);
        theme::text(pm, fonts, theme::title_face(), 21.0, k, theme::INK, 255, "Sổ tay của Giọt", 62.0 * k, 14.0 * k);
        if let Some(p) = theme::hand_line(PointF::new(60.0, 41.0), PointF::new(214.0, 41.0), 21, 1.0) {
            crate::render::stroke(pm, &p, theme::color(theme::TAPE_CORAL, 210), 2.0, ts);
        }
        for w in header_widgets(self.tab, k) {
            let label = if w.index == CLOSE_INDEX { "" } else { Tab::ALL[w.index].label_vi() };
            widgets::draw_widget(pm, &w, label, self.hover_head == Some(w.index), k, fonts);
        }
    }

    fn draw_footer(&self, pm: &mut PixmapMut<'_>, page: &tabs::Page, view: &PanelView<'_>, k: f32, now_ms: u64, fonts: &mut Fonts) {
        let ts = theme::frame_ts(k, 0.0, 0.0);
        let dew = format!("{}", self.dew.map_or(view.memory.wallet.dew, |d| d.shown(now_ms)));
        let dew_w = theme::text_w(fonts, Face::UiBold, 13.0, k, &dew) / k;
        let right = CONTENT.right - 2.0;
        theme::icon(pm, ts, Icon::Drop, right - dew_w - 12.0, 555.0, 7.0, theme::INK, theme::TAPE_TEAL);
        theme::text(pm, fonts, Face::UiBold, 13.0, k, theme::INK, 255, &dew, (right - dew_w) * k, 547.0 * k);
        let room = (right - dew_w - 30.0 - CONTENT.left) * k;
        let text = self.hover.and_then(|i| page.hint(i)).unwrap_or(DEFAULT_HINT);
        let shown = theme::fit(fonts, Face::Ui, 12.0, k, text, room);
        theme::text(pm, fonts, Face::Ui, 12.0, k, theme::INK_SOFT, 255, &shown, CONTENT.left * k, 548.0 * k);
    }
}

/// The panel's screen rect: bottom-right of `work`, above the taskbar side, at most the work area (`scale` = monitor scale).
pub fn panel_rect(work: RectF, _taskbar: Edge, scale: f32) -> RectI {
    let k = scale.min(work.width() / PANEL_W_LOGICAL).min(work.height() / PANEL_H_LOGICAL).max(0.1);
    let (w, h) = ((PANEL_W_LOGICAL * k).round() as i32, (PANEL_H_LOGICAL * k).round() as i32);
    let (right, bottom) = (work.right.round() as i32, work.bottom.round() as i32);
    RectI::new(right - w, bottom - h, right, bottom)
}

/// Gap between the handle and the bottom of the work area, in logical px: clear of the taskbar and of the panel's own corner.
const HANDLE_LIFT_LOGICAL: f32 = 120.0;

/// The handle's screen rect: a tab against the right edge of `work`, near the bottom.
pub fn handle_rect(work: RectF, _taskbar: Edge, scale: f32) -> RectI {
    let (w, h) = ((HANDLE_W_LOGICAL * scale).round() as i32, (HANDLE_H_LOGICAL * scale).round() as i32);
    let right = work.right.round() as i32;
    let bottom = ((work.bottom - HANDLE_LIFT_LOGICAL * scale).round() as i32).max(work.top.round() as i32 + h);
    RectI::new(right - w, bottom - h, right, bottom)
}

/// Draws the handle (a small water-drop tab; `hover` brightens it). Static: drawn once and again on hover or a display change.
pub fn draw_handle(pm: &mut PixmapMut<'_>, scale: f32, hover: bool) {
    let k = (pm.width() as f32 / HANDLE_W_LOGICAL).min(pm.height() as f32 / HANDLE_H_LOGICAL).max(0.1);
    let _ = scale;
    let ts = theme::frame_ts(k, 0.0, 0.0);
    let body = RectF::new(if hover { 1.0 } else { 3.0 }, 2.0, HANDLE_W_LOGICAL - 1.0, HANDLE_H_LOGICAL - 2.0);
    theme::card(pm, ts, &body, 31, if hover { theme::PAPER } else { theme::PAPER_EDGE }, 0.0);
    theme::tape(pm, ts, body.left + 5.0, 6.0, 20.0, 8.0, -28.0, if hover { theme::TAPE_CORAL } else { theme::TAPE_TEAL }, 225);
    let cx = (body.left + body.right) * 0.5 + 1.0;
    theme::icon(pm, ts, Icon::Drop, cx, 30.0, if hover { 9.0 } else { 8.0 }, theme::INK, theme::TAPE_TEAL);
    theme::icon(pm, ts, Icon::Sparkle, cx, 48.0, 3.5, theme::INK_SOFT, theme::TAPE_MUSTARD);
}

/// Number of editable settings, for sizing `scroll`/`edits` (`settings::FIELDS`).
pub fn settings_count() -> usize {
    FIELDS.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::accessory::AccessoryKind;
    use crate::frame::LayerId;
    use crate::garden::{BasketEntry, FertilizerKind};
    use crate::pots::PotId;
    use crate::quests::ActiveQuest;
    use crate::settings::FieldKind;
    use crate::skins::SkinId;
    use crate::stickers::StickerSet;
    use crate::time::{Date, TimeOfDay};
    use crate::wardrobe::Outfit;

    /// A well-stocked world to draw and click against.
    struct World {
        memory: Memory,
        cfg: Config,
        catalogs: Catalogs,
        update: UpdateStatus,
    }

    impl World {
        fn rich() -> World {
            let mut m = Memory::default();
            m.wallet.dew = 137;
            m.cups.total = 214;
            m.inventory.skins = vec![SkinId::Classic, SkinId::Ocean, SkinId::Matcha, SkinId::Sakura];
            m.inventory.skin = SkinId::Ocean;
            m.inventory.pots = vec![PotId(0), PotId(1), PotId(4), PotId(7)];
            m.inventory.seeds = vec![(crate::garden::PlantKind::Watermelon, 2), (crate::garden::PlantKind::Orange, 1)];
            m.inventory.fertilizers = vec![(FertilizerKind::Fast, 3), (FertilizerKind::Giant, 1)];
            m.inventory.sticker_packs = vec![(StickerSet::Water, 1)];
            m.accessories = vec![AccessoryKind::WaterStar, AccessoryKind::Crown, AccessoryKind::Bow, AccessoryKind::Sunglasses, AccessoryKind::RedScarf, AccessoryKind::Watch];
            m.wardrobe.auto = false;
            m.wardrobe.worn = vec![AccessoryKind::Crown, AccessoryKind::Sunglasses];
            m.wardrobe.outfits = vec![Outfit { items: vec![AccessoryKind::Crown, AccessoryKind::RedScarf] }];
            m.garden.growth = 12;
            m.garden.giant = 2;
            m.garden.pot = PotId(1);
            m.garden.basket = vec![
                BasketEntry { plant: crate::garden::PlantKind::Watermelon, count: 7, golden: 1 },
                BasketEntry { plant: crate::garden::PlantKind::Orange, count: 3, golden: 0 },
                BasketEntry { plant: crate::garden::PlantKind::Sunflower, count: 1, golden: 0 },
            ];
            m.garden.best_giant = vec![(crate::garden::PlantKind::Watermelon, 4)];
            m.house.unlocked = vec![0, 1, 2, 3];
            m.house.auto = false;
            m.house.placed = vec![crate::house::Placement { decor: DecorId(0), slot: 0 }];
            m.quests.today = vec![
                ActiveQuest { id: "x".into(), target: 3, progress: 3, done: true },
                ActiveQuest { id: "y".into(), target: 5, progress: 2, done: false },
                ActiveQuest { id: "z".into(), target: 1, progress: 0, done: false },
            ];
            m.quests.weekly = Some(ActiveQuest { id: "w".into(), target: 20, progress: 9, done: false });
            m.quests.perfect_streak = 2;
            m.stickers.owned = (0u8..80).filter(|i| i % 3 != 0).collect();
            m.collection.achievements = crate::achievement::Achievement::ALL[..6].to_vec();
            m.collection.eggs = crate::easter::EasterEgg::ALL[..9].to_vec();
            World {
                memory: m,
                cfg: Config::default(),
                catalogs: Catalogs {
                    house: crate::house::Catalog::embedded().unwrap_or_default(),
                    shop: crate::shop::Shop::embedded().unwrap_or_default(),
                    stickers: crate::stickers::Stickers::embedded().unwrap_or_default(),
                    quests: crate::quests::QuestBook::embedded().unwrap_or_default(),
                },
                update: UpdateStatus::Available { version: crate::update::Version { major: 0, minor: 4, patch: 0 } },
            }
        }

        fn view(&self) -> PanelView<'_> {
            let now = LocalDateTime::new(Date::new(2027, 1, 5).expect("date"), TimeOfDay::hm(9, 30), 0);
            PanelView { memory: &self.memory, cfg: &self.cfg, catalogs: &self.catalogs, facts: UnlockFacts { days_known: 41, streak: 6, ..UnlockFacts::default() }, now, update: &self.update, version: "0.3.0", coworkers: CoworkerView::default() }
        }
    }

    const ORIGIN: (i32, i32) = (100, 40);

    fn rect_1x() -> RectI {
        RectI::new(ORIGIN.0, ORIGIN.1, ORIGIN.0 + PANEL_W_LOGICAL as i32, ORIGIN.1 + PANEL_H_LOGICAL as i32)
    }

    fn mouse(kind: MouseKind, x: f32, y: f32) -> PanelEvent {
        PanelEvent::Mouse(MouseEvent { layer: LayerId::Panel, kind, pos: PointF::new(ORIGIN.0 as f32 + x, ORIGIN.1 as f32 + y), t_ms: 0 })
    }

    fn click(p: &mut Panel, w: &World, x: f32, y: f32) -> Vec<PanelAction> {
        p.update(&[mouse(MouseKind::LeftDown, x, y)], &w.view(), rect_1x(), 1.0, 0)
    }

    fn tab_center(i: usize) -> (f32, f32) {
        let r = header_widgets(Tab::ALL[i], 1.0)[i].rect;
        (r.center().x, r.center().y)
    }

    /// Scrolls the settings tab so the control of `key` is visible and returns its centre in layer px.
    fn settings_control(p: &mut Panel, w: &World, key: &str) -> (usize, RectF) {
        p.switch_to(Tab::Settings);
        let index = FIELDS.iter().position(|f| f.key == key).expect("field");
        let page = tabs::page(Tab::Settings, &w.view(), p);
        let item = page.items.iter().position(|i| matches!(i, tabs::Item::Widget { act: tabs::Act::Field(f), .. } if *f == index)).expect("control");
        let tabs::Item::Widget { rect, .. } = &page.items[item] else { unreachable!() };
        p.scroll[tab_index(Tab::Settings)] = widgets::clamp_scroll(rect.top - page.pinned_h - 20.0, page.height, CONTENT.height());
        let placed = tabs::placed_widget(&page, item, scaled(CONTENT, 1.0), p.scroll[tab_index(Tab::Settings)], 1.0).expect("placed");
        (index, placed.rect)
    }

    #[test]
    fn settings_save_row_stays_pinned_and_shields_what_scrolls_under_it() {
        let w = World::rich();
        let mut p = Panel::new(0);
        p.switch_to(Tab::Settings);
        p.edits = vec![(5, SettingValue::Int(60))];
        let page = tabs::page(Tab::Settings, &w.view(), &p);
        assert!(page.pinned > 0 && page.pinned_h > 60.0 && page.pinned_h < 140.0, "{} {}", page.pinned, page.pinned_h);
        let save = page.items.iter().position(|i| matches!(i, tabs::Item::Widget { act: tabs::Act::Do(PanelAction::SaveSettings(_)), .. })).expect("save");
        assert!(save < page.pinned);
        let content = scaled(CONTENT, 1.0);
        let scroll = widgets::clamp_scroll(400.0, page.height, CONTENT.height());
        assert!(scroll > 100.0);
        let at_top = tabs::placed_widget(&page, save, content, 0.0, 1.0).expect("placed").rect;
        let scrolled = tabs::placed_widget(&page, save, content, scroll, 1.0).expect("placed").rect;
        assert_eq!(at_top, scrolled, "the save button does not move when the page scrolls");
        let hit = tabs::click_target(&page, content, scroll, 1.0, scrolled.center()).expect("save is clickable while scrolled");
        assert!(matches!(hit.1, tabs::Act::Do(PanelAction::SaveSettings(_))));
        for i in page.pinned..page.items.len() {
            let Some(w) = tabs::placed_widget(&page, i, content, scroll, 1.0) else { continue };
            if w.rect.top < content.top + page.pinned_h - 1.0 && w.rect.bottom > content.top + 2.0 {
                let p = PointF::new(w.rect.center().x, (w.rect.top.max(content.top) + 1.0).min(content.top + page.pinned_h - 1.0));
                assert!(tabs::click_target(&page, content, scroll, 1.0, p).is_none_or(|(j, _)| j < page.pinned), "item {i} hidden under the band took a click");
            }
        }
    }

    #[test]
    fn quest_titles_show_the_drawn_target_not_the_placeholder() {
        let mut w = World::rich();
        w.memory.quests.today = vec![ActiveQuest { id: "cups_day".into(), target: 7, progress: 2, done: false }];
        let panel = Panel::new(0);
        let page = tabs::page(Tab::Quests, &w.view(), &panel);
        let texts: Vec<&str> = page.items.iter().filter_map(|i| if let tabs::Item::Text { text, .. } = i { Some(text.as_str()) } else { None }).collect();
        assert!(texts.iter().any(|t| t.contains("7 ly")), "{texts:?}");
        assert!(texts.iter().all(|t| !t.contains("{n}")), "{texts:?}");
    }

    #[test]
    fn a_click_on_a_tab_switches_to_it() {
        let w = World::rich();
        let mut p = Panel::new(0);
        for (i, tab) in Tab::ALL.iter().enumerate().filter(|(_, t)| **t != Tab::Shop) {
            let (x, y) = tab_center(i);
            assert!(click(&mut p, &w, x, y).is_empty());
            assert_eq!(p.tab, *tab);
        }
    }

    #[test]
    fn the_wheel_scrolls_and_stays_inside_the_page() {
        let w = World::rich();
        let mut p = Panel::new(0);
        p.switch_to(Tab::Settings);
        let height = tabs::page(Tab::Settings, &w.view(), &p).height;
        assert!(height > CONTENT.height() * 3.0, "settings is a long list");
        let down = |p: &mut Panel, n: i16| p.update(&[mouse(MouseKind::Wheel(n), 200.0, 300.0)], &w.view(), rect_1x(), 1.0, 0);
        down(&mut p, 1);
        assert_eq!(p.scroll[tab_index(Tab::Settings)], 0.0, "wheel forward at the top stays at the top");
        down(&mut p, -2);
        assert_eq!(p.scroll[tab_index(Tab::Settings)], 2.0 * WHEEL_STEP);
        down(&mut p, -1000);
        assert_eq!(p.scroll[tab_index(Tab::Settings)], height - CONTENT.height());
        down(&mut p, 1000);
        assert_eq!(p.scroll[tab_index(Tab::Settings)], 0.0);
        assert_eq!(p.scroll[tab_index(Tab::Inventory)], 0.0, "each tab keeps its own scroll");
    }

    #[test]
    fn a_text_field_takes_typing_caret_moves_and_deletes() {
        let w = World::rich();
        let mut p = Panel::new(0);
        let (index, rect) = settings_control(&mut p, &w, "nickname");
        assert!(click(&mut p, &w, rect.center().x, rect.center().y).is_empty());
        assert_eq!(p.focus_field, Some(index));
        let keys = |p: &mut Panel, ks: &[PanelKey]| {
            let ev: Vec<PanelEvent> = ks.iter().map(|k| PanelEvent::Key(*k)).collect();
            p.update(&ev, &w.view(), rect_1x(), 1.0, 0)
        };
        keys(&mut p, &[PanelKey::Char('M'), PanelKey::Char('i'), PanelKey::Char('"'), PanelKey::Char('n'), PanelKey::Char('h')]);
        assert_eq!(p.edits, vec![(index, SettingValue::Text("Minh".into()))], "quotes are not typed");
        keys(&mut p, &[PanelKey::Left, PanelKey::Backspace]);
        assert_eq!((p.edits[0].1.clone(), p.caret), (SettingValue::Text("Mih".into()), 2));
        keys(&mut p, &[PanelKey::Home, PanelKey::Delete]);
        assert_eq!((p.edits[0].1.clone(), p.caret), (SettingValue::Text("ih".into()), 0));
        keys(&mut p, &[PanelKey::End, PanelKey::Char('x')]);
        assert_eq!((p.edits[0].1.clone(), p.caret), (SettingValue::Text("ihx".into()), 3));
        let FieldKind::Text { max_chars } = FIELDS[index].kind else { panic!("text field") };
        keys(&mut p, &[PanelKey::Char('z'); 40]);
        assert!(matches!(&p.edits[0].1, SettingValue::Text(s) if s.chars().count() == max_chars));
        keys(&mut p, &[PanelKey::Enter]);
        assert_eq!(p.focus_field, None);
        assert_eq!(p.edits.len(), 1, "the edit waits for Save");
    }

    #[test]
    fn typing_back_to_the_loaded_value_drops_the_edit() {
        let w = World::rich();
        let mut p = Panel::new(0);
        let (index, rect) = settings_control(&mut p, &w, "user_title");
        click(&mut p, &w, rect.center().x, rect.center().y);
        p.update(&[PanelEvent::Key(PanelKey::Char('a'))], &w.view(), rect_1x(), 1.0, 0);
        assert_eq!(p.edits.len(), 1);
        p.update(&[PanelEvent::Key(PanelKey::Backspace)], &w.view(), rect_1x(), 1.0, 0);
        assert!(p.edits.is_empty(), "{index}");
    }

    #[test]
    fn esc_click_outside_and_focus_loss_close_the_panel() {
        let w = World::rich();
        let mut p = Panel::new(0);
        assert_eq!(p.update(&[PanelEvent::Key(PanelKey::Esc)], &w.view(), rect_1x(), 1.0, 0), vec![PanelAction::Close]);
        assert_eq!(click(&mut p, &w, -30.0, 100.0), vec![PanelAction::Close]);
        assert_eq!(p.update(&[PanelEvent::FocusLost], &w.view(), rect_1x(), 1.0, 0), vec![PanelAction::Close]);
        let close = header_widgets(p.tab, 1.0)[CLOSE_INDEX].rect.center();
        assert_eq!(click(&mut p, &w, close.x, close.y), vec![PanelAction::Close]);
        let (_, rect) = settings_control(&mut p, &w, "nickname");
        click(&mut p, &w, rect.center().x, rect.center().y);
        assert!(p.update(&[PanelEvent::Key(PanelKey::Esc)], &w.view(), rect_1x(), 1.0, 0).is_empty(), "Esc first leaves the field");
        assert_eq!(p.update(&[PanelEvent::Key(PanelKey::Esc)], &w.view(), rect_1x(), 1.0, 0), vec![PanelAction::Close]);
    }

    #[test]
    fn controls_edit_and_save_sends_clamped_values_once() {
        let w = World::rich();
        let mut p = Panel::new(0);
        let (sound, r) = settings_control(&mut p, &w, "sound");
        click(&mut p, &w, r.center().x, r.center().y);
        assert_eq!(p.edits, vec![(sound, SettingValue::Bool(true))]);
        click(&mut p, &w, r.center().x, r.center().y);
        assert!(p.edits.is_empty(), "toggling back removes the edit");
        click(&mut p, &w, r.center().x, r.center().y);

        let (goal, r) = settings_control(&mut p, &w, "daily_goal_cups");
        click(&mut p, &w, r.right - 6.0, r.center().y);
        assert_eq!(p.edits.last(), Some(&(goal, SettingValue::Int(9))));
        click(&mut p, &w, r.left + 6.0, r.center().y);
        click(&mut p, &w, r.left + 6.0, r.center().y);
        assert_eq!(p.edits.last(), Some(&(goal, SettingValue::Int(7))));

        let (start, r) = settings_control(&mut p, &w, "start");
        click(&mut p, &w, r.right - 6.0, r.center().y);
        assert_eq!(p.edits.last(), Some(&(start, SettingValue::Time(8 * 60 + 5))));

        let (corner, r) = settings_control(&mut p, &w, "corner");
        click(&mut p, &w, r.right - 10.0, r.center().y);
        assert_eq!(p.edits.last(), Some(&(corner, SettingValue::Choice(1))));
        assert_eq!(p.edits.len(), 4);

        let save = {
            p.scroll[tab_index(Tab::Settings)] = 0.0;
            let page = tabs::page(Tab::Settings, &w.view(), &p);
            let i = page.items.iter().position(|i| matches!(i, tabs::Item::Widget { act: tabs::Act::Do(PanelAction::SaveSettings(_)), .. })).expect("save button");
            tabs::placed_widget(&page, i, scaled(CONTENT, 1.0), 0.0, 1.0).expect("placed").rect.center()
        };
        let out = click(&mut p, &w, save.x, save.y);
        let [PanelAction::SaveSettings(sent)] = &out[..] else { panic!("one save action, got {out:?}") };
        assert_eq!(sent.len(), 4);
        assert!(p.edits.is_empty(), "saving clears the pending edits");
    }

    #[test]
    fn every_tab_but_the_shop_draws_something_in_its_page() {
        let w = World::rich();
        for tab in Tab::ALL.iter().filter(|t| **t != Tab::Shop) {
            let page = tabs::page(*tab, &w.view(), &Panel::new(0));
            assert!(page.height > 60.0 && !page.items.is_empty(), "{tab:?}");
            let widgets_in_bounds = page.items.iter().all(|i| !matches!(i, tabs::Item::Widget { rect, .. } if rect.right > tabs::CONTENT_W + 0.5 || rect.left < 0.0));
            assert!(widgets_in_bounds, "{tab:?} keeps its widgets inside the content width");
        }
    }

    #[test]
    fn panel_and_handle_stay_inside_the_work_area() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let work = RectF::new(0.0, 0.0, 1366.0, 728.0);
            let panel = panel_rect(work, Edge::Bottom, scale);
            let handle = handle_rect(work, Edge::Bottom, scale);
            for r in [panel, handle] {
                assert!(r.left >= 0 && r.top >= 0 && r.right <= 1366 && r.bottom <= 728, "{r:?} at {scale}");
            }
            assert_eq!((panel.right, panel.bottom), (1366, 728));
            assert_eq!(handle.right, 1366);
        }
        let small = panel_rect(RectF::new(0.0, 0.0, 400.0, 300.0), Edge::Bottom, 1.5);
        assert!(small.width() <= 400 && small.height() <= 300);
    }

    /// Writes every tab at 1.0 and 1.5, a scrolled settings page and the handle (needs GIOT_SHEET_DIR).
    #[test]
    #[ignore]
    fn art_sheet() {
        let w = World::rich();
        let mut fonts = Fonts::new();
        let draw = |panel: &Panel, scale: f32, fonts: &mut Fonts| -> Option<tiny_skia::Pixmap> {
            let (pw, ph) = ((PANEL_W_LOGICAL * scale) as u32, (PANEL_H_LOGICAL * scale) as u32);
            let mut pm = tiny_skia::Pixmap::new(pw, ph)?;
            let panel = panel.clone();
            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| panel.draw(&mut pm.as_mut(), &w.view(), scale, 0, fonts)));
            ok.is_ok().then_some(pm)
        };
        for (i, tab) in Tab::ALL.iter().enumerate() {
            let mut panel = Panel::new(0);
            panel.tab = *tab;
            let scale = if i % 2 == 0 { 1.0 } else { 1.5 };
            match draw(&panel, scale, &mut fonts) {
                Some(pm) => {
                    let path = crate::render::save_png_sheet(&pm, &format!("panel_tab{i}_{tab:?}")).expect("sheet");
                    println!("{path:?}");
                }
                None => println!("tab {tab:?} could not be drawn here"),
            }
        }
        let mut panel = Panel::new(0);
        panel.tab = Tab::Settings;
        panel.scroll[tab_index(Tab::Settings)] = 330.0;
        panel.edits = vec![(5, SettingValue::Int(60))];
        panel.focus_field = FIELDS.iter().position(|f| f.key == "nickname");
        panel.hover = Some(8);
        let pm = draw(&panel, 1.0, &mut fonts).expect("settings");
        crate::render::save_png_sheet(&pm, "panel_settings_scrolled").expect("sheet");
        for (name, scale) in [("handle_1x", 1.0f32), ("handle_1_5x", 1.5)] {
            let mut pm = tiny_skia::Pixmap::new((HANDLE_W_LOGICAL * scale) as u32, (HANDLE_H_LOGICAL * scale) as u32).expect("handle");
            draw_handle(&mut pm.as_mut(), scale, false);
            crate::render::save_png_sheet(&pm, name).expect("sheet");
            draw_handle(&mut pm.as_mut(), scale, true);
            crate::render::save_png_sheet(&pm, &format!("{name}_hover")).expect("sheet");
        }
    }
}
