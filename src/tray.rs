use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const ICON_DARK_TB: &[u8] = include_bytes!("../assets/icon.ico");
const ICON_LIGHT_TB: &[u8] = include_bytes!("../assets/icon_light.ico");

#[cfg(windows)]
fn is_light_taskbar() -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let out = Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "/v",
            "SystemUsesLightTheme",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout);
        return s.contains("0x1");
    }
    false
}

#[cfg(not(windows))]
fn is_light_taskbar() -> bool {
    false
}

pub struct TrayMenuIds {
    pub toggle: MenuId,
    pub open_browser: MenuId,
    pub settings: MenuId,
    pub open_sd: MenuId,
    pub open_sd_folder: MenuId,
    pub pip: MenuId,
    pub always_on_top: MenuId,
    pub snapshot: MenuId,
    pub quit: MenuId,
}

pub fn load_icon_rgba() -> Result<(Vec<u8>, u32, u32), String> {
    let bytes = if is_light_taskbar() {
        ICON_LIGHT_TB
    } else {
        ICON_DARK_TB
    };
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("Ikon yuklenemedi: {e}"))?
        .into_rgba8();
    let (w, h) = img.dimensions();
    Ok((img.into_raw(), w, h))
}

pub struct TrayMenuItems {
    toggle: MenuItem,
    open_browser: MenuItem,
    settings: MenuItem,
    open_sd: MenuItem,
    open_sd_folder: MenuItem,
    pip: MenuItem,
    always_on_top: MenuItem,
    snapshot: MenuItem,
    quit: MenuItem,
}

impl TrayMenuItems {
    pub fn update_language(&self, lang: &str) {
        let l = tray_labels(lang);
        self.toggle.set_text(l[0]);
        self.open_browser.set_text(l[1]);
        self.settings.set_text(l[2]);
        self.open_sd.set_text(l[3]);
        self.open_sd_folder.set_text(l[4]);
        self.pip.set_text(l[5]);
        self.always_on_top.set_text(l[6]);
        self.snapshot.set_text(l[7]);
        self.quit.set_text(l[8]);
    }
}

fn tray_labels(lang: &str) -> [&'static str; 9] {
    match lang.to_ascii_lowercase().as_str() {
        "tr" => [
            "🪟 Göster / Gizle",
            "🌐 Tarayıcıda Aç",
            "⚙️ Ayarlar",
            "💾 SD Kart Yöneticisi",
            "📂 SD İndirilenler (Explorer)",
            "📺 Mini Pencere (PiP)",
            "📌 Her Zaman Üstte",
            "📷 Kareyi Kaydet",
            "🚪 Çıkış",
        ],
        "de" => [
            "🪟 Ein- / Ausblenden",
            "🌐 Im Browser öffnen",
            "⚙️ Einstellungen",
            "💾 SD-Karten-Manager",
            "📂 SD-Downloads (Explorer)",
            "📺 Mini-Fenster (PiP)",
            "📌 Immer im Vordergrund",
            "📷 Foto speichern",
            "🚪 Beenden",
        ],
        "es" => [
            "🪟 Mostrar / Ocultar",
            "🌐 Abrir en navegador",
            "⚙️ Ajustes",
            "💾 Gestor de tarjeta SD",
            "📂 Descargas SD (Explorador)",
            "📺 Mini ventana (PiP)",
            "📌 Siempre visible",
            "📷 Guardar captura",
            "🚪 Salir",
        ],
        "fr" => [
            "🪟 Afficher / Masquer",
            "🌐 Ouvrir dans le navigateur",
            "⚙️ Paramètres",
            "💾 Gestionnaire carte SD",
            "📂 Téléchargements SD",
            "📺 Mini fenêtre (PiP)",
            "📌 Toujours au-dessus",
            "📷 Capturer l'image",
            "🚪 Quitter",
        ],
        "ru" => [
            "🪟 Показать / Скрыть",
            "🌐 Открыть в браузере",
            "⚙️ Настройки",
            "💾 Менеджер SD-карты",
            "📂 Загрузки SD (Проводник)",
            "📺 Мини-окно (PiP)",
            "📌 Поверх всех окон",
            "📷 Сохранить кадр",
            "🚪 Выход",
        ],
        _ => [
            "🪟 Show / Hide",
            "🌐 Open in Browser",
            "⚙️ Settings",
            "💾 SD Card Manager",
            "📂 SD Downloads (Explorer)",
            "📺 Mini Window (PiP)",
            "📌 Always on Top",
            "📷 Save Snapshot",
            "🚪 Quit",
        ],
    }
}

pub fn create_tray_icon(lang: &str) -> Result<(TrayIcon, TrayMenuIds, TrayMenuItems), String> {
    let (rgba, w, h) = load_icon_rgba()?;
    let icon = Icon::from_rgba(rgba, w, h).map_err(|e| format!("Ikon yuklenemedi: {e}"))?;
    let l = tray_labels(lang);

    let item_toggle = MenuItem::new(l[0], true, None);
    let item_browser = MenuItem::new(l[1], true, None);
    let item_settings = MenuItem::new(l[2], true, None);
    let item_sd = MenuItem::new(l[3], true, None);
    let item_sd_folder = MenuItem::new(l[4], true, None);
    let item_pip = MenuItem::new(l[5], true, None);
    let item_aot = MenuItem::new(l[6], true, None);
    let item_snap = MenuItem::new(l[7], true, None);
    let item_quit = MenuItem::new(l[8], true, None);

    let ids = TrayMenuIds {
        toggle: item_toggle.id().clone(),
        open_browser: item_browser.id().clone(),
        settings: item_settings.id().clone(),
        open_sd: item_sd.id().clone(),
        open_sd_folder: item_sd_folder.id().clone(),
        pip: item_pip.id().clone(),
        always_on_top: item_aot.id().clone(),
        snapshot: item_snap.id().clone(),
        quit: item_quit.id().clone(),
    };

    let menu = Menu::new();
    let _ = menu.append(&item_toggle);
    let _ = menu.append(&item_browser);
    let _ = menu.append(&item_settings);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&item_sd);
    let _ = menu.append(&item_sd_folder);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&item_pip);
    let _ = menu.append(&item_aot);
    let _ = menu.append(&item_snap);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&item_quit);

    let tray = TrayIconBuilder::new()
        .with_tooltip("BambuCam HaYTooL")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .build()
        .map_err(|e| format!("Sistem tepsisi baslatilamadi: {e}"))?;

    let items = TrayMenuItems {
        toggle: item_toggle,
        open_browser: item_browser,
        settings: item_settings,
        open_sd: item_sd,
        open_sd_folder: item_sd_folder,
        pip: item_pip,
        always_on_top: item_aot,
        snapshot: item_snap,
        quit: item_quit,
    };

    Ok((tray, ids, items))
}

pub fn install_tray_handlers<F>(ids: TrayMenuIds, dispatch: F)
where
    F: Fn(TrayAction) + Send + Sync + 'static,
{
    let dispatch = std::sync::Arc::new(dispatch);

    let d_menu = dispatch.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if event.id == ids.toggle {
            d_menu(TrayAction::ToggleWindow);
        } else if event.id == ids.open_browser {
            d_menu(TrayAction::OpenInBrowser);
        } else if event.id == ids.settings {
            d_menu(TrayAction::OpenSettings);
        } else if event.id == ids.open_sd {
            d_menu(TrayAction::OpenSdManager);
        } else if event.id == ids.open_sd_folder {
            d_menu(TrayAction::OpenSdFolder);
        } else if event.id == ids.pip {
            d_menu(TrayAction::TogglePip);
        } else if event.id == ids.always_on_top {
            d_menu(TrayAction::ToggleAlwaysOnTop);
        } else if event.id == ids.snapshot {
            d_menu(TrayAction::SaveSnapshot);
        } else if event.id == ids.quit {
            d_menu(TrayAction::Quit);
        }
    }));

    let d_click = dispatch;
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } => {
            d_click(TrayAction::HoverLeave);
            d_click(TrayAction::ToggleWindow);
        }
        TrayIconEvent::Click {
            button: MouseButton::Right,
            ..
        } => {
            d_click(TrayAction::HoverLeave);
        }
        TrayIconEvent::Enter { position, .. } => {
            d_click(TrayAction::HoverEnter(position.x as i32, position.y as i32));
        }
        TrayIconEvent::Leave { .. } => {
            d_click(TrayAction::HoverLeave);
        }
        _ => {}
    }));
}

#[derive(Debug, Clone, Copy)]
pub enum TrayAction {
    ToggleWindow,
    OpenInBrowser,
    OpenSettings,
    OpenSdManager,
    OpenSdFolder,
    TogglePip,
    ToggleAlwaysOnTop,
    SaveSnapshot,
    HoverEnter(i32, i32),
    HoverLeave,
    Quit,
}
