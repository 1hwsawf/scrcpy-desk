#!/bin/sh
set -eu
export NPM_CONFIG_REGISTRY='https://registry.npmjs.org/'
npm ci --registry='https://registry.npmjs.org/'
npm prune --omit=dev
node -e 'const fs=require("node:fs"); const path=require("node:path"); const nunjucks=require("nunjucks"); for (const name of fs.readdirSync("templates")) { if (name.endsWith(".html")) nunjucks.compile(fs.readFileSync(path.join("templates",name),"utf8")); }'
rm -rf dist
mkdir -p dist
cp run.sh server.js store.js archive.js render.js package.json package-lock.json dist/
cp -R templates dist/templates
cp -R node_modules dist/node_modules
chmod 755 dist/run.sh
for required in dist/run.sh dist/server.js dist/store.js dist/archive.js dist/render.js dist/templates/base.html dist/node_modules/express/package.json dist/node_modules/nunjucks/package.json dist/node_modules/multer/package.json dist/node_modules/yauzl/package.json; do
  if [ ! -f "$required" ]; then
    echo "Missing runtime file: $required" >&2
    exit 1
  fi
done
