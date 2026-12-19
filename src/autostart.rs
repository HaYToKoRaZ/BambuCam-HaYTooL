//! Windows Baslangic klasoru (.lnk kisayolu — ikon, calisma dizini ve --minimized ile)
//! ve Linux XDG autostart (.desktop) yoneticisi.

use std::env;
use std::fs;
use std::path::PathBuf;

#[cfg(windows)]
fn startup_shortcut_path() -> Option<PathBuf> {
    let appdata = env::var("APPDATA").ok()?;
    Some(
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup")
            .join("BambuCam HaYTooL.lnk"),
    )
}

#[cfg(not(windows))]
fn startup_shortcut_path() -> Option<PathBuf> {
    let home = env::var("HOME").ok()?;
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("autostart")
            .join("bambucam-haytool.desktop"),
    )
}

pub fn is_enabled() -> bool {
    startup_shortcut_path().map(|p| p.is_file()).unwrap_or(false)
}

pub fn set_enabled(enable: bool) -> Result<bool, String> {
    let Some(link_path) = startup_shortcut_path() else {
        return Err("Baslangic klasoru bulunamadi.".to_string());
    };

    if !enable {
        if link_path.exists() {
            fs::remove_file(&link_path)
                .map_err(|e| format!("Baslangic kisayolu silinemedi: {e}"))?;
        }
        return Ok(false);
    }

    let exe_path =
        env::current_exe().map_err(|e| format!("Uygulama yolu okunamadi: {e}"))?;
    let work_dir = exe_path
        .parent()
        .ok_or_else(|| "Uygulama klasoru bulunamadi.".to_string())?;

    if let Some(parent) = link_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Baslangic klasoru olusturulamadi: {e}"))?;
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let esc = |s: &str| s.replace('\'', "''");
        let lnk_s = esc(&link_path.to_string_lossy());
        let exe_s = esc(&exe_path.to_string_lossy());
        let dir_s = esc(&work_dir.to_string_lossy());

        // WScript.Shell ile gercek .lnk kisayolu: IconLocation, WorkingDirectory ve --minimized tam ayarli
        let ps_script = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $sc = $ws.CreateShortcut('{lnk_s}'); \
             $sc.TargetPath = '{exe_s}'; \
             $sc.Arguments = '--minimized'; \
             $sc.WorkingDirectory = '{dir_s}'; \
             $sc.IconLocation = '{exe_s},0'; \
             $sc.Description = 'BambuCam HaYTooL'; \
             $sc.WindowStyle = 7; \
             $sc.Save()"
        );

        let status = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &ps_script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Kisayol olusturulamadi: {e}"))?;

        if !status.success() || !link_path.is_file() {
            return Err("Windows baslangic kisayolu kaydedilemedi.".to_string());
        }
        Ok(true)
    }

    #[cfg(not(windows))]
    {
        let content = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=BambuCam HaYTooL\n\
             Exec=\"{}\" --minimized\n\
             Path={}\n\
             Terminal=false\n\
             X-GNOME-Autostart-enabled=true\n",
            exe_path.display(),
            work_dir.display()
        );
        fs::write(&link_path, content)
            .map_err(|e| format!("Autostart dosyasi yazilamadi: {e}"))?;
        Ok(true)
    }
}
