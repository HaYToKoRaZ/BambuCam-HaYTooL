//! Yazici baglanti / kopma ve yeni surum durumlari icin arka planda yerel sistem bildirimi.

use std::thread;

pub fn send_notification(title: &str, body: &str) {
    let title = title.to_string();
    let body = body.to_string();
    thread::spawn(move || {
        #[cfg(windows)]
        send_windows_toast(&title, &body, None, false);

        #[cfg(target_os = "linux")]
        {
            let _ = std::process::Command::new("notify-send")
                .args([&title, &body])
                .spawn();
        }
    });
}

/// Sessiz, kullaniciyi rahatsiz etmeyen ve tiklaninca URL acan yerel bildirim.
pub fn send_link_notification(title: &str, body: &str, url: &str) {
    let title = title.to_string();
    let body = body.to_string();
    let url = url.to_string();
    thread::spawn(move || {
        #[cfg(windows)]
        send_windows_toast(&title, &body, Some(&url), true);

        #[cfg(target_os = "linux")]
        {
            let msg = format!("{body}\n{url}");
            let _ = std::process::Command::new("notify-send")
                .args([&title, &msg])
                .spawn();
        }
    });
}

#[cfg(windows)]
fn send_windows_toast(title: &str, body: &str, launch_url: Option<&str>, silent: bool) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "''")
    };
    let t = esc(title);
    let b = esc(body);
    let toast_attrs = match launch_url {
        Some(u) if u.starts_with("https://") => {
            format!(" activationType=\"protocol\" launch=\"{}\"", esc(u))
        }
        _ => String::new(),
    };
    let audio_tag = if silent {
        "<audio silent=\"true\"/>"
    } else {
        ""
    };

    // Hafif WinRT Toast bildirimi (CMD penceresi olmadan; tiklaninca GitHub acar)
    let ps = format!(
        "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
         [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null; \
         $xml = New-Object Windows.Data.Xml.Dom.XmlDocument; \
         $xml.LoadXml('<toast{toast_attrs}>{audio_tag}<visual><binding template=\"ToastText02\"><text id=\"1\">{t}</text><text id=\"2\">{b}</text></binding></visual></toast>'); \
         $toast = [Windows.UI.Notifications.ToastNotification]::new($xml); \
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('BambuCam HaYTooL').Show($toast)"
    );

    let _ = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &ps,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}
