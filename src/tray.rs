#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum TrayCommand {
    OpenPhysicalMirror,
    /// Opens our custom borderless, Light/Dark theme-adapted Fluent tray menu near cursor `(x, y)` in physical pixels.
    OpenFluentMenu { x: f32, y: f32 },
}

#[cfg(windows)]
mod imp {
    use super::*;
    use tray_icon::{
        Icon as TrayRgbaIcon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder,
        TrayIconEvent,
    };

    pub struct TrayController {
        tray: Option<TrayIcon>,
        last_label: String,
    }

    impl TrayController {
        pub fn new(rgba: Vec<u8>, width: u32, height: u32, device_label: &str) -> Self {
            let mut ctrl = Self {
                tray: None,
                last_label: device_label.to_string(),
            };

            // Intentionally DO NOT attach a legacy Win32 gray popup menu!
            // Both Left-Click and Right-Click are delivered to Rust so Right-Click opens our
            // custom borderless, Light/Dark theme-adapted Fluent tray menu.
            if let Ok(icon) = TrayRgbaIcon::from_rgba(rgba, width, height) {
                if let Ok(tray) = TrayIconBuilder::new()
                    .with_tooltip(format!(
                        "Scrcpy Desk · {}（左键显示实体主屏 / 右键现代快捷菜单）",
                        device_label
                    ))
                    .with_icon(icon)
                    .build()
                {
                    ctrl.tray = Some(tray);
                }
            }
            ctrl
        }

        pub fn sync_tooltip(&mut self, device_label: &str) {
            if self.last_label == device_label {
                return;
            }
            self.last_label = device_label.to_string();
            if let Some(tray) = &self.tray {
                let _ = tray.set_tooltip(Some(format!(
                    "Scrcpy Desk · {}（左键显示实体主屏 / 右键菜单）",
                    device_label
                )));
            }
        }

        pub fn poll_commands(&self) -> Vec<TrayCommand> {
            let mut cmds = Vec::new();
            while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                match ev {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } => {
                        cmds.push(TrayCommand::OpenPhysicalMirror);
                    }
                    TrayIconEvent::Click {
                        button: MouseButton::Right,
                        button_state: MouseButtonState::Up,
                        position,
                        ..
                    } => {
                        cmds.push(TrayCommand::OpenFluentMenu {
                            x: position.x as f32,
                            y: position.y as f32,
                        });
                    }
                    _ => {}
                }
            }
            cmds
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub struct TrayController;

    impl TrayController {
        pub fn new(_rgba: Vec<u8>, _width: u32, _height: u32, _device_label: &str) -> Self {
            Self
        }

        pub fn sync_tooltip(&mut self, _device_label: &str) {}

        pub fn poll_commands(&self) -> Vec<TrayCommand> {
            Vec::new()
        }
    }
}

pub use imp::TrayController;
