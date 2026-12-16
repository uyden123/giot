//! What the shell knows about its LAN socket that the pure world does not: the adapters, the per-adapter send and receive counts, the firewall verdict at open and the silence rules (docs/arch/architecture.md § LAN diagnostics and robustness).
//! Counts and own-machine facts only: nothing about another machine is ever written to disk.

use crate::lan::{Adapter, LanStats, SendReport};
use crate::lan_diag::{AdapterStat, ClosedWhy, FirewallVerdict, LanDiag, SocketState};
use crate::time::{Date, TimeOfDay};
use crate::tuning::{LAN_BLOCKER_BALLOON_S, LAN_SILENT_MIN_SENT, LAN_SILENT_NOTICE_S};
use std::net::{IpAddr, Ipv4Addr};

const MSG_NOBODY: &str = "Tui chưa thấy ai trong phòng. Bấm chuột phải vào Giọt dưới khay, chọn Cả phòng hôm nay rồi Kiểm tra LAN để xem vì sao nha.";
const MSG_BLOCKED: &str = "Tường lửa Windows có vẻ đang chặn tin từ máy khác gửi tới Giọt. Mở Kiểm tra LAN để xem cách sửa nha.";

/// A balloon to show and, for the blocker one, which verdict it was about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Balloon {
    pub text: &'static str,
}

#[derive(Default)]
pub(super) struct LanState {
    adapters: Vec<AdapterStat>,
    skipped: Vec<String>,
    enumeration_failed: bool,
    /// Wall-clock time and monotonic ms of the open socket; `None` while closed.
    opened: Option<(TimeOfDay, u64)>,
    port: u16,
    sent_total: u32,
    last_error: Option<(String, TimeOfDay)>,
    firewall: Option<FirewallVerdict>,
    bind_error: Option<i32>,
    logged_send_errors: Vec<String>,
    foreign_seen: bool,
    silent_logged: bool,
    nobody_balloon_day: Option<Date>,
    blocker_told: Vec<FirewallVerdict>,
}

impl LanState {
    /// The socket opened: counters restart, the firewall verdict is kept for the diagnostics and the log line is returned.
    pub fn opened(&mut self, now: TimeOfDay, now_ms: u64, port: u16, firewall: FirewallVerdict) -> String {
        self.opened = Some((now, now_ms));
        self.port = port;
        self.bind_error = None;
        self.sent_total = 0;
        self.last_error = None;
        self.logged_send_errors.clear();
        self.foreign_seen = false;
        self.silent_logged = false;
        for row in &mut self.adapters {
            row.sent_ok = 0;
            row.sent_err = 0;
            row.heard = 0;
        }
        let adapters = self.adapters();
        let line = crate::lan_diag::log_open(port, &adapters, &self.skipped);
        self.firewall = Some(firewall);
        line
    }

    /// The bind failed with this Winsock code (`None` when the message carried none).
    pub fn bind_failed(&mut self, port: u16, code: Option<i32>) {
        self.opened = None;
        self.port = port;
        self.bind_error = Some(code.unwrap_or(-1));
    }

    /// The socket closed: the number of datagrams sent while it was open (for the close log line).
    pub fn closed(&mut self) -> u32 {
        self.opened = None;
        self.sent_total
    }

    pub fn is_open(&self) -> bool {
        self.opened.is_some()
    }

    /// Replaces the adapter list with this Tick's enumeration, keeping the counters of adapters that stay; true when the list changed.
    pub fn refresh(&mut self, result: Result<(Vec<Adapter>, Vec<String>), u32>) -> bool {
        let (fresh, skipped, failed) = match result {
            Ok((fresh, skipped)) => (fresh, skipped, false),
            Err(_) => (Vec::new(), Vec::new(), true),
        };
        let same = self.adapters.len() == fresh.len() && self.adapters.iter().zip(&fresh).all(|(row, a)| row.adapter == *a) && self.enumeration_failed == failed;
        let kept: Vec<AdapterStat> = fresh
            .into_iter()
            .map(|adapter| self.adapters.iter().find(|row| row.adapter == adapter).cloned().unwrap_or(AdapterStat { adapter, sent_ok: 0, sent_err: 0, heard: 0 }))
            .collect();
        self.adapters = kept;
        self.skipped = skipped;
        self.enumeration_failed = failed;
        !same
    }

    pub fn adapters(&self) -> Vec<Adapter> {
        self.adapters.iter().map(|row| row.adapter.clone()).collect()
    }

    pub fn own_ips(&self) -> Vec<IpAddr> {
        self.adapters.iter().map(|row| IpAddr::V4(row.adapter.ip)).collect()
    }

    pub fn nets(&self) -> Vec<(Ipv4Addr, u8)> {
        self.adapters.iter().map(|row| row.adapter.net()).collect()
    }

    /// Counts the datagrams of one Tick per adapter whose subnet the sender is in; a datagram from another address means someone else is on the network.
    pub fn heard(&mut self, datagrams: &[(IpAddr, Vec<u8>)]) {
        let own = self.own_ips();
        for (src, _) in datagrams.iter().filter(|(src, _)| !own.contains(src)) {
            self.foreign_seen = true;
            if let IpAddr::V4(v4) = src {
                if let Some(row) = self.adapters.iter_mut().find(|row| in_subnet(*v4, row.adapter.ip, row.adapter.prefix)) {
                    row.heard = row.heard.saturating_add(1);
                }
            }
        }
    }

    /// Records one send round; returns the log lines (the first failure of each target per open, with its Winsock code).
    pub fn sent(&mut self, reports: &[SendReport], now: TimeOfDay) -> Vec<String> {
        let mut lines = Vec::new();
        for report in reports {
            let row = self.adapters.iter_mut().find(|row| row.adapter.name == report.target);
            match (report.error, row) {
                (None, Some(row)) => row.sent_ok = row.sent_ok.saturating_add(1),
                (None, None) => {}
                (Some(code), row) => {
                    if let Some(row) = row {
                        row.sent_err = row.sent_err.saturating_add(1);
                    }
                    self.last_error = Some((format!("gửi tới {} lỗi {code}", report.target), now));
                    if !self.logged_send_errors.contains(&report.target) {
                        lines.push(format!("LAN send failed target={} winsock={code}", report.target));
                        self.logged_send_errors.push(report.target.clone());
                    }
                }
            }
        }
        if reports.iter().any(|r| r.error.is_none()) {
            self.sent_total = self.sent_total.saturating_add(1);
        }
        lines
    }

    /// The silence rules of one Tick: a log line once per open, a balloon about nobody in the room once a day, a balloon about a definite blocker once per verdict per run.
    pub fn silence(&mut self, now_ms: u64, today: Date, neighbors: usize) -> (Option<String>, Option<Balloon>) {
        let Some((_, since_ms)) = self.opened else { return (None, None) };
        let elapsed_s = now_ms.saturating_sub(since_ms) / 1000;
        let log = (!self.silent_logged && elapsed_s >= LAN_SILENT_NOTICE_S && self.sent_total >= LAN_SILENT_MIN_SENT && !self.foreign_seen)
            .then(|| format!("LAN silent sent={} seconds={elapsed_s} foreign_datagrams=0", self.sent_total));
        self.silent_logged |= log.is_some();
        if let Some(verdict) = self.firewall.clone().filter(|v| v.is_blocker() && elapsed_s >= LAN_BLOCKER_BALLOON_S && !self.foreign_seen && !self.blocker_told.contains(v)) {
            self.blocker_told.push(verdict);
            return (log, Some(Balloon { text: MSG_BLOCKED }));
        }
        let nobody = elapsed_s >= LAN_SILENT_NOTICE_S && neighbors == 0 && self.nobody_balloon_day != Some(today);
        if nobody {
            self.nobody_balloon_day = Some(today);
        }
        (log, nobody.then_some(Balloon { text: MSG_NOBODY }))
    }

    pub fn set_firewall(&mut self, verdict: FirewallVerdict) {
        self.firewall = Some(verdict);
    }

    /// The snapshot the diagnostics dialog renders.
    pub fn snapshot(&self, why_closed: ClosedWhy, now: TimeOfDay, stats: LanStats, neighbors: usize, peers: usize, exe_path: String) -> LanDiag {
        let socket = match self.opened {
            Some((since, _)) => SocketState::Open { since, port: self.port },
            None => SocketState::Closed(self.bind_error.map_or(why_closed, ClosedWhy::BindFailed)),
        };
        LanDiag {
            at: now,
            socket,
            firewall: self.firewall.clone().unwrap_or(FirewallVerdict::Unknown(0)),
            adapters: self.adapters.clone(),
            skipped: self.skipped.clone(),
            adapter_enumeration_failed: self.enumeration_failed,
            stats,
            neighbors,
            peers,
            sent_total: self.sent_total,
            last_error: self.last_error.clone(),
            exe_path,
            port: self.port,
        }
    }
}

fn in_subnet(ip: Ipv4Addr, net: Ipv4Addr, prefix: u8) -> bool {
    let mask = if prefix == 0 { 0 } else { u32::MAX << (32 - u32::from(prefix.min(32))) };
    u32::from(ip) & mask == u32::from(net) & mask
}

/// The Winsock code inside a bind error message ("... (os error 10048)").
pub(super) fn os_error_code(message: &str) -> Option<i32> {
    let tail = message.rsplit_once("os error ")?.1;
    tail.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wifi() -> Adapter {
        Adapter::new("Wi-Fi".into(), 7, Ipv4Addr::new(10, 20, 3, 15), 24)
    }

    fn open_state() -> LanState {
        let mut state = LanState::default();
        state.refresh(Ok((vec![wifi()], vec!["VPN".into()])));
        state.opened(TimeOfDay::hm(9, 0), 0, 47231, FirewallVerdict::Allowed);
        state
    }

    fn day() -> Date {
        Date::new(2026, 12, 16).expect("date")
    }

    #[test]
    fn the_open_line_names_adapters_and_the_counters_restart() {
        let mut state = LanState::default();
        state.refresh(Ok((vec![wifi()], vec!["VPN".into()])));
        let line = state.opened(TimeOfDay::hm(9, 0), 0, 47231, FirewallVerdict::Allowed);
        assert!(line.contains("port=47231") && line.contains("Wi-Fi 10.20.3.15/24") && line.contains("skipped=[VPN]"), "{line}");
        assert!(state.is_open());
        assert_eq!(state.closed(), 0);
        assert!(!state.is_open());
    }

    #[test]
    fn a_refresh_keeps_counters_of_adapters_that_stay_and_reports_changes() {
        let mut state = open_state();
        state.sent(&[SendReport { target: "Wi-Fi".into(), error: None }], TimeOfDay::hm(9, 1));
        assert!(!state.refresh(Ok((vec![wifi()], vec![]))), "the same list is no change");
        assert_eq!(state.snapshot(ClosedWhy::Disabled, TimeOfDay::hm(9, 2), LanStats::default(), 0, 0, String::new()).adapters[0].sent_ok, 1);
        assert!(state.refresh(Ok((vec![wifi(), Adapter::new("Dock".into(), 9, Ipv4Addr::new(172, 16, 0, 4), 20)], vec![]))));
        assert!(state.refresh(Err(87)));
        assert!(state.adapters().is_empty());
        let snap = state.snapshot(ClosedWhy::Disabled, TimeOfDay::hm(9, 2), LanStats::default(), 0, 0, String::new());
        assert!(snap.adapter_enumeration_failed);
    }

    #[test]
    fn foreign_datagrams_count_for_the_adapter_whose_subnet_they_come_from() {
        let mut state = open_state();
        let own = IpAddr::V4(Ipv4Addr::new(10, 20, 3, 15));
        let coworker = IpAddr::V4(Ipv4Addr::new(10, 20, 3, 77));
        let far = IpAddr::V4(Ipv4Addr::new(192, 168, 9, 9));
        state.heard(&[(own, vec![]), (coworker, vec![]), (coworker, vec![]), (far, vec![])]);
        let snap = state.snapshot(ClosedWhy::Disabled, TimeOfDay::hm(9, 2), LanStats::default(), 0, 0, String::new());
        assert_eq!(snap.adapters[0].heard, 2, "own packets and other subnets do not count");
        assert!(state.foreign_seen);
    }

    #[test]
    fn a_send_error_is_logged_once_per_target_per_open_with_its_winsock_code() {
        let mut state = open_state();
        let fail = [SendReport { target: "Wi-Fi".into(), error: Some(10051) }];
        assert_eq!(state.sent(&fail, TimeOfDay::hm(9, 3)), vec!["LAN send failed target=Wi-Fi winsock=10051".to_string()]);
        assert!(state.sent(&fail, TimeOfDay::hm(9, 4)).is_empty());
        let snap = state.snapshot(ClosedWhy::Disabled, TimeOfDay::hm(9, 4), LanStats::default(), 0, 0, String::new());
        assert_eq!((snap.adapters[0].sent_err, snap.sent_total), (2, 0));
        assert_eq!(snap.last_error.map(|(what, _)| what), Some("gửi tới Wi-Fi lỗi 10051".to_string()));
    }

    #[test]
    fn silence_logs_once_and_balloons_once_a_day_only_when_nobody_is_seen() {
        let mut state = open_state();
        for _ in 0..LAN_SILENT_MIN_SENT {
            state.sent(&[SendReport { target: "Wi-Fi".into(), error: None }], TimeOfDay::hm(9, 5));
        }
        assert_eq!(state.silence(LAN_SILENT_NOTICE_S * 1000 - 1, day(), 0), (None, None), "not yet");
        let (log, balloon) = state.silence(LAN_SILENT_NOTICE_S * 1000, day(), 0);
        assert!(log.is_some_and(|l| l.starts_with("LAN silent sent=10")));
        assert_eq!(balloon, Some(Balloon { text: MSG_NOBODY }));
        assert_eq!(state.silence(LAN_SILENT_NOTICE_S * 2000, day(), 0), (None, None), "once per open, once a day");
        assert_eq!(state.silence(LAN_SILENT_NOTICE_S * 2000, day().add_days(1), 0).1, Some(Balloon { text: MSG_NOBODY }), "again tomorrow");
        assert_eq!(state.silence(LAN_SILENT_NOTICE_S * 3000, day().add_days(2), 3).1, None, "someone is in the room");
    }

    #[test]
    fn a_definite_firewall_blocker_earns_one_balloon_per_verdict_per_run() {
        let mut state = open_state();
        state.set_firewall(FirewallVerdict::PublicProfile);
        assert_eq!(state.silence(LAN_BLOCKER_BALLOON_S * 1000 - 1, day(), 1).1, None);
        assert_eq!(state.silence(LAN_BLOCKER_BALLOON_S * 1000, day(), 1).1, Some(Balloon { text: MSG_BLOCKED }));
        assert_eq!(state.silence(LAN_BLOCKER_BALLOON_S * 1000 + 1, day(), 1).1, None, "same verdict, same run");
        state.set_firewall(FirewallVerdict::BlockRule);
        assert_eq!(state.silence(LAN_BLOCKER_BALLOON_S * 1000 + 2, day(), 1).1, Some(Balloon { text: MSG_BLOCKED }));
        state.set_firewall(FirewallVerdict::Allowed);
        state.heard(&[(IpAddr::V4(Ipv4Addr::new(10, 20, 3, 77)), vec![])]);
        assert_eq!(state.silence(u64::MAX / 4, day(), 1).1, None, "a datagram from another machine ends the doubt");
    }

    #[test]
    fn a_failed_bind_shows_its_code_and_the_winsock_code_is_read_from_the_message() {
        let mut state = LanState::default();
        state.bind_failed(47231, os_error_code("LAN bind 0.0.0.0:47231: Only one usage of each socket address (os error 10048)"));
        let snap = state.snapshot(ClosedWhy::OutsideShift, TimeOfDay::hm(9, 0), LanStats::default(), 0, 0, String::new());
        assert_eq!(snap.socket, SocketState::Closed(ClosedWhy::BindFailed(10048)));
        assert_eq!(os_error_code("no code here"), None);
        let mut closed = LanState::default();
        assert_eq!(closed.snapshot(ClosedWhy::Disabled, TimeOfDay::hm(9, 0), LanStats::default(), 0, 0, String::new()).socket, SocketState::Closed(ClosedWhy::Disabled));
        assert_eq!(closed.closed(), 0);
    }
}
