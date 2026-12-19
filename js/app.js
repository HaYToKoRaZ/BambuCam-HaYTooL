// BambuCam Web Sitesi — Tema (Acik/Koyu Oto), Dil Secici & EN/TR Video Senkronu
(function () {
  const LANGS = window.SITE_LANGS || [];
  const I18N = window.SITE_I18N || {};

  // Light / Dark Mode (sistem temasini otomatik algilar)
  const mqLight = window.matchMedia("(prefers-color-scheme: light)");
  let modePref = localStorage.getItem("bambucam.site.mode") || "auto";

  function applyColorMode() {
    const effective = modePref === "auto" ? (mqLight.matches ? "light" : "dark") : modePref;
    document.documentElement.setAttribute("data-color-mode", effective);
    const sun = document.getElementById("iconSun");
    const moon = document.getElementById("iconMoon");
    if (sun) sun.classList.toggle("hidden", effective !== "dark");
    if (moon) moon.classList.toggle("hidden", effective === "dark");
  }
  applyColorMode();
  mqLight.addEventListener("change", () => {
    if (modePref === "auto") applyColorMode();
  });

  const btnMode = document.getElementById("btnMode");
  if (btnMode) {
    btnMode.addEventListener("click", () => {
      const cur = document.documentElement.getAttribute("data-color-mode") || "dark";
      modePref = cur === "dark" ? "light" : "dark";
      localStorage.setItem("bambucam.site.mode", modePref);
      applyColorMode();
    });
  }

  // Dil & EN/TR HyperFrames Video Degistirici
  let langPref = localStorage.getItem("bambucam.site.lang") || "auto";

  function resolveLang(pref) {
    if (pref && pref !== "auto" && I18N[pref]) return pref;
    const sys = (navigator.language || "en").slice(0, 2).toLowerCase();
    return I18N[sys] ? sys : "en";
  }

  function applyLang() {
    const code = resolveLang(langPref);
    const dict = I18N[code] || I18N.en || {};
    document.documentElement.lang = code;

    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const k = el.getAttribute("data-i18n");
      if (dict[k]) el.textContent = dict[k];
    });

    // Dil Turkce ise Turkce HyperFrames videosuna, degilse Ingilizce videoya gec
    const wantMp4 = code === "tr" ? "assets/promo_tr.mp4" : "assets/promo.mp4";
    const wantGif = code === "tr" ? "assets/promo_tr.gif" : "assets/promo.gif";
    const srcEl = document.getElementById("promoSource");
    const vidEl = document.getElementById("promoVideo");
    const gifEl = document.getElementById("promoGif");
    if (srcEl && vidEl && srcEl.getAttribute("src") !== wantMp4) {
      srcEl.setAttribute("src", wantMp4);
      if (gifEl) gifEl.setAttribute("src", wantGif);
      vidEl.load();
      vidEl.play().catch(() => {});
    }

    const menu = document.getElementById("langMenu");
    const cur = document.getElementById("langCurrent");
    const active = LANGS.find((l) => l.code === langPref) || LANGS[0];
    if (cur && active) cur.innerHTML = active.svg + "<span>" + active.label + "</span>";
    if (!menu) return;
    menu.innerHTML = "";
    LANGS.forEach((item) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "drop-item" + (langPref === item.code ? " active" : "");
      b.innerHTML = item.svg + "<span>" + item.label + "</span>";
      b.addEventListener("click", (e) => {
        e.stopPropagation();
        langPref = item.code;
        localStorage.setItem("bambucam.site.lang", langPref);
        menu.classList.add("hidden");
        applyLang();
      });
      menu.appendChild(b);
    });
  }

  applyLang();

  const btnLang = document.getElementById("btnLang");
  if (btnLang) {
    btnLang.addEventListener("click", (e) => {
      e.stopPropagation();
      const menu = document.getElementById("langMenu");
      if (menu) menu.classList.toggle("hidden");
    });
  }
  document.addEventListener("click", () => {
    const menu = document.getElementById("langMenu");
    if (menu) menu.classList.add("hidden");
  });
})();
