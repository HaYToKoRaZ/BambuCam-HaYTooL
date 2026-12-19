// Moduler Zoom, Pan ve 180° Dondurme kontrolcusu
window.BambuZoom = (function () {
  let zoomLevel = 1.0;
  let panX = 0;
  let panY = 0;
  let isRotated = false;
  let panning = false;
  let panStartX = 0;
  let panStartY = 0;
  let panOriginX = 0;
  let panOriginY = 0;
  let panMoved = false;

  let ctx = null;

  function applyTransform() {
    if (!ctx) return;
    const { stage, cam, player, zoomBtn } = ctx;
    const maxOffsetX = (stage.clientWidth * (zoomLevel - 1)) / 2;
    const maxOffsetY = (stage.clientHeight * (zoomLevel - 1)) / 2;
    panX = Math.max(-maxOffsetX, Math.min(maxOffsetX, panX));
    panY = Math.max(-maxOffsetY, Math.min(maxOffsetY, panY));

    const rotPart = isRotated ? " rotate(180deg)" : "";
    cam.style.transform = `translate(${panX.toFixed(1)}px, ${panY.toFixed(1)}px) scale(${zoomLevel.toFixed(2)})${rotPart}`;

    const zoomed = zoomLevel > 1.01;
    player.classList.toggle("is-zoomed", zoomed);
    zoomBtn.classList.toggle("hidden", !zoomed);
    zoomBtn.textContent = zoomLevel.toFixed(1) + "x";
  }

  function setZoom(next) {
    zoomLevel = Math.max(1.0, Math.min(5.0, next));
    if (zoomLevel <= 1.01) {
      zoomLevel = 1.0;
      panX = 0;
      panY = 0;
    }
    applyTransform();
  }

  function resetZoom() {
    setZoom(1.0);
  }

  function setRotated(val) {
    isRotated = Boolean(val);
    if (ctx && ctx.rotBtn) ctx.rotBtn.classList.toggle("active", isRotated);
    applyTransform();
  }

  function toggleRotate(onSave) {
    setRotated(!isRotated);
    if (typeof onSave === "function") onSave(isRotated);
  }

  function init(options) {
    ctx = options;
    const { stage, cam, player, zoomBtn, emptyBox, backdrop, onReveal, isPip, sendIpc } = ctx;

    zoomBtn.addEventListener("click", resetZoom);

    stage.addEventListener(
      "wheel",
      (e) => {
        if (!emptyBox.classList.contains("hidden") || !backdrop.classList.contains("hidden")) return;
        e.preventDefault();
        setZoom(zoomLevel + (e.deltaY < 0 ? 0.25 : -0.25));
        onReveal();
      },
      { passive: false }
    );

    cam.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      if (zoomLevel > 1.01) {
        panning = true;
        panMoved = false;
        panStartX = e.clientX;
        panStartY = e.clientY;
        panOriginX = panX;
        panOriginY = panY;
        player.classList.add("is-panning");
      } else if (isPip()) {
        sendIpc("drag_window");
      }
    });

    window.addEventListener("mousemove", (e) => {
      if (!panning) return;
      const dx = e.clientX - panStartX;
      const dy = e.clientY - panStartY;
      if (Math.abs(dx) > 3 || Math.abs(dy) > 3) panMoved = true;
      panX = panOriginX + dx;
      panY = panOriginY + dy;
      applyTransform();
    });

    window.addEventListener("mouseup", () => {
      if (!panning) return;
      panning = false;
      player.classList.remove("is-panning");
    });

    window.addEventListener("resize", () => {
      if (zoomLevel > 1.01) applyTransform();
    });
  }

  return {
    init,
    setZoom,
    resetZoom,
    setRotated,
    toggleRotate,
    getZoom: () => zoomLevel,
    isRotated: () => isRotated,
    consumePanMoved: () => {
      const m = panMoved;
      panMoved = false;
      return m;
    },
  };
})();
