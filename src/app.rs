use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{self, ColorImage, Pos2, TextureHandle, TextureOptions};

use crate::adb::{
    self, ConnectionKind, DeviceInfo, DeviceState, KeyAction, PhoneNotification, PreviewCapture,
    RemoteFileEntry,
};
use crate::config::{AppConfig, CloseAction, FileBookmark, LaunchMode, PerAppOverride, ThemeMode};
use crate::paths;
use crate::scrcpy::{self, AndroidAppInfo, ScrcpyEvent, ScrcpyManager};
use crate::system;
use crate::tray::{TrayCommand, TrayController, TrayRuntimeSnapshot};
use crate::ui;

pub const GITHUB_REPO_URL: &str = "https://github.com/1hwsawf/scrcpy-desk";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Deck,
    Files,
    Wireless,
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
    pub launch_vd_app: Option<(String, String, String)>,
}

/// True circular clip-path theme reveal (Telegram / View Transitions style):
#[allow(dead_code)]
#[derive(Clone)]
pub enum ThemeRevealState {
    Capturing {
        origin: Pos2,
        target_theme: ThemeMode,
        requested_at: Instant,
    },
    Animating {
        origin: Pos2,
        started_at: Instant,
        old_tex: TextureHandle,
    },
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct NotificationCard {
    pub serial: String,
    pub package: String,
    pub app_name: String,
    pub title: String,
    pub text: String,
    pub received_at: Instant,
}

/// Active Android 11+ QR code wireless debugging pairing session (`WIFI:T:ADB;S:...;P:...;;`).
#[derive(Debug, Clone)]
pub struct QrPairingSession {
    #[allow(dead_code)]
    pub service_name: String,
    #[allow(dead_code)]
    pub password: String,
    pub payload: String,
    pub status: String,
    pub is_paired: bool,
    pub stop_flag: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileSortBy {
    Name,
    Modified,
    Size,
}

#[allow(dead_code)]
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
    AppIconLoaded {
        package: String,
        result: Result<(usize, usize, Vec<u8>), String>,
    },
    PreviewCaptured {
        serial: String,
        result: Result<PreviewCapture, String>,
    },
    DirListed {
        #[allow(dead_code)]
        serial: String,
        path: String,
        result: Result<Vec<RemoteFileEntry>, String>,
    },
    ThumbLoaded {
        serial: String,
        remote_path: String,
        result: Result<(usize, usize, Vec<u8>), String>,
    },
    NotificationsPolled {
        serial: String,
        result: Result<Vec<PhoneNotification>, String>,
    },
    QrPairProgress {
        seq: u64,
        status: String,
    },
    QrPairFinished {
        seq: u64,
        success: bool,
        message: String,
        address: Option<String>,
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

pub enum SessionBgMessage {
    Started {
        session_key: String,
        name: String,
        mode_label: String,
        result: Result<scrcpy::PreparedSession, String>,
    },
}

pub struct ScrcpyDeskApp {
    pub config: AppConfig,
    pub active_tab: ActiveTab,
    pub tab_switched_at: Instant,
    pub device_switched_at: Instant,
    pub monitor_max_fps: u32,

    // Portrait immersive bottom-sheet App Drawer + Full-Window Native Android Settings
    pub app_drawer_open: bool,
    pub app_drawer_anim: f32,
    pub drawer_dragging: bool,
    pub drawer_drag_moved: bool,
    pub drawer_drag_accum_y: f32,
    pub drawer_drag_velocity: f32,
    pub app_search_focused: bool,
    pub settings_open: bool,
    pub settings_open_linear: f32,
    pub settings_anim: f32,
    pub settings_entered_at: Instant,
    pub settings_subpage: Option<usize>,
    pub settings_last_subpage: Option<usize>,
    pub settings_direct_subpage: bool,
    pub settings_subpage_linear: f32,
    pub settings_subpage_anim: f32,
    pub settings_subpage_entered_at: Instant,
    pub settings_search: String,
    /// 0 = All, 1 = Error, 2 = Warn
    pub settings_log_filter: u8,
    pub device_dropdown_open: bool,

    // Desktop File Manager selection, keyboard focus, marquee box & search focus
    pub fm_anchor_path: Option<String>,
    pub fm_focused_path: Option<String>,
    pub fm_marquee_start: Option<Pos2>,
    pub fm_marquee_cur: Option<Pos2>,
    pub fm_marquee_base_sel: HashSet<String>,
    pub fm_request_search_focus: bool,
    pub fm_request_new_folder_focus: bool,
    pub fm_request_rename_focus: bool,

    // Close Choice Dialog
    pub show_close_dialog: bool,
    pub close_remember_choice: bool,
    pub force_quit: bool,

    // True circular clip-path theme reveal
    pub theme_reveal: Option<ThemeRevealState>,

    // Theme-adapted animated Fluent context menus
    pub app_context_menu: Option<(Pos2, String, AndroidAppInfo)>,
    pub file_context_menu: Option<(Pos2, RemoteFileEntry)>,
    pub device_context_menu: Option<(Pos2, String)>,
    pub context_menu_opened_at: Instant,

    // Device state + USB auto-Wi-Fi de-duplication
    pub devices: Vec<DeviceInfo>,
    pub selected_serial: Option<String>,
    pub editing_alias_serial: Option<String>,
    pub alias_draft: String,
    pub is_refreshing: bool,
    pub busy_label: Option<String>,
    pub last_refresh: Instant,
    auto_wifi_attempted: HashSet<String>,

    // Live 10s screen preview state (with silent black-screen guard)
    pub preview_textures: HashMap<String, TextureHandle>,
    pub last_preview_fetch: Instant,
    pub is_fetching_preview: bool,

    // Live FPS readout per device (from `--print-fps`)
    pub live_fps: HashMap<String, u32>,

    // Customizable & Replaceable Favorite Apps (`常用应用`) Manager Modal
    #[allow(dead_code)]
    pub managing_favorites: bool,
    #[allow(dead_code)]
    pub replacing_favorite_slot: Option<usize>,
    #[allow(dead_code)]
    pub fav_search_filter: String,

    // Chinese App List + Real Extracted & Disk-Cached App Icons
    pub device_apps: HashMap<String, Vec<AndroidAppInfo>>,
    pub loading_apps: bool,
    pub app_search_filter: String,
    pub editing_app_override: Option<(String, String, PerAppOverride)>,
    pub app_icons: HashMap<String, TextureHandle>,
    pub app_icon_requested: HashSet<String>,
    icon_queue: VecDeque<(String, String)>,
    icon_workers_active: usize,

    // Portrait Slide-Up File Manager (List / Thumbnail Grid + CRUD + APK Install + Sorting)
    pub fm_current_dir: String,
    pub fm_entries: Vec<RemoteFileEntry>,
    pub fm_loading: bool,
    pub fm_error: Option<String>,
    pub fm_new_folder_name: String,
    pub fm_show_new_folder: bool,
    pub fm_search: String,
    pub fm_sort_by: FileSortBy,
    pub fm_sort_desc: bool,
    pub fm_selected_path: Option<String>,
    pub fm_multi_select: bool,
    pub fm_selected_paths: HashSet<String>,
    pub fm_renaming: Option<(RemoteFileEntry, String)>,
    pub fm_thumbnails: HashMap<String, TextureHandle>,
    pub fm_thumb_requested: HashSet<String>,
    thumb_queue: VecDeque<(String, String, u64, String)>,
    thumb_workers_active: usize,

    // iOS 26 Liquid Glass Shell, Dynamic Island, Control Center, Lock Screen, Spotlight & App Switcher
    pub lg_cache: ui::liquid_glass::LiquidGlassCache,
    pub home_page: u8,
    pub home_pager_spring: ui::spring::Spring,
    pub di_expanded: bool,
    pub di_scale_spring: ui::spring::Spring,
    pub cc_open: bool,
    pub cc_spring: ui::spring::Spring,
    pub cc_detail_kind: Option<ui::ios_shell::CcDetailKind>,
    pub cc_flashlight_on: bool,
    pub cc_focus_dnd: bool,
    pub lock_open: bool,
    pub lock_spring: ui::spring::Spring,
    pub spotlight_open: bool,
    pub spotlight_spring: ui::spring::Spring,
    pub spotlight_query: String,
    pub spotlight_focus_req: bool,
    pub switcher_open: bool,
    pub switcher_spring: ui::spring::Spring,
    pub ios_jiggle_mode: bool,
    pub app_lib_folder: Option<String>,
    pub remote_text_draft: String,
    pub show_shortcuts_modal: bool,
    pub confirm_reset_settings: bool,
    pub volume_hud_until: Option<Instant>,
    pub volume_hud_level: u8,
    pub hardware_power_press_until: Option<Instant>,
    pub hardware_vol_up_until: Option<Instant>,
    pub hardware_vol_down_until: Option<Instant>,
    pub media_playing: bool,
    pub fm_tab: u8,
    pub fm_type_filter: u8,
    pub sync_icon_loads_this_frame: u8,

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

    // Wireless form inputs + Android 11+ QR pairing session
    pub wifi_ip_input: String,
    pub wifi_port_input: String,
    pub pair_addr_input: String,
    pub pair_code_input: String,
    pub qr_pairing: Option<QrPairingSession>,
    qr_session_seq: u64,

    // Processes, tray (dirty-synced), anti-sleep, logs & toasts
    pub scrcpy: ScrcpyManager,
    starting_sessions: HashSet<String>,
    pub tray: TrayController,
    window_hidden: bool,
    tray_sync_dirty: bool,
    last_tray_serial: Option<String>,
    last_tray_label: String,
    pub sleep_prevented: bool,
    last_titlebar_style: Option<(bool, u8, u8, u8)>,
    pub logs: Vec<LogEntry>,
    #[allow(dead_code)]
    pub log_filter: Option<LogLevel>,
    pub toasts: Vec<Toast>,

    // Demo visual preview mode (only activated when launched with --demo)
    pub demo_mode: bool,
    pub demo_running: HashMap<String, LaunchMode>,

    // Background channels
    tx: Sender<BgMessage>,
    rx: Receiver<BgMessage>,
    session_tx: Sender<SessionBgMessage>,
    session_rx: Receiver<SessionBgMessage>,
    ctx: egui::Context,
}

impl ScrcpyDeskApp {
    #[allow(clippy::too_many_arguments)]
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
            if config.language.is_en() {
                "Waiting for device"
            } else {
                "等待设备连接"
            },
            &config.pinned_tray_apps,
            config.language,
            cc.egui_ctx.clone(),
        );

        let (tx, rx) = mpsc::channel();
        let (session_tx, session_rx) = mpsc::channel();
        let now = Instant::now();
        let initial_notif_enabled = config.notifications_enabled;
        let initial_media_volume = config.media_volume;
        let active_tab = initial_tab.unwrap_or(ActiveTab::Deck);

        let mut app = Self {
            config,
            active_tab,
            tab_switched_at: now - Duration::from_secs(2),
            device_switched_at: now - Duration::from_secs(2),
            monitor_max_fps,
            app_drawer_open: false,
            app_drawer_anim: 0.0,
            drawer_dragging: false,
            drawer_drag_moved: false,
            drawer_drag_accum_y: 0.0,
            drawer_drag_velocity: 0.0,
            app_search_focused: false,
            settings_open: false,
            settings_open_linear: 0.0,
            settings_anim: 0.0,
            settings_entered_at: now - Duration::from_secs(2),
            settings_subpage: None,
            settings_last_subpage: None,
            settings_direct_subpage: false,
            settings_subpage_linear: 0.0,
            settings_subpage_anim: 0.0,
            settings_subpage_entered_at: now - Duration::from_secs(2),
            settings_search: String::new(),
            settings_log_filter: 0,
            device_dropdown_open: false,
            fm_anchor_path: None,
            fm_focused_path: None,
            fm_marquee_start: None,
            fm_marquee_cur: None,
            fm_marquee_base_sel: HashSet::new(),
            fm_request_search_focus: false,
            fm_request_new_folder_focus: false,
            fm_request_rename_focus: false,
            show_close_dialog: false,
            close_remember_choice: false,
            force_quit: false,
            theme_reveal: None,
            app_context_menu: None,
            file_context_menu: None,
            device_context_menu: None,
            context_menu_opened_at: now - Duration::from_secs(2),
            devices: Vec::new(),
            selected_serial: None,
            editing_alias_serial: None,
            alias_draft: String::new(),
            is_refreshing: false,
            busy_label: None,
            last_refresh: now - Duration::from_secs(600),
            auto_wifi_attempted: HashSet::new(),
            preview_textures: HashMap::new(),
            last_preview_fetch: now - Duration::from_secs(60),
            is_fetching_preview: false,
            live_fps: HashMap::new(),
            managing_favorites: false,
            replacing_favorite_slot: None,
            fav_search_filter: String::new(),
            device_apps: HashMap::new(),
            loading_apps: false,
            app_search_filter: String::new(),
            editing_app_override: None,
            app_icons: HashMap::new(),
            app_icon_requested: HashSet::new(),
            icon_queue: VecDeque::new(),
            icon_workers_active: 0,
            fm_current_dir: "/sdcard/Download".to_string(),
            fm_entries: Vec::new(),
            fm_loading: false,
            fm_error: None,
            fm_new_folder_name: String::new(),
            fm_show_new_folder: false,
            fm_search: String::new(),
            fm_sort_by: FileSortBy::Name,
            fm_sort_desc: false,
            fm_selected_path: None,
            fm_multi_select: false,
            fm_selected_paths: HashSet::new(),
            fm_renaming: None,
            fm_thumbnails: HashMap::new(),
            fm_thumb_requested: HashSet::new(),
            thumb_queue: VecDeque::new(),
            thumb_workers_active: 0,
            lg_cache: ui::liquid_glass::LiquidGlassCache::default(),
            home_page: 1,
            home_pager_spring: ui::spring::Spring::new(1.0, ui::spring::SpringPreset::Snappy),
            di_expanded: false,
            di_scale_spring: ui::spring::Spring::new(1.0, ui::spring::SpringPreset::Bouncy),
            cc_open: false,
            cc_spring: ui::spring::Spring::new(0.0, ui::spring::SpringPreset::Gentle),
            cc_detail_kind: None,
            cc_flashlight_on: false,
            cc_focus_dnd: !initial_notif_enabled,
            lock_open: false,
            lock_spring: ui::spring::Spring::new(0.0, ui::spring::SpringPreset::Gentle),
            spotlight_open: false,
            spotlight_spring: ui::spring::Spring::new(0.0, ui::spring::SpringPreset::Snappy),
            spotlight_query: String::new(),
            spotlight_focus_req: false,
            switcher_open: false,
            switcher_spring: ui::spring::Spring::new(0.0, ui::spring::SpringPreset::Gentle),
            ios_jiggle_mode: false,
            app_lib_folder: None,
            remote_text_draft: String::new(),
            show_shortcuts_modal: false,
            confirm_reset_settings: false,
            volume_hud_until: None,
            volume_hud_level: initial_media_volume,
            hardware_power_press_until: None,
            hardware_vol_up_until: None,
            hardware_vol_down_until: None,
            media_playing: false,
            fm_tab: 1,
            fm_type_filter: 0,
            sync_icon_loads_this_frame: 0,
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
            qr_pairing: None,
            qr_session_seq: 0,
            scrcpy: ScrcpyManager::new(),
            starting_sessions: HashSet::new(),
            tray,
            window_hidden: false,
            tray_sync_dirty: true,
            last_tray_serial: None,
            last_tray_label: String::new(),
            sleep_prevented: false,
            last_titlebar_style: None,
            logs: Vec::new(),
            log_filter: None,
            toasts: Vec::new(),
            demo_mode,
            demo_running: HashMap::new(),
            tx,
            rx,
            session_tx,
            session_rx,
            ctx: cc.egui_ctx.clone(),
        };

        if demo_mode {
            app.populate_demo_state();
        } else {
            app.push_log(
                LogLevel::Info,
                "系统",
                format!(
                    "Scrcpy Desk v{} 已启动（显示器最大刷新率 {}Hz）",
                    env!("CARGO_PKG_VERSION"),
                    monitor_max_fps
                ),
            );
            app.check_environment();
            app.refresh_devices();
        }

        if app.active_tab == ActiveTab::Wireless {
            app.start_qr_pairing();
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
                model: "Redmi K70".to_string(),
                product: "vermeer".to_string(),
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
        self.config
            .record_wireless_history("192.168.1.108:5555", "红米主力机");
        self.selected_serial = Some(serial.clone());
        self.live_fps.insert(serial.clone(), 143);

        self.device_apps.insert(
            serial.clone(),
            vec![
                AndroidAppInfo { name: "微信".into(), package: "com.tencent.mm".into(), is_system: false },
                AndroidAppInfo { name: "红果免费短剧".into(), package: "com.phoenix.read".into(), is_system: false },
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
                AndroidAppInfo { name: "京东".into(), package: "com.jingdong.app.mall".into(), is_system: false },
                AndroidAppInfo { name: "钉钉".into(), package: "com.alibaba.android.rimet".into(), is_system: false },
                AndroidAppInfo { name: "米家".into(), package: "com.xiaomi.smarthome".into(), is_system: false },
                AndroidAppInfo { name: "系统设置".into(), package: "com.android.settings".into(), is_system: true },
            ],
        );

        self.fm_entries = vec![
            RemoteFileEntry {
                name: "2026_12".into(),
                full_path: "/sdcard/Pictures/Screenshots/2026_12".into(),
                is_dir: true,
                size_bytes: 4096,
                modified: "2026-12-02 11:20".into(),
            },
            RemoteFileEntry {
                name: "Screenshot_1452.png".into(),
                full_path: "/sdcard/Pictures/Screenshots/Screenshot_1452.png".into(),
                is_dir: false,
                size_bytes: 2_516_582,
                modified: "2026-12-02 14:52".into(),
            },
            RemoteFileEntry {
                name: "Screenshot_1310.png".into(),
                full_path: "/sdcard/Pictures/Screenshots/Screenshot_1310.png".into(),
                is_dir: false,
                size_bytes: 1_992_294,
                modified: "2026-12-02 13:10".into(),
            },
            RemoteFileEntry {
                name: "Game_Capture_01.jpg".into(),
                full_path: "/sdcard/Pictures/Screenshots/Game_Capture_01.jpg".into(),
                is_dir: false,
                size_bytes: 3_250_585,
                modified: "2026-12-02 10:15".into(),
            },
            RemoteFileEntry {
                name: "Wallpaper_4K.webp".into(),
                full_path: "/sdcard/Pictures/Screenshots/Wallpaper_4K.webp".into(),
                is_dir: false,
                size_bytes: 4_404_019,
                modified: "2026-12-01 21:08".into(),
            },
            RemoteFileEntry {
                name: "bilibili_v8.apk".into(),
                full_path: "/sdcard/Pictures/Screenshots/bilibili_v8.apk".into(),
                is_dir: false,
                size_bytes: 103_179_878,
                modified: "2026-12-01 18:40".into(),
            },
            RemoteFileEntry {
                name: "notes.txt".into(),
                full_path: "/sdcard/Pictures/Screenshots/notes.txt".into(),
                is_dir: false,
                size_bytes: 12_288,
                modified: "2026-12-01 09:05".into(),
            },
        ];

        // Generate crisp synthetic demo thumbnails so Windows thumbnail grid looks vivid in --demo mode
        let demo_thumbs = [
            ("/sdcard/Pictures/Screenshots/Screenshot_1452.png", 64, 104, [56, 189, 248], [15, 23, 42]),
            ("/sdcard/Pictures/Screenshots/Screenshot_1310.png", 64, 104, [251, 113, 133], [76, 5, 25]),
            ("/sdcard/Pictures/Screenshots/Game_Capture_01.jpg", 120, 74, [14, 165, 233], [6, 78, 59]),
            ("/sdcard/Pictures/Screenshots/Wallpaper_4K.webp", 120, 74, [99, 102, 241], [30, 27, 75]),
        ];
        for (path, w, h, top_rgb, bot_rgb) in demo_thumbs {
            let mut rgba = vec![0u8; w * h * 4];
            for y in 0..h {
                let t = y as f32 / (h.max(1) as f32);
                let r = (top_rgb[0] as f32 * (1.0 - t) + bot_rgb[0] as f32 * t) as u8;
                let g = (top_rgb[1] as f32 * (1.0 - t) + bot_rgb[1] as f32 * t) as u8;
                let b = (top_rgb[2] as f32 * (1.0 - t) + bot_rgb[2] as f32 * t) as u8;
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    rgba[i] = r;
                    rgba[i + 1] = g;
                    rgba[i + 2] = b;
                    rgba[i + 3] = 255;
                }
            }
            let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
            let tex = self
                .ctx
                .load_texture(format!("demo_thumb_{}", path), img, TextureOptions::LINEAR);
            self.fm_thumbnails.insert(path.to_string(), tex);
        }

        self.push_log(
            LogLevel::Success,
            "环境",
            "scrcpy 5.0.1 + ADB 1.0.41 就绪（内置便携版）",
        );
    }

    #[allow(dead_code)]
    pub fn trigger_theme_toggle(&mut self, button_center: Pos2) {
        let target_theme = match self.config.theme {
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::Light,
        };
        // Request screenshot of current old-theme frame for true circular clip-path reveal!
        self.theme_reveal = Some(ThemeRevealState::Capturing {
            origin: button_center,
            target_theme,
            requested_at: Instant::now(),
        });
        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
    }

    pub fn close_all_context_menus(&mut self) {
        self.app_context_menu = None;
        self.file_context_menu = None;
        self.device_context_menu = None;
    }

    pub fn switch_tab(&mut self, tab: ActiveTab) {
        if self.active_tab != tab {
            let prev = self.active_tab;
            self.active_tab = tab;
            self.tab_switched_at = Instant::now();
            self.close_all_context_menus();
            if tab == ActiveTab::Files {
                self.load_remote_dir(&self.fm_current_dir.clone());
            }
            if tab == ActiveTab::Wireless {
                if self.qr_pairing.is_none() {
                    self.start_qr_pairing();
                }
            } else if prev == ActiveTab::Wireless {
                self.stop_qr_pairing();
            }
        }
    }

    /// Starts an Android 11+ QR code wireless debugging pairing session (`WIFI:T:ADB;S:...;P:...;;`).
    pub fn start_qr_pairing(&mut self) {
        self.stop_qr_pairing();
        let seq = self.qr_session_seq;

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mix1 = (nanos ^ (nanos >> 27)).wrapping_mul(0x9e3779b97f4a7c15);
        let mix2 = (mix1 ^ (mix1 >> 31)).wrapping_mul(0xbf58476d1ce4e5b9);

        let svc_hex = format!("{:06X}", (mix1 & 0xFF_FFFF) as u32);
        let service_name = format!("ADB_WIFI_{}", svc_hex);
        let password = format!("{:08X}", (mix2 & 0xFFFF_FFFF) as u32);
        let payload = format!("WIFI:T:ADB;S:{};P:{};;", service_name, password);
        let stop_flag = Arc::new(AtomicBool::new(false));

        self.qr_pairing = Some(QrPairingSession {
            service_name: service_name.clone(),
            password: password.clone(),
            payload,
            status: "等待手机扫码（开发者选项 → 无线调试 → 使用二维码配对）".to_string(),
            is_paired: false,
            stop_flag: stop_flag.clone(),
        });

        if self.demo_mode {
            return;
        }

        let adb_path = self.config.resolved_adb_path();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let started = Instant::now();

        std::thread::spawn(move || {
            let mut tried_addrs: HashSet<String> = HashSet::new();
            let mut mdns_err_streak = 0usize;
            while !stop_flag.load(Ordering::Relaxed) && started.elapsed() < Duration::from_secs(180)
            {
                match adb::mdns_discover_services(&adb_path) {
                    Ok(services) => {
                        mdns_err_streak = 0;
                        // Match our exact QR service name first, or any active pairing service broadcasting right now
                        let pairing_svc = services
                            .iter()
                            .find(|s| {
                                s.service_type.contains("_adb-tls-pairing")
                                    && s.instance.contains(&service_name)
                            })
                            .or_else(|| {
                                services.iter().find(|s| {
                                    s.service_type.contains("_adb-tls-pairing")
                                        && !tried_addrs.contains(&s.address)
                                })
                            });

                        if let Some(svc) = pairing_svc {
                            tried_addrs.insert(svc.address.clone());
                            if stop_flag.load(Ordering::Relaxed) {
                                return;
                            }
                            let _ = tx.send(BgMessage::QrPairProgress {
                                seq,
                                status: format!("发现设备 {}，正在自动配对…", svc.address),
                            });
                            ctx.request_repaint();

                            match adb::pair_wireless(&adb_path, &svc.address, &password) {
                                Ok(_) => {
                                    let pair_ip = svc.address.split(':').next().unwrap_or("");
                                    if stop_flag.load(Ordering::Relaxed) {
                                        return;
                                    }
                                    let _ = tx.send(BgMessage::QrPairProgress {
                                        seq,
                                        status: "配对成功！正在自动建立无线调试连接…".to_string(),
                                    });
                                    ctx.request_repaint();

                                    // Poll up to 8s for the newly paired device's `_adb-tls-connect._tcp` port
                                    let mut connected_addr: Option<String> = None;
                                    for _ in 0..8 {
                                        if stop_flag.load(Ordering::Relaxed) {
                                            return;
                                        }
                                        std::thread::sleep(Duration::from_millis(1000));
                                        if let Ok(svcs2) = adb::mdns_discover_services(&adb_path) {
                                            if let Some(conn) = svcs2.iter().find(|s| {
                                                s.service_type.contains("_adb-tls-connect")
                                                    && (pair_ip.is_empty()
                                                        || s.address.split(':').next()
                                                            == Some(pair_ip))
                                            }) {
                                                if adb::connect_wireless(&adb_path, &conn.address)
                                                    .is_ok()
                                                {
                                                    connected_addr = Some(conn.address.clone());
                                                    break;
                                                }
                                            }
                                        }
                                    }

                                    if stop_flag.load(Ordering::Relaxed) {
                                        return;
                                    }
                                    let msg = if let Some(ref addr) = connected_addr {
                                        format!("扫码配对并自动连接成功：{}", addr)
                                    } else {
                                        "扫码配对成功！已刷新设备列表".to_string()
                                    };
                                    let _ = tx.send(BgMessage::QrPairFinished {
                                        seq,
                                        success: true,
                                        message: msg,
                                        address: connected_addr,
                                    });
                                    ctx.request_repaint();
                                    return;
                                }
                                Err(_) => {
                                    // Continue polling in case another mDNS pairing entry appears
                                }
                            }
                        }
                    }
                    Err(e) => {
                        mdns_err_streak += 1;
                        if (mdns_err_streak == 1 || mdns_err_streak % 5 == 0)
                            && !stop_flag.load(Ordering::Relaxed)
                        {
                            let _ = tx.send(BgMessage::QrPairProgress {
                                seq,
                                status: format!("等待 mDNS 服务发现（{}）…", e),
                            });
                            ctx.request_repaint();
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(1200));
            }

            if !stop_flag.load(Ordering::Relaxed) {
                let _ = tx.send(BgMessage::QrPairFinished {
                    seq,
                    success: false,
                    message: "二维码配对已超时（3 分钟），请刷新二维码重试".to_string(),
                    address: None,
                });
                ctx.request_repaint();
            }
        });
    }

    pub fn stop_qr_pairing(&mut self) {
        self.qr_session_seq = self.qr_session_seq.wrapping_add(1);
        if let Some(session) = self.qr_pairing.take() {
            session.stop_flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn clear_local_caches(&mut self) {
        let removed = adb::clear_cache_dirs(&paths::icon_cache_dir(), &paths::thumb_cache_dir());
        self.app_icons.clear();
        self.app_icon_requested.clear();
        self.icon_queue.clear();
        self.fm_thumbnails.clear();
        self.fm_thumb_requested.clear();
        self.thumb_queue.clear();
        let msg = format!("已清理 {} 个本地图标与缩略图缓存文件（将自动重新提取）", removed);
        self.push_log(LogLevel::Info, "缓存", &msg);
        self.push_toast(LogLevel::Success, msg, None);
    }

    pub fn select_device(&mut self, serial: String) {
        if self.selected_serial.as_deref() != Some(serial.as_str()) {
            self.selected_serial = Some(serial.clone());
            self.editing_alias_serial = None;
            self.device_switched_at = Instant::now();
            self.close_all_context_menus();
            self.fm_thumbnails.clear();
            self.fm_thumb_requested.clear();
            self.thumb_queue.clear();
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
        self.tray_sync_dirty = true;
        if let Err(e) = self.config.save() {
            self.push_log(LogLevel::Error, "配置", e);
        }
    }

    pub fn open_settings(&mut self) {
        self.close_all_context_menus();
        self.device_dropdown_open = false;
        self.settings_open = true;
        self.settings_entered_at = Instant::now();
        self.settings_subpage = None;
        self.settings_last_subpage = None;
        self.settings_direct_subpage = false;
        self.settings_subpage_linear = 0.0;
        self.settings_subpage_anim = 0.0;
        self.settings_search.clear();
    }

    pub fn open_settings_subpage(&mut self, sub_idx: usize, direct: bool) {
        if direct {
            self.open_settings();
            self.settings_direct_subpage = true;
            self.settings_subpage = Some(sub_idx);
            self.settings_last_subpage = Some(sub_idx);
            self.settings_subpage_linear = 1.0;
            self.settings_subpage_anim = 1.0;
            self.settings_subpage_entered_at = Instant::now();
        } else {
            self.settings_subpage = Some(sub_idx);
            self.settings_last_subpage = Some(sub_idx);
            self.settings_subpage_linear = 0.0;
            self.settings_subpage_anim = 0.0;
            self.settings_subpage_entered_at = Instant::now();
        }
    }

    pub fn close_settings(&mut self) {
        self.settings_open = false;
        self.settings_search.clear();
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
        let msg_str = message.into();
        if let Some(last) = self.toasts.last_mut() {
            if last.message == msg_str && last.created_at.elapsed() < Duration::from_secs_f32(1.5)
            {
                last.created_at = Instant::now();
                return;
            }
        }
        self.toasts.push(Toast {
            level,
            message: msg_str,
            created_at: Instant::now(),
            open_folder,
            launch_vd_app: None,
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn set_home_page(&mut self, page: u8) {
        let clamped = page.min(3);
        self.home_page = clamped;
        self.home_pager_spring.set_target(clamped as f32);
    }

    pub fn open_control_center(&mut self) {
        self.close_all_context_menus();
        self.device_dropdown_open = false;
        self.cc_open = true;
        self.cc_spring.set_target(1.0);
    }

    pub fn close_control_center(&mut self) {
        self.cc_open = false;
        self.cc_detail_kind = None;
        self.cc_spring.set_target(0.0);
    }

    pub fn open_lock_screen(&mut self) {
        self.close_all_context_menus();
        self.close_control_center();
        self.lock_open = true;
        self.lock_spring.set_target(1.0);
    }

    pub fn unlock_lock_screen(&mut self) {
        self.lock_open = false;
        self.lock_spring.set_target(0.0);
    }

    pub fn open_spotlight(&mut self) {
        self.close_all_context_menus();
        self.spotlight_open = true;
        self.spotlight_focus_req = true;
        self.spotlight_spring.set_target(1.0);
    }

    pub fn close_spotlight(&mut self) {
        self.spotlight_open = false;
        self.spotlight_query.clear();
        self.spotlight_spring.set_target(0.0);
    }

    pub fn toggle_switcher(&mut self) {
        self.close_all_context_menus();
        self.switcher_open = !self.switcher_open;
        self.switcher_spring
            .set_target(if self.switcher_open { 1.0 } else { 0.0 });
    }

    pub fn stop_all_sessions(&mut self) {
        let serials: Vec<String> = self.devices.iter().map(|d| d.serial.clone()).collect();
        for s in serials {
            self.stop_mirror(&s);
        }
        self.demo_running.clear();
        self.live_fps.clear();
    }

    pub fn take_screenshot_now(&mut self) {
        if let Some(dev) = self
            .selected_device()
            .filter(|d| d.state == DeviceState::Online)
            .cloned()
        {
            self.take_screenshot(&dev.serial);
        } else {
            let msg = crate::i18n::t(
                self.config.language,
                "请先连接在线安卓设备",
                "Connect an online Android device first",
            );
            self.push_toast(LogLevel::Warn, msg, None);
        }
    }

    pub fn push_remote_text(&mut self, text: String) {
        let Some(dev) = self
            .selected_device()
            .filter(|d| d.state == DeviceState::Online)
            .cloned()
        else {
            self.push_toast(
                LogLevel::Warn,
                crate::i18n::t(self.config.language, "没有在线设备可发送文本", "No online device"),
                None,
            );
            return;
        };
        if self.demo_mode {
            self.push_toast(LogLevel::Success, format!("已发送文本：{}", text), None);
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let msg = match adb::send_text_input(&adb_path, &dev.serial, &text) {
                Ok(()) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "输入".into(),
                    message: "文本已发送到手机焦点框".into(),
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "输入".into(),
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

    pub fn send_media_action(&mut self, action: adb::MediaAction) {
        let Some(dev) = self
            .selected_device()
            .filter(|d| d.state == DeviceState::Online)
            .cloned()
        else {
            return;
        };
        if self.demo_mode {
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        std::thread::spawn(move || {
            let _ = adb::send_media_action(&adb_path, &dev.serial, action);
        });
    }

    pub fn apply_device_brightness(&mut self, percent: u8) {
        let pct = percent.clamp(20, 100);
        self.config.screen_brightness = pct;
        self.save_config();
        if self.demo_mode {
            return;
        }
        if let Some(dev) = self
            .selected_device()
            .filter(|d| d.state == DeviceState::Online)
            .cloned()
        {
            let adb_path = self.config.resolved_adb_path();
            std::thread::spawn(move || {
                let _ = adb::set_device_brightness(&adb_path, &dev.serial, pct);
            });
        }
    }

    pub fn apply_device_volume(&mut self, percent: u8) {
        let pct = percent.min(100);
        self.config.media_volume = pct;
        self.volume_hud_level = pct;
        self.volume_hud_until = Some(Instant::now() + Duration::from_secs_f32(1.8));
        self.save_config();
        if self.demo_mode {
            return;
        }
        if let Some(dev) = self
            .selected_device()
            .filter(|d| d.state == DeviceState::Online)
            .cloned()
        {
            let adb_path = self.config.resolved_adb_path();
            std::thread::spawn(move || {
                let _ = adb::set_device_media_volume(&adb_path, &dev.serial, pct);
            });
        }
    }

    pub fn copy_to_clipboard(&mut self, ctx: &egui::Context, text: &str, toast_msg: &str) {
        ctx.copy_text(text.to_string());
        self.push_toast(LogLevel::Success, toast_msg, None);
    }

    pub fn reset_all_settings(&mut self) {
        let lang = self.config.language;
        let bounds = self.config.window_bounds;
        self.config = AppConfig::default();
        self.config.language = lang;
        self.config.window_bounds = bounds;
        self.cc_focus_dnd = !self.config.notifications_enabled;
        self.save_config();
        self.push_toast(
            LogLevel::Info,
            crate::i18n::t(lang, "已重置所有配置为默认值", "All settings reset to defaults"),
            None,
        );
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

    /// Requests real app icon extraction & disk caching for a visible app (rate-limited queue + 6/frame disk budget).
    pub fn request_app_icon(&mut self, serial: &str, package: &str) {
        if self.demo_mode || self.app_icons.contains_key(package) {
            return;
        }
        // Throttle synchronous disk PNG decodes per frame so scrolling hundreds of apps stays at vsync
        if self.sync_icon_loads_this_frame < 6 {
            let cache_dir = paths::icon_cache_dir();
            if adb::icon_cache_file(&cache_dir, package).is_file() {
                self.sync_icon_loads_this_frame += 1;
                if let Some((w, h, rgba)) = adb::load_cached_icon_rgba(&cache_dir, package) {
                    if self.app_icons.len() > 200 {
                        let first_key = self.app_icons.keys().next().cloned();
                        if let Some(k) = first_key {
                            self.app_icons.remove(&k);
                        }
                    }
                    let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                    let tex = self.ctx.load_texture(
                        format!("app_ic_{}", package),
                        img,
                        TextureOptions::LINEAR,
                    );
                    self.app_icons.insert(package.to_string(), tex);
                    self.app_icon_requested.insert(package.to_string());
                    return;
                }
            }
        }
        if !self.app_icon_requested.insert(package.to_string()) {
            return;
        }
        self.icon_queue
            .push_back((serial.to_string(), package.to_string()));
        self.pump_icon_queue();
    }

    fn pump_icon_queue(&mut self) {
        const MAX_ICON_WORKERS: usize = 3;
        while self.icon_workers_active < MAX_ICON_WORKERS {
            let Some((serial, package)) = self.icon_queue.pop_front() else {
                break;
            };
            self.icon_workers_active += 1;
            let adb_path = self.config.resolved_adb_path();
            let cache_dir = paths::icon_cache_dir();
            let tx = self.tx.clone();
            let ctx = self.ctx.clone();
            std::thread::spawn(move || {
                let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    adb::extract_and_cache_app_icon(&adb_path, &serial, &package, &cache_dir)
                }));
                let result = match res {
                    Ok(r) => r,
                    Err(_) => Err("图标解析线程异常".to_string()),
                };
                let _ = tx.send(BgMessage::AppIconLoaded { package, result });
                ctx.request_repaint();
            });
        }
    }

    /// Requests a compact image thumbnail keyed by path, size, and modified time.
    pub fn request_file_thumbnail(&mut self, serial: &str, entry: &RemoteFileEntry) {
        if self.demo_mode
            || entry.is_dir
            || !adb::is_image_filename(&entry.name)
            || self.fm_thumbnails.contains_key(&entry.full_path)
            || !self.fm_thumb_requested.insert(entry.full_path.clone())
        {
            return;
        }
        self.thumb_queue.push_back((
            serial.to_string(),
            entry.full_path.clone(),
            entry.size_bytes,
            entry.modified.clone(),
        ));
        self.pump_thumb_queue();
    }

    fn pump_thumb_queue(&mut self) {
        const MAX_THUMB_WORKERS: usize = 2;
        while self.thumb_workers_active < MAX_THUMB_WORKERS {
            let Some((serial, remote_path, size_bytes, modified)) = self.thumb_queue.pop_front()
            else {
                break;
            };
            self.thumb_workers_active += 1;
            let adb_path = self.config.resolved_adb_path();
            let cache_dir = paths::thumb_cache_dir();
            let tx = self.tx.clone();
            let ctx = self.ctx.clone();
            std::thread::spawn(move || {
                let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    adb::fetch_remote_thumbnail_versioned(
                        &adb_path,
                        &serial,
                        &remote_path,
                        size_bytes,
                        &modified,
                        &cache_dir,
                    )
                }));
                let result = match res {
                    Ok(r) => r,
                    Err(_) => Err("缩略图解析异常".to_string()),
                };
                let _ = tx.send(BgMessage::ThumbLoaded {
                    serial,
                    remote_path,
                    result,
                });
                ctx.request_repaint();
            });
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
        self.fm_selected_path = None;
        self.fm_selected_paths.clear();
        self.fm_anchor_path = None;
        self.fm_focused_path = None;
        self.fm_marquee_start = None;
        self.fm_marquee_cur = None;
        self.fm_marquee_base_sel.clear();
        self.fm_multi_select = false;
        self.fm_renaming = None;
        self.file_context_menu = None;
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
        if trimmed == "."
            || trimmed == ".."
            || trimmed.contains(['/', '\\'])
            || trimmed.chars().any(|c| c.is_control())
        {
            self.push_toast(
                LogLevel::Warn,
                "文件夹名称不能包含斜杠、点目录或控制字符",
                None,
            );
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

    pub fn rename_remote_entry(&mut self, entry: &RemoteFileEntry, new_name: &str) {
        let trimmed = new_name.trim();
        if trimmed.is_empty()
            || trimmed == entry.name
            || trimmed == "."
            || trimmed == ".."
            || trimmed.contains(['/', '\\'])
            || trimmed.chars().any(|c| c.is_control())
        {
            self.fm_renaming = None;
            return;
        }
        let parent = entry
            .full_path
            .rsplit_once('/')
            .map(|(p, _)| p)
            .unwrap_or(&self.fm_current_dir);
        let new_path = format!("{}/{}", parent.trim_end_matches('/'), trimmed);

        if self.demo_mode {
            if let Some(e) = self
                .fm_entries
                .iter_mut()
                .find(|x| x.full_path == entry.full_path)
            {
                e.name = trimmed.to_string();
                e.full_path = new_path;
            }
            self.fm_renaming = None;
            self.push_toast(LogLevel::Success, format!("已重命名为 {}", trimmed), None);
            return;
        }
        let Some(dev) = self.selected_device().filter(|d| d.state == DeviceState::Online) else {
            return;
        };
        let adb_path = self.config.resolved_adb_path();
        let serial = dev.serial.clone();
        let old_path = entry.full_path.clone();
        let label = trimmed.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.fm_renaming = None;

        std::thread::spawn(move || {
            let msg = match adb::rename_remote_path(&adb_path, &serial, &old_path, &new_path) {
                Ok(_) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "文件".into(),
                    message: format!("已重命名为：{}", label),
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

    pub fn open_remote_file_in_os(&mut self, entry: &RemoteFileEntry) {
        if entry.is_dir {
            self.load_remote_dir(&entry.full_path);
            return;
        }
        if self.demo_mode {
            self.push_toast(LogLevel::Info, format!("打开文件 {}（演示模式）", entry.name), None);
            return;
        }
        let Some(dev) = self.selected_device().filter(|d| d.state == DeviceState::Online) else {
            return;
        };
        let adb_path = self.config.resolved_adb_path();
        let serial = dev.serial.clone();
        let remote = entry.full_path.clone();
        let name = entry.name.clone();
        let safe_name = sanitize_local_filename(&entry.name);
        let dest = paths::cache_root_dir().join("opened").join(&safe_name);
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some(format!("正在打开 {}…", name));

        std::thread::spawn(move || {
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let msg = match adb::pull_file(&adb_path, &serial, &remote, &dest) {
                Ok(_) => match paths::open_file_in_os(&dest) {
                    Ok(()) => BgMessage::ActionFinished {
                        level: LogLevel::Info,
                        source: "文件".into(),
                        message: format!("已使用系统程序打开：{}", name),
                        refresh_devices: false,
                        refresh_dir: false,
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

    pub fn download_remote_files_to_folder(&mut self, entries: Vec<RemoteFileEntry>) {
        let files: Vec<RemoteFileEntry> = entries.into_iter().filter(|e| !e.is_dir).collect();
        if files.is_empty() {
            return;
        }
        let Some(dev) = self
            .selected_device()
            .filter(|d| d.state == DeviceState::Online)
            .cloned()
        else {
            return;
        };
        let Some(dest_dir) = rfd::FileDialog::new()
            .set_title("选择电脑保存目录")
            .pick_folder()
        else {
            return;
        };
        if self.demo_mode {
            self.push_toast(
                LogLevel::Success,
                format!("已下载 {} 个文件（演示模式）", files.len()),
                Some(dest_dir),
            );
            return;
        }

        let adb_path = self.config.resolved_adb_path();
        let serial = dev.serial;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some(format!("正在批量下载 {} 个文件…", files.len()));

        std::thread::spawn(move || {
            let total = files.len();
            let mut ok_count = 0usize;
            let mut last_err: Option<String> = None;
            let mut used_names: HashSet<String> = HashSet::new();

            for entry in files {
                let mut safe = sanitize_local_filename(&entry.name);
                if used_names.contains(&safe) {
                    let (stem, ext) = match safe.rsplit_once('.') {
                        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{}", e)),
                        _ => (safe.clone(), String::new()),
                    };
                    let mut idx = 1usize;
                    loop {
                        let cand = format!("{}_{}{}", stem, idx, ext);
                        if !used_names.contains(&cand) {
                            safe = cand;
                            break;
                        }
                        idx += 1;
                    }
                }
                used_names.insert(safe.clone());
                let dest = dest_dir.join(&safe);
                match adb::pull_file(&adb_path, &serial, &entry.full_path, &dest) {
                    Ok(_) => ok_count += 1,
                    Err(e) => last_err = Some(e),
                }
            }

            let msg = if ok_count == total {
                BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "下载".into(),
                    message: format!("已批量下载 {} 个文件至电脑", ok_count),
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: Some(dest_dir),
                    wireless_connected: None,
                }
            } else if ok_count > 0 {
                BgMessage::ActionFinished {
                    level: LogLevel::Warn,
                    source: "下载".into(),
                    message: format!(
                        "已下载 {}/{} 个文件（部分失败：{}）",
                        ok_count,
                        total,
                        last_err.unwrap_or_default()
                    ),
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: Some(dest_dir),
                    wireless_connected: None,
                }
            } else {
                BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "下载".into(),
                    message: last_err.unwrap_or_else(|| "批量下载失败".to_string()),
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                }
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

    pub fn delete_remote_entries(&mut self, entries: Vec<RemoteFileEntry>) {
        if entries.is_empty() {
            return;
        }
        let Some(dev) = self
            .selected_device()
            .filter(|d| d.state == DeviceState::Online)
            .cloned()
        else {
            return;
        };
        if self.demo_mode {
            let removed: HashSet<String> = entries.iter().map(|e| e.full_path.clone()).collect();
            self.fm_entries.retain(|e| !removed.contains(&e.full_path));
            self.push_toast(
                LogLevel::Info,
                format!("已删除 {} 个项目（演示模式）", entries.len()),
                None,
            );
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let serial = dev.serial;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some(format!("正在删除 {} 个项目…", entries.len()));

        std::thread::spawn(move || {
            let total = entries.len();
            let mut ok_count = 0usize;
            let mut last_err: Option<String> = None;
            for entry in entries {
                match adb::delete_remote_path(&adb_path, &serial, &entry.full_path) {
                    Ok(_) => ok_count += 1,
                    Err(e) => last_err = Some(e),
                }
            }
            let msg = if ok_count == total {
                BgMessage::ActionFinished {
                    level: LogLevel::Info,
                    source: "文件".into(),
                    message: format!("已删除 {} 个手机项目", ok_count),
                    refresh_devices: false,
                    refresh_dir: true,
                    open_folder: None,
                    wireless_connected: None,
                }
            } else if ok_count > 0 {
                BgMessage::ActionFinished {
                    level: LogLevel::Warn,
                    source: "文件".into(),
                    message: format!(
                        "已删除 {}/{} 项（部分失败：{}）",
                        ok_count,
                        total,
                        last_err.unwrap_or_default()
                    ),
                    refresh_devices: false,
                    refresh_dir: true,
                    open_folder: None,
                    wireless_connected: None,
                }
            } else {
                BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "文件".into(),
                    message: last_err.unwrap_or_else(|| "批量删除失败".to_string()),
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                }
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
        self.config
            .file_bookmarks
            .push(FileBookmark { name: name.clone(), path });
        self.save_config();
        self.push_toast(LogLevel::Success, format!("已收藏书签：{}", name), None);
    }

    pub fn install_remote_apk(&mut self, entry: &RemoteFileEntry) {
        let Some(dev) = self
            .selected_device()
            .filter(|d| d.state == DeviceState::Online)
            .cloned()
        else {
            return;
        };
        let fname = entry.name.clone();
        if self.demo_mode {
            self.push_toast(
                LogLevel::Success,
                format!("已安装 {}（演示模式）", fname),
                None,
            );
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let serial = dev.serial;
        let remote = entry.full_path.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some(format!("正在安装 {}...", fname));
        std::thread::spawn(move || {
            let msg = match adb::install_remote_apk(&adb_path, &serial, &remote) {
                Ok(_) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "APK 安装".to_string(),
                    message: format!("已安装 {}", fname),
                    refresh_devices: false,
                    refresh_dir: false,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "APK 安装".to_string(),
                    message: format!("安装 {} 失败：{}", fname, e),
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

    pub fn start_session(&mut self, serial: &str, mode: LaunchMode, _record: bool) {
        self.start_app_session(serial, mode, None, false);
    }

    pub fn start_app_session(
        &mut self,
        serial: &str,
        mode: LaunchMode,
        app_target: Option<(&str, &str)>,
        _record: bool,
    ) {
        let Some(dev) = self.devices.iter().find(|d| d.serial == serial).cloned() else {
            return;
        };
        if let Some((pkg, app_cn)) = app_target {
            self.config.record_recent_app(pkg, app_cn);
            self.save_config();
        }

        let lang = self.config.language;
        let name = self.device_display_name(&dev);
        let mode_label = if mode == LaunchMode::Camera {
            self.config.camera.facing_label_i18n(lang).to_string()
        } else if let Some((_, app_cn)) = app_target {
            if mode == LaunchMode::VirtualDisplay {
                if lang.is_en() {
                    format!("Virtual \"{}\"", app_cn)
                } else {
                    format!("虚拟屏「{}」", app_cn)
                }
            } else if lang.is_en() {
                format!("Mirror \"{}\"", app_cn)
            } else {
                format!("主屏「{}」", app_cn)
            }
        } else if mode == LaunchMode::VirtualDisplay {
            crate::i18n::t(lang, "虚拟显示器", "Virtual Display").to_string()
        } else {
            crate::i18n::t(lang, "实体主屏", "Physical Screen").to_string()
        };

        if self.demo_mode {
            self.demo_running.insert(dev.serial.clone(), mode);
            self.live_fps.insert(dev.serial.clone(), 120);
            let msg = if lang.is_en() {
                format!("Started {} {} (Demo)", name, mode_label)
            } else {
                format!("已启动 {} {}（演示模式）", name, mode_label)
            };
            self.push_toast(LogLevel::Success, msg, None);
            return;
        }

        let session_key = ScrcpyManager::compute_session_key(&dev.serial, mode, app_target);
        if self.scrcpy.has_session_key(&session_key)
            || self.starting_sessions.contains(&session_key)
        {
            let msg = crate::i18n::t(
                lang,
                "该投屏或应用窗口已在运行中",
                "That mirror or app window is already running",
            )
            .to_string();
            self.push_toast(LogLevel::Warn, msg, None);
            return;
        }
        self.starting_sessions.insert(session_key.clone());

        // Audit #3: Run ensure_screen_awake + scrcpy spawn off the UI thread so GUI never stutters!
        let scrcpy_path = self.config.resolved_scrcpy_path();
        let adb_path = self.config.resolved_adb_path();
        let mirror_opts = self.config.mirror.clone();
        let vd_opts = self.config.virtual_display.clone();
        let cam_opts = self.config.camera.clone();
        let per_app_ov = app_target
            .and_then(|(pkg, _)| self.config.app_overrides.get(pkg))
            .cloned();
        let owned_target = app_target.map(|(p, n)| (p.to_string(), n.to_string()));
        let has_existing_audio = self.scrcpy.has_audio_session_for(&dev.serial);

        let (ev_tx, ev_rx) = mpsc::channel();
        let bg_tx = self.tx.clone();
        let ctx_ev = self.ctx.clone();
        std::thread::spawn(move || {
            while let Ok(ev) = ev_rx.recv() {
                let _ = bg_tx.send(BgMessage::Scrcpy(ev));
                ctx_ev.request_repaint();
            }
        });

        let session_tx = self.session_tx.clone();
        let ctx = self.ctx.clone();
        let serial_owned = dev.serial.clone();
        let name_owned = name.clone();
        let mode_label_owned = mode_label.clone();

        std::thread::spawn(move || {
            let target_ref = owned_target
                .as_ref()
                .map(|(p, n)| (p.as_str(), n.as_str()));
            let result = scrcpy::spawn_session_blocking_with_lang(
                &scrcpy_path,
                &adb_path,
                &serial_owned,
                &name_owned,
                mode,
                &mirror_opts,
                &vd_opts,
                &cam_opts,
                per_app_ov.as_ref(),
                target_ref,
                has_existing_audio,
                ev_tx,
                lang,
            );
            let _ = session_tx.send(SessionBgMessage::Started {
                session_key,
                name: name_owned,
                mode_label: mode_label_owned,
                result,
            });
            ctx.request_repaint();
        });
    }

    pub fn create_app_desktop_shortcut(&mut self, serial: &str, app_info: &AndroidAppInfo) {
        let Some(dev) = self.devices.iter().find(|d| d.serial == serial).cloned() else {
            return;
        };
        let lang = self.config.language;
        let dev_name = self.device_display_name(&dev);
        let scrcpy_path = self.config.resolved_scrcpy_path();
        let per_app_ov = self.config.app_overrides.get(&app_info.package);
        let args = scrcpy::build_scrcpy_args_with_lang(
            &dev.serial,
            &dev_name,
            LaunchMode::VirtualDisplay,
            &self.config.mirror,
            &self.config.virtual_display,
            &self.config.camera,
            per_app_ov,
            Some((&app_info.package, &app_info.name)),
            false,
            lang,
        );
        let shortcut_title = if lang.is_en() {
            format!("{} (Virtual Display)", app_info.name)
        } else {
            format!("{} (虚拟屏)", app_info.name)
        };
        match system::create_desktop_shortcut(&shortcut_title, &scrcpy_path, &args) {
            Ok(path) => {
                let fname = path.file_name().unwrap_or_default().to_string_lossy();
                let msg = if lang.is_en() {
                    format!("Desktop shortcut created: {}", fname)
                } else {
                    format!("已创建桌面快捷方式：{}", fname)
                };
                self.push_log(LogLevel::Success, "快捷方式", &msg);
                self.push_toast(LogLevel::Success, msg, path.parent().map(|p| p.to_path_buf()));
            }
            Err(e) => {
                self.push_log(LogLevel::Error, "快捷方式", &e);
                self.push_toast(LogLevel::Error, e, None);
            }
        }
    }

    /// Audit #3: Detaches all sessions for `serial` immediately and closes them cleanly off the UI thread.
    pub fn stop_mirror(&mut self, serial: &str) {
        let lang = self.config.language;
        self.live_fps.remove(serial);
        if self.demo_mode {
            self.demo_running.remove(serial);
            self.push_toast(
                LogLevel::Info,
                crate::i18n::t(lang, "已停止投屏会话", "Mirroring stopped"),
                None,
            );
            return;
        }

        let (sessions, had_audio) = self.scrcpy.take_sessions_for(serial);
        if sessions.is_empty() {
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let serial_owned = serial.to_string();
        std::thread::spawn(move || {
            scrcpy::close_sessions_blocking(&adb_path, &serial_owned, sessions, had_audio);
        });
        let msg = crate::i18n::t(lang, "已停止投屏会话", "Mirroring stopped").to_string();
        self.push_log(LogLevel::Info, "投屏", &msg);
        self.push_toast(LogLevel::Info, msg, None);
    }

    /// Audit #9: Closes a single active mirror/app window by session key off the UI thread.
    pub fn stop_session_by_key(&mut self, key: &str) {
        let lang = self.config.language;
        if let Some((session, pause_media)) = self.scrcpy.take_session_by_key(key) {
            let serial = session.serial.clone();
            let label = session.label.clone();
            if self.scrcpy.active_count_for(&serial) == 0 {
                self.live_fps.remove(&serial);
            }
            let adb_path = self.config.resolved_adb_path();
            std::thread::spawn(move || {
                scrcpy::close_sessions_blocking(&adb_path, &serial, vec![session], pause_media);
            });
            let msg = if lang.is_en() {
                format!("Closed {}", label)
            } else {
                format!("已关闭「{}」", label)
            };
            self.push_log(LogLevel::Info, "投屏", &msg);
            self.push_toast(LogLevel::Info, msg, None);
        }
    }

    /// Closes all active Virtual Display sessions for `serial` cleanly off the UI thread.
    pub fn stop_vd_sessions_for(&mut self, serial: &str) {
        let lang = self.config.language;
        if self.demo_mode {
            if matches!(self.demo_running.get(serial), Some(LaunchMode::VirtualDisplay)) {
                self.demo_running.remove(serial);
                let msg = if lang.is_en() {
                    "Closed virtual display".to_string()
                } else {
                    "已关闭虚拟屏窗口".to_string()
                };
                self.push_log(LogLevel::Info, "投屏", &msg);
                self.push_toast(LogLevel::Info, msg, None);
            }
            return;
        }

        let (sessions, pause_media) = self.scrcpy.take_vd_sessions_for(serial);
        let count = sessions.len();
        if count == 0 {
            return;
        }
        if self.scrcpy.active_count_for(serial) == 0 {
            self.live_fps.remove(serial);
        }
        let adb_path = self.config.resolved_adb_path();
        let serial_owned = serial.to_string();
        std::thread::spawn(move || {
            scrcpy::close_sessions_blocking(&adb_path, &serial_owned, sessions, pause_media);
        });
        let msg = if lang.is_en() {
            format!("Closed {} virtual display(s)", count)
        } else {
            format!("已关闭 {} 个虚拟屏窗口", count)
        };
        self.push_log(LogLevel::Info, "投屏", &msg);
        self.push_toast(LogLevel::Info, msg, None);
    }

    #[allow(dead_code)]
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
        if let Some(paths) = rfd::FileDialog::new()
            .set_title("选择要上传到手机的文件（支持多选）")
            .pick_files()
        {
            if paths.len() == 1 {
                if let Some(first) = paths.into_iter().next() {
                    self.push_file_path_to(&serial, first, &dir);
                }
            } else if !paths.is_empty() {
                if self.demo_mode {
                    self.push_toast(
                        LogLevel::Success,
                        format!("已上传 {} 个文件 → {}", paths.len(), dir),
                        None,
                    );
                    return;
                }
                let adb_path = self.config.resolved_adb_path();
                let tx = self.tx.clone();
                let ctx = self.ctx.clone();
                let total = paths.len();
                self.busy_label = Some(format!("正在上传 {} 个文件…", total));
                std::thread::spawn(move || {
                    let mut ok_count = 0usize;
                    let mut last_err = String::new();
                    for path in paths {
                        match adb::push_file(&adb_path, &serial, &path, &dir) {
                            Ok(_) => ok_count += 1,
                            Err(e) => last_err = e,
                        }
                    }
                    let msg = if ok_count == total {
                        BgMessage::ActionFinished {
                            level: LogLevel::Success,
                            source: "传输".into(),
                            message: format!("已批量上传 {} 个文件至 {}", ok_count, dir),
                            refresh_devices: false,
                            refresh_dir: true,
                            open_folder: None,
                            wireless_connected: None,
                        }
                    } else {
                        BgMessage::ActionFinished {
                            level: LogLevel::Warn,
                            source: "传输".into(),
                            message: format!("成功 {} / {}：{}", ok_count, total, last_err),
                            refresh_devices: false,
                            refresh_dir: true,
                            open_folder: None,
                            wireless_connected: None,
                        }
                    };
                    let _ = tx.send(msg);
                    ctx.request_repaint();
                });
            }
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
                TrayCommand::ShowWindow => {
                    self.window_hidden = false;
                    self.tray.set_window_hidden(false);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayCommand::OpenPhysicalMirror => {
                    if let Some(dev) = self
                        .selected_device()
                        .filter(|d| d.state == DeviceState::Online)
                        .or_else(|| self.devices.iter().find(|d| d.state == DeviceState::Online))
                        .cloned()
                    {
                        self.start_session(&dev.serial, LaunchMode::Physical, false);
                    } else {
                        self.window_hidden = false;
                        self.tray.set_window_hidden(false);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                }
                TrayCommand::OpenVdApp { package, name } => {
                    if let Some(dev) = self
                        .selected_device()
                        .filter(|d| d.state == DeviceState::Online)
                        .or_else(|| self.devices.iter().find(|d| d.state == DeviceState::Online))
                        .cloned()
                    {
                        self.start_app_session(
                            &dev.serial,
                            LaunchMode::VirtualDisplay,
                            Some((&package, &name)),
                            false,
                        );
                    }
                }
                TrayCommand::WakeUp => {
                    if let Some(dev) = self
                        .selected_device()
                        .filter(|d| d.state == DeviceState::Online)
                        .cloned()
                    {
                        self.send_key_action(&dev.serial, KeyAction::WakeUp, "唤醒屏幕");
                    }
                }
                TrayCommand::Sleep => {
                    if let Some(dev) = self
                        .selected_device()
                        .filter(|d| d.state == DeviceState::Online)
                        .cloned()
                    {
                        self.send_key_action(&dev.serial, KeyAction::Sleep, "关闭屏幕");
                    }
                }
                TrayCommand::StopAll => {
                    self.stop_all_sessions();
                }
                TrayCommand::TakeScreenshot => {
                    self.take_screenshot_now();
                }
                TrayCommand::Quit => {
                    self.request_quit_now(ctx);
                }
            }
        }
    }

    pub fn request_quit_now(&mut self, ctx: &egui::Context) {
        self.force_quit = true;
        self.show_close_dialog = false;
        self.close_settings();
        self.window_hidden = false;
        self.tray.set_window_hidden(false);
        self.stop_qr_pairing();
        self.scrcpy.stop_all();
        system::set_prevent_sleep(false);
        let _ = self.config.save();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub fn minimize_to_tray_now(&mut self, ctx: &egui::Context) {
        self.show_close_dialog = false;
        self.close_settings();
        self.window_hidden = true;
        self.tray.set_window_hidden(true);
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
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
                            // Clear unplugged USB devices from de-duplication set so re-plugging triggers again
                            let current_usb_serials: HashSet<String> = self
                                .devices
                                .iter()
                                .filter(|d| d.connection == ConnectionKind::Usb)
                                .map(|d| d.serial.clone())
                                .collect();
                            self.auto_wifi_attempted
                                .retain(|s| current_usb_serials.contains(s));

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

                            // Auto-enable wireless debugging & auto-connect when a wired USB phone connects!
                            if self.config.auto_wifi_on_usb && !self.demo_mode {
                                let online_wifi_ips: HashSet<String> = self
                                    .devices
                                    .iter()
                                    .filter(|d| {
                                        d.state == DeviceState::Online
                                            && d.connection == ConnectionKind::Wifi
                                    })
                                    .filter_map(|d| d.wifi_ip.clone())
                                    .collect();

                                let auto_targets: Vec<(String, String)> = self
                                    .devices
                                    .iter()
                                    .filter(|d| {
                                        d.state == DeviceState::Online
                                            && d.connection == ConnectionKind::Usb
                                            && d.wifi_ip.as_ref().is_some_and(|ip| {
                                                !online_wifi_ips.contains(ip)
                                            })
                                            && !self.auto_wifi_attempted.contains(&d.serial)
                                    })
                                    .map(|d| (d.serial.clone(), self.device_display_name(d)))
                                    .collect();

                                for (usb_serial, label) in auto_targets {
                                    self.auto_wifi_attempted.insert(usb_serial.clone());
                                    self.push_log(
                                        LogLevel::Info,
                                        "自动无线",
                                        format!(
                                            "检测到有线设备「{}」，自动开启无线调试并建立连接…",
                                            label
                                        ),
                                    );
                                    self.switch_usb_to_wifi(&usb_serial, &label);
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
                            self.push_log(LogLevel::Info, "应用", format!("已加载 {} 个应用（自动后台缓存图标）", cnt));
                        }
                        Err(e) => {
                            self.push_log(LogLevel::Warn, "应用", format!("加载应用列表失败：{}", e));
                        }
                    }
                }
                BgMessage::AppIconLoaded { package, result } => {
                    self.icon_workers_active = self.icon_workers_active.saturating_sub(1);
                    if let Ok((w, h, rgba)) = result {
                        if self.app_icons.len() > 200 {
                            if let Some(evict) = self.app_icons.keys().next().cloned() {
                                self.app_icons.remove(&evict);
                            }
                        }
                        let image = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                        let tex = self.ctx.load_texture(
                            format!("app_ic_{}", package),
                            image,
                            TextureOptions::LINEAR,
                        );
                        self.app_icons.insert(package, tex);
                    }
                    self.pump_icon_queue();
                }
                BgMessage::PreviewCaptured { serial, result } => {
                    self.is_fetching_preview = false;
                    // Black-screen guard: ONLY overwrite preview texture if screen is NOT pitch black!
                    if let Ok(PreviewCapture::Frame { width, height, mut rgba }) = result {
                        let r = (width.min(height) as f32 * 0.08).clamp(12.0, 48.0);
                        round_rgba_corners(&mut rgba, width, height, r);
                        let image = ColorImage::from_rgba_unmultiplied([width, height], &rgba);
                        let tex = self.ctx.load_texture(
                            format!("live_preview_{}", serial),
                            image,
                            TextureOptions::LINEAR,
                        );
                        self.preview_textures.insert(serial, tex);
                    }
                }
                BgMessage::DirListed {
                    serial,
                    path,
                    result,
                } => {
                    if self.selected_serial.as_deref() == Some(serial.as_str())
                        && path == self.fm_current_dir
                    {
                        self.fm_loading = false;
                        match result {
                            Ok(entries) => {
                                self.fm_entries = entries;
                                self.fm_error = None;
                            }
                            Err(e) => {
                                self.fm_error = Some(e);
                            }
                        }
                    }
                }
                BgMessage::ThumbLoaded {
                    serial,
                    remote_path,
                    result,
                } => {
                    self.thumb_workers_active = self.thumb_workers_active.saturating_sub(1);
                    if self.selected_serial.as_deref() == Some(serial.as_str()) {
                        if let Ok((w, h, rgba)) = result {
                            if self.fm_thumbnails.len() > 120 {
                                if let Some(evict) = self.fm_thumbnails.keys().next().cloned() {
                                    self.fm_thumbnails.remove(&evict);
                                }
                            }
                            let image = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                            let tex = self.ctx.load_texture(
                                format!("fm_thumb_{}", remote_path),
                                image,
                                TextureOptions::LINEAR,
                            );
                            self.fm_thumbnails.insert(remote_path, tex);
                        }
                    }
                    self.pump_thumb_queue();
                }
                BgMessage::NotificationsPolled { serial, result } => {
                    self.is_polling_notifs = false;
                    if !self.config.notifications_enabled {
                        continue;
                    }
                    if let Ok(notifs) = result {
                        if self.seen_notifications.len() > 2000 {
                            let prefix = format!("{}|", serial);
                            let mut next: HashSet<String> = self
                                .seen_notifications
                                .iter()
                                .filter(|s| !s.starts_with(&prefix))
                                .take(500)
                                .cloned()
                                .collect();
                            for n in &notifs {
                                let sig = format!("{}|{}|{}", serial, n.key, n.post_time);
                                if self.seen_notifications.contains(&sig) {
                                    next.insert(sig);
                                }
                            }
                            self.seen_notifications = next;
                        }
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
                BgMessage::QrPairProgress { seq, status } => {
                    if seq == self.qr_session_seq {
                        if let Some(session) = &mut self.qr_pairing {
                            session.status = status;
                        }
                    }
                }
                BgMessage::QrPairFinished {
                    seq,
                    success,
                    message,
                    address,
                } => {
                    if seq != self.qr_session_seq {
                        continue;
                    }
                    if let Some(session) = &mut self.qr_pairing {
                        session.status = message.clone();
                        session.is_paired = success;
                    }
                    if let Some(addr) = address {
                        self.config.record_wireless_history(&addr, "扫码配对设备");
                        self.save_config();
                    }
                    let lvl = if success {
                        LogLevel::Success
                    } else {
                        LogLevel::Error
                    };
                    self.push_log(lvl, "扫码配对", &message);
                    self.push_toast(lvl, message, None);
                    if success {
                        self.refresh_devices();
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
                BgMessage::Scrcpy(ScrcpyEvent::LiveFps { serial, fps }) => {
                    self.live_fps.insert(serial, fps);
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

        // Audit #3: Receive asynchronously spawned scrcpy sessions from worker threads
        let mut session_msgs = Vec::new();
        while let Ok(sm) = self.session_rx.try_recv() {
            session_msgs.push(sm);
        }
        for sm in session_msgs {
            match sm {
                SessionBgMessage::Started {
                    session_key,
                    name,
                    mode_label,
                    result,
                } => {
                    self.starting_sessions.remove(&session_key);
                    let lang = self.config.language;
                    match result {
                        Ok(mut prepared) => {
                            if self.force_quit {
                                prepared.session.kill_now();
                                continue;
                            }
                            self.scrcpy
                                .insert_session(prepared.session_key, prepared.session);
                            self.push_log(LogLevel::Info, "命令", prepared.cmd_preview);
                            let mut msg = if lang.is_en() {
                                format!("Started {} {}", name, mode_label)
                            } else {
                                format!("已启动 {} {}", name, mode_label)
                            };
                            if prepared.audio_suppressed {
                                msg.push_str(crate::i18n::t(
                                    lang,
                                    "（已自动静音副窗防重音）",
                                    " (secondary audio muted)",
                                ));
                            }
                            self.push_log(LogLevel::Success, "投屏", &msg);
                            self.push_toast(LogLevel::Success, msg, None);
                        }
                        Err(e) => {
                            self.push_log(LogLevel::Error, "投屏", &e);
                            self.push_toast(LogLevel::Error, e, None);
                        }
                    }
                }
            }
        }

        for exited in self.scrcpy.poll_exited() {
            if self.scrcpy.active_count_for(&exited.serial) == 0 {
                self.live_fps.remove(&exited.serial);
            }
            if (exited.has_audio || exited.mode == LaunchMode::VirtualDisplay)
                && !self.scrcpy.has_audio_session_for(&exited.serial)
                && !exited.serial.is_empty()
            {
                let adb_path = self.config.resolved_adb_path();
                let serial = exited.serial.clone();
                std::thread::spawn(move || {
                    scrcpy::silence_android_media_fast(&adb_path, &serial);
                });
            }
            let mode_label = match exited.mode {
                LaunchMode::VirtualDisplay => "虚拟显示器",
                LaunchMode::Camera => "摄像头",
                LaunchMode::Physical => "投屏",
            };
            if exited.success {
                self.push_log(
                    LogLevel::Info,
                    mode_label,
                    format!("{} {}窗口已关闭", exited.device_name, mode_label),
                );
            } else {
                let detail = exited
                    .last_error
                    .unwrap_or_else(|| format!("退出码 {:?}（请查看运行日志）", exited.code));
                let msg = format!("{} 启动{}失败：{}", exited.device_name, mode_label, detail);
                self.push_log(LogLevel::Error, mode_label, &msg);
                self.push_toast(LogLevel::Error, msg, None);
            }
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
                self.install_apk_path(&serial, path);
            } else {
                self.push_file_path_to(&serial, path, &upload_dir);
            }
        }
    }

    fn advance_theme_reveal(&mut self, ctx: &egui::Context) {
        let mut captured_screenshot: Option<std::sync::Arc<ColorImage>> = None;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    captured_screenshot = Some(image.clone());
                }
            }
        });

        match self.theme_reveal.clone() {
            Some(ThemeRevealState::Capturing {
                origin,
                target_theme,
                requested_at,
            }) => {
                if let Some(shot) = captured_screenshot {
                    let old_tex = ctx.load_texture(
                        "theme_reveal_old_frame",
                        shot,
                        TextureOptions::LINEAR,
                    );
                    self.config.theme = target_theme;
                    let _ = self.config.save();
                    self.theme_reveal = Some(ThemeRevealState::Animating {
                        origin,
                        started_at: Instant::now(),
                        old_tex,
                    });
                } else if requested_at.elapsed() >= Duration::from_millis(180) {
                    // Fallback if platform doesn't emit Screenshot event (e.g. headless)
                    self.config.theme = target_theme;
                    let _ = self.config.save();
                    self.theme_reveal = None;
                }
            }
            Some(ThemeRevealState::Animating { started_at, .. }) => {
                if started_at.elapsed() >= Duration::from_secs_f32(0.46) {
                    self.theme_reveal = None;
                }
            }
            None => {}
        }
    }

    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if self.force_quit {
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            match self.config.close_action {
                CloseAction::Quit => {}
                CloseAction::MinimizeToTray => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    self.minimize_to_tray_now(ctx);
                    ctx.request_repaint();
                }
                CloseAction::Ask => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    self.close_all_context_menus();
                    self.device_dropdown_open = false;
                    self.close_remember_choice = false;
                    self.show_close_dialog = true;
                    ctx.request_repaint();
                }
            }
        }
    }

    #[allow(dead_code)]
    pub fn open_capture_folder(&mut self) {
        let dir = self.config.resolved_capture_dir();
        if let Err(e) = paths::open_folder_in_explorer(&dir) {
            self.push_toast(LogLevel::Error, e, None);
        }
    }
}

impl eframe::App for ScrcpyDeskApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync_icon_loads_this_frame = 0;

        // Track validated window geometry for next launch
        ctx.input(|i| {
            let vp = i.viewport();
            if !vp.minimized.unwrap_or(false) && !self.window_hidden {
                if let (Some(inner), Some(outer)) = (vp.inner_rect, vp.outer_rect) {
                    if (380.0..=2600.0).contains(&inner.width())
                        && (720.0..=1800.0).contains(&inner.height())
                    {
                        self.config.window_bounds = Some([
                            inner.width().round(),
                            inner.height().round(),
                            outer.min.x.round(),
                            outer.min.y.round(),
                        ]);
                    }
                }
            }
        });

        // Global Desktop & iOS 26 Keyboard Shortcuts
        let wants_kb = ctx.wants_keyboard_input();
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::K)) {
            if self.spotlight_open {
                self.close_spotlight();
            } else {
                self.open_spotlight();
            }
        } else if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::L)) {
            if self.lock_open {
                self.unlock_lock_screen();
            } else {
                self.open_lock_screen();
            }
        } else if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Comma)) {
            if self.settings_open {
                self.close_settings();
            } else {
                self.open_settings();
            }
        } else if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Slash)) {
            self.show_shortcuts_modal = !self.show_shortcuts_modal;
        } else if !wants_kb && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Num1)) {
            self.switch_tab(ActiveTab::Deck);
        } else if !wants_kb && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Num2)) {
            self.switch_tab(ActiveTab::Files);
        } else if !wants_kb && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Num3)) {
            self.switch_tab(ActiveTab::Wireless);
        }

        // Advance 4-substep harmonic spring physics for all iOS 26 shell transitions
        let mut springs_active = false;
        let step_dt = ctx.input(|i| i.stable_dt);
        springs_active |= self.home_pager_spring.step(step_dt);
        springs_active |= self.cc_spring.step(step_dt);
        springs_active |= self.lock_spring.step(step_dt);
        springs_active |= self.spotlight_spring.step(step_dt);
        springs_active |= self.switcher_spring.step(step_dt);
        springs_active |= self.di_scale_spring.step(step_dt);

        self.handle_close_request(ctx);
        self.advance_theme_reveal(ctx);
        self.drain_background_events();
        self.handle_tray_events(ctx);
        self.handle_dropped_files(ctx);

        // Smooth bottom-sheet App Drawer slide animation (0.0 <-> 1.0), paused during direct 1:1 dragging
        let target_anim = if self.app_drawer_open { 1.0_f32 } else { 0.0_f32 };
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.033);
        let diff = target_anim - self.app_drawer_anim;
        let drawer_animating = !self.drawer_dragging && diff.abs() > 0.0015;
        if drawer_animating {
            self.app_drawer_anim += diff * (1.0 - (-dt * 15.0).exp());
            if (target_anim - self.app_drawer_anim).abs() <= 0.0015 {
                self.app_drawer_anim = target_anim;
            }
        }

        // Native spring-damped cubic-bezier(0.22, 1, 0.36, 1) open/close for Full-Window `投屏设置` (280ms)
        const SETTINGS_DUR: f32 = 0.28;
        let target_set = if self.settings_open { 1.0_f32 } else { 0.0_f32 };
        let settings_animating = (target_set - self.settings_open_linear).abs() > 0.0005;
        if settings_animating {
            let step = dt / SETTINGS_DUR;
            if target_set > self.settings_open_linear {
                self.settings_open_linear = (self.settings_open_linear + step).min(1.0);
                self.settings_anim = cubic_bezier_spring(self.settings_open_linear);
            } else {
                self.settings_open_linear = (self.settings_open_linear - step).max(0.0);
                self.settings_anim = 1.0 - cubic_bezier_spring(1.0 - self.settings_open_linear);
            }
        } else {
            self.settings_open_linear = target_set;
            self.settings_anim = target_set;
        }

        // Symmetrical 280ms cubic-bezier(0.22, 1, 0.36, 1) Push/Pop for Settings subpages
        if let Some(sub) = self.settings_subpage {
            self.settings_last_subpage = Some(sub);
        }
        let target_sub = if self.settings_subpage.is_some() { 1.0_f32 } else { 0.0_f32 };
        let subpage_animating = (target_sub - self.settings_subpage_linear).abs() > 0.0005;
        if subpage_animating {
            let step = dt / SETTINGS_DUR;
            if target_sub > self.settings_subpage_linear {
                self.settings_subpage_linear = (self.settings_subpage_linear + step).min(1.0);
                self.settings_subpage_anim = cubic_bezier_spring(self.settings_subpage_linear);
            } else {
                self.settings_subpage_linear = (self.settings_subpage_linear - step).max(0.0);
                self.settings_subpage_anim =
                    1.0 - cubic_bezier_spring(1.0 - self.settings_subpage_linear);
            }
        } else {
            self.settings_subpage_linear = target_sub;
            self.settings_subpage_anim = target_sub;
        }
        if self.settings_subpage.is_none() && self.settings_subpage_anim <= 0.001 {
            self.settings_last_subpage = None;
        }

        let should_prevent_sleep = self.config.mirror.prevent_pc_sleep
            && (self.scrcpy.active_count() > 0 || self.has_online_device());
        if should_prevent_sleep != self.sleep_prevented {
            system::set_prevent_sleep(should_prevent_sleep);
            self.sleep_prevented = should_prevent_sleep;
        }

        // Audit #2: Only clone AppConfig & sync tray when device selection, label, or config changed!
        let tray_label = self
            .selected_device()
            .map(|d| self.device_display_name(d))
            .unwrap_or_else(|| {
                crate::i18n::t(self.config.language, "等待设备连接", "Waiting for device")
                    .to_string()
            });
        let tray_serial = self
            .selected_device()
            .filter(|d| d.state == DeviceState::Online)
            .or_else(|| self.devices.iter().find(|d| d.state == DeviceState::Online))
            .map(|d| d.serial.clone());

        if self.tray_sync_dirty
            || self.last_tray_serial != tray_serial
            || self.last_tray_label != tray_label
        {
            self.tray_sync_dirty = false;
            self.last_tray_serial = tray_serial.clone();
            self.last_tray_label = tray_label.clone();
            let tray_snapshot = TrayRuntimeSnapshot {
                serial: tray_serial,
                device_name: tray_label.clone(),
                scrcpy_path: self.config.resolved_scrcpy_path(),
                adb_path: self.config.resolved_adb_path(),
                config: self.config.clone(),
            };
            self.tray
                .sync_state(&tray_label, &self.config.pinned_tray_apps, tray_snapshot);
        }

        self.toasts.retain(|t| {
            let limit = if t.launch_vd_app.is_some() { 6.5 } else { 4.2 };
            t.created_at.elapsed() < Duration::from_secs_f32(limit)
        });

        // Smart device refresh: 5 min when online device connected, 5 sec when none connected
        if !self.demo_mode {
            let refresh_interval = if self.has_online_device() {
                Duration::from_secs(300)
            } else {
                Duration::from_secs(5)
            };
            if !self.is_refreshing && self.last_refresh.elapsed() >= refresh_interval {
                self.refresh_devices();
            }

            // Silent 10-second live screenshot preview for immersive portrait background
            if !self.window_hidden
                && self.config.live_preview_enabled
                && self.active_tab == ActiveTab::Deck
                && !self.app_drawer_open
                && !self.settings_open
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

        let ctx_menu_animating = (self.app_context_menu.is_some()
            || self.file_context_menu.is_some()
            || self.device_context_menu.is_some())
            && self.context_menu_opened_at.elapsed() < Duration::from_millis(200);
        let stagger_animating = (self.settings_open
            && self.settings_entered_at.elapsed() < Duration::from_millis(420))
            || (self.settings_subpage.is_some()
                && self.settings_subpage_entered_at.elapsed() < Duration::from_millis(420));
        let now = Instant::now();
        let hw_animating = self.volume_hud_until.is_some_and(|t| t > now)
            || self.hardware_power_press_until.is_some_and(|t| t > now)
            || self.hardware_vol_up_until.is_some_and(|t| t > now)
            || self.hardware_vol_down_until.is_some_and(|t| t > now);

        // Full native vsync refresh ONLY during active UI animations/interactions
        let in_anim = springs_active
            || hw_animating
            || self.theme_reveal.is_some()
            || drawer_animating
            || self.drawer_dragging
            || settings_animating
            || subpage_animating
            || stagger_animating
            || ctx_menu_animating
            || self.fm_marquee_start.is_some()
            || self.tab_switched_at.elapsed() < Duration::from_millis(280)
            || self.device_switched_at.elapsed() < Duration::from_millis(260)
            || !self.toasts.is_empty()
            || self.is_refreshing;

        if in_anim {
            ctx.request_repaint();
        } else if self.scrcpy.active_count() > 0 {
            ctx.request_repaint_after(Duration::from_millis(80));
        } else {
            ctx.request_repaint_after(Duration::from_millis(400));
        }

        let palette = ui::theme::apply_theme(ctx, self.config.theme);
        let desired_tb = if palette.is_dark {
            (true, 0x05, 0x0D, 0x20)
        } else if self.settings_open || self.active_tab != ActiveTab::Deck {
            (false, palette.canvas.r(), palette.canvas.g(), palette.canvas.b())
        } else {
            (false, 0xDC, 0xEB, 0xFF)
        };
        if !self.window_hidden
            && self.last_titlebar_style != Some(desired_tb)
            && system::sync_main_window_titlebar_theme(
                desired_tb.0,
                desired_tb.1,
                desired_tb.2,
                desired_tb.3,
            )
        {
            self.last_titlebar_style = Some(desired_tb);
        }
        ui::render_root(self, ctx, &palette);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_qr_pairing();
        self.scrcpy.stop_all();
        system::set_prevent_sleep(false);
        let _ = self.config.save();
    }
}

/// Exact CSS `cubic-bezier(0.22, 1.0, 0.36, 1.0)` spring-damped easing solver.
pub fn cubic_bezier_spring(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let (x1, y1, x2, y2) = (0.22_f32, 1.0_f32, 0.36_f32, 1.0_f32);
    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;
    let mut u = x;
    for _ in 0..6 {
        let xu = ((ax * u + bx) * u + cx) * u - x;
        let dx = (3.0 * ax * u + 2.0 * bx) * u + cx;
        if dx.abs() < 1e-6 {
            break;
        }
        u = (u - xu / dx).clamp(0.0, 1.0);
    }
    (((ay * u + by) * u + cy) * u).clamp(0.0, 1.0)
}

fn sanitize_local_filename(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let mut cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_control()
                || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    cleaned = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "file".to_string()
    } else {
        cleaned
    }
}

fn short_serial(serial: &str) -> &str {
    if serial.len() > 14 {
        &serial[..14]
    } else {
        serial
    }
}

fn round_rgba_corners(rgba: &mut [u8], width: usize, height: usize, radius: f32) {
    let r = radius.min(width as f32 * 0.5).min(height as f32 * 0.5);
    let r_ceil = r.ceil() as usize;
    for y in 0..r_ceil {
        for x in 0..r_ceil {
            let dx = r - (x as f32 + 0.5);
            let dy = r - (y as f32 + 0.5);
            if dx > 0.0 && dy > 0.0 {
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
                if cov < 1.0 {
                    for (px, py) in [
                        (x, y),
                        (width - 1 - x, y),
                        (x, height - 1 - y),
                        (width - 1 - x, height - 1 - y),
                    ] {
                        let idx = (py * width + px) * 4 + 3;
                        if idx < rgba.len() {
                            rgba[idx] = ((rgba[idx] as f32) * cov).round() as u8;
                        }
                    }
                }
            }
        }
    }
}
