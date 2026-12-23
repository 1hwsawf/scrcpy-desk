'use strict';

const path = require('node:path');
const nunjucks = require('nunjucks');

const { formatSize } = require('./store');

const TEMPLATE_DIR = path.join(__dirname, 'templates');

const env = new nunjucks.Environment(new nunjucks.FileSystemLoader(TEMPLATE_DIR, { noCache: false }), {
  autoescape: true,
  throwOnUndefined: false,
});

// ----------------- 过滤器（对齐 app.py） -----------------

function htmlEscape(text) {
  return String(text == null ? '' : text)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&#34;')
    .replace(/'/g, '&#39;');
}

function formatTime(ts) {
  const seconds = Number(ts);
  if (!Number.isFinite(seconds) || seconds <= 0) {
    const d = new Date();
    return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
  }
  const d = new Date(seconds * 1000);
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

function pad2(value) {
  return String(value).padStart(2, '0');
}

const GB_FENCE_RE = /```([A-Za-z0-9_+-]{0,20})[ \t]*\n([\s\S]*?)```/g;
const GB_INLINE_CODE_RE = /`([^`\n]{1,160})`/g;

function formatGbPlainSegment(segment) {
  return htmlEscape(segment).replace(GB_INLINE_CODE_RE, '<code class="gb-inline-code">$1</code>');
}

// 对应 format_guestbook_text
function formatGuestbookText(text) {
  const raw = String(text == null ? '' : text).replace(/\r\n/g, '\n').replace(/\r/g, '\n');
  if (!raw) return new nunjucks.runtime.SafeString('');

  const parts = [];
  let last = 0;
  let match;
  GB_FENCE_RE.lastIndex = 0;
  while ((match = GB_FENCE_RE.exec(raw)) !== null) {
    let before = raw.slice(last, match.index);
    if (last > 0 && before.startsWith('\n')) before = before.slice(1);
    if (before.endsWith('\n')) before = before.slice(0, -1);
    if (before) parts.push(`<span class="gb-text-seg">${formatGbPlainSegment(before)}</span>`);

    const lang = (match[1] || '').trim().toLowerCase() || 'code';
    let codeRaw = match[2] || '';
    if (codeRaw.endsWith('\n')) codeRaw = codeRaw.slice(0, -1);
    const codeEsc = htmlEscape(codeRaw);
    parts.push(
      '<div class="gb-code-block">'
        + '<div class="gb-code-head">'
        + `<span class="gb-code-lang" translate="no">${lang}</span>`
        + `<button type="button" class="gb-code-copy" data-copy="${codeEsc}">复制代码</button>`
        + '</div>'
        + `<pre class="gb-code-pre"><code translate="no">${codeEsc}</code></pre>`
        + '</div>',
    );
    last = match.index + match[0].length;
  }

  let tail = raw.slice(last);
  if (last > 0 && tail.startsWith('\n')) tail = tail.slice(1);
  if (tail) parts.push(`<span class="gb-text-seg">${formatGbPlainSegment(tail)}</span>`);

  return new nunjucks.runtime.SafeString(parts.join(''));
}

function toJsonFilter(value) {
  let serialized;
  try {
    serialized = JSON.stringify(value);
  } catch {
    serialized = 'null';
  }
  if (serialized === undefined) serialized = 'null';
  const escaped = serialized
    .replace(/</g, '\\u003c')
    .replace(/>/g, '\\u003e')
    .replace(/&/g, '\\u0026')
    .replace(/'/g, '\\u0027');
  return new nunjucks.runtime.SafeString(escaped);
}

env.addFilter('fmt_size', (value) => formatSize(value));
env.addFilter('fmt_time', (value) => formatTime(value));
env.addFilter('fmt_gb_text', (value) => formatGuestbookText(value));
env.addFilter('tojson', (value) => toJsonFilter(value));

// ----------------- 端点表（覆盖模板与后端所有 url_for 调用） -----------------

const ENDPOINTS = {
  index: '/',
  releases: '/releases',
  scripts: '/scripts',
  extensions: '/extensions',
  guestbook: '/guestbook',
  admin: '/admin',
  account: '/account',
  login: '/login',
  register: '/register',
  logout: '/logout',
  download_latest_apk: '/download/latest',
  download_apk: '/download/apk/:apk_id',
  download_script: '/scripts/:script_id/download',
  download_extension: '/extensions/:slug/download',
  account_change_password: '/account/password',
  account_delete: '/account/delete',
  update_script: '/scripts/:script_id/update',
  delete_script: '/scripts/:script_id/delete',
  reply_message: '/guestbook/:msg_id/reply',
  delete_message: '/guestbook/:msg_id/delete',
  admin_upload_apk: '/admin/upload/apk',
  admin_set_latest_apk: '/admin/apk/:apk_id/set-latest',
  admin_delete_apk: '/admin/apk/:apk_id/delete',
  admin_upload_extension: '/admin/upload/extension',
  admin_delete_extension: '/admin/extension/:ext_id/delete',
  admin_create_token: '/admin/tokens/create',
  admin_delete_token: '/admin/tokens/:token_id/delete',
  admin_toggle_user_role: '/admin/users/:user_id/role',
  admin_delete_user: '/admin/users/:user_id/delete',
  api_latest_apk: '/api/v1/latest-apk',
  api_apks: '/api/v1/apks',
  api_scripts: '/api/v1/scripts',
  api_script_inspect: '/api/v1/scripts/:script_id/inspect',
  api_script_file: '/api/v1/scripts/:script_id/file',
  api_extensions: '/api/v1/extensions',
  api_extension_detail: '/api/v1/extensions/:slug',
  api_search: '/api/v1/search',
  api_guestbook: '/api/v1/guestbook',
  api_account_activity: '/api/v1/account/activity',
  api_admin_overview: '/api/v1/admin/overview',
  api_check_username: '/api/v1/auth/check-username',
  api_admin_upload: '/api/v1/admin/upload',
  api_admin_delete_apk: '/api/v1/admin/apks/:apk_id',
  api_admin_delete_extension: '/api/v1/admin/extensions/:slug',
  api_admin_delete_script: '/api/v1/admin/scripts/:script_id',
  favicon_svg: '/favicon.svg',
  robots_txt: '/robots.txt',
  sitemap_xml: '/sitemap.xml',
  releases_feed_xml: '/releases/feed.xml',
  scripts_feed_xml: '/scripts/feed.xml',
};

function normalizeParams(params) {
  if (!params || typeof params !== 'object') return {};
  const clean = {};
  for (const [key, value] of Object.entries(params)) {
    if (key === '__keywords') continue;
    clean[key] = value;
  }
  return clean;
}

function originOf(req) {
  if (!req) return '';
  const host = req.headers.host || 'localhost:8000';
  const proto = (req.headers['x-forwarded-proto'] || req.protocol || 'http').split(',')[0].trim();
  return `${proto}://${host}`;
}

// 对应 Flask 的 url_for()
function buildUrl(endpoint, params, req) {
  const values = normalizeParams(params);
  const pattern = ENDPOINTS[endpoint];
  if (!pattern) {
    throw new Error(`BuildError: 未注册的端点 ${endpoint}`);
  }

  const used = new Set();
  const urlPath = pattern.replace(/:([A-Za-z_][A-Za-z0-9_]*)/g, (_m, key) => {
    used.add(key);
    const value = values[key];
    if (value === undefined || value === null) {
      throw new Error(`BuildError: 端点 ${endpoint} 缺少参数 ${key}`);
    }
    return encodeURIComponent(String(value));
  });

  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(values)) {
    if (used.has(key) || key.startsWith('_')) continue;
    if (value === undefined || value === null || value === '') continue;
    search.append(key, String(value));
  }
  const query = search.toString();

  let url = urlPath;
  if (query) url += `?${query}`;
  if (values._external) url = `${originOf(req)}${url}`;
  if (values._anchor !== undefined && values._anchor !== null) {
    url += `#${encodeURIComponent(String(values._anchor))}`;
  }
  return url;
}

// 供后端 JSON 接口使用：与 Flask 一致，绝对地址基于当前请求的 host
function externalUrl(req, endpoint, params = {}) {
  return buildUrl(endpoint, { ...params, _external: true }, req);
}

// ----------------- 请求上下文 -----------------

function requestView(req) {
  const protocol = (req.headers['x-forwarded-proto'] || req.protocol || 'http').split(',')[0].trim();
  const host = req.headers.host || 'localhost';
  const urlRoot = `${protocol}://${host}/`;
  const original = req.originalUrl || req.url || '/';
  const pathOnly = original.split('?')[0];
  const argsObj = Object.create(null);
  for (const [key, value] of Object.entries(req.query || {})) {
    argsObj[key] = Array.isArray(value) ? String(value[0]) : String(value);
  }
  return {
    endpoint: req.endpoint || null,
    method: req.method,
    path: pathOnly,
    url_root: urlRoot,
    base_url: `${protocol}://${host}${pathOnly}`,
    host,
    args: {
      get(key, fallback = null) {
        return Object.prototype.hasOwnProperty.call(argsObj, key) ? argsObj[key] : fallback;
      },
      has(key) {
        return Object.prototype.hasOwnProperty.call(argsObj, key);
      },
      toJSON() {
        return { ...argsObj };
      },
    },
  };
}

function buildContext(req, data) {
  const session = req.session || {};
  const flashes = session.flashes || [];
  const ctx = {
    url_for: (endpoint, params) => buildUrl(endpoint, params, req),
    get_flashed_messages: (options) => {
      const opts = options && typeof options === 'object' ? options : {};
      const withCategories = opts.with_categories === true || opts.with_categories === 'true';
      const drained = (req.session && req.session.flashes) || [];
      if (req.session) req.session.flashes = [];
      return withCategories ? drained.map((item) => [item.category, item.message]) : drained.map((item) => item.message);
    },
    csrf_token: req.csrfToken || '',
    me: req.currentUser || null,
    max_upload_mb: data && data.max_upload_mb !== undefined ? data.max_upload_mb : require('./store').MAX_UPLOAD_MB,
    request: requestView(req),
    _flashesCount: flashes.length,
  };
  return { ...ctx, ...(data || {}) };
}

function renderPage(req, res, view, data = {}, status = 200) {
  const context = buildContext(req, data);
  const html = env.render(view, context);
  res.status(status);
  res.set('Content-Type', 'text/html; charset=utf-8');
  res.send(html);
}

module.exports = {
  env,
  TEMPLATE_DIR,
  ENDPOINTS,
  buildUrl,
  externalUrl,
  renderPage,
  buildContext,
  formatGuestbookText,
  formatTime,
  htmlEscape,
};
