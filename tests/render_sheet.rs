//! Review sheet for the whole cast of art: every expression, pose, cast member, accessory, garden stage per plant, bubbles with buttons, props, the tray icon at 16/20/24/32 px and the postcard, written through `render::save_png_sheet`.
//! Run: `GIOT_SHEET_DIR=<dir> cargo test --test render_sheet -- --ignored` (needs the Windows system fonts for labels and text).
//! The art added in 0.2.0 has its own in-module `#[ignore]` sheet tests (`cargo test --lib -- --ignored sheet`, same variable): `garden_<plant>` for each of the 21 kinds, `garden_overview_0/1`, `garden_interaction`, `minigame_*`, `event_<kind>`, `entrance_*`.

use giot::bubble::{self, BubbleSpec, BubbleStyle};
use giot::cast;
use giot::character::accessory::AccessoryKind;
use giot::character::expression::{self, Expression};
use giot::character::giot::GiotCharacter;
use giot::character::{visitor_tint, Character, CharacterId, DrawParams, HeldProp, Pose};
use giot::garden::{GardenStage, PlantKind};
use giot::geom::{PointF, RectF};
use giot::render::garden::{self as pot, PotView};
use giot::render::postcard::{self, PostcardSpec};
use giot::render::props::{self, Prop, PropSpec};
use giot::render::text::{Face, Fonts, TextStyle};
use giot::render::{save_png_sheet, tray_icon};
use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

const LABEL_PX: f32 = 13.0;

/// A grid of equal cells, each with a caption under its drawing area.
struct Sheet {
    pm: Pixmap,
    cols: u32,
    cell: (f32, f32),
    dark: bool,
}

impl Sheet {
    fn new(cols: u32, cells: usize, cell: (f32, f32), dark: bool) -> Sheet {
        let rows = (cells as u32).div_ceil(cols).max(1);
        let mut pm = Pixmap::new((cell.0 * cols as f32).ceil() as u32, (cell.1 * rows as f32).ceil() as u32).expect("sheet size");
        pm.fill(if dark { Color::from_rgba8(43, 47, 54, 255) } else { Color::from_rgba8(236, 241, 245, 255) });
        Sheet { pm, cols, cell, dark }
    }

    fn origin(&self, i: usize) -> PointF {
        let (col, row) = (i as u32 % self.cols, i as u32 / self.cols);
        PointF::new(col as f32 * self.cell.0, row as f32 * self.cell.1)
    }

    /// Feet point of cell `i`, leaving `below` px for the caption.
    fn feet(&self, i: usize, below: f32) -> PointF {
        let o = self.origin(i);
        PointF::new(o.x + self.cell.0 * 0.5, o.y + self.cell.1 - below)
    }

    fn actor(&mut self, art: &dyn Character, i: usize, below: f32, p: &DrawParams<'_>) -> PointF {
        let feet = self.feet(i, below);
        art.draw(&mut self.pm.as_mut(), feet, p);
        feet
    }

    fn caption(&mut self, fonts: &mut Fonts, i: usize, text: &str) {
        let o = self.origin(i);
        let ink = if self.dark { Color::from_rgba8(220, 226, 232, 255) } else { Color::from_rgba8(70, 78, 90, 255) };
        let style = TextStyle { face: Face::Ui, px: LABEL_PX, color: ink };
        let w = fonts.measure(Face::Ui, LABEL_PX, text);
        fonts.draw(&mut self.pm.as_mut(), &style, text, PointF::new(o.x + (self.cell.0 - w) * 0.5, o.y + self.cell.1 - 8.0));
    }

    fn paste(&mut self, piece: &Pixmap, at: PointF) {
        self.pm.draw_pixmap(at.x.round() as i32, at.y.round() as i32, piece.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }

    fn save(&self, name: &str) {
        save_png_sheet(&self.pm, name).expect("sheet written");
    }
}

fn params(pose: Pose, e: Expression, scale: f32) -> DrawParams<'static> {
    DrawParams {
        pose,
        expr: expression::params(e),
        t: 0.6,
        look: PointF::new(0.25, 0.1),
        blink: 0.0,
        squash: 1.0,
        rotation: 0.0,
        flip_x: false,
        plumpness: 1.0,
        accessories: &[],
        held: None,
        tint: None,
        dissolve: 0.0,
        scale,
        talking: false,
        leaving: false,
        alive: giot::alive::AliveFrame::NEUTRAL,
    }
}

#[test]
#[ignore]
fn render_sheet() {
    assert!(std::env::var_os("GIOT_SHEET_DIR").is_some(), "set GIOT_SHEET_DIR to the folder the PNGs go to");
    let mut fonts = Fonts::new();
    expressions(&mut fonts);
    poses(&mut fonts);
    cast_members(&mut fonts);
    accessories(&mut fonts);
    garden(&mut fonts);
    bubbles(&mut fonts);
    props_sheet(&mut fonts);
    tray(&mut fonts);
    postcards(&mut fonts);
}

fn expressions(fonts: &mut Fonts) {
    let giot = GiotCharacter::new();
    for (dark, name) in [(false, "sheet_expressions"), (true, "sheet_expressions_dark")] {
        let mut s = Sheet::new(7, Expression::ALL.len(), (190.0, 236.0), dark);
        for (i, e) in Expression::ALL.into_iter().enumerate() {
            s.actor(&giot, i, 30.0, &params(Pose::Stand, e, 1.0));
            s.caption(fonts, i, e.as_str());
        }
        s.save(name);
    }
    let low = [(1.0, "plump 1.0"), (0.9, "plump 0.9"), (0.8, "plump 0.8")];
    let mut s = Sheet::new(4, low.len() + 1, (190.0, 236.0), false);
    for (i, (plump, label)) in low.into_iter().enumerate() {
        let p = DrawParams { plumpness: plump, ..params(Pose::Stand, Expression::Neutral, 1.0) };
        s.actor(&giot, i, 30.0, &p);
        s.caption(fonts, i, label);
    }
    let withered = DrawParams { plumpness: 0.8, ..params(Pose::Stand, Expression::Withered, 1.0) };
    s.actor(&giot, 3, 30.0, &withered);
    s.caption(fonts, 3, "withered 0.8");
    s.save("sheet_plumpness");
}

fn poses(fonts: &mut Fonts) {
    let giot = GiotCharacter::new();
    let poses: [(Pose, Expression, Option<HeldProp>, &str); 21] = [
        (Pose::Stand, Expression::Happy, None, "stand"),
        (Pose::Walk { phase: 0.25 }, Expression::Curious, None, "walk"),
        (Pose::Run { phase: 0.4 }, Expression::Determined, None, "run"),
        (Pose::Sit { swing: 0.5 }, Expression::Happy, None, "sit"),
        (Pose::LieDown, Expression::Curious, None, "lie_down"),
        (Pose::Hang, Expression::Laughing, None, "hang"),
        (Pose::Held { swing: 0.4 }, Expression::Panicked, None, "held"),
        (Pose::Fall, Expression::Panicked, None, "fall"),
        (Pose::Jump, Expression::Elated, None, "jump"),
        (Pose::Squashed { amount: 0.8 }, Expression::Dizzy, None, "squashed"),
        (Pose::Puddle { regroup: 0.3 }, Expression::Dizzy, None, "puddle"),
        (Pose::Stretch { phase: 0.5 }, Expression::Happy, None, "stretch"),
        (Pose::Drink { phase: 0.5 }, Expression::Blissful, None, "drink"),
        (Pose::Water { phase: 0.4 }, Expression::Happy, Some(HeldProp::WateringCan), "water"),
        (Pose::Wave { phase: 0.3 }, Expression::Happy, None, "wave"),
        (Pose::HighFive, Expression::Elated, None, "high_five"),
        (Pose::Hug, Expression::Blissful, None, "hug"),
        (Pose::Sleep, Expression::Sleeping, None, "sleep"),
        (Pose::Clap { phase: 0.5 }, Expression::Laughing, None, "clap"),
        (Pose::Split { phase: 0.4 }, Expression::Laughing, None, "split"),
        (Pose::Stand, Expression::Happy, Some(HeldProp::Fruit(PlantKind::Watermelon)), "fruit"),
    ];
    let mut s = Sheet::new(7, poses.len(), (200.0, 300.0), false);
    for (i, (pose, e, held, label)) in poses.into_iter().enumerate() {
        let mut feet = s.feet(i, 40.0);
        if pose == Pose::Hang {
            feet.y -= 190.0;
        }
        giot.draw(&mut s.pm.as_mut(), feet, &DrawParams { held, ..params(pose, e, 1.0) });
        s.caption(fonts, i, label);
    }
    s.save("sheet_poses");
}

fn cast_members(fonts: &mut Fonts) {
    let faces = [Expression::Neutral, Expression::Happy, Expression::Smug, Expression::Sulky, Expression::Jealous, Expression::Panicked, Expression::Sad, Expression::Moved];
    let members: Vec<(Box<dyn Character>, &str)> = [(CharacterId::TraSua, "tra_sua"), (CharacterId::CucDa, "cuc_da"), (CharacterId::MayMe, "may_me")]
        .into_iter()
        .filter_map(|(id, name)| cast::create(id).map(|c| (c, name)))
        .collect();
    assert_eq!(members.len(), 3, "every cast member has art");
    let mut s = Sheet::new(faces.len() as u32 + 1, (faces.len() + 1) * (members.len() + 1), (176.0, 236.0), false);
    let mut i = 0;
    for (c, name) in &members {
        let default = cast::default_expression(c.id()).unwrap_or(Expression::Neutral);
        let p = params(Pose::Stand, default, 1.0);
        let lift = if c.id() == CharacterId::MayMe { 40.0 } else { 30.0 };
        s.actor(c.as_ref(), i, lift, &p);
        s.caption(fonts, i, &format!("{name} default"));
        i += 1;
        for e in faces {
            s.actor(c.as_ref(), i, lift, &params(Pose::Stand, e, 1.0));
            s.caption(fonts, i, e.as_str());
            i += 1;
        }
    }
    let visitor = GiotCharacter::new();
    for (n, nick) in ["Lan", "Minh Tú", "anh_ba", "Hà", "Quốc Bảo", "Tí", "Ngọc", "Đức"].into_iter().enumerate() {
        let worn = [[AccessoryKind::Bow], [AccessoryKind::Flower], [AccessoryKind::LeafHat], [AccessoryKind::Crown], [AccessoryKind::SantaHat], [AccessoryKind::Rainbow], [AccessoryKind::WaterStar], [AccessoryKind::Seashell]];
        let p = DrawParams { tint: Some(visitor_tint(nick)), accessories: &worn[n], ..params(Pose::Stand, Expression::Happy, 1.0) };
        let feet = s.actor(&visitor, i, 30.0, &p);
        let (_, th) = bubble::name_tag_size(fonts, nick, 1.0);
        bubble::draw_name_tag(&mut s.pm.as_mut(), fonts, nick, feet.offset(0.0, -(th * 0.5 + 2.0)), 1.0);
        s.caption(fonts, i, "visitor");
        i += 1;
    }
    s.save("sheet_cast");
}

fn accessories(fonts: &mut Fonts) {
    let giot = GiotCharacter::new();
    let mut s = Sheet::new(5, AccessoryKind::ALL.len(), (260.0, 330.0), false);
    for (i, a) in AccessoryKind::ALL.into_iter().enumerate() {
        let worn = [a];
        s.actor(&giot, i, 34.0, &DrawParams { accessories: &worn, ..params(Pose::Stand, Expression::Happy, 1.5) });
        s.caption(fonts, i, a.as_str());
    }
    s.save("sheet_accessories");
}

fn garden(fonts: &mut Fonts) {
    let scale = 1.0;
    let (bw, bh) = pot::logical_size();
    let cell = (bw * scale + 70.0, bh * scale + 80.0);
    let extras = 3;
    let cols = GardenStage::ALL.len() + extras;
    let mut s = Sheet::new(cols as u32, cols * PlantKind::ALL.len(), cell, false);
    for (row, plant) in PlantKind::ALL.into_iter().enumerate() {
        let view = |growth: f32| PotView { plant, growth, freshness: 1.0, t: 1.2, sparkle: None, rain: None, apricot_branch: false, butterfly: false, ..PotView::default() };
        let mut cells: Vec<(PotView, String)> = GardenStage::ALL.into_iter().enumerate().map(|(n, stage)| (view(n as f32), format!("{} {}", plant.as_str(), stage.as_str()))).collect();
        cells.push((PotView { freshness: 0.4, ..view(3.5) }, "drooping".to_string()));
        cells.push((PotView { sparkle: Some(0.3), butterfly: true, t: 2.0, ..view(2.5) }, "sparkle + butterfly".to_string()));
        cells.push((PotView { rain: Some(0.8), apricot_branch: true, ..view(4.5) }, "rain + mai".to_string()));
        for (col, (v, label)) in cells.into_iter().enumerate() {
            let i = row * cols + col;
            let base = s.feet(i, 30.0);
            pot::draw(&mut s.pm.as_mut(), &v, base, scale);
            s.caption(fonts, i, &label);
        }
    }
    s.save("sheet_garden");
}

fn bubbles(fonts: &mut Fonts) {
    let standard = || vec!["Uống rồi!".to_string(), "Lát nữa".to_string()];
    let specs: Vec<(BubbleSpec, Option<usize>, &str)> = vec![
        (BubbleSpec { text: "Ê... bạn uống nước chưa đó?".into(), choices: standard(), speaker: CharacterId::Giot, style: BubbleStyle::Speech }, None, "remind"),
        (
            BubbleSpec { text: "Cốc cốc~ Giao nước tận bàn đây!".into(), choices: vec!["Uống rồi!".into(), "Lát nữa".into(), "Trà sữa tính hông?".into()], speaker: CharacterId::Giot, style: BubbleStyle::Speech },
            Some(0),
            "joke button, hover",
        ),
        (BubbleSpec { text: "Hôm nay bạn thấy sao?".into(), choices: vec!["Tuyệt!".into(), "Bình thường".into(), "Mệt quá".into()], speaker: CharacterId::Giot, style: BubbleStyle::Speech }, None, "morning_ask"),
        (BubbleSpec { text: "Ê cưng~ uống tui hông, ngọt lắm nè".into(), choices: vec!["Uống Trà Sữa".into(), "Đuổi đi".into()], speaker: CharacterId::TraSua, style: BubbleStyle::Speech }, None, "tra_sua"),
        (BubbleSpec { text: "Mát.".into(), choices: Vec::new(), speaker: CharacterId::CucDa, style: BubbleStyle::Speech }, None, "cuc_da"),
        (BubbleSpec { text: "Con ngoan của mẹ... cảm ơn bạn đã chăm Giọt nha.".into(), choices: Vec::new(), speaker: CharacterId::MayMe, style: BubbleStyle::Speech }, None, "may_me"),
        (BubbleSpec { text: "Zzz...".into(), choices: Vec::new(), speaker: CharacterId::Giot, style: BubbleStyle::Thought }, None, "thought"),
        (BubbleSpec { text: String::new(), choices: standard(), speaker: CharacterId::Giot, style: BubbleStyle::Speech }, None, "button strip"),
        (BubbleSpec { text: "Chủ tui uống 6 ly rồi á!".into(), choices: Vec::new(), speaker: CharacterId::Visitor, style: BubbleStyle::Speech }, None, "visitor"),
    ];
    for (scale, name) in [(1.0, "sheet_bubbles"), (1.5, "sheet_bubbles_150")] {
        let cell = (360.0 * scale, 210.0 * scale);
        let mut s = Sheet::new(3, specs.len(), cell, false);
        for (i, (spec, hover, label)) in specs.iter().enumerate() {
            let o = s.origin(i);
            let layout = bubble::layout(spec, fonts, scale);
            let anchor = PointF::new(o.x + cell.0 * 0.5, o.y + cell.1 - 34.0 * scale);
            let speaker = RectF::new(anchor.x - 40.0 * scale, anchor.y, anchor.x + 40.0 * scale, anchor.y + 100.0 * scale);
            let work = RectF::new(o.x, o.y, o.x + cell.0, o.y + cell.1 - 20.0);
            let placement = bubble::place(layout.size, anchor, speaker, work, scale);
            let r = placement.rect.to_rect_i();
            let mut piece = Pixmap::new(r.width().max(1) as u32, r.height().max(1) as u32).expect("bubble pixmap");
            bubble::draw(&mut piece.as_mut(), spec, &layout, &placement, layout.chars, *hover, 1.0, fonts);
            s.paste(&piece, PointF::new(r.left as f32, r.top as f32));
            s.caption(fonts, i, label);
        }
        s.save(name);
    }
}

fn props_sheet(fonts: &mut Fonts) {
    let list: [(Prop, &str); 9] = [
        (Prop::Rope { top: PointF::new(0.0, -170.0) }, "rope"),
        (Prop::Parachute { open: 1.0 }, "parachute"),
        (Prop::Pop { t: 0.12 }, "pop"),
        (Prop::BigBottle { tilt: 0.2 }, "big bottle"),
        (Prop::Zzz { t: 1.2 }, "zzz"),
        (Prop::Rain { t: 0.7 }, "rain"),
        (Prop::Splash { t: 0.15 }, "splash"),
        (Prop::Vapor { t: 0.9 }, "vapor"),
        (Prop::TrashBin { lid: 0.0 }, "trash bin"),
    ];
    let mut s = Sheet::new(5, list.len(), (220.0, 280.0), false);
    for (i, (prop, label)) in list.into_iter().enumerate() {
        let at = s.feet(i, 70.0);
        let prop = match prop {
            Prop::Rope { top } => Prop::Rope { top: at.offset(top.x, top.y) },
            other => other,
        };
        let spec = PropSpec { prop, at };
        let r = props::bounds(&spec, 1.0);
        let ri = r.to_rect_i();
        let mut piece = Pixmap::new(ri.width().max(1) as u32, ri.height().max(1) as u32).expect("prop pixmap");
        props::draw(&mut piece.as_mut(), &spec, PointF::new(ri.left as f32, ri.top as f32), 1.0);
        s.paste(&piece, PointF::new(ri.left as f32, ri.top as f32));
        s.caption(fonts, i, label);
    }
    s.save("sheet_props");
}

fn tray(fonts: &mut Fonts) {
    let states = [(0.0, false, "empty"), (0.35, false, "35%"), (0.75, false, "75%"), (1.0, false, "full"), (0.5, true, "after hours")];
    let sizes = [16u32, 20, 24, 32];
    let zoom = 6u32;
    let cell = (32.0 * zoom as f32 + 40.0, 32.0 * (zoom + 1) as f32 + 50.0);
    for dark in [false, true] {
        let mut s = Sheet::new(states.len() as u32, states.len() * sizes.len(), cell, dark);
        for (row, size) in sizes.into_iter().enumerate() {
            for (col, (fill, sleeping, label)) in states.into_iter().enumerate() {
                let i = row * states.len() + col;
                let icon = tray_icon::draw(size, fill, sleeping);
                let o = s.origin(i);
                s.paste(&icon, PointF::new(o.x + 6.0, o.y + 6.0));
                let big = upscale(&icon, zoom);
                s.paste(&big, PointF::new(o.x + (cell.0 - big.width() as f32) * 0.5, o.y + 6.0 + size as f32 + 6.0));
                s.caption(fonts, i, &format!("{size}px {label}"));
            }
        }
        s.save(if dark { "sheet_tray_dark" } else { "sheet_tray" });
    }
}

/// Nearest-neighbor zoom, so single pixels of the tiny icons stay visible.
fn upscale(src: &Pixmap, k: u32) -> Pixmap {
    let mut out = Pixmap::new(src.width() * k, src.height() * k).expect("zoomed icon");
    let (w, data) = (src.width(), src.data());
    let out_w = out.width();
    let dst = out.data_mut();
    for y in 0..src.height() * k {
        for x in 0..out_w {
            let s = (((y / k) * w + x / k) * 4) as usize;
            let d = ((y * out_w + x) * 4) as usize;
            dst[d..d + 4].copy_from_slice(&data[s..s + 4]);
        }
    }
    out
}

fn postcards(fonts: &mut Fonts) {
    let giot = GiotCharacter::new();
    let cards = [
        PostcardSpec { lines: vec!["Biển xanh lắm bạn ơi!".into(), "Nhớ uống nước nha, 3/8 ly rồi đó.".into()], seed: 7 },
        PostcardSpec { lines: vec!["Tui đang ngắm sóng nè.".into(), "Bạn uống thêm một ly giùm tui nha!".into(), "Thương, Giọt.".into()], seed: 42 },
    ];
    for (scale, name) in [(1.0, "sheet_postcard"), (1.5, "sheet_postcard_150")] {
        let (w, h) = postcard::logical_size();
        let (cw, ch) = ((w * scale).ceil(), (h * scale).ceil());
        let mut s = Sheet::new(2, cards.len(), (cw + 30.0, ch + 40.0), false);
        for (i, spec) in cards.iter().enumerate() {
            let mut card = Pixmap::new(cw as u32, ch as u32).expect("card pixmap");
            postcard::draw(&mut card.as_mut(), spec, &giot, fonts, scale, 1.0);
            let o = s.origin(i);
            s.paste(&card, PointF::new(o.x + 15.0, o.y + 8.0));
            s.caption(fonts, i, &format!("postcard seed {}", spec.seed));
        }
        s.save(name);
    }
}
