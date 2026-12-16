//! IPv4 adapter list for LAN sends (docs/arch/architecture.md § LAN): `GetAdaptersAddresses(AF_INET, ...)` with a size query first and a retry on `ERROR_BUFFER_OVERFLOW`.
//! Eligible: operationally up, not loopback (IfType 24) or tunnel (131), an IPv4 unicast address, prefix at most 30. Everything else is named in `skipped`.

use crate::lan::Adapter;
use crate::tuning::LAN_ADAPTERS_MAX;
use std::net::Ipv4Addr;
use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

const IF_TYPE_LOOPBACK: u32 = 24;
const IF_TYPE_TUNNEL: u32 = 131;
/// A /31 or /32 has no usable directed broadcast.
const PREFIX_MAX: u8 = 30;
const SIZE_RETRIES: usize = 3;

/// One adapter as Windows reports it, before the eligibility rules.
#[derive(Clone, Debug, PartialEq, Eq)]
struct RawAdapter {
    name: String,
    if_index: u32,
    up: bool,
    if_type: u32,
    /// Every IPv4 unicast address with its on-link prefix length.
    addrs: Vec<(Ipv4Addr, u8)>,
}

/// `(eligible, skipped names)`, at most `tuning::LAN_ADAPTERS_MAX` eligible; `Err(win32 error)` when the call fails (the caller falls back to the limited broadcast and says so in the diagnostics).
pub fn enumerate() -> Result<(Vec<Adapter>, Vec<String>), u32> {
    read_raw().map(|raw| select(&raw))
}

fn select(raw: &[RawAdapter]) -> (Vec<Adapter>, Vec<String>) {
    let mut eligible = Vec::new();
    let mut skipped = Vec::new();
    for a in raw {
        let usable: Vec<&(Ipv4Addr, u8)> = a.addrs.iter().filter(|(ip, prefix)| *prefix <= PREFIX_MAX && !ip.is_loopback() && !ip.is_unspecified()).collect();
        let fine = a.up && a.if_type != IF_TYPE_LOOPBACK && a.if_type != IF_TYPE_TUNNEL && !usable.is_empty();
        if fine {
            eligible.extend(usable.into_iter().map(|(ip, prefix)| Adapter::new(a.name.clone(), a.if_index, *ip, *prefix)));
        } else if a.if_type == IF_TYPE_LOOPBACK || a.if_type == IF_TYPE_TUNNEL || !a.addrs.is_empty() {
            skipped.push(a.name.clone());
        }
    }
    eligible.truncate(LAN_ADAPTERS_MAX);
    (eligible, skipped)
}

fn read_raw() -> Result<Vec<RawAdapter>, u32> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 15_000;
    for _ in 0..SIZE_RETRIES {
        // u64 words keep the buffer aligned for the struct chain Windows writes into it.
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let head = buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        let code = unsafe { GetAdaptersAddresses(u32::from(AF_INET.0), flags, None, Some(head), &mut size) };
        match code {
            c if c == ERROR_SUCCESS.0 => return Ok(walk(head)),
            c if c == ERROR_BUFFER_OVERFLOW.0 => continue,
            c => return Err(c),
        }
    }
    Err(ERROR_BUFFER_OVERFLOW.0)
}

/// Follows the `Next` chain inside the buffer the caller still owns.
fn walk(head: *const IP_ADAPTER_ADDRESSES_LH) -> Vec<RawAdapter> {
    let mut out = Vec::new();
    let mut node = head;
    while let Some(a) = unsafe { node.as_ref() } {
        let mut addrs = Vec::new();
        let mut unicast = a.FirstUnicastAddress;
        while let Some(u) = unsafe { unicast.as_ref() } {
            if let Some(sin) = unsafe { u.Address.lpSockaddr.cast::<SOCKADDR_IN>().as_ref() } {
                if sin.sin_family == AF_INET {
                    let octets = unsafe { sin.sin_addr.S_un.S_addr }.to_ne_bytes();
                    addrs.push((Ipv4Addr::from(octets), u.OnLinkPrefixLength));
                }
            }
            unicast = u.Next;
        }
        let name = unsafe { a.FriendlyName.to_string() }.unwrap_or_default();
        let if_index = unsafe { a.Anonymous1.Anonymous.IfIndex };
        out.push(RawAdapter { name, if_index, up: a.OperStatus == IfOperStatusUp, if_type: a.IfType, addrs });
        node = a.Next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(name: &str, up: bool, if_type: u32, addrs: &[(Ipv4Addr, u8)]) -> RawAdapter {
        RawAdapter { name: name.to_string(), if_index: 1, up, if_type, addrs: addrs.to_vec() }
    }

    const LAN: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 20);

    #[test]
    fn only_up_non_loopback_non_tunnel_adapters_with_a_wide_enough_prefix_are_eligible() {
        let list = [
            raw("Wi-Fi", true, 71, &[(LAN, 24)]),
            raw("Loopback", true, IF_TYPE_LOOPBACK, &[(Ipv4Addr::LOCALHOST, 8)]),
            raw("VPN", true, IF_TYPE_TUNNEL, &[(Ipv4Addr::new(10, 8, 0, 2), 24)]),
            raw("Point to point", true, 6, &[(Ipv4Addr::new(10, 9, 0, 2), 31)]),
            raw("Ethernet (cable out)", false, 6, &[(Ipv4Addr::new(169, 254, 3, 4), 16)]),
            raw("Bluetooth", false, 6, &[]),
        ];
        let (eligible, skipped) = select(&list);
        assert_eq!(eligible.iter().map(|a| (a.name.as_str(), a.ip)).collect::<Vec<_>>(), vec![("Wi-Fi", LAN)]);
        assert_eq!(eligible[0].broadcast, Ipv4Addr::new(192, 168, 1, 255));
        assert_eq!(skipped, vec!["Loopback", "VPN", "Point to point", "Ethernet (cable out)"], "an adapter with no address at all is not worth naming");
    }

    #[test]
    fn the_list_is_capped_and_a_second_address_of_one_adapter_counts() {
        let many: Vec<RawAdapter> = (0..12).map(|i| raw(&format!("nic{i}"), true, 6, &[(Ipv4Addr::new(10, 0, i, 5), 24)])).collect();
        assert_eq!(select(&many).0.len(), LAN_ADAPTERS_MAX);
        let two = [raw("dock", true, 6, &[(LAN, 24), (Ipv4Addr::new(172, 16, 4, 9), 20)])];
        assert_eq!(select(&two).0.len(), 2);
    }

    #[test]
    fn the_live_call_answers_without_panicking() {
        if let Ok((eligible, _)) = enumerate() {
            assert!(eligible.len() <= LAN_ADAPTERS_MAX);
            assert!(eligible.iter().all(|a| a.prefix <= PREFIX_MAX && !a.ip.is_loopback()));
        }
    }
}
