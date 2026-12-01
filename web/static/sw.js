/* pwaPipe service worker.
 *
 * Two caches:
 *   shell   — the SPA build, so the app opens with no network at all
 *   media   — thumbnails, capped LRU (they are the bulk of repeated traffic)
 *
 * Extraction traffic (/api) is never cached: it is per-video and would go stale
 * in seconds.
 *
 * All paths are derived from the worker's own URL so the same file works at "/"
 * (dev, custom domain) and at "/pwaPipe/" (GitHub Pages project site).
 */
const BASE = new URL("./", self.location).pathname;
const SHELL = "pwapipe-shell-v2";
const MEDIA = "pwapipe-media-v2";
const MEDIA_MAX = 300;

const SHELL_ASSETS = [BASE, `${BASE}200.html`, `${BASE}manifest.webmanifest`];

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches
      .open(SHELL)
      .then((c) => c.addAll(SHELL_ASSETS).catch(() => undefined))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(keys.filter((k) => k !== SHELL && k !== MEDIA).map((k) => caches.delete(k))),
      )
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);

  // Never intercept extraction.
  if (url.pathname.startsWith(`${BASE}api/`)) return;

  // Thumbnails: cache-first with an LRU-ish trim.
  if (/ytimg\.com|ggpht\.com|googleusercontent\.com/.test(url.hostname)) {
    event.respondWith(
      caches.open(MEDIA).then(async (cache) => {
        const hit = await cache.match(req);
        if (hit) return hit;
        try {
          const res = await fetch(req);
          if (res.ok) {
            await cache.put(req, res.clone());
            const keys = await cache.keys();
            if (keys.length > MEDIA_MAX) {
              await Promise.all(keys.slice(0, keys.length - MEDIA_MAX).map((k) => cache.delete(k)));
            }
          }
          return res;
        } catch {
          return new Response("", { status: 504 });
        }
      }),
    );
    return;
  }

  // Navigations: network-first, falling back to the cached SPA shell.
  if (req.mode === "navigate") {
    event.respondWith(
      fetch(req)
        .then((res) => {
          const copy = res.clone();
          caches.open(SHELL).then((c) => c.put(req, copy)).catch(() => undefined);
          return res;
        })
        .catch(
          async () =>
            (await caches.match(req)) ??
            (await caches.match(`${BASE}200.html`)) ??
            (await caches.match(BASE)),
        ),
    );
    return;
  }

  // Static build assets: stale-while-revalidate.
  if (url.origin === self.location.origin) {
    event.respondWith(
      caches.open(SHELL).then(async (cache) => {
        const hit = await cache.match(req);
        const refetch = fetch(req)
          .then((res) => {
            if (res.ok) cache.put(req, res.clone());
            return res;
          })
          .catch(() => hit);
        return hit ?? refetch;
      }),
    );
  }
});
