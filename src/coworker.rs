//! Coworker play over the LAN (docs/arch/architecture.md § Hàng xóm): teasing a neighbor's Giọt, sending Giọt over for a visit,
//! and a tree the room raises together. Pure: the wire format of the 0.3.0 social datagrams and their strict decode, the shared
//! tree (one grow-only counter per member, merged by max so copies that drifted apart always agree again), and the per-sender gate.
//! Every datagram decoded here is untrusted; `lan::Neighbors::accept_social` only hands over ones from a known, online neighbor.

use crate::garden::{GardenStage, PlantKind};
use crate::lan::{received_nick, sanitize_text, wire_nick, wire_number, Reject, MAGIC};
use crate::time::Date;
use crate::tuning::{LAN_MAX_PACKET_BYTES, NICK_MAX_CHARS};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

/// Social datagrams carry version 2; status packets stay on `lan::PROTOCOL_VERSION` (1), so 0.2.0 neighbors keep seeing us.
pub const SOCIAL_VERSION: u8 = 2;
/// The `to` field of a datagram meant for every neighbor in the room (the shared tree's state).
pub const EVERYONE: &str = "*";
/// The prefix that routes a datagram to `decode_social` instead of the status decoder.
pub const SOCIAL_PREFIX: &[u8] = b"GIOT|2|";
/// People in one shared tree (the owner included).
pub const TREE_MEMBERS_MAX: usize = 6;
/// Highest per-member watering count on the wire.
pub const TREE_WATER_MAX: u32 = 99_999;
/// Waterings in one season of the shared tree: at this many the tree is picked and the next one sown (0.3.1).
pub const TREE_CYCLE: u32 = 100;
/// Waterings into the season at which the shared tree reaches each `GardenStage` (seed .. fruit); fruit hangs until `TREE_CYCLE`.
pub const TREE_STAGE_AT: [u32; 7] = [0, 6, 15, 30, 50, 70, 85];
/// What a new shared tree, and each season after it, may grow: plants every level can grow.
pub const TREE_PLANTS: [PlantKind; 8] =
    [PlantKind::Orange, PlantKind::Apple, PlantKind::Mango, PlantKind::Sunflower, PlantKind::Tomato, PlantKind::Strawberry, PlantKind::PeachBlossom, PlantKind::Watermelon];
/// Invitations we remember (nicknames allowed to join our tree).
pub const INVITED_MAX: usize = 8;
/// Social datagrams one sender may land on us in `GATE_WINDOW_MS`; the rest are dropped quietly. The shared tree's gossip
/// (once a minute) does not count: only acts aimed at us (teases, visits, invitations) do. Room for five teases (one per
/// `TEASE_COOLDOWN_MS`), a visit and an invitation.
pub const GATE_PER_SENDER: usize = 8;
pub const GATE_WINDOW_MS: u64 = 10 * 60 * 1000;
/// Our own tease to the same neighbor at most this often.
pub const TEASE_COOLDOWN_MS: u64 = 2 * 60 * 1000;
/// How long Giọt stays at a neighbor's before coming home.
pub const VISIT_AWAY_MS: u64 = 10 * 60 * 1000;
/// A coworker show that arrives this close before a due reminder waits for it (0.3.3: was five minutes on each side, which
/// held a tease back for minutes).
pub const SOCIAL_REMIND_LEAD_S: i64 = 60;
/// Chance per LAN tick (30 s) that Giọt sneaks off to tease someone on its own; at most once a day.
pub const AUTO_TEASE_CHANCE: f64 = 1.0 / 240.0;

/// The four teases a player (or Giọt on its own) can send.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeaseKind {
    Pillow,
    Splash,
    Tickle,
    Plane,
}

impl TeaseKind {
    pub const ALL: [TeaseKind; 4] = [TeaseKind::Pillow, TeaseKind::Splash, TeaseKind::Tickle, TeaseKind::Plane];

    pub fn as_str(self) -> &'static str {
        match self {
            TeaseKind::Pillow => "pillow",
            TeaseKind::Splash => "splash",
            TeaseKind::Tickle => "tickle",
            TeaseKind::Plane => "plane",
        }
    }

    pub fn parse(s: &str) -> Option<TeaseKind> {
        TeaseKind::ALL.into_iter().find(|k| k.as_str() == s)
    }

    pub fn index(self) -> usize {
        TeaseKind::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }

    /// Button and menu label.
    pub fn label_vi(self) -> &'static str {
        match self {
            TeaseKind::Pillow => "Ném gối",
            TeaseKind::Splash => "Té nước",
            TeaseKind::Tickle => "Cù lét",
            TeaseKind::Plane => "Máy bay giấy",
        }
    }

    /// What the teased Giọt says.
    pub fn received_vi(self, from: &str) -> String {
        match self {
            TeaseKind::Pillow => format!("Á! {from} vừa ném gối trúng Giọt!"),
            TeaseKind::Splash => format!("Ướt hết rồi! {from} vừa té nước Giọt nè!"),
            TeaseKind::Tickle => format!("Hihi nhột quá! {from} lẻn sang cù lét Giọt!"),
            TeaseKind::Plane => format!("Máy bay giấy của {from} bay tới, ghi: \"Uống nước chưa đó?\""),
        }
    }

    /// What our Giọt says after sending it.
    pub fn sent_vi(self, to: &str) -> String {
        match self {
            TeaseKind::Pillow => format!("Giọt vừa ném gối sang chỗ {to} rồi, hihi!"),
            TeaseKind::Splash => format!("Giọt vừa té nước {to} một phát!"),
            TeaseKind::Tickle => format!("Giọt lẻn sang cù lét {to} xong rồi!"),
            TeaseKind::Plane => format!("Máy bay giấy đã bay sang chỗ {to}!"),
        }
    }

    /// What Giọt says when it went off on its own.
    pub fn auto_vi(self, to: &str) -> String {
        format!("Suỵt! Giọt vừa tự đi chọc {to} một cái. {}", self.sent_vi(to))
    }
}

/// One member's share of the shared tree.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeMember {
    pub nick: String,
    pub waterings: u32,
}

/// A tree the room raises together: every member keeps a copy; each copy grows only its own counter and takes the max of the others'.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SharedTree {
    /// Who planted it; with `seed` it names the tree.
    pub owner: String,
    pub seed: u32,
    pub plant: PlantKind,
    pub members: Vec<TreeMember>,
}

impl SharedTree {
    pub fn new(owner: &str, seed: u32, plant: PlantKind) -> SharedTree {
        SharedTree { owner: owner.to_string(), seed, plant, members: vec![TreeMember { nick: owner.to_string(), waterings: 0 }] }
    }

    pub fn same(&self, owner: &str, seed: u32) -> bool {
        self.owner == owner && self.seed == seed
    }

    pub fn has(&self, nick: &str) -> bool {
        self.members.iter().any(|m| m.nick == nick)
    }

    pub fn total(&self) -> u32 {
        self.members.iter().fold(0u32, |sum, m| sum.saturating_add(m.waterings))
    }

    /// Seasons already picked: every member's copy counts the same, so every copy harvests at the same watering.
    pub fn seasons(&self) -> u32 {
        self.total() / TREE_CYCLE
    }

    /// Waterings into the current season.
    fn within(&self) -> u32 {
        self.total() % TREE_CYCLE
    }

    /// The plant of season `n`: the first is the one planted, the next ones follow from the tree's seed, the same on every copy.
    pub fn plant_of(&self, season: u32) -> PlantKind {
        if season == 0 {
            return self.plant;
        }
        let h = self.seed.wrapping_mul(0x9E37_79B1).wrapping_add(season.wrapping_mul(0x85EB_CA6B)).rotate_left(13);
        TREE_PLANTS[h as usize % TREE_PLANTS.len()]
    }

    /// The plant growing now.
    pub fn plant_now(&self) -> PlantKind {
        self.plant_of(self.seasons())
    }

    pub fn stage(&self) -> GardenStage {
        let within = self.within();
        let i = TREE_STAGE_AT.iter().rposition(|at| within >= *at).unwrap_or(0);
        GardenStage::ALL[i]
    }

    /// (waterings into the current stage, waterings it needs); at fruit, toward the harvest.
    pub fn progress(&self) -> (u32, u32) {
        let i = GardenStage::ALL.iter().position(|s| *s == self.stage()).unwrap_or(0);
        let next = TREE_STAGE_AT.get(i + 1).copied().unwrap_or(TREE_CYCLE);
        (self.within() - TREE_STAGE_AT[i], next - TREE_STAGE_AT[i])
    }

    /// The growth value the plant renderer takes (0.0 seed .. 6.0 fruit), smooth between stages.
    pub fn growth(&self) -> f32 {
        let i = GardenStage::ALL.iter().position(|s| *s == self.stage()).unwrap_or(0);
        if i >= 6 {
            return 6.0;
        }
        let (into, need) = self.progress();
        i as f32 + into as f32 / need.max(1) as f32
    }

    /// One watering by `nick` (a member, or a newcomer while there is room); false when it could not count.
    pub fn water(&mut self, nick: &str) -> bool {
        if let Some(m) = self.members.iter_mut().find(|m| m.nick == nick) {
            m.waterings = m.waterings.saturating_add(1).min(TREE_WATER_MAX);
            return true;
        }
        if self.members.len() < TREE_MEMBERS_MAX {
            self.members.push(TreeMember { nick: nick.to_string(), waterings: 1 });
            return true;
        }
        false
    }

    /// Takes the larger count of every member both copies know; members only the other copy knows join when `may_join` says so (and there is room). True when anything changed.
    pub fn merge(&mut self, other: &SharedTree, may_join: impl Fn(&str) -> bool) -> bool {
        if !self.same(&other.owner, other.seed) {
            return false;
        }
        let mut changed = false;
        for m in &other.members {
            let room = self.members.len() < TREE_MEMBERS_MAX;
            match self.members.iter_mut().find(|mine| mine.nick == m.nick) {
                Some(mine) if m.waterings > mine.waterings => {
                    mine.waterings = m.waterings;
                    changed = true;
                }
                Some(_) => {}
                None if room && may_join(&m.nick) => {
                    self.members.push(m.clone());
                    changed = true;
                }
                None => {}
            }
        }
        changed
    }
}

/// What persists in memory.json (`Memory::coworker`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoworkerMemory {
    pub tree: Option<SharedTree>,
    /// Nicknames we invited to our tree: only they may join it.
    pub invited: Vec<String>,
    pub teases_sent: u32,
    pub teases_got: u32,
    pub visits_out: u32,
    /// The last day Giọt teased someone on its own.
    pub auto_tease_day: Option<Date>,
    /// Seasons of `tree` this copy has already picked (and paid); local, never on the wire.
    pub tree_harvested: u32,
    /// Shared-tree harvests over every tree (achievements).
    pub tree_harvests: u32,
    /// True from joining a tree (we hold only the invitation's empty copy) until the first copy from the room arrives: the
    /// seasons that copy already counts were picked before we came, so they set `tree_harvested` instead of being paid.
    pub tree_unsynced: bool,
    /// (owner, seed) of the tree we last left: its members still list us, and their gossip must not bring it back.
    pub left_tree: Option<(String, u32)>,
}

impl CoworkerMemory {
    pub fn invite(&mut self, nick: &str) {
        if !self.invited.iter().any(|n| n == nick) {
            self.invited.push(nick.to_string());
            if self.invited.len() > INVITED_MAX {
                self.invited.remove(0);
            }
        }
    }
}

/// The payload of a social datagram.
#[derive(Clone, Debug, PartialEq)]
pub enum SocialBody {
    Tease(TeaseKind),
    /// "Giọt của tui sang chơi nè": the receiver shows our Giọt as a visitor.
    Visit,
    /// Asks the receiver to join `owner`'s tree.
    TreeInvite { owner: String, seed: u32, plant: PlantKind },
    /// The sender's copy of the shared tree (to `EVERYONE`).
    Tree(SharedTree),
    /// The receiver of an invite already raises another tree.
    TreeBusy,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SocialMsg {
    pub from: String,
    /// A nickname or `EVERYONE`.
    pub to: String,
    pub body: SocialBody,
}

impl SocialMsg {
    /// True when `my_nick` (as configured) should act on it.
    pub fn for_me(&self, my_nick: &str) -> bool {
        self.to == EVERYONE || self.to == wire_nick(my_nick)
    }
}

/// `GIOT|2|room|from|to|kind|...`; nicknames go out as `lan::wire_nick`, so our own datagram always passes a neighbor's decode.
pub fn encode_social(room: &str, msg: &SocialMsg) -> String {
    let to = if msg.to == EVERYONE { EVERYONE.to_string() } else { wire_nick(&msg.to) };
    let mut line = format!("{MAGIC}|{SOCIAL_VERSION}|{room}|{}|{to}|", wire_nick(&msg.from));
    match &msg.body {
        SocialBody::Tease(kind) => line.push_str(&format!("tease|{}", kind.as_str())),
        SocialBody::Visit => line.push_str("visit"),
        SocialBody::TreeInvite { owner, seed, plant } => line.push_str(&format!("tree_invite|{}|{seed}|{}", wire_nick(owner), plant.as_str())),
        SocialBody::Tree(tree) => {
            line.push_str(&format!("tree|{}|{}|{}", wire_nick(&tree.owner), tree.seed, tree.plant.as_str()));
            for m in tree.members.iter().take(TREE_MEMBERS_MAX) {
                line.push_str(&format!("|{}|{}", wire_nick(&m.nick), m.waterings.min(TREE_WATER_MAX)));
            }
        }
        SocialBody::TreeBusy => line.push_str("tree_busy"),
    }
    line
}

fn number(field: &str, max: u32) -> Result<u32, Reject> {
    wire_number(field).filter(|n| *n <= max).ok_or(Reject::BadNumber)
}

/// Strict parse of an untrusted social datagram for `room`.
pub fn decode_social(bytes: &[u8], room: &str) -> Result<SocialMsg, Reject> {
    if bytes.len() > LAN_MAX_PACKET_BYTES {
        return Err(Reject::TooLong);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Reject::BadUtf8)?;
    let fields: Vec<&str> = text.split('|').collect();
    if fields.first() != Some(&MAGIC) {
        return Err(Reject::BadMagic);
    }
    if fields.get(1).and_then(|v| wire_number(v)) != Some(u32::from(SOCIAL_VERSION)) {
        return Err(Reject::BadVersion);
    }
    if fields.len() < 6 {
        return Err(Reject::FieldCount);
    }
    if !fields[2].nfc().eq(room.nfc()) {
        return Err(Reject::WrongRoom);
    }
    let from = received_nick(fields[3])?;
    let to = if fields[4] == EVERYONE { EVERYONE.to_string() } else { received_nick(fields[4])? };
    let rest = &fields[6..];
    let exact = |n: usize| if rest.len() == n { Ok(()) } else { Err(Reject::FieldCount) };
    let body = match fields[5] {
        "tease" => {
            exact(1)?;
            SocialBody::Tease(TeaseKind::parse(rest[0]).ok_or(Reject::BadEnum)?)
        }
        "visit" => {
            exact(0)?;
            SocialBody::Visit
        }
        "tree_busy" => {
            exact(0)?;
            SocialBody::TreeBusy
        }
        "tree_invite" => {
            exact(3)?;
            SocialBody::TreeInvite { owner: received_nick(rest[0])?, seed: number(rest[1], u32::MAX)?, plant: PlantKind::parse(rest[2]).ok_or(Reject::BadEnum)? }
        }
        "tree" => {
            if rest.len() < 5 || !(rest.len() - 3).is_multiple_of(2) || (rest.len() - 3) / 2 > TREE_MEMBERS_MAX {
                return Err(Reject::FieldCount);
            }
            let mut tree = SharedTree { owner: received_nick(rest[0])?, seed: number(rest[1], u32::MAX)?, plant: PlantKind::parse(rest[2]).ok_or(Reject::BadEnum)?, members: Vec::new() };
            for pair in rest[3..].chunks_exact(2) {
                let nick = received_nick(pair[0])?;
                if tree.has(&nick) {
                    return Err(Reject::BadNick);
                }
                tree.members.push(TreeMember { nick, waterings: number(pair[1], TREE_WATER_MAX)? });
            }
            SocialBody::Tree(tree)
        }
        _ => return Err(Reject::BadEnum),
    };
    Ok(SocialMsg { from, to, body })
}

/// Per-sender flood gate for incoming social datagrams (RAM only).
#[derive(Clone, Debug, Default)]
pub struct SocialGate {
    seen: Vec<(String, u64)>,
}

impl SocialGate {
    /// True when `from` may land one more datagram at `now_ms` (and records it).
    pub fn allow(&mut self, from: &str, now_ms: u64) -> bool {
        self.seen.retain(|(_, at)| now_ms.saturating_sub(*at) < GATE_WINDOW_MS);
        if self.seen.iter().filter(|(n, _)| n == from).count() >= GATE_PER_SENDER {
            return false;
        }
        self.seen.push((from.to_string(), now_ms));
        true
    }
}

/// What a coworker action from the panel or the tray asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoworkerAct {
    Tease { to: String, kind: TeaseKind },
    Visit { to: String },
    InviteTree { to: String },
    LeaveTree,
}

/// What a `SocialShow::News` line is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewsKind {
    /// An act we could not do (the coworker went offline, the tree is full ...): Giọt looks around.
    Refused,
    /// Our tree invitation went out: Giọt sends it off as a paper plane.
    InviteSent,
    /// Someone joined our shared tree: Giọt claps.
    Joined,
    /// The one we invited raises another tree: Giọt looks around, a little sad.
    Busy,
    /// We left the shared tree: Giọt waves it goodbye.
    Left,
}

impl SocialShow {
    pub fn news(text: impl Into<String>, kind: NewsKind) -> SocialShow {
        SocialShow::News { text: text.into(), kind }
    }
}

/// A short appearance a social event asks for (`ShowRequest::Social`).
#[derive(Clone, Debug, PartialEq)]
pub enum SocialShow {
    /// Someone teased us: Giọt reacts, [Trêu lại!] [Hừ, kệ] (back at `from`); `also` = others who teased while this waited.
    Teased { from: String, kind: TeaseKind, also: Vec<String> },
    /// We teased someone (`auto`: Giọt went on its own).
    TeaseSent { to: String, kind: TeaseKind, auto: bool },
    /// Our Giọt leaves for `to`'s screen.
    VisitOut { to: String },
    /// `from`'s Giọt visits us.
    VisitIn { from: String },
    /// Our Giọt is back from `from`'s.
    VisitHome { from: String },
    /// `from` asks us to raise `tree` together: [Trồng chung!] [Để sau].
    TreeInvite { from: String, tree: SharedTree },
    /// One line about the coworker play; `kind` picks what Giọt does while she says it.
    News { text: String, kind: NewsKind },
    /// The shared tree grew a stage (`fruit` None: Giọt cheers) or ripened (`fruit`: Giọt holds up the one put in the basket).
    Tree { text: String, fruit: Option<crate::garden::PlantKind> },
}

/// Our nickname as neighbors see it (the shared tree keys on it).
pub fn my_nick(configured: &str) -> String {
    wire_nick(configured)
}

/// A nickname typed or received, cleaned the way the wire does; `None` when nothing is left.
pub fn clean_nick(raw: &str) -> Option<String> {
    sanitize_text(raw, NICK_MAX_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(body: SocialBody) -> SocialMsg {
        SocialMsg { from: "Lan".into(), to: "Minh Anh".into(), body }
    }

    #[test]
    fn every_body_round_trips() {
        let mut tree = SharedTree::new("Lan", 77, PlantKind::Mango);
        tree.water("Lan");
        tree.water("Minh Anh");
        for body in [
            SocialBody::Tease(TeaseKind::Splash),
            SocialBody::Visit,
            SocialBody::TreeBusy,
            SocialBody::TreeInvite { owner: "Lan".into(), seed: 77, plant: PlantKind::Mango },
            SocialBody::Tree(tree.clone()),
        ] {
            let m = msg(body);
            let line = encode_social("phòng 3", &m);
            assert!(line.as_bytes().starts_with(SOCIAL_PREFIX));
            assert_eq!(decode_social(line.as_bytes(), "phòng 3"), Ok(m));
        }
        let all = SocialMsg { to: EVERYONE.into(), ..msg(SocialBody::Tree(tree)) };
        assert_eq!(decode_social(encode_social("r", &all).as_bytes(), "r").map(|m| m.to), Ok(EVERYONE.to_string()));
    }

    #[test]
    fn hostile_datagrams_are_rejected() {
        let ok = "GIOT|2|r|Lan|Minh|tease|pillow";
        assert!(decode_social(ok.as_bytes(), "r").is_ok());
        assert_eq!(decode_social(b"GIOT|2|x|Lan|Minh|tease|pillow", "r"), Err(Reject::WrongRoom));
        assert_eq!(decode_social(b"GIOT|3|r|Lan|Minh|tease|pillow", "r"), Err(Reject::BadVersion));
        assert_eq!(decode_social(b"GIOT|2|r|Lan|Minh|tease|bomb", "r"), Err(Reject::BadEnum));
        assert_eq!(decode_social(b"GIOT|2|r|Lan|Minh|tease", "r"), Err(Reject::FieldCount));
        assert_eq!(decode_social(b"GIOT|2|r|Lan|Minh|visit|x", "r"), Err(Reject::FieldCount));
        assert_eq!(decode_social(b"GIOT|2|r|L\x07n|Minh|visit", "r"), Err(Reject::BadNick));
        assert_eq!(decode_social(b"GIOT|2|r|Lan|Minh|tree|Lan|1|orange|Lan|3|Lan|4", "r"), Err(Reject::BadNick), "duplicate member");
        assert_eq!(decode_social(b"GIOT|2|r|Lan|Minh|tree|Lan|1|orange|Lan|0400", "r"), Err(Reject::BadNumber));
        assert_eq!(decode_social(b"GIOT|2|r|Lan|Minh|tree|Lan|1|orange|Lan|100000", "r"), Err(Reject::BadNumber));
        let long = format!("GIOT|2|r|Lan|Minh|tease|pillow{}", " ".repeat(LAN_MAX_PACKET_BYTES));
        assert_eq!(decode_social(long.as_bytes(), "r"), Err(Reject::TooLong));
        let seven: String = (0..7).map(|i| format!("|n{i}|1")).collect();
        assert_eq!(decode_social(format!("GIOT|2|r|Lan|Minh|tree|Lan|1|orange{seven}").as_bytes(), "r"), Err(Reject::FieldCount));
    }

    #[test]
    fn a_full_tree_fits_one_datagram() {
        let mut tree = SharedTree::new(&"Đ".repeat(20), u32::MAX, PlantKind::FourLeafClover);
        for i in 0..TREE_MEMBERS_MAX {
            tree.members.push(TreeMember { nick: format!("{i}{}", "ê".repeat(19)), waterings: TREE_WATER_MAX });
        }
        tree.members.truncate(TREE_MEMBERS_MAX);
        let line = encode_social(&"p".repeat(32), &SocialMsg { from: "ô".repeat(20), to: EVERYONE.into(), body: SocialBody::Tree(tree) });
        assert!(line.len() <= LAN_MAX_PACKET_BYTES, "{} bytes", line.len());
    }

    #[test]
    fn copies_that_drifted_apart_agree_after_merging_both_ways() {
        let mut a = SharedTree::new("Lan", 5, PlantKind::Orange);
        let mut b = a.clone();
        a.water("Lan");
        a.water("Lan");
        b.water("Lan");
        b.water("Minh");
        b.water("Minh");
        assert!(!a.merge(&b, |_| false), "Minh was not invited, Lan's own count is higher");
        assert!(a.merge(&b, |n| n == "Minh"));
        assert!(b.merge(&a, |_| true));
        assert_eq!(a.total(), 4);
        assert_eq!(a.total(), b.total());
        assert!(!a.merge(&b, |_| true), "nothing new the second time");
        assert!(!a.merge(&SharedTree::new("Lan", 6, PlantKind::Orange), |_| true), "another tree is ignored");
    }

    #[test]
    fn the_tree_grows_through_every_stage_and_starts_a_new_season() {
        let mut t = SharedTree::new("Lan", 1, PlantKind::Apple);
        assert_eq!((t.stage(), t.progress()), (GardenStage::Seed, (0, 6)));
        for _ in 0..15 {
            t.water("Lan");
        }
        assert_eq!(t.stage(), GardenStage::Sapling);
        assert!((t.growth() - 2.0).abs() < 1e-6);
        for _ in 0..70 {
            t.water("Minh");
        }
        assert_eq!((t.stage(), t.progress(), t.growth(), t.seasons()), (GardenStage::Fruit, (0, 15), 6.0, 0));
        for _ in 0..15 {
            t.water("Minh");
        }
        assert_eq!((t.stage(), t.seasons(), t.plant_of(0)), (GardenStage::Seed, 1, PlantKind::Apple));
        assert_eq!(t.plant_now(), t.clone().plant_of(1), "every copy agrees on the next plant");
        assert!(TREE_PLANTS.contains(&t.plant_now()));
        let mut full = SharedTree::new("a", 1, PlantKind::Apple);
        for i in 0..10 {
            full.water(&format!("m{i}"));
        }
        assert_eq!(full.members.len(), TREE_MEMBERS_MAX);
    }

    #[test]
    fn the_gate_lets_a_sender_through_a_few_times_per_window() {
        let mut g = SocialGate::default();
        for i in 0..GATE_PER_SENDER as u64 {
            assert!(g.allow("Lan", i));
        }
        assert!(!g.allow("Lan", 10));
        assert!(g.allow("Minh", 10));
        assert!(g.allow("Lan", GATE_WINDOW_MS + 5));
    }
}
