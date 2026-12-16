//! Read-only system snapshots for the core: idle time, do-not-disturb state, cursor and button state, monitors + DPI +
//! taskbar side, window positions and states (never titles, class names or contents), foreground process exe name
//! (opt-in, read once per reminder, never stored). `idle_from_ticks` and `classify_window` are
//! pure seams that the Win32 wrappers call.

use crate::frame::{monitor_at, Edge, MonitorInfo, WindowInfo, WindowKey};
use crate::geom::{PointF, RectF};
use std::cell::Cell;
use std::ffi::c_void;
use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT, TRUE};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForSystem, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, SHQueryUserNotificationState, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETSTATE, ABM_GETTASKBARPOS, ABS_AUTOHIDE, APPBARDATA, QUNS_ACCEPTS_NOTIFICATIONS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetCursorPos, GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetSystemMetrics, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, GWL_EXSTYLE, GWL_STYLE, SM_CXSMICON, SM_SWAPBUTTON, WS_CAPTION, WS_EX_TOOLWINDOW,
};

const BASE_DPI: u32 = 96;
const MAX_WINDOWS: usize = 64;
const DEFAULT_SMALL_ICON_PX: u32 = 16;
const MAX_SMALL_ICON_PX: u32 = 256;
/// Longest Win32 path (`\\?\` long paths), in UTF-16 units.
const EXE_PATH_MAX_UNITS: usize = 32_768;

/// Seconds since the last user input: `GetLastInputInfo` (`cbSize` set) against `GetTickCount` through
/// `idle_from_ticks`; 0 when the call fails. Never mixes in `GetTickCount64`.
pub fn idle_seconds() -> u32 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return 0;
    }
    idle_from_ticks(unsafe { GetTickCount() }, info.dwTime)
}

/// `LASTINPUTINFO.dwTime` is the low 32 bits of the tick count and wraps every 49.7 days: wrapping subtraction.
pub fn idle_from_ticks(now_tick: u32, last_input_tick: u32) -> u32 {
    now_tick.wrapping_sub(last_input_tick) / 1000
}

/// `SHQueryUserNotificationState` is anything but `QUNS_ACCEPTS_NOTIFICATIONS` (presentation, fullscreen, game, quiet time).
pub fn notifications_busy() -> bool {
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|state| state != QUNS_ACCEPTS_NOTIFICATIONS)
}

thread_local! {
    /// `GetCursorPos` fails on the secure desktop (UAC prompt, lock screen) while a show may still be animating.
    static LAST_CURSOR: Cell<PointF> = const { Cell::new(PointF::new(0.0, 0.0)) };
}

pub fn cursor_pos() -> PointF {
    let mut p = POINT::default();
    if unsafe { GetCursorPos(&mut p) }.is_err() {
        return LAST_CURSOR.with(Cell::get);
    }
    let pos = PointF::new(p.x as f32, p.y as f32);
    LAST_CURSOR.with(|last| last.set(pos));
    pos
}

/// Logical primary button held: `GetAsyncKeyState(VK_LBUTTON)`, or `VK_RBUTTON` when `GetSystemMetrics(SM_SWAPBUTTON)`
/// (GetAsyncKeyState reports physical buttons). Polled once per frame; no hook.
pub fn left_button_down() -> bool {
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let button = if swapped { VK_RBUTTON } else { VK_LBUTTON };
    let state = unsafe { GetAsyncKeyState(i32::from(button.0)) };
    state < 0
}

/// The system double-click time in ms (`GetDoubleClickTime`), read once per frame; `FrameInput::double_click_ms`.
pub fn double_click_ms() -> u32 {
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() }
}

/// What `EnumDisplayMonitors` + `GetMonitorInfoW` + `GetDpiForMonitor` report for one monitor.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MonitorPart {
    rect: RectF,
    work: RectF,
    dpi: u32,
}

/// Every monitor (`EnumDisplayMonitors` + `GetMonitorInfoW` + `GetDpiForMonitor(MDT_EFFECTIVE_DPI)`). Taskbar side:
/// `MonitorInfo::taskbar_edge_from_gap`; when there is no gap and `SHAppBarMessage(ABM_GETSTATE)` reports auto-hide,
/// the `ABM_GETTASKBARPOS` edge for the monitor its rect lies on (`taskbar_autohide = true`); else Bottom.
/// The shell caches the list until `AppEvent::DisplayChanged`.
pub fn monitors() -> Vec<MonitorInfo> {
    let mut parts: Vec<MonitorPart> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect_monitor), LPARAM(&mut parts as *mut Vec<MonitorPart> as isize)) };
    assign_taskbars(&parts, autohide_taskbar())
}

unsafe extern "system" fn collect_monitor(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    // `data` is the `Vec` borrowed by `monitors()` for the duration of the synchronous enumeration.
    let parts = unsafe { &mut *(data.0 as *mut Vec<MonitorPart>) };
    if let Some((rect, work)) = monitor_rects(monitor) {
        parts.push(MonitorPart { rect, work, dpi: monitor_dpi(monitor) });
    }
    TRUE
}

/// Gap edge per monitor; the auto-hide taskbar (which leaves no gap) marks the gap-less monitor under its rect.
fn assign_taskbars(parts: &[MonitorPart], autohide: Option<(Edge, RectF)>) -> Vec<MonitorInfo> {
    let mut list: Vec<MonitorInfo> = parts.iter().map(|p| MonitorInfo::new(p.rect, p.work, p.dpi)).collect();
    let host = autohide.and_then(|(edge, bar)| monitor_at(&list, bar.center()).map(|m| (edge, m.rect)));
    if let Some((edge, host_rect)) = host {
        for m in list.iter_mut().filter(|m| m.rect == host_rect && MonitorInfo::taskbar_edge_from_gap(m.rect, m.work).is_none()) {
            m.taskbar = edge;
            m.taskbar_autohide = true;
        }
    }
    list
}

/// Edge and rect of the primary taskbar when it auto-hides.
fn autohide_taskbar() -> Option<(Edge, RectF)> {
    let mut bar = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut bar) };
    if state & ABS_AUTOHIDE as usize == 0 || unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut bar) } == 0 {
        return None;
    }
    Some((edge_from_abe(bar.uEdge)?, rect_f(&bar.rc)))
}

fn edge_from_abe(abe: u32) -> Option<Edge> {
    match abe {
        ABE_LEFT => Some(Edge::Left),
        ABE_TOP => Some(Edge::Top),
        ABE_RIGHT => Some(Edge::Right),
        ABE_BOTTOM => Some(Edge::Bottom),
        _ => None,
    }
}

fn rect_f(r: &RECT) -> RectF {
    RectF::new(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32)
}

fn monitor_rects(monitor: HMONITOR) -> Option<(RectF, RectF)> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool().then(|| (rect_f(&info.rcMonitor), rect_f(&info.rcWork)))
}

fn monitor_dpi(monitor: HMONITOR) -> u32 {
    let (mut x, mut y) = (0u32, 0u32);
    match unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) } {
        Ok(()) if x > 0 => x,
        _ => Some(unsafe { GetDpiForSystem() }).filter(|&dpi| dpi > 0).unwrap_or(BASE_DPI),
    }
}

/// What `enum_windows` reads for one top-level window before filtering. No title, no class name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawWindow {
    pub key: WindowKey,
    /// `DWMWA_EXTENDED_FRAME_BOUNDS`.
    pub frame: RectF,
    /// Rect of its monitor (`MonitorFromWindow`).
    pub monitor: RectF,
    /// `IsWindowVisible`.
    pub visible: bool,
    /// `IsIconic`.
    pub minimized: bool,
    /// `IsZoomed`.
    pub maximized: bool,
    /// `DWMWA_CLOAKED != 0`.
    pub cloaked: bool,
    /// `WS_EX_TOOLWINDOW`.
    pub tool_window: bool,
    /// `WS_CAPTION`.
    pub has_caption: bool,
    /// `GetWindowThreadProcessId` is this process (our own layers and app window).
    pub own_process: bool,
    /// `GetShellWindow()` or `GetDesktopWindow()`.
    pub shell: bool,
    pub foreground: bool,
    pub z: u16,
}

/// Keeps real app windows: drops invisible, tool, own-process, shell and zero-size windows, and caption-less windows
/// covering their whole monitor (the wallpaper host `WorkerW`/`Progman`, which has no class-free tell otherwise).
pub fn classify_window(raw: &RawWindow) -> Option<WindowInfo> {
    let covers_monitor = raw.frame.left <= raw.monitor.left && raw.frame.top <= raw.monitor.top && raw.frame.right >= raw.monitor.right && raw.frame.bottom >= raw.monitor.bottom;
    let wallpaper_host = covers_monitor && !raw.has_caption;
    let keep = raw.visible && !raw.tool_window && !raw.own_process && !raw.shell && !raw.frame.is_empty() && !wallpaper_host;
    keep.then_some(WindowInfo {
        key: raw.key,
        frame: raw.frame,
        visible: raw.visible,
        minimized: raw.minimized,
        maximized: raw.maximized,
        cloaked: raw.cloaked,
        foreground: raw.foreground,
        z: raw.z,
    })
}

/// Handles every window read compares against, taken once per enumeration or re-read.
struct Snapshot {
    pid: u32,
    shell: HWND,
    desktop: HWND,
    foreground: HWND,
}

impl Snapshot {
    fn take() -> Snapshot {
        unsafe { Snapshot { pid: GetCurrentProcessId(), shell: GetShellWindow(), desktop: GetDesktopWindow(), foreground: GetForegroundWindow() } }
    }
}

fn read_window(hwnd: HWND, snap: &Snapshot, z: u16) -> RawWindow {
    let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
    let mut raw = RawWindow {
        key: WindowKey(hwnd.0 as isize),
        frame: RectF::default(),
        monitor: RectF::default(),
        visible,
        minimized: false,
        maximized: false,
        cloaked: false,
        tool_window: false,
        has_caption: false,
        own_process: false,
        shell: hwnd == snap.shell || hwnd == snap.desktop,
        foreground: hwnd == snap.foreground,
        z,
    };
    if !visible {
        return raw;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    raw.own_process = pid == snap.pid;
    raw.tool_window = ex_style & WS_EX_TOOLWINDOW.0 != 0;
    raw.has_caption = style & WS_CAPTION.0 == WS_CAPTION.0;
    raw.minimized = unsafe { IsIconic(hwnd) }.as_bool();
    raw.maximized = unsafe { IsZoomed(hwnd) }.as_bool();
    raw.cloaked = is_cloaked(hwnd);
    raw.frame = frame_bounds(hwnd);
    raw.monitor = monitor_rects(unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }).map_or(RectF::default(), |(rect, _)| rect);
    raw
}

/// Visible frame without the invisible resize borders; `GetWindowRect` when DWM has no answer.
fn frame_bounds(hwnd: HWND) -> RectF {
    let mut r = RECT::default();
    let dwm = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&mut r as *mut RECT).cast::<c_void>(), size_of::<RECT>() as u32) };
    if dwm.is_ok() || unsafe { GetWindowRect(hwnd, &mut r) }.is_ok() {
        rect_f(&r)
    } else {
        RectF::default()
    }
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let read = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast::<c_void>(), size_of::<u32>() as u32) };
    read.is_ok() && cloaked != 0
}

struct Enumeration {
    snap: Snapshot,
    kept: Vec<WindowInfo>,
}

/// `EnumWindows` in z-order (topmost first) -> `RawWindow` -> `classify_window`; at most 64 kept. `z` ranks are valid only within the returned list.
pub fn enum_windows() -> Vec<WindowInfo> {
    let mut walk = Enumeration { snap: Snapshot::take(), kept: Vec::with_capacity(MAX_WINDOWS) };
    // Fails by design when the callback stops early at MAX_WINDOWS.
    let _ = unsafe { EnumWindows(Some(collect_window), LPARAM(&mut walk as *mut Enumeration as isize)) };
    walk.kept
}

unsafe extern "system" fn collect_window(hwnd: HWND, data: LPARAM) -> BOOL {
    // `data` is the `Enumeration` borrowed by `enum_windows()` for the duration of the synchronous enumeration.
    let walk = unsafe { &mut *(data.0 as *mut Enumeration) };
    let rank = walk.kept.len() as u16;
    if let Some(info) = classify_window(&read_window(hwnd, &walk.snap, rank)) {
        walk.kept.push(info);
    }
    BOOL::from(walk.kept.len() < MAX_WINDOWS)
}

/// Re-read one window (riding / hiding); `None` when it no longer exists or no longer passes `classify_window`. Its `z` is 0 (a one-window set): never compare it with, or splice it into, an `enum_windows` list.
pub fn window_info(key: WindowKey) -> Option<WindowInfo> {
    let hwnd = HWND(key.0 as *mut c_void);
    if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        return None;
    }
    classify_window(&read_window(hwnd, &Snapshot::take(), 0))
}

/// `GetForegroundWindow` through `classify_window`; `None` for the desktop/shell or our own windows. Its `z` is 0 (a one-window set): never compare it with, or splice it into, an `enum_windows` list.
pub fn foreground_window() -> Option<WindowInfo> {
    let snap = Snapshot::take();
    if snap.foreground.is_invalid() {
        return None;
    }
    classify_window(&read_window(snap.foreground, &snap, 0))
}

/// Lowercase exe file name of the foreground window's process (`QueryFullProcessImageNameW` with
/// `PROCESS_QUERY_LIMITED_INFORMATION`), e.g. "code.exe". Called only when `FrameRequest.app` is set; the caller maps it
/// with `dialogue::app_category` and drops the string (never stored, never logged).
pub fn foreground_exe_name() -> Option<String> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return None;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut path = vec![0u16; EXE_PATH_MAX_UNITS];
    let mut len = path.len() as u32;
    let read = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len) };
    let _ = unsafe { CloseHandle(process) };
    read.ok()?;
    exe_file_name(&String::from_utf16_lossy(path.get(..len as usize)?))
}

fn exe_file_name(path: &str) -> Option<String> {
    let name = path.rsplit(['\\', '/']).next()?.trim();
    (!name.is_empty()).then(|| name.to_lowercase())
}

/// `GetSystemMetricsForDpi(SM_CXSMICON, dpi)` of the primary monitor, for the tray icon size.
pub fn small_icon_size() -> u32 {
    let primary = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    icon_size_from_metric(unsafe { GetSystemMetricsForDpi(SM_CXSMICON, monitor_dpi(primary)) })
}

fn icon_size_from_metric(px: i32) -> u32 {
    u32::try_from(px).ok().filter(|&px| px > 0).map_or(DEFAULT_SMALL_ICON_PX, |px| px.min(MAX_SMALL_ICON_PX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_survives_tick_wrap() {
        assert_eq!(idle_from_ticks(5_000, 2_000), 3);
        assert_eq!(idle_from_ticks(1_000, u32::MAX - 999), 2);
    }

    #[test]
    fn classify_drops_wallpaper_host_and_own_windows() {
        let monitor = RectF::new(0.0, 0.0, 1920.0, 1080.0);
        let app = RawWindow {
            key: WindowKey(7),
            frame: RectF::new(100.0, 100.0, 900.0, 700.0),
            monitor,
            visible: true,
            minimized: false,
            maximized: false,
            cloaked: false,
            tool_window: false,
            has_caption: true,
            own_process: false,
            shell: false,
            foreground: true,
            z: 0,
        };
        assert_eq!(classify_window(&app).map(|w| w.key), Some(WindowKey(7)));
        assert!(classify_window(&RawWindow { frame: monitor, has_caption: false, ..app }).is_none());
        assert!(classify_window(&RawWindow { frame: monitor, ..app }).is_some());
        assert!(classify_window(&RawWindow { own_process: true, ..app }).is_none());
        assert!(classify_window(&RawWindow { tool_window: true, ..app }).is_none());
        assert!(classify_window(&RawWindow { frame: RectF::default(), ..app }).is_none());
    }

    fn part(rect: RectF, work: RectF, dpi: u32) -> MonitorPart {
        MonitorPart { rect, work, dpi }
    }

    #[test]
    fn taskbar_side_from_gap_wins_over_autohide() {
        let primary = RectF::new(0.0, 0.0, 1920.0, 1080.0);
        let left_bar = part(primary, RectF::new(48.0, 0.0, 1920.0, 1080.0), 144);
        let bar = Some((Edge::Bottom, RectF::new(0.0, 1040.0, 1920.0, 1080.0)));
        let list = assign_taskbars(&[left_bar], bar);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].taskbar, list[0].taskbar_autohide, list[0].dpi), (Edge::Left, false, 144));
        assert_eq!(list[0].work, left_bar.work);
    }

    #[test]
    fn autohide_taskbar_marks_only_the_monitor_under_it() {
        let primary = part(RectF::new(0.0, 0.0, 1920.0, 1080.0), RectF::new(0.0, 0.0, 1920.0, 1080.0), 96);
        let left = part(RectF::new(-1280.0, 0.0, 0.0, 1024.0), RectF::new(-1280.0, 0.0, 0.0, 1024.0), 120);
        let top_bar = Some((Edge::Top, RectF::new(0.0, 0.0, 1920.0, 48.0)));
        let list = assign_taskbars(&[left, primary], top_bar);
        assert_eq!(list.iter().map(|m| (m.taskbar, m.taskbar_autohide)).collect::<Vec<_>>(), [(Edge::Bottom, false), (Edge::Top, true)]);

        let vertical_on_left_monitor = Some((Edge::Right, RectF::new(-48.0, 0.0, 0.0, 1024.0)));
        let list = assign_taskbars(&[left, primary], vertical_on_left_monitor);
        assert_eq!(list.iter().map(|m| (m.taskbar, m.taskbar_autohide)).collect::<Vec<_>>(), [(Edge::Right, true), (Edge::Bottom, false)]);

        let list = assign_taskbars(&[left, primary], None);
        assert!(list.iter().all(|m| m.taskbar == Edge::Bottom && !m.taskbar_autohide));
        assert!(assign_taskbars(&[], top_bar).is_empty());
    }

    #[test]
    fn appbar_edges_map_and_unknown_is_rejected() {
        assert_eq!([ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM].map(edge_from_abe), [Some(Edge::Left), Some(Edge::Top), Some(Edge::Right), Some(Edge::Bottom)]);
        assert_eq!(edge_from_abe(7), None);
    }

    #[test]
    fn exe_name_is_lowercase_file_name_only() {
        assert_eq!(exe_file_name(r"C:\Users\x\AppData\Local\Programs\Microsoft VS Code\Code.exe").as_deref(), Some("code.exe"));
        assert_eq!(exe_file_name(r"\\?\D:\Apps\Zalo\ZALO.EXE").as_deref(), Some("zalo.exe"));
        assert_eq!(exe_file_name("C:/tools/WindowsTerminal.exe").as_deref(), Some("windowsterminal.exe"));
        assert_eq!(exe_file_name("notepad.exe").as_deref(), Some("notepad.exe"));
        assert_eq!(exe_file_name(r"C:\broken\"), None);
        assert_eq!(exe_file_name(""), None);
    }

    /// Needs an interactive desktop session: `cargo test sysinfo -- --ignored`.
    #[test]
    #[ignore]
    fn live_snapshots_hold_their_invariants() {
        let monitors = monitors();
        assert!(!monitors.is_empty());
        for m in &monitors {
            assert!(m.dpi >= BASE_DPI && !m.rect.is_empty());
            assert!(m.work.left >= m.rect.left && m.work.top >= m.rect.top && m.work.right <= m.rect.right && m.work.bottom <= m.rect.bottom);
        }
        let cursor = cursor_pos();
        assert!(monitors.iter().any(|m| m.rect.contains(cursor)));

        let windows = enum_windows();
        assert!(windows.len() <= MAX_WINDOWS);
        assert!(windows.iter().enumerate().all(|(i, w)| usize::from(w.z) == i && w.visible && !w.frame.is_empty()));
        for w in windows.iter().take(5) {
            assert_eq!(window_info(w.key).map(|again| again.key), Some(w.key));
        }
        assert_eq!(window_info(WindowKey(0)), None);
        assert!(foreground_window().is_none_or(|w| w.foreground && w.z == 0));
        assert!(foreground_exe_name().is_none_or(|name| name == name.to_lowercase() && !name.contains(['\\', '/'])));
        assert!((DEFAULT_SMALL_ICON_PX..=MAX_SMALL_ICON_PX).contains(&small_icon_size()));
        assert!(idle_seconds() < 49 * 24 * 3600);
    }

    #[test]
    fn small_icon_metric_falls_back_and_caps() {
        assert_eq!(icon_size_from_metric(20), 20);
        assert_eq!(icon_size_from_metric(0), DEFAULT_SMALL_ICON_PX);
        assert_eq!(icon_size_from_metric(-1), DEFAULT_SMALL_ICON_PX);
        assert_eq!(icon_size_from_metric(100_000), MAX_SMALL_ICON_PX);
    }
}
