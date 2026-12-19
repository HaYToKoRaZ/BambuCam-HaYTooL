//! Bambu Lab yerel Implicit FTPS (port 990) SD kart istemcisi — sifir ek crate!
//! - `/timelapse`, `/cache`, `/` klasorlerini listeler
//! - Dosyalari bilgisayara indirir (`<snapshot_dir>/sd_downloads/`)
//! - Onayli dosya silme destegi

use native_tls::{TlsConnector, TlsStream};
use serde::Serialize;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const FTPS_PORT: u16 = 990;

#[derive(Debug, Clone, Serialize)]
pub struct SdEntry {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
    pub modified: String,
}

fn sanitize_remote_path(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.contains("..") || trimmed.contains('\r') || trimmed.contains('\n') {
        return Err("Gecersiz SD kart yolu.".to_string());
    }
    if trimmed.is_empty() || trimmed == "/" {
        return Ok("/".to_string());
    }
    let clean = if trimmed.starts_with('/') {
        trimmed
    } else {
        format!("/{trimmed}")
    };
    Ok(clean)
}

fn connect_ftps_control(ip: &str, access_code: &str) -> Result<(TlsStream<TcpStream>, TlsConnector), String> {
    let addr: SocketAddr = (ip, FTPS_PORT)
        .to_socket_addrs()
        .map_err(|e| format!("FTPS adres hatasi: {e}"))?
        .next()
        .ok_or_else(|| "FTPS adresi cozulmedi".to_string())?;

    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(4))
        .map_err(|e| format!("FTPS baglanti hatasi (port 990): {e}"))?;
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(6)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(6)));

    let connector = TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .build()
        .map_err(|e| format!("FTPS TLS hatasi: {e}"))?;

    let mut tls = connector
        .connect(ip, tcp)
        .map_err(|e| format!("FTPS TLS el sikisma hatasi: {e}"))?;

    // Karsilama mesaji (220)
    let (code, msg) = read_ftp_reply(&mut tls)?;
    if code != 220 {
        return Err(format!("FTPS sunucu reddi ({code}): {msg}"));
    }

    ftp_cmd(&mut tls, "USER bblp", &[331, 230])?;
    ftp_cmd(&mut tls, &format!("PASS {access_code}"), &[230])?;
    let _ = ftp_cmd(&mut tls, "PBSZ 0", &[200]);
    let _ = ftp_cmd(&mut tls, "PROT P", &[200]);
    let _ = ftp_cmd(&mut tls, "TYPE I", &[200]);

    Ok((tls, connector))
}

fn read_ftp_reply(stream: &mut TlsStream<TcpStream>) -> Result<(u16, String), String> {
    let mut reader = BufReader::new(stream);
    let mut expected_code: Option<String> = None;

    loop {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| format!("FTPS yanit okunamadi: {e}"))?;
        if n == 0 {
            return Err("FTPS baglantisi beklenmedik sekilde kapandi.".to_string());
        }
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]).to_string();
        if trimmed.len() >= 4 && trimmed.as_bytes()[..3].iter().all(|b| b.is_ascii_digit()) {
            let code_str = &trimmed[..3];
            let sep = trimmed.as_bytes()[3];
            if sep == b'-' {
                if expected_code.is_none() {
                    expected_code = Some(code_str.to_string());
                }
            } else if sep == b' ' {
                if expected_code.is_none() || expected_code.as_deref() == Some(code_str) {
                    let code: u16 = code_str.parse().unwrap_or(0);
                    return Ok((code, trimmed));
                }
            }
        }
    }
}

fn ftp_cmd(stream: &mut TlsStream<TcpStream>, cmd: &str, ok_codes: &[u16]) -> Result<(u16, String), String> {
    stream
        .write_all(format!("{cmd}\r\n").as_bytes())
        .map_err(|e| format!("FTPS komut yazma hatasi: {e}"))?;
    stream.flush().map_err(|e| e.to_string())?;
    let (code, msg) = read_ftp_reply(stream)?;
    if !ok_codes.contains(&code) {
        return Err(format!("FTPS hata ({code}): {msg}"));
    }
    Ok((code, msg))
}

fn open_pasv_data(
    ctrl: &mut TlsStream<TcpStream>,
    ip: &str,
    connector: &TlsConnector,
) -> Result<TlsStream<TcpStream>, String> {
    let (_, msg) = ftp_cmd(ctrl, "PASV", &[227])?;
    let port = parse_pasv_port(&msg).ok_or_else(|| format!("PASV portu cozulmedi: {msg}"))?;
    let addr: SocketAddr = (ip, port)
        .to_socket_addrs()
        .map_err(|e| format!("FTPS veri adresi hatasi: {e}"))?
        .next()
        .ok_or_else(|| "FTPS veri adresi bulunamadi".to_string())?;

    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(6))
        .map_err(|e| format!("FTPS veri baglantisi kurulamadi: {e}"))?;
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(30)));
    connector
        .connect(ip, tcp)
        .map_err(|e| format!("FTPS veri TLS hatasi: {e}"))
}

pub fn parse_pasv_port(reply: &str) -> Option<u16> {
    let start = reply.find('(')?;
    let end = reply[start..].find(')')? + start;
    let parts: Vec<u16> = reply[start + 1..end]
        .split(',')
        .filter_map(|s| s.trim().parse::<u16>().ok())
        .collect();
    if parts.len() == 6 {
        Some(parts[4] * 256 + parts[5])
    } else {
        None
    }
}

pub fn parse_list_line(line: &str, parent_dir: &str) -> Option<SdEntry> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with("total ") {
        return None;
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() < 9 {
        return None;
    }
    let perms = parts[0];
    let is_dir = perms.starts_with('d');
    let size = parts[4].parse::<u64>().unwrap_or(0);
    let modified = format!("{} {} {}", parts[5], parts[6], parts[7]);
    let name = parts[8..].join(" ");
    if name == "." || name == ".." {
        return None;
    }
    let base = parent_dir.trim_end_matches('/');
    let path = if base.is_empty() {
        format!("/{name}")
    } else {
        format!("{base}/{name}")
    };
    Some(SdEntry {
        name,
        path,
        size,
        is_dir,
        modified,
    })
}

pub fn list_dir(ip: &str, access_code: &str, dir: &str) -> Result<Vec<SdEntry>, String> {
    let clean_dir = sanitize_remote_path(dir)?;
    let (mut ctrl, connector) = connect_ftps_control(ip, access_code)?;
    let mut data = open_pasv_data(&mut ctrl, ip, &connector)?;
    ftp_cmd(&mut ctrl, &format!("LIST {clean_dir}"), &[150, 125])?;

    let mut raw = String::new();
    let _ = data.read_to_string(&mut raw);
    drop(data);
    // ESP32 FTPS veri EOF sonrasinda 226/221 icin uzun bloklanmasin
    let _ = ctrl.get_ref().set_read_timeout(Some(Duration::from_millis(250)));
    let _ = read_ftp_reply(&mut ctrl);
    let _ = ftp_cmd(&mut ctrl, "QUIT", &[221]);

    let mut items: Vec<SdEntry> = raw
        .lines()
        .filter_map(|line| parse_list_line(line, &clean_dir))
        .collect();
    items.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    Ok(items)
}

pub fn download_file_with_progress<F: FnMut(u64)>(
    ip: &str,
    access_code: &str,
    remote_path: &str,
    snapshot_dir: &Path,
    mut on_progress: F,
) -> Result<(String, String), String> {
    let clean = sanitize_remote_path(remote_path)?;
    let file_name = clean
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Gecersiz dosya adi.".to_string())?
        .to_string();

    let dest_dir: PathBuf = snapshot_dir.join("sd_downloads");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Indirme klasoru olusturulamadi: {e}"))?;
    let dest_path = dest_dir.join(&file_name);

    let (mut ctrl, connector) = connect_ftps_control(ip, access_code)?;
    let mut data = open_pasv_data(&mut ctrl, ip, &connector)?;
    ftp_cmd(&mut ctrl, &format!("RETR {clean}"), &[150, 125])?;

    let mut file = fs::File::create(&dest_path)
        .map_err(|e| format!("Dosya olusturulamadi: {e}"))?;
    let mut buf = [0u8; 16384];
    let mut total_written: u64 = 0;
    loop {
        match data.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                file.write_all(&buf[..n])
                    .map_err(|e| format!("Yazma hatasi: {e}"))?;
                total_written += n as u64;
                on_progress(total_written);
            }
            Err(e) => return Err(format!("Indirme hatasi: {e}")),
        }
    }
    drop(data);
    let _ = ctrl.get_ref().set_read_timeout(Some(Duration::from_millis(250)));
    let _ = read_ftp_reply(&mut ctrl);
    let _ = ftp_cmd(&mut ctrl, "QUIT", &[221]);

    Ok((file_name, dest_path.to_string_lossy().into_owned()))
}

pub fn fetch_bytes(ip: &str, access_code: &str, remote_path: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    let clean = sanitize_remote_path(remote_path)?;
    let (mut ctrl, connector) = connect_ftps_control(ip, access_code)?;
    let mut data = open_pasv_data(&mut ctrl, ip, &connector)?;
    ftp_cmd(&mut ctrl, &format!("RETR {clean}"), &[150, 125])?;

    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match data.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if out.len() + n > max_bytes {
                    break;
                }
                out.extend_from_slice(&buf[..n]);
            }
            Err(e) => return Err(format!("Onizleme okunamadi: {e}")),
        }
    }
    drop(data);
    let _ = ctrl.get_ref().set_read_timeout(Some(Duration::from_millis(250)));
    let _ = read_ftp_reply(&mut ctrl);
    let _ = ftp_cmd(&mut ctrl, "QUIT", &[221]);
    Ok(out)
}

pub fn delete_file(ip: &str, access_code: &str, remote_path: &str) -> Result<(), String> {
    let clean = sanitize_remote_path(remote_path)?;
    if clean == "/" {
        return Err("Kok dizin silinemez.".to_string());
    }
    let (mut ctrl, _) = connect_ftps_control(ip, access_code)?;
    ftp_cmd(&mut ctrl, &format!("DELE {clean}"), &[250])?;
    let _ = ftp_cmd(&mut ctrl, "QUIT", &[221]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pasv_and_unix_list_lines() {
        assert_eq!(parse_pasv_port("227 Entering Passive Mode (192,168,1,50,195,80)."), Some(195 * 256 + 80));
        let line = "-rw-r--r-- 1 root root 1234567 Dec 19 10:20 video_01.mp4";
        let entry = parse_list_line(line, "/timelapse").unwrap();
        assert_eq!(entry.name, "video_01.mp4");
        assert_eq!(entry.path, "/timelapse/video_01.mp4");
        assert_eq!(entry.size, 1234567);
        assert!(!entry.is_dir);
    }
}
