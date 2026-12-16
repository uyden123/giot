//! Easter eggs: the pure recognizers and calendar checks that decide an egg was found, and the closed catalog of eggs.
//! Mouse and calendar only, never keyboard: gestures are read from the cursor path and mouse events on Giọt's own layers,
//! calendar eggs from the date and clock (lunar dates through `seasonal`), count eggs from lifetime counters, rare eggs from a roll.
//! This module returns `EasterEgg` triggers and writes nothing: the show plays the egg's scene (`EasterEgg::scene_id`) and calls `Memory::record_egg`.

use crate::geom::{PointF, RectF};
use crate::interaction::Gesture;
use crate::seasonal;
use crate::time::{Date, LocalDateTime, Weekday};
use crate::tuning::{EGG_CUP_MILESTONES, EGG_DOUBLE_THROW_MS, EGG_POKE_TOTAL, EGG_STILL_MS, EGG_WHEEL_TOTAL, LINGER_SLOP_LOGICAL, ORBIT_RADIUS_LOGICAL, SHINY_DAY_CHANCE};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

// Feel values, logical px and ms.
/// Cursor samples older than this are forgotten, so a path is always a recent drawing.
const PATH_MAX_MS: u64 = 10_000;
/// A sample joins the path once the cursor moved this far from the last one.
const PATH_STEP_LOGICAL: f32 = 10.0;
const PATH_MAX_POINTS: usize = 400;
const CIRCLE_TURNS: f32 = 3.0;
/// Samples nearer than this to the body center add no angle (the angle there is unstable).
const CIRCLE_MIN_RADIUS_LOGICAL: f32 = 8.0;
/// A heart smaller than this (either edge) is a wiggle.
const SHAPE_MIN_LOGICAL: f32 = 50.0;
const HEART_MIN_POINTS: usize = 12;
const HEART_MAX_POINTS: usize = 200;
/// Width over height of a heart's bounding box.
const HEART_ASPECT: std::ops::RangeInclusive<f32> = 0.6..=1.6;
/// The loop's start and end lie within this fraction of its larger edge.
const HEART_CLOSE_FRACTION: f32 = 0.35;
/// Path length over (width + height) of a heart drawn once.
const HEART_LENGTH_RATIO: std::ops::RangeInclusive<f32> = 1.3..=3.2;
/// How far the top notch must dip below the lobes' tops, as a fraction of the height.
const HEART_NOTCH_FRACTION: f32 = 0.10;
const HEART_TIP_FRACTION: f32 = 0.15;
/// The notch and the tip are two distinct crossings of the center line, at least this fraction of the height apart.
const HEART_NOTCH_TO_TIP_FRACTION: f32 = 0.4;
const HEART_LOBE_FRACTION: f32 = 0.12;
const EIGHT_MIN_POINTS: usize = 12;
/// Each lobe of an eight turns the cursor's direction by at least this much, opposite ways.
const EIGHT_LOBE_TURN: f32 = PI;
/// An eight is at least this long and this wide (logical px).
const EIGHT_LONG_EDGE_LOGICAL: f32 = 60.0;
const EIGHT_SHORT_EDGE_LOGICAL: f32 = 25.0;
/// Frames further apart than this break a rest (the cursor was not watched in between).
const STILL_MAX_GAP_MS: u64 = 1_000;

/// How an egg is found; decides who checks it (`Easter` observers, `calendar_due`) and how it replays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EggKind {
    /// A mouse gesture on Giọt's layers; plays its scene when first found, later only a short reaction.
    Gesture,
    /// A date; its scene plays at most once per day while the date holds.
    Calendar,
    /// A time of day (11:11, 12:34); at most once per day.
    Clock,
    /// A lifetime cup count; plays once.
    Count,
    /// A rare roll; plays when it hits.
    Rare,
}

/// The closed catalog. Every egg has a scene `egg_<wire name>` in `assets/scenes.toml` (`EasterEgg::scene_id`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EasterEgg {
    #[serde(rename = "heart_drawn")]
    HeartDrawn,
    #[serde(rename = "circle_around")]
    CircleAround,
    #[serde(rename = "figure_eight")]
    FigureEight,
    #[serde(rename = "wheel_50")]
    Wheel50,
    #[serde(rename = "poke_100")]
    Poke100,
    #[serde(rename = "trash_throw")]
    TrashThrow,
    #[serde(rename = "drop_on_pot")]
    DropOnPot,
    #[serde(rename = "double_throw")]
    DoubleThrow,
    #[serde(rename = "still_ten")]
    StillTen,
    #[serde(rename = "world_water_day")]
    WorldWaterDay,
    #[serde(rename = "april_fools")]
    AprilFools,
    #[serde(rename = "valentine")]
    Valentine,
    #[serde(rename = "women_8_3")]
    Women8,
    #[serde(rename = "women_20_10")]
    Women20,
    #[serde(rename = "children_day")]
    ChildrenDay,
    #[serde(rename = "mid_autumn")]
    MidAutumn,
    #[serde(rename = "halloween")]
    Halloween,
    #[serde(rename = "teachers_day")]
    TeachersDay,
    #[serde(rename = "noel")]
    Noel,
    #[serde(rename = "tet_li_xi")]
    TetLixi,
    #[serde(rename = "friday_13")]
    Friday13,
    #[serde(rename = "birthday")]
    Birthday,
    #[serde(rename = "wish_1111")]
    Wish1111,
    #[serde(rename = "seq_1234")]
    Seq1234,
    #[serde(rename = "cup_100")]
    Cup100,
    #[serde(rename = "cup_500")]
    Cup500,
    #[serde(rename = "cup_1000")]
    Cup1000,
    #[serde(rename = "shiny_day")]
    ShinyDay,
    #[serde(rename = "shooting_star")]
    ShootingStar,
}

impl EasterEgg {
    pub const ALL: [EasterEgg; 29] = [EasterEgg::HeartDrawn, EasterEgg::CircleAround, EasterEgg::FigureEight, EasterEgg::Wheel50, EasterEgg::Poke100, EasterEgg::TrashThrow, EasterEgg::DropOnPot, EasterEgg::DoubleThrow, EasterEgg::StillTen, EasterEgg::WorldWaterDay, EasterEgg::AprilFools, EasterEgg::Valentine, EasterEgg::Women8, EasterEgg::Women20, EasterEgg::ChildrenDay, EasterEgg::MidAutumn, EasterEgg::Halloween, EasterEgg::TeachersDay, EasterEgg::Noel, EasterEgg::TetLixi, EasterEgg::Friday13, EasterEgg::Birthday, EasterEgg::Wish1111, EasterEgg::Seq1234, EasterEgg::Cup100, EasterEgg::Cup500, EasterEgg::Cup1000, EasterEgg::ShinyDay, EasterEgg::ShootingStar];

    /// The serde name; `parse` is its inverse.
    pub fn as_str(self) -> &'static str {
        match self {
            EasterEgg::HeartDrawn => "heart_drawn",
            EasterEgg::CircleAround => "circle_around",
            EasterEgg::FigureEight => "figure_eight",
            EasterEgg::Wheel50 => "wheel_50",
            EasterEgg::Poke100 => "poke_100",
            EasterEgg::TrashThrow => "trash_throw",
            EasterEgg::DropOnPot => "drop_on_pot",
            EasterEgg::DoubleThrow => "double_throw",
            EasterEgg::StillTen => "still_ten",
            EasterEgg::WorldWaterDay => "world_water_day",
            EasterEgg::AprilFools => "april_fools",
            EasterEgg::Valentine => "valentine",
            EasterEgg::Women8 => "women_8_3",
            EasterEgg::Women20 => "women_20_10",
            EasterEgg::ChildrenDay => "children_day",
            EasterEgg::MidAutumn => "mid_autumn",
            EasterEgg::Halloween => "halloween",
            EasterEgg::TeachersDay => "teachers_day",
            EasterEgg::Noel => "noel",
            EasterEgg::TetLixi => "tet_li_xi",
            EasterEgg::Friday13 => "friday_13",
            EasterEgg::Birthday => "birthday",
            EasterEgg::Wish1111 => "wish_1111",
            EasterEgg::Seq1234 => "seq_1234",
            EasterEgg::Cup100 => "cup_100",
            EasterEgg::Cup500 => "cup_500",
            EasterEgg::Cup1000 => "cup_1000",
            EasterEgg::ShinyDay => "shiny_day",
            EasterEgg::ShootingStar => "shooting_star",
        }
    }

    pub fn parse(s: &str) -> Option<EasterEgg> {
        EasterEgg::ALL.into_iter().find(|e| e.as_str() == s)
    }

    pub fn kind(self) -> EggKind {
        match self {
            EasterEgg::HeartDrawn => EggKind::Gesture,
            EasterEgg::CircleAround => EggKind::Gesture,
            EasterEgg::FigureEight => EggKind::Gesture,
            EasterEgg::Wheel50 => EggKind::Gesture,
            EasterEgg::Poke100 => EggKind::Gesture,
            EasterEgg::TrashThrow => EggKind::Gesture,
            EasterEgg::DropOnPot => EggKind::Gesture,
            EasterEgg::DoubleThrow => EggKind::Gesture,
            EasterEgg::StillTen => EggKind::Gesture,
            EasterEgg::WorldWaterDay => EggKind::Calendar,
            EasterEgg::AprilFools => EggKind::Calendar,
            EasterEgg::Valentine => EggKind::Calendar,
            EasterEgg::Women8 => EggKind::Calendar,
            EasterEgg::Women20 => EggKind::Calendar,
            EasterEgg::ChildrenDay => EggKind::Calendar,
            EasterEgg::MidAutumn => EggKind::Calendar,
            EasterEgg::Halloween => EggKind::Calendar,
            EasterEgg::TeachersDay => EggKind::Calendar,
            EasterEgg::Noel => EggKind::Calendar,
            EasterEgg::TetLixi => EggKind::Calendar,
            EasterEgg::Friday13 => EggKind::Calendar,
            EasterEgg::Birthday => EggKind::Calendar,
            EasterEgg::Wish1111 => EggKind::Clock,
            EasterEgg::Seq1234 => EggKind::Clock,
            EasterEgg::Cup100 => EggKind::Count,
            EasterEgg::Cup500 => EggKind::Count,
            EasterEgg::Cup1000 => EggKind::Count,
            EasterEgg::ShinyDay => EggKind::Rare,
            EasterEgg::ShootingStar => EggKind::Rare,
        }
    }

    /// Scene id in scenes.toml: `egg_` + the wire name.
    pub fn scene_id(self) -> String {
        format!("egg_{}", self.as_str())
    }

    /// The riddle shown in the collection menu until the egg is found (it never names the trick).
    pub fn hint_vi(self) -> &'static str {
        match self {
            EasterEgg::HeartDrawn => "Vẽ một trái tim quanh Giọt bằng con trỏ",
            EasterEgg::CircleAround => "Đi vòng quanh Giọt thật nhiều lần",
            EasterEgg::FigureEight => "Vẽ số 8 bằng con trỏ",
            EasterEgg::Wheel50 => "Lăn chuột trên người Giọt thật nhiều",
            EasterEgg::Poke100 => "Chọc Giọt một trăm lần",
            EasterEgg::TrashThrow => "Ném Giọt vào Thùng Rác",
            EasterEgg::DropOnPot => "Thả Giọt xuống chậu cây",
            EasterEgg::DoubleThrow => "Ném Giọt hai lần liên tiếp",
            EasterEgg::StillTen => "Để con trỏ đứng yên trên Giọt thật lâu",
            EasterEgg::WorldWaterDay => "Một ngày đặc biệt của nước, cuối tháng ba",
            EasterEgg::AprilFools => "Ngày nói dối, đầu tháng tư",
            EasterEgg::Valentine => "Ngày của những trái tim, giữa tháng hai",
            EasterEgg::Women8 => "Mùng tám tháng ba",
            EasterEgg::Women20 => "Hai mươi tháng mười",
            EasterEgg::ChildrenDay => "Ngày thiếu nhi, đầu tháng sáu",
            EasterEgg::MidAutumn => "Rằm tháng tám",
            EasterEgg::Halloween => "Đêm cuối tháng mười",
            EasterEgg::TeachersDay => "Hai mươi tháng mười một",
            EasterEgg::Noel => "Đêm Noel",
            EasterEgg::TetLixi => "Mùng một Tết",
            EasterEgg::Friday13 => "Thứ sáu ngày mười ba",
            EasterEgg::Birthday => "Ngày Giọt gặp bạn lần đầu, mỗi năm",
            EasterEgg::Wish1111 => "Một lời ước lúc mười một giờ mười một",
            EasterEgg::Seq1234 => "Mười hai giờ ba mươi tư",
            EasterEgg::Cup100 => "Ly nước thứ một trăm",
            EasterEgg::Cup500 => "Ly nước thứ năm trăm",
            EasterEgg::Cup1000 => "Ly nước thứ một nghìn",
            EasterEgg::ShinyDay => "Một ngày rất hiếm",
            EasterEgg::ShootingStar => "Một ngôi sao băng rất hiếm",
        }
    }
}

/// Accumulating state of the gesture recognizers; transient (never persisted: lifetime counts live in `Memory`).
#[derive(Clone, Debug, Default)]
pub struct Easter {
    path: Vec<(PointF, u64)>,
    still: Option<Still>,
    last_throw_ms: Option<u64>,
}

/// The cursor resting on the body since `since`.
#[derive(Clone, Copy, Debug)]
struct Still {
    anchor: PointF,
    since: u64,
    last_t: u64,
    fired: bool,
}

impl Easter {
    pub fn new() -> Easter {
        Easter::default()
    }

    /// Per frame with the cursor (screen px) and Giọt's body rect while Giọt is on screen: recognizes `HeartDrawn`,
    /// `CircleAround`, `FigureEight` from the path around the body (only samples within `ORBIT_RADIUS_LOGICAL`, a path
    /// forgotten after `PATH_MAX_MS` of idling) and `StillTen` (cursor on the body, still within `LINGER_SLOP_LOGICAL`, for `EGG_STILL_MS`).
    pub fn observe_cursor(&mut self, cursor: PointF, mono_ms: u64, body: RectF, scale: f32) -> Vec<EasterEgg> {
        let mut found = Vec::new();
        self.track_still(cursor, mono_ms, body, scale, &mut found);
        found.extend(self.track_path(cursor, mono_ms, body, scale));
        found
    }

    fn track_still(&mut self, cursor: PointF, now: u64, body: RectF, scale: f32, found: &mut Vec<EasterEgg>) {
        if !body.contains(cursor) {
            self.still = None;
            return;
        }
        let slop = LINGER_SLOP_LOGICAL * scale;
        let mut still = self
            .still
            .filter(|s| cursor.dist(s.anchor) <= slop && now.saturating_sub(s.last_t) <= STILL_MAX_GAP_MS)
            .unwrap_or(Still { anchor: cursor, since: now, last_t: now, fired: false });
        still.last_t = now;
        if !still.fired && now.saturating_sub(still.since) >= EGG_STILL_MS {
            still.fired = true;
            found.push(EasterEgg::StillTen);
        }
        self.still = Some(still);
    }

    fn track_path(&mut self, cursor: PointF, now: u64, body: RectF, scale: f32) -> Option<EasterEgg> {
        let center = body.center();
        if cursor.dist(center) > ORBIT_RADIUS_LOGICAL * scale {
            self.path.clear();
            return None;
        }
        self.path.retain(|(_, t)| now.saturating_sub(*t) <= PATH_MAX_MS);
        if self.path.last().is_some_and(|(last, _)| last.dist(cursor) < PATH_STEP_LOGICAL * scale) {
            return None;
        }
        if self.path.len() == PATH_MAX_POINTS {
            self.path.remove(0);
        }
        self.path.push((cursor, now));
        let pts: Vec<PointF> = self.path.iter().map(|(p, _)| *p).collect();
        let egg = if is_heart(&pts, scale) {
            Some(EasterEgg::HeartDrawn)
        } else if is_figure_eight(&pts, scale) {
            Some(EasterEgg::FigureEight)
        } else if turns_around(&pts, center, scale).abs() >= CIRCLE_TURNS {
            Some(EasterEgg::CircleAround)
        } else {
            None
        };
        if egg.is_some() {
            self.path.clear();
        }
        egg
    }

    /// Per `Gesture` on Giọt's layers: `DoubleThrow` (two `Release { thrown: true }` within `EGG_DOUBLE_THROW_MS`).
    /// The lifetime counts (`Poke100`, `Wheel50`) are checked by `counted` from `Memory`, not here.
    pub fn on_gesture(&mut self, gesture: &Gesture, mono_ms: u64) -> Vec<EasterEgg> {
        let Gesture::Release { thrown: true, .. } = gesture else { return Vec::new() };
        let double = self.last_throw_ms.is_some_and(|prev| mono_ms.saturating_sub(prev) <= EGG_DOUBLE_THROW_MS);
        self.last_throw_ms = if double { None } else { Some(mono_ms) };
        if double {
            vec![EasterEgg::DoubleThrow]
        } else {
            Vec::new()
        }
    }

    /// Giọt was released over the Thùng Rác prop (`TrashThrow`) or over the garden pot (`DropOnPot`): `landed` is the
    /// screen rect of the thing she landed on, `at` the feet; `None` when she landed on neither.
    pub fn on_landed(&mut self, at: PointF, trash: Option<RectF>, pot: Option<RectF>) -> Option<EasterEgg> {
        if trash.is_some_and(|r| r.contains(at)) {
            Some(EasterEgg::TrashThrow)
        } else if pot.is_some_and(|r| r.contains(at)) {
            Some(EasterEgg::DropOnPot)
        } else {
            None
        }
    }

    /// Forget every path and timer (new appearance).
    pub fn reset(&mut self) {
        *self = Easter::default();
    }
}

/// Lifetime-count eggs that just became true: `Poke100` (pokes), `Wheel50` (wheel notches), `Cup100/500/1000` (cups).
/// Pure over the counters; the caller filters out eggs already found.
pub fn counted(pokes: u32, wheel_notches: u32, cups_total: u64) -> Vec<EasterEgg> {
    let [cup_100, cup_500, cup_1000] = EGG_CUP_MILESTONES;
    [
        (EasterEgg::Poke100, pokes >= EGG_POKE_TOTAL),
        (EasterEgg::Wheel50, wheel_notches >= EGG_WHEEL_TOTAL),
        (EasterEgg::Cup100, cups_total >= cup_100),
        (EasterEgg::Cup500, cups_total >= cup_500),
        (EasterEgg::Cup1000, cups_total >= cup_1000),
    ]
    .into_iter()
    .filter_map(|(egg, reached)| reached.then_some(egg))
    .collect()
}

/// What the calendar and clock checks read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalendarFacts {
    pub now: LocalDateTime,
    /// `Memory::profile::first_met`, for the birthday.
    pub first_met: Option<Date>,
}

/// Calendar, clock and rare eggs that hold right now, in a fixed priority order (holiday > clock > rare); the caller
/// drops the ones already played today (`DailyFlags::eggs`) and plays at most one per tick. Dates: 22/3, 1/4, 14/2, 8/3, 20/10, 1/6,
/// lunar 15/8 (`seasonal::trung_thu_date`), 31/10, 20/11, 24 and 25/12, mùng 1 to 3 Tết, Friday the 13th, 11:11 and 12:34 (the exact minute),
/// the first-met day each later year. `ShinyDay` rolls `SHINY_DAY_CHANCE` once per day from `rng`; `ShootingStar` is rolled by the events module, not here.
pub fn calendar_due(facts: &CalendarFacts, rng: &mut fastrand::Rng) -> Vec<EasterEgg> {
    let date = facts.now.date;
    let (month, day) = (date.month, date.day);
    let (hour, minute) = (facts.now.time.hour(), facts.now.time.minute());
    let holidays = [
        (EasterEgg::WorldWaterDay, month == 3 && day == 22),
        (EasterEgg::AprilFools, month == 4 && day == 1),
        (EasterEgg::Valentine, month == 2 && day == 14),
        (EasterEgg::Women8, month == 3 && day == 8),
        (EasterEgg::Women20, month == 10 && day == 20),
        (EasterEgg::ChildrenDay, month == 6 && day == 1),
        (EasterEgg::MidAutumn, seasonal::trung_thu_date(date.year) == Some(date)),
        (EasterEgg::Halloween, month == 10 && day == 31),
        (EasterEgg::TeachersDay, month == 11 && day == 20),
        (EasterEgg::Noel, month == 12 && (day == 24 || day == 25)),
        (EasterEgg::TetLixi, seasonal::tet_day(date).is_some()),
        (EasterEgg::Friday13, day == 13 && date.weekday() == Weekday::Fri),
        (EasterEgg::Birthday, facts.first_met.is_some_and(|met| met.year < date.year && met.month == month && met.day == day)),
    ];
    let clock = [(EasterEgg::Wish1111, hour == 11 && minute == 11), (EasterEgg::Seq1234, hour == 12 && minute == 34)];
    let mut due: Vec<EasterEgg> = holidays.into_iter().chain(clock).filter_map(|(egg, holds)| holds.then_some(egg)).collect();
    if rng.f32() < SHINY_DAY_CHANCE {
        due.push(EasterEgg::ShinyDay);
    }
    due
}

/// Signed turns of the path around `center` (positive = clockwise on screen).
fn turns_around(pts: &[PointF], center: PointF, scale: f32) -> f32 {
    let min_radius = CIRCLE_MIN_RADIUS_LOGICAL * scale;
    let mut prev: Option<f32> = None;
    let mut swept = 0.0;
    for p in pts.iter().filter(|p| p.dist(center) >= min_radius) {
        let angle = (p.y - center.y).atan2(p.x - center.x);
        if let Some(prev) = prev {
            swept += (angle - prev + PI).rem_euclid(TAU) - PI;
        }
        prev = Some(angle);
    }
    swept / TAU
}

#[derive(Clone, Copy)]
struct Bounds {
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
}

impl Bounds {
    fn of(pts: &[PointF]) -> Bounds {
        let init = Bounds { min_x: f32::MAX, min_y: f32::MAX, max_x: f32::MIN, max_y: f32::MIN };
        pts.iter().fold(init, |b, p| Bounds { min_x: b.min_x.min(p.x), min_y: b.min_y.min(p.y), max_x: b.max_x.max(p.x), max_y: b.max_y.max(p.y) })
    }

    fn width(&self) -> f32 {
        self.max_x - self.min_x
    }

    fn height(&self) -> f32 {
        self.max_y - self.min_y
    }
}

/// Some closed loop at the end of the path has the outline of a heart: upright, a notch between two lobes, a tip below.
fn is_heart(pts: &[PointF], scale: f32) -> bool {
    let Some(last_start) = pts.len().checked_sub(HEART_MIN_POINTS) else { return false };
    let first_start = pts.len().saturating_sub(HEART_MAX_POINTS);
    (first_start..=last_start).any(|i| loop_is_heart(&pts[i..], scale))
}

fn loop_is_heart(l: &[PointF], scale: f32) -> bool {
    let b = Bounds::of(l);
    let (w, h) = (b.width(), b.height());
    let min_edge = SHAPE_MIN_LOGICAL * scale;
    if w < min_edge || h < min_edge || !HEART_ASPECT.contains(&(w / h)) {
        return false;
    }
    let (Some(first), Some(last)) = (l.first(), l.last()) else { return false };
    if first.dist(*last) > HEART_CLOSE_FRACTION * w.max(h) {
        return false;
    }
    let length: f32 = l.windows(2).map(|s| s[0].dist(s[1])).sum();
    if !HEART_LENGTH_RATIO.contains(&(length / (w + h))) {
        return false;
    }
    let mid_x = (b.min_x + b.max_x) * 0.5;
    let (mut top, mut bottom) = (f32::MAX, f32::MIN);
    for s in l.windows(2) {
        let (a, c) = (s[0], s[1]);
        if (a.x - mid_x) * (c.x - mid_x) <= 0.0 && a.x != c.x {
            let y = a.y + (mid_x - a.x) / (c.x - a.x) * (c.y - a.y);
            top = top.min(y);
            bottom = bottom.max(y);
        }
    }
    if top > bottom || top < b.min_y + HEART_NOTCH_FRACTION * h || bottom < b.max_y - HEART_TIP_FRACTION * h || bottom - top < HEART_NOTCH_TO_TIP_FRACTION * h {
        return false;
    }
    let lobe_top = |left: bool| l.iter().filter(|p| (p.x < mid_x) == left).map(|p| p.y).fold(f32::MAX, f32::min);
    lobe_top(true) <= b.min_y + HEART_LOBE_FRACTION * h && lobe_top(false) <= b.min_y + HEART_LOBE_FRACTION * h
}

/// The path turns one way by a lobe, then the other way by a lobe, and crosses itself.
fn is_figure_eight(pts: &[PointF], scale: f32) -> bool {
    if pts.len() < EIGHT_MIN_POINTS {
        return false;
    }
    let b = Bounds::of(pts);
    let (long, short) = (b.width().max(b.height()), b.width().min(b.height()));
    if long < EIGHT_LONG_EDGE_LOGICAL * scale || short < EIGHT_SHORT_EDGE_LOGICAL * scale {
        return false;
    }
    let mut turning = vec![0.0f32];
    for s in pts.windows(3) {
        let (a, c) = (PointF::new(s[1].x - s[0].x, s[1].y - s[0].y), PointF::new(s[2].x - s[1].x, s[2].y - s[1].y));
        let last = turning.last().copied().unwrap_or(0.0);
        turning.push(last + (a.x * c.y - a.y * c.x).atan2(a.x * c.x + a.y * c.y));
    }
    let lobed = [1.0f32, -1.0].into_iter().any(|sign| {
        let signed: Vec<f32> = turning.iter().map(|t| t * sign).collect();
        let mut trough_before = Vec::with_capacity(signed.len());
        let mut lowest = f32::MAX;
        for v in &signed {
            lowest = lowest.min(*v);
            trough_before.push(lowest);
        }
        let mut trough_after = vec![0.0; signed.len()];
        lowest = f32::MAX;
        for (i, v) in signed.iter().enumerate().rev() {
            lowest = lowest.min(*v);
            trough_after[i] = lowest;
        }
        signed.iter().enumerate().any(|(i, v)| v - trough_before[i] >= EIGHT_LOBE_TURN && v - trough_after[i] >= EIGHT_LOBE_TURN)
    });
    lobed && self_crossing(pts)
}

fn self_crossing(pts: &[PointF]) -> bool {
    let side = |a: PointF, b: PointF, c: PointF| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let segments = pts.len().saturating_sub(1);
    (0..segments).any(|i| {
        (i + 2..segments).any(|j| {
            let (a, b, c, d) = (pts[i], pts[i + 1], pts[j], pts[j + 1]);
            side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_names_round_trip_and_are_unique() {
        for (i, e) in EasterEgg::ALL.into_iter().enumerate() {
            assert_eq!(EasterEgg::parse(e.as_str()), Some(e));
            assert!(EasterEgg::ALL[i + 1..].iter().all(|o| o.as_str() != e.as_str()));
            assert!(!e.hint_vi().is_empty());
            assert!(e.scene_id().starts_with("egg_"));
        }
    }

    const BODY: RectF = RectF::new(110.0, 180.0, 190.0, 240.0);

    /// Feeds one point per 33 ms and returns every egg found.
    fn trace(points: impl Iterator<Item = (f32, f32)>, scale: f32) -> Vec<EasterEgg> {
        let mut easter = Easter::new();
        points.enumerate().flat_map(|(k, (x, y))| easter.observe_cursor(PointF::new(x, y), k as u64 * 33, BODY, scale)).collect()
    }

    fn angles(from: f32, to: f32, step: f32) -> impl Iterator<Item = f32> {
        let n = ((to - from) / step).ceil() as usize;
        (0..=n).map(move |k| from + k as f32 * step)
    }

    fn heart(size: f32, from: f32) -> impl Iterator<Item = (f32, f32)> {
        let c = BODY.center();
        angles(from, from + std::f32::consts::TAU, 0.03).map(move |t| {
            let x = 16.0 * t.sin().powi(3);
            let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            (c.x + x * size, c.y - y * size)
        })
    }

    fn circle(radius: f32, turns: f32, dir: f32) -> impl Iterator<Item = (f32, f32)> {
        let c = BODY.center();
        angles(0.0, turns * std::f32::consts::TAU, 0.1).map(move |a| (c.x + radius * (dir * a).cos(), c.y + radius * (dir * a).sin()))
    }

    fn eight(width: f32, passes: f32) -> impl Iterator<Item = (f32, f32)> {
        let c = BODY.center();
        angles(0.0, passes * std::f32::consts::TAU, 0.05).map(move |t| {
            let d = 1.0 + t.sin().powi(2);
            (c.x + width * t.cos() / d, c.y + width * t.sin() * t.cos() / d)
        })
    }

    #[test]
    fn a_drawn_heart_is_found_from_any_start_and_a_circle_is_not_a_heart() {
        assert_eq!(trace(heart(4.0, std::f32::consts::PI), 1.0), vec![EasterEgg::HeartDrawn]);
        assert_eq!(trace(heart(4.0, 0.0), 1.0), vec![EasterEgg::HeartDrawn]);
        assert_eq!(trace(heart(8.0, 1.0), 2.0), vec![EasterEgg::HeartDrawn], "same drawing at 200% scale");
        assert!(trace(heart(0.8, 0.0), 1.0).is_empty(), "a tiny wiggle-sized heart");
        assert!(trace(circle(60.0, 1.0, 1.0), 1.0).is_empty(), "one lap is a circle, not a heart");
        let squiggle = (0..120).map(|k| (150.0 + (k as f32 * 0.7).sin() * 60.0, 210.0 + (k as f32 * 1.3).cos() * 3.0));
        assert!(trace(squiggle, 1.0).is_empty());
    }

    #[test]
    fn circling_many_times_finds_circle_around_but_one_lap_does_not() {
        assert_eq!(trace(circle(120.0, 3.5, 1.0), 1.0), vec![EasterEgg::CircleAround]);
        assert_eq!(trace(circle(120.0, 3.5, -1.0), 1.0), vec![EasterEgg::CircleAround]);
        assert!(trace(circle(120.0, 2.0, 1.0), 1.0).is_empty());
        assert!(trace(circle(400.0, 4.0, 1.0), 1.0).is_empty(), "beyond the orbit radius");
        let mut slow = Easter::new();
        let found: Vec<_> = circle(120.0, 3.5, 1.0).enumerate().flat_map(|(k, (x, y))| slow.observe_cursor(PointF::new(x, y), k as u64 * 400, BODY, 1.0)).collect();
        assert!(found.is_empty(), "laps older than the path window are forgotten");
    }

    #[test]
    fn a_figure_eight_is_found_and_neither_a_circle_nor_a_wiggle_is() {
        assert_eq!(trace(eight(90.0, 1.5), 1.0), vec![EasterEgg::FigureEight]);
        assert!(trace(eight(10.0, 3.0), 1.0).is_empty(), "too small");
        assert!(trace(circle(80.0, 2.0, 1.0), 1.0).is_empty());
        let zigzag = (0..80).map(|k| (150.0 + if k % 2 == 0 { -40.0 } else { 40.0 }, 210.0 + k as f32 * 2.0));
        assert!(trace(zigzag, 1.0).is_empty(), "turns back and forth without lobes");
    }

    #[test]
    fn a_ten_second_rest_on_the_body_is_found_once_and_a_move_restarts_it() {
        let at = |x: f32| PointF::new(x, 210.0);
        let mut easter = Easter::new();
        let found: Vec<_> = (0..140u64).flat_map(|k| easter.observe_cursor(at(150.0 + (k % 2) as f32), k * 100, BODY, 1.0)).collect();
        assert_eq!(found, vec![EasterEgg::StillTen]);

        let mut easter = Easter::new();
        let found: Vec<_> = (0..140u64).flat_map(|k| easter.observe_cursor(at(130.0 + (k % 8) as f32 * 4.0), k * 100, BODY, 1.0)).collect();
        assert!(found.is_empty(), "a moving cursor never rests");
        let found: Vec<_> = (0..140u64).flat_map(|k| easter.observe_cursor(PointF::new(400.0, 400.0), 20_000 + k * 100, BODY, 1.0)).collect();
        assert!(found.is_empty(), "off the body");
    }

    #[test]
    fn two_throws_within_three_seconds_are_a_double_throw_once() {
        let thrown = Gesture::Release { vel: PointF::new(900.0, 0.0), thrown: true };
        let dropped = Gesture::Release { vel: PointF::default(), thrown: false };
        let mut easter = Easter::new();
        assert!(easter.on_gesture(&thrown, 1_000).is_empty());
        assert!(easter.on_gesture(&dropped, 1_500).is_empty());
        assert_eq!(easter.on_gesture(&thrown, 3_900), vec![EasterEgg::DoubleThrow]);
        assert!(easter.on_gesture(&thrown, 4_100).is_empty(), "the pair is spent");
        assert!(easter.on_gesture(&thrown, 7_500).is_empty(), "past the window it only starts a new pair");
        assert_eq!(easter.on_gesture(&thrown, 8_000), vec![EasterEgg::DoubleThrow]);
        assert!(easter.on_gesture(&Gesture::Poke { streak: 1 }, 8_100).is_empty());
    }

    #[test]
    fn landing_on_the_trash_or_the_pot_is_found() {
        let (trash, pot) = (RectF::new(0.0, 0.0, 50.0, 50.0), RectF::new(100.0, 0.0, 150.0, 50.0));
        let mut easter = Easter::new();
        assert_eq!(easter.on_landed(PointF::new(10.0, 10.0), Some(trash), Some(pot)), Some(EasterEgg::TrashThrow));
        assert_eq!(easter.on_landed(PointF::new(110.0, 10.0), Some(trash), Some(pot)), Some(EasterEgg::DropOnPot));
        assert_eq!(easter.on_landed(PointF::new(75.0, 10.0), Some(trash), Some(pot)), None);
        assert_eq!(easter.on_landed(PointF::new(10.0, 10.0), None, None), None);
    }

    #[test]
    fn lifetime_counts_reach_their_eggs() {
        assert!(counted(99, 49, 99).is_empty());
        assert_eq!(counted(100, 49, 99), vec![EasterEgg::Poke100]);
        assert_eq!(counted(0, 50, 100), vec![EasterEgg::Wheel50, EasterEgg::Cup100]);
        assert_eq!(counted(0, 0, 1_000), vec![EasterEgg::Cup100, EasterEgg::Cup500, EasterEgg::Cup1000]);
    }

    fn due(y: i32, m: u8, d: u8, h: u16, min: u16, first_met: Option<Date>) -> Vec<EasterEgg> {
        let now = LocalDateTime::new(Date::new(y, m, d).unwrap(), crate::time::TimeOfDay::hm(h, min), 0);
        calendar_due(&CalendarFacts { now, first_met }, &mut fastrand::Rng::with_seed(3)).into_iter().filter(|e| *e != EasterEgg::ShinyDay).collect()
    }

    #[test]
    fn calendar_eggs_hold_on_their_dates() {
        assert_eq!(due(2027, 3, 22, 9, 0, None), vec![EasterEgg::WorldWaterDay]);
        assert_eq!(due(2027, 4, 1, 9, 0, None), vec![EasterEgg::AprilFools]);
        assert_eq!(due(2027, 2, 14, 9, 0, None), vec![EasterEgg::Valentine]);
        assert_eq!(due(2027, 3, 8, 9, 0, None), vec![EasterEgg::Women8]);
        assert_eq!(due(2027, 10, 20, 9, 0, None), vec![EasterEgg::Women20]);
        assert_eq!(due(2027, 6, 1, 9, 0, None), vec![EasterEgg::ChildrenDay]);
        assert_eq!(due(2027, 10, 31, 9, 0, None), vec![EasterEgg::Halloween]);
        assert_eq!(due(2027, 11, 20, 9, 0, None), vec![EasterEgg::TeachersDay]);
        assert_eq!(due(2027, 12, 24, 9, 0, None), vec![EasterEgg::Noel]);
        assert_eq!(due(2027, 12, 25, 9, 0, None), vec![EasterEgg::Noel]);
        assert!(due(2027, 12, 26, 9, 0, None).is_empty());
        assert!(due(2027, 5, 5, 9, 0, None).is_empty());
    }

    #[test]
    fn mid_autumn_follows_the_lunar_table() {
        assert_eq!(due(2025, 10, 6, 9, 0, None), vec![EasterEgg::MidAutumn]);
        assert_eq!(due(2026, 9, 25, 9, 0, None), vec![EasterEgg::MidAutumn]);
        assert_eq!(due(2027, 9, 15, 9, 0, None), vec![EasterEgg::MidAutumn]);
        assert!(due(2027, 9, 14, 9, 0, None).is_empty());
        assert!(due(2027, 9, 16, 9, 0, None).is_empty());
        assert!(due(2060, 9, 15, 9, 0, None).is_empty(), "outside the table");
    }

    #[test]
    fn tet_days_one_to_three_and_friday_the_thirteenth() {
        for day in [6, 7, 8] {
            assert_eq!(due(2027, 2, day, 9, 0, None), vec![EasterEgg::TetLixi], "Tết 2027 is 6/2");
        }
        assert!(due(2027, 2, 5, 9, 0, None).is_empty());
        assert!(due(2027, 2, 9, 9, 0, None).is_empty());
        assert_eq!(due(2026, 2, 13, 9, 0, None), vec![EasterEgg::Friday13]);
        assert!(due(2026, 4, 13, 9, 0, None).is_empty(), "a Monday");
    }

    #[test]
    fn birthday_clock_and_priority() {
        let met = Date::new(2026, 5, 3);
        assert_eq!(due(2027, 5, 3, 9, 0, met), vec![EasterEgg::Birthday]);
        assert!(due(2026, 5, 3, 9, 0, met).is_empty(), "the day itself is not a birthday");
        assert!(due(2027, 5, 3, 9, 0, None).is_empty());
        assert_eq!(due(2027, 5, 5, 11, 11, None), vec![EasterEgg::Wish1111]);
        assert_eq!(due(2027, 5, 5, 12, 34, None), vec![EasterEgg::Seq1234]);
        assert!(due(2027, 5, 5, 11, 12, None).is_empty());
        assert_eq!(due(2027, 10, 31, 11, 11, None), vec![EasterEgg::Halloween, EasterEgg::Wish1111], "holiday before clock");
    }

    #[test]
    fn the_shiny_roll_is_rare_and_seeded() {
        let facts = CalendarFacts { now: LocalDateTime::new(Date::new(2027, 5, 5).unwrap(), crate::time::TimeOfDay::hm(9, 0), 0), first_met: None };
        let roll = |seed: u64| (0..3_000).filter(|_| calendar_due(&facts, &mut fastrand::Rng::with_seed(seed)).contains(&EasterEgg::ShinyDay)).count();
        assert!(roll(1) == 0 || roll(1) == 3_000, "same seed, same answer");
        let mut rng = fastrand::Rng::with_seed(9);
        let hits = (0..30_000).filter(|_| calendar_due(&facts, &mut rng).contains(&EasterEgg::ShinyDay)).count();
        assert!((40..=200).contains(&hits), "about 1 in 300: {hits}");
    }
}
