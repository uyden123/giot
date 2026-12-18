//! Product tuning numbers (single source of truth). Rationale: docs/arch/architecture.md § Tuning constants.

use crate::character::accessory::AccessoryKind;
use crate::time::TimeOfDay;

// Timers and frames.
pub const FPS_MIN: u32 = 30;
pub const FPS_MAX: u32 = 100;
pub const FPS_DEFAULT: u32 = 60;
/// `SetTimer` cannot go below this (USER_TIMER_MINIMUM), which is why 100 fps is the ceiling.
pub const ANIM_INTERVAL_FLOOR_MS: u32 = 10;
pub const TICK_INTERVAL_MS: u32 = 30_000;
/// How often the open LAN socket is drained between Ticks (0.3.3): a tease, a visit or an invitation shows within this.
pub const LAN_POLL_MS: u32 = 2_000;
pub const FRAME_DT_MAX_S: f32 = 0.1;

/// Period of the Anim timer for `[behavior] fps`: `1000 / fps` rounded down, never below `ANIM_INTERVAL_FLOOR_MS`.
pub fn anim_interval_ms(fps: u32) -> u32 {
    (1000 / fps.clamp(FPS_MIN, FPS_MAX)).max(ANIM_INTERVAL_FLOOR_MS)
}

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
/// A new bubble grows out of its tail over this long.
pub const BUBBLE_POP_MS: u64 = 220;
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
/// Every random event (`events::EventKind`) ends within this.
pub const EVENT_MAX_MS: u64 = 10_000;
pub const AMBIENT_PER_DAY_DEFAULT: u8 = 3;
pub const AMBIENT_PER_DAY_MAX: u8 = 8;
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

// Alive (alive.rs): feel values shared with the tests that pin motion across frame rates.
/// Time constant of the smoothed expression, seconds (~150 ms to settle).
pub const EXPRESSION_BLEND_TAU_S: f32 = 0.05;
/// An idle fidget starts after a random wait in this range while Giọt waits in Talk.
pub const FIDGET_MIN_GAP_S: f32 = 3.0;
pub const FIDGET_MAX_GAP_S: f32 = 7.0;
/// Cursor closer than this (logical px) tilts the head toward it.
pub const HEAD_TILT_NEAR_LOGICAL: f32 = 260.0;
/// Cursor speed (logical px/s) that startles Giọt when it darts past within `HEAD_TILT_NEAR_LOGICAL`.
pub const STARTLE_CURSOR_SPEED_LOGICAL: f32 = 2_400.0;
/// Body speed (logical px/s) above which the droplet trail is emitted.
pub const TRAIL_MIN_SPEED_LOGICAL: f32 = 420.0;

// Gestures (interaction.rs). Distances in logical px.
/// The second click of a double click must land within this distance of the first.
pub const DOUBLE_CLICK_SLOP_LOGICAL: f32 = 12.0;
/// Used when the system double-click time is unknown (`FrameInput::double_click_ms == 0`).
pub const DOUBLE_CLICK_MS_FALLBACK: u32 = 500;
/// Tickle: this many small direction reversals on the body within the window.
pub const TICKLE_REVERSALS: u32 = 8;
pub const TICKLE_WINDOW_MS: u64 = 1_500;
pub const TICKLE_MAX_SWING_LOGICAL: f32 = 26.0;
/// Cursor resting on Giọt without moving (within `LINGER_SLOP_LOGICAL`) this long reads as lingering (shy blush).
pub const LINGER_MS: u64 = 3_000;
pub const LINGER_SLOP_LOGICAL: f32 = 3.0;
/// Cursor circling Giọt (outside the body, inside this radius) this many full turns.
pub const ORBIT_TURNS: f32 = 1.5;
pub const ORBIT_RADIUS_LOGICAL: f32 = 260.0;
/// Wheel notches in one burst (gap below `WHEEL_BURST_GAP_MS`) that pop the balloon.
pub const WHEEL_POP_NOTCHES: i32 = 8;
pub const WHEEL_BURST_GAP_MS: u64 = 700;

/// Upward speed (logical px/s) a click gives Giọt in the air after a throw (keepy-uppy).
pub const KEEPY_BOUNCE_SPEED_LOGICAL: f32 = 900.0;
/// A wheel puff fades back to normal after this long without a notch.
pub const PUFF_RELAX_S: f32 = 2.5;
/// Seconds a forced gesture pose (spin, backflip, giggle, dizzy follow) plays.
pub const GESTURE_POSE_S: f32 = 1.2;

// Easter eggs (easter.rs).
pub const EGG_STILL_MS: u64 = 10_000;
pub const EGG_WHEEL_TOTAL: u32 = 50;
pub const EGG_POKE_TOTAL: u32 = 100;
/// Two throws closer together than this are a double throw.
pub const EGG_DOUBLE_THROW_MS: u64 = 3_000;
/// Rare rolls, per day: shiny golden Giọt about 1 in 300 days, a shooting star about 1 in 40 ambient moments.
pub const SHINY_DAY_CHANCE: f32 = 1.0 / 300.0;
pub const SHOOTING_STAR_CHANCE: f32 = 1.0 / 40.0;
/// The user's cup counts that are eggs.
pub const EGG_CUP_MILESTONES: [u64; 3] = [100, 500, 1000];

// Minigames.
/// An event that says nothing itself voices its own `event_say` line with this chance, near its end.
pub const EVENT_SAY_CHANCE: f32 = 0.5;
/// Cheer and miss lines of a game are at least this far apart (a bubble per point would be noise).
pub const GAME_LINE_GAP_MS: u64 = 3_500;
/// One game lasts this long at most (the session ends it); each game's own length is 20-60 s.
pub const GAME_MAX_MS: u64 = 75_000;
pub const AFFECTION_GAME: u32 = 1;
/// Affection a day's games can add in total.
pub const AFFECTION_GAME_DAILY_CAP: u32 = 3;
pub const GAME_INVITE_MIN_LEVEL: u8 = 2;
/// A game invite replaces an ambient slot with this chance, at most once a day, from `GAME_INVITE_MIN_LEVEL`.
pub const GAME_INVITE_CHANCE: f32 = 0.2;
pub const GAME_INVITE_PER_DAY: u8 = 1;
/// Largest play-area edge in logical px (never full screen).
pub const GAME_AREA_MAX_LOGICAL: f32 = 520.0;

// Garden.
pub const GARDEN_SCALE_MIN: f32 = 0.8;
pub const GARDEN_SCALE_MAX: f32 = 2.5;
pub const GARDEN_SCALE_DEFAULT: f32 = 1.6;
/// Chance per harvested plant of a golden fruit (about 1 in 40 life cycles).
pub const GOLDEN_FRUIT_CHANCE: f32 = 1.0 / 40.0;
/// Chance per flowering plant of rainbow flowers.
pub const RAINBOW_BLOOM_CHANCE: f32 = 1.0 / 25.0;
/// Chance at a harvest that the next sowing is a secret plant whose rule holds.
pub const SECRET_PLANT_CHANCE: f32 = 0.125;
/// Cups (growth points) at which a plant reaches each `GardenStage`: about 65 cups, eight work days at the default goal, from seed to fruit (0.3.1; was 190).
pub const STAGE_THRESHOLDS: [u32; 7] = [0, 3, 10, 22, 36, 50, 65];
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

// Frame pacing and smooth motion (smooth.rs).
/// Frame rate while only the companion layer (pet mode, Pomodoro focus) is on screen.
pub const COMPANION_FPS: u32 = 15;
/// Layer rects snap outward to this grid (physical px), so a moving actor does not resize or re-anchor its window every frame.
pub const LAYER_GRID_PX: i32 = 32;
/// A layer rect that could shrink waits this long before it does (hysteresis against grow-shrink flicker).
pub const LAYER_SHRINK_DELAY_S: f32 = 0.75;
/// Time constant of the smoothed frame `dt` that motion integrates with.
pub const DT_SMOOTH_TAU_S: f32 = 0.25;

// Quests, stickers, wardrobe, house (docs/arch/architecture.md § Progress).
pub const QUESTS_PER_DAY: usize = 3;
pub const QUEST_POOL_MIN: usize = 60;
pub const STICKER_SETS: usize = 10;
pub const STICKERS_PER_SET: usize = 8;
pub const STICKER_COUNT: usize = STICKER_SETS * STICKERS_PER_SET;
/// A completed daily quest pastes one sticker; completing all three on a day adds a bonus sticker.
pub const STICKERS_PER_QUEST: u8 = 1;
pub const WEEKLY_QUEST_FIRST_WEEKDAY_INDEX: u8 = 0;
pub const WARDROBE_OUTFITS_MAX: usize = 6;
pub const WARDROBE_ITEMS_MIN: usize = 40;
pub const HOUSE_DECOR_MIN: usize = 54;
pub const HOUSE_DECOR_MAX: usize = 96;
/// Decorations that can stand in the house at once.
pub const HOUSE_PLACED_MAX: usize = 10;
/// Giọt waves from the house window or sleeps inside at most this many times a day, only while the pot is shown.
pub const HOUSE_OCCUPANT_PER_DAY: u8 = 3;

// Diary.
/// The weekly card is due from this hour on Friday (or at the first appearance after).
pub const DIARY_FROM_HOUR: u16 = 15;
pub const DIARY_MIN_WORK_DAYS: u32 = 2;

// Performances.
pub const PERFORM_MIN_GAP_MIN: i64 = 90;
pub const PERFORM_AMBIENT_CHANCE: f32 = 0.15;
pub const PERFORM_MAX_MS: u64 = 12_000;

// Pomodoro defaults (config sanitizes against the ranges).
pub const POMO_FOCUS_MIN: u32 = 25;
pub const POMO_SHORT_MIN: u32 = 5;
pub const POMO_LONG_MIN: u32 = 15;
pub const POMO_ROUNDS_LONG: u32 = 4;

// Machine state (machine.rs).
pub const MACHINE_BATTERY_LOW_PERCENT: u8 = 20;
pub const MACHINE_UPTIME_LONG_HOURS: u32 = 72;
pub const MACHINE_MONITORS_MANY: u8 = 3;
pub const MACHINE_EARLY_BEFORE: TimeOfDay = TimeOfDay::hm(6, 30);
/// Past the shift end by this many minutes counts as working late.
pub const MACHINE_LATE_AFTER_END_MIN: u32 = 30;
/// One machine remark at most this often, and each event kind at most once a day.
pub const MACHINE_GAP_MIN: i64 = 120;

// Facts.
pub const FACT_TOPIC_COUNT: usize = 23;
pub const FACTS_PER_DAY_DEFAULT: u32 = 3;
pub const FACTS_PER_DAY_MAX: u32 = 12;
/// Each "Hay quá!" adds this much weight to its topic when the next fact is drawn.
pub const FACT_LIKE_WEIGHT: u32 = 2;
pub const FACT_LIKE_CAP: u32 = 12;

// Pet mode (petmode.rs).
pub const PET_FPS_DEFAULT: u32 = 15;
pub const PET_FPS_MIN: u32 = 5;
pub const PET_FPS_MAX: u32 = 30;
pub const PET_SIZE_DEFAULT: f32 = 0.5;

// LAN diagnostics (lan_diag.rs, § LAN diagnostics).
/// Adapters read again every Tick; at most this many are used.
pub const LAN_ADAPTERS_MAX: usize = 8;
pub const LAN_PEERS_MAX: usize = 8;
/// Silence notice in the log after this long with at least `LAN_SILENT_MIN_SENT` sends and no foreign datagram.
pub const LAN_SILENT_NOTICE_S: u64 = 600;
pub const LAN_SILENT_MIN_SENT: u32 = 10;
/// A definite blocker plus this long without a foreign datagram earns the one balloon.
pub const LAN_BLOCKER_BALLOON_S: u64 = 300;
pub const LAN_RECENT_REJECTS: usize = 8;

// The ten 0.2.0 gestures (interaction.rs), logical px and ms.
pub const HOLD_MS: u64 = 900;
pub const FLICK_MIN_SPEED_LOGICAL: f32 = 1500.0;
pub const CUP_LINGER_MS: u64 = 1_500;
pub const SLOW_STROKE_MAX_SPEED_LOGICAL: f32 = 260.0;
pub const SLOW_STROKE_REVERSALS: u32 = 5;
pub const RIGHT_HOLD_MS: u64 = 700;
pub const DRAG_CIRCLE_TURNS: f32 = 1.0;
pub const VSHAKE_REVERSALS: u32 = 4;
pub const HEAD_REST_MS: u64 = 2_500;

// Rewards economy (economy.rs, shop.rs).
pub const SHOP_DAILY_SLOTS: usize = 6;
