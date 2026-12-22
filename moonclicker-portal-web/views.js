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

  const userArea = me
    ? `<span class="badge">${esc(me.username)}</span>
          <form class="inline-form" method="post" action="/logout">
            <button class="link-btn" type="submit">退出</button>
          </form>`
    : `<a class="btn btn-sm" href="/login">登录 / 注册</a>`;

  return `<!doctype html>
<html lang="zh-CN">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${esc(title)}</title>
  <style>${styles}</style>
</head>
<body>
  <header class="nav">
    <div class="container nav-inner">
      <a class="brand" href="/">
        <span class="brand-icon">A</span>
        <span>AutoLua</span>
      </a>
      <nav class="nav-links">
        ${navLink('/', '介绍', active, 'index')}
        ${navLink('/scripts', '脚本', active, 'scripts')}
        ${navLink('/extensions', '扩展资源', active, 'extensions')}
        ${navLink('/guestbook', '留言板', active, 'guestbook')}
        ${me && me.role === 'admin' ? navLink('/admin', '后台', active, 'admin') : ''}
      </nav>
      <div class="nav-auth">
        ${userArea}
      </div>
    </div>
  </header>

  <main class="container">
    ${flashHtml}
    ${content}
  </main>

  <footer class="footer">
    <div class="container row">
      <span>AutoLua · MoonClicker Android Lua 自动化平台</span>
      <span class="mono">API: /api/v1/latest-apk · /api/v1/scripts · /api/v1/extensions</span>
    </div>
  </footer>
</body>
</html>`;
}

function indexPage({ me, flashes, latestApk, recentScripts, stats }) {
  const heroPill = latestApk
    ? `<span>v${esc(latestApk.version)} · ${esc(latestApk.abi)} · SHA-256: ${esc(latestApk.sha256.slice(0, 16))}...</span>`
    : `<span>MoonClicker Android Lua 引擎 · 就绪</span>`;

  const heroActions = latestApk
    ? `<a class="btn btn-primary" href="/download/latest">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>
        下载最新版 v${esc(latestApk.version)}
      </a>`
    : `<a class="btn btn-primary" href="/admin">前往后台上传首个 APK</a>`;

  const heroMeta = latestApk
    ? `<p class="muted" style="margin-top:16px;">
      ${esc(latestApk.buildType)} · ${esc(fmtSize(latestApk.sizeBytes))} · 累计下载 ${esc(latestApk.downloads)} 次
      ${latestApk.changelog ? ` · ${esc(latestApk.changelog)}` : ''}
    </p>`
    : `<p class="muted" style="margin-top:16px;">支持 Android 无障碍 / Shizuku / Root · 支持 arm64-v8a 原生加速</p>`;

  const content = `<section class="hero">
  <div class="hero-pill">
    <span class="hero-dot"></span>
    ${heroPill}
  </div>

  <h1 class="hero-title">AutoLua</h1>
  <p class="hero-lead">
    轻量、高性能的 Android Lua 自动化与图色脚本引擎。原生 C++ 图色识别、多通道拟人触控、定时启停闭环、自动落盘日志与 Workbench MCP 远程调试一体打通。
  </p>

  <div class="actions actions-center">
    ${heroActions}
    <a class="btn" href="/scripts">浏览脚本广场</a>
    <a class="btn" href="/guestbook">匿名留言</a>
  </div>

  ${heroMeta}
</section>

<section style="margin-top:8px;">
  <div class="grid">
    <div class="card card-hover">
      <div class="muted">APK 发布版本</div>
      <div class="stat-num">${esc(stats.apks)}</div>
      <div class="muted">arm64 原生优化包</div>
    </div>
    <div class="card card-hover">
      <div class="muted">社区共享脚本</div>
      <div class="stat-num">${esc(stats.scripts)}</div>
      <div class="muted">一键导入 .zip 脚本</div>
    </div>
    <div class="card card-hover">
      <div class="muted">扩展资源组件</div>
      <div class="stat-num">${esc(stats.extensions)}</div>
      <div class="muted">支持 App 自动拉取</div>
    </div>
    <div class="card card-hover">
      <div class="muted">留言与反馈</div>
      <div class="stat-num">${esc(stats.messages)}</div>
      <div class="muted">免登录匿名提交</div>
    </div>
  </div>
</section>

<h2>核心能力</h2>
<div class="grid-2">
  <div class="card card-hover">
    <div class="feature-head">
      <span class="icon-well ic-cyan">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/></svg>
      </span>
      <h3 style="margin:0;">原生图色与多尺度引擎</h3>
    </div>
    <p class="muted" style="margin:0;">基于 C++ / OpenCV 的区域找图、多分辨率自适应匹配（<code>vision.find_image_multi_scale</code>）与十六进制多点找色（<code>color.*</code>），内置帧缓冲池降低 GC 与 OOM 风险。</p>
  </div>

  <div class="card card-hover">
    <div class="feature-head">
      <span class="icon-well ic-violet">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 2v4"/><path d="M12 18v4"/><path d="M4.93 4.93l2.83 2.83"/><path d="M16.24 16.24l2.83 2.83"/><path d="M2 12h4"/><path d="M18 12h4"/></svg>
      </span>
      <h3 style="margin:0;">多通道注入与拟人触控</h3>
    </div>
    <p class="muted" style="margin:0;">兼容无障碍、Shizuku 与常驻 Root Shell 通道；内置贝塞尔曲线滑动与随机偏移点击（<code>input.human_tap</code> / <code>input.human_swipe</code>），以及中文与 Emoji 输入（<code>input.type</code>）。</p>
  </div>

  <div class="card card-hover">
    <div class="feature-head">
      <span class="icon-well ic-emerald">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15 15"/></svg>
      </span>
      <h3 style="margin:0;">定时启停与安全护栏</h3>
    </div>
    <p class="muted" style="margin:0;">完整支持 5 段 Cron 定时启动、定时停止、最长运行时长自动停止与重启自恢复；配备低电量/高温保护与音量下键一键急停。</p>
  </div>

  <div class="card card-hover">
    <div class="feature-head">
      <span class="icon-well ic-indigo">
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="4" width="18" height="14" rx="2"/><line x1="8" y1="21" x2="16" y2="21"/><line x1="12" y1="18" x2="12" y2="21"/></svg>
      </span>
      <h3 style="margin:0;">持久化日志与 MCP 远程联调</h3>
    </div>
    <p class="muted" style="margin:0;">脚本运行日志自动落盘与滚动裁剪，支持跨重启回溯；内置 Workbench MCP 接口，支持读取脚本模板图片、管理定时规则、调整变量并在 REPL 实时验证。</p>
  </div>
</div>

<h2>快速上手</h2>
<div class="card">
  <ol style="margin:0; padding-left:20px; color:var(--text-soft); font-size:14px;">
    <li style="margin-bottom:6px;">下载安装最新 <code>arm64-v8a</code> Release 版 APK，按引导授权 Shizuku、Root 或无障碍服务。</li>
    <li style="margin-bottom:6px;">在「扩展资源」页下载或通过 <code>/api/v1/extensions</code> 让软件自动拉取 OCR / 引擎依赖文件。</li>
    <li style="margin-bottom:6px;">前往「脚本」下载 <code>.zip</code> 脚本直接导入运行，登录后也可上传分享自己的脚本。</li>
    <li>遇到适配问题或建议，随时在「留言板」免登录匿名反馈。</li>
  </ol>
</div>`;

  return layout({
    title: 'AutoLua — 暗黑极客风 Android Lua 自动化平台',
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
