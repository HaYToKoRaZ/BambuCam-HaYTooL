const $ = (id) => document.getElementById(id);

const dot = $("dot");
const statusEl = $("status");
const cam = $("cam");
const stage = $("stage");
const emptyBox = $("emptyBox");
const backdrop = $("settingsBackdrop");
const modalMsg = $("modalMsg");
const toastEl = $("toast");
const fsBtn = $("fs");

let autoSetupShown = false;
let detectedPrinters = [];
let toastTimer = null;
let nativeFullscreen = false;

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

// 180 derece dondurme
$("rot").addEventListener("click", () => {
  cam.classList.toggle("rot");
  try {
    localStorage.setItem("bambu.cam.rot", cam.classList.contains("rot") ? "1" : "0");
  } catch (_) {}
});

try {
  if (localStorage.getItem("bambu.cam.rot") === "1") {
    cam.classList.add("rot");
  }
} catch (_) {}

// Tam ekran (yerel WebView2 penceresi + tarayici yedegi)
async function toggleFullscreen() {
  const api = desktopApi();
  if (api && typeof api.toggle_fullscreen === "function") {
    try {
      const res = await api.toggle_fullscreen();
      nativeFullscreen = Boolean(res && res.fullscreen);
      document.body.classList.toggle("is-fullscreen", nativeFullscreen);
      fsBtn.textContent = nativeFullscreen ? "Tam ekrandan cik" : "Tam ekran";
      return;
    } catch (_) {}
  }
  if (document.fullscreenElement) {
    document.exitFullscreen();
  } else if (stage.requestFullscreen) {
    stage.requestFullscreen();
  }
}

fsBtn.addEventListener("click", toggleFullscreen);
cam.addEventListener("dblclick", toggleFullscreen);

document.addEventListener("fullscreenchange", () => {
  const active = Boolean(document.fullscreenElement);
  fsBtn.textContent = active ? "Tam ekrandan cik" : "Tam ekran";
});

// Anlik kareyi kaydet (yerel 'Farkli Kaydet' penceresi + tarayici indirme yedegi)
$("btnSnap").addEventListener("click", async () => {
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
});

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
}

$("btnSettings").addEventListener("click", openSettings);
$("btnOpenSetup").addEventListener("click", openSettings);
$("btnCancel").addEventListener("click", closeSettings);
backdrop.addEventListener("click", (e) => {
  if (e.target === backdrop) closeSettings();
});

document.addEventListener("keydown", async (e) => {
  if (e.key === "Escape") {
    if (!backdrop.classList.contains("hidden")) {
      closeSettings();
      return;
    }
    if (nativeFullscreen) {
      const api = desktopApi();
      if (api && typeof api.exit_fullscreen === "function") {
        await api.exit_fullscreen();
        nativeFullscreen = false;
        document.body.classList.remove("is-fullscreen");
        fsBtn.textContent = "Tam ekran";
      }
    }
  } else if (e.key === "F11") {
    e.preventDefault();
    toggleFullscreen();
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
    if (s.connected) {
      dot.className = "dot ok";
      const age = s.last_frame_age != null ? " - son kare " + s.last_frame_age + " sn once" : "";
      statusEl.textContent =
        "Bagli" + age + " - " + s.fps.toFixed(1) + " fps - " + s.frames_total + " kare";
    } else {
      dot.className = "dot err";
      statusEl.textContent = s.error ? "Baglanti yok: " + s.error : "Baglanti yok, deneniyor...";
    }
  } catch (_) {
    dot.className = "dot err";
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
  setTimeout(() => {
    cam.src = "/stream.mjpeg?t=" + Date.now();
  }, 3000);
});
