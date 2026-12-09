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

pub const EMBEDDED_RUNTIME_VERSION: &str = "v5.0.1";

#[cfg(feature = "embed-scrcpy")]
const EMBEDDED_SCRCPY_ZIP: &[u8] = include_bytes!("../dist/scrcpy-runtime.zip");

/// Directory where the single-EXE embedded minimal scrcpy runtime is extracted & cached.
pub fn embedded_runtime_dir() -> PathBuf {
    let base = if let Some(proj) = directories::ProjectDirs::from("io", "scrcpydesk", "ScrcpyDesk") {
        proj.data_local_dir().to_path_buf()
    } else {
        std::env::temp_dir().join("ScrcpyDeskRuntime")
    };
    base.join("runtime").join(EMBEDDED_RUNTIME_VERSION)
}

/// Extracts the embedded minimal scrcpy runtime once on first launch (only active when built with `--features embed-scrcpy`).
pub fn ensure_embedded_runtime() -> Result<Option<PathBuf>, String> {
    #[cfg(feature = "embed-scrcpy")]
    {
        let dir = embedded_runtime_dir();
        let sentinel = dir.join(SCRCPY_BIN_NAME);
        let adb_bin = dir.join(ADB_BIN_NAME);
        let server = dir.join("scrcpy-server");
        let ready_flag = dir.join(".runtime_ready");
        let non_empty = |p: &Path| {
            p.is_file() && p.metadata().map(|m| m.len() > 0).unwrap_or(false)
        };
        if non_empty(&sentinel) && non_empty(&adb_bin) && non_empty(&server) && ready_flag.is_file()
        {
            return Ok(Some(dir));
        }
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("无法创建内置运行库目录: {}", e))?;
        let _ = std::fs::remove_file(&ready_flag);
        let cursor = std::io::Cursor::new(EMBEDDED_SCRCPY_ZIP);
        let mut archive = zip::ZipArchive::new(cursor)
            .map_err(|e| format!("无法读取内置运行库压缩包: {}", e))?;
        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|e| format!("解压内置运行库条目失败: {}", e))?;
            let Some(enclosed) = file.enclosed_name().map(|p| p.to_path_buf()) else {
                continue;
            };
            let out_path = dir.join(enclosed);
            if file.is_dir() {
                let _ = std::fs::create_dir_all(&out_path);
            } else {
                if let Some(parent) = out_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let mut out_file = std::fs::File::create(&out_path)
                    .map_err(|e| format!("写入运行库文件失败 ({}): {}", out_path.display(), e))?;
                std::io::copy(&mut file, &mut out_file)
                    .map_err(|e| format!("解压运行库文件失败 ({}): {}", out_path.display(), e))?;
            }
        }
        let _ = std::fs::write(&ready_flag, EMBEDDED_RUNTIME_VERSION.as_bytes());
        Ok(Some(dir))
    }
    #[cfg(not(feature = "embed-scrcpy"))]
    {
        Ok(None)
    }
}

/// Resolves an external tool binary (`scrcpy` or `adb`) in priority order:
/// 1. User-configured custom path (if non-empty and exists)
/// 2. Bundled `<exe_dir>/scrcpy/<bin>`
/// 3. Adjacent `<exe_dir>/<bin>`
/// 4. Embedded single-EXE extracted runtime `<local_data>/runtime/v5.0.1/<bin>`
/// 5. System PATH fallback (`bin_name`)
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

    let embedded = embedded_runtime_dir().join(bin_name);
    if embedded.is_file() {
        return embedded;
    }

    PathBuf::from(bin_name)
}

/// Returns whether a resolved binary path points to the bundled or embedded scrcpy runtime.
pub fn is_bundled_binary(path: &Path) -> bool {
    if path.starts_with(embedded_runtime_dir()) {
        return true;
    }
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
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let op: Vec<u16> = "open\0".encode_utf16().collect();
        let mut target: Vec<u16> = path.as_os_str().encode_wide().collect();
        target.push(0);
        let hinst = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (hinst as isize) > 32 {
            return Ok(());
        }
        // Fallback to explorer.exe if ShellExecuteW returns an association error
        return Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("无法打开文件 {}: {}", path.display(), e));
    }

    #[cfg(target_os = "macos")]
    {
        return Command::new("open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("无法打开文件 {}: {}", path.display(), e));
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("无法打开文件 {}: {}", path.display(), e))
    }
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
