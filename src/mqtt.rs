//! Bambu Lab yerel MQTT over TLS (port 8883) istemcisi — sifir ek crate!
//! - Canli telemetri (baski %, katman, kalan sure, sicakliklar, fan, AMS, isik)
//! - Yazici komutlari (kabin isigi, duraklat/devam/durdur, hiz, sicaklik, fan)
//! - Baski tamamlanma / hata masaustu bildirimleri

use native_tls::{TlsConnector, TlsStream};
use serde::Serialize;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::notify;

pub const MQTT_PORT: u16 = 8883;

#[derive(Debug, Clone, Serialize, Default)]
pub struct AmsTray {
    pub id: String,
    pub material: String,
    pub color: String,
    pub remain: i32,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct TelemetryState {
    pub enabled: bool,
    pub connected: bool,
    pub gcode_state: String,
    pub subtask_name: String,
    pub percent: u8,
    pub remaining_min: u32,
    pub layer_num: u32,
    pub total_layer_num: u32,
    pub nozzle_temp: f32,
    pub nozzle_target: f32,
    pub bed_temp: f32,
    pub bed_target: f32,
    pub chamber_temp: f32,
    pub part_fan_pct: u8,
    pub aux_fan_pct: u8,
    pub chamber_fan_pct: u8,
    pub speed_level: u8,
    pub chamber_light_on: bool,
    pub ams_trays: Vec<AmsTray>,
    pub hms_count: usize,
    pub last_error: String,
}

pub struct MqttManager {
    state: Arc<Mutex<TelemetryState>>,
    stop_flag: Mutex<Option<Arc<AtomicBool>>>,
    cmd_tx: Mutex<Option<mpsc::Sender<String>>>,
}

impl MqttManager {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Arc::new(Mutex::new(TelemetryState::default())),
            stop_flag: Mutex::new(None),
            cmd_tx: Mutex::new(None),
        })
    }

    pub fn snapshot(&self) -> TelemetryState {
        self.state.lock().unwrap().clone()
    }

    pub fn stop(&self) {
        if let Some(flag) = self.stop_flag.lock().unwrap().take() {
            flag.store(true, Ordering::SeqCst);
        }
        *self.cmd_tx.lock().unwrap() = None;
        let mut st = self.state.lock().unwrap();
        st.connected = false;
        st.enabled = false;
    }

    pub fn start(
        &self,
        ip: String,
        serial: String,
        access_code: String,
        enabled: bool,
        notify_enabled: bool,
    ) {
        self.stop();
        if !enabled || ip.trim().is_empty() || access_code.trim().is_empty() {
            let mut st = self.state.lock().unwrap();
            *st = TelemetryState::default();
            st.enabled = enabled;
            return;
        }

        {
            let mut st = self.state.lock().unwrap();
            *st = TelemetryState::default();
            st.enabled = true;
        }

        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<String>();
        *self.stop_flag.lock().unwrap() = Some(stop.clone());
        *self.cmd_tx.lock().unwrap() = Some(tx);

        let state = self.state.clone();
        thread::Builder::new()
            .name("bambu-mqtt".to_string())
            .spawn(move || {
                mqtt_loop(ip, serial, access_code, state, stop, rx, notify_enabled);
            })
            .ok();
    }

    pub fn send_command(&self, action: &str, value: Option<i64>) -> Result<(), String> {
        let tx = self
            .cmd_tx
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "MQTT bagli degil.".to_string())?;

        let seq = chrono::Local::now().timestamp_millis().to_string();
        let payload = match action {
            "light_on" => json!({
                "system": {
                    "sequence_id": seq,
                    "command": "ledctrl",
                    "led_node": "chamber_light",
                    "led_mode": "on",
                    "led_on_time": 500,
                    "led_off_time": 500,
                    "loop_times": 1,
                    "interval_time": 1000
                }
            }),
            "light_off" => json!({
                "system": {
                    "sequence_id": seq,
                    "command": "ledctrl",
                    "led_node": "chamber_light",
                    "led_mode": "off",
                    "led_on_time": 500,
                    "led_off_time": 500,
                    "loop_times": 1,
                    "interval_time": 1000
                }
            }),
            "pause" => json!({ "print": { "sequence_id": seq, "command": "pause", "user_id": "1" } }),
            "resume" => json!({ "print": { "sequence_id": seq, "command": "resume", "user_id": "1" } }),
            "stop" => json!({ "print": { "sequence_id": seq, "command": "stop", "user_id": "1" } }),
            "speed" => {
                let lvl = value.unwrap_or(2).clamp(1, 4);
                json!({ "print": { "sequence_id": seq, "command": "print_speed", "param": lvl.to_string(), "user_id": "1" } })
            }
            "nozzle" => {
                let temp = value.unwrap_or(0).clamp(0, 300);
                json!({ "print": { "sequence_id": seq, "command": "gcode_line", "param": format!("M104 S{temp}\n"), "user_id": "1" } })
            }
            "bed" => {
                let temp = value.unwrap_or(0).clamp(0, 120);
                json!({ "print": { "sequence_id": seq, "command": "gcode_line", "param": format!("M140 S{temp}\n"), "user_id": "1" } })
            }
            "fan" => {
                let pct = value.unwrap_or(0).clamp(0, 100);
                let pwm = ((pct as f64) * 2.55).round() as i64;
                json!({ "print": { "sequence_id": seq, "command": "gcode_line", "param": format!("M106 P1 S{pwm}\n"), "user_id": "1" } })
            }
            "home" => json!({ "print": { "sequence_id": seq, "command": "gcode_line", "param": "G28\n", "user_id": "1" } }),
            "move_x" => {
                let mm = value.unwrap_or(0).clamp(-50, 50);
                json!({ "print": { "sequence_id": seq, "command": "gcode_line", "param": format!("M211 S\nG91\nG0 X{mm} F3000\nG90\n"), "user_id": "1" } })
            }
            "move_y" => {
                let mm = value.unwrap_or(0).clamp(-50, 50);
                json!({ "print": { "sequence_id": seq, "command": "gcode_line", "param": format!("M211 S\nG91\nG0 Y{mm} F3000\nG90\n"), "user_id": "1" } })
            }
            "move_z" => {
                let mm = value.unwrap_or(0).clamp(-50, 50);
                json!({ "print": { "sequence_id": seq, "command": "gcode_line", "param": format!("M211 S\nG91\nG0 Z{mm} F600\nG90\n"), "user_id": "1" } })
            }
            "extrude" => {
                let mm = value.unwrap_or(10).clamp(-50, 50);
                json!({ "print": { "sequence_id": seq, "command": "gcode_line", "param": format!("M83\nG0 E{mm} F300\n"), "user_id": "1" } })
            }
            "pushall" => json!({ "pushing": { "sequence_id": seq, "command": "pushall" } }),
            _ => return Err(format!("Bilinmeyen komut: {action}")),
        };

        tx.send(payload.to_string())
            .map_err(|_| "MQTT komut kuyrugu kapali.".to_string())
    }
}

fn mqtt_loop(
    ip: String,
    serial: String,
    access_code: String,
    state: Arc<Mutex<TelemetryState>>,
    stop: Arc<AtomicBool>,
    rx: mpsc::Receiver<String>,
    notify_enabled: bool,
) {
    let mut backoff_ms = 1500u64;
    let mut prev_gcode_state = String::new();

    while !stop.load(Ordering::SeqCst) {
        match mqtt_session(
            &ip,
            &serial,
            &access_code,
            &state,
            &stop,
            &rx,
            notify_enabled,
            &mut prev_gcode_state,
        ) {
            Ok(()) => backoff_ms = 1500,
            Err(err) => {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                {
                    let mut st = state.lock().unwrap();
                    st.connected = false;
                    st.last_error = err;
                }
            }
        }
        let mut waited = 0u64;
        while waited < backoff_ms && !stop.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(150));
            waited += 150;
        }
        backoff_ms = (backoff_ms * 2).min(12_000);
    }
}

#[allow(clippy::too_many_arguments)]
fn mqtt_session(
    ip: &str,
    serial: &str,
    access_code: &str,
    state: &Arc<Mutex<TelemetryState>>,
    stop: &Arc<AtomicBool>,
    rx: &mpsc::Receiver<String>,
    notify_enabled: bool,
    prev_gcode_state: &mut String,
) -> Result<(), String> {
    let addr: SocketAddr = (ip, MQTT_PORT)
        .to_socket_addrs()
        .map_err(|e| format!("MQTT adres hatasi: {e}"))?
        .next()
        .ok_or_else(|| "MQTT adresi cozulmedi".to_string())?;

    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(6))
        .map_err(|e| format!("MQTT baglanti hatasi: {e}"))?;
    // ESP32 TLS el sikismasi 1-3 sn surebilir; once genis zaman asimi ver!
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(8)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(8)));

    let connector = TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .build()
        .map_err(|e| format!("MQTT TLS hatasi: {e}"))?;

    let mut tls: TlsStream<TcpStream> = connector
        .connect(ip, tcp)
        .map_err(|e| format!("MQTT TLS el sikisma hatasi: {e}"))?;

    // El sikisma tamamlandi — artik komut kuyrugunu hizli kontrol etmek icin kisa okuma zaman asimi
    let _ = tls.get_ref().set_read_timeout(Some(Duration::from_millis(300)));

    // 1. MQTT CONNECT (3.1.1)
    let client_id = format!("bambucam-{}", chrono::Local::now().timestamp_millis() % 100000);
    let connect_pkt = build_mqtt_connect(&client_id, "bblp", access_code, 30);
    tls.write_all(&connect_pkt)
        .map_err(|e| format!("MQTT CONNECT gonderilemedi: {e}"))?;
    tls.flush().map_err(|e| e.to_string())?;

    // CONNACK bekle (en fazla 4 sn)
    let conn_deadline = Instant::now() + Duration::from_secs(4);
    let mut got_connack = false;
    while Instant::now() < conn_deadline && !stop.load(Ordering::SeqCst) {
        if let Some((pkt_type, _flags, payload)) = read_mqtt_packet(&mut tls)? {
            if pkt_type == 2 {
                if payload.len() >= 2 && payload[1] != 0 {
                    return Err(format!("MQTT yetkilendirme reddedildi (kod {})", payload[1]));
                }
                got_connack = true;
                break;
            }
        }
    }
    if !got_connack {
        return Err("MQTT CONNACK zaman asimi".to_string());
    }

    // 2. SUBSCRIBE device/{serial}/report (serial bos ise device/+/report)
    let sub_topic = if serial.trim().is_empty() {
        "device/+/report".to_string()
    } else {
        format!("device/{}/report", serial.trim())
    };
    let sub_pkt = build_mqtt_subscribe(1, &sub_topic);
    tls.write_all(&sub_pkt)
        .map_err(|e| format!("MQTT SUBSCRIBE hatasi: {e}"))?;
    tls.flush().map_err(|e| e.to_string())?;

    let mut active_serial = serial.trim().to_string();
    // Ilk tam durum istegi (pushall)
    if !active_serial.is_empty() {
        let pushall = json!({ "pushing": { "sequence_id": "0", "command": "pushall" } }).to_string();
        let pub_pkt = build_mqtt_publish(&format!("device/{active_serial}/request"), &pushall);
        let _ = tls.write_all(&pub_pkt);
        let _ = tls.flush();
    }

    {
        let mut st = state.lock().unwrap();
        st.connected = true;
        st.last_error.clear();
    }

    let mut last_ping = Instant::now();
    let mut pkt_seq = 10u16;

    while !stop.load(Ordering::SeqCst) {
        // Kuyruktaki kullanici komutlarini gonder
        while let Ok(cmd_json) = rx.try_recv() {
            if !active_serial.is_empty() {
                let topic = format!("device/{active_serial}/request");
                let pub_pkt = build_mqtt_publish(&topic, &cmd_json);
                tls.write_all(&pub_pkt)
                    .map_err(|e| format!("MQTT komut yazma hatasi: {e}"))?;
                let _ = tls.flush();
                pkt_seq = pkt_seq.wrapping_add(1);
            }
        }

        // 20 sn'de bir PINGREQ
        if last_ping.elapsed() >= Duration::from_secs(20) {
            tls.write_all(&[0xC0, 0x00])
                .map_err(|e| format!("MQTT PING hatasi: {e}"))?;
            let _ = tls.flush();
            last_ping = Instant::now();
        }

        // Gelen paketleri oku
        if let Some((pkt_type, flags, payload)) = read_mqtt_packet(&mut tls)? {
            if pkt_type == 3 {
                let qos = (flags >> 1) & 0x03;
                if let Some((topic, pkt_id, body)) = parse_mqtt_publish(&payload, qos) {
                    if qos == 1 {
                        if let Some(id) = pkt_id {
                            let [hi, lo] = id.to_be_bytes();
                            let _ = tls.write_all(&[0x40, 0x02, hi, lo]); // PUBACK
                            let _ = tls.flush();
                        }
                    }
                    if active_serial.is_empty() {
                        if let Some(sn) = extract_serial_from_topic(&topic) {
                            active_serial = sn;
                            let pushall = json!({ "pushing": { "sequence_id": "0", "command": "pushall" } }).to_string();
                            let pub_pkt = build_mqtt_publish(&format!("device/{active_serial}/request"), &pushall);
                            let _ = tls.write_all(&pub_pkt);
                            let _ = tls.flush();
                        }
                    }
                    if let Ok(val) = serde_json::from_slice::<Value>(body) {
                        let mut st = state.lock().unwrap();
                        apply_telemetry_json(&mut st, &val);
                        if notify_enabled && !st.gcode_state.is_empty() && st.gcode_state != *prev_gcode_state {
                            if prev_gcode_state == "RUNNING" && st.gcode_state == "FINISH" {
                                notify::send_notification(
                                    "BambuCam HaYTooL",
                                    &format!("Baskı tamamlandı! ({})", st.subtask_name),
                                );
                            } else if prev_gcode_state == "RUNNING" && st.gcode_state == "FAILED" {
                                notify::send_notification(
                                    "BambuCam HaYTooL",
                                    "Baskı durdu veya hata oluştu!",
                                );
                            }
                            *prev_gcode_state = st.gcode_state.clone();
                        }
                    }
                }
            }
        }
    }

    let _ = tls.write_all(&[0xE0, 0x00]); // DISCONNECT
    Ok(())
}

fn extract_serial_from_topic(topic: &str) -> Option<String> {
    let mut parts = topic.split('/');
    if parts.next()? == "device" {
        let sn = parts.next()?.trim();
        if !sn.is_empty() && sn != "+" {
            return Some(sn.to_string());
        }
    }
    None
}

pub fn apply_telemetry_json(st: &mut TelemetryState, root: &Value) {
    let Some(p) = root.get("print").and_then(|v| v.as_object()) else {
        return;
    };
    if let Some(s) = p.get("gcode_state").and_then(|v| v.as_str()) {
        st.gcode_state = s.to_string();
    }
    if let Some(s) = p.get("subtask_name").and_then(|v| v.as_str()) {
        if !s.is_empty() {
            st.subtask_name = s.to_string();
        }
    }
    if let Some(n) = p.get("mc_percent").and_then(|v| v.as_u64()) {
        st.percent = n.min(100) as u8;
    }
    if let Some(n) = p.get("mc_remaining_time").and_then(|v| v.as_u64()) {
        st.remaining_min = n as u32;
    }
    if let Some(n) = p.get("layer_num").and_then(|v| v.as_u64()) {
        st.layer_num = n as u32;
    }
    if let Some(n) = p.get("total_layer_num").and_then(|v| v.as_u64()) {
        st.total_layer_num = n as u32;
    }
    if let Some(n) = p.get("nozzle_temper").and_then(|v| v.as_f64()) {
        st.nozzle_temp = (n * 10.0).round() as f32 / 10.0;
    }
    if let Some(n) = p.get("nozzle_target_temper").and_then(|v| v.as_f64()) {
        st.nozzle_target = n as f32;
    }
    if let Some(n) = p.get("bed_temper").and_then(|v| v.as_f64()) {
        st.bed_temp = (n * 10.0).round() as f32 / 10.0;
    }
    if let Some(n) = p.get("bed_target_temper").and_then(|v| v.as_f64()) {
        st.bed_target = n as f32;
    }
    if let Some(n) = p.get("chamber_temper").and_then(|v| v.as_f64()) {
        st.chamber_temp = n as f32;
    }
    if let Some(n) = p.get("spd_lvl").and_then(|v| v.as_u64()) {
        st.speed_level = n.clamp(1, 4) as u8;
    }
    // Fan degerleri Bambu'da "0".."15" string olarak gelir (15 = %100)
    if let Some(pct) = parse_bambu_fan(p.get("cooling_fan_speed")) {
        st.part_fan_pct = pct;
    }
    if let Some(pct) = parse_bambu_fan(p.get("big_fan1_speed")) {
        st.aux_fan_pct = pct;
    }
    if let Some(pct) = parse_bambu_fan(p.get("big_fan2_speed")) {
        st.chamber_fan_pct = pct;
    }
    if let Some(lights) = p.get("lights_report").and_then(|v| v.as_array()) {
        for item in lights {
            if item.get("node").and_then(|v| v.as_str()) == Some("chamber_light") {
                st.chamber_light_on = item.get("mode").and_then(|v| v.as_str()) == Some("on");
            }
        }
    }
    if let Some(hms) = p.get("hms").and_then(|v| v.as_array()) {
        st.hms_count = hms.len();
    }
    if let Some(ams_units) = p.get("ams").and_then(|v| v.get("ams")).and_then(|v| v.as_array()) {
        let mut trays = Vec::new();
        for unit in ams_units {
            if let Some(arr) = unit.get("tray").and_then(|v| v.as_array()) {
                for tr in arr {
                    let mat = tr.get("tray_type").and_then(|v| v.as_str()).unwrap_or("").trim();
                    if mat.is_empty() {
                        continue;
                    }
                    let id = tr.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let raw_col = tr.get("tray_color").and_then(|v| v.as_str()).unwrap_or("CCCCCC");
                    let color = format!("#{}", raw_col.chars().take(6).collect::<String>());
                    let remain = tr.get("remain").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
                    trays.push(AmsTray {
                        id,
                        material: mat.to_string(),
                        color,
                        remain,
                    });
                }
            }
        }
        if !trays.is_empty() {
            st.ams_trays = trays;
        }
    }
}

fn parse_bambu_fan(val: Option<&Value>) -> Option<u8> {
    let raw = match val? {
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        Value::Number(n) => n.as_f64()?,
        _ => return None,
    };
    Some(((raw / 15.0) * 100.0).round().clamp(0.0, 100.0) as u8)
}

// =========================================================================
// Minimal MQTT 3.1.1 paket kodlayici / cozucu
// =========================================================================

fn push_utf8(buf: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    buf.extend_from_slice(&(b.len() as u16).to_be_bytes());
    buf.extend_from_slice(b);
}

fn push_remaining_len(buf: &mut Vec<u8>, mut len: usize) {
    loop {
        let mut byte = (len % 128) as u8;
        len /= 128;
        if len > 0 {
            byte |= 0x80;
        }
        buf.push(byte);
        if len == 0 {
            break;
        }
    }
}

fn build_mqtt_connect(client_id: &str, user: &str, pass: &str, keep_alive: u16) -> Vec<u8> {
    let mut body = Vec::new();
    push_utf8(&mut body, "MQTT");
    body.push(4); // Protocol level 3.1.1
    body.push(0xC2); // Clean session + Username + Password
    body.extend_from_slice(&keep_alive.to_be_bytes());
    push_utf8(&mut body, client_id);
    push_utf8(&mut body, user);
    push_utf8(&mut body, pass);

    let mut pkt = vec![0x10];
    push_remaining_len(&mut pkt, body.len());
    pkt.extend_from_slice(&body);
    pkt
}

fn build_mqtt_subscribe(packet_id: u16, topic: &str) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&packet_id.to_be_bytes());
    push_utf8(&mut body, topic);
    body.push(0); // QoS 0

    let mut pkt = vec![0x82];
    push_remaining_len(&mut pkt, body.len());
    pkt.extend_from_slice(&body);
    pkt
}

fn build_mqtt_publish(topic: &str, payload: &str) -> Vec<u8> {
    let mut body = Vec::new();
    push_utf8(&mut body, topic);
    body.extend_from_slice(payload.as_bytes());

    let mut pkt = vec![0x30]; // PUBLISH QoS 0
    push_remaining_len(&mut pkt, body.len());
    pkt.extend_from_slice(&body);
    pkt
}

fn read_mqtt_packet(stream: &mut TlsStream<TcpStream>) -> Result<Option<(u8, u8, Vec<u8>)>, String> {
    let mut header = [0u8; 1];
    match stream.read(&mut header) {
        Ok(0) => return Err("MQTT baglantisi kapandi".to_string()),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {
            return Ok(None);
        }
        Err(e) => return Err(format!("MQTT okuma hatasi: {e}")),
    }

    let pkt_type = header[0] >> 4;
    let flags = header[0] & 0x0F;
    let mut rem_len: usize = 0;
    let mut mult: usize = 1;
    for _ in 0..4 {
        let mut b = [0u8; 1];
        stream
            .read_exact(&mut b)
            .map_err(|e| format!("MQTT uzunluk okuma hatasi: {e}"))?;
        rem_len += ((b[0] & 0x7F) as usize) * mult;
        if (b[0] & 0x80) == 0 {
            break;
        }
        mult *= 128;
    }
    if rem_len > 2 * 1024 * 1024 {
        return Err("MQTT paket boyutu asildi".to_string());
    }
    let mut payload = vec![0u8; rem_len];
    if rem_len > 0 {
        stream
            .read_exact(&mut payload)
            .map_err(|e| format!("MQTT govde okuma hatasi: {e}"))?;
    }
    Ok(Some((pkt_type, flags, payload)))
}

fn parse_mqtt_publish(payload: &[u8], qos: u8) -> Option<(String, Option<u16>, &[u8])> {
    if payload.len() < 2 {
        return None;
    }
    let tlen = u16::from_be_bytes([payload[0], payload[1]]) as usize;
    if payload.len() < 2 + tlen {
        return None;
    }
    let topic = String::from_utf8_lossy(&payload[2..2 + tlen]).into_owned();
    let mut offset = 2 + tlen;
    let mut pkt_id = None;
    if qos > 0 {
        if payload.len() < offset + 2 {
            return None;
        }
        pkt_id = Some(u16::from_be_bytes([payload[offset], payload[offset + 1]]));
        offset += 2;
    }
    Some((topic, pkt_id, &payload[offset..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bambu_telemetry_payload() {
        let sample = json!({
            "print": {
                "gcode_state": "RUNNING",
                "subtask_name": "benchy.3mf",
                "mc_percent": 67,
                "mc_remaining_time": 42,
                "layer_num": 120,
                "total_layer_num": 200,
                "nozzle_temper": 220.4,
                "nozzle_target_temper": 220.0,
                "bed_temper": 59.8,
                "bed_target_temper": 60.0,
                "cooling_fan_speed": "15",
                "spd_lvl": 2,
                "lights_report": [{"node": "chamber_light", "mode": "on"}]
            }
        });
        let mut st = TelemetryState::default();
        apply_telemetry_json(&mut st, &sample);
        assert_eq!(st.gcode_state, "RUNNING");
        assert_eq!(st.percent, 67);
        assert_eq!(st.remaining_min, 42);
        assert_eq!(st.part_fan_pct, 100);
        assert!(st.chamber_light_on);
    }
}
