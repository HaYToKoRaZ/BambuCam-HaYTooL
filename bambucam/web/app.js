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
const iconPlay = $("iconPlay");
const iconPause = $("iconPause");
const iconFsEnter = $("iconFsEnter");
const iconFsExit = $("iconFsExit");

let autoSetupShown = false;
let detectedPrinters = [];
let toastTimer = null;
let hideUiTimer = null;
let nativeFullscreen = false;
let paused = false;
let hoveringControls = false;

function desktopApi() {
  return window.pywebview && window.pywebview.api ? window.pywebview.api : null;
}

function showToast(text, ok = true) {
  toastEl.textContent = text;
  toastEl.className = "toast " + (ok ? "ok" : "err");
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toastEl.className = "toast hidden";
  }, 3200);
}

// YouTube / Plyr stili otomatik gizlenen kontrol cubugu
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
$("controlBar").addEventListener("mouseenter", () => {
  hoveringControls = true;
  player.classList.add("ui-visible");
});
$("controlBar").addEventListener("mouseleave", () => {
  hoveringControls = false;
  revealControls();
});
revealControls();

// Duraklat / Devam Et (Space / K / tek tik)
async function togglePause() {
  if (!emptyBox.classList.contains("hidden")) return;
  paused = !paused;
  iconPlay.classList.toggle("hidden", !paused);
  iconPause.classList.toggle("hidden", paused);
  pausedBadge.classList.toggle("hidden", !paused);
  if (paused) {
    // Son kareyi dondur
    cam.src = "/frame.jpg?t=" + Date.now();
    livePill.textContent = "DURAKLATILDI";
    livePill.className = "live-pill paused";
    liveBarFill.className = "live-bar-fill paused";
    player.classList.add("ui-visible");
  } else {
    cam.src = "/stream.mjpeg?t=" + Date.now();
    poll();
    revealControls();
  }
}

$("btnPlayPause").addEventListener("click", togglePause);

// Tek tik = duraklat, cift tik = tam ekran (YouTube davranisi)
let clickTimer = null;
cam.addEventListener("click", () => {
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

// 180 derece dondurme
function toggleRotate() {
  const isRot = cam.classList.toggle("rot");
  rotBtn.classList.toggle("active", isRot);
  try {
    localStorage.setItem("bambu.cam.rot", isRot ? "1" : "0");
  } catch (_) {}
}

rotBtn.addEventListener("click", toggleRotate);
try {
  if (localStorage.getItem("bambu.cam.rot") === "1") {
    cam.classList.add("rot");
    rotBtn.classList.add("active");
  }
} catch (_) {}

// Tam ekran (yerel WebView2 penceresi + tarayici yedegi)
function updateFsIcon(active) {
  iconFsEnter.classList.toggle("hidden", active);
  iconFsExit.classList.toggle("hidden", !active);
}

async function toggleFullscreen() {
  const api = desktopApi();
  if (api && typeof api.toggle_fullscreen === "function") {
    try {
      const res = await api.toggle_fullscreen();
      nativeFullscreen = Boolean(res && res.fullscreen);
      updateFsIcon(nativeFullscreen);
      return;
    } catch (_) {}
  }
  if (document.fullscreenElement) {
    document.exitFullscreen();
  } else if (player.requestFullscreen) {
    player.requestFullscreen();
  }
}

$("fs").addEventListener("click", toggleFullscreen);
document.addEventListener("fullscreenchange", () => {
  updateFsIcon(Boolean(document.fullscreenElement));
});

// Anlik kareyi kaydet (yerel 'Farkli Kaydet' penceresi + tarayici yedegi)
async function saveSnapshot() {
  const api = desktopApi();
  if (api && typeof api.save_snapshot === "function") {
    try {
      const res = await api.save_snapshot();
      if (res && res.cancelled) return;
      if (res && res.ok) {
        showToast("Kare kaydedildi: " + (res.filename || res.path), true);
      } else {
        showToast((res && res.error) || "Kare kaydedilemedi.", false);
      }
      return;
    } catch (_) {
      showToast("Kare kaydi sirasinda hata olustu.", false);
      return;
    }
  }

  try {
    const res = await fetch("/frame.jpg", { cache: "no-store" });
    if (!res.ok) {
      showToast("Kamera hazir degil, kare alinamadi.", false);
      return;
    }
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    const stamp = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
    a.href = url;
    a.download = "bambucam_" + stamp + ".jpg";
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    showToast("Kare indirildi.", true);
  } catch (_) {
    showToast("Kare alinamadi.", false);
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

async function openSettings() {
  clearMsg();
  $("printerPickerWrap").classList.add("hidden");
  player.classList.add("ui-visible");
  try {
    const res = await fetch("/api/config", { cache: "no-store" });
    if (res.ok) {
      const cfg = await res.json();
      $("inpIp").value = cfg.ip || "";
      $("inpSerial").value = cfg.serial || "";
      $("inpPort").value = String(cfg.port || 6000);
      $("inpCode").value = "";
      $("codeHint").textContent = cfg.has_access_code
        ? "Mevcut kod kaynagi: " + cfg.code_source + " (degistirmek istemiyorsaniz bos birakin)."
        : "Yazici ekranindan veya Bambu Studio ile otomatik alinabilir.";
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
backdrop.addEventListener("click", (e) => {
  if (e.target === backdrop) closeSettings();
});

// Klavye kisayollari (YouTube / Plyr stili)
document.addEventListener("keydown", async (e) => {
  const modalOpen = !backdrop.classList.contains("hidden");
  if (e.key === "Escape") {
    if (modalOpen) {
      closeSettings();
      return;
    }
    if (nativeFullscreen) {
      const api = desktopApi();
      if (api && typeof api.exit_fullscreen === "function") {
        await api.exit_fullscreen();
        nativeFullscreen = false;
        updateFsIcon(false);
      }
    }
    return;
  }
  if (modalOpen) return;

  const tag = (e.target && e.target.tagName) || "";
  if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;

  if (e.key === "F11" || e.key === "f" || e.key === "F") {
    e.preventDefault();
    toggleFullscreen();
  } else if (e.key === " " || e.key === "k" || e.key === "K") {
    e.preventDefault();
    togglePause();
  } else if (e.key === "r" || e.key === "R") {
    e.preventDefault();
    toggleRotate();
  } else if (e.key === "s" || e.key === "S") {
    e.preventDefault();
    saveSnapshot();
  }
});

$("btnToggleCode").addEventListener("click", () => {
  const inp = $("inpCode");
  const show = inp.type === "password";
  inp.type = show ? "text" : "password";
  $("btnToggleCode").textContent = show ? "Gizle" : "Goster";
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
      showMsg(data.error || "Otomatik tespit yapilamadi.", false);
      return;
    }
    detectedPrinters = data.printers || [];
    if (!detectedPrinters.length) {
      showMsg("BambuStudio.conf icinde erisim kodu bulunamadi.", false);
      return;
    }
    if (detectedPrinters.length === 1) {
      $("inpSerial").value = detectedPrinters[0].serial;
      $("inpCode").value = detectedPrinters[0].access_code;
      showMsg("Bambu Studio ayarlarindan 1 yazici bulundu ve dolduruldu.", true);
      return;
    }
    const sel = $("printerPicker");
    sel.innerHTML = "";
    detectedPrinters.forEach((printer, idx) => {
      const opt = document.createElement("option");
      opt.value = String(idx);
      opt.textContent = printer.serial;
      sel.appendChild(opt);
    });
    $("printerPickerWrap").classList.remove("hidden");
    $("inpSerial").value = detectedPrinters[0].serial;
    $("inpCode").value = detectedPrinters[0].access_code;
    showMsg(detectedPrinters.length + " yazici bulundu. Listeden secip kaydedin.", true);
  } catch (_) {
    showMsg("Sunucuya ulasilamadi.", false);
  }
});

$("printerPicker").addEventListener("change", (e) => {
  const printer = detectedPrinters[Number(e.target.value)];
  if (printer) {
    $("inpSerial").value = printer.serial;
    $("inpCode").value = printer.access_code;
  }
});

$("btnReset").addEventListener("click", async () => {
  clearMsg();
  try {
    const res = await fetch("/api/config/reset", {
      method: "POST",
      headers: { "X-BambuCam-UI": "1" },
    });
    if (!res.ok) {
      showMsg("Ayarlar sifirlanamadi.", false);
      return;
    }
    $("inpIp").value = "";
    $("inpSerial").value = "";
    $("inpCode").value = "";
    $("inpPort").value = "6000";
    $("codeHint").textContent = "Kayitli ayarlar temizlendi. Yeni yazici bilgilerini girin.";
    showMsg("Ayarlar sifirlandi.", true);
    poll();
  } catch (_) {
    showMsg("Sifirlama sirasinda hata olustu.", false);
  }
});

$("btnSave").addEventListener("click", async () => {
  clearMsg();
  const ip = $("inpIp").value.trim();
  const serial = $("inpSerial").value.trim();
  const access_code = $("inpCode").value.trim();
  const port = Number($("inpPort").value) || 6000;
  if (!ip) {
    showMsg("Yazici IP adresi bos olamaz.", false);
    return;
  }
  try {
    const res = await fetch("/api/config", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-BambuCam-UI": "1",
      },
      body: JSON.stringify({ ip, serial, access_code, port }),
    });
    const data = await res.json();
    if (!res.ok || !data.ok) {
      showMsg(data.error || "Ayarlar kaydedilemedi.", false);
      return;
    }
    paused = false;
    iconPlay.classList.add("hidden");
    iconPause.classList.remove("hidden");
    pausedBadge.classList.add("hidden");
    showMsg("Kaydedildi! Kameraya baglaniliyor...", true);
    cam.src = "/stream.mjpeg?t=" + Date.now();
    setTimeout(() => {
      closeSettings();
      poll();
    }, 650);
  } catch (_) {
    showMsg("Kaydetme sirasinda hata olustu.", false);
  }
});

async function poll() {
  try {
    const res = await fetch("/status", { cache: "no-store" });
    const s = await res.json();
    if (!s.configured) {
      dot.className = "dot warn";
      livePill.textContent = "KURULUM";
      livePill.className = "live-pill";
      liveBarFill.className = "live-bar-fill offline";
      statusEl.textContent = s.error || "Kurulum bekleniyor";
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
      livePill.textContent = "CANLI";
      livePill.className = "live-pill live";
      liveBarFill.className = "live-bar-fill";
      const age = s.last_frame_age != null ? " · " + s.last_frame_age + " sn" : "";
      statusEl.textContent = s.fps.toFixed(1) + " fps · " + s.frames_total + " kare" + age;
    } else {
      dot.className = "dot err";
      livePill.textContent = "BAGLANTI YOK";
      livePill.className = "live-pill";
      liveBarFill.className = "live-bar-fill offline";
      statusEl.textContent = s.error ? s.error : "Baglaniyor...";
    }
  } catch (_) {
    dot.className = "dot err";
    livePill.textContent = "CEVRIMDISI";
    livePill.className = "live-pill";
    liveBarFill.className = "live-bar-fill offline";
    statusEl.textContent = "Sunucuya ulasilamiyor";
  }
}

poll();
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
