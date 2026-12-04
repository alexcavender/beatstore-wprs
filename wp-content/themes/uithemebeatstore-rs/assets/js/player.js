(function () {
  "use strict";

  const API_BASE = "/wp-json/beatstore/v1";
  const STATE = {
    beats: [],
    beatsById: new Map(),
    config: {},
    activeId: null,
    isPlaying: false,
    repeat: false,
    cart: [],
    cartTotal: "$0.00",
    cartCurrency: "USD",
    gateways: { stripe: false, paypal: false, paypal_mode: "sandbox", test: true },
    peaksCache: new Map(),
    audioCtx: null,
    rafId: null,
    freeBeatId: null,
    cartReady: null,
    cartOp: Promise.resolve(),
  };

  const audio = document.getElementById("ui-audio");
  const playerEl = document.getElementById("ui-sticky-player");
  const canvas = document.getElementById("ui-player-canvas");
  const scrubber = document.getElementById("ui-player-scrubber");
  const curEl = document.getElementById("ui-player-cur");
  const durEl = document.getElementById("ui-player-dur");
  const artEl = document.getElementById("ui-player-art");
  const titleEl = document.getElementById("ui-player-title");
  const subEl = document.getElementById("ui-player-sub");
  const buyLabelEl = document.getElementById("ui-player-buy-label");
  const volEl = document.getElementById("ui-player-volume");

  function loadCatalogFromDom() {
    const node = document.getElementById("ui-beatstore-catalog");
    if (!node) return;
    try {
      const data = JSON.parse(node.textContent || "{}");
      STATE.config = data.config || {};
      STATE.beats = Array.isArray(data.beats) ? data.beats : [];
      STATE.beatsById.clear();
      for (const beat of STATE.beats) {
        STATE.beatsById.set(String(beat.id), beat);
      }
    } catch (_err) {
      // Ignore malformed JSON.
    }
  }

  function applyServerCartPayload(data) {
    if (!data || !data.ok) return;
    STATE.cart = Array.isArray(data.items) ? data.items : [];
    STATE.cartTotal = data.total || "$0.00";
    STATE.cartCurrency = data.currency || "USD";
    if (data.gateways) {
      STATE.gateways = data.gateways;
    }
    renderCart();
  }

  async function loadCart() {
    try {
      const resp = await fetch(`${API_BASE}/cart`, {
        method: "GET",
        credentials: "same-origin",
        headers: { Accept: "application/json" },
      });
      if (resp.ok) {
        const data = await resp.json();
        applyServerCartPayload(data);
        return;
      }
    } catch (_err) {
      // Fallback to empty cart state if server unreachable.
    }
    renderCart();
  }

  function withCartLock(task) {
    const run = STATE.cartOp.then(async () => {
      if (STATE.cartReady) {
        await STATE.cartReady;
      }
      return task();
    });
    // Keep the chain alive even when a cart call fails.
    STATE.cartOp = run.then(
      () => undefined,
      () => undefined
    );
    return run;
  }

  function formatTime(sec) {
    if (!Number.isFinite(sec) || sec < 0) return "0:00";
    const m = Math.floor(sec / 60);
    const s = Math.floor(sec % 60);
    return m + ":" + (s < 10 ? "0" : "") + s;
  }

  function showToast(msg) {
    const el = document.getElementById("ui-toast");
    if (!el) return;
    el.textContent = msg;
    el.hidden = false;
    clearTimeout(el._timer);
    el._timer = setTimeout(() => {
      el.hidden = true;
    }, 3200);
  }

  // =========================================================================
  // Audio Engine + Real Web Audio Waveform Peaks
  // =========================================================================

  function syntheticPeaks(seed, count) {
    const out = new Float32Array(count);
    let x = Number(seed) || 17;
    for (let i = 0; i < count; i++) {
      x = (x * 1664525 + 1013904223) % 4294967296;
      const env = Math.sin((i / count) * Math.PI) * 0.55 + 0.45;
      out[i] = Math.max(0.14, ((x % 1000) / 1000) * env);
    }
    return out;
  }

  async function ensurePeaks(beat) {
    if (!beat || !beat.src) return syntheticPeaks(1, 96);
    if (STATE.peaksCache.has(beat.src)) return STATE.peaksCache.get(beat.src);

    const fallback = syntheticPeaks(beat.id, 96);
    STATE.peaksCache.set(beat.src, fallback);

    try {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return fallback;
      if (!STATE.audioCtx) STATE.audioCtx = new AC();
      const resp = await fetch(beat.src);
      if (!resp.ok) return fallback;
      const buf = await resp.arrayBuffer();
      const decoded = await STATE.audioCtx.decodeAudioData(buf);
      const data = decoded.getChannelData(0);
      const bars = 96;
      const step = Math.max(1, Math.floor(data.length / bars));
      const peaks = new Float32Array(bars);
      let maxVal = 0.01;
      for (let i = 0; i < bars; i++) {
        let sum = 0;
        const start = i * step;
        const end = Math.min(data.length, start + step);
        for (let j = start; j < end; j++) {
          const v = Math.abs(data[j]);
          if (v > sum) sum = v;
        }
        peaks[i] = sum;
        if (sum > maxVal) maxVal = sum;
      }
      for (let i = 0; i < bars; i++) {
        peaks[i] = Math.max(0.12, peaks[i] / maxVal);
      }
      STATE.peaksCache.set(beat.src, peaks);
      drawWaveform();
      return peaks;
    } catch (_err) {
      return fallback;
    }
  }

  function drawWaveform() {
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(200, Math.floor(rect.width || 520));
    const h = Math.max(32, Math.floor(rect.height || 40));
    if (canvas.width !== w * dpr || canvas.height !== h * dpr) {
      canvas.width = w * dpr;
      canvas.height = h * dpr;
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);

    const beat = STATE.activeId ? STATE.beatsById.get(String(STATE.activeId)) : null;
    const peaks =
      (beat && STATE.peaksCache.get(beat.src)) || syntheticPeaks(beat ? beat.id : 1, 96);

    const progress =
      audio && audio.duration > 0 ? Math.min(1, audio.currentTime / audio.duration) : 0;
    const accent =
      getComputedStyle(document.documentElement).getPropertyValue("--primary").trim() || "#10DDBB";

    const bars = peaks.length;
    const gap = 2;
    const barW = Math.max(2, (w - gap * (bars - 1)) / bars);
    const midY = h / 2;

    for (let i = 0; i < bars; i++) {
      const frac = i / bars;
      const barH = Math.max(4, peaks[i] * (h - 6));
      const x = i * (barW + gap);
      ctx.fillStyle = frac <= progress ? accent : "rgba(255,255,255,0.28)";
      ctx.beginPath();
      ctx.roundRect(x, midY - barH / 2, barW, barH, 2);
      ctx.fill();
    }
  }

  function syncPlayingClasses() {
    document
      .querySelectorAll(".ui-track-row, .ui-beat-card, .ui-single-beat__art-wrap")
      .forEach((el) => {
        el.classList.remove("is-playing");
      });

    if (playerEl) {
      playerEl.classList.toggle("is-playing", STATE.isPlaying);
    }

    if (!STATE.activeId) return;
    if (STATE.isPlaying) {
      document
        .querySelectorAll(`[data-beat-id="${STATE.activeId}"]`)
        .forEach((el) => el.classList.add("is-playing"));
      document
        .querySelectorAll(`.ui-single-beat__play[data-ui-play-id="${STATE.activeId}"]`)
        .forEach((btn) => {
          const wrap = btn.closest(".ui-single-beat__art-wrap");
          if (wrap) wrap.classList.add("is-playing");
        });
    }
  }

  function playBeat(beatId, autoplay = true) {
    const beat = STATE.beatsById.get(String(beatId));
    if (!beat || !audio) return;

    if (String(STATE.activeId) === String(beat.id)) {
      if (audio.paused) {
        audio.play().catch(() => {});
      } else {
        audio.pause();
      }
      return;
    }

    STATE.activeId = String(beat.id);
    if (playerEl) {
      playerEl.hidden = false;
      document.body.classList.add("has-sticky-player");
    }
    if (artEl) artEl.src = beat.art;
    if (titleEl) {
      titleEl.textContent = beat.title;
      titleEl.href = beat.url;
    }
    if (subEl) {
      const parts = [beat.producer];
      if (beat.bpm) parts.push(beat.bpm + " BPM");
      if (beat.key) parts.push(beat.key);
      subEl.textContent = parts.join(" · ");
    }
    if (buyLabelEl) buyLabelEl.textContent = beat.min_price || "License";

    if (beat.src) {
      audio.src = beat.src;
      audio.load();
      ensurePeaks(beat);
      drawWaveform();
      if (autoplay) {
        audio.play().catch(() => {
          showToast("Click play to start audio preview.");
        });
      }
    } else {
      showToast("No audio preview URL configured for this beat.");
    }
    syncPlayingClasses();
  }

  function playAdjacent(delta) {
    if (!STATE.beats.length) return;
    const idx = STATE.beats.findIndex((b) => String(b.id) === String(STATE.activeId));
    const nextIdx =
      idx === -1 ? 0 : (idx + delta + STATE.beats.length) % STATE.beats.length;
    playBeat(STATE.beats[nextIdx].id, true);
  }

  if (audio) {
    audio.volume = volEl ? parseFloat(volEl.value || "0.9") : 0.9;

    audio.addEventListener("play", () => {
      STATE.isPlaying = true;
      syncPlayingClasses();
      const tick = () => {
        if (curEl) curEl.textContent = formatTime(audio.currentTime);
        if (audio.duration && scrubber) {
          scrubber.setAttribute(
            "aria-valuenow",
            String(Math.round((audio.currentTime / audio.duration) * 100))
          );
        }
        drawWaveform();
        if (!audio.paused) STATE.rafId = requestAnimationFrame(tick);
      };
      cancelAnimationFrame(STATE.rafId);
      STATE.rafId = requestAnimationFrame(tick);
    });

    audio.addEventListener("pause", () => {
      STATE.isPlaying = false;
      cancelAnimationFrame(STATE.rafId);
      syncPlayingClasses();
      drawWaveform();
    });

    audio.addEventListener("loadedmetadata", () => {
      if (durEl) durEl.textContent = formatTime(audio.duration);
      drawWaveform();
    });

    audio.addEventListener("ended", () => {
      if (STATE.repeat) {
        audio.currentTime = 0;
        audio.play().catch(() => {});
      } else {
        playAdjacent(1);
      }
    });
  }

  if (scrubber && audio) {
    const seekAt = (clientX) => {
      const rect = scrubber.getBoundingClientRect();
      if (!rect.width || !audio.duration) return;
      const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
      audio.currentTime = ratio * audio.duration;
      if (curEl) curEl.textContent = formatTime(audio.currentTime);
      drawWaveform();
    };
    scrubber.addEventListener("click", (e) => seekAt(e.clientX));
  }

  if (volEl && audio) {
    volEl.addEventListener("input", () => {
      audio.volume = parseFloat(volEl.value || "0.9");
    });
  }

  // =========================================================================
  // License Modal, Free Download Modal, Cart Drawer & Checkout
  // =========================================================================

  function closeAllModals() {
    document.querySelectorAll(".ui-modal").forEach((m) => (m.hidden = true));
  }

  function openLicenseModal(beatId) {
    const beat = STATE.beatsById.get(String(beatId));
    const modal = document.getElementById("ui-license-modal");
    const grid = document.getElementById("ui-modal-tiers");
    if (!beat || !modal || !grid) return;

    const art = document.getElementById("ui-modal-art");
    const title = document.getElementById("ui-license-modal-title");
    const meta = document.getElementById("ui-modal-meta");
    if (art) art.src = beat.art;
    if (title) title.textContent = beat.title;
    if (meta) {
      meta.textContent = [beat.producer, beat.bpm ? beat.bpm + " BPM" : "", beat.key]
        .filter(Boolean)
        .join(" · ");
    }

    grid.innerHTML = (beat.offers || [])
      .map((offer, i) => {
        const lines = (offer.lines || [])
          .map((line) => `<li>&#10003; ${escapeHtml(line)}</li>`)
          .join("");
        return `
          <div class="ui-license-card${i === 1 ? " is-popular" : ""}">
            <div class="ui-license-card__top">
              <h3>${escapeHtml(offer.name)}</h3>
              <div class="ui-license-card__price">${escapeHtml(offer.amount)}</div>
              <div class="ui-license-card__files">${escapeHtml(offer.files)}</div>
            </div>
            <ul class="ui-check-list">${lines}</ul>
            <button type="button" class="ui-btn ui-btn--primary ui-btn--full"
              data-ui-add-cart="${beat.id}" data-ui-offer-id="${escapeHtml(offer.id)}">
              Add to Cart &middot; ${escapeHtml(offer.amount)}
            </button>
          </div>`;
      })
      .join("");

    modal.hidden = false;
  }

  function openFreeModal(beatId) {
    const beat = STATE.beatsById.get(String(beatId));
    const modal = document.getElementById("ui-free-modal");
    const title = document.getElementById("ui-free-modal-title");
    if (!beat || !modal) return;
    STATE.freeBeatId = beat.id;
    if (title) title.textContent = `Download "${beat.title}"`;
    modal.hidden = false;
  }

  async function addToCart(beatId, offerId) {
    const bid = parseInt(String(beatId), 10);
    if (!bid) return;
    return withCartLock(async () => {
      try {
        const resp = await fetch(`${API_BASE}/cart/items`, {
          method: "POST",
          credentials: "same-origin",
          headers: {
            "Content-Type": "application/json",
            Accept: "application/json",
          },
          body: JSON.stringify({ beat_id: bid, offer_id: offerId || "mp3" }),
        });
        const data = await resp.json().catch(() => ({}));
        if (!resp.ok || !data.ok) {
          showToast(data.error || "Could not add license to server cart.");
          return;
        }
        applyServerCartPayload(data);
        closeAllModals();
        openCartDrawer();
        const added = STATE.cart.find((i) => Number(i.beat_id) === bid);
        if (added) {
          showToast(`Added ${added.title} (${added.offer_name}) to server cart.`);
        }
      } catch (_err) {
        showToast("Network error while updating server cart.");
      }
    });
  }

  async function removeFromCart(beatId) {
    const bid = parseInt(String(beatId), 10);
    if (!bid) return;
    return withCartLock(async () => {
      try {
        const resp = await fetch(`${API_BASE}/cart/items?beat_id=${encodeURIComponent(bid)}`, {
          method: "DELETE",
          credentials: "same-origin",
          headers: { Accept: "application/json" },
        });
        const data = await resp.json().catch(() => ({}));
        if (!resp.ok || !data.ok) {
          showToast(data.error || "Could not remove item from server cart.");
          return;
        }
        applyServerCartPayload(data);
      } catch (_err) {
        showToast("Could not remove item from server cart.");
      }
    });
  }

  function renderCart() {
    const countNodes = document.querySelectorAll("[data-ui-cart-count]");
    countNodes.forEach((n) => (n.textContent = String(STATE.cart.length)));

    const list = document.getElementById("ui-cart-items");
    const totalEl = document.getElementById("ui-cart-total");
    if (!list || !totalEl) return;

    if (!STATE.cart.length) {
      list.innerHTML =
        '<div class="ui-empty">Your server cart is empty. Pick any beat and choose a license tier.</div>';
      totalEl.textContent = "$0.00";
      return;
    }

    list.innerHTML = STATE.cart
      .map((item) => {
        return `
          <div class="ui-cart-item">
            <img src="${escapeHtml(item.art)}" alt="" width="44" height="44">
            <div class="ui-cart-item__info">
              <strong>${escapeHtml(item.title)}</strong>
              <span>${escapeHtml(item.offer_name)}</span>
            </div>
            <div class="ui-cart-item__right">
              <strong>${escapeHtml(item.amount)}</strong><br>
              <button type="button" class="ui-cart-item__remove" data-ui-cart-remove="${item.beat_id}">Remove</button>
            </div>
          </div>`;
      })
      .join("");

    totalEl.textContent = STATE.cartTotal || "$0.00";
  }

  function openCartDrawer() {
    const drawer = document.getElementById("ui-cart-drawer");
    if (drawer) drawer.hidden = false;
  }

  function closeCartDrawer() {
    const drawer = document.getElementById("ui-cart-drawer");
    if (drawer) drawer.hidden = true;
  }

  // =========================================================================
  // Instant Client-Side Catalog Filtering
  // =========================================================================

  function applyCatalogFilters() {
    const form = document.querySelector("[data-ui-filter-form]");
    const list = document.querySelector("[data-ui-tracklist]");
    if (!form || !list) return;

    const q = (form.querySelector("[data-ui-filter-q]")?.value || "").trim().toLowerCase();
    const genre = (form.querySelector("[data-ui-filter-genre]")?.value || "").trim().toLowerCase();
    const mood = (form.querySelector("[data-ui-filter-mood]")?.value || "").trim().toLowerCase();
    const bpmVal = (form.querySelector("[data-ui-filter-bpm]")?.value || "").trim();

    let bpmMin = null;
    let bpmMax = null;
    if (bpmVal.includes("-")) {
      const [lo, hi] = bpmVal.split("-").map((n) => parseInt(n, 10));
      if (!Number.isNaN(lo)) bpmMin = lo;
      if (!Number.isNaN(hi)) bpmMax = hi;
    }

    let visible = 0;
    list.querySelectorAll(".ui-track-row").forEach((row) => {
      const rGenre = row.dataset.genre || "";
      const rMood = row.dataset.mood || "";
      const rBpm = parseInt(row.dataset.bpm || "0", 10);
      const rSearch = row.dataset.search || "";

      let ok = true;
      if (genre && !rGenre.includes(genre)) ok = false;
      if (mood && !rMood.includes(mood)) ok = false;
      if (bpmMin !== null && rBpm > 0 && rBpm < bpmMin) ok = false;
      if (bpmMax !== null && rBpm > 0 && rBpm > bpmMax) ok = false;
      if (q && !rSearch.includes(q)) ok = false;

      row.hidden = !ok;
      if (ok) visible++;
    });

    const counter = document.querySelector("[data-ui-visible-count]");
    if (counter) counter.textContent = `${visible} Track${visible === 1 ? "" : "s"}`;
  }

  function bindPageInteractiveHooks() {
    const form = document.querySelector("[data-ui-filter-form]");
    if (form && !form._bound) {
      form._bound = true;
      form.addEventListener("input", applyCatalogFilters);
      form.addEventListener("change", applyCatalogFilters);
      form.addEventListener("submit", (e) => {
        e.preventDefault();
        applyCatalogFilters();
      });
      const reset = form.querySelector("[data-ui-filter-reset]");
      if (reset) {
        reset.addEventListener("click", () => {
          form.reset();
          form.querySelectorAll("input,select").forEach((el) => (el.value = ""));
          applyCatalogFilters();
        });
      }
    }

    const contactForm = document.querySelector("[data-ui-contact-form]");
    if (contactForm && !contactForm._bound) {
      contactForm._bound = true;
      contactForm.addEventListener("submit", (e) => {
        e.preventDefault();
        contactForm.reset();
        showToast("Studio inquiry received (WPRS demo storefront).");
      });
    }

    syncPlayingClasses();
  }

  // =========================================================================
  // Soft Navigation Router (Keeps Sticky Audio Playing Across Pages!)
  // =========================================================================

  function updateActiveNav(pathname) {
    const clean = pathname.replace(/^\/+|\/+$/g, "");
    document.querySelectorAll(".ui-nav__item").forEach((li) => {
      const a = li.querySelector("a");
      if (!a) return;
      const hrefPath = new URL(a.href, window.location.origin).pathname.replace(/^\/+|\/+$/g, "");
      const active = hrefPath === "" ? clean === "" : clean === hrefPath || clean.startsWith(hrefPath + "/");
      li.classList.toggle("is-active", active);
    });
  }

  async function softNavigate(url, push = true) {
    try {
      const parsed = new URL(url, window.location.origin);
      if (parsed.origin !== window.location.origin) {
        window.location.href = url;
        return;
      }
      if (parsed.pathname.startsWith("/wp-admin") || parsed.pathname.startsWith("/wp-login")) {
        window.location.href = url;
        return;
      }

      const resp = await fetch(parsed.href, {
        headers: { "X-Requested-With": "beatstore-wprs-softnav" },
      });
      if (!resp.ok) {
        window.location.href = url;
        return;
      }

      const html = await resp.text();
      const doc = new DOMParser().parseFromString(html, "text/html");
      const nextShell = doc.getElementById("ui-page-shell");
      const curShell = document.getElementById("ui-page-shell");
      if (!nextShell || !curShell) {
        window.location.href = url;
        return;
      }

      curShell.innerHTML = nextShell.innerHTML;
      document.title = doc.title || document.title;

      const freshPayload = doc.getElementById("ui-beatstore-catalog");
      const curPayload = document.getElementById("ui-beatstore-catalog");
      if (freshPayload && curPayload) {
        curPayload.textContent = freshPayload.textContent;
        loadCatalogFromDom();
      }

      if (push) {
        window.history.pushState({ uiSoftNav: true }, "", parsed.href);
      }
      updateActiveNav(parsed.pathname);
      window.scrollTo({ top: 0, behavior: "instant" });
      bindPageInteractiveHooks();
    } catch (_err) {
      window.location.href = url;
    }
  }

  window.addEventListener("popstate", () => {
    softNavigate(window.location.href, false);
  });

  // =========================================================================
  // Global Event Delegation
  // =========================================================================

  document.addEventListener("click", (e) => {
    const target = e.target;
    if (!(target instanceof Element)) return;

    // Soft-nav links
    const navLink = target.closest('a[data-ui-nav="1"]');
    if (navLink && !e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey) {
      const href = navLink.getAttribute("href") || "";
      if (href && !href.startsWith("#")) {
        e.preventDefault();
        const mobileDrawer = document.getElementById("ui-mobile-drawer");
        if (mobileDrawer) mobileDrawer.hidden = true;
        softNavigate(navLink.href, true);
        return;
      }
    }

    // Play beat
    const playBtn = target.closest("[data-ui-play-id]");
    if (playBtn) {
      e.preventDefault();
      playBeat(playBtn.getAttribute("data-ui-play-id"), true);
      return;
    }

    // Sticky player controls
    if (target.closest("[data-ui-play-toggle]")) {
      if (STATE.activeId) {
        playBeat(STATE.activeId);
      } else if (STATE.beats.length) {
        playBeat(STATE.beats[0].id, true);
      }
      return;
    }
    if (target.closest("[data-ui-prev]")) {
      playAdjacent(-1);
      return;
    }
    if (target.closest("[data-ui-next]")) {
      playAdjacent(1);
      return;
    }
    const repBtn = target.closest("[data-ui-repeat]");
    if (repBtn) {
      STATE.repeat = !STATE.repeat;
      repBtn.setAttribute("aria-pressed", String(STATE.repeat));
      showToast(STATE.repeat ? "Repeat track enabled." : "Repeat track disabled.");
      return;
    }

    // Buy license modal triggers
    const buyBtn = target.closest("[data-ui-buy-id]");
    if (buyBtn) {
      e.preventDefault();
      openLicenseModal(buyBtn.getAttribute("data-ui-buy-id"));
      return;
    }
    if (target.closest("[data-ui-buy-active]")) {
      if (STATE.activeId) openLicenseModal(STATE.activeId);
      return;
    }

    // Add to cart
    const addBtn = target.closest("[data-ui-add-cart]");
    if (addBtn) {
      addToCart(addBtn.getAttribute("data-ui-add-cart"), addBtn.getAttribute("data-ui-offer-id"));
      return;
    }

    // Free download modal
    const freeBtn = target.closest("[data-ui-free-id]");
    if (freeBtn) {
      openFreeModal(freeBtn.getAttribute("data-ui-free-id"));
      return;
    }

    // Share link
    const shareBtn = target.closest("[data-ui-share-url]");
    if (shareBtn) {
      const url = shareBtn.getAttribute("data-ui-share-url") || window.location.href;
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(url).then(() => showToast("Beat link copied to clipboard."));
      } else {
        showToast(url);
      }
      return;
    }

    // Cart drawer & actions
    if (target.closest("[data-ui-cart-toggle]")) {
      openCartDrawer();
      return;
    }
    if (target.closest("[data-ui-cart-close]")) {
      closeCartDrawer();
      return;
    }
    const remBtn = target.closest("[data-ui-cart-remove]");
    if (remBtn) {
      removeFromCart(remBtn.getAttribute("data-ui-cart-remove"));
      return;
    }

    // Mobile drawer
    if (target.closest("[data-ui-mobile-toggle]")) {
      const m = document.getElementById("ui-mobile-drawer");
      if (m) m.hidden = false;
      return;
    }
    if (target.closest("[data-ui-mobile-close]")) {
      const m = document.getElementById("ui-mobile-drawer");
      if (m) m.hidden = true;
      return;
    }

    // Modal close
    if (target.closest("[data-ui-modal-close]")) {
      closeAllModals();
      return;
    }
  });

  // Cart clear & checkout buttons
  const clearBtn = document.getElementById("ui-cart-clear");
  if (clearBtn) {
    clearBtn.addEventListener("click", () => {
      withCartLock(async () => {
        try {
          const resp = await fetch(`${API_BASE}/cart`, {
            method: "DELETE",
            credentials: "same-origin",
            headers: { Accept: "application/json" },
          });
          const data = await resp.json().catch(() => ({}));
          if (resp.ok && data.ok) {
            applyServerCartPayload(data);
            showToast("Server cart cleared.");
          } else {
            showToast(data.error || "Could not clear server cart.");
          }
        } catch (_err) {
          showToast("Could not clear server cart.");
        }
      });
    });
  }

  function showCheckoutError(msg) {
    const box = document.getElementById("ui-checkout-error");
    if (!box) return;
    if (!msg) {
      box.hidden = true;
      box.textContent = "";
    } else {
      box.textContent = msg;
      box.hidden = false;
    }
  }

  async function startGatewayCheckout(gateway, triggerBtn) {
    const form = document.getElementById("ui-checkout-form");
    if (form && !form.reportValidity()) return;

    const buyerName = (document.getElementById("ui-buyer-name")?.value || "").trim();
    const buyerEmail = (document.getElementById("ui-buyer-email")?.value || "").trim();
    showCheckoutError("");

    const allBtns = document.querySelectorAll("#ui-checkout-gateways button");
    allBtns.forEach((b) => (b.disabled = true));
    const originalText = triggerBtn ? triggerBtn.textContent : "";
    if (triggerBtn) triggerBtn.textContent = "Connecting to server...";

    try {
      const resp = await fetch(`${API_BASE}/checkout/${gateway}`, {
        method: "POST",
        credentials: "same-origin",
        headers: {
          "Content-Type": "application/json",
          Accept: "application/json",
        },
        body: JSON.stringify({
          buyer_name: buyerName,
          buyer_email: buyerEmail,
        }),
      });
      const data = await resp.json().catch(() => ({}));
      if (!resp.ok || !data.ok || !data.redirect_url) {
        showCheckoutError(data.error || "Checkout could not be started.");
        return;
      }
      window.location.href = data.redirect_url;
    } catch (_err) {
      showCheckoutError("Network error while creating checkout session.");
    } finally {
      allBtns.forEach((b) => (b.disabled = false));
      if (triggerBtn && originalText) triggerBtn.textContent = originalText;
    }
  }

  const checkoutBtn = document.getElementById("ui-checkout-btn");
  if (checkoutBtn) {
    checkoutBtn.addEventListener("click", () => {
      if (!STATE.cart.length) {
        showToast("Add at least one license to your cart first.");
        return;
      }
      closeCartDrawer();
      showCheckoutError("");

      const summary = document.getElementById("ui-checkout-summary");
      if (summary) {
        summary.innerHTML =
          '<ul class="ui-check-list">' +
          STATE.cart
            .map(
              (i) =>
                `<li><strong>${escapeHtml(i.title)}</strong> &mdash; ${escapeHtml(i.offer_name)} (${escapeHtml(i.amount)})</li>`
            )
            .join("") +
          `</ul><p><strong>Server-Verified Total (${escapeHtml(STATE.cartCurrency)}): ${escapeHtml(STATE.cartTotal)}</strong></p>`;
      }

      const gwBox = document.getElementById("ui-checkout-gateways");
      if (gwBox) {
        const g = STATE.gateways || {};
        const btns = [];
        if (g.stripe) {
          btns.push(
            `<button type="button" class="ui-btn ui-btn--stripe ui-btn--full" data-ui-pay-gateway="stripe">Pay ${escapeHtml(STATE.cartTotal)} with Card (Stripe)</button>`
          );
        }
        if (g.paypal) {
          const modeLbl = g.paypal_mode === "live" ? "PayPal" : "PayPal Sandbox";
          btns.push(
            `<button type="button" class="ui-btn ui-btn--paypal ui-btn--full" data-ui-pay-gateway="paypal">Pay ${escapeHtml(STATE.cartTotal)} with ${modeLbl}</button>`
          );
        }
        if (g.test) {
          btns.push(
            `<button type="button" class="ui-btn ui-btn--primary ui-btn--full" data-ui-pay-gateway="test">Complete Server Test Order (${escapeHtml(STATE.cartTotal)})</button>`
          );
        }
        if (!g.stripe && !g.paypal) {
          btns.push(
            '<p class="ui-gateway-hint">Add Stripe or PayPal API keys in <strong>WP Admin &rarr; BeatStore</strong> to show live card and PayPal buttons.</p>'
          );
        }
        gwBox.innerHTML = btns.join("");
      }

      const modal = document.getElementById("ui-checkout-modal");
      if (modal) modal.hidden = false;
    });
  }

  const checkoutForm = document.getElementById("ui-checkout-form");
  if (checkoutForm) {
    checkoutForm.addEventListener("submit", (e) => {
      e.preventDefault();
      const firstBtn = checkoutForm.querySelector("[data-ui-pay-gateway]");
      if (firstBtn) {
        startGatewayCheckout(firstBtn.getAttribute("data-ui-pay-gateway"), firstBtn);
      }
    });
    checkoutForm.addEventListener("click", (e) => {
      const btn = e.target instanceof Element ? e.target.closest("[data-ui-pay-gateway]") : null;
      if (btn) {
        startGatewayCheckout(btn.getAttribute("data-ui-pay-gateway"), btn);
      }
    });
  }

  if (new URLSearchParams(window.location.search).get("checkout") === "canceled") {
    showToast("Checkout was canceled. Your server cart items are still saved.");
  }

  const freeForm = document.getElementById("ui-free-form");
  if (freeForm) {
    freeForm.addEventListener("submit", (e) => {
      e.preventDefault();
      const beat = STATE.beatsById.get(String(STATE.freeBeatId));
      closeAllModals();
      freeForm.reset();
      if (beat && beat.src) {
        const a = document.createElement("a");
        a.href = beat.src;
        a.download = (beat.slug || "beat") + "-preview.mp3";
        document.body.appendChild(a);
        a.click();
        a.remove();
        showToast(`Downloading ${beat.title} preview MP3.`);
      }
    });
  }

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      closeAllModals();
      closeCartDrawer();
      const m = document.getElementById("ui-mobile-drawer");
      if (m) m.hidden = true;
    }
    if (
      e.code === "Space" &&
      STATE.activeId &&
      !["INPUT", "TEXTAREA", "SELECT", "BUTTON"].includes(document.activeElement?.tagName || "")
    ) {
      e.preventDefault();
      playBeat(STATE.activeId);
    }
  });

  window.addEventListener("resize", drawWaveform);

  function escapeHtml(str) {
    return String(str || "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  // Boot — establish cart cookie before any add/remove can race a fresh session.
  loadCatalogFromDom();
  STATE.cartReady = loadCart().finally(() => {
    STATE.cartReady = null;
  });
  bindPageInteractiveHooks();
  drawWaveform();
})();
