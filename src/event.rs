//! Events the Win32 shell feeds into the app queue (docs/arch/architecture.md § Runtime & event flow).

use crate::frame::MouseEvent;

/// Timer ids on the hidden app window; the discriminant is the `SetTimer` id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimerId {
    /// 30 s heartbeat inside the shift (or while a demo runs).
    Tick = 1,
    /// One-shot to the next shift start outside work hours; the wndproc kills it before posting the event.
    Wake = 2,
    /// ~33 ms animation, only while `World::wants_frames()`.
    Anim = 3,
}

impl TimerId {
    pub fn from_raw(id: usize) -> Option<TimerId> {
        match id {
            1 => Some(TimerId::Tick),
            2 => Some(TimerId::Wake),
            3 => Some(TimerId::Anim),
            _ => None,
        }
    }
}

/// Decoded by `tray::decode_callback` (mapping table there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    LeftClick,
    /// Screen point where the menu should open (sign-extended; negative on monitors left of / above the primary).
    RightClick { x: i32, y: i32 },
    BalloonClick,
}

/// Tray menu commands. `Retell(n)` replays story chapter n.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuCmd {
    Drink,
    Garden,
    Retell(u8),
    Pause1h,
    PauseToday,
    ToggleAutostart,
    OpenConfig,
    ReloadConfig,
    Quit,
}

const RETELL_BASE: u16 = 100;

impl MenuCmd {
    /// Win32 menu item id (never 0: `TrackPopupMenu(TPM_RETURNCMD)` returns 0 for "dismissed").
    pub fn to_id(self) -> u16 {
        match self {
            MenuCmd::Drink => 1,
            MenuCmd::Garden => 2,
            MenuCmd::Pause1h => 3,
            MenuCmd::PauseToday => 4,
            MenuCmd::ToggleAutostart => 5,
            MenuCmd::OpenConfig => 6,
            MenuCmd::ReloadConfig => 7,
            MenuCmd::Quit => 8,
            MenuCmd::Retell(n) => RETELL_BASE + n as u16,
        }
    }

    pub fn from_id(id: u16) -> Option<MenuCmd> {
        Some(match id {
            1 => MenuCmd::Drink,
            2 => MenuCmd::Garden,
            3 => MenuCmd::Pause1h,
            4 => MenuCmd::PauseToday,
            5 => MenuCmd::ToggleAutostart,
            6 => MenuCmd::OpenConfig,
            7 => MenuCmd::ReloadConfig,
            8 => MenuCmd::Quit,
            n if (RETELL_BASE..RETELL_BASE + 256).contains(&n) => MenuCmd::Retell((n - RETELL_BASE) as u8),
            _ => return None,
        })
    }
}

/// Every window message the app reacts to, converted by a wndproc and queued.
#[derive(Clone, Debug, PartialEq)]
pub enum AppEvent {
    Timer(TimerId),
    Mouse(MouseEvent),
    Tray(TrayEvent),
    Menu(MenuCmd),
    /// Registered `TaskbarCreated`: re-add the tray icon.
    TaskbarCreated,
    /// `WM_TIMECHANGE`.
    TimeChanged,
    /// `WM_POWERBROADCAST` / `PBT_APMSUSPEND`.
    Suspend,
    /// `PBT_APMRESUMEAUTOMATIC`.
    Resume,
    /// `WM_WTSSESSION_CHANGE`: `WTS_SESSION_LOCK`, `WTS_CONSOLE_DISCONNECT`, `WTS_REMOTE_DISCONNECT` (user not present).
    SessionLock,
    /// `WTS_SESSION_UNLOCK`, `WTS_CONSOLE_CONNECT`, `WTS_REMOTE_CONNECT`.
    SessionUnlock,
    /// Registered `giot-summon` from a second launch.
    Summon,
    /// `WM_DISPLAYCHANGE` / `WM_DPICHANGED` on the app window.
    DisplayChanged,
    /// `WM_ENDSESSION` (`ending` = its wParam; `false` = shutdown cancelled, a no-op) or `WM_CLOSE` (`ending: true`).
    /// Handled synchronously inside the wndproc when APP is free: the process may be killed right after it returns.
    EndSession { ending: bool },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_round_trip() {
        let all = [
            MenuCmd::Drink,
            MenuCmd::Garden,
            MenuCmd::Retell(0),
            MenuCmd::Retell(8),
            MenuCmd::Pause1h,
            MenuCmd::PauseToday,
            MenuCmd::ToggleAutostart,
            MenuCmd::OpenConfig,
            MenuCmd::ReloadConfig,
            MenuCmd::Quit,
        ];
        for c in all {
            assert_ne!(c.to_id(), 0);
            assert_eq!(MenuCmd::from_id(c.to_id()), Some(c));
        }
    }
}
