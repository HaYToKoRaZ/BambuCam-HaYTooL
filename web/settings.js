// Moduler Ayarlar, Coklu Yazici, Timelapse, Autostart & Guncelleme Yoneticisi
window.BambuSettings = (function () {
  let state = {
    langPref: "auto",
    theme: "green",
    colorMode: "auto",
    autoPauseBg: false,
    autoResumeFg: true,
    startMinimized: false,
    autostartEnabled: false,
    notifyConnection: true,
    timelapseEnabled: false,
    timelapseMode: "interval",
    timelapseInterval: 30,
    timelapseLayout: "hourly",
    checkUpdates: true,
    trayHoverPreview: true,
    trayHoverW: 460,
    trayHoverH: 260,
    lockAspectRatio: true,
    enableTelemetryOsd: true,
    enablePrinterControls: true,
    enableSdCard: true,
    localSubnetPrefix: "",
    printers: [],
    activePrinterId: "",
  };

  const mqLight = window.matchMedia("(prefers-color-scheme: light)");

  let selectedDetectedIndex = null;
  let detectedPrintersCache = [];
  let hooks = null;

  const $ = (id) => document.getElementById(id);

  function getLang() {
    return window.resolveBambuLang(state.langPref);
  }

  function t(key) {
    const code = getLang();
    const dict = window.BAMBU_I18N[code] || window.BAMBU_I18N.en;
    return dict[key] || window.BAMBU_I18N.en[key] || key;
  }

  function showMsg(text, ok) {
    const el = $("modalMsg");
    el.textContent = text;
    el.className = "msg " + (ok ? "ok" : "err");
  }

  function clearMsg() {
    const el = $("modalMsg");
    el.className = "msg hidden";
    el.textContent = "";
  }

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

  async function saveUiPrefs(partial) {
    const { ok, data } = await postJson("/api/config", partial);
    if (!ok && data.error && hooks) {
      hooks.showToast(data.error, false);
    }
    return ok;
  }

  function applyTheme(theme) {
    state.theme = theme || "green";
    document.body.setAttribute("data-theme", state.theme);
    document.querySelectorAll("#themeMenu .drop-item").forEach((el) => {
      el.classList.toggle("active", el.getAttribute("data-theme-pick") === state.theme);
    });
  }

  function applyColorMode(mode) {
    state.colorMode = mode || "auto";
    const effective =
      state.colorMode === "auto" ? (mqLight.matches ? "light" : "dark") : state.colorMode;
    document.body.setAttribute("data-color-mode", effective);
    const labelMap = { auto: "Auto", dark: "Koyu", light: "Açık" };
    const cur = $("modeDropCurrent");
    if (cur) cur.textContent = labelMap[state.colorMode] || "Auto";
    document.querySelectorAll("#modeMenu .drop-item").forEach((el) => {
      el.classList.toggle("active", el.getAttribute("data-mode-pick") === state.colorMode);
    });
  }

  mqLight.addEventListener("change", () => {
    if (state.colorMode === "auto") applyColorMode("auto");
  });

  function closeDropdowns() {
    $("langMenu").classList.add("hidden");
    $("modeMenu").classList.add("hidden");
    $("themeMenu").classList.add("hidden");
  }

  function renderLangDropdown() {
    const menu = $("langMenu");
    const current = $("langDropCurrent");
    menu.innerHTML = "";
    const langs = window.BAMBU_LANGS || [];
    const activeItem = langs.find((l) => l.code === state.langPref) || langs[0];
    if (activeItem) {
      current.innerHTML = (activeItem.svg || "") + "<span>" + activeItem.label + "</span>";
    }
    langs.forEach((item) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "drop-item" + (state.langPref === item.code ? " active" : "");
      btn.innerHTML = (item.svg || "") + "<span>" + item.label + "</span>";
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        state.langPref = item.code;
        renderLangDropdown();
        if (hooks) hooks.applyTranslations();
        const effLang = getLang();
        if (window.BambuPrinterExtras) window.BambuPrinterExtras.applyLanguage(effLang);
        if (window.ipc && typeof window.ipc.postMessage === "function") {
          window.ipc.postMessage(JSON.stringify({ cmd: "set_lang", lang: effLang }));
        }
        closeDropdowns();
        saveUiPrefs({ language: state.langPref });
      });
      menu.appendChild(btn);
    });
  }

  function selectTab(tabName) {
    document.querySelectorAll(".seg-tab").forEach((btn) => {
      btn.classList.toggle("active", btn.getAttribute("data-tab") === tabName);
    });
    document.querySelectorAll(".tab-pane").forEach((pane) => {
      pane.classList.toggle("hidden", pane.id !== "pane-" + tabName);
    });
  }

  function setCredsHiddenUi(hidden, desc) {
    $("bambuAutoBadge").classList.toggle("hidden", !hidden);
    $("manualCredsWrap").classList.toggle("hidden", hidden);
    $("bambuAutoDesc").textContent = desc || t("credsProtectedDesc");
  }

  function renderPrintersUI() {
    // 1. Ust bardaki hizli yazici degistirici (2+ yazici varsa gorunur)
    const quickWrap = $("printerTabs");
    if (quickWrap) {
      quickWrap.innerHTML = "";
      if (state.printers.length >= 2) {
        quickWrap.classList.remove("hidden");
        state.printers.forEach((p) => {
          const btn = document.createElement("button");
          btn.type = "button";
          btn.className = "printer-pill" + (p.active ? " active" : "");
          btn.textContent = p.name;
          btn.title = p.ip;
          btn.addEventListener("click", async (e) => {
            e.stopPropagation();
            if (p.active) return;
            const { ok } = await postJson("/api/printers/switch", { id: p.id });
            if (ok) {
              await loadFromServer(false);
              if (hooks) hooks.onStreamReload();
            }
          });
          quickWrap.appendChild(btn);
        });
      } else {
        quickWrap.classList.add("hidden");
      }
    }

    // 2. Ayarlar icindeki yazici profilleri listesi
    const listWrap = $("printerProfilesList");
    if (!listWrap) return;
    listWrap.innerHTML = "";
    state.printers.forEach((p) => {
      const chip = document.createElement("div");
      chip.className = "profile-chip" + (p.active ? " active" : "");

      const selectBtn = document.createElement("button");
      selectBtn.type = "button";
      selectBtn.className = "profile-select";
      selectBtn.textContent = p.name + " (" + p.ip + ")";
      selectBtn.addEventListener("click", async () => {
        if (p.active) return;
        const { ok } = await postJson("/api/printers/switch", { id: p.id });
        if (ok) {
          await open();
          if (hooks) hooks.onStreamReload();
        }
      });
      chip.appendChild(selectBtn);

      if (state.printers.length > 1) {
        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "profile-del";
        delBtn.textContent = "×";
        delBtn.title = "Sil";
        delBtn.addEventListener("click", async () => {
          await postJson("/api/printers/delete", { id: p.id });
          await open();
          if (hooks) hooks.onStreamReload();
        });
        chip.appendChild(delBtn);
      }
      listWrap.appendChild(chip);
    });
  }

  function applyConfigData(cfg) {
    $("appVersion").textContent = "v" + (cfg.version || "1.0.1");
    state.langPref = cfg.language || "auto";
    state.autoPauseBg = Boolean(cfg.auto_pause_bg);
    if (cfg.system_lang) window.BAMBU_SYSTEM_LANG = cfg.system_lang;
    if (cfg.local_subnet_prefix) state.localSubnetPrefix = cfg.local_subnet_prefix;
    state.autoResumeFg = cfg.auto_resume_fg !== false;
    state.startMinimized = Boolean(cfg.start_minimized);
    state.autostartEnabled = Boolean(cfg.autostart_enabled);
    state.notifyConnection = Boolean(cfg.notify_connection);
    state.timelapseEnabled = Boolean(cfg.timelapse_enabled);
    state.timelapseMode = cfg.timelapse_mode || "interval";
    state.timelapseInterval = Number(cfg.timelapse_interval_sec) || 30;
    state.timelapseLayout = cfg.timelapse_folder_layout || "hourly";
    state.checkUpdates = Boolean(cfg.check_updates);
    state.trayHoverPreview = cfg.tray_hover_preview !== false;
    state.trayHoverW = Number(cfg.tray_hover_width) || 460;
    state.trayHoverH = Number(cfg.tray_hover_height) || 260;
    state.lockAspectRatio = cfg.lock_aspect_ratio !== false;
    state.enableTelemetryOsd = cfg.enable_telemetry_osd !== false;
    state.enablePrinterControls = Boolean(cfg.enable_printer_controls);
    state.enableSdCard = cfg.enable_sd_card !== false;
    state.printers = Array.isArray(cfg.printers) ? cfg.printers : [];
    state.activePrinterId = cfg.active_printer_id || "";
    if ($("inpIp") && state.localSubnetPrefix) {
      $("inpIp").placeholder = state.localSubnetPrefix + "x";
    }

    $("chkAutoPauseBg").checked = state.autoPauseBg;
    $("chkAutoResumeFg").checked = state.autoResumeFg;
    $("chkStartMinimized").checked = state.startMinimized;
    $("chkAutostart").checked = state.autostartEnabled;
    $("chkNotifyConn").checked = state.notifyConnection;
    $("chkTimelapse").checked = state.timelapseEnabled;
    $("selTimelapseMode").value = state.timelapseMode;
    $("inpTimelapseInterval").value = String(state.timelapseInterval);
    $("selTimelapseLayout").value = state.timelapseLayout;
    $("tlIntervalWrap").classList.toggle("hidden", state.timelapseMode === "full");
    $("chkCheckUpdates").checked = state.checkUpdates;
    $("chkTrayHover").checked = state.trayHoverPreview;
    $("inpHoverW").value = String(state.trayHoverW);
    $("inpHoverH").value = String(state.trayHoverH);
    $("chkLockAspect").checked = state.lockAspectRatio;
    if ($("chkTelemetryOsd")) $("chkTelemetryOsd").checked = state.enableTelemetryOsd;
    if ($("chkPrinterControls")) $("chkPrinterControls").checked = state.enablePrinterControls;
    if ($("chkSdCard")) $("chkSdCard").checked = state.enableSdCard;
    if (window.BambuPrinterExtras) {
      window.BambuPrinterExtras.syncFeatureFlags({
        telemetryOsd: state.enableTelemetryOsd,
        printerControls: state.enablePrinterControls,
        sdCard: state.enableSdCard,
      });
    }

    if (cfg.timelapse) {
      $("timelapseStat").textContent = cfg.timelapse.enabled
        ? cfg.timelapse.saved_count + " " + t("frames")
        : "";
    }

    applyTheme(cfg.theme || "green");
    applyColorMode(cfg.color_mode || "auto");
    renderLangDropdown();
    renderPrintersUI();
    if (hooks) {
      hooks.applyTranslations();
      if (window.BambuPrinterExtras) window.BambuPrinterExtras.applyLanguage(getLang());
      hooks.onRotatedLoaded(Boolean(cfg.rotated));
      if (cfg.auto_setup_notice) {
        hooks.showToast(cfg.auto_setup_notice, true);
      }
    }
  }

  async function loadFromServer(autoCheckUpdate = true) {
    try {
      const res = await fetch("/api/config", { cache: "no-store" });
      if (!res.ok) return null;
      const cfg = await res.json();
      applyConfigData(cfg);
      if (autoCheckUpdate && state.checkUpdates) {
        checkUpdatesNow(true);
      }
      return cfg;
    } catch (_) {
      renderLangDropdown();
      if (hooks) hooks.applyTranslations();
      return null;
    }
  }

  async function checkUpdatesNow(silent = false) {
    const badge = $("updateStatus");
    if (!silent) badge.textContent = "...";
    try {
      const res = await fetch("/api/update-check", { cache: "no-store" });
      const data = await res.json();
      if (!res.ok) {
        if (!silent) badge.textContent = data.error || "Error";
        return;
      }
      if (data.has_update) {
        badge.innerHTML =
          '<span class="upd-new">v' + data.latest_version + " " + t("updateAvailable") + "</span>";
        if (silent && hooks) {
          hooks.showToast("Yeni sürüm mevcut: v" + data.latest_version, true);
        }
      } else if (!silent) {
        badge.textContent = t("upToDate") + " (v" + data.current_version + ")";
      }
    } catch (_) {
      if (!silent) badge.textContent = "Error";
    }
  }

  async function open() {
    clearMsg();
    selectTab("printer");
    selectedDetectedIndex = null;
    $("printerPickerWrap").classList.add("hidden");
    $("addPrinterForm").classList.add("hidden");
    if (hooks) hooks.onModalOpen();

    const cfg = await loadFromServer(false);
    if (cfg) {
      const activeP = state.printers.find((p) => p.active);
      $("inpPrinterName").value = activeP ? activeP.name : "Yazıcı 1";
      $("inpIp").value = cfg.ip || state.localSubnetPrefix || "";
      $("inpPort").value = String(cfg.port || 6000);
      $("inpSnapshotDir").value = cfg.snapshot_dir || "";
      $("inpCode").value = "";
      $("inpSerial").value = "";

      const connected = hooks ? hooks.isConnected() : false;
      const shouldHideCreds = Boolean(connected || cfg.has_access_code || cfg.using_bambu_auto);
      setCredsHiddenUi(shouldHideCreds);
    }

    $("settingsBackdrop").classList.remove("hidden");
    const ipEl = $("inpIp");
    ipEl.focus();
    if (ipEl.value && ipEl.value.endsWith(".")) {
      ipEl.setSelectionRange(ipEl.value.length, ipEl.value.length);
    }
  }

  function close() {
    $("settingsBackdrop").classList.add("hidden");
    closeDropdowns();
    if (hooks) hooks.onModalClose();
  }

  function applySelectedDetected(printer, subnetPrefix) {
    if (!printer) return;
    selectedDetectedIndex = printer.index;
    $("inpCode").value = "";
    $("inpSerial").value = "";
    setCredsHiddenUi(true, printer.label + " — " + t("credsProtectedDesc"));

    const ipEl = $("inpIp");
    if (printer.ip) {
      ipEl.value = printer.ip;
    } else if (!ipEl.value.trim() || ipEl.value.trim().endsWith(".")) {
      const pref = subnetPrefix || state.localSubnetPrefix || "";
      if (pref) {
        ipEl.value = pref;
        ipEl.focus();
        ipEl.setSelectionRange(pref.length, pref.length);
      }
    }
    const nameEl = $("inpPrinterName");
    if (printer.name && (!nameEl.value.trim() || nameEl.value.trim() === "Yazıcı 1")) {
      nameEl.value = printer.name;
    }
    showMsg(printer.label, true);
  }

  function applyDetectedPrinters(printers, subnetPrefix) {
    detectedPrintersCache = printers || [];
    if (!detectedPrintersCache.length) return;
    applySelectedDetected(detectedPrintersCache[0], subnetPrefix);

    if (detectedPrintersCache.length > 1) {
      const sel = $("printerPicker");
      sel.innerHTML = "";
      detectedPrintersCache.forEach((p) => {
        const opt = document.createElement("option");
        opt.value = String(p.index);
        opt.textContent = p.label;
        sel.appendChild(opt);
      });
      $("printerPickerWrap").classList.remove("hidden");
    } else {
      $("printerPickerWrap").classList.add("hidden");
    }
  }

  function init(callbacks) {
    hooks = callbacks;

    document.querySelectorAll(".seg-tab").forEach((btn) => {
      btn.addEventListener("click", () => selectTab(btn.getAttribute("data-tab") || "printer"));
    });

    $("btnLangDrop").addEventListener("click", (e) => {
      e.stopPropagation();
      const isHidden = $("langMenu").classList.contains("hidden");
      closeDropdowns();
      if (isHidden) $("langMenu").classList.remove("hidden");
    });

    $("btnModeDrop").addEventListener("click", (e) => {
      e.stopPropagation();
      const isHidden = $("modeMenu").classList.contains("hidden");
      closeDropdowns();
      if (isHidden) $("modeMenu").classList.remove("hidden");
    });

    document.querySelectorAll("#modeMenu .drop-item").forEach((item) => {
      item.addEventListener("click", (e) => {
        e.stopPropagation();
        const mode = item.getAttribute("data-mode-pick") || "auto";
        applyColorMode(mode);
        closeDropdowns();
        saveUiPrefs({ color_mode: mode });
      });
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

    // Anlik kaydedilen tercih anahtarlari
    $("chkAutoPauseBg").addEventListener("change", (e) => {
      state.autoPauseBg = Boolean(e.target.checked);
      saveUiPrefs({ auto_pause_bg: state.autoPauseBg });
    });
    $("chkAutoResumeFg").addEventListener("change", (e) => {
      state.autoResumeFg = Boolean(e.target.checked);
      saveUiPrefs({ auto_resume_fg: state.autoResumeFg });
    });
    $("chkStartMinimized").addEventListener("change", (e) => {
      state.startMinimized = Boolean(e.target.checked);
      saveUiPrefs({ start_minimized: state.startMinimized });
    });
    $("chkAutostart").addEventListener("change", async (e) => {
      const next = Boolean(e.target.checked);
      const ok = await saveUiPrefs({ autostart_enabled: next });
      if (!ok) e.target.checked = !next;
      else state.autostartEnabled = next;
    });
    $("chkLockAspect").addEventListener("change", (e) => {
      state.lockAspectRatio = Boolean(e.target.checked);
      saveUiPrefs({ lock_aspect_ratio: state.lockAspectRatio });
    });
    if ($("chkTelemetryOsd")) {
      $("chkTelemetryOsd").addEventListener("change", (e) => {
        state.enableTelemetryOsd = Boolean(e.target.checked);
        saveUiPrefs({ enable_telemetry_osd: state.enableTelemetryOsd });
        if (window.BambuPrinterExtras) {
          window.BambuPrinterExtras.syncFeatureFlags({
            telemetryOsd: state.enableTelemetryOsd,
            printerControls: state.enablePrinterControls,
            sdCard: state.enableSdCard,
          });
        }
      });
    }
    if ($("chkPrinterControls")) {
      $("chkPrinterControls").addEventListener("change", (e) => {
        state.enablePrinterControls = Boolean(e.target.checked);
        saveUiPrefs({ enable_printer_controls: state.enablePrinterControls });
        if (window.BambuPrinterExtras) {
          window.BambuPrinterExtras.syncFeatureFlags({
            telemetryOsd: state.enableTelemetryOsd,
            printerControls: state.enablePrinterControls,
            sdCard: state.enableSdCard,
          });
        }
      });
    }
    if ($("chkSdCard")) {
      $("chkSdCard").addEventListener("change", (e) => {
        state.enableSdCard = Boolean(e.target.checked);
        saveUiPrefs({ enable_sd_card: state.enableSdCard });
        if (window.BambuPrinterExtras) {
          window.BambuPrinterExtras.syncFeatureFlags({
            telemetryOsd: state.enableTelemetryOsd,
            printerControls: state.enablePrinterControls,
            sdCard: state.enableSdCard,
          });
        }
      });
    }
    $("chkTrayHover").addEventListener("change", (e) => {
      state.trayHoverPreview = Boolean(e.target.checked);
      saveUiPrefs({ tray_hover_preview: state.trayHoverPreview });
    });
    const saveHoverSize = () => {
      const w = Math.max(220, Math.min(720, Number($("inpHoverW").value) || 340));
      const h = Math.max(124, Math.min(420, Number($("inpHoverH").value) || 192));
      $("inpHoverW").value = String(w);
      $("inpHoverH").value = String(h);
      state.trayHoverW = w;
      state.trayHoverH = h;
      saveUiPrefs({ tray_hover_width: w, tray_hover_height: h });
    };
    $("inpHoverW").addEventListener("change", saveHoverSize);
    $("inpHoverH").addEventListener("change", saveHoverSize);
    document.querySelectorAll("[data-hover-preset]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const [w, h] = btn.getAttribute("data-hover-preset").split("x").map(Number);
        $("inpHoverW").value = String(w);
        $("inpHoverH").value = String(h);
        saveHoverSize();
      });
    });
    $("chkNotifyConn").addEventListener("change", (e) => {
      state.notifyConnection = Boolean(e.target.checked);
      saveUiPrefs({ notify_connection: state.notifyConnection });
    });
    $("chkTimelapse").addEventListener("change", (e) => {
      state.timelapseEnabled = Boolean(e.target.checked);
      const interval = Math.max(5, Number($("inpTimelapseInterval").value) || 30);
      state.timelapseInterval = interval;
      saveUiPrefs({
        timelapse_enabled: state.timelapseEnabled,
        timelapse_mode: state.timelapseMode,
        timelapse_interval_sec: interval,
        timelapse_folder_layout: state.timelapseLayout,
      });
    });
    $("selTimelapseMode").addEventListener("change", (e) => {
      state.timelapseMode = e.target.value;
      $("tlIntervalWrap").classList.toggle("hidden", state.timelapseMode === "full");
      saveUiPrefs({ timelapse_mode: state.timelapseMode });
    });
    $("inpTimelapseInterval").addEventListener("change", (e) => {
      const interval = Math.max(5, Math.min(3600, Number(e.target.value) || 30));
      e.target.value = String(interval);
      state.timelapseInterval = interval;
      saveUiPrefs({ timelapse_interval_sec: interval });
    });
    $("selTimelapseLayout").addEventListener("change", (e) => {
      state.timelapseLayout = e.target.value;
      saveUiPrefs({ timelapse_folder_layout: state.timelapseLayout });
    });
    $("chkCheckUpdates").addEventListener("change", (e) => {
      state.checkUpdates = Boolean(e.target.checked);
      saveUiPrefs({ check_updates: state.checkUpdates });
      if (state.checkUpdates) checkUpdatesNow(false);
    });
    $("btnCheckUpdateNow").addEventListener("click", () => checkUpdatesNow(false));

    // Yeni yazici ekleme formu
    $("btnShowAddPrinter").addEventListener("click", () => {
      $("addPrinterForm").classList.toggle("hidden");
    });
    $("btnAddPrinterSave").addEventListener("click", async () => {
      const name = $("inpNewName").value.trim();
      const ip = $("inpNewIp").value.trim();
      const access_code = $("inpNewCode").value.trim();
      if (!ip) {
        showMsg("IP?", false);
        return;
      }
      const { ok, data } = await postJson("/api/printers/add", { name, ip, port: 6000, access_code });
      if (!ok) {
        showMsg(data.error || "Error", false);
        return;
      }
      $("inpNewName").value = "";
      $("inpNewIp").value = "";
      $("inpNewCode").value = "";
      $("addPrinterForm").classList.add("hidden");
      await open();
      if (hooks) hooks.onStreamReload();
    });

    // Modal ac/kapa & butonlar
    const verBtn = $("appVersion");
    if (verBtn) {
      verBtn.addEventListener("click", () => {
        if (window.ipc && typeof window.ipc.postMessage === "function") {
          if (hooks) hooks.sendIpc("open_github");
        } else {
          window.open("https://github.com/HaYToKoRaZ/BambuCam-HaYTooL", "_blank", "noopener");
        }
      });
    }
    const fbBtn = $("btnFeedback");
    const updBtn = $("btnAutoUpdate");
    if (updBtn) {
      updBtn.addEventListener("click", async () => {
        const origLabel = t("btnUpdate");
        updBtn.disabled = true;
        updBtn.textContent = "...";
        try {
          const checkRes = await fetch("/api/update-check", { cache: "no-store" });
          const info = await checkRes.json();
          if (!checkRes.ok) {
            if (hooks) hooks.showToast(info.error || "Error", false);
            return;
          }
          if (!info.has_update) {
            if (hooks) hooks.showToast(t("upToDate") + " (v" + info.current_version + ")", true);
            return;
          }
          updBtn.textContent = "v" + info.latest_version + "...";
          const inst = await postJson("/api/update-install", {});
          if (!inst.ok) {
            if (hooks) hooks.showToast(inst.data.error || "Update failed", false);
            return;
          }
          if (hooks) {
            hooks.showToast("v" + inst.data.version + " indirildi — yeniden başlatılıyor...", true);
            setTimeout(() => hooks.sendIpc("quit_app"), 700);
          }
        } catch (_) {
          if (hooks) hooks.showToast("Bağlantı hatası.", false);
        } finally {
          updBtn.disabled = false;
          updBtn.textContent = origLabel;
        }
      });
    }
    if (fbBtn) {
      fbBtn.addEventListener("click", () => {
        if (window.ipc && typeof window.ipc.postMessage === "function") {
          if (hooks) hooks.sendIpc("open_feedback");
        } else {
          window.open("https://github.com/HaYToKoRaZ/BambuCam-HaYTooL/issues/new", "_blank", "noopener");
        }
      });
    }
    $("btnSettings").addEventListener("click", open);
    $("btnOpenSetup").addEventListener("click", open);
    $("btnCancel").addEventListener("click", close);
    $("btnModalX").addEventListener("click", close);
    $("settingsBackdrop").addEventListener("click", (e) => {
      if (e.target === $("settingsBackdrop")) close();
    });
    $("btnSwitchManual").addEventListener("click", () => {
      selectedDetectedIndex = null;
      $("printerPickerWrap").classList.add("hidden");
      setCredsHiddenUi(false);
    });
    $("btnPickFolder").addEventListener("click", () => hooks && hooks.sendIpc("pick_folder"));

    $("btnToggleCode").addEventListener("click", () => {
      const inp = $("inpCode");
      const show = inp.type === "password";
      inp.type = show ? "text" : "password";
      $("btnToggleCode").textContent = show ? t("hide") : t("show");
    });

    $("btnDetect").addEventListener("click", async () => {
      clearMsg();
      const btn = $("btnDetect");
      btn.disabled = true;
      showMsg("LAN & Bambu Studio taranıyor (~3 sn)...", true);
      try {
        const { ok, data } = await postJson("/api/detect", {});
        if (!ok) {
          showMsg(data.error || "Error", false);
          return;
        }
        const printers = data.printers || [];
        if (!printers.length) {
          showMsg("BambuStudio.conf seçin...", false);
          if (hooks) hooks.sendIpc("pick_bambu_conf");
          return;
        }
        applyDetectedPrinters(printers, data.subnet_prefix || "");
      } finally {
        btn.disabled = false;
      }
    });

    $("printerPicker").addEventListener("change", (e) => {
      const idx = Number(e.target.value);
      const found = detectedPrintersCache.find((p) => p.index === idx);
      if (found) applySelectedDetected(found, state.localSubnetPrefix);
      else selectedDetectedIndex = idx;
    });

    $("btnReset").addEventListener("click", async () => {
      clearMsg();
      const { ok } = await postJson("/api/config/reset", {});
      if (!ok) return;
      selectedDetectedIndex = null;
      $("inpIp").value = "";
      $("inpSerial").value = "";
      $("inpCode").value = "";
      $("inpPort").value = "6000";
      $("printerPickerWrap").classList.add("hidden");
      setCredsHiddenUi(false);
      if (hooks) hooks.onResetDone();
    });

    $("btnSave").addEventListener("click", async () => {
      clearMsg();
      const ip = $("inpIp").value.trim();
      const port = Number($("inpPort").value) || 6000;
      const snapshot_dir = $("inpSnapshotDir").value.trim();
      const printer_name = $("inpPrinterName").value.trim();
      if (!ip) {
        showMsg("IP?", false);
        return;
      }

      const payload = {
        ip,
        port,
        printer_name,
        snapshot_dir,
        language: state.langPref,
        theme: state.theme,
        color_mode: state.colorMode,
        rotated: window.BambuZoom.isRotated(),
        auto_pause_bg: state.autoPauseBg,
        auto_resume_fg: state.autoResumeFg,
        start_minimized: state.startMinimized,
        notify_connection: state.notifyConnection,
        timelapse_enabled: state.timelapseEnabled,
        timelapse_mode: state.timelapseMode,
        timelapse_interval_sec: state.timelapseInterval,
        timelapse_folder_layout: state.timelapseLayout,
        check_updates: state.checkUpdates,
        tray_hover_preview: state.trayHoverPreview,
        tray_hover_width: state.trayHoverW,
        tray_hover_height: state.trayHoverH,
        lock_aspect_ratio: state.lockAspectRatio,
      };
      if (selectedDetectedIndex !== null) {
        payload.detected_index = selectedDetectedIndex;
      } else if (!$("manualCredsWrap").classList.contains("hidden")) {
        const code = $("inpCode").value.trim();
        const serial = $("inpSerial").value.trim();
        if (code) payload.access_code = code;
        if (serial) payload.serial = serial;
      }

      const { ok, data } = await postJson("/api/config", payload);
      if (!ok) {
        showMsg(data.error || "Error", false);
        return;
      }
      await loadFromServer(false);
      close();
      if (hooks) hooks.onStreamReload();
    });
  }

  return {
    init,
    open,
    close,
    t,
    getLang,
    loadFromServer,
    saveUiPrefs,
    applyDetectedPrinters,
    getState: () => state,
  };
})();
