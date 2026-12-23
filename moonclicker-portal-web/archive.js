'use strict';

const yauzl = require('yauzl');

/**
 * ZIP 相关逻辑：复刻 app.py 中的
 * validate_zip_archive / _is_safe_zip_member / _classify_zip_entry /
 * _read_zip_text_preview / _pick_default_preview_path / _inspect_script_zip
 */

const TEXT_PREVIEW_EXTS = new Set([
  '.lua', '.md', '.txt', '.json', '.yaml', '.yml', '.ini', '.toml',
  '.cfg', '.conf', '.xml', '.csv', '.sh', '.bat', '.py', '.js', '.ts',
  '.html', '.css', '.properties',
]);
const TEXT_PREVIEW_NAMES = new Set(['readme', 'license', 'changelog', 'manifest']);
const IMAGE_EXTS = new Set(['.png', '.jpg', '.jpeg', '.webp', '.bmp', '.gif', '.svg']);
const MAX_INSPECT_ENTRIES = 200;
const MAX_PREVIEW_BYTES = 24 * 1024;

function openZip(zipPath) {
  return new Promise((resolve, reject) => {
    yauzl.open(zipPath, { lazyEntries: true, autoClose: false }, (err, zipfile) => {
      if (err) return reject(err);
      // 避免后续 'error' 事件无人监听导致进程崩溃
      zipfile.on('error', () => {});
      resolve(zipfile);
    });
  });
}

function collectEntries(zipfile) {
  return new Promise((resolve, reject) => {
    const entries = [];
    let settled = false;
    const done = (fn, arg) => {
      if (settled) return;
      settled = true;
      fn(arg);
    };
    zipfile.on('error', (err) => done(reject, err));
    zipfile.on('end', () => done(resolve, entries));
    zipfile.on('entry', (entry) => {
      entries.push({
        name: entry.fileName,
        size: entry.uncompressedSize,
        isDir: /\/$/.test(entry.fileName),
        entry,
      });
      zipfile.readEntry();
    });
    zipfile.readEntry();
  });
}

/** Python pathlib.Path(name).parts 的等价实现 */
function pathParts(name) {
  return String(name || '')
    .split('/')
    .filter((part) => part !== '' && part !== '.');
}

/** basename / ext / stem，尽量贴近 pathlib 语义 */
function splitName(name) {
  const normalized = String(name || '');
  const segments = normalized.split('/');
  const base = segments.length ? segments[segments.length - 1] : '';
  const idx = base.lastIndexOf('.');
  let ext = '';
  let stem = base;
  if (idx > 0) {
    ext = base.slice(idx).toLowerCase();
    stem = base.slice(0, idx);
    if (ext === '.') {
      ext = '';
      stem = base;
    }
  }
  return { base, ext, stem, stemLower: stem.toLowerCase(), baseLower: base.toLowerCase() };
}

function isSafeZipMember(name) {
  if (!name || name.startsWith('/') || name.includes('\\')) return false;
  const parts = pathParts(name);
  if (!parts.length || parts.includes('..')) return false;
  if (parts[0] === '__MACOSX' || parts[parts.length - 1] === '.DS_Store') return false;
  return true;
}

function classifyZipEntry(name) {
  const { ext, stemLower } = splitName(name);
  if (ext === '.lua') return ['lua', true];
  if (ext === '.md' || ext === '.txt' || (!ext && TEXT_PREVIEW_NAMES.has(stemLower))) return ['doc', true];
  if (['.json', '.yaml', '.yml', '.ini', '.toml', '.cfg', '.conf', '.xml', '.properties'].includes(ext)) {
    return ['config', true];
  }
  if (IMAGE_EXTS.has(ext)) return ['image', false];
  if (TEXT_PREVIEW_EXTS.has(ext)) return ['code', true];
  return ['file', false];
}

function readPartial(zipfile, entry, maxBytes) {
  return new Promise((resolve, reject) => {
    zipfile.openReadStream(entry, (err, stream) => {
      if (err) return reject(err);
      const chunks = [];
      let total = 0;
      let done = false;
      const finish = () => {
        if (done) return;
        done = true;
        resolve(Buffer.concat(chunks));
      };
      stream.on('data', (chunk) => {
        if (done) return;
        const allowed = maxBytes + 1 - total;
        if (chunk.length >= allowed) {
          if (allowed > 0) {
            chunks.push(chunk.subarray(0, allowed));
            total += allowed;
          }
          try {
            stream.destroy();
          } catch (_e) {
            /* ignore */
          }
          finish();
        } else {
          chunks.push(chunk);
          total += chunk.length;
        }
      });
      stream.on('end', finish);
      stream.on('error', (streamErr) => {
        if (done) return;
        done = true;
        reject(streamErr);
      });
    });
  });
}

/** 等价于 _read_zip_text_preview；entries 为 collectEntries 的结果 */
async function readZipTextPreview(zipfile, entries, memberName, maxBytes = MAX_PREVIEW_BYTES) {
  const found = entries.find((item) => item.name === memberName);
  if (!found) {
    const error = new Error('member_not_found');
    error.code = 'MEMBER_NOT_FOUND';
    throw error;
  }
  if (found.isDir) {
    return { path: memberName, isBinary: true, reason: 'directory', sizeBytes: 0, content: '', truncated: false };
  }
  let raw = await readPartial(zipfile, found.entry, maxBytes);
  const truncated = raw.length > maxBytes;
  if (truncated) raw = raw.subarray(0, maxBytes);
  const head = raw.subarray(0, 4096);
  if (head.includes(0)) {
    return {
      path: memberName,
      isBinary: true,
      reason: 'binary_content',
      sizeBytes: found.size,
      content: '',
      truncated: false,
    };
  }
  return {
    path: memberName,
    isBinary: false,
    sizeBytes: found.size,
    content: raw.toString('utf8'),
    truncated,
  };
}

function pickDefaultPreviewPath(files) {
  const previewables = files.filter((f) => f.previewable);
  if (!previewables.length) return null;

  const priorityOf = (item) => {
    const { baseLower, ext } = splitName(item.path);
    const depth = pathParts(item.path).length;
    if (baseLower === 'readme.md' || baseLower === 'readme.txt' || baseLower === 'readme') {
      return [0, depth, item.path.toLowerCase()];
    }
    if (baseLower === 'main.lua' || baseLower === 'init.lua' || baseLower === 'index.lua') {
      return [1, depth, item.path.toLowerCase()];
    }
    if (ext === '.lua') return [2, depth, item.path.toLowerCase()];
    if (item.kind === 'doc') return [3, depth, item.path.toLowerCase()];
    return [4, depth, item.path.toLowerCase()];
  };

  let best = null;
  let bestKey = null;
  previewables.forEach((item) => {
    const key = priorityOf(item);
    if (
      bestKey === null ||
      key[0] < bestKey[0] ||
      (key[0] === bestKey[0] && key[1] < bestKey[1]) ||
      (key[0] === bestKey[0] && key[1] === bestKey[1] && key[2] < bestKey[2])
    ) {
      best = item;
      bestKey = key;
    }
  });
  return best ? best.path : null;
}

/** 等价于 _inspect_script_zip */
async function inspectScriptZip(zipPath) {
  const zipfile = await openZip(zipPath);
  try {
    const entries = await collectEntries(zipfile);

    const allFiles = [];
    let luaCount = 0;
    let hasReadme = false;
    let totalUncompressed = 0;

    entries.forEach((item) => {
      if (item.isDir) return;
      const name = item.name;
      if (!isSafeZipMember(name)) return;
      const [kind, previewable] = classifyZipEntry(name);
      if (kind === 'lua') luaCount += 1;
      const baseLower = splitName(name).baseLower;
      if (baseLower === 'readme.md' || baseLower === 'readme.txt' || baseLower === 'readme') {
        hasReadme = true;
      }
      totalUncompressed += Math.max(0, item.size || 0);
      allFiles.push({ path: name, sizeBytes: item.size, kind, previewable });
    });

    allFiles.sort((a, b) => {
      const la = a.path.toLowerCase();
      const lb = b.path.toLowerCase();
      if (la !== lb) return la < lb ? -1 : 1;
      if (a.path === b.path) return 0;
      return a.path < b.path ? -1 : 1;
    });

    const totalFiles = allFiles.length;
    const truncatedList = totalFiles > MAX_INSPECT_ENTRIES;
    const visibleFiles = allFiles.slice(0, MAX_INSPECT_ENTRIES);

    const defaultPath = pickDefaultPreviewPath(visibleFiles);
    const defaultPreview = defaultPath
      ? await readZipTextPreview(zipfile, entries, defaultPath)
      : null;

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
    try {
      zipfile.close();
    } catch (_e) {
      /* ignore */
    }
  }
}

/** 等价于 zipfile.is_zipfile */
function isZipFile(filePath) {
  return new Promise((resolve) => {
    yauzl.open(filePath, { lazyEntries: true, autoClose: false }, (err, zipfile) => {
      if (err) return resolve(false);
      let settled = false;
      const finish = (value) => {
        if (settled) return;
        settled = true;
        try {
          zipfile.close();
        } catch (_e) {
          /* ignore */
        }
        resolve(value);
      };
      zipfile.on('error', () => finish(false));
      zipfile.on('entry', () => finish(true));
      zipfile.on('end', () => finish(true));
      zipfile.readEntry();
    });
  });
}

/** 等价于 validate_zip_archive */
async function validateZipArchive(filePath) {
  if (!(await isZipFile(filePath))) return false;
  const zipfile = await openZip(filePath);
  try {
    const entries = await collectEntries(zipfile);
    if (!entries.length) return false;
    for (const item of entries) {
      const name = item.name;
      if (name.startsWith('/')) return false;
      if (pathParts(name).includes('..')) return false;
    }
    return true;
  } catch (_e) {
    return false;
  } finally {
    try {
      zipfile.close();
    } catch (_e) {
      /* ignore */
    }
  }
}

/** 读取脚本压缩包内单个文件（/api/v1/scripts/<id>/file） */
async function readScriptMember(zipPath, memberPath, maxBytes = MAX_PREVIEW_BYTES) {
  const zipfile = await openZip(zipPath);
  try {
    const entries = await collectEntries(zipfile);
    return await readZipTextPreview(zipfile, entries, memberPath, maxBytes);
  } finally {
    try {
      zipfile.close();
    } catch (_e) {
      /* ignore */
    }
  }
}

module.exports = {
  MAX_PREVIEW_BYTES,
  MAX_INSPECT_ENTRIES,
  isSafeZipMember,
  classifyZipEntry,
  pickDefaultPreviewPath,
  readZipTextPreview,
  inspectScriptZip,
  isZipFile,
  validateZipArchive,
  readScriptMember,
};
