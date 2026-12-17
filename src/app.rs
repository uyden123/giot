//! Shell-side application: startup sequence, the thread-local `APP` + event queue with the reentrancy-safe drain, effect execution, the deferred modal list, the shell-owned LAN socket, and the message loop.
//! Reentrancy contract: docs/arch/architecture.md § Reentrancy rules (APP, QUEUE, DEFERRED, IN_MODAL).

mod handle;
mod lan_state;

use crate::autostart;
use crate::config::Config;
use crate::demo::{self, DemoMode};
use crate::dialogue;
use crate::event::{AppEvent, MenuCmd, TimerId};
use crate::frame::{Effect, FrameInput, LanInbox, LayerId, MonitorInfo, MouseEvent, SoundId, TrackedWindow};
use crate::geom::{PointF, RectI};
use crate::lan::{self, LanLink};
use crate::lan_diag::{self, ClosedWhy};
use handle::Handle;
use lan_state::{os_error_code, LanState};
use crate::log;
use crate::memory::{LoadOutcome, Memory};
use crate::overlay::LayerWindow;
use crate::paths::Paths;
use crate::render::text::Fonts;
use crate::scheduler::{self, TickInput, TimerPlan};
use crate::settings::SettingValue;
use crate::smooth::DtSmoother;
use crate::sound;
use crate::stage::{LayerHost, LayerStack, LayerSurface};
use crate::time::{Clock, LocalDateTime};
use crate::tray::{self, MenuModel, Tray};
use crate::tuning::{anim_interval_ms, FRAME_DT_MAX_S, TICK_INTERVAL_MS};
use crate::win::app_window::{self, AppWindow, TRAY_CALLBACK};
use crate::update::{self, Version};
use crate::win::{self, adapters, firewall, http, install, power, single_instance, sysinfo, SystemClock};
use crate::world::World;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND};

/// Longest one-shot Wake (§ Timers); the world re-plans when it fires.
const WAKE_MAX_MS: u64 = 6 * 60 * 60 * 1000;
/// A Wake planned for an instant already past still waits this long, so a stale plan cannot spin the loop.
const WAKE_MIN_MS: u64 = 1_000;
/// Wait before the shell tries a LAN port that failed to bind again.
const LAN_RETRY_MS: u64 = 5 * 60 * 1000;
/// Mouse events kept for the next frame; the oldest go first.
const MOUSE_BUFFER_MAX: usize = 256;

const BALLOON_TITLE: &str = "Giọt";
const MSG_NO_DATA_DIR: &str = "Tui hông tạo được thư mục dữ liệu, hôm nay tui hông lưu gì được nha.";
const MSG_MEMORY_CORRUPT: &str = "Trí nhớ của tui bị lỗi, tui cất bản cũ thành memory.toml.bad rồi làm quen lại từ đầu nha.";
const MSG_MEMORY_UNAVAILABLE: &str = "Tui hông mở được file trí nhớ, lần này tui sẽ hông lưu gì để giữ nó nguyên vẹn nha.";
const MSG_SAVE_FAILED: &str = "Tui hông lưu được trí nhớ, lát nữa tui thử lại nha.";
const MSG_LAN_FAILED: &str = "Tui hông mở được kết nối LAN, hôm nay tui chơi một mình nha.";
const MSG_AUTOSTART_FAILED: &str = "Tui hông đổi được chế độ khởi động cùng Windows.";
const MSG_OPEN_CONFIG_FAILED: &str = "Tui hông mở được file cấu hình.";
const MSG_SETTINGS_FAILED: &str = "Tui hông lưu được cài đặt vào file cấu hình, bản cũ vẫn nguyên nha.";
const LAN_DIAG_TITLE: &str = "Giọt: kiểm tra LAN";
/// The fullscreen probe is read at most this often.
const FULLSCREEN_POLL_MS: u64 = 1_000;
/// A restarted exe waits this long, in steps, for the old one to give up the single-instance mutex.
const UPDATED_WAIT_STEPS: u32 = 50;
const UPDATED_WAIT_STEP_MS: u64 = 100;

/// Modal work that may pump messages, run only with no APP borrow held (§ Reentrancy rules 6).
enum Deferred {
    TrayMenu { model: MenuModel, x: i32, y: i32 },
    OpenConfig(PathBuf),
    /// The LAN diagnostics text, shown in a message box (Ctrl+C copies it).
    LanDiag(String),
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static QUEUE: RefCell<VecDeque<AppEvent>> = const { RefCell::new(VecDeque::new()) };
    static DEFERRED: RefCell<VecDeque<Deferred>> = const { RefCell::new(VecDeque::new()) };
    static IN_MODAL: Cell<bool> = const { Cell::new(false) };
}

/// Startup (§ Runtime & event flow), then `win::app_window::run_message_loop`, then teardown.
pub fn run() {
    log::install_panic_hook();
    win::mono_ms();
    win::init_dpi_awareness();
    win::init_com();
    let mut args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let updated = args.iter().any(|a| a == update::UPDATED_FLAG);
    args.retain(|a| a != update::UPDATED_FLAG);
    let (demo, usage) = match demo::parse_args(&args) {
        Ok(mode) => (mode, None),
        Err(message) => (demo::fallback(&args), Some(message)),
    };
    let _instance = match demo {
        Some(_) => None,
        None => match acquire_instance(updated) {
            Some(guard) => Some(guard),
            None => {
                app_window::summon_running_instance();
                return;
            }
        },
    };
    if demo.is_none() {
        if let Some(dir) = win::exe_path().and_then(|exe| exe.parent().map(Path::to_path_buf)) {
            install::clean_old(&dir);
        }
    }
    let Some(app) = start(demo, usage, updated) else { return };
    APP.with(|cell| cell.replace(Some(app)));
    pump();
    with_app(App::finish_startup);
    pump();
    app_window::run_message_loop();
    // Windows are destroyed outside the borrow: their teardown messages find APP empty and stay queued.
    let app = APP.with(|cell| cell.replace(None));
    drop(app);
}

/// The single-instance mutex; the exe an update just started waits a few seconds for the old one to let go of it (there is no message loop yet to block).
fn acquire_instance(updated: bool) -> Option<single_instance::InstanceGuard> {
    for _ in 0..if updated { UPDATED_WAIT_STEPS } else { 1 } {
        if let Some(guard) = single_instance::acquire() {
            return Some(guard);
        }
        std::thread::sleep(std::time::Duration::from_millis(UPDATED_WAIT_STEP_MS));
    }
    None
}

/// Everything up to the installed `App`; `None` only when the app window cannot be created.
fn start(demo: Option<DemoMode>, usage: Option<String>, updated: bool) -> Option<App> {
    let is_demo = demo.is_some();
    let mut notices: Vec<String> = usage.iter().cloned().collect();
    if updated {
        notices.push(format!("Giọt vừa cập nhật lên phiên bản {} rồi nha.", env!("CARGO_PKG_VERSION")));
    }
    let paths = match Paths::resolve() {
        Some(p) if is_demo => p.dir.is_dir().then_some(p),
        Some(p) => match p.ensure_dir() {
            Ok(()) => Some(p),
            Err(e) => {
                notices.push(MSG_NO_DATA_DIR.to_string());
                log::error(&e);
                None
            }
        },
        None => {
            notices.push(MSG_NO_DATA_DIR.to_string());
            None
        }
    };
    if let Some(p) = &paths {
        log::init(&p.log);
    }
    if let Some(message) = &usage {
        log::error(&format!("command line: {message}"));
    }
    let (config, config_error) = load_config(paths.as_ref(), is_demo);
    notices.extend(config_error);
    let (memory, memory_ok, memory_notice) = match &paths {
        Some(p) if is_demo => (read_only_memory(&p.memory), false, None),
        Some(p) => memory_from(Memory::load(&p.memory)),
        None => (Memory::fresh(), false, None),
    };
    notices.extend(memory_notice.map(str::to_string));
    let now = SystemClock.now();
    let world = World::new(config, memory, demo, now, win::mono_ms());
    win::set_dispatcher(dispatch);
    let window = match AppWindow::create() {
        Ok(window) => window,
        Err(e) => {
            log::error(&e);
            return None;
        }
    };
    if let Some(e) = window.session_notification_error() {
        log::error(e);
    }
    let mut tray = Tray::new(window.hwnd(), TRAY_CALLBACK);
    tray.add(&world.tray_view(now));
    Some(App {
        can_save: memory_ok && !is_demo && paths.is_some(),
        world,
        window,
        tray,
        layers: LayerStack::new(),
        host: OverlayHost,
        fonts: Fonts::new(),
        monitors: sysinfo::monitors(),
        paths,
        demo: is_demo,
        locked: false,
        armed: Armed::default(),
        anim_period_ms: 0,
        last_frame_ms: 0,
        mouse: Vec::new(),
        lan: None,
        lan_retry: LanRetry::default(),
        now,
        quitting: false,
        save_failure_shown: false,
        last_layer_error: None,
        skin_ready: false,
        notices,
        dt: DtSmoother::default(),
        handle: Handle::default(),
        panel_focus_pending: false,
        fullscreen: (0, false),
        lan_state: LanState::default(),
    })
}

/// Demo never creates or rewrites the file: an unreadable or broken config previews with the defaults.
fn load_config(paths: Option<&Paths>, demo: bool) -> (Config, Option<String>) {
    match paths {
        Some(p) if !demo => {
            let load = Config::load_or_create(&p.config);
            if let Some(e) = &load.error {
                log::error(e);
            }
            (load.config, load.error)
        }
        Some(p) => (std::fs::read_to_string(&p.config).ok().and_then(|text| Config::parse(&text).ok()).unwrap_or_default(), None),
        None => (Config::default(), None),
    }
}

/// Demo reads memory.toml without the corrupt-file recovery, which would move the file.
fn read_only_memory(path: &Path) -> Memory {
    std::fs::read_to_string(path).ok().and_then(|text| Memory::from_toml(&text).ok()).unwrap_or_else(Memory::fresh)
}

/// The memory to run on, whether this session may save it, and the balloon to show (the error is already logged).
fn memory_from(outcome: LoadOutcome) -> (Memory, bool, Option<&'static str>) {
    match outcome {
        LoadOutcome::Fresh(memory) | LoadOutcome::Loaded(memory) => (memory, true, None),
        LoadOutcome::Corrupt { memory, .. } => (memory, true, Some(MSG_MEMORY_CORRUPT)),
        LoadOutcome::Unavailable { memory, .. } => (memory, false, Some(MSG_MEMORY_UNAVAILABLE)),
    }
}

/// Installed with `win::set_dispatcher`: every wndproc lands here (§ Reentrancy rules 2).
fn dispatch(ev: AppEvent) {
    QUEUE.with(|q| q.borrow_mut().push_back(ev));
    pump();
}

/// Drains the queue when APP is free, then runs deferred modal work unless a modal loop below us owns it.
fn pump() {
    if drain() && !IN_MODAL.with(Cell::get) {
        run_deferred();
    }
}

/// One event at a time with APP borrowed; false when APP is busy (an outer drain picks the event up) or not installed.
fn drain() -> bool {
    APP.with(|cell| {
        let Ok(mut guard) = cell.try_borrow_mut() else { return false };
        let Some(app) = guard.as_mut() else { return false };
        while let Some(ev) = QUEUE.with(|q| q.borrow_mut().pop_front()) {
            app.handle(ev);
        }
        true
    })
}

fn run_deferred() {
    while let Some(item) = DEFERRED.with(|d| d.borrow_mut().pop_front()) {
        IN_MODAL.with(|m| m.set(true));
        let chosen = run_modal(item);
        IN_MODAL.with(|m| m.set(false));
        if let Some(cmd) = chosen {
            QUEUE.with(|q| q.borrow_mut().push_back(AppEvent::Menu(cmd)));
        }
        drain();
    }
}

fn run_modal(item: Deferred) -> Option<MenuCmd> {
    match item {
        Deferred::TrayMenu { model, x, y } => tray::show_menu(app_hwnd()?, &model, x, y),
        Deferred::OpenConfig(path) => {
            if let Err(e) = win::open_in_editor(&path) {
                log::error(&e);
                with_app(|app| app.tray.balloon(BALLOON_TITLE, MSG_OPEN_CONFIG_FAILED));
            }
            None
        }
        Deferred::LanDiag(text) => {
            let (title, body) = (win::wide(LAN_DIAG_TITLE), win::wide(&text));
            unsafe { MessageBoxW(app_hwnd(), windows::core::PCWSTR(body.as_ptr()), windows::core::PCWSTR(title.as_ptr()), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND) };
            None
        }
    }
}

fn app_hwnd() -> Option<HWND> {
    APP.with(|cell| cell.try_borrow().ok().and_then(|app| app.as_ref().map(|a| a.window.hwnd())))
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok().and_then(|mut app| app.as_mut().map(f)))
}

/// Which timers the shell armed; a `WM_TIMER` for a disarmed id was posted before its `KillTimer` and is dropped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Armed {
    tick: bool,
    wake: bool,
    anim: bool,
    lan: bool,
}

impl Armed {
    fn get(self, id: TimerId) -> bool {
        match id {
            TimerId::Tick => self.tick,
            TimerId::Wake => self.wake,
            TimerId::Anim => self.anim,
            TimerId::Lan => self.lan,
        }
    }

    fn set(&mut self, id: TimerId, on: bool) {
        match id {
            TimerId::Tick => self.tick = on,
            TimerId::Wake => self.wake = on,
            TimerId::Anim => self.anim = on,
            TimerId::Lan => self.lan = on,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TimerOp {
    Arm(TimerId, u32),
    Kill(TimerId),
}

/// `Effect::Reschedule` (§ Timers): Tick keeps its running cadence instead of restarting on every re-plan.
fn timer_ops(armed: Armed, plan: TimerPlan, now: LocalDateTime) -> Vec<TimerOp> {
    let (tick, wake) = match plan {
        TimerPlan::Tick => (true, None),
        TimerPlan::WakeAt(at) => (false, Some(wake_delay_ms(now, at))),
        TimerPlan::Off => (false, None),
    };
    let mut ops = Vec::new();
    match (tick, armed.tick) {
        (true, false) => ops.push(TimerOp::Arm(TimerId::Tick, TICK_INTERVAL_MS)),
        (false, true) => ops.push(TimerOp::Kill(TimerId::Tick)),
        _ => {}
    }
    match wake {
        Some(ms) => ops.push(TimerOp::Arm(TimerId::Wake, ms)),
        None if armed.wake => ops.push(TimerOp::Kill(TimerId::Wake)),
        None => {}
    }
    ops
}

fn wake_delay_ms(now: LocalDateTime, at: LocalDateTime) -> u32 {
    scheduler::ms_until(now, at).clamp(WAKE_MIN_MS, WAKE_MAX_MS) as u32
}

fn frame_dt(previous_ms: u64, now_ms: u64) -> f32 {
    (now_ms.saturating_sub(previous_ms) as f32 / 1000.0).min(FRAME_DT_MAX_S)
}

/// Demo never writes or opens a socket, a session without a usable memory file never saves, and a menu asked for inside a modal loop is dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Policy {
    demo: bool,
    can_save: bool,
    in_modal: bool,
}

/// Shell operations `Effect`s turn into; `App` performs them, tests record them.
trait Shell {
    fn play_sound(&mut self, id: SoundId);
    fn update_tray(&mut self);
    fn balloon(&mut self, title: &str, text: &str);
    fn save_memory(&mut self);
    fn reschedule(&mut self);
    fn trim_memory(&mut self);
    fn defer_open_config(&mut self);
    fn reload_config(&mut self);
    fn set_autostart(&mut self, on: bool);
    fn defer_tray_menu(&mut self, x: i32, y: i32);
    fn lan_open(&mut self, port: u16);
    fn lan_close(&mut self);
    fn lan_send(&mut self, line: &str);
    fn defer_lan_diag(&mut self);
    fn panel_focus(&mut self, on: bool);
    fn save_settings(&mut self, edits: Vec<(usize, SettingValue)>);
    fn update_check(&mut self);
    fn update_install(&mut self);
    fn quit(&mut self);
}

/// In order (§ Frame contract step 4).
fn execute(effects: Vec<Effect>, policy: Policy, shell: &mut impl Shell) {
    for effect in effects {
        match effect {
            Effect::PlaySound(id) => shell.play_sound(id),
            Effect::UpdateTray => shell.update_tray(),
            Effect::Balloon { title, text } => shell.balloon(&title, &text),
            Effect::SaveMemory if policy.can_save && !policy.demo => shell.save_memory(),
            Effect::SaveMemory => {}
            Effect::Reschedule => shell.reschedule(),
            Effect::TrimMemory => shell.trim_memory(),
            Effect::OpenConfigFile => shell.defer_open_config(),
            Effect::ReloadConfig => shell.reload_config(),
            Effect::SetAutostart(on) if !policy.demo => shell.set_autostart(on),
            Effect::SetAutostart(_) => {}
            Effect::ShowTrayMenu { x, y } if !policy.in_modal => shell.defer_tray_menu(x, y),
            Effect::ShowTrayMenu { .. } => {}
            Effect::LanOpen { port } if !policy.demo => shell.lan_open(port),
            Effect::LanOpen { .. } => {}
            Effect::LanClose => shell.lan_close(),
            Effect::LanSend(line) if !policy.demo => shell.lan_send(&line),
            Effect::LanSend(_) => {}
            Effect::ShowLanDiag if !policy.in_modal => shell.defer_lan_diag(),
            Effect::ShowLanDiag => {}
            Effect::PanelFocus(on) => shell.panel_focus(on),
            Effect::SaveSettings(edits) if !policy.demo => shell.save_settings(edits),
            Effect::SaveSettings(_) => {}
            Effect::UpdateCheck if !policy.demo => shell.update_check(),
            Effect::UpdateInstall if !policy.demo => shell.update_install(),
            Effect::UpdateCheck | Effect::UpdateInstall => {}
            Effect::Quit => shell.quit(),
        }
    }
}

struct OverlayHost;

impl LayerSurface for LayerWindow {
    fn present(&mut self, rect: RectI, rgba: &[u8]) -> Result<bool, String> {
        LayerWindow::present(self, rect, rgba)
    }

    fn hide(&mut self) {
        LayerWindow::hide(self)
    }

    fn bring_to_top(&mut self) {
        LayerWindow::bring_to_top(self)
    }
}

impl LayerHost for OverlayHost {
    type Surface = LayerWindow;

    fn create(&mut self, id: LayerId) -> Result<LayerWindow, String> {
        LayerWindow::create(id)
    }

    fn trim_memory(&mut self) {
        win::trim_working_set();
    }
}

/// The LAN port the world wants open after a failed bind; the world is never told, so the shell retries.
#[derive(Default)]
struct LanRetry {
    wanted: Option<(u16, u64)>,
    announced: bool,
}

impl LanRetry {
    /// Records a failed bind; true only for the first failure, which alone earns a balloon.
    fn failed(&mut self, port: u16, now_ms: u64) -> bool {
        self.wanted = Some((port, now_ms + LAN_RETRY_MS));
        !std::mem::replace(&mut self.announced, true)
    }

    fn cancel(&mut self) {
        *self = LanRetry::default();
    }

    fn due(&self, now_ms: u64) -> Option<u16> {
        self.wanted.filter(|(_, at)| now_ms >= *at).map(|(port, _)| port)
    }
}

/// Shell-owned state besides `World` (§ Runtime & event flow).
struct App {
    world: World,
    window: AppWindow,
    tray: Tray,
    layers: LayerStack<LayerWindow>,
    host: OverlayHost,
    fonts: Fonts,
    /// `sysinfo::monitors`, refreshed on `DisplayChanged`.
    monitors: Vec<MonitorInfo>,
    /// `None` when the data directory is unusable: nothing is read or written.
    paths: Option<Paths>,
    demo: bool,
    can_save: bool,
    locked: bool,
    armed: Armed,
    /// Period the Anim timer runs at.
    anim_period_ms: u32,
    last_frame_ms: u64,
    mouse: Vec<MouseEvent>,
    /// The open socket and its port.
    lan: Option<(u16, LanLink)>,
    lan_retry: LanRetry,
    /// One `SystemClock` read per event.
    now: LocalDateTime,
    quitting: bool,
    save_failure_shown: bool,
    last_layer_error: Option<String>,
    /// The configured skin is loaded into the world; a release puts the code-drawn Giọt back so PNG frames do not stay in RAM.
    skin_ready: bool,
    /// Startup problems, shown once the tray exists.
    notices: Vec<String>,
    /// Frame `dt` with the timer's jitter smoothed out (§ Smooth motion).
    dt: DtSmoother,
    /// The docked panel handle; the one window kept while everything else is released.
    handle: Handle,
    /// The panel opened and its window is not up yet: it gets the foreground right after its first present.
    panel_focus_pending: bool,
    /// `(mono ms, value)` of the last fullscreen probe, read at most once a second.
    fullscreen: (u64, bool),
    lan_state: LanState,
}

impl App {
    fn finish_startup(&mut self) {
        self.now = SystemClock.now();
        for notice in std::mem::take(&mut self.notices) {
            self.tray.balloon(BALLOON_TITLE, &notice);
        }
        self.clock_jump();
        self.sync_frames();
        self.sync_handle();
        win::trim_working_set();
    }

    fn handle(&mut self, ev: AppEvent) {
        if self.quitting {
            return;
        }
        self.now = SystemClock.now();
        match ev {
            AppEvent::Timer(id) => self.on_timer(id),
            AppEvent::Mouse(m) if m.layer == LayerId::Panel && !self.world.panel_open() => self.handle_mouse(m),
            AppEvent::Mouse(m) => self.buffer_mouse(m),
            AppEvent::Tray(t) => {
                let fx = self.world.on_tray(t, self.now, win::mono_ms());
                self.run(fx);
            }
            AppEvent::Menu(cmd) => {
                let fx = self.world.on_menu(cmd, self.now, win::mono_ms());
                self.run(fx);
            }
            AppEvent::TaskbarCreated => {
                let view = self.world.tray_view(self.now);
                self.tray.readd(&view);
            }
            AppEvent::TimeChanged | AppEvent::Resume => self.clock_jump(),
            AppEvent::Suspend => {}
            AppEvent::SessionLock => self.locked = true,
            AppEvent::SessionUnlock => {
                self.locked = false;
                self.clock_jump();
            }
            AppEvent::Summon => {
                let fx = self.world.on_summon(self.now, win::mono_ms());
                self.run(fx);
            }
            AppEvent::DisplayChanged => {
                self.monitors = sysinfo::monitors();
                self.update_tray();
                self.handle.drop_window();
            }
            AppEvent::EndSession { ending: true } => self.end_session(),
            AppEvent::EndSession { ending: false } => {}
            AppEvent::Key(key) => self.world.on_key(key),
            AppEvent::PanelFocusLost => self.world.on_panel_focus_lost(),
            AppEvent::UpdateStep => self.on_update_steps(),
        }
        self.sync_frames();
        self.sync_handle();
    }

    /// The update thread left steps in its mailbox: each becomes the status the panel and tray show.
    fn on_update_steps(&mut self) {
        for step in http::take_steps() {
            let fx = self.world.on_update_step(http::status_after(&step), self.now);
            self.run(fx);
        }
    }

    /// The primary monitor: the one that holds the screen origin, else the first.
    fn primary_monitor(&self) -> Option<MonitorInfo> {
        self.monitors.iter().find(|m| m.rect.contains(PointF::default())).or(self.monitors.first()).copied()
    }

    /// Fullscreen or presenting app, read at most once a second.
    fn fullscreen_now(&mut self) -> bool {
        let now = win::mono_ms();
        if now.saturating_sub(self.fullscreen.0) >= FULLSCREEN_POLL_MS || self.fullscreen.0 == 0 {
            self.fullscreen = (now.max(1), sysinfo::notifications_busy());
        }
        self.fullscreen.1
    }

    /// Shows, moves or hides the docked handle: on with `[ui] handle`, off while the panel is open, an app is fullscreen or the config says no.
    fn sync_handle(&mut self) {
        if !self.world.config().ui.handle || self.demo {
            self.handle.drop_window();
            return;
        }
        let wanted = match self.primary_monitor() {
            Some(m) if !self.world.panel_open() && !self.fullscreen_now() => {
                let scale = m.scale(1.0);
                Some((crate::panel::handle_rect(m.work, m.taskbar, scale), scale))
            }
            _ => None,
        };
        self.handle.sync(wanted);
    }

    /// A mouse event on the handle (the panel is closed): hover repaints it, a left click opens the panel, a right click puts it away (`[ui] handle` off).
    fn handle_mouse(&mut self, m: MouseEvent) {
        use crate::frame::MouseKind;
        match m.kind {
            MouseKind::Move => {
                if self.handle.set_hover(true) {
                    self.sync_handle();
                }
            }
            MouseKind::Leave => {
                if self.handle.set_hover(false) {
                    self.sync_handle();
                }
            }
            MouseKind::LeftDown => {
                let fx = self.world.on_menu(MenuCmd::OpenPanel(0), self.now, win::mono_ms());
                self.run(fx);
            }
            MouseKind::RightUp => {
                let mut fx = self.world.on_menu(MenuCmd::ToggleHandle, self.now, win::mono_ms());
                fx.push(Effect::Balloon {
                    title: "Đã cất tab giọt nước".to_string(),
                    text: "Bật lại ở menu khay ▸ Giọt, hoặc tab Cài đặt ▸ Giao diện. Bấm chuột trái vào icon khay cũng mở sổ tay.".to_string(),
                });
                self.run(fx);
            }
            _ => {}
        }
    }

    fn on_timer(&mut self, id: TimerId) {
        if !self.armed.get(id) {
            return;
        }
        match id {
            TimerId::Tick => self.tick(),
            TimerId::Wake => {
                // The wndproc already killed the one-shot.
                self.armed.wake = false;
                self.ensure_tray();
                self.clock_jump();
            }
            TimerId::Anim => self.frame(),
            TimerId::Lan => self.lan_poll(),
        }
    }

    fn tick(&mut self) {
        self.ensure_tray();
        if let Some(port) = self.lan_retry.due(win::mono_ms()) {
            self.lan_open(port);
        }
        let inbox = match &self.lan {
            Some((_, link)) => {
                self.lan_state.refresh(adapters::enumerate());
                let datagrams = link.drain();
                self.lan_state.heard(&datagrams);
                LanInbox { datagrams, own_ips: self.lan_state.own_ips(), nets: self.lan_state.nets() }
            }
            None => LanInbox::default(),
        };
        let input = TickInput {
            now: self.now,
            idle_seconds: sysinfo::idle_seconds(),
            locked: self.locked,
            busy: sysinfo::notifications_busy(),
            showing: self.world.wants_frames(),
            machine: power::probe(self.monitors.len()),
        };
        let fx = self.world.on_tick(&input, win::mono_ms(), &inbox);
        self.run(fx);
        // The socket may have opened or closed on this Tick's effects; the poll follows it.
        self.sync_lan_poll();
        self.lan_silence();
        self.sync_handle();
    }

    /// The silence rules of the open socket: a log line, and at most the balloons they allow.
    fn lan_silence(&mut self) {
        if !self.lan_state.is_open() {
            return;
        }
        let (neighbors, _) = self.world.lan_snapshot();
        let (log_line, balloon) = self.lan_state.silence(win::mono_ms(), self.now.date, neighbors);
        if let Some(line) = log_line {
            log::info(&line);
        }
        if let Some(balloon) = balloon {
            self.tray.balloon(BALLOON_TITLE, balloon.text);
        }
    }

    /// § Frame contract steps 1-4.
    fn frame(&mut self) {
        if !self.skin_ready {
            self.load_skin();
        }
        let request = self.world.frame_request();
        let mono_ms = win::mono_ms();
        let input = FrameInput {
            now: self.now,
            mono_ms,
            dt: self.dt.step(frame_dt(self.last_frame_ms, mono_ms)),
            cursor: sysinfo::cursor_pos(),
            double_click_ms: sysinfo::double_click_ms(),
            left_down: sysinfo::left_button_down(),
            mouse: std::mem::take(&mut self.mouse),
            monitors: self.monitors.clone(),
            foreground: sysinfo::foreground_window(),
            windows: request.windows.then(sysinfo::enum_windows),
            tracked: request.track.map(|key| TrackedWindow { key, info: sysinfo::window_info(key) }),
            app: request.app.then(|| sysinfo::foreground_exe_name().and_then(|exe| dialogue::app_category(&exe))).flatten(),
            fullscreen: self.fullscreen_now(),
        };
        self.last_frame_ms = mono_ms;
        let out = self.world.on_frame(&input, &mut self.fonts);
        let errors = self.layers.present(&mut self.host, &out.layers, |id, pm| self.world.render(id, pm, &mut self.fonts));
        for e in errors {
            self.log_layer_error(e);
        }
        if self.panel_focus_pending && self.layers.focus(LayerId::Panel) {
            self.panel_focus_pending = false;
        }
        self.run(out.effects);
    }

    /// Anim runs exactly while the world wants frames; when it stops, every layer, buffer and font goes (§ Frame contract step 5).
    fn sync_frames(&mut self) {
        if self.quitting {
            return;
        }
        let wants = self.world.wants_frames();
        let period = anim_interval_ms(self.world.anim_fps());
        if wants && !self.armed.anim {
            if self.arm(TimerId::Anim, period) {
                win::begin_fine_timer();
                self.last_frame_ms = win::mono_ms();
                self.anim_period_ms = period;
            }
        } else if wants && self.anim_period_ms != period {
            // A config reload changed `fps`: SetTimer with the same id replaces the running timer.
            if self.arm(TimerId::Anim, period) {
                self.anim_period_ms = period;
            }
        } else if !wants && self.armed.anim {
            self.disarm(TimerId::Anim);
            win::end_fine_timer();
            if self.layers.has_surfaces() || self.fonts.is_loaded() || self.skin_ready {
                self.release_layers();
            }
        }
    }

    /// `character::load` reads files, so the shell calls it: before the first frame of a show and after a config reload.
    fn load_skin(&mut self) {
        let skins = self.paths.as_ref().map(|p| p.skins.as_path());
        let giot = self.world.load_character(skins);
        self.world.set_character(giot);
        self.skin_ready = true;
    }

    fn clock_jump(&mut self) {
        let fx = self.world.on_clock_jump(self.now);
        self.run(fx);
        self.reschedule();
    }

    fn end_session(&mut self) {
        let fx = self.world.on_end_session(self.now);
        self.run(fx);
        self.quit();
    }

    fn run(&mut self, effects: Vec<Effect>) {
        let policy = Policy { demo: self.demo, can_save: self.can_save, in_modal: IN_MODAL.with(Cell::get) };
        execute(effects, policy, self);
    }

    fn buffer_mouse(&mut self, ev: MouseEvent) {
        // Without frames nothing would consume it (the CaptureLost of a layer torn down, for one).
        if !self.armed.anim {
            return;
        }
        if self.mouse.len() >= MOUSE_BUFFER_MAX {
            self.mouse.remove(0);
        }
        self.mouse.push(ev);
    }

    fn ensure_tray(&mut self) {
        if !self.tray.is_added() {
            let view = self.world.tray_view(self.now);
            self.tray.add(&view);
        }
    }

    fn arm(&mut self, id: TimerId, ms: u32) -> bool {
        match self.window.try_set_timer(id, ms) {
            Ok(()) => {
                self.armed.set(id, true);
                true
            }
            Err(e) => {
                log::error(&e);
                false
            }
        }
    }

    fn disarm(&mut self, id: TimerId) {
        if self.armed.get(id) {
            self.window.kill_timer(id);
            self.armed.set(id, false);
        }
    }

    /// `TimerId::Lan`: what arrived since the last drain goes to the world now (adapters are re-read on the Tick only).
    fn lan_poll(&mut self) {
        let Some((_, link)) = &self.lan else {
            self.disarm(TimerId::Lan);
            return;
        };
        let datagrams = link.drain();
        if datagrams.is_empty() {
            return;
        }
        self.lan_state.heard(&datagrams);
        let inbox = LanInbox { datagrams, own_ips: self.lan_state.own_ips(), nets: self.lan_state.nets() };
        let fx = self.world.on_lan(&inbox, self.now, win::mono_ms());
        self.run(fx);
    }

    /// The LAN poll runs exactly while the socket is open.
    fn sync_lan_poll(&mut self) {
        match (self.lan.is_some(), self.armed.get(TimerId::Lan)) {
            (true, false) => {
                self.arm(TimerId::Lan, crate::tuning::LAN_POLL_MS);
            }
            (false, true) => self.disarm(TimerId::Lan),
            _ => {}
        }
    }

    fn release_layers(&mut self) {
        if self.skin_ready {
            let art = self.world.code_drawn_character();
            self.world.set_character(art);
            self.skin_ready = false;
        }
        self.layers.release_all(&mut self.host, &mut self.fonts);
        self.mouse.clear();
        self.last_layer_error = None;
    }

    /// Once per distinct error: a layer failing every frame must not flood the capped log.
    fn log_layer_error(&mut self, e: String) {
        if self.last_layer_error.as_ref() != Some(&e) {
            log::error(&e);
            self.last_layer_error = Some(e);
        }
    }
}

impl Shell for App {
    fn play_sound(&mut self, id: SoundId) {
        sound::play(id);
    }

    fn update_tray(&mut self) {
        let view = self.world.tray_view(self.now);
        self.tray.update(&view);
    }

    fn balloon(&mut self, title: &str, text: &str) {
        self.tray.balloon(title, text);
    }

    fn save_memory(&mut self) {
        let Some(paths) = &self.paths else { return };
        if let Err(e) = self.world.memory().save_atomic(&paths.memory) {
            log::error(&e);
            if !self.save_failure_shown {
                self.save_failure_shown = true;
                self.tray.balloon(BALLOON_TITLE, MSG_SAVE_FAILED);
            }
        }
    }

    fn reschedule(&mut self) {
        let plan = self.world.timer_plan(self.now);
        for op in timer_ops(self.armed, plan, self.now) {
            match op {
                TimerOp::Arm(id, ms) => {
                    self.arm(id, ms);
                }
                TimerOp::Kill(id) => self.disarm(id),
            }
        }
    }

    fn trim_memory(&mut self) {
        if !self.world.wants_frames() {
            self.release_layers();
        }
    }

    fn defer_open_config(&mut self) {
        if let Some(paths) = &self.paths {
            let path = paths.config.clone();
            DEFERRED.with(|d| d.borrow_mut().push_back(Deferred::OpenConfig(path)));
        }
    }

    fn reload_config(&mut self) {
        let (config, error) = load_config(self.paths.as_ref(), self.demo);
        if let Some(e) = error {
            self.tray.balloon(BALLOON_TITLE, &e);
        }
        let fx = self.world.apply_config(config, self.now);
        self.skin_ready = false;
        self.run(fx);
        self.reschedule();
        self.handle.drop_window();
        self.sync_handle();
    }

    fn set_autostart(&mut self, on: bool) {
        let result = win::exe_path().ok_or_else(|| "exe path unavailable".to_string()).and_then(|exe| autostart::set(on, &exe));
        if let Err(e) = result {
            log::error(&format!("autostart {on}: {e}"));
            self.tray.balloon(BALLOON_TITLE, MSG_AUTOSTART_FAILED);
        }
    }

    fn defer_tray_menu(&mut self, x: i32, y: i32) {
        let model = tray::build_menu(&self.world.menu_state(autostart::is_enabled()));
        DEFERRED.with(|d| d.borrow_mut().push_back(Deferred::TrayMenu { model, x, y }));
    }

    fn lan_open(&mut self, port: u16) {
        if self.lan.as_ref().is_some_and(|(open, _)| *open == port) {
            return;
        }
        self.lan = None;
        match LanLink::open(port) {
            Ok(link) => {
                self.lan_state.refresh(adapters::enumerate());
                let verdict = win::exe_path().map_or(lan_diag::FirewallVerdict::Unknown(0), |exe| firewall::verdict(&exe, port));
                let line = self.lan_state.opened(self.now.time, win::mono_ms(), port, verdict.clone());
                log::info(&line);
                log::info(&format!("LAN firewall verdict={verdict:?}"));
                self.lan = Some((port, link));
                self.lan_retry.cancel();
                self.sync_lan_poll();
            }
            Err(e) => {
                log::error(&e);
                self.lan_state.bind_failed(port, os_error_code(&e));
                if self.lan_retry.failed(port, win::mono_ms()) {
                    self.tray.balloon(BALLOON_TITLE, MSG_LAN_FAILED);
                }
            }
        }
    }

    fn lan_close(&mut self) {
        self.disarm(TimerId::Lan);
        if self.lan.take().is_some() {
            let sent = self.lan_state.closed();
            if let Some(stats) = self.world.take_lan_closed() {
                log::info(&lan_diag::log_close(sent, &stats));
            }
        }
        self.lan_retry.cancel();
    }

    fn lan_send(&mut self, line: &str) {
        let Some((_, link)) = &self.lan else { return };
        let peers = lan::parse_peers(&self.world.config().lan.peers);
        let reports = link.send_all(line, &self.lan_state.adapters(), &peers);
        for message in self.lan_state.sent(&reports, self.now.time) {
            log::error(&message);
        }
    }

    fn defer_lan_diag(&mut self) {
        let Some(exe) = win::exe_path() else { return };
        let c = self.world.config();
        let why_closed = if !c.lan.enabled {
            ClosedWhy::Disabled
        } else if c.lan.nickname.trim().is_empty() {
            ClosedWhy::NoNickname
        } else {
            ClosedWhy::OutsideShift
        };
        let (port, peers) = (c.lan.port, lan::parse_peers(&c.lan.peers).len());
        self.lan_state.refresh(adapters::enumerate());
        self.lan_state.set_firewall(firewall::verdict(&exe, port));
        let (neighbors, stats) = self.world.lan_snapshot();
        let diag = self.lan_state.snapshot(why_closed, self.now.time, stats, neighbors, peers, exe.display().to_string());
        DEFERRED.with(|d| d.borrow_mut().push_back(Deferred::LanDiag(lan_diag::render(&diag))));
    }

    fn panel_focus(&mut self, on: bool) {
        self.panel_focus_pending = on;
    }

    /// The panel's edits go into config.toml in place (comments and order kept), then the file is read back like "Tải lại cấu hình".
    fn save_settings(&mut self, edits: Vec<(usize, SettingValue)>) {
        let Some(path) = self.paths.as_ref().map(|p| p.config.clone()) else { return };
        let written = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| crate::config_edit::apply(&text, &edits)).and_then(|text| {
            let tmp = crate::paths::with_suffix(&path, ".tmp");
            std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, &path)).map_err(|e| e.to_string())
        });
        match written {
            Ok(()) => self.reload_config(),
            Err(e) => {
                log::error(&format!("save settings: {e}"));
                self.tray.balloon(BALLOON_TITLE, MSG_SETTINGS_FAILED);
            }
        }
    }

    fn update_check(&mut self) {
        if let Some(current) = Version::parse(env!("CARGO_PKG_VERSION")) {
            http::start(current, true);
        }
    }

    /// The user confirmed in the panel: swap the exe and let the new one take over; a failure leaves everything as it was and says why.
    fn update_install(&mut self) {
        let Some(dir) = win::exe_path().and_then(|exe| exe.parent().map(Path::to_path_buf)) else { return };
        match install::swap_and_restart(&dir) {
            Ok(()) => self.end_session(),
            Err(why) => {
                log::error(&format!("update install: {why}"));
                self.world.on_update_failed(why.clone());
                self.tray.balloon(BALLOON_TITLE, &why);
            }
        }
    }

    /// Shutdown tail (§ Runtime & event flow): the world's end-of-session effects already ran.
    fn quit(&mut self) {
        if self.quitting {
            return;
        }
        self.quitting = true;
        for id in [TimerId::Tick, TimerId::Wake, TimerId::Anim, TimerId::Lan] {
            self.disarm(id);
        }
        win::end_fine_timer();
        self.lan_close();
        self.handle.drop_window();
        self.tray.remove();
        self.release_layers();
        app_window::post_quit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Memory;
    use crate::time::{Date, TimeOfDay};

    fn at(h: u16, m: u16, s: u8) -> LocalDateTime {
        LocalDateTime::new(Date::new(2026, 12, 14).expect("date"), TimeOfDay::hm(h, m), s)
    }

    #[test]
    fn a_failed_lan_bind_retries_after_the_wait_with_one_balloon_and_close_cancels_it() {
        let mut retry = LanRetry::default();
        assert_eq!(retry.due(u64::MAX), None, "nothing wanted, nothing to retry");
        assert!(retry.failed(47231, 1_000), "the first failure is announced");
        assert_eq!(retry.due(1_000 + LAN_RETRY_MS - 1), None);
        assert_eq!(retry.due(1_000 + LAN_RETRY_MS), Some(47231));
        assert!(!retry.failed(47231, 1_000 + LAN_RETRY_MS), "a failed retry stays silent");
        assert_eq!(retry.due(1_000 + LAN_RETRY_MS), None, "and backs off again");
        retry.cancel();
        assert_eq!(retry.due(u64::MAX), None, "lan_close or a successful open cancels the retry");
        assert!(retry.failed(47231, 0), "after a cancel a new failure is announced again");
    }

    #[test]
    fn tick_plan_arms_tick_once_and_kills_a_pending_wake() {
        let idle = Armed::default();
        assert_eq!(timer_ops(idle, TimerPlan::Tick, at(9, 0, 0)), vec![TimerOp::Arm(TimerId::Tick, TICK_INTERVAL_MS)]);
        let ticking = Armed { tick: true, ..idle };
        assert!(timer_ops(ticking, TimerPlan::Tick, at(9, 0, 0)).is_empty(), "a re-plan keeps the running cadence");
        let waking = Armed { wake: true, ..idle };
        assert_eq!(
            timer_ops(waking, TimerPlan::Tick, at(9, 0, 0)),
            vec![TimerOp::Arm(TimerId::Tick, TICK_INTERVAL_MS), TimerOp::Kill(TimerId::Wake)]
        );
    }

    #[test]
    fn wake_plan_kills_tick_and_arms_the_one_shot_capped_at_six_hours() {
        let ticking = Armed { tick: true, ..Armed::default() };
        assert_eq!(
            timer_ops(ticking, TimerPlan::WakeAt(at(18, 0, 0)), at(17, 30, 0)),
            vec![TimerOp::Kill(TimerId::Tick), TimerOp::Arm(TimerId::Wake, 30 * 60 * 1000)]
        );
        let tomorrow = LocalDateTime::new(Date::new(2026, 12, 15).expect("date"), TimeOfDay::hm(8, 0), 0);
        assert_eq!(timer_ops(Armed::default(), TimerPlan::WakeAt(tomorrow), at(17, 30, 0)), vec![TimerOp::Arm(TimerId::Wake, 6 * 3600 * 1000)]);
    }

    #[test]
    fn a_wake_in_the_past_still_waits_a_second() {
        assert_eq!(wake_delay_ms(at(9, 0, 30), at(9, 0, 0)), 1_000);
        assert_eq!(wake_delay_ms(at(9, 0, 0), at(9, 0, 0)), 1_000);
        assert_eq!(wake_delay_ms(at(9, 0, 0), at(9, 0, 5)), 5_000);
    }

    #[test]
    fn off_plan_kills_only_what_is_armed() {
        assert!(timer_ops(Armed::default(), TimerPlan::Off, at(9, 0, 0)).is_empty());
        let both = Armed { tick: true, wake: true, anim: true, lan: false };
        assert_eq!(timer_ops(both, TimerPlan::Off, at(9, 0, 0)), vec![TimerOp::Kill(TimerId::Tick), TimerOp::Kill(TimerId::Wake)]);
    }

    #[test]
    fn armed_flags_round_trip_per_timer() {
        let mut armed = Armed::default();
        for id in [TimerId::Tick, TimerId::Wake, TimerId::Anim, TimerId::Lan] {
            assert!(!armed.get(id));
            armed.set(id, true);
            assert!(armed.get(id));
        }
        armed.set(TimerId::Wake, false);
        assert_eq!(armed, Armed { tick: true, wake: false, anim: true, lan: true });
    }

    #[test]
    fn frame_dt_is_clamped_and_never_negative() {
        assert_eq!(frame_dt(1_000, 1_033), 0.033);
        assert_eq!(frame_dt(1_000, 9_000), FRAME_DT_MAX_S);
        assert_eq!(frame_dt(2_000, 1_000), 0.0);
    }

    #[test]
    fn memory_outcomes_decide_saving_and_the_balloon() {
        let (_, save, notice) = memory_from(LoadOutcome::Fresh(Memory::fresh()));
        assert!(save && notice.is_none());
        let (_, save, notice) = memory_from(LoadOutcome::Loaded(Memory::fresh()));
        assert!(save && notice.is_none());
        let corrupt = LoadOutcome::Corrupt { memory: Memory::fresh(), backup: PathBuf::from("memory.toml.bad"), error: "bad".into() };
        let (_, save, notice) = memory_from(corrupt);
        assert!(save, "the bad bytes are in .bad, so saving is safe");
        assert_eq!(notice, Some(MSG_MEMORY_CORRUPT));
        let locked = LoadOutcome::Unavailable { memory: Memory::fresh(), error: "locked".into() };
        let (_, save, notice) = memory_from(locked);
        assert!(!save, "the real file must survive the session");
        assert_eq!(notice, Some(MSG_MEMORY_UNAVAILABLE));
    }

    #[test]
    fn demo_reads_memory_without_moving_a_broken_file() {
        let dir = crate::paths::TempDir::new("app-demo-memory");
        let path = dir.0.join("memory.toml");
        std::fs::write(&path, "not = [valid").expect("write");
        assert_eq!(read_only_memory(&path), Memory::fresh());
        assert!(path.is_file() && !dir.0.join("memory.toml.bad").exists());
        assert_eq!(read_only_memory(&dir.0.join("missing.toml")), Memory::fresh());
    }

    #[test]
    fn demo_config_falls_back_to_defaults_without_creating_the_file() {
        let dir = crate::paths::TempDir::new("app-demo-config");
        let paths = Paths::in_dir(&dir.0);
        assert_eq!(load_config(Some(&paths), true), (Config::default(), None));
        assert!(!paths.config.exists());
        std::fs::write(&paths.config, "[schedule]\ninterval_minutes = 30\n").expect("write");
        assert_eq!(load_config(Some(&paths), true).0.schedule.interval_minutes, 30);
        assert_eq!(load_config(None, false), (Config::default(), None));
    }

    #[derive(Debug, PartialEq)]
    enum Op {
        Sound,
        Tray,
        Balloon(String),
        Save,
        Reschedule,
        Trim,
        OpenConfig,
        Reload,
        Autostart(bool),
        Menu(i32, i32),
        LanOpen(u16),
        LanClose,
        LanSend(String),
        LanDiag,
        PanelFocus(bool),
        SaveSettings(usize),
        UpdateCheck,
        UpdateInstall,
        Quit,
    }

    #[derive(Default)]
    struct Recorder(Vec<Op>);

    impl Shell for Recorder {
        fn play_sound(&mut self, _: SoundId) {
            self.0.push(Op::Sound);
        }
        fn update_tray(&mut self) {
            self.0.push(Op::Tray);
        }
        fn balloon(&mut self, _: &str, text: &str) {
            self.0.push(Op::Balloon(text.to_string()));
        }
        fn save_memory(&mut self) {
            self.0.push(Op::Save);
        }
        fn reschedule(&mut self) {
            self.0.push(Op::Reschedule);
        }
        fn trim_memory(&mut self) {
            self.0.push(Op::Trim);
        }
        fn defer_open_config(&mut self) {
            self.0.push(Op::OpenConfig);
        }
        fn reload_config(&mut self) {
            self.0.push(Op::Reload);
        }
        fn set_autostart(&mut self, on: bool) {
            self.0.push(Op::Autostart(on));
        }
        fn defer_tray_menu(&mut self, x: i32, y: i32) {
            self.0.push(Op::Menu(x, y));
        }
        fn lan_open(&mut self, port: u16) {
            self.0.push(Op::LanOpen(port));
        }
        fn lan_close(&mut self) {
            self.0.push(Op::LanClose);
        }
        fn lan_send(&mut self, line: &str) {
            self.0.push(Op::LanSend(line.to_string()));
        }
        fn defer_lan_diag(&mut self) {
            self.0.push(Op::LanDiag);
        }
        fn panel_focus(&mut self, on: bool) {
            self.0.push(Op::PanelFocus(on));
        }
        fn save_settings(&mut self, edits: Vec<(usize, SettingValue)>) {
            self.0.push(Op::SaveSettings(edits.len()));
        }
        fn update_check(&mut self) {
            self.0.push(Op::UpdateCheck);
        }
        fn update_install(&mut self) {
            self.0.push(Op::UpdateInstall);
        }
        fn quit(&mut self) {
            self.0.push(Op::Quit);
        }
    }

    fn every_effect() -> Vec<Effect> {
        vec![
            Effect::PlaySound(SoundId::Bloop),
            Effect::UpdateTray,
            Effect::Balloon { title: "Giọt".into(), text: "hi".into() },
            Effect::SaveMemory,
            Effect::Reschedule,
            Effect::TrimMemory,
            Effect::OpenConfigFile,
            Effect::ReloadConfig,
            Effect::SetAutostart(true),
            Effect::ShowTrayMenu { x: -200, y: 5 },
            Effect::LanOpen { port: 47231 },
            Effect::LanSend("GIOT|1".into()),
            Effect::LanClose,
            Effect::ShowLanDiag,
            Effect::PanelFocus(true),
            Effect::SaveSettings(vec![(0, SettingValue::Bool(true))]),
            Effect::UpdateCheck,
            Effect::UpdateInstall,
            Effect::Quit,
        ]
    }

    fn run_with(policy: Policy) -> Vec<Op> {
        let mut shell = Recorder::default();
        execute(every_effect(), policy, &mut shell);
        shell.0
    }

    const LIVE: Policy = Policy { demo: false, can_save: true, in_modal: false };

    #[test]
    fn a_normal_session_runs_every_effect_in_order() {
        assert_eq!(
            run_with(LIVE),
            vec![
                Op::Sound,
                Op::Tray,
                Op::Balloon("hi".into()),
                Op::Save,
                Op::Reschedule,
                Op::Trim,
                Op::OpenConfig,
                Op::Reload,
                Op::Autostart(true),
                Op::Menu(-200, 5),
                Op::LanOpen(47231),
                Op::LanSend("GIOT|1".into()),
                Op::LanClose,
                Op::LanDiag,
                Op::PanelFocus(true),
                Op::SaveSettings(1),
                Op::UpdateCheck,
                Op::UpdateInstall,
                Op::Quit,
            ]
        );
    }

    #[test]
    fn demo_never_saves_toggles_autostart_or_touches_the_network() {
        let ops = run_with(Policy { demo: true, ..LIVE });
        for banned in [Op::Save, Op::Autostart(true), Op::LanOpen(47231), Op::LanSend("GIOT|1".into()), Op::SaveSettings(1), Op::UpdateCheck, Op::UpdateInstall] {
            assert!(!ops.contains(&banned), "{banned:?} in demo");
        }
        assert!(ops.contains(&Op::Menu(-200, 5)) && ops.contains(&Op::Quit));
    }

    #[test]
    fn an_unavailable_memory_file_is_never_saved_over() {
        let ops = run_with(Policy { can_save: false, ..LIVE });
        assert!(!ops.contains(&Op::Save));
        assert_eq!(ops.len(), every_effect().len() - 1);
    }

    #[test]
    fn a_menu_asked_for_inside_a_modal_loop_is_dropped() {
        let ops = run_with(Policy { in_modal: true, ..LIVE });
        assert!(!ops.iter().any(|op| matches!(op, Op::Menu(..) | Op::LanDiag)));
        assert!(ops.contains(&Op::OpenConfig), "open-config is deferred, never dropped");
    }
}
