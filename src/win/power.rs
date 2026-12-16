//! Machine probe for `machine::MachineState` (docs/arch/architecture.md § Machine state): `GetSystemPowerStatus` (battery percent, charging, AC line; no battery = `None`), `GetTickCount64` (uptime), the cached monitor count.

use crate::machine::{Battery, MachineState};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetTickCount64;

const MS_PER_HOUR: u64 = 3_600_000;
/// `BatteryFlag` bits: 8 = charging, 128 = no system battery, 255 = status unknown.
const FLAG_CHARGING: u8 = 8;
const FLAG_NO_BATTERY: u8 = 128;
const FLAG_UNKNOWN: u8 = 255;
const AC_ONLINE: u8 = 1;
const PERCENT_UNKNOWN: u8 = 255;

pub fn probe(monitors: usize) -> MachineState {
    let mut status = SYSTEM_POWER_STATUS::default();
    let battery = unsafe { GetSystemPowerStatus(&mut status) }.ok().and_then(|()| battery_of(&status));
    let uptime_hours = u32::try_from(unsafe { GetTickCount64() } / MS_PER_HOUR).unwrap_or(u32::MAX);
    MachineState { battery, uptime_hours, monitors: u8::try_from(monitors).unwrap_or(u8::MAX) }
}

fn battery_of(s: &SYSTEM_POWER_STATUS) -> Option<Battery> {
    if s.BatteryFlag == FLAG_UNKNOWN || s.BatteryFlag & FLAG_NO_BATTERY != 0 || s.BatteryLifePercent > 100 && s.BatteryLifePercent != PERCENT_UNKNOWN {
        return None;
    }
    (s.BatteryLifePercent != PERCENT_UNKNOWN).then_some(Battery { percent: s.BatteryLifePercent, charging: s.BatteryFlag & FLAG_CHARGING != 0, on_ac: s.ACLineStatus == AC_ONLINE })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(ac: u8, flag: u8, percent: u8) -> SYSTEM_POWER_STATUS {
        SYSTEM_POWER_STATUS { ACLineStatus: ac, BatteryFlag: flag, BatteryLifePercent: percent, ..Default::default() }
    }

    #[test]
    fn a_desktop_or_an_unknown_reading_has_no_battery() {
        assert_eq!(battery_of(&status(1, FLAG_NO_BATTERY, 255)), None);
        assert_eq!(battery_of(&status(0, FLAG_UNKNOWN, 255)), None);
        assert_eq!(battery_of(&status(0, 1, PERCENT_UNKNOWN)), None);
    }

    #[test]
    fn a_laptop_reports_percent_charging_and_the_ac_line() {
        assert_eq!(battery_of(&status(1, FLAG_CHARGING, 64)), Some(Battery { percent: 64, charging: true, on_ac: true }));
        assert_eq!(battery_of(&status(0, 2, 15)), Some(Battery { percent: 15, charging: false, on_ac: false }));
    }

    #[test]
    fn the_live_probe_never_panics_and_counts_the_monitors() {
        let state = probe(3);
        assert_eq!(state.monitors, 3);
        assert_eq!(probe(1000).monitors, u8::MAX);
    }
}
