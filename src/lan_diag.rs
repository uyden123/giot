//! LAN diagnostics (docs/arch/architecture.md § LAN diagnostics): why a coworker is not seen, in one snapshot.
//! Pure: the shell gathers `LanDiag` (world counters + socket state + adapters + the firewall verdict) and shows `render(&diag)` in a copyable message box (`Effect::ShowLanDiag`).
//! Everything here is RAM only; nothing about other machines is written to disk, and the log gets counts only (`log_open`, `log_close`).

use crate::lan::{Adapter, LanStats, Reject};
use crate::time::TimeOfDay;
use std::fmt::Write;
use std::net::Ipv4Addr;

/// The read-only Windows Firewall check for our exe and port (`win::firewall::verdict`). Never blocking, never changes anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FirewallVerdict {
    /// An enabled inbound allow rule for giot.exe or the port matches the current profile.
    Allowed,
    NoAllowRule,
    BlockRule,
    /// The current network profile is Public (default inbound block, and the prompt's tick-box offers Private only).
    PublicProfile,
    /// Group Policy turns off local rules, so a rule made on this machine is ignored.
    GpOverridesLocalRules,
    FirewallOff,
    /// The COM query failed (HRESULT); shown as unknown, never as a blocker.
    Unknown(i32),
}

impl FirewallVerdict {
    /// A verdict that definitely stops inbound UDP (drives the one-time balloon with `LAN_BLOCKER_BALLOON_S`).
    pub fn is_blocker(&self) -> bool {
        matches!(self, FirewallVerdict::NoAllowRule | FirewallVerdict::BlockRule | FirewallVerdict::PublicProfile | FirewallVerdict::GpOverridesLocalRules)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClosedWhy {
    Disabled,
    NoNickname,
    OutsideShift,
    /// Winsock error code of the failed bind (10048 in use, 10013 denied or excluded port).
    BindFailed(i32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SocketState {
    Open { since: TimeOfDay, port: u16 },
    Closed(ClosedWhy),
}

/// One adapter row: the adapter, datagrams sent to it ok and failed since the open, and datagrams heard from sources inside its subnet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterStat {
    pub adapter: Adapter,
    pub sent_ok: u32,
    pub sent_err: u32,
    pub heard: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanDiag {
    pub at: TimeOfDay,
    pub socket: SocketState,
    pub firewall: FirewallVerdict,
    pub adapters: Vec<AdapterStat>,
    /// Names of adapters skipped (loopback, tunnel, /31 and /32, down), for "why is my VPN not listed".
    pub skipped: Vec<String>,
    /// Enumeration failed: sends fell back to the limited broadcast.
    pub adapter_enumeration_failed: bool,
    pub stats: LanStats,
    pub neighbors: usize,
    pub peers: usize,
    pub sent_total: u32,
    pub last_error: Option<(String, TimeOfDay)>,
    /// Our exe path, for the one-line admin PowerShell command.
    pub exe_path: String,
    pub port: u16,
}

/// The single most likely cause, one variant per row of the cause table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    Closed(ClosedWhy),
    FirewallBlocked,
    PublicProfile,
    GpOverride,
    /// Sent fine, own packets seen, but nothing foreign for the whole window: segmentation or Wi-Fi isolation.
    NoForeignTraffic,
    /// Packets arrive with another room code: the network is fine, the rooms differ.
    WrongRoomHeard,
    /// Packets arrive with our nickname: two machines share a nickname.
    SameNickHeard,
    NonLanSource,
    SendFailing,
    Healthy,
}

/// Picks the hint in the order of the cause table (closed, firewall, public, GP, send errors, wrong room, same nick, non-LAN source, silence, healthy).
pub fn diagnose(d: &LanDiag) -> Hint {
    if let SocketState::Closed(why) = &d.socket {
        return Hint::Closed(why.clone());
    }
    let looks_like_ours = if d.adapter_enumeration_failed { d.stats.rejects[Reject::SameNick.index()] } else { 0 };
    let own = d.stats.rejects[Reject::OwnPacket.index()] + looks_like_ours;
    let foreign = d.stats.datagrams.saturating_sub(own);
    let nothing_seen_yet = foreign == 0;
    if nothing_seen_yet {
        match d.firewall {
            FirewallVerdict::NoAllowRule | FirewallVerdict::BlockRule => return Hint::FirewallBlocked,
            FirewallVerdict::PublicProfile => return Hint::PublicProfile,
            FirewallVerdict::GpOverridesLocalRules => return Hint::GpOverride,
            _ => {}
        }
    }
    if d.last_error.is_some() && d.adapters.iter().all(|a| a.sent_ok == 0) {
        return Hint::SendFailing;
    }
    if d.stats.accepted == 0 {
        let rejected = |r: Reject| d.stats.rejects[r.index()] > 0;
        if rejected(Reject::WrongRoom) {
            return Hint::WrongRoomHeard;
        }
        if rejected(Reject::SameNick) && !d.adapter_enumeration_failed {
            return Hint::SameNickHeard;
        }
        if rejected(Reject::PublicSource) {
            return Hint::NonLanSource;
        }
        if nothing_seen_yet && d.sent_total > 0 {
            return Hint::NoForeignTraffic;
        }
    }
    Hint::Healthy
}

/// The rejected counts the view and the close line show, grouped as the cause table groups them.
struct RejectGroups {
    wrong_room: u32,
    same_nick: u32,
    non_lan: u32,
    rate: u32,
    bad_version: u32,
    bad_magic: u32,
    other: u32,
}

impl RejectGroups {
    fn of(stats: &LanStats) -> RejectGroups {
        let count = |r: Reject| stats.rejects[r.index()];
        let named = [Reject::WrongRoom, Reject::SameNick, Reject::PublicSource, Reject::RateLimited, Reject::BadVersion, Reject::BadMagic, Reject::OwnPacket];
        let other = Reject::ALL.iter().filter(|r| !named.contains(r)).map(|r| count(*r)).sum();
        RejectGroups {
            wrong_room: count(Reject::WrongRoom),
            same_nick: count(Reject::SameNick),
            non_lan: count(Reject::PublicSource),
            rate: count(Reject::RateLimited),
            bad_version: count(Reject::BadVersion),
            bad_magic: count(Reject::BadMagic),
            other,
        }
    }
}

fn closed_text(why: &ClosedWhy) -> String {
    match why {
        ClosedWhy::Disabled => "đóng vì LAN đang tắt trong config".to_string(),
        ClosedWhy::NoNickname => "đóng vì chưa đặt biệt danh".to_string(),
        ClosedWhy::OutsideShift => "đóng vì đang ngoài giờ làm".to_string(),
        ClosedWhy::BindFailed(code) => format!("không mở được cổng (mã {code}: {})", bind_code_hint(*code)),
    }
}

fn bind_code_hint(code: i32) -> &'static str {
    match code {
        10048 => "có chương trình khác đang giữ cổng này",
        10013 => "Windows từ chối hoặc cổng nằm trong dải bị giữ, thử đổi port ở cả hai máy",
        _ => "xem giot.log",
    }
}

fn firewall_text(v: &FirewallVerdict) -> String {
    match v {
        FirewallVerdict::Allowed => "đã có luật cho phép nhận".to_string(),
        FirewallVerdict::NoAllowRule => "chưa có luật cho phép giot.exe nhận tin, Windows có thể đang chặn".to_string(),
        FirewallVerdict::BlockRule => "có luật chặn nhận tin của giot.exe".to_string(),
        FirewallVerdict::PublicProfile => "mạng đang ở chế độ Public, Windows chặn tin đến".to_string(),
        FirewallVerdict::GpOverridesLocalRules => "IT quản lý tường lửa, luật tạo trên máy này bị bỏ qua".to_string(),
        FirewallVerdict::FirewallOff => "tường lửa đang tắt".to_string(),
        FirewallVerdict::Unknown(code) => format!("không đọc được (mã {code})"),
    }
}

fn hint_text(hint: &Hint, d: &LanDiag) -> String {
    let port = d.port;
    match hint {
        Hint::Closed(why) => format!("LAN {}.", closed_text(why)),
        Hint::FirewallBlocked => format!("Tường lửa Windows nhiều khả năng đang chặn UDP {port}. Chạy lệnh bên dưới bằng PowerShell quản trị để mở."),
        Hint::PublicProfile => "Mạng này đang là Public nên Windows chặn tin đến. Đổi mạng sang Private trong Cài đặt > Mạng, hoặc chạy lệnh bên dưới bằng PowerShell quản trị.".to_string(),
        Hint::GpOverride => format!("Tường lửa do IT quản lý. Nhờ IT mở UDP {port} cho giot.exe (chỉ mạng nội bộ)."),
        Hint::NoForeignTraffic => "Giọt đã gửi nhưng chưa nghe được máy nào khác. Mạng có thể lọc broadcast hoặc tách mạng theo phòng, nên chỉ máy cùng mạng con mới thấy nhau. Có thể điền IP đồng nghiệp vào [lan] peers.".to_string(),
        Hint::WrongRoomHeard => "Nghe được đồng nghiệp nhưng khác mã phòng. Mạng ổn, chỉ cần hai bên đặt room giống hệt nhau.".to_string(),
        Hint::SameNickHeard => "Có máy khác đang dùng cùng biệt danh với bạn nên hai bên không thấy nhau. Mỗi máy cần một biệt danh riêng.".to_string(),
        Hint::NonLanSource => "Có gói tới từ địa chỉ ngoài dải mạng nội bộ nên bị bỏ. Kiểm tra xem máy kia có đang ở mạng khác (VPN, mạng ảo) không.".to_string(),
        Hint::SendFailing => "Gửi tin ra mạng đang lỗi, xem mục lỗi gần nhất.".to_string(),
        Hint::Healthy => "Chưa thấy gì bất thường.".to_string(),
    }
}

fn adapter_line(row: &AdapterStat) -> String {
    let a = &row.adapter;
    format!("  {}  {}/{}  quảng bá {}  gửi ok {}, lỗi {}  nghe được {}", a.name, a.ip, a.prefix, a.broadcast, row.sent_ok, row.sent_err, row.heard)
}

/// The copyable text of the message box (Vietnamese labels, the app's voice): socket line, firewall line, adapters table, received and rejected counts, neighbors, last error, the hint and the fix command.
pub fn render(d: &LanDiag) -> String {
    let hint = diagnose(d);
    let groups = RejectGroups::of(&d.stats);
    let mut out = String::new();
    let _ = writeln!(out, "Giọt LAN, {}", d.at);
    let _ = match &d.socket {
        SocketState::Open { since, port } => writeln!(out, "Cổng: đang mở từ {since} (cổng {port})"),
        SocketState::Closed(why) => writeln!(out, "Cổng: {}", closed_text(why)),
    };
    let _ = writeln!(out, "Tường lửa: {}", firewall_text(&d.firewall));
    let _ = writeln!(out, "Card mạng của máy này:");
    for row in &d.adapters {
        let _ = writeln!(out, "{}", adapter_line(row));
    }
    if d.adapter_enumeration_failed {
        let _ = writeln!(out, "  không liệt kê được card mạng, đang gửi broadcast chung");
    } else if d.adapters.is_empty() {
        let _ = writeln!(out, "  không có card mạng nào dùng được");
    }
    if !d.skipped.is_empty() {
        let _ = writeln!(out, "  (bỏ qua: {})", d.skipped.join(", "));
    }
    let own = d.stats.rejects[Reject::OwnPacket.index()];
    let _ = writeln!(out, "Đã gửi: {}. Nhận: {} gói, chấp nhận {}, gói của chính máy này {}.", d.sent_total, d.stats.datagrams, d.stats.accepted, own);
    let _ = writeln!(
        out,
        "Bị loại: sai phòng {} | trùng biệt danh {} | nguồn ngoài mạng nội bộ {} | gửi dồn {} (chỉ để biết) | sai phiên bản {} | sai định dạng {} | khác {}",
        groups.wrong_room, groups.same_nick, groups.non_lan, groups.rate, groups.bad_version, groups.bad_magic, groups.other
    );
    let _ = writeln!(out, "Hàng xóm đang online: {}. IP đồng nghiệp tự điền: {}.", d.neighbors, d.peers);
    if let Some((what, at)) = &d.last_error {
        let _ = writeln!(out, "Lỗi gần nhất: {what} ({at})");
    }
    let _ = writeln!(out, "Gợi ý: {}", hint_text(&hint, d));
    if matches!(hint, Hint::FirewallBlocked | Hint::PublicProfile) {
        let _ = writeln!(out, "{}", firewall_fix_command(&d.exe_path, d.port));
    }
    if !d.stats.recent.is_empty() {
        let _ = writeln!(out, "Nguồn bị loại gần đây (chỉ lưu trong RAM):");
        for r in d.stats.recent.iter().rev() {
            let _ = writeln!(out, "  {} {} x{}", r.src, r.reason.label(), r.count);
        }
    }
    out.trim_end().to_string()
}

/// `New-NetFirewallRule ...` for the exe and port, scoped to `LocalSubnet` and the Domain and Private profiles.
pub fn firewall_fix_command(exe_path: &str, port: u16) -> String {
    format!(
        "New-NetFirewallRule -DisplayName \"Giot LAN\" -Direction Inbound -Program \"{exe_path}\" -Protocol UDP -LocalPort {port} -RemoteAddress LocalSubnet -Profile Domain,Private -Action Allow"
    )
}

/// Event-only log lines (counts and own-machine facts, never another machine's nickname, room or address).
pub fn log_open(port: u16, adapters: &[Adapter], skipped: &[String]) -> String {
    let listed: Vec<String> = adapters.iter().map(|a| format!("{} {}/{}", a.name, a.ip, a.prefix)).collect();
    format!("LAN open port={port} adapters=[{}] skipped=[{}]", listed.join(", "), skipped.join(", "))
}

pub fn log_close(sent: u32, stats: &LanStats) -> String {
    let g = RejectGroups::of(stats);
    let own = stats.rejects[Reject::OwnPacket.index()];
    format!(
        "LAN close sent={sent} datagrams={} accepted={} own={own} rejects{{wrong_room={},same_nick={},non_lan={},rate={},bad_version={},bad_magic={},other={}}} neighbors_max={}",
        stats.datagrams, stats.accepted, g.wrong_room, g.same_nick, g.non_lan, g.rate, g.bad_version, g.bad_magic, g.other, stats.neighbors_max
    )
}

/// Own adapter addresses as `Ipv4Addr` for `SelfId` (own-packet check).
pub fn own_ips(adapters: &[Adapter]) -> Vec<Ipv4Addr> {
    adapters.iter().map(|a| a.ip).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lan::RecentReject;
    use std::net::IpAddr;

    fn wifi() -> AdapterStat {
        AdapterStat { adapter: Adapter::new("Wi-Fi".into(), 7, Ipv4Addr::new(10, 20, 3, 15), 24), sent_ok: 12, sent_err: 0, heard: 0 }
    }

    fn base() -> LanDiag {
        LanDiag {
            at: TimeOfDay::hm(14, 32),
            socket: SocketState::Open { since: TimeOfDay::hm(9, 1), port: 47231 },
            firewall: FirewallVerdict::Allowed,
            adapters: vec![wifi()],
            skipped: vec!["Loopback".into()],
            adapter_enumeration_failed: false,
            stats: LanStats::default(),
            neighbors: 0,
            peers: 0,
            sent_total: 12,
            last_error: None,
            exe_path: r"C:\Giot\giot.exe".into(),
            port: 47231,
        }
    }

    fn with_rejects(reasons: &[(Reject, u32)], datagrams: u32, accepted: u32) -> LanStats {
        let mut stats = LanStats { datagrams, accepted, ..LanStats::default() };
        for (reason, n) in reasons {
            stats.rejects[reason.index()] = *n;
        }
        stats
    }

    #[test]
    fn the_fix_command_names_the_program_port_and_scope() {
        let c = firewall_fix_command(r"C:\Giot\giot.exe", 47231);
        assert!(c.contains(r#"-Program "C:\Giot\giot.exe""#) && c.contains("-LocalPort 47231") && c.contains("LocalSubnet") && c.contains("Domain,Private"));
        assert!(FirewallVerdict::PublicProfile.is_blocker() && !FirewallVerdict::Unknown(1).is_blocker());
    }

    #[test]
    fn the_hint_follows_the_cause_table_order() {
        let closed = LanDiag { socket: SocketState::Closed(ClosedWhy::BindFailed(10048)), firewall: FirewallVerdict::BlockRule, ..base() };
        assert_eq!(diagnose(&closed), Hint::Closed(ClosedWhy::BindFailed(10048)));
        for (verdict, hint) in [
            (FirewallVerdict::NoAllowRule, Hint::FirewallBlocked),
            (FirewallVerdict::BlockRule, Hint::FirewallBlocked),
            (FirewallVerdict::PublicProfile, Hint::PublicProfile),
            (FirewallVerdict::GpOverridesLocalRules, Hint::GpOverride),
        ] {
            assert_eq!(diagnose(&LanDiag { firewall: verdict, ..base() }), hint);
        }
        let failing = LanDiag { last_error: Some(("10051".into(), TimeOfDay::hm(14, 30))), adapters: vec![AdapterStat { sent_ok: 0, sent_err: 3, ..wifi() }], ..base() };
        assert_eq!(diagnose(&failing), Hint::SendFailing);
        let partial = LanDiag { last_error: Some(("10051".into(), TimeOfDay::hm(14, 30))), ..base() };
        assert_ne!(diagnose(&partial), Hint::SendFailing, "one adapter still sends");
        let heard = |reasons: &[(Reject, u32)], accepted| LanDiag { stats: with_rejects(reasons, reasons.iter().map(|r| r.1).sum::<u32>() + accepted, accepted), ..base() };
        assert_eq!(diagnose(&heard(&[(Reject::WrongRoom, 2), (Reject::SameNick, 1)], 0)), Hint::WrongRoomHeard);
        assert_eq!(diagnose(&heard(&[(Reject::SameNick, 3)], 0)), Hint::SameNickHeard);
        assert_eq!(diagnose(&LanDiag { adapter_enumeration_failed: true, ..heard(&[(Reject::SameNick, 3)], 0) }), Hint::NoForeignTraffic, "our own packets look like a same nickname without an adapter list");
        assert_eq!(diagnose(&heard(&[(Reject::PublicSource, 1)], 0)), Hint::NonLanSource);
        assert_eq!(diagnose(&heard(&[(Reject::OwnPacket, 12)], 0)), Hint::NoForeignTraffic);
        assert_eq!(diagnose(&base()), Hint::NoForeignTraffic);
        assert_eq!(diagnose(&LanDiag { sent_total: 0, ..base() }), Hint::Healthy, "nothing sent yet, nothing to judge");
        let fine = LanDiag { firewall: FirewallVerdict::NoAllowRule, neighbors: 2, ..heard(&[(Reject::WrongRoom, 4), (Reject::RateLimited, 9)], 5) };
        assert_eq!(diagnose(&fine), Hint::Healthy, "traffic got through, so the firewall and the other rooms are not the problem");
    }

    #[test]
    fn the_view_lists_every_section_and_only_offers_the_command_when_it_helps() {
        let mut d = base();
        d.stats = with_rejects(&[(Reject::OwnPacket, 12), (Reject::SameNick, 3), (Reject::RateLimited, 24)], 39, 0);
        d.stats.recent.push(RecentReject { src: IpAddr::V4(Ipv4Addr::new(10, 20, 3, 77)), reason: Reject::SameNick, count: 3 });
        d.last_error = Some(("gửi tới 10.20.3.255 lỗi 10051".into(), TimeOfDay::hm(14, 30)));
        let text = render(&d);
        for needle in ["Giọt LAN, 14:32", "đang mở từ 09:01 (cổng 47231)", "Wi-Fi  10.20.3.15/24  quảng bá 10.20.3.255", "bỏ qua: Loopback", "trùng biệt danh 3", "gửi dồn 24", "Lỗi gần nhất", "Gợi ý: Có máy khác", "10.20.3.77 same_nick x3"] {
            assert!(text.contains(needle), "missing {needle:?} in:\n{text}");
        }
        assert!(!text.contains('\u{2013}') && !text.contains('\u{2014}'));
        assert!(!text.contains("New-NetFirewallRule"));
        let blocked = render(&LanDiag { firewall: FirewallVerdict::PublicProfile, ..base() });
        assert!(blocked.contains("Public") && blocked.contains("New-NetFirewallRule") && blocked.contains(r"C:\Giot\giot.exe"));
        let closed = render(&LanDiag { socket: SocketState::Closed(ClosedWhy::NoNickname), adapter_enumeration_failed: true, adapters: vec![], skipped: vec![], ..base() });
        assert!(closed.contains("chưa đặt biệt danh") && closed.contains("không liệt kê được card mạng"));
    }

    #[test]
    fn log_lines_carry_counts_and_own_adapters_only() {
        let adapters = [Adapter::new("Wi-Fi".into(), 7, Ipv4Addr::new(10, 20, 3, 15), 24)];
        assert_eq!(log_open(47231, &adapters, &["Loopback".into()]), "LAN open port=47231 adapters=[Wi-Fi 10.20.3.15/24] skipped=[Loopback]");
        let mut stats = with_rejects(&[(Reject::RateLimited, 19), (Reject::SameNick, 2), (Reject::BadNick, 1), (Reject::TableFull, 1), (Reject::OwnPacket, 5)], 388, 360);
        stats.neighbors_max = 6;
        stats.recent.push(RecentReject { src: IpAddr::V4(Ipv4Addr::new(10, 20, 3, 77)), reason: Reject::SameNick, count: 2 });
        let line = log_close(420, &stats);
        assert_eq!(line, "LAN close sent=420 datagrams=388 accepted=360 own=5 rejects{wrong_room=0,same_nick=2,non_lan=0,rate=19,bad_version=0,bad_magic=0,other=2} neighbors_max=6");
        assert!(!line.contains("10.20.3.77"));
    }
}
