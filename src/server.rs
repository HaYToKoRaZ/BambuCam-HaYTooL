use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::camera::{CameraManager, ConfigUpdate, FrameStore};
use crate::updater;

const INDEX_HTML: &[u8] = include_bytes!("../web/index.html");
const PREVIEW_HTML: &[u8] = include_bytes!("../web/preview.html");
const STYLE_CSS: &[u8] = include_bytes!("../web/style.css");
const I18N_JS: &[u8] = include_bytes!("../web/i18n.js");
const ZOOM_JS: &[u8] = include_bytes!("../web/zoom.js");
const SETTINGS_JS: &[u8] = include_bytes!("../web/settings.js");
const PRINTER_EXTRAS_JS: &[u8] = include_bytes!("../web/printer_extras.js");
const APP_JS: &[u8] = include_bytes!("../web/app.js");
const ICON_PNG: &[u8] = include_bytes!("../web/icon.png");

const CSP_HEADER: &str = "default-src 'self'; img-src 'self' data: blob:; style-src 'self'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'";

pub struct ServerHandle {
    pub port: u16,
    stop: Arc<AtomicBool>,
}

impl ServerHandle {
    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.port));
    }
}

pub fn start_server(
    bind: &str,
    start_port: u16,
    store: Arc<FrameStore>,
    manager: Arc<CameraManager>,
    fps: f64,
) -> Result<ServerHandle, String> {
    let mut bound = None;
    let mut last_err = String::new();
    for candidate in start_port..start_port.saturating_add(20) {
        match TcpListener::bind((bind, candidate)) {
            Ok(listener) => {
                bound = Some((listener, candidate));
                break;
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    let (listener, port) = bound.ok_or_else(|| format!("Web sunucusu baslatilamadi: {last_err}"))?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_clone = stop.clone();

    thread::Builder::new()
        .name("bambu-http".to_string())
        .spawn(move || {
            for incoming in listener.incoming() {
                if stop_clone.load(Ordering::SeqCst) {
                    break;
                }
                if let Ok(stream) = incoming {
                    let peer = stream.peer_addr().ok();
                    let st = store.clone();
                    let mg = manager.clone();
                    let sp = stop_clone.clone();
                    thread::spawn(move || handle_client(stream, peer, st, mg, fps, sp));
                }
            }
        })
        .map_err(|e| format!("HTTP is parcacigi baslatilamadi: {e}"))?;

    Ok(ServerHandle { port, stop })
}

#[derive(Debug, Deserialize)]
struct ConfigPayload {
    ip: Option<String>,
    port: Option<u16>,
    serial: Option<String>,
    access_code: Option<String>,
    detected_index: Option<usize>,
    snapshot_dir: Option<String>,
    language: Option<String>,
    theme: Option<String>,
    color_mode: Option<String>,
    rotated: Option<bool>,
    auto_pause_bg: Option<bool>,
    auto_resume_fg: Option<bool>,
    start_minimized: Option<bool>,
    autostart_enabled: Option<bool>,
    notify_connection: Option<bool>,
    timelapse_enabled: Option<bool>,
    timelapse_mode: Option<String>,
    timelapse_interval_sec: Option<u64>,
    timelapse_folder_layout: Option<String>,
    check_updates: Option<bool>,
    tray_hover_preview: Option<bool>,
    tray_hover_width: Option<u32>,
    tray_hover_height: Option<u32>,
    lock_aspect_ratio: Option<bool>,
    enable_telemetry_osd: Option<bool>,
    enable_printer_controls: Option<bool>,
    enable_sd_card: Option<bool>,
    printer_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PrinterCmdPayload {
    action: String,
    value: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct SdPathPayload {
    path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PrinterIdPayload {
    id: String,
}

#[derive(Debug, Deserialize)]
struct AddPrinterPayload {
    name: Option<String>,
    ip: String,
    port: Option<u16>,
    serial: Option<String>,
    access_code: Option<String>,
}

fn is_local_peer(peer: Option<SocketAddr>) -> bool {
    match peer.map(|p| p.ip()) {
        Some(IpAddr::V4(v4)) => v4.is_loopback(),
        Some(IpAddr::V6(v6)) => v6.is_loopback(),
        None => false,
    }
}

fn is_valid_ui_post(peer: Option<SocketAddr>, headers: &HashMap<String, String>) -> bool {
    if !is_local_peer(peer) {
        return false;
    }
    if headers.get("x-bambucam-ui").map(String::as_str) != Some("1") {
        return false;
    }
    if let Some(origin) = headers.get("origin") {
        let ok = origin.starts_with("http://127.0.0.1:")
            || origin.starts_with("http://localhost:")
            || origin.starts_with("http://[::1]:");
        if !ok {
            return false;
        }
    }
    true
}

fn handle_client(
    mut stream: TcpStream,
    peer: Option<SocketAddr>,
    store: Arc<FrameStore>,
    manager: Arc<CameraManager>,
    fps: f64,
    stop: Arc<AtomicBool>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0];
    let raw_target = parts[1];
    let (path, query) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target, ""),
    };

    let mut headers = HashMap::new();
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
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => {
            send_bytes(&mut stream, 200, "OK", "text/html; charset=utf-8", INDEX_HTML);
        }
        ("GET", "/preview") => {
            send_bytes(&mut stream, 200, "OK", "text/html; charset=utf-8", PREVIEW_HTML);
        }
        ("GET", "/static/style.css") => {
            send_bytes(&mut stream, 200, "OK", "text/css; charset=utf-8", STYLE_CSS);
        }
        ("GET", "/static/i18n.js") => {
            send_bytes(&mut stream, 200, "OK", "application/javascript; charset=utf-8", I18N_JS);
        }
        ("GET", "/static/zoom.js") => {
            send_bytes(&mut stream, 200, "OK", "application/javascript; charset=utf-8", ZOOM_JS);
        }
        ("GET", "/static/settings.js") => {
            send_bytes(&mut stream, 200, "OK", "application/javascript; charset=utf-8", SETTINGS_JS);
        }
        ("GET", "/static/printer_extras.js") => {
            send_bytes(&mut stream, 200, "OK", "application/javascript; charset=utf-8", PRINTER_EXTRAS_JS);
        }
        ("GET", "/static/app.js") => {
            send_bytes(&mut stream, 200, "OK", "application/javascript; charset=utf-8", APP_JS);
        }
        ("GET", "/static/icon.png") => {
            send_bytes(&mut stream, 200, "OK", "image/png", ICON_PNG);
        }
        ("GET", "/api/update-check") => {
            if !is_local_peer(peer) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Sadece yerel erisim"}));
                return;
            }
            match updater::check_latest_release() {
                Ok(info) => {
                    let body = serde_json::to_vec(&info).unwrap_or_default();
                    send_bytes(&mut stream, 200, "OK", "application/json; charset=utf-8", &body);
                }
                Err(err) => {
                    send_json(&mut stream, 502, "Bad Gateway", &json!({"ok": false, "error": err}));
                }
            }
        }
        ("GET", "/status") => {
            let body = serde_json::to_vec(&store.status()).unwrap_or_default();
            send_bytes(&mut stream, 200, "OK", "application/json; charset=utf-8", &body);
        }
        ("GET", "/api/telemetry") => {
            if !is_local_peer(peer) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Sadece yerel erisim"}));
                return;
            }
            let body = serde_json::to_vec(&manager.telemetry()).unwrap_or_default();
            send_bytes(&mut stream, 200, "OK", "application/json; charset=utf-8", &body);
        }
        ("GET", "/api/sd/video/frame") => {
            if !is_local_peer(peer) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Sadece yerel erisim"}));
                return;
            }
            let idx: usize = extract_query_param(query, "idx")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            match manager.sd_video_frame(idx) {
                Some(bytes) => send_bytes(&mut stream, 200, "OK", "image/jpeg", &bytes),
                None => send_bytes(&mut stream, 404, "Not Found", "text/plain; charset=utf-8", b"yok"),
            }
        }
        ("POST", "/api/sd/video/load") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            let Some(body) = read_json_body(&mut reader, &headers) else {
                send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": "Gecersiz istek"}));
                return;
            };
            match serde_json::from_slice::<SdPathPayload>(&body) {
                Ok(p) => match manager.sd_load_video(&p.path.unwrap_or_default()) {
                    Ok(meta) => send_json(&mut stream, 200, "OK", &json!({
                        "ok": true,
                        "path": meta.path,
                        "name": meta.name,
                        "size_bytes": meta.size_bytes,
                        "fps": meta.fps,
                        "frame_count": meta.frame_count
                    })),
                    Err(e) => send_json(&mut stream, 502, "Bad Gateway", &json!({"ok": false, "error": e})),
                },
                Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e.to_string()})),
            }
        }
        ("POST", "/api/sd/video/snap") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            let idx = read_json_body(&mut reader, &headers)
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .and_then(|v| v.get("idx").and_then(|n| n.as_u64()))
                .unwrap_or(0) as usize;
            match manager.sd_save_video_frame(idx) {
                Ok((name, full)) => send_json(&mut stream, 200, "OK", &json!({"ok": true, "filename": name, "path": full})),
                Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e})),
            }
        }
        ("GET", "/api/sd/thumb") => {
            if !is_local_peer(peer) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Sadece yerel erisim"}));
                return;
            }
            let remote = extract_query_param(query, "path").unwrap_or_default();
            match manager.sd_thumb(&remote) {
                Ok(bytes) if !bytes.is_empty() => {
                    let mime = if remote.to_ascii_lowercase().ends_with(".png") {
                        "image/png"
                    } else {
                        "image/jpeg"
                    };
                    send_bytes(&mut stream, 200, "OK", mime, &bytes);
                }
                _ => send_bytes(&mut stream, 404, "Not Found", "text/plain; charset=utf-8", b"yok"),
            }
        }
        ("POST", "/api/printer/command") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            let Some(body) = read_json_body(&mut reader, &headers) else {
                send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": "Gecersiz istek"}));
                return;
            };
            match serde_json::from_slice::<PrinterCmdPayload>(&body) {
                Ok(p) => match manager.send_printer_command(&p.action, p.value) {
                    Ok(()) => send_json(&mut stream, 200, "OK", &json!({"ok": true})),
                    Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e})),
                },
                Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e.to_string()})),
            }
        }
        ("POST", "/api/sd/list") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            let dir = read_json_body(&mut reader, &headers)
                .and_then(|b| serde_json::from_slice::<SdPathPayload>(&b).ok())
                .and_then(|p| p.path)
                .unwrap_or_else(|| "/timelapse".to_string());
            match manager.sd_list(&dir) {
                Ok(items) => send_json(&mut stream, 200, "OK", &json!({"ok": true, "path": dir, "items": items})),
                Err(e) => send_json(&mut stream, 502, "Bad Gateway", &json!({"ok": false, "error": e})),
            }
        }
        ("POST", "/api/sd/download") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            let Some(body) = read_json_body(&mut reader, &headers) else {
                send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": "Gecersiz istek"}));
                return;
            };
            match serde_json::from_slice::<SdPathPayload>(&body) {
                Ok(p) => match manager.sd_download(&p.path.unwrap_or_default()) {
                    Ok((name, full)) => send_json(&mut stream, 200, "OK", &json!({"ok": true, "filename": name, "path": full})),
                    Err(e) => send_json(&mut stream, 502, "Bad Gateway", &json!({"ok": false, "error": e})),
                },
                Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e.to_string()})),
            }
        }
        ("POST", "/api/sd/delete") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            let Some(body) = read_json_body(&mut reader, &headers) else {
                send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": "Gecersiz istek"}));
                return;
            };
            match serde_json::from_slice::<SdPathPayload>(&body) {
                Ok(p) => match manager.sd_delete(&p.path.unwrap_or_default()) {
                    Ok(()) => send_json(&mut stream, 200, "OK", &json!({"ok": true})),
                    Err(e) => send_json(&mut stream, 502, "Bad Gateway", &json!({"ok": false, "error": e})),
                },
                Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e.to_string()})),
            }
        }
        ("GET", "/api/config") => {
            if !is_local_peer(peer) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Sadece yerel erisim"}));
                return;
            }
            let body = serde_json::to_vec(&manager.public_config()).unwrap_or_default();
            send_bytes(&mut stream, 200, "OK", "application/json; charset=utf-8", &body);
        }
        ("GET", "/frame.jpg") => match store.snapshot_frame(Duration::from_secs(5)) {
            Some(frame) => send_bytes(&mut stream, 200, "OK", "image/jpeg", &frame),
            None => send_bytes(
                &mut stream,
                503,
                "Service Unavailable",
                "text/plain; charset=utf-8",
                b"kamera hazir degil",
            ),
        },
        ("GET", "/stream.mjpeg") => {
            stream_mjpeg(&mut stream, &store, fps, &stop);
        }
        ("POST", "/api/detect") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            // Guvenlik: ham erisim kodu ve tam seri no ASLA arayuze gonderilmez!
            let printers = manager.detect_printers_masked();
            let subnet_prefix = crate::discovery::detect_local_subnet_prefix();
            send_json(
                &mut stream,
                200,
                "OK",
                &json!({"ok": true, "printers": printers, "subnet_prefix": subnet_prefix}),
            );
        }
        ("POST", "/api/snapshot") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            match manager.save_snapshot_now() {
                Ok((filename, path)) => {
                    send_json(&mut stream, 200, "OK", &json!({"ok": true, "filename": filename, "path": path}));
                }
                Err(err) => {
                    send_json(&mut stream, 503, "Service Unavailable", &json!({"ok": false, "error": err}));
                }
            }
        }
        ("POST", "/api/config/reset") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            match manager.reset_config() {
                Ok(()) => send_json(&mut stream, 200, "OK", &json!({"ok": true})),
                Err(err) => send_json(&mut stream, 500, "Internal Server Error", &json!({"ok": false, "error": err})),
            }
        }
        ("POST", "/api/printers/switch") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            let Some(body) = read_json_body(&mut reader, &headers) else {
                send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": "Gecersiz istek"}));
                return;
            };
            match serde_json::from_slice::<PrinterIdPayload>(&body) {
                Ok(p) => match manager.switch_printer(&p.id) {
                    Ok(_) => send_json(&mut stream, 200, "OK", &json!({"ok": true})),
                    Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e})),
                },
                Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e.to_string()})),
            }
        }
        ("POST", "/api/printers/add") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            let Some(body) = read_json_body(&mut reader, &headers) else {
                send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": "Gecersiz istek"}));
                return;
            };
            match serde_json::from_slice::<AddPrinterPayload>(&body) {
                Ok(p) => match manager.add_printer(
                    p.name.unwrap_or_default(),
                    p.ip,
                    p.port.unwrap_or(6000),
                    p.serial.unwrap_or_default(),
                    p.access_code.unwrap_or_default(),
                ) {
                    Ok(_) => send_json(&mut stream, 200, "OK", &json!({"ok": true})),
                    Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e})),
                },
                Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e.to_string()})),
            }
        }
        ("POST", "/api/printers/delete") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            let Some(body) = read_json_body(&mut reader, &headers) else {
                send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": "Gecersiz istek"}));
                return;
            };
            match serde_json::from_slice::<PrinterIdPayload>(&body) {
                Ok(p) => match manager.delete_printer(&p.id) {
                    Ok(()) => send_json(&mut stream, 200, "OK", &json!({"ok": true})),
                    Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e})),
                },
                Err(e) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": e.to_string()})),
            }
        }
        ("POST", "/api/config") => {
            if !is_valid_ui_post(peer, &headers) {
                send_json(&mut stream, 403, "Forbidden", &json!({"error": "Yetkisiz istek"}));
                return;
            }
            let content_len: usize = headers
                .get("content-length")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            if content_len == 0 || content_len > 16384 {
                send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": "Gecersiz istek boyutu."}));
                return;
            }
            let mut body = vec![0u8; content_len];
            if reader.read_exact(&mut body).is_err() {
                send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": "Istek okunamadi."}));
                return;
            }
            let parsed: ConfigPayload = match serde_json::from_slice(&body) {
                Ok(p) => p,
                Err(e) => {
                    send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": format!("Gecersiz JSON: {e}")}));
                    return;
                }
            };
            let upd = ConfigUpdate {
                ip: parsed.ip,
                port: parsed.port,
                serial: parsed.serial,
                access_code: parsed.access_code,
                detected_index: parsed.detected_index,
                snapshot_dir: parsed.snapshot_dir,
                language: parsed.language,
                theme: parsed.theme,
                color_mode: parsed.color_mode,
                rotated: parsed.rotated,
                auto_pause_bg: parsed.auto_pause_bg,
                auto_resume_fg: parsed.auto_resume_fg,
                start_minimized: parsed.start_minimized,
                autostart_enabled: parsed.autostart_enabled,
                notify_connection: parsed.notify_connection,
                timelapse_enabled: parsed.timelapse_enabled,
                timelapse_mode: parsed.timelapse_mode,
                timelapse_interval_sec: parsed.timelapse_interval_sec,
                timelapse_folder_layout: parsed.timelapse_folder_layout,
                check_updates: parsed.check_updates,
                tray_hover_preview: parsed.tray_hover_preview,
                tray_hover_width: parsed.tray_hover_width,
                tray_hover_height: parsed.tray_hover_height,
                lock_aspect_ratio: parsed.lock_aspect_ratio,
                enable_telemetry_osd: parsed.enable_telemetry_osd,
                enable_printer_controls: parsed.enable_printer_controls,
                enable_sd_card: parsed.enable_sd_card,
                printer_name: parsed.printer_name,
            };
            match manager.update_config(upd) {
                Ok(source) => send_json(&mut stream, 200, "OK", &json!({"ok": true, "code_source": source})),
                Err(err) => send_json(&mut stream, 400, "Bad Request", &json!({"ok": false, "error": err})),
            }
        }
        _ => send_bytes(&mut stream, 404, "Not Found", "text/plain; charset=utf-8", b"bulunamadi"),
    }
}

fn extract_query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(percent_decode(v));
            }
        }
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn read_json_body(
    reader: &mut BufReader<TcpStream>,
    headers: &HashMap<String, String>,
) -> Option<Vec<u8>> {
    let content_len: usize = headers.get("content-length")?.parse().ok()?;
    if content_len == 0 || content_len > 16384 {
        return None;
    }
    let mut body = vec![0u8; content_len];
    reader.read_exact(&mut body).ok()?;
    Some(body)
}

fn send_json(stream: &mut TcpStream, code: u16, reason: &str, value: &serde_json::Value) {
    let body = serde_json::to_vec(value).unwrap_or_default();
    send_bytes(stream, code, reason, "application/json; charset=utf-8", &body);
}

fn send_bytes(stream: &mut TcpStream, code: u16, reason: &str, content_type: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {code} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\n\
         X-Frame-Options: DENY\r\n\
         Referrer-Policy: no-referrer\r\n\
         Content-Security-Policy: {CSP_HEADER}\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn stream_mjpeg(stream: &mut TcpStream, store: &FrameStore, fps: f64, stop: &AtomicBool) {
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let head = "HTTP/1.1 200 OK\r\n\
                Content-Type: multipart/x-mixed-replace; boundary=frame\r\n\
                Cache-Control: no-store, no-cache, must-revalidate\r\n\
                Pragma: no-cache\r\n\
                X-Content-Type-Options: nosniff\r\n\
                Connection: close\r\n\r\n";
    if stream.write_all(head.as_bytes()).is_err() {
        return;
    }

    let min_interval = Duration::from_secs_f64(1.0 / fps.max(1.0));
    let mut last_seq = 0u64;
    while !stop.load(Ordering::SeqCst) {
        let (seq, frame) = store.wait_next(last_seq, Duration::from_secs(3));
        if let Some(bytes) = frame {
            if seq != last_seq {
                last_seq = seq;
                let part_head = format!(
                    "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                    bytes.len()
                );
                if stream.write_all(part_head.as_bytes()).is_err()
                    || stream.write_all(&bytes).is_err()
                    || stream.write_all(b"\r\n").is_err()
                    || stream.flush().is_err()
                {
                    break;
                }
                thread::sleep(min_interval);
            }
        }
    }
}
