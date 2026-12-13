//! Product tuning numbers (single source of truth). Rationale: docs/arch/architecture.md § Tuning constants.

use crate::character::accessory::AccessoryKind;
use crate::time::TimeOfDay;

// Timers and frames.
pub const ANIM_INTERVAL_MS: u32 = 33;
pub const TICK_INTERVAL_MS: u32 = 30_000;
pub const FRAME_DT_MAX_S: f32 = 0.1;

// Character art.
pub const GIOT_LOGICAL_HEIGHT: f32 = 140.0;
pub const PLUMPNESS_MIN: f32 = 0.8;
pub const BLINK_MIN_MS: u64 = 2_000;
pub const BLINK_MAX_MS: u64 = 5_000;
pub const BLINK_DURATION_MS: u64 = 160;
/// How long an event reaction outranks mood in expression resolution.
pub const REACTION_HOLD_MS: u64 = 2_500;

// Bubble.
pub const BUBBLE_MAX_CHARS: usize = 60;
pub const BUBBLE_MAX_CHOICES: usize = 3;
pub const BUTTON_LABEL_MAX_CHARS: usize = 20;

/// Dissolve level a melting Cục Đá reaches: the melt overlay ends here and the exit starts here.
pub const MELT_DISSOLVE: f32 = 0.8;
pub const BUBBLE_FONT_LOGICAL_PX: f32 = 15.0;
pub const BUBBLE_MAX_WIDTH_LOGICAL: f32 = 240.0;
pub const TYPEWRITER_CHARS_PER_S: f32 = 30.0;
/// Bubbles without buttons stay this long after the text is fully typed.
pub const BUBBLE_READ_MS_PER_CHAR: u64 = 60;
pub const BUBBLE_READ_MIN_MS: u64 = 2_000;

// Emotion.
pub const JOY_BASE: f32 = 60.0;
pub const JOY_MIN: f32 = 0.0;
pub const JOY_MAX: f32 = 100.0;
/// Fraction of the distance to `JOY_BASE` recovered per minute.
pub const JOY_DRIFT_PER_MIN: f32 = 0.02;
pub const JOY_DRINK: f32 = 25.0;
pub const JOY_PET: f32 = 4.0;
pub const JOY_PET_MAX_PER_SHOW: u8 = 5;
pub const JOY_IGNORED: f32 = -15.0;
pub const JOY_ROUGH: f32 = -5.0;
pub const SULK_MINUTES: i64 = 45;
pub const ENERGY_BOOST_MINUTES: i64 = 20;
pub const LOW_ENERGY_START: TimeOfDay = TimeOfDay::hm(13, 30);
pub const LOW_ENERGY_END: TimeOfDay = TimeOfDay::hm(15, 0);
/// Joy at or above this reads as happy, below `JOY_SAD` as sad.
pub const JOY_HAPPY: f32 = 70.0;
pub const JOY_SAD: f32 = 35.0;
/// Joy at or above this turns the happy face into `Elated`.
pub const JOY_ELATED: f32 = 85.0;
/// Energy below this reads as sleepy.
pub const ENERGY_SLEEPY: f32 = 0.4;
/// Energy inside `LOW_ENERGY_START..LOW_ENERGY_END`, below `ENERGY_SLEEPY` so the post-lunch slump reads as sleepy.
pub const ENERGY_LOW: f32 = 0.25;
/// Extra energy right after a drink; fades linearly to 0 over `ENERGY_BOOST_MINUTES`.
pub const ENERGY_BOOST: f32 = 0.5;
/// Energy by time of day (minute of day, energy) outside the low window, linearly interpolated; stays >= `ENERGY_SLEEPY` from 06:30 to 21:00.
pub const ENERGY_CURVE: [(u16, f32); 7] = [
    (TimeOfDay::hm(0, 0).0, 0.2),
    (TimeOfDay::hm(6, 0).0, 0.2),
    (TimeOfDay::hm(8, 0).0, 1.0),
    (TimeOfDay::hm(12, 0).0, 0.8),
    (TimeOfDay::hm(17, 30).0, 0.6),
    (TimeOfDay::hm(21, 0).0, 0.4),
    (TimeOfDay::hm(24, 0).0, 0.2),
];
/// Plumpness below this reads as dry (withered expression, Mood::Dry).
pub const PLUMPNESS_DRY: f32 = 0.88;

// Relationship. Calibration in architecture.md § Tuning constants.
pub const LEVEL_THRESHOLDS: [u32; 4] = [0, 55, 190, 650];
pub const AFFECTION_CUP: u32 = 1;
pub const AFFECTION_GOAL_DAY: u32 = 5;
pub const AFFECTION_PET: u32 = 1;
pub const AFFECTION_PET_DAILY_CAP: u32 = 2;
pub const AFFECTION_HIDE_WIN: u32 = 2;
pub const ABSENT_WORKDAYS_MIN: u32 = 3;
pub const CROWN_DEADLINE: TimeOfDay = TimeOfDay::hm(15, 0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anniversary {
    pub days: u32,
    pub affection_bonus: u32,
    pub gift: AccessoryKind,
    /// Played once chapter `MAY_ME_FIRST_CHAPTER` is told: Mây Mẹ floats down with the gift.
    pub scene: &'static str,
    /// Played before it: Giọt celebrates alone, because Mây Mẹ has not been introduced yet.
    pub solo_scene: &'static str,
}

/// The story chapter that introduces Mây Mẹ; she never appears in normal play before it is told.
pub const MAY_ME_FIRST_CHAPTER: u8 = 3;

impl Anniversary {
    pub fn scene_for(&self, may_me_introduced: bool) -> &'static str {
        if may_me_introduced {
            self.scene
        } else {
            self.solo_scene
        }
    }
}

pub const ANNIVERSARIES: [Anniversary; 4] = [
    Anniversary { days: 7, affection_bonus: 10, gift: AccessoryKind::Bow, scene: "anniversary_7", solo_scene: "anniversary_7_solo" },
    Anniversary { days: 30, affection_bonus: 20, gift: AccessoryKind::Flower, scene: "anniversary_30", solo_scene: "anniversary_30_solo" },
    Anniversary { days: 100, affection_bonus: 30, gift: AccessoryKind::LeafHat, scene: "anniversary_100", solo_scene: "anniversary_100_solo" },
    Anniversary { days: 365, affection_bonus: 50, gift: AccessoryKind::Rainbow, scene: "anniversary_365", solo_scene: "anniversary_365_solo" },
];

// Interaction (distances in logical px, scaled at use).
pub const DRAG_START_LOGICAL: f32 = 6.0;
pub const PET_DIRECTION_CHANGES: u32 = 3;
pub const PET_TOO_LONG_MS: u64 = 6_000;
pub const POKE_SULK_STREAK: u32 = 5;
pub const POKE_SPLIT_STREAK: u32 = 10;
pub const POKE_SPLIT_WINDOW_MS: u64 = 3_000;
/// How long the split easter egg plays: three drops spread, run laps and merge back.
pub const POKE_SPLIT_PLAY_MS: u64 = 2_000;
/// A gap longer than this between pokes resets the streak.
pub const POKE_STREAK_GAP_MS: u64 = 1_500;
pub const THROW_MIN_SPEED_LOGICAL: f32 = 1_100.0;
pub const SHAKE_REVERSALS: u32 = 4;
pub const SHAKE_WINDOW_MS: u64 = 1_000;
/// Fall height above which a landing becomes a puddle ("...tui ổn").
pub const HIGH_DROP_LOGICAL: f32 = 420.0;
pub const HIGH_FIVE_WINDOW_MS: u64 = 5_000;
pub const HIGH_FIVE_HUG_MS: u64 = 1_000;
pub const SHY_MAX_RETREATS: u8 = 3;
pub const SHY_CURSOR_NEAR_LOGICAL: f32 = 110.0;
/// Window-top room needed above a platform, in multiples of the actor height.
pub const PLATFORM_HEADROOM: f32 = 1.1;
/// Platform acceleration (logical px/s²) that flings Giọt off a moving window.
pub const RIDE_FLING_ACCEL_LOGICAL: f32 = 9_000.0;
/// Standing on a window top, one cycle: walk out, sit swinging, walk back, then rest (sitting, or lying on the belly looking down).
pub const TOP_WALK_S: f32 = 1.2;
pub const TOP_SIT_S: f32 = 1.4;
pub const TOP_REST_S: f32 = 2.2;
pub const TOP_CYCLE_S: f32 = 2.0 * TOP_WALK_S + TOP_SIT_S + TOP_REST_S;
/// Each cycle's walking speed is drawn between `TOP_WALK_SPEED_MIN_SHARE` and 1 times this.
pub const TOP_WALK_SPEED_LOGICAL: f32 = 70.0;
pub const TOP_WALK_SPEED_MIN_SHARE: f32 = 0.6;
/// Chance that a cycle's rest is spent lying down.
pub const TOP_LIE_CHANCE: f32 = 0.5;
pub const TOP_STEP_PERIOD_S: f32 = 0.5;
pub const TOP_SWING_PERIOD_S: f32 = 1.2;

// Shows.
pub const SUMMON_IDLE_HIDE_MS: u64 = 15_000;
pub const GARDEN_WATER_SHOW_MS: u64 = 3_000;
/// Seconds the plant takes to grow into this cup's new size once the watering sparkle starts.
pub const GARDEN_GROWTH_EASE_S: f32 = 1.0;
pub const AMBIENT_MAX_MS: u64 = 8_000;
pub const AMBIENT_PER_DAY_MIN: u8 = 1;
pub const AMBIENT_PER_DAY_MAX: u8 = 2;
pub const AMBIENT_REMIND_GAP_MIN: i64 = 15;
pub const HIDE_SEEK_TIMEOUT_MS: u64 = 30_000;
pub const HIDE_SEEK_PER_DAY: u8 = 1;
pub const DOZE_START: TimeOfDay = TimeOfDay::hm(13, 30);
pub const DOZE_END: TimeOfDay = TimeOfDay::hm(15, 0);
pub const RETURN_GREET_DELAY_MIN_S: u32 = 60;
pub const RETURN_GREET_DELAY_MAX_S: u32 = 120;
pub const TRA_SUA_MIN_DAYS_APART: i64 = 7;
pub const CUC_DA_MIN_DAYS_APART: i64 = 7;
pub const CUC_DA_MONTHS: [u8; 3] = [6, 7, 8];
/// Per-reminder chances once the feature is unlocked and its rate limit allows it.
pub const CAST_CHANCE: f32 = 0.25;
pub const QUIZ_CHANCE: f32 = 0.12;
pub const RECALL_CHANCE: f32 = 0.2;
pub const THIRD_BUTTON_CHANCE: f32 = 0.15;
/// From level 2: chance that a reminder answered with drink/later ends with a `HighFiveOffer` before Giọt leaves.
pub const HIGH_FIVE_CHANCE: f32 = 0.1;
pub const TEAM_LINE_CHANCE: f32 = 0.2;
/// With `app_reactions` on and a known app category, chance the reminder opens with an `app_react` line.
pub const APP_REACT_CHANCE: f32 = 0.5;
pub const QUIZ_PER_DAY: u8 = 1;

// Day structure for TimeSlot.
pub const AFTER_LUNCH_SPAN_MIN: u16 = 60;
pub const END_OF_DAY_SPAN_MIN: u16 = 45;

// Garden.
pub const STAGE_THRESHOLDS: [u32; 7] = [0, 8, 30, 70, 110, 150, 190];
pub const DROOP_FRESHNESS: f32 = 0.4;
pub const FRESHNESS_PER_CUP: f32 = 0.2;

// Seasons. Tết week = [Tết - BEFORE, Tết + AFTER] inclusive.
pub const TET_WEEK_DAYS_BEFORE: i64 = 3;
pub const TET_WEEK_DAYS_AFTER: i64 = 3;
pub const NOEL_FIRST_DAY: u8 = 20;
pub const NOEL_LAST_DAY: u8 = 26;
pub const SUMMER_MONTHS: [u8; 3] = [6, 7, 8];

// LAN.
pub const LAN_SEND_INTERVAL_S: u64 = 60;
pub const LAN_NEIGHBOR_TTL_S: u64 = 180;
pub const LAN_MAX_NEIGHBORS: usize = 50;
pub const LAN_MAX_PACKET_BYTES: usize = 512;
/// Packets from one source closer together than this are dropped.
pub const LAN_MIN_GAP_PER_SOURCE_S: u64 = 20;
pub const NICK_MAX_CHARS: usize = 20;
pub const ROOM_MAX_CHARS: usize = 32;
pub const VISITS_PER_DAY: u8 = 2;
/// "Nãy {nick} cũng vừa uống đó" only for drinks seen within this window.
pub const TEAM_NUDGE_WINDOW_S: u64 = 600;

// Files.
pub const LOG_MAX_BYTES: u64 = 256 * 1024;
pub const HISTORY_DAYS: usize = 30;
