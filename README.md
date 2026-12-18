# BambuCam-HaYTooL

**Bambu Lab P1S / P1P / A1 / A1 mini** yazıcı kamerasını **Bambu Studio'yu açmadan** ve **LAN-Only modunu etkinleştirmeden** tarayıcıdan izlemek için hafif, tek dosya (`.exe`) Windows aracı.

> **English summary:** Lightweight standalone Windows `.exe` (pure Python stdlib) to view Bambu Lab P1S/P1P/A1/A1 mini chamber camera feeds in your browser without opening Bambu Studio or enabling LAN-Only mode. Connects directly over local TLS port `6000` and serves an MJPEG stream on `http://127.0.0.1:8765/`.

## Özellikler

- **Doğrudan masaüstü uygulaması (CMD yok, tarayıcı sekmesi yok):** Windows yerleşik WebView2 penceresinde açılır; arka planda siyah konsol penceresi çıkmaz.
- **Bambu Studio gerekmez, LAN-Only modu gerekmez:** Yazıcının yerel ağdaki `6000` (TLS) kamera portuna doğrudan bağlanır.
- **Tek dosya `.exe`:** Kurulum gerektirmez, indirip çift tıklamanız yeterli.
- **Uygulama içi Kurulum & Ayarlar paneli:** İlk açılışta IP ve erişim kodunu doğrudan pencereden girebilirsiniz. Bilgisayarda Bambu Studio kuruluysa **"Bambu Studio'dan Bul"** butonu erişim kodunu `%APPDATA%\BambuStudio\BambuStudio.conf` dosyasından salt okunur olarak tek tıkla çeker.
- **İsteğe bağlı tarayıcı modu (`--web`):** Python kaynak koddan ek paket kurmadan da çalışır; `--bind 0.0.0.0 --web` ile aynı ağdaki telefondan izlenebilir.
- **Görünüm araçları:** 180° döndürme (hafızada tutulur), tek tıkla anlık kare indirme, tam ekran modu ve canlı bağlantı/FPS göstergesi.

## Hızlı Başlangıç (`.exe`)

1. [Releases](../../releases) sayfasından `BambuCam.exe` dosyasını indirin ve bir klasöre koyun.
2. `BambuCam.exe` dosyasına çift tıklayın — kamera doğrudan kendi masaüstü penceresinde açılır.
3. İlk açılışta açılan **Yazıcı Ayarları** penceresine yazıcınızın yerel IP adresini yazın:
   - **IP adresi:** Yazıcı ekranında `Ayarlar → WLAN` bölümünde görünür (ör. `192.168.1.45`).
   - **Erişim Kodu (Access Code):** Yazıcı ekranında görünür veya **"Bambu Studio'dan Bul"** ile otomatik doldurulur.
4. **Kaydet ve Bağlan**'a tıklayın. Ayarlar `BambuCam.exe` ile aynı klasördeki `config.json` dosyasına kaydedilir ve yayın anında başlar.

## Python ile Çalıştırma (Kaynak Koddan)

Python 3.10+ kuruluysa ek paket yüklemeden doğrudan çalıştırabilirsiniz:

```bat
python bambu_cam.py
```

veya `izle.cmd` dosyasına çift tıklayın.

### Komut Satırı Seçenekleri

| Parametre | Açıklama |
|---|---|
| `--ip 192.168.1.45` | Yazıcı IP adresini doğrudan verir |
| `--access-code 12345678` | Erişim kodunu doğrudan verir (veya `BAMBU_ACCESS_CODE` ortam değişkeni) |
| `--serial 01P0...` | `BambuStudio.conf` içinde birden fazla yazıcı varsa hangisinin kodunun alınacağını seçer |
| `--bind 0.0.0.0` | Aynı ağdaki telefon/tabletten de izlemek için (`http://<pc-ip>:8765/`) |
| `--http-port 8765` | Yerel web sunucusu portu (varsayılan `8765`) |
| `--snapshot kare.jpg` | Tek bir JPEG karesi yakalayıp kaydeder ve çıkar |
| `--no-browser` | Tarayıcıyı otomatik açmaz |
| `--debug` | Her kare için boyut/sayı logu yazar |

## Nasıl Çalışır?

- Bambu Lab P1S / P1P / A1 / A1 mini modelleri RTSP yerine **TCP/TLS 6000** portu üzerinden özel "chamber image" protokolü ile JPEG kareleri gönderir.
- Bağlantı kurulduğunda `bblp` kullanıcısı ve erişim kodu ile 80 baytlık kimlik doğrulama paketi gönderilir; ardından her kare 16 baytlık başlık + JPEG verisi olarak okunup `http://127.0.0.1:8765/stream.mjpeg` üzerinden sunulur.
- P1S kamerası donanım sınırı gereği yaklaşık **0.7 fps** (~1,4 sn/kare) hızında güncellenir.

## Bilinen Sınırlar & Güvenlik

- Yazıcı kamerası aynı anda **tek izleyici** kabul eder. Bambu Studio'da canlı görüntü açıkken bağlantı kurulamazsa Studio'yu kapatın.
- Varsayılan olarak sunucu yalnızca `127.0.0.1` (bu bilgisayar) üzerinde dinler. `--bind 0.0.0.0` kullanıldığında ayar uç noktaları (`/api/config`, `/api/detect`) yine yalnızca yerel bilgisayardan kabul edilir, ancak yayın aynı ağdaki cihazlara açılır.
- `config.json` dosyanız yazıcınızın erişim kodunu içerir; kimseyle paylaşmayın.

## Modüler Mimari

```text
bambu_cam.py              # Masaüstü ve CLI giriş noktası
bambucam/
├── __init__.py           # Sürüm ve kaynak yolları (kaynak / frozen .exe uyumlu)
├── config.py             # config.json okuma/yazma + BambuStudio.conf salt okunur tespiti
├── protocol.py           # Bambu P1/A1 TLS (port 6000) kamera protokolü
├── camera.py             # FrameStore, CameraThread ve canlı CameraManager
├── server.py             # Yerel HTTP sunucusu, REST API, CSRF/CSP koruması ve MJPEG akışı
├── desktop.py            # Windows WebView2 yerel masaüstü penceresi (CMD'siz)
└── web/
    ├── index.html        # Arayüz şablonu
    ├── style.css         # Koyu tema stilleri ve mikro-etkileşimler
    └── app.js            # Canlı durum, döndürme, tam ekran ve Kurulum/Ayarlar modalı
```

## Kaynak Koddan `.exe` Derleme

```bat
pip install -r requirements-build.txt
pyinstaller --onefile --noconsole --name BambuCam --paths . --add-data "bambucam/web;bambucam/web" --collect-all webview bambu_cam.py
```

Çıktı: `dist\BambuCam.exe`

## Lisans

[MIT](LICENSE)
