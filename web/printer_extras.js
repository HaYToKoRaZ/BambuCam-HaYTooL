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
  let vidState = {
    path: "",
    name: "",
    frameCount: 0,
    fps: 30,
    idx: 0,
    playing: false,
    speed: 1,
    timer: null,
    loadingFrame: false,
    token: 0,
  };
  let hooks = null;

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
  // Entegre Bambu AVI Timelapse Oynatici
  // =========================================================================
  function stopVidPlayback() {
    vidState.playing = false;
    if (vidState.timer) {
      clearTimeout(vidState.timer);
      vidState.timer = null;
    }
    if ($("btnVidPlay")) $("btnVidPlay").textContent = "▶ Oynat";
  }

  function updateVidCounter() {
    if ($("vidCounter")) {
      const cur = vidState.frameCount > 0 ? vidState.idx + 1 : 0;
      $("vidCounter").textContent = cur + " / " + vidState.frameCount;
    }
    if ($("vidScrubber")) {
      $("vidScrubber").value = String(vidState.idx);
    }
  }

  function showVidFrame(index, onDone) {
    if (vidState.frameCount <= 0) return;
    const clamped = Math.max(0, Math.min(vidState.frameCount - 1, index));
    vidState.idx = clamped;
    updateVidCounter();

    const myToken = vidState.token;
    const url = "/api/sd/video/frame?idx=" + clamped + "&v=" + myToken;
    const loader = new Image();
    loader.onload = () => {
      if (myToken !== vidState.token) return;
      const stageImg = $("vidStageImg");
      if (stageImg) {
        stageImg.src = url;
        stageImg.classList.remove("hidden");
      }
      if ($("vidLoader")) $("vidLoader").classList.add("hidden");
      if (onDone) onDone();
    };
    loader.onerror = () => {
      if (myToken !== vidState.token) return;
      if (onDone) onDone();
    };
    loader.src = url;
  }

  function scheduleNextVidFrame() {
    if (!vidState.playing || vidState.frameCount <= 0) return;
    const baseDelay = 1000 / Math.max(1, vidState.fps * vidState.speed);
    const delay = Math.max(16, Math.round(baseDelay));
    vidState.timer = setTimeout(() => {
      if (!vidState.playing) return;
      const nextIdx = (vidState.idx + 1) % vidState.frameCount;
      showVidFrame(nextIdx, () => {
        if (vidState.playing) scheduleNextVidFrame();
      });
    }, delay);
  }

  function toggleVidPlay() {
    if (vidState.frameCount <= 0) return;
    if (vidState.playing) {
      stopVidPlayback();
    } else {
      vidState.playing = true;
      if ($("btnVidPlay")) $("btnVidPlay").textContent = "⏸ Duraklat";
      scheduleNextVidFrame();
    }
  }

  function closeVidModal() {
    stopVidPlayback();
    vidState.token += 1;
    if ($("vidBackdrop")) $("vidBackdrop").classList.add("hidden");
  }

  async function openVidPlayer(remotePath, name) {
    hideThumbZoom();
    stopVidPlayback();
    vidState.token += 1;
    const myToken = vidState.token;
    vidState.path = remotePath;
    vidState.name = name || remotePath.split("/").pop() || "Timelapse";
    vidState.frameCount = 0;
    vidState.idx = 0;

    if ($("vidTitle")) $("vidTitle").textContent = vidState.name;
    if ($("vidMeta")) $("vidMeta").textContent = "Yükleniyor...";
    if ($("vidStageImg")) $("vidStageImg").classList.add("hidden");
    if ($("vidLoader")) {
      $("vidLoader").textContent = "Video SD karttan indiriliyor ve kareler çözülüyor...";
      $("vidLoader").classList.remove("hidden");
    }
    if ($("vidScrubber")) {
      $("vidScrubber").max = "0";
      $("vidScrubber").value = "0";
    }
    updateVidCounter();
    if ($("vidBackdrop")) $("vidBackdrop").classList.remove("hidden");

    const { ok, data } = await postJson("/api/sd/video/load", { path: remotePath });
    if (myToken !== vidState.token) return;
    if (!ok) {
      if ($("vidLoader")) $("vidLoader").textContent = data.error || "Video açılamadı.";
      if ($("vidMeta")) $("vidMeta").textContent = "Hata";
      return;
    }

    vidState.frameCount = Number(data.frame_count) || 0;
    vidState.fps = Number(data.fps) || 30;
    if ($("vidScrubber")) $("vidScrubber").max = String(Math.max(0, vidState.frameCount - 1));
    if ($("vidMeta")) {
      $("vidMeta").textContent =
        vidState.frameCount + " kare · " + Math.round(vidState.fps) + " fps · " + formatBytes(data.size_bytes);
    }

    showVidFrame(0, () => {
      if (myToken !== vidState.token) return;
      toggleVidPlay();
    });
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
    status.textContent = "SD karttan timelapse videoları yükleniyor...";

    // ESP32 FTPS tek baglanti sever: once /timelapse, sonra /timelapse/thumbnail sirayla cek
    const vidRes = await postJson("/api/sd/list", { path: "/timelapse" });
    if (!vidRes.ok) {
      status.textContent = vidRes.data.error || "Timelapse klasörü okunamadı.";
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
    status.textContent = videos.length + " video";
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
      empty.textContent = "SD karttaki /timelapse klasöründe henüz video yok.";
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
      playBtn.textContent = "▶ İzle";
      playBtn.addEventListener("click", () => openVidPlayer(vid.path, vid.name));
      thumbWrap.classList.add("clickable");
      thumbWrap.addEventListener("click", () => openVidPlayer(vid.path, vid.name));

      const dlBtn = document.createElement("button");
      dlBtn.type = "button";
      dlBtn.className = "btn sm";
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
      moreBtn.textContent = "Daha Fazla Göster (" + (videos.length - tlRenderLimit) + " video daha)";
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
    btn.textContent = mode === "grid" ? "☰ Liste" : "⊞ Kartlar";
  }

  function makeSdActionButtons(item) {
    const acts = document.createElement("div");
    acts.className = "sd-acts";
    if (item.is_dir) {
      const openBtn = document.createElement("button");
      openBtn.type = "button";
      openBtn.className = "btn sm";
      openBtn.textContent = "Aç →";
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
      playBtn.textContent = "▶ İzle";
      playBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        openVidPlayer(item.path, item.name);
      });
      acts.appendChild(playBtn);
    }

    const dlBtn = document.createElement("button");
    dlBtn.type = "button";
    dlBtn.className = isVideo ? "btn sm" : "btn sm primary";
    dlBtn.textContent = "İndir";
    dlBtn.addEventListener("click", async (e) => {
      e.stopPropagation();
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
    delBtn.addEventListener("click", async (e) => {
      e.stopPropagation();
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
      empty.textContent = q ? "Aramayla eşleşen dosya yok." : "Bu klasörde dosya yok.";
      listEl.appendChild(empty);
      return;
    }

    const visibleItems = mode === "grid" ? filtered.slice(0, sdRenderLimit) : filtered;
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
            media.addEventListener("click", () => openVidPlayer(item.path, item.name));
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

      // Liste gorunumu (gorsel varsa kucuk onizleme ile)
      const row = document.createElement("div");
      row.className = "sd-row" + (item.is_dir ? " clickable" : "");
      if (item.is_dir) {
        row.addEventListener("click", () => loadSdDir(item.path));
      }

      if (thumbPath) {
        const src = "/api/sd/thumb?path=" + encodeURIComponent(thumbPath);
        const mini = document.createElement("img");
        mini.className = "sd-row-thumb";
        mini.loading = "lazy";
        mini.alt = "";
        mini.src = src;
        attachThumbZoom(mini, src, item.name);
        row.appendChild(mini);
      } else {
        const badgeInfo = fileBadge(item);
        const badge = document.createElement("span");
        badge.className = "sd-badge " + badgeInfo.cls;
        badge.textContent = badgeInfo.txt;
        row.appendChild(badge);
      }

      const info = document.createElement("div");
      info.className = "sd-info";
      const nameEl = document.createElement("strong");
      nameEl.textContent = item.name;
      nameEl.title = item.path;
      const metaEl = document.createElement("span");
      metaEl.textContent = item.is_dir ? item.modified : formatBytes(item.size) + " · " + item.modified;
      info.appendChild(nameEl);
      info.appendChild(metaEl);

      row.appendChild(info);
      row.appendChild(makeSdActionButtons(item));
      listEl.appendChild(row);
    });

    if (mode === "grid" && filtered.length > sdRenderLimit) {
      const moreWrap = document.createElement("div");
      moreWrap.className = "sd-more-wrap";
      const moreBtn = document.createElement("button");
      moreBtn.type = "button";
      moreBtn.className = "btn sm";
      moreBtn.textContent = "Daha Fazla Göster (" + (filtered.length - sdRenderLimit) + " öğe daha)";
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
    if (statusEl) statusEl.textContent = "Okunuyor...";
    if ($("sdList")) $("sdList").innerHTML = "";

    const { ok, data } = await postJson("/api/sd/list", { path: currentSdDir });
    if (!ok) {
      if (statusEl) statusEl.textContent = data.error || "SD kart okunamadı.";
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
    if (statusEl) statusEl.textContent = visibleCount + " öğe";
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
    if ($("sdBackdrop")) {
      $("sdBackdrop").classList.remove("hidden");
      loadSdDir(dir || currentSdDir || "/timelapse");
    }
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

    // Entegre AVI Timelapse Oynatici olaylari
    if ($("vidBackdrop")) {
      $("vidBackdrop").addEventListener("click", (e) => {
        if (e.target === $("vidBackdrop")) closeVidModal();
      });
    }
    if ($("btnVidClose")) $("btnVidClose").addEventListener("click", closeVidModal);
    if ($("btnVidPlay")) $("btnVidPlay").addEventListener("click", toggleVidPlay);
    if ($("btnVidPrev")) {
      $("btnVidPrev").addEventListener("click", () => {
        stopVidPlayback();
        showVidFrame(vidState.idx - 1);
      });
    }
    if ($("btnVidNext")) {
      $("btnVidNext").addEventListener("click", () => {
        stopVidPlayback();
        showVidFrame(vidState.idx + 1);
      });
    }
    if ($("vidScrubber")) {
      $("vidScrubber").addEventListener("input", () => {
        stopVidPlayback();
        showVidFrame(Number($("vidScrubber").value) || 0);
      });
    }
    document.querySelectorAll("[data-vid-speed]").forEach((btn) => {
      btn.addEventListener("click", () => {
        vidState.speed = Number(btn.getAttribute("data-vid-speed")) || 1;
        document.querySelectorAll("[data-vid-speed]").forEach((b) => b.classList.remove("active"));
        btn.classList.add("active");
      });
    });
    if ($("btnVidSnap")) {
      $("btnVidSnap").addEventListener("click", async () => {
        const res = await postJson("/api/sd/video/snap", { idx: vidState.idx });
        if (res.ok && hooks) {
          hooks.showToast("Kare kaydedildi: " + res.data.filename, true);
        } else if (hooks) {
          hooks.showToast(res.data.error || "Kare kaydedilemedi.", false);
        }
      });
    }
    if ($("btnVidDownload")) {
      $("btnVidDownload").addEventListener("click", async () => {
        if (!vidState.path) return;
        const btn = $("btnVidDownload");
        btn.disabled = true;
        btn.textContent = "İndiriliyor...";
        const res = await postJson("/api/sd/download", { path: vidState.path });
        btn.disabled = false;
        btn.textContent = "⬇ İndir";
        if (res.ok && hooks) {
          hooks.showToast("İndirildi: sd_downloads/" + res.data.filename, true);
        } else if (hooks) {
          hooks.showToast(res.data.error || "İndirme başarısız.", false);
        }
      });
    }

    setInterval(() => {
      if (!document.hidden) pollTelemetry();
    }, 2500);

    window.__bambuOpenSd = () => openSdModal("/timelapse");
  }

  return {
    init,
    syncFeatureFlags,
    toggleLight,
    openSdModal,
    closeCtrlModal,
    closeSdModal,
    closeTlModal,
    closeVidModal,
  };
})();
