//! Bambu Lab yazici LAN kesfi (SSDP UDP multicast 239.255.255.250:2021)
//! ve yerel ag alt-ag oneki (orn. "192.168.1.") tespiti.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

const SSDP_MCAST_ADDR: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);
const BAMBU_SSDP_PORT: u16 = 2021;

#[derive(Debug, Clone)]
pub struct LanPrinter {
    pub ip: String,
    pub serial: String,
    pub name: String,
}

/// Bilgisayarin yerel LAN IPv4 adresini (hic paket gondermeden OS yonlendirme tablosundan) okur.
pub fn detect_local_ipv4() -> Option<Ipv4Addr> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    // UDP connect paket gondermez; sadece OS'un varsayilan yerel ag arayuzunu secer.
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

/// Yerel agda Bambu Lab yazicilarinin SSDP yayinlarini belirtilen sure boyunca dinler.
/// Port 2021 baska bir uygulama (orn. Bambu Studio) tarafindan tutuluyorsa guvenle bos doner.
pub fn discover_lan_printers(timeout: Duration) -> Vec<LanPrinter> {
    let sock = match UdpSocket::bind(SocketAddr::from(([0, 0, 0, 0], BAMBU_SSDP_PORT))) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let iface = detect_local_ipv4().unwrap_or(Ipv4Addr::UNSPECIFIED);
    let _ = sock.join_multicast_v4(&SSDP_MCAST_ADDR, &iface);
    if iface != Ipv4Addr::UNSPECIFIED {
        let _ = sock.join_multicast_v4(&SSDP_MCAST_ADDR, &Ipv4Addr::UNSPECIFIED);
    }
    let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));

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
                    let key = if !printer.serial.is_empty() {
                        printer.serial.clone()
                    } else {
                        printer.ip.clone()
                    };
                    found.insert(key, printer);
                }
            }
            Err(_) => {
                // Okuma zaman asimi — deadline bitene kadar devam
            }
        }
    }

    found.into_values().collect()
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
