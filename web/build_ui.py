#!/usr/bin/env python3
"""
Assembles Scrcpy Desk v0.3.0 — 1:1 iOS 26 Liquid Glass UI on Native Windows Edge WebView2:
- Preserves 100% of ios_26_liquid_glass_1_1_simulator.html visuals, squircles, silk ribbons,
  4-page spring pager, Dynamic Island, Control Center, Notification Center, Haptic Touch & Jiggle Mode
- Eliminates Dock/Home icon duplication, wires real Android apps (all 86+ categorized in App Library),
  real Today View multi-device battery rings & pinned/recent apps, real Control Center brightness/volume/
  recording/power/mirroring hooks, frameless window drag, and desktop-grade Files & Settings Apps
- Compiles offline Tailwind CSS v3 inline (zero CDN dependency)
- Validates every JS block via `node --check`
"""
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "web"
BASE_HTML = WEB / "ios26_base.html"
INTEGRATION_JS = WEB / "scrcpy_integration.js"
OUT_HTML = WEB / "dist" / "index.html"


def replace_once(text: str, old: str, new: str, label: str) -> str:
    if old not in text:
        raise RuntimeError(f"Anchor not found for patch: {label}")
    return text.replace(old, new, 1)


def main() -> None:
    html = BASE_HTML.read_text(encoding="utf-8")
    integration_js = INTEGRATION_JS.read_text(encoding="utf-8")

    # 1. Title & Floating Titanium Phone Shell + Edit-Mode Polish CSS (injected AFTER Tailwind at </head>)
    shell_override_css = """  <style id="sd-shell-override">
    html, body {
      background: transparent !important;
      overflow: hidden;
    }
    .iphone-bezel {
      width: 413px !important;
      height: 872px !important;
      padding: 10px !important;
      border-radius: 65px !important;
      background: linear-gradient(145deg, #747882 0%, #34373f 22%, #1d1f24 50%, #444852 78%, #777b86 100%) !important;
      box-shadow:
        0 18px 42px -10px rgba(0, 0, 0, 0.55),
        0 0 0 1px rgba(255, 255, 255, 0.30),
        inset 0 0 0 1.5px rgba(0, 0, 0, 0.85) !important;
      cursor: grab;
    }
    .iphone-bezel:active { cursor: grabbing; }
    .hw-btn { display: block !important; }
    #phone-viewport {
      width: 393px !important;
      height: 852px !important;
      border-radius: 55px !important;
      box-shadow: inset 0 0 0 0.8px rgba(255, 255, 255, 0.12) !important;
      cursor: default;
    }
    #sd-bezel-drag-top {
      position: absolute;
      top: 0;
      left: 56px;
      right: 56px;
      height: 18px;
      z-index: 95;
      cursor: grab;
      display: flex;
      align-items: flex-start;
      justify-content: center;
      padding-top: 3px;
    }
    #sd-bezel-drag-top:active { cursor: grabbing; }
    #sd-bezel-drag-top::after {
      content: "";
      width: 42px;
      height: 3px;
      border-radius: 9999px;
      background: rgba(255, 255, 255, 0.24);
      transition: background 150ms ease, width 150ms ease;
    }
    #sd-bezel-drag-top:hover::after {
      width: 58px;
      background: rgba(255, 255, 255, 0.56);
    }
    #sd-win-controls {
      position: absolute;
      top: -6px;
      right: 14px;
      z-index: 9999;
      display: flex;
      align-items: center;
      gap: 5px;
      opacity: 0;
      transition: opacity 160ms ease;
    }
    .iphone-bezel:hover #sd-win-controls,
    #sd-win-controls:hover {
      opacity: 0.96;
    }
    #sd-win-controls button {
      width: 22px;
      height: 22px;
      border-radius: 9999px;
      border: 0.5px solid rgba(255,255,255,0.34);
      background: rgba(22, 24, 32, 0.84);
      backdrop-filter: blur(12px);
      -webkit-backdrop-filter: blur(12px);
      color: #fff;
      font-size: 11px;
      line-height: 1;
      display: flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      box-shadow: 0 3px 10px rgba(0, 0, 0, 0.42);
    }
    #sd-win-controls button:hover { background: rgba(52, 56, 70, 0.96); }
    #sd-win-controls button.sd-win-close:hover { background: #FF3B30; border-color: #FF3B30; }

    /* Edit Mode Polish: hide widget switcher button & keep dot clear of (-) remove badge */
    body.is-home-editing [data-sd-switch-dev] {
      pointer-events: none !important;
      opacity: 0.35;
    }
    body.is-home-editing #sd-widget-dot {
      transform: translateX(12px);
      transition: transform 180ms ease;
    }
  </style>"""

    html = replace_once(
        html,
        "<title>iOS 26 — Liquid Glass 1:1 Simulator</title>",
        "<title>Scrcpy Desk — iOS 26 Liquid Glass</title>",
        "title",
    )

    # Inject top bezel drag strip + bezel-mounted hover controls inside .iphone-bezel (never overlapping iOS battery icon!)
    html = replace_once(
        html,
        '    <div class="iphone-bezel">',
        """    <div class="iphone-bezel">
      <div id="sd-bezel-drag-top" title="按住拖动手机外壳移动窗口"></div>
      <div id="sd-win-controls">
        <button type="button" title="最小化" onclick="window.__sdPost && window.__sdPost({cmd:'minimize_window'})">—</button>
        <button type="button" class="sd-win-close" title="关闭" onclick="window.__sdPost && window.__sdPost({cmd:'close_window'})">✕</button>
      </div>""",
        "bezel_shell_controls",
    )

    # Force physical titanium phone shell ALWAYS visible (never strip bezel when window width <= 520px)
    html = replace_once(
        html,
        """    function scalePhoneStage() {
      const stage = document.getElementById('iphone-stage');
      isMobileFullscreen = window.innerWidth <= 520;
      document.body.classList.toggle('is-mobile-fullscreen', isMobileFullscreen);
      if (isMobileFullscreen) {
        // Keep exact 393x852 internal layout and proportionally scale to fit any phone screen
        const scaleX = window.innerWidth / 393;
        const scaleY = window.innerHeight / 852;
        stageScale = Math.min(scaleX, scaleY);
        stage.style.transform = `scale(${stageScale.toFixed(4)})`;
      } else {
        const pad = 20;
        const scaleX = (window.innerWidth - pad) / 405;
        const scaleY = (window.innerHeight - pad) / 864;
        stageScale = Math.min(1, scaleX, scaleY);
        stage.style.transform = `scale(${stageScale.toFixed(4)})`;
      }""",
        """    function scalePhoneStage() {
      const stage = document.getElementById('iphone-stage');
      isMobileFullscreen = false;
      document.body.classList.remove('is-mobile-fullscreen');
      const pad = 16;
      const scaleX = (window.innerWidth - pad) / 417;
      const scaleY = (window.innerHeight - pad) / 876;
      stageScale = Math.min(1, scaleX, scaleY);
      stage.style.transform = `scale(${stageScale.toFixed(4)})`;""",
        "always_show_phone_shell",
    )

    # 2. Register Scrcpy Desk native apps into ALL_APPS & OPENABLE_APP_IDS
    extra_apps = """      { id: 'mirror', name: '投屏', py: 'T', bg: 'linear-gradient(180deg, #38BDF8 0%, #007AFF 100%)', cat: '实用工具', darkStatus: true, actions: ['实体主屏投屏', '停止主屏投屏', '独立虚拟桌面', '打开摄像头', '停止全部投屏'] },
      { id: 'vd', name: '虚拟屏', py: 'X', bg: 'linear-gradient(180deg, #C084FC 0%, #7C3AED 100%)', cat: '实用工具', darkStatus: true, actions: ['打开虚拟桌面', '关闭全部虚拟屏', '虚拟显示器设置'] },
      { id: 'wireless', name: '无线配对', py: 'W', bg: 'linear-gradient(180deg, #34D399 0%, #059669 100%)', cat: '实用工具', darkStatus: true, actions: ['生成配对二维码', 'USB 转无线连接'] },
"""
    html = replace_once(
        html,
        "    const ALL_APPS = [\n",
        "    const ALL_APPS = [\n" + extra_apps,
        "ALL_APPS",
    )
    html = replace_once(
        html,
        "const OPENABLE_APP_IDS = new Set(['clock', 'messages', 'phone', 'settings', 'files', 'appstore', 'calculator', 'music']);",
        "const OPENABLE_APP_IDS = new Set(['mirror', 'vd', 'wireless', 'camera', 'photos', 'settings', 'files', 'clock', 'calculator', 'music', 'messages', 'phone', 'appstore']);",
        "OPENABLE_APP_IDS",
    )

    # 3. Crisp iOS 26 SVG icons for mirror, vd, wireless, and dynamic Android apps
    extra_icons = """        case 'mirror': return `${sheen}<svg class="relative z-10 w-[74%] h-[74%]" viewBox="0 0 48 48" fill="none"><rect x="6" y="10" width="26" height="19" rx="4.5" stroke="#FFF" stroke-width="3.2"/><rect x="26" y="18" width="16" height="22" rx="4" fill="#FFF"/><circle cx="34" cy="36.2" r="1.4" fill="#007AFF"/><path d="M13 35H22" stroke="#FFF" stroke-width="3" stroke-linecap="round"/></svg>`;
        case 'vd': return `${sheen}<svg class="relative z-10 w-[74%] h-[74%]" viewBox="0 0 48 48" fill="none"><rect x="7" y="10" width="24" height="18" rx="4" fill="rgba(255,255,255,0.45)"/><rect x="17" y="18" width="24" height="20" rx="4.5" fill="#FFF"/><circle cx="23" cy="24" r="2" fill="#7C3AED"/><circle cx="29" cy="24" r="2" fill="#C084FC"/></svg>`;
        case 'wireless': return `${sheen}<svg class="relative z-10 w-[76%] h-[76%]" viewBox="0 0 48 48" fill="none"><path d="M10 20.5C17.8 13.5 30.2 13.5 38 20.5" stroke="#FFF" stroke-width="3.4" stroke-linecap="round"/><path d="M15.5 26.5C20.2 22.2 27.8 22.2 32.5 26.5" stroke="#FFF" stroke-width="3.4" stroke-linecap="round"/><circle cx="24" cy="33.5" r="3.2" fill="#FFF"/></svg>`;
"""
    html = replace_once(
        html,
        "      switch (id) {\n",
        """      if (id && id.startsWith('android:')) {
        const pkg = id.slice(8);
        const appMeta = APP_BY_ID[id];
        const ch = (appMeta && appMeta.name ? appMeta.name[0] : 'A').toUpperCase();
        const hasIc = window.SD && window.SD.cached_icons && window.SD.cached_icons.has(pkg);
        const url = `http://scrcpydesk.localhost/icon/${encodeURIComponent(pkg)}.png`;
        if (!hasIc && window.__sdPost) window.__sdPost({ cmd: 'request_app_icon', package: pkg });
        return `${sheen}<img data-android-icon="${pkg.replace(/"/g, '&quot;')}" src="${hasIc ? url : ''}" class="${hasIc ? '' : 'hidden'} relative z-10 w-full h-full object-cover" alt="" onerror="this.classList.add('hidden')"><span class="absolute inset-0 flex items-center justify-center text-white font-semibold text-[22px] ${hasIc ? 'opacity-0' : ''}">${ch}</span>`;
      }
      switch (id) {\n"""
        + extra_icons,
        "renderIOSIconSVG",
    )

    # 4. Update Photos -> 截屏, Camera -> 摄像头, Settings actions
    html = replace_once(
        html,
        "{ id: 'photos', name: '照片', py: 'Z', bg: '#FFFFFF', cat: '娱乐', darkStatus: true, actions: ['最近项目', '个人收藏', '搜索照片'] },",
        "{ id: 'photos', name: '截屏', py: 'J', bg: '#FFFFFF', cat: '实用工具', darkStatus: true, actions: ['立即截屏', '打开截图目录'] },",
        "photos_entry",
    )
    html = replace_once(
        html,
        "{ id: 'camera', name: '相机', py: 'X', bg: 'linear-gradient(180deg, #EAEAF0 0%, #B4B8C0 100%)', cat: '娱乐', darkStatus: false, actions: ['自拍', '录制视频', '拍摄人像'] },",
        "{ id: 'camera', name: '摄像头', py: 'S', bg: 'linear-gradient(180deg, #EAEAF0 0%, #B4B8C0 100%)', cat: '实用工具', darkStatus: true, actions: ['立即打开摄像头', '摄像头参数设置'] },",
        "camera_entry",
    )
    html = replace_once(
        html,
        "{ id: 'settings', name: '设置', py: 'S', bg: 'linear-gradient(180deg, #E2E4E9 0%, #8E929B 100%)', cat: '实用工具', darkStatus: true, actions: ['无线局域网', '蓝牙', '电池'] },",
        "{ id: 'settings', name: '设置', py: 'S', bg: 'linear-gradient(180deg, #E2E4E9 0%, #8E929B 100%)', cat: '实用工具', darkStatus: true, actions: ['虚拟显示器', '画质与弱网缓冲', '无线调试与配对', '显示与外观'] },",
        "settings_entry",
    )

    # 5. ZERO duplication between Home Screen Page 1 and Dock (Item 13!)
    # Dock hosts the 4 highest-frequency apps: mirror | vd | files | settings
    # Page 1 hosts 2x2 Live Preview Widget + 4 unique utility tools (wireless, camera, photos, clock) + 12 real Android apps (rows 2, 3, 4)!
    html = replace_once(
        html,
        """    let page1Items = [
      { kind: 'widget', id: 'w-weather', row: 0, col: 0, w: 2, h: 2 },
      { kind: 'app', id: 'facetime', row: 0, col: 2 },
      { kind: 'app', id: 'calendar', row: 0, col: 3 },
      { kind: 'app', id: 'photos', row: 1, col: 2 },
      { kind: 'app', id: 'camera', row: 1, col: 3 },
      { kind: 'app', id: 'mail', row: 2, col: 0 },
      { kind: 'app', id: 'clock', row: 2, col: 1 },
      { kind: 'app', id: 'maps', row: 2, col: 2 },
      { kind: 'app', id: 'weather', row: 2, col: 3 },
      { kind: 'app', id: 'notes', row: 3, col: 0 },
      { kind: 'app', id: 'reminders', row: 3, col: 1 },
      { kind: 'app', id: 'appstore', row: 3, col: 2 },
      { kind: 'app', id: 'settings', row: 3, col: 3 },
      { kind: 'app', id: 'calculator', row: 4, col: 0 },
      { kind: 'app', id: 'health', row: 4, col: 1 },
      { kind: 'app', id: 'wallet', row: 4, col: 2 },
      { kind: 'app', id: 'music', row: 4, col: 3 },
    ];""",
        """    let page1Items = [
      { kind: 'widget', id: 'w-weather', row: 0, col: 0, w: 2, h: 2 },
      { kind: 'app', id: 'wireless', row: 0, col: 2 },
      { kind: 'app', id: 'camera', row: 0, col: 3 },
      { kind: 'app', id: 'photos', row: 1, col: 2 },
      { kind: 'app', id: 'clock', row: 1, col: 3 },
    ];""",
        "page1Items",
    )

    html = replace_once(
        html,
        "let dockItems = ['phone', 'safari', 'messages', 'music'];",
        "let dockItems = ['mirror', 'vd', 'files', 'settings'];",
        "dockItems",
    )

    # 6. Replace 2x2 w-weather widget with authentic 158x158 Live Device Preview Squircle + direct device switcher trigger (Items 9 & 38!)
    old_weather_widget = """      if (activeSubId === 'w-weather') {
        const w = WEATHER_CITIES[weatherCityIdx];
        wName = '天气'; targetApp = APP_BY_ID.weather;
        wrap.innerHTML = `
          <div class="jiggle-wrap w-full flex flex-col items-center relative ${jig}" style="${jigDelay}">
            ${rmBadge}
            <div>
              <article class="widget-card ios-widget-squircle w-[158px] h-[158px] p-3.5 flex flex-col justify-between cursor-pointer transition-transform duration-150" style="background: linear-gradient(160deg, #1E6FD9 0%, #4BA3F5 100%); box-shadow: 0 12px 26px -8px rgba(0,0,0,0.28), inset 0 0 0 0.5px rgba(255,255,255,0.28);">
                <div class="flex items-start justify-between">
                  <div>
                    <p class="text-[12px] font-semibold leading-tight">${w.city}</p>
                    <p class="text-[36px] font-light leading-none mt-1 tabular-nums">${w.temp}</p>
                  </div>
                  <svg class="w-8 h-8 text-[#FFD60A]" viewBox="0 0 24 24" fill="currentColor"><circle cx="12" cy="12" r="5"/><path d="M12 1v2M12 21v2M4.22 4.22l1.42 1.42M18.36 18.36l1.42 1.42M1 12h2M21 12h2M4.22 19.78l1.42-1.42M18.36 5.64l1.42-1.42" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>
                </div>
                <div>
                  <p class="text-[11.5px] font-medium">${w.cond}</p>
                  <p class="text-[10.5px] text-white/85 tabular-nums">${w.range}</p>
                </div>
              </article>
            </div>
            <span class="ios-label">天气</span>
          </div>
        `;"""

    new_device_widget = """      if (activeSubId === 'w-weather') {
        const sd = window.SD || {};
        const dev = (sd.devices || []).find((d) => d.serial === sd.selected_serial) || null;
        const online = dev && dev.state === 'Online';
        const sessions = sd.active_sessions || [];
        const running = sessions.length > 0;
        const devTitle = dev ? ((sd.config && sd.config.device_aliases && sd.config.device_aliases[dev.serial]) || (dev.model ? dev.model.replace(/_/g, ' ') : dev.serial)) : '未连接设备';
        const subTxt = running ? `投屏中 ${sessions[0].fps ? sessions[0].fps + ' FPS' : 'Live'}` : (online ? `${dev.connection === 'Wifi' ? 'Wi-Fi' : 'USB'}${dev.battery_level != null ? ' · ' + dev.battery_level + '%' : ''}` : '轻点连接或切换');
        const hasPrev = online && sd.preview_gen > 0;
        wName = '投屏预览'; targetApp = APP_BY_ID.mirror;
        wrap.innerHTML = `
          <div class="jiggle-wrap w-full flex flex-col items-center relative ${jig}" style="${jigDelay}">
            ${rmBadge}
            <div>
              <article id="sd-home-device-widget" class="widget-card ios-widget-squircle w-[158px] h-[158px] p-3.5 flex flex-col justify-between cursor-pointer transition-transform duration-150 relative overflow-hidden" style="background: linear-gradient(155deg, #174999 0%, #1F6ED4 52%, #3194EA 100%); box-shadow: 0 12px 26px -8px rgba(0,0,0,0.34), inset 0 0 0 0.5px rgba(255,255,255,0.22);">
                <img id="sd-widget-preview-img" src="${hasPrev ? 'http://scrcpydesk.localhost/preview.jpg?v=' + sd.preview_gen : ''}" class="${hasPrev ? '' : 'hidden'} absolute inset-0 w-full h-full object-cover opacity-90 pointer-events-none" alt="">
                <div class="absolute inset-0 pointer-events-none" style="background: linear-gradient(180deg, rgba(6,12,26,0.42) 0%, rgba(6,12,26,0.06) 44%, rgba(6,12,26,0.74) 100%);"></div>
                <div class="relative z-10 flex items-center justify-between gap-1.5">
                  <span id="sd-widget-dot" class="w-2.5 h-2.5 rounded-full shrink-0" style="background:${running ? '#30D158' : online ? '#38BDF8' : '#FF9F0A'}; box-shadow: 0 0 8px rgba(255,255,255,0.45);"></span>
                  <button type="button" data-sd-switch-dev="1" class="px-2 py-0.5 rounded-full text-[10px] font-semibold text-white bg-black/35 backdrop-blur-md active:scale-95">${running ? '运行中' : online ? '切换 ▾' : '未连接'}</button>
                </div>
                <div id="sd-widget-placeholder" class="${hasPrev ? 'hidden' : ''} relative z-10 flex items-center justify-center opacity-40 pointer-events-none">
                  <svg class="w-10 h-10 text-white" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="6" y="2" width="12" height="20" rx="3"/><line x1="10" y1="18.5" x2="14" y2="18.5" stroke-linecap="round"/></svg>
                </div>
                <div class="relative z-10">
                  <p id="sd-widget-dev-name" class="text-[13px] font-semibold text-white truncate drop-shadow">${devTitle}</p>
                  <p id="sd-widget-dev-sub" class="text-[10.5px] text-white/85 tabular-nums truncate mt-0.5">${subTxt}</p>
                </div>
              </article>
            </div>
            <span class="ios-label">投屏预览</span>
          </div>
        `;"""
    html = replace_once(html, old_weather_widget, new_device_widget, "w-weather -> w-device")

    # 7. Hook openAppMenu Haptic Touch context actions (Items 35, 39, 42)
    old_menu_click = """            if (app.id === 'music' && label === '播放 / 暂停') {
              isPlaying = !isPlaying; syncMediaUI();
              showDynamicIslandAlert(TRACKS[trackIdx].title, isPlaying ? '播放中' : '已暂停', '#FA2D48');
            } else if (app.id === 'music' && label === '下一首') {
              trackIdx = (trackIdx + 1) % TRACKS.length; isPlaying = true; syncMediaUI();
              showDynamicIslandAlert(TRACKS[trackIdx].title, '下一首', '#FA2D48');
            } else {
              launchApp(sq, app);
            }"""

    new_menu_click = """            if (app.androidPkg) {
              if (label === '虚拟显示器打开') window.__sdPost({ cmd: 'start_session', mode: 'VirtualDisplay', package: app.androidPkg, app_name: app.name });
              else if (label === '实体主屏打开') window.__sdPost({ cmd: 'start_session', mode: 'Physical', package: app.androidPkg, app_name: app.name });
              else if (label === '自定义画面参数') window.__sdOpenAppOverrideModal(app.androidPkg, app.name);
              else if (label.includes('常用应用')) window.__sdPost({ cmd: 'toggle_pinned_app', package: app.androidPkg, name: app.name });
              else if (label === '创建桌面快捷方式') window.__sdPost({ cmd: 'create_shortcut', package: app.androidPkg, name: app.name });
            } else if (app.id === 'mirror') {
              if (label === '实体主屏投屏') window.__sdPost({ cmd: 'start_session', mode: 'Physical' });
              else if (label === '停止主屏投屏') window.__sdPost({ cmd: 'stop_mode', mode: 'Physical' });
              else if (label === '独立虚拟桌面') window.__sdPost({ cmd: 'start_session', mode: 'VirtualDisplay' });
              else if (label === '打开摄像头') window.__sdPost({ cmd: 'start_session', mode: 'Camera' });
              else if (label === '停止全部投屏') window.__sdPost({ cmd: 'stop_all_sessions' });
              else launchApp(sq, app);
            } else if (app.id === 'vd') {
              if (label === '打开虚拟桌面') window.__sdPost({ cmd: 'start_session', mode: 'VirtualDisplay' });
              else if (label === '关闭全部虚拟屏') window.__sdPost({ cmd: 'stop_mode', mode: 'VirtualDisplay' });
              else if (label === '虚拟显示器设置') window.__sdOpenSettingsSubpage('vd');
              else launchApp(sq, app);
            } else if (app.id === 'wireless') {
              if (label === '生成配对二维码') { launchApp(sq, app); window.__sdPost({ cmd: 'wireless_qr_start' }); }
              else if (label === 'USB 转无线连接') window.__sdPost({ cmd: 'wireless_enable_tcpip' });
              else launchApp(sq, app);
            } else if (app.id === 'camera') {
              if (label === '立即打开摄像头') window.__sdPost({ cmd: 'start_session', mode: 'Camera' });
              else window.__sdOpenSettingsSubpage('camera');
            } else if (app.id === 'photos') {
              if (label === '打开截图目录') window.__sdPost({ cmd: 'open_folder', path: 'capture' });
              else window.__sdPost({ cmd: 'take_screenshot' });
            } else if (app.id === 'settings') {
              const subMap = { '虚拟显示器': 'vd', '画质与弱网缓冲': 'video', '无线调试与配对': 'wireless', '显示与外观': 'display' };
              window.__sdOpenSettingsSubpage(subMap[label] || null);
            } else if (app.id === 'music' && label === '播放 / 暂停') {
              isPlaying = !isPlaying; syncMediaUI();
              showDynamicIslandAlert(TRACKS[trackIdx].title, isPlaying ? '播放中' : '已暂停', '#FA2D48');
            } else if (app.id === 'music' && label === '下一首') {
              trackIdx = (trackIdx + 1) % TRACKS.length; isPlaying = true; syncMediaUI();
              showDynamicIslandAlert(TRACKS[trackIdx].title, '下一首', '#FA2D48');
            } else {
              launchApp(sq, app);
            }"""
    html = replace_once(html, old_menu_click, new_menu_click, "openAppMenu")

    # 8. Hook launchApp: respect config.launch_mode when tapping Android apps (Item 42)
    html = replace_once(
        html,
        "    function launchApp(sourceEl, app, opts = {}) {\n      if (!app || !OPENABLE_APP_IDS.has(app.id)) return;",
        """    function launchApp(sourceEl, app, opts = {}) {
      if (!app) return;
      if (app.androidPkg) {
        haptic('light');
        const prefMode = (window.SD && window.SD.config && window.SD.config.launch_mode === 'Physical') ? 'Physical' : 'VirtualDisplay';
        window.__sdPost({ cmd: 'start_session', mode: prefMode, package: app.androidPkg, app_name: app.name });
        showDynamicIslandAlert(prefMode === 'Physical' ? '主屏打开' : '虚拟屏启动', app.name, '#0A84FF');
        return;
      }
      if (app.id === 'photos') {
        haptic('light');
        window.__sdPost({ cmd: 'take_screenshot' });
        return;
      }
      if (!OPENABLE_APP_IDS.has(app.id)) return;""",
        "launchApp",
    )

    # 9. Hook buildAppUI for settings, files, mirror, wireless, vd, camera
    html = replace_once(
        html,
        "      if (app.id === 'settings') {",
        """      if (window.SD) window.SD.activeAppRerender = null;
      if (app.id === 'mirror') { window.__renderScrcpyMirror(appContent); return; }
      if (app.id === 'wireless') { window.__renderScrcpyWireless(appContent); return; }
      if (app.id === 'vd') { window.__renderScrcpyVdHub(appContent); return; }
      if (app.id === 'camera') { window.__renderScrcpySettings(appContent, { subpage: 'camera' }); return; }
      if (app.id === 'settings') { window.__renderScrcpySettings(appContent, appOpts); return; }
      if (false && app.id === 'settings') {""",
        "buildAppUI_settings_and_apps",
    )

    html = replace_once(
        html,
        "      if (app.id === 'files') {",
        "      if (app.id === 'files') { window.__renderScrcpyFiles(appContent); return; }\n      if (false && app.id === 'files') {",
        "buildAppUI_files",
    )

    # 10. Clear SD.activeAppRerender when closing active app
    html = replace_once(
        html,
        "    function closeActiveApp(velY = null, fromDrag = null, velX = 0, onClosed = null) {",
        "    function closeActiveApp(velY = null, fromDrag = null, velX = 0, onClosed = null) {\n      if (window.SD) window.SD.activeAppRerender = null;",
        "closeActiveApp",
    )

    # 11. Control Center real hooks: Dark Mode, Physical-only Mirroring (Item 39), Real Screen Recording (Item 45),
    #     Real Brightness & Volume ADB sliders (Item 22), and Power Sheet (Item 26)
    html = replace_once(
        html,
        """      } else if (k === 'darkmode') {
        sysState.darkmode = !sysState.darkmode;""",
        """      } else if (k === 'darkmode') {
        sysState.darkmode = !sysState.darkmode;
        if (window.__sdSaveConfig) window.__sdSaveConfig((c) => { c.theme = sysState.darkmode ? 'Dark' : 'Light'; });""",
        "cc_darkmode_sync",
    )
    html = replace_once(
        html,
        """      } else if (k === 'mirroring') {
        sysState.mirroring = !sysState.mirroring;""",
        """      } else if (k === 'mirroring') {
        sysState.mirroring = !sysState.mirroring;
        if (window.__sdPost) {
          if (sysState.mirroring) window.__sdPost({ cmd: 'start_session', mode: 'Physical' });
          else window.__sdPost({ cmd: 'stop_mode', mode: 'Physical' });
        }""",
        "cc_mirroring_sync",
    )
    html = replace_once(
        html,
        """              sysState.screenrec = true;
              screenRecStartMs = performance.now();
              haptic('medium');
              syncSystemUI();
              if (ccProgress > 0.2) closeControlCenter();
              showDynamicIslandAlert('屏幕录制', '录制中', '#FF453A');""",
        """              sysState.screenrec = true;
              screenRecStartMs = performance.now();
              haptic('medium');
              syncSystemUI();
              if (ccProgress > 0.2) closeControlCenter();
              if (window.__sdPost) window.__sdPost({ cmd: 'start_session', mode: 'Physical', record: true });
              showDynamicIslandAlert('屏幕录制', 'MP4 录制中', '#FF453A');""",
        "cc_screenrec_start",
    )
    html = replace_once(
        html,
        """          haptic('success');
          showDynamicIslandAlert('屏幕录制已保存', `已存至「照片」(${durStr})`, '#30D158');""",
        """          haptic('success');
          if (window.__sdPost && window.SD && window.SD.selected_serial) {
            window.__sdPost({ cmd: 'stop_session', key: window.SD.selected_serial + '::record' });
          }
          showDynamicIslandAlert('屏幕录制已保存', `已保存至截图/录制目录 (${durStr})`, '#30D158');""",
        "cc_screenrec_stop",
    )
    html = replace_once(
        html,
        "      document.getElementById('screen-brightness-overlay').style.opacity = ((100 - brightnessVal) * 0.0068).toFixed(3);",
        """      document.getElementById('screen-brightness-overlay').style.opacity = ((100 - brightnessVal) * 0.0068).toFixed(3);
      if (window.__sdThrottleBrightness) window.__sdThrottleBrightness(Math.round(brightnessVal));""",
        "cc_brightness_sync",
    )
    html = replace_once(
        html,
        "      if (typeof MusicAudioEngine !== 'undefined') MusicAudioEngine.updateVolume();",
        """      if (typeof MusicAudioEngine !== 'undefined') MusicAudioEngine.updateVolume();
      if (window.__sdThrottleVolume) window.__sdThrottleVolume(Math.round(volumeVal));""",
        "cc_volume_sync",
    )
    # Hook Power Slider to show real Scrcpy power actions (Sleep / Reboot / Stop All / Quit)
    html = replace_once(
        html,
        "    const powerThumbSpring = bindHorizontalActionSlider('power-slider-thumb', 'power-slider-label', () => {",
        """    const powerThumbSpring = bindHorizontalActionSlider('power-slider-thumb', 'power-slider-label', () => {
      if (window.__sdPost) {
        closeStandalonePowerSheet();
        closeControlCenter();
        window.__sdPost({ cmd: 'close_window' });
        return;
      }""",
        "cc_power_slider_hook",
    )

    # 12. Hook Notification Center: click real notification -> launch app in Virtual Display; dismiss -> sync backend (Item 43)
    html = replace_once(
        html,
        """          setTimeout(() => {
            notifications = notifications.filter((item) => item.id !== n.id);
            renderNotifications();
          }, 190);""",
        """          if (n.realKey && window.__sdPost) window.__sdPost({ cmd: 'dismiss_notification', key: n.realKey });
          setTimeout(() => {
            notifications = notifications.filter((item) => item.id !== n.id);
            renderNotifications();
          }, 190);""",
        "notif_dismiss_sync",
    )
    html = replace_once(
        html,
        """            setTimeout(() => {
              notifications = notifications.filter((item) => item.id !== n.id);
              renderNotifications();
            }, 200);""",
        """            if (n.realKey && window.__sdPost) window.__sdPost({ cmd: 'dismiss_notification', key: n.realKey });
            setTimeout(() => {
              notifications = notifications.filter((item) => item.id !== n.id);
              renderNotifications();
            }, 200);""",
        "notif_swipe_dismiss_sync",
    )
    html = replace_once(
        html,
        """            const openTarget = () => {
              launchApp(rowWrap, app, { fromOverlay: true, returnRadius: 22 });
              closeNotificationCenter();
            };""",
        """            const openTarget = () => {
              if (n.androidPkg && window.__sdPost) {
                window.__sdPost({ cmd: 'start_session', mode: 'VirtualDisplay', app_package: n.androidPkg, app_name: n.title || n.androidPkg });
                closeNotificationCenter();
                return;
              }
              launchApp(rowWrap, app, { fromOverlay: true, returnRadius: 22 });
              closeNotificationCenter();
            };""",
        "notif_click_open_vd",
    )
    html = replace_once(
        html,
        """      if (diMode === 'compact' && Math.abs(dy) < 10) {
        const primary = getActiveDIActivities()[0];
        if (!primary) {
          diScale.setTarget(1.05);
          setTimeout(() => diScale.setTarget(1), 120);
          return;
        }""",
        """      if (diMode === 'idle' && Math.abs(dy) < 10) {
        if (typeof window.__sdOpenDeviceSwitcher === 'function') window.__sdOpenDeviceSwitcher();
        return;
      }
      if (diMode === 'compact' && Math.abs(dy) < 10) {
        const primary = getActiveDIActivities()[0];
        if (!primary) {
          if (typeof window.__sdOpenDeviceSwitcher === 'function') { window.__sdOpenDeviceSwitcher(); return; }
          diScale.setTarget(1.05);
          setTimeout(() => diScale.setTarget(1), 120);
          return;
        }""",
        "di_click_device_switcher",
    )

    # 12b. Fix Today View (负一屏) & Home Pager swipe bug when mouse leaves WebView2 window!
    #      Acquire pointer capture on horizontal/spotlight lock + finalize cleanly on pointercancel, blur, or e.buttons===0
    html = replace_once(
        html,
        """    // Home Screen Pager + Blank Long-Press Edit Mode + Tap Blank to Exit Edit Mode + Interactive Spotlight Pull
    let blankHoldTimer = null, editBlankDown = false, editBlankStartX = 0, editBlankStartY = 0;""",
        """    // Home Screen Pager + Blank Long-Press Edit Mode + Tap Blank to Exit Edit Mode + Interactive Spotlight Pull
    let blankHoldTimer = null, editBlankDown = false, editBlankStartX = 0, editBlankStartY = 0, activeDesktopPid = null;""",
        "pager_pid_var",
    )
    html = replace_once(
        html,
        """        // Vertical downward drag on Page 1 / Page 2 -> 1:1 Interactive Spotlight!
        if (!isEditMode && dy > 10 && Math.abs(dy) > Math.abs(dx) * 1.15 && (currentPage === 1 || currentPage === 2)) {
          swipePending = false;
          spotlightDragging = true;
          suppressPagerClick = true;
          renderSpotlight('');
          startY = lastY = e.clientY;
          return;
        }
        // Vertical scroll inside Today View (0) or App Library (3)
        if (Math.abs(dy) > 12 && Math.abs(dy) > Math.abs(dx) * 1.2) {
          swipePending = false;
          return;
        }
        // Horizontal drag -> 1:1 Pager!
        if (Math.abs(dx) > 7 && Math.abs(dx) > Math.abs(dy)) {
          swiping = true; swipePending = false; suppressPagerClick = true;
          startX = lastX = e.clientX; startOff = pageSpring.value;
          if (currentPage === 1 || currentPage === 2) showPageDotsTemporarily(true);
        } else return;""",
        """        // Vertical downward drag on Page 1 / Page 2 -> 1:1 Interactive Spotlight!
        if (!isEditMode && dy > 10 && Math.abs(dy) > Math.abs(dx) * 1.15 && (currentPage === 1 || currentPage === 2)) {
          swipePending = false;
          spotlightDragging = true;
          suppressPagerClick = true;
          activeDesktopPid = e.pointerId;
          try { desktopShell.setPointerCapture(e.pointerId); } catch (_) {}
          renderSpotlight('');
          startY = lastY = e.clientY;
          return;
        }
        // Vertical scroll inside Today View (0) or App Library (3)
        if (Math.abs(dy) > 12 && Math.abs(dy) > Math.abs(dx) * 1.2) {
          swipePending = false;
          return;
        }
        // Horizontal drag -> 1:1 Pager!
        if (Math.abs(dx) > 7 && Math.abs(dx) > Math.abs(dy)) {
          swiping = true; swipePending = false; suppressPagerClick = true;
          activeDesktopPid = e.pointerId;
          try { desktopShell.setPointerCapture(e.pointerId); } catch (_) {}
          startX = lastX = e.clientX; startOff = pageSpring.value;
          if (currentPage === 1 || currentPage === 2) showPageDotsTemporarily(true);
        } else return;""",
        "pager_capture_lock",
    )
    html = replace_once(
        html,
        """    window.addEventListener('pointerup', (e) => {
      clearTimeout(blankHoldTimer);
      if (editBlankDown && isEditMode && !swiping) {
        const dist = Math.hypot((e.clientX - editBlankStartX) / stageScale, (e.clientY - editBlankStartY) / stageScale);
        if (dist < 8) setHomeEditMode(false);
      }
      editBlankDown = false;
      swipePending = false;

      if (spotlightDragging) {
        spotlightDragging = false;
        setTimeout(() => { suppressPagerClick = false; }, 60);
        const sdy = (e.clientY - startY) / stageScale;
        if (sdy > 58 || vy > 420) openSpotlight(Math.max(0, vy / 220));
        else closeSpotlight();
        return;
      }

      if (!swiping) return;
      swiping = false;
      setTimeout(() => { suppressPagerClick = false; }, 60);
      const dx = (e.clientX - startX) / stageScale;
      const clampedVx = Math.max(-2400, Math.min(2400, vx));
      const navPages = getNavigablePages();
      const curNavIdx = Math.max(0, navPages.indexOf(currentPage));
      if ((dx < -65 || vx < -320) && curNavIdx < navPages.length - 1) goToPage(navPages[curNavIdx + 1], clampedVx);
      else if ((dx > 65 || vx > 320) && curNavIdx > 0) goToPage(navPages[curNavIdx - 1], clampedVx);
      else goToPage(currentPage, clampedVx * 0.5);
    });""",
        """    const finishDesktopSwipe = (e) => {
      clearTimeout(blankHoldTimer);
      if (activeDesktopPid != null) {
        try { desktopShell.releasePointerCapture(activeDesktopPid); } catch (_) {}
        activeDesktopPid = null;
      }
      const cx = e && typeof e.clientX === 'number' ? e.clientX : lastX;
      const cy = e && typeof e.clientY === 'number' ? e.clientY : lastY;
      if (editBlankDown && isEditMode && !swiping) {
        const dist = Math.hypot((cx - editBlankStartX) / stageScale, (cy - editBlankStartY) / stageScale);
        if (dist < 8) setHomeEditMode(false);
      }
      editBlankDown = false;
      swipePending = false;

      if (spotlightDragging) {
        spotlightDragging = false;
        setTimeout(() => { suppressPagerClick = false; }, 60);
        const sdy = (cy - startY) / stageScale;
        if (sdy > 58 || vy > 420) openSpotlight(Math.max(0, vy / 220));
        else closeSpotlight();
        return;
      }

      if (!swiping) return;
      swiping = false;
      setTimeout(() => { suppressPagerClick = false; }, 60);
      const dx = (cx - startX) / stageScale;
      const clampedVx = Math.max(-2400, Math.min(2400, vx));
      const navPages = getNavigablePages();
      const curNavIdx = Math.max(0, navPages.indexOf(currentPage));
      if ((dx < -65 || vx < -320) && curNavIdx < navPages.length - 1) goToPage(navPages[curNavIdx + 1], clampedVx);
      else if ((dx > 65 || vx > 320) && curNavIdx > 0) goToPage(navPages[curNavIdx - 1], clampedVx);
      else goToPage(currentPage, clampedVx * 0.5);
    };
    window.addEventListener('pointerup', finishDesktopSwipe);
    window.addEventListener('pointercancel', finishDesktopSwipe);
    window.addEventListener('blur', () => {
      if (swiping || spotlightDragging || swipePending) finishDesktopSwipe(null);
    });""",
        "pager_finish_handlers",
    )

    # 12c. Edit Mode Polish: rename widget label in "+ 编辑" menu, persist removed Android apps, reset on restore
    html = replace_once(
        html,
        "{ id: 'w-weather', name: '天气小组件 (2×2)', page: 1, w: 2, h: 2 },",
        "{ id: 'w-weather', name: '投屏预览小组件 (2×2)', page: 1, w: 2, h: 2 },",
        "edit_menu_widget_label",
    )
    html = replace_once(
        html,
        """                if (page === 1) page1Items = page1Items.filter((it) => it.id !== itemId);
                else page2Items = page2Items.filter((it) => it.id !== itemId);""",
        """                if (itemId && itemId.startsWith('android:')) {
                  try {
                    const hid = JSON.parse(localStorage.getItem('sd_hidden_home_pkgs') || '[]');
                    const pkg = itemId.slice(8);
                    if (!hid.includes(pkg)) { hid.push(pkg); localStorage.setItem('sd_hidden_home_pkgs', JSON.stringify(hid)); }
                  } catch (_) {}
                }
                if (page === 1) page1Items = page1Items.filter((it) => it.id !== itemId);
                else page2Items = page2Items.filter((it) => it.id !== itemId);""",
        "edit_remove_persist",
    )
    html = replace_once(
        html,
        """            page1Items = JSON.parse(JSON.stringify(INITIAL_PAGE1));
            page2Items = JSON.parse(JSON.stringify(INITIAL_PAGE2));
            dockItems = [...INITIAL_DOCK];""",
        """            try { localStorage.removeItem('sd_hidden_home_pkgs'); } catch (_) {}
            page1Items = JSON.parse(JSON.stringify(INITIAL_PAGE1));
            page2Items = JSON.parse(JSON.stringify(INITIAL_PAGE2));
            dockItems = [...INITIAL_DOCK];
            lastSyncedAndroidSig = '';
            if (typeof window.__sdSyncAndroidAppsToHome === 'function') window.__sdSyncAndroidAppsToHome();""",
        "edit_restore_clears_hidden",
    )

    # 13. Expose simulator internal hooks at the end of the main script & include scrcpy_integration.js
    bridge_hooks = r"""
    // === Scrcpy Desk v0.3.1 Bridge Hooks into Simulator Scope ===
    window.__sdGetActiveAppId = () => activeAppId;
    window.__sdCloseActiveApp = () => { if (activeAppId) closeActiveApp(); };
    window.__sdSyncSimTheme = (isDark) => {
      sysState.darkmode = Boolean(isDark);
      syncSystemUI();
      updateStatusBarColor();
    };
    window.__sdSyncBattery = (lvl, chg) => {
      batteryLevel = Math.max(1, Math.min(100, Number(lvl) || 100));
      isCharging = Boolean(chg);
      syncBatteryUI();
    };
    window.__sdOpenApp = (appId, appOpts = {}) => {
      const a = APP_BY_ID[appId];
      if (a) launchApp(null, a, { fromOverlay: true, appOpts });
    };
    window.__sdOpenSettingsSubpage = (sub) => {
      const a = APP_BY_ID.settings;
      if (a) launchApp(null, a, { fromOverlay: true, appOpts: { subpage: sub } });
    };
    window.__sdSyncDynamicIsland = (sessions, recActive) => {
      const recDot = document.getElementById('di-rec-dot');
      const hasAny = (sessions && sessions.length > 0) || Boolean(recActive);
      if (recDot) recDot.classList.toggle('hidden', !recActive);
      const physRunning = (sessions || []).some((s) => s.mode === 'Physical');
      if (sysState.mirroring !== physRunning) {
        sysState.mirroring = physRunning;
        syncSystemUI();
      }
      if (hasAny && diMode === 'idle') {
        const s0 = (sessions || [])[0];
        const tEl = document.getElementById('di-timer-dot');
        if (tEl) {
          tEl.textContent = recActive ? 'REC' : (s0 && s0.fps ? `${s0.fps} FPS` : `${sessions.length} 投屏`);
          tEl.classList.remove('hidden');
        }
        setDynamicIslandMode('compact');
      } else if (!hasAny && !isPlaying && !isRecording && !callActive && !swRunning) {
        const tEl = document.getElementById('di-timer-dot');
        if (tEl) tEl.classList.add('hidden');
        if (diMode === 'compact') setDynamicIslandMode('idle');
      }
    };
    window.__sdSyncRealNotifications = (realList) => {
      if (!Array.isArray(realList)) return;
      if (realList.length === 0) return;
      notifications.length = 0;
      realList.slice(0, 14).forEach((n, idx) => {
        const aid = 'android:' + n.package;
        notifications.push({
          id: 'rn-' + idx + '-' + n.key,
          realKey: n.key,
          androidPkg: n.package,
          appId: APP_BY_ID[aid] ? aid : 'messages',
          title: n.title || n.package,
          body: n.text || '',
          time: n.post_time || '刚刚',
        });
      });
      renderNotifications();
    };

    // Smart categorization for all 86+ Android apps inside App Library (Item 15)
    function classifyAndroidApp(pkg, name, pinned) {
      if (pinned) return '建议';
      const s = (pkg + ' ' + name).toLowerCase();
      if (/mm|wechat|qq|telegram|whatsapp|discord|line|feishu|dingtalk|slack|weibo|xhs|xingin|twitter|instagram|messenger|微信|小红书|微博|飞书|钉钉|聊天/.test(s)) return '社交与通讯';
      if (/music|video|bilibili|douyin|tiktok|youtube|netflix|spotify|iqiyi|youku|kugou|netease|phoenix\.read|短剧|音乐|视频|影视|听书|阅读|斗鱼|虎牙/.test(s)) return '影音与娱乐';
      if (/taobao|tmall|jd|pdd|xunmeng|meituan|ele|alipay|unionpay|bank|trip|ctrip|didi|amap|baidu\.map|淘宝|京东|拼多多|美团|支付宝|高德|百度地图|出行|支付/.test(s)) return '购物与生活';
      if (/game|mihoyo|genshin|tencent\.tmgp|netease\.g|pubg|minecraft|roblox|游戏|原神|王者/.test(s)) return '游戏';
      if (/chrome|edge|firefox|browser|openai|chatgpt|claude|gemini|deepseek|deepl|notion|office|wps|docs|drive|mail|calendar|calc|clock|aida|termux|github|clash|v2ray|浏览器|翻译|笔记|文档|工具/.test(s)) return '工具与效率';
      return '手机应用';
    }

    let lastSyncedAndroidSig = '';
    window.__sdSyncAndroidAppsToHome = () => {
      const sd = window.SD;
      if (!sd || isEditMode) return;
      const pinned = (sd.config && sd.config.pinned_tray_apps) || [];
      const recent = (sd.config && sd.config.recent_apps) || [];
      const installed = sd.device_apps || [];
      let hiddenSet = new Set();
      try { hiddenSet = new Set(JSON.parse(localStorage.getItem('sd_hidden_home_pkgs') || '[]')); } catch (_) {}
      const sig = pinned.map((p) => p.package).join(',') + '|' + recent.slice(0, 6).map((r) => r.package).join(',') + '|' + installed.length + '|' + installed.slice(0, 20).map((a) => a.package).join(',') + '|' + hiddenSet.size;
      if (sig === lastSyncedAndroidSig) return;
      lastSyncedAndroidSig = sig;

      const pinnedSet = new Set(pinned.map((p) => p.package));
      const merged = [];
      const seen = new Set();
      pinned.forEach((p) => {
        if (!seen.has(p.package)) { seen.add(p.package); merged.push({ package: p.package, name: p.name, pinned: true }); }
      });
      recent.forEach((r) => {
        if (!seen.has(r.package)) { seen.add(r.package); merged.push({ package: r.package, name: r.name, pinned: false }); }
      });
      installed.filter((a) => !a.is_system).forEach((a) => {
        if (!seen.has(a.package)) { seen.add(a.package); merged.push({ package: a.package, name: a.name, pinned: pinnedSet.has(a.package) }); }
      });

      const mkBg = (pkg) => {
        const pal = ['linear-gradient(160deg,#0A84FF,#0055D4)','linear-gradient(160deg,#30D158,#189E3C)','linear-gradient(160deg,#FF9F0A,#E66C00)','linear-gradient(160deg,#AF52DE,#7A2CC2)','linear-gradient(160deg,#FF375F,#C9184A)','linear-gradient(160deg,#32ADE6,#0284C7)'];
        let h = 0; for (let i = 0; i < pkg.length; i++) h = (h * 31 + pkg.charCodeAt(i)) >>> 0;
        return pal[h % pal.length];
      };

      merged.forEach((a) => {
        const id = 'android:' + a.package;
        const entry = {
          id,
          androidPkg: a.package,
          name: a.name,
          py: (a.name[0] || 'A').toUpperCase(),
          bg: mkBg(a.package),
          cat: classifyAndroidApp(a.package, a.name, a.pinned),
          darkStatus: true,
          actions: [
            '虚拟显示器打开',
            '实体主屏打开',
            '自定义画面参数',
            a.pinned ? '移出常用应用' : '添加到常用应用',
            '创建桌面快捷方式',
          ],
        };
        APP_BY_ID[id] = entry;
        if (!ALL_APPS.some((x) => x.id === id)) ALL_APPS.push(entry);
      });

      // Populate rows 2, 3 & 4 of Page 1 (12 slots) with visible pinned + recent + top user Android apps
      const visibleHome = merged.filter((a) => !hiddenSet.has(a.package));
      const baseP1 = page1Items.filter((it) => !it.id.startsWith('android:'));
      const p1Slots = [
        [2, 0], [2, 1], [2, 2], [2, 3],
        [3, 0], [3, 1], [3, 2], [3, 3],
        [4, 0], [4, 1], [4, 2], [4, 3],
      ];
      const nextP1 = [...baseP1];
      visibleHome.slice(0, 12).forEach((a, idx) => {
        const [r, c] = p1Slots[idx];
        nextP1.push({ kind: 'app', id: 'android:' + a.package, row: r, col: c });
      });
      page1Items = nextP1;

      // Populate Page 2 with next 20 Android apps (rest live cleanly inside categorized App Library!)
      const nextP2 = [];
      visibleHome.slice(12, 32).forEach((a, idx) => {
        nextP2.push({ kind: 'app', id: 'android:' + a.package, row: Math.floor(idx / 4), col: idx % 4 });
      });
      if (nextP2.length > 0) page2Items = nextP2;

      renderAllHomeGrids();
      renderAppLibrary();
      if (typeof window.__sdSyncTodayView === 'function') window.__sdSyncTodayView();
    };
"""

    html = replace_once(
        html,
        "    requestAnimationFrame(sweepClockSecondHand);\n  </script>",
        "    requestAnimationFrame(sweepClockSecondHand);\n"
        + bridge_hooks
        + "\n  </script>\n  <script>\n"
        + integration_js
        + "\n  </script>",
        "inject_bridge_and_integration",
    )

    # 14. Compile offline Tailwind CSS v3 for the assembled HTML (zero CDN!)
    #     CRITICAL: Inject Tailwind AFTER the inline <style> (right before </head>), matching Tailwind CDN runtime
    #     cascade order so utility classes like `.absolute` override `.lg-glass { position: relative }`!
    with tempfile.TemporaryDirectory() as td:
        td_path = Path(td)
        scan_html = td_path / "scan.html"
        in_css = td_path / "input.css"
        out_css = td_path / "tailwind.min.css"
        scan_html.write_text(html, encoding="utf-8")
        in_css.write_text("@tailwind base;\n@tailwind components;\n@tailwind utilities;\n", encoding="utf-8")

        subprocess.run(
            [
                "npx",
                "-y",
                "tailwindcss@3.4.17",
                "-i",
                str(in_css),
                "-o",
                str(out_css),
                "--content",
                str(scan_html),
                "--minify",
            ],
            check=True,
        )
        tw_css = out_css.read_text(encoding="utf-8")

    html = replace_once(
        html,
        '  <script src="https://cdn.tailwindcss.com"></script>\n',
        "",
        "remove_tailwind_cdn",
    )
    html = replace_once(
        html,
        "</head>",
        f'  <style id="tw-offline">{tw_css}</style>\n{shell_override_css}\n</head>',
        "inject_offline_tailwind_and_shell_css",
    )

    OUT_HTML.parent.mkdir(parents=True, exist_ok=True)
    OUT_HTML.write_text(html, encoding="utf-8")
    print(f"Wrote {OUT_HTML} ({len(html):,} bytes, offline Tailwind CSS: {len(tw_css):,} bytes)")

    # 15. Validate every <script> block syntax with `node --check`
    scripts = re.findall(r"<script(?:\s[^>]*)?>(.*?)</script>", html, flags=re.S)
    with tempfile.TemporaryDirectory() as td:
        for idx, code in enumerate(scripts):
            if not code.strip():
                continue
            js_file = Path(td) / f"block_{idx}.js"
            js_file.write_text(code, encoding="utf-8")
            subprocess.run(["node", "--check", str(js_file)], check=True)
    print(f"Verified {len(scripts)} script block(s) with node --check: OK!")


if __name__ == "__main__":
    main()
