#!/bin/sh
set -eu

export NPM_CONFIG_REGISTRY='https://registry.npmjs.org/'
npm ci --registry='https://registry.npmjs.org/'
npm prune --omit=dev

mkdir -p dist
cp run.sh server.js store.js views.js package.json package-lock.json dist/
cp -R node_modules dist/node_modules
cp -R public dist/public
chmod 755 dist/run.sh

[ -f dist/server.js ] || { echo "missing dist/server.js" >&2; exit 1; }
[ -f dist/views.js ] || { echo "missing dist/views.js" >&2; exit 1; }
[ -f dist/store.js ] || { echo "missing dist/store.js" >&2; exit 1; }
[ -f dist/public/style.css ] || { echo "missing dist/public/style.css" >&2; exit 1; }
[ -f dist/node_modules/express/package.json ] || { echo "missing express" >&2; exit 1; }
[ -f dist/node_modules/express-session/package.json ] || { echo "missing express-session" >&2; exit 1; }
[ -f dist/node_modules/multer/package.json ] || { echo "missing multer" >&2; exit 1; }
