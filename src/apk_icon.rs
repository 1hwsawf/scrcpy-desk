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

                    // Audit #8: Rasterize pure binary XML `<vector>` adaptive icons (Google / Material You apps)
                    let mut vector_xmls: Vec<String> = candidate_paths
                        .iter()
                        .filter(|p| p.to_ascii_lowercase().ends_with(".xml"))
                        .cloned()
                        .collect();
                    // Prefer foreground vector over wrapper adaptive-icon xml
                    vector_xmls.sort_by_key(|p| {
                        let l = p.to_ascii_lowercase();
                        if l.contains("foreground") {
                            0
                        } else if l.contains("monochrome") {
                            2
                        } else {
                            1
                        }
                    });
                    for vpath in vector_xmls.into_iter().take(6) {
                        if let Some((apk_p, ent)) = find_entry_across(&indexed_apks, &vpath) {
                            if ent.comp_size <= 96 * 1024 {
                                if let Ok(xml_raw) =
                                    read_remote_zip_entry(adb_path, serial, apk_p, ent)
                                {
                                    if let Some(img) = rasterize_vector_axml(&xml_raw, 96) {
                                        return save_resized_icon(&img, &cache_path);
                                    }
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
    // Local file header is 30 bytes + name + extra (read a generous 1024B margin + compressed size)
    let read_len = 1024usize
        .saturating_add(entry.comp_size as usize)
        .saturating_add(entry.name.len());
    let chunk = read_remote_range(
        adb_path,
        serial,
        apk_path,
        entry.local_header_offset as u64,
        read_len,
    )?;
    match extract_entry_from_local_chunk(&chunk, entry.method, entry.comp_size as usize) {
        Ok(data) => Ok(data),
        Err(err) => {
            if chunk.len() >= 30
                && chunk[0] == 0x50
                && chunk[1] == 0x4b
                && chunk[2] == 0x03
                && chunk[3] == 0x04
            {
                let name_len = u16::from_le_bytes([chunk[26], chunk[27]]) as usize;
                let extra_len = u16::from_le_bytes([chunk[28], chunk[29]]) as usize;
                if let Some(exact_len) = 30usize
                    .checked_add(name_len)
                    .and_then(|v| v.checked_add(extra_len))
                    .and_then(|v| v.checked_add(entry.comp_size as usize))
                {
                    if exact_len > chunk.len() && exact_len <= 16 * 1024 * 1024 {
                        let retry_chunk = read_remote_range(
                            adb_path,
                            serial,
                            apk_path,
                            entry.local_header_offset as u64,
                            exact_len,
                        )?;
                        return extract_entry_from_local_chunk(
                            &retry_chunk,
                            entry.method,
                            entry.comp_size as usize,
                        );
                    }
                }
            }
            Err(err)
        }
    }
}

pub fn find_zip_eocd(tail: &[u8]) -> Option<(u32, u32)> {
    if tail.len() < 22 {
        return None;
    }
    // Search backwards for EOCD signature PK\x05\x06 (0x06054b50)
    for i in (0..=tail.len() - 22).rev() {
        if tail[i] == 0x50 && tail[i + 1] == 0x4b && tail[i + 2] == 0x05 && tail[i + 3] == 0x06 {
            let comment_len = u16::from_le_bytes([tail[i + 20], tail[i + 21]]) as usize;
            if i.checked_add(22)
                .and_then(|v| v.checked_add(comment_len))
                .is_some_and(|end| end <= tail.len())
            {
                let cd_size =
                    u32::from_le_bytes([tail[i + 12], tail[i + 13], tail[i + 14], tail[i + 15]]);
                let cd_offset =
                    u32::from_le_bytes([tail[i + 16], tail[i + 17], tail[i + 18], tail[i + 19]]);
                return Some((cd_offset, cd_size));
            }
        }
    }
    None
}

pub fn parse_zip_central_directory(cd: &[u8]) -> Vec<RemoteZipEntry> {
    let mut entries = Vec::new();
    let mut pos = 0usize;
    while pos.checked_add(46).is_some_and(|end| end <= cd.len()) {
        if !(cd[pos] == 0x50 && cd[pos + 1] == 0x4b && cd[pos + 2] == 0x01 && cd[pos + 3] == 0x02) {
            break;
        }
        let method = u16::from_le_bytes([cd[pos + 10], cd[pos + 11]]);
        let comp_size = u32::from_le_bytes([cd[pos + 20], cd[pos + 21], cd[pos + 22], cd[pos + 23]]);
        let uncomp_size =
            u32::from_le_bytes([cd[pos + 24], cd[pos + 25], cd[pos + 26], cd[pos + 27]]);
        let name_len = u16::from_le_bytes([cd[pos + 28], cd[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([cd[pos + 30], cd[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([cd[pos + 32], cd[pos + 33]]) as usize;
        let local_header_offset =
            u32::from_le_bytes([cd[pos + 42], cd[pos + 43], cd[pos + 44], cd[pos + 45]]);

        let Some(name_start) = pos.checked_add(46) else {
            break;
        };
        let Some(name_end) = name_start.checked_add(name_len) else {
            break;
        };
        if name_end > cd.len() {
            break;
        }
        let Some(next_pos) = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
        else {
            break;
        };
        if next_pos > cd.len() {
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
        pos = next_pos;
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
    let Some(data_start) = 30usize
        .checked_add(name_len)
        .and_then(|v| v.checked_add(extra_len))
    else {
        return Err("ZIP 条目数据不完整".to_string());
    };
    let Some(data_end) = data_start.checked_add(comp_size) else {
        return Err("ZIP 条目数据不完整".to_string());
    };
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
    while pos.checked_add(8).is_some_and(|e| e <= axml.len()) {
        let ctype = read_u16(axml, pos);
        let header_size = read_u16(axml, pos + 2) as usize;
        let chunk_size = read_u32(axml, pos + 4) as usize;
        let Some(chunk_end) = pos.checked_add(chunk_size) else {
            break;
        };
        if chunk_size < 8 || header_size < 8 || chunk_end > axml.len() {
            break;
        }
        let chunk = &axml[pos..chunk_end];

        match ctype {
            0x0001 => {
                // RES_STRING_POOL_TYPE
                string_pool = parse_res_string_pool(chunk);
            }
            0x0180 => {
                // RES_XML_RESOURCE_MAP_TYPE
                let mut off = header_size;
                while off.checked_add(4).is_some_and(|e| e <= chunk.len()) {
                    res_id_map.push(read_u32(chunk, off));
                    off += 4;
                }
            }
            0x0102 => {
                // RES_XML_START_ELEMENT_TYPE
                if header_size.checked_add(20).is_some_and(|need| chunk.len() >= need) {
                    let name_idx = read_u32(chunk, header_size + 4) as usize;
                    let attr_start = read_u16(chunk, header_size + 8) as usize;
                    let attr_size = read_u16(chunk, header_size + 10) as usize;
                    let attr_count = read_u16(chunk, header_size + 12) as usize;
                    let tag_name = string_pool.get(name_idx).map(|s| s.as_str()).unwrap_or("");
                    if tag_name == "application" && attr_size >= 20 {
                        if let Some(base) = header_size.checked_add(attr_start) {
                            for i in 0..attr_count {
                                let Some(aoff) =
                                    i.checked_mul(attr_size).and_then(|d| base.checked_add(d))
                                else {
                                    break;
                                };
                                if aoff.checked_add(20).is_none_or(|end| end > chunk.len()) {
                                    break;
                                }
                                let attr_name_idx = read_u32(chunk, aoff + 4) as usize;
                                let attr_res_id =
                                    res_id_map.get(attr_name_idx).copied().unwrap_or(0);
                                let attr_name = string_pool
                                    .get(attr_name_idx)
                                    .map(|s| s.as_str())
                                    .unwrap_or("");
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
            }
            _ => {}
        }

        pos = chunk_end;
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
    while pos.checked_add(8).is_some_and(|e| e <= axml.len()) {
        let ctype = read_u16(axml, pos);
        let header_size = read_u16(axml, pos + 2) as usize;
        let chunk_size = read_u32(axml, pos + 4) as usize;
        let Some(chunk_end) = pos.checked_add(chunk_size) else {
            break;
        };
        if chunk_size < 8 || header_size < 8 || chunk_end > axml.len() {
            break;
        }
        let chunk = &axml[pos..chunk_end];
        match ctype {
            0x0001 => string_pool = parse_res_string_pool(chunk),
            0x0180 => {
                let mut off = header_size;
                while off.checked_add(4).is_some_and(|e| e <= chunk.len()) {
                    res_id_map.push(read_u32(chunk, off));
                    off += 4;
                }
            }
            0x0102 => {
                if header_size.checked_add(20).is_some_and(|need| chunk.len() >= need) {
                    let name_idx = read_u32(chunk, header_size + 4) as usize;
                    let attr_start = read_u16(chunk, header_size + 8) as usize;
                    let attr_size = read_u16(chunk, header_size + 10) as usize;
                    let attr_count = read_u16(chunk, header_size + 12) as usize;
                    let tag_name = string_pool.get(name_idx).map(|s| s.as_str()).unwrap_or("");
                    if attr_size >= 20 {
                        if let Some(base) = header_size.checked_add(attr_start) {
                            for i in 0..attr_count {
                                let Some(aoff) =
                                    i.checked_mul(attr_size).and_then(|d| base.checked_add(d))
                                else {
                                    break;
                                };
                                if aoff.checked_add(20).is_none_or(|end| end > chunk.len()) {
                                    break;
                                }
                                let attr_name_idx = read_u32(chunk, aoff + 4) as usize;
                                let attr_res_id =
                                    res_id_map.get(attr_name_idx).copied().unwrap_or(0);
                                let attr_name = string_pool
                                    .get(attr_name_idx)
                                    .map(|s| s.as_str())
                                    .unwrap_or("");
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
            }
            _ => {}
        }
        pos = chunk_end;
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
    if header_size < 12 {
        return out;
    }
    let mut pos = header_size;

    while pos.checked_add(8).is_some_and(|e| e <= arsc.len()) {
        let ctype = read_u16(arsc, pos);
        let ch_header = read_u16(arsc, pos + 2) as usize;
        let ch_size = read_u32(arsc, pos + 4) as usize;
        let Some(chunk_end) = pos.checked_add(ch_size) else {
            break;
        };
        if ch_size < 8 || ch_header < 8 || chunk_end > arsc.len() {
            break;
        }
        let chunk = &arsc[pos..chunk_end];

        if ctype == 0x0001 {
            global_strings = parse_res_string_pool(chunk);
        } else if ctype == 0x0200 && ch_header >= 12 && chunk.len() >= ch_header {
            // RES_TABLE_PACKAGE_TYPE
            let pkg_id = read_u32(chunk, 8);
            if pkg_id == target_pkg {
                let mut sub = ch_header;
                while sub.checked_add(8).is_some_and(|e| e <= chunk.len()) {
                    let s_type = read_u16(chunk, sub);
                    let s_hdr = read_u16(chunk, sub + 2) as usize;
                    let s_size = read_u32(chunk, sub + 4) as usize;
                    let Some(s_end) = sub.checked_add(s_size) else {
                        break;
                    };
                    if s_size < 8 || s_hdr < 8 || s_end > chunk.len() {
                        break;
                    }
                    // RES_TABLE_TYPE_TYPE = 0x0201
                    if s_type == 0x0201 && s_size >= s_hdr && s_hdr >= 20 {
                        let t_chunk = &chunk[sub..s_end];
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
                                    let off_pos = target_entry
                                        .checked_mul(2)
                                        .and_then(|d| s_hdr.checked_add(d));
                                    if let Some(off_pos) = off_pos.filter(|p| {
                                        p.checked_add(2).is_some_and(|end| end <= t_chunk.len())
                                    }) {
                                        let v = read_u16(t_chunk, off_pos);
                                        if v != 0xFFFF {
                                            Some((v as usize) * 4)
                                        } else {
                                            None
                                        }
                                    } else {
                                        None
                                    }
                                } else {
                                    let off_pos = target_entry
                                        .checked_mul(4)
                                        .and_then(|d| s_hdr.checked_add(d));
                                    if let Some(off_pos) = off_pos.filter(|p| {
                                        p.checked_add(4).is_some_and(|end| end <= t_chunk.len())
                                    }) {
                                        let v = read_u32(t_chunk, off_pos);
                                        if v != 0xFFFF_FFFF {
                                            Some(v as usize)
                                        } else {
                                            None
                                        }
                                    } else {
                                        None
                                    }
                                }
                            } else {
                                None
                            };

                            if let Some(rel) = entry_rel_opt {
                                if let Some(e_pos) = entries_start.checked_add(rel) {
                                    // ResTable_entry (8B) + Res_value (8B) for non-complex entries
                                    if e_pos.checked_add(16).is_some_and(|end| end <= t_chunk.len())
                                    {
                                        let e_size = read_u16(t_chunk, e_pos) as usize;
                                        let e_flags = read_u16(t_chunk, e_pos + 2);
                                        let is_complex = (e_flags & 0x0001) != 0;
                                        if !is_complex {
                                            if let Some(v_pos) = e_pos.checked_add(e_size) {
                                                if v_pos
                                                    .checked_add(8)
                                                    .is_some_and(|end| end <= t_chunk.len())
                                                {
                                                    let v_type = t_chunk[v_pos + 3];
                                                    let v_data =
                                                        read_u32(t_chunk, v_pos + 4) as usize;
                                                    // TYPE_STRING = 0x03
                                                    if v_type == 0x03 {
                                                        if let Some(s) = global_strings.get(v_data)
                                                        {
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
                            }
                        }
                    }
                    sub = s_end;
                }
            }
        }
        pos = chunk_end;
    }

    out
}

fn parse_res_string_pool(chunk: &[u8]) -> Vec<String> {
    if chunk.len() < 28 {
        return Vec::new();
    }
    let header_size = read_u16(chunk, 2) as usize;
    if header_size < 28 {
        return Vec::new();
    }
    let string_count = read_u32(chunk, 8) as usize;
    let flags = read_u32(chunk, 16);
    let strings_start = read_u32(chunk, 20) as usize;
    let is_utf8 = (flags & (1 << 8)) != 0;

    let mut out = Vec::with_capacity(string_count.min(65536));
    for i in 0..string_count {
        let Some(idx_pos) = i.checked_mul(4).and_then(|d| header_size.checked_add(d)) else {
            break;
        };
        if idx_pos.checked_add(4).is_none_or(|end| end > chunk.len()) {
            break;
        }
        let rel = read_u32(chunk, idx_pos) as usize;
        let Some(s_pos) = strings_start.checked_add(rel) else {
            out.push(String::new());
            continue;
        };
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
            p = if (chunk[p] & 0x80) != 0 {
                p.saturating_add(2)
            } else {
                p.saturating_add(1)
            };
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
            if p >= chunk.len() {
                out.push(String::new());
                continue;
            }
            let end = p
                .checked_add(byte_len)
                .map_or(chunk.len(), |v| v.min(chunk.len()));
            out.push(String::from_utf8_lossy(&chunk[p..end]).to_string());
        } else {
            let mut p = s_pos;
            if p.checked_add(2).is_none_or(|e| e > chunk.len()) {
                out.push(String::new());
                continue;
            }
            let first = read_u16(chunk, p) as usize;
            let char_len = if (first & 0x8000) != 0 && p.checked_add(4).is_some_and(|e| e <= chunk.len()) {
                let low = read_u16(chunk, p + 2) as usize;
                p += 4;
                ((first & 0x7FFF) << 16) | low
            } else {
                p += 2;
                first
            };
            if p >= chunk.len() {
                out.push(String::new());
                continue;
            }
            let end = char_len
                .checked_mul(2)
                .and_then(|bytes| p.checked_add(bytes))
                .map_or(chunk.len(), |v| v.min(chunk.len()));
            let mut u16s = Vec::with_capacity((end - p) / 2);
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
    let tmp_path = cache_path.with_extension("tmp.png");
    if resized.save(&tmp_path).is_ok() {
        if std::fs::rename(&tmp_path, cache_path).is_err() {
            let _ = std::fs::remove_file(&tmp_path);
            let _ = resized.save(cache_path);
        }
    } else {
        let _ = resized.save(cache_path);
    }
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

/// Audit #8: Parses a compiled Android binary XML `<vector>` drawable and rasterizes its `<path>`
/// elements onto a crisp RGBA canvas so Material You / Google apps with pure vector icons render cleanly.
pub fn rasterize_vector_axml(axml: &[u8], out_size: u32) -> Option<image::DynamicImage> {
    if axml.len() < 8 || read_u16(axml, 0) != 0x0003 {
        return None;
    }
    let mut string_pool: Vec<String> = Vec::new();
    let mut is_vector = false;
    let mut vw = 108.0_f32;
    let mut vh = 108.0_f32;
    let mut paths: Vec<(String, [u8; 4])> = Vec::new();

    let mut pos = 8usize;
    while pos + 8 <= axml.len() {
        let ctype = read_u16(axml, pos);
        let header_size = read_u16(axml, pos + 2) as usize;
        let chunk_size = read_u32(axml, pos + 4) as usize;
        let Some(chunk_end) = pos.checked_add(chunk_size) else {
            break;
        };
        if chunk_size < 8 || header_size < 8 || chunk_end > axml.len() {
            break;
        }
        let chunk = &axml[pos..chunk_end];
        match ctype {
            0x0001 => string_pool = parse_res_string_pool(chunk),
            0x0102
                if header_size.checked_add(20).is_some_and(|need| chunk.len() >= need) =>
            {
                let name_idx = read_u32(chunk, header_size + 4) as usize;
                let attr_start = read_u16(chunk, header_size + 8) as usize;
                let attr_size = read_u16(chunk, header_size + 10) as usize;
                let attr_count = read_u16(chunk, header_size + 12) as usize;
                let tag = string_pool.get(name_idx).map(|s| s.as_str()).unwrap_or("");
                if tag == "vector" && attr_size >= 20 {
                    is_vector = true;
                    if let Some(base) = header_size.checked_add(attr_start) {
                        for i in 0..attr_count {
                            let Some(aoff) =
                                i.checked_mul(attr_size).and_then(|d| base.checked_add(d))
                            else {
                                break;
                            };
                            if aoff.checked_add(20).is_none_or(|end| end > chunk.len()) {
                                break;
                            }
                            let aname = string_pool
                                .get(read_u32(chunk, aoff + 4) as usize)
                                .map(|s| s.as_str())
                                .unwrap_or("");
                            let val_type = chunk[aoff + 15];
                            let val_data = read_u32(chunk, aoff + 16);
                            if val_type == 0x04 {
                                let f = f32::from_bits(val_data);
                                if f > 1.0 && f <= 2048.0 {
                                    if aname == "viewportWidth" {
                                        vw = f;
                                    } else if aname == "viewportHeight" {
                                        vh = f;
                                    }
                                }
                            }
                        }
                    }
                } else if tag == "path" && is_vector && attr_size >= 20 {
                    let mut path_data = String::new();
                    let mut color = [0x3B_u8, 0x82, 0xF6, 0xFF];
                    let mut has_color = false;
                    let mut alpha_mul = 1.0_f32;
                    if let Some(base) = header_size.checked_add(attr_start) {
                        for i in 0..attr_count {
                            let Some(aoff) =
                                i.checked_mul(attr_size).and_then(|d| base.checked_add(d))
                            else {
                                break;
                            };
                            if aoff.checked_add(20).is_none_or(|end| end > chunk.len()) {
                                break;
                            }
                            let aname = string_pool
                                .get(read_u32(chunk, aoff + 4) as usize)
                                .map(|s| s.as_str())
                                .unwrap_or("");
                            let raw_val_idx = read_u32(chunk, aoff + 8) as usize;
                            let val_type = chunk[aoff + 15];
                            let val_data = read_u32(chunk, aoff + 16);
                            if aname == "pathData" {
                                if let Some(s) = string_pool.get(raw_val_idx) {
                                    path_data = s.clone();
                                } else if val_type == 0x03 {
                                    if let Some(s) = string_pool.get(val_data as usize) {
                                        path_data = s.clone();
                                    }
                                }
                            } else if aname == "fillColor" {
                                // TYPE_INT_COLOR_ARGB8 (0x1C), RGB8 (0x1D), ARGB4 (0x1E), RGB4 (0x1F)
                                if (0x1C..=0x1F).contains(&val_type) {
                                    let a = ((val_data >> 24) & 0xFF) as u8;
                                    let r = ((val_data >> 16) & 0xFF) as u8;
                                    let g = ((val_data >> 8) & 0xFF) as u8;
                                    let b = (val_data & 0xFF) as u8;
                                    color =
                                        [r, g, b, if a == 0 && val_type == 0x1D { 255 } else { a }];
                                    has_color = true;
                                }
                            } else if aname == "fillAlpha" && val_type == 0x04 {
                                alpha_mul = f32::from_bits(val_data).clamp(0.0, 1.0);
                            }
                        }
                    }
                    if !path_data.is_empty() && has_color {
                        color[3] = ((color[3] as f32) * alpha_mul).round() as u8;
                        if color[3] > 8 {
                            paths.push((path_data, color));
                        }
                    }
                }
            }
            _ => {}
        }
        pos += chunk_size;
    }

    if !is_vector || paths.is_empty() {
        return None;
    }

    let size = out_size.clamp(32, 192) as usize;
    // Start with crisp white adaptive icon backdrop so foreground vectors always have clean contrast
    let mut buf = vec![255u8; size * size * 4];
    // Adaptive icons are 108dp with 72dp safe center; slight zoom crops outer bleed cleanly
    let (zoom, pad_x, pad_y) = if (vw - 108.0).abs() < 1.0 && (vh - 108.0).abs() < 1.0 {
        (1.25_f32, -13.5_f32, -13.5_f32)
    } else {
        (1.0_f32, 0.0_f32, 0.0_f32)
    };
    let sx = (size as f32 / vw) * zoom;
    let sy = (size as f32 / vh) * zoom;

    let mut painted_pixels = 0usize;
    for (pdata, rgba) in &paths {
        let polys = parse_svg_path_subpaths(pdata);
        if polys.is_empty() {
            continue;
        }
        let scaled: Vec<Vec<(f32, f32)>> = polys
            .into_iter()
            .filter(|p| p.len() >= 3)
            .map(|poly| {
                poly.into_iter()
                    .map(|(x, y)| ((x + pad_x) * sx, (y + pad_y) * sy))
                    .collect()
            })
            .collect();
        if scaled.is_empty() {
            continue;
        }
        painted_pixels += rasterize_polygons_evenodd(&mut buf, size, &scaled, *rgba);
    }

    if painted_pixels < 16 {
        return None;
    }

    image::RgbaImage::from_raw(size as u32, size as u32, buf).map(image::DynamicImage::ImageRgba8)
}

fn parse_svg_path_subpaths(d: &str) -> Vec<Vec<(f32, f32)>> {
    let bytes = d.as_bytes();
    let mut i = 0usize;
    let mut cmd = b'M';
    let mut cx = 0.0_f32;
    let mut cy = 0.0_f32;
    let mut sx = 0.0_f32;
    let mut sy = 0.0_f32;
    let mut polys: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur: Vec<(f32, f32)> = Vec::new();

    let skip_sep = |idx: &mut usize| {
        while *idx < bytes.len()
            && (bytes[*idx].is_ascii_whitespace() || bytes[*idx] == b',')
        {
            *idx += 1;
        }
    };
    let next_num = |idx: &mut usize| -> Option<f32> {
        skip_sep(idx);
        let start = *idx;
        if *idx < bytes.len() && (bytes[*idx] == b'+' || bytes[*idx] == b'-') {
            *idx += 1;
        }
        let mut saw_dot = false;
        while *idx < bytes.len() {
            let b = bytes[*idx];
            if b.is_ascii_digit() {
                *idx += 1;
            } else if b == b'.' && !saw_dot {
                saw_dot = true;
                *idx += 1;
            } else if (b == b'e' || b == b'E') && *idx > start {
                *idx += 1;
                if *idx < bytes.len() && (bytes[*idx] == b'+' || bytes[*idx] == b'-') {
                    *idx += 1;
                }
            } else {
                break;
            }
        }
        if *idx > start {
            d[start..*idx].parse::<f32>().ok()
        } else {
            None
        }
    };

    while i < bytes.len() {
        skip_sep(&mut i);
        if i >= bytes.len() {
            break;
        }
        if bytes[i].is_ascii_alphabetic() {
            cmd = bytes[i];
            i += 1;
        }
        match cmd {
            b'M' | b'm' => {
                let (Some(x), Some(y)) = (next_num(&mut i), next_num(&mut i)) else {
                    break;
                };
                if cur.len() >= 3 {
                    polys.push(std::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
                if cmd == b'm' {
                    cx += x;
                    cy += y;
                } else {
                    cx = x;
                    cy = y;
                }
                sx = cx;
                sy = cy;
                cur.push((cx, cy));
                cmd = if cmd == b'm' { b'l' } else { b'L' };
            }
            b'L' | b'l' => {
                let (Some(x), Some(y)) = (next_num(&mut i), next_num(&mut i)) else {
                    break;
                };
                if cmd == b'l' {
                    cx += x;
                    cy += y;
                } else {
                    cx = x;
                    cy = y;
                }
                cur.push((cx, cy));
            }
            b'H' | b'h' => {
                let Some(x) = next_num(&mut i) else { break };
                cx = if cmd == b'h' { cx + x } else { x };
                cur.push((cx, cy));
            }
            b'V' | b'v' => {
                let Some(y) = next_num(&mut i) else { break };
                cy = if cmd == b'v' { cy + y } else { y };
                cur.push((cx, cy));
            }
            b'C' | b'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x3), Some(y3)) = (
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                ) else {
                    break;
                };
                let (p0x, p0y) = (cx, cy);
                let (c1x, c1y, c2x, c2y, ex, ey) = if cmd == b'c' {
                    (p0x + x1, p0y + y1, p0x + x2, p0y + y2, p0x + x3, p0y + y3)
                } else {
                    (x1, y1, x2, y2, x3, y3)
                };
                for step in 1..=8 {
                    let t = step as f32 / 8.0;
                    let mt = 1.0 - t;
                    let px = mt * mt * mt * p0x
                        + 3.0 * mt * mt * t * c1x
                        + 3.0 * mt * t * t * c2x
                        + t * t * t * ex;
                    let py = mt * mt * mt * p0y
                        + 3.0 * mt * mt * t * c1y
                        + 3.0 * mt * t * t * c2y
                        + t * t * t * ey;
                    cur.push((px, py));
                }
                cx = ex;
                cy = ey;
            }
            b'Q' | b'q' | b'S' | b's' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2)) = (
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                ) else {
                    break;
                };
                let (p0x, p0y) = (cx, cy);
                let (c1x, c1y, ex, ey) = if cmd == b'q' || cmd == b's' {
                    (p0x + x1, p0y + y1, p0x + x2, p0y + y2)
                } else {
                    (x1, y1, x2, y2)
                };
                for step in 1..=6 {
                    let t = step as f32 / 6.0;
                    let mt = 1.0 - t;
                    let px = mt * mt * p0x + 2.0 * mt * t * c1x + t * t * ex;
                    let py = mt * mt * p0y + 2.0 * mt * t * c1y + t * t * ey;
                    cur.push((px, py));
                }
                cx = ex;
                cy = ey;
            }
            b'A' | b'a' => {
                let (Some(rx_in), Some(ry_in), Some(rot_deg), Some(la), Some(sw), Some(x), Some(y)) = (
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                    next_num(&mut i),
                ) else {
                    break;
                };
                let (ex, ey) = if cmd == b'a' { (cx + x, cy + y) } else { (x, y) };
                append_svg_arc(
                    &mut cur,
                    (cx, cy),
                    rx_in,
                    ry_in,
                    rot_deg,
                    la != 0.0,
                    sw != 0.0,
                    (ex, ey),
                );
                cx = ex;
                cy = ey;
            }
            b'Z' | b'z' => {
                cx = sx;
                cy = sy;
                if cur.len() >= 3 {
                    polys.push(std::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    if cur.len() >= 3 {
        polys.push(cur);
    }
    polys
}

fn vec_angle(ux: f32, uy: f32, vx: f32, vy: f32) -> f32 {
    let dot = ux * vx + uy * vy;
    let det = ux * vy - uy * vx;
    det.atan2(dot)
}

#[allow(clippy::too_many_arguments)]
fn append_svg_arc(
    pts: &mut Vec<(f32, f32)>,
    (x1, y1): (f32, f32),
    rx_in: f32,
    ry_in: f32,
    x_rot_deg: f32,
    large_arc: bool,
    sweep: bool,
    (x2, y2): (f32, f32),
) {
    if (x2 - x1).abs() < 1e-4 && (y2 - y1).abs() < 1e-4 {
        return;
    }
    let mut rx = rx_in.abs();
    let mut ry = ry_in.abs();
    if rx < 1e-4 || ry < 1e-4 {
        pts.push((x2, y2));
        return;
    }
    let phi = x_rot_deg.to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();
    let dx2 = (x1 - x2) * 0.5;
    let dy2 = (y1 - y2) * 0.5;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;

    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-6);
    let mut coef = (num / den).sqrt();
    if large_arc == sweep {
        coef = -coef;
    }
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);
    let cx = cos_phi * cxp - sin_phi * cyp + (x1 + x2) * 0.5;
    let cy = sin_phi * cxp + cos_phi * cyp + (y1 + y2) * 0.5;

    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = vec_angle(1.0, 0.0, ux, uy);
    let mut dtheta = vec_angle(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f32::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f32::consts::TAU;
    }

    let steps = ((dtheta.abs() / std::f32::consts::FRAC_PI_4).ceil() as usize).clamp(4, 16);
    for k in 1..=steps {
        let theta = theta1 + dtheta * (k as f32 / steps as f32);
        let (st, ct) = theta.sin_cos();
        let px = cx + cos_phi * (rx * ct) - sin_phi * (ry * st);
        let py = cy + sin_phi * (rx * ct) + cos_phi * (ry * st);
        pts.push((px, py));
    }
}

fn rasterize_polygons_evenodd(
    buf: &mut [u8],
    size: usize,
    polys: &[Vec<(f32, f32)>],
    rgba: [u8; 4],
) -> usize {
    let mut painted = 0usize;
    let alpha = rgba[3] as f32 / 255.0;
    let inv = 1.0 - alpha;
    let mut xs: Vec<f32> = Vec::with_capacity(32);

    for py in 0..size {
        let y = py as f32 + 0.5;
        xs.clear();
        for poly in polys {
            let n = poly.len();
            for j in 0..n {
                let (x0, y0) = poly[j];
                let (x1, y1) = poly[(j + 1) % n];
                if (y0 <= y && y1 > y) || (y1 <= y && y0 > y) {
                    let t = (y - y0) / (y1 - y0);
                    xs.push(x0 + t * (x1 - x0));
                }
            }
        }
        if xs.len() < 2 {
            continue;
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in xs.chunks_exact(2) {
            let x_start = (pair[0].floor() as isize).clamp(0, size as isize) as usize;
            let x_end = (pair[1].ceil() as isize).clamp(0, size as isize) as usize;
            for px in x_start..x_end {
                let idx = (py * size + px) * 4;
                buf[idx] = (rgba[0] as f32 * alpha + buf[idx] as f32 * inv).round() as u8;
                buf[idx + 1] = (rgba[1] as f32 * alpha + buf[idx + 1] as f32 * inv).round() as u8;
                buf[idx + 2] = (rgba[2] as f32 * alpha + buf[idx + 2] as f32 * inv).round() as u8;
                buf[idx + 3] = 255;
                painted += 1;
            }
        }
    }
    painted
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

    #[test]
    fn parses_and_rasterizes_svg_path_subpaths() {
        let polys = parse_svg_path_subpaths("M 10 10 L 90 10 L 90 90 L 10 90 Z");
        assert_eq!(polys.len(), 1);
        let mut buf = vec![255u8; 64 * 64 * 4];
        let scaled = vec![vec![(8.0, 8.0), (56.0, 8.0), (56.0, 56.0), (8.0, 56.0)]];
        let painted = rasterize_polygons_evenodd(&mut buf, 64, &scaled, [0x22, 0x88, 0xEE, 0xFF]);
        assert!(painted > 1000);

        let arc_polys = parse_svg_path_subpaths("M 10 50 A 40 40 0 0 1 90 50 L 90 90 L 10 90 Z");
        assert_eq!(arc_polys.len(), 1);
        assert!(arc_polys[0].len() >= 6);
    }

    #[test]
    fn handles_malformed_zip_axml_and_arsc_without_panicking() {
        // Overflowing central directory name_len / extra_len
        let mut bad_cd = vec![0u8; 48];
        bad_cd[0..4].copy_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        bad_cd[28..30].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(parse_zip_central_directory(&bad_cd).is_empty());

        // Overflowing local chunk comp_size
        let mut bad_local = vec![0u8; 32];
        bad_local[0..4].copy_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        assert!(extract_entry_from_local_chunk(&bad_local, 0, usize::MAX).is_err());

        // Malformed AXML with huge attr_start/header_size
        let mut bad_axml = vec![0u8; 40];
        bad_axml[0..2].copy_from_slice(&0x0003u16.to_le_bytes());
        bad_axml[8..10].copy_from_slice(&0x0102u16.to_le_bytes());
        bad_axml[10..12].copy_from_slice(&0xFFFFu16.to_le_bytes());
        bad_axml[12..16].copy_from_slice(&32u32.to_le_bytes());
        assert!(parse_axml_icon_res_ids(&bad_axml).is_empty());
        assert!(parse_adaptive_icon_drawable_ids(&bad_axml).is_empty());
        assert!(rasterize_vector_axml(&bad_axml, 64).is_none());

        // Malformed ARSC with invalid package header size and truncated string pool
        let mut bad_arsc = vec![0u8; 40];
        bad_arsc[0..2].copy_from_slice(&0x0002u16.to_le_bytes());
        bad_arsc[2..4].copy_from_slice(&12u16.to_le_bytes());
        bad_arsc[12..14].copy_from_slice(&0x0200u16.to_le_bytes());
        bad_arsc[14..16].copy_from_slice(&4u16.to_le_bytes()); // < 12
        bad_arsc[16..20].copy_from_slice(&16u32.to_le_bytes());
        assert!(resolve_arsc_res_paths(&bad_arsc, 0x7f01_0000).is_empty());

        let mut bad_pool = vec![0u8; 36];
        bad_pool[2..4].copy_from_slice(&28u16.to_le_bytes());
        bad_pool[8..12].copy_from_slice(&1u32.to_le_bytes());
        bad_pool[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(parse_res_string_pool(&bad_pool), vec![String::new()]);
    }
}
