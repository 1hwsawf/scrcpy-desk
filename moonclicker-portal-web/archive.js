'use strict';

const yauzl = require('yauzl');

const TEXT_PREVIEW_EXTS = new Set([
  '.lua', '.md', '.txt', '.json', '.yaml', '.yml', '.ini', '.toml',
  '.cfg', '.conf', '.xml', '.csv', '.sh', '.bat', '.py', '.js', '.ts',
  '.html', '.css', '.properties',
]);
const TEXT_PREVIEW_NAMES = new Set(['readme', 'license', 'changelog', 'manifest']);
const IMAGE_EXTS = new Set(['.png', '.jpg', '.jpeg', '.webp', '.bmp', '.gif', '.svg']);
const MAX_INSPECT_ENTRIES = 200;
const MAX_PREVIEW_BYTES = 24 * 1024;

function splitParts(name) {
  return String(name).split('/').filter((part) => part !== '');
}

function baseName(name) {
  const parts = splitParts(name);
  return parts.length ? parts[parts.length - 1] : String(name);
}

function extName(name) {
  const base = baseName(name);
  const idx = base.lastIndexOf('.');
  if (idx <= 0) return '';
  return base.slice(idx).toLowerCase();
}

function stemName(name) {
  const base = baseName(name);
  const idx = base.lastIndexOf('.');
  if (idx <= 0) return base.toLowerCase();
  return base.slice(0, idx).toLowerCase();
}

function isDirectoryEntry(entry) {
  return typeof entry.fileName === 'string' && entry.fileName.endsWith('/');
}

function openZip(filePath) {
  return new Promise((resolve, reject) => {
    yauzl.open(filePath, { lazyEntries: true, autoClose: false }, (err, zipfile) => {
      if (err) reject(err);
      else resolve(zipfile);
    });
  });
}

function collectEntries(zipfile) {
  return new Promise((resolve, reject) => {
    const entries = [];
    let settled = false;
    const done = (fn, value) => {
      if (settled) return;
      settled = true;
      zipfile.removeAllListeners('entry');
      zipfile.removeAllListeners('end');
      zipfile.removeAllListeners('error');
      fn(value);
    };
    zipfile.on('entry', (entry) => {
      entries.push(entry);
      zipfile.readEntry();
    });
    zipfile.on('end', () => done(resolve, entries));
    zipfile.on('error', (err) => done(reject, err));
    zipfile.readEntry();
  });
}

function closeQuietly(zipfile) {
  try {
    zipfile.close();
  } catch {
    /* ignore */
  }
}

// 对应 _is_safe_zip_member
function isSafeZipMember(name) {
  if (!name || name.startsWith('/') || name.includes('\\')) return false;
  const parts = splitParts(name);
  if (!parts.length || parts.includes('..')) return false;
  if (parts[0] === '__MACOSX' || parts[parts.length - 1] === '.DS_Store') return false;
  return true;
}

// 对应 _classify_zip_entry
function classifyZipEntry(name) {
  const ext = extName(name);
  const stem = stemName(name);
  if (ext === '.lua') return ['lua', true];
  if (ext === '.md' || ext === '.txt' || (!ext && TEXT_PREVIEW_NAMES.has(stem))) return ['doc', true];
  if (['.json', '.yaml', '.yml', '.ini', '.toml', '.cfg', '.conf', '.xml', '.properties'].includes(ext)) {
    return ['config', true];
  }
  if (IMAGE_EXTS.has(ext)) return ['image', false];
  if (TEXT_PREVIEW_EXTS.has(ext)) return ['code', true];
  return ['file', false];
}

// 对应 _pick_default_preview_path
function pickDefaultPreviewPath(files) {
  const previewables = files.filter((item) => item.previewable);
  if (!previewables.length) return null;

  const priority = (item) => {
    const nameLower = baseName(item.path).toLowerCase();
    const depth = splitParts(item.path).length;
    if (nameLower === 'readme.md' || nameLower === 'readme.txt' || nameLower === 'readme') return [0, depth, item.path.toLowerCase()];
    if (nameLower === 'main.lua' || nameLower === 'init.lua' || nameLower === 'index.lua') return [1, depth, item.path.toLowerCase()];
    if (extName(item.path) === '.lua') return [2, depth, item.path.toLowerCase()];
    if (item.kind === 'doc') return [3, depth, item.path.toLowerCase()];
    return [4, depth, item.path.toLowerCase()];
  };

  let best = previewables[0];
  let bestKey = priority(best);
  for (const item of previewables.slice(1)) {
    const key = priority(item);
    if (compareKeys(key, bestKey) < 0) {
      best = item;
      bestKey = key;
    }
  }
  return best.path;
}

function compareKeys(a, b) {
  for (let i = 0; i < 2; i += 1) {
    if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
  }
  if (a[2] === b[2]) return 0;
  return a[2] < b[2] ? -1 : 1;
}

// 对应 _read_zip_text_preview
function readZipTextPreviewFromEntries(zipfile, entries, memberName, maxBytes = MAX_PREVIEW_BYTES) {
  const entry = entries.find((item) => item.fileName === memberName);
  if (!entry) return Promise.resolve(null);
  if (isDirectoryEntry(entry)) {
    return Promise.resolve({
      path: memberName,
      isBinary: true,
      reason: 'directory',
      sizeBytes: 0,
      content: '',
      truncated: false,
    });
  }
  return new Promise((resolve, reject) => {
    zipfile.openReadStream(entry, (err, stream) => {
      if (err) {
        reject(err);
        return;
      }
      const chunks = [];
      let total = 0;
      let finished = false;
      const settle = (fn, value) => {
        if (finished) return;
        finished = true;
        stream.removeAllListeners('data');
        stream.removeAllListeners('end');
        stream.removeAllListeners('error');
        fn(value);
      };
      stream.on('data', (chunk) => {
        if (finished) return;
        const remaining = maxBytes + 1 - total;
        if (remaining <= 0) {
          stream.destroy();
          settle(resolve, finalize(Buffer.concat(chunks)));
          return;
        }
        chunks.push(chunk.length > remaining ? chunk.subarray(0, remaining) : chunk);
        total += chunk.length > remaining ? remaining : chunk.length;
        if (total >= maxBytes + 1) {
          stream.destroy();
          settle(resolve, finalize(Buffer.concat(chunks)));
        }
      });
      stream.on('end', () => settle(resolve, finalize(Buffer.concat(chunks))));
      stream.on('error', (streamErr) => settle(reject, streamErr));
    });
  });

  function finalize(rawBuffer) {
    const truncated = rawBuffer.length > maxBytes;
    const raw = truncated ? rawBuffer.subarray(0, maxBytes) : rawBuffer;
    const head = raw.subarray(0, 4096);
    if (head.includes(0x00)) {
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
      content: raw.toString('utf8'),
      truncated,
    };
  }
}

async function validateZipArchive(filePath) {
  let zipfile;
  try {
    zipfile = await openZip(filePath);
  } catch {
    return false;
  }
  try {
    const entries = await collectEntries(zipfile);
    if (!entries.length) return false;
    for (const entry of entries) {
      const name = entry.fileName;
      if (!name || name.startsWith('/') || splitParts(name).includes('..')) return false;
    }
    return true;
  } catch {
    return false;
  } finally {
    closeQuietly(zipfile);
  }
}

// 对应 _inspect_script_zip
async function inspectScriptZip(filePath) {
  const zipfile = await openZip(filePath);
  try {
    const entries = await collectEntries(zipfile);
    const allFiles = [];
    let luaCount = 0;
    let hasReadme = false;
    let totalUncompressed = 0;

    for (const entry of entries) {
      if (isDirectoryEntry(entry)) continue;
      const name = entry.fileName;
      if (!isSafeZipMember(name)) continue;
      const [kind, previewable] = classifyZipEntry(name);
      if (kind === 'lua') luaCount += 1;
      const baseLower = baseName(name).toLowerCase();
      if (baseLower === 'readme.md' || baseLower === 'readme.txt' || baseLower === 'readme') hasReadme = true;
      totalUncompressed += Math.max(0, entry.uncompressedSize || 0);
      allFiles.push({
        path: name,
        sizeBytes: entry.uncompressedSize || 0,
        kind,
        previewable,
      });
    }

    allFiles.sort((a, b) => {
      const al = a.path.toLowerCase();
      const bl = b.path.toLowerCase();
      if (al !== bl) return al < bl ? -1 : 1;
      if (a.path === b.path) return 0;
      return a.path < b.path ? -1 : 1;
    });

    const totalFiles = allFiles.length;
    const truncatedList = totalFiles > MAX_INSPECT_ENTRIES;
    const visibleFiles = allFiles.slice(0, MAX_INSPECT_ENTRIES);

    const defaultPath = pickDefaultPreviewPath(visibleFiles);
    const defaultPreview = defaultPath ? await readZipTextPreviewFromEntries(zipfile, entries, defaultPath) : null;

    return {
      totalFiles,
      luaCount,
      hasReadme,
      totalUncompressedBytes: totalUncompressed,
      truncatedList,
      files: visibleFiles,
      defaultPreview,
    };
  } finally {
    closeQuietly(zipfile);
  }
}

// 对应 /api/v1/scripts/<id>/file 中的读取逻辑，member 不存在时返回 null
async function readZipTextPreview(filePath, memberName, maxBytes = MAX_PREVIEW_BYTES) {
  const zipfile = await openZip(filePath);
  try {
    const entries = await collectEntries(zipfile);
    return await readZipTextPreviewFromEntries(zipfile, entries, memberName, maxBytes);
  } finally {
    closeQuietly(zipfile);
  }
}

module.exports = {
  TEXT_PREVIEW_EXTS,
  IMAGE_EXTS,
  MAX_INSPECT_ENTRIES,
  MAX_PREVIEW_BYTES,
  isSafeZipMember,
  classifyZipEntry,
  pickDefaultPreviewPath,
  readZipTextPreview,
  validateZipArchive,
  inspectScriptZip,
};
