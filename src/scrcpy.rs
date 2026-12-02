use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::Sender;
use std::time::Instant;

use crate::adb::{make_silent_command, sanitize_filename};
use crate::config::MirrorOptions;

#[derive(Debug, Clone)]
pub enum ScrcpyEvent {
    LogLine { serial: String, line: String },
}

pub struct MirrorSession {
    pub serial: String,
    pub device_name: String,
    pub recording_path: Option<PathBuf>,
    pub started_at: Instant,
    child: Child,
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

    pub fn start_mirror(
        &mut self,
        scrcpy_path: &Path,
        adb_path: &Path,
        serial: &str,
        device_name: &str,
        options: &MirrorOptions,
        record_dir: Option<&Path>,
        event_tx: Sender<ScrcpyEvent>,
    ) -> Result<Option<PathBuf>, String> {
        if self.sessions.contains_key(serial) {
            return Err("该设备正在投屏中".to_string());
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
            let file = format!("record_{}_{}.{}", sanitize_filename(device_name), ts, ext);
            Some(dir.join(file))
        } else {
            None
        };

        let args = build_scrcpy_args(serial, device_name, options, recording_path.as_deref());

        let mut cmd = make_silent_command(scrcpy_path);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // Ensure scrcpy uses the exact same ADB binary so there's never an ADB version mismatch!
        if adb_path.is_file() {
            cmd.env("ADB", adb_path);
        }
        // Set working directory to scrcpy's parent directory so bundled scrcpy-server & DLLs are always found
        if let Some(parent) = scrcpy_path.parent() {
            if parent.is_dir() {
                cmd.current_dir(parent);
            }
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("无法启动 scrcpy ({}): {}", scrcpy_path.display(), e))?;

        if let Some(stderr) = child.stderr.take() {
            let tx = event_tx.clone();
            let s = serial.to_string();
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim().to_string();
                    if !trimmed.is_empty() {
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
            std::thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim().to_string();
                    if !trimmed.is_empty() {
                        let _ = tx.send(ScrcpyEvent::LogLine {
                            serial: s.clone(),
                            line: trimmed,
                        });
                    }
                }
            });
        }

        self.sessions.insert(
            serial.to_string(),
            MirrorSession {
                serial: serial.to_string(),
                device_name: device_name.to_string(),
                recording_path: recording_path.clone(),
                started_at: Instant::now(),
                child,
            },
        );

        Ok(recording_path)
    }

    pub fn stop_mirror(&mut self, serial: &str) -> Option<Option<PathBuf>> {
        if let Some(mut session) = self.sessions.remove(serial) {
            let _ = session.child.kill();
            let _ = session.child.wait();
            return Some(session.recording_path);
        }
        None
    }

    pub fn stop_all(&mut self) {
        let keys: Vec<String> = self.sessions.keys().cloned().collect();
        for key in keys {
            self.stop_mirror(&key);
        }
    }

    /// Checks all active scrcpy child processes and returns any that have exited.
    pub fn poll_exited(&mut self) -> Vec<(String, String, Option<PathBuf>, bool, Option<i32>)> {
        let mut finished = Vec::new();
        let keys: Vec<String> = self.sessions.keys().cloned().collect();
        for key in keys {
            if let Some(session) = self.sessions.get_mut(&key) {
                if let Ok(Some(status)) = session.child.try_wait() {
                    if let Some(removed) = self.sessions.remove(&key) {
                        finished.push((
                            removed.serial,
                            removed.device_name,
                            removed.recording_path,
                            status.success(),
                            status.code(),
                        ));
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

/// Builds verified scrcpy v5.0.1 CLI arguments.
pub fn build_scrcpy_args(
    serial: &str,
    device_name: &str,
    options: &MirrorOptions,
    record_path: Option<&Path>,
) -> Vec<String> {
    let mut args = Vec::new();

    if !serial.is_empty() {
        args.push("--serial".to_string());
        args.push(serial.to_string());
    }

    if options.no_video {
        args.push("--no-video".to_string());
    } else {
        if options.max_size > 0 {
            args.push(format!("--max-size={}", options.max_size));
        }
        if options.video_bit_rate_mbps > 0 {
            args.push(format!("--video-bit-rate={}M", options.video_bit_rate_mbps));
        }
        if options.max_fps > 0 {
            args.push(format!("--max-fps={}", options.max_fps));
        }
        if !options.video_codec.is_empty() && options.video_codec != "h264" {
            args.push(format!("--video-codec={}", options.video_codec));
        }
    }

    if !options.enable_audio {
        args.push("--no-audio".to_string());
    } else {
        if !options.audio_codec.is_empty() && options.audio_codec != "opus" {
            args.push(format!("--audio-codec={}", options.audio_codec));
        }
        if options.audio_bit_rate_kbps > 0 && options.audio_bit_rate_kbps != 128 {
            args.push(format!("--audio-bit-rate={}K", options.audio_bit_rate_kbps));
        }
    }

    if options.always_on_top {
        args.push("--always-on-top".to_string());
    }
    if options.window_borderless {
        args.push("--window-borderless".to_string());
    }
    if options.fullscreen {
        args.push("--fullscreen".to_string());
    }
    if options.turn_screen_off {
        args.push("--turn-screen-off".to_string());
    }
    if options.stay_awake {
        args.push("--stay-awake".to_string());
    }
    if options.show_touches {
        args.push("--show-touches".to_string());
    }
    if options.power_off_on_close {
        args.push("--power-off-on-close".to_string());
    }
    if options.disable_screensaver {
        args.push("--disable-screensaver".to_string());
    }
    if options.no_control {
        args.push("--no-control".to_string());
    }

    let title = if !options.custom_window_title.trim().is_empty() {
        options.custom_window_title.trim().to_string()
    } else if !device_name.is_empty() {
        format!("{} — Scrcpy Desk", device_name)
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

pub fn format_command_preview(options: &MirrorOptions) -> String {
    let args = build_scrcpy_args("<serial>", "Device", options, None);
    let mut parts = vec!["scrcpy".to_string()];
    for arg in args {
        if arg.contains(' ') {
            parts.push(format!("\"{}\"", arg));
        } else {
            parts.push(arg);
        }
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MirrorPreset;

    #[test]
    fn builds_default_balanced_args() {
        let opts = MirrorOptions::default();
        let args = build_scrcpy_args("ABC123", "Pixel 8", &opts, None);
        assert!(args.contains(&"--serial".to_string()));
        assert!(args.contains(&"ABC123".to_string()));
        assert!(args.contains(&"--max-size=1280".to_string()));
        assert!(args.contains(&"--video-bit-rate=8M".to_string()));
        assert!(args.contains(&"--max-fps=60".to_string()));
        assert!(args.contains(&"--stay-awake".to_string()));
        assert!(!args.contains(&"--no-audio".to_string()));
        assert!(!args.contains(&"--no-video".to_string()));
    }

    #[test]
    fn builds_audio_only_and_recording_args() {
        let mut opts = MirrorOptions::default();
        opts.apply_preset(MirrorPreset::AudioOnly);
        opts.always_on_top = true;
        opts.turn_screen_off = true;
        let rec = PathBuf::from("C:\\Captures\\demo.mp4");
        let args = build_scrcpy_args("DEV1", "Xiaomi 14", &opts, Some(&rec));
        assert!(args.contains(&"--no-video".to_string()));
        assert!(!args.iter().any(|a| a.starts_with("--max-size")));
        assert!(args.contains(&"--audio-bit-rate=192K".to_string()));
        assert!(args.contains(&"--always-on-top".to_string()));
        assert!(args.contains(&"--turn-screen-off".to_string()));
        assert!(args.contains(&"--record".to_string()));
        assert!(args.contains(&"C:\\Captures\\demo.mp4".to_string()));
    }
}
