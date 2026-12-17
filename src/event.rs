//! Events the Win32 shell feeds into the app queue (docs/arch/architecture.md § Runtime & event flow).

use crate::frame::MouseEvent;
use crate::minigame::GameId;

/// Timer ids on the hidden app window; the discriminant is the `SetTimer` id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimerId {
    /// 30 s heartbeat inside the shift (or while a demo runs).
    Tick = 1,
    /// One-shot to the next shift start outside work hours; the wndproc kills it before posting the event.
    Wake = 2,
    /// `tuning::anim_interval_ms(behavior.fps)` animation, only while `World::wants_frames()`.
    Anim = 3,
    /// `tuning::LAN_POLL_MS` while the LAN socket is open: drains it between Ticks so a coworker's tease shows within seconds.
    Lan = 4,
}

impl TimerId {
    pub fn from_raw(id: usize) -> Option<TimerId> {
        match id {
            1 => Some(TimerId::Tick),
            2 => Some(TimerId::Wake),
            3 => Some(TimerId::Anim),
            4 => Some(TimerId::Lan),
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

/// Tray menu commands. `Retell(n)` replays story chapter n; `Play(game)` starts that minigame ("Chơi với Giọt").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuCmd {
    Drink,
    Garden,
    Retell(u8),
    Play(GameId),
    Pause1h,
    PauseToday,
    ToggleAutostart,
    OpenConfig,
    ReloadConfig,
    Quit,
    /// Opens the corner panel on tab `n` (`panel::Tab::ALL` index): "Mở sổ tay" = 0, "Tủ đồ" = 1, "Nhà của Giọt" = 3.
    OpenPanel(u8),
    /// "Biểu diễn đi!" ▸ a trick (`performance::TrickKind::index`).
    Perform(u8),
    /// "Biểu diễn đi!" ▸ Giọt picks.
    PerformRandom,
    /// Starts a Pomodoro, or stops the running one.
    PomodoroToggle,
    /// Starts the next round after a break (`[pomodoro] auto_next` off).
    PomodoroNext,
    /// "Kể chuyện hay" ▸ "Bạn có biết?".
    Fact,
    /// "Nhiệm vụ hôm nay": shows the quest card.
    QuestCard,
    /// Shows the sticker book.
    StickerBook,
    /// "Kiểm tra LAN".
    LanDiag,
    /// Pet mode on/off (writes `[pet] enabled` in config.toml).
    TogglePetMode,
    /// "Kiểm tra cập nhật".
    CheckUpdate,
    /// "Gọi Giọt ra": what a left click on the tray icon did before 0.3.0 (a left click now opens the panel).
    Summon,
    /// The docked handle on/off (writes `[ui] handle` in config.toml).
    ToggleHandle,
    /// "Cả phòng hôm nay" ▸ a neighbor ▸ an action: `who` indexes the room rows of the menu just shown, `act` is `COWORK_ACTS`.
    Coworker { who: u8, act: u8 },
}

/// The per-neighbor menu actions in order: the four teases (`coworker::TeaseKind::ALL`), then the visit and the tree invite.
pub const COWORK_ACTS: u8 = 6;

const RETELL_BASE: u16 = 100;
const PERFORM_BASE: u16 = 500;
const PANEL_BASE: u16 = 600;
const PLAY_BASE: u16 = 400;
const COWORK_BASE: u16 = 1000;
/// Neighbors the menu offers actions for.
pub const COWORK_MENU_MAX: u8 = 50;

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
            MenuCmd::PerformRandom => 9,
            MenuCmd::PomodoroToggle => 10,
            MenuCmd::PomodoroNext => 11,
            MenuCmd::Fact => 12,
            MenuCmd::QuestCard => 13,
            MenuCmd::StickerBook => 14,
            MenuCmd::LanDiag => 15,
            MenuCmd::TogglePetMode => 16,
            MenuCmd::CheckUpdate => 17,
            MenuCmd::Summon => 18,
            MenuCmd::ToggleHandle => 19,
            MenuCmd::Coworker { who, act } => COWORK_BASE + u16::from(who) * u16::from(COWORK_ACTS) + u16::from(act),
            MenuCmd::Perform(n) => PERFORM_BASE + u16::from(n),
            MenuCmd::OpenPanel(n) => PANEL_BASE + u16::from(n),
            MenuCmd::Retell(n) => RETELL_BASE + n as u16,
            MenuCmd::Play(game) => PLAY_BASE + game.index() as u16,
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
            9 => MenuCmd::PerformRandom,
            10 => MenuCmd::PomodoroToggle,
            11 => MenuCmd::PomodoroNext,
            12 => MenuCmd::Fact,
            13 => MenuCmd::QuestCard,
            14 => MenuCmd::StickerBook,
            15 => MenuCmd::LanDiag,
            16 => MenuCmd::TogglePetMode,
            17 => MenuCmd::CheckUpdate,
            18 => MenuCmd::Summon,
            19 => MenuCmd::ToggleHandle,
            n if (COWORK_BASE..COWORK_BASE + u16::from(COWORK_MENU_MAX) * u16::from(COWORK_ACTS)).contains(&n) => {
                let k = n - COWORK_BASE;
                MenuCmd::Coworker { who: (k / u16::from(COWORK_ACTS)) as u8, act: (k % u16::from(COWORK_ACTS)) as u8 }
            }
            n if (PERFORM_BASE..PERFORM_BASE + 100).contains(&n) => MenuCmd::Perform((n - PERFORM_BASE) as u8),
            n if (PANEL_BASE..PANEL_BASE + 100).contains(&n) => MenuCmd::OpenPanel((n - PANEL_BASE) as u8),
            n if (RETELL_BASE..RETELL_BASE + 256).contains(&n) => MenuCmd::Retell((n - RETELL_BASE) as u8),
            n if n >= PLAY_BASE => MenuCmd::Play(GameId::from_index(usize::from(n - PLAY_BASE))?),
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
    /// A key typed into the open panel (the only keyboard input the app ever reads; mapped from `WM_KEYDOWN`/`WM_CHAR` of the panel window).
    Key(crate::panel::PanelKey),
    /// The panel window lost the foreground (a click elsewhere): the panel closes.
    PanelFocusLost,
    /// The update thread finished a step; its result waits in the shell's mailbox (`win::http`), never in this event.
    UpdateStep,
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
            MenuCmd::Play(GameId::CatchDrops),
            MenuCmd::Play(GameId::QuizRun),
            MenuCmd::Pause1h,
            MenuCmd::PauseToday,
            MenuCmd::ToggleAutostart,
            MenuCmd::OpenConfig,
            MenuCmd::ReloadConfig,
            MenuCmd::Quit,
            MenuCmd::OpenPanel(3),
            MenuCmd::Perform(14),
            MenuCmd::PerformRandom,
            MenuCmd::PomodoroToggle,
            MenuCmd::PomodoroNext,
            MenuCmd::Fact,
            MenuCmd::QuestCard,
            MenuCmd::StickerBook,
            MenuCmd::LanDiag,
            MenuCmd::TogglePetMode,
            MenuCmd::CheckUpdate,
            MenuCmd::Summon,
            MenuCmd::ToggleHandle,
            MenuCmd::Coworker { who: 0, act: 0 },
            MenuCmd::Coworker { who: 49, act: 5 },
            MenuCmd::Coworker { who: 7, act: 3 },
        ];
        for c in all {
            assert_ne!(c.to_id(), 0);
            assert_eq!(MenuCmd::from_id(c.to_id()), Some(c));
        }
    }
}
