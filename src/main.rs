#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adb;
mod apk_icon;
mod app;
mod config;
mod i18n;
mod paths;
mod scrcpy;
mod system;
mod tray;
mod ui;

use app::{ActiveTab, ScrcpyDeskApp};
use config::{AppConfig, LaunchMode, ThemeMode};
use eframe::egui;

fn main() -> eframe::Result<()> {
    // Extract embedded minimal scrcpy v5.0.1 runtime on first launch (single-EXE release builds)
    let _ = paths::ensure_embedded_runtime();
    cleanup_stale_launch_logs();

    let args: Vec<String> = std::env::args().collect();

    // Protocol handler for clicking native Windows Toast notifications:
    // `ScrcpyDesk.exe --launch-uri "scrcpydesk://vd?serial=...&pkg=..."`
    if let Some(pos) = args.iter().position(|a| a == "--launch-uri") {
        if let Some(uri) = args.get(pos + 1) {
            handle_launch_uri_and_exit(uri);
            return Ok(());
        }
    }

    // Direct foreground launcher for desktop shortcuts (GUI subsystem: zero terminal flash, foreground window):
    // `ScrcpyDesk.exe --launch-scrcpy <scrcpy args...>`
    if let Some(pos) = args.iter().position(|a| a == "--launch-scrcpy") {
        let scrcpy_args = &args[pos + 1..];
        handle_launch_scrcpy_and_exit(scrcpy_args);
        return Ok(());
    }

    let demo_mode = args.iter().any(|a| a == "--demo");
    let start_drawer = args.iter().any(|a| a == "--drawer");
    let start_settings = args.iter().any(|a| a == "--tab-prefs" || a == "--settings");

    // Audit #6: Prevent duplicate Scrcpy Desk instances on Windows; focus existing window instead!
    #[cfg(windows)]
    let _single_instance_guard = if !demo_mode {
        match acquire_single_instance_lock() {
            Some(guard) => Some(guard),
            None => {
                system::restore_window_by_title("Scrcpy Desk");
                return Ok(());
            }
        }
    } else {
        None
    };

    let initial_theme = if args.iter().any(|a| a == "--dark") {
        Some(ThemeMode::Dark)
    } else if args.iter().any(|a| a == "--light") {
        Some(ThemeMode::Light)
    } else {
        None
    };
    let initial_tab = if args.iter().any(|a| a == "--tab-files" || a == "--files") {
        Some(ActiveTab::Files)
    } else if args.iter().any(|a| a == "--tab-wireless") {
        Some(ActiveTab::Wireless)
    } else {
        None
    };
    let initial_mode = if args.iter().any(|a| a == "--cam") {
        Some(LaunchMode::Camera)
    } else if args.iter().any(|a| a == "--vd") {
        Some(LaunchMode::VirtualDisplay)
    } else if args.iter().any(|a| a == "--phys") {
        Some(LaunchMode::Physical)
    } else {
        None
    };

    let (icon_rgba, icon_size) = build_icon_rgba();
    let window_icon = egui::IconData {
        rgba: icon_rgba.clone(),
        width: icon_size,
        height: icon_size,
    };

    // Phone-proportioned portrait window (420 x 880, ~1:2.1) or validated persisted desktop geometry
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Scrcpy Desk")
        .with_inner_size([420.0, 880.0])
        .with_min_inner_size([380.0, 720.0])
        .with_icon(window_icon);

    if let Some([w, h, x, y]) = AppConfig::load().window_bounds {
        if (380.0..=2600.0).contains(&w)
            && (720.0..=1800.0).contains(&h)
            && (-2000.0..=4000.0).contains(&x)
            && (-1000.0..=3000.0).contains(&y)
        {
            viewport = viewport.with_inner_size([w, h]).with_position([x, y]);
        }
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Scrcpy Desk",
        native_options,
        Box::new(move |cc| {
            let mut app = ScrcpyDeskApp::new(
                cc,
                icon_rgba,
                icon_size,
                demo_mode,
                initial_theme,
                initial_tab,
                initial_mode,
            );
            if start_drawer {
                app.app_drawer_open = true;
                app.app_drawer_anim = 1.0;
            }
            if start_settings {
                app.settings_open = true;
                app.settings_open_linear = 1.0;
                app.settings_anim = 1.0;
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(windows)]
struct SingleInstanceGuard(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn acquire_single_instance_lock() -> Option<SingleInstanceGuard> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = "Local\\ScrcpyDeskSingleInstance"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if handle.is_null() {
            return Some(SingleInstanceGuard(std::ptr::null_mut()));
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            return None;
        }
        Some(SingleInstanceGuard(handle))
    }
}

/// Invoked when the user clicks a native Windows phone notification toast.
fn handle_launch_uri_and_exit(uri: &str) {
    let Some((serial, pkg)) = system::parse_launch_uri(uri) else {
        return;
    };
    let cfg = AppConfig::load();
    let scrcpy_path = cfg.resolved_scrcpy_path();
    let adb_path = cfg.resolved_adb_path();
    adb::ensure_screen_awake(&adb_path, &serial);

    let app_ov = cfg.app_overrides.get(&pkg);
    let dev_name = cfg
        .device_aliases
        .get(&serial)
        .cloned()
        .unwrap_or_else(|| "Android".to_string());
    let app_name = cfg
        .pinned_tray_apps
        .iter()
        .find(|p| p.package == pkg)
        .map(|p| p.name.clone())
        .unwrap_or_else(|| pkg.rsplit('.').next().unwrap_or(&pkg).to_string());

    let scrcpy_args = scrcpy::build_scrcpy_args_with_lang(
        &serial,
        &dev_name,
        LaunchMode::VirtualDisplay,
        &cfg.mirror,
        &cfg.virtual_display,
        &cfg.camera,
        app_ov,
        Some((&pkg, &app_name)),
        false,
        cfg.language,
    );

    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
    }

    let mut cmd = adb::make_silent_command(&scrcpy_path);
    cmd.args(&scrcpy_args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if adb_path.is_file() {
        cmd.env("ADB", &adb_path);
    }
    if let Some(parent) = scrcpy_path.parent() {
        if parent.is_dir() {
            cmd.current_dir(parent);
            let server = parent.join("scrcpy-server");
            if server.is_file() {
                cmd.env("SCRCPY_SERVER_PATH", &server);
            }
            if let Ok(existing_path) = std::env::var("PATH") {
                let sep = if cfg!(windows) { ";" } else { ":" };
                cmd.env("PATH", format!("{}{}{}", parent.display(), sep, existing_path));
            } else {
                cmd.env("PATH", parent);
            }
        }
    }
    let _ = cmd.spawn();
}

/// Invoked when the user double-clicks a created desktop shortcut (`.lnk`).
/// Spawns `scrcpy.exe` silently (no terminal window) while granting foreground activation.
fn handle_launch_scrcpy_and_exit(scrcpy_args: &[String]) {
    let cfg = AppConfig::load();
    let scrcpy_path = cfg.resolved_scrcpy_path();
    let adb_path = cfg.resolved_adb_path();

    // Wake phone screen if `--serial <s...>` is passed
    if let Some(pos) = scrcpy_args.iter().position(|a| a == "--serial") {
        if let Some(serial) = scrcpy_args.get(pos + 1) {
            adb::ensure_screen_awake(&adb_path, serial);
        }
    }

    #[cfg(windows)]
    unsafe {
        // ASFW_ANY (-1 as u32): allow the spawned scrcpy SDL window to come directly to the foreground
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
    }

    let log_path = std::env::temp_dir().join(format!("scrcpy_desk_launch_{}.log", std::process::id()));
    let stderr_stdio = std::fs::File::create(&log_path)
        .map(std::process::Stdio::from)
        .unwrap_or_else(|_| std::process::Stdio::null());

    let mut cmd = adb::make_silent_command(&scrcpy_path);
    cmd.args(scrcpy_args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(stderr_stdio);
    if adb_path.is_file() {
        cmd.env("ADB", &adb_path);
    }
    if let Some(parent) = scrcpy_path.parent() {
        if parent.is_dir() {
            cmd.current_dir(parent);
            let server = parent.join("scrcpy-server");
            if server.is_file() {
                cmd.env("SCRCPY_SERVER_PATH", &server);
            }
            if let Ok(existing_path) = std::env::var("PATH") {
                let sep = if cfg!(windows) { ";" } else { ":" };
                cmd.env("PATH", format!("{}{}{}", parent.display(), sep, existing_path));
            } else {
                cmd.env("PATH", parent);
            }
        }
    }

    match cmd.spawn() {
        Ok(mut child) => {
            // Monitor briefly (2.2s) for immediate startup failure (e.g. device offline / disconnected)
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(2200);
            while std::time::Instant::now() < deadline {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        if !status.success() {
                            let err_buf = std::fs::read_to_string(&log_path).unwrap_or_default();
                            let detail = err_buf
                                .lines()
                                .rev()
                                .find(|l| !l.trim().is_empty())
                                .unwrap_or("请确认手机已连接且开启 USB/无线调试");
                            show_shortcut_error_dialog(&format!(
                                "无法启动应用投屏：\n{}\n\n请检查手机是否已通过 USB 或无线 ADB 连接。",
                                detail.trim()
                            ));
                        }
                        let _ = std::fs::remove_file(&log_path);
                        return;
                    }
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(80)),
                    Err(_) => {
                        let _ = std::fs::remove_file(&log_path);
                        return;
                    }
                }
            }
            drop(cmd);
            let _ = std::fs::remove_file(&log_path);
        }
        Err(e) => {
            let _ = std::fs::remove_file(&log_path);
            show_shortcut_error_dialog(&format!("无法启动 scrcpy：{}", e));
        }
    }
}

fn cleanup_stale_launch_logs() {
    let dir = std::env::temp_dir();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let max_age = std::time::Duration::from_secs(3600);
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with("scrcpy_desk_launch_") && name.ends_with(".log") {
            let expired = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map(|age| age > max_age)
                .unwrap_or(false);
            if expired {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

fn show_shortcut_error_dialog(message: &str) {
    #[cfg(windows)]
    unsafe {
        let title: Vec<u16> = "Scrcpy Desk 快捷方式启动失败"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let body: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            windows_sys::Win32::UI::WindowsAndMessaging::MB_OK
                | windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
        );
    }
    #[cfg(not(windows))]
    {
        eprintln!("Scrcpy Desk shortcut error: {}", message);
    }
}

/// Generates a crisp 64x64 RGBA icon used for both the app window and Windows System Tray.
fn build_icon_rgba() -> (Vec<u8>, u32) {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;

            let dx = (fx - 32.0).abs() - 17.0;
            let dy = (fy - 32.0).abs() - 17.0;
            let dist = (dx.max(0.0).hypot(dy.max(0.0))) + dx.max(dy).min(0.0) - 15.0;

            if dist <= 0.5 {
                let alpha = ((0.5 - dist).clamp(0.0, 1.0) * 255.0) as u8;
                let (mut r, mut g, mut b) = (0x1Du8, 0x4Eu8, 0xD8u8);

                let grad = ((64.0 - fy) / 64.0) * 18.0;
                r = (r as f32 + grad * 0.6).min(255.0) as u8;
                g = (g as f32 + grad * 0.9).min(255.0) as u8;
                b = (b as f32 + grad).min(255.0) as u8;

                let in_outer = (12.0..=40.0).contains(&fx) && (14.0..=50.0).contains(&fy);
                let in_inner = (16.5..=35.5).contains(&fx) && (18.5..=45.5).contains(&fy);
                if in_outer && !in_inner {
                    r = 255;
                    g = 255;
                    b = 255;
                }

                let in_mirror = (30.0..=52.0).contains(&fx) && (20.0..=46.0).contains(&fy);
                let in_mirror_border = (28.0..=54.0).contains(&fx) && (18.0..=48.0).contains(&fy);
                if in_mirror {
                    r = 219;
                    g = 234;
                    b = 254;
                } else if in_mirror_border {
                    r = 0x1D;
                    g = 0x4E;
                    b = 0xD8;
                }

                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = alpha;
            }
        }
    }

    (rgba, size)
}
