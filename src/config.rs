use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use crate::protocol::CAMERA_PORT;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub serial: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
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
    #[serde(default)]
    pub rotated: bool,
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
            rotated: false,
        }
    }
}

pub fn app_dir() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

pub fn load_config(path: &Path) -> AppConfig {
    let mut cfg = AppConfig::default();
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<AppConfig>(&raw) {
            cfg = parsed;
        }
    }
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
    cfg
}

pub fn save_config(path: &Path, cfg: &AppConfig) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, format!("{json}\n"))?;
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

fn bambu_conf_candidates() -> Vec<PathBuf> {
    let mut list = Vec::new();
    if let Ok(appdata) = env::var("APPDATA") {
        list.push(PathBuf::from(appdata).join("BambuStudio").join("BambuStudio.conf"));
    }
    if let Ok(home) = env::var("HOME") {
        list.push(PathBuf::from(home).join(".config").join("BambuStudio").join("BambuStudio.conf"));
    }
    list.push(app_dir().join("BambuStudio.conf"));
    list
}

/// BambuStudio.conf icindeki access_code eslesmelerini salt okunur olarak okur.
pub fn detect_bambu_printers() -> Vec<DetectedPrinter> {
    for path in bambu_conf_candidates() {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(obj) = val.get("access_code").and_then(|v| v.as_object()) else {
            continue;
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
        if !sorted.is_empty() {
            return sorted
                .into_iter()
                .map(|(serial, access_code)| DetectedPrinter { serial, access_code })
                .collect();
        }
    }
    Vec::new()
}

pub fn resolve_access_code(cfg: &AppConfig) -> (Option<String>, &'static str) {
    if let Ok(env_val) = env::var("BAMBU_ACCESS_CODE") {
        let trimmed = env_val.trim();
        if !trimmed.is_empty() {
            return (Some(trimmed.to_string()), "BAMBU_ACCESS_CODE");
        }
    }
    if !cfg.access_code.trim().is_empty() {
        return (Some(cfg.access_code.trim().to_string()), "config.json");
    }
    let printers = detect_bambu_printers();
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
}
