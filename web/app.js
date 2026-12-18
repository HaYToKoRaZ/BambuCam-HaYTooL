const $ = (id) => document.getElementById(id);

const player = $("player");
const dot = $("dot");
const livePill = $("livePill");
const liveBarFill = $("liveBarFill");
const statusEl = $("status");
const cam = $("cam");
const stage = $("stage");
const emptyBox = $("emptyBox");
const pausedBadge = $("pausedBadge");
const backdrop = $("settingsBackdrop");
const modalMsg = $("modalMsg");
const toastEl = $("toast");
const rotBtn = $("rot");
const pinBtn = $("btnPin");
const pipBtn = $("btnPip");
const zoomBtn = $("btnZoomReset");
const iconPlay = $("iconPlay");
const iconPause = $("iconPause");
const iconFsEnter = $("iconFsEnter");
const iconFsExit = $("iconFsExit");
const bambuAutoBadge = $("bambuAutoBadge");
const manualCredsWrap = $("manualCredsWrap");

let autoSetupShown = false;
let toastTimer = null;
let hideUiTimer = null;
let nativeFullscreen = false;
let nativePip = false;
let paused = false;
let autoPaused = false;
let autoPauseBg = false;
let autoResumeFg = true;
let startMinimized = false;
let hoveringControls = false;
let selectedDetectedIndex = null;
let currentLangPref = "auto";
let currentTheme = "green";
let isRotated = false;
let isConnected = false;

// Zoom & Pan durumu
let zoomLevel = 1.0;
let panX = 0;
let panY = 0;
let panning = false;
let panStartX = 0;
let panStartY = 0;
let panOriginX = 0;
let panOriginY = 0;
let panMoved = false;

function t(key) {
  const code = window.resolveBambuLang(currentLangPref);
  const dict = window.BAMBU_I18N[code] || window.BAMBU_I18N.en;
  return dict[key] || window.BAMBU_I18N.en[key] || key;
}

function applyTranslations() {
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.getAttribute("data-i18n");
    if (key) el.textContent = t(key);
  });
  $("btnWinMin").title = t("tipMin");
  $("btnWinMax").title = t("tipMax");
  $("btnWinClose").title = t("tipClose");
  $("btnPlayPause").title = t("tipPause");
  rotBtn.title = t("tipRot");
  $("btnSnap").title = t("tipSnap");
  pinBtn.title = t("tipPin");
  pipBtn.title = t("tipPip");
  $("btnSettings").title = t("tipSettings");
  $("fs").title = t("tipFs");
  zoomBtn.title = t("tipZoomReset");
  pausedBadge.textContent = t("paused");
}

function applyTheme(theme) {
  currentTheme = theme || "green";
  document.body.setAttribute("data-theme", currentTheme);
  document.querySelectorAll("#themeMenu .drop-item").forEach((el) => {
    el.classList.toggle("active", el.getAttribute("data-theme-pick") === currentTheme);
  });
}

function closeDropdowns() {
  $("langMenu").classList.add("hidden");
  $("themeMenu").classList.add("hidden");
}

function renderLangDropdown() {
  const menu = $("langMenu");
  const current = $("langDropCurrent");
  menu.innerHTML = "";
  const langs = window.BAMBU_LANGS || [];
  const activeItem = langs.find((l) => l.code === currentLangPref) || langs[0];
  if (activeItem) {
    current.innerHTML = (activeItem.svg || "") + "<span>" + activeItem.label + "</span>";
  }
  langs.forEach((item) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "drop-item" + (currentLangPref === item.code ? " active" : "");
    btn.innerHTML = (item.svg || "") + "<span>" + item.label + "</span>";
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      currentLangPref = item.code;
      renderLangDropdown();
      applyTranslations();
      closeDropdowns();
      saveUiPrefs({ language: currentLangPref });
    });
    menu.appendChild(btn);
  });
}

$("btnLangDrop").addEventListener("click", (e) => {
  e.stopPropagation();
  const isHidden = $("langMenu").classList.contains("hidden");
  closeDropdowns();
  if (isHidden) $("langMenu").classList.remove("hidden");
});

$("btnThemeDrop").addEventListener("click", (e) => {
  e.stopPropagation();
  const isHidden = $("themeMenu").classList.contains("hidden");
  closeDropdowns();
  if (isHidden) $("themeMenu").classList.remove("hidden");
});

document.querySelectorAll("#themeMenu .drop-item").forEach((item) => {
  item.addEventListener("click", (e) => {
    e.stopPropagation();
    const theme = item.getAttribute("data-theme-pick") || "green";
    applyTheme(theme);
    closeDropdowns();
    saveUiPrefs({ theme });
  });
});

document.addEventListener("click", closeDropdowns);

$("chkAutoPauseBg").addEventListener("change", (e) => {
  autoPauseBg = Boolean(e.target.checked);
  saveUiPrefs({ auto_pause_bg: autoPauseBg });
});

$("chkAutoResumeFg").addEventListener("change", (e) => {
  autoResumeFg = Boolean(e.target.checked);
  saveUiPrefs({ auto_resume_fg: autoResumeFg });
});

$("chkStartMinimized").addEventListener("change", (e) => {
  startMinimized = Boolean(e.target.checked);
  saveUiPrefs({ start_minimized: startMinimized });
});

async function saveUiPrefs(partial) {
  try {
    await fetch("/api/config", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-BambuCam-UI": "1",
      },
      body: JSON.stringify(partial),
    });
  } catch (_) {}
}

function sendIpc(cmd) {
  if (window.ipc && typeof window.ipc.postMessage === "function") {
    window.ipc.postMessage(JSON.stringify({ cmd }));
    return true;
  }
  return false;
}

function showToast(text, ok = true) {
  toastEl.textContent = text;
  toastEl.className = "toast " + (ok ? "ok" : "err");
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toastEl.className = "toast hidden";
  }, 3000);
}

// Rust desktop.rs geri bildirim kopruleri
window.__bambuState = (st) => {
  if (typeof st.fullscreen === "boolean") {
    nativeFullscreen = st.fullscreen;
    iconFsEnter.classList.toggle("hidden", nativeFullscreen);
    iconFsExit.classList.toggle("hidden", !nativeFullscreen);
  }
  if (typeof st.alwaysOnTop === "boolean") {
    pinBtn.classList.toggle("active", st.alwaysOnTop);
  }
  if (typeof st.pip === "boolean") {
    nativePip = st.pip;
    pipBtn.classList.toggle("active", nativePip);
    player.classList.toggle("is-pip", nativePip);
    if (nativePip) resetZoom();
  }
};

window.__bambuFolderPicked = (dirPath) => {
  $("inpSnapshotDir").value = dirPath;
  showToast(t("folderUpdated"), true);
};

function applyDetectedPrinters(printers) {
  selectedDetectedIndex = printers[0].index;
  $("inpCode").value = "";
  $("inpSerial").value = "";
  setCredsHiddenUi(true, printers[0].label + " — " + t("credsProtectedDesc"));

  if (printers.length > 1) {
    const sel = $("printerPicker");
    sel.innerHTML = "";
    printers.forEach((p) => {
      const opt = document.createElement("option");
      opt.value = String(p.index);
      opt.textContent = p.label;
      sel.appendChild(opt);
    });
    $("printerPickerWrap").classList.remove("hidden");
  } else {
    $("printerPickerWrap").classList.add("hidden");
  }
  showMsg(printers[0].label, true);
}

window.__bambuConfPicked = (printers) => {
  if (Array.isArray(printers) && printers.length) {
    applyDetectedPrinters(printers);
    showToast(printers[0].label, true);
  }
};

window.__bambuToast = (msg, ok) => {
  showToast(msg, Boolean(ok));
};

window.__bambuOpenSettings = () => {
  openSettings();
};

window.__bambuFocus = (active) => {
  if (!emptyBox.classList.contains("hidden")) return;
  if (!active) {
    if (autoPauseBg && !nativePip && !paused) {
      autoPaused = true;
      setPausedState(true);
    }
  } else if (autoResumeFg && autoPaused && paused) {
    autoPaused = false;
    setPausedState(false);
  }
};

// Ayarlar sekmeleri (Yazici / Gorunum & Kayit / Kisayollar)
function selectSettingsTab(tabName) {
  document.querySelectorAll(".seg-tab").forEach((btn) => {
    btn.classList.toggle("active", btn.getAttribute("data-tab") === tabName);
  });
  document.querySelectorAll(".tab-pane").forEach((pane) => {
    pane.classList.toggle("hidden", pane.id !== "pane-" + tabName);
  });
}

document.querySelectorAll(".seg-tab").forEach((btn) => {
  btn.addEventListener("click", () => {
    selectSettingsTab(btn.getAttribute("data-tab") || "printer");
  });
});

// Cercevesiz pencere kontrolleri
$("dragArea").addEventListener("mousedown", (e) => {
  if (e.button === 0) sendIpc("drag_window");
});
$("dragArea").addEventListener("dblclick", () => sendIpc("toggle_maximize"));
$("btnWinMin").addEventListener("click", () => sendIpc("minimize_window"));
$("btnWinMax").addEventListener("click", () => sendIpc("toggle_maximize"));
$("btnWinClose").addEventListener("click", () => sendIpc("close_to_tray"));

// Otomatik gizlenen kontrol cubugu
function revealControls() {
  player.classList.add("ui-visible");
  if (hideUiTimer) clearTimeout(hideUiTimer);
  hideUiTimer = setTimeout(() => {
    if (!paused && !hoveringControls && backdrop.classList.contains("hidden")) {
      player.classList.remove("ui-visible");
    }
  }, 2600);
}

player.addEventListener("mousemove", revealControls);
player.addEventListener("mouseenter", revealControls);
[$("controlBar"), $("overlayTop")].forEach((bar) => {
  bar.addEventListener("mouseenter", () => {
    hoveringControls = true;
    player.classList.add("ui-visible");
  });
  bar.addEventListener("mouseleave", () => {
    hoveringControls = false;
    revealControls();
  });
});
revealControls();

// Zoom + Pan + 180° Dondurme birlesik donusum
function applyTransform() {
  const maxOffsetX = (stage.clientWidth * (zoomLevel - 1)) / 2;
  const maxOffsetY = (stage.clientHeight * (zoomLevel - 1)) / 2;
  panX = Math.max(-maxOffsetX, Math.min(maxOffsetX, panX));
  panY = Math.max(-maxOffsetY, Math.min(maxOffsetY, panY));

  const rotPart = isRotated ? " rotate(180deg)" : "";
  cam.style.transform = `translate(${panX.toFixed(1)}px, ${panY.toFixed(1)}px) scale(${zoomLevel.toFixed(2)})${rotPart}`;

  const zoomed = zoomLevel > 1.01;
  player.classList.toggle("is-zoomed", zoomed);
  zoomBtn.classList.toggle("hidden", !zoomed);
  zoomBtn.textContent = zoomLevel.toFixed(1) + "x";
}

function setZoom(next) {
  zoomLevel = Math.max(1.0, Math.min(5.0, next));
  if (zoomLevel <= 1.01) {
    zoomLevel = 1.0;
    panX = 0;
    panY = 0;
  }
  applyTransform();
}

function resetZoom() {
  setZoom(1.0);
}

zoomBtn.addEventListener("click", resetZoom);

stage.addEventListener(
  "wheel",
  (e) => {
    if (!emptyBox.classList.contains("hidden") || !backdrop.classList.contains("hidden")) return;
    e.preventDefault();
    const step = e.deltaY < 0 ? 0.25 : -0.25;
    setZoom(zoomLevel + step);
    revealControls();
  },
  { passive: false }
);

cam.addEventListener("mousedown", (e) => {
  if (e.button !== 0) return;
  if (zoomLevel > 1.01) {
    panning = true;
    panMoved = false;
    panStartX = e.clientX;
    panStartY = e.clientY;
    panOriginX = panX;
    panOriginY = panY;
    player.classList.add("is-panning");
  } else if (nativePip) {
    sendIpc("drag_window");
  }
});

window.addEventListener("mousemove", (e) => {
  if (!panning) return;
  const dx = e.clientX - panStartX;
  const dy = e.clientY - panStartY;
  if (Math.abs(dx) > 3 || Math.abs(dy) > 3) panMoved = true;
  panX = panOriginX + dx;
  panY = panOriginY + dy;
  applyTransform();
});

window.addEventListener("mouseup", () => {
  if (!panning) return;
  panning = false;
  player.classList.remove("is-panning");
});

window.addEventListener("resize", () => {
  if (zoomLevel > 1.01) applyTransform();
});

// Duraklat / Devam Et
function setPausedState(nextPaused) {
  paused = nextPaused;
  iconPlay.classList.toggle("hidden", !paused);
  iconPause.classList.toggle("hidden", paused);
  pausedBadge.classList.toggle("hidden", !paused);
  if (paused) {
    cam.src = "/frame.jpg?t=" + Date.now();
    livePill.textContent = t("paused");
    livePill.className = "live-pill paused";
    liveBarFill.className = "live-bar-fill paused";
    player.classList.add("ui-visible");
  } else {
    cam.src = "/stream.mjpeg?t=" + Date.now();
    poll();
    revealControls();
  }
}

function togglePause() {
  if (!emptyBox.classList.contains("hidden")) return;
  autoPaused = false;
  setPausedState(!paused);
}

$("btnPlayPause").addEventListener("click", togglePause);

// Tek tik = duraklat (surukleme degilse), cift tik = tam ekran / PiP'ten cik
let clickTimer = null;
cam.addEventListener("click", () => {
  if (panMoved) {
    panMoved = false;
    return;
  }
  if (nativePip) return;
  if (clickTimer) {
    clearTimeout(clickTimer);
    clickTimer = null;
    toggleFullscreen();
  } else {
    clickTimer = setTimeout(() => {
      clickTimer = null;
      togglePause();
    }, 220);
  }
});

cam.addEventListener("dblclick", () => {
  if (nativePip) sendIpc("toggle_pip");
});

// 180 derece dondurme (config.json'a kaydedilir)
function toggleRotate() {
  isRotated = !isRotated;
  rotBtn.classList.toggle("active", isRotated);
  applyTransform();
  saveUiPrefs({ rotated: isRotated });
}

rotBtn.addEventListener("click", toggleRotate);

// Tam ekran, Her Zaman Ustte, Mini Pencere (PiP)
function toggleFullscreen() {
  if (sendIpc("toggle_fullscreen")) return;
  if (document.fullscreenElement) document.exitFullscreen();
  else if (player.requestFullscreen) player.requestFullscreen();
}

$("fs").addEventListener("click", toggleFullscreen);
pinBtn.addEventListener("click", () => sendIpc("toggle_always_on_top"));
pipBtn.addEventListener("click", () => sendIpc("toggle_pip"));

// Anlik kareyi sormadan dogrudan kayit klasorune kaydet
async function saveSnapshot() {
  try {
    const res = await fetch("/api/snapshot", {
      method: "POST",
      headers: { "X-BambuCam-UI": "1" },
    });
    const data = await res.json();
    if (res.ok && data.ok) {
      showToast(t("savedToast") + " " + data.filename, true);
    } else {
      showToast(data.error || "Error", false);
    }
  } catch (_) {
    showToast("Error", false);
  }
}

$("btnSnap").addEventListener("click", saveSnapshot);

// Ayarlar modali
function showMsg(text, ok) {
  modalMsg.textContent = text;
  modalMsg.className = "msg " + (ok ? "ok" : "err");
}

function clearMsg() {
  modalMsg.className = "msg hidden";
  modalMsg.textContent = "";
}

function setCredsHiddenUi(hidden, desc) {
  bambuAutoBadge.classList.toggle("hidden", !hidden);
  manualCredsWrap.classList.toggle("hidden", hidden);
  if (desc) $("bambuAutoDesc").textContent = desc;
  else $("bambuAutoDesc").textContent = t("credsProtectedDesc");
}

async function openSettings() {
  clearMsg();
  selectSettingsTab("printer");
  selectedDetectedIndex = null;
  $("printerPickerWrap").classList.add("hidden");
  player.classList.add("ui-visible");
  try {
    const res = await fetch("/api/config", { cache: "no-store" });
    if (res.ok) {
      const cfg = await res.json();
      $("appVersion").textContent = "v" + (cfg.version || "1.0.0");
      $("inpIp").value = cfg.ip || "";
      $("inpPort").value = String(cfg.port || 6000);
      $("inpSnapshotDir").value = cfg.snapshot_dir || "";
      $("inpCode").value = "";
      $("inpSerial").value = "";
      currentLangPref = cfg.language || "auto";
      autoPauseBg = Boolean(cfg.auto_pause_bg);
      autoResumeFg = cfg.auto_resume_fg !== false;
      startMinimized = Boolean(cfg.start_minimized);
      $("chkAutoPauseBg").checked = autoPauseBg;
      $("chkAutoResumeFg").checked = autoResumeFg;
      $("chkStartMinimized").checked = startMinimized;
      applyTheme(cfg.theme || "green");
      renderLangDropdown();
      applyTranslations();

      // Kameraya baglandiysa veya kayitli erisim kodu / Bambu eslesmesi varsa gizle
      const shouldHideCreds = Boolean(isConnected || cfg.has_access_code || cfg.using_bambu_auto);
      setCredsHiddenUi(shouldHideCreds);
    }
  } catch (_) {}
  backdrop.classList.remove("hidden");
  $("inpIp").focus();
}

function closeSettings() {
  backdrop.classList.add("hidden");
  revealControls();
}

$("btnSettings").addEventListener("click", openSettings);
$("btnOpenSetup").addEventListener("click", openSettings);
$("btnCancel").addEventListener("click", closeSettings);
$("btnModalX").addEventListener("click", closeSettings);
backdrop.addEventListener("click", (e) => {
  if (e.target === backdrop) closeSettings();
});

$("btnSwitchManual").addEventListener("click", () => {
  selectedDetectedIndex = null;
  $("printerPickerWrap").classList.add("hidden");
  setCredsHiddenUi(false);
});

$("btnPickFolder").addEventListener("click", () => sendIpc("pick_folder"));

// Tum butonlar icin klavye kisayollari
document.addEventListener("keydown", (e) => {
  const modalOpen = !backdrop.classList.contains("hidden");
  if (e.key === "Escape") {
    if (modalOpen) {
      closeSettings();
      return;
    }
    if (nativeFullscreen) sendIpc("exit_fullscreen");
    else if (nativePip) sendIpc("toggle_pip");
    else if (zoomLevel > 1.01) resetZoom();
    return;
  }
  if (modalOpen) return;

  const tag = (e.target && e.target.tagName) || "";
  if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;

  const k = e.key;
  if (k === "F11" || k === "f" || k === "F") {
    e.preventDefault();
    toggleFullscreen();
  } else if (k === " " || k === "k" || k === "K") {
    e.preventDefault();
    togglePause();
  } else if (k === "r" || k === "R") {
    e.preventDefault();
    toggleRotate();
  } else if (k === "s" || k === "S") {
    e.preventDefault();
    saveSnapshot();
  } else if (k === "t" || k === "T") {
    e.preventDefault();
    sendIpc("toggle_always_on_top");
  } else if (k === "p" || k === "P") {
    e.preventDefault();
    sendIpc("toggle_pip");
  } else if (k === "a" || k === "A" || k === ",") {
    e.preventDefault();
    openSettings();
  } else if (k === "+" || k === "=") {
    e.preventDefault();
    setZoom(zoomLevel + 0.25);
  } else if (k === "-" || k === "_") {
    e.preventDefault();
    setZoom(zoomLevel - 0.25);
  } else if (k === "0") {
    e.preventDefault();
    resetZoom();
  } else if (k === "m" || k === "M") {
    e.preventDefault();
    sendIpc("minimize_window");
  } else if (k === "h" || k === "H") {
    e.preventDefault();
    sendIpc("close_to_tray");
  }
});

$("btnToggleCode").addEventListener("click", () => {
  const inp = $("inpCode");
  const show = inp.type === "password";
  inp.type = show ? "text" : "password";
  $("btnToggleCode").textContent = show ? t("hide") : t("show");
});

$("btnDetect").addEventListener("click", async () => {
  clearMsg();
  try {
    const res = await fetch("/api/detect", {
      method: "POST",
      headers: { "X-BambuCam-UI": "1" },
    });
    const data = await res.json();
    if (!res.ok) {
      showMsg(data.error || "Error", false);
      return;
    }
    const printers = data.printers || [];
    if (!printers.length) {
      // Otomatik bulunamazsa kullaniciya BambuStudio.conf dosyasini elle sectir
      showMsg("Otomatik bulunamadı — BambuStudio.conf dosyasını seçin...", false);
      sendIpc("pick_bambu_conf");
      return;
    }

    applyDetectedPrinters(printers);
  } catch (_) {
    showMsg("Error", false);
  }
});

$("printerPicker").addEventListener("change", (e) => {
  selectedDetectedIndex = Number(e.target.value);
});

$("btnReset").addEventListener("click", async () => {
  clearMsg();
  try {
    const res = await fetch("/api/config/reset", {
      method: "POST",
      headers: { "X-BambuCam-UI": "1" },
    });
    if (!res.ok) return;
    selectedDetectedIndex = null;
    isConnected = false;
    $("inpIp").value = "";
    $("inpSerial").value = "";
    $("inpCode").value = "";
    $("inpPort").value = "6000";
    $("printerPickerWrap").classList.add("hidden");
    setCredsHiddenUi(false);
    poll();
  } catch (_) {}
});

$("btnSave").addEventListener("click", async () => {
  clearMsg();
  const ip = $("inpIp").value.trim();
  const port = Number($("inpPort").value) || 6000;
  const snapshot_dir = $("inpSnapshotDir").value.trim();
  if (!ip) {
    showMsg("IP?", false);
    return;
  }

  const payload = {
    ip,
    port,
    snapshot_dir,
    language: currentLangPref,
    theme: currentTheme,
    rotated: isRotated,
    auto_pause_bg: autoPauseBg,
    auto_resume_fg: autoResumeFg,
    start_minimized: startMinimized,
  };
  if (selectedDetectedIndex !== null) {
    payload.detected_index = selectedDetectedIndex;
  } else if (!manualCredsWrap.classList.contains("hidden")) {
    const code = $("inpCode").value.trim();
    const serial = $("inpSerial").value.trim();
    if (code) payload.access_code = code;
    if (serial) payload.serial = serial;
  }

  try {
    const res = await fetch("/api/config", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-BambuCam-UI": "1",
      },
      body: JSON.stringify(payload),
    });
    const data = await res.json();
    if (!res.ok || !data.ok) {
      showMsg(data.error || "Error", false);
      return;
    }
    paused = false;
    iconPlay.classList.add("hidden");
    iconPause.classList.remove("hidden");
    pausedBadge.classList.add("hidden");
    cam.src = "/stream.mjpeg?t=" + Date.now();
    closeSettings();
    poll();
  } catch (_) {
    showMsg("Error", false);
  }
});

// Baslangicta config.json'dan dil, tema ve dondurme ayarlarini yukle
async function initFromConfig() {
  try {
    const res = await fetch("/api/config", { cache: "no-store" });
    if (res.ok) {
      const cfg = await res.json();
      $("appVersion").textContent = "v" + (cfg.version || "1.0.0");
      currentLangPref = cfg.language || "auto";
      isRotated = Boolean(cfg.rotated);
      autoPauseBg = Boolean(cfg.auto_pause_bg);
      autoResumeFg = cfg.auto_resume_fg !== false;
      startMinimized = Boolean(cfg.start_minimized);
      $("chkAutoPauseBg").checked = autoPauseBg;
      $("chkAutoResumeFg").checked = autoResumeFg;
      $("chkStartMinimized").checked = startMinimized;
      rotBtn.classList.toggle("active", isRotated);
      applyTheme(cfg.theme || "green");
      renderLangDropdown();
      applyTranslations();
      applyTransform();
    }
  } catch (_) {
    renderLangDropdown();
    applyTranslations();
  }
}

async function poll() {
  try {
    const res = await fetch("/status", { cache: "no-store" });
    const s = await res.json();
    isConnected = Boolean(s.connected);
    if (!s.configured) {
      dot.className = "dot warn";
      livePill.textContent = t("setup");
      livePill.className = "live-pill";
      liveBarFill.className = "live-bar-fill offline";
      statusEl.textContent = s.error || t("setup");
      stage.classList.add("hidden");
      emptyBox.classList.remove("hidden");
      if (!autoSetupShown) {
        autoSetupShown = true;
        openSettings();
      }
      return;
    }
    stage.classList.remove("hidden");
    emptyBox.classList.add("hidden");
    if (paused) return;
    if (s.connected) {
      dot.className = "dot ok";
      livePill.textContent = t("live");
      livePill.className = "live-pill live";
      liveBarFill.className = "live-bar-fill";
      const age = s.last_frame_age != null ? " · " + s.last_frame_age + " " + t("sec") : "";
      statusEl.textContent = s.fps.toFixed(1) + " fps · " + s.frames_total + " " + t("frames") + age;
    } else {
      dot.className = "dot err";
      livePill.textContent = t("offline");
      livePill.className = "live-pill";
      liveBarFill.className = "live-bar-fill offline";
      statusEl.textContent = s.error || t("connecting");
    }
  } catch (_) {
    dot.className = "dot err";
    livePill.textContent = t("offline");
    livePill.className = "live-pill";
    liveBarFill.className = "live-bar-fill offline";
  }
}

initFromConfig().then(poll);
setInterval(() => {
  if (!document.hidden) poll();
}, 2000);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) poll();
});

cam.addEventListener("error", () => {
  if (!paused) {
    setTimeout(() => {
      cam.src = "/stream.mjpeg?t=" + Date.now();
    }, 3000);
  }
});
