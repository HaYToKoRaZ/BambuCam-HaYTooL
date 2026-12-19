//! Zaman atlamali (Timelapse) ve tam (Full) otomatik kare kaydedici.
//! - Modlar:
//!   - "interval": belirlenen saniye araligiyla 1 kare kaydeder
//!   - "full": yazicidan gelen her yeni kareyi eksiksiz kaydeder
//! - Klasor duzeni:
//!   - "hourly": <snapshot_dir>/timelapse/YYYY-MM-DD/HH/
//!   - "daily":  <snapshot_dir>/timelapse/YYYY-MM-DD/
//!   - "flat":   <snapshot_dir>/timelapse/

use chrono::Local;
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::camera::FrameStore;

#[derive(Debug, Clone, Serialize)]
pub struct TimelapseStatus {
    pub enabled: bool,
    pub mode: String,
    pub interval_sec: u64,
    pub folder_layout: String,
    pub saved_count: u64,
    pub last_file: String,
}

struct TimelapseConfig {
    enabled: bool,
    mode: String,
    interval_sec: u64,
    folder_layout: String,
    base_dir: PathBuf,
}

pub struct TimelapseManager {
    cfg: Mutex<TimelapseConfig>,
    saved_count: AtomicU64,
    last_file: Mutex<String>,
    stop: AtomicBool,
}

impl TimelapseManager {
    pub fn start(
        store: Arc<FrameStore>,
        enabled: bool,
        mode: String,
        interval_sec: u64,
        folder_layout: String,
        base_dir: PathBuf,
    ) -> Arc<Self> {
        let mgr = Arc::new(Self {
            cfg: Mutex::new(TimelapseConfig {
                enabled,
                mode,
                interval_sec: interval_sec.clamp(5, 3600),
                folder_layout,
                base_dir,
            }),
            saved_count: AtomicU64::new(0),
            last_file: Mutex::new(String::new()),
            stop: AtomicBool::new(false),
        });

        let worker_mgr = mgr.clone();
        let _ = thread::Builder::new()
            .name("bambu-timelapse".to_string())
            .spawn(move || timelapse_loop(worker_mgr, store));

        mgr
    }

    pub fn configure(
        &self,
        enabled: bool,
        mode: String,
        interval_sec: u64,
        folder_layout: String,
        base_dir: PathBuf,
    ) {
        let mut g = self.cfg.lock().unwrap();
        let was_enabled = g.enabled;
        g.enabled = enabled;
        g.mode = if mode == "full" {
            "full".to_string()
        } else {
            "interval".to_string()
        };
        g.interval_sec = interval_sec.clamp(5, 3600);
        g.folder_layout = match folder_layout.as_str() {
            "daily" | "flat" => folder_layout,
            _ => "hourly".to_string(),
        };
        g.base_dir = base_dir;
        if enabled && !was_enabled {
            self.saved_count.store(0, Ordering::SeqCst);
            self.last_file.lock().unwrap().clear();
        }
    }

    pub fn status(&self) -> TimelapseStatus {
        let g = self.cfg.lock().unwrap();
        TimelapseStatus {
            enabled: g.enabled,
            mode: g.mode.clone(),
            interval_sec: g.interval_sec,
            folder_layout: g.folder_layout.clone(),
            saved_count: self.saved_count.load(Ordering::SeqCst),
            last_file: self.last_file.lock().unwrap().clone(),
        }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn target_dir(base_dir: &PathBuf, layout: &str) -> PathBuf {
    let now = Local::now();
    let root = base_dir.join("timelapse");
    match layout {
        "flat" => root,
        "daily" => root.join(now.format("%Y-%m-%d").to_string()),
        _ => root
            .join(now.format("%Y-%m-%d").to_string())
            .join(now.format("%H").to_string()),
    }
}

fn timelapse_loop(mgr: Arc<TimelapseManager>, store: Arc<FrameStore>) {
    let mut last_saved_seq = 0u64;
    let mut elapsed_ms = 0u64;

    while !mgr.stop.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(250));
        let (enabled, mode, interval_ms, layout, base_dir) = {
            let g = mgr.cfg.lock().unwrap();
            (
                g.enabled,
                g.mode.clone(),
                g.interval_sec * 1000,
                g.folder_layout.clone(),
                g.base_dir.clone(),
            )
        };

        if !enabled {
            elapsed_ms = 0;
            continue;
        }

        if mode != "full" {
            elapsed_ms += 250;
            if elapsed_ms < interval_ms {
                continue;
            }
            elapsed_ms = 0;
        }

        let st = store.status();
        if !st.connected || st.seq == 0 || st.seq == last_saved_seq {
            continue;
        }
        let Some(frame) = store.snapshot_frame(Duration::from_millis(400)) else {
            continue;
        };

        let dir = target_dir(&base_dir, &layout);
        if fs::create_dir_all(&dir).is_err() {
            continue;
        }

        let next_idx = mgr.saved_count.load(Ordering::SeqCst) + 1;
        let filename = format!(
            "tl_{}_{:05}.jpg",
            Local::now().format("%H-%M-%S"),
            next_idx
        );
        let target = dir.join(&filename);
        if fs::write(&target, frame.as_slice()).is_ok() {
            last_saved_seq = st.seq;
            mgr.saved_count.store(next_idx, Ordering::SeqCst);
            *mgr.last_file.lock().unwrap() = filename;
        }
    }
}
