'use strict';

const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const express = require('express');
const multer = require('multer');
const {
  db, dirs, nextId, now, publicUser, hashPassword, verifyPassword,
  sha256File, sha256Text, safeStoreName, sanitizeSlug, removeFile, detachUser,
} = require('./store');
const {
  classifyEntry, inspectScriptZip, isSafeZipMember, readZipTextPreview, validateZipArchive,
} = require('./archive');
const { renderPage, requestRoot, urlFor } = require('./render');

const APK_ABIS = ['arm64-v8a', 'universal', 'x86_64', 'x86', 'armeabi-v7a'];
const SCRIPT_CATEGORIES = ['通用', '游戏', '日常', '图色', '工具'];
const app = express();
const maxUploadMb = Number.parseInt(process.env.MAX_UPLOAD_MB || '200', 10) || 200;
app.locals.maxUploadMb = maxUploadMb;
app.set('trust proxy', 1);
app.disable('x-powered-by');

const sessions = new Map();
const lastPostByIp = new Map();
const wrap = (handler) => (req, res, next) => Promise.resolve(handler(req, res, next)).catch(next);
const fail = (status) => Object.assign(new Error(`HTTP ${status}`), { status });
const byId = (collection, id) => db[collection].find((item) => item.id === Number(id));
const latestApk = () => db.apks.filter((apk) => apk.is_latest).sort((a, b) => b.id - a.id)[0] || null;
const sum = (items, key) => items.reduce((total, item) => total + (Number(item[key]) || 0), 0);
const includesKeyword = (value, keyword) => String(value || '').toLowerCase().includes(keyword.toLowerCase());
const cleanText = (value, length) => String(value || '').trim().slice(0, length);

function flash(req, category, message) {
  req.session.flashes ||= [];
  req.session.flashes.push([category, message]);
}

function setSessionCookie(req, res, sid) {
  res.cookie('autolua_session', sid, {
    httpOnly: true,
    sameSite: 'lax',
    secure: req.secure,
    path: '/',
  });
}

app.use((req, res, next) => {
  const cookies = Object.fromEntries(String(req.headers.cookie || '').split(';').map((part) => {
    const index = part.indexOf('=');
    return index < 0 ? ['', ''] : [part.slice(0, index).trim(), decodeURIComponent(part.slice(index + 1).trim())];
  }).filter(([key]) => key));
  let sid = cookies.autolua_session;
  if (!sid || !sessions.has(sid)) {
    sid = crypto.randomBytes(32).toString('base64url');
    if (sessions.size >= 5000) sessions.delete(sessions.keys().next().value);
    sessions.set(sid, {});
  }
  req.sessionId = sid;
  req.session = sessions.get(sid);
  if (!req.session._csrf_token) req.session._csrf_token = crypto.randomBytes(32).toString('base64url');
  req.csrfToken = req.session._csrf_token;
  setSessionCookie(req, res, sid);
  next();
});

function currentUser(req) {
  const user = byId('users', req.session.user_id) || null;
  if (!user) delete req.session.user_id;
  req.user = user;
  return user;
}

function clearSession(req) {
  for (const key of Object.keys(req.session)) delete req.session[key];
  req.session._csrf_token = crypto.randomBytes(32).toString('base64url');
  req.csrfToken = req.session._csrf_token;
  req.user = null;
}

const upload = multer({
  dest: dirs.uploads,
  limits: { fileSize: maxUploadMb * 1024 * 1024, files: 1 },
});
app.use(express.urlencoded({ extended: false, limit: '1mb' }));
app.use((req, res, next) => {
  if (req.is('multipart/form-data')) return upload.single('file')(req, res, next);
  next();
});
app.use((req, res, next) => {
  if (['POST', 'PUT', 'PATCH', 'DELETE'].includes(req.method) && !req.path.startsWith('/api/')) {
    const sent = String(req.body?.csrf_token || req.get('X-CSRF-Token') || '');
    const expected = String(req.session._csrf_token || '');
    const sentBuffer = Buffer.from(sent);
    const expectedBuffer = Buffer.from(expected);
    if (!expected || sentBuffer.length !== expectedBuffer.length || !crypto.timingSafeEqual(sentBuffer, expectedBuffer)) {
      flash(req, 'warn', '表单安全校验已过期，请刷新页面后重试。');
      removeFile(req.file?.path);
      return next(fail(400));
    }
  }
  next();
});

function loginRequired(req, res, next) {
  if (!currentUser(req)) {
    flash(req, 'warn', '请先登录账号后再继续操作。');
    return res.redirect(`/login?next=${encodeURIComponent(req.path)}`);
  }
  next();
}

function adminRequired(req, res, next) {
  const user = currentUser(req);
  if (!user) {
    flash(req, 'warn', '请先使用管理员账号登录。');
    return res.redirect(`/login?next=${encodeURIComponent(req.path)}`);
  }
  if (user.role !== 'admin') return next(fail(403));
  next();
}

function safeRedirectTarget(req, fallback) {
  const referrer = req.get('referer');
  if (referrer) {
    try {
      const target = new URL(referrer, requestRoot(req));
      if (target.host === req.get('host') && target.pathname.startsWith('/') && !target.pathname.startsWith('//')) {
        return `${target.pathname}${target.search}`;
      }
    } catch {}
  }
  return fallback;
}

function apkFilters(req) {
  const buildType = cleanText(req.query.build_type, 20).toLowerCase();
  const requestedSort = cleanText(req.query.sort, 20).toLowerCase();
  return {
    q: cleanText(req.query.q, 200),
    abi: cleanText(req.query.abi, 40),
    buildType: ['release', 'debug'].includes(buildType) ? buildType : '',
    sort: ['newest', 'downloads'].includes(requestedSort) ? requestedSort : 'newest',
  };
}

function queryApks(filters) {
  const rows = db.apks.filter((apk) => {
    if (filters.q && ![apk.version, apk.changelog, apk.abi].some((value) => includesKeyword(value, filters.q))) return false;
    if (filters.abi && apk.abi !== filters.abi) return false;
    if (filters.buildType && apk.build_type !== filters.buildType) return false;
    return true;
  });
  return rows.sort((a, b) => filters.sort === 'downloads'
    ? b.downloads - a.downloads || b.id - a.id
    : Number(b.is_latest) - Number(a.is_latest) || b.id - a.id);
}

function scriptFilters(req) {
  const sort = cleanText(req.query.sort, 20).toLowerCase();
  return {
    q: cleanText(req.query.q, 200),
    category: cleanText(req.query.category, 30),
    sort: ['newest', 'downloads'].includes(sort) ? sort : 'newest',
  };
}

function queryScripts(filters) {
  const rows = db.scripts.filter((script) => {
    if (filters.q && ![script.name, script.description, script.author_name].some((value) => includesKeyword(value, filters.q))) return false;
    return !filters.category || script.category === filters.category;
  });
  return rows.sort((a, b) => filters.sort === 'downloads'
    ? b.downloads - a.downloads || b.updated_at - a.updated_at || b.id - a.id
    : b.updated_at - a.updated_at || b.id - a.id);
}

function extensionFilters(req) {
  const sort = cleanText(req.query.sort, 20).toLowerCase();
  return {
    q: cleanText(req.query.q, 200),
    sort: ['newest', 'downloads', 'size'].includes(sort) ? sort : 'newest',
  };
}

function queryExtensions(filters) {
  const rows = db.extensions.filter((extension) => !filters.q
    || [extension.name, extension.slug, extension.description].some((value) => includesKeyword(value, filters.q)));
  return rows.sort((a, b) => {
    if (filters.sort === 'downloads') return b.downloads - a.downloads || b.updated_at - a.updated_at || b.id - a.id;
    if (filters.sort === 'size') return b.size_bytes - a.size_bytes || b.updated_at - a.updated_at || b.id - a.id;
    return b.updated_at - a.updated_at || b.id - a.id;
  });
}

class UploadError extends Error {
  constructor(code, message) {
    super(message);
    this.code = code;
  }
}

function moveUpload(file, directory, allowedExtensions, invalidTypeCode = 'invalid_file_type') {
  let storedName;
  try {
    storedName = safeStoreName(file.originalname, allowedExtensions);
  } catch (error) {
    removeFile(file.path);
    throw new UploadError(invalidTypeCode, error.message);
  }
  const target = path.join(directory, storedName);
  fs.renameSync(file.path, target);
  return { storedName, target };
}

async function persistApk(body, file) {
  const { storedName, target } = moveUpload(file, dirs.apks, ['.apk', '.zip']);
  if (!await validateZipArchive(target, { requireSafePaths: false, allowEmpty: true })) {
    removeFile(target);
    throw new UploadError('invalid_apk_archive', '上传的文件不是有效的 APK/ZIP 安装包，请检查后重试。');
  }
  for (const apk of db.apks) apk.is_latest = 0;
  const row = {
    id: nextId('apks'),
    version: cleanText(body.version, 32),
    abi: cleanText(body.abi || 'arm64-v8a', 24) || 'arm64-v8a',
    build_type: cleanText(body.build_type || 'release', 16) || 'release',
    filename: storedName,
    changelog: cleanText(body.changelog, 1000),
    sha256: sha256File(target),
    size_bytes: fs.statSync(target).size,
    downloads: 0,
    is_latest: 1,
    created_at: now(),
  };
  db.apks.push(row);
  return row;
}

async function persistExtension(body, file) {
  const slug = sanitizeSlug(body.slug || path.parse(file.originalname).name);
  const { storedName, target } = moveUpload(file, dirs.extensions);
  const old = db.extensions.find((extension) => extension.slug === slug);
  const row = {
    id: old?.id || nextId('extensions'),
    slug,
    name: cleanText(body.name || slug, 60) || slug,
    version: cleanText(body.version || '1.0.0', 24) || '1.0.0',
    description: cleanText(body.description, 500),
    filename: storedName,
    sha256: sha256File(target),
    size_bytes: fs.statSync(target).size,
    downloads: old?.downloads || 0,
    updated_at: now(),
  };
  if (old) {
    removeFile(path.join(dirs.extensions, old.filename));
    Object.assign(old, row);
  } else {
    db.extensions.push(row);
  }
  return old || row;
}

async function persistScript(body, file, author) {
  const { storedName, target } = moveUpload(file, dirs.scripts, ['.zip']);
  if (!await validateZipArchive(target)) {
    removeFile(target);
    throw new UploadError('invalid_zip_archive', '上传的文件不是有效的 ZIP 压缩包（或包含不安全路径），请重新打包后上传。');
  }
  const timestamp = now();
  const row = {
    id: nextId('scripts'),
    name: cleanText(body.name || path.parse(file.originalname).name, 60),
    version: cleanText(body.version || '1.0.0', 24) || '1.0.0',
    category: cleanText(body.category || '通用', 20) || '通用',
    description: cleanText(body.description, 1000),
    filename: storedName,
    sha256: sha256File(target),
    size_bytes: fs.statSync(target).size,
    downloads: 0,
    author_id: author?.id ?? null,
    author_name: author?.username || 'API',
    created_at: timestamp,
    updated_at: timestamp,
  };
  db.scripts.push(row);
  return row;
}

app.get('/', (req, res) => {
  const recentScripts = [...db.scripts].sort((a, b) => b.updated_at - a.updated_at).slice(0, 6);
  renderPage(req, res, 'index.html', {
    latest_apk: latestApk(),
    recent_scripts: recentScripts,
    stats: {
      apks: db.apks.length,
      scripts: db.scripts.length,
      extensions: db.extensions.length,
      guestbook: db.guestbook.length,
      messages: db.guestbook.length,
    },
  });
});

app.get('/releases', (req, res) => {
  const filters = apkFilters(req);
  const abiOptions = [...new Set([...APK_ABIS, ...db.apks.map((apk) => apk.abi)])];
  renderPage(req, res, 'releases.html', {
    releases: queryApks(filters),
    latest_apk: latestApk(),
    abi_options: abiOptions,
    total_count: db.apks.length,
    total_downloads: sum(db.apks, 'downloads'),
    q: filters.q,
    active_abi: filters.abi,
    active_build_type: filters.buildType,
    active_sort: filters.sort,
  });
});

app.get('/download/latest', (req, res, next) => {
  const apk = latestApk();
  if (!apk) {
    flash(req, 'warn', '暂无可下载的 APK，请管理员前往后台上传。');
    return res.redirect('/');
  }
  const filePath = path.join(dirs.apks, apk.filename);
  if (!fs.existsSync(filePath)) {
    flash(req, 'error', '安装包文件在磁盘中缺失，请联系管理员重新上传。');
    return res.redirect('/');
  }
  apk.downloads += 1;
  const ext = path.extname(apk.filename) || '.apk';
  res.download(filePath, `AutoLua_${apk.version}_${apk.abi}${ext}`, (error) => { if (error) next(error); });
});

app.get('/download/apk/:apkId', (req, res, next) => {
  const apk = byId('apks', req.params.apkId);
  const filePath = apk && path.join(dirs.apks, apk.filename);
  if (!apk || !fs.existsSync(filePath)) return next(fail(404));
  apk.downloads += 1;
  const ext = path.extname(apk.filename) || '.apk';
  res.download(filePath, `AutoLua_${apk.version}_${apk.abi}${ext}`, (error) => { if (error) next(error); });
});

app.get('/register', (req, res) => {
  if (currentUser(req)) return res.redirect('/account');
  renderPage(req, res, 'auth.html', { mode: 'register', username: '' });
});

app.post('/register', (req, res) => {
  if (currentUser(req)) return res.redirect('/account');
  const username = cleanText(req.body.username, 100);
  const password = String(req.body.password || '');
  const confirm = String(req.body.confirm_password || '');
  let error = '';
  if (!/^[a-zA-Z0-9_一-龥]{3,24}$/.test(username)) error = '用户名需为 3~24 位字母、数字、下划线或中文，请修改后重试。';
  else if (password.length < 6) error = '密码长度至少 6 位，请重新设置。';
  else if (password !== confirm) error = '两次输入的密码不一致，请核对后重试。';
  else if (db.users.some((user) => user.username === username)) error = '该用户名已被注册，请换一个用户名或直接登录。';
  if (error) {
    flash(req, 'error', error);
    return renderPage(req, res, 'auth.html', { mode: 'register', username });
  }
  const role = db.users.length === 0 ? 'admin' : 'user';
  const user = {
    id: nextId('users'), username, password_hash: hashPassword(password), role, created_at: now(),
  };
  db.users.push(user);
  req.session.user_id = user.id;
  flash(req, 'ok', `注册成功，已自动登录。${role === 'admin' ? '首个账号已自动授予管理员权限。' : ''}`);
  res.redirect(role === 'admin' ? '/admin' : '/scripts');
});

app.get('/login', (req, res) => {
  if (currentUser(req)) return res.redirect('/account');
  renderPage(req, res, 'auth.html', { mode: 'login', username: '' });
});

app.post('/login', (req, res) => {
  if (currentUser(req)) return res.redirect('/account');
  const username = cleanText(req.body.username, 100);
  const user = db.users.find((candidate) => candidate.username === username);
  if (!user || !verifyPassword(String(req.body.password || ''), user.password_hash)) {
    flash(req, 'error', '用户名或密码错误，请检查拼写后重试。');
    return renderPage(req, res, 'auth.html', { mode: 'login', username });
  }
  req.session.user_id = user.id;
  flash(req, 'ok', `已登录账号 ${user.username}。`);
  const nextUrl = String(req.query.next || '');
  res.redirect(nextUrl.startsWith('/') && !nextUrl.startsWith('//') ? nextUrl : '/');
});

app.post('/logout', loginRequired, (req, res) => {
  clearSession(req);
  flash(req, 'ok', '已安全退出登录。');
  res.redirect('/');
});

app.get('/account', loginRequired, (req, res) => {
  const user = currentUser(req);
  const adminCount = db.users.filter((candidate) => candidate.role === 'admin').length;
  renderPage(req, res, 'account.html', {
    my_scripts: db.scripts.filter((script) => script.author_id === user.id).sort((a, b) => b.updated_at - a.updated_at),
    my_messages: db.guestbook.filter((message) => message.user_id === user.id).sort((a, b) => b.id - a.id).slice(0, 20),
    can_delete_self: !(user.role === 'admin' && adminCount <= 1),
  });
});

app.post('/account/password', loginRequired, (req, res) => {
  const user = currentUser(req);
  const oldPassword = String(req.body.old_password || '');
  const newPassword = String(req.body.new_password || '');
  if (!verifyPassword(oldPassword, user.password_hash)) flash(req, 'error', '当前密码不正确，请重新输入。');
  else if (newPassword.length < 6) flash(req, 'error', '新密码长度至少 6 位。');
  else if (newPassword !== String(req.body.confirm_password || '')) flash(req, 'error', '两次输入的新密码不一致。');
  else {
    user.password_hash = hashPassword(newPassword);
    flash(req, 'ok', '密码已更新。');
  }
  res.redirect('/account');
});

app.post('/account/delete', loginRequired, (req, res) => {
  const user = currentUser(req);
  if (!verifyPassword(String(req.body.password || ''), user.password_hash)) {
    flash(req, 'error', '登录密码校验失败，无法注销账号。');
    return res.redirect('/account');
  }
  if (user.role === 'admin' && db.users.filter((candidate) => candidate.role === 'admin').length <= 1) {
    flash(req, 'warn', '系统至少需要保留 1 位管理员，请先在后台指定其他管理员后再注销。');
    return res.redirect('/account');
  }
  const owned = db.scripts.filter((script) => script.author_id === user.id);
  if (req.body.delete_scripts === '1') {
    for (const script of owned) removeFile(path.join(dirs.scripts, script.filename));
    db.scripts = db.scripts.filter((script) => script.author_id !== user.id);
  }
  db.users = db.users.filter((candidate) => candidate.id !== user.id);
  detachUser(user.id);
  clearSession(req);
  flash(req, 'ok', '账号已永久注销。');
  res.redirect('/');
});

app.get('/scripts', (req, res) => {
  const filters = scriptFilters(req);
  const inspectId = Number.parseInt(req.query.inspect, 10);
  renderPage(req, res, 'scripts.html', {
    scripts: queryScripts(filters),
    q: filters.q,
    active_category: filters.category,
    active_sort: filters.sort,
    inspect_id: Number.isFinite(inspectId) ? inspectId : null,
    total_count: db.scripts.length,
    total_downloads: sum(db.scripts, 'downloads'),
    categories: SCRIPT_CATEGORIES,
  });
});

app.post('/scripts', loginRequired, wrap(async (req, res) => {
  if (!cleanText(req.body.name, 100)) {
    removeFile(req.file?.path);
    flash(req, 'error', '请填写脚本名称。');
    return res.redirect('/scripts');
  }
  if (!req.file) {
    flash(req, 'error', '请选择要上传的 .zip 脚本包。');
    return res.redirect('/scripts');
  }
  try {
    const row = await persistScript(req.body, req.file, currentUser(req));
    flash(req, 'ok', `脚本「${row.name}」已发布。`);
  } catch (error) {
    if (!(error instanceof UploadError)) throw error;
    flash(req, 'error', error.message);
  }
  res.redirect('/scripts');
}));

app.get('/scripts/:scriptId/download', (req, res, next) => {
  const script = byId('scripts', req.params.scriptId);
  const filePath = script && path.join(dirs.scripts, script.filename);
  if (!script || !fs.existsSync(filePath)) return next(fail(404));
  script.downloads += 1;
  const stem = script.name.normalize('NFKD').replace(/[^a-zA-Z0-9._-]/g, '_').replace(/^_+|_+$/g, '') || 'script';
  res.download(filePath, `${stem}_${script.version}.zip`, (error) => { if (error) next(error); });
});

app.post('/scripts/:scriptId/update', loginRequired, wrap(async (req, res) => {
  const user = currentUser(req);
  const script = byId('scripts', req.params.scriptId);
  if (!script) return next(fail(404));
  if (user.role !== 'admin' && script.author_id !== user.id) return next(fail(403));
  let replacement = null;
  if (req.file) {
    try {
      replacement = moveUpload(req.file, dirs.scripts, ['.zip']);
      if (!await validateZipArchive(replacement.target)) {
        removeFile(replacement.target);
        flash(req, 'error', '替换的压缩包无效，保留原版本未改动。');
        return res.redirect(safeRedirectTarget(req, '/scripts'));
      }
    } catch (error) {
      if (!(error instanceof UploadError)) throw error;
      flash(req, 'error', error.message);
      return res.redirect(safeRedirectTarget(req, '/scripts'));
    }
  }
  if (replacement) {
    removeFile(path.join(dirs.scripts, script.filename));
    script.filename = replacement.storedName;
    script.sha256 = sha256File(replacement.target);
    script.size_bytes = fs.statSync(replacement.target).size;
  }
  script.name = cleanText(req.body.name, 60) || script.name;
  script.version = cleanText(req.body.version, 24) || script.version;
  script.category = cleanText(req.body.category, 20) || script.category;
  script.description = cleanText(req.body.description, 1000);
  script.updated_at = now();
  flash(req, 'ok', `脚本「${script.name}」已更新。`);
  res.redirect(safeRedirectTarget(req, '/scripts'));
}));

app.post('/scripts/:scriptId/delete', loginRequired, (req, res, next) => {
  const user = currentUser(req);
  const script = byId('scripts', req.params.scriptId);
  if (!script) return next(fail(404));
  if (user.role !== 'admin' && script.author_id !== user.id) return next(fail(403));
  removeFile(path.join(dirs.scripts, script.filename));
  db.scripts = db.scripts.filter((candidate) => candidate.id !== script.id);
  flash(req, 'ok', `已删除脚本「${script.name}」。`);
  res.redirect(safeRedirectTarget(req, '/scripts'));
});

app.get('/extensions', (req, res) => {
  const filters = extensionFilters(req);
  renderPage(req, res, 'extensions.html', {
    extensions: queryExtensions(filters),
    q: filters.q,
    active_sort: filters.sort,
    total_count: db.extensions.length,
    total_downloads: sum(db.extensions, 'downloads'),
  });
});

app.get(['/extensions/:slug/download', '/api/v1/extensions/:slug/download'], (req, res, next) => {
  const extension = db.extensions.find((candidate) => candidate.slug === req.params.slug);
  const filePath = extension && path.join(dirs.extensions, extension.filename);
  if (!extension || !fs.existsSync(filePath)) return next(fail(404));
  extension.downloads += 1;
  res.set('X-Checksum-SHA256', extension.sha256);
  res.download(filePath, extension.filename, (error) => { if (error) next(error); });
});

app.get('/guestbook', (req, res) => {
  renderPage(req, res, 'guestbook.html', {
    messages: [...db.guestbook].sort((a, b) => b.id - a.id).slice(0, 100),
  });
});

app.post('/guestbook', (req, res) => {
  const ip = String(req.ip || '').split(',')[0].trim();
  const timestamp = Date.now() / 1000;
  if (lastPostByIp.size > 512) {
    for (const [key, value] of lastPostByIp) if (value < timestamp - 3600) lastPostByIp.delete(key);
  }
  if (timestamp - (lastPostByIp.get(ip) || 0) < 10) {
    flash(req, 'warn', '发言太频繁，请等待 10 秒后再提交。');
    return res.redirect('/guestbook');
  }
  const user = currentUser(req);
  const message = cleanText(req.body.message, 2000);
  if (!message) flash(req, 'error', '请输入留言内容后再提交。');
  else if (message.length > 1000) flash(req, 'error', '留言内容请控制在 1000 字以内。');
  else {
    lastPostByIp.set(ip, timestamp);
    db.guestbook.push({
      id: nextId('guestbook'),
      nickname: cleanText(req.body.nickname, 32) || user?.username || '匿名用户',
      contact: cleanText(req.body.contact, 80),
      message,
      ip_hash: sha256Text(ip).slice(0, 12),
      user_id: user?.id ?? null,
      created_at: Math.floor(timestamp),
    });
    flash(req, 'ok', '留言已发布。');
  }
  res.redirect('/guestbook');
});

app.post('/guestbook/:msgId/delete', loginRequired, (req, res, next) => {
  const user = currentUser(req);
  const message = byId('guestbook', req.params.msgId);
  if (!message) return next(fail(404));
  if (user.role !== 'admin' && message.user_id !== user.id) return next(fail(403));
  db.guestbook = db.guestbook.filter((candidate) => candidate.id !== message.id);
  flash(req, 'ok', '已删除留言。');
  res.redirect(safeRedirectTarget(req, '/guestbook'));
});

app.get('/admin', adminRequired, (req, res) => {
  const requestedTab = cleanText(req.query.tab, 20).toLowerCase();
  const activeTab = ['apks', 'extensions', 'scripts', 'guestbook', 'tokens', 'users'].includes(requestedTab) ? requestedTab : 'apks';
  const newTokenOnce = req.session.new_token_once || null;
  delete req.session.new_token_once;
  renderPage(req, res, 'admin.html', {
    active_tab: activeTab,
    new_token_once: newTokenOnce,
    apks: [...db.apks].sort((a, b) => b.id - a.id),
    extensions: [...db.extensions].sort((a, b) => b.updated_at - a.updated_at),
    scripts: [...db.scripts].sort((a, b) => b.updated_at - a.updated_at),
    messages: [...db.guestbook].sort((a, b) => b.id - a.id).slice(0, 50),
    tokens: [...db.tokens].sort((a, b) => b.id - a.id).map(({ id, label, token_prefix, created_at }) => ({ id, label, token_prefix, created_at })),
    users: db.users.map(publicUser),
  });
});

app.post('/admin/upload/apk', adminRequired, wrap(async (req, res) => {
  if (!cleanText(req.body.version, 100) || !req.file) {
    removeFile(req.file?.path);
    flash(req, 'error', '请填写版本号并选择 APK 安装包文件。');
    return res.redirect('/admin?tab=apks');
  }
  try {
    const row = await persistApk(req.body, req.file);
    flash(req, 'ok', `APK v${row.version}（${row.abi}）已上传并设为最新版本。`);
  } catch (error) {
    if (!(error instanceof UploadError)) throw error;
    flash(req, 'error', error.message);
  }
  res.redirect('/admin?tab=apks');
}));

app.post('/admin/apk/:apkId/set-latest', adminRequired, (req, res, next) => {
  const apk = byId('apks', req.params.apkId);
  if (!apk) return next(fail(404));
  for (const candidate of db.apks) candidate.is_latest = candidate.id === apk.id ? 1 : 0;
  flash(req, 'ok', `已将 v${apk.version} 设为默认下载的最新版本。`);
  res.redirect('/admin?tab=apks');
});

function deleteApk(apkId) {
  const apk = byId('apks', apkId);
  if (!apk) return null;
  removeFile(path.join(dirs.apks, apk.filename));
  db.apks = db.apks.filter((candidate) => candidate.id !== apk.id);
  if (apk.is_latest && db.apks.length) {
    const previous = [...db.apks].sort((a, b) => b.id - a.id)[0];
    previous.is_latest = 1;
  }
  return apk;
}

app.post('/admin/apk/:apkId/delete', adminRequired, (req, res) => {
  const apk = deleteApk(req.params.apkId);
  if (apk) flash(req, 'ok', `已删除 APK v${apk.version}。`);
  res.redirect('/admin?tab=apks');
});

app.post('/admin/upload/extension', adminRequired, wrap(async (req, res) => {
  if (!req.file) {
    flash(req, 'error', '请选择要上传的扩展文件。');
    return res.redirect('/admin?tab=extensions');
  }
  const row = await persistExtension(req.body, req.file);
  flash(req, 'ok', `扩展「${row.name}」已保存为 v${row.version}（slug：${row.slug}）。`);
  res.redirect('/admin?tab=extensions');
}));

function deleteExtension(slug) {
  const extension = db.extensions.find((candidate) => candidate.slug === slug || candidate.id === Number(slug));
  if (!extension) return null;
  removeFile(path.join(dirs.extensions, extension.filename));
  db.extensions = db.extensions.filter((candidate) => candidate.id !== extension.id);
  return extension;
}

app.post('/admin/extension/:extId/delete', adminRequired, (req, res) => {
  const extension = db.extensions.find((candidate) => candidate.id === Number(req.params.extId));
  if (extension) {
    deleteExtension(extension.slug);
    flash(req, 'ok', `已删除扩展「${extension.name}」。`);
  }
  res.redirect('/admin?tab=extensions');
});

app.post('/admin/tokens/create', adminRequired, (req, res) => {
  const label = cleanText(req.body.label, 40) || '上传令牌';
  const raw = `mc_${crypto.randomBytes(24).toString('base64url')}`;
  db.tokens.push({
    id: nextId('tokens'), label, token_hash: sha256Text(raw), token_prefix: `${raw.slice(0, 8)}…`, created_at: now(),
  });
  req.session.new_token_once = { label, raw };
  flash(req, 'ok', '新令牌已生成，请在下方高亮区域立即复制保存（刷新页面后不再展示明文）。');
  res.redirect('/admin?tab=tokens');
});

app.post('/admin/tokens/:tokenId/delete', adminRequired, (req, res) => {
  db.tokens = db.tokens.filter((token) => token.id !== Number(req.params.tokenId));
  flash(req, 'ok', '已吊销该上传令牌。');
  res.redirect('/admin?tab=tokens');
});

app.post('/admin/users/:userId/role', adminRequired, (req, res, next) => {
  const me = currentUser(req);
  if (Number(req.params.userId) === me.id) {
    flash(req, 'warn', '不能修改当前登录管理员自身的角色。');
    return res.redirect('/admin?tab=users');
  }
  const target = byId('users', req.params.userId);
  if (!target) return next(fail(404));
  target.role = target.role === 'admin' ? 'user' : 'admin';
  flash(req, 'ok', `已将用户「${target.username}」角色调整为 ${target.role}。`);
  res.redirect('/admin?tab=users');
});

app.post('/admin/users/:userId/delete', adminRequired, (req, res) => {
  const me = currentUser(req);
  if (Number(req.params.userId) === me.id) {
    flash(req, 'warn', '如需注销当前账号，请前往「账号设置」页面操作。');
    return res.redirect('/admin?tab=users');
  }
  const target = byId('users', req.params.userId);
  if (target) {
    db.users = db.users.filter((user) => user.id !== target.id);
    detachUser(target.id);
    flash(req, 'ok', `已删除用户「${target.username}」。`);
  }
  res.redirect('/admin?tab=users');
});

function apiApk(req, apk) {
  return {
    id: apk.id,
    version: apk.version,
    abi: apk.abi,
    buildType: apk.build_type,
    filename: apk.filename,
    changelog: apk.changelog,
    sha256: apk.sha256,
    sizeBytes: apk.size_bytes,
    downloads: apk.downloads,
    isLatest: Boolean(apk.is_latest),
    downloadUrl: urlFor(req, 'download_apk', { apk_id: apk.id, _external: true }),
    createdAt: apk.created_at,
  };
}

app.get('/api/v1/latest-apk', (req, res) => {
  const abi = cleanText(req.query.abi, 40);
  const apk = abi
    ? db.apks.filter((candidate) => candidate.abi === abi).sort((a, b) => Number(b.is_latest) - Number(a.is_latest) || b.id - a.id)[0]
    : latestApk();
  if (!apk) return res.status(404).json({ error: 'no_apk' });
  const result = apiApk(req, apk);
  delete result.filename;
  delete result.isLatest;
  res.json(result);
});

app.get('/api/v1/apks', (req, res) => {
  const filters = apkFilters(req);
  const rows = queryApks(filters);
  res.json({
    total: rows.length,
    totalAll: db.apks.length,
    totalDownloads: sum(db.apks, 'downloads'),
    latestId: latestApk()?.id ?? null,
    apks: rows.map((apk) => apiApk(req, apk)),
  });
});

function apiScript(req, script) {
  return {
    id: script.id,
    name: script.name,
    version: script.version,
    category: script.category,
    description: script.description,
    author: script.author_name,
    sha256: script.sha256,
    sizeBytes: script.size_bytes,
    downloads: script.downloads,
    downloadUrl: urlFor(req, 'download_script', { script_id: script.id, _external: true }),
    inspectUrl: urlFor(req, 'api_script_inspect', { script_id: script.id, _external: true }),
    updatedAt: script.updated_at,
  };
}

app.get('/api/v1/scripts', (req, res) => {
  const rows = queryScripts(scriptFilters(req));
  res.json({ total: rows.length, scripts: rows.map((script) => apiScript(req, script)) });
});

app.get('/api/v1/scripts/:scriptId/inspect', wrap(async (req, res) => {
  const script = byId('scripts', req.params.scriptId);
  if (!script) return res.status(404).json({ error: 'not_found', message: '脚本不存在或已被删除。' });
  const filePath = path.join(dirs.scripts, script.filename);
  if (!fs.existsSync(filePath)) return res.status(404).json({ error: 'file_missing', message: '磁盘中的脚本压缩包已缺失，请联系作者或管理员重新上传。' });
  try {
    const archive = await inspectScriptZip(filePath);
    res.json({ script: apiScript(req, script), archive });
  } catch {
    res.status(422).json({ error: 'corrupted_archive', message: '该脚本压缩包已损坏，无法解析目录结构。' });
  }
}));

app.get('/api/v1/scripts/:scriptId/file', wrap(async (req, res) => {
  const memberPath = cleanText(req.query.path, 1000);
  if (!isSafeZipMember(memberPath)) return res.status(400).json({ error: 'invalid_path', message: '无效的文件路径。' });
  const script = byId('scripts', req.params.scriptId);
  if (!script) return res.status(404).json({ error: 'not_found', message: '脚本不存在或已被删除。' });
  const filePath = path.join(dirs.scripts, script.filename);
  if (!fs.existsSync(filePath)) return res.status(404).json({ error: 'file_missing', message: '磁盘中的脚本压缩包已缺失。' });
  const { kind, previewable } = classifyEntry(memberPath);
  if (!previewable) {
    return res.json({ path: memberPath, kind, isBinary: true, reason: 'unsupported_type', content: '', truncated: false });
  }
  try {
    const preview = await readZipTextPreview(filePath, memberPath);
    if (!preview) return res.status(404).json({ error: 'member_not_found', message: '压缩包中不存在该文件。' });
    res.json({ ...preview, kind });
  } catch {
    res.status(422).json({ error: 'corrupted_archive', message: '压缩包已损坏，无法读取文件内容。' });
  }
}));

function apiExtension(req, extension, includeMeta = true) {
  const result = {
    slug: extension.slug,
    name: extension.name,
    version: extension.version,
    description: extension.description,
    filename: extension.filename,
    sha256: extension.sha256,
    sizeBytes: extension.size_bytes,
    downloads: extension.downloads,
    downloadUrl: urlFor(req, 'download_extension', { slug: extension.slug, _external: true }),
    updatedAt: extension.updated_at,
  };
  if (includeMeta) result.metaUrl = urlFor(req, 'api_extension_detail', { slug: extension.slug, _external: true });
  return result;
}

app.get('/api/v1/extensions', (req, res) => {
  const rows = queryExtensions(extensionFilters(req));
  res.json({
    total: rows.length,
    totalAll: db.extensions.length,
    totalDownloads: sum(db.extensions, 'downloads'),
    extensions: rows.map((extension) => apiExtension(req, extension)),
  });
});

app.get('/api/v1/extensions/:slug', (req, res) => {
  const extension = db.extensions.find((candidate) => candidate.slug === req.params.slug);
  if (!extension) return res.status(404).json({ error: 'not_found', message: '扩展资源不存在。' });
  res.json(apiExtension(req, extension, false));
});

app.get('/api/v1/search', (req, res) => {
  const query = cleanText(req.query.q, 200).slice(0, 80);
  const parsedLimit = Number.parseInt(req.query.limit, 10) || 5;
  const limit = Math.max(1, Math.min(parsedLimit, 10));
  if (!query) return res.json({ query: '', total: 0, apks: [], scripts: [], extensions: [] });
  const apks = db.apks.filter((apk) => [apk.version, apk.changelog, apk.abi].some((value) => includesKeyword(value, query)))
    .sort((a, b) => Number(b.is_latest) - Number(a.is_latest) || b.id - a.id).slice(0, limit)
    .map((apk) => ({
      id: apk.id, version: apk.version, abi: apk.abi, buildType: apk.build_type, changelog: apk.changelog,
      sizeBytes: apk.size_bytes, downloads: apk.downloads, isLatest: Boolean(apk.is_latest), createdAt: apk.created_at,
      pageUrl: urlFor(req, 'releases', { q: apk.version }),
      downloadUrl: urlFor(req, 'download_apk', { apk_id: apk.id }),
    }));
  const scripts = db.scripts.filter((script) => [script.name, script.description, script.author_name, script.category].some((value) => includesKeyword(value, query)))
    .sort((a, b) => b.downloads - a.downloads || b.updated_at - a.updated_at || b.id - a.id).slice(0, limit)
    .map((script) => ({
      id: script.id, name: script.name, version: script.version, category: script.category, description: script.description,
      author: script.author_name, sizeBytes: script.size_bytes, downloads: script.downloads, updatedAt: script.updated_at,
      pageUrl: urlFor(req, 'scripts', { inspect: script.id }),
      downloadUrl: urlFor(req, 'download_script', { script_id: script.id }),
    }));
  const extensions = db.extensions.filter((extension) => [extension.name, extension.slug, extension.description].some((value) => includesKeyword(value, query)))
    .sort((a, b) => b.updated_at - a.updated_at || b.id - a.id).slice(0, limit)
    .map((extension) => ({
      slug: extension.slug, name: extension.name, version: extension.version, description: extension.description,
      sizeBytes: extension.size_bytes, downloads: extension.downloads, updatedAt: extension.updated_at,
      pageUrl: urlFor(req, 'extensions', { q: extension.slug }),
      downloadUrl: urlFor(req, 'download_extension', { slug: extension.slug }),
    }));
  res.json({ query, total: apks.length + scripts.length + extensions.length, apks, scripts, extensions });
});

function apiAdminAuthorized(req) {
  const user = currentUser(req);
  if (user?.role === 'admin') return true;
  const authorization = req.get('Authorization') || '';
  const token = authorization.toLowerCase().startsWith('bearer ')
    ? authorization.slice(7).trim()
    : (req.get('X-API-Token') || '').trim();
  return Boolean(token && db.tokens.some((candidate) => candidate.token_hash === sha256Text(token)));
}

app.post('/api/v1/admin/upload', wrap(async (req, res) => {
  if (!apiAdminAuthorized(req)) {
    removeFile(req.file?.path);
    return res.status(401).json({ error: 'unauthorized' });
  }
  if (!req.file) return res.status(400).json({ error: 'missing_file' });
  const kind = cleanText(req.body.kind, 20).toLowerCase();
  try {
    if (kind === 'apk') {
      if (!cleanText(req.body.version, 100)) {
        removeFile(req.file.path);
        return res.status(400).json({ error: 'missing_version' });
      }
      const row = await persistApk(req.body, req.file);
      return res.json({ ok: true, kind, id: row.id, version: row.version, sha256: row.sha256, downloadUrl: apiApk(req, row).downloadUrl });
    }
    if (kind === 'extension') {
      const row = await persistExtension(req.body, req.file);
      return res.json({ ok: true, kind, slug: row.slug, version: row.version, sha256: row.sha256, downloadUrl: apiExtension(req, row).downloadUrl });
    }
    if (kind === 'script') {
      const row = await persistScript(req.body, req.file, { username: 'API' });
      return res.json({ ok: true, kind, id: row.id, sha256: row.sha256, downloadUrl: apiScript(req, row).downloadUrl });
    }
    removeFile(req.file.path);
    res.status(400).json({ error: 'invalid_kind', allowed: ['apk', 'extension', 'script'] });
  } catch (error) {
    if (!(error instanceof UploadError)) throw error;
    res.status(400).json({ error: error.code, detail: error.message });
  }
}));

app.delete('/api/v1/admin/apks/:apkId', (req, res) => {
  if (!apiAdminAuthorized(req)) return res.status(401).json({ error: 'unauthorized' });
  const apk = deleteApk(req.params.apkId);
  if (!apk) return res.status(404).json({ error: 'not_found' });
  res.json({ ok: true, deleted: apk.id });
});

app.delete('/api/v1/admin/extensions/:slug', (req, res) => {
  if (!apiAdminAuthorized(req)) return res.status(401).json({ error: 'unauthorized' });
  const extension = deleteExtension(req.params.slug);
  if (!extension) return res.status(404).json({ error: 'not_found' });
  res.json({ ok: true, deleted: extension.slug });
});

app.delete('/api/v1/admin/scripts/:scriptId', (req, res) => {
  if (!apiAdminAuthorized(req)) return res.status(401).json({ error: 'unauthorized' });
  const script = byId('scripts', req.params.scriptId);
  if (!script) return res.status(404).json({ error: 'not_found' });
  removeFile(path.join(dirs.scripts, script.filename));
  db.scripts = db.scripts.filter((candidate) => candidate.id !== script.id);
  res.json({ ok: true, deleted: script.id });
});

app.use((req, res) => {
  renderPage(req, res, 'error.html', {
    code: 404, title: '页面不存在', detail: '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。',
  }, 404);
});

app.use((error, req, res, next) => {
  if (res.headersSent) return next(error);
  let status = error.status || (error instanceof multer.MulterError && error.code === 'LIMIT_FILE_SIZE' ? 413 : 500);
  if (![400, 403, 404, 413, 500].includes(status)) status = 500;
  if (status === 500) console.error(error);
  const pages = {
    400: ['请求无效', '提交的参数或安全令牌校验未通过，请返回上一页刷新后重试。'],
    403: ['无权访问', '当前账号没有执行该操作的权限，请切换管理员账号或返回首页。'],
    404: ['页面不存在', '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。'],
    413: ['文件超出大小限制', `单个上传文件不能超过 ${maxUploadMb} MB，请压缩后重新上传。`],
    500: ['服务器内部错误', '处理请求时发生意外错误，请稍后重试或查看服务日志。'],
  };
  const [title, detail] = pages[status];
  renderPage(req, res, 'error.html', { code: status, title, detail }, status);
});

const port = Number(process.env.PORT || 8000);
const server = app.listen(port, '0.0.0.0', () => {
  console.log(`AutoLua portal listening on 0.0.0.0:${port}`);
});
server.on('error', (error) => {
  console.error(error);
  process.exitCode = 1;
});
