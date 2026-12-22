'use strict';

const styles = require('./styles');

const CATEGORIES = ['通用', '游戏', '日常', '图色', '工具'];

function esc(value) {
  return String(value === null || value === undefined ? '' : value).replace(/[&<>"']/g, (ch) => ({
    '&': '&amp;',
    '<': '&lt;',
    '>': '&gt;',
    '"': '&quot;',
    "'": '&#39;',
  })[ch]);
}

function fmtSize(bytes) {
  const n = Number(bytes) || 0;
  if (n < 1024) return `${n}\u00a0B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)}\u00a0KB`;
  return `${(n / (1024 * 1024)).toFixed(2)}\u00a0MB`;
}

function fmtTime(ts) {
  const date = new Date((Number(ts) || 0) * 1000);
  const parts = new Intl.DateTimeFormat('zh-CN', {
    timeZone: 'Asia/Shanghai',
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23',
  }).formatToParts(date);
  const pick = (type) => (parts.find((p) => p.type === type) || {}).value || '';
  return `${pick('year')}-${pick('month')}-${pick('day')} ${pick('hour')}:${pick('minute')}`;
}

function timeEl(ts) {
  return `<time data-ts="${esc(ts)}">${esc(fmtTime(ts))}</time>`;
}

function numEl(value) {
  return `<span data-num="${esc(value)}">${esc(value)}</span>`;
}

function csrfInput(csrf) {
  return `<input type="hidden" name="csrf_token" value="${esc(csrf)}">`;
}

function navLink(href, label, active, key) {
  return `<a href="${href}"${active === key ? ' aria-current="page"' : ''}>${label}</a>`;
}

function layout({ title, active, me, csrf, flashes, content }) {
  const flashList = flashes || [];
  const flashHtml = flashList.length
    ? `<div class="flash-stack" aria-live="polite">
        ${flashList
    .map(
      (f) =>
        `<div class="flash flash-${esc(f.cat)}" role="${f.cat === 'error' ? 'alert' : 'status'}">${esc(f.message)}</div>`
    )
    .join('\n        ')}
      </div>`
    : '';

  const isAdmin = Boolean(me && me.role === 'admin');

  const authArea = me
    ? `<a class="btn btn-sm" href="/account"${active === 'account' ? ' aria-current="page"' : ''}>
            <span translate="no">${esc(me.username)}</span>
          </a>
          <form method="post" action="/logout" style="margin:0;">
            ${csrfInput(csrf)}
            <button class="btn btn-sm btn-ghost" type="submit" data-loading="退出中…">退出</button>
          </form>`
    : `<a class="btn btn-sm btn-primary" href="/login">登录 / 注册</a>`;

  const cmdkAccount = me
    ? `<a class="cmdk-item" href="/account"><span>账号设置（改密 / 注销）</span><span class="muted" translate="no">/account</span></a>
      ${isAdmin ? `<a class="cmdk-item" href="/admin"><span>管理后台（APK / 扩展 / 令牌）</span><span class="muted" translate="no">/admin</span></a>` : ''}`
    : `<a class="cmdk-item" href="/login"><span>登录 / 注册账号</span><span class="muted" translate="no">/login</span></a>`;

  return `<!doctype html>
<html lang="zh-CN" data-theme="light">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
  <meta name="theme-color" content="#ffffff" id="metaThemeColor">
  <title>${esc(title)}</title>
  <script>
    (function () {
      try {
        var saved = localStorage.getItem('autolua-theme');
        var theme = (saved === 'dark' || saved === 'light')
          ? saved
          : (window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
        document.documentElement.setAttribute('data-theme', theme);
        document.documentElement.style.colorScheme = theme;
        var meta = document.getElementById('metaThemeColor');
        if (meta) meta.setAttribute('content', theme === 'dark' ? '#0a0a0b' : '#ffffff');
      } catch (e) {}
    })();
  </script>
  <style>${styles}</style>
</head>
<body>
  <a class="skip-link" href="#main-content">跳至正文</a>

  <header class="nav">
    <div class="container nav-inner">
      <div class="nav-left">
        <a class="brand" href="/" translate="no">
          <span class="brand-mark" aria-hidden="true">A</span>
          <span>AutoLua</span>
        </a>
        <nav class="nav-links" aria-label="主导航">
          ${navLink('/', '介绍', active, 'index')}
          ${navLink('/scripts', '脚本广场', active, 'scripts')}
          ${navLink('/extensions', '扩展资源', active, 'extensions')}
          ${navLink('/guestbook', '留言板', active, 'guestbook')}
          ${isAdmin ? navLink('/admin', '管理后台', active, 'admin') : ''}
        </nav>
      </div>

      <div class="nav-right">
        <button type="button" class="search-trigger" id="openCmdk" aria-label="打开快捷搜索">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>
          <span class="search-label">搜索…</span>
          <span class="kbd" translate="no">Ctrl&nbsp;K</span>
        </button>

        <button type="button" class="icon-btn" id="themeToggle" aria-label="切换明暗主题" title="切换明暗主题">
          <svg class="icon-sun" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/></svg>
          <svg class="icon-moon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>
        </button>

        ${authArea}
      </div>
    </div>
  </header>

  <main id="main-content" class="container">
    ${flashHtml}
    ${content}
  </main>

  <footer class="footer">
    <div class="container row" style="align-items:center;">
      <span translate="no">AutoLua · Android Lua 自动化与分发平台</span>
      <nav class="footer-links" aria-label="页脚链接">
        <a href="/">介绍</a>
        <a href="/scripts">脚本广场</a>
        <a href="/extensions">扩展资源</a>
        <a href="/guestbook">留言板</a>
        <a href="/api/v1/latest-apk" target="_blank" rel="noopener">JSON&nbsp;API</a>
      </nav>
    </div>
  </footer>

  <dialog id="cmdkDialog" aria-label="快捷搜索与页面跳转">
    <form class="cmdk-head" method="get" action="/scripts">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" style="color:var(--muted); flex-shrink:0;" aria-hidden="true"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>
      <label for="cmdkInput" style="position:absolute; width:1px; height:1px; overflow:hidden; clip:rect(0,0,0,0);">搜索脚本关键词</label>
      <input type="search" id="cmdkInput" name="q" placeholder="搜索脚本名称、简介或作者…" autocomplete="off">
      <button type="button" class="btn btn-sm btn-ghost" id="closeCmdk" aria-label="关闭搜索">ESC</button>
    </form>
    <div class="cmdk-list">
      <a class="cmdk-item" href="/"><span>软件介绍与最新 APK</span><span class="muted" translate="no">/</span></a>
      <a class="cmdk-item" href="/scripts"><span>脚本广场（浏览 / 发布 .zip）</span><span class="muted" translate="no">/scripts</span></a>
      <a class="cmdk-item" href="/extensions"><span>扩展资源与软件拉取接口</span><span class="muted" translate="no">/extensions</span></a>
      <a class="cmdk-item" href="/guestbook"><span>匿名留言板</span><span class="muted" translate="no">/guestbook</span></a>
      ${cmdkAccount}
    </div>
  </dialog>

  <dialog id="confirmDialog" aria-labelledby="confirmTitle" aria-describedby="confirmBody">
    <div class="dialog-body">
      <h3 id="confirmTitle" style="margin:0 0 8px;">确认执行该操作？</h3>
      <p id="confirmBody" class="muted" style="margin:0;">此操作不可撤销。</p>
    </div>
    <div class="dialog-foot">
      <button type="button" class="btn btn-sm" id="confirmCancel">取消</button>
      <button type="button" class="btn btn-sm btn-danger" id="confirmOk">确认删除</button>
    </div>
  </dialog>

  <div id="liveAnnouncer" aria-live="polite" style="position:absolute; width:1px; height:1px; overflow:hidden; clip:rect(0,0,0,0);"></div>

  <script>
    (function () {
      var announcer = document.getElementById('liveAnnouncer');
      function announce(msg) {
        if (announcer) announcer.textContent = msg;
      }

      var themeToggle = document.getElementById('themeToggle');
      if (themeToggle) {
        themeToggle.addEventListener('click', function () {
          var cur = document.documentElement.getAttribute('data-theme') === 'dark' ? 'dark' : 'light';
          var next = cur === 'dark' ? 'light' : 'dark';
          document.documentElement.setAttribute('data-theme', next);
          document.documentElement.style.colorScheme = next;
          var meta = document.getElementById('metaThemeColor');
          if (meta) meta.setAttribute('content', next === 'dark' ? '#0a0a0b' : '#ffffff');
          try { localStorage.setItem('autolua-theme', next); } catch (e) {}
          announce(next === 'dark' ? '已切换为深色主题' : '已切换为浅色主题');
        });
      }

      var cmdk = document.getElementById('cmdkDialog');
      var openCmdk = document.getElementById('openCmdk');
      var closeCmdk = document.getElementById('closeCmdk');
      var cmdkInput = document.getElementById('cmdkInput');

      function showCmdk() {
        if (!cmdk || cmdk.open) return;
        cmdk.showModal();
        if (cmdkInput) cmdkInput.focus();
      }
      if (openCmdk) openCmdk.addEventListener('click', showCmdk);
      if (closeCmdk && cmdk) closeCmdk.addEventListener('click', function () { cmdk.close(); });
      if (cmdk) {
        cmdk.addEventListener('click', function (e) {
          if (e.target === cmdk) cmdk.close();
        });
      }
      document.addEventListener('keydown', function (e) {
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
          e.preventDefault();
          if (cmdk && cmdk.open) cmdk.close(); else showCmdk();
        }
      });

      var confirmDlg = document.getElementById('confirmDialog');
      var confirmTitle = document.getElementById('confirmTitle');
      var confirmBody = document.getElementById('confirmBody');
      var confirmOk = document.getElementById('confirmOk');
      var confirmCancel = document.getElementById('confirmCancel');
      var pendingForm = null;

      if (confirmDlg) {
        document.querySelectorAll('form[data-confirm-title]').forEach(function (form) {
          form.addEventListener('submit', function (e) {
            if (form.dataset.confirmed === '1') return;
            e.preventDefault();
            pendingForm = form;
            confirmTitle.textContent = form.dataset.confirmTitle || '确认执行此操作？';
            confirmBody.textContent = form.dataset.confirmBody || '删除后无法恢复，请确认是否继续。';
            confirmOk.textContent = form.dataset.confirmOk || '确认删除';
            confirmDlg.showModal();
          });
        });
        confirmCancel.addEventListener('click', function () {
          pendingForm = null;
          confirmDlg.close();
        });
        confirmOk.addEventListener('click', function () {
          if (pendingForm) {
            pendingForm.dataset.confirmed = '1';
            var f = pendingForm;
            pendingForm = null;
            confirmDlg.close();
            f.requestSubmit ? f.requestSubmit() : f.submit();
          }
        });
        confirmDlg.addEventListener('click', function (e) {
          if (e.target === confirmDlg) { pendingForm = null; confirmDlg.close(); }
        });
      }

      document.querySelectorAll('[data-copy]').forEach(function (btn) {
        btn.addEventListener('click', function () {
          var text = btn.getAttribute('data-copy');
          if (!text || !navigator.clipboard) return;
          navigator.clipboard.writeText(text).then(function () {
            var old = btn.textContent;
            btn.textContent = '已复制';
            announce('已复制到剪贴板');
            setTimeout(function () { btn.textContent = old; }, 1400);
          });
        });
      });

      var dirtyForms = new Set();
      document.querySelectorAll('form[data-warn-unsaved]').forEach(function (form) {
        form.addEventListener('input', function () { dirtyForms.add(form); });
        form.addEventListener('change', function () { dirtyForms.add(form); });
        form.addEventListener('submit', function () { dirtyForms.delete(form); });
      });
      window.addEventListener('beforeunload', function (e) {
        if (dirtyForms.size > 0) {
          e.preventDefault();
          e.returnValue = '';
        }
      });

      document.querySelectorAll('form').forEach(function (form) {
        form.addEventListener('submit', function () {
          if (form.dataset.confirmTitle && form.dataset.confirmed !== '1') return;
          var btn = form.querySelector('button[type="submit"][data-loading]');
          if (btn) {
            btn.disabled = true;
            btn.textContent = btn.getAttribute('data-loading');
          }
        });
      });

      try {
        var dtf = new Intl.DateTimeFormat(navigator.language || 'zh-CN', {
          year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit'
        });
        document.querySelectorAll('time[data-ts]').forEach(function (el) {
          var ts = Number(el.getAttribute('data-ts'));
          if (ts > 0) el.textContent = dtf.format(new Date(ts * 1000));
        });
        var nf = new Intl.NumberFormat(navigator.language || 'zh-CN');
        document.querySelectorAll('[data-num]').forEach(function (el) {
          var n = Number(el.getAttribute('data-num'));
          if (!Number.isNaN(n)) el.textContent = nf.format(n);
        });
      } catch (e) {}
    })();
  </script>
</body>
</html>`;
}

function indexPage({ me, csrf, flashes, latestApk, stats, urlRoot }) {
  const isAdmin = Boolean(me && me.role === 'admin');
  const base = esc(urlRoot);

  const heroActions = latestApk
    ? `<a class="btn btn-primary" href="/download/apk/${esc(latestApk.id)}">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>
        下载 <span translate="no">v${esc(latestApk.version)}</span>（<span translate="no">${esc(latestApk.abi)}</span>）
      </a>`
    : `<a class="btn btn-primary" href="${isAdmin ? '/admin?tab=apks' : '/login'}">
        上传首个 APK
      </a>`;

  const latestSection = latestApk
    ? `<section aria-labelledby="latest-apk-heading" style="margin-top:28px;">
  <div class="card">
    <div class="row" style="align-items:center;">
      <div class="grow">
        <div style="display:flex; gap:8px; align-items:center; flex-wrap:wrap;">
          <h3 id="latest-apk-heading" style="margin:0;">当前最新版本 · <span translate="no">v${esc(latestApk.version)}</span></h3>
          <span class="badge badge-accent" translate="no">${esc(latestApk.abi)}</span>
          <span class="badge tabular">${esc(fmtSize(latestApk.sizeBytes))}</span>
        </div>
        ${latestApk.changelog ? `<p class="muted" style="margin:8px 0 0; white-space:pre-wrap;">${esc(latestApk.changelog)}</p>` : ''}
        <div class="meta">
          <span>发布时间：${timeEl(latestApk.createdAt)}</span>
          <span>下载次数：${numEl(latestApk.downloads)}</span>
        </div>
        <div class="muted mono" style="margin-top:6px;" translate="no">SHA-256: ${esc(latestApk.sha256)}</div>
      </div>
      <a class="btn btn-primary" href="/download/apk/${esc(latestApk.id)}">立即下载 APK</a>
    </div>
  </div>
</section>`
    : '';

  const content = `<section class="hero">
  <h1 class="hero-title" translate="no">AutoLua</h1>
  <p class="hero-lead">
    面向 Android 的轻量级 Lua 自动化与图色脚本引擎。支持无障碍、Shizuku 与 Root 多通道执行，内置多尺度找图、定时启停闭环与 MCP 远程调试。
  </p>

  <div class="actions actions-center">
    ${heroActions}
    <a class="btn" href="/scripts">浏览脚本广场</a>
    <a class="btn" href="/extensions">查看扩展资源</a>
  </div>

  <div class="cmd-pill">
    <span class="cmd-pill-text" translate="no">curl -sL ${base}api/v1/latest-apk</span>
    <button type="button" class="btn btn-sm" data-copy="curl -sL ${base}api/v1/latest-apk">复制命令</button>
  </div>

  <div class="stat-row">
    <span class="stat-pill">最新版本 <strong translate="no">${latestApk ? `v${esc(latestApk.version)}` : '待发布'}</strong></span>
    <span class="stat-pill">APK 存档 <strong data-num="${esc(stats.apks)}">${esc(stats.apks)}</strong></span>
    <span class="stat-pill">已发布脚本 <strong data-num="${esc(stats.scripts)}">${esc(stats.scripts)}</strong></span>
    <span class="stat-pill">扩展资源 <strong data-num="${esc(stats.extensions)}">${esc(stats.extensions)}</strong></span>
    <span class="stat-pill">留言反馈 <strong data-num="${esc(stats.guestbook)}">${esc(stats.guestbook)}</strong></span>
  </div>
</section>

<section aria-labelledby="features-heading">
  <h2 id="features-heading">核心能力</h2>
  <div class="grid-3">
    <article class="card card-hover">
      <h3>原生图色与多尺度找图</h3>
      <p class="muted" style="margin:0;">基于 Native C++ / OpenCV 的区域找图、多分辨率自适应匹配与多点找色，帧缓冲复用有效降低 GC 与内存波动。</p>
    </article>

    <article class="card card-hover">
      <h3>多通道拟人化触控</h3>
      <p class="muted" style="margin:0;">支持无障碍服务、Shizuku 与常驻 Root Shell 通道；内置贝塞尔滑动、随机偏移点击与中文/Emoji 文本输入。</p>
    </article>

    <article class="card card-hover">
      <h3>定时启停与安全护栏</h3>
      <p class="muted" style="margin:0;">支持 5 段 Cron 定时启动、定时停止、最长运行时长保护与重启自恢复；配备电量温度保护与音量下键急停。</p>
    </article>

    <article class="card card-hover">
      <h3>持久化日志与 MCP 调试</h3>
      <p class="muted" style="margin:0;">运行日志与调度事件自动落盘并滚动裁剪；内置 Workbench MCP 接口，支持读取资源、查日志与 REPL 实时调试。</p>
    </article>

    <article class="card card-hover">
      <h3>脚本广场与扩展直拉</h3>
      <p class="muted" style="margin:0;">注册账号即可发布、更新或删除自己的 <code>.zip</code> 脚本；扩展资源提供固定下载路径与 SHA-256 校验供客户端直接拉取。</p>
    </article>

    <article class="card card-hover">
      <h3>自托管后台与 API 闭环</h3>
      <p class="muted" style="margin:0;">单进程部署与内置数据存储；既支持浏览器后台一键更新版本，也支持通过 API 令牌完成自动化上传与清理。</p>
    </article>
  </div>
</section>

<section aria-labelledby="quickstart-heading">
  <h2 id="quickstart-heading">使用说明与客户端接口</h2>
  <div class="grid-2">
    <div class="card">
      <h3>快速上手</h3>
      <ol style="margin:10px 0 0; padding-left:20px; color:var(--muted); font-size:13.5px; line-height:1.85;">
        <li>下载并安装最新 <strong style="color:var(--fg);">arm64-v8a Release APK</strong>，按需开启无障碍或 Shizuku 权限。</li>
        <li>在 <a href="/scripts" style="text-decoration:underline; color:var(--fg);">脚本广场</a> 获取或发布 <code>.zip</code> 脚本包，随时可更新版本或删除。</li>
        <li>软件内部直接请求 <a href="/extensions" style="text-decoration:underline; color:var(--fg);">扩展资源</a> 接口即可拉取词库、模型或依赖文件。</li>
        <li>欢迎在 <a href="/guestbook" style="text-decoration:underline; color:var(--fg);">留言板</a> 匿名反馈问题或提交功能建议。</li>
      </ol>
    </div>

    <div class="card">
      <h3>客户端拉取 API</h3>
      <p class="muted" style="margin:4px 0 0;">以下公开接口均返回标准 JSON，无需登录即可在客户端集成：</p>
      <div class="code-card">
        <div class="code-card-head">
          <span translate="no">HTTP · JSON</span>
          <button type="button" class="btn btn-sm" data-copy="GET ${base}api/v1/latest-apk&#10;GET ${base}api/v1/scripts&#10;GET ${base}api/v1/extensions">复制接口</button>
        </div>
        <pre translate="no">GET ${base}api/v1/latest-apk
GET ${base}api/v1/scripts
GET ${base}api/v1/extensions
GET ${base}api/v1/extensions/&lt;slug&gt;/download</pre>
      </div>
    </div>
  </div>
</section>

${latestSection}`;

  return layout({
    title: 'AutoLua — 面向 Android 的极简 Lua 自动化平台',
    active: 'index',
    me,
    csrf,
    flashes,
    content,
  });
}

function scriptsPage({ me, csrf, flashes, scripts, q, activeCategory, categories }) {
  const cats = categories || CATEGORIES;
  const catTabs = `<a class="tab" href="/scripts${q ? `?q=${encodeURIComponent(q)}` : ''}"${!activeCategory ? ' aria-current="page"' : ''}>全部</a>
  ${cats
    .map((cat) => {
      const params = new URLSearchParams();
      params.set('category', cat);
      if (q) params.set('q', q);
      return `<a class="tab" href="/scripts?${params.toString()}"${activeCategory === cat ? ' aria-current="page"' : ''}>${esc(cat)}</a>`;
    })
    .join('\n    ')}`;

  const publishBlock = me
    ? `<details class="card" style="margin-bottom:20px;">
  <summary style="cursor:pointer; font-weight:600;">发布新 ZIP 脚本</summary>
  <form method="post" action="/scripts" enctype="multipart/form-data" data-warn-unsaved style="margin-top:14px;">
    ${csrfInput(csrf)}
    <div class="grid-2">
      <div class="field" style="margin-top:0;">
        <label for="sName">脚本名称</label>
        <input type="text" id="sName" name="name" required maxlength="60" placeholder="例如：每日自动签到…" autocomplete="off">
      </div>
      <div class="field" style="margin-top:0;">
        <label for="sVersion">版本号</label>
        <input type="text" id="sVersion" name="version" value="1.0.0" maxlength="24" spellcheck="false" autocomplete="off" placeholder="例如：1.0.0…">
      </div>
    </div>
    <div class="grid-2" style="margin-top:14px;">
      <div class="field" style="margin-top:0;">
        <label for="sCategory">分类</label>
        <select id="sCategory" name="category">
          ${cats.map((cat) => `<option value="${esc(cat)}">${esc(cat)}</option>`).join('\n          ')}
        </select>
      </div>
      <div class="field" style="margin-top:0;">
        <label for="sFile">脚本压缩包（仅限 .zip）</label>
        <input type="file" id="sFile" name="file" accept=".zip" required>
      </div>
    </div>
    <div class="field">
      <label for="sDesc">脚本说明</label>
      <textarea id="sDesc" name="description" maxlength="1000" placeholder="说明适用分辨率、所需权限与运行注意事项…"></textarea>
    </div>
    <div style="margin-top:16px;">
      <button class="btn btn-primary" type="submit" data-loading="发布中…">发布脚本</button>
    </div>
  </form>
</details>`
    : `<div class="card" style="margin-bottom:20px;">
  <div class="row" style="align-items:center;">
    <span class="muted">登录后即可上传、更新或删除自己的 <code>.zip</code> 脚本包。</span>
    <a class="btn btn-sm btn-primary" href="/login?next=%2Fscripts">前往登录</a>
  </div>
</div>`;

  const listHtml = scripts.length
    ? scripts
      .map((s) => {
        const mine = Boolean(me && (me.role === 'admin' || me.id === s.authorId));
        const editForm = mine
          ? `<details style="margin-top:12px; padding-top:10px; border-top:1px solid var(--border);">
      <summary class="muted" style="cursor:pointer;">编辑信息或上传新版本 ZIP</summary>
      <form method="post" action="/scripts/${esc(s.id)}/update" enctype="multipart/form-data" data-warn-unsaved style="margin-top:12px;">
        ${csrfInput(csrf)}
        <div class="grid-2">
          <div class="field" style="margin-top:0;">
            <label for="uName${esc(s.id)}">脚本名称</label>
            <input type="text" id="uName${esc(s.id)}" name="name" value="${esc(s.name)}" required maxlength="60" autocomplete="off">
          </div>
          <div class="field" style="margin-top:0;">
            <label for="uVer${esc(s.id)}">版本号</label>
            <input type="text" id="uVer${esc(s.id)}" name="version" value="${esc(s.version)}" maxlength="24" spellcheck="false" autocomplete="off">
          </div>
        </div>
        <div class="grid-2" style="margin-top:12px;">
          <div class="field" style="margin-top:0;">
            <label for="uCat${esc(s.id)}">分类</label>
            <select id="uCat${esc(s.id)}" name="category">
              ${cats
            .map(
              (cat) =>
                `<option value="${esc(cat)}"${s.category === cat ? ' selected' : ''}>${esc(cat)}</option>`
            )
            .join('\n              ')}
            </select>
          </div>
          <div class="field" style="margin-top:0;">
            <label for="uFile${esc(s.id)}">替换压缩包（可选，留空保留原文件）</label>
            <input type="file" id="uFile${esc(s.id)}" name="file" accept=".zip">
          </div>
        </div>
        <div class="field">
          <label for="uDesc${esc(s.id)}">脚本说明</label>
          <textarea id="uDesc${esc(s.id)}" name="description" maxlength="1000">${esc(s.description)}</textarea>
        </div>
        <div style="margin-top:12px;">
          <button class="btn btn-sm btn-primary" type="submit" data-loading="保存中…">保存更新</button>
        </div>
      </form>
    </details>`
          : '';

        return `<article class="card card-hover">
    <div class="row">
      <div class="grow">
        <div style="display:flex; gap:8px; align-items:center; flex-wrap:wrap;">
          <h3 style="margin:0;">${esc(s.name)}</h3>
          <span class="badge badge-accent" translate="no">v${esc(s.version)}</span>
          <span class="badge">${esc(s.category)}</span>
        </div>
        ${s.description ? `<p class="muted" style="margin:8px 0 0; white-space:pre-wrap;">${esc(s.description)}</p>` : ''}
        <div class="meta">
          <span>作者：<span translate="no">${esc(s.authorName)}</span></span>
          <span>大小：${esc(fmtSize(s.sizeBytes))}</span>
          <span>下载：${numEl(s.downloads)}</span>
          <span>更新：${timeEl(s.updatedAt)}</span>
        </div>
      </div>

      <div class="actions">
        <a class="btn btn-primary btn-sm" href="/scripts/${esc(s.id)}/download">下载 ZIP</a>
        ${mine
            ? `<form method="post" action="/scripts/${esc(s.id)}/delete"
                data-confirm-title="删除脚本「${esc(s.name)}」？"
                data-confirm-body="删除后该脚本记录与磁盘压缩包将被永久清除，无法恢复。"
                data-confirm-ok="确认删除脚本"
                style="margin:0;">
            ${csrfInput(csrf)}
            <button class="btn btn-sm btn-danger" type="submit">删除</button>
          </form>`
            : ''}
      </div>
    </div>

    ${editForm}
  </article>`;
      })
      .join('\n  ')
    : `<div class="empty-state">
    <p>${q || activeCategory ? '没有找到符合条件的脚本。' : '还没有发布的脚本。'}</p>
    ${q || activeCategory ? '<a class="btn btn-sm" href="/scripts">查看全部脚本</a>' : ''}
  </div>`;

  const content = `<div class="row" style="align-items:flex-end;">
  <div class="grow">
    <h1>脚本广场</h1>
    <p class="muted" style="margin:0;">下载可导入 <span translate="no">AutoLua</span> 的 <code>.zip</code> 脚本包，登录后可发布、更新或删除自己的脚本。</p>
  </div>
  <form method="get" action="/scripts" class="actions" role="search">
    ${activeCategory ? `<input type="hidden" name="category" value="${esc(activeCategory)}">` : ''}
    <label for="scriptSearch" style="position:absolute; width:1px; height:1px; overflow:hidden; clip:rect(0,0,0,0);">搜索脚本</label>
    <input type="search" id="scriptSearch" name="q" value="${esc(q)}" placeholder="搜索脚本名或作者…" autocomplete="off" style="width:220px;">
    <button class="btn" type="submit">搜索</button>
    ${q || activeCategory ? '<a class="btn btn-ghost" href="/scripts">重置</a>' : ''}
  </form>
</div>

<nav class="tabs" aria-label="按分类筛选脚本">
  ${catTabs}
</nav>

${publishBlock}

<div class="list">
  ${listHtml}
</div>`;

  return layout({ title: '脚本广场 — AutoLua', active: 'scripts', me, csrf, flashes, content });
}

function extensionsPage({ me, csrf, flashes, extensions, q, urlRoot }) {
  const base = urlRoot;

  const listHtml = extensions.length
    ? extensions
      .map((e) => {
        const extUrl = esc(`${base}extensions/${encodeURIComponent(e.slug)}/download`);
        return `<article class="card card-hover">
    <div class="row">
      <div class="grow">
        <div style="display:flex; gap:8px; align-items:center; flex-wrap:wrap;">
          <h3 style="margin:0;">${esc(e.name)}</h3>
          <span class="badge badge-accent" translate="no">v${esc(e.version)}</span>
          <span class="badge mono" translate="no">${esc(e.slug)}</span>
        </div>
        ${e.description ? `<p class="muted" style="margin:8px 0 0; white-space:pre-wrap;">${esc(e.description)}</p>` : ''}
        <div class="meta">
          <span>大小：${esc(fmtSize(e.sizeBytes))}</span>
          <span>拉取：${numEl(e.downloads)}</span>
          <span>更新：${timeEl(e.updatedAt)}</span>
        </div>
        <div class="muted mono" style="margin-top:6px;" translate="no">SHA-256: ${esc(e.sha256)}</div>
      </div>

      <div class="actions">
        <button type="button" class="btn btn-sm" data-copy="${extUrl}">复制拉取链接</button>
        <a class="btn btn-primary btn-sm" href="/extensions/${encodeURIComponent(e.slug)}/download">下载文件</a>
      </div>
    </div>
  </article>`;
      })
      .join('\n  ')
    : `<div class="empty-state">
    <p>${q ? '没有匹配的扩展资源。' : '暂无扩展资源，管理员可在后台上传。'}</p>
    ${me && me.role === 'admin' ? '<a class="btn btn-sm btn-primary" href="/admin?tab=extensions">前往后台上传扩展</a>' : ''}
  </div>`;

  const content = `<div class="row" style="align-items:flex-end;">
  <div class="grow">
    <h1>扩展资源</h1>
    <p class="muted" style="margin:0;">供 <span translate="no">AutoLua</span> 客户端直接拉取的模型、词库与依赖包，固定标识支持无缝覆盖更新。</p>
  </div>
  <form method="get" action="/extensions" class="actions" role="search">
    <label for="extSearch" style="position:absolute; width:1px; height:1px; overflow:hidden; clip:rect(0,0,0,0);">搜索扩展资源</label>
    <input type="search" id="extSearch" name="q" value="${esc(q)}" placeholder="搜索名称或 slug…" autocomplete="off" spellcheck="false" style="width:220px;">
    <button class="btn" type="submit">搜索</button>
    ${q ? '<a class="btn btn-ghost" href="/extensions">重置</a>' : ''}
  </form>
</div>

<div class="list" style="margin-top:20px;">
  ${listHtml}
</div>`;

  return layout({ title: '扩展资源 — AutoLua', active: 'extensions', me, csrf, flashes, content });
}

function guestbookPage({ me, csrf, flashes, messages }) {
  const listHtml = messages.length
    ? messages
      .map((m) => {
        const canDelete = Boolean(me && (me.role === 'admin' || (m.userId && me.id === m.userId)));
        return `<article class="card">
    <div class="row" style="align-items:center;">
      <div class="grow">
        <strong>${esc(m.nickname)}</strong>
        <span class="muted" style="margin-left:8px;">${timeEl(m.createdAt)}</span>
        ${me && me.role === 'admin' && m.contact ? `<span class="badge" style="margin-left:8px;">联系：${esc(m.contact)}</span>` : ''}
      </div>
      ${canDelete
            ? `<form method="post" action="/guestbook/${esc(m.id)}/delete"
              data-confirm-title="删除这条留言？"
              data-confirm-body="删除后将无法恢复。"
              data-confirm-ok="确认删除"
              style="margin:0;">
          ${csrfInput(csrf)}
          <button class="btn btn-sm btn-danger" type="submit">删除</button>
        </form>`
            : ''}
    </div>
    <p style="margin:10px 0 0; white-space:pre-wrap; overflow-wrap:anywhere;">${esc(m.message)}</p>
  </article>`;
      })
      .join('\n  ')
    : `<div class="empty-state">
    <p>还没有留言，欢迎写下第一条反馈。</p>
  </div>`;

  const content = `<h1>留言板</h1>
<p class="muted" style="margin-top:0;">无需登录即可匿名反馈问题或提交建议；登录后发表的留言支持随时自行删除。</p>

<div class="card" style="margin-top:18px;">
  <form method="post" action="/guestbook" data-warn-unsaved>
    ${csrfInput(csrf)}
    <div class="grid-2">
      <div class="field" style="margin-top:0;">
        <label for="gbNick">昵称（可选）</label>
        <input type="text" id="gbNick" name="nickname" maxlength="32" value="${esc(me ? me.username : '')}" placeholder="留空显示为“匿名用户”…" autocomplete="off">
      </div>
      <div class="field" style="margin-top:0;">
        <label for="gbContact">联系方式（可选，仅后台可见）</label>
        <input type="text" id="gbContact" name="contact" maxlength="80" placeholder="例如：邮箱或社交账号…" autocomplete="off" spellcheck="false">
      </div>
    </div>
    <div class="field">
      <label for="gbMsg">留言内容</label>
      <textarea id="gbMsg" name="message" required maxlength="1000" placeholder="写下你的使用反馈、脚本需求或遇到的异常…"></textarea>
    </div>
    <div style="margin-top:14px;">
      <button class="btn btn-primary" type="submit" data-loading="提交中…">提交留言</button>
    </div>
  </form>
</div>

<div class="list" style="margin-top:24px;">
  ${listHtml}
</div>`;

  return layout({ title: '留言板 — AutoLua', active: 'guestbook', me, csrf, flashes, content });
}

function authPage({ me, csrf, flashes, mode, username, nextUrl }) {
  const isRegister = mode === 'register';
  const action = isRegister ? `/register${nextUrl ? `?next=${encodeURIComponent(nextUrl)}` : ''}` : `/login${nextUrl ? `?next=${encodeURIComponent(nextUrl)}` : ''}`;

  const content = `<div class="card" style="max-width:420px; margin:28px auto;">
  <h1 style="font-size:24px;">${isRegister ? '创建账号' : '账号登录'}</h1>
  <p class="muted" style="margin-top:0;">
    ${isRegister
      ? '注册后即可在脚本广场发布与管理自己的脚本；系统首个注册账号将自动设为管理员。'
      : '登录以管理已发布的脚本、修改密码或进入管理后台。'}
  </p>

  <form method="post" action="${action}">
    ${csrfInput(csrf)}

    <div class="field">
      <label for="authUser">用户名</label>
      <input type="text" id="authUser" name="username" value="${esc(username || '')}" required minlength="3" maxlength="24"
             spellcheck="false" autocomplete="username" placeholder="3~24 位字母、数字、下划线或中文…">
    </div>

    <div class="field">
      <label for="authPass">密码</label>
      <input type="password" id="authPass" name="password" required minlength="6"
             autocomplete="${isRegister ? 'new-password' : 'current-password'}" placeholder="至少 6 位字符…">
    </div>

    ${isRegister
      ? `<div class="field">
      <label for="authPassConfirm">确认密码</label>
      <input type="password" id="authPassConfirm" name="confirm_password" required minlength="6"
             autocomplete="new-password" placeholder="再次输入密码…">
    </div>`
      : ''}

    <div style="margin-top:18px;">
      <button class="btn btn-primary" type="submit" style="width:100%;" data-loading="${isRegister ? '注册中…' : '登录中…'}">
        ${isRegister ? '创建账号' : '登录'}
      </button>
    </div>
  </form>

  <p class="muted" style="text-align:center; margin:16px 0 0;">
    ${isRegister
      ? '已有账号？<a href="/login" style="text-decoration:underline; color:var(--fg);">前往登录</a>'
      : '还没有账号？<a href="/register" style="text-decoration:underline; color:var(--fg);">创建新账号</a>'}
  </p>
</div>`;

  return layout({
    title: `${isRegister ? '创建账号' : '账号登录'} — AutoLua`,
    active: 'auth',
    me,
    csrf,
    flashes,
    content,
  });
}

function accountPage({ me, csrf, flashes, myScripts, canDeleteSelf }) {
  const scriptsTable = myScripts.length
    ? `<div class="card">
    <div class="table-wrap">
      <table>
        <thead>
          <tr><th>名称</th><th>版本</th><th>大小</th><th>下载</th><th>更新时间</th><th>操作</th></tr>
        </thead>
        <tbody>
          ${myScripts
      .map(
        (s) => `<tr>
            <td><strong>${esc(s.name)}</strong></td>
            <td translate="no">v${esc(s.version)}</td>
            <td>${esc(fmtSize(s.sizeBytes))}</td>
            <td data-num="${esc(s.downloads)}">${esc(s.downloads)}</td>
            <td>${timeEl(s.updatedAt)}</td>
            <td>
              <div class="actions">
                <a class="btn btn-sm" href="/scripts/${esc(s.id)}/download">下载</a>
                <form method="post" action="/scripts/${esc(s.id)}/delete"
                      data-confirm-title="删除脚本「${esc(s.name)}」？"
                      data-confirm-body="删除后该脚本压缩包将被永久清除。"
                      data-confirm-ok="确认删除脚本"
                      style="margin:0;">
                  ${csrfInput(csrf)}
                  <button class="btn btn-sm btn-danger" type="submit">删除</button>
                </form>
              </div>
            </td>
          </tr>`
      )
      .join('\n          ')}
        </tbody>
      </table>
    </div>
  </div>`
    : `<div class="empty-state">
    <p>你还没有发布过脚本。</p>
    <a class="btn btn-sm btn-primary" href="/scripts">去发布第一个脚本</a>
  </div>`;

  const deleteCard = canDeleteSelf
    ? `<form method="post" action="/account/delete"
          data-confirm-title="永久注销账号「${esc(me.username)}」？"
          data-confirm-body="账号删除后无法恢复，你需要重新注册才能再次发布脚本。"
          data-confirm-ok="确认注销账号">
      ${csrfInput(csrf)}
      <div class="field">
        <label for="delPw">验证当前密码</label>
        <input type="password" id="delPw" name="password" required autocomplete="current-password" placeholder="输入登录密码以确认身份…">
      </div>
      <div class="field">
        <label class="checkbox-label">
          <input type="checkbox" name="delete_scripts" value="1">
          <span>同时删除我发布的全部脚本（<span data-num="${esc(myScripts.length)}">${esc(myScripts.length)}</span> 个）</span>
        </label>
      </div>
      <div style="margin-top:16px;">
        <button class="btn btn-danger" type="submit" data-loading="注销中…">永久注销账号</button>
      </div>
    </form>`
    : `<div class="flash flash-warn" style="margin:12px 0 0;">
      当前账号是系统唯一管理员，无法直接注销。请先在管理后台将其他用户设为管理员后再操作。
    </div>`;

  const content = `<div class="row" style="align-items:center;">
  <div class="grow">
    <h1>账号设置</h1>
    <p class="muted" style="margin:0;">
      当前账号：<strong style="color:var(--fg);" translate="no">${esc(me.username)}</strong>
      <span class="badge ${me.role === 'admin' ? 'badge-accent' : ''}" style="margin-left:6px;">${me.role === 'admin' ? '管理员' : '普通用户'}</span>
      <span style="margin-left:8px;">注册于 ${timeEl(me.createdAt)}</span>
    </p>
  </div>
  <form method="post" action="/logout" style="margin:0;">
    ${csrfInput(csrf)}
    <button class="btn" type="submit" data-loading="退出中…">退出登录</button>
  </form>
</div>

<div class="grid-2" style="margin-top:22px;">
  <section class="card" aria-labelledby="pw-heading">
    <h2 id="pw-heading" style="margin-top:0; font-size:17px;">修改密码</h2>
    <form method="post" action="/account/password" data-warn-unsaved>
      ${csrfInput(csrf)}
      <div class="field">
        <label for="oldPw">当前密码</label>
        <input type="password" id="oldPw" name="old_password" required autocomplete="current-password" placeholder="输入当前登录密码…">
      </div>
      <div class="field">
        <label for="newPw">新密码</label>
        <input type="password" id="newPw" name="new_password" required minlength="6" autocomplete="new-password" placeholder="至少 6 位字符…">
      </div>
      <div class="field">
        <label for="confirmPw">确认新密码</label>
        <input type="password" id="confirmPw" name="confirm_password" required minlength="6" autocomplete="new-password" placeholder="再次输入新密码…">
      </div>
      <div style="margin-top:16px;">
        <button class="btn btn-primary" type="submit" data-loading="保存中…">更新密码</button>
      </div>
    </form>
  </section>

  <section class="card" aria-labelledby="close-heading" style="border-color:var(--err-border);">
    <h2 id="close-heading" style="margin-top:0; font-size:17px; color:var(--err-fg);">注销账号</h2>
    <p class="muted" style="margin-top:0;">
      永久删除当前账号并立即退出登录。可选择同步删除你名下发布的全部脚本，或将其保留为公开脚本。
    </p>
    ${deleteCard}
  </section>
</div>

<section style="margin-top:28px;" aria-labelledby="my-scripts-heading">
  <div class="row" style="align-items:center; margin-bottom:12px;">
    <h2 id="my-scripts-heading" style="margin:0;">我发布的脚本（<span class="tabular" data-num="${esc(myScripts.length)}">${esc(myScripts.length)}</span>）</h2>
    <a class="btn btn-sm" href="/scripts">前往脚本广场</a>
  </div>
  ${scriptsTable}
</section>`;

  return layout({ title: '账号设置 — AutoLua', active: 'account', me, csrf, flashes, content });
}

function errorPage({ me, csrf, flashes, code, title, detail }) {
  const content = `<div class="card" style="max-width:480px; margin:48px auto; text-align:center;">
  <div class="badge tabular" style="margin-bottom:12px;">HTTP ${esc(code)}</div>
  <h1 style="font-size:26px;">${esc(title)}</h1>
  <p class="muted" style="margin:0 0 22px;">${esc(detail)}</p>
  <div class="actions actions-center">
    <a class="btn btn-primary" href="/">返回首页</a>
    <a class="btn" href="javascript:history.back()">返回上一页</a>
  </div>
</div>`;

  return layout({
    title: `${code} ${title} — AutoLua`,
    active: 'error',
    me,
    csrf,
    flashes,
    content,
  });
}

function adminPage({ me, csrf, flashes, activeTab, newToken, apks, extensions, scripts, messages, tokens, users, urlRoot }) {
  const base = urlRoot;
  const tab = activeTab || 'apks';

  const tabs = `<nav class="tabs" aria-label="后台功能切换">
  <a class="tab" href="/admin?tab=apks"${tab === 'apks' ? ' aria-current="page"' : ''}>APK 版本 <span class="badge tabular">${apks.length}</span></a>
  <a class="tab" href="/admin?tab=extensions"${tab === 'extensions' ? ' aria-current="page"' : ''}>扩展资源 <span class="badge tabular">${extensions.length}</span></a>
  <a class="tab" href="/admin?tab=scripts"${tab === 'scripts' ? ' aria-current="page"' : ''}>脚本管理 <span class="badge tabular">${scripts.length}</span></a>
  <a class="tab" href="/admin?tab=guestbook"${tab === 'guestbook' ? ' aria-current="page"' : ''}>留言审核 <span class="badge tabular">${messages.length}</span></a>
  <a class="tab" href="/admin?tab=tokens"${tab === 'tokens' ? ' aria-current="page"' : ''}>API 令牌 <span class="badge tabular">${tokens.length}</span></a>
  <a class="tab" href="/admin?tab=users"${tab === 'users' ? ' aria-current="page"' : ''}>用户管理 <span class="badge tabular">${users.length}</span></a>
</nav>`;

  let body = '';

  if (tab === 'apks') {
    const rows = apks.length
      ? apks
        .map(
          (a) => `<tr>
          <td>
            <strong translate="no">v${esc(a.version)}</strong>
            ${a.isLatest ? '<span class="badge badge-accent" style="margin-left:6px;">最新</span>' : ''}
          </td>
          <td translate="no">${esc(a.abi)}</td>
          <td>${esc(fmtSize(a.sizeBytes))}</td>
          <td data-num="${esc(a.downloads)}">${esc(a.downloads)}</td>
          <td>${timeEl(a.createdAt)}</td>
          <td>
            <div class="actions">
              <a class="btn btn-sm" href="/download/apk/${esc(a.id)}">下载</a>
              ${a.isLatest
            ? ''
            : `<form method="post" action="/admin/apk/${esc(a.id)}/set-latest" style="margin:0;">
                ${csrfInput(csrf)}
                <button class="btn btn-sm" type="submit">设为最新</button>
              </form>`}
              <form method="post" action="/admin/apk/${esc(a.id)}/delete"
                    data-confirm-title="删除 APK v${esc(a.version)}？"
                    data-confirm-body="将从服务器磁盘永久移除该安装包；若为最新版会自动回退至上一版本。"
                    data-confirm-ok="确认删除 APK"
                    style="margin:0;">
                ${csrfInput(csrf)}
                <button class="btn btn-sm btn-danger" type="submit">删除</button>
              </form>
            </div>
          </td>
        </tr>`
        )
        .join('\n        ')
      : '';

    body = `<section class="card" aria-labelledby="upload-apk-h">
  <h2 id="upload-apk-h" style="margin-top:0; font-size:17px;">上传新版本 APK</h2>
  <form method="post" action="/admin/upload/apk" enctype="multipart/form-data" data-warn-unsaved>
    ${csrfInput(csrf)}
    <div class="grid-3">
      <div class="field" style="margin-top:0;">
        <label for="apkVer">版本号</label>
        <input type="text" id="apkVer" name="version" required maxlength="32" spellcheck="false" autocomplete="off" placeholder="例如：1.1.38…">
      </div>
      <div class="field" style="margin-top:0;">
        <label for="apkAbi">架构 ABI</label>
        <select id="apkAbi" name="abi">
          <option value="arm64-v8a">arm64-v8a（推荐）</option>
          <option value="universal">universal</option>
          <option value="armeabi-v7a">armeabi-v7a</option>
        </select>
      </div>
      <div class="field" style="margin-top:0;">
        <label for="apkType">构建类型</label>
        <select id="apkType" name="build_type">
          <option value="release">release</option>
          <option value="debug">debug</option>
        </select>
      </div>
    </div>
    <div class="field">
      <label for="apkLog">更新日志（可选）</label>
      <textarea id="apkLog" name="changelog" maxlength="1000" placeholder="记录本次修复与新增特性…"></textarea>
    </div>
    <div class="field">
      <label for="apkFile">选择 APK 文件（支持 .apk / .zip）</label>
      <input type="file" id="apkFile" name="file" accept=".apk,.zip" required>
    </div>
    <div style="margin-top:14px;">
      <button class="btn btn-primary" type="submit" data-loading="上传中…">上传并设为最新</button>
    </div>
  </form>
</section>

<section class="card" style="margin-top:18px;" aria-labelledby="apk-list-h">
  <h2 id="apk-list-h" style="margin-top:0; font-size:17px;">已上传 APK 列表</h2>
  ${apks.length
        ? `<div class="table-wrap">
    <table>
      <thead>
        <tr><th>版本</th><th>架构</th><th>大小</th><th>下载</th><th>发布时间</th><th>操作</th></tr>
      </thead>
      <tbody>
        ${rows}
      </tbody>
    </table>
  </div>`
        : '<div class="empty-state"><p>尚未上传任何 APK 安装包。</p></div>'}
</section>`;
  } else if (tab === 'extensions') {
    const rows = extensions.length
      ? extensions
        .map(
          (e) => `<tr>
          <td class="mono" translate="no">${esc(e.slug)}</td>
          <td><strong>${esc(e.name)}</strong></td>
          <td translate="no">v${esc(e.version)}</td>
          <td>${esc(fmtSize(e.sizeBytes))}</td>
          <td data-num="${esc(e.downloads)}">${esc(e.downloads)}</td>
          <td>
            <div class="actions">
              <button type="button" class="btn btn-sm" data-copy="${esc(`${base}extensions/${encodeURIComponent(e.slug)}/download`)}">复制链接</button>
              <a class="btn btn-sm" href="/extensions/${encodeURIComponent(e.slug)}/download">下载</a>
              <form method="post" action="/admin/extension/${esc(e.id)}/delete"
                    data-confirm-title="删除扩展「${esc(e.name)}」？"
                    data-confirm-body="删除后客户端将无法继续拉取 ${esc(e.slug)}。"
                    data-confirm-ok="确认删除扩展"
                    style="margin:0;">
                ${csrfInput(csrf)}
                <button class="btn btn-sm btn-danger" type="submit">删除</button>
              </form>
            </div>
          </td>
        </tr>`
        )
        .join('\n        ')
      : '';

    body = `<section class="card" aria-labelledby="upload-ext-h">
  <h2 id="upload-ext-h" style="margin-top:0; font-size:17px;">上传或覆盖更新扩展资源</h2>
  <form method="post" action="/admin/upload/extension" enctype="multipart/form-data" data-warn-unsaved>
    ${csrfInput(csrf)}
    <div class="grid-3">
      <div class="field" style="margin-top:0;">
        <label for="extSlug">唯一标识 slug（同 slug 自动覆盖更新）</label>
        <input type="text" id="extSlug" name="slug" required maxlength="64" spellcheck="false" autocomplete="off" placeholder="例如：ocr-zh-model…">
      </div>
      <div class="field" style="margin-top:0;">
        <label for="extName">显示名称</label>
        <input type="text" id="extName" name="name" maxlength="60" autocomplete="off" placeholder="例如：中文 OCR 模型包…">
      </div>
      <div class="field" style="margin-top:0;">
        <label for="extVer">版本号</label>
        <input type="text" id="extVer" name="version" value="1.0.0" maxlength="24" spellcheck="false" autocomplete="off">
      </div>
    </div>
    <div class="field">
      <label for="extDesc">用途说明</label>
      <textarea id="extDesc" name="description" maxlength="500" placeholder="说明客户端拉取路径或解压目录…"></textarea>
    </div>
    <div class="field">
      <label for="extFile">选择扩展文件（任意格式）</label>
      <input type="file" id="extFile" name="file" required>
    </div>
    <div style="margin-top:14px;">
      <button class="btn btn-primary" type="submit" data-loading="上传中…">上传扩展资源</button>
    </div>
  </form>
</section>

<section class="card" style="margin-top:18px;" aria-labelledby="ext-list-h">
  <h2 id="ext-list-h" style="margin-top:0; font-size:17px;">已上传扩展列表</h2>
  ${extensions.length
        ? `<div class="table-wrap">
    <table>
      <thead>
        <tr><th>slug</th><th>名称</th><th>版本</th><th>大小</th><th>拉取</th><th>操作</th></tr>
      </thead>
      <tbody>
        ${rows}
      </tbody>
    </table>
  </div>`
        : '<div class="empty-state"><p>尚未上传任何扩展文件。</p></div>'}
</section>`;
  } else if (tab === 'scripts') {
    const rows = scripts.length
      ? scripts
        .map(
          (s) => `<tr>
          <td><strong>${esc(s.name)}</strong></td>
          <td translate="no">v${esc(s.version)}</td>
          <td>${esc(s.category)}</td>
          <td translate="no">${esc(s.authorName)}</td>
          <td>${esc(fmtSize(s.sizeBytes))}</td>
          <td data-num="${esc(s.downloads)}">${esc(s.downloads)}</td>
          <td>
            <div class="actions">
              <a class="btn btn-sm" href="/scripts/${esc(s.id)}/download">下载</a>
              <form method="post" action="/scripts/${esc(s.id)}/delete"
                    data-confirm-title="删除脚本「${esc(s.name)}」？"
                    data-confirm-body="删除后无法恢复。"
                    data-confirm-ok="确认删除"
                    style="margin:0;">
                ${csrfInput(csrf)}
                <button class="btn btn-sm btn-danger" type="submit">删除</button>
              </form>
            </div>
          </td>
        </tr>`
        )
        .join('\n        ')
      : '';

    body = `<section class="card" aria-labelledby="admin-scripts-h">
  <h2 id="admin-scripts-h" style="margin-top:0; font-size:17px;">全部脚本管理</h2>
  ${scripts.length
        ? `<div class="table-wrap">
    <table>
      <thead>
        <tr><th>名称</th><th>版本</th><th>分类</th><th>作者</th><th>大小</th><th>下载</th><th>操作</th></tr>
      </thead>
      <tbody>
        ${rows}
      </tbody>
    </table>
  </div>`
        : '<div class="empty-state"><p>暂无已发布的脚本。</p></div>'}
</section>`;
  } else if (tab === 'guestbook') {
    const rows = messages
      .map(
        (m) => `<tr>
          <td><strong>${esc(m.nickname)}</strong></td>
          <td class="muted">${esc(m.contact || '—')}</td>
          <td style="max-width:420px; overflow-wrap:anywhere;">${esc(m.message)}</td>
          <td>${timeEl(m.createdAt)}</td>
          <td>
            <form method="post" action="/guestbook/${esc(m.id)}/delete"
                  data-confirm-title="删除该条留言？"
                  data-confirm-body="删除后无法恢复。"
                  data-confirm-ok="确认删除"
                  style="margin:0;">
              ${csrfInput(csrf)}
              <button class="btn btn-sm btn-danger" type="submit">删除</button>
            </form>
          </td>
        </tr>`
      )
      .join('\n        ');

    body = `<section class="card" aria-labelledby="admin-gb-h">
  <h2 id="admin-gb-h" style="margin-top:0; font-size:17px;">最近留言审核</h2>
  ${messages.length
        ? `<div class="table-wrap">
    <table>
      <thead>
        <tr><th>昵称</th><th>联系方式</th><th>内容</th><th>时间</th><th>操作</th></tr>
      </thead>
      <tbody>
        ${rows}
      </tbody>
    </table>
  </div>`
        : '<div class="empty-state"><p>留言板暂无内容。</p></div>'}
</section>`;
  } else if (tab === 'tokens') {
    const tokenSection = newToken
      ? `<section class="card" style="margin-bottom:18px; border-color:var(--ok-border); background:var(--ok-bg);" aria-live="polite">
  <div class="row" style="align-items:center;">
    <div class="grow">
      <h2 style="margin:0 0 6px; font-size:16px; color:var(--ok-fg);">新令牌已生成（仅展示这一次，请立即复制保存）</h2>
      <p class="muted" style="margin:0 0 10px;">备注：<strong>${esc(newToken.label)}</strong> · 数据库仅保存哈希值，刷新后无法再次查看明文。</p>
      <div class="code-card" style="margin-top:0;">
        <div class="code-card-head">
          <span translate="no">Bearer Token</span>
          <button type="button" class="btn btn-sm btn-primary" data-copy="${esc(newToken.raw)}">复制完整令牌</button>
        </div>
        <pre translate="no">${esc(newToken.raw)}</pre>
      </div>
      <div class="code-card">
        <div class="code-card-head">
          <span translate="no">可直接执行的上传命令</span>
          <button type="button" class="btn btn-sm" data-copy="${esc(newToken.curl)}">复制命令</button>
        </div>
        <pre translate="no">${esc(newToken.curl)}</pre>
      </div>
    </div>
  </div>
</section>`
      : '';

    const rows = tokens.length
      ? tokens
        .map(
          (t) => `<tr>
          <td><strong>${esc(t.label)}</strong></td>
          <td class="mono" translate="no">${esc(t.tokenPrefix)}</td>
          <td>${timeEl(t.createdAt)}</td>
          <td>
            <form method="post" action="/admin/tokens/${esc(t.id)}/delete"
                  data-confirm-title="吊销令牌「${esc(t.label)}」？"
                  data-confirm-body="吊销后使用该令牌的脚本或 CI 将立即失去上传权限。"
                  data-confirm-ok="确认吊销"
                  style="margin:0;">
              ${csrfInput(csrf)}
              <button class="btn btn-sm btn-danger" type="submit">吊销</button>
            </form>
          </td>
        </tr>`
        )
        .join('\n        ')
      : '';

    body = `${tokenSection}
<section class="card" aria-labelledby="token-h">
  <h2 id="token-h" style="margin-top:0; font-size:17px;">API 上传令牌（支持自动化上传与删除）</h2>
  <form method="post" action="/admin/tokens/create" class="actions" style="margin-bottom:16px;">
    ${csrfInput(csrf)}
    <label for="tokenLabel" style="position:absolute; width:1px; height:1px; overflow:hidden; clip:rect(0,0,0,0);">令牌备注</label>
    <input type="text" id="tokenLabel" name="label" maxlength="40" autocomplete="off" placeholder="令牌备注（如 CI / 本地电脑）…" style="max-width:260px;">
    <button class="btn btn-primary" type="submit" data-loading="生成中…">生成新令牌</button>
  </form>

  ${tokens.length
        ? `<div class="table-wrap">
    <table>
      <thead>
        <tr><th>备注</th><th>前缀（仅用于识别）</th><th>创建时间</th><th>操作</th></tr>
      </thead>
      <tbody>
        ${rows}
      </tbody>
    </table>
  </div>`
        : '<div class="empty-state"><p>尚未创建 API 令牌。</p></div>'}

  <div class="code-card" style="margin-top:18px;">
    <div class="code-card-head">
      <span translate="no">API 上传与删除示例</span>
    </div>
    <pre translate="no"># 上传 APK（自动设为最新版）
curl -X POST ${base}api/v1/admin/upload \\
  -H "Authorization: Bearer &lt;完整令牌&gt;" \\
  -F "kind=apk" -F "version=1.1.38" -F "abi=arm64-v8a" -F "file=@AutoLua.apk"

# 上传或覆盖更新扩展资源
curl -X POST ${base}api/v1/admin/upload \\
  -H "Authorization: Bearer &lt;完整令牌&gt;" \\
  -F "kind=extension" -F "slug=ocr-zh" -F "version=1.0.0" -F "file=@ocr.zip"

# 删除指定 APK / 扩展 / 脚本
curl -X DELETE ${base}api/v1/admin/apks/1 -H "Authorization: Bearer &lt;完整令牌&gt;"
curl -X DELETE ${base}api/v1/admin/extensions/ocr-zh -H "Authorization: Bearer &lt;完整令牌&gt;"</pre>
  </div>
</section>`;
  } else {
    const rows = users
      .map((u) => {
        const isSelf = me && u.id === me.id;
        return `<tr>
          <td>
            <strong translate="no">${esc(u.username)}</strong>
            ${isSelf ? '<span class="badge" style="margin-left:6px;">当前登录</span>' : ''}
          </td>
          <td><span class="badge ${u.role === 'admin' ? 'badge-accent' : ''}">${u.role === 'admin' ? '管理员' : '普通用户'}</span></td>
          <td>${timeEl(u.createdAt)}</td>
          <td>
            ${isSelf
            ? '<a class="btn btn-sm btn-ghost" href="/account">前往账号设置</a>'
            : `<div class="actions">
              <form method="post" action="/admin/users/${esc(u.id)}/role" style="margin:0;">
                ${csrfInput(csrf)}
                <button class="btn btn-sm" type="submit">${u.role === 'admin' ? '降为普通用户' : '设为管理员'}</button>
              </form>
              <form method="post" action="/admin/users/${esc(u.id)}/delete"
                    data-confirm-title="删除用户「${esc(u.username)}」？"
                    data-confirm-body="该用户将无法再登录，其已发布的脚本会保留但解除作者关联。"
                    data-confirm-ok="确认删除用户"
                    style="margin:0;">
                ${csrfInput(csrf)}
                <button class="btn btn-sm btn-danger" type="submit">删除</button>
              </form>
            </div>`}
          </td>
        </tr>`;
      })
      .join('\n        ');

    body = `<section class="card" aria-labelledby="users-h">
  <h2 id="users-h" style="margin-top:0; font-size:17px;">注册用户管理</h2>
  <div class="table-wrap">
    <table>
      <thead>
        <tr><th>用户名</th><th>角色</th><th>注册时间</th><th>操作</th></tr>
      </thead>
      <tbody>
        ${rows}
      </tbody>
    </table>
  </div>
</section>`;
  }

  const content = `<h1>管理后台</h1>
<p class="muted" style="margin-top:0;">集中管理 APK 版本发布与回滚、客户端扩展文件、脚本审核、留言板、API 上传令牌与注册用户。</p>

${tabs}

${body}`;

  return layout({ title: '管理后台 — AutoLua', active: 'admin', me, csrf, flashes, content });
}

const pages = {
  index: indexPage,
  scripts: scriptsPage,
  extensions: extensionsPage,
  guestbook: guestbookPage,
  auth: authPage,
  account: accountPage,
  admin: adminPage,
  error: errorPage,
};

function render(view, data) {
  const fn = pages[view];
  if (!fn) throw new Error(`unknown view: ${view}`);
  return fn(data);
}

module.exports = { render, esc, fmtSize, fmtTime, CATEGORIES };
