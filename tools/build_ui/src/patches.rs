//! Static HTML/CSS/JS patches for assembling Scrcpy Desk WebView2 UI.
//! Ported from `web/build_ui.py` using `rust-anything` behavioral verification.

pub struct Patch {
    pub label: &'static str,
    pub old: &'static str,
    pub new: &'static str,
}

pub const SHELL_OVERRIDE_CSS: &str = r#"  <style id="sd-shell-override">
    html, body {
      background: transparent !important;
      overflow: hidden;
    }
    .iphone-bezel {
      width: 405px !important;
      height: 864px !important;
      padding: 6px !important;
      border-radius: 61px !important;
      background: linear-gradient(145deg, #727680 0%, #31343c 22%, #1b1d22 50%, #424650 78%, #757984 100%) !important;
      box-shadow:
        0 18px 42px -10px rgba(0, 0, 0, 0.56),
        0 0 0 1px rgba(255, 255, 255, 0.32),
        inset 0 1px 0 rgba(255, 255, 255, 0.24),
        inset 0 0 0 1.5px rgba(0, 0, 0, 0.86) !important;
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
      left: 48px;
      right: 48px;
      height: 20px;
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
    #sd-win-controls:hover,
    #sd-win-controls:focus-within {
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
    #sd-win-controls button { transition: background 140ms ease, transform 120ms ease, border-color 140ms ease; }
    #sd-win-controls button:hover { background: rgba(52, 56, 70, 0.96); transform: scale(1.06); }
    #sd-win-controls button:active { transform: scale(0.92); }
    #sd-win-controls button.sd-win-pin-active { background: #0A84FF; border-color: rgba(255,255,255,0.65); box-shadow: 0 0 10px rgba(10,132,255,0.65); }
    #sd-win-controls button.sd-win-close:hover { background: #FF3B30; border-color: #FF3B30; }
    .sd-card-press { transition: transform 140ms cubic-bezier(0.22, 1, 0.36, 1), opacity 140ms ease; }
    .sd-card-press:active { transform: scale(0.975); }
    .sd-dock-run-dot {
      position: absolute;
      bottom: -5px;
      left: 50%;
      transform: translateX(-50%);
      width: 5px;
      height: 5px;
      border-radius: 9999px;
      background: #30D158;
      box-shadow: 0 0 6px rgba(48, 209, 88, 0.85);
      pointer-events: none;
    }
    #sd-sb-rec-pill {
      position: absolute;
      top: 15px;
      left: 22px;
      z-index: 92;
      padding: 2px 8px;
      border-radius: 9999px;
      background: #FF3B30;
      color: #fff;
      font-size: 11px;
      font-weight: 700;
      letter-spacing: 0.02em;
      box-shadow: 0 2px 10px rgba(255, 59, 48, 0.55);
      cursor: pointer;
      display: none;
      align-items: center;
      gap: 4px;
    }
    #sd-sb-rec-pill.is-active { display: inline-flex; }
    @media (prefers-reduced-motion: reduce) {
      *, *::before, *::after {
        animation-duration: 0.01ms !important;
        transition-duration: 0.01ms !important;
      }
    }

    /* Edit Mode Polish: hide widget switcher button & keep dot clear of (-) remove badge */
    body.is-home-editing [data-sd-switch-dev] {
      pointer-events: none !important;
      opacity: 0.35;
    }
    body.is-home-editing #sd-widget-dot {
      transform: translateX(12px);
      transition: transform 180ms ease;
    }
    body.reduce-transparency #sd-win-controls button {
      backdrop-filter: none;
      -webkit-backdrop-filter: none;
      background: rgba(28, 28, 32, 0.96);
    }
    :focus-visible {
      outline: 2px solid rgba(10, 132, 255, 0.72);
      outline-offset: 2px;
    }
    @keyframes sdSpringPop {
      0% { opacity: 0; transform: translate3d(0, 14px, 0) scale(0.94); }
      100% { opacity: 1; transform: translate3d(0, 0, 0) scale(1); }
    }
    .sd-spring-pop {
      animation: sdSpringPop 240ms cubic-bezier(0.22, 1.25, 0.36, 1) both;
    }
    .sd-glass-panel {
      background: var(--menu-bg);
      color: var(--menu-text);
      backdrop-filter: var(--glass-blur);
      -webkit-backdrop-filter: var(--glass-blur);
      border: 0.5px solid var(--glass-rim);
    }
    body.dark-mode .sd-glass-panel {
      box-shadow: 0 24px 60px -12px rgba(0, 0, 0, 0.72), inset 0 1px 0 rgba(255, 255, 255, 0.14);
    }
  </style>"#;

pub const BRIDGE_HOOKS: &str = r#"
    // === Scrcpy Desk v0.3.3 Bridge Hooks into Simulator Scope ===
    window.__sdZoomFactor = (() => {
      try {
        const z = parseFloat(localStorage.getItem('sd_shell_zoom') || '1');
        if (!isNaN(z) && z >= 0.75 && z <= 1.15) return z;
      } catch (_) {}
      return 1;
    })();
    window.__sdSetZoom = (z) => {
      const clamped = Math.max(0.75, Math.min(1.15, Math.round(Number(z || 1) * 20) / 20));
      window.__sdZoomFactor = clamped;
      try { localStorage.setItem('sd_shell_zoom', String(clamped)); } catch (_) {}
      scalePhoneStage();
    };
    window.__sdGetActiveAppId = () => activeAppId;
    window.__sdCloseActiveApp = () => { if (activeAppId) closeActiveApp(); };
    window.__sdOpenSpotlight = () => { if (typeof openSpotlight === 'function') openSpotlight(); };
    window.__sdCloseOverlays = () => {
      try { if (typeof closeSpotlight === 'function') closeSpotlight(true); } catch (_) {}
      try { if (typeof closeControlCenter === 'function') closeControlCenter(); } catch (_) {}
      try { if (typeof closeNotificationCenter === 'function') closeNotificationCenter(); } catch (_) {}
    };
    window.__sdStopRec = () => {
      if (window.SD && window.SD.recording_active && window.SD.selected_serial && window.__sdPost) {
        window.__sdPost({ cmd: 'stop_session', key: window.SD.selected_serial + '::record' });
      }
    };
    if (spotlightInput) {
      spotlightInput.addEventListener('keydown', (ev) => {
        if (ev.key === 'Enter') {
          const firstBtn = spotlightRich.querySelector('button') || document.querySelector('#spotlight-results button');
          if (firstBtn) { ev.preventDefault(); firstBtn.click(); }
        }
      });
    }
    const dragTopEl = document.getElementById('sd-bezel-drag-top');
    if (dragTopEl) {
      dragTopEl.addEventListener('dblclick', (ev) => {
        ev.stopPropagation();
        window.__sdSetZoom(1);
      });
    }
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
    window.__sdGoToPage = (delta) => {
      if (activeAppId || isEditMode) return;
      const navPages = getNavigablePages();
      const idx = Math.max(0, navPages.indexOf(currentPage));
      const next = Math.max(0, Math.min(navPages.length - 1, idx + delta));
      if (next !== idx) goToPage(navPages[next], 0);
    };
    window.__sdSyncStatusNetwork = (dev) => {
      const online = Boolean(dev && dev.state === 'Online');
      const isWifi = Boolean(online && dev.connection === 'Wifi');
      const wifiEl = document.getElementById('sb-wifi');
      const sigEl = document.getElementById('sb-signal');
      const g5El = document.getElementById('sb-5g');
      if (wifiEl) wifiEl.classList.toggle('hidden', !isWifi);
      if (sigEl) sigEl.style.opacity = online ? '1' : '0.35';
      if (g5El) {
        g5El.classList.toggle('hidden', !(online && !isWifi));
        if (online && !isWifi) g5El.textContent = 'USB';
      }
    };
    window.__sdSyncDockBadges = (sessions) => {
      const hasPhys = (sessions || []).some((s) => s.mode === 'Physical' || s.mode === 'Camera');
      const hasVd = (sessions || []).some((s) => s.mode === 'VirtualDisplay');
      const dockEl = document.getElementById('dock-apps');
      if (!dockEl) return;
      dockEl.querySelectorAll('[data-app-id]').forEach((tile) => {
        const aid = tile.dataset.appId;
        const active = (aid === 'mirror' && hasPhys) || (aid === 'vd' && hasVd);
        let dot = tile.querySelector('.sd-dock-run-dot');
        if (active && !dot) {
          dot = document.createElement('span');
          dot.className = 'sd-dock-run-dot';
          tile.style.position = 'relative';
          tile.appendChild(dot);
        } else if (!active && dot) {
          dot.remove();
        }
      });
    };
    window.__sdSyncDynamicIsland = (sessions, recActive) => {
      const recDot = document.getElementById('di-rec-dot');
      const recPill = document.getElementById('sd-sb-rec-pill');
      const transfer = window.SD && window.SD.transfer;
      const hasAny = (sessions && sessions.length > 0) || Boolean(recActive) || Boolean(transfer);
      if (recDot) recDot.classList.toggle('hidden', !recActive);
      if (recPill) recPill.classList.toggle('is-active', Boolean(recActive));
      window.__sdSyncDockBadges(sessions);
      const physRunning = (sessions || []).some((s) => s.mode === 'Physical');
      if (sysState.mirroring !== physRunning) {
        sysState.mirroring = physRunning;
        syncSystemUI();
      }
      if (sysState.screenrec !== Boolean(recActive)) {
        sysState.screenrec = Boolean(recActive);
        syncSystemUI();
      }
      const tEl = document.getElementById('di-timer-dot');
      if (hasAny) {
        const s0 = (sessions || [])[0];
        if (tEl) {
          if (transfer && (!sessions || sessions.length === 0) && !recActive) {
            const pct = transfer.total > 0 ? Math.round((transfer.done / transfer.total) * 100) : 0;
            tEl.textContent = `传输 ${pct}%`;
          } else {
            const fpsPart = s0 && s0.fps ? `${s0.fps} FPS` : `${sessions.length} 屏`;
            tEl.textContent = recActive ? `REC · ${fpsPart}` : (sessions.length > 1 ? `${fpsPart} · ${sessions.length}` : fpsPart);
          }
          tEl.classList.remove('hidden');
        }
        if (typeof refreshDynamicIslandLiveActivity === 'function') refreshDynamicIslandLiveActivity();
        if (diMode === 'idle') setDynamicIslandMode('compact');
      } else if (!isPlaying && !isRecording && !callActive && !swRunning) {
        if (tEl) tEl.classList.add('hidden');
        if (diMode === 'compact' || diMode === 'expanded') setDynamicIslandMode('idle');
      }
    };
    let sdHasSyncedRealNotifs = false;
    window.__sdSyncRealNotifications = (realList) => {
      if (!Array.isArray(realList)) return;
      if (realList.length === 0 && !sdHasSyncedRealNotifs) return;
      if (realList.length > 0) sdHasSyncedRealNotifs = true;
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
      if (/chrome|edge|firefox|browser|openai|chatgpt|claude|gemini|deepseek|deepl|notion|office|wps|docs|drive|mail|calendar|calc|clock|aida|termux|github|clash|v2ray|miui|settings|file|camera|gallery|浏览器|翻译|笔记|文档|工具|计算器|日历|邮箱/.test(s)) return '工具与效率';
      if (/news|toutiao|zhihu|reddit|bbc|cnn|kindle|weread|fanqie|知乎|头条|新闻|阅读|小说/.test(s)) return '阅读与资讯';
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
      const sig = pinned.map((p) => p.package).join(',') + '|' + recent.slice(0, 6).map((r) => r.package).join(',') + '|' + installed.map((a) => a.package + ':' + a.name).join(',') + '|' + hiddenSet.size;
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
"#;

pub const PATCHES: &[Patch] = &[
    Patch {
        label: r#"title"#,
        old: r#"<title>iOS 26 — Liquid Glass 1:1 Simulator</title>"#,
        new: r#"<title>Scrcpy Desk — iOS 26 Liquid Glass</title>"#,
    },
    Patch {
        label: r#"bezel_shell_controls"#,
        old: r#"    <div class="iphone-bezel">"#,
        new: r#"    <div class="iphone-bezel">
      <div id="sd-bezel-drag-top" title="按住拖动手机外壳 · 双击复位 1:1 缩放"></div>
      <button id="sd-sb-rec-pill" type="button" title="录屏中 · 点击停止录屏" onclick="window.__sdStopRec && window.__sdStopRec()"><span style="width:6px;height:6px;border-radius:99px;background:#fff;display:inline-block;"></span>REC</button>
      <div id="sd-win-controls">
        <button id="sd-win-zoom-reset" type="button" class="hidden" style="width:auto;padding:0 7px;font-size:10px;font-weight:600;" title="重置外壳缩放为 100%" onclick="window.__sdSetZoom && window.__sdSetZoom(1)">1:1</button>
        <button id="sd-win-pin" type="button" title="窗口置顶 (Ctrl+Shift+T)" onclick="window.__sdPost && window.__sdPost({cmd:'toggle_always_on_top'})">📌</button>
        <button type="button" title="最小化" onclick="window.__sdPost && window.__sdPost({cmd:'minimize_window'})">—</button>
        <button type="button" class="sd-win-close" title="关闭" onclick="window.__sdPost && window.__sdPost({cmd:'close_window'})">✕</button>
      </div>"#,
    },
    Patch {
        label: r#"always_show_phone_shell"#,
        old: r#"    function scalePhoneStage() {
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
      }"#,
        new: r#"    function scalePhoneStage() {
      const stage = document.getElementById('iphone-stage');
      isMobileFullscreen = false;
      document.body.classList.remove('is-mobile-fullscreen');
      const pad = 14;
      const vw = Math.max(240, window.innerWidth || 428);
      const vh = Math.max(480, window.innerHeight || 888);
      const scaleX = (vw - pad) / 405;
      const scaleY = (vh - pad) / 864;
      const userZoom = Number.isFinite(Number(window.__sdZoomFactor)) ? Number(window.__sdZoomFactor) : 1;
      stageScale = Math.min(1.15, Math.max(0.55, Math.min(1, scaleX, scaleY) * userZoom));
      stage.style.transform = `scale(${stageScale.toFixed(4)})`;
      const zr = document.getElementById('sd-win-zoom-reset');
      if (zr) {
        zr.classList.toggle('hidden', Math.abs(userZoom - 1) < 0.02);
        zr.textContent = Math.round(userZoom * 100) + '%';
      }"#,
    },
    Patch {
        label: r#"hw_action_tooltip"#,
        old: r#"title="操作按钮（长按切换静音）""#,
        new: r#"title="操作按钮（长按截屏 / 短按切换静音）""#,
    },
    Patch {
        label: r#"ALL_APPS"#,
        old: r#"    const ALL_APPS = [
"#,
        new: r#"    const ALL_APPS = [
      { id: 'mirror', name: '投屏', py: 'T', bg: 'linear-gradient(180deg, #38BDF8 0%, #007AFF 100%)', cat: '实用工具', darkStatus: true, actions: ['实体主屏投屏', '停止主屏投屏', '独立虚拟桌面', '打开摄像头', '停止全部投屏'] },
      { id: 'vd', name: '虚拟屏', py: 'X', bg: 'linear-gradient(180deg, #C084FC 0%, #7C3AED 100%)', cat: '实用工具', darkStatus: true, actions: ['打开虚拟桌面', '关闭全部虚拟屏', '虚拟显示器设置'] },
      { id: 'wireless', name: '无线配对', py: 'W', bg: 'linear-gradient(180deg, #34D399 0%, #059669 100%)', cat: '实用工具', darkStatus: true, actions: ['生成配对二维码', 'USB 转无线连接'] },
"#,
    },
    Patch {
        label: r#"OPENABLE_APP_IDS"#,
        old: r#"const OPENABLE_APP_IDS = new Set(['clock', 'messages', 'phone', 'settings', 'files', 'appstore', 'calculator', 'music']);"#,
        new: r#"const OPENABLE_APP_IDS = new Set(['mirror', 'vd', 'wireless', 'camera', 'photos', 'settings', 'files', 'clock', 'calculator', 'music', 'messages', 'phone', 'appstore']);"#,
    },
    Patch {
        label: r#"renderIOSIconSVG"#,
        old: r#"      switch (id) {
"#,
        new: r##"      if (id && id.startsWith('android:')) {
        const pkg = id.slice(8);
        const appMeta = APP_BY_ID[id];
        const ch = (appMeta && appMeta.name ? appMeta.name[0] : 'A').toUpperCase();
        const hasIc = window.SD && window.SD.cached_icons && window.SD.cached_icons.has(pkg);
        const url = `http://scrcpydesk.localhost/icon/${encodeURIComponent(pkg)}.png`;
        if (!hasIc && window.__sdRequestIcon) window.__sdRequestIcon(pkg);
        else if (!hasIc && window.__sdPost) window.__sdPost({ cmd: 'request_app_icon', package: pkg });
        return `${sheen}<img data-android-icon="${pkg.replace(/"/g, '&quot;')}" src="${hasIc ? url : ''}" class="${hasIc ? '' : 'hidden'} relative z-10 w-full h-full object-cover" alt="" onerror="this.classList.add('hidden')"><span class="absolute inset-0 flex items-center justify-center text-white font-semibold text-[22px] ${hasIc ? 'opacity-0' : ''}">${ch}</span>`;
      }
      switch (id) {
        case 'mirror': return `${sheen}<svg class="relative z-10 w-[74%] h-[74%]" viewBox="0 0 48 48" fill="none"><rect x="6" y="10" width="26" height="19" rx="4.5" stroke="#FFF" stroke-width="3.2"/><rect x="26" y="18" width="16" height="22" rx="4" fill="#FFF"/><circle cx="34" cy="36.2" r="1.4" fill="#007AFF"/><path d="M13 35H22" stroke="#FFF" stroke-width="3" stroke-linecap="round"/></svg>`;
        case 'vd': return `${sheen}<svg class="relative z-10 w-[74%] h-[74%]" viewBox="0 0 48 48" fill="none"><rect x="7" y="10" width="24" height="18" rx="4" fill="rgba(255,255,255,0.45)"/><rect x="17" y="18" width="24" height="20" rx="4.5" fill="#FFF"/><circle cx="23" cy="24" r="2" fill="#7C3AED"/><circle cx="29" cy="24" r="2" fill="#C084FC"/></svg>`;
        case 'wireless': return `${sheen}<svg class="relative z-10 w-[76%] h-[76%]" viewBox="0 0 48 48" fill="none"><path d="M10 20.5C17.8 13.5 30.2 13.5 38 20.5" stroke="#FFF" stroke-width="3.4" stroke-linecap="round"/><path d="M15.5 26.5C20.2 22.2 27.8 22.2 32.5 26.5" stroke="#FFF" stroke-width="3.4" stroke-linecap="round"/><circle cx="24" cy="33.5" r="3.2" fill="#FFF"/></svg>`;
"##,
    },
    Patch {
        label: r#"photos_entry"#,
        old: r#"{ id: 'photos', name: '照片', py: 'Z', bg: '#FFFFFF', cat: '娱乐', darkStatus: true, actions: ['最近项目', '个人收藏', '搜索照片'] },"#,
        new: r#"{ id: 'photos', name: '截屏', py: 'J', bg: '#FFFFFF', cat: '实用工具', darkStatus: true, actions: ['立即截屏', '打开截图目录'] },"#,
    },
    Patch {
        label: r#"camera_entry"#,
        old: r#"{ id: 'camera', name: '相机', py: 'X', bg: 'linear-gradient(180deg, #EAEAF0 0%, #B4B8C0 100%)', cat: '娱乐', darkStatus: false, actions: ['自拍', '录制视频', '拍摄人像'] },"#,
        new: r#"{ id: 'camera', name: '摄像头', py: 'S', bg: 'linear-gradient(180deg, #EAEAF0 0%, #B4B8C0 100%)', cat: '实用工具', darkStatus: true, actions: ['立即打开摄像头', '摄像头参数设置'] },"#,
    },
    Patch {
        label: r#"settings_entry"#,
        old: r#"{ id: 'settings', name: '设置', py: 'S', bg: 'linear-gradient(180deg, #E2E4E9 0%, #8E929B 100%)', cat: '实用工具', darkStatus: true, actions: ['无线局域网', '蓝牙', '电池'] },"#,
        new: r#"{ id: 'settings', name: '设置', py: 'S', bg: 'linear-gradient(180deg, #E2E4E9 0%, #8E929B 100%)', cat: '实用工具', darkStatus: true, actions: ['虚拟显示器', '画质与弱网缓冲', '无线调试与配对', '显示与外观'] },"#,
    },
    Patch {
        label: r#"page1Items"#,
        old: r#"    let page1Items = [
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
    ];"#,
        new: r#"    let page1Items = [
      { kind: 'widget', id: 'w-weather', row: 0, col: 0, w: 2, h: 2 },
      { kind: 'app', id: 'wireless', row: 0, col: 2 },
      { kind: 'app', id: 'camera', row: 0, col: 3 },
      { kind: 'app', id: 'photos', row: 1, col: 2 },
      { kind: 'app', id: 'clock', row: 1, col: 3 },
    ];"#,
    },
    Patch {
        label: r#"dockItems"#,
        old: r#"let dockItems = ['phone', 'safari', 'messages', 'music'];"#,
        new: r#"let dockItems = ['mirror', 'vd', 'files', 'settings'];"#,
    },
    Patch {
        label: r#"w-weather -> w-device"#,
        old: r#"      if (activeSubId === 'w-weather') {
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
        `;"#,
        new: r#"      if (activeSubId === 'w-weather') {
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
              <article id="sd-home-device-widget" class="widget-card ios-widget-squircle w-[158px] h-[158px] p-3.5 flex flex-col justify-between cursor-pointer transition-transform duration-150 relative overflow-hidden" style="background: linear-gradient(155deg, #174999 0%, #1F6ED4 52%, #3194EA 100%); box-shadow: 0 14px 28px -8px rgba(0,0,0,0.38), inset 0 1px 0 rgba(255,255,255,0.38), inset 0 0 0 0.5px rgba(255,255,255,0.24);">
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
        `;"#,
    },
    Patch {
        label: r#"openAppMenu"#,
        old: r#"            if (app.id === 'music' && label === '播放 / 暂停') {
              isPlaying = !isPlaying; syncMediaUI();
              showDynamicIslandAlert(TRACKS[trackIdx].title, isPlaying ? '播放中' : '已暂停', '#FA2D48');
            } else if (app.id === 'music' && label === '下一首') {
              trackIdx = (trackIdx + 1) % TRACKS.length; isPlaying = true; syncMediaUI();
              showDynamicIslandAlert(TRACKS[trackIdx].title, '下一首', '#FA2D48');
            } else {
              launchApp(sq, app);
            }"#,
        new: r#"            if (app.androidPkg) {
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
            }"#,
    },
    Patch {
        label: r#"launchApp"#,
        old: r#"    function launchApp(sourceEl, app, opts = {}) {
      if (!app || !OPENABLE_APP_IDS.has(app.id)) return;"#,
        new: r#"    function launchApp(sourceEl, app, opts = {}) {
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
      if (!OPENABLE_APP_IDS.has(app.id)) return;"#,
    },
    Patch {
        label: r#"buildAppUI_settings_and_apps"#,
        old: r#"      if (app.id === 'settings') {"#,
        new: r#"      if (window.SD) window.SD.activeAppRerender = null;
      if (app.id === 'mirror') { window.__renderScrcpyMirror(appContent); return; }
      if (app.id === 'wireless') { window.__renderScrcpyWireless(appContent); return; }
      if (app.id === 'vd') { window.__renderScrcpyVdHub(appContent); return; }
      if (app.id === 'camera') { window.__renderScrcpySettings(appContent, { subpage: 'camera' }); return; }
      if (app.id === 'settings') { window.__renderScrcpySettings(appContent, appOpts); return; }
      if (false && app.id === 'settings') {"#,
    },
    Patch {
        label: r#"buildAppUI_files"#,
        old: r#"      if (app.id === 'files') {"#,
        new: r#"      if (app.id === 'files') { window.__renderScrcpyFiles(appContent); return; }
      if (false && app.id === 'files') {"#,
    },
    Patch {
        label: r#"closeActiveApp"#,
        old: r#"    function closeActiveApp(velY = null, fromDrag = null, velX = 0, onClosed = null) {"#,
        new: r#"    function closeActiveApp(velY = null, fromDrag = null, velX = 0, onClosed = null) {
      if (window.SD) window.SD.activeAppRerender = null;"#,
    },
    Patch {
        label: r#"cc_darkmode_sync"#,
        old: r#"      } else if (k === 'darkmode') {
        sysState.darkmode = !sysState.darkmode;"#,
        new: r#"      } else if (k === 'darkmode') {
        sysState.darkmode = !sysState.darkmode;
        if (window.__sdSaveConfig) window.__sdSaveConfig((c) => { c.theme = sysState.darkmode ? 'Dark' : 'Light'; });"#,
    },
    Patch {
        label: r#"cc_mirroring_sync"#,
        old: r#"      } else if (k === 'mirroring') {
        sysState.mirroring = !sysState.mirroring;"#,
        new: r#"      } else if (k === 'mirroring') {
        sysState.mirroring = !sysState.mirroring;
        if (window.__sdPost) {
          if (sysState.mirroring) window.__sdPost({ cmd: 'start_session', mode: 'Physical' });
          else window.__sdPost({ cmd: 'stop_mode', mode: 'Physical' });
        }"#,
    },
    Patch {
        label: r#"cc_screenrec_start"#,
        old: r#"              sysState.screenrec = true;
              screenRecStartMs = performance.now();
              haptic('medium');
              syncSystemUI();
              if (ccProgress > 0.2) closeControlCenter();
              showDynamicIslandAlert('屏幕录制', '录制中', '#FF453A');"#,
        new: r#"              sysState.screenrec = true;
              screenRecStartMs = performance.now();
              haptic('medium');
              syncSystemUI();
              if (ccProgress > 0.2) closeControlCenter();
              if (window.__sdPost) window.__sdPost({ cmd: 'start_session', mode: 'Physical', record: true });
              showDynamicIslandAlert('屏幕录制', 'MP4 录制中', '#FF453A');"#,
    },
    Patch {
        label: r#"cc_screenrec_stop"#,
        old: r#"          haptic('success');
          showDynamicIslandAlert('屏幕录制已保存', `已存至「照片」(${durStr})`, '#30D158');"#,
        new: r#"          haptic('success');
          if (window.__sdPost && window.SD && window.SD.selected_serial) {
            window.__sdPost({ cmd: 'stop_session', key: window.SD.selected_serial + '::record' });
          }
          showDynamicIslandAlert('屏幕录制已保存', `已保存至截图/录制目录 (${durStr})`, '#30D158');"#,
    },
    Patch {
        label: r#"cc_brightness_sync"#,
        old: r#"      document.getElementById('screen-brightness-overlay').style.opacity = ((100 - brightnessVal) * 0.0068).toFixed(3);"#,
        new: r#"      document.getElementById('screen-brightness-overlay').style.opacity = ((100 - brightnessVal) * 0.0068).toFixed(3);
      if (window.__sdThrottleBrightness) window.__sdThrottleBrightness(Math.round(brightnessVal));"#,
    },
    Patch {
        label: r#"cc_volume_sync"#,
        old: r#"      if (typeof MusicAudioEngine !== 'undefined') MusicAudioEngine.updateVolume();"#,
        new: r#"      if (typeof MusicAudioEngine !== 'undefined') MusicAudioEngine.updateVolume();
      if (window.__sdThrottleVolume) window.__sdThrottleVolume(Math.round(volumeVal));"#,
    },
    Patch {
        label: r#"cc_power_slider_hook"#,
        old: r#"    const powerThumbSpring = bindHorizontalActionSlider('power-slider-thumb', 'power-slider-label', () => {"#,
        new: r#"    const powerThumbSpring = bindHorizontalActionSlider('power-slider-thumb', 'power-slider-label', () => {
      if (window.__sdPost) {
        closeStandalonePowerSheet();
        closeControlCenter();
        window.__sdPost({ cmd: 'close_window' });
        return;
      }"#,
    },
    Patch {
        label: r#"notif_dismiss_sync"#,
        old: r#"          setTimeout(() => {
            notifications = notifications.filter((item) => item.id !== n.id);
            renderNotifications();
          }, 190);"#,
        new: r#"          if (n.realKey && window.__sdPost) window.__sdPost({ cmd: 'dismiss_notification', key: n.realKey });
          setTimeout(() => {
            notifications = notifications.filter((item) => item.id !== n.id);
            renderNotifications();
          }, 190);"#,
    },
    Patch {
        label: r#"notif_swipe_dismiss_sync"#,
        old: r#"            setTimeout(() => {
              notifications = notifications.filter((item) => item.id !== n.id);
              renderNotifications();
            }, 200);"#,
        new: r#"            if (n.realKey && window.__sdPost) window.__sdPost({ cmd: 'dismiss_notification', key: n.realKey });
            setTimeout(() => {
              notifications = notifications.filter((item) => item.id !== n.id);
              renderNotifications();
            }, 200);"#,
    },
    Patch {
        label: r#"notif_click_open_vd"#,
        old: r#"            const openTarget = () => {
              launchApp(rowWrap, app, { fromOverlay: true, returnRadius: 22 });
              closeNotificationCenter();
            };"#,
        new: r#"            const openTarget = () => {
              if (n.androidPkg && window.__sdPost) {
                window.__sdPost({ cmd: 'start_session', mode: 'VirtualDisplay', package: n.androidPkg, app_name: n.title || n.androidPkg });
                closeNotificationCenter();
                return;
              }
              launchApp(rowWrap, app, { fromOverlay: true, returnRadius: 22 });
              closeNotificationCenter();
            };"#,
    },
    Patch {
        label: r#"di_click_device_switcher"#,
        old: r#"      if (diMode === 'compact' && Math.abs(dy) < 10) {
        const primary = getActiveDIActivities()[0];
        if (!primary) {
          diScale.setTarget(1.05);
          setTimeout(() => diScale.setTarget(1), 120);
          return;
        }"#,
        new: r#"      if (diMode === 'idle' && Math.abs(dy) < 10) {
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
        }"#,
    },
    Patch {
        label: r#"pager_pid_var"#,
        old: r#"    // Home Screen Pager + Blank Long-Press Edit Mode + Tap Blank to Exit Edit Mode + Interactive Spotlight Pull
    let blankHoldTimer = null, editBlankDown = false, editBlankStartX = 0, editBlankStartY = 0;"#,
        new: r#"    // Home Screen Pager + Blank Long-Press Edit Mode + Tap Blank to Exit Edit Mode + Interactive Spotlight Pull
    let blankHoldTimer = null, editBlankDown = false, editBlankStartX = 0, editBlankStartY = 0, activeDesktopPid = null;"#,
    },
    Patch {
        label: r#"pager_capture_lock"#,
        old: r#"        // Vertical downward drag on Page 1 / Page 2 -> 1:1 Interactive Spotlight!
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
        } else return;"#,
        new: r#"        // Vertical downward drag on Page 1 / Page 2 -> 1:1 Interactive Spotlight!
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
        } else return;"#,
    },
    Patch {
        label: r#"pager_finish_handlers"#,
        old: r#"    window.addEventListener('pointerup', (e) => {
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
    });"#,
        new: r#"    const finishDesktopSwipe = (e) => {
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
    });"#,
    },
    Patch {
        label: r#"edit_menu_widget_label"#,
        old: r#"{ id: 'w-weather', name: '天气小组件 (2×2)', page: 1, w: 2, h: 2 },"#,
        new: r#"{ id: 'w-weather', name: '投屏预览小组件 (2×2)', page: 1, w: 2, h: 2 },"#,
    },
    Patch {
        label: r#"edit_remove_persist"#,
        old: r#"                if (page === 1) page1Items = page1Items.filter((it) => it.id !== itemId);
                else page2Items = page2Items.filter((it) => it.id !== itemId);"#,
        new: r#"                if (itemId && itemId.startsWith('android:')) {
                  try {
                    const hid = JSON.parse(localStorage.getItem('sd_hidden_home_pkgs') || '[]');
                    const pkg = itemId.slice(8);
                    if (!hid.includes(pkg)) { hid.push(pkg); localStorage.setItem('sd_hidden_home_pkgs', JSON.stringify(hid)); }
                  } catch (_) {}
                }
                if (page === 1) page1Items = page1Items.filter((it) => it.id !== itemId);
                else page2Items = page2Items.filter((it) => it.id !== itemId);"#,
    },
    Patch {
        label: r#"edit_restore_clears_hidden"#,
        old: r#"            page1Items = JSON.parse(JSON.stringify(INITIAL_PAGE1));
            page2Items = JSON.parse(JSON.stringify(INITIAL_PAGE2));
            dockItems = [...INITIAL_DOCK];"#,
        new: r#"            try { localStorage.removeItem('sd_hidden_home_pkgs'); } catch (_) {}
            page1Items = JSON.parse(JSON.stringify(INITIAL_PAGE1));
            page2Items = JSON.parse(JSON.stringify(INITIAL_PAGE2));
            dockItems = [...INITIAL_DOCK];
            lastSyncedAndroidSig = '';
            if (typeof window.__sdSyncAndroidAppsToHome === 'function') window.__sdSyncAndroidAppsToHome();"#,
    },
    Patch {
        label: r#"nc_clear_all_backend"#,
        old: r#"        setTimeout(() => {
          if (ncNotifHeader) { ncNotifHeader.style.transition = ''; ncNotifHeader.style.opacity = ''; }
          notifications = [];"#,
        new: r#"        if (window.__sdPost) window.__sdPost({ cmd: 'clear_notifications' });
        setTimeout(() => {
          if (ncNotifHeader) { ncNotifHeader.style.transition = ''; ncNotifHeader.style.opacity = ''; }
          notifications = [];"#,
    },
    Patch {
        label: r#"cc_orientation_rotate"#,
        old: r#"      } else if (k === 'orientation') {
        sysState.orientation = !sysState.orientation;
        triggerOnceAnim(svg, 'cc-anim-spin', 480);
        showDynamicIslandAlert('竖排方向锁定', sysState.orientation ? '开启' : '关闭', '#FF453A');"#,
        new: r#"      } else if (k === 'orientation') {
        sysState.orientation = !sysState.orientation;
        triggerOnceAnim(svg, 'cc-anim-spin', 480);
        if (window.__sdPost) window.__sdPost({ cmd: 'send_key', action: 'rotate' });
        showDynamicIslandAlert('手机屏幕旋转', sysState.orientation ? '已触发旋转' : '已切换方向', '#FF9F0A');"#,
    },
    Patch {
        label: r#"hw_power_real_device"#,
        old: r#"    hwPower.addEventListener('click', () => {
      if (hwPowerLong) return;
      if (isPoweredOff) { rebootPhone(); return; }
      if (siriOverlay.classList.contains('is-open')) { closeSiriOverlay(); return; }
      if (powerSheet.classList.contains('is-open')) { closeStandalonePowerSheet(); return; }
      if (isScreenAsleep) wakeScreenFromSleep();
      else sleepScreen();
    });"#,
        new: r#"    hwPower.addEventListener('click', () => {
      if (hwPowerLong) return;
      if (window.__sdPost && window.SD && (window.SD.devices || []).some((d) => d.state === 'Online')) {
        haptic('medium');
        window.__sdPost({ cmd: 'send_key', action: 'power' });
        showDynamicIslandAlert('电源键', '已发送至 Android 设备', '#0A84FF');
        return;
      }
      if (isPoweredOff) { rebootPhone(); return; }
      if (siriOverlay.classList.contains('is-open')) { closeSiriOverlay(); return; }
      if (powerSheet.classList.contains('is-open')) { closeStandalonePowerSheet(); return; }
      if (isScreenAsleep) wakeScreenFromSleep();
      else sleepScreen();
    });"#,
    },
    Patch {
        label: r#"hw_action_screenshot"#,
        old: r#"      actionHoldTimer = setTimeout(() => {
        actionTriggered = true;
        diScale.setTarget(1);
        haptic('heavy');
        toggleSystemKey('silent');
      }, 360);"#,
        new: r#"      actionHoldTimer = setTimeout(() => {
        actionTriggered = true;
        diScale.setTarget(1);
        haptic('heavy');
        if (window.__sdPost && window.SD && (window.SD.devices || []).some((d) => d.state === 'Online')) {
          window.__sdPost({ cmd: 'take_screenshot' });
          showDynamicIslandAlert('快捷截屏', '正在截取手机画面', '#30D158');
        } else {
          toggleSystemKey('silent');
        }
      }, 360);"#,
    },
    Patch {
        label: r#"di_mirror_activity"#,
        old: r#"    function getActiveDIActivities() {
      const list = [];
      if (activeCallState.active) list.push('call');"#,
        new: r#"    function getActiveDIActivities() {
      const list = [];
      if (window.SD && Array.isArray(window.SD.active_sessions) && window.SD.active_sessions.length > 0) list.push('mirror');
      if (activeCallState.active) list.push('call');"#,
    },
    Patch {
        label: r#"di_expanded_mirror_ui"#,
        old: r#"      } else if (kind === 'rec') {"#,
        new: r#"      } else if (kind === 'mirror') {
        const sess = (window.SD && window.SD.active_sessions) || [];
        const s0 = sess[0];
        const fpsTxt = s0 && s0.fps ? `${s0.fps} FPS` : '实时连接';
        diExpandedAlt.innerHTML = `
          <div class="flex items-center justify-between gap-2">
            <div class="flex items-center gap-2.5 min-w-0">
              <span class="w-10 h-10 rounded-full bg-[#30D158]/20 text-[#30D158] flex items-center justify-center shrink-0">
                <span class="w-3 h-3 rounded-full bg-[#30D158] animate-pulse"></span>
              </span>
              <div class="min-w-0">
                <p class="text-[14px] font-bold text-white truncate">${s0 ? s0.label : '投屏运行中'}</p>
                <p class="text-[11.5px] text-white/70 tabular-nums">${sess.length} 个活跃窗口 · ${fpsTxt}</p>
              </div>
            </div>
            <button type="button" data-di-alt="sd-open-mirror" class="px-2.5 py-1.5 rounded-full bg-white/15 text-[11.5px] font-medium text-white shrink-0 active:scale-95">控制台</button>
          </div>
          ${sess.length > 1 ? `<div class="flex items-center gap-1.5 pt-1.5 overflow-x-auto no-scrollbar">${sess.slice(0, 3).map((s, i) => `<button type="button" data-di-alt="sd-focus-${i}" class="px-2.5 py-1 rounded-full bg-white/12 text-[11px] text-white/90 truncate max-w-[104px] active:scale-95">${String(s.label || '窗口').replace(/</g, '&lt;')}</button>`).join('')}</div>` : ''}
          <div class="flex items-center justify-between gap-1.5 pt-2">
            <button type="button" data-di-alt="sd-focus-0" class="flex-1 py-1.5 rounded-full bg-[#0A84FF] text-white text-[11.5px] font-semibold active:scale-95">前置</button>
            <button type="button" data-di-alt="sd-mute" class="px-2.5 py-1.5 rounded-full bg-white/15 text-white text-[11.5px] font-medium active:scale-95" title="手机静音">🔇</button>
            <button type="button" data-di-alt="sd-play" class="px-2.5 py-1.5 rounded-full bg-white/15 text-white text-[11.5px] font-medium active:scale-95" title="播放/暂停">⏯</button>
            <button type="button" data-di-alt="sd-shot" class="px-2.5 py-1.5 rounded-full bg-white/15 text-white text-[11.5px] font-medium active:scale-95">截屏</button>
            <button type="button" data-di-alt="sd-stop-all" class="px-2.5 py-1.5 rounded-full bg-[#FF3B30]/85 text-white text-[11.5px] font-semibold active:scale-95">全停</button>
          </div>
        `;
      } else if (kind === 'rec') {"#,
    },
    Patch {
        label: r#"di_expanded_mirror_actions"#,
        old: r#"          if (a === 'collapse') setDynamicIslandMode('compact');"#,
        new: r#"          if (a === 'collapse') setDynamicIslandMode('compact');
          else if (a === 'sd-open-mirror') { closeOverlaysForDILaunch(); if (window.__sdOpenApp) window.__sdOpenApp('mirror'); setDynamicIslandMode('compact'); }
          else if (a && a.startsWith('sd-focus-')) { const idx = Number(a.slice(9)) || 0; const s = window.SD && window.SD.active_sessions && window.SD.active_sessions[idx]; if (s && window.__sdPost) window.__sdPost({ cmd: 'focus_session', key: s.key }); setDynamicIslandMode('compact'); }
          else if (a === 'sd-mute') { if (window.__sdPost) window.__sdPost({ cmd: 'send_key', action: 'mute' }); }
          else if (a === 'sd-play') { if (window.__sdPost) window.__sdPost({ cmd: 'send_key', action: 'media_play_pause' }); }
          else if (a === 'sd-shot') { if (window.__sdPost) window.__sdPost({ cmd: 'take_screenshot' }); setDynamicIslandMode('compact'); }
          else if (a === 'sd-stop-all') { if (window.__sdPost) window.__sdPost({ cmd: 'stop_all_sessions' }); setDynamicIslandMode('idle'); }"#,
    },
    Patch {
        label: r#"spotlight_recent_persist_load"#,
        old: r#"    let spotlightRecent = ['128*6', '深色模式', '林远', '天气'];"#,
        new: r#"    let spotlightRecent = (() => {
      try {
        const saved = JSON.parse(localStorage.getItem('sd_spotlight_recent') || 'null');
        if (Array.isArray(saved) && saved.length) return saved.slice(0, 8);
      } catch (_) {}
      return ['投屏', '虚拟屏', '弱网缓冲', '无线配对'];
    })();"#,
    },
    Patch {
        label: r#"spotlight_recent_persist_clear"#,
        old: r#"          const clrBtn = document.getElementById('spot-clear-rec');
          if (clrBtn) clrBtn.addEventListener('click', (e) => { e.stopPropagation(); spotlightRecent = []; renderSpotlight(''); });"#,
        new: r#"          const clrBtn = document.getElementById('spot-clear-rec');
          if (clrBtn) clrBtn.addEventListener('click', (e) => { e.stopPropagation(); spotlightRecent = []; try { localStorage.setItem('sd_spotlight_recent', '[]'); } catch (_) {} renderSpotlight(''); });"#,
    },
    Patch {
        label: r#"spotlight_scrcpy_shortcuts"#,
        old: r#"        // 3. Contacts Match!"#,
        new: r#"        // 2b. Scrcpy Desk Quick Actions & Settings Deep Links!
        const sdQuickLinks = [
          { name: '启动实体主屏投屏', kw: '投屏 实体主屏 mirror screen', run: () => window.__sdPost && window.__sdPost({ cmd: 'start_session', mode: 'Physical' }) },
          { name: '新建独立虚拟桌面', kw: '虚拟屏 虚拟桌面 vd virtual', run: () => window.__sdPost && window.__sdPost({ cmd: 'start_session', mode: 'VirtualDisplay' }) },
          { name: '立即截取手机屏幕', kw: '截屏 截图 screenshot', run: () => window.__sdPost && window.__sdPost({ cmd: 'take_screenshot' }) },
          { name: '打开无线扫码配对', kw: '无线 wifi 二维码 qr 配对', run: () => window.__sdOpenApp && window.__sdOpenApp('wireless') },
          { name: '画质与弱网缓冲设置', kw: '画质 码率 弱网 缓冲 延迟 帧率 fps', run: () => window.__sdOpenSettingsSubpage && window.__sdOpenSettingsSubpage('video') },
          { name: '虚拟显示器分辨率设置', kw: '分辨率 dpi 虚拟显示器', run: () => window.__sdOpenSettingsSubpage && window.__sdOpenSettingsSubpage('vd') },
          { name: '重启 ADB 后台服务', kw: '重启 adb 刷新', run: () => window.__sdPost && window.__sdPost({ cmd: 'restart_adb' }) },
          { name: '切换已连接设备', kw: '切换设备 多设备 usb', run: () => window.__sdOpenDeviceSwitcher && window.__sdOpenDeviceSwitcher() },
          { name: '打开手机文件管理器', kw: '文件 传输 下载 上传 files', run: () => window.__sdOpenApp && window.__sdOpenApp('files') },
          { name: '切换主窗口置顶', kw: '置顶 always on top pin 窗口', run: () => window.__sdPost && window.__sdPost({ cmd: 'toggle_always_on_top' }) },
          { name: '手机静音 / 取消静音', kw: '静音 音量 mute sound', run: () => window.__sdPost && window.__sdPost({ cmd: 'send_key', action: 'mute' }) },
          { name: '查看桌面快捷键速查', kw: '快捷键 帮助 help shortcuts', run: () => window.__sdOpenShortcutsModal && window.__sdOpenShortcutsModal() },
        ].filter((item) => item.name.toLowerCase().includes(ql) || item.kw.toLowerCase().includes(ql));
        sdQuickLinks.slice(0, 4).forEach((item) => {
          const row = document.createElement('button');
          row.type = 'button';
          row.className = 'lg-glass w-full rounded-[18px] px-3.5 py-2.5 flex items-center justify-between text-white active:scale-[0.98]';
          row.innerHTML = `<span class="flex items-center gap-2.5 text-[14px] font-medium"><span>⚡</span><span>${item.name}</span></span><span class="text-[12px] text-[#5AC8FA] font-semibold">执行 ›</span>`;
          row.addEventListener('click', (e) => {
            e.stopPropagation();
            if (!spotlightRecent.includes(raw)) {
              spotlightRecent = [raw, ...spotlightRecent].slice(0, 8);
              try { localStorage.setItem('sd_spotlight_recent', JSON.stringify(spotlightRecent)); } catch (_) {}
            }
            closeSpotlight(true);
            item.run();
          });
          spotlightRich.appendChild(row);
        });

        // 3. Contacts Match!"#,
    },
];
