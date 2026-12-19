//! Tek kopya korumasi: uygulama zaten aciksa ikinci kopya acilmaz,
//! mevcut pencere one getirilir.
//!
//! Yontem: sabit bir yerel (loopback) porta kilit olarak baglanilir.
//! Port doluysa ve karsidaki BambuCam ise "SHOW" istegi gonderilip cikilir.
//! Port baska bir program tarafindan tutuluyorsa kopya korumasi devre disi
//! kalir (uygulama normal acilir).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

const GUARD_PORT: u16 = 48765;
const REQUEST: &[u8] = b"BAMBUCAM-SHOW\n";
const REPLY: &[u8] = b"BAMBUCAM-OK\n";

pub enum Acquired {
    /// Bu kopya ana kopya. Dinleyici varsa ikinci kopya istekleri alinir.
    Primary(Option<TcpListener>),
    /// Baska bir BambuCam zaten acik; ona haber verildi.
    Secondary,
}

fn guard_addr() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, GUARD_PORT))
}

/// Kilidi almaya calisir. `notify_existing` false ise (ornegin `--minimized`)
/// mevcut kopyaya pencereyi gostermesi soylenmez.
pub fn acquire(notify_existing: bool) -> Acquired {
    match TcpListener::bind(guard_addr()) {
        Ok(listener) => Acquired::Primary(Some(listener)),
        Err(_) => {
            if ping_existing(notify_existing) {
                Acquired::Secondary
            } else {
                // Port baska bir programda: korumayi atla, normal ac.
                Acquired::Primary(None)
            }
        }
    }
}

fn ping_existing(notify: bool) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(&guard_addr(), Duration::from_millis(600)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
    let request: &[u8] = if notify { REQUEST } else { b"BAMBUCAM-PING\n" };
    if stream.write_all(request).is_err() {
        return false;
    }
    let mut reply = Vec::new();
    let mut reader = BufReader::new(stream);
    if reader.read_until(b'\n', &mut reply).is_err() {
        return false;
    }
    reply == REPLY
}

/// Ana kopyada ikinci kopyalardan gelen istekleri dinler.
/// `on_show` istek geldiginde (arka plan is parcaciginda) cagrilir.
pub fn listen<F>(listener: TcpListener, on_show: F)
where
    F: Fn() + Send + 'static,
{
    let _ = thread::Builder::new()
        .name("bambu-single-instance".to_string())
        .spawn(move || {
            for incoming in listener.incoming() {
                let Ok(mut stream) = incoming else { continue };
                let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
                let mut line = Vec::new();
                let mut reader = BufReader::new(match stream.try_clone() {
                    Ok(s) => s,
                    Err(_) => continue,
                });
                if reader.by_ref().take(64).read_until(b'\n', &mut line).is_err() {
                    continue;
                }
                if line == REQUEST || line == b"BAMBUCAM-PING\n" {
                    let _ = stream.write_all(REPLY);
                    let _ = stream.flush();
                    if line == REQUEST {
                        on_show();
                    }
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reply_matches_protocol() {
        assert_eq!(REPLY, b"BAMBUCAM-OK\n");
        assert_eq!(REQUEST, b"BAMBUCAM-SHOW\n");
    }
}
