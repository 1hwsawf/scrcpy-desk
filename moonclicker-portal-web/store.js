'use strict';

/**
 * 内存数据存储：模拟 app.py 中 SQLite 的表结构与列名（snake_case）。
 * 所有返回的行都是普通对象，字段名与 app.py 中 SELECT 出来的列名一致。
 */

function now() {
  return Math.floor(Date.now() / 1000);
}

const state = {
  users: [],
  apks: [],
  scripts: [],
  extensions: [],
  guestbook: [],
  api_tokens: [],
  seq: {
    users: 0,
    apks: 0,
    scripts: 0,
    extensions: 0,
    guestbook: 0,
    api_tokens: 0,
  },
};

function pushRow(table, row) {
  state.seq[table] += 1;
  const stored = Object.assign({ id: state.seq[table] }, row);
  state[table].push(stored);
  return Object.assign({}, stored);
}

function copy(row) {
  return row ? Object.assign({}, row) : row;
}

function copyAll(rows) {
  return rows.map(copy);
}

/* ---------------- SQLite LIKE 语义（ASCII 大小写不敏感） ---------------- */

function likeMatches(value, keyword) {
  if (value === undefined || value === null) return false;
  const hay = String(value).toLowerCase();
  const needle = String(keyword).toLowerCase();
  return hay.indexOf(needle) !== -1;
}

function clampInt(value) {
  return Math.floor(Number(value) || 0);
}

/* ---------------- users ---------------- */

function countUsers() {
  return state.users.length;
}

function countAdmins() {
  return state.users.filter((u) => u.role === 'admin').length;
}

function findUserById(id) {
  const uid = clampInt(id);
  const row = state.users.find((u) => u.id === uid);
  return copy(row);
}

function findUserByUsername(username) {
  const row = state.users.find((u) => u.username === username);
  return copy(row);
}

function createUser({ username, password_hash, role }) {
  return pushRow('users', {
    username,
    password_hash,
    role: role || 'user',
    created_at: now(),
  });
}

function setUserRole(id, role) {
  const uid = clampInt(id);
  const row = state.users.find((u) => u.id === uid);
  if (row) row.role = role;
}

function setUserPasswordHash(id, hash) {
  const uid = clampInt(id);
  const row = state.users.find((u) => u.id === uid);
  if (row) row.password_hash = hash;
}

function deleteUser(id) {
  const uid = clampInt(id);
  const idx = state.users.findIndex((u) => u.id === uid);
  if (idx !== -1) state.users.splice(idx, 1);
  // 与 SQLite: FOREIGN KEY ... ON DELETE SET NULL 保持一致
  state.scripts.forEach((s) => {
    if (s.author_id === uid) s.author_id = null;
  });
}

function listUsers() {
  return copyAll(state.users.slice().sort((a, b) => a.id - b.id));
}

function userExists(username) {
  return state.users.some((u) => u.username === username);
}

/* ---------------- apks ---------------- */

function latestApkRow() {
  const rows = state.apks.filter((a) => a.is_latest === 1).sort((a, b) => b.id - a.id);
  return copy(rows[0]);
}

function apkById(id) {
  const aid = clampInt(id);
  return copy(state.apks.find((a) => a.id === aid));
}

function queryApks({ q = '', abi = '', buildType = '', sort = 'newest' } = {}) {
  let rows = state.apks.filter((a) => {
    if (q && !(likeMatches(a.version, q) || likeMatches(a.changelog, q) || likeMatches(a.abi, q))) {
      return false;
    }
    if (abi && a.abi !== abi) return false;
    if ((buildType === 'release' || buildType === 'debug') && a.build_type !== buildType) return false;
    return true;
  });
  rows = rows.slice();
  if (sort === 'downloads') {
    rows.sort((a, b) => b.downloads - a.downloads || b.id - a.id);
  } else {
    rows.sort((a, b) => b.is_latest - a.is_latest || b.id - a.id);
  }
  return copyAll(rows);
}

function apkAggregate() {
  return {
    cnt: state.apks.length,
    dl: state.apks.reduce((acc, a) => acc + (a.downloads || 0), 0),
    sz: state.apks.reduce((acc, a) => acc + (a.size_bytes || 0), 0),
  };
}

function distinctApkAbis() {
  const seen = {};
  state.apks.forEach((a) => {
    seen[a.abi] = true;
  });
  return Object.keys(seen).sort();
}

function insertApk({ version, abi, build_type, filename, changelog, sha256, size_bytes, is_latest }) {
  return pushRow('apks', {
    version,
    abi,
    build_type,
    filename,
    changelog,
    sha256,
    size_bytes,
    downloads: 0,
    is_latest: is_latest ? 1 : 0,
    created_at: now(),
  });
}

function clearLatestApks() {
  state.apks.forEach((a) => {
    a.is_latest = 0;
  });
}

function markLatestApk(id) {
  const aid = clampInt(id);
  state.apks.forEach((a) => {
    a.is_latest = a.id === aid ? 1 : 0;
  });
}

function incrementApkDownloads(id) {
  const aid = clampInt(id);
  const row = state.apks.find((a) => a.id === aid);
  if (row) row.downloads = (row.downloads || 0) + 1;
}

function deleteApk(id) {
  const aid = clampInt(id);
  const idx = state.apks.findIndex((a) => a.id === aid);
  let removed = null;
  if (idx !== -1) removed = state.apks.splice(idx, 1)[0];
  return copy(removed);
}

function newestApkId() {
  const rows = state.apks.slice().sort((a, b) => b.id - a.id);
  return rows.length ? rows[0].id : null;
}

function maxApkCreatedAt() {
  return state.apks.reduce((acc, a) => Math.max(acc, a.created_at || 0), 0) || null;
}

function searchApks(keyword, limit) {
  return copyAll(
    state.apks
      .filter(
        (a) => likeMatches(a.version, keyword) || likeMatches(a.changelog, keyword) || likeMatches(a.abi, keyword)
      )
      .sort((a, b) => b.is_latest - a.is_latest || b.id - a.id)
      .slice(0, limit)
  );
}

/* ---------------- scripts ---------------- */

function scriptById(id) {
  const sid = clampInt(id);
  return copy(state.scripts.find((s) => s.id === sid));
}

function queryScripts({ q = '', category = '', author = '', sort = 'newest' } = {}) {
  let rows = state.scripts.filter((s) => {
    if (
      q &&
      !(likeMatches(s.name, q) || likeMatches(s.description, q) || likeMatches(s.author_name, q))
    ) {
      return false;
    }
    if (category && s.category !== category) return false;
    if (author && s.author_name !== author) return false;
    return true;
  });
  rows = rows.slice();
  if (sort === 'downloads') {
    rows.sort((a, b) => b.downloads - a.downloads || b.updated_at - a.updated_at || b.id - a.id);
  } else {
    rows.sort((a, b) => b.updated_at - a.updated_at || b.id - a.id);
  }
  return copyAll(rows);
}

function recentScripts(limit) {
  return copyAll(
    state.scripts
      .slice()
      .sort((a, b) => b.updated_at - a.updated_at || b.id - a.id)
      .slice(0, limit)
  );
}

function scriptsByAuthor(userId) {
  const uid = clampInt(userId);
  return copyAll(
    state.scripts
      .filter((s) => s.author_id === uid)
      .sort((a, b) => b.updated_at - a.updated_at || b.id - a.id)
  );
}

function scriptAggregate() {
  return {
    cnt: state.scripts.length,
    dl: state.scripts.reduce((acc, s) => acc + (s.downloads || 0), 0),
    sz: state.scripts.reduce((acc, s) => acc + (s.size_bytes || 0), 0),
  };
}

function scriptCategoryCounts() {
  const counts = new Map();
  state.scripts.forEach((s) => {
    counts.set(s.category, (counts.get(s.category) || 0) + 1);
  });
  const obj = {};
  counts.forEach((value, key) => {
    obj[key] = value;
  });
  Object.defineProperty(obj, 'get', {
    value(key, fallback) {
      return Object.prototype.hasOwnProperty.call(obj, key) ? obj[key] : fallback;
    },
    enumerable: false,
  });
  return obj;
}

function insertScript({
  name,
  version,
  category,
  description,
  filename,
  sha256,
  size_bytes,
  author_id,
  author_name,
}) {
  const ts = now();
  return pushRow('scripts', {
    name,
    version,
    category,
    description,
    filename,
    sha256,
    size_bytes,
    downloads: 0,
    author_id: author_id === undefined ? null : author_id,
    author_name,
    created_at: ts,
    updated_at: ts,
  });
}

function updateScript(id, { name, version, category, description, filename, sha256, size_bytes }) {
  const sid = clampInt(id);
  const row = state.scripts.find((s) => s.id === sid);
  if (!row) return;
  row.name = name;
  row.version = version;
  row.category = category;
  row.description = description;
  row.filename = filename;
  row.sha256 = sha256;
  row.size_bytes = size_bytes;
  row.updated_at = now();
}

function incrementScriptDownloads(id) {
  const sid = clampInt(id);
  const row = state.scripts.find((s) => s.id === sid);
  if (row) row.downloads = (row.downloads || 0) + 1;
}

function deleteScript(id) {
  const sid = clampInt(id);
  const idx = state.scripts.findIndex((s) => s.id === sid);
  let removed = null;
  if (idx !== -1) removed = state.scripts.splice(idx, 1)[0];
  return copy(removed);
}

function deleteScriptsByAuthor(userId) {
  const uid = clampInt(userId);
  const owned = state.scripts.filter((s) => s.author_id === uid).map(copy);
  state.scripts = state.scripts.filter((s) => s.author_id !== uid);
  return owned;
}

function maxScriptUpdatedAt() {
  return state.scripts.reduce((acc, s) => Math.max(acc, s.updated_at || 0), 0) || null;
}

function searchScripts(keyword, limit) {
  return copyAll(
    state.scripts
      .filter(
        (s) =>
          likeMatches(s.name, keyword) ||
          likeMatches(s.description, keyword) ||
          likeMatches(s.author_name, keyword) ||
          likeMatches(s.category, keyword)
      )
      .sort((a, b) => b.downloads - a.downloads || b.updated_at - a.updated_at || b.id - a.id)
      .slice(0, limit)
  );
}

/* ---------------- extensions ---------------- */

function extensionBySlug(slug) {
  return copy(state.extensions.find((e) => e.slug === slug));
}

function extensionById(id) {
  const eid = clampInt(id);
  return copy(state.extensions.find((e) => e.id === eid));
}

function queryExtensions({ q = '', sort = 'newest' } = {}) {
  let rows = state.extensions.filter((e) => {
    if (q && !(likeMatches(e.name, q) || likeMatches(e.slug, q) || likeMatches(e.description, q))) {
      return false;
    }
    return true;
  });
  rows = rows.slice();
  if (sort === 'downloads') {
    rows.sort((a, b) => b.downloads - a.downloads || b.updated_at - a.updated_at || b.id - a.id);
  } else if (sort === 'size') {
    rows.sort((a, b) => b.size_bytes - a.size_bytes || b.updated_at - a.updated_at || b.id - a.id);
  } else {
    rows.sort((a, b) => b.updated_at - a.updated_at || b.id - a.id);
  }
  return copyAll(rows);
}

function listExtensions() {
  return copyAll(
    state.extensions.slice().sort((a, b) => b.updated_at - a.updated_at || b.id - a.id)
  );
}

function extensionAggregate() {
  return {
    cnt: state.extensions.length,
    dl: state.extensions.reduce((acc, e) => acc + (e.downloads || 0), 0),
    sz: state.extensions.reduce((acc, e) => acc + (e.size_bytes || 0), 0),
  };
}

function upsertExtension({ slug, name, version, description, filename, sha256, size_bytes }) {
  const row = state.extensions.find((e) => e.slug === slug);
  if (row) {
    row.name = name;
    row.version = version;
    row.description = description;
    row.filename = filename;
    row.sha256 = sha256;
    row.size_bytes = size_bytes;
    row.updated_at = now();
    return { row: copy(row), created: false };
  }
  const created = pushRow('extensions', {
    slug,
    name,
    version,
    description,
    filename,
    sha256,
    size_bytes,
    downloads: 0,
    updated_at: now(),
  });
  return { row: created, created: true };
}

function incrementExtensionDownloads(id) {
  const eid = clampInt(id);
  const row = state.extensions.find((e) => e.id === eid);
  if (row) row.downloads = (row.downloads || 0) + 1;
}

function deleteExtension(id) {
  const eid = clampInt(id);
  const idx = state.extensions.findIndex((e) => e.id === eid);
  let removed = null;
  if (idx !== -1) removed = state.extensions.splice(idx, 1)[0];
  return copy(removed);
}

function deleteExtensionBySlug(slug) {
  const idx = state.extensions.findIndex((e) => e.slug === slug);
  let removed = null;
  if (idx !== -1) removed = state.extensions.splice(idx, 1)[0];
  return copy(removed);
}

function maxExtensionUpdatedAt() {
  return state.extensions.reduce((acc, e) => Math.max(acc, e.updated_at || 0), 0) || null;
}

function searchExtensions(keyword, limit) {
  return copyAll(
    state.extensions
      .filter(
        (e) => likeMatches(e.name, keyword) || likeMatches(e.slug, keyword) || likeMatches(e.description, keyword)
      )
      .sort((a, b) => b.updated_at - a.updated_at || b.id - a.id)
      .slice(0, limit)
  );
}

/* ---------------- guestbook ---------------- */

function guestbookById(id) {
  const gid = clampInt(id);
  return copy(state.guestbook.find((g) => g.id === gid));
}

function queryGuestbook({ q = '', category = '', repliedOnly = false, limit = 100 } = {}) {
  let rows = state.guestbook.filter((g) => {
    if (q && !(likeMatches(g.nickname, q) || likeMatches(g.message, q) || likeMatches(g.admin_reply, q))) {
      return false;
    }
    if (category && g.category !== category) return false;
    if (repliedOnly && !g.admin_reply) return false;
    return true;
  });
  rows = rows.slice().sort((a, b) => b.id - a.id);
  const lim = Math.max(1, Math.min(clampInt(limit) || 100, 200));
  return copyAll(rows.slice(0, lim));
}

function listGuestbook(limit) {
  const lim = limit === undefined ? state.guestbook.length : limit;
  return copyAll(state.guestbook.slice().sort((a, b) => b.id - a.id).slice(0, lim));
}

function guestbookByUser(userId, limit) {
  const uid = clampInt(userId);
  return copyAll(
    state.guestbook
      .filter((g) => g.user_id === uid)
      .sort((a, b) => b.id - a.id)
      .slice(0, limit)
  );
}

function guestbookAggregate() {
  return {
    cnt: state.guestbook.length,
    rep: state.guestbook.filter((g) => Boolean(g.admin_reply)).length,
    pending: state.guestbook.filter((g) => !g.admin_reply).length,
  };
}

function guestbookAggregateForUser(userId) {
  const uid = clampInt(userId);
  const rows = state.guestbook.filter((g) => g.user_id === uid);
  return {
    cnt: rows.length,
    rep: rows.filter((g) => Boolean(g.admin_reply)).length,
  };
}

function insertGuestbook({ nickname, contact, category, message, ip_hash, user_id }) {
  return pushRow('guestbook', {
    nickname,
    contact,
    category,
    message,
    admin_reply: '',
    replied_at: 0,
    replied_by: '',
    ip_hash,
    user_id: user_id === undefined ? null : user_id,
    created_at: now(),
  });
}

function replyGuestbook(id, { admin_reply, replied_by }) {
  const gid = clampInt(id);
  const row = state.guestbook.find((g) => g.id === gid);
  if (!row) return;
  if (admin_reply) {
    row.admin_reply = admin_reply;
    row.replied_at = now();
    row.replied_by = replied_by;
  } else {
    row.admin_reply = '';
    row.replied_at = 0;
    row.replied_by = '';
  }
}

function deleteGuestbook(id) {
  const gid = clampInt(id);
  const idx = state.guestbook.findIndex((g) => g.id === gid);
  let removed = null;
  if (idx !== -1) removed = state.guestbook.splice(idx, 1)[0];
  return copy(removed);
}

function maxGuestbookCreatedAt() {
  return state.guestbook.reduce((acc, g) => Math.max(acc, g.created_at || 0), 0) || null;
}

/* ---------------- api_tokens ---------------- */

function createToken({ label, token_hash, token_prefix }) {
  return pushRow('api_tokens', {
    label,
    token_hash,
    token_prefix,
    created_at: now(),
  });
}

function tokenByHash(tokenHash) {
  return copy(state.api_tokens.find((t) => t.token_hash === tokenHash));
}

function deleteToken(id) {
  const tid = clampInt(id);
  const idx = state.api_tokens.findIndex((t) => t.id === tid);
  if (idx !== -1) state.api_tokens.splice(idx, 1);
}

function listTokens() {
  return copyAll(
    state.api_tokens
      .slice()
      .sort((a, b) => b.id - a.id)
      .map((t) => ({ id: t.id, label: t.label, token_prefix: t.token_prefix, created_at: t.created_at }))
  );
}

function countTokens() {
  return state.api_tokens.length;
}

module.exports = {
  now,
  likeMatches,
  // users
  countUsers,
  countAdmins,
  findUserById,
  findUserByUsername,
  createUser,
  setUserRole,
  setUserPasswordHash,
  deleteUser,
  listUsers,
  userExists,
  // apks
  latestApkRow,
  apkById,
  queryApks,
  apkAggregate,
  distinctApkAbis,
  insertApk,
  clearLatestApks,
  markLatestApk,
  incrementApkDownloads,
  deleteApk,
  newestApkId,
  maxApkCreatedAt,
  searchApks,
  // scripts
  scriptById,
  queryScripts,
  recentScripts,
  scriptsByAuthor,
  scriptAggregate,
  scriptCategoryCounts,
  insertScript,
  updateScript,
  incrementScriptDownloads,
  deleteScript,
  deleteScriptsByAuthor,
  maxScriptUpdatedAt,
  searchScripts,
  // extensions
  extensionBySlug,
  extensionById,
  queryExtensions,
  listExtensions,
  extensionAggregate,
  upsertExtension,
  incrementExtensionDownloads,
  deleteExtension,
  deleteExtensionBySlug,
  maxExtensionUpdatedAt,
  searchExtensions,
  // guestbook
  guestbookById,
  queryGuestbook,
  listGuestbook,
  guestbookByUser,
  guestbookAggregate,
  guestbookAggregateForUser,
  insertGuestbook,
  replyGuestbook,
  deleteGuestbook,
  maxGuestbookCreatedAt,
  // tokens
  createToken,
  tokenByHash,
  deleteToken,
  listTokens,
  countTokens,
};
