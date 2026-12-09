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
            default_width: 1240,
            default_height: 2400,
            default_dpi: 420,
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
    /// Builds the `--new-display=...` spec using configured `default_width x default_height / default_dpi`.
    pub fn scrcpy_spec(&self) -> Option<String> {
        let dpi = if self.default_dpi > 0 {
            Some(self.default_dpi.clamp(80, 640))
        } else {
            None
        };
        if self.default_width == 0 || self.default_height == 0 {
            return dpi.map(|d| format!("/{}", d));
        }
        let w = (self.default_width.clamp(240, 4096) / 2) * 2;
        let h = (self.default_height.clamp(240, 4096) / 2) * 2;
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
    /// Optional aspect ratio: "", "16:9", "4:3", "1:1"
    pub aspect_ratio: String,
    /// Orientation / mirror: "auto", "0", "90", "180", "270", "flip0"
    pub orientation: String,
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
            aspect_ratio: String::new(),
            orientation: "auto".to_string(),
            bit_rate_mbps: 16,
            fps: 60,
            enable_mic: true,
        }
    }
}

impl CameraOptions {
    pub fn facing_label_i18n(&self, lang: Language) -> &'static str {
        match self.facing.as_str() {
            "front" => crate::i18n::t(lang, "前置摄像头", "Front Camera"),
            "external" => crate::i18n::t(lang, "外置摄像头", "External Camera"),
            _ => crate::i18n::t(lang, "后置摄像头", "Back Camera"),
        }
    }
}

/// Per-app custom display parameters configured via right-click context menu on any app icon.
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
            width: 1240,
            height: 2400,
            dpi: 420,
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
            return if self.dpi > 0 {
                Some(format!("/{}", self.dpi.clamp(80, 640)))
            } else {
                None
            };
        }
        let w = (self.width.clamp(240, 4096) / 2) * 2;
        let h = (self.height.clamp(240, 4096) / 2) * 2;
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MirrorOptions {
    /// 0 means native / unlimited resolution
    pub max_size: u32,
    /// Video bitrate in Mbps (e.g. 16 => "16M")
    pub video_bit_rate_mbps: u32,
    /// 0 means UNLIMITED (follow display max refresh rate — default!)
    pub max_fps: u32,
    /// "h264", "h265", "av1"
    pub video_codec: String,
    /// "auto", "direct3d12", "direct3d11", "vulkan", "opengl"
    pub render_driver: String,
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
    /// Enable synced video+audio jitter buffer delay for poor networks (default: false)
    pub network_buffer_enabled: bool,
    /// Network buffer delay in ms when enabled (100..=1000 ms, i.e. 0.1s..=1.0s; default: 300ms)
    pub network_buffer_ms: u32,
    /// Video buffering delay in ms (0 = lowest latency, up to 200ms)
    pub video_buffer_ms: u32,
    /// Audio buffering delay in ms (default 50ms)
    pub audio_buffer_ms: u32,
    /// Disable automatic clipboard synchronization (`--no-clipboard-autosync`)
    pub no_clipboard_autosync: bool,
    /// Keyboard injection mode: "sdk", "uhid", "aoa"
    pub keyboard_mode: String,
    /// Mouse injection mode: "sdk", "uhid", "aoa"
    pub mouse_mode: String,
}

impl Default for MirrorOptions {
    fn default() -> Self {
        Self {
            max_size: 0,
            video_bit_rate_mbps: 16,
            max_fps: 0,
            video_codec: "h264".to_string(),
            render_driver: "direct3d12".to_string(),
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
            network_buffer_enabled: false,
            network_buffer_ms: 300,
            video_buffer_ms: 0,
            audio_buffer_ms: 50,
            no_clipboard_autosync: false,
            keyboard_mode: "sdk".to_string(),
            mouse_mode: "sdk".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WirelessHistoryEntry {
    pub address: String,
    pub label: String,
    pub last_connected: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IconAppearance {
    Default,
    Dark,
    Tinted,
    Clear,
}

impl Default for IconAppearance {
    fn default() -> Self {
        Self::Default
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LockClockStyle {
    Rounded,
    Thin,
    Serif,
}

impl Default for LockClockStyle {
    fn default() -> Self {
        Self::Rounded
    }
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
    pub fm_grid_view: bool,
    pub fm_show_hidden: bool,
    pub auto_wifi_on_usb: bool,
    pub custom_scrcpy_path: String,
    pub custom_adb_path: String,
    pub capture_dir: String,
    pub push_target_dir: String,
    pub live_preview_enabled: bool,
    pub notifications_enabled: bool,
    /// iOS 26 Liquid Glass UI & Appearance options
    pub wallpaper: String,
    pub icon_appearance: IconAppearance,
    pub clear_icons: bool,
    pub reduce_transparency: bool,
    pub dynamic_island_enabled: bool,
    pub night_shift_enabled: bool,
    pub true_tone_enabled: bool,
    pub screen_brightness: u8,
    pub media_volume: u8,
    pub lock_clock_style: LockClockStyle,
    /// Persisted window geometry `[width, height, x, y]` (when valid and visible).
    pub window_bounds: Option<[f32; 4]>,
    pub device_aliases: BTreeMap<String, String>,
    pub wireless_history: Vec<WirelessHistoryEntry>,
    /// Per-app custom resolution/DPI/bitrate/audio overrides.
    pub app_overrides: BTreeMap<String, PerAppOverride>,
    pub pinned_tray_apps: Vec<PinnedTrayApp>,
    pub recent_apps: Vec<PinnedTrayApp>,
    pub search_history: Vec<String>,
    pub file_bookmarks: Vec<FileBookmark>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Language::Zh,
            theme: ThemeMode::Light,
            launch_mode: LaunchMode::VirtualDisplay,
            close_action: CloseAction::Ask,
            mirror: MirrorOptions::default(),
            virtual_display: VirtualDisplayOptions::default(),
            camera: CameraOptions::default(),
            fm_grid_view: false,
            fm_show_hidden: false,
            auto_wifi_on_usb: true,
            custom_scrcpy_path: String::new(),
            custom_adb_path: String::new(),
            capture_dir: paths::default_capture_dir().to_string_lossy().to_string(),
            push_target_dir: "/sdcard/Download".to_string(),
            live_preview_enabled: true,
            notifications_enabled: true,
            wallpaper: "wp-aurora".to_string(),
            icon_appearance: IconAppearance::Default,
            clear_icons: false,
            reduce_transparency: false,
            dynamic_island_enabled: true,
            night_shift_enabled: false,
            true_tone_enabled: true,
            screen_brightness: 100,
            media_volume: 75,
            lock_clock_style: LockClockStyle::Rounded,
            window_bounds: None,
            device_aliases: BTreeMap::new(),
            wireless_history: Vec::new(),
            app_overrides: BTreeMap::new(),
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
            // B4: 5 clean bookmarks fitting cleanly in one row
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
        let mut cfg: Self = match std::fs::read_to_string(path) {
            Ok(content) => match serde_json::from_str(&content) {
                Ok(parsed) => parsed,
                Err(_) => {
                    // Back up corrupted config instead of silently discarding user data
                    let bak = path.with_extension("json.bak");
                    let _ = std::fs::write(&bak, content);
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        };
        if (cfg.virtual_display.default_width == 460
            && cfg.virtual_display.default_height == 960
            && cfg.virtual_display.default_dpi == 190)
            || (cfg.virtual_display.default_width == 1080
                && cfg.virtual_display.default_height == 2400
                && cfg.virtual_display.default_dpi == 420)
        {
            cfg.virtual_display.default_width = 1240;
            cfg.virtual_display.default_height = 2400;
            cfg.virtual_display.default_dpi = 420;
        }
        cfg.mirror.network_buffer_ms = cfg.mirror.network_buffer_ms.clamp(100, 1000);
        cfg.mirror.video_bit_rate_mbps = cfg.mirror.video_bit_rate_mbps.clamp(1, 100);
        cfg.mirror.audio_bit_rate_kbps = cfg.mirror.audio_bit_rate_kbps.clamp(32, 512);
        cfg.virtual_display.default_width = cfg.virtual_display.default_width.clamp(240, 4096);
        cfg.virtual_display.default_height = cfg.virtual_display.default_height.clamp(240, 4096);
        cfg.virtual_display.default_dpi = cfg.virtual_display.default_dpi.clamp(80, 640);
        cfg.screen_brightness = cfg.screen_brightness.clamp(20, 100);
        cfg.media_volume = cfg.media_volume.min(100);
        if !matches!(
            cfg.wallpaper.as_str(),
            "wp-aurora" | "wp-ocean" | "wp-sunset" | "wp-night"
        ) {
            cfg.wallpaper = "wp-aurora".to_string();
        }
        // Keep legacy `clear_icons` flag synchronized with `icon_appearance`
        if cfg.clear_icons && cfg.icon_appearance == IconAppearance::Default {
            cfg.icon_appearance = IconAppearance::Clear;
        } else if cfg.icon_appearance == IconAppearance::Clear {
            cfg.clear_icons = true;
        }
        for ov in cfg.app_overrides.values_mut() {
            ov.width = ov.width.clamp(240, 4096);
            ov.height = ov.height.clamp(240, 4096);
            ov.dpi = ov.dpi.clamp(80, 640);
            ov.video_bit_rate_mbps = ov.video_bit_rate_mbps.clamp(1, 100);
            ov.max_fps = ov.max_fps.min(360);
        }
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
        let tmp_path = path.with_extension("json.tmp");
        std::fs::write(&tmp_path, &json).map_err(|e| format!("写入临时配置失败: {}", e))?;
        if let Err(_rename_err) = std::fs::rename(&tmp_path, path) {
            // Fallback for cross-filesystem or locked file edge cases on Windows
            std::fs::write(path, &json).map_err(|e| format!("写入配置失败: {}", e))?;
            let _ = std::fs::remove_file(&tmp_path);
        }
        Ok(())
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

    #[allow(dead_code)]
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

    #[allow(dead_code)]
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
        assert_eq!(vd.scrcpy_spec().as_deref(), Some("1240x2400/420"));
    }

    #[test]
    fn per_app_custom_override_persists() {
        let mut cfg = AppConfig::default();
        cfg.app_overrides.insert(
            "com.tencent.mm".to_string(),
            PerAppOverride {
                width: 540,
                height: 1120,
                dpi: 220,
                ..PerAppOverride::default()
            },
        );
        let tmp = std::env::temp_dir().join("scrcpy_desk_test_config_v7.json");
        cfg.save_to(&tmp).unwrap();
        let loaded = AppConfig::load_from(&tmp);
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(
            loaded.app_overrides["com.tencent.mm"].vd_spec().as_deref(),
            Some("540x1120/220")
        );
        assert_eq!(loaded.file_bookmarks.len(), 5);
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

    #[test]
    fn ios26_defaults_and_clamping_work() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.wallpaper, "wp-aurora");
        assert_eq!(cfg.icon_appearance, IconAppearance::Default);
        assert!(cfg.dynamic_island_enabled);
        assert_eq!(cfg.screen_brightness, 100);
        assert_eq!(cfg.media_volume, 75);
        assert_eq!(cfg.lock_clock_style, LockClockStyle::Rounded);

        let tmp = std::env::temp_dir().join("scrcpy_desk_test_clamp_v022.json");
        let raw = r#"{
            "wallpaper": "invalid-wp",
            "clear_icons": true,
            "screen_brightness": 3,
            "media_volume": 250,
            "app_overrides": {
                "com.demo.app": {
                    "width": 100,
                    "height": 9000,
                    "dpi": 40,
                    "video_bit_rate_mbps": 999,
                    "max_fps": 500
                }
            }
        }"#;
        std::fs::write(&tmp, raw).unwrap();
        let loaded = AppConfig::load_from(&tmp);
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(loaded.wallpaper, "wp-aurora");
        assert_eq!(loaded.icon_appearance, IconAppearance::Clear);
        assert!(loaded.clear_icons);
        assert_eq!(loaded.screen_brightness, 20);
        assert_eq!(loaded.media_volume, 100);
        let ov = &loaded.app_overrides["com.demo.app"];
        assert_eq!(ov.width, 240);
        assert_eq!(ov.height, 4096);
        assert_eq!(ov.dpi, 80);
        assert_eq!(ov.video_bit_rate_mbps, 100);
        assert_eq!(ov.max_fps, 360);
    }

    #[test]
    fn corrupt_config_creates_backup_and_falls_back() {
        let tmp = std::env::temp_dir().join("scrcpy_desk_test_corrupt_v022.json");
        let bak = tmp.with_extension("json.bak");
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(&bak);
        std::fs::write(&tmp, "{not valid json!!!").unwrap();

        let loaded = AppConfig::load_from(&tmp);
        assert_eq!(loaded.wallpaper, "wp-aurora");
        assert!(bak.is_file());
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "{not valid json!!!");

        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(&bak);
    }
}
