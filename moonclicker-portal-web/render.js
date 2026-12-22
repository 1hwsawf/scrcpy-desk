'use strict';

const path = require('node:path');
const nunjucks = require('nunjucks');
const { publicUser } = require('./store');

const env = new nunjucks.Environment(new nunjucks.FileSystemLoader(path.join(__dirname, 'templates'), {
  noCache: true,
}), { autoescape: true, throwOnUndefined: false });

env.addFilter('fmt_size', (value) => {
  const size = Number(value) || 0;
  if (size < 1024) return `${size}\u00a0B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)}\u00a0KB`;
  return `${(size / (1024 * 1024)).toFixed(2)}\u00a0MB`;
});

env.addFilter('fmt_time', (value) => {
  const parts = new Intl.DateTimeFormat('zh-CN', {
    timeZone: 'Asia/Shanghai',
    year: 'numeric', month: '2-digit', day: '2-digit',
    hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
  }).formatToParts(new Date(Number(value) * 1000));
  const get = (type) => parts.find((part) => part.type === type)?.value || '';
  return `${get('year')}-${get('month')}-${get('day')} ${get('hour')}:${get('minute')}`;
});

env.addFilter('tojson', (value) => {
  const json = JSON.stringify(value === undefined ? null : value)
    .replace(/</g, '\\u003c').replace(/>/g, '\\u003e')
    .replace(/&/g, '\\u0026').replace(/'/g, '\\u0027');
  return new nunjucks.runtime.SafeString(json);
});

function requestRoot(req) {
  return `${req.protocol}://${req.get('host')}/`;
}

function urlFor(req, endpoint, values = {}) {
  const params = { ...values };
  const external = Boolean(params._external);
  delete params._external;
  delete params.__keywords;
  const id = (key) => encodeURIComponent(String(params[key]));
  let target;
  switch (endpoint) {
    case 'index': target = '/'; break;
    case 'releases': target = '/releases'; break;
    case 'scripts': target = '/scripts'; break;
    case 'extensions': target = '/extensions'; break;
    case 'guestbook': target = '/guestbook'; break;
    case 'admin': target = '/admin'; break;
    case 'account': target = '/account'; break;
    case 'login': target = '/login'; break;
    case 'register': target = '/register'; break;
    case 'logout': target = '/logout'; break;
    case 'account_change_password': target = '/account/password'; break;
    case 'account_delete': target = '/account/delete'; break;
    case 'download_latest_apk': target = '/download/latest'; break;
    case 'download_apk': target = `/download/apk/${id('apk_id')}`; break;
    case 'download_script': target = `/scripts/${id('script_id')}/download`; break;
    case 'update_script': target = `/scripts/${id('script_id')}/update`; break;
    case 'delete_script': target = `/scripts/${id('script_id')}/delete`; break;
    case 'download_extension': target = `/api/v1/extensions/${id('slug')}/download`; break;
    case 'delete_message': target = `/guestbook/${id('msg_id')}/delete`; break;
    case 'admin_upload_apk': target = '/admin/upload/apk'; break;
    case 'admin_set_latest_apk': target = `/admin/apk/${id('apk_id')}/set-latest`; break;
    case 'admin_delete_apk': target = `/admin/apk/${id('apk_id')}/delete`; break;
    case 'admin_upload_extension': target = '/admin/upload/extension'; break;
    case 'admin_delete_extension': target = `/admin/extension/${id('ext_id')}/delete`; break;
    case 'admin_create_token': target = '/admin/tokens/create'; break;
    case 'admin_delete_token': target = `/admin/tokens/${id('token_id')}/delete`; break;
    case 'admin_toggle_user_role': target = `/admin/users/${id('user_id')}/role`; break;
    case 'admin_delete_user': target = `/admin/users/${id('user_id')}/delete`; break;
    case 'api_latest_apk': target = '/api/v1/latest-apk'; break;
    case 'api_apks': target = '/api/v1/apks'; break;
    case 'api_scripts': target = '/api/v1/scripts'; break;
    case 'api_script_inspect': target = `/api/v1/scripts/${id('script_id')}/inspect`; break;
    case 'api_script_file': target = `/api/v1/scripts/${id('script_id')}/file`; break;
    case 'api_extensions': target = '/api/v1/extensions'; break;
    case 'api_extension_detail': target = `/api/v1/extensions/${id('slug')}`; break;
    case 'api_search': target = '/api/v1/search'; break;
    case 'api_admin_upload': target = '/api/v1/admin/upload'; break;
    default: throw new Error(`Unknown endpoint: ${endpoint}`);
  }
  const pathKeys = new Set(['apk_id', 'script_id', 'ext_id', 'msg_id', 'token_id', 'user_id', 'slug']);
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (pathKeys.has(key) || value === null || value === undefined || value === '') continue;
    query.append(key, String(value));
  }
  const suffix = query.toString();
  const relative = `${target}${suffix ? `?${suffix}` : ''}`;
  return external ? `${requestRoot(req).replace(/\/$/, '')}${relative}` : relative;
}

function endpointFromPath(urlPath) {
  if (urlPath === '/') return 'index';
  if (urlPath === '/releases') return 'releases';
  if (urlPath === '/scripts') return 'scripts';
  if (urlPath === '/extensions') return 'extensions';
  if (urlPath === '/guestbook') return 'guestbook';
  if (urlPath === '/admin') return 'admin';
  if (urlPath === '/account') return 'account';
  return '';
}

function renderPage(req, res, view, data = {}, status = 200) {
  const flashes = req.session.flashes || [];
  req.session.flashes = [];
  const query = {
    get(key) {
      const value = req.query[key];
      return Array.isArray(value) ? value[0] : (value ?? '');
    },
  };
  const html = env.render(view, {
    ...data,
    me: publicUser(req.user),
    csrf_token: req.csrfToken,
    max_upload_mb: req.app.locals.maxUploadMb,
    request: {
      endpoint: endpointFromPath(req.path),
      args: query,
      url_root: requestRoot(req),
    },
    url_for: (endpoint, values) => urlFor(req, endpoint, values),
    get_flashed_messages: () => flashes,
  });
  res.status(status).type('html').send(html);
}

module.exports = { renderPage, requestRoot, urlFor };
