#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod camera;
mod config;
mod desktop;
mod protocol;
mod server;
mod tray;

use crate::camera::{CameraManager, FrameStore};
use crate::config::{app_dir, load_config};
use crate::desktop::run_desktop;
use crate::server::start_server;

fn main() {
    let config_path = app_dir().join("config.json");
    let cfg = load_config(&config_path);
    let bind = cfg.bind.clone();
    let http_port = cfg.http_port;
    let fps = cfg.fps;

    let store = FrameStore::new();
    let manager = CameraManager::new(config_path, cfg, store.clone());
    let _ = manager.start_or_restart();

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

    if let Err(err) = run_desktop(&url, manager, server) {
        eprintln!("Masaustu penceresi hatasi: {err}");
    }
}
