//! One layered window per visible thing: WS_POPUP with WS_EX_LAYERED | TOPMOST | TOOLWINDOW | NOACTIVATE, a 32-bpp
//! top-down DIB section, tiny-skia RGBA -> BGRA (`render::rgba_to_bgra`) each present, `UpdateLayeredWindow(ULW_ALPHA)`.
//! Alpha-0 pixels are click-through for free. Never takes focus: `SW_SHOWNOACTIVATE`, `WM_MOUSEACTIVATE` ->
//! `MA_NOACTIVATE` answered without touching app state.
//! Mouse: each message becomes `AppEvent::Mouse` with the position from `GetMessagePos` (`win::unpack_point`, exact for
//! that message even while the layer moves under the cursor) and `t_ms = win::mono_ms()`. Capture is owned here, not by
//! the core: the wndproc calls `SetCapture` on `WM_LBUTTONDOWN` and `ReleaseCapture` on `WM_LBUTTONUP` (a background
//! window without capture would lose a fast drag to the window underneath). `TrackMouseEvent(TME_LEAVE)` after the
//! first move. `WM_SETCURSOR` is left to `DefWindowProc`: the real cursor is never replaced.

use crate::event::AppEvent;
use crate::frame::{LayerId, MouseEvent, MouseKind};
use crate::panel::PanelKey;
use crate::geom::RectI;
use crate::render::rgba_to_bgra;
use crate::win::{hinstance, mono_ms, post_event, unpack_point, wide};
use std::cell::Cell;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    GetLastError, COLORREF, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, ValidateRect, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetMessagePos, GetWindowLongPtrW, RegisterClassExW,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, UpdateLayeredWindow, GWLP_USERDATA, HWND_TOPMOST,
    MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SW_HIDE,
    SW_SHOWNOACTIVATE, ULW_ALPHA, WM_CAPTURECHANGED, WM_CHAR, WM_ERASEBKGND, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONDOWN, WM_RBUTTONUP, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;

/// One notch of a `WM_MOUSEWHEEL` delta.
const WHEEL_DELTA: i32 = 120;

pub const LAYER_CLASS: &str = "GiotLayer";

/// DIB sizes are rounded up to this many px and only grow while the layer is shown, so a layer rect that changes
/// every frame (particles, squash) does not reallocate GDI objects every frame.
pub const DIB_QUANTUM_PX: i32 = 64;

/// Declared in windows-rs under `Win32_UI_Controls`, a feature this crate does not enable.
const WM_MOUSELEAVE: u32 = 0x02A3;

/// GWLP_USERDATA layout: low byte = `LayerId::z() + 1` (0 until `create` stores it), this bit = TME_LEAVE armed.
const TRACKING_BIT: isize = 0x100;
/// This bit = the window may take focus and forwards keys (the panel).
const FOCUS_BIT: isize = 0x200;

pub struct LayerWindow {
    hwnd: HWND,
    id: LayerId,
    dib: Option<Dib>,
    shown: bool,
    focusable: bool,
}

impl LayerWindow {
    /// Hidden until the first `present`. The `LayerId` is stored in GWLP_USERDATA for the wndproc. The panel's window is the only focusable one.
    pub fn create(id: LayerId) -> Result<LayerWindow, String> {
        LayerWindow::create_with(id, id == LayerId::Panel)
    }

    /// The docked handle: a never-focused window that reports its mouse as `LayerId::Panel` events (the panel is not open while it shows).
    pub fn create_handle() -> Result<LayerWindow, String> {
        LayerWindow::create_with(LayerId::Panel, false)
    }

    fn create_with(id: LayerId, focusable: bool) -> Result<LayerWindow, String> {
        let class = wide(LAYER_CLASS);
        let instance = hinstance();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(layer_wndproc),
            hInstance: instance,
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        if unsafe { RegisterClassExW(&wc) } == 0 {
            let err = unsafe { GetLastError() };
            if err != ERROR_CLASS_ALREADY_EXISTS {
                return Err(format!("RegisterClassExW({LAYER_CLASS}) failed: error {}", err.0));
            }
        }
        let hwnd = unsafe {
            CreateWindowExW(
                if focusable { WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW } else { WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE },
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
        .map_err(|e| format!("CreateWindowExW({LAYER_CLASS}, {id:?}) failed: {e}"))?;
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, pack_userdata(id, false, focusable)) };
        Ok(LayerWindow { hwnd, id, dib: None, shown: false, focusable })
    }

    /// Gives the window the foreground (the user just opened it); a refusal by the system only means the first click must activate it.
    pub fn take_focus(&self) {
        if self.focusable && self.shown {
            let _ = unsafe { SetForegroundWindow(self.hwnd) };
            let _ = unsafe { SetFocus(Some(self.hwnd)) };
        }
    }

    pub fn id(&self) -> LayerId {
        self.id
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// `rgba` = premultiplied RGBA rows, tightly packed, exactly `rect.width() * rect.height() * 4` bytes. Copied row
    /// by row into the grow-only DIB (stride = allocated width), then `UpdateLayeredWindow` with `pptDst` = rect origin,
    /// `psize` = rect size, `pptSrc` = (0, 0); shown with `SW_SHOWNOACTIVATE` if hidden. Returns true when the layer
    /// was hidden before this call (the caller then re-stacks, § Layer lifecycle).
    pub fn present(&mut self, rect: RectI, rgba: &[u8]) -> Result<bool, String> {
        let (w, h) = (rect.width(), rect.height());
        if w <= 0 || h <= 0 {
            return Err(format!("{:?} layer rect is empty: {w}x{h}", self.id));
        }
        let row_bytes = w as usize * 4;
        if row_bytes.checked_mul(h as usize) != Some(rgba.len()) {
            return Err(format!("{:?} layer buffer has {} bytes for a {w}x{h} rect", self.id, rgba.len()));
        }
        let dib = match self.dib.take() {
            Some(dib) if dib.width >= w && dib.height >= h => dib,
            old => {
                let extent = grown_extent(old.as_ref().map(|d| (d.width, d.height)), (w, h));
                drop(old);
                Dib::new(extent)?
            }
        };
        let dib = self.dib.insert(dib);
        let stride = dib.width as usize * 4;
        copy_rows_bgra(rgba, row_bytes, dib.pixels(), stride);

        let dst = POINT { x: rect.left, y: rect.top };
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&dst),
                Some(&size),
                Some(dib.dc),
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
        .map_err(|e| format!("UpdateLayeredWindow({:?}) failed: {e}", self.id))?;

        if self.shown {
            return Ok(false);
        }
        let _ = unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
        self.shown = true;
        Ok(true)
    }

    /// `SW_HIDE`, `ReleaseCapture` if this layer holds the capture, frees the DIB.
    pub fn hide(&mut self) {
        if self.shown {
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.shown = false;
        }
        self.release_capture();
        // A hidden window may never see its WM_MOUSELEAVE, so the next show must re-arm tracking.
        unsafe { SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, pack_userdata(self.id, false, self.focusable)) };
        self.dib = None;
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    /// `SetWindowPos(HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER)`. The shell
    /// calls it for every visible layer in ascending `LayerId::z()` whenever a layer went from hidden to shown.
    pub fn bring_to_top(&self) {
        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )
        };
    }

    fn release_capture(&self) {
        if unsafe { GetCapture() } == self.hwnd {
            let _ = unsafe { ReleaseCapture() };
        }
    }
}

impl Drop for LayerWindow {
    fn drop(&mut self) {
        self.release_capture();
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Pure: `WM_MOUSEMOVE`, `WM_LBUTTONDOWN`/`UP`, `WM_RBUTTONDOWN`/`UP`, `WM_MOUSELEAVE`, `WM_CAPTURECHANGED` -> kind;
/// anything else `None`.
pub fn mouse_kind(msg: u32) -> Option<MouseKind> {
    Some(match msg {
        WM_MOUSEMOVE => MouseKind::Move,
        WM_LBUTTONDOWN => MouseKind::LeftDown,
        WM_LBUTTONUP => MouseKind::LeftUp,
        WM_RBUTTONDOWN => MouseKind::RightDown,
        WM_RBUTTONUP => MouseKind::RightUp,
        WM_MOUSELEAVE => MouseKind::Leave,
        WM_CAPTURECHANGED => MouseKind::CaptureLost,
        _ => return None,
    })
}

fn pack_userdata(id: LayerId, tracking: bool, focusable: bool) -> isize {
    (id.z() as isize + 1) | if tracking { TRACKING_BIT } else { 0 } | if focusable { FOCUS_BIT } else { 0 }
}

fn unpack_userdata(value: isize) -> Option<(LayerId, bool, bool)> {
    let index = usize::try_from(value & 0xFF).ok()?.checked_sub(1)?;
    Some((*LayerId::ALL.get(index)?, value & TRACKING_BIT != 0, value & FOCUS_BIT != 0))
}

/// `WM_KEYDOWN` of a navigation or editing key, or the character of a `WM_CHAR` (a UTF-16 surrogate pair arrives as two messages: `high` keeps the first half); every other message `None`.
pub fn key_from_message(msg: u32, wparam: usize, high: &Cell<u16>) -> Option<PanelKey> {
    const VK_BACK: usize = 0x08;
    const VK_TAB: usize = 0x09;
    const VK_RETURN: usize = 0x0D;
    const VK_ESCAPE: usize = 0x1B;
    const VK_END: usize = 0x23;
    const VK_HOME: usize = 0x24;
    const VK_LEFT: usize = 0x25;
    const VK_RIGHT: usize = 0x27;
    const VK_DELETE: usize = 0x2E;
    match msg {
        WM_KEYDOWN => Some(match wparam {
            VK_BACK => PanelKey::Backspace,
            VK_TAB => PanelKey::Tab,
            VK_RETURN => PanelKey::Enter,
            VK_ESCAPE => PanelKey::Esc,
            VK_END => PanelKey::End,
            VK_HOME => PanelKey::Home,
            VK_LEFT => PanelKey::Left,
            VK_RIGHT => PanelKey::Right,
            VK_DELETE => PanelKey::Delete,
            _ => return None,
        }),
        WM_CHAR => {
            let unit = u16::try_from(wparam).ok()?;
            let ch = match unit {
                0xD800..=0xDBFF => {
                    high.set(unit);
                    return None;
                }
                0xDC00..=0xDFFF => char::decode_utf16([high.replace(0), unit]).next()?.ok()?,
                _ => char::from_u32(u32::from(unit))?,
            };
            (!ch.is_control()).then_some(PanelKey::Char(ch))
        }
        _ => None,
    }
}

fn round_up_to_quantum(px: i32) -> i32 {
    px.saturating_add(DIB_QUANTUM_PX - 1) / DIB_QUANTUM_PX * DIB_QUANTUM_PX
}

/// Size to allocate when `need` does not fit the current DIB: quantized, and never smaller than what is allocated.
fn grown_extent(have: Option<(i32, i32)>, need: (i32, i32)) -> (i32, i32) {
    let (w, h) = have.unwrap_or((0, 0));
    (w.max(round_up_to_quantum(need.0)), h.max(round_up_to_quantum(need.1)))
}

/// Tightly packed RGBA rows into the BGRA rows of a wider surface; columns and rows past the source stay untouched.
fn copy_rows_bgra(src: &[u8], row_bytes: usize, dst: &mut [u8], dst_stride: usize) {
    for (s, d) in src.chunks_exact(row_bytes).zip(dst.chunks_exact_mut(dst_stride)) {
        rgba_to_bgra(s, d);
    }
}

/// A 32-bpp top-down DIB section selected into its own memory DC.
struct Dib {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Dib {
    fn new((width, height): (i32, i32)) -> Result<Dib, String> {
        let dc = unsafe { CreateCompatibleDC(None) };
        if dc.is_invalid() {
            return Err("CreateCompatibleDC failed".to_string());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = match unsafe { CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) } {
            Ok(bitmap) => bitmap,
            Err(e) => {
                let _ = unsafe { DeleteDC(dc) };
                return Err(format!("CreateDIBSection({width}x{height}) failed: {e}"));
            }
        };
        let previous = unsafe { SelectObject(dc, bitmap.into()) };
        Ok(Dib { dc, bitmap, previous, bits: bits.cast(), width, height })
    }

    fn pixels(&mut self) -> &mut [u8] {
        // The section stays mapped until `bitmap` is deleted in drop; `&mut self` makes this the only view.
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.width as usize * self.height as usize * 4) }
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

fn post_mouse(layer: LayerId, kind: MouseKind) {
    let pos = unpack_point(unsafe { GetMessagePos() });
    post_event(AppEvent::Mouse(MouseEvent { layer, kind, pos, t_ms: mono_ms() }));
}

/// Arms one WM_MOUSELEAVE; true when the system accepted it.
fn track_leave(hwnd: HWND) -> bool {
    let mut tme = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    unsafe { TrackMouseEvent(&mut tme) }.is_ok()
}

thread_local! {
    /// Wheel delta not yet worth a whole notch (a high-resolution wheel reports fractions).
    static WHEEL_REMAINDER: Cell<i32> = const { Cell::new(0) };
    /// First half of a surrogate pair typed into the panel.
    static HIGH_SURROGATE: Cell<u16> = const { Cell::new(0) };
}

unsafe extern "system" fn layer_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let stored = unpack_userdata(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
    let focusable = stored.is_some_and(|(_, _, focus)| focus);
    match msg {
        WM_MOUSEACTIVATE if focusable => {}
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_KEYDOWN | WM_CHAR if focusable => {
            if let Some(key) = HIGH_SURROGATE.with(|high| key_from_message(msg, wparam.0, high)) {
                post_event(AppEvent::Key(key));
            }
            return LRESULT(0);
        }
        WM_KILLFOCUS if focusable => {
            post_event(AppEvent::PanelFocusLost);
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let _ = ValidateRect(Some(hwnd), None);
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            if let Some((layer, ..)) = stored {
                let (remainder, notches) = accumulate_wheel(WHEEL_REMAINDER.with(Cell::get), wparam.0);
                WHEEL_REMAINDER.with(|r| r.set(remainder));
                if let Some(n) = notches {
                    post_mouse(layer, MouseKind::Wheel(n));
                }
            }
            return LRESULT(0);
        }
        _ => {}
    }
    let Some(kind) = mouse_kind(msg) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    let Some((layer, tracking, focus)) = stored else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match kind {
        MouseKind::LeftDown => {
            SetCapture(hwnd);
            post_mouse(layer, kind);
        }
        // Posted before releasing, so the CaptureLost that ReleaseCapture sends back follows the LeftUp.
        MouseKind::LeftUp => {
            post_mouse(layer, kind);
            if GetCapture() == hwnd {
                let _ = ReleaseCapture();
            }
        }
        MouseKind::Move => {
            if !tracking && track_leave(hwnd) {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, pack_userdata(layer, true, focus));
            }
            post_mouse(layer, kind);
        }
        MouseKind::Leave => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, pack_userdata(layer, false, focus));
            post_mouse(layer, kind);
        }
        MouseKind::RightDown | MouseKind::RightUp | MouseKind::CaptureLost => post_mouse(layer, kind),
        // `mouse_kind` never returns it: the wheel carries its delta in `wparam` (`accumulate_wheel`), handled before this match.
        MouseKind::Wheel(_) => {}
    }
    LRESULT(0)
}

/// Adds the `HIWORD` delta of a `WM_MOUSEWHEEL` `wparam` to `remainder` and splits off whole notches (`WHEEL_DELTA` = 120 each):
/// the new remainder and the signed notches, `None` while less than one notch has piled up.
pub fn accumulate_wheel(remainder: i32, wparam: usize) -> (i32, Option<i16>) {
    let delta = i32::from(((wparam >> 16) & 0xFFFF) as u16 as i16);
    let total = remainder + delta;
    let notches = total / WHEEL_DELTA;
    (total % WHEEL_DELTA, i16::try_from(notches).ok().filter(|n| *n != 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::set_dispatcher;
    use std::cell::RefCell;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsWindowVisible, SendMessageW, WM_LBUTTONDBLCLK, WM_MOUSEWHEEL, WM_NCHITTEST, WM_SETCURSOR,
    };

    #[test]
    fn wheel_delta_piles_up_into_signed_notches() {
        assert_eq!(accumulate_wheel(0, 120usize << 16), (0, Some(1)));
        assert_eq!(accumulate_wheel(0, 0xFF88usize << 16), (-120 + 120, Some(-1)));
        let (rest, none) = accumulate_wheel(0, 60usize << 16);
        assert_eq!((rest, none), (60, None));
        assert_eq!(accumulate_wheel(rest, 60usize << 16), (0, Some(1)), "two half notches make one");
    }

    #[test]
    fn mouse_kind_maps_exactly_the_overlay_messages() {
        assert_eq!(mouse_kind(WM_MOUSEMOVE), Some(MouseKind::Move));
        assert_eq!(mouse_kind(WM_LBUTTONDOWN), Some(MouseKind::LeftDown));
        assert_eq!(mouse_kind(WM_LBUTTONUP), Some(MouseKind::LeftUp));
        assert_eq!(mouse_kind(WM_RBUTTONDOWN), Some(MouseKind::RightDown));
        assert_eq!(mouse_kind(WM_RBUTTONUP), Some(MouseKind::RightUp));
        assert_eq!(mouse_kind(0x02A3), Some(MouseKind::Leave));
        assert_eq!(mouse_kind(WM_CAPTURECHANGED), Some(MouseKind::CaptureLost));
        for other in [WM_LBUTTONDBLCLK, WM_MOUSEWHEEL, WM_NCHITTEST, WM_SETCURSOR, WM_MOUSEACTIVATE, WM_PAINT] {
            assert_eq!(mouse_kind(other), None, "message {other:#x}");
        }
    }

    #[test]
    fn userdata_round_trips_every_layer_and_rejects_unset_values() {
        for id in LayerId::ALL {
            for (tracking, focusable) in [(false, false), (true, false), (false, true), (true, true)] {
                assert_eq!(unpack_userdata(pack_userdata(id, tracking, focusable)), Some((id, tracking, focusable)));
            }
        }
        assert_eq!(unpack_userdata(0), None);
        assert_eq!(unpack_userdata(TRACKING_BIT), None);
        assert_eq!(unpack_userdata(FOCUS_BIT), None);
        assert_eq!(unpack_userdata(LayerId::ALL.len() as isize + 1), None);
    }

    #[test]
    fn only_the_panel_window_may_take_focus() {
        let panel = LayerWindow::create(LayerId::Panel).expect("panel window");
        let handle = LayerWindow::create_handle().expect("handle window");
        let giot = LayerWindow::create(LayerId::Giot).expect("giot window");
        let focus_of = |w: &LayerWindow| unpack_userdata(unsafe { GetWindowLongPtrW(w.hwnd(), GWLP_USERDATA) }).map(|(_, _, focus)| focus);
        assert_eq!((focus_of(&panel), focus_of(&handle), focus_of(&giot)), (Some(true), Some(false), Some(false)));
    }

    #[test]
    fn keys_map_to_the_panel_keys_and_surrogate_pairs_join() {
        let high = Cell::new(0);
        assert_eq!(key_from_message(WM_KEYDOWN, 0x1B, &high), Some(PanelKey::Esc));
        assert_eq!(key_from_message(WM_KEYDOWN, 0x25, &high), Some(PanelKey::Left));
        assert_eq!(key_from_message(WM_KEYDOWN, 0x41, &high), None, "letters arrive as WM_CHAR");
        assert_eq!(key_from_message(WM_CHAR, 'ế' as usize, &high), Some(PanelKey::Char('ế')));
        assert_eq!(key_from_message(WM_CHAR, 0x08, &high), None, "control characters are keys, not text");
        let mut units = [0u16; 2];
        '💧'.encode_utf16(&mut units);
        assert_eq!(key_from_message(WM_CHAR, usize::from(units[0]), &high), None);
        assert_eq!(key_from_message(WM_CHAR, usize::from(units[1]), &high), Some(PanelKey::Char('💧')));
        assert_eq!(key_from_message(WM_PAINT, 0, &high), None);
    }

    #[test]
    fn dib_extent_is_quantized_and_only_grows() {
        assert_eq!(grown_extent(None, (1, 1)), (64, 64));
        assert_eq!(grown_extent(None, (64, 65)), (64, 128));
        assert_eq!(grown_extent(Some((64, 64)), (65, 10)), (128, 64));
        assert_eq!(grown_extent(Some((128, 64)), (100, 70)), (128, 128));
        assert_eq!(grown_extent(Some((256, 192)), (10, 200)), (256, 256));
    }

    #[test]
    fn rows_land_at_the_dib_stride_with_red_and_blue_swapped() {
        let src = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let mut dst = [0xAAu8; 3 * 4 * 3];
        copy_rows_bgra(&src, 8, &mut dst, 12);
        assert_eq!(&dst[0..8], &[3, 2, 1, 4, 7, 6, 5, 8]);
        assert_eq!(&dst[8..12], &[0xAA; 4], "padding column untouched");
        assert_eq!(&dst[12..20], &[11, 10, 9, 12, 15, 14, 13, 16]);
        assert_eq!(&dst[24..36], &[0xAA; 12], "rows past the source untouched");
    }

    thread_local! {
        static SEEN: RefCell<Vec<MouseKind>> = const { RefCell::new(Vec::new()) };
    }

    /// Records only Giọt-layer events; a panic here would abort, since it runs inside the wndproc.
    fn record(ev: AppEvent) {
        if let AppEvent::Mouse(MouseEvent { layer: LayerId::Giot, kind, .. }) = ev {
            SEEN.with(|s| s.borrow_mut().push(kind));
        }
    }

    /// Far outside every monitor and fully transparent, so nothing ever shows on screen.
    fn offscreen(w: i32, h: i32) -> RectI {
        RectI::new(-30_000, -30_000, -30_000 + w, -30_000 + h)
    }

    #[test]
    fn present_shows_once_grows_the_dib_and_hide_frees_it() {
        let mut layer = LayerWindow::create(LayerId::Bubble).expect("layer window");
        let stored = unpack_userdata(unsafe { GetWindowLongPtrW(layer.hwnd(), GWLP_USERDATA) });
        assert_eq!(stored, Some((LayerId::Bubble, false, false)));
        assert!(!layer.is_shown());

        let small = vec![0u8; 10 * 10 * 4];
        assert_eq!(layer.present(offscreen(10, 10), &small), Ok(true));
        assert_eq!(layer.present(offscreen(10, 10), &small), Ok(false));
        assert!(layer.is_shown());
        assert!(unsafe { IsWindowVisible(layer.hwnd()) }.as_bool());
        assert_eq!(layer.dib.as_ref().map(|d| (d.width, d.height)), Some((64, 64)));

        let wide_buf = vec![0u8; 70 * 10 * 4];
        assert_eq!(layer.present(offscreen(70, 10), &wide_buf), Ok(false));
        assert_eq!(layer.dib.as_ref().map(|d| (d.width, d.height)), Some((128, 64)));
        assert_eq!(layer.present(offscreen(10, 10), &small), Ok(false));
        assert_eq!(layer.dib.as_ref().map(|d| (d.width, d.height)), Some((128, 64)), "never shrinks while shown");

        assert!(layer.present(offscreen(10, 10), &small[4..]).is_err());
        assert!(layer.present(offscreen(0, 10), &[]).is_err());

        layer.hide();
        assert!(!layer.is_shown());
        assert!(!unsafe { IsWindowVisible(layer.hwnd()) }.as_bool());
        assert!(layer.dib.is_none());
        assert_eq!(layer.present(offscreen(10, 10), &small), Ok(true), "hidden -> shown again");
    }

    #[test]
    fn wndproc_answers_synchronously_and_orders_capture_events() {
        // A fresh thread: the dispatcher is thread-local and libtest may reuse the main thread.
        std::thread::spawn(|| {
            set_dispatcher(record);
            let mut layer = LayerWindow::create(LayerId::Giot).expect("layer window");
            let hwnd = layer.hwnd();
            let send = |msg: u32| unsafe { SendMessageW(hwnd, msg, None, None) };

            assert_eq!(send(WM_MOUSEACTIVATE), LRESULT(MA_NOACTIVATE as isize));
            assert_eq!(send(WM_ERASEBKGND), LRESULT(1));
            assert!(SEEN.with(|s| s.borrow().is_empty()), "synchronous answers post nothing");

            send(WM_LBUTTONDOWN);
            assert_eq!(unsafe { GetCapture() }, hwnd, "left press captures the mouse");
            send(WM_LBUTTONUP);
            assert_ne!(unsafe { GetCapture() }, hwnd, "left release frees it");
            assert_eq!(
                SEEN.with(|s| s.borrow().clone()),
                vec![MouseKind::LeftDown, MouseKind::LeftUp, MouseKind::CaptureLost]
            );

            send(WM_LBUTTONDOWN);
            layer.hide();
            assert_ne!(unsafe { GetCapture() }, hwnd, "hide releases the capture");
            assert_eq!(SEEN.with(|s| s.borrow().last().copied()), Some(MouseKind::CaptureLost));
        })
        .join()
        .expect("layer thread");
    }
}
