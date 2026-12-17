//! The hidden top-level app window (WS_POPUP, WS_EX_TOOLWINDOW, never shown; not HWND_MESSAGE because TaskbarCreated,
//! WM_TIMECHANGE and WM_POWERBROADCAST are broadcast to top-level windows only). Owns the tray callback, the three
//! timers and session notifications; runs the blocking `GetMessageW` loop.
//! The wndproc is `map_message` (pure) + `win::post_event`, with three exceptions handled in place: `WM_TIMER` for
//! `Wake` calls `KillTimer(Wake)` before posting (a periodic SetTimer would fire again); `WM_QUERYENDSESSION` returns
//! TRUE; `WM_ENDSESSION` posts `EndSession` and relies on the dispatcher draining it before the wndproc returns.

use crate::event::{AppEvent, TimerId};
use crate::tray::decode_callback;
use crate::win::{hinstance, post_event, wide};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GetLastError, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetMessageW, KillTimer,
    PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetTimer, TranslateMessage, MSG,
    PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, SPI_SETWORKAREA, WM_APP, WM_CLOSE, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_ENDSESSION, WM_NULL, WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_SETTINGCHANGE, WM_TIMECHANGE, WM_TIMER,
    WM_WTSSESSION_CHANGE, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_POPUP, WTS_CONSOLE_CONNECT, WTS_CONSOLE_DISCONNECT,
    WTS_REMOTE_CONNECT, WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};

/// Unique class name, also how a second instance finds us (`FindWindowW(class, None)`; class name, not a title).
pub const APP_CLASS: &str = "GiotAppWindow";
/// `RegisterWindowMessageW` name posted by a second launch.
pub const SUMMON_MESSAGE: &str = "giot-summon";
/// `uCallbackMessage` for the tray icon.
pub const TRAY_CALLBACK: u32 = WM_APP + 1;
/// Posted by the update thread (`win::http`) when it left a step in its mailbox.
pub const UPDATE_STEP: u32 = WM_APP + 2;

/// The app window as an integer so the update thread can post to it; 0 while no window exists.
static APP_HWND: AtomicIsize = AtomicIsize::new(0);

/// Thread-safe: wakes the message loop with `UpdateStep` (`PostMessageW` never blocks).
pub fn notify_update_step() {
    let raw = APP_HWND.load(Ordering::Acquire);
    if raw != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(raw as *mut std::ffi::c_void)), UPDATE_STEP, WPARAM(0), LPARAM(0)) };
    }
}

/// A second launch can race the first one's startup (mutex taken, window not created yet): retry for ~1.5 s.
const SUMMON_ATTEMPTS: u32 = 10;
const SUMMON_RETRY_MS: u64 = 150;

/// Ids returned by `RegisterWindowMessageW` at startup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegisteredMessages {
    /// "TaskbarCreated".
    pub taskbar_created: u32,
    /// `SUMMON_MESSAGE`.
    pub summon: u32,
}

/// Registered ids are session-wide and stable, so one registration serves every window and the second-launch path.
fn registered() -> RegisteredMessages {
    static REGISTERED: OnceLock<RegisteredMessages> = OnceLock::new();
    *REGISTERED.get_or_init(|| {
        let summon = wide(SUMMON_MESSAGE);
        unsafe {
            RegisteredMessages {
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
                summon: RegisterWindowMessageW(PCWSTR(summon.as_ptr())),
            }
        }
    })
}

/// Pure message -> event mapping for the app window (architecture.md § Runtime & event flow, event sources):
/// `WM_TIMER` -> `Timer` (unknown ids `None`); `TRAY_CALLBACK` -> `tray::decode_callback`; registered TaskbarCreated /
/// summon; `WM_TIMECHANGE`; `WM_POWERBROADCAST` `PBT_APMSUSPEND` -> `Suspend`, `PBT_APMRESUMEAUTOMATIC` -> `Resume`;
/// `WM_WTSSESSION_CHANGE` lock / console or remote disconnect -> `SessionLock`, unlock / connect -> `SessionUnlock`;
/// `WM_DISPLAYCHANGE`, `WM_DPICHANGED`, `WM_SETTINGCHANGE` with `SPI_SETWORKAREA` -> `DisplayChanged`;
/// `WM_ENDSESSION` -> `EndSession { ending: wparam != 0 }`; `WM_CLOSE` -> `EndSession { ending: true }`.
pub fn map_message(msg: u32, wparam: usize, lparam: isize, reg: &RegisteredMessages) -> Option<AppEvent> {
    // A failed registration leaves an id of 0, which must not capture WM_NULL.
    if msg != WM_NULL && msg == reg.taskbar_created {
        return Some(AppEvent::TaskbarCreated);
    }
    if msg != WM_NULL && msg == reg.summon {
        return Some(AppEvent::Summon);
    }
    let event = match msg {
        WM_TIMER => AppEvent::Timer(TimerId::from_raw(wparam)?),
        TRAY_CALLBACK => AppEvent::Tray(decode_callback(wparam, lparam)?),
        UPDATE_STEP => AppEvent::UpdateStep,
        WM_TIMECHANGE => AppEvent::TimeChanged,
        WM_POWERBROADCAST => match u32::try_from(wparam).ok()? {
            PBT_APMSUSPEND => AppEvent::Suspend,
            PBT_APMRESUMEAUTOMATIC => AppEvent::Resume,
            _ => return None,
        },
        WM_WTSSESSION_CHANGE => match u32::try_from(wparam).ok()? {
            WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT => AppEvent::SessionLock,
            WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT => AppEvent::SessionUnlock,
            _ => return None,
        },
        WM_DISPLAYCHANGE | WM_DPICHANGED => AppEvent::DisplayChanged,
        WM_SETTINGCHANGE if wparam == SPI_SETWORKAREA.0 as usize => AppEvent::DisplayChanged,
        WM_ENDSESSION => AppEvent::EndSession { ending: wparam != 0 },
        WM_CLOSE => AppEvent::EndSession { ending: true },
        _ => return None,
    };
    Some(event)
}

unsafe extern "system" fn app_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_QUERYENDSESSION {
        return LRESULT(1);
    }
    if msg == WM_TIMER && wparam.0 == TimerId::Wake as usize {
        let _ = KillTimer(Some(hwnd), wparam.0);
    }
    if let Some(event) = map_message(msg, wparam.0, lparam.0, &registered()) {
        post_event(event);
        if msg == WM_CLOSE {
            // DefWindowProcW would destroy the window; shutdown is the app's decision.
            return LRESULT(0);
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// `None` when registered; drop unregisters only then.
fn register_session_notifications(hwnd: HWND) -> Option<String> {
    unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) }
        .err()
        .map(|e| format!("WTSRegisterSessionNotification failed, lock detection falls back to idle time: {e}"))
}

pub struct AppWindow {
    hwnd: HWND,
    session_error: Option<String>,
}

impl AppWindow {
    /// Class + window + `WTSRegisterSessionNotification(NOTIFY_FOR_THIS_SESSION)` + registered messages. A failed
    /// session registration does not fail creation: it is reported by `session_notification_error`.
    pub fn create() -> Result<AppWindow, String> {
        registered();
        let class = wide(APP_CLASS);
        let instance = hinstance();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(app_wndproc),
            hInstance: instance,
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        if unsafe { RegisterClassExW(&wc) } == 0 {
            let err = unsafe { GetLastError() };
            if err != ERROR_CLASS_ALREADY_EXISTS {
                return Err(format!("RegisterClassExW({APP_CLASS}) failed: error {}", err.0));
            }
        }
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                PCWSTR(class.as_ptr()),
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance),
                None,
            )
        }
        .map_err(|e| format!("CreateWindowExW({APP_CLASS}) failed: {e}"))?;
        let session_error = register_session_notifications(hwnd);
        APP_HWND.store(hwnd.0 as isize, Ordering::Release);
        Ok(AppWindow { hwnd, session_error })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Why session lock/unlock notifications are unavailable (for the log); `None` when they are registered.
    pub fn session_notification_error(&self) -> Option<&str> {
        self.session_error.as_deref()
    }

    /// (Re)arms a timer; `SetTimer` with the same id replaces it. A failure is dropped: see `try_set_timer`.
    pub fn set_timer(&self, id: TimerId, ms: u32) {
        let _ = self.try_set_timer(id, ms);
    }

    /// `set_timer` that reports a timer `SetTimer` refused to arm.
    pub fn try_set_timer(&self, id: TimerId, ms: u32) -> Result<(), String> {
        if unsafe { SetTimer(Some(self.hwnd), id as usize, ms, None) } != 0 {
            return Ok(());
        }
        let err = unsafe { GetLastError() };
        Err(format!("SetTimer({id:?}, {ms} ms) failed: error {}", err.0))
    }

    pub fn kill_timer(&self, id: TimerId) {
        let _ = unsafe { KillTimer(Some(self.hwnd), id as usize) };
    }
}

impl Drop for AppWindow {
    fn drop(&mut self) {
        APP_HWND.store(0, Ordering::Release);
        unsafe {
            if self.session_error.is_none() {
                let _ = WTSUnRegisterSessionNotification(self.hwnd);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Blocking `GetMessageW`/`TranslateMessage`/`DispatchMessageW` loop until `WM_QUIT`; returns the exit code.
pub fn run_message_loop() -> i32 {
    let mut msg = MSG::default();
    loop {
        match unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 {
            0 => return msg.wParam.0 as i32,
            -1 => return -1,
            _ => unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            },
        }
    }
}

pub fn post_quit() {
    unsafe { PostQuitMessage(0) };
}

/// Second launch: find the running app window by class and post `giot-summon`; true when delivered.
pub fn summon_running_instance() -> bool {
    let summon = registered().summon;
    if summon == 0 {
        return false;
    }
    let class = wide(APP_CLASS);
    for attempt in 0..SUMMON_ATTEMPTS {
        if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) } {
            return unsafe { PostMessageW(Some(hwnd), summon, WPARAM(0), LPARAM(0)) }.is_ok();
        }
        if attempt + 1 < SUMMON_ATTEMPTS {
            std::thread::sleep(Duration::from_millis(SUMMON_RETRY_MS));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::TrayEvent;
    use crate::win::set_dispatcher;
    use std::cell::RefCell;
    use std::time::Instant;
    use windows::Win32::UI::Shell::{NIN_BALLOONUSERCLICK, NIN_SELECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        IsWindow, PeekMessageW, SendMessageW, PBT_APMRESUMESUSPEND, PM_REMOVE, WM_CONTEXTMENU, WM_MOUSEMOVE, WM_PAINT,
        WTS_SESSION_LOGON,
    };

    const REG: RegisteredMessages = RegisteredMessages { taskbar_created: 0xC0A1, summon: 0xC0B2 };

    fn map(msg: u32, wparam: usize, lparam: isize) -> Option<AppEvent> {
        map_message(msg, wparam, lparam, &REG)
    }

    #[test]
    fn timers_map_by_id() {
        assert_eq!(map(WM_TIMER, 1, 0), Some(AppEvent::Timer(TimerId::Tick)));
        assert_eq!(map(WM_TIMER, 2, 0), Some(AppEvent::Timer(TimerId::Wake)));
        assert_eq!(map(WM_TIMER, 3, 0), Some(AppEvent::Timer(TimerId::Anim)));
        assert_eq!(map(WM_TIMER, 4, 0), Some(AppEvent::Timer(TimerId::Lan)));
        assert_eq!(map(WM_TIMER, 0, 0), None);
        assert_eq!(map(WM_TIMER, 5, 0), None);
    }

    #[test]
    fn tray_callback_goes_through_decode_callback() {
        assert_eq!(map(TRAY_CALLBACK, 0, NIN_SELECT as isize), Some(AppEvent::Tray(TrayEvent::LeftClick)));
        assert_eq!(
            map(TRAY_CALLBACK, 0xFFFF_FF38, WM_CONTEXTMENU as isize),
            Some(AppEvent::Tray(TrayEvent::RightClick { x: -200, y: -1 }))
        );
        assert_eq!(map(TRAY_CALLBACK, 0, NIN_BALLOONUSERCLICK as isize), Some(AppEvent::Tray(TrayEvent::BalloonClick)));
        assert_eq!(map(TRAY_CALLBACK, 0, WM_MOUSEMOVE as isize), None);
    }

    #[test]
    fn registered_messages_map_and_never_capture_wm_null() {
        assert_eq!(map(REG.taskbar_created, 0, 0), Some(AppEvent::TaskbarCreated));
        assert_eq!(map(REG.summon, 0, 0), Some(AppEvent::Summon));
        let failed = RegisteredMessages::default();
        assert_eq!(map_message(WM_NULL, 0, 0, &failed), None);
        assert_eq!(map_message(0xC0B2, 0, 0, &failed), None);
    }

    #[test]
    fn power_broadcast_maps_suspend_and_automatic_resume_only() {
        assert_eq!(map(WM_POWERBROADCAST, PBT_APMSUSPEND as usize, 0), Some(AppEvent::Suspend));
        assert_eq!(map(WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC as usize, 0), Some(AppEvent::Resume));
        assert_eq!(map(WM_POWERBROADCAST, PBT_APMRESUMESUSPEND as usize, 0), None);
        assert_eq!(map(WM_POWERBROADCAST, 10, 0), None);
    }

    #[test]
    fn session_changes_map_disconnect_to_lock_and_connect_to_unlock() {
        for code in [WTS_SESSION_LOCK, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_DISCONNECT] {
            assert_eq!(map(WM_WTSSESSION_CHANGE, code as usize, 0), Some(AppEvent::SessionLock), "code {code}");
        }
        for code in [WTS_SESSION_UNLOCK, WTS_CONSOLE_CONNECT, WTS_REMOTE_CONNECT] {
            assert_eq!(map(WM_WTSSESSION_CHANGE, code as usize, 0), Some(AppEvent::SessionUnlock), "code {code}");
        }
        assert_eq!(map(WM_WTSSESSION_CHANGE, WTS_SESSION_LOGON as usize, 0), None);
    }

    #[test]
    fn display_changes_include_work_area_setting_only() {
        assert_eq!(map(WM_DISPLAYCHANGE, 32, 0x0438_0780), Some(AppEvent::DisplayChanged));
        assert_eq!(map(WM_DPICHANGED, 0x0090_0090, 0), Some(AppEvent::DisplayChanged));
        assert_eq!(map(WM_SETTINGCHANGE, SPI_SETWORKAREA.0 as usize, 0), Some(AppEvent::DisplayChanged));
        assert_eq!(map(WM_SETTINGCHANGE, 0, 0), None);
    }

    #[test]
    fn end_session_follows_wparam_and_close_always_ends() {
        assert_eq!(map(WM_ENDSESSION, 1, 0), Some(AppEvent::EndSession { ending: true }));
        assert_eq!(map(WM_ENDSESSION, 0, 0), Some(AppEvent::EndSession { ending: false }));
        assert_eq!(map(WM_CLOSE, 0, 0), Some(AppEvent::EndSession { ending: true }));
        assert_eq!(map(WM_TIMECHANGE, 0, 0), Some(AppEvent::TimeChanged));
    }

    #[test]
    fn messages_answered_in_place_or_ignored_map_to_nothing() {
        assert_eq!(map(WM_QUERYENDSESSION, 0, 0), None);
        assert_eq!(map(WM_PAINT, 0, 0), None);
        assert_eq!(map(WM_NULL, 0, 0), None);
    }

    thread_local! {
        static SEEN: RefCell<Vec<AppEvent>> = const { RefCell::new(Vec::new()) };
    }

    fn record(ev: AppEvent) {
        SEEN.with(|s| s.borrow_mut().push(ev));
    }

    fn count(ev: &AppEvent) -> usize {
        SEEN.with(|s| s.borrow().iter().filter(|e| *e == ev).count())
    }

    fn drain() {
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&msg) };
        }
    }

    fn pump_for(ms: u64, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        loop {
            drain();
            if done() || start.elapsed() >= Duration::from_millis(ms) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn window_routes_messages_to_the_dispatcher() {
        // A fresh thread: the dispatcher is thread-local and libtest may reuse the main thread.
        std::thread::spawn(|| {
            set_dispatcher(record);
            let window = AppWindow::create().expect("app window");
            let hwnd = window.hwnd();
            assert_eq!(window.session_notification_error(), None);

            assert_eq!(unsafe { SendMessageW(hwnd, WM_QUERYENDSESSION, None, None) }, LRESULT(1));
            unsafe { SendMessageW(hwnd, WM_CLOSE, None, None) };
            assert!(unsafe { IsWindow(Some(hwnd)) }.as_bool(), "WM_CLOSE must not destroy the window");
            assert_eq!(count(&AppEvent::EndSession { ending: true }), 1);

            unsafe { SendMessageW(hwnd, WM_WTSSESSION_CHANGE, Some(WPARAM(WTS_SESSION_LOCK as usize)), None) };
            assert_eq!(count(&AppEvent::SessionLock), 1);

            let summon = registered().summon;
            assert!(summon >= 0xC000);
            unsafe { PostMessageW(Some(hwnd), summon, WPARAM(0), LPARAM(0)) }.expect("post summon");
            pump_for(2_000, || count(&AppEvent::Summon) > 0);
            assert_eq!(count(&AppEvent::Summon), 1);

            let wake = AppEvent::Timer(TimerId::Wake);
            window.set_timer(TimerId::Wake, 10);
            pump_for(3_000, || count(&wake) > 0);
            pump_for(150, || false);
            assert_eq!(count(&wake), 1, "Wake is one-shot");

            let tick = AppEvent::Timer(TimerId::Tick);
            assert_eq!(window.try_set_timer(TimerId::Tick, 10), Ok(()));
            pump_for(3_000, || count(&tick) >= 2);
            assert!(count(&tick) >= 2, "Tick is periodic");
            window.kill_timer(TimerId::Tick);
            drain();
            let after_kill = count(&tick);
            pump_for(150, || false);
            assert_eq!(count(&tick), after_kill, "no Tick after kill_timer");

            drop(window);
            assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());

            let stale = AppWindow { hwnd, session_error: register_session_notifications(hwnd) };
            let session_error = stale.session_notification_error().expect("a destroyed window cannot register");
            assert!(session_error.contains("WTSRegisterSessionNotification"), "{session_error}");
            let timer_error = stale.try_set_timer(TimerId::Tick, 10).expect_err("a destroyed window has no timers");
            assert!(timer_error.contains("SetTimer(Tick, 10 ms)"), "{timer_error}");
        })
        .join()
        .expect("window thread");
    }
}
