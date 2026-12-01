# pwaPipe

A **NewPipe-style YouTube client that runs in the browser as a PWA**, with the
extraction engine written in **Rust and compiled to WebAssembly**.

The UI is a faithful rebuild of NewPipe v0.29.3: same app bar with an icon-only
tab strip, same list rows (16:9 thumbnail, duration chip, 2dp red watch-progress
bar), same watch page (title + chevron, uploader row, views/likes, the
Add To / Background / Popup / Download action row), same three-tab
Related/Description/Comments strip, same settings tree.

---

## Quick start

```bash
./dev.sh
```

then open <http://localhost:5173>. That builds the proxy, builds the wasm core,
installs web deps and starts both servers.

Manual equivalent:

```bash
cargo build -p pwapipe-proxy
PWAPIPE_PROXY_PORT=8081 ./target/debug/pwapipe-proxy &

wasm-pack build core --target web --out-dir ../web/src/lib/wasm --out-name pwaPipe
cd web && bun install && bun run dev
```

Production build: `cd web && bun run build` → `web/build/` (static, SPA).
Serve it with any static host **plus** the proxy mounted at `/api`.

## Why there is a proxy

NewPipe is a native Android app, so it has no browser security model to satisfy:
it opens a socket to YouTube and downloads whatever it likes. A browser cannot.

| Endpoint | Browser | Why |
|---|---|---|
| `youtubei/v1/*` | ❌ | No `Access-Control-Allow-Origin` (preflight returns 403) |
| `/s/player/*.js` | ❌ | Same |
| `googlevideo.com` media bytes via `fetch` | ❌ | No ACAO header (verified: a `Range` request returns `206` but no CORS header) |
| `googlevideo.com` media in a `<video src>` | ✅ | Media elements are exempt from CORS |

So `proxy/` is a ~180-line axum service, bound to `127.0.0.1`, that:

- `POST /yt/{path}` → `https://www.youtube.com/{path}` (reconstructs the
  forbidden `User-Agent` from an `X-PW-UA` header, since `fetch()` cannot set it)
- `GET /js?url=` → the player JS (host allow-listed)
- `GET /media?url=` → googlevideo passthrough with full `Range` support
- `GET /suggest?q=` → search suggestions

In development Vite proxies `/api` to it, which makes the app **same-origin**, so
CORS never applies at all.

## How playback works (the interesting part)

YouTube serves quality above 360p only as **separate video-only and audio-only
DASH tracks**. Feeding both into one `<video>` needs MSE, and MSE needs
`fetch()` — which is CORS-blocked for googlevideo. So instead:

- the **video-only** track plays in `<video>`,
- the **audio-only** track plays in `<audio>`,
- a 700 ms loop keeps them within 250 ms of each other.

That yields hardware-decoded 1080p with **zero proxy bandwidth**, and it maps
exactly onto NewPipe's playback modes:

| NewPipe | pwaPipe |
|---|---|
| normal playback | both elements playing |
| **Background** | `<video>` paused, `<audio>` keeps going (survives screen-off via the media notification) |
| **Popup** | native Picture-in-Picture on the `<video>` element |

If the adaptive track is refused, playback falls back to the muxed 360p stream
(itag 18), which needs no proxy at all.

## Hosting

The app shell is fully static, so it deploys to **GitHub Pages** — see
`.github/workflows/pages.yml`:

<https://skpawar1305.github.io/pwaPipe/>

Two things make it work from a subpath (`/pwaPipe/` instead of the domain root):

- `BASE_PATH=/pwaPipe` at build time, which rewrites asset URLs,
- the manifest uses relative URLs (`"start_url": "./"`) and `sw.js` derives its
  scope from its own location, so nothing is hard-coded to `/`,
- `web/build/200.html` is copied to `404.html` for SPA deep links, and
  `.nojekyll` stops Jekyll from eating the `_app/` directory.

### The catch: Pages cannot run the proxy

GitHub Pages is static hosting. The app extracts by calling `youtubei`, which
sends no CORS headers, so it needs the proxy somewhere always-on. Without one the
app installs and opens, but every search fails with *"This deployment has no
extraction proxy"* (Pages answers `POST /api/...` with `405`).

Point the repository Actions **variable** `PROXY_URL` at a reachable proxy
(absolute URL, e.g. `https://pipe.example.com`); it is baked in at build time.

| Proxy host | Trade-off |
|---|---|
| Cloudflare Worker | free tier, no server, but a shared outbound IP gets bot-gated faster as users grow |
| your own VPS | full control, you pay for it |
| home server + tunnel | free, but shares your home IP and uptime |

Because media bytes go **directly** from googlevideo to the viewer (media elements
are CORS-exempt), the proxy only carries JSON — a 2 MB search response, nothing
more. That makes a small worker or home box genuinely viable.

## Architecture

```
core/     Rust → wasm32        InnerTube client (ANDROID_VR for player,
                               WEB for search/browse/next), sig/n-sig detection,
                               serde models, visitorData + player cache
cli/      native harness       proves extraction without a browser
proxy/    axum, 127.0.0.1      CORS/media bridge (dev only)
web/      SvelteKit 3 + Svelte 5 runes
          src/lib/worker.ts    runs the wasm off the main thread
          src/lib/wasm/        generated by wasm-pack (git-ignored)
          src/routes/          one route per NewPipe screen
tools/gen_icons.py             converts NewPipe's `ic_*.xml` into SVG paths
```

Design notes worth knowing:

- **The extractor is transport-agnostic.** `trait Transport` has two impls:
  `ProxyTransport` (browser `fetch`, via `js_sys::global()` because `window()`
  is `None` inside a Worker) and a `reqwest` impl in the CLI. That keeps the
  core testable natively.
- **Two clients, deliberately.** `WEB` is PO-token gated for `player` in 2026
  ("The page needs to be reloaded"), while `ANDROID_VR` still returns ungated
  googlevideo URLs — but VR's `browse` returns empty tab bodies, so `WEB` does
  search/browse/next. Client rotation (`AndroidVr → Android → Ios →
  WebEmbedded`) is built into `video_info`.
- **The wasm bundle is 228 KB.** No JS engine is embedded: if a format ever
  comes back signature-protected, the plan is to solve it with the browser's own
  JS engine in the Worker (NewPipe needs Rhino only because Java has no JS).
- **Icons are NewPipe's own vector paths**, converted mechanically by
  `tools/gen_icons.py` — 118 of them.

## Known limitation: YouTube's bot check

YouTube gates some videos behind *"Sign in to confirm you're not a bot"*
(`playabilityStatus: LOGIN_REQUIRED`). This is applied per IP address and is the
standing risk for every third-party client (NewPipe, Piped, Invidious, yt-dlp
all hit it). Observed here: a heavily-requested IP resolves some videos fine and
refuses others.

What pwaPipe does about it:

- sends the `visitorData` token it receives on every request (`X-Goog-Visitor-Id`),
- caches player responses for 10 minutes so reloads don't spend requests,
- rotates clients and reports the failure as an actionable message instead of a
  generic error.

The real fix is a **PO token** (BotGuard attestation): run YouTube's BotGuard VM,
call `att/get`, and send `serviceIntegrityDimensions.poToken`. That is a
substantial piece of work and is not implemented.

## What is and isn't implemented

| Feature | Status |
|---|---|
| Search, pagination | ✅ |
| Watch page, related, description | ✅ |
| 360p–1080p+ playback, quality menu | ✅ |
| Background audio | ✅ |
| Popup / PiP | ✅ |
| Speed, seek, storyboard seek preview | ✅ |
| Channels (tabs, subscribe), playlists, enqueue | ✅ |
| Subscriptions / feed / history / bookmarks (IndexedDB) | ✅ |
| NewPipe `subscriptions.json` import & export | ✅ |
| Themes: auto / light / dark / black | ✅ |
| PWA install, offline shell, media-session notification | ✅ |
| Comments | ❌ (tab present, honest stub) |
| Downloads | ❌ (NewPipe's downloads need a native filesystem) |
| Trending kiosk | ❌ (`FEtrending` returns 400 on InnerTube now) |
| Captions | ❌ |
| Live HLS | ❌ |
| Multi-service (SoundCloud/PeerTube/Bandcamp) | ❌ (YouTube only) |

## Licence

The UI, icons and layout metrics are derived from
[NewPipe](https://github.com/TeamNewPipe/NewPipe) (**GPL-3.0**), so this project
is **GPL-3.0-or-later**. Not affiliated with or endorsed by TeamNewPipe or Google.
