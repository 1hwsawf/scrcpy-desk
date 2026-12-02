use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::Light
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaunchMode {
    Physical,
    VirtualDisplay,
}

impl Default for LaunchMode {
    fn default() -> Self {
        Self::Physical
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VirtualDisplayPreset {
    Desktop1080p,
    Compact1280,
    Portrait1080,
    NativeMatch,
    Custom,
}

impl Default for VirtualDisplayPreset {
    fn default() -> Self {
        Self::Desktop1080p
    }
}

impl VirtualDisplayPreset {
    pub fn title(self) -> &'static str {
        match self {
            Self::Desktop1080p => "桌面宽屏",
            Self::Compact1280 => "便携窗口",
            Self::Portrait1080 => "竖屏副屏",
            Self::NativeMatch => "跟随主屏",
            Self::Custom => "自定义",
        }
    }

    pub fn spec_label(self) -> &'static str {
        match self {
            Self::Desktop1080p => "1920×1080 · 240dpi",
            Self::Compact1280 => "1280×960 · 160dpi",
            Self::Portrait1080 => "1080×1920 · 320dpi",
            Self::NativeMatch => "原生比例自动适配",
            Self::Custom => "手动指定宽高与 DPI",
        }
    }

    pub fn scrcpy_spec(self, custom_w: u32, custom_h: u32, custom_dpi: u32) -> Option<String> {
        match self {
            Self::Desktop1080p => Some("1920x1080/240".to_string()),
            Self::Compact1280 => Some("1280x960/160".to_string()),
            Self::Portrait1080 => Some("1080x1920/320".to_string()),
            Self::NativeMatch => None,
            Self::Custom => {
                let w = custom_w.clamp(360, 4096);
                let h = custom_h.clamp(360, 4096);
                if custom_dpi > 0 {
                    Some(format!("{}x{}/{}", w, h, custom_dpi.clamp(80, 640)))
                } else {
                    Some(format!("{}x{}", w, h))
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualDisplayOptions {
    pub preset: VirtualDisplayPreset,
    pub custom_width: u32,
    pub custom_height: u32,
    pub custom_dpi: u32,
    /// --flex-display (resize virtual display dynamically with window)
    pub flex_display: bool,
    /// --display-ime-policy=local
    pub ime_local: bool,
    /// --no-vd-destroy-content
    pub keep_content_on_close: bool,
    /// --no-vd-system-decorations
    pub no_system_decorations: bool,
    /// --keep-active
    pub keep_active: bool,
    /// Optional --start-app=<package>
    pub start_app: String,
}

impl Default for VirtualDisplayOptions {
    fn default() -> Self {
        Self {
            preset: VirtualDisplayPreset::Desktop1080p,
            custom_width: 1920,
            custom_height: 1080,
            custom_dpi: 240,
            flex_display: true,
            ime_local: true,
            keep_content_on_close: false,
            no_system_decorations: false,
            keep_active: true,
            start_app: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MirrorPreset {
    Balanced,
    HighQuality,
    LowLatency,
    AudioOnly,
    Custom,
}

impl Default for MirrorPreset {
    fn default() -> Self {
        Self::Balanced
    }
}

impl MirrorPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "均衡推荐",
            Self::HighQuality => "高清流畅",
            Self::LowLatency => "低延迟省流",
            Self::AudioOnly => "仅传输音频",
            Self::Custom => "自定义",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Balanced => "1280p · 8M · 60fps",
            Self::HighQuality => "原始 · 16M · H.265",
            Self::LowLatency => "960p · 4M · 60fps",
            Self::AudioOnly => "关闭视频 · 仅音频",
            Self::Custom => "按自定义参数启动",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MirrorOptions {
    pub preset: MirrorPreset,
    /// 0 means native / unlimited resolution
    pub max_size: u32,
    /// Video bitrate in Mbps (e.g. 8 => "8M")
    pub video_bit_rate_mbps: u32,
    /// 0 means default device FPS
    pub max_fps: u32,
    /// "h264", "h265", "av1"
    pub video_codec: String,
    pub no_video: bool,

    pub enable_audio: bool,
    /// "opus", "aac", "flac", "raw"
    pub audio_codec: String,
    /// Audio bitrate in Kbps (e.g. 128 => "128K")
    pub audio_bit_rate_kbps: u32,

    pub always_on_top: bool,
    pub window_borderless: bool,
    pub fullscreen: bool,
    pub turn_screen_off: bool,
    pub stay_awake: bool,
    pub show_touches: bool,
    pub power_off_on_close: bool,
    pub disable_screensaver: bool,
    pub no_control: bool,
    pub custom_window_title: String,

    /// "mp4" or "mkv"
    pub record_format: String,
}

impl Default for MirrorOptions {
    fn default() -> Self {
        Self {
            preset: MirrorPreset::Balanced,
            max_size: 1280,
            video_bit_rate_mbps: 8,
            max_fps: 60,
            video_codec: "h264".to_string(),
            no_video: false,
            enable_audio: true,
            audio_codec: "opus".to_string(),
            audio_bit_rate_kbps: 128,
            always_on_top: false,
            window_borderless: false,
            fullscreen: false,
            turn_screen_off: false,
            stay_awake: true,
            show_touches: false,
            power_off_on_close: false,
            disable_screensaver: true,
            no_control: false,
            custom_window_title: String::new(),
            record_format: "mp4".to_string(),
        }
    }
}

impl MirrorOptions {
    pub fn apply_preset(&mut self, preset: MirrorPreset) {
        self.preset = preset;
        match preset {
            MirrorPreset::Balanced => {
                self.no_video = false;
                self.max_size = 1280;
                self.video_bit_rate_mbps = 8;
                self.max_fps = 60;
                self.video_codec = "h264".to_string();
                self.enable_audio = true;
                self.audio_codec = "opus".to_string();
                self.audio_bit_rate_kbps = 128;
            }
            MirrorPreset::HighQuality => {
                self.no_video = false;
                self.max_size = 0;
                self.video_bit_rate_mbps = 16;
                self.max_fps = 60;
                self.video_codec = "h265".to_string();
                self.enable_audio = true;
                self.audio_codec = "opus".to_string();
                self.audio_bit_rate_kbps = 192;
            }
            MirrorPreset::LowLatency => {
                self.no_video = false;
                self.max_size = 960;
                self.video_bit_rate_mbps = 4;
                self.max_fps = 60;
                self.video_codec = "h264".to_string();
                self.enable_audio = true;
                self.audio_codec = "opus".to_string();
                self.audio_bit_rate_kbps = 128;
            }
            MirrorPreset::AudioOnly => {
                self.no_video = true;
                self.enable_audio = true;
                self.audio_codec = "opus".to_string();
                self.audio_bit_rate_kbps = 192;
            }
            MirrorPreset::Custom => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WirelessHistoryEntry {
    pub address: String,
    pub label: String,
    pub last_connected: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: ThemeMode,
    pub launch_mode: LaunchMode,
    pub mirror: MirrorOptions,
    pub virtual_display: VirtualDisplayOptions,
    pub custom_scrcpy_path: String,
    pub custom_adb_path: String,
    pub capture_dir: String,
    pub push_target_dir: String,
    pub auto_refresh_secs: u64,
    pub device_aliases: BTreeMap<String, String>,
    pub wireless_history: Vec<WirelessHistoryEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Light,
            launch_mode: LaunchMode::Physical,
            mirror: MirrorOptions::default(),
            virtual_display: VirtualDisplayOptions::default(),
            custom_scrcpy_path: String::new(),
            custom_adb_path: String::new(),
            capture_dir: paths::default_capture_dir().to_string_lossy().to_string(),
            push_target_dir: "/sdcard/Download".to_string(),
            auto_refresh_secs: 3,
            device_aliases: BTreeMap::new(),
            wireless_history: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let path = paths::config_file_path();
        Self::load_from(&path)
    }

    pub fn load_from(path: &PathBuf) -> Self {
        match std::fs::read_to_string(path) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = paths::config_file_path();
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &PathBuf) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("无法创建配置目录: {}", e))?;
            }
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("序列化配置失败: {}", e))?;
        std::fs::write(path, json).map_err(|e| format!("写入配置失败: {}", e))
    }

    pub fn record_wireless_history(&mut self, address: &str, label: &str) {
        let normalized = address.trim().to_string();
        if normalized.is_empty() {
            return;
        }
        self.wireless_history
            .retain(|entry| entry.address != normalized);
        self.wireless_history.insert(
            0,
            WirelessHistoryEntry {
                address: normalized,
                label: if label.trim().is_empty() {
                    "无线设备".to_string()
                } else {
                    label.trim().to_string()
                },
                last_connected: chrono::Local::now().format("%m-%d %H:%M").to_string(),
            },
        );
        self.wireless_history.truncate(12);
    }

    pub fn resolved_scrcpy_path(&self) -> PathBuf {
        paths::resolve_binary(&self.custom_scrcpy_path, paths::SCRCPY_BIN_NAME)
    }

    pub fn resolved_adb_path(&self) -> PathBuf {
        paths::resolve_binary(&self.custom_adb_path, paths::ADB_BIN_NAME)
    }

    pub fn resolved_capture_dir(&self) -> PathBuf {
        let trimmed = self.capture_dir.trim();
        if trimmed.is_empty() {
            paths::default_capture_dir()
        } else {
            PathBuf::from(trimmed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_changes_mirror_options() {
        let mut opts = MirrorOptions::default();
        opts.apply_preset(MirrorPreset::HighQuality);
        assert_eq!(opts.max_size, 0);
        assert_eq!(opts.video_bit_rate_mbps, 16);
        assert_eq!(opts.video_codec, "h265");
        assert!(!opts.no_video);

        opts.apply_preset(MirrorPreset::AudioOnly);
        assert!(opts.no_video);
        assert!(opts.enable_audio);
    }

    #[test]
    fn virtual_display_spec_formatting() {
        assert_eq!(
            VirtualDisplayPreset::Desktop1080p.scrcpy_spec(0, 0, 0).as_deref(),
            Some("1920x1080/240")
        );
        assert_eq!(VirtualDisplayPreset::NativeMatch.scrcpy_spec(0, 0, 0), None);
        assert_eq!(
            VirtualDisplayPreset::Custom.scrcpy_spec(1440, 900, 180).as_deref(),
            Some("1440x900/180")
        );
    }

    #[test]
    fn config_roundtrip_and_history_dedup() {
        let mut cfg = AppConfig::default();
        cfg.theme = ThemeMode::Dark;
        cfg.launch_mode = LaunchMode::VirtualDisplay;
        cfg.virtual_display.start_app = "com.android.settings".to_string();
        cfg.device_aliases
            .insert("ABC123".to_string(), "测试机".to_string());
        cfg.record_wireless_history("192.168.1.25:5555", "Pixel 8");
        cfg.record_wireless_history("192.168.1.25:5555", "Pixel 8 Pro");
        assert_eq!(cfg.wireless_history.len(), 1);
        assert_eq!(cfg.wireless_history[0].label, "Pixel 8 Pro");

        let tmp = std::env::temp_dir().join("scrcpy_desk_test_config_v2.json");
        cfg.save_to(&tmp).unwrap();
        let loaded = AppConfig::load_from(&tmp);
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(loaded.theme, ThemeMode::Dark);
        assert_eq!(loaded.launch_mode, LaunchMode::VirtualDisplay);
        assert_eq!(loaded.virtual_display.start_app, "com.android.settings");
        assert_eq!(loaded.device_aliases.get("ABC123").unwrap(), "测试机");
    }
}
