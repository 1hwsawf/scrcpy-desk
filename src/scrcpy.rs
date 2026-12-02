use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::adb::{self, make_silent_command, sanitize_filename};
use crate::config::{
    CameraOptions, LaunchMode, MirrorOptions, PerAppOverride, SavedWindowRect,
    VirtualDisplayOptions,
};
use crate::system;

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

enum ProcessHandle {
    Std(Child),
    #[cfg(windows)]
    ConPty(conpty::ConPtyProcess),
}

impl ProcessHandle {
    fn pid(&self) -> u32 {
        match self {
            Self::Std(c) => c.id(),
            #[cfg(windows)]
            Self::ConPty(p) => p.pid(),
        }
    }

    fn kill_and_wait(&mut self) {
        match self {
            Self::Std(c) => {
                let _ = c.kill();
                let _ = c.wait();
            }
            #[cfg(windows)]
            Self::ConPty(p) => p.kill_and_wait(),
        }
    }

    fn try_wait(&mut self) -> Option<(bool, Option<i32>)> {
        match self {
            Self::Std(c) => match c.try_wait() {
                Ok(Some(st)) => Some((st.success(), st.code())),
                _ => None,
            },
            #[cfg(windows)]
            Self::ConPty(p) => p.try_wait(),
        }
    }
}

pub struct MirrorSession {
    pub serial: String,
    pub device_name: String,
    pub mode: LaunchMode,
    pub app_package: Option<String>,
    pub has_audio: bool,
    pub recording_path: Option<PathBuf>,
    pub started_at: Instant,
    pub last_error: Arc<Mutex<Option<String>>>,
    pub last_known_rect: Option<SavedWindowRect>,
    proc: ProcessHandle,
}

pub struct ExitedSession {
    pub serial: String,
    pub device_name: String,
    pub mode: LaunchMode,
    pub app_package: Option<String>,
    pub last_known_rect: Option<SavedWindowRect>,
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

    #[allow(dead_code)]
    pub fn is_recording(&self, serial: &str) -> bool {
        self.sessions
            .values()
            .any(|s| s.serial == serial && s.recording_path.is_some())
    }

    pub fn active_count(&self) -> usize {
        self.sessions.len()
    }

    #[allow(dead_code)]
    pub fn active_count_for(&self, serial: &str) -> usize {
        self.sessions.values().filter(|s| s.serial == serial).count()
    }

    pub fn has_audio_session_for(&self, serial: &str) -> bool {
        self.sessions
            .values()
            .any(|s| s.serial == serial && s.has_audio)
    }

    #[allow(dead_code)]
    pub fn session_duration_secs(&self, serial: &str) -> Option<u64> {
        self.sessions
            .values()
            .find(|s| s.serial == serial)
            .map(|s| s.started_at.elapsed().as_secs())
    }

    /// Samples visible window `(x, y, width, height)` for all running Virtual Display sessions
    /// so any resize or move by the user is remembered for next launch.
    pub fn poll_window_rects(&mut self) -> Vec<(Option<String>, SavedWindowRect)> {
        let mut updated = Vec::new();
        for session in self.sessions.values_mut() {
            if session.mode != LaunchMode::VirtualDisplay {
                continue;
            }
            // Wait ~1.2s after launch so SDL window finishes initial sizing
            if session.started_at.elapsed().as_millis() < 1200 {
                continue;
            }
            if let Some(rect) = system::find_process_window_rect(session.proc.pid()) {
                if rect.is_valid() && session.last_known_rect != Some(rect) {
                    session.last_known_rect = Some(rect);
                    updated.push((session.app_package.clone(), rect));
                }
            }
        }
        updated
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
        saved_rect: Option<SavedWindowRect>,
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

        // Prevent black screen when phone screen is off before starting Physical or Virtual Display!
        if mode != LaunchMode::Camera && !serial.is_empty() {
            adb::ensure_screen_awake(adb_path, serial);
        }

        // Prevent duplicate audio when opening 2+ windows on the same phone.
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
            saved_rect,
            recording_path.as_deref(),
            audio_suppressed,
        );
        let cmd_preview = format_args_line(scrcpy_path, &args);
        let last_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

        // On Windows, spawn via hidden ConPTY so scrcpy's un-flushed `fprintf(stdout, "INFO: %u fps\n")`
        // streams line-by-line in real time instead of sitting in a 4KB C stdio pipe buffer!
        #[cfg(windows)]
        let proc_handle = match conpty::spawn_scrcpy_conpty(
            scrcpy_path,
            adb_path,
            &args,
            serial.to_string(),
            event_tx.clone(),
            Arc::clone(&last_error),
        ) {
            Ok(p) => ProcessHandle::ConPty(p),
            Err(_) => spawn_standard_piped(
                scrcpy_path,
                adb_path,
                &args,
                serial,
                event_tx,
                Arc::clone(&last_error),
            )?,
        };

        #[cfg(not(windows))]
        let proc_handle = spawn_standard_piped(
            scrcpy_path,
            adb_path,
            &args,
            serial,
            event_tx,
            Arc::clone(&last_error),
        )?;

        self.sessions.insert(
            session_key,
            MirrorSession {
                serial: serial.to_string(),
                device_name: device_name.to_string(),
                mode,
                app_package: start_app_override.map(|(pkg, _)| pkg.to_string()),
                has_audio: effective_has_audio,
                recording_path: recording_path.clone(),
                started_at: Instant::now(),
                last_error,
                last_known_rect: saved_rect,
                proc: proc_handle,
            },
        );

        Ok(StartSessionResult {
            recording_path,
            cmd_preview,
            audio_suppressed,
        })
    }

    /// Stops all sessions associated with `serial`, returning any final captured window rects.
    pub fn stop_mirror(
        &mut self,
        serial: &str,
    ) -> (
        Option<(LaunchMode, Option<PathBuf>)>,
        Vec<(Option<String>, SavedWindowRect)>,
    ) {
        let matching: Vec<String> = self
            .sessions
            .iter()
            .filter(|(_, s)| s.serial == serial)
            .map(|(k, _)| k.clone())
            .collect();
        let mut last = None;
        let mut rects = Vec::new();
        for key in matching {
            if let Some(mut session) = self.sessions.remove(&key) {
                if session.mode == LaunchMode::VirtualDisplay {
                    if let Some(r) = system::find_process_window_rect(session.proc.pid())
                        .or(session.last_known_rect)
                    {
                        rects.push((session.app_package.clone(), r));
                    }
                }
                session.proc.kill_and_wait();
                last = Some((session.mode, session.recording_path));
            }
        }
        (last, rects)
    }

    pub fn is_any_running_for(&self, serial: &str) -> bool {
        self.sessions.values().any(|s| s.serial == serial)
    }

    pub fn stop_all(&mut self) {
        let keys: Vec<String> = self.sessions.keys().cloned().collect();
        for key in keys {
            if let Some(mut session) = self.sessions.remove(&key) {
                session.proc.kill_and_wait();
            }
        }
    }

    pub fn poll_exited(&mut self) -> Vec<ExitedSession> {
        let mut finished = Vec::new();
        let keys: Vec<String> = self.sessions.keys().cloned().collect();
        for key in keys {
            if let Some(session) = self.sessions.get_mut(&key) {
                if let Some((success, code)) = session.proc.try_wait() {
                    if let Some(removed) = self.sessions.remove(&key) {
                        let last_err = removed.last_error.lock().ok().and_then(|g| g.clone());
                        finished.push(ExitedSession {
                            serial: removed.serial,
                            device_name: removed.device_name,
                            mode: removed.mode,
                            app_package: removed.app_package,
                            last_known_rect: removed.last_known_rect,
                            recording_path: removed.recording_path,
                            success,
                            code,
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

fn spawn_standard_piped(
    scrcpy_path: &Path,
    adb_path: &Path,
    args: &[String],
    serial: &str,
    event_tx: Sender<ScrcpyEvent>,
    last_error: Arc<Mutex<Option<String>>>,
) -> Result<ProcessHandle, String> {
    let mut cmd = prepare_scrcpy_command(scrcpy_path, adb_path);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("无法启动 scrcpy ({}): {}", scrcpy_path.display(), e))?;

    if let Some(stderr) = child.stderr.take() {
        let tx = event_tx.clone();
        let s = serial.to_string();
        let err_slot = Arc::clone(&last_error);
        std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                handle_output_line(&line, &s, &tx, &err_slot);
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
                handle_output_line(&line, &s, &tx, &err_slot);
            }
        });
    }

    Ok(ProcessHandle::Std(child))
}

fn handle_output_line(
    raw: &str,
    serial: &str,
    tx: &Sender<ScrcpyEvent>,
    err_slot: &Arc<Mutex<Option<String>>>,
) {
    let cleaned = strip_ansi_escapes(raw);
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return;
    }
    if let Some(fps) = parse_live_fps_line(trimmed) {
        let _ = tx.send(ScrcpyEvent::LiveFps {
            serial: serial.to_string(),
            fps,
        });
        return;
    }
    if trimmed.contains("ERROR")
        || trimmed.contains("error:")
        || trimmed.contains("Could not")
        || trimmed.contains("failed")
    {
        if let Ok(mut guard) = err_slot.lock() {
            *guard = Some(trimmed.to_string());
        }
    }
    let _ = tx.send(ScrcpyEvent::LogLine {
        serial: serial.to_string(),
        line: trimmed.to_string(),
    });
}

/// Strips VT100/ANSI CSI & OSC escape sequences emitted by Windows ConPTY.
pub fn strip_ansi_escapes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek() {
                Some('[') => {
                    chars.next();
                    for ch in chars.by_ref() {
                        if ('@'..='~').contains(&ch) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(ch) = chars.next() {
                        if ch == '\x07' || (ch == '\x1b' && chars.peek() == Some(&'\\')) {
                            if ch == '\x1b' {
                                chars.next();
                            }
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

/// Parses `--print-fps` output lines such as `INFO: 143 fps` or `INFO: 60 fps (+2 frames skipped)`.
pub fn parse_live_fps_line(line: &str) -> Option<u32> {
    let lower = line.to_ascii_lowercase();
    if !lower.contains("fps") {
        return None;
    }
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    for pair in tokens.windows(2) {
        if pair[1].starts_with("fps") {
            let num_str = pair[0].trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
            if let Ok(val) = num_str.parse::<f32>() {
                let rounded = val.round() as u32;
                if rounded <= 1000 {
                    return Some(rounded);
                }
            }
        }
    }
    None
}

#[cfg(windows)]
mod conpty {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{
        CloseHandle, HANDLE, INVALID_HANDLE_VALUE, STILL_ACTIVE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Storage::FileSystem::ReadFile;
    use windows_sys::Win32::System::Console::{
        ClosePseudoConsole, CreatePseudoConsole, COORD, HPCON,
    };
    use windows_sys::Win32::System::Pipes::CreatePipe;
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess,
        InitializeProcThreadAttributeList, TerminateProcess, UpdateProcThreadAttribute,
        WaitForSingleObject, EXTENDED_STARTUPINFO_PRESENT, LPPROC_THREAD_ATTRIBUTE_LIST,
        PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, STARTUPINFOEXW,
    };

    pub struct ConPtyProcess {
        process_handle: HANDLE,
        hpc: HPCON,
        input_write: HANDLE,
        pid: u32,
    }

    unsafe impl Send for ConPtyProcess {}

    impl ConPtyProcess {
        pub fn pid(&self) -> u32 {
            self.pid
        }

        pub fn try_wait(&mut self) -> Option<(bool, Option<i32>)> {
            unsafe {
                let wait = WaitForSingleObject(self.process_handle, 0);
                if wait == WAIT_OBJECT_0 {
                    let mut code: u32 = 0;
                    GetExitCodeProcess(self.process_handle, &mut code);
                    Some((code == 0, Some(code as i32)))
                } else {
                    None
                }
            }
        }

        pub fn kill_and_wait(&mut self) {
            unsafe {
                let mut code: u32 = 0;
                if GetExitCodeProcess(self.process_handle, &mut code) != 0
                    && code == STILL_ACTIVE as u32
                {
                    TerminateProcess(self.process_handle, 1);
                    WaitForSingleObject(self.process_handle, 2000);
                }
            }
        }
    }

    impl Drop for ConPtyProcess {
        fn drop(&mut self) {
            unsafe {
                if !self.process_handle.is_null() && self.process_handle != INVALID_HANDLE_VALUE {
                    CloseHandle(self.process_handle);
                }
                if !self.input_write.is_null() && self.input_write != INVALID_HANDLE_VALUE {
                    CloseHandle(self.input_write);
                }
                if self.hpc != 0 {
                    ClosePseudoConsole(self.hpc);
                }
            }
        }
    }

    fn quote_win_arg(arg: &str) -> String {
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

    fn to_wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn spawn_scrcpy_conpty(
        scrcpy_path: &Path,
        adb_path: &Path,
        args: &[String],
        serial: String,
        event_tx: Sender<ScrcpyEvent>,
        last_error: Arc<Mutex<Option<String>>>,
    ) -> Result<ConPtyProcess, String> {
        unsafe {
            let mut in_read: HANDLE = null_mut();
            let mut in_write: HANDLE = null_mut();
            let mut out_read: HANDLE = null_mut();
            let mut out_write: HANDLE = null_mut();

            if CreatePipe(&mut in_read, &mut in_write, null(), 0) == 0 {
                return Err("CreatePipe(in) failed".to_string());
            }
            if CreatePipe(&mut out_read, &mut out_write, null(), 0) == 0 {
                CloseHandle(in_read);
                CloseHandle(in_write);
                return Err("CreatePipe(out) failed".to_string());
            }

            let mut hpc: HPCON = 0;
            let size = COORD { X: 160, Y: 40 };
            let hr = CreatePseudoConsole(size, in_read, out_write, 0, &mut hpc);
            // Child side ends are duplicated by CreatePseudoConsole; close our copies now.
            CloseHandle(in_read);
            CloseHandle(out_write);

            if hr != 0 || hpc == 0 {
                CloseHandle(in_write);
                CloseHandle(out_read);
                return Err(format!("CreatePseudoConsole failed: 0x{:X}", hr));
            }

            let mut attr_size: usize = 0;
            InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut attr_size);
            let mut attr_buf = vec![0u8; attr_size.max(64)];
            let attr_list = attr_buf.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST;

            if InitializeProcThreadAttributeList(attr_list, 1, 0, &mut attr_size) == 0 {
                ClosePseudoConsole(hpc);
                CloseHandle(in_write);
                CloseHandle(out_read);
                return Err("InitializeProcThreadAttributeList failed".to_string());
            }

            if UpdateProcThreadAttribute(
                attr_list,
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                hpc as *const std::ffi::c_void,
                std::mem::size_of::<HPCON>(),
                null_mut(),
                null(),
            ) == 0
            {
                DeleteProcThreadAttributeList(attr_list);
                ClosePseudoConsole(hpc);
                CloseHandle(in_write);
                CloseHandle(out_read);
                return Err("UpdateProcThreadAttribute failed".to_string());
            }

            // Prepare child environment variables (ADB, SCRCPY_SERVER_PATH, PATH)
            if adb_path.is_file() {
                std::env::set_var("ADB", adb_path);
            }
            if let Some(parent) = scrcpy_path.parent() {
                let server = parent.join("scrcpy-server");
                if server.is_file() {
                    std::env::set_var("SCRCPY_SERVER_PATH", &server);
                }
            }

            let mut cmd_str = quote_win_arg(&scrcpy_path.to_string_lossy());
            for a in args {
                cmd_str.push(' ');
                cmd_str.push_str(&quote_win_arg(a));
            }
            let mut cmd_wide = to_wide(OsStr::new(&cmd_str));
            let cwd_wide = scrcpy_path
                .parent()
                .filter(|p| p.is_dir())
                .map(|p| to_wide(p.as_os_str()));

            let mut si: STARTUPINFOEXW = std::mem::zeroed();
            si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
            si.lpAttributeList = attr_list;

            let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
            let ok = CreateProcessW(
                null(),
                cmd_wide.as_mut_ptr(),
                null(),
                null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT,
                null(),
                cwd_wide.as_ref().map(|v| v.as_ptr()).unwrap_or(null()),
                &si.StartupInfo,
                &mut pi,
            );

            DeleteProcThreadAttributeList(attr_list);

            if ok == 0 {
                ClosePseudoConsole(hpc);
                CloseHandle(in_write);
                CloseHandle(out_read);
                return Err("CreateProcessW(ConPTY) failed".to_string());
            }

            CloseHandle(pi.hThread);

            // Spawn reader thread streaming ConPTY output line-by-line immediately!
            let raw_read = out_read as usize;
            std::thread::spawn(move || {
                let h = raw_read as HANDLE;
                let mut buf = [0u8; 4096];
                let mut pending = String::new();
                loop {
                    let mut bytes_read: u32 = 0;
                    let res = ReadFile(
                        h,
                        buf.as_mut_ptr(),
                        buf.len() as u32,
                        &mut bytes_read,
                        null_mut(),
                    );
                    if res == 0 || bytes_read == 0 {
                        break;
                    }
                    let chunk = String::from_utf8_lossy(&buf[..bytes_read as usize]);
                    pending.push_str(&chunk);
                    while let Some(nl) = pending.find('\n') {
                        let line = pending[..nl].to_string();
                        pending.drain(..=nl);
                        handle_output_line(&line, &serial, &event_tx, &last_error);
                    }
                }
                if !pending.trim().is_empty() {
                    handle_output_line(&pending, &serial, &event_tx, &last_error);
                }
                CloseHandle(h);
            });

            Ok(ConPtyProcess {
                process_handle: pi.hProcess,
                hpc,
                input_write: in_write,
                pid: pi.dwProcessId,
            })
        }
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
    saved_rect: Option<SavedWindowRect>,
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
            ov.vd_spec(saved_rect)
        } else {
            vd.scrcpy_spec_with_rect(saved_rect)
        };
        if let Some(spec) = vd_spec {
            args.push(format!("--new-display={}", spec));
        } else {
            args.push("--new-display".to_string());
        }
        if eff_flex {
            args.push("--flex-display".to_string());
        }
        // Restore remembered window position (and size when not using --flex-display,
        // since scrcpy CLI forbids --window-width/--window-height together with --flex-display!)
        if let Some(rect) = saved_rect.filter(|r| r.is_valid()) {
            args.push(format!("--window-x={}", rect.x));
            args.push(format!("--window-y={}", rect.y));
            if !eff_flex {
                args.push(format!("--window-width={}", rect.width));
                args.push(format!("--window-height={}", rect.height));
            }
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
        // Only apply manual orientation in Physical mode so Virtual Display apps auto-orient cleanly!
        if mode == LaunchMode::Physical
            && !options.orientation.is_empty()
            && options.orientation != "auto"
        {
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
    fn parses_fps_with_ansi_escapes_and_skipped_frames() {
        let line = "\x1b[0mINFO: 120 fps (+3 frames skipped)\r";
        let cleaned = strip_ansi_escapes(line);
        assert_eq!(parse_live_fps_line(&cleaned), Some(120));
        assert_eq!(parse_live_fps_line("INFO: 59.8 fps"), Some(60));
    }

    #[test]
    fn vd_uses_460x960_190dpi_and_restores_window_position_without_flex_conflict() {
        let opts = MirrorOptions::default();
        let vd = VirtualDisplayOptions::default();
        let cam = CameraOptions::default();
        let saved = SavedWindowRect {
            x: 300,
            y: 120,
            width: 500,
            height: 1020,
        };
        let args = build_scrcpy_args(
            "DEV1",
            "Redmi",
            LaunchMode::VirtualDisplay,
            &opts,
            &vd,
            &cam,
            None,
            Some(("com.tencent.mm", "微信")),
            Some(saved),
            None,
            true,
        );
        assert!(args.contains(&"--new-display=500x1020/190".to_string()));
        assert!(args.contains(&"--flex-display".to_string()));
        assert!(args.contains(&"--window-x=300".to_string()));
        assert!(args.contains(&"--window-y=120".to_string()));
        // Must NOT pass --window-width/--window-height when --flex-display is set!
        assert!(!args.iter().any(|a| a.starts_with("--window-width")));
        assert!(!args.iter().any(|a| a.starts_with("--window-height")));
        assert!(args.contains(&"--no-audio".to_string()));
        assert!(args.contains(&"--no-vd-system-decorations".to_string()));
        assert!(args.contains(&"--print-fps".to_string()));
    }
}
