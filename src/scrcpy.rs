use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::adb::{self, make_silent_command};
use crate::config::{
    CameraOptions, LaunchMode, MirrorOptions, PerAppOverride, VirtualDisplayOptions,
};
use crate::paths;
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

    /// Gracefully sends WM_CLOSE to let scrcpy cleanly release Android audio, then falls back to kill.
    fn close_gracefully_then_kill(&mut self) {
        if system::close_process_window_gracefully(self.pid()) {
            let deadline = Instant::now() + std::time::Duration::from_millis(450);
            while Instant::now() < deadline {
                if self.try_wait().is_some() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }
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
    pub label: String,
    pub package: Option<String>,
    pub mode: LaunchMode,
    pub has_audio: bool,
    pub last_error: Arc<Mutex<Option<String>>>,
    pub icon_handles: Arc<Mutex<Option<(usize, usize)>>>,
    pub closing_gracefully: Arc<AtomicBool>,
    proc: ProcessHandle,
}

impl MirrorSession {
    pub fn kill_now(&mut self) {
        self.closing_gracefully.store(true, Ordering::Relaxed);
        match &mut self.proc {
            ProcessHandle::Std(c) => {
                let _ = c.kill();
                let _ = c.wait();
            }
            #[cfg(windows)]
            ProcessHandle::ConPty(p) => p.kill_and_wait(),
        }
    }
}

impl Drop for MirrorSession {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.icon_handles.lock() {
            if let Some(handles) = guard.take() {
                system::destroy_window_icons(handles);
            }
        }
    }
}

pub struct PreparedSession {
    pub session_key: String,
    pub session: MirrorSession,
    pub cmd_preview: String,
    pub audio_suppressed: bool,
}

pub struct ExitedSession {
    pub serial: String,
    pub device_name: String,
    pub mode: LaunchMode,
    pub has_audio: bool,
    pub success: bool,
    pub code: Option<i32>,
    pub last_error: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SessionSnapshot {
    pub key: String,
    pub serial: String,
    pub label: String,
    pub mode: LaunchMode,
    pub package: Option<String>,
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

    /// Returns `(session_key, display_label, mode, optional_package)` for all active windows of `serial`.
    pub fn active_sessions_for(
        &self,
        serial: &str,
    ) -> Vec<(String, String, LaunchMode, Option<String>)> {
        let mut out: Vec<(String, String, LaunchMode, Option<String>)> = self
            .sessions
            .iter()
            .filter(|(_, s)| s.serial == serial)
            .map(|(k, s)| (k.clone(), s.label.clone(), s.mode, s.package.clone()))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    pub fn session_snapshots(&self) -> Vec<SessionSnapshot> {
        let mut out: Vec<SessionSnapshot> = self
            .sessions
            .iter()
            .map(|(k, s)| SessionSnapshot {
                key: k.clone(),
                serial: s.serial.clone(),
                label: s.label.clone(),
                mode: s.mode,
                package: s.package.clone(),
            })
            .collect();
        out.sort_by(|a, b| a.key.cmp(&b.key));
        out
    }

    pub fn compute_session_key(
        serial: &str,
        mode: LaunchMode,
        start_app_override: Option<(&str, &str)>,
    ) -> String {
        if mode == LaunchMode::Camera {
            format!("{}::camera", serial)
        } else if let Some((pkg, _)) = start_app_override {
            format!("{}::vd::{}", serial, pkg)
        } else if mode == LaunchMode::VirtualDisplay {
            format!("{}::vd::desktop", serial)
        } else {
            serial.to_string()
        }
    }

    pub fn has_session_key(&self, key: &str) -> bool {
        self.sessions.contains_key(key)
    }

    /// Inserts a session that was spawned off the UI thread via `spawn_session_blocking`.
    pub fn insert_session(&mut self, key: String, session: MirrorSession) {
        self.sessions.insert(key, session);
    }

    /// Detaches all sessions for `serial` immediately so they can be closed off the UI thread.
    pub fn take_sessions_for(&mut self, serial: &str) -> (Vec<MirrorSession>, bool) {
        let matching: Vec<String> = self
            .sessions
            .iter()
            .filter(|(_, s)| s.serial == serial)
            .map(|(k, _)| k.clone())
            .collect();
        let had_audio = self.has_audio_session_for(serial);
        let mut taken = Vec::with_capacity(matching.len());
        for key in matching {
            if let Some(session) = self.sessions.remove(&key) {
                taken.push(session);
            }
        }
        (taken, had_audio)
    }

    /// Detaches all VirtualDisplay sessions for `serial` so they can be closed together off the UI thread.
    pub fn take_vd_sessions_for(&mut self, serial: &str) -> (Vec<MirrorSession>, bool) {
        let matching: Vec<String> = self
            .sessions
            .iter()
            .filter(|(_, s)| s.serial == serial && s.mode == LaunchMode::VirtualDisplay)
            .map(|(k, _)| k.clone())
            .collect();
        let mut any_had_audio = false;
        let mut taken = Vec::with_capacity(matching.len());
        for key in matching {
            if let Some(session) = self.sessions.remove(&key) {
                any_had_audio |= session.has_audio;
                taken.push(session);
            }
        }
        let pause_media = any_had_audio && !self.has_audio_session_for(serial);
        (taken, pause_media)
    }

    /// Detaches a single session by `key` so it can be closed off the UI thread.
    pub fn take_session_by_key(&mut self, key: &str) -> Option<(MirrorSession, bool)> {
        let session = self.sessions.remove(key)?;
        let pause_media = session.has_audio && !self.has_audio_session_for(&session.serial);
        Some((session, pause_media))
    }

    pub fn is_any_running_for(&self, serial: &str) -> bool {
        self.sessions.values().any(|s| s.serial == serial)
    }

    pub fn stop_all(&mut self) {
        let keys: Vec<String> = self.sessions.keys().cloned().collect();
        for key in keys {
            if let Some(mut session) = self.sessions.remove(&key) {
                session.closing_gracefully.store(true, Ordering::Relaxed);
                session.proc.close_gracefully_then_kill();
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
                            serial: removed.serial.clone(),
                            device_name: removed.device_name.clone(),
                            mode: removed.mode,
                            has_audio: removed.has_audio,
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

/// Audit #3: Spawns a scrcpy session completely off the UI thread (including `ensure_screen_awake`).
#[allow(dead_code)]
#[allow(clippy::too_many_arguments)]
pub fn spawn_session_blocking(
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
    has_existing_audio: bool,
    event_tx: Sender<ScrcpyEvent>,
) -> Result<PreparedSession, String> {
    spawn_session_blocking_with_lang(
        scrcpy_path,
        adb_path,
        serial,
        device_name,
        mode,
        options,
        vd_options,
        camera_options,
        app_override,
        start_app_override,
        has_existing_audio,
        event_tx,
        crate::i18n::Language::Zh,
    )
}

/// Spawns a scrcpy session off the UI thread with explicit UI language localization.
#[allow(clippy::too_many_arguments)]
pub fn spawn_session_blocking_with_lang(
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
    has_existing_audio: bool,
    event_tx: Sender<ScrcpyEvent>,
    lang: crate::i18n::Language,
) -> Result<PreparedSession, String> {
    let session_key = ScrcpyManager::compute_session_key(serial, mode, start_app_override);

    // Prevent black screen when phone screen is off before starting Physical or Virtual Display!
    if mode != LaunchMode::Camera && !serial.is_empty() {
        adb::ensure_screen_awake(adb_path, serial);
    }

    let wants_audio = match mode {
        LaunchMode::Camera => camera_options.enable_mic,
        _ => app_override
            .map(|o| o.enable_audio)
            .unwrap_or(options.enable_audio),
    };
    let audio_suppressed = mode != LaunchMode::Camera && wants_audio && has_existing_audio;
    let effective_has_audio = wants_audio && !audio_suppressed;

    let label = if let Some((_, app_name)) = start_app_override {
        app_name.to_string()
    } else {
        match mode {
            LaunchMode::Physical => crate::i18n::t(lang, "主屏", "Screen").to_string(),
            LaunchMode::VirtualDisplay => crate::i18n::t(lang, "虚拟屏", "Virtual").to_string(),
            LaunchMode::Camera => crate::i18n::t(lang, "摄像头", "Camera").to_string(),
        }
    };

    let args = build_scrcpy_args_with_lang(
        serial,
        device_name,
        mode,
        options,
        vd_options,
        camera_options,
        app_override,
        start_app_override,
        audio_suppressed,
        lang,
    );
    let cmd_preview = format_args_line(scrcpy_path, &args);
    let last_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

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

    let icon_handles: Arc<Mutex<Option<(usize, usize)>>> = Arc::new(Mutex::new(None));
    let closing_gracefully = Arc::new(AtomicBool::new(false));
    let session_pkg = start_app_override.map(|(pkg, _)| pkg.to_string());

    // Set the scrcpy Virtual Display window's titlebar & taskbar icon to the real Android app icon!
    if mode == LaunchMode::VirtualDisplay {
        if let Some(pkg) = session_pkg.clone() {
            let pid = proc_handle.pid();
            let adb_for_icon = adb_path.to_path_buf();
            let serial_for_icon = serial.to_string();
            let handles_slot = Arc::clone(&icon_handles);
            std::thread::spawn(move || {
                let cache_dir = paths::icon_cache_dir();
                let icon_data = adb::load_cached_icon_rgba(&cache_dir, &pkg).or_else(|| {
                    adb::extract_and_cache_app_icon(&adb_for_icon, &serial_for_icon, &pkg, &cache_dir)
                        .ok()
                });
                if let Some((w, h, rgba)) = icon_data {
                    if let Some(handles) =
                        system::apply_process_window_icon_rgba(pid, w as u32, h as u32, &rgba)
                    {
                        if let Ok(mut guard) = handles_slot.lock() {
                            *guard = Some(handles);
                        }
                    }
                }
            });
        }
    }

    Ok(PreparedSession {
        session_key,
        session: MirrorSession {
            serial: serial.to_string(),
            device_name: device_name.to_string(),
            label,
            package: session_pkg,
            mode,
            has_audio: effective_has_audio,
            last_error,
            icon_handles,
            closing_gracefully,
            proc: proc_handle,
        },
        cmd_preview,
        audio_suppressed,
    })
}

/// Prevents the brief Android speaker sound leak during virtual-display teardown by:
/// 1) Pausing active media via both `KEYCODE_MEDIA_PAUSE` and `cmd media_session dispatch pause`;
/// 2) Temporarily muting stream 3 (media) for ~1.0s with an on-device delayed restore of the exact prior volume
///    (so even if USB disconnects, the phone restores its own volume cleanly after virtual display destruction).
pub fn silence_android_media_fast(adb_path: &Path, serial: &str) {
    if serial.is_empty() {
        return;
    }
    static LAST_SILENCE: std::sync::OnceLock<Mutex<HashMap<String, Instant>>> =
        std::sync::OnceLock::new();
    let map = LAST_SILENCE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = map.lock() {
        let now = Instant::now();
        if let Some(prev) = guard.get(serial) {
            if now.duration_since(*prev) < std::time::Duration::from_millis(900) {
                return;
            }
        }
        if guard.len() > 16 {
            guard.retain(|_, ts| now.duration_since(*ts).as_secs() < 60);
        }
        guard.insert(serial.to_string(), now);
    }
    let script = "\
input keyevent 127 >/dev/null 2>&1; \
(cmd media_session dispatch pause || media dispatch pause) >/dev/null 2>&1; \
V=$( (cmd media_session volume --stream 3 --get 2>/dev/null || media volume --stream 3 --get 2>/dev/null) | sed -n 's/.*volume is \\([0-9][0-9]*\\).*/\\1/p' | head -n 1 ); \
if [ -n \"$V\" ] && [ \"$V\" -gt 0 ] 2>/dev/null; then \
  (cmd media_session volume --stream 3 --set 0 || media volume --stream 3 --set 0) >/dev/null 2>&1; \
  (sleep 1; (cmd media_session volume --stream 3 --set \"$V\" || media volume --stream 3 --set \"$V\") >/dev/null 2>&1) </dev/null >/dev/null 2>&1 & \
fi";
    let _ = make_silent_command(adb_path)
        .args(["-s", serial, "shell", script])
        .output();
}

/// Gracefully stops detached scrcpy sessions off the UI thread with zero speaker sound burst.
pub fn close_sessions_blocking(
    adb_path: &Path,
    serial: &str,
    mut sessions: Vec<MirrorSession>,
    pause_media: bool,
) {
    for s in &sessions {
        s.closing_gracefully.store(true, Ordering::Relaxed);
    }
    let has_vd_or_audio = pause_media
        || sessions
            .iter()
            .any(|s| s.has_audio || s.mode == LaunchMode::VirtualDisplay);
    if has_vd_or_audio && !serial.is_empty() {
        silence_android_media_fast(adb_path, serial);
        // Let pause + mute settle while scrcpy STILL owns the Android audio capture sink
        std::thread::sleep(std::time::Duration::from_millis(160));
    }
    for s in &mut sessions {
        s.proc.close_gracefully_then_kill();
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
            *guard = Some(trimmed.chars().take(240).collect());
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
        WaitForSingleObject, CREATE_UNICODE_ENVIRONMENT, EXTENDED_STARTUPINFO_PRESENT,
        LPPROC_THREAD_ATTRIBUTE_LIST, PROCESS_INFORMATION,
        PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, STARTUPINFOEXW,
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
                if !self.input_write.is_null() && self.input_write != INVALID_HANDLE_VALUE {
                    CloseHandle(self.input_write);
                }
                if self.hpc != 0 {
                    ClosePseudoConsole(self.hpc);
                }
                if !self.process_handle.is_null() && self.process_handle != INVALID_HANDLE_VALUE {
                    CloseHandle(self.process_handle);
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

    fn build_child_env_block(scrcpy_path: &Path, adb_path: &Path) -> Vec<u16> {
        use std::collections::BTreeMap;
        let mut vars: BTreeMap<String, (std::ffi::OsString, std::ffi::OsString)> = BTreeMap::new();
        for (k, v) in std::env::vars_os() {
            vars.insert(k.to_string_lossy().to_ascii_uppercase(), (k, v));
        }
        if adb_path.is_file() {
            vars.insert(
                "ADB".to_string(),
                (std::ffi::OsString::from("ADB"), adb_path.as_os_str().to_os_string()),
            );
        }
        if let Some(parent) = scrcpy_path.parent() {
            let server = parent.join("scrcpy-server");
            if server.is_file() {
                vars.insert(
                    "SCRCPY_SERVER_PATH".to_string(),
                    (
                        std::ffi::OsString::from("SCRCPY_SERVER_PATH"),
                        server.as_os_str().to_os_string(),
                    ),
                );
            }
            if parent.is_dir() {
                let mut new_path = parent.as_os_str().to_os_string();
                if let Some((_, existing)) = vars.get("PATH") {
                    new_path.push(";");
                    new_path.push(existing);
                }
                vars.insert("PATH".to_string(), (std::ffi::OsString::from("PATH"), new_path));
            }
        }

        let mut block: Vec<u16> = Vec::with_capacity(4096);
        for (_, (k, v)) in vars {
            block.extend(k.encode_wide());
            block.push('=' as u16);
            block.extend(v.encode_wide());
            block.push(0);
        }
        block.push(0);
        block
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

            // Audit #7: Build an isolated UTF-16 child environment block instead of mutating global env.
            let env_block = build_child_env_block(scrcpy_path, adb_path);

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
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                env_block.as_ptr() as *const std::ffi::c_void,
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
            } else {
                cmd.env("PATH", parent);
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
        if pkg.contains('.')
            && !pkg.contains('/')
            && !pkg.chars().any(|c| c.is_control())
            && !name.is_empty()
        {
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
    force_no_audio: bool,
) -> Vec<String> {
    build_scrcpy_args_with_lang(
        serial,
        device_name,
        mode,
        options,
        vd,
        camera,
        app_override,
        start_app_override,
        force_no_audio,
        crate::i18n::Language::Zh,
    )
}

/// Builds verified scrcpy v5.0.1 CLI arguments with localized window titles.
#[allow(clippy::too_many_arguments)]
pub fn build_scrcpy_args_with_lang(
    serial: &str,
    device_name: &str,
    mode: LaunchMode,
    options: &MirrorOptions,
    vd: &VirtualDisplayOptions,
    camera: &CameraOptions,
    app_override: Option<&PerAppOverride>,
    start_app_override: Option<(&str, &str)>,
    force_no_audio: bool,
    lang: crate::i18n::Language,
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
        if !camera.aspect_ratio.trim().is_empty() {
            args.push(format!("--camera-ar={}", camera.aspect_ratio.trim()));
        }
        if !camera.orientation.is_empty() && camera.orientation != "auto" {
            args.push(format!("--capture-orientation={}", camera.orientation));
        }
        if camera.fps > 0 {
            args.push(format!("--camera-fps={}", camera.fps.min(240)));
        }
        if camera.bit_rate_mbps > 0 {
            args.push(format!("--video-bit-rate={}M", camera.bit_rate_mbps.clamp(1, 100)));
        }
        if !options.video_codec.is_empty() && options.video_codec != "h264" {
            args.push(format!("--video-codec={}", options.video_codec));
        }
        if !options.render_driver.is_empty() && options.render_driver != "auto" {
            args.push(format!("--render-driver={}", options.render_driver));
        }
        args.push("--render-fit=letterbox".to_string());
        if options.network_buffer_enabled {
            let buf_ms = options.network_buffer_ms.clamp(100, 1000);
            args.push(format!("--video-buffer={}", buf_ms));
        }
        if camera.enable_mic && !force_no_audio {
            args.push("--audio-source=mic".to_string());
            if !options.audio_codec.is_empty() && options.audio_codec != "opus" {
                args.push(format!("--audio-codec={}", options.audio_codec));
            }
            if options.network_buffer_enabled {
                let buf_ms = options.network_buffer_ms.clamp(100, 1000);
                args.push(format!("--audio-buffer={}", buf_ms));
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
        let cam_title = if !options.custom_window_title.trim().is_empty() {
            options.custom_window_title.trim().to_string()
        } else if !device_name.is_empty() {
            format!("{} [{}]", device_name, camera.facing_label_i18n(lang))
        } else {
            String::new()
        };
        if !cam_title.is_empty() {
            args.push("--window-title".to_string());
            args.push(cam_title);
        }
        return args;
    }

    // ─── PHYSICAL & VIRTUAL DISPLAY MODES ────────────────────────────────────────
    let eff_flex = app_override.map(|o| o.flex_display).unwrap_or(vd.flex_display);
    let eff_bitrate = app_override
        .map(|o| o.video_bit_rate_mbps)
        .unwrap_or(options.video_bit_rate_mbps)
        .clamp(1, 100);
    let eff_max_fps = app_override
        .map(|o| o.max_fps)
        .unwrap_or(options.max_fps)
        .min(360);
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
            vd.scrcpy_spec()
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

    // Always scale proportionally without stretching (even when --flex-display is active and app rotates to landscape!)
    args.push("--render-fit=letterbox".to_string());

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
            args.push(format!("--max-size={}", options.max_size.min(4096)));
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
        if !options.render_driver.is_empty() && options.render_driver != "auto" {
            args.push(format!("--render-driver={}", options.render_driver));
        }
        if mode == LaunchMode::Physical
            && !options.orientation.is_empty()
            && options.orientation != "auto"
        {
            args.push(format!("--capture-orientation={}", options.orientation));
        }
        if options.network_buffer_enabled {
            let buf_ms = options.network_buffer_ms.clamp(100, 1000);
            args.push(format!("--video-buffer={}", buf_ms));
        } else if options.video_buffer_ms > 0 {
            args.push(format!("--video-buffer={}", options.video_buffer_ms.min(2000)));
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
            args.push(format!(
                "--audio-bit-rate={}K",
                options.audio_bit_rate_kbps.clamp(32, 512)
            ));
        }
        if options.network_buffer_enabled {
            let buf_ms = options.network_buffer_ms.clamp(100, 1000);
            args.push(format!("--audio-buffer={}", buf_ms));
        } else if options.audio_buffer_ms > 0 && options.audio_buffer_ms != 50 {
            args.push(format!(
                "--audio-buffer={}",
                options.audio_buffer_ms.clamp(10, 2000)
            ));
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
    if options.no_clipboard_autosync {
        args.push("--no-clipboard-autosync".to_string());
    }
    if !options.keyboard_mode.is_empty() && options.keyboard_mode != "sdk" {
        args.push(format!("--keyboard={}", options.keyboard_mode));
    }
    if !options.mouse_mode.is_empty() && options.mouse_mode != "sdk" {
        args.push(format!("--mouse={}", options.mouse_mode));
    }

    let title = if let Some((_, app_name)) = start_app_override {
        format!("{} - {}", app_name, device_name)
    } else if !options.custom_window_title.trim().is_empty() {
        options.custom_window_title.trim().to_string()
    } else if !device_name.is_empty() {
        if mode == LaunchMode::VirtualDisplay {
            format!(
                "{} [{}]",
                device_name,
                crate::i18n::t(lang, "虚拟显示器", "Virtual Display")
            )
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
    fn vd_uses_460x960_190dpi_letterbox_and_per_app_custom_override() {
        let opts = MirrorOptions::default();
        let vd = VirtualDisplayOptions::default();
        let cam = CameraOptions::default();
        let ov = PerAppOverride {
            width: 540,
            height: 1080,
            dpi: 220,
            ..PerAppOverride::default()
        };
        let args = build_scrcpy_args(
            "DEV1",
            "Redmi",
            LaunchMode::VirtualDisplay,
            &opts,
            &vd,
            &cam,
            Some(&ov),
            Some(("com.tencent.mm", "微信")),
            true,
        );
        assert!(args.contains(&"--new-display=540x1080/220".to_string()));
        assert!(args.contains(&"--flex-display".to_string()));
        assert!(args.contains(&"--render-fit=letterbox".to_string()));
        assert!(args.contains(&"--no-audio".to_string()));
        assert!(args.contains(&"--no-vd-system-decorations".to_string()));
        assert!(args.contains(&"--print-fps".to_string()));
        assert!(!args.iter().any(|a| a.starts_with("--video-buffer=")));
        assert!(!args.iter().any(|a| a.starts_with("--audio-buffer=")));
    }

    #[test]
    fn network_buffer_delay_emits_clamped_video_and_audio_buffers_when_enabled() {
        let mut opts = MirrorOptions::default();
        opts.network_buffer_enabled = true;
        opts.network_buffer_ms = 500;
        let vd = VirtualDisplayOptions::default();
        let cam = CameraOptions::default();

        let args = build_scrcpy_args(
            "DEV1",
            "Pixel",
            LaunchMode::VirtualDisplay,
            &opts,
            &vd,
            &cam,
            None,
            None,
            false,
        );
        assert!(args.contains(&"--video-buffer=500".to_string()));
        assert!(args.contains(&"--audio-buffer=500".to_string()));

        opts.network_buffer_ms = 5000;
        let clamped_hi = build_scrcpy_args(
            "DEV1",
            "Pixel",
            LaunchMode::Physical,
            &opts,
            &vd,
            &cam,
            None,
            None,
            false,
        );
        assert!(clamped_hi.contains(&"--video-buffer=1000".to_string()));
        assert!(clamped_hi.contains(&"--audio-buffer=1000".to_string()));

        opts.network_buffer_ms = 10;
        let clamped_lo = build_scrcpy_args(
            "DEV1",
            "Pixel",
            LaunchMode::Camera,
            &opts,
            &vd,
            &cam,
            None,
            None,
            false,
        );
        assert!(clamped_lo.contains(&"--video-buffer=100".to_string()));
        assert!(clamped_lo.contains(&"--audio-buffer=100".to_string()));
    }

    #[test]
    fn supports_localized_titles_and_camera_custom_title() {
        let mut opts = MirrorOptions::default();
        let vd = VirtualDisplayOptions::default();
        let cam = CameraOptions::default();

        let vd_en = build_scrcpy_args_with_lang(
            "DEV1",
            "Pixel",
            LaunchMode::VirtualDisplay,
            &opts,
            &vd,
            &cam,
            None,
            None,
            false,
            crate::i18n::Language::En,
        );
        assert!(vd_en.contains(&"Pixel [Virtual Display]".to_string()));

        let cam_en = build_scrcpy_args_with_lang(
            "DEV1",
            "Pixel",
            LaunchMode::Camera,
            &opts,
            &vd,
            &cam,
            None,
            None,
            false,
            crate::i18n::Language::En,
        );
        assert!(cam_en.contains(&"Pixel [Back Camera]".to_string()));

        opts.custom_window_title = "My Studio Cam".to_string();
        let cam_custom = build_scrcpy_args_with_lang(
            "DEV1",
            "Pixel",
            LaunchMode::Camera,
            &opts,
            &vd,
            &cam,
            None,
            None,
            false,
            crate::i18n::Language::Zh,
        );
        assert!(cam_custom.contains(&"My Studio Cam".to_string()));
        assert!(!cam_custom.contains(&"Pixel [后置摄像头]".to_string()));
    }

    #[test]
    fn clamps_extreme_per_app_and_mirror_parameters() {
        let mut opts = MirrorOptions::default();
        opts.audio_bit_rate_kbps = 9999;
        opts.video_buffer_ms = 50000;
        let vd = VirtualDisplayOptions::default();
        let cam = CameraOptions::default();
        let ov = PerAppOverride {
            video_bit_rate_mbps: 999,
            max_fps: 999,
            ..PerAppOverride::default()
        };
        let args = build_scrcpy_args_with_lang(
            "DEV1",
            "Phone",
            LaunchMode::VirtualDisplay,
            &opts,
            &vd,
            &cam,
            Some(&ov),
            Some(("com.example.game", "Game")),
            false,
            crate::i18n::Language::Zh,
        );
        assert!(args.contains(&"--video-bit-rate=100M".to_string()));
        assert!(args.contains(&"--max-fps=360".to_string()));
        assert!(args.contains(&"--audio-bit-rate=512K".to_string()));
        assert!(args.contains(&"--video-buffer=2000".to_string()));
    }
}
