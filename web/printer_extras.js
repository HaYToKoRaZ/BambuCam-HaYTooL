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
  let hooks = null;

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
    sendCmd(nextAction, null, lightOn ? "Kabin ışığı kapatıldı." : "Kabin ışığı açıldı.");
  }

  // =========================================================================
  // SD Timelapse Galerisi (Thumbnail Kartlariyla)
  // =========================================================================
  async function loadTimelapseGallery() {
    const grid = $("tlGrid");
    const status = $("tlGalleryStatus");
    if (!grid) return;
    grid.innerHTML = "";
    status.textContent = "SD karttan timelapse videoları yükleniyor...";

    const [vidRes, thumbRes] = await Promise.all([
      postJson("/api/sd/list", { path: "/timelapse" }),
      postJson("/api/sd/list", { path: "/timelapse/thumbnail" }),
    ]);

    if (!vidRes.ok) {
      status.textContent = vidRes.data.error || "Timelapse klasörü okunamadı.";
      return;
    }

    const videos = (vidRes.data.items || []).filter(
      (i) => !i.is_dir && /\.(mp4|avi|mkv)$/i.test(i.name)
    );
    const thumbMap = new Map();
    if (thumbRes.ok) {
      (thumbRes.data.items || []).forEach((t) => {
        if (!t.is_dir) {
          const base = t.name.replace(/\.[^.]+$/, "").toLowerCase();
          thumbMap.set(base, t.path);
        }
      });
    }

    status.textContent = videos.length + " video";
    if (!videos.length) {
      const empty = document.createElement("div");
      empty.className = "sd-empty";
      empty.textContent = "SD karttaki /timelapse klasöründe henüz video yok.";
      grid.appendChild(empty);
      return;
    }

    videos.forEach((vid) => {
      const base = vid.name.replace(/\.[^.]+$/, "").toLowerCase();
      const thumbPath = thumbMap.get(base) || null;

      const card = document.createElement("div");
      card.className = "tl-card";

      const thumbWrap = document.createElement("div");
      thumbWrap.className = "tl-thumb";
      if (thumbPath) {
        const img = document.createElement("img");
        img.loading = "lazy";
        img.alt = vid.name;
        img.src = "/api/sd/thumb?path=" + encodeURIComponent(thumbPath);
        thumbWrap.appendChild(img);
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

      const dlBtn = document.createElement("button");
      dlBtn.type = "button";
      dlBtn.className = "btn sm primary";
      dlBtn.textContent = "İndir";
      dlBtn.addEventListener("click", async () => {
        dlBtn.disabled = true;
        dlBtn.textContent = "İndiriliyor...";
        const res = await postJson("/api/sd/download", { path: vid.path });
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
        const res = await postJson("/api/sd/delete", { path: vid.path });
        if (res.ok) {
          if (hooks) hooks.showToast("Silindi: " + vid.name, true);
          loadTimelapseGallery();
        } else {
          delBtn.disabled = false;
          delBtn.textContent = "Sil";
          if (hooks) hooks.showToast(res.data.error || "Silinemedi.", false);
        }
      });

      acts.appendChild(dlBtn);
      acts.appendChild(delBtn);
      body.appendChild(title);
      body.appendChild(date);
      body.appendChild(acts);
      card.appendChild(thumbWrap);
      card.appendChild(body);
      grid.appendChild(card);
    });
  }

  // =========================================================================
  // Modern SD Kart Dosya Yoneticisi
  // =========================================================================
  function renderSdItems() {
    const listEl = $("sdList");
    if (!listEl) return;
    listEl.innerHTML = "";
    const q = ($("sdSearch") ? $("sdSearch").value : "").trim().toLowerCase();
    const filtered = q
      ? currentSdItems.filter((i) => i.name.toLowerCase().includes(q))
      : currentSdItems;

    if (!filtered.length) {
      const empty = document.createElement("div");
      empty.className = "sd-empty";
      empty.textContent = q ? "Aramayla eşleşen dosya yok." : "Bu klasörde dosya yok.";
      listEl.appendChild(empty);
      return;
    }

    filtered.forEach((item) => {
      const row = document.createElement("div");
      row.className = "sd-row";

      const badgeInfo = fileBadge(item);
      const badge = document.createElement("span");
      badge.className = "sd-badge " + badgeInfo.cls;
      badge.textContent = badgeInfo.txt;

      const info = document.createElement("div");
      info.className = "sd-info";
      const nameEl = document.createElement("strong");
      nameEl.textContent = item.name;
      nameEl.title = item.path;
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
        openBtn.textContent = "Aç →";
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

      row.appendChild(badge);
      row.appendChild(info);
      row.appendChild(acts);
      listEl.appendChild(row);
    });
  }

  async function loadSdDir(dir) {
    currentSdDir = dir || "/timelapse";
    if ($("sdBreadcrumb")) $("sdBreadcrumb").textContent = currentSdDir;
    document.querySelectorAll("[data-sd-dir]").forEach((b) => {
      b.classList.toggle("active", b.getAttribute("data-sd-dir") === currentSdDir);
    });
    const statusEl = $("sdStatus");
    if (statusEl) statusEl.textContent = "Okunuyor...";
    if ($("sdList")) $("sdList").innerHTML = "";

    const { ok, data } = await postJson("/api/sd/list", { path: currentSdDir });
    if (!ok) {
      if (statusEl) statusEl.textContent = data.error || "SD kart okunamadı.";
      return;
    }
    currentSdItems = data.items || [];
    if (statusEl) statusEl.textContent = currentSdItems.length + " öğe";
    renderSdItems();
  }

  function closeCtrlModal() {
    const el = $("ctrlBackdrop");
    if (el) el.classList.add("hidden");
  }
  function closeSdModal() {
    const el = $("sdBackdrop");
    if (el) el.classList.add("hidden");
  }
  function closeTlModal() {
    const el = $("tlBackdrop");
    if (el) el.classList.add("hidden");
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
    if ($("sdSearch")) $("sdSearch").addEventListener("input", renderSdItems);
    document.querySelectorAll("[data-sd-dir]").forEach((btn) => {
      btn.addEventListener("click", () => loadSdDir(btn.getAttribute("data-sd-dir")));
    });

    setInterval(() => {
      if (!document.hidden) pollTelemetry();
    }, 2500);
  }

  return {
    init,
    syncFeatureFlags,
    toggleLight,
    closeCtrlModal,
    closeSdModal,
    closeTlModal,
  };
})();
