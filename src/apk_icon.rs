use std::io::Read;
use std::path::Path;

use flate2::read::DeflateDecoder;

use crate::adb::{icon_cache_file, load_cached_icon_rgba, make_silent_command, shell_quote};

#[derive(Debug, Clone)]
pub struct RemoteZipEntry {
    pub name: String,
    pub method: u16,
    pub comp_size: u32,
    pub uncomp_size: u32,
    pub local_header_offset: u32,
}

/// Extracts an app's real launcher icon from its installed APK(s) on the phone and caches it on PC disk.
/// Handles:
/// - Split AAB APKs (`base.apk` + `split_config.xxxhdpi.apk` / `xxhdpi.apk` / ...)
/// - Huge 200MB–400MB APKs (WeChat, Douyin, QQ, 红果免费短剧, Bilibili) via fast remote `dd` byte-range reads!
/// - Obfuscated AndResGuard/R8 resource names via binary `AndroidManifest.xml` (AXML) + `resources.arsc` resolution!
/// - Adaptive icons (`ic_launcher.xml` -> `<foreground>` drawable resolution)
pub fn extract_and_cache_app_icon(
    adb_path: &Path,
    serial: &str,
    package: &str,
    cache_dir: &Path,
) -> Result<(usize, usize, Vec<u8>), String> {
    let _ = std::fs::create_dir_all(cache_dir);
    let cache_path = icon_cache_file(cache_dir, package);
    if let Some(hit) = load_cached_icon_rgba(cache_dir, package) {
        return Ok(hit);
    }

    let pm_out = run_adb_text(adb_path, &["-s", serial, "shell", "pm", "path", package])?;
    let mut apk_paths: Vec<String> = pm_out
        .lines()
        .filter_map(|l| l.trim().strip_prefix("package:").map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();
    if apk_paths.is_empty() {
        return Err("未找到安装包路径".to_string());
    }

    // Sort APKs: density split APKs first (highest dpi -> lowest), then base.apk, then others.
    apk_paths.sort_by_key(|p| apk_priority(p));

    // Read Central Directory of each relevant APK (skipping pure native-lib splits like arm64_v8a or language splits)
    let mut indexed_apks: Vec<(String, Vec<RemoteZipEntry>)> = Vec::new();
    for apk in &apk_paths {
        let lower = apk.to_ascii_lowercase();
        if lower.contains("arm64")
            || lower.contains("armeabi")
            || lower.contains("x86")
            || lower.contains("split_config.zh")
            || lower.contains("split_config.en")
        {
            continue;
        }
        if let Ok(entries) = read_remote_zip_central_dir(adb_path, serial, apk) {
            indexed_apks.push((apk.clone(), entries));
        }
    }

    if indexed_apks.is_empty() {
        return Err("无法读取 APK 索引".to_string());
    }

    // ─── TIER 1: Exact AndroidManifest.xml (AXML) + ALL Split APKs' resources.arsc ────
    // Handles Google Play App Bundles (Chrome, DeepL, Gboard, Gemini) where raster icons live
    // in `split_config.xxhdpi.apk/resources.arsc` as well as AndResGuard/R8 obfuscated APKs!
    if let Some((base_apk, base_entries)) = indexed_apks
        .iter()
        .find(|(p, _)| p.ends_with("base.apk"))
        .or_else(|| indexed_apks.first())
    {
        if let Some(manifest_entry) = base_entries.iter().find(|e| e.name == "AndroidManifest.xml") {
            if let Ok(axml_bytes) = read_remote_zip_entry(adb_path, serial, base_apk, manifest_entry) {
                let icon_ids = parse_axml_icon_res_ids(&axml_bytes);
                if !icon_ids.is_empty() {
                    // Load resources.arsc from density splits FIRST (small & hold high-dpi rasters),
                    // then base.apk (up to 32MB for large Google apps like Chrome).
                    let mut arsc_blobs: Vec<Vec<u8>> = Vec::new();
                    for (apk_p, entries) in &indexed_apks {
                        if let Some(arsc_entry) = entries
                            .iter()
                            .find(|e| e.name == "resources.arsc" && e.comp_size <= 32 * 1024 * 1024)
                        {
                            if let Ok(bytes) = read_remote_zip_entry(adb_path, serial, apk_p, arsc_entry) {
                                arsc_blobs.push(bytes);
                            }
                        }
                    }

                    let mut candidate_paths = Vec::new();
                    for arsc_bytes in &arsc_blobs {
                        for id in &icon_ids {
                            candidate_paths.extend(resolve_arsc_res_paths(arsc_bytes, *id));
                        }
                    }

                    // If any resolved path is an Adaptive Icon XML, resolve its foreground/drawable IDs across all splits too!
                    let xml_paths: Vec<String> = candidate_paths
                        .iter()
                        .filter(|p| p.to_ascii_lowercase().ends_with(".xml"))
                        .cloned()
                        .collect();
                    for xml_p in xml_paths.iter().take(4) {
                        if let Some((apk_p, ent)) = find_entry_across(&indexed_apks, xml_p) {
                            if ent.comp_size <= 64 * 1024 {
                                if let Ok(xml_raw) =
                                    read_remote_zip_entry(adb_path, serial, apk_p, ent)
                                {
                                    for sub_id in parse_adaptive_icon_drawable_ids(&xml_raw) {
                                        for arsc_bytes in &arsc_blobs {
                                            candidate_paths
                                                .extend(resolve_arsc_res_paths(arsc_bytes, sub_id));
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Rank raster candidates (prefer highest density / largest size)
                    let mut raster_matches: Vec<(i32, &str, &RemoteZipEntry)> = Vec::new();
                    for cpath in &candidate_paths {
                        let lower = cpath.to_ascii_lowercase();
                        if !(lower.ends_with(".png")
                            || lower.ends_with(".webp")
                            || lower.ends_with(".jpg"))
                            || lower.ends_with(".9.png")
                        {
                            continue;
                        }
                        if let Some((apk_p, ent)) = find_entry_across(&indexed_apks, cpath) {
                            let mut score = density_score(&lower) * 10;
                            if apk_p.to_ascii_lowercase().contains("xxxhdpi") {
                                score += 60;
                            } else if apk_p.to_ascii_lowercase().contains("xxhdpi") {
                                score += 45;
                            }
                            if lower.contains("round") {
                                score += 15;
                            }
                            if lower.contains("foreground") {
                                score -= 5;
                            }
                            score += (ent.uncomp_size.min(200_000) / 1000) as i32;
                            raster_matches.push((score, apk_p, ent));
                        }
                    }
                    raster_matches.sort_by(|a, b| b.0.cmp(&a.0));

                    for (_, apk_p, ent) in raster_matches.into_iter().take(6) {
                        if let Ok(raw) = read_remote_zip_entry(adb_path, serial, apk_p, ent) {
                            if let Ok(img) = image::load_from_memory(&raw) {
                                if img.width() >= 32 && img.height() >= 32 {
                                    return save_resized_icon(&img, &cache_path);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // ─── TIER 2: Broad Heuristic Launcher Icon Scan across ALL APKs ─────────────
    let mut scored: Vec<(i32, &str, &RemoteZipEntry)> = Vec::new();
    for (apk_p, entries) in &indexed_apks {
        for ent in entries {
            if ent.comp_size == 0 || ent.comp_size > 1_500_000 {
                continue;
            }
            if let Some(sc) = score_apk_icon_entry(&ent.name) {
                scored.push((sc, apk_p.as_str(), ent));
            }
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, apk_p, ent) in scored.into_iter().take(5) {
        if let Ok(raw) = read_remote_zip_entry(adb_path, serial, apk_p, ent) {
            if let Ok(img) = image::load_from_memory(&raw) {
                if img.width() >= 32 && img.height() >= 32 {
                    return save_resized_icon(&img, &cache_path);
                }
            }
        }
    }

    // ─── TIER 3: Fallback for heavily obfuscated / aapt2-shortened APKs ─────────
    let mut fallback: Vec<(i32, &str, &RemoteZipEntry)> = Vec::new();
    for (apk_p, entries) in &indexed_apks {
        let is_dpi_split = apk_p.to_ascii_lowercase().contains("dpi");
        for ent in entries {
            let lower = ent.name.to_ascii_lowercase();
            if !(lower.ends_with(".png") || lower.ends_with(".webp")) || lower.ends_with(".9.png") {
                continue;
            }
            if (lower.contains("mipmap") || (is_dpi_split && lower.starts_with("res/")))
                && ent.comp_size >= 1500
                && ent.comp_size <= 250_000
            {
                let sc = density_score(&lower) * 10 + (ent.comp_size / 1024) as i32;
                fallback.push((sc, apk_p.as_str(), ent));
            }
        }
    }
    fallback.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, apk_p, ent) in fallback.into_iter().take(6) {
        if let Ok(raw) = read_remote_zip_entry(adb_path, serial, apk_p, ent) {
            if let Ok(img) = image::load_from_memory(&raw) {
                let (w, h) = (img.width(), img.height());
                if w >= 48 && h >= 48 && w.abs_diff(h) <= 16 {
                    return save_resized_icon(&img, &cache_path);
                }
            }
        }
    }

    Err("未能在 APK 中找到有效启动图标".to_string())
}

fn apk_priority(path: &str) -> u8 {
    let lower = path.to_ascii_lowercase();
    if lower.contains("xxxhdpi") {
        0
    } else if lower.contains("xxhdpi") {
        1
    } else if lower.contains("xhdpi") {
        2
    } else if lower.contains("hdpi") {
        3
    } else if lower.ends_with("base.apk") {
        4
    } else {
        5
    }
}

fn density_score(lower: &str) -> i32 {
    if lower.contains("xxxhdpi") {
        50
    } else if lower.contains("xxhdpi") {
        40
    } else if lower.contains("xhdpi") {
        30
    } else if lower.contains("hdpi") {
        20
    } else if lower.contains("mdpi") {
        10
    } else {
        15
    }
}

fn find_entry_across<'a>(
    apks: &'a [(String, Vec<RemoteZipEntry>)],
    target_path: &str,
) -> Option<(&'a str, &'a RemoteZipEntry)> {
    for (apk_p, entries) in apks {
        if let Some(ent) = entries.iter().find(|e| e.name == target_path) {
            return Some((apk_p.as_str(), ent));
        }
    }
    None
}

/// Scores an APK ZIP entry path to find the best raster app launcher icon (PNG/WebP/JPG).
pub fn score_apk_icon_entry(path: &str) -> Option<i32> {
    let lower = path.to_ascii_lowercase();
    if !(lower.ends_with(".png") || lower.ends_with(".webp") || lower.ends_with(".jpg")) {
        return None;
    }
    if lower.ends_with(".9.png")
        || lower.contains("background")
        || lower.contains("monochrome")
        || lower.contains("notification")
        || lower.contains("splash")
        || lower.contains("banner")
        || lower.contains("ic_stat")
    {
        return None;
    }
    let filename = lower.rsplit('/').next().unwrap_or(&lower);
    let mut score = 0i32;

    if filename.starts_with("ic_launcher_round.") {
        score += 125;
    } else if filename.starts_with("ic_launcher.") {
        score += 120;
    } else if filename.contains("ic_launcher") && !filename.contains("foreground") {
        score += 100;
    } else if filename.starts_with("app_icon.")
        || filename.starts_with("app_logo.")
        || filename.starts_with("icon.")
        || filename.starts_with("logo.")
    {
        score += 90;
    } else if filename.contains("launcher") && !filename.contains("foreground") {
        score += 80;
    } else if filename.contains("app_icon") || filename.contains("app_logo") {
        score += 75;
    } else if filename.contains("ic_launcher_foreground") {
        score += 50;
    } else {
        return None;
    }

    if lower.contains("mipmap") {
        score += 30;
    } else if lower.contains("drawable") {
        score += 15;
    }

    score += density_score(&lower);
    Some(score)
}

/// Reads an arbitrary byte range `[offset .. offset + len]` from a remote file on Android
/// using fast 4096-byte-aligned `dd` blocks over `adb exec-out` (works on ALL Android versions!).
fn read_remote_range(
    adb_path: &Path,
    serial: &str,
    remote_path: &str,
    offset: u64,
    len: usize,
) -> Result<Vec<u8>, String> {
    if len == 0 {
        return Ok(Vec::new());
    }
    const BS: u64 = 4096;
    let skip_blocks = offset / BS;
    let lead_trim = (offset % BS) as usize;
    let total_needed = lead_trim + len;
    let count_blocks = ((total_needed as u64) + BS - 1) / BS;

    let cmd = format!(
        "dd if={} bs={} skip={} count={} 2>/dev/null",
        shell_quote(remote_path),
        BS,
        skip_blocks,
        count_blocks
    );
    let out = make_silent_command(adb_path)
        .args(["-s", serial, "exec-out", &cmd])
        .output()
        .map_err(|e| format!("dd 失败: {}", e))?;

    if !out.status.success() || out.stdout.len() < lead_trim {
        return Err("远程读取字节段失败".to_string());
    }
    let end = (lead_trim + len).min(out.stdout.len());
    Ok(out.stdout[lead_trim..end].to_vec())
}

fn read_remote_zip_central_dir(
    adb_path: &Path,
    serial: &str,
    apk_path: &str,
) -> Result<Vec<RemoteZipEntry>, String> {
    let size_cmd = format!("stat -c %s {} 2>/dev/null", shell_quote(apk_path));
    let size_str = run_adb_text(adb_path, &["-s", serial, "shell", &size_cmd])?;
    let file_size = size_str
        .trim()
        .parse::<u64>()
        .map_err(|_| "无法解析 APK 大小".to_string())?;
    if file_size < 22 {
        return Err("APK 文件过小".to_string());
    }

    let tail_len = (file_size.min(65_558)) as usize;
    let tail_offset = file_size - tail_len as u64;
    let tail = read_remote_range(adb_path, serial, apk_path, tail_offset, tail_len)?;

    let (cd_offset, cd_size) = find_zip_eocd(&tail).ok_or_else(|| "未找到 ZIP EOCD".to_string())?;
    if cd_size == 0 || cd_size > 12 * 1024 * 1024 {
        return Err("Central Directory 大小异常".to_string());
    }

    let cd_bytes = if (cd_offset as u64) >= tail_offset
        && (cd_offset as u64 + cd_size as u64) <= tail_offset + tail.len() as u64
    {
        let start = (cd_offset as u64 - tail_offset) as usize;
        tail[start..start + cd_size as usize].to_vec()
    } else {
        read_remote_range(adb_path, serial, apk_path, cd_offset as u64, cd_size as usize)?
    };

    Ok(parse_zip_central_directory(&cd_bytes))
}

fn read_remote_zip_entry(
    adb_path: &Path,
    serial: &str,
    apk_path: &str,
    entry: &RemoteZipEntry,
) -> Result<Vec<u8>, String> {
    // Local file header is 30 bytes + name + extra (read a generous 256B margin + compressed size)
    let read_len = 256 + entry.comp_size as usize + entry.name.len();
    let chunk = read_remote_range(
        adb_path,
        serial,
        apk_path,
        entry.local_header_offset as u64,
        read_len,
    )?;
    extract_entry_from_local_chunk(&chunk, entry.method, entry.comp_size as usize)
}

pub fn find_zip_eocd(tail: &[u8]) -> Option<(u32, u32)> {
    if tail.len() < 22 {
        return None;
    }
    // Search backwards for EOCD signature PK\x05\x06 (0x06054b50)
    for i in (0..=tail.len() - 22).rev() {
        if tail[i] == 0x50 && tail[i + 1] == 0x4b && tail[i + 2] == 0x05 && tail[i + 3] == 0x06 {
            let comment_len = u16::from_le_bytes([tail[i + 20], tail[i + 21]]) as usize;
            if i + 22 + comment_len <= tail.len() {
                let cd_size = u32::from_le_bytes([tail[i + 12], tail[i + 13], tail[i + 14], tail[i + 15]]);
                let cd_offset = u32::from_le_bytes([tail[i + 16], tail[i + 17], tail[i + 18], tail[i + 19]]);
                return Some((cd_offset, cd_size));
            }
        }
    }
    None
}

pub fn parse_zip_central_directory(cd: &[u8]) -> Vec<RemoteZipEntry> {
    let mut entries = Vec::new();
    let mut pos = 0usize;
    while pos + 46 <= cd.len() {
        if !(cd[pos] == 0x50 && cd[pos + 1] == 0x4b && cd[pos + 2] == 0x01 && cd[pos + 3] == 0x02) {
            break;
        }
        let method = u16::from_le_bytes([cd[pos + 10], cd[pos + 11]]);
        let comp_size = u32::from_le_bytes([cd[pos + 20], cd[pos + 21], cd[pos + 22], cd[pos + 23]]);
        let uncomp_size = u32::from_le_bytes([cd[pos + 24], cd[pos + 25], cd[pos + 26], cd[pos + 27]]);
        let name_len = u16::from_le_bytes([cd[pos + 28], cd[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([cd[pos + 30], cd[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([cd[pos + 32], cd[pos + 33]]) as usize;
        let local_header_offset =
            u32::from_le_bytes([cd[pos + 42], cd[pos + 43], cd[pos + 44], cd[pos + 45]]);

        let name_start = pos + 46;
        let name_end = name_start + name_len;
        if name_end > cd.len() {
            break;
        }
        let name = String::from_utf8_lossy(&cd[name_start..name_end]).to_string();
        entries.push(RemoteZipEntry {
            name,
            method,
            comp_size,
            uncomp_size,
            local_header_offset,
        });
        pos = name_end + extra_len + comment_len;
    }
    entries
}

pub fn extract_entry_from_local_chunk(
    chunk: &[u8],
    method: u16,
    comp_size: usize,
) -> Result<Vec<u8>, String> {
    if chunk.len() < 30
        || !(chunk[0] == 0x50 && chunk[1] == 0x4b && chunk[2] == 0x03 && chunk[3] == 0x04)
    {
        return Err("无效的 ZIP 本地文件头".to_string());
    }
    let name_len = u16::from_le_bytes([chunk[26], chunk[27]]) as usize;
    let extra_len = u16::from_le_bytes([chunk[28], chunk[29]]) as usize;
    let data_start = 30 + name_len + extra_len;
    let data_end = data_start + comp_size;
    if data_end > chunk.len() {
        return Err("ZIP 条目数据不完整".to_string());
    }
    let comp_data = &chunk[data_start..data_end];
    match method {
        0 => Ok(comp_data.to_vec()),
        8 => {
            let mut decoder = DeflateDecoder::new(comp_data);
            let mut out = Vec::new();
            decoder
                .read_to_end(&mut out)
                .map_err(|e| format!("解压 ZIP 条目失败: {}", e))?;
            Ok(out)
        }
        _ => Err(format!("不支持的压缩方式: {}", method)),
    }
}

/// Parses binary Android XML (`AndroidManifest.xml`) to extract `application/@android:icon`
/// (`0x01010002`) and `application/@android:roundIcon` (`0x0101052c`) resource IDs.
pub fn parse_axml_icon_res_ids(axml: &[u8]) -> Vec<u32> {
    let mut ids = Vec::new();
    if axml.len() < 8 || read_u16(axml, 0) != 0x0003 {
        return ids;
    }
    let mut string_pool: Vec<String> = Vec::new();
    let mut res_id_map: Vec<u32> = Vec::new();

    let mut pos = 8usize;
    while pos + 8 <= axml.len() {
        let ctype = read_u16(axml, pos);
        let header_size = read_u16(axml, pos + 2) as usize;
        let chunk_size = read_u32(axml, pos + 4) as usize;
        if chunk_size < 8 || pos + chunk_size > axml.len() {
            break;
        }
        let chunk = &axml[pos..pos + chunk_size];

        match ctype {
            0x0001 => {
                // RES_STRING_POOL_TYPE
                string_pool = parse_res_string_pool(chunk);
            }
            0x0180 => {
                // RES_XML_RESOURCE_MAP_TYPE
                let mut off = header_size;
                while off + 4 <= chunk.len() {
                    res_id_map.push(read_u32(chunk, off));
                    off += 4;
                }
            }
            0x0102 => {
                // RES_XML_START_ELEMENT_TYPE
                if chunk.len() >= header_size + 20 {
                    let name_idx = read_u32(chunk, header_size + 4) as usize;
                    let attr_start = read_u16(chunk, header_size + 8) as usize;
                    let attr_size = read_u16(chunk, header_size + 10) as usize;
                    let attr_count = read_u16(chunk, header_size + 12) as usize;
                    let tag_name = string_pool.get(name_idx).map(|s| s.as_str()).unwrap_or("");
                    if tag_name == "application" && attr_size >= 20 {
                        let base = header_size + attr_start;
                        for i in 0..attr_count {
                            let aoff = base + i * attr_size;
                            if aoff + 20 > chunk.len() {
                                break;
                            }
                            let attr_name_idx = read_u32(chunk, aoff + 4) as usize;
                            let attr_res_id = res_id_map.get(attr_name_idx).copied().unwrap_or(0);
                            let attr_name = string_pool.get(attr_name_idx).map(|s| s.as_str()).unwrap_or("");
                            let val_type = chunk[aoff + 15];
                            let val_data = read_u32(chunk, aoff + 16);
                            // TYPE_REFERENCE = 0x01; 0x0101052c = roundIcon, 0x01010002 = icon
                            if val_type == 0x01 && val_data != 0 {
                                if attr_res_id == 0x0101_052c || attr_name == "roundIcon" {
                                    ids.insert(0, val_data);
                                } else if attr_res_id == 0x0101_0002 || attr_name == "icon" {
                                    ids.push(val_data);
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }

        pos += chunk_size;
    }

    ids
}

/// Parses an Adaptive Icon binary XML (e.g. `ic_launcher.xml`) for `android:drawable` (`0x01010199`) IDs,
/// prioritizing `<foreground>` first!
pub fn parse_adaptive_icon_drawable_ids(axml: &[u8]) -> Vec<u32> {
    let mut fg_ids = Vec::new();
    let mut other_ids = Vec::new();
    if axml.len() < 8 || read_u16(axml, 0) != 0x0003 {
        return fg_ids;
    }
    let mut string_pool: Vec<String> = Vec::new();
    let mut res_id_map: Vec<u32> = Vec::new();

    let mut pos = 8usize;
    while pos + 8 <= axml.len() {
        let ctype = read_u16(axml, pos);
        let header_size = read_u16(axml, pos + 2) as usize;
        let chunk_size = read_u32(axml, pos + 4) as usize;
        if chunk_size < 8 || pos + chunk_size > axml.len() {
            break;
        }
        let chunk = &axml[pos..pos + chunk_size];
        match ctype {
            0x0001 => string_pool = parse_res_string_pool(chunk),
            0x0180 => {
                let mut off = header_size;
                while off + 4 <= chunk.len() {
                    res_id_map.push(read_u32(chunk, off));
                    off += 4;
                }
            }
            0x0102 => {
                if chunk.len() >= header_size + 20 {
                    let name_idx = read_u32(chunk, header_size + 4) as usize;
                    let attr_start = read_u16(chunk, header_size + 8) as usize;
                    let attr_size = read_u16(chunk, header_size + 10) as usize;
                    let attr_count = read_u16(chunk, header_size + 12) as usize;
                    let tag_name = string_pool.get(name_idx).map(|s| s.as_str()).unwrap_or("");
                    if attr_size >= 20 {
                        let base = header_size + attr_start;
                        for i in 0..attr_count {
                            let aoff = base + i * attr_size;
                            if aoff + 20 > chunk.len() {
                                break;
                            }
                            let attr_name_idx = read_u32(chunk, aoff + 4) as usize;
                            let attr_res_id = res_id_map.get(attr_name_idx).copied().unwrap_or(0);
                            let attr_name = string_pool.get(attr_name_idx).map(|s| s.as_str()).unwrap_or("");
                            let val_type = chunk[aoff + 15];
                            let val_data = read_u32(chunk, aoff + 16);
                            if val_type == 0x01
                                && val_data != 0
                                && (attr_res_id == 0x0101_0199 || attr_name == "drawable")
                            {
                                if tag_name == "foreground" {
                                    fg_ids.push(val_data);
                                } else if tag_name != "monochrome" {
                                    other_ids.push(val_data);
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        pos += chunk_size;
    }
    fg_ids.extend(other_ids);
    fg_ids
}

/// Looks up all APK file paths mapped to `target_res_id` (e.g. `0x7f0d0001`) in binary `resources.arsc`.
pub fn resolve_arsc_res_paths(arsc: &[u8], target_res_id: u32) -> Vec<String> {
    let mut out = Vec::new();
    if arsc.len() < 12 || read_u16(arsc, 0) != 0x0002 {
        return out;
    }
    let target_pkg = (target_res_id >> 24) & 0xFF;
    let target_type = ((target_res_id >> 16) & 0xFF) as u8;
    let target_entry = (target_res_id & 0xFFFF) as usize;

    let mut global_strings: Vec<String> = Vec::new();
    let header_size = read_u16(arsc, 2) as usize;
    let mut pos = header_size;

    while pos + 8 <= arsc.len() {
        let ctype = read_u16(arsc, pos);
        let ch_header = read_u16(arsc, pos + 2) as usize;
        let ch_size = read_u32(arsc, pos + 4) as usize;
        if ch_size < 8 || pos + ch_size > arsc.len() {
            break;
        }
        let chunk = &arsc[pos..pos + ch_size];

        if ctype == 0x0001 {
            global_strings = parse_res_string_pool(chunk);
        } else if ctype == 0x0200 && chunk.len() >= ch_header {
            // RES_TABLE_PACKAGE_TYPE
            let pkg_id = read_u32(chunk, 8);
            if pkg_id == target_pkg {
                let mut sub = ch_header;
                while sub + 8 <= chunk.len() {
                    let s_type = read_u16(chunk, sub);
                    let s_hdr = read_u16(chunk, sub + 2) as usize;
                    let s_size = read_u32(chunk, sub + 4) as usize;
                    if s_size < 8 || sub + s_size > chunk.len() {
                        break;
                    }
                    // RES_TABLE_TYPE_TYPE = 0x0201
                    if s_type == 0x0201 && s_size >= s_hdr && s_hdr >= 20 {
                        let t_chunk = &chunk[sub..sub + s_size];
                        let type_id = t_chunk[8];
                        let flags = t_chunk[9];
                        let entry_count = read_u32(t_chunk, 12) as usize;
                        let entries_start = read_u32(t_chunk, 16) as usize;

                        if type_id == target_type && target_entry < entry_count {
                            // Standard non-sparse offset table (flags & 0x01 == 0)
                            let is_sparse = (flags & 0x01) != 0;
                            let is_offset16 = (flags & 0x02) != 0;
                            let entry_rel_opt = if !is_sparse {
                                if is_offset16 {
                                    let off_pos = s_hdr + target_entry * 2;
                                    if off_pos + 2 <= t_chunk.len() {
                                        let v = read_u16(t_chunk, off_pos);
                                        if v != 0xFFFF { Some((v as usize) * 4) } else { None }
                                    } else {
                                        None
                                    }
                                } else {
                                    let off_pos = s_hdr + target_entry * 4;
                                    if off_pos + 4 <= t_chunk.len() {
                                        let v = read_u32(t_chunk, off_pos);
                                        if v != 0xFFFF_FFFF { Some(v as usize) } else { None }
                                    } else {
                                        None
                                    }
                                }
                            } else {
                                None
                            };

                            if let Some(rel) = entry_rel_opt {
                                let e_pos = entries_start + rel;
                                // ResTable_entry (8B) + Res_value (8B) for non-complex entries
                                if e_pos + 16 <= t_chunk.len() {
                                    let e_size = read_u16(t_chunk, e_pos) as usize;
                                    let e_flags = read_u16(t_chunk, e_pos + 2);
                                    let is_complex = (e_flags & 0x0001) != 0;
                                    if !is_complex && e_pos + e_size + 8 <= t_chunk.len() {
                                        let v_pos = e_pos + e_size;
                                        let v_type = t_chunk[v_pos + 3];
                                        let v_data = read_u32(t_chunk, v_pos + 4) as usize;
                                        // TYPE_STRING = 0x03
                                        if v_type == 0x03 {
                                            if let Some(s) = global_strings.get(v_data) {
                                                if !s.is_empty() && !out.contains(s) {
                                                    out.push(s.clone());
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    sub += s_size;
                }
            }
        }
        pos += ch_size;
    }

    out
}

fn parse_res_string_pool(chunk: &[u8]) -> Vec<String> {
    if chunk.len() < 28 {
        return Vec::new();
    }
    let header_size = read_u16(chunk, 2) as usize;
    let string_count = read_u32(chunk, 8) as usize;
    let flags = read_u32(chunk, 16);
    let strings_start = read_u32(chunk, 20) as usize;
    let is_utf8 = (flags & (1 << 8)) != 0;

    let mut out = Vec::with_capacity(string_count.min(65536));
    for i in 0..string_count {
        let idx_pos = header_size + i * 4;
        if idx_pos + 4 > chunk.len() {
            break;
        }
        let rel = read_u32(chunk, idx_pos) as usize;
        let s_pos = strings_start + rel;
        if s_pos >= chunk.len() {
            out.push(String::new());
            continue;
        }
        if is_utf8 {
            let mut p = s_pos;
            // Skip char length (1 or 2 bytes)
            if p >= chunk.len() {
                out.push(String::new());
                continue;
            }
            if (chunk[p] & 0x80) != 0 {
                p += 2;
            } else {
                p += 1;
            }
            if p >= chunk.len() {
                out.push(String::new());
                continue;
            }
            let byte_len = if (chunk[p] & 0x80) != 0 && p + 1 < chunk.len() {
                let len = (((chunk[p] & 0x7F) as usize) << 8) | (chunk[p + 1] as usize);
                p += 2;
                len
            } else {
                let len = chunk[p] as usize;
                p += 1;
                len
            };
            let end = (p + byte_len).min(chunk.len());
            out.push(String::from_utf8_lossy(&chunk[p..end]).to_string());
        } else {
            let mut p = s_pos;
            if p + 2 > chunk.len() {
                out.push(String::new());
                continue;
            }
            let first = read_u16(chunk, p) as usize;
            let char_len = if (first & 0x8000) != 0 && p + 4 <= chunk.len() {
                let low = read_u16(chunk, p + 2) as usize;
                p += 4;
                ((first & 0x7FFF) << 16) | low
            } else {
                p += 2;
                first
            };
            let end = (p + char_len * 2).min(chunk.len());
            let mut u16s = Vec::with_capacity(char_len);
            let mut k = p;
            while k + 2 <= end {
                u16s.push(read_u16(chunk, k));
                k += 2;
            }
            out.push(String::from_utf16_lossy(&u16s));
        }
    }
    out
}

fn read_u16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

fn read_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn save_resized_icon(
    img: &image::DynamicImage,
    cache_path: &Path,
) -> Result<(usize, usize, Vec<u8>), String> {
    let resized = img.resize_exact(88, 88, image::imageops::FilterType::Lanczos3);
    let _ = resized.save(cache_path);
    let rgba = resized.to_rgba8();
    Ok((rgba.width() as usize, rgba.height() as usize, rgba.into_raw()))
}

fn run_adb_text(adb_path: &Path, args: &[&str]) -> Result<String, String> {
    let out = make_silent_command(adb_path)
        .args(args)
        .output()
        .map_err(|e| format!("无法执行 ADB: {}", e))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_real_zip_central_dir_and_extracts_entry_without_full_archive() {
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut cursor);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zw.start_file("res/mipmap-xxxhdpi-v4/ic_launcher.png", opts)
                .unwrap();
            zw.write_all(b"PNG_FAKE_ICON_BYTES_1234567890").unwrap();
            zw.finish().unwrap();
        }
        let zip_bytes = cursor.into_inner();
        let (cd_off, cd_size) = find_zip_eocd(&zip_bytes).expect("eocd found");
        let entries =
            parse_zip_central_directory(&zip_bytes[cd_off as usize..(cd_off + cd_size) as usize]);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "res/mipmap-xxxhdpi-v4/ic_launcher.png");

        let chunk = &zip_bytes[entries[0].local_header_offset as usize..];
        let extracted =
            extract_entry_from_local_chunk(chunk, entries[0].method, entries[0].comp_size as usize)
                .unwrap();
        assert_eq!(extracted, b"PNG_FAKE_ICON_BYTES_1234567890");
    }

    #[test]
    fn scores_highest_res_apk_launcher_icon() {
        let low = score_apk_icon_entry("res/mipmap-mdpi-v4/ic_launcher.png").unwrap();
        let high = score_apk_icon_entry("res/mipmap-xxxhdpi-v4/ic_launcher_round.webp").unwrap();
        assert!(high > low);
        assert!(score_apk_icon_entry("res/drawable-xxhdpi/ic_launcher_background.png").is_none());
        assert!(score_apk_icon_entry("res/drawable/bg.9.png").is_none());
    }
}
