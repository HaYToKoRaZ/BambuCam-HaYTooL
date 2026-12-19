use serde::Deserialize;
use std::process::Command;
use std::sync::Arc;
use std::thread;
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
#[cfg(windows)]
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::{Fullscreen, Icon as WindowIcon, WindowBuilder};
use wry::{WebContext, WebViewBuilder};

use crate::camera::{CameraManager, DetectedPrinterView};
use crate::config::webview_data_dir;
use crate::server::ServerHandle;
use crate::tray::{create_tray_icon, install_tray_handlers, load_icon_rgba, TrayAction};

#[derive(Debug)]
enum UserEvent {
    ToggleWindow,
    ShowWindow,
    OpenInBrowser,
    OpenGithub,
    OpenFeedback,
    OpenSettings,
    ToggleLight,
    OpenSdManager,
    OpenSdFolder,
    MinimizeWindow,
    ToggleMaximize,
    CloseToTray,
    ToggleFullscreen,
    ExitFullscreen,
    ToggleAlwaysOnTop,
    TogglePip,
    DragWindow,
    PickSnapshotFolder,
    FolderPicked(String),
    PickBambuConf,
    BambuConfPicked(Vec<DetectedPrinterView>),
    SaveSnapshot,
    TrayHoverEnter(i32, i32),
    TrayHoverLeave,
    UpdateTrayLang(String),
    Toast(String, bool),
    Quit,
}

#[derive(Debug, Deserialize)]
struct IpcMessage {
    cmd: String,
    lang: Option<String>,
}

pub fn run_desktop(
    url: &str,
    manager: Arc<CameraManager>,
    server: ServerHandle,
    start_minimized: bool,
    instance_guard: Option<std::net::TcpListener>,
) -> Result<(), String> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let (saved_w, saved_h, saved_x, saved_y) = manager.window_geometry();
    let mut wb = WindowBuilder::new()
        .with_title("BambuCam HaYTooL")
        .with_decorations(false)
        .with_resizable(true)
        .with_visible(!start_minimized)
        .with_inner_size(LogicalSize::new(saved_w as f64, saved_h as f64))
        .with_min_inner_size(LogicalSize::new(360.0, 202.0));

    if let (Some(x), Some(y)) = (saved_x, saved_y) {
        wb = wb.with_position(PhysicalPosition::new(x, y));
    }

    if let Ok((rgba, w, h)) = load_icon_rgba() {
        if let Ok(win_icon) = WindowIcon::from_rgba(rgba, w, h) {
            wb = wb.with_window_icon(Some(win_icon));
        }
    }

    let window = wb
        .build(&event_loop)
        .map_err(|e| format!("Pencere olusturulamadi: {e}"))?;

    let data_dir = webview_data_dir();
    let _ = std::fs::create_dir_all(&data_dir);
    let mut web_context = WebContext::new(Some(data_dir));

    if let Some(listener) = instance_guard {
        let show_proxy = proxy.clone();
        crate::single_instance::listen(listener, move || {
            let _ = show_proxy.send_event(UserEvent::ShowWindow);
        });
    }

    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_url(url)
        .with_background_color((0, 0, 0, 255))
        .with_ipc_handler(move |req| {
            if let Ok(msg) = serde_json::from_str::<IpcMessage>(req.body()) {
                let ev = match msg.cmd.as_str() {
                    "minimize_window" => Some(UserEvent::MinimizeWindow),
                    "toggle_maximize" => Some(UserEvent::ToggleMaximize),
                    "close_to_tray" => Some(UserEvent::CloseToTray),
                    "toggle_fullscreen" => Some(UserEvent::ToggleFullscreen),
                    "exit_fullscreen" => Some(UserEvent::ExitFullscreen),
                    "toggle_always_on_top" => Some(UserEvent::ToggleAlwaysOnTop),
                    "toggle_pip" => Some(UserEvent::TogglePip),
                    "drag_window" => Some(UserEvent::DragWindow),
                    "pick_folder" => Some(UserEvent::PickSnapshotFolder),
                    "pick_bambu_conf" => Some(UserEvent::PickBambuConf),
                    "save_snapshot" => Some(UserEvent::SaveSnapshot),
                    "open_github" => Some(UserEvent::OpenGithub),
                    "open_feedback" => Some(UserEvent::OpenFeedback),
                    "set_lang" => msg.lang.map(UserEvent::UpdateTrayLang),
                    "quit_app" => Some(UserEvent::Quit),
                    _ => None,
                };
                if let Some(e) = ev {
                    let _ = ipc_proxy.send_event(e);
                }
            }
        })
        .build(&window)
        .map_err(|e| format!("WebView2 baslatilamadi: {e}"))?;

    // Tepsi uzerine fare gelince gorunen ufak onizleme penceresi (gorev cubugunda gorunmez)
    let mut prev_wb = WindowBuilder::new()
        .with_title("BambuCam Preview")
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top(true)
        .with_visible(false)
        .with_inner_size(LogicalSize::new(320.0, 190.0));
    #[cfg(windows)]
    {
        prev_wb = prev_wb.with_skip_taskbar(true);
    }
    let preview_window = prev_wb.build(&event_loop).ok();
    let preview_webview = preview_window.as_ref().and_then(|pw| {
        WebViewBuilder::with_web_context(&mut web_context)
            .with_url("about:blank")
            .with_background_color((0, 0, 0, 255))
            .build(pw)
            .ok()
    });
    let preview_url = format!("{url}preview");
    let mut preview_visible = false;

    let init_lang = manager.effective_language();
    let tray_state = match create_tray_icon(&init_lang) {
        Ok((tray, ids, items)) => {
            let tray_proxy = proxy.clone();
            install_tray_handlers(ids, move |action| {
                let ev = match action {
                    TrayAction::ToggleWindow => UserEvent::ToggleWindow,
                    TrayAction::OpenInBrowser => UserEvent::OpenInBrowser,
                    TrayAction::OpenSettings => UserEvent::OpenSettings,
                    TrayAction::ToggleLight => UserEvent::ToggleLight,
                    TrayAction::OpenSdManager => UserEvent::OpenSdManager,
                    TrayAction::OpenSdFolder => UserEvent::OpenSdFolder,
                    TrayAction::TogglePip => UserEvent::TogglePip,
                    TrayAction::ToggleAlwaysOnTop => UserEvent::ToggleAlwaysOnTop,
                    TrayAction::SaveSnapshot => UserEvent::SaveSnapshot,
                    TrayAction::HoverEnter(x, y) => UserEvent::TrayHoverEnter(x, y),
                    TrayAction::HoverLeave => UserEvent::TrayHoverLeave,
                    TrayAction::Quit => UserEvent::Quit,
                };
                let _ = tray_proxy.send_event(ev);
            });
            Some((tray, items))
        }
        Err(_) => None,
    };

    let has_tray = tray_state.is_some();
    let mut is_visible = !start_minimized;
    if start_minimized && !has_tray {
        // Tepsi baslatilamadiysa kullanici pencereyi gorebilsin
        window.set_visible(true);
        is_visible = true;
    }
    let mut is_fullscreen = false;
    let mut is_always_on_top = false;
    let mut is_pip = false;
    let mut pre_pip_size: Option<PhysicalSize<u32>> = None;
    let mut pre_pip_pos: Option<PhysicalPosition<i32>> = None;
    let mut pre_pip_aot = false;
    let mut last_size: PhysicalSize<u32> = window.inner_size();
    let mut ignore_next_resize = false;

    let persist_window_state = |win: &tao::window::Window, mg: &CameraManager, pip: bool, fs: bool| {
        if pip || fs || win.is_maximized() || win.is_minimized() {
            return;
        }
        let scale = win.scale_factor();
        let sz = win.inner_size();
        let lw = (sz.width as f64 / scale).round() as u32;
        let lh = (sz.height as f64 / scale).round() as u32;
        let (px, py) = match win.outer_position() {
            Ok(pos) => (Some(pos.x), Some(pos.y)),
            Err(_) => (None, None),
        };
        if lw >= 360 && lh >= 202 {
            mg.save_window_geometry(lw, lh, px, py);
        }
    };

    let app_url = url.to_string();
    let sync_js = |wv: &wry::WebView, fs: bool, aot: bool, pip: bool| {
        let js = format!(
            "window.__bambuState && window.__bambuState({{fullscreen:{fs},alwaysOnTop:{aot},pip:{pip}}});"
        );
        let _ = wv.evaluate_script(&js);
    };

    let notify_focus = |wv: &wry::WebView, active: bool| {
        let js = format!("window.__bambuFocus && window.__bambuFocus({active});");
        let _ = wv.evaluate_script(&js);
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let _keep_tray = &tray_state;

        match event {
            Event::WindowEvent {
                event: WindowEvent::Resized(new_size),
                ..
            } => {
                if ignore_next_resize {
                    ignore_next_resize = false;
                    last_size = new_size;
                } else if manager.aspect_ratio_locked()
                    && !is_fullscreen
                    && !is_pip
                    && !window.is_maximized()
                    && !window.is_minimized()
                    && new_size.width > 0
                    && new_size.height > 0
                {
                    let dw = (new_size.width as i64 - last_size.width as i64).abs();
                    let dh = (new_size.height as i64 - last_size.height as i64).abs();
                    let (target_w, target_h) = if dw >= dh {
                        (new_size.width, ((new_size.width as f64) * 9.0 / 16.0).round() as u32)
                    } else {
                        (((new_size.height as f64) * 16.0 / 9.0).round() as u32, new_size.height)
                    };
                    if (target_w as i64 - new_size.width as i64).abs() > 2
                        || (target_h as i64 - new_size.height as i64).abs() > 2
                    {
                        ignore_next_resize = true;
                        let locked = PhysicalSize::new(target_w.max(360), target_h.max(202));
                        window.set_inner_size(locked);
                        last_size = locked;
                    } else {
                        last_size = new_size;
                    }
                } else {
                    last_size = new_size;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(focused),
                ..
            } => {
                if !focused {
                    persist_window_state(&window, &manager, is_pip, is_fullscreen);
                }
                notify_focus(&webview, focused && is_visible);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                persist_window_state(&window, &manager, is_pip, is_fullscreen);
                if has_tray {
                    window.set_visible(false);
                    is_visible = false;
                    notify_focus(&webview, false);
                } else {
                    manager.shutdown_all();
                    server.shutdown();
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(user_ev) => match user_ev {
                UserEvent::ShowWindow => {
                    window.set_visible(true);
                    window.set_minimized(false);
                    window.set_focus();
                    is_visible = true;
                    notify_focus(&webview, true);
                }
                UserEvent::ToggleWindow => {
                    if is_visible {
                        window.set_visible(false);
                        is_visible = false;
                        notify_focus(&webview, false);
                    } else {
                        window.set_visible(true);
                        window.set_minimized(false);
                        window.set_focus();
                        is_visible = true;
                        notify_focus(&webview, true);
                    }
                }
                UserEvent::OpenInBrowser => {
                    open_url_in_browser(&app_url);
                }
                UserEvent::OpenGithub => {
                    open_url_in_browser("https://github.com/HaYToKoRaZ/BambuCam-HaYTooL");
                }
                UserEvent::OpenFeedback => {
                    open_url_in_browser("https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/issues/new");
                }
                UserEvent::OpenSettings => {
                    if !is_visible {
                        window.set_visible(true);
                        is_visible = true;
                    }
                    window.set_minimized(false);
                    if is_pip {
                        is_pip = false;
                        is_always_on_top = pre_pip_aot;
                        window.set_always_on_top(is_always_on_top);
                        if let Some(sz) = pre_pip_size.take() {
                            window.set_inner_size(sz);
                        } else {
                            window.set_inner_size(LogicalSize::new(1060.0, 640.0));
                        }
                        if let Some(pos) = pre_pip_pos.take() {
                            window.set_outer_position(pos);
                        }
                        sync_js(&webview, is_fullscreen, is_always_on_top, is_pip);
                    }
                    window.set_focus();
                    let _ = webview.evaluate_script("window.__bambuOpenSettings && window.__bambuOpenSettings();");
                }
                UserEvent::ToggleLight => {
                    let _ = manager.toggle_chamber_light();
                }
                UserEvent::OpenSdManager => {
                    if !is_visible {
                        window.set_visible(true);
                        is_visible = true;
                    }
                    window.set_minimized(false);
                    window.set_focus();
                    notify_focus(&webview, true);
                    let _ = webview.evaluate_script("window.__bambuOpenSd && window.__bambuOpenSd();");
                }
                UserEvent::OpenSdFolder => {
                    let dir = manager.sd_downloads_dir();
                    open_folder_in_explorer(&dir);
                }
                UserEvent::MinimizeWindow => {
                    window.set_minimized(true);
                    notify_focus(&webview, false);
                }
                UserEvent::ToggleMaximize => {
                    if is_fullscreen {
                        is_fullscreen = false;
                        window.set_fullscreen(None);
                    }
                    window.set_maximized(!window.is_maximized());
                    sync_js(&webview, is_fullscreen, is_always_on_top, is_pip);
                }
                UserEvent::CloseToTray => {
                    if has_tray {
                        window.set_visible(false);
                        is_visible = false;
                        notify_focus(&webview, false);
                    } else {
                        manager.stop();
                        server.shutdown();
                        *control_flow = ControlFlow::Exit;
                    }
                }
                UserEvent::ToggleFullscreen => {
                    if is_pip {
                        is_pip = false;
                        is_always_on_top = pre_pip_aot;
                        window.set_always_on_top(is_always_on_top);
                    }
                    is_fullscreen = !is_fullscreen;
                    if is_fullscreen {
                        window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                    } else {
                        window.set_fullscreen(None);
                    }
                    sync_js(&webview, is_fullscreen, is_always_on_top, is_pip);
                }
                UserEvent::ExitFullscreen => {
                    if is_fullscreen {
                        is_fullscreen = false;
                        window.set_fullscreen(None);
                        sync_js(&webview, is_fullscreen, is_always_on_top, is_pip);
                    }
                }
                UserEvent::ToggleAlwaysOnTop => {
                    is_always_on_top = !is_always_on_top;
                    window.set_always_on_top(is_always_on_top);
                    sync_js(&webview, is_fullscreen, is_always_on_top, is_pip);
                }
                UserEvent::TogglePip => {
                    if !is_visible {
                        window.set_visible(true);
                        window.set_minimized(false);
                        is_visible = true;
                    }
                    if is_fullscreen {
                        is_fullscreen = false;
                        window.set_fullscreen(None);
                    }
                    if window.is_maximized() {
                        window.set_maximized(false);
                    }
                    if !is_pip {
                        pre_pip_size = Some(window.inner_size());
                        pre_pip_pos = window.outer_position().ok();
                        pre_pip_aot = is_always_on_top;

                        is_pip = true;
                        is_always_on_top = true;
                        window.set_always_on_top(true);
                        window.set_inner_size(LogicalSize::new(420.0, 245.0));

                        if let Some(monitor) = window.current_monitor().or_else(|| window.primary_monitor()) {
                            let scale = monitor.scale_factor();
                            let mon_pos = monitor.position();
                            let mon_size = monitor.size();
                            let pip_w = (420.0 * scale) as i32;
                            let pip_h = (245.0 * scale) as i32;
                            let margin = (24.0 * scale) as i32;
                            let taskbar = (56.0 * scale) as i32;
                            let x = mon_pos.x + mon_size.width as i32 - pip_w - margin;
                            let y = mon_pos.y + mon_size.height as i32 - pip_h - taskbar;
                            window.set_outer_position(PhysicalPosition::new(x, y));
                        }
                    } else {
                        is_pip = false;
                        is_always_on_top = pre_pip_aot;
                        window.set_always_on_top(is_always_on_top);
                        if let Some(sz) = pre_pip_size.take() {
                            window.set_inner_size(sz);
                        } else {
                            window.set_inner_size(LogicalSize::new(1060.0, 640.0));
                        }
                        if let Some(pos) = pre_pip_pos.take() {
                            window.set_outer_position(pos);
                        }
                    }
                    window.set_focus();
                    sync_js(&webview, is_fullscreen, is_always_on_top, is_pip);
                }
                UserEvent::DragWindow => {
                    if !is_fullscreen {
                        let _ = window.drag_window();
                    }
                }
                UserEvent::PickSnapshotFolder => {
                    let p = proxy.clone();
                    let mg = manager.clone();
                    thread::spawn(move || {
                        if let Some(folder) = rfd::FileDialog::new()
                            .set_title("Kare Kayit Klasoru Sec")
                            .pick_folder()
                        {
                            match mg.set_snapshot_dir(folder) {
                                Ok(dir_str) => {
                                    let _ = p.send_event(UserEvent::FolderPicked(dir_str));
                                }
                                Err(err) => {
                                    let _ = p.send_event(UserEvent::Toast(err, false));
                                }
                            }
                        }
                    });
                }
                UserEvent::FolderPicked(dir_str) => {
                    if let Ok(encoded) = serde_json::to_string(&dir_str) {
                        let js = format!("window.__bambuFolderPicked && window.__bambuFolderPicked({encoded});");
                        let _ = webview.evaluate_script(&js);
                    }
                }
                UserEvent::PickBambuConf => {
                    let p = proxy.clone();
                    let mg = manager.clone();
                    thread::spawn(move || {
                        if let Some(file) = rfd::FileDialog::new()
                            .set_title("BambuStudio.conf Dosyasini Sec")
                            .add_filter("Bambu Studio Config", &["conf", "json"])
                            .pick_file()
                        {
                            match mg.set_bambu_conf_path(file) {
                                Ok(printers) => {
                                    let _ = p.send_event(UserEvent::BambuConfPicked(printers));
                                }
                                Err(err) => {
                                    let _ = p.send_event(UserEvent::Toast(err, false));
                                }
                            }
                        }
                    });
                }
                UserEvent::BambuConfPicked(printers) => {
                    if let Ok(encoded) = serde_json::to_string(&printers) {
                        let js = format!("window.__bambuConfPicked && window.__bambuConfPicked({encoded});");
                        let _ = webview.evaluate_script(&js);
                    }
                }
                UserEvent::SaveSnapshot => {
                    let p = proxy.clone();
                    let mg = manager.clone();
                    thread::spawn(move || match mg.save_snapshot_now() {
                        Ok((filename, _)) => {
                            let _ = p.send_event(UserEvent::Toast(
                                format!("Kaydedildi: {filename}"),
                                true,
                            ));
                        }
                        Err(err) => {
                            let _ = p.send_event(UserEvent::Toast(err, false));
                        }
                    });
                }
                UserEvent::Toast(msg, ok) => {
                    if let Ok(encoded) = serde_json::to_string(&msg) {
                        let js = format!("window.__bambuToast && window.__bambuToast({encoded}, {ok});");
                        let _ = webview.evaluate_script(&js);
                    }
                }
                UserEvent::TrayHoverEnter(mx, my) => {
                    let (hover_on, hw, hh) = manager.hover_preview_settings();
                    if !hover_on || is_pip {
                        return;
                    }
                    if let (Some(pw), Some(pwv)) = (&preview_window, &preview_webview) {
                        if !preview_visible {
                            pw.set_inner_size(LogicalSize::new(hw as f64, hh as f64));
                            let scale = window.scale_factor();
                            let pw_w = (hw as f64 * scale) as i32;
                            let pw_h = (hh as f64 * scale) as i32;
                            let gap = (28.0 * scale) as i32;
                            let mut x = mx - pw_w / 2;
                            let mut y = my - pw_h - gap;

                            if let Some(mon) = window.current_monitor().or_else(|| window.primary_monitor()) {
                                let mp = mon.position();
                                let ms = mon.size();
                                let margin = (10.0 * scale) as i32;
                                let max_x = mp.x + ms.width as i32 - pw_w - margin;
                                let min_x = mp.x + margin;
                                x = x.clamp(min_x, max_x.max(min_x));
                                if y < mp.y + margin {
                                    y = my + gap;
                                }
                            }
                            pw.set_outer_position(PhysicalPosition::new(x, y));
                            let _ = pwv.load_url(&preview_url);
                            pw.set_visible(true);
                            preview_visible = true;
                        }
                    }
                }
                UserEvent::TrayHoverLeave => {
                    if preview_visible {
                        if let (Some(pw), Some(pwv)) = (&preview_window, &preview_webview) {
                            pw.set_visible(false);
                            let _ = pwv.load_url("about:blank");
                        }
                        preview_visible = false;
                    }
                }
                UserEvent::UpdateTrayLang(lang) => {
                    if let Some((_, items)) = &tray_state {
                        items.update_language(&lang);
                    }
                }
                UserEvent::Quit => {
                    persist_window_state(&window, &manager, is_pip, is_fullscreen);
                    manager.shutdown_all();
                    server.shutdown();
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }
    });
}

fn open_folder_in_explorer(dir: &std::path::Path) {
    let target = dir.to_string_lossy().into_owned();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let _ = Command::new("explorer")
            .arg(&target)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(&target).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(&target).spawn();
    }
}

fn open_url_in_browser(target: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let _ = Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", target])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(target).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(target).spawn();
    }
}
