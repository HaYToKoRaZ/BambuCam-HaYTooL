//! GitHub Releases son surum kontrolcusu ve tek tikla otomatik guncelleyici.

use native_tls::TlsConnector;
use serde::Serialize;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const REPO_HOST: &str = "api.github.com";
const REPO_PATH: &str = "/repos/HaYToKoRaZ/BambuCam-HaYTooL/releases/latest";
const ALLOWED_RELEASE_PREFIX: &str =
    "https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/releases/download/";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub download_url: String,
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

    let mut download_url = String::new();
    if let Some(assets) = val.get("assets").and_then(|a| a.as_array()) {
        for asset in assets {
            let name = asset
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let url = asset
                .get("browser_download_url")
                .and_then(|u| u.as_str())
                .unwrap_or("");
            #[cfg(windows)]
            let matches_os = name.ends_with(".exe") && name.contains("windows");
            #[cfg(not(windows))]
            let matches_os = name.ends_with(".tar.gz") && name.contains("linux");
            if matches_os && url.starts_with(ALLOWED_RELEASE_PREFIX) {
                download_url = url.to_string();
                break;
            }
        }
    }

    Ok(UpdateInfo {
        has_update: is_newer(&latest, &current),
        current_version: current,
        latest_version: latest,
        release_url,
        download_url,
    })
}

fn parse_https_url(url: &str) -> Result<(String, String), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Yalnizca HTTPS indirme desteklenir.".to_string())?;
    let (host, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if host.is_empty() {
        return Err("Gecersiz indirme adresi.".to_string());
    }
    Ok((host.to_string(), path.to_string()))
}

fn https_get_follow_redirects(initial_url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    let mut url = initial_url.to_string();
    let current = env!("CARGO_PKG_VERSION");

    for _ in 0..6 {
        let (host, path) = parse_https_url(&url)?;
        let tcp = TcpStream::connect((host.as_str(), 443))
            .map_err(|e| format!("Indirme sunucusuna baglanilamadi: {e}"))?;
        let _ = tcp.set_read_timeout(Some(Duration::from_secs(30)));
        let _ = tcp.set_write_timeout(Some(Duration::from_secs(10)));

        let connector = TlsConnector::new().map_err(|e| format!("TLS hatasi: {e}"))?;
        let mut tls = connector
            .connect(&host, tcp)
            .map_err(|e| format!("TLS el sikisma hatasi: {e}"))?;

        let req = format!(
            "GET {path} HTTP/1.1\r\n\
             Host: {host}\r\n\
             User-Agent: BambuCam-HaYTooL/{current}\r\n\
             Accept: application/octet-stream\r\n\
             Connection: close\r\n\r\n"
        );
        tls.write_all(req.as_bytes())
            .map_err(|e| format!("Indirme istegi gonderilemedi: {e}"))?;

        let mut raw = Vec::new();
        let mut buf = [0u8; 16384];
        loop {
            match tls.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if raw.len() + n > max_bytes {
                        return Err("Indirilen dosya beklenenden buyuk.".to_string());
                    }
                    raw.extend_from_slice(&buf[..n]);
                }
                Err(e) => return Err(format!("Indirme okuma hatasi: {e}")),
            }
        }

        let Some(split) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
            return Err("Gecersiz HTTP yaniti.".to_string());
        };
        let head = String::from_utf8_lossy(&raw[..split]);
        let status_code: u16 = head
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|c| c.parse().ok())
            .unwrap_or(0);

        if matches!(status_code, 301 | 302 | 303 | 307 | 308) {
            let loc = head
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    if k.trim().eq_ignore_ascii_case("location") {
                        Some(v.trim().to_string())
                    } else {
                        None
                    }
                })
                .ok_or_else(|| "Yonlendirme adresi bulunamadi.".to_string())?;
            url = loc;
            continue;
        }

        if status_code != 200 {
            return Err(format!("Indirme basarisiz (HTTP {status_code})."));
        }
        return Ok(raw[split + 4..].to_vec());
    }

    Err("Cok fazla yonlendirme.".to_string())
}

/// Son surumu GitHub'dan indirir, dogrular ve mevcut calistirilabilir dosyayi yenisiyle degistirir.
pub fn download_and_install_update() -> Result<String, String> {
    let info = check_latest_release()?;
    if !info.has_update {
        return Err(format!("En guncel surumdesiniz (v{}).", info.current_version));
    }
    if info.download_url.is_empty() {
        return Err("Bu platform icin hazir indirme dosyasi bulunamadi.".to_string());
    }

    let bytes = https_get_follow_redirects(&info.download_url, 40 * 1024 * 1024)?;
    if bytes.len() < 400_000 {
        return Err("Indirilen guncelleme dosyasi gecersiz (cok kucuk).".to_string());
    }

    #[cfg(windows)]
    {
        if !bytes.starts_with(b"MZ") {
            return Err("Indirilen dosya gecerli bir Windows uygulamasi degil.".to_string());
        }
        let cur_exe = std::env::current_exe()
            .map_err(|e| format!("Uygulama yolu alinamadi: {e}"))?;
        let new_exe = cur_exe.with_extension("exe.new");
        fs::write(&new_exe, &bytes)
            .map_err(|e| format!("Yeni surum diske yazilamadi: {e}"))?;

        let bat_path = std::env::temp_dir().join("bambucam_autoupdate.cmd");
        let cur_str = cur_exe.to_string_lossy();
        let new_str = new_exe.to_string_lossy();
        let script = format!(
            "@echo off\r\n\
             timeout /t 2 /nobreak >nul\r\n\
             for /L %%i in (1,1,10) do (\r\n\
               move /y \"{new_str}\" \"{cur_str}\" >nul 2>&1 && goto done\r\n\
               timeout /t 1 /nobreak >nul\r\n\
             )\r\n\
             :done\r\n\
             start \"\" \"{cur_str}\"\r\n\
             del \"%~f0\" >nul 2>&1\r\n"
        );
        fs::write(&bat_path, script)
            .map_err(|e| format!("Guncelleme betigi olusturulamadi: {e}"))?;

        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        const DETACHED_PROCESS: u32 = 0x00000008;
        std::process::Command::new("cmd")
            .args(["/C", &bat_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
            .spawn()
            .map_err(|e| format!("Guncelleyici baslatilamadi: {e}"))?;

        Ok(info.latest_version)
    }

    #[cfg(not(windows))]
    {
        let _ = bytes;
        Err("Linux otomatik guncelleme icin GitHub Releases sayfasini kullanin.".to_string())
    }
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
