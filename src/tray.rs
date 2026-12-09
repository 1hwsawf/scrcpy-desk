use std::path::PathBuf;

#[cfg(windows)]
use std::collections::VecDeque;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(windows)]
use std::sync::{Arc, Mutex};

use crate::config::{AppConfig, PinnedTrayApp};
#[cfg(windows)]
use crate::config::LaunchMode;

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum TrayCommand {
    ShowWindow,
    OpenPhysicalMirror,
    OpenVdApp { package: String, name: String },
    WakeUp,
    Sleep,
    StopAll,
    TakeScreenshot,
    Quit,
}

/// Snapshot of current device & config state shared with the background tray thread
/// so tray actions work 100% reliably even when the main window is hidden or minimized.
#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct TrayRuntimeSnapshot {
    pub serial: Option<String>,
    pub device_name: String,
    pub scrcpy_path: PathBuf,
    pub adb_path: PathBuf,
    pub config: AppConfig,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::{adb, scrcpy, system};
    use eframe::egui;
    use std::collections::HashMap;
    use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
    use tray_icon::{
        Icon as TrayRgbaIcon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder,
        TrayIconEvent,
    };

    enum MenuAction {
        ShowWindow,
        OpenPhysical,
        OpenApp(String, String),
        WakeUp,
        Sleep,
        StopAll,
        TakeScreenshot,
        Quit,
    }

    pub struct TrayController {
        tray: Option<TrayIcon>,
        last_label: String,
        last_apps: Vec<PinnedTrayApp>,
        last_lang: crate::i18n::Language,
        pending: Arc<Mutex<VecDeque<TrayCommand>>>,
        menu_actions: Arc<Mutex<HashMap<MenuId, MenuAction>>>,
        snapshot: Arc<Mutex<TrayRuntimeSnapshot>>,
        window_hidden: Arc<AtomicBool>,
    }

    impl TrayController {
        pub fn new(
            rgba: Vec<u8>,
            width: u32,
            height: u32,
            device_label: &str,
            pinned_apps: &[PinnedTrayApp],
            lang: crate::i18n::Language,
            egui_ctx: egui::Context,
        ) -> Self {
            let pending = Arc::new(Mutex::new(VecDeque::new()));
            let menu_actions = Arc::new(Mutex::new(HashMap::new()));
            let snapshot = Arc::new(Mutex::new(TrayRuntimeSnapshot::default()));
            let window_hidden = Arc::new(AtomicBool::new(false));

            let (menu, actions_map) = build_native_menu(device_label, pinned_apps, lang);
            if let Ok(mut g) = menu_actions.lock() {
                *g = actions_map;
            }

            let tooltip = format_tray_tooltip(device_label, lang);

            let tray = TrayRgbaIcon::from_rgba(rgba, width, height)
                .ok()
                .and_then(|icon| {
                    TrayIconBuilder::new()
                        .with_tooltip(tooltip)
                        .with_menu(Box::new(menu))
                        .with_menu_on_left_click(false)
                        .with_icon(icon)
                        .build()
                        .ok()
                });

            // Dedicated background event pump: runs continuously even when the eframe window
            // is minimized or hidden (Visible(false)), fixing tray unresponsiveness!
            {
                let pending_q = Arc::clone(&pending);
                let actions_ref = Arc::clone(&menu_actions);
                let snap_ref = Arc::clone(&snapshot);
                let hidden_ref = Arc::clone(&window_hidden);
                let ctx = egui_ctx;

                std::thread::spawn(move || {
                    let tray_rx = TrayIconEvent::receiver();
                    let menu_rx = MenuEvent::receiver();
                    loop {
                        let mut handled = false;
                        while let Ok(ev) = tray_rx.try_recv() {
                            match ev {
                                TrayIconEvent::DoubleClick {
                                    button: MouseButton::Left,
                                    ..
                                } => {
                                    dispatch_action(
                                        &MenuAction::ShowWindow,
                                        &pending_q,
                                        &snap_ref,
                                        &hidden_ref,
                                        &ctx,
                                    );
                                    handled = true;
                                }
                                TrayIconEvent::Click {
                                    button: MouseButton::Left,
                                    button_state: MouseButtonState::Up,
                                    ..
                                } => {
                                    dispatch_action(
                                        &MenuAction::OpenPhysical,
                                        &pending_q,
                                        &snap_ref,
                                        &hidden_ref,
                                        &ctx,
                                    );
                                    handled = true;
                                }
                                _ => {}
                            }
                        }
                        while let Ok(ev) = menu_rx.try_recv() {
                            let act = actions_ref
                                .lock()
                                .ok()
                                .and_then(|m| match m.get(&ev.id) {
                                    Some(MenuAction::ShowWindow) => Some(MenuAction::ShowWindow),
                                    Some(MenuAction::OpenPhysical) => Some(MenuAction::OpenPhysical),
                                    Some(MenuAction::OpenApp(p, n)) => {
                                        Some(MenuAction::OpenApp(p.clone(), n.clone()))
                                    }
                                    Some(MenuAction::WakeUp) => Some(MenuAction::WakeUp),
                                    Some(MenuAction::Sleep) => Some(MenuAction::Sleep),
                                    Some(MenuAction::StopAll) => Some(MenuAction::StopAll),
                                    Some(MenuAction::TakeScreenshot) => {
                                        Some(MenuAction::TakeScreenshot)
                                    }
                                    Some(MenuAction::Quit) => Some(MenuAction::Quit),
                                    None => None,
                                });
                            if let Some(action) = act {
                                dispatch_action(&action, &pending_q, &snap_ref, &hidden_ref, &ctx);
                                handled = true;
                            }
                        }
                        std::thread::sleep(std::time::Duration::from_millis(if handled { 10 } else { 40 }));
                    }
                });
            }

            Self {
                tray,
                last_label: device_label.to_string(),
                last_apps: pinned_apps.to_vec(),
                last_lang: lang,
                pending,
                menu_actions,
                snapshot,
                window_hidden,
            }
        }

        pub fn set_window_hidden(&self, hidden: bool) {
            self.window_hidden.store(hidden, Ordering::Relaxed);
        }

        pub fn sync_state(
            &mut self,
            device_label: &str,
            pinned_apps: &[PinnedTrayApp],
            runtime: TrayRuntimeSnapshot,
        ) {
            let lang = runtime.config.language;
            if let Ok(mut s) = self.snapshot.lock() {
                *s = runtime;
            }
            if self.last_label == device_label
                && self.last_apps == pinned_apps
                && self.last_lang == lang
            {
                return;
            }
            self.last_label = device_label.to_string();
            self.last_apps = pinned_apps.to_vec();
            self.last_lang = lang;

            if let Some(tray) = &self.tray {
                let tooltip = format_tray_tooltip(device_label, lang);
                let _ = tray.set_tooltip(Some(tooltip));
                let (menu, actions_map) = build_native_menu(device_label, pinned_apps, lang);
                if let Ok(mut g) = self.menu_actions.lock() {
                    *g = actions_map;
                }
                tray.set_menu(Some(Box::new(menu)));
            }
        }

        pub fn poll_commands(&self) -> Vec<TrayCommand> {
            let mut out = Vec::new();
            if let Ok(mut q) = self.pending.lock() {
                while let Some(c) = q.pop_front() {
                    out.push(c);
                }
            }
            out
        }
    }

    fn format_tray_tooltip(device_label: &str, lang: crate::i18n::Language) -> String {
        let ver = env!("CARGO_PKG_VERSION");
        if lang.is_en() {
            format!(
                "Scrcpy Desk v{} · {} (Click: Mirror / Double-Click: Window / Right: Menu)",
                ver, device_label
            )
        } else {
            format!(
                "Scrcpy Desk v{} · {}（单击实体主屏 / 双击主窗口 / 右键菜单）",
                ver, device_label
            )
        }
    }

    fn build_native_menu(
        device_label: &str,
        pinned_apps: &[PinnedTrayApp],
        lang: crate::i18n::Language,
    ) -> (Menu, HashMap<MenuId, MenuAction>) {
        use crate::i18n::t;
        let menu = Menu::new();
        let mut actions = HashMap::new();

        let show_lbl = if lang.is_en() {
            format!("Show Window ({})", device_label)
        } else {
            format!("显示主窗口 ({})", device_label)
        };
        let show_item = MenuItem::new(show_lbl, true, None);
        actions.insert(show_item.id().clone(), MenuAction::ShowWindow);
        let _ = menu.append(&show_item);

        let phys_item = MenuItem::new(t(lang, "打开实体主屏", "Open Physical Screen"), true, None);
        actions.insert(phys_item.id().clone(), MenuAction::OpenPhysical);
        let _ = menu.append(&phys_item);

        if !pinned_apps.is_empty() {
            let _ = menu.append(&PredefinedMenuItem::separator());
            for app in pinned_apps {
                let item_lbl = if lang.is_en() {
                    format!("Virtual · {}", app.name)
                } else {
                    format!("虚拟屏 · {}", app.name)
                };
                let item = MenuItem::new(item_lbl, true, None);
                actions.insert(
                    item.id().clone(),
                    MenuAction::OpenApp(app.package.clone(), app.name.clone()),
                );
                let _ = menu.append(&item);
            }
        }

        let _ = menu.append(&PredefinedMenuItem::separator());

        let wake_item = MenuItem::new(t(lang, "唤醒屏幕", "Wake Screen"), true, None);
        actions.insert(wake_item.id().clone(), MenuAction::WakeUp);
        let _ = menu.append(&wake_item);

        let sleep_item = MenuItem::new(t(lang, "关闭屏幕", "Turn Screen Off"), true, None);
        actions.insert(sleep_item.id().clone(), MenuAction::Sleep);
        let _ = menu.append(&sleep_item);

        let shot_item = MenuItem::new(t(lang, "快速截图", "Quick Screenshot"), true, None);
        actions.insert(shot_item.id().clone(), MenuAction::TakeScreenshot);
        let _ = menu.append(&shot_item);

        let stop_item = MenuItem::new(t(lang, "停止全部投屏", "Stop All Mirrors"), true, None);
        actions.insert(stop_item.id().clone(), MenuAction::StopAll);
        let _ = menu.append(&stop_item);

        let _ = menu.append(&PredefinedMenuItem::separator());

        let quit_item = MenuItem::new(t(lang, "退出 Scrcpy Desk", "Quit Scrcpy Desk"), true, None);
        actions.insert(quit_item.id().clone(), MenuAction::Quit);
        let _ = menu.append(&quit_item);

        (menu, actions)
    }

    fn dispatch_action(
        action: &MenuAction,
        pending: &Arc<Mutex<VecDeque<TrayCommand>>>,
        snapshot: &Arc<Mutex<TrayRuntimeSnapshot>>,
        window_hidden: &Arc<AtomicBool>,
        ctx: &egui::Context,
    ) {
        let is_hidden = window_hidden.load(Ordering::Relaxed);
        match action {
            MenuAction::ShowWindow => {
                window_hidden.store(false, Ordering::Relaxed);
                system::restore_window_by_title("Scrcpy Desk");
                if let Ok(mut q) = pending.lock() {
                    q.push_back(TrayCommand::ShowWindow);
                }
                ctx.request_repaint();
            }
            MenuAction::Quit => {
                if let Ok(mut q) = pending.lock() {
                    q.push_back(TrayCommand::Quit);
                }
                system::restore_window_by_title("Scrcpy Desk");
                ctx.request_repaint();
                if is_hidden {
                    std::thread::spawn(|| {
                        std::thread::sleep(std::time::Duration::from_millis(350));
                        std::process::exit(0);
                    });
                }
            }
            MenuAction::WakeUp => {
                if is_hidden {
                    if let Ok(s) = snapshot.lock() {
                        if let Some(serial) = s.serial.clone() {
                            let adb_path = s.adb_path.clone();
                            std::thread::spawn(move || {
                                let _ = adb::send_key_action(&adb_path, &serial, adb::KeyAction::WakeUp);
                            });
                        }
                    }
                } else {
                    if let Ok(mut q) = pending.lock() {
                        q.push_back(TrayCommand::WakeUp);
                    }
                    ctx.request_repaint();
                }
            }
            MenuAction::Sleep => {
                if is_hidden {
                    if let Ok(s) = snapshot.lock() {
                        if let Some(serial) = s.serial.clone() {
                            let adb_path = s.adb_path.clone();
                            std::thread::spawn(move || {
                                let _ = adb::send_key_action(&adb_path, &serial, adb::KeyAction::Sleep);
                            });
                        }
                    }
                } else {
                    if let Ok(mut q) = pending.lock() {
                        q.push_back(TrayCommand::Sleep);
                    }
                    ctx.request_repaint();
                }
            }
            MenuAction::StopAll => {
                if let Ok(mut q) = pending.lock() {
                    q.push_back(TrayCommand::StopAll);
                }
                ctx.request_repaint();
            }
            MenuAction::TakeScreenshot => {
                if is_hidden {
                    if let Ok(s) = snapshot.lock() {
                        if let Some(serial) = s.serial.clone() {
                            let adb_path = s.adb_path.clone();
                            let cap_dir = s.config.resolved_capture_dir();
                            let label = s.device_name.clone();
                            std::thread::spawn(move || {
                                let _ = adb::take_screenshot(&adb_path, &serial, &cap_dir, &label);
                            });
                        }
                    }
                } else {
                    if let Ok(mut q) = pending.lock() {
                        q.push_back(TrayCommand::TakeScreenshot);
                    }
                    ctx.request_repaint();
                }
            }
            MenuAction::OpenPhysical => {
                if is_hidden {
                    spawn_detached_from_tray(snapshot, LaunchMode::Physical, None);
                } else {
                    if let Ok(mut q) = pending.lock() {
                        q.push_back(TrayCommand::OpenPhysicalMirror);
                    }
                    ctx.request_repaint();
                }
            }
            MenuAction::OpenApp(pkg, name) => {
                if is_hidden {
                    spawn_detached_from_tray(
                        snapshot,
                        LaunchMode::VirtualDisplay,
                        Some((pkg.clone(), name.clone())),
                    );
                } else {
                    if let Ok(mut q) = pending.lock() {
                        q.push_back(TrayCommand::OpenVdApp {
                            package: pkg.clone(),
                            name: name.clone(),
                        });
                    }
                    ctx.request_repaint();
                }
            }
        }
    }

    /// Launches scrcpy directly when the main GUI window is hidden in the system tray,
    /// so tray clicks work instantaneously without requiring eframe's update loop to tick.
    fn spawn_detached_from_tray(
        snapshot: &Arc<Mutex<TrayRuntimeSnapshot>>,
        mode: LaunchMode,
        app: Option<(String, String)>,
    ) {
        let Ok(s) = snapshot.lock().map(|g| g.clone()) else {
            return;
        };
        let Some(serial) = s.serial else {
            return;
        };
        std::thread::spawn(move || {
            adb::ensure_screen_awake(&s.adb_path, &serial);
            let pkg_ref = app.as_ref().map(|(p, n)| (p.as_str(), n.as_str()));
            let app_ov = app.as_ref().and_then(|(p, _)| s.config.app_overrides.get(p));
            let args = scrcpy::build_scrcpy_args_with_lang(
                &serial,
                &s.device_name,
                mode,
                &s.config.mirror,
                &s.config.virtual_display,
                &s.config.camera,
                app_ov,
                pkg_ref,
                false,
                s.config.language,
            );
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
            }
            let mut cmd = adb::make_silent_command(&s.scrcpy_path);
            cmd.args(&args)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            if s.adb_path.is_file() {
                cmd.env("ADB", &s.adb_path);
            }
            if let Some(parent) = s.scrcpy_path.parent() {
                if parent.is_dir() {
                    cmd.current_dir(parent);
                    let server = parent.join("scrcpy-server");
                    if server.is_file() {
                        cmd.env("SCRCPY_SERVER_PATH", &server);
                    }
                    if let Ok(existing_path) = std::env::var("PATH") {
                        cmd.env("PATH", format!("{};{}", parent.display(), existing_path));
                    } else {
                        cmd.env("PATH", parent);
                    }
                }
            }
            let _ = cmd.spawn();
        });
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    use eframe::egui;

    pub struct TrayController;

    impl TrayController {
        pub fn new(
            _rgba: Vec<u8>,
            _width: u32,
            _height: u32,
            _device_label: &str,
            _pinned_apps: &[PinnedTrayApp],
            _lang: crate::i18n::Language,
            _egui_ctx: egui::Context,
        ) -> Self {
            Self
        }

        pub fn set_window_hidden(&self, _hidden: bool) {}

        pub fn sync_state(
            &mut self,
            _device_label: &str,
            _pinned_apps: &[PinnedTrayApp],
            _runtime: TrayRuntimeSnapshot,
        ) {
        }

        pub fn poll_commands(&self) -> Vec<TrayCommand> {
            Vec::new()
        }
    }
}

pub use imp::TrayController;
