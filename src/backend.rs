use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use image::{ImageBuffer, Rgba};
use qrcode::{Color as QrColor, QrCode};
use serde::{Deserialize, Serialize};

use crate::adb::{
    self, DeviceInfo, DeviceState, KeyAction, MdnsService, PhoneNotification, PreviewCapture,
    RemoteFileEntry,
};
use crate::config::{AppConfig, CloseAction, FileBookmark, LaunchMode, PerAppOverride, ThemeMode};
use crate::i18n::t;
use crate::paths;
use crate::scrcpy::{self, AndroidAppInfo, PreparedSession, ScrcpyEvent, ScrcpyManager};
use crate::system;
use crate::tray::{TrayCommand, TrayRuntimeSnapshot};

#[derive(Debug, Clone, Serialize)]
pub struct ActiveSessionDto {
    pub key: String,
    pub label: String,
    pub mode: LaunchMode,
    pub package: Option<String>,
    pub fps: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToastDto {
    pub level: String,
    pub title: String,
    pub status: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WirelessQrState {
    pub active: bool,
    pub service_name: String,
    pub password: String,
    pub payload: String,
    pub svg: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuntimeInfoDto {
    pub version: String,
    pub scrcpy_version: String,
    pub adb_version: String,
    pub monitor_max_fps: u32,
    pub config_dir: String,
    pub is_portable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileManagerDto {
    pub current_dir: String,
    pub entries: Vec<RemoteFileEntry>,
    pub loading: bool,
    pub error: Option<String>,
    pub busy_label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TransferProgressDto {
    pub kind: String,
    pub current_name: String,
    pub completed: usize,
    pub total: usize,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FullStateDto {
    pub config: AppConfig,
    pub devices: Vec<DeviceInfo>,
    pub selected_serial: Option<String>,
    pub active_sessions: Vec<ActiveSessionDto>,
    pub recording_active: bool,
    pub recording_file: Option<String>,
    pub detected_cameras: Vec<scrcpy::DetectedCamera>,
    pub device_apps: Vec<AndroidAppInfo>,
    pub apps_loading: bool,
    pub cached_icons: Vec<String>,
    pub preview_gen: u64,
    pub notifications: Vec<PhoneNotification>,
    pub fm: FileManagerDto,
    pub transfer: Option<TransferProgressDto>,
    pub mdns_services: Vec<MdnsService>,
    pub qr: WirelessQrState,
    pub runtime: RuntimeInfoDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiPushMessage {
    FullState { state: FullStateDto },
    Toast { toast: ToastDto },
    PreviewReady { preview_gen: u64 },
    IconReady { package: String },
    ShowClosePrompt,
    DropHover { active: bool },
}

#[derive(Debug, Clone)]
pub enum HostAction {
    DragWindow,
    MinimizeWindow,
    MinimizeToTray,
    ShowWindow,
    Quit,
    SetAlwaysOnTop(bool),
    SyncTitlebar { is_dark: bool, r: u8, g: u8, b: u8 },
}

enum BgEvent {
    Versions {
        scrcpy: String,
        adb: String,
    },
    Devices(Result<Vec<DeviceInfo>, String>),
    Apps {
        serial: String,
        res: Result<Vec<AndroidAppInfo>, String>,
    },
    IconDone {
        package: String,
        ok: bool,
    },
    Preview {
        serial: String,
        jpeg: Option<Vec<u8>>,
    },
    Notifications {
        serial: String,
        list: Vec<PhoneNotification>,
    },
    CamerasListed {
        serial: String,
        cameras: Vec<scrcpy::DetectedCamera>,
    },
    DirListed {
        dir: String,
        res: Result<Vec<RemoteFileEntry>, String>,
    },
    TransferProgress(Option<TransferProgressDto>),
    MdnsServices(Result<Vec<MdnsService>, String>),
    SessionSpawned {
        label: String,
        res: Result<PreparedSession, String>,
    },
    Scrcpy(ScrcpyEvent),
    TaskDone {
        level: &'static str,
        title: String,
        status: String,
        refresh_dir: Option<String>,
        refresh_devices: bool,
    },
    Busy(Option<String>),
    QrPaired {
        address: String,
        res: Result<String, String>,
    },
    DelayedRestartPhysicalAudio {
        serial: String,
    },
}

pub struct SharedMediaCache {
    pub preview_jpeg: Option<Vec<u8>>,
    pub icon_dir: PathBuf,
    pub thumb_dir: PathBuf,
}

pub struct ScrcpyBackend {
    pub config: AppConfig,
    pub devices: Vec<DeviceInfo>,
    pub selected_serial: Option<String>,
    pub scrcpy: ScrcpyManager,
    pub live_fps: HashMap<String, u32>,
    pub device_apps: HashMap<String, Vec<AndroidAppInfo>>,
    pub apps_loading: bool,
    pub requested_icons: HashSet<String>,
    pub icon_queue: std::collections::VecDeque<(String, String)>,
    pub icon_workers: usize,
    pub icon_failed_at: HashMap<String, Instant>,
    pub cached_icons: HashSet<String>,
    pub detected_cameras: Vec<scrcpy::DetectedCamera>,
    pub recording_file: Option<String>,
    pub notifications: Vec<PhoneNotification>,
    pub seen_notif_keys: HashSet<String>,
    pub preview_gen: u64,

    // File manager & transfer progress
    pub fm_current_dir: String,
    pub fm_entries: Vec<RemoteFileEntry>,
    pub fm_loading: bool,
    pub fm_error: Option<String>,
    pub busy_label: Option<String>,
    pub transfer: Option<TransferProgressDto>,
    pub transfer_cancel: Arc<std::sync::atomic::AtomicBool>,

    // Wireless & QR
    pub mdns_services: Vec<MdnsService>,
    pub qr: WirelessQrState,
    qr_last_scan: Instant,
    qr_pairing_inflight: bool,

    // Runtime metadata
    pub scrcpy_version: String,
    pub adb_version: String,
    pub monitor_max_fps: u32,

    // Polling timers
    last_device_poll: Instant,
    last_preview_poll: Instant,
    last_notif_poll: Instant,
    devices_poll_inflight: bool,
    preview_poll_inflight: bool,
    notif_poll_inflight: bool,
    auto_wifi_attempted: HashSet<String>,

    // Shared media cache for custom protocol handler
    pub media_cache: Arc<Mutex<SharedMediaCache>>,

    // Channels & pending UI pushes
    bg_tx: Sender<BgEvent>,
    bg_rx: Receiver<BgEvent>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
    pending_pushes: Vec<UiPushMessage>,
    pending_host_actions: Vec<HostAction>,
    dirty_state: bool,
    pub window_visible: bool,
}

impl ScrcpyBackend {
    pub fn new(on_wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let config = AppConfig::load();
        let (bg_tx, bg_rx) = mpsc::channel();
        let monitor_max_fps = system::detect_monitor_max_fps();
        system::register_uri_protocol();

        let icon_dir = paths::icon_cache_dir();
        let thumb_dir = paths::thumb_cache_dir();
        let mut cached_icons = HashSet::new();
        if let Ok(rd) = std::fs::read_dir(&icon_dir) {
            for ent in rd.flatten() {
                if let Some(stem) = ent.path().file_stem().and_then(|s| s.to_str()) {
                    if ent.path().extension().and_then(|s| s.to_str()) == Some("png") {
                        cached_icons.insert(stem.to_string());
                    }
                }
            }
        }

        let media_cache = Arc::new(Mutex::new(SharedMediaCache {
            preview_jpeg: None,
            icon_dir,
            thumb_dir,
        }));

        let mut backend = Self {
            config,
            devices: Vec::new(),
            selected_serial: None,
            scrcpy: ScrcpyManager::default(),
            live_fps: HashMap::new(),
            device_apps: HashMap::new(),
            apps_loading: false,
            requested_icons: HashSet::new(),
            icon_queue: std::collections::VecDeque::new(),
            icon_workers: 0,
            icon_failed_at: HashMap::new(),
            cached_icons,
            detected_cameras: Vec::new(),
            recording_file: None,
            notifications: Vec::new(),
            seen_notif_keys: HashSet::new(),
            preview_gen: 0,
            fm_current_dir: "/sdcard".to_string(),
            fm_entries: Vec::new(),
            fm_loading: false,
            fm_error: None,
            busy_label: None,
            transfer: None,
            transfer_cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            mdns_services: Vec::new(),
            qr: WirelessQrState {
                active: false,
                service_name: String::new(),
                password: String::new(),
                payload: String::new(),
                svg: String::new(),
                status: String::new(),
            },
            qr_last_scan: Instant::now() - Duration::from_secs(10),
            qr_pairing_inflight: false,
            scrcpy_version: "检测中...".to_string(),
            adb_version: "检测中...".to_string(),
            monitor_max_fps,
            last_device_poll: Instant::now() - Duration::from_secs(10),
            last_preview_poll: Instant::now() - Duration::from_secs(10),
            last_notif_poll: Instant::now() - Duration::from_secs(10),
            devices_poll_inflight: false,
            preview_poll_inflight: false,
            notif_poll_inflight: false,
            auto_wifi_attempted: HashSet::new(),
            media_cache,
            bg_tx,
            bg_rx,
            on_wake,
            pending_pushes: Vec::new(),
            pending_host_actions: Vec::new(),
            dirty_state: true,
            window_visible: true,
        };

        backend.probe_versions();
        backend.refresh_devices();
        // Auto-reconnect last saved wireless device silently in background when enabled
        if backend.config.auto_reconnect_wireless {
            if let Some(last) = backend.config.wireless_history.first().cloned() {
                let adb_path = backend.config.resolved_adb_path();
                let tx = backend.bg_tx.clone();
                let wake = Arc::clone(&backend.on_wake);
                std::thread::spawn(move || {
                    if adb::connect_wireless(&adb_path, &last.address).is_ok() {
                        let _ = tx.send(BgEvent::TaskDone {
                            level: "success",
                            title: "已自动重连无线设备".to_string(),
                            status: format!("{} ({})", last.label, last.address),
                            refresh_dir: None,
                            refresh_devices: true,
                        });
                        (wake)();
                    }
                });
            }
        }
        backend.emit_titlebar_theme();
        backend
    }

    pub fn media_cache(&self) -> Arc<Mutex<SharedMediaCache>> {
        Arc::clone(&self.media_cache)
    }

    fn send_bg(&self, ev: BgEvent) {
        let _ = self.bg_tx.send(ev);
        (self.on_wake)();
    }

    fn probe_versions(&self) {
        let tx = self.bg_tx.clone();
        let wake = Arc::clone(&self.on_wake);
        let scrcpy_path = self.config.resolved_scrcpy_path();
        let adb_path = self.config.resolved_adb_path();
        std::thread::spawn(move || {
            let sv = scrcpy::check_version(&scrcpy_path).unwrap_or_else(|e| e);
            let av = adb::check_version(&adb_path).unwrap_or_else(|e| e);
            let _ = tx.send(BgEvent::Versions { scrcpy: sv, adb: av });
            (wake)();
        });
    }

    pub fn selected_device(&self) -> Option<&DeviceInfo> {
        self.selected_serial
            .as_deref()
            .and_then(|s| self.devices.iter().find(|d| d.serial == s))
    }

    pub fn device_display_name(&self, dev: &DeviceInfo) -> String {
        let alias = self.config.device_aliases.get(&dev.serial).map(|s| s.as_str());
        dev.display_name(alias)
    }

    pub fn tray_snapshot(&self) -> (String, TrayRuntimeSnapshot) {
        let label = self
            .selected_device()
            .map(|d| self.device_display_name(d))
            .unwrap_or_else(|| t(self.config.language, "未连接设备", "No Device").to_string());
        let snap = TrayRuntimeSnapshot {
            serial: self.selected_serial.clone(),
            device_name: label.clone(),
            scrcpy_path: self.config.resolved_scrcpy_path(),
            adb_path: self.config.resolved_adb_path(),
            config: self.config.clone(),
        };
        (label, snap)
    }

    pub fn handle_tray_command(&mut self, cmd: TrayCommand) {
        match cmd {
            TrayCommand::ShowWindow => {
                self.pending_host_actions.push(HostAction::ShowWindow);
            }
            TrayCommand::OpenPhysicalMirror => {
                if let Some(serial) = self.selected_serial.clone() {
                    self.start_session(&serial, LaunchMode::Physical, None, false);
                }
            }
            TrayCommand::OpenVdApp { package, name } => {
                if let Some(serial) = self.selected_serial.clone() {
                    self.start_session(
                        &serial,
                        LaunchMode::VirtualDisplay,
                        Some((package, name)),
                        false,
                    );
                }
            }
            TrayCommand::WakeUp => self.send_key_to_selected(KeyAction::WakeUp),
            TrayCommand::Sleep => self.send_key_to_selected(KeyAction::Sleep),
            TrayCommand::Quit => {
                self.stop_all_sessions();
                self.pending_host_actions.push(HostAction::Quit);
            }
        }
    }

    pub fn request_close_window(&mut self) {
        match self.config.close_action {
            CloseAction::MinimizeToTray => {
                self.pending_host_actions.push(HostAction::MinimizeToTray);
            }
            CloseAction::Quit => {
                self.stop_all_sessions();
                self.pending_host_actions.push(HostAction::Quit);
            }
            CloseAction::Ask => {
                self.pending_pushes.push(UiPushMessage::ShowClosePrompt);
            }
        }
    }

    pub fn handle_os_drop_hover(&mut self, active: bool) {
        self.pending_pushes.push(UiPushMessage::DropHover { active });
    }

    pub fn handle_os_drop_files(&mut self, paths_in: Vec<PathBuf>, target_dir: Option<String>) {
        self.pending_pushes
            .push(UiPushMessage::DropHover { active: false });
        if paths_in.is_empty() {
            return;
        }
        let Some(serial) = self.selected_serial.clone() else {
            self.push_toast("error", "未连接设备", "请先连接手机", "#FF453A");
            return;
        };
        let remote_dir = target_dir
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| self.fm_current_dir.clone());
        self.upload_local_paths(serial, paths_in, remote_dir);
    }

    pub fn tick(&mut self) -> (Vec<UiPushMessage>, Vec<HostAction>) {
        // 1. Drain background events
        while let Ok(ev) = self.bg_rx.try_recv() {
            self.process_bg_event(ev);
        }

        // 2. Reap exited scrcpy sessions
        let exited = self.scrcpy.poll_exited();
        if !exited.is_empty() {
            for ex in exited {
                if !self.scrcpy.is_any_running_for(&ex.serial) {
                    self.live_fps.remove(&ex.serial);
                }
            }
            let any_running = self.scrcpy.active_count() > 0;
            system::set_prevent_sleep(any_running && self.config.mirror.prevent_pc_sleep);
            self.dirty_state = true;
        }

        // 3. Periodic polling (Devices every 2.8s, Preview every 1.6s, Notifications every 4.5s, QR mDNS every 1.2s)
        let now = Instant::now();
        if !self.devices_poll_inflight
            && now.duration_since(self.last_device_poll) >= Duration::from_millis(2800)
        {
            self.refresh_devices();
        }
        if self.window_visible
            && self.config.live_preview_enabled
            && !self.preview_poll_inflight
            && now.duration_since(self.last_preview_poll) >= Duration::from_millis(1800)
        {
            if let Some(dev) = self.selected_device() {
                if dev.state == DeviceState::Online {
                    self.capture_preview(dev.serial.clone());
                }
            }
        }
        if self.config.notifications_enabled
            && !self.notif_poll_inflight
            && now.duration_since(self.last_notif_poll) >= Duration::from_millis(4500)
        {
            if let Some(dev) = self.selected_device() {
                if dev.state == DeviceState::Online {
                    self.poll_notifications(dev.serial.clone());
                }
            }
        }
        if self.qr.active
            && !self.qr_pairing_inflight
            && now.duration_since(self.qr_last_scan) >= Duration::from_millis(1200)
        {
            self.poll_qr_mdns_pair();
        }

        if self.dirty_state {
            self.dirty_state = false;
            let state = self.build_full_state();
            self.pending_pushes
                .push(UiPushMessage::FullState { state });
        }

        let pushes = std::mem::take(&mut self.pending_pushes);
        let host_actions = std::mem::take(&mut self.pending_host_actions);
        (pushes, host_actions)
    }

    fn process_bg_event(&mut self, ev: BgEvent) {
        match ev {
            BgEvent::Versions { scrcpy, adb } => {
                self.scrcpy_version = scrcpy;
                self.adb_version = adb;
                self.dirty_state = true;
            }
            BgEvent::Devices(res) => {
                self.devices_poll_inflight = false;
                match res {
                    Ok(list) => {
                        let prev_selected = self.selected_serial.clone();
                        self.devices = list;
                        // Keep selected if still present; else pick first Online device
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
                        if self.selected_serial != prev_selected {
                            if let Some(s) = self.selected_serial.clone() {
                                self.on_device_selected(&s);
                            }
                        } else if let Some(s) = self.selected_serial.clone() {
                            // Ensure apps loaded for online device
                            let online = self
                                .selected_device()
                                .is_some_and(|d| d.state == DeviceState::Online);
                            if online && !self.device_apps.contains_key(&s) && !self.apps_loading {
                                self.load_device_apps(s.clone());
                            }
                            if online && self.fm_entries.is_empty() && !self.fm_loading {
                                let d = self.fm_current_dir.clone();
                                self.load_remote_dir(&d);
                            }
                        }

                        // Optional USB -> Wi-Fi auto handoff once per USB serial
                        if self.config.auto_wifi_on_usb {
                            let usb_serials: Vec<String> = self
                                .devices
                                .iter()
                                .filter(|d| {
                                    d.state == DeviceState::Online
                                        && d.connection == adb::ConnectionKind::Usb
                                        && !self.auto_wifi_attempted.contains(&d.serial)
                                })
                                .map(|d| d.serial.clone())
                                .collect();
                            for s in usb_serials {
                                self.auto_wifi_attempted.insert(s);
                            }
                        }
                        self.dirty_state = true;
                    }
                    Err(_) => {}
                }
            }
            BgEvent::Apps { serial, res } => {
                self.apps_loading = false;
                if let Ok(apps) = res {
                    // Queue icon extraction for pinned apps and first 28 user apps
                    let mut to_extract: Vec<String> = self
                        .config
                        .pinned_tray_apps
                        .iter()
                        .map(|p| p.package.clone())
                        .collect();
                    for a in apps.iter().filter(|a| !a.is_system).take(28) {
                        if !to_extract.contains(&a.package) {
                            to_extract.push(a.package.clone());
                        }
                    }
                    self.device_apps.insert(serial.clone(), apps);
                    for pkg in to_extract {
                        self.ensure_icon_extracted(&serial, &pkg);
                    }
                    self.dirty_state = true;
                }
            }
            BgEvent::IconDone { package, ok } => {
                self.icon_workers = self.icon_workers.saturating_sub(1);
                if ok {
                    self.icon_failed_at.remove(&package);
                    self.cached_icons.insert(package.clone());
                    self.pending_pushes
                        .push(UiPushMessage::IconReady { package });
                } else {
                    self.requested_icons.remove(&package);
                    self.icon_failed_at.insert(package, Instant::now());
                }
                self.pump_icon_queue();
            }
            BgEvent::CamerasListed { serial, cameras } => {
                if self.selected_serial.as_deref() == Some(serial.as_str()) {
                    self.detected_cameras = cameras;
                    self.dirty_state = true;
                }
            }
            BgEvent::TransferProgress(prog) => {
                self.transfer = prog;
                self.dirty_state = true;
            }
            BgEvent::Preview { serial, jpeg } => {
                self.preview_poll_inflight = false;
                if self.selected_serial.as_deref() == Some(serial.as_str()) {
                    if let Some(bytes) = jpeg {
                        if let Ok(mut g) = self.media_cache.lock() {
                            g.preview_jpeg = Some(bytes);
                        }
                        self.preview_gen = self.preview_gen.wrapping_add(1);
                        self.pending_pushes.push(UiPushMessage::PreviewReady {
                            preview_gen: self.preview_gen,
                        });
                    }
                }
            }
            BgEvent::Notifications { serial, list } => {
                self.notif_poll_inflight = false;
                if self.selected_serial.as_deref() == Some(serial.as_str()) {
                    let is_initial = self.seen_notif_keys.is_empty();
                    for n in &list {
                        if self.seen_notif_keys.insert(n.key.clone()) && !is_initial {
                            let app_name = self
                                .device_apps
                                .get(&serial)
                                .and_then(|apps| apps.iter().find(|a| a.package == n.package))
                                .map(|a| a.name.clone())
                                .unwrap_or_else(|| n.package.clone());
                            system::show_clickable_windows_notification(
                                &app_name,
                                &n.title,
                                &n.text,
                                &serial,
                                &n.package,
                            );
                        }
                    }
                    self.notifications = list;
                    self.dirty_state = true;
                }
            }
            BgEvent::DirListed { dir, res } => {
                self.fm_loading = false;
                if dir == self.fm_current_dir {
                    match res {
                        Ok(entries) => {
                            self.fm_entries = entries;
                            self.fm_error = None;
                        }
                        Err(err) => {
                            self.fm_error = Some(err);
                        }
                    }
                    self.dirty_state = true;
                }
            }
            BgEvent::MdnsServices(res) => {
                self.qr_pairing_inflight = false;
                match res {
                    Ok(svcs) => {
                        self.mdns_services = svcs;
                        self.dirty_state = true;
                    }
                    Err(err) => {
                        if !err.trim().is_empty() && self.qr.active {
                            self.qr.status = err;
                            self.dirty_state = true;
                        }
                    }
                }
            }
            BgEvent::SessionSpawned { label, res, .. } => {
                match res {
                    Ok(prepared) => {
                        self.scrcpy
                            .insert_session(prepared.session_key, prepared.session);
                        system::set_prevent_sleep(self.config.mirror.prevent_pc_sleep);
                        self.push_toast("success", "已启动投屏", &label, "#30D158");
                    }
                    Err(e) => {
                        self.push_toast("error", "启动失败", &e, "#FF453A");
                    }
                }
                self.dirty_state = true;
            }
            BgEvent::Scrcpy(sev) => match sev {
                ScrcpyEvent::LiveFps { serial, fps } => {
                    if self.live_fps.get(&serial).copied() != Some(fps) {
                        self.live_fps.insert(serial, fps);
                        self.dirty_state = true;
                    }
                }
                ScrcpyEvent::LogLine { .. } => {}
            },
            BgEvent::Busy(lbl) => {
                self.busy_label = lbl;
                self.dirty_state = true;
            }
            BgEvent::TaskDone {
                level,
                title,
                status,
                refresh_dir,
                refresh_devices,
            } => {
                self.busy_label = None;
                let col = match level {
                    "success" => "#30D158",
                    "error" => "#FF453A",
                    "warn" => "#FF9F0A",
                    _ => "#0A84FF",
                };
                self.push_toast(level, &title, &status, col);
                if let Some(d) = refresh_dir {
                    self.load_remote_dir(&d);
                }
                if refresh_devices {
                    self.refresh_devices();
                }
                self.dirty_state = true;
            }
            BgEvent::QrPaired { address, res } => {
                self.qr_pairing_inflight = false;
                match res {
                    Ok(_) => {
                        self.qr.active = false;
                        self.qr.status = format!("配对成功：{}", address);
                        self.config
                            .record_wireless_history(&address, "QR 无线设备");
                        let _ = self.config.save();
                        self.push_toast("success", "扫码配对成功", &address, "#30D158");
                        self.refresh_devices();
                    }
                    Err(e) => {
                        self.qr.status = format!("配对重试中：{}", e);
                    }
                }
                self.dirty_state = true;
            }
            BgEvent::DelayedRestartPhysicalAudio { serial } => {
                if self.selected_serial.as_deref() == Some(serial.as_str()) {
                    self.start_session(&serial, LaunchMode::Physical, None, false);
                    self.push_toast("success", "已重启主屏音频流", "新音频配置已立即生效", "#30D158");
                }
            }
        }
    }

    fn on_device_selected(&mut self, serial: &str) {
        self.fm_current_dir = "/sdcard".to_string();
        self.fm_entries.clear();
        self.notifications.clear();
        self.seen_notif_keys.clear();
        if let Ok(mut g) = self.media_cache.lock() {
            g.preview_jpeg = None;
        }
        let online = self
            .devices
            .iter()
            .any(|d| d.serial == serial && d.state == DeviceState::Online);
        if online {
            self.load_device_apps(serial.to_string());
            self.load_remote_dir("/sdcard");
            self.probe_cameras(serial.to_string());
            if self.config.live_preview_enabled {
                self.capture_preview(serial.to_string());
            }
        }
    }

    pub fn push_toast(&mut self, level: &str, title: &str, status: &str, color: &str) {
        self.pending_pushes.push(UiPushMessage::Toast {
            toast: ToastDto {
                level: level.to_string(),
                title: title.to_string(),
                status: status.to_string(),
                color: color.to_string(),
            },
        });
    }

    pub fn emit_titlebar_theme(&mut self) {
        let is_dark = self.config.theme == ThemeMode::Dark;
        // Match iOS 26 Liquid Glass deep aurora / black status header seamlessly
        let (r, g, b) = if is_dark {
            (0x0B, 0x0D, 0x16)
        } else {
            (0x0B, 0x19, 0x36)
        };
        self.pending_host_actions
            .push(HostAction::SyncTitlebar { is_dark, r, g, b });
    }

    pub fn build_full_state(&self) -> FullStateDto {
        let serial = self.selected_serial.clone().unwrap_or_default();
        let active_sessions = if serial.is_empty() {
            Vec::new()
        } else {
            self.scrcpy
                .active_sessions_for(&serial)
                .into_iter()
                .map(|(key, label, mode, package)| ActiveSessionDto {
                    key,
                    label,
                    mode,
                    package,
                    fps: self.live_fps.get(&serial).copied(),
                })
                .collect()
        };
        let apps = self
            .device_apps
            .get(&serial)
            .cloned()
            .unwrap_or_default();
        let mut cached_icons: Vec<String> = self.cached_icons.iter().cloned().collect();
        cached_icons.sort();

        let recording_key = format!("{}::record", serial);
        let recording_active = !serial.is_empty() && self.scrcpy.has_session_key(&recording_key);

        FullStateDto {
            config: self.config.clone(),
            devices: self.devices.clone(),
            selected_serial: self.selected_serial.clone(),
            active_sessions,
            recording_active,
            recording_file: self.recording_file.clone(),
            detected_cameras: self.detected_cameras.clone(),
            device_apps: apps,
            apps_loading: self.apps_loading,
            cached_icons,
            preview_gen: self.preview_gen,
            notifications: self.notifications.clone(),
            fm: FileManagerDto {
                current_dir: self.fm_current_dir.clone(),
                entries: self.fm_entries.clone(),
                loading: self.fm_loading,
                error: self.fm_error.clone(),
                busy_label: self.busy_label.clone(),
            },
            transfer: self.transfer.clone(),
            mdns_services: self.mdns_services.clone(),
            qr: self.qr.clone(),
            runtime: RuntimeInfoDto {
                version: format!("v{}", env!("CARGO_PKG_VERSION")),
                scrcpy_version: self.scrcpy_version.clone(),
                adb_version: self.adb_version.clone(),
                monitor_max_fps: self.monitor_max_fps,
                config_dir: paths::config_file_path()
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default(),
                is_portable: paths::is_portable_mode(),
            },
        }
    }

    // =========================================================================
    // Core Operations
    // =========================================================================

    pub fn refresh_devices(&mut self) {
        if self.devices_poll_inflight {
            return;
        }
        self.devices_poll_inflight = true;
        self.last_device_poll = Instant::now();
        let adb_path = self.config.resolved_adb_path();
        let tx = self.bg_tx.clone();
        let wake = Arc::clone(&self.on_wake);
        std::thread::spawn(move || {
            let res = adb::list_devices(&adb_path);
            let _ = tx.send(BgEvent::Devices(res));
            (wake)();
        });
    }

    fn load_device_apps(&mut self, serial: String) {
        self.apps_loading = true;
        let scrcpy_path = self.config.resolved_scrcpy_path();
        let adb_path = self.config.resolved_adb_path();
        let tx = self.bg_tx.clone();
        let wake = Arc::clone(&self.on_wake);
        std::thread::spawn(move || {
            let res = scrcpy::list_device_apps(&scrcpy_path, &adb_path, &serial);
            let _ = tx.send(BgEvent::Apps { serial, res });
            (wake)();
        });
    }

    pub fn ensure_icon_extracted(&mut self, serial: &str, package: &str) {
        if self.cached_icons.contains(package) || self.requested_icons.contains(package) {
            return;
        }
        if let Some(failed_at) = self.icon_failed_at.get(package) {
            if failed_at.elapsed() < Duration::from_secs(30) {
                return;
            }
        }
        self.requested_icons.insert(package.to_string());
        self.icon_queue
            .push_back((serial.to_string(), package.to_string()));
        self.pump_icon_queue();
    }

    fn pump_icon_queue(&mut self) {
        const MAX_ICON_WORKERS: usize = 2;
        while self.icon_workers < MAX_ICON_WORKERS {
            let Some((serial_owned, pkg_owned)) = self.icon_queue.pop_front() else {
                break;
            };
            self.icon_workers += 1;
            let adb_path = self.config.resolved_adb_path();
            let icon_dir = paths::icon_cache_dir();
            let tx = self.bg_tx.clone();
            let wake = Arc::clone(&self.on_wake);
            std::thread::spawn(move || {
                let ok = adb::extract_and_cache_app_icon(
                    &adb_path,
                    &serial_owned,
                    &pkg_owned,
                    &icon_dir,
                )
                .is_ok();
                let _ = tx.send(BgEvent::IconDone {
                    package: pkg_owned,
                    ok,
                });
                (wake)();
            });
        }
    }

    pub fn probe_cameras(&mut self, serial: String) {
        let scrcpy_path = self.config.resolved_scrcpy_path();
        let adb_path = self.config.resolved_adb_path();
        let tx = self.bg_tx.clone();
        let wake = Arc::clone(&self.on_wake);
        std::thread::spawn(move || {
            if let Ok(cameras) = scrcpy::list_cameras(&scrcpy_path, &adb_path, &serial) {
                let _ = tx.send(BgEvent::CamerasListed { serial, cameras });
                (wake)();
            }
        });
    }

    fn capture_preview(&mut self, serial: String) {
        self.preview_poll_inflight = true;
        self.last_preview_poll = Instant::now();
        let adb_path = self.config.resolved_adb_path();
        let tx = self.bg_tx.clone();
        let wake = Arc::clone(&self.on_wake);
        std::thread::spawn(move || {
            let jpeg = match adb::capture_preview_rgba(&adb_path, &serial) {
                Ok(PreviewCapture::Frame {
                    width,
                    height,
                    rgba,
                }) => encode_rgba_to_jpeg(width as u32, height as u32, rgba),
                _ => None,
            };
            let _ = tx.send(BgEvent::Preview { serial, jpeg });
            (wake)();
        });
    }

    fn poll_notifications(&mut self, serial: String) {
        self.notif_poll_inflight = true;
        self.last_notif_poll = Instant::now();
        let adb_path = self.config.resolved_adb_path();
        let tx = self.bg_tx.clone();
        let wake = Arc::clone(&self.on_wake);
        std::thread::spawn(move || {
            let list = adb::fetch_active_notifications(&adb_path, &serial).unwrap_or_default();
            let _ = tx.send(BgEvent::Notifications { serial, list });
            (wake)();
        });
    }

    pub fn start_session(
        &mut self,
        serial: &str,
        mode: LaunchMode,
        app_target: Option<(String, String)>,
        record: bool,
    ) {
        let check_key = if record {
            format!("{}::record", serial)
        } else {
            let app_ref = app_target
                .as_ref()
                .map(|(p, n)| (p.as_str(), n.as_str()));
            ScrcpyManager::compute_session_key(serial, mode, app_ref)
        };
        if self.scrcpy.has_session_key(&check_key) {
            self.scrcpy.focus_session_by_key(&check_key);
            self.push_toast("info", "窗口已置顶", "已聚焦正在运行的投屏窗口", "#0A84FF");
            return;
        }

        let dev_name = self
            .devices
            .iter()
            .find(|d| d.serial == serial)
            .map(|d| self.device_display_name(d))
            .unwrap_or_else(|| serial.to_string());

        let record_path_owned = if record {
            let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
            let p = self
                .config
                .resolved_capture_dir()
                .join(format!("ScrcpyRec_{}.mp4", ts));
            self.recording_file = Some(p.to_string_lossy().to_string());
            Some(p)
        } else {
            None
        };

        let (label, pkg_opt) = if record {
            (format!("{} · 屏幕录制", dev_name), None)
        } else {
            match &app_target {
                Some((pkg, name)) => {
                    self.config.record_recent_app(pkg, name);
                    let _ = self.config.save();
                    (name.clone(), Some(pkg.clone()))
                }
                None => {
                    let lbl = match mode {
                        LaunchMode::Physical => format!("{} · 实体主屏", dev_name),
                        LaunchMode::VirtualDisplay => format!("{} · 虚拟桌面", dev_name),
                        LaunchMode::Camera => format!("{} · 摄像头", dev_name),
                    };
                    (lbl, None)
                }
            }
        };

        let app_override = pkg_opt
            .as_deref()
            .and_then(|pk| self.config.app_overrides.get(pk))
            .cloned();
        let scrcpy_path = self.config.resolved_scrcpy_path();
        let adb_path = self.config.resolved_adb_path();
        let mirror = self.config.mirror.clone();
        let vd = self.config.virtual_display.clone();
        let camera = self.config.camera.clone();
        let lang = self.config.language;
        let has_existing_audio = self.scrcpy.has_audio_session_for(serial);
        let serial_owned = serial.to_string();
        let tx = self.bg_tx.clone();
        let wake = Arc::clone(&self.on_wake);

        let (sc_tx, sc_rx) = mpsc::channel();
        {
            let fwd_tx = tx.clone();
            let fwd_wake = Arc::clone(&wake);
            std::thread::spawn(move || {
                while let Ok(ev) = sc_rx.recv() {
                    let _ = fwd_tx.send(BgEvent::Scrcpy(ev));
                    (fwd_wake)();
                }
            });
        }

        std::thread::spawn(move || {
            let app_ref = app_target
                .as_ref()
                .map(|(p, n)| (p.as_str(), n.as_str()));
            let res = scrcpy::spawn_session_blocking_with_lang(
                &scrcpy_path,
                &adb_path,
                &serial_owned,
                &dev_name,
                mode,
                &mirror,
                &vd,
                &camera,
                app_override.as_ref(),
                app_ref,
                has_existing_audio,
                record_path_owned.as_deref(),
                sc_tx,
                lang,
            );
            let _ = tx.send(BgEvent::SessionSpawned { label, res });
            (wake)();
        });
    }

    pub fn stop_session_by_key(&mut self, key: &str) {
        let is_record = key.ends_with("::record");
        if let Some((sess, pause_media)) = self.scrcpy.take_session_by_key(key) {
            let serial = sess.serial.clone();
            if !self.scrcpy.is_any_running_for(&serial) {
                self.live_fps.remove(&serial);
            }
            let adb_path = self.config.resolved_adb_path();
            let silence_vd = self.config.virtual_display.silence_on_vd_close;
            std::thread::spawn(move || {
                scrcpy::close_sessions_blocking(
                    &adb_path,
                    &serial,
                    vec![sess],
                    pause_media,
                    silence_vd,
                );
            });
            let any_running = self.scrcpy.active_count() > 0;
            system::set_prevent_sleep(any_running && self.config.mirror.prevent_pc_sleep);
            if is_record {
                let saved = self.recording_file.clone().unwrap_or_else(|| {
                    self.config
                        .resolved_capture_dir()
                        .to_string_lossy()
                        .to_string()
                });
                self.push_toast("success", "屏幕录制已保存", &saved, "#30D158");
            } else {
                self.push_toast("info", "已关闭投屏窗口", "连接已安全断开", "#0A84FF");
            }
            self.dirty_state = true;
        }
    }

    pub fn stop_mode_sessions(&mut self, mode: LaunchMode) {
        let Some(serial) = self.selected_serial.clone() else {
            return;
        };
        let (taken, pause_media) = self.scrcpy.take_sessions_for_mode(&serial, mode);
        if !taken.is_empty() {
            if !self.scrcpy.is_any_running_for(&serial) {
                self.live_fps.remove(&serial);
            }
            let adb_path = self.config.resolved_adb_path();
            let silence_vd = self.config.virtual_display.silence_on_vd_close;
            std::thread::spawn(move || {
                scrcpy::close_sessions_blocking(&adb_path, &serial, taken, pause_media, silence_vd);
            });
            let any_running = self.scrcpy.active_count() > 0;
            system::set_prevent_sleep(any_running && self.config.mirror.prevent_pc_sleep);
            let title = match mode {
                LaunchMode::Physical => "已停止实体主屏投屏",
                LaunchMode::VirtualDisplay => "已关闭全部虚拟屏",
                LaunchMode::Camera => "已停止摄像头采集",
            };
            self.push_toast("info", title, "其它独立会话不受影响", "#0A84FF");
            self.dirty_state = true;
        }
    }

    pub fn stop_all_sessions(&mut self) {
        let serials: Vec<String> = self
            .devices
            .iter()
            .map(|d| d.serial.clone())
            .chain(self.selected_serial.clone())
            .collect();
        let adb_path = self.config.resolved_adb_path();
        let silence_vd = self.config.virtual_display.silence_on_vd_close;
        let mut closed_any = false;
        for s in serials {
            let (taken, pause_media) = self.scrcpy.take_sessions_for(&s);
            if !taken.is_empty() {
                closed_any = true;
                let ap = adb_path.clone();
                std::thread::spawn(move || {
                    scrcpy::close_sessions_blocking(&ap, &s, taken, pause_media, silence_vd);
                });
            }
        }
        self.scrcpy.stop_all();
        self.live_fps.clear();
        system::set_prevent_sleep(false);
        if closed_any {
            self.push_toast("info", "已停止全部投屏", "所有会话已关闭", "#0A84FF");
        }
        self.dirty_state = true;
    }

    pub fn shutdown_all(&mut self) {
        self.scrcpy.stop_all();
        self.live_fps.clear();
        system::set_prevent_sleep(false);
    }

    fn send_key_to_selected(&mut self, action: KeyAction) {
        let Some(serial) = self.selected_serial.clone() else {
            return;
        };
        let adb_path = self.config.resolved_adb_path();
        std::thread::spawn(move || {
            let _ = adb::send_key_action(&adb_path, &serial, action);
        });
    }

    pub fn load_remote_dir(&mut self, dir: &str) {
        let norm = adb::normalize_remote_path(dir);
        self.fm_current_dir = norm.clone();
        self.fm_error = None;
        let Some(serial) = self.selected_serial.clone() else {
            self.fm_entries.clear();
            self.fm_loading = false;
            self.dirty_state = true;
            return;
        };
        self.fm_loading = true;
        self.dirty_state = true;
        let adb_path = self.config.resolved_adb_path();
        let tx = self.bg_tx.clone();
        let wake = Arc::clone(&self.on_wake);
        std::thread::spawn(move || {
            let res = adb::list_remote_dir(&adb_path, &serial, &norm);
            let _ = tx.send(BgEvent::DirListed { dir: norm, res });
            (wake)();
        });
    }

    fn upload_local_paths(&mut self, serial: String, local_paths: Vec<PathBuf>, remote_dir: String) {
        let adb_path = self.config.resolved_adb_path();
        let tx = self.bg_tx.clone();
        let wake = Arc::clone(&self.on_wake);
        self.transfer_cancel
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let cancel = Arc::clone(&self.transfer_cancel);
        std::thread::spawn(move || {
            let total = local_paths.len();
            let mut ok_count = 0usize;
            let mut last_err = String::new();
            for (idx, lp) in local_paths.iter().enumerate() {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = tx.send(BgEvent::TransferProgress(None));
                    (wake)();
                    return;
                }
                let fname = lp
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "file".to_string());
                let is_apk = fname.to_ascii_lowercase().ends_with(".apk");
                let label = format!(
                    "{} ({}/{}) {}",
                    if is_apk { "正在安装 APK" } else { "正在上传" },
                    idx + 1,
                    total,
                    fname
                );
                let _ = tx.send(BgEvent::Busy(Some(label.clone())));
                let _ = tx.send(BgEvent::TransferProgress(Some(TransferProgressDto {
                    kind: if is_apk { "install" } else { "upload" }.to_string(),
                    current_name: fname.clone(),
                    completed: idx,
                    total,
                    status: label,
                })));
                (wake)();
                let res = if is_apk {
                    adb::install_apk(&adb_path, &serial, lp)
                } else {
                    adb::push_file(&adb_path, &serial, lp, &remote_dir)
                };
                match res {
                    Ok(_) => ok_count += 1,
                    Err(e) => last_err = e,
                }
            }
            let _ = tx.send(BgEvent::TransferProgress(None));
            if ok_count == total {
                let _ = tx.send(BgEvent::TaskDone {
                    level: "success",
                    title: "传输完成".to_string(),
                    status: format!("已完成 {} 项", ok_count),
                    refresh_dir: Some(remote_dir),
                    refresh_devices: false,
                });
            } else {
                let _ = tx.send(BgEvent::TaskDone {
                    level: "error",
                    title: "部分传输失败".to_string(),
                    status: last_err,
                    refresh_dir: Some(remote_dir),
                    refresh_devices: false,
                });
            }
            (wake)();
        });
    }

    fn start_qr_pairing(&mut self) {
        let now_nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(123456789);
        let svc = format!("studio-{:06}", (now_nanos % 999_999) as u64);
        let pass = format!("{:06}", ((now_nanos / 7919) % 900_000 + 100_000) as u64);
        let payload = format!("WIFI:T:ADB;S:{};P:{};;", svc, pass);
        let svg = render_qr_svg(&payload);
        self.qr = WirelessQrState {
            active: true,
            service_name: svc,
            password: pass,
            payload,
            svg,
            status: "请在手机「无线调试 → 使用二维码配对设备」扫描".to_string(),
        };
        self.qr_last_scan = Instant::now() - Duration::from_secs(5);
        self.dirty_state = true;
    }

    fn poll_qr_mdns_pair(&mut self) {
        self.qr_last_scan = Instant::now();
        self.qr_pairing_inflight = true;
        let adb_path = self.config.resolved_adb_path();
        let target_svc = self.qr.service_name.clone();
        let password = self.qr.password.clone();
        let tx = self.bg_tx.clone();
        let wake = Arc::clone(&self.on_wake);
        std::thread::spawn(move || {
            match adb::mdns_discover_services(&adb_path) {
                Ok(svcs) => {
                    let _ = tx.send(BgEvent::MdnsServices(Ok(svcs.clone())));
                    if let Some(found) = svcs.iter().find(|s| {
                        s.service_type.contains("adb-tls-pairing")
                            && (s.instance == target_svc || s.instance.contains(&target_svc))
                    }) {
                        let addr = found.address.clone();
                        let res = adb::pair_wireless(&adb_path, &addr, &password);
                        if res.is_ok() {
                            if let Ok(svcs2) = adb::mdns_discover_services(&adb_path) {
                                if let Some(conn) = svcs2
                                    .iter()
                                    .find(|s| s.service_type.contains("adb-tls-connect"))
                                {
                                    let _ = adb::connect_wireless(&adb_path, &conn.address);
                                }
                            }
                        }
                        let _ = tx.send(BgEvent::QrPaired { address: addr, res });
                        (wake)();
                        return;
                    }
                }
                Err(e) => {
                    let hint = format!(
                        "mDNS 发现受限：{}（请确认同局域网且 Windows 防火墙已放行 adb.exe）",
                        e
                    );
                    let _ = tx.send(BgEvent::MdnsServices(Err(hint)));
                    (wake)();
                    return;
                }
            }
            let _ = tx.send(BgEvent::MdnsServices(Err(String::new())));
            (wake)();
        });
    }

    // =========================================================================
    // JSON IPC Dispatcher
    // =========================================================================

    pub fn handle_ipc_json(&mut self, raw: &str) {
        let Ok(cmd) = serde_json::from_str::<IpcCommand>(raw) else {
            return;
        };
        match cmd {
            IpcCommand::Init => {
                self.dirty_state = true;
            }
            IpcCommand::SaveConfig { config } => {
                let mut next = config;
                next.mirror.network_buffer_ms = next.mirror.network_buffer_ms.clamp(100, 1000);
                next.mirror.video_bit_rate_mbps = next.mirror.video_bit_rate_mbps.clamp(2, 64);
                next.mirror.audio_bit_rate_kbps = next.mirror.audio_bit_rate_kbps.clamp(32, 512);
                next.mirror.video_buffer_ms = next.mirror.video_buffer_ms.clamp(0, 1000);
                next.mirror.audio_buffer_ms = next.mirror.audio_buffer_ms.clamp(0, 500);
                next.mirror.max_fps = next.mirror.max_fps.min(240);
                next.camera.bit_rate_mbps = next.camera.bit_rate_mbps.clamp(2, 64);
                next.camera.fps = next.camera.fps.clamp(15, 120);
                if next.virtual_display.default_width > 0 {
                    next.virtual_display.default_width = next.virtual_display.default_width.clamp(240, 4096);
                }
                if next.virtual_display.default_height > 0 {
                    next.virtual_display.default_height = next.virtual_display.default_height.clamp(240, 4096);
                }
                if next.virtual_display.default_dpi > 0 {
                    next.virtual_display.default_dpi = next.virtual_display.default_dpi.clamp(80, 640);
                }
                let theme_changed = next.theme != self.config.theme;
                let aot_changed = next.window_always_on_top != self.config.window_always_on_top;
                let sleep_changed =
                    next.mirror.prevent_pc_sleep != self.config.mirror.prevent_pc_sleep;
                if !next.notifications_enabled && !self.notifications.is_empty() {
                    self.notifications.clear();
                }
                self.config = next;
                let _ = self.config.save();
                if theme_changed {
                    self.emit_titlebar_theme();
                }
                if aot_changed {
                    self.pending_host_actions
                        .push(HostAction::SetAlwaysOnTop(self.config.window_always_on_top));
                }
                if sleep_changed {
                    let running = self.scrcpy.active_count() > 0;
                    system::set_prevent_sleep(running && self.config.mirror.prevent_pc_sleep);
                }
                self.dirty_state = true;
            }
            IpcCommand::ResetConfig => {
                self.config = AppConfig::default();
                let _ = self.config.save();
                self.emit_titlebar_theme();
                self.pending_host_actions
                    .push(HostAction::SetAlwaysOnTop(false));
                self.push_toast("info", "已恢复默认设置", "所有参数已重置", "#0A84FF");
                self.dirty_state = true;
            }
            IpcCommand::RefreshDevices => {
                self.refresh_devices();
                self.push_toast("info", "正在刷新设备", "扫描 USB 与无线设备", "#0A84FF");
            }
            IpcCommand::SelectDevice { serial } => {
                if self.selected_serial.as_deref() != Some(serial.as_str()) {
                    self.selected_serial = Some(serial.clone());
                    self.on_device_selected(&serial);
                    self.dirty_state = true;
                }
            }
            IpcCommand::RenameDevice { serial, alias } => {
                let trimmed: String = alias
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(48)
                    .collect();
                if trimmed.is_empty() {
                    self.config.device_aliases.remove(&serial);
                } else {
                    self.config.device_aliases.insert(serial, trimmed);
                }
                let _ = self.config.save();
                self.push_toast("success", "设备名称已更新", "已保存自定义别名", "#30D158");
                self.dirty_state = true;
            }
            IpcCommand::DisconnectDevice { serial } => {
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let res = adb::disconnect_wireless(&adb_path, &serial);
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if res.is_ok() { "info" } else { "error" },
                        title: "断开无线设备".to_string(),
                        status: res.unwrap_or_else(|e| e),
                        refresh_dir: None,
                        refresh_devices: true,
                    });
                    (wake)();
                });
            }
            IpcCommand::RestartAdb => {
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let res = adb::restart_server(&adb_path);
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if res.is_ok() { "success" } else { "error" },
                        title: "重启 ADB 服务".to_string(),
                        status: res.unwrap_or_else(|e| e),
                        refresh_dir: None,
                        refresh_devices: true,
                    });
                    (wake)();
                });
            }
            IpcCommand::StartSession {
                mode,
                package,
                app_name,
                record,
            } => {
                let Some(serial) = self.selected_serial.clone() else {
                    self.push_toast("error", "未连接设备", "请先通过 USB 或无线连接手机", "#FF453A");
                    return;
                };
                let target = package.map(|p| {
                    let n = app_name.unwrap_or_else(|| p.clone());
                    (p, n)
                });
                self.start_session(&serial, mode, target, record.unwrap_or(false));
            }
            IpcCommand::StopSession { key } => {
                self.stop_session_by_key(&key);
            }
            IpcCommand::StopAllSessions => {
                self.stop_all_sessions();
            }
            IpcCommand::SendKey { action } => {
                let k = match action.as_str() {
                    "power" => Some(KeyAction::Power),
                    "sleep" => Some(KeyAction::Sleep),
                    "wakeup" => Some(KeyAction::WakeUp),
                    "home" => Some(KeyAction::Home),
                    "back" => Some(KeyAction::Back),
                    "recents" => Some(KeyAction::Recents),
                    "vol_up" => Some(KeyAction::VolumeUp),
                    "vol_down" => Some(KeyAction::VolumeDown),
                    "mute" => Some(KeyAction::Mute),
                    "media_play_pause" => Some(KeyAction::MediaPlayPause),
                    "media_next" => Some(KeyAction::MediaNext),
                    "media_prev" => Some(KeyAction::MediaPrev),
                    "expand_notif" => Some(KeyAction::ExpandNotif),
                    "collapse_notif" => Some(KeyAction::CollapseNotif),
                    "rotate" => Some(KeyAction::Rotate),
                    _ => None,
                };
                if let Some(ka) = k {
                    self.send_key_to_selected(ka);
                }
            }
            IpcCommand::TakeScreenshot => {
                let Some(serial) = self.selected_serial.clone() else {
                    self.push_toast("error", "未连接设备", "无法截屏", "#FF453A");
                    return;
                };
                let dev_label = self
                    .selected_device()
                    .map(|d| self.device_display_name(d))
                    .unwrap_or_else(|| serial.clone());
                let adb_path = self.config.resolved_adb_path();
                let dir = self.config.resolved_capture_dir();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let res = adb::take_screenshot(&adb_path, &serial, &dir, &dev_label);
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if res.is_ok() { "success" } else { "error" },
                        title: "手机截屏".to_string(),
                        status: match res {
                            Ok(p) => p
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| "已保存".to_string()),
                            Err(e) => e,
                        },
                        refresh_dir: None,
                        refresh_devices: false,
                    });
                    (wake)();
                });
            }
            IpcCommand::SetAppOverride { package, config } => {
                match config {
                    Some(mut ov) => {
                        ov.width = ov.width.clamp(240, 4096);
                        ov.height = ov.height.clamp(240, 4096);
                        ov.dpi = ov.dpi.clamp(80, 640);
                        ov.video_bit_rate_mbps = ov.video_bit_rate_mbps.clamp(2, 64);
                        ov.max_fps = ov.max_fps.min(240);
                        self.config.app_overrides.insert(package, ov);
                        self.push_toast("success", "应用参数已保存", "下次虚拟屏打开生效", "#30D158");
                    }
                    None => {
                        self.config.app_overrides.remove(&package);
                        self.push_toast("info", "已恢复全局虚拟屏参数", "自定义覆盖已清除", "#0A84FF");
                    }
                }
                let _ = self.config.save();
                self.dirty_state = true;
            }
            IpcCommand::TogglePinnedApp { package, name } => {
                let added = self.config.toggle_pinned_tray_app(&package, &name);
                let _ = self.config.save();
                self.push_toast(
                    "info",
                    if added { "已添加到常用应用" } else { "已移出常用应用" },
                    &name,
                    "#0A84FF",
                );
                self.dirty_state = true;
            }
            IpcCommand::CreateShortcut { package, name } => {
                let Some(serial) = self.selected_serial.clone() else {
                    return;
                };
                let dev_name = self
                    .selected_device()
                    .map(|d| self.device_display_name(d))
                    .unwrap_or_else(|| serial.clone());
                let scrcpy_path = self.config.resolved_scrcpy_path();
                let app_ov = self.config.app_overrides.get(&package);
                let args = scrcpy::build_scrcpy_args_with_lang(
                    &serial,
                    &dev_name,
                    LaunchMode::VirtualDisplay,
                    &self.config.mirror,
                    &self.config.virtual_display,
                    &self.config.camera,
                    app_ov,
                    Some((&package, &name)),
                    false,
                    self.config.language,
                );
                match system::create_desktop_shortcut(&name, &scrcpy_path, &args) {
                    Ok(_) => self.push_toast("success", "桌面快捷方式已创建", &name, "#30D158"),
                    Err(e) => self.push_toast("error", "创建快捷方式失败", &e, "#FF453A"),
                }
            }
            IpcCommand::RequestAppIcon { package } => {
                if let Some(serial) = self.selected_serial.clone() {
                    self.ensure_icon_extracted(&serial, &package);
                }
            }
            IpcCommand::FmList { dir } => {
                self.load_remote_dir(&dir);
            }
            IpcCommand::FmOpen { full_path, name } => {
                let Some(serial) = self.selected_serial.clone() else {
                    return;
                };
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let _ = tx.send(BgEvent::Busy(Some(format!("正在准备预览 {}", name))));
                    (wake)();
                    let tmp = paths::cache_root_dir().join("preview_open");
                    let _ = std::fs::create_dir_all(&tmp);
                    let local_file = tmp.join(adb::sanitize_filename(&name));
                    let res = adb::pull_file(&adb_path, &serial, &full_path, &local_file)
                        .and_then(|_| paths::open_file_in_os(&local_file).map(|_| "已打开".to_string()));
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if res.is_ok() { "info" } else { "error" },
                        title: "文件预览".to_string(),
                        status: res.unwrap_or_else(|e| e),
                        refresh_dir: None,
                        refresh_devices: false,
                    });
                    (wake)();
                });
            }
            IpcCommand::FmInstallApk { full_path, name } => {
                let Some(serial) = self.selected_serial.clone() else {
                    return;
                };
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let _ = tx.send(BgEvent::Busy(Some(format!("正在安装 {}", name))));
                    (wake)();
                    let res = adb::install_remote_apk(&adb_path, &serial, &full_path);
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if res.is_ok() { "success" } else { "error" },
                        title: "安装 APK".to_string(),
                        status: res.unwrap_or_else(|e| e),
                        refresh_dir: None,
                        refresh_devices: false,
                    });
                    (wake)();
                });
            }
            IpcCommand::FmDownload { items } => {
                let Some(serial) = self.selected_serial.clone() else {
                    return;
                };
                if items.is_empty() {
                    return;
                }
                let adb_path = self.config.resolved_adb_path();
                let default_dir = self.config.resolved_capture_dir();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                self.transfer_cancel
                    .store(false, std::sync::atomic::Ordering::Relaxed);
                let cancel = Arc::clone(&self.transfer_cancel);
                std::thread::spawn(move || {
                    let dest_dir = rfd::FileDialog::new()
                        .set_directory(&default_dir)
                        .pick_folder();
                    let Some(dest_dir) = dest_dir else {
                        return;
                    };
                    let total = items.len();
                    let mut ok = 0usize;
                    let mut err = String::new();
                    for (idx, (rpath, rname)) in items.iter().enumerate() {
                        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                            let _ = tx.send(BgEvent::TransferProgress(None));
                            (wake)();
                            return;
                        }
                        let label = format!("正在下载 ({}/{}) {}", idx + 1, total, rname);
                        let _ = tx.send(BgEvent::Busy(Some(label.clone())));
                        let _ = tx.send(BgEvent::TransferProgress(Some(TransferProgressDto {
                            kind: "download".to_string(),
                            current_name: rname.clone(),
                            completed: idx,
                            total,
                            status: label,
                        })));
                        (wake)();
                        let dst = dest_dir.join(adb::sanitize_filename(rname));
                        match adb::pull_file(&adb_path, &serial, rpath, &dst) {
                            Ok(_) => ok += 1,
                            Err(e) => err = e,
                        }
                    }
                    let _ = tx.send(BgEvent::TransferProgress(None));
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if ok == total { "success" } else { "error" },
                        title: "下载到电脑".to_string(),
                        status: if ok == total {
                            format!("已保存 {} 个文件", ok)
                        } else {
                            err
                        },
                        refresh_dir: None,
                        refresh_devices: false,
                    });
                    (wake)();
                });
            }
            IpcCommand::FmUploadPick => {
                let Some(serial) = self.selected_serial.clone() else {
                    self.push_toast("error", "未连接设备", "请先连接手机", "#FF453A");
                    return;
                };
                let remote_dir = self.fm_current_dir.clone();
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let Some(files) = rfd::FileDialog::new().pick_files() else {
                        return;
                    };
                    let total = files.len();
                    let mut ok = 0usize;
                    let mut err = String::new();
                    for (idx, lp) in files.iter().enumerate() {
                        let fname = lp
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "file".to_string());
                        let is_apk = fname.to_ascii_lowercase().ends_with(".apk");
                        let _ = tx.send(BgEvent::Busy(Some(format!(
                            "{} ({}/{}) {}",
                            if is_apk { "正在安装" } else { "正在上传" },
                            idx + 1,
                            total,
                            fname
                        ))));
                        (wake)();
                        let r = if is_apk {
                            adb::install_apk(&adb_path, &serial, lp)
                        } else {
                            adb::push_file(&adb_path, &serial, lp, &remote_dir)
                        };
                        match r {
                            Ok(_) => ok += 1,
                            Err(e) => err = e,
                        }
                    }
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if ok == total { "success" } else { "error" },
                        title: "上传完成".to_string(),
                        status: if ok == total {
                            format!("已上传 {} 项", ok)
                        } else {
                            err
                        },
                        refresh_dir: Some(remote_dir),
                        refresh_devices: false,
                    });
                    (wake)();
                });
            }
            IpcCommand::FmMkdir { name } => {
                let Some(serial) = self.selected_serial.clone() else {
                    return;
                };
                let trimmed = name.trim();
                if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') || trimmed == "." || trimmed == ".." {
                    self.push_toast("warn", "名称无效", "文件夹名称不能包含路径分隔符或非法字符", "#FF9F0A");
                    return;
                }
                let cur = self.fm_current_dir.clone();
                let full = format!("{}/{}", cur.trim_end_matches('/'), trimmed);
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let res = adb::make_remote_dir(&adb_path, &serial, &full);
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if res.is_ok() { "success" } else { "error" },
                        title: "新建文件夹".to_string(),
                        status: res.unwrap_or_else(|e| e),
                        refresh_dir: Some(cur),
                        refresh_devices: false,
                    });
                    (wake)();
                });
            }
            IpcCommand::FmRename { full_path, new_name } => {
                let Some(serial) = self.selected_serial.clone() else {
                    return;
                };
                let trimmed = new_name.trim();
                if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') || trimmed == "." || trimmed == ".." {
                    self.push_toast("warn", "名称无效", "新名称不能包含路径分隔符或非法字符", "#FF9F0A");
                    return;
                }
                let parent = adb::parent_remote_path(&full_path);
                let dst = format!("{}/{}", parent.trim_end_matches('/'), trimmed);
                let cur = self.fm_current_dir.clone();
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let res = adb::rename_remote_path(&adb_path, &serial, &full_path, &dst);
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if res.is_ok() { "success" } else { "error" },
                        title: "重命名".to_string(),
                        status: res.unwrap_or_else(|e| e),
                        refresh_dir: Some(cur),
                        refresh_devices: false,
                    });
                    (wake)();
                });
            }
            IpcCommand::FmDelete { paths } => {
                let Some(serial) = self.selected_serial.clone() else {
                    return;
                };
                if paths.is_empty() {
                    return;
                }
                let cur = self.fm_current_dir.clone();
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let mut ok = 0usize;
                    let mut err = String::new();
                    for p in &paths {
                        match adb::delete_remote_path(&adb_path, &serial, p) {
                            Ok(_) => ok += 1,
                            Err(e) => err = e,
                        }
                    }
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if ok == paths.len() { "success" } else { "error" },
                        title: "删除文件".to_string(),
                        status: if ok == paths.len() {
                            format!("已删除 {} 项", ok)
                        } else {
                            err
                        },
                        refresh_dir: Some(cur),
                        refresh_devices: false,
                    });
                    (wake)();
                });
            }
            IpcCommand::FmAddBookmark { path, name } => {
                let target = path.unwrap_or_else(|| self.fm_current_dir.clone());
                let label = name.unwrap_or_else(|| {
                    target
                        .rsplit('/')
                        .find(|s| !s.is_empty())
                        .unwrap_or("目录")
                        .to_string()
                });
                if !self.config.file_bookmarks.iter().any(|b| b.path == target) {
                    self.config.file_bookmarks.push(FileBookmark {
                        name: label.clone(),
                        path: target,
                    });
                    let _ = self.config.save();
                    self.push_toast("success", "已收藏目录", &label, "#30D158");
                    self.dirty_state = true;
                }
            }
            IpcCommand::FmRemoveBookmark { path } => {
                self.config.file_bookmarks.retain(|b| b.path != path);
                let _ = self.config.save();
                self.dirty_state = true;
            }
            IpcCommand::WirelessConnect { address } => {
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                if let Ok(norm) = adb::normalize_address(&address) {
                    self.config.record_wireless_history(&norm, "无线设备");
                    let _ = self.config.save();
                }
                std::thread::spawn(move || {
                    let res = adb::connect_wireless(&adb_path, &address);
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if res.is_ok() { "success" } else { "error" },
                        title: "无线连接".to_string(),
                        status: res.unwrap_or_else(|e| e),
                        refresh_dir: None,
                        refresh_devices: true,
                    });
                    (wake)();
                });
            }
            IpcCommand::WirelessPair { address, code } => {
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let res = adb::pair_wireless(&adb_path, &address, &code);
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if res.is_ok() { "success" } else { "error" },
                        title: "无线配对".to_string(),
                        status: res.unwrap_or_else(|e| e),
                        refresh_dir: None,
                        refresh_devices: true,
                    });
                    (wake)();
                });
            }
            IpcCommand::WirelessEnableTcpip => {
                let Some(serial) = self.selected_serial.clone() else {
                    self.push_toast("error", "未连接 USB 设备", "请先插线连接手机", "#FF453A");
                    return;
                };
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let res = adb::enable_tcpip_and_connect(&adb_path, &serial, 5555);
                    let _ = tx.send(BgEvent::TaskDone {
                        level: if res.is_ok() { "success" } else { "error" },
                        title: "USB 转无线连接".to_string(),
                        status: res.unwrap_or_else(|e| e),
                        refresh_dir: None,
                        refresh_devices: true,
                    });
                    (wake)();
                });
            }
            IpcCommand::WirelessMdnsScan => {
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    let res = adb::mdns_discover_services(&adb_path);
                    let _ = tx.send(BgEvent::MdnsServices(res));
                    (wake)();
                });
            }
            IpcCommand::WirelessQrStart => {
                self.start_qr_pairing();
            }
            IpcCommand::WirelessQrStop => {
                self.qr.active = false;
                self.dirty_state = true;
            }
            IpcCommand::WirelessRemoveHistory { address } => {
                self.config
                    .wireless_history
                    .retain(|h| h.address != address);
                let _ = self.config.save();
                self.dirty_state = true;
            }
            IpcCommand::PickCaptureDir => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_directory(&self.config.resolved_capture_dir())
                    .pick_folder()
                {
                    self.config.capture_dir = dir.to_string_lossy().to_string();
                    let _ = self.config.save();
                    self.dirty_state = true;
                }
            }
            IpcCommand::PickBinary { kind } => {
                if let Some(file) = rfd::FileDialog::new().pick_file() {
                    let s = file.to_string_lossy().to_string();
                    if kind == "scrcpy" {
                        self.config.custom_scrcpy_path = s;
                    } else if kind == "adb" {
                        self.config.custom_adb_path = s;
                    }
                    let _ = self.config.save();
                    self.probe_versions();
                    self.dirty_state = true;
                }
            }
            IpcCommand::OpenFolder { path } => {
                let p = if path == "config" {
                    paths::config_file_path()
                        .parent()
                        .map(|d| d.to_path_buf())
                        .unwrap_or_else(paths::default_capture_dir)
                } else if path == "capture" {
                    self.config.resolved_capture_dir()
                } else {
                    PathBuf::from(path)
                };
                let _ = std::fs::create_dir_all(&p);
                let _ = paths::open_folder_in_explorer(&p);
            }
            IpcCommand::ClearCache => {
                let n = adb::clear_cache_dirs(&paths::icon_cache_dir(), &paths::thumb_cache_dir());
                self.cached_icons.clear();
                self.requested_icons.clear();
                self.push_toast(
                    "success",
                    "缓存已清理",
                    &format!("已清理 {} 个缓存文件", n),
                    "#30D158",
                );
                self.dirty_state = true;
            }
            IpcCommand::WindowCloseChoice { action, remember } => {
                match action.as_str() {
                    "tray" => {
                        if remember {
                            self.config.close_action = CloseAction::MinimizeToTray;
                            let _ = self.config.save();
                        }
                        self.pending_host_actions.push(HostAction::MinimizeToTray);
                    }
                    "quit" => {
                        if remember {
                            self.config.close_action = CloseAction::Quit;
                            let _ = self.config.save();
                        }
                        self.stop_all_sessions();
                        self.pending_host_actions.push(HostAction::Quit);
                    }
                    _ => {}
                }
                self.dirty_state = true;
            }
            IpcCommand::DragWindow => {
                self.pending_host_actions.push(HostAction::DragWindow);
            }
            IpcCommand::MinimizeWindow => {
                self.pending_host_actions.push(HostAction::MinimizeWindow);
            }
            IpcCommand::CloseWindow => {
                self.request_close_window();
            }
            IpcCommand::QuitApp => {
                self.stop_all_sessions();
                self.pending_host_actions.push(HostAction::Quit);
            }
            IpcCommand::StopMode { mode } => {
                self.stop_mode_sessions(mode);
            }
            IpcCommand::FocusSession { key } => {
                if !self.scrcpy.focus_session_by_key(&key) {
                    self.push_toast("info", "窗口未找到", "该会话可能已关闭", "#FF9F0A");
                }
            }
            IpcCommand::RestartAudioStream => {
                if let Some(serial) = self.selected_serial.clone() {
                    let was_phys = self.scrcpy.is_mode_running_for(&serial, LaunchMode::Physical);
                    if was_phys {
                        self.stop_mode_sessions(LaunchMode::Physical);
                        let tx = self.bg_tx.clone();
                        let wake = Arc::clone(&self.on_wake);
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(340));
                            let _ = tx.send(BgEvent::DelayedRestartPhysicalAudio { serial });
                            (wake)();
                        });
                        self.push_toast("info", "正在切换音频流", "等待旧会话释放音频通路…", "#0A84FF");
                    } else {
                        self.push_toast("info", "音频设置已保存", "下次启动投屏时生效", "#0A84FF");
                    }
                }
            }
            IpcCommand::SetBrightness { percent } => {
                if let Some(serial) = self.selected_serial.clone() {
                    let adb_path = self.config.resolved_adb_path();
                    std::thread::spawn(move || {
                        let _ = adb::set_screen_brightness(&adb_path, &serial, percent);
                    });
                }
            }
            IpcCommand::SetVolume { percent } => {
                if let Some(serial) = self.selected_serial.clone() {
                    let adb_path = self.config.resolved_adb_path();
                    std::thread::spawn(move || {
                        let _ = adb::set_media_volume(&adb_path, &serial, percent);
                    });
                }
            }
            IpcCommand::RebootDevice => {
                if let Some(serial) = self.selected_serial.clone() {
                    let adb_path = self.config.resolved_adb_path();
                    let label = serial.clone();
                    self.stop_all_sessions();
                    std::thread::spawn(move || {
                        let _ = adb::reboot_device(&adb_path, &serial);
                    });
                    self.push_toast("warn", "正在重启手机", &label, "#FF9F0A");
                }
            }
            IpcCommand::ListCameras => {
                if let Some(serial) = self.selected_serial.clone() {
                    self.probe_cameras(serial);
                }
            }
            IpcCommand::DismissNotification { key } => {
                self.notifications.retain(|n| n.key != key);
                self.dirty_state = true;
            }
            IpcCommand::ClearNotifications => {
                self.notifications.clear();
                self.dirty_state = true;
            }
            IpcCommand::CancelTransfer => {
                self.transfer_cancel
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                self.transfer = None;
                self.busy_label = None;
                self.push_toast("warn", "已取消传输", "剩余队列文件已中止", "#FF9F0A");
                self.dirty_state = true;
            }
            IpcCommand::ToggleAlwaysOnTop => {
                self.config.window_always_on_top = !self.config.window_always_on_top;
                let _ = self.config.save();
                self.pending_host_actions
                    .push(HostAction::SetAlwaysOnTop(self.config.window_always_on_top));
                self.push_toast(
                    "info",
                    if self.config.window_always_on_top { "窗口已置顶" } else { "已取消置顶" },
                    if self.config.window_always_on_top { "始终悬浮于其他窗口之上" } else { "恢复常规窗口层级" },
                    "#0A84FF",
                );
                self.dirty_state = true;
            }
            IpcCommand::RefreshApps => {
                if let Some(serial) = self.selected_serial.clone() {
                    self.load_device_apps(serial);
                    self.push_toast("info", "正在刷新应用", "重新扫描手机已安装应用", "#0A84FF");
                } else {
                    self.push_toast("warn", "未连接设备", "请先连接手机后再刷新应用", "#FF9F0A");
                }
                self.dirty_state = true;
            }
            IpcCommand::ClearRecentApps => {
                self.config.recent_apps.clear();
                let _ = self.config.save();
                self.push_toast("info", "已清空最近应用", "主屏与负一屏记录已重置", "#0A84FF");
                self.dirty_state = true;
            }
            IpcCommand::ClearSearchHistory => {
                self.config.search_history.clear();
                let _ = self.config.save();
                self.push_toast("info", "已清空搜索历史", "搜索记录已重置", "#0A84FF");
                self.dirty_state = true;
            }
            IpcCommand::SendText { text } => {
                let Some(serial) = self.selected_serial.clone() else {
                    self.push_toast("warn", "未连接设备", "请先连接手机后再发送文本", "#FF9F0A");
                    return;
                };
                let cleaned = text.trim().to_string();
                if cleaned.is_empty() {
                    return;
                }
                if !cleaned.is_ascii() {
                    self.push_toast("warn", "暂仅支持英文/数字/网址", "中文请直接在投屏窗口 Ctrl+V 粘贴", "#FF9F0A");
                    return;
                }
                let adb_path = self.config.resolved_adb_path();
                let tx = self.bg_tx.clone();
                let wake = Arc::clone(&self.on_wake);
                std::thread::spawn(move || {
                    match adb::send_text_input(&adb_path, &serial, &cleaned) {
                        Ok(()) => {
                            let _ = tx.send(BgEvent::TaskDone {
                                level: "success",
                                title: "已发送文本到手机".to_string(),
                                status: "内容已注入当前焦点输入框".to_string(),
                                refresh_dir: None,
                                refresh_devices: false,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(BgEvent::TaskDone {
                                level: "error",
                                title: "发送文本失败".to_string(),
                                status: e,
                                refresh_dir: None,
                                refresh_devices: false,
                            });
                        }
                    }
                    (wake)();
                });
            }
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum IpcCommand {
    Init,
    SaveConfig {
        config: AppConfig,
    },
    ResetConfig,
    RefreshDevices,
    SelectDevice {
        serial: String,
    },
    RenameDevice {
        serial: String,
        alias: String,
    },
    DisconnectDevice {
        serial: String,
    },
    RestartAdb,
    StartSession {
        mode: LaunchMode,
        #[serde(alias = "app_package")]
        package: Option<String>,
        app_name: Option<String>,
        record: Option<bool>,
    },
    StopSession {
        key: String,
    },
    StopAllSessions,
    SendKey {
        action: String,
    },
    TakeScreenshot,
    SetAppOverride {
        package: String,
        config: Option<PerAppOverride>,
    },
    TogglePinnedApp {
        package: String,
        name: String,
    },
    CreateShortcut {
        package: String,
        name: String,
    },
    RequestAppIcon {
        package: String,
    },
    FmList {
        dir: String,
    },
    FmOpen {
        full_path: String,
        name: String,
    },
    FmInstallApk {
        full_path: String,
        name: String,
    },
    FmDownload {
        items: Vec<(String, String)>,
    },
    FmUploadPick,
    FmMkdir {
        name: String,
    },
    FmRename {
        full_path: String,
        new_name: String,
    },
    FmDelete {
        paths: Vec<String>,
    },
    FmAddBookmark {
        path: Option<String>,
        name: Option<String>,
    },
    FmRemoveBookmark {
        path: String,
    },
    WirelessConnect {
        address: String,
    },
    WirelessPair {
        address: String,
        code: String,
    },
    WirelessEnableTcpip,
    WirelessMdnsScan,
    WirelessQrStart,
    WirelessQrStop,
    WirelessRemoveHistory {
        address: String,
    },
    PickCaptureDir,
    PickBinary {
        kind: String,
    },
    OpenFolder {
        path: String,
    },
    ClearCache,
    WindowCloseChoice {
        action: String,
        remember: bool,
    },
    DragWindow,
    MinimizeWindow,
    CloseWindow,
    QuitApp,
    StopMode {
        mode: LaunchMode,
    },
    FocusSession {
        key: String,
    },
    RestartAudioStream,
    SetBrightness {
        percent: u8,
    },
    SetVolume {
        percent: u8,
    },
    RebootDevice,
    ListCameras,
    DismissNotification {
        key: String,
    },
    ClearNotifications,
    CancelTransfer,
    ToggleAlwaysOnTop,
    RefreshApps,
    ClearRecentApps,
    ClearSearchHistory,
    SendText {
        text: String,
    },
}

fn encode_rgba_to_jpeg(w: u32, h: u32, rgba: Vec<u8>) -> Option<Vec<u8>> {
    let img: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_raw(w, h, rgba)?;
    let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
    let mut out = Vec::with_capacity(24 * 1024);
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(Cursor::new(&mut out), 78);
    enc.encode_image(&rgb).ok()?;
    Some(out)
}

pub fn render_qr_svg(payload: &str) -> String {
    let Ok(code) = QrCode::new(payload.as_bytes()) else {
        return String::new();
    };
    let w = code.width();
    let quiet = 2usize;
    let total = w + quiet * 2;
    let mut path = String::with_capacity(w * w * 8);
    for y in 0..w {
        for x in 0..w {
            if code[(x, y)] == QrColor::Dark {
                use std::fmt::Write;
                let _ = write!(path, "M{},{}h1v1h-1z", x + quiet, y + quiet);
            }
        }
    }
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {t} {t}" shape-rendering="crispEdges"><rect width="{t}" height="{t}" fill="#FFFFFF"/><path d="{p}" fill="#111114"/></svg>"##,
        t = total,
        p = path
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_qr_svg_for_adb_wifi_payload() {
        let svg = render_qr_svg("WIFI:T:ADB;S:studio-123456;P:654321;;");
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<path d=\"M"));
        assert!(svg.ends_with("</svg>"));
    }

    #[test]
    fn parses_save_config_ipc_command() {
        let cfg = AppConfig::default();
        let raw = serde_json::json!({
            "cmd": "save_config",
            "config": cfg
        })
        .to_string();
        let parsed: IpcCommand = serde_json::from_str(&raw).expect("valid ipc");
        assert!(matches!(parsed, IpcCommand::SaveConfig { .. }));
    }
}
