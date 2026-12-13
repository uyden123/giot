//! Start with Windows via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_ANY};

pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE: &str = "Giot";

/// The Run value exists (any path).
pub fn is_enabled() -> bool {
    value_exists(RUN_KEY, RUN_VALUE)
}

/// Writes `"<exe>"` (quoted) or deletes the value.
pub fn set(enabled: bool, exe: &Path) -> Result<(), String> {
    if enabled {
        write_string(RUN_KEY, RUN_VALUE, &run_command(exe)?)
    } else {
        delete_value(RUN_KEY, RUN_VALUE)
    }
}

/// NUL-terminated `"<exe>"`; the quotes keep a path with spaces one argument for the logon launcher.
fn run_command(exe: &Path) -> Result<Vec<u16>, String> {
    if !exe.is_absolute() {
        return Err(format!("autostart needs an absolute exe path, got {}", exe.display()));
    }
    let quote = u16::from(b'"');
    let path: Vec<u16> = exe.as_os_str().encode_wide().collect();
    if path.contains(&quote) || path.contains(&0) {
        return Err(format!("unusable exe path {}", exe.display()));
    }
    let mut cmd = Vec::with_capacity(path.len() + 3);
    cmd.push(quote);
    cmd.extend_from_slice(&path);
    cmd.extend_from_slice(&[quote, 0]);
    Ok(cmd)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn value_exists(key: &str, name: &str) -> bool {
    let (key, name) = (wide(key), wide(name));
    let err = unsafe { RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_ANY, None, None, None) };
    err == ERROR_SUCCESS
}

/// `data` is NUL-terminated UTF-16; `RegSetKeyValueW` creates the key when it is missing.
fn write_string(key: &str, name: &str, data: &[u16]) -> Result<(), String> {
    let (key, name) = (wide(key), wide(name));
    let bytes = u32::try_from(std::mem::size_of_val(data)).map_err(|_| "registry value too long".to_string())?;
    let err = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), REG_SZ.0, Some(data.as_ptr().cast()), bytes) };
    check(err, "RegSetKeyValueW")
}

/// A value (or key) that is already gone counts as deleted.
fn delete_value(key: &str, name: &str) -> Result<(), String> {
    let (key, name) = (wide(key), wide(name));
    let err = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr())) };
    if err == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        check(err, "RegDeleteKeyValueW")
    }
}

fn check(err: WIN32_ERROR, call: &str) -> Result<(), String> {
    err.ok().map_err(|e| format!("{call}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::{RegDeleteKeyW, RRF_RT_REG_SZ};

    #[test]
    fn command_is_the_quoted_absolute_path() {
        let cmd = run_command(Path::new(r"C:\Program Files\Giọt\giot.exe")).expect("absolute path");
        assert_eq!(String::from_utf16(&cmd).expect("utf16"), "\"C:\\Program Files\\Giọt\\giot.exe\"\0");
        assert!(run_command(Path::new("giot.exe")).is_err());
        assert!(run_command(Path::new("")).is_err());
    }

    /// Scratch key under HKCU\Software, removed on drop; the real Run key is never touched by tests.
    struct ScratchKey(String);

    impl Drop for ScratchKey {
        fn drop(&mut self) {
            let key = wide(&self.0);
            let _ = delete_value(&self.0, RUN_VALUE);
            let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr())) };
        }
    }

    fn read_string(key: &str, name: &str) -> Option<String> {
        let (key, name) = (wide(key), wide(name));
        let mut buf = [0u16; 512];
        let mut bytes = std::mem::size_of_val(&buf) as u32;
        let err = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut bytes))
        };
        let units = (bytes as usize / 2).saturating_sub(1);
        (err == ERROR_SUCCESS).then(|| String::from_utf16_lossy(buf.get(..units).unwrap_or_default()))
    }

    #[test]
    fn registry_value_round_trip_on_a_scratch_key() {
        let scratch = ScratchKey(format!(r"Software\giot-test-autostart-{}", std::process::id()));
        assert!(!value_exists(&scratch.0, RUN_VALUE));
        assert_eq!(delete_value(&scratch.0, RUN_VALUE), Ok(()));
        let exe = Path::new(r"C:\Program Files\Giọt\giot.exe");
        write_string(&scratch.0, RUN_VALUE, &run_command(exe).expect("command")).expect("write");
        assert!(value_exists(&scratch.0, RUN_VALUE));
        assert_eq!(read_string(&scratch.0, RUN_VALUE).as_deref(), Some("\"C:\\Program Files\\Giọt\\giot.exe\""));
        delete_value(&scratch.0, RUN_VALUE).expect("delete");
        assert!(!value_exists(&scratch.0, RUN_VALUE));
    }
}
