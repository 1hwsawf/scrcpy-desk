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

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Online => "已连接",
            Self::Unauthorized => "未授权",
            Self::Offline => "离线",
            Self::Other => "状态异常",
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

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    Back,
    Home,
    Recents,
    Power,
    VolumeUp,
    VolumeDown,
    VolumeMute,
    ExpandNotifications,
    RotateAuto,
    RotatePortrait,
    RotateLandscape,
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

    // Enrich online devices with lightweight metadata
    for dev in &mut devices {
        if dev.state == DeviceState::Online {
            enrich_device_metadata(adb_path, dev);
        }
    }

    Ok(devices)
}

fn enrich_device_metadata(adb_path: &Path, dev: &mut DeviceInfo) {
    // Batch simple properties in a single shell invocation for speed
    let script = "echo VER=$(getprop ro.build.version.release); \
                  echo MODEL=$(getprop ro.product.model); \
                  echo BRAND=$(getprop ro.product.brand); \
                  echo SIZE=$(wm size 2>/dev/null | tail -n 1); \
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
            } else if let Some(v) = trimmed.strip_prefix("level:") {
                if let Ok(lvl) = v.trim().parse::<u8>() {
                    dev.battery_level = Some(lvl.min(100));
                }
            } else if let Some(v) = trimmed.strip_prefix("status:") {
                // Android BatteryManager: 2 = CHARGING, 5 = FULL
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
        if line.is_empty()
            || line.starts_with("List of devices")
            || line.starts_with('*')
        {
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
        let wifi_ip = if is_wifi {
            serial.split(':').next().map(|s| s.to_string())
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
    // Give adbd on the phone a short moment to restart on TCP/IP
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
        return Err("截屏数据异常（设备可能处于锁屏保护界面）".to_string());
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

pub fn send_key_action(adb_path: &Path, serial: &str, action: KeyAction) -> Result<(), String> {
    let args: Vec<&str> = match action {
        KeyAction::Back => vec!["-s", serial, "shell", "input", "keyevent", "4"],
        KeyAction::Home => vec!["-s", serial, "shell", "input", "keyevent", "3"],
        KeyAction::Recents => vec!["-s", serial, "shell", "input", "keyevent", "187"],
        KeyAction::Power => vec!["-s", serial, "shell", "input", "keyevent", "26"],
        KeyAction::VolumeUp => vec!["-s", serial, "shell", "input", "keyevent", "24"],
        KeyAction::VolumeDown => vec!["-s", serial, "shell", "input", "keyevent", "25"],
        KeyAction::VolumeMute => vec!["-s", serial, "shell", "input", "keyevent", "164"],
        KeyAction::ExpandNotifications => {
            vec!["-s", serial, "shell", "cmd", "statusbar", "expand-notifications"]
        }
        KeyAction::RotateAuto => vec![
            "-s",
            serial,
            "shell",
            "settings",
            "put",
            "system",
            "accelerometer_rotation",
            "1",
        ],
        KeyAction::RotatePortrait => vec![
            "-s",
            serial,
            "shell",
            "settings put system accelerometer_rotation 0; settings put system user_rotation 0",
        ],
        KeyAction::RotateLandscape => vec![
            "-s",
            serial,
            "shell",
            "settings put system accelerometer_rotation 0; settings put system user_rotation 1",
        ],
    };
    run_adb_text(adb_path, &args).map(|_| ())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_usb_wifi_and_unauthorized_devices() {
        let sample = "\
List of devices attached
* daemon not running; starting now at tcp:5037
* daemon started successfully
R5CW30ABCDE            device product:dm1qxxx model:SM_S9110 device:dm1q transport_id:1
192.168.1.42:5555      device product:husky model:Pixel_8_Pro device:husky transport_id:2
FA81B0309999           unauthorized transport_id:3
10.0.0.15:5555         offline transport_id:4
";
        let list = parse_devices_output(sample);
        assert_eq!(list.len(), 4);

        assert_eq!(list[0].serial, "R5CW30ABCDE");
        assert_eq!(list[0].state, DeviceState::Online);
        assert_eq!(list[0].connection, ConnectionKind::Usb);
        assert_eq!(list[0].model, "SM_S9110");

        assert_eq!(list[1].serial, "192.168.1.42:5555");
        assert_eq!(list[1].connection, ConnectionKind::Wifi);
        assert_eq!(list[1].wifi_ip.as_deref(), Some("192.168.1.42"));

        assert_eq!(list[2].state, DeviceState::Unauthorized);
        assert_eq!(list[3].state, DeviceState::Offline);
    }

    #[test]
    fn parses_ip_from_route_and_addr() {
        let route = "192.168.31.0/24 dev wlan0 proto kernel scope link src 192.168.31.108\n";
        assert_eq!(parse_ip_from_route(route).as_deref(), Some("192.168.31.108"));

        let addr = "35: wlan0: <BROADCAST,MULTICAST,UP>\n    inet 10.10.0.88/24 brd 10.10.0.255 scope global wlan0\n";
        assert_eq!(parse_ip_from_addr(addr).as_deref(), Some("10.10.0.88"));
    }

    #[test]
    fn normalizes_wireless_address() {
        assert_eq!(normalize_address("192.168.1.10").unwrap(), "192.168.1.10:5555");
        assert_eq!(normalize_address("192.168.1.10:41234").unwrap(), "192.168.1.10:41234");
        assert!(normalize_address("   ").is_err());
    }

    #[test]
    fn parses_wm_size_output() {
        assert_eq!(parse_wm_size("Physical size: 1080x2400").as_deref(), Some("1080x2400"));
        assert_eq!(parse_wm_size("Override size: 1440x3120").as_deref(), Some("1440x3120"));
    }
}
