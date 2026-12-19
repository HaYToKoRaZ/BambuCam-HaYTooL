#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod camera;
mod config;
mod desktop;
mod discovery;
mod ftps;
mod mqtt;
mod notify;
mod protocol;
mod server;
mod single_instance;
mod timelapse;
mod tray;
mod updater;
mod vault;

use std::env;

use crate::camera::{CameraManager, FrameStore};
use crate::config::{config_file_path, load_config};
use crate::desktop::run_desktop;
use crate::server::start_server;
use crate::single_instance::Acquired;

fn main() {
    let cli_minimized = env::args().any(|a| a == "--minimized" || a == "--tray");

    // Tek kopya korumasi: zaten aciksa mevcut pencereyi one getir ve cik.
    // `--minimized` (ornegin otomatik baslatma) ile acilan kopya mevcut pencereyi rahatsiz etmez.
    let instance_guard = match single_instance::acquire(!cli_minimized) {
        Acquired::Secondary => return,
        Acquired::Primary(listener) => listener,
    };

    let config_path = config_file_path();
    let cfg = load_config(&config_path);
    let bind = cfg.bind.clone();
    let http_port = cfg.http_port;
    let fps = cfg.fps;
    let want_minimized = cli_minimized || cfg.start_minimized;

    let store = FrameStore::new();
    let check_updates_on_start = cfg.check_updates;
    let manager = CameraManager::new(config_path, cfg, store.clone());
    let mut configured_ok = manager.start_or_restart().is_ok();
    if !configured_ok && manager.auto_setup_first_run() {
        configured_ok = manager.start_or_restart().is_ok();
    }

    // Acilista yeni surum varsa saatin yaninda sessiz & tiklaninca GitHub acan ufak bildirim goster
    if check_updates_on_start {
        let lang = manager.effective_language();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            if let Ok(info) = updater::check_latest_release() {
                if info.has_update {
                    let (title, body) = if lang.eq_ignore_ascii_case("tr") {
                        (
                            format!("BambuCam HaYTooL — Yeni Sürüm v{}", info.latest_version),
                            "Yeni sürüm yayınlandı! İndirmek için tıklayın.".to_string(),
                        )
                    } else {
                        (
                            format!("BambuCam HaYTooL — New Version v{}", info.latest_version),
                            "A new release is available! Click to open GitHub.".to_string(),
                        )
                    };
                    notify::send_link_notification(&title, &body, &info.release_url);
                }
            }
        });
    }
    // Ilk kurulumda (yazici ayarli degilse) pencere gorunur acilsin; ayarliysa tepside gizli baslat
    let start_minimized = want_minimized && configured_ok;

    let server = match start_server(&bind, http_port, store, manager.clone(), fps) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("Hata: {err}");
            return;
        }
    };

    let url_host = if bind == "0.0.0.0" || bind == "::" {
        "127.0.0.1"
    } else {
        bind.as_str()
    };
    let url = format!("http://{url_host}:{}/", server.port);

    if let Err(err) = run_desktop(&url, manager, server, start_minimized, instance_guard) {
        eprintln!("Masaustu penceresi hatasi: {err}");
    }
}
