use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::adb::{self, make_silent_command, sanitize_filename};
use crate::config::{FrameGenMode, LaunchMode, MirrorOptions, PerAppOverride, VirtualDisplayOptions};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidAppInfo {
    pub name: String,
    pub package: String,
    pub is_system: bool,
}

#[derive(Debug, Clone)]
pub enum ScrcpyEvent {
    LogLine { serial: String, line: String },
}

pub struct MirrorSession {
    pub serial: String,
    pub device_name: String,
    pub mode: LaunchMode,
    pub recording_path: Option<PathBuf>,
    pub started_at: Instant,
    pub last_error: Arc<Mutex<Option<String>>>,
    child: Child,
}

pub struct ExitedSession {
    pub serial: String,
    pub device_name: String,
    pub mode: LaunchMode,
    pub recording_path: Option<PathBuf>,
    pub success: bool,
    pub code: Option<i32>,
    pub last_error: Option<String>,
}

pub struct ScrcpyManager {
    sessions: HashMap<String, MirrorSession>,
}

impl Default for ScrcpyManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrcpyManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    pub fn is_running(&self, serial: &str) -> bool {
        self.sessions.contains_key(serial)
    }

    pub fn running_mode(&self, serial: &str) -> Option<LaunchMode> {
        self.sessions.get(serial).map(|s| s.mode)
    }

    pub fn is_recording(&self, serial: &str) -> bool {
        self.sessions
            .get(serial)
            .and_then(|s| s.recording_path.as_ref())
            .is_some()
    }

    pub fn active_count(&self) -> usize {
        self.sessions.len()
    }

    pub fn session_duration_secs(&self, serial: &str) -> Option<u64> {
        self.sessions
            .get(serial)
            .map(|s| s.started_at.elapsed().as_secs())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_session(
        &mut self,
        scrcpy_path: &Path,
        adb_path: &Path,
        serial: &str,
        device_name: &str,
        mode: LaunchMode,
        options: &MirrorOptions,
        vd_options: &VirtualDisplayOptions,
        app_override: Option<&PerAppOverride>,
        start_app_override: Option<(&str, &str)>, // (package, display_name)
        record_dir: Option<&Path>,
        event_tx: Sender<ScrcpyEvent>,
    ) -> Result<(Option<PathBuf>, String), String> {
        // Allow multiple independent virtual display windows per device by using a unique session key!
        let session_key = if let Some((pkg, _)) = start_app_override {
            format!("{}::vd::{}", serial, pkg)
        } else if mode == LaunchMode::VirtualDisplay {
            format!("{}::vd::desktop", serial)
        } else {
            serial.to_string()
        };

        if self.sessions.contains_key(&session_key) {
            return Err("该投屏或应用窗口已在运行中".to_string());
        }

        let recording_path = if let Some(dir) = record_dir {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("无法创建录屏目录: {}", e))?;
            let ext = if options.record_format == "mkv" {
                "mkv"
            } else {
                "mp4"
            };
            let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
            let prefix = if mode == LaunchMode::VirtualDisplay {
                "vdisplay"
            } else {
                "record"
            };
            let file = format!("{}_{}_{}.{}", prefix, sanitize_filename(device_name), ts, ext);
            Some(dir.join(file))
        } else {
            None
        };

        let args = build_scrcpy_args(
            serial,
            device_name,
            mode,
            options,
            vd_options,
            app_override,
            start_app_override,
            recording_path.as_deref(),
        );
        let cmd_preview = format_args_line(scrcpy_path, &args);

        let mut cmd = prepare_scrcpy_command(scrcpy_path, adb_path);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("无法启动 scrcpy ({}): {}", scrcpy_path.display(), e))?;

        let last_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

        if let Some(stderr) = child.stderr.take() {
            let tx = event_tx.clone();
            let s = serial.to_string();
            let err_slot = Arc::clone(&last_error);
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim().to_string();
                    if !trimmed.is_empty() {
                        if trimmed.contains("ERROR")
                            || trimmed.contains("error:")
                            || trimmed.contains("Could not")
                            || trimmed.contains("failed")
                        {
                            if let Ok(mut guard) = err_slot.lock() {
                                *guard = Some(trimmed.clone());
                            }
                        }
                        let _ = tx.send(ScrcpyEvent::LogLine {
                            serial: s.clone(),
                            line: trimmed,
                        });
                    }
                }
            });
        }

        if let Some(stdout) = child.stdout.take() {
            let tx = event_tx;
            let s = serial.to_string();
            let err_slot = Arc::clone(&last_error);
            std::thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim().to_string();
                    if !trimmed.is_empty() {
                        if trimmed.contains("ERROR:") {
                            if let Ok(mut guard) = err_slot.lock() {
                                *guard = Some(trimmed.clone());
                            }
                        }
                        let _ = tx.send(ScrcpyEvent::LogLine {
                            serial: s.clone(),
                            line: trimmed,
                        });
                    }
                }
            });
        }

        self.sessions.insert(
            session_key,
            MirrorSession {
                serial: serial.to_string(),
                device_name: device_name.to_string(),
                mode,
                recording_path: recording_path.clone(),
                started_at: Instant::now(),
                last_error,
                child,
            },
        );

        Ok((recording_path, cmd_preview))
    }

    /// Stops all sessions associated with `serial`.
    pub fn stop_mirror(&mut self, serial: &str) -> Option<(LaunchMode, Option<PathBuf>)> {
        let matching: Vec<String> = self
            .sessions
            .iter()
            .filter(|(_, s)| s.serial == serial)
            .map(|(k, _)| k.clone())
            .collect();
        let mut last = None;
        for key in matching {
            if let Some(mut session) = self.sessions.remove(&key) {
                let _ = session.child.kill();
                let _ = session.child.wait();
                last = Some((session.mode, session.recording_path));
            }
        }
        last
    }

    pub fn is_any_running_for(&self, serial: &str) -> bool {
        self.sessions.values().any(|s| s.serial == serial)
    }

    pub fn stop_all(&mut self) {
        let keys: Vec<String> = self.sessions.keys().cloned().collect();
        for key in keys {
            if let Some(mut session) = self.sessions.remove(&key) {
                let _ = session.child.kill();
                let _ = session.child.wait();
            }
        }
    }

    pub fn poll_exited(&mut self) -> Vec<ExitedSession> {
        let mut finished = Vec::new();
        let keys: Vec<String> = self.sessions.keys().cloned().collect();
        for key in keys {
            if let Some(session) = self.sessions.get_mut(&key) {
                if let Ok(Some(status)) = session.child.try_wait() {
                    if let Some(removed) = self.sessions.remove(&key) {
                        let last_err = removed.last_error.lock().ok().and_then(|g| g.clone());
                        finished.push(ExitedSession {
                            serial: removed.serial,
                            device_name: removed.device_name,
                            mode: removed.mode,
                            recording_path: removed.recording_path,
                            success: status.success(),
                            code: status.code(),
                            last_error: last_err,
                        });
                    }
                }
            }
        }
        finished
    }
}

impl Drop for ScrcpyManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn prepare_scrcpy_command(scrcpy_path: &Path, adb_path: &Path) -> std::process::Command {
    let mut cmd = make_silent_command(scrcpy_path);
    if adb_path.is_file() {
        cmd.env("ADB", adb_path);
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
            }
        }
    }
    cmd
}

/// Fetches real localized (Chinese) app names & package names via `scrcpy --list-apps`,
/// falling back to `adb pm list packages -3` if needed.
pub fn list_device_apps(
    scrcpy_path: &Path,
    adb_path: &Path,
    serial: &str,
) -> Result<Vec<AndroidAppInfo>, String> {
    let out = prepare_scrcpy_command(scrcpy_path, adb_path)
        .args(["--serial", serial, "--list-apps"])
        .output();

    if let Ok(output) = out {
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let parsed = parse_list_apps_output(&combined);
        if !parsed.is_empty() {
            return Ok(parsed);
        }
    }

    // Fallback to ADB package list
    let pkgs = adb::list_installed_packages(adb_path, serial)?;
    Ok(pkgs
        .into_iter()
        .map(|pkg| {
            let short = pkg.rsplit('.').next().unwrap_or(&pkg).to_string();
            AndroidAppInfo {
                name: short,
                package: pkg,
                is_system: false,
            }
        })
        .collect())
}

/// Parses `scrcpy --list-apps` lines such as:
/// ` * 微信                             com.tencent.mm`
/// ` - 系统设置                         com.android.settings`
pub fn parse_list_apps_output(output: &str) -> Vec<AndroidAppInfo> {
    let mut apps = Vec::new();
    for raw_line in output.lines() {
        let trimmed = raw_line.trim();
        let (is_system, rest) = if let Some(r) = trimmed.strip_prefix("* ") {
            (true, r.trim())
        } else if let Some(r) = trimmed.strip_prefix("- ") {
            (false, r.trim())
        } else {
            continue;
        };

        // Last whitespace-separated token is always the Android package name (contains '.')
        let Some(last_ws) = rest.rfind(char::is_whitespace) else {
            continue;
        };
        let pkg = rest[last_ws..].trim();
        let name = rest[..last_ws].trim();
        if pkg.contains('.') && !name.is_empty() {
            apps.push(AndroidAppInfo {
                name: name.to_string(),
                package: pkg.to_string(),
                is_system,
            });
        }
    }

    // User apps first, then alphabetical by display name
    apps.sort_by(|a, b| {
        a.is_system
            .cmp(&b.is_system)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    apps.dedup_by(|a, b| a.package == b.package);
    apps
}

pub fn check_version(scrcpy_path: &Path) -> Result<String, String> {
    let output = make_silent_command(scrcpy_path)
        .arg("--version")
        .output()
        .map_err(|e| format!("无法执行 scrcpy ({}): {}", scrcpy_path.display(), e))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let first = stdout.lines().next().unwrap_or("").trim().to_string();
    if output.status.success() && !first.is_empty() {
        Ok(first)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            "无法获取 scrcpy 版本".to_string()
        } else {
            stderr
        })
    }
}

/// Builds verified scrcpy v5.0.1 CLI arguments for Physical Screen, Virtual Display,
/// per-app overrides, unlimited max FPS, hardware decoding, and D3D12/Vulkan rendering.
#[allow(clippy::too_many_arguments)]
pub fn build_scrcpy_args(
    serial: &str,
    device_name: &str,
    mode: LaunchMode,
    options: &MirrorOptions,
    vd: &VirtualDisplayOptions,
    app_override: Option<&PerAppOverride>,
    start_app_override: Option<(&str, &str)>,
    record_path: Option<&Path>,
) -> Vec<String> {
    let mut args = Vec::new();

    if !serial.is_empty() {
        args.push("--serial".to_string());
        args.push(serial.to_string());
    }

    let eff_vd_preset = app_override.map(|o| o.vd_preset).unwrap_or(vd.preset);
    let eff_vd_w = app_override.map(|o| o.custom_width).unwrap_or(vd.custom_width);
    let eff_vd_h = app_override.map(|o| o.custom_height).unwrap_or(vd.custom_height);
    let eff_vd_dpi = app_override.map(|o| o.custom_dpi).unwrap_or(vd.custom_dpi);
    let eff_flex = app_override.map(|o| o.flex_display).unwrap_or(vd.flex_display);
    let eff_bitrate = app_override
        .map(|o| o.video_bit_rate_mbps)
        .unwrap_or(options.video_bit_rate_mbps);
    let eff_max_fps = app_override.map(|o| o.max_fps).unwrap_or(options.max_fps);
    let eff_audio = app_override
        .map(|o| o.enable_audio)
        .unwrap_or(options.enable_audio);
    let eff_top = app_override
        .map(|o| o.always_on_top)
        .unwrap_or(options.always_on_top);

    if mode == LaunchMode::VirtualDisplay {
        if let Some(spec) = eff_vd_preset.scrcpy_spec(eff_vd_w, eff_vd_h, eff_vd_dpi) {
            args.push(format!("--new-display={}", spec));
        } else {
            args.push("--new-display".to_string());
        }
        if eff_flex {
            args.push("--flex-display".to_string());
        }
        if vd.ime_local {
            args.push("--display-ime-policy=local".to_string());
        }
        if vd.keep_content_on_close {
            args.push("--no-vd-destroy-content".to_string());
        }
        if vd.no_system_decorations {
            args.push("--no-vd-system-decorations".to_string());
        }
        if vd.keep_active {
            args.push("--keep-active".to_string());
        }
    }

    let start_pkg = start_app_override
        .map(|(pkg, _)| pkg.trim())
        .filter(|p| !p.is_empty())
        .or_else(|| {
            let p = vd.start_app.trim();
            if mode == LaunchMode::VirtualDisplay && !p.is_empty() {
                Some(p)
            } else {
                None
            }
        });
    if let Some(pkg) = start_pkg {
        args.push(format!("--start-app={}", pkg));
    }

    if options.no_video && mode == LaunchMode::Physical {
        args.push("--no-video".to_string());
    } else {
        if mode == LaunchMode::Physical && options.max_size > 0 {
            args.push(format!("--max-size={}", options.max_size));
        }
        if eff_bitrate > 0 {
            args.push(format!("--video-bit-rate={}M", eff_bitrate));
        }
        // Only pass --max-fps if user explicitly chose a cap; 0 = unlimited (monitor max!)
        if eff_max_fps > 0 {
            args.push(format!("--max-fps={}", eff_max_fps));
        }
        if !options.video_codec.is_empty() && options.video_codec != "h264" {
            args.push(format!("--video-codec={}", options.video_codec));
        }
        if !options.hwdec.is_empty() && options.hwdec != "auto" {
            args.push(format!("--hwdec={}", options.hwdec));
        }
        let eff_driver = if options.frame_gen_mode != FrameGenMode::Off
            && (options.render_driver.is_empty() || options.render_driver == "auto")
        {
            "direct3d12"
        } else {
            options.render_driver.as_str()
        };
        if !eff_driver.is_empty() && eff_driver != "auto" {
            args.push(format!("--render-driver={}", eff_driver));
        }
        let eff_buf = if options.frame_gen_mode == FrameGenMode::ZeroLatency {
            0
        } else {
            options.video_buffer_ms
        };
        if eff_buf > 0 {
            args.push(format!("--video-buffer={}", eff_buf));
        }
        if !options.orientation.is_empty() && options.orientation != "auto" {
            args.push(format!("--orientation={}", options.orientation));
        }
    }

    if !eff_audio {
        args.push("--no-audio".to_string());
    } else {
        if !options.audio_source.is_empty() && options.audio_source != "output" {
            args.push(format!("--audio-source={}", options.audio_source));
        }
        if !options.audio_codec.is_empty() && options.audio_codec != "opus" {
            args.push(format!("--audio-codec={}", options.audio_codec));
        }
        if options.audio_bit_rate_kbps > 0 && options.audio_bit_rate_kbps != 128 {
            args.push(format!("--audio-bit-rate={}K", options.audio_bit_rate_kbps));
        }
    }

    if eff_top {
        args.push("--always-on-top".to_string());
    }
    if options.window_borderless {
        args.push("--window-borderless".to_string());
    }
    if options.fullscreen {
        args.push("--fullscreen".to_string());
    }
    if mode == LaunchMode::Physical {
        if options.turn_screen_off {
            args.push("--turn-screen-off".to_string());
        }
        if options.stay_awake {
            args.push("--stay-awake".to_string());
        }
        if options.power_off_on_close {
            args.push("--power-off-on-close".to_string());
        }
    }
    if options.show_touches {
        args.push("--show-touches".to_string());
    }
    if options.disable_screensaver || options.prevent_pc_sleep {
        args.push("--disable-screensaver".to_string());
    }
    if options.no_control {
        args.push("--no-control".to_string());
    }

    let title = if let Some((_, app_name)) = start_app_override {
        format!("{} - {}", app_name, device_name)
    } else if !options.custom_window_title.trim().is_empty() {
        options.custom_window_title.trim().to_string()
    } else if !device_name.is_empty() {
        if mode == LaunchMode::VirtualDisplay {
            format!("{} [虚拟显示器]", device_name)
        } else {
            format!("{} - Scrcpy Desk", device_name)
        }
    } else {
        String::new()
    };
    if !title.is_empty() {
        args.push("--window-title".to_string());
        args.push(title);
    }

    if let Some(rec) = record_path {
        args.push("--record".to_string());
        args.push(rec.to_string_lossy().to_string());
    }

    args
}

pub fn format_args_line(bin: &Path, args: &[String]) -> String {
    let mut parts = vec![bin.file_name().unwrap_or_default().to_string_lossy().to_string()];
    for arg in args {
        if arg.contains(' ') {
            parts.push(format!("\"{}\"", arg));
        } else {
            parts.push(arg.clone());
        }
    }
    parts.join(" ")
}

pub fn format_command_preview(
    mode: LaunchMode,
    options: &MirrorOptions,
    vd: &VirtualDisplayOptions,
) -> String {
    let args = build_scrcpy_args("<serial>", "Device", mode, options, vd, None, None, None);
    format_args_line(Path::new("scrcpy"), &args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::VirtualDisplayPreset;

    #[test]
    fn parses_scrcpy_list_apps_with_chinese_names() {
        let sample = "\
scrcpy 5.0.1 <https://github.com/Genymobile/scrcpy>
List of apps:
 * 系统设置                         com.android.settings
 - 微信                             com.tencent.mm
 - 哔哩哔哩                         tv.danmaku.bili
 - 网易云音乐                       com.netease.cloudmusic
";
        let apps = parse_list_apps_output(sample);
        assert_eq!(apps.len(), 4);
        // User apps sorted before system apps
        assert!(!apps[0].is_system);
        assert!(apps.iter().any(|a| a.name == "微信" && a.package == "com.tencent.mm"));
        assert!(apps.iter().any(|a| a.name == "哔哩哔哩" && a.package == "tv.danmaku.bili"));
        assert!(apps.iter().any(|a| a.name == "系统设置" && a.is_system));
    }

    #[test]
    fn default_args_do_not_cap_fps_and_avoid_lockscreen_flags() {
        let opts = MirrorOptions::default();
        let vd = VirtualDisplayOptions::default();
        let args = build_scrcpy_args("DEV1", "Redmi", LaunchMode::Physical, &opts, &vd, None, None, None);
        assert!(!args.iter().any(|a| a.starts_with("--max-fps")));
        assert!(!args.contains(&"--stay-awake".to_string()));
        assert!(!args.contains(&"--turn-screen-off".to_string()));
        assert!(args.contains(&"--disable-screensaver".to_string()));
    }

    #[test]
    fn applies_per_app_virtual_display_overrides() {
        let opts = MirrorOptions::default();
        let vd = VirtualDisplayOptions::default();
        let ov = PerAppOverride {
            vd_preset: VirtualDisplayPreset::Portrait1080,
            video_bit_rate_mbps: 24,
            max_fps: 120,
            always_on_top: true,
            ..Default::default()
        };
        let args = build_scrcpy_args(
            "DEV1",
            "Redmi",
            LaunchMode::VirtualDisplay,
            &opts,
            &vd,
            Some(&ov),
            Some(("tv.danmaku.bili", "哔哩哔哩")),
            None,
        );
        assert!(args.contains(&"--new-display=1080x1920/320".to_string()));
        assert!(args.contains(&"--start-app=tv.danmaku.bili".to_string()));
        assert!(args.contains(&"--video-bit-rate=24M".to_string()));
        assert!(args.contains(&"--max-fps=120".to_string()));
        assert!(args.contains(&"--always-on-top".to_string()));
    }
}
