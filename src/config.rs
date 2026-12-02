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
    Camera,
}

impl Default for LaunchMode {
    fn default() -> Self {
        Self::Physical
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CloseAction {
    Ask,
    MinimizeToTray,
    Quit,
}

impl Default for CloseAction {
    fn default() -> Self {
        Self::Ask
    }
}

/// User-editable & persistent Virtual Display resolution/DPI preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditableVdPreset {
    pub name: String,
    /// 0 means native / auto-match
    pub width: u32,
    /// 0 means native / auto-match
    pub height: u32,
    /// 0 means default DPI
    pub dpi: u32,
}

impl EditableVdPreset {
    pub fn spec_label(&self) -> String {
        if self.width == 0 || self.height == 0 {
            "原生比例自适应".to_string()
        } else if self.dpi > 0 {
            format!("{}×{} · {}dpi", self.width, self.height, self.dpi)
        } else {
            format!("{}×{}", self.width, self.height)
        }
    }

    pub fn scrcpy_spec(&self) -> Option<String> {
        if self.width == 0 || self.height == 0 {
            return None;
        }
        let w = self.width.clamp(360, 4096);
        let h = self.height.clamp(360, 4096);
        if self.dpi > 0 {
            Some(format!("{}x{}/{}", w, h, self.dpi.clamp(80, 640)))
        } else {
            Some(format!("{}x{}", w, h))
        }
    }
}

pub fn default_vd_presets() -> Vec<EditableVdPreset> {
    vec![
        EditableVdPreset {
            name: "桌面宽屏".to_string(),
            width: 1920,
            height: 1080,
            dpi: 240,
        },
        EditableVdPreset {
            name: "便携窗口".to_string(),
            width: 1280,
            height: 960,
            dpi: 160,
        },
        EditableVdPreset {
            name: "竖屏副屏".to_string(),
            width: 1080,
            height: 1920,
            dpi: 320,
        },
        EditableVdPreset {
            name: "自定义副屏".to_string(),
            width: 2560,
            height: 1440,
            dpi: 280,
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualDisplayOptions {
    pub presets: Vec<EditableVdPreset>,
    pub selected_preset: usize,
    pub flex_display: bool,
    pub ime_local: bool,
    pub keep_content_on_close: bool,
    /// Default TRUE in v4.0: hide virtual display system decorations (`--no-vd-system-decorations`).
    pub no_system_decorations: bool,
    /// Default TRUE in v4.0: print & display real-time FPS (`--print-fps`).
    pub show_live_fps: bool,
    pub keep_active: bool,
    pub start_app: String,
}

impl Default for VirtualDisplayOptions {
    fn default() -> Self {
        Self {
            presets: default_vd_presets(),
            selected_preset: 0,
            flex_display: true,
            ime_local: true,
            keep_content_on_close: false,
            no_system_decorations: true,
            show_live_fps: true,
            keep_active: true,
            start_app: String::new(),
        }
    }
}

impl VirtualDisplayOptions {
    pub fn active_preset(&self) -> EditableVdPreset {
        if self.presets.is_empty() {
            return default_vd_presets()[0].clone();
        }
        let idx = self.selected_preset.min(self.presets.len() - 1);
        self.presets[idx].clone()
    }

    pub fn ensure_presets(&mut self) {
        if self.presets.is_empty() {
            self.presets = default_vd_presets();
            self.selected_preset = 0;
        } else if self.selected_preset >= self.presets.len() {
            self.selected_preset = 0;
        }
    }
}

/// Camera streaming options (`--video-source=camera`, Android 12+).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraOptions {
    /// "back", "front", "external"
    pub facing: String,
    /// Empty string = camera max default; otherwise "1280x720", "1920x1080", "2560x1440", "3840x2160"
    pub size: String,
    /// Bitrate in Mbps
    pub bit_rate_mbps: u32,
    /// 0 = default camera FPS; otherwise 30, 60, 120
    pub fps: u32,
    /// true => `--audio-source=mic`, false => `--no-audio`
    pub enable_mic: bool,
}

impl Default for CameraOptions {
    fn default() -> Self {
        Self {
            facing: "back".to_string(),
            size: "1920x1080".to_string(),
            bit_rate_mbps: 16,
            fps: 60,
            enable_mic: true,
        }
    }
}

impl CameraOptions {
    pub fn facing_label(&self) -> &'static str {
        match self.facing.as_str() {
            "front" => "前置摄像头",
            "external" => "外置摄像头",
            _ => "后置摄像头",
        }
    }

    pub fn size_label(&self) -> &str {
        if self.size.is_empty() {
            "默认最高"
        } else {
            &self.size
        }
    }
}

/// Optional per-app override configured via right-click context menu on any app icon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerAppOverride {
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub video_bit_rate_mbps: u32,
    /// 0 = unlimited (monitor max)
    pub max_fps: u32,
    pub flex_display: bool,
    pub enable_audio: bool,
    pub always_on_top: bool,
}

impl Default for PerAppOverride {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            dpi: 240,
            video_bit_rate_mbps: 16,
            max_fps: 0,
            flex_display: true,
            enable_audio: true,
            always_on_top: false,
        }
    }
}

impl PerAppOverride {
    pub fn vd_spec(&self) -> Option<String> {
        if self.width == 0 || self.height == 0 {
            return None;
        }
        let w = self.width.clamp(360, 4096);
        let h = self.height.clamp(360, 4096);
        if self.dpi > 0 {
            Some(format!("{}x{}/{}", w, h, self.dpi.clamp(80, 640)))
        } else {
            Some(format!("{}x{}", w, h))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedTrayApp {
    pub package: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileBookmark {
    pub name: String,
    pub path: String,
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
        Self::HighQuality
    }
}

impl MirrorPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "均衡推荐",
            Self::HighQuality => "原画高刷",
            Self::LowLatency => "低延迟省流",
            Self::AudioOnly => "仅传输音频",
            Self::Custom => "自定义",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Balanced => "1280p · 8M · 不限帧率",
            Self::HighQuality => "原始 · 16M · 不限帧率",
            Self::LowLatency => "960p · 4M · 0ms缓冲",
            Self::AudioOnly => "关闭视频 · 仅音频",
            Self::Custom => "按详细参数启动",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MirrorOptions {
    pub preset: MirrorPreset,
    /// 0 means native / unlimited resolution
    pub max_size: u32,
    /// Video bitrate in Mbps (e.g. 16 => "16M")
    pub video_bit_rate_mbps: u32,
    /// 0 means UNLIMITED (follow display max refresh rate — default!)
    pub max_fps: u32,
    /// "h264", "h265", "av1"
    pub video_codec: String,
    /// "auto", "d3d11va", "dxva2", "none"
    pub hwdec: String,
    /// "auto", "direct3d12", "direct3d11", "vulkan", "opengl"
    pub render_driver: String,
    /// Video buffering in ms (0 = lowest latency)
    pub video_buffer_ms: u32,
    /// "auto", "0", "90", "180", "270"
    pub orientation: String,
    pub no_video: bool,

    pub enable_audio: bool,
    /// "output", "playback", "mic"
    pub audio_source: String,
    /// "opus", "aac", "flac"
    pub audio_codec: String,
    pub audio_bit_rate_kbps: u32,

    pub always_on_top: bool,
    pub window_borderless: bool,
    pub fullscreen: bool,
    /// Default false to avoid Xiaomi/HyperOS lockscreen freeze!
    pub turn_screen_off: bool,
    /// Default false to avoid Xiaomi/HyperOS lockscreen freeze!
    pub stay_awake: bool,
    pub show_touches: bool,
    pub power_off_on_close: bool,
    pub disable_screensaver: bool,
    pub prevent_pc_sleep: bool,
    pub no_control: bool,
    pub custom_window_title: String,

    /// "mp4" or "mkv"
    pub record_format: String,
}

impl Default for MirrorOptions {
    fn default() -> Self {
        Self {
            preset: MirrorPreset::HighQuality,
            max_size: 0,
            video_bit_rate_mbps: 16,
            max_fps: 0,
            video_codec: "h264".to_string(),
            hwdec: "auto".to_string(),
            render_driver: "direct3d12".to_string(),
            video_buffer_ms: 0,
            orientation: "auto".to_string(),
            no_video: false,
            enable_audio: true,
            audio_source: "output".to_string(),
            audio_codec: "opus".to_string(),
            audio_bit_rate_kbps: 192,
            always_on_top: false,
            window_borderless: false,
            fullscreen: false,
            turn_screen_off: false,
            stay_awake: false,
            show_touches: false,
            power_off_on_close: false,
            disable_screensaver: true,
            prevent_pc_sleep: true,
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
                self.max_fps = 0;
                self.video_codec = "h264".to_string();
                self.video_buffer_ms = 0;
                self.enable_audio = true;
                self.audio_codec = "opus".to_string();
                self.audio_bit_rate_kbps = 128;
            }
            MirrorPreset::HighQuality => {
                self.no_video = false;
                self.max_size = 0;
                self.video_bit_rate_mbps = 16;
                self.max_fps = 0;
                self.video_codec = "h265".to_string();
                self.video_buffer_ms = 0;
                self.enable_audio = true;
                self.audio_codec = "opus".to_string();
                self.audio_bit_rate_kbps = 192;
            }
            MirrorPreset::LowLatency => {
                self.no_video = false;
                self.max_size = 960;
                self.video_bit_rate_mbps = 4;
                self.max_fps = 0;
                self.video_codec = "h264".to_string();
                self.video_buffer_ms = 0;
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
    pub close_action: CloseAction,
    pub mirror: MirrorOptions,
    pub virtual_display: VirtualDisplayOptions,
    pub camera: CameraOptions,
    pub fm_grid_view: bool,
    /// When a USB Android device connects, automatically enable tcpip:5555 and connect wirelessly!
    pub auto_wifi_on_usb: bool,
    pub custom_scrcpy_path: String,
    pub custom_adb_path: String,
    pub capture_dir: String,
    pub push_target_dir: String,
    pub live_preview_enabled: bool,
    pub notifications_enabled: bool,
    pub device_aliases: BTreeMap<String, String>,
    pub wireless_history: Vec<WirelessHistoryEntry>,
    pub app_overrides: BTreeMap<String, PerAppOverride>,
    pub pinned_tray_apps: Vec<PinnedTrayApp>,
    pub file_bookmarks: Vec<FileBookmark>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Light,
            launch_mode: LaunchMode::Physical,
            close_action: CloseAction::Ask,
            mirror: MirrorOptions::default(),
            virtual_display: VirtualDisplayOptions::default(),
            camera: CameraOptions::default(),
            fm_grid_view: true,
            auto_wifi_on_usb: true,
            custom_scrcpy_path: String::new(),
            custom_adb_path: String::new(),
            capture_dir: paths::default_capture_dir().to_string_lossy().to_string(),
            push_target_dir: "/sdcard/Download".to_string(),
            live_preview_enabled: true,
            notifications_enabled: true,
            device_aliases: BTreeMap::new(),
            wireless_history: Vec::new(),
            app_overrides: BTreeMap::new(),
            // Default ONLY WeChat & 红果免费短剧 — user can add, remove, or replace any slot!
            pinned_tray_apps: vec![
                PinnedTrayApp {
                    package: "com.tencent.mm".to_string(),
                    name: "微信".to_string(),
                },
                PinnedTrayApp {
                    package: "com.phoenix.read".to_string(),
                    name: "红果免费短剧".to_string(),
                },
            ],
            file_bookmarks: vec![
                FileBookmark {
                    name: "内部存储".to_string(),
                    path: "/sdcard".to_string(),
                },
                FileBookmark {
                    name: "下载 Download".to_string(),
                    path: "/sdcard/Download".to_string(),
                },
                FileBookmark {
                    name: "相册 DCIM".to_string(),
                    path: "/sdcard/DCIM/Camera".to_string(),
                },
                FileBookmark {
                    name: "屏幕截图".to_string(),
                    path: "/sdcard/Pictures/Screenshots".to_string(),
                },
                FileBookmark {
                    name: "微信下载".to_string(),
                    path: "/sdcard/Android/data/com.tencent.mm/MicroMsg/Download".to_string(),
                },
                FileBookmark {
                    name: "文档 Documents".to_string(),
                    path: "/sdcard/Documents".to_string(),
                },
            ],
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let path = paths::config_file_path();
        let mut cfg = Self::load_from(&path);
        cfg.virtual_display.ensure_presets();
        cfg
    }

    pub fn load_from(path: &PathBuf) -> Self {
        let mut cfg: Self = match std::fs::read_to_string(path) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
            Err(_) => Self::default(),
        };
        cfg.virtual_display.ensure_presets();
        cfg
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

    pub fn toggle_pinned_tray_app(&mut self, package: &str, name: &str) -> bool {
        if let Some(idx) = self.pinned_tray_apps.iter().position(|a| a.package == package) {
            self.pinned_tray_apps.remove(idx);
            false
        } else {
            self.pinned_tray_apps.push(PinnedTrayApp {
                package: package.to_string(),
                name: name.to_string(),
            });
            true
        }
    }

    pub fn replace_pinned_tray_app(&mut self, slot_idx: usize, package: &str, name: &str) {
        // Avoid duplicates if already pinned elsewhere
        if let Some(existing) = self.pinned_tray_apps.iter().position(|a| a.package == package) {
            if existing == slot_idx {
                return;
            }
            let target = slot_idx.min(self.pinned_tray_apps.len() - 1);
            self.pinned_tray_apps.swap(existing, target);
            return;
        }
        let item = PinnedTrayApp {
            package: package.to_string(),
            name: name.to_string(),
        };
        if slot_idx < self.pinned_tray_apps.len() {
            self.pinned_tray_apps[slot_idx] = item;
        } else {
            self.pinned_tray_apps.push(item);
        }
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
    fn default_has_v4_safe_and_hidden_decorations_defaults() {
        let opts = MirrorOptions::default();
        assert_eq!(opts.max_fps, 0);
        assert!(!opts.stay_awake);
        assert!(!opts.turn_screen_off);
        assert!(opts.prevent_pc_sleep);

        let vd = VirtualDisplayOptions::default();
        assert!(vd.no_system_decorations);
        assert!(vd.show_live_fps);
        assert_eq!(vd.presets.len(), 4);
        assert_eq!(vd.active_preset().scrcpy_spec().as_deref(), Some("1920x1080/240"));
    }

    #[test]
    fn editable_preset_persists_custom_resolution_and_dpi() {
        let mut cfg = AppConfig::default();
        cfg.virtual_display.presets[0].width = 2560;
        cfg.virtual_display.presets[0].height = 1440;
        cfg.virtual_display.presets[0].dpi = 300;
        cfg.close_action = CloseAction::MinimizeToTray;
        cfg.camera.facing = "front".to_string();
        cfg.camera.enable_mic = false;

        let tmp = std::env::temp_dir().join("scrcpy_desk_test_config_v4.json");
        cfg.save_to(&tmp).unwrap();
        let loaded = AppConfig::load_from(&tmp);
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(
            loaded.virtual_display.active_preset().scrcpy_spec().as_deref(),
            Some("2560x1440/300")
        );
        assert_eq!(loaded.close_action, CloseAction::MinimizeToTray);
        assert_eq!(loaded.camera.facing, "front");
        assert!(!loaded.camera.enable_mic);
    }

    #[test]
    fn default_favorites_and_slot_replacement() {
        let mut cfg = AppConfig::default();
        assert!(cfg.auto_wifi_on_usb);
        assert_eq!(cfg.pinned_tray_apps.len(), 2);
        assert_eq!(cfg.pinned_tray_apps[0].package, "com.tencent.mm");
        assert_eq!(cfg.pinned_tray_apps[1].package, "com.phoenix.read");
        assert_eq!(cfg.pinned_tray_apps[1].name, "红果免费短剧");

        cfg.replace_pinned_tray_app(1, "tv.danmaku.bili", "哔哩哔哩");
        assert_eq!(cfg.pinned_tray_apps.len(), 2);
        assert_eq!(cfg.pinned_tray_apps[1].package, "tv.danmaku.bili");
        assert_eq!(cfg.pinned_tray_apps[1].name, "哔哩哔哩");
    }
}
