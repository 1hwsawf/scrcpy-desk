use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceState {
    Online,
    Unauthorized,
    Offline,
    Other,
}

impl DeviceState {
    pub fn from_adb(s: &str) -> Self {
        match s {
            "device" => Self::Online,
            "unauthorized" => Self::Unauthorized,
            "offline" => Self::Offline,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionKind {
    Usb,
    Wifi,
}

impl ConnectionKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Usb => "USB",
            Self::Wifi => "Wi-Fi",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub serial: String,
    pub state: DeviceState,
    pub connection: ConnectionKind,
    pub model: String,
    pub product: String,
    pub android_version: String,
    pub resolution: String,
    pub battery_level: Option<u8>,
    pub is_charging: bool,
    pub wifi_ip: Option<String>,
    pub wifi_ssid: Option<String>,
}

impl DeviceInfo {
    pub fn display_name(&self, alias: Option<&str>) -> String {
        if let Some(a) = alias {
            let trimmed = a.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        if !self.model.is_empty() {
            return self.model.replace('_', " ");
        }
        if !self.product.is_empty() {
            return self.product.clone();
        }
        self.serial.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFileEntry {
    pub name: String,
    pub full_path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub modified: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneNotification {
    pub key: String,
    pub package: String,
    pub title: String,
    pub text: String,
    pub post_time: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    WakeUp,
    Sleep,
    Power,
    Home,
    Back,
}

pub fn make_silent_command(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn run_adb_raw(adb_path: &Path, args: &[&str]) -> Result<Output, String> {
    make_silent_command(adb_path)
        .args(args)
        .output()
        .map_err(|e| format!("无法执行 ADB ({}): {}", adb_path.display(), e))
}

fn run_adb_text(adb_path: &Path, args: &[&str]) -> Result<String, String> {
    let output = run_adb_raw(adb_path, args)?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if output.status.success() {
        Ok(if stdout.is_empty() { stderr } else { stdout })
    } else {
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        Err(if msg.is_empty() {
            format!("ADB 命令执行失败 (退出码 {:?})", output.status.code())
        } else {
            msg
        })
    }
}

pub fn check_version(adb_path: &Path) -> Result<String, String> {
    let text = run_adb_text(adb_path, &["version"])?;
    Ok(text.lines().next().unwrap_or(&text).trim().to_string())
}

pub fn list_devices(adb_path: &Path) -> Result<Vec<DeviceInfo>, String> {
    let raw = run_adb_text(adb_path, &["devices", "-l"])?;
    let mut devices = parse_devices_output(&raw);

    for dev in &mut devices {
        if dev.state == DeviceState::Online {
            enrich_device_metadata(adb_path, dev);
        }
    }

    Ok(devices)
}

fn enrich_device_metadata(adb_path: &Path, dev: &mut DeviceInfo) {
    // Lightweight single-shot property + battery + Wi-Fi IP & SSID query (only runs every 5 min when online!)
    let script = "echo VER=$(getprop ro.build.version.release); \
                  echo MODEL=$(getprop ro.product.model); \
                  echo BRAND=$(getprop ro.product.brand); \
                  echo SIZE=$(wm size 2>/dev/null | tail -n 1); \
                  echo IP=$(ip route 2>/dev/null | grep -m1 'src '); \
                  echo SSID=$(dumpsys wifi 2>/dev/null | grep -m1 'mWifiInfo SSID:' | head -n 1); \
                  dumpsys battery 2>/dev/null | grep -E 'level:|status:' | head -n 4";

    if let Ok(out) = run_adb_text(adb_path, &["-s", &dev.serial, "shell", script]) {
        let mut brand = String::new();
        let mut prop_model = String::new();
        for line in out.lines() {
            let trimmed = line.trim();
            if let Some(v) = trimmed.strip_prefix("VER=") {
                if !v.trim().is_empty() {
                    dev.android_version = format!("Android {}", v.trim());
                }
            } else if let Some(v) = trimmed.strip_prefix("MODEL=") {
                prop_model = v.trim().to_string();
            } else if let Some(v) = trimmed.strip_prefix("BRAND=") {
                brand = v.trim().to_string();
            } else if let Some(v) = trimmed.strip_prefix("SIZE=") {
                if let Some(res) = parse_wm_size(v) {
                    dev.resolution = res;
                }
            } else if let Some(v) = trimmed.strip_prefix("IP=") {
                if let Some(ip) = parse_ip_from_route(v) {
                    dev.wifi_ip = Some(ip);
                }
            } else if let Some(v) = trimmed.strip_prefix("SSID=") {
                if let Some(ssid) = parse_wifi_ssid(v) {
                    dev.wifi_ssid = Some(ssid);
                }
            } else if let Some(v) = trimmed.strip_prefix("level:") {
                if let Ok(lvl) = v.trim().parse::<u8>() {
                    dev.battery_level = Some(lvl.min(100));
                }
            } else if let Some(v) = trimmed.strip_prefix("status:") {
                if let Ok(st) = v.trim().parse::<u8>() {
                    dev.is_charging = st == 2 || st == 5;
                }
            }
        }
        if !prop_model.is_empty() {
            if !brand.is_empty()
                && !prop_model
                    .to_ascii_lowercase()
                    .starts_with(&brand.to_ascii_lowercase())
            {
                let mut chars = brand.chars();
                let cap_brand = match chars.next() {
                    Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                    None => brand,
                };
                dev.model = format!("{} {}", cap_brand, prop_model);
            } else {
                dev.model = prop_model;
            }
        }
    }
}

pub fn parse_wifi_ssid(line: &str) -> Option<String> {
    let idx = line.find("SSID:")?;
    let rest = line[idx + 5..].trim();
    let end = rest.find(',').unwrap_or(rest.len());
    let raw = rest[..end].trim().trim_matches('"').trim();
    if raw.is_empty() || raw == "<unknown ssid>" || raw == "null" {
        None
    } else {
        Some(raw.to_string())
    }
}

pub fn parse_wm_size(line: &str) -> Option<String> {
    let idx = line.rfind(':')?;
    let candidate = line[idx + 1..].trim();
    if candidate.contains('x') && candidate.len() <= 15 {
        Some(candidate.to_string())
    } else {
        None
    }
}

pub fn parse_devices_output(output: &str) -> Vec<DeviceInfo> {
    let mut result = Vec::new();
    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("List of devices") || line.starts_with('*') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(serial) = parts.next() else {
            continue;
        };
        let Some(state_str) = parts.next() else {
            continue;
        };

        let mut model = String::new();
        let mut product = String::new();
        for token in parts {
            if let Some(v) = token.strip_prefix("model:") {
                model = v.to_string();
            } else if let Some(v) = token.strip_prefix("product:") {
                product = v.to_string();
            }
        }

        let is_wifi = serial.contains(':') || serial.contains("_adb-tls-connect");
        let wifi_ip = if serial.contains(':') {
            let candidate = serial.split(':').next().unwrap_or("");
            if is_valid_ipv4(candidate) {
                Some(candidate.to_string())
            } else {
                None
            }
        } else {
            None
        };

        result.push(DeviceInfo {
            serial: serial.to_string(),
            state: DeviceState::from_adb(state_str),
            connection: if is_wifi {
                ConnectionKind::Wifi
            } else {
                ConnectionKind::Usb
            },
            model,
            product,
            android_version: String::new(),
            resolution: String::new(),
            battery_level: None,
            is_charging: false,
            wifi_ip,
            wifi_ssid: None,
        });
    }
    result
}

pub fn get_device_wifi_ip(adb_path: &Path, serial: &str) -> Result<String, String> {
    if let Ok(route_out) = run_adb_text(adb_path, &["-s", serial, "shell", "ip", "route"]) {
        if let Some(ip) = parse_ip_from_route(&route_out) {
            return Ok(ip);
        }
    }
    if let Ok(addr_out) = run_adb_text(
        adb_path,
        &["-s", serial, "shell", "ip", "-f", "inet", "addr", "show", "wlan0"],
    ) {
        if let Some(ip) = parse_ip_from_addr(&addr_out) {
            return Ok(ip);
        }
    }
    Err("未能检测到设备的局域网 Wi-Fi IP，请确认设备已连接至同一 Wi-Fi".to_string())
}

pub fn parse_ip_from_route(output: &str) -> Option<String> {
    for line in output.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        for window in tokens.windows(2) {
            if window[0] == "src" && is_valid_ipv4(window[1]) && !window[1].starts_with("127.") {
                return Some(window[1].to_string());
            }
        }
    }
    None
}

pub fn parse_ip_from_addr(output: &str) -> Option<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("inet ") {
            if let Some(cidr) = rest.split_whitespace().next() {
                if let Some(ip) = cidr.split('/').next() {
                    if is_valid_ipv4(ip) && !ip.starts_with("127.") {
                        return Some(ip.to_string());
                    }
                }
            }
        }
    }
    None
}

fn is_valid_ipv4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| p.parse::<u8>().is_ok())
}

pub fn enable_tcpip_and_connect(
    adb_path: &Path,
    serial: &str,
    port: u16,
) -> Result<String, String> {
    let ip = get_device_wifi_ip(adb_path, serial)?;
    let port_str = port.to_string();
    run_adb_text(adb_path, &["-s", serial, "tcpip", &port_str])?;
    std::thread::sleep(std::time::Duration::from_millis(1200));
    let target = format!("{}:{}", ip, port);
    connect_wireless(adb_path, &target)?;
    Ok(target)
}

pub fn connect_wireless(adb_path: &Path, address: &str) -> Result<String, String> {
    let addr = normalize_address(address)?;
    let out = run_adb_text(adb_path, &["connect", &addr])?;
    let lower = out.to_ascii_lowercase();
    if lower.contains("connected to") || lower.contains("already connected") {
        Ok(addr)
    } else {
        Err(format!("无线连接失败: {}", out))
    }
}

pub fn pair_wireless(adb_path: &Path, address: &str, code: &str) -> Result<String, String> {
    let addr = address.trim();
    let pairing_code = code.trim();
    if addr.is_empty() || !addr.contains(':') {
        return Err("请输入完整的配对地址（格式：IP:配对端口）".to_string());
    }
    if pairing_code.is_empty() {
        return Err("请输入 6 位无线调试配对码".to_string());
    }
    let out = run_adb_text(adb_path, &["pair", addr, pairing_code])?;
    let lower = out.to_ascii_lowercase();
    if lower.contains("successfully paired") {
        Ok(out)
    } else {
        Err(format!("无线配对失败: {}", out))
    }
}

pub fn disconnect_wireless(adb_path: &Path, serial: &str) -> Result<String, String> {
    run_adb_text(adb_path, &["disconnect", serial])
}

pub fn normalize_address(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("请输入设备 IP 地址".to_string());
    }
    if trimmed.contains(':') {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{}:5555", trimmed))
    }
}

#[derive(Debug, Clone)]
pub enum PreviewCapture {
    Frame {
        width: usize,
        height: usize,
        rgba: Vec<u8>,
    },
    ScreenOff,
}

/// Detects whether a captured RGBA frame is effectively pitch-black (phone screen off/asleep).
pub fn is_black_screen_rgba(rgba: &[u8]) -> bool {
    if rgba.len() < 4 {
        return true;
    }
    let pixel_count = rgba.len() / 4;
    let mut sum_luma = 0.0_f64;
    let mut dark_pixels = 0usize;
    // Sample every pixel (thumbnail is already small ~260x480)
    for px in rgba.chunks_exact(4) {
        let luma = 0.299 * (px[0] as f64) + 0.587 * (px[1] as f64) + 0.114 * (px[2] as f64);
        sum_luma += luma;
        if luma < 14.0 {
            dark_pixels += 1;
        }
    }
    let avg_luma = sum_luma / (pixel_count as f64);
    let dark_ratio = (dark_pixels as f64) / (pixel_count as f64);
    avg_luma < 6.5 && dark_ratio > 0.96
}

/// Captures a lightweight downscaled RGBA thumbnail of the phone screen for the 10-second live preview.
/// Returns `PreviewCapture::ScreenOff` when the screen is pitch black so the previous bright frame is kept.
pub fn capture_preview_rgba(adb_path: &Path, serial: &str) -> Result<PreviewCapture, String> {
    let output = run_adb_raw(adb_path, &["-s", serial, "exec-out", "screencap", "-p"])?;
    if !output.status.success() || output.stdout.len() < 16 {
        return Err("截屏预览失败".to_string());
    }
    let img = image::load_from_memory(&output.stdout)
        .map_err(|e| format!("解析截屏失败: {}", e))?;
    let thumb = img.resize(260, 480, image::imageops::FilterType::Triangle);
    let rgba = thumb.to_rgba8();
    let w = rgba.width() as usize;
    let h = rgba.height() as usize;
    let raw = rgba.into_raw();
    if is_black_screen_rgba(&raw) {
        return Ok(PreviewCapture::ScreenOff);
    }
    Ok(PreviewCapture::Frame {
        width: w,
        height: h,
        rgba: raw,
    })
}

pub fn take_screenshot(
    adb_path: &Path,
    serial: &str,
    capture_dir: &Path,
    device_label: &str,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(capture_dir)
        .map_err(|e| format!("无法创建截图目录: {}", e))?;

    let output = run_adb_raw(adb_path, &["-s", serial, "exec-out", "screencap", "-p"])?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "截屏命令执行失败".to_string()
        } else {
            err
        });
    }
    if output.stdout.len() < 8 || &output.stdout[0..8] != b"\x89PNG\r\n\x1a\n" {
        return Err("截屏数据异常（设备可能处于保护界面）".to_string());
    }

    let safe_label = sanitize_filename(device_label);
    let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let filename = format!("screenshot_{}_{}.png", safe_label, ts);
    let dest = capture_dir.join(filename);
    std::fs::write(&dest, &output.stdout)
        .map_err(|e| format!("保存截图失败: {}", e))?;
    Ok(dest)
}

pub fn install_apk(adb_path: &Path, serial: &str, apk_path: &Path) -> Result<String, String> {
    let path_str = apk_path.to_string_lossy();
    let out = run_adb_text(adb_path, &["-s", serial, "install", "-r", &path_str])?;
    if out.contains("Success") {
        Ok(out)
    } else {
        Err(format!("安装失败: {}", out))
    }
}

pub fn push_file(
    adb_path: &Path,
    serial: &str,
    local_path: &Path,
    remote_dir: &str,
) -> Result<String, String> {
    let local_str = local_path.to_string_lossy();
    let remote = if remote_dir.trim().is_empty() {
        "/sdcard/Download"
    } else {
        remote_dir.trim()
    };
    run_adb_text(adb_path, &["-s", serial, "push", &local_str, remote])
}

pub fn pull_file(
    adb_path: &Path,
    serial: &str,
    remote_path: &str,
    local_dest: &Path,
) -> Result<String, String> {
    let dest_str = local_dest.to_string_lossy();
    run_adb_text(adb_path, &["-s", serial, "pull", remote_path, &dest_str])
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn list_remote_dir(
    adb_path: &Path,
    serial: &str,
    remote_dir: &str,
) -> Result<Vec<RemoteFileEntry>, String> {
    let norm = normalize_remote_path(remote_dir);
    let cmd = format!("ls -la {}", shell_quote(&norm));
    let raw = run_adb_text(adb_path, &["-s", serial, "shell", &cmd])?;
    Ok(parse_ls_output(&raw, &norm))
}

pub fn make_remote_dir(adb_path: &Path, serial: &str, remote_dir: &str) -> Result<String, String> {
    let cmd = format!("mkdir -p {}", shell_quote(remote_dir));
    run_adb_text(adb_path, &["-s", serial, "shell", &cmd])
}

pub fn delete_remote_path(adb_path: &Path, serial: &str, remote_path: &str) -> Result<String, String> {
    let cmd = format!("rm -rf {}", shell_quote(remote_path));
    run_adb_text(adb_path, &["-s", serial, "shell", &cmd])
}

pub fn rename_remote_path(
    adb_path: &Path,
    serial: &str,
    old_path: &str,
    new_path: &str,
) -> Result<String, String> {
    let cmd = format!("mv {} {}", shell_quote(old_path), shell_quote(new_path));
    run_adb_text(adb_path, &["-s", serial, "shell", &cmd])
}

pub fn is_image_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".webp")
}

/// Fetches and caches a compact Windows-Explorer-style thumbnail (max 148x108) for a remote image file.
pub fn fetch_remote_thumbnail(
    adb_path: &Path,
    serial: &str,
    remote_path: &str,
    size_bytes: u64,
    cache_dir: &Path,
) -> Result<(usize, usize, Vec<u8>), String> {
    // Skip giant raw images > 24MB to keep Wi-Fi snappy
    if size_bytes > 24 * 1024 * 1024 {
        return Err("图片过大，跳过缩略图".to_string());
    }
    let _ = std::fs::create_dir_all(cache_dir);
    let key_hash = stable_hash(&format!("{}|{}|{}", serial, remote_path, size_bytes));
    let cache_path = cache_dir.join(format!("{:016x}.png", key_hash));

    if cache_path.is_file() {
        if let Ok(img) = image::open(&cache_path) {
            let rgba = img.to_rgba8();
            return Ok((rgba.width() as usize, rgba.height() as usize, rgba.into_raw()));
        }
    }

    // Stream file bytes directly via `adb exec-out cat`
    let cat_cmd = format!("cat {}", shell_quote(remote_path));
    let out = run_adb_raw(adb_path, &["-s", serial, "exec-out", &cat_cmd])?;
    if !out.status.success() || out.stdout.len() < 16 {
        return Err("读取远程图片失败".to_string());
    }

    let img = image::load_from_memory(&out.stdout)
        .map_err(|e| format!("解码缩略图失败: {}", e))?;
    let thumb = img.thumbnail(148, 108);
    let _ = thumb.save(&cache_path);
    let rgba = thumb.to_rgba8();
    Ok((rgba.width() as usize, rgba.height() as usize, rgba.into_raw()))
}

/// Loads a previously extracted app icon PNG from disk cache if available.
pub fn load_cached_icon_rgba(cache_dir: &Path, package: &str) -> Option<(usize, usize, Vec<u8>)> {
    let path = icon_cache_file(cache_dir, package);
    if !path.is_file() {
        return None;
    }
    let img = image::open(&path).ok()?;
    let rgba = img.to_rgba8();
    Some((rgba.width() as usize, rgba.height() as usize, rgba.into_raw()))
}

pub fn icon_cache_file(cache_dir: &Path, package: &str) -> PathBuf {
    let safe_pkg: String = package
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    cache_dir.join(format!("{}.png", safe_pkg))
}

/// Scores an APK ZIP entry path to find the best raster app launcher icon (PNG/WebP/JPG).
pub fn score_apk_icon_entry(path: &str) -> Option<i32> {
    let lower = path.to_ascii_lowercase();
    if !(lower.ends_with(".png") || lower.ends_with(".webp") || lower.ends_with(".jpg")) {
        return None;
    }
    if lower.ends_with(".9.png")
        || lower.contains("background")
        || lower.contains("monochrome")
        || lower.contains("notification")
        || lower.contains("splash")
        || lower.contains("banner")
        || lower.contains("ic_stat")
    {
        return None;
    }
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    let mut score = 0i32;

    if filename.starts_with("ic_launcher_round.") {
        score += 120;
    } else if filename.starts_with("ic_launcher.") {
        score += 115;
    } else if filename.contains("ic_launcher") && !filename.contains("foreground") {
        score += 95;
    } else if filename.starts_with("app_icon.") || filename.starts_with("icon.") {
        score += 85;
    } else if filename.contains("launcher") && !filename.contains("foreground") {
        score += 75;
    } else if filename.contains("ic_launcher_foreground") {
        score += 45;
    } else {
        return None;
    }

    if lower.contains("mipmap") {
        score += 30;
    } else if lower.contains("drawable") {
        score += 15;
    }

    if lower.contains("xxxhdpi") {
        score += 50;
    } else if lower.contains("xxhdpi") {
        score += 40;
    } else if lower.contains("xhdpi") {
        score += 30;
    } else if lower.contains("hdpi") {
        score += 20;
    } else if lower.contains("mdpi") {
        score += 10;
    }

    Some(score)
}

/// Extracts an app's real icon from its installed APK on the phone and caches it on PC disk.
/// Fast path uses device-side `unzip -l` / `unzip -p` (~15KB over Wi-Fi); falls back to pulling
/// small APKs (<36MB) into temp and reading with Rust's `zip` crate.
pub fn extract_and_cache_app_icon(
    adb_path: &Path,
    serial: &str,
    package: &str,
    cache_dir: &Path,
) -> Result<(usize, usize, Vec<u8>), String> {
    let _ = std::fs::create_dir_all(cache_dir);
    let cache_path = icon_cache_file(cache_dir, package);
    if let Some(hit) = load_cached_icon_rgba(cache_dir, package) {
        return Ok(hit);
    }

    // 1. Resolve APK paths on Android device
    let pm_out = run_adb_text(adb_path, &["-s", serial, "shell", "pm", "path", package])?;
    let apk_paths: Vec<String> = pm_out
        .lines()
        .filter_map(|l| l.trim().strip_prefix("package:").map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();
    if apk_paths.is_empty() {
        return Err("未找到安装包路径".to_string());
    }
    // Prefer base.apk first
    let apk_path = apk_paths
        .iter()
        .find(|p| p.ends_with("base.apk"))
        .unwrap_or(&apk_paths[0]);

    // 2. Fast path: inspect APK entries on device via `unzip -l` and stream only the best icon entry!
    let list_cmd = format!("unzip -l {} 2>/dev/null", shell_quote(apk_path));
    if let Ok(list_out) = run_adb_text(adb_path, &["-s", serial, "shell", &list_cmd]) {
        let best_entry = list_out
            .lines()
            .filter_map(|line| {
                let entry = line.split_whitespace().last()?;
                let sc = score_apk_icon_entry(entry)?;
                Some((sc, entry.to_string()))
            })
            .max_by_key(|(sc, _)| *sc)
            .map(|(_, e)| e);

        if let Some(entry_name) = best_entry {
            let extract_cmd = format!(
                "unzip -p {} {}",
                shell_quote(apk_path),
                shell_quote(&entry_name)
            );
            if let Ok(raw) = run_adb_raw(adb_path, &["-s", serial, "exec-out", &extract_cmd]) {
                if raw.status.success() && raw.stdout.len() > 32 {
                    if let Ok(img) = image::load_from_memory(&raw.stdout) {
                        return save_resized_icon(&img, &cache_path);
                    }
                }
            }
        }
    }

    // 3. Fallback when Android lacks `unzip`: check APK size (< 36 MB), pull to temp, inspect via Rust `zip`
    let size_cmd = format!("stat -c %s {} 2>/dev/null", shell_quote(apk_path));
    let apk_bytes = run_adb_text(adb_path, &["-s", serial, "shell", &size_cmd])
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    if apk_bytes == 0 || apk_bytes > 36 * 1024 * 1024 {
        return Err("跳过超大 APK 的整包拉取".to_string());
    }

    let tmp_apk = std::env::temp_dir().join(format!(
        "scrcpydesk_icon_{:016x}.apk",
        stable_hash(&format!("{}|{}", serial, package))
    ));
    let pull_res = pull_file(adb_path, serial, apk_path, &tmp_apk);
    if pull_res.is_err() {
        let _ = std::fs::remove_file(&tmp_apk);
        return Err("拉取 APK 失败".to_string());
    }

    let extracted = extract_icon_from_local_apk(&tmp_apk, &cache_path);
    let _ = std::fs::remove_file(&tmp_apk);
    extracted
}

fn extract_icon_from_local_apk(
    apk_file: &Path,
    cache_path: &Path,
) -> Result<(usize, usize, Vec<u8>), String> {
    let file = std::fs::File::open(apk_file).map_err(|e| format!("打开 APK 失败: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("解析 APK 失败: {}", e))?;

    let mut best: Option<(i32, usize)> = None;
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            if let Some(sc) = score_apk_icon_entry(entry.name()) {
                if best.map(|(bsc, _)| sc > bsc).unwrap_or(true) {
                    best = Some((sc, i));
                }
            }
        }
    }

    let (_, best_idx) = best.ok_or_else(|| "APK 中未找到位图启动图标".to_string())?;
    let mut entry = archive
        .by_index(best_idx)
        .map_err(|e| format!("读取图标条目失败: {}", e))?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut entry, &mut bytes)
        .map_err(|e| format!("读取图标字节失败: {}", e))?;

    let img = image::load_from_memory(&bytes).map_err(|e| format!("解码应用图标失败: {}", e))?;
    save_resized_icon(&img, cache_path)
}

fn save_resized_icon(
    img: &image::DynamicImage,
    cache_path: &Path,
) -> Result<(usize, usize, Vec<u8>), String> {
    let resized = img.resize_exact(88, 88, image::imageops::FilterType::Lanczos3);
    let _ = resized.save(cache_path);
    let rgba = resized.to_rgba8();
    Ok((rgba.width() as usize, rgba.height() as usize, rgba.into_raw()))
}

fn stable_hash(input: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in input.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn normalize_remote_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return "/sdcard".to_string();
    }
    let clean = trimmed.trim_end_matches('/');
    if clean.is_empty() {
        "/".to_string()
    } else {
        clean.to_string()
    }
}

pub fn parent_remote_path(path: &str) -> String {
    let clean = normalize_remote_path(path);
    if clean == "/" || clean == "/sdcard" {
        return "/sdcard".to_string();
    }
    match clean.rfind('/') {
        Some(0) | None => "/sdcard".to_string(),
        Some(idx) => clean[..idx].to_string(),
    }
}

pub fn parse_ls_output(output: &str, base_dir: &str) -> Vec<RemoteFileEntry> {
    let mut entries = Vec::new();
    let base = base_dir.trim_end_matches('/');

    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("total ") {
            continue;
        }
        let first = line.chars().next().unwrap_or('-');
        if !matches!(first, 'd' | '-' | 'l') {
            continue;
        }
        let is_dir = first == 'd' || first == 'l';

        // Standard toybox `ls -la`: perms links owner group size YYYY-MM-DD HH:MM name...
        let mut parts = line.split_whitespace();
        let _perms = parts.next();
        let _links = parts.next();
        let _owner = parts.next();
        let _group = parts.next();
        let Some(size_str) = parts.next() else {
            continue;
        };
        let Some(date_part) = parts.next() else {
            continue;
        };
        let Some(time_part) = parts.next() else {
            continue;
        };

        // Locate name after time_part while preserving spaces in filenames
        let modified = format!("{} {}", date_part, time_part);
        let Some(time_idx) = line.find(time_part) else {
            continue;
        };
        let raw_name = line[time_idx + time_part.len()..].trim();
        let name = if first == 'l' {
            raw_name.split(" -> ").next().unwrap_or(raw_name).trim()
        } else {
            raw_name
        };

        if name.is_empty() || name == "." || name == ".." {
            continue;
        }

        let size_bytes = size_str.parse::<u64>().unwrap_or(0);
        let full_path = if base.is_empty() {
            format!("/{}", name)
        } else {
            format!("{}/{}", base, name)
        };

        entries.push(RemoteFileEntry {
            name: name.to_string(),
            full_path,
            is_dir,
            size_bytes,
            modified,
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries
}

/// Polls active user notifications from the Android device via `dumpsys notification --noredact`.
pub fn fetch_active_notifications(
    adb_path: &Path,
    serial: &str,
) -> Result<Vec<PhoneNotification>, String> {
    let raw = run_adb_text(
        adb_path,
        &["-s", serial, "shell", "dumpsys", "notification", "--noredact"],
    )?;
    Ok(parse_notifications_output(&raw))
}

pub fn parse_notifications_output(output: &str) -> Vec<PhoneNotification> {
    let mut list = Vec::new();
    let mut cur_key: Option<String> = None;
    let mut cur_pkg = String::new();
    let mut cur_title = String::new();
    let mut cur_text = String::new();
    let mut cur_time = String::new();
    let mut is_ongoing = false;

    let flush = |list: &mut Vec<PhoneNotification>,
                 cur_key: &mut Option<String>,
                 cur_pkg: &mut String,
                 cur_title: &mut String,
                 cur_text: &mut String,
                 cur_time: &mut String,
                 is_ongoing: &mut bool| {
        if let Some(key) = cur_key.take() {
            let skip_pkg = cur_pkg.is_empty()
                || cur_pkg == "android"
                || cur_pkg == "com.android.systemui"
                || cur_pkg == "com.android.providers.downloads"
                || cur_pkg == "com.miui.securitycenter"
                || cur_pkg == "com.xiaomi.xmsf";
            if !*is_ongoing && !skip_pkg && (!cur_title.is_empty() || !cur_text.is_empty()) {
                list.push(PhoneNotification {
                    key,
                    package: cur_pkg.clone(),
                    title: cur_title.clone(),
                    text: cur_text.clone(),
                    post_time: cur_time.clone(),
                });
            }
        }
        cur_pkg.clear();
        cur_title.clear();
        cur_text.clear();
        cur_time.clear();
        *is_ongoing = false;
    };

    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.starts_with("NotificationRecord(") {
            flush(
                &mut list,
                &mut cur_key,
                &mut cur_pkg,
                &mut cur_title,
                &mut cur_text,
                &mut cur_time,
                &mut is_ongoing,
            );
            if let Some(pkg_idx) = line.find("pkg=") {
                let rest = &line[pkg_idx + 4..];
                cur_pkg = rest.split_whitespace().next().unwrap_or("").to_string();
            }
            if let Some(key_idx) = line.find("key=") {
                let rest = &line[key_idx + 4..];
                let key = rest
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_end_matches(':');
                if !key.is_empty() {
                    cur_key = Some(key.to_string());
                }
            }
        } else if cur_key.is_some() {
            if line.contains("FLAG_ONGOING_EVENT") || line.contains("FLAG_FOREGROUND_SERVICE") {
                is_ongoing = true;
            } else if let Some(rest) = line.strip_prefix("postTime=") {
                cur_time = rest.split_whitespace().next().unwrap_or("").to_string();
            } else if line.contains("android.title=") {
                if let Some(val) = extract_notification_extra(line, "android.title=") {
                    cur_title = val;
                }
            } else if line.contains("android.text=") {
                if let Some(val) = extract_notification_extra(line, "android.text=") {
                    cur_text = val;
                }
            }
        }
    }

    flush(
        &mut list,
        &mut cur_key,
        &mut cur_pkg,
        &mut cur_title,
        &mut cur_text,
        &mut cur_time,
        &mut is_ongoing,
    );

    list
}

fn extract_notification_extra(line: &str, marker: &str) -> Option<String> {
    let idx = line.find(marker)?;
    let rest = line[idx + marker.len()..].trim();
    // Format is often `String (hello world)` or `SpannableString (hello world)` or plain text
    let val = if let Some(paren_start) = rest.find('(') {
        if let Some(paren_end) = rest.rfind(')') {
            if paren_end > paren_start {
                rest[paren_start + 1..paren_end].trim()
            } else {
                rest
            }
        } else {
            rest
        }
    } else {
        rest
    };
    if val.is_empty() || val == "null" {
        None
    } else {
        Some(val.chars().take(120).collect())
    }
}

pub fn send_key_action(adb_path: &Path, serial: &str, action: KeyAction) -> Result<(), String> {
    let code = match action {
        KeyAction::WakeUp => "224",
        KeyAction::Sleep => "223",
        KeyAction::Power => "26",
        KeyAction::Home => "3",
        KeyAction::Back => "4",
    };
    run_adb_text(adb_path, &["-s", serial, "shell", "input", "keyevent", code]).map(|_| ())
}

pub fn restart_server(adb_path: &Path) -> Result<String, String> {
    let _ = run_adb_text(adb_path, &["kill-server"]);
    run_adb_text(adb_path, &["start-server"])
}

pub fn list_installed_packages(adb_path: &Path, serial: &str) -> Result<Vec<String>, String> {
    let out = run_adb_text(adb_path, &["-s", serial, "shell", "pm", "list", "packages", "-3"])?;
    let mut pkgs: Vec<String> = out
        .lines()
        .filter_map(|line| line.trim().strip_prefix("package:").map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();
    pkgs.sort();
    pkgs.dedup();
    Ok(pkgs)
}

pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "device".to_string()
    } else {
        trimmed.chars().take(32).collect()
    }
}

pub fn format_file_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wifi_ssid_and_ls_entries() {
        let wifi = "mWifiInfo SSID: \"Home_5G\", BSSID: aa:bb:cc:dd";
        assert_eq!(parse_wifi_ssid(wifi).as_deref(), Some("Home_5G"));

        let ls = "\
total 24
drwxrwx--- 3 root sdcard_rw 4096 2026-12-02 10:20 WeChat Files
-rw-rw---- 1 root sdcard_rw 13456789 2026-12-02 11:05 bilibili_v8.apk
";
        let entries = parse_ls_output(ls, "/sdcard/Download");
        assert_eq!(entries.len(), 2);
        assert!(entries[0].is_dir);
        assert_eq!(entries[0].name, "WeChat Files");
        assert_eq!(entries[0].full_path, "/sdcard/Download/WeChat Files");
        assert!(!entries[1].is_dir);
        assert_eq!(entries[1].name, "bilibili_v8.apk");
        assert_eq!(entries[1].size_bytes, 13456789);
    }

    #[test]
    fn parses_active_user_notifications_and_skips_ongoing() {
        let dump = "\
  NotificationRecord(0x111 pkg=com.tencent.mm user=UserHandle{0} id=1 tag=null key=0|com.tencent.mm|1|null|10200: Notification(channel=msg))
      postTime=1733140000123
      extras={
        android.title=String (张三)
        android.text=String (晚上一起吃饭吗？)
      }
  NotificationRecord(0x222 pkg=com.android.systemui user=UserHandle{0} id=2 key=0|com.android.systemui|2|null|1000: Notification(flags=FLAG_ONGOING_EVENT))
      extras={
        android.title=String (USB 调试已连接)
      }
";
        let notifs = parse_notifications_output(dump);
        assert_eq!(notifs.len(), 1);
        assert_eq!(notifs[0].package, "com.tencent.mm");
        assert_eq!(notifs[0].title, "张三");
        assert_eq!(notifs[0].text, "晚上一起吃饭吗？");
    }

    #[test]
    fn parses_usb_wifi_and_unauthorized_devices() {
        let sample = "\
List of devices attached
R5CW30ABCDE            device product:dm1qxxx model:SM_S9110 device:dm1q transport_id:1
192.168.1.42:5555      device product:husky model:Pixel_8_Pro device:husky transport_id:2
FA81B0309999           unauthorized transport_id:3
";
        let list = parse_devices_output(sample);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].connection, ConnectionKind::Usb);
        assert_eq!(list[1].connection, ConnectionKind::Wifi);
        assert_eq!(list[1].wifi_ip.as_deref(), Some("192.168.1.42"));
        assert_eq!(list[2].state, DeviceState::Unauthorized);
    }

    #[test]
    fn detects_black_screen_vs_bright_preview() {
        let pitch_black = vec![0u8, 0, 0, 255].repeat(200);
        assert!(is_black_screen_rgba(&pitch_black));

        let bright = vec![45u8, 120, 240, 255].repeat(200);
        assert!(!is_black_screen_rgba(&bright));
    }

    #[test]
    fn scores_highest_res_apk_launcher_icon() {
        let low = score_apk_icon_entry("res/mipmap-mdpi-v4/ic_launcher.png").unwrap();
        let high = score_apk_icon_entry("res/mipmap-xxxhdpi-v4/ic_launcher_round.webp").unwrap();
        assert!(high > low);
        assert!(score_apk_icon_entry("res/drawable-xxhdpi/ic_launcher_background.png").is_none());
        assert!(score_apk_icon_entry("res/drawable/bg.9.png").is_none());
    }

    #[test]
    fn matches_supported_image_extensions() {
        assert!(is_image_filename("Screenshot_1452.PNG"));
        assert!(is_image_filename("photo.jpg"));
        assert!(is_image_filename("wallpaper.webp"));
        assert!(!is_image_filename("app.apk"));
    }
}
