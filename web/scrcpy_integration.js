/* ============================================================================
 * Scrcpy Desk v0.3.4 — iOS 26 Liquid Glass Native Bridge & Apps Integration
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
      clear_icons: false,
      window_always_on_top: false,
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
    requested_icons: new Set(),
    last_preview_url: '',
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
      version: 'v0.3.4',
      scrcpy_version: '5.0.1',
      adb_version: '内置 ADB',
      monitor_max_fps: 120,
      config_dir: '',
      is_portable: false,
    },
    // Local File Manager desktop selection state
    fmSelected: new Set(),
    fmVisiblePaths: [],
    fmAnchor: null,
    fmFocused: null,
    fmSearch: '',
    fmSortBy: 'name',
    fmSortDesc: false,
    fmTab: 'browse',
    fmNewFolderOpen: false,
    fmRenaming: null,
    fmPathJumpOpen: false,
    fmTypeFilter: 'all',
    vdFilter: 'user',
    vdShowAll: false,
    iconRetryMap: new Map(),
    ipcCooldownMap: new Map(),
    lastShellSig: '',
    lastTodaySiriSig: '',
    lastToastSig: '',
    lastToastAt: 0,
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

  function postIpcDebounced(key, payload, cooldownMs = 450) {
    const now = Date.now();
    const prev = SD.ipcCooldownMap.get(key) || 0;
    if (now - prev < cooldownMs) return false;
    SD.ipcCooldownMap.set(key, now);
    postIpc(payload);
    return true;
  }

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

  function t(zh, en) {
    return SD.config && SD.config.language === 'En' ? en : zh;
  }
  window.__sdT = t;

  window.__sdRequestIcon = function (pkg) {
    if (!pkg || SD.cached_icons.has(pkg)) return;
    const now = Date.now();
    const lastTry = SD.iconRetryMap.get(pkg) || 0;
    if (SD.requested_icons.has(pkg) && now - lastTry < 30000) return;
    SD.requested_icons.add(pkg);
    SD.iconRetryMap.set(pkg, now);
    postIpc({ cmd: 'request_app_icon', package: pkg });
  };

  function copyTextSafe(text) {
    const str = String(text || '');
    if (!str) return;
    if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
      navigator.clipboard.writeText(str).catch(() => {
        try {
          const ta = document.createElement('textarea');
          ta.value = str;
          ta.style.cssText = 'position:fixed;opacity:0;pointer-events:none;';
          document.body.appendChild(ta);
          ta.select();
          document.execCommand('copy');
          ta.remove();
        } catch (_) {}
      });
      return;
    }
    try {
      const ta = document.createElement('textarea');
      ta.value = str;
      ta.style.cssText = 'position:fixed;opacity:0;pointer-events:none;';
      document.body.appendChild(ta);
      ta.select();
      document.execCommand('copy');
      ta.remove();
    } catch (_) {}
  }
  window.__sdCopyText = copyTextSafe;

  let previewLoadSeq = 0;
  function loadBufferedPreview(imgEl, url) {
    if (!imgEl || !url || imgEl.dataset.loadedUrl === url) return;
    const seq = ++previewLoadSeq;
    imgEl.dataset.pendingSeq = String(seq);
    const pre = new Image();
    pre.onload = () => {
      if (String(seq) !== imgEl.dataset.pendingSeq) return;
      imgEl.src = url;
      imgEl.dataset.loadedUrl = url;
      imgEl.classList.remove('hidden');
    };
    pre.src = url;
  }

  function safeRerenderActiveApp() {
    if (typeof SD.activeAppRerender !== 'function') return;
    const active = document.activeElement;
    if (active && (active.tagName === 'INPUT' || active.tagName === 'TEXTAREA')) {
      return;
    }
    const scroller = document.querySelector('#app-content .overflow-y-auto');
    const prevScroll = scroller ? scroller.scrollTop : 0;
    SD.activeAppRerender();
    const nextScroller = document.querySelector('#app-content .overflow-y-auto');
    if (nextScroller && prevScroll > 0) nextScroller.scrollTop = prevScroll;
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
      <button id="set-sub-back" type="button" class="ios26-nav-pill">
        <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.7" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 18 9 12 15 6"/></svg>
        <span>${escHtml(backLabel)}</span>
      </button>
      <span class="text-[16.5px] font-semibold truncate px-2">${escHtml(title)}</span>
      ${rightHtml}
    </div>
  `;

  const segPills = (name, options, current) => `
    <div class="ios26-seg-track">
      ${options
        .map(([val, lbl]) => {
          const active = String(val) === String(current);
          return `<button type="button" data-seg-name="${name}" data-seg-val="${escHtml(val)}" class="ios26-seg-btn ${active ? 'is-active' : ''}">${escHtml(lbl)}</button>`;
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
                <button id="set-dev-reboot" type="button" class="w-full px-4 py-3 flex items-center justify-between text-left active:bg-black/5">
                  <span class="text-[15px] text-[#FF9500]">重启手机设备</span>
                  <span class="text-[13px] text-[#FF9500]">执行</span>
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
        const aliasIn = document.getElementById('set-dev-alias');
        if (aliasIn && dev) {
          aliasIn.addEventListener('keydown', (e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              postIpc({ cmd: 'rename_device', serial: dev.serial, alias: aliasIn.value });
            }
          });
        }
        const rb = document.getElementById('set-dev-reboot');
        if (rb) rb.addEventListener('click', () => {
          if (typeof showIOSAlert === 'function') {
            showIOSAlert({
              title: '重启手机设备？',
              message: '将通过 ADB 重启当前连接的 Android 设备，投屏会暂时断开。',
              actions: [
                { label: '确认重启', style: 'destructive', onClick: () => postIpc({ cmd: 'reboot_device' }) },
                { label: '取消', style: 'cancel' },
              ],
            });
          } else {
            postIpc({ cmd: 'reboot_device' });
          }
        });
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

            <div class="flex items-center justify-between px-3 mb-2">
              <p class="text-[12px] uppercase" style="color: var(--app-subtext);">自定义画幅与密度</p>
              <button id="vd-swap-wh" type="button" class="text-[12px] font-medium text-[#0A84FF] active:opacity-60">⇄ 互换横竖屏</button>
            </div>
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
        const swapBtn = document.getElementById('vd-swap-wh');
        if (swapBtn) swapBtn.addEventListener('click', () => {
          saveConfig((c) => {
            const tmp = c.virtual_display.default_width;
            c.virtual_display.default_width = c.virtual_display.default_height;
            c.virtual_display.default_height = tmp;
          });
          render('vd', 'none');
        });
        const bindNum = (id, key, lo, hi) => {
          const el = document.getElementById(id);
          if (el)
            el.addEventListener('change', () => {
              const v = Math.max(lo, Math.min(hi, parseInt(el.value, 10) || lo));
              el.value = String(v);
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

            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">一键场景画质预设</p>
            <div class="rounded-[14px] p-2.5 mb-5 grid grid-cols-2 gap-2" style="background: var(--app-card);">
              <button type="button" data-vid-scene="ultra" class="p-2.5 rounded-[10px] text-left active:scale-95 transition-transform" style="background: rgba(118,118,128,0.12);">
                <p class="text-[13px] font-semibold">⚡ 超低延迟</p>
                <p class="text-[10.5px] opacity-70">原生 · 24M · 关缓冲</p>
              </button>
              <button type="button" data-vid-scene="balanced" class="p-2.5 rounded-[10px] text-left active:scale-95 transition-transform" style="background: rgba(118,118,128,0.12);">
                <p class="text-[13px] font-semibold">✨ 高清均衡</p>
                <p class="text-[10.5px] opacity-70">1080p · 16M · 60fps</p>
              </button>
              <button type="button" data-vid-scene="weaknet" class="p-2.5 rounded-[10px] text-left active:scale-95 transition-transform" style="background: rgba(118,118,128,0.12);">
                <p class="text-[13px] font-semibold">📶 弱网防卡顿</p>
                <p class="text-[10.5px] opacity-70">1600 · 8M · 400ms 缓冲</p>
              </button>
              <button type="button" data-vid-scene="lite" class="p-2.5 rounded-[10px] text-left active:scale-95 transition-transform" style="background: rgba(118,118,128,0.12);">
                <p class="text-[13px] font-semibold">🍃 省流 720P</p>
                <p class="text-[10.5px] opacity-70">720p · 4M · 30fps</p>
              </button>
            </div>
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
        appContent.querySelectorAll('[data-vid-scene]').forEach((b) =>
          b.addEventListener('click', () => {
            const sc = b.dataset.vidScene;
            saveConfig((c) => {
              if (sc === 'ultra') { c.mirror.max_size = 0; c.mirror.video_bit_rate_mbps = 24; c.mirror.max_fps = 0; c.mirror.network_buffer_enabled = false; }
              else if (sc === 'balanced') { c.mirror.max_size = 1920; c.mirror.video_bit_rate_mbps = 16; c.mirror.max_fps = 60; c.mirror.network_buffer_enabled = false; }
              else if (sc === 'weaknet') { c.mirror.max_size = 1600; c.mirror.video_bit_rate_mbps = 8; c.mirror.max_fps = 60; c.mirror.network_buffer_enabled = true; c.mirror.network_buffer_ms = 400; }
              else if (sc === 'lite') { c.mirror.max_size = 1280; c.mirror.video_bit_rate_mbps = 4; c.mirror.max_fps = 30; c.mirror.network_buffer_enabled = false; }
            });
            if (typeof showDynamicIslandAlert === 'function') showDynamicIslandAlert('画质预设已应用', '下次启动投屏自动生效', '#30D158');
            render('video', 'none');
          })
        );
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
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15.5px]">透明液态玻璃图标 (Clear Glass)</span>${makeSwitch('set-clear-icons', Boolean(cfg.clear_icons))}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15.5px]">降低透明度</span>${makeSwitch('set-rt-toggle', isRed)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15.5px]">主窗口置顶 (Always on Top)</span>${makeSwitch('set-aot-toggle', Boolean(cfg.window_always_on_top))}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15.5px]">主屏实时画面预览</span>${makeSwitch('set-live-prev', cfg.live_preview_enabled)}</div>
              <div class="px-4 py-2.5 flex items-center justify-between"><span class="text-[15.5px]">手机通知同步到电脑</span>${makeSwitch('set-notif-sync', cfg.notifications_enabled)}</div>
            </div>
            <p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">桌面外壳缩放 (${Math.round((window.__sdZoomFactor || 1) * 100)}%)</p>
            <div class="rounded-[20px] px-4 py-3 flex items-center gap-3" style="background: var(--app-card);">
              <input id="set-zoom-range" type="range" min="75" max="115" step="5" value="${Math.round((window.__sdZoomFactor || 1) * 100)}" class="flex-1 accent-[#0A84FF]">
              <button id="set-zoom-reset" type="button" class="px-2.5 py-1 rounded-full text-[12px] font-semibold text-[#0A84FF]" style="background: rgba(10,132,255,0.12);">100%</button>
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
        document.getElementById('set-clear-icons').addEventListener('change', (e) => {
          saveConfig((c) => { c.clear_icons = e.target.checked; });
          window.__sdApplyAppearance();
        });
        document.getElementById('set-rt-toggle').addEventListener('change', (e) => {
          saveConfig((c) => { c.reduce_transparency = e.target.checked; });
          window.__sdApplyAppearance();
        });
        document.getElementById('set-aot-toggle').addEventListener('change', (e) => {
          saveConfig((c) => { c.window_always_on_top = e.target.checked; });
        });
        document.getElementById('set-zoom-range').addEventListener('input', (e) => {
          if (window.__sdSetZoom) window.__sdSetZoom(Number(e.target.value) / 100);
          const lbl = e.target.parentElement && e.target.parentElement.previousElementSibling;
          if (lbl) lbl.textContent = `桌面外壳缩放 (${e.target.value}%)`;
        });
        document.getElementById('set-zoom-reset').addEventListener('click', () => {
          if (window.__sdSetZoom) window.__sdSetZoom(1);
          render('display', 'none');
        });
        document.getElementById('set-live-prev').addEventListener('change', (e) =>
          saveConfig((c) => { c.live_preview_enabled = e.target.checked; })
        );
        document.getElementById('set-notif-sync').addEventListener('change', (e) =>
          saveConfig((c) => { c.notifications_enabled = e.target.checked; })
        );
        return;
      }

      // --- SUBPAGE: 墙纸 (1:1 ios_26_liquid_glass_1_1_simulator Wallpapers + SVG Aurora Ribbons) ---
      if (subpage === 'wallpaper') {
        const curWp = cfg.wallpaper || 'wp-aurora';
        appContent.innerHTML = `
          <div class="${animCls} flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar">
            ${subHeader('设置', '墙纸')}
            <div class="rounded-[20px] p-4 grid grid-cols-2 gap-3.5" style="background: var(--app-card);">
              ${[
                ['wp-aurora', '液态极光', 'rgba(90,200,250,0.42)', 'rgba(175,82,222,0.34)'],
                ['wp-ocean', '蔚蓝海浪', 'rgba(56,189,248,0.44)', 'rgba(14,165,233,0.32)'],
                ['wp-sunset', '暮色紫霞', 'rgba(255,107,107,0.42)', 'rgba(192,132,252,0.34)'],
                ['wp-night', '深邃暗夜', 'rgba(99,102,241,0.36)', 'rgba(14,116,144,0.28)'],
              ]
                .map(([cls, label, r1, r2]) => {
                  const sel = curWp === cls;
                  return `
                  <button type="button" data-set-wp="${cls}" class="flex flex-col items-center gap-2 active:scale-95 transition-transform">
                    <span class="${cls} relative overflow-hidden w-full h-[168px] rounded-[18px] shadow flex items-end justify-end p-2 ${
                    sel ? 'ring-2 ring-[#0A84FF] ring-offset-2 ring-offset-transparent' : ''
                  }">
                      <svg class="absolute inset-0 w-full h-full opacity-80 pointer-events-none" viewBox="0 0 200 320" preserveAspectRatio="none" aria-hidden="true">
                        <path d="M -20,85 C 55,40 120,130 220,75 L 220,175 C 125,220 55,140 -20,185 Z" fill="${r1}"/>
                        <path d="M -15,205 C 55,160 130,245 220,195 L 220,285 C 135,310 65,245 -15,290 Z" fill="${r2}"/>
                      </svg>
                      ${sel ? '<span class="relative z-10 w-6 h-6 rounded-full bg-[#0A84FF] text-white text-[13px] font-bold flex items-center justify-center shadow">✓</span>' : ''}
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
              <button id="wp-clear-recent" type="button" class="w-full px-4 py-3 text-left text-[14.5px] text-[#FF9500] active:bg-black/5">清空最近使用应用记录 (${(cfg.recent_apps || []).length})</button>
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
        const clrRecBtn = document.getElementById('wp-clear-recent');
        if (clrRecBtn) clrRecBtn.addEventListener('click', () => postIpc({ cmd: 'clear_recent_apps' }));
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
                <div class="flex items-center gap-2 shrink-0">
                  ${cfg.custom_scrcpy_path ? '<button id="p-clr-scrcpy" type="button" class="text-[12px] text-[#FF3B30]">重置</button>' : ''}
                  <button id="p-pick-scrcpy" type="button" class="text-[13.5px] font-medium text-[#0A84FF]">选择</button>
                </div>
              </div>
              <div class="px-4 py-2.5 flex items-center justify-between gap-2">
                <div class="min-w-0">
                  <p class="text-[14.5px]">自定义 adb.exe</p>
                  <p class="text-[11.5px] truncate" style="color: var(--app-subtext);">${escHtml(cfg.custom_adb_path || '内置 adb')}</p>
                </div>
                <div class="flex items-center gap-2 shrink-0">
                  ${cfg.custom_adb_path ? '<button id="p-clr-adb" type="button" class="text-[12px] text-[#FF3B30]">重置</button>' : ''}
                  <button id="p-pick-adb" type="button" class="text-[13.5px] font-medium text-[#0A84FF]">选择</button>
                </div>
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
        const cs = document.getElementById('p-clr-scrcpy');
        if (cs) cs.addEventListener('click', () => { saveConfig((c) => { c.custom_scrcpy_path = ''; }); render('paths', 'none'); });
        const ca = document.getElementById('p-clr-adb');
        if (ca) ca.addEventListener('click', () => { saveConfig((c) => { c.custom_adb_path = ''; }); render('paths', 'none'); });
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
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-4" style="background: var(--app-card);">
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
            <div class="ios-list-card rounded-[14px] overflow-hidden mb-4" style="background: var(--app-card);">
              <button id="about-shortcuts-btn" type="button" class="w-full px-4 py-3 text-left text-[15px] text-[#0A84FF] active:bg-black/5">查看桌面快捷键速查 (Ctrl+/)</button>
              <button id="about-copy-diag" type="button" class="w-full px-4 py-3 text-left text-[15px] text-[#34C759] active:bg-black/5">复制完整诊断报告</button>
              <button id="about-clr-hist" type="button" class="w-full px-4 py-3 text-left text-[15px] text-[#FF9500] active:bg-black/5">清空搜索历史记录</button>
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
        const scBtn = document.getElementById('about-shortcuts-btn');
        if (scBtn) scBtn.addEventListener('click', () => window.__sdOpenShortcutsModal && window.__sdOpenShortcutsModal());
        const diagBtn = document.getElementById('about-copy-diag');
        if (diagBtn) diagBtn.addEventListener('click', () => {
          const info = [
            `Scrcpy Desk ${SD.runtime.version} (iOS 26 Liquid Glass)`,
            `scrcpy=${SD.runtime.scrcpy_version} | adb=${SD.runtime.adb_version} | monitor=${SD.runtime.monitor_max_fps}Hz`,
            `always_on_top=${Boolean(cfg.window_always_on_top)} | zoom=${Math.round((window.__sdZoomFactor || 1) * 100)}% | theme=${cfg.theme}`,
            `device=${dev ? `${devName} (${dev.serial}, ${dev.connection}, Android ${dev.android_version || '?'}, ${dev.resolution || '?'})` : 'none'}`,
            `sessions=${(SD.active_sessions || []).length} | cameras=${(SD.detected_cameras || []).length}`,
          ].join('\n');
          copyTextSafe(info);
          if (typeof window.showDynamicIslandAlert === 'function') window.showDynamicIslandAlert('诊断报告已复制', SD.runtime.version, '#30D158');
        });
        const clrH = document.getElementById('about-clr-hist');
        if (clrH) clrH.addEventListener('click', () => postIpc({ cmd: 'clear_search_history' }));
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
          <h1 class="text-[32px] font-bold tracking-tight mb-2.5 px-1">${t('设置', 'Settings')}</h1>
          <div class="ios-search-box px-3 mb-4 flex items-center gap-2 shrink-0">
            <svg class="w-4 h-4 opacity-50 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
            <input id="set-search-in" type="text" value="${escHtml(SD.settingsSearchQ)}" placeholder="${t('搜索设置项（弱网 / 虚拟屏 / 码率 / 墙纸…）', 'Search settings (buffer / VD / bitrate…)')}" class="flex-1 bg-transparent text-[14.5px] focus:outline-none">
            <button id="set-search-clr" type="button" class="${SD.settingsSearchQ ? '' : 'hidden'} text-[12px] opacity-60 px-1">✕</button>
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
      const sClr = document.getElementById('set-search-clr');
      const applyFilter = (val) => {
        const q = val.trim().toLowerCase();
        SD.settingsSearchQ = val;
        if (sClr) sClr.classList.toggle('hidden', !val);
        appContent.querySelectorAll('.ios-list-card').forEach((card) => {
          let visibleCount = 0;
          [...card.children].forEach((row) => {
            const hay = ((row.textContent || '') + ' ' + (row.dataset.searchKw || '')).toLowerCase();
            const show = !q || hay.includes(q);
            row.style.display = show ? '' : 'none';
            if (show) visibleCount++;
          });
          card.style.display = visibleCount > 0 ? '' : 'none';
        });
      };
      if (sIn) {
        if (SD.settingsSearchQ) applyFilter(SD.settingsSearchQ);
        sIn.addEventListener('input', (e) => applyFilter(e.target.value));
      }
      if (sClr) {
        sClr.addEventListener('click', () => {
          SD.settingsSearchQ = '';
          if (sIn) { sIn.value = ''; sIn.focus(); }
          applyFilter('');
        });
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
      const tf = SD.fmTypeFilter || 'all';
      const list = (SD.fm.entries || []).filter((e) => {
        if (!showHidden && e.name.startsWith('.')) return false;
        if (q && !e.name.toLowerCase().includes(q)) return false;
        if (tf === 'dir') return Boolean(e.is_dir);
        if (tf === 'img') return !e.is_dir && /\.(png|jpe?g|webp|gif|heic)$/i.test(e.name);
        if (tf === 'vid') return !e.is_dir && /\.(mp4|mkv|mov|avi|webm)$/i.test(e.name);
        if (tf === 'apk') return !e.is_dir && /\.apk$/i.test(e.name);
        return true;
      });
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
      if (/\.(mp4|mkv|mov|avi|webm)$/.test(lower)) {
        return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(255,59,48,0.14); color: #FF3B30;">VID</span>`;
      }
      if (lower.endsWith('.pdf')) {
        return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(255,69,58,0.16); color: #D70015;">PDF</span>`;
      }
      if (/\.(json|xml|yaml|yml|toml|ini)$/.test(lower)) {
        return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(48,176,199,0.16); color: #0071A4;">CFG</span>`;
      }
      if (/\.(txt|log|md|csv)$/.test(lower)) {
        return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(142,142,147,0.18); color: #636366;">TXT</span>`;
      }
      if (/\.(mp3|flac|wav|m4a|aac|ogg)$/.test(lower)) {
        return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(255,45,85,0.14); color: #FF2D55;">AUD</span>`;
      }
      if (/\.(docx?|xlsx?|pptx?|rtf)$/.test(lower)) {
        return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(255,149,0,0.16); color: #FF9500;">DOC</span>`;
      }
      if (/\.(zip|rar|7z|tar|gz)$/.test(lower)) {
        return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(94,92,230,0.16); color: #5E5CE6;">ZIP</span>`;
      }
      return `<span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0 text-[10px] font-bold" style="background: rgba(142,142,147,0.16); color: var(--app-subtext);">FILE</span>`;
    };

    const render = () => {
      const dev = getSelectedDevice();
      const online = dev && dev.state === 'Online';
      const entries = getSortedEntries();
      SD.fmVisiblePaths = entries.map((e) => e.full_path);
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
            ${
              atRoot
                ? '<h1 class="text-[30px] font-bold tracking-tight">浏览</h1>'
                : `<div class="flex items-center gap-2 min-w-0">
                    <button id="app-sub-back" type="button" class="ios26-nav-pill shrink-0">
                      <svg class="w-3.5 h-3.5 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.7" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 18 9 12 15 6"/></svg>
                      <span>返回</span>
                    </button>
                    <h1 class="text-[20px] font-bold tracking-tight truncate">${escHtml((crumbs[crumbs.length - 1] && crumbs[crumbs.length - 1].label) || '目录')}</h1>
                  </div>`
            }
            <div class="flex items-center gap-1.5 shrink-0">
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

          <!-- Quick File Type Filter Pills -->
          <div class="flex items-center gap-1.5 mb-2 overflow-x-auto no-scrollbar">
            ${[['all','全部'],['dir','文件夹'],['img','图片'],['vid','视频'],['apk','APK']].map(([k, lbl]) => `
              <button type="button" data-fm-type="${k}" class="px-2.5 py-1 rounded-full text-[11.5px] font-medium shrink-0 transition-all ${SD.fmTypeFilter === k ? 'bg-[#007AFF] text-white' : ''}" style="${SD.fmTypeFilter === k ? '' : 'background: rgba(118,118,128,0.12); color: var(--app-subtext);'}">${lbl}</button>
            `).join('')}
          </div>

          <!-- Clickable Breadcrumb + Parent Up + Sort -->
          <div class="flex items-center gap-1.5 mb-2.5 overflow-x-auto no-scrollbar">
            <button id="fm-up-btn" type="button" ${atRoot ? 'disabled' : ''} class="px-2 py-1 rounded-lg text-[12px] font-medium shrink-0 ${atRoot ? 'opacity-30' : 'text-[#007AFF] active:opacity-60'}" style="background: rgba(118,118,128,0.12);">↑</button>
            <div id="fm-crumbs-scroll" class="flex items-center gap-1 text-[12.5px] flex-1 min-w-0 overflow-x-auto no-scrollbar whitespace-nowrap">
              ${crumbs
                .map(
                  (c, idx) =>
                    `${idx > 0 ? '<span class="opacity-35">›</span>' : ''}<button type="button" data-crumb="${escHtml(c.path)}" class="px-1.5 py-0.5 rounded-md ${
                      idx === crumbs.length - 1 ? 'font-semibold' : 'opacity-70 hover:text-[#007AFF]'
                    }">${escHtml(c.label)}</button>`
                )
                .join('')}
            </div>
            <button id="fm-jump-btn" type="button" title="手动输入路径跳转" class="px-1.5 py-1 rounded-lg text-[11.5px] shrink-0 text-[#007AFF]" style="background: rgba(118,118,128,0.12);">/</button>
            <button id="fm-sort-btn" type="button" title="切换排序方式" class="px-2 py-1 rounded-lg text-[11.5px] shrink-0" style="background: rgba(118,118,128,0.12); color: var(--app-subtext);">
              ${SD.fmSortBy === 'name' ? '名称' : SD.fmSortBy === 'size' ? '大小' : '时间'}
            </button>
            <button id="fm-sort-dir" type="button" title="切换升序/降序" class="px-1.5 py-1 rounded-lg text-[11.5px] shrink-0" style="background: rgba(118,118,128,0.12); color: var(--app-subtext);">${SD.fmSortDesc ? '↓' : '↑'}</button>
          </div>
          ${
            SD.fmPathJumpOpen
              ? `<div class="rounded-[12px] p-2.5 mb-2.5 flex items-center gap-2" style="background: var(--app-card);">
                  <input id="fm-jump-in" type="text" value="${escHtml(SD.fm.current_dir)}" placeholder="/sdcard/..." class="flex-1 bg-transparent text-[13.5px] tabular-nums focus:outline-none">
                  <button id="fm-jump-ok" type="button" class="px-2.5 py-1 rounded-lg bg-[#007AFF] text-white text-[12px] font-medium">前往</button>
                  <button id="fm-jump-cancel" type="button" class="text-[12.5px] opacity-60 px-1">取消</button>
                </div>`
              : ''
          }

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
                      <div data-fm-idx="${idx}" data-fm-path="${escHtml(e.full_path)}" class="group relative rounded-[16px] p-2.5 flex flex-col items-center gap-1.5 cursor-pointer transition-all ${
                        sel ? 'ring-2 ring-[#007AFF]' : ''
                      }" style="background: ${sel ? 'rgba(0,122,255,0.12)' : 'var(--app-card)'};">
                        <button type="button" data-fm-cb="${escHtml(e.full_path)}" class="absolute top-1.5 left-1.5 w-4 h-4 rounded-[4px] border flex items-center justify-center text-[10px] transition-opacity ${
                          sel || selCount > 0 ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'
                        } ${sel ? 'bg-[#007AFF] border-[#007AFF] text-white' : 'border-gray-400/60 bg-black/10'}">${sel ? '✓' : ''}</button>
                        <button type="button" data-fm-more="${idx}" title="更多操作" class="absolute top-1.5 right-1.5 w-5 h-5 rounded-full flex items-center justify-center text-[10px] opacity-0 group-hover:opacity-100 transition-opacity" style="background: rgba(118,118,128,0.18);">•••</button>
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
              <span class="text-[11.5px] tabular-nums" style="color: var(--app-subtext);">${SD.fmSearch ? `匹配 ${entries.length}/${(SD.fm.entries || []).length}` : `共 ${entries.length} 项`} · ${fmtBytes(totalBytes)}</span>
              <div class="flex items-center gap-1.5">
                <button id="fm-upload-btn" type="button" class="px-2.5 py-1 rounded-lg bg-[#007AFF] text-white text-[12px] font-medium">${t('上传', 'Upload')}</button>
                <button id="fm-newdir-btn" type="button" class="px-2.5 py-1 rounded-lg text-[12px] font-medium" style="background: rgba(118,118,128,0.14);">${t('新建', 'New')}</button>
                <button id="fm-star-btn" type="button" title="收藏/取消收藏当前目录" class="px-2 py-1 rounded-lg text-[12px] ${(SD.config.file_bookmarks || []).some((b) => b.path === SD.fm.current_dir) ? 'text-[#FFCC00]' : ''}" style="background: rgba(118,118,128,0.14);">★</button>
              </div>
            </div>`;

      const tr = SD.transfer;
      const transferHtml = tr
        ? `<div class="px-3.5 py-2 border-t flex flex-col gap-1.5" style="background: var(--app-card); border-color: var(--app-sep);">
            <div class="flex items-center justify-between gap-2 text-[12px]">
              <span class="truncate font-medium">${escHtml(tr.status || tr.current_name)} <span class="opacity-65 tabular-nums">(${tr.completed}/${tr.total})</span></span>
              <button id="fm-cancel-transfer" type="button" class="text-[#FF3B30] font-semibold shrink-0 px-2 py-0.5 rounded-md" style="background: rgba(255,59,48,0.12);">取消</button>
            </div>
            <div class="w-full h-1.5 rounded-full overflow-hidden" style="background: rgba(120,120,128,0.2);">
              <div class="h-full rounded-full bg-[#007AFF] transition-all duration-200" style="width:${Math.min(100, Math.max(6, Math.round((tr.completed / Math.max(1, tr.total)) * 100)))}%"></div>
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
          <div class="shrink-0 pb-[82px]">${transferHtml}${SD.fmTab === 'browse' ? batchBarHtml : ''}</div>
          <nav class="ios26-floating-tabbar grid-cols-3">
            <button type="button" data-fm-tab="recent" class="flex flex-col items-center justify-center gap-0.5 ${SD.fmTab === 'recent' ? 'text-[#007AFF] ios26-tab-pill-active font-semibold' : 'opacity-50'}">
              <svg class="w-[18px] h-[18px]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2" stroke-linecap="round"/></svg>
              <span class="text-[10px] font-medium">最近项目</span>
            </button>
            <button type="button" data-fm-tab="bookmarks" class="flex flex-col items-center justify-center gap-0.5 ${SD.fmTab === 'bookmarks' ? 'text-[#007AFF] ios26-tab-pill-active font-semibold' : 'opacity-50'}">
              <svg class="w-[18px] h-[18px]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/></svg>
              <span class="text-[10px] font-medium">书签收藏</span>
            </button>
            <button type="button" data-fm-tab="browse" class="flex flex-col items-center justify-center gap-0.5 ${SD.fmTab === 'browse' ? 'text-[#007AFF] ios26-tab-pill-active font-semibold' : 'opacity-50'}">
              <svg class="w-[18px] h-[18px]" viewBox="0 0 24 24" fill="currentColor"><path d="M20 6h-8l-2-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2z"/></svg>
              <span class="text-[10px] font-medium">浏览</span>
            </button>
          </nav>
        </div>
      `;

      const crumbsScroll = document.getElementById('fm-crumbs-scroll');
      if (crumbsScroll) crumbsScroll.scrollLeft = crumbsScroll.scrollWidth;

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
      if (rf) rf.addEventListener('click', () => postIpcDebounced('fm_list', { cmd: 'fm_list', dir: SD.fm.current_dir }, 300));
      const subBack = document.getElementById('app-sub-back');
      const goUpDir = () => {
        if (atRoot) return;
        const parts = SD.fm.current_dir.replace(/\/+$/, '').split('/');
        parts.pop();
        SD.fmSelected.clear();
        postIpc({ cmd: 'fm_list', dir: parts.join('/') || '/' });
      };
      if (subBack) subBack.addEventListener('click', goUpDir);
      const up = document.getElementById('fm-up-btn');
      if (up && !atRoot) up.addEventListener('click', goUpDir);
      appContent.querySelectorAll('[data-crumb]').forEach((b) =>
        b.addEventListener('click', () => {
          SD.fmSelected.clear();
          postIpc({ cmd: 'fm_list', dir: b.dataset.crumb });
        })
      );
      const jb = document.getElementById('fm-jump-btn');
      if (jb) jb.addEventListener('click', () => { SD.fmPathJumpOpen = !SD.fmPathJumpOpen; render(); });
      const jin = document.getElementById('fm-jump-in');
      const jok = document.getElementById('fm-jump-ok');
      const jca = document.getElementById('fm-jump-cancel');
      const submitJump = () => {
        const raw = (jin && jin.value.trim()) || '/sdcard';
        const cleaned = raw.replace(/[\x00-\x1f]/g, '').replace(/\/+/g, '/').replace(/\/$/, '');
        const dest = cleaned ? (cleaned.startsWith('/') ? cleaned : '/' + cleaned) : '/';
        SD.fmPathJumpOpen = false;
        SD.fmSelected.clear();
        postIpc({ cmd: 'fm_list', dir: dest });
        render();
      };
      if (jok) jok.addEventListener('click', submitJump);
      if (jca) jca.addEventListener('click', () => { SD.fmPathJumpOpen = false; render(); });
      if (jin) {
        setTimeout(() => { jin.focus(); jin.select(); }, 0);
        jin.addEventListener('keydown', (e) => {
          if (e.key === 'Enter') { e.preventDefault(); submitJump(); }
          else if (e.key === 'Escape') { e.stopPropagation(); SD.fmPathJumpOpen = false; render(); }
        });
      }
      appContent.querySelectorAll('[data-fm-type]').forEach((b) =>
        b.addEventListener('click', () => {
          SD.fmTypeFilter = b.dataset.fmType;
          render();
        })
      );
      const sb = document.getElementById('fm-sort-btn');
      if (sb) sb.addEventListener('click', () => {
        const order = ['name', 'modified', 'size'];
        const nextIdx = (order.indexOf(SD.fmSortBy) + 1) % order.length;
        SD.fmSortBy = order[nextIdx];
        render();
      });
      const sdir = document.getElementById('fm-sort-dir');
      if (sdir) sdir.addEventListener('click', () => {
        SD.fmSortDesc = !SD.fmSortDesc;
        render();
      });
      const sin = document.getElementById('fm-search-in');
      if (sin) {
        sin.addEventListener('input', (e) => {
          const pos = e.target.selectionStart;
          SD.fmSearch = e.target.value;
          render();
          const nextIn = document.getElementById('fm-search-in');
          if (nextIn) { nextIn.focus(); if (pos != null) nextIn.setSelectionRange(pos, pos); }
        });
      }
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
      if (stBtn) stBtn.addEventListener('click', () => {
        const exists = (SD.config.file_bookmarks || []).some((b) => b.path === SD.fm.current_dir);
        if (exists) postIpc({ cmd: 'fm_remove_bookmark', path: SD.fm.current_dir });
        else postIpc({ cmd: 'fm_add_bookmark', path: SD.fm.current_dir });
      });

      const mkIn = document.getElementById('fm-mkdir-in');
      const submitMkdir = () => {
        const v = mkIn ? mkIn.value.trim() : '';
        if (!v || /[\/\\]/.test(v) || v === '.' || v === '..') {
          if (typeof showDynamicIslandAlert === 'function') showDynamicIslandAlert('名称无效', '不能包含斜杠或非法字符', '#FF9F0A');
          return;
        }
        postIpc({ cmd: 'fm_mkdir', name: v });
        SD.fmNewFolderOpen = false;
        render();
      };
      const mkOk = document.getElementById('fm-mkdir-ok');
      if (mkOk) mkOk.addEventListener('click', submitMkdir);
      if (mkIn) {
        setTimeout(() => mkIn.focus(), 0);
        mkIn.addEventListener('keydown', (e) => {
          if (e.key === 'Enter') { e.preventDefault(); submitMkdir(); }
          else if (e.key === 'Escape') { e.stopPropagation(); SD.fmNewFolderOpen = false; render(); }
        });
      }
      const mkCa = document.getElementById('fm-mkdir-cancel');
      if (mkCa) mkCa.addEventListener('click', () => { SD.fmNewFolderOpen = false; render(); });

      const renIn = document.getElementById('fm-ren-in');
      const submitRename = () => {
        if (!SD.fmRenaming) return;
        const v = renIn ? renIn.value.trim() : '';
        if (!v || /[\/\\]/.test(v) || v === '.' || v === '..') {
          if (typeof showDynamicIslandAlert === 'function') showDynamicIslandAlert('名称无效', '不能包含斜杠或非法字符', '#FF9F0A');
          return;
        }
        postIpc({ cmd: 'fm_rename', full_path: SD.fmRenaming.full_path, new_name: v });
        SD.fmRenaming = null;
        render();
      };
      const renOk = document.getElementById('fm-ren-ok');
      if (renOk && SD.fmRenaming) renOk.addEventListener('click', submitRename);
      if (renIn && SD.fmRenaming) {
        setTimeout(() => {
          renIn.focus();
          const dot = SD.fmRenaming.is_dir ? -1 : renIn.value.lastIndexOf('.');
          renIn.setSelectionRange(0, dot > 0 ? dot : renIn.value.length);
        }, 0);
        renIn.addEventListener('keydown', (e) => {
          if (e.key === 'Enter') { e.preventDefault(); submitRename(); }
          else if (e.key === 'Escape') { e.stopPropagation(); SD.fmRenaming = null; render(); }
        });
      }
      const renCa = document.getElementById('fm-ren-cancel');
      if (renCa) renCa.addEventListener('click', () => { SD.fmRenaming = null; render(); });

      const bDl = document.getElementById('fm-batch-dl');
      if (bDl) bDl.addEventListener('click', () => {
        const items = entries
          .filter((e) => !e.is_dir && SD.fmSelected.has(e.full_path))
          .map((e) => [e.full_path, e.name]);
        if (items.length) postIpc({ cmd: 'fm_download', items });
        else if (typeof showDynamicIslandAlert === 'function') showDynamicIslandAlert('请选择文件', '暂不支持直接批量下载空文件夹', '#FF9F0A');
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
        label: '复制完整路径',
        onClick: () => {
          copyTextSafe(entry.full_path);
          if (typeof showDynamicIslandAlert === 'function') showDynamicIslandAlert('已复制路径', entry.full_path, '#0A84FF');
        },
      });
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

          <!-- Diagnostic Status Pill -->
          <div class="flex flex-wrap items-center gap-1.5 mb-3 px-1 text-[11px] tabular-nums" style="color: var(--app-subtext);">
            <span class="px-2 py-0.5 rounded-full" style="background: var(--app-card);">${online ? (dev.connection === 'Wifi' ? 'Wi-Fi' : 'USB') : '离线'}</span>
            ${dev && dev.android_version ? `<span class="px-2 py-0.5 rounded-full" style="background: var(--app-card);">Android ${escHtml(dev.android_version)}</span>` : ''}
            ${dev && dev.resolution ? `<span class="px-2 py-0.5 rounded-full" style="background: var(--app-card);">${escHtml(dev.resolution)}</span>` : ''}
            <span class="px-2 py-0.5 rounded-full" style="background: var(--app-card);">${SD.config.mirror.video_bit_rate_mbps}M · ${String(SD.config.mirror.video_codec || 'h264').toUpperCase()}</span>
            ${SD.config.mirror.network_buffer_enabled ? `<span class="px-2 py-0.5 rounded-full text-[#FF9500]" style="background: rgba(255,149,0,0.14);">弱网缓冲 ${SD.config.mirror.network_buffer_ms}ms</span>` : ''}
            <span class="px-2 py-0.5 rounded-full" style="background: var(--app-card);">${SD.config.mirror.enable_audio ? String(SD.config.mirror.audio_codec || 'opus').toUpperCase() : '无声'}</span>
            ${mode === 'Camera' ? `<span class="px-2 py-0.5 rounded-full text-[#34C759]" style="background: rgba(52,199,89,0.14);">${SD.config.camera.facing === 'front' ? '前置' : '后置'} ${escHtml(SD.config.camera.size || '1080P')}</span>` : ''}
          </div>
          ${SD.recording_active ? `<div class="rounded-[12px] px-3 py-2 mb-3 flex items-center justify-between text-[12px] font-medium text-[#FF3B30]" style="background: rgba(255,59,48,0.12);"><span class="flex items-center gap-2 truncate"><span class="w-2 h-2 rounded-full bg-[#FF3B30] animate-pulse shrink-0"></span><span class="truncate">正在录屏${SD.recording_file ? ' · ' + escHtml(SD.recording_file) : ''}</span></span><button id="mir-open-cap-rec" type="button" class="shrink-0 underline ml-2">目录</button></div>` : ''}

          <!-- Live Phone Preview Card -->
          <div class="rounded-[20px] p-3 mb-4 flex flex-col items-center justify-center relative overflow-hidden" style="background: var(--app-card); min-height: 224px;">
            ${
              online && SD.preview_gen > 0
                ? `<img id="mir-live-img" src="${previewUrl()}" title="双击启动主屏 · 右键快速截屏" class="max-h-[220px] rounded-[14px] shadow-md object-contain cursor-pointer" alt="手机实时画面">
                   <div class="absolute bottom-2.5 right-2.5 flex items-center gap-1.5">
                     <button id="mir-toggle-prev" type="button" class="px-2 py-1 rounded-full text-[10.5px] font-semibold text-white bg-black/55 backdrop-blur-md active:scale-95">${SD.config.live_preview_enabled ? '暂停预览' : '恢复预览'}</button>
                     <button id="mir-open-cap" type="button" class="px-2 py-1 rounded-full text-[10.5px] font-semibold text-white bg-black/55 backdrop-blur-md active:scale-95">截图目录</button>
                   </div>`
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
          <div class="ios26-seg-track w-full grid grid-cols-3 mb-3.5">
            ${[
              ['Physical', '实体主屏'],
              ['VirtualDisplay', '虚拟屏'],
              ['Camera', '摄像头'],
            ]
              .map(
                ([m, lbl]) => `
              <button type="button" data-mir-mode="${m}" class="ios26-seg-btn py-2 text-[13px] ${mode === m ? 'is-active' : ''}">${lbl}</button>`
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

          <!-- Quick Quality Profile Strip -->
          <div class="grid grid-cols-3 gap-1.5 mb-3.5">
            ${[['low','超低延迟','12M/直连'],['hd','高清均衡','20M/60fps'],['weak','弱网流畅','8M/缓冲']].map(([k, lbl, sub]) => `
              <button type="button" data-mir-profile="${k}" class="sd-card-press rounded-[12px] px-2 py-2 text-center" style="background: var(--app-card);">
                <p class="text-[12px] font-semibold">${lbl}</p>
                <p class="text-[10px] opacity-60">${sub}</p>
              </button>`).join('')}
          </div>

          <!-- Quick Text Push to Phone -->
          <div class="rounded-[14px] px-3 py-2 mb-4 flex items-center gap-2" style="background: var(--app-card);">
            <input id="mir-text-in" type="text" placeholder="电脑快速输入文本发送到手机…" class="flex-1 bg-transparent text-[13.5px] focus:outline-none">
            <button id="mir-text-send" type="button" class="px-3 py-1.5 rounded-[10px] bg-[#007AFF] text-white text-[12px] font-semibold active:scale-95 shrink-0">发送</button>
          </div>

          ${!online ? `<div class="grid grid-cols-3 gap-2 mb-4"><button id="mir-rec-refresh" type="button" class="py-2 rounded-[11px] text-[12px] font-semibold text-[#007AFF]" style="background: var(--app-card);">刷新设备</button><button id="mir-rec-adb" type="button" class="py-2 rounded-[11px] text-[12px] font-semibold text-[#FF9500]" style="background: var(--app-card);">重启 ADB</button><button id="mir-rec-wifi" type="button" class="py-2 rounded-[11px] text-[12px] font-semibold text-[#34C759]" style="background: var(--app-card);">无线配对</button></div>` : ''}

          <!-- Quick Hardware Remote (12 Keys) -->
          <p class="text-[12px] uppercase px-2 mb-1.5" style="color: var(--app-subtext);">手机快捷遥控</p>
          <div class="rounded-[14px] p-3 grid grid-cols-4 gap-2" style="background: var(--app-card);">
            ${[
              ['back', '返回'],
              ['home', '主页'],
              ['recents', '多任务'],
              ['rotate', '旋转'],
              ['vol_up', '音量+'],
              ['vol_down', '音量-'],
              ['mute', '静音'],
              ['media_play_pause', '播放/停'],
              ['power', '电源/息屏'],
              ['expand_notif', '通知栏'],
              ['screenshot', '截屏'],
              ['record', SD.recording_active ? '停录' : '录屏'],
            ]
              .map(
                ([act, lbl]) => `
              <button type="button" data-mir-key="${act}" class="py-2.5 rounded-[10px] text-[12px] font-medium active:scale-95 transition-transform" style="background: rgba(118,118,128,0.12);">${lbl}</button>`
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
      if (liveImg) {
        liveImg.addEventListener('dblclick', () => postIpc({ cmd: 'start_session', mode: 'Physical' }));
        liveImg.addEventListener('contextmenu', (ev) => { ev.preventDefault(); postIpc({ cmd: 'take_screenshot' }); });
      }
      const tpBtn = document.getElementById('mir-toggle-prev');
      if (tpBtn) tpBtn.addEventListener('click', (ev) => { ev.stopPropagation(); saveConfig((c) => { c.live_preview_enabled = !c.live_preview_enabled; }); render(); });
      ['mir-open-cap', 'mir-open-cap-rec'].forEach((id) => {
        const b = document.getElementById(id);
        if (b) b.addEventListener('click', (ev) => { ev.stopPropagation(); postIpc({ cmd: 'open_folder', path: 'capture' }); });
      });
      appContent.querySelectorAll('[data-mir-profile]').forEach((b) => b.addEventListener('click', () => {
        const k = b.dataset.mirProfile;
        saveConfig((c) => {
          if (k === 'low') { c.mirror.video_bit_rate_mbps = 12; c.mirror.max_fps = 0; c.mirror.network_buffer_enabled = false; c.mirror.video_buffer_ms = 0; }
          else if (k === 'hd') { c.mirror.video_bit_rate_mbps = 20; c.mirror.max_fps = 60; c.mirror.network_buffer_enabled = false; }
          else if (k === 'weak') { c.mirror.video_bit_rate_mbps = 8; c.mirror.max_fps = 60; c.mirror.network_buffer_enabled = true; c.mirror.network_buffer_ms = 260; }
        });
        if (typeof window.showDynamicIslandAlert === 'function') window.showDynamicIslandAlert('画质策略已切换', b.querySelector('p').textContent, '#0A84FF');
      }));
      const txtIn = document.getElementById('mir-text-in');
      const txtSend = document.getElementById('mir-text-send');
      const doSendTxt = () => {
        if (!txtIn || !txtIn.value.trim()) return;
        postIpc({ cmd: 'send_text', text: txtIn.value.trim() });
        txtIn.value = '';
      };
      if (txtSend) txtSend.addEventListener('click', doSendTxt);
      if (txtIn) txtIn.addEventListener('keydown', (ev) => { if (ev.key === 'Enter') { ev.preventDefault(); doSendTxt(); } });
      const rr = document.getElementById('mir-rec-refresh'); if (rr) rr.addEventListener('click', () => postIpc({ cmd: 'refresh_devices' }));
      const ra = document.getElementById('mir-rec-adb'); if (ra) ra.addEventListener('click', () => postIpc({ cmd: 'restart_adb' }));
      const rw = document.getElementById('mir-rec-wifi'); if (rw) rw.addEventListener('click', () => window.__sdOpenApp('wireless'));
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
          else if (act === 'record') {
            if (SD.recording_active && SD.selected_serial) postIpc({ cmd: 'stop_session', key: SD.selected_serial + '::record' });
            else postIpc({ cmd: 'start_session', mode: 'Physical', record: true });
          }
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

          ${
            (SD.config.wireless_history || []).length > 0
              ? `<p class="text-[12px] uppercase px-3 mb-2" style="color: var(--app-subtext);">历史无线设备 · 一键重连</p>
                 <div class="ios-list-card rounded-[14px] overflow-hidden mb-5" style="background: var(--app-card);">
                   ${SD.config.wireless_history.slice(0, 5).map((h) => `
                     <button type="button" data-mdns-conn="${escHtml(h.address)}" class="w-full px-4 py-2.5 flex items-center justify-between text-left active:bg-black/5">
                       <div class="min-w-0">
                         <p class="text-[14px] font-medium truncate tabular-nums">${escHtml(h.address)}</p>
                         <p class="text-[11px] truncate" style="color: var(--app-subtext);">${escHtml(h.label)} · ${escHtml(h.last_connected)}</p>
                       </div>
                       <span class="text-[12.5px] font-semibold text-[#007AFF] shrink-0">重连</span>
                     </button>`).join('')}
                 </div>`
              : ''
          }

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
      const connIn = document.getElementById('wl-conn-in');
      const pairAddrIn = document.getElementById('wl-pair-addr');
      const pairCodeIn = document.getElementById('wl-pair-code');
      const doConn = () => {
        manualAddr = connIn.value.trim();
        if (!manualAddr) return;
        const normalized = manualAddr.includes(':') ? manualAddr : `${manualAddr}:5555`;
        postIpc({ cmd: 'wireless_connect', address: normalized });
      };
      const doPair = () => {
        pairAddr = pairAddrIn.value.trim();
        pairCode = pairCodeIn.value.replace(/\s+/g, '');
        if (!pairAddr || !pairCode) {
          if (typeof showDynamicIslandAlert === 'function') showDynamicIslandAlert('请填写配对信息', '需输入 IP:端口 与 6 位配对码', '#FF9F0A');
          return;
        }
        postIpc({ cmd: 'wireless_pair', address: pairAddr, code: pairCode });
      };
      connIn.addEventListener('input', (e) => { manualAddr = e.target.value; });
      connIn.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); doConn(); } });
      pairAddrIn.addEventListener('input', (e) => { pairAddr = e.target.value; });
      pairCodeIn.addEventListener('input', (e) => { pairCode = e.target.value; });
      pairCodeIn.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); doPair(); } });
      document.getElementById('wl-conn-go').addEventListener('click', doConn);
      document.getElementById('wl-pair-go').addEventListener('click', doPair);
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
      const pinnedSet = new Set(((SD.config && SD.config.pinned_tray_apps) || []).map((x) => x.package));
      const ovMap = (SD.config && SD.config.app_overrides) || {};
      const apps = (SD.device_apps || []).filter((a) => {
        if (SD.vdFilter === 'pinned' && !pinnedSet.has(a.package)) return false;
        if (SD.vdFilter === 'overrides' && !ovMap[a.package]) return false;
        if (SD.vdFilter === 'user' && a.is_system) return false;
        return !query || a.name.toLowerCase().includes(query.toLowerCase()) || a.package.toLowerCase().includes(query.toLowerCase());
      });
      const shownApps = SD.vdShowAll ? apps : apps.slice(0, 64);

      appContent.innerHTML = `
        <div class="flex-1 flex flex-col pt-[58px] px-4 pb-14 overflow-y-auto no-scrollbar" style="background: var(--app-bg); color: var(--app-text);">
          <div class="flex items-center justify-between mb-2.5 px-1">
            <h1 class="text-[28px] font-bold tracking-tight">虚拟屏</h1>
            <div class="flex items-center gap-1.5">
              <button id="vd-refresh-apps" type="button" title="重新扫描手机应用" class="w-8 h-8 rounded-full flex items-center justify-center text-[#007AFF] active:scale-90" style="background: rgba(118,118,128,0.14);">↻</button>
              <button id="vd-bare-open" type="button" class="px-3 py-1.5 rounded-full bg-[#007AFF] text-white text-[12.5px] font-semibold active:opacity-80">+ 新建桌面</button>
            </div>
          </div>
          <div class="ios-search-box px-3 mb-3 flex items-center gap-2 shrink-0">
            <svg class="w-4 h-4 opacity-50 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
            <input id="vd-search-in" type="text" value="${escHtml(query)}" placeholder="搜索手机应用并在虚拟屏打开…" class="flex-1 bg-transparent text-[14.5px] focus:outline-none">
            ${query ? '<button id="vd-search-clr" type="button" class="text-[12px] opacity-60 px-1">✕</button>' : ''}
          </div>
          <div class="rounded-[12px] p-1 grid grid-cols-4 gap-1 mb-4" style="background: rgba(118,118,128,0.14);">
            ${[['user','用户'],['pinned','置顶'],['overrides','专属'],['all','全部']].map(([k, lbl]) => `
              <button type="button" data-vd-filter="${k}" class="py-1.5 rounded-[9px] text-[12px] font-semibold transition-all ${SD.vdFilter === k ? 'shadow-sm' : 'opacity-65'}" style="${SD.vdFilter === k ? 'background: var(--app-card); color: var(--app-text);' : ''}">${lbl}</button>
            `).join('')}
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
                     <div data-vd-focus="${escHtml(s.key)}" class="rounded-[16px] p-3 flex flex-col items-center gap-2 relative cursor-pointer active:scale-95 transition-transform" style="background: var(--app-card);">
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
                  ${shownApps
                    .map((a) => {
                      const hasIc = SD.cached_icons.has(a.package);
                      const hasOv = Boolean(ovMap[a.package]);
                      const isPin = pinnedSet.has(a.package);
                      return `
                      <button type="button" data-vd-launch="${escHtml(a.package)}" data-vd-name="${escHtml(a.name)}" title="${escHtml(a.name)} · Shift+点击切换置顶 · 右键设专属画幅" class="relative flex flex-col items-center gap-1.5 active:scale-90 transition-transform">
                        ${hasOv ? '<span title="已设专属画幅" class="absolute -top-0.5 right-1 z-20 w-2.5 h-2.5 rounded-full bg-[#0A84FF] ring-2 ring-white/80"></span>' : ''}
                        ${isPin ? '<span title="已置顶" class="absolute -top-1 left-1 z-20 text-[10px] text-[#FFCC00] drop-shadow">★</span>' : ''}
                        <div class="ios-squircle w-[52px] h-[52px] flex items-center justify-center text-white font-semibold text-[18px] shadow-sm relative overflow-hidden" style="background:${hasIc ? '#FFFFFF' : pkgColor(a.package)};">
                          <img data-android-icon="${escHtml(a.package)}" src="${hasIc ? iconUrlForPkg(a.package) : ''}" class="${hasIc ? '' : 'hidden'} w-full h-full object-cover" alt="">
                          <span class="${hasIc ? 'opacity-0' : ''} absolute inset-0 flex items-center justify-center">${escHtml((a.name || 'A')[0])}</span>
                        </div>
                        <span class="text-[11px] leading-tight truncate w-full text-center">${escHtml(a.name)}</span>
                      </button>`;
                    })
                    .join('')}
                </div>
                ${apps.length > 64 ? `<button id="vd-toggle-all" type="button" class="mt-3 w-full py-2.5 rounded-[12px] text-[13px] font-semibold text-[#007AFF]" style="background: var(--app-card);">${SD.vdShowAll ? '收起列表' : `展开全部 ${apps.length} 个应用`}</button>` : ''}`
          }
        </div>
      `;

      const rfApps = document.getElementById('vd-refresh-apps');
      if (rfApps) rfApps.addEventListener('click', () => postIpc({ cmd: 'refresh_apps' }));
      const clrVd = document.getElementById('vd-search-clr');
      if (clrVd) clrVd.addEventListener('click', () => { query = ''; render(); const s = document.getElementById('vd-search-in'); if (s) s.focus(); });
      const togAll = document.getElementById('vd-toggle-all');
      if (togAll) togAll.addEventListener('click', () => { SD.vdShowAll = !SD.vdShowAll; render(); });
      document.getElementById('vd-bare-open').addEventListener('click', () => {
        postIpc({ cmd: 'start_session', mode: 'VirtualDisplay' });
      });
      const ca = document.getElementById('vd-close-all');
      if (ca) ca.addEventListener('click', () => {
        vdSessions.forEach((s) => postIpc({ cmd: 'stop_session', key: s.key }));
      });
      appContent.querySelectorAll('[data-vd-filter]').forEach((b) =>
        b.addEventListener('click', () => { SD.vdFilter = b.dataset.vdFilter; render(); })
      );
      appContent.querySelectorAll('[data-vd-focus]').forEach((card) =>
        card.addEventListener('click', (ev) => {
          if (ev.target.closest('[data-vd-stop]')) return;
          postIpc({ cmd: 'focus_session', key: card.dataset.vdFocus });
        })
      );
      appContent.querySelectorAll('[data-vd-stop]').forEach((b) =>
        b.addEventListener('click', (ev) => { ev.stopPropagation(); postIpc({ cmd: 'stop_session', key: b.dataset.vdStop }); })
      );
      const si = document.getElementById('vd-search-in');
      if (si) si.addEventListener('input', (e) => {
        const pos = e.target.selectionStart;
        query = e.target.value;
        render();
        const nextSi = document.getElementById('vd-search-in');
        if (nextSi) { nextSi.focus(); if (pos != null) nextSi.setSelectionRange(pos, pos); }
      });
      appContent.querySelectorAll('[data-vd-launch]').forEach((b) => {
        const pkg = b.dataset.vdLaunch;
        const name = b.dataset.vdName;
        window.__sdRequestIcon(pkg);
        b.addEventListener('click', (ev) => {
          if (ev.shiftKey) {
            postIpc({ cmd: 'toggle_pinned_app', package: pkg, name });
            return;
          }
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

    const prevOv = document.getElementById('sd-app-override-modal');
    if (prevOv) prevOv.remove();
    const backdrop = document.createElement('div');
    backdrop.id = 'sd-app-override-modal';
    backdrop.className = 'absolute inset-0 z-[95] flex items-center justify-center p-5';
    backdrop.style.cssText = 'background: rgba(0,0,0,0.45); backdrop-filter: blur(18px);';
    backdrop.innerHTML = `
      <div class="sd-spring-pop w-full max-w-[336px] rounded-[24px] p-4 shadow-2xl" style="background: var(--app-bg); color: var(--app-text);">
        <div class="flex items-center justify-between mb-3">
          <div class="min-w-0">
            <p class="text-[16px] font-bold truncate">${escHtml(name)}</p>
            <p class="text-[11px] truncate" style="color: var(--app-subtext);">专属虚拟屏参数</p>
          </div>
          <button id="ov-close" type="button" class="w-7 h-7 rounded-full flex items-center justify-center text-[13px]" style="background: rgba(118,118,128,0.16);">✕</button>
        </div>
        <div class="grid grid-cols-3 gap-1.5 mb-2.5">
          ${[['竖屏','1240,2400,420'],['1080P','1080,1920,360'],['2K 竖屏','1440,2880,480'],['平板','1600,2560,320'],['横屏','1920,1080,240'],['桌面 16:9','1600,900,220']].map(([lbl, v]) => `
            <button type="button" data-ov-pre="${v}" class="py-1.5 rounded-[9px] text-[11px] font-semibold active:scale-95" style="background: var(--app-card);">${lbl}</button>
          `).join('')}
        </div>
        <div class="flex items-center justify-between px-1 mb-2 text-[11px]" style="color: var(--app-subtext);">
          <span id="ov-ratio-txt" class="tabular-nums">比例 ${(existing.width / Math.max(1, existing.height)).toFixed(2)} : 1</span>
          <button id="ov-swap-wh" type="button" class="text-[#0A84FF] font-semibold active:opacity-65">⇄ 互换宽高</button>
        </div>
        <div class="ios-list-card rounded-[14px] overflow-hidden mb-3.5" style="background: var(--app-card);">
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">宽度</span><input id="ov-w" type="number" min="240" max="4096" value="${existing.width}" class="w-20 text-right bg-transparent text-[14px] text-[#0A84FF] tabular-nums focus:outline-none"></div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">高度</span><input id="ov-h" type="number" min="240" max="4096" value="${existing.height}" class="w-20 text-right bg-transparent text-[14px] text-[#0A84FF] tabular-nums focus:outline-none"></div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">DPI</span><input id="ov-dpi" type="number" value="${existing.dpi}" class="w-20 text-right bg-transparent text-[14px] text-[#0A84FF] tabular-nums focus:outline-none"></div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">码率 (Mbps)</span><input id="ov-br" type="number" min="2" max="64" value="${existing.video_bit_rate_mbps}" class="w-20 text-right bg-transparent text-[14px] text-[#0A84FF] tabular-nums focus:outline-none"></div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">帧率上限 (0不限)</span><input id="ov-fps" type="number" min="0" max="240" value="${existing.max_fps || 0}" class="w-20 text-right bg-transparent text-[14px] text-[#0A84FF] tabular-nums focus:outline-none"></div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">动态缩放</span>${makeSwitch('ov-flex', existing.flex_display)}</div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">同步声音</span>${makeSwitch('ov-aud', existing.enable_audio)}</div>
          <div class="px-3.5 py-2 flex items-center justify-between"><span class="text-[14px]">窗口置顶</span>${makeSwitch('ov-top', existing.always_on_top)}</div>
        </div>
        <div class="flex gap-1.5">
          <button id="ov-reset" type="button" class="px-2.5 py-2.5 rounded-[12px] text-[12.5px] font-medium text-[#FF3B30]" style="background: rgba(255,59,48,0.12);">重置</button>
          <button id="ov-shortcut" type="button" class="px-2.5 py-2.5 rounded-[12px] text-[12.5px] font-medium text-[#0A84FF]" style="background: rgba(10,132,255,0.12);">快捷方式</button>
          <button id="ov-save" type="button" class="flex-1 py-2.5 rounded-[12px] bg-[#007AFF] text-white text-[13.5px] font-semibold">保存</button>
          <button id="ov-save-go" type="button" class="px-3 py-2.5 rounded-[12px] bg-[#34C759] text-white text-[13px] font-semibold">保存并启动</button>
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
    const updateRatio = () => {
      const w = parseInt(backdrop.querySelector('#ov-w').value, 10) || 1240;
      const h = parseInt(backdrop.querySelector('#ov-h').value, 10) || 2400;
      const rt = backdrop.querySelector('#ov-ratio-txt');
      if (rt) rt.textContent = `比例 ${(w / Math.max(1, h)).toFixed(2)} : 1 · ${w}×${h}`;
    };
    backdrop.querySelector('#ov-w').addEventListener('input', updateRatio);
    backdrop.querySelector('#ov-h').addEventListener('input', updateRatio);
    backdrop.querySelector('#ov-swap-wh').addEventListener('click', () => {
      const wi = backdrop.querySelector('#ov-w');
      const hi = backdrop.querySelector('#ov-h');
      const tmp = wi.value; wi.value = hi.value; hi.value = tmp;
      updateRatio();
    });
    backdrop.querySelector('#ov-shortcut').addEventListener('click', () => {
      postIpc({ cmd: 'create_shortcut', package: pkg, name });
    });
    backdrop.querySelectorAll('[data-ov-pre]').forEach((b) =>
      b.addEventListener('click', () => {
        const [w, h, d] = b.dataset.ovPre.split(',');
        backdrop.querySelector('#ov-w').value = w;
        backdrop.querySelector('#ov-h').value = h;
        backdrop.querySelector('#ov-dpi').value = d;
        updateRatio();
      })
    );
    const saveOverride = (launchAfter) => {
      const clamp = (v, lo, hi, fb) => { const n = parseInt(v, 10); return Number.isFinite(n) ? Math.max(lo, Math.min(hi, n)) : fb; };
      postIpc({
        cmd: 'set_app_override',
        package: pkg,
        config: {
          width: clamp(backdrop.querySelector('#ov-w').value, 240, 4096, 1240),
          height: clamp(backdrop.querySelector('#ov-h').value, 240, 4096, 2400),
          dpi: clamp(backdrop.querySelector('#ov-dpi').value, 80, 640, 420),
          video_bit_rate_mbps: clamp(backdrop.querySelector('#ov-br').value, 2, 64, 16),
          max_fps: clamp(backdrop.querySelector('#ov-fps').value, 0, 240, 0),
          flex_display: backdrop.querySelector('#ov-flex').checked,
          enable_audio: backdrop.querySelector('#ov-aud').checked,
          always_on_top: backdrop.querySelector('#ov-top').checked,
        },
      });
      if (launchAfter) {
        setTimeout(() => postIpc({ cmd: 'start_session', mode: 'VirtualDisplay', package: pkg, app_name: name }), 120);
      }
      close();
    };
    backdrop.querySelector('#ov-save').addEventListener('click', () => saveOverride(false));
    backdrop.querySelector('#ov-save-go').addEventListener('click', () => saveOverride(true));
    backdrop.addEventListener('keydown', (ev) => {
      if (ev.key === 'Enter' && ev.target && ev.target.tagName === 'INPUT') {
        ev.preventDefault();
        saveOverride(false);
      }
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
      <div class="sd-spring-pop w-[292px] rounded-[24px] overflow-hidden shadow-2xl" style="background: var(--menu-bg); color: var(--menu-text); backdrop-filter: blur(40px);">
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
    el.addEventListener('click', (e) => { if (e.target === el) send('cancel'); });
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
    if (typeof window.__sdSyncClearIcons === 'function') {
      window.__sdSyncClearIcons(Boolean(SD.config.clear_icons));
    }
    if (typeof window.__sdApplyLanguage === 'function') {
      window.__sdApplyLanguage(SD.config.language === 'En');
    }
  };

  function syncPreviewImages() {
    const dev = getSelectedDevice();
    const online = dev && dev.state === 'Online';
    const wCard = document.getElementById('sd-home-device-widget');
    if (wCard) {
      const imgEl = wCard.querySelector('#sd-widget-preview-img');
      if (imgEl) {
        if (online && SD.preview_gen > 0) {
          loadBufferedPreview(imgEl, previewUrl());
        } else {
          imgEl.removeAttribute('src');
          imgEl.removeAttribute('data-loaded-url');
          imgEl.classList.add('hidden');
        }
      }
      const phEl = wCard.querySelector('#sd-widget-placeholder');
      if (phEl) phEl.classList.toggle('hidden', Boolean(online && SD.preview_gen > 0));
    }
    const mirImg = document.getElementById('mir-live-img');
    if (mirImg) {
      if (online && SD.preview_gen > 0) {
        loadBufferedPreview(mirImg, previewUrl());
      } else {
        mirImg.removeAttribute('src');
        mirImg.removeAttribute('data-loaded-url');
        mirImg.classList.add('hidden');
      }
    }
  }

  function syncShellWidgets() {
    const dev = getSelectedDevice();
    const devName = getDeviceDisplayName(dev);
    const bat = dev && dev.battery_level != null ? dev.battery_level : 100;
    const chg = Boolean(dev && dev.is_charging);

    // Status bar & Control Center carrier + battery
    const pinBtn = document.getElementById('sd-win-pin');
    if (pinBtn) pinBtn.classList.toggle('sd-win-pin-active', Boolean(SD.config && SD.config.window_always_on_top));

    const c1 = document.getElementById('status-carrier');
    const c2 = document.getElementById('cc-carrier-text');
    if (c1) c1.textContent = devName;
    if (c2) c2.textContent = devName;

    if (typeof window.__sdSyncBattery === 'function') {
      window.__sdSyncBattery(bat, chg);
    }
    if (typeof window.__sdSyncStatusNetwork === 'function') {
      window.__sdSyncStatusNetwork(dev);
    }

    // Update Home Screen 2x2 Live Device Widget labels
    const wCard = document.getElementById('sd-home-device-widget');
    if (wCard) {
      const online = dev && dev.state === 'Online';
      const running = (SD.active_sessions || []).length > 0;
      const fps = running && SD.active_sessions[0].fps ? `${SD.active_sessions[0].fps} FPS` : '';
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
    }
    syncPreviewImages();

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
      <div class="sd-spring-pop w-full max-w-[360px] rounded-[26px] overflow-hidden shadow-2xl border border-white/20" style="background: rgba(24,26,36,0.88); backdrop-filter: var(--glass-blur); -webkit-backdrop-filter: var(--glass-blur);">
        <div class="px-4 py-3.5 flex items-center justify-between border-b border-white/10">
          <span class="text-[15.5px] font-semibold text-white">切换与连接设备 (${devs.filter((d) => d.state === 'Online').length} 在线)</span>
          <button id="sd-ds-refresh" type="button" class="text-[12.5px] text-[#0A84FF] font-medium px-2 py-1">刷新</button>
        </div>
        <div class="divide-y divide-white/10 max-h-[260px] overflow-y-auto no-scrollbar">${listHtml}</div>
        ${devs.some((d) => d.state === 'Unauthorized') ? '<div class="px-4 py-2 text-[11.5px] text-[#FFCC00] bg-[#FFCC00]/10 border-t border-white/10">提示：检测到未授权设备，请在手机端勾选「一律允许 USB 调试」。</div>' : ''}
        <div class="p-3 grid grid-cols-3 gap-2 border-t border-white/10">
          <button id="sd-ds-wireless" type="button" class="py-2.5 rounded-[14px] bg-[#0A84FF] text-white text-[12.5px] font-semibold active:opacity-80">+ 无线配对</button>
          <button id="sd-ds-adb" type="button" class="py-2.5 rounded-[14px] bg-white/12 text-[#FF9F0A] text-[12.5px] font-semibold active:opacity-80">重启 ADB</button>
          <button id="sd-ds-close" type="button" class="py-2.5 rounded-[14px] bg-white/15 text-white text-[12.5px] font-medium active:opacity-80">关闭</button>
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
    const adbBtn = el.querySelector('#sd-ds-adb');
    if (adbBtn) adbBtn.addEventListener('click', () => { postIpc({ cmd: 'restart_adb' }); el.remove(); });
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
    const devs = SD.devices || [];
    const dev = getSelectedDevice();
    const online = dev && dev.state === 'Online';
    const pct = dev && dev.battery_level != null ? dev.battery_level : 100;
    const sCnt = (SD.active_sessions || []).length;
    const connLbl = online ? (dev.connection === 'Wifi' ? 'Wi-Fi' : 'USB') : (dev ? dev.state : '离线');

    const ltDevLbl = document.getElementById('lock-today-dev-lbl');
    const ltConn = document.getElementById('lock-today-conn');
    const ltSess = document.getElementById('lock-today-sess');
    if (ltDevLbl) ltDevLbl.textContent = dev ? getDeviceDisplayName(dev) : 'Android';
    if (ltConn) ltConn.textContent = connLbl;
    if (ltSess) ltSess.textContent = String(sCnt);

    if (batCard) {
      const pctEl = document.getElementById('today-bat-pct');
      const ringEl = document.getElementById('today-bat-ring');
      const subEl = document.getElementById('today-bat-sub');
      const roleEl = document.getElementById('sd-today-dev-role');
      const connEl = document.getElementById('sd-today-conn-lbl');
      const sessEl = document.getElementById('sd-today-sess-cnt');
      if (pctEl) pctEl.textContent = dev ? `${pct}%` : '--';
      if (roleEl) roleEl.textContent = dev ? getDeviceDisplayName(dev) : '手机电量';
      if (connEl) connEl.textContent = connLbl;
      if (sessEl) sessEl.textContent = `${sCnt} 屏`;
      if (ringEl) {
        const dash = 144.5;
        ringEl.setAttribute('stroke-dashoffset', String(Math.round(dash * (1 - pct / 100))));
        ringEl.setAttribute('stroke', dev && dev.is_charging ? '#30D158' : pct <= 20 ? '#FFCC00' : '#38BDF8');
      }
      if (subEl) {
        subEl.textContent = devs.length > 0 ? `${getDeviceDisplayName(dev)} · ${connLbl}${sCnt ? ' · ' + sCnt + '屏' : ''}` : '轻点切换设备';
      }
      if (!document.getElementById('sd-today-remote') && batCard.parentElement) {
        const bar = document.createElement('div');
        bar.id = 'sd-today-remote';
        bar.className = 'lg-glass rounded-[20px] p-2.5 grid grid-cols-5 gap-1.5 mt-3';
        bar.innerHTML = [['back','返回'],['home','主页'],['recents','多任务'],['screenshot','截屏'],['mute','静音']].map(([act, lbl]) =>
          `<button type="button" data-today-key="${act}" class="py-2 rounded-[12px] bg-white/12 text-white text-[11.5px] font-medium active:scale-95">${lbl}</button>`
        ).join('');
        bar.querySelectorAll('[data-today-key]').forEach((btn) => btn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          const act = btn.dataset.todayKey;
          if (act === 'screenshot') postIpcDebounced('shot', { cmd: 'take_screenshot' }, 400);
          else postIpc({ cmd: 'send_key', action: act });
        }));
        batCard.insertAdjacentElement('afterend', bar);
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
        const top4 = combined.slice(0, 4);
        const siriSig = top4.map((a) => `${a.package}:${a.name}:${SD.cached_icons && SD.cached_icons.has(a.package) ? 1 : 0}`).join('|');
        if (siriSig === SD.lastTodaySiriSig) return;
        SD.lastTodaySiriSig = siriSig;
        siriGrid.innerHTML = top4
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
        siriGrid.querySelectorAll('[data-today-app-pkg]').forEach((b) => {
          window.__sdRequestIcon(b.dataset.todayAppPkg);
          b.addEventListener('click', (e) => {
            e.stopPropagation();
            const mode = SD.config && SD.config.launch_mode === 'Physical' ? 'Physical' : 'VirtualDisplay';
            postIpcDebounced('launch_' + b.dataset.todayAppPkg, { cmd: 'start_session', mode, package: b.dataset.todayAppPkg, app_name: b.dataset.todayAppName }, 450);
          });
          b.addEventListener('contextmenu', (e) => {
            e.preventDefault();
            e.stopPropagation();
            window.__sdOpenAppOverrideModal(b.dataset.todayAppPkg, b.dataset.todayAppName);
          });
        });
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
      const prevSerial = SD.selected_serial;
      const prevDir = SD.fm && SD.fm.current_dir;
      SD.connected = true;
      SD.config = st.config || SD.config;
      SD.devices = st.devices || [];
      SD.selected_serial = st.selected_serial || null;
      if (prevSerial !== SD.selected_serial || (st.fm && st.fm.current_dir !== prevDir)) {
        SD.fmSelected.clear();
      }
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
      } else if (!prevHadOnline && hasOnlineNow && SD.connected && typeof showDynamicIslandAlert === 'function') {
        const curDev = getSelectedDevice();
        if (curDev) showDynamicIslandAlert('设备已连接', getDeviceDisplayName(curDev), '#30D158');
      }
      prevHadOnline = hasOnlineNow;

      window.__sdApplyAppearance();
      if (typeof window.__sdSyncAndroidAppsToHome === 'function') {
        window.__sdSyncAndroidAppsToHome();
      }
      syncShellWidgets();
      safeRerenderActiveApp();
    } else if (msg.type === 'preview_ready') {
      SD.preview_gen = msg.preview_gen || SD.preview_gen + 1;
      syncPreviewImages();
    } else if (msg.type === 'icon_ready' && msg.package) {
      SD.cached_icons.add(msg.package);
      document.querySelectorAll(`[data-android-icon="${CSS.escape(msg.package)}"]`).forEach((img) => {
        img.src = iconUrlForPkg(msg.package);
        img.classList.remove('hidden');
        if (img.nextElementSibling) img.nextElementSibling.classList.add('opacity-0');
      });
      // In-place DOM icon update prevents flicker
    } else if (msg.type === 'toast' && msg.toast) {
      const sig = `${msg.toast.title}|${msg.toast.status}`;
      const now = Date.now();
      if (sig === SD.lastToastSig && now - SD.lastToastAt < 900) return;
      SD.lastToastSig = sig;
      SD.lastToastAt = now;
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
      const backBtn = document.getElementById('set-sub-back') || document.getElementById('sd-set-back');
      if (backBtn) backBtn.click();
      else if (window.__sdCloseActiveApp) window.__sdCloseActiveApp();
    }
  });

  // Suppress default WebView2 browser context menu on non-editable UI areas
  document.addEventListener('contextmenu', (e) => {
    const tag = e.target && e.target.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA') return;
    if (!e.defaultPrevented) e.preventDefault();
  });

  // Desktop mouse-wheel horizontal pager (Shift+Wheel or horizontal trackpad swipe on Home Screen)
  let wheelLockUntil = 0;
  window.addEventListener('wheel', (e) => {
    const activeApp = window.__sdGetActiveAppId ? window.__sdGetActiveAppId() : null;
    if (activeApp || !window.__sdGoToPage) return;
    const now = performance.now();
    if (now < wheelLockUntil) return;
    const delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : (e.shiftKey ? e.deltaY : 0);
    if (Math.abs(delta) > 28) {
      wheelLockUntil = now + 260;
      window.__sdGoToPage(delta > 0 ? 1 : -1);
    }
  }, { passive: true });

  window.__sdOpenShortcutsModal = function () {
    const old = document.getElementById('sd-shortcuts-modal');
    if (old) { old.remove(); return; }
    const vp = document.getElementById('phone-viewport') || document.body;
    const el = document.createElement('div');
    el.id = 'sd-shortcuts-modal';
    el.className = 'absolute inset-0 z-[96] flex items-center justify-center p-4';
    el.style.cssText = 'background: rgba(0,0,0,0.48); backdrop-filter: blur(20px);';
    const items = [
      ['Ctrl + K', '唤起 Spotlight 聚焦搜索'],
      ['Ctrl + 1 / 2 / 3 / 4', '打开 投屏 / 虚拟屏 / 文件 / 设置'],
      ['Ctrl + Shift + S', '立即截取手机屏幕'],
      ['Ctrl + Shift + M', '启动实体主屏投屏'],
      ['Ctrl + Shift + T', '切换主窗口置顶 (Always on Top)'],
      ['Ctrl + + / - / 0', '调节 / 复位外壳缩放比例'],
      ['← / → 或 Shift+滚轮', '主屏四页平滑翻页'],
      ['F5 (文件管理器内)', '刷新当前手机目录'],
      ['Esc / 鼠标侧键', '逐层关闭弹窗或返回上级'],
    ];
    el.innerHTML = `
      <div class="sd-spring-pop w-full max-w-[348px] rounded-[24px] p-4 shadow-2xl border border-white/20" style="background: rgba(24,26,36,0.92); color: #fff;">
        <div class="flex items-center justify-between mb-3">
          <span class="text-[15.5px] font-bold">桌面快捷键速查</span>
          <button id="sd-sc-close" type="button" class="w-7 h-7 rounded-full bg-white/15 text-[12px]">✕</button>
        </div>
        <div class="divide-y divide-white/10 text-[12.5px]">
          ${items.map(([k, v]) => `<div class="py-2 flex items-center justify-between gap-2"><kbd class="px-2 py-0.5 rounded-md bg-white/15 font-mono text-[11px] shrink-0">${k}</kbd><span class="text-white/80 text-right">${v}</span></div>`).join('')}
        </div>
      </div>`;
    vp.appendChild(el);
    el.addEventListener('click', (ev) => { if (ev.target === el) el.remove(); });
    el.querySelector('#sd-sc-close').addEventListener('click', () => el.remove());
  };

  // Global Desktop Keyboard Shortcuts (v0.0.2 Full Desktop Suite)
  window.addEventListener('keydown', (e) => {
    const activeApp = window.__sdGetActiveAppId ? window.__sdGetActiveAppId() : null;
    const inInput = document.activeElement && (document.activeElement.tagName === 'INPUT' || document.activeElement.tagName === 'TEXTAREA');

    // Prevent accidental WebView2 full-page reload on F5 / Ctrl+R
    if (e.key === 'F5' || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r')) {
      e.preventDefault();
      if (activeApp === 'files') postIpc({ cmd: 'fm_list', dir: SD.fm.current_dir });
      else postIpc({ cmd: 'refresh_devices' });
      return;
    }

    // Ctrl+K -> Spotlight
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      if (window.__sdOpenSpotlight) window.__sdOpenSpotlight();
      return;
    }
    // Ctrl+/ -> Shortcuts Cheat-Sheet
    if ((e.ctrlKey || e.metaKey) && e.key === '/') {
      e.preventDefault();
      window.__sdOpenShortcutsModal();
      return;
    }
    // Ctrl+Shift+S -> Screenshot, Ctrl+Shift+M -> Mirror, Ctrl+Shift+T -> Always on Top
    if ((e.ctrlKey || e.metaKey) && e.shiftKey) {
      const k = e.key.toLowerCase();
      if (k === 's') { e.preventDefault(); postIpc({ cmd: 'take_screenshot' }); return; }
      if (k === 'm') { e.preventDefault(); postIpc({ cmd: 'start_session', mode: 'Physical' }); return; }
      if (k === 't') { e.preventDefault(); postIpc({ cmd: 'toggle_always_on_top' }); return; }
    }
    // Ctrl+1..4 -> Dock Apps
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !inInput) {
      const dockMap = { '1': 'mirror', '2': 'vd', '3': 'files', '4': 'settings' };
      if (dockMap[e.key] && window.__sdOpenApp) {
        e.preventDefault();
        window.__sdOpenApp(dockMap[e.key]);
        return;
      }
      if ((e.key === '=' || e.key === '+') && window.__sdSetZoom) { e.preventDefault(); window.__sdSetZoom((window.__sdZoomFactor || 1) + 0.05); return; }
      if (e.key === '-' && window.__sdSetZoom) { e.preventDefault(); window.__sdSetZoom((window.__sdZoomFactor || 1) - 0.05); return; }
      if (e.key === '0' && window.__sdSetZoom) { e.preventDefault(); window.__sdSetZoom(1); return; }
    }
    // Home Screen Left/Right page navigation
    if (!activeApp && !inInput && (e.key === 'ArrowLeft' || e.key === 'ArrowRight') && window.__sdGoToPage) {
      e.preventDefault();
      window.__sdGoToPage(e.key === 'ArrowRight' ? 1 : -1);
      return;
    }

    if (activeApp === 'files') {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        const s = document.getElementById('fm-search-in');
        if (s) s.focus();
      } else if (!inInput && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
        e.preventDefault();
        const vis = (SD.fmVisiblePaths && SD.fmVisiblePaths.length) ? SD.fmVisiblePaths : (SD.fm.entries || []).map((it) => it.full_path);
        vis.forEach((fp) => SD.fmSelected.add(fp));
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

  // Global non-fatal runtime error guard so WebView2 UI never freezes silently
  window.addEventListener('error', (ev) => {
    try { console.error('[ScrcpyDesk UI Error]', ev.message || ev.error); } catch (_) {}
  });
  window.addEventListener('unhandledrejection', (ev) => {
    try { console.error('[ScrcpyDesk Promise Error]', ev.reason); } catch (_) {}
  });

  // Boot handshake with Rust backend once DOM is ready (with gentle retry until connected)
  window.addEventListener('DOMContentLoaded', () => {
    setTimeout(() => postIpc({ cmd: 'init' }), 60);
    setTimeout(() => { if (!SD.connected) postIpc({ cmd: 'init' }); }, 450);
    setTimeout(() => { if (!SD.connected) postIpc({ cmd: 'init' }); }, 1400);
  });
})();
