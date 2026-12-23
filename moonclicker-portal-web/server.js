'use strict';

const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const express = require('express');
const multer = require('multer');

const store = require('./store');
const archive = require('./archive');
const { renderPage, buildUrl, externalUrl } = require('./render');

const {
  APK_DIR,
  SCRIPT_DIR,
  EXT_DIR,
  UPLOAD_TMP_DIR,
  MAX_UPLOAD_MB,
  formatSize,
} = store;

const APK_ABIS = ['arm64-v8a', 'universal', 'x86_64', 'x86', 'armeabi-v7a'];
const SCRIPT_CATEGORIES = ['通用', '游戏', '日常', '图色', '工具'];
const GUESTBOOK_CATEGORIES = ['讨论', 'Bug 反馈', '功能建议', '脚本求助'];
const USERNAME_RE = /^[a-zA-Z0-9_\u4e00-\u9fa5]{3,24}$/;
const APP_STARTED_AT = store.APP_STARTED_AT;

const FAVICON_SVG = (
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">'
  + '<rect width="64" height="64" rx="14" fill="#09090b"/>'
  + '<path d="M32 14L48 48H40.6L37.2 40.4H26.8L23.4 48H16L32 14ZM32 24.4L29.1 34.4H34.9L32 24.4Z" fill="#fafafa"/>'
  + '<circle cx="46" cy="18" r="4.5" fill="#22d3ee"/>'
  + '</svg>'
);

// ----------------- 会话 / CSRF -----------------

const sessions = new Map();

function parseCookies(header) {
  const out = {};
  String(header || '').split(';').forEach((part) => {
    const idx = part.indexOf('=');
    if (idx <= 0) return;
    const key = part.slice(0, idx).trim();
    const value = part.slice(idx + 1).trim();
    if (key) out[key] = decodeURIComponent(value);
  });
  return out;
}

function newSession() {
  return {
    user_id: null,
    _csrf_token: null,
    flashes: [],
    gb_draft: null,
    new_token_once: null,
  };
}

function sessionMiddleware(req, res, next) {
  const cookies = parseCookies(req.headers.cookie);
  let sid = cookies.sid;
  let session = sid ? sessions.get(sid) : null;
  if (!session) {
    sid = crypto.randomBytes(24).toString('hex');
    session = newSession();
    sessions.set(sid, session);
    res.cookie('sid', sid, { httpOnly: true, sameSite: 'lax', path: '/' });
  }
  req.session = session;
  next();
}

function clearSession(session) {
  session.user_id = null;
  session._csrf_token = null;
  session.flashes = [];
  session.gb_draft = null;
  session.new_token_once = null;
}

function flash(session, message, category = 'message') {
  session.flashes.push({ category, message });
}

function getCsrfToken(session) {
  if (!session._csrf_token) session._csrf_token = store.urlSafeToken(32);
  return session._csrf_token;
}

function constantTimeEqual(a, b) {
  const bufA = Buffer.from(String(a), 'utf8');
  const bufB = Buffer.from(String(b), 'utf8');
  if (bufA.length !== bufB.length) return false;
  return crypto.timingSafeEqual(bufA, bufB);
}

function verifyCsrf(req, res, next) {
  const sent = (req.body && req.body.csrf_token) || req.get('x-csrf-token') || '';
  const expected = req.session._csrf_token || '';
  if (!expected || !constantTimeEqual(sent, expected)) {
    flash(req.session, '表单安全校验已过期，请刷新页面后重试。', 'warn');
    renderError(req, res, 400);
    return;
  }
  next();
}

function csrfGuard(req, res, next) {
  if (!['POST', 'PUT', 'PATCH', 'DELETE'].includes(req.method)) {
    next();
    return;
  }
  if (req.path.startsWith('/api/')) {
    next();
    return;
  }
  if (req.is('multipart/form-data')) {
    req.csrfDeferred = true;
    next();
    return;
  }
  verifyCsrf(req, res, next);
}

function deferredCsrf(req, res, next) {
  if (!req.csrfDeferred) {
    next();
    return;
  }
  verifyCsrf(req, res, next);
}

// ----------------- 用户与权限 -----------------

function currentUser(req) {
  const uid = req.session ? req.session.user_id : null;
  if (!uid) return null;
  const user = store.find('users', (u) => u.id === uid);
  if (!user) {
    if (req.session) req.session.user_id = null;
    return null;
  }
  return {
    id: user.id,
    username: user.username,
    role: user.role,
    created_at: user.created_at,
  };
}

function requireLogin(req, res, next) {
  if (!currentUser(req)) {
    flash(req.session, '请先登录账号后再继续操作。', 'warn');
    res.redirect(buildUrl('login', { next: requestPath(req) }, req));
    return;
  }
  req.currentUser = currentUser(req);
  next();
}

function requireAdmin(req, res, next) {
  const user = currentUser(req);
  if (!user) {
    flash(req.session, '请先使用管理员账号登录。', 'warn');
    res.redirect(buildUrl('login', { next: requestPath(req) }, req));
    return;
  }
  if (user.role !== 'admin') {
    renderError(req, res, 403);
    return;
  }
  req.currentUser = user;
  next();
}

function requestPath(req) {
  return (req.originalUrl || '/').split('?')[0];
}

function hasValidApiToken(req) {
  const auth = req.get('authorization') || '';
  let token = '';
  if (auth.toLowerCase().startsWith('bearer ')) token = auth.slice(7).trim();
  if (!token) token = (req.get('x-api-token') || '').trim();
  if (!token) return false;
  const tokenHash = store.sha256(token);
  return Boolean(store.find('tokens', (t) => t.token_hash === tokenHash));
}

function apiAdminAuthorized(req) {
  const user = currentUser(req);
  return Boolean((user && user.role === 'admin') || hasValidApiToken(req));
}

// ----------------- 错误页面 -----------------

const ERROR_PAGES = {
  400: { title: '请求无效', detail: '提交的参数或安全令牌校验未通过，请返回上一页刷新后重试。' },
  403: { title: '无权访问', detail: '当前账号没有执行该操作的权限，请切换管理员账号或返回首页。' },
  404: { title: '页面不存在', detail: '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。' },
  413: { title: '文件超出大小限制', detail: `单个上传文件不能超过 ${MAX_UPLOAD_MB}\u00a0MB，请压缩后重新上传。` },
  500: { title: '服务器内部错误', detail: '处理请求时发生意外错误，请稍后重试或查看服务日志。' },
};

function renderError(req, res, code) {
  const meta = ERROR_PAGES[code] || ERROR_PAGES[500];
  renderPage(req, res, 'error.html', { code, title: meta.title, detail: meta.detail }, code);
}

// ----------------- 通用查询 -----------------

function trimArg(value) {
  if (value === undefined || value === null) return '';
  if (Array.isArray(value)) return String(value[0] || '').trim();
  return String(value).trim();
}

function likeMatch(value, keyword) {
  return String(value == null ? '' : value).toLowerCase().includes(keyword.toLowerCase());
}

function byIdDesc(a, b) {
  return b.id - a.id;
}

function queryApks(q, abi, buildType, sort) {
  let rows = store.all('apks').slice();
  if (q) {
    rows = rows.filter((r) => likeMatch(r.version, q) || likeMatch(r.changelog, q) || likeMatch(r.abi, q));
  }
  if (abi) rows = rows.filter((r) => r.abi === abi);
  if (buildType === 'release' || buildType === 'debug') {
    rows = rows.filter((r) => r.build_type === buildType);
  }
  if (sort === 'downloads') {
    rows.sort((a, b) => (b.downloads - a.downloads) || byIdDesc(a, b));
  } else {
    rows.sort((a, b) => ((b.is_latest ? 1 : 0) - (a.is_latest ? 1 : 0)) || byIdDesc(a, b));
  }
  return rows;
}

function queryScripts(q, cat, sort, author = '') {
  let rows = store.all('scripts').slice();
  if (q) {
    rows = rows.filter((r) => likeMatch(r.name, q) || likeMatch(r.description, q) || likeMatch(r.author_name, q));
  }
  if (cat) rows = rows.filter((r) => r.category === cat);
  if (author) rows = rows.filter((r) => r.author_name === author);
  if (sort === 'downloads') {
    rows.sort((a, b) => (b.downloads - a.downloads) || (b.updated_at - a.updated_at) || byIdDesc(a, b));
  } else {
    rows.sort((a, b) => (b.updated_at - a.updated_at) || byIdDesc(a, b));
  }
  return rows;
}

function scriptCategoryCounts() {
  const counts = {};
  for (const row of store.all('scripts')) {
    counts[row.category] = (counts[row.category] || 0) + 1;
  }
  return counts;
}

function queryExtensions(q, sort) {
  let rows = store.all('extensions').slice();
  if (q) {
    rows = rows.filter((r) => likeMatch(r.name, q) || likeMatch(r.slug, q) || likeMatch(r.description, q));
  }
  if (sort === 'downloads') {
    rows.sort((a, b) => (b.downloads - a.downloads) || (b.updated_at - a.updated_at) || byIdDesc(a, b));
  } else if (sort === 'size') {
    rows.sort((a, b) => (b.size_bytes - a.size_bytes) || (b.updated_at - a.updated_at) || byIdDesc(a, b));
  } else {
    rows.sort((a, b) => (b.updated_at - a.updated_at) || byIdDesc(a, b));
  }
  return rows;
}

function queryGuestbook(q, cat, repliedOnly = false, limit = 100) {
  let rows = store.all('guestbook').slice();
  if (q) {
    rows = rows.filter((r) => likeMatch(r.nickname, q) || likeMatch(r.message, q) || likeMatch(r.admin_reply, q));
  }
  if (GUESTBOOK_CATEGORIES.includes(cat)) rows = rows.filter((r) => r.category === cat);
  if (repliedOnly) rows = rows.filter((r) => r.admin_reply !== '');
  rows.sort(byIdDesc);
  const cap = Math.max(1, Math.min(Number.parseInt(limit, 10) || 0, 200));
  return rows.slice(0, cap);
}

function latestApk() {
  const rows = store.filter('apks', (r) => r.is_latest === 1).sort(byIdDesc);
  return rows.length ? rows[0] : null;
}

function aggregate(list) {
  return list.reduce((acc, row) => {
    acc.cnt += 1;
    acc.dl += row.downloads || 0;
    acc.sz += row.size_bytes || 0;
    return acc;
  }, { cnt: 0, dl: 0, sz: 0 });
}

function isoDate(ts) {
  const value = ts && ts > 0 ? ts : Math.floor(Date.now() / 1000);
  return new Date(value * 1000).toISOString().slice(0, 10);
}

function rfc3339(ts) {
  const value = ts && ts > 0 ? ts : Math.floor(Date.now() / 1000);
  return `${new Date(value * 1000).toISOString().slice(0, 19)}Z`;
}

function escapeXml(text) {
  return String(text == null ? '' : text)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;');
}

function safeRedirectTarget(req, fallbackEndpoint, values = {}) {
  const ref = req.get('referer') || '';
  if (ref) {
    try {
      const parsed = new URL(ref);
      const host = req.headers.host || '';
      if (!parsed.host || parsed.host === host) {
        let out = parsed.pathname || '/';
        if (parsed.search) out += parsed.search;
        if (out.startsWith('/') && !out.startsWith('//')) return out;
      }
    } catch {
      /* 非法 referrer 时回退 */
    }
  }
  return buildUrl(fallbackEndpoint, values, req);
}

function formatUptime(seconds) {
  const secs = Math.max(0, Math.floor(seconds));
  const days = Math.floor(secs / 86400);
  const hours = Math.floor((secs % 86400) / 3600);
  const minutes = Math.floor((secs % 3600) / 60);
  if (days > 0) return `${days} 天 ${hours} 小时`;
  if (hours > 0) return `${hours} 小时 ${minutes} 分钟`;
  if (minutes > 0) return `${minutes} 分钟`;
  return '< 1 分钟';
}

function systemHealth() {
  let dbSize = 0;
  try {
    dbSize = Buffer.byteLength(JSON.stringify(store.collections));
  } catch {
    dbSize = 0;
  }

  let diskFree = 0;
  let diskTotal = 0;
  let diskUsedPct = 0;
  try {
    const stat = fs.statfsSync(store.DATA_DIR);
    diskFree = stat.bfree * stat.bsize;
    diskTotal = stat.blocks * stat.bsize;
    const used = diskTotal - diskFree;
    diskUsedPct = diskTotal > 0 ? Math.round((used / diskTotal) * 1000) / 10 : 0;
  } catch {
    /* 平台不支持 statfs 时保持 0 */
  }

  const uptimeSecs = Math.max(0, Math.floor(Date.now() / 1000) - APP_STARTED_AT);
  return {
    db_size_bytes: dbSize,
    db_size_formatted: formatSize(dbSize),
    journal_mode: 'MEMORY',
    sqlite_version: 'in-memory store',
    python_version: process.version,
    uptime_seconds: uptimeSecs,
    uptime_formatted: formatUptime(uptimeSecs),
    max_upload_mb: MAX_UPLOAD_MB,
    disk_free_bytes: diskFree,
    disk_free_formatted: formatSize(diskFree),
    disk_total_formatted: formatSize(diskTotal),
    disk_used_pct: diskUsedPct,
    disk_warn: diskUsedPct >= 85.0,
  };
}

function adminMetrics() {
  const apkAgg = aggregate(store.all('apks'));
  const extAgg = aggregate(store.all('extensions'));
  const scrAgg = aggregate(store.all('scripts'));
  const pendingGuestbook = store.filter('guestbook', (r) => !r.admin_reply || r.admin_reply === '').length;

  const totalDownloads = apkAgg.dl + extAgg.dl + scrAgg.dl;
  const totalStorage = apkAgg.sz + extAgg.sz + scrAgg.sz;
  const pct = (value) => (totalStorage > 0 ? Math.round((value / totalStorage) * 1000) / 10 : 0);

  return {
    total_downloads: totalDownloads,
    total_storage_bytes: totalStorage,
    total_storage_formatted: formatSize(totalStorage),
    storage_breakdown: {
      apks: { bytes: apkAgg.sz, formatted: formatSize(apkAgg.sz), pct: pct(apkAgg.sz) },
      extensions: { bytes: extAgg.sz, formatted: formatSize(extAgg.sz), pct: pct(extAgg.sz) },
      scripts: { bytes: scrAgg.sz, formatted: formatSize(scrAgg.sz), pct: pct(scrAgg.sz) },
    },
    pending_guestbook: pendingGuestbook,
    counts: {
      apks: apkAgg.cnt,
      extensions: extAgg.cnt,
      scripts: scrAgg.cnt,
      guestbook: store.all('guestbook').length,
      tokens: store.all('tokens').length,
      users: store.all('users').length,
    },
    system: systemHealth(),
  };
}

// ----------------- 应用与中间件 -----------------

const app = express();
app.set('trust proxy', true);
app.disable('x-powered-by');
app.use(express.urlencoded({ extended: false }));

app.use(sessionMiddleware);
app.use((req, res, next) => {
  req.currentUser = currentUser(req);
  req.csrfToken = getCsrfToken(req.session);
  next();
});
app.use(csrfGuard);

const upload = multer({
  dest: UPLOAD_TMP_DIR,
  limits: { fileSize: MAX_UPLOAD_MB * 1024 * 1024 },
});

function discardUpload(file) {
  if (!file || !file.path) return;
  try {
    fs.unlinkSync(file.path);
  } catch {
    /* ignore */
  }
}

function persistUpload(file, destDir, allowedExts) {
  const [storedName] = store.safeStoreName(file.originalname, allowedExts);
  const dest = path.join(destDir, storedName);
  fs.renameSync(file.path, dest);
  return { storedName, dest };
}

function sendStoredFile(res, dir, filename, downloadName, headers = null) {
  const abs = path.join(dir, filename);
  let stat;
  try {
    stat = fs.statSync(abs);
  } catch {
    return false;
  }
  if (!stat.isFile()) return false;
  if (headers) res.set(headers);
  res.download(abs, downloadName);
  return true;
}

function isZipFile(filePath) {
  try {
    const stat = fs.statSync(filePath);
    if (!stat.isFile()) return false;
    const fd = fs.openSync(filePath, 'r');
    try {
      const tailSize = Math.min(stat.size, 66000);
      const buf = Buffer.alloc(tailSize);
      fs.readSync(fd, buf, 0, tailSize, stat.size - tailSize);
      return buf.includes(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
    } finally {
      fs.closeSync(fd);
    }
  } catch {
    return false;
  }
}

// ----------------- 首页与 APK 下载 -----------------

app.get('/', (req, res) => {
  const gbCount = store.all('guestbook').length;
  renderPage(req, res, 'index.html', {
    latest_apk: latestApk(),
    recent_scripts: store.all('scripts').slice().sort((a, b) => (b.updated_at - a.updated_at) || byIdDesc(a, b)).slice(0, 6),
    stats: {
      apks: store.all('apks').length,
      scripts: store.all('scripts').length,
      extensions: store.all('extensions').length,
      guestbook: gbCount,
      messages: gbCount,
    },
  });
});

app.get('/releases', (req, res) => {
  const q = trimArg(req.query.q);
  const abi = trimArg(req.query.abi);
  let buildType = trimArg(req.query.build_type).toLowerCase();
  if (buildType !== 'release' && buildType !== 'debug') buildType = '';
  let sort = trimArg(req.query.sort).toLowerCase() || 'newest';
  if (sort !== 'newest' && sort !== 'downloads') sort = 'newest';

  const rows = queryApks(q, abi, buildType, sort);
  const latest = latestApk();
  const existingAbis = Array.from(new Set(store.all('apks').map((r) => r.abi))).sort();
  const abiOptions = Array.from(new Set([...APK_ABIS, ...existingAbis]));

  renderPage(req, res, 'releases.html', {
    releases: rows,
    latest_apk: latest,
    abi_options: abiOptions,
    total_count: store.all('apks').length,
    total_downloads: store.all('apks').reduce((sum, r) => sum + (r.downloads || 0), 0),
    q,
    active_abi: abi,
    active_build_type: buildType,
    active_sort: sort,
  });
});

app.get('/download/latest', (req, res) => {
  const apk = latestApk();
  if (!apk) {
    flash(req.session, '暂无可下载的 APK，请管理员前往后台上传。', 'warn');
    res.redirect(buildUrl('index', {}, req));
    return;
  }
  const ext = store.pathExt(apk.filename) || '.apk';
  const downloadName = `AutoLua_${apk.version}_${apk.abi}${ext}`;
  if (!sendStoredFile(res, APK_DIR, apk.filename, downloadName)) {
    flash(req.session, '安装包文件在磁盘中缺失，请联系管理员重新上传。', 'error');
    res.redirect(buildUrl('index', {}, req));
    return;
  }
  apk.downloads = (apk.downloads || 0) + 1;
});

app.get('/download/apk/:apk_id(\\d+)', (req, res) => {
  const apkId = Number(req.params.apk_id);
  const apk = store.find('apks', (r) => r.id === apkId);
  if (!apk) {
    renderError(req, res, 404);
    return;
  }
  const ext = store.pathExt(apk.filename) || '.apk';
  const downloadName = `AutoLua_${apk.version}_${apk.abi}${ext}`;
  if (!sendStoredFile(res, APK_DIR, apk.filename, downloadName)) {
    renderError(req, res, 404);
    return;
  }
  apk.downloads = (apk.downloads || 0) + 1;
});

// ----------------- 账号闭环 -----------------

app.get('/api/v1/auth/check-username', (req, res) => {
  const username = trimArg(req.query.u);
  if (!username) {
    res.json({ valid: false, available: false, message: '请输入用户名' });
    return;
  }
  if (!USERNAME_RE.test(username)) {
    res.json({ valid: false, available: false, message: '需为 3~24 位字母、数字、下划线或中文' });
    return;
  }
  if (store.find('users', (u) => u.username === username)) {
    res.json({ valid: true, available: false, message: '该用户名已被注册，请换一个或直接登录' });
    return;
  }
  res.json({ valid: true, available: true, message: '用户名可用' });
});

app.get('/register', (req, res) => {
  if (currentUser(req)) {
    res.redirect(buildUrl('account', {}, req));
    return;
  }
  renderPage(req, res, 'auth.html', {
    mode: 'register',
    username: '',
    is_first_user: store.all('users').length === 0,
  });
});

app.post('/register', (req, res) => {
  if (currentUser(req)) {
    res.redirect(buildUrl('account', {}, req));
    return;
  }
  const isFirstUser = store.all('users').length === 0;
  const username = trimArg(req.body.username);
  const password = String(req.body.password || '');
  const confirm = String(req.body.confirm_password || '');

  const fail = (message) => {
    flash(req.session, message, 'error');
    renderPage(req, res, 'auth.html', { mode: 'register', username, is_first_user: isFirstUser });
  };

  if (!USERNAME_RE.test(username)) {
    fail('用户名需为 3~24 位字母、数字、下划线或中文，请修改后重试。');
    return;
  }
  if (password.length < 6) {
    fail('密码长度至少 6 位，请重新设置。');
    return;
  }
  if (password !== confirm) {
    fail('两次输入的密码不一致，请核对后重试。');
    return;
  }
  if (store.find('users', (u) => u.username === username)) {
    fail('该用户名已被注册，请换一个用户名或直接登录。');
    return;
  }

  const userCount = store.all('users').length;
  const role = userCount === 0 ? 'admin' : 'user';
  const created = store.insert('users', {
    username,
    password_hash: store.scryptPassword(password),
    role,
    created_at: store.now(),
  });
  req.session.user_id = created.id;
  flash(req.session, `注册成功，已自动登录。${role === 'admin' ? '首个账号已自动授予管理员权限。' : ''}`, 'ok');

  if (role === 'admin') {
    res.redirect(buildUrl('admin', {}, req));
    return;
  }
  const nextUrl = trimArg(req.query.next);
  if (nextUrl.startsWith('/') && !nextUrl.startsWith('//')) {
    res.redirect(nextUrl);
    return;
  }
  res.redirect(buildUrl('scripts', {}, req));
});

app.get('/login', (req, res) => {
  if (currentUser(req)) {
    res.redirect(buildUrl('account', {}, req));
    return;
  }
  renderPage(req, res, 'auth.html', {
    mode: 'login',
    username: '',
    is_first_user: store.all('users').length === 0,
  });
});

app.post('/login', (req, res) => {
  if (currentUser(req)) {
    res.redirect(buildUrl('account', {}, req));
    return;
  }
  const isFirstUser = store.all('users').length === 0;
  const username = trimArg(req.body.username);
  const password = String(req.body.password || '');
  const user = store.find('users', (u) => u.username === username);
  if (!user || !store.verifyPassword(password, user.password_hash)) {
    flash(req.session, '用户名或密码错误，请检查拼写后重试。', 'error');
    renderPage(req, res, 'auth.html', { mode: 'login', username, is_first_user: isFirstUser });
    return;
  }
  req.session.user_id = user.id;
  flash(req.session, `已登录账号 ${user.username}。`, 'ok');
  const nextUrl = trimArg(req.query.next);
  if (nextUrl.startsWith('/') && !nextUrl.startsWith('//')) {
    res.redirect(nextUrl);
    return;
  }
  res.redirect(buildUrl('index', {}, req));
});

app.post('/logout', requireLogin, (req, res) => {
  clearSession(req.session);
  flash(req.session, '已安全退出登录。', 'ok');
  res.redirect(buildUrl('index', {}, req));
});

app.get('/account', requireLogin, (req, res) => {
  const user = req.currentUser;
  const myScripts = store
    .filter('scripts', (s) => s.author_id === user.id)
    .sort((a, b) => (b.updated_at - a.updated_at) || byIdDesc(a, b));
  const myMessages = store
    .filter('guestbook', (m) => m.user_id === user.id)
    .sort(byIdDesc)
    .slice(0, 20);
  const myScriptsDownloads = myScripts.reduce((sum, s) => sum + (s.downloads || 0), 0);
  const myMessagesTotal = store.filter('guestbook', (m) => m.user_id === user.id).length;
  const myRepliedCount = store.filter('guestbook', (m) => m.user_id === user.id && m.admin_reply !== '').length;
  const adminCount = store.filter('users', (u) => u.role === 'admin').length;
  const canDeleteSelf = !(user.role === 'admin' && adminCount <= 1);

  renderPage(req, res, 'account.html', {
    my_scripts: myScripts,
    my_messages: myMessages,
    my_scripts_downloads: myScriptsDownloads,
    my_messages_total: myMessagesTotal,
    my_replied_count: myRepliedCount,
    can_delete_self: canDeleteSelf,
  });
});

app.get('/api/v1/account/activity', requireLogin, (req, res) => {
  const user = req.currentUser;
  const myScripts = store
    .filter('scripts', (s) => s.author_id === user.id)
    .sort((a, b) => (b.updated_at - a.updated_at) || byIdDesc(a, b));
  const myMessages = store
    .filter('guestbook', (m) => m.user_id === user.id)
    .sort(byIdDesc)
    .slice(0, 20);
  const allMine = store.filter('guestbook', (m) => m.user_id === user.id);
  const totalDownloads = myScripts.reduce((sum, s) => sum + (s.downloads || 0), 0);

  res.json({
    stats: {
      scriptCount: myScripts.length,
      totalDownloads,
      messageCount: allMine.length,
      repliedCount: allMine.filter((m) => m.admin_reply !== '').length,
    },
    scripts: myScripts.map((s) => ({
      id: s.id,
      name: s.name,
      version: s.version,
      sizeBytes: s.size_bytes || 0,
      sizeFormatted: formatSize(s.size_bytes || 0),
      downloads: s.downloads || 0,
      updatedAt: s.updated_at || 0,
      inspectUrl: buildUrl('scripts', { inspect: s.id }, req),
      downloadUrl: buildUrl('download_script', { script_id: s.id }, req),
      deleteUrl: buildUrl('delete_script', { script_id: s.id }, req),
    })),
    messages: myMessages.map((m) => ({
      id: m.id,
      category: m.category || '讨论',
      message: m.message,
      createdAt: m.created_at || 0,
      adminReply: m.admin_reply || '',
      repliedAt: m.replied_at || 0,
      repliedBy: m.replied_by || '',
      deleteUrl: buildUrl('delete_message', { msg_id: m.id }, req),
    })),
  });
});

app.post('/account/password', requireLogin, (req, res) => {
  const user = req.currentUser;
  const oldPw = String(req.body.old_password || '');
  const newPw = String(req.body.new_password || '');
  const confirmPw = String(req.body.confirm_password || '');
  const row = store.find('users', (u) => u.id === user.id);

  if (!row || !store.verifyPassword(oldPw, row.password_hash)) {
    flash(req.session, '当前密码不正确，请重新输入。', 'error');
    res.redirect(buildUrl('account', {}, req));
    return;
  }
  if (newPw.length < 6) {
    flash(req.session, '新密码长度至少 6 位。', 'error');
    res.redirect(buildUrl('account', {}, req));
    return;
  }
  if (newPw !== confirmPw) {
    flash(req.session, '两次输入的新密码不一致。', 'error');
    res.redirect(buildUrl('account', {}, req));
    return;
  }

  row.password_hash = store.scryptPassword(newPw);
  flash(req.session, '密码已更新。', 'ok');
  res.redirect(buildUrl('account', {}, req));
});

app.post('/account/delete', requireLogin, (req, res) => {
  const user = req.currentUser;
  const password = String(req.body.password || '');
  const deleteScripts = req.body.delete_scripts === '1';
  const row = store.find('users', (u) => u.id === user.id);

  if (!row || !store.verifyPassword(password, row.password_hash)) {
    flash(req.session, '登录密码校验失败，无法注销账号。', 'error');
    res.redirect(buildUrl('account', {}, req));
    return;
  }
  if (row.role === 'admin') {
    const adminCount = store.filter('users', (u) => u.role === 'admin').length;
    if (adminCount <= 1) {
      flash(req.session, '系统至少需要保留 1 位管理员，请先在后台指定其他管理员后再注销。', 'warn');
      res.redirect(buildUrl('account', {}, req));
      return;
    }
  }

  if (deleteScripts) {
    for (const s of store.filter('scripts', (item) => item.author_id === user.id)) {
      store.removeFile(SCRIPT_DIR, s.filename);
    }
    store.remove('scripts', (s) => s.author_id === user.id);
  }

  store.remove('users', (u) => u.id === user.id);
  clearSession(req.session);
  flash(req.session, '账号已永久注销。', 'ok');
  res.redirect(buildUrl('index', {}, req));
});

// ----------------- 脚本广场 -----------------

app.get('/scripts', (req, res) => {
  const q = trimArg(req.query.q);
  const cat = trimArg(req.query.category);
  const author = trimArg(req.query.author);
  let sort = trimArg(req.query.sort).toLowerCase() || 'newest';
  if (sort !== 'newest' && sort !== 'downloads') sort = 'newest';
  const inspectRaw = trimArg(req.query.inspect);
  const inspectId = /^-?\d+$/.test(inspectRaw) ? Number.parseInt(inspectRaw, 10) : null;

  const rows = queryScripts(q, cat, sort, author);
  const agg = aggregate(store.all('scripts'));
  renderPage(req, res, 'scripts.html', {
    scripts: rows,
    q,
    active_category: cat,
    active_author: author,
    active_sort: sort,
    inspect_id: inspectId,
    total_count: agg.cnt,
    total_downloads: agg.dl,
    category_counts: scriptCategoryCounts(),
    categories: SCRIPT_CATEGORIES,
  });
});

app.post('/scripts', upload.single('file'), deferredCsrf, (req, res) => {
  const user = currentUser(req);
  if (!user) {
    discardUpload(req.file);
    flash(req.session, '请先登录后再发布脚本。', 'warn');
    res.redirect(buildUrl('login', { next: buildUrl('scripts', {}, req) }, req));
    return;
  }

  const name = trimArg(req.body.name);
  const version = trimArg(req.body.version) || '1.0.0';
  const category = trimArg(req.body.category) || '通用';
  const description = trimArg(req.body.description);
  const file = req.file;

  if (!name) {
    discardUpload(file);
    flash(req.session, '请填写脚本名称。', 'error');
    res.redirect(buildUrl('scripts', {}, req));
    return;
  }
  if (!file || !file.originalname) {
    discardUpload(file);
    flash(req.session, '请选择要上传的 .zip 脚本包。', 'error');
    res.redirect(buildUrl('scripts', {}, req));
    return;
  }

  let persisted;
  try {
    persisted = persistUpload(file, SCRIPT_DIR, new Set(['.zip']));
  } catch (err) {
    discardUpload(file);
    flash(req.session, err.message, 'error');
    res.redirect(buildUrl('scripts', {}, req));
    return;
  }

  if (!archive.validateZipArchive(persisted.dest)) {
    store.removeFile(SCRIPT_DIR, persisted.storedName);
    flash(req.session, '上传的文件不是有效的 ZIP 压缩包（或包含不安全路径），请重新打包后上传。', 'error');
    res.redirect(buildUrl('scripts', {}, req));
    return;
  }

  const digest = store.sha256OfFile(persisted.dest);
  const size = fs.statSync(persisted.dest).size;
  const ts = store.now();
  store.insert('scripts', {
    name: name.slice(0, 60),
    version: version.slice(0, 24),
    category: category.slice(0, 20),
    description: description.slice(0, 1000),
    filename: persisted.storedName,
    sha256: digest,
    size_bytes: size,
    downloads: 0,
    author_id: user.id,
    author_name: user.username,
    created_at: ts,
    updated_at: ts,
  });
  flash(req.session, `脚本「${name}」已发布。`, 'ok');
  res.redirect(buildUrl('scripts', {}, req));
});

app.get('/scripts/:script_id(\\d+)/download', (req, res) => {
  const scriptId = Number(req.params.script_id);
  const row = store.find('scripts', (r) => r.id === scriptId);
  if (!row) {
    renderError(req, res, 404);
    return;
  }
  const dlName = `${store.secureFilename(row.name) || 'script'}_${row.version}.zip`;
  if (!sendStoredFile(res, SCRIPT_DIR, row.filename, dlName)) {
    renderError(req, res, 404);
    return;
  }
  row.downloads = (row.downloads || 0) + 1;
});

app.post('/scripts/:script_id(\\d+)/update', upload.single('file'), deferredCsrf, requireLogin, (req, res) => {
  const user = req.currentUser;
  const scriptId = Number(req.params.script_id);
  const row = store.find('scripts', (r) => r.id === scriptId);
  if (!row) {
    discardUpload(req.file);
    renderError(req, res, 404);
    return;
  }
  if (user.role !== 'admin' && row.author_id !== user.id) {
    discardUpload(req.file);
    renderError(req, res, 403);
    return;
  }

  const name = trimArg(req.body.name) || row.name;
  const version = trimArg(req.body.version) || row.version;
  const category = trimArg(req.body.category) || row.category;
  const description = trimArg(req.body.description);
  const file = req.file;

  let storedName = row.filename;
  let digest = row.sha256;
  let size = row.size_bytes;

  if (file && file.originalname) {
    let persisted;
    try {
      persisted = persistUpload(file, SCRIPT_DIR, new Set(['.zip']));
    } catch (err) {
      discardUpload(file);
      flash(req.session, err.message, 'error');
      res.redirect(safeRedirectTarget(req, 'scripts'));
      return;
    }
    if (!archive.validateZipArchive(persisted.dest)) {
      store.removeFile(SCRIPT_DIR, persisted.storedName);
      flash(req.session, '替换的压缩包无效，保留原版本未改动。', 'error');
      res.redirect(safeRedirectTarget(req, 'scripts'));
      return;
    }
    store.removeFile(SCRIPT_DIR, row.filename);
    storedName = persisted.storedName;
    digest = store.sha256OfFile(persisted.dest);
    size = fs.statSync(persisted.dest).size;
  } else {
    discardUpload(file);
  }

  row.name = name.slice(0, 60);
  row.version = version.slice(0, 24);
  row.category = category.slice(0, 20);
  row.description = description.slice(0, 1000);
  row.filename = storedName;
  row.sha256 = digest;
  row.size_bytes = size;
  row.updated_at = store.now();

  flash(req.session, `脚本「${name}」已更新。`, 'ok');
  res.redirect(safeRedirectTarget(req, 'scripts'));
});

app.post('/scripts/:script_id(\\d+)/delete', requireLogin, (req, res) => {
  const user = req.currentUser;
  const scriptId = Number(req.params.script_id);
  const row = store.find('scripts', (r) => r.id === scriptId);
  if (!row) {
    renderError(req, res, 404);
    return;
  }
  if (user.role !== 'admin' && row.author_id !== user.id) {
    renderError(req, res, 403);
    return;
  }
  store.removeFile(SCRIPT_DIR, row.filename);
  store.remove('scripts', (r) => r.id === scriptId);
  flash(req.session, `已删除脚本「${row.name}」。`, 'ok');
  res.redirect(safeRedirectTarget(req, 'scripts'));
});

// ----------------- 扩展资源 -----------------

app.get('/extensions', (req, res) => {
  const q = trimArg(req.query.q);
  let sort = trimArg(req.query.sort).toLowerCase() || 'newest';
  if (!['newest', 'downloads', 'size'].includes(sort)) sort = 'newest';
  const rows = queryExtensions(q, sort);
  const agg = aggregate(store.all('extensions'));
  renderPage(req, res, 'extensions.html', {
    extensions: rows,
    q,
    active_sort: sort,
    total_count: agg.cnt,
    total_downloads: agg.dl,
  });
});

function handleExtensionDownload(req, res) {
  const slug = String(req.params.slug || '');
  const row = store.find('extensions', (r) => r.slug === slug);
  if (!row) {
    renderError(req, res, 404);
    return;
  }
  const ok = sendStoredFile(res, EXT_DIR, row.filename, row.filename, { 'X-Checksum-SHA256': row.sha256 });
  if (!ok) {
    renderError(req, res, 404);
    return;
  }
  row.downloads = (row.downloads || 0) + 1;
}

app.get('/extensions/:slug/download', handleExtensionDownload);
app.get('/api/v1/extensions/:slug/download', handleExtensionDownload);

// ----------------- 留言与反馈 -----------------

const lastPostByIp = new Map();

function clientIp(req) {
  const forwarded = (req.get('x-forwarded-for') || '').split(',')[0].trim();
  return forwarded || req.ip || '';
}

app.get('/guestbook', (req, res) => {
  const q = trimArg(req.query.q);
  let cat = trimArg(req.query.category);
  if (!GUESTBOOK_CATEGORIES.includes(cat)) cat = '';
  const repliedOnly = trimArg(req.query.replied) === '1';
  const rows = queryGuestbook(q, cat, repliedOnly);
  const totalCount = store.all('guestbook').length;
  const repliedCount = store.filter('guestbook', (r) => r.admin_reply !== '').length;
  const draft = req.session.gb_draft || {};
  req.session.gb_draft = null;

  renderPage(req, res, 'guestbook.html', {
    messages: rows,
    categories: GUESTBOOK_CATEGORIES,
    q,
    active_category: cat,
    replied_only: repliedOnly,
    total_count: totalCount,
    replied_count: repliedCount,
    draft,
  });
});

app.post('/guestbook', (req, res) => {
  const ip = clientIp(req);
  const nowFloat = Date.now() / 1000;

  if (lastPostByIp.size > 512) {
    const cutoff = nowFloat - 3600;
    for (const [key, value] of lastPostByIp.entries()) {
      if (value < cutoff) lastPostByIp.delete(key);
    }
  }

  const user = currentUser(req);
  const defaultNick = user ? user.username : '匿名用户';
  const rawNick = trimArg(req.body.nickname);
  const nickname = rawNick || defaultNick;
  const contact = trimArg(req.body.contact);
  let category = trimArg(req.body.category) || '讨论';
  if (!GUESTBOOK_CATEGORIES.includes(category)) category = '讨论';
  const message = trimArg(req.body.message);

  const saveDraft = () => {
    req.session.gb_draft = {
      nickname: rawNick.slice(0, 32),
      contact: contact.slice(0, 80),
      category,
      message: message.slice(0, 1000),
    };
  };

  const waitSec = 10 - (nowFloat - (lastPostByIp.get(ip) || 0));
  if (waitSec > 0) {
    saveDraft();
    flash(req.session, `发言太频繁，请等待 ${Math.max(1, Math.trunc(waitSec) + 1)} 秒后再提交（已为你保留草稿）。`, 'warn');
    res.redirect(buildUrl('guestbook', {}, req));
    return;
  }
  if (!message) {
    saveDraft();
    flash(req.session, '请输入留言内容后再提交。', 'error');
    res.redirect(buildUrl('guestbook', {}, req));
    return;
  }
  if (message.length > 1000) {
    saveDraft();
    flash(req.session, '留言内容请控制在 1000 字以内。', 'error');
    res.redirect(buildUrl('guestbook', {}, req));
    return;
  }

  lastPostByIp.set(ip, nowFloat);
  store.insert('guestbook', {
    nickname: nickname.slice(0, 32),
    contact: contact.slice(0, 80),
    category,
    message,
    ip_hash: store.sha256(ip).slice(0, 12),
    user_id: user ? user.id : null,
    created_at: Math.floor(nowFloat),
    admin_reply: '',
    replied_at: 0,
    replied_by: '',
  });
  req.session.gb_draft = null;
  flash(req.session, '留言已发布。', 'ok');
  res.redirect(buildUrl('guestbook', {}, req));
});

app.post('/guestbook/:msg_id(\\d+)/reply', requireAdmin, (req, res) => {
  const msgId = Number(req.params.msg_id);
  const row = store.find('guestbook', (r) => r.id === msgId);
  if (!row) {
    renderError(req, res, 404);
    return;
  }
  const replyText = trimArg(req.body.admin_reply).slice(0, 1000);
  if (replyText) {
    row.admin_reply = replyText;
    row.replied_at = store.now();
    row.replied_by = req.currentUser.username;
    flash(req.session, '官方回复已保存。', 'ok');
  } else {
    row.admin_reply = '';
    row.replied_at = 0;
    row.replied_by = '';
    flash(req.session, '已清空该条留言的官方回复。', 'ok');
  }
  res.redirect(safeRedirectTarget(req, 'guestbook'));
});

app.get('/api/v1/guestbook', (req, res) => {
  const q = trimArg(req.query.q);
  let cat = trimArg(req.query.category);
  if (!GUESTBOOK_CATEGORIES.includes(cat)) cat = '';
  const repliedOnly = trimArg(req.query.replied) === '1';
  const rows = queryGuestbook(q, cat, repliedOnly);
  res.json({
    total: rows.length,
    totalAll: store.all('guestbook').length,
    repliedCount: store.filter('guestbook', (r) => r.admin_reply !== '').length,
    messages: rows.map((r) => ({
      id: r.id,
      nickname: r.nickname,
      category: r.category || '讨论',
      message: r.message,
      createdAt: r.created_at,
      adminReply: r.admin_reply || '',
      repliedAt: r.replied_at || 0,
      repliedBy: r.replied_by || '',
    })),
  });
});

app.post('/guestbook/:msg_id(\\d+)/delete', requireLogin, (req, res) => {
  const user = req.currentUser;
  const msgId = Number(req.params.msg_id);
  const row = store.find('guestbook', (r) => r.id === msgId);
  if (!row) {
    renderError(req, res, 404);
    return;
  }
  if (user.role !== 'admin' && row.user_id !== user.id) {
    renderError(req, res, 403);
    return;
  }
  store.remove('guestbook', (r) => r.id === msgId);
  flash(req.session, '已删除留言。', 'ok');
  res.redirect(safeRedirectTarget(req, 'guestbook'));
});

// ----------------- 后台管理 -----------------

app.get('/admin', requireAdmin, (req, res) => {
  let tab = trimArg(req.query.tab).toLowerCase() || 'apks';
  if (!['apks', 'extensions', 'scripts', 'guestbook', 'tokens', 'users'].includes(tab)) tab = 'apks';
  const newTokenOnce = req.session.new_token_once || null;
  req.session.new_token_once = null;

  renderPage(req, res, 'admin.html', {
    active_tab: tab,
    new_token_once: newTokenOnce,
    admin_metrics: adminMetrics(),
    apks: store.all('apks').slice().sort(byIdDesc),
    extensions: store.all('extensions').slice().sort((a, b) => (b.updated_at - a.updated_at) || byIdDesc(a, b)),
    scripts: store.all('scripts').slice().sort((a, b) => (b.updated_at - a.updated_at) || byIdDesc(a, b)),
    messages: store.all('guestbook').slice().sort(byIdDesc).slice(0, 50),
    tokens: store.all('tokens').slice().sort(byIdDesc).map((t) => ({
      id: t.id,
      label: t.label,
      token_prefix: t.token_prefix,
      created_at: t.created_at,
    })),
    users: store.all('users').slice().sort((a, b) => a.id - b.id).map((u) => ({
      id: u.id,
      username: u.username,
      role: u.role,
      created_at: u.created_at,
    })),
  });
});

app.get('/api/v1/admin/overview', requireAdmin, (req, res) => {
  const m = adminMetrics();
  res.json({
    totalDownloads: m.total_downloads,
    totalStorageBytes: m.total_storage_bytes,
    totalStorageFormatted: m.total_storage_formatted,
    storageBreakdown: m.storage_breakdown,
    pendingGuestbook: m.pending_guestbook,
    counts: m.counts,
    system: m.system,
  });
});

app.post('/admin/upload/apk', requireAdmin, upload.single('file'), deferredCsrf, (req, res) => {
  const version = trimArg(req.body.version);
  const abi = trimArg(req.body.abi) || 'arm64-v8a';
  const buildType = trimArg(req.body.build_type) || 'release';
  const changelog = trimArg(req.body.changelog);
  const file = req.file;

  if (!version || !file || !file.originalname) {
    discardUpload(file);
    flash(req.session, '请填写版本号并选择 APK 安装包文件。', 'error');
    res.redirect(buildUrl('admin', { tab: 'apks' }, req));
    return;
  }

  let persisted;
  try {
    persisted = persistUpload(file, APK_DIR, new Set(['.apk', '.zip']));
  } catch (err) {
    discardUpload(file);
    flash(req.session, err.message, 'error');
    res.redirect(buildUrl('admin', { tab: 'apks' }, req));
    return;
  }

  if (!isZipFile(persisted.dest)) {
    store.removeFile(APK_DIR, persisted.storedName);
    flash(req.session, '上传的文件不是有效的 APK/ZIP 安装包，请检查后重试。', 'error');
    res.redirect(buildUrl('admin', { tab: 'apks' }, req));
    return;
  }

  const digest = store.sha256OfFile(persisted.dest);
  const size = fs.statSync(persisted.dest).size;
  for (const row of store.all('apks')) row.is_latest = 0;
  store.insert('apks', {
    version: version.slice(0, 32),
    abi: abi.slice(0, 24),
    build_type: buildType.slice(0, 16),
    filename: persisted.storedName,
    changelog: changelog.slice(0, 1000),
    sha256: digest,
    size_bytes: size,
    downloads: 0,
    is_latest: 1,
    created_at: store.now(),
  });
  flash(req.session, `APK v${version}（${abi}）已上传并设为最新版本。`, 'ok');
  res.redirect(buildUrl('admin', { tab: 'apks' }, req));
});

app.post('/admin/apk/:apk_id(\\d+)/set-latest', requireAdmin, (req, res) => {
  const apkId = Number(req.params.apk_id);
  const row = store.find('apks', (r) => r.id === apkId);
  if (!row) {
    renderError(req, res, 404);
    return;
  }
  for (const item of store.all('apks')) item.is_latest = 0;
  row.is_latest = 1;
  flash(req.session, `已将 v${row.version} 设为默认下载的最新版本。`, 'ok');
  res.redirect(buildUrl('admin', { tab: 'apks' }, req));
});

app.post('/admin/apk/:apk_id(\\d+)/delete', requireAdmin, (req, res) => {
  const apkId = Number(req.params.apk_id);
  const row = store.find('apks', (r) => r.id === apkId);
  if (row) {
    store.removeFile(APK_DIR, row.filename);
    store.remove('apks', (r) => r.id === apkId);
    if (row.is_latest) {
      const remaining = store.all('apks').slice().sort(byIdDesc);
      if (remaining.length) remaining[0].is_latest = 1;
    }
    flash(req.session, `已删除 APK v${row.version}。`, 'ok');
  }
  res.redirect(buildUrl('admin', { tab: 'apks' }, req));
});

app.post('/admin/upload/extension', requireAdmin, upload.single('file'), deferredCsrf, (req, res) => {
  const slug = store.sanitizeSlug(req.body.slug);
  const name = trimArg(req.body.name) || slug;
  const version = trimArg(req.body.version) || '1.0.0';
  const description = trimArg(req.body.description);
  const file = req.file;

  if (!file || !file.originalname) {
    discardUpload(file);
    flash(req.session, '请选择要上传的扩展文件。', 'error');
    res.redirect(buildUrl('admin', { tab: 'extensions' }, req));
    return;
  }

  let persisted;
  try {
    persisted = persistUpload(file, EXT_DIR, null);
  } catch (err) {
    discardUpload(file);
    flash(req.session, err.message, 'error');
    res.redirect(buildUrl('admin', { tab: 'extensions' }, req));
    return;
  }

  const digest = store.sha256OfFile(persisted.dest);
  const size = fs.statSync(persisted.dest).size;
  const ts = store.now();
  const old = store.find('extensions', (r) => r.slug === slug);

  if (old) {
    store.removeFile(EXT_DIR, old.filename);
    old.name = name.slice(0, 60);
    old.version = version.slice(0, 24);
    old.description = description.slice(0, 500);
    old.filename = persisted.storedName;
    old.sha256 = digest;
    old.size_bytes = size;
    old.updated_at = ts;
    flash(req.session, `扩展「${name}」已覆盖更新为 v${version}。`, 'ok');
  } else {
    store.insert('extensions', {
      slug,
      name: name.slice(0, 60),
      version: version.slice(0, 24),
      description: description.slice(0, 500),
      filename: persisted.storedName,
      sha256: digest,
      size_bytes: size,
      downloads: 0,
      updated_at: ts,
    });
    flash(req.session, `扩展「${name}」已上传（slug：${slug}）。`, 'ok');
  }
  res.redirect(buildUrl('admin', { tab: 'extensions' }, req));
});

app.post('/admin/extension/:ext_id(\\d+)/delete', requireAdmin, (req, res) => {
  const extId = Number(req.params.ext_id);
  const row = store.find('extensions', (r) => r.id === extId);
  if (row) {
    store.removeFile(EXT_DIR, row.filename);
    store.remove('extensions', (r) => r.id === extId);
    flash(req.session, `已删除扩展「${row.name}」。`, 'ok');
  }
  res.redirect(buildUrl('admin', { tab: 'extensions' }, req));
});

app.post('/admin/tokens/create', requireAdmin, (req, res) => {
  const label = trimArg(req.body.label).slice(0, 40) || '上传令牌';
  const raw = `mc_${store.urlSafeToken(24)}`;
  store.insert('tokens', {
    label,
    token_hash: store.sha256(raw),
    token_prefix: `${raw.slice(0, 8)}…`,
    created_at: store.now(),
  });
  req.session.new_token_once = { label, raw };
  flash(req.session, '新令牌已生成，请在下方高亮区域立即复制保存（刷新页面后不再展示明文）。', 'ok');
  res.redirect(buildUrl('admin', { tab: 'tokens' }, req));
});

app.post('/admin/tokens/:token_id(\\d+)/delete', requireAdmin, (req, res) => {
  const tokenId = Number(req.params.token_id);
  store.remove('tokens', (t) => t.id === tokenId);
  flash(req.session, '已吊销该上传令牌。', 'ok');
  res.redirect(buildUrl('admin', { tab: 'tokens' }, req));
});

app.post('/admin/users/:user_id(\\d+)/role', requireAdmin, (req, res) => {
  const userId = Number(req.params.user_id);
  if (userId === req.currentUser.id) {
    flash(req.session, '不能修改当前登录管理员自身的角色。', 'warn');
    res.redirect(buildUrl('admin', { tab: 'users' }, req));
    return;
  }
  const target = store.find('users', (u) => u.id === userId);
  if (!target) {
    renderError(req, res, 404);
    return;
  }
  const newRole = target.role === 'admin' ? 'user' : 'admin';
  target.role = newRole;
  flash(req.session, `已将用户「${target.username}」角色调整为 ${newRole}。`, 'ok');
  res.redirect(buildUrl('admin', { tab: 'users' }, req));
});

app.post('/admin/users/:user_id(\\d+)/delete', requireAdmin, (req, res) => {
  const userId = Number(req.params.user_id);
  if (userId === req.currentUser.id) {
    flash(req.session, '如需注销当前账号，请前往「账号设置」页面操作。', 'warn');
    res.redirect(buildUrl('admin', { tab: 'users' }, req));
    return;
  }
  const target = store.find('users', (u) => u.id === userId);
  if (target) {
    store.remove('users', (u) => u.id === userId);
    flash(req.session, `已删除用户「${target.username}」。`, 'ok');
  }
  res.redirect(buildUrl('admin', { tab: 'users' }, req));
});

// ----------------- JSON API -----------------

app.get('/api/v1/latest-apk', (req, res) => {
  const abi = trimArg(req.query.abi);
  let row = null;
  if (abi) {
    const rows = store.filter('apks', (r) => r.abi === abi)
      .sort((a, b) => ((b.is_latest ? 1 : 0) - (a.is_latest ? 1 : 0)) || byIdDesc(a, b));
    row = rows.length ? rows[0] : null;
  } else {
    row = latestApk();
  }
  if (!row) {
    res.status(404).json({ error: 'no_apk' });
    return;
  }
  res.json({
    id: row.id,
    version: row.version,
    abi: row.abi,
    buildType: row.build_type,
    changelog: row.changelog,
    sha256: row.sha256,
    sizeBytes: row.size_bytes,
    downloads: row.downloads,
    downloadUrl: externalUrl(req, 'download_apk', { apk_id: row.id }),
    createdAt: row.created_at,
  });
});

app.get('/api/v1/apks', (req, res) => {
  const q = trimArg(req.query.q);
  const abi = trimArg(req.query.abi);
  let buildType = trimArg(req.query.build_type).toLowerCase();
  if (buildType !== 'release' && buildType !== 'debug') buildType = '';
  let sort = trimArg(req.query.sort).toLowerCase() || 'newest';
  if (sort !== 'newest' && sort !== 'downloads') sort = 'newest';

  const rows = queryApks(q, abi, buildType, sort);
  const agg = aggregate(store.all('apks'));
  const latest = latestApk();
  res.json({
    total: rows.length,
    totalAll: agg.cnt,
    totalDownloads: agg.dl,
    latestId: latest ? latest.id : null,
    apks: rows.map((r) => ({
      id: r.id,
      version: r.version,
      abi: r.abi,
      buildType: r.build_type,
      filename: r.filename,
      changelog: r.changelog,
      sha256: r.sha256,
      sizeBytes: r.size_bytes,
      downloads: r.downloads,
      isLatest: Boolean(r.is_latest),
      downloadUrl: externalUrl(req, 'download_apk', { apk_id: r.id }),
      createdAt: r.created_at,
    })),
  });
});

app.get('/api/v1/scripts', (req, res) => {
  const q = trimArg(req.query.q);
  const cat = trimArg(req.query.category);
  const author = trimArg(req.query.author);
  let sort = trimArg(req.query.sort).toLowerCase() || 'newest';
  if (sort !== 'newest' && sort !== 'downloads') sort = 'newest';
  const rows = queryScripts(q, cat, sort, author);
  const agg = aggregate(store.all('scripts'));
  res.json({
    total: rows.length,
    totalAll: agg.cnt,
    totalDownloads: agg.dl,
    categoryCounts: scriptCategoryCounts(),
    scripts: rows.map((r) => ({
      id: r.id,
      name: r.name,
      version: r.version,
      category: r.category,
      description: r.description,
      author: r.author_name,
      sha256: r.sha256,
      sizeBytes: r.size_bytes,
      downloads: r.downloads,
      downloadUrl: externalUrl(req, 'download_script', { script_id: r.id }),
      inspectUrl: externalUrl(req, 'api_script_inspect', { script_id: r.id }),
      updatedAt: r.updated_at,
    })),
  });
});

app.get('/api/v1/scripts/:script_id(\\d+)/inspect', async (req, res, next) => {
  try {
    const scriptId = Number(req.params.script_id);
    const row = store.find('scripts', (r) => r.id === scriptId);
    if (!row) {
      res.status(404).json({ error: 'not_found', message: '脚本不存在或已被删除。' });
      return;
    }
    const zipPath = path.join(SCRIPT_DIR, row.filename);
    if (!fs.existsSync(zipPath) || !fs.statSync(zipPath).isFile()) {
      res.status(404).json({ error: 'file_missing', message: '磁盘中的脚本压缩包已缺失，请联系作者或管理员重新上传。' });
      return;
    }
    let inspected;
    try {
      inspected = await archive.inspectScriptZip(zipPath);
    } catch {
      res.status(422).json({ error: 'corrupted_archive', message: '该脚本压缩包已损坏，无法解析目录结构。' });
      return;
    }
    res.json({
      script: {
        id: row.id,
        name: row.name,
        version: row.version,
        category: row.category,
        description: row.description,
        author: row.author_name,
        sha256: row.sha256,
        sizeBytes: row.size_bytes,
        downloads: row.downloads,
        updatedAt: row.updated_at,
        downloadUrl: externalUrl(req, 'download_script', { script_id: row.id }),
      },
      archive: inspected,
    });
  } catch (err) {
    next(err);
  }
});

app.get('/api/v1/scripts/:script_id(\\d+)/file', async (req, res, next) => {
  try {
    const memberPath = trimArg(req.query.path);
    if (!archive.isSafeZipMember(memberPath)) {
      res.status(400).json({ error: 'invalid_path', message: '无效的文件路径。' });
      return;
    }
    const scriptId = Number(req.params.script_id);
    const row = store.find('scripts', (r) => r.id === scriptId);
    if (!row) {
      res.status(404).json({ error: 'not_found', message: '脚本不存在或已被删除。' });
      return;
    }
    const zipPath = path.join(SCRIPT_DIR, row.filename);
    if (!fs.existsSync(zipPath) || !fs.statSync(zipPath).isFile()) {
      res.status(404).json({ error: 'file_missing', message: '磁盘中的脚本压缩包已缺失。' });
      return;
    }
    const [kind, previewable] = archive.classifyZipEntry(memberPath);
    if (!previewable) {
      res.json({
        path: memberPath,
        kind,
        isBinary: true,
        reason: 'unsupported_type',
        content: '',
        truncated: false,
      });
      return;
    }
    let preview;
    try {
      preview = await archive.readZipTextPreview(zipPath, memberPath);
    } catch {
      res.status(422).json({ error: 'corrupted_archive', message: '压缩包已损坏，无法读取文件内容。' });
      return;
    }
    if (preview === null) {
      res.status(404).json({ error: 'member_not_found', message: '压缩包中不存在该文件。' });
      return;
    }
    preview.kind = kind;
    res.json(preview);
  } catch (err) {
    next(err);
  }
});

app.get('/api/v1/extensions', (req, res) => {
  const q = trimArg(req.query.q);
  let sort = trimArg(req.query.sort).toLowerCase() || 'newest';
  if (!['newest', 'downloads', 'size'].includes(sort)) sort = 'newest';
  const rows = queryExtensions(q, sort);
  const agg = aggregate(store.all('extensions'));
  res.json({
    total: rows.length,
    totalAll: agg.cnt,
    totalDownloads: agg.dl,
    extensions: rows.map((r) => ({
      slug: r.slug,
      name: r.name,
      version: r.version,
      description: r.description,
      filename: r.filename,
      sha256: r.sha256,
      sizeBytes: r.size_bytes,
      downloads: r.downloads,
      metaUrl: externalUrl(req, 'api_extension_detail', { slug: r.slug }),
      downloadUrl: externalUrl(req, 'download_extension', { slug: r.slug }),
      updatedAt: r.updated_at,
    })),
  });
});

app.get('/api/v1/extensions/:slug', (req, res) => {
  const slug = String(req.params.slug || '');
  const row = store.find('extensions', (r) => r.slug === slug);
  if (!row) {
    res.status(404).json({ error: 'not_found', message: '扩展资源不存在。' });
    return;
  }
  res.json({
    slug: row.slug,
    name: row.name,
    version: row.version,
    description: row.description,
    filename: row.filename,
    sha256: row.sha256,
    sizeBytes: row.size_bytes,
    downloads: row.downloads,
    downloadUrl: externalUrl(req, 'download_extension', { slug: row.slug }),
    updatedAt: row.updated_at,
  });
});

app.get('/api/v1/search', (req, res) => {
  const rawLimit = /^-?\d+$/.test(trimArg(req.query.limit)) ? Number.parseInt(trimArg(req.query.limit), 10) : 5;
  const limit = rawLimit || 5;
  res.json(buildSearchPayload(req, trimArg(req.query.q), limit));
});

function buildSearchPayload(req, q, limit) {
  const kw = String(q || '').trim().slice(0, 80);
  const lim = Math.max(1, Math.min(Number.parseInt(limit, 10) || 0, 10));
  if (!kw) return { query: '', total: 0, apks: [], scripts: [], extensions: [] };

  const apks = queryApks(kw, '', '', 'newest').slice(0, lim);
  const scriptsRows = store
    .filter('scripts', (r) => likeMatch(r.name, kw) || likeMatch(r.description, kw) || likeMatch(r.author_name, kw) || likeMatch(r.category, kw))
    .sort((a, b) => (b.downloads - a.downloads) || (b.updated_at - a.updated_at) || byIdDesc(a, b))
    .slice(0, lim);
  const exts = queryExtensions(kw, 'newest').slice(0, lim);

  return {
    query: kw,
    total: apks.length + scriptsRows.length + exts.length,
    apks: apks.map((r) => ({
      id: r.id,
      version: r.version,
      abi: r.abi,
      buildType: r.build_type,
      changelog: r.changelog,
      sizeBytes: r.size_bytes,
      downloads: r.downloads,
      isLatest: Boolean(r.is_latest),
      createdAt: r.created_at,
      pageUrl: buildUrl('releases', { _anchor: `release-${r.id}` }, req),
      downloadUrl: buildUrl('download_apk', { apk_id: r.id }, req),
    })),
    scripts: scriptsRows.map((r) => ({
      id: r.id,
      name: r.name,
      version: r.version,
      category: r.category,
      description: r.description,
      author: r.author_name,
      sizeBytes: r.size_bytes,
      downloads: r.downloads,
      updatedAt: r.updated_at,
      pageUrl: buildUrl('scripts', { inspect: r.id }, req),
      downloadUrl: buildUrl('download_script', { script_id: r.id }, req),
    })),
    extensions: exts.map((r) => ({
      slug: r.slug,
      name: r.name,
      version: r.version,
      description: r.description,
      sizeBytes: r.size_bytes,
      downloads: r.downloads,
      updatedAt: r.updated_at,
      pageUrl: buildUrl('extensions', { _anchor: `ext-${r.slug}` }, req),
      downloadUrl: buildUrl('download_extension', { slug: r.slug }, req),
    })),
  };
}

app.post('/api/v1/admin/upload', upload.single('file'), async (req, res, next) => {
  try {
    if (!apiAdminAuthorized(req)) {
      discardUpload(req.file);
      res.status(401).json({ error: 'unauthorized' });
      return;
    }
    const kind = trimArg(req.body.kind).toLowerCase();
    const file = req.file;
    if (!file || !file.originalname) {
      discardUpload(file);
      res.status(400).json({ error: 'missing_file' });
      return;
    }
    const ts = store.now();

    if (kind === 'apk') {
      const version = trimArg(req.body.version);
      if (!version) {
        discardUpload(file);
        res.status(400).json({ error: 'missing_version' });
        return;
      }
      const abi = trimArg(req.body.abi) || 'arm64-v8a';
      const buildType = trimArg(req.body.build_type) || 'release';
      const changelog = trimArg(req.body.changelog);
      let persisted;
      try {
        persisted = persistUpload(file, APK_DIR, new Set(['.apk', '.zip']));
      } catch (err) {
        discardUpload(file);
        res.status(400).json({ error: 'invalid_file_type', detail: err.message });
        return;
      }
      if (!isZipFile(persisted.dest)) {
        store.removeFile(APK_DIR, persisted.storedName);
        res.status(400).json({ error: 'invalid_apk_archive' });
        return;
      }
      const digest = store.sha256OfFile(persisted.dest);
      const size = fs.statSync(persisted.dest).size;
      for (const row of store.all('apks')) row.is_latest = 0;
      const created = store.insert('apks', {
        version: version.slice(0, 32),
        abi: abi.slice(0, 24),
        build_type: buildType.slice(0, 16),
        filename: persisted.storedName,
        changelog: changelog.slice(0, 1000),
        sha256: digest,
        size_bytes: size,
        downloads: 0,
        is_latest: 1,
        created_at: ts,
      });
      res.json({
        ok: true,
        kind: 'apk',
        id: created.id,
        version,
        sha256: digest,
        downloadUrl: externalUrl(req, 'download_apk', { apk_id: created.id }),
      });
      return;
    }

    if (kind === 'extension') {
      const slug = store.sanitizeSlug(trimArg(req.body.slug) || store.pathStem(file.originalname));
      const name = trimArg(req.body.name) || slug;
      const version = trimArg(req.body.version) || '1.0.0';
      const description = trimArg(req.body.description);
      let persisted;
      try {
        persisted = persistUpload(file, EXT_DIR, null);
      } catch (err) {
        discardUpload(file);
        res.status(400).json({ error: 'invalid_file_type', detail: err.message });
        return;
      }
      const digest = store.sha256OfFile(persisted.dest);
      const size = fs.statSync(persisted.dest).size;
      const old = store.find('extensions', (r) => r.slug === slug);
      if (old) {
        store.removeFile(EXT_DIR, old.filename);
        old.name = name.slice(0, 60);
        old.version = version.slice(0, 24);
        old.description = description.slice(0, 500);
        old.filename = persisted.storedName;
        old.sha256 = digest;
        old.size_bytes = size;
        old.updated_at = ts;
      } else {
        store.insert('extensions', {
          slug,
          name: name.slice(0, 60),
          version: version.slice(0, 24),
          description: description.slice(0, 500),
          filename: persisted.storedName,
          sha256: digest,
          size_bytes: size,
          downloads: 0,
          updated_at: ts,
        });
      }
      res.json({
        ok: true,
        kind: 'extension',
        slug,
        version,
        sha256: digest,
        downloadUrl: externalUrl(req, 'download_extension', { slug }),
      });
      return;
    }

    if (kind === 'script') {
      const name = trimArg(req.body.name) || store.pathStem(file.originalname);
      const version = trimArg(req.body.version) || '1.0.0';
      const category = trimArg(req.body.category) || '通用';
      const description = trimArg(req.body.description);
      let persisted;
      try {
        persisted = persistUpload(file, SCRIPT_DIR, new Set(['.zip']));
      } catch (err) {
        discardUpload(file);
        res.status(400).json({ error: 'invalid_file_type', detail: err.message });
        return;
      }
      const valid = await archive.validateZipArchive(persisted.dest);
      if (!valid) {
        store.removeFile(SCRIPT_DIR, persisted.storedName);
        res.status(400).json({ error: 'invalid_zip_archive' });
        return;
      }
      const digest = store.sha256OfFile(persisted.dest);
      const size = fs.statSync(persisted.dest).size;
      const created = store.insert('scripts', {
        name: name.slice(0, 60),
        version: version.slice(0, 24),
        category: category.slice(0, 20),
        description: description.slice(0, 1000),
        filename: persisted.storedName,
        sha256: digest,
        size_bytes: size,
        downloads: 0,
        author_id: null,
        author_name: 'API',
        created_at: ts,
        updated_at: ts,
      });
      res.json({
        ok: true,
        kind: 'script',
        id: created.id,
        sha256: digest,
        downloadUrl: externalUrl(req, 'download_script', { script_id: created.id }),
      });
      return;
    }

    discardUpload(file);
    res.status(400).json({ error: 'invalid_kind', allowed: ['apk', 'extension', 'script'] });
  } catch (err) {
    next(err);
  }
});

app.delete('/api/v1/admin/apks/:apk_id(\\d+)', (req, res) => {
  if (!apiAdminAuthorized(req)) {
    res.status(401).json({ error: 'unauthorized' });
    return;
  }
  const apkId = Number(req.params.apk_id);
  const row = store.find('apks', (r) => r.id === apkId);
  if (!row) {
    res.status(404).json({ error: 'not_found' });
    return;
  }
  store.removeFile(APK_DIR, row.filename);
  store.remove('apks', (r) => r.id === apkId);
  if (row.is_latest) {
    const remaining = store.all('apks').slice().sort(byIdDesc);
    if (remaining.length) remaining[0].is_latest = 1;
  }
  res.json({ ok: true, deleted: apkId });
});

app.delete('/api/v1/admin/extensions/:slug', (req, res) => {
  if (!apiAdminAuthorized(req)) {
    res.status(401).json({ error: 'unauthorized' });
    return;
  }
  const slug = String(req.params.slug || '');
  const row = store.find('extensions', (r) => r.slug === slug);
  if (!row) {
    res.status(404).json({ error: 'not_found' });
    return;
  }
  store.removeFile(EXT_DIR, row.filename);
  store.remove('extensions', (r) => r.slug === slug);
  res.json({ ok: true, deleted: slug });
});

app.delete('/api/v1/admin/scripts/:script_id(\\d+)', (req, res) => {
  if (!apiAdminAuthorized(req)) {
    res.status(401).json({ error: 'unauthorized' });
    return;
  }
  const scriptId = Number(req.params.script_id);
  const row = store.find('scripts', (r) => r.id === scriptId);
  if (!row) {
    res.status(404).json({ error: 'not_found' });
    return;
  }
  store.removeFile(SCRIPT_DIR, row.filename);
  store.remove('scripts', (r) => r.id === scriptId);
  res.json({ ok: true, deleted: scriptId });
});

// ----------------- 站点元信息 -----------------

function sendFavicon(req, res) {
  res.set('Content-Type', 'image/svg+xml');
  res.set('Cache-Control', 'public, max-age=86400');
  res.send(FAVICON_SVG);
}

app.get('/favicon.svg', sendFavicon);
app.get('/favicon.ico', sendFavicon);

app.get('/robots.txt', (req, res) => {
  const sitemapUrl = externalUrl(req, 'sitemap_xml');
  const body = [
    'User-agent: *',
    'Allow: /',
    'Disallow: /admin',
    'Disallow: /account',
    'Disallow: /login',
    'Disallow: /register',
    'Disallow: /api/',
    `Sitemap: ${sitemapUrl}`,
    '',
  ].join('\n');
  res.set('Content-Type', 'text/plain; charset=utf-8');
  res.set('Cache-Control', 'public, max-age=3600');
  res.send(body);
});

app.get('/sitemap.xml', (req, res) => {
  const maxOf = (collection, field) => {
    const values = store.all(collection).map((r) => r[field]).filter((v) => v);
    return values.length ? Math.max(...values) : null;
  };
  const apkTs = maxOf('apks', 'created_at');
  const scrTs = maxOf('scripts', 'updated_at');
  const extTs = maxOf('extensions', 'updated_at');
  const gbTs = maxOf('guestbook', 'created_at');
  const homeTs = Math.max(...[apkTs, scrTs, extTs, gbTs].filter(Boolean), Math.floor(Date.now() / 1000));

  const entries = [
    [externalUrl(req, 'index'), isoDate(homeTs), 'daily', '1.0'],
    [externalUrl(req, 'releases'), isoDate(apkTs), 'weekly', '0.9'],
    [externalUrl(req, 'scripts'), isoDate(scrTs), 'daily', '0.9'],
    [externalUrl(req, 'extensions'), isoDate(extTs), 'weekly', '0.8'],
    [externalUrl(req, 'guestbook'), isoDate(gbTs), 'daily', '0.7'],
  ];
  const xmlParts = ['<?xml version="1.0" encoding="UTF-8"?>', '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">'];
  for (const [loc, lastmod, freq, prio] of entries) {
    xmlParts.push(`  <url><loc>${escapeXml(loc)}</loc><lastmod>${lastmod}</lastmod><changefreq>${freq}</changefreq><priority>${prio}</priority></url>`);
  }
  xmlParts.push('</urlset>');
  res.set('Content-Type', 'application/xml; charset=utf-8');
  res.set('Cache-Control', 'public, max-age=1800');
  res.send(`${xmlParts.join('\n')}\n`);
});

app.get('/releases/feed.xml', (req, res) => {
  const rows = store.all('apks').slice().sort(byIdDesc).slice(0, 30);
  const feedUrl = externalUrl(req, 'releases_feed_xml');
  const releasesUrl = externalUrl(req, 'releases');
  const latestTs = rows.length ? rows[0].created_at : Math.floor(Date.now() / 1000);

  const parts = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<feed xmlns="http://www.w3.org/2005/Atom">',
    '  <title>AutoLua 版本发布中心</title>',
    '  <subtitle>AutoLua 官方 APK 发行版本、更新日志与 SHA-256 校验订阅</subtitle>',
    `  <id>${escapeXml(releasesUrl)}</id>`,
    `  <link href="${escapeXml(feedUrl)}" rel="self" type="application/atom+xml"/>`,
    `  <link href="${escapeXml(releasesUrl)}" rel="alternate" type="text/html"/>`,
    `  <updated>${rfc3339(latestTs)}</updated>`,
    '  <author><name>AutoLua</name></author>',
  ];
  for (const r of rows) {
    const entryUrl = buildUrl('releases', { _external: true, _anchor: `release-${r.id}` }, req);
    const dlUrl = externalUrl(req, 'download_apk', { apk_id: r.id });
    const isZip = String(r.filename || '').toLowerCase().endsWith('.zip');
    const encType = isZip ? 'application/zip' : 'application/vnd.android.package-archive';
    const title = `AutoLua v${r.version} (${r.abi} · ${r.build_type})`;
    const summaryLines = [
      `版本：v${r.version} | 架构：${r.abi} | 类型：${r.build_type} | 大小：${formatSize(r.size_bytes)}`,
      `SHA-256：${r.sha256}`,
    ];
    if (r.changelog) {
      summaryLines.push('');
      summaryLines.push(r.changelog);
    }
    const summaryText = summaryLines.join('\n');
    parts.push(
      '  <entry>',
      `    <title>${escapeXml(title)}</title>`,
      `    <id>${escapeXml(entryUrl)}</id>`,
      `    <link href="${escapeXml(entryUrl)}" rel="alternate" type="text/html"/>`,
      `    <link href="${escapeXml(dlUrl)}" rel="enclosure" type="${encType}" length="${Number(r.size_bytes || 0)}"/>`,
      `    <updated>${rfc3339(r.created_at)}</updated>`,
      `    <summary>${escapeXml(summaryText)}</summary>`,
      '  </entry>',
    );
  }
  parts.push('</feed>');
  res.set('Content-Type', 'application/atom+xml; charset=utf-8');
  res.set('Cache-Control', 'public, max-age=600');
  res.send(`${parts.join('\n')}\n`);
});

app.get('/scripts/feed.xml', (req, res) => {
  const cat = trimArg(req.query.category);
  const activeCat = SCRIPT_CATEGORIES.includes(cat) ? cat : '';

  let rows = store.all('scripts').slice();
  if (activeCat) rows = rows.filter((r) => r.category === activeCat);
  rows.sort((a, b) => (b.updated_at - a.updated_at) || byIdDesc(a, b));
  rows = rows.slice(0, 30);

  const feedUrl = externalUrl(req, 'scripts_feed_xml', activeCat ? { category: activeCat } : {});
  const scriptsUrl = externalUrl(req, 'scripts', activeCat ? { category: activeCat } : {});
  const latestTs = rows.length ? rows[0].updated_at : Math.floor(Date.now() / 1000);
  const feedTitle = activeCat ? `AutoLua 脚本广场 · ${activeCat}` : 'AutoLua 脚本广场';
  const feedSubtitle = activeCat
    ? `AutoLua 社区「${activeCat}」分类最新 Lua 脚本包更新订阅`
    : 'AutoLua 社区最新发布的 Lua 自动化脚本包与更新订阅';

  const parts = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<feed xmlns="http://www.w3.org/2005/Atom">',
    `  <title>${escapeXml(feedTitle)}</title>`,
    `  <subtitle>${escapeXml(feedSubtitle)}</subtitle>`,
    `  <id>${escapeXml(scriptsUrl)}</id>`,
    `  <link href="${escapeXml(feedUrl)}" rel="self" type="application/atom+xml"/>`,
    `  <link href="${escapeXml(scriptsUrl)}" rel="alternate" type="text/html"/>`,
    `  <updated>${rfc3339(latestTs)}</updated>`,
    '  <author><name>AutoLua 社区</name></author>',
  ];
  for (const r of rows) {
    const entryUrl = buildUrl('scripts', { inspect: r.id, _external: true }, req);
    const dlUrl = externalUrl(req, 'download_script', { script_id: r.id });
    const catName = r.category || '通用';
    const authorName = r.author_name || '匿名作者';
    const title = `${r.name} v${r.version} [${catName}]`;
    const summaryLines = [
      `分类：${catName} | 版本：v${r.version} | 作者：${authorName} | 大小：${formatSize(r.size_bytes)}`,
    ];
    if (r.description) {
      summaryLines.push('');
      summaryLines.push(r.description);
    }
    const summaryText = summaryLines.join('\n');
    parts.push(
      '  <entry>',
      `    <title>${escapeXml(title)}</title>`,
      `    <id>${escapeXml(entryUrl)}</id>`,
      `    <link href="${escapeXml(entryUrl)}" rel="alternate" type="text/html"/>`,
      `    <link href="${escapeXml(dlUrl)}" rel="enclosure" type="application/zip" length="${Number(r.size_bytes || 0)}"/>`,
      `    <category term="${escapeXml(catName)}"/>`,
      `    <author><name>${escapeXml(authorName)}</name></author>`,
      `    <updated>${rfc3339(r.updated_at)}</updated>`,
      `    <summary>${escapeXml(summaryText)}</summary>`,
      '  </entry>',
    );
  }
  parts.push('</feed>');
  res.set('Content-Type', 'application/atom+xml; charset=utf-8');
  res.set('Cache-Control', 'public, max-age=600');
  res.send(`${parts.join('\n')}\n`);
});

// ----------------- 兜底与错误处理 -----------------

app.use((req, res) => {
  renderError(req, res, 404);
});

// eslint-disable-next-line no-unused-vars
app.use((err, req, res, next) => {
  if (err instanceof multer.MulterError && err.code === 'LIMIT_FILE_SIZE') {
    renderError(req, res, 413);
    return;
  }
  const status = Number(err.status || err.statusCode || 0);
  if (status === 413) {
    renderError(req, res, 413);
    return;
  }
  if (status === 404) {
    renderError(req, res, 404);
    return;
  }
  if (status === 400) {
    renderError(req, res, 400);
    return;
  }
  console.error('[portal] unhandled error:', err && err.stack ? err.stack : err);
  try {
    renderError(req, res, 500);
  } catch {
    res.status(500).type('text').send('服务器内部错误');
  }
});

const PORT = Number.parseInt(process.env.PORT || '8000', 10);
app.listen(PORT, '0.0.0.0', () => {
  console.log(`AutoLua portal (node ${process.version}) listening on 0.0.0.0:${PORT}`);
});

module.exports = app;
