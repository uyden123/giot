//! Read-only Windows Firewall check through `INetFwPolicy2` (COM; needs no admin). Never writes a rule (docs/arch/architecture.md § LAN diagnostics).

use crate::lan_diag::FirewallVerdict;
use std::path::Path;
use windows::core::Interface;
use windows::Win32::Foundation::VARIANT_BOOL;
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, INetFwRule, NetFwPolicy2, NET_FW_ACTION_ALLOW, NET_FW_ACTION_BLOCK, NET_FW_MODIFY_STATE_GP_OVERRIDE, NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE,
    NET_FW_PROFILE2_PUBLIC, NET_FW_PROFILE_TYPE2, NET_FW_RULE_DIR_IN,
};
use windows::Win32::System::Com::{CoCreateInstance, IDispatch, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Ole::IEnumVARIANT;
use windows::Win32::System::Variant::VARIANT;

const PROTOCOL_UDP: i32 = 17;
const PROTOCOL_ANY: i32 = 256;
/// Rules past this many are not read (a hardened machine can list thousands; this keeps the query to tens of ms).
const RULES_MAX: usize = 4_000;

/// What the query found, before it is turned into a verdict.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Facts {
    firewall_on: bool,
    default_inbound_allows: bool,
    public_profile: bool,
    gp_overrides_local_rules: bool,
    allow_rule: bool,
    block_rule: bool,
}

fn decide(f: &Facts) -> FirewallVerdict {
    if !f.firewall_on || f.default_inbound_allows && !f.block_rule {
        return if f.firewall_on { FirewallVerdict::Allowed } else { FirewallVerdict::FirewallOff };
    }
    match (f.block_rule, f.allow_rule) {
        (true, _) => FirewallVerdict::BlockRule,
        (false, true) => FirewallVerdict::Allowed,
        _ if f.gp_overrides_local_rules => FirewallVerdict::GpOverridesLocalRules,
        _ if f.public_profile => FirewallVerdict::PublicProfile,
        _ => FirewallVerdict::NoAllowRule,
    }
}

/// Current profile bits, per-profile enabled and default inbound action, the Group Policy override (`LocalPolicyModifyState`), and the enabled inbound rules matching `exe` (or empty application), UDP and `port` on the current profile.
/// Any COM failure returns `Unknown(hresult)`. Takes tens of milliseconds: call once per socket open and when the diagnostics open, never per Tick.
pub fn verdict(exe: &Path, port: u16) -> FirewallVerdict {
    match query(exe, port) {
        Ok(facts) => decide(&facts),
        Err(e) => FirewallVerdict::Unknown(e.code().0),
    }
}

fn query(exe: &Path, port: u16) -> windows::core::Result<Facts> {
    let policy: INetFwPolicy2 = unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }?;
    let current = unsafe { policy.CurrentProfileTypes() }?;
    let profiles = [NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE, NET_FW_PROFILE2_PUBLIC];
    let active: Vec<NET_FW_PROFILE_TYPE2> = profiles.into_iter().filter(|p| current & p.0 != 0).collect();
    let mut facts = Facts { public_profile: current & NET_FW_PROFILE2_PUBLIC.0 != 0, ..Facts::default() };
    for profile in &active {
        let on = unsafe { policy.get_FirewallEnabled(*profile) }? != VARIANT_BOOL(0);
        facts.firewall_on |= on;
        if on {
            facts.default_inbound_allows |= unsafe { policy.get_DefaultInboundAction(*profile) }? == NET_FW_ACTION_ALLOW;
        }
    }
    facts.gp_overrides_local_rules = unsafe { policy.LocalPolicyModifyState() }? == NET_FW_MODIFY_STATE_GP_OVERRIDE;
    if !facts.firewall_on {
        return Ok(facts);
    }
    let exe = exe.to_string_lossy().to_lowercase();
    let items = unsafe { policy.Rules()?._NewEnum() }?.cast::<IEnumVARIANT>()?;
    for _ in 0..RULES_MAX {
        let mut slot = [VARIANT::default()];
        let mut fetched = 0u32;
        if unsafe { items.Next(&mut slot, &mut fetched) }.0 != 0 || fetched == 0 {
            break;
        }
        let Ok(rule) = IDispatch::try_from(&slot[0]).and_then(|d| d.cast::<INetFwRule>()) else { continue };
        match rule_effect(&rule, current, &exe, port) {
            Some(NET_FW_ACTION_ALLOW) => facts.allow_rule = true,
            Some(NET_FW_ACTION_BLOCK) => facts.block_rule = true,
            _ => {}
        }
    }
    Ok(facts)
}

/// The action of `rule` when it is an enabled inbound UDP rule for our exe (or any program) and port on the current profile.
fn rule_effect(rule: &INetFwRule, current: i32, exe: &str, port: u16) -> Option<windows::Win32::NetworkManagement::WindowsFirewall::NET_FW_ACTION> {
    unsafe {
        if rule.Enabled().ok()? == VARIANT_BOOL(0) || rule.Direction().ok()? != NET_FW_RULE_DIR_IN {
            return None;
        }
        let protocol = rule.Protocol().ok()?;
        if protocol != PROTOCOL_UDP && protocol != PROTOCOL_ANY || rule.Profiles().ok()? & current == 0 {
            return None;
        }
        let program = rule.ApplicationName().map(|b| b.to_string().to_lowercase()).unwrap_or_default();
        let ports = rule.LocalPorts().map(|b| b.to_string()).unwrap_or_default();
        (program_matches(&program, exe) && port_matches(&ports, port)).then(|| rule.Action().ok()).flatten()
    }
}

/// An empty or `*` application means every program.
fn program_matches(rule_program: &str, exe: &str) -> bool {
    rule_program.is_empty() || rule_program == "*" || rule_program == exe
}

/// `LocalPorts` is empty or `*` for every port, else a comma list of ports and `a-b` ranges.
fn port_matches(spec: &str, port: u16) -> bool {
    let spec = spec.trim();
    if spec.is_empty() || spec == "*" {
        return true;
    }
    spec.split(',').map(str::trim).any(|part| match part.split_once('-') {
        Some((lo, hi)) => matches!((lo.trim().parse::<u16>(), hi.trim().parse::<u16>()), (Ok(lo), Ok(hi)) if (lo..=hi).contains(&port)),
        None => part.parse::<u16>() == Ok(port),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(f: impl FnOnce(&mut Facts)) -> FirewallVerdict {
        let mut base = Facts { firewall_on: true, ..Facts::default() };
        f(&mut base);
        decide(&base)
    }

    #[test]
    fn the_verdict_follows_the_cause_table() {
        assert_eq!(facts(|f| f.firewall_on = false), FirewallVerdict::FirewallOff);
        assert_eq!(facts(|f| f.default_inbound_allows = true), FirewallVerdict::Allowed);
        assert_eq!(facts(|f| {
            f.default_inbound_allows = true;
            f.block_rule = true;
        }), FirewallVerdict::BlockRule);
        assert_eq!(facts(|f| f.allow_rule = true), FirewallVerdict::Allowed);
        assert_eq!(facts(|f| {
            f.allow_rule = true;
            f.block_rule = true;
        }), FirewallVerdict::BlockRule, "a block rule beats an allow rule");
        assert_eq!(facts(|f| f.gp_overrides_local_rules = true), FirewallVerdict::GpOverridesLocalRules);
        assert_eq!(facts(|f| f.public_profile = true), FirewallVerdict::PublicProfile);
        assert_eq!(facts(|_| {}), FirewallVerdict::NoAllowRule);
    }

    #[test]
    fn rule_ports_and_programs_match_the_way_windows_writes_them() {
        for yes in ["", "*", "47231", "80, 47231", "47000-47999", "1-10,47231"] {
            assert!(port_matches(yes, 47231), "{yes:?}");
        }
        for no in ["80", "47232", "1-10", "x", "47232-47240"] {
            assert!(!port_matches(no, 47231), "{no:?}");
        }
        assert!(program_matches("", "c:\\giot.exe") && program_matches("c:\\giot.exe", "c:\\giot.exe"));
        assert!(!program_matches("c:\\other.exe", "c:\\giot.exe"));
    }

    #[test]
    fn the_live_query_returns_without_panicking() {
        crate::win::init_com();
        let _ = verdict(Path::new("C:\\giot-test\\giot.exe"), 47231);
    }
}
