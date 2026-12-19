<p align="center">
  <img src="web/icon.png" alt="BambuCam HaYTooL" width="84" height="84" />
</p>

<h1 align="center">BambuCam HaYTooL</h1>

<p align="center">
  <a href="#english"><img src="https://flagcdn.com/24x18/gb.png" alt="EN" width="20" /> <strong>English</strong></a>
  &nbsp;&nbsp;&middot;&nbsp;&nbsp;
  <a href="#turkce"><img src="https://flagcdn.com/24x18/tr.png" alt="TR" width="20" /> <strong>Türkçe</strong></a>
</p>

<p align="center">
  <a href="https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/releases/latest"><img src="https://img.shields.io/badge/Download-Windows%20%26%20Linux-22c55e?style=for-the-badge" alt="Download"></a>
  <a href="https://haytokoraz.github.io/BambuCam-HaYTooL/"><img src="https://img.shields.io/badge/Website-Live%20Showcase-16a34a?style=for-the-badge" alt="Website"></a>
  <img src="https://img.shields.io/badge/No%20LAN--Only-Latest%20Firmware%2001.08%2B-22c55e?style=for-the-badge" alt="No LAN-Only">
  <img src="https://img.shields.io/badge/Rust-Single%20File%20Native-orange?style=for-the-badge" alt="Rust">
  <img src="https://img.shields.io/badge/Offline-Zero%20Internet-3b82f6?style=for-the-badge" alt="Offline">
  <img src="https://img.shields.io/badge/License-MIT-64748b?style=for-the-badge" alt="MIT">
</p>

<p align="center">
  <img src="assets/promo.gif" alt="BambuCam HaYTooL Demo" width="840" />
</p>

---

<a id="english"></a>

## <img src="https://flagcdn.com/24x18/gb.png" alt="EN" width="22" /> English

**BambuCam HaYTooL** is an ultra-lightweight (~2.1 MB) modular native **Rust** desktop viewer & companion (`tao` + `wry` WebView2/WebKitGTK + `tray-icon`) for **Bambu Lab P1S / P1P / A1 / A1 mini** — **without opening Bambu Studio**, **without enabling LAN-Only mode**, and **fully compatible with the latest Bambu Lab firmware (`01.08+`)** (Live Camera, Live Nozzle/Bed Temps, Print %, ETA, Layer Progress, 1-Click Chamber Light, and SD Card/Timelapse Gallery all work out of the box!).

### Supported Printers & Compatibility

| Printer Model | Protocol | Status |
|---|---|---|
| **Bambu Lab P1S** | Local TLS Port `6000` (JPEG) | ✅ **Tested & Verified** |
| **Bambu Lab P1P** | Local TLS Port `6000` (JPEG) | ✅ **Tested & Verified** |
| **Bambu Lab A1 / A1 mini** | Local TLS Port `6000` (JPEG) | 🧪 Expected to work — [please report your test result](https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/issues/new)! |
| **Bambu Lab X1 / X1C / X1E** | RTSPS Port `322` (H.264) | ❌ Not supported yet (different streaming protocol) — [request / feedback](https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/issues/new) |

> Tested on another Bambu Lab printer? Click **Feedback** in Settings or open a quick [GitHub Issue](https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/issues/new) so we can update the compatibility list!

### Real Screenshots

<table>
  <tr>
    <td align="center"><img src="assets/screenshots/live-player.png" alt="Live Camera &amp; Telemetry" width="420" /><br /><sub><b>Live Camera, Telemetry Pill &amp; Controls</b></sub></td>
    <td align="center"><img src="assets/screenshots/tray-hover.png" alt="Tray Hover Live Preview" width="420" /><br /><sub><b>Tray Hover Preview with Accent Temps</b></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/screenshots/sd-card.png" alt="SD Card Manager" width="420" /><br /><sub><b>Explorer-Style SD Card Manager (FTPS 990)</b></sub></td>
    <td align="center"><img src="assets/screenshots/timelapse-gallery.png" alt="SD Timelapse Gallery" width="420" /><br /><sub><b>SD Timelapse 16:9 Thumbnail Gallery</b></sub></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="assets/screenshots/settings.png" alt="Settings &amp; 1-Click Updater" width="520" /><br /><sub><b>2-Column Light/Dark Settings &amp; 1-Click Auto-Updater</b></sub></td>
  </tr>
</table>

### Complete Feature List

#### Performance, Privacy & Connectivity
- **~1.8 MB Pure Rust & Low RAM:** Single portable executable (`BambuCam-HaYTooL.exe`) with zero Electron or Python overhead. WebView2 cache is cleanly isolated to `%LOCALAPPDATA%` so no clutter appears next to the `.exe`.
- **100% Local · Zero Internet Required:** Connects directly to your printer's local TLS port `6000`. No cloud login, no external servers, zero telemetry.
- **No Bambu Studio · No LAN-Only Mode:** Works directly alongside your existing Bambu printer setup.
- **Single-Instance Guard:** Launching the `.exe` again automatically restores and focuses the existing window instead of opening duplicate instances.
- **Multi-Printer Profiles:** Save multiple Bambu printers and switch between them instantly from the top bar or Settings.
- **Privacy-First Pairing:** *"Detect from Bambu Studio"* reads credentials locally in the Rust backend (with a manual `BambuStudio.conf` picker fallback) and **never exposes access codes or serial numbers** in the UI; fields hide automatically once connected.
- **Background Auto-Pause & Auto-Resume:** Automatically pauses the stream when minimized or sent to the background and resumes immediately when brought back to the foreground.
- **Native Connection Notifications:** Desktop alerts when the printer camera disconnects or reconnects.
- **Silent Clickable Update Toast & 1-Click Auto-Updater:** When a new release is out, shows an unobtrusive silent notification next to the clock (clicking opens GitHub). Click **Update** in Settings to download, verify, replace the `.exe`, and restart automatically.
- **Native Iconized 6-Language Tray Menu:** Crisp native icons, live language sync, and a direct **Chamber Light (On / Off)** toggle right in the right-click menu.

#### Live Printer Telemetry, Chamber Light & SD Card (v1.0.5)
- **Live MQTT Telemetry Pill (Port `8883`, No LAN Mode Needed):** Displays real-time Nozzle & Bed temperatures, Print %, ETA, Layer progress, and AMS colors right next to the `LIVE` indicator — both in the main window and inside the **Tray Hover Preview**!
- **1-Click Chamber Light (`L`):** Toggle the chamber LED directly from the bottom control bar without enabling LAN-Only mode.
- **Visual SD Card Explorer & Timelapse Gallery (FTPS Port `990`, No LAN Mode Needed):**
  - Browse `/timelapse`, `/cache`, and `/` in a resizable modal with clickable breadcrumbs, Explorer-style table list view, and `/timelapse` **16:9 thumbnail cards** with **~2x hover zoom**.
  - **Live Download Progress Bar** (`MB / MB`, `%`) and **1-click Watch (`▶`)** that downloads to `sd_downloads/` (skipping duplicates if already downloaded) and launches in your system's default video player.
  - **Tray Right-Click Shortcuts:** Open *SD Card Manager* or *SD Downloads Folder (Explorer)* directly from the system tray.
- **Optional Translucent Printer Control HUD:** Off by default (toggleable in Settings with a clear notice for `LAN + Developer Mode` or `FW ≤ 01.07` users).

#### Player, Window & Inspection
- **Frameless Plyr / YouTube-Style Player:** Edge-to-edge cinematic viewport with auto-hiding top/bottom controls, draggable title bar, freeze-frame pause, 180° rotation, and fullscreen.
- **16:9 Proportional Resize Lock & Window Memory:** Smoothly locks the window aspect ratio while resizing and remembers your exact window size and position across restarts.
- **Mouse-Wheel 5x Zoom & Pan:** Scroll smoothly (`1.0x–5.0x`) to inspect first layers or nozzle details, and click-drag to pan.
- **Mini Window (PiP) & Always on Top:** Pop into a draggable borderless corner mini-window (`P`) or pin above all windows (`T`).

#### System Tray, Live Hover Preview & Autostart
- **Live Tray Hover Preview:** Hover your mouse over the system tray icon next to the clock to pop up a live frameless camera preview window — moves away automatically when your cursor leaves. Customizable **S / M / L** (default **L `460×260`**) or custom dimensions in Settings.
- **Dynamic Dark / Light Taskbar Icon:** Automatically detects Windows light/dark taskbar theme (`SystemUsesLightTheme`) and renders a crisp, high-contrast tray icon.
- **System Tray Menu & Open in Browser:** Right-click for *Show/Hide*, *Open in Browser*, *Settings*, *PiP*, *Always on Top*, *Save Snapshot*, and *Quit*.
- **Start Minimized & Windows Startup:** Launch silently to the tray (`--minimized`) and enable Windows Startup via a proper `.lnk` shortcut with the app icon.

#### Snapshots & Advanced Timelapse
- **Instant 1-Click Snapshots (`S`):** Saves timestamped JPEGs immediately next to the executable (or your custom folder) with zero popup dialogs.
- **Interval & Full Timelapse Recording:**
  - **Interval Mode:** Capture frames every `5–3600` seconds.
  - **Full Mode:** Save every incoming camera frame continuously.
  - **Folder Layouts:** Organize captures into **Hourly (`YYYY-MM-DD/HH`)**, **Daily (`YYYY-MM-DD`)**, or **Flat** folders.

#### Themes, Languages & Portable Config
- **Independent Light / Dark / Auto (OS) Mode + 6 Accent Colors:** Automatically matches your OS Light/Dark theme on first launch, paired with 6 selectable accent colors (Green, Emerald, Blue, Purple, Amber, Rose) in a spacious 2-column Settings modal.
- **6 Languages with SVG Flags:** Automatic OS language detection with instant switching (`EN`, `TR`, `DE`, `ES`, `FR`, `RU`).
- **Encrypted Credential Vault (`BambuCam-HaYTooL.dat`) & Portable JSON:** Printer IP, serial number, and access code are **never written to `BambuCam-HaYTooL.json`** — they are encrypted in `BambuCam-HaYTooL.dat` using Windows DPAPI (`CryptProtectData`) on Windows and machine/user-derived SHA-256 CTR + HMAC-SHA256 (`0600`) on Linux/Unix. Non-sensitive preferences live in `BambuCam-HaYTooL.json` with bilingual TR/EN guides.

### Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Space` / `K` / Click | Play / Pause |
| `Mouse Wheel` / `+` / `-` / `0` | Zoom (`1x–5x`) / Reset |
| `S` | Save Snapshot immediately |
| `L` | Toggle Chamber Light (MQTT) |
| `D` | Open SD Card Manager |
| `G` | Open SD Timelapse Gallery |
| `C` | Toggle Printer Control HUD |
| `R` | Rotate 180° |
| `T` | Always on Top (Pin) |
| `P` | Mini Window / Picture-in-Picture (PiP) |
| `F` / `F11` / Double-click | Fullscreen |
| `A` / `,` | Settings |
| `M` / `H` | Minimize / Hide to Tray |
| `Esc` | Close modal / Exit Fullscreen or PiP |

### Download & Quick Start

1. Download the latest release for your OS from [Releases](https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/releases/latest):
   - **Windows:** `BambuCam-HaYTooL-v*-windows-x64.exe`
   - **Linux / Unix:** `BambuCam-HaYTooL-v*-linux-x64.tar.gz`
2. Launch the app — enter your printer's local IP address and click **"Detect from Bambu Studio"** (or select `BambuStudio.conf` / enter your Access Code manually).

### Build from Source

```bash
cargo test
cargo build --release
```

---

<a id="turkce"></a>

## <img src="https://flagcdn.com/24x18/tr.png" alt="TR" width="22" /> Türkçe

<p align="center">
  <img src="assets/promo_tr.gif" alt="BambuCam HaYTooL Türkçe Tanıtım" width="840" />
</p>

**BambuCam HaYTooL**, **Bambu Lab P1S / P1P / A1 / A1 mini** yazıcı kamerasını **Bambu Studio'yu açmadan**, **LAN-Only modunu etkinleştirmeden** ve **en güncel Bambu Lab firmware sürümleriyle (`01.08+`)** sorunsuz çalıştırmak için **Rust** ile geliştirilmiş ultra hafif (~2.1 MB), %100 yerel masaüstü uygulamasıdır (Canlı Kamera, Canlı Nozul/Tabla Sıcaklıkları, Baskı %, Kalan Süre, Katman, Tek Tık Kabin Işığı ve SD Kart/Timelapse Galerisi **LAN modu açılmadan** çalışır!).

### Desteklenen Yazıcılar & Uyumluluk

| Yazıcı Modeli | Protokol | Durum |
|---|---|---|
| **Bambu Lab P1S** | Yerel TLS Port `6000` (JPEG) | ✅ **Test Edildi & Onaylandı** |
| **Bambu Lab P1P** | Yerel TLS Port `6000` (JPEG) | ✅ **Test Edildi & Onaylandı** |
| **Bambu Lab A1 / A1 mini** | Yerel TLS Port `6000` (JPEG) | 🧪 Çalışması bekleniyor — [lütfen test sonucunu bildirin](https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/issues/new)! |
| **Bambu Lab X1 / X1C / X1E** | RTSPS Port `322` (H.264) | ❌ Henüz desteklenmiyor (farklı akış protokolü) — [talep / geri bildirim](https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/issues/new) |

> Farklı bir Bambu Lab yazıcıda denediyseniz Ayarlar'daki **Geri Bildirim** butonundan veya [GitHub Issues](https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/issues/new) sayfasından bize bildirin!

### Gerçek Ekran Görüntüleri

<table>
  <tr>
    <td align="center"><img src="assets/screenshots/live-player.png" alt="Canlı Kamera ve Telemetri" width="420" /><br /><sub><b>Canlı Kamera, Sıcaklık Şeridi &amp; Kontroller</b></sub></td>
    <td align="center"><img src="assets/screenshots/tray-hover.png" alt="Tepsi Üzerinde Canlı Önizleme" width="420" /><br /><sub><b>Tepsi Hover Önizleme (Vurgu Renkli Sıcaklıklar)</b></sub></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/screenshots/sd-card.png" alt="SD Kart Yöneticisi" width="420" /><br /><sub><b>Explorer Tarzı SD Kart Yöneticisi (FTPS 990)</b></sub></td>
    <td align="center"><img src="assets/screenshots/timelapse-gallery.png" alt="SD Timelapse Galerisi" width="420" /><br /><sub><b>SD Timelapse 16:9 Thumbnail Galerisi</b></sub></td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="assets/screenshots/settings.png" alt="Ayarlar ve Tek Tık Güncelleyici" width="520" /><br /><sub><b>2 Sütunlu Açık/Koyu Ayarlar &amp; Tek Tık Güncelleme</b></sub></td>
  </tr>
</table>

### Tüm Özellikler

#### Performans, Gizlilik ve Bağlantı
- **~1.8 MB Saf Rust & Düşük RAM:** Tek dosya taşınabilir uygulama (`BambuCam-HaYTooL.exe`). Electron veya Python şişkinliği yoktur; WebView2 önbelleği `%LOCALAPPDATA%` içine taşındığı için `.exe` yanında klasör kalabalığı oluşturmaz.
- **İnternet Gerektirmez (%100 Yerel Ağ):** Bulut hesabı, dış sunucu veya telemetri yok. Yazıcının yerel ağdaki `6000` (TLS) portuna doğrudan bağlanır.
- **Bambu Studio Yok · LAN-Only Modu Yok:** Mevcut yazıcı ayarlarınızı bozmadan doğrudan çalışır.
- **Tek Örnek (Single-Instance) Koruması:** Uygulama zaten açıkken `.exe`'ye tekrar tıklarsanız ikinci bir pencere açılmaz; mevcut pencere otomatik öne getirilir.
- **Çoklu Yazıcı Profilleri:** Birden fazla Bambu yazıcı kaydedip üst bardan veya Ayarlar'dan tek tıkla geçiş yapın.
- **Gizlilik Odaklı Eşleştirme:** *"Bambu Studio'dan Bul"* (veya manuel `BambuStudio.conf` seçici) erişim kodunu yalnızca yerel arka planda okur, arayüzde **asla göstermez**; bağlandıktan sonra erişim alanları gizlenir.
- **Arka Planda Otomatik Duraklatma & Devam Etme:** Pencere gizlendiğinde veya arka plana geçtiğinde akışı duraklatıp CPU/RAM tasarrufu sağlar, öne gelince otomatik devam eder.
- **Bağlantı Bildirimleri:** Kamera bağlantısı koptuğunda veya yeniden kurulduğunda yerel masaüstü bildirimi verir.
- **Sessiz Tıklanabilir Güncelleme Bildirimi & Tek Tık Otomatik Güncelleyici:** Yeni sürüm çıktığında açılışta saatin yanında sessiz bildirim gösterir (tıklayınca GitHub'ı açar). Ayarlar'daki **Güncelle** butonu yeni `.exe`'yi otomatik indirip doğrular, değiştirir ve uygulamayı yeniden başlatır.
- **6 Dilde Yerel İkonlu Tepsi Menüsü:** Soldaki boşluksuz renkli yerel ikonlar, anlık dil senkronu ve sağ tık menüsünde doğrudan **Kabin Işığı (Aç / Kapat)** seçeneği.

#### Canlı Yazıcı Telemetrisi, Kabin Işığı ve SD Kart (v1.0.5)
- **Canlı MQTT Telemetri Şeridi (Port `8883`, LAN Modu Gerekmez):** Sol üstte `CANLI` göstergesinin yanında seçili vurgu rengiyle Nozul/Tabla sıcaklığı, Baskı %, Kalan Süre, Katman ve AMS bilgisini gösterir — **Tepsi Üzerine Gelince Açılan Önizleme** penceresinde de canlı görünür!
- **Tek Tık Kabin Işığı (`L`):** LAN-Only modu açmadan doğrudan oynatıcı alt barından kabin LED ışığını açıp kapatın.
- **Görsel SD Kart Yöneticisi & Timelapse Galerisi (FTPS Port `990`, LAN Modu Gerekmez):**
  - Köşesinden yeniden boyutlandırılabilir pencerede tıklanabilir yol çubuğu, Explorer tarzı modern liste görünümü ve `/timelapse` klasöründe **16:9 thumbnail kartları** + fare üzerine gelince **~2x büyük önizleme**.
  - **Canlı İndirme İlerleme Çubuğu** (`MB / MB`, `%`) ve **`▶ İzle`** (dosyayı `sd_downloads/` klasörüne indirir, daha önce indirilmişse tekrar indirmeden anında sistem video oynatıcısında açar).
  - **Tepsi Sağ Tık Kısayolları:** Doğrudan *SD Kart Yöneticisi* veya *SD İndirilenler Klasörü (Explorer)* açma.
- **Opsiyonel Yarı Saydam Yazıcı Kontrol HUD'u:** Varsayılan kapalı gelir (`LAN + Geliştirici Modu` veya `FW ≤ 01.07` kullananlar Ayarlar'dan etkinleştirebilir).

#### Oynatıcı, Pencere ve Yakınlaştırma
- **Çerçevesiz Plyr / YouTube Tarzı Oynatıcı:** Otomatik gizlenen üst/alt kontrol barları, sürüklenebilir başlık, kare dondurma, 180° döndürme ve tam ekran.
- **16:9 Orantılı Boyut Kilidi & Pencere Hafızası:** Pencereyi kenardan büyütüp küçültürken en-boy oranını korur; kapattığınız boyut ve konumu hatırlayarak bir sonraki açılışta aynı yerde açılır.
- **Fare Tekerleği ile 5x Zoom & Sürükleme (Pan):** İlk katmanı veya nozul detaylarını incelemek için fare tekerleğiyle (`1.0x–5.0x`) yakınlaştırın ve sürükleyin.
- **Mini Pencere (PiP) & Her Zaman Üstte:** Tek tuşla ekran köşesinde sürüklenebilir çerçevesiz mini video penceresi (`P`) veya Her Zaman Üstte sabitleme (`T`).

#### Sistem Tepsisi, Canlı Önizleme ve Otomatik Başlatma
- **Tepsi Üzerine Gelince Canlı Önizleme:** Saatin yanındaki simgenin üzerine fareyi getirdiğinizde kameranın canlı mini penceresi açılır, fareyi çekince otomatik kapanır. Ayarlar'dan açılıp kapatılabilir ve **S / M / L** (varsayılan **L `460×260`**) veya özel boyut seçilebilir.
- **Açık / Koyu Görev Çubuğuna Uyumlu Simge:** Windows görev çubuğunun koyu/açık temasını otomatik algılayarak her iki zeminde de net görünen yüksek kontrastlı simge gösterir.
- **Sistem Tepsisi Menüsü & Tarayıcıda Aç:** Sağ tıkla *Göster/Gizle*, *Tarayıcıda Aç*, *Ayarlar*, *PiP*, *Her Zaman Üstte*, *Kareyi Kaydet* ve *Çıkış*.
- **Simge Durumunda Başlat & Windows Başlangıcı:** Saatin yanında sessiz başlar (`--minimized`) ve Windows başlangıcına uygulama simgeli düzgün `.lnk` kısayolu ekler.

#### Anlık Kare Kaydı ve Gelişmiş Timelapse
- **Sormadan Tek Tıkla Kare Kaydı (`S`):** Varsayılan olarak `.exe`'nin yanına (veya seçtiğiniz klasöre) pencere açmadan tarih-saat damgalı JPEG kaydeder.
- **Aralıklı ve Tam (Full) Timelapse Kaydı:**
  - **Aralıklı Mod:** `5–3600` saniye aralıklarla otomatik kare kaydı.
  - **Tam Kayıt Modu:** Kameradan gelen her kareyi kesintisiz kaydetme.
  - **Klasör Düzeni:** Kayıtları **Saatlik (`YYYY-AA-GG/SS`)**, **Günlük (`YYYY-AA-GG`)** veya **Tek Klasör** şeklinde otomatik düzenleme.

#### Tema, Dil ve Taşınabilir Ayar Dosyası
- **Bağımsız Açık / Koyu / Otomatik (Sistem) Tema + 6 Vurgu Rengi:** İlk açılışta sistem temasını otomatik algılar; 6 farklı vurgu rengiyle (Yeşil, Zümrüt, Mavi, Mor, Kehribar, Gül) geniş 2 sütunlu Ayarlar penceresinde özelleştirilebilir.
- **6 Dil (SVG Bayraklı):** Sistem dilini otomatik algılar (`TR`, `EN`, `DE`, `ES`, `FR`, `RU`).
- **Şifreli Kasa (`BambuCam-HaYTooL.dat`) & Açıklamalı JSON:** Yazıcı IP, seri no ve erişim kodu `BambuCam-HaYTooL.json` dosyasına **asla yazılmaz**; Windows'ta yerleşik **DPAPI (`CryptProtectData`)**, Linux'ta ise makine/kullanıcı anahtarlı **SHA-256 CTR + HMAC-SHA256 (`chmod 0600`)** ile şifreli `BambuCam-HaYTooL.dat` dosyasında saklanır. Diğer tüm tercihler TR/EN açıklamalı `BambuCam-HaYTooL.json` dosyasında durur.

### Klavye Kısayolları

| Kısayol | İşlev |
|---|---|
| `Space` / `K` / Tek tık | Duraklat / Devam Et |
| `Fare Tekerleği` / `+` / `-` / `0` | Yakınlaştır (`1x–5x`) / Sıfırla |
| `S` | Kareyi Kaydet (anında kayıt klasörüne) |
| `L` | Kabin Işığını Aç / Kapat (MQTT) |
| `D` | SD Kart Yöneticisini Aç |
| `G` | SD Timelapse Galerisini Aç |
| `C` | Yazıcı Kontrol HUD'unu Aç / Kapat |
| `R` | Görüntüyü 180° Döndür |
| `T` | Her Zaman Üstte (Pin) |
| `P` | Mini Pencere / Picture-in-Picture (PiP) |
| `F` / `F11` / Çift tık | Tam Ekran |
| `A` / `,` | Ayarlar |
| `M` / `H` | Küçült / Tepsiye Gizle |
| `Esc` | Kapat / Tam Ekrandan Çık / PiP'ten Çık |

### İndirme & Kurulum

1. [Releases](https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/releases/latest) sayfasından işletim sisteminize uygun dosyayı indirin:
   - **Windows:** `BambuCam-HaYTooL-v*-windows-x64.exe`
   - **Linux / Unix:** `BambuCam-HaYTooL-v*-linux-x64.tar.gz`
2. Çalıştırın — ilk açılışta açılan **Ayarlar** penceresinde yazıcınızın yerel IP adresini girin ve **"Bambu Studio'dan Bul"** (veya `BambuStudio.conf` seç / elle erişim kodu) ile bağlanın.

---

## License / Lisans

[MIT](LICENSE) — HaYTooL
