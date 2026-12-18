//! Live pictures of items for the notebook (docs/arch/architecture.md § Panel): the item's own art drawn small instead of a
//! generic stamp. An item not owned yet shows as a soft silhouette of the same picture: its shape says what it is.

use crate::character::accessory::AccessoryKind;
use crate::character::expression::{self, Expression};
use crate::character::giot::GiotCharacter;
use crate::character::{Character, DrawParams, Pose};
use crate::economy::ItemRef;
use crate::garden::{FertilizerKind, PlantKind};
use crate::geom::{PointF, RectF};
use crate::house::DecorId;
use crate::pots::PotId;
use crate::render::{self, kit};
use crate::skins::SkinId;
use tiny_skia::{GradientStop, LinearGradient, Pixmap, PixmapMut, PixmapPaint, Point, SpreadMode, Transform};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thumb {
    /// Giọt in `skin`, trying on `wearing`.
    Giot { skin: SkinId, wearing: Option<AccessoryKind> },
    Pot(PotId),
    /// A seed packet shows the fruit it grows into.
    Fruit(PlantKind),
    Fertilizer(FertilizerKind),
    Decor(DecorId),
}

impl Thumb {
    /// The picture for `item`, accessories tried on Giọt in the `skin` she wears now; `None` keeps the item's stamp.
    pub fn of(item: ItemRef, skin: SkinId) -> Option<Thumb> {
        match item {
            ItemRef::Skin(s) => Some(Thumb::Giot { skin: s, wearing: None }),
            ItemRef::Accessory(a) => Some(Thumb::Giot { skin, wearing: Some(a) }),
            ItemRef::Pot(p) => Some(Thumb::Pot(p)),
            ItemRef::Seed(k) => Some(Thumb::Fruit(k)),
            ItemRef::Fertilizer(f) => Some(Thumb::Fertilizer(f)),
            ItemRef::Decor(d) => Some(Thumb::Decor(d)),
            ItemRef::StickerPack(_) => None,
        }
    }

    /// Logical px of art from the feet to the top of the plain picture.
    fn art_h(self) -> f32 {
        match self {
            Thumb::Giot { .. } => crate::tuning::GIOT_LOGICAL_HEIGHT,
            Thumb::Pot(_) => POT_ART_H,
            Thumb::Fruit(_) => FRUIT_ART_H,
            Thumb::Fertilizer(_) => BOTTLE_ART_H,
            Thumb::Decor(_) => render::house::DECOR_ART_H,
        }
    }
}

/// Wider than tall, so a pot is sized by its width: it then fits the same square as a standing Giọt.
const POT_ART_H: f32 = 66.0;
/// A fruit is round: drawn a little smaller than the square so it does not crowd the tile.
const FRUIT_ART_H: f32 = 40.0;
const BOTTLE_ART_H: f32 = 44.0;
/// Opacity of a silhouette's ink.
const SILHOUETTE_ALPHA: u32 = 120;

/// Draws `thumb` standing on (cx, bottom), `h` logical px tall, in the panel space of `ts` (a translate and a uniform scale).
/// `silhouette` flattens the picture to that ink; `lively` (the tile under the mouse) has Giọt wave in what she tries on.
#[allow(clippy::too_many_arguments)]
pub fn draw(pm: &mut PixmapMut<'_>, ts: Transform, thumb: Thumb, cx: f32, bottom: f32, h: f32, silhouette: Option<[u8; 3]>, lively: bool) {
    let feet = PointF::new(ts.tx + cx * ts.sx, ts.ty + bottom * ts.sy);
    let scale = h * ts.sy / thumb.art_h();
    match silhouette {
        None => paint(pm, thumb, feet, scale, lively),
        Some(ink) => paint_silhouette(pm, thumb, feet, scale, ink),
    }
}

fn paint(pm: &mut PixmapMut<'_>, thumb: Thumb, feet: PointF, scale: f32, lively: bool) {
    match thumb {
        Thumb::Giot { skin, wearing } => {
            let worn = wearing.map(|a| [a]);
            let accessories: &[AccessoryKind] = worn.as_ref().map_or(&[], |w| &w[..]);
            let p = DrawParams { expr: expression::params(Expression::Happy), accessories, ..DrawParams::plain(if lively { Pose::Wave { phase: 0.3 } } else { Pose::Stand }, scale, 1.0) };
            GiotCharacter::with_skin(skin).draw(pm, feet, &p);
        }
        Thumb::Pot(pot) => render::garden::draw_pot_alone(pm, pot, feet, scale),
        Thumb::Fruit(kind) => render::garden::draw_fruit_alone(pm, kind, feet, FRUIT_ART_H * 0.8 * scale),
        Thumb::Fertilizer(kind) => bottle(pm, kind, Transform::from_translate(feet.x, feet.y).pre_scale(scale, scale)),
        Thumb::Decor(id) => render::house::draw_decor_alone(pm, id, feet, scale * 1.2),
    }
}

/// Liquid color of each fertilizer; the rainbow one pours a gradient instead.
fn liquid(kind: FertilizerKind) -> [u8; 3] {
    match kind {
        FertilizerKind::Basic => [112, 180, 88],
        FertilizerKind::Fast => [80, 178, 226],
        FertilizerKind::Super => [156, 112, 214],
        FertilizerKind::GoldenChance => [240, 194, 64],
        FertilizerKind::Giant => [214, 120, 64],
        FertilizerKind::Rainbow => [236, 120, 150],
        FertilizerKind::Everbloom => [240, 140, 186],
        FertilizerKind::Lucky => [72, 168, 104],
    }
}

const JAR_HW: f32 = 12.0;
const JAR_R: f32 = 6.0;
const JAR_TOP: f32 = -30.0;
const LIQUID_TOP: f32 = -18.0;

/// The jar's outline from `top` down to the feet: bottom corners rounded, top corners too unless `flat_top` (the liquid's level).
fn jar(top: f32, flat_top: bool) -> Option<tiny_skia::Path> {
    let (w, r) = (JAR_HW, JAR_R);
    let mut pb = tiny_skia::PathBuilder::new();
    if flat_top {
        pb.move_to(-w, top);
        pb.line_to(w, top);
    } else {
        pb.move_to(-w + r, top);
        pb.line_to(w - r, top);
        pb.quad_to(w, top, w, top + r);
    }
    pb.line_to(w, -r);
    pb.quad_to(w, 0.0, w - r, 0.0);
    pb.line_to(-w + r, 0.0);
    pb.quad_to(-w, 0.0, -w, -r);
    if flat_top {
        pb.close();
    } else {
        pb.line_to(-w, top + r);
        pb.quad_to(-w, top, -w + r, top);
        pb.close();
    }
    pb.finish()
}

/// A glass jar with a cork, filled part way with the fertilizer's color, feet at the origin (logical px).
fn bottle(pm: &mut PixmapMut<'_>, kind: FertilizerKind, ts: Transform) {
    let ink = kit::rgb([70, 60, 66], 1.0);
    let (Some(glass), Some(pool)) = (jar(JAR_TOP, false), jar(LIQUID_TOP, true)) else { return };
    kit::contact_shadow(pm, ts, 0.0, 0.5, 15.0, 2.6, 0.32);
    if let Some(neck) = render::rounded_rect(&RectF::new(-6.0, JAR_TOP - 7.0, 6.0, JAR_TOP + 1.0), 1.5) {
        render::fill(pm, &neck, kit::rgb([236, 246, 250], 0.9), ts);
        render::stroke(pm, &neck, ink, 1.4, ts);
    }
    render::fill(pm, &glass, kit::rgb([236, 246, 250], 0.85), ts);
    let shader = if kind == FertilizerKind::Rainbow {
        let bands = [[236, 96, 96], [244, 196, 72], [104, 196, 112], [88, 150, 230], [168, 112, 214]];
        let stops = bands.iter().enumerate().map(|(i, c)| GradientStop::new(i as f32 / 4.0, kit::rgb(*c, 1.0))).collect();
        LinearGradient::new(Point::from_xy(-JAR_HW, 0.0), Point::from_xy(JAR_HW, 0.0), stops, SpreadMode::Pad, Transform::identity())
    } else {
        let tint = kit::rgb(liquid(kind), 1.0);
        let stops = vec![GradientStop::new(0.0, kit::lift(tint, 0.2)), GradientStop::new(1.0, kit::shade(tint, 0.25))];
        LinearGradient::new(Point::from_xy(0.0, LIQUID_TOP), Point::from_xy(0.0, 0.0), stops, SpreadMode::Pad, Transform::identity())
    };
    if let Some(shader) = shader {
        kit::fill_with(pm, &pool, shader, ts);
    }
    let mut shine = tiny_skia::PathBuilder::new();
    shine.move_to(-7.5, JAR_TOP + 5.0);
    shine.line_to(-7.5, -6.0);
    if let Some(shine) = shine.finish() {
        render::stroke(pm, &shine, kit::rgb([255, 255, 255], 0.8), 2.0, ts);
    }
    render::stroke(pm, &glass, ink, 1.6, ts);
    if let Some(cork) = render::rounded_rect(&RectF::new(-5.0, JAR_TOP - 13.0, 5.0, JAR_TOP - 6.0), 1.5) {
        render::fill(pm, &cork, kit::rgb([196, 146, 96], 1.0), ts);
        render::stroke(pm, &cork, ink, 1.3, ts);
    }
}

fn paint_silhouette(pm: &mut PixmapMut<'_>, thumb: Thumb, feet: PointF, scale: f32, ink: [u8; 3]) {
    let reach = thumb.art_h() * 1.4 * scale;
    let side = reach.ceil() as u32 * 2;
    let Some(mut layer) = Pixmap::new(side, side) else { return };
    let local = PointF::new(reach, reach * 1.5);
    paint(&mut layer.as_mut(), thumb, local, scale, false);
    for px in layer.data_mut().chunks_exact_mut(4) {
        let a = u32::from(px[3]) * SILHOUETTE_ALPHA / 255;
        for (c, i) in px.iter_mut().zip(ink) {
            *c = (u32::from(i) * a / 255) as u8;
        }
        px[3] = a as u8;
    }
    pm.draw_pixmap((feet.x - local.x) as i32, (feet.y - local.y) as i32, layer.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
}
