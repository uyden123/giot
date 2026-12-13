//! Data directory `%APPDATA%\giot\` (APPDATA env, fallback `SHGetKnownFolderPath(FOLDERID_RoamingAppData)`).

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_RoamingAppData, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

const APP_DIR: &str = "giot";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    pub dir: PathBuf,
    pub config: PathBuf,
    pub memory: PathBuf,
    pub log: PathBuf,
    pub skins: PathBuf,
}

impl Paths {
    /// Pure layout inside `dir`: config.toml, memory.toml, giot.log, skins\.
    pub fn in_dir(dir: &Path) -> Paths {
        Paths {
            dir: dir.to_path_buf(),
            config: dir.join("config.toml"),
            memory: dir.join("memory.toml"),
            log: dir.join("giot.log"),
            skins: dir.join("skins"),
        }
    }

    /// Resolves `%APPDATA%\giot`; `None` only if neither source yields a directory.
    pub fn resolve() -> Option<Paths> {
        let roaming = roaming_from_env(std::env::var_os("APPDATA").as_deref()).or_else(roaming_from_known_folder)?;
        Some(Paths::in_dir(&roaming.join(APP_DIR)))
    }

    /// `create_dir_all(dir)`.
    pub fn ensure_dir(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("create {}: {e}", self.dir.display()))
    }
}

/// `path` with `suffix` appended to its file name (`memory.toml` + `.tmp` -> `memory.toml.tmp`).
pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

/// The environment is untrusted: an empty or relative value would put the data next to the current directory.
fn roaming_from_env(value: Option<&OsStr>) -> Option<PathBuf> {
    let dir = PathBuf::from(value?);
    dir.is_absolute().then_some(dir)
}

fn roaming_from_known_folder() -> Option<PathBuf> {
    let raw = unsafe { SHGetKnownFolderPath(&FOLDERID_RoamingAppData, KF_FLAG_DEFAULT, None) }.ok()?;
    if raw.is_null() {
        return None;
    }
    let dir = PathBuf::from(OsString::from_wide(unsafe { raw.as_wide() }));
    unsafe { CoTaskMemFree(Some(raw.0 as *const _)) };
    dir.is_absolute().then_some(dir)
}

/// Per-test directory under the system temp dir, removed on drop.
#[cfg(test)]
pub(crate) struct TempDir(pub PathBuf);

#[cfg(test)]
impl TempDir {
    pub(crate) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("giot-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        TempDir(dir)
    }
}

#[cfg(test)]
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_lives_inside_the_directory() {
        let p = Paths::in_dir(Path::new(r"C:\Users\a\AppData\Roaming\giot"));
        assert_eq!(p.config, Path::new(r"C:\Users\a\AppData\Roaming\giot\config.toml"));
        assert_eq!(p.memory, Path::new(r"C:\Users\a\AppData\Roaming\giot\memory.toml"));
        assert_eq!(p.log, Path::new(r"C:\Users\a\AppData\Roaming\giot\giot.log"));
        assert_eq!(p.skins, Path::new(r"C:\Users\a\AppData\Roaming\giot\skins"));
    }

    #[test]
    fn env_value_must_be_an_absolute_path() {
        assert_eq!(roaming_from_env(None), None);
        assert_eq!(roaming_from_env(Some(OsStr::new(""))), None);
        assert_eq!(roaming_from_env(Some(OsStr::new(r"AppData\Roaming"))), None);
        assert_eq!(roaming_from_env(Some(OsStr::new(r"D:\Roam"))), Some(PathBuf::from(r"D:\Roam")));
    }

    #[test]
    fn known_folder_fallback_finds_roaming_app_data() {
        let dir = roaming_from_known_folder().expect("FOLDERID_RoamingAppData resolves");
        assert!(dir.is_absolute());
        assert!(Paths::resolve().is_some_and(|p| p.dir.ends_with(APP_DIR)));
    }

    #[test]
    fn suffix_extends_the_file_name() {
        assert_eq!(with_suffix(Path::new(r"C:\g\memory.toml"), ".tmp"), Path::new(r"C:\g\memory.toml.tmp"));
        assert_eq!(with_suffix(Path::new("giot.log"), ".1"), Path::new("giot.log.1"));
    }
}
