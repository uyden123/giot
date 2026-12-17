//! Achievements: the closed catalog, the lifetime counters they read, and the pure check that says which ones a `Memory` has earned.
//! Names stay hidden in the collection menu until earned; the hints say what to do without spoiling the gesture.
//! Pure: `earned` reads a `Memory` and the schedule config and writes nothing; `Memory::record_achievement` stores the result.

use crate::character::accessory::AccessoryKind;
use crate::config::ScheduleConfig;
use crate::easter::EasterEgg;
use crate::garden::PlantKind;
use crate::memory::Memory;
use crate::minigame::GameId;
use crate::relationship;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Achievement {
    #[serde(rename = "first_cup")]
    FirstCup,
    #[serde(rename = "streak_7")]
    Streak7,
    #[serde(rename = "streak_30")]
    Streak30,
    #[serde(rename = "goal_days_10")]
    GoalDays10,
    #[serde(rename = "first_harvest")]
    FirstHarvest,
    #[serde(rename = "harvest_10")]
    Harvest10,
    #[serde(rename = "all_plants")]
    AllPlants,
    #[serde(rename = "secret_plant")]
    SecretPlant,
    #[serde(rename = "golden_fruit")]
    GoldenFruit,
    #[serde(rename = "pet_fan")]
    PetFan,
    #[serde(rename = "poke_master")]
    PokeMaster,
    #[serde(rename = "tickler")]
    Tickler,
    #[serde(rename = "spin_fan")]
    SpinFan,
    #[serde(rename = "wheel_fan")]
    WheelFan,
    #[serde(rename = "thrower")]
    Thrower,
    #[serde(rename = "garden_helper")]
    GardenHelper,
    #[serde(rename = "bee_friend")]
    BeeFriend,
    #[serde(rename = "gamer")]
    Gamer,
    #[serde(rename = "game_master")]
    GameMaster,
    #[serde(rename = "champion")]
    Champion,
    #[serde(rename = "hider_5")]
    Hider5,
    #[serde(rename = "event_watcher")]
    EventWatcher,
    #[serde(rename = "egg_hunter_5")]
    EggHunter5,
    #[serde(rename = "egg_hunter_15")]
    EggHunter15,
    #[serde(rename = "egg_complete")]
    EggComplete,
    #[serde(rename = "best_friend")]
    BestFriend,
    #[serde(rename = "prankster")]
    Prankster,
    #[serde(rename = "good_neighbor")]
    GoodNeighbor,
    #[serde(rename = "shared_harvest")]
    SharedHarvest,
}

impl Achievement {
    pub const ALL: [Achievement; 29] = [Achievement::FirstCup, Achievement::Streak7, Achievement::Streak30, Achievement::GoalDays10, Achievement::FirstHarvest, Achievement::Harvest10, Achievement::AllPlants, Achievement::SecretPlant, Achievement::GoldenFruit, Achievement::PetFan, Achievement::PokeMaster, Achievement::Tickler, Achievement::SpinFan, Achievement::WheelFan, Achievement::Thrower, Achievement::GardenHelper, Achievement::BeeFriend, Achievement::Gamer, Achievement::GameMaster, Achievement::Champion, Achievement::Hider5, Achievement::EventWatcher, Achievement::EggHunter5, Achievement::EggHunter15, Achievement::EggComplete, Achievement::BestFriend, Achievement::Prankster, Achievement::GoodNeighbor, Achievement::SharedHarvest];

    pub fn as_str(self) -> &'static str {
        match self {
            Achievement::FirstCup => "first_cup",
            Achievement::Streak7 => "streak_7",
            Achievement::Streak30 => "streak_30",
            Achievement::GoalDays10 => "goal_days_10",
            Achievement::FirstHarvest => "first_harvest",
            Achievement::Harvest10 => "harvest_10",
            Achievement::AllPlants => "all_plants",
            Achievement::SecretPlant => "secret_plant",
            Achievement::GoldenFruit => "golden_fruit",
            Achievement::PetFan => "pet_fan",
            Achievement::PokeMaster => "poke_master",
            Achievement::Tickler => "tickler",
            Achievement::SpinFan => "spin_fan",
            Achievement::WheelFan => "wheel_fan",
            Achievement::Thrower => "thrower",
            Achievement::GardenHelper => "garden_helper",
            Achievement::BeeFriend => "bee_friend",
            Achievement::Gamer => "gamer",
            Achievement::GameMaster => "game_master",
            Achievement::Champion => "champion",
            Achievement::Hider5 => "hider_5",
            Achievement::EventWatcher => "event_watcher",
            Achievement::EggHunter5 => "egg_hunter_5",
            Achievement::EggHunter15 => "egg_hunter_15",
            Achievement::EggComplete => "egg_complete",
            Achievement::BestFriend => "best_friend",
            Achievement::Prankster => "prankster",
            Achievement::GoodNeighbor => "good_neighbor",
            Achievement::SharedHarvest => "shared_harvest",
        }
    }

    pub fn parse(s: &str) -> Option<Achievement> {
        Achievement::ALL.into_iter().find(|a| a.as_str() == s)
    }

    /// Shown in the collection once earned.
    pub fn title_vi(self) -> &'static str {
        match self {
            Achievement::FirstCup => "Ly đầu tiên",
            Achievement::Streak7 => "Bảy ngày liền",
            Achievement::Streak30 => "Ba mươi ngày liền",
            Achievement::GoalDays10 => "Mười ngày đủ nước",
            Achievement::FirstHarvest => "Quả đầu mùa",
            Achievement::Harvest10 => "Nhà nông nhí",
            Achievement::AllPlants => "Vườn đủ loại",
            Achievement::SecretPlant => "Cây bí mật",
            Achievement::GoldenFruit => "Quả vàng",
            Achievement::PetFan => "Bàn tay dịu dàng",
            Achievement::PokeMaster => "Ngón tay tinh nghịch",
            Achievement::Tickler => "Cù lét",
            Achievement::SpinFan => "Quay quay quay",
            Achievement::WheelFan => "Thổi bóng",
            Achievement::Thrower => "Tay ném giỏi",
            Achievement::GardenHelper => "Người giúp vườn",
            Achievement::BeeFriend => "Bạn của ong bướm",
            Achievement::Gamer => "Chơi hết mình",
            Achievement::GameMaster => "Đủ mười trò",
            Achievement::Champion => "Nhà vô địch",
            Achievement::Hider5 => "Thám tử",
            Achievement::EventWatcher => "Khán giả quen",
            Achievement::EggHunter5 => "Thợ săn bí mật",
            Achievement::EggHunter15 => "Thợ săn lành nghề",
            Achievement::EggComplete => "Không còn bí mật",
            Achievement::BestFriend => "Tri kỷ",
            Achievement::Prankster => "Cây hài văn phòng",
            Achievement::GoodNeighbor => "Hàng xóm thân thiết",
            Achievement::SharedHarvest => "Vườn chung",
        }
    }

    /// Shown (instead of the title) while it is not earned yet.
    pub fn hint_vi(self) -> &'static str {
        match self {
            Achievement::FirstCup => "Uống ly nước đầu tiên cùng Giọt",
            Achievement::Streak7 => "Đạt mục tiêu bảy ngày làm việc liền",
            Achievement::Streak30 => "Đạt mục tiêu ba mươi ngày làm việc liền",
            Achievement::GoalDays10 => "Đủ mục tiêu trong mười ngày",
            Achievement::FirstHarvest => "Hái quả đầu tiên trong vườn",
            Achievement::Harvest10 => "Hái mười quả",
            Achievement::AllPlants => "Hái ít nhất một quả của mọi loại cây thường",
            Achievement::SecretPlant => "Tìm ra một loại cây bí mật",
            Achievement::GoldenFruit => "Hái một quả vàng hiếm",
            Achievement::PetFan => "Xoa đầu Giọt thật nhiều lần",
            Achievement::PokeMaster => "Chọc Giọt ba trăm lần",
            Achievement::Tickler => "Cù Giọt cười bò ra",
            Achievement::SpinFan => "Bấm đúp vào Giọt nhiều lần",
            Achievement::WheelFan => "Lăn chuột trên Giọt thật nhiều",
            Achievement::Thrower => "Ném Giọt đi nhiều lần",
            Achievement::GardenHelper => "Bắt sâu và nhổ cỏ giúp cây",
            Achievement::BeeFriend => "Đón khách ghé vườn nhiều lần",
            Achievement::Gamer => "Chơi mười ván trò chơi",
            Achievement::GameMaster => "Chơi thử cả mười trò chơi",
            Achievement::Champion => "Thắng nhiều ván trò chơi",
            Achievement::Hider5 => "Tìm thấy Giọt năm lần khi trốn tìm",
            Achievement::EventWatcher => "Xem Giọt chơi một mình nhiều lần",
            Achievement::EggHunter5 => "Tìm năm bí mật",
            Achievement::EggHunter15 => "Tìm mười lăm bí mật",
            Achievement::EggComplete => "Tìm mọi bí mật",
            Achievement::BestFriend => "Trở thành tri kỷ của Giọt",
            Achievement::Prankster => "Trêu đồng nghiệp thật nhiều lần",
            Achievement::GoodNeighbor => "Cho Giọt sang nhà đồng nghiệp chơi vài lần",
            Achievement::SharedHarvest => "Cùng đồng nghiệp hái một cây chung",
        }
    }

    /// A permanent accessory unlocked with it (`Memory::unlock_accessory`).
    pub fn reward(self) -> Option<AccessoryKind> {
        match self {
            Achievement::Streak30 => Some(AccessoryKind::FlowerCrown),
            Achievement::GameMaster => Some(AccessoryKind::Cap),
            Achievement::EggHunter15 => Some(AccessoryKind::Headphones),
            Achievement::EggComplete => Some(AccessoryKind::Halo),
            _ => None,
        }
    }
}

/// The lifetime counters achievements and count eggs read. Every field is a saturating count; `#[serde(default)]` keeps old files loading.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Counters {
    pub pokes: u32,
    pub pets: u32,
    pub wheel_notches: u32,
    pub throws: u32,
    pub double_clicks: u32,
    pub tickles: u32,
    /// Plant rubs and flicks on the garden layer.
    pub plant_touches: u32,
    pub weeds_pulled: u32,
    pub pests_flicked: u32,
    /// Friends (bee, ladybug, snail) welcomed in the garden.
    pub friends_met: u32,
    pub games_played: u32,
    pub games_won: u32,
    /// Random events watched to the end.
    pub events_seen: u32,
    /// Quests completed (daily and weekly).
    pub quests_done: u32,
    /// Fun facts told and the ones answered with [Hay quá!].
    pub facts_told: u32,
    pub facts_liked: u32,
    /// Performances Giọt gave (tray or ambient).
    pub performances: u32,
    /// Pomodoro focus rounds completed.
    pub pomodoros: u32,
    /// The ten 0.2.0 mouse gestures together (`interaction::Gesture::TripleClick` .. `HeadRest`).
    pub fun_gestures: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Counter {
    Pokes,
    Pets,
    WheelNotches,
    Throws,
    DoubleClicks,
    Tickles,
    PlantTouches,
    WeedsPulled,
    PestsFlicked,
    FriendsMet,
    GamesPlayed,
    GamesWon,
    EventsSeen,
    QuestsDone,
    FactsTold,
    FactsLiked,
    Performances,
    Pomodoros,
    FunGestures,
}

impl Counters {
    pub fn get(&self, c: Counter) -> u32 {
        match c {
            Counter::Pokes => self.pokes,
            Counter::Pets => self.pets,
            Counter::WheelNotches => self.wheel_notches,
            Counter::Throws => self.throws,
            Counter::DoubleClicks => self.double_clicks,
            Counter::Tickles => self.tickles,
            Counter::PlantTouches => self.plant_touches,
            Counter::WeedsPulled => self.weeds_pulled,
            Counter::PestsFlicked => self.pests_flicked,
            Counter::FriendsMet => self.friends_met,
            Counter::GamesPlayed => self.games_played,
            Counter::GamesWon => self.games_won,
            Counter::EventsSeen => self.events_seen,
            Counter::QuestsDone => self.quests_done,
            Counter::FactsTold => self.facts_told,
            Counter::FactsLiked => self.facts_liked,
            Counter::Performances => self.performances,
            Counter::Pomodoros => self.pomodoros,
            Counter::FunGestures => self.fun_gestures,
        }
    }

    /// Saturating add; the only writer (`Memory::bump` calls it).
    pub fn add(&mut self, c: Counter, n: u32) {
        let slot = match c {
            Counter::Pokes => &mut self.pokes,
            Counter::Pets => &mut self.pets,
            Counter::WheelNotches => &mut self.wheel_notches,
            Counter::Throws => &mut self.throws,
            Counter::DoubleClicks => &mut self.double_clicks,
            Counter::Tickles => &mut self.tickles,
            Counter::PlantTouches => &mut self.plant_touches,
            Counter::WeedsPulled => &mut self.weeds_pulled,
            Counter::PestsFlicked => &mut self.pests_flicked,
            Counter::FriendsMet => &mut self.friends_met,
            Counter::GamesPlayed => &mut self.games_played,
            Counter::GamesWon => &mut self.games_won,
            Counter::EventsSeen => &mut self.events_seen,
            Counter::QuestsDone => &mut self.quests_done,
            Counter::FactsTold => &mut self.facts_told,
            Counter::FactsLiked => &mut self.facts_liked,
            Counter::Performances => &mut self.performances,
            Counter::Pomodoros => &mut self.pomodoros,
            Counter::FunGestures => &mut self.fun_gestures,
        };
        *slot = slot.saturating_add(n);
    }
}

/// Thresholds the counter-based achievements use (the rest read `Memory` directly).
pub const PET_FAN_PETS: u32 = 50;
pub const POKE_MASTER_POKES: u32 = 300;
pub const TICKLER_TICKLES: u32 = 10;
pub const SPIN_FAN_DOUBLE_CLICKS: u32 = 20;
pub const WHEEL_FAN_NOTCHES: u32 = 200;
pub const THROWER_THROWS: u32 = 25;
pub const GARDEN_HELPER_ACTS: u32 = 20;
pub const BEE_FRIEND_VISITS: u32 = 10;
pub const GAMER_GAMES: u32 = 10;
pub const CHAMPION_WINS: u32 = 20;
pub const HIDER_WINS: u32 = 5;
pub const EVENT_WATCHER_EVENTS: u32 = 30;
pub const GOAL_DAYS_TARGET: u32 = 10;
pub const HARVEST_TARGET: u32 = 10;
pub const EGG_HUNTER_5_EGGS: usize = 5;
pub const EGG_HUNTER_15_EGGS: usize = 15;
pub const PRANKSTER_TEASES: u32 = 20;
pub const GOOD_NEIGHBOR_VISITS: u32 = 5;

/// Every achievement `memory` has earned right now (earned ones included); the caller keeps only the new ones with
/// `Memory::record_achievement`. Reads `memory.cups.total`, `current_streak`, goal days in `cups.history`, `garden.basket`,
/// `garden.secrets`, `collection.counters`, per-game plays in `games`, `hide.user_wins`, found eggs and the level.
pub fn earned(memory: &Memory, cfg: &ScheduleConfig) -> Vec<Achievement> {
    let counters = &memory.collection.counters;
    let streak = memory.current_streak(cfg);
    let goal_days = goal_days(memory);
    let harvested: u32 = memory.garden.basket.iter().map(|e| e.count).sum();
    let every_common_plant = PlantKind::ALL
        .into_iter()
        .filter(|p| !p.is_secret() && !p.tet_only())
        .all(|plant| memory.garden.basket.iter().any(|e| e.plant == plant && e.count > 0));
    let gardening = counters.weeds_pulled.saturating_add(counters.pests_flicked);
    let eggs = memory.collection.eggs.len();
    Achievement::ALL
        .into_iter()
        .filter(|a| match a {
            Achievement::FirstCup => memory.cups.total >= 1,
            Achievement::Streak7 => streak >= 7,
            Achievement::Streak30 => streak >= 30,
            Achievement::GoalDays10 => goal_days >= GOAL_DAYS_TARGET,
            Achievement::FirstHarvest => harvested >= 1,
            Achievement::Harvest10 => harvested >= HARVEST_TARGET,
            Achievement::AllPlants => every_common_plant,
            Achievement::SecretPlant => !memory.garden.secrets.is_empty(),
            Achievement::GoldenFruit => memory.garden.basket.iter().any(|e| e.golden > 0),
            Achievement::PetFan => counters.pets >= PET_FAN_PETS,
            Achievement::PokeMaster => counters.pokes >= POKE_MASTER_POKES,
            Achievement::Tickler => counters.tickles >= TICKLER_TICKLES,
            Achievement::SpinFan => counters.double_clicks >= SPIN_FAN_DOUBLE_CLICKS,
            Achievement::WheelFan => counters.wheel_notches >= WHEEL_FAN_NOTCHES,
            Achievement::Thrower => counters.throws >= THROWER_THROWS,
            Achievement::GardenHelper => gardening >= GARDEN_HELPER_ACTS,
            Achievement::BeeFriend => counters.friends_met >= BEE_FRIEND_VISITS,
            Achievement::Gamer => counters.games_played >= GAMER_GAMES,
            Achievement::GameMaster => memory.games.distinct_played() >= GameId::ALL.len(),
            Achievement::Champion => counters.games_won >= CHAMPION_WINS,
            Achievement::Hider5 => memory.hide.user_wins >= HIDER_WINS,
            Achievement::EventWatcher => counters.events_seen >= EVENT_WATCHER_EVENTS,
            Achievement::EggHunter5 => eggs >= EGG_HUNTER_5_EGGS,
            Achievement::EggHunter15 => eggs >= EGG_HUNTER_15_EGGS,
            Achievement::EggComplete => EasterEgg::ALL.iter().all(|egg| memory.collection.eggs.contains(egg)),
            Achievement::BestFriend => relationship::level_for(memory.profile.affection) >= relationship::MAX_LEVEL,
            Achievement::Prankster => memory.coworker.teases_sent >= PRANKSTER_TEASES,
            Achievement::GoodNeighbor => memory.coworker.visits_out >= GOOD_NEIGHBOR_VISITS,
            Achievement::SharedHarvest => memory.coworker.tree_harvests >= 1,
        })
        .collect()
}

/// Archived days that met their goal, plus the running day when it already does.
fn goal_days(memory: &Memory) -> u32 {
    let met = |cups: u32, goal: u32| cups >= goal.max(1);
    let archived = memory.cups.history.iter().filter(|r| met(r.cups, r.goal)).count();
    let running = memory.cups.date.is_some_and(|date| memory.cups.history.iter().all(|r| r.date != date)) && met(memory.cups.today, memory.cups.goal);
    u32::try_from(archived).unwrap_or(u32::MAX).saturating_add(u32::from(running))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_names_round_trip_and_are_unique() {
        for (i, a) in Achievement::ALL.into_iter().enumerate() {
            assert_eq!(Achievement::parse(a.as_str()), Some(a));
            assert!(Achievement::ALL[i + 1..].iter().all(|o| o.as_str() != a.as_str()));
            assert!(!a.title_vi().is_empty() && !a.hint_vi().is_empty());
        }
    }

    #[test]
    fn counters_saturate() {
        let mut c = Counters::default();
        c.add(Counter::Pokes, u32::MAX);
        c.add(Counter::Pokes, 5);
        assert_eq!(c.get(Counter::Pokes), u32::MAX);
        assert_eq!(c.get(Counter::Pets), 0);
    }
}
