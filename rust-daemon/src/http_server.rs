use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use crate::config::{
    DEFAULT_HTTP_PORT, OverlayDirective, TabRuntimeState, blake3_file_hex, directive_from_config,
    media_kind_for_ext, mime_for_path, normalize_user_media_name, percent_decode,
    percent_encode_component, read_config, sanitize_upload_filename, save_config_patch,
    scan_user_media, strip_ts_prefix,
};

const MAX_UPLOAD_BYTES: usize = 120 * 1024 * 1024;
const MAX_JSON_BYTES: usize = 512 * 1024;

pub struct ServerBridge {
    pub root: PathBuf,
    pub stop: Arc<AtomicBool>,
    pub overlay_hwnd: Mutex<isize>,
    pub tab_state: Mutex<TabRuntimeState>,
    pub directive: Mutex<OverlayDirective>,
    pub chrome_hwnd: Mutex<isize>,
}

impl ServerBridge {
    pub fn new(root: PathBuf, stop: Arc<AtomicBool>) -> Self {
        let cfg = read_config(&root);
        let ts = TabRuntimeState::default();
        let dir = directive_from_config(&cfg, &ts);
        Self {
            root,
            stop,
            overlay_hwnd: Mutex::new(0),
            tab_state: Mutex::new(ts),
            directive: Mutex::new(dir),
            chrome_hwnd: Mutex::new(0),
        }
    }

    pub fn notify_overlay(&self) {
        let cfg = read_config(&self.root);
        let ts = self.tab_state.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let dir = directive_from_config(&cfg, &ts);
        *self.directive.lock().unwrap_or_else(|e| e.into_inner()) = dir;
        let hwnd = *self.overlay_hwnd.lock().unwrap_or_else(|e| e.into_inner());
        if hwnd != 0 {
            crate::overlay::post_config_refresh(hwnd);
        }
    }
}

pub fn spawn_http_server(bridge: Arc<ServerBridge>) -> Option<thread::JoinHandle<()>> {
    let addr = format!("127.0.0.1:{}", DEFAULT_HTTP_PORT);
    let listener = TcpListener::bind(&addr).ok()?;
    let _ = listener.set_nonblocking(true);

    Some(thread::spawn(move || {
        while !bridge.stop.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let b = Arc::clone(&bridge);
                    thread::spawn(move || handle_client(stream, &b));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(20));
                }
                Err(_) => {
                    thread::sleep(Duration::from_millis(50));
                }
            }
        }
    }))
}

fn is_allowed_origin(origin: &str) -> bool {
    if origin.is_empty() {
        return true;
    }
    origin.starts_with("chrome-extension://")
        || origin.starts_with("http://127.0.0.1")
        || origin.starts_with("http://localhost")
        || origin.starts_with("chrome://")
}

fn cors_origin_value(origin: &str) -> &str {
    if !origin.is_empty() && is_allowed_origin(origin) {
        origin
    } else {
        "null"
    }
}

fn write_json(stream: &mut TcpStream, status: &str, origin: &str, body: &Value) {
    let payload = body.to_string();
    let cors = cors_origin_value(origin);
    let hdr = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: application/json; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Access-Control-Allow-Origin: {cors}\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type, Range\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n",
        payload.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(payload.as_bytes());
}

fn write_text(stream: &mut TcpStream, status: &str, origin: &str, body: &str) {
    let cors = cors_origin_value(origin);
    let hdr = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Access-Control-Allow-Origin: {cors}\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body.as_bytes());
}

fn handle_client(stream: TcpStream, bridge: &ServerBridge) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut writer = stream;

    let mut req_line = String::new();
    if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("/");

    let mut content_length: usize = 0;
    let mut range_hdr = String::new();
    let mut origin = String::new();

    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            let val = v.trim();
            match kl.as_str() {
                "content-length" => content_length = val.parse().unwrap_or(0),
                "range" => range_hdr = val.to_string(),
                "origin" => origin = val.to_string(),
                _ => {}
            }
        }
    }

    if method.eq_ignore_ascii_case("OPTIONS") {
        let cors = cors_origin_value(&origin);
        let hdr = format!(
            "HTTP/1.1 204 No Content\r\n\
             Access-Control-Allow-Origin: {cors}\r\n\
             Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
             Access-Control-Allow-Headers: Content-Type, Range\r\n\
             Connection: close\r\n\r\n"
        );
        let _ = writer.write_all(hdr.as_bytes());
        return;
    }

    if !is_allowed_origin(&origin) {
        write_text(&mut writer, "403 Forbidden", "", "Origin denied");
        return;
    }

    let (raw_path, raw_query) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target, ""),
    };
    let path = percent_decode(raw_path);

    match (method, path.as_str()) {
        ("GET", "/ping") | ("GET", "/health") => {
            let chw = *bridge.chrome_hwnd.lock().unwrap_or_else(|e| e.into_inner());
            let dir = bridge.directive.lock().unwrap_or_else(|e| e.into_inner()).clone();
            write_json(
                &mut writer,
                "200 OK",
                &origin,
                &json!({
                    "ok": true,
                    "version": "1.0.0",
                    "port": DEFAULT_HTTP_PORT,
                    "chromeHwnd": chw,
                    "overlayScope": dir.scope,
                    "overlayActive": dir.scope != "off" && chw != 0,
                }),
            );
        }
        ("GET", "/config") => {
            let cfg = read_config(&bridge.root);
            let media = scan_user_media(&bridge.root);
            write_json(
                &mut writer,
                "200 OK",
                &origin,
                &json!({
                    "ok": true,
                    "config": Value::Object(cfg),
                    "userMedia": media,
                }),
            );
        }
        ("GET", "/user_media_list") => {
            let media = scan_user_media(&bridge.root);
            write_json(
                &mut writer,
                "200 OK",
                &origin,
                &json!({
                    "ok": true,
                    "images": media.images,
                    "videos": media.videos,
                    "audios": media.audios,
                }),
            );
        }
        ("POST", "/config") => {
            let Some(body) = read_body_limited(&mut reader, content_length, MAX_JSON_BYTES) else {
                write_json(&mut writer, "413 Payload Too Large", &origin, &json!({ "error": "Payload too large" }));
                return;
            };
            match serde_json::from_slice::<Value>(&body) {
                Ok(Value::Object(patch)) => match save_config_patch(&bridge.root, &patch) {
                    Ok(merged) => {
                        bridge.notify_overlay();
                        write_json(
                            &mut writer,
                            "200 OK",
                            &origin,
                            &json!({ "ok": true, "config": Value::Object(merged) }),
                        );
                    }
                    Err(e) => {
                        write_json(&mut writer, "500 Internal Server Error", &origin, &json!({ "error": e.to_string() }));
                    }
                },
                _ => write_json(&mut writer, "400 Bad Request", &origin, &json!({ "error": "Invalid JSON object" })),
            }
        }
        ("POST", "/tab_state") => {
            let Some(body) = read_body_limited(&mut reader, content_length, MAX_JSON_BYTES) else {
                write_json(&mut writer, "413 Payload Too Large", &origin, &json!({ "error": "Payload too large" }));
                return;
            };
            if let Ok(ts) = serde_json::from_slice::<TabRuntimeState>(&body) {
                *bridge.tab_state.lock().unwrap_or_else(|e| e.into_inner()) = ts;
                bridge.notify_overlay();
                write_json(&mut writer, "200 OK", &origin, &json!({ "ok": true }));
            } else {
                write_json(&mut writer, "400 Bad Request", &origin, &json!({ "error": "Invalid tab state" }));
            }
        }
        ("POST", "/upload") => {
            handle_upload(&mut reader, &mut writer, content_length, raw_query, &origin, bridge);
        }
        ("POST", "/delete_media") => {
            handle_delete_media(&mut reader, &mut writer, content_length, raw_query, &origin, bridge);
        }
        ("POST", "/action") => {
            let Some(body) = read_body_limited(&mut reader, content_length, MAX_JSON_BYTES) else {
                write_json(&mut writer, "413 Payload Too Large", &origin, &json!({ "error": "Payload too large" }));
                return;
            };
            let cmd = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|v| v.get("cmd").and_then(|c| c.as_str()).map(|s| s.to_string()))
                .unwrap_or_default();
            match cmd.as_str() {
                "refresh_overlay" => {
                    bridge.notify_overlay();
                    write_json(&mut writer, "200 OK", &origin, &json!({ "ok": true }));
                }
                "shutdown" => {
                    bridge.stop.store(true, Ordering::Release);
                    let hwnd = *bridge.overlay_hwnd.lock().unwrap_or_else(|e| e.into_inner());
                    if hwnd != 0 {
                        crate::overlay::post_quit(hwnd);
                    }
                    write_json(&mut writer, "200 OK", &origin, &json!({ "ok": true }));
                }
                _ => write_json(&mut writer, "400 Bad Request", &origin, &json!({ "error": "Unknown action" })),
            }
        }
        ("GET", p) if p.starts_with("/assets/") || p.starts_with("/user_media/") => {
            serve_static_file(&mut writer, &bridge.root, p, &range_hdr, &origin);
        }
        _ => write_text(&mut writer, "404 Not Found", &origin, "Not found"),
    }
}

fn read_body_limited<R: Read>(reader: &mut R, content_length: usize, max_bytes: usize) -> Option<Vec<u8>> {
    if content_length > max_bytes {
        return None;
    }
    let mut buf = vec![0u8; content_length];
    if content_length > 0 && reader.read_exact(&mut buf).is_err() {
        return None;
    }
    Some(buf)
}

fn query_param(query: &str, key: &str) -> String {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k.eq_ignore_ascii_case(key)
        {
            return percent_decode(v);
        }
    }
    String::new()
}

fn handle_upload<R: Read>(
    reader: &mut R,
    writer: &mut TcpStream,
    content_length: usize,
    raw_query: &str,
    origin: &str,
    bridge: &ServerBridge,
) {
    let Some(buf) = read_body_limited(reader, content_length, MAX_UPLOAD_BYTES) else {
        write_json(writer, "413 Payload Too Large", origin, &json!({ "error": "File too large (max 120MB)" }));
        return;
    };
    if buf.is_empty() {
        write_json(writer, "400 Bad Request", origin, &json!({ "error": "Empty upload" }));
        return;
    }

    let raw_name = query_param(raw_query, "name");
    let clean_base = sanitize_upload_filename(if raw_name.is_empty() { "media.bin" } else { &raw_name });
    let user_media_dir = bridge.root.join("user_media");
    if let Err(e) = fs::create_dir_all(&user_media_dir) {
        write_json(writer, "500 Internal Server Error", origin, &json!({ "error": e.to_string() }));
        return;
    }

    let upload_hash = blake3::hash(&buf).to_hex().to_string();
    if let Ok(entries) = fs::read_dir(&user_media_dir) {
        for ent in entries.flatten() {
            let p = ent.path();
            if p.is_file()
                && p.metadata().map(|m| m.len() == buf.len() as u64).unwrap_or(false)
                && blake3_file_hex(&p).as_deref() == Some(upload_hash.as_str())
                && let Some(fname) = ent.file_name().to_str()
            {
                let url = format!("user_media/{}", percent_encode_component(fname));
                write_json(
                    writer,
                    "200 OK",
                    origin,
                    &json!({
                        "ok": true,
                        "duplicate": true,
                        "url": url,
                        "fileName": fname,
                        "name": strip_ts_prefix(fname),
                        "kind": media_kind_for_ext(fname).unwrap_or("image"),
                    }),
                );
                return;
            }
        }
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(1796000000000);
    let fname = format!("{ts}_{clean_base}");
    let dest = user_media_dir.join(&fname);
    if let Err(e) = fs::write(&dest, &buf) {
        write_json(writer, "500 Internal Server Error", origin, &json!({ "error": e.to_string() }));
        return;
    }

    let url = format!("user_media/{}", percent_encode_component(&fname));
    write_json(
        writer,
        "200 OK",
        origin,
        &json!({
            "ok": true,
            "duplicate": false,
            "url": url,
            "fileName": fname,
            "name": strip_ts_prefix(&fname),
            "kind": media_kind_for_ext(&fname).unwrap_or("image"),
        }),
    );
}

fn handle_delete_media<R: Read>(
    reader: &mut R,
    writer: &mut TcpStream,
    content_length: usize,
    raw_query: &str,
    origin: &str,
    bridge: &ServerBridge,
) {
    let mut target_in = query_param(raw_query, "name");
    if target_in.is_empty() && content_length > 0 {
        let Some(body) = read_body_limited(reader, content_length, MAX_JSON_BYTES) else {
            write_json(writer, "413 Payload Too Large", origin, &json!({ "error": "Payload too large" }));
            return;
        };
        if let Ok(v) = serde_json::from_slice::<Value>(&body) {
            target_in = v
                .get("url")
                .or_else(|| v.get("fileName"))
                .or_else(|| v.get("name"))
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
        }
    }

    let fname = normalize_user_media_name(&target_in);
    if fname.is_empty() {
        write_json(writer, "400 Bad Request", origin, &json!({ "error": "Invalid media name" }));
        return;
    }

    let base_dir = bridge.root.join("user_media");
    let resolved = base_dir.join(&fname);
    let mut deleted = Vec::new();
    if resolved.is_file() {
        let target_hash = blake3_file_hex(&resolved);
        let target_size = resolved.metadata().map(|m| m.len()).ok();
        if let Ok(entries) = fs::read_dir(&base_dir) {
            for ent in entries.flatten() {
                let cp = ent.path();
                if !cp.is_file() {
                    continue;
                }
                let same_file = cp == resolved;
                let same_hash = target_size.is_some()
                    && target_hash.is_some()
                    && cp.metadata().map(|m| Some(m.len()) == target_size).unwrap_or(false)
                    && blake3_file_hex(&cp) == target_hash;
                if (same_file || same_hash) && fs::remove_file(&cp).is_ok()
                    && let Some(n) = ent.file_name().to_str()
                {
                    deleted.push(n.to_string());
                }
            }
        }
    }

    let cfg = read_config(&bridge.root);
    let mut patch = Map::new();
    let matches_del = |val: Option<&Value>| -> bool {
        let cur = val.and_then(|v| v.as_str()).unwrap_or("");
        let n = normalize_user_media_name(cur);
        !n.is_empty() && (n == fname || deleted.iter().any(|d| d == &n))
    };
    if matches_del(cfg.get("customWp")) {
        patch.insert("customWp".to_string(), Value::String(String::new()));
    }
    if matches_del(cfg.get("customVideo")) {
        patch.insert("customVideo".to_string(), Value::String(String::new()));
    }
    if !patch.is_empty() {
        let _ = save_config_patch(&bridge.root, &patch);
        bridge.notify_overlay();
    }

    let media = scan_user_media(&bridge.root);
    write_json(
        writer,
        "200 OK",
        origin,
        &json!({
            "ok": true,
            "deleted": deleted,
            "media": media,
        }),
    );
}

fn resolve_safe_subpath(base: &Path, rel: &str) -> Option<PathBuf> {
    let base_canon = fs::canonicalize(base).ok()?;
    let mut candidate = base.to_path_buf();
    for seg in rel.split(['/', '\\']) {
        if seg.is_empty() || seg == "." || seg == ".." {
            return None;
        }
        candidate.push(seg);
    }
    let file_canon = fs::canonicalize(&candidate).ok()?;
    if file_canon.starts_with(&base_canon) && file_canon.is_file() {
        Some(file_canon)
    } else {
        None
    }
}

fn serve_static_file(writer: &mut TcpStream, root: &Path, req_path: &str, range_hdr: &str, origin: &str) {
    let (base_sub, rel) = if let Some(r) = req_path.strip_prefix("/assets/") {
        (root.join("assets"), r)
    } else if let Some(r) = req_path.strip_prefix("/user_media/") {
        (root.join("user_media"), r)
    } else {
        write_text(writer, "404 Not Found", origin, "Not found");
        return;
    };

    let Some(file_path) = resolve_safe_subpath(&base_sub, rel) else {
        write_text(writer, "404 Not Found", origin, "Not found");
        return;
    };

    let Ok(mut file) = File::open(&file_path) else {
        write_text(writer, "404 Not Found", origin, "Not found");
        return;
    };
    let Ok(meta) = file.metadata() else {
        write_text(writer, "500 Internal Server Error", origin, "Stat error");
        return;
    };
    let size = meta.len();
    let mime = mime_for_path(&file_path);
    let cors = cors_origin_value(origin);

    if let Some(spec) = range_hdr.strip_prefix("bytes=")
        && let Some((start_s, end_s)) = spec.split_once('-')
    {
        let start = start_s.trim().parse::<u64>().unwrap_or(0);
        let end = if end_s.trim().is_empty() {
            size.saturating_sub(1)
        } else {
            end_s.trim().parse::<u64>().unwrap_or(size.saturating_sub(1)).min(size.saturating_sub(1))
        };
        if start >= size || end < start {
            let hdr = format!(
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{size}\r\nAccess-Control-Allow-Origin: {cors}\r\nConnection: close\r\n\r\n"
            );
            let _ = writer.write_all(hdr.as_bytes());
            return;
        }
        let len = end - start + 1;
        let hdr = format!(
            "HTTP/1.1 206 Partial Content\r\n\
             Content-Type: {mime}\r\n\
             Content-Range: bytes {start}-{end}/{size}\r\n\
             Accept-Ranges: bytes\r\n\
             Content-Length: {len}\r\n\
             Access-Control-Allow-Origin: {cors}\r\n\
             Cache-Control: public, max-age=3600\r\n\
             Connection: close\r\n\r\n"
        );
        if writer.write_all(hdr.as_bytes()).is_ok() && file.seek(SeekFrom::Start(start)).is_ok() {
            stream_range(&mut file, writer, len);
        }
        return;
    }

    let hdr = format!(
        "HTTP/1.1 200 OK\r\n\
         Content-Type: {mime}\r\n\
         Accept-Ranges: bytes\r\n\
         Content-Length: {size}\r\n\
         Access-Control-Allow-Origin: {cors}\r\n\
         Cache-Control: public, max-age=3600\r\n\
         Connection: close\r\n\r\n"
    );
    if writer.write_all(hdr.as_bytes()).is_ok() {
        stream_range(&mut file, writer, size);
    }
}

fn stream_range(file: &mut File, writer: &mut TcpStream, mut remaining: u64) {
    let mut buf = [0u8; 64 * 1024];
    while remaining > 0 {
        let want = (remaining as usize).min(buf.len());
        match file.read(&mut buf[..want]) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if writer.write_all(&buf[..n]).is_err() {
                    break;
                }
                remaining -= n as u64;
            }
        }
    }
}
