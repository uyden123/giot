//! Error log `giot.log` with a size cap (rotate to `giot.log.1` above `tuning::LOG_MAX_BYTES`) and a panic hook
//! that writes the panic before `panic = "abort"` kills the process.

use crate::paths::with_suffix;
use crate::time::Clock;
use crate::tuning::LOG_MAX_BYTES;
use crate::win::SystemClock;
use std::any::Any;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::panic::Location;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, TryLockError};

/// Also serializes writers, so a rotation never interleaves with an append.
static LOG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Sets the log file path for this process; before `init` (and in demo mode with no path) logging is a no-op.
pub fn init(path: &Path) {
    *lock_path() = Some(path.to_path_buf());
}

/// Appends `<local timestamp> ERROR <msg>`.
pub fn error(msg: &str) {
    write_entry(&lock_path(), "ERROR", msg);
}

pub fn info(msg: &str) {
    write_entry(&lock_path(), "INFO", msg);
}

/// Installs a hook that logs message + location, then defers to the default hook.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log_panic(&panic_text(info.payload(), info.location()));
        previous(info);
    }));
}

/// Skips the entry when the lock is taken: a panic raised while this thread holds it must not deadlock the hook.
fn log_panic(text: &str) {
    match LOG_PATH.try_lock() {
        Ok(guard) => write_entry(&guard, "PANIC", text),
        Err(TryLockError::Poisoned(p)) => write_entry(&p.into_inner(), "PANIC", text),
        Err(TryLockError::WouldBlock) => {}
    }
}

fn lock_path() -> MutexGuard<'static, Option<PathBuf>> {
    LOG_PATH.lock().unwrap_or_else(|p| p.into_inner())
}

fn write_entry(path: &Option<PathBuf>, level: &str, msg: &str) {
    if let Some(path) = path {
        let line = entry(&SystemClock.now().to_string(), level, msg);
        // The log is the error channel of last resort: a failed write has nowhere else to go.
        let _ = append_capped(path, &line, LOG_MAX_BYTES);
    }
}

/// One physical line per entry, even for multi-line panic payloads and error texts.
fn entry(timestamp: &str, level: &str, msg: &str) -> String {
    let msg = msg.split(['\r', '\n']).map(str::trim).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" | ");
    format!("{timestamp} {level} {msg}\n")
}

/// Moves the file to `<name>.1` (replacing the previous one) when `line` would push it past `max_bytes`.
fn append_capped(path: &Path, line: &str, max_bytes: u64) -> std::io::Result<()> {
    let len = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if len > 0 && len + line.len() as u64 > max_bytes {
        // A locked file (open in a viewer) cannot rotate; appending past the cap beats losing the entry.
        let _ = fs::rename(path, with_suffix(path, ".1"));
    }
    OpenOptions::new().create(true).append(true).open(path)?.write_all(line.as_bytes())
}

fn panic_text(payload: &(dyn Any + Send), location: Option<&Location<'_>>) -> String {
    let msg = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("non-string panic payload");
    match location {
        Some(l) => format!("panic at {}:{}:{}: {msg}", l.file(), l.line(), l.column()),
        None => format!("panic: {msg}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::TempDir;

    #[test]
    fn entry_has_timestamp_level_and_one_line() {
        assert_eq!(entry("2027-03-01T09:15:00", "ERROR", "boom"), "2027-03-01T09:15:00 ERROR boom\n");
        assert_eq!(
            entry("2027-03-01T09:15:00", "PANIC", "assertion `left == right` failed\n  left: 1\r\n right: 2\n"),
            "2027-03-01T09:15:00 PANIC assertion `left == right` failed | left: 1 | right: 2\n"
        );
    }

    /// The only test that sets the process-wide log path; entries other tests log meanwhile may land in this file.
    #[test]
    fn init_routes_entries_and_a_held_lock_makes_the_panic_hook_skip() {
        let tmp = TempDir::new("log-init");
        let log = tmp.0.join("giot.log");
        init(&log);
        error("disk full\nretry later");
        info("giot started");
        log_panic("panic at src/x.rs:1:2: boom");
        let text = fs::read_to_string(&log).expect("log written");
        let find_line = |marker: &str| text.lines().find(|l| l.contains(marker)).unwrap_or_else(|| panic!("no {marker:?} in {text}")).to_string();
        for (marker, tail) in [("disk full", " ERROR disk full | retry later"), ("giot started", " INFO giot started"), ("boom", " PANIC panic at src/x.rs:1:2: boom")] {
            let line = find_line(marker);
            let (timestamp, rest) = line.split_at(19);
            assert_eq!(timestamp.as_bytes()[10], b'T', "{line}");
            assert_eq!(rest, tail);
        }
        let held = lock_path();
        log_panic("raised while the log lock is held");
        drop(held);
        assert!(!fs::read_to_string(&log).expect("log").contains("lock is held"), "skipped, not blocked");
        *lock_path() = None;
    }

    #[test]
    fn appends_until_the_cap_then_rotates_once() {
        let tmp = TempDir::new("log-rotate");
        let log = tmp.0.join("giot.log");
        let line = "x".repeat(39) + "\n";
        for _ in 0..2 {
            append_capped(&log, &line, 100).expect("append");
        }
        assert_eq!(fs::metadata(&log).expect("log").len(), 80);
        append_capped(&log, &line, 100).expect("rotating append");
        assert_eq!(fs::read_to_string(&log).expect("new log"), line);
        assert_eq!(fs::metadata(with_suffix(&log, ".1")).expect("rotated").len(), 80);
        append_capped(&log, &line, 100).expect("append");
        append_capped(&log, &line, 100).expect("second rotation");
        assert_eq!(fs::metadata(with_suffix(&log, ".1")).expect("replaced").len(), 80);
        assert_eq!(fs::metadata(&log).expect("log").len(), 40);
    }

    #[test]
    fn an_oversized_first_entry_is_still_written() {
        let tmp = TempDir::new("log-oversized");
        let log = tmp.0.join("giot.log");
        append_capped(&log, &"y".repeat(300), 100).expect("append");
        assert_eq!(fs::metadata(&log).expect("log").len(), 300);
        assert!(!with_suffix(&log, ".1").exists());
    }

    #[test]
    fn panic_text_names_message_and_location() {
        let here = Location::caller();
        let text = panic_text(&"cup overflow", Some(here));
        assert!(text.starts_with(&format!("panic at {}:{}:", here.file(), here.line())));
        assert!(text.ends_with(": cup overflow"));
        assert_eq!(panic_text(&String::from("owned"), None), "panic: owned");
        assert_eq!(panic_text(&42_u8, None), "panic: non-string panic payload");
    }
}
