use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const DEFAULT_HTTP_PORT: u16 = 47821;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaEntry {
    pub url: String,
    pub file_name: String,
    pub name: String,
    pub kind: String,
    pub size: u64,
    pub added_at: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserMediaCatalog {
    pub images: Vec<MediaEntry>,
    pub videos: Vec<MediaEntry>,
    pub audios: Vec<MediaEntry>,
}

#[derive(Clone, Debug)]
pub struct OverlayDirective {
    pub scope: String,          // "chrome_bar" | "smart_full" | "always_full" | "off"
    pub opacity_pct: i32,       // 5..75
    pub fill_mode: String,      // "scale" | "plain" | "tile"
    pub smart_glow: bool,
    pub autopause: bool,
    pub toolbar_height_px: i32, // 72..180
    pub video_rel_path: String, // e.g. "assets/videos/vidlff.mp4" or "user_media/..."
    pub border_hex: String,     // e.g. "#38bdf8"
    pub dwm_border_enabled: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabRuntimeState {
    #[serde(default)]
    pub is_new_tab: bool,
    #[serde(default)]
    pub is_dark: bool,
    #[serde(default)]
    pub is_fullscreen_video: bool,
    #[serde(default)]
    pub border_hex: String,
}

pub fn resolve_root_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(bin_dir) = exe.parent()
    {
        if bin_dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin"))
            && let Some(parent) = bin_dir.parent()
        {
            return parent.to_path_buf();
        }
        // Fallback when running from target/release during dev tests
        for anc in bin_dir.ancestors() {
            if anc.join("assets").is_dir() && anc.join("extension").is_dir() {
                return anc.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn default_config_map() -> Map<String, Value> {
    let json = serde_json::json!({
        "themeName": "One Piece Sunny",
        "accentColor": "#38bdf8",
        "wpEnabled": true,
        "wpMode": "video",
        "dimming": 32,
        "glassBlur": 8,
        "inputStyle": "sync",
        "customWp": "",
        "customVideo": "assets/videos/vidlff.mp4",
        "bootMode": "session",
        "sketchReveal": true,
        "tawaGreeting": true,
        "customGreetings": [
            "Chào mừng Sensei quay lại — hôm nay mình mở gì đây?",
            "Hydro Chrome sẵn sàng • Mọi ý tưởng bắt đầu từ một tab mới."
        ],
        "taskVoiceEnabled": true,
        "taskVoiceVol": 75,
        "overlayScope": "chrome_bar",
        "overlayOpacity": 34,
        "overlayFill": "scale",
        "overlaySmartGlow": true,
        "overlayAutoPause": true,
        "overlayToolbarPx": 124,
        "dwmBorderEnabled": true,
        "webScrollbars": true,
        "webDarkGlass": false,
        "clock24h": true,
        "searchEngine": "google"
    });
    json.as_object().cloned().unwrap_or_default()
}

pub fn config_path(root: &Path) -> PathBuf {
    root.join("config.json")
}

pub fn read_config(root: &Path) -> Map<String, Value> {
    let mut base = default_config_map();
    let path = config_path(root);
    if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&raw)
    {
        for (k, v) in obj {
            base.insert(k, v);
        }
    }
    base
}

pub fn save_config_patch(root: &Path, patch: &Map<String, Value>) -> io_res!(Map<String, Value>) {
    let mut merged = read_config(root);
    for (k, v) in patch {
        merged.insert(k.clone(), v.clone());
    }
    let path = config_path(root);
    let tmp = root.join("config.json.tmp");
    let serialized = serde_json::to_string_pretty(&Value::Object(merged.clone()))
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    fs::write(&tmp, serialized)?;
    if let Err(_) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&path);
        fs::rename(&tmp, &path)?;
    }
    Ok(merged)
}

#[macro_export]
macro_rules! io_res {
    ($t:ty) => {
        std::io::Result<$t>
    };
}
pub(crate) use io_res;

pub fn theme_default_video(theme_name: &str) -> &'static str {
    match theme_name {
        "Furina Live" => "assets/videos/furina_live.mp4",
        "Gemini-chan Live" => "assets/videos/geminichan_live.mp4",
        "Sasuke Sharingan" => "assets/videos/sasuke_sharingan_rinnegan_live.mp4",
        "WLOP Cosmic" => "",
        "Midnight Obsidian" => "",
        _ => "assets/videos/vidlff.mp4",
    }
}

pub fn theme_border_hex(theme_name: &str) -> &'static str {
    match theme_name {
        "Furina Live" => "#38bdf8",
        "Gemini-chan Live" => "#c084fc",
        "WLOP Cosmic" => "#fbbf24",
        "Sasuke Sharingan" => "#ef4444",
        "Midnight Obsidian" => "#a78bfa",
        _ => "#38bdf8",
    }
}

pub fn directive_from_config(cfg: &Map<String, Value>, tab_state: &TabRuntimeState) -> OverlayDirective {
    let str_val = |key: &str, def: &str| -> String {
        cfg.get(key)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| def.to_string())
    };
    let bool_val = |key: &str, def: bool| -> bool {
        cfg.get(key).and_then(|v| v.as_bool()).unwrap_or(def)
    };
    let i32_val = |key: &str, def: i32| -> i32 {
        cfg.get(key)
            .and_then(|v| v.as_i64())
            .map(|n| n as i32)
            .unwrap_or(def)
    };

    let theme_name = str_val("themeName", "One Piece Sunny");
    let wp_enabled = bool_val("wpEnabled", true);
    let wp_mode = str_val("wpMode", "video");
    let raw_scope = str_val("overlayScope", "chrome_bar");
    let custom_video = str_val("customVideo", "");
    let fallback_vid = theme_default_video(&theme_name);
    let video_rel = if !wp_enabled {
        String::new()
    } else if !custom_video.trim().is_empty() {
        custom_video
    } else if wp_mode == "video" {
        fallback_vid.to_string()
    } else {
        String::new()
    };

    let base_opacity = i32_val("overlayOpacity", 34).clamp(5, 75);
    let eff_scope = if !wp_enabled || video_rel.is_empty() {
        "off".to_string()
    } else if raw_scope == "smart_full" && (tab_state.is_new_tab || tab_state.is_fullscreen_video) {
        "chrome_bar".to_string()
    } else if raw_scope == "always_full" && tab_state.is_fullscreen_video {
        "off".to_string()
    } else {
        raw_scope.clone()
    };

    let eff_opacity = if eff_scope == "smart_full" && !tab_state.is_dark {
        (base_opacity / 2).max(10)
    } else {
        base_opacity
    };

    let accent = if !tab_state.border_hex.is_empty() {
        tab_state.border_hex.clone()
    } else {
        str_val("accentColor", theme_border_hex(&theme_name))
    };

    OverlayDirective {
        scope: eff_scope,
        opacity_pct: eff_opacity,
        fill_mode: str_val("overlayFill", "scale"),
        smart_glow: bool_val("overlaySmartGlow", true),
        autopause: bool_val("overlayAutoPause", true),
        toolbar_height_px: i32_val("overlayToolbarPx", 124).clamp(56, 260),
        video_rel_path: video_rel,
        border_hex: accent,
        dwm_border_enabled: bool_val("dwmBorderEnabled", true),
    }
}

pub fn media_kind_for_ext(name: &str) -> Option<&'static str> {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())?;
    match ext.as_str() {
        "webp" | "png" | "jpg" | "jpeg" | "gif" | "svg" | "bmp" => Some("image"),
        "mp4" | "webm" | "mov" | "m4v" | "mkv" => Some("video"),
        "mp3" | "ogg" | "wav" | "m4a" | "aac" | "flac" => Some("audio"),
        _ => None,
    }
}

pub fn mime_for_path(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "webp" => "image/webp",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "json" => "application/json; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        _ => "application/octet-stream",
    }
}

pub fn strip_ts_prefix(name: &str) -> String {
    if let Some((head, tail)) = name.split_once('_')
        && head.len() >= 10
        && head.bytes().all(|b| b.is_ascii_digit())
    {
        return tail.to_string();
    }
    name.to_string()
}

pub fn normalize_user_media_name(input: &str) -> String {
    let mut s = input.trim();
    if let Some(pos) = s.rfind("user_media/") {
        s = &s[pos + "user_media/".len()..];
    }
    if let Some(pos) = s.find(['?', '#']) {
        s = &s[..pos];
    }
    let dec = percent_decode(s);
    Path::new(&dec)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty() && *n != "." && *n != "..")
        .unwrap_or("")
        .to_string()
}

pub fn sanitize_upload_filename(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("custom.bin");
    let clean: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() || clean == "." || clean == ".." {
        "custom.bin".to_string()
    } else {
        clean
    }
}

pub fn percent_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = b >> 4;
            let lo = b & 0xf;
            out.push(char::from_digit(hi as u32, 16).unwrap().to_ascii_uppercase());
            out.push(char::from_digit(lo as u32, 16).unwrap().to_ascii_uppercase());
        }
    }
    out
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            )
        {
            out.push(((h << 4) | l) as u8);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn blake3_file_hex(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    std::io::copy(&mut file, &mut hasher).ok()?;
    Some(hasher.finalize().to_hex().to_string())
}

pub fn scan_user_media(root: &Path) -> UserMediaCatalog {
    let dir = root.join("user_media");
    let mut catalog = UserMediaCatalog::default();
    let Ok(entries) = fs::read_dir(&dir) else {
        return catalog;
    };

    let cfg = read_config(root);
    let active_wp = normalize_user_media_name(cfg.get("customWp").and_then(|v| v.as_str()).unwrap_or(""));
    let active_vid = normalize_user_media_name(cfg.get("customVideo").and_then(|v| v.as_str()).unwrap_or(""));

    let mut by_hash: HashMap<String, (MediaEntry, bool)> = HashMap::new();
    for ent in entries.flatten() {
        let path = ent.path();
        if !path.is_file() {
            continue;
        }
        let Some(fname) = ent.file_name().to_str().map(|s| s.to_string()) else {
            continue;
        };
        let Some(kind) = media_kind_for_ext(&fname) else {
            continue;
        };
        let Ok(meta) = ent.metadata() else {
            continue;
        };
        let added_at = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let Some(hash) = blake3_file_hex(&path) else {
            continue;
        };
        let entry = MediaEntry {
            url: format!("user_media/{}", percent_encode_component(&fname)),
            name: strip_ts_prefix(&fname),
            file_name: fname.clone(),
            kind: kind.to_string(),
            size: meta.len(),
            added_at,
        };
        let is_active = fname == active_wp || fname == active_vid;
        match by_hash.get_mut(&hash) {
            None => {
                by_hash.insert(hash, (entry, is_active));
            }
            Some((prev, prev_act)) => {
                if (is_active && !*prev_act) || (!*prev_act && entry.added_at > prev.added_at) {
                    *prev = entry;
                    *prev_act = is_active;
                }
            }
        }
    }

    for (item, _) in by_hash.into_values() {
        match item.kind.as_str() {
            "image" => catalog.images.push(item),
            "video" => catalog.videos.push(item),
            "audio" => catalog.audios.push(item),
            _ => {}
        }
    }
    catalog.images.sort_by(|a, b| b.added_at.cmp(&a.added_at));
    catalog.videos.sort_by(|a, b| b.added_at.cmp(&a.added_at));
    catalog.audios.sort_by(|a, b| b.added_at.cmp(&a.added_at));
    catalog
}
