use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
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

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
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

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RemoteFileEntry {
    pub name: String,
    pub full_path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub modified: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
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
    Recents,
    VolumeUp,
    VolumeDown,
    Mute,
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    ExpandNotif,
    CollapseNotif,
    Rotate,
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

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct MdnsService {
    pub instance: String,
    pub service_type: String,
    pub address: String,
}

/// Discovers active Android 11+ wireless debugging mDNS services (`_adb-tls-pairing._tcp` and `_adb-tls-connect._tcp`).
pub fn mdns_discover_services(adb_path: &Path) -> Result<Vec<MdnsService>, String> {
    let raw = run_adb_text(adb_path, &["mdns", "services"])?;
    Ok(parse_mdns_services(&raw))
}

pub fn parse_mdns_services(output: &str) -> Vec<MdnsService> {
    let mut services = Vec::new();
    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("List of discovered") {
            continue;
        }
        // Standard `adb mdns services` line:
        // `<instance>\t<service_type>\t<ip:port>`
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 {
            let instance = parts[0].to_string();
            let service_type = parts[1].to_string();
            let address = parts[2].to_string();
            if address.contains(':') {
                services.push(MdnsService {
                    instance,
                    service_type,
                    address,
                });
            }
        }
    }
    services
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

#[allow(dead_code)]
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

/// Installs an APK file already located on the Android device (e.g. `/sdcard/Download/app.apk`).
/// Copies to `/data/local/tmp` first to avoid Android 11+ SELinux denials on `/sdcard`.
pub fn install_remote_apk(adb_path: &Path, serial: &str, remote_path: &str) -> Result<String, String> {
    let tmp = "/data/local/tmp/_scrcpy_desk_install.apk";
    let cmd = format!(
        "cp {} {} && pm install -r {}; RC=$?; rm -f {}; exit $RC",
        shell_quote(remote_path),
        tmp,
        tmp,
        tmp
    );
    let out = run_adb_text(adb_path, &["-s", serial, "shell", &cmd])?;
    if out.contains("Success") {
        Ok(out)
    } else {
        Err(format!("安装失败: {}", out))
    }
}

/// Ensures the Android display & SurfaceFlinger are awake before starting Physical Mirror
/// or Virtual Display, preventing a black screen when the phone screen was turned off.
/// Uses idempotent `KEYCODE_WAKEUP` (never turns off an already-awake screen).
pub fn ensure_screen_awake(adb_path: &Path, serial: &str) {
    let check_cmd = "dumpsys power 2>/dev/null | grep -E 'mWakefulness=|Display Power: state=' | head -n 4";
    let was_asleep = run_adb_text(adb_path, &["-s", serial, "shell", check_cmd])
        .map(|out| {
            let lower = out.to_ascii_lowercase();
            lower.contains("asleep")
                || lower.contains("dozing")
                || lower.contains("state=off")
                || lower.contains("state=doze")
        })
        .unwrap_or(true);

    if was_asleep {
        let _ = run_adb_text(
            adb_path,
            &[
                "-s",
                serial,
                "shell",
                "input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard 2>/dev/null",
            ],
        );
        std::thread::sleep(std::time::Duration::from_millis(220));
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

pub(crate) fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn is_protected_remote_path(remote_path: &str) -> bool {
    let norm = normalize_remote_path(remote_path);
    matches!(
        norm.as_str(),
        "/" | "/sdcard" | "/storage" | "/storage/emulated" | "/storage/emulated/0" | "/system" | "/data" | "/vendor" | "/proc" | "/dev"
    )
}

pub fn list_remote_dir(
    adb_path: &Path,
    serial: &str,
    remote_dir: &str,
) -> Result<Vec<RemoteFileEntry>, String> {
    let norm = normalize_remote_path(remote_dir);
    let cmd = format!("ls -la -- {}", shell_quote(&norm));
    let raw = run_adb_text(adb_path, &["-s", serial, "shell", &cmd])?;
    Ok(parse_ls_output(&raw, &norm))
}

pub fn make_remote_dir(adb_path: &Path, serial: &str, remote_dir: &str) -> Result<String, String> {
    let norm = normalize_remote_path(remote_dir);
    if norm.contains('\0') || norm.contains('\n') || norm.contains('\r') {
        return Err("目录路径包含非法控制字符".to_string());
    }
    let cmd = format!("mkdir -p -- {}", shell_quote(&norm));
    run_adb_text(adb_path, &["-s", serial, "shell", &cmd])
}

pub fn delete_remote_path(adb_path: &Path, serial: &str, remote_path: &str) -> Result<String, String> {
    let norm = normalize_remote_path(remote_path);
    if is_protected_remote_path(&norm) {
        return Err(format!("安全保护：禁止删除系统或存储根目录 ({})", norm));
    }
    if norm.contains('\0') || norm.contains('\n') || norm.contains('\r') {
        return Err("路径包含非法控制字符".to_string());
    }
    let cmd = format!("rm -rf -- {}", shell_quote(&norm));
    run_adb_text(adb_path, &["-s", serial, "shell", &cmd])
}

pub fn rename_remote_path(
    adb_path: &Path,
    serial: &str,
    old_path: &str,
    new_path: &str,
) -> Result<String, String> {
    let norm_old = normalize_remote_path(old_path);
    let norm_new = normalize_remote_path(new_path);
    if norm_old.contains('\0') || norm_old.contains('\n') || norm_old.contains('\r') {
        return Err("原路径包含非法控制字符".to_string());
    }
    if is_protected_remote_path(&norm_old) || is_protected_remote_path(&norm_new) {
        return Err("安全保护：禁止重命名系统或存储根目录".to_string());
    }
    let new_leaf = norm_new.rsplit('/').next().unwrap_or("").trim();
    if new_leaf.is_empty()
        || new_leaf.len() > 255
        || new_leaf == "."
        || new_leaf == ".."
        || new_leaf.contains('\\')
        || new_leaf.chars().any(|c| c.is_control())
    {
        return Err("无效的新文件名".to_string());
    }
    if norm_old == norm_new {
        return Ok(String::new());
    }
    let cmd = format!("mv -- {} {}", shell_quote(&norm_old), shell_quote(&norm_new));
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

/// Delegates to the universal remote byte-range ZIP + binary AXML + resources.arsc extractor
/// in `crate::apk_icon` (handles Split APKs, >200MB APKs, obfuscated resource names, and Adaptive Icons).
pub fn extract_and_cache_app_icon(
    adb_path: &Path,
    serial: &str,
    package: &str,
    cache_dir: &Path,
) -> Result<(usize, usize, Vec<u8>), String> {
    crate::apk_icon::extract_and_cache_app_icon(adb_path, serial, package, cache_dir)
}

/// Removes cached local icon and thumbnail PNG files and returns total removed count.
pub fn clear_cache_dirs(icon_dir: &Path, thumb_dir: &Path) -> usize {
    let mut removed = 0usize;
    for dir in [icon_dir, thumb_dir] {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for ent in entries.flatten() {
                if ent.path().is_file() && std::fs::remove_file(ent.path()).is_ok() {
                    removed += 1;
                }
            }
        }
    }
    removed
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
        let mut is_dir = first == 'd' || first == 'l';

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

        // Locate name after date+time pair while preserving spaces in filenames
        let modified = format!("{} {}", date_part, time_part);
        let after_ts = if let Some(dt_idx) = line.find(&modified) {
            &line[dt_idx + modified.len()..]
        } else if let Some(d_idx) = line.find(date_part) {
            let rest = &line[d_idx + date_part.len()..];
            if let Some(t_idx) = rest.find(time_part) {
                &rest[t_idx + time_part.len()..]
            } else {
                continue;
            }
        } else {
            continue;
        };
        let raw_name = after_ts.trim();
        let name = if first == 'l' {
            let (link_name, target) = raw_name
                .split_once(" -> ")
                .map(|(l, t)| (l.trim(), t.trim()))
                .unwrap_or((raw_name, ""));
            if !target.ends_with('/') {
                let check = target.rsplit('/').next().unwrap_or(link_name).to_ascii_lowercase();
                if matches!(
                    check.rsplit('.').next(),
                    Some(
                        "jpg" | "jpeg" | "png" | "webp" | "gif" | "heic" | "mp4" | "mov" | "mkv"
                        | "mp3" | "wav" | "flac" | "m4a" | "aac" | "apk" | "zip" | "7z" | "rar"
                        | "pdf" | "txt" | "md" | "log" | "json" | "xml" | "csv" | "doc" | "docx"
                        | "xls" | "xlsx" | "ppt" | "pptx"
                    )
                ) {
                    is_dir = false;
                }
            }
            link_name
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
                cur_time = format_notification_post_time(rest.split_whitespace().next().unwrap_or(""));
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

fn format_notification_post_time(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Ok(num) = trimmed.parse::<i64>() {
        let ms = if num > 1_000_000_000_000 {
            num
        } else if num > 1_000_000_000 {
            num * 1000
        } else {
            return trimmed.to_string();
        };
        if let Some(dt) = chrono::DateTime::from_timestamp_millis(ms) {
            return dt.with_timezone(&chrono::Local).format("%H:%M").to_string();
        }
    }
    trimmed.to_string()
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
    if action == KeyAction::Rotate {
        let cur = run_adb_text(
            adb_path,
            &["-s", serial, "shell", "settings", "get", "system", "user_rotation"],
        )
        .unwrap_or_default();
        let next = match cur.trim() {
            "0" => "1",
            "1" => "2",
            "2" => "3",
            _ => "0",
        };
        let _ = run_adb_text(
            adb_path,
            &["-s", serial, "shell", "settings", "put", "system", "accelerometer_rotation", "0"],
        );
        return run_adb_text(
            adb_path,
            &["-s", serial, "shell", "settings", "put", "system", "user_rotation", next],
        )
        .map(|_| ());
    }
    if action == KeyAction::ExpandNotif {
        return run_adb_text(adb_path, &["-s", serial, "shell", "cmd", "statusbar", "expand-notifications"]).map(|_| ());
    }
    if action == KeyAction::CollapseNotif {
        return run_adb_text(adb_path, &["-s", serial, "shell", "cmd", "statusbar", "collapse"]).map(|_| ());
    }
    let code = match action {
        KeyAction::WakeUp => "224",
        KeyAction::Sleep => "223",
        KeyAction::Power => "26",
        KeyAction::Home => "3",
        KeyAction::Back => "4",
        KeyAction::Recents => "187",
        KeyAction::VolumeUp => "24",
        KeyAction::VolumeDown => "25",
        KeyAction::Mute => "164",
        KeyAction::MediaPlayPause => "85",
        KeyAction::MediaNext => "87",
        KeyAction::MediaPrev => "88",
        KeyAction::ExpandNotif | KeyAction::CollapseNotif | KeyAction::Rotate => unreachable!(),
    };
    run_adb_text(adb_path, &["-s", serial, "shell", "input", "keyevent", code]).map(|_| ())
}

fn escape_adb_input_text(trimmed: &str) -> String {
    // Escape shell metacharacters and encode spaces as %s for Android `input text`
    let mut escaped = String::with_capacity(trimmed.len() + 16);
    for ch in trimmed.chars().take(512) {
        match ch {
            ' ' => escaped.push_str("%s"),
            '\\' | '"' | '\'' | '&' | ';' | '(' | ')' | '|' | '<' | '>' | '$' | '`' | '*' | '?' | '[' | ']' | '{' | '}' | '#' | '~' | '!' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            '\n' | '\r' => escaped.push_str("%s"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

pub fn send_text_input(adb_path: &Path, serial: &str, text: &str) -> Result<(), String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("输入内容为空".to_string());
    }
    if !trimmed.is_ascii() {
        return Err("ADB input text 仅支持 ASCII 字符（中文请直接在投屏窗口粘贴）".to_string());
    }
    let escaped = escape_adb_input_text(trimmed);
    run_adb_text(adb_path, &["-s", serial, "shell", "input", "text", &escaped]).map(|_| ())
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

#[allow(dead_code)]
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

/// Sets Android screen brightness (0..=100% mapped to 0..=255) for Control Center vertical slider.
pub fn set_screen_brightness(adb_path: &Path, serial: &str, percent: u8) -> Result<(), String> {
    let val = ((percent.min(100) as f32 / 100.0) * 255.0).round() as u32;
    let _ = run_adb_text(
        adb_path,
        &["-s", serial, "shell", "settings", "put", "system", "screen_brightness_mode", "0"],
    );
    run_adb_text(
        adb_path,
        &[
            "-s",
            serial,
            "shell",
            "settings",
            "put",
            "system",
            "screen_brightness",
            &val.to_string(),
        ],
    )
    .map(|_| ())
}

/// Sets Android media volume (0..=100% mapped to 0..=15) for Control Center vertical slider.
pub fn set_media_volume(adb_path: &Path, serial: &str, percent: u8) -> Result<(), String> {
    let step = ((percent.min(100) as f32 / 100.0) * 15.0).round() as u32;
    let step_s = step.to_string();
    let res = run_adb_text(
        adb_path,
        &[
            "-s",
            serial,
            "shell",
            "cmd",
            "media_session",
            "volume",
            "--stream",
            "3",
            "--set",
            &step_s,
        ],
    );
    if res.is_ok() {
        return Ok(());
    }
    run_adb_text(
        adb_path,
        &["-s", serial, "shell", "media", "volume", "--stream", "3", "--set", &step_s],
    )
    .map(|_| ())
}

/// Reboots the connected Android device (Control Center power menu).
pub fn reboot_device(adb_path: &Path, serial: &str) -> Result<(), String> {
    run_adb_text(adb_path, &["-s", serial, "reboot"]).map(|_| ())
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
    fn parses_mdns_wireless_services() {
        let sample = "\
List of discovered mdns services
ADB_WIFI_9A3F12\t_adb-tls-pairing._tcp\t192.168.1.108:37421
adb-a237edab-XekPXb\t_adb-tls-connect._tcp\t192.168.1.108:41283
";
        let list = parse_mdns_services(sample);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].instance, "ADB_WIFI_9A3F12");
        assert_eq!(list[0].service_type, "_adb-tls-pairing._tcp");
        assert_eq!(list[0].address, "192.168.1.108:37421");
        assert_eq!(list[1].service_type, "_adb-tls-connect._tcp");
    }

    #[test]
    fn matches_supported_image_extensions() {
        assert!(is_image_filename("Screenshot_1452.PNG"));
        assert!(is_image_filename("photo.jpg"));
        assert!(is_image_filename("wallpaper.webp"));
        assert!(!is_image_filename("app.apk"));
    }

    #[test]
    fn parses_symlinks_and_formats_notification_time_and_escapes_braces() {
        let ls = "\
lrwxrwxrwx 1 root root 21 2026-12-02 10:20 sdcard -> /storage/emulated/0
lrwxrwxrwx 1 root root 30 2026-12-02 10:21 cover_link -> /sdcard/Download/cover.jpg
";
        let entries = parse_ls_output(ls, "/");
        let sdcard = entries.iter().find(|e| e.name == "sdcard").unwrap();
        let cover = entries.iter().find(|e| e.name == "cover_link").unwrap();
        assert!(sdcard.is_dir);
        assert!(!cover.is_dir);

        assert_eq!(format_notification_post_time("1733140000123").len(), 5);
        assert!(format_notification_post_time("1733140000123").contains(':'));
        assert_eq!(escape_adb_input_text("a {b} c"), "a%s\\{b\\}%sc");
        assert!(rename_remote_path(Path::new("adb"), "S1", "/sdcard", "/sdcard/x").is_err());
        assert!(rename_remote_path(Path::new("adb"), "S1", "/sdcard/a.txt", "/sdcard").is_err());
    }
}
