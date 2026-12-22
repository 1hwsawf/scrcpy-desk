'use strict';

const crypto = require('crypto');
const fs = require('fs');
const path = require('path');

const express = require('express');
const session = require('express-session');
const multer = require('multer');

const store = require('./store');
const views = require('./views');

const { db, nextId } = store;

const PORT = Number(process.env.PORT || 8000);
const MAX_UPLOAD_MB = Number(process.env.MAX_UPLOAD_MB || 200);

const app = express();
app.disable('x-powered-by');
app.set('trust proxy', true);

app.use(express.urlencoded({ extended: false }));
app.use(
  session({
    name: 'mc_sid',
    secret: process.env.SECRET_KEY || crypto.randomBytes(32).toString('hex'),
    resave: false,
    saveUninitialized: false,
    cookie: { httpOnly: true, sameSite: 'lax', maxAge: 14 * 24 * 3600 * 1000 },
  })
);

const upload = multer({
  dest: store.UPLOAD_TMP_DIR,
  limits: { fileSize: MAX_UPLOAD_MB * 1024 * 1024, files: 1 },
});

// ---------------- helpers ----------------

function currentUser(req) {
  const id = req.session.userId;
  if (!id) return null;
  return db.users.find((u) => u.id === id) || null;
}

function flash(req, cat, message) {
  if (!Array.isArray(req.session.flash)) req.session.flash = [];
  req.session.flash.push({ cat, message });
}

function takeFlashes(req) {
  const list = req.session.flash;
  if (!Array.isArray(list) || list.length === 0) return [];
  req.session.flash = [];
  return list;
}

function send(req, res, view, data, status) {
  res.status(status || 200).type('html').send(
    views.render(view, Object.assign({ me: currentUser(req), flashes: takeFlashes(req) }, data))
  );
}

function loginRequired(req, res, next) {
  if (!currentUser(req)) {
    flash(req, 'warn', '请先登录后再操作。');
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
  if (user.role !== 'admin') {
    return send(req, res, 'error', { status: 403, message: '该操作仅限管理员。' }, 403);
  }
  next();
}

function urlRoot(req) {
  const proto = (req.headers['x-forwarded-proto'] || req.protocol || 'http').split(',')[0].trim();
  const host = req.headers['x-forwarded-host'] || req.get('host') || 'localhost';
  return `${proto}://${host}/`;
}

function absoluteUrl(req, target) {
  return `${urlRoot(req)}${target.replace(/^\//, '')}`;
}

function safeName(text) {
  const cleaned = String(text || '')
    .replace(/[^A-Za-z0-9._-]/g, '')
    .replace(/^\.+/, '');
  return cleaned || 'file';
}

function storedNameFor(originalName, allowedExts) {
  const ext = path.extname(String(originalName || '')).toLowerCase();
  if (allowedExts && !allowedExts.includes(ext)) {
    const err = new Error(`不支持的文件类型：${ext || '无后缀'}，仅允许 ${allowedExts.join(', ')}`);
    err.userFacing = true;
    throw err;
  }
  const stem = path.basename(String(originalName || ''), ext).replace(/[^A-Za-z0-9_-]/g, '').slice(0, 40) || 'file';
  return `${stem}_${Date.now()}_${crypto.randomBytes(4).toString('hex')}${ext}`;
}

function persistUpload(file, dir, allowedExts) {
  const name = storedNameFor(file.originalname, allowedExts);
  const dest = path.join(dir, name);
  fs.renameSync(file.path, dest);
  return {
    filename: name,
    size: fs.statSync(dest).size,
    sha256: store.sha256OfFile(dest),
  };
}

function discardUpload(file) {
  if (file && file.path) fs.rm(file.path, { force: true }, () => {});
}

function sendStored(res, dir, filename, downloadName, extraHeaders) {
  const filePath = path.join(dir, filename);
  if (!fs.existsSync(filePath)) {
    return false;
  }
  if (extraHeaders) {
    for (const [key, value] of Object.entries(extraHeaders)) res.setHeader(key, value);
  }
  res.download(filePath, downloadName);
  return true;
}

function userView(u) {
  return u ? { id: u.id, username: u.username, role: u.role } : null;
}

function hasValidApiToken(req) {
  let token = '';
  const auth = String(req.headers.authorization || '');
  if (auth.toLowerCase().startsWith('bearer ')) token = auth.slice(7).trim();
  if (!token) token = String(req.headers['x-api-token'] || '').trim();
  if (!token) return false;
  const hash = store.sha256OfText(token);
  return db.tokens.some((t) => t.tokenHash === hash);
}

// ---------------- 前台页面 ----------------

app.get('/', (req, res) => {
  const latestApk = db.apks.filter((a) => a.isLatest).sort((a, b) => b.id - a.id)[0] || null;
  const recentScripts = [...db.scripts].sort((a, b) => b.updatedAt - a.updatedAt).slice(0, 6);
  const stats = {
    apks: db.apks.length,
    scripts: db.scripts.length,
    extensions: db.extensions.length,
    messages: db.guestbook.length,
    guestbook: db.guestbook.length,
  };
  send(req, res, 'index', { latestApk, recentScripts, stats, urlRoot: urlRoot(req) });
});

app.get('/download/latest', (req, res) => {
  const apk = db.apks.filter((a) => a.isLatest).sort((a, b) => b.id - a.id)[0];
  if (!apk) {
    flash(req, 'warn', '暂无可下载的 APK，请管理员在后台上传。');
    return res.redirect('/');
  }
  apk.downloads += 1;
  const name = `AutoLua_${apk.version}_${apk.abi}.apk`;
  if (!sendStored(res, store.APK_DIR, apk.filename, name)) {
    return send(req, res, 'error', { status: 404, message: 'APK 文件已失效，请重新上传。' }, 404);
  }
});

app.get('/download/apk/:id', (req, res) => {
  const apk = db.apks.find((a) => a.id === Number(req.params.id));
  if (!apk) return send(req, res, 'error', { status: 404, message: '未找到该 APK 记录。' }, 404);
  apk.downloads += 1;
  const name = `AutoLua_${apk.version}_${apk.abi}.apk`;
  if (!sendStored(res, store.APK_DIR, apk.filename, name)) {
    return send(req, res, 'error', { status: 404, message: 'APK 文件已失效，请重新上传。' }, 404);
  }
});

// ---------------- 账户系统 ----------------

app.get('/register', (req, res) => send(req, res, 'auth', { mode: 'register' }));

app.post('/register', (req, res) => {
  const username = String(req.body.username || '').trim();
  const password = String(req.body.password || '');

  if (!/^[a-zA-Z0-9_\u4e00-\u9fa5]{3,24}$/.test(username)) {
    flash(req, 'error', '用户名需为 3~24 位字母、数字、下划线或中文。');
    return send(req, res, 'auth', { mode: 'register' });
  }
  if (password.length < 6) {
    flash(req, 'error', '密码长度至少 6 位。');
    return send(req, res, 'auth', { mode: 'register' });
  }
  if (db.users.some((u) => u.username === username)) {
    flash(req, 'error', '该用户名已被注册。');
    return send(req, res, 'auth', { mode: 'register' });
  }

  const role = db.users.length === 0 ? 'admin' : 'user';
  const user = {
    id: nextId('users'),
    username,
    passwordHash: store.hashPassword(password),
    role,
    createdAt: Math.floor(Date.now() / 1000),
  };
  db.users.push(user);
  req.session.userId = user.id;
  flash(req, 'ok', `注册成功，已自动登录。${role === 'admin' ? '（首个账号已自动授予管理员权限）' : ''}`);
  res.redirect(role === 'admin' ? '/admin' : '/scripts');
});

app.get('/login', (req, res) => send(req, res, 'auth', { mode: 'login' }));

app.post('/login', (req, res) => {
  const username = String(req.body.username || '').trim();
  const password = String(req.body.password || '');
  const user = db.users.find((u) => u.username === username);
  if (!user || !store.verifyPassword(password, user.passwordHash)) {
    flash(req, 'error', '用户名或密码错误。');
    return send(req, res, 'auth', { mode: 'login' }, 200);
  }
  req.session.userId = user.id;
  flash(req, 'ok', `欢迎回来，${user.username}。`);
  const next = String(req.query.next || '');
  if (next.startsWith('/') && !next.startsWith('//')) return res.redirect(next);
  res.redirect('/');
});

app.post('/logout', (req, res) => {
  req.session.destroy(() => {});
  res.clearCookie('mc_sid');
  res.redirect('/');
});

// ---------------- 脚本 ZIP 广场 ----------------

app.get('/scripts', (req, res) => {
  const q = String(req.query.q || '').trim();
  let rows = [...db.scripts].sort((a, b) => b.updatedAt - a.updatedAt);
  if (q) {
    const needle = q.toLowerCase();
    rows = rows.filter((s) =>
      [s.name, s.description, s.category].some((f) => String(f).toLowerCase().includes(needle))
    );
  }
  send(req, res, 'scripts', { scripts: rows, q });
});

app.post('/scripts', loginRequired, upload.single('file'), (req, res) => {
  const user = currentUser(req);
  const name = String(req.body.name || '').trim();
  const version = String(req.body.version || '1.0.0').trim() || '1.0.0';
  const category = String(req.body.category || '通用').trim() || '通用';
  const description = String(req.body.description || '').trim();

  if (!name) {
    discardUpload(req.file);
    flash(req, 'error', '请输入脚本名称。');
    return res.redirect('/scripts');
  }
  if (!req.file) {
    flash(req, 'error', '请选择要上传的 .zip 脚本包。');
    return res.redirect('/scripts');
  }

  let stored;
  try {
    stored = persistUpload(req.file, store.SCRIPT_DIR, ['.zip']);
  } catch (err) {
    discardUpload(req.file);
    flash(req, 'error', err.message);
    return res.redirect('/scripts');
  }

  const now = Math.floor(Date.now() / 1000);
  db.scripts.push({
    id: nextId('scripts'),
    name: name.slice(0, 60),
    version: version.slice(0, 24),
    category: category.slice(0, 20),
    description: description.slice(0, 1000),
    filename: stored.filename,
    sha256: stored.sha256,
    sizeBytes: stored.size,
    downloads: 0,
    authorId: user.id,
    authorName: user.username,
    createdAt: now,
    updatedAt: now,
  });
  flash(req, 'ok', `脚本「${name}」已发布。`);
  res.redirect('/scripts');
});

app.get('/scripts/:id/download', (req, res) => {
  const row = db.scripts.find((s) => s.id === Number(req.params.id));
  if (!row) return send(req, res, 'error', { status: 404, message: '未找到该脚本。' }, 404);
  row.downloads += 1;
  const downloadName = `${safeName(row.name)}_${row.version}.zip`;
  if (!sendStored(res, store.SCRIPT_DIR, row.filename, downloadName)) {
    return send(req, res, 'error', { status: 404, message: '脚本文件已失效。' }, 404);
  }
});

app.post('/scripts/:id/delete', loginRequired, (req, res) => {
  const user = currentUser(req);
  const index = db.scripts.findIndex((s) => s.id === Number(req.params.id));
  if (index === -1) return send(req, res, 'error', { status: 404, message: '未找到该脚本。' }, 404);
  const row = db.scripts[index];
  if (user.role !== 'admin' && row.authorId !== user.id) {
    return send(req, res, 'error', { status: 403, message: '无权删除该脚本。' }, 403);
  }
  fs.rm(path.join(store.SCRIPT_DIR, row.filename), { force: true }, () => {});
  db.scripts.splice(index, 1);
  flash(req, 'ok', '已删除脚本。');
  res.redirect('/scripts');
});

// ---------------- 扩展文件中心 ----------------

app.get('/extensions', (req, res) => {
  const extensions = [...db.extensions].sort((a, b) => b.updatedAt - a.updatedAt);
  send(req, res, 'extensions', { extensions });
});

app.get('/extensions/:slug/download', (req, res) => {
  const row = db.extensions.find((e) => e.slug === req.params.slug);
  if (!row) return send(req, res, 'error', { status: 404, message: '未找到该扩展文件。' }, 404);
  row.downloads += 1;
  if (!sendStored(res, store.EXT_DIR, row.filename, row.filename, { 'X-Checksum-SHA256': row.sha256 })) {
    return send(req, res, 'error', { status: 404, message: '扩展文件已失效。' }, 404);
  }
});

// ---------------- 匿名留言板 ----------------

const lastPostByIp = new Map();

app.get('/guestbook', (req, res) => {
  const messages = [...db.guestbook].sort((a, b) => b.id - a.id).slice(0, 100);
  send(req, res, 'guestbook', { messages });
});

app.post('/guestbook', (req, res) => {
  const ip = String(req.headers['x-forwarded-for'] || req.ip || '').split(',')[0].trim();
  const nowMs = Date.now();
  if (nowMs - (lastPostByIp.get(ip) || 0) < 10000) {
    flash(req, 'warn', '发言太频繁，请 10 秒后再试。');
    return res.redirect('/guestbook');
  }

  const nickname = String(req.body.nickname || '').trim() || '匿名用户';
  const contact = String(req.body.contact || '').trim();
  const message = String(req.body.message || '').trim();

  if (!message) {
    flash(req, 'error', '留言内容不能为空。');
    return res.redirect('/guestbook');
  }
  if (message.length > 1000) {
    flash(req, 'error', '留言请控制在 1000 字以内。');
    return res.redirect('/guestbook');
  }

  lastPostByIp.set(ip, nowMs);
  db.guestbook.push({
    id: nextId('guestbook'),
    nickname: nickname.slice(0, 32),
    contact: contact.slice(0, 80),
    message,
    ipHash: store.sha256OfText(ip).slice(0, 12),
    createdAt: Math.floor(nowMs / 1000),
  });
  flash(req, 'ok', '留言已提交。');
  res.redirect('/guestbook');
});

app.post('/guestbook/:id/delete', adminRequired, (req, res) => {
  const index = db.guestbook.findIndex((m) => m.id === Number(req.params.id));
  if (index !== -1) db.guestbook.splice(index, 1);
  flash(req, 'ok', '已删除留言。');
  res.redirect('/guestbook');
});

// ---------------- 后台管理中心 ----------------

app.get('/admin', adminRequired, (req, res) => {
  send(req, res, 'admin', {
    apks: [...db.apks].sort((a, b) => b.id - a.id),
    extensions: [...db.extensions].sort((a, b) => b.updatedAt - a.updatedAt),
    scripts: [...db.scripts].sort((a, b) => b.updatedAt - a.updatedAt),
    messages: [...db.guestbook].sort((a, b) => b.id - a.id).slice(0, 50),
    tokens: [...db.tokens].sort((a, b) => b.id - a.id),
  });
});

app.post('/admin/upload/apk', adminRequired, upload.single('file'), (req, res) => {
  const version = String(req.body.version || '').trim();
  const abi = String(req.body.abi || 'arm64-v8a').trim() || 'arm64-v8a';
  const buildType = String(req.body.build_type || 'release').trim() || 'release';
  const changelog = String(req.body.changelog || '').trim();

  if (!version || !req.file) {
    discardUpload(req.file);
    flash(req, 'error', '请填写版本号并选择 APK 文件。');
    return res.redirect('/admin');
  }

  let stored;
  try {
    stored = persistUpload(req.file, store.APK_DIR, ['.apk', '.zip']);
  } catch (err) {
    discardUpload(req.file);
    flash(req, 'error', err.message);
    return res.redirect('/admin');
  }

  for (const apk of db.apks) apk.isLatest = false;
  db.apks.push({
    id: nextId('apks'),
    version: version.slice(0, 32),
    abi: abi.slice(0, 24),
    buildType: buildType.slice(0, 16),
    filename: stored.filename,
    changelog: changelog.slice(0, 1000),
    sha256: stored.sha256,
    sizeBytes: stored.size,
    downloads: 0,
    isLatest: true,
    createdAt: Math.floor(Date.now() / 1000),
  });
  flash(req, 'ok', `APK ${version} (${abi}) 已上传并设为最新版本。`);
  res.redirect('/admin');
});

app.post('/admin/apk/:id/delete', adminRequired, (req, res) => {
  const id = Number(req.params.id);
  const index = db.apks.findIndex((a) => a.id === id);
  if (index !== -1) {
    const [row] = db.apks.splice(index, 1);
    fs.rm(path.join(store.APK_DIR, row.filename), { force: true }, () => {});
    if (row.isLatest) {
      const prev = db.apks.slice().sort((a, b) => b.id - a.id)[0];
      if (prev) prev.isLatest = true;
    }
    flash(req, 'ok', '已删除该版本 APK。');
  }
  res.redirect('/admin');
});

app.post('/admin/upload/extension', adminRequired, upload.single('file'), (req, res) => {
  const slug = String(req.body.slug || '')
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9_-]/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 64) || `ext-${crypto.randomBytes(3).toString('hex')}`;
  const name = String(req.body.name || '').trim() || slug;
  const version = String(req.body.version || '1.0.0').trim() || '1.0.0';
  const description = String(req.body.description || '').trim();

  if (!req.file) {
    flash(req, 'error', '请选择要上传的扩展文件。');
    return res.redirect('/admin');
  }

  let stored;
  try {
    stored = persistUpload(req.file, store.EXT_DIR);
  } catch (err) {
    discardUpload(req.file);
    flash(req, 'error', err.message);
    return res.redirect('/admin');
  }

  const now = Math.floor(Date.now() / 1000);
  const existing = db.extensions.find((e) => e.slug === slug);
  if (existing) {
    fs.rm(path.join(store.EXT_DIR, existing.filename), { force: true }, () => {});
    Object.assign(existing, {
      name: name.slice(0, 60),
      version: version.slice(0, 24),
      description: description.slice(0, 500),
      filename: stored.filename,
      sha256: stored.sha256,
      sizeBytes: stored.size,
      updatedAt: now,
    });
    flash(req, 'ok', `扩展「${name}」已覆盖更新为 ${version}。`);
  } else {
    db.extensions.push({
      id: nextId('extensions'),
      slug,
      name: name.slice(0, 60),
      version: version.slice(0, 24),
      description: description.slice(0, 500),
      filename: stored.filename,
      sha256: stored.sha256,
      sizeBytes: stored.size,
      downloads: 0,
      updatedAt: now,
    });
    flash(req, 'ok', `扩展「${name}」已上传（slug: ${slug}）。`);
  }
  res.redirect('/admin');
});

app.post('/admin/extension/:id/delete', adminRequired, (req, res) => {
  const index = db.extensions.findIndex((e) => e.id === Number(req.params.id));
  if (index !== -1) {
    const [row] = db.extensions.splice(index, 1);
    fs.rm(path.join(store.EXT_DIR, row.filename), { force: true }, () => {});
    flash(req, 'ok', '已删除扩展文件。');
  }
  res.redirect('/admin');
});

app.post('/admin/tokens/create', adminRequired, (req, res) => {
  const label = String(req.body.label || '上传令牌').trim().slice(0, 40) || '上传令牌';
  const raw = `mc_${crypto.randomBytes(24).toString('base64url')}`;
  db.tokens.push({
    id: nextId('tokens'),
    label,
    tokenHash: store.sha256OfText(raw),
    tokenPrefix: `${raw.slice(0, 8)}...`,
    createdAt: Math.floor(Date.now() / 1000),
  });
  flash(req, 'ok', `新令牌已生成（仅显示一次，请立即保存）：${raw}`);
  res.redirect('/admin');
});

app.post('/admin/tokens/:id/delete', adminRequired, (req, res) => {
  const index = db.tokens.findIndex((t) => t.id === Number(req.params.id));
  if (index !== -1) {
    db.tokens.splice(index, 1);
    flash(req, 'ok', '已吊销该上传令牌。');
  }
  res.redirect('/admin');
});

// ---------------- JSON API ----------------

app.get('/api/v1/latest-apk', (req, res) => {
  const row = db.apks.filter((a) => a.isLatest).sort((a, b) => b.id - a.id)[0];
  if (!row) return res.status(404).json({ error: 'no_apk' });
  res.json({
    version: row.version,
    abi: row.abi,
    buildType: row.buildType,
    changelog: row.changelog,
    sha256: row.sha256,
    sizeBytes: row.sizeBytes,
    downloadUrl: absoluteUrl(req, `/download/apk/${row.id}`),
    createdAt: row.createdAt,
  });
});

app.get('/api/v1/scripts', (req, res) => {
  const rows = [...db.scripts].sort((a, b) => b.updatedAt - a.updatedAt);
  res.json({
    scripts: rows.map((r) => ({
      id: r.id,
      name: r.name,
      version: r.version,
      category: r.category,
      description: r.description,
      author: r.authorName,
      sha256: r.sha256,
      sizeBytes: r.sizeBytes,
      downloads: r.downloads,
      downloadUrl: absoluteUrl(req, `/scripts/${r.id}/download`),
      updatedAt: r.updatedAt,
    })),
  });
});

app.get('/api/v1/extensions', (req, res) => {
  const rows = [...db.extensions].sort((a, b) => b.updatedAt - a.updatedAt);
  res.json({
    extensions: rows.map((r) => ({
      slug: r.slug,
      name: r.name,
      version: r.version,
      description: r.description,
      filename: r.filename,
      sha256: r.sha256,
      sizeBytes: r.sizeBytes,
      downloads: r.downloads,
      downloadUrl: absoluteUrl(req, `/extensions/${encodeURIComponent(r.slug)}/download`),
      updatedAt: r.updatedAt,
    })),
  });
});

app.post('/api/v1/admin/upload', upload.single('file'), (req, res) => {
  const user = currentUser(req);
  const authorized = (user && user.role === 'admin') || hasValidApiToken(req);
  if (!authorized) {
    discardUpload(req.file);
    return res.status(401).json({ error: 'unauthorized' });
  }
  if (!req.file) {
    return res.status(400).json({ error: 'missing_file' });
  }

  const kind = String(req.body.kind || '').trim().toLowerCase();
  const now = Math.floor(Date.now() / 1000);

  if (kind === 'apk') {
    const version = String(req.body.version || '').trim();
    if (!version) {
      discardUpload(req.file);
      return res.status(400).json({ error: 'missing_version' });
    }
    const abi = String(req.body.abi || 'arm64-v8a').trim() || 'arm64-v8a';
    const buildType = String(req.body.build_type || 'release').trim() || 'release';
    const changelog = String(req.body.changelog || '').trim();
    let stored;
    try {
      stored = persistUpload(req.file, store.APK_DIR, ['.apk', '.zip']);
    } catch (err) {
      discardUpload(req.file);
      return res.status(400).json({ error: 'invalid_file', message: err.message });
    }
    for (const apk of db.apks) apk.isLatest = false;
    const record = {
      id: nextId('apks'),
      version: version.slice(0, 32),
      abi: abi.slice(0, 24),
      buildType: buildType.slice(0, 16),
      filename: stored.filename,
      changelog: changelog.slice(0, 1000),
      sha256: stored.sha256,
      sizeBytes: stored.size,
      downloads: 0,
      isLatest: true,
      createdAt: now,
    };
    db.apks.push(record);
    return res.json({
      ok: true,
      kind: 'apk',
      id: record.id,
      sha256: stored.sha256,
      downloadUrl: absoluteUrl(req, `/download/apk/${record.id}`),
    });
  }

  if (kind === 'extension') {
    const slug = (String(req.body.slug || '') || path.basename(req.file.originalname, path.extname(req.file.originalname)))
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9_-]/g, '-')
      .replace(/^-+|-+$/g, '')
      .slice(0, 64) || `ext-${crypto.randomBytes(3).toString('hex')}`;
    const name = String(req.body.name || slug).trim() || slug;
    const version = String(req.body.version || '1.0.0').trim() || '1.0.0';
    const description = String(req.body.description || '').trim();
    let stored;
    try {
      stored = persistUpload(req.file, store.EXT_DIR);
    } catch (err) {
      discardUpload(req.file);
      return res.status(400).json({ error: 'invalid_file', message: err.message });
    }
    const existing = db.extensions.find((e) => e.slug === slug);
    if (existing) {
      fs.rm(path.join(store.EXT_DIR, existing.filename), { force: true }, () => {});
      Object.assign(existing, {
        name: name.slice(0, 60),
        version: version.slice(0, 24),
        description: description.slice(0, 500),
        filename: stored.filename,
        sha256: stored.sha256,
        sizeBytes: stored.size,
        updatedAt: now,
      });
    } else {
      db.extensions.push({
        id: nextId('extensions'),
        slug,
        name: name.slice(0, 60),
        version: version.slice(0, 24),
        description: description.slice(0, 500),
        filename: stored.filename,
        sha256: stored.sha256,
        sizeBytes: stored.size,
        downloads: 0,
        updatedAt: now,
      });
    }
    return res.json({
      ok: true,
      kind: 'extension',
      slug,
      sha256: stored.sha256,
      downloadUrl: absoluteUrl(req, `/extensions/${encodeURIComponent(slug)}/download`),
    });
  }

  if (kind === 'script') {
    const name = (String(req.body.name || '') || path.basename(req.file.originalname, path.extname(req.file.originalname))).trim() || 'script';
    const version = String(req.body.version || '1.0.0').trim() || '1.0.0';
    const category = String(req.body.category || '通用').trim() || '通用';
    const description = String(req.body.description || '').trim();
    let stored;
    try {
      stored = persistUpload(req.file, store.SCRIPT_DIR, ['.zip']);
    } catch (err) {
      discardUpload(req.file);
      return res.status(400).json({ error: 'invalid_file', message: err.message });
    }
    const record = {
      id: nextId('scripts'),
      name: name.slice(0, 60),
      version: version.slice(0, 24),
      category: category.slice(0, 20),
      description: description.slice(0, 1000),
      filename: stored.filename,
      sha256: stored.sha256,
      sizeBytes: stored.size,
      downloads: 0,
      authorId: user ? user.id : null,
      authorName: user ? user.username : 'API',
      createdAt: now,
      updatedAt: now,
    };
    db.scripts.push(record);
    return res.json({
      ok: true,
      kind: 'script',
      id: record.id,
      sha256: stored.sha256,
      downloadUrl: absoluteUrl(req, `/scripts/${record.id}/download`),
    });
  }

  discardUpload(req.file);
  return res.status(400).json({ error: 'invalid_kind', allowed: ['apk', 'extension', 'script'] });
});

app.get('/health', (req, res) => res.json({ ok: true }));

// ---------------- 错误处理 ----------------

app.use((req, res) => {
  send(req, res, 'error', { status: 404, message: '页面不存在。' }, 404);
});

app.use((err, req, res, next) => {
  discardUpload(req.file);
  if (err instanceof multer.MulterError) {
    flash(req, 'error', err.code === 'LIMIT_FILE_SIZE' ? `文件超过 ${MAX_UPLOAD_MB} MB 上限。` : `上传失败：${err.code}`);
    return res.redirect(req.get('referer') || '/');
  }
  if (err && err.userFacing) {
    flash(req, 'error', err.message);
    return res.redirect(req.get('referer') || '/');
  }
  console.error(err);
  if (res.headersSent) return;
  send(req, res, 'error', { status: 500, message: '服务器内部错误，请稍后重试。' }, 500);
});

const server = app.listen(PORT, '0.0.0.0', () => {
  console.log(`moonclicker portal listening on 0.0.0.0:${PORT}`);
});

server.on('error', (err) => {
  console.error('failed to start server:', err.message);
  process.exit(1);
});

for (const signal of ['SIGTERM', 'SIGINT']) {
  process.on(signal, () => {
    server.close(() => process.exit(0));
  });
}

module.exports = app;
