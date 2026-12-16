//! Optional auto-update core (docs/arch/architecture.md § Update). Pure functions only: the shell does the network (WinHTTP on a short-lived thread), the SHA-256 (BCrypt) and the file swap.
//! Flow: `UpdateConfig::auto_check` (off by default; weekly, inside the shift) or the panel's "Kiểm tra cập nhật" -> fetch `SHA256SUMS.txt` of the latest release -> `parse_sums` + `plan` against the running `Version`
//! -> download `giot.exe` -> verify its SHA-256 equals the listed sum -> write `giot.new.exe` beside the exe -> the user confirms -> rename the running exe to `giot.old.exe`, move the new one in, restart with `--updated`,
//! delete `giot.old.exe` on the next start. Any failure leaves the current exe untouched and `UpdateStatus::Failed` says why. The only host ever contacted is github.com.

use serde::{Deserialize, Serialize};

pub const RELEASES_HOST: &str = "github.com";
/// Path of the checksum list of the latest release.
pub const SUMS_PATH: &str = "/uyden123/giot/releases/latest/download/SHA256SUMS.txt";
/// Path of the raw exe of a tagged release, `{}` = the version.
pub const EXE_PATH_FMT: &str = "/uyden123/giot/releases/download/{}/giot.exe";
pub const EXE_NAME: &str = "giot.exe";
pub const NEW_EXE_NAME: &str = "giot.new.exe";
pub const OLD_EXE_NAME: &str = "giot.old.exe";
/// Command-line flag the restarted exe carries.
pub const UPDATED_FLAG: &str = "--updated";
/// Automatic checks are at least this many days apart.
pub const AUTO_CHECK_MIN_DAYS: i64 = 7;
/// Hard caps on what the thread reads (a checksum list is a few hundred bytes; the exe a few MB).
pub const SUMS_MAX_BYTES: usize = 16 * 1024;
pub const EXE_MAX_BYTES: usize = 64 * 1024 * 1024;

/// `major.minor.patch`, no `v` prefix (release.A3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    /// `1.2.3` or `v1.2.3` (a leading `v` is tolerated on input only); anything else `None`.
    pub fn parse(s: &str) -> Option<Version> {
        let mut parts = s.strip_prefix('v').unwrap_or(s).split('.');
        let mut next = || {
            let part = parts.next()?;
            let canonical = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) && !(part.len() > 1 && part.starts_with('0'));
            canonical.then(|| part.parse::<u32>().ok()).flatten()
        };
        let version = Version { major: next()?, minor: next()?, patch: next()? };
        parts.next().is_none().then_some(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// One line of `SHA256SUMS.txt`: `<64 hex>  <file name>` (two spaces or ` *` as `sha256sum` writes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SumEntry {
    pub hash: [u8; 32],
    pub name: String,
}

/// Every well-formed line; anything else (blank lines, comments, short or non-hex hashes, a missing name) is ignored.
pub fn parse_sums(text: &str) -> Vec<SumEntry> {
    text.lines().filter_map(parse_sum_line).collect()
}

fn parse_sum_line(line: &str) -> Option<SumEntry> {
    let (hex, rest) = line.trim_end().split_at_checked(HASH_HEX_CHARS)?;
    let rest = rest.strip_prefix(' ')?;
    let name = rest.trim_start_matches(' ');
    let name = name.strip_prefix('*').unwrap_or(name);
    if name.is_empty() || name.chars().any(char::is_control) {
        return None;
    }
    Some(SumEntry { hash: decode_hash(hex)?, name: name.to_string() })
}

const HASH_HEX_CHARS: usize = 64;

fn decode_hash(hex: &str) -> Option<[u8; 32]> {
    let mut hash = [0u8; 32];
    for (byte, pair) in hash.iter_mut().zip(hex.as_bytes().chunks(2)) {
        let digits = std::str::from_utf8(pair).ok().filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()))?;
        *byte = u8::from_str_radix(digits, 16).ok()?;
    }
    (hex.len() == HASH_HEX_CHARS).then_some(hash)
}

/// What the check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    UpToDate,
    /// A newer release: its version, the expected SHA-256 of `giot.exe` and the zip's file name for the notes.
    Newer { version: Version, exe_hash: [u8; 32], zip_name: Option<String> },
    /// The list has no usable `giot.exe` entry or no version in the zip name.
    Unusable(String),
}

/// Compares the running version with the newest version found in the file names of `sums` (`giot-<version>-windows-x64.zip`) and picks the `giot.exe` hash.
pub fn plan(current: Version, sums: &[SumEntry]) -> Plan {
    let newest_zip = sums
        .iter()
        .filter_map(|e| zip_version(&e.name).map(|v| (v, &e.name)))
        .fold(None, |best: Option<(Version, &String)>, found| if best.is_none_or(|(v, _)| found.0 > v) { Some(found) } else { best });
    let Some((version, zip_name)) = newest_zip else {
        return Plan::Unusable("SHA256SUMS.txt không có file zip nào ghi số phiên bản".to_string());
    };
    if version <= current {
        return Plan::UpToDate;
    }
    match sums.iter().find(|e| e.name == EXE_NAME) {
        Some(exe) => Plan::Newer { version, exe_hash: exe.hash, zip_name: Some(zip_name.clone()) },
        None => Plan::Unusable("SHA256SUMS.txt không có dòng nào cho giot.exe".to_string()),
    }
}

const ZIP_PREFIX: &str = "giot-";
const ZIP_SUFFIX: &str = "-windows-x64.zip";

/// `giot-<version>-windows-x64.zip` -> its version.
fn zip_version(name: &str) -> Option<Version> {
    Version::parse(name.strip_prefix(ZIP_PREFIX)?.strip_suffix(ZIP_SUFFIX)?)
}

/// Where the download goes and where the exe is, as file names inside the exe's folder; `fresh_start` cleanup name.
pub fn install_names() -> (&'static str, &'static str, &'static str) {
    (EXE_NAME, NEW_EXE_NAME, OLD_EXE_NAME)
}

/// Whether an automatic check is due: enabled, inside the shift, at least `AUTO_CHECK_MIN_DAYS` since the last one.
pub fn auto_check_due(enabled: bool, in_shift: bool, last_check: Option<crate::time::Date>, today: crate::time::Date) -> bool {
    enabled && in_shift && last_check.is_none_or(|last| !(0..AUTO_CHECK_MIN_DAYS).contains(&last.days_until(today)))
}

/// What the panel and tray show. Written by the shell's thread result, read by `panel::PanelView`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available { version: Version },
    Downloading { percent: u8 },
    /// `giot.new.exe` is written and verified; waiting for the user to confirm the restart.
    ReadyToInstall { version: Version },
    Failed(String),
}

/// `memory.toml [update]`. Writer: the shell on a finished check.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateLog {
    pub last_check: Option<crate::time::Date>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Date;

    fn v(major: u32, minor: u32, patch: u32) -> Version {
        Version { major, minor, patch }
    }

    fn hash(byte: u8) -> [u8; 32] {
        [byte; 32]
    }

    fn entry(byte: u8, name: &str) -> SumEntry {
        SumEntry { hash: hash(byte), name: name.to_string() }
    }

    #[test]
    fn versions_order_parse_and_print() {
        assert!(v(0, 9, 3) < v(0, 10, 0) && v(1, 0, 0) > v(0, 99, 99) && v(1, 2, 3) < v(1, 2, 4));
        assert_eq!(v(0, 10, 0).to_string(), "0.10.0");
        assert_eq!(Version::parse("1.2.3"), Some(v(1, 2, 3)));
        assert_eq!(Version::parse("v0.3.10"), Some(v(0, 3, 10)));
        for bad in ["", "1.2", "1.2.3.4", "1.2.x", "01.2.3", "1.-2.3", "V1.2.3", "vv1.2.3", "1.2.3-beta", " 1.2.3", "1..3", "99999999999.0.0"] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn sums_parse_text_and_binary_lines_and_skip_junk() {
        let a = "a".repeat(64);
        let b = "0123456789ABCDEF".repeat(4);
        let text = format!("# comment\n\n{a}  giot.exe\r\n{b} *giot-0.4.0-windows-x64.zip\nnot a hash  file\n{}  short.exe\n{a}\n{a}  \n{}g  bad.zip\n", "a".repeat(63), "a".repeat(63));
        let sums = parse_sums(&text);
        assert_eq!(sums.len(), 2);
        assert_eq!((sums[0].name.as_str(), sums[0].hash), ("giot.exe", [0xaa; 32]));
        assert_eq!((sums[1].name.as_str(), sums[1].hash[..2].to_vec()), ("giot-0.4.0-windows-x64.zip", vec![0x01, 0x23]));
        assert!(parse_sums("").is_empty());
    }

    #[test]
    fn the_plan_picks_the_newest_zip_version_and_the_exe_hash() {
        let zip = |version: &str| entry(9, &format!("giot-{version}-windows-x64.zip"));
        let sums = |extra: Vec<SumEntry>| [vec![entry(7, "giot.exe")], extra].concat();
        let current = v(0, 3, 0);
        let newer = |version, name: &str| Plan::Newer { version, exe_hash: hash(7), zip_name: Some(name.to_string()) };
        assert_eq!(plan(current, &sums(vec![zip("0.4.0")])), newer(v(0, 4, 0), "giot-0.4.0-windows-x64.zip"));
        assert_eq!(plan(current, &sums(vec![zip("0.3.1"), zip("0.10.0"), zip("0.9.9")])), newer(v(0, 10, 0), "giot-0.10.0-windows-x64.zip"));
        assert_eq!(plan(current, &sums(vec![zip("0.3.0")])), Plan::UpToDate);
        assert_eq!(plan(current, &sums(vec![zip("0.2.9")])), Plan::UpToDate);
        assert!(matches!(plan(current, &sums(vec![])), Plan::Unusable(_)));
        assert!(matches!(plan(current, &sums(vec![entry(1, "giot-x.y.z-windows-x64.zip"), entry(1, "readme.txt")])), Plan::Unusable(_)));
        assert!(matches!(plan(current, &[zip("0.4.0")]), Plan::Unusable(_)), "a newer zip without giot.exe");
        assert_eq!(plan(current, &[zip("0.3.0")]), Plan::UpToDate, "nothing to download, so no exe needed");
    }

    #[test]
    fn auto_check_is_weekly_enabled_and_inside_the_shift() {
        let day = |d: u8| Date::new(2026, 12, d).expect("valid date");
        assert!(auto_check_due(true, true, None, day(16)));
        assert!(!auto_check_due(false, true, None, day(16)));
        assert!(!auto_check_due(true, false, None, day(16)));
        assert!(!auto_check_due(true, true, Some(day(10)), day(16)), "6 days");
        assert!(auto_check_due(true, true, Some(day(9)), day(16)), "7 days");
        assert!(!auto_check_due(true, true, Some(day(16)), day(16)));
        assert!(auto_check_due(true, true, Some(day(20)), day(16)), "a last check in the future never blocks");
    }
}
