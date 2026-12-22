/**
 * sldr Presenter Engine
 *
 * Vanilla JS presentation controller embedded into self-contained HTML output.
 * Features: keyboard navigation, CSS transitions, speaker notes, overview grid,
 * touch gestures, fullscreen, progress bar, URL hash routing, dark/light mode
 * toggle, live flavor switching, click-through builds (data-click-step).
 *
 * No external dependencies. Single IIFE.
 *
 * FLAVOR EMBEDDING CONTRACT
 * -------------------------
 * The renderer embeds flavors as <style data-flavor="Name"> blocks in <head>.
 * The active flavor has no `disabled` attribute; all others have `disabled`.
 *
 *   Single flavor (default):
 *     <style data-flavor="Acme">:root { ... } html.dark { ... }</style>
 *     -> Toolbar shows dark/light toggle only. No flavor selector.
 *
 *   Multi-flavor (--flavors flag):
 *     <style data-flavor="Acme">...</style>
 *     <style data-flavor="Dark" disabled>...</style>
 *     <style data-flavor="Mono" disabled>...</style>
 *     -> Toolbar shows dark/light toggle + flavor dropdown (T key).
 *
 * Dark/light mode works in both modes via html.dark class + CSS variables.
 */
(function () {
  "use strict";

  // ---------------------------------------------------------------------------
  // DOM references
  // ---------------------------------------------------------------------------
  var deck = document.querySelector(".sldr-deck");
  if (!deck) return;

  var allSlides = Array.from(deck.querySelectorAll(".sldr-slide"));

  // Language axis: multi-language decks duplicate each slide
  // per embedded language, tagged with data-lang. Only the active
  // language's variants take part in navigation; "L" cycles languages.
  var langNames = (deck.dataset.langs || "")
    .split(",")
    .map(function (l) { return l.trim(); })
    .filter(function (l) { return l.length > 0; });
  var activeLang = null;
  if (langNames.length > 1) {
    // The URL wins (`#/de/3` or `?lang=de`: shareable, scriptable), then the
    // language chosen last time on this device, then the deck's first.
    var urlLang = langFromUrl();
    if (urlLang && langNames.indexOf(urlLang) !== -1) activeLang = urlLang;
    if (!activeLang) {
      try {
        var savedLang = localStorage.getItem("sldr-lang");
        if (savedLang && langNames.indexOf(savedLang) !== -1) activeLang = savedLang;
      } catch (err) { /* file:// or private mode */ }
    }
    if (!activeLang) activeLang = langNames[0];
  }

  function langFromUrl() {
    var m = window.location.hash.match(/^#\/?([a-zA-Z][a-zA-Z-]*)\/\d+$/);
    if (m) return m[1].toLowerCase();
    var q = window.location.search.match(/[?&]lang=([a-zA-Z-]+)/);
    return q ? q[1].toLowerCase() : null;
  }

  function slidesForLang(lang) {
    return allSlides.filter(function (s) {
      return !s.dataset.lang || s.dataset.lang === lang;
    });
  }

  var slides = langNames.length > 1 ? slidesForLang(activeLang) : allSlides;
  var progress = document.querySelector(".sldr-progress");
  var pageNum = document.querySelector(".sldr-page-num");
  var overlay = null; // overview grid, created lazily
  var notesWin = null; // speaker notes window

  var total = slides.length;
  if (total === 0) return;

  function setLanguage(lang) {
    if (langNames.indexOf(lang) === -1 || lang === activeLang) return;
    activeLang = lang;
    try { localStorage.setItem("sldr-lang", lang); } catch (err) { /* ignore */ }
    // Hide everything, recompute the active set, stay on the same position.
    for (var i = 0; i < allSlides.length; i++) forceHide(allSlides[i]);
    slides = slidesForLang(activeLang);
    total = slides.length;
    if (current >= total) current = total - 1;
    showSlide(current, 0, current);
    updateProgress();
  }

  // --- Effect diagnostics (?fxdebug) -------------------------------------
  // Self-reporting overlay: tells us whether ANY css animation runs on this
  // machine (control bar) and whether the decoration effect is ticking.
  if (location.search.indexOf("fxdebug") !== -1) {
    var box = document.createElement("div");
    box.style.cssText =
      "position:fixed;top:12px;left:12px;z-index:99999;background:#000;color:#0f0;" +
      "font:12px/1.5 monospace;padding:12px 14px;border:1px solid #0f0;max-width:48ch;" +
      "pointer-events:none";
    var readout = document.createElement("div");
    readout.style.whiteSpace = "pre";
    var ctrl = document.createElement("div");
    ctrl.style.cssText =
      "width:40px;height:12px;margin-top:8px;background:#0f0;" +
      "animation:sldr-diag-slide 1s linear infinite";
    var kf = document.createElement("style");
    kf.textContent =
      "@keyframes sldr-diag-slide{from{transform:translateX(0)}to{transform:translateX(200px)}}";
    document.head.appendChild(kf);
    box.appendChild(readout);
    box.appendChild(ctrl);
    document.body.appendChild(box);
    var fxEl = document.querySelector(".sldr-fx");

    function sample() {
      var reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
      // Reliable tick detection: getBoundingClientRect reflects the actual
      // animated render position; getComputedStyle does not (it can return
      // the base value mid-animation).
      var ctrlX1 = ctrl.getBoundingClientRect().left;
      var fxT1 = fxEl ? getComputedStyle(fxEl, "::before").transform : "-";
      setTimeout(function () {
        var ctrlX2 = ctrl.getBoundingClientRect().left;
        var fxT2 = fxEl ? getComputedStyle(fxEl, "::before").transform : "-";
        var ps = fxEl ? getComputedStyle(fxEl, "::before") : null;
        readout.textContent =
          "FX DIAGNOSTIC\n" +
          "prefers-reduced-motion: " + reduced + "\n" +
          "data-sldr-motion: " + (document.documentElement.getAttribute("data-sldr-motion") || "(unset)") + "\n" +
          "active flavor: " + (activeFlavor || "?") + "\n" +
          ".sldr-fx present/display: " + (!!fxEl) + " / " + (fxEl ? getComputedStyle(fxEl).display : "-") + "\n" +
          "::before anim-name: " + (ps ? ps.animationName : "-") + "\n" +
          "::before play-state: " + (ps ? ps.animationPlayState : "-") + "\n" +
          "CONTROL BAR MOVING: " + (Math.abs(ctrlX1 - ctrlX2) > 0.5 ? "YES" : "NO  <- ALL anim disabled") + "\n" +
          "EFFECT TRANSFORM CHANGING: " + (fxT1 !== fxT2 ? "YES" : "NO") + "\n" +
          "(does the green bar below slide right?)";
      }, 350);
    }
    sample();
    setInterval(sample, 1500);
  }

  // Motion toggle (M): forces decoration animation on/off regardless of
  // the OS prefers-reduced-motion setting. Persisted per browser.
  try {
    var savedMotion = localStorage.getItem("sldr-motion");
    if (savedMotion === "on" || savedMotion === "off") {
      document.documentElement.setAttribute("data-sldr-motion", savedMotion);
    }
  } catch (err) { /* file:// or private mode */ }

  function toggleMotion() {
    var el = document.documentElement;
    var next;
    if (el.getAttribute("data-sldr-motion") === "on") {
      next = "off";
    } else if (el.getAttribute("data-sldr-motion") === "off") {
      next = "on";
    } else {
      // No explicit choice yet: flip away from whatever the OS does.
      next = matchMedia("(prefers-reduced-motion: reduce)").matches ? "on" : "off";
    }
    el.setAttribute("data-sldr-motion", next);
    try { localStorage.setItem("sldr-motion", next); } catch (err) { /* ignore */ }
    if (hintEl) { hintEl.remove(); hintEl = null; }
  }

  // Discoverability: if the system requests reduced motion AND this deck has
  // a decoration effect, the effect is frozen by the accessibility reset.
  // Most people never knowingly enabled reduced motion — surface the M-key
  // opt-in once instead of leaving them staring at a static background.
  var hintEl = null;
  if (
    document.querySelector(".sldr-fx") &&
    matchMedia("(prefers-reduced-motion: reduce)").matches &&
    document.documentElement.getAttribute("data-sldr-motion") !== "on" &&
    document.documentElement.getAttribute("data-sldr-motion") !== "off"
  ) {
    hintEl = document.createElement("div");
    hintEl.textContent = "Your system has reduced motion on. Press M for the animated background";
    hintEl.style.cssText =
      "position:fixed;bottom:18px;left:50%;transform:translateX(-50%);z-index:200;" +
      "background:var(--sldr-surface,#222);color:var(--sldr-text,#eee);" +
      "border:1px solid var(--sldr-border-bright,#555);border-radius:999px;" +
      "padding:8px 18px;font:13px/1.4 var(--sldr-code-font,monospace);" +
      "box-shadow:var(--sldr-shadow-md,0 4px 12px rgba(0,0,0,.3));opacity:0.94;" +
      "pointer-events:none";
    var showHint = function () {
      if (hintEl) document.body.appendChild(hintEl);
    };
    if (document.body) { showHint(); } else { window.addEventListener("DOMContentLoaded", showHint); }
    setTimeout(function () { if (hintEl) { hintEl.remove(); hintEl = null; } }, 8000);
  }

  function cycleLanguage() {
    if (langNames.length < 2) return;
    var next = langNames[(langNames.indexOf(activeLang) + 1) % langNames.length];
    setLanguage(next);
  }

  // ---------------------------------------------------------------------------
  // State
  // ---------------------------------------------------------------------------
  var current = 0;
  var clickStep = 0;
  var overviewOpen = false;
  var flavorPanelOpen = false;
  var transition = deck.dataset.transition || "fade";
  var isDark = document.documentElement.classList.contains("dark");

  // ---------------------------------------------------------------------------
  // Flavor system
  // ---------------------------------------------------------------------------
  var flavorStyles = Array.from(document.querySelectorAll("style[data-flavor]"));
  var flavorNames = flavorStyles.map(function (s) { return s.dataset.flavor; });
  var activeFlavor = "";

  function initFlavors() {
    if (flavorStyles.length === 0) return;
    // The HTML `disabled` attribute on <style> is markup-inert — it is a
    // DOM-only property, so at load EVERY flavor block applies and the
    // last one in the document wins. Enforce single-active here: the
    // first flavor (the build's resolved active) wins unless the markup
    // genuinely carries the attribute for a later one.
    activeFlavor = flavorStyles[0].dataset.flavor;
    for (var i = 0; i < flavorStyles.length; i++) {
      if (!flavorStyles[i].hasAttribute("disabled")) {
        activeFlavor = flavorStyles[i].dataset.flavor;
        break;
      }
    }
    for (var j = 0; j < flavorStyles.length; j++) {
      flavorStyles[j].disabled = flavorStyles[j].dataset.flavor !== activeFlavor;
    }
  }

  function switchFlavor(name) {
    if (name === activeFlavor) return;

    for (var i = 0; i < flavorStyles.length; i++) {
      if (flavorStyles[i].dataset.flavor === name) {
        flavorStyles[i].disabled = false;
      } else {
        flavorStyles[i].disabled = true;
      }
    }

    activeFlavor = name;
    updateToolbarFlavor();
    reThemeMermaid(); // diagrams follow the new flavor's colors

    // Persist choice in sessionStorage
    try { sessionStorage.setItem("sldr-flavor", name); } catch (e) { /* noop */ }
  }

  function restoreFlavor() {
    try {
      var saved = sessionStorage.getItem("sldr-flavor");
      if (saved && flavorNames.indexOf(saved) !== -1) {
        switchFlavor(saved);
      }
    } catch (e) { /* noop */ }
  }

  // ---------------------------------------------------------------------------
  // Dark / Light mode
  // ---------------------------------------------------------------------------
  function toggleDarkMode() {
    isDark = !isDark;
    document.documentElement.classList.toggle("dark", isDark);
    updateToolbarDark();
    reThemeMermaid(); // diagrams follow the mode swap

    // Persist choice
    try { sessionStorage.setItem("sldr-dark", isDark ? "1" : "0"); } catch (e) { /* noop */ }
  }

  function restoreDarkMode() {
    try {
      var saved = sessionStorage.getItem("sldr-dark");
      if (saved === "1" && !isDark) {
        toggleDarkMode();
      } else if (saved === "0" && isDark) {
        toggleDarkMode();
      }
    } catch (e) { /* noop */ }
  }

  // ---------------------------------------------------------------------------
  // Toolbar (bottom bar with dark mode toggle + flavor selector)
  // ---------------------------------------------------------------------------
  var toolbar = null;
  var darkBtn = null;
  var flavorBtn = null;
  var flavorPanel = null;
  var sourceBtn = null;

  function createToolbar() {
    toolbar = document.createElement("div");
    toolbar.className = "sldr-toolbar";

    // Dark mode toggle button
    darkBtn = document.createElement("button");
    darkBtn.className = "sldr-toolbar-btn";
    darkBtn.setAttribute("aria-label", "Toggle dark/light mode (D)");
    darkBtn.setAttribute("title", "Toggle dark/light mode (D)");
    darkBtn.innerHTML = isDark ? getSunIcon() : getMoonIcon();
    darkBtn.addEventListener("click", function (e) {
      e.stopPropagation();
      toggleDarkMode();
    });

    toolbar.appendChild(darkBtn);

    // Source editing exists only in watch-mode builds, identified by the
    // source-path attribute injected by the watch server.
    if (deck.querySelector("[data-sldr-src]")) {
      sourceBtn = document.createElement("button");
      sourceBtn.className = "sldr-toolbar-btn sldr-source-btn";
      sourceBtn.setAttribute("aria-label", "Edit slide markdown (Shift+E)");
      sourceBtn.setAttribute("title", "Edit slide markdown (Shift+E)");
      sourceBtn.innerHTML = getSourceIcon();
      sourceBtn.addEventListener("click", function (e) {
        e.stopPropagation();
        openSourceEditor();
      });
      toolbar.appendChild(sourceBtn);
    }

    // Flavor selector - only show if there are multiple flavors
    if (flavorNames.length > 1) {
      // Flavor button
      flavorBtn = document.createElement("button");
      flavorBtn.className = "sldr-toolbar-btn sldr-flavor-btn";
      flavorBtn.setAttribute("aria-label", "Switch flavor (T)");
      flavorBtn.setAttribute("title", "Switch flavor (T)");
      flavorBtn.innerHTML = getPaletteIcon() + '<span class="sldr-flavor-label">' + escapeHtml(activeFlavor) + "</span>";
      flavorBtn.addEventListener("click", function (e) {
        e.stopPropagation();
        toggleFlavorPanel();
      });

      toolbar.appendChild(flavorBtn);

      // Flavor panel (dropdown)
      flavorPanel = document.createElement("div");
      flavorPanel.className = "sldr-flavor-panel";
      flavorPanel.setAttribute("aria-hidden", "true");

      for (var i = 0; i < flavorNames.length; i++) {
        var item = document.createElement("button");
        item.className = "sldr-flavor-item";
        if (flavorNames[i] === activeFlavor) item.classList.add("sldr-flavor-active");
        item.textContent = flavorNames[i];
        item.dataset.flavor = flavorNames[i];
        item.addEventListener("click", onFlavorItemClick);
        flavorPanel.appendChild(item);
      }

      toolbar.appendChild(flavorPanel);
    }

    document.body.appendChild(toolbar);
  }

  function onFlavorItemClick(e) {
    e.stopPropagation();
    var name = e.currentTarget.dataset.flavor;
    switchFlavor(name);
    closeFlavorPanel();
  }

  function toggleFlavorPanel() {
    if (!flavorPanel) return;
    flavorPanelOpen = !flavorPanelOpen;

    if (flavorPanelOpen) {
      flavorPanel.classList.add("sldr-flavor-panel-open");
      flavorPanel.setAttribute("aria-hidden", "false");
    } else {
      closeFlavorPanel();
    }
  }

  function closeFlavorPanel() {
    if (!flavorPanel) return;
    flavorPanelOpen = false;
    flavorPanel.classList.remove("sldr-flavor-panel-open");
    flavorPanel.setAttribute("aria-hidden", "true");
  }

  function updateToolbarDark() {
    if (darkBtn) {
      darkBtn.innerHTML = isDark ? getSunIcon() : getMoonIcon();
    }
  }

  function updateToolbarFlavor() {
    if (flavorBtn) {
      flavorBtn.innerHTML = getPaletteIcon() + '<span class="sldr-flavor-label">' + escapeHtml(activeFlavor) + "</span>";
    }
    if (flavorPanel) {
      var items = flavorPanel.querySelectorAll(".sldr-flavor-item");
      for (var i = 0; i < items.length; i++) {
        items[i].classList.toggle("sldr-flavor-active", items[i].dataset.flavor === activeFlavor);
      }
    }
  }

  // Close flavor panel on outside click
  function onDocumentClick() {
    if (flavorPanelOpen) closeFlavorPanel();
  }

  // ---------------------------------------------------------------------------
  // SVG icons (inline, no external deps)
  // ---------------------------------------------------------------------------
  function getSunIcon() {
    return '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="5"/><line x1="12" y1="1" x2="12" y2="3"/><line x1="12" y1="21" x2="12" y2="23"/><line x1="4.22" y1="4.22" x2="5.64" y2="5.64"/><line x1="18.36" y1="18.36" x2="19.78" y2="19.78"/><line x1="1" y1="12" x2="3" y2="12"/><line x1="21" y1="12" x2="23" y2="12"/><line x1="4.22" y1="19.78" x2="5.64" y2="18.36"/><line x1="18.36" y1="5.64" x2="19.78" y2="4.22"/></svg>';
  }

  function getMoonIcon() {
    return '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>';
  }

  function getPaletteIcon() {
    return '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="13.5" cy="6.5" r="0.5" fill="currentColor"/><circle cx="17.5" cy="10.5" r="0.5" fill="currentColor"/><circle cx="8.5" cy="7.5" r="0.5" fill="currentColor"/><circle cx="6.5" cy="12" r="0.5" fill="currentColor"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.93 0 1.5-.67 1.5-1.5 0-.39-.15-.74-.39-1.04-.23-.29-.38-.63-.38-1.02 0-.83.67-1.5 1.5-1.5H16c3.31 0 6-2.69 6-6 0-5.17-4.36-8.94-10-8.94z"/></svg>';
  }

  function getSourceIcon() {
    return '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L8 18l-4 1 1-4Z"/></svg>';
  }

  function escapeHtml(s) {
    var div = document.createElement("div");
    div.textContent = s;
    return div.innerHTML;
  }

  // ---------------------------------------------------------------------------
  // Initialisation
  // ---------------------------------------------------------------------------
  function init() {
    // Init flavors and restore preferences
    initFlavors();
    restoreFlavor();
    restoreDarkMode();
    // Theme mermaid from the now-resolved flavor/dark state, before the first
    // slide renders its diagrams.
    initMermaid();

    // Read initial slide from URL hash
    var hash = parseHash();
    if (hash >= 0 && hash < total) {
      current = hash;
    }

    // Mark first slide active
    showSlide(current, "none");

    // Create toolbar
    createToolbar();

    // Event listeners
    document.addEventListener("keydown", onKey);
    document.addEventListener("click", onDocumentClick);
    window.addEventListener("hashchange", onHashChange);
    window.addEventListener("resize", onResize);
    initTouch();
  }

  // ---------------------------------------------------------------------------
  // Navigation
  // ---------------------------------------------------------------------------
  function next() {
    if (overviewOpen || flavorPanelOpen) return;

    var maxSteps = getMaxClickStep(slides[current]);
    if (clickStep < maxSteps) {
      clickStep++;
      applyClickSteps(slides[current], clickStep);
      syncNotes();
      return;
    }

    if (current < total - 1) {
      goTo(current + 1);
    }
  }

  function prev() {
    if (overviewOpen || flavorPanelOpen) return;

    if (clickStep > 0) {
      clickStep--;
      applyClickSteps(slides[current], clickStep);
      syncNotes();
      return;
    }

    if (current > 0) {
      goTo(current - 1);
    }
  }

  function goTo(index) {
    if (index < 0 || index >= total || index === current) return;

    var dir = index > current ? "forward" : "backward";
    var prevIndex = current;
    current = index;
    clickStep = 0;

    showSlide(current, dir, prevIndex);
    updateHash();
    updateProgress();
    syncNotes();
  }

  // ---------------------------------------------------------------------------
  // Slide display
  // ---------------------------------------------------------------------------
  //
  // Animation cleanup uses setTimeout (not animationend) because rapid
  // navigation interrupts CSS animations, and `animationend` doesn't fire
  // on interrupted animations. The timeout is the source of truth; cleanups
  // are idempotent and safe to run multiple times.

  var TRANSITION_MS = 400; // matches base.css animation duration
  var pendingCleanups = [];
  var pendingTimers = [];

  function cleanupAllAnimations() {
    // Force-finish any pending animations before starting new ones.
    // This catches the case where rapid navigation outpaces the
    // transition duration: each new showSlide call resets all state.
    for (var i = 0; i < pendingCleanups.length; i++) {
      pendingCleanups[i]();
    }
    pendingCleanups = [];
    for (var j = 0; j < pendingTimers.length; j++) {
      clearTimeout(pendingTimers[j]);
    }
    pendingTimers = [];
  }

  function removeTransitionClasses(el) {
    el.classList.remove(
      "tr-fade-enter", "tr-fade-exit",
      "tr-slide-left-enter", "tr-slide-left-exit",
      "tr-slide-right-enter", "tr-slide-right-exit",
      "tr-none"
    );
  }

  function scheduleCleanup(fn) {
    pendingCleanups.push(fn);
    var timer = setTimeout(function () {
      fn();
      var ci = pendingCleanups.indexOf(fn);
      if (ci !== -1) pendingCleanups.splice(ci, 1);
      var ti = pendingTimers.indexOf(timer);
      if (ti !== -1) pendingTimers.splice(ti, 1);
    }, TRANSITION_MS + 50);
    pendingTimers.push(timer);
  }

  function forceHide(slide) {
    removeTransitionClasses(slide);
    slide.classList.remove("active");
    slide.setAttribute("aria-hidden", "true");
  }

  // --- Mermaid theming -------------------------------------------------------
  // Diagrams take their colors from the flavor's CSS tokens, so they match the
  // active flavor AND light/dark (the tokens swap under html.dark). Re-themed
  // on dark/flavor switch by restoring each diagram's source and re-running.

  function cssVar(name, fallback) {
    var v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
    return v || fallback;
  }

  // Diagram colors come from the --sldr-diagram-* tokens (base.css defaults
  // derive them from surface/border; a flavor sets them to its master's shape
  // style), so flowcharts and sequence diagrams match hand-built figures.
  function mermaidThemeVars() {
    var text = cssVar("--sldr-text", "#f1f5f9");
    var surface = cssVar("--sldr-surface", "#1e293b");
    var fill = cssVar("--sldr-diagram-fill", surface);
    var stroke = cssVar("--sldr-diagram-stroke", cssVar("--sldr-border-bright", cssVar("--sldr-accent", text)));
    var muted = cssVar("--sldr-muted", "transparent");
    return {
      background: "transparent",
      mainBkg: fill,
      primaryColor: fill,
      primaryTextColor: text,
      primaryBorderColor: stroke,
      secondaryColor: fill,
      tertiaryColor: muted,
      secondaryTextColor: text,
      tertiaryTextColor: text,
      lineColor: stroke,
      edgeLabelBackground: cssVar("--sldr-background", surface),
      textColor: text,
      nodeTextColor: text,
      titleColor: text,
      clusterBkg: muted,
      clusterBorder: stroke,
      // Sequence diagrams
      actorBkg: fill,
      actorBorder: stroke,
      actorTextColor: text,
      actorLineColor: stroke,
      signalColor: stroke,
      signalTextColor: text,
      labelBoxBkgColor: fill,
      labelBoxBorderColor: stroke,
      labelTextColor: text,
      loopTextColor: text,
      noteBkgColor: fill,
      noteBorderColor: stroke,
      noteTextColor: text,
      activationBkgColor: fill,
      activationBorderColor: stroke,
      sequenceNumberColor: cssVar("--sldr-diagram-highlight-text", surface),
      fontFamily: cssVar("--sldr-body-font", "inherit")
    };
  }

  function initMermaid() {
    if (!window.mermaid) return;
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "loose",
      theme: "base",
      themeVariables: mermaidThemeVars()
    });
  }

  // Render any not-yet-processed mermaid diagrams in `slide`. Lazy by design:
  // mermaid measures text, so it must run on a visible (laid-out) element, not
  // a display:none one — hence per-slide on show, not all at load. The bundled
  // mermaid.js is only present in decks that use it, so guard on window.mermaid.
  function renderMermaid(slide) {
    if (!window.mermaid) return;
    var nodes = slide.querySelectorAll(".sldr-mermaid:not([data-processed])");
    if (!nodes.length) return;
    // Stash each diagram's source before mermaid replaces it with an SVG, so a
    // later re-theme can restore and re-render it.
    for (var i = 0; i < nodes.length; i++) {
      if (nodes[i].getAttribute("data-mmd-src") === null) {
        nodes[i].setAttribute("data-mmd-src", nodes[i].textContent);
      }
    }
    try {
      var list = Array.prototype.slice.call(nodes);
      var p = mermaid.run({ nodes: list });
      // The diagram changes the slide's height — re-fit once it resolves.
      if (p && p.then) {
        p.then(function () {
          requestAnimationFrame(function () {
            refitMermaidViewBox(list);
            setUnit(slide);
            fitSlide(slide);
          });
        }).catch(function () {});
      }
    } catch (e) {
      /* leave the diagram source visible if mermaid throws */
    }
  }

  // Mermaid sizes the SVG's viewBox from a bounding box taken mid-render.
  // With HTML labels (flowcharts) that box can lag the settled layout, and
  // the outermost node ends up clipped. Once the render has resolved and a
  // frame has been laid out, re-fit the viewBox to the real geometry.
  function refitMermaidViewBox(nodes) {
    var pad = 8;
    for (var i = 0; i < nodes.length; i++) {
      var svg = nodes[i].querySelector("svg");
      if (!svg) continue;
      try {
        var b = svg.getBBox();
        if (b.width > 0 && b.height > 0) {
          svg.setAttribute("viewBox", [b.x - pad, b.y - pad, b.width + 2 * pad, b.height + 2 * pad].join(" "));
        }
      } catch (e) { /* detached element — nothing to fit */ }
    }
  }

  // Re-theme every diagram after a dark/flavor switch: re-init mermaid with the
  // now-current CSS tokens, reset each diagram to its source, and re-render the
  // visible slide (others re-render lazily when shown).
  function reThemeMermaid() {
    if (!window.mermaid) return;
    var all = document.querySelectorAll(".sldr-mermaid[data-mmd-src]");
    if (!all.length) return;
    initMermaid();
    for (var i = 0; i < all.length; i++) {
      all[i].textContent = all[i].getAttribute("data-mmd-src");
      all[i].removeAttribute("data-processed");
    }
    renderMermaid(slides[current]);
  }

  // A flavor logo's layout list: exact names, "all", or a trailing-* prefix
  // ("framed*" covers every framed layout, including ones added later).
  function logoApplies(list, layout) {
    for (var i = 0; i < list.length; i++) {
      var t = list[i];
      if (t === "all" || t === layout) return true;
      if (t.length > 1 && t.charAt(t.length - 1) === "*" && layout.indexOf(t.slice(0, -1)) === 0) return true;
    }
    return false;
  }

  // Persistent deck-level logos: show those whose data-logo-layouts list
  // includes the active layout (or "all"). Idempotent — a logo already on
  // for the previous slide simply stays on, so there is no flicker.
  var deckLogos = Array.prototype.slice.call(
    document.querySelectorAll(".sldr-logos .sldr-logo")
  );
  function updateLogos(slide) {
    var layout = slide.getAttribute("data-layout") || "";
    // A `sldr:chrome none` layout (full-bleed image/video) shows no logos at all.
    var bare = slide.getAttribute("data-chrome") === "none";
    for (var i = 0; i < deckLogos.length; i++) {
      var list = (deckLogos[i].getAttribute("data-logo-layouts") || "").split(/\s+/);
      var on = !bare && logoApplies(list, layout);
      deckLogos[i].classList.toggle("sldr-logo-on", on);
    }
  }

  // Derived surfaces get their own applicable logos, never the active slide's
  // visibility state. The persistent live overlay remains untouched.
  function slideLogoLayer(slide) {
    if (slide.getAttribute('data-chrome') === 'none') return null;
    var holder = document.createElement('div');
    holder.className = 'sldr-logos';
    deckLogos.forEach(function (logo) {
      var layouts = (logo.getAttribute('data-logo-layouts') || '').split(/\s+/);
      if (!logoApplies(layouts, slide.dataset.layout || '')) return;
      var clone = logo.cloneNode(true);
      clone.classList.add('sldr-logo-on');
      holder.appendChild(clone);
    });
    return holder.childElementCount ? holder : null;
  }

  // Videos: pause everything that is not on the current slide; on a
  // `sldr:media autoplay` layout (full-screen video) restart the clip from
  // the top. Autoplay with sound needs a prior user gesture — the deck has
  // usually had one (a key press to get here); if the browser still refuses,
  // fall back to playing muted rather than showing a frozen poster.
  function syncMedia(enterSlide) {
    var all = document.querySelectorAll(".sldr-slide video");
    for (var i = 0; i < all.length; i++) {
      if (!enterSlide.contains(all[i]) && !all[i].paused) all[i].pause();
    }
    if (enterSlide.getAttribute("data-media") !== "autoplay") return;
    var vids = enterSlide.querySelectorAll("video");
    for (var j = 0; j < vids.length; j++) {
      (function (v) {
        try { v.currentTime = 0; } catch (e) { /* not seekable yet */ }
        var p = v.play();
        if (p && p.catch) {
          p.catch(function () {
            v.muted = true;
            var q = v.play();
            if (q && q.catch) q.catch(function () {});
          });
        }
      })(vids[j]);
    }
  }

  var printSlideStyles = null;

  // Resolution-independent sizing: set the slide-relative unit (1% of the
  // slide box) so every `calc(var(--sldr-u) * N)` length renders identically
  // at any display size — type is a fraction of the slide, not the viewport.
  // Set on the slide element so its own padding picks it up too. Must run
  // before fitSlide (which measures the now-correctly-sized content).
  function setUnit(slide) {
    if (!slide || printSlideStyles || window.matchMedia('print').matches) return;
    var w = slide.clientWidth, h = slide.clientHeight;
    if (w > 0 && h > 0) {
      slide.style.setProperty("--sldr-u", w / 100 + "px");
      slide.style.setProperty("--sldr-uh", h / 100 + "px");
    }
  }

  // Shrink-to-fit: if a slide's body content overflows its region, scale the
  // region down so it fits — at any viewport size, without a fixed canvas.
  // The region element is scaled directly (transform is visual-only), so the
  // chrome (headline/subheadline/footer/source) and the deck-level logos —
  // which live in *separate* elements — are never scaled and never collide
  // with the body. Only ever shrinks; a slide that already fits is untouched.
  function contentExtent(el, justify) {
    // Unsafe centered/end-aligned flex overflow can extend above scroll origin,
    // where scrollHeight cannot see it. Measure from the start, then restore the
    // authored alignment before applying the visual-only scale.
    var old = el.style.getPropertyValue('justify-content');
    var priority = el.style.getPropertyPriority('justify-content');
    var align = justify.replace(/^(safe|unsafe) /, '');
    var measureFromStart = align === 'center' || align === 'flex-end' || align === 'end';
    if (measureFromStart) el.style.setProperty('justify-content', 'flex-start', 'important');
    var extent = { height: el.scrollHeight, width: el.scrollWidth };
    if (measureFromStart) {
      if (old) el.style.setProperty('justify-content', old, priority);
      else el.style.removeProperty('justify-content');
    }
    return extent;
  }

  function contentOrigin(justify, overflows) {
    // Safe alignment falls back to start only when that axis overflows.
    if (justify.indexOf('safe ') === 0 && overflows) return 'center top';
    var align = justify.replace(/^(safe|unsafe) /, '');
    var y = align === 'center' ? 'center'
      : (align === 'flex-end' || align === 'end' ? 'bottom' : 'top');
    return 'center ' + y;
  }

  function fitSlide(slide) {
    if (!slide) return;
    var regions = slide.querySelectorAll(".sldr-content, .sldr-frame-body");
    for (var i = 0; i < regions.length; i++) {
      var el = regions[i];
      // Only fit the region's own body, not a nested column's region.
      if (el.parentNode && el.parentNode.closest &&
          el.parentNode.closest(".sldr-content, .sldr-frame-body")) continue;
      el.style.transform = "";
      var availH = el.clientHeight, availW = el.clientWidth;
      if (!availH || !availW) continue;
      var jc = getComputedStyle(el).justifyContent;
      var extent = contentExtent(el, jc);
      var needH = extent.height, needW = extent.width;
      var scale = Math.min(1, availH / needH, availW / needW);
      if (scale < 0.999) {
        // Anchor the shrink to the region's own vertical alignment, so scaled
        // content stays where the layout puts it instead of floating to the
        // box centre. A top-anchored body (e.g. framed, default) keeps its top
        // edge — otherwise a shrunk table drifts down, gapping the top and
        // spilling toward the footer.
        el.style.transformOrigin = contentOrigin(jc, needH > availH);
        el.style.transform = "scale(" + scale + ")";
      }
    }
  }

  // Fit every slide — used by the PDF export path, where all slides are shown
  // at once (the per-slide showSlide hook never fires for the inactive ones).
  window.__sldrFitAll = function () {
    for (var i = 0; i < total; i++) {
      if (!slides[i].clientWidth || !slides[i].clientHeight) continue;
      renderMermaid(slides[i]);
      setUnit(slides[i]);
      fitSlide(slides[i]);
    }
    if (overviewOpen) layoutOverview();
  };

  // One print preparation path for CLI PDF and the browser's Print command.
  // CSS owns print geometry; this hook measures body fit only after that
  // geometry is active. Chrome's beforeprint event is synchronous.
  function preparePrint() {
    // Chrome can fire beforeprint BEFORE print media/layout is active. Establish
    // the very same CSS-owned page box synchronously, including inactive slides.
    // Repeated beforeprint events must not replace the original screen snapshot.
    if (!printSlideStyles) {
      printSlideStyles = [document.documentElement].concat(allSlides).map(function (el) { return [el, el.getAttribute('style')]; });
    }
    // Root-derived tokens (e.g. padding) resolve where they are declared,
    // not at the slide that inherits them. Give those the print units too.
    document.documentElement.style.setProperty('--sldr-u', 'calc(var(--sldr-print-width) / 100)', 'important');
    document.documentElement.style.setProperty('--sldr-uh', 'calc(var(--sldr-print-height) / 100)', 'important');
    allSlides.forEach(function (slide) {
      var excluded = slides.indexOf(slide) === -1;
      slide.style.setProperty('display', excluded ? 'none' : 'flex', 'important');
      slide.style.setProperty('position', 'relative', 'important');
      slide.style.setProperty('inset', 'auto', 'important');
      slide.style.setProperty('width', 'var(--sldr-print-width)', 'important');
      slide.style.setProperty('height', 'var(--sldr-print-height)', 'important');
      slide.style.setProperty('--sldr-u', 'calc(var(--sldr-print-width) / 100)', 'important');
      slide.style.setProperty('--sldr-uh', 'calc(var(--sldr-print-height) / 100)', 'important');
      slide.toggleAttribute('data-print-excluded', excluded);
      slide.toggleAttribute('data-print-last', slide === slides[slides.length - 1]);
      if (slide.querySelector('[data-print-logos]')) return;
      var holder = slideLogoLayer(slide);
      if (holder) {
        holder.setAttribute('data-print-logos', '');
        slide.appendChild(holder);
      }
    });
    window.__sldrFitAll();
  }

  function finishPrint() {
    if (printSlideStyles) {
      printSlideStyles.forEach(function (entry) {
        if (entry[1] === null) entry[0].removeAttribute('style');
        else entry[0].setAttribute('style', entry[1]);
      });
      printSlideStyles = null;
    }
    deck.querySelectorAll('[data-print-logos]').forEach(function (el) { el.remove(); });
    allSlides.forEach(function (slide) {
      slide.removeAttribute('data-print-excluded');
      slide.removeAttribute('data-print-last');
      slide.querySelectorAll('.sldr-content, .sldr-frame-body').forEach(function (el) {
        el.style.transform = '';
      });
    });
    setUnit(slides[current]);
    fitSlide(slides[current]);
  }
  // sldr's own PDF export prepares at load (see PRINT_PREP_SCRIPT): images
  // inserted during beforeprint keep headless Chrome's virtual-time budget
  // from expiring, so the print never finishes (Chrome 158+, trx-6ztt).
  window.__sldrPreparePrint = preparePrint;
  window.addEventListener('beforeprint', preparePrint);
  window.addEventListener('afterprint', finishPrint);
  window.matchMedia('print').addEventListener('change', function (event) {
    // Refit after actual print rules activate as well (including authored CSS).
    if (event.matches) preparePrint();
    else finishPrint();
  });

  function showSlide(index, dir, prevIndex) {
    // Clean up any in-flight animations first to prevent stuck states.
    cleanupAllAnimations();

    // Hide every slide except the one entering (and the prev slide if
    // it's being animated out). cleanupAllAnimations above guarantees
    // that any previously-mid-animation slides are now in clean state,
    // so this loop won't re-trigger animations.
    for (var i = 0; i < total; i++) {
      if (i === index) continue;
      if (dir !== "none" && i === prevIndex && prevIndex !== index) continue;
      forceHide(slides[i]);
    }

    // Enter
    var enterSlide = slides[index];
    removeTransitionClasses(enterSlide);
    enterSlide.classList.add("active");
    enterSlide.removeAttribute("aria-hidden");

    // Show only the logos that apply to this slide's layout. Logos that
    // carry across consecutive slides stay on (no toggle, no flicker).
    updateLogos(enterSlide);
    syncMedia(enterSlide);

    // Resolution-independent unit, then shrink the body to fit if it overflows.
    setUnit(enterSlide);
    fitSlide(enterSlide);

    // Diagrams render lazily, only once the slide is visible (mermaid must
    // measure a laid-out element, not a display:none one).
    renderMermaid(enterSlide);

    if (dir !== "none") {
      var enterClass = getTransitionClass(dir, "enter");
      enterSlide.classList.add(enterClass);
      scheduleCleanup(function () {
        removeTransitionClasses(enterSlide);
      });
    }

    applyClickSteps(enterSlide, 0);

    // Exit (cross-fade with enter)
    if (dir !== "none" && prevIndex !== undefined && prevIndex !== index) {
      var exitSlide = slides[prevIndex];
      removeTransitionClasses(exitSlide);
      // exitSlide must remain visible (active, no aria-hidden) for the
      // duration of the exit animation. The timeout below restores its
      // hidden state after the animation duration.
      exitSlide.classList.add("active");
      exitSlide.removeAttribute("aria-hidden");
      var exitClass = getTransitionClass(dir, "exit");
      exitSlide.classList.add(exitClass);
      scheduleCleanup(function () {
        forceHide(exitSlide);
      });
    }
  }

  function getTransitionClass(dir, phase) {
    if (transition === "none") return "tr-none";
    if (transition === "fade") return "tr-fade-" + phase;
    if (transition === "slide-left") {
      if (dir === "forward") return "tr-slide-left-" + phase;
      return "tr-slide-right-" + phase;
    }
    if (transition === "slide-right") {
      if (dir === "forward") return "tr-slide-right-" + phase;
      return "tr-slide-left-" + phase;
    }
    return "tr-fade-" + phase;
  }

  // ---------------------------------------------------------------------------
  // Click-through builds (data-click-step)
  // ---------------------------------------------------------------------------
  function getMaxClickStep(slide) {
    var max = 0;
    var els = slide.querySelectorAll("[data-click-step]");
    for (var i = 0; i < els.length; i++) {
      var step = parseInt(els[i].dataset.clickStep, 10);
      if (step > max) max = step;
    }
    return max;
  }

  function applyClickSteps(slide, step) {
    var els = slide.querySelectorAll("[data-click-step]");
    for (var i = 0; i < els.length; i++) {
      var elStep = parseInt(els[i].dataset.clickStep, 10);
      if (elStep <= step) {
        els[i].classList.add("sldr-visible");
        els[i].classList.remove("sldr-hidden");
      } else {
        els[i].classList.remove("sldr-visible");
        els[i].classList.add("sldr-hidden");
      }
    }
  }

  // ---------------------------------------------------------------------------
  // Progress bar & page number
  // ---------------------------------------------------------------------------
  function updateProgress() {
    if (progress) {
      var pct = total > 1 ? (current / (total - 1)) * 100 : 100;
      progress.style.width = pct + "%";
    }
    if (pageNum) {
      pageNum.textContent = current + 1 + " / " + total;
    }
  }

  // ---------------------------------------------------------------------------
  // URL hash routing
  // ---------------------------------------------------------------------------
  function parseHash() {
    // `#/3`, or `#/de/3` on a multi-language deck.
    var m = window.location.hash.match(/^#\/?(?:[a-zA-Z][a-zA-Z-]*\/)?(\d+)$/);
    if (m) return parseInt(m[1], 10) - 1;
    return -1;
  }

  function updateHash() {
    var newHash = "#/" + (langNames.length > 1 && activeLang ? activeLang + "/" : "") + (current + 1);
    if (window.location.hash !== newHash) {
      history.replaceState(null, "", newHash);
    }
  }

  function onHashChange() {
    var l = langFromUrl();
    if (l && l !== activeLang && langNames.indexOf(l) !== -1) setLanguage(l);
    var hash = parseHash();
    if (hash >= 0 && hash < total && hash !== current) {
      goTo(hash);
    }
  }

  // ---------------------------------------------------------------------------
  // Keyboard handling
  // ---------------------------------------------------------------------------
  function onKey(e) {
    var tag = e.target.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA" || e.target.isContentEditable) {
      return;
    }

    switch (e.key) {
      case "ArrowRight":
      case "ArrowDown":
      case " ":
      case "Enter":
        e.preventDefault();
        if (overviewOpen) return;
        if (flavorPanelOpen) { closeFlavorPanel(); return; }
        next();
        break;

      case "ArrowLeft":
      case "ArrowUp":
      case "Backspace":
        e.preventDefault();
        if (overviewOpen) return;
        if (flavorPanelOpen) { closeFlavorPanel(); return; }
        prev();
        break;

      case "Home":
        e.preventDefault();
        goTo(0);
        break;

      case "End":
        e.preventDefault();
        goTo(total - 1);
        break;

      case "o":
      case "O":
        e.preventDefault();
        toggleOverview();
        break;

      case "s":
      case "S":
        e.preventDefault();
        openSpeakerNotes();
        break;

      case "f":
      case "F":
        e.preventDefault();
        toggleFullscreen();
        break;

      case "d":
      case "D":
        e.preventDefault();
        toggleDarkMode();
        break;

      case "e":
      case "E":
        if (!e.ctrlKey && !e.metaKey) {
          e.preventDefault();
          if (e.shiftKey && slides[current].dataset.sldrSrc) {
            openSourceEditor();
          } else {
            toggleEditMode();
          }
        }
        break;

      case "t":
      case "T":
        e.preventDefault();
        if (flavorNames.length > 1) toggleFlavorPanel();
        break;

      case "l":
      case "L":
        e.preventDefault();
        cycleLanguage();
        break;

      case "m":
      case "M":
        e.preventDefault();
        toggleMotion();
        break;

      case "Escape":
        if (flavorPanelOpen) {
          e.preventDefault();
          closeFlavorPanel();
        } else if (overviewOpen) {
          e.preventDefault();
          toggleOverview();
        }
        break;

      default:
        break;
    }
  }

  // ---------------------------------------------------------------------------
  // Touch gestures
  // ---------------------------------------------------------------------------
  function initTouch() {
    var startX = 0;
    var startY = 0;
    var threshold = 50;

    deck.addEventListener(
      "touchstart",
      function (e) {
        if (overviewOpen) return;
        var touch = e.touches[0];
        startX = touch.clientX;
        startY = touch.clientY;
      },
      { passive: true }
    );

    deck.addEventListener(
      "touchend",
      function (e) {
        if (overviewOpen) return;
        var touch = e.changedTouches[0];
        var dx = touch.clientX - startX;
        var dy = touch.clientY - startY;

        if (Math.abs(dx) > Math.abs(dy) && Math.abs(dx) > threshold) {
          if (dx < 0) {
            next();
          } else {
            prev();
          }
        }
      },
      { passive: true }
    );
  }

  // ---------------------------------------------------------------------------
  // Overview grid
  // ---------------------------------------------------------------------------
  function toggleOverview() {
    if (!overlay) {
      overlay = createOverlay();
      document.body.appendChild(overlay);
    }

    overviewOpen = !overviewOpen;

    if (overviewOpen) {
      overlay.classList.add("sldr-overview-open");
      overlay.setAttribute("aria-hidden", "false");
      populateOverview();
    } else {
      overlay.classList.remove("sldr-overview-open");
      overlay.setAttribute("aria-hidden", "true");
    }
  }

  function createOverlay() {
    var el = document.createElement("div");
    el.className = "sldr-overview";
    el.setAttribute("aria-hidden", "true");
    el.setAttribute("role", "dialog");
    el.setAttribute("aria-label", "Slide overview");
    return el;
  }

  function populateOverview() {
    overlay.innerHTML = "";

    var grid = document.createElement("div");
    grid.className = "sldr-overview-grid";

    for (var i = 0; i < total; i++) {
      var thumb = document.createElement("button");
      thumb.className = "sldr-overview-thumb";
      if (i === current) thumb.classList.add("sldr-overview-current");
      thumb.dataset.index = i;
      thumb.setAttribute("aria-label", "Go to slide " + (i + 1));

      var clone = slides[i].cloneNode(true);
      clone.classList.remove("active");
      clone.removeAttribute("aria-hidden");
      clone.style.position = "relative";
      clone.style.display = "flex";
      clone.inert = true;
      var logos = slideLogoLayer(slides[i]);
      if (logos) clone.appendChild(logos);

      var wrapper = document.createElement("div");
      wrapper.className = "sldr-overview-content";
      wrapper.appendChild(clone);

      var label = document.createElement("span");
      label.className = "sldr-overview-label";
      label.textContent = i + 1;

      thumb.appendChild(wrapper);
      thumb.appendChild(label);

      thumb.addEventListener("click", onThumbClick);
      grid.appendChild(thumb);
    }

    overlay.appendChild(grid);
    layoutOverview();
  }

  function layoutOverview() {
    // Render the live deck's complete canvas, then contain it in each existing
    // tile. Keeping the same unscaled box also preserves root-derived flavor
    // tokens; resizing only the clone would inherit the wrong padding/metrics.
    var w = deck.clientWidth, h = deck.clientHeight;
    if (!w || !h) return;
    overlay.querySelectorAll('.sldr-overview-thumb').forEach(function (thumb) {
      if (!thumb.clientWidth || !thumb.clientHeight) return;
      var wrapper = thumb.querySelector('.sldr-overview-content');
      var clone = wrapper.querySelector('.sldr-slide');
      var scale = Math.min(thumb.clientWidth / w, thumb.clientHeight / h);
      wrapper.style.width = w + 'px';
      wrapper.style.height = h + 'px';
      wrapper.style.left = (thumb.clientWidth - w * scale) / 2 + 'px';
      wrapper.style.top = (thumb.clientHeight - h * scale) / 2 + 'px';
      wrapper.style.transform = 'scale(' + scale + ')';
      setUnit(clone);
      renderMermaid(clone);
      fitSlide(clone);
    });
  }

  function onThumbClick(e) {
    var btn = e.currentTarget;
    var index = parseInt(btn.dataset.index, 10);
    toggleOverview();
    goTo(index);
  }

  // ---------------------------------------------------------------------------
  // Speaker notes
  // ---------------------------------------------------------------------------
  function openSpeakerNotes() {
    if (notesWin && !notesWin.closed) {
      notesWin.focus();
      syncNotes();
      return;
    }

    notesWin = window.open("", "sldr-notes", "width=500,height=400");
    if (!notesWin) return;

    notesWin.document.write(
      "<!DOCTYPE html><html><head>" +
        '<meta charset="UTF-8">' +
        "<title>Speaker Notes</title>" +
        "<style>" +
        "body { font-family: system-ui, sans-serif; padding: 24px; " +
        "background: #1a1a2e; color: #e0e0e0; line-height: 1.6; }" +
        "h2 { color: #6366f1; margin: 0 0 8px; font-size: 14px; }" +
        "#notes { font-size: 16px; white-space: pre-wrap; }" +
        "#timer { position: fixed; top: 12px; right: 16px; " +
        "font-size: 24px; font-variant-numeric: tabular-nums; color: #888; }" +
        "</style></head><body>" +
        '<div id="timer">00:00</div>' +
        '<h2 id="slide-info"></h2>' +
        '<div id="notes"></div>' +
        "<script>" +
        "var start = Date.now();" +
        "setInterval(function() {" +
        "  var s = Math.floor((Date.now() - start) / 1000);" +
        "  var m = Math.floor(s / 60); s = s % 60;" +
        '  document.getElementById("timer").textContent = ' +
        '    String(m).padStart(2, "0") + ":" + String(s).padStart(2, "0");' +
        "}, 1000);" +
        "</" +
        "script></body></html>"
    );
    notesWin.document.close();

    syncNotes();
  }

  function syncNotes() {
    if (!notesWin || notesWin.closed) return;

    var slide = slides[current];
    var notesEl = slide.querySelector(".sldr-notes");
    var text = notesEl ? notesEl.innerHTML : "<em>No notes for this slide.</em>";

    var infoEl = notesWin.document.getElementById("slide-info");
    var notesDiv = notesWin.document.getElementById("notes");
    if (infoEl) infoEl.textContent = "Slide " + (current + 1) + " / " + total;
    if (notesDiv) notesDiv.innerHTML = text;
  }

  // ---------------------------------------------------------------------------
  // Fullscreen
  // ---------------------------------------------------------------------------
  function toggleFullscreen() {
    if (!document.fullscreenElement) {
      (deck.requestFullscreen || deck.webkitRequestFullscreen || function () {}).call(deck);
    } else {
      (document.exitFullscreen || document.webkitExitFullscreen || function () {}).call(document);
    }
  }

  // ---------------------------------------------------------------------------
  // Resize handling
  // ---------------------------------------------------------------------------
  function onResize() {
    // The slide box changed size: recompute the unit and the fit scale.
    if (slides[current]) { setUnit(slides[current]); fitSlide(slides[current]); }
    if (overviewOpen) layoutOverview();
  }

  // ---------------------------------------------------------------------------
  // Edit mode (contenteditable inline editing)
  // ---------------------------------------------------------------------------
  var editMode = false;
  var editToolbar = null;

  function toggleEditMode() {
    editMode = !editMode;

    // Toggle contenteditable on all slide content areas
    for (var i = 0; i < slides.length; i++) {
      var contentAreas = slides[i].querySelectorAll(
        ".sldr-content, .sldr-left, .sldr-right, .sldr-heading"
      );
      for (var j = 0; j < contentAreas.length; j++) {
        contentAreas[j].contentEditable = editMode ? "true" : "false";
        contentAreas[j].classList.toggle("sldr-editable", editMode);
      }
    }

    if (editMode) {
      document.body.classList.add("sldr-edit-mode");
      if (!editToolbar) editToolbar = createEditToolbar();
      editToolbar.classList.add("sldr-edit-toolbar-visible");
    } else {
      document.body.classList.remove("sldr-edit-mode");
      if (editToolbar) editToolbar.classList.remove("sldr-edit-toolbar-visible");
    }
  }

  function createEditToolbar() {
    var bar = document.createElement("div");
    bar.className = "sldr-edit-toolbar";

    var label = document.createElement("span");
    label.className = "sldr-edit-label";
    label.textContent = "EDIT MODE";
    bar.appendChild(label);

    var actions = [
      { cmd: "bold", icon: "B", title: "Bold (Ctrl+B)" },
      { cmd: "italic", icon: "I", title: "Italic (Ctrl+I)" },
      { cmd: "underline", icon: "U", title: "Underline (Ctrl+U)" },
    ];

    for (var i = 0; i < actions.length; i++) {
      var btn = document.createElement("button");
      btn.className = "sldr-edit-btn";
      btn.setAttribute("title", actions[i].title);
      btn.textContent = actions[i].icon;
      btn.dataset.cmd = actions[i].cmd;
      btn.addEventListener("mousedown", function (ev) {
        ev.preventDefault(); // Keep focus on editable area
        document.execCommand(ev.currentTarget.dataset.cmd, false, null);
      });
      bar.appendChild(btn);
    }

    if (deck.querySelector("[data-sldr-src]")) {
      var sourceEditBtn = document.createElement("button");
      sourceEditBtn.className = "sldr-edit-btn sldr-edit-save";
      sourceEditBtn.setAttribute("title", "Edit current slide markdown (Shift+E)");
      sourceEditBtn.textContent = "Source";
      sourceEditBtn.addEventListener("click", function (e) {
        e.preventDefault();
        openSourceEditor();
      });
      bar.appendChild(sourceEditBtn);
    }

    // Separator
    var sep = document.createElement("span");
    sep.className = "sldr-edit-sep";
    bar.appendChild(sep);

    // Save/Download button
    var saveBtn = document.createElement("button");
    saveBtn.className = "sldr-edit-btn sldr-edit-save";
    saveBtn.setAttribute("title", "Download modified HTML (Ctrl+S)");
    saveBtn.textContent = "Save";
    saveBtn.addEventListener("click", function (e) {
      e.preventDefault();
      downloadModifiedHtml();
    });
    bar.appendChild(saveBtn);

    // Close edit mode button
    var closeBtn = document.createElement("button");
    closeBtn.className = "sldr-edit-btn sldr-edit-close";
    closeBtn.setAttribute("title", "Exit edit mode (E)");
    closeBtn.textContent = "Exit";
    closeBtn.addEventListener("click", function (e) {
      e.preventDefault();
      toggleEditMode();
    });
    bar.appendChild(closeBtn);

    document.body.appendChild(bar);
    return bar;
  }

  function downloadModifiedHtml() {
    // Turn off edit mode temporarily to get clean HTML
    var wasEditing = editMode;
    if (wasEditing) {
      // Remove contenteditable attributes for export
      for (var i = 0; i < slides.length; i++) {
        var areas = slides[i].querySelectorAll("[contenteditable]");
        for (var j = 0; j < areas.length; j++) {
          areas[j].removeAttribute("contenteditable");
          areas[j].classList.remove("sldr-editable");
        }
      }
    }

    // Remove edit toolbar and mode class temporarily
    document.body.classList.remove("sldr-edit-mode");
    if (editToolbar) editToolbar.classList.remove("sldr-edit-toolbar-visible");

    // Get the full document HTML
    var html = "<!DOCTYPE html>\n" + document.documentElement.outerHTML;

    // Restore edit mode
    if (wasEditing) {
      document.body.classList.add("sldr-edit-mode");
      if (editToolbar) editToolbar.classList.add("sldr-edit-toolbar-visible");
      for (var k = 0; k < slides.length; k++) {
        var contentAreas = slides[k].querySelectorAll(
          ".sldr-content, .sldr-left, .sldr-right, .sldr-heading"
        );
        for (var l = 0; l < contentAreas.length; l++) {
          contentAreas[l].contentEditable = "true";
          contentAreas[l].classList.add("sldr-editable");
        }
      }
    }

    // Download
    var blob = new Blob([html], { type: "text/html" });
    var url = URL.createObjectURL(blob);
    var a = document.createElement("a");
    a.href = url;
    a.download = document.title.replace(/[^a-zA-Z0-9_-]/g, "_") + ".html";
    a.click();
    URL.revokeObjectURL(url);
  }

  // Intercept Ctrl+S in edit mode for save
  document.addEventListener("keydown", function (e) {
    var sourceOpen = sourceEditor && sourceEditor.classList.contains("sldr-source-editor-open");
    if (editMode && !sourceOpen && (e.ctrlKey || e.metaKey) && e.key === "s") {
      e.preventDefault();
      downloadModifiedHtml();
    }
  });

  // ---------------------------------------------------------------------------
  // Watch-mode markdown source editor
  // ---------------------------------------------------------------------------
  var sourceEditor = null;
  var sourceTextarea = null;
  var sourceStatus = null;
  var sourcePath = null;

  function setSourceStatus(message, kind) {
    if (!sourceStatus) return;
    sourceStatus.textContent = message;
    sourceStatus.className = "sldr-source-status" + (kind ? " sldr-source-status-" + kind : "");
  }

  function openSourceEditor() {
    var slide = slides[current];
    if (!slide || !slide.dataset.sldrSrc) return;
    sourcePath = slide.dataset.sldrSrc;
    if (!sourceEditor) createSourceEditor();
    sourceEditor.classList.add("sldr-source-editor-open");
    sourceEditor.setAttribute("aria-hidden", "false");
    sourceTextarea.value = "";
    sourceTextarea.disabled = true;
    window.__sldrSourceDirty = false;
    setSourceStatus("Loading " + sourcePath + "…");

    fetch("/__sldr_source?" + new URLSearchParams({ path: sourcePath }))
      .then(function (response) {
        if (!response.ok) return response.text().then(function (text) { throw new Error(text); });
        return response.text();
      })
      .then(function (markdown) {
        sourceTextarea.value = markdown;
        sourceTextarea.disabled = false;
        setSourceStatus(sourcePath);
        sourceTextarea.focus();
      })
      .catch(function (err) {
        setSourceStatus(err.message || "Could not load slide source", "error");
      });
  }

  function createSourceEditor() {
    sourceEditor = document.createElement("div");
    sourceEditor.className = "sldr-source-editor";
    sourceEditor.setAttribute("aria-hidden", "true");
    sourceEditor.innerHTML =
      '<div class="sldr-source-panel" role="dialog" aria-modal="true" aria-label="Edit slide markdown">' +
        '<header class="sldr-source-header"><strong>SLIDE MARKDOWN</strong><span class="sldr-source-status"></span></header>' +
        '<textarea class="sldr-source-textarea" spellcheck="true" aria-label="Slide markdown"></textarea>' +
        '<footer class="sldr-source-actions"><span>Ctrl+S to save | Esc to close</span>' +
          '<button class="sldr-edit-btn sldr-source-cancel">Cancel</button>' +
          '<button class="sldr-edit-btn sldr-edit-save sldr-source-save">Save source</button>' +
        '</footer>' +
      '</div>';
    document.body.appendChild(sourceEditor);
    sourceTextarea = sourceEditor.querySelector(".sldr-source-textarea");
    sourceStatus = sourceEditor.querySelector(".sldr-source-status");
    sourceTextarea.addEventListener("input", function () {
      window.__sldrSourceDirty = true;
      setSourceStatus("Unsaved changes", "dirty");
    });
    sourceEditor.querySelector(".sldr-source-save").addEventListener("click", saveSourceEditor);
    sourceEditor.querySelector(".sldr-source-cancel").addEventListener("click", closeSourceEditor);
    sourceEditor.addEventListener("keydown", function (e) {
      if ((e.ctrlKey || e.metaKey) && e.key === "s") {
        e.preventDefault();
        e.stopPropagation();
        saveSourceEditor();
      } else if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        closeSourceEditor();
      }
    });
    window.addEventListener("sldr:remote-change", function () {
      if (sourceEditor.classList.contains("sldr-source-editor-open")) {
        setSourceStatus("Source changed on disk. Saving will overwrite it", "error");
      }
    });
  }

  function saveSourceEditor() {
    if (!sourcePath || sourceTextarea.disabled) return;
    sourceTextarea.disabled = true;
    setSourceStatus("Saving…");
    fetch("/__sldr_source?" + new URLSearchParams({ path: sourcePath }), {
      method: "PUT",
      headers: { "Content-Type": "text/plain; charset=utf-8" },
      body: sourceTextarea.value,
    }).then(function (response) {
      if (!response.ok) return response.text().then(function (text) { throw new Error(text); });
      window.__sldrSourceDirty = false;
      setSourceStatus("Saved, rebuilding…");
      // The file watcher normally reloads via SSE; this is a fallback in case
      // the filesystem event is dropped by the platform watcher.
      setTimeout(function () { window.location.reload(); }, 1500);
    }).catch(function (err) {
      sourceTextarea.disabled = false;
      window.__sldrSourceDirty = true;
      setSourceStatus(err.message || "Could not save slide source", "error");
    });
  }

  function closeSourceEditor() {
    if (!sourceEditor) return;
    if (window.__sldrSourceDirty && !window.confirm("Discard unsaved markdown changes?")) return;
    window.__sldrSourceDirty = false;
    sourceEditor.classList.remove("sldr-source-editor-open");
    sourceEditor.setAttribute("aria-hidden", "true");
  }

  // ---------------------------------------------------------------------------
  // Boot
  // ---------------------------------------------------------------------------
  updateProgress();
  init();
  // The first fit may use fallback metrics; embedded/custom fonts can settle
  // after boot (or after a language/flavor switch). Refit with their real metrics.
  if (document.fonts) {
    document.fonts.ready.then(window.__sldrFitAll);
    document.fonts.addEventListener('loadingdone', window.__sldrFitAll);
  }
})();
