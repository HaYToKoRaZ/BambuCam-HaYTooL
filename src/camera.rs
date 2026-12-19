use chrono::Local;
use serde::Serialize;
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::autostart;
use crate::config::{
    detect_bambu_printers, resolve_access_code, save_config, validate_host, validate_port,
    AppConfig, PrinterProfile,
};
use crate::notify;
use crate::protocol::{open_camera_stream, read_frame, CAMERA_PORT};
use crate::timelapse::{TimelapseManager, TimelapseStatus};

#[derive(Debug, Serialize)]
pub struct PublicPrinter {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub active: bool,
}

#[derive(Debug, Serialize)]
pub struct CameraStatus {
    pub version: &'static str,
    pub configured: bool,
    pub connected: bool,
    pub frames_total: u64,
    pub last_frame_age: Option<f64>,
    pub fps: f64,
    pub error: String,
    pub seq: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DetectedPrinterView {
    pub index: usize,
    pub label: String,
    pub ip: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct PublicConfig {
    pub version: &'static str,
    pub system_lang: String,
    pub local_subnet_prefix: String,
    pub ip: String,
    pub port: u16,
    pub snapshot_dir: String,
    pub language: String,
    pub theme: String,
    pub color_mode: String,
    pub rotated: bool,
    pub auto_pause_bg: bool,
    pub auto_resume_fg: bool,
    pub start_minimized: bool,
    pub autostart_enabled: bool,
    pub notify_connection: bool,
    pub timelapse_enabled: bool,
    pub timelapse_mode: String,
    pub timelapse_interval_sec: u64,
    pub timelapse_folder_layout: String,
    pub timelapse: TimelapseStatus,
    pub check_updates: bool,
    pub tray_hover_preview: bool,
    pub tray_hover_width: u32,
    pub tray_hover_height: u32,
    pub lock_aspect_ratio: bool,
    pub enable_telemetry_osd: bool,
    pub enable_printer_controls: bool,
    pub enable_sd_card: bool,
    pub printers: Vec<PublicPrinter>,
    pub active_printer_id: String,
    pub has_access_code: bool,
    pub code_source: String,
    pub using_bambu_auto: bool,
    pub auto_setup_notice: String,
}

#[derive(Debug, Default)]
struct StoreInner {
    frame: Option<Arc<Vec<u8>>>,
    seq: u64,
    frames_total: u64,
    last_frame_at: Option<Instant>,
    connected: bool,
    configured: bool,
    last_error: String,
    recent: VecDeque<Instant>,
}

pub struct FrameStore {
    inner: Mutex<StoreInner>,
    cond: Condvar,
}

impl FrameStore {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(StoreInner::default()),
            cond: Condvar::new(),
        })
    }

    pub fn reset_for_reconfig(&self, configured: bool, error: String) {
        let mut g = self.inner.lock().unwrap();
        g.frame = None;
        g.connected = false;
        g.configured = configured;
        g.last_error = error;
        g.recent.clear();
        self.cond.notify_all();
    }

    pub fn publish(&self, frame: Vec<u8>) {
        let now = Instant::now();
        let mut g = self.inner.lock().unwrap();
        g.frame = Some(Arc::new(frame));
        g.seq += 1;
        g.frames_total += 1;
        g.last_frame_at = Some(now);
        g.recent.push_back(now);
        while let Some(&front) = g.recent.front() {
            if now.duration_since(front).as_secs_f64() > 5.0 {
                g.recent.pop_front();
            } else {
                break;
            }
        }
        g.connected = true;
        g.configured = true;
        g.last_error.clear();
        self.cond.notify_all();
    }

    pub fn set_connected(&self, value: bool, error: Option<String>) {
        let mut g = self.inner.lock().unwrap();
        g.connected = value;
        if let Some(err) = error {
            g.last_error = err;
        }
        self.cond.notify_all();
    }

    pub fn wait_next(&self, last_seq: u64, timeout: Duration) -> (u64, Option<Arc<Vec<u8>>>) {
        let g = self.inner.lock().unwrap();
        let (g, _) = self
            .cond
            .wait_timeout_while(g, timeout, |st| st.seq == last_seq && st.connected)
            .unwrap();
        (g.seq, g.frame.clone())
    }

    pub fn snapshot_frame(&self, timeout: Duration) -> Option<Arc<Vec<u8>>> {
        let g = self.inner.lock().unwrap();
        let (g, _) = self
            .cond
            .wait_timeout_while(g, timeout, |st| st.frame.is_none())
            .unwrap();
        g.frame.clone()
    }

    pub fn status(&self) -> CameraStatus {
        let now = Instant::now();
        let g = self.inner.lock().unwrap();
        let recent_times: Vec<Instant> = g
            .recent
            .iter()
            .copied()
            .filter(|t| now.duration_since(*t).as_secs_f64() <= 5.0)
            .collect();
        let fps = if recent_times.len() >= 2 {
            let span = recent_times
                .last()
                .unwrap()
                .duration_since(*recent_times.first().unwrap())
                .as_secs_f64();
            if span > 0.0 {
                (recent_times.len() - 1) as f64 / span
            } else {
                0.0
            }
        } else {
            0.0
        };
        let last_frame_age = g
            .last_frame_at
            .map(|t| (now.duration_since(t).as_secs_f64() * 100.0).round() / 100.0);

        CameraStatus {
            version: env!("CARGO_PKG_VERSION"),
            configured: g.configured,
            connected: g.connected,
            frames_total: g.frames_total,
            last_frame_age,
            fps: (fps * 100.0).round() / 100.0,
            error: g.last_error.clone(),
            seq: g.seq,
        }
    }
}

pub struct ConfigUpdate {
    pub ip: Option<String>,
    pub port: Option<u16>,
    pub serial: Option<String>,
    pub access_code: Option<String>,
    pub detected_index: Option<usize>,
    pub snapshot_dir: Option<String>,
    pub language: Option<String>,
    pub theme: Option<String>,
    pub color_mode: Option<String>,
    pub rotated: Option<bool>,
    pub auto_pause_bg: Option<bool>,
    pub auto_resume_fg: Option<bool>,
    pub start_minimized: Option<bool>,
    pub autostart_enabled: Option<bool>,
    pub notify_connection: Option<bool>,
    pub timelapse_enabled: Option<bool>,
    pub timelapse_mode: Option<String>,
    pub timelapse_interval_sec: Option<u64>,
    pub timelapse_folder_layout: Option<String>,
    pub check_updates: Option<bool>,
    pub tray_hover_preview: Option<bool>,
    pub tray_hover_width: Option<u32>,
    pub tray_hover_height: Option<u32>,
    pub lock_aspect_ratio: Option<bool>,
    pub enable_telemetry_osd: Option<bool>,
    pub enable_printer_controls: Option<bool>,
    pub enable_sd_card: Option<bool>,
    pub printer_name: Option<String>,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct DownloadProgress {
    pub active: bool,
    pub done: bool,
    pub cached: bool,
    pub open_after: bool,
    pub filename: String,
    pub saved_path: String,
    pub downloaded: u64,
    pub total: u64,
    pub error: String,
}

pub struct CameraManager {
    config_path: PathBuf,
    cfg: Mutex<AppConfig>,
    store: Arc<FrameStore>,
    timelapse: Arc<TimelapseManager>,
    mqtt: Arc<crate::mqtt::MqttManager>,
    thumb_cache: Mutex<std::collections::HashMap<String, Vec<u8>>>,
    download_progress: Arc<Mutex<DownloadProgress>>,
    ftps_lock: Mutex<()>,
    worker_stop: Mutex<Option<Arc<AtomicBool>>>,
    auto_setup_notice: Mutex<Option<String>>,
}

impl CameraManager {
    pub fn new(config_path: PathBuf, cfg: AppConfig, store: Arc<FrameStore>) -> Arc<Self> {
        let timelapse = TimelapseManager::start(
            store.clone(),
            cfg.timelapse_enabled,
            cfg.timelapse_mode.clone(),
            cfg.timelapse_interval_sec,
            cfg.timelapse_folder_layout.clone(),
            PathBuf::from(&cfg.snapshot_dir),
        );
        Arc::new(Self {
            config_path,
            cfg: Mutex::new(cfg),
            store,
            timelapse,
            mqtt: crate::mqtt::MqttManager::new(),
            thumb_cache: Mutex::new(std::collections::HashMap::new()),
            download_progress: Arc::new(Mutex::new(DownloadProgress::default())),
            ftps_lock: Mutex::new(()),
            worker_stop: Mutex::new(None),
            auto_setup_notice: Mutex::new(None),
        })
    }

    /// Ilk acilista ayar/IP yoksa Bambu Studio + LAN port 6000 taramasiyla otomatik bulur ve kaydeder.
    pub fn auto_setup_first_run(&self) -> bool {
        let need_setup = {
            let cfg = self.cfg.lock().unwrap();
            cfg.ip.trim().is_empty()
        };
        if !need_setup {
            return false;
        }
        let found = detect_bambu_printers(None);
        if found.is_empty() {
            return false;
        }
        let enriched = enrich_with_lan_discovery(&found);
        let Some(picked) = enriched.into_iter().find(|p| !p.ip.is_empty()) else {
            return false;
        };
        let Some(raw) = found.get(picked.index) else {
            return false;
        };
        let printer_name = if picked.name.trim().is_empty() {
            "Yazıcı 1".to_string()
        } else {
            picked.name.trim().chars().take(32).collect()
        };
        {
            let mut cfg = self.cfg.lock().unwrap();
            cfg.ip = picked.ip.clone();
            cfg.port = CAMERA_PORT;
            cfg.serial = raw.serial.clone();
            cfg.access_code = raw.access_code.clone();
            let id = "p1".to_string();
            cfg.printers = vec![PrinterProfile {
                id: id.clone(),
                name: printer_name.clone(),
                ip: picked.ip.clone(),
                port: CAMERA_PORT,
                serial: raw.serial.clone(),
                access_code: raw.access_code.clone(),
            }];
            cfg.active_printer_id = id;
            let _ = save_config(&self.config_path, &cfg);
        }
        let notice = format!("Yazıcı otomatik bulundu ve kaydedildi: {printer_name} ({})", picked.ip);
        *self.auto_setup_notice.lock().unwrap() = Some(notice.clone());
        notify::send_notification("BambuCam HaYTooL", &notice);
        true
    }

    pub fn hover_preview_settings(&self) -> (bool, u32, u32) {
        let cfg = self.cfg.lock().unwrap();
        (cfg.tray_hover_preview, cfg.tray_hover_width, cfg.tray_hover_height)
    }

    pub fn aspect_ratio_locked(&self) -> bool {
        self.cfg.lock().unwrap().lock_aspect_ratio
    }

    pub fn effective_language(&self) -> String {
        let lang = self.cfg.lock().unwrap().language.clone();
        if lang == "auto" || lang.trim().is_empty() {
            crate::config::detect_system_language().to_string()
        } else {
            lang
        }
    }

    pub fn window_geometry(&self) -> (u32, u32, Option<i32>, Option<i32>) {
        let cfg = self.cfg.lock().unwrap();
        (cfg.window_width, cfg.window_height, cfg.window_x, cfg.window_y)
    }

    pub fn save_window_geometry(&self, w: u32, h: u32, x: Option<i32>, y: Option<i32>) {
        let mut cfg = self.cfg.lock().unwrap();
        cfg.window_width = w.clamp(360, 3840);
        cfg.window_height = h.clamp(202, 2160);
        if x.is_some() && y.is_some() {
            cfg.window_x = x;
            cfg.window_y = y;
        }
        let _ = save_config(&self.config_path, &cfg);
    }

    pub fn start_or_restart(&self) -> Result<&'static str, String> {
        self.stop();

        let (ip, port, serial, access_code, source, notify_enabled, printer_label, mqtt_on) = {
            let cfg = self.cfg.lock().unwrap();
            let (code, src) = resolve_access_code(&cfg);
            let label = cfg
                .printers
                .iter()
                .find(|p| p.id == cfg.active_printer_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| cfg.ip.clone());
            let mut serial = cfg.serial.trim().to_string();
            if serial.is_empty() {
                let custom = if cfg.bambu_conf_path.trim().is_empty() {
                    None
                } else {
                    Some(cfg.bambu_conf_path.as_str())
                };
                let found = detect_bambu_printers(custom);
                if found.len() == 1 {
                    serial = found[0].serial.clone();
                }
            }
            (
                cfg.ip.trim().to_string(),
                cfg.port,
                serial,
                code,
                src,
                cfg.notify_connection,
                label,
                cfg.enable_telemetry_osd || cfg.enable_printer_controls,
            )
        };

        if ip.is_empty() || access_code.is_none() {
            self.mqtt.stop();
            let mut missing = Vec::new();
            if ip.is_empty() {
                missing.push("Yazici IP");
            }
            if access_code.is_none() {
                missing.push("Erisim kodu");
            }
            let msg = format!("Kurulum gerekli: {}", missing.join(", "));
            self.store.reset_for_reconfig(false, msg.clone());
            return Err(msg);
        }

        let code = access_code.unwrap();
        self.store.reset_for_reconfig(true, String::new());
        self.mqtt.start(ip.clone(), serial, code.clone(), mqtt_on, notify_enabled);

        let stop_flag = Arc::new(AtomicBool::new(false));
        *self.worker_stop.lock().unwrap() = Some(stop_flag.clone());

        let store = self.store.clone();
        thread::Builder::new()
            .name("bambu-camera".to_string())
            .spawn(move || {
                camera_loop(
                    ip,
                    port,
                    code,
                    store,
                    stop_flag,
                    notify_enabled,
                    printer_label,
                )
            })
            .map_err(|e| format!("Kamera is parcacigi baslatilamadi: {e}"))?;

        Ok(source)
    }

    pub fn update_config(&self, upd: ConfigUpdate) -> Result<&'static str, String> {
        if let Some(enable_auto) = upd.autostart_enabled {
            autostart::set_enabled(enable_auto)?;
        }

        let needs_reconnect = upd.ip.is_some()
            || upd.port.is_some()
            || upd.detected_index.is_some()
            || upd.serial.is_some()
            || upd.access_code.is_some()
            || upd.notify_connection.is_some();

        {
            let mut cfg = self.cfg.lock().unwrap();
            if let Some(ip) = upd.ip {
                cfg.ip = validate_host(&ip)?;
            }
            if let Some(port) = upd.port {
                cfg.port = validate_port(port)?;
            }
            if let Some(dir) = upd.snapshot_dir {
                let trimmed = dir.trim();
                if !trimmed.is_empty() {
                    cfg.snapshot_dir = trimmed.to_string();
                }
            }
            if let Some(lang) = upd.language {
                let trimmed = lang.trim();
                if !trimmed.is_empty() && trimmed.len() <= 10 {
                    cfg.language = trimmed.to_string();
                }
            }
            if let Some(theme) = upd.theme {
                let trimmed = theme.trim();
                if matches!(trimmed, "green" | "blue" | "amber" | "purple" | "rose" | "cyan") {
                    cfg.theme = trimmed.to_string();
                }
            }
            if let Some(cm) = upd.color_mode {
                let trimmed = cm.trim();
                if matches!(trimmed, "auto" | "dark" | "light") {
                    cfg.color_mode = trimmed.to_string();
                }
            }
            if let Some(rot) = upd.rotated {
                cfg.rotated = rot;
            }
            if let Some(ap) = upd.auto_pause_bg {
                cfg.auto_pause_bg = ap;
            }
            if let Some(ar) = upd.auto_resume_fg {
                cfg.auto_resume_fg = ar;
            }
            if let Some(sm) = upd.start_minimized {
                cfg.start_minimized = sm;
            }
            if let Some(nc) = upd.notify_connection {
                cfg.notify_connection = nc;
            }
            if let Some(te) = upd.timelapse_enabled {
                cfg.timelapse_enabled = te;
            }
            if let Some(tm) = upd.timelapse_mode {
                if matches!(tm.as_str(), "interval" | "full") {
                    cfg.timelapse_mode = tm;
                }
            }
            if let Some(ti) = upd.timelapse_interval_sec {
                cfg.timelapse_interval_sec = ti.clamp(5, 3600);
            }
            if let Some(tl) = upd.timelapse_folder_layout {
                if matches!(tl.as_str(), "hourly" | "daily" | "flat") {
                    cfg.timelapse_folder_layout = tl;
                }
            }
            if let Some(v) = upd.enable_telemetry_osd {
                cfg.enable_telemetry_osd = v;
            }
            if let Some(v) = upd.enable_printer_controls {
                cfg.enable_printer_controls = v;
            }
            if let Some(v) = upd.enable_sd_card {
                cfg.enable_sd_card = v;
            }
            if let Some(cu) = upd.check_updates {
                cfg.check_updates = cu;
            }
            if let Some(thp) = upd.tray_hover_preview {
                cfg.tray_hover_preview = thp;
            }
            if let Some(thw) = upd.tray_hover_width {
                cfg.tray_hover_width = thw.clamp(220, 720);
            }
            if let Some(thh) = upd.tray_hover_height {
                cfg.tray_hover_height = thh.clamp(124, 420);
            }
            if let Some(lar) = upd.lock_aspect_ratio {
                cfg.lock_aspect_ratio = lar;
            }

            if let Some(idx) = upd.detected_index {
                let custom = if cfg.bambu_conf_path.trim().is_empty() {
                    None
                } else {
                    Some(cfg.bambu_conf_path.as_str())
                };
                let printers = detect_bambu_printers(custom);
                let picked = printers
                    .get(idx)
                    .ok_or_else(|| "Secilen Bambu Studio yazicisi bulunamadi.".to_string())?;
                cfg.serial = picked.serial.clone();
                cfg.access_code.clear();
            } else {
                if let Some(serial) = upd.serial {
                    cfg.serial = serial.trim().chars().take(64).collect();
                }
                if let Some(code) = upd.access_code {
                    let trimmed = code.trim();
                    if trimmed.len() > 64 {
                        return Err("Erisim kodu cok uzun.".to_string());
                    }
                    if !trimmed.is_empty() {
                        cfg.access_code = trimmed.to_string();
                    }
                }
            }

            // Aktif profili senkronize et
            if !cfg.ip.trim().is_empty() {
                let active_id = cfg.active_printer_id.clone();
                let sync_ip = cfg.ip.clone();
                let sync_port = cfg.port;
                let sync_serial = cfg.serial.clone();
                let sync_code = cfg.access_code.clone();
                let new_name = upd
                    .printer_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from);

                if let Some(p) = cfg.printers.iter_mut().find(|p| p.id == active_id) {
                    p.ip = sync_ip;
                    p.port = sync_port;
                    p.serial = sync_serial;
                    p.access_code = sync_code;
                    if let Some(n) = new_name {
                        p.name = n;
                    }
                } else {
                    let id = format!("p{}", cfg.printers.len() + 1);
                    let name = new_name.unwrap_or_else(|| format!("Yazıcı {}", cfg.printers.len() + 1));
                    cfg.printers.push(PrinterProfile {
                        id: id.clone(),
                        name,
                        ip: sync_ip,
                        port: sync_port,
                        serial: sync_serial,
                        access_code: sync_code,
                    });
                    cfg.active_printer_id = id;
                }
            }

            self.timelapse.configure(
                cfg.timelapse_enabled,
                cfg.timelapse_mode.clone(),
                cfg.timelapse_interval_sec,
                cfg.timelapse_folder_layout.clone(),
                PathBuf::from(&cfg.snapshot_dir),
            );

            let mqtt_on = cfg.enable_telemetry_osd || cfg.enable_printer_controls;
            if !mqtt_on {
                self.mqtt.stop();
            } else if !needs_reconnect && !self.mqtt.snapshot().enabled {
                if let (Some(code), _) = resolve_access_code(&cfg) {
                    if !cfg.ip.trim().is_empty() {
                        self.mqtt.start(
                            cfg.ip.trim().to_string(),
                            cfg.serial.trim().to_string(),
                            code,
                            true,
                            cfg.notify_connection,
                        );
                    }
                }
            }

            save_config(&self.config_path, &cfg)
                .map_err(|e| format!("config.json kaydedilemedi: {e}"))?;
            if !needs_reconnect {
                let (_, src) = resolve_access_code(&cfg);
                return Ok(src);
            }
        }

        self.start_or_restart()
    }

    pub fn add_printer(
        &self,
        name: String,
        ip: String,
        port: u16,
        serial: String,
        access_code: String,
    ) -> Result<&'static str, String> {
        let valid_ip = validate_host(&ip)?;
        let valid_port = validate_port(port)?;
        {
            let mut cfg = self.cfg.lock().unwrap();
            let id = format!("p{}", chrono::Local::now().timestamp_millis());
            let clean_name = if name.trim().is_empty() {
                format!("Yazıcı {}", cfg.printers.len() + 1)
            } else {
                name.trim().chars().take(32).collect()
            };
            cfg.printers.push(PrinterProfile {
                id: id.clone(),
                name: clean_name,
                ip: valid_ip.clone(),
                port: valid_port,
                serial: serial.trim().chars().take(64).collect(),
                access_code: access_code.trim().chars().take(64).collect(),
            });
            cfg.active_printer_id = id;
            cfg.ip = valid_ip;
            cfg.port = valid_port;
            cfg.serial = serial.trim().to_string();
            cfg.access_code = access_code.trim().to_string();
            save_config(&self.config_path, &cfg)
                .map_err(|e| format!("config.json kaydedilemedi: {e}"))?;
        }
        self.start_or_restart()
    }

    pub fn switch_printer(&self, id: &str) -> Result<&'static str, String> {
        {
            let mut cfg = self.cfg.lock().unwrap();
            let Some(picked) = cfg.printers.iter().find(|p| p.id == id).cloned() else {
                return Err("Yazici profili bulunamadi.".to_string());
            };
            cfg.active_printer_id = picked.id;
            cfg.ip = picked.ip;
            cfg.port = picked.port;
            cfg.serial = picked.serial;
            cfg.access_code = picked.access_code;
            save_config(&self.config_path, &cfg)
                .map_err(|e| format!("config.json kaydedilemedi: {e}"))?;
        }
        self.start_or_restart()
    }

    pub fn delete_printer(&self, id: &str) -> Result<(), String> {
        let should_restart = {
            let mut cfg = self.cfg.lock().unwrap();
            cfg.printers.retain(|p| p.id != id);
            if cfg.active_printer_id == id {
                if let Some(first) = cfg.printers.first().cloned() {
                    cfg.active_printer_id = first.id;
                    cfg.ip = first.ip;
                    cfg.port = first.port;
                    cfg.serial = first.serial;
                    cfg.access_code = first.access_code;
                    save_config(&self.config_path, &cfg)
                        .map_err(|e| format!("config.json kaydedilemedi: {e}"))?;
                    true
                } else {
                    cfg.active_printer_id.clear();
                    cfg.ip.clear();
                    cfg.serial.clear();
                    cfg.access_code.clear();
                    save_config(&self.config_path, &cfg)
                        .map_err(|e| format!("config.json kaydedilemedi: {e}"))?;
                    false
                }
            } else {
                save_config(&self.config_path, &cfg)
                    .map_err(|e| format!("config.json kaydedilemedi: {e}"))?;
                return Ok(());
            }
        };
        if should_restart {
            let _ = self.start_or_restart();
        } else {
            self.stop();
            self.store
                .reset_for_reconfig(false, "Kurulum gerekli: Yazici IP, Erisim kodu".to_string());
        }
        Ok(())
    }

    pub fn set_snapshot_dir(&self, dir: PathBuf) -> Result<String, String> {
        let dir_str = dir.to_string_lossy().into_owned();
        let mut cfg = self.cfg.lock().unwrap();
        cfg.snapshot_dir = dir_str.clone();
        save_config(&self.config_path, &cfg)
            .map_err(|e| format!("config.json kaydedilemedi: {e}"))?;
        Ok(dir_str)
    }

    pub fn set_bambu_conf_path(&self, path: PathBuf) -> Result<Vec<DetectedPrinterView>, String> {
        let found = crate::config::detect_bambu_printers_in_file(&path);
        if found.is_empty() {
            return Err("Secilen dosyada Bambu Studio erisim kodu bulunamadi.".to_string());
        }
        let path_str = path.to_string_lossy().into_owned();
        {
            let mut cfg = self.cfg.lock().unwrap();
            cfg.bambu_conf_path = path_str;
            save_config(&self.config_path, &cfg)
                .map_err(|e| format!("config.json kaydedilemedi: {e}"))?;
        }
        Ok(enrich_with_lan_discovery(&found))
    }

    pub fn detect_printers_masked(&self) -> Vec<DetectedPrinterView> {
        let custom = {
            let cfg = self.cfg.lock().unwrap();
            if cfg.bambu_conf_path.trim().is_empty() {
                None
            } else {
                Some(cfg.bambu_conf_path.clone())
            }
        };
        let found = detect_bambu_printers(custom.as_deref());
        enrich_with_lan_discovery(&found)
    }

    pub fn reset_config(&self) -> Result<(), String> {
        self.stop();
        {
            let mut cfg = self.cfg.lock().unwrap();
            cfg.ip.clear();
            cfg.serial.clear();
            cfg.access_code.clear();
            cfg.port = CAMERA_PORT;
            save_config(&self.config_path, &cfg)
                .map_err(|e| format!("config.json sifirlanamadi: {e}"))?;
        }
        self.store
            .reset_for_reconfig(false, "Kurulum gerekli: Yazici IP, Erisim kodu".to_string());
        Ok(())
    }

    pub fn save_snapshot_now(&self) -> Result<(String, String), String> {
        let frame = self
            .store
            .snapshot_frame(Duration::from_secs(3))
            .ok_or_else(|| "Henuz kamera karesi alinmadi.".to_string())?;

        let dir = {
            let cfg = self.cfg.lock().unwrap();
            PathBuf::from(&cfg.snapshot_dir)
        };
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Kayit klasoru olusturulamadi ({}): {e}", dir.display()))?;

        let filename = format!("bambucam_{}.jpg", Local::now().format("%Y-%m-%d_%H-%M-%S"));
        let full_path = dir.join(&filename);
        fs::write(&full_path, frame.as_slice())
            .map_err(|e| format!("Kare kaydedilemedi: {e}"))?;

        Ok((filename, full_path.to_string_lossy().into_owned()))
    }

    pub fn public_config(&self) -> PublicConfig {
        let cfg = self.cfg.lock().unwrap();
        let (code, source) = resolve_access_code(&cfg);
        let printers = cfg
            .printers
            .iter()
            .map(|p| PublicPrinter {
                id: p.id.clone(),
                name: p.name.clone(),
                ip: p.ip.clone(),
                port: p.port,
                active: p.id == cfg.active_printer_id,
            })
            .collect();
        PublicConfig {
            version: env!("CARGO_PKG_VERSION"),
            system_lang: crate::config::detect_system_language(),
            local_subnet_prefix: crate::discovery::detect_local_subnet_prefix(),
            ip: cfg.ip.clone(),
            port: cfg.port,
            snapshot_dir: cfg.snapshot_dir.clone(),
            language: cfg.language.clone(),
            theme: cfg.theme.clone(),
            color_mode: cfg.color_mode.clone(),
            rotated: cfg.rotated,
            auto_pause_bg: cfg.auto_pause_bg,
            auto_resume_fg: cfg.auto_resume_fg,
            start_minimized: cfg.start_minimized,
            autostart_enabled: autostart::is_enabled(),
            notify_connection: cfg.notify_connection,
            timelapse_enabled: cfg.timelapse_enabled,
            timelapse_mode: cfg.timelapse_mode.clone(),
            timelapse_interval_sec: cfg.timelapse_interval_sec,
            timelapse_folder_layout: cfg.timelapse_folder_layout.clone(),
            timelapse: self.timelapse.status(),
            check_updates: cfg.check_updates,
            tray_hover_preview: cfg.tray_hover_preview,
            tray_hover_width: cfg.tray_hover_width,
            tray_hover_height: cfg.tray_hover_height,
            lock_aspect_ratio: cfg.lock_aspect_ratio,
            enable_telemetry_osd: cfg.enable_telemetry_osd,
            enable_printer_controls: cfg.enable_printer_controls,
            enable_sd_card: cfg.enable_sd_card,
            printers,
            active_printer_id: cfg.active_printer_id.clone(),
            has_access_code: code.is_some(),
            code_source: source.to_string(),
            using_bambu_auto: source == "BambuStudio.conf",
            auto_setup_notice: self.auto_setup_notice.lock().unwrap().take().unwrap_or_default(),
        }
    }

    pub fn telemetry(&self) -> crate::mqtt::TelemetryState {
        self.mqtt.snapshot()
    }

    pub fn toggle_chamber_light(&self) -> Result<bool, String> {
        let currently_on = self.mqtt.snapshot().chamber_light_on;
        let action = if currently_on { "light_off" } else { "light_on" };
        self.send_printer_command(action, None)?;
        Ok(!currently_on)
    }

    pub fn send_printer_command(&self, action: &str, value: Option<i64>) -> Result<(), String> {
        let is_light = matches!(action, "light_on" | "light_off");
        let allowed = {
            let cfg = self.cfg.lock().unwrap();
            if is_light {
                cfg.enable_telemetry_osd || cfg.enable_printer_controls
            } else {
                cfg.enable_printer_controls
            }
        };
        if !allowed {
            return Err("Yazici kontrolleri Ayarlar'dan kapali.".to_string());
        }
        self.mqtt.send_command(action, value)
    }

    pub fn sd_list(&self, dir: &str) -> Result<Vec<crate::ftps::SdEntry>, String> {
        let (ip, code, allowed) = {
            let cfg = self.cfg.lock().unwrap();
            let (c, _) = resolve_access_code(&cfg);
            (cfg.ip.trim().to_string(), c, cfg.enable_sd_card)
        };
        if !allowed {
            return Err("SD kart ozelligi Ayarlar'dan kapali.".to_string());
        }
        let access_code = code.ok_or_else(|| "Erisim kodu bulunamadi.".to_string())?;
        if ip.is_empty() {
            return Err("Yazici IP ayarlanmadi.".to_string());
        }
        let _guard = self.ftps_lock.lock().unwrap();
        crate::ftps::list_dir(&ip, &access_code, dir)
    }

    pub fn download_progress(&self) -> DownloadProgress {
        self.download_progress.lock().unwrap().clone()
    }

    pub fn sd_start_download(
        self: &Arc<Self>,
        remote_path: &str,
        expected_size: u64,
        open_after: bool,
    ) -> Result<(String, String, bool), String> {
        let (ip, code, snap_dir, allowed) = {
            let cfg = self.cfg.lock().unwrap();
            let (c, _) = resolve_access_code(&cfg);
            (
                cfg.ip.trim().to_string(),
                c,
                PathBuf::from(&cfg.snapshot_dir),
                cfg.enable_sd_card,
            )
        };
        if !allowed {
            return Err("SD kart ozelligi Ayarlar'dan kapali.".to_string());
        }
        let access_code = code.ok_or_else(|| "Erisim kodu bulunamadi.".to_string())?;
        if ip.is_empty() {
            return Err("Yazici IP ayarlanmadi.".to_string());
        }

        let file_name = remote_path
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Gecersiz dosya adi.".to_string())?
            .to_string();
        let dest_dir = snap_dir.join("sd_downloads");
        let dest_path = dest_dir.join(&file_name);

        // Ayni dosya yerelde zaten eksiksiz mevcutsa tekrar indirme!
        if let Ok(meta) = fs::metadata(&dest_path) {
            let len = meta.len();
            if len > 0 && (expected_size == 0 || len == expected_size) {
                if open_after {
                    open_path_in_os(&dest_path);
                }
                return Ok((file_name, dest_path.to_string_lossy().into_owned(), true));
            }
        }

        {
            let mut p = self.download_progress.lock().unwrap();
            if p.active {
                return Err(format!("Baska bir indirme suruyor: {}", p.filename));
            }
            p.active = true;
            p.done = false;
            p.cached = false;
            p.open_after = open_after;
            p.filename = file_name.clone();
            p.saved_path.clear();
            p.downloaded = 0;
            p.total = expected_size;
            p.error.clear();
        }

        let mgr = Arc::clone(self);
        let remote = remote_path.to_string();
        let fname = file_name.clone();
        thread::spawn(move || {
            let prog = mgr.download_progress.clone();
            let res = {
                let _guard = mgr.ftps_lock.lock().unwrap();
                crate::ftps::download_file_with_progress(
                    &ip,
                    &access_code,
                    &remote,
                    &snap_dir,
                    move |bytes| {
                        if let Ok(mut p) = prog.lock() {
                            p.downloaded = bytes;
                        }
                    },
                )
            };
            match res {
                Ok((_, full)) => {
                    if open_after {
                        open_path_in_os(std::path::Path::new(&full));
                    }
                    let mut p = mgr.download_progress.lock().unwrap();
                    p.active = false;
                    p.done = true;
                    p.saved_path = full;
                    if p.total > 0 {
                        p.downloaded = p.total;
                    }
                }
                Err(err) => {
                    let mut p = mgr.download_progress.lock().unwrap();
                    p.active = false;
                    p.done = true;
                    p.error = err;
                }
            }
        });

        Ok((fname, dest_path.to_string_lossy().into_owned(), false))
    }

    pub fn sd_thumb(&self, remote_path: &str) -> Result<Vec<u8>, String> {
        if let Some(cached) = self.thumb_cache.lock().unwrap().get(remote_path).cloned() {
            return Ok(cached);
        }
        // Aktif indirme varken thumbnail istekleri tarayici baglanti havuzunu tikamasin
        if self.download_progress.lock().unwrap().active {
            return Err("Indirme suruyor".to_string());
        }
        let (ip, code, allowed) = {
            let cfg = self.cfg.lock().unwrap();
            let (c, _) = resolve_access_code(&cfg);
            (cfg.ip.trim().to_string(), c, cfg.enable_sd_card)
        };
        if !allowed {
            return Err("SD kart ozelligi kapali.".to_string());
        }
        let access_code = code.ok_or_else(|| "Erisim kodu bulunamadi.".to_string())?;
        if ip.is_empty() {
            return Err("Yazici IP ayarlanmadi.".to_string());
        }
        // ESP32 FTPS tek eszamanli baglanti kabul eder; siraya koyup onbellegi tekrar kontrol et
        let _guard = self.ftps_lock.lock().unwrap();
        if let Some(cached) = self.thumb_cache.lock().unwrap().get(remote_path).cloned() {
            return Ok(cached);
        }
        let bytes = crate::ftps::fetch_bytes(&ip, &access_code, remote_path, 1_500_000)?;
        if !bytes.is_empty() {
            let mut cache = self.thumb_cache.lock().unwrap();
            if cache.len() > 96 {
                cache.clear();
            }
            cache.insert(remote_path.to_string(), bytes.clone());
        }
        Ok(bytes)
    }

    pub fn sd_downloads_dir(&self) -> PathBuf {
        let cfg = self.cfg.lock().unwrap();
        let dir = PathBuf::from(&cfg.snapshot_dir).join("sd_downloads");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn open_sd_downloads_folder(&self) {
        let dir = self.sd_downloads_dir();
        open_path_in_os(&dir);
    }

    pub fn sd_delete(&self, remote_path: &str) -> Result<(), String> {
        let (ip, code, allowed) = {
            let cfg = self.cfg.lock().unwrap();
            let (c, _) = resolve_access_code(&cfg);
            (cfg.ip.trim().to_string(), c, cfg.enable_sd_card)
        };
        if !allowed {
            return Err("SD kart ozelligi Ayarlar'dan kapali.".to_string());
        }
        let access_code = code.ok_or_else(|| "Erisim kodu bulunamadi.".to_string())?;
        if ip.is_empty() {
            return Err("Yazici IP ayarlanmadi.".to_string());
        }
        let _guard = self.ftps_lock.lock().unwrap();
        crate::ftps::delete_file(&ip, &access_code, remote_path)
    }

    pub fn stop(&self) {
        if let Some(flag) = self.worker_stop.lock().unwrap().take() {
            flag.store(true, Ordering::SeqCst);
        }
        self.store.set_connected(false, None);
    }

    pub fn shutdown_all(&self) {
        self.timelapse.stop();
        self.mqtt.stop();
        self.stop();
    }
}

fn camera_loop(
    ip: String,
    port: u16,
    access_code: String,
    store: Arc<FrameStore>,
    stop: Arc<AtomicBool>,
    notify_enabled: bool,
    printer_label: String,
) {
    let mut backoff_ms = 1000u64;
    let mut ever_connected = false;
    let mut was_connected = false;

    while !stop.load(Ordering::SeqCst) {
        match open_camera_stream(&ip, port, &access_code, Duration::from_secs(8)) {
            Ok(mut stream) => {
                backoff_ms = 1000;
                while !stop.load(Ordering::SeqCst) {
                    match read_frame(&mut stream) {
                        Ok(frame) => {
                            store.publish(frame);
                            if !was_connected {
                                was_connected = true;
                                if notify_enabled && ever_connected {
                                    notify::send_notification(
                                        "BambuCam HaYTooL",
                                        &format!("{printer_label} kamerasına yeniden bağlanıldı."),
                                    );
                                }
                                ever_connected = true;
                            }
                        }
                        Err(err) => {
                            if stop.load(Ordering::SeqCst) {
                                break;
                            }
                            if was_connected {
                                was_connected = false;
                                if notify_enabled {
                                    notify::send_notification(
                                        "BambuCam HaYTooL",
                                        &format!("{printer_label} kamera bağlantısı koptu."),
                                    );
                                }
                            }
                            store.set_connected(false, Some(err));
                            break;
                        }
                    }
                }
            }
            Err(err) => {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                if was_connected {
                    was_connected = false;
                    if notify_enabled {
                        notify::send_notification(
                            "BambuCam HaYTooL",
                            &format!("{printer_label} kamerasına ulaşılamıyor."),
                        );
                    }
                }
                store.set_connected(false, Some(err));
            }
        }

        if stop.load(Ordering::SeqCst) {
            break;
        }
        let mut waited = 0u64;
        while waited < backoff_ms && !stop.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(100));
            waited += 100;
        }
        backoff_ms = (backoff_ms * 2).min(10_000);
    }
    store.set_connected(false, None);
}

fn enrich_with_lan_discovery(found: &[crate::config::DetectedPrinter]) -> Vec<DetectedPrinterView> {
    if found.is_empty() {
        return Vec::new();
    }
    let lan = crate::discovery::discover_lan_printers(Duration::from_millis(1600));
    found
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let matched = lan
                .iter()
                .find(|l| !l.serial.is_empty() && l.serial.eq_ignore_ascii_case(&p.serial))
                .or_else(|| if lan.len() == 1 { lan.first() } else { lan.get(i) });
            let ip = matched.map(|m| m.ip.clone()).unwrap_or_default();
            let name = matched.map(|m| m.name.clone()).unwrap_or_default();
            let label = if !ip.is_empty() && !name.is_empty() {
                format!("{name} ({}) — {ip}", p.masked_serial())
            } else if !ip.is_empty() {
                format!("Yazıcı #{} ({}) — {ip}", i + 1, p.masked_serial())
            } else {
                format!("Yazıcı #{} ({})", i + 1, p.masked_serial())
            };
            DetectedPrinterView {
                index: i,
                label,
                ip,
                name,
            }
        })
        .collect()
}

fn open_path_in_os(path: &std::path::Path) {
    let target = path.to_string_lossy().into_owned();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let _ = std::process::Command::new("explorer")
            .arg(&target)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(&target).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(&target).spawn();
    }
}
