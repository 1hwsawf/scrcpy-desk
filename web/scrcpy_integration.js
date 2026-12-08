/* ============================================================================
 * Scrcpy Desk v0.2.0 — iOS 26 Liquid Glass Native Bridge & Apps Integration
 * Preserves 100% of iOS 26 Liquid Glass visuals, spring physics, Dock,
 * Dynamic Island, Control Center, Notification Center, and Settings App style.
 * ============================================================================ */
(function () {
  'use strict';

  const SD = {
    connected: false,
    config: {
      language: 'Zh',
      theme: 'Light',
      wallpaper: 'wp-aurora',
      reduce_transparency: false,
      launch_mode: 'VirtualDisplay',
      close_action: 'Ask',
      mirror: {
        max_size: 0,
        video_bit_rate_mbps: 16,
        max_fps: 0,
        video_codec: 'h264',
        render_driver: 'direct3d12',
        orientation: 'auto',
        no_video: false,
        enable_audio: true,
        audio_source: 'output',
        audio_codec: 'opus',
        audio_bit_rate_kbps: 192,
        always_on_top: false,
        window_borderless: false,
        fullscreen: false,
        turn_screen_off: false,
        stay_awake: false,
        show_touches: false,
        power_off_on_close: false,
        disable_screensaver: true,
        prevent_pc_sleep: true,
        no_control: false,
        custom_window_title: '',
        network_buffer_enabled: false,
        network_buffer_ms: 300,
        video_buffer_ms: 0,
        audio_buffer_ms: 50,
        no_clipboard_autosync: false,
        keyboard_mode: 'sdk',
        mouse_mode: 'sdk',
      },
      virtual_display: {
        default_width: 1240,
        default_height: 2400,
        default_dpi: 420,
        flex_display: true,
        ime_local: true,
        keep_content_on_close: false,
        no_system_decorations: true,
        show_live_fps: true,
        keep_active: true,
        silence_on_vd_close: true,
        start_app: '',
      },
      camera: {
        facing: 'back',
        size: '1920x1080',
        aspect_ratio: '',
        orientation: 'auto',
        bit_rate_mbps: 16,
        fps: 60,
        enable_mic: true,
      },
      fm_grid_view: false,
      show_hidden_files: false,
      auto_wifi_on_usb: true,
      auto_reconnect_wireless: true,
      custom_scrcpy_path: '',
      custom_adb_path: '',
      capture_dir: '',
      push_target_dir: '/sdcard/Download',
      live_preview_enabled: true,
      notifications_enabled: true,
      device_aliases: {},
      wireless_history: [],
      app_overrides: {},
      pinned_tray_apps: [
        { package: 'com.tencent.mm', name: '微信' },
        { package: 'com.phoenix.read', name: '红果免费短剧' },
      ],
      recent_apps: [],
      search_history: [],
      file_bookmarks: [
        { name: '下载', path: '/sdcard/Download' },
        { name: '相机', path: '/sdcard/DCIM/Camera' },
        { name: '截图', path: '/sdcard/Pictures/Screenshots' },
        { name: '内部存储', path: '/sdcard' },
      ],
    },
    devices: [],
    selected_serial: null,
    active_sessions: [],
    recording_active: false,
    recording_file: null,
    detected_cameras: [],
    device_apps: [],
    apps_loading: false,
    cached_icons: new Set(),
    preview_gen: 0,
    notifications: [],
    fm: {
      current_dir: '/sdcard',
      entries: [],
      loading: false,
      error: null,
      busy_label: null,
    },
    transfer: null,
    mdns_services: [],
    qr: { active: false, service_name: '', password: '', payload: '', svg: '', status: '' },
    runtime: {
      version: 'v0.3.0',
      scrcpy_version: '5.0.1',
      adb_version: '内置 ADB',
      monitor_max_fps: 120,
      config_dir: '',
      is_portable: false,
    },
    // Local File Manager desktop selection state
    fmSelected: new Set(),
    fmAnchor: null,
    fmFocused: null,
    fmSearch: '',
    fmSortBy: 'name',
    fmSortDesc: false,
    fmTab: 'browse',
    fmNewFolderOpen: false,
    fmRenaming: null,
    // Settings navigation state
    settingsSubpage: null,
    settingsSearchQ: '',
    // Active app rerender hook
    activeAppRerender: null,
  };
  window.SD = SD;

  function postIpc(payload) {
    try {
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(JSON.stringify(payload));
      }
    } catch (e) {
      console.error('IPC send failed:', e);
    }
  }
  window.__sdPost = postIpc;

  function saveConfig(mutator) {
    if (typeof mutator === 'function') mutator(SD.config);
    postIpc({ cmd: 'save_config', config: SD.config });
  }
  window.__sdSaveConfig = saveConfig;

  function escHtml(s) {
    return String(s == null ? '' : s)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function fmtBytes(b) {
    if (!b || b < 1024) return `${b || 0} B`;
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB`;
    if (b < 1024 * 1024 * 1024) return `${(b / (1024 * 1024)).toFixed(1)} MB`;
    return `${(b / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  function getSelectedDevice() {
    if (!SD.selected_serial) return null;
    return SD.devices.find((d) => d.serial === SD.selected_serial) || null;
  }

  function getDeviceDisplayName(dev) {
    if (!dev) return '未连接设备';
    const alias = SD.config.device_aliases && SD.config.device_aliases[dev.serial];
    if (alias && alias.trim()) return alias.trim();
    if (dev.model) return dev.model.replace(/_/g, ' ');
    if (dev.product) return dev.product;
    return dev.serial;
  }

  function pkgColor(pkg) {
    const palette = [
      'linear-gradient(160deg,#0A84FF,#0055D4)',
      'linear-gradient(160deg,#30D158,#189E3C)',
      'linear-gradient(160deg,#FF9F0A,#E66C00)',
      'linear-gradient(160deg,#AF52DE,#7A2CC2)',
      'linear-gradient(160deg,#FF375F,#C9184A)',
      'linear-gradient(160deg,#32ADE6,#0284C7)',
      'linear-gradient(160deg,#5E5CE6,#3F3CCB)',
    ];
    let h = 0;
    for (let i = 0; i < pkg.length; i++) h = (h * 31 + pkg.charCodeAt(i)) >>> 0;
    return palette[h % palette.length];
  }

  function iconUrlForPkg(pkg) {
    return `http://scrcpydesk.localhost/icon/${encodeURIComponent(pkg)}.png`;
  }

  function previewUrl() {
    return `http://scrcpydesk.localhost/preview.jpg?v=${SD.preview_gen}`;
  }

  // =========================================================================
  // Reusable Exact iOS 26 Settings Components (1:1 ios_26_liquid_glass style)
  // =========================================================================
  const makeSwitch = (id, checked, color = '#34C759') => `
    <label class="ios-switch" style="--switch-on-color: ${color};">
      <input id="${id}" type="checkbox" ${checked ? 'checked' : ''}>
      <span class="ios-switch-track"><span class="ios-switch-thumb"></span></span>
    </label>
  `;

  const iconBadge = (bg, svg) =>
    `<span class="ios-set-icon" style="background:${bg};">${svg}</span>`;

  const subHeader = (backLabel, title, rightHtml = '<span class="w-12"></span>') => `
    <div class="flex items-center justify-between mb-4 shrink-0">
      <button id="set-sub-back" type="button" class="text-[16px] font-medium text-[#0A84FF] active:opacity-60 whitespace-nowrap">‹ ${escHtml(backLabel)}</button>
      <span class="text-[16.5px] font-semibold truncate px-2">${escHtml(title)}</span>
      ${rightHtml}
    </div>
  `;

  const segPills = (name, options, current) => `
    <div class="flex flex-wrap gap-1.5 justify-end">
      ${options
        .map(([val, lbl]) => {
          const active = String(val) === String(current);
          return `<button type="button" data-seg-name="${name}" data-seg-val="${escHtml(val)}" class="px-2.5 py-1 rounded-[9px] text-[12.5px] font-medium transition-all active:scale-95 ${
            active
              ? 'bg-[#007AFF] text-white shadow-sm'
              : 'text-[var(--app-text)] opacity-80'
          }" style="${active ? '' : 'background: rgba(118,118,128,0.14);'}">${escHtml(lbl)}</button>`;
        })
        .join('')}
    </div>
  `;

  // =========================================================================
  // 1. iOS 26「设置」App — ALL Scrcpy Desk Settings Categorized 1:1
  // =========================================================================
  window.__renderScrcpySettings = function (appContent, appOpts = {}) {
    let prevSub = null;
    if (appOpts && appOpts.subpage !== undefined) {
      SD.settingsSubpage = appOpts.subpage;
    }

    const render = (subpage = SD.settingsSubpage, navDir = null) => {
      const autoDir =
        navDir || (subpage && !prevSub ? 'push' : !subpage && prevSub ? 'pop' : null);
      const animCls =
        autoDir === 'push' ? 'anim-nav-push' : autoDir === 'pop' ? 'anim-nav-pop' : '';
      prevSub = subpage;
      SD.settingsSubpage = subpage;

      const cfg = SD.config;
      const dev = getSelectedDevice();
      const devName = getDeviceDisplayName(dev);

      // Helper to bind standard back button + segmented buttons + switches
      const bindBack = () => {
        const b = document.getElementById('set-sub-back');
        if (b) b.addEventListener('click', () => render(null, 'pop'));
      };

      // --- SUBPAGE: 设备与连接 ---
      if (subpage === 'devices') {
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader(
              '设置',
              '设备与连接',
              '<button id="set-dev-refresh" type="button" class="text-[14.5px] font-medium text-[#0A84FF] active:opacity-60">刷新</button>'
            )}
            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">已发现设备 (${SD.devices.length})</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              ${
                SD.devices.length === 0
                  ? `<div class="px-4 py-6 text-center text-[14px]" style="color: var(--app-subtext);">未检测到手机设备，请连接 USB 或使用无线配对</div>`
                  : SD.devices
                      .map((d) => {
                        const sel = d.serial === SD.selected_serial;
                        const nm = getDeviceDisplayName(d);
                        const online = d.state === 'Online';
                        const conn = d.connection === 'Wifi' ? 'Wi-Fi' : 'USB';
                        const bat = d.battery_level != null ? ` · ${d.battery_level}%${d.is_charging ? '⚡' : ''}` : '';
                        return `
                        <button type="button" data-pick-dev="${escHtml(d.serial)}" class="w-full px-4 py-3 flex items-center justify-between text-left active:bg-black/5">
                          <div class="min-w-0 pr-2">
                            <div class="flex items-center gap-2">
                              <span class="w-2 h-2 rounded-full ${online ? 'bg-[#34C759]' : 'bg-[#FF9500]'}"></span>
                              <span class="text-[15.5px] font-medium truncate">${escHtml(nm)}</span>
                            </div>
                            <p class="text-[12px] mt-0.5 truncate tabular-nums" style="color: var(--app-subtext);">${conn}${bat} · ${escHtml(d.serial)}</p>
                          </div>
                          <span class="text-[14px] font-semibold text-[#0A84FF] shrink-0">${sel ? '✓ 当前' : '切换'}</span>
                        </button>`;
                      })
                      .join('')
              }
            </div>

            ${
              dev
                ? `
              <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">当前设备操作</p>
              <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
                <div class="px-4 py-2.5 flex items-center gap-2">
                  <span class="text-[14.5px] shrink-0">自定义名称</span>
                  <input id="set-dev-alias" type="text" value="${escHtml(cfg.device_aliases[dev.serial] || '')}" placeholder="${escHtml(dev.model || dev.serial)}" class="flex-1 bg-transparent text-right text-[14.5px] focus:outline-none" style="color: var(--app-subtext);">
                  <button id="set-dev-alias-save" type="button" class="px-2.5 py-1 rounded-lg bg-[#007AFF] text-white text-[12px] font-medium active:opacity-80">保存</button>
                </div>
                <button id="set-dev-wake" type="button" class="w-full px-4 py-3 flex items-center justify-between text-left active:bg-black/5">
                  <span class="text-[15px]">唤醒手机屏幕</span>
                  <span class="text-[13px] text-[#0A84FF]">发送</span>
                </button>
                <button id="set-dev-sleep" type="button" class="w-full px-4 py-3 flex items-center justify-between text-left active:bg-black/5">
                  <span class="text-[15px]">熄灭手机屏幕</span>
                  <span class="text-[13px] text-[#0A84FF]">发送</span>
                </button>
                ${
                  dev.connection === 'Wifi'
                    ? `<button id="set-dev-disc" type="button" class="w-full px-4 py-3 text-left text-[15px] text-[#FF3B30] active:bg-black/5">断开此无线设备</button>`
                    : `<button id="set-dev-tcpip" type="button" class="w-full px-4 py-3 flex items-center justify-between text-left active:bg-black/5"><span class="text-[15px] text-[#0A84FF]">一键切换为无线 Wi-Fi 连接</span><span class="opacity-40">›</span></button>`
                }
              </div>`
                : ''
            }

            <div class="ios-list-card rounded-[14px] overflow-hidden" style="background: var(--app-card);">
              <button id="set-adb-restart" type="button" class="w-full px-4 py-3 text-center text-[15px] font-medium text-[#FF9500] active:bg-black/5">重启 ADB 后台服务</button>
            </div>
          </div>
        `;
        bindBack();
        const rf = document.getElementById('set-dev-refresh');
        if (rf) rf.addEventListener('click', () => postIpc({ cmd: 'refresh_devices' }));
        appContent.querySelectorAll('[data-pick-dev]').forEach((b) =>
          b.addEventListener('click', () => postIpc({ cmd: 'select_device', serial: b.dataset.pickDev }))
        );
        const as = document.getElementById('set-dev-alias-save');
        if (as && dev)
          as.addEventListener('click', () => {
            const val = document.getElementById('set-dev-alias').value;
            postIpc({ cmd: 'rename_device', serial: dev.serial, alias: val });
          });
        const wk = document.getElementById('set-dev-wake');
        if (wk) wk.addEventListener('click', () => postIpc({ cmd: 'send_key', action: 'wakeup' }));
        const sl = document.getElementById('set-dev-sleep');
        if (sl) sl.addEventListener('click', () => postIpc({ cmd: 'send_key', action: 'sleep' }));
        const dc = document.getElementById('set-dev-disc');
        if (dc && dev) dc.addEventListener('click', () => postIpc({ cmd: 'disconnect_device', serial: dev.serial }));
        const tp = document.getElementById('set-dev-tcpip');
        if (tp) tp.addEventListener('click', () => postIpc({ cmd: 'wireless_enable_tcpip' }));
        const ra = document.getElementById('set-adb-restart');
        if (ra) ra.addEventListener('click', () => postIpc({ cmd: 'restart_adb' }));
        return;
      }

      // --- SUBPAGE: 无线调试与配对 ---
      if (subpage === 'wireless') {
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader('设置', '无线调试与配对')}
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between">
                <div>
                  <p class="text-[15.5px]">USB 插入自动辅助无线连接</p>
                  <p class="text-[12px]" style="color: var(--app-subtext);">检测到有线设备时尝试获取局域网地址</p>
                </div>
                ${makeSwitch('set-auto-wifi', cfg.auto_wifi_on_usb, '#34C759')}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between">
                <div>
                  <p class="text-[15.5px]">启动时自动重连无线设备</p>
                  <p class="text-[12px]" style="color: var(--app-subtext);">打开软件自动静默重连上次保存的手机</p>
                </div>
                ${makeSwitch('set-auto-reconn', cfg.auto_reconnect_wireless !== false, '#34C759')}
              </div>
              <button id="set-open-wireless-app" type="button" class="w-full px-4 py-3 flex items-center justify-between text-left active:bg-black/5">
                <span class="text-[15.5px] text-[#0A84FF] font-medium">打开扫码配对 / 局域网发现</span>
                <span class="opacity-40">›</span>
              </button>
              <button id="set-wireless-tcpip" type="button" class="w-full px-4 py-3 flex items-center justify-between text-left active:bg-black/5">
                <span class="text-[15.5px]">当前 USB 设备一键转无线 (5555)</span>
                <span class="opacity-40">›</span>
              </button>
            </div>
            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">历史无线设备 (${cfg.wireless_history.length})</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden" style="background: var(--app-card);">
              ${
                cfg.wireless_history.length === 0
                  ? `<div class="px-4 py-5 text-center text-[13.5px]" style="color: var(--app-subtext);">暂无无线连接历史</div>`
                  : cfg.wireless_history
                      .map(
                        (h) => `
                    <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                      <button type="button" data-wh-conn="${escHtml(h.address)}" class="flex-1 text-left min-w-0 active:opacity-70">
                        <p class="text-[14.5px] font-medium truncate tabular-nums">${escHtml(h.address)}</p>
                        <p class="text-[11.5px]" style="color: var(--app-subtext);">${escHtml(h.label)} · ${escHtml(h.last_connected)}</p>
                      </button>
                      <button type="button" data-wh-del="${escHtml(h.address)}" class="text-[12.5px] text-[#FF3B30] px-2 py-1">移除</button>
                    </div>`
                      )
                      .join('')
              }
            </div>
          </div>
        `;
        bindBack();
        document.getElementById('set-auto-wifi').addEventListener('change', (e) => {
          saveConfig((c) => {
            c.auto_wifi_on_usb = e.target.checked;
          });
        });
        const arEl = document.getElementById('set-auto-reconn');
        if (arEl) arEl.addEventListener('change', (e) => {
          saveConfig((c) => {
            c.auto_reconnect_wireless = e.target.checked;
          });
        });
        document.getElementById('set-open-wireless-app').addEventListener('click', () => {
          if (typeof window.__sdOpenApp === 'function') window.__sdOpenApp('wireless');
        });
        document.getElementById('set-wireless-tcpip').addEventListener('click', () => {
          postIpc({ cmd: 'wireless_enable_tcpip' });
        });
        appContent.querySelectorAll('[data-wh-conn]').forEach((b) =>
          b.addEventListener('click', () => postIpc({ cmd: 'wireless_connect', address: b.dataset.whConn }))
        );
        appContent.querySelectorAll('[data-wh-del]').forEach((b) =>
          b.addEventListener('click', () => postIpc({ cmd: 'wireless_remove_history', address: b.dataset.whDel }))
        );
        return;
      }

      // --- SUBPAGE: 虚拟显示器 ---
      if (subpage === 'vd') {
        const vd = cfg.virtual_display;
        const presets = [
          ['推荐竖屏', 1240, 2400, 420],
          ['标准 1080P', 1080, 1920, 360],
          ['宽屏平板', 1600, 2560, 320],
          ['桌面横屏', 1920, 1080, 240],
        ];
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader('设置', '虚拟显示器')}
            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">快捷分辨率预设</p>
            <div class="rounded-[14px] p-3 mb-5 grid grid-cols-2 gap-2.5" style="background: var(--app-card);">
              ${presets
                .map(([lbl, w, h, dpi]) => {
                  const sel = vd.default_width === w && vd.default_height === h;
                  return `<button type="button" data-vd-preset="${w},${h},${dpi}" class="p-2.5 rounded-[11px] text-left transition-all active:scale-95 ${
                    sel ? 'bg-[#007AFF] text-white' : ''
                  }" style="${sel ? '' : 'background: rgba(118,118,128,0.12);'}">
                    <p class="text-[13.5px] font-semibold">${lbl}</p>
                    <p class="text-[11px] tabular-nums ${sel ? 'text-white/80' : ''}" style="${sel ? '' : 'color: var(--app-subtext);'}">${w}×${h} · ${dpi} DPI</p>
                  </button>`;
                })
                .join('')}
            </div>

            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">自定义画幅与密度</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between">
                <span class="text-[15px]">宽度 (px)</span>
                <input id="vd-w" type="number" min="240" max="4096" step="20" value="${vd.default_width}" class="w-24 text-right bg-transparent text-[15px] tabular-nums font-medium text-[#0A84FF] focus:outline-none">
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between">
                <span class="text-[15px]">高度 (px)</span>
                <input id="vd-h" type="number" min="240" max="4096" step="20" value="${vd.default_height}" class="w-24 text-right bg-transparent text-[15px] tabular-nums font-medium text-[#0A84FF] focus:outline-none">
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between">
                <span class="text-[15px]">像素密度 (DPI)</span>
                <input id="vd-dpi" type="number" min="80" max="640" step="10" value="${vd.default_dpi}" class="w-24 text-right bg-transparent text-[15px] tabular-nums font-medium text-[#0A84FF] focus:outline-none">
              </div>
            </div>

            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">行为与渲染选项</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">动态自适应窗口缩放</span>${makeSwitch('vd-flex', vd.flex_display)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">隐藏虚拟屏系统导航栏</span>${makeSwitch('vd-nodecor', vd.no_system_decorations)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">实时采集显示帧率 (FPS)</span>${makeSwitch('vd-fps', vd.show_live_fps)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">独立本地输入法焦点</span>${makeSwitch('vd-ime', vd.ime_local)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">保持虚拟屏常驻活跃</span>${makeSwitch('vd-keepact', vd.keep_active)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <div><p class="text-[15px]">关闭时防手机外放静音</p><p class="text-[11.5px]" style="color: var(--app-subtext);">关闭虚拟屏时短暂静音手机媒体防止瞬间外放</p></div>
                ${makeSwitch('vd-silence', vd.silence_on_vd_close !== false)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">关闭窗口时保留后台应用</span>${makeSwitch('vd-keepcnt', vd.keep_content_on_close)}</div>
            </div>
          </div>
        `;
        bindBack();
        appContent.querySelectorAll('[data-vd-preset]').forEach((b) =>
          b.addEventListener('click', () => {
            const [w, h, dpi] = b.dataset.vdPreset.split(',').map(Number);
            saveConfig((c) => {
              c.virtual_display.default_width = w;
              c.virtual_display.default_height = h;
              c.virtual_display.default_dpi = dpi;
            });
            render('vd', 'none');
          })
        );
        const bindNum = (id, key, lo, hi) => {
          const el = document.getElementById(id);
          if (el)
            el.addEventListener('change', () => {
              const v = Math.max(lo, Math.min(hi, parseInt(el.value, 10) || lo));
              saveConfig((c) => {
                c.virtual_display[key] = v;
              });
            });
        };
        bindNum('vd-w', 'default_width', 240, 4096);
        bindNum('vd-h', 'default_height', 240, 4096);
        bindNum('vd-dpi', 'default_dpi', 80, 640);
        [
          ['vd-flex', 'flex_display'],
          ['vd-nodecor', 'no_system_decorations'],
          ['vd-fps', 'show_live_fps'],
          ['vd-ime', 'ime_local'],
          ['vd-keepact', 'keep_active'],
          ['vd-silence', 'silence_on_vd_close'],
          ['vd-keepcnt', 'keep_content_on_close'],
        ].forEach(([id, k]) => {
          document.getElementById(id).addEventListener('change', (e) => {
            saveConfig((c) => {
              c.virtual_display[k] = e.target.checked;
            });
          });
        });
        return;
      }

      // --- SUBPAGE: 画质与弱网缓冲 ---
      if (subpage === 'video') {
        const m = cfg.mirror;
        const delaySec = (m.network_buffer_ms / 1000).toFixed(2).replace(/0$/, '');
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader('设置', '画质与弱网缓冲')}

            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">弱网缓冲延迟（Wi-Fi 卡顿优化）</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between">
                <div>
                  <p class="text-[15.5px]">开启弱网平滑缓冲</p>
                  <p class="text-[12px]" style="color: var(--app-subtext);">同步增加音视频抖动缓冲，默认关闭</p>
                </div>
                ${makeSwitch('vid-netbuf-on', m.network_buffer_enabled, '#34C759')}
              </div>
              <div class="px-4 py-3 flex flex-col gap-1.5 ${m.network_buffer_enabled ? '' : 'opacity-45 pointer-events-none'}">
                <div class="flex justify-between text-[13.5px]">
                  <span>缓冲延迟时长</span>
                  <span id="vid-netbuf-lbl" class="tabular-nums font-semibold text-[#0A84FF]">${delaySec} 秒 (${m.network_buffer_ms} ms)</span>
                </div>
                <input id="vid-netbuf-ms" type="range" min="100" max="1000" step="50" value="${m.network_buffer_ms}" class="w-full accent-[#007AFF]">
                <div class="flex justify-between text-[11px] tabular-nums" style="color: var(--app-subtext);"><span>0.1s（低延迟）</span><span>0.5s</span><span>1.0s（极稳）</span></div>
              </div>
            </div>

            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">视频画质与码率</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-3 flex flex-col gap-1.5">
                <div class="flex justify-between text-[14.5px]">
                  <span>视频码率</span>
                  <span id="vid-br-lbl" class="tabular-nums font-semibold text-[#0A84FF]">${m.video_bit_rate_mbps} Mbps</span>
                </div>
                <input id="vid-br" type="range" min="2" max="64" step="2" value="${m.video_bit_rate_mbps}" class="w-full accent-[#007AFF]">
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">最大分辨率</span>
                ${segPills('max_size', [[0,'原生'],[1920,'1080p'],[1600,'1600'],[1280,'720p']], m.max_size)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">帧率上限</span>
                ${segPills('max_fps', [[0,'不限'],[120,'120'],[90,'90'],[60,'60'],[30,'30']], m.max_fps)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">视频编码</span>
                ${segPills('video_codec', [['h264','H.264'],['h265','H.265'],['av1','AV1']], m.video_codec)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">渲染驱动</span>
                ${segPills('render_driver', [['direct3d12','D3D12'],['direct3d11','D3D11'],['vulkan','Vulkan'],['auto','自动']], m.render_driver)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">画面旋转</span>
                ${segPills('orientation', [['auto','自动'],['0','0°'],['90','90°'],['180','180°'],['270','270°']], m.orientation)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between">
                <span class="text-[15px]">仅传音频（关闭视频流）</span>
                ${makeSwitch('vid-novideo', m.no_video)}
              </div>
            </div>
          </div>
        `;
        bindBack();
        document.getElementById('vid-netbuf-on').addEventListener('change', (e) => {
          saveConfig((c) => {
            c.mirror.network_buffer_enabled = e.target.checked;
          });
          render('video', 'none');
        });
        document.getElementById('vid-netbuf-ms').addEventListener('input', (e) => {
          const v = Number(e.target.value);
          const lbl = document.getElementById('vid-netbuf-lbl');
          if (lbl) lbl.textContent = `${(v / 1000).toFixed(2).replace(/0$/, '')} 秒 (${v} ms)`;
        });
        document.getElementById('vid-netbuf-ms').addEventListener('change', (e) => {
          const v = Number(e.target.value);
          saveConfig((c) => {
            c.mirror.network_buffer_ms = v;
          });
        });
        document.getElementById('vid-br').addEventListener('input', (e) => {
          const lbl = document.getElementById('vid-br-lbl');
          if (lbl) lbl.textContent = `${e.target.value} Mbps`;
        });
        document.getElementById('vid-br').addEventListener('change', (e) => {
          saveConfig((c) => {
            c.mirror.video_bit_rate_mbps = Number(e.target.value);
          });
        });
        document.getElementById('vid-novideo').addEventListener('change', (e) => {
          saveConfig((c) => {
            c.mirror.no_video = e.target.checked;
          });
        });
        appContent.querySelectorAll('[data-seg-name]').forEach((b) =>
          b.addEventListener('click', () => {
            const k = b.dataset.segName;
            const v = b.dataset.segVal;
            saveConfig((c) => {
              c.mirror[k] = k === 'max_size' || k === 'max_fps' ? Number(v) : v;
            });
            render('video', 'none');
          })
        );
        return;
      }

      // --- SUBPAGE: 音频与输入控制 ---
      if (subpage === 'audio_input') {
        const m = cfg.mirror;
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader('设置', '音频与输入控制')}
            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">音频传输</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15.5px]">同步传输手机声音</span>${makeSwitch('aud-en', m.enable_audio)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">音频源</span>
                ${segPills('audio_source', [['output','系统输出'],['playback','仅媒体'],['mic','麦克风']], m.audio_source)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">音频编码</span>
                ${segPills('audio_codec', [['opus','Opus'],['aac','AAC'],['flac','FLAC']], m.audio_codec)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">音频码率</span>
                ${segPills('audio_bit_rate_kbps', [[128,'128K'],[192,'192K'],[256,'256K'],[320,'320K']], m.audio_bit_rate_kbps)}
              </div>
              <button id="aud-restart-stream" type="button" class="w-full px-4 py-2.5 text-left text-[14.5px] font-medium text-[#007AFF] active:bg-black/5">重启主屏音频流立即生效</button>
            </div>

            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">键鼠与剪贴板</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">键盘模式</span>
                ${segPills('keyboard_mode', [['sdk','SDK'],['uhid','UHID'],['aoa','AOA']], m.keyboard_mode)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">鼠标模式</span>
                ${segPills('mouse_mode', [['sdk','SDK'],['uhid','UHID'],['aoa','AOA']], m.mouse_mode)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">自动双向同步剪贴板</span>${makeSwitch('inp-clip', !m.no_clipboard_autosync)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">仅观看模式（禁用操控）</span>${makeSwitch('inp-noctrl', m.no_control, '#FF9500')}</div>
            </div>
          </div>
        `;
        bindBack();
        const rstAud = document.getElementById('aud-restart-stream');
        if (rstAud) rstAud.addEventListener('click', () => postIpc({ cmd: 'restart_audio_stream' }));
        document.getElementById('aud-en').addEventListener('change', (e) => {
          saveConfig((c) => { c.mirror.enable_audio = e.target.checked; });
          if (typeof showDynamicIslandAlert === 'function') {
            showDynamicIslandAlert('音频转发已切换', '若已投屏请点击「重启主屏音频流立即生效」', '#0A84FF');
          }
        });
        document.getElementById('inp-clip').addEventListener('change', (e) =>
          saveConfig((c) => { c.mirror.no_clipboard_autosync = !e.target.checked; })
        );
        document.getElementById('inp-noctrl').addEventListener('change', (e) =>
          saveConfig((c) => { c.mirror.no_control = e.target.checked; })
        );
        appContent.querySelectorAll('[data-seg-name]').forEach((b) =>
          b.addEventListener('click', () => {
            const k = b.dataset.segName;
            const v = b.dataset.segVal;
            saveConfig((c) => {
              c.mirror[k] = k === 'audio_bit_rate_kbps' ? Number(v) : v;
            });
            render('audio_input', 'none');
          })
        );
        return;
      }

      // --- SUBPAGE: 摄像头采集 ---
      if (subpage === 'camera') {
        const cam = cfg.camera;
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader('设置', '摄像头采集')}
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">镜头选择</span>
                ${segPills('facing', [['back','后置'],['front','前置'],['external','外置']], cam.facing)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">分辨率</span>
                ${segPills('size', [['','最高'],['1280x720','720p'],['1920x1080','1080p'],['2560x1440','2K'],['3840x2160','4K']], cam.size)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">帧率</span>
                ${segPills('fps', [[0,'默认'],[30,'30'],[60,'60'],[120,'120']], cam.fps)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">画幅比例</span>
                ${segPills('aspect_ratio', [['','原生'],['16:9','16:9'],['4:3','4:3'],['1:1','1:1']], cam.aspect_ratio)}
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">方向镜像</span>
                ${segPills('orientation', [['auto','自动'],['flip0','镜像'],['90','90°'],['270','270°']], cam.orientation)}
              </div>
              <div class="px-4 py-3 flex flex-col gap-1.5">
                <div class="flex justify-between text-[14.5px]"><span>采集码率</span><span id="cam-br-lbl" class="tabular-nums font-semibold text-[#0A84FF]">${cam.bit_rate_mbps} Mbps</span></div>
                <input id="cam-br" type="range" min="4" max="32" step="2" value="${cam.bit_rate_mbps}" class="w-full accent-[#007AFF]">
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">同步采集手机麦克风</span>${makeSwitch('cam-mic', cam.enable_mic)}</div>
            </div>
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-4" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between">
                <span class="text-[14px] font-medium">已探测手机镜头 (${(SD.detected_cameras || []).length})</span>
                <button id="cam-probe-btn" type="button" class="text-[13px] font-medium text-[#007AFF] active:opacity-60">探测镜头</button>
              </div>
              ${
                (SD.detected_cameras || []).length
                  ? SD.detected_cameras.slice(0, 6).map((c) => `
                    <div class="px-4 py-2 flex items-center justify-between text-[12.5px]">
                      <span>ID ${escHtml(c.id)} · ${c.facing === 'front' ? '前置' : c.facing === 'external' ? '外置' : '后置'}</span>
                      <span class="tabular-nums" style="color: var(--app-subtext);">${escHtml((c.sizes || []).join(', ') || '自动')}${c.fps && c.fps.length ? ' · ' + c.fps.join('/') + 'fps' : ''}</span>
                    </div>`).join('')
                  : `<div class="px-4 py-2.5 text-[12px]" style="color: var(--app-subtext);">点击右上角「探测镜头」读取当前手机可用传感器规格 (Android 12+)</div>`
              }
            </div>
            <button id="cam-launch-now" type="button" class="w-full py-3 rounded-[14px] bg-[#007AFF] text-white text-[15.5px] font-semibold active:opacity-80">立即启动摄像头画面</button>
          </div>
        `;
        bindBack();
        const probeBtn = document.getElementById('cam-probe-btn');
        if (probeBtn) probeBtn.addEventListener('click', () => postIpc({ cmd: 'list_cameras' }));
        document.getElementById('cam-br').addEventListener('input', (e) => {
          const l = document.getElementById('cam-br-lbl');
          if (l) l.textContent = `${e.target.value} Mbps`;
        });
        document.getElementById('cam-br').addEventListener('change', (e) =>
          saveConfig((c) => { c.camera.bit_rate_mbps = Number(e.target.value); })
        );
        document.getElementById('cam-mic').addEventListener('change', (e) =>
          saveConfig((c) => { c.camera.enable_mic = e.target.checked; })
        );
        appContent.querySelectorAll('[data-seg-name]').forEach((b) =>
          b.addEventListener('click', () => {
            const k = b.dataset.segName;
            const v = b.dataset.segVal;
            saveConfig((c) => {
              c.camera[k] = k === 'fps' ? Number(v) : v;
            });
            render('camera', 'none');
          })
        );
        document.getElementById('cam-launch-now').addEventListener('click', () => {
          postIpc({ cmd: 'start_session', mode: 'Camera' });
        });
        return;
      }

      // --- SUBPAGE: 显示与外观 (1:1 ios_26_liquid_glass_1_1_simulator Light/Dark cards) ---
      if (subpage === 'display') {
        const isDark = cfg.theme === 'Dark';
        const isRed = Boolean(cfg.reduce_transparency);
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader('设置', '显示与外观')}
            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">外观</p>
            <div class="rounded-[14px] p-4 mb-5 grid grid-cols-2 gap-4 text-center" style="background: var(--app-card);">
              <button type="button" id="disp-light-pick" class="flex flex-col items-center gap-2">
                <span class="w-16 h-28 rounded-xl bg-[#F2F2F7] border-2 ${!isDark ? 'border-[#0A84FF]' : 'border-black/10'} flex items-center justify-center text-[11px] font-bold text-black shadow-sm">09:41</span>
                <span class="text-[13px] font-medium">浅色</span>
                <span class="w-5 h-5 rounded-full flex items-center justify-center text-[11px] ${!isDark ? 'bg-[#0A84FF] text-white' : 'border border-gray-400'}">${!isDark ? '✓' : ''}</span>
              </button>
              <button type="button" id="disp-dark-pick" class="flex flex-col items-center gap-2">
                <span class="w-16 h-28 rounded-xl bg-[#1C1C1E] border-2 ${isDark ? 'border-[#0A84FF]' : 'border-white/15'} flex items-center justify-center text-[11px] font-bold text-white shadow-sm">09:41</span>
                <span class="text-[13px] font-medium">深色</span>
                <span class="w-5 h-5 rounded-full flex items-center justify-center text-[11px] ${isDark ? 'bg-[#0A84FF] text-white' : 'border border-gray-400'}">${isDark ? '✓' : ''}</span>
              </button>
            </div>
            <div class="ios-list-card rounded-[14px] overflow-hidden" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15.5px]">降低透明度</span>${makeSwitch('set-rt-toggle', isRed)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15.5px]">主屏实时画面预览</span>${makeSwitch('set-live-prev', cfg.live_preview_enabled)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15.5px]">手机通知同步到电脑</span>${makeSwitch('set-notif-sync', cfg.notifications_enabled)}</div>
            </div>
          </div>
        `;
        bindBack();
        document.getElementById('disp-light-pick').addEventListener('click', () => {
          saveConfig((c) => { c.theme = 'Light'; });
          window.__sdApplyAppearance();
          render('display', 'none');
        });
        document.getElementById('disp-dark-pick').addEventListener('click', () => {
          saveConfig((c) => { c.theme = 'Dark'; });
          window.__sdApplyAppearance();
          render('display', 'none');
        });
        document.getElementById('set-rt-toggle').addEventListener('change', (e) => {
          saveConfig((c) => { c.reduce_transparency = e.target.checked; });
          window.__sdApplyAppearance();
        });
        document.getElementById('set-live-prev').addEventListener('change', (e) =>
          saveConfig((c) => { c.live_preview_enabled = e.target.checked; })
        );
        document.getElementById('set-notif-sync').addEventListener('change', (e) =>
          saveConfig((c) => { c.notifications_enabled = e.target.checked; })
        );
        return;
      }

      // --- SUBPAGE: 墙纸 (1:1 ios_26_liquid_glass_1_1_simulator Wallpapers) ---
      if (subpage === 'wallpaper') {
        const curWp = cfg.wallpaper || 'wp-aurora';
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader('设置', '墙纸')}
            <div class="rounded-[16px] p-4 grid grid-cols-2 gap-3.5" style="background: var(--app-card);">
              ${[
                ['wp-aurora', '液态极光'],
                ['wp-ocean', '蔚蓝海浪'],
                ['wp-sunset', '暮色紫霞'],
                ['wp-night', '深邃暗夜'],
              ]
                .map(([cls, label]) => {
                  const sel = curWp === cls;
                  return `
                  <button type="button" data-set-wp="${cls}" class="flex flex-col items-center gap-2 active:scale-95 transition-transform">
                    <span class="${cls} relative w-full h-[168px] rounded-[18px] shadow flex items-end justify-end p-2 ${
                    sel ? 'ring-2 ring-[#0A84FF] ring-offset-2 ring-offset-transparent' : ''
                  }">
                      ${sel ? '<span class="w-6 h-6 rounded-full bg-[#0A84FF] text-white text-[13px] font-bold flex items-center justify-center">✓</span>' : ''}
                    </span>
                    <span class="text-[13px] ${sel ? 'text-[#0A84FF] font-semibold' : ''}">${label}</span>
                  </button>`;
                })
                .join('')}
            </div>
          </div>
        `;
        bindBack();
        appContent.querySelectorAll('[data-set-wp]').forEach((b) =>
          b.addEventListener('click', () => {
            const chosen = b.dataset.setWp;
            saveConfig((c) => { c.wallpaper = chosen; });
            window.__sdApplyAppearance();
            if (typeof showDynamicIslandAlert === 'function') {
              showDynamicIslandAlert('墙纸已更换', '已保存到本地配置', '#0A84FF');
            }
            render('wallpaper', 'none');
          })
        );
        return;
      }

      // --- SUBPAGE: 窗口与电源行为 ---
      if (subpage === 'window_power') {
        const m = cfg.mirror;
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader('设置', '窗口与电源')}
            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">投屏窗口外观</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">投屏窗口始终置顶</span>${makeSwitch('wp-top', m.always_on_top)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">无边框沉浸窗口</span>${makeSwitch('wp-borderless', m.window_borderless)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">启动时直接全屏</span>${makeSwitch('wp-full', m.fullscreen)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">自定义标题</span>
                <input id="wp-title" type="text" value="${escHtml(m.custom_window_title)}" placeholder="留空自动使用设备/应用名" class="flex-1 bg-transparent text-right text-[14px] focus:outline-none" style="color: var(--app-subtext);">
              </div>
            </div>

            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">手机与电脑电源</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">投屏时关闭手机屏幕</span>${makeSwitch('wp-scroff', m.turn_screen_off)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">投屏期间手机保持唤醒</span>${makeSwitch('wp-awake', m.stay_awake)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">显示物理触摸圆点</span>${makeSwitch('wp-touch', m.show_touches)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">关闭投屏时自动锁屏</span>${makeSwitch('wp-pwroff', m.power_off_on_close)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">投屏时禁用电脑屏保</span>${makeSwitch('wp-nosaver', m.disable_screensaver)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15px]">投屏时防止电脑休眠</span>${makeSwitch('wp-nosleep', m.prevent_pc_sleep)}</div>
            </div>

            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">关闭主窗口时</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden" style="background: var(--app-card);">
              <div class="px-4 py-3 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">关闭行为</span>
                ${segPills('close_action', [['Ask','每次询问'],['MinimizeToTray','最小化托盘'],['Quit','直接退出']], cfg.close_action)}
              </div>
            </div>
          </div>
        `;
        bindBack();
        [
          ['wp-top', 'always_on_top'],
          ['wp-borderless', 'window_borderless'],
          ['wp-full', 'fullscreen'],
          ['wp-scroff', 'turn_screen_off'],
          ['wp-awake', 'stay_awake'],
          ['wp-touch', 'show_touches'],
          ['wp-pwroff', 'power_off_on_close'],
          ['wp-nosaver', 'disable_screensaver'],
          ['wp-nosleep', 'prevent_pc_sleep'],
        ].forEach(([id, k]) => {
          document.getElementById(id).addEventListener('change', (e) =>
            saveConfig((c) => { c.mirror[k] = e.target.checked; })
          );
        });
        document.getElementById('wp-title').addEventListener('change', (e) =>
          saveConfig((c) => { c.mirror.custom_window_title = e.target.value; })
        );
        appContent.querySelectorAll('[data-seg-name="close_action"]').forEach((b) =>
          b.addEventListener('click', () => {
            saveConfig((c) => { c.close_action = b.dataset.segVal; });
            render('window_power', 'none');
          })
        );
        return;
      }

      // --- SUBPAGE: 存储路径与运行时 ---
      if (subpage === 'paths') {
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader('设置', '路径与运行时')}
            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">文件保存与传输</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-3 flex flex-col gap-1.5">
                <div class="flex items-center justify-between">
                  <span class="text-[15px]">截图与录屏目录</span>
                  <div class="flex gap-2">
                    <button id="p-pick-cap" type="button" class="text-[13px] font-medium text-[#0A84FF]">浏览</button>
                    <button id="p-open-cap" type="button" class="text-[13px] font-medium text-[#34C759]">打开</button>
                  </div>
                </div>
                <p class="text-[11.5px] break-all" style="color: var(--app-subtext);">${escHtml(cfg.capture_dir || '默认下载目录')}</p>
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <span class="text-[14.5px] shrink-0">拖放上传目录</span>
                <input id="p-push-dir" type="text" value="${escHtml(cfg.push_target_dir)}" class="flex-1 bg-transparent text-right text-[13.5px] focus:outline-none" style="color: var(--app-subtext);">
              </div>
            </div>

            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">内核引擎路径（留空使用内置 v5.0.1）</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <div class="min-w-0">
                  <p class="text-[14.5px]">自定义 scrcpy.exe</p>
                  <p class="text-[11.5px] truncate" style="color: var(--app-subtext);">${escHtml(cfg.custom_scrcpy_path || '内置 scrcpy v5.0.1')}</p>
                </div>
                <button id="p-pick-scrcpy" type="button" class="text-[13.5px] font-medium text-[#0A84FF] shrink-0">选择</button>
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <div class="min-w-0">
                  <p class="text-[14.5px]">自定义 adb.exe</p>
                  <p class="text-[11.5px] truncate" style="color: var(--app-subtext);">${escHtml(cfg.custom_adb_path || '内置 adb')}</p>
                </div>
                <button id="p-pick-adb" type="button" class="text-[13.5px] font-medium text-[#0A84FF] shrink-0">选择</button>
              </div>
            </div>

            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">维护与重置</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden" style="background: var(--app-card);">
              <button id="p-open-cfg" type="button" class="w-full px-4 py-3 text-left text-[15px] text-[#0A84FF] active:bg-black/5">打开配置文件夹</button>
              <button id="p-clear-cache" type="button" class="w-full px-4 py-3 text-left text-[15px] text-[#FF9500] active:bg-black/5">清理应用图标与缩略图缓存</button>
              <button id="p-reset-all" type="button" class="w-full px-4 py-3 text-left text-[15px] text-[#FF3B30] active:bg-black/5">恢复全部默认设置</button>
            </div>
          </div>
        `;
        bindBack();
        document.getElementById('p-pick-cap').addEventListener('click', () => postIpc({ cmd: 'pick_capture_dir' }));
        document.getElementById('p-open-cap').addEventListener('click', () => postIpc({ cmd: 'open_folder', path: 'capture' }));
        document.getElementById('p-push-dir').addEventListener('change', (e) =>
          saveConfig((c) => { c.push_target_dir = e.target.value.trim() || '/sdcard/Download'; })
        );
        document.getElementById('p-pick-scrcpy').addEventListener('click', () => postIpc({ cmd: 'pick_binary', kind: 'scrcpy' }));
        document.getElementById('p-pick-adb').addEventListener('click', () => postIpc({ cmd: 'pick_binary', kind: 'adb' }));
        document.getElementById('p-open-cfg').addEventListener('click', () => postIpc({ cmd: 'open_folder', path: 'config' }));
        document.getElementById('p-clear-cache').addEventListener('click', () => postIpc({ cmd: 'clear_cache' }));
        document.getElementById('p-reset-all').addEventListener('click', () => {
          if (typeof showIOSAlert === 'function') {
            showIOSAlert({
              title: '恢复默认设置',
              message: '将重置全部投屏、虚拟屏、画质与外观配置，是否继续？',
              actions: [
                { label: '恢复默认', style: 'destructive', onClick: () => postIpc({ cmd: 'reset_config' }) },
                { label: '取消', style: 'cancel' },
              ],
            });
          } else {
            postIpc({ cmd: 'reset_config' });
          }
        });
        return;
      }

      // --- SUBPAGE: 通用与关于 ---
      if (subpage === 'about') {
        const rows = [
          ['软件名称', 'Scrcpy Desk'],
          ['软件版本', `${SD.runtime.version} (iOS 26 Liquid Glass)`],
          ['scrcpy 引擎', SD.runtime.scrcpy_version],
          ['ADB 版本', SD.runtime.adb_version],
          ['显示器刷新率', `${SD.runtime.monitor_max_fps} Hz`],
          ['运行模式', SD.runtime.is_portable ? '绿色便携模式' : '标准安装模式'],
          ['当前设备', dev ? devName : '未连接'],
          ['设备系统', dev && dev.android_version ? `Android ${dev.android_version}` : '—'],
          ['屏幕分辨率', dev && dev.resolution ? dev.resolution : '—'],
        ];
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader('设置', '通用与关于')}
            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">语言</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between">
                <span class="text-[15px]">界面语言</span>
                ${segPills('language', [['Zh','简体中文'],['En','English']], cfg.language)}
              </div>
            </div>
            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">关于本机与内核</p>
            <div class="ios-list-card rounded-[14px] overflow-hidden" style="background: var(--app-card);">
              ${rows
                .map(
                  ([k, v]) => `
                <div class="px-4 py-3 flex items-center justify-between gap-3 text-[14.5px]">
                  <span class="shrink-0">${escHtml(k)}</span>
                  <span class="truncate text-right tabular-nums" style="color: var(--app-subtext);">${escHtml(v)}</span>
                </div>`
                )
                .join('')}
            </div>
          </div>
        `;
        bindBack();
        appContent.querySelectorAll('[data-seg-name="language"]').forEach((b) =>
          b.addEventListener('click', () => {
            saveConfig((c) => { c.language = b.dataset.segVal; });
            render('about', 'none');
          })
        );
        return;
      }

      // --- ROOT SETTINGS PAGE (Exact 1:1 ios_26_liquid_glass_1_1_simulator Settings Layout) ---
      const modeLabel =
        cfg.launch_mode === 'Physical'
          ? '实体主屏'
          : cfg.launch_mode === 'Camera'
          ? '摄像头'
          : '虚拟屏';
      const vdSummary = `${cfg.virtual_display.default_width}×${cfg.virtual_display.default_height}`;
      const netBufTag = cfg.mirror.network_buffer_enabled
        ? `弱网 ${(cfg.mirror.network_buffer_ms / 1000).toFixed(1)}s`
        : `${cfg.mirror.video_bit_rate_mbps}M`;
      const devSub = dev
        ? `${dev.connection === 'Wifi' ? 'Wi-Fi' : 'USB'}${dev.battery_level != null ? ` · 电量 ${dev.battery_level}%` : ''} · ${dev.serial}`
        : '点击连接 USB 或通过无线配对添加 Android 设备';

      appContent.innerHTML = `
        <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
          <h1 class="text-[32px] font-bold tracking-tight mb-2.5 px-1">设置</h1>
          <div class="ios-search-box px-3 mb-4 flex items-center gap-2 shrink-0">
            <svg class="w-4 h-4 opacity-50 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
            <input id="set-search-in" type="text" value="${escHtml(SD.settingsSearchQ)}" placeholder="搜索设置项（弱网 / 虚拟屏 / 码率 / 墙纸…）" class="flex-1 bg-transparent text-[14.5px] focus:outline-none">
          </div>

          <!-- Top Device Profile Card (1:1 Apple Account Card Styling) -->
          <button type="button" data-set-nav="devices" class="rounded-[14px] p-3 mb-5 flex items-center gap-3.5 text-left active:opacity-80" style="background: var(--app-card);">
            <div class="w-[56px] h-[56px] rounded-full bg-gradient-to-br from-[#0A84FF] to-[#5E5CE6] text-white flex items-center justify-center shrink-0">
              <svg class="w-7 h-7" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="2" width="12" height="20" rx="2.5"/><line x1="10.5" y1="18" x2="13.5" y2="18"/></svg>
            </div>
            <div class="flex-1 min-w-0">
              <p class="text-[18px] font-medium leading-tight truncate">${escHtml(devName)}</p>
              <p class="text-[12.5px] mt-0.5 truncate" style="color: var(--app-subtext);">${escHtml(devSub)}</p>
            </div>
            <span class="text-[18px] opacity-35">›</span>
          </button>

          <!-- Group 1: 连接与模式 -->
          <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
            <div class="flex items-center justify-between px-3.5 py-2.5 gap-2" data-search-kw="默认投屏模式 实体主屏 虚拟屏 摄像头">
              <div class="flex items-center gap-3 shrink-0">${iconBadge('#FF9500', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"><rect x="2" y="4" width="20" height="13" rx="2"/><line x1="8" y1="21" x2="16" y2="21"/><line x1="12" y1="17" x2="12" y2="21"/></svg>')}<span class="text-[15.5px]">投屏模式</span></div>
              ${segPills('root_launch_mode', [['Physical','实体屏'],['VirtualDisplay','虚拟屏'],['Camera','摄像头']], cfg.launch_mode)}
            </div>
            <button type="button" data-set-nav="wireless" data-search-kw="无线局域网 wifi 配对 二维码 adb" class="w-full flex items-center justify-between px-3.5 py-2.5 text-left active:bg-black/5">
              <div class="flex items-center gap-3">${iconBadge('#007AFF', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M5 12.55a11 11 0 0 1 14.08 0"/><path d="M8.53 16.11a6 6 0 0 1 6.95 0"/><circle cx="12" cy="19.5" r="1.2" fill="currentColor" stroke="none"/></svg>')}<span class="text-[15.5px]">无线调试与配对</span></div>
              <span class="text-[14px]" style="color: var(--app-subtext);">${dev && dev.wifi_ssid ? escHtml(dev.wifi_ssid) : (cfg.auto_wifi_on_usb ? '自动' : '手动')} ›</span>
            </button>
            <div class="flex items-center justify-between px-3.5 py-2" data-search-kw="手机通知同步 toast 推送">
              <div class="flex items-center gap-3">${iconBadge('#FF3B30', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1"><path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9"/><path d="M13.73 21a2 2 0 0 1-3.46 0"/></svg>')}<span class="text-[15.5px]">手机通知同步</span></div>
              ${makeSwitch('set-root-notif', cfg.notifications_enabled)}
            </div>
            <div class="flex items-center justify-between px-3.5 py-2" data-search-kw="实时画面预览 缩略图">
              <div class="flex items-center gap-3">${iconBadge('#34C759', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1"><path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/></svg>')}<span class="text-[15.5px]">主屏实时预览</span></div>
              ${makeSwitch('set-root-prev', cfg.live_preview_enabled)}
            </div>
          </div>

          <!-- Group 2: 核心投屏参数 -->
          <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
            <button type="button" data-set-nav="vd" data-search-kw="虚拟显示器 分辨率 dpi 动态缩放 flex" class="w-full flex items-center justify-between px-3.5 py-2.5 text-left active:bg-black/5">
              <div class="flex items-center gap-3">${iconBadge('#AF52DE', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1"><rect x="3" y="4" width="14" height="11" rx="2"/><path d="M17 9h2a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2v-3"/></svg>')}<span class="text-[15.5px]">虚拟显示器</span></div>
              <span class="text-[14px] tabular-nums" style="color: var(--app-subtext);">${vdSummary} ›</span>
            </button>
            <button type="button" data-set-nav="video" data-search-kw="画质 弱网缓冲 延迟 码率 帧率 fps h264 h265 编码 渲染" class="w-full flex items-center justify-between px-3.5 py-2.5 text-left active:bg-black/5">
              <div class="flex items-center gap-3">${iconBadge('#007AFF', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"><line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/></svg>')}<span class="text-[15.5px]">画质与弱网缓冲</span></div>
              <span class="text-[14px] tabular-nums" style="color: var(--app-subtext);">${netBufTag} ›</span>
            </button>
            <button type="button" data-set-nav="audio_input" data-search-kw="音频 声音 麦克风 键盘 鼠标 剪贴板 输入" class="w-full flex items-center justify-between px-3.5 py-2.5 text-left active:bg-black/5">
              <div class="flex items-center gap-3">${iconBadge('#FF2D55', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/></svg>')}<span class="text-[15.5px]">音频与输入控制</span></div>
              <span class="text-[14px]" style="color: var(--app-subtext);">${cfg.mirror.enable_audio ? '音频开' : '静音'} ›</span>
            </button>
            <button type="button" data-set-nav="camera" data-search-kw="摄像头 相机 镜头 前置 后置 4k 1080p 麦克风" class="w-full flex items-center justify-between px-3.5 py-2.5 text-left active:bg-black/5">
              <div class="flex items-center gap-3">${iconBadge('#636366', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1"><path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/><circle cx="12" cy="13" r="4"/></svg>')}<span class="text-[15.5px]">摄像头采集</span></div>
              <span class="text-[14px]" style="color: var(--app-subtext);">${cfg.camera.facing === 'front' ? '前置' : '后置'} ${cfg.camera.fps}FPS ›</span>
            </button>
          </div>

          <!-- Group 3: 窗口、外观与墙纸 -->
          <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
            <button type="button" data-set-nav="display" data-search-kw="显示 外观 浅色 深色 暗黑 透明度" class="w-full flex items-center justify-between px-3.5 py-2.5 text-left active:bg-black/5">
              <div class="flex items-center gap-3">${iconBadge('#007AFF', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2"/></svg>')}<span class="text-[15.5px]">显示与外观</span></div>
              <span class="text-[14px]" style="color: var(--app-subtext);">${cfg.theme === 'Dark' ? '深色' : '浅色'} ›</span>
            </button>
            <button type="button" data-set-nav="wallpaper" data-search-kw="墙纸 壁纸 极光 海浪 紫霞 暗夜" class="w-full flex items-center justify-between px-3.5 py-2.5 text-left active:bg-black/5">
              <div class="flex items-center gap-3">${iconBadge('#32ADE6', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="3" width="18" height="18" rx="4"/><circle cx="9" cy="9" r="2" fill="currentColor" stroke="none"/><path d="m21 15-5-5L5 21"/></svg>')}<span class="text-[15.5px]">墙纸</span></div>
              <span class="text-[14px]" style="color: var(--app-subtext);">›</span>
            </button>
            <button type="button" data-set-nav="window_power" data-search-kw="窗口 置顶 无边框 全屏 电源 熄屏 常亮 托盘 关闭" class="w-full flex items-center justify-between px-3.5 py-2.5 text-left active:bg-black/5">
              <div class="flex items-center gap-3">${iconBadge('#FF9500', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1"><path d="M18.36 6.64a9 9 0 1 1-12.73 0"/><line x1="12" y1="2" x2="12" y2="12"/></svg>')}<span class="text-[15.5px]">窗口与电源</span></div>
              <span class="text-[14px]" style="color: var(--app-subtext);">${cfg.close_action === 'MinimizeToTray' ? '托盘' : modeLabel} ›</span>
            </button>
          </div>

          <!-- Group 4: 路径与关于 -->
          <div class="ios-list-card rounded-[14px] overflow-hidden" style="background: var(--app-card);">
            <button type="button" data-set-nav="paths" data-search-kw="路径 目录 截图 录屏 scrcpy adb 缓存 重置" class="w-full flex items-center justify-between px-3.5 py-2.5 text-left active:bg-black/5">
              <div class="flex items-center gap-3">${iconBadge('#34C759', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>')}<span class="text-[15.5px]">路径与运行时</span></div>
              <span class="text-[14px]" style="color: var(--app-subtext);">›</span>
            </button>
            <button type="button" data-set-nav="about" data-search-kw="通用 语言 关于 版本 序列号" class="w-full flex items-center justify-between px-3.5 py-2.5 text-left active:bg-black/5">
              <div class="flex items-center gap-3">${iconBadge('#8E8E93', '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.604.852.997 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>')}<span class="text-[15.5px]">通用与关于</span></div>
              <span class="text-[14px]" style="color: var(--app-subtext);">${escHtml(SD.runtime.version)} ›</span>
            </button>
          </div>
        </div>
      `;

      appContent.querySelectorAll('[data-set-nav]').forEach((b) =>
        b.addEventListener('click', () => render(b.dataset.setNav, 'push'))
      );
      appContent.querySelectorAll('[data-seg-name="root_launch_mode"]').forEach((b) =>
        b.addEventListener('click', () => {
          saveConfig((c) => { c.launch_mode = b.dataset.segVal; });
          render(null, 'none');
        })
      );
      document.getElementById('set-root-notif').addEventListener('change', (e) =>
        saveConfig((c) => { c.notifications_enabled = e.target.checked; })
      );
      document.getElementById('set-root-prev').addEventListener('change', (e) =>
        saveConfig((c) => { c.live_preview_enabled = e.target.checked; })
      );

      const sIn = document.getElementById('set-search-in');
      const applyFilter = (val) => {
        const q = val.trim().toLowerCase();
        SD.settingsSearchQ = val;
        appContent.querySelectorAll('.ios-list-card > *').forEach((row) => {
          const hay = ((row.textContent || '') + ' ' + (row.dataset.searchKw || '')).toLowerCase();
          row.style.display = !q || hay.includes(q) ? '' : 'none';
        });
      };
      if (sIn) {
        if (SD.settingsSearchQ) applyFilter(SD.settingsSearchQ);
        sIn.addEventListener('input', (e) => applyFilter(e.target.value));
      }
    };

    SD.activeAppRerender = () => render(SD.settingsSubpage, 'none');
    render(SD.settingsSubpage, 'none');
  };

  // =========================================================================
  // 2. iOS 26「文件」App — Real Android File Manager (Desktop + iOS 26 Style)
  // =========================================================================
  window.__renderScrcpyFiles = function (appContent) {
    const buildCrumbs = (dir) => {
      const norm = (dir || '/sdcard').replace(/\/+$/, '') || '/';
      if (norm === '/sdcard' || norm.startsWith('/sdcard/')) {
        const segs = [{ label: '内部存储', path: '/sdcard' }];
        const rest = norm.slice('/sdcard'.length).replace(/^\/+/, '');
        let acc = '/sdcard';
        if (rest) {
          rest.split('/').forEach((p) => {
            acc += '/' + p;
            segs.push({ label: p, path: acc });
          });
        }
        return segs;
      }
      const segs = [{ label: '/', path: '/' }];
      let acc = '';
      norm.split('/').filter(Boolean).forEach((p) => {
        acc += '/' + p;
        segs.push({ label: p, path: acc });
      });
      return segs;
    };

    const getSortedEntries = () => {
      const q = SD.fmSearch.trim().toLowerCase();
      const showHidden = Boolean(SD.config.show_hidden_files);
      const list = (SD.fm.entries || []).filter(
        (e) => (showHidden || !e.name.startsWith('.')) && (!q || e.name.toLowerCase().includes(q))
      );
      list.sort((a, b) => {
        if (a.is_dir !== b.is_dir) return a.is_dir ? -1 : 1;
        let cmp = 0;
        if (SD.fmSortBy === 'size') cmp = (a.size_bytes || 0) - (b.size_bytes || 0);
        else if (SD.fmSortBy === 'modified') cmp = (a.modified || '').localeCompare(b.modified || '');
        else cmp = a.name.toLowerCase().localeCompare(b.name.toLowerCase());
        return SD.fmSortDesc ? -cmp : cmp;
      });
      return list;
    };

    const renderFileIcon = (e) => {
      if (e.is_dir) {
        return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0" style="background: rgba(10,132,255,0.14); color: #007AFF;">
          <svg class="w-5 h-5" viewBox="0 0 24 24" fill="currentColor"><path d="M20 6h-8l-2-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2z"/></svg>
        </span>`;
      }
      const lower = e.name.toLowerCase();
      if (lower.endsWith('.apk')) {
        return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(52,199,89,0.16); color: #248A3D;">APK</span>`;
      }
      if (/\.(png|jpe?g|webp|gif|heic)$/.test(lower)) {
        return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(175,82,222,0.16); color: #AF52DE;">IMG</span>`;
      }
      if (/\.(mp4|mkv|mov|avi)$/.test(lower)) {
        return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(255,59,48,0.14); color: #FF3B30;">VID</span>`;
      }
      return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(142,142,147,0.16); color: var(--app-subtext);">FILE</span>`;
    };

    const render = () => {
      const dev = getSelectedDevice();
      const online = dev && dev.state === 'Online';
      const entries = getSortedEntries();
      const crumbs = buildCrumbs(SD.fm.current_dir);
      const isGrid = Boolean(SD.config.fm_grid_view);
      const selCount = SD.fmSelected.size;
      const totalBytes = entries.reduce((acc, e) => acc + (e.is_dir ? 0 : e.size_bytes || 0), 0);
      const atRoot = SD.fm.current_dir === '/sdcard' || SD.fm.current_dir === '/';

      let mainHtml = '';
      if (SD.fmTab === 'bookmarks') {
        const bms = SD.config.file_bookmarks || [];
        mainHtml = `
          <h1 class="text-[30px] font-bold tracking-tight mb-3 px-1">常用目录</h1>
          <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
            ${bms
              .map(
                (b) => `
              <div class="px-4 py-3 flex items-center justify-between gap-2">
                <button type="button" data-bm-go="${escHtml(b.path)}" class="flex-1 flex items-center gap-3 text-left min-w-0 active:opacity-70">
                  <svg class="w-5 h-5 text-[#007AFF] shrink-0" viewBox="0 0 24 24" fill="currentColor"><path d="M20 6h-8l-2-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2z"/></svg>
                  <div class="min-w-0">
                    <p class="text-[15px] font-medium truncate">${escHtml(b.name)}</p>
                    <p class="text-[11.5px] truncate" style="color: var(--app-subtext);">${escHtml(b.path)}</p>
                  </div>
                </button>
                <button type="button" data-bm-rm="${escHtml(b.path)}" class="text-[12px] text-[#FF3B30] px-2 py-1">移除</button>
              </div>`
              )
              .join('')}
          </div>
          <p class="text-[12px] px-2" style="color: var(--app-subtext);">提示：可将电脑文件直接拖拽到本窗口任意位置上传至当前目录（.apk 自动安装）。</p>
        `;
      } else {
        mainHtml = `
          <!-- Header Row -->
          <div class="flex items-center justify-between mb-2">
            <h1 class="text-[30px] font-bold tracking-tight">浏览</h1>
            <div class="flex items-center gap-1.5">
              <button id="fm-view-toggle" type="button" title="切换列表/网格" class="w-8 h-8 rounded-full flex items-center justify-center text-[#007AFF] active:scale-90" style="background: rgba(118,118,128,0.14);">
                ${
                  isGrid
                    ? '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"><line x1="8" y1="6" x2="21" y2="6"/><line x1="8" y1="12" x2="21" y2="12"/><line x1="8" y1="18" x2="21" y2="18"/><circle cx="4" cy="6" r="1"/><circle cx="4" cy="12" r="1"/><circle cx="4" cy="18" r="1"/></svg>'
                    : '<svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"><rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/></svg>'
                }
              </button>
              <button id="fm-refresh-btn" type="button" title="刷新目录" class="w-8 h-8 rounded-full flex items-center justify-center text-[#007AFF] active:scale-90" style="background: rgba(118,118,128,0.14);">
                <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M23 4v6h-6"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/></svg>
              </button>
              <button id="fm-more-menu" type="button" title="更多选项" class="w-8 h-8 rounded-full flex items-center justify-center text-[#007AFF] active:scale-90 text-[15px] font-bold" style="background: rgba(118,118,128,0.14);">•••</button>
            </div>
          </div>

          <!-- Search Box -->
          <div class="ios-search-box px-3 mb-2.5 flex items-center gap-2 shrink-0">
            <svg class="w-4 h-4 opacity-50 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
            <input id="fm-search-in" type="text" value="${escHtml(SD.fmSearch)}" placeholder="搜索当前目录 (Ctrl+F)" class="flex-1 bg-transparent text-[14px] focus:outline-none">
            ${SD.fmSearch ? '<button id="fm-search-clr" type="button" class="text-[12px] opacity-60 px-1">✕</button>' : ''}
          </div>

          <!-- Clickable Breadcrumb + Parent Up + Sort -->
          <div class="flex items-center gap-1.5 mb-2.5 overflow-x-auto no-scrollbar">
            <button id="fm-up-btn" type="button" ${atRoot ? 'disabled' : ''} class="px-2 py-1 rounded-lg text-[12px] font-medium shrink-0 ${atRoot ? 'opacity-30' : 'text-[#007AFF] active:opacity-60'}" style="background: rgba(118,118,128,0.12);">↑</button>
            <div class="flex items-center gap-1 text-[12.5px] flex-1 min-w-0 overflow-x-auto no-scrollbar whitespace-nowrap">
              ${crumbs
                .map(
                  (c, idx) =>
                    `${idx > 0 ? '<span class="opacity-35">›</span>' : ''}<button type="button" data-crumb="${escHtml(c.path)}" class="px-1.5 py-0.5 rounded-md ${
                      idx === crumbs.length - 1 ? 'font-semibold' : 'opacity-70 hover:text-[#007AFF]'
                    }">${escHtml(c.label)}</button>`
                )
                .join('')}
            </div>
            <button id="fm-sort-btn" type="button" class="px-2 py-1 rounded-lg text-[11.5px] shrink-0" style="background: rgba(118,118,128,0.12); color: var(--app-subtext);">
              ${SD.fmSortBy === 'name' ? '名称' : SD.fmSortBy === 'size' ? '大小' : '时间'}${SD.fmSortDesc ? '↓' : '↑'}
            </button>
          </div>

          ${
            SD.fmNewFolderOpen
              ? `<div class="rounded-[12px] p-2.5 mb-2.5 flex items-center gap-2" style="background: var(--app-card);">
                  <input id="fm-mkdir-in" type="text" placeholder="新文件夹名称" class="flex-1 bg-transparent text-[14px] focus:outline-none">
                  <button id="fm-mkdir-ok" type="button" class="px-3 py-1 rounded-lg bg-[#007AFF] text-white text-[12.5px] font-medium">创建</button>
                  <button id="fm-mkdir-cancel" type="button" class="text-[13px] opacity-60 px-1.5">取消</button>
                </div>`
              : ''
          }
          ${
            SD.fmRenaming
              ? `<div class="rounded-[12px] p-2.5 mb-2.5 flex items-center gap-2" style="background: var(--app-card);">
                  <input id="fm-ren-in" type="text" value="${escHtml(SD.fmRenaming.name)}" class="flex-1 bg-transparent text-[14px] focus:outline-none">
                  <button id="fm-ren-ok" type="button" class="px-3 py-1 rounded-lg bg-[#007AFF] text-white text-[12.5px] font-medium">重命名</button>
                  <button id="fm-ren-cancel" type="button" class="text-[13px] opacity-60 px-1.5">取消</button>
                </div>`
              : ''
          }
          ${
            SD.fm.busy_label
              ? `<div class="rounded-[12px] px-3 py-2 mb-2.5 text-[12.5px] text-[#007AFF] font-medium" style="background: rgba(0,122,255,0.10);">⏳ ${escHtml(SD.fm.busy_label)}</div>`
              : ''
          }

          <!-- Entries List / Grid -->
          ${
            !online
              ? `<div class="py-16 text-center text-[14px]" style="color: var(--app-subtext);">请先连接 Android 手机设备</div>`
              : SD.fm.loading && entries.length === 0
              ? `<div class="py-16 text-center text-[14px]" style="color: var(--app-subtext);">正在读取手机目录…</div>`
              : SD.fm.error
              ? `<div class="py-8 text-center text-[13px] text-[#FF3B30]">${escHtml(SD.fm.error)}</div>`
              : entries.length === 0
              ? `<div class="py-16 text-center text-[13.5px]" style="color: var(--app-subtext);">此目录为空 · 可直接拖入文件上传</div>`
              : isGrid
              ? `<div class="grid grid-cols-3 gap-2.5">
                  ${entries
                    .map((e, idx) => {
                      const sel = SD.fmSelected.has(e.full_path);
                      return `
                      <div data-fm-idx="${idx}" data-fm-path="${escHtml(e.full_path)}" class="group rounded-[14px] p-2.5 flex flex-col items-center gap-1.5 cursor-pointer transition-all ${
                        sel ? 'ring-2 ring-[#007AFF]' : ''
                      }" style="background: ${sel ? 'rgba(0,122,255,0.12)' : 'var(--app-card)'};">
                        ${renderFileIcon(e)}
                        <p class="text-[11.5px] font-medium text-center leading-tight line-clamp-2 w-full">${escHtml(e.name)}</p>
                        <p class="text-[10px] tabular-nums" style="color: var(--app-subtext);">${e.is_dir ? '文件夹' : fmtBytes(e.size_bytes)}</p>
                      </div>`;
                    })
                    .join('')}
                </div>`
              : `<div class="ios-list-card rounded-[14px] overflow-hidden" style="background: var(--app-card);">
                  ${entries
                    .map((e, idx) => {
                      const sel = SD.fmSelected.has(e.full_path);
                      const isApk = !e.is_dir && e.name.toLowerCase().endsWith('.apk');
                      const meta = e.is_dir ? (e.modified || '文件夹') : `${fmtBytes(e.size_bytes)}${e.modified ? ' · ' + e.modified : ''}`;
                      return `
                      <div data-fm-idx="${idx}" data-fm-path="${escHtml(e.full_path)}" class="group relative px-3 h-[50px] flex items-center gap-2.5 cursor-pointer transition-colors" style="${
                        sel ? 'background: rgba(0,122,255,0.11);' : ''
                      }">
                        ${sel ? '<span class="absolute left-0 top-2 bottom-2 w-[3px] rounded-r bg-[#007AFF]"></span>' : ''}
                        <button type="button" data-fm-cb="${escHtml(e.full_path)}" class="w-4 h-4 rounded-[4px] border flex items-center justify-center text-[10px] shrink-0 transition-opacity ${
                          sel || selCount > 0 ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'
                        } ${sel ? 'bg-[#007AFF] border-[#007AFF] text-white' : 'border-gray-400/60'}">${sel ? '✓' : ''}</button>
                        ${renderFileIcon(e)}
                        <div class="flex-1 min-w-0">
                          <p class="text-[13.5px] font-medium truncate leading-tight">${escHtml(e.name)}</p>
                          <p class="text-[11px] tabular-nums truncate mt-0.5" style="color: var(--app-subtext);">${escHtml(meta)}</p>
                        </div>
                        <div class="flex items-center gap-1 shrink-0 transition-opacity ${
                          sel ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'
                        }">
                          ${
                            isApk
                              ? `<button type="button" data-fm-apk="${idx}" class="px-2 py-0.5 rounded-full bg-[#007AFF] text-white text-[11px] font-semibold active:opacity-80">安装</button>`
                              : !e.is_dir
                              ? `<button type="button" data-fm-dl="${idx}" title="下载到电脑" class="w-7 h-7 rounded-full flex items-center justify-center text-[#007AFF]" style="background: rgba(0,122,255,0.12);">↓</button>`
                              : ''
                          }
                          <button type="button" data-fm-more="${idx}" title="更多操作" class="w-7 h-7 rounded-full flex items-center justify-center text-[13px]" style="background: rgba(118,118,128,0.14);">•••</button>
                        </div>
                      </div>`;
                    })
                    .join('')}
                </div>`
          }
        `;
      }

      // Bottom Floating Action / Status Bar + iOS 26 Tabbar
      const batchBarHtml =
        selCount > 0
          ? `<div class="px-3.5 py-2 flex items-center justify-between gap-2 border-t" style="background: var(--app-card); border-color: var(--app-sep);">
              <span class="text-[12.5px] font-semibold text-[#007AFF]">已选 ${selCount} 项</span>
              <div class="flex items-center gap-1.5">
                <button id="fm-batch-dl" type="button" class="px-2.5 py-1 rounded-lg bg-[#007AFF] text-white text-[12px] font-medium">下载</button>
                ${selCount === 1 ? '<button id="fm-batch-ren" type="button" class="px-2.5 py-1 rounded-lg text-[12px] font-medium" style="background: rgba(118,118,128,0.16);">重命名</button>' : ''}
                <button id="fm-batch-del" type="button" class="px-2.5 py-1 rounded-lg text-[12px] font-medium text-[#FF3B30]" style="background: rgba(255,59,48,0.12);">删除</button>
                <button id="fm-batch-clr" type="button" class="px-2 py-1 text-[12px] opacity-65">取消</button>
              </div>
            </div>`
          : `<div class="px-3.5 py-2 flex items-center justify-between gap-2 border-t" style="background: var(--app-card); border-color: var(--app-sep);">
              <span class="text-[11.5px] tabular-nums" style="color: var(--app-subtext);">共 ${entries.length} 项 · ${fmtBytes(totalBytes)}</span>
              <div class="flex items-center gap-1.5">
                <button id="fm-upload-btn" type="button" class="px-2.5 py-1 rounded-lg bg-[#007AFF] text-white text-[12px] font-medium">上传</button>
                <button id="fm-newdir-btn" type="button" class="px-2.5 py-1 rounded-lg text-[12px] font-medium" style="background: rgba(118,118,128,0.14);">新建</button>
                <button id="fm-star-btn" type="button" class="px-2 py-1 rounded-lg text-[12px]" style="background: rgba(118,118,128,0.14);">★</button>
              </div>
            </div>`;

      const tr = SD.transfer;
      const transferHtml = tr
        ? `<div class="px-3.5 py-2 border-t flex flex-col gap-1.5" style="background: var(--app-card); border-color: var(--app-sep);">
            <div class="flex items-center justify-between gap-2 text-[12px]">
              <span class="truncate font-medium">${escHtml(tr.status || tr.current_name)}</span>
              <button id="fm-cancel-transfer" type="button" class="text-[#FF3B30] font-semibold shrink-0 px-2 py-0.5 rounded-md" style="background: rgba(255,59,48,0.12);">取消</button>
            </div>
            <div class="w-full h-1.5 rounded-full overflow-hidden" style="background: rgba(120,120,128,0.2);">
              <div class="h-full rounded-full bg-[#007AFF] transition-all duration-200" style="width:${Math.max(8, Math.round(((tr.completed + 0.5) / Math.max(1, tr.total)) * 100))}%"></div>
            </div>
          </div>`
        : '';

      const quickLocationsHtml =
        SD.fmTab === 'recent'
          ? `
          <h1 class="text-[30px] font-bold tracking-tight mb-3 px-1">快速位置</h1>
          <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
            ${[
              ['内部存储', '/sdcard'],
              ['下载 (Download)', '/sdcard/Download'],
              ['手机相册 (DCIM)', '/sdcard/DCIM/Camera'],
              ['屏幕截图 (Screenshots)', '/sdcard/Pictures/Screenshots'],
              ['微信文件', '/sdcard/Android/data/com.tencent.mm/MicroMsg/Download'],
            ]
              .map(
                ([lbl, p]) => `
              <button type="button" data-bm-go="${escHtml(p)}" class="w-full px-4 py-3 flex items-center justify-between text-left active:bg-black/5">
                <div class="flex items-center gap-3 min-w-0">
                  <svg class="w-5 h-5 text-[#007AFF] shrink-0" viewBox="0 0 24 24" fill="currentColor"><path d="M20 6h-8l-2-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2z"/></svg>
                  <div class="min-w-0">
                    <p class="text-[15px] font-medium truncate">${lbl}</p>
                    <p class="text-[11.5px] truncate" style="color: var(--app-subtext);">${escHtml(p)}</p>
                  </div>
                </div>
                <span class="opacity-40">›</span>
              </button>`
              )
              .join('')}
          </div>`
          : '';

      appContent.innerHTML = `
        <div class="flex-1 flex flex-col overflow-hidden relative" style="background: var(--app-bg); color: var(--app-text);">
          <div class="flex-1 overflow-y-auto no-scrollbar pt-[54px] px-4 pb-[96px]">${SD.fmTab === 'recent' ? quickLocationsHtml : mainHtml}</div>
          <div class="shrink-0 pb-[74px]">${transferHtml}${SD.fmTab === 'browse' ? batchBarHtml : ''}</div>
          <nav class="ios-tabbar absolute bottom-0 inset-x-0 z-20 grid grid-cols-3 items-center pt-1.5">
            <button type="button" data-fm-tab="recent" class="flex flex-col items-center justify-center gap-0.5 ${SD.fmTab === 'recent' ? 'text-[#007AFF]' : 'opacity-45'}">
              <svg class="w-5 h-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2" stroke-linecap="round"/></svg>
              <span class="text-[10px] font-medium">最近项目</span>
            </button>
            <button type="button" data-fm-tab="bookmarks" class="flex flex-col items-center justify-center gap-0.5 ${SD.fmTab === 'bookmarks' ? 'text-[#007AFF]' : 'opacity-45'}">
              <svg class="w-5 h-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/></svg>
              <span class="text-[10px] font-medium">书签收藏</span>
            </button>
            <button type="button" data-fm-tab="browse" class="flex flex-col items-center justify-center gap-0.5 ${SD.fmTab === 'browse' ? 'text-[#007AFF]' : 'opacity-45'}">
              <svg class="w-5 h-5" viewBox="0 0 24 24" fill="currentColor"><path d="M20 6h-8l-2-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2z"/></svg>
              <span class="text-[10px] font-medium">浏览</span>
            </button>
          </nav>
        </div>
      `;

      const ct = document.getElementById('fm-cancel-transfer');
      if (ct) ct.addEventListener('click', () => postIpc({ cmd: 'cancel_transfer' }));
      const moreBtn = document.getElementById('fm-more-menu');
      if (moreBtn) moreBtn.addEventListener('click', () => {
        const curHidden = Boolean(SD.config.show_hidden_files);
        showIOSAlert({
          title: '文件视图选项',
          message: `当前目录：${SD.fm.current_dir}`,
          actions: [
            {
              label: curHidden ? '隐藏系统点文件 (.*)' : '显示系统隐藏文件 (.*)',
              onClick: () => {
                saveConfig((c) => { c.show_hidden_files = !curHidden; });
                render();
              },
            },
            {
              label: '新建文件夹',
              onClick: () => { SD.fmNewFolderOpen = true; render(); },
            },
            {
              label: '上传电脑文件至此目录',
              onClick: () => postIpc({ cmd: 'fm_upload_pick' }),
            },
            { label: '取消', style: 'cancel' },
          ],
        });
      });

      // Wire events
      appContent.querySelectorAll('[data-fm-tab]').forEach((b) =>
        b.addEventListener('click', () => { SD.fmTab = b.dataset.fmTab; render(); })
      );
      appContent.querySelectorAll('[data-bm-go]').forEach((b) =>
        b.addEventListener('click', () => {
          SD.fmTab = 'browse';
          SD.fmSelected.clear();
          postIpc({ cmd: 'fm_list', dir: b.dataset.bmGo });
          render();
        })
      );
      appContent.querySelectorAll('[data-bm-rm]').forEach((b) =>
        b.addEventListener('click', () => postIpc({ cmd: 'fm_remove_bookmark', path: b.dataset.bmRm }))
      );

      const vt = document.getElementById('fm-view-toggle');
      if (vt) vt.addEventListener('click', () => {
        saveConfig((c) => { c.fm_grid_view = !c.fm_grid_view; });
        render();
      });
      const rf = document.getElementById('fm-refresh-btn');
      if (rf) rf.addEventListener('click', () => postIpc({ cmd: 'fm_list', dir: SD.fm.current_dir }));
      const up = document.getElementById('fm-up-btn');
      if (up && !atRoot) up.addEventListener('click', () => {
        const parts = SD.fm.current_dir.replace(/\/+$/, '').split('/');
        parts.pop();
        SD.fmSelected.clear();
        postIpc({ cmd: 'fm_list', dir: parts.join('/') || '/' });
      });
      appContent.querySelectorAll('[data-crumb]').forEach((b) =>
        b.addEventListener('click', () => {
          SD.fmSelected.clear();
          postIpc({ cmd: 'fm_list', dir: b.dataset.crumb });
        })
      );
      const sb = document.getElementById('fm-sort-btn');
      if (sb) sb.addEventListener('click', () => {
        const order = ['name', 'modified', 'size'];
        const nextIdx = (order.indexOf(SD.fmSortBy) + 1) % order.length;
        SD.fmSortBy = order[nextIdx];
        SD.fmSortDesc = SD.fmSortBy !== 'name';
        render();
      });
      const sin = document.getElementById('fm-search-in');
      if (sin) sin.addEventListener('input', (e) => { SD.fmSearch = e.target.value; render(); });
      const sclr = document.getElementById('fm-search-clr');
      if (sclr) sclr.addEventListener('click', () => { SD.fmSearch = ''; render(); });

      // Desktop click (select) + double-click (open/install) + Ctrl/Shift multi-select
      appContent.querySelectorAll('[data-fm-idx]').forEach((el) => {
        const idx = Number(el.dataset.fmIdx);
        const entry = entries[idx];
        el.addEventListener('click', (ev) => {
          if (ev.target.closest('button')) return;
          if (ev.shiftKey && SD.fmAnchor) {
            const aIdx = entries.findIndex((x) => x.full_path === SD.fmAnchor);
            const lo = Math.min(aIdx < 0 ? 0 : aIdx, idx);
            const hi = Math.max(aIdx < 0 ? 0 : aIdx, idx);
            if (!ev.ctrlKey && !ev.metaKey) SD.fmSelected.clear();
            for (let i = lo; i <= hi; i++) SD.fmSelected.add(entries[i].full_path);
          } else if (ev.ctrlKey || ev.metaKey) {
            if (SD.fmSelected.has(entry.full_path)) SD.fmSelected.delete(entry.full_path);
            else SD.fmSelected.add(entry.full_path);
            SD.fmAnchor = entry.full_path;
          } else {
            SD.fmSelected.clear();
            SD.fmSelected.add(entry.full_path);
            SD.fmAnchor = entry.full_path;
          }
          SD.fmFocused = entry.full_path;
          render();
        });
        el.addEventListener('dblclick', (ev) => {
          if (ev.target.closest('button')) return;
          if (entry.is_dir) {
            SD.fmSelected.clear();
            postIpc({ cmd: 'fm_list', dir: entry.full_path });
          } else if (entry.name.toLowerCase().endsWith('.apk')) {
            postIpc({ cmd: 'fm_install_apk', full_path: entry.full_path, name: entry.name });
          } else {
            postIpc({ cmd: 'fm_open', full_path: entry.full_path, name: entry.name });
          }
        });
        el.addEventListener('contextmenu', (ev) => {
          ev.preventDefault();
          openFileActionSheet(entry);
        });
      });

      appContent.querySelectorAll('[data-fm-cb]').forEach((b) =>
        b.addEventListener('click', (ev) => {
          ev.stopPropagation();
          const fp = b.dataset.fmCb;
          if (SD.fmSelected.has(fp)) SD.fmSelected.delete(fp);
          else SD.fmSelected.add(fp);
          SD.fmAnchor = fp;
          render();
        })
      );
      appContent.querySelectorAll('[data-fm-apk]').forEach((b) =>
        b.addEventListener('click', (ev) => {
          ev.stopPropagation();
          const e = entries[Number(b.dataset.fmApk)];
          if (e) postIpc({ cmd: 'fm_install_apk', full_path: e.full_path, name: e.name });
        })
      );
      appContent.querySelectorAll('[data-fm-dl]').forEach((b) =>
        b.addEventListener('click', (ev) => {
          ev.stopPropagation();
          const e = entries[Number(b.dataset.fmDl)];
          if (e) postIpc({ cmd: 'fm_download', items: [[e.full_path, e.name]] });
        })
      );
      appContent.querySelectorAll('[data-fm-more]').forEach((b) =>
        b.addEventListener('click', (ev) => {
          ev.stopPropagation();
          const e = entries[Number(b.dataset.fmMore)];
          if (e) openFileActionSheet(e);
        })
      );

      // Bottom buttons
      const upBtn = document.getElementById('fm-upload-btn');
      if (upBtn) upBtn.addEventListener('click', () => postIpc({ cmd: 'fm_upload_pick' }));
      const ndBtn = document.getElementById('fm-newdir-btn');
      if (ndBtn) ndBtn.addEventListener('click', () => { SD.fmNewFolderOpen = !SD.fmNewFolderOpen; render(); });
      const stBtn = document.getElementById('fm-star-btn');
      if (stBtn) stBtn.addEventListener('click', () => postIpc({ cmd: 'fm_add_bookmark', path: SD.fm.current_dir }));

      const mkOk = document.getElementById('fm-mkdir-ok');
      if (mkOk) mkOk.addEventListener('click', () => {
        const v = document.getElementById('fm-mkdir-in').value.trim();
        if (v) postIpc({ cmd: 'fm_mkdir', name: v });
        SD.fmNewFolderOpen = false;
        render();
      });
      const mkCa = document.getElementById('fm-mkdir-cancel');
      if (mkCa) mkCa.addEventListener('click', () => { SD.fmNewFolderOpen = false; render(); });

      const renOk = document.getElementById('fm-ren-ok');
      if (renOk && SD.fmRenaming) renOk.addEventListener('click', () => {
        const v = document.getElementById('fm-ren-in').value.trim();
        if (v) postIpc({ cmd: 'fm_rename', full_path: SD.fmRenaming.full_path, new_name: v });
        SD.fmRenaming = null;
        render();
      });
      const renCa = document.getElementById('fm-ren-cancel');
      if (renCa) renCa.addEventListener('click', () => { SD.fmRenaming = null; render(); });

      const bDl = document.getElementById('fm-batch-dl');
      if (bDl) bDl.addEventListener('click', () => {
        const items = entries
          .filter((e) => !e.is_dir && SD.fmSelected.has(e.full_path))
          .map((e) => [e.full_path, e.name]);
        if (items.length) postIpc({ cmd: 'fm_download', items });
        SD.fmSelected.clear();
        render();
      });
      const bRen = document.getElementById('fm-batch-ren');
      if (bRen) bRen.addEventListener('click', () => {
        const p0 = [...SD.fmSelected][0];
        const e = entries.find((x) => x.full_path === p0);
        if (e) { SD.fmRenaming = e; render(); }
      });
      const bDel = document.getElementById('fm-batch-del');
      if (bDel) bDel.addEventListener('click', () => {
        const list = [...SD.fmSelected];
        if (!list.length) return;
        showIOSAlert({
          title: `删除 ${list.length} 项？`,
          message: '将从手机存储永久删除选中项目，无法撤销。',
          actions: [
            {
              label: '永久删除',
              style: 'destructive',
              onClick: () => {
                postIpc({ cmd: 'fm_delete', paths: list });
                SD.fmSelected.clear();
                render();
              },
            },
            { label: '取消', style: 'cancel' },
          ],
        });
      });
      const bClr = document.getElementById('fm-batch-clr');
      if (bClr) bClr.addEventListener('click', () => { SD.fmSelected.clear(); render(); });
    };

    const openFileActionSheet = (entry) => {
      const isApk = !entry.is_dir && entry.name.toLowerCase().endsWith('.apk');
      const actions = [];
      if (isApk) {
        actions.push({
          label: '安装到手机 (APK)',
          onClick: () => postIpc({ cmd: 'fm_install_apk', full_path: entry.full_path, name: entry.name }),
        });
      }
      actions.push({
        label: entry.is_dir ? '打开文件夹' : '打开 / 预览',
        onClick: () => {
          if (entry.is_dir) postIpc({ cmd: 'fm_list', dir: entry.full_path });
          else postIpc({ cmd: 'fm_open', full_path: entry.full_path, name: entry.name });
        },
      });
      if (!entry.is_dir) {
        actions.push({
          label: '下载到电脑',
          onClick: () => postIpc({ cmd: 'fm_download', items: [[entry.full_path, entry.name]] }),
        });
      }
      actions.push({
        label: '重命名',
        onClick: () => { SD.fmRenaming = entry; render(); },
      });
      actions.push({
        label: '删除',
        style: 'destructive',
        onClick: () => {
          showIOSAlert({
            title: `删除「${entry.name}」？`,
            message: '将从手机存储永久删除此项目，无法撤销。',
            actions: [
              {
                label: '永久删除',
                style: 'destructive',
                onClick: () => postIpc({ cmd: 'fm_delete', paths: [entry.full_path] }),
              },
              { label: '取消', style: 'cancel' },
            ],
          });
        },
      });
      actions.push({ label: '取消', style: 'cancel' });
      showIOSAlert({ title: entry.name, message: entry.full_path, actions });
    };

    if (SD.fm.entries.length === 0 && !SD.fm.loading && getSelectedDevice()) {
      postIpc({ cmd: 'fm_list', dir: SD.fm.current_dir });
    }
    SD.activeAppRerender = render;
    render();
  };

  // =========================================================================
  // 3. iOS 26「投屏」App — Mirror Console & Live Preview
  // =========================================================================
  window.__renderScrcpyMirror = function (appContent) {
    const render = () => {
      const dev = getSelectedDevice();
      const online = dev && dev.state === 'Online';
      const devName = getDeviceDisplayName(dev);
      const sessions = SD.active_sessions || [];
      const mode = SD.config.launch_mode;

      appContent.innerHTML = `
        <div class="flex-1 flex flex-col pt-[58px] px-4 pb-12 overflow-y-auto no-scrollbar" style="background: var(--app-bg); color: var(--app-text);">
          <div class="flex items-center justify-between mb-3 px-1">
            <h1 class="text-[28px] font-bold tracking-tight">投屏控制台</h1>
            <button id="mir-dev-btn" type="button" class="px-3 py-1 rounded-full text-[12.5px] font-medium flex items-center gap-1.5" style="background: var(--app-card);">
              <span class="w-2 h-2 rounded-full ${online ? 'bg-[#34C759]' : 'bg-[#FF9500]'}"></span>
              <span class="max-w-[115px] truncate">${escHtml(devName)}</span>
            </button>
          </div>

          <!-- Live Phone Preview Card -->
          <div class="rounded-[20px] p-3 mb-4 flex flex-col items-center justify-center relative overflow-hidden" style="background: var(--app-card); min-height: 230px;">
            ${
              online && SD.preview_gen > 0
                ? `<img id="mir-live-img" src="${previewUrl()}" class="max-h-[220px] rounded-[14px] shadow-md object-contain cursor-pointer" alt="手机实时画面">`
                : `<div class="py-10 text-center">
                    <div class="w-14 h-14 rounded-2xl mx-auto mb-3 flex items-center justify-center bg-[#007AFF]/12 text-[#007AFF]">
                      <svg class="w-7 h-7" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="6" y="2" width="12" height="20" rx="2.5"/><line x1="10.5" y1="18" x2="13.5" y2="18"/></svg>
                    </div>
                    <p class="text-[14.5px] font-semibold">${online ? '设备已就绪' : '等待手机连接'}</p>
                    <p class="text-[12px] mt-1" style="color: var(--app-subtext);">${online ? '点击下方按钮立即启动低延迟投屏' : '请通过 USB 线缆或「无线配对」连接'}</p>
                  </div>`
            }
          </div>

          <!-- Mode Segmented Control -->
          <div class="rounded-[13px] p-1 grid grid-cols-3 gap-1 mb-3.5" style="background: rgba(118,118,128,0.14);">
            ${[
              ['Physical', '实体主屏'],
              ['VirtualDisplay', '虚拟屏'],
              ['Camera', '摄像头'],
            ]
              .map(
                ([m, lbl]) => `
              <button type="button" data-mir-mode="${m}" class="py-2 rounded-[10px] text-[13.5px] font-semibold transition-all ${
                  mode === m ? 'shadow-sm' : 'opacity-65'
                }" style="${mode === m ? 'background: var(--app-card); color: var(--app-text);' : ''}">${lbl}</button>`
              )
              .join('')}
          </div>

          <!-- Primary CTA -->
          <div class="flex gap-2 mb-4">
            <button id="mir-start-btn" type="button" class="flex-1 py-3 rounded-[14px] text-[15px] font-semibold text-white active:scale-[0.98] transition-transform" style="background: ${
              online ? '#007AFF' : '#8E8E93'
            };">
              ${mode === 'Camera' ? '打开摄像头' : mode === 'VirtualDisplay' ? '打开独立虚拟桌面' : '启动实体主屏投屏'}
            </button>
            ${
              sessions.some((s) => s.mode === 'Physical')
                ? `<button id="mir-stop-phys" type="button" class="px-3.5 py-3 rounded-[14px] text-[13.5px] font-semibold text-[#FF9500] active:scale-95" style="background: rgba(255,149,0,0.14);">停主屏</button>`
                : ''
            }
            ${
              sessions.length > 0
                ? `<button id="mir-stop-all" type="button" class="px-3.5 py-3 rounded-[14px] text-[13.5px] font-semibold text-[#FF3B30] active:scale-95" style="background: rgba(255,59,48,0.12);">${sessions.length > 1 ? '全停' : '停止'}</button>`
                : ''
            }
          </div>

          <!-- Active Sessions -->
          ${
            sessions.length > 0
              ? `<p class="text-[12px] uppercase px-2 mb-1.5" style="color: var(--app-subtext);">运行中的窗口 (${sessions.length}) · 点击前置唤醒</p>
                <div class="ios-list-card rounded-[14px] overflow-hidden mb-4" style="background: var(--app-card);">
                  ${sessions
                    .map(
                      (s) => `
                    <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                      <button type="button" data-focus-key="${escHtml(s.key)}" class="flex-1 flex items-center gap-2 min-w-0 text-left active:opacity-65">
                        <span class="w-2 h-2 rounded-full bg-[#34C759] shrink-0"></span>
                        <span class="text-[14px] font-medium truncate">${escHtml(s.label)}</span>
                        ${s.fps ? `<span class="text-[11px] px-1.5 py-0.5 rounded-full text-[#34C759] tabular-nums" style="background: rgba(52,199,89,0.14);">${s.fps} FPS</span>` : ''}
                      </button>
                      <button type="button" data-stop-key="${escHtml(s.key)}" class="text-[12.5px] font-medium text-[#FF3B30] px-2 py-1 shrink-0">关闭</button>
                    </div>`
                    )
                    .join('')}
                </div>`
              : ''
          }

          <!-- Quick Hardware Remote -->
          <p class="text-[12px] uppercase px-2 mb-1.5" style="color: var(--app-subtext);">手机快捷遥控</p>
          <div class="rounded-[14px] p-3 grid grid-cols-4 gap-2" style="background: var(--app-card);">
            ${[
              ['back', '返回'],
              ['home', '主页'],
              ['recents', '多任务'],
              ['rotate', '旋转'],
              ['vol_up', '音量+'],
              ['vol_down', '音量-'],
              ['screenshot', '截屏'],
              ['record', '录屏'],
            ]
              .map(
                ([act, lbl]) => `
              <button type="button" data-mir-key="${act}" class="py-2.5 rounded-[10px] text-[12.5px] font-medium active:scale-95 transition-transform" style="background: rgba(118,118,128,0.12);">${lbl}</button>`
              )
              .join('')}
          </div>
        </div>
      `;

      document.getElementById('mir-dev-btn').addEventListener('click', () => {
        if (typeof window.__sdOpenDeviceSwitcher === 'function') window.__sdOpenDeviceSwitcher();
        else window.__sdOpenSettingsSubpage('devices');
      });
      const liveImg = document.getElementById('mir-live-img');
      if (liveImg) liveImg.addEventListener('click', () => postIpc({ cmd: 'start_session', mode: 'Physical' }));
      appContent.querySelectorAll('[data-mir-mode]').forEach((b) =>
        b.addEventListener('click', () => {
          saveConfig((c) => { c.launch_mode = b.dataset.mirMode; });
          render();
        })
      );
      document.getElementById('mir-start-btn').addEventListener('click', () => {
        if (!online) {
          window.__sdOpenApp('wireless');
          return;
        }
        postIpc({ cmd: 'start_session', mode: SD.config.launch_mode });
      });
      const sp = document.getElementById('mir-stop-phys');
      if (sp) sp.addEventListener('click', () => postIpc({ cmd: 'stop_mode', mode: 'Physical' }));
      const sa = document.getElementById('mir-stop-all');
      if (sa) sa.addEventListener('click', () => postIpc({ cmd: 'stop_all_sessions' }));
      appContent.querySelectorAll('[data-focus-key]').forEach((b) =>
        b.addEventListener('click', () => postIpc({ cmd: 'focus_session', key: b.dataset.focusKey }))
      );
      appContent.querySelectorAll('[data-stop-key]').forEach((b) =>
        b.addEventListener('click', () => postIpc({ cmd: 'stop_session', key: b.dataset.stopKey }))
      );
      appContent.querySelectorAll('[data-mir-key]').forEach((b) =>
        b.addEventListener('click', () => {
          const act = b.dataset.mirKey;
          if (act === 'screenshot') postIpc({ cmd: 'take_screenshot' });
          else if (act === 'record') postIpc({ cmd: 'start_session', mode: 'Physical', record: true });
          else postIpc({ cmd: 'send_key', action: act });
        })
      );
    };
    SD.activeAppRerender = render;
    render();
  };

  // =========================================================================
  // 4. iOS 26「无线配对」App — QR Code + mDNS Discovery + Manual Connect
  // =========================================================================
  window.__renderScrcpyWireless = function (appContent) {
    let manualAddr = '';
    let pairAddr = '';
    let pairCode = '';

    const render = () => {
      const qr = SD.qr || {};
      appContent.innerHTML = `
        <div class="flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar" style="background: var(--app-bg); color: var(--app-text);">
          <div class="flex items-center justify-between mb-3 px-1">
            <h1 class="text-[28px] font-bold tracking-tight">无线配对</h1>
            <button id="wl-scan-btn" type="button" class="text-[14.5px] font-medium text-[#0A84FF] active:opacity-60">扫描局域网</button>
          </div>

          <!-- QR Pairing Card -->
          <div class="rounded-[18px] p-4 mb-5 flex flex-col items-center text-center" style="background: var(--app-card);">
            ${
              qr.active && qr.svg
                ? `<div class="w-[180px] h-[180px] rounded-[14px] overflow-hidden p-2 bg-white shadow-sm mb-3">${qr.svg}</div>
                   <p class="text-[13px] font-medium">${escHtml(qr.status)}</p>
                   <p class="text-[11.5px] mt-1 tabular-nums" style="color: var(--app-subtext);">配对服务：${escHtml(qr.service_name)}</p>
                   <div class="flex gap-2 mt-3">
                     <button id="wl-qr-new" type="button" class="px-3.5 py-1.5 rounded-full bg-[#007AFF] text-white text-[13px] font-medium">刷新二维码</button>
                     <button id="wl-qr-stop" type="button" class="px-3.5 py-1.5 rounded-full text-[13px]" style="background: rgba(118,118,128,0.14);">停止</button>
                   </div>`
                : `<div class="w-12 h-12 rounded-2xl mb-2.5 flex items-center justify-center bg-[#007AFF]/12 text-[#007AFF]">
                     <svg class="w-6 h-6" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="3" width="7" height="7"/><rect x="14" y="3" width="7" height="7"/><rect x="3" y="14" width="7" height="7"/><path d="M14 14h3v3h-3zM19 19h2v2h-2zM14 20h3"/></svg>
                   </div>
                   <p class="text-[15.5px] font-semibold">Android 11+ 扫码无线调试</p>
                   <p class="text-[12px] mt-1 mb-3" style="color: var(--app-subtext);">手机打开「开发者选项 → 无线调试 → 使用二维码配对」即可免线连接</p>
                   <div class="flex gap-2 w-full">
                     <button id="wl-qr-new" type="button" class="flex-1 py-2.5 rounded-[12px] bg-[#007AFF] text-white text-[14px] font-semibold active:opacity-80">生成配对二维码</button>
                     <button id="wl-tcpip" type="button" class="px-3.5 py-2.5 rounded-[12px] text-[13.5px] font-medium" style="background: rgba(118,118,128,0.14);">USB 转无线</button>
                   </div>`
            }
          </div>

          <!-- mDNS Discovered Devices -->
          ${
            SD.mdns_services && SD.mdns_services.length > 0
              ? `<p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">附近无线调试服务</p>
                 <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
                   ${SD.mdns_services
                     .map(
                       (s) => `
                     <button type="button" data-mdns-conn="${escHtml(s.address)}" class="w-full px-4 py-3 flex items-center justify-between text-left active:bg-black/5">
                       <div class="min-w-0">
                         <p class="text-[14.5px] font-medium truncate tabular-nums">${escHtml(s.address)}</p>
                         <p class="text-[11.5px] truncate" style="color: var(--app-subtext);">${escHtml(s.instance)} · ${escHtml(s.service_type)}</p>
                       </div>
                       <span class="text-[13px] font-semibold text-[#007AFF]">连接</span>
                     </button>`
                     )
                     .join('')}
                 </div>`
              : ''
          }

          <!-- Manual IP:Port Connect -->
          <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">手动 IP 连接</p>
          <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
            <div class="px-4 py-2.5 flex items-center gap-2">
              <input id="wl-conn-in" type="text" value="${escHtml(manualAddr)}" placeholder="192.168.1.100:5555" class="flex-1 bg-transparent text-[14.5px] tabular-nums focus:outline-none">
              <button id="wl-conn-go" type="button" class="px-3.5 py-1.5 rounded-lg bg-[#007AFF] text-white text-[13px] font-medium">连接</button>
            </div>
          </div>

          <!-- Manual Pair Code -->
          <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">配对码配对</p>
          <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
            <div class="px-4 py-2.5 flex items-center gap-2">
              <input id="wl-pair-addr" type="text" value="${escHtml(pairAddr)}" placeholder="配对地址 IP:端口" class="flex-1 bg-transparent text-[14px] tabular-nums focus:outline-none">
            </div>
            <div class="px-4 py-2.5 flex items-center gap-2">
              <input id="wl-pair-code" type="text" value="${escHtml(pairCode)}" placeholder="6 位 WLAN 配对码" class="flex-1 bg-transparent text-[14px] tabular-nums focus:outline-none">
              <button id="wl-pair-go" type="button" class="px-3.5 py-1.5 rounded-lg bg-[#34C759] text-white text-[13px] font-medium">配对</button>
            </div>
          </div>
        </div>
      `;

      document.getElementById('wl-scan-btn').addEventListener('click', () => postIpc({ cmd: 'wireless_mdns_scan' }));
      const qn = document.getElementById('wl-qr-new');
      if (qn) qn.addEventListener('click', () => postIpc({ cmd: 'wireless_qr_start' }));
      const qs = document.getElementById('wl-qr-stop');
      if (qs) qs.addEventListener('click', () => postIpc({ cmd: 'wireless_qr_stop' }));
      const tp = document.getElementById('wl-tcpip');
      if (tp) tp.addEventListener('click', () => postIpc({ cmd: 'wireless_enable_tcpip' }));
      appContent.querySelectorAll('[data-mdns-conn]').forEach((b) =>
        b.addEventListener('click', () => postIpc({ cmd: 'wireless_connect', address: b.dataset.mdnsConn }))
      );
      document.getElementById('wl-conn-go').addEventListener('click', () => {
        manualAddr = document.getElementById('wl-conn-in').value.trim();
        if (manualAddr) postIpc({ cmd: 'wireless_connect', address: manualAddr });
      });
      document.getElementById('wl-pair-go').addEventListener('click', () => {
        pairAddr = document.getElementById('wl-pair-addr').value.trim();
        pairCode = document.getElementById('wl-pair-code').value.trim();
        if (pairAddr && pairCode) postIpc({ cmd: 'wireless_pair', address: pairAddr, code: pairCode });
      });
    };
    postIpc({ cmd: 'wireless_mdns_scan' });
    SD.activeAppRerender = render;
    render();
  };

  // =========================================================================
  // 5. iOS 26「虚拟屏」App — Running Virtual Displays + All Android Apps
  // =========================================================================
  window.__renderScrcpyVdHub = function (appContent) {
    let query = '';
    const render = () => {
      const vdSessions = (SD.active_sessions || []).filter((s) => s.mode === 'VirtualDisplay');
      const apps = (SD.device_apps || []).filter(
        (a) =>
          !query ||
          a.name.toLowerCase().includes(query.toLowerCase()) ||
          a.package.toLowerCase().includes(query.toLowerCase())
      );

      appContent.innerHTML = `
        <div class="flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar" style="background: var(--app-bg); color: var(--app-text);">
          <div class="flex items-center justify-between mb-2.5 px-1">
            <h1 class="text-[28px] font-bold tracking-tight">虚拟屏</h1>
            <button id="vd-bare-open" type="button" class="px-3 py-1.5 rounded-full bg-[#007AFF] text-white text-[12.5px] font-semibold active:opacity-80">+ 新建桌面</button>
          </div>
          <div class="ios-search-box px-3 mb-4 flex items-center gap-2 shrink-0">
            <svg class="w-4 h-4 opacity-50 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
            <input id="vd-search-in" type="text" value="${escHtml(query)}" placeholder="搜索手机应用并在虚拟屏打开…" class="flex-1 bg-transparent text-[14.5px] focus:outline-none">
          </div>

          ${
            vdSessions.length > 0
              ? `<div class="flex items-center justify-between px-1 mb-2">
                   <span class="text-[12px] uppercase" style="color: var(--app-subtext);">运行中 (${vdSessions.length})</span>
                   <button id="vd-close-all" type="button" class="text-[12.5px] font-medium text-[#FF3B30]">全部关闭</button>
                 </div>
                 <div class="grid grid-cols-2 gap-2.5 mb-5">
                   ${vdSessions
                     .map(
                       (s) => `
                     <div class="rounded-[16px] p-3 flex flex-col items-center gap-2 relative" style="background: var(--app-card);">
                       <button type="button" data-vd-stop="${escHtml(s.key)}" class="absolute top-2 right-2 w-6 h-6 rounded-full text-[11px] flex items-center justify-center" style="background: rgba(255,59,48,0.12); color: #FF3B30;">✕</button>
                       <div class="w-12 h-12 rounded-[12px] overflow-hidden flex items-center justify-center text-white font-bold text-[18px]" style="background:${s.package ? pkgColor(s.package) : '#007AFF'};">
                         ${s.package && SD.cached_icons.has(s.package) ? `<img src="${iconUrlForPkg(s.package)}" class="w-full h-full object-cover">` : escHtml(s.label[0] || 'V')}
                       </div>
                       <p class="text-[13px] font-semibold truncate w-full text-center">${escHtml(s.label)}</p>
                     </div>`
                     )
                     .join('')}
                 </div>`
              : ''
          }

          <p class="text-[12px] uppercase px-1 mb-2" style="color: var(--app-subtext);">手机已安装应用 (${apps.length}) · 右键可设专属画幅</p>
          ${
            apps.length === 0
              ? `<div class="rounded-[14px] p-6 text-center text-[13.5px]" style="background: var(--app-card); color: var(--app-subtext);">${SD.apps_loading ? '正在读取手机应用列表…' : '未读取到应用，请确认手机已连接'}</div>`
              : `<div class="rounded-[16px] p-3.5 grid grid-cols-4 gap-y-4 gap-x-2" style="background: var(--app-card);">
                  ${apps
                    .slice(0, 80)
                    .map((a) => {
                      const hasIc = SD.cached_icons.has(a.package);
                      return `
                      <button type="button" data-vd-launch="${escHtml(a.package)}" data-vd-name="${escHtml(a.name)}" class="flex flex-col items-center gap-1.5 active:scale-90 transition-transform">
                        <div class="ios-squircle w-[52px] h-[52px] flex items-center justify-center text-white font-semibold text-[18px] shadow-sm" style="background:${hasIc ? '#FFFFFF' : pkgColor(a.package)};">
                          ${hasIc ? `<img src="${iconUrlForPkg(a.package)}" class="w-full h-full object-cover">` : escHtml((a.name || 'A')[0])}
                        </div>
                        <span class="text-[11px] leading-tight truncate w-full text-center">${escHtml(a.name)}</span>
                      </button>`;
                    })
                    .join('')}
                </div>`
          }
        </div>
      `;

      document.getElementById('vd-bare-open').addEventListener('click', () => {
        postIpc({ cmd: 'start_session', mode: 'VirtualDisplay' });
      });
      const ca = document.getElementById('vd-close-all');
      if (ca) ca.addEventListener('click', () => {
        vdSessions.forEach((s) => postIpc({ cmd: 'stop_session', key: s.key }));
      });
      appContent.querySelectorAll('[data-vd-stop]').forEach((b) =>
        b.addEventListener('click', () => postIpc({ cmd: 'stop_session', key: b.dataset.vdStop }))
      );
      const si = document.getElementById('vd-search-in');
      if (si) si.addEventListener('input', (e) => { query = e.target.value; render(); });
      appContent.querySelectorAll('[data-vd-launch]').forEach((b) => {
        const pkg = b.dataset.vdLaunch;
        const name = b.dataset.vdName;
        if (!SD.cached_icons.has(pkg)) postIpc({ cmd: 'request_app_icon', package: pkg });
        b.addEventListener('click', () => {
          postIpc({ cmd: 'start_session', mode: 'VirtualDisplay', package: pkg, app_name: name });
        });
        b.addEventListener('contextmenu', (ev) => {
          ev.preventDefault();
          window.__sdOpenAppOverrideModal(pkg, name);
        });
      });
    };
    SD.activeAppRerender = render;
    render();
  };

  // =========================================================================
  // 6. Per-App Custom Virtual Display Override Modal (iOS 26 Style)
  // =========================================================================
  window.__sdOpenAppOverrideModal = function (pkg, name) {
    const existing = (SD.config.app_overrides && SD.config.app_overrides[pkg]) || {
      width: SD.config.virtual_display.default_width,
      height: SD.config.virtual_display.default_height,
      dpi: SD.config.virtual_display.default_dpi,
      video_bit_rate_mbps: SD.config.mirror.video_bit_rate_mbps,
      max_fps: SD.config.mirror.max_fps,
      flex_display: SD.config.virtual_display.flex_display,
      enable_audio: SD.config.mirror.enable_audio,
      always_on_top: false,
    };

    const backdrop = document.createElement('div');
    backdrop.className = 'absolute inset-0 z-[95] flex items-center justify-center p-5';
    backdrop.style.cssText = 'background: rgba(0,0,0,0.45); backdrop-filter: blur(18px);';
    backdrop.innerHTML = `
      <div class="w-full max-w-[332px] rounded-[22px] p-4 shadow-2xl" style="background: var(--app-bg); color: var(--app-text);">
        <div class="flex items-center justify-between mb-3">
          <div class="min-w-0">
            <p class="text-[16px] font-bold truncate">${escHtml(name)}</p>
            <p class="text-[11px] truncate" style="color: var(--app-subtext);">专属虚拟屏参数</p>
          </div>
          <button id="ov-close" type="button" class="w-7 h-7 rounded-full flex items-center justify-center text-[13px]" style="background: rgba(118,118,128,0.16);">✕</button>
        </div>
        <div class="ios-list-card rounded-[14px] overflow-hidden mb-3.5" style="background: var(--app-card);">
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">宽度</span><input id="ov-w" type="number" value="${existing.width}" class="w-20 text-right bg-transparent text-[14px] text-[#0A84FF] tabular-nums focus:outline-none"></div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">高度</span><input id="ov-h" type="number" value="${existing.height}" class="w-20 text-right bg-transparent text-[14px] text-[#0A84FF] tabular-nums focus:outline-none"></div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">DPI</span><input id="ov-dpi" type="number" value="${existing.dpi}" class="w-20 text-right bg-transparent text-[14px] text-[#0A84FF] tabular-nums focus:outline-none"></div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">码率 (Mbps)</span><input id="ov-br" type="number" value="${existing.video_bit_rate_mbps}" class="w-20 text-right bg-transparent text-[14px] text-[#0A84FF] tabular-nums focus:outline-none"></div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">动态缩放</span>${makeSwitch('ov-flex', existing.flex_display)}</div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">同步声音</span>${makeSwitch('ov-aud', existing.enable_audio)}</div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">窗口置顶</span>${makeSwitch('ov-top', existing.always_on_top)}</div>
        </div>
        <div class="flex gap-2">
          <button id="ov-reset" type="button" class="px-3 py-2.5 rounded-[12px] text-[13.5px] font-medium text-[#FF3B30]" style="background: rgba(255,59,48,0.12);">恢复全局</button>
          <button id="ov-save" type="button" class="flex-1 py-2.5 rounded-[12px] bg-[#007AFF] text-white text-[14px] font-semibold">保存参数</button>
        </div>
      </div>
    `;
    document.getElementById('phone-viewport').appendChild(backdrop);
    const close = () => backdrop.remove();
    backdrop.addEventListener('click', (e) => { if (e.target === backdrop) close(); });
    backdrop.querySelector('#ov-close').addEventListener('click', close);
    backdrop.querySelector('#ov-reset').addEventListener('click', () => {
      postIpc({ cmd: 'set_app_override', package: pkg, config: null });
      close();
    });
    backdrop.querySelector('#ov-save').addEventListener('click', () => {
      postIpc({
        cmd: 'set_app_override',
        package: pkg,
        config: {
          width: parseInt(backdrop.querySelector('#ov-w').value, 10) || 1240,
          height: parseInt(backdrop.querySelector('#ov-h').value, 10) || 2400,
          dpi: parseInt(backdrop.querySelector('#ov-dpi').value, 10) || 420,
          video_bit_rate_mbps: parseInt(backdrop.querySelector('#ov-br').value, 10) || 16,
          max_fps: existing.max_fps || 0,
          flex_display: backdrop.querySelector('#ov-flex').checked,
          enable_audio: backdrop.querySelector('#ov-aud').checked,
          always_on_top: backdrop.querySelector('#ov-top').checked,
        },
      });
      close();
    });
  };

  // =========================================================================
  // 7. OS Drag-and-Drop Overlay + Close Window Native iOS 26 Prompt
  // =========================================================================
  function ensureDropOverlay() {
    let el = document.getElementById('sd-drop-overlay');
    if (el) return el;
    el = document.createElement('div');
    el.id = 'sd-drop-overlay';
    el.className = 'hidden absolute inset-0 z-[99] flex items-center justify-center p-6 pointer-events-none';
    el.style.cssText = 'background: rgba(8,12,24,0.52); backdrop-filter: blur(26px) saturate(180%);';
    el.innerHTML = `
      <div class="lg-glass w-full max-w-[300px] rounded-[28px] p-6 text-center text-white flex flex-col items-center gap-2.5">
        <div class="w-14 h-14 rounded-2xl bg-[#007AFF] flex items-center justify-center shadow-lg">
          <svg class="w-7 h-7 text-white" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>
        </div>
        <p class="text-[17px] font-semibold">松开以上传至手机</p>
        <p id="sd-drop-target" class="text-[12px] px-3 py-1 rounded-full bg-white/15 tabular-nums truncate max-w-full">/sdcard/Download</p>
        <p class="text-[11.5px] text-[#30D158]">.apk 安装包将自动安装到手机</p>
      </div>
    `;
    document.getElementById('phone-viewport').appendChild(el);
    return el;
  }

  function showClosePromptSheet() {
    if (document.getElementById('sd-close-sheet')) return;
    const el = document.createElement('div');
    el.id = 'sd-close-sheet';
    el.className = 'absolute inset-0 z-[98] flex items-center justify-center p-6';
    el.style.cssText = 'background: rgba(0,0,0,0.42); backdrop-filter: blur(18px);';
    el.innerHTML = `
      <div class="w-[292px] rounded-[22px] overflow-hidden shadow-2xl" style="background: var(--menu-bg); color: var(--menu-text); backdrop-filter: blur(40px);">
        <div class="px-5 pt-5 pb-3.5 text-center">
          <p class="text-[16.5px] font-semibold">关闭 Scrcpy Desk</p>
          <p class="text-[12.5px] opacity-75 mt-1.5 leading-relaxed">最小化到托盘后，左键托盘图标即可随时一键打开实体投屏。</p>
          <label class="mt-3 inline-flex items-center gap-2 text-[12.5px] cursor-pointer">
            <input id="sd-close-rem" type="checkbox" class="accent-[#007AFF]">
            <span>记住我的选择</span>
          </label>
        </div>
        <div class="flex flex-col border-t" style="border-color: var(--menu-sep);">
          <button id="sd-close-tray" type="button" class="py-3 text-[15.5px] font-semibold text-[#0A84FF] border-b active:opacity-60" style="border-color: var(--menu-sep);">最小化到托盘</button>
          <button id="sd-close-quit" type="button" class="py-3 text-[15.5px] font-medium text-[#FF3B30] border-b active:opacity-60" style="border-color: var(--menu-sep);">直接退出</button>
          <button id="sd-close-cancel" type="button" class="py-3 text-[15.5px] opacity-80 active:opacity-50">取消</button>
        </div>
      </div>
    `;
    document.getElementById('phone-viewport').appendChild(el);
    const send = (action) => {
      const remember = Boolean(el.querySelector('#sd-close-rem').checked);
      el.remove();
      if (action !== 'cancel') {
        postIpc({ cmd: 'window_close_choice', action, remember });
      }
    };
    el.querySelector('#sd-close-tray').addEventListener('click', () => send('tray'));
    el.querySelector('#sd-close-quit').addEventListener('click', () => send('quit'));
    el.querySelector('#sd-close-cancel').addEventListener('click', () => send('cancel'));
  }

  // =========================================================================
  // 8. Sync Live State Into iOS 26 Shell (Status Bar, Wallpaper, Dynamic Island,
  //    Home Screen Widget & Real Android Apps, Notifications)
  // =========================================================================
  window.__sdApplyAppearance = function () {
    const isDark = SD.config.theme === 'Dark';
    document.body.classList.toggle('dark-mode', isDark);
    document.body.classList.toggle('reduce-transparency', Boolean(SD.config.reduce_transparency));
    const wp = SD.config.wallpaper || 'wp-aurora';
    const wl = document.getElementById('wallpaper-layer');
    if (wl && !wl.className.includes(wp)) wl.className = wp;
    const ncBg = document.getElementById('nc-backdrop');
    if (ncBg && !ncBg.className.includes(wp)) ncBg.className = `${wp} absolute inset-0 overflow-hidden`;
    if (typeof window.__sdSyncSimTheme === 'function') {
      window.__sdSyncSimTheme(isDark);
    }
  };

  function syncShellWidgets() {
    const dev = getSelectedDevice();
    const devName = getDeviceDisplayName(dev);
    const bat = dev && dev.battery_level != null ? dev.battery_level : 100;
    const chg = Boolean(dev && dev.is_charging);

    // Status bar & Control Center carrier + battery
    const c1 = document.getElementById('status-carrier');
    const c2 = document.getElementById('cc-carrier-text');
    if (c1) c1.textContent = devName;
    if (c2) c2.textContent = devName;

    if (typeof window.__sdSyncBattery === 'function') {
      window.__sdSyncBattery(bat, chg);
    }

    // Update Home Screen 2x2 Live Device Widget in place if mounted
    const wCard = document.getElementById('sd-home-device-widget');
    if (wCard) {
      const online = dev && dev.state === 'Online';
      const running = (SD.active_sessions || []).length > 0;
      const fps = running && SD.active_sessions[0].fps ? `${SD.active_sessions[0].fps} FPS` : '';
      const imgEl = wCard.querySelector('#sd-widget-preview-img');
      if (imgEl && online && SD.preview_gen > 0) {
        imgEl.src = previewUrl();
        imgEl.classList.remove('hidden');
      }
      const nameEl = wCard.querySelector('#sd-widget-dev-name');
      if (nameEl) nameEl.textContent = devName;
      const subEl = wCard.querySelector('#sd-widget-dev-sub');
      if (subEl) {
        subEl.textContent = running
          ? `投屏中 ${fps || 'Live'}`
          : online
          ? `${dev.connection === 'Wifi' ? 'Wi-Fi' : 'USB'}${dev.battery_level != null ? ` · ${dev.battery_level}%` : ''}`
          : '等待连接设备';
      }
      const dotEl = wCard.querySelector('#sd-widget-dot');
      if (dotEl) {
        dotEl.style.background = running ? '#30D158' : online ? '#38BDF8' : '#FF9F0A';
      }
      const phEl = wCard.querySelector('#sd-widget-placeholder');
      if (phEl) phEl.classList.toggle('hidden', Boolean(online && SD.preview_gen > 0));
    }

    // Update live preview image inside Mirror Console if open
    const mirImg = document.getElementById('mir-live-img');
    if (mirImg && SD.preview_gen > 0) {
      mirImg.src = previewUrl();
    }

    // Update real Android notifications inside Notification Center
    if (typeof window.__sdSyncRealNotifications === 'function') {
      window.__sdSyncRealNotifications(SD.notifications || []);
    }

    // Update Dynamic Island live mirroring & recording indicator
    if (typeof window.__sdSyncDynamicIsland === 'function') {
      window.__sdSyncDynamicIsland(SD.active_sessions || [], SD.recording_active);
    }

    // Sync Today View (负一屏) real multi-device batteries & pinned/recent apps
    if (typeof window.__sdSyncTodayView === 'function') {
      window.__sdSyncTodayView();
    }
  }

  // =========================================================================
  // 9. Frosted Liquid Glass Device Switcher Sheet (Item 38: Direct Switch on Home!)
  // =========================================================================
  window.__sdOpenDeviceSwitcher = function () {
    const existing = document.getElementById('sd-device-switcher-modal');
    if (existing) existing.remove();
    const vp = document.getElementById('phone-viewport') || document.body;
    const el = document.createElement('div');
    el.id = 'sd-device-switcher-modal';
    el.className = 'absolute inset-0 z-[95] flex items-end justify-center p-3 pb-6';
    el.style.cssText = 'background: rgba(0,0,0,0.44); backdrop-filter: blur(22px); -webkit-backdrop-filter: blur(22px);';

    const devs = SD.devices || [];
    const listHtml = devs.length
      ? devs
          .map((d) => {
            const active = d.serial === SD.selected_serial;
            const online = d.state === 'Online';
            const label = getDeviceDisplayName(d);
            const conn = d.connection === 'Wifi' ? 'Wi-Fi' : 'USB';
            const bat = d.battery_level != null ? ` · ${d.battery_level}%${d.is_charging ? ' ⚡' : ''}` : '';
            const stTxt = online ? '已连接' : d.state === 'Unauthorized' ? '待手机授权' : '离线';
            return `
              <button type="button" data-pick-dev="${escHtml(d.serial)}" class="w-full px-3.5 py-3 flex items-center justify-between gap-2 text-left active:bg-white/10">
                <div class="flex items-center gap-3 min-w-0">
                  <span class="w-8 h-8 rounded-full flex items-center justify-center shrink-0 text-[12px] font-bold" style="background:${online ? 'rgba(48,209,88,0.2)' : 'rgba(255,159,10,0.2)'}; color:${online ? '#30D158' : '#FF9F0A'};">${conn === 'Wi-Fi' ? 'W' : 'U'}</span>
                  <div class="min-w-0">
                    <p class="text-[14.5px] font-semibold text-white truncate">${escHtml(label)}</p>
                    <p class="text-[11.5px] text-white/65 truncate">${conn}${bat} · ${stTxt}</p>
                  </div>
                </div>
                ${active ? '<span class="px-2 py-0.5 rounded-full text-[11px] font-semibold bg-[#30D158] text-white shrink-0">当前</span>' : '<span class="text-[12px] text-[#0A84FF] font-medium shrink-0">切换</span>'}
              </button>`;
          })
          .join('')
      : `<div class="px-4 py-6 text-center text-[13px] text-white/70">未检测到已连接设备，请插上 USB 线或点击下方无线配对。</div>`;

    el.innerHTML = `
      <div class="w-full max-w-[360px] rounded-[26px] overflow-hidden shadow-2xl border border-white/20" style="background: rgba(24,26,36,0.88); backdrop-filter: blur(36px); -webkit-backdrop-filter: blur(36px);">
        <div class="px-4 py-3.5 flex items-center justify-between border-b border-white/10">
          <span class="text-[15.5px] font-semibold text-white">切换与连接设备 (${devs.filter((d) => d.state === 'Online').length} 在线)</span>
          <button id="sd-ds-refresh" type="button" class="text-[12.5px] text-[#0A84FF] font-medium px-2 py-1">刷新</button>
        </div>
        <div class="divide-y divide-white/10 max-h-[260px] overflow-y-auto no-scrollbar">${listHtml}</div>
        <div class="p-3 grid grid-cols-2 gap-2 border-t border-white/10">
          <button id="sd-ds-wireless" type="button" class="py-2.5 rounded-[14px] bg-[#0A84FF] text-white text-[13.5px] font-semibold active:opacity-80">+ 无线配对</button>
          <button id="sd-ds-close" type="button" class="py-2.5 rounded-[14px] bg-white/15 text-white text-[13.5px] font-medium active:opacity-80">关闭</button>
        </div>
      </div>`;
    vp.appendChild(el);

    el.addEventListener('click', (e) => {
      if (e.target === el) el.remove();
    });
    el.querySelector('#sd-ds-close').addEventListener('click', () => el.remove());
    el.querySelector('#sd-ds-refresh').addEventListener('click', () => {
      postIpc({ cmd: 'refresh_devices' });
      el.remove();
    });
    el.querySelector('#sd-ds-wireless').addEventListener('click', () => {
      el.remove();
      if (typeof window.__sdOpenApp === 'function') window.__sdOpenApp('wireless');
    });
    el.querySelectorAll('[data-pick-dev]').forEach((btn) =>
      btn.addEventListener('click', () => {
        postIpc({ cmd: 'select_device', serial: btn.dataset.pickDev });
        el.remove();
      })
    );
  };

  // =========================================================================
  // 10. Today View (负一屏) Real Multi-Device Batteries & Pinned/Recent Apps (Item 14 & 42)
  // =========================================================================
  window.__sdSyncTodayView = function () {
    const batCard = document.getElementById('today-battery-card');
    if (batCard) {
      const devs = SD.devices || [];
      const dev = getSelectedDevice();
      const pct = dev && dev.battery_level != null ? dev.battery_level : 100;
      const pctEl = document.getElementById('today-bat-pct');
      const ringEl = document.getElementById('today-bat-ring');
      const subEl = document.getElementById('today-bat-sub');
      if (pctEl) pctEl.textContent = dev ? `${pct}%` : '--';
      if (ringEl) {
        const dash = 144.5;
        ringEl.setAttribute('stroke-dashoffset', String(Math.round(dash * (1 - pct / 100))));
        ringEl.setAttribute('stroke', dev && dev.is_charging ? '#30D158' : pct <= 20 ? '#FFCC00' : '#38BDF8');
      }
      if (subEl) {
        subEl.textContent = devs.length > 0 ? `${getDeviceDisplayName(dev)} · 轻点切设备` : '轻点连接设备';
      }
    }

    const siriGrid = document.getElementById('today-siri-grid');
    if (siriGrid) {
      const pinned = (SD.config && SD.config.pinned_tray_apps) || [];
      const recent = (SD.config && SD.config.recent_apps) || [];
      const combined = [];
      const seen = new Set();
      [...pinned, ...recent].forEach((a) => {
        if (a && a.package && !seen.has(a.package)) {
          seen.add(a.package);
          combined.push(a);
        }
      });
      if (combined.length > 0) {
        siriGrid.innerHTML = combined
          .slice(0, 4)
          .map((a) => {
            const hasIc = SD.cached_icons && SD.cached_icons.has(a.package);
            const ch = (a.name && a.name[0] ? a.name[0] : 'A').toUpperCase();
            return `
              <button type="button" data-today-app-pkg="${escHtml(a.package)}" data-today-app-name="${escHtml(a.name)}" class="flex flex-col items-center gap-1 active:scale-90 transition-transform">
                <span class="ios-squircle w-[52px] h-[52px] flex items-center justify-center relative overflow-hidden" style="background: linear-gradient(160deg, #0A84FF, #0055D4);">
                  <img data-android-icon="${escHtml(a.package)}" src="${hasIc ? iconUrlForPkg(a.package) : ''}" class="${hasIc ? '' : 'hidden'} w-full h-full object-cover" alt="">
                  <span class="${hasIc ? 'hidden' : ''} text-white font-semibold text-[18px]">${escHtml(ch)}</span>
                </span>
                <span class="text-[10.5px] text-white/90 max-w-[60px] truncate">${escHtml(a.name)}</span>
              </button>`;
          })
          .join('');
        siriGrid.querySelectorAll('[data-today-app-pkg]').forEach((b) =>
          b.addEventListener('click', (e) => {
            e.stopPropagation();
            const mode = SD.config && SD.config.launch_mode === 'Physical' ? 'Physical' : 'VirtualDisplay';
            postIpc({ cmd: 'start_session', mode, package: b.dataset.todayAppPkg, app_name: b.dataset.todayAppName });
          })
        );
      }
    }
  };

  // =========================================================================
  // 11. Throttled Control Center Real Phone Brightness & Volume Sliders (Item 22)
  // =========================================================================
  let brTimer = null;
  let volTimer = null;
  window.__sdThrottleBrightness = function (pct) {
    if (brTimer) clearTimeout(brTimer);
    brTimer = setTimeout(() => postIpc({ cmd: 'set_brightness', percent: pct }), 110);
  };
  window.__sdThrottleVolume = function (pct) {
    if (volTimer) clearTimeout(volTimer);
    volTimer = setTimeout(() => postIpc({ cmd: 'set_volume', percent: pct }), 110);
  };

  // Receive pushes from Rust WebView host (Item 37: non-blocking reconnect notice, never force-closing open apps!)
  let prevHadOnline = false;
  window.__scrcpyReceive = function (msg) {
    if (!msg || !msg.type) return;
    if (msg.type === 'full_state' && msg.state) {
      const st = msg.state;
      SD.connected = true;
      SD.config = st.config || SD.config;
      SD.devices = st.devices || [];
      SD.selected_serial = st.selected_serial || null;
      SD.active_sessions = st.active_sessions || [];
      SD.recording_active = Boolean(st.recording_active);
      SD.recording_file = st.recording_file || null;
      SD.detected_cameras = st.detected_cameras || [];
      SD.device_apps = st.device_apps || [];
      SD.apps_loading = Boolean(st.apps_loading);
      SD.cached_icons = new Set(st.cached_icons || []);
      SD.preview_gen = st.preview_gen || 0;
      SD.notifications = st.notifications || [];
      SD.fm = st.fm || SD.fm;
      SD.transfer = st.transfer || null;
      SD.mdns_services = st.mdns_services || [];
      SD.qr = st.qr || SD.qr;
      SD.runtime = st.runtime || SD.runtime;

      const hasOnlineNow = SD.devices.some((d) => d.state === 'Online');
      if (prevHadOnline && !hasOnlineNow && typeof showDynamicIslandAlert === 'function') {
        showDynamicIslandAlert('设备连接中断', '正在等待重新连接，当前页面已保留', '#FF9F0A');
      }
      prevHadOnline = hasOnlineNow;

      window.__sdApplyAppearance();
      if (typeof window.__sdSyncAndroidAppsToHome === 'function') {
        window.__sdSyncAndroidAppsToHome();
      }
      syncShellWidgets();
      if (typeof SD.activeAppRerender === 'function') {
        SD.activeAppRerender();
      }
    } else if (msg.type === 'preview_ready') {
      SD.preview_gen = msg.preview_gen || SD.preview_gen + 1;
      syncShellWidgets();
    } else if (msg.type === 'icon_ready' && msg.package) {
      SD.cached_icons.add(msg.package);
      document.querySelectorAll(`[data-android-icon="${CSS.escape(msg.package)}"]`).forEach((img) => {
        img.src = iconUrlForPkg(msg.package);
        img.classList.remove('hidden');
        if (img.nextElementSibling) img.nextElementSibling.classList.add('opacity-0');
      });
      if (typeof SD.activeAppRerender === 'function') {
        SD.activeAppRerender();
      }
    } else if (msg.type === 'toast' && msg.toast) {
      if (typeof showDynamicIslandAlert === 'function') {
        showDynamicIslandAlert(msg.toast.title, msg.toast.status, msg.toast.color || '#0A84FF');
      }
    } else if (msg.type === 'show_close_prompt') {
      showClosePromptSheet();
    } else if (msg.type === 'drop_hover') {
      const ov = ensureDropOverlay();
      const tgt = ov.querySelector('#sd-drop-target');
      if (tgt) tgt.textContent = SD.fm.current_dir || SD.config.push_target_dir || '/sdcard/Download';
      ov.classList.toggle('hidden', !msg.active);
    }
  };

  // Global Delegated Handlers:
  // 1) Physical Titanium iPhone Shell & Bezel Window Dragging (grab bezel edges, top grip bar, outer stage, or Alt+drag anywhere!)
  // 2) Global mouse-leaves-window pointer safety net so Today View / Pager / CC / NC NEVER get stuck!
  // 3) Device Switcher click from 2x2 Widget badge & Today View battery card
  // 4) Mouse Side Back Button (button === 3)
  document.addEventListener('mousedown', (e) => {
    if (e.button !== 0) return;
    if (e.target.closest('.hw-btn, #sd-win-controls, button, a, input, textarea, select')) return;
    const inViewport = Boolean(e.target.closest('#phone-viewport'));
    const onTopGrip = Boolean(e.target.closest('#sd-bezel-drag-top'));
    if (onTopGrip || !inViewport || e.altKey) {
      e.preventDefault();
      postIpc({ cmd: 'drag_window' });
    }
  });

  // Track active mouse pointer so leaving/blurring the WebView2 window cleanly finalizes any gesture
  let sdMouseDown = false;
  let sdLastX = 0;
  let sdLastY = 0;
  let sdLastPid = 1;
  window.addEventListener('pointerdown', (e) => {
    if (e.pointerType === 'mouse') {
      sdMouseDown = true;
      sdLastX = e.clientX;
      sdLastY = e.clientY;
      sdLastPid = e.pointerId;
    }
  }, true);
  window.addEventListener('pointermove', (e) => {
    if (e.pointerType === 'mouse') {
      sdLastX = e.clientX;
      sdLastY = e.clientY;
      if (sdMouseDown && e.buttons === 0) {
        sdMouseDown = false;
        window.dispatchEvent(new PointerEvent('pointerup', {
          bubbles: true,
          cancelable: true,
          clientX: e.clientX,
          clientY: e.clientY,
          pointerId: sdLastPid,
          pointerType: 'mouse',
        }));
      }
    }
  }, true);
  window.addEventListener('pointerup', () => { sdMouseDown = false; }, true);
  window.addEventListener('pointercancel', () => { sdMouseDown = false; }, true);
  window.addEventListener('blur', () => {
    if (!sdMouseDown) return;
    sdMouseDown = false;
    window.dispatchEvent(new PointerEvent('pointerup', {
      bubbles: true,
      cancelable: true,
      clientX: sdLastX,
      clientY: sdLastY,
      pointerId: sdLastPid,
      pointerType: 'mouse',
    }));
  });

  document.addEventListener('click', (e) => {
    const swBtn = e.target.closest('[data-sd-switch-dev]');
    if (swBtn) {
      if (document.body.classList.contains('is-home-editing')) return;
      e.stopPropagation();
      e.preventDefault();
      window.__sdOpenDeviceSwitcher();
      return;
    }
    const batCard = e.target.closest('#today-battery-card');
    if (batCard) {
      e.stopPropagation();
      window.__sdOpenDeviceSwitcher();
      return;
    }
  }, true);

  window.addEventListener('mouseup', (e) => {
    if (e.button === 3) {
      e.preventDefault();
      const backBtn = document.getElementById('sd-set-back');
      if (backBtn) backBtn.click();
      else if (window.__sdCloseActiveApp) window.__sdCloseActiveApp();
    }
  });

  // Global Desktop Keyboard Shortcuts (Escape to go back + Files App Ctrl+F/Ctrl+A/Delete/F2/Backspace)
  window.addEventListener('keydown', (e) => {
    const activeApp = window.__sdGetActiveAppId ? window.__sdGetActiveAppId() : null;
    if (e.key === 'Escape') {
      const dm = document.getElementById('sd-device-switcher-modal');
      if (dm) { dm.remove(); return; }
      const backBtn = document.getElementById('sd-set-back');
      if (backBtn) { backBtn.click(); return; }
      if (activeApp && window.__sdCloseActiveApp) { window.__sdCloseActiveApp(); return; }
    }
    if (activeApp === 'files') {
      const inInput =
        document.activeElement &&
        (document.activeElement.tagName === 'INPUT' || document.activeElement.tagName === 'TEXTAREA');
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        const s = document.getElementById('fm-search-in');
        if (s) s.focus();
      } else if (!inInput && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
        e.preventDefault();
        (SD.fm.entries || []).forEach((it) => SD.fmSelected.add(it.full_path));
        if (SD.activeAppRerender) SD.activeAppRerender();
      } else if (!inInput && e.key === 'Backspace') {
        const up = document.getElementById('fm-up-btn');
        if (up && !up.disabled) up.click();
      } else if (!inInput && e.key === 'F2' && SD.fmSelected.size === 1) {
        const b = document.getElementById('fm-batch-ren');
        if (b) b.click();
      } else if (!inInput && e.key === 'Delete' && SD.fmSelected.size > 0) {
        const b = document.getElementById('fm-batch-del');
        if (b) b.click();
      }
    }
  });

  // Boot handshake with Rust backend once DOM is ready
  window.addEventListener('DOMContentLoaded', () => {
    setTimeout(() => postIpc({ cmd: 'init' }), 60);
  });
})();
