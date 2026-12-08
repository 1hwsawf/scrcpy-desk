//! Pure-Rust UI builder for Scrcpy Desk (ported from `web/build_ui.py` via `rust-anything`).
//!
//! Assembles `web/dist/index.html` from `web/ios26_base.html` and `web/scrcpy_integration.js`:
//! - Applies all iOS 26 Liquid Glass shell, widget, Dynamic Island, Control Center,
//!   Notification Center, Spotlight, and native WebView2 bridge patches
//! - Compiles offline Tailwind CSS v3 inline (with automatic fallback to cached
//!   `<style id="tw-offline">` when offline or when `npx` is unavailable)
//! - Validates every `<script>` block with `node --check`

mod patches;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

pub const APP_VERSION: &str = "0.3.3";

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Result<Self, String> {
        let base = env::temp_dir();
        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        for attempt in 0u32..1000 {
            let candidate = base.join(format!("{prefix}_{pid}_{nanos}_{attempt}"));
            match fs::create_dir(&candidate) {
                Ok(()) => return Ok(Self { path: candidate }),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(err) => {
                    return Err(format!(
                        "Failed to create temp dir {}: {err}",
                        candidate.display()
                    ));
                }
            }
        }
        Err("Failed to allocate unique temporary directory".to_string())
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Replaces the first occurrence of `old` in `text` with `new`.
/// Matches Python's `replace_once` error behavior when `old` is absent.
pub fn replace_once(text: &str, old: &str, new: &str, label: &str) -> Result<String, String> {
    let Some(idx) = text.find(old) else {
        return Err(format!("Anchor not found for patch: {label}"));
    };
    let mut out = String::with_capacity(text.len() - old.len() + new.len());
    out.push_str(&text[..idx]);
    out.push_str(new);
    out.push_str(&text[idx + old.len()..]);
    Ok(out)
}

/// Extracts cached offline Tailwind CSS from `<style id="tw-offline">(.*?)</style>`.
pub fn extract_offline_tailwind(html: &str) -> Option<&str> {
    const START_TAG: &str = r#"<style id="tw-offline">"#;
    const END_TAG: &str = "</style>";
    let start = html.find(START_TAG)? + START_TAG.len();
    let end = html[start..].find(END_TAG)? + start;
    Some(&html[start..end])
}

/// Extracts the inner body of every `<script(?:\s[^>]*)?>(.*?)</script>` block (non-greedy).
pub fn extract_script_blocks(html: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
    let mut cursor = 0;
    const OPEN: &str = "<script";
    const CLOSE: &str = "</script>";

    while let Some(rel_start) = html[cursor..].find(OPEN) {
        let tag_start = cursor + rel_start;
        let after_open = tag_start + OPEN.len();
        let rest = &html[after_open..];
        let Some(first_byte) = rest.as_bytes().first().copied() else {
            break;
        };
        if first_byte != b'>' && !first_byte.is_ascii_whitespace() {
            cursor = after_open;
            continue;
        }
        let Some(rel_gt) = rest.find('>') else {
            break;
        };
        let content_start = after_open + rel_gt + 1;
        let Some(rel_close) = html[content_start..].find(CLOSE) else {
            break;
        };
        let content_end = content_start + rel_close;
        blocks.push(&html[content_start..content_end]);
        cursor = content_end + CLOSE.len();
    }

    blocks
}

/// Formats an integer with ASCII comma thousands separators (matching Python `{n:,}`).
pub fn format_with_commas(n: usize) -> String {
    let digits = n.to_string();
    let bytes = digits.as_bytes();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, &b) in bytes.iter().enumerate() {
        if idx > 0 && (bytes.len() - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

fn user_home_dir() -> PathBuf {
    if let Ok(home) = env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home);
        }
    }
    if let Ok(profile) = env::var("USERPROFILE") {
        if !profile.is_empty() {
            return PathBuf::from(profile);
        }
    }
    env::temp_dir()
}

fn resolve_project_root() -> Result<PathBuf, String> {
    if let Ok(cwd) = env::current_dir() {
        if cwd.join("web").join("ios26_base.html").is_file() {
            return Ok(cwd);
        }
    }
    if let Ok(exe) = env::current_exe() {
        for ancestor in exe.ancestors() {
            if ancestor.join("web").join("ios26_base.html").is_file() {
                return Ok(ancestor.to_path_buf());
            }
        }
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for ancestor in manifest_dir.ancestors() {
        if ancestor.join("web").join("ios26_base.html").is_file() {
            return Ok(ancestor.to_path_buf());
        }
    }
    Err("Could not locate project root containing web/ios26_base.html".to_string())
}

fn npx_command() -> &'static str {
    if cfg!(windows) {
        "npx.cmd"
    } else {
        "npx"
    }
}

fn node_command() -> &'static str {
    if cfg!(windows) {
        "node.exe"
    } else {
        "node"
    }
}

fn compile_tailwind(html: &str, out_html: &Path) -> Result<String, String> {
    let td = TempDir::new("sd_tw")?;
    let scan_html = td.path().join("scan.html");
    let in_css = td.path().join("input.css");
    let out_css = td.path().join("tailwind.min.css");

    fs::write(&scan_html, html)
        .map_err(|e| format!("Failed to write {}: {e}", scan_html.display()))?;
    fs::write(
        &in_css,
        "@tailwind base;\n@tailwind components;\n@tailwind utilities;\n",
    )
    .map_err(|e| format!("Failed to write {}: {e}", in_css.display()))?;

    let home = user_home_dir();
    let npm_prefix = home.join(".npm-global");
    let _ = fs::create_dir_all(npm_prefix.join("lib"));
    let npm_cache = home.join(".npm-cache");

    let mut cmd = Command::new(npx_command());
    cmd.args([
        "-y",
        "tailwindcss@3.4.17",
        "-i",
        in_css.to_str().ok_or("Invalid UTF-8 path for input.css")?,
        "-o",
        out_css
            .to_str()
            .ok_or("Invalid UTF-8 path for tailwind.min.css")?,
        "--content",
        scan_html
            .to_str()
            .ok_or("Invalid UTF-8 path for scan.html")?,
        "--minify",
    ]);

    if env::var_os("npm_config_prefix").is_none() {
        cmd.env("npm_config_prefix", &npm_prefix);
    }
    if env::var_os("npm_config_cache").is_none() {
        cmd.env("npm_config_cache", &npm_cache);
    }

    let tw_result = cmd
        .status()
        .map_err(|e| format!("Failed to spawn {}: {e}", npx_command()))
        .and_then(|status| {
            if status.success() {
                fs::read_to_string(&out_css)
                    .map_err(|e| format!("Failed to read {}: {e}", out_css.display()))
            } else {
                Err(format!("Tailwind CLI exited with status {status}"))
            }
        });

    match tw_result {
        Ok(css) => Ok(css),
        Err(exc) => {
            if out_html.is_file() {
                let prev_html = fs::read_to_string(out_html)
                    .map_err(|e| format!("Failed to read cached {}: {e}", out_html.display()))?;
                if let Some(cached) = extract_offline_tailwind(&prev_html) {
                    println!(
                        "[warn] Tailwind CLI failed ({exc}); reusing cached offline Tailwind CSS."
                    );
                    return Ok(cached.to_string());
                }
            }
            Err(exc)
        }
    }
}

fn verify_scripts_with_node(html: &str) -> Result<usize, String> {
    let scripts = extract_script_blocks(html);
    let td = TempDir::new("sd_js_check")?;
    for (idx, code) in scripts.iter().enumerate() {
        if code.trim().is_empty() {
            continue;
        }
        let js_file = td.path().join(format!("block_{idx}.js"));
        fs::write(&js_file, code)
            .map_err(|e| format!("Failed to write {}: {e}", js_file.display()))?;
        let status = Command::new(node_command())
            .arg("--check")
            .arg(&js_file)
            .status()
            .map_err(|e| format!("Failed to run `node --check`: {e}"))?;
        if !status.success() {
            return Err(format!(
                "JavaScript syntax check failed for script block {idx} (exit {status})"
            ));
        }
    }
    Ok(scripts.len())
}

fn run() -> Result<(), String> {
    let root = resolve_project_root()?;
    let web = root.join("web");
    let base_html_path = web.join("ios26_base.html");
    let integration_js_path = web.join("scrcpy_integration.js");
    let out_html = web.join("dist").join("index.html");

    let mut html = fs::read_to_string(&base_html_path)
        .map_err(|e| format!("Failed to read {}: {e}", base_html_path.display()))?;
    let integration_js = fs::read_to_string(&integration_js_path)
        .map_err(|e| format!("Failed to read {}: {e}", integration_js_path.display()))?;

    for patch in patches::PATCHES {
        html = replace_once(&html, patch.old, patch.new, patch.label)?;
    }

    let injected_tail = format!(
        "    requestAnimationFrame(sweepClockSecondHand);\n{}\n  </script>\n  <script>\n{}\n  </script>",
        patches::BRIDGE_HOOKS,
        integration_js
    );
    html = replace_once(
        &html,
        "    requestAnimationFrame(sweepClockSecondHand);\n  </script>",
        &injected_tail,
        "inject_bridge_and_integration",
    )?;

    let tw_css = compile_tailwind(&html, &out_html)?;

    html = replace_once(
        &html,
        "  <script src=\"https://cdn.tailwindcss.com\"></script>\n",
        "",
        "remove_tailwind_cdn",
    )?;
    let head_injection = format!(
        "  <style id=\"tw-offline\">{tw_css}</style>\n{}\n</head>",
        patches::SHELL_OVERRIDE_CSS
    );
    html = replace_once(
        &html,
        "</head>",
        &head_injection,
        "inject_offline_tailwind_and_shell_css",
    )?;

    if let Some(parent) = out_html.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    fs::write(&out_html, &html)
        .map_err(|e| format!("Failed to write {}: {e}", out_html.display()))?;

    println!(
        "Wrote {} ({} bytes, offline Tailwind CSS: {} bytes)",
        out_html.display(),
        format_with_commas(html.chars().count()),
        format_with_commas(tw_css.chars().count())
    );

    let script_count = verify_scripts_with_node(&html)?;
    println!("Verified {script_count} script block(s) with node --check: OK!");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_once_replaces_first_occurrence_only() {
        let out = replace_once("a foo b foo c", "foo", "bar", "test").unwrap();
        assert_eq!(out, "a bar b foo c");
    }

    #[test]
    fn replace_once_errors_when_anchor_missing() {
        let err = replace_once("hello", "missing", "x", "my_patch").unwrap_err();
        assert_eq!(err, "Anchor not found for patch: my_patch");
    }

    #[test]
    fn extract_offline_tailwind_handles_multiline_css() {
        let html = "<head><style id=\"tw-offline\">.a{color:red}\n.b{display:flex}</style></head>";
        assert_eq!(
            extract_offline_tailwind(html),
            Some(".a{color:red}\n.b{display:flex}")
        );
        assert_eq!(extract_offline_tailwind("<head></head>"), None);
    }

    #[test]
    fn extract_script_blocks_handles_attributes_and_ignores_similar_tags() {
        let html = r#"<scripting>nope</scripting><script>const a = 1;</script><script type="module" defer>
const b = 2;
</script><script></script>"#;
        let blocks = extract_script_blocks(html);
        assert_eq!(blocks, vec!["const a = 1;", "\nconst b = 2;\n", ""]);
    }

    #[test]
    fn format_with_commas_matches_python_grouping() {
        assert_eq!(format_with_commas(0), "0");
        assert_eq!(format_with_commas(999), "999");
        assert_eq!(format_with_commas(1_000), "1,000");
        assert_eq!(format_with_commas(43_473), "43,473");
        assert_eq!(format_with_commas(980_391), "980,391");
        assert_eq!(format_with_commas(1_234_567), "1,234,567");
    }
}
