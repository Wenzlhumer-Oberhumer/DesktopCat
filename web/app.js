(() => {
  const APP_VERSION = "8.4.0";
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

  const preferences = [
    ["Lachs","Kraul mich hinter den Ohren.","pet"], ["Milchsnack","Lass uns Blasen jagen.","play"],
    ["Hundekeks","Ein Keks wäre herrlich.","feed"], ["Hering","Kannst du mir einen Hering bringen?","feed"],
    ["Möhre","Streich mir über die langen Ohren.","pet"], ["Beeren","Fang eine Blase mit mir.","play"],
    ["Bambus","Hast du frischen Bambus?","feed"], ["Mücke","Die Blasen erinnern mich an meinen Teich.","play"],
  ];
  SPECIES.forEach((s,i)=>{ [s.food,s.wish,s.favorite]=preferences[i]; });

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

  const warning = document.getElementById("storageWarning");
  let unreadable=false;
  function loadState() {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (!raw) return { ...defaultState };
      const parsed = JSON.parse(raw);
      return { ...defaultState, ...parsed, notes: Array.isArray(parsed.notes) ? parsed.notes.filter(n=>typeof n?.text==="string") : [] };
    } catch {
      unreadable=true;
      warning.classList.remove("hidden");
      return { ...defaultState };
    }
  }

  let state = loadState();
  if(!SPECIES.some(s=>s.id===state.species)) state.species=SPECIES[0].id;
  state.pets = state.pets && typeof state.pets==="object" && !Array.isArray(state.pets) ? state.pets : {};
  // Keep the 8.3 shared scores with the companion last selected.
  let pet = state.pets[state.species] ||= {hunger:state.hunger,happiness:state.happiness,bubblesPopped:state.bubblesPopped};
  const companion = () => SPECIES.find(s=>s.id===state.species);
  const title = () => companion().name.split(" ")[0];
  const day = () => new Date().toDateString();
  function saveState() {
    if(unreadable) return;
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
      warning.classList.add("hidden");
    } catch { warning.classList.remove("hidden"); }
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
  let scene="outside";
  let bubbleTimer = null;
  function say(text, secs = 3.5) {
    bubbleEl.textContent = text;
    bubbleEl.classList.remove("hidden");
    clearTimeout(bubbleTimer);
    bubbleTimer = setTimeout(() => bubbleEl.classList.add("hidden"), secs * 1000);
  }

  function renderStats() {
    $("hungerBar").style.width = `${pet.hunger}%`;
    $("hungerVal").textContent = `${pet.hunger}%`;
    $("happyBar").style.width = `${pet.happiness}%`;
    $("happyVal").textContent = `${pet.happiness}%`;
    $("bubblesScore").textContent = String(pet.bubblesPopped);
    $("soundToggleBtn").textContent = state.sound ? "🔊 Sound: An" : "🔇 Sound: Aus";
    $("particlesToggle").checked = Boolean(state.particles);
    $("densitySlider").value = String(state.density);
    $("densityVal").textContent = `${state.density}%`;
    $("windSlider").value = String(state.wind);
    $("windVal").textContent = String(state.wind);
    const sp = SPECIES.find((s) => s.id === state.species) || SPECIES[0];
    $("petTitle").textContent = title();
    if($("petIcon").dataset.pet!==sp.id) {
      $("petIcon").src=stage.icon(sp);
      $("petIcon").dataset.pet=sp.id;
    }
    $("petMood").textContent = pet.today===day() ? "Tageswunsch erfüllt ♥" : sp.wish;
    $("chatInput").placeholder="Schreib "+title()+" etwas …";
    canvas.setAttribute("aria-label",title()+" · "+sp.wish);
    $("feedBtn").textContent="🍲 "+sp.food;
    $("feedBtn").title=title()+" füttern";
    $("letterTitle").textContent="✉ Tagesbrief von "+title()+" · "+new Date().toLocaleDateString("de-DE",{day:"numeric",month:"long"});
    const greetings=["Unter der Bank liegt ein winziger Stern. Ich glaube, er wartet auf uns.",
      "Heute habe ich unseren Platz am Fenster für dich frei gehalten.",
      "Der Wind hat mir einen Zettel vor die Füße geweht. Darauf stand dein Name.",
      "Ich habe auf dem Weg zum Dorf zwei Spuren entdeckt. Gehen wir ihnen zusammen nach?"];
    $("letterText").textContent=greetings[(new Date().getDate()+SPECIES.indexOf(sp))%greetings.length]+" "+
      (pet.today===day()?"Danke, dass wir uns heute Zeit genommen haben. Ich denke noch daran.":sp.wish);
    $("letterAction").textContent=({pet:"Streicheln",feed:sp.food+" geben",play:"Seifenblasen starten"})[sp.favorite];
    $("letterAction").hidden=pet.today===day();
    document.querySelectorAll(".theme-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.theme === state.theme);
    });
  }

  function renderNotes() {
    const ul = $("notesList");
    $("firstNote").hidden=state.notes.length>0;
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
      del.setAttribute("aria-label","Notiz löschen");
      cb.setAttribute("aria-label",n.text);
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

  async function copy(text) {
    const field=$("copyFallback");
    try {
      await navigator.clipboard.writeText(text);
      field.classList.add("hidden"); $("copyStatus").textContent="Kopiert.";
    } catch {
      field.value=text; field.classList.remove("hidden"); field.focus(); field.select();
      $("copyStatus").textContent="Text ist markiert. Bitte manuell kopieren.";
    }
  }
  $("copyNotes").onclick=()=>copy(state.notes.map(n=>(n.done?"✓ ":"• ")+n.text).join("\n"));
  $("addSuggestion").onclick=()=>{
    $("noteInput").value="Mit Kylie die Sterne zählen";
    $("noteForm").requestSubmit();
  };
  document.querySelectorAll(".cmd").forEach(cmd=>{
    const button=document.createElement("button");
    button.className="btn"; button.textContent="Befehl kopieren";
    button.onclick=()=>copy(cmd.textContent);
    cmd.after(button);
  });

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
    const i=SPECIES.indexOf(companion());
    pet=state.pets[state.species] ||= {hunger:65+i,happiness:78+i,bubblesPopped:0};
    bubblesActive=false; bubbles=[]; hearts=[]; scene="outside";
    $("chatLog").replaceChildren(); $("dailyLetter").open=false;
    stage.react("walk");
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
  let side=1;
  function care(action) {
    stage.react(action,side);
    side=-side;
    if(companion().favorite===action)pet.today=day();
    saveState();renderStats();
  }
  $("letterAction").onclick=()=>{
    if(companion().favorite==="play" && bubblesActive) bubblesActive=false;
    $(({pet:"petBtn",feed:"feedBtn",play:"bubblesBtn"})[companion().favorite]).click();
    $("dailyLetter").open=false;
    canvas.scrollIntoView({block:"nearest"});
  };
  setInterval(renderStats,60000);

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
    pet.happiness = Math.min(100, pet.happiness + 6);
    care("pet");
    spawnHearts(canvas.clientWidth / 2, canvas.clientHeight * 0.43, 5);
    const sp = SPECIES.find((s) => s.id === state.species) || SPECIES[0];
    say(`${sp.sound} Danke fürs Streicheln! 💖`);
    beep(660, 0.11);
  };
  $("feedBtn").onclick = () => {
    pet.hunger = Math.min(100, pet.hunger + 15);
    pet.happiness = Math.min(100, pet.happiness + 4);
    care("feed");
    say("Mein Lieblingsessen! Danke für "+companion().food+".");
    beep(420, 0.12, "triangle");
  };
  $("bubblesBtn").onclick = () => {
    bubblesActive = !bubblesActive;
    if (!bubblesActive) bubbles = [];
    else care("play");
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
      reply = "Schnee und Partikel sind aus.";
    } else if (/leicht.*schnee|wenig.*schnee|light snow/.test(low)) {
      state.theme="winter";
      state.particles = true;
      state.density = 25;
      saveState();
      renderStats();
      reply = "Leichter Schnee aktiviert (25%).";
    } else if (/viel.*schnee|sturm|heavy snow|schnee.*an/.test(low)) {
      state.theme="winter";
      state.particles = true;
      state.density = 80;
      saveState();
      renderStats();
      reply = "Winter-Schneefall aktiviert (80%)! ❄";
    } else if (/\b(geschichte|märchen|erzählung|story)\b/u.test(low)) {
      reply="Ein Stern fiel in meine Tasse. Ich trank den Tee und ließ das Licht für dich im Fenster.";
      stage.react("play");
    } else if (/\b(brief|post|tagesbrief)\b/.test(low)) {
      $("dailyLetter").open=true;
      reply="Dein Tagesbrief ist unter dem Chat geöffnet. Die Dorfpost findest du auf Windows.";
    } else if (/\b(dorf|hause|heim|zuhause|raus|draußen)\b/.test(low)) {
      scene=low.includes("dorf")?"village":/raus|draußen/.test(low)?"outside":"home";
      stage.react("walk",scene==="home"?-1:1);
      reply=scene==="home"?"Der Teppich ist warm. Ich rücke ein Stück für dich.":scene==="village"?"Schon Licht in der Bäckerei! Riechst du den Zimt?":"Endlich wieder frische Luft!";
    } else if (/\b(schlafen|schlaf|nacht)\b/.test(low)) {
      stage.react("nap"); reply="Gute Nacht. Bleib noch eine Weile bei mir.";
    } else if (/\b(hallo|hi|hey)\b/.test(low)) {
      const sp = SPECIES.find((s) => s.id === state.species) || SPECIES[0];
      reply = `${sp.sound} Schön, dass du da bist!`;
    } else {
      const sp = SPECIES.find((s) => s.id === state.species) || SPECIES[0];
      reply = `${sp.sound} Gehen wir ins Dorf? Oder soll ich dir eine Geschichte erzählen?`;
    }
    addChat(false, title()+" · "+reply);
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
      x: ((ev.clientX - r.left) / r.width) * canvas.clientWidth,
      y: ((ev.clientY - r.top) / r.height) * canvas.clientHeight,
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
      pet.bubblesPopped += popped;
      pet.happiness=Math.min(100,pet.happiness+popped);
      saveState();
      renderStats();
      beep(780, 0.06);
      return;
    }
    if (stage.hit(p.x,p.y)) {
      side=p.x<canvas.clientWidth/2?-1:1;
      $("petBtn").click();
    }
  });

  let lastT=performance.now();
  function frame(now) {
    requestAnimationFrame(frame);
    const preview=$("preview");
    const full=canvas.clientWidth>0;
    if(!full&&!preview.clientWidth)return;
    if(now-lastT<30)return;
    const dt=Math.min(.08,(now-lastT)/1000);
    lastT=now;
    const wind=pointer&&prevPointer?Math.max(-120,Math.min(120,(pointer.x-prevPointer.x)/dt)):0;
    prevPointer=pointer;
    stage.draw(full?canvas:preview,full?companion():null,now,resolveTheme(state.theme),
      full?scene:"outside",state,particles,dt,wind);
    if(!full)return;
    // Bubbles minigame
    if (bubblesActive) {
      if (bubbles.length < 9 && Math.random() < dt * 2.4) {
        bubbles.push({
          x: 40 + Math.random() * (canvas.clientWidth - 80),
          y: canvas.clientHeight - 16,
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
  // Android already serves the versioned assets bundled inside the APK.
  if ("serviceWorker" in navigator && !window.DesktopCatAndroid) {
    let controlled = Boolean(navigator.serviceWorker.controller);
    navigator.serviceWorker.register("sw.js").then((reg) => {
      function offer(worker) {
        if (!worker || !navigator.serviceWorker.controller) return;
        waitingWorker = worker;
        $("updateBanner").classList.remove("hidden");
      }
      function watch() {
        const nw = reg.installing;
        if (!nw) return;
        nw.addEventListener("statechange", () => {
          if (nw.state === "installed") offer(nw);
        });
      }
      offer(reg.waiting);
      watch();
      reg.addEventListener("updatefound", watch);
      setInterval(() => reg.update().catch(() => {}), 30 * 60 * 1000);
    }).catch(() => {});

    navigator.serviceWorker.addEventListener("controllerchange", () => {
      // Initial installation claims the current page; preserve unsaved input.
      if (controlled) location.reload();
      controlled = true;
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
