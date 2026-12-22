'use strict';

const crypto = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const now = () => Math.floor(Date.now() / 1000);
const dataRoot = path.join(process.env.TMPDIR || os.tmpdir(), `autolua-portal-${process.pid}`);
const dirs = {
  root: dataRoot,
  uploads: path.join(dataRoot, 'uploads'),
  apks: path.join(dataRoot, 'apks'),
  scripts: path.join(dataRoot, 'scripts'),
  extensions: path.join(dataRoot, 'extensions'),
};
for (const dir of Object.values(dirs)) fs.mkdirSync(dir, { recursive: true });

const db = {
  users: [],
  apks: [],
  scripts: [],
  extensions: [],
  guestbook: [],
  tokens: [],
};
const sequences = Object.fromEntries(Object.keys(db).map((key) => [key, 0]));
const nextId = (collection) => ++sequences[collection];
const publicUser = (user) => user && ({
  id: user.id,
  username: user.username,
  role: user.role,
  created_at: user.created_at,
});

function hashPassword(password) {
  const salt = crypto.randomBytes(16).toString('hex');
  const hash = crypto.scryptSync(password, salt, 64).toString('hex');
  return `scrypt$${salt}$${hash}`;
}

function verifyPassword(password, stored) {
  const [scheme, salt, expectedHex] = String(stored || '').split('$');
  if (scheme !== 'scrypt' || !salt || !expectedHex) return false;
  const actual = crypto.scryptSync(password, salt, 64);
  const expected = Buffer.from(expectedHex, 'hex');
  return actual.length === expected.length && crypto.timingSafeEqual(actual, expected);
}

function sha256File(filePath) {
  return crypto.createHash('sha256').update(fs.readFileSync(filePath)).digest('hex');
}

function sha256Text(value) {
  return crypto.createHash('sha256').update(String(value), 'utf8').digest('hex');
}

function safeStoreName(originalName, allowedExtensions) {
  const basename = path.basename(String(originalName || 'file').replace(/\\/g, '/'));
  const cleaned = basename.normalize('NFKD').replace(/[^a-zA-Z0-9._-]/g, '_').replace(/^_+|_+$/g, '') || 'file';
  const ext = path.extname(cleaned).toLowerCase();
  if (allowedExtensions && !allowedExtensions.includes(ext)) {
    throw new Error(`不支持的文件类型（${ext || '无后缀'}），请上传 ${allowedExtensions.join('、')} 格式的文件。`);
  }
  const stem = path.basename(cleaned, path.extname(cleaned)).slice(0, 40) || 'file';
  return `${stem}_${now()}_${crypto.randomBytes(4).toString('hex')}${ext}`;
}

function sanitizeSlug(raw) {
  return String(raw || '').trim().toLowerCase().replace(/[^a-z0-9_-]/g, '-').replace(/^-+|-+$/g, '').slice(0, 64)
    || `ext-${crypto.randomBytes(3).toString('hex')}`;
}

function removeFile(filePath) {
  if (filePath) fs.rmSync(filePath, { force: true });
}

function detachUser(userId) {
  for (const script of db.scripts) {
    if (script.author_id === userId) script.author_id = null;
  }
}

const adminUsername = String(process.env.ADMIN_USERNAME || '').trim();
const adminPassword = String(process.env.ADMIN_PASSWORD || '').trim();
if (adminUsername && adminPassword) {
  db.users.push({
    id: nextId('users'),
    username: adminUsername,
    password_hash: hashPassword(adminPassword),
    role: 'admin',
    created_at: now(),
  });
}
const envToken = String(process.env.UPLOAD_API_TOKEN || '').trim();
if (envToken) {
  db.tokens.push({
    id: nextId('tokens'),
    label: 'ENV_DEFAULT',
    token_hash: sha256Text(envToken),
    token_prefix: `${envToken.slice(0, 8)}…`,
    created_at: now(),
  });
}

module.exports = {
  db,
  dirs,
  nextId,
  now,
  publicUser,
  hashPassword,
  verifyPassword,
  sha256File,
  sha256Text,
  safeStoreName,
  sanitizeSlug,
  removeFile,
  detachUser,
};
