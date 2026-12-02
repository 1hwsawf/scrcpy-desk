use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::adb::{self, make_silent_command, sanitize_filename};
use crate::config::{
    CameraOptions, LaunchMode, MirrorOptions, PerAppOverride, VirtualDisplayOptions,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidAppInfo {
    pub name: String,
    pub package: String,
    pub is_system: bool,
}

#[derive(Debug, Clone)]
pub enum ScrcpyEvent {
    LogLine { serial: String, line: String },
    LiveFps { serial: String, fps: u32 },
}

pub struct MirrorSession {
    pub serial: String,
    pub device_name: String,
    pub mode: LaunchMode,
    pub has_audio: bool,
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

pub struct StartSessionResult {
    pub recording_path: Option<PathBuf>,
    pub cmd_preview: String,
    pub audio_suppressed: bool,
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

    #[allow(dead_code)]
    pub fn running_mode(&self, serial: &str) -> Option<LaunchMode> {
        self.sessions
            .values()
            .find(|s| s.serial == serial)
            .map(|s| s.mode)
    }

    pub fn is_recording(&self, serial: &str) -> bool {
        self.sessions
            .values()
            .any(|s| s.serial == serial && s.recording_path.is_some())
    }

    pub fn active_count(&self) -> usize {
        self.sessions.len()
    }

    pub fn active_count_for(&self, serial: &str) -> usize {
        self.sessions.values().filter(|s| s.serial == serial).count()
    }

    pub fn has_audio_session_for(&self, serial: &str) -> bool {
        self.sessions
            .values()
            .any(|s| s.serial == serial && s.has_audio)
    }

    pub fn session_duration_secs(&self, serial: &str) -> Option<u64> {
        self.sessions
            .values()
            .find(|s| s.serial == serial)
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
        camera_options: &CameraOptions,
        app_override: Option<&PerAppOverride>,
        start_app_override: Option<(&str, &str)>,
        record_dir: Option<&Path>,
        event_tx: Sender<ScrcpyEvent>,
    ) -> Result<StartSessionResult, String> {
        let session_key = if mode == LaunchMode::Camera {
            format!("{}::camera", serial)
        } else if let Some((pkg, _)) = start_app_override {
            format!("{}::vd::{}", serial, pkg)
        } else if mode == LaunchMode::VirtualDisplay {
            format!("{}::vd::desktop", serial)
        } else {
            serial.to_string()
        };

        if self.sessions.contains_key(&session_key) {
            return Err("该投屏或应用窗口已在运行中".to_string());
        }

        // Prevent duplicate audio when opening 2+ windows (e.g. multiple Virtual Displays) on the same phone!
        let wants_audio = match mode {
            LaunchMode::Camera => camera_options.enable_mic,
            _ => app_override
                .map(|o| o.enable_audio)
                .unwrap_or(options.enable_audio),
        };
        let audio_suppressed =
            mode != LaunchMode::Camera && wants_audio && self.has_audio_session_for(serial);
        let effective_has_audio = wants_audio && !audio_suppressed;

        let recording_path = if let Some(dir) = record_dir {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("无法创建录屏目录: {}", e))?;
            let ext = if options.record_format == "mkv" {
                "mkv"
            } else {
                "mp4"
            };
            let ts = chrono::Local::now().format("%Y%m%d_%H%M%S");
            let prefix = match mode {
                LaunchMode::VirtualDisplay => "vdisplay",
                LaunchMode::Camera => "camera",
                LaunchMode::Physical => "record",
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
            camera_options,
            app_override,
            start_app_override,
            recording_path.as_deref(),
            audio_suppressed,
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
                        if let Some(fps) = parse_live_fps_line(&trimmed) {
                            let _ = tx.send(ScrcpyEvent::LiveFps {
                                serial: s.clone(),
                                fps,
                            });
                            continue;
                        }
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
                        if let Some(fps) = parse_live_fps_line(&trimmed) {
                            let _ = tx.send(ScrcpyEvent::LiveFps {
                                serial: s.clone(),
                                fps,
                            });
                            continue;
                        }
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
                has_audio: effective_has_audio,
                recording_path: recording_path.clone(),
                started_at: Instant::now(),
                last_error,
                child,
            },
        );

        Ok(StartSessionResult {
            recording_path,
            cmd_preview,
            audio_suppressed,
        })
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

/// Parses `--print-fps` output lines such as `INFO: 143 fps` or `[server] INFO: 60 fps (+12 rendered)`.
pub fn parse_live_fps_line(line: &str) -> Option<u32> {
    let lower = line.to_ascii_lowercase();
    if !lower.contains("fps") {
        return None;
    }
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    for pair in tokens.windows(2) {
        if pair[1].starts_with("fps") {
            if let Ok(val) = pair[0].trim_matches(|c: char| !c.is_ascii_digit()).parse::<u32>() {
                if val <= 1000 {
                    return Some(val);
                }
            }
        }
    }
    None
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

/// Builds verified scrcpy v5.0.1 CLI arguments for Physical Screen, Virtual Display, and Camera mode.
#[allow(clippy::too_many_arguments)]
pub fn build_scrcpy_args(
    serial: &str,
    device_name: &str,
    mode: LaunchMode,
    options: &MirrorOptions,
    vd: &VirtualDisplayOptions,
    camera: &CameraOptions,
    app_override: Option<&PerAppOverride>,
    start_app_override: Option<(&str, &str)>,
    record_path: Option<&Path>,
    force_no_audio: bool,
) -> Vec<String> {
    let mut args = Vec::new();

    if !serial.is_empty() {
        args.push("--serial".to_string());
        args.push(serial.to_string());
    }

    // ─── CAMERA MODE (`--video-source=camera`) ───────────────────────────────────
    if mode == LaunchMode::Camera {
        args.push("--video-source=camera".to_string());
        if !camera.facing.is_empty() {
            args.push(format!("--camera-facing={}", camera.facing));
        }
        // Per scrcpy/doc/camera.md: NEVER pass `--max-size` when `--camera-size` is specified!
        if !camera.size.trim().is_empty() {
            args.push(format!("--camera-size={}", camera.size.trim()));
        }
        if camera.fps > 0 {
            args.push(format!("--camera-fps={}", camera.fps));
        }
        if camera.bit_rate_mbps > 0 {
            args.push(format!("--video-bit-rate={}M", camera.bit_rate_mbps));
        }
        if !options.video_codec.is_empty() && options.video_codec != "h264" {
            args.push(format!("--video-codec={}", options.video_codec));
        }
        if !options.render_driver.is_empty() && options.render_driver != "auto" {
            args.push(format!("--render-driver={}", options.render_driver));
        }
        if camera.enable_mic && !force_no_audio {
            args.push("--audio-source=mic".to_string());
            if !options.audio_codec.is_empty() && options.audio_codec != "opus" {
                args.push(format!("--audio-codec={}", options.audio_codec));
            }
        } else {
            args.push("--no-audio".to_string());
        }
        if vd.show_live_fps {
            args.push("--print-fps".to_string());
        }
        if options.always_on_top {
            args.push("--always-on-top".to_string());
        }
        if options.disable_screensaver || options.prevent_pc_sleep {
            args.push("--disable-screensaver".to_string());
        }
        if !device_name.is_empty() {
            args.push("--window-title".to_string());
            args.push(format!("{} [{}]", device_name, camera.facing_label()));
        }
        if let Some(rec) = record_path {
            args.push("--record".to_string());
            args.push(rec.to_string_lossy().to_string());
        }
        return args;
    }

    // ─── PHYSICAL & VIRTUAL DISPLAY MODES ────────────────────────────────────────
    let eff_flex = app_override.map(|o| o.flex_display).unwrap_or(vd.flex_display);
    let eff_bitrate = app_override
        .map(|o| o.video_bit_rate_mbps)
        .unwrap_or(options.video_bit_rate_mbps);
    let eff_max_fps = app_override.map(|o| o.max_fps).unwrap_or(options.max_fps);
    let eff_audio = !force_no_audio
        && app_override
            .map(|o| o.enable_audio)
            .unwrap_or(options.enable_audio);
    let eff_top = app_override
        .map(|o| o.always_on_top)
        .unwrap_or(options.always_on_top);

    if mode == LaunchMode::VirtualDisplay {
        let vd_spec = if let Some(ov) = app_override {
            ov.vd_spec()
        } else {
            vd.active_preset().scrcpy_spec()
        };
        if let Some(spec) = vd_spec {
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
        if eff_max_fps > 0 {
            args.push(format!("--max-fps={}", eff_max_fps));
        }
        if !options.video_codec.is_empty() && options.video_codec != "h264" {
            args.push(format!("--video-codec={}", options.video_codec));
        }
        if !options.hwdec.is_empty() && options.hwdec != "auto" {
            args.push(format!("--hwdec={}", options.hwdec));
        }
        if !options.render_driver.is_empty() && options.render_driver != "auto" {
            args.push(format!("--render-driver={}", options.render_driver));
        }
        if options.video_buffer_ms > 0 {
            args.push(format!("--video-buffer={}", options.video_buffer_ms));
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

    if vd.show_live_fps {
        args.push("--print-fps".to_string());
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
    let mut parts = vec![bin
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()];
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
    camera: &CameraOptions,
) -> String {
    let args = build_scrcpy_args(
        "<serial>",
        "Device",
        mode,
        options,
        vd,
        camera,
        None,
        None,
        None,
        false,
    );
    format_args_line(Path::new("scrcpy"), &args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scrcpy_list_apps_with_chinese_names() {
        let sample = "\
scrcpy 5.0.1 <https://github.com/Genymobile/scrcpy>
List of apps:
 * 系统设置                         com.android.settings
 - 微信                             com.tencent.mm
 - 哔哩哔哩                         tv.danmaku.bili
";
        let apps = parse_list_apps_output(sample);
        assert_eq!(apps.len(), 3);
        assert!(!apps[0].is_system);
        assert!(apps.iter().any(|a| a.name == "微信" && a.package == "com.tencent.mm"));
        assert!(apps.iter().any(|a| a.name == "系统设置" && a.is_system));
    }

    #[test]
    fn camera_mode_builds_valid_args_without_max_size() {
        let mut opts = MirrorOptions::default();
        opts.max_size = 1280; // Must NOT be emitted in camera mode!
        let vd = VirtualDisplayOptions::default();
        let cam = CameraOptions {
            facing: "front".to_string(),
            size: "1920x1080".to_string(),
            bit_rate_mbps: 12,
            fps: 60,
            enable_mic: true,
        };
        let args = build_scrcpy_args(
            "DEV1",
            "Redmi",
            LaunchMode::Camera,
            &opts,
            &vd,
            &cam,
            None,
            None,
            None,
            false,
        );
        assert!(args.contains(&"--video-source=camera".to_string()));
        assert!(args.contains(&"--camera-facing=front".to_string()));
        assert!(args.contains(&"--camera-size=1920x1080".to_string()));
        assert!(args.contains(&"--camera-fps=60".to_string()));
        assert!(args.contains(&"--audio-source=mic".to_string()));
        assert!(!args.iter().any(|a| a.starts_with("--max-size")));
    }

    #[test]
    fn suppresses_duplicate_audio_and_enables_hidden_decorations_and_fps() {
        let opts = MirrorOptions::default();
        let vd = VirtualDisplayOptions::default();
        let cam = CameraOptions::default();
        let args = build_scrcpy_args(
            "DEV1",
            "Redmi",
            LaunchMode::VirtualDisplay,
            &opts,
            &vd,
            &cam,
            None,
            Some(("tv.danmaku.bili", "哔哩哔哩")),
            None,
            true, // 2nd concurrent window -> force no audio!
        );
        assert!(args.contains(&"--no-audio".to_string()));
        assert!(args.contains(&"--no-vd-system-decorations".to_string()));
        assert!(args.contains(&"--print-fps".to_string()));
        assert!(args.contains(&"--new-display=1920x1080/240".to_string()));
    }

    #[test]
    fn parses_live_fps_from_scrcpy_stdout() {
        assert_eq!(parse_live_fps_line("INFO: 143 fps"), Some(143));
        assert_eq!(
            parse_live_fps_line("[server] INFO: 60 fps (+1 rendered)"),
            Some(60)
        );
        assert_eq!(parse_live_fps_line("INFO: Device connected"), None);
    }
}
