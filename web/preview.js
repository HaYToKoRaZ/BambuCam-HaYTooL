// Tepsi uzerine gelince acilan onizleme penceresinde canli telemetri (MQTT), tema ve dil senkronu
(function () {
  const pill = document.getElementById("prevTelemetry");
  const liveTxt = document.getElementById("prevLiveTxt");
  let enabled = true;
  let lang = "en";

  const LIVE_LABELS = {
    tr: "CANLI",
    en: "LIVE",
    de: "LIVE",
    fr: "EN DIRECT",
    es: "EN VIVO",
    zh: "实时",
  };

  function resolveLang(pref, sys) {
    if (pref && pref !== "auto" && LIVE_LABELS[pref]) return pref;
    const s = (sys || navigator.language || "en").toLowerCase().slice(0, 2);
    return LIVE_LABELS[s] ? s : "en";
  }

  function formatEta(min) {
    if (!min) return "";
    const h = Math.floor(min / 60);
    const m = min % 60;
    if (lang === "tr") return h > 0 ? h + "s " + m + "dk" : m + " dk";
    return h > 0 ? h + "h " + m + "m" : m + "m";
  }

  async function initConfig() {
    try {
      const res = await fetch("/api/config", { cache: "no-store" });
      if (!res.ok) return;
      const cfg = await res.json();
      const theme = cfg.theme || "green";
      document.documentElement.setAttribute("data-theme", theme);
      if (document.body) document.body.setAttribute("data-theme", theme);
      lang = resolveLang(cfg.language, cfg.system_lang);
      if (liveTxt) liveTxt.textContent = LIVE_LABELS[lang] || "LIVE";
      enabled = cfg.enable_telemetry_osd !== false;
      if (!enabled && pill) pill.classList.add("hidden");
    } catch (_) {}
  }

  async function poll() {
    if (!enabled || !pill) return;
    try {
      const res = await fetch("/api/telemetry", { cache: "no-store" });
      if (!res.ok) return;
      const t = await res.json();
      if (!t.connected) {
        pill.classList.add("hidden");
        return;
      }
      const parts = [];
      if (t.gcode_state === "RUNNING" || t.gcode_state === "PAUSE") {
        parts.push(t.percent + "%");
        const eta = formatEta(t.remaining_min);
        if (eta) parts.push(eta);
        if (t.total_layer_num > 0) parts.push("L " + t.layer_num + "/" + t.total_layer_num);
      }
      const noz = Math.round(t.nozzle_temp || 0);
      const nozT = Math.round(t.nozzle_target || 0);
      const bed = Math.round(t.bed_temp || 0);
      const bedT = Math.round(t.bed_target || 0);
      parts.push("N " + noz + (nozT > 0 ? "/" + nozT : "") + "°C");
      parts.push("B " + bed + (bedT > 0 ? "/" + bedT : "") + "°C");

      pill.textContent = parts.join(" · ");
      pill.classList.remove("hidden");
    } catch (_) {}
  }

  initConfig().then(poll);
  setInterval(poll, 2000);
})();
