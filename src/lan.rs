//! "Giọt sang nhà hàng xóm": UDP broadcast inside the LAN only, default OFF. No thread, no extra crate: the
//! non-blocking socket is drained in the 30 s TICK. Every received packet is untrusted. Nothing is persisted.
//! Tests: valid parse; reject > 512 bytes, wrong version, other room, public source IP, broken UTF-8,
//! control chars in nickname; neighbors expire after 3 minutes; at most 50 neighbors.
//! Ownership: the shell (`app`) owns the `LanLink` socket; the world owns `Neighbors` and talks to the socket only
//! through `Effect::LanOpen/LanClose/LanSend` and the `frame::LanInbox` handed to `World::on_tick`.
//! Config sanitizing reuses `sanitize_text`.

use crate::character::accessory::AccessoryKind;
use crate::config::LanConfig;
use crate::emotion::Mood;
use crate::garden::{GardenStage, PlantKind};
use crate::relationship::MAX_LEVEL;
use crate::render::text::nfc;
use crate::tuning::{LAN_MAX_NEIGHBORS, LAN_MAX_PACKET_BYTES, LAN_MIN_GAP_PER_SOURCE_S, LAN_NEIGHBOR_TTL_S, NICK_MAX_CHARS};
use std::cmp::Ordering;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, UdpSocket};
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

pub const MAGIC: &str = "GIOT";
pub const PROTOCOL_VERSION: u8 = 1;
/// `GIOT|1|room|nick|level|cups|goal|mood|accessory|plant|stage`.
pub const FIELD_COUNT: usize = 11;

const NO_ACCESSORY: &str = "none";
const WIRE_LEVEL_MIN: u8 = 1;
const WIRE_CUPS_MAX: u32 = 99;
const WIRE_GOAL_MIN: u32 = 1;
const WIRE_GOAL_MAX: u32 = 30;

/// One byte over the limit, so an oversize datagram still reads as `TooLong` in `decode`.
const DATAGRAM_KEEP_BYTES: usize = LAN_MAX_PACKET_BYTES + 1;
const DRAIN_MAX_DATAGRAMS: usize = 64;

const NEIGHBOR_TTL_MS: u64 = LAN_NEIGHBOR_TTL_S * 1000;
const MIN_GAP_PER_SOURCE_MS: u64 = LAN_MIN_GAP_PER_SOURCE_S * 1000;
/// Any IPv4 UDP payload fits, so Windows never answers WSAEMSGSIZE (which would drop the source address).
const RECV_BUF_BYTES: usize = 65_536;

/// The only data that ever leaves the machine.
#[derive(Clone, Debug, PartialEq)]
pub struct Packet {
    pub room: String,
    pub nick: String,
    /// 1..=4.
    pub level: u8,
    /// 0..=99.
    pub cups: u32,
    /// 1..=30.
    pub goal: u32,
    pub mood: Mood,
    /// Head accessory being worn; "none" on the wire.
    pub accessory: Option<AccessoryKind>,
    pub plant: PlantKind,
    pub stage: GardenStage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    TooLong,
    BadUtf8,
    BadMagic,
    BadVersion,
    FieldCount,
    WrongRoom,
    PublicSource,
    BadNick,
    BadNumber,
    BadEnum,
    OwnPacket,
    RateLimited,
    TableFull,
}

/// One line, no trailing newline; `room` is already `sanitize_text`ed by config.
/// The nick goes out as `wire_nick` and numbers are clamped to the wire ranges, so our own packet always passes a neighbor's `decode`.
pub fn encode(p: &Packet) -> String {
    format!(
        "{MAGIC}|{PROTOCOL_VERSION}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        p.room,
        wire_nick(&p.nick),
        p.level.clamp(WIRE_LEVEL_MIN, MAX_LEVEL),
        p.cups.min(WIRE_CUPS_MAX),
        p.goal.clamp(WIRE_GOAL_MIN, WIRE_GOAL_MAX),
        p.mood.as_str(),
        p.accessory.map_or(NO_ACCESSORY, AccessoryKind::as_str),
        p.plant.as_str(),
        p.stage.as_str(),
    )
}

/// Strict parse of an untrusted datagram for `room`.
pub fn decode(bytes: &[u8], room: &str) -> Result<Packet, Reject> {
    if bytes.len() > LAN_MAX_PACKET_BYTES {
        return Err(Reject::TooLong);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Reject::BadUtf8)?;
    let mut parts = text.split('|');
    if parts.next() != Some(MAGIC) {
        return Err(Reject::BadMagic);
    }
    if parts.next().and_then(wire_number) != Some(u32::from(PROTOCOL_VERSION)) {
        return Err(Reject::BadVersion);
    }
    let mut fields = [""; FIELD_COUNT - 2];
    for slot in &mut fields {
        *slot = parts.next().ok_or(Reject::FieldCount)?;
    }
    if parts.next().is_some() {
        return Err(Reject::FieldCount);
    }
    let [room_field, nick, level, cups, goal, mood, accessory, plant, stage] = fields;

    if !room_field.nfc().eq(room.nfc()) {
        return Err(Reject::WrongRoom);
    }
    let nick = received_nick(nick)?;
    let level = wire_in_range(level, u32::from(WIRE_LEVEL_MIN), u32::from(MAX_LEVEL))?;
    let cups = wire_in_range(cups, 0, WIRE_CUPS_MAX)?;
    let goal = wire_in_range(goal, WIRE_GOAL_MIN, WIRE_GOAL_MAX)?;
    let accessory = match accessory {
        NO_ACCESSORY => None,
        name => Some(AccessoryKind::parse(name).ok_or(Reject::BadEnum)?),
    };
    Ok(Packet {
        room: nfc(room_field),
        nick,
        level: u8::try_from(level).map_err(|_| Reject::BadNumber)?,
        cups,
        goal,
        mood: Mood::parse(mood).ok_or(Reject::BadEnum)?,
        accessory,
        plant: PlantKind::parse(plant).ok_or(Reject::BadEnum)?,
        stage: GardenStage::parse(stage).ok_or(Reject::BadEnum)?,
    })
}

/// Canonical decimal only: ASCII digits, no sign, no leading zero.
fn wire_number(field: &str) -> Option<u32> {
    let canonical = field.bytes().all(|b| b.is_ascii_digit()) && !(field.len() > 1 && field.starts_with('0'));
    if !canonical {
        return None;
    }
    field.parse().ok()
}

fn wire_in_range(field: &str, min: u32, max: u32) -> Result<u32, Reject> {
    wire_number(field).filter(|n| (min..=max).contains(n)).ok_or(Reject::BadNumber)
}

/// Any control char rejects the packet (C0/C1 and the Unicode Bidi_Control set); otherwise NFC, trimmed, cut to 20 chars.
fn received_nick(field: &str) -> Result<String, Reject> {
    if field.chars().any(|c| c.is_control() || is_bidi_control(c)) {
        return Err(Reject::BadNick);
    }
    sanitize_text(field, NICK_MAX_CHARS).ok_or(Reject::BadNick)
}

/// The nick exactly as a neighbor's `decode` returns it: `sanitize_text` keeps Bidi_Control chars, which `decode` rejects, so they are dropped here.
fn wire_nick(nick: &str) -> String {
    let visible: String = nick.chars().filter(|c| !is_bidi_control(*c)).collect();
    sanitize_text(&visible, NICK_MAX_CHARS).unwrap_or_default()
}

/// Unicode `Bidi_Control`: invisible, and able to reverse the tray menu line the nick sits in.
fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// IPv4 10/8, 172.16/12, 192.168/16 only.
pub fn is_private_source(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private(),
        IpAddr::V6(_) => false,
    }
}

/// Send-side cleanup: drop `|` and control chars, NFC, trim, truncate to `max_chars` chars; `None` if empty.
pub fn sanitize_text(raw: &str, max_chars: usize) -> Option<String> {
    let clean: String = nfc(raw).chars().filter(|c| *c != '|' && !c.is_control()).collect();
    let cut: String = clean.trim().chars().take(max_chars).collect();
    let cut = cut.trim_end();
    (!cut.is_empty()).then(|| cut.to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Neighbor {
    pub ip: IpAddr,
    pub packet: Packet,
    pub last_seen_ms: u64,
    /// When this neighbor's cup count last went up (for "Nãy {nick} cũng vừa uống đó").
    pub drank_at_ms: Option<u64>,
}

/// In-RAM neighbor table (<= `LAN_MAX_NEIGHBORS`, expiry `LAN_NEIGHBOR_TTL_S`, per-source rate limit).
#[derive(Clone, Debug, Default)]
pub struct Neighbors {
    list: Vec<Neighbor>,
}

/// Who we are, to ignore our own broadcasts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelfId {
    pub nick: String,
    pub ips: Vec<IpAddr>,
}

impl Neighbors {
    /// One machine = one source IP. A source silent past the TTL comes back as a fresh neighbor.
    pub fn accept(&mut self, src: IpAddr, bytes: &[u8], room: &str, me: &SelfId, now_ms: u64) -> Result<(), Reject> {
        if !is_private_source(src) {
            return Err(Reject::PublicSource);
        }
        if me.ips.contains(&src) {
            return Err(Reject::OwnPacket);
        }
        let packet = decode(bytes, room)?;
        if packet.nick == wire_nick(&me.nick) {
            return Err(Reject::OwnPacket);
        }
        let fresh = Neighbor { ip: src, packet, last_seen_ms: now_ms, drank_at_ms: None };
        match self.list.iter_mut().find(|n| n.ip == src) {
            Some(known) if is_expired(known, now_ms) => *known = fresh,
            Some(known) => {
                if now_ms.saturating_sub(known.last_seen_ms) < MIN_GAP_PER_SOURCE_MS {
                    return Err(Reject::RateLimited);
                }
                if fresh.packet.cups > known.packet.cups {
                    known.drank_at_ms = Some(now_ms);
                }
                known.packet = fresh.packet;
                known.last_seen_ms = now_ms;
            }
            None => {
                if self.list.len() >= LAN_MAX_NEIGHBORS {
                    self.expire(now_ms);
                }
                if self.list.len() >= LAN_MAX_NEIGHBORS {
                    return Err(Reject::TableFull);
                }
                self.list.push(fresh);
            }
        }
        Ok(())
    }

    pub fn expire(&mut self, now_ms: u64) {
        self.list.retain(|n| !is_expired(n, now_ms));
    }

    /// Online neighbors sorted by nickname (never ranked by cups).
    pub fn sorted_by_nick(&self) -> Vec<&Neighbor> {
        let mut sorted: Vec<&Neighbor> = self.list.iter().collect();
        sorted.sort_by(|a, b| nick_order(&a.packet.nick, &b.packet.nick).then_with(|| a.ip.cmp(&b.ip)));
        sorted
    }

    /// Room total today = own cups + every online neighbor's cups.
    pub fn room_total(&self, own_cups: u32) -> u32 {
        self.list.iter().fold(own_cups, |sum, n| sum.saturating_add(n.packet.cups))
    }

    /// The neighbor whose cups went up most recently, if that was at most `within_ms` ago.
    pub fn recent_drinker(&self, now_ms: u64, within_ms: u64) -> Option<&Neighbor> {
        self.list
            .iter()
            .filter(|n| n.drank_at_ms.is_some_and(|at| now_ms.saturating_sub(at) <= within_ms))
            .max_by_key(|n| n.drank_at_ms)
    }

    pub fn pick_visitor(&self, rng: &mut fastrand::Rng) -> Option<&Neighbor> {
        rng.choice(self.list.iter())
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }
}

/// Silent for more than 3 minutes = offline.
fn is_expired(n: &Neighbor, now_ms: u64) -> bool {
    now_ms.saturating_sub(n.last_seen_ms) > NEIGHBOR_TTL_MS
}

/// Vietnamese-friendly name order: base letters first (tones, marks and case folded, "đ" with "d"), exact text breaks ties.
fn nick_order(a: &str, b: &str) -> Ordering {
    folded(a).cmp(folded(b)).then_with(|| a.cmp(b))
}

fn folded(s: &str) -> impl Iterator<Item = char> + '_ {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| if c == 'đ' || c == 'Đ' { 'd' } else { c })
        .flat_map(char::to_lowercase)
}

/// Non-blocking broadcast socket bound to `0.0.0.0:port`.
pub struct LanLink {
    socket: UdpSocket,
    port: u16,
}

impl LanLink {
    pub fn open(port: u16) -> Result<LanLink, String> {
        let socket = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)).map_err(|e| format!("LAN bind 0.0.0.0:{port}: {e}"))?;
        socket.set_broadcast(true).map_err(|e| format!("LAN set_broadcast: {e}"))?;
        socket.set_nonblocking(true).map_err(|e| format!("LAN set_nonblocking: {e}"))?;
        Ok(LanLink { socket, port })
    }

    /// Sends one datagram to `255.255.255.255:port`.
    pub fn send(&self, line: &str) -> Result<(), String> {
        self.socket
            .send_to(line.as_bytes(), SocketAddrV4::new(Ipv4Addr::BROADCAST, self.port))
            .map(|_| ())
            .map_err(|e| format!("LAN send: {e}"))
    }

    /// Reads every pending datagram (up to 64), each truncated to `LAN_MAX_PACKET_BYTES + 1` bytes.
    pub fn drain(&self) -> Vec<(IpAddr, Vec<u8>)> {
        drain_socket(&self.socket)
    }

    /// Own LAN address via the UDP `connect` trick (sends nothing).
    pub fn local_ips(&self) -> Vec<IpAddr> {
        let mut ips = Vec::new();
        for target in ROUTE_PROBE_TARGETS {
            let source = route_source(Ipv4Addr::UNSPECIFIED, SocketAddrV4::new(target, self.port));
            if let Some(ip) = source.filter(|ip| !ips.contains(ip)) {
                ips.push(ip);
            }
        }
        ips
    }
}

/// Our broadcasts loop back from whichever interface carries them, so probe the broadcast route and the three private ranges.
const ROUTE_PROBE_TARGETS: [Ipv4Addr; 4] =
    [Ipv4Addr::BROADCAST, Ipv4Addr::new(10, 255, 255, 254), Ipv4Addr::new(172, 31, 255, 254), Ipv4Addr::new(192, 168, 255, 254)];

/// The local address the stack picks to reach `target`; `connect` on UDP only selects a route.
fn route_source(bind: Ipv4Addr, target: SocketAddrV4) -> Option<IpAddr> {
    let probe = UdpSocket::bind(SocketAddrV4::new(bind, 0)).ok()?;
    // Winsock refuses `connect` to a broadcast address without SO_BROADCAST (WSAEACCES).
    probe.set_broadcast(true).ok()?;
    probe.connect(target).ok()?;
    let ip = probe.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then_some(ip)
}

fn drain_socket(socket: &UdpSocket) -> Vec<(IpAddr, Vec<u8>)> {
    let mut buf = vec![0u8; RECV_BUF_BYTES];
    let mut datagrams = Vec::new();
    for _ in 0..DRAIN_MAX_DATAGRAMS {
        match socket.recv_from(&mut buf) {
            Ok((len, src)) => datagrams.push((src.ip(), buf[..len.min(DATAGRAM_KEEP_BYTES)].to_vec())),
            // Windows reports an ICMP port-unreachable for an earlier send as WSAECONNRESET; later datagrams are intact.
            Err(e) if e.kind() == ErrorKind::ConnectionReset => continue,
            Err(_) => break,
        }
    }
    datagrams
}

/// `--demo-lan`: three fake neighbors with varied data; no socket.
pub fn demo_neighbors(now_ms: u64) -> Neighbors {
    let room = LanConfig::default().room;
    let neighbor = |last_octet: u8, packet: Packet, drank_at_ms: Option<u64>| Neighbor {
        ip: IpAddr::V4(Ipv4Addr::new(192, 168, 1, last_octet)),
        packet,
        last_seen_ms: now_ms,
        drank_at_ms,
    };
    let list = vec![
        neighbor(
            21,
            Packet {
                room: room.clone(),
                nick: "Thảo".to_string(),
                level: 3,
                cups: 6,
                goal: 8,
                mood: Mood::Happy,
                accessory: Some(AccessoryKind::Flower),
                plant: PlantKind::Sunflower,
                stage: GardenStage::Bud,
            },
            Some(now_ms),
        ),
        neighbor(
            22,
            Packet {
                room: room.clone(),
                nick: "Minh".to_string(),
                level: 1,
                cups: 2,
                goal: 8,
                mood: Mood::Neutral,
                accessory: None,
                plant: PlantKind::Cactus,
                stage: GardenStage::Sprout,
            },
            None,
        ),
        neighbor(
            23,
            Packet {
                room,
                nick: "Đức".to_string(),
                level: 4,
                cups: 9,
                goal: 10,
                mood: Mood::Sleepy,
                accessory: Some(AccessoryKind::LeafHat),
                plant: PlantKind::Strawberry,
                stage: GardenStage::Fruit,
            },
            None,
        ),
    ];
    Neighbors { list }
}

#[cfg(test)]
mod sanitize_tests {
    use super::*;

    #[test]
    fn sanitize_strips_separators_controls_and_truncates() {
        assert_eq!(sanitize_text(" An|h\u{7}\n ", 20), Some("Anh".to_string()));
        assert_eq!(sanitize_text("e\u{301}", 20), Some("\u{e9}".to_string()));
        assert_eq!(sanitize_text("abcdef", 3), Some("abc".to_string()));
        assert_eq!(sanitize_text(" | ", 20), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv6Addr, SocketAddr};
    use std::time::Duration;

    const ROOM: &str = "tầng 3";

    fn sample() -> Packet {
        Packet {
            room: ROOM.to_string(),
            nick: "Thảo".to_string(),
            level: 2,
            cups: 5,
            goal: 8,
            mood: Mood::Happy,
            accessory: Some(AccessoryKind::Bow),
            plant: PlantKind::Sunflower,
            stage: GardenStage::Sprout,
        }
    }

    fn with_nick(nick: &str, cups: u32) -> Vec<u8> {
        encode(&Packet { nick: nick.to_string(), cups, ..sample() }).into_bytes()
    }

    fn lan_ip(last: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(192, 168, 1, last))
    }

    fn me() -> SelfId {
        SelfId { nick: "Tui".to_string(), ips: vec![lan_ip(200)] }
    }

    fn line_with(field: usize, value: &str) -> Vec<u8> {
        let line = encode(&sample());
        let mut fields: Vec<&str> = line.split('|').collect();
        fields[field] = value;
        fields.join("|").into_bytes()
    }

    #[test]
    fn encode_writes_the_eleven_wire_fields() {
        assert_eq!(encode(&sample()), "GIOT|1|tầng 3|Thảo|2|5|8|happy|bow|sunflower|sprout");
        let bare = Packet { accessory: None, ..sample() };
        assert_eq!(encode(&bare), "GIOT|1|tầng 3|Thảo|2|5|8|happy|none|sunflower|sprout");
    }

    #[test]
    fn valid_packet_parses_and_round_trips() {
        let parsed = decode(b"GIOT|1|default|Minh|4|0|30|dry|none|cactus|fruit", "default");
        let expected = Packet {
            room: "default".to_string(),
            nick: "Minh".to_string(),
            level: 4,
            cups: 0,
            goal: 30,
            mood: Mood::Dry,
            accessory: None,
            plant: PlantKind::Cactus,
            stage: GardenStage::Fruit,
        };
        assert_eq!(parsed, Ok(expected));
        assert_eq!(decode(encode(&sample()).as_bytes(), ROOM), Ok(sample()));
    }

    #[test]
    fn every_wire_name_round_trips() {
        for i in 0..=AccessoryKind::ALL.len() {
            let p = Packet {
                mood: Mood::ALL[i % Mood::ALL.len()],
                accessory: AccessoryKind::ALL.get(i).copied(),
                plant: PlantKind::ALL[i % PlantKind::ALL.len()],
                stage: GardenStage::ALL[i % GardenStage::ALL.len()],
                ..sample()
            };
            assert_eq!(decode(encode(&p).as_bytes(), ROOM), Ok(p));
        }
    }

    #[test]
    fn encode_clamps_numbers_into_the_wire_ranges() {
        let wild = Packet { level: 9, cups: 150, goal: 0, ..sample() };
        let parsed = decode(encode(&wild).as_bytes(), ROOM).expect("own packet must decode");
        assert_eq!((parsed.level, parsed.cups, parsed.goal), (4, 99, 1));
        let low = Packet { level: 0, goal: 31, ..sample() };
        let parsed = decode(encode(&low).as_bytes(), ROOM).expect("own packet must decode");
        assert_eq!((parsed.level, parsed.goal), (1, 30));
    }

    #[test]
    fn rejects_more_than_512_bytes_but_accepts_exactly_512() {
        let base = encode(&Packet { room: String::new(), ..sample() }).len();
        let room = "r".repeat(LAN_MAX_PACKET_BYTES - base);
        let line = encode(&Packet { room: room.clone(), ..sample() });
        assert_eq!(line.len(), LAN_MAX_PACKET_BYTES);
        assert!(decode(line.as_bytes(), &room).is_ok());
        let mut long = line.into_bytes();
        long.push(b'x');
        assert_eq!(decode(&long, &room), Err(Reject::TooLong));
    }

    #[test]
    fn rejects_wrong_magic_and_version() {
        assert_eq!(decode(&line_with(0, "GIOX"), ROOM), Err(Reject::BadMagic));
        assert_eq!(decode(&line_with(0, "giot"), ROOM), Err(Reject::BadMagic));
        assert_eq!(decode(b"hello", ROOM), Err(Reject::BadMagic));
        for version in ["2", "0", "01", "+1", "", "1.0"] {
            assert_eq!(decode(&line_with(1, version), ROOM), Err(Reject::BadVersion), "version {version:?}");
        }
    }

    #[test]
    fn rejects_wrong_field_count() {
        let line = encode(&sample());
        assert_eq!(decode(format!("{line}|extra").as_bytes(), ROOM), Err(Reject::FieldCount));
        let short = line.rsplit_once('|').map(|(head, _)| head.to_string()).unwrap_or_default();
        assert_eq!(decode(short.as_bytes(), ROOM), Err(Reject::FieldCount));
        assert_eq!(decode(b"GIOT|1", ROOM), Err(Reject::FieldCount));
    }

    #[test]
    fn rejects_other_room_and_matches_room_after_nfc() {
        assert_eq!(decode(encode(&sample()).as_bytes(), "tầng 4"), Err(Reject::WrongRoom));
        assert_eq!(decode(encode(&sample()).as_bytes(), "Tầng 3"), Err(Reject::WrongRoom));
        let decomposed: String = ROOM.nfd().collect();
        assert_ne!(decomposed, ROOM);
        let parsed = decode(&line_with(2, &decomposed), ROOM).expect("same room after NFC");
        assert_eq!(parsed.room, ROOM);
        assert!(decode(encode(&sample()).as_bytes(), &decomposed).is_ok());
    }

    #[test]
    fn rejects_broken_utf8() {
        let line = encode(&sample());
        let nick_at = line.find("|Thảo|").expect("nick field") + 1;
        let mut bytes = line.into_bytes();
        bytes[nick_at] = 0xFF;
        assert_eq!(decode(&bytes, ROOM), Err(Reject::BadUtf8));
        assert_eq!(decode(b"GIOT|1|default|Th\xE1\xBA|1|0|8|happy|none|cactus|seed", "default"), Err(Reject::BadUtf8));
    }

    #[test]
    fn rejects_control_chars_in_nickname() {
        for nick in ["An\u{7}h", "An\th", "An\nh", "\u{0}", "An\u{85}h", "An\u{7F}", "\u{202E}nhA", "A\u{2066}n"] {
            assert_eq!(decode(&line_with(3, nick), ROOM), Err(Reject::BadNick), "nick {nick:?}");
        }
    }

    #[test]
    fn nickname_is_nfc_trimmed_and_cut_to_20_chars() {
        let decomposed: String = "Thảo".nfd().collect();
        assert_eq!(decode(&line_with(3, &decomposed), ROOM).map(|p| p.nick), Ok("Thảo".to_string()));
        let long = "Nguyễn Thị Thanh Thảo Hà";
        let parsed = decode(&line_with(3, long), ROOM).expect("long nick is cut, not rejected");
        assert_eq!(parsed.nick.chars().count(), NICK_MAX_CHARS);
        assert!(long.starts_with(&parsed.nick));
        assert_eq!(decode(&line_with(3, "  Minh "), ROOM).map(|p| p.nick), Ok("Minh".to_string()));
        assert_eq!(decode(&line_with(3, ""), ROOM), Err(Reject::BadNick));
        assert_eq!(decode(&line_with(3, "   "), ROOM), Err(Reject::BadNick));
    }

    #[test]
    fn a_configured_nick_with_bidi_controls_still_reaches_neighbors() {
        for (typed, seen) in [("An\u{202E}h", "Anh"), ("\u{200F} Minh", "Minh"), ("Thảo\u{2066}", "Thảo"), ("\u{061C}Đức\u{200E}", "Đức")] {
            let configured = sanitize_text(typed, NICK_MAX_CHARS).expect("config keeps a visible nick");
            assert_eq!(decode(&with_nick(&configured, 1), ROOM).map(|p| p.nick), Ok(seen.to_string()), "typed {typed:?}");
        }
    }

    #[test]
    fn own_packet_is_recognized_by_a_nick_with_bidi_controls() {
        let mut table = Neighbors::default();
        let bidi_me = SelfId { nick: "\u{202E}Tui".to_string(), ips: Vec::new() };
        assert_eq!(table.accept(lan_ip(7), &with_nick(&bidi_me.nick, 1), ROOM, &bidi_me, 0), Err(Reject::OwnPacket));
        assert!(table.is_empty());
    }

    #[test]
    fn rejects_out_of_range_or_non_canonical_numbers() {
        let cases = [(4, "0"), (4, "5"), (5, "100"), (5, "-1"), (6, "0"), (6, "31"), (5, "+3"), (5, "07"), (5, ""), (5, " 5"), (5, "99999999999")];
        for (field, value) in cases {
            assert_eq!(decode(&line_with(field, value), ROOM), Err(Reject::BadNumber), "field {field} = {value:?}");
        }
        assert_eq!(decode(&line_with(5, "99"), ROOM).map(|p| p.cups), Ok(99));
        assert_eq!(decode(&line_with(5, "0"), ROOM).map(|p| p.cups), Ok(0));
    }

    #[test]
    fn rejects_unknown_names() {
        let cases = [(7, "angry"), (7, "Happy"), (8, "hat"), (8, ""), (9, "apple"), (10, "tree"), (10, "sprout\n")];
        for (field, value) in cases {
            assert_eq!(decode(&line_with(field, value), ROOM), Err(Reject::BadEnum), "field {field} = {value:?}");
        }
    }

    #[test]
    fn private_source_is_exactly_the_three_ipv4_ranges() {
        let private = ["10.0.0.0", "10.255.255.255", "172.16.0.1", "172.31.255.255", "192.168.0.1", "192.168.255.255"];
        for ip in private {
            assert!(is_private_source(ip.parse().expect("literal")), "{ip}");
        }
        let public = ["8.8.8.8", "9.255.255.255", "11.0.0.1", "172.15.255.255", "172.32.0.0", "192.167.255.255", "192.169.0.1", "127.0.0.1", "169.254.1.1", "255.255.255.255"];
        for ip in public {
            assert!(!is_private_source(ip.parse().expect("literal")), "{ip}");
        }
        assert!(!is_private_source(IpAddr::V6(Ipv6Addr::LOCALHOST)));
        assert!(!is_private_source(IpAddr::V6(Ipv4Addr::new(192, 168, 1, 1).to_ipv6_mapped())));
    }

    #[test]
    fn accept_rejects_public_source_ip() {
        let mut table = Neighbors::default();
        for src in ["8.8.8.8", "172.32.0.5", "127.0.0.1"] {
            let src: IpAddr = src.parse().expect("literal");
            assert_eq!(table.accept(src, &with_nick("An", 1), ROOM, &me(), 0), Err(Reject::PublicSource));
        }
        assert!(table.is_empty());
    }

    #[test]
    fn accept_ignores_own_packets_by_nick_and_by_ip() {
        let mut table = Neighbors::default();
        assert_eq!(table.accept(lan_ip(5), &with_nick("Tui", 1), ROOM, &me(), 0), Err(Reject::OwnPacket));
        assert_eq!(table.accept(lan_ip(200), &with_nick("Khác", 1), ROOM, &me(), 0), Err(Reject::OwnPacket));
        let decomposed_me = SelfId { nick: "Thảo".to_string(), ips: Vec::new() };
        let decomposed_line = line_with(3, &"Thảo".nfd().collect::<String>());
        assert_eq!(table.accept(lan_ip(6), &decomposed_line, ROOM, &decomposed_me, 0), Err(Reject::OwnPacket));
        assert!(table.is_empty());
        assert_eq!(table.accept(lan_ip(5), &with_nick("An", 1), ROOM, &me(), 0), Ok(()));
        assert_eq!(table.len(), 1);
    }

    #[test]
    fn accept_passes_decode_rejections_through() {
        let mut table = Neighbors::default();
        assert_eq!(table.accept(lan_ip(5), &with_nick("An", 1), "phòng khác", &me(), 0), Err(Reject::WrongRoom));
        assert_eq!(table.accept(lan_ip(5), &[0xFF; 4], ROOM, &me(), 0), Err(Reject::BadUtf8));
        assert_eq!(table.accept(lan_ip(5), &[b'G'; 513], ROOM, &me(), 0), Err(Reject::TooLong));
        assert!(table.is_empty());
    }

    #[test]
    fn neighbor_expires_after_three_minutes_of_silence() {
        let mut table = Neighbors::default();
        table.accept(lan_ip(5), &with_nick("An", 1), ROOM, &me(), 1_000).expect("valid");
        table.expire(1_000 + 180_000);
        assert_eq!(table.len(), 1, "exactly 3 minutes is not yet 'more than 3 minutes'");
        table.expire(1_000 + 180_001);
        assert!(table.is_empty());
    }

    #[test]
    fn a_fresh_packet_keeps_a_neighbor_online() {
        let mut table = Neighbors::default();
        table.accept(lan_ip(5), &with_nick("An", 1), ROOM, &me(), 0).expect("valid");
        table.accept(lan_ip(5), &with_nick("An", 1), ROOM, &me(), 120_000).expect("valid");
        table.expire(250_000);
        assert_eq!(table.len(), 1);
    }

    #[test]
    fn at_most_50_neighbors() {
        let mut table = Neighbors::default();
        for i in 1..=LAN_MAX_NEIGHBORS {
            let src = IpAddr::V4(Ipv4Addr::new(10, 0, 0, i as u8));
            assert_eq!(table.accept(src, &with_nick(&format!("N{i}"), 1), ROOM, &me(), 0), Ok(()));
        }
        assert_eq!(table.len(), LAN_MAX_NEIGHBORS);
        let newcomer = IpAddr::V4(Ipv4Addr::new(10, 0, 1, 1));
        assert_eq!(table.accept(newcomer, &with_nick("Mới", 1), ROOM, &me(), 30_000), Err(Reject::TableFull));
        let known = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
        assert_eq!(table.accept(known, &with_nick("N1", 2), ROOM, &me(), 30_000), Ok(()), "known sources still update");
        assert_eq!(table.len(), LAN_MAX_NEIGHBORS);
        assert_eq!(table.accept(newcomer, &with_nick("Mới", 1), ROOM, &me(), 200_000), Ok(()), "stale entries make room");
        assert_eq!(table.len(), 2);
    }

    #[test]
    fn rate_limit_drops_packets_closer_than_20_seconds_per_source() {
        let mut table = Neighbors::default();
        table.accept(lan_ip(5), &with_nick("An", 1), ROOM, &me(), 0).expect("valid");
        assert_eq!(table.accept(lan_ip(5), &with_nick("An", 7), ROOM, &me(), 19_999), Err(Reject::RateLimited));
        let only = table.sorted_by_nick()[0];
        assert_eq!((only.packet.cups, only.last_seen_ms), (1, 0), "a dropped packet changes nothing");
        assert_eq!(table.accept(lan_ip(6), &with_nick("Bình", 1), ROOM, &me(), 19_999), Ok(()), "the limit is per source");
        assert_eq!(table.accept(lan_ip(5), &with_nick("An", 7), ROOM, &me(), 20_000), Ok(()));
        assert_eq!(table.room_total(0), 8);
    }

    #[test]
    fn cups_going_up_marks_a_recent_drinker() {
        let mut table = Neighbors::default();
        table.accept(lan_ip(5), &with_nick("An", 3), ROOM, &me(), 0).expect("valid");
        table.accept(lan_ip(6), &with_nick("Bình", 1), ROOM, &me(), 0).expect("valid");
        assert_eq!(table.recent_drinker(0, 600_000), None, "first sight is not a drink");
        table.accept(lan_ip(5), &with_nick("An", 3), ROOM, &me(), 60_000).expect("valid");
        assert_eq!(table.recent_drinker(60_000, 600_000), None, "same cups is not a drink");
        table.accept(lan_ip(5), &with_nick("An", 4), ROOM, &me(), 120_000).expect("valid");
        table.accept(lan_ip(6), &with_nick("Bình", 2), ROOM, &me(), 180_000).expect("valid");
        let recent = table.recent_drinker(200_000, 600_000).map(|n| n.packet.nick.as_str());
        assert_eq!(recent, Some("Bình"), "the latest drink wins");
        assert_eq!(table.recent_drinker(180_000 + 600_000, 600_000).map(|n| n.ip), Some(lan_ip(6)));
        assert_eq!(table.recent_drinker(180_000 + 600_001, 600_000), None);
    }

    #[test]
    fn a_neighbor_back_after_expiry_starts_fresh() {
        let mut table = Neighbors::default();
        table.accept(lan_ip(5), &with_nick("An", 1), ROOM, &me(), 0).expect("valid");
        table.accept(lan_ip(5), &with_nick("An", 4), ROOM, &me(), 500_000).expect("expired source comes back");
        assert_eq!(table.recent_drinker(500_000, 600_000), None, "cups that rose while offline are not a fresh drink");
        assert_eq!(table.room_total(0), 4);
    }

    #[test]
    fn sorted_by_nick_folds_case_and_vietnamese_marks() {
        let mut table = Neighbors::default();
        for (i, nick) in ["thảo", "Zung", "Đức", "an", "Minh", "Ánh"].into_iter().enumerate() {
            table.accept(lan_ip(10 + i as u8), &with_nick(nick, 1), ROOM, &me(), 0).expect("valid");
        }
        let order: Vec<&str> = table.sorted_by_nick().into_iter().map(|n| n.packet.nick.as_str()).collect();
        assert_eq!(order, ["an", "Ánh", "Đức", "Minh", "thảo", "Zung"]);
    }

    #[test]
    fn room_total_adds_own_and_every_neighbor() {
        let mut table = Neighbors::default();
        assert_eq!(table.room_total(3), 3);
        table.accept(lan_ip(5), &with_nick("An", 6), ROOM, &me(), 0).expect("valid");
        table.accept(lan_ip(6), &with_nick("Bình", 99), ROOM, &me(), 0).expect("valid");
        assert_eq!(table.room_total(3), 108);
        assert_eq!(table.room_total(u32::MAX), u32::MAX);
    }

    #[test]
    fn pick_visitor_draws_from_every_online_neighbor() {
        let mut rng = fastrand::Rng::with_seed(7);
        let mut table = Neighbors::default();
        assert!(table.pick_visitor(&mut rng).is_none());
        for i in 1..=3u8 {
            table.accept(lan_ip(i), &with_nick(&format!("N{i}"), 1), ROOM, &me(), 0).expect("valid");
        }
        let mut seen = [false; 3];
        for _ in 0..200 {
            let visitor = table.pick_visitor(&mut rng).expect("non-empty table");
            if let IpAddr::V4(v4) = visitor.ip {
                seen[usize::from(v4.octets()[3]) - 1] = true;
            }
        }
        assert_eq!(seen, [true; 3]);
    }

    #[test]
    fn clear_forgets_every_neighbor() {
        let mut table = Neighbors::default();
        table.accept(lan_ip(5), &with_nick("An", 1), ROOM, &me(), 0).expect("valid");
        assert!(!table.is_empty());
        table.clear();
        assert!(table.is_empty());
        assert_eq!(table.len(), 0);
        assert_eq!(table.accept(lan_ip(5), &with_nick("An", 1), ROOM, &me(), 1), Ok(()), "no rate limit memory survives clear");
    }

    #[test]
    fn demo_neighbors_are_three_valid_private_peers() {
        let demo = demo_neighbors(5_000);
        assert_eq!(demo.len(), 3);
        let room = LanConfig::default().room;
        let mut nicks: Vec<&str> = Vec::new();
        for n in demo.sorted_by_nick() {
            assert!(is_private_source(n.ip));
            assert_eq!(n.last_seen_ms, 5_000);
            assert_eq!(decode(encode(&n.packet).as_bytes(), &room), Ok(n.packet.clone()), "demo data must be wire-valid");
            nicks.push(&n.packet.nick);
        }
        assert_eq!(nicks, ["Đức", "Minh", "Thảo"]);
        assert!(demo.recent_drinker(5_000, 600_000).is_some(), "team_nudge has someone to mention");
        let mut levels: Vec<u8> = demo.list.iter().map(|n| n.packet.level).collect();
        levels.sort_unstable();
        levels.dedup();
        assert_eq!(levels.len(), 3, "varied data");
    }

    fn loopback_pair() -> (UdpSocket, UdpSocket, SocketAddr) {
        let receiver = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind loopback receiver");
        let sender = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind loopback sender");
        let to = receiver.local_addr().expect("receiver address");
        (receiver, sender, to)
    }

    /// Blocking with a short timeout, so a drain waits for loopback delivery instead of racing it.
    fn waiting_loopback_pair() -> (UdpSocket, UdpSocket, SocketAddr) {
        let (receiver, sender, to) = loopback_pair();
        receiver.set_read_timeout(Some(Duration::from_millis(300))).expect("read timeout");
        (receiver, sender, to)
    }

    #[test]
    fn drain_truncates_oversize_datagrams_to_513_bytes() {
        let (receiver, sender, to) = waiting_loopback_pair();
        sender.send_to(&[b'a'; 600], to).expect("send oversize");
        let got = drain_socket(&receiver);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(got[0].1.len(), DATAGRAM_KEEP_BYTES);
        assert_eq!(decode(&got[0].1, ROOM), Err(Reject::TooLong));
    }

    #[test]
    fn drain_reads_at_most_64_datagrams_per_call() {
        let (receiver, sender, to) = waiting_loopback_pair();
        for i in 0..70u8 {
            sender.send_to(&[i], to).expect("send small");
        }
        let first = drain_socket(&receiver);
        assert_eq!(first.len(), DRAIN_MAX_DATAGRAMS);
        assert_eq!(first[0].1, vec![0]);
        assert_eq!(drain_socket(&receiver).len(), 70 - DRAIN_MAX_DATAGRAMS);
    }

    #[test]
    fn drain_returns_at_once_when_nothing_is_pending() {
        let (receiver, _sender, _) = loopback_pair();
        receiver.set_nonblocking(true).expect("non-blocking");
        assert!(drain_socket(&receiver).is_empty());
    }

    #[test]
    fn route_probe_reports_the_source_address_without_sending() {
        let (receiver, _sender, to) = loopback_pair();
        let target = SocketAddrV4::new(Ipv4Addr::LOCALHOST, to.port());
        assert_eq!(route_source(Ipv4Addr::LOCALHOST, target), Some(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        receiver.set_nonblocking(true).expect("non-blocking");
        assert!(drain_socket(&receiver).is_empty(), "connect must not send a datagram");
    }
}
