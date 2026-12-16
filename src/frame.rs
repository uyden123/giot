//! Contract between the Win32 shell and the pure core (docs/arch/architecture.md § Frame contract, § Timers).
//! Data only: the shell fills `FrameInput` / `LanInbox`, the core answers with `FrameOutput` and `Effect`s.

use crate::dialogue::AppCategory;
use crate::geom::{PointF, RectF, RectI};
use crate::time::LocalDateTime;
use std::net::IpAddr;

/// One layered window per visible thing. Declaration order is the z order, bottom first: whenever a layer goes from
/// hidden to shown the shell re-stacks every visible layer in this order (§ Layer lifecycle), so a bubble always
/// covers its speaker and the trip-day buttons cover the postcard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LayerId {
    Garden,
    /// Giọt's little house beside the pot (`house`, `render::house`); shown only while the pot is.
    House,
    /// Standalone stage props not attached to an actor (the Thùng Rác in chapter 2).
    Prop,
    /// The bounded play area of the running minigame (`minigame::Minigame`); above the props, below every actor so Giọt, the commentator, stands in front of it.
    Game,
    /// The small walking Giọt of pet mode and the focused Giọt of the Pomodoro (`petmode`, `pomodoro`), at `[pet] fps`; below every actor so a show covers it.
    Companion,
    Cast,
    Visitor,
    Giot,
    Postcard,
    /// A paper card on the desk: quests, sticker book, weekly diary, "Bạn có biết?" (`render::cards::CardSpec`); its buttons are a button-only bubble above it.
    Card,
    Bubble,
    /// The corner panel "Sổ tay của Giọt" (`panel`), above everything; the one layer the shell lets take focus (only because the user opened it).
    Panel,
}

impl LayerId {
    /// Bottom to top.
    pub const ALL: [LayerId; 12] = [
        LayerId::Garden,
        LayerId::House,
        LayerId::Prop,
        LayerId::Game,
        LayerId::Companion,
        LayerId::Cast,
        LayerId::Visitor,
        LayerId::Giot,
        LayerId::Postcard,
        LayerId::Card,
        LayerId::Bubble,
        LayerId::Panel,
    ];

    pub fn z(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonitorInfo {
    pub rect: RectF,
    /// `GetMonitorInfo().rcWork`.
    pub work: RectF,
    pub dpi: u32,
    /// Side the taskbar occupies on this monitor (gap between `rect` and `work`; for an auto-hide taskbar, which leaves
    /// no gap, `SHAppBarMessage(ABM_GETTASKBARPOS)` when its rect is on this monitor; else Bottom).
    pub taskbar: Edge,
    pub taskbar_autohide: bool,
}

impl MonitorInfo {
    /// Taskbar side inferred from the work-area gap (Bottom when there is none), not auto-hidden. Tests and fallback.
    pub fn new(rect: RectF, work: RectF, dpi: u32) -> MonitorInfo {
        let taskbar = MonitorInfo::taskbar_edge_from_gap(rect, work).unwrap_or(Edge::Bottom);
        MonitorInfo { rect, work, dpi, taskbar, taskbar_autohide: false }
    }

    /// Physical pixels per logical art pixel: `dpi / 96 * config.character.scale`.
    pub fn scale(&self, user_scale: f32) -> f32 {
        self.dpi as f32 / 96.0 * user_scale
    }

    /// Edge with the widest gap between monitor and work rect; `None` when the work area fills the monitor.
    pub fn taskbar_edge_from_gap(rect: RectF, work: RectF) -> Option<Edge> {
        [
            (work.top - rect.top, Edge::Top),
            (work.left - rect.left, Edge::Left),
            (rect.right - work.right, Edge::Right),
            (rect.bottom - work.bottom, Edge::Bottom),
        ]
        .into_iter()
        .filter(|(gap, _)| *gap > 0.5)
        .fold(None, |best: Option<(f32, Edge)>, cur| match best {
            Some(b) if b.0 >= cur.0 => Some(b),
            _ => Some(cur),
        })
        .map(|(_, e)| e)
    }
}

/// Monitor containing `p`, else the nearest one (distance to its rect). `None` only for an empty list.
pub fn monitor_at(monitors: &[MonitorInfo], p: PointF) -> Option<MonitorInfo> {
    let dist = |r: &RectF| {
        let dx = (r.left - p.x).max(0.0).max(p.x - r.right);
        let dy = (r.top - p.y).max(0.0).max(p.y - r.bottom);
        dx * dx + dy * dy
    };
    monitors.iter().find(|m| m.rect.contains(p)).or_else(|| monitors.iter().min_by(|a, b| dist(&a.rect).total_cmp(&dist(&b.rect)))).copied()
}

/// Opaque identity of a top-level window (the HWND value). Never dereferenced by the core.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowKey(pub isize);

/// Position and state of another app's top-level window. Titles, class names and contents are never read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowInfo {
    pub key: WindowKey,
    /// `DWMWA_EXTENDED_FRAME_BOUNDS`, physical px.
    pub frame: RectF,
    pub visible: bool,
    pub minimized: bool,
    pub maximized: bool,
    /// `DWMWA_CLOAKED != 0`.
    pub cloaked: bool,
    pub foreground: bool,
    /// 0 = topmost of the enumerated set.
    pub z: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseKind {
    Move,
    LeftDown,
    LeftUp,
    RightDown,
    RightUp,
    /// `WM_MOUSELEAVE` (TrackMouseEvent).
    Leave,
    /// `WM_CAPTURECHANGED`. May arrive after `LeftUp` (the overlay released capture itself): a no-op unless a drag is
    /// active, in which case it ends the drag like `LeftUp`.
    CaptureLost,
    /// `WM_MOUSEWHEEL` over the layer: signed notches (`delta / 120`, positive = wheel forward/up), never 0. Windows
    /// routes it to the window under the cursor only while "scroll inactive windows" is on (the Windows 10/11 default);
    /// when it is off the wheel gestures simply never fire.
    Wheel(i16),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MouseEvent {
    pub layer: LayerId,
    pub kind: MouseKind,
    /// Screen position from `GetMessagePos` (exact for the message even while the layer moves), physical px.
    pub pos: PointF,
    /// `win::mono_ms()` when the wndproc converted the message (same clock as `FrameInput.mono_ms`).
    pub t_ms: u64,
}

/// A window the core is standing on / hiding behind, re-read every frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackedWindow {
    pub key: WindowKey,
    /// `None` when the window no longer exists.
    pub info: Option<WindowInfo>,
}

/// What the shell must gather for the next frame; read from `World::frame_request()` before every `FrameInput`
/// (including the first frame of a show, which is how a new show gets windows and the app category).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameRequest {
    /// Enumerate platform-candidate windows (`sysinfo::enum_windows`; only while choosing/landing/hiding).
    pub windows: bool,
    pub track: Option<WindowKey>,
    /// Read the foreground process category once (`sysinfo::foreground_exe_name` -> `dialogue::app_category`).
    /// The world sets it only on the first frame of a reminder and only when `behavior.app_reactions` is on.
    pub app: bool,
}

/// Snapshot gathered by the shell once per ANIM tick.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameInput {
    pub now: LocalDateTime,
    /// `win::mono_ms()`.
    pub mono_ms: u64,
    /// Seconds since the previous frame (`mono_ms` difference), clamped to `tuning::FRAME_DT_MAX_S`.
    pub dt: f32,
    pub cursor: PointF,
    /// The system double-click time (`GetDoubleClickTime`), ms; 0 when unknown (`tuning::DOUBLE_CLICK_MS_FALLBACK` applies).
    pub double_click_ms: u32,
    /// Logical primary button held (`sysinfo::left_button_down`). `false` while a drag is active = implicit `LeftUp`
    /// (the release happened where no layer could see it).
    pub left_down: bool,
    /// Mouse events queued on any layer since the previous frame, in arrival order.
    pub mouse: Vec<MouseEvent>,
    /// Every monitor (`sysinfo::monitors`, cached by the shell until `DisplayChanged`). The world picks the stage
    /// monitor: the cursor's monitor when a show starts, then the monitor containing the actor's feet.
    pub monitors: Vec<MonitorInfo>,
    pub foreground: Option<WindowInfo>,
    /// `Some` only when `request.windows` was set.
    pub windows: Option<Vec<WindowInfo>>,
    pub tracked: Option<TrackedWindow>,
    /// `Some` only when `request.app` was set and the exe maps to a category. The exe name itself never reaches the
    /// core; neither is stored or logged.
    pub app: Option<AppCategory>,
    /// An app is fullscreen or presenting right now (`sysinfo::notifications_busy`, read by the shell at most once a second and cached). Pet mode hides on it; everything else keeps using the Tick's `busy`.
    pub fullscreen: bool,
}

/// Placement of one visible layer for this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerSpec {
    pub id: LayerId,
    /// Screen rect, physical px; the layer's pixel buffer has exactly this size.
    pub rect: RectI,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundId {
    Bloop,
    /// A bubble or balloon pops (events, minigames).
    Pop,
    /// A point scored, a secret or achievement found.
    Ding,
    /// A wrong answer or a miss in a minigame.
    Boop,
}

/// Side effects only the shell may perform. Mouse capture is not here: the overlay owns it (§ Frame contract).
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    PlaySound(SoundId),
    /// Re-render tray icon + tooltip from `World::tray_view`.
    UpdateTray,
    Balloon { title: String, text: String },
    /// Atomic write of `World::memory()` (never in demo mode).
    SaveMemory,
    /// Re-arm TICK/WAKE from `World::timer_plan`.
    Reschedule,
    /// Everything hidden: kill ANIM, drop pixel buffers/DIBs/fonts, `win::trim_working_set`.
    TrimMemory,
    /// Deferred (may pump messages): `win::open_in_editor(config path)`.
    OpenConfigFile,
    /// Shell re-runs `Config::load_or_create`, balloons on error, then `World::apply_config`.
    ReloadConfig,
    SetAutostart(bool),
    /// Deferred (modal): menu built under the APP borrow from `World::menu_state`, shown at this screen point.
    ShowTrayMenu { x: i32, y: i32 },
    /// Ensure the LAN socket is open on `port` (reopen when the port changed). Never in demo mode.
    LanOpen { port: u16 },
    /// Close the socket now (LAN disabled, shift over, quit).
    LanClose,
    /// Broadcast one encoded packet line (`lan::encode`) if the socket is open.
    LanSend(String),
    /// Deferred (modal): the shell assembles the LAN diagnostics snapshot (`lan_diag::LanDiag`, `lan_diag::render`) and shows it in a copyable message box. Only while `[lan] enabled`.
    ShowLanDiag,
    /// Give the panel window the foreground (`true`, when the user opens it) or give it back (`false`).
    PanelFocus(bool),
    /// Write these edited settings (`settings::FIELDS` index, value) into config.toml in place (`config_edit::apply`), then reload the config. Deferred file work.
    SaveSettings(Vec<(usize, crate::settings::SettingValue)>),
    /// Start the update check thread (`win::http`); the result comes back as `AppEvent::UpdateStep`.
    UpdateCheck,
    /// Install the verified `giot.new.exe` (`win::install`) after the user confirmed in the panel.
    UpdateInstall,
    Quit,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameOutput {
    /// Layers absent from this list, or with `visible == false`, are hidden by the shell.
    pub layers: Vec<LayerSpec>,
    pub effects: Vec<Effect>,
}

/// What the shell's LAN socket received since the previous TICK; empty while the socket is closed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LanInbox {
    /// `LanLink::drain` (each datagram truncated to `LAN_MAX_PACKET_BYTES + 1` bytes).
    pub datagrams: Vec<(IpAddr, Vec<u8>)>,
    /// The IPv4 addresses of our own adapters (`win::adapters::enumerate`), to drop our own broadcasts.
    pub own_ips: Vec<IpAddr>,
    /// Subnets of our own adapters (`lan::Adapter::net`), for `lan::is_lan_source`.
    pub nets: Vec<(std::net::Ipv4Addr, u8)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taskbar_edge_from_work_rect() {
        let rect = RectF::new(0.0, 0.0, 1920.0, 1080.0);
        let m = |work| MonitorInfo::new(rect, work, 96).taskbar;
        assert_eq!(m(RectF::new(0.0, 0.0, 1920.0, 1040.0)), Edge::Bottom);
        assert_eq!(m(RectF::new(0.0, 40.0, 1920.0, 1080.0)), Edge::Top);
        assert_eq!(m(RectF::new(60.0, 0.0, 1920.0, 1080.0)), Edge::Left);
        assert_eq!(m(rect), Edge::Bottom);
        assert_eq!(MonitorInfo::taskbar_edge_from_gap(rect, rect), None);
    }

    #[test]
    fn monitor_at_prefers_containing_then_nearest() {
        let primary = MonitorInfo::new(RectF::new(0.0, 0.0, 1920.0, 1080.0), RectF::new(0.0, 0.0, 1920.0, 1040.0), 96);
        let left = MonitorInfo::new(RectF::new(-1280.0, 0.0, 0.0, 1024.0), RectF::new(-1280.0, 0.0, 0.0, 1024.0), 120);
        let all = [primary, left];
        assert_eq!(monitor_at(&all, PointF::new(-5.0, 10.0)), Some(left));
        assert_eq!(monitor_at(&all, PointF::new(2500.0, 500.0)), Some(primary));
        assert_eq!(monitor_at(&[], PointF::default()), None);
    }

    #[test]
    fn the_game_layer_sits_between_props_and_actors() {
        assert!(LayerId::Game > LayerId::Prop && LayerId::Game < LayerId::Cast);
    }

    #[test]
    fn z_order_puts_bubble_on_top() {
        assert_eq!(LayerId::ALL.iter().map(|l| l.z()).collect::<Vec<_>>(), (0..12).collect::<Vec<_>>());
        assert!(LayerId::Bubble > LayerId::Postcard && LayerId::Giot > LayerId::Cast);
    }
}
