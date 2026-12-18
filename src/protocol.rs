use native_tls::{TlsConnector, TlsStream};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

pub const CAMERA_PORT: u16 = 6000;
const AUTH_MAGIC: u32 = 0x40;
const AUTH_CMD: u32 = 0x3000;
const JPEG_SOI: [u8; 2] = [0xFF, 0xD8];
const MAX_FRAME_SIZE: usize = 10_000_000;

/// Bambu Lab P1S/P1P/A1/A1 mini 80 baytlik TLS kamera kimlik dogrulama paketi.
pub fn build_auth_payload(access_code: &str) -> [u8; 80] {
    let mut buf = [0u8; 80];
    buf[0..4].copy_from_slice(&AUTH_MAGIC.to_le_bytes());
    buf[4..8].copy_from_slice(&AUTH_CMD.to_le_bytes());
    // 8..16 sifir dolgu
    buf[16..20].copy_from_slice(b"bblp");
    // 48..80 erisim kodu (en fazla 32 bayt)
    let code_bytes = access_code.as_bytes();
    let copy_len = code_bytes.len().min(32);
    buf[48..48 + copy_len].copy_from_slice(&code_bytes[..copy_len]);
    buf
}

pub fn open_camera_stream(
    ip: &str,
    port: u16,
    access_code: &str,
    timeout: Duration,
) -> Result<TlsStream<TcpStream>, String> {
    let addr: SocketAddr = (ip, port)
        .to_socket_addrs()
        .map_err(|e| format!("Adres cozumlenemedi: {e}"))?
        .next()
        .ok_or_else(|| "Yazici adresi bulunamadi".to_string())?;

    let tcp = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|e| format!("Baglanti hatasi: {e}"))?;
    let _ = tcp.set_read_timeout(Some(timeout));
    let _ = tcp.set_write_timeout(Some(timeout));

    let connector = TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .build()
        .map_err(|e| format!("TLS baslatilamadi: {e}"))?;

    let mut tls = connector
        .connect(ip, tcp)
        .map_err(|e| format!("TLS el sikismasi basarisiz: {e}"))?;

    let auth = build_auth_payload(access_code);
    tls.write_all(&auth)
        .map_err(|e| format!("Kimlik dogrulama gonderilemedi: {e}"))?;
    tls.flush()
        .map_err(|e| format!("Kimlik dogrulama bosaltilamadi: {e}"))?;

    Ok(tls)
}

pub fn read_frame<R: Read>(reader: &mut R) -> Result<Vec<u8>, String> {
    let mut header = [0u8; 16];
    reader
        .read_exact(&mut header)
        .map_err(|e| format_io_err("Baslik okunamadi", e))?;

    let payload_size = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
    if payload_size == 0 || payload_size > MAX_FRAME_SIZE {
        return Err(format!("Gecersiz kare boyutu: {payload_size}"));
    }

    let mut payload = vec![0u8; payload_size];
    reader
        .read_exact(&mut payload)
        .map_err(|e| format_io_err("Kare verisi okunamadi", e))?;

    if payload.len() < 2 || payload[0..2] != JPEG_SOI {
        return Err("Gelen veri JPEG degil (erisim kodu yanlis olabilir)".to_string());
    }

    Ok(payload)
}

fn format_io_err(prefix: &str, err: io::Error) -> String {
    if err.kind() == io::ErrorKind::UnexpectedEof {
        "Yazici baglantiyi kapatti".to_string()
    } else {
        format!("{prefix}: {err}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_payload_matches_bambu_spec() {
        let pkt = build_auth_payload("12345678");
        assert_eq!(pkt.len(), 80);
        assert_eq!(u32::from_le_bytes(pkt[0..4].try_into().unwrap()), 0x40);
        assert_eq!(u32::from_le_bytes(pkt[4..8].try_into().unwrap()), 0x3000);
        assert_eq!(&pkt[16..20], b"bblp");
        assert_eq!(&pkt[48..56], b"12345678");
        assert_eq!(pkt[56], 0);
    }
}
