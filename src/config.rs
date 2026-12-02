use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::i18n::Language;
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
        Self::VirtualDisplay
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

/// Remembered window position and client size for Virtual Display or a specific Android app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedWindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl SavedWindowRect {
    pub fn is_valid(&self) -> bool {
        self.width >= 200
            && self.width <= 4096
            && self.height >= 200
            && self.height <= 4096
            && self.x > -10000
            && self.x < 10000
            && self.y > -10000
            && self.y < 10000
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualDisplayOptions {
    /// Default Virtual Display width (portrait default: 460, matches 960x460 @ 190dpi phone ratio).
    pub default_width: u32,
    /// Default Virtual Display height (portrait default: 960).
    pub default_height: u32,
    /// Default Virtual Display DPI (default: 190).
    pub default_dpi: u32,
    /// Follow window size dynamically (`--flex-display`), default TRUE.
    pub flex_display: bool,
    /// Remember each app's window size & position individually by package name.
    pub remember_app_windows: bool,
    /// Remember general virtual display window size & position.
    pub remember_vd_window: bool,
    pub ime_local: bool,
    pub keep_content_on_close: bool,
    /// Hide virtual display system decorations (`--no-vd-system-decorations`), default TRUE.
    pub no_system_decorations: bool,
    /// Print & display real-time FPS (`--print-fps`), default TRUE.
    pub show_live_fps: bool,
    pub keep_active: bool,
    pub start_app: String,
}

impl Default for VirtualDisplayOptions {
    fn default() -> Self {
        Self {
            default_width: 460,
            default_height: 960,
            default_dpi: 190,
            flex_display: true,
            remember_app_windows: true,
            remember_vd_window: true,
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
    /// Builds the `--new-display=...` spec using `saved` window dimensions if present,
    /// falling back to configured `default_width x default_height / default_dpi`.
    pub fn scrcpy_spec_with_rect(&self, saved: Option<SavedWindowRect>) -> Option<String> {
        let (raw_w, raw_h) = match saved.filter(|r| r.is_valid()) {
            Some(r) => (r.width, r.height),
            None => (self.default_width, self.default_height),
        };
        let dpi = if self.default_dpi > 0 {
            Some(self.default_dpi.clamp(80, 640))
        } else {
            None
        };
        if raw_w == 0 || raw_h == 0 {
            return dpi.map(|d| format!("/{}", d));
        }
        // Align to even numbers for Android MediaCodec H.264/H.265 encoder compatibility
        let w = (raw_w.clamp(240, 4096) / 2) * 2;
        let h = (raw_h.clamp(240, 4096) / 2) * 2;
        if let Some(d) = dpi {
            Some(format!("{}x{}/{}", w, h, d))
        } else {
            Some(format!("{}x{}", w, h))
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

    #[allow(dead_code)]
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
            width: 460,
            height: 960,
            dpi: 190,
            video_bit_rate_mbps: 16,
            max_fps: 0,
            flex_display: true,
            enable_audio: true,
            always_on_top: false,
        }
    }
}

impl PerAppOverride {
    pub fn vd_spec(&self, saved: Option<SavedWindowRect>) -> Option<String> {
        let (raw_w, raw_h) = match saved.filter(|r| r.is_valid()) {
            Some(r) => (r.width, r.height),
            None => (self.width, self.height),
        };
        if raw_w == 0 || raw_h == 0 {
            return if self.dpi > 0 {
                Some(format!("/{}", self.dpi.clamp(80, 640)))
            } else {
                None
            };
        }
        let w = (raw_w.clamp(240, 4096) / 2) * 2;
        let h = (raw_h.clamp(240, 4096) / 2) * 2;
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

    #[allow(dead_code)]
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
    pub language: Language,
    pub theme: ThemeMode,
    pub launch_mode: LaunchMode,
    pub close_action: CloseAction,
    pub mirror: MirrorOptions,
    pub virtual_display: VirtualDisplayOptions,
    pub camera: CameraOptions,
    /// Scheme 1 defaults to List View (false); toggleable to Grid View (true) in header.
    pub fm_grid_view: bool,
    /// When a USB Android device connects, automatically enable tcpip:5555 and connect wirelessly.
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
    /// Remembered window position & size for the general Virtual Display.
    pub vd_window_rect: Option<SavedWindowRect>,
    /// Remembered window position & size per Android package name.
    pub app_window_rects: BTreeMap<String, SavedWindowRect>,
    pub pinned_tray_apps: Vec<PinnedTrayApp>,
    /// Recently launched apps (shown when clicking the App Drawer search box).
    pub recent_apps: Vec<PinnedTrayApp>,
    /// Recent search terms in the App Drawer.
    pub search_history: Vec<String>,
    pub file_bookmarks: Vec<FileBookmark>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Language::Zh,
            theme: ThemeMode::Dark,
            launch_mode: LaunchMode::VirtualDisplay,
            close_action: CloseAction::Ask,
            mirror: MirrorOptions::default(),
            virtual_display: VirtualDisplayOptions::default(),
            camera: CameraOptions::default(),
            fm_grid_view: false,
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
            vd_window_rect: None,
            app_window_rects: BTreeMap::new(),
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
            recent_apps: Vec::new(),
            search_history: Vec::new(),
            file_bookmarks: vec![
                FileBookmark {
                    name: "下载".to_string(),
                    path: "/sdcard/Download".to_string(),
                },
                FileBookmark {
                    name: "相机".to_string(),
                    path: "/sdcard/DCIM/Camera".to_string(),
                },
                FileBookmark {
                    name: "截图".to_string(),
                    path: "/sdcard/Pictures/Screenshots".to_string(),
                },
                FileBookmark {
                    name: "微信".to_string(),
                    path: "/sdcard/Android/data/com.tencent.mm/MicroMsg/Download".to_string(),
                },
                FileBookmark {
                    name: "内部存储".to_string(),
                    path: "/sdcard".to_string(),
                },
                FileBookmark {
                    name: "文档".to_string(),
                    path: "/sdcard/Documents".to_string(),
                },
            ],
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

    pub fn record_recent_app(&mut self, package: &str, name: &str) {
        if package.trim().is_empty() {
            return;
        }
        self.recent_apps.retain(|a| a.package != package);
        self.recent_apps.insert(
            0,
            PinnedTrayApp {
                package: package.to_string(),
                name: name.to_string(),
            },
        );
        self.recent_apps.truncate(8);
    }

    pub fn record_search_term(&mut self, term: &str) {
        let trimmed = term.trim();
        if trimmed.is_empty() {
            return;
        }
        self.search_history.retain(|s| s != trimmed);
        self.search_history.insert(0, trimmed.to_string());
        self.search_history.truncate(8);
    }

    pub fn saved_rect_for(&self, pkg: Option<&str>) -> Option<SavedWindowRect> {
        match pkg {
            Some(p) if self.virtual_display.remember_app_windows => {
                self.app_window_rects.get(p).copied().filter(|r| r.is_valid())
            }
            None if self.virtual_display.remember_vd_window => {
                self.vd_window_rect.filter(|r| r.is_valid())
            }
            _ => None,
        }
    }

    pub fn save_rect_for(&mut self, pkg: Option<&str>, rect: SavedWindowRect) {
        if !rect.is_valid() {
            return;
        }
        match pkg {
            Some(p) if self.virtual_display.remember_app_windows => {
                self.app_window_rects.insert(p.to_string(), rect);
            }
            None if self.virtual_display.remember_vd_window => {
                self.vd_window_rect = Some(rect);
            }
            _ => {}
        }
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
    fn default_vd_uses_460x960_190dpi_and_safe_defaults() {
        let opts = MirrorOptions::default();
        assert_eq!(opts.max_fps, 0);
        assert!(!opts.stay_awake);
        assert!(!opts.turn_screen_off);
        assert!(opts.prevent_pc_sleep);

        let vd = VirtualDisplayOptions::default();
        assert!(vd.no_system_decorations);
        assert!(vd.show_live_fps);
        assert!(vd.flex_display);
        assert!(vd.remember_app_windows);
        assert_eq!(vd.scrcpy_spec_with_rect(None).as_deref(), Some("460x960/190"));
    }

    #[test]
    fn saved_window_rect_overrides_default_vd_dimensions() {
        let mut cfg = AppConfig::default();
        let rect = SavedWindowRect {
            x: 120,
            y: 80,
            width: 540,
            height: 1120,
        };
        cfg.save_rect_for(Some("com.tencent.mm"), rect);
        assert_eq!(cfg.saved_rect_for(Some("com.tencent.mm")), Some(rect));
        assert_eq!(
            cfg.virtual_display.scrcpy_spec_with_rect(Some(rect)).as_deref(),
            Some("540x1120/190")
        );

        let tmp = std::env::temp_dir().join("scrcpy_desk_test_config_v6.json");
        cfg.save_to(&tmp).unwrap();
        let loaded = AppConfig::load_from(&tmp);
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(loaded.saved_rect_for(Some("com.tencent.mm")), Some(rect));
    }

    #[test]
    fn default_favorites_and_recent_apps() {
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.pinned_tray_apps.len(), 2);
        assert_eq!(cfg.pinned_tray_apps[0].package, "com.tencent.mm");
        assert_eq!(cfg.pinned_tray_apps[1].package, "com.phoenix.read");

        cfg.record_recent_app("tv.danmaku.bili", "哔哩哔哩");
        cfg.record_search_term("微信");
        assert_eq!(cfg.recent_apps[0].package, "tv.danmaku.bili");
        assert_eq!(cfg.search_history[0], "微信");
    }
}
