//! The `Character` trait shared by Giọt, the cast, the visitor and PNG skins, plus the drawing vocabulary
//! (pose, held prop, tint, hit regions). Art is authored in logical px and drawn at `DrawParams::scale`.

pub mod accessory;
pub mod expression;
pub mod face;
pub mod giot;
pub mod skin;

use crate::garden::PlantKind;
use crate::geom::{PointF, RectF};
use accessory::AccessoryKind;
use expression::ExpressionParams;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tiny_skia::PixmapMut;

/// Every actor that can appear (and speak). Con Trỏ is the real cursor: never drawn, never speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CharacterId {
    Giot,
    TraSua,
    CucDa,
    MayMe,
    /// A neighbor's Giọt (LAN): Giọt art with a tint and a name tag.
    Visitor,
}

impl CharacterId {
    /// Lowest relationship level at which this actor appears (Trà Sữa and Cục Đá from level 2; Mây Mẹ may visit on the
    /// 7-day anniversary of a level-1 user; LAN visitors at any level).
    pub fn min_level(self) -> u8 {
        match self {
            CharacterId::TraSua | CharacterId::CucDa => 2,
            CharacterId::Giot | CharacterId::MayMe | CharacterId::Visitor => 1,
        }
    }
}

/// Body action driven by motion scripts; parameters are animation phases in 0..1 (or amounts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pose {
    Stand,
    Walk { phase: f32 },
    Run { phase: f32 },
    /// Legs dangling over an edge.
    Sit { swing: f32 },
    /// Lying on the belly looking down from a window top.
    LieDown,
    /// Upside down on a rope.
    Hang,
    /// Held by the cursor, legs swinging.
    Held { swing: f32 },
    Fall,
    Jump,
    /// Splat; 1 = flattest.
    Squashed { amount: f32 },
    /// Puddle after a high drop; `regroup` 0 = flat puddle .. 1 = whole again.
    Puddle { regroup: f32 },
    Stretch { phase: f32 },
    /// "ực ực" from a bottle or cup.
    Drink { phase: f32 },
    /// Watering can tilted over the pot.
    Water { phase: f32 },
    Wave { phase: f32 },
    /// Hand raised for a high five.
    HighFive,
    Hug,
    Sleep,
    Clap { phase: f32 },
    /// Easter egg: three mini drops running in a circle; `phase` 0..1 over the whole split.
    Split { phase: f32 },
}

/// Prop held in Giọt's hands (scene props such as rope or parachute are `render::props`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldProp {
    Cup,
    WateringCan,
    Fruit(PlantKind),
    Seed,
}

/// Body recolor for the visitor Giọt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tint {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Everything needed to draw one frame of an actor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawParams<'a> {
    pub pose: Pose,
    pub expr: ExpressionParams,
    /// Seconds since the actor appeared (breathing, idle wiggle, particles).
    pub t: f32,
    /// Pupil direction toward the cursor, each axis in -1..=1.
    pub look: PointF,
    /// 0 open .. 1 closed.
    pub blink: f32,
    /// Motion squash/stretch on top of the expression's; 1 = neutral.
    pub squash: f32,
    /// Whole-body rotation around the feet, radians, clockwise on screen (y down); applied after `flip_x`, which
    /// mirrors the body around the vertical axis through the feet.
    pub rotation: f32,
    pub flip_x: bool,
    /// `PLUMPNESS_MIN..=1`: smaller, paler, droopier eyes when low.
    pub plumpness: f32,
    pub accessories: &'a [AccessoryKind],
    /// Giọt: `None` = the cup. Cast members: `None` = empty hands (a cup only with `Some(HeldProp::Cup)`).
    pub held: Option<HeldProp>,
    pub tint: Option<Tint>,
    /// 0 whole .. 1 gone: Cục Đá melts (slump, puddle, gone after 0.85); Trà Sữa and Mây Mẹ fade out as one shape.
    pub dissolve: f32,
    /// Physical px per logical px.
    pub scale: f32,
    /// The actor's bubble is on screen and typing (PNG skins show their `talk` frames).
    pub talking: bool,
    /// The actor is in its exit motion (PNG skins show their `leave` frames).
    pub leaving: bool,
}

/// Which part of an actor a point is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    Head,
    Body,
    Cup,
    Hand,
}

/// Hit rectangles in the same coordinate space as the `feet` passed to `hit_regions` (layer px or screen px).
/// `head` and `body` are always `Some`. `cup` only while the cup is in hand (Giọt: `held` is `None` or `Cup`; cast:
/// `Some(Cup)` only) and the expression leaves the hands alone (`Hands::Auto`). `hand` only while a hand is raised: `Pose::HighFive`,
/// `Pose::Wave`, the hide-and-seek beckon; it is the high-five touch target.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitRegions {
    pub head: Option<RectF>,
    pub body: Option<RectF>,
    pub cup: Option<RectF>,
    pub hand: Option<RectF>,
}

impl HitRegions {
    pub fn translate(&self, dx: f32, dy: f32) -> HitRegions {
        let t = |r: Option<RectF>| r.map(|r| r.translate(dx, dy));
        HitRegions { head: t(self.head), body: t(self.body), cup: t(self.cup), hand: t(self.hand) }
    }

    /// Priority cup > hand > head > body.
    pub fn hit(&self, p: PointF) -> Option<Region> {
        [(self.cup, Region::Cup), (self.hand, Region::Hand), (self.head, Region::Head), (self.body, Region::Body)]
            .into_iter()
            .find(|(r, _)| r.is_some_and(|r| r.contains(p)))
            .map(|(_, region)| region)
    }

    pub fn bounds(&self) -> Option<RectF> {
        [self.head, self.body, self.cup, self.hand].into_iter().flatten().reduce(|a, b| a.union(&b))
    }
}

/// Points on an actor's body for one pose, in the coordinate space of the `feet` given. Accessories, props, bubbles,
/// particles, the rope grip and the hide-and-seek peek all attach here instead of guessing offsets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyAnchors {
    /// Top of the head (bubble tail target; below the feet in `Pose::Hang`).
    pub head_top: PointF,
    /// Midpoint between the eyes (the hide-and-seek eye peek).
    pub eyes: PointF,
    /// The free / raised hand (rope grip, high five, beckon).
    pub hand: PointF,
    /// Center of the held cup.
    pub cup: PointF,
    /// Scarf line.
    pub neck: PointF,
    /// Head width in px (accessories scale to it).
    pub head_w: f32,
    /// Head rotation, radians.
    pub rotation: f32,
}

impl BodyAnchors {
    /// Upright-chibi proportions for an art box `actor` (w, h) standing at `feet`. Entrance/activity tests use it as
    /// the `EntranceCtx::body` stub; implementations may fall back to it for poses they do not special-case.
    pub fn approx(feet: PointF, actor: (f32, f32)) -> BodyAnchors {
        let (w, h) = actor;
        BodyAnchors {
            head_top: feet.offset(0.0, -h),
            eyes: feet.offset(0.0, -0.55 * h),
            hand: feet.offset(0.45 * w, -0.4 * h),
            cup: feet.offset(0.4 * w, -0.3 * h),
            neck: feet.offset(0.0, -0.35 * h),
            head_w: 0.8 * w,
            rotation: 0.0,
        }
    }
}

/// A drawable actor. `feet` is the bottom-center anchor in pixmap px; art is scaled by `p.scale`.
pub trait Character {
    fn id(&self) -> CharacterId;

    /// Art box (width, height) in logical px at plumpness 1, without margins.
    fn logical_size(&self) -> (f32, f32);

    /// Extra logical px around the art box for squash, particles, accessories and held props.
    fn logical_margin(&self) -> f32;

    fn draw(&self, pm: &mut PixmapMut<'_>, feet: PointF, p: &DrawParams<'_>);

    /// Pure geometry, consistent with `draw`, usable without rendering.
    fn hit_regions(&self, feet: PointF, p: &DrawParams<'_>) -> HitRegions;

    /// Pure geometry, consistent with `draw` (same pose, squash, rotation, flip, scale).
    fn anchors(&self, feet: PointF, p: &DrawParams<'_>) -> BodyAnchors;
}

/// The `config.character.skin` value that selects the code-drawn Giọt.
pub const CODE_DRAWN_SKIN: &str = "giot";

/// Giọt's art for `config.character.skin`: "giot" = code-drawn; otherwise a PNG skin folder in `skins_dir`,
/// falling back to code-drawn Giọt (and logging) when it fails to load.
pub fn load(skin: &str, skins_dir: Option<&Path>) -> Box<dyn Character> {
    let open = |dir: &Path| skin::PngSkin::load(dir).map(|s| Box::new(s) as Box<dyn Character>);
    load_with(skin, skins_dir, open, crate::log::error)
}

/// `load` with the PNG loader and the logger injected (tests cannot touch the file system or the log).
fn load_with(
    skin: &str,
    skins_dir: Option<&Path>,
    open: impl FnOnce(&Path) -> Result<Box<dyn Character>, String>,
    log: impl FnOnce(&str),
) -> Box<dyn Character> {
    let name = skin.trim();
    if name.is_empty() || name.eq_ignore_ascii_case(CODE_DRAWN_SKIN) {
        return Box::new(giot::GiotCharacter::new());
    }
    let plain_folder = !name.contains(['/', '\\', ':']) && name != "." && name != "..";
    let loaded = match skins_dir {
        _ if !plain_folder => Err("not a plain folder name".to_string()),
        None => Err("no skins folder".to_string()),
        Some(dir) => open(&dir.join(name)),
    };
    loaded.unwrap_or_else(|why| {
        log(&format!("skin '{name}' failed to load ({why}); using the code-drawn Giọt"));
        Box::new(giot::GiotCharacter::new())
    })
}

/// Visitor body colors: soft, readable on any desktop, every hue at least 40° away from Giọt's blue.
const VISITOR_TINTS: [Tint; 8] = [
    Tint { r: 96, g: 206, b: 150 },
    Tint { r: 172, g: 140, b: 236 },
    Tint { r: 255, g: 138, b: 182 },
    Tint { r: 255, g: 168, b: 102 },
    Tint { r: 236, g: 200, b: 72 },
    Tint { r: 250, g: 118, b: 112 },
    Tint { r: 150, g: 206, b: 82 },
    Tint { r: 218, g: 126, b: 214 },
];

/// Deterministic visitor body color from the nickname (distinct from Giọt's blue).
pub fn visitor_tint(nick: &str) -> Tint {
    let nick = crate::render::text::nfc(nick.trim());
    let hash = nick.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    VISITOR_TINTS[(hash % VISITOR_TINTS.len() as u32) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Fake;

    impl Character for Fake {
        fn id(&self) -> CharacterId {
            CharacterId::TraSua
        }
        fn logical_size(&self) -> (f32, f32) {
            (1.0, 1.0)
        }
        fn logical_margin(&self) -> f32 {
            0.0
        }
        fn draw(&self, _: &mut PixmapMut<'_>, _: PointF, _: &DrawParams<'_>) {}
        fn hit_regions(&self, _: PointF, _: &DrawParams<'_>) -> HitRegions {
            HitRegions::default()
        }
        fn anchors(&self, feet: PointF, _: &DrawParams<'_>) -> BodyAnchors {
            BodyAnchors::approx(feet, (1.0, 1.0))
        }
    }

    /// Runs `load_with` and reports (character id, folder the loader was asked for, logged lines).
    fn run(skin: &str, dir: Option<&Path>, ok: bool) -> (CharacterId, Option<std::path::PathBuf>, Vec<String>) {
        let asked = RefCell::new(None);
        let logs = RefCell::new(Vec::new());
        let c = load_with(
            skin,
            dir,
            |d| {
                *asked.borrow_mut() = Some(d.to_path_buf());
                if ok {
                    Ok(Box::new(Fake) as Box<dyn Character>)
                } else {
                    Err("missing idle_0.png".to_string())
                }
            },
            |m| logs.borrow_mut().push(m.to_string()),
        );
        (c.id(), asked.into_inner(), logs.into_inner())
    }

    #[test]
    fn code_drawn_skin_never_touches_the_disk() {
        for skin in ["giot", "GIOT", " giot ", ""] {
            let (id, asked, logs) = run(skin, Some(Path::new("C:/skins")), true);
            assert_eq!(id, CharacterId::Giot);
            assert!(asked.is_none() && logs.is_empty(), "{skin:?}");
        }
    }

    #[test]
    fn png_skin_loads_from_its_folder() {
        let (id, asked, logs) = run("meo", Some(Path::new("C:/skins")), true);
        assert_eq!(id, CharacterId::TraSua);
        assert_eq!(asked, Some(Path::new("C:/skins").join("meo")));
        assert!(logs.is_empty());
    }

    #[test]
    fn failures_fall_back_to_code_drawn_giot_and_log() {
        let cases = [("meo", Some(Path::new("C:/skins")), false), ("meo", None, true), ("../evil", Some(Path::new("C:/skins")), true), ("..", Some(Path::new("C:/skins")), true), ("a\\b", Some(Path::new("C:/skins")), true)];
        for (skin, dir, ok) in cases {
            let (id, asked, logs) = run(skin, dir, ok);
            assert_eq!(id, CharacterId::Giot, "{skin:?}");
            assert_eq!(logs.len(), 1, "{skin:?}");
            if skin.contains(['/', '\\']) || skin == ".." {
                assert!(asked.is_none(), "{skin:?} must not reach the loader");
            }
        }
    }

    fn hue(t: Tint) -> f32 {
        let (r, g, b) = (f32::from(t.r), f32::from(t.g), f32::from(t.b));
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let d = (mx - mn).max(1e-3);
        let h = if mx == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if mx == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        h * 60.0
    }

    #[test]
    fn visitor_tint_is_stable_varied_and_never_giot_blue() {
        let giot = hue(giot::GIOT_BLUE);
        for t in VISITOR_TINTS {
            let d = (hue(t) - giot).abs();
            assert!(d.min(360.0 - d) >= 40.0, "{t:?} too close to Giọt's blue");
        }
        let nicks = ["Lan", "Minh", "Tuấn", "an", "Bảo", "Hà", "Quân", "Vy", "Khoa", "Ngọc"];
        let tints: Vec<Tint> = nicks.iter().map(|n| visitor_tint(n)).collect();
        assert!(tints.iter().all(|t| VISITOR_TINTS.contains(t)));
        assert_eq!(visitor_tint("Lan"), visitor_tint("Lan"));
        assert_eq!(visitor_tint("Tu\u{1ea5}n"), visitor_tint("Tua\u{302}\u{301}n"), "NFC and NFD spell the same nick");
        let distinct: std::collections::HashSet<_> = tints.iter().map(|t| (t.r, t.g, t.b)).collect();
        assert!(distinct.len() >= 4, "nicknames should spread over the palette");
    }
}
