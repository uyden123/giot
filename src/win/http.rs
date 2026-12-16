//! Update transport (docs/arch/architecture.md § Update): WinHTTP through the `windows` crate on one short-lived `std::thread`, never on the message loop.
//! Only `update::RELEASES_HOST` is contacted, over HTTPS, with sizes capped by `SUMS_MAX_BYTES` / `EXE_MAX_BYTES`, following GitHub's release redirects. The thread leaves its result in a `Mutex` mailbox and posts `AppEvent::UpdateStep`.

use crate::update::{self, Plan, UpdateStatus, Version};
use crate::win::{app_window, hash, wide};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
};

const AGENT: &str = "giot";
const HTTPS_PORT: u16 = 443;
const TIMEOUT_RESOLVE_MS: i32 = 10_000;
const TIMEOUT_CONNECT_MS: i32 = 10_000;
const TIMEOUT_SEND_MS: i32 = 15_000;
const TIMEOUT_RECEIVE_MS: i32 = 30_000;
const REDIRECTS_MAX: usize = 5;
const READ_CHUNK_BYTES: u32 = 64 * 1024;
/// Longest `Location` read back (GitHub's signed CDN links run past 1 KB).
const LOCATION_UTF16_MAX: usize = 4_096;
/// GitHub serves release assets from its own CDN host.
const CDN_SUFFIX: &str = ".githubusercontent.com";
const PROGRESS_STEP_PERCENT: u8 = 5;

const MSG_OFFLINE: &str = "Tui hông nối được github.com, thử lại sau nha.";
const MSG_BAD_ANSWER: &str = "github.com trả lời lạ quá, tui hông cập nhật được.";
const MSG_TOO_BIG: &str = "File tải về lớn bất thường nên tui bỏ qua.";
const MSG_HASH_MISMATCH: &str = "File tải về hông khớp mã kiểm tra nên tui xóa nó rồi, bản hiện tại vẫn nguyên.";
const MSG_WRITE_FAILED: &str = "Tui hông ghi được giot.new.exe cạnh giot.exe, bản hiện tại vẫn nguyên.";

/// What the thread hands back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Checked(Plan),
    Progress(u8),
    /// `giot.new.exe` written and its SHA-256 equals the listed sum.
    Downloaded(Version),
    Failed(String),
}

static MAILBOX: Mutex<VecDeque<Step>> = Mutex::new(VecDeque::new());
static RUNNING: AtomicBool = AtomicBool::new(false);

fn push(step: Step) {
    if let Ok(mut mailbox) = MAILBOX.lock() {
        mailbox.push_back(step);
    }
    app_window::notify_update_step();
}

/// Starts the check (sums fetch, plan) and, when `download` is set and a newer version exists, the download and verification.
pub fn start(current: Version, download: bool) {
    if RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new().name("giot-update".into()).spawn(move || {
        run(current, download);
        RUNNING.store(false, Ordering::Release);
    });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::Release);
        push(Step::Failed(MSG_OFFLINE.to_string()));
    }
}

/// Takes the pending steps the thread left, oldest first.
pub fn take_steps() -> Vec<Step> {
    MAILBOX.lock().map(|mut mailbox| mailbox.drain(..).collect()).unwrap_or_default()
}

/// The status the panel shows after `step`.
pub fn status_after(step: &Step) -> UpdateStatus {
    match step {
        Step::Checked(Plan::UpToDate) => UpdateStatus::UpToDate,
        Step::Checked(Plan::Newer { version, .. }) => UpdateStatus::Available { version: *version },
        Step::Checked(Plan::Unusable(why)) => UpdateStatus::Failed(why.clone()),
        Step::Progress(percent) => UpdateStatus::Downloading { percent: *percent },
        Step::Downloaded(version) => UpdateStatus::ReadyToInstall { version: *version },
        Step::Failed(why) => UpdateStatus::Failed(why.clone()),
    }
}

fn run(current: Version, download: bool) {
    let sums = match get(update::SUMS_PATH, update::SUMS_MAX_BYTES, &mut |_, _| {}) {
        Ok(bytes) => bytes,
        Err(why) => return push(Step::Failed(why)),
    };
    let plan = update::plan(current, &update::parse_sums(&String::from_utf8_lossy(&sums)));
    push(Step::Checked(plan.clone()));
    let (Plan::Newer { version, exe_hash, .. }, true) = (plan, download) else { return };
    match fetch_exe(version, exe_hash) {
        Ok(()) => push(Step::Downloaded(version)),
        Err(why) => push(Step::Failed(why)),
    }
}

/// Downloads the raw exe of `version`, checks its SHA-256 against the listed sum and leaves `giot.new.exe` beside the running exe.
fn fetch_exe(version: Version, expected: [u8; 32]) -> Result<(), String> {
    let path = update::EXE_PATH_FMT.replace("{}", &version.to_string());
    let mut last = 0u8;
    let bytes = get(&path, update::EXE_MAX_BYTES, &mut |got, total| {
        let percent = total.filter(|t| *t > 0).map_or(0, |t| (got as u64 * 100 / t).min(99) as u8);
        if percent >= last.saturating_add(PROGRESS_STEP_PERCENT) {
            last = percent;
            push(Step::Progress(percent));
        }
    })?;
    if hash::sha256(&bytes) != Some(expected) {
        return Err(MSG_HASH_MISMATCH.to_string());
    }
    let dir = crate::win::exe_path().and_then(|exe| exe.parent().map(std::path::Path::to_path_buf)).ok_or_else(|| MSG_WRITE_FAILED.to_string())?;
    let part = dir.join(format!("{}.part", update::NEW_EXE_NAME));
    let target = dir.join(update::NEW_EXE_NAME);
    let written = std::fs::write(&part, &bytes).and_then(|()| std::fs::rename(&part, &target));
    written.map_err(|_| {
        let _ = std::fs::remove_file(&part);
        MSG_WRITE_FAILED.to_string()
    })
}

/// Hosts a redirect may lead to: GitHub itself and its asset CDN, never plain HTTP.
fn allowed_host(host: &str) -> bool {
    host == update::RELEASES_HOST || host.ends_with(CDN_SUFFIX) && host.len() > CDN_SUFFIX.len()
}

/// `https://host/path` (or `/path` on the same host) into `(host, path)`; `None` for anything else.
fn split_location(location: &str, current_host: &str) -> Option<(String, String)> {
    if location.starts_with('/') && !location.starts_with("//") {
        return Some((current_host.to_string(), location.to_string()));
    }
    let rest = location.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/').map_or((rest, String::from("/")), |(host, path)| (host, format!("/{path}")));
    (!host.contains(['@', ':']) && allowed_host(host)).then(|| (host.to_string(), path))
}

/// One WinHTTP handle, closed on drop.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Option<Handle> {
        (!raw.is_null()).then_some(Handle(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

enum Answer {
    Body(Vec<u8>),
    Redirect(String),
}

/// GET `path` on github.com, following at most `REDIRECTS_MAX` redirects to allowed hosts; `progress(bytes so far, content length)`.
fn get(path: &str, cap: usize, progress: &mut dyn FnMut(usize, Option<u64>)) -> Result<Vec<u8>, String> {
    let session = open_session().ok_or_else(|| MSG_OFFLINE.to_string())?;
    let (mut host, mut path) = (update::RELEASES_HOST.to_string(), path.to_string());
    for _ in 0..=REDIRECTS_MAX {
        match request(&session, &host, &path, cap, progress)? {
            Answer::Body(bytes) => return Ok(bytes),
            Answer::Redirect(location) => (host, path) = split_location(&location, &host).ok_or_else(|| MSG_BAD_ANSWER.to_string())?,
        }
    }
    Err(MSG_BAD_ANSWER.to_string())
}

fn open_session() -> Option<Handle> {
    let agent = wide(AGENT);
    let open = |access| Handle::new(unsafe { WinHttpOpen(PCWSTR(agent.as_ptr()), access, PCWSTR::null(), PCWSTR::null(), 0) });
    let session = open(WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY).or_else(|| open(WINHTTP_ACCESS_TYPE_DEFAULT_PROXY))?;
    let _ = unsafe { WinHttpSetTimeouts(session.0, TIMEOUT_RESOLVE_MS, TIMEOUT_CONNECT_MS, TIMEOUT_SEND_MS, TIMEOUT_RECEIVE_MS) };
    Some(session)
}

fn request(session: &Handle, host: &str, path: &str, cap: usize, progress: &mut dyn FnMut(usize, Option<u64>)) -> Result<Answer, String> {
    let offline = || MSG_OFFLINE.to_string();
    let (host_w, path_w) = (wide(host), wide(path));
    let connection = Handle::new(unsafe { WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), HTTPS_PORT, 0) }).ok_or_else(offline)?;
    let verb = wide("GET");
    let req = Handle::new(unsafe { WinHttpOpenRequest(connection.0, PCWSTR(verb.as_ptr()), PCWSTR(path_w.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE) })
        .ok_or_else(offline)?;
    let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
    let _ = unsafe { WinHttpSetOption(Some(req.0.cast_const()), WINHTTP_OPTION_REDIRECT_POLICY, Some(&never)) };
    unsafe { WinHttpSendRequest(req.0, None, None, 0, 0, 0) }.map_err(|_| offline())?;
    unsafe { WinHttpReceiveResponse(req.0, std::ptr::null_mut()) }.map_err(|_| offline())?;
    let status = query_number(&req, WINHTTP_QUERY_STATUS_CODE).ok_or_else(|| MSG_BAD_ANSWER.to_string())?;
    match status {
        200 => read_body(&req, cap, progress),
        301 | 302 | 303 | 307 | 308 => query_location(&req).map(Answer::Redirect).ok_or_else(|| MSG_BAD_ANSWER.to_string()),
        _ => Err(MSG_BAD_ANSWER.to_string()),
    }
}

fn query_number(req: &Handle, what: u32) -> Option<u32> {
    let mut value = 0u32;
    let mut len = std::mem::size_of::<u32>() as u32;
    let buffer: *mut c_void = (&mut value as *mut u32).cast();
    unsafe { WinHttpQueryHeaders(req.0, what | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(buffer), &mut len, std::ptr::null_mut()) }.ok().map(|()| value)
}

fn query_location(req: &Handle) -> Option<String> {
    let mut buf = vec![0u16; LOCATION_UTF16_MAX];
    let mut len = (buf.len() * 2) as u32;
    unsafe { WinHttpQueryHeaders(req.0, WINHTTP_QUERY_LOCATION, PCWSTR::null(), Some(buf.as_mut_ptr().cast()), &mut len, std::ptr::null_mut()) }.ok()?;
    String::from_utf16(&buf[..(len as usize / 2).min(buf.len())]).ok()
}

fn read_body(req: &Handle, cap: usize, progress: &mut dyn FnMut(usize, Option<u64>)) -> Result<Answer, String> {
    let total = query_number(req, WINHTTP_QUERY_CONTENT_LENGTH).map(u64::from);
    if total.is_some_and(|t| t > cap as u64) {
        return Err(MSG_TOO_BIG.to_string());
    }
    let mut body = Vec::new();
    loop {
        let mut available = 0u32;
        unsafe { WinHttpQueryDataAvailable(req.0, &mut available) }.map_err(|_| MSG_OFFLINE.to_string())?;
        if available == 0 {
            return Ok(Answer::Body(body));
        }
        let want = available.min(READ_CHUNK_BYTES) as usize;
        let start = body.len();
        if start + want > cap {
            return Err(MSG_TOO_BIG.to_string());
        }
        body.resize(start + want, 0);
        let mut read = 0u32;
        unsafe { WinHttpReadData(req.0, body[start..].as_mut_ptr().cast(), want as u32, &mut read) }.map_err(|_| MSG_OFFLINE.to_string())?;
        body.truncate(start + read as usize);
        progress(body.len(), total);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: Version = Version { major: 0, minor: 2, patch: 0 };

    #[test]
    fn redirects_may_only_reach_github_and_its_asset_cdn_over_https() {
        let here = "github.com";
        assert_eq!(split_location("/uyden123/giot/x?y=1", here), Some((here.into(), "/uyden123/giot/x?y=1".into())));
        assert_eq!(
            split_location("https://objects.githubusercontent.com/github-production-release-asset/1?sig=abc", here),
            Some(("objects.githubusercontent.com".into(), "/github-production-release-asset/1?sig=abc".into()))
        );
        assert_eq!(split_location("https://github.com", here), Some((here.into(), "/".into())));
        for bad in ["http://github.com/x", "https://evil.com/x", "https://githubusercontent.com.evil.com/x", "https://github.com@evil.com/x", "https://github.com:8443/x", "//evil.com/x", "ftp://github.com/x", "x"] {
            assert_eq!(split_location(bad, here), None, "{bad}");
        }
    }

    #[test]
    fn steps_become_the_status_the_panel_shows() {
        let newer = Plan::Newer { version: V, exe_hash: [0; 32], zip_name: None };
        assert_eq!(status_after(&Step::Checked(Plan::UpToDate)), UpdateStatus::UpToDate);
        assert_eq!(status_after(&Step::Checked(newer)), UpdateStatus::Available { version: V });
        assert_eq!(status_after(&Step::Checked(Plan::Unusable("x".into()))), UpdateStatus::Failed("x".into()));
        assert_eq!(status_after(&Step::Progress(40)), UpdateStatus::Downloading { percent: 40 });
        assert_eq!(status_after(&Step::Downloaded(V)), UpdateStatus::ReadyToInstall { version: V });
        assert_eq!(status_after(&Step::Failed("lỗi".into())), UpdateStatus::Failed("lỗi".into()));
    }

    #[test]
    fn the_mailbox_hands_steps_out_oldest_first_and_empties() {
        push(Step::Progress(5));
        push(Step::Progress(10));
        assert_eq!(take_steps(), vec![Step::Progress(5), Step::Progress(10)]);
        assert!(take_steps().is_empty());
    }
}
