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
const { CATEGORIES } = views;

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

// ---------------- 基础帮助函数 ----------------

function currentUser(req) {
  const id = req.session.userId;
  if (!id) return null;
  const user = db.users.find((u) => u.id === id);
  if (!user) {
    delete req.session.userId;
    return null;
  }
  return user;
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

function csrfToken(req) {
  if (!req.session.csrf) req.session.csrf = crypto.randomBytes(32).toString('base64url');
  return req.session.csrf;
}

function csrfValid(req) {
  const expected = req.session.csrf || '';
  const sent = String((req.body && req.body.csrf_token) || req.get('x-csrf-token') || '');
  if (!expected || !sent) return false;
  const a = Buffer.from(expected);
  const b = Buffer.from(sent);
  return a.length === b.length && crypto.timingSafeEqual(a, b);
}

function urlRoot(req) {
  const proto = (req.headers['x-forwarded-proto'] || req.protocol || 'http').split(',')[0].trim();
  const host = req.headers['x-forwarded-host'] || req.get('host') || 'localhost';
  return `${proto}://${host}/`;
}

function absoluteUrl(req, target) {
  return `${urlRoot(req)}${String(target).replace(/^\//, '')}`;
}

function renderError(req, res, code, title, detail) {
  res.status(code).type('html').send(
    views.render('error', {
      me: currentUser(req),
      csrf: csrfToken(req),
      flashes: takeFlashes(req),
      code,
      title,
      detail,
    })
  );
}

function send(req, res, view, data, status) {
  res.status(status || 200).type('html').send(
    views.render(
      view,
      Object.assign(
        { me: currentUser(req), csrf: csrfToken(req), flashes: takeFlashes(req) },
        data
      )
    )
  );
}

function csrfFailure(req, res) {
  flash(req, 'warn', '表单安全校验已过期，请刷新页面后重试。');
  return renderError(req, res, 400, '请求无效', '提交的参数或安全令牌校验未通过，请返回上一页刷新后重试。');
}

function loginRequired(req, res, next) {
  if (!currentUser(req)) {
    flash(req, 'warn', '请先登录账号后再继续操作。');
    return res.redirect(`/login?next=${encodeURIComponent(req.originalUrl || req.path)}`);
  }
  next();
}

function adminRequired(req, res, next) {
  const user = currentUser(req);
  if (!user) {
    flash(req, 'warn', '请先使用管理员账号登录。');
    return res.redirect(`/login?next=${encodeURIComponent(req.originalUrl || req.path)}`);
  }
  if (user.role !== 'admin') {
    return renderError(req, res, 403, '无权访问', '当前账号没有执行该操作的权限，请切换管理员账号或返回首页。');
  }
  next();
}

function safeRedirectTarget(req, fallback) {
  const ref = req.get('referer') || '';
  if (ref) {
    try {
      const parsed = new URL(ref);
      if (parsed.host === req.get('host')) {
        const target = `${parsed.pathname || '/'}${parsed.search || ''}`;
        if (target.startsWith('/') && !target.startsWith('//')) return target;
      }
    } catch (err) {
      /* 忽略非法 referer */
    }
  }
  return fallback;
}

// ---------------- CSRF 全局校验 ----------------

app.use((req, res, next) => {
  if (!['POST', 'PUT', 'PATCH', 'DELETE'].includes(req.method)) return next();
  if (req.path.startsWith('/api/')) return next();
  const contentType = String(req.get('content-type') || '');
  if (contentType.includes('multipart/form-data')) return next();
  if (!csrfValid(req)) return csrfFailure(req, res);
  next();
});

// ---------------- 上传与 ZIP 校验 ----------------

function discardUpload(file) {
  if (file && file.path) fs.rm(file.path, { force: true }, () => {});
}

function uploadMw(middleware) {
  return (req, res, next) => {
    middleware(req, res, (err) => {
      if (!err) return next();
      discardUpload(req.file);
      if (err instanceof multer.MulterError && err.code === 'LIMIT_FILE_SIZE') {
        return renderError(
          req,
          res,
          413,
          '文件超出大小限制',
          `单个上传文件不能超过 ${MAX_UPLOAD_MB}\u00a0MB，请压缩后重新上传。`
        );
      }
      console.error(err);
      return renderError(req, res, 400, '请求无效', '上传的数据无法解析，请刷新页面后重试。');
    });
  };
}

function safeStoreName(originalName, allowedExts) {
  const raw = String(originalName || 'file');
  const ext = path.extname(raw).toLowerCase();
  if (allowedExts && !allowedExts.includes(ext)) {
    const err = new Error(
      `不支持的文件类型（${ext || '无后缀'}），请上传 ${allowedExts.join('、')} 格式的文件。`
    );
    err.userFacing = true;
    throw err;
  }
  const stem = path.basename(raw, ext).replace(/[^A-Za-z0-9_-]/g, '').slice(0, 40) || 'file';
  return `${stem}_${Math.floor(Date.now() / 1000)}_${crypto.randomBytes(4).toString('hex')}${ext}`;
}

function looksLikeZip(filePath) {
  const fd = fs.openSync(filePath, 'r');
  const head = Buffer.alloc(4);
  let read = 0;
  try {
    read = fs.readSync(fd, head, 0, 4, 0);
  } finally {
    fs.closeSync(fd);
  }
  if (read < 4) return false;
  if (head[0] !== 0x50 || head[1] !== 0x4b) return false;
  const sig = head.readUInt32LE(0);
  return sig === 0x04034b50 || sig === 0x06054b50 || sig === 0x08074b50;
}

function validateZipArchive(filePath) {
  if (!looksLikeZip(filePath)) return false;
  const { size } = fs.statSync(filePath);
  if (size > 64 * 1024 * 1024) return true;

  const buffer = fs.readFileSync(filePath);
  const maxScan = Math.min(buffer.length, 65557);
  let eocd = -1;
  for (let i = buffer.length - 22; i >= buffer.length - maxScan; i -= 1) {
    if (i < 0) break;
    if (buffer.readUInt32LE(i) === 0x06054b50) {
      eocd = i;
      break;
    }
  }
  if (eocd === -1) return false;

  const entryCount = buffer.readUInt16LE(eocd + 10);
  const cdOffset = buffer.readUInt32LE(eocd + 16);
  if (entryCount === 0) return false;
  if (cdOffset >= buffer.length) return false;

  let cursor = cdOffset;
  for (let i = 0; i < entryCount; i += 1) {
    if (cursor + 46 > buffer.length) return false;
    if (buffer.readUInt32LE(cursor) !== 0x02014b50) return false;
    const nameLen = buffer.readUInt16LE(cursor + 28);
    const extraLen = buffer.readUInt16LE(cursor + 30);
    const commentLen = buffer.readUInt16LE(cursor + 32);
    const nameStart = cursor + 46;
    if (nameStart + nameLen > buffer.length) return false;
    const entryName = buffer.subarray(nameStart, nameStart + nameLen).toString('utf8');
    if (entryName.startsWith('/') || entryName.startsWith('\\')) return false;
    if (entryName.split(/[\\/]/).includes('..')) return false;
    cursor = nameStart + nameLen + extraLen + commentLen;
  }
  return true;
}

function persistUpload(file, dir, allowedExts) {
  const name = safeStoreName(file.originalname, allowedExts);
  const dest = path.join(dir, name);
  fs.renameSync(file.path, dest);
  return { filename: name, size: fs.statSync(dest).size, sha256: store.sha256OfFile(dest) };
}

// ---------------- 首页与下载 ----------------

app.get('/', (req, res) => {
  const latestApk = db.apks.filter((a) => a.isLatest).sort((a, b) => b.id - a.id)[0] || null;
  const recentScripts = [...db.scripts].sort((a, b) => b.updatedAt - a.updatedAt).slice(0, 6);
  const stats = {
    apks: db.apks.length,
    scripts: db.scripts.length,
    extensions: db.extensions.length,
    guestbook: db.guestbook.length,
    messages: db.guestbook.length,
  };
  send(req, res, 'index', { latestApk, recentScripts, stats, urlRoot: urlRoot(req) });
});

function downloadApk(req, res, apk) {
  const filePath = path.join(store.APK_DIR, apk.filename);
  if (!apk || !fs.existsSync(filePath)) {
    return renderError(req, res, 404, '页面不存在', '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。');
  }
  apk.downloads += 1;
  const ext = path.extname(apk.filename).toLowerCase() || '.apk';
  res.download(filePath, `AutoLua_${apk.version}_${apk.abi}${ext}`);
  return true;
}

app.get('/download/latest', (req, res) => {
  const apk = db.apks.filter((a) => a.isLatest).sort((a, b) => b.id - a.id)[0];
  if (!apk) {
    flash(req, 'warn', '暂无可下载的 APK，请管理员前往后台上传。');
    return res.redirect('/');
  }
  if (!fs.existsSync(path.join(store.APK_DIR, apk.filename))) {
    flash(req, 'error', '安装包文件在磁盘中缺失，请联系管理员重新上传。');
    return res.redirect('/');
  }
  downloadApk(req, res, apk);
});

app.get('/download/apk/:id', (req, res) => {
  const apk = db.apks.find((a) => a.id === Number(req.params.id));
  downloadApk(req, res, apk);
});

// ---------------- 账户闭环 ----------------

app.get('/register', (req, res) => {
  if (currentUser(req)) return res.redirect('/account');
  send(req, res, 'auth', { mode: 'register', username: '', nextUrl: String(req.query.next || '') });
});

app.post('/register', (req, res) => {
  if (currentUser(req)) return res.redirect('/account');
  const username = String(req.body.username || '').trim();
  const password = String(req.body.password || '');
  const confirm = String(req.body.confirm_password || '');
  const nextUrl = String(req.query.next || '');

  if (!/^[a-zA-Z0-9_\u4e00-\u9fa5]{3,24}$/.test(username)) {
    flash(req, 'error', '用户名需为 3~24 位字母、数字、下划线或中文，请修改后重试。');
    return send(req, res, 'auth', { mode: 'register', username, nextUrl });
  }
  if (password.length < 6) {
    flash(req, 'error', '密码长度至少 6 位，请重新设置。');
    return send(req, res, 'auth', { mode: 'register', username, nextUrl });
  }
  if (password !== confirm) {
    flash(req, 'error', '两次输入的密码不一致，请核对后重试。');
    return send(req, res, 'auth', { mode: 'register', username, nextUrl });
  }
  if (db.users.some((u) => u.username === username)) {
    flash(req, 'error', '该用户名已被注册，请换一个用户名或直接登录。');
    return send(req, res, 'auth', { mode: 'register', username, nextUrl });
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
  flash(req, 'ok', `注册成功，已自动登录。${role === 'admin' ? '首个账号已自动授予管理员权限。' : ''}`);
  res.redirect(role === 'admin' ? '/admin?tab=apks' : '/scripts');
});

app.get('/login', (req, res) => {
  if (currentUser(req)) return res.redirect('/account');
  send(req, res, 'auth', { mode: 'login', username: '', nextUrl: String(req.query.next || '') });
});

app.post('/login', (req, res) => {
  if (currentUser(req)) return res.redirect('/account');
  const username = String(req.body.username || '').trim();
  const password = String(req.body.password || '');
  const nextUrl = String(req.query.next || '');
  const user = db.users.find((u) => u.username === username);
  if (!user || !store.verifyPassword(password, user.passwordHash)) {
    flash(req, 'error', '用户名或密码错误，请检查拼写后重试。');
    return send(req, res, 'auth', { mode: 'login', username, nextUrl });
  }
  req.session.userId = user.id;
  flash(req, 'ok', `已登录账号 ${user.username}。`);
  if (nextUrl.startsWith('/') && !nextUrl.startsWith('//')) return res.redirect(nextUrl);
  res.redirect('/');
});

app.post('/logout', loginRequired, (req, res) => {
  req.session.destroy(() => {});
  res.clearCookie('mc_sid');
  res.redirect('/');
});

app.get('/account', loginRequired, (req, res) => {
  const user = currentUser(req);
  const myScripts = db.scripts
    .filter((s) => s.authorId === user.id)
    .sort((a, b) => b.updatedAt - a.updatedAt);
  const adminCount = db.users.filter((u) => u.role === 'admin').length;
  const canDeleteSelf = !(user.role === 'admin' && adminCount <= 1);
  send(req, res, 'account', { myScripts, canDeleteSelf });
});

app.post('/account/password', loginRequired, (req, res) => {
  const user = currentUser(req);
  const oldPw = String(req.body.old_password || '');
  const newPw = String(req.body.new_password || '');
  const confirmPw = String(req.body.confirm_password || '');

  if (!store.verifyPassword(oldPw, user.passwordHash)) {
    flash(req, 'error', '当前密码不正确，请重新输入。');
    return res.redirect('/account');
  }
  if (newPw.length < 6) {
    flash(req, 'error', '新密码长度至少 6 位。');
    return res.redirect('/account');
  }
  if (newPw !== confirmPw) {
    flash(req, 'error', '两次输入的新密码不一致。');
    return res.redirect('/account');
  }
  user.passwordHash = store.hashPassword(newPw);
  flash(req, 'ok', '密码已更新。');
  res.redirect('/account');
});

app.post('/account/delete', loginRequired, (req, res) => {
  const user = currentUser(req);
  const password = String(req.body.password || '');
  const deleteScripts = String(req.body.delete_scripts || '') === '1';

  if (!store.verifyPassword(password, user.passwordHash)) {
    flash(req, 'error', '登录密码校验失败，无法注销账号。');
    return res.redirect('/account');
  }
  if (user.role === 'admin' && db.users.filter((u) => u.role === 'admin').length <= 1) {
    flash(req, 'warn', '系统至少需要保留 1 位管理员，请先在后台指定其他管理员后再注销。');
    return res.redirect('/account');
  }
  if (deleteScripts) {
    for (const s of db.scripts.filter((x) => x.authorId === user.id)) {
      fs.rm(path.join(store.SCRIPT_DIR, s.filename), { force: true }, () => {});
    }
    db.scripts = db.scripts.filter((s) => s.authorId !== user.id);
  }
  const index = db.users.findIndex((u) => u.id === user.id);
  if (index !== -1) db.users.splice(index, 1);
  req.session.destroy(() => {});
  res.clearCookie('mc_sid');
  res.redirect('/');
});

// ---------------- 脚本广场 ----------------

function scriptCategory(query) {
  return String(query || '').trim();
}

app.get('/scripts', (req, res) => {
  const q = String(req.query.q || '').trim();
  const activeCategory = scriptCategory(req.query.category);
  let rows = [...db.scripts].sort((a, b) => b.updatedAt - a.updatedAt);
  if (q) {
    const needle = q.toLowerCase();
    rows = rows.filter((s) =>
      [s.name, s.description, s.authorName].some((f) => String(f).toLowerCase().includes(needle))
    );
  }
  if (activeCategory) rows = rows.filter((s) => s.category === activeCategory);
  send(req, res, 'scripts', { scripts: rows, q, activeCategory, categories: CATEGORIES });
});

app.post('/scripts', loginRequired, uploadMw(upload.single('file')), (req, res) => {
  if (!csrfValid(req)) return csrfFailure(req, res);
  const user = currentUser(req);
  const name = String(req.body.name || '').trim();
  const version = String(req.body.version || '1.0.0').trim() || '1.0.0';
  const category = String(req.body.category || '通用').trim() || '通用';
  const description = String(req.body.description || '').trim();

  if (!name) {
    discardUpload(req.file);
    flash(req, 'error', '请填写脚本名称。');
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
  if (!validateZipArchive(path.join(store.SCRIPT_DIR, stored.filename))) {
    fs.rm(path.join(store.SCRIPT_DIR, stored.filename), { force: true }, () => {});
    flash(req, 'error', '上传的文件不是有效的 ZIP 压缩包（或包含不安全路径），请重新打包后上传。');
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
  const filePath = row ? path.join(store.SCRIPT_DIR, row.filename) : '';
  if (!row || !fs.existsSync(filePath)) {
    return renderError(req, res, 404, '页面不存在', '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。');
  }
  row.downloads += 1;
  const base = path.basename(row.name, path.extname(row.name)).replace(/[^A-Za-z0-9._-]/g, '') || 'script';
  res.download(filePath, `${base}_${row.version}.zip`);
});

app.post('/scripts/:id/update', loginRequired, uploadMw(upload.single('file')), (req, res) => {
  if (!csrfValid(req)) return csrfFailure(req, res);
  const user = currentUser(req);
  const row = db.scripts.find((s) => s.id === Number(req.params.id));
  if (!row) {
    discardUpload(req.file);
    return renderError(req, res, 404, '页面不存在', '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。');
  }
  if (user.role !== 'admin' && row.authorId !== user.id) {
    discardUpload(req.file);
    return renderError(req, res, 403, '无权访问', '当前账号没有执行该操作的权限，请切换管理员账号或返回首页。');
  }

  const name = String(req.body.name || '').trim() || row.name;
  const version = String(req.body.version || '').trim() || row.version;
  const category = String(req.body.category || '').trim() || row.category;
  const description = String(req.body.description || '').trim();

  if (req.file) {
    let stored;
    try {
      stored = persistUpload(req.file, store.SCRIPT_DIR, ['.zip']);
    } catch (err) {
      discardUpload(req.file);
      flash(req, 'error', err.message);
      return res.redirect(safeRedirectTarget(req, '/scripts'));
    }
    if (!validateZipArchive(path.join(store.SCRIPT_DIR, stored.filename))) {
      fs.rm(path.join(store.SCRIPT_DIR, stored.filename), { force: true }, () => {});
      flash(req, 'error', '替换的压缩包无效，保留原版本未改动。');
      return res.redirect(safeRedirectTarget(req, '/scripts'));
    }
    fs.rm(path.join(store.SCRIPT_DIR, row.filename), { force: true }, () => {});
    row.filename = stored.filename;
    row.sha256 = stored.sha256;
    row.sizeBytes = stored.size;
  }

  row.name = name.slice(0, 60);
  row.version = version.slice(0, 24);
  row.category = category.slice(0, 20);
  row.description = description.slice(0, 1000);
  row.updatedAt = Math.floor(Date.now() / 1000);
  flash(req, 'ok', `脚本「${row.name}」已更新。`);
  res.redirect(safeRedirectTarget(req, '/scripts'));
});

app.post('/scripts/:id/delete', loginRequired, (req, res) => {
  const user = currentUser(req);
  const index = db.scripts.findIndex((s) => s.id === Number(req.params.id));
  if (index === -1) {
    return renderError(req, res, 404, '页面不存在', '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。');
  }
  const row = db.scripts[index];
  if (user.role !== 'admin' && row.authorId !== user.id) {
    return renderError(req, res, 403, '无权访问', '当前账号没有执行该操作的权限，请切换管理员账号或返回首页。');
  }
  fs.rm(path.join(store.SCRIPT_DIR, row.filename), { force: true }, () => {});
  db.scripts.splice(index, 1);
  flash(req, 'ok', `已删除脚本「${row.name}」。`);
  res.redirect(safeRedirectTarget(req, '/scripts'));
});

// ---------------- 扩展资源 ----------------

app.get('/extensions', (req, res) => {
  const q = String(req.query.q || '').trim();
  let rows = [...db.extensions].sort((a, b) => b.updatedAt - a.updatedAt);
  if (q) {
    const needle = q.toLowerCase();
    rows = rows.filter((e) =>
      [e.name, e.slug, e.description].some((f) => String(f).toLowerCase().includes(needle))
    );
  }
  send(req, res, 'extensions', { extensions: rows, q, urlRoot: urlRoot(req) });
});

function downloadExtension(req, res) {
  const slug = String(req.params.slug || '');
  const row = db.extensions.find((e) => e.slug === slug);
  const filePath = row ? path.join(store.EXT_DIR, row.filename) : '';
  if (!row || !fs.existsSync(filePath)) {
    return renderError(req, res, 404, '页面不存在', '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。');
  }
  row.downloads += 1;
  res.setHeader('X-Checksum-SHA256', row.sha256);
  res.download(filePath, row.filename);
}

app.get('/extensions/:slug/download', downloadExtension);
app.get('/api/v1/extensions/:slug/download', downloadExtension);

// ---------------- 留言板 ----------------

const lastPostByIp = new Map();

app.get('/guestbook', (req, res) => {
  const messages = [...db.guestbook].sort((a, b) => b.id - a.id).slice(0, 100);
  send(req, res, 'guestbook', { messages });
});

app.post('/guestbook', (req, res) => {
  const ip = String(req.headers['x-forwarded-for'] || req.ip || '').split(',')[0].trim();
  const nowMs = Date.now();
  if (lastPostByIp.size > 512) {
    const cutoff = nowMs - 3600 * 1000;
    for (const [key, value] of lastPostByIp) {
      if (value < cutoff) lastPostByIp.delete(key);
    }
  }
  if (nowMs - (lastPostByIp.get(ip) || 0) < 10000) {
    flash(req, 'warn', '发言太频繁，请等待 10 秒后再提交。');
    return res.redirect('/guestbook');
  }

  const user = currentUser(req);
  const nickname = String(req.body.nickname || '').trim() || (user ? user.username : '匿名用户');
  const contact = String(req.body.contact || '').trim();
  const message = String(req.body.message || '').trim();

  if (!message) {
    flash(req, 'error', '请输入留言内容后再提交。');
    return res.redirect('/guestbook');
  }
  if (message.length > 1000) {
    flash(req, 'error', '留言内容请控制在 1000 字以内。');
    return res.redirect('/guestbook');
  }

  lastPostByIp.set(ip, nowMs);
  db.guestbook.push({
    id: nextId('guestbook'),
    nickname: nickname.slice(0, 32),
    contact: contact.slice(0, 80),
    message,
    ipHash: store.sha256OfText(ip).slice(0, 12),
    userId: user ? user.id : null,
    createdAt: Math.floor(nowMs / 1000),
  });
  flash(req, 'ok', '留言已发布。');
  res.redirect('/guestbook');
});

app.post('/guestbook/:id/delete', loginRequired, (req, res) => {
  const user = currentUser(req);
  const index = db.guestbook.findIndex((m) => m.id === Number(req.params.id));
  if (index === -1) {
    return renderError(req, res, 404, '页面不存在', '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。');
  }
  const row = db.guestbook[index];
  if (user.role !== 'admin' && row.userId !== user.id) {
    return renderError(req, res, 403, '无权访问', '当前账号没有执行该操作的权限，请切换管理员账号或返回首页。');
  }
  db.guestbook.splice(index, 1);
  flash(req, 'ok', '已删除留言。');
  res.redirect(safeRedirectTarget(req, '/guestbook'));
});

// ---------------- 管理后台 ----------------

const ADMIN_TABS = ['apks', 'extensions', 'scripts', 'guestbook', 'tokens', 'users'];

app.get('/admin', adminRequired, (req, res) => {
  let tab = String(req.query.tab || 'apks').trim().toLowerCase();
  if (!ADMIN_TABS.includes(tab)) tab = 'apks';
  const newToken = req.session.newToken || null;
  delete req.session.newToken;
  send(req, res, 'admin', {
    activeTab: tab,
    newToken,
    apks: [...db.apks].sort((a, b) => b.id - a.id),
    extensions: [...db.extensions].sort((a, b) => b.updatedAt - a.updatedAt),
    scripts: [...db.scripts].sort((a, b) => b.updatedAt - a.updatedAt),
    messages: [...db.guestbook].sort((a, b) => b.id - a.id).slice(0, 50),
    tokens: [...db.tokens].sort((a, b) => b.id - a.id),
    users: [...db.users].sort((a, b) => a.id - b.id),
    urlRoot: urlRoot(req),
  });
});

app.post('/admin/upload/apk', adminRequired, uploadMw(upload.single('file')), (req, res) => {
  if (!csrfValid(req)) return csrfFailure(req, res);
  const version = String(req.body.version || '').trim();
  const abi = String(req.body.abi || 'arm64-v8a').trim() || 'arm64-v8a';
  const buildType = String(req.body.build_type || 'release').trim() || 'release';
  const changelog = String(req.body.changelog || '').trim();

  if (!version || !req.file) {
    discardUpload(req.file);
    flash(req, 'error', '请填写版本号并选择 APK 安装包文件。');
    return res.redirect('/admin?tab=apks');
  }

  let stored;
  try {
    stored = persistUpload(req.file, store.APK_DIR, ['.apk', '.zip']);
  } catch (err) {
    discardUpload(req.file);
    flash(req, 'error', err.message);
    return res.redirect('/admin?tab=apks');
  }
  if (!looksLikeZip(path.join(store.APK_DIR, stored.filename))) {
    fs.rm(path.join(store.APK_DIR, stored.filename), { force: true }, () => {});
    flash(req, 'error', '上传的文件不是有效的 APK/ZIP 安装包，请检查后重试。');
    return res.redirect('/admin?tab=apks');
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
  flash(req, 'ok', `APK v${version}（${abi}）已上传并设为最新版本。`);
  res.redirect('/admin?tab=apks');
});

app.post('/admin/apk/:id/set-latest', adminRequired, (req, res) => {
  const row = db.apks.find((a) => a.id === Number(req.params.id));
  if (!row) {
    return renderError(req, res, 404, '页面不存在', '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。');
  }
  for (const apk of db.apks) apk.isLatest = false;
  row.isLatest = true;
  flash(req, 'ok', `已将 v${row.version} 设为默认下载的最新版本。`);
  res.redirect('/admin?tab=apks');
});

app.post('/admin/apk/:id/delete', adminRequired, (req, res) => {
  const index = db.apks.findIndex((a) => a.id === Number(req.params.id));
  if (index !== -1) {
    const [row] = db.apks.splice(index, 1);
    fs.rm(path.join(store.APK_DIR, row.filename), { force: true }, () => {});
    if (row.isLatest) {
      const prev = [...db.apks].sort((a, b) => b.id - a.id)[0];
      if (prev) prev.isLatest = true;
    }
    flash(req, 'ok', `已删除 APK v${row.version}。`);
  }
  res.redirect('/admin?tab=apks');
});

app.post('/admin/upload/extension', adminRequired, uploadMw(upload.single('file')), (req, res) => {
  if (!csrfValid(req)) return csrfFailure(req, res);
  const slug =
    String(req.body.slug || '')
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
    return res.redirect('/admin?tab=extensions');
  }

  let stored;
  try {
    stored = persistUpload(req.file, store.EXT_DIR);
  } catch (err) {
    discardUpload(req.file);
    flash(req, 'error', err.message);
    return res.redirect('/admin?tab=extensions');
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
    flash(req, 'ok', `扩展「${name}」已覆盖更新为 v${version}。`);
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
    flash(req, 'ok', `扩展「${name}」已上传（slug：${slug}）。`);
  }
  res.redirect('/admin?tab=extensions');
});

app.post('/admin/extension/:id/delete', adminRequired, (req, res) => {
  const index = db.extensions.findIndex((e) => e.id === Number(req.params.id));
  if (index !== -1) {
    const [row] = db.extensions.splice(index, 1);
    fs.rm(path.join(store.EXT_DIR, row.filename), { force: true }, () => {});
    flash(req, 'ok', `已删除扩展「${row.name}」。`);
  }
  res.redirect('/admin?tab=extensions');
});

app.post('/admin/tokens/create', adminRequired, (req, res) => {
  const label = String(req.body.label || '上传令牌').trim().slice(0, 40) || '上传令牌';
  const raw = `mc_${crypto.randomBytes(24).toString('base64url')}`;
  db.tokens.push({
    id: nextId('tokens'),
    label,
    tokenHash: store.sha256OfText(raw),
    tokenPrefix: `${raw.slice(0, 8)}…`,
    createdAt: Math.floor(Date.now() / 1000),
  });
  req.session.newToken = {
    label,
    raw,
    curl: `curl -X POST ${urlRoot(req)}api/v1/admin/upload -H "Authorization: Bearer ${raw}" -F "kind=apk" -F "version=1.1.38" -F "abi=arm64-v8a" -F "file=@AutoLua.apk"`,
  };
  flash(req, 'ok', '新令牌已生成，请在下方高亮区域立即复制保存（刷新页面后不再展示明文）。');
  res.redirect('/admin?tab=tokens');
});

app.post('/admin/tokens/:id/delete', adminRequired, (req, res) => {
  const index = db.tokens.findIndex((t) => t.id === Number(req.params.id));
  if (index !== -1) {
    db.tokens.splice(index, 1);
    flash(req, 'ok', '已吊销该上传令牌。');
  }
  res.redirect('/admin?tab=tokens');
});

app.post('/admin/users/:id/role', adminRequired, (req, res) => {
  const me = currentUser(req);
  const id = Number(req.params.id);
  if (id === me.id) {
    flash(req, 'warn', '不能修改当前登录管理员自身的角色。');
    return res.redirect('/admin?tab=users');
  }
  const target = db.users.find((u) => u.id === id);
  if (!target) {
    return renderError(req, res, 404, '页面不存在', '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。');
  }
  target.role = target.role === 'admin' ? 'user' : 'admin';
  flash(req, 'ok', `已将用户「${target.username}」角色调整为 ${target.role}。`);
  res.redirect('/admin?tab=users');
});

app.post('/admin/users/:id/delete', adminRequired, (req, res) => {
  const me = currentUser(req);
  const id = Number(req.params.id);
  if (id === me.id) {
    flash(req, 'warn', '如需注销当前账号，请前往「账号设置」页面操作。');
    return res.redirect('/admin?tab=users');
  }
  const index = db.users.findIndex((u) => u.id === id);
  if (index !== -1) {
    const [target] = db.users.splice(index, 1);
    flash(req, 'ok', `已删除用户「${target.username}」。`);
  }
  res.redirect('/admin?tab=users');
});

// ---------------- JSON API ----------------

function hasValidApiToken(req) {
  let token = '';
  const auth = String(req.headers.authorization || '');
  if (auth.toLowerCase().startsWith('bearer ')) token = auth.slice(7).trim();
  if (!token) token = String(req.headers['x-api-token'] || '').trim();
  if (!token) return false;
  const hash = store.sha256OfText(token);
  return db.tokens.some((t) => t.tokenHash === hash);
}

function apiAdminAuthorized(req) {
  const user = currentUser(req);
  return Boolean((user && user.role === 'admin') || hasValidApiToken(req));
}

app.get('/api/v1/latest-apk', (req, res) => {
  const row = db.apks.filter((a) => a.isLatest).sort((a, b) => b.id - a.id)[0];
  if (!row) return res.status(404).json({ error: 'no_apk' });
  res.json({
    id: row.id,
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

app.post('/api/v1/admin/upload', uploadMw(upload.single('file')), (req, res) => {
  if (!apiAdminAuthorized(req)) {
    discardUpload(req.file);
    return res.status(401).json({ error: 'unauthorized' });
  }
  if (!req.file) return res.status(400).json({ error: 'missing_file' });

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
      return res.status(400).json({ error: 'invalid_file_type', detail: err.message });
    }
    if (!looksLikeZip(path.join(store.APK_DIR, stored.filename))) {
      fs.rm(path.join(store.APK_DIR, stored.filename), { force: true }, () => {});
      return res.status(400).json({ error: 'invalid_apk_archive' });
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
      version,
      sha256: stored.sha256,
      downloadUrl: absoluteUrl(req, `/download/apk/${record.id}`),
    });
  }

  if (kind === 'extension') {
    const slug =
      (String(req.body.slug || '') || path.basename(req.file.originalname, path.extname(req.file.originalname)))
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
      return res.status(400).json({ error: 'invalid_file_type', detail: err.message });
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
      version,
      sha256: stored.sha256,
      downloadUrl: absoluteUrl(req, `/extensions/${encodeURIComponent(slug)}/download`),
    });
  }

  if (kind === 'script') {
    const name =
      String(req.body.name || '').trim() ||
      path.basename(req.file.originalname, path.extname(req.file.originalname)) ||
      'script';
    const version = String(req.body.version || '1.0.0').trim() || '1.0.0';
    const category = String(req.body.category || '通用').trim() || '通用';
    const description = String(req.body.description || '').trim();
    let stored;
    try {
      stored = persistUpload(req.file, store.SCRIPT_DIR, ['.zip']);
    } catch (err) {
      discardUpload(req.file);
      return res.status(400).json({ error: 'invalid_file_type', detail: err.message });
    }
    if (!validateZipArchive(path.join(store.SCRIPT_DIR, stored.filename))) {
      fs.rm(path.join(store.SCRIPT_DIR, stored.filename), { force: true }, () => {});
      return res.status(400).json({ error: 'invalid_zip_archive' });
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
      authorId: null,
      authorName: 'API',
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

app.delete('/api/v1/admin/apks/:id', (req, res) => {
  if (!apiAdminAuthorized(req)) return res.status(401).json({ error: 'unauthorized' });
  const index = db.apks.findIndex((a) => a.id === Number(req.params.id));
  if (index === -1) return res.status(404).json({ error: 'not_found' });
  const [row] = db.apks.splice(index, 1);
  fs.rm(path.join(store.APK_DIR, row.filename), { force: true }, () => {});
  if (row.isLatest) {
    const prev = [...db.apks].sort((a, b) => b.id - a.id)[0];
    if (prev) prev.isLatest = true;
  }
  return res.json({ ok: true, deleted: row.id });
});

app.delete('/api/v1/admin/extensions/:slug', (req, res) => {
  if (!apiAdminAuthorized(req)) return res.status(401).json({ error: 'unauthorized' });
  const index = db.extensions.findIndex((e) => e.slug === String(req.params.slug));
  if (index === -1) return res.status(404).json({ error: 'not_found' });
  const [row] = db.extensions.splice(index, 1);
  fs.rm(path.join(store.EXT_DIR, row.filename), { force: true }, () => {});
  return res.json({ ok: true, deleted: row.slug });
});

app.delete('/api/v1/admin/scripts/:id', (req, res) => {
  if (!apiAdminAuthorized(req)) return res.status(401).json({ error: 'unauthorized' });
  const index = db.scripts.findIndex((s) => s.id === Number(req.params.id));
  if (index === -1) return res.status(404).json({ error: 'not_found' });
  const [row] = db.scripts.splice(index, 1);
  fs.rm(path.join(store.SCRIPT_DIR, row.filename), { force: true }, () => {});
  return res.json({ ok: true, deleted: row.id });
});

app.get('/health', (req, res) => res.json({ ok: true }));

// ---------------- 兜底错误处理 ----------------

app.use((req, res) => {
  renderError(req, res, 404, '页面不存在', '你访问的资源可能已被删除或链接有误，请返回首页继续浏览。');
});

app.use((err, req, res, next) => {
  discardUpload(req.file);
  console.error(err);
  if (res.headersSent) return;
  renderError(req, res, 500, '服务器内部错误', '处理请求时发生意外错误，请稍后重试或查看服务日志。');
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
