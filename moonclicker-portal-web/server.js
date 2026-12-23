'use strict';

const crypto = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const express = require('express');
const multer = require('multer');

const store = require('./store');
const archive = require('./archive');
const { createRenderer, formatSize, makeUrlFor } = require('./render');

const MAX_UPLOAD_MB = (() => {
  const parsed = parseInt(process.env.MAX_UPLOAD_MB || '200', 10);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : 200;
})();

const UPLOAD_ROOT = path.join(os.tmpdir(), 'autolua-portal-uploads');
const APK_DIR = path.join(UPLOAD_ROOT, 'apks');
const SCRIPT_DIR = path.join(UPLOAD_ROOT, 'scripts');
const EXT_DIR = path.join(UPLOAD_ROOT, 'extensions');
const STAGING_DIR = path.join(UPLOAD_ROOT, 'staging');
[APK_DIR, SCRIPT_DIR, EXT_DIR, STAGING_DIR].forEach((dir) => fs.mkdirSync(dir, { recursive: true }));

const APK_ABIS = ['arm64-v8a', 'universal', 'x86_64', 'x86', 'armeabi-v7a'];
const SCRIPT_CATEGORIES = ['通用', '游戏', '日常', '图色', '工具'];
const GUESTBOOK_CATEGORIES = ['讨论', 'Bug 反馈', '功能建议', '脚本求助'];
const SESSION_COOKIE = 'autolua_session';

const renderer = createRenderer(path.join(__dirname, 'templates'));
const app = express();
app.set('trust proxy', 1);
app.disable('x-powered-by');

/* ------------------------------------------------------------------ */
/* 密码哈希：werkzeug 语义（scrypt / pbkdf2）                            */
/* ------------------------------------------------------------------ */

const SCRYPT_N = 32768;
const SCRYPT_R = 8;
const SCRYPT_P = 1;

function generatePasswordHash(password) {
  const salt = crypto.randomBytes(16).toString('hex');
  const derived = crypto.scryptSync(String(password), salt, 64, {
    N: SCRYPT_N,
    r: SCRYPT_R,
    p: SCRYPT_P,
    maxmem: 256 * 1024 * 1024,
  });
  return `scrypt:${SCRYPT_N}:${SCRYPT_R}:${SCRYPT_P}$${salt}$${derived.toString('hex')}`;
}

function safeCompare(a, b) {
  const bufA = Buffer.from(String(a));
  const bufB = Buffer.from(String(b));
  if (bufA.length !== bufB.length) return false;
  return crypto.timingSafeEqual(bufA, bufB);
}

function checkPasswordHash(encoded, password) {
  if (!encoded || typeof encoded !== 'string') return false;
  const [method, salt, digest] = encoded.split('$');
  if (!method || !salt || !digest) return false;
  const parts = method.split(':');
  try {
    if (parts[0] === 'scrypt' && parts.length >= 4) {
      const N = parseInt(parts[1], 10);
      const r = parseInt(parts[2], 10);
      const p = parseInt(parts[3], 10);
      const derived = crypto.scryptSync(String(password), salt, Buffer.from(digest, 'hex').length, {
        N,
        r,
        p,
        maxmem: 256 * 1024 * 1024,
      });
      return safeCompare(derived.toString('hex'), digest);
    }
    if (parts[0] === 'pbkdf2' && parts.length >= 3) {
      const algo = parts[1] === 'sha256' ? 'sha256' : parts[1] === 'sha1' ? 'sha1' : 'sha256';
      const iterations = parseInt(parts[2], 10) || 260000;
      const derived = crypto.pbkdf2Sync(String(password), salt, iterations, Buffer.from(digest, 'hex').length, algo);
      return safeCompare(derived.toString('hex'), digest);
    }
  } catch (_e) {
    return false;
  }
  return false;
}

/* ------------------------------------------------------------------ */
/* 文件工具                                                            */
/* ------------------------------------------------------------------ */

const FILENAME_ASCII_STRIP_RE = /[^A-Za-z0-9_.-]/g;

/** werkzeug.utils.secure_filename 的等价实现 */
function secureFilename(name) {
  let value = String(name === null || name === undefined ? '' : name);
  // 近似 unicodedata.normalize("NFKD").encode("ascii", "ignore")
  value = value.replace(/[^\x00-\x7F]/g, '');
  value = value.replace(/[/\\]/g, ' ');
  value = value
    .split(/\s+/)
    .filter((part) => part.length > 0)
    .join('_');
  value = value.replace(FILENAME_ASCII_STRIP_RE, '');
  return value.replace(/^[._]+|[._]+$/g, '');
}

function splitExtension(filename) {
  const base = path.basename(filename);
  const idx = base.lastIndexOf('.');
  if (idx <= 0) return { stem: base, ext: '' };
  return { stem: base.slice(0, idx), ext: base.slice(idx).toLowerCase() };
}

/** safe_store_name 的等价实现 */
function safeStoreName(originalName, allowedExts) {
  let cleaned = secureFilename(originalName || 'file');
  if (!cleaned) cleaned = 'file';
  const { stem, ext } = splitExtension(cleaned);
  if (allowedExts && allowedExts.length && !allowedExts.includes(ext)) {
    const allowedStr = allowedExts.slice().sort().join('、');
    throw new Error(`不支持的文件类型（${ext || '无后缀'}），请上传 ${allowedStr} 格式的文件。`);
  }
  const head = (stem.slice(0, 40) || 'file');
  const uniqueName = `${head}_${Math.floor(Date.now() / 1000)}_${crypto.randomBytes(4).toString('hex')}${ext}`;
  return { name: uniqueName, ext };
}

function sha256OfFile(filePath) {
  return new Promise((resolve, reject) => {
    const hash = crypto.createHash('sha256');
    const stream = fs.createReadStream(filePath);
    stream.on('data', (chunk) => hash.update(chunk));
    stream.on('error', reject);
    stream.on('end', () => resolve(hash.digest('hex')));
  });
}

function moveFile(from, to) {
  try {
    fs.renameSync(from, to);
  } catch (_e) {
    fs.copyFileSync(from, to);
    fs.rmSync(from, { force: true });
  }
}

function removeQuietly(filePath) {
  if (!filePath) return;
  try {
    fs.rmSync(filePath, { force: true });
  } catch (_e) {
    /* ignore */
  }
}

function fileIsFile(filePath) {
  try {
    return fs.statSync(filePath).isFile();
  } catch (_e) {
    return false;
  }
}

function getUploadedFile(req, fieldName) {
  const files = req.files || [];
  return files.find((file) => file.fieldname === fieldName) || null;
}

function cleanupStagedFiles(req) {
  (req.files || []).forEach((file) => removeQuietly(file.path));
}

function sendDownload(res, next, filePath, downloadName) {
  res.download(filePath, downloadName, (err) => {
    if (err && !res.headersSent) next(err);
  });
}

/* ------------------------------------------------------------------ */
/* 会话（内存 Map + HttpOnly Cookie）                                   */
/* ------------------------------------------------------------------ */

const sessions = new Map();

function parseCookies(header) {
  const out = {};
  if (!header) return out;
  String(header)
    .split(';')
    .forEach((part) => {
      const idx = part.indexOf('=');
      if (idx === -1) return;
      const key = part.slice(0, idx).trim();
      const value = part.slice(idx + 1).trim();
      if (!key) return;
      try {
        out[key] = decodeURIComponent(value);
      } catch (_e) {
        out[key] = value;
      }
    });
  return out;
}

function newSessionData() {
  return { flashes: [] };
}

setInterval(() => {
  // 简单清理：限制会话数量，避免长时间运行后内存无限增长
  if (sessions.size <= 5000) return;
  const keys = Array.from(sessions.keys()).slice(0, sessions.size - 5000);
  keys.forEach((key) => sessions.delete(key));
}, 60 * 60 * 1000).unref();

app.use((req, res, next) => {
  const cookies = parseCookies(req.headers.cookie);
  let sid = cookies[SESSION_COOKIE];
  if (!sid || !sessions.has(sid)) {
    sid = crypto.randomBytes(24).toString('base64url');
    sessions.set(sid, newSessionData());
    res.cookie(SESSION_COOKIE, sid, { httpOnly: true, sameSite: 'lax', path: '/', maxAge: 14 * 24 * 3600 * 1000 });
  }
  req.sessionId = sid;
  req.session = sessions.get(sid);
  if (!Array.isArray(req.session.flashes)) req.session.flashes = [];
  req.maxUploadMb = MAX_UPLOAD_MB;
  req.flash = (category, message) => {
    req.session.flashes.push([category, message]);
  };
  req.csrfToken = () => {
    if (!req.session.csrf_token) {
      req.session.csrf_token = crypto.randomBytes(24).toString('base64url');
    }
    return req.session.csrf_token;
  };
  const uid = req.session.user_id;
  if (uid) {
    const user = store.findUserById(uid);
    if (!user) {
      delete req.session.user_id;
      req.currentUser = null;
    } else {
      req.currentUser = toPublicUser(user);
    }
  } else {
    req.currentUser = null;
  }
  next();
});

function toPublicUser(user) {
  if (!user) return null;
  return { id: user.id, username: user.username, role: user.role, created_at: user.created_at };
}

function clearSession(req) {
  const fresh = newSessionData();
  Object.keys(req.session).forEach((key) => delete req.session[key]);
  Object.assign(req.session, fresh);
}

/* ------------------------------------------------------------------ */
/* 请求体解析 / CSRF                                                   */
/* ------------------------------------------------------------------ */

app.use(express.urlencoded({ extended: false, limit: `${MAX_UPLOAD_MB}mb` }));

const uploadStorage = multer.diskStorage({
  destination(_req, _file, cb) {
    cb(null, STAGING_DIR);
  },
  filename(_req, _file, cb) {
    cb(null, crypto.randomBytes(16).toString('hex'));
  },
});

const multipartParser = multer({
  storage: uploadStorage,
  limits: { fileSize: MAX_UPLOAD_MB * 1024 * 1024, files: 4 },
}).any();

app.use((req, res, next) => {
  if (!req.is('multipart/form-data')) return next();
  return multipartParser(req, res, next);
});

app.use((req, res, next) => {
  if (!['POST', 'PUT', 'PATCH', 'DELETE'].includes(req.method)) return next();
  if (req.path.startsWith('/api/')) return next();
  const sent = (req.body && req.body.csrf_token) || req.get('X-CSRF-Token') || '';
  const expected = req.session.csrf_token || '';
  if (!expected || !safeCompare(sent, expected)) {
    req.flash('warn', '表单安全校验已过期，请刷新页面后重试。');
    return sendErrorPage(req, res, 400);
  }
  return next();
});

/* ------------------------------------------------------------------ */
/* 鉴权装饰器                                                          */
/* ------------------------------------------------------------------ */

function currentUserRow(req) {
  return req.currentUser || null;
}

function loginRequired(handler) {
  return (req, res, next) => {
    if (!currentUserRow(req)) {
      req.flash('warn', '请先登录账号后再继续操作。');
      return res.redirect(`/login?next=${encodeURIComponent(req.path)}`);
    }
    return handler(req, res, next);
  };
}

function adminRequired(handler) {
  return (req, res, next) => {
    const user = currentUserRow(req);
    if (!user) {
      req.flash('warn', '请先使用管理员账号登录。');
      return res.redirect(`/login?next=${encodeURIComponent(req.path)}`);
    }
    if (user.role !== 'admin') {
      return sendErrorPage(req, res, 403);
    }
    return handler(req, res, next);
  };
}

function hasValidApiToken(req) {
  let token = '';
  const auth = req.get('Authorization') || '';
  if (auth.toLowerCase().startsWith('bearer ')) token = auth.slice(7).trim();
  if (!token) token = (req.get('X-API-Token') || '').trim();
  if (!token) return false;
  const digest = crypto.createHash('sha256').update(token, 'utf8').digest('hex');
  return Boolean(store.tokenByHash(digest));
}

function apiAdminAuthorized(req) {
  const user = currentUserRow(req);
  return Boolean((user && user.role === 'admin') || hasValidApiToken(req));
}

/* ------------------------------------------------------------------ */
/* 渲染与错误页                                                        */
/* ------------------------------------------------------------------ */

const ERROR_PAGES = {
  400: { title: '请求无效', detail: '提交的参数或安全令牌校验未通过，请返回上一页刷新后重试。' },
  403: { title: '无权访问', detail: '当前账号没有执行该操作的权限，请切换管理员账号或返回首页。' },
  404: { title: '页面不存在', detail: '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。' },
  500: { title: '服务器内部错误', detail: '处理请求时发生意外错误，请稍后重试或查看服务日志。' },
};

function sendPage(req, res, endpoint, template, data, status) {
  req.routeEndpoint = endpoint;
  const html = renderer.renderPage(req, template, data || {});
  res.status(status || 200).type('html').send(html);
}

function sendErrorPage(req, res, code) {
  const info = code === 413
    ? {
        title: '文件超出大小限制',
        detail: `单个上传文件不能超过 ${MAX_UPLOAD_MB}\u00a0MB，请压缩后重新上传。`,
      }
    : ERROR_PAGES[code] || ERROR_PAGES[500];
  return sendPage(
    req,
    res,
    null,
    'error.html',
    { code, title: info.title, detail: info.detail },
    code
  );
}

function urlForRequest(req) {
  return makeUrlFor(req);
}

function safeRedirectTarget(req, fallbackEndpoint) {
  const ref = req.get('referer') || '';
  if (ref) {
    try {
      const parsed = new URL(ref);
      const host = req.get('host') || '';
      if (!parsed.host || parsed.host === host) {
        let target = parsed.pathname || '/';
        if (parsed.search) target += parsed.search;
        if (target.startsWith('/') && !target.startsWith('//')) return target;
      }
    } catch (_e) {
      /* ignore */
    }
  }
  return urlForRequest(req)(fallbackEndpoint);
}

/* ------------------------------------------------------------------ */
/* 首页与 APK 下载                                                     */
/* ------------------------------------------------------------------ */

app.get('/', (req, res) => {
  const latestApk = store.latestApkRow() || null;
  const recentScripts = store.recentScripts(6);
  const guestbookCount = store.guestbookAggregate().cnt;
  const stats = {
    apks: store.apkAggregate().cnt,
    scripts: store.scriptAggregate().cnt,
    extensions: store.extensionAggregate().cnt,
    guestbook: guestbookCount,
    messages: guestbookCount,
  };
  sendPage(req, res, 'index', 'index.html', {
    latest_apk: latestApk,
    recent_scripts: recentScripts,
    stats,
  });
});

app.get('/releases', (req, res) => {
  const q = String(req.query.q || '').trim();
  const abi = String(req.query.abi || '').trim();
  let buildType = String(req.query.build_type || '').trim().toLowerCase();
  if (buildType !== 'release' && buildType !== 'debug') buildType = '';
  let sort = String(req.query.sort || 'newest').trim().toLowerCase();
  if (sort !== 'newest' && sort !== 'downloads') sort = 'newest';

  const rows = store.queryApks({ q, abi, buildType, sort });
  const latestApk = store.latestApkRow() || null;
  const agg = store.apkAggregate();
  const existingAbis = store.distinctApkAbis();
  const abiOptions = Array.from(new Set(APK_ABIS.concat(existingAbis)));

  sendPage(req, res, 'releases', 'releases.html', {
    releases: rows,
    latest_apk: latestApk,
    abi_options: abiOptions,
    total_count: agg.cnt,
    total_downloads: agg.dl,
    q,
    active_abi: abi,
    active_build_type: buildType,
    active_sort: sort,
  });
});

function apkDownloadName(apk) {
  const ext = path.extname(apk.filename).toLowerCase() || '.apk';
  return `AutoLua_${apk.version}_${apk.abi}${ext}`;
}

app.get('/download/latest', (req, res, next) => {
  const apk = store.latestApkRow();
  if (!apk) {
    req.flash('warn', '暂无可下载的 APK，请管理员前往后台上传。');
    return res.redirect('/');
  }
  const filePath = path.join(APK_DIR, apk.filename);
  if (!fileIsFile(filePath)) {
    req.flash('error', '安装包文件在磁盘中缺失，请联系管理员重新上传。');
    return res.redirect('/');
  }
  store.incrementApkDownloads(apk.id);
  return sendDownload(res, next, filePath, apkDownloadName(apk));
});

app.get('/download/apk/:apk_id(\\d+)', (req, res, next) => {
  const apk = store.apkById(req.params.apk_id);
  const filePath = apk ? path.join(APK_DIR, apk.filename) : null;
  if (!apk || !fileIsFile(filePath)) return sendErrorPage(req, res, 404);
  store.incrementApkDownloads(apk.id);
  return sendDownload(res, next, filePath, apkDownloadName(apk));
});

/* ------------------------------------------------------------------ */
/* 账号：注册 / 登录 / 退出 / 改密 / 注销                              */
/* ------------------------------------------------------------------ */

const USERNAME_RE = /^[a-zA-Z0-9_\u4e00-\u9fa5]{3,24}$/;

app.get('/api/v1/auth/check-username', (req, res) => {
  const username = String(req.query.u || '').trim();
  if (!username) {
    return res.json({ valid: false, available: false, message: '请输入用户名' });
  }
  if (!USERNAME_RE.test(username)) {
    return res.json({ valid: false, available: false, message: '需为 3~24 位字母、数字、下划线或中文' });
  }
  if (store.userExists(username)) {
    return res.json({ valid: true, available: false, message: '该用户名已被注册，请换一个或直接登录' });
  }
  return res.json({ valid: true, available: true, message: '用户名可用' });
});

function renderAuth(req, res, options) {
  sendPage(req, res, req.path === '/register' ? 'register' : 'login', 'auth.html', {
    mode: options.mode,
    username: options.username || '',
    is_first_user: options.isFirstUser,
  });
}

app.get('/register', (req, res) => {
  if (currentUserRow(req)) return res.redirect('/account');
  renderAuth(req, res, { mode: 'register', username: '', isFirstUser: store.countUsers() === 0 });
});

app.post('/register', (req, res) => {
  if (currentUserRow(req)) return res.redirect('/account');
  const isFirstUser = store.countUsers() === 0;
  const username = String((req.body && req.body.username) || '').trim();
  const password = String((req.body && req.body.password) || '');
  const confirm = String((req.body && req.body.confirm_password) || '');

  if (!USERNAME_RE.test(username)) {
    req.flash('error', '用户名需为 3~24 位字母、数字、下划线或中文，请修改后重试。');
    return renderAuth(req, res, { mode: 'register', username, isFirstUser });
  }
  if (password.length < 6) {
    req.flash('error', '密码长度至少 6 位，请重新设置。');
    return renderAuth(req, res, { mode: 'register', username, isFirstUser });
  }
  if (password !== confirm) {
    req.flash('error', '两次输入的密码不一致，请核对后重试。');
    return renderAuth(req, res, { mode: 'register', username, isFirstUser });
  }
  if (store.userExists(username)) {
    req.flash('error', '该用户名已被注册，请换一个用户名或直接登录。');
    return renderAuth(req, res, { mode: 'register', username, isFirstUser });
  }

  const role = store.countUsers() === 0 ? 'admin' : 'user';
  const user = store.createUser({ username, password_hash: generatePasswordHash(password), role });
  req.session.user_id = user.id;
  req.flash(
    'ok',
    '注册成功，已自动登录。' + (role === 'admin' ? '首个账号已自动授予管理员权限。' : '')
  );
  if (role === 'admin') return res.redirect('/admin');
  const nextUrl = String(req.query.next || '');
  if (nextUrl.startsWith('/') && !nextUrl.startsWith('//')) return res.redirect(nextUrl);
  return res.redirect('/scripts');
});

app.get('/login', (req, res) => {
  if (currentUserRow(req)) return res.redirect('/account');
  renderAuth(req, res, { mode: 'login', username: '', isFirstUser: store.countUsers() === 0 });
});

app.post('/login', (req, res) => {
  if (currentUserRow(req)) return res.redirect('/account');
  const isFirstUser = store.countUsers() === 0;
  const username = String((req.body && req.body.username) || '').trim();
  const password = String((req.body && req.body.password) || '');
  const user = store.findUserByUsername(username);
  if (!user || !checkPasswordHash(user.password_hash, password)) {
    req.flash('error', '用户名或密码错误，请检查拼写后重试。');
    return renderAuth(req, res, { mode: 'login', username, isFirstUser });
  }
  req.session.user_id = user.id;
  req.flash('ok', `已登录账号 ${user.username}。`);
  const nextUrl = String(req.query.next || '');
  if (nextUrl.startsWith('/') && !nextUrl.startsWith('//')) return res.redirect(nextUrl);
  return res.redirect('/');
});

app.post('/logout', loginRequired((req, res) => {
  clearSession(req);
  req.flash('ok', '已安全退出登录。');
  return res.redirect('/');
}));

app.get('/account', loginRequired((req, res) => {
  const user = currentUserRow(req);
  const myScripts = store.scriptsByAuthor(user.id);
  const myMessages = store.guestbookByUser(user.id, 20);
  const myScriptsDownloads = myScripts.reduce((acc, item) => acc + (item.downloads || 0), 0);
  const msgAgg = store.guestbookAggregateForUser(user.id);
  const adminCount = store.countAdmins();
  const canDeleteSelf = !(user.role === 'admin' && adminCount <= 1);
  sendPage(req, res, 'account', 'account.html', {
    my_scripts: myScripts,
    my_messages: myMessages,
    my_scripts_downloads: myScriptsDownloads,
    my_messages_total: msgAgg.cnt,
    my_replied_count: msgAgg.rep,
    can_delete_self: canDeleteSelf,
  });
}));

app.get('/api/v1/account/activity', loginRequired((req, res) => {
  const user = currentUserRow(req);
  const urlFor = urlForRequest(req);
  const myScripts = store.scriptsByAuthor(user.id);
  const myMessages = store.guestbookByUser(user.id, 20);
  const msgAgg = store.guestbookAggregateForUser(user.id);
  const totalDownloads = myScripts.reduce((acc, item) => acc + (item.downloads || 0), 0);
  res.json({
    stats: {
      scriptCount: myScripts.length,
      totalDownloads,
      messageCount: msgAgg.cnt,
      repliedCount: msgAgg.rep,
    },
    scripts: myScripts.map((s) => ({
      id: s.id,
      name: s.name,
      version: s.version,
      sizeBytes: s.size_bytes || 0,
      sizeFormatted: formatSize(s.size_bytes || 0),
      downloads: s.downloads || 0,
      updatedAt: s.updated_at || 0,
      inspectUrl: urlFor('scripts', { inspect: s.id }),
      downloadUrl: urlFor('download_script', { script_id: s.id }),
      deleteUrl: urlFor('delete_script', { script_id: s.id }),
    })),
    messages: myMessages.map((m) => ({
      id: m.id,
      category: m.category || '讨论',
      message: m.message,
      createdAt: m.created_at || 0,
      adminReply: m.admin_reply || '',
      repliedAt: m.replied_at || 0,
      repliedBy: m.replied_by || '',
      deleteUrl: urlFor('delete_message', { msg_id: m.id }),
    })),
  });
}));

app.post('/account/password', loginRequired((req, res) => {
  const user = currentUserRow(req);
  const oldPw = String((req.body && req.body.old_password) || '');
  const newPw = String((req.body && req.body.new_password) || '');
  const confirmPw = String((req.body && req.body.confirm_password) || '');
  const row = store.findUserById(user.id);
  if (!row || !checkPasswordHash(row.password_hash, oldPw)) {
    req.flash('error', '当前密码不正确，请重新输入。');
    return res.redirect('/account');
  }
  if (newPw.length < 6) {
    req.flash('error', '新密码长度至少 6 位。');
    return res.redirect('/account');
  }
  if (newPw !== confirmPw) {
    req.flash('error', '两次输入的新密码不一致。');
    return res.redirect('/account');
  }
  store.setUserPasswordHash(user.id, generatePasswordHash(newPw));
  req.flash('ok', '密码已更新。');
  return res.redirect('/account');
}));

app.post('/account/delete', loginRequired((req, res) => {
  const user = currentUserRow(req);
  const password = String((req.body && req.body.password) || '');
  const deleteScripts = (req.body && req.body.delete_scripts) === '1';
  const row = store.findUserById(user.id);
  if (!row || !checkPasswordHash(row.password_hash, password)) {
    req.flash('error', '登录密码校验失败，无法注销账号。');
    return res.redirect('/account');
  }
  if (row.role === 'admin' && store.countAdmins() <= 1) {
    req.flash('warn', '系统至少需要保留 1 位管理员，请先在后台指定其他管理员后再注销。');
    return res.redirect('/account');
  }
  if (deleteScripts) {
    const owned = store.deleteScriptsByAuthor(user.id);
    owned.forEach((item) => removeQuietly(path.join(SCRIPT_DIR, item.filename)));
  }
  store.deleteUser(user.id);
  clearSession(req);
  req.flash('ok', '账号已永久注销。');
  return res.redirect('/');
}));

/* ------------------------------------------------------------------ */
/* 脚本广场                                                            */
/* ------------------------------------------------------------------ */

app.get('/scripts', (req, res) => {
  const q = String(req.query.q || '').trim();
  const category = String(req.query.category || '').trim();
  const author = String(req.query.author || '').trim();
  let sort = String(req.query.sort || 'newest').trim().toLowerCase();
  if (sort !== 'newest' && sort !== 'downloads') sort = 'newest';
  const rawInspect = req.query.inspect;
  let inspectId = null;
  if (rawInspect !== undefined && /^-?\d+$/.test(String(rawInspect).trim())) {
    inspectId = parseInt(String(rawInspect).trim(), 10);
  }

  const rows = store.queryScripts({ q, category, author, sort });
  const agg = store.scriptAggregate();
  const categoryCounts = store.scriptCategoryCounts();

  sendPage(req, res, 'scripts', 'scripts.html', {
    scripts: rows,
    q,
    active_category: category,
    active_author: author,
    active_sort: sort,
    inspect_id: inspectId,
    total_count: agg.cnt,
    total_downloads: agg.dl,
    category_counts: categoryCounts,
    categories: SCRIPT_CATEGORIES,
  });
});

app.post('/scripts', async (req, res, next) => {
  try {
    const user = currentUserRow(req);
    if (!user) {
      cleanupStagedFiles(req);
      req.flash('warn', '请先登录后再发布脚本。');
      return res.redirect('/login?next=%2Fscripts');
    }

    const name = String((req.body && req.body.name) || '').trim();
    const version = String((req.body && req.body.version) || '1.0.0').trim() || '1.0.0';
    const category = String((req.body && req.body.category) || '通用').trim() || '通用';
    const description = String((req.body && req.body.description) || '').trim();
    const upload = getUploadedFile(req, 'file');

    if (!name) {
      cleanupStagedFiles(req);
      req.flash('error', '请填写脚本名称。');
      return res.redirect('/scripts');
    }
    if (!upload || !upload.originalname) {
      cleanupStagedFiles(req);
      req.flash('error', '请选择要上传的 .zip 脚本包。');
      return res.redirect('/scripts');
    }

    let stored;
    try {
      stored = safeStoreName(upload.originalname, ['.zip']);
    } catch (error) {
      cleanupStagedFiles(req);
      req.flash('error', error.message);
      return res.redirect('/scripts');
    }

    const dst = path.join(SCRIPT_DIR, stored.name);
    moveFile(upload.path, dst);
    if (!(await archive.validateZipArchive(dst))) {
      removeQuietly(dst);
      req.flash('error', '上传的文件不是有效的 ZIP 压缩包（或包含不安全路径），请重新打包后上传。');
      return res.redirect('/scripts');
    }

    const digest = await sha256OfFile(dst);
    const size = fs.statSync(dst).size;
    store.insertScript({
      name: name.slice(0, 60),
      version: version.slice(0, 24),
      category: category.slice(0, 20),
      description: description.slice(0, 1000),
      filename: stored.name,
      sha256: digest,
      size_bytes: size,
      author_id: user.id,
      author_name: user.username,
    });
    req.flash('ok', `脚本「${name}」已发布。`);
    return res.redirect('/scripts');
  } catch (error) {
    cleanupStagedFiles(req);
    return next(error);
  }
});

app.get('/scripts/:script_id(\\d+)/download', (req, res, next) => {
  const row = store.scriptById(req.params.script_id);
  const filePath = row ? path.join(SCRIPT_DIR, row.filename) : null;
  if (!row || !fileIsFile(filePath)) return sendErrorPage(req, res, 404);
  store.incrementScriptDownloads(row.id);
  const base = secureFilename(row.name) || 'script';
  return sendDownload(res, next, filePath, `${base}_${row.version}.zip`);
});

app.post('/scripts/:script_id(\\d+)/update', loginRequired(async (req, res, next) => {
  try {
    const user = currentUserRow(req);
    const row = store.scriptById(req.params.script_id);
    if (!row) {
      cleanupStagedFiles(req);
      return sendErrorPage(req, res, 404);
    }
    if (user.role !== 'admin' && row.author_id !== user.id) {
      cleanupStagedFiles(req);
      return sendErrorPage(req, res, 403);
    }

    const name = String((req.body && req.body.name) || '').trim() || row.name;
    const version = String((req.body && req.body.version) || '').trim() || row.version;
    const category = String((req.body && req.body.category) || '').trim() || row.category;
    const description = String((req.body && req.body.description) || '').trim();
    const upload = getUploadedFile(req, 'file');

    let storedName = row.filename;
    let digest = row.sha256;
    let size = row.size_bytes;

    if (upload && upload.originalname) {
      let stored;
      try {
        stored = safeStoreName(upload.originalname, ['.zip']);
      } catch (error) {
        cleanupStagedFiles(req);
        req.flash('error', error.message);
        return res.redirect(safeRedirectTarget(req, 'scripts'));
      }
      const dst = path.join(SCRIPT_DIR, stored.name);
      moveFile(upload.path, dst);
      if (!(await archive.validateZipArchive(dst))) {
        removeQuietly(dst);
        req.flash('error', '替换的压缩包无效，保留原版本未改动。');
        return res.redirect(safeRedirectTarget(req, 'scripts'));
      }
      removeQuietly(path.join(SCRIPT_DIR, row.filename));
      storedName = stored.name;
      digest = await sha256OfFile(dst);
      size = fs.statSync(dst).size;
    } else {
      cleanupStagedFiles(req);
    }

    store.updateScript(row.id, {
      name: name.slice(0, 60),
      version: version.slice(0, 24),
      category: category.slice(0, 20),
      description: description.slice(0, 1000),
      filename: storedName,
      sha256: digest,
      size_bytes: size,
    });
    req.flash('ok', `脚本「${name}」已更新。`);
    return res.redirect(safeRedirectTarget(req, 'scripts'));
  } catch (error) {
    cleanupStagedFiles(req);
    return next(error);
  }
}));

app.post('/scripts/:script_id(\\d+)/delete', loginRequired((req, res) => {
  const user = currentUserRow(req);
  const row = store.scriptById(req.params.script_id);
  if (!row) return sendErrorPage(req, res, 404);
  if (user.role !== 'admin' && row.author_id !== user.id) return sendErrorPage(req, res, 403);
  removeQuietly(path.join(SCRIPT_DIR, row.filename));
  store.deleteScript(row.id);
  req.flash('ok', `已删除脚本「${row.name}」。`);
  return res.redirect(safeRedirectTarget(req, 'scripts'));
}));

/* ------------------------------------------------------------------ */
/* 扩展资源                                                            */
/* ------------------------------------------------------------------ */

app.get('/extensions', (req, res) => {
  const q = String(req.query.q || '').trim();
  let sort = String(req.query.sort || 'newest').trim().toLowerCase();
  if (!['newest', 'downloads', 'size'].includes(sort)) sort = 'newest';
  const rows = store.queryExtensions({ q, sort });
  const agg = store.extensionAggregate();
  sendPage(req, res, 'extensions', 'extensions.html', {
    extensions: rows,
    q,
    active_sort: sort,
    total_count: agg.cnt,
    total_downloads: agg.dl,
  });
});

function handleExtensionDownload(req, res, next) {
  const row = store.extensionBySlug(req.params.slug);
  const filePath = row ? path.join(EXT_DIR, row.filename) : null;
  if (!row || !fileIsFile(filePath)) return sendErrorPage(req, res, 404);
  store.incrementExtensionDownloads(row.id);
  res.set('X-Checksum-SHA256', row.sha256);
  return sendDownload(res, next, filePath, row.filename);
}

app.get('/extensions/:slug/download', handleExtensionDownload);
app.get('/api/v1/extensions/:slug/download', handleExtensionDownload);

/* ------------------------------------------------------------------ */
/* 留言与反馈                                                          */
/* ------------------------------------------------------------------ */

const lastPostByIp = new Map();

function normalizeCategory(value, fallback) {
  if (GUESTBOOK_CATEGORIES.includes(value)) return value;
  return fallback;
}

app.get('/guestbook', (req, res) => {
  const q = String(req.query.q || '').trim();
  let category = String(req.query.category || '').trim();
  if (!GUESTBOOK_CATEGORIES.includes(category)) category = '';
  const repliedOnly = String(req.query.replied || '').trim() === '1';
  const rows = store.queryGuestbook({ q, category, repliedOnly, limit: 100 });
  const agg = store.guestbookAggregate();
  const draftRaw = req.session.gb_draft || {};
  delete req.session.gb_draft;
  const draft = makeDictLike(draftRaw);
  sendPage(req, res, 'guestbook', 'guestbook.html', {
    messages: rows,
    categories: GUESTBOOK_CATEGORIES,
    q,
    active_category: category,
    replied_only: repliedOnly,
    total_count: agg.cnt,
    replied_count: agg.rep,
    draft,
  });
});

function makeDictLike(obj) {
  const source = obj || {};
  const wrapper = {};
  Object.keys(source).forEach((key) => {
    wrapper[key] = source[key];
  });
  Object.defineProperty(wrapper, 'get', {
    value(key, fallback) {
      const value = source[key];
      if (value === undefined || value === null) return fallback === undefined ? null : fallback;
      return value;
    },
    enumerable: false,
  });
  Object.defineProperty(wrapper, 'has', {
    value(key) {
      return Object.prototype.hasOwnProperty.call(source, key);
    },
    enumerable: false,
  });
  return wrapper;
}

app.post('/guestbook', (req, res) => {
  const forwarded = req.get('X-Forwarded-For') || req.socket.remoteAddress || '';
  const ip = String(forwarded).split(',')[0].trim();
  const nowSeconds = Date.now() / 1000;

  if (lastPostByIp.size > 512) {
    const cutoff = nowSeconds - 3600;
    Array.from(lastPostByIp.entries()).forEach(([key, value]) => {
      if (value < cutoff) lastPostByIp.delete(key);
    });
  }

  const user = currentUserRow(req);
  const defaultNick = user ? user.username : '匿名用户';
  const rawNick = String((req.body && req.body.nickname) || '').trim();
  const nickname = rawNick || defaultNick;
  const contact = String((req.body && req.body.contact) || '').trim();
  let category = String((req.body && req.body.category) || '讨论').trim();
  if (!GUESTBOOK_CATEGORIES.includes(category)) category = '讨论';
  const message = String((req.body && req.body.message) || '').trim();

  const saveDraft = () => {
    req.session.gb_draft = {
      nickname: rawNick.slice(0, 32),
      contact: contact.slice(0, 80),
      category,
      message: message.slice(0, 1000),
    };
  };

  const waitSec = 10 - (nowSeconds - (lastPostByIp.get(ip) || 0));
  if (waitSec > 0) {
    saveDraft();
    req.flash('warn', `发言太频繁，请等待 ${Math.max(1, Math.floor(waitSec) + 1)} 秒后再提交（已为你保留草稿）。`);
    return res.redirect('/guestbook');
  }
  if (!message) {
    saveDraft();
    req.flash('error', '请输入留言内容后再提交。');
    return res.redirect('/guestbook');
  }
  if (message.length > 1000) {
    saveDraft();
    req.flash('error', '留言内容请控制在 1000 字以内。');
    return res.redirect('/guestbook');
  }

  lastPostByIp.set(ip, nowSeconds);
  const ipHash = crypto.createHash('sha256').update(ip, 'utf8').digest('hex').slice(0, 12);
  store.insertGuestbook({
    nickname: nickname.slice(0, 32),
    contact: contact.slice(0, 80),
    category,
    message,
    ip_hash: ipHash,
    user_id: user ? user.id : null,
  });
  delete req.session.gb_draft;
  req.flash('ok', '留言已发布。');
  return res.redirect('/guestbook');
});

app.post('/guestbook/:msg_id(\\d+)/reply', adminRequired((req, res) => {
  const user = currentUserRow(req);
  const row = store.guestbookById(req.params.msg_id);
  if (!row) return sendErrorPage(req, res, 404);
  const replyText = String((req.body && req.body.admin_reply) || '').trim().slice(0, 1000);
  if (replyText) {
    store.replyGuestbook(row.id, { admin_reply: replyText, replied_by: user.username });
    req.flash('ok', '官方回复已保存。');
  } else {
    store.replyGuestbook(row.id, { admin_reply: '', replied_by: '' });
    req.flash('ok', '已清空该条留言的官方回复。');
  }
  return res.redirect(safeRedirectTarget(req, 'guestbook'));
}));

app.get('/api/v1/guestbook', (req, res) => {
  const q = String(req.query.q || '').trim();
  let category = String(req.query.category || '').trim();
  if (!GUESTBOOK_CATEGORIES.includes(category)) category = '';
  const repliedOnly = String(req.query.replied || '').trim() === '1';
  const rows = store.queryGuestbook({ q, category, repliedOnly, limit: 100 });
  const agg = store.guestbookAggregate();
  res.json({
    total: rows.length,
    totalAll: agg.cnt,
    repliedCount: agg.rep,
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

app.post('/guestbook/:msg_id(\\d+)/delete', loginRequired((req, res) => {
  const user = currentUserRow(req);
  const row = store.guestbookById(req.params.msg_id);
  if (!row) return sendErrorPage(req, res, 404);
  if (user.role !== 'admin' && row.user_id !== user.id) return sendErrorPage(req, res, 403);
  store.deleteGuestbook(row.id);
  req.flash('ok', '已删除留言。');
  return res.redirect(safeRedirectTarget(req, 'guestbook'));
}));

/* ------------------------------------------------------------------ */
/* 后台管理                                                            */
/* ------------------------------------------------------------------ */

function adminMetrics() {
  const apkAgg = store.apkAggregate();
  const extAgg = store.extensionAggregate();
  const scrAgg = store.scriptAggregate();
  const gbAgg = store.guestbookAggregate();
  return {
    total_downloads: (apkAgg.dl || 0) + (extAgg.dl || 0) + (scrAgg.dl || 0),
    total_storage_bytes: (apkAgg.sz || 0) + (extAgg.sz || 0) + (scrAgg.sz || 0),
    total_storage_formatted: formatSize((apkAgg.sz || 0) + (extAgg.sz || 0) + (scrAgg.sz || 0)),
    pending_guestbook: gbAgg.pending || 0,
    counts: {
      apks: apkAgg.cnt || 0,
      extensions: extAgg.cnt || 0,
      scripts: scrAgg.cnt || 0,
      guestbook: gbAgg.cnt || 0,
      tokens: store.countTokens(),
      users: store.countUsers(),
    },
  };
}

app.get('/admin', adminRequired((req, res) => {
  let tab = String(req.query.tab || 'apks').trim().toLowerCase();
  if (!['apks', 'extensions', 'scripts', 'guestbook', 'tokens', 'users'].includes(tab)) tab = 'apks';
  const newTokenOnce = req.session.new_token_once || null;
  delete req.session.new_token_once;
  sendPage(req, res, 'admin', 'admin.html', {
    active_tab: tab,
    new_token_once: newTokenOnce,
    admin_metrics: adminMetrics(),
    apks: store.queryApks({}).slice().sort((a, b) => b.id - a.id),
    extensions: store.listExtensions(),
    scripts: store.queryScripts({}),
    messages: store.listGuestbook(50),
    tokens: store.listTokens(),
    users: store.listUsers().map(toPublicUser),
  });
}));

app.get('/api/v1/admin/overview', adminRequired((req, res) => {
  const m = adminMetrics();
  res.json({
    totalDownloads: m.total_downloads,
    totalStorageBytes: m.total_storage_bytes,
    totalStorageFormatted: m.total_storage_formatted,
    pendingGuestbook: m.pending_guestbook,
    counts: m.counts,
  });
}));

app.post('/admin/upload/apk', adminRequired(async (req, res, next) => {
  try {
    const version = String((req.body && req.body.version) || '').trim();
    const abi = String((req.body && req.body.abi) || 'arm64-v8a').trim() || 'arm64-v8a';
    const buildType = String((req.body && req.body.build_type) || 'release').trim() || 'release';
    const changelog = String((req.body && req.body.changelog) || '').trim();
    const upload = getUploadedFile(req, 'file');

    if (!version || !upload || !upload.originalname) {
      cleanupStagedFiles(req);
      req.flash('error', '请填写版本号并选择 APK 安装包文件。');
      return res.redirect('/admin?tab=apks');
    }

    let stored;
    try {
      stored = safeStoreName(upload.originalname, ['.apk', '.zip']);
    } catch (error) {
      cleanupStagedFiles(req);
      req.flash('error', error.message);
      return res.redirect('/admin?tab=apks');
    }

    const dst = path.join(APK_DIR, stored.name);
    moveFile(upload.path, dst);
    if (!(await archive.isZipFile(dst))) {
      removeQuietly(dst);
      req.flash('error', '上传的文件不是有效的 APK/ZIP 安装包，请检查后重试。');
      return res.redirect('/admin?tab=apks');
    }

    const digest = await sha256OfFile(dst);
    const size = fs.statSync(dst).size;
    store.clearLatestApks();
    store.insertApk({
      version: version.slice(0, 32),
      abi: abi.slice(0, 24),
      build_type: buildType.slice(0, 16),
      filename: stored.name,
      changelog: changelog.slice(0, 1000),
      sha256: digest,
      size_bytes: size,
      is_latest: 1,
    });
    req.flash('ok', `APK v${version}（${abi}）已上传并设为最新版本。`);
    return res.redirect('/admin?tab=apks');
  } catch (error) {
    cleanupStagedFiles(req);
    return next(error);
  }
}));

app.post('/admin/apk/:apk_id(\\d+)/set-latest', adminRequired((req, res) => {
  const row = store.apkById(req.params.apk_id);
  if (!row) return sendErrorPage(req, res, 404);
  store.markLatestApk(row.id);
  req.flash('ok', `已将 v${row.version} 设为默认下载的最新版本。`);
  return res.redirect('/admin?tab=apks');
}));

app.post('/admin/apk/:apk_id(\\d+)/delete', adminRequired((req, res) => {
  const row = store.apkById(req.params.apk_id);
  if (row) {
    removeQuietly(path.join(APK_DIR, row.filename));
    store.deleteApk(row.id);
    if (row.is_latest) {
      const prevId = store.newestApkId();
      if (prevId) store.markLatestApk(prevId);
    }
    req.flash('ok', `已删除 APK v${row.version}。`);
  }
  return res.redirect('/admin?tab=apks');
}));

function sanitizeSlug(raw) {
  const slug = String(raw || '')
    .trim()
    .toLowerCase()
    .replace(/[^a-zA-Z0-9_-]/g, '-')
    .replace(/^-+|-+$/g, '');
  return slug.slice(0, 64) || `ext-${crypto.randomBytes(3).toString('hex')}`;
}

app.post('/admin/upload/extension', adminRequired(async (req, res, next) => {
  try {
    const slug = sanitizeSlug((req.body && req.body.slug) || '');
    const name = String((req.body && req.body.name) || '').trim() || slug;
    const version = String((req.body && req.body.version) || '1.0.0').trim() || '1.0.0';
    const description = String((req.body && req.body.description) || '').trim();
    const upload = getUploadedFile(req, 'file');

    if (!upload || !upload.originalname) {
      cleanupStagedFiles(req);
      req.flash('error', '请选择要上传的扩展文件。');
      return res.redirect('/admin?tab=extensions');
    }

    const stored = safeStoreName(upload.originalname);
    const dst = path.join(EXT_DIR, stored.name);
    moveFile(upload.path, dst);
    const digest = await sha256OfFile(dst);
    const size = fs.statSync(dst).size;

    const old = store.extensionBySlug(slug);
    if (old) removeQuietly(path.join(EXT_DIR, old.filename));
    const result = store.upsertExtension({
      slug,
      name: name.slice(0, 60),
      version: version.slice(0, 24),
      description: description.slice(0, 500),
      filename: stored.name,
      sha256: digest,
      size_bytes: size,
    });
    if (result.created) {
      req.flash('ok', `扩展「${name}」已上传（slug：${slug}）。`);
    } else {
      req.flash('ok', `扩展「${name}」已覆盖更新为 v${version}。`);
    }
    return res.redirect('/admin?tab=extensions');
  } catch (error) {
    cleanupStagedFiles(req);
    return next(error);
  }
}));

app.post('/admin/extension/:ext_id(\\d+)/delete', adminRequired((req, res) => {
  const row = store.extensionById(req.params.ext_id);
  if (row) {
    removeQuietly(path.join(EXT_DIR, row.filename));
    store.deleteExtension(row.id);
    req.flash('ok', `已删除扩展「${row.name}」。`);
  }
  return res.redirect('/admin?tab=extensions');
}));

app.post('/admin/tokens/create', adminRequired((req, res) => {
  const label = String((req.body && req.body.label) || '上传令牌').trim().slice(0, 40) || '上传令牌';
  const raw = `mc_${crypto.randomBytes(24).toString('base64url')}`;
  const tokenHash = crypto.createHash('sha256').update(raw, 'utf8').digest('hex');
  store.createToken({ label, token_hash: tokenHash, token_prefix: `${raw.slice(0, 8)}…` });
  req.session.new_token_once = { label, raw };
  req.flash('ok', '新令牌已生成，请在下方高亮区域立即复制保存（刷新页面后不再展示明文）。');
  return res.redirect('/admin?tab=tokens');
}));

app.post('/admin/tokens/:token_id(\\d+)/delete', adminRequired((req, res) => {
  store.deleteToken(req.params.token_id);
  req.flash('ok', '已吊销该上传令牌。');
  return res.redirect('/admin?tab=tokens');
}));

app.post('/admin/users/:user_id(\\d+)/role', adminRequired((req, res) => {
  const me = currentUserRow(req);
  const targetId = parseInt(req.params.user_id, 10);
  if (targetId === me.id) {
    req.flash('warn', '不能修改当前登录管理员自身的角色。');
    return res.redirect('/admin?tab=users');
  }
  const target = store.findUserById(targetId);
  if (!target) return sendErrorPage(req, res, 404);
  const newRole = target.role === 'admin' ? 'user' : 'admin';
  store.setUserRole(target.id, newRole);
  req.flash('ok', `已将用户「${target.username}」角色调整为 ${newRole}。`);
  return res.redirect('/admin?tab=users');
}));

app.post('/admin/users/:user_id(\\d+)/delete', adminRequired((req, res) => {
  const me = currentUserRow(req);
  const targetId = parseInt(req.params.user_id, 10);
  if (targetId === me.id) {
    req.flash('warn', '如需注销当前账号，请前往「账号设置」页面操作。');
    return res.redirect('/admin?tab=users');
  }
  const target = store.findUserById(targetId);
  if (target) {
    store.deleteUser(target.id);
    req.flash('ok', `已删除用户「${target.username}」。`);
  }
  return res.redirect('/admin?tab=users');
}));

/* ------------------------------------------------------------------ */
/* JSON API                                                            */
/* ------------------------------------------------------------------ */

app.get('/api/v1/latest-apk', (req, res) => {
  const abi = String(req.query.abi || '').trim();
  const urlFor = urlForRequest(req);
  let row = null;
  if (abi) {
    const rows = store
      .queryApks({ abi })
      .sort((a, b) => b.is_latest - a.is_latest || b.id - a.id);
    row = rows.length ? rows[0] : null;
  } else {
    row = store.latestApkRow() || null;
  }
  if (!row) return res.status(404).json({ error: 'no_apk' });
  return res.json({
    id: row.id,
    version: row.version,
    abi: row.abi,
    buildType: row.build_type,
    changelog: row.changelog,
    sha256: row.sha256,
    sizeBytes: row.size_bytes,
    downloads: row.downloads,
    downloadUrl: urlFor('download_apk', { apk_id: row.id, _external: true }),
    createdAt: row.created_at,
  });
});

app.get('/api/v1/apks', (req, res) => {
  const q = String(req.query.q || '').trim();
  const abi = String(req.query.abi || '').trim();
  let buildType = String(req.query.build_type || '').trim().toLowerCase();
  if (buildType !== 'release' && buildType !== 'debug') buildType = '';
  let sort = String(req.query.sort || 'newest').trim().toLowerCase();
  if (sort !== 'newest' && sort !== 'downloads') sort = 'newest';
  const urlFor = urlForRequest(req);

  const rows = store.queryApks({ q, abi, buildType, sort });
  const agg = store.apkAggregate();
  const latest = store.latestApkRow() || null;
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
      downloadUrl: urlFor('download_apk', { apk_id: r.id, _external: true }),
      createdAt: r.created_at,
    })),
  });
});

app.get('/api/v1/scripts', (req, res) => {
  const q = String(req.query.q || '').trim();
  const category = String(req.query.category || '').trim();
  const author = String(req.query.author || '').trim();
  let sort = String(req.query.sort || 'newest').trim().toLowerCase();
  if (sort !== 'newest' && sort !== 'downloads') sort = 'newest';
  const urlFor = urlForRequest(req);
  const rows = store.queryScripts({ q, category, author, sort });
  const agg = store.scriptAggregate();
  const categoryCounts = store.scriptCategoryCounts();
  res.json({
    total: rows.length,
    totalAll: agg.cnt,
    totalDownloads: agg.dl,
    categoryCounts: Object.fromEntries(
      Object.keys(categoryCounts).map((key) => [key, categoryCounts[key]])
    ),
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
      downloadUrl: urlFor('download_script', { script_id: r.id, _external: true }),
      inspectUrl: urlFor('api_script_inspect', { script_id: r.id, _external: true }),
      updatedAt: r.updated_at,
    })),
  });
});

app.get('/api/v1/scripts/:script_id(\\d+)/inspect', async (req, res) => {
  const row = store.scriptById(req.params.script_id);
  if (!row) {
    return res.status(404).json({ error: 'not_found', message: '脚本不存在或已被删除。' });
  }
  const zipPath = path.join(SCRIPT_DIR, row.filename);
  if (!fileIsFile(zipPath)) {
    return res
      .status(404)
      .json({ error: 'file_missing', message: '磁盘中的脚本压缩包已缺失，请联系作者或管理员重新上传。' });
  }
  let result;
  try {
    result = await archive.inspectScriptZip(zipPath);
  } catch (_e) {
    return res
      .status(422)
      .json({ error: 'corrupted_archive', message: '该脚本压缩包已损坏，无法解析目录结构。' });
  }
  const urlFor = urlForRequest(req);
  return res.json({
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
      downloadUrl: urlFor('download_script', { script_id: row.id, _external: true }),
    },
    archive: result,
  });
});

app.get('/api/v1/scripts/:script_id(\\d+)/file', async (req, res) => {
  const memberPath = String(req.query.path || '').trim();
  if (!archive.isSafeZipMember(memberPath)) {
    return res.status(400).json({ error: 'invalid_path', message: '无效的文件路径。' });
  }
  const row = store.scriptById(req.params.script_id);
  if (!row) {
    return res.status(404).json({ error: 'not_found', message: '脚本不存在或已被删除。' });
  }
  const zipPath = path.join(SCRIPT_DIR, row.filename);
  if (!fileIsFile(zipPath)) {
    return res.status(404).json({ error: 'file_missing', message: '磁盘中的脚本压缩包已缺失。' });
  }
  const [kind, previewable] = archive.classifyZipEntry(memberPath);
  if (!previewable) {
    return res.json({
      path: memberPath,
      kind,
      isBinary: true,
      reason: 'unsupported_type',
      content: '',
      truncated: false,
    });
  }
  try {
    const preview = await archive.readScriptMember(zipPath, memberPath);
    preview.kind = kind;
    return res.json(preview);
  } catch (error) {
    if (error && error.code === 'MEMBER_NOT_FOUND') {
      return res.status(404).json({ error: 'member_not_found', message: '压缩包中不存在该文件。' });
    }
    return res.status(422).json({ error: 'corrupted_archive', message: '压缩包已损坏，无法读取文件内容。' });
  }
});

app.get('/api/v1/extensions', (req, res) => {
  const q = String(req.query.q || '').trim();
  let sort = String(req.query.sort || 'newest').trim().toLowerCase();
  if (!['newest', 'downloads', 'size'].includes(sort)) sort = 'newest';
  const urlFor = urlForRequest(req);
  const rows = store.queryExtensions({ q, sort });
  const agg = store.extensionAggregate();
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
      metaUrl: urlFor('api_extension_detail', { slug: r.slug, _external: true }),
      downloadUrl: urlFor('download_extension', { slug: r.slug, _external: true }),
      updatedAt: r.updated_at,
    })),
  });
});

app.get('/api/v1/extensions/:slug', (req, res) => {
  const row = store.extensionBySlug(req.params.slug);
  if (!row) return res.status(404).json({ error: 'not_found', message: '扩展资源不存在。' });
  const urlFor = urlForRequest(req);
  return res.json({
    slug: row.slug,
    name: row.name,
    version: row.version,
    description: row.description,
    filename: row.filename,
    sha256: row.sha256,
    sizeBytes: row.size_bytes,
    downloads: row.downloads,
    downloadUrl: urlFor('download_extension', { slug: row.slug, _external: true }),
    updatedAt: row.updated_at,
  });
});

function searchAll(req, keyword, limit) {
  const kw = String(keyword || '').trim().slice(0, 80);
  const lim = Math.max(1, Math.min(parseInt(limit, 10) || 5, 10));
  const urlFor = urlForRequest(req);
  if (!kw) return { query: '', total: 0, apks: [], scripts: [], extensions: [] };

  const apks = store.searchApks(kw, lim);
  const scripts = store.searchScripts(kw, lim);
  const extensions = store.searchExtensions(kw, lim);

  return {
    query: kw,
    total: apks.length + scripts.length + extensions.length,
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
      pageUrl: urlFor('releases', { q: r.version }),
      downloadUrl: urlFor('download_apk', { apk_id: r.id }),
    })),
    scripts: scripts.map((r) => ({
      id: r.id,
      name: r.name,
      version: r.version,
      category: r.category,
      description: r.description,
      author: r.author_name,
      sizeBytes: r.size_bytes,
      downloads: r.downloads,
      updatedAt: r.updated_at,
      pageUrl: urlFor('scripts', { inspect: r.id }),
      downloadUrl: urlFor('download_script', { script_id: r.id }),
    })),
    extensions: extensions.map((r) => ({
      slug: r.slug,
      name: r.name,
      version: r.version,
      description: r.description,
      sizeBytes: r.size_bytes,
      downloads: r.downloads,
      updatedAt: r.updated_at,
      pageUrl: urlFor('extensions', { q: r.slug }),
      downloadUrl: urlFor('download_extension', { slug: r.slug }),
    })),
  };
}

app.get('/api/v1/search', (req, res) => {
  const q = String(req.query.q || '').trim();
  const limit = req.query.limit === undefined ? 5 : parseInt(String(req.query.limit), 10) || 5;
  res.json(searchAll(req, q, limit));
});

app.post('/api/v1/admin/upload', async (req, res, next) => {
  try {
    if (!apiAdminAuthorized(req)) {
      cleanupStagedFiles(req);
      return res.status(401).json({ error: 'unauthorized' });
    }

    const kind = String((req.body && req.body.kind) || '').trim().toLowerCase();
    const upload = getUploadedFile(req, 'file');
    if (!upload || !upload.originalname) {
      cleanupStagedFiles(req);
      return res.status(400).json({ error: 'missing_file' });
    }
    const urlFor = urlForRequest(req);

    if (kind === 'apk') {
      const version = String((req.body && req.body.version) || '').trim();
      if (!version) {
        cleanupStagedFiles(req);
        return res.status(400).json({ error: 'missing_version' });
      }
      const abi = String((req.body && req.body.abi) || 'arm64-v8a').trim() || 'arm64-v8a';
      const buildType = String((req.body && req.body.build_type) || 'release').trim() || 'release';
      const changelog = String((req.body && req.body.changelog) || '').trim();
      let stored;
      try {
        stored = safeStoreName(upload.originalname, ['.apk', '.zip']);
      } catch (error) {
        cleanupStagedFiles(req);
        return res.status(400).json({ error: 'invalid_file_type', detail: error.message });
      }
      const dst = path.join(APK_DIR, stored.name);
      moveFile(upload.path, dst);
      if (!(await archive.isZipFile(dst))) {
        removeQuietly(dst);
        return res.status(400).json({ error: 'invalid_apk_archive' });
      }
      const digest = await sha256OfFile(dst);
      const size = fs.statSync(dst).size;
      store.clearLatestApks();
      const row = store.insertApk({
        version: version.slice(0, 32),
        abi: abi.slice(0, 24),
        build_type: buildType.slice(0, 16),
        filename: stored.name,
        changelog: changelog.slice(0, 1000),
        sha256: digest,
        size_bytes: size,
        is_latest: 1,
      });
      return res.json({
        ok: true,
        kind: 'apk',
        id: row.id,
        version,
        sha256: digest,
        downloadUrl: urlFor('download_apk', { apk_id: row.id, _external: true }),
      });
    }

    if (kind === 'extension') {
      const slug = sanitizeSlug((req.body && req.body.slug) || path.basename(upload.originalname, path.extname(upload.originalname)));
      const name = String((req.body && req.body.name) || slug).trim() || slug;
      const version = String((req.body && req.body.version) || '1.0.0').trim() || '1.0.0';
      const description = String((req.body && req.body.description) || '').trim();
      const stored = safeStoreName(upload.originalname);
      const dst = path.join(EXT_DIR, stored.name);
      moveFile(upload.path, dst);
      const digest = await sha256OfFile(dst);
      const size = fs.statSync(dst).size;
      const old = store.extensionBySlug(slug);
      if (old) removeQuietly(path.join(EXT_DIR, old.filename));
      store.upsertExtension({
        slug,
        name: name.slice(0, 60),
        version: version.slice(0, 24),
        description: description.slice(0, 500),
        filename: stored.name,
        sha256: digest,
        size_bytes: size,
      });
      return res.json({
        ok: true,
        kind: 'extension',
        slug,
        version,
        sha256: digest,
        downloadUrl: urlFor('download_extension', { slug, _external: true }),
      });
    }

    if (kind === 'script') {
      const fallbackName = path.basename(upload.originalname, path.extname(upload.originalname));
      const name = String((req.body && req.body.name) || '').trim() || fallbackName;
      const version = String((req.body && req.body.version) || '1.0.0').trim() || '1.0.0';
      const category = String((req.body && req.body.category) || '通用').trim() || '通用';
      const description = String((req.body && req.body.description) || '').trim();
      let stored;
      try {
        stored = safeStoreName(upload.originalname, ['.zip']);
      } catch (error) {
        cleanupStagedFiles(req);
        return res.status(400).json({ error: 'invalid_file_type', detail: error.message });
      }
      const dst = path.join(SCRIPT_DIR, stored.name);
      moveFile(upload.path, dst);
      if (!(await archive.validateZipArchive(dst))) {
        removeQuietly(dst);
        return res.status(400).json({ error: 'invalid_zip_archive' });
      }
      const digest = await sha256OfFile(dst);
      const size = fs.statSync(dst).size;
      const row = store.insertScript({
        name: name.slice(0, 60),
        version: version.slice(0, 24),
        category: category.slice(0, 20),
        description: description.slice(0, 1000),
        filename: stored.name,
        sha256: digest,
        size_bytes: size,
        author_id: null,
        author_name: 'API',
      });
      return res.json({
        ok: true,
        kind: 'script',
        id: row.id,
        sha256: digest,
        downloadUrl: urlFor('download_script', { script_id: row.id, _external: true }),
      });
    }

    cleanupStagedFiles(req);
    return res.status(400).json({ error: 'invalid_kind', allowed: ['apk', 'extension', 'script'] });
  } catch (error) {
    cleanupStagedFiles(req);
    return next(error);
  }
});

app.delete('/api/v1/admin/apks/:apk_id(\\d+)', (req, res) => {
  if (!apiAdminAuthorized(req)) return res.status(401).json({ error: 'unauthorized' });
  const row = store.apkById(req.params.apk_id);
  if (!row) return res.status(404).json({ error: 'not_found' });
  removeQuietly(path.join(APK_DIR, row.filename));
  store.deleteApk(row.id);
  if (row.is_latest) {
    const prevId = store.newestApkId();
    if (prevId) store.markLatestApk(prevId);
  }
  return res.json({ ok: true, deleted: row.id });
});

app.delete('/api/v1/admin/extensions/:slug', (req, res) => {
  if (!apiAdminAuthorized(req)) return res.status(401).json({ error: 'unauthorized' });
  const row = store.extensionBySlug(req.params.slug);
  if (!row) return res.status(404).json({ error: 'not_found' });
  removeQuietly(path.join(EXT_DIR, row.filename));
  store.deleteExtensionBySlug(row.slug);
  return res.json({ ok: true, deleted: row.slug });
});

app.delete('/api/v1/admin/scripts/:script_id(\\d+)', (req, res) => {
  if (!apiAdminAuthorized(req)) return res.status(401).json({ error: 'unauthorized' });
  const row = store.scriptById(req.params.script_id);
  if (!row) return res.status(404).json({ error: 'not_found' });
  removeQuietly(path.join(SCRIPT_DIR, row.filename));
  store.deleteScript(row.id);
  return res.json({ ok: true, deleted: row.id });
});

/* ------------------------------------------------------------------ */
/* 站点元信息                                                          */
/* ------------------------------------------------------------------ */

const FAVICON_SVG =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">' +
  '<rect width="64" height="64" rx="14" fill="#09090b"/>' +
  '<path d="M32 14L48 48H40.6L37.2 40.4H26.8L23.4 48H16L32 14ZM32 24.4L29.1 34.4H34.9L32 24.4Z" fill="#fafafa"/>' +
  '<circle cx="46" cy="18" r="4.5" fill="#22d3ee"/>' +
  '</svg>';

function handleFavicon(_req, res) {
  res.set('Content-Type', 'image/svg+xml');
  res.set('Cache-Control', 'public, max-age=86400');
  res.send(FAVICON_SVG);
}

app.get('/favicon.svg', handleFavicon);
app.get('/favicon.ico', handleFavicon);

app.get('/robots.txt', (req, res) => {
  const sitemapUrl = urlForRequest(req)('sitemap_xml', { _external: true });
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

function xmlEscape(value) {
  return String(value)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;');
}

app.get('/sitemap.xml', (req, res) => {
  const urlFor = urlForRequest(req);
  const isoDate = (ts) => {
    const value = ts && ts > 0 ? ts : Math.floor(Date.now() / 1000);
    const date = new Date(value * 1000);
    const pad = (n) => String(n).padStart(2, '0');
    return `${date.getUTCFullYear()}-${pad(date.getUTCMonth() + 1)}-${pad(date.getUTCDate())}`;
  };

  const apkTs = store.maxApkCreatedAt();
  const scrTs = store.maxScriptUpdatedAt();
  const extTs = store.maxExtensionUpdatedAt();
  const gbTs = store.maxGuestbookCreatedAt();
  const candidates = [apkTs, scrTs, extTs, gbTs].filter((item) => item);
  const homeTs = candidates.length ? Math.max(...candidates) : Math.floor(Date.now() / 1000);

  const entries = [
    [urlFor('index', { _external: true }), isoDate(homeTs), 'daily', '1.0'],
    [urlFor('releases', { _external: true }), isoDate(apkTs), 'weekly', '0.9'],
    [urlFor('scripts', { _external: true }), isoDate(scrTs), 'daily', '0.9'],
    [urlFor('extensions', { _external: true }), isoDate(extTs), 'weekly', '0.8'],
    [urlFor('guestbook', { _external: true }), isoDate(gbTs), 'daily', '0.7'],
  ];
  const parts = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
  ];
  entries.forEach(([loc, lastmod, freq, prio]) => {
    parts.push(
      `  <url><loc>${xmlEscape(loc)}</loc><lastmod>${lastmod}</lastmod>` +
        `<changefreq>${freq}</changefreq><priority>${prio}</priority></url>`
    );
  });
  parts.push('</urlset>');
  res.set('Content-Type', 'application/xml; charset=utf-8');
  res.set('Cache-Control', 'public, max-age=1800');
  res.send(`${parts.join('\n')}\n`);
});

/* ------------------------------------------------------------------ */
/* 兜底与错误处理                                                      */
/* ------------------------------------------------------------------ */

// 与 Flask 一致：路径存在但方法不允许时返回 405（而非 404）
app.use((req, res, next) => {
  const allowed = new Set();
  const stack = (app._router && app._router.stack) || [];
  stack.forEach((layer) => {
    if (!layer.route || !layer.route.path) return;
    let matched = false;
    try {
      if (typeof layer.match === 'function') {
        matched = Boolean(layer.match(req.path));
      } else if (layer.regexp) {
        matched = layer.regexp.test(req.path);
      }
    } catch (_e) {
      matched = false;
    }
    if (matched) {
      Object.keys(layer.route.methods || {}).forEach((method) => allowed.add(method.toUpperCase()));
    }
  });
  if (allowed.size) {
    res.set('Allow', Array.from(allowed).join(', '));
    res.status(405).type('text/plain; charset=utf-8').send('405 Method Not Allowed');
    return;
  }
  return next();
});

app.use((req, res) => sendErrorPage(req, res, 404));

// eslint-disable-next-line no-unused-vars
app.use((err, req, res, _next) => {
  if (err instanceof multer.MulterError) {
    cleanupStagedFiles(req);
    if (err.code === 'LIMIT_FILE_SIZE') return sendErrorPage(req, res, 413);
    return sendErrorPage(req, res, 400);
  }
  if (err && (err.type === 'entity.too.large' || err.status === 413 || err.statusCode === 413)) {
    return sendErrorPage(req, res, 413);
  }
  console.error('[autolua-portal] request failed:', err && err.stack ? err.stack : err);
  cleanupStagedFiles(req);
  return sendErrorPage(req, res, 500);
});

const PORT = parseInt(process.env.PORT || '8000', 10) || 8000;

if (require.main === module) {
  app.listen(PORT, '0.0.0.0', () => {
    console.log(`[autolua-portal] listening on http://0.0.0.0:${PORT}`);
  });
}

module.exports = { app, MAX_UPLOAD_MB, generatePasswordHash, checkPasswordHash, sanitizeSlug, secureFilename };
