// Moduler Canli Telemetri OSD, Yazici Kontrolleri (MQTT) & SD Kart Yoneticisi (FTPS)
window.BambuPrinterExtras = (function () {
  const $ = (id) => document.getElementById(id);

  let flags = {
    telemetryOsd: true,
    printerControls: true,
    sdCard: true,
  };
  let lightOn = false;
  let stopArmed = false;
  let stopArmTimer = null;
  let currentSdDir = "/timelapse";
  let hooks = null;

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

  function syncFeatureFlags(next) {
    flags = {
      telemetryOsd: next.telemetryOsd !== false,
      printerControls: next.printerControls !== false,
      sdCard: next.sdCard !== false,
    };

    const osd = $("telemetryOsd");
    const btnLight = $("btnLight");
    const btnCtrl = $("btnControls");
    const btnSd = $("btnSdCard");
    const ctrlPop = $("ctrlPopover");
    const sdBack = $("sdBackdrop");

    if (osd && !flags.telemetryOsd) osd.classList.add("hidden");
    if (btnLight) btnLight.classList.toggle("hidden", !flags.printerControls);
    if (btnCtrl) btnCtrl.classList.toggle("hidden", !flags.printerControls);
    if (ctrlPop && !flags.printerControls) ctrlPop.classList.add("hidden");
    if (btnSd) btnSd.classList.toggle("hidden", !flags.sdCard);
    if (sdBack && !flags.sdCard) sdBack.classList.add("hidden");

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

      const btnLight = $("btnLight");
      if (btnLight) btnLight.classList.toggle("active", lightOn);

      document.querySelectorAll("[data-speed-lvl]").forEach((b) => {
        b.classList.toggle("active", Number(b.getAttribute("data-speed-lvl")) === Number(t.speed_level));
      });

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
          // CSP uyumlu: renk sadece guvenli hex ise SVG fill ile cizilir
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
    setTimeout(pollTelemetry, 400);
    return true;
  }

  function toggleLight() {
    if (!flags.printerControls) return;
    const nextAction = lightOn ? "light_off" : "light_on";
    sendCmd(nextAction, null, lightOn ? "Kabin ışığı kapatıldı." : "Kabin ışığı açıldı.");
  }

  async function loadSdDir(dir) {
    currentSdDir = dir || "/timelapse";
    document.querySelectorAll("[data-sd-dir]").forEach((b) => {
      b.classList.toggle("active", b.getAttribute("data-sd-dir") === currentSdDir);
    });
    const listEl = $("sdList");
    const statusEl = $("sdStatus");
    if (!listEl) return;
    listEl.innerHTML = "";
    statusEl.textContent = "SD kart okunuyor (FTPS 990)...";

    const { ok, data } = await postJson("/api/sd/list", { path: currentSdDir });
    if (!ok) {
      statusEl.textContent = data.error || "SD kart okunamadı.";
      return;
    }
    const items = data.items || [];
    statusEl.textContent = currentSdDir + " · " + items.length + " öğe";
    if (!items.length) {
      const empty = document.createElement("div");
      empty.className = "sd-empty";
      empty.textContent = "Bu klasörde dosya yok.";
      listEl.appendChild(empty);
      return;
    }

    items.forEach((item) => {
      const row = document.createElement("div");
      row.className = "sd-row";

      const info = document.createElement("div");
      info.className = "sd-info";
      const nameEl = document.createElement("strong");
      nameEl.textContent = (item.is_dir ? "📁 " : "📄 ") + item.name;
      const metaEl = document.createElement("span");
      metaEl.textContent = item.is_dir ? item.modified : formatBytes(item.size) + " · " + item.modified;
      info.appendChild(nameEl);
      info.appendChild(metaEl);

      const acts = document.createElement("div");
      acts.className = "sd-acts";
      if (item.is_dir) {
        const openBtn = document.createElement("button");
        openBtn.type = "button";
        openBtn.className = "btn sm";
        openBtn.textContent = "Aç";
        openBtn.addEventListener("click", () => loadSdDir(item.path));
        acts.appendChild(openBtn);
      } else {
        const dlBtn = document.createElement("button");
        dlBtn.type = "button";
        dlBtn.className = "btn sm primary";
        dlBtn.textContent = "İndir";
        dlBtn.addEventListener("click", async () => {
          dlBtn.disabled = true;
          dlBtn.textContent = "...";
          const res = await postJson("/api/sd/download", { path: item.path });
          dlBtn.disabled = false;
          dlBtn.textContent = "İndir";
          if (res.ok) {
            if (hooks) hooks.showToast("İndirildi: sd_downloads/" + res.data.filename, true);
          } else if (hooks) {
            hooks.showToast(res.data.error || "İndirme başarısız.", false);
          }
        });

        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "btn sm danger";
        delBtn.textContent = "Sil";
        delBtn.addEventListener("click", async () => {
          if (delBtn.getAttribute("data-armed") !== "1") {
            delBtn.setAttribute("data-armed", "1");
            delBtn.textContent = "Emin misin?";
            setTimeout(() => {
              delBtn.removeAttribute("data-armed");
              delBtn.textContent = "Sil";
            }, 3500);
            return;
          }
          delBtn.disabled = true;
          const res = await postJson("/api/sd/delete", { path: item.path });
          if (res.ok) {
            if (hooks) hooks.showToast("Silindi: " + item.name, true);
            loadSdDir(currentSdDir);
          } else {
            delBtn.disabled = false;
            delBtn.textContent = "Sil";
            if (hooks) hooks.showToast(res.data.error || "Silinemedi.", false);
          }
        });

        acts.appendChild(dlBtn);
        acts.appendChild(delBtn);
      }

      row.appendChild(info);
      row.appendChild(acts);
      listEl.appendChild(row);
    });
  }

  function closePopovers() {
    const pop = $("ctrlPopover");
    if (pop) pop.classList.add("hidden");
  }

  function closeSdModal() {
    const sd = $("sdBackdrop");
    if (sd) sd.classList.add("hidden");
  }

  function init(callbacks) {
    hooks = callbacks;

    const btnLight = $("btnLight");
    if (btnLight) {
      btnLight.addEventListener("click", (e) => {
        e.stopPropagation();
        toggleLight();
      });
    }

    const btnCtrl = $("btnControls");
    const ctrlPop = $("ctrlPopover");
    if (btnCtrl && ctrlPop) {
      btnCtrl.addEventListener("click", (e) => {
        e.stopPropagation();
        ctrlPop.classList.toggle("hidden");
      });
      ctrlPop.addEventListener("click", (e) => e.stopPropagation());
    }

    const btnPausePrint = $("btnPrintPause");
    if (btnPausePrint) btnPausePrint.addEventListener("click", () => sendCmd("pause", null, "Baskı duraklatma gönderildi."));
    const btnResumePrint = $("btnPrintResume");
    if (btnResumePrint) btnResumePrint.addEventListener("click", () => sendCmd("resume", null, "Baskı devam komutu gönderildi."));
    const btnStopPrint = $("btnPrintStop");
    if (btnStopPrint) {
      btnStopPrint.addEventListener("click", () => {
        if (!stopArmed) {
          stopArmed = true;
          btnStopPrint.textContent = "Onayla (Durdur)";
          clearTimeout(stopArmTimer);
          stopArmTimer = setTimeout(() => {
            stopArmed = false;
            btnStopPrint.textContent = "Durdur";
          }, 3500);
          return;
        }
        stopArmed = false;
        btnStopPrint.textContent = "Durdur";
        sendCmd("stop", null, "Baskı durdurma komutu gönderildi.");
      });
    }

    document.querySelectorAll("[data-speed-lvl]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const lvl = Number(btn.getAttribute("data-speed-lvl"));
        sendCmd("speed", lvl, "Hız modu güncellendi.");
      });
    });

    const btnSetNoz = $("btnSetNozzle");
    if (btnSetNoz) {
      btnSetNoz.addEventListener("click", () => {
        const v = Number($("inpNozzleTemp").value) || 0;
        sendCmd("nozzle", v, "Nozul hedefi: " + v + "°C");
      });
    }
    const btnSetBed = $("btnSetBed");
    if (btnSetBed) {
      btnSetBed.addEventListener("click", () => {
        const v = Number($("inpBedTemp").value) || 0;
        sendCmd("bed", v, "Tabla hedefi: " + v + "°C");
      });
    }
    const btnSetFan = $("btnSetFan");
    if (btnSetFan) {
      btnSetFan.addEventListener("click", () => {
        const v = Number($("inpFanPct").value) || 0;
        sendCmd("fan", v, "Fan hızı: %" + v);
      });
    }

    // SD Kart modali
    const btnSd = $("btnSdCard");
    const sdBack = $("sdBackdrop");
    if (btnSd && sdBack) {
      btnSd.addEventListener("click", (e) => {
        e.stopPropagation();
        closePopovers();
        sdBack.classList.remove("hidden");
        loadSdDir(currentSdDir);
      });
      sdBack.addEventListener("click", (e) => {
        if (e.target === sdBack) closeSdModal();
      });
    }
    const btnSdClose = $("btnSdClose");
    if (btnSdClose) btnSdClose.addEventListener("click", closeSdModal);
    const btnSdRefresh = $("btnSdRefresh");
    if (btnSdRefresh) btnSdRefresh.addEventListener("click", () => loadSdDir(currentSdDir));
    document.querySelectorAll("[data-sd-dir]").forEach((btn) => {
      btn.addEventListener("click", () => loadSdDir(btn.getAttribute("data-sd-dir")));
    });

    document.addEventListener("click", closePopovers);
    setInterval(() => {
      if (!document.hidden) pollTelemetry();
    }, 2500);
  }

  return {
    init,
    syncFeatureFlags,
    toggleLight,
    closePopovers,
    closeSdModal,
  };
})();
