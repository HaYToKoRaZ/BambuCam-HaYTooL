<p align="center">
  <img src="web/icon.png" alt="BambuCam HaYTooL" width="72" height="72" />
</p>

<h1 align="center">BambuCam HaYTooL</h1>

<p align="center">
  <strong>Bambu Lab P1S / P1P / A1 / A1 mini</strong> kamerasını <strong>Bambu Studio açmadan</strong> ve <strong>LAN-Only modunu etkinleştirmeden</strong> izlemek için <strong>Rust</strong> ile yazılmış ultra hafif (~1.48 MB), %100 yerel masaüstü uygulaması.
</p>

<p align="center">
  <a href="https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/releases/latest"><img src="https://img.shields.io/badge/Download-Windows%20%26%20Linux-22c55e?style=for-the-badge" alt="Download"></a>
  <img src="https://img.shields.io/badge/Rust-1.48%20MB%20Single%20EXE-orange?style=for-the-badge" alt="Rust">
  <img src="https://img.shields.io/badge/Offline-Zero%20Internet-3b82f6?style=for-the-badge" alt="Offline">
  <img src="https://img.shields.io/badge/License-MIT-64748b?style=for-the-badge" alt="MIT">
</p>

<p align="center">
  <img src="assets/promo.gif" alt="BambuCam HaYTooL Demo" width="840" />
</p>

> **English summary:** Ultra-lightweight (~1.48 MB) native **Rust** desktop app (`tao` + `wry` WebView2/WebKitGTK + `tray-icon`) to watch Bambu Lab P1S/P1P/A1/A1 mini chamber cameras directly over local TLS port `6000` — no Bambu Studio, no LAN-Only mode, no cloud, no internet required.

---

## Öne Çıkan Özellikler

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

---

## Klavye Kısayolları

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

---

## İndirme & Kurulum

1. [Releases](https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/releases/latest) sayfasından işletim sisteminize uygun dosyayı indirin:
   - **Windows:** `BambuCam-HaYTooL-v1.0.0-windows-x64.exe`
   - **Linux / Unix:** `BambuCam-HaYTooL-v1.0.0-linux-x64.tar.gz`
2. Çalıştırın — ilk açılışta açılan **Ayarlar** penceresinde yazıcınızın yerel IP adresini girin ve **"Bambu Studio'dan Bul"** (veya elle erişim kodu) ile bağlanın.

## Kaynak Koddan Derleme

```bash
cargo test
cargo build --release
```

## Lisans

[MIT](LICENSE) — HaYTooL
