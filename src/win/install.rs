//! The exe swap (docs/arch/architecture.md § Update): rename the running exe to `giot.old.exe`, move `giot.new.exe` in, start it with `--updated`; on the next start delete `giot.old.exe`.
//! Any failure rolls the rename back and leaves the current exe untouched.

use crate::update::{NEW_EXE_NAME, OLD_EXE_NAME, UPDATED_FLAG};
use crate::win::exe_path;
use std::path::{Path, PathBuf};

const MSG_NO_NEW_EXE: &str = "Tui hông thấy giot.new.exe đã tải, bản hiện tại vẫn nguyên.";
const MSG_NO_EXE_PATH: &str = "Tui hông biết giot.exe đang nằm đâu nên hông cập nhật được.";
const MSG_SWAP_FAILED: &str = "Tui hông thay được giot.exe (có thể thư mục bị khóa), bản hiện tại vẫn nguyên.";
const MSG_RESTART_FAILED: &str = "Tui hông mở lại được bản mới nên đã trả bản cũ về chỗ cũ.";

/// `Err` carries the reason in the app's voice; on `Ok` the caller quits so the new exe takes over.
pub fn swap_and_restart(exe_dir: &Path) -> Result<(), String> {
    let current = exe_path().filter(|p| p.parent() == Some(exe_dir)).ok_or_else(|| MSG_NO_EXE_PATH.to_string())?;
    swap(&current, exe_dir)?;
    match std::process::Command::new(&current).arg(UPDATED_FLAG).spawn() {
        Ok(_) => Ok(()),
        Err(_) => {
            roll_back(&current, exe_dir);
            Err(MSG_RESTART_FAILED.to_string())
        }
    }
}

/// `current` -> `giot.old.exe`, `giot.new.exe` -> `current`; the first rename is undone when the second fails.
fn swap(current: &Path, dir: &Path) -> Result<(), String> {
    let (new, old) = (dir.join(NEW_EXE_NAME), dir.join(OLD_EXE_NAME));
    if !new.is_file() {
        return Err(MSG_NO_NEW_EXE.to_string());
    }
    let _ = std::fs::remove_file(&old);
    std::fs::rename(current, &old).map_err(|_| MSG_SWAP_FAILED.to_string())?;
    if std::fs::rename(&new, current).is_err() {
        let _ = std::fs::rename(&old, current);
        return Err(MSG_SWAP_FAILED.to_string());
    }
    Ok(())
}

/// Puts the old exe back and the new one aside again.
fn roll_back(current: &Path, dir: &Path) {
    let (new, old): (PathBuf, PathBuf) = (dir.join(NEW_EXE_NAME), dir.join(OLD_EXE_NAME));
    if std::fs::rename(current, &new).is_ok() {
        let _ = std::fs::rename(&old, current);
    }
}

/// Removes `giot.old.exe` beside the exe if it exists (called at startup, always; a missing file is fine).
pub fn clean_old(exe_dir: &Path) {
    let _ = std::fs::remove_file(exe_dir.join(OLD_EXE_NAME));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir_with(name: &str, files: &[(&str, &str)]) -> crate::paths::TempDir {
        let dir = crate::paths::TempDir::new(name);
        for (name, body) in files {
            std::fs::write(dir.0.join(name), body).expect("write");
        }
        dir
    }

    #[test]
    fn the_swap_moves_the_new_exe_in_and_keeps_the_old_one_aside() {
        let dir = dir_with("install-swap", &[("giot.exe", "old"), (NEW_EXE_NAME, "new")]);
        let current = dir.0.join("giot.exe");
        swap(&current, &dir.0).expect("swap");
        assert_eq!(std::fs::read_to_string(&current).expect("read"), "new");
        assert_eq!(std::fs::read_to_string(dir.0.join(OLD_EXE_NAME)).expect("read"), "old");
        assert!(!dir.0.join(NEW_EXE_NAME).exists());
        roll_back(&current, &dir.0);
        assert_eq!(std::fs::read_to_string(&current).expect("read"), "old", "a failed restart puts the old exe back");
        assert_eq!(std::fs::read_to_string(dir.0.join(NEW_EXE_NAME)).expect("read"), "new");
    }

    #[test]
    fn without_a_downloaded_exe_nothing_moves() {
        let dir = dir_with("install-no-download", &[("giot.exe", "old")]);
        assert_eq!(swap(&dir.0.join("giot.exe"), &dir.0), Err(MSG_NO_NEW_EXE.to_string()));
        assert_eq!(std::fs::read_to_string(dir.0.join("giot.exe")).expect("read"), "old");
    }

    #[test]
    fn clean_old_removes_only_the_old_exe_and_tolerates_a_missing_one() {
        let dir = dir_with("install-clean-old", &[("giot.exe", "x"), (OLD_EXE_NAME, "y")]);
        clean_old(&dir.0);
        clean_old(&dir.0);
        assert!(dir.0.join("giot.exe").exists() && !dir.0.join(OLD_EXE_NAME).exists());
    }
}
