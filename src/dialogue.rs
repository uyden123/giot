//! Dialogue data (`assets/dialogue.toml`, embedded) and pure line selection.
//! Closed vocabularies (`Ctx`, `Mood`, `TimeSlot`, `Feeling`, `AppCategory`, `Season`, speakers) fail parsing on typos.
//! The `Ctx` tables (speakers, allowed placeholders, minimum level) are specified in architecture.md § Data schemas.
//! `line_id`, `placeholders`, `check_text`, `validate_lines` and `Dialogue::parse/embedded` are what the content tests (tests/content_*.rs) validate with.

use crate::character::CharacterId;
use crate::config::ScheduleConfig;
use crate::emotion::Mood;
use crate::events::EventKind;
use crate::garden::PlantKind;
use crate::machine::MachineEvent;
use crate::minigame::GameId;
use crate::performance::TrickKind;
use crate::seasonal::{Season, SeasonFlags};
use crate::render::text::nfc;
use crate::time::{Date, TimeOfDay, Weekday};
use crate::tuning::{AFTER_LUNCH_SPAN_MIN, BUBBLE_MAX_CHARS, END_OF_DAY_SPAN_MIN, MAY_ME_FIRST_CHAPTER};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashSet;

pub const EMBEDDED_DIALOGUE: &str = include_str!("../assets/dialogue.toml");

/// Who says a line (`speaker` field).
pub type Speaker = CharacterId;

/// Identity of a line: FNV-1a 32 of `speaker|ctx|NFC text` (TOML integers are i64, so u32 keeps it storable).
pub type LineId = u32;

/// `any` or one concrete value. Every optional line filter uses this; absent = `any`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter<T> {
    #[default]
    Any,
    Is(T),
}

impl<T: PartialEq> Filter<T> {
    pub fn matches(&self, v: &T) -> bool {
        match self {
            Filter::Any => true,
            Filter::Is(x) => x == v,
        }
    }

    /// A concrete filter never matches an unknown value.
    pub fn matches_opt(&self, v: Option<&T>) -> bool {
        match (self, v) {
            (Filter::Any, _) => true,
            (Filter::Is(x), Some(v)) => x == v,
            (Filter::Is(_), None) => false,
        }
    }

    pub fn is_any(&self) -> bool {
        matches!(self, Filter::Any)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Filter<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        enum AnyWord {
            #[serde(rename = "any")]
            Any,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr<T> {
            Any(AnyWord),
            Is(T),
        }
        Ok(match Repr::<T>::deserialize(d)? {
            Repr::Any(_) => Filter::Any,
            Repr::Is(v) => Filter::Is(v),
        })
    }
}

/// Part of the shift a line fits. Boundaries: architecture.md § Data schemas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeSlot {
    Morning,
    AfterLunch,
    Afternoon,
    EndOfDay,
}

impl TimeSlot {
    pub const ALL: [TimeSlot; 4] = [TimeSlot::Morning, TimeSlot::AfterLunch, TimeSlot::Afternoon, TimeSlot::EndOfDay];
}

/// Answer to the morning question ("Hôm nay {ten} thấy sao?").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feeling {
    Great,
    Okay,
    Tired,
}

impl Feeling {
    pub const ALL: [Feeling; 3] = [Feeling::Great, Feeling::Okay, Feeling::Tired];
}

/// Category of the foreground process (opt-in `app_reactions`; only the exe name is read, never stored).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppCategory {
    Ide,
    Terminal,
    Spreadsheet,
    Document,
    Slides,
    Browser,
    Chat,
    Design,
    Meeting,
}

impl AppCategory {
    pub const ALL: [AppCategory; 9] = [
        AppCategory::Ide,
        AppCategory::Terminal,
        AppCategory::Spreadsheet,
        AppCategory::Document,
        AppCategory::Slides,
        AppCategory::Browser,
        AppCategory::Chat,
        AppCategory::Design,
        AppCategory::Meeting,
    ];
}

/// Placeholders. `{ten}` is valid everywhere; the others only where `Ctx::vars` lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Var {
    Ten,
    Ly,
    MucTieu,
    SoNgay,
    Nick,
}

impl Var {
    pub const ALL: [Var; 5] = [Var::Ten, Var::Ly, Var::MucTieu, Var::SoNgay, Var::Nick];

    pub fn token(self) -> &'static str {
        match self {
            Var::Ten => "{ten}",
            Var::Ly => "{ly}",
            Var::MucTieu => "{muc_tieu}",
            Var::SoNgay => "{so_ngay}",
            Var::Nick => "{nick}",
        }
    }
}

/// Closed list of dialogue contexts. Meaning of `{ly}`/`{so_ngay}` per ctx: architecture.md § Data schemas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ctx {
    Remind,
    RemindNag,
    RecallIgnored,
    Drank,
    GoalReached,
    Later,
    Ignored,
    MakeUp,
    WelcomeBack,
    AbsentDays,
    AbsentWorry,
    Monday,
    MorningAsk,
    MorningReply,
    EndOfDay,
    Summon,
    Pet,
    PetTooLong,
    Poke,
    PokeSulk,
    PokeSplit,
    Drag,
    DropHigh,
    ThrowScared,
    ThrowFun,
    Shake,
    Ride,
    RideFall,
    RideFling,
    Doze,
    Wake,
    Stretch,
    Ambient,
    HideFound,
    HideTimeout,
    HighFiveOffer,
    HighFive,
    HighFiveHug,
    HighFiveMiss,
    GardenWater,
    GardenView,
    GardenDroop,
    GardenHarvest,
    PlantIntro,
    QuizIntro,
    QuizRight,
    QuizWrong,
    AppReact,
    TeaJoke,
    TeaInvite,
    TeaWin,
    TeaJealous,
    TeaFlee,
    TeaChased,
    IceArrive,
    IceIdle,
    IceLeave,
    IceKeeper,
    CloudArrive,
    CloudThanks,
    CloudLeave,
    VisitGreet,
    Visit,
    VisitBye,
    Team,
    TeamNudge,
    Postcard,
    RecallTotal,
    RecallStreak,
    RecallBest,
    RecallYesterday,
    RecallMet,
    RecallFruits,
    RecallHide,
    RecallCast,
    RecallAbsence,
    /// Double click on Giọt: the spin or backflip.
    DoubleClick,
    /// Tickle fit (small fast circles on the body).
    Tickle,
    /// The cursor rested on Giọt for a while: shy blush.
    Linger,
    /// The cursor circles Giọt: dizzy follow or hearts.
    Orbit,
    /// Mouse wheel puffs Giọt up like a balloon.
    Puff,
    /// The balloon popped back (too many notches).
    PuffPop,
    /// Clicked in the air after a throw: bounced back up.
    Keepy,
    /// The pot or its leaves were clicked: rustle and a butterfly.
    PotRustle,
    /// A cast member (Trà Sữa, Cục Đá, Mây Mẹ) was clicked.
    CastPoke,
    /// The plant's leaves were rubbed.
    PlantRub,
    /// A pest (aphid) was flicked away.
    PestFlick,
    /// A friend (bee, ladybug, snail) visits the plant.
    FriendVisit,
    /// A weed was pulled by dragging.
    WeedPull,
    /// A secret plant was found.
    PlantSecret,
    /// A golden fruit or rainbow bloom appeared.
    GoldenFruit,
    /// The one line of a random event (needs the `event` filter).
    EventSay,
    /// Giọt invites to a game at an ambient slot, with [Chơi!] [Để sau].
    GameInvite,
    /// The invitation was accepted.
    GameInviteYes,
    /// The invitation was declined.
    GameInviteNo,
    /// A game starts (needs the `game` filter).
    GameIntro,
    /// A point, a combo, a right answer in a game.
    GameCheer,
    /// A miss or a wrong answer in a game.
    GameMiss,
    /// The game was won or finished (`{ly}` score, `{so_ngay}` best).
    GameWin,
    /// The game was lost (`{ly}` score, `{so_ngay}` best).
    GameLose,
    /// A new best score (`{ly}` score).
    GameBest,
    /// The player quit a game.
    GameQuit,
    /// After an easter egg scene: how many secrets are found (`{ly}` found, `{muc_tieu}` in total).
    EggFound,
    /// An achievement was earned (the title is shown in the toast, the line is only Giọt's reaction).
    AchievementNew,
    // 0.2.0 (`Ctx::NEW3`): gestures, progress and economy, wardrobe and house, diary, performances, Pomodoro, machine, facts, pet mode, the four new side characters, update.
    TripleClick,
    HoldSqueeze,
    Flick,
    CupLinger,
    SlowStroke,
    DoubleRightClick,
    RightHold,
    DragCircle,
    VerticalShake,
    HeadRest,
    QuestNew,
    QuestStep,
    QuestDone,
    QuestAllDone,
    QuestWeekly,
    StickerNew,
    StickerBookOpen,
    ShopBuy,
    FertilizerUsed,
    GiantStage,
    SkinChange,
    WearChange,
    OutfitSaved,
    HouseNewDecor,
    HousePlace,
    HouseWave,
    HouseSleep,
    DiaryOpen,
    DiaryClose,
    PerformIntro,
    PerformEnd,
    PerformUnlock,
    PomoStart,
    PomoFocus,
    PomoBreak,
    PomoStretch,
    PomoDone,
    PomoStop,
    MachineSay,
    FactIntro,
    FactLiked,
    FactMore,
    FactAllSeen,
    PetModeOn,
    PetModeChat,
    PetModeOff,
    SunArrive,
    SunIdle,
    SunLeave,
    CatArrive,
    CatIdle,
    CatLeave,
    FlaskArrive,
    FlaskIdle,
    FlaskLeave,
    RainArrive,
    RainIdle,
    RainLeave,
    UpdateFound,
}

use CharacterId as C;
use Var as V;

const GIOT: &[CharacterId] = &[C::Giot];
const COUNTS: &[Var] = &[V::Ly, V::MucTieu];
const NONE: &[Var] = &[];

impl Ctx {
    pub const ALL: [Ctx; 104] = [
        Ctx::Remind, Ctx::RemindNag, Ctx::RecallIgnored, Ctx::Drank, Ctx::GoalReached, Ctx::Later, Ctx::Ignored, Ctx::MakeUp,
        Ctx::WelcomeBack, Ctx::AbsentDays, Ctx::AbsentWorry, Ctx::Monday, Ctx::MorningAsk, Ctx::MorningReply, Ctx::EndOfDay, Ctx::Summon,
        Ctx::Pet, Ctx::PetTooLong, Ctx::Poke, Ctx::PokeSulk, Ctx::PokeSplit, Ctx::Drag, Ctx::DropHigh, Ctx::ThrowScared,
        Ctx::ThrowFun, Ctx::Shake, Ctx::Ride, Ctx::RideFall, Ctx::RideFling, Ctx::Doze, Ctx::Wake, Ctx::Stretch, Ctx::Ambient,
        Ctx::HideFound, Ctx::HideTimeout, Ctx::HighFiveOffer, Ctx::HighFive, Ctx::HighFiveHug, Ctx::HighFiveMiss,
        Ctx::GardenWater, Ctx::GardenView, Ctx::GardenDroop, Ctx::GardenHarvest, Ctx::PlantIntro, Ctx::QuizIntro,
        Ctx::QuizRight, Ctx::QuizWrong, Ctx::AppReact, Ctx::TeaJoke, Ctx::TeaInvite, Ctx::TeaWin, Ctx::TeaJealous,
        Ctx::TeaFlee, Ctx::TeaChased, Ctx::IceArrive, Ctx::IceIdle, Ctx::IceLeave, Ctx::IceKeeper, Ctx::CloudArrive,
        Ctx::CloudThanks, Ctx::CloudLeave, Ctx::VisitGreet, Ctx::Visit, Ctx::VisitBye, Ctx::Team, Ctx::TeamNudge,
        Ctx::Postcard, Ctx::RecallTotal, Ctx::RecallStreak, Ctx::RecallBest, Ctx::RecallYesterday, Ctx::RecallMet,
        Ctx::RecallFruits, Ctx::RecallHide, Ctx::RecallCast, Ctx::RecallAbsence,
        Ctx::DoubleClick, Ctx::Tickle, Ctx::Linger, Ctx::Orbit, Ctx::Puff, Ctx::PuffPop, Ctx::Keepy, Ctx::PotRustle, Ctx::CastPoke, Ctx::PlantRub, Ctx::PestFlick, Ctx::FriendVisit, Ctx::WeedPull, Ctx::PlantSecret, Ctx::GoldenFruit, Ctx::EventSay, Ctx::GameInvite, Ctx::GameInviteYes, Ctx::GameInviteNo, Ctx::GameIntro, Ctx::GameCheer, Ctx::GameMiss, Ctx::GameWin, Ctx::GameLose, Ctx::GameBest, Ctx::GameQuit, Ctx::EggFound, Ctx::AchievementNew,
    ];

    /// The first group of contexts added in 0.2.0, in declaration order; `new_ctx_coverage` checks their line counts.
    /// The second group of contexts added in 0.2.0, in declaration order; `Ctx::ALL` keeps the 104 older ones and `new3_ctx_coverage` checks these.
    pub const NEW3: [Ctx; 59] = [Ctx::TripleClick, Ctx::HoldSqueeze, Ctx::Flick, Ctx::CupLinger, Ctx::SlowStroke, Ctx::DoubleRightClick, Ctx::RightHold, Ctx::DragCircle, Ctx::VerticalShake, Ctx::HeadRest, Ctx::QuestNew, Ctx::QuestStep, Ctx::QuestDone, Ctx::QuestAllDone, Ctx::QuestWeekly, Ctx::StickerNew, Ctx::StickerBookOpen, Ctx::ShopBuy, Ctx::FertilizerUsed, Ctx::GiantStage, Ctx::SkinChange, Ctx::WearChange, Ctx::OutfitSaved, Ctx::HouseNewDecor, Ctx::HousePlace, Ctx::HouseWave, Ctx::HouseSleep, Ctx::DiaryOpen, Ctx::DiaryClose, Ctx::PerformIntro, Ctx::PerformEnd, Ctx::PerformUnlock, Ctx::PomoStart, Ctx::PomoFocus, Ctx::PomoBreak, Ctx::PomoStretch, Ctx::PomoDone, Ctx::PomoStop, Ctx::MachineSay, Ctx::FactIntro, Ctx::FactLiked, Ctx::FactMore, Ctx::FactAllSeen, Ctx::PetModeOn, Ctx::PetModeChat, Ctx::PetModeOff, Ctx::SunArrive, Ctx::SunIdle, Ctx::SunLeave, Ctx::CatArrive, Ctx::CatIdle, Ctx::CatLeave, Ctx::FlaskArrive, Ctx::FlaskIdle, Ctx::FlaskLeave, Ctx::RainArrive, Ctx::RainIdle, Ctx::RainLeave, Ctx::UpdateFound];

    pub const NEW: [Ctx; 28] = [Ctx::DoubleClick, Ctx::Tickle, Ctx::Linger, Ctx::Orbit, Ctx::Puff, Ctx::PuffPop, Ctx::Keepy, Ctx::PotRustle, Ctx::CastPoke, Ctx::PlantRub, Ctx::PestFlick, Ctx::FriendVisit, Ctx::WeedPull, Ctx::PlantSecret, Ctx::GoldenFruit, Ctx::EventSay, Ctx::GameInvite, Ctx::GameInviteYes, Ctx::GameInviteNo, Ctx::GameIntro, Ctx::GameCheer, Ctx::GameMiss, Ctx::GameWin, Ctx::GameLose, Ctx::GameBest, Ctx::GameQuit, Ctx::EggFound, Ctx::AchievementNew];

    /// Speakers that may have lines in this ctx. Content tests require a generic fallback line for every pair listed.
    pub fn speakers(self) -> &'static [CharacterId] {
        match self {
            Ctx::Remind => &[C::Giot, C::CucDa],
            Ctx::TeaInvite | Ctx::TeaWin | Ctx::TeaFlee => &[C::TraSua],
            Ctx::IceArrive | Ctx::IceIdle => &[C::CucDa, C::Giot],
            Ctx::IceLeave | Ctx::IceKeeper => &[C::CucDa],
            Ctx::CloudArrive | Ctx::CloudLeave => &[C::MayMe, C::Giot],
            Ctx::CloudThanks => &[C::MayMe],
            Ctx::Visit => &[C::Visitor],
            Ctx::CastPoke => &[C::TraSua, C::CucDa, C::MayMe],
            Ctx::VisitBye => &[C::Visitor, C::Giot],
            Ctx::SunArrive | Ctx::SunIdle => &[C::OngMatTroi, C::Giot],
            Ctx::SunLeave => &[C::OngMatTroi],
            Ctx::CatArrive | Ctx::CatIdle => &[C::MeoMuop, C::Giot],
            Ctx::CatLeave => &[C::MeoMuop],
            Ctx::FlaskArrive | Ctx::FlaskIdle => &[C::BinhGiuNhiet, C::Giot],
            Ctx::FlaskLeave => &[C::BinhGiuNhiet],
            Ctx::RainArrive | Ctx::RainIdle => &[C::HatMua, C::Giot],
            Ctx::RainLeave => &[C::HatMua],
            _ => GIOT,
        }
    }

    /// Placeholders allowed besides `{ten}`.
    pub fn vars(self) -> &'static [Var] {
        match self {
            Ctx::Remind | Ctx::RemindNag | Ctx::Drank | Ctx::GoalReached | Ctx::EndOfDay | Ctx::Summon | Ctx::Ride
            | Ctx::GardenWater | Ctx::TeaChased | Ctx::Postcard | Ctx::RecallYesterday => COUNTS,
            Ctx::AbsentDays | Ctx::RecallStreak | Ctx::RecallMet | Ctx::CloudThanks | Ctx::RecallAbsence => &[V::SoNgay],
            Ctx::HideFound | Ctx::HideTimeout | Ctx::RecallHide | Ctx::RecallBest => &[V::Ly, V::SoNgay],
            Ctx::GardenHarvest | Ctx::Team | Ctx::RecallTotal | Ctx::RecallFruits | Ctx::Later => &[V::Ly],
            Ctx::GameWin | Ctx::GameLose => &[V::Ly, V::SoNgay],
            Ctx::GameBest => &[V::Ly],
            Ctx::EggFound => COUNTS,
            // 0.2.0: `{ly}` / `{muc_tieu}` are the numbers the show hands over (`LineExtra::number`, `number2`): quest progress and target, the giant stage, rounds today, the battery percent, minutes late, uptime hours or monitor count.
            Ctx::QuestStep | Ctx::QuestDone => COUNTS,
            Ctx::GiantStage | Ctx::PomoDone | Ctx::MachineSay | Ctx::QuestAllDone | Ctx::StickerNew => &[V::Ly],
            Ctx::VisitGreet | Ctx::VisitBye | Ctx::TeamNudge => &[V::Nick],
            Ctx::Visit => &[V::Ly, V::MucTieu, V::Nick],
            _ => NONE,
        }
    }

    /// Lowest relationship level at which this ctx can occur (feature gates, entrance unlocks, chapter levels). Lines
    /// speak in this level's register even when their `level` tag is lower: below it the tag has no runtime effect.
    pub fn min_level(self) -> u8 {
        match self {
            Ctx::RecallIgnored
            | Ctx::MakeUp
            | Ctx::PokeSulk
            | Ctx::Doze
            | Ctx::Wake
            | Ctx::HighFiveOffer
            | Ctx::HighFive
            | Ctx::HighFiveHug
            | Ctx::HighFiveMiss
            | Ctx::QuizIntro
            | Ctx::QuizRight
            | Ctx::QuizWrong
            | Ctx::TeaJoke
            | Ctx::TeaInvite
            | Ctx::TeaWin
            | Ctx::TeaJealous
            | Ctx::TeaFlee
            | Ctx::TeaChased
            | Ctx::IceArrive
            | Ctx::IceIdle
            | Ctx::IceLeave
            | Ctx::Orbit
            | Ctx::GameInvite
            | Ctx::GameInviteYes
            | Ctx::GameInviteNo
            | Ctx::Flick
            | Ctx::SlowStroke
            | Ctx::DoubleRightClick
            | Ctx::RightHold
            | Ctx::HeadRest
            | Ctx::SunArrive
            | Ctx::SunIdle
            | Ctx::SunLeave
            | Ctx::CatArrive
            | Ctx::CatIdle
            | Ctx::CatLeave => 2,
            Ctx::Monday | Ctx::ThrowFun | Ctx::Ride | Ctx::RideFall | Ctx::RideFling | Ctx::Ambient | Ctx::HideFound | Ctx::HideTimeout | Ctx::RecallHide => 3,
            Ctx::DragCircle | Ctx::VerticalShake | Ctx::FlaskArrive | Ctx::FlaskIdle | Ctx::FlaskLeave => 3,
            Ctx::IceKeeper | Ctx::Postcard => 4,
            _ => 1,
        }
    }

    /// First chapter after which this ctx can be voiced in normal play (Mây Mẹ's scenes start once chapter 3 is told).
    pub fn min_chapter(self) -> Option<u8> {
        match self {
            Ctx::CloudArrive | Ctx::CloudThanks | Ctx::CloudLeave => Some(MAY_ME_FIRST_CHAPTER),
            _ => None,
        }
    }

    /// Lines in these ctxs must set the matching targeting field (`app` / `plant` / `feeling` / `game` / `event`).
    pub fn required_filter(self) -> Option<&'static str> {
        match self {
            Ctx::AppReact => Some("app"),
            Ctx::PlantIntro => Some("plant"),
            Ctx::GameIntro => Some("game"),
            Ctx::EventSay => Some("event"),
            Ctx::PerformIntro => Some("trick"),
            Ctx::MachineSay => Some("machine"),
            Ctx::MorningReply => Some("feeling"),
            _ => None,
        }
    }
}

/// One `[[line]]` of dialogue.toml. Unknown keys are errors.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub speaker: Speaker,
    pub ctx: Ctx,
    /// Minimum relationship level (1..=4).
    #[serde(default = "level_one")]
    pub level: u8,
    /// Highest level the line still fits (a shy level-1 voice that would sound wrong between close friends).
    #[serde(default)]
    pub max_level: Option<u8>,
    /// Teasing tone: never picked while today's feeling is `tired` ("bớt trêu").
    #[serde(default)]
    pub teasing: bool,
    #[serde(default)]
    pub mood: Filter<Mood>,
    #[serde(default)]
    pub time: Filter<TimeSlot>,
    #[serde(default)]
    pub weekday: Filter<Weekday>,
    #[serde(default)]
    pub season: Filter<Season>,
    #[serde(default)]
    pub feeling: Filter<Feeling>,
    #[serde(default)]
    pub app: Filter<AppCategory>,
    #[serde(default)]
    pub plant: Filter<PlantKind>,
    /// The minigame this line is about (`game_intro` requires it; the other game ctxs may use it).
    #[serde(default)]
    pub game: Filter<GameId>,
    /// The random event this line is about (`event_say` requires it).
    #[serde(default)]
    pub event: Filter<EventKind>,
    /// The performance this line introduces (`perform_intro` requires it).
    #[serde(default)]
    pub trick: Filter<TrickKind>,
    /// The machine remark this line is about (`machine_say` requires it).
    #[serde(default)]
    pub machine: Filter<MachineEvent>,
    /// Eligible only once this story chapter has been told (season 2 lines use 8).
    #[serde(default)]
    pub after_chapter: Option<u8>,
    /// <= 60 chars (counted in chars, not bytes), only allowed placeholders.
    pub text: String,
}

fn level_one() -> u8 {
    1
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogueFile {
    #[serde(default, rename = "line")]
    pub lines: Vec<Line>,
}

/// Selection request built by the director.
#[derive(Clone, Debug, PartialEq)]
pub struct Query {
    pub speaker: Speaker,
    pub ctx: Ctx,
    pub level: u8,
    pub mood: Mood,
    pub time: TimeSlot,
    pub weekday: Weekday,
    pub season: SeasonFlags,
    pub feeling: Option<Feeling>,
    pub app: Option<AppCategory>,
    pub plant: Option<PlantKind>,
    /// The game being played (game ctxs).
    pub game: Option<GameId>,
    /// The event being played (`event_say`).
    pub event: Option<EventKind>,
    /// The performance being introduced (`perform_intro`).
    pub trick: Option<TrickKind>,
    /// The machine remark being made (`machine_say`).
    pub machine: Option<MachineEvent>,
    /// Highest chapter told so far.
    pub chapter_told: Option<u8>,
}

/// Placeholder values; `None` leaves the token visible (a content bug the tests catch).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vars {
    pub ten: String,
    pub ly: Option<u32>,
    pub muc_tieu: Option<u32>,
    pub so_ngay: Option<u32>,
    pub nick: Option<String>,
}

/// Lines already used today (persisted in memory.toml `[dialogue]`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsedLines {
    pub date: Option<Date>,
    pub ids: Vec<LineId>,
}

impl UsedLines {
    /// Clears the set when `today` differs from `date`.
    pub fn roll(&mut self, today: Date) {
        if self.date != Some(today) {
            self.date = Some(today);
            self.ids.clear();
        }
    }

    pub fn contains(&self, id: LineId) -> bool {
        self.ids.contains(&id)
    }

    /// Keeps `ids` ordered by last use, so the last entry is the most recent pick.
    pub fn insert(&mut self, id: LineId) {
        self.ids.retain(|&x| x != id);
        self.ids.push(id);
    }

    fn last(&self) -> Option<LineId> {
        self.ids.last().copied()
    }
}

impl Line {
    /// Speaker and ctx equal, `level <= q.level <= max_level`, every filter passes, chapter gate passes, and not a
    /// teasing line when `q.feeling == Some(Tired)`.
    pub fn matches(&self, q: &Query) -> bool {
        let season_ok = match self.season {
            Filter::Any => true,
            Filter::Is(s) => q.season.has(s),
        };
        self.speaker == q.speaker
            && self.ctx == q.ctx
            && self.level <= q.level
            && self.max_level.is_none_or(|m| q.level <= m)
            && self.mood.matches(&q.mood)
            && self.time.matches(&q.time)
            && self.weekday.matches(&q.weekday)
            && season_ok
            && self.feeling.matches_opt(q.feeling.as_ref())
            && self.app.matches_opt(q.app.as_ref())
            && self.plant.matches_opt(q.plant.as_ref())
            && self.game.matches_opt(q.game.as_ref())
            && self.event.matches_opt(q.event.as_ref())
            && self.trick.matches_opt(q.trick.as_ref())
            && self.machine.matches_opt(q.machine.as_ref())
            && self.after_chapter.is_none_or(|c| q.chapter_told.is_some_and(|told| told >= c))
            && !(self.teasing && q.feeling == Some(Feeling::Tired))
    }

    /// Concrete (non-`any`) targeting filters among mood/time/weekday/season/feeling/app/plant/game/event, plus 1 when
    /// `self.level == level` (the current tier's voice outweighs lower tiers). Weight in `pick` = `1 + 3 * specificity`.
    pub fn specificity(&self, level: u8) -> u32 {
        let concrete = [
            self.mood.is_any(),
            self.time.is_any(),
            self.weekday.is_any(),
            self.season.is_any(),
            self.feeling.is_any(),
            self.app.is_any(),
            self.plant.is_any(),
            self.game.is_any(),
            self.event.is_any(),
            self.trick.is_any(),
            self.machine.is_any(),
        ];
        concrete.iter().filter(|any| !**any).count() as u32 + u32::from(self.level == level)
    }

    fn weight(&self, level: u8) -> u32 {
        1 + 3 * self.specificity(level)
    }

    pub fn id(&self) -> LineId {
        line_id(self.speaker, self.ctx, &self.text)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dialogue {
    pub lines: Vec<Line>,
}

impl Dialogue {
    /// Parse only; content rules are `validate_lines`.
    pub fn parse(text: &str) -> Result<Dialogue, String> {
        toml::from_str::<DialogueFile>(text).map(|f| Dialogue { lines: f.lines }).map_err(|e| e.to_string())
    }

    /// Parses `EMBEDDED_DIALOGUE` (validity guaranteed by tests).
    pub fn embedded() -> Result<Dialogue, String> {
        Dialogue::parse(EMBEDDED_DIALOGUE)
    }

    /// Adds `[lines] custom` as Giọt `remind` lines, level 1, any filters. Blank entries and lines already present are skipped.
    pub fn add_custom(&mut self, custom: &[String]) {
        for raw in custom {
            let text = raw.trim();
            if text.is_empty() {
                continue;
            }
            let key = nfc(text);
            if self.lines.iter().any(|l| l.speaker == CharacterId::Giot && l.ctx == Ctx::Remind && nfc(&l.text) == key) {
                continue;
            }
            self.lines.push(Line {
                speaker: CharacterId::Giot,
                ctx: Ctx::Remind,
                level: 1,
                max_level: None,
                teasing: false,
                mood: Filter::Any,
                time: Filter::Any,
                weekday: Filter::Any,
                season: Filter::Any,
                feeling: Filter::Any,
                app: Filter::Any,
                plant: Filter::Any,
                game: Filter::Any,
                event: Filter::Any,
                trick: Filter::Any,
                machine: Filter::Any,
                after_chapter: None,
                text: text.to_string(),
            });
        }
    }

    /// Weighted random among matching lines not used today; falls back to used ones when all are used (never the most recent pick while another candidate exists). Marks the pick as used.
    pub fn pick(&self, q: &Query, used: &mut UsedLines, today: Date, rng: &mut fastrand::Rng) -> Option<&Line> {
        used.roll(today);
        let candidates: Vec<(&Line, LineId)> = self.lines.iter().filter(|l| l.matches(q)).map(|l| (l, l.id())).collect();
        let any_fresh = candidates.iter().any(|&(_, id)| !used.contains(id));
        let last = used.last();
        let allowed = |id: LineId| if any_fresh { !used.contains(id) } else { candidates.len() < 2 || Some(id) != last };
        let pool = || candidates.iter().filter(|&&(_, id)| allowed(id));
        let total: u32 = pool().map(|(l, _)| l.weight(q.level)).sum();
        if total == 0 {
            return None;
        }
        let mut roll = rng.u32(0..total);
        let mut chosen = None;
        for &(line, id) in pool() {
            let w = line.weight(q.level);
            if roll < w {
                chosen = Some((line, id));
                break;
            }
            roll -= w;
        }
        let (line, id) = chosen?;
        used.insert(id);
        Some(line)
    }
}

/// `{ten}` when no title is known yet (before chapter 0 asks and with an empty `user_title`).
pub const DEFAULT_TITLE: &str = "bạn";

/// FNV-1a 32 over `speaker|ctx|NFC(text)` (enum variant names), so equal words in different ctxs stay distinct.
pub fn line_id(speaker: Speaker, ctx: Ctx, text: &str) -> LineId {
    format!("{speaker:?}|{ctx:?}|{}", nfc(text)).bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// Validates braces and tokens: every `{...}` must be one of `Var::ALL`. Returns the vars used, in order.
pub fn placeholders(text: &str) -> Result<Vec<Var>, String> {
    let mut vars = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(['{', '}']) {
        let tail = &rest[i..];
        if tail.starts_with('}') {
            return Err(format!("stray '}}' in \"{text}\""));
        }
        let close = tail.find('}').ok_or_else(|| format!("unclosed '{{' in \"{text}\""))?;
        let token = &tail[..=close];
        vars.push(Var::ALL.into_iter().find(|v| v.token() == token).ok_or_else(|| format!("unknown placeholder {token} in \"{text}\""))?);
        rest = &tail[close + 1..];
    }
    Ok(vars)
}

/// Style-guide characters that must never appear: en/em dashes and emoji (kaomoji are ASCII).
fn is_forbidden_char(c: char) -> bool {
    matches!(c, '\u{2013}' | '\u{2014}' | '\u{FE0F}' | '\u{200D}' | '\u{2600}'..='\u{27BF}' | '\u{1F000}'..='\u{1FAFF}')
}

/// Every rule a single bubble text must meet: non-blank, <= `max_chars` chars of NFC text (placeholders counted as
/// written), placeholders well-formed and limited to `{ten}` + `allowed`, no dash or emoji.
pub fn check_text(text: &str, allowed: &[Var], max_chars: usize) -> Vec<String> {
    let mut errs = Vec::new();
    if text.trim().is_empty() {
        errs.push("empty text".to_string());
    }
    let chars = nfc(text).chars().count();
    if chars > max_chars {
        errs.push(format!("{chars} chars > {max_chars}"));
    }
    match placeholders(text) {
        Ok(vars) => errs.extend(vars.into_iter().filter(|v| *v != Var::Ten && !allowed.contains(v)).map(|v| format!("{} not allowed here", v.token()))),
        Err(e) => errs.push(e),
    }
    if let Some(c) = text.chars().find(|c| is_forbidden_char(*c)) {
        errs.push(format!("forbidden character U+{:04X} (no dashes, no emoji)", c as u32));
    }
    errs
}

/// Content rules per line (architecture.md § Data schemas): speaker allowed for the ctx, level 1..=4,
/// `level <= max_level <= 4`, `check_text` with `Ctx::vars`, required targeting field set, and every
/// (speaker, ctx, NFC text) unique. Messages name the offending line.
pub fn validate_lines(lines: &[Line]) -> Vec<String> {
    let mut errs = Vec::new();
    let mut seen = HashSet::new();
    for l in lines {
        let at = format!("{:?}/{:?} \"{}\"", l.speaker, l.ctx, l.text);
        let mut bad = |e: String| errs.push(format!("{at}: {e}"));
        if !l.ctx.speakers().contains(&l.speaker) {
            bad("speaker not allowed in this ctx (Ctx::speakers)".into());
        }
        if !(1..=4).contains(&l.level) {
            bad(format!("level {} outside 1..=4", l.level));
        }
        if l.max_level.is_some_and(|m| m < l.level || m > 4) {
            bad("max_level must be in level..=4".into());
        }
        let missing = match l.ctx.required_filter() {
            Some("app") => l.app.is_any(),
            Some("plant") => l.plant.is_any(),
            Some("game") => l.game.is_any(),
            Some("event") => l.event.is_any(),
            Some("feeling") => l.feeling.is_any(),
            _ => false,
        };
        if missing {
            bad(format!("ctx requires `{}`", l.ctx.required_filter().unwrap_or_default()));
        }
        for e in check_text(&l.text, l.ctx.vars(), BUBBLE_MAX_CHARS) {
            bad(e);
        }
        if !seen.insert((l.speaker, l.ctx, nfc(&l.text))) {
            bad("duplicate (speaker, ctx, text)".into());
        }
    }
    errs
}

/// Substitutes placeholders, NFC-normalizes, and capitalizes `{ten}` at sentence start; a blank `ten` reads as `DEFAULT_TITLE`, a `None` value, unknown token or stray brace stays as written, values are never re-expanded.
pub fn expand(text: &str, vars: &Vars) -> String {
    let ten = match vars.ten.trim() {
        "" => DEFAULT_TITLE,
        t => t,
    };
    let mut out = String::with_capacity(text.len() + ten.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let tail = &rest[open..];
        let var = tail.find('}').and_then(|close| Var::ALL.into_iter().find(|v| v.token() == &tail[..=close]));
        let Some(var) = var else {
            out.push('{');
            rest = &tail[1..];
            continue;
        };
        let number = match var {
            Var::Ly => vars.ly,
            Var::MucTieu => vars.muc_tieu,
            Var::SoNgay => vars.so_ngay,
            Var::Ten | Var::Nick => None,
        };
        match (var, number) {
            (Var::Ten, _) => push_title(&mut out, ten),
            (Var::Nick, _) => out.push_str(vars.nick.as_deref().unwrap_or(var.token())),
            (_, Some(n)) => out.push_str(&n.to_string()),
            (_, None) => out.push_str(var.token()),
        }
        rest = &tail[var.token().len()..];
    }
    out.push_str(rest);
    nfc(&out)
}

fn push_title(out: &mut String, ten: &str) {
    let mut chars = ten.chars();
    let Some(first) = chars.next() else { return };
    if starts_sentence(out) {
        out.extend(first.to_uppercase());
    } else {
        out.push(first);
    }
    out.push_str(chars.as_str());
}

/// True at the start of the text or after `.` `!` `?` `~` plus whitespace, except after `..`/`...` (a trailing pause).
fn starts_sentence(before: &str) -> bool {
    let trimmed = before.trim_end();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.len() == before.len() {
        return false;
    }
    let mut rev = trimmed.chars().rev();
    match rev.next() {
        Some('!' | '?' | '~') => true,
        Some('.') => rev.next() != Some('.'),
        _ => false,
    }
}

/// Splits into bubbles of <= `max_chars` chars at sentence, then word boundaries; never splits a word unless it alone is longer. Whitespace runs collapse to one space; blank text yields no bubble.
pub fn split_bubbles(text: &str, max_chars: usize) -> Vec<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut pack = Packer { out: Vec::new(), cur: String::new(), cur_chars: 0, max: max_chars.max(1) };
    for sentence in sentences(&text) {
        if pack.try_join(sentence) {
            continue;
        }
        pack.flush();
        for word in sentence.split(' ') {
            if !pack.try_join(word) {
                pack.flush();
                pack.start_with_word(word);
            }
        }
    }
    pack.flush();
    pack.out
}

/// Sentences end at a run of `.` `!` `?` `~` `…` followed by whitespace.
fn sentences(text: &str) -> impl Iterator<Item = &str> {
    let mut cuts = Vec::new();
    let mut start = 0;
    let mut after_terminal = false;
    for (i, c) in text.char_indices() {
        if c.is_whitespace() && after_terminal {
            cuts.push(&text[start..i]);
            start = i;
        }
        after_terminal = matches!(c, '.' | '!' | '?' | '~' | '…');
    }
    cuts.push(&text[start..]);
    cuts.into_iter().map(str::trim).filter(|s| !s.is_empty())
}

struct Packer {
    out: Vec<String>,
    cur: String,
    cur_chars: usize,
    max: usize,
}

impl Packer {
    fn try_join(&mut self, piece: &str) -> bool {
        let n = piece.chars().count();
        let joined = if self.cur.is_empty() { n } else { self.cur_chars + 1 + n };
        if joined > self.max {
            return false;
        }
        if !self.cur.is_empty() {
            self.cur.push(' ');
        }
        self.cur.push_str(piece);
        self.cur_chars = joined;
        true
    }

    /// Opens a bubble with `word` after a flush; a word longer than a bubble emits full `max`-char chunks first.
    fn start_with_word(&mut self, word: &str) {
        let mut start = 0;
        let mut n = 0;
        for (i, _) in word.char_indices() {
            if n == self.max {
                self.out.push(word[start..i].to_string());
                start = i;
                n = 0;
            }
            n += 1;
        }
        self.cur = word[start..].to_string();
        self.cur_chars = n;
    }

    fn flush(&mut self) {
        if !self.cur.is_empty() {
            self.out.push(std::mem::take(&mut self.cur));
        }
        self.cur_chars = 0;
    }
}

/// Slot of `now` in the shift (architecture.md § Data schemas); the last `END_OF_DAY_SPAN_MIN` minutes win even in a short shift, and without lunch (`lunch_start >= lunch_end`) the shift midpoint splits morning from afternoon.
pub fn time_slot(cfg: &ScheduleConfig, now: TimeOfDay) -> TimeSlot {
    let now = now.minutes();
    let (morning_until, after_lunch_until) = if cfg.lunch_start < cfg.lunch_end {
        (cfg.lunch_start.minutes(), cfg.lunch_end.minutes().saturating_add(AFTER_LUNCH_SPAN_MIN))
    } else {
        let midpoint = (cfg.start.minutes() + cfg.end.minutes()) / 2;
        (midpoint, midpoint)
    };
    if now >= cfg.end.minutes().saturating_sub(END_OF_DAY_SPAN_MIN) {
        TimeSlot::EndOfDay
    } else if now < morning_until {
        TimeSlot::Morning
    } else if now < after_lunch_until {
        TimeSlot::AfterLunch
    } else {
        TimeSlot::Afternoon
    }
}

/// Maps an exe file name (e.g. "code.exe", "excel.exe"; case and a leading directory are ignored) to a category.
pub fn app_category(exe_name: &str) -> Option<AppCategory> {
    let file = exe_name.rsplit(['\\', '/']).next().unwrap_or(exe_name).trim().to_ascii_lowercase();
    Some(match file.as_str() {
        "code.exe" | "devenv.exe" | "idea64.exe" | "pycharm64.exe" | "rider64.exe" | "clion64.exe" | "webstorm64.exe" | "goland64.exe"
        | "sublime_text.exe" | "notepad++.exe" | "cursor.exe" | "zed.exe" => AppCategory::Ide,
        "windowsterminal.exe" | "cmd.exe" | "powershell.exe" | "pwsh.exe" | "mintty.exe" => AppCategory::Terminal,
        "excel.exe" | "scalc.exe" | "et.exe" => AppCategory::Spreadsheet,
        "winword.exe" | "swriter.exe" | "wps.exe" | "acrobat.exe" | "acrord32.exe" | "sumatrapdf.exe" => AppCategory::Document,
        "powerpnt.exe" | "simpress.exe" | "wpp.exe" => AppCategory::Slides,
        // "browser.exe" is Cốc Cốc.
        "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "opera.exe" | "browser.exe" => AppCategory::Browser,
        "zalo.exe" | "slack.exe" | "discord.exe" | "telegram.exe" | "messenger.exe" => AppCategory::Chat,
        "figma.exe" | "photoshop.exe" | "illustrator.exe" | "blender.exe" => AppCategory::Design,
        "zoom.exe" | "ms-teams.exe" | "teams.exe" => AppCategory::Meeting,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_parse_strictly() {
        assert_eq!(placeholders("Ê {ten}, {ly}/{muc_tieu}"), Ok(vec![Var::Ten, Var::Ly, Var::MucTieu]));
        assert!(placeholders("{ten").is_err());
        assert!(placeholders("ten}").is_err());
        assert!(placeholders("{name}").is_err());
    }

    #[test]
    fn line_id_separates_ctx_and_speaker() {
        let a = line_id(CharacterId::CucDa, Ctx::Remind, "Uống đi.");
        assert_ne!(a, line_id(CharacterId::CucDa, Ctx::Drank, "Uống đi."));
        assert_ne!(a, line_id(CharacterId::Giot, Ctx::Remind, "Uống đi."));
        assert_eq!(line_id(CharacterId::Giot, Ctx::Pet, "e\u{301}"), line_id(CharacterId::Giot, Ctx::Pet, "\u{e9}"));
    }

    #[test]
    fn check_text_rules() {
        assert!(check_text("Hôm nay {ly}/{muc_tieu} ly (^_^)", &[Var::Ly, Var::MucTieu], 60).is_empty());
        assert_eq!(check_text("{nick} nè", &[], 60).len(), 1);
        assert_eq!(check_text(&"a".repeat(61), &[], 60).len(), 1);
        assert_eq!(check_text("Hi \u{2014} there", &[], 60).len(), 1);
    }

    #[test]
    fn ctx_tables_cover_every_ctx() {
        for c in Ctx::ALL.into_iter().chain(Ctx::NEW3) {
            assert!(!c.speakers().is_empty());
            assert!((1..=4).contains(&c.min_level()));
        }
    }

    fn dialogue(toml: &str) -> Dialogue {
        Dialogue::parse(toml).expect("test lines parse")
    }

    fn query(ctx: Ctx, level: u8) -> Query {
        Query {
            speaker: CharacterId::Giot,
            ctx,
            level,
            mood: Mood::Neutral,
            time: TimeSlot::Morning,
            weekday: Weekday::Tue,
            season: SeasonFlags::default(),
            feeling: None,
            app: None,
            plant: None,
            game: None,
            event: None,
            trick: None,
            machine: None,
            chapter_told: None,
        }
    }

    fn day(d: u8) -> Date {
        Date::new(2027, 3, d).expect("valid test date")
    }

    const FIVE_REMINDS: &str = r#"
[[line]]
speaker = "giot"
ctx = "remind"
text = "Một"
[[line]]
speaker = "giot"
ctx = "remind"
text = "Hai"
[[line]]
speaker = "giot"
ctx = "remind"
mood = "neutral"
text = "Ba"
[[line]]
speaker = "giot"
ctx = "remind"
level = 2
text = "Bốn"
[[line]]
speaker = "giot"
ctx = "remind"
time = "morning"
text = "Năm"
[[line]]
speaker = "giot"
ctx = "pet"
text = "Không phải remind"
"#;

    #[test]
    fn pick_never_repeats_within_a_day_until_every_line_was_used() {
        let d = dialogue(FIVE_REMINDS);
        let q = query(Ctx::Remind, 2);
        let mut used = UsedLines::default();
        let mut rng = fastrand::Rng::with_seed(7);
        let mut seen = HashSet::new();
        for _ in 0..5 {
            let line = d.pick(&q, &mut used, day(1), &mut rng).expect("a remind line");
            assert_eq!(line.ctx, Ctx::Remind);
            assert!(seen.insert(line.text.clone()), "repeated \"{}\" while unused lines remained", line.text);
        }
        assert_eq!(used.ids.len(), 5);
        for _ in 0..20 {
            let before = used.last();
            let again = d.pick(&q, &mut used, day(1), &mut rng).expect("falls back to used lines");
            assert_ne!(Some(again.id()), before, "fallback repeated the previous pick back to back");
        }
        assert_eq!(used.ids.len(), 5, "used set holds each line once");
        d.pick(&q, &mut used, day(2), &mut rng).expect("new day");
        assert_eq!((used.date, used.ids.len()), (Some(day(2)), 1), "a new day starts a fresh used set");
    }

    #[test]
    fn pick_with_a_single_candidate_repeats_it_and_none_without_candidates() {
        let d = dialogue(FIVE_REMINDS);
        let mut used = UsedLines::default();
        let mut rng = fastrand::Rng::with_seed(1);
        let q = query(Ctx::Pet, 1);
        for _ in 0..3 {
            assert_eq!(d.pick(&q, &mut used, day(1), &mut rng).map(|l| l.text.as_str()), Some("Không phải remind"));
        }
        assert!(d.pick(&query(Ctx::Drank, 1), &mut used, day(1), &mut rng).is_none());
    }

    #[test]
    fn used_lines_roll_only_on_a_new_date() {
        let mut used = UsedLines::default();
        used.roll(day(3));
        used.insert(10);
        used.insert(11);
        used.insert(10);
        assert_eq!(used.ids, vec![11, 10], "re-inserting moves the id to the most recent position");
        used.roll(day(3));
        assert!(used.contains(10) && used.contains(11));
        used.roll(day(4));
        assert!(!used.contains(10) && used.ids.is_empty());
        assert_eq!(used.date, Some(day(4)));
    }

    #[test]
    fn teasing_lines_are_excluded_when_the_user_is_tired() {
        let d = dialogue(
            r#"
[[line]]
speaker = "giot"
ctx = "poke"
level = 3
teasing = true
text = "Chọc tui hoài, chọc lại nè!"
[[line]]
speaker = "giot"
ctx = "poke"
text = "Ui da"
"#,
        );
        let teasing = &d.lines[0];
        let mut q = query(Ctx::Poke, 3);
        assert!(teasing.matches(&q), "unknown feeling allows teasing");
        q.feeling = Some(Feeling::Great);
        assert!(teasing.matches(&q));
        q.feeling = Some(Feeling::Tired);
        assert!(!teasing.matches(&q));
        assert!(d.lines[1].matches(&q), "gentle lines stay available when tired");
        let mut rng = fastrand::Rng::with_seed(3);
        for _ in 0..30 {
            let mut used = UsedLines::default();
            assert_eq!(d.pick(&q, &mut used, day(1), &mut rng).map(|l| l.teasing), Some(false));
        }
    }

    #[test]
    fn level_window_drops_shy_lines_between_close_friends() {
        let d = dialogue(
            r#"
[[line]]
speaker = "giot"
ctx = "pet"
max_level = 2
text = "D... dạ, cảm ơn {ten}"
[[line]]
speaker = "giot"
ctx = "pet"
level = 3
text = "Xoa nữa đi mà~"
"#,
        );
        let (shy, close) = (&d.lines[0], &d.lines[1]);
        let at = |line: &Line, level| line.matches(&query(Ctx::Pet, level));
        assert_eq!([1, 2, 3, 4].map(|lv| at(shy, lv)), [true, true, false, false]);
        assert_eq!([1, 2, 3, 4].map(|lv| at(close, lv)), [false, false, true, true]);
    }

    #[test]
    fn every_filter_and_the_chapter_gate_must_pass() {
        let d = dialogue(
            r#"
[[line]]
speaker = "giot"
ctx = "remind"
mood = "sulky"
level = 2
text = "Hứ"
[[line]]
speaker = "giot"
ctx = "remind"
season = "tet"
text = "Chúc mừng năm mới"
[[line]]
speaker = "giot"
ctx = "app_react"
app = "ide"
text = "Code hoài, uống nước đi"
[[line]]
speaker = "giot"
ctx = "plant_intro"
plant = "cactus"
text = "Xương rồng nè"
[[line]]
speaker = "giot"
ctx = "morning_reply"
feeling = "okay"
text = "Bình thường là tốt rồi"
[[line]]
speaker = "giot"
ctx = "remind"
after_chapter = 8
weekday = "Mon"
time = "afternoon"
text = "Biển đẹp, mà uống nước còn đẹp hơn"
"#,
        );
        let [sulky, tet, ide, cactus, okay, sea] = [0, 1, 2, 3, 4, 5].map(|i| &d.lines[i]);

        let mut q = query(Ctx::Remind, 2);
        assert!(!sulky.matches(&q));
        q.mood = Mood::Sulky;
        assert!(sulky.matches(&q));
        q.speaker = CharacterId::CucDa;
        assert!(!sulky.matches(&q), "speaker must match");

        let mut q = query(Ctx::Remind, 1);
        assert!(!tet.matches(&q));
        q.season = SeasonFlags { tet: true, ..SeasonFlags::default() };
        assert!(tet.matches(&q));

        let mut q = query(Ctx::AppReact, 1);
        assert!(!ide.matches(&q), "a concrete filter never matches an unknown app");
        q.app = Some(AppCategory::Browser);
        assert!(!ide.matches(&q));
        q.app = Some(AppCategory::Ide);
        assert!(ide.matches(&q));

        let mut q = query(Ctx::PlantIntro, 1);
        q.plant = Some(PlantKind::Cactus);
        assert!(cactus.matches(&q));
        let mut q = query(Ctx::MorningReply, 1);
        assert!(!okay.matches(&q));
        q.feeling = Some(Feeling::Okay);
        assert!(okay.matches(&q));

        let mut q = query(Ctx::Remind, 4);
        q.weekday = Weekday::Mon;
        q.time = TimeSlot::Afternoon;
        assert!(!sea.matches(&q), "season-2 lines wait for chapter 8");
        q.chapter_told = Some(7);
        assert!(!sea.matches(&q));
        q.chapter_told = Some(8);
        assert!(sea.matches(&q));
        q.time = TimeSlot::EndOfDay;
        assert!(!sea.matches(&q));
    }

    #[test]
    fn specificity_counts_concrete_filters_and_the_current_tier() {
        let d = dialogue(
            r#"
[[line]]
speaker = "giot"
ctx = "remind"
text = "Chung chung"
[[line]]
speaker = "giot"
ctx = "remind"
level = 2
mood = "happy"
time = "morning"
weekday = "Fri"
text = "Sáng thứ Sáu vui ghê"
"#,
        );
        assert_eq!(d.lines[0].specificity(1), 1);
        assert_eq!(d.lines[0].specificity(3), 0);
        assert_eq!(d.lines[1].specificity(2), 4);
        assert_eq!(d.lines[1].specificity(4), 3);
    }

    #[test]
    fn pick_favors_targeted_lines_and_the_current_tier() {
        let d = dialogue(
            r#"
[[line]]
speaker = "giot"
ctx = "drank"
text = "Giỏi quá"
[[line]]
speaker = "giot"
ctx = "drank"
mood = "neutral"
text = "Ực ực, ngon ghê"
[[line]]
speaker = "giot"
ctx = "drank"
level = 3
text = "Đúng là bạn thân của tui"
"#,
        );
        let mut rng = fastrand::Rng::with_seed(42);
        let mut tally = |level: u8| {
            let mut counts = [0u32; 3];
            for _ in 0..3000 {
                let mut used = UsedLines::default();
                let pick = d.pick(&query(Ctx::Drank, level), &mut used, day(1), &mut rng).expect("drank line");
                counts[d.lines.iter().position(|l| l == pick).expect("picked from the set")] += 1;
            }
            counts
        };
        let at1 = tally(1);
        assert_eq!(at1[2], 0, "a level-3 line is never picked at level 1");
        assert!(at1[1] > at1[0], "targeted line (weight 7) beats generic (weight 4): {at1:?}");
        let at3 = tally(3);
        assert!(at3[2] > 2 * at3[0], "current-tier line (weight 4) beats a lower-tier generic one (weight 1): {at3:?}");
    }

    #[test]
    fn custom_lines_join_giot_reminders_once() {
        let mut d = dialogue(FIVE_REMINDS);
        let before = d.lines.len();
        d.add_custom(&["  Uống nước đi {ten} ơi  ".to_string(), "   ".to_string(), "Một".to_string(), "Uống nước đi {ten} ơi".to_string()]);
        assert_eq!(d.lines.len(), before + 1, "blank and duplicate custom lines are skipped");
        let custom = d.lines.last().expect("custom line");
        assert_eq!(custom.text, "Uống nước đi {ten} ơi");
        assert!(custom.matches(&query(Ctx::Remind, 1)) && custom.matches(&query(Ctx::Remind, 4)));
    }

    fn vars(ten: &str) -> Vars {
        Vars { ten: ten.to_string(), ..Vars::default() }
    }

    #[test]
    fn expand_rows() {
        let counts = Vars { ten: "cậu".into(), ly: Some(3), muc_tieu: Some(8), so_ngay: None, nick: Some("Lan".into()) };
        let rows: &[(&str, &Vars, &str)] = &[
            ("Ê... {ten} uống nước chưa đó?", &vars("bạn"), "Ê... bạn uống nước chưa đó?"),
            ("{ten} ơi, uống nước nè!", &vars("đại ca"), "Đại ca ơi, uống nước nè!"),
            ("Giỏi ghê! {ten} đó nha", &vars("sếp"), "Giỏi ghê! Sếp đó nha"),
            ("Xong rồi. {ten} nghỉ chút", &vars("cậu"), "Xong rồi. Cậu nghỉ chút"),
            ("Hả? {ten} hả", &vars("bạn"), "Hả? Bạn hả"),
            ("Hihi~ {ten} dễ thương", &vars("bạn"), "Hihi~ Bạn dễ thương"),
            ("Ơ.. {ten} kìa", &vars("bạn"), "Ơ.. bạn kìa"),
            ("Ok.{ten}", &vars("bạn"), "Ok.bạn"),
            ("Nè {ten}, {ly}/{muc_tieu} ly rồi", &counts, "Nè cậu, 3/8 ly rồi"),
            ("Chủ tui {nick} uống {ly} ly", &counts, "Chủ tui Lan uống 3 ly"),
            ("{so_ngay} ngày rồi", &counts, "{so_ngay} ngày rồi"),
            ("{abc} {ten} {ten", &vars("bạn"), "{abc} bạn {ten"),
            ("Chào {ten}", &vars("Minh"), "Chào Minh"),
            ("{ten} giỏi", &vars("minh"), "Minh giỏi"),
            ("Chào {ten}!", &vars("   "), "Chào bạn!"),
            ("Ca\u{301} {ten}", &Vars { ten: "{ly}".into(), ly: Some(5), ..Vars::default() }, "Cá {ly}"),
        ];
        for (text, v, want) in rows {
            assert_eq!(expand(text, v), *want, "expand({text:?})");
        }
    }

    #[test]
    fn expand_output_is_nfc() {
        let decomposed = "Uo\u{302}\u{301}ng nu\u{31b}o\u{31b}\u{301}c";
        assert_eq!(expand(decomposed, &vars("bạn")), "Uống nước");
        assert_eq!(expand("{ten} ơi", &vars("a\u{302}\u{301}y")), "Ấy ơi");
    }

    #[test]
    fn split_keeps_short_text_whole_and_drops_blank() {
        assert_eq!(split_bubbles("Uống nước nha!", 60), vec!["Uống nước nha!".to_string()]);
        assert!(split_bubbles("  \n ", 60).is_empty());
        assert_eq!(split_bubbles("Một.  Hai!\nBa?", 60), vec!["Một. Hai! Ba?".to_string()]);
    }

    #[test]
    fn split_prefers_sentence_boundaries() {
        let a = "Hôm nay trời nóng quá trời luôn đó nha bạn ơi.";
        let b = "Uống thêm một ly nước mát cho đỡ mệt nè!";
        let c = "Tui đợi.";
        let text = format!("{a} {b} {c}");
        assert_eq!(split_bubbles(&text, 60), vec![a.to_string(), format!("{b} {c}")]);
    }

    #[test]
    fn split_breaks_long_sentences_at_words_and_long_words_by_chars() {
        let long = "một hai ba bốn năm sáu bảy tám chín mười mười một mười hai mười ba mười bốn mười lăm";
        let parts = split_bubbles(long, 20);
        assert!(parts.len() > 1);
        assert!(parts.iter().all(|p| p.chars().count() <= 20), "{parts:?}");
        assert_eq!(parts.join(" "), long, "no word is cut or lost");

        let word = "x".repeat(25);
        assert_eq!(split_bubbles(&format!("{word} hi"), 10), vec!["x".repeat(10), "x".repeat(10), "xxxxx hi".to_string()]);
        assert_eq!(split_bubbles("ấấấ", 2), vec!["ấấ".to_string(), "ấ".to_string()], "chunks count chars, not bytes");
    }

    #[test]
    fn time_slots_follow_the_shift() {
        let cfg = ScheduleConfig::default();
        let slot = |h, m| time_slot(&cfg, TimeOfDay::hm(h, m));
        assert_eq!(slot(7, 0), TimeSlot::Morning);
        assert_eq!(slot(11, 59), TimeSlot::Morning);
        assert_eq!(slot(12, 0), TimeSlot::AfterLunch);
        assert_eq!(slot(13, 59), TimeSlot::AfterLunch);
        assert_eq!(slot(14, 0), TimeSlot::Afternoon);
        assert_eq!(slot(16, 44), TimeSlot::Afternoon);
        assert_eq!(slot(16, 45), TimeSlot::EndOfDay);
        assert_eq!(slot(20, 0), TimeSlot::EndOfDay);

        let no_lunch = ScheduleConfig { lunch_start: TimeOfDay::hm(8, 0), lunch_end: TimeOfDay::hm(8, 0), ..ScheduleConfig::default() };
        assert_eq!(time_slot(&no_lunch, TimeOfDay::hm(9, 0)), TimeSlot::Morning);
        assert_eq!(time_slot(&no_lunch, TimeOfDay::hm(12, 44)), TimeSlot::Morning, "08:00-17:30 splits at 12:45");
        assert_eq!(time_slot(&no_lunch, TimeOfDay::hm(12, 45)), TimeSlot::Afternoon);

        let late_shift = ScheduleConfig {
            start: TimeOfDay::hm(13, 0),
            end: TimeOfDay::hm(21, 0),
            lunch_start: TimeOfDay::hm(13, 0),
            lunch_end: TimeOfDay::hm(13, 0),
            ..ScheduleConfig::default()
        };
        let late = |h, m| time_slot(&late_shift, TimeOfDay::hm(h, m));
        assert_eq!(late(13, 0), TimeSlot::Morning, "a shift starting after noon still has a first half");
        assert_eq!(late(16, 59), TimeSlot::Morning);
        assert_eq!(late(17, 0), TimeSlot::Afternoon);
        assert_eq!(late(20, 14), TimeSlot::Afternoon);
        assert_eq!(late(20, 15), TimeSlot::EndOfDay);
        assert!((13..21).all(|h| late(h, 30) != TimeSlot::AfterLunch), "no lunch, no after_lunch slot");

        let short = ScheduleConfig { end: TimeOfDay::hm(13, 30), ..ScheduleConfig::default() };
        assert_eq!(time_slot(&short, TimeOfDay::hm(13, 0)), TimeSlot::EndOfDay, "end of shift wins over after lunch");
        assert_eq!(time_slot(&short, TimeOfDay::hm(12, 30)), TimeSlot::AfterLunch);
    }

    #[test]
    fn app_categories_from_exe_names() {
        let rows = [
            ("code.exe", Some(AppCategory::Ide)),
            ("notepad++.exe", Some(AppCategory::Ide)),
            ("WindowsTerminal.exe", Some(AppCategory::Terminal)),
            ("EXCEL.EXE", Some(AppCategory::Spreadsheet)),
            ("acrord32.exe", Some(AppCategory::Document)),
            ("powerpnt.exe", Some(AppCategory::Slides)),
            ("browser.exe", Some(AppCategory::Browser)),
            (r"C:\Program Files\Zalo\Zalo.exe", Some(AppCategory::Chat)),
            ("figma.exe", Some(AppCategory::Design)),
            ("ms-teams.exe", Some(AppCategory::Meeting)),
            ("explorer.exe", None),
            ("", None),
            ("code", None),
        ];
        for (exe, want) in rows {
            assert_eq!(app_category(exe), want, "{exe}");
        }
    }
}
