'use strict';

const path = require('node:path').posix;
const yauzl = require('yauzl');

const MAX_INSPECT_ENTRIES = 200;
const MAX_PREVIEW_BYTES = 24 * 1024;
const TEXT_EXTENSIONS = new Set([
  '.lua', '.md', '.txt', '.json', '.yaml', '.yml', '.ini', '.toml', '.cfg',
  '.conf', '.xml', '.csv', '.sh', '.bat', '.py', '.js', '.ts', '.html', '.css', '.properties',
]);
const TEXT_NAMES = new Set(['readme', 'license', 'changelog', 'manifest']);
const IMAGE_EXTENSIONS = new Set(['.png', '.jpg', '.jpeg', '.webp', '.bmp', '.gif', '.svg']);

function openZip(filePath) {
  return new Promise((resolve, reject) => {
    yauzl.open(filePath, { lazyEntries: true, autoClose: true }, (error, zipFile) => {
      if (error) reject(error);
      else resolve(zipFile);
    });
  });
}

function isSafeZipMember(name) {
  if (!name || name.startsWith('/') || name.includes('\\')) return false;
  const parts = path.normalize(name).split('/');
  return !parts.includes('..') && parts[0] !== '__MACOSX' && parts.at(-1) !== '.DS_Store';
}

function classifyEntry(name) {
  const ext = path.extname(name).toLowerCase();
  const stem = path.basename(name, ext).toLowerCase();
  if (ext === '.lua') return { kind: 'lua', previewable: true };
  if (ext === '.md' || ext === '.txt' || (!ext && TEXT_NAMES.has(stem))) return { kind: 'doc', previewable: true };
  if (['.json', '.yaml', '.yml', '.ini', '.toml', '.cfg', '.conf', '.xml', '.properties'].includes(ext)) {
    return { kind: 'config', previewable: true };
  }
  if (IMAGE_EXTENSIONS.has(ext)) return { kind: 'image', previewable: false };
  if (TEXT_EXTENSIONS.has(ext)) return { kind: 'code', previewable: true };
  return { kind: 'file', previewable: false };
}

async function validateZipArchive(filePath, { requireSafePaths = true, allowEmpty = false } = {}) {
  let zipFile;
  try {
    zipFile = await openZip(filePath);
    return await new Promise((resolve) => {
      let count = 0;
      let valid = true;
      let settled = false;
      const finish = (value) => {
        if (settled) return;
        settled = true;
        try { zipFile.close(); } catch {}
        resolve(value);
      };
      zipFile.on('error', () => finish(false));
      zipFile.on('entry', (entry) => {
        count += 1;
        const parts = String(entry.fileName).split('/');
        if (requireSafePaths && (entry.fileName.startsWith('/') || parts.includes('..'))) valid = false;
        zipFile.readEntry();
      });
      zipFile.on('end', () => finish(valid && (allowEmpty || count > 0)));
      zipFile.readEntry();
    });
  } catch {
    if (zipFile) try { zipFile.close(); } catch {}
    return false;
  }
}

function findEntry(zipFile, memberName) {
  return new Promise((resolve, reject) => {
    let found = null;
    zipFile.on('error', reject);
    zipFile.on('entry', (entry) => {
      if (entry.fileName === memberName) {
        found = entry;
        resolve(entry);
        return;
      }
      zipFile.readEntry();
    });
    zipFile.on('end', () => resolve(found));
    zipFile.readEntry();
  });
}

async function readZipTextPreview(filePath, memberName, maxBytes = MAX_PREVIEW_BYTES) {
  const zipFile = await openZip(filePath);
  try {
    const entry = await findEntry(zipFile, memberName);
    if (!entry) return null;
    if (entry.fileName.endsWith('/')) {
      return { path: memberName, isBinary: true, reason: 'directory', sizeBytes: 0, content: '', truncated: false };
    }
    const stream = await new Promise((resolve, reject) => {
      zipFile.openReadStream(entry, (error, value) => error ? reject(error) : resolve(value));
    });
    const chunks = [];
    let length = 0;
    await new Promise((resolve, reject) => {
      let finished = false;
      const done = (error) => {
        if (finished) return;
        finished = true;
        if (error) reject(error); else resolve();
      };
      stream.on('data', (chunk) => {
        const remaining = maxBytes + 1 - length;
        if (remaining <= 0) return;
        chunks.push(chunk.subarray(0, remaining));
        length += Math.min(chunk.length, remaining);
        if (length > maxBytes) {
          stream.removeAllListeners('end');
          stream.destroy();
          done();
        }
      });
      stream.on('end', () => done());
      stream.on('error', done);
    });
    const raw = Buffer.concat(chunks, length);
    const truncated = raw.length > maxBytes;
    const visible = raw.subarray(0, maxBytes);
    if (visible.subarray(0, 4096).includes(0)) {
      return {
        path: memberName,
        isBinary: true,
        reason: 'binary_content',
        sizeBytes: entry.uncompressedSize,
        content: '',
        truncated: false,
      };
    }
    return {
      path: memberName,
      isBinary: false,
      sizeBytes: entry.uncompressedSize,
      content: visible.toString('utf8'),
      truncated,
    };
  } finally {
    try { zipFile.close(); } catch {}
  }
}

function pickDefaultPreviewPath(files) {
  const candidates = files.filter((file) => file.previewable);
  const priority = (item) => {
    const name = path.basename(item.path).toLowerCase();
    const depth = item.path.split('/').length;
    if (['readme.md', 'readme.txt', 'readme'].includes(name)) return [0, depth, item.path.toLowerCase()];
    if (['main.lua', 'init.lua', 'index.lua'].includes(name)) return [1, depth, item.path.toLowerCase()];
    if (path.extname(name) === '.lua') return [2, depth, item.path.toLowerCase()];
    if (item.kind === 'doc') return [3, depth, item.path.toLowerCase()];
    return [4, depth, item.path.toLowerCase()];
  };
  candidates.sort((a, b) => {
    const pa = priority(a);
    const pb = priority(b);
    return pa[0] - pb[0] || pa[1] - pb[1] || pa[2].localeCompare(pb[2]);
  });
  return candidates[0]?.path || null;
}

async function inspectScriptZip(filePath) {
  const zipFile = await openZip(filePath);
  const allFiles = [];
  let luaCount = 0;
  let hasReadme = false;
  let totalUncompressedBytes = 0;
  try {
    await new Promise((resolve, reject) => {
      zipFile.on('error', reject);
      zipFile.on('entry', (entry) => {
        const name = entry.fileName;
        if (!name.endsWith('/') && isSafeZipMember(name)) {
          const { kind, previewable } = classifyEntry(name);
          if (kind === 'lua') luaCount += 1;
          if (['readme.md', 'readme.txt', 'readme'].includes(path.basename(name).toLowerCase())) hasReadme = true;
          totalUncompressedBytes += Math.max(0, entry.uncompressedSize);
          allFiles.push({ path: name, sizeBytes: entry.uncompressedSize, kind, previewable });
        }
        zipFile.readEntry();
      });
      zipFile.on('end', resolve);
      zipFile.readEntry();
    });
  } finally {
    try { zipFile.close(); } catch {}
  }

  allFiles.sort((a, b) => a.path.toLowerCase().localeCompare(b.path.toLowerCase()) || a.path.localeCompare(b.path));
  const visibleFiles = allFiles.slice(0, MAX_INSPECT_ENTRIES);
  const defaultPath = pickDefaultPreviewPath(visibleFiles);
  const defaultPreview = defaultPath ? await readZipTextPreview(filePath, defaultPath) : null;
  return {
    totalFiles: allFiles.length,
    luaCount,
    hasReadme,
    totalUncompressedBytes,
    truncatedList: allFiles.length > MAX_INSPECT_ENTRIES,
    files: visibleFiles,
    defaultPreview,
  };
}

module.exports = {
  classifyEntry,
  inspectScriptZip,
  isSafeZipMember,
  readZipTextPreview,
  validateZipArchive,
};
