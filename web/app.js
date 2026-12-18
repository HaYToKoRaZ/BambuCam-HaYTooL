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
let hoveringControls = false;
let selectedDetectedIndex = null;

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

// Rust desktop.rs tarafindan cagrilan geri bildirim kopruleri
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
  }
};

window.__bambuFolderPicked = (dirPath) => {
  $("inpSnapshotDir").value = dirPath;
  showToast("Kayit klasoru guncellendi.", true);
};

window.__bambuToast = (msg, ok) => {
  showToast(msg, Boolean(ok));
};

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

// PiP modunda videodan tutup surukleme
cam.addEventListener("mousedown", (e) => {
  if (nativePip && e.button === 0) {
    sendIpc("drag_window");
  }
});

// Duraklat / Devam Et (Space / K / tek tik)
function togglePause() {
  if (!emptyBox.classList.contains("hidden")) return;
  paused = !paused;
  iconPlay.classList.toggle("hidden", !paused);
  iconPause.classList.toggle("hidden", paused);
  pausedBadge.classList.toggle("hidden", !paused);
  if (paused) {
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

// Tek tik = duraklat (PiP disinda), cift tik = tam ekran / PiP'ten cik
let clickTimer = null;
cam.addEventListener("click", () => {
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
  if (nativePip) {
    sendIpc("toggle_pip");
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
      showToast("Kaydedildi: " + data.filename, true);
    } else {
      showToast(data.error || "Kare kaydedilemedi.", false);
    }
  } catch (_) {
    showToast("Kare kaydedilemedi.", false);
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

function setBambuAutoUi(active, desc) {
  bambuAutoBadge.classList.toggle("hidden", !active);
  manualCredsWrap.classList.toggle("hidden", active);
  if (desc) $("bambuAutoDesc").textContent = desc;
}

async function openSettings() {
  clearMsg();
  selectedDetectedIndex = null;
  $("printerPickerWrap").classList.add("hidden");
  player.classList.add("ui-visible");
  try {
    const res = await fetch("/api/config", { cache: "no-store" });
    if (res.ok) {
      const cfg = await res.json();
      $("inpIp").value = cfg.ip || "";
      $("inpPort").value = String(cfg.port || 6000);
      $("inpSnapshotDir").value = cfg.snapshot_dir || "";
      $("inpCode").value = "";
      $("inpSerial").value = "";
      if (cfg.using_bambu_auto) {
        setBambuAutoUi(true, "Erisim kodu ve seri numarasi guvenlik icin arayuzde gosterilmez.");
      } else {
        setBambuAutoUi(false);
        $("codeHint").textContent = cfg.has_access_code
          ? "Kayitli erisim kodu mevcut (degistirmek istemiyorsaniz bos birakin)."
          : "Yazici ekranindan (Ayarlar → WLAN) veya Bambu Studio'dan otomatik alinabilir.";
      }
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

$("btnSwitchManual").addEventListener("click", () => {
  selectedDetectedIndex = null;
  $("printerPickerWrap").classList.add("hidden");
  setBambuAutoUi(false);
});

$("btnPickFolder").addEventListener("click", () => {
  sendIpc("pick_folder");
});

// Klavye kisayollari
document.addEventListener("keydown", (e) => {
  const modalOpen = !backdrop.classList.contains("hidden");
  if (e.key === "Escape") {
    if (modalOpen) {
      closeSettings();
      return;
    }
    if (nativeFullscreen) {
      sendIpc("exit_fullscreen");
    } else if (nativePip) {
      sendIpc("toggle_pip");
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
  } else if (e.key === "t" || e.key === "T") {
    e.preventDefault();
    sendIpc("toggle_always_on_top");
  } else if (e.key === "p" || e.key === "P") {
    e.preventDefault();
    sendIpc("toggle_pip");
  }
});

$("btnToggleCode").addEventListener("click", () => {
  const inp = $("inpCode");
  const show = inp.type === "password";
  inp.type = show ? "text" : "password";
  $("btnToggleCode").textContent = show ? "Gizle" : "Goster";
});

// Bambu Studio'dan bul (erisim kodu ve seri no gizli tutulur!)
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
    const printers = data.printers || [];
    if (!printers.length) {
      showMsg("BambuStudio.conf icinde yazici bulunamadi.", false);
      return;
    }

    selectedDetectedIndex = printers[0].index;
    $("inpCode").value = "";
    $("inpSerial").value = "";
    setBambuAutoUi(true, printers[0].label + " guvenle eslestirildi (kod gizli).");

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
      showMsg(printers.length + " yazici bulundu. Listeden secip kaydedin.", true);
    } else {
      $("printerPickerWrap").classList.add("hidden");
      showMsg("Bambu Studio'dan yazici guvenle eslestirildi. Kaydet'e basin.", true);
    }
  } catch (_) {
    showMsg("Sunucuya ulasilamadi.", false);
  }
});

$("printerPicker").addEventListener("change", (e) => {
  selectedDetectedIndex = Number(e.target.value);
  const label = e.target.options[e.target.selectedIndex]?.textContent || "Yazici";
  $("bambuAutoDesc").textContent = label + " guvenle eslestirildi (kod gizli).";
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
    selectedDetectedIndex = null;
    $("inpIp").value = "";
    $("inpSerial").value = "";
    $("inpCode").value = "";
    $("inpPort").value = "6000";
    $("printerPickerWrap").classList.add("hidden");
    setBambuAutoUi(false);
    showMsg("Ayarlar sifirlandi.", true);
    poll();
  } catch (_) {
    showMsg("Sifirlama sirasinda hata olustu.", false);
  }
});

$("btnSave").addEventListener("click", async () => {
  clearMsg();
  const ip = $("inpIp").value.trim();
  const port = Number($("inpPort").value) || 6000;
  const snapshot_dir = $("inpSnapshotDir").value.trim();
  if (!ip) {
    showMsg("Yazici IP adresi bos olamaz.", false);
    return;
  }

  const payload = { ip, port, snapshot_dir };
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
    }, 600);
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
