//! Thin Win32 helpers shared by the shell, and the event dispatcher seam: every wndproc converts its message to an
//! `AppEvent` and calls `post_event`; `app` installs the dispatcher (queue + reentrancy-safe drain).
//! `SystemClock`, `mono_ms` and `unpack_point` live here.

pub mod adapters;
pub mod app_window;
pub mod firewall;
pub mod hash;
pub mod http;
pub mod install;
pub mod power;
pub mod single_instance;
pub mod sysinfo;

use crate::event::AppEvent;
use crate::geom::PointF;
use crate::time::{Clock, Date, LocalDateTime, TimeOfDay};
use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod, TIMERR_NOERROR};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemDirectoryW};
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Shell::{
    AssocQueryStringW, ShellExecuteExW, ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_EXECUTABLE, SEE_MASK_FLAG_NO_UI,
    SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

thread_local! {
    static DISPATCHER: Cell<Option<fn(AppEvent)>> = const { Cell::new(None) };
}

/// Process-wide because the system timer resolution is process-wide.
static FINE_TIMER_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Longest path `GetModuleFileNameW` can return (extended-length paths).
const MAX_LONG_PATH: usize = 32_768;

/// NUL-terminated UTF-16.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// NUL-terminated UTF-16 of an OS string, lossless for paths that are not valid Unicode.
fn wide_os(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// Called by `app::run` before any window exists.
pub fn set_dispatcher(f: fn(AppEvent)) {
    DISPATCHER.with(|d| d.set(Some(f)));
}

/// Forwards to the installed dispatcher; dropped silently before installation.
pub fn post_event(ev: AppEvent) {
    if let Some(dispatch) = DISPATCHER.with(Cell::get) {
        dispatch(ev);
    }
}

/// `GetModuleHandleW(None)` as an HINSTANCE.
pub fn hinstance() -> HINSTANCE {
    unsafe { GetModuleHandleW(PCWSTR::null()) }.map(HINSTANCE::from).unwrap_or_default()
}

/// `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)`, failure ignored (the manifest already declares it).
pub fn init_dpi_awareness() {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// `CoInitializeEx(COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)` once at startup (ShellExecuteExW wants COM).
pub fn init_com() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
}

/// `SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX)`: after startup and after everything hides.
pub fn trim_working_set() {
    let _ = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

/// `timeBeginPeriod(1)` while ANIM runs (the default 15.6 ms tick turns a 33 ms timer into ~47 ms); paired with
/// `end_fine_timer` when ANIM is killed. Calls must stay balanced.
pub fn begin_fine_timer() {
    if !FINE_TIMER_ACTIVE.swap(true, Ordering::Relaxed) && unsafe { timeBeginPeriod(1) } != TIMERR_NOERROR {
        FINE_TIMER_ACTIVE.store(false, Ordering::Relaxed);
    }
}

pub fn end_fine_timer() {
    if FINE_TIMER_ACTIVE.swap(false, Ordering::Relaxed) {
        unsafe { timeEndPeriod(1) };
    }
}

/// Full path of the running exe (`GetModuleFileNameW`), for autostart.
pub fn exe_path() -> Option<PathBuf> {
    let mut buf = vec![0u16; 260];
    loop {
        let len = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
        if len == 0 {
            return None;
        }
        if len < buf.len() {
            buf.truncate(len);
            return Some(PathBuf::from(OsString::from_wide(&buf)));
        }
        if buf.len() >= MAX_LONG_PATH {
            return None;
        }
        buf.resize(buf.len() * 2, 0);
    }
}

/// Opens the config file without ever showing the "How do you want to open this file?" dialog:
/// `AssocQueryStringW(ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_EXECUTABLE, ".toml", "open")`; with an association
/// `ShellExecuteExW("open", SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI)`, otherwise (or when that fails)
/// `notepad.exe "<path>"`. Deferred: may pump messages.
pub fn open_in_editor(path: &std::path::Path) -> Result<(), String> {
    let file = wide_os(path.as_os_str());
    if has_toml_association() && shell_open(&file, None).is_ok() {
        return Ok(());
    }
    let params = wide_os(&quoted_arg(path));
    shell_open(&wide_os(notepad_exe().as_os_str()), Some(&params))
        .map_err(|e| format!("open {} in notepad: {e}", path.display()))
}

fn has_toml_association() -> bool {
    let mut len = 0u32;
    let (flags, query) = (ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR_EXECUTABLE);
    let hr = unsafe { AssocQueryStringW(flags, query, w!(".toml"), w!("open"), None, &mut len) };
    // With no output buffer the call reports the needed length, NUL included.
    hr.is_ok() && len > 1
}

/// Windows paths cannot contain `"`, so wrapping in quotes is a complete escape.
fn quoted_arg(path: &Path) -> OsString {
    let mut arg = OsString::from("\"");
    arg.push(path.as_os_str());
    arg.push("\"");
    arg
}

fn notepad_exe() -> PathBuf {
    let mut buf = [0u16; 260];
    let len = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    match buf.get(..len) {
        Some(dir) if len > 0 => PathBuf::from(OsString::from_wide(dir)).join("notepad.exe"),
        _ => PathBuf::from("notepad.exe"),
    }
}

fn shell_open(file: &[u16], params: Option<&[u16]>) -> windows::core::Result<()> {
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("open"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: params.map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info) }
}

/// Milliseconds since the first call (made at startup). `Instant` (QueryPerformanceCounter) has sub-ms resolution,
/// unlike the 10-16 ms steps of `GetTickCount64`. Source of `FrameInput.mono_ms`, `MouseEvent.t_ms` and every
/// `mono_ms` argument.
pub fn mono_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Screen point packed as two signed 16-bit halves (`GetMessagePos`, tray `wParam` anchors). Sign extension keeps
/// monitors left of or above the primary at negative coordinates.
pub fn unpack_point(packed: u32) -> PointF {
    PointF::new((packed & 0xFFFF) as u16 as i16 as f32, (packed >> 16) as u16 as i16 as f32)
}

/// `GetLocalTime` + `mono_ms`.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> LocalDateTime {
        let st = unsafe { GetLocalTime() };
        let date = Date::new(st.wYear as i32, st.wMonth as u8, st.wDay as u8).unwrap_or(Date::from_days(0));
        LocalDateTime::new(date, TimeOfDay::hm(st.wHour, st.wMinute), st.wSecond.min(59) as u8)
    }

    fn monotonic_ms(&self) -> u64 {
        mono_ms()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn unpack_point_sign_extends() {
        assert_eq!(unpack_point(0x0014_000A), PointF::new(10.0, 20.0));
        assert_eq!(unpack_point(0xFFFF_FF38), PointF::new(-200.0, -1.0));
    }

    #[test]
    fn system_clock_reads_a_valid_time() {
        let t = SystemClock.now();
        assert!(t.date.year >= 2024 && t.time.hour() < 24);
        assert!(SystemClock.monotonic_ms() <= mono_ms());
    }

    #[test]
    fn wide_is_nul_terminated_utf16() {
        assert_eq!(wide(""), vec![0]);
        assert_eq!(wide("ab"), vec![0x61, 0x62, 0]);
        assert_eq!(wide("Giọt"), vec![0x47, 0x69, 0x1ECD, 0x74, 0]);
        assert_eq!(wide("\u{1F4A7}"), vec![0xD83D, 0xDCA7, 0]);
    }

    #[test]
    fn wide_os_keeps_unpaired_surrogates() {
        let raw = OsString::from_wide(&[0x61, 0xD800, 0x62]);
        assert_eq!(wide_os(&raw), vec![0x61, 0xD800, 0x62, 0]);
    }

    thread_local! {
        static SEEN: RefCell<Vec<AppEvent>> = const { RefCell::new(Vec::new()) };
    }

    fn record(ev: AppEvent) {
        SEEN.with(|s| s.borrow_mut().push(ev));
    }

    #[test]
    fn post_event_reaches_dispatcher_only_after_installation() {
        // A fresh thread: libtest runs tests on the main thread with --test-threads=1, sharing thread-locals.
        std::thread::spawn(|| {
            post_event(AppEvent::Summon);
            assert!(SEEN.with(|s| s.borrow().is_empty()));
            set_dispatcher(record);
            post_event(AppEvent::Summon);
            post_event(AppEvent::TimeChanged);
            assert_eq!(SEEN.with(|s| s.borrow().clone()), vec![AppEvent::Summon, AppEvent::TimeChanged]);
        })
        .join()
        .expect("dispatcher thread");
    }

    #[test]
    fn fine_timer_calls_stay_balanced() {
        begin_fine_timer();
        begin_fine_timer();
        assert!(FINE_TIMER_ACTIVE.load(Ordering::Relaxed));
        end_fine_timer();
        assert!(!FINE_TIMER_ACTIVE.load(Ordering::Relaxed));
        end_fine_timer();
        assert!(!FINE_TIMER_ACTIVE.load(Ordering::Relaxed));
    }

    #[test]
    fn exe_path_points_at_the_running_exe() {
        let path = exe_path().expect("module path");
        assert!(path.is_absolute());
        assert_eq!(path.extension().and_then(OsStr::to_str), Some("exe"));
        assert!(path.exists());
    }

    #[test]
    fn notepad_lives_in_the_system_directory() {
        let exe = notepad_exe();
        assert!(exe.is_absolute(), "{}", exe.display());
        assert!(exe.ends_with("notepad.exe"));
    }

    #[test]
    fn quoted_arg_wraps_paths_with_spaces() {
        let arg = quoted_arg(Path::new(r"C:\Users\Bé Giọt\AppData\Roaming\giot\config.toml"));
        assert_eq!(arg, OsString::from(r#""C:\Users\Bé Giọt\AppData\Roaming\giot\config.toml""#));
    }

    #[test]
    fn hinstance_is_the_running_module() {
        assert!(!hinstance().is_invalid());
    }
}
