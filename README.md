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
  <img src="https://img.shields.io/badge/Rust-1.48%20MB%20Native-orange?style=for-the-badge" alt="Rust">
  <img src="https://img.shields.io/badge/Offline-Zero%20Internet-3b82f6?style=for-the-badge" alt="Offline">
  <img src="https://img.shields.io/badge/License-MIT-64748b?style=for-the-badge" alt="MIT">
</p>

<p align="center">
  <img src="assets/promo.gif" alt="BambuCam HaYTooL Demo" width="840" />
</p>

---

<a id="english"></a>

## <img src="https://flagcdn.com/24x18/gb.png" alt="EN" width="22" /> English

**BambuCam HaYTooL** is an ultra-lightweight (~1.48 MB) native **Rust** desktop viewer (`tao` + `wry` WebView2/WebKitGTK + `tray-icon`) to watch your **Bambu Lab P1S / P1P / A1 / A1 mini** chamber camera **without opening Bambu Studio** and **without enabling LAN-Only mode**.

### Key Features

- **~1.48 MB Pure Rust & Low RAM:** Zero Electron or Python runtime overhead. Instant startup and optional background auto-pause to minimize CPU/RAM usage.
- **100% Local · Zero Internet Required:** Connects directly to your printer's local TLS port `6000`. No cloud account, no external servers, zero telemetry.
- **No Bambu Studio · No LAN-Only Mode:** Works out of the box alongside your existing Bambu printer setup.
- **Frameless Plyr / YouTube-Style Player:** Edge-to-edge cinematic viewport with auto-hiding controls, draggable title bar, and custom window buttons.
- **Mouse-Wheel 5x Zoom & Pan:** Scroll to zoom smoothly (`1.0x–5.0x`) onto first layers or nozzle details, and click-drag to pan.
- **Mini Window (PiP) & Always on Top:** Pop into a draggable borderless corner mini-window (`P`) or pin above all windows (`T`).
- **System Tray & Start Minimized:** Silent launch next to the clock (`--minimized` or in Settings), right-click for *Show/Hide*, *Open in Browser*, *Settings*, *PiP*, *Always on Top*, *Save Snapshot*, and *Quit*.
- **Instant 1-Click Snapshots:** Saves timestamped JPEGs directly next to the executable (or your chosen folder) with no popup dialogs (`S`).
- **Privacy-First Pairing:** *"Detect from Bambu Studio"* reads credentials locally in the backend and **never exposes access codes or serial numbers** in the UI; credentials hide automatically once connected.
- **6 Languages & 6 Accent Themes:** SVG flag selector with automatic OS language detection (`EN`, `TR`, `DE`, `ES`, `FR`, `RU`), 6 theme colors, and portable `config.json` next to the binary.

### Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Space` / `K` / Click | Play / Pause |
| `Mouse Wheel` / `+` / `-` / `0` | Zoom (`1x–5x`) / Reset |
| `S` | Save Snapshot immediately |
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
2. Launch the app — enter your printer's local IP address and click **"Detect from Bambu Studio"** (or enter your Access Code manually).

### Build from Source

```bash
cargo test
cargo build --release
```

---

<a id="turkce"></a>

## <img src="https://flagcdn.com/24x18/tr.png" alt="TR" width="22" /> Türkçe

**BambuCam HaYTooL**, **Bambu Lab P1S / P1P / A1 / A1 mini** yazıcı kamerasını **Bambu Studio'yu açmadan** ve **LAN-Only modunu etkinleştirmeden** izlemek için **Rust** ile geliştirilmiş ultra hafif (~1.48 MB), %100 yerel masaüstü uygulamasıdır.

### Öne Çıkan Özellikler

- **~1.48 MB Saf Rust & Düşük RAM:** Electron veya Python şişkinliği yok; anında açılır, arka planda otomatik duraklatma ile minimum CPU/RAM harcar.
- **İnternet Gerektirmez (%100 Yerel Ağ):** Bulut hesabı, dış sunucu veya telemetri yok. Yazıcının yerel ağdaki `6000` (TLS) portuna doğrudan bağlanır.
- **Bambu Studio Yok · LAN-Only Modu Yok:** Yazıcınızda LAN-Only modunu açmanıza gerek kalmadan çalışır.
- **Çerçevesiz Plyr / YouTube Tarzı Oynatıcı:** Otomatik gizlenen üst/alt kontrol barları, sürüklenebilir başlık ve kendi pencere butonları.
- **Fare Tekerleği ile 5x Zoom & Sürükleme (Pan):** Baskı detaylarını yakından incelemek için fare tekerleğiyle (`1.0x–5.0x`) yakınlaştırın ve sürükleyin.
- **Mini Pencere (PiP) & Her Zaman Üstte:** Tek tuşla ekran köşesinde sürüklenebilir, çerçevesiz mini video penceresi (`P`) veya Her Zaman Üstte sabitleme (`T`).
- **Sistem Tepsisi & Sessiz Başlatma:** Saatin yanındaki simgeden *Göster/Gizle*, *Tarayıcıda Aç*, *Ayarlar*, *PiP*, *Her Zaman Üstte*, *Kareyi Kaydet* ve *Çıkış*; isteğe bağlı **Simge durumunda başlat** (`--minimized`).
- **Sormadan Tek Tıkla Kare Kaydı:** Varsayılan olarak `.exe`'nin yanına (veya seçtiğiniz klasöre) anında JPEG kaydeder (`S`).
- **Gizlilik Odaklı Eşleştirme:** *"Bambu Studio'dan Bul"* erişim kodunu ve seri numarasını yalnızca yerel arka planda okur, arayüzde **asla göstermez**; bağlandıktan sonra erişim alanları gizlenir.
- **6 Dil (SVG Bayraklı) & 6 Tema Rengi:** Sistem dilini otomatik algılar (`TR`, `EN`, `DE`, `ES`, `FR`, `RU`); tüm ayarlar `.exe` yanındaki `config.json` dosyasında saklanır.

### Klavye Kısayolları

| Kısayol | İşlev |
|---|---|
| `Space` / `K` / Tek tık | Duraklat / Devam Et |
| `Fare Tekerleği` / `+` / `-` / `0` | Yakınlaştır (`1x–5x`) / Sıfırla |
| `S` | Kareyi Kaydet (anında kayıt klasörüne) |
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
2. Çalıştırın — ilk açılışta açılan **Ayarlar** penceresinde yazıcınızın yerel IP adresini girin ve **"Bambu Studio'dan Bul"** (veya elle erişim kodu) ile bağlanın.

---

## License / Lisans

[MIT](LICENSE) — HaYTooL
