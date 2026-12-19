use tray_icon::menu::{
    Icon as MenuIcon, IconMenuItem, Menu, MenuEvent, MenuId, PredefinedMenuItem,
};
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
    pub toggle_light: MenuId,
    pub open_sd: MenuId,
    pub open_sd_folder: MenuId,
    pub pip: MenuId,
    pub always_on_top: MenuId,
    pub snapshot: MenuId,
    pub quit: MenuId,
}

pub struct TrayMenuItems {
    toggle: IconMenuItem,
    open_browser: IconMenuItem,
    settings: IconMenuItem,
    toggle_light: IconMenuItem,
    open_sd: IconMenuItem,
    open_sd_folder: IconMenuItem,
    pip: IconMenuItem,
    always_on_top: IconMenuItem,
    snapshot: IconMenuItem,
    quit: IconMenuItem,
}

impl TrayMenuItems {
    pub fn update_language(&self, lang: &str) {
        let l = tray_labels(lang);
        self.toggle.set_text(l[0]);
        self.open_browser.set_text(l[1]);
        self.settings.set_text(l[2]);
        self.toggle_light.set_text(l[3]);
        self.open_sd.set_text(l[4]);
        self.open_sd_folder.set_text(l[5]);
        self.pip.set_text(l[6]);
        self.always_on_top.set_text(l[7]);
        self.snapshot.set_text(l[8]);
        self.quit.set_text(l[9]);
    }
}

fn tray_labels(lang: &str) -> [&'static str; 10] {
    match lang.to_ascii_lowercase().as_str() {
        "tr" => [
            "Göster / Gizle",
            "Tarayıcıda Aç",
            "Ayarlar",
            "Kabin Işığı (Aç / Kapat)",
            "SD Kart Yöneticisi",
            "SD İndirilenler (Explorer)",
            "Mini Pencere (PiP)",
            "Her Zaman Üstte",
            "Kareyi Kaydet",
            "Çıkış",
        ],
        "de" => [
            "Ein- / Ausblenden",
            "Im Browser öffnen",
            "Einstellungen",
            "Kammerlicht (An / Aus)",
            "SD-Karten-Manager",
            "SD-Downloads (Explorer)",
            "Mini-Fenster (PiP)",
            "Immer im Vordergrund",
            "Foto speichern",
            "Beenden",
        ],
        "es" => [
            "Mostrar / Ocultar",
            "Abrir en navegador",
            "Ajustes",
            "Luz de cámara (Enc / Apag)",
            "Gestor de tarjeta SD",
            "Descargas SD (Explorador)",
            "Mini ventana (PiP)",
            "Siempre visible",
            "Guardar captura",
            "Salir",
        ],
        "fr" => [
            "Afficher / Masquer",
            "Ouvrir dans le navigateur",
            "Paramètres",
            "Lumière (Allumer / Éteindre)",
            "Gestionnaire carte SD",
            "Téléchargements SD",
            "Mini fenêtre (PiP)",
            "Toujours au-dessus",
            "Capturer l'image",
            "Quitter",
        ],
        "ru" => [
            "Показать / Скрыть",
            "Открыть в браузере",
            "Настройки",
            "Подсветка (Вкл / Выкл)",
            "Менеджер SD-карты",
            "Загрузки SD (Проводник)",
            "Мини-окно (PiP)",
            "Поверх всех окон",
            "Сохранить кадр",
            "Выход",
        ],
        _ => [
            "Show / Hide",
            "Open in Browser",
            "Settings",
            "Chamber Light (On / Off)",
            "SD Card Manager",
            "SD Downloads (Explorer)",
            "Mini Window (PiP)",
            "Always on Top",
            "Save Snapshot",
            "Quit",
        ],
    }
}

/// 16x16 temiz piksel ikonu uretip Windows'un yerel sol ikon sutununa yerlestirir (bosluk kalmaz).
fn make_menu_icon(glyph: &[&str; 16], rgba_color: [u8; 4]) -> Option<MenuIcon> {
    let mut buf = vec![0u8; 16 * 16 * 4];
    for (y, row) in glyph.iter().enumerate() {
        for (x, ch) in row.bytes().take(16).enumerate() {
            if ch == b'#' {
                let idx = (y * 16 + x) * 4;
                buf[idx..idx + 4].copy_from_slice(&rgba_color);
            }
        }
    }
    MenuIcon::from_rgba(buf, 16, 16).ok()
}

const G_WINDOW: &[&str; 16] = &[
    "................",
    ".##############.",
    ".##############.",
    ".##############.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".##############.",
    "................",
    "................",
];

const G_GLOBE: &[&str; 16] = &[
    "................",
    ".....######.....",
    "...##..##..##...",
    "..#...#..#...#..",
    ".#...#....#...#.",
    ".##############.",
    ".#...#....#...#.",
    ".#...#....#...#.",
    ".#...#....#...#.",
    ".##############.",
    ".#...#....#...#.",
    "..#...#..#...#..",
    "...##..##..##...",
    ".....######.....",
    "................",
    "................",
];

const G_GEAR: &[&str; 16] = &[
    "......####......",
    "......####......",
    "..##..####..##..",
    ".###.######.###.",
    "..############..",
    "....###..###....",
    "####..#..#..####",
    "####........####",
    "####........####",
    "####..#..#..####",
    "....###..###....",
    "..############..",
    ".###.######.###.",
    "..##..####..##..",
    "......####......",
    "......####......",
];

const G_BULB: &[&str; 16] = &[
    ".....######.....",
    "...##......##...",
    "..#..........#..",
    "..#..........#..",
    "..#..........#..",
    "..#..........#..",
    "...#........#...",
    "....#......#....",
    "....##....##....",
    ".....######.....",
    ".....######.....",
    ".....######.....",
    "......####......",
    "......####......",
    "................",
    "................",
];

const G_SD: &[&str; 16] = &[
    "....#########...",
    "...##########...",
    "..###.#.#.###...",
    "..###.#.#.###...",
    "..###########...",
    "..#.........#...",
    "..#.........#...",
    "..#.........#...",
    "..#.........#...",
    "..#.........#...",
    "..#.........#...",
    "..#.........#...",
    "..#.........#...",
    "..###########...",
    "................",
    "................",
];

const G_FOLDER: &[&str; 16] = &[
    "................",
    "..#####.........",
    ".#######........",
    ".##############.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".##############.",
    "................",
    "................",
    "................",
];

const G_PIP: &[&str; 16] = &[
    "................",
    ".##############.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#............#.",
    ".#.....######.#.",
    ".#.....######.#.",
    ".#.....######.#.",
    ".#.....######.#.",
    ".#.....######.#.",
    ".#............#.",
    ".##############.",
    "................",
    "................",
    "................",
];

const G_PIN: &[&str; 16] = &[
    ".....######.....",
    ".....######.....",
    "......####......",
    "......####......",
    "......####......",
    "....########....",
    "...##########...",
    "...##########...",
    ".......##.......",
    ".......##.......",
    ".......##.......",
    ".......##.......",
    ".......##.......",
    ".......##.......",
    "................",
    "................",
];

const G_CAM: &[&str; 16] = &[
    "................",
    ".....######.....",
    "....########....",
    ".##############.",
    ".#............#.",
    ".#....####....#.",
    ".#...#....#...#.",
    ".#...#....#...#.",
    ".#...#....#...#.",
    ".#....####....#.",
    ".#............#.",
    ".##############.",
    "................",
    "................",
    "................",
    "................",
];

const G_QUIT: &[&str; 16] = &[
    "................",
    "..##........##..",
    ".###........###.",
    "..###......###..",
    "...###....###...",
    "....###..###....",
    ".....######.....",
    "......####......",
    ".....######.....",
    "....###..###....",
    "...###....###...",
    "..###......###..",
    ".###........###.",
    "..##........##..",
    "................",
    "................",
];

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

pub fn create_tray_icon(lang: &str) -> Result<(TrayIcon, TrayMenuIds, TrayMenuItems), String> {
    let (rgba, w, h) = load_icon_rgba()?;
    let icon = Icon::from_rgba(rgba, w, h).map_err(|e| format!("Tepsi ikonu olusturulamadi: {e}"))?;
    let l = tray_labels(lang);

    let green = [34, 197, 94, 255];
    let blue = [59, 130, 246, 255];
    let amber = [245, 158, 11, 255];
    let cyan = [6, 182, 212, 255];
    let red = [239, 68, 68, 255];
    let slate = [148, 163, 184, 255];

    let item_toggle = IconMenuItem::new(l[0], true, make_menu_icon(G_WINDOW, green), None);
    let item_browser = IconMenuItem::new(l[1], true, make_menu_icon(G_GLOBE, blue), None);
    let item_settings = IconMenuItem::new(l[2], true, make_menu_icon(G_GEAR, slate), None);
    let item_light = IconMenuItem::new(l[3], true, make_menu_icon(G_BULB, amber), None);
    let item_sd = IconMenuItem::new(l[4], true, make_menu_icon(G_SD, green), None);
    let item_sd_folder = IconMenuItem::new(l[5], true, make_menu_icon(G_FOLDER, amber), None);
    let item_pip = IconMenuItem::new(l[6], true, make_menu_icon(G_PIP, cyan), None);
    let item_aot = IconMenuItem::new(l[7], true, make_menu_icon(G_PIN, blue), None);
    let item_snap = IconMenuItem::new(l[8], true, make_menu_icon(G_CAM, green), None);
    let item_quit = IconMenuItem::new(l[9], true, make_menu_icon(G_QUIT, red), None);

    let ids = TrayMenuIds {
        toggle: item_toggle.id().clone(),
        open_browser: item_browser.id().clone(),
        settings: item_settings.id().clone(),
        toggle_light: item_light.id().clone(),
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
    let _ = menu.append(&item_light);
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
        toggle_light: item_light,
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
        } else if event.id == ids.toggle_light {
            d_menu(TrayAction::ToggleLight);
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
    ToggleLight,
    OpenSdManager,
    OpenSdFolder,
    TogglePip,
    ToggleAlwaysOnTop,
    SaveSnapshot,
    HoverEnter(i32, i32),
    HoverLeave,
    Quit,
}
