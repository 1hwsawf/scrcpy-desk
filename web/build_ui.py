#!/usr/bin/env python3
"""
Assembles Scrcpy Desk v0.2.0 iOS 26 Liquid Glass UI:
- Preserves 100% of ios_26_liquid_glass_1_1_simulator.html visuals & spring physics
- Integrates real Scrcpy Desk apps (Settings, Files, Mirror Console, Virtual Display Hub,
  Wireless QR Pairing, Camera, real Android apps + icons, live preview 2x2 widget)
- Compiles offline Tailwind CSS v3 inline (zero CDN dependency)
- Validates JS syntax via `node --check`
"""
import os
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

    # 1. Title
    html = replace_once(
        html,
        "<title>iOS 26 — Liquid Glass 1:1 Simulator</title>",
        "<title>Scrcpy Desk — iOS 26 Liquid Glass</title>",
        "title",
    )

    # 2. Register Scrcpy Desk native apps into ALL_APPS & OPENABLE_APP_IDS
    extra_apps = """      { id: 'mirror', name: '投屏', py: 'T', bg: 'linear-gradient(180deg, #38BDF8 0%, #007AFF 100%)', cat: '实用工具', darkStatus: true, actions: ['实体主屏投屏', '独立虚拟桌面', '打开摄像头', '停止全部投屏'] },
      { id: 'vd', name: '虚拟屏', py: 'X', bg: 'linear-gradient(180deg, #C084FC 0%, #7C3AED 100%)', cat: '实用工具', darkStatus: true, actions: ['打开虚拟桌面', '虚拟显示器设置'] },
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
        return `<img data-android-icon="${pkg.replace(/"/g, '&quot;')}" src="${hasIc ? url : ''}" class="${hasIc ? '' : 'hidden'} relative z-10 w-full h-full object-cover" alt="" onerror="this.classList.add('hidden')"><span class="absolute inset-0 flex items-center justify-center text-white font-bold text-[22px] ${hasIc ? 'opacity-0' : ''}">${ch}</span>`;
      }
      switch (id) {\n"""
        + extra_icons,
        "renderIOSIconSVG",
    )

    # 4. Update Photos label to 截屏 and Camera actions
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

    # 5. Default Home Screen Page 1 + Dock tailored for Scrcpy Desk while keeping 1:1 4x5 Liquid Glass grid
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
      { kind: 'app', id: 'mirror', row: 0, col: 2 },
      { kind: 'app', id: 'vd', row: 0, col: 3 },
      { kind: 'app', id: 'wireless', row: 1, col: 2 },
      { kind: 'app', id: 'camera', row: 1, col: 3 },
      { kind: 'app', id: 'files', row: 2, col: 0 },
      { kind: 'app', id: 'photos', row: 2, col: 1 },
      { kind: 'app', id: 'settings', row: 2, col: 2 },
      { kind: 'app', id: 'clock', row: 2, col: 3 },
    ];""",
        "page1Items",
    )

    html = replace_once(
        html,
        "let dockItems = ['phone', 'safari', 'messages', 'music'];",
        "let dockItems = ['mirror', 'files', 'wireless', 'settings'];",
        "dockItems",
    )

    # 6. Replace 2x2 w-weather widget with our Live Android Device & Preview Liquid Glass Widget (1:1 same 158x158 squircle!)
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
        const running = (sd.active_sessions || []).length > 0;
        const devTitle = dev ? ((sd.config && sd.config.device_aliases && sd.config.device_aliases[dev.serial]) || (dev.model ? dev.model.replace(/_/g, ' ') : dev.serial)) : 'Scrcpy Desk';
        const subTxt = running ? `投屏中 ${sd.active_sessions[0].fps ? sd.active_sessions[0].fps + ' FPS' : 'Live'}` : (online ? `${dev.connection === 'Wifi' ? 'Wi-Fi' : 'USB'}${dev.battery_level != null ? ' · ' + dev.battery_level + '%' : ''}` : '轻点连接手机');
        const hasPrev = online && sd.preview_gen > 0;
        wName = '投屏预览'; targetApp = APP_BY_ID.mirror;
        wrap.innerHTML = `
          <div class="jiggle-wrap w-full flex flex-col items-center relative ${jig}" style="${jigDelay}">
            ${rmBadge}
            <div>
              <article id="sd-home-device-widget" class="widget-card ios-widget-squircle w-[158px] h-[158px] p-3.5 flex flex-col justify-between cursor-pointer transition-transform duration-150 relative overflow-hidden" style="background: linear-gradient(155deg, rgba(20,90,220,0.88) 0%, rgba(56,155,248,0.82) 100%); box-shadow: 0 12px 26px -8px rgba(0,0,0,0.32), inset 0 0 0 0.5px rgba(255,255,255,0.32);">
                <img id="sd-widget-preview-img" src="${hasPrev ? 'http://scrcpydesk.localhost/preview.jpg?v=' + sd.preview_gen : ''}" class="${hasPrev ? '' : 'hidden'} absolute inset-0 w-full h-full object-cover opacity-80 pointer-events-none" alt="">
                <div class="absolute inset-0 pointer-events-none" style="background: linear-gradient(180deg, rgba(8,14,28,0.45) 0%, rgba(8,14,28,0.12) 48%, rgba(8,14,28,0.68) 100%);"></div>
                <div class="relative z-10 flex items-center justify-between gap-1.5">
                  <span id="sd-widget-dot" class="w-2.5 h-2.5 rounded-full shrink-0" style="background:${running ? '#30D158' : online ? '#38BDF8' : '#FF9F0A'}; box-shadow: 0 0 8px rgba(255,255,255,0.5);"></span>
                  <span class="px-2 py-0.5 rounded-full text-[10px] font-semibold text-white bg-black/30 backdrop-blur-md">${running ? '运行中' : online ? '在线' : '离线'}</span>
                </div>
                <div class="relative z-10">
                  <p id="sd-widget-dev-name" class="text-[13.5px] font-semibold text-white truncate drop-shadow">${devTitle}</p>
                  <p id="sd-widget-dev-sub" class="text-[10.5px] text-white/85 tabular-nums truncate mt-0.5">${subTxt}</p>
                </div>
              </article>
            </div>
            <span class="ios-label">投屏预览</span>
          </div>
        `;"""
    html = replace_once(html, old_weather_widget, new_device_widget, "w-weather -> w-device")

    # 7. Hook openAppMenu context menu actions for Android apps & Scrcpy Desk apps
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
              else if (label === '自定义画面参数') window.__sdOpenAppOverrideModal(app.androidPkg, app.name);
              else if (label.includes('常用应用')) window.__sdPost({ cmd: 'toggle_pinned_app', package: app.androidPkg, name: app.name });
              else if (label === '创建桌面快捷方式') window.__sdPost({ cmd: 'create_shortcut', package: app.androidPkg, name: app.name });
            } else if (app.id === 'mirror') {
              if (label === '实体主屏投屏') window.__sdPost({ cmd: 'start_session', mode: 'Physical' });
              else if (label === '独立虚拟桌面') window.__sdPost({ cmd: 'start_session', mode: 'VirtualDisplay' });
              else if (label === '打开摄像头') window.__sdPost({ cmd: 'start_session', mode: 'Camera' });
              else if (label === '停止全部投屏') window.__sdPost({ cmd: 'stop_all_sessions' });
              else launchApp(sq, app);
            } else if (app.id === 'vd') {
              if (label === '打开虚拟桌面') window.__sdPost({ cmd: 'start_session', mode: 'VirtualDisplay' });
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

    # 8. Hook launchApp so tapping any Android app launches scrcpy Virtual Display directly & photos captures screenshot
    html = replace_once(
        html,
        "    function launchApp(sourceEl, app, opts = {}) {\n      if (!app || !OPENABLE_APP_IDS.has(app.id)) return;",
        """    function launchApp(sourceEl, app, opts = {}) {
      if (!app) return;
      if (app.androidPkg) {
        haptic('light');
        window.__sdPost({ cmd: 'start_session', mode: 'VirtualDisplay', package: app.androidPkg, app_name: app.name });
        showDynamicIslandAlert('虚拟屏启动', app.name, '#0A84FF');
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

    # 11. Sync Control Center Dark Mode & Screen Mirroring toggles with real Scrcpy Desk backend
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
          if (sysState.mirroring) window.__sdPost({ cmd: 'start_session', mode: (window.SD && window.SD.config && window.SD.config.launch_mode) || 'Physical' });
          else window.__sdPost({ cmd: 'stop_all_sessions' });
        }""",
        "cc_mirroring_sync",
    )

    # 12. Expose simulator internal hooks at the end of the main script & include scrcpy_integration.js
    bridge_hooks = """
    // === Scrcpy Desk Bridge Hooks into Simulator Scope ===
    window.__sdGetActiveAppId = () => activeAppId;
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
    window.__sdSyncDynamicIsland = (sessions) => {
      const recDot = document.getElementById('di-rec-dot');
      if (recDot) recDot.classList.toggle('hidden', !sessions || sessions.length === 0);
      if (sessions && sessions.length > 0 && diMode === 'idle') {
        const s0 = sessions[0];
        const tEl = document.getElementById('di-timer-dot');
        if (tEl) {
          tEl.textContent = s0.fps ? `${s0.fps} FPS` : `${sessions.length} 投屏`;
          tEl.classList.remove('hidden');
        }
        setDynamicIslandMode('compact');
      } else if ((!sessions || sessions.length === 0) && !isPlaying && !isRecording && !callActive && !swRunning) {
        const tEl = document.getElementById('di-timer-dot');
        if (tEl) tEl.classList.add('hidden');
        if (diMode === 'compact') setDynamicIslandMode('idle');
      }
    };
    window.__sdSyncRealNotifications = (realList) => {
      if (!Array.isArray(realList) || realList.length === 0) return;
      notifications.length = 0;
      realList.slice(0, 12).forEach((n, idx) => {
        const aid = 'android:' + n.package;
        notifications.push({
          id: 'rn-' + idx + '-' + n.key,
          appId: APP_BY_ID[aid] ? aid : 'messages',
          title: n.title || n.package,
          body: n.text || '',
          time: n.post_time || '刚刚',
        });
      });
      renderNotifications();
    };
    let lastSyncedAndroidSig = '';
    window.__sdSyncAndroidAppsToHome = () => {
      const sd = window.SD;
      if (!sd) return;
      const pinned = (sd.config && sd.config.pinned_tray_apps) || [];
      const installed = sd.device_apps || [];
      const sig = pinned.map((p) => p.package).join(',') + '|' + installed.slice(0, 32).map((a) => a.package).join(',');
      if (sig === lastSyncedAndroidSig) return;
      lastSyncedAndroidSig = sig;

      // Register Android apps into ALL_APPS / APP_BY_ID
      const merged = [];
      const seen = new Set();
      pinned.forEach((p) => {
        if (!seen.has(p.package)) { seen.add(p.package); merged.push({ package: p.package, name: p.name, pinned: true }); }
      });
      installed.filter((a) => !a.is_system).forEach((a) => {
        if (!seen.has(a.package)) { seen.add(a.package); merged.push({ package: a.package, name: a.name, pinned: false }); }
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
          cat: a.pinned ? '建议' : '手机应用',
          darkStatus: true,
          actions: [
            '虚拟显示器打开',
            '自定义画面参数',
            a.pinned ? '移出常用应用' : '添加到常用应用',
            '创建桌面快捷方式',
          ],
        };
        APP_BY_ID[id] = entry;
        if (!ALL_APPS.some((x) => x.id === id)) ALL_APPS.push(entry);
      });

      // Populate rows 3 & 4 of Page 1 (8 slots) with pinned + top user Android apps
      const baseP1 = page1Items.filter((it) => !it.id.startsWith('android:'));
      const p1Slots = [
        [3, 0], [3, 1], [3, 2], [3, 3],
        [4, 0], [4, 1], [4, 2], [4, 3],
      ];
      const nextP1 = [...baseP1];
      merged.slice(0, 8).forEach((a, idx) => {
        const [r, c] = p1Slots[idx];
        nextP1.push({ kind: 'app', id: 'android:' + a.package, row: r, col: c });
      });
      page1Items = nextP1;

      // Populate Page 2 with next 20 Android apps
      const nextP2 = [];
      merged.slice(8, 28).forEach((a, idx) => {
        nextP2.push({ kind: 'app', id: 'android:' + a.package, row: Math.floor(idx / 4), col: idx % 4 });
      });
      if (nextP2.length > 0) page2Items = nextP2;

      renderAllHomeGrids();
      renderAppLibrary();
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

    # 13. Compile offline Tailwind CSS v3 for the assembled HTML (zero CDN!)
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
        '  <script src="https://cdn.tailwindcss.com"></script>',
        f'  <style id="tw-offline">{tw_css}</style>',
        "inline_offline_tailwind",
    )

    OUT_HTML.parent.mkdir(parents=True, exist_ok=True)
    OUT_HTML.write_text(html, encoding="utf-8")
    print(f"Wrote {OUT_HTML} ({len(html):,} bytes, offline Tailwind CSS: {len(tw_css):,} bytes)")

    # 14. Validate every <script> block syntax with `node --check`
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
