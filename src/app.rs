use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{self, ColorImage, Pos2, TextureHandle, TextureOptions};

use crate::adb::{self, ConnectionKind, DeviceInfo, DeviceState, KeyAction, PhoneNotification, RemoteFileEntry};
use crate::config::{AppConfig, FileBookmark, LaunchMode, PerAppOverride, ThemeMode};
use crate::paths;
use crate::scrcpy::{self, AndroidAppInfo, ScrcpyEvent, ScrcpyManager};
use crate::system;
use crate::tray::{TrayCommand, TrayController};
use crate::ui;

pub const GITHUB_REPO_URL: &str = "https://github.com/1hwsawf/scrcpy-desk";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Deck,
    Files,
    Wireless,
    Preferences,
    Logs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Success,
    Warn,
    Error,
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: LogLevel,
    pub source: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub level: LogLevel,
    pub message: String,
    pub created_at: Instant,
    pub open_folder: Option<PathBuf>,
    /// Optional click action: launch (serial, package, app_name) in Virtual Display!
    pub launch_vd_app: Option<(String, String, String)>,
}

#[derive(Debug, Clone)]
pub struct ThemeRevealAnim {
    pub origin: Pos2,
    pub started_at: Instant,
    pub target_theme: ThemeMode,
    pub switched_theme: bool,
}

#[derive(Debug, Clone)]
pub struct NotificationCard {
    pub serial: String,
    pub package: String,
    pub app_name: String,
    pub title: String,
    pub text: String,
    pub received_at: Instant,
}

#[derive(Debug, Clone)]
pub enum BgMessage {
    EnvChecked {
        adb_version: Result<String, String>,
        scrcpy_version: Result<String, String>,
    },
    DevicesUpdated(Result<Vec<DeviceInfo>, String>),
    AppsLoaded {
        serial: String,
        result: Result<Vec<AndroidAppInfo>, String>,
    },
    PreviewCaptured {
        serial: String,
        result: Result<(usize, usize, Vec<u8>), String>,
    },
    DirListed {
        serial: String,
        path: String,
        result: Result<Vec<RemoteFileEntry>, String>,
    },
    NotificationsPolled {
        serial: String,
        result: Result<Vec<PhoneNotification>, String>,
    },
    ActionFinished {
        level: LogLevel,
        source: String,
        message: String,
        refresh_devices: bool,
        refresh_dir: bool,
        open_folder: Option<PathBuf>,
        wireless_connected: Option<(String, String)>,
    },
    Scrcpy(ScrcpyEvent),
}

pub struct ScrcpyDeskApp {
    pub config: AppConfig,
    pub active_tab: ActiveTab,
    pub tab_switched_at: Instant,
    pub device_switched_at: Instant,
    pub monitor_max_fps: u32,

    // Circular theme transition animation
    pub theme_reveal: Option<ThemeRevealAnim>,

    // Device state
    pub devices: Vec<DeviceInfo>,
    pub selected_serial: Option<String>,
    pub editing_alias_serial: Option<String>,
    pub alias_draft: String,
    pub is_refreshing: bool,
    pub busy_label: Option<String>,
    pub last_refresh: Instant,

    // Live 10s screen preview state
    pub preview_textures: HashMap<String, TextureHandle>,
    pub last_preview_fetch: Instant,
    pub is_fetching_preview: bool,

    // Chinese App List & Per-App Override Editor
    pub device_apps: HashMap<String, Vec<AndroidAppInfo>>,
    pub loading_apps: bool,
    pub app_search_filter: String,
    pub app_show_system: bool,
    pub editing_app_override: Option<(String, String, PerAppOverride)>,

    // Full-Screen File Manager state
    pub fm_current_dir: String,
    pub fm_entries: Vec<RemoteFileEntry>,
    pub fm_loading: bool,
    pub fm_error: Option<String>,
    pub fm_new_folder_name: String,
    pub fm_show_new_folder: bool,
    pub fm_search: String,

    // Phone Notification Bridge state
    pub seen_notifications: HashSet<String>,
    pub initialized_notif_baseline: HashSet<String>,
    pub last_notif_poll: Instant,
    pub is_polling_notifs: bool,
    pub live_notifications: Vec<NotificationCard>,

    // Environment state
    pub adb_version: Option<String>,
    pub adb_error: Option<String>,
    pub scrcpy_version: Option<String>,
    pub scrcpy_error: Option<String>,

    // Wireless form inputs
    pub wifi_ip_input: String,
    pub wifi_port_input: String,
    pub pair_addr_input: String,
    pub pair_code_input: String,

    // Processes, tray, anti-sleep, logs & toasts
    pub scrcpy: ScrcpyManager,
    pub tray: TrayController,
    pub sleep_prevented: bool,
    pub logs: Vec<LogEntry>,
    pub log_filter: Option<LogLevel>,
    pub toasts: Vec<Toast>,

    // Demo visual preview mode (only activated when launched with --demo)
    pub demo_mode: bool,
    pub demo_running: HashMap<String, LaunchMode>,

    // Background channel
    tx: Sender<BgMessage>,
    rx: Receiver<BgMessage>,
    ctx: egui::Context,
}

impl ScrcpyDeskApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        icon_rgba: Vec<u8>,
        icon_size: u32,
        demo_mode: bool,
        initial_theme: Option<ThemeMode>,
        initial_tab: Option<ActiveTab>,
        initial_mode: Option<LaunchMode>,
    ) -> Self {
        ui::theme::configure_fonts(&cc.egui_ctx);

        let mut config = AppConfig::load();
        if let Some(t) = initial_theme {
            config.theme = t;
        }
        if let Some(m) = initial_mode {
            config.launch_mode = m;
        }

        if !demo_mode {
            system::register_uri_protocol();
        }

        let monitor_max_fps = system::detect_monitor_max_fps();
        let tray = TrayController::new(
            icon_rgba,
            icon_size,
            icon_size,
            &config.pinned_tray_apps,
            "等待设备连接",
        );

        let (tx, rx) = mpsc::channel();
        let now = Instant::now();

        let mut app = Self {
            config,
            active_tab: initial_tab.unwrap_or(ActiveTab::Deck),
            tab_switched_at: now - Duration::from_secs(2),
            device_switched_at: now - Duration::from_secs(2),
            monitor_max_fps,
            theme_reveal: None,
            devices: Vec::new(),
            selected_serial: None,
            editing_alias_serial: None,
            alias_draft: String::new(),
            is_refreshing: false,
            busy_label: None,
            last_refresh: now - Duration::from_secs(600),
            preview_textures: HashMap::new(),
            last_preview_fetch: now - Duration::from_secs(60),
            is_fetching_preview: false,
            device_apps: HashMap::new(),
            loading_apps: false,
            app_search_filter: String::new(),
            app_show_system: false,
            editing_app_override: None,
            fm_current_dir: "/sdcard/Download".to_string(),
            fm_entries: Vec::new(),
            fm_loading: false,
            fm_error: None,
            fm_new_folder_name: String::new(),
            fm_show_new_folder: false,
            fm_search: String::new(),
            seen_notifications: HashSet::new(),
            initialized_notif_baseline: HashSet::new(),
            last_notif_poll: now - Duration::from_secs(10),
            is_polling_notifs: false,
            live_notifications: Vec::new(),
            adb_version: None,
            adb_error: None,
            scrcpy_version: None,
            scrcpy_error: None,
            wifi_ip_input: String::new(),
            wifi_port_input: "5555".to_string(),
            pair_addr_input: String::new(),
            pair_code_input: String::new(),
            scrcpy: ScrcpyManager::new(),
            tray,
            sleep_prevented: false,
            logs: Vec::new(),
            log_filter: None,
            toasts: Vec::new(),
            demo_mode,
            demo_running: HashMap::new(),
            tx,
            rx,
            ctx: cc.egui_ctx.clone(),
        };

        if demo_mode {
            app.populate_demo_state();
        } else {
            app.push_log(
                LogLevel::Info,
                "系统",
                format!(
                    "Scrcpy Desk v3.0 已启动（显示器最大刷新率 {}Hz，已连接时每5分钟自动刷新）",
                    monitor_max_fps
                ),
            );
            app.check_environment();
            app.refresh_devices();
        }

        app
    }

    fn populate_demo_state(&mut self) {
        self.adb_version = Some("Android Debug Bridge version 1.0.41".to_string());
        self.scrcpy_version = Some("scrcpy 5.0.1".to_string());
        let serial = "adb-a237edab-XekPXb._adb-tls-connect._tcp".to_string();
        self.devices = vec![
            DeviceInfo {
                serial: serial.clone(),
                state: DeviceState::Online,
                connection: ConnectionKind::Wifi,
                model: "Redmi 23049RAD8C".to_string(),
                product: "marble".to_string(),
                android_version: "Android 17".to_string(),
                resolution: "1080x2400".to_string(),
                battery_level: Some(47),
                is_charging: false,
                wifi_ip: Some("192.168.1.108".to_string()),
                wifi_ssid: Some("Home_5G".to_string()),
            },
            DeviceInfo {
                serial: "R5CW309X8KL".to_string(),
                state: DeviceState::Online,
                connection: ConnectionKind::Usb,
                model: "Pixel 9 Pro".to_string(),
                product: "caiman".to_string(),
                android_version: "Android 15".to_string(),
                resolution: "1280x2856".to_string(),
                battery_level: Some(86),
                is_charging: true,
                wifi_ip: Some("192.168.1.42".to_string()),
                wifi_ssid: Some("Home_5G".to_string()),
            },
        ];
        self.config
            .device_aliases
            .insert(serial.clone(), "红米主力机".to_string());
        self.selected_serial = Some(serial.clone());

        self.device_apps.insert(
            serial.clone(),
            vec![
                AndroidAppInfo { name: "微信".into(), package: "com.tencent.mm".into(), is_system: false },
                AndroidAppInfo { name: "哔哩哔哩".into(), package: "tv.danmaku.bili".into(), is_system: false },
                AndroidAppInfo { name: "抖音".into(), package: "com.ss.android.ugc.aweme".into(), is_system: false },
                AndroidAppInfo { name: "小红书".into(), package: "com.xingin.xhs".into(), is_system: false },
                AndroidAppInfo { name: "支付宝".into(), package: "com.eg.android.AlipayGphone".into(), is_system: false },
                AndroidAppInfo { name: "淘宝".into(), package: "com.taobao.taobao".into(), is_system: false },
                AndroidAppInfo { name: "网易云音乐".into(), package: "com.netease.cloudmusic".into(), is_system: false },
                AndroidAppInfo { name: "高德地图".into(), package: "com.autonavi.minimap".into(), is_system: false },
                AndroidAppInfo { name: "QQ".into(), package: "com.tencent.mobileqq".into(), is_system: false },
                AndroidAppInfo { name: "知乎".into(), package: "com.zhihu.android".into(), is_system: false },
                AndroidAppInfo { name: "酷安".into(), package: "com.coolapk.market".into(), is_system: false },
                AndroidAppInfo { name: "闲鱼".into(), package: "com.taobao.idlefish".into(), is_system: false },
                AndroidAppInfo { name: "飞书".into(), package: "com.ss.android.lark".into(), is_system: false },
                AndroidAppInfo { name: "夸克".into(), package: "com.quark.browser".into(), is_system: false },
                AndroidAppInfo { name: "美团".into(), package: "com.sankuai.meituan".into(), is_system: false },
                AndroidAppInfo { name: "系统设置".into(), package: "com.android.settings".into(), is_system: true },
            ],
        );

        self.fm_entries = vec![
            RemoteFileEntry {
                name: "WeChat_Files".into(),
                full_path: "/sdcard/Download/WeChat_Files".into(),
                is_dir: true,
                size_bytes: 4096,
                modified: "2026-12-02 11:20".into(),
            },
            RemoteFileEntry {
                name: "bilibili_v8.12.apk".into(),
                full_path: "/sdcard/Download/bilibili_v8.12.apk".into(),
                is_dir: false,
                size_bytes: 134_637_568,
                modified: "2026-12-02 10:42".into(),
            },
            RemoteFileEntry {
                name: "Screenshot_20261202.png".into(),
                full_path: "/sdcard/Download/Screenshot_20261202.png".into(),
                is_dir: false,
                size_bytes: 2_726_297,
                modified: "2026-12-02 09:15".into(),
            },
            RemoteFileEntry {
                name: "screen_record_144fps.mp4".into(),
                full_path: "/sdcard/Download/screen_record_144fps.mp4".into(),
                is_dir: false,
                size_bytes: 48_444_211,
                modified: "2026-12-01 22:08".into(),
            },
        ];

        self.live_notifications.push(NotificationCard {
            serial,
            package: "com.tencent.mm".into(),
            app_name: "微信".into(),
            title: "文件传输助手".into(),
            text: "点击此通知即可直接用虚拟显示器打开微信".into(),
            received_at: Instant::now(),
        });

        self.push_log(LogLevel::Success, "环境", "scrcpy 5.0.1 + ADB 1.0.41 就绪（内置便携版）");
    }

    pub fn trigger_theme_toggle(&mut self, button_center: Pos2) {
        let target_theme = match self.config.theme {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        };
        self.theme_reveal = Some(ThemeRevealAnim {
            origin: button_center,
            started_at: Instant::now(),
            target_theme,
            switched_theme: false,
        });
    }

    pub fn switch_tab(&mut self, tab: ActiveTab) {
        if self.active_tab != tab {
            self.active_tab = tab;
            self.tab_switched_at = Instant::now();
            if tab == ActiveTab::Files {
                self.load_remote_dir(&self.fm_current_dir.clone());
            }
        }
    }

    pub fn select_device(&mut self, serial: String) {
        if self.selected_serial.as_deref() != Some(serial.as_str()) {
            self.selected_serial = Some(serial.clone());
            self.editing_alias_serial = None;
            self.device_switched_at = Instant::now();
            if !self.device_apps.contains_key(&serial) {
                self.load_device_apps(&serial);
            }
            if self.active_tab == ActiveTab::Files {
                self.load_remote_dir(&self.fm_current_dir.clone());
            }
            if self.config.live_preview_enabled {
                self.capture_preview_now(&serial);
            }
        }
    }

    pub fn is_device_mirroring(&self, serial: &str) -> bool {
        self.scrcpy.is_any_running_for(serial) || self.demo_running.contains_key(serial)
    }

    pub fn device_running_mode(&self, serial: &str) -> Option<LaunchMode> {
        self.scrcpy
            .running_mode(serial)
            .or_else(|| self.demo_running.get(serial).copied())
    }

    pub fn has_online_device(&self) -> bool {
        self.devices.iter().any(|d| d.state == DeviceState::Online)
    }

    pub fn selected_device(&self) -> Option<&DeviceInfo> {
        let sel = self.selected_serial.as_deref()?;
        self.devices.iter().find(|d| d.serial == sel)
    }

    pub fn device_display_name(&self, dev: &DeviceInfo) -> String {
        let alias = self.config.device_aliases.get(&dev.serial).map(|s| s.as_str());
        dev.display_name(alias)
    }

    pub fn app_chinese_name(&self, serial: &str, package: &str) -> String {
        if let Some(apps) = self.device_apps.get(serial) {
            if let Some(found) = apps.iter().find(|a| a.package == package) {
                return found.name.clone();
            }
        }
        if let Some(pin) = self
            .config
            .pinned_tray_apps
            .iter()
            .find(|p| p.package == package)
        {
            return pin.name.clone();
        }
        package.rsplit('.').next().unwrap_or(package).to_string()
    }

    pub fn save_config(&mut self) {
        if let Err(e) = self.config.save() {
            self.push_log(LogLevel::Error, "配置", e);
        }
    }

    pub fn push_log(&mut self, level: LogLevel, source: impl Into<String>, message: impl Into<String>) {
        self.logs.push(LogEntry {
            timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            level,
            source: source.into(),
            message: message.into(),
        });
        if self.logs.len() > 500 {
            let drain = self.logs.len() - 500;
            self.logs.drain(0..drain);
        }
    }

    pub fn push_toast(&mut self, level: LogLevel, message: impl Into<String>, open_folder: Option<PathBuf>) {
        self.toasts.push(Toast {
            level,
            message: message.into(),
            created_at: Instant::now(),
            open_folder,
            launch_vd_app: None,
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn push_notification_toast(
        &mut self,
        serial: String,
        package: String,
        app_name: String,
        title: String,
        body: String,
    ) {
        let summary = if title.is_empty() {
            format!("{}：{}", app_name, body)
        } else if body.is_empty() {
            format!("{} · {}", app_name, title)
        } else {
            format!("{} · {}：{}", app_name, title, body)
        };
        let short: String = if summary.chars().count() > 56 {
            format!("{}…", summary.chars().take(55).collect::<String>())
        } else {
            summary
        };
        self.toasts.push(Toast {
            level: LogLevel::Info,
            message: short,
            created_at: Instant::now(),
            open_folder: None,
            launch_vd_app: Some((serial, package, app_name)),
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn check_environment(&mut self) {
        if self.demo_mode {
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let scrcpy_path = self.config.resolved_scrcpy_path();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            let adb_version = adb::check_version(&adb_path);
            let scrcpy_version = scrcpy::check_version(&scrcpy_path);
            let _ = tx.send(BgMessage::EnvChecked {
                adb_version,
                scrcpy_version,
            });
            ctx.request_repaint();
        });
    }

    pub fn refresh_devices(&mut self) {
        if self.demo_mode || self.is_refreshing {
            return;
        }
        self.is_refreshing = true;
        self.last_refresh = Instant::now();

        let adb_path = self.config.resolved_adb_path();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            let res = adb::list_devices(&adb_path);
            let _ = tx.send(BgMessage::DevicesUpdated(res));
            ctx.request_repaint();
        });
    }

    pub fn load_device_apps(&mut self, serial: &str) {
        if self.demo_mode || self.loading_apps {
            return;
        }
        self.loading_apps = true;
        let scrcpy_path = self.config.resolved_scrcpy_path();
        let adb_path = self.config.resolved_adb_path();
        let serial = serial.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            let result = scrcpy::list_device_apps(&scrcpy_path, &adb_path, &serial);
            let _ = tx.send(BgMessage::AppsLoaded { serial, result });
            ctx.request_repaint();
        });
    }

    pub fn capture_preview_now(&mut self, serial: &str) {
        if self.demo_mode || self.is_fetching_preview {
            return;
        }
        self.is_fetching_preview = true;
        self.last_preview_fetch = Instant::now();
        let adb_path = self.config.resolved_adb_path();
        let serial = serial.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            let result = adb::capture_preview_rgba(&adb_path, &serial);
            let _ = tx.send(BgMessage::PreviewCaptured { serial, result });
            ctx.request_repaint();
        });
    }

    pub fn load_remote_dir(&mut self, path: &str) {
        let norm = adb::normalize_remote_path(path);
        self.fm_current_dir = norm.clone();
        if self.demo_mode {
            return;
        }
        let Some(serial) = self
            .selected_device()
            .filter(|d| d.state == DeviceState::Online)
            .map(|d| d.serial.clone())
        else {
            self.fm_entries.clear();
            self.fm_error = Some("请先连接一台已授权的 Android 设备".to_string());
            return;
        };
        self.fm_loading = true;
        self.fm_error = None;
        let adb_path = self.config.resolved_adb_path();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            let result = adb::list_remote_dir(&adb_path, &serial, &norm);
            let _ = tx.send(BgMessage::DirListed {
                serial,
                path: norm,
                result,
            });
            ctx.request_repaint();
        });
    }

    pub fn create_remote_folder(&mut self, folder_name: &str) {
        let trimmed = folder_name.trim();
        if trimmed.is_empty() {
            return;
        }
        let Some(dev) = self.selected_device().filter(|d| d.state == DeviceState::Online) else {
            return;
        };
        let target = format!("{}/{}", self.fm_current_dir.trim_end_matches('/'), trimmed);
        if self.demo_mode {
            self.fm_entries.insert(
                0,
                RemoteFileEntry {
                    name: trimmed.to_string(),
                    full_path: target,
                    is_dir: true,
                    size_bytes: 4096,
                    modified: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
                },
            );
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let serial = dev.serial.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            let msg = match adb::make_remote_dir(&adb_path, &serial, &target) {
                Ok(_) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "文件".into(),
                    message: format!("已新建目录：{}", target),
                    refresh_devices: false,
                    refresh_dir: true,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "文件".into(),
                    message: e,
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn download_remote_file(&mut self, entry: &RemoteFileEntry) {
        let Some(dev) = self.selected_device().filter(|d| d.state == DeviceState::Online) else {
            return;
        };
        let Some(dest) = rfd::FileDialog::new()
            .set_title("选择电脑保存位置")
            .set_file_name(&entry.name)
            .save_file()
        else {
            return;
        };
        if self.demo_mode {
            self.push_toast(LogLevel::Success, format!("已下载 {}（演示模式）", entry.name), None);
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let serial = dev.serial.clone();
        let remote = entry.full_path.clone();
        let name = entry.name.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some(format!("正在下载 {}…", name));

        std::thread::spawn(move || {
            let msg = match adb::pull_file(&adb_path, &serial, &remote, &dest) {
                Ok(_) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "下载".into(),
                    message: format!("已下载至电脑：{}", name),
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: dest.parent().map(|p| p.to_path_buf()),
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "下载".into(),
                    message: e,
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn delete_remote_entry(&mut self, entry: &RemoteFileEntry) {
        let Some(dev) = self.selected_device().filter(|d| d.state == DeviceState::Online) else {
            return;
        };
        if self.demo_mode {
            self.fm_entries.retain(|e| e.full_path != entry.full_path);
            self.push_toast(LogLevel::Info, format!("已删除 {}", entry.name), None);
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let serial = dev.serial.clone();
        let remote = entry.full_path.clone();
        let name = entry.name.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            let msg = match adb::delete_remote_path(&adb_path, &serial, &remote) {
                Ok(_) => BgMessage::ActionFinished {
                    level: LogLevel::Info,
                    source: "文件".into(),
                    message: format!("已删除手机文件：{}", name),
                    refresh_devices: false,
                    refresh_dir: true,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "文件".into(),
                    message: e,
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn add_current_dir_bookmark(&mut self) {
        let path = self.fm_current_dir.clone();
        if self.config.file_bookmarks.iter().any(|b| b.path == path) {
            self.push_toast(LogLevel::Info, "该目录已在书签中", None);
            return;
        }
        let name = path
            .rsplit('/')
            .find(|s| !s.is_empty())
            .unwrap_or("书签")
            .to_string();
        self.config.file_bookmarks.push(FileBookmark { name: name.clone(), path });
        self.save_config();
        self.push_toast(LogLevel::Success, format!("已收藏书签：{}", name), None);
    }

    pub fn start_session(&mut self, serial: &str, mode: LaunchMode, record: bool) {
        self.start_app_session(serial, mode, None, record);
    }

    pub fn start_app_session(
        &mut self,
        serial: &str,
        mode: LaunchMode,
        app_target: Option<(&str, &str)>,
        record: bool,
    ) {
        let Some(dev) = self.devices.iter().find(|d| d.serial == serial).cloned() else {
            return;
        };
        let name = self.device_display_name(&dev);
        let mode_label = if let Some((_, app_cn)) = app_target {
            if mode == LaunchMode::VirtualDisplay {
                format!("虚拟屏「{}」", app_cn)
            } else {
                format!("主屏「{}」", app_cn)
            }
        } else if mode == LaunchMode::VirtualDisplay {
            "虚拟显示器".to_string()
        } else {
            "实体主屏".to_string()
        };

        if self.demo_mode {
            self.demo_running.insert(dev.serial.clone(), mode);
            self.push_toast(
                LogLevel::Success,
                format!("已启动 {} {}（演示模式）", name, mode_label),
                None,
            );
            return;
        }

        let scrcpy_path = self.config.resolved_scrcpy_path();
        let adb_path = self.config.resolved_adb_path();
        let record_dir = if record {
            Some(self.config.resolved_capture_dir())
        } else {
            None
        };
        let per_app_ov = app_target.and_then(|(pkg, _)| self.config.app_overrides.get(pkg)).cloned();

        let (ev_tx, ev_rx) = mpsc::channel();
        let bg_tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            while let Ok(ev) = ev_rx.recv() {
                let _ = bg_tx.send(BgMessage::Scrcpy(ev));
                ctx.request_repaint();
            }
        });

        match self.scrcpy.start_session(
            &scrcpy_path,
            &adb_path,
            &dev.serial,
            &name,
            mode,
            &self.config.mirror,
            &self.config.virtual_display,
            per_app_ov.as_ref(),
            app_target,
            record_dir.as_deref(),
            ev_tx,
        ) {
            Ok((rec_path, cmd_line)) => {
                self.push_log(LogLevel::Info, "命令", cmd_line);
                let msg = if let Some(p) = rec_path {
                    format!(
                        "已启动 {} {}并录屏 → {}",
                        name,
                        mode_label,
                        p.file_name().unwrap_or_default().to_string_lossy()
                    )
                } else {
                    format!("已启动 {} {}", name, mode_label)
                };
                self.push_log(LogLevel::Success, "投屏", &msg);
                self.push_toast(LogLevel::Success, msg, None);
            }
            Err(e) => {
                self.push_log(LogLevel::Error, "投屏", &e);
                self.push_toast(LogLevel::Error, e, None);
            }
        }
    }

    pub fn create_app_desktop_shortcut(&mut self, serial: &str, app_info: &AndroidAppInfo) {
        let Some(dev) = self.devices.iter().find(|d| d.serial == serial).cloned() else {
            return;
        };
        let dev_name = self.device_display_name(&dev);
        let scrcpy_path = self.config.resolved_scrcpy_path();
        let per_app_ov = self.config.app_overrides.get(&app_info.package);
        let args = scrcpy::build_scrcpy_args(
            &dev.serial,
            &dev_name,
            LaunchMode::VirtualDisplay,
            &self.config.mirror,
            &self.config.virtual_display,
            per_app_ov,
            Some((&app_info.package, &app_info.name)),
            None,
        );
        let shortcut_title = format!("{} (虚拟屏)", app_info.name);
        match system::create_desktop_shortcut(&shortcut_title, &scrcpy_path, &args) {
            Ok(path) => {
                let msg = format!(
                    "已创建桌面快捷方式：{}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
                self.push_log(LogLevel::Success, "快捷方式", &msg);
                self.push_toast(LogLevel::Success, msg, path.parent().map(|p| p.to_path_buf()));
            }
            Err(e) => {
                self.push_log(LogLevel::Error, "快捷方式", &e);
                self.push_toast(LogLevel::Error, e, None);
            }
        }
    }

    pub fn stop_mirror(&mut self, serial: &str) {
        if self.demo_mode {
            self.demo_running.remove(serial);
            self.push_toast(LogLevel::Info, "已停止投屏会话", None);
            return;
        }

        if let Some((mode, rec_path)) = self.scrcpy.stop_mirror(serial) {
            let label = if mode == LaunchMode::VirtualDisplay {
                "虚拟显示器"
            } else {
                "投屏"
            };
            if let Some(p) = rec_path {
                let dir = p.parent().map(|d| d.to_path_buf());
                let msg = format!(
                    "已停止{}并保存录屏：{}",
                    label,
                    p.file_name().unwrap_or_default().to_string_lossy()
                );
                self.push_log(LogLevel::Success, "录屏", &msg);
                self.push_toast(LogLevel::Success, msg, dir);
            } else {
                let msg = format!("已停止 {}", label);
                self.push_log(LogLevel::Info, label, &msg);
                self.push_toast(LogLevel::Info, msg, None);
            }
        }
    }

    pub fn take_screenshot(&mut self, serial: &str) {
        let Some(dev) = self.devices.iter().find(|d| d.serial == serial).cloned() else {
            return;
        };
        let label = self.device_display_name(&dev);
        if self.demo_mode {
            self.push_toast(LogLevel::Success, format!("已保存 {} 截图（演示模式）", label), None);
            return;
        }

        let adb_path = self.config.resolved_adb_path();
        let capture_dir = self.config.resolved_capture_dir();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some("正在截屏…".to_string());

        std::thread::spawn(move || {
            let msg = match adb::take_screenshot(&adb_path, &dev.serial, &capture_dir, &label) {
                Ok(saved) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "截屏".into(),
                    message: format!("截图已保存：{}", saved.file_name().unwrap_or_default().to_string_lossy()),
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: saved.parent().map(|p| p.to_path_buf()),
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "截屏".into(),
                    message: e,
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn pick_and_install_apk(&mut self, serial: &str) {
        let serial = serial.to_string();
        if let Some(path) = rfd::FileDialog::new()
            .set_title("选择要安装的 APK 文件")
            .add_filter("Android 应用包", &["apk"])
            .pick_file()
        {
            self.install_apk_path(&serial, path);
        }
    }

    pub fn install_apk_path(&mut self, serial: &str, apk_path: PathBuf) {
        let fname = apk_path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if self.demo_mode {
            self.push_toast(LogLevel::Success, format!("已安装 {}（演示模式）", fname), None);
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let serial = serial.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some(format!("正在安装 {}…", fname));
        self.push_log(LogLevel::Info, "APK", format!("开始安装 {} 到 {}", fname, serial));

        std::thread::spawn(move || {
            let msg = match adb::install_apk(&adb_path, &serial, &apk_path) {
                Ok(_) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "APK".into(),
                    message: format!("APK 安装成功：{}", fname),
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "APK".into(),
                    message: e,
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn pick_and_push_file_to(&mut self, serial: &str, target_dir: &str) {
        let serial = serial.to_string();
        let dir = target_dir.to_string();
        if let Some(path) = rfd::FileDialog::new()
            .set_title("选择要上传到手机的文件")
            .pick_file()
        {
            self.push_file_path_to(&serial, path, &dir);
        }
    }

    pub fn push_file_path_to(&mut self, serial: &str, local_path: PathBuf, target_dir: &str) {
        let remote_dir = target_dir.to_string();
        let fname = local_path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if self.demo_mode {
            self.push_toast(LogLevel::Success, format!("已上传 {} → {}", fname, remote_dir), None);
            return;
        }

        let adb_path = self.config.resolved_adb_path();
        let serial = serial.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some(format!("正在上传 {}…", fname));
        self.push_log(LogLevel::Info, "传输", format!("正在上传 {} → {}", fname, remote_dir));

        std::thread::spawn(move || {
            let msg = match adb::push_file(&adb_path, &serial, &local_path, &remote_dir) {
                Ok(_) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "传输".into(),
                    message: format!("文件已上传至 {}/{}", remote_dir.trim_end_matches('/'), fname),
                    refresh_devices: false,
                    refresh_dir: true,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "传输".into(),
                    message: e,
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn send_key_action(&mut self, serial: &str, action: KeyAction, label: &str) {
        if self.demo_mode {
            self.push_toast(LogLevel::Info, format!("已执行：{}", label), None);
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let serial = serial.to_string();
        let label = label.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            let msg = match adb::send_key_action(&adb_path, &serial, action) {
                Ok(()) => BgMessage::ActionFinished {
                    level: LogLevel::Info,
                    source: "电源".into(),
                    message: format!("已执行：{}", label),
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "电源".into(),
                    message: e,
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn switch_usb_to_wifi(&mut self, serial: &str, label: &str) {
        if self.demo_mode {
            self.push_toast(LogLevel::Success, format!("{} 已切换至无线连接（演示模式）", label), None);
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let serial = serial.to_string();
        let label = label.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some("正在开启无线调试…".to_string());

        std::thread::spawn(move || {
            let msg = match adb::enable_tcpip_and_connect(&adb_path, &serial, 5555) {
                Ok(addr) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "无线".into(),
                    message: format!("无线连接成功：{}（现在可安全拔掉数据线）", addr),
                    refresh_devices: true,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: Some((addr, label)),
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "无线".into(),
                    message: e,
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn connect_wireless_address(&mut self, raw_address: &str, label: &str) {
        let addr = raw_address.trim().to_string();
        if addr.is_empty() {
            self.push_toast(LogLevel::Warn, "请先输入设备 IP 地址", None);
            return;
        }
        if self.demo_mode {
            self.push_toast(LogLevel::Success, format!("已连接 {}（演示模式）", addr), None);
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let label = label.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some(format!("正在连接 {}…", addr));

        std::thread::spawn(move || {
            let msg = match adb::connect_wireless(&adb_path, &addr) {
                Ok(connected) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "无线".into(),
                    message: format!("已连接无线设备：{}", connected),
                    refresh_devices: true,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: Some((connected, label)),
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "无线".into(),
                    message: e,
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn pair_wireless_device(&mut self, addr: &str, code: &str) {
        let addr = addr.trim().to_string();
        let code = code.trim().to_string();
        if self.demo_mode {
            self.push_toast(LogLevel::Success, "无线配对成功（演示模式）", None);
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some("正在配对无线调试…".to_string());

        std::thread::spawn(move || {
            let msg = match adb::pair_wireless(&adb_path, &addr, &code) {
                Ok(out) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "配对".into(),
                    message: format!("配对成功 ({})", out),
                    refresh_devices: true,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "配对".into(),
                    message: e,
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn remove_or_disconnect_device(&mut self, serial: &str) {
        self.stop_mirror(serial);
        self.config.device_aliases.remove(serial);
        self.config
            .wireless_history
            .retain(|h| h.address != serial);
        self.save_config();

        if self.demo_mode {
            self.devices.retain(|d| d.serial != serial);
            self.selected_serial = self.devices.first().map(|d| d.serial.clone());
            self.push_toast(LogLevel::Info, "已断开并移除该设备", None);
            return;
        }

        let is_wifi = self
            .devices
            .iter()
            .find(|d| d.serial == serial)
            .is_some_and(|d| d.connection == ConnectionKind::Wifi);

        if is_wifi {
            let adb_path = self.config.resolved_adb_path();
            let serial = serial.to_string();
            let tx = self.tx.clone();
            let ctx = self.ctx.clone();
            std::thread::spawn(move || {
                let msg = match adb::disconnect_wireless(&adb_path, &serial) {
                    Ok(_) => BgMessage::ActionFinished {
                        level: LogLevel::Info,
                        source: "设备".into(),
                        message: format!("已断开并移除设备 {}", serial),
                        refresh_devices: true,
                        refresh_dir: false,
                        open_folder: None,
                        wireless_connected: None,
                    },
                    Err(e) => BgMessage::ActionFinished {
                        level: LogLevel::Error,
                        source: "设备".into(),
                        message: e,
                        refresh_devices: true,
                        refresh_dir: false,
                        open_folder: None,
                        wireless_connected: None,
                    },
                };
                let _ = tx.send(msg);
                ctx.request_repaint();
            });
        } else {
            self.push_toast(LogLevel::Info, "已清除 USB 设备自定义配置（拔掉数据线即可移除）", None);
        }
    }

    pub fn restart_adb_server(&mut self) {
        if self.demo_mode {
            self.push_toast(LogLevel::Success, "ADB 服务已重启（演示模式）", None);
            return;
        }
        self.scrcpy.stop_all();
        let adb_path = self.config.resolved_adb_path();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some("正在重启 ADB 服务…".to_string());

        std::thread::spawn(move || {
            let msg = match adb::restart_server(&adb_path) {
                Ok(_) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "ADB".into(),
                    message: "ADB 服务已成功重启".into(),
                    refresh_devices: true,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "ADB".into(),
                    message: e,
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    fn poll_notifications_bg(&mut self, serial: &str) {
        if self.demo_mode || self.is_polling_notifs {
            return;
        }
        self.is_polling_notifs = true;
        self.last_notif_poll = Instant::now();
        let adb_path = self.config.resolved_adb_path();
        let serial = serial.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            let result = adb::fetch_active_notifications(&adb_path, &serial);
            let _ = tx.send(BgMessage::NotificationsPolled { serial, result });
            ctx.request_repaint();
        });
    }

    fn handle_tray_events(&mut self, ctx: &egui::Context) {
        let cmds = self.tray.poll_commands();
        for cmd in cmds {
            match cmd {
                TrayCommand::OpenPhysicalMirror => {
                    if let Some(dev) = self
                        .selected_device()
                        .filter(|d| d.state == DeviceState::Online)
                        .or_else(|| self.devices.iter().find(|d| d.state == DeviceState::Online))
                        .cloned()
                    {
                        self.start_session(&dev.serial, LaunchMode::Physical, false);
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                }
                TrayCommand::LaunchVirtualApp(pkg) => {
                    if let Some(dev) = self
                        .selected_device()
                        .filter(|d| d.state == DeviceState::Online)
                        .or_else(|| self.devices.iter().find(|d| d.state == DeviceState::Online))
                        .cloned()
                    {
                        let cn = self.app_chinese_name(&dev.serial, &pkg);
                        self.start_app_session(
                            &dev.serial,
                            LaunchMode::VirtualDisplay,
                            Some((&pkg, &cn)),
                            false,
                        );
                    }
                }
                TrayCommand::WakeScreen => {
                    if let Some(dev) = self.selected_device().cloned() {
                        self.send_key_action(&dev.serial, KeyAction::WakeUp, "唤醒屏幕");
                    }
                }
                TrayCommand::SleepScreen => {
                    if let Some(dev) = self.selected_device().cloned() {
                        self.send_key_action(&dev.serial, KeyAction::Sleep, "关闭屏幕");
                    }
                }
                TrayCommand::ShowMainWindow => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayCommand::QuitApp => {
                    self.scrcpy.stop_all();
                    system::set_prevent_sleep(false);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn drain_background_events(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BgMessage::EnvChecked {
                    adb_version,
                    scrcpy_version,
                } => {
                    match adb_version {
                        Ok(v) => {
                            self.adb_error = None;
                            self.adb_version = Some(v.clone());
                            self.push_log(LogLevel::Success, "环境", format!("ADB 就绪：{}", v));
                        }
                        Err(e) => {
                            self.adb_version = None;
                            self.adb_error = Some(e.clone());
                            self.push_log(LogLevel::Error, "环境", e);
                        }
                    }
                    match scrcpy_version {
                        Ok(v) => {
                            self.scrcpy_error = None;
                            self.scrcpy_version = Some(v.clone());
                            self.push_log(LogLevel::Success, "环境", format!("Scrcpy 就绪：{}", v));
                        }
                        Err(e) => {
                            self.scrcpy_version = None;
                            self.scrcpy_error = Some(e.clone());
                            self.push_log(LogLevel::Error, "环境", e);
                        }
                    }
                }
                BgMessage::DevicesUpdated(res) => {
                    self.is_refreshing = false;
                    match res {
                        Ok(list) => {
                            self.devices = list;
                            let still_exists = self
                                .selected_serial
                                .as_deref()
                                .is_some_and(|s| self.devices.iter().any(|d| d.serial == s));
                            if !still_exists {
                                self.selected_serial = self
                                    .devices
                                    .iter()
                                    .find(|d| d.state == DeviceState::Online)
                                    .or_else(|| self.devices.first())
                                    .map(|d| d.serial.clone());
                            }
                            if let Some(dev) = self
                                .selected_device()
                                .filter(|d| d.state == DeviceState::Online)
                                .cloned()
                            {
                                if !self.device_apps.contains_key(&dev.serial) {
                                    self.load_device_apps(&dev.serial);
                                }
                                if self.config.live_preview_enabled
                                    && !self.preview_textures.contains_key(&dev.serial)
                                {
                                    self.capture_preview_now(&dev.serial);
                                }
                            }
                        }
                        Err(e) => {
                            if self.adb_error.as_deref() != Some(e.as_str()) {
                                self.adb_error = Some(e.clone());
                                self.push_log(LogLevel::Error, "设备", e);
                            }
                        }
                    }
                }
                BgMessage::AppsLoaded { serial, result } => {
                    self.loading_apps = false;
                    match result {
                        Ok(apps) => {
                            let cnt = apps.len();
                            self.device_apps.insert(serial, apps);
                            self.push_log(LogLevel::Info, "应用", format!("已加载 {} 个应用（含中文名称）", cnt));
                        }
                        Err(e) => {
                            self.push_log(LogLevel::Warn, "应用", format!("加载应用列表失败：{}", e));
                        }
                    }
                }
                BgMessage::PreviewCaptured { serial, result } => {
                    self.is_fetching_preview = false;
                    if let Ok((w, h, rgba)) = result {
                        let image = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                        let tex = self.ctx.load_texture(
                            format!("live_preview_{}", serial),
                            image,
                            TextureOptions::LINEAR,
                        );
                        self.preview_textures.insert(serial, tex);
                    }
                }
                BgMessage::DirListed { path, result, .. } => {
                    self.fm_loading = false;
                    match result {
                        Ok(entries) => {
                            if path == self.fm_current_dir {
                                self.fm_entries = entries;
                                self.fm_error = None;
                            }
                        }
                        Err(e) => {
                            self.fm_error = Some(e);
                        }
                    }
                }
                BgMessage::NotificationsPolled { serial, result } => {
                    self.is_polling_notifs = false;
                    if let Ok(notifs) = result {
                        let is_first_baseline = !self.initialized_notif_baseline.contains(&serial);
                        if is_first_baseline {
                            self.initialized_notif_baseline.insert(serial.clone());
                            for n in notifs {
                                self.seen_notifications
                                    .insert(format!("{}|{}|{}", serial, n.key, n.post_time));
                            }
                        } else {
                            for n in notifs {
                                let sig = format!("{}|{}|{}", serial, n.key, n.post_time);
                                if self.seen_notifications.insert(sig) {
                                    let app_cn = self.app_chinese_name(&serial, &n.package);
                                    system::show_clickable_windows_notification(
                                        &app_cn,
                                        &n.title,
                                        &n.text,
                                        &serial,
                                        &n.package,
                                    );
                                    self.push_notification_toast(
                                        serial.clone(),
                                        n.package.clone(),
                                        app_cn.clone(),
                                        n.title.clone(),
                                        n.text.clone(),
                                    );
                                    self.live_notifications.insert(
                                        0,
                                        NotificationCard {
                                            serial: serial.clone(),
                                            package: n.package,
                                            app_name: app_cn,
                                            title: n.title,
                                            text: n.text,
                                            received_at: Instant::now(),
                                        },
                                    );
                                    self.live_notifications.truncate(8);
                                }
                            }
                        }
                    }
                }
                BgMessage::ActionFinished {
                    level,
                    source,
                    message,
                    refresh_devices,
                    refresh_dir,
                    open_folder,
                    wireless_connected,
                } => {
                    self.busy_label = None;
                    if let Some((addr, label)) = wireless_connected {
                        self.config.record_wireless_history(&addr, &label);
                        self.save_config();
                    }
                    self.push_log(level, source, &message);
                    self.push_toast(level, message, open_folder);
                    if refresh_devices {
                        self.refresh_devices();
                    }
                    if refresh_dir && self.active_tab == ActiveTab::Files {
                        let cur = self.fm_current_dir.clone();
                        self.load_remote_dir(&cur);
                    }
                }
                BgMessage::Scrcpy(ScrcpyEvent::LogLine { serial, line }) => {
                    let lvl = if line.contains("ERROR") || line.contains("error:") {
                        LogLevel::Error
                    } else if line.contains("WARN") {
                        LogLevel::Warn
                    } else {
                        LogLevel::Info
                    };
                    self.push_log(lvl, format!("scrcpy/{}", short_serial(&serial)), line);
                }
            }
        }

        for exited in self.scrcpy.poll_exited() {
            let mode_label = if exited.mode == LaunchMode::VirtualDisplay {
                "虚拟显示器"
            } else {
                "投屏"
            };
            if exited.success {
                if let Some(p) = exited.recording_path {
                    let dir = p.parent().map(|d| d.to_path_buf());
                    let msg = format!(
                        "{} 录屏已保存：{}",
                        exited.device_name,
                        p.file_name().unwrap_or_default().to_string_lossy()
                    );
                    self.push_log(LogLevel::Success, "录屏", &msg);
                    self.push_toast(LogLevel::Success, msg, dir);
                } else {
                    self.push_log(
                        LogLevel::Info,
                        mode_label,
                        format!("{} {}窗口已关闭", exited.device_name, mode_label),
                    );
                }
            } else {
                let detail = exited
                    .last_error
                    .unwrap_or_else(|| format!("退出码 {:?}（请查看运行日志）", exited.code));
                let msg = format!("{} 启动{}失败：{}", exited.device_name, mode_label, detail);
                self.push_log(LogLevel::Error, mode_label, &msg);
                self.push_toast(LogLevel::Error, msg, None);
            }
            let _ = exited.serial;
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }

        let target_serial = self
            .selected_device()
            .filter(|d| d.state == DeviceState::Online)
            .or_else(|| self.devices.iter().find(|d| d.state == DeviceState::Online))
            .map(|d| d.serial.clone());

        let Some(serial) = target_serial else {
            self.push_toast(LogLevel::Warn, "请先连接一台已授权的 Android 设备", None);
            return;
        };

        let upload_dir = if self.active_tab == ActiveTab::Files {
            self.fm_current_dir.clone()
        } else {
            self.config.push_target_dir.clone()
        };

        for path in dropped {
            let is_apk = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("apk"));
            if is_apk {
                // Always auto-install dropped APKs!
                self.install_apk_path(&serial, path);
            } else {
                self.push_file_path_to(&serial, path, &upload_dir);
            }
        }
    }

    pub fn open_capture_folder(&mut self) {
        let dir = self.config.resolved_capture_dir();
        if let Err(e) = paths::open_folder_in_explorer(&dir) {
            self.push_toast(LogLevel::Error, e, None);
        }
    }
}

impl eframe::App for ScrcpyDeskApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_background_events();
        self.handle_tray_events(ctx);
        self.handle_dropped_files(ctx);

        // Keep Windows awake whenever prevent_pc_sleep is enabled and app is actively mirroring or in use
        let should_prevent_sleep =
            self.config.mirror.prevent_pc_sleep && (self.scrcpy.active_count() > 0 || self.has_online_device());
        if should_prevent_sleep != self.sleep_prevented {
            system::set_prevent_sleep(should_prevent_sleep);
            self.sleep_prevented = should_prevent_sleep;
        }

        // Sync Windows System Tray menu dynamically
        let tray_label = self
            .selected_device()
            .map(|d| self.device_display_name(d))
            .unwrap_or_else(|| "等待设备连接".to_string());
        self.tray
            .sync_menu(&self.config.pinned_tray_apps, &tray_label);

        // Advance circular theme reveal transition (switch underlying theme at 42% radius sweep)
        if let Some(anim) = &mut self.theme_reveal {
            let elapsed = anim.started_at.elapsed().as_secs_f32();
            if !anim.switched_theme && elapsed >= 0.20 {
                self.config.theme = anim.target_theme;
                anim.switched_theme = true;
                let _ = self.config.save();
            }
            if elapsed >= 0.48 {
                self.theme_reveal = None;
            }
        }

        // Auto-expire toasts (6s for clickable notifications, 4.2s for normal toasts)
        self.toasts.retain(|t| {
            let limit = if t.launch_vd_app.is_some() { 6.5 } else { 4.2 };
            t.created_at.elapsed() < Duration::from_secs_f32(limit)
        });

        // Smart device refresh rule: 5 minutes (300s) if connected, 5 seconds if no online device!
        if !self.demo_mode {
            let refresh_interval = if self.has_online_device() {
                Duration::from_secs(300)
            } else {
                Duration::from_secs(5)
            };
            if !self.is_refreshing && self.last_refresh.elapsed() >= refresh_interval {
                self.refresh_devices();
            }

            // 10-second live screenshot preview in Physical mode (paused while mirroring to stay light!)
            if self.config.live_preview_enabled
                && self.active_tab == ActiveTab::Deck
                && self.config.launch_mode == LaunchMode::Physical
                && !self.is_fetching_preview
                && self.last_preview_fetch.elapsed() >= Duration::from_secs(10)
            {
                if let Some(dev) = self
                    .selected_device()
                    .filter(|d| d.state == DeviceState::Online)
                    .cloned()
                {
                    if !self.is_device_mirroring(&dev.serial) {
                        self.capture_preview_now(&dev.serial);
                    }
                }
            }

            // Phone notification polling (every 5s when online & enabled)
            if self.config.notifications_enabled
                && !self.is_polling_notifs
                && self.last_notif_poll.elapsed() >= Duration::from_secs(5)
            {
                if let Some(dev) = self
                    .selected_device()
                    .filter(|d| d.state == DeviceState::Online)
                    .cloned()
                {
                    self.poll_notifications_bg(&dev.serial);
                }
            }
        }

        // Smooth animation scheduling
        let in_anim = self.theme_reveal.is_some()
            || self.tab_switched_at.elapsed() < Duration::from_millis(260)
            || self.device_switched_at.elapsed() < Duration::from_millis(260)
            || !self.toasts.is_empty()
            || self.scrcpy.active_count() > 0
            || !self.demo_running.is_empty()
            || self.is_refreshing;

        if in_anim {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        let palette = ui::theme::apply_theme(ctx, self.config.theme);
        ui::render_root(self, ctx, &palette);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.scrcpy.stop_all();
        system::set_prevent_sleep(false);
        let _ = self.config.save();
    }
}

fn short_serial(serial: &str) -> &str {
    if serial.len() > 14 {
        &serial[..14]
    } else {
        serial
    }
}
