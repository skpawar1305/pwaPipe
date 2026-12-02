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

builds the wasm core, builds the SPA, and serves everything from **one Bun
process** on <http://127.0.0.1:3006>.

| Script | Does |
|---|---|
| `bun run build` | wasm core + SPA into `web/build` |
| `bun run serve` | the server (SPA + `/api`) on `PORT` (default 3006) |
| `bun run dev:web` | Vite on :5173 with HMR, proxying `/api` to the server |
| `cargo run -p pwapipe-cli -- info <url>` | extraction without a browser |

`./dev.sh --serve` skips the build and serves the existing `web/build`.

## Why there is a server at all

NewPipe is a native Android app, so it has no browser security model to satisfy:
it opens a socket to YouTube and downloads whatever it likes. A browser cannot.

| Endpoint | Browser | Why |
|---|---|---|
| `youtubei/v1/*` | ❌ | no `Access-Control-Allow-Origin` (preflight answers 403) |
| `/s/player/*.js` | ❌ | same |
| `googlevideo.com` bytes via `fetch` | ❌ | no ACAO header (a `Range` request returns `206` but no CORS header) |
| `googlevideo.com` bytes in a `<video src>` | ✅ | media elements are exempt from CORS |

So `server/server.ts` exposes a deliberately narrow passthrough under `/api`:

- `POST /api/yt/{path}` → `https://www.youtube.com/{path}`, restricted to
  `/youtubei/v1/`; it rebuilds the forbidden `User-Agent` from an `X-PW-UA`
  header, because `fetch()` cannot set that one
- `GET /api/js?url=` → the player JS (youtube.com only)
- `GET /api/media?url=` → googlevideo passthrough with full `Range` support
- `GET /api/suggest?q=` → search suggestions
- `GET /api/healthz` → liveness

Allowlists on both ends, plus a 300-requests/minute/IP cap, keep it from becoming
an open relay.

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

Live at **<https://pwapipe.danomesh.com>**.

One Bun process serves both halves from one origin — the SPA at `/` and the
extraction passthrough at `/api/*` — so CORS never applies:

```
Cloudflare edge ──tunnel──▶ 127.0.0.1:3012 ──▶ bun server/server.ts
                                               ├── /        web/build (SPA)
                                               └── /api/*   → youtube.com
```

```bash
./deploy/deploy.sh          # build, rsync server + public, restart pwapipe.service
```

The systemd unit is `deploy/pwapipe.service` (`/opt/pwapipe`, port 3012). Deploy
target is `root@135.125.9.81:20020`, same box as the other danomesh.com apps.

### Cloudflare tunnel + DNS

Ingress lives in `/etc/cloudflared/config.yml` on the host — **edit it in place**,
then validate before restarting:

```yaml
  - hostname: pwapipe.danomesh.com
    service: http://127.0.0.1:3012      # 127.0.0.1, never "localhost"
```

```bash
cloudflared tunnel ingress validate && systemctl restart cloudflared
```

`pwapipe.danomesh.com` also needs one **proxied CNAME** in the `danomesh.com` zone:

```
pwapipe  CNAME  637970cc-9d78-4079-bb6a-afd0a0331ae2.cfargotunnel.com   (proxied)
```

`cloudflared tunnel route dns` is *not* the right tool here: its `cert.pem` is
scoped to a different zone, so it writes `pwapipe.danomesh.com.<other-zone>`
instead.

### Why the media never touches the server

Playback uses two media elements — YouTube serves high quality as separate
video-only and audio-only DASH tracks, and media elements are exempt from CORS.
So video and audio stream straight from `googlevideo` to the viewer's browser and
this process only carries JSON (~2 MB per search). Bandwidth on the host is
therefore negligible; that is why a 1 GB VPS is enough.

## Architecture

```
core/     Rust → wasm32        InnerTube client (ANDROID_VR for player,
                               WEB for search/browse/next), serde models,
                               visitorData + player cache
cli/      native harness       proves extraction without a browser
server/   Bun                  serves the SPA and proxies /api/* to YouTube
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
is **GPL-3.0-or-later** — see `LICENSE`. It is its own open-source project,
deployed at <https://pwapipe.danomesh.com>; it is not part of any other product's
repo.

Not affiliated with or endorsed by TeamNewPipe or Google.
