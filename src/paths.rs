use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
pub const SCRCPY_BIN_NAME: &str = "scrcpy.exe";
#[cfg(not(windows))]
pub const SCRCPY_BIN_NAME: &str = "scrcpy";

#[cfg(windows)]
pub const ADB_BIN_NAME: &str = "adb.exe";
#[cfg(not(windows))]
pub const ADB_BIN_NAME: &str = "adb";

/// Returns the directory containing the running executable.
pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

/// Checks if the app is running in portable mode (bundled `scrcpy/` folder or `portable.flag` next to exe).
pub fn is_portable_mode() -> bool {
    exe_dir()
        .map(|d| d.join("scrcpy").is_dir() || d.join("portable.flag").exists())
        .unwrap_or(false)
}

/// Resolves the path to the config file (`config.json`).
/// In portable mode, stores config next to the executable so the folder stays self-contained.
pub fn config_file_path() -> PathBuf {
    if is_portable_mode() {
        if let Some(dir) = exe_dir() {
            return dir.join("config.json");
        }
    }
    if let Some(proj) = directories::ProjectDirs::from("io", "scrcpydesk", "ScrcpyDesk") {
        let dir = proj.config_dir().to_path_buf();
        let _ = std::fs::create_dir_all(&dir);
        return dir.join("config.json");
    }
    PathBuf::from("config.json")
}

/// Base cache directory for extracted Android app icons and File Manager thumbnails.
pub fn cache_root_dir() -> PathBuf {
    let dir = if is_portable_mode() {
        exe_dir()
            .map(|d| d.join("cache"))
            .unwrap_or_else(|| PathBuf::from("cache"))
    } else if let Some(proj) = directories::ProjectDirs::from("io", "scrcpydesk", "ScrcpyDesk") {
        proj.cache_dir().to_path_buf()
    } else {
        std::env::temp_dir().join("ScrcpyDeskCache")
    };
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Disk cache directory for extracted Android app icons (`<cache>/icons/<package>.png`).
pub fn icon_cache_dir() -> PathBuf {
    let dir = cache_root_dir().join("icons");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Disk cache directory for File Manager image thumbnails (`<cache>/thumbs/<hash>.png`).
pub fn thumb_cache_dir() -> PathBuf {
    let dir = cache_root_dir().join("thumbs");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Default directory for saving screenshots and screen recordings.
pub fn default_capture_dir() -> PathBuf {
    if let Some(user_dirs) = directories::UserDirs::new() {
        if let Some(pics) = user_dirs.picture_dir() {
            return pics.join("ScrcpyDesk");
        }
        return user_dirs.home_dir().join("ScrcpyDesk");
    }
    if let Some(dir) = exe_dir() {
        return dir.join("captures");
    }
    PathBuf::from("captures")
}

/// Resolves an external tool binary (`scrcpy` or `adb`) in priority order:
/// 1. User-configured custom path (if non-empty and exists)
/// 2. Bundled `<exe_dir>/scrcpy/<bin>`
/// 3. Adjacent `<exe_dir>/<bin>`
/// 4. System PATH fallback (`bin_name`)
pub fn resolve_binary(custom_path: &str, bin_name: &str) -> PathBuf {
    let trimmed = custom_path.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.is_file() {
            return p;
        }
        if p.is_dir() {
            let candidate = p.join(bin_name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }

    if let Some(dir) = exe_dir() {
        let bundled = dir.join("scrcpy").join(bin_name);
        if bundled.is_file() {
            return bundled;
        }
        let adjacent = dir.join(bin_name);
        if adjacent.is_file() {
            return adjacent;
        }
    }

    PathBuf::from(bin_name)
}

/// Returns whether a resolved binary path points to the bundled scrcpy folder.
pub fn is_bundled_binary(path: &Path) -> bool {
    if let Some(dir) = exe_dir() {
        return path.starts_with(dir);
    }
    false
}

/// Opens a directory in the OS file manager without blocking.
pub fn open_folder_in_explorer(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("无法创建目录 {}: {}", dir.display(), e))?;
    }

    #[cfg(windows)]
    let res = Command::new("explorer").arg(dir).spawn();

    #[cfg(target_os = "macos")]
    let res = Command::new("open").arg(dir).spawn();

    #[cfg(all(not(windows), not(target_os = "macos")))]
    let res = Command::new("xdg-open").arg(dir).spawn();

    res.map(|_| ())
        .map_err(|e| format!("打开目录失败: {}", e))
}

/// Opens a local file (e.g., downloaded screenshot) with the OS default viewer.
pub fn open_file_in_os(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let res = crate::adb::make_silent_command(Path::new("cmd"))
        .args(["/C", "start", "", &path.to_string_lossy()])
        .spawn();

    #[cfg(target_os = "macos")]
    let res = Command::new("open").arg(path).spawn();

    #[cfg(all(not(windows), not(target_os = "macos")))]
    let res = Command::new("xdg-open").arg(path).spawn();

    res.map(|_| ())
        .map_err(|e| format!("无法打开文件 {}: {}", path.display(), e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_binary_falls_back_to_name_when_custom_missing() {
        let resolved = resolve_binary("/definitely/nonexistent/path/adb", ADB_BIN_NAME);
        assert!(resolved.ends_with(ADB_BIN_NAME));
    }

    #[test]
    fn resolve_binary_accepts_existing_file() {
        let current = std::env::current_exe().unwrap();
        let resolved = resolve_binary(&current.to_string_lossy(), ADB_BIN_NAME);
        assert_eq!(resolved, current);
    }
}
