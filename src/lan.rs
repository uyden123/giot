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
use crate::tuning::{LAN_MAX_NEIGHBORS, LAN_MAX_PACKET_BYTES, LAN_MIN_GAP_PER_SOURCE_S, LAN_NEIGHBOR_TTL_S, LAN_PEERS_MAX, LAN_RECENT_REJECTS, NICK_MAX_CHARS};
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
    /// Our own datagram: the source is one of our adapter addresses.
    OwnPacket,
    RateLimited,
    TableFull,
    /// A well-formed packet from another machine that carries our nickname (0.2.0 splits this from `OwnPacket`).
    SameNick,
    /// A social datagram (0.3.0) from a nickname that sent no status packet lately, or one past its sender's flood gate.
    Stranger,
}

impl Reject {
    pub const ALL: [Reject; 15] = [
        Reject::TooLong,
        Reject::BadUtf8,
        Reject::BadMagic,
        Reject::BadVersion,
        Reject::FieldCount,
        Reject::WrongRoom,
        Reject::PublicSource,
        Reject::BadNick,
        Reject::BadNumber,
        Reject::BadEnum,
        Reject::OwnPacket,
        Reject::RateLimited,
        Reject::TableFull,
        Reject::SameNick,
        Reject::Stranger,
    ];

    pub const COUNT: usize = Reject::ALL.len();

    pub fn index(self) -> usize {
        Reject::ALL.iter().position(|r| *r == self).unwrap_or(0)
    }

    /// Short English label for the diagnostics view and the close log line (`wrong_room`, `same_nick`, `non_lan`, `rate`, ...).
    pub fn label(self) -> &'static str {
        match self {
            Reject::TooLong => "too_long",
            Reject::BadUtf8 => "bad_utf8",
            Reject::BadMagic => "bad_magic",
            Reject::BadVersion => "bad_version",
            Reject::FieldCount => "field_count",
            Reject::WrongRoom => "wrong_room",
            Reject::PublicSource => "non_lan",
            Reject::BadNick => "bad_nick",
            Reject::BadNumber => "bad_number",
            Reject::BadEnum => "bad_enum",
            Reject::OwnPacket => "own",
            Reject::RateLimited => "rate",
            Reject::TableFull => "table_full",
            Reject::SameNick => "same_nick",
            Reject::Stranger => "stranger",
        }
    }
}

/// One usable IPv4 adapter (`win::adapters::enumerate`): up, not loopback or tunnel, prefix at most 30.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adapter {
    /// Friendly name as Windows shows it, for the diagnostics view and the open log line.
    pub name: String,
    pub if_index: u32,
    pub ip: Ipv4Addr,
    pub prefix: u8,
    /// `ip | !mask`, the directed broadcast of this adapter's subnet.
    pub broadcast: Ipv4Addr,
}

impl Adapter {
    pub fn new(name: String, if_index: u32, ip: Ipv4Addr, prefix: u8) -> Adapter {
        let prefix = prefix.min(32);
        let mask = if prefix == 0 { 0 } else { u32::MAX << (32 - u32::from(prefix)) };
        Adapter { name, if_index, ip, prefix, broadcast: Ipv4Addr::from(u32::from(ip) | !mask) }
    }

    /// `(ip, prefix)` as `SelfId::nets` / `LanInbox::nets` carry it.
    pub fn net(&self) -> (Ipv4Addr, u8) {
        (self.ip, self.prefix)
    }
}

/// Result of one send attempt to one target, for the per-adapter counters and the once-per-open error log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SendReport {
    /// Adapter name, or `peer` for an owner-typed unicast target.
    pub target: String,
    /// `None` = sent; `Some(code)` = the Winsock error code (10051 unreachable, 10013 denied, ...).
    pub error: Option<i32>,
}

/// One rejected datagram kept in RAM for the diagnostics view (never logged, cleared on `LanClose`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentReject {
    pub src: IpAddr,
    pub reason: Reject,
    pub count: u32,
}

/// Verdict counters owned by `Neighbors` (the one place that sees every datagram). Counts only; no nicknames, rooms or addresses of others except `recent`, which lives in RAM.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LanStats {
    pub datagrams: u32,
    pub accepted: u32,
    pub rejects: [u32; Reject::COUNT],
    /// Newest last, at most `tuning::LAN_RECENT_REJECTS`.
    pub recent: Vec<RecentReject>,
    /// Most neighbors known at once since the open.
    pub neighbors_max: u32,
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
        p.accessory.filter(|a| !AccessoryKind::NEW3.contains(a)).map_or(NO_ACCESSORY, AccessoryKind::as_str),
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
pub(crate) fn wire_number(field: &str) -> Option<u32> {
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
pub(crate) fn received_nick(field: &str) -> Result<String, Reject> {
    if field.chars().any(|c| c.is_control() || is_bidi_control(c)) {
        return Err(Reject::BadNick);
    }
    sanitize_text(field, NICK_MAX_CHARS).ok_or(Reject::BadNick)
}

/// The nick exactly as a neighbor's `decode` returns it: `sanitize_text` keeps Bidi_Control chars, which `decode` rejects, so they are dropped here.
pub(crate) fn wire_nick(nick: &str) -> String {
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

/// 0.2.0 acceptance: RFC1918, 100.64.0.0/10, 169.254.0.0/16, or inside the subnet of one of our own adapters (`nets`). Loopback, unspecified, multicast, broadcast and IPv6 never pass.
pub fn is_lan_source(ip: IpAddr, nets: &[(Ipv4Addr, u8)]) -> bool {
    let IpAddr::V4(v4) = ip else { return false };
    if v4.is_loopback() || v4.is_unspecified() || v4.is_multicast() || v4.is_broadcast() {
        return false;
    }
    v4.is_private() || is_shared_address_space(v4) || v4.is_link_local() || nets.iter().any(|(net, prefix)| in_subnet(v4, *net, *prefix))
}

/// 100.64.0.0/10 (carrier-grade NAT space, used inside some company networks and VPN overlays).
fn is_shared_address_space(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (b & 0b1100_0000) == 0b0100_0000
}

fn in_subnet(ip: Ipv4Addr, net: Ipv4Addr, prefix: u8) -> bool {
    if prefix == 0 || prefix > 32 {
        return false;
    }
    let mask = u32::MAX << (32 - u32::from(prefix));
    u32::from(ip) & mask == u32::from(net) & mask
}

/// Owner-typed `[lan] peers`: valid private or on-link IPv4 literals, deduplicated, at most `tuning::LAN_PEERS_MAX`; anything else is dropped.
pub fn parse_peers(raw: &[String]) -> Vec<Ipv4Addr> {
    let mut peers: Vec<Ipv4Addr> = Vec::new();
    for entry in raw {
        let Ok(ip) = entry.trim().parse::<Ipv4Addr>() else { continue };
        if is_lan_source(IpAddr::V4(ip), &[]) && !peers.contains(&ip) {
            peers.push(ip);
        }
    }
    peers.truncate(LAN_PEERS_MAX);
    peers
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

/// In-RAM neighbor table (<= `LAN_MAX_NEIGHBORS`, expiry `LAN_NEIGHBOR_TTL_S`, per-neighbor rate limit).
#[derive(Clone, Debug, Default)]
pub struct Neighbors {
    list: Vec<Neighbor>,
    stats: LanStats,
}

/// Who we are, to ignore our own broadcasts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SelfId {
    pub nick: String,
    pub ips: Vec<IpAddr>,
    /// Subnets of our own adapters (`Adapter::net`): sources inside them count as LAN (`is_lan_source`).
    pub nets: Vec<(Ipv4Addr, u8)>,
}

impl LanStats {
    /// Counts one verdict. Own packets and rate-limited repeats are counted but never listed: they are healthy noise that would push the useful sources out of the ring.
    fn record(&mut self, src: IpAddr, verdict: Result<(), Reject>) {
        self.datagrams = self.datagrams.saturating_add(1);
        let Err(reason) = verdict else {
            self.accepted = self.accepted.saturating_add(1);
            return;
        };
        let slot = &mut self.rejects[reason.index()];
        *slot = slot.saturating_add(1);
        if matches!(reason, Reject::OwnPacket | Reject::RateLimited) {
            return;
        }
        let count = match self.recent.iter().position(|r| r.src == src && r.reason == reason) {
            Some(at) => self.recent.remove(at).count.saturating_add(1),
            None => 1,
        };
        self.recent.push(RecentReject { src, reason, count });
        if self.recent.len() > LAN_RECENT_REJECTS {
            self.recent.remove(0);
        }
    }
}

impl Neighbors {
    /// One neighbor per wire nickname, so a coworker reaching us from two adapters is one entry. A neighbor silent past the TTL comes back as a fresh one.
    pub fn accept(&mut self, src: IpAddr, bytes: &[u8], room: &str, me: &SelfId, now_ms: u64) -> Result<(), Reject> {
        let verdict = self.judge(src, bytes, room, me, now_ms);
        self.stats.record(src, verdict);
        self.stats.neighbors_max = self.stats.neighbors_max.max(u32::try_from(self.list.len()).unwrap_or(u32::MAX));
        verdict
    }

    fn judge(&mut self, src: IpAddr, bytes: &[u8], room: &str, me: &SelfId, now_ms: u64) -> Result<(), Reject> {
        if !is_lan_source(src, &me.nets) {
            return Err(Reject::PublicSource);
        }
        if me.ips.contains(&src) {
            return Err(Reject::OwnPacket);
        }
        let packet = decode(bytes, room)?;
        if packet.nick == wire_nick(&me.nick) {
            return Err(Reject::SameNick);
        }
        let fresh = Neighbor { ip: src, packet, last_seen_ms: now_ms, drank_at_ms: None };
        match self.list.iter_mut().find(|n| n.packet.nick == fresh.packet.nick) {
            Some(known) if is_expired(known, now_ms) => *known = fresh,
            Some(known) => {
                if now_ms.saturating_sub(known.last_seen_ms) < MIN_GAP_PER_SOURCE_MS {
                    return Err(Reject::RateLimited);
                }
                if fresh.packet.cups > known.packet.cups {
                    known.drank_at_ms = Some(now_ms);
                }
                known.packet = fresh.packet;
                known.ip = src;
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

    /// A 0.3.0 social datagram (`coworker::SOCIAL_PREFIX`): the same source checks as `accept`, then the strict decode; it must come from a neighbor online now, under its flood gate.
    /// `Ok(None)` = well-formed but addressed to someone else.
    pub fn accept_social(&mut self, src: IpAddr, bytes: &[u8], room: &str, me: &SelfId, gate: &mut crate::coworker::SocialGate, now_ms: u64) -> Result<Option<crate::coworker::SocialMsg>, Reject> {
        let verdict = self.judge_social(src, bytes, room, me, gate, now_ms);
        self.stats.record(src, verdict.as_ref().map(|_| ()).map_err(|e| *e));
        verdict
    }

    fn judge_social(&mut self, src: IpAddr, bytes: &[u8], room: &str, me: &SelfId, gate: &mut crate::coworker::SocialGate, now_ms: u64) -> Result<Option<crate::coworker::SocialMsg>, Reject> {
        if !is_lan_source(src, &me.nets) {
            return Err(Reject::PublicSource);
        }
        if me.ips.contains(&src) {
            return Err(Reject::OwnPacket);
        }
        let msg = crate::coworker::decode_social(bytes, room)?;
        if msg.from == wire_nick(&me.nick) {
            return Err(Reject::SameNick);
        }
        if !msg.for_me(&me.nick) {
            return Ok(None);
        }
        // The shared tree's gossip comes once a minute from every member and merging it twice changes nothing, so only the acts
        // aimed at us go through the gate (counting the gossip would starve a tree member's teases).
        let gossip = matches!(msg.body, crate::coworker::SocialBody::Tree(_));
        if !self.list.iter().any(|n| n.packet.nick == msg.from && !is_expired(n, now_ms)) || (!gossip && !gate.allow(&msg.from, now_ms)) {
            return Err(Reject::Stranger);
        }
        Ok(Some(msg))
    }

    /// The online neighbor with this nickname.
    pub fn find(&self, nick: &str) -> Option<&Neighbor> {
        self.list.iter().find(|n| n.packet.nick == nick)
    }

    pub fn stats(&self) -> &LanStats {
        &self.stats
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

    /// Forgets every neighbor and the rejected sources; the counters stay until `take_stats`.
    pub fn clear(&mut self) {
        self.list.clear();
        self.stats.recent.clear();
    }

    /// The counters since the last take, reset to zero (the close log line reads them).
    pub fn take_stats(&mut self) -> LanStats {
        std::mem::take(&mut self.stats)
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

    /// 0.2.0 send: one directed-broadcast datagram per adapter from this one socket (no limited broadcast while any adapter is eligible), then one unicast per peer; each target's result is reported.
    /// With no adapters it falls back to `send` (the limited broadcast).
    pub fn send_all(&self, line: &str, adapters: &[Adapter], peers: &[Ipv4Addr]) -> Vec<SendReport> {
        let mut reports = Vec::with_capacity(adapters.len().max(1) + peers.len());
        if adapters.is_empty() {
            reports.push(self.send_one(LIMITED_BROADCAST_TARGET, Ipv4Addr::BROADCAST, line));
        }
        reports.extend(adapters.iter().map(|a| self.send_one(&a.name, a.broadcast, line)));
        reports.extend(peers.iter().map(|ip| self.send_one(PEER_TARGET, *ip, line)));
        reports
    }

    fn send_one(&self, target: &str, to: Ipv4Addr, line: &str) -> SendReport {
        let error = self.socket.send_to(line.as_bytes(), SocketAddrV4::new(to, self.port)).err().map(|e| e.raw_os_error().unwrap_or(UNKNOWN_SEND_ERROR));
        SendReport { target: target.to_string(), error }
    }

    /// Reads every pending datagram (up to 64), each truncated to `LAN_MAX_PACKET_BYTES + 1` bytes.
    pub fn drain(&self) -> Vec<(IpAddr, Vec<u8>)> {
        drain_socket(&self.socket)
    }
}

/// `SendReport::target` when no adapter list exists and the limited broadcast is used.
pub const LIMITED_BROADCAST_TARGET: &str = "broadcast";
/// `SendReport::target` of an owner-typed unicast peer.
pub const PEER_TARGET: &str = "peer";
/// `SendReport::error` when the OS gave no code.
const UNKNOWN_SEND_ERROR: i32 = -1;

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
    Neighbors { list, stats: LanStats::default() }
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
        SelfId { nick: "Tui".to_string(), ips: vec![lan_ip(200)], ..SelfId::default() }
    }

    fn rejects_of(table: &Neighbors, reason: Reject) -> u32 {
        table.stats().rejects[reason.index()]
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
        let bidi_me = SelfId { nick: "\u{202E}Tui".to_string(), ips: Vec::new(), ..SelfId::default() };
        assert_eq!(table.accept(lan_ip(7), &with_nick(&bidi_me.nick, 1), ROOM, &bidi_me, 0), Err(Reject::SameNick));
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
        let cases = [(7, "angry"), (7, "Happy"), (8, "hat"), (8, ""), (9, "durian"), (10, "tree"), (10, "sprout\n")];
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
    fn accept_ignores_own_packets_by_ip_and_same_nicknames_from_other_machines() {
        let mut table = Neighbors::default();
        assert_eq!(table.accept(lan_ip(5), &with_nick("Tui", 1), ROOM, &me(), 0), Err(Reject::SameNick));
        assert_eq!(table.accept(lan_ip(200), &with_nick("Khác", 1), ROOM, &me(), 0), Err(Reject::OwnPacket));
        let decomposed_me = SelfId { nick: "Thảo".to_string(), ips: Vec::new(), ..SelfId::default() };
        let decomposed_line = line_with(3, &"Thảo".nfd().collect::<String>());
        assert_eq!(table.accept(lan_ip(6), &decomposed_line, ROOM, &decomposed_me, 0), Err(Reject::SameNick));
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
    fn labels_are_unique_and_the_split_between_own_and_same_nick_is_counted() {
        let mut labels: Vec<&str> = Reject::ALL.iter().map(|r| r.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), Reject::COUNT);
        assert_eq!((Reject::PublicSource.label(), Reject::SameNick.label(), Reject::RateLimited.label()), ("non_lan", "same_nick", "rate"));
    }

    #[test]
    fn every_verdict_is_counted_and_rejected_sources_are_listed() {
        let mut table = Neighbors::default();
        let public: IpAddr = "8.8.8.8".parse().expect("literal");
        let cases = [
            (lan_ip(5), with_nick("An", 1), ROOM, Ok(())),
            (lan_ip(5), with_nick("An", 2), ROOM, Err(Reject::RateLimited)),
            (lan_ip(6), with_nick("Bình", 1), "khác", Err(Reject::WrongRoom)),
            (lan_ip(7), with_nick("Tui", 1), ROOM, Err(Reject::SameNick)),
            (lan_ip(200), with_nick("Gì đó", 1), ROOM, Err(Reject::OwnPacket)),
            (public, with_nick("Ai", 1), ROOM, Err(Reject::PublicSource)),
            (lan_ip(8), b"GIOT|9".to_vec(), ROOM, Err(Reject::BadVersion)),
            (lan_ip(9), b"hello".to_vec(), ROOM, Err(Reject::BadMagic)),
        ];
        for (src, bytes, room, expected) in &cases {
            assert_eq!(table.accept(*src, bytes, room, &me(), 0), *expected);
        }
        let stats = table.stats();
        assert_eq!((stats.datagrams, stats.accepted), (8, 1));
        for reason in [Reject::RateLimited, Reject::WrongRoom, Reject::SameNick, Reject::OwnPacket, Reject::PublicSource, Reject::BadVersion, Reject::BadMagic] {
            assert_eq!(rejects_of(&table, reason), 1, "{reason:?}");
        }
        assert_eq!(stats.rejects.iter().sum::<u32>(), 7);
        let listed: Vec<Reject> = stats.recent.iter().map(|r| r.reason).collect();
        assert_eq!(listed, [Reject::WrongRoom, Reject::SameNick, Reject::PublicSource, Reject::BadVersion, Reject::BadMagic], "own packets and rate limits are counted, not listed");
        assert_eq!(stats.neighbors_max, 1);
    }

    #[test]
    fn the_recent_ring_keeps_eight_and_merges_repeats() {
        let mut table = Neighbors::default();
        for i in 0..12u8 {
            table.accept(lan_ip(i + 20), b"nope", ROOM, &me(), 0).expect_err("bad magic");
        }
        table.accept(lan_ip(31), b"nope", ROOM, &me(), 0).expect_err("bad magic");
        let recent = &table.stats().recent;
        assert_eq!((recent.len(), recent.last().map(|r| (r.src, r.count))), (LAN_RECENT_REJECTS, Some((lan_ip(31), 2))));
        table.clear();
        assert!(table.stats().recent.is_empty() && table.stats().datagrams == 13);
        assert_eq!(table.take_stats().datagrams, 13);
        assert_eq!(table.stats().datagrams, 0);
    }

    #[test]
    fn carrier_grade_and_link_local_sources_pass_and_public_ones_do_not() {
        for ip in ["100.64.0.1", "100.127.255.254", "169.254.12.7", "10.1.2.3", "192.168.0.9"] {
            assert!(is_lan_source(ip.parse().expect("literal"), &[]), "{ip}");
        }
        for ip in ["100.63.255.255", "100.128.0.1", "8.8.8.8", "127.0.0.1", "0.0.0.0", "224.0.0.1", "255.255.255.255", "169.253.1.1"] {
            assert!(!is_lan_source(ip.parse().expect("literal"), &[]), "{ip}");
        }
        assert!(!is_lan_source(IpAddr::V6(Ipv6Addr::LOCALHOST), &[]));
        let nets = [(Ipv4Addr::new(203, 0, 113, 7), 24)];
        assert!(is_lan_source("203.0.113.200".parse().expect("literal"), &nets), "inside an own adapter subnet");
        assert!(!is_lan_source("203.0.114.1".parse().expect("literal"), &nets));
        assert!(!is_lan_source("203.0.113.255".parse().expect("literal"), &[(Ipv4Addr::new(203, 0, 113, 7), 0)]), "a /0 net never widens acceptance");
        let mut table = Neighbors::default();
        let cgnat = SelfId { nets: vec![(Ipv4Addr::new(203, 0, 113, 7), 24)], ..me() };
        assert_eq!(table.accept("100.64.1.9".parse().expect("literal"), &with_nick("An", 1), ROOM, &me(), 0), Ok(()));
        assert_eq!(table.accept("203.0.113.9".parse().expect("literal"), &with_nick("Bình", 1), ROOM, &cgnat, 0), Ok(()));
    }

    #[test]
    fn two_sources_with_one_nickname_are_one_neighbor() {
        let mut table = Neighbors::default();
        table.accept(lan_ip(5), &with_nick("An", 3), ROOM, &me(), 0).expect("valid");
        assert_eq!(table.accept(lan_ip(6), &with_nick("An", 3), ROOM, &me(), 5_000), Err(Reject::RateLimited), "the same coworker on a second adapter");
        table.accept(lan_ip(6), &with_nick("An", 4), ROOM, &me(), 60_000).expect("valid");
        assert_eq!((table.len(), table.room_total(0), table.sorted_by_nick()[0].ip), (1, 4, lan_ip(6)));
    }

    #[test]
    fn peers_are_valid_lan_literals_deduplicated_and_capped() {
        let raw: Vec<String> = ["10.0.0.5", " 10.0.0.5 ", "192.168.1.7", "8.8.8.8", "not an ip", "::1", "127.0.0.1", "100.64.0.2", "169.254.1.1"].map(String::from).to_vec();
        assert_eq!(parse_peers(&raw), ["10.0.0.5", "192.168.1.7", "100.64.0.2", "169.254.1.1"].map(|s| s.parse::<Ipv4Addr>().expect("literal")));
        let many: Vec<String> = (1..=20).map(|i| format!("10.0.0.{i}")).collect();
        assert_eq!(parse_peers(&many).len(), LAN_PEERS_MAX);
        assert!(parse_peers(&[]).is_empty());
    }

    #[test]
    fn the_directed_broadcast_of_an_adapter_follows_its_prefix() {
        let net = |ip: [u8; 4], prefix| Adapter::new("x".into(), 1, Ipv4Addr::from(ip), prefix);
        assert_eq!(net([10, 20, 3, 15], 24).broadcast, Ipv4Addr::new(10, 20, 3, 255));
        assert_eq!(net([172, 28, 80, 1], 20).broadcast, Ipv4Addr::new(172, 28, 95, 255));
        assert_eq!(net([10, 0, 0, 5], 30).broadcast, Ipv4Addr::new(10, 0, 0, 7));
        assert_eq!(net([192, 168, 1, 9], 16).broadcast, Ipv4Addr::new(192, 168, 255, 255));
        assert_eq!(net([192, 168, 1, 9], 0).broadcast, Ipv4Addr::BROADCAST);
        assert_eq!(net([192, 168, 1, 9], 24).net(), (Ipv4Addr::new(192, 168, 1, 9), 24));
    }

    #[test]
    fn send_all_reaches_the_adapter_broadcast_and_each_peer_and_reports_each() {
        let first = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind first receiver");
        let port = first.local_addr().expect("address").port();
        let Ok(second) = UdpSocket::bind((Ipv4Addr::new(127, 0, 0, 2), port)) else { return };
        for receiver in [&first, &second] {
            receiver.set_read_timeout(Some(Duration::from_millis(500))).expect("read timeout");
        }
        let link = LanLink { socket: UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).expect("bind sender"), port };
        let adapters = [Adapter::new("loop".into(), 1, Ipv4Addr::LOCALHOST, 32)];
        let reports = link.send_all("GIOT|test", &adapters, &[Ipv4Addr::new(127, 0, 0, 2)]);
        assert_eq!(reports, [SendReport { target: "loop".into(), error: None }, SendReport { target: PEER_TARGET.into(), error: None }]);
        for receiver in [&first, &second] {
            let mut buf = [0u8; 64];
            let (len, _) = receiver.recv_from(&mut buf).expect("datagram arrives");
            assert_eq!(&buf[..len], b"GIOT|test");
        }
        let fallback = link.send_all("GIOT|test", &[], &[]);
        assert_eq!(fallback.iter().map(|r| r.target.as_str()).collect::<Vec<_>>(), [LIMITED_BROADCAST_TARGET]);
    }
}
