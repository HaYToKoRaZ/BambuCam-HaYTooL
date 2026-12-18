# BambuCam-HaYTooL

**Bambu Lab P1S / P1P / A1 / A1 mini** yazıcı kamerasını **Bambu Studio'yu açmadan** ve **LAN-Only modunu etkinleştirmeden** izlemek için **Rust** ile geliştirilmiş hafif, tek dosya (`.exe`) Windows masaüstü uygulaması.

> **English summary:** Lightweight native Windows `.exe` written in Rust (`tao` + `wry` WebView2 + `tray-icon`) to watch Bambu Lab P1S/P1P/A1/A1 mini chamber cameras without opening Bambu Studio or enabling LAN-Only mode. Connects directly over local TLS port `6000`.

## Özellikler

- **Saf Rust, tek dosya `.exe` (CMD yok, tarayıcı sekmesi yok):** Windows yerleşik Edge WebView2 penceresinde anında açılır.
- **YouTube / Plyr tarzı oynatıcı:** Otomatik gizlenen üst/alt kontrol çubuğu, duraklatma (`Space`), 180° döndürme (`R`), tek tıkla anlık kare kaydetme (`S`) ve gerçek tam ekran (`F` / `F11`).
- **Her Zaman Üstte (`T`) & Mini Pencere / PiP (`P`):** Tek tuşla ekran köşesinde sürüklenebilir, çerçevesiz mini video penceresi.
- **Saatin yanında sistem tepsisi simgesi:** `X` ile pencere tepsiye gizlenir; sol tıkla geri gelir, sağ tıkla PiP / Her Zaman Üstte / Kareyi Kaydet / Çıkış yapılır.
- **Gizlilik odaklı Kurulum & Ayarlar:** **"Bambu Studio'dan Bul"** özelliği erişim kodunu ve seri numarasını yalnızca yerel arka planda okur, **arayüzde asla göstermez**. Kare kayıt klasörü Ayarlar'dan seçilir; her kare kaydında pencere sormadan doğrudan o klasöre kaydeder.

## Hızlı Başlangıç

1. [Releases](../../releases) sayfasından `BambuCam.exe` dosyasını indirip çalıştırın.
2. İlk açılışta açılan **Ayarlar** penceresinde yazıcınızın yerel IP adresini girin ve **"Bambu Studio'dan Bul"** (veya elle erişim kodu) ile eşleştirin.
3. İsterseniz **Resim Kayıt Klasörü** seçip **Kaydet ve Bağlan**'a basın.

## Modüler Rust Mimarisi

```text
src/
├── main.rs        # Uygulama giriş noktası (Windows GUI subsystem)
├── config.rs      # config.json + BambuStudio.conf salt okunur tespiti (maskeli)
├── protocol.rs    # Bambu P1/A1 TLS (port 6000) kamera protokolü
├── camera.rs      # FrameStore, CameraManager, canlı yeniden bağlanma ve anlık kare kaydı
├── server.rs      # Gömülü yerel HTTP/MJPEG sunucusu + CSRF/CSP koruması
├── desktop.rs     # tao + wry WebView2 penceresi (Tam Ekran, PiP, Her Zaman Üstte, Klasör Seçici)
└── tray.rs        # Windows sistem tepsisi (saatin yanındaki simge)
web/               # Derleme anında binary içine gömülen HTML/CSS/JS arayüzü
assets/icon.ico    # Uygulama ve tepsi ikonu
```

## Kaynak Koddan Derleme

```bat
cargo test
cargo build --release
```

## Lisans

[MIT](LICENSE)
