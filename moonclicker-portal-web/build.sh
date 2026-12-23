#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT"

export NPM_CONFIG_REGISTRY="https://registry.npmjs.org/"

echo "==> npm ci"
npm ci --no-audit --no-fund

echo "==> npm prune --omit=dev"
npm prune --omit=dev --no-audit --no-fund

echo "==> 模板编译校验"
node - <<'NODE'
const fs = require('node:fs');
const path = require('node:path');
const nunjucks = require('nunjucks');

const dir = path.join(process.cwd(), 'templates');
const env = new nunjucks.Environment(new nunjucks.FileSystemLoader(dir), {
  autoescape: true,
  throwOnUndefined: false,
});
env.addGlobal('url_for', () => '/');
env.addGlobal('get_flashed_messages', () => []);
env.addGlobal('csrf_token', 'x');
env.addGlobal('me', null);
env.addGlobal('max_upload_mb', 200);
env.addGlobal('request', {
  endpoint: 'index',
  args: { get: () => '' },
  url_root: 'http://127.0.0.1/',
  base_url: 'http://127.0.0.1/',
});
env.addFilter('fmt_size', (v) => String(v));
env.addFilter('fmt_time', (v) => String(v));
env.addFilter('fmt_gb_text', (v) => String(v));
env.addFilter('tojson', (v) => JSON.stringify(v));

let failed = 0;
const files = fs.readdirSync(dir).filter((f) => f.endsWith('.html')).sort();
for (const file of files) {
  try {
    env.getTemplate(file);
    console.log('  ok   ' + file);
  } catch (err) {
    failed += 1;
    console.error('  FAIL ' + file + ': ' + err.message);
  }
}
console.log(`  模板总数 ${files.length}，失败 ${failed}`);
if (failed > 0) process.exit(1);
NODE

echo "==> 重建 dist/"
rm -rf dist
mkdir -p dist
cp -R server.js store.js archive.js render.js package.json package-lock.json run.sh templates dist/
cp -R node_modules dist/node_modules
chmod 755 dist/run.sh

echo "==> 校验产物"
REQUIRED="
dist/run.sh
dist/server.js
dist/store.js
dist/archive.js
dist/render.js
dist/package.json
dist/package-lock.json
dist/templates/base.html
dist/templates/error.html
dist/node_modules/express/package.json
dist/node_modules/nunjucks/package.json
dist/node_modules/multer/package.json
dist/node_modules/yauzl/package.json
"
for file in $REQUIRED; do
  if [ ! -e "$file" ]; then
    echo "缺少产物：$file" >&2
    exit 1
  fi
done

echo "build ok → $ROOT/dist"
