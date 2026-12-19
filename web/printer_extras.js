// Moduler Canli Telemetri OSD, Bambu Tarzi Yazici Kontrolu (MQTT),
// Thumbnail Kartli SD Timelapse Galerisi & Modern SD Dosya Yoneticisi (FTPS)
window.BambuPrinterExtras = (function () {
  const $ = (id) => document.getElementById(id);

  let flags = {
    telemetryOsd: true,
    printerControls: false,
    sdCard: true,
  };
  let lightOn = false;
  let speedLevel = 2;
  let stopArmed = false;
  let stopArmTimer = null;
  let currentSdDir = "/timelapse";
  let currentSdItems = [];
  let currentSdThumbMap = new Map();
  let sdViewMode = "grid"; // Sadece /timelapse icinde gecerli ("grid" | "list")
  let sdRenderLimit = 16;
  let tlRenderLimit = 16;
  let tlVideosCache = [];
  let tlThumbMapCache = new Map();
  let dlPollTimer = null;
  let curLang = "en";
  let hooks = null;

  const EXTRAS_I18N = {
    tr: {
      sdTitle: "SD / Hafıza Kartı",
      tlTitle: "SD Timelapse Galerisi",
      folderBtn: "📂 Klasör",
      refresh: "Yenile",
      cards: "⊞ Kartlar",
      list: "☰ Liste",
      up: "⬆ Üst",
      root: "💾 Kök",
      searchPh: "Dosya ara...",
      colName: "Ad",
      colSize: "Boyut",
      colDate: "Tarih",
      colAct: "İşlem",
      dirLbl: "Klasör",
      openBtn: "Aç →",
      watchBtn: "▶ İzle",
      dlBtn: "İndir",
      delBtn: "Sil",
      confirmDel: "Emin misin?",
      reading: "Okunuyor...",
      loadingTl: "SD karttan timelapse videoları yükleniyor...",
      errTl: "Timelapse klasörü okunamadı.",
      errSd: "SD kart okunamadı.",
      secExtras: "Yazıcı Özellikleri (MQTT & FTPS)",
      lblOsd: "Canlı Telemetri & Kabin Işığı (MQTT 8883)",
      descOsd: "Sol üstte sıcaklık/baskı durumu ve alt barda tek tık kabin ışığı (L) açar. LAN modu gerektirmez.",
      lblCtrl: "Gelişmiş Yazıcı Kontrolleri (Eksen, Sıcaklık, Fan)",
      descCtrl: "Yalnızca LAN + Geliştirici Modu (veya FW ≤ 01.07) ile çalışır; aksi halde yazıcı ekranında güvenlik uyarısı çıkar.",
      lblSd: "SD / Hafıza Kartı Yöneticisi (FTPS 990)",
      descSd: "Yazıcı SD kartındaki timelapse ve 3MF dosyalarını görüntüleyip indirmenizi sağlar.",
      scLight: "Kabin Işığı (Aç / Kapat)",
      scSd: "SD Kart Yöneticisi",
      scTl: "SD Timelapse Galerisi",
      scCtrl: "Yazıcı Kontrol HUD",
      items: "öğe",
      videos: "video",
      moreItems: "Daha Fazla Göster",
      noMatch: "Aramayla eşleşen dosya yok.",
      emptyDir: "Bu klasörde dosya yok.",
      emptyTl: "SD karttaki /timelapse klasöründe henüz video yok.",
      downloading: "İndiriliyor:",
      opening: "Açılıyor...",
      cachedOpen: "Zaten indirilmiş — sistemde açıldı:",
      cachedDl: "Zaten indirilmiş:",
      doneOpen: "İndirildi ve sistemde açıldı:",
      doneDl: "İndirildi:",
      lightOn: "Kabin ışığı açıldı.",
      lightOff: "Kabin ışığı kapatıldı.",
      tipLight: "Kabin Işığı (L)",
      tipCtrl: "Yazıcı Kontrolleri",
      tipTl: "SD Timelapse Galerisi",
      tipSd: "SD / Hafıza Kartı (FTPS)",
    },
    en: {
      sdTitle: "SD / Memory Card",
      tlTitle: "SD Timelapse Gallery",
      folderBtn: "📂 Folder",
      refresh: "Refresh",
      cards: "⊞ Cards",
      list: "☰ List",
      up: "⬆ Up",
      root: "💾 Root",
      searchPh: "Search files...",
      colName: "Name",
      colSize: "Size",
      colDate: "Date",
      colAct: "Actions",
      dirLbl: "Folder",
      openBtn: "Open →",
      watchBtn: "▶ Watch",
      dlBtn: "Download",
      delBtn: "Delete",
      confirmDel: "Sure?",
      reading: "Loading...",
      loadingTl: "Loading timelapse videos from SD card...",
      errTl: "Could not read /timelapse folder.",
      errSd: "Could not read SD card.",
      secExtras: "Printer Features (MQTT & FTPS)",
      lblOsd: "Live Telemetry & Chamber Light (MQTT 8883)",
      descOsd: "Shows temps/progress next to LIVE and 1-click chamber light (L). No LAN-Only mode needed.",
      lblCtrl: "Advanced Printer Controls (Axis, Temps, Fan)",
      descCtrl: "Requires LAN + Developer Mode (or FW ≤ 01.07); otherwise printer shows a security warning.",
      lblSd: "SD / Memory Card Manager (FTPS 990)",
      descSd: "Browse, preview and download timelapses and 3MF files from your printer's SD card.",
      scLight: "Chamber Light (On / Off)",
      scSd: "SD Card Manager",
      scTl: "SD Timelapse Gallery",
      scCtrl: "Printer Control HUD",
      items: "items",
      videos: "videos",
      moreItems: "Show More",
      noMatch: "No matching files.",
      emptyDir: "This folder is empty.",
      emptyTl: "No videos in /timelapse on SD card yet.",
      downloading: "Downloading:",
      opening: "Opening...",
      cachedOpen: "Already downloaded — opened:",
      cachedDl: "Already downloaded:",
      doneOpen: "Downloaded & opened:",
      doneDl: "Downloaded:",
      lightOn: "Chamber light turned ON.",
      lightOff: "Chamber light turned OFF.",
      tipLight: "Chamber Light (L)",
      tipCtrl: "Printer Controls",
      tipTl: "SD Timelapse Gallery",
      tipSd: "SD / Memory Card (FTPS)",
    },
    de: {
      sdTitle: "SD-Karte",
      tlTitle: "SD-Timelapse-Galerie",
      folderBtn: "📂 Ordner",
      refresh: "Aktualisieren",
      cards: "⊞ Karten",
      list: "☰ Liste",
      up: "⬆ Hoch",
      root: "💾 Stamm",
      searchPh: "Dateien suchen...",
      colName: "Name",
      colSize: "Größe",
      colDate: "Datum",
      colAct: "Aktion",
      dirLbl: "Ordner",
      openBtn: "Öffnen →",
      watchBtn: "▶ Ansehen",
      dlBtn: "Laden",
      delBtn: "Löschen",
      confirmDel: "Sicher?",
      reading: "Laden...",
      loadingTl: "Timelapse-Videos von SD-Karte werden geladen...",
      errTl: "/timelapse konnte nicht gelesen werden.",
      errSd: "SD-Karte konnte nicht gelesen werden.",
      secExtras: "Druckerfunktionen (MQTT & FTPS)",
      lblOsd: "Live-Telemetrie & Kammerlicht (MQTT 8883)",
      descOsd: "Zeigt Temperaturen/Fortschritt und 1-Klick-Licht (L). Kein LAN-Only-Modus nötig.",
      lblCtrl: "Erweiterte Steuerung (Achsen, Temp., Lüfter)",
      descCtrl: "Erfordert LAN + Entwicklermodus (oder FW ≤ 01.07).",
      lblSd: "SD-Karten-Manager (FTPS 990)",
      descSd: "Timelapse-Videos und 3MF-Dateien von der SD-Karte durchsuchen und laden.",
      scLight: "Kammerlicht (An / Aus)",
      scSd: "SD-Karten-Manager",
      scTl: "SD-Timelapse-Galerie",
      scCtrl: "Druckersteuerung HUD",
      items: "Einträge",
      videos: "Videos",
      moreItems: "Mehr anzeigen",
      noMatch: "Keine passenden Dateien.",
      emptyDir: "Dieser Ordner ist leer.",
      emptyTl: "Noch keine Videos in /timelapse.",
      downloading: "Herunterladen:",
      opening: "Öffnen...",
      cachedOpen: "Bereits geladen — geöffnet:",
      cachedDl: "Bereits geladen:",
      doneOpen: "Geladen & geöffnet:",
      doneDl: "Heruntergeladen:",
      lightOn: "Kammerlicht AN.",
      lightOff: "Kammerlicht AUS.",
      tipLight: "Kammerlicht (L)",
      tipCtrl: "Druckersteuerung",
      tipTl: "SD-Timelapse-Galerie",
      tipSd: "SD-Karte (FTPS)",
    },
    es: {
      sdTitle: "Tarjeta SD",
      tlTitle: "Galería Timelapse SD",
      folderBtn: "📂 Carpeta",
      refresh: "Actualizar",
      cards: "⊞ Tarjetas",
      list: "☰ Lista",
      up: "⬆ Subir",
      root: "💾 Raíz",
      searchPh: "Buscar archivos...",
      colName: "Nombre",
      colSize: "Tamaño",
      colDate: "Fecha",
      colAct: "Acción",
      dirLbl: "Carpeta",
      openBtn: "Abrir →",
      watchBtn: "▶ Ver",
      dlBtn: "Descargar",
      delBtn: "Borrar",
      confirmDel: "¿Seguro?",
      reading: "Cargando...",
      loadingTl: "Cargando videos timelapse de la tarjeta SD...",
      errTl: "No se pudo leer /timelapse.",
      errSd: "No se pudo leer la tarjeta SD.",
      secExtras: "Funciones de Impresora (MQTT y FTPS)",
      lblOsd: "Telemetría en Vivo y Luz (MQTT 8883)",
      descOsd: "Muestra temperaturas/progreso y luz en 1 clic (L). No requiere modo LAN-Only.",
      lblCtrl: "Controles Avanzados (Ejes, Temp., Ventilador)",
      descCtrl: "Requiere modo LAN + Desarrollador (o FW ≤ 01.07).",
      lblSd: "Gestor de Tarjeta SD (FTPS 990)",
      descSd: "Explora y descarga timelapses y archivos 3MF desde la tarjeta SD.",
      scLight: "Luz de cámara (Enc / Apag)",
      scSd: "Gestor de Tarjeta SD",
      scTl: "Galería Timelapse SD",
      scCtrl: "Panel de Control HUD",
      items: "elementos",
      videos: "videos",
      moreItems: "Mostrar más",
      noMatch: "Sin coincidencias.",
      emptyDir: "Esta carpeta está vacía.",
      emptyTl: "No hay videos en /timelapse.",
      downloading: "Descargando:",
      opening: "Abriendo...",
      cachedOpen: "Ya descargado — abierto:",
      cachedDl: "Ya descargado:",
      doneOpen: "Descargado y abierto:",
      doneDl: "Descargado:",
      lightOn: "Luz de cámara ENCENDIDA.",
      lightOff: "Luz de cámara APAGADA.",
      tipLight: "Luz de cámara (L)",
      tipCtrl: "Controles de impresora",
      tipTl: "Galería Timelapse SD",
      tipSd: "Tarjeta SD (FTPS)",
    },
    fr: {
      sdTitle: "Carte SD",
      tlTitle: "Galerie Timelapse SD",
      folderBtn: "📂 Dossier",
      refresh: "Actualiser",
      cards: "⊞ Cartes",
      list: "☰ Liste",
      up: "⬆ Parent",
      root: "💾 Racine",
      searchPh: "Rechercher...",
      colName: "Nom",
      colSize: "Taille",
      colDate: "Date",
      colAct: "Action",
      dirLbl: "Dossier",
      openBtn: "Ouvrir →",
      watchBtn: "▶ Lire",
      dlBtn: "Télécharger",
      delBtn: "Supprimer",
      confirmDel: "Sûr ?",
      reading: "Chargement...",
      loadingTl: "Chargement des vidéos timelapse depuis la carte SD...",
      errTl: "Impossible de lire /timelapse.",
      errSd: "Impossible de lire la carte SD.",
      secExtras: "Fonctions Imprimante (MQTT & FTPS)",
      lblOsd: "Télémétrie en Direct & Lumière (MQTT 8883)",
      descOsd: "Affiche températures/progrès et lumière en 1 clic (L). Sans mode LAN-Only.",
      lblCtrl: "Contrôles Avancés (Axes, Temp., Ventilateur)",
      descCtrl: "Nécessite LAN + Mode Développeur (ou FW ≤ 01.07).",
      lblSd: "Gestionnaire Carte SD (FTPS 990)",
      descSd: "Parcourez et téléchargez vos timelapses et fichiers 3MF depuis la carte SD.",
      scLight: "Lumière (Allumer / Éteindre)",
      scSd: "Gestionnaire Carte SD",
      scTl: "Galerie Timelapse SD",
      scCtrl: "Contrôles HUD",
      items: "éléments",
      videos: "vidéos",
      moreItems: "Afficher plus",
      noMatch: "Aucun fichier trouvé.",
      emptyDir: "Ce dossier est vide.",
      emptyTl: "Aucune vidéo dans /timelapse.",
      downloading: "Téléchargement :",
      opening: "Ouverture...",
      cachedOpen: "Déjà téléchargé — ouvert :",
      cachedDl: "Déjà téléchargé :",
      doneOpen: "Téléchargé et ouvert :",
      doneDl: "Téléchargé :",
      lightOn: "Lumière ALLUMÉE.",
      lightOff: "Lumière ÉTEINTE.",
      tipLight: "Lumière (L)",
      tipCtrl: "Contrôles imprimante",
      tipTl: "Galerie Timelapse SD",
      tipSd: "Carte SD (FTPS)",
    },
    ru: {
      sdTitle: "SD-карта",
      tlTitle: "Галерея Таймлапсов SD",
      folderBtn: "📂 Папка",
      refresh: "Обновить",
      cards: "⊞ Карточки",
      list: "☰ Список",
      up: "⬆ Вверх",
      root: "💾 Корень",
      searchPh: "Поиск файлов...",
      colName: "Имя",
      colSize: "Размер",
      colDate: "Дата",
      colAct: "Действие",
      dirLbl: "Папка",
      openBtn: "Открыть →",
      watchBtn: "▶ Смотреть",
      dlBtn: "Скачать",
      delBtn: "Удалить",
      confirmDel: "Точно?",
      reading: "Загрузка...",
      loadingTl: "Загрузка таймлапсов с SD-карты...",
      errTl: "Не удалось прочитать /timelapse.",
      errSd: "Не удалось прочитать SD-карту.",
      secExtras: "Функции Принтера (MQTT и FTPS)",
      lblOsd: "Телеметрия и Подсветка (MQTT 8883)",
      descOsd: "Показывает температуры/прогресс и свет в 1 клик (L). Без режима LAN-Only.",
      lblCtrl: "Расширенное Управление (Оси, Темп., Кулер)",
      descCtrl: "Требуется LAN + Режим разработчика (или FW ≤ 01.07).",
      lblSd: "Менеджер SD-карты (FTPS 990)",
      descSd: "Просмотр и загрузка таймлапсов и 3MF-файлов с SD-карты принтера.",
      scLight: "Подсветка (Вкл / Выкл)",
      scSd: "Менеджер SD-карты",
      scTl: "Галерея Таймлапсов SD",
      scCtrl: "Панель Управления HUD",
      items: "элементов",
      videos: "видео",
      moreItems: "Показать ещё",
      noMatch: "Файлы не найдены.",
      emptyDir: "Папка пуста.",
      emptyTl: "В /timelapse пока нет видео.",
      downloading: "Загрузка:",
      opening: "Открытие...",
      cachedOpen: "Уже скачано — открыто:",
      cachedDl: "Уже скачано:",
      doneOpen: "Скачано и открыто:",
      doneDl: "Скачано:",
      lightOn: "Подсветка ВКЛ.",
      lightOff: "Подсветка ВЫКЛ.",
      tipLight: "Подсветка (L)",
      tipCtrl: "Управление принтером",
      tipTl: "Галерея Таймлапсов SD",
      tipSd: "SD-карта (FTPS)",
    },
  };

  function tr(key) {
    const dict = EXTRAS_I18N[curLang] || EXTRAS_I18N.en;
    return dict[key] || EXTRAS_I18N.en[key] || key;
  }

  function applyLanguage(langCode) {
    curLang = EXTRAS_I18N[langCode] ? langCode : "en";
    const sdTitleEl = document.querySelector("#sdBackdrop .modal-header h2");
    if (sdTitleEl) sdTitleEl.textContent = tr("sdTitle");
    const tlTitleEl = document.querySelector("#tlBackdrop .modal-header h2");
    if (tlTitleEl) tlTitleEl.textContent = tr("tlTitle");
    if ($("btnSdOpenFolder")) $("btnSdOpenFolder").textContent = tr("folderBtn");
    if ($("btnTlOpenFolder")) $("btnTlOpenFolder").textContent = tr("folderBtn");
    if ($("btnSdRefresh")) $("btnSdRefresh").textContent = tr("refresh");
    if ($("btnTlRefresh")) $("btnTlRefresh").textContent = tr("refresh");
    if ($("btnSdUp")) $("btnSdUp").textContent = tr("up");
    const rootBtn = document.querySelector('[data-sd-dir="/"]');
    if (rootBtn) rootBtn.textContent = tr("root");
    if ($("sdSearch")) $("sdSearch").placeholder = tr("searchPh");
    if ($("btnLight")) $("btnLight").title = tr("tipLight");
    if ($("btnControls")) $("btnControls").title = tr("tipCtrl");
    if ($("btnSdTimelapse")) $("btnSdTimelapse").title = tr("tipTl");
    if ($("btnSdCard")) $("btnSdCard").title = tr("tipSd");
    if ($("lblPrinterExtras")) $("lblPrinterExtras").textContent = tr("secExtras");
    if ($("lblTelemetryOsd")) $("lblTelemetryOsd").textContent = tr("lblOsd");
    if ($("descTelemetryOsd")) $("descTelemetryOsd").textContent = tr("descOsd");
    if ($("lblPrinterCtrl")) $("lblPrinterCtrl").textContent = tr("lblCtrl");
    if ($("descPrinterCtrl")) $("descPrinterCtrl").textContent = tr("descCtrl");
    if ($("lblSdCard")) $("lblSdCard").textContent = tr("lblSd");
    if ($("descSdCard")) $("descSdCard").textContent = tr("descSd");
    if ($("scLblLight")) $("scLblLight").textContent = tr("scLight");
    if ($("scLblSd")) $("scLblSd").textContent = tr("scSd");
    if ($("scLblTl")) $("scLblTl").textContent = tr("scTl");
    if ($("scLblCtrl")) $("scLblCtrl").textContent = tr("scCtrl");
    updateViewToggleBtn(effectiveSdView());
    if (currentSdItems.length) renderSdItems();
    if (tlVideosCache.length) renderTimelapseGallery();
  }

  function isTimelapseDir(dir) {
    const clean = (dir || "").replace(/\/+$/, "");
    return clean === "/timelapse" || clean.startsWith("/timelapse/");
  }

  const SPEED_PCT = { 1: "50%", 2: "100%", 3: "124%", 4: "166%" };

  async function postJson(url, payload) {
    const res = await fetch(url, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-BambuCam-UI": "1",
      },
      body: JSON.stringify(payload || {}),
    });
    const data = await res.json().catch(() => ({}));
    return { ok: res.ok && data.ok !== false, data };
  }

  function formatBytes(bytes) {
    if (!bytes) return "0 B";
    if (bytes >= 1024 * 1024 * 1024) return (bytes / (1024 * 1024 * 1024)).toFixed(2) + " GB";
    if (bytes >= 1024 * 1024) return (bytes / (1024 * 1024)).toFixed(1) + " MB";
    if (bytes >= 1024) return (bytes / 1024).toFixed(0) + " KB";
    return bytes + " B";
  }

  function formatEta(min) {
    if (!min) return "";
    const h = Math.floor(min / 60);
    const m = min % 60;
    return h > 0 ? h + "s " + m + "dk" : m + " dk";
  }

  function fileIconSvg(item) {
    if (item.is_dir) {
      return '<span class="sd-ico ico-dir"><svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg></span>';
    }
    const ext = (item.name.split(".").pop() || "").toUpperCase();
    if (ext === "MP4" || ext === "AVI" || ext === "MKV") {
      return '<span class="sd-ico ico-vid"><svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="2"/><polygon points="10 9 15 12 10 15 10 9" fill="currentColor"/></svg></span>';
    }
    if (ext === "3MF" || ext === "GCODE") {
      return '<span class="sd-ico ico-3mf"><svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/></svg></span>';
    }
    if (ext === "JPG" || ext === "JPEG" || ext === "PNG") {
      return '<span class="sd-ico ico-img"><svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><polyline points="21 15 16 10 5 21"/></svg></span>';
    }
    return '<span class="sd-ico ico-file"><svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg></span>';
  }

  function fileBadge(item) {
    if (item.is_dir) return { cls: "badge-dir", txt: "KLASÖR" };
    const ext = (item.name.split(".").pop() || "").toUpperCase();
    if (ext === "MP4" || ext === "AVI") return { cls: "badge-vid", txt: ext };
    if (ext === "3MF" || ext === "GCODE") return { cls: "badge-3mf", txt: ext };
    if (ext === "JPG" || ext === "JPEG" || ext === "PNG") return { cls: "badge-img", txt: ext };
    return { cls: "badge-file", txt: ext || "DOSYA" };
  }

  function syncFeatureFlags(next) {
    flags = {
      telemetryOsd: next.telemetryOsd !== false,
      printerControls: Boolean(next.printerControls),
      sdCard: next.sdCard !== false,
    };

    const osd = $("telemetryOsd");
    const btnLight = $("btnLight");
    const btnCtrl = $("btnControls");
    const btnSd = $("btnSdCard");
    const btnTl = $("btnSdTimelapse");

    if (osd && !flags.telemetryOsd) osd.classList.add("hidden");
    // Kabin isigi LAN modu olmadan calistigi icin telemetri veya kontrol acikken gorunur
    if (btnLight) btnLight.classList.toggle("hidden", !(flags.telemetryOsd || flags.printerControls));
    if (btnCtrl) btnCtrl.classList.toggle("hidden", !flags.printerControls);
    if (!flags.printerControls) closeCtrlModal();
    if (btnSd) btnSd.classList.toggle("hidden", !flags.sdCard);
    if (btnTl) btnTl.classList.toggle("hidden", !flags.sdCard);
    if (!flags.sdCard) {
      closeSdModal();
      closeTlModal();
    }

    if (flags.telemetryOsd || flags.printerControls) {
      pollTelemetry();
    }
  }

  async function pollTelemetry() {
    if (!flags.telemetryOsd && !flags.printerControls) return;
    try {
      const res = await fetch("/api/telemetry", { cache: "no-store" });
      if (!res.ok) return;
      const t = await res.json();
      lightOn = Boolean(t.chamber_light_on);
      if (t.speed_level >= 1 && t.speed_level <= 4) speedLevel = t.speed_level;

      const btnLight = $("btnLight");
      if (btnLight) btnLight.classList.toggle("active", lightOn);
      const btnCtrlLight = $("btnCtrlLight");
      if (btnCtrlLight) btnCtrlLight.classList.toggle("active", lightOn);
      const spdLbl = $("ctrlSpeedLbl");
      if (spdLbl) spdLbl.textContent = SPEED_PCT[speedLevel] || "100%";

      // Kontrol modali canli sicaklik ve MQTT durumu
      const mqttPill = $("ctrlMqttStatus");
      if (mqttPill) {
        mqttPill.textContent = t.connected ? "MQTT Bağlı" : (t.last_error || "MQTT Bağlanıyor...");
        mqttPill.className = "ctrl-mqtt-pill " + (t.connected ? "ok" : "err");
      }
      if ($("ctrlNozCur")) $("ctrlNozCur").textContent = t.connected ? Math.round(t.nozzle_temp || 0) : "--";
      if ($("ctrlNozTgt")) $("ctrlNozTgt").textContent = Math.round(t.nozzle_target || 0);
      if ($("ctrlBedCur")) $("ctrlBedCur").textContent = t.connected ? Math.round(t.bed_temp || 0) : "--";
      if ($("ctrlBedTgt")) $("ctrlBedTgt").textContent = Math.round(t.bed_target || 0);
      if ($("ctrlChmCur")) $("ctrlChmCur").textContent = t.chamber_temp > 0 ? Math.round(t.chamber_temp) : "--";
      if ($("ctrlFanCur")) $("ctrlFanCur").textContent = String(t.part_fan_pct || 0);

      // Video ustu OSD
      const osd = $("telemetryOsd");
      if (!osd) return;
      if (!flags.telemetryOsd || !t.connected) {
        osd.classList.add("hidden");
        return;
      }
      osd.classList.remove("hidden");

      const parts = [];
      if (t.gcode_state === "RUNNING" || t.gcode_state === "PAUSE") {
        parts.push(t.percent + "%");
        const eta = formatEta(t.remaining_min);
        if (eta) parts.push(eta);
        if (t.total_layer_num > 0) parts.push("L " + t.layer_num + "/" + t.total_layer_num);
      } else if (t.gcode_state) {
        parts.push(t.gcode_state);
      }

      const noz = Math.round(t.nozzle_temp || 0);
      const nozT = Math.round(t.nozzle_target || 0);
      const bed = Math.round(t.bed_temp || 0);
      const bedT = Math.round(t.bed_target || 0);
      parts.push("N " + noz + (nozT > 0 ? "/" + nozT : "") + "°C");
      parts.push("B " + bed + (bedT > 0 ? "/" + bedT : "") + "°C");
      if (t.part_fan_pct > 0) parts.push("Fan " + t.part_fan_pct + "%");

      $("osdText").textContent = parts.join(" · ");

      const amsWrap = $("osdAms");
      if (amsWrap) {
        amsWrap.innerHTML = "";
        (t.ams_trays || []).slice(0, 4).forEach((tr) => {
          const dot = document.createElement("span");
          dot.className = "ams-dot";
          dot.title = tr.material + (tr.remain >= 0 ? " (" + tr.remain + "%)" : "");
          const hex = /^#[0-9a-fA-F]{6}$/.test(tr.color) ? tr.color : "#cbd5e1";
          dot.innerHTML = '<svg viewBox="0 0 12 12" width="10" height="10"><circle cx="6" cy="6" r="5" fill="' + hex + '" stroke="#0f172a" stroke-width="1"/></svg>';
          amsWrap.appendChild(dot);
        });
      }
    } catch (_) {}
  }

  async function sendCmd(action, value, okMsg) {
    const { ok, data } = await postJson("/api/printer/command", { action, value });
    if (!ok) {
      if (hooks) hooks.showToast(data.error || "Komut gönderilemedi.", false);
      return false;
    }
    if (okMsg && hooks) hooks.showToast(okMsg, true);
    setTimeout(pollTelemetry, 350);
    return true;
  }

  function toggleLight() {
    if (!flags.telemetryOsd && !flags.printerControls) return;
    const nextAction = lightOn ? "light_off" : "light_on";
    sendCmd(nextAction, null, lightOn ? tr("lightOff") : tr("lightOn"));
  }

  function attachThumbZoom(el, src, caption) {
    if (!el || !src) return;
    const box = $("thumbZoom");
    const img = $("thumbZoomImg");
    const cap = $("thumbZoomCap");
    if (!box || !img) return;
    el.addEventListener("mouseenter", () => {
      img.src = src;
      if (cap) cap.textContent = caption || "";
      box.classList.remove("hidden");
    });
    el.addEventListener("mouseleave", () => {
      box.classList.add("hidden");
    });
  }

  function hideThumbZoom() {
    const box = $("thumbZoom");
    if (box) box.classList.add("hidden");
  }

  // =========================================================================
  // Canli Indirme Ilerleme Cubugu + Yerel Sistem Oynaticisinda Acma
  // =========================================================================
  function setDownloadBars(visible, nameText, statText, pct) {
    [
      { wrap: $("sdDlProgress"), name: $("sdDlName"), stat: $("sdDlStat"), meter: $("sdDlMeter") },
      { wrap: $("tlDlProgress"), name: $("tlDlName"), stat: $("tlDlStat"), meter: $("tlDlMeter") },
    ].forEach((b) => {
      if (!b.wrap) return;
      b.wrap.classList.toggle("hidden", !visible);
      if (visible) {
        if (b.name) b.name.textContent = nameText || "İndiriliyor...";
        if (b.stat) b.stat.textContent = statText || "";
        if (b.meter) b.meter.value = Math.max(0, Math.min(100, pct || 0));
      }
    });
  }

  function stopDownloadPolling() {
    if (dlPollTimer) {
      clearInterval(dlPollTimer);
      dlPollTimer = null;
    }
    setDownloadBars(false);
  }

  async function downloadSdItem(item, openAfter, triggerBtn) {
    hideThumbZoom();
    const origText = triggerBtn ? triggerBtn.textContent : "";
    if (triggerBtn) {
      triggerBtn.disabled = true;
      triggerBtn.textContent = openAfter ? tr("opening") : tr("downloading");
    }

    const res = await postJson("/api/sd/download", {
      path: item.path,
      size: item.size || 0,
      open: Boolean(openAfter),
    });

    if (!res.ok) {
      if (triggerBtn) {
        triggerBtn.disabled = false;
        triggerBtn.textContent = origText;
      }
      if (hooks) hooks.showToast(res.data.error || "İndirme başlatılamadı.", false);
      return;
    }

    // Zaten yerelde eksiksiz indirilmisse tekrar indirme!
    if (res.data.cached) {
      if (triggerBtn) {
        triggerBtn.disabled = false;
        triggerBtn.textContent = origText;
      }
      if (hooks) {
        const msg = openAfter
          ? tr("cachedOpen") + " " + res.data.filename
          : tr("cachedDl") + " sd_downloads/" + res.data.filename;
        hooks.showToast(msg, true);
      }
      return;
    }

    // Asenkron indirme basladi — 200ms aralikla gercek zamanli ilerlemeyi izle
    stopDownloadPolling();
    const fallbackTotal = item.size || 0;
    setDownloadBars(true, tr("downloading") + " " + item.name, "0 B / " + formatBytes(fallbackTotal) + " (0%)", 0);

    dlPollTimer = setInterval(async () => {
      try {
        const pRes = await fetch("/api/sd/download/progress", { cache: "no-store" });
        if (!pRes.ok) return;
        const p = await pRes.json();
        const total = p.total || fallbackTotal || 0;
        const pct = total > 0 ? Math.min(100, Math.round((p.downloaded / total) * 100)) : 50;
        const stat = total > 0
          ? formatBytes(p.downloaded) + " / " + formatBytes(total) + " (" + pct + "%)"
          : formatBytes(p.downloaded);
        setDownloadBars(true, tr("downloading") + " " + (p.filename || item.name), stat, pct);

        if (!p.active && p.done) {
          stopDownloadPolling();
          if (triggerBtn) {
            triggerBtn.disabled = false;
            triggerBtn.textContent = origText;
          }
          if (p.error) {
            if (hooks) hooks.showToast(p.error, false);
          } else if (hooks) {
            const msg = p.open_after
              ? tr("doneOpen") + " sd_downloads/" + p.filename
              : tr("doneDl") + " sd_downloads/" + p.filename;
            hooks.showToast(msg, true);
          }
        }
      } catch (_) {}
    }, 200);
  }

  // =========================================================================
  // Thumbnail Eslestirme Yardimcisi (video_xxx.mp4 <-> video_xxx.jpg / .png)
  // =========================================================================
  function buildThumbMap(items) {
    const map = new Map();
    (items || []).forEach((t) => {
      if (t.is_dir) return;
      const lower = t.name.toLowerCase();
      const base = lower.replace(/\.[^.]+$/, "");
      map.set(base, t.path);
      // foo.mp4.jpg gibi cift uzantili thumbnail'ler icin de eslestir
      const base2 = base.replace(/\.[^.]+$/, "");
      if (base2 && base2 !== base) map.set(base2, t.path);
    });
    return map;
  }

  function findThumbForItem(item, thumbMap) {
    if (item.is_dir) return null;
    if (/\.(jpg|jpeg|png|webp)$/i.test(item.name)) return item.path;
    const lower = item.name.toLowerCase();
    const base = lower.replace(/\.[^.]+$/, "");
    return thumbMap.get(base) || thumbMap.get(lower) || null;
  }

  // =========================================================================
  // SD Timelapse Galerisi (Thumbnail Kartlariyla)
  // =========================================================================
  async function loadTimelapseGallery() {
    const grid = $("tlGrid");
    const status = $("tlGalleryStatus");
    if (!grid) return;
    grid.innerHTML = "";
    status.textContent = tr("loadingTl");

    // ESP32 FTPS tek baglanti sever: once /timelapse, sonra /timelapse/thumbnail sirayla cek
    const vidRes = await postJson("/api/sd/list", { path: "/timelapse" });
    if (!vidRes.ok) {
      status.textContent = vidRes.data.error || tr("errTl");
      return;
    }

    const videos = (vidRes.data.items || [])
      .filter((i) => !i.is_dir && /\.(mp4|avi|mkv)$/i.test(i.name))
      .sort((a, b) => b.name.localeCompare(a.name));
    const hasThumbDir = (vidRes.data.items || []).some(
      (i) => i.is_dir && i.name.toLowerCase() === "thumbnail"
    );
    let thumbMap = new Map();
    if (hasThumbDir) {
      const thumbRes = await postJson("/api/sd/list", { path: "/timelapse/thumbnail" });
      if (thumbRes.ok) thumbMap = buildThumbMap(thumbRes.data.items);
    }

    tlVideosCache = videos;
    tlThumbMapCache = thumbMap;
    tlRenderLimit = 16;
    status.textContent = videos.length + " " + tr("videos");
    renderTimelapseGallery();
  }

  function renderTimelapseGallery() {
    const grid = $("tlGrid");
    if (!grid) return;
    grid.innerHTML = "";
    const videos = tlVideosCache;
    const thumbMap = tlThumbMapCache;
    if (!videos.length) {
      const empty = document.createElement("div");
      empty.className = "sd-empty";
      empty.textContent = tr("emptyTl");
      grid.appendChild(empty);
      return;
    }

    videos.slice(0, tlRenderLimit).forEach((vid) => {
      const thumbPath = findThumbForItem(vid, thumbMap);

      const card = document.createElement("div");
      card.className = "tl-card";

      const thumbWrap = document.createElement("div");
      thumbWrap.className = "tl-thumb";
      if (thumbPath) {
        const src = "/api/sd/thumb?path=" + encodeURIComponent(thumbPath);
        const img = document.createElement("img");
        img.loading = "lazy";
        img.alt = vid.name;
        img.src = src;
        thumbWrap.appendChild(img);
        attachThumbZoom(thumbWrap, src, vid.name);
      } else {
        thumbWrap.innerHTML = '<svg viewBox="0 0 24 24" width="32" height="32" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="2" y="4" width="20" height="16" rx="2"/><polygon points="10 9 15 12 10 15 10 9" fill="currentColor"/></svg>';
      }
      const sizeBadge = document.createElement("span");
      sizeBadge.className = "tl-size-badge";
      sizeBadge.textContent = formatBytes(vid.size);
      thumbWrap.appendChild(sizeBadge);

      const body = document.createElement("div");
      body.className = "tl-card-body";
      const title = document.createElement("div");
      title.className = "tl-card-title";
      title.title = vid.name;
      title.textContent = vid.name;
      const date = document.createElement("div");
      date.className = "tl-card-date";
      date.textContent = vid.modified;

      const acts = document.createElement("div");
      acts.className = "tl-card-acts";

      const playBtn = document.createElement("button");
      playBtn.type = "button";
      playBtn.className = "btn sm primary";
      playBtn.textContent = tr("watchBtn");
      playBtn.addEventListener("click", () => downloadSdItem(vid, true, playBtn));
      thumbWrap.classList.add("clickable");
      thumbWrap.addEventListener("click", () => downloadSdItem(vid, true, playBtn));

      const dlBtn = document.createElement("button");
      dlBtn.type = "button";
      dlBtn.className = "btn sm";
      dlBtn.textContent = tr("dlBtn");
      dlBtn.addEventListener("click", () => downloadSdItem(vid, false, dlBtn));

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn sm danger";
      delBtn.textContent = tr("delBtn");
      delBtn.addEventListener("click", async () => {
        if (delBtn.getAttribute("data-armed") !== "1") {
          delBtn.setAttribute("data-armed", "1");
          delBtn.textContent = tr("confirmDel");
          setTimeout(() => {
            delBtn.removeAttribute("data-armed");
            delBtn.textContent = tr("delBtn");
          }, 3500);
          return;
        }
        delBtn.disabled = true;
        const res = await postJson("/api/sd/delete", { path: vid.path });
        if (res.ok) {
          if (hooks) hooks.showToast(vid.name, true);
          loadTimelapseGallery();
        } else {
          delBtn.disabled = false;
          delBtn.textContent = tr("delBtn");
          if (hooks) hooks.showToast(res.data.error || "Error", false);
        }
      });

      acts.appendChild(playBtn);
      acts.appendChild(dlBtn);
      acts.appendChild(delBtn);
      body.appendChild(title);
      body.appendChild(date);
      body.appendChild(acts);
      card.appendChild(thumbWrap);
      card.appendChild(body);
      grid.appendChild(card);
    });

    if (videos.length > tlRenderLimit) {
      const moreWrap = document.createElement("div");
      moreWrap.className = "sd-more-wrap";
      const moreBtn = document.createElement("button");
      moreBtn.type = "button";
      moreBtn.className = "btn sm";
      moreBtn.textContent = tr("moreItems") + " (+" + (videos.length - tlRenderLimit) + ")";
      moreBtn.addEventListener("click", () => {
        tlRenderLimit += 16;
        renderTimelapseGallery();
      });
      moreWrap.appendChild(moreBtn);
      grid.appendChild(moreWrap);
    }
  }

  // =========================================================================
  // Modern SD Kart Dosya Yoneticisi (Gorsel Kartlar + Tiklanabilir Breadcrumb)
  // =========================================================================
  function renderBreadcrumbs(dir) {
    const wrap = $("sdBreadcrumb");
    if (!wrap) return;
    wrap.innerHTML = "";
    const clean = (dir || "/").replace(/\/+$/, "") || "/";
    const parts = clean === "/" ? [] : clean.split("/").filter(Boolean);

    const rootBtn = document.createElement("button");
    rootBtn.type = "button";
    rootBtn.className = "sd-crumb" + (parts.length === 0 ? " active" : "");
    rootBtn.textContent = "💾 SD";
    rootBtn.addEventListener("click", () => loadSdDir("/"));
    wrap.appendChild(rootBtn);

    let acc = "";
    parts.forEach((p, idx) => {
      acc += "/" + p;
      const target = acc;
      const sep = document.createElement("span");
      sep.className = "sd-crumb-sep";
      sep.textContent = "/";
      wrap.appendChild(sep);

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "sd-crumb" + (idx === parts.length - 1 ? " active" : "");
      btn.textContent = p;
      btn.addEventListener("click", () => loadSdDir(target));
      wrap.appendChild(btn);
    });

    const upBtn = $("btnSdUp");
    if (upBtn) upBtn.disabled = clean === "/";
  }

  function effectiveSdView() {
    // Kart (thumbnail) gorunumu SADECE /timelapse klasorunde aktif olsun
    if (!isTimelapseDir(currentSdDir)) return "list";
    return sdViewMode === "list" ? "list" : "grid";
  }

  function updateViewToggleBtn(mode) {
    const btn = $("btnSdViewToggle");
    if (!btn) return;
    const inTl = isTimelapseDir(currentSdDir);
    btn.classList.toggle("hidden", !inTl);
    btn.textContent = mode === "grid" ? tr("list") : tr("cards");
  }

  function makeSdActionButtons(item) {
    const acts = document.createElement("div");
    acts.className = "sd-acts";
    if (item.is_dir) {
      const openBtn = document.createElement("button");
      openBtn.type = "button";
      openBtn.className = "btn sm";
      openBtn.textContent = tr("openBtn");
      openBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        loadSdDir(item.path);
      });
      acts.appendChild(openBtn);
      return acts;
    }

    const isVideo = /\.(avi|mp4|mkv)$/i.test(item.name);
    if (isVideo) {
      const playBtn = document.createElement("button");
      playBtn.type = "button";
      playBtn.className = "btn sm primary";
      playBtn.textContent = tr("watchBtn");
      playBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        downloadSdItem(item, true, playBtn);
      });
      acts.appendChild(playBtn);
    }

    const dlBtn = document.createElement("button");
    dlBtn.type = "button";
    dlBtn.className = isVideo ? "btn sm" : "btn sm primary";
    dlBtn.textContent = tr("dlBtn");
    dlBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      downloadSdItem(item, false, dlBtn);
    });

    const delBtn = document.createElement("button");
    delBtn.type = "button";
    delBtn.className = "btn sm danger";
    delBtn.textContent = tr("delBtn");
    delBtn.addEventListener("click", async (e) => {
      e.stopPropagation();
      if (delBtn.getAttribute("data-armed") !== "1") {
        delBtn.setAttribute("data-armed", "1");
        delBtn.textContent = tr("confirmDel");
        setTimeout(() => {
          delBtn.removeAttribute("data-armed");
          delBtn.textContent = tr("delBtn");
        }, 3500);
        return;
      }
      delBtn.disabled = true;
      const res = await postJson("/api/sd/delete", { path: item.path });
      if (res.ok) {
        if (hooks) hooks.showToast(item.name, true);
        loadSdDir(currentSdDir);
      } else {
        delBtn.disabled = false;
        delBtn.textContent = tr("delBtn");
        if (hooks) hooks.showToast(res.data.error || "Error", false);
      }
    });

    acts.appendChild(dlBtn);
    acts.appendChild(delBtn);
    return acts;
  }

  function renderSdItems() {
    const listEl = $("sdList");
    if (!listEl) return;
    listEl.innerHTML = "";
    const q = ($("sdSearch") ? $("sdSearch").value : "").trim().toLowerCase();
    // Thumbnail klasoru zaten videolarla otomatik eslestirildiyse liste kalabaligini gizle (arama yoksa)
    const filtered = currentSdItems.filter((i) => {
      if (q && !i.name.toLowerCase().includes(q)) return false;
      if (!q && currentSdThumbMap.size > 0 && i.is_dir && i.name.toLowerCase() === "thumbnail") {
        return false;
      }
      return true;
    });

    const mode = effectiveSdView();
    updateViewToggleBtn(mode);
    listEl.className = mode === "grid" ? "sd-list sd-grid" : "sd-list";

    if (!filtered.length) {
      const empty = document.createElement("div");
      empty.className = "sd-empty";
      empty.textContent = q ? tr("noMatch") : tr("emptyDir");
      listEl.appendChild(empty);
      return;
    }

    const visibleItems = mode === "grid" ? filtered.slice(0, sdRenderLimit) : filtered;
    const hasRowThumbs = mode === "list" && visibleItems.some((it) => Boolean(findThumbForItem(it, currentSdThumbMap)));
    if (mode === "list") {
      const hdr = document.createElement("div");
      hdr.className = "sd-table-head" + (hasRowThumbs ? " with-thumb" : "");
      hdr.innerHTML =
        "<span></span><span>" + tr("colName") +
        '</span><span class="sd-col-r">' + tr("colSize") +
        '</span><span class="sd-col-r">' + tr("colDate") +
        '</span><span class="sd-col-r">' + tr("colAct") + "</span>";
      listEl.appendChild(hdr);
    }

    visibleItems.forEach((item) => {
      const thumbPath = findThumbForItem(item, currentSdThumbMap);

      if (mode === "grid") {
        const card = document.createElement("div");
        card.className = "sd-card" + (item.is_dir ? " is-dir" : "");
        if (item.is_dir) {
          card.addEventListener("click", () => loadSdDir(item.path));
        }

        const media = document.createElement("div");
        media.className = "sd-card-thumb";
        if (thumbPath) {
          const src = "/api/sd/thumb?path=" + encodeURIComponent(thumbPath);
          const img = document.createElement("img");
          img.loading = "lazy";
          img.alt = item.name;
          img.src = src;
          media.appendChild(img);
          attachThumbZoom(media, src, item.name);
          if (/\.(avi|mp4|mkv)$/i.test(item.name)) {
            media.classList.add("clickable");
            media.addEventListener("click", () => downloadSdItem(item, true, null));
          }
        } else if (item.is_dir) {
          media.innerHTML = '<svg viewBox="0 0 24 24" width="32" height="32" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>';
        } else {
          media.innerHTML = '<svg viewBox="0 0 24 24" width="30" height="30" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>';
        }

        const badgeInfo = fileBadge(item);
        const typeTag = document.createElement("span");
        typeTag.className = "sd-card-tag " + badgeInfo.cls;
        typeTag.textContent = item.is_dir ? "KLASÖR" : formatBytes(item.size);
        media.appendChild(typeTag);

        const body = document.createElement("div");
        body.className = "sd-card-body";
        const title = document.createElement("div");
        title.className = "tl-card-title";
        title.title = item.name;
        title.textContent = item.name;
        const date = document.createElement("div");
        date.className = "tl-card-date";
        date.textContent = item.modified;

        body.appendChild(title);
        body.appendChild(date);
        body.appendChild(makeSdActionButtons(item));
        card.appendChild(media);
        card.appendChild(body);
        listEl.appendChild(card);
        return;
      }

      // Modern Explorer Tarzi Tablo Liste Gorunumu
      const row = document.createElement("div");
      row.className = "sd-row" + (hasRowThumbs ? " with-thumb" : "") + (item.is_dir ? " clickable" : "");
      if (item.is_dir) {
        row.addEventListener("click", () => loadSdDir(item.path));
      }

      const lead = document.createElement("div");
      lead.className = "sd-lead";
      if (thumbPath) {
        const src = "/api/sd/thumb?path=" + encodeURIComponent(thumbPath);
        const mini = document.createElement("img");
        mini.className = "sd-row-thumb";
        mini.loading = "lazy";
        mini.alt = "";
        mini.src = src;
        attachThumbZoom(mini, src, item.name);
        lead.appendChild(mini);
      } else {
        lead.innerHTML = fileIconSvg(item);
      }

      const nameCell = document.createElement("div");
      nameCell.className = "sd-name";
      nameCell.textContent = item.name;
      nameCell.title = item.path;

      const sizeCell = document.createElement("div");
      sizeCell.className = "sd-cell sd-col-r";
      sizeCell.textContent = item.is_dir ? tr("dirLbl") : formatBytes(item.size);

      const dateCell = document.createElement("div");
      dateCell.className = "sd-cell sd-col-r";
      dateCell.textContent = item.modified;

      row.appendChild(lead);
      row.appendChild(nameCell);
      row.appendChild(sizeCell);
      row.appendChild(dateCell);
      row.appendChild(makeSdActionButtons(item));
      listEl.appendChild(row);
    });

    if (mode === "grid" && filtered.length > sdRenderLimit) {
      const moreWrap = document.createElement("div");
      moreWrap.className = "sd-more-wrap";
      const moreBtn = document.createElement("button");
      moreBtn.type = "button";
      moreBtn.className = "btn sm";
      moreBtn.textContent = tr("moreItems") + " (+" + (filtered.length - sdRenderLimit) + ")";
      moreBtn.addEventListener("click", () => {
        sdRenderLimit += 16;
        renderSdItems();
      });
      moreWrap.appendChild(moreBtn);
      listEl.appendChild(moreWrap);
    }
  }

  async function loadSdDir(dir) {
    currentSdDir = dir || "/timelapse";
    currentSdThumbMap = new Map();
    sdRenderLimit = 16;
    renderBreadcrumbs(currentSdDir);
    document.querySelectorAll("[data-sd-dir]").forEach((b) => {
      b.classList.toggle("active", b.getAttribute("data-sd-dir") === currentSdDir);
    });
    const statusEl = $("sdStatus");
    if (statusEl) statusEl.textContent = tr("reading");
    if ($("sdList")) $("sdList").innerHTML = "";

    const { ok, data } = await postJson("/api/sd/list", { path: currentSdDir });
    if (!ok) {
      if (statusEl) statusEl.textContent = data.error || tr("errSd");
      return;
    }
    currentSdItems = data.items || [];
    // Timelapse klasorunde en yeni videolar en ustte gorunsun
    if (isTimelapseDir(currentSdDir)) {
      currentSdItems.sort((a, b) => {
        if (a.is_dir !== b.is_dir) return a.is_dir ? -1 : 1;
        return b.name.localeCompare(a.name);
      });
    }

    // Klasor icinde "thumbnail" alt klasoru varsa videolarla otomatik eslestir
    const thumbSub = currentSdItems.find(
      (i) => i.is_dir && i.name.toLowerCase() === "thumbnail"
    );
    if (thumbSub) {
      const tRes = await postJson("/api/sd/list", { path: thumbSub.path });
      if (tRes.ok) {
        currentSdThumbMap = buildThumbMap(tRes.data.items);
      }
    }

    const visibleCount = currentSdThumbMap.size > 0
      ? currentSdItems.filter((i) => !(i.is_dir && i.name.toLowerCase() === "thumbnail")).length
      : currentSdItems.length;
    if (statusEl) statusEl.textContent = visibleCount + " " + tr("items");
    renderSdItems();
  }

  function closeCtrlModal() {
    const el = $("ctrlBackdrop");
    if (el) el.classList.add("hidden");
  }
  function closeSdModal() {
    hideThumbZoom();
    const el = $("sdBackdrop");
    if (el) el.classList.add("hidden");
  }
  function closeTlModal() {
    hideThumbZoom();
    const el = $("tlBackdrop");
    if (el) el.classList.add("hidden");
  }

  function openSdModal(dir) {
    if (!flags.sdCard) return;
    if ($("sdBackdrop")) {
      $("sdBackdrop").classList.remove("hidden");
      loadSdDir(dir || currentSdDir || "/timelapse");
    }
  }

  function openTlModal() {
    if (!flags.sdCard) return;
    if ($("tlBackdrop")) {
      $("tlBackdrop").classList.remove("hidden");
      loadTimelapseGallery();
    }
  }

  function toggleCtrlModal() {
    if (!flags.printerControls || !$("ctrlBackdrop")) return;
    const isHidden = $("ctrlBackdrop").classList.contains("hidden");
    $("ctrlBackdrop").classList.toggle("hidden", !isHidden);
    if (isHidden) sendCmd("pushall", null, null);
  }

  function init(callbacks) {
    hooks = callbacks;

    // Alt bar butonlari
    if ($("btnLight")) {
      $("btnLight").addEventListener("click", (e) => { e.stopPropagation(); toggleLight(); });
    }
    if ($("btnCtrlLight")) {
      $("btnCtrlLight").addEventListener("click", () => toggleLight());
    }
    if ($("btnCycleSpeed")) {
      $("btnCycleSpeed").addEventListener("click", () => {
        const next = (speedLevel % 4) + 1;
        sendCmd("speed", next, "Hız: " + SPEED_PCT[next]);
      });
    }

    // Yazici Kontrol HUD (toggle — kamera goruntusu acik kalir)
    if ($("btnControls") && $("ctrlBackdrop")) {
      $("btnControls").addEventListener("click", (e) => {
        e.stopPropagation();
        const isHidden = $("ctrlBackdrop").classList.contains("hidden");
        $("ctrlBackdrop").classList.toggle("hidden", !isHidden);
        if (isHidden) {
          sendCmd("pushall", null, null);
          pollTelemetry();
        }
      });
      $("ctrlBackdrop").addEventListener("click", (e) => e.stopPropagation());
    }
    if ($("btnCtrlClose")) $("btnCtrlClose").addEventListener("click", closeCtrlModal);

    // XY + Z + Home + Ekstruder
    if ($("btnHome")) {
      $("btnHome").addEventListener("click", () => sendCmd("home", null, "Home (G28) gönderildi."));
    }
    document.querySelectorAll("[data-move]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const [axis, valStr] = btn.getAttribute("data-move").split(":");
        const mm = Number(valStr);
        sendCmd("move_" + axis, mm, axis.toUpperCase() + " " + (mm > 0 ? "+" : "") + mm + " mm");
      });
    });
    if ($("btnExtRetract")) {
      $("btnExtRetract").addEventListener("click", () => sendCmd("extrude", -10, "Ekstrüder geri çekildi (-10mm)"));
    }
    if ($("btnExtPush")) {
      $("btnExtPush").addEventListener("click", () => sendCmd("extrude", 10, "Ekstrüder ileri itildi (+10mm)"));
    }

    // Sicaklik, Fan, Baski Duraklat/Devam/Durdur
    if ($("btnSetNozzle")) {
      $("btnSetNozzle").addEventListener("click", () => {
        const v = Number($("inpNozzleTemp").value) || 0;
        sendCmd("nozzle", v, "Nozul hedefi: " + v + "°C");
      });
    }
    if ($("btnSetBed")) {
      $("btnSetBed").addEventListener("click", () => {
        const v = Number($("inpBedTemp").value) || 0;
        sendCmd("bed", v, "Tabla hedefi: " + v + "°C");
      });
    }
    if ($("btnSetFan")) {
      $("btnSetFan").addEventListener("click", () => {
        const v = Number($("inpFanPct").value) || 0;
        sendCmd("fan", v, "Fan hızı: %" + v);
      });
    }
    if ($("btnPrintPause")) $("btnPrintPause").addEventListener("click", () => sendCmd("pause", null, "Baskı duraklatıldı."));
    if ($("btnPrintResume")) $("btnPrintResume").addEventListener("click", () => sendCmd("resume", null, "Baskı devam ettirildi."));
    if ($("btnPrintStop")) {
      $("btnPrintStop").addEventListener("click", () => {
        if (!stopArmed) {
          stopArmed = true;
          $("btnPrintStop").textContent = "Onayla (Durdur)";
          clearTimeout(stopArmTimer);
          stopArmTimer = setTimeout(() => {
            stopArmed = false;
            $("btnPrintStop").textContent = "Durdur";
          }, 3500);
          return;
        }
        stopArmed = false;
        $("btnPrintStop").textContent = "Durdur";
        sendCmd("stop", null, "Baskı durduruldu.");
      });
    }

    // SD Timelapse Galerisi
    if ($("btnSdTimelapse") && $("tlBackdrop")) {
      $("btnSdTimelapse").addEventListener("click", (e) => {
        e.stopPropagation();
        $("tlBackdrop").classList.remove("hidden");
        loadTimelapseGallery();
      });
      $("tlBackdrop").addEventListener("click", (e) => {
        if (e.target === $("tlBackdrop")) closeTlModal();
      });
    }
    if ($("btnTlClose")) $("btnTlClose").addEventListener("click", closeTlModal);
    if ($("btnTlRefresh")) $("btnTlRefresh").addEventListener("click", loadTimelapseGallery);

    // SD Dosya Yoneticisi
    if ($("btnSdCard") && $("sdBackdrop")) {
      $("btnSdCard").addEventListener("click", (e) => {
        e.stopPropagation();
        $("sdBackdrop").classList.remove("hidden");
        loadSdDir(currentSdDir);
      });
      $("sdBackdrop").addEventListener("click", (e) => {
        if (e.target === $("sdBackdrop")) closeSdModal();
      });
    }
    if ($("btnSdClose")) $("btnSdClose").addEventListener("click", closeSdModal);
    if ($("btnSdRefresh")) $("btnSdRefresh").addEventListener("click", () => loadSdDir(currentSdDir));
    if ($("btnSdUp")) {
      $("btnSdUp").addEventListener("click", () => {
        const clean = currentSdDir.replace(/\/+$/, "");
        const idx = clean.lastIndexOf("/");
        loadSdDir(idx <= 0 ? "/" : clean.slice(0, idx));
      });
    }
    if ($("btnSdViewToggle")) {
      $("btnSdViewToggle").addEventListener("click", () => {
        sdViewMode = effectiveSdView() === "grid" ? "list" : "grid";
        renderSdItems();
      });
    }
    if ($("sdSearch")) $("sdSearch").addEventListener("input", renderSdItems);
    document.querySelectorAll("[data-sd-dir]").forEach((btn) => {
      btn.addEventListener("click", () => loadSdDir(btn.getAttribute("data-sd-dir")));
    });

    if ($("btnTlOpenFolder")) {
      $("btnTlOpenFolder").addEventListener("click", () => postJson("/api/sd/open-folder", {}));
    }
    if ($("btnSdOpenFolder")) {
      $("btnSdOpenFolder").addEventListener("click", () => postJson("/api/sd/open-folder", {}));
    }

    setInterval(() => {
      if (!document.hidden) pollTelemetry();
    }, 2500);

    window.__bambuOpenSd = () => openSdModal("/timelapse");
  }

  return {
    init,
    applyLanguage,
    syncFeatureFlags,
    toggleLight,
    openSdModal,
    openTlModal,
    toggleCtrlModal,
    closeCtrlModal,
    closeSdModal,
    closeTlModal,
  };
})();
