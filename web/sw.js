const CACHE_VERSION = "8.5.0";
const CACHE_NAME = `desktopcat-pwa-${CACHE_VERSION}`;
const APP_SHELL = [
  "./",
  "./index.html",
  "./styles.css",
  "./app.js",
  "./stage.js",
  "./kylie/portrait.png",
  "./kylie/pose_idle_0.png",
  "./kylie/pose_walk_right_40.png",
  "./kylie/pose_walk_left_40.png",
  "./kylie/pose_dance_60.png",
  "./kylie/pose_sleep_170.png",
  "./kylie/pose_groom_90.png",
  "./manifest.webmanifest",
  "./version.json",
  "./icons/icon-192.png",
  "./icons/icon-512.png",
];

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) => cache.addAll(APP_SHELL))
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(
        keys
          .filter((key) => key.startsWith("desktopcat-pwa-") && key !== CACHE_NAME)
          .map((key) => caches.delete(key))
      )
    ).then(() => self.clients.claim())
  );
});

self.addEventListener("message", (event) => {
  if (event.data && event.data.type === "SKIP_WAITING") {
    self.skipWaiting();
  }
});

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  // Both manifest shortcuts use the cached page. The address, including
  // ?tab=..., stays intact so app.js can open the selected tab offline.
  if (req.mode === "navigate" && [self.registration.scope, new URL("index.html", self.registration.scope).href]
      .includes(url.origin + url.pathname)) {
    event.respondWith(caches.open(CACHE_NAME).then(async cache =>
      (await cache.match(req, {ignoreSearch: true})) || fetch(req)
    ));
    return;
  }

  // Always prefer network for version.json so updates are discovered immediately.
  if (url.pathname.endsWith("/version.json")) {
    event.respondWith(
      fetch(req, { cache: "no-store" })
        .then((res) => {
          const clone = res.clone();
          caches.open(CACHE_NAME).then((cache) => cache.put(req, clone));
          return res;
        })
        .catch(() => caches.match(req, {cacheName: CACHE_NAME, ignoreSearch: true}))
    );
    return;
  }

  event.respondWith(
    caches.match(req, {cacheName: CACHE_NAME}).then((cached) => {
      if (cached) return cached;
      return fetch(req).then((res) => {
        if (res && res.status === 200) {
          const clone = res.clone();
          caches.open(CACHE_NAME).then((cache) => cache.put(req, clone));
        }
        return res;
      });
    })
  );
});
