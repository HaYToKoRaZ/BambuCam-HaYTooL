// BambuCam HaYTooL — Cekirdek Oynatici Orkestratoru (Moduler: i18n.js + zoom.js + settings.js)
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
const toastEl = $("toast");
const rotBtn = $("rot");
const pinBtn = $("btnPin");
const pipBtn = $("btnPip");
const zoomBtn = $("btnZoomReset");
const iconPlay = $("iconPlay");
const iconPause = $("iconPause");
const iconFsEnter = $("iconFsEnter");
const iconFsExit = $("iconFsExit");

let autoSetupShown = false;
let toastTimer = null;
let hideUiTimer = null;
let nativeFullscreen = false;
let nativePip = false;
let paused = false;
let autoPaused = false;
let hoveringControls = false;
let isConnected = false;

const t = (key) => window.BambuSettings.t(key);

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
  if (window.BambuPrinterExtras) {
    window.BambuPrinterExtras.applyLanguage(BambuSettings.getLang());
  }
}

function revealControls() {
  player.classList.add("ui-visible");
  if (hideUiTimer) clearTimeout(hideUiTimer);
  hideUiTimer = setTimeout(() => {
    if (!paused && !hoveringControls && backdrop.classList.contains("hidden")) {
      player.classList.remove("ui-visible");
    }
  }, 2600);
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
    if (nativePip) window.BambuZoom.resetZoom();
  }
};

window.__bambuFolderPicked = (dirPath) => {
  $("inpSnapshotDir").value = dirPath;
  showToast(t("folderUpdated"), true);
};

window.__bambuConfPicked = (printers) => {
  if (Array.isArray(printers) && printers.length) {
    window.BambuSettings.applyDetectedPrinters(printers);
    showToast(printers[0].label, true);
  }
};

window.__bambuToast = (msg, ok) => showToast(msg, Boolean(ok));
window.__bambuOpenSettings = () => window.BambuSettings.open();

window.__bambuFocus = (active) => {
  if (!emptyBox.classList.contains("hidden")) return;
  const st = window.BambuSettings.getState();
  if (!active) {
    if (st.autoPauseBg && !nativePip && !paused) {
      autoPaused = true;
      setPausedState(true);
    }
  } else if (st.autoResumeFg && autoPaused && paused) {
    autoPaused = false;
    setPausedState(false);
  }
};

// Cercevesiz pencere kontrolleri
$("dragArea").addEventListener("mousedown", (e) => {
  if (e.button === 0 && !e.target.closest(".printer-pill")) sendIpc("drag_window");
});
$("dragArea").addEventListener("dblclick", (e) => {
  if (!e.target.closest(".printer-pill")) sendIpc("toggle_maximize");
});
$("btnWinMin").addEventListener("click", () => sendIpc("minimize_window"));
$("btnWinMax").addEventListener("click", () => sendIpc("toggle_maximize"));
$("btnWinClose").addEventListener("click", () => sendIpc("close_to_tray"));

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

let clickTimer = null;
cam.addEventListener("click", () => {
  if (window.BambuZoom.consumePanMoved()) return;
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

rotBtn.addEventListener("click", () => {
  window.BambuZoom.toggleRotate((rot) => window.BambuSettings.saveUiPrefs({ rotated: rot }));
});

function toggleFullscreen() {
  if (sendIpc("toggle_fullscreen")) return;
  if (document.fullscreenElement) document.exitFullscreen();
  else if (player.requestFullscreen) player.requestFullscreen();
}

$("fs").addEventListener("click", toggleFullscreen);
pinBtn.addEventListener("click", () => sendIpc("toggle_always_on_top"));
pipBtn.addEventListener("click", () => sendIpc("toggle_pip"));

async function saveSnapshot() {
  try {
    const res = await fetch("/api/snapshot", {
      method: "POST",
      headers: { "X-BambuCam-UI": "1" },
    });
    const data = await res.json();
    if (res.ok && data.ok) showToast(t("savedToast") + " " + data.filename, true);
    else showToast(data.error || "Error", false);
  } catch (_) {
    showToast("Error", false);
  }
}
$("btnSnap").addEventListener("click", saveSnapshot);

// Klavye kisayollari
document.addEventListener("keydown", (e) => {
  const modalOpen = !backdrop.classList.contains("hidden");
  if (e.key === "Escape") {
    if (modalOpen) {
      window.BambuSettings.close();
      return;
    }
    if (nativeFullscreen) sendIpc("exit_fullscreen");
    else if (nativePip) sendIpc("toggle_pip");
    else if (window.BambuZoom.getZoom() > 1.01) window.BambuZoom.resetZoom();
    return;
  }
  if (modalOpen) return;
  const tag = (e.target && e.target.tagName) || "";
  if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;

  const k = e.key;
  if (k === "F11" || k === "f" || k === "F") { e.preventDefault(); toggleFullscreen(); }
  else if (k === " " || k === "k" || k === "K") { e.preventDefault(); togglePause(); }
  else if (k === "r" || k === "R") {
    e.preventDefault();
    window.BambuZoom.toggleRotate((rot) => window.BambuSettings.saveUiPrefs({ rotated: rot }));
  }
  else if (k === "s" || k === "S") { e.preventDefault(); saveSnapshot(); }
  else if (k === "t" || k === "T") { e.preventDefault(); sendIpc("toggle_always_on_top"); }
  else if (k === "p" || k === "P") { e.preventDefault(); sendIpc("toggle_pip"); }
  else if (k === "a" || k === "A" || k === ",") { e.preventDefault(); window.BambuSettings.open(); }
  else if (k === "+" || k === "=") { e.preventDefault(); window.BambuZoom.setZoom(window.BambuZoom.getZoom() + 0.25); }
  else if (k === "-" || k === "_") { e.preventDefault(); window.BambuZoom.setZoom(window.BambuZoom.getZoom() - 0.25); }
  else if (k === "0") { e.preventDefault(); window.BambuZoom.resetZoom(); }
  else if (k === "m" || k === "M") { e.preventDefault(); sendIpc("minimize_window"); }
  else if (k === "h" || k === "H") { e.preventDefault(); sendIpc("close_to_tray"); }
  else if (k === "l" || k === "L") { e.preventDefault(); if (window.BambuPrinterExtras) window.BambuPrinterExtras.toggleLight(); }
  else if (k === "d" || k === "D") { e.preventDefault(); if (window.BambuPrinterExtras) window.BambuPrinterExtras.openSdModal(); }
  else if (k === "g" || k === "G") { e.preventDefault(); if (window.BambuPrinterExtras) window.BambuPrinterExtras.openTlModal(); }
  else if (k === "c" || k === "C") { e.preventDefault(); if (window.BambuPrinterExtras) window.BambuPrinterExtras.toggleCtrlModal(); }
});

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
        window.BambuSettings.open();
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

// Modulleri baslat
window.BambuZoom.init({
  stage, cam, player, zoomBtn, rotBtn, emptyBox, backdrop,
  onReveal: revealControls,
  isPip: () => nativePip,
  sendIpc,
});

if (window.BambuPrinterExtras) {
  window.BambuPrinterExtras.init({ showToast });
}

window.BambuSettings.init({
  applyTranslations,
  showToast,
  sendIpc,
  isConnected: () => isConnected,
  onRotatedLoaded: (rot) => window.BambuZoom.setRotated(rot),
  onModalOpen: () => player.classList.add("ui-visible"),
  onModalClose: revealControls,
  onResetDone: () => { isConnected = false; poll(); },
  onStreamReload: () => {
    paused = false;
    autoPaused = false;
    iconPlay.classList.add("hidden");
    iconPause.classList.remove("hidden");
    pausedBadge.classList.add("hidden");
    cam.src = "/stream.mjpeg?t=" + Date.now();
    poll();
  },
});

window.BambuSettings.loadFromServer(true).then(poll);
setInterval(() => { if (!document.hidden) poll(); }, 2000);
document.addEventListener("visibilitychange", () => { if (!document.hidden) poll(); });
cam.addEventListener("error", () => {
  if (!paused) setTimeout(() => { cam.src = "/stream.mjpeg?t=" + Date.now(); }, 3000);
});
