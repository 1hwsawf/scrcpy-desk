'use strict';

const crypto = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');

const TMP_ROOT = process.env.TMPDIR || os.tmpdir() || '/tmp';
const DATA_DIR = path.join(TMP_ROOT, 'moonclicker-portal');
const APK_DIR = path.join(DATA_DIR, 'apks');
const SCRIPT_DIR = path.join(DATA_DIR, 'scripts');
const EXT_DIR = path.join(DATA_DIR, 'extensions');
const UPLOAD_TMP_DIR = path.join(DATA_DIR, 'incoming');

for (const dir of [DATA_DIR, APK_DIR, SCRIPT_DIR, EXT_DIR, UPLOAD_TMP_DIR]) {
  fs.mkdirSync(dir, { recursive: true });
}

const db = {
  users: [],
  apks: [],
  scripts: [],
  extensions: [],
  guestbook: [],
  tokens: [],
  seq: { users: 0, apks: 0, scripts: 0, extensions: 0, guestbook: 0, tokens: 0 },
};

function nextId(table) {
  db.seq[table] += 1;
  return db.seq[table];
}

function sha256OfFile(filePath) {
  const hash = crypto.createHash('sha256');
  const fd = fs.openSync(filePath, 'r');
  const buffer = Buffer.allocUnsafe(1024 * 1024);
  try {
    let bytes;
    while ((bytes = fs.readSync(fd, buffer, 0, buffer.length, null)) > 0) {
      hash.update(buffer.subarray(0, bytes));
    }
  } finally {
    fs.closeSync(fd);
  }
  return hash.digest('hex');
}

function hashPassword(password) {
  const salt = crypto.randomBytes(16).toString('hex');
  const hash = crypto.scryptSync(password, salt, 64).toString('hex');
  return `scrypt$${salt}$${hash}`;
}

function verifyPassword(password, stored) {
  const [scheme, salt, hash] = String(stored || '').split('$');
  if (scheme !== 'scrypt' || !salt || !hash) return false;
  const calc = crypto.scryptSync(password, salt, 64);
  const expected = Buffer.from(hash, 'hex');
  return calc.length === expected.length && crypto.timingSafeEqual(calc, expected);
}

function sha256OfText(text) {
  return crypto.createHash('sha256').update(text, 'utf8').digest('hex');
}

function seedFromEnv() {
  const adminUser = (process.env.ADMIN_USERNAME || '').trim();
  const adminPass = (process.env.ADMIN_PASSWORD || '').trim();
  if (adminUser && adminPass && !db.users.some((u) => u.username === adminUser)) {
    db.users.push({
      id: nextId('users'),
      username: adminUser,
      passwordHash: hashPassword(adminPass),
      role: 'admin',
      createdAt: Math.floor(Date.now() / 1000),
    });
  }

  const envToken = (process.env.UPLOAD_API_TOKEN || '').trim();
  if (envToken) {
    const tokenHash = sha256OfText(envToken);
    if (!db.tokens.some((t) => t.tokenHash === tokenHash)) {
      db.tokens.push({
        id: nextId('tokens'),
        label: 'ENV_DEFAULT',
        tokenHash,
        tokenPrefix: `${envToken.slice(0, 6)}...`,
        createdAt: Math.floor(Date.now() / 1000),
      });
    }
  }
}

seedFromEnv();

module.exports = {
  DATA_DIR,
  APK_DIR,
  SCRIPT_DIR,
  EXT_DIR,
  UPLOAD_TMP_DIR,
  db,
  nextId,
  sha256OfFile,
  sha256OfText,
  hashPassword,
  verifyPassword,
};
