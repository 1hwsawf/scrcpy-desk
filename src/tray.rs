use crate::config::PinnedTrayApp;

#[derive(Debug, Clone)]
pub enum TrayCommand {
    OpenPhysicalMirror,
    LaunchVirtualApp(String),
    WakeScreen,
    SleepScreen,
    ShowMainWindow,
    QuitApp,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::collections::HashMap;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon as TrayRgbaIcon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct TrayController {
        tray: Option<TrayIcon>,
        id_map: HashMap<String, TrayCommand>,
        last_signature: String,
    }

    impl TrayController {
        pub fn new(rgba: Vec<u8>, width: u32, height: u32, pinned: &[PinnedTrayApp], device_label: &str) -> Self {
            let mut ctrl = Self {
                tray: None,
                id_map: HashMap::new(),
                last_signature: String::new(),
            };
            let (menu, map) = build_menu(pinned, device_label);
            ctrl.id_map = map;
            ctrl.last_signature = signature_of(pinned, device_label);

            if let Ok(icon) = TrayRgbaIcon::from_rgba(rgba, width, height) {
                if let Ok(tray) = TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_tooltip("Scrcpy Desk — 左键显示主屏 / 右键虚拟屏与控制")
                    .with_icon(icon)
                    .with_menu_on_left_click(false)
                    .build()
                {
                    ctrl.tray = Some(tray);
                }
            }
            ctrl
        }

        pub fn sync_menu(&mut self, pinned: &[PinnedTrayApp], device_label: &str) {
            let sig = signature_of(pinned, device_label);
            if sig == self.last_signature {
                return;
            }
            self.last_signature = sig;
            if let Some(tray) = &self.tray {
                let (menu, map) = build_menu(pinned, device_label);
                self.id_map = map;
                tray.set_menu(Some(Box::new(menu)));
                let _ = tray.set_tooltip(Some(format!(
                    "Scrcpy Desk · {}（左键显示主屏 / 右键菜单）",
                    device_label
                )));
            }
        }

        pub fn poll_commands(&self) -> Vec<TrayCommand> {
            let mut cmds = Vec::new();
            while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = ev
                {
                    cmds.push(TrayCommand::OpenPhysicalMirror);
                }
            }
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                if let Some(cmd) = self.id_map.get(ev.id.0.as_str()) {
                    cmds.push(cmd.clone());
                }
            }
            cmds
        }
    }

    fn signature_of(pinned: &[PinnedTrayApp], device_label: &str) -> String {
        let mut s = device_label.to_string();
        for app in pinned {
            s.push('|');
            s.push_str(&app.package);
            s.push(':');
            s.push_str(&app.name);
        }
        s
    }

    fn build_menu(
        pinned: &[PinnedTrayApp],
        device_label: &str,
    ) -> (Menu, HashMap<String, TrayCommand>) {
        let menu = Menu::new();
        let mut map = HashMap::new();

        let primary = MenuItem::new(
            format!("显示实体主屏（{}）", device_label),
            true,
            None,
        );
        map.insert(primary.id().0.clone(), TrayCommand::OpenPhysicalMirror);
        let _ = menu.append(&primary);

        let _ = menu.append(&PredefinedMenuItem::separator());

        if !pinned.is_empty() {
            for app in pinned.iter().take(10) {
                let item = MenuItem::new(
                    format!("虚拟屏启动：{}", app.name),
                    true,
                    None,
                );
                map.insert(
                    item.id().0.clone(),
                    TrayCommand::LaunchVirtualApp(app.package.clone()),
                );
                let _ = menu.append(&item);
            }
            let _ = menu.append(&PredefinedMenuItem::separator());
        }

        let wake = MenuItem::new("唤醒手机屏幕", true, None);
        map.insert(wake.id().0.clone(), TrayCommand::WakeScreen);
        let _ = menu.append(&wake);

        let sleep = MenuItem::new("关闭手机屏幕", true, None);
        map.insert(sleep.id().0.clone(), TrayCommand::SleepScreen);
        let _ = menu.append(&sleep);

        let _ = menu.append(&PredefinedMenuItem::separator());

        let show = MenuItem::new("显示 Scrcpy Desk 主窗口", true, None);
        map.insert(show.id().0.clone(), TrayCommand::ShowMainWindow);
        let _ = menu.append(&show);

        let quit = MenuItem::new("退出 Scrcpy Desk", true, None);
        map.insert(quit.id().0.clone(), TrayCommand::QuitApp);
        let _ = menu.append(&quit);

        (menu, map)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub struct TrayController;

    impl TrayController {
        pub fn new(_rgba: Vec<u8>, _width: u32, _height: u32, _pinned: &[PinnedTrayApp], _device_label: &str) -> Self {
            Self
        }

        pub fn sync_menu(&mut self, _pinned: &[PinnedTrayApp], _device_label: &str) {}

        pub fn poll_commands(&self) -> Vec<TrayCommand> {
            Vec::new()
        }
    }
}

pub use imp::TrayController;
