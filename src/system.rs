use std::path::{Path, PathBuf};

#[cfg(windows)]
use crate::adb::make_silent_command;

/// Detects the primary display refresh rate in Hz (e.g. 60, 120, 144, 165, 240).
pub fn detect_monitor_max_fps() -> u32 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Gdi::{
            EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
        };
        unsafe {
            let mut dm: DEVMODEW = std::mem::zeroed();
            dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm) != 0 {
                if dm.dmDisplayFrequency >= 30 && dm.dmDisplayFrequency <= 1000 {
                    return dm.dmDisplayFrequency;
                }
            }
        }
        60
    }
    #[cfg(not(windows))]
    {
        144
    }
}

/// Prevents Windows from turning off the display or entering sleep while mirroring/using the app.
pub fn set_prevent_sleep(prevent: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
        };
        unsafe {
            let flags = if prevent {
                ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
            } else {
                ES_CONTINUOUS
            };
            SetThreadExecutionState(flags);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = prevent;
    }
}

/// Gracefully closes a running child process's visible top-level window via `WM_CLOSE`
/// so `scrcpy` cleanly releases Android audio & video streams (preventing the brief speaker sound burst).
pub fn close_process_window_gracefully(pid: u32) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
        };

        struct CloseState {
            target_pid: u32,
            sent: bool,
        }

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let state = &mut *(lparam as *mut CloseState);
            let mut win_pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut win_pid);
            if win_pid == state.target_pid && IsWindowVisible(hwnd) != 0 {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                state.sent = true;
            }
            1
        }

        let mut state = CloseState {
            target_pid: pid,
            sent: false,
        };
        unsafe {
            EnumWindows(Some(enum_proc), &mut state as *mut CloseState as LPARAM);
        }
        state.sent
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

/// Applies an app's RGBA icon to the visible top-level Win32 window belonging to `pid`
/// (both titlebar `ICON_SMALL` and taskbar/Alt-Tab `ICON_BIG`), replacing scrcpy's default icon.
/// Returns `(small_hicon, big_hicon)` as raw `usize` handles to be freed on session exit.
pub fn apply_process_window_icon_rgba(
    pid: u32,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Option<(usize, usize)> {
    #[cfg(windows)]
    {
        use image::{imageops::FilterType, ImageBuffer, ImageFormat, Rgba};
        use std::io::Cursor;
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateIconFromResourceEx, EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
            SendMessageW, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, WM_SETICON,
        };

        let src = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, rgba.to_vec())?;

        // Helper: resize to target square, apply subtle rounded corners if opaque, and encode as PNG
        let encode_icon_png = |size: u32| -> Option<Vec<u8>> {
            let mut resized = image::imageops::resize(&src, size, size, FilterType::Lanczos3);
            let r = (size as f32) * 0.22;
            let s = size as f32;
            for y in 0..size {
                for x in 0..size {
                    let fx = x as f32 + 0.5;
                    let fy = y as f32 + 0.5;
                    let dx = (r - fx).max(fx - (s - r)).max(0.0);
                    let dy = (r - fy).max(fy - (s - r)).max(0.0);
                    if dx > 0.0 && dy > 0.0 {
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist > r {
                            let cov = (r + 1.0 - dist).clamp(0.0, 1.0);
                            let px = resized.get_pixel_mut(x, y);
                            px[3] = ((px[3] as f32) * cov).round() as u8;
                        }
                    }
                }
            }
            let mut buf = Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(resized)
                .write_to(&mut buf, ImageFormat::Png)
                .ok()?;
            Some(buf.into_inner())
        };

        let png_small = encode_icon_png(32)?;
        let png_big = encode_icon_png(64)?;

        struct FindState {
            target_pid: u32,
            found: HWND,
        }
        unsafe extern "system" fn find_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let state = &mut *(lparam as *mut FindState);
            let mut win_pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut win_pid);
            if win_pid == state.target_pid && IsWindowVisible(hwnd) != 0 {
                state.found = hwnd;
                return 0;
            }
            1
        }

        let mut hwnd: HWND = std::ptr::null_mut();
        for _ in 0..100 {
            let mut state = FindState {
                target_pid: pid,
                found: std::ptr::null_mut(),
            };
            unsafe {
                EnumWindows(Some(find_proc), &mut state as *mut FindState as LPARAM);
            }
            if !state.found.is_null() {
                hwnd = state.found;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(90));
        }
        if hwnd.is_null() {
            return None;
        }

        // Wait briefly so SDL finishes its initial SDL_SetWindowIcon before we override it
        std::thread::sleep(std::time::Duration::from_millis(160));

        unsafe {
            let h_small = CreateIconFromResourceEx(
                png_small.as_ptr(),
                png_small.len() as u32,
                1,
                0x00030000,
                32,
                32,
                LR_DEFAULTCOLOR,
            );
            let h_big = CreateIconFromResourceEx(
                png_big.as_ptr(),
                png_big.len() as u32,
                1,
                0x00030000,
                64,
                64,
                LR_DEFAULTCOLOR,
            );
            if h_small.is_null() && h_big.is_null() {
                return None;
            }
            let send_icons = |target: HWND| {
                if !h_small.is_null() {
                    SendMessageW(target, WM_SETICON, ICON_SMALL as usize, h_small as isize);
                }
                if !h_big.is_null() {
                    SendMessageW(target, WM_SETICON, ICON_BIG as usize, h_big as isize);
                }
            };
            send_icons(hwnd);
            // Re-apply once after SDL's first frame resize settles
            std::thread::sleep(std::time::Duration::from_millis(550));
            if IsWindowVisible(hwnd) != 0 {
                send_icons(hwnd);
            }
            Some((h_small as usize, h_big as usize))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, width, height, rgba);
        None
    }
}

/// Frees Win32 `HICON` handles previously returned by `apply_process_window_icon_rgba`.
#[allow(dead_code)]
pub fn destroy_window_icons(handles: (usize, usize)) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
        unsafe {
            if handles.0 != 0 {
                DestroyIcon(handles.0 as HICON);
            }
            if handles.1 != 0 {
                DestroyIcon(handles.1 as HICON);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = handles;
    }
}

/// Synchronizes the Windows native titlebar dark mode & caption color (Windows 11+)
/// with our Material You light/dark theme surface so the window header blends seamlessly.
pub fn sync_main_window_titlebar_theme(is_dark: bool, r: u8, g: u8, b: u8) -> bool {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
        };

        struct DwmState {
            pid: u32,
            dark_val: i32,
            colorref: u32,
            applied: bool,
        }

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let state = &mut *(lparam as *mut DwmState);
            let mut win_pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut win_pid);
            if win_pid == state.pid && IsWindowVisible(hwnd) != 0 {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                    &state.dark_val as *const i32 as *const c_void,
                    std::mem::size_of::<i32>() as u32,
                );
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_CAPTION_COLOR as u32,
                    &state.colorref as *const u32 as *const c_void,
                    std::mem::size_of::<u32>() as u32,
                );
                state.applied = true;
            }
            1
        }

        let colorref: u32 = (r as u32) | ((g as u32) << 8) | ((b as u32) << 16);
        let mut state = DwmState {
            pid: std::process::id(),
            dark_val: if is_dark { 1 } else { 0 },
            colorref,
            applied: false,
        };
        unsafe {
            EnumWindows(Some(enum_proc), &mut state as *mut DwmState as LPARAM);
        }
        state.applied
    }
    #[cfg(not(windows))]
    {
        let _ = (is_dark, r, g, b);
        true
    }
}

/// Restores & focuses a hidden or minimized Windows window by its title (used by the background tray thread).
#[allow(dead_code)]
pub fn restore_window_by_title(title: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
        };
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = title;
    }
}

/// Returns true only for validated `http://` or `https://` web URLs.
pub fn is_safe_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// Opens a URL in the system default web browser after verifying its scheme.
pub fn open_url(url: &str) {
    let trimmed = url.trim();
    if !is_safe_http_url(trimmed) {
        return;
    }
    #[cfg(windows)]
    {
        let _ = make_silent_command(Path::new("rundll32.exe"))
            .args(["url.dll,FileProtocolHandler", trimmed])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(trimmed).spawn();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(trimmed).spawn();
    }
}

#[cfg(test)]
mod url_safety_tests {
    use super::is_safe_http_url;

    #[test]
    fn url_scheme_guard_allows_http_https_and_rejects_others() {
        assert!(is_safe_http_url("https://github.com/1hwsawf/scrcpy-desk"));
        assert!(is_safe_http_url("  http://localhost:8080/health  "));
        assert!(!is_safe_http_url("file:///C:/Windows/System32/cmd.exe"));
        assert!(!is_safe_http_url("javascript:alert(1)"));
        assert!(!is_safe_http_url("ms-msdt:/id"));
        assert!(!is_safe_http_url("https://example.com\ncalc.exe"));
    }
}

/// Quotes a single Windows command-line argument following CommandLineToArgvW rules.
#[allow(dead_code)]
pub fn quote_windows_shortcut_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.chars().any(|c| c == ' ' || c == '\t' || c == '"') {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut bs = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => bs += 1,
            '"' => {
                for _ in 0..(bs * 2 + 1) {
                    out.push('\\');
                }
                out.push('"');
                bs = 0;
            }
            _ => {
                for _ in 0..bs {
                    out.push('\\');
                }
                bs = 0;
                out.push(c);
            }
        }
    }
    for _ in 0..(bs * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

/// Creates a Windows desktop shortcut (`.lnk`) that directly launches the app via scrcpy.
pub fn create_desktop_shortcut(
    shortcut_title: &str,
    scrcpy_path: &Path,
    args: &[String],
) -> Result<PathBuf, String> {
    let desktop = directories::UserDirs::new()
        .and_then(|u| u.desktop_dir().map(|d| d.to_path_buf()))
        .ok_or_else(|| "无法定位桌面目录".to_string())?;

    let safe_name: String = shortcut_title
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let safe_name = safe_name.trim();
    let file_stem = if safe_name.is_empty() {
        "ScrcpyApp"
    } else {
        safe_name
    };

    #[cfg(windows)]
    {
        let lnk_path = desktop.join(format!("{}.lnk", file_stem));
        let self_exe = std::env::current_exe().unwrap_or_else(|_| scrcpy_path.to_path_buf());
        let target_str = self_exe.to_string_lossy().replace('\'', "''");
        let work_dir = scrcpy_path
            .parent()
            .map(|p| p.to_string_lossy().replace('\'', "''"))
            .unwrap_or_default();
        let lnk_str = lnk_path.to_string_lossy().replace('\'', "''");
        let icon_str = target_str.clone();

        let mut full_args = vec!["--launch-scrcpy".to_string()];
        full_args.extend(args.iter().cloned());
        let joined_args = full_args
            .iter()
            .map(|a| quote_windows_shortcut_arg(a))
            .collect::<Vec<_>>()
            .join(" ")
            .replace('\'', "''");

        // Target ScrcpyDesk.exe (GUI subsystem: zero flashing terminal) with WindowStyle = 1 (Normal foreground)
        let ps_script = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{lnk}'); \
             $s.TargetPath = '{target}'; \
             $s.Arguments = '{args}'; \
             $s.WorkingDirectory = '{wd}'; \
             $s.IconLocation = '{icon},0'; \
             $s.WindowStyle = 1; \
             $s.Save()",
            lnk = lnk_str,
            target = target_str,
            args = joined_args,
            wd = work_dir,
            icon = icon_str,
        );

        let out = make_silent_command(Path::new("powershell.exe"))
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_script])
            .output()
            .map_err(|e| format!("无法调用 PowerShell 创建快捷方式: {}", e))?;

        if out.status.success() {
            Ok(lnk_path)
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(format!("创建桌面快捷方式失败: {}", err))
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (scrcpy_path, args);
        Ok(desktop.join(format!("{}.desktop", file_stem)))
    }
}

/// Registers per-user `scrcpydesk://` URI protocol in HKCU (no admin required) so clicking a
/// native Windows Toast notification launches that app directly in a Virtual Display.
pub fn register_uri_protocol() {
    #[cfg(windows)]
    {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let exe_str = exe.to_string_lossy().replace('\'', "''");
        let ps = format!(
            "New-Item -Path 'HKCU:\\Software\\Classes\\scrcpydesk' -Force | Out-Null; \
             Set-ItemProperty -Path 'HKCU:\\Software\\Classes\\scrcpydesk' -Name '(Default)' -Value 'URL:Scrcpy Desk Protocol'; \
             Set-ItemProperty -Path 'HKCU:\\Software\\Classes\\scrcpydesk' -Name 'URL Protocol' -Value ''; \
             New-Item -Path 'HKCU:\\Software\\Classes\\scrcpydesk\\shell\\open\\command' -Force | Out-Null; \
             Set-ItemProperty -Path 'HKCU:\\Software\\Classes\\scrcpydesk\\shell\\open\\command' -Name '(Default)' -Value '\"{exe}\" --launch-uri \"%1\"'",
            exe = exe_str
        );
        let _ = make_silent_command(Path::new("powershell.exe"))
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .spawn();
    }
}

#[allow(dead_code)]
fn sanitize_and_escape_toast_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '\r' || c == '\n' || c.is_control() {
            out.push(' ');
        } else {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                '\'' => out.push_str("&apos;"),
                _ => out.push(c),
            }
        }
    }
    out
}

/// Builds sanitized Windows Toast XML safe for embedding inside PowerShell `@' ... '@` here-strings.
#[allow(dead_code)]
pub fn build_toast_xml(
    app_name: &str,
    title: &str,
    body: &str,
    serial: &str,
    package: &str,
) -> String {
    let launch_uri = format!(
        "scrcpydesk://vd?serial={}&pkg={}",
        url_encode(serial),
        url_encode(package)
    );
    let head = if title.is_empty() {
        app_name.to_string()
    } else {
        format!("{} · {}", app_name, title)
    };
    let text_body = if body.is_empty() {
        "点击此通知在虚拟显示器中打开应用".to_string()
    } else {
        format!("{}（点击打开虚拟屏）", body)
    };

    format!(
        "<toast activationType=\"protocol\" launch=\"{uri}\">\
         <visual><binding template=\"ToastGeneric\">\
         <text>{head}</text>\
         <text>{body}</text>\
         </binding></visual></toast>",
        uri = sanitize_and_escape_toast_xml(&launch_uri),
        head = sanitize_and_escape_toast_xml(&head),
        body = sanitize_and_escape_toast_xml(&text_body),
    )
}

/// Shows a clickable native Windows 10/11 Toast notification that opens the notifying app in a
/// Virtual Display when clicked (`scrcpydesk://vd?serial=...&pkg=...`).
pub fn show_clickable_windows_notification(
    app_name: &str,
    title: &str,
    body: &str,
    serial: &str,
    package: &str,
) {
    #[cfg(windows)]
    {
        let xml = build_toast_xml(app_name, title, body, serial, package);

        let ps = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
             [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null; \
             $doc = New-Object Windows.Data.Xml.Dom.XmlDocument; \
             $doc.LoadXml(@'\n{xml}\n'@); \
             $toast = [Windows.UI.Notifications.ToastNotification]::new($doc); \
             $notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\\WindowsPowerShell\\v1.0\\powershell.exe'); \
             $notifier.Show($toast)",
            xml = xml
        );

        let _ = make_silent_command(Path::new("powershell.exe"))
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = (app_name, title, body, serial, package);
    }
}

/// Parses a `scrcpydesk://vd?serial=...&pkg=...` URI passed via `--launch-uri`.
pub fn parse_launch_uri(uri: &str) -> Option<(String, String)> {
    let query = uri.split_once('?')?.1;
    let mut serial = String::new();
    let mut pkg = String::new();
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            let decoded = url_decode(v);
            match k {
                "serial" => serial = decoded,
                "pkg" => pkg = decoded,
                _ => {}
            }
        }
    }
    if serial.is_empty() || pkg.is_empty() {
        None
    } else {
        Some((serial, pkg))
    }
}

#[allow(dead_code)]
pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn url_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_launch_uri_with_mdns_serial() {
        let serial = "adb-a237edab-XekPXb._adb-tls-connect._tcp";
        let pkg = "tv.danmaku.bili";
        let uri = format!(
            "scrcpydesk://vd?serial={}&pkg={}",
            url_encode(serial),
            url_encode(pkg)
        );
        let (s, p) = parse_launch_uri(&uri).unwrap();
        assert_eq!(s, serial);
        assert_eq!(p, pkg);
    }

    #[test]
    fn toast_xml_strips_newlines_and_escapes_quotes() {
        let xml = build_toast_xml(
            "App'Name",
            "Hello\n'@World",
            "Line1\r\n<tag>&\"quote\"",
            "SER1",
            "com.example.app",
        );
        assert!(!xml.contains('\n'));
        assert!(!xml.contains('\r'));
        assert!(!xml.contains("'@"));
        assert!(xml.contains("&apos;"));
        assert!(xml.contains("&lt;tag&gt;&amp;&quot;quote&quot;"));
    }

    #[test]
    fn quotes_windows_shortcut_args_safely() {
        assert_eq!(quote_windows_shortcut_arg("--serial"), "--serial");
        assert_eq!(quote_windows_shortcut_arg(""), "\"\"");
        assert_eq!(quote_windows_shortcut_arg("hello world"), "\"hello world\"");
        assert_eq!(quote_windows_shortcut_arg("a\"b\\"), "\"a\\\"b\\\\\"");
        assert_eq!(
            quote_windows_shortcut_arg("C:\\Program Files\\scrcpy\\"),
            "\"C:\\Program Files\\scrcpy\\\\\""
        );
    }
}
