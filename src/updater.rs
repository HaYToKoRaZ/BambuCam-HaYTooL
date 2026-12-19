//! Istege bagli (opt-in) GitHub son surum kontrolcusu.
//! Varsayilan olarak KAPALIDIR; yalnizca kullanici Ayarlar'dan acarsa
//! veya "Simdi Kontrol Et" butonuna basarsa calisir.

use native_tls::TlsConnector;
use serde::Serialize;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const REPO_HOST: &str = "api.github.com";
const REPO_PATH: &str = "/repos/HaYToKoRaZ/BambuCam-HaYTooL/releases/latest";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
}

fn parse_semver(tag: &str) -> (u32, u32, u32) {
    let cleaned = tag.trim().trim_start_matches('v');
    let mut parts = cleaned.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|s| s.split('-').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (major, minor, patch)
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

pub fn check_latest_release() -> Result<UpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();

    let tcp = TcpStream::connect((REPO_HOST, 443))
        .map_err(|e| format!("GitHub baglantisi kurulamadi: {e}"))?;
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(6)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(6)));

    let connector = TlsConnector::new().map_err(|e| format!("TLS hatasi: {e}"))?;
    let mut tls = connector
        .connect(REPO_HOST, tcp)
        .map_err(|e| format!("TLS el sikismasi basarisiz: {e}"))?;

    let req = format!(
        "GET {REPO_PATH} HTTP/1.1\r\n\
         Host: {REPO_HOST}\r\n\
         User-Agent: BambuCam-HaYTooL/{current}\r\n\
         Accept: application/vnd.github+json\r\n\
         Connection: close\r\n\r\n"
    );
    tls.write_all(req.as_bytes())
        .map_err(|e| format!("Istek gonderilemedi: {e}"))?;

    let mut response = Vec::new();
    let _ = tls.read_to_end(&mut response);
    let text = String::from_utf8_lossy(&response);
    let Some((_, body)) = text.split_once("\r\n\r\n") else {
        return Err("Gecersiz GitHub yaniti.".to_string());
    };

    // Chunked transfer encoding varsa JSON baslangic/bitisini ayikla
    let json_start = body.find('{').ok_or_else(|| "JSON bulunamadi.".to_string())?;
    let json_end = body.rfind('}').ok_or_else(|| "JSON eksik.".to_string())?;
    let val: serde_json::Value = serde_json::from_str(&body[json_start..=json_end])
        .map_err(|e| format!("JSON ayristirilamadi: {e}"))?;

    let tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Surum bilgisi bulunamadi.".to_string())?;
    let latest = tag.trim_start_matches('v').to_string();
    let release_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/releases/latest")
        .to_string();

    Ok(UpdateInfo {
        has_update: is_newer(&latest, &current),
        current_version: current,
        latest_version: latest,
        release_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer("1.0.2", "1.0.1"));
        assert!(is_newer("v1.1.0", "1.0.9"));
        assert!(!is_newer("1.0.1", "1.0.1"));
        assert!(!is_newer("1.0.0", "1.0.1"));
    }
}
