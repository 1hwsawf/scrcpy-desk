use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::adb::{self, ConnectionKind, DeviceInfo, DeviceState, KeyAction};
use crate::config::{AppConfig, LaunchMode, ThemeMode};
use crate::paths;
use crate::scrcpy::{self, ScrcpyEvent, ScrcpyManager};
use crate::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Deck,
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
}

#[derive(Debug, Clone)]
pub enum BgMessage {
    EnvChecked {
        adb_version: Result<String, String>,
        scrcpy_version: Result<String, String>,
    },
    DevicesUpdated(Result<Vec<DeviceInfo>, String>),
    PackagesLoaded {
        serial: String,
        result: Result<Vec<String>, String>,
    },
    ActionFinished {
        level: LogLevel,
        source: String,
        message: String,
        refresh_devices: bool,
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

    // Device state
    pub devices: Vec<DeviceInfo>,
    pub selected_serial: Option<String>,
    pub editing_alias_serial: Option<String>,
    pub alias_draft: String,
    pub is_refreshing: bool,
    pub busy_label: Option<String>,
    pub last_refresh: Instant,

    // Virtual Display app picker state
    pub show_app_picker: bool,
    pub app_search_filter: String,
    pub device_packages: HashMap<String, Vec<String>>,
    pub loading_packages: bool,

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

    // Processes, logs & toasts
    pub scrcpy: ScrcpyManager,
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
        let (tx, rx) = mpsc::channel();
        let now = Instant::now();

        let mut app = Self {
            config,
            active_tab: initial_tab.unwrap_or(ActiveTab::Deck),
            tab_switched_at: now - Duration::from_secs(2),
            device_switched_at: now - Duration::from_secs(2),
            devices: Vec::new(),
            selected_serial: None,
            editing_alias_serial: None,
            alias_draft: String::new(),
            is_refreshing: false,
            busy_label: None,
            last_refresh: now - Duration::from_secs(60),
            show_app_picker: false,
            app_search_filter: String::new(),
            device_packages: HashMap::new(),
            loading_packages: false,
            adb_version: None,
            adb_error: None,
            scrcpy_version: None,
            scrcpy_error: None,
            wifi_ip_input: String::new(),
            wifi_port_input: "5555".to_string(),
            pair_addr_input: String::new(),
            pair_code_input: String::new(),
            scrcpy: ScrcpyManager::new(),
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
            app.push_log(LogLevel::Info, "系统", "Scrcpy Desk v2.0 已启动，正在检测运行环境…");
            app.check_environment();
            app.refresh_devices();
        }

        app
    }

    fn populate_demo_state(&mut self) {
        self.adb_version = Some("Android Debug Bridge version 1.0.41".to_string());
        self.scrcpy_version = Some("scrcpy 5.0.1".to_string());
        self.devices = vec![
            DeviceInfo {
                serial: "adb-a237edab-XekPXb._adb-tls-connect._tcp".to_string(),
                state: DeviceState::Online,
                connection: ConnectionKind::Wifi,
                model: "Redmi 23049RAD8C".to_string(),
                product: "marble".to_string(),
                android_version: "Android 17".to_string(),
                resolution: "1080x2400".to_string(),
                battery_level: Some(51),
                is_charging: false,
                wifi_ip: Some("192.168.1.108".to_string()),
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
            },
        ];
        self.selected_serial = Some("adb-a237edab-XekPXb._adb-tls-connect._tcp".to_string());
        self.config.wireless_history = vec![
            crate::config::WirelessHistoryEntry {
                address: "192.168.1.108:5555".to_string(),
                label: "Redmi 23049RAD8C".to_string(),
                last_connected: "12-02 12:45".to_string(),
            },
            crate::config::WirelessHistoryEntry {
                address: "192.168.1.42:5555".to_string(),
                label: "Pixel 9 Pro".to_string(),
                last_connected: "12-01 21:40".to_string(),
            },
        ];
        self.push_log(LogLevel::Success, "环境", "scrcpy 5.0.1 + ADB 1.0.41 就绪（内置便携版）");
        self.push_log(LogLevel::Info, "设备", "检测到 2 台在线设备（Redmi 23049RAD8C, Pixel 9 Pro）");
    }

    pub fn switch_tab(&mut self, tab: ActiveTab) {
        if self.active_tab != tab {
            self.active_tab = tab;
            self.tab_switched_at = Instant::now();
        }
    }

    pub fn select_device(&mut self, serial: String) {
        if self.selected_serial.as_deref() != Some(serial.as_str()) {
            self.selected_serial = Some(serial);
            self.editing_alias_serial = None;
            self.device_switched_at = Instant::now();
        }
    }

    pub fn is_device_mirroring(&self, serial: &str) -> bool {
        self.scrcpy.is_running(serial) || self.demo_running.contains_key(serial)
    }

    pub fn device_running_mode(&self, serial: &str) -> Option<LaunchMode> {
        self.scrcpy
            .running_mode(serial)
            .or_else(|| self.demo_running.get(serial).copied())
    }

    #[allow(dead_code)]
    pub fn online_device_count(&self) -> usize {
        self.devices
            .iter()
            .filter(|d| d.state == DeviceState::Online)
            .count()
    }

    pub fn selected_device(&self) -> Option<&DeviceInfo> {
        let sel = self.selected_serial.as_deref()?;
        self.devices.iter().find(|d| d.serial == sel)
    }

    pub fn device_display_name(&self, dev: &DeviceInfo) -> String {
        let alias = self.config.device_aliases.get(&dev.serial).map(|s| s.as_str());
        dev.display_name(alias)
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

    pub fn fetch_installed_packages(&mut self, serial: &str) {
        if self.demo_mode {
            self.device_packages.insert(
                serial.to_string(),
                vec![
                    "com.android.settings".to_string(),
                    "com.tencent.mm".to_string(),
                    "tv.danmaku.bili".to_string(),
                    "com.android.chrome".to_string(),
                    "com.ss.android.ugc.aweme".to_string(),
                ],
            );
            return;
        }
        if self.loading_packages {
            return;
        }
        self.loading_packages = true;
        let adb_path = self.config.resolved_adb_path();
        let serial = serial.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            let result = adb::list_installed_packages(&adb_path, &serial);
            let _ = tx.send(BgMessage::PackagesLoaded { serial, result });
            ctx.request_repaint();
        });
    }

    pub fn start_session(&mut self, serial: &str, mode: LaunchMode, record: bool) {
        let Some(dev) = self.devices.iter().find(|d| d.serial == serial).cloned() else {
            return;
        };
        let name = self.device_display_name(&dev);
        let mode_label = if mode == LaunchMode::VirtualDisplay {
            "虚拟显示器"
        } else {
            "主屏投屏"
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
                self.push_log(LogLevel::Success, mode_label, &msg);
                self.push_toast(LogLevel::Success, msg, None);
            }
            Err(e) => {
                self.push_log(LogLevel::Error, mode_label, &e);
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
                    source: "截屏".to_string(),
                    message: format!("截图已保存：{}", saved.file_name().unwrap_or_default().to_string_lossy()),
                    refresh_devices: false,
                    open_folder: saved.parent().map(|p| p.to_path_buf()),
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "截屏".to_string(),
                    message: e,
                    refresh_devices: false,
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
                    source: "APK".to_string(),
                    message: format!("APK 安装成功：{}", fname),
                    refresh_devices: false,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "APK".to_string(),
                    message: e,
                    refresh_devices: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn pick_and_push_file(&mut self, serial: &str) {
        let serial = serial.to_string();
        if let Some(path) = rfd::FileDialog::new()
            .set_title("选择要推送到设备的文件")
            .pick_file()
        {
            self.push_file_path(&serial, path);
        }
    }

    pub fn push_file_path(&mut self, serial: &str, local_path: PathBuf) {
        let remote_dir = self.config.push_target_dir.clone();
        let fname = local_path.file_name().unwrap_or_default().to_string_lossy().to_string();
        if self.demo_mode {
            self.push_toast(LogLevel::Success, format!("已推送 {} → {}", fname, remote_dir), None);
            return;
        }

        let adb_path = self.config.resolved_adb_path();
        let serial = serial.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.busy_label = Some(format!("正在推送 {}…", fname));
        self.push_log(LogLevel::Info, "传输", format!("正在推送 {} → {}", fname, remote_dir));

        std::thread::spawn(move || {
            let msg = match adb::push_file(&adb_path, &serial, &local_path, &remote_dir) {
                Ok(_) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "传输".to_string(),
                    message: format!("文件已推送至 {}/{}", remote_dir.trim_end_matches('/'), fname),
                    refresh_devices: false,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "传输".to_string(),
                    message: e,
                    refresh_devices: false,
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
            self.push_toast(LogLevel::Info, format!("已发送按键：{}", label), None);
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let serial = serial.to_string();
        let label = label.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            match adb::send_key_action(&adb_path, &serial, action) {
                Ok(()) => {
                    let _ = tx.send(BgMessage::ActionFinished {
                        level: LogLevel::Info,
                        source: "遥控".to_string(),
                        message: format!("已执行：{}", label),
                        refresh_devices: false,
                        open_folder: None,
                        wireless_connected: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgMessage::ActionFinished {
                        level: LogLevel::Error,
                        source: "遥控".to_string(),
                        message: e,
                        refresh_devices: false,
                        open_folder: None,
                        wireless_connected: None,
                    });
                }
            }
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
        self.push_log(LogLevel::Info, "无线", format!("正在将 {} 切换为 TCP/IP 无线连接…", label));

        std::thread::spawn(move || {
            let msg = match adb::enable_tcpip_and_connect(&adb_path, &serial, 5555) {
                Ok(addr) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "无线".to_string(),
                    message: format!("无线连接成功：{}（现在可安全拔掉数据线）", addr),
                    refresh_devices: true,
                    open_folder: None,
                    wireless_connected: Some((addr, label)),
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "无线".to_string(),
                    message: e,
                    refresh_devices: false,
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
        self.push_log(LogLevel::Info, "无线", format!("正在连接 {}…", addr));

        std::thread::spawn(move || {
            let msg = match adb::connect_wireless(&adb_path, &addr) {
                Ok(connected) => BgMessage::ActionFinished {
                    level: LogLevel::Success,
                    source: "无线".to_string(),
                    message: format!("已连接无线设备：{}", connected),
                    refresh_devices: true,
                    open_folder: None,
                    wireless_connected: Some((connected, label)),
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "无线".to_string(),
                    message: e,
                    refresh_devices: false,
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
                    source: "配对".to_string(),
                    message: format!("配对成功，请使用连接端口建立连接 ({})", out),
                    refresh_devices: true,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "配对".to_string(),
                    message: e,
                    refresh_devices: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    pub fn disconnect_wireless(&mut self, serial: &str) {
        self.stop_mirror(serial);
        if self.demo_mode {
            self.devices.retain(|d| d.serial != serial);
            self.selected_serial = self.devices.first().map(|d| d.serial.clone());
            self.push_toast(LogLevel::Info, "已断开无线连接（演示模式）", None);
            return;
        }
        let adb_path = self.config.resolved_adb_path();
        let serial = serial.to_string();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();

        std::thread::spawn(move || {
            let msg = match adb::disconnect_wireless(&adb_path, &serial) {
                Ok(_) => BgMessage::ActionFinished {
                    level: LogLevel::Info,
                    source: "无线".to_string(),
                    message: format!("已断开无线设备 {}", serial),
                    refresh_devices: true,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "无线".to_string(),
                    message: e,
                    refresh_devices: true,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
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
                    source: "ADB".to_string(),
                    message: "ADB 服务已成功重启".to_string(),
                    refresh_devices: true,
                    open_folder: None,
                    wireless_connected: None,
                },
                Err(e) => BgMessage::ActionFinished {
                    level: LogLevel::Error,
                    source: "ADB".to_string(),
                    message: e,
                    refresh_devices: false,
                    open_folder: None,
                    wireless_connected: None,
                },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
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
                        }
                        Err(e) => {
                            if self.adb_error.as_deref() != Some(e.as_str()) {
                                self.adb_error = Some(e.clone());
                                self.push_log(LogLevel::Error, "设备", e);
                            }
                        }
                    }
                }
                BgMessage::PackagesLoaded { serial, result } => {
                    self.loading_packages = false;
                    match result {
                        Ok(pkgs) => {
                            let count = pkgs.len();
                            self.device_packages.insert(serial, pkgs);
                            self.push_toast(
                                LogLevel::Success,
                                format!("已读取 {} 个用户应用包名", count),
                                None,
                            );
                        }
                        Err(e) => {
                            self.push_toast(LogLevel::Error, format!("读取应用列表失败：{}", e), None);
                        }
                    }
                }
                BgMessage::ActionFinished {
                    level,
                    source,
                    message,
                    refresh_devices,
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

        // Poll exited scrcpy child processes and surface real stderr reason on failure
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

        for path in dropped {
            let is_apk = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("apk"));
            if is_apk {
                self.install_apk_path(&serial, path);
            } else {
                self.push_file_path(&serial, path);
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
        self.handle_dropped_files(ctx);

        // Auto-expire toasts after 4.2s
        self.toasts
            .retain(|t| t.created_at.elapsed() < Duration::from_secs_f32(4.2));

        // Drive smooth 60fps animations while transitions/toasts/live-mirroring are active
        let in_transition = self.tab_switched_at.elapsed() < Duration::from_millis(280)
            || self.device_switched_at.elapsed() < Duration::from_millis(280);
        let has_live_anim = in_transition
            || !self.toasts.is_empty()
            || self.scrcpy.active_count() > 0
            || !self.demo_running.is_empty();

        if !self.demo_mode {
            let interval = Duration::from_secs(self.config.auto_refresh_secs.clamp(2, 15));
            if !self.is_refreshing && self.last_refresh.elapsed() >= interval {
                self.refresh_devices();
            }
            if has_live_anim {
                ctx.request_repaint_after(Duration::from_millis(16));
            } else {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        } else if has_live_anim {
            ctx.request_repaint_after(Duration::from_millis(16));
        }

        let palette = ui::theme::apply_theme(ctx, self.config.theme);
        ui::render_root(self, ctx, &palette);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.scrcpy.stop_all();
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
