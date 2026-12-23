'use strict';

const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const crypto = require('node:crypto');

const DATA_DIR = path.join(os.tmpdir(), `autolua-portal-${process.pid}`);
const APK_DIR = path.join(DATA_DIR, 'apks');
const SCRIPT_DIR = path.join(DATA_DIR, 'scripts');
const EXT_DIR = path.join(DATA_DIR, 'extensions');
const UPLOAD_TMP_DIR = path.join(DATA_DIR, 'incoming');

for (const dir of [DATA_DIR, APK_DIR, SCRIPT_DIR, EXT_DIR, UPLOAD_TMP_DIR]) {
  fs.mkdirSync(dir, { recursive: true });
}

const MAX_UPLOAD_MB = Number.parseInt(process.env.MAX_UPLOAD_MB || '200', 10);
const APP_STARTED_AT = Math.floor(Date.now() / 1000);

// 与 init_db() 中建表语句完全一致的列名
const collections = {
  users: [],
  apks: [],
  scripts: [],
  extensions: [],
  guestbook: [],
  tokens: [],
};

const sequences = {
  users: 0,
  apks: 0,
  scripts: 0,
  extensions: 0,
  guestbook: 0,
  tokens: 0,
};

function now() {
  return Math.floor(Date.now() / 1000);
}

function nextId(collection) {
  sequences[collection] += 1;
  return sequences[collection];
}

function insert(collection, row) {
  const record = { id: nextId(collection), ...row };
  collections[collection].push(record);
  return record;
}

function all(collection) {
  return collections[collection];
}

function find(collection, predicate) {
  return collections[collection].find(predicate) || null;
}

function filter(collection, predicate) {
  return collections[collection].filter(predicate);
}

function remove(collection, predicate) {
  const list = collections[collection];
  const kept = list.filter((row) => !predicate(row));
  const removed = list.length - kept.length;
  list.length = 0;
  list.push(...kept);
  return removed;
}

function scryptPassword(password) {
  const salt = crypto.randomBytes(16).toString('hex');
  const derived = crypto.scryptSync(String(password), salt, 32).toString('hex');
  return `scrypt$${salt}$${derived}`;
}

function verifyPassword(password, stored) {
  if (typeof stored !== 'string') return false;
  const parts = stored.split('$');
  if (parts.length !== 3 || parts[0] !== 'scrypt') return false;
  const [, salt, expected] = parts;
  let derived;
  try {
    derived = crypto.scryptSync(String(password), salt, 32).toString('hex');
  } catch {
    return false;
  }
  const a = Buffer.from(derived, 'hex');
  const b = Buffer.from(expected, 'hex');
  if (a.length !== b.length) return false;
  return crypto.timingSafeEqual(a, b);
}

function sha256(bufferOrText) {
  return crypto.createHash('sha256').update(bufferOrText).digest('hex');
}

function sha256OfFile(filePath) {
  return sha256(fs.readFileSync(filePath));
}

function tokenHex(bytes) {
  return crypto.randomBytes(bytes).toString('hex');
}

function urlSafeToken(bytes) {
  return crypto.randomBytes(bytes).toString('base64url');
}

// 对应 werkzeug.secure_filename + safe_store_name
function secureFilename(originalName) {
  let name = String(originalName == null ? '' : originalName)
    .replace(/[\u0000-\u001f\u007f]/g, '')
    .replace(/[/\\]/g, ' ');
  name = name.normalize('NFKD').replace(/[^\x20-\x7e]/g, '');
  name = name.split(/\s+/).filter(Boolean).join('_');
  name = name.replace(/[^A-Za-z0-9_.-]/g, '');
  name = name.replace(/^[._]+/, '').replace(/[._]+$/, '');
  return name;
}

function pathExt(name) {
  const base = path.posix.basename(String(name).replace(/\\/g, '/'));
  const idx = base.lastIndexOf('.');
  if (idx <= 0) return '';
  return base.slice(idx).toLowerCase();
}

function pathStem(name) {
  const base = path.posix.basename(String(name).replace(/\\/g, '/'));
  const idx = base.lastIndexOf('.');
  if (idx <= 0) return base;
  return base.slice(0, idx);
}

function safeStoreName(originalName, allowedExts) {
  let cleaned = secureFilename(originalName || 'file');
  if (!cleaned) cleaned = 'file';
  const ext = pathExt(cleaned);
  if (allowedExts && allowedExts.size > 0 && !allowedExts.has(ext)) {
    const allowedStr = Array.from(allowedExts).sort().join('、');
    throw new Error(`不支持的文件类型（${ext || '无后缀'}），请上传 ${allowedStr} 格式的文件。`);
  }
  const stem = (pathStem(cleaned) || 'file').slice(0, 40) || 'file';
  const uniqueName = `${stem}_${now()}_${tokenHex(4)}${ext}`;
  return [uniqueName, ext];
}

function sanitizeSlug(raw) {
  const slug = String(raw == null ? '' : raw)
    .trim()
    .toLowerCase()
    .replace(/[^a-zA-Z0-9_-]/g, '-')
    .replace(/^-+/, '')
    .replace(/-+$/, '')
    .slice(0, 64);
  return slug || `ext-${tokenHex(3)}`;
}

function removeFile(dir, filename) {
  if (!filename) return;
  const target = path.join(dir, filename);
  try {
    if (fs.statSync(target).isFile()) fs.unlinkSync(target);
  } catch {
    /* 文件不存在时保持静默，与 Python 的 is_file() 判断一致 */
  }
}

function formatSize(sizeBytes) {
  const size = Number(sizeBytes) || 0;
  if (size < 1024) return `${size}\u00a0B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)}\u00a0KB`;
  if (size < 1024 * 1024 * 1024) return `${(size / (1024 * 1024)).toFixed(2)}\u00a0MB`;
  return `${(size / (1024 * 1024 * 1024)).toFixed(2)}\u00a0GB`;
}

function seed() {
  const adminUser = (process.env.ADMIN_USERNAME || '').trim();
  const adminPass = (process.env.ADMIN_PASSWORD || '').trim();
  if (adminUser && adminPass && !find('users', (u) => u.username === adminUser)) {
    insert('users', {
      username: adminUser,
      password_hash: scryptPassword(adminPass),
      role: 'admin',
      created_at: now(),
    });
  }

  const envToken = (process.env.UPLOAD_API_TOKEN || '').trim();
  if (envToken) {
    const tokenHash = sha256(envToken);
    if (!find('tokens', (t) => t.token_hash === tokenHash)) {
      insert('tokens', {
        label: 'ENV_DEFAULT',
        token_hash: tokenHash,
        token_prefix: `${envToken.slice(0, 8)}…`,
        created_at: now(),
      });
    }
  }
}

seed();

module.exports = {
  DATA_DIR,
  APK_DIR,
  SCRIPT_DIR,
  EXT_DIR,
  UPLOAD_TMP_DIR,
  MAX_UPLOAD_MB,
  APP_STARTED_AT,
  collections,
  all,
  find,
  filter,
  insert,
  remove,
  now,
  nextId,
  scryptPassword,
  verifyPassword,
  sha256,
  sha256OfFile,
  tokenHex,
  urlSafeToken,
  secureFilename,
  safeStoreName,
  sanitizeSlug,
  removeFile,
  formatSize,
  pathExt,
  pathStem,
};
