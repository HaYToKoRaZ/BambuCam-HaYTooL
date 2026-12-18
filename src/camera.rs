use chrono::Local;
use serde::Serialize;
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::{
    detect_bambu_printers, resolve_access_code, save_config, validate_host, validate_port,
    AppConfig,
};
use crate::protocol::{open_camera_stream, read_frame, CAMERA_PORT};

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

#[derive(Debug, Serialize)]
pub struct PublicConfig {
    pub version: &'static str,
    pub ip: String,
    pub port: u16,
    pub snapshot_dir: String,
    pub language: String,
    pub theme: String,
    pub rotated: bool,
    pub auto_pause_bg: bool,
    pub auto_resume_fg: bool,
    pub start_minimized: bool,
    pub has_access_code: bool,
    pub code_source: String,
    pub using_bambu_auto: bool,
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
    pub rotated: Option<bool>,
    pub auto_pause_bg: Option<bool>,
    pub auto_resume_fg: Option<bool>,
    pub start_minimized: Option<bool>,
}

pub struct CameraManager {
    config_path: PathBuf,
    cfg: Mutex<AppConfig>,
    store: Arc<FrameStore>,
    worker_stop: Mutex<Option<Arc<AtomicBool>>>,
}

impl CameraManager {
    pub fn new(config_path: PathBuf, cfg: AppConfig, store: Arc<FrameStore>) -> Arc<Self> {
        Arc::new(Self {
            config_path,
            cfg: Mutex::new(cfg),
            store,
            worker_stop: Mutex::new(None),
        })
    }

    pub fn start_or_restart(&self) -> Result<&'static str, String> {
        self.stop();

        let (ip, port, access_code, source) = {
            let cfg = self.cfg.lock().unwrap();
            let (code, src) = resolve_access_code(&cfg);
            (cfg.ip.trim().to_string(), cfg.port, code, src)
        };

        if ip.is_empty() || access_code.is_none() {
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

        let stop_flag = Arc::new(AtomicBool::new(false));
        *self.worker_stop.lock().unwrap() = Some(stop_flag.clone());

        let store = self.store.clone();
        thread::Builder::new()
            .name("bambu-camera".to_string())
            .spawn(move || camera_loop(ip, port, code, store, stop_flag))
            .map_err(|e| format!("Kamera is parcacigi baslatilamadi: {e}"))?;

        Ok(source)
    }

    pub fn update_config(&self, upd: ConfigUpdate) -> Result<&'static str, String> {
        let needs_reconnect = upd.ip.is_some()
            || upd.port.is_some()
            || upd.detected_index.is_some()
            || upd.serial.is_some()
            || upd.access_code.is_some();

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
                // Guvenlik: erisim kodunu config.json'a yazmak yerine yalnizca serial eslestir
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

            save_config(&self.config_path, &cfg)
                .map_err(|e| format!("config.json kaydedilemedi: {e}"))?;
            if !needs_reconnect {
                let (_, src) = resolve_access_code(&cfg);
                return Ok(src);
            }
        }

        self.start_or_restart()
    }

    pub fn set_snapshot_dir(&self, dir: PathBuf) -> Result<String, String> {
        let dir_str = dir.to_string_lossy().into_owned();
        let mut cfg = self.cfg.lock().unwrap();
        cfg.snapshot_dir = dir_str.clone();
        save_config(&self.config_path, &cfg)
            .map_err(|e| format!("config.json kaydedilemedi: {e}"))?;
        Ok(dir_str)
    }

    pub fn set_bambu_conf_path(&self, path: PathBuf) -> Result<Vec<(usize, String)>, String> {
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
        let masked = found
            .iter()
            .enumerate()
            .map(|(i, p)| (i, format!("Yazici #{} ({})", i + 1, p.masked_serial())))
            .collect();
        Ok(masked)
    }

    pub fn detect_printers_masked(&self) -> Vec<(usize, String)> {
        let custom = {
            let cfg = self.cfg.lock().unwrap();
            if cfg.bambu_conf_path.trim().is_empty() {
                None
            } else {
                Some(cfg.bambu_conf_path.clone())
            }
        };
        detect_bambu_printers(custom.as_deref())
            .iter()
            .enumerate()
            .map(|(i, p)| (i, format!("Yazici #{} ({})", i + 1, p.masked_serial())))
            .collect()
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
        PublicConfig {
            version: env!("CARGO_PKG_VERSION"),
            ip: cfg.ip.clone(),
            port: cfg.port,
            snapshot_dir: cfg.snapshot_dir.clone(),
            language: cfg.language.clone(),
            theme: cfg.theme.clone(),
            rotated: cfg.rotated,
            auto_pause_bg: cfg.auto_pause_bg,
            auto_resume_fg: cfg.auto_resume_fg,
            start_minimized: cfg.start_minimized,
            has_access_code: code.is_some(),
            code_source: source.to_string(),
            using_bambu_auto: source == "BambuStudio.conf",
        }
    }

    pub fn stop(&self) {
        if let Some(flag) = self.worker_stop.lock().unwrap().take() {
            flag.store(true, Ordering::SeqCst);
        }
        self.store.set_connected(false, None);
    }
}

fn camera_loop(
    ip: String,
    port: u16,
    access_code: String,
    store: Arc<FrameStore>,
    stop: Arc<AtomicBool>,
) {
    let mut backoff_ms = 1000u64;
    while !stop.load(Ordering::SeqCst) {
        match open_camera_stream(&ip, port, &access_code, Duration::from_secs(8)) {
            Ok(mut stream) => {
                backoff_ms = 1000;
                while !stop.load(Ordering::SeqCst) {
                    match read_frame(&mut stream) {
                        Ok(frame) => store.publish(frame),
                        Err(err) => {
                            if stop.load(Ordering::SeqCst) {
                                break;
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
