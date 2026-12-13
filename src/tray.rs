//! System tray: `Shell_NotifyIconW` with `NOTIFYICON_VERSION_4`, icon from `render::tray_icon` via `CreateIconIndirect`,
//! tooltip, balloon (`NIF_INFO`), re-add on TaskbarCreated, and the context menu (`SetForegroundWindow` before
//! `TrackPopupMenu(TPM_RETURNCMD)`, `PostMessageW(WM_NULL)` after). Menu model and tooltip text are pure.
//! Shell_NotifyIconW rules:
//! - every `NIM_ADD`, and every `NIM_MODIFY` that sets the tip, uses `NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP` (under version 4 the standard tooltip appears only with `NIF_SHOWTIP`);
//! - every successful `NIM_ADD` (in `add` and in `readd`) is followed by `NIM_SETVERSION` with `NOTIFYICON_VERSION_4`;
//! - balloons set `NIF_INFO` only, `NIIF_INFO | NIIF_NOSOUND`, title/text truncated on a char boundary to 63/255 UTF-16 units (`szInfoTitle` 64, `szInfo` 256 with the NUL); the tip to 127 units.
//!
//! `decode_callback` maps the raw callback message to a `TrayEvent`.

use crate::emotion::Mood;
use crate::event::{MenuCmd, TrayEvent};
use crate::render::tray_icon;
use crate::time::TimeOfDay;
use crate::win::sysinfo;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::ffi::c_void;
use tiny_skia::Pixmap;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, TRUE, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIIF_NOSOUND, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NINF_KEY,
    NIN_BALLOONUSERCLICK, NIN_SELECT, NOTIFYICONDATAW, NOTIFYICONDATAW_0, NOTIFYICON_VERSION_4, NOTIFY_ICON_MESSAGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetSystemMetrics, PostMessageW, SetForegroundWindow, TrackPopupMenu, HICON, HMENU, ICONINFO,
    MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, SM_MENUDROPALIGNMENT, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTALIGN, TPM_RIGHTBUTTON,
    WM_CONTEXTMENU, WM_NULL,
};

/// What the tray shows; built by the core.
#[derive(Clone, Debug, PartialEq)]
pub struct TrayView {
    /// cups / goal, 0..=1.
    pub fill: f32,
    /// Outside work hours (draw the "z").
    pub sleeping: bool,
    pub tooltip: String,
}

/// Inputs for the context menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuState {
    pub autostart: bool,
    /// `[garden] enabled`; off drops "Vườn của Giọt".
    pub garden: bool,
    /// Told chapters (id, title) for "Kể chuyện lại ▸"; empty = item disabled.
    pub chapters: Vec<(u8, String)>,
    /// `Some` only while LAN is on: (nickname, cups) sorted by name.
    pub room: Option<Vec<(String, u32)>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuItem {
    Command { cmd: MenuCmd, label: String, checked: bool },
    Submenu { label: String, items: Vec<MenuItem> },
    /// Grayed informational row (room member).
    Info(String),
    Separator,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuModel {
    pub items: Vec<MenuItem>,
}

/// Order: Uống rồi! (+1), Vườn của Giọt, Kể chuyện lại ▸, Cả phòng hôm nay ▸ (LAN only), Tạm dừng 1 giờ,
/// Tạm dừng hết hôm nay, Khởi động cùng Windows (checked), Mở file cấu hình, Tải lại cấu hình, Thoát.
pub fn build_menu(state: &MenuState) -> MenuModel {
    let command = |cmd: MenuCmd, label: &str| MenuItem::Command { cmd, label: label.to_owned(), checked: false };
    let mut items = vec![command(MenuCmd::Drink, "Uống rồi! (+1)")];
    items.extend(state.garden.then(|| command(MenuCmd::Garden, "Vườn của Giọt")));
    items.extend([
        MenuItem::Submenu { label: "Kể chuyện lại".to_owned(), items: state.chapters.iter().map(|(id, title)| command(MenuCmd::Retell(*id), title)).collect() },
    ]);
    if let Some(room) = &state.room {
        let rows = if room.is_empty() {
            vec![MenuItem::Info("Chưa thấy ai trong phòng".to_owned())]
        } else {
            room.iter().map(|(nick, cups)| MenuItem::Info(format!("{nick}: {cups} ly"))).collect()
        };
        items.push(MenuItem::Submenu { label: "Cả phòng hôm nay".to_owned(), items: rows });
    }
    items.extend([
        MenuItem::Separator,
        command(MenuCmd::Pause1h, "Tạm dừng 1 giờ"),
        command(MenuCmd::PauseToday, "Tạm dừng hết hôm nay"),
        MenuItem::Separator,
        MenuItem::Command { cmd: MenuCmd::ToggleAutostart, label: "Khởi động cùng Windows".to_owned(), checked: state.autostart },
        command(MenuCmd::OpenConfig, "Mở file cấu hình"),
        command(MenuCmd::ReloadConfig, "Tải lại cấu hình"),
        MenuItem::Separator,
        command(MenuCmd::Quit, "Thoát"),
    ]);
    MenuModel { items }
}

/// `szTip` holds 128 UTF-16 units including the NUL.
const TIP_MAX_UNITS: usize = 127;

fn mood_word(mood: Mood) -> &'static str {
    match mood {
        Mood::Happy => "vui",
        Mood::Neutral => "thong thả",
        Mood::Sad => "buồn",
        Mood::Sulky => "dỗi",
        Mood::Sleepy => "buồn ngủ",
        Mood::Dry => "khát nước",
    }
}

/// "Giọt đang vui — Hôm nay: 5/8 ly — nhắc lúc 14:35", truncated to fit `szTip` (127 UTF-16 units).
pub fn tooltip(mood: Mood, cups: u32, goal: u32, next: Option<TimeOfDay>, paused: bool) -> String {
    let mut tip = format!("Giọt đang {} — Hôm nay: {cups}/{goal} ly", mood_word(mood));
    if paused {
        tip.push_str(" — đang tạm dừng");
    } else if let Some(at) = next {
        tip.push_str(&format!(" — nhắc lúc {at}"));
    }
    let fitted = truncate_utf16(&tip, TIP_MAX_UNITS).len();
    tip.truncate(fitted);
    tip
}

/// Longest prefix of `s` that ends on a char boundary and encodes to at most `max_units` UTF-16 units.
fn truncate_utf16(s: &str, max_units: usize) -> &str {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        units += c.len_utf16();
        if units > max_units {
            return &s[..i];
        }
    }
    s
}

/// Copies `s` into a fixed NUL-terminated `NOTIFYICONDATAW` buffer, truncated on a char boundary to `dst.len() - 1` units.
fn fill_wide(dst: &mut [u16], s: &str) {
    let Some(max_units) = dst.len().checked_sub(1) else { return };
    let mut written = 0;
    for (slot, unit) in dst.iter_mut().zip(truncate_utf16(s, max_units).encode_utf16()) {
        *slot = unit;
        written += 1;
    }
    dst[written..].fill(0);
}

/// Premultiplied RGBA (tiny-skia) -> straight-alpha BGRA plus a WORD-aligned 1-bpp AND mask (bit set = transparent); icons take straight alpha because Windows premultiplies a 32-bpp icon itself.
fn icon_bits(rgba: &[u8], width: usize, height: usize) -> Option<(Vec<u8>, Vec<u8>)> {
    if width == 0 || height == 0 || rgba.len() != width.checked_mul(height)?.checked_mul(4)? {
        return None;
    }
    let mask_stride = width.div_ceil(16) * 2;
    let mut color = Vec::with_capacity(rgba.len());
    let mut mask = vec![0u8; mask_stride * height];
    for (i, px) in rgba.chunks_exact(4).enumerate() {
        let alpha = px[3];
        let straight = |c: u8| if alpha == 0 { 0 } else { ((u32::from(c) * 255 + u32::from(alpha) / 2) / u32::from(alpha)).min(255) as u8 };
        color.extend_from_slice(&[straight(px[2]), straight(px[1]), straight(px[0]), alpha]);
        if alpha == 0 {
            let (x, y) = (i % width, i / width);
            mask[y * mask_stride + x / 8] |= 0x80 >> (x % 8);
        }
    }
    Some((color, mask))
}

/// GDI bitmap deleted on drop; `CreateIconIndirect` copies both bitmaps, so they never outlive icon creation.
struct GdiBitmap(HBITMAP);

impl Drop for GdiBitmap {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            let _ = unsafe { DeleteObject(self.0.into()) };
        }
    }
}

fn create_icon(view: &TrayView) -> Option<HICON> {
    icon_from_pixmap(&tray_icon::draw(sysinfo::small_icon_size(), view.fill, view.sleeping))
}

fn icon_from_pixmap(art: &Pixmap) -> Option<HICON> {
    let (color, mask) = icon_bits(art.data(), art.width() as usize, art.height() as usize)?;
    let (width, height) = (i32::try_from(art.width()).ok()?, i32::try_from(art.height()).ok()?);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let color_bitmap = GdiBitmap(unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?);
    if bits.is_null() {
        return None;
    }
    // The DIB holds width * height * 4 bytes (32-bpp rows need no padding), exactly `color.len()`.
    unsafe { std::ptr::copy_nonoverlapping(color.as_ptr(), bits.cast::<u8>(), color.len()) };
    let mask_bitmap = GdiBitmap(unsafe { CreateBitmap(width, height, 1, 1, Some(mask.as_ptr().cast())) });
    if mask_bitmap.0.is_invalid() {
        return None;
    }
    let icon = ICONINFO { fIcon: TRUE, xHotspot: 0, yHotspot: 0, hbmMask: mask_bitmap.0, hbmColor: color_bitmap.0 };
    unsafe { CreateIconIndirect(&icon) }.ok()
}

fn destroy_icon(icon: HICON) {
    let _ = unsafe { DestroyIcon(icon) };
}

fn notify(message: NOTIFY_ICON_MESSAGE, data: &NOTIFYICONDATAW) -> bool {
    unsafe { Shell_NotifyIconW(message, data) }.as_bool()
}

const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

/// Decodes a `TRAY_CALLBACK` message under NOTIFYICON_VERSION_4: event in LOWORD(lparam) (HIWORD = icon id, ignored),
/// anchor x/y as signed 16-bit halves of wparam. Version 4 still delivers the raw mouse messages next to the
/// notifications, so exactly these map and everything else (`WM_LBUTTONUP`, `WM_RBUTTONUP`, `WM_MOUSEMOVE`,
/// `NIN_POPUPOPEN`, ...) is `None`:
/// `NIN_SELECT`, `NIN_KEYSELECT` -> `LeftClick`; `WM_CONTEXTMENU` -> `RightClick { x, y }`; `NIN_BALLOONUSERCLICK` ->
/// `BalloonClick`.
pub fn decode_callback(wparam: usize, lparam: isize) -> Option<TrayEvent> {
    match (lparam as usize & 0xFFFF) as u32 {
        NIN_SELECT | NIN_KEYSELECT => Some(TrayEvent::LeftClick),
        WM_CONTEXTMENU => {
            let p = crate::win::unpack_point(wparam as u32);
            Some(TrayEvent::RightClick { x: p.x as i32, y: p.y as i32 })
        }
        NIN_BALLOONUSERCLICK => Some(TrayEvent::BalloonClick),
        _ => None,
    }
}

const TRAY_ICON_ID: u32 = 1;

/// Startup can report three problems before the icon exists (demo usage, config, memory); all of them must survive.
const PENDING_BALLOONS_MAX: usize = 3;

/// Balloons waiting for the icon, oldest first; past `PENDING_BALLOONS_MAX` the oldest is dropped.
#[derive(Debug, Default)]
struct BalloonQueue(VecDeque<(String, String)>);

impl BalloonQueue {
    fn push(&mut self, title: &str, text: &str) {
        if self.0.len() == PENDING_BALLOONS_MAX {
            self.0.pop_front();
        }
        self.0.push_back((title.to_owned(), text.to_owned()));
    }

    /// Shows the queue in order; the first balloon `show` rejects stays queued with everything after it. True when empty.
    fn flush(&mut self, mut show: impl FnMut(&str, &str) -> bool) -> bool {
        while let Some((title, text)) = self.0.front() {
            if !show(title, text) {
                return false;
            }
            self.0.pop_front();
        }
        true
    }
}

fn balloon_data(mut data: NOTIFYICONDATAW, title: &str, text: &str) -> NOTIFYICONDATAW {
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
    fill_wide(&mut data.szInfoTitle, title);
    fill_wide(&mut data.szInfo, text);
    data
}

/// Construction never fails: `NIM_ADD` routinely fails at logon when the Run key starts Giọt before the taskbar
/// exists, and a value must survive to retry. The shell retries `add` on TaskbarCreated, on every Tick and every Wake
/// while `!is_added()`.
pub struct Tray {
    hwnd: HWND,
    callback_msg: u32,
    added: bool,
    /// The one HICON alive; replaced only after the shell call that switched to its successor.
    icon: Option<HICON>,
    /// Balloons requested while the icon was missing (startup reports at logon), shown in order by the next successful add.
    pending_balloons: BalloonQueue,
}

impl Tray {
    pub fn new(hwnd: HWND, callback_msg: u32) -> Tray {
        Tray { hwnd, callback_msg, added: false, icon: None, pending_balloons: BalloonQueue::default() }
    }

    pub fn is_added(&self) -> bool {
        self.added
    }

    /// `NIM_ADD` + `NIM_SETVERSION`; true when the icon is now in the tray (also when it already was).
    pub fn add(&mut self, view: &TrayView) -> bool {
        if self.added {
            return true;
        }
        let fresh = create_icon(view);
        let data = self.icon_data(view, fresh.or(self.icon));
        // NIM_ADD fails for an icon the shell already has (an add that timed out at logon but landed later): NIM_MODIFY proves it is there.
        let present = notify(NIM_ADD, &data) || notify(NIM_MODIFY, &data);
        self.replace_icon(fresh);
        if !present {
            return false;
        }
        let mut version = self.base_data();
        version.Anonymous = NOTIFYICONDATAW_0 { uVersion: NOTIFYICON_VERSION_4 };
        if !notify(NIM_SETVERSION, &version) {
            // Without version 4 the callbacks arrive in the legacy format `decode_callback` ignores: retry the whole add later.
            notify(NIM_DELETE, &self.base_data());
            return false;
        }
        self.added = true;
        // A rejected balloon clears `added` so Tick/Wake retry it, but the icon itself is in the tray.
        self.show_pending_balloons();
        true
    }

    /// Redraws the icon (old HICON destroyed) and tooltip; no-op while not added.
    pub fn update(&mut self, view: &TrayView) {
        if !self.added {
            return;
        }
        let fresh = create_icon(view);
        let data = self.icon_data(view, fresh.or(self.icon));
        if !notify(NIM_MODIFY, &data) {
            self.added = false;
        }
        self.replace_icon(fresh);
    }

    /// After explorer restarts (TaskbarCreated): the old icon is gone, so add again.
    pub fn readd(&mut self, view: &TrayView) -> bool {
        self.added = false;
        self.add(view)
    }

    /// Queued while the icon is missing. A balloon the shell rejects stays queued and marks the icon missing, so the Tick/Wake re-add retries both.
    pub fn balloon(&mut self, title: &str, text: &str) {
        self.pending_balloons.push(title, text);
        if self.added {
            self.show_pending_balloons();
        }
    }

    fn show_pending_balloons(&mut self) {
        let base = self.base_data();
        if !self.pending_balloons.flush(|title, text| notify(NIM_MODIFY, &balloon_data(base, title, text))) {
            self.added = false;
        }
    }

    pub fn remove(&mut self) {
        if self.added {
            notify(NIM_DELETE, &self.base_data());
            self.added = false;
        }
        if let Some(icon) = self.icon.take() {
            destroy_icon(icon);
        }
    }

    fn base_data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.hwnd, uID: TRAY_ICON_ID, ..Default::default() }
    }

    fn icon_data(&self, view: &TrayView, icon: Option<HICON>) -> NOTIFYICONDATAW {
        let mut data = self.base_data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = self.callback_msg;
        data.hIcon = icon.unwrap_or(HICON(std::ptr::null_mut()));
        fill_wide(&mut data.szTip, &view.tooltip);
        data
    }

    /// Keeps a freshly created icon and destroys the one it replaced; a failed creation keeps the current icon.
    fn replace_icon(&mut self, fresh: Option<HICON>) {
        if fresh.is_none() {
            return;
        }
        if let Some(old) = std::mem::replace(&mut self.icon, fresh) {
            destroy_icon(old);
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.remove();
    }
}

/// A lone `&` would turn the next character into a mnemonic (nicknames are user text).
fn menu_label(label: &str) -> Cow<'_, str> {
    if label.contains('&') {
        Cow::Owned(label.replace('&', "&&"))
    } else {
        Cow::Borrowed(label)
    }
}

fn append_item(menu: HMENU, flags: MENU_ITEM_FLAGS, id: usize, label: &str) -> windows::core::Result<()> {
    let wide = crate::win::wide(&menu_label(label));
    unsafe { AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr())) }
}

fn append_items(menu: HMENU, items: &[MenuItem]) -> windows::core::Result<()> {
    for item in items {
        match item {
            MenuItem::Command { cmd, label, checked } => {
                let flags = if *checked { MF_STRING | MF_CHECKED } else { MF_STRING };
                append_item(menu, flags, usize::from(cmd.to_id()), label)?;
            }
            MenuItem::Submenu { label, items } => {
                let sub = unsafe { CreatePopupMenu() }?;
                let flags = if items.is_empty() { MF_POPUP | MF_GRAYED } else { MF_POPUP };
                if let Err(e) = append_items(sub, items).and_then(|()| append_item(menu, flags, sub.0 as usize, label)) {
                    // Not attached to `menu`, so DestroyMenu(menu) would not free it.
                    let _ = unsafe { DestroyMenu(sub) };
                    return Err(e);
                }
            }
            MenuItem::Info(text) => append_item(menu, MF_STRING | MF_GRAYED, 0, text)?,
            MenuItem::Separator => unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) }?,
        }
    }
    Ok(())
}

/// Modal; call only with no `App` borrow held. Returns the chosen command, `None` when dismissed.
pub fn show_menu(hwnd: HWND, model: &MenuModel, x: i32, y: i32) -> Option<MenuCmd> {
    let menu = unsafe { CreatePopupMenu() }.ok()?;
    let chosen = append_items(menu, &model.items).ok().and_then(|()| {
        unsafe {
            let _ = SetForegroundWindow(hwnd);
            let align = if GetSystemMetrics(SM_MENUDROPALIGNMENT) != 0 { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
            let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | align, x, y, None, hwnd, None);
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            u16::try_from(picked.0).ok().and_then(MenuCmd::from_id)
        }
    });
    // Also frees every attached submenu.
    let _ = unsafe { DestroyMenu(menu) };
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::{GetObjectW, BITMAP, HGDIOBJ};
    use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP};

    fn lp(event: u32) -> isize {
        ((1u32 << 16) | event) as isize
    }

    #[test]
    fn decode_callback_table() {
        assert_eq!(decode_callback(0, lp(NIN_SELECT)), Some(TrayEvent::LeftClick));
        assert_eq!(decode_callback(0, lp(NIN_KEYSELECT)), Some(TrayEvent::LeftClick));
        assert_eq!(decode_callback(0, lp(NIN_BALLOONUSERCLICK)), Some(TrayEvent::BalloonClick));
        let anchor = ((300u32 << 16) | (-200i32 as u32 & 0xFFFF)) as usize;
        assert_eq!(decode_callback(anchor, lp(WM_CONTEXTMENU)), Some(TrayEvent::RightClick { x: -200, y: 300 }));
        for raw in [WM_LBUTTONUP, WM_RBUTTONUP, WM_MOUSEMOVE] {
            assert_eq!(decode_callback(anchor, lp(raw)), None);
        }
    }

    fn top_level(model: &MenuModel) -> Vec<String> {
        model
            .items
            .iter()
            .map(|item| match item {
                MenuItem::Command { label, .. } | MenuItem::Submenu { label, .. } => label.clone(),
                MenuItem::Info(text) => format!("info:{text}"),
                MenuItem::Separator => "-".to_owned(),
            })
            .collect()
    }

    fn submenu<'a>(model: &'a MenuModel, label: &str) -> Option<&'a [MenuItem]> {
        model.items.iter().find_map(|item| match item {
            MenuItem::Submenu { label: l, items } if l == label => Some(items.as_slice()),
            _ => None,
        })
    }

    #[test]
    fn the_garden_entry_follows_the_garden_toggle() {
        assert!(!top_level(&build_menu(&MenuState::default())).contains(&"Vườn của Giọt".to_owned()));
        assert!(top_level(&build_menu(&MenuState { garden: true, ..MenuState::default() })).contains(&"Vườn của Giọt".to_owned()));
    }

    #[test]
    fn menu_follows_spec_order_without_lan() {
        let model = build_menu(&MenuState { autostart: false, garden: true, chapters: vec![(0, "Xin chào".into()), (1, "Ly nước bị bỏ quên".into())], room: None });
        assert_eq!(
            top_level(&model),
            [
                "Uống rồi! (+1)",
                "Vườn của Giọt",
                "Kể chuyện lại",
                "-",
                "Tạm dừng 1 giờ",
                "Tạm dừng hết hôm nay",
                "-",
                "Khởi động cùng Windows",
                "Mở file cấu hình",
                "Tải lại cấu hình",
                "-",
                "Thoát"
            ]
        );
        let commands: Vec<MenuCmd> = model.items.iter().filter_map(|i| if let MenuItem::Command { cmd, .. } = i { Some(*cmd) } else { None }).collect();
        assert_eq!(
            commands,
            [MenuCmd::Drink, MenuCmd::Garden, MenuCmd::Pause1h, MenuCmd::PauseToday, MenuCmd::ToggleAutostart, MenuCmd::OpenConfig, MenuCmd::ReloadConfig, MenuCmd::Quit]
        );
        let retell = submenu(&model, "Kể chuyện lại").map(<[MenuItem]>::to_vec);
        assert_eq!(
            retell,
            Some(vec![
                MenuItem::Command { cmd: MenuCmd::Retell(0), label: "Xin chào".into(), checked: false },
                MenuItem::Command { cmd: MenuCmd::Retell(1), label: "Ly nước bị bỏ quên".into(), checked: false },
            ])
        );
        assert!(submenu(&model, "Cả phòng hôm nay").is_none());
    }

    #[test]
    fn menu_checks_autostart_and_keeps_empty_story_submenu() {
        let checked = |state: &MenuState| {
            build_menu(state).items.iter().find_map(|i| match i {
                MenuItem::Command { cmd: MenuCmd::ToggleAutostart, checked, .. } => Some(*checked),
                _ => None,
            })
        };
        assert_eq!(checked(&MenuState { autostart: true, ..MenuState::default() }), Some(true));
        assert_eq!(checked(&MenuState::default()), Some(false));
        let model = build_menu(&MenuState::default());
        assert_eq!(submenu(&model, "Kể chuyện lại"), Some(&[][..]));
        let only_checked = model.items.iter().filter(|i| matches!(i, MenuItem::Command { checked: true, .. })).count();
        assert_eq!(only_checked, 0);
    }

    #[test]
    fn lan_room_submenu_sits_after_story_and_lists_rows_in_given_order() {
        let room = vec![("An".to_owned(), 3), ("Bình".to_owned(), 6)];
        let model = build_menu(&MenuState { autostart: false, garden: true, chapters: Vec::new(), room: Some(room) });
        let labels = top_level(&model);
        let story = labels.iter().position(|l| l == "Kể chuyện lại");
        let lan = labels.iter().position(|l| l == "Cả phòng hôm nay");
        let pause = labels.iter().position(|l| l == "Tạm dừng 1 giờ");
        assert!(story < lan && lan < pause && lan.is_some());
        assert_eq!(submenu(&model, "Cả phòng hôm nay"), Some(&[MenuItem::Info("An: 3 ly".into()), MenuItem::Info("Bình: 6 ly".into())][..]));

        let empty = build_menu(&MenuState { room: Some(Vec::new()), ..MenuState::default() });
        assert_eq!(submenu(&empty, "Cả phòng hôm nay"), Some(&[MenuItem::Info("Chưa thấy ai trong phòng".into())][..]));
    }

    #[test]
    fn menu_label_escapes_mnemonic_prefix() {
        assert_eq!(menu_label("Tôm & Tép: 2 ly"), "Tôm && Tép: 2 ly");
        assert!(matches!(menu_label("Thoát"), Cow::Borrowed("Thoát")));
    }

    #[test]
    fn tooltip_spec_format() {
        assert_eq!(tooltip(Mood::Happy, 5, 8, Some(TimeOfDay::hm(14, 35)), false), "Giọt đang vui — Hôm nay: 5/8 ly — nhắc lúc 14:35");
        assert_eq!(tooltip(Mood::Dry, 0, 8, Some(TimeOfDay::hm(9, 5)), false), "Giọt đang khát nước — Hôm nay: 0/8 ly — nhắc lúc 09:05");
        assert_eq!(tooltip(Mood::Sulky, 2, 8, Some(TimeOfDay::hm(9, 5)), true), "Giọt đang dỗi — Hôm nay: 2/8 ly — đang tạm dừng");
        assert_eq!(tooltip(Mood::Sleepy, 8, 8, None, false), "Giọt đang buồn ngủ — Hôm nay: 8/8 ly");
        for (mood, word) in Mood::ALL.into_iter().zip(["vui", "thong thả", "buồn", "dỗi", "buồn ngủ", "khát nước"]) {
            assert_eq!(tooltip(mood, 1, 2, None, false), format!("Giọt đang {word} — Hôm nay: 1/2 ly"));
        }
    }

    #[test]
    fn tooltip_is_nfc_and_fits_sz_tip() {
        let longest = tooltip(Mood::Dry, u32::MAX, u32::MAX, Some(TimeOfDay::hm(23, 59)), false);
        assert!(longest.encode_utf16().count() <= TIP_MAX_UNITS);
        assert!(longest.ends_with("nhắc lúc 23:59"));
        assert_eq!(crate::render::text::nfc(&longest), longest);
        assert_eq!(TIP_MAX_UNITS + 1, NOTIFYICONDATAW::default().szTip.len());
    }

    #[test]
    fn truncation_stops_on_char_boundaries() {
        assert_eq!(truncate_utf16("Giọt", 10), "Giọt");
        assert_eq!(truncate_utf16("Giọt", 3), "Giọ");
        assert_eq!(truncate_utf16("ab\u{1D11E}c", 3), "ab");
        assert_eq!(truncate_utf16("ab\u{1D11E}c", 4), "ab\u{1D11E}");
        assert_eq!(truncate_utf16("", 0), "");
        assert_eq!(truncate_utf16("x", 0), "");
    }

    #[test]
    fn balloon_buffers_truncate_to_63_and_255_units() {
        let mut data = NOTIFYICONDATAW::default();
        let title = "ợ".repeat(70);
        fill_wide(&mut data.szInfoTitle, &title);
        let written = data.szInfoTitle.iter().position(|&u| u == 0);
        assert_eq!(written, Some(63));
        assert_eq!(String::from_utf16(&data.szInfoTitle[..63]).ok(), Some("ợ".repeat(63)));

        let text = format!("{}\u{1D11E}", "a".repeat(254));
        fill_wide(&mut data.szInfo, &text);
        assert_eq!(data.szInfo.iter().position(|&u| u == 0), Some(254), "a surrogate pair is never split");

        fill_wide(&mut data.szInfo, "Ngắn");
        assert_eq!(String::from_utf16(&data.szInfo[..4]).ok().as_deref(), Some("Ngắn"));
        assert!(data.szInfo[4..].iter().all(|&u| u == 0), "a shorter text clears the previous one");
    }

    #[test]
    fn balloon_queue_flushes_in_order_and_keeps_the_rejected_tail() {
        let mut queue = BalloonQueue::default();
        for n in 0..=PENDING_BALLOONS_MAX {
            queue.push(&format!("t{n}"), &format!("x{n}"));
        }
        let mut shown = Vec::new();
        assert!(!queue.flush(|title, _| {
            shown.push(title.to_owned());
            title != "t2"
        }));
        assert_eq!(shown, ["t1", "t2"], "the oldest is dropped past the cap; showing stops at the first rejection");
        let mut retried = Vec::new();
        assert!(queue.flush(|title, text| {
            retried.push((title.to_owned(), text.to_owned()));
            true
        }));
        assert_eq!(retried, [("t2".to_owned(), "x2".to_owned()), ("t3".to_owned(), "x3".to_owned())]);
        assert!(queue.flush(|_, _| false), "an empty queue has nothing to reject");
    }

    #[test]
    fn balloons_requested_before_the_icon_exists_are_all_kept() {
        let mut tray = Tray::new(HWND::default(), 0);
        tray.balloon("Giọt", "File cấu hình bị lỗi, tui tạm dùng mặc định nha");
        tray.balloon("Giọt", "Trí nhớ bị lỗi");
        assert!(!tray.is_added());
        let queued: Vec<&str> = tray.pending_balloons.0.iter().map(|(_, text)| text.as_str()).collect();
        assert_eq!(queued, ["File cấu hình bị lỗi, tui tạm dùng mặc định nha", "Trí nhớ bị lỗi"]);
    }

    #[test]
    fn balloon_data_sets_info_flags_only() {
        let data = balloon_data(NOTIFYICONDATAW::default(), "Giọt", "Uống nước nha");
        assert_eq!(data.uFlags, NIF_INFO);
        assert_eq!(data.dwInfoFlags, NIIF_INFO | NIIF_NOSOUND);
        assert_eq!(String::from_utf16(&data.szInfoTitle[..4]).ok().as_deref(), Some("Giọt"));
        assert_eq!(data.szInfoTitle[4], 0);
    }

    #[test]
    fn icon_bits_unpremultiply_and_mask_transparent_pixels() {
        let rgba = [64, 32, 0, 128, 0, 0, 0, 0];
        let (color, mask) = icon_bits(&rgba, 2, 1).unwrap_or_default();
        assert_eq!(color, [0, 64, 128, 128, 0, 0, 0, 0]);
        assert_eq!(mask, [0b0100_0000, 0]);

        let opaque_17 = [255u8, 0, 0, 255].repeat(17);
        let (color, mask) = icon_bits(&opaque_17, 17, 1).unwrap_or_default();
        assert_eq!(&color[..4], &[0, 0, 255, 255]);
        assert_eq!(mask.len(), 4, "17 px need two WORDs per mask row");
        assert!(mask.iter().all(|&b| b == 0));

        assert_eq!(icon_bits(&rgba, 3, 1), None);
        assert_eq!(icon_bits(&[], 0, 0), None);
    }

    fn bitmap_size(bitmap: HBITMAP) -> Option<(i32, i32, u16)> {
        let mut info = BITMAP::default();
        let read = unsafe { GetObjectW(HGDIOBJ::from(bitmap), size_of::<BITMAP>() as i32, Some((&mut info as *mut BITMAP).cast())) };
        (read > 0).then_some((info.bmWidth, info.bmHeight, info.bmBitsPixel))
    }

    #[test]
    fn icon_from_pixmap_builds_a_32bpp_color_icon_of_the_art_size() {
        let mut art = Pixmap::new(20, 20).expect("20x20 pixmap");
        art.fill(tiny_skia::Color::from_rgba8(40, 140, 230, 200));
        let icon = icon_from_pixmap(&art);
        assert!(icon.is_some_and(|i| !i.is_invalid()));
        let Some(icon) = icon else { return };
        let mut info = ICONINFO::default();
        assert!(unsafe { GetIconInfo(icon, &mut info) }.is_ok());
        let (color, mask) = (bitmap_size(info.hbmColor), bitmap_size(info.hbmMask));
        drop((GdiBitmap(info.hbmColor), GdiBitmap(info.hbmMask)));
        destroy_icon(icon);
        assert_eq!(color, Some((20, 20, 32)));
        assert_eq!(mask, Some((20, 20, 1)));
    }
}
