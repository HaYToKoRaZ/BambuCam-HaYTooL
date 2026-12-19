//! Bambu Lab yazici LAN kesfi:
//! 1. Paralel yerel alt-ag TCP port 6000 + TLS taramasi (~1.5 sn, Windows Firewall'a takilmaz)
//! 2. SSDP UDP multicast (239.255.255.250:2021) ile yazici adi/seri no eslestirme
//! 3. Fallback: PC yerel alt-ag oneki (orn. "192.168.1.")

use native_tls::TlsConnector;
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const SSDP_MCAST_ADDR: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);
const BAMBU_SSDP_PORT: u16 = 2021;
const BAMBU_CAMERA_PORT: u16 = 6000;

#[derive(Debug, Clone)]
pub struct LanPrinter {
    pub ip: String,
    pub serial: String,
    pub name: String,
}

/// Bilgisayarin yerel LAN IPv4 adresini (hic paket gondermeden OS yonlendirme tablosundan) okur.
pub fn detect_local_ipv4() -> Option<Ipv4Addr> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("1.1.1.1:80").ok()?;
    match sock.local_addr().ok()? {
        SocketAddr::V4(v4) => {
            let ip = *v4.ip();
            if !ip.is_loopback() && !ip.is_unspecified() {
                Some(ip)
            } else {
                None
            }
        }
        SocketAddr::V6(_) => None,
    }
}

/// Yerel agin ilk 3 oktetini dondurur (orn. "192.168.1.").
pub fn detect_local_subnet_prefix() -> String {
    if let Some(ip) = detect_local_ipv4() {
        let o = ip.octets();
        return format!("{}.{}.{}.", o[0], o[1], o[2]);
    }
    String::new()
}

/// Bambu Lab SSDP NOTIFY paketini ayristirir.
pub fn parse_ssdp_packet(text: &str, sender_ip: Option<Ipv4Addr>) -> Option<LanPrinter> {
    if !text.contains("bambu.com") && !text.contains("bambulab") {
        return None;
    }
    let mut ip = String::new();
    let mut serial = String::new();
    let mut name = String::new();

    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "location" => {
                // Bazen "192.168.1.50", bazen "http://192.168.1.50:..." olabilir
                let cleaned = val
                    .trim_start_matches("http://")
                    .trim_start_matches("https://")
                    .split('/')
                    .next()
                    .unwrap_or("")
                    .split(':')
                    .next()
                    .unwrap_or("")
                    .trim();
                if cleaned.parse::<Ipv4Addr>().is_ok() {
                    ip = cleaned.to_string();
                }
            }
            "usn" => {
                if !val.is_empty() {
                    serial = val.to_string();
                }
            }
            "devname.bambu.com" => {
                if !val.is_empty() {
                    name = val.to_string();
                }
            }
            _ => {}
        }
    }

    if ip.is_empty() {
        if let Some(s_ip) = sender_ip {
            ip = s_ip.to_string();
        }
    }
    if ip.is_empty() {
        return None;
    }
    Some(LanPrinter { ip, serial, name })
}

/// SSDP multicast dinleyici (en fazla `timeout` kadar).
fn discover_via_ssdp(timeout: Duration) -> Vec<LanPrinter> {
    let sock = match UdpSocket::bind(SocketAddr::from(([0, 0, 0, 0], BAMBU_SSDP_PORT))) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let iface = detect_local_ipv4().unwrap_or(Ipv4Addr::UNSPECIFIED);
    let _ = sock.join_multicast_v4(&SSDP_MCAST_ADDR, &iface);
    if iface != Ipv4Addr::UNSPECIFIED {
        let _ = sock.join_multicast_v4(&SSDP_MCAST_ADDR, &Ipv4Addr::UNSPECIFIED);
    }
    let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));

    let mut found: HashMap<String, LanPrinter> = HashMap::new();
    let deadline = Instant::now() + timeout;
    let mut buf = [0u8; 4096];

    while Instant::now() < deadline {
        match sock.recv_from(&mut buf) {
            Ok((n, src)) => {
                let text = String::from_utf8_lossy(&buf[..n]);
                let sender_ip = match src {
                    SocketAddr::V4(v4) => Some(*v4.ip()),
                    SocketAddr::V6(_) => None,
                };
                if let Some(printer) = parse_ssdp_packet(&text, sender_ip) {
                    found.insert(printer.ip.clone(), printer);
                }
            }
            Err(_) => {}
        }
    }

    found.into_values().collect()
}

/// Paralel yerel alt-ag TCP port 6000 + TLS taramasi (~1.2 - 1.8 sn).
/// Giden TCP baglantisi oldugu icin Windows Firewall gelen paket engelinden etkilenmez.
fn scan_subnet_port_6000() -> Vec<String> {
    let Some(local_ip) = detect_local_ipv4() else {
        return Vec::new();
    };
    let [a, b, c, self_last] = local_ip.octets();
    let queue: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(
        (1u8..=254u8).filter(|&h| h != self_last).collect(),
    ));
    let found: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let connector = match TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .build()
    {
        Ok(c) => Arc::new(c),
        Err(_) => return Vec::new(),
    };

    let worker_count = 64usize;
    let mut handles = Vec::with_capacity(worker_count);
    for _ in 0..worker_count {
        let q = queue.clone();
        let out = found.clone();
        let tls = connector.clone();
        handles.push(thread::spawn(move || loop {
            let next_host = {
                let mut guard = q.lock().unwrap();
                guard.pop()
            };
            let Some(host) = next_host else { break };
            let ip = Ipv4Addr::new(a, b, c, host);
            let addr = SocketAddr::from((ip, BAMBU_CAMERA_PORT));
            if let Ok(stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(320)) {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(600)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(600)));
                // Bambu kamera servisi port 6000 uzerinde TLS konusur; TLS handshake dogrulamasi yap
                let ip_str = ip.to_string();
                if tls.connect(&ip_str, stream).is_ok() {
                    out.lock().unwrap().push(ip_str);
                }
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }

    let mut list = found.lock().unwrap().clone();
    list.sort();
    list
}

/// Hibrit kesif: SSDP multicast + paralel port 6000 TLS taramasini ayni anda calistirir ve birlestirir.
pub fn discover_lan_printers(timeout: Duration) -> Vec<LanPrinter> {
    let ssdp_handle = thread::spawn(move || discover_via_ssdp(timeout));
    let scanned_ips = scan_subnet_port_6000();
    let ssdp_list = ssdp_handle.join().unwrap_or_default();

    let mut by_ip: HashMap<String, LanPrinter> = HashMap::new();
    for p in ssdp_list {
        by_ip.insert(p.ip.clone(), p);
    }
    for ip in scanned_ips {
        by_ip.entry(ip.clone()).or_insert_with(|| LanPrinter {
            ip,
            serial: String::new(),
            name: String::new(),
        });
    }

    let mut result: Vec<LanPrinter> = by_ip.into_values().collect();
    result.sort_by(|x, y| x.ip.cmp(&y.ip));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bambu_ssdp_notify() {
        let pkt = "NOTIFY * HTTP/1.1\r\nHOST: 239.255.255.250:1990\r\nServer: UPnP/1.0\r\nLocation: 192.168.50.22\r\nNT: urn:bambulab-com:device:3dprinter:1\r\nUSN: 01P0TEST9999\r\nDevName.bambu.com: My P1S\r\n\r\n";
        let p = parse_ssdp_packet(pkt, None).unwrap();
        assert_eq!(p.ip, "192.168.50.22");
        assert_eq!(p.serial, "01P0TEST9999");
        assert_eq!(p.name, "My P1S");
    }
}
