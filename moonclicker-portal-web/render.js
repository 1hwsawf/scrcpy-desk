'use strict';

const path = require('node:path');
const nunjucks = require('nunjucks');

/** 与 app.py 中 format_size 完全一致（含 \u00a0 不换行空格） */
function formatSize(sizeBytes) {
  const size = Number(sizeBytes) || 0;
  if (size < 1024) return `${size}\u00a0B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)}\u00a0KB`;
  return `${(size / (1024 * 1024)).toFixed(2)}\u00a0MB`;
}

/** 与 app.py 中 format_time 一致：time.strftime("%Y-%m-%d %H:%M", localtime(ts)) */
function formatTime(ts) {
  const value = Number(ts);
  const date = new Date((Number.isFinite(value) ? value : 0) * 1000);
  const pad = (n) => String(n).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(
    date.getMinutes()
  )}`;
}

/** 等价于 Flask 的 tojson 过滤器（HTML 安全 JSON） */
function tojsonFilter(value) {
  let json;
  if (value === undefined) {
    json = 'null';
  } else {
    json = JSON.stringify(value);
    if (json === undefined) json = 'null';
  }
  json = json
    .replace(/</g, '\\u003c')
    .replace(/>/g, '\\u003e')
    .replace(/&/g, '\\u0026')
    .replace(/'/g, '\\u0027');
  return new nunjucks.runtime.SafeString(json);
}

/** Flask 的 endpoint → URL 规则（用于模板层 url_for） */
const ROUTE_RULES = {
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
  download_apk: '/download/apk/{apk_id}',
  download_script: '/scripts/{script_id}/download',
  update_script: '/scripts/{script_id}/update',
  delete_script: '/scripts/{script_id}/delete',
  account_change_password: '/account/password',
  account_delete: '/account/delete',
  reply_message: '/guestbook/{msg_id}/reply',
  delete_message: '/guestbook/{msg_id}/delete',
  admin_upload_apk: '/admin/upload/apk',
  admin_set_latest_apk: '/admin/apk/{apk_id}/set-latest',
  admin_delete_apk: '/admin/apk/{apk_id}/delete',
  admin_upload_extension: '/admin/upload/extension',
  admin_delete_extension: '/admin/extension/{ext_id}/delete',
  admin_create_token: '/admin/tokens/create',
  admin_delete_token: '/admin/tokens/{token_id}/delete',
  admin_toggle_user_role: '/admin/users/{user_id}/role',
  admin_delete_user: '/admin/users/{user_id}/delete',
  api_check_username: '/api/v1/auth/check-username',
  api_account_activity: '/api/v1/account/activity',
  api_guestbook: '/api/v1/guestbook',
  api_admin_overview: '/api/v1/admin/overview',
  api_latest_apk: '/api/v1/latest-apk',
  api_apks: '/api/v1/apks',
  api_scripts: '/api/v1/scripts',
  api_script_inspect: '/api/v1/scripts/{script_id}/inspect',
  api_script_file: '/api/v1/scripts/{script_id}/file',
  api_extensions: '/api/v1/extensions',
  api_extension_detail: '/api/v1/extensions/{slug}',
  download_extension: '/extensions/{slug}/download',
  api_search: '/api/v1/search',
  favicon_svg: '/favicon.svg',
  robots_txt: '/robots.txt',
  sitemap_xml: '/sitemap.xml',
};

const EXTERNAL_ENDPOINTS = new Set([
  'download_extension',
  'api_extension_detail',
  'api_script_inspect',
  'api_script_file',
]);

function isKwargs(value) {
  return Boolean(value) && typeof value === 'object' && value.__keywords === true;
}

function splitValues(args) {
  const values = {};
  args.forEach((arg) => {
    if (isKwargs(arg)) {
      Object.keys(arg).forEach((key) => {
        if (key === '__keywords') return;
        values[key] = arg[key];
      });
    } else if (arg && typeof arg === 'object') {
      Object.keys(arg).forEach((key) => {
        values[key] = arg[key];
      });
    }
  });
  return values;
}

function buildOrigin(req) {
  const proto = req.protocol || 'http';
  const host = req.get('host') || `${req.hostname || 'localhost'}`;
  return `${proto}://${host}`;
}

function makeUrlFor(req) {
  const origin = buildOrigin(req);
  return function urlFor(endpoint, ...rawArgs) {
    const values = splitValues(rawArgs);
    const external = Boolean(values._external);
    delete values._external;
    delete values._anchor;

    let rule = ROUTE_RULES[endpoint];
    if (!rule) {
      if (!EXTERNAL_ENDPOINTS.has(endpoint)) rule = `/${String(endpoint)}`;
      else rule = `/${String(endpoint)}`;
    }

    const used = new Set();
    const pathValue = rule.replace(/\{([a-zA-Z0-9_]+)\}/g, (_match, key) => {
      used.add(key);
      const value = values[key];
      return encodeURIComponent(value === null || value === undefined ? '' : String(value));
    });

    const query = [];
    Object.keys(values).forEach((key) => {
      if (used.has(key)) return;
      const value = values[key];
      if (value === null || value === undefined) return;
      if (Array.isArray(value)) {
        value.forEach((item) => {
          if (item === null || item === undefined) return;
          query.push(`${encodeURIComponent(key)}=${encodeURIComponent(String(item))}`);
        });
        return;
      }
      query.push(`${encodeURIComponent(key)}=${encodeURIComponent(String(value))}`);
    });

    let url = pathValue;
    if (query.length) url += `?${query.join('&')}`;
    if (external) url = `${origin}${url}`;
    return url;
  };
}

function makeRequest(req, endpoint) {
  const origin = buildOrigin(req);
  const query = req.query || {};
  const args = {
    get(key) {
      const value = query[key];
      if (value === undefined) return null;
      if (Array.isArray(value)) return value.length ? value[0] : null;
      return value;
    },
    has(key) {
      return Object.prototype.hasOwnProperty.call(query, key);
    },
    toJSON() {
      return query;
    },
  };
  Object.keys(query).forEach((key) => {
    const value = query[key];
    args[key] = Array.isArray(value) ? value[0] : value;
  });
  return {
    endpoint: endpoint || null,
    path: req.path,
    method: req.method,
    args,
    url_root: `${origin}/`,
    base_url: `${origin}${req.path}`,
    host: req.get('host') || '',
    scheme: req.protocol || 'http',
  };
}

function createRenderer(templatesDir) {
  const env = new nunjucks.Environment(
    new nunjucks.FileSystemLoader(templatesDir, { noCache: false, watch: false }),
    { autoescape: true, throwOnUndefined: false, trimBlocks: false, lstripBlocks: false }
  );

  env.addFilter('fmt_size', formatSize);
  env.addFilter('fmt_time', formatTime);
  env.addFilter('tojson', tojsonFilter);
  env.addFilter('endswith', (value, suffix) =>
    String(value === null || value === undefined ? '' : value).endsWith(String(suffix))
  );
  env.addFilter('startswith', (value, prefix) =>
    String(value === null || value === undefined ? '' : value).startsWith(String(prefix))
  );

  function buildContext(req, data) {
    const ctx = Object.assign({}, data);
    ctx.request = makeRequest(req, req.routeEndpoint);
    ctx.session = req.session || {};
    ctx.csrf_token = req.csrfToken ? req.csrfToken() : '';
    ctx.me = req.currentUser || null;
    ctx.current_user = req.currentUser || null;
    ctx.max_upload_mb = req.maxUploadMb;
    ctx.get_flashed_messages = (withCategories) => {
      const messages = req.session.flashes || [];
      req.session.flashes = [];
      if (withCategories) return messages;
      return messages.map((item) => item[1]);
    };
    ctx.url_for = makeUrlFor(req);
    return ctx;
  }

  function injectPageMeta(html) {
    const titleMatch = html.match(/<title>([\s\S]*?)<\/title>/);
    const descMatch = html.match(/<meta name="description" content="([\s\S]*?)">/);
    const title = titleMatch ? titleMatch[1] : '';
    const desc = descMatch ? descMatch[1].trim() : '';
    return html
      .split('%%PAGE_TITLE%%').join(title)
      .split('%%PAGE_DESC%%').join(desc);
  }

  function renderPage(req, template, data) {
    const ctx = buildContext(req, data || {});
    const html = env.render(template, ctx);
    return injectPageMeta(html);
  }

  function compileAll(templateNames) {
    templateNames.forEach((name) => {
      env.getTemplate(name, true);
    });
  }

  return { env, renderPage, buildContext, compileAll, formatSize, formatTime };
}

module.exports = {
  createRenderer,
  formatSize,
  formatTime,
  tojsonFilter,
  ROUTE_RULES,
  makeUrlFor,
  makeRequest,
  templatesDir: path.join(__dirname, 'templates'),
};
