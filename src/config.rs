use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use crate::protocol::CAMERA_PORT;

pub const CONFIG_FILENAME: &str = "BambuCam-HaYTooL.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrinterProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub ip: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub serial: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub access_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    // Hassas baglanti bilgileri JSON'a ASLA yazilmaz; sifreli BambuCam-HaYTooL.dat dosyasinda saklanir.
    #[serde(skip)]
    pub ip: String,
    #[serde(skip)]
    pub serial: String,
    #[serde(skip)]
    pub access_code: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_http_port")]
    pub http_port: u16,
    #[serde(default = "default_bind")]
    pub bind: String,
    #[serde(default = "default_fps")]
    pub fps: f64,
    #[serde(default = "default_snapshot_dir_string")]
    pub snapshot_dir: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_color_mode")]
    pub color_mode: String,
    #[serde(default)]
    pub rotated: bool,
    #[serde(default)]
    pub auto_pause_bg: bool,
    #[serde(default = "default_true")]
    pub auto_resume_fg: bool,
    #[serde(default)]
    pub start_minimized: bool,
    #[serde(default = "default_true")]
    pub notify_connection: bool,
    #[serde(default)]
    pub timelapse_enabled: bool,
    #[serde(default = "default_timelapse_mode")]
    pub timelapse_mode: String,
    #[serde(default = "default_timelapse_interval")]
    pub timelapse_interval_sec: u64,
    #[serde(default = "default_timelapse_layout")]
    pub timelapse_folder_layout: String,
    #[serde(default = "default_true")]
    pub check_updates: bool,
    #[serde(default = "default_true")]
    pub tray_hover_preview: bool,
    #[serde(default = "default_hover_width")]
    pub tray_hover_width: u32,
    #[serde(default = "default_hover_height")]
    pub tray_hover_height: u32,
    #[serde(default = "default_true")]
    pub lock_aspect_ratio: bool,
    #[serde(default = "default_true")]
    pub enable_telemetry_osd: bool,
    #[serde(default)]
    pub enable_printer_controls: bool,
    #[serde(default = "default_true")]
    pub enable_sd_card: bool,
    #[serde(default = "default_win_width")]
    pub window_width: u32,
    #[serde(default = "default_win_height")]
    pub window_height: u32,
    #[serde(default)]
    pub window_x: Option<i32>,
    #[serde(default)]
    pub window_y: Option<i32>,
    #[serde(skip)]
    pub printers: Vec<PrinterProfile>,
    #[serde(default)]
    pub active_printer_id: String,
    #[serde(skip)]
    pub bambu_conf_path: String,
}

fn default_port() -> u16 {
    CAMERA_PORT
}
fn default_http_port() -> u16 {
    8765
}
fn default_bind() -> String {
    "127.0.0.1".to_string()
}
fn default_fps() -> f64 {
    5.0
}
fn default_language() -> String {
    "auto".to_string()
}
fn default_theme() -> String {
    "green".to_string()
}
fn default_color_mode() -> String {
    "auto".to_string()
}
fn default_true() -> bool {
    true
}
fn default_timelapse_mode() -> String {
    "interval".to_string()
}
fn default_timelapse_interval() -> u64 {
    30
}
fn default_timelapse_layout() -> String {
    "hourly".to_string()
}
fn default_hover_width() -> u32 {
    460
}
fn default_hover_height() -> u32 {
    260
}
fn default_win_width() -> u32 {
    1024
}
fn default_win_height() -> u32 {
    576
}

/// Varsayilan kare kayit klasoru: exe'nin bulundugu klasor.
pub fn default_snapshot_dir() -> PathBuf {
    app_dir()
}

fn default_snapshot_dir_string() -> String {
    default_snapshot_dir().to_string_lossy().into_owned()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            ip: String::new(),
            serial: String::new(),
            access_code: String::new(),
            port: default_port(),
            http_port: default_http_port(),
            bind: default_bind(),
            fps: default_fps(),
            snapshot_dir: default_snapshot_dir_string(),
            language: default_language(),
            theme: default_theme(),
            color_mode: default_color_mode(),
            rotated: false,
            auto_pause_bg: false,
            auto_resume_fg: true,
            start_minimized: false,
            notify_connection: true,
            timelapse_enabled: false,
            timelapse_mode: default_timelapse_mode(),
            timelapse_interval_sec: default_timelapse_interval(),
            timelapse_folder_layout: default_timelapse_layout(),
            check_updates: true,
            tray_hover_preview: true,
            tray_hover_width: default_hover_width(),
            tray_hover_height: default_hover_height(),
            lock_aspect_ratio: true,
            enable_telemetry_osd: true,
            enable_printer_controls: false,
            enable_sd_card: true,
            window_width: default_win_width(),
            window_height: default_win_height(),
            window_x: None,
            window_y: None,
            printers: Vec::new(),
            active_printer_id: String::new(),
            bambu_conf_path: String::new(),
        }
    }
}

/// WebView2 onbellegi exe'nin yaninda degil %LOCALAPPDATA%\BambuCamHaYTooL\WebView2 icinde tutulur.
pub fn webview_data_dir() -> PathBuf {
    if let Ok(local) = env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("BambuCamHaYTooL").join("WebView2");
    }
    env::temp_dir().join("BambuCamHaYTooL").join("WebView2")
}

pub fn app_dir() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

pub fn config_file_path() -> PathBuf {
    app_dir().join(CONFIG_FILENAME)
}

pub fn vault_file_path_for(config_path: &Path) -> PathBuf {
    config_path.with_file_name("BambuCam-HaYTooL.dat")
}

/// Tercihleri `BambuCam-HaYTooL.json` dosyasindan, hassas yazici bilgilerini ise
/// sifreli `BambuCam-HaYTooL.dat` kasasindan yukler.
pub fn load_config(path: &Path) -> AppConfig {
    let mut cfg = AppConfig::default();
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<AppConfig>(&raw) {
            cfg = parsed;
        }
    }

    let vault_path = vault_file_path_for(path);
    let vault = crate::vault::load_vault(&vault_path);
    cfg.ip = vault.ip;
    cfg.serial = vault.serial;
    cfg.access_code = vault.access_code;
    cfg.bambu_conf_path = vault.bambu_conf_path;
    cfg.printers = vault.printers;

    if cfg.snapshot_dir.trim().is_empty() {
        cfg.snapshot_dir = default_snapshot_dir_string();
    }
    if cfg.port == 0 {
        cfg.port = CAMERA_PORT;
    }
    if cfg.bind.trim().is_empty() {
        cfg.bind = default_bind();
    }
    if cfg.fps <= 0.0 {
        cfg.fps = default_fps();
    }
    if cfg.language.trim().is_empty() {
        cfg.language = default_language();
    }
    if cfg.theme.trim().is_empty() {
        cfg.theme = default_theme();
    }
    if !matches!(cfg.color_mode.as_str(), "auto" | "dark" | "light") {
        cfg.color_mode = default_color_mode();
    }
    if cfg.timelapse_interval_sec < 5 {
        cfg.timelapse_interval_sec = default_timelapse_interval();
    }
    if !matches!(cfg.timelapse_mode.as_str(), "interval" | "full") {
        cfg.timelapse_mode = default_timelapse_mode();
    }
    if !matches!(cfg.timelapse_folder_layout.as_str(), "hourly" | "daily" | "flat") {
        cfg.timelapse_folder_layout = default_timelapse_layout();
    }
    cfg.tray_hover_width = cfg.tray_hover_width.clamp(220, 720);
    cfg.tray_hover_height = cfg.tray_hover_height.clamp(124, 420);
    cfg.window_width = cfg.window_width.clamp(360, 3840);
    cfg.window_height = cfg.window_height.clamp(202, 2160);

    // Tek yazicili eski config.json'i otomatik olarak profillere tasi
    if cfg.printers.is_empty() && !cfg.ip.trim().is_empty() {
        let id = "p1".to_string();
        cfg.printers.push(PrinterProfile {
            id: id.clone(),
            name: "Yazıcı 1".to_string(),
            ip: cfg.ip.clone(),
            port: cfg.port,
            serial: cfg.serial.clone(),
            access_code: cfg.access_code.clone(),
        });
        cfg.active_printer_id = id;
    } else if !cfg.printers.is_empty() {
        if let Some(active) = cfg
            .printers
            .iter()
            .find(|p| p.id == cfg.active_printer_id)
            .or_else(|| cfg.printers.first())
            .cloned()
        {
            cfg.active_printer_id = active.id;
            cfg.ip = active.ip;
            cfg.port = if active.port == 0 { CAMERA_PORT } else { active.port };
            cfg.serial = active.serial;
            cfg.access_code = active.access_code;
        }
    }

    // Ilk acilista veya eski dosyadan geciste aciklamali BambuCam-HaYTooL.json'i olustur
    if !path.is_file() {
        let _ = save_config(path, &cfg);
    }

    cfg
}

/// Her ayar icin ayri satirlarda Turkce + Ingilizce aciklama ve varsayilan deger rehberi.
fn build_bilingual_guide() -> serde_json::Value {
    serde_json::json!({
        "_security_vault": {
            "tr": "Yazıcı IP, seri no ve erişim kodu bu JSON dosyasında tutulmaz; şifreli BambuCam-HaYTooL.dat dosyasında saklanır.",
            "en": "Printer IP, serial and access code are never stored in this JSON; they are encrypted in BambuCam-HaYTooL.dat."
        },
        "port": {
            "tr": "Kamera TLS portu",
            "en": "Camera TLS port",
            "default": 6000
        },
        "http_port": {
            "tr": "Yerel arayüz HTTP portu",
            "en": "Local UI HTTP port",
            "default": 8765
        },
        "bind": {
            "tr": "Dinleme adresi (127.0.0.1 yerel, 0.0.0.0 tüm ağ)",
            "en": "Bind address (127.0.0.1 local, 0.0.0.0 LAN)",
            "default": "127.0.0.1"
        },
        "fps": {
            "tr": "Akış maksimum kare/sn",
            "en": "Max stream FPS",
            "default": 5.0
        },
        "snapshot_dir": {
            "tr": "Kare ve timelapse kayıt klasörü",
            "en": "Snapshot and timelapse save folder",
            "default": "exe_folder"
        },
        "language": {
            "tr": "Arayüz dili (auto/tr/en/de/es/fr/ru)",
            "en": "UI language (auto detects OS language)",
            "default": "auto"
        },
        "color_mode": {
            "tr": "Açık/Koyu tema modu (auto/dark/light)",
            "en": "Light/Dark theme mode (auto detects OS theme)",
            "default": "auto"
        },
        "theme": {
            "tr": "Vurgu rengi (green/blue/amber/purple/rose/cyan)",
            "en": "Accent color theme",
            "default": "green"
        },
        "rotated": {
            "tr": "Görüntüyü 180° döndür",
            "en": "Rotate camera 180 degrees",
            "default": false
        },
        "auto_pause_bg": {
            "tr": "Pencere arka plandayken otomatik duraklat",
            "en": "Auto-pause stream in background",
            "default": false
        },
        "auto_resume_fg": {
            "tr": "Pencere öne gelince otomatik devam et",
            "en": "Auto-resume stream in foreground",
            "default": true
        },
        "start_minimized": {
            "tr": "Simge durumunda (tepside) başlat",
            "en": "Start minimized to system tray",
            "default": false
        },
        "notify_connection": {
            "tr": "Kamera bağlantı kopma/gelme bildirimi",
            "en": "Connection disconnect/reconnect notifications",
            "default": true
        },
        "timelapse_enabled": {
            "tr": "Zaman atlamalı (Timelapse) kayıt",
            "en": "Enable timelapse recording",
            "default": false
        },
        "timelapse_mode": {
            "tr": "Kayıt modu (interval=aralıklı, full=her kare)",
            "en": "Timelapse mode (interval or full)",
            "default": "interval"
        },
        "timelapse_interval_sec": {
            "tr": "Aralıklı modda saniye (5-3600)",
            "en": "Interval in seconds (5-3600)",
            "default": 30
        },
        "timelapse_folder_layout": {
            "tr": "Klasör düzeni (hourly=saatlik, daily=günlük, flat=düz)",
            "en": "Folder layout (hourly, daily, flat)",
            "default": "hourly"
        },
        "check_updates": {
            "tr": "GitHub sürüm güncelleme kontrolü",
            "en": "Check GitHub for new releases",
            "default": true
        },
        "tray_hover_preview": {
            "tr": "Tepsi simgesi üzerine gelince canlı önizleme",
            "en": "Live camera popup on tray icon hover",
            "default": true
        },
        "tray_hover_width": {
            "tr": "Tepsi önizleme genişliği (px)",
            "en": "Tray hover preview width (px)",
            "default": 460
        },
        "tray_hover_height": {
            "tr": "Tepsi önizleme yüksekliği (px)",
            "en": "Tray hover preview height (px)",
            "default": 260
        },
        "lock_aspect_ratio": {
            "tr": "Pencereyi 16:9 en-boy oranında kilitle",
            "en": "Lock 16:9 aspect ratio while resizing",
            "default": true
        },
        "enable_telemetry_osd": {
            "tr": "Video üstünde canlı telemetri OSD ve alt barda kabin ışığı (LAN modu gerektirmez)",
            "en": "Live telemetry OSD over video and chamber light toggle (no LAN mode required)",
            "default": true
        },
        "enable_printer_controls": {
            "tr": "Gelişmiş yazıcı kontrolleri (eksen, sıcaklık, fan) — Bambu FW 01.08+ için LAN + Geliştirici Modu veya FW <= 01.07 gerekir",
            "en": "Advanced printer controls (axis, temps, fan) — requires LAN + Developer Mode on FW 01.08+ or FW <= 01.07",
            "default": false
        },
        "enable_sd_card": {
            "tr": "SD / Hafıza kartı yöneticisi (FTPS port 990: timelapse ve dosya indir)",
            "en": "SD card manager (FTPS port 990: browse & download timelapses/files)",
            "default": true
        },
        "window_width": {
            "tr": "Kayıtlı pencere genişliği (px)",
            "en": "Remembered window width (px)",
            "default": 1024
        },
        "window_height": {
            "tr": "Kayıtlı pencere yüksekliği (px)",
            "en": "Remembered window height (px)",
            "default": 576
        },
        "window_x": {
            "tr": "Kayıtlı pencere X konumu",
            "en": "Remembered window X position",
            "default": null
        },
        "window_y": {
            "tr": "Kayıtlı pencere Y konumu",
            "en": "Remembered window Y position",
            "default": null
        }
    })
}

pub fn save_config(path: &Path, cfg: &AppConfig) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    // 1. Hassas yazici bilgilerini sifreli BambuCam-HaYTooL.dat dosyasina kaydet
    let vault_path = vault_file_path_for(path);
    let has_secrets = !cfg.ip.trim().is_empty()
        || !cfg.serial.trim().is_empty()
        || !cfg.access_code.trim().is_empty()
        || !cfg.bambu_conf_path.trim().is_empty()
        || !cfg.printers.is_empty();
    if has_secrets || vault_path.is_file() {
        let vault_data = crate::vault::VaultData {
            ip: cfg.ip.clone(),
            serial: cfg.serial.clone(),
            access_code: cfg.access_code.clone(),
            bambu_conf_path: cfg.bambu_conf_path.clone(),
            printers: cfg.printers.clone(),
        };
        crate::vault::save_vault(&vault_path, &vault_data)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    }

    // 2. Hassas olmayan tercihleri BambuCam-HaYTooL.json dosyasina kaydet
    let mut val = serde_json::to_value(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    if let Some(obj) = val.as_object_mut() {
        // _guide nesnesini en ustte tutmak icin yeni harita olustur
        let mut ordered = serde_json::Map::new();
        ordered.insert("_guide_TR_EN".to_string(), build_bilingual_guide());
        for (k, v) in obj.iter() {
            ordered.insert(k.clone(), v.clone());
        }
        val = serde_json::Value::Object(ordered);
    }
    let json = serde_json::to_string_pretty(&val)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, format!("{json}\n"))?;
    let _ = fs::remove_file(path);
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn validate_host(host: &str) -> Result<String, String> {
    let trimmed = host.trim();
    if trimmed.is_empty() || trimmed.len() > 253 {
        return Err("Gecerli bir yazici IP adresi veya ana bilgisayar adi girin.".to_string());
    }
    if trimmed.parse::<IpAddr>().is_ok() {
        return Ok(trimmed.to_string());
    }
    let valid_hostname = trimmed.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    });
    if valid_hostname {
        Ok(trimmed.to_string())
    } else {
        Err("Gecersiz IP adresi veya ana bilgisayar adi.".to_string())
    }
}

pub fn validate_port(port: u16) -> Result<u16, String> {
    if port == 0 {
        return Err("Port 1 ile 65535 arasinda olmalidir.".to_string());
    }
    Ok(port)
}

#[derive(Debug, Clone)]
pub struct DetectedPrinter {
    pub serial: String,
    pub access_code: String,
}

impl DetectedPrinter {
    pub fn masked_serial(&self) -> String {
        let len = self.serial.len();
        if len <= 4 {
            "****".to_string()
        } else {
            format!("***{}", &self.serial[len - 4..])
        }
    }
}

fn bambu_conf_candidates(custom_path: Option<&str>) -> Vec<PathBuf> {
    let mut list = Vec::new();
    if let Some(custom) = custom_path {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            list.push(PathBuf::from(trimmed));
        }
    }
    if let Ok(appdata) = env::var("APPDATA") {
        list.push(PathBuf::from(appdata).join("BambuStudio").join("BambuStudio.conf"));
    }
    if let Ok(local) = env::var("LOCALAPPDATA") {
        list.push(PathBuf::from(local).join("BambuStudio").join("BambuStudio.conf"));
    }
    if let Ok(home) = env::var("HOME") {
        list.push(PathBuf::from(home).join(".config").join("BambuStudio").join("BambuStudio.conf"));
    }
    list.push(app_dir().join("BambuStudio.conf"));
    list
}

/// BambuStudio.conf sonunda `# ...` yorum satirlari bulunabilir; once "access_code" nesnesini guvenle ayiklar.
pub fn parse_access_codes_from_conf_text(text: &str) -> Vec<DetectedPrinter> {
    let Some(key_pos) = text.find("\"access_code\"") else {
        return Vec::new();
    };
    let rest = &text[key_pos + "\"access_code\"".len()..];
    let Some(brace_start) = rest.find('{') else {
        return Vec::new();
    };
    let after_open = &rest[brace_start..];
    let Some(brace_end) = after_open.find('}') else {
        return Vec::new();
    };
    let block = &after_open[..=brace_end];
    let Ok(val) = serde_json::from_str::<serde_json::Value>(block) else {
        return Vec::new();
    };
    let Some(obj) = val.as_object() else {
        return Vec::new();
    };
    let mut sorted = BTreeMap::new();
    for (serial, code_val) in obj {
        if let Some(code) = code_val.as_str() {
            let code = code.trim();
            if !code.is_empty() {
                sorted.insert(serial.clone(), code.to_string());
            }
        }
    }
    sorted
        .into_iter()
        .map(|(serial, access_code)| DetectedPrinter { serial, access_code })
        .collect()
}

pub fn detect_bambu_printers_in_file(path: &Path) -> Vec<DetectedPrinter> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_access_codes_from_conf_text(&text)
}

pub fn detect_bambu_printers(custom_path: Option<&str>) -> Vec<DetectedPrinter> {
    for path in bambu_conf_candidates(custom_path) {
        let found = detect_bambu_printers_in_file(&path);
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

pub fn detect_system_language() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
            fn GetUserDefaultLangID() -> u16;
        }
        let map_primary = |lang_id: u16| -> Option<&'static str> {
            match lang_id & 0x03FF {
                0x1F => Some("tr"),
                0x09 => Some("en"),
                0x07 => Some("de"),
                0x0A => Some("es"),
                0x0C => Some("fr"),
                0x19 => Some("ru"),
                _ => None,
            }
        };
        let ui = unsafe { GetUserDefaultUILanguage() };
        if let Some(code) = map_primary(ui) {
            return code.to_string();
        }
        let loc = unsafe { GetUserDefaultLangID() };
        if let Some(code) = map_primary(loc) {
            return code.to_string();
        }
        "en".to_string()
    }
    #[cfg(not(windows))]
    {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(val) = env::var(key) {
                let code: String = val.trim().chars().take(2).collect::<String>().to_ascii_lowercase();
                if matches!(code.as_str(), "tr" | "en" | "de" | "es" | "fr" | "ru") {
                    return code;
                }
            }
        }
        "en".to_string()
    }
}

pub fn resolve_access_code(cfg: &AppConfig) -> (Option<String>, &'static str) {
    if let Ok(env_val) = env::var("BAMBU_ACCESS_CODE") {
        let trimmed = env_val.trim();
        if !trimmed.is_empty() {
            return (Some(trimmed.to_string()), "BAMBU_ACCESS_CODE");
        }
    }
    if !cfg.access_code.trim().is_empty() {
        return (Some(cfg.access_code.trim().to_string()), "BambuCam-HaYTooL.dat");
    }
    let custom = if cfg.bambu_conf_path.trim().is_empty() {
        None
    } else {
        Some(cfg.bambu_conf_path.as_str())
    };
    let printers = detect_bambu_printers(custom);
    if !cfg.serial.trim().is_empty() {
        if let Some(p) = printers.iter().find(|p| p.serial == cfg.serial.trim()) {
            return (Some(p.access_code.clone()), "BambuStudio.conf");
        }
    } else if printers.len() == 1 {
        return (Some(printers[0].access_code.clone()), "BambuStudio.conf");
    }
    (None, "bulunamadi")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_validation_accepts_ipv4_and_hostname() {
        assert_eq!(validate_host("192.168.1.100").unwrap(), "192.168.1.100");
        assert_eq!(validate_host("bambu-p1s.local").unwrap(), "bambu-p1s.local");
        assert!(validate_host("invalid host!").is_err());
        assert!(validate_host("").is_err());
    }

    #[test]
    fn masked_serial_hides_prefix() {
        let p = DetectedPrinter {
            serial: "01P09C4B2609999".to_string(),
            access_code: "12345678".to_string(),
        };
        assert_eq!(p.masked_serial(), "***9999");
    }

    #[test]
    fn parses_bambu_conf_with_trailing_hash_comments() {
        let sample = "{\n  \"access_code\": {\n    \"01P0TEST1234\": \"87654321\"\n  }\n}\n# BambuStudio footer\n";
        let found = parse_access_codes_from_conf_text(sample);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].serial, "01P0TEST1234");
        assert_eq!(found[0].access_code, "87654321");
    }

    #[test]
    fn save_config_includes_bilingual_guide_and_roundtrips() {
        let dir = env::temp_dir().join("bambucam_cfg_vault_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let tmp = dir.join("BambuCam-HaYTooL.json");
        let vault_tmp = dir.join("BambuCam-HaYTooL.dat");

        let mut cfg = AppConfig::default();
        cfg.ip = "192.168.77.88".to_string();
        cfg.serial = "01P0SECRET9999".to_string();
        cfg.access_code = "55667788".to_string();
        save_config(&tmp, &cfg).unwrap();

        // JSON dosyasinda hassas veri ASLA olmamali
        let text = fs::read_to_string(&tmp).unwrap();
        assert!(text.contains("_guide_TR_EN"));
        assert!(text.contains("_security_vault"));
        assert!(!text.contains("192.168.77.88"));
        assert!(!text.contains("01P0SECRET9999"));
        assert!(!text.contains("55667788"));
        assert!(vault_tmp.is_file());

        // Sifreli .dat dosyasindan geri yuklenmeli
        let loaded = load_config(&tmp);
        assert_eq!(loaded.ip, "192.168.77.88");
        assert_eq!(loaded.serial, "01P0SECRET9999");
        assert_eq!(loaded.access_code, "55667788");
        assert_eq!(loaded.tray_hover_width, 460);
        assert_eq!(loaded.tray_hover_height, 260);
        assert!(loaded.check_updates);
        assert!(!loaded.auto_pause_bg);
        assert_eq!(loaded.color_mode, "auto");
        assert_eq!(loaded.timelapse_folder_layout, "hourly");

        let _ = fs::remove_dir_all(&dir);
    }
}
