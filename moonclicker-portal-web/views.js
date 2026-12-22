'use strict';

const styles = require('./styles');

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
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MB`;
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

function navLink(href, label, active, isActive) {
  return `<a href="${href}"${active === isActive ? ' class="active"' : ''}>${label}</a>`;
}

function layout({ title, active, me, flashes, content }) {
  const flashHtml = (flashes || [])
    .map((f) => `<div class="flash flash-${esc(f.cat)}">${esc(f.message)}</div>`)
    .join('');

  const isAdmin = Boolean(me && me.role === 'admin');

  const authArea = me
    ? `<span class="badge">${esc(me.username)}</span>
          <form class="inline-form" method="post" action="/logout">
            <button class="link-btn" type="submit">退出</button>
          </form>`
    : `<a class="btn btn-sm" href="/login">登录</a>`;

  const cmdkAdminItem = isAdmin
    ? `<a class="cmdk-item" href="/admin"><span>管理后台（上传 APK / 扩展）</span><span class="muted">/admin</span></a>`
    : `<a class="cmdk-item" href="/login"><span>登录 / 注册账号</span><span class="muted">/login</span></a>`;

  return `<!doctype html>
<html lang="zh-CN" data-theme="dark">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${esc(title)}</title>
  <script>
    (function () {
      try {
        var saved = localStorage.getItem('autolua-theme');
        if (saved === 'light' || saved === 'dark') {
          document.documentElement.setAttribute('data-theme', saved);
        } else if (window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches) {
          document.documentElement.setAttribute('data-theme', 'light');
        }
      } catch (e) {}
    })();
  </script>
  <style>${styles}</style>
</head>
<body>
  <header class="nav">
    <div class="container nav-inner">
      <div class="nav-left">
        <a class="brand" href="/">
          <span class="brand-mark">A</span>
          <span>AutoLua</span>
        </a>
        <nav class="nav-links">
          ${navLink('/', '文档与介绍', active, 'index')}
          ${navLink('/scripts', '脚本广场', active, 'scripts')}
          ${navLink('/extensions', '扩展资源', active, 'extensions')}
          ${navLink('/guestbook', '留言板', active, 'guestbook')}
          ${isAdmin ? navLink('/admin', '管理后台', active, 'admin') : ''}
        </nav>
      </div>
      <div class="nav-right">
        <button type="button" class="search-trigger" id="openCmdk" aria-label="快速搜索">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>
          <span class="search-label">搜索脚本...</span>
          <span class="kbd">Ctrl K</span>
        </button>
        <button type="button" class="icon-btn" id="themeToggle" title="切换明暗主题" aria-label="切换明暗主题">
          <svg class="icon-sun" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/></svg>
          <svg class="icon-moon" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>
        </button>
        ${authArea}
      </div>
    </div>
  </header>

  <main class="container">
    ${flashHtml}
    ${content}
  </main>

  <footer class="footer">
    <div class="container row" style="align-items:center;">
      <div style="display:flex; align-items:center; gap:9px;">
        <span class="brand-mark" style="width:20px; height:20px; font-size:11px; border-radius:5px;">A</span>
        <span>AutoLua · MoonClicker Android Lua 自动化平台</span>
      </div>
      <div class="footer-links">
        <a href="/">文档</a>
        <a href="/scripts">脚本</a>
        <a href="/extensions">扩展</a>
        <a href="/guestbook">留言板</a>
        <a href="/api/v1/latest-apk" target="_blank" rel="noopener">API</a>
      </div>
    </div>
  </footer>

  <div class="cmdk-backdrop" id="cmdkModal" role="dialog" aria-modal="true" aria-label="快速搜索与跳转">
    <div class="cmdk-dialog">
      <form class="cmdk-head" method="get" action="/scripts">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" style="color:var(--fd-muted); flex-shrink:0;"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>
        <input type="text" name="q" id="cmdkInput" placeholder="输入关键词回车搜索脚本，或点击下方快捷入口..." autocomplete="off">
        <span class="kbd">ESC</span>
      </form>
      <div class="cmdk-list">
        <a class="cmdk-item" href="/"><span>文档与软件介绍</span><span class="muted">/</span></a>
        <a class="cmdk-item" href="/scripts"><span>脚本广场（浏览 / 发布 .zip）</span><span class="muted">/scripts</span></a>
        <a class="cmdk-item" href="/extensions"><span>扩展资源与软件拉取接口</span><span class="muted">/extensions</span></a>
        <a class="cmdk-item" href="/guestbook"><span>匿名留言板</span><span class="muted">/guestbook</span></a>
        ${cmdkAdminItem}
      </div>
    </div>
  </div>

  <script>
    (function () {
      var toggle = document.getElementById('themeToggle');
      if (toggle) {
        toggle.addEventListener('click', function () {
          var cur = document.documentElement.getAttribute('data-theme') === 'light' ? 'light' : 'dark';
          var next = cur === 'dark' ? 'light' : 'dark';
          document.documentElement.setAttribute('data-theme', next);
          try { localStorage.setItem('autolua-theme', next); } catch (e) {}
        });
      }

      var modal = document.getElementById('cmdkModal');
      var openBtn = document.getElementById('openCmdk');
      var input = document.getElementById('cmdkInput');
      function openModal() {
        if (!modal) return;
        modal.classList.add('open');
        if (input) setTimeout(function () { input.focus(); }, 20);
      }
      function closeModal() {
        if (modal) modal.classList.remove('open');
      }
      if (openBtn) openBtn.addEventListener('click', openModal);
      if (modal) {
        modal.addEventListener('click', function (e) {
          if (e.target === modal) closeModal();
        });
      }
      document.addEventListener('keydown', function (e) {
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
          e.preventDefault();
          modal && modal.classList.contains('open') ? closeModal() : openModal();
        } else if (e.key === 'Escape') {
          closeModal();
        }
      });

      document.querySelectorAll('[data-copy]').forEach(function (btn) {
        btn.addEventListener('click', function () {
          var text = btn.getAttribute('data-copy');
          if (!text) return;
          if (navigator.clipboard && navigator.clipboard.writeText) {
            navigator.clipboard.writeText(text).then(function () {
              var old = btn.textContent;
              btn.textContent = '已复制';
              setTimeout(function () { btn.textContent = old; }, 1400);
            });
          }
        });
      });
    })();
  </script>
</body>
</html>`;
}

function indexPage({ me, flashes, latestApk, recentScripts, stats, urlRoot }) {
  const isAdmin = Boolean(me && me.role === 'admin');
  const base = esc(urlRoot);

  const heroActions = latestApk
    ? `<a class="btn btn-primary" href="/download/apk/${esc(latestApk.id)}">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>
        下载 v${esc(latestApk.version)} (${esc(latestApk.abi)})
      </a>`
    : `<a class="btn btn-primary" href="${isAdmin ? '/admin' : '/login'}">
        前往后台上传首个 APK
      </a>`;

  const latestPill = latestApk ? `v${esc(latestApk.version)}` : '待发布';

  const latestApkCard = latestApk
    ? `<section style="margin-top:32px;">
  <div class="card">
    <div class="row" style="align-items:center;">
      <div>
        <div style="display:flex; gap:8px; align-items:center; flex-wrap:wrap;">
          <h3 style="margin:0;">最新版本 · v${esc(latestApk.version)}</h3>
          <span class="badge badge-accent">${esc(latestApk.abi)}</span>
          <span class="badge">${esc(fmtSize(latestApk.sizeBytes))}</span>
        </div>
        ${latestApk.changelog ? `<p class="muted" style="margin:8px 0 0; white-space:pre-wrap;">${esc(latestApk.changelog)}</p>` : ''}
        <div class="meta">
          <span>发布时间：${esc(fmtTime(latestApk.createdAt))}</span>
          <span>下载次数：${esc(latestApk.downloads)}</span>
        </div>
        <div class="muted mono" style="margin-top:6px;">SHA-256: ${esc(latestApk.sha256)}</div>
      </div>
      <a class="btn btn-primary" href="/download/apk/${esc(latestApk.id)}">立即下载 APK</a>
    </div>
  </div>
</section>`
    : '';

  const copyEndpoints = [
    `GET ${urlRoot}api/v1/latest-apk`,
    `GET ${urlRoot}api/v1/scripts`,
    `GET ${urlRoot}api/v1/extensions`,
  ].map(esc).join('&#10;');

  const content = `<section class="fd-hero">
  <div class="fd-hero-logo">A</div>
  <h1 class="fd-hero-title">AutoLua</h1>
  <p class="fd-hero-lead">
    面向 Android 的轻量级 Lua 自动化与图色脚本引擎 — 支持无障碍、Shizuku 与 Root 多通道执行，内置多尺度找图、定时启停闭环与 MCP 远程调试。
  </p>

  <div class="actions actions-center">
    ${heroActions}
    <a class="btn" href="/scripts">浏览脚本广场</a>
    <a class="btn" href="/extensions">扩展资源</a>
  </div>

  <div class="cmd-bar">
    <span class="cmd-prefix">$</span>
    <span class="cmd-text">curl -sL ${base}api/v1/latest-apk</span>
    <button type="button" class="copy-btn" data-copy="curl -sL ${base}api/v1/latest-apk">复制</button>
  </div>

  <div class="stat-pills">
    <span class="stat-pill">
      <span class="stat-dot"></span>
      <span>最新 APK</span>
      <strong>${latestPill}</strong>
    </span>
    <span class="stat-pill">
      <span>历史版本</span>
      <strong>${esc(stats.apks)}</strong>
    </span>
    <span class="stat-pill">
      <span>已发布脚本</span>
      <strong>${esc(stats.scripts)}</strong>
    </span>
    <span class="stat-pill">
      <span>扩展资源</span>
      <strong>${esc(stats.extensions)}</strong>
    </span>
    <span class="stat-pill">
      <span>留言反馈</span>
      <strong>${esc(stats.guestbook)}</strong>
    </span>
  </div>
</section>

<section>
  <div class="section-head">
    <h2>一站式 Android 自动化运行与分发能力</h2>
    <p>从底层原生图色识别到云端脚本与扩展同步，为脚本作者与终端设备提供完整闭环。</p>
  </div>

  <div class="grid-3">
    <div class="card card-hover">
      <div class="fd-icon-box">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>
      </div>
      <h3>原生图色与多尺度找图</h3>
      <p class="muted" style="margin:0;">基于 Native C++ / OpenCV 的区域找图、多分辨率自适应匹配与十六进制多点找色，帧缓冲复用降低 GC 与 OOM。</p>
    </div>

    <div class="card card-hover">
      <div class="fd-icon-box">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 11V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2"/><path d="M14 10V4a2 2 0 0 0-2-2a2 2 0 0 0-2 2v2"/><path d="M10 10.5V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2v8"/><path d="M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15"/></svg>
      </div>
      <h3>多通道注入与拟人化触控</h3>
      <p class="muted" style="margin:0;">支持无障碍服务、Shizuku 与常驻 Root Shell 通道；内置贝塞尔曲线滑动、随机偏移点击与中文/Emoji 文本输入。</p>
    </div>

    <div class="card card-hover">
      <div class="fd-icon-box">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/></svg>
      </div>
      <h3>定时启停与安全护栏</h3>
      <p class="muted" style="margin:0;">完整支持 5 段 Cron 定时启动、定时停止、最长运行时长自动停止与重启自恢复；内置电量温度保护与音量下键急停。</p>
    </div>

    <div class="card card-hover">
      <div class="fd-icon-box">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>
      </div>
      <h3>持久化日志与 MCP 调试</h3>
      <p class="muted" style="margin:0;">运行日志与调度事件自动落盘并滚动裁剪；内置 Workbench MCP 接口，支持读取脚本资源、查日志与 REPL 实时调试。</p>
    </div>

    <div class="card card-hover">
      <div class="fd-icon-box">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/></svg>
      </div>
      <h3>脚本广场与扩展直拉</h3>
      <p class="muted" style="margin:0;">支持注册发布 <code>.zip</code> 脚本包，并提供带 SHA-256 校验的扩展文件目录，Android 客户端可直接按固定路径拉取所需依赖。</p>
    </div>

    <div class="card card-hover">
      <div class="fd-icon-box">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="20" height="8" x="2" y="2" rx="2" ry="2"/><rect width="20" height="8" x="2" y="14" rx="2" ry="2"/><line x1="6" y1="6" x2="6.01" y2="6"/><line x1="6" y1="18" x2="6.01" y2="18"/></svg>
      </div>
      <h3>自托管后台与 API 上传</h3>
      <p class="muted" style="margin:0;">单进程 Node.js 部署 + 内置数据存储无外部依赖；既可在浏览器后台直接上传更新 APK 与扩展，也支持 API Token 自动化发布。</p>
    </div>
  </div>
</section>

<section>
  <div class="section-head">
    <h2>快速开始与客户端对接</h2>
    <p>三步完成安装与配置，客户端可直接通过公开 JSON 接口检查更新或拉取扩展包。</p>
  </div>

  <div class="grid-2">
    <div class="card">
      <h3>快速上手步骤</h3>
      <ol style="margin:12px 0 0; padding-left:20px; color:var(--fd-muted); font-size:13.5px; line-height:1.9;">
        <li>下载并安装最新 <strong style="color:var(--fd-fg);">arm64-v8a Release APK</strong>，按需开启无障碍或 Shizuku 权限。</li>
        <li>在 <a href="/scripts" style="color:var(--fd-accent); text-decoration:underline;">脚本广场</a> 下载 <code>.zip</code> 脚本包并导入 AutoLua，或登录账号发布自己的脚本。</li>
        <li>客户端如需模型、词库或动态库，直接请求 <a href="/extensions" style="color:var(--fd-accent); text-decoration:underline;">扩展资源</a> 固定地址并校验 SHA-256。</li>
        <li>有任何建议或问题，可在 <a href="/guestbook" style="color:var(--fd-accent); text-decoration:underline;">留言板</a> 匿名提交反馈。</li>
      </ol>
    </div>

    <div class="card">
      <h3>客户端拉取 API</h3>
      <p class="muted" style="margin:4px 0 0;">所有下载与清单接口均返回标准 JSON，无需鉴权即可在软件内直接集成：</p>
      <div class="code-card">
        <div class="code-card-head">
          <span>HTTP · Endpoints</span>
          <button type="button" class="copy-btn" data-copy="${copyEndpoints}">复制</button>
        </div>
        <pre>GET ${base}api/v1/latest-apk
GET ${base}api/v1/scripts
GET ${base}api/v1/extensions
GET ${base}api/v1/extensions/&lt;slug&gt;/download</pre>
      </div>
    </div>
  </div>
</section>

${latestApkCard}`;

  return layout({
    title: 'AutoLua — 面向 Android 的 Lua 自动化与脚本平台',
    active: 'index',
    me,
    flashes,
    content,
  });
}

function scriptsPage({ me, flashes, scripts, q }) {
  const publishBlock = me
    ? `<details class="card" style="margin-top:20px;">
  <summary style="cursor:pointer; font-weight:600;">发布新 ZIP 脚本</summary>
  <form method="post" action="/scripts" enctype="multipart/form-data" style="margin-top:10px;">
    <div class="grid-2">
      <div>
        <label>脚本名称</label>
        <input type="text" name="name" required placeholder="例如：每日签到助手">
      </div>
      <div>
        <label>版本号</label>
        <input type="text" name="version" value="1.0.0" placeholder="1.0.0">
      </div>
    </div>
    <label>分类</label>
    <select name="category">
      <option value="通用">通用</option>
      <option value="游戏挂机">游戏挂机</option>
      <option value="日常工具">日常工具</option>
      <option value="图像识别">图像识别</option>
    </select>
    <label>简介说明</label>
    <textarea name="description" placeholder="适用分辨率、权限要求与使用说明..."></textarea>
    <label>脚本压缩包（仅限 .zip）</label>
    <input type="file" name="file" accept=".zip" required>
    <div style="margin-top:14px;">
      <button class="btn btn-primary" type="submit">发布脚本</button>
    </div>
  </form>
</details>`
    : `<div class="card" style="margin-top:20px;">
  <span class="muted">登录后即可发布自己的 <code>.zip</code> 脚本。</span>
  <a href="/login?next=%2Fscripts" style="text-decoration:underline; margin-left:6px;">立即登录</a>
</div>`;

  const listHtml = scripts.length
    ? scripts.map((s) => {
      const canDelete = me && (me.role === 'admin' || me.id === s.authorId);
      return `<div class="card row">
      <div style="flex:1; min-width:240px;">
        <div style="display:flex; gap:8px; align-items:center; flex-wrap:wrap;">
          <strong>${esc(s.name)}</strong>
          <span class="badge">v${esc(s.version)}</span>
          <span class="badge">${esc(s.category)}</span>
        </div>
        ${s.description ? `<p class="muted" style="margin:6px 0 0;">${esc(s.description)}</p>` : ''}
        <div class="meta">
          <span>作者：${esc(s.authorName)}</span>
          <span>${esc(fmtSize(s.sizeBytes))}</span>
          <span>下载 ${esc(s.downloads)} 次</span>
          <span>${esc(fmtTime(s.updatedAt))}</span>
        </div>
      </div>
      <div class="actions">
        <a class="btn btn-primary btn-sm" href="/scripts/${esc(s.id)}/download">下载 ZIP</a>
        ${canDelete ? `<form class="inline-form" method="post" action="/scripts/${esc(s.id)}/delete" onsubmit="return confirm('确定删除该脚本吗？');">
            <button class="btn btn-danger" type="submit">删除</button>
          </form>` : ''}
      </div>
    </div>`;
    }).join('\n')
    : `<div class="card muted">暂时没有符合条件的脚本。</div>`;

  const content = `<div class="row" style="align-items:center;">
  <div>
    <h1 style="margin-bottom:4px;">脚本广场</h1>
    <p class="muted" style="margin:0;">下载可导入 AutoLua 的 <code>.zip</code> 脚本包，登录后可发布与管理自己的脚本。</p>
  </div>
  <form method="get" action="/scripts" class="actions">
    <input type="text" name="q" value="${esc(q)}" placeholder="搜索脚本名或描述..." style="width:220px;">
    <button class="btn" type="submit">搜索</button>
  </form>
</div>

${publishBlock}

<div class="list" style="margin-top:20px;">
  ${listHtml}
</div>`;

  return layout({ title: '脚本广场 — AutoLua', active: 'scripts', me, flashes, content });
}

function extensionsPage({ me, flashes, extensions }) {
  const listHtml = extensions.length
    ? extensions.map((e) => `<div class="card row">
      <div style="flex:1; min-width:240px;">
        <div style="display:flex; gap:8px; align-items:center; flex-wrap:wrap;">
          <strong>${esc(e.name)}</strong>
          <span class="badge mono">${esc(e.slug)}</span>
          <span class="badge">v${esc(e.version)}</span>
        </div>
        ${e.description ? `<p class="muted" style="margin:6px 0 0;">${esc(e.description)}</p>` : ''}
        <div class="meta">
          <span>${esc(fmtSize(e.sizeBytes))}</span>
          <span>下载 ${esc(e.downloads)} 次</span>
          <span>${esc(fmtTime(e.updatedAt))}</span>
        </div>
        <div class="muted mono" style="margin-top:4px;">SHA-256: ${esc(e.sha256)}</div>
      </div>
      <div class="actions">
        <a class="btn btn-primary btn-sm" href="/extensions/${encodeURIComponent(e.slug)}/download">下载</a>
      </div>
    </div>`).join('\n')
    : `<div class="card muted">暂无扩展文件，管理员可在后台上传。</div>`;

  const content = `<h1>扩展资源</h1>
<p class="muted">存放软件运行时需要拉取的扩展包、模型文件（如 OCR、引擎权重等）。软件可直接调用 <code>/api/v1/extensions</code> 获取列表与 SHA-256 校验值。</p>

<div class="list" style="margin-top:20px;">
  ${listHtml}
</div>`;

  return layout({ title: '扩展资源 — AutoLua', active: 'extensions', me, flashes, content });
}

function guestbookPage({ me, flashes, messages }) {
  const listHtml = messages.length
    ? messages.map((m) => `<div class="card">
      <div class="row">
        <div>
          <strong>${esc(m.nickname)}</strong>
          <span class="muted" style="margin-left:8px;">${esc(fmtTime(m.createdAt))}</span>
        </div>
        ${me && me.role === 'admin' ? `<form class="inline-form" method="post" action="/guestbook/${esc(m.id)}/delete" onsubmit="return confirm('确定删除该留言吗？');">
            <button class="btn btn-danger" type="submit">删除</button>
          </form>` : ''}
      </div>
      <p style="margin:8px 0 0; white-space:pre-wrap;">${esc(m.message)}</p>
      ${m.contact ? `<div class="meta"><span>联系：${esc(m.contact)}</span></div>` : ''}
    </div>`).join('\n')
    : `<div class="card muted">还没有留言，欢迎留下第一条反馈。</div>`;

  const content = `<h1>匿名留言板</h1>
<p class="muted">无需登录，可直接提交问题反馈、Bug 报告或脚本需求。</p>

<div class="card" style="margin-top:18px;">
  <form method="post" action="/guestbook">
    <div class="grid-2">
      <div>
        <label>昵称（留空为“匿名用户”）</label>
        <input type="text" name="nickname" placeholder="匿名用户" maxlength="32">
      </div>
      <div>
        <label>联系方式（选填，仅留作回复参考）</label>
        <input type="text" name="contact" placeholder="邮箱 / QQ / Telegram" maxlength="80">
      </div>
    </div>
    <label>留言内容</label>
    <textarea name="message" required maxlength="1000" placeholder="写下你的想法、遇到的问题或机型信息..."></textarea>
    <div style="margin-top:12px;">
      <button class="btn btn-primary" type="submit">提交留言</button>
    </div>
  </form>
</div>

<div class="list" style="margin-top:24px;">
  ${listHtml}
</div>`;

  return layout({ title: '匿名留言板 — AutoLua', active: 'guestbook', me, flashes, content });
}

function authPage({ me, flashes, mode }) {
  const isRegister = mode === 'register';
  const content = `<div class="card" style="max-width:420px; margin:24px auto;">
  <h1 style="font-size:24px;">${isRegister ? '创建账号' : '账号登录'}</h1>
  <p class="muted" style="margin-top:0;">
    ${isRegister
    ? '注册后可发布 ZIP 脚本；若系统暂无账号，首个注册用户将自动成为管理员。'
    : '登录以发布脚本或进入后台更新文件。'}
  </p>
  <form method="post">
    <label>用户名</label>
    <input type="text" name="username" required minlength="3" maxlength="24" autofocus>
    <label>密码</label>
    <input type="password" name="password" required minlength="6">
    <div style="margin-top:16px;">
      <button class="btn btn-primary" type="submit" style="width:100%;">
        ${isRegister ? '注册并登录' : '登录'}
      </button>
    </div>
  </form>
  <p class="muted" style="text-align:center; margin:16px 0 0;">
    ${isRegister
    ? '已有账号？<a href="/login" style="text-decoration:underline;">去登录</a>'
    : '还没有账号？<a href="/register" style="text-decoration:underline;">去注册</a>'}
  </p>
</div>`;

  return layout({
    title: `${isRegister ? '注册' : '登录'} — AutoLua`,
    active: 'auth',
    me,
    flashes,
    content,
  });
}

function adminPage({ me, flashes, apks, extensions, scripts, messages, tokens }) {
  const apkRows = apks.length
    ? apks.map((a) => `<tr>
        <td>${esc(a.version)}</td>
        <td class="mono">${esc(a.abi)}</td>
        <td>${esc(a.buildType)}</td>
        <td>${esc(fmtSize(a.sizeBytes))}</td>
        <td>${esc(a.downloads)}</td>
        <td>${a.isLatest ? '<span class="badge">最新</span>' : ''}</td>
        <td>
          <a href="/download/apk/${esc(a.id)}" class="muted" style="margin-right:8px;">下载</a>
          <form class="inline-form" method="post" action="/admin/apk/${esc(a.id)}/delete" onsubmit="return confirm('确认删除？');">
            <button class="btn btn-danger" type="submit">删除</button>
          </form>
        </td>
      </tr>`).join('\n')
    : `<tr><td colspan="7" class="muted">暂无 APK</td></tr>`;

  const extRows = extensions.length
    ? extensions.map((e) => `<tr>
        <td class="mono">${esc(e.slug)}</td>
        <td>${esc(e.name)}</td>
        <td>${esc(e.version)}</td>
        <td>${esc(fmtSize(e.sizeBytes))}</td>
        <td>${esc(e.downloads)}</td>
        <td>
          <a href="/extensions/${encodeURIComponent(e.slug)}/download" class="muted" style="margin-right:8px;">下载</a>
          <form class="inline-form" method="post" action="/admin/extension/${esc(e.id)}/delete" onsubmit="return confirm('确认删除？');">
            <button class="btn btn-danger" type="submit">删除</button>
          </form>
        </td>
      </tr>`).join('\n')
    : `<tr><td colspan="6" class="muted">暂无扩展</td></tr>`;

  const tokenRows = tokens.length
    ? tokens.map((t) => `<tr>
        <td>${esc(t.label)}</td>
        <td class="mono">${esc(t.tokenPrefix)}</td>
        <td>${esc(fmtTime(t.createdAt))}</td>
        <td>
          <form class="inline-form" method="post" action="/admin/tokens/${esc(t.id)}/delete">
            <button class="btn btn-danger" type="submit">吊销</button>
          </form>
        </td>
      </tr>`).join('\n')
    : `<tr><td colspan="4" class="muted">暂无令牌</td></tr>`;

  const content = `<h1>后台文件更新中心</h1>
<p class="muted">直接通过浏览器上传/更新 APK、软件扩展资源与管理脚本/留言，也支持通过 API Token 自动化上传。</p>

<div class="grid-2" style="margin-top:18px;">
  <div class="card">
    <h3>上传 / 更新 APK</h3>
    <form method="post" action="/admin/upload/apk" enctype="multipart/form-data">
      <div class="grid-2" style="gap:10px;">
        <div>
          <label>版本号</label>
          <input type="text" name="version" required placeholder="例如 1.1.37">
        </div>
        <div>
          <label>架构 (ABI)</label>
          <select name="abi">
            <option value="arm64-v8a">arm64-v8a</option>
            <option value="universal">universal</option>
            <option value="armeabi-v7a">armeabi-v7a</option>
            <option value="x86_64">x86_64</option>
          </select>
        </div>
      </div>
      <label>构建类型</label>
      <select name="build_type">
        <option value="release">release（正式版）</option>
        <option value="debug">debug（测试版）</option>
      </select>
      <label>更新说明</label>
      <textarea name="changelog" placeholder="本版本更新内容..."></textarea>
      <label>APK 文件（支持 .apk / .zip）</label>
      <input type="file" name="file" accept=".apk,.zip" required>
      <div style="margin-top:12px;">
        <button class="btn btn-primary" type="submit">上传并设为最新</button>
      </div>
    </form>
  </div>

  <div class="card">
    <h3>上传 / 覆盖扩展文件</h3>
    <form method="post" action="/admin/upload/extension" enctype="multipart/form-data">
      <div class="grid-2" style="gap:10px;">
        <div>
          <label>标识 (slug，同名自动覆盖)</label>
          <input type="text" name="slug" required placeholder="例如 ocr-pack">
        </div>
        <div>
          <label>版本号</label>
          <input type="text" name="version" value="1.0.0">
        </div>
      </div>
      <label>显示名称</label>
      <input type="text" name="name" placeholder="例如 OCR 识别模型包">
      <label>说明</label>
      <textarea name="description" placeholder="用途与解压路径说明..."></textarea>
      <label>扩展文件（任意格式）</label>
      <input type="file" name="file" required>
      <div style="margin-top:12px;">
        <button class="btn btn-primary" type="submit">上传扩展</button>
      </div>
    </form>
  </div>
</div>

<h2>已上传 APK</h2>
<div class="card table-wrap">
  <table>
    <thead><tr><th>版本</th><th>架构</th><th>类型</th><th>体积</th><th>下载</th><th>状态</th><th>操作</th></tr></thead>
    <tbody>
      ${apkRows}
    </tbody>
  </table>
</div>

<h2>已上传扩展资源</h2>
<div class="card table-wrap">
  <table>
    <thead><tr><th>Slug</th><th>名称</th><th>版本</th><th>体积</th><th>下载</th><th>操作</th></tr></thead>
    <tbody>
      ${extRows}
    </tbody>
  </table>
</div>

<h2>API 上传令牌（用于自动化/脚本直传）</h2>
<div class="card">
  <form method="post" action="/admin/tokens/create" class="actions" style="margin-bottom:12px;">
    <input type="text" name="label" placeholder="令牌备注（如 CI / 本地电脑）" style="max-width:260px;">
    <button class="btn btn-primary btn-sm" type="submit">生成新令牌</button>
  </form>
  <div class="table-wrap">
    <table>
      <thead><tr><th>备注</th><th>前缀</th><th>创建时间</th><th>操作</th></tr></thead>
      <tbody>
        ${tokenRows}
      </tbody>
    </table>
  </div>
  <pre>curl -X POST https://你的域名/api/v1/admin/upload \\
  -H "Authorization: Bearer 你的令牌" \\
  -F "kind=apk" -F "version=1.1.37" -F "abi=arm64-v8a" -F "file=@AutoLua.apk"</pre>
</div>`;

  return layout({ title: '后台管理 — AutoLua', active: 'admin', me, flashes, content });
}

function errorPage({ me, flashes, status, message }) {
  const content = `<div class="card" style="max-width:520px; margin:40px auto; text-align:center;">
  <h1 style="font-size:24px;">${esc(status)}</h1>
  <p class="muted">${esc(message)}</p>
  <div class="actions" style="justify-content:center; margin-top:12px;">
    <a class="btn btn-primary" href="/">返回首页</a>
  </div>
</div>`;

  return layout({ title: `${status} — AutoLua`, active: 'error', me, flashes, content });
}

const pages = {
  index: indexPage,
  scripts: scriptsPage,
  extensions: extensionsPage,
  guestbook: guestbookPage,
  auth: authPage,
  admin: adminPage,
  error: errorPage,
};

function render(view, data) {
  const fn = pages[view];
  if (!fn) throw new Error(`unknown view: ${view}`);
  return fn(data);
}

module.exports = { render, esc, fmtSize, fmtTime };
