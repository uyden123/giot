//! Single instance via the named mutex `Local\giot-single-instance`. Demo modes skip it.

use crate::win::wide;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GetLastError, E_ACCESSDENIED, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;

pub const MUTEX_NAME: &str = r"Local\giot-single-instance";

/// Holds the mutex for the process lifetime; released on drop.
pub struct InstanceGuard {
    handle: HANDLE,
}

/// `None` when another instance already owns the mutex (`ERROR_ALREADY_EXISTS`).
pub fn acquire() -> Option<InstanceGuard> {
    acquire_named(MUTEX_NAME)
}

fn acquire_named(name: &str) -> Option<InstanceGuard> {
    let name = wide(name);
    match unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) } {
        Ok(handle) if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS => {
            let _ = unsafe { CloseHandle(handle) };
            None
        }
        Ok(handle) => Some(InstanceGuard { handle }),
        // The name exists under a security descriptor we cannot open: another (e.g. elevated) instance holds it.
        Err(e) if e.code() == E_ACCESSDENIED => None,
        // Any other failure must not keep the user's only instance from starting.
        Err(_) => Some(InstanceGuard { handle: HANDLE::default() }),
    }
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            let _ = unsafe { CloseHandle(self.handle) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_acquire_fails_until_the_first_guard_drops() {
        let name = format!(r"Local\giot-test-instance-{}", std::process::id());
        let first = acquire_named(&name).expect("first instance");
        assert!(!first.handle.is_invalid());
        assert!(acquire_named(&name).is_none(), "second instance must be refused");
        drop(first);
        assert!(acquire_named(&name).is_some(), "name is free again after the guard drops");
    }
}
