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

/// Captures the visible top-level window position `(x, y)` and client size `(width, height)` for a running child PID.
/// Used to remember every Virtual Display and per-app scrcpy window's exact size & position.
pub fn find_process_window_rect(pid: u32) -> Option<crate::config::SavedWindowRect> {
    #[cfg(windows)]
    {
        use crate::config::SavedWindowRect;
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetClientRect, GetWindowRect, GetWindowThreadProcessId, IsIconic,
            IsWindowVisible,
        };

        struct SearchState {
            target_pid: u32,
            found: Option<SavedWindowRect>,
        }

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let state = &mut *(lparam as *mut SearchState);
            let mut win_pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut win_pid);
            if win_pid != state.target_pid {
                return 1;
            }
            if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                return 1;
            }
            let mut wr: RECT = std::mem::zeroed();
            let mut cr: RECT = std::mem::zeroed();
            if GetWindowRect(hwnd, &mut wr) != 0 && GetClientRect(hwnd, &mut cr) != 0 {
                let cw = (cr.right - cr.left).max(0) as u32;
                let ch = (cr.bottom - cr.top).max(0) as u32;
                if cw >= 200 && ch >= 200 {
                    state.found = Some(SavedWindowRect {
                        x: wr.left,
                        y: wr.top,
                        width: cw,
                        height: ch,
                    });
                    return 0; // Stop enumeration
                }
            }
            1
        }

        let mut state = SearchState {
            target_pid: pid,
            found: None,
        };
        unsafe {
            EnumWindows(Some(enum_proc), &mut state as *mut SearchState as LPARAM);
        }
        state.found
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// Restores & focuses a hidden or minimized Windows window by its title (used by the background tray thread).
#[allow(dead_code)]
pub fn restore_window_by_title(title: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
        };
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = title;
    }
}

/// Opens a URL in the system default web browser.
pub fn open_url(url: &str) {
    #[cfg(windows)]
    {
        let _ = make_silent_command(Path::new("rundll32.exe"))
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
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
        let target_str = scrcpy_path.to_string_lossy().replace('\'', "''");
        let work_dir = scrcpy_path
            .parent()
            .map(|p| p.to_string_lossy().replace('\'', "''"))
            .unwrap_or_default();
        let lnk_str = lnk_path.to_string_lossy().replace('\'', "''");
        let icon_str = std::env::current_exe()
            .map(|p| p.to_string_lossy().replace('\'', "''"))
            .unwrap_or_else(|_| target_str.clone());

        let joined_args = args
            .iter()
            .map(|a| {
                if a.contains(' ') {
                    format!("\"{}\"", a.replace('"', "\\\""))
                } else {
                    a.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
            .replace('\'', "''");

        // WindowStyle 7 = Minimized console so no flashing terminal appears when double-clicking shortcut
        let ps_script = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{lnk}'); \
             $s.TargetPath = '{target}'; \
             $s.Arguments = '{args}'; \
             $s.WorkingDirectory = '{wd}'; \
             $s.IconLocation = '{icon},0'; \
             $s.WindowStyle = 7; \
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
        let launch_uri = format!(
            "scrcpydesk://vd?serial={}&pkg={}",
            url_encode(serial),
            url_encode(package)
        );
        let xml_escape = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
                .replace('\'', "&apos;")
        };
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

        let xml = format!(
            "<toast activationType=\"protocol\" launch=\"{uri}\">\
             <visual><binding template=\"ToastGeneric\">\
             <text>{head}</text>\
             <text>{body}</text>\
             </binding></visual></toast>",
            uri = xml_escape(&launch_uri),
            head = xml_escape(&head),
            body = xml_escape(&text_body),
        );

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
}
