#[cfg(windows)]
pub fn run_webview_app(icon_rgba: Vec<u8>, icon_size: u32) -> Result<(), String> {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    use tao::dpi::{LogicalSize, PhysicalPosition};
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::window::{Icon as TaoIcon, WindowBuilder};
    use wry::http::{
        header::{ACCESS_CONTROL_ALLOW_ORIGIN, CACHE_CONTROL, CONTENT_TYPE},
        Response, StatusCode,
    };
    use wry::{DragDropEvent, WebContext, WebViewBuilder};

    use crate::adb;
    use crate::backend::{HostAction, ScrcpyBackend};
    use crate::paths;
    use crate::system;
    use crate::tray::TrayController;

    const EMBEDDED_HTML: &str = include_str!("../web/dist/index.html");

    #[derive(Debug)]
    enum UserEvent {
        Wake,
        Ipc(String),
        DropHover(bool),
        DropFiles(Vec<PathBuf>),
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let wake_proxy = proxy.clone();
    let on_wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let _ = wake_proxy.send_event(UserEvent::Wake);
    });

    let mut backend = ScrcpyBackend::new(Arc::clone(&on_wake));
    let media_cache = backend.media_cache();

    let win_icon = TaoIcon::from_rgba(icon_rgba.clone(), icon_size, icon_size).ok();
    let pos_valid = |x: i32, y: i32| (-4000..=10000).contains(&x) && (-4000..=10000).contains(&y);
    let (init_w, init_h, init_pos) = match backend.config.window_bounds {
        Some([x, y, w, h])
            if (320..=1600).contains(&w)
                && (640..=1400).contains(&h)
                && !(w == 393 && h == 852) =>
        {
            (w as f64, h as f64, pos_valid(x, y).then_some((x, y)))
        }
        Some([x, y, _, _]) => (428.0_f64, 888.0_f64, pos_valid(x, y).then_some((x, y))),
        _ => (428.0_f64, 888.0_f64, None),
    };
    let mut wb = WindowBuilder::new()
        .with_title("Scrcpy Desk")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top(backend.config.window_always_on_top)
        .with_inner_size(LogicalSize::new(init_w, init_h))
        .with_min_inner_size(LogicalSize::new(320.0_f64, 660.0_f64))
        .with_window_icon(win_icon);
    if let Some((x, y)) = init_pos {
        if (-3200..=6400).contains(&x) && (-200..=3200).contains(&y) {
            wb = wb.with_position(PhysicalPosition::new(x, y));
        }
    }
    let window = wb
        .build(&event_loop)
        .map_err(|e| format!("Failed to create window: {}", e))?;

    let (init_label, _) = backend.tray_snapshot();
    let mut tray = TrayController::new(
        icon_rgba,
        icon_size,
        icon_size,
        &init_label,
        &backend.config.pinned_tray_apps,
        backend.config.language,
        Arc::clone(&on_wake),
    );

    // Put WebView2 user-data directory inside our clean app cache folder
    let wv_data_dir = paths::cache_root_dir().join("webview2");
    let _ = std::fs::create_dir_all(&wv_data_dir);
    let mut web_context = WebContext::new(Some(wv_data_dir));

    let ipc_proxy = proxy.clone();
    let drop_proxy = proxy.clone();
    let proto_cache = Arc::clone(&media_cache);

    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_custom_protocol("scrcpydesk".into(), move |_wv_id, request| {
            let path = request.uri().path();
            let make_resp = |status: StatusCode, ctype: &str, cache: &str, body: std::borrow::Cow<'static, [u8]>| {
                Response::builder()
                    .status(status)
                    .header(CONTENT_TYPE, ctype)
                    .header(CACHE_CONTROL, cache)
                    .header(ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                    .body(body)
                    .unwrap_or_else(|_| Response::new(std::borrow::Cow::Borrowed(&b""[..])))
            };
            if path == "/" || path == "/index.html" || path.is_empty() {
                return make_resp(
                    StatusCode::OK,
                    "text/html; charset=utf-8",
                    "no-cache",
                    std::borrow::Cow::Borrowed(EMBEDDED_HTML.as_bytes()),
                );
            }
            if path == "/preview.jpg" {
                let bytes = proto_cache
                    .lock()
                    .ok()
                    .and_then(|g| g.preview_jpeg.clone());
                if let Some(jpeg) = bytes {
                    return make_resp(
                        StatusCode::OK,
                        "image/jpeg",
                        "no-store",
                        std::borrow::Cow::Owned(jpeg),
                    );
                }
                return make_resp(
                    StatusCode::NOT_FOUND,
                    "application/octet-stream",
                    "no-store",
                    std::borrow::Cow::Borrowed(&b""[..]),
                );
            }
            if let Some(rest) = path.strip_prefix("/icon/") {
                let clean_rest = rest.split('?').next().unwrap_or(rest);
                let raw_pkg = clean_rest.trim_end_matches(".png");
                let safe_pkg = !raw_pkg.is_empty()
                    && raw_pkg.len() <= 192
                    && !raw_pkg.contains("..")
                    && raw_pkg
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
                if safe_pkg {
                    let icon_dir = proto_cache
                        .lock()
                        .ok()
                        .map(|g| g.icon_dir.clone())
                        .unwrap_or_else(paths::icon_cache_dir);
                    let file = adb::icon_cache_file(&icon_dir, raw_pkg);
                    if let Ok(png) = std::fs::read(&file) {
                        return make_resp(
                            StatusCode::OK,
                            "image/png",
                            "public, max-age=86400",
                            std::borrow::Cow::Owned(png),
                        );
                    }
                }
                return make_resp(
                    StatusCode::NOT_FOUND,
                    "application/octet-stream",
                    "no-store",
                    std::borrow::Cow::Borrowed(&b""[..]),
                );
            }
            make_resp(
                StatusCode::NOT_FOUND,
                "text/plain; charset=utf-8",
                "no-store",
                std::borrow::Cow::Borrowed(&b"Not Found"[..]),
            )
        })
        .with_ipc_handler(move |req| {
            let body = req.body().to_string();
            let _ = ipc_proxy.send_event(UserEvent::Ipc(body));
        })
        .with_drag_drop_handler(move |ev| match ev {
            DragDropEvent::Enter { .. } => {
                let _ = drop_proxy.send_event(UserEvent::DropHover(true));
                true
            }
            DragDropEvent::Over { .. } => true,
            DragDropEvent::Leave => {
                let _ = drop_proxy.send_event(UserEvent::DropHover(false));
                true
            }
            DragDropEvent::Drop { paths, .. } => {
                let _ = drop_proxy.send_event(UserEvent::DropFiles(paths));
                true
            }
            _ => false,
        })
        .with_url("http://scrcpydesk.localhost/")
        .with_transparent(true)
        .with_devtools(cfg!(debug_assertions))
        .build(&window)
        .map_err(|e| format!("Failed to create WebView2: {}", e))?;

    // Background heartbeat thread wakes the event loop every 150ms for device polling & FPS updates
    {
        let tick_proxy = proxy.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(150));
            if tick_proxy.send_event(UserEvent::Wake).is_err() {
                break;
            }
        });
    }

    let mut last_tray_sync = std::time::Instant::now();
    let mut bounds_dirty_at: Option<std::time::Instant> = None;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        let mut should_tick = false;
        match event {
            Event::UserEvent(UserEvent::Wake) => {
                should_tick = true;
            }
            Event::UserEvent(UserEvent::Ipc(raw)) => {
                backend.handle_ipc_json(&raw);
                should_tick = true;
            }
            Event::UserEvent(UserEvent::DropHover(active)) => {
                backend.handle_os_drop_hover(active);
                should_tick = true;
            }
            Event::UserEvent(UserEvent::DropFiles(files)) => {
                backend.handle_os_drop_files(files, None);
                should_tick = true;
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(focused),
                ..
            } => {
                if focused && !window.is_minimized() {
                    backend.window_visible = true;
                    should_tick = true;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Moved(_) | WindowEvent::Resized(_),
                ..
            } => {
                backend.window_visible = !window.is_minimized();
                bounds_dirty_at = Some(std::time::Instant::now());
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                backend.request_close_window();
                should_tick = true;
            }
            Event::LoopDestroyed => {
                backend.shutdown_all();
            }
            _ => {}
        }

        if let Some(t) = bounds_dirty_at {
            if t.elapsed() >= Duration::from_millis(600) {
                bounds_dirty_at = None;
                if backend.window_visible && !window.is_minimized() {
                    if let Ok(pos) = window.outer_position() {
                        let scale = window.scale_factor().max(1.0);
                        let sz = window.inner_size().to_logical::<f64>(scale);
                        let w = sz.width.round() as i32;
                        let h = sz.height.round() as i32;
                        let pos_sane = (-4000..=10000).contains(&pos.x)
                            && (-4000..=10000).contains(&pos.y);
                        if pos_sane && (320..=1600).contains(&w) && (640..=1400).contains(&h) {
                            backend.config.window_bounds = Some([pos.x, pos.y, w, h]);
                            let _ = backend.config.save();
                        }
                    }
                }
            }
        }

        if should_tick {
            for cmd in tray.poll_commands() {
                backend.handle_tray_command(cmd);
            }

            let (pushes, host_actions) = backend.tick();
            if !pushes.is_empty() {
                let mut combined = String::new();
                for msg in pushes {
                    if let Ok(json) = serde_json::to_string(&msg) {
                        let safe_json = json
                            .replace('\u{2028}', "\\u2028")
                            .replace('\u{2029}', "\\u2029");
                        combined.push_str("window.__scrcpyReceive && window.__scrcpyReceive(");
                        combined.push_str(&safe_json);
                        combined.push_str(");\n");
                    }
                }
                if !combined.is_empty() {
                    let _ = webview.evaluate_script(&combined);
                }
            }

            for action in host_actions {
                match action {
                    HostAction::DragWindow => {
                        let _ = window.drag_window();
                    }
                    HostAction::MinimizeWindow => {
                        backend.window_visible = false;
                        window.set_minimized(true);
                    }
                    HostAction::MinimizeToTray => {
                        backend.window_visible = false;
                        window.set_visible(false);
                        tray.set_window_hidden(true);
                    }
                    HostAction::ShowWindow => {
                        backend.window_visible = true;
                        window.set_visible(true);
                        window.set_minimized(false);
                        window.set_focus();
                        tray.set_window_hidden(false);
                    }
                    HostAction::Quit => {
                        backend.shutdown_all();
                        *control_flow = ControlFlow::Exit;
                    }
                    HostAction::SetAlwaysOnTop(aot) => {
                        window.set_always_on_top(aot);
                    }
                    HostAction::SyncTitlebar { is_dark, r, g, b } => {
                        let _ = system::sync_main_window_titlebar_theme(is_dark, r, g, b);
                    }
                }
            }

            if last_tray_sync.elapsed() >= Duration::from_millis(600) {
                last_tray_sync = std::time::Instant::now();
                let (lbl, snap) = backend.tray_snapshot();
                tray.sync_state(&lbl, &backend.config.pinned_tray_apps, snap);
            }
        }
    });
}

#[cfg(not(windows))]
pub fn run_webview_app(_icon_rgba: Vec<u8>, _icon_size: u32) -> Result<(), String> {
    Err("Scrcpy Desk iOS 26 Liquid Glass WebView host targets Windows (Edge WebView2).".to_string())
}
