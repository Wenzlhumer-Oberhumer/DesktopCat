(() => {
  const APP_VERSION = "8.2.0";
  const STORAGE_KEY = "desktopcat_state_v1";
  const REPO_API = "https://api.github.com/repos/Wenzlhumer-Oberhumer/DesktopCat/releases/latest";

  const SPECIES = [
    { id: "cat_mochi", name: "Kylie (Katze)", fur: "#f5efe6", accent: "#c98b5b", ear: "#ffadbc", sound: "Miau~" },
    { id: "cat_luna", name: "Luna (Katze)", fur: "#2f3340", accent: "#6d748f", ear: "#a292ff", sound: "Mrrp~" },
    { id: "dog_shiba", name: "Shiba", fur: "#e3a65d", accent: "#fff3df", ear: "#d9823c", sound: "Wuff!" },
    { id: "animal_penguin", name: "Pinguin", fur: "#263140", accent: "#f2f6ff", ear: "#f5a623", sound: "Noot!" },
    { id: "animal_bunny", name: "Häschen", fur: "#f7eff2", accent: "#f2d6df", ear: "#ff9bb5", sound: "Mümmel~" },
    { id: "animal_fox", name: "Fuchs", fur: "#e07138", accent: "#fff4e6", ear: "#3e2723", sound: "Yip!" },
    { id: "animal_panda", name: "Panda", fur: "#f5f5f5", accent: "#23262d", ear: "#23262d", sound: "Mampf~" },
    { id: "animal_frog", name: "Frosch", fur: "#72bd68", accent: "#d7f0b2", ear: "#4d9146", sound: "Quak!" },
  ];

  const THEMES = [
    { id: "auto", label: "Auto (Jahreszeit)", sky: "#1c263e" },
    { id: "winter", label: "❄ Winter", sky: "#1c263e" },
    { id: "spring", label: "🌸 Frühling", sky: "#33263a" },
    { id: "summer", label: "☀ Sommer", sky: "#1a3348" },
    { id: "autumn", label: "🍂 Herbst", sky: "#362521" },
    { id: "halloween", label: "🎃 Halloween", sky: "#201730" },
    { id: "newyear", label: "🎆 Silvester", sky: "#16182c" },
    { id: "starry", label: "🌌 Sternennacht", sky: "#10162a" },
  ];

  const defaultState = {
    species: "cat_mochi",
    theme: "auto",
    particles: true,
    density: 50,
    wind: 10,
    sound: true,
    hunger: 80,
    happiness: 88,
    bubblesPopped: 0,
    notes: [],
  };

  function loadState() {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (!raw) return { ...defaultState };
      const parsed = JSON.parse(raw);
      return { ...defaultState, ...parsed, notes: Array.isArray(parsed.notes) ? parsed.notes : [] };
    } catch {
      return { ...defaultState };
    }
  }

  let state = loadState();
  function saveState() {
    try { localStorage.setItem(STORAGE_KEY, JSON.stringify(state)); } catch {}
  }

  function resolveTheme(id) {
    if (id !== "auto") return id;
    const now = new Date();
    const m = now.getMonth() + 1;
    const d = now.getDate();
    if (m === 10 && d >= 24) return "halloween";
    if ((m === 12 && d >= 30) || (m === 1 && d <= 2)) return "newyear";
    if (m === 12 || m <= 2) return "winter";
    if (m <= 5) return "spring";
    if (m <= 8) return "summer";
    return "autumn";
  }

  // Audio feedback via Web Audio API
  let audioCtx = null;
  function beep(freq = 520, dur = 0.09, type = "sine") {
    if (!state.sound) return;
    try {
      audioCtx = audioCtx || new (window.AudioContext || window.webkitAudioContext)();
      const osc = audioCtx.createOscillator();
      const gain = audioCtx.createGain();
      osc.type = type;
      osc.frequency.setValueAtTime(freq, audioCtx.currentTime);
      osc.frequency.exponentialRampToValueAtTime(freq * 1.25, audioCtx.currentTime + dur);
      gain.gain.setValueAtTime(0.08, audioCtx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.001, audioCtx.currentTime + dur);
      osc.connect(gain);
      gain.connect(audioCtx.destination);
      osc.start();
      osc.stop(audioCtx.currentTime + dur);
    } catch {}
  }

  // UI refs
  const $ = (id) => document.getElementById(id);
  const canvas = $("stageCanvas");
  const ctx = canvas.getContext("2d");
  const bubbleEl = $("speechBubble");
  let bubbleTimer = null;
  function say(text, secs = 3.5) {
    bubbleEl.textContent = text;
    bubbleEl.classList.remove("hidden");
    clearTimeout(bubbleTimer);
    bubbleTimer = setTimeout(() => bubbleEl.classList.add("hidden"), secs * 1000);
  }

  function renderStats() {
    $("hungerBar").style.width = `${state.hunger}%`;
    $("hungerVal").textContent = `${state.hunger}%`;
    $("happyBar").style.width = `${state.happiness}%`;
    $("happyVal").textContent = `${state.happiness}%`;
    $("bubblesScore").textContent = String(state.bubblesPopped);
    $("soundToggleBtn").textContent = state.sound ? "🔊 Sound: An" : "🔇 Sound: Aus";
    $("particlesToggle").checked = Boolean(state.particles);
    $("densitySlider").value = String(state.density);
    $("densityVal").textContent = `${state.density}%`;
    $("windSlider").value = String(state.wind);
    $("windVal").textContent = String(state.wind);
    const sp = SPECIES.find((s) => s.id === state.species) || SPECIES[0];
    $("petTitle").textContent = sp.name.split(" ")[0];
    document.querySelectorAll(".theme-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.theme === state.theme);
    });
  }

  function renderNotes() {
    const ul = $("notesList");
    ul.innerHTML = "";
    for (const n of state.notes) {
      const li = document.createElement("li");
      li.className = `note-item${n.done ? " done" : ""}`;
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = Boolean(n.done);
      cb.onchange = () => { n.done = cb.checked; saveState(); renderNotes(); };
      const span = document.createElement("span");
      span.textContent = n.text;
      const del = document.createElement("button");
      del.className = "btn";
      del.type = "button";
      del.textContent = "🗑";
      del.onclick = () => {
        state.notes = state.notes.filter((x) => x.id !== n.id);
        saveState();
        renderNotes();
      };
      li.append(cb, span, del);
      ul.appendChild(li);
    }
  }

  function addChat(me, text) {
    const div = document.createElement("div");
    div.className = `msg ${me ? "me" : "pet"}`;
    div.textContent = text;
    const log = $("chatLog");
    log.appendChild(div);
    log.scrollTop = log.scrollHeight;
  }

  // Tabs
  function switchTab(name) {
    document.querySelectorAll(".tab").forEach((t) => t.classList.toggle("active", t.dataset.tab === name));
    document.querySelectorAll(".panel").forEach((p) => p.classList.toggle("active", p.id === `tab-${name}`));
  }
  document.querySelectorAll(".tab").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });
  const initTab = new URLSearchParams(location.search).get("tab");
  if (initTab === "downloads") switchTab("downloads");

  // Populate species & themes
  const spSelect = $("speciesSelect");
  for (const s of SPECIES) {
    const opt = document.createElement("option");
    opt.value = s.id;
    opt.textContent = s.name;
    spSelect.appendChild(opt);
  }
  spSelect.value = state.species;
  spSelect.onchange = () => {
    state.species = spSelect.value;
    saveState();
    renderStats();
    const sp = SPECIES.find((s) => s.id === state.species) || SPECIES[0];
    say(sp.sound);
    beep(620, 0.1);
  };

  const themeBox = $("themeButtons");
  for (const t of THEMES) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "theme-btn";
    b.dataset.theme = t.id;
    b.textContent = t.label;
    b.onclick = () => {
      state.theme = t.id;
      saveState();
      renderStats();
    };
    themeBox.appendChild(b);
  }

  $("particlesToggle").onchange = (e) => {
    state.particles = e.target.checked;
    if (!state.particles) particles.length = 0;
    saveState();
    renderStats();
  };
  $("densitySlider").oninput = (e) => {
    state.density = Number(e.target.value);
    if (state.density === 0) particles.length = 0;
    saveState();
    renderStats();
  };
  $("windSlider").oninput = (e) => {
    state.wind = Number(e.target.value);
    saveState();
    renderStats();
  };

  // Actions
  let hearts = [];
  let bubblesActive = initTab === "play";
  let bubbles = [];
  let particles = [];
  let pointer = null;
  let prevPointer = null;
  let bounce = 0;

  function spawnHearts(cx, cy, count = 4) {
    for (let i = 0; i < count; i++) {
      hearts.push({
        x: cx + (Math.random() - 0.5) * 44,
        y: cy - 30,
        vy: 35 + Math.random() * 25,
        life: 1.4,
      });
    }
  }

  $("petBtn").onclick = () => {
    state.happiness = Math.min(100, state.happiness + 6);
    saveState();
    renderStats();
    bounce = 1;
    spawnHearts(canvas.width / 2, canvas.height * 0.62, 5);
    const sp = SPECIES.find((s) => s.id === state.species) || SPECIES[0];
    say(`${sp.sound} Danke fürs Streicheln! 💖`);
    beep(660, 0.11);
  };
  $("feedBtn").onclick = () => {
    state.hunger = Math.min(100, state.hunger + 15);
    state.happiness = Math.min(100, state.happiness + 4);
    saveState();
    renderStats();
    bounce = 0.8;
    say("Nom nom nom! Lecker! 🐟");
    beep(420, 0.12, "triangle");
  };
  $("bubblesBtn").onclick = () => {
    bubblesActive = !bubblesActive;
    if (!bubblesActive) bubbles = [];
    say(bubblesActive ? "Tippe die Seifenblasen an! 🫧" : "Blasen pausiert.");
  };
  $("soundToggleBtn").onclick = () => {
    state.sound = !state.sound;
    saveState();
    renderStats();
  };

  $("chatForm").onsubmit = (e) => {
    e.preventDefault();
    const msg = $("chatInput").value.trim();
    if (!msg) return;
    $("chatInput").value = "";
    addChat(true, msg);
    const low = msg.toLowerCase();
    let reply;
    if (/(kein|ohne|aus|stop).*schnee|schnee.*(aus|stop|weg)|no snow|partikel aus/.test(low)) {
      state.particles = false;
      particles = [];
      saveState();
      renderStats();
      reply = "Alles klar — Schnee & Partikel sind aus und bleiben auch nach Updates aus! ❄❌";
    } else if (/leicht.*schnee|wenig.*schnee|light snow/.test(low)) {
      state.particles = true;
      state.density = 25;
      saveState();
      renderStats();
      reply = "Leichter Schnee aktiviert (25%).";
    } else if (/viel.*schnee|sturm|heavy snow|schnee.*an/.test(low)) {
      state.particles = true;
      state.density = 80;
      saveState();
      renderStats();
      reply = "Winter-Schneefall aktiviert (80%)! ❄";
    } else if (/hallo|hi|hey/.test(low)) {
      const sp = SPECIES.find((s) => s.id === state.species) || SPECIES[0];
      reply = `${sp.sound} Schön, dass du da bist!`;
    } else {
      const sp = SPECIES.find((s) => s.id === state.species) || SPECIES[0];
      reply = `${sp.sound} (Offline-Modus — für lokale KI-Chats nutze die Windows/Desktop-Version!)`;
    }
    addChat(false, reply);
    say(reply, 4.5);
    beep(560, 0.08);
  };

  $("noteForm").onsubmit = (e) => {
    e.preventDefault();
    const text = $("noteInput").value.trim();
    if (!text) return;
    $("noteInput").value = "";
    state.notes.unshift({ id: Date.now(), text, done: false });
    saveState();
    renderNotes();
  };

  // Pointer interactions (wind + pet tap + bubble pop)
  function canvasPos(ev) {
    const r = canvas.getBoundingClientRect();
    return {
      x: ((ev.clientX - r.left) / r.width) * canvas.width,
      y: ((ev.clientY - r.top) / r.height) * canvas.height,
    };
  }
  canvas.addEventListener("pointermove", (ev) => { pointer = canvasPos(ev); });
  canvas.addEventListener("pointerleave", () => { pointer = null; prevPointer = null; });
  canvas.addEventListener("pointerdown", (ev) => {
    const p = canvasPos(ev);
    let popped = 0;
    if (bubblesActive) {
      bubbles = bubbles.filter((b) => {
        if (Math.hypot(p.x - b.x, p.y - b.y) <= b.r + 12) {
          popped++;
          return false;
        }
        return true;
      });
    }
    if (popped > 0) {
      state.bubblesPopped += popped;
      saveState();
      renderStats();
      beep(780, 0.06);
      return;
    }
    const cx = canvas.width / 2;
    const cy = canvas.height * 0.64;
    if (Math.hypot(p.x - cx, p.y - cy) < 95) {
      $("petBtn").click();
    }
  });

  function drawPet(cx, cy, t, sp) {
    const bob = Math.sin(t * 2.6) * 4 - bounce * 18;
    const y = cy + bob;
    const blink = (t % 4.2) > 4.04;

    ctx.save();
    ctx.translate(cx, y);

    // Shadow
    ctx.fillStyle = "rgba(0,0,0,0.28)";
    ctx.beginPath();
    ctx.ellipse(0, 68 - bob * 0.35, 58, 12, 0, 0, Math.PI * 2);
    ctx.fill();

    // Tail
    ctx.strokeStyle = sp.accent;
    ctx.lineWidth = 14;
    ctx.lineCap = "round";
    ctx.beginPath();
    ctx.moveTo(42, 34);
    ctx.quadraticCurveTo(86, 18 + Math.sin(t * 3.5) * 16, 78, -14);
    ctx.stroke();

    // Body
    ctx.fillStyle = sp.fur;
    ctx.beginPath();
    ctx.ellipse(0, 26, 48, 42, 0, 0, Math.PI * 2);
    ctx.fill();

    // Belly patch
    ctx.fillStyle = "#fffaf4";
    ctx.beginPath();
    ctx.ellipse(0, 32, 28, 25, 0, 0, Math.PI * 2);
    ctx.fill();

    // Ears
    const earH = sp.id === "animal_bunny" ? 68 : 34;
    ctx.fillStyle = sp.fur;
    [-1, 1].forEach((side) => {
      ctx.beginPath();
      ctx.moveTo(side * 16, -34);
      ctx.lineTo(side * 42, -34 - earH);
      ctx.lineTo(side * 46, -12);
      ctx.closePath();
      ctx.fill();
      ctx.fillStyle = sp.ear;
      ctx.beginPath();
      ctx.moveTo(side * 22, -30);
      ctx.lineTo(side * 38, -28 - earH * 0.65);
      ctx.lineTo(side * 40, -16);
      ctx.closePath();
      ctx.fill();
      ctx.fillStyle = sp.fur;
    });

    // Head
    ctx.fillStyle = sp.fur;
    ctx.beginPath();
    ctx.ellipse(0, -16, 52, 42, 0, 0, Math.PI * 2);
    ctx.fill();

    // Calico patch for Kylie
    if (sp.id === "cat_mochi") {
      ctx.fillStyle = sp.accent;
      ctx.beginPath();
      ctx.ellipse(-28, -32, 22, 16, -0.4, 0, Math.PI * 2);
      ctx.fill();
    }

    // Eyes
    ctx.fillStyle = "#1c1f28";
    if (blink) {
      ctx.lineWidth = 3.5;
      ctx.strokeStyle = "#1c1f28";
      [-18, 18].forEach((ex) => {
        ctx.beginPath();
        ctx.moveTo(ex - 7, -14);
        ctx.lineTo(ex + 7, -14);
        ctx.stroke();
      });
    } else {
      [-18, 18].forEach((ex) => {
        ctx.beginPath();
        ctx.arc(ex, -14, 6.5, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = "#fff";
        ctx.beginPath();
        ctx.arc(ex + 2, -16, 2.2, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = "#1c1f28";
      });
    }

    // Cheeks
    ctx.fillStyle = "rgba(255, 143, 177, 0.45)";
    [-31, 31].forEach((cx2) => {
      ctx.beginPath();
      ctx.ellipse(cx2, -4, 9, 5, 0, 0, Math.PI * 2);
      ctx.fill();
    });

    // Nose & smile
    ctx.fillStyle = "#ff8fb1";
    ctx.beginPath();
    ctx.arc(0, -5, 4, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = "#1c1f28";
    ctx.lineWidth = 2.4;
    ctx.beginPath();
    ctx.arc(-5, 0, 5, 0, Math.PI);
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(5, 0, 5, 0, Math.PI);
    ctx.stroke();

    ctx.restore();
  }

  let lastT = performance.now();
  function frame(now) {
    const dt = Math.min(0.05, Math.max(0.001, (now - lastT) / 1000));
    lastT = now;
    const t = now / 1000;
    bounce = Math.max(0, bounce - dt * 3.2);

    const active = resolveTheme(state.theme);
    const themeObj = THEMES.find((x) => x.id === active) || THEMES[1];
    ctx.fillStyle = themeObj.sky;
    ctx.fillRect(0, 0, canvas.width, canvas.height);

    // Horizon ground hill
    ctx.fillStyle = active === "winter" ? "rgba(225,240,255,0.2)" : "rgba(255,255,255,0.08)";
    ctx.beginPath();
    ctx.ellipse(canvas.width / 2, canvas.height + 60, canvas.width * 0.72, 160, 0, 0, Math.PI * 2);
    ctx.fill();

    // Particles (respect persistent "no snow" setting!)
    const target = state.particles && state.density > 0 ? Math.round((state.density / 100) * 75) : 0;
    while (particles.length < target) {
      particles.push({
        x: Math.random() * canvas.width,
        y: Math.random() * canvas.height,
        vx: (Math.random() - 0.5) * 24,
        vy: 30 + Math.random() * 52,
        r: 2 + Math.random() * 4,
        hue: Math.floor(Math.random() * 4),
      });
    }
    if (particles.length > target) particles.length = target;

    const dv = pointer && prevPointer
      ? { x: (pointer.x - prevPointer.x) / dt, y: (pointer.y - prevPointer.y) / dt }
      : null;
    prevPointer = pointer ? { ...pointer } : null;

    for (const p of particles) {
      if (dv && pointer) {
        const dist = Math.hypot(p.x - pointer.x, p.y - pointer.y);
        if (dist < 130) {
          const w = 1 - dist / 130;
          p.x += Math.max(-420, Math.min(420, dv.x)) * w * dt * 0.3;
          p.y += Math.max(-280, Math.min(280, dv.y)) * w * dt * 0.2;
        }
      }
      p.x += (p.vx + state.wind) * dt;
      p.y += (active === "summer" ? -p.vy * 0.45 : p.vy) * dt;
      if (p.y > canvas.height + 10) { p.y = -8; p.x = Math.random() * canvas.width; }
      if (p.y < -10) { p.y = canvas.height + 8; p.x = Math.random() * canvas.width; }
      if (p.x > canvas.width + 10) p.x = -8;
      if (p.x < -10) p.x = canvas.width + 8;

      if (active === "spring") ctx.fillStyle = "rgba(255,190,215,0.85)";
      else if (active === "summer") ctx.fillStyle = "rgba(255,232,120,0.85)";
      else if (active === "autumn") ctx.fillStyle = ["#e88238", "#d4562c", "#f0bc48", "#be602a"][p.hue];
      else if (active === "newyear") ctx.fillStyle = ["#ff8cb4", "#ffe060", "#6edcFF", "#a8ff8c"][p.hue];
      else ctx.fillStyle = "rgba(240,248,255,0.86)";

      ctx.beginPath();
      ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
      ctx.fill();
    }

    // Companion
    const sp = SPECIES.find((s) => s.id === state.species) || SPECIES[0];
    drawPet(canvas.width / 2, canvas.height * 0.64, t, sp);

    // Bubbles minigame
    if (bubblesActive) {
      if (bubbles.length < 9 && Math.random() < dt * 2.4) {
        bubbles.push({
          x: 40 + Math.random() * (canvas.width - 80),
          y: canvas.height - 16,
          vy: 42 + Math.random() * 48,
          r: 18 + Math.random() * 14,
        });
      }
      bubbles = bubbles.filter((b) => {
        b.y -= b.vy * dt;
        ctx.fillStyle = "rgba(160,225,255,0.28)";
        ctx.strokeStyle = "rgba(220,248,255,0.9)";
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(b.x, b.y, b.r, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
        return b.y + b.r > 0;
      });
    }

    // Hearts
    hearts = hearts.filter((h) => {
      h.y -= h.vy * dt;
      h.life -= dt;
      ctx.font = "22px sans-serif";
      ctx.globalAlpha = Math.max(0, Math.min(1, h.life));
      ctx.fillText("💖", h.x - 10, h.y);
      ctx.globalAlpha = 1;
      return h.life > 0;
    });

    requestAnimationFrame(frame);
  }

  // GitHub Releases lookup for Downloads tab
  async function loadLatestRelease(showMsg = false) {
    try {
      const res = await fetch(REPO_API, { headers: { Accept: "application/vnd.github+json" } });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const data = await res.json();
      const tag = data.tag_name || `v${APP_VERSION}`;
      $("releaseMeta").textContent = `Neuestes Release: ${tag}`;
      const find = (re) => (data.assets || []).find((a) => re.test(a.name));
      const win = find(/^DesktopCat-Setup-.*\.exe$/i);
      const mac = find(/^DesktopCat-macOS-.*\.dmg$/i);
      const lin = find(/^DesktopCat-Linux-.*\.tar\.gz$/i);
      const apk = find(/^DesktopCat-Android-.*\.apk$/i);
      if (win) $("dlWin").href = win.browser_download_url;
      if (mac) $("dlMac").href = mac.browser_download_url;
      if (lin) $("dlLinux").href = lin.browser_download_url;
      if (apk) $("dlAndroid").href = apk.browser_download_url;
      if (showMsg) {
        const remote = tag.replace(/^v/, "");
        $("updateStatus").textContent = remote === APP_VERSION
          ? `Du bist aktuell (v${APP_VERSION}).`
          : `Neu verfügbar: v${remote}`;
      }
    } catch {
      $("releaseMeta").textContent = `Offline — lokal installiert: v${APP_VERSION}`;
    }
  }
  $("checkReleaseBtn").onclick = () => loadLatestRelease(true);

  // PWA install prompt
  let deferredInstall = null;
  window.addEventListener("beforeinstallprompt", (ev) => {
    ev.preventDefault();
    deferredInstall = ev;
    $("installPwaBtn").classList.remove("hidden");
  });
  $("installPwaBtn").onclick = async () => {
    if (!deferredInstall) return;
    deferredInstall.prompt();
    await deferredInstall.userChoice;
    deferredInstall = null;
    $("installPwaBtn").classList.add("hidden");
  };

  // Android native WebView bridge detection
  if (window.DesktopCatAndroid) {
    const ovBtn = $("androidOverlayBtn");
    const upBtn = $("androidCheckUpdateBtn");
    ovBtn.classList.remove("hidden");
    upBtn.classList.remove("hidden");
    ovBtn.onclick = () => { window.DesktopCatAndroid.toggleOverlay(); };
    upBtn.onclick = () => { window.DesktopCatAndroid.checkForUpdate(); };
  }

  // Service Worker auto-update without losing localStorage settings
  let waitingWorker = null;
  if ("serviceWorker" in navigator) {
    navigator.serviceWorker.register("sw.js").then((reg) => {
      reg.addEventListener("updatefound", () => {
        const nw = reg.installing;
        if (!nw) return;
        nw.addEventListener("statechange", () => {
          if (nw.state === "installed" && navigator.serviceWorker.controller) {
            waitingWorker = nw;
            $("updateBanner").classList.remove("hidden");
          }
        });
      });
      setInterval(() => reg.update(), 30 * 60 * 1000);
    }).catch(() => {});

    navigator.serviceWorker.addEventListener("controllerchange", () => {
      location.reload();
    });
  }
  $("updateApplyBtn").onclick = () => {
    if (waitingWorker) waitingWorker.postMessage({ type: "SKIP_WAITING" });
  };

  renderStats();
  renderNotes();
  loadLatestRelease(false);
  requestAnimationFrame(frame);
})();
