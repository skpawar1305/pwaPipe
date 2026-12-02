/**
 * pwaPipe's one process.
 *
 * Serves the built SPA at `/` and the extraction passthrough at `/api/*` from the
 * same origin, so CORS never applies: the browser only ever talks to this server.
 * Media never comes through here — video and audio stream straight from
 * googlevideo to the viewer (media elements are exempt from CORS), so this
 * process only carries JSON.
 *
 * Routes:
 *   GET  /                     the SPA (with `search.html`-style route files and
 *                              an SPA fallback that answers 200)
 *   POST /api/yt/youtubei/v1/* -> https://www.youtube.com/youtubei/v1/*
 *   GET  /api/js?url=          -> the player JS        (youtube.com only)
 *   GET  /api/media?url=       -> googlevideo ranges   (*.googlevideo.com only)
 *   GET  /api/suggest?q=       -> search suggestions
 *   GET  /api/healthz          -> liveness
 *
 * Two allowlists keep this from being an open proxy: `/api/yt` only reaches
 * `/youtubei/v1/`, and `/api/js` + `/api/media` only reach hosts they name.
 *
 * Run:  bun run server/server.ts
 * Env:  PORT (3006) · HOST (127.0.0.1) · PUBLIC_DIR (./web/build)
 */
import { existsSync, statSync } from "node:fs";
import { join, resolve } from "node:path";

const PORT = Number(process.env.PORT ?? 3006);
const HOST = process.env.HOST ?? "127.0.0.1";
const PUBLIC_DIR = resolve(process.env.PUBLIC_DIR ?? join(import.meta.dir, "..", "web", "build"));

const YT_ORIGIN = "https://www.youtube.com";
const FALLBACK_UA =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

if (!existsSync(join(PUBLIC_DIR, "200.html"))) {
  console.error(
    `✗ ${PUBLIC_DIR} has no 200.html — run \`bun run build\` (or \`./dev.sh\`) first.`,
  );
  process.exit(1);
}

const json = (data: unknown, status = 200): Response =>
  new Response(JSON.stringify(data), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" },
  });

// ---------------------------------------------------------------------------
// Rate limiting
// ---------------------------------------------------------------------------

// Generous per-IP cap on the expensive endpoint. Without it one client can burn
// this host's outbound reputation (and trip YouTube's bot check) in minutes.
const RATE_WINDOW_MS = 60_000;
const RATE_MAX = 300;
const buckets = new Map<string, { n: number; reset: number }>();

function rateLimited(ip: string): boolean {
  const now = Date.now();
  const bucket = buckets.get(ip);
  if (!bucket || now > bucket.reset) {
    buckets.set(ip, { n: 1, reset: now + RATE_WINDOW_MS });
    if (buckets.size > 5000) {
      for (const [key, value] of buckets) if (now > value.reset) buckets.delete(key);
    }
    return false;
  }
  bucket.n += 1;
  return bucket.n > RATE_MAX;
}

// ---------------------------------------------------------------------------
// Extraction passthrough
// ---------------------------------------------------------------------------

const hostAllowed = (host: string, base: string) => host === base || host.endsWith(`.${base}`);

/**
 * Rebuild the headers the browser is not allowed to set. `User-Agent` is a
 * forbidden header name in `fetch()`, so the app sends the browser-side one as
 * `X-PW-UA` and we translate it here; `Origin` is required by some InnerTube
 * endpoints and is likewise unforgeable from a page.
 */
function upstreamHeaders(req: Request): Headers {
  const out = new Headers();
  for (const name of [
    "x-youtube-client-name",
    "x-youtube-client-version",
    "x-goog-api-format-version",
    "x-goog-visitor-id",
  ]) {
    const value = req.headers.get(name);
    if (value) out.set(name, value);
  }
  out.set("User-Agent", req.headers.get("x-pw-ua") ?? FALLBACK_UA);
  out.set("Origin", YT_ORIGIN);
  // Identity, not gzip: a compressed body forwarded verbatim fails to parse in
  // the worker.
  out.set("Accept-Encoding", "identity");
  return out;
}

async function api(req: Request, rest: string, url: URL): Promise<Response> {
  const method = req.method;

  if (rest === "/healthz") return json({ ok: true });
  if (method !== "GET" && method !== "HEAD" && method !== "POST") {
    return json({ error: "Method not allowed" }, 405);
  }

  if (rest.startsWith("/yt/")) {
    const path = rest.slice(3); // "/yt/youtubei/v1/search" -> "/youtubei/v1/search"
    if (!path.startsWith("/youtubei/v1/")) return json({ error: "Path not allowed" }, 403);

    const ip =
      req.headers.get("cf-connecting-ip") ??
      req.headers.get("x-forwarded-for") ??
      "local";
    if (rateLimited(ip)) return json({ error: "Too many requests, slow down" }, 429);

    const body = method === "POST" ? await req.text() : undefined;
    const upstream = await fetch(`${YT_ORIGIN}${path}${url.search}`, {
      method,
      headers: upstreamHeaders(req),
      body,
    });
    return new Response(upstream.body, {
      status: upstream.status,
      headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" },
    });
  }

  if (rest === "/js") {
    const target = url.searchParams.get("url");
    if (!target) return json({ error: "missing url" }, 400);
    let parsed: URL;
    try {
      parsed = new URL(target);
    } catch {
      return json({ error: "bad url" }, 400);
    }
    if (parsed.protocol !== "https:" || !hostAllowed(parsed.hostname, "youtube.com")) {
      return json({ error: "host not allowed" }, 403);
    }
    if (!parsed.pathname.startsWith("/s/player/")) {
      return json({ error: "path not allowed" }, 403);
    }
    const upstream = await fetch(parsed, { headers: { "User-Agent": FALLBACK_UA } });
    return new Response(upstream.body, {
      status: upstream.status,
      headers: {
        "Content-Type": "application/javascript; charset=utf-8",
        // Keyed by player version in the URL — safe to cache.
        "Cache-Control": "public, max-age=3600",
      },
    });
  }

  // Range requests must pass through untouched or seeking breaks.
  if (rest === "/media") {
    const target = url.searchParams.get("url");
    if (!target) return json({ error: "missing url" }, 400);
    let parsed: URL;
    try {
      parsed = new URL(target);
    } catch {
      return json({ error: "bad url" }, 400);
    }
    if (parsed.protocol !== "https:" || !hostAllowed(parsed.hostname, "googlevideo.com")) {
      return json({ error: "host not allowed" }, 403);
    }
    const headers = new Headers({ "User-Agent": FALLBACK_UA, Origin: YT_ORIGIN });
    const range = req.headers.get("range");
    if (range) headers.set("Range", range);

    const upstream = await fetch(parsed, { headers });
    const out = new Headers();
    for (const name of [
      "content-type",
      "content-length",
      "content-range",
      "accept-ranges",
      "last-modified",
      "etag",
    ]) {
      const value = upstream.headers.get(name);
      if (value) out.set(name, value);
    }
    return new Response(upstream.body, { status: upstream.status, headers: out });
  }

  if (rest === "/suggest") {
    const query = url.searchParams.get("q") ?? "";
    const upstream = await fetch(
      `https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&q=${encodeURIComponent(query)}`,
      { headers: { "User-Agent": FALLBACK_UA } },
    );
    return new Response(upstream.body, {
      status: upstream.status,
      headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "public, max-age=600" },
    });
  }

  return json({ error: "Not found" }, 404);
}

// ---------------------------------------------------------------------------
// The SPA
// ---------------------------------------------------------------------------

const MIME: Record<string, string> = {
  html: "text/html; charset=utf-8",
  js: "text/javascript; charset=utf-8",
  mjs: "text/javascript; charset=utf-8",
  css: "text/css; charset=utf-8",
  json: "application/json; charset=utf-8",
  webmanifest: "application/manifest+json",
  wasm: "application/wasm",
  svg: "image/svg+xml",
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  webp: "image/webp",
  ico: "image/x-icon",
  txt: "text/plain; charset=utf-8",
  map: "application/json",
};

function fileResponse(abs: string, pathname: string): Response {
  const ext = abs.slice(abs.lastIndexOf(".") + 1).toLowerCase();
  const immutable = pathname.startsWith("/_app/immutable/");
  return new Response(Bun.file(abs), {
    headers: {
      "Content-Type": MIME[ext] ?? "application/octet-stream",
      "Cache-Control": immutable ? "public, max-age=31536000, immutable" : "no-cache",
    },
  });
}

/**
 * Serve a static file.
 *
 * Three rules, learned from dano serving the same kind of build:
 *  - the static adapter writes `search.html` for the route `/search`, so the
 *    `.html` variant is tried before falling back;
 *  - a missing path that looks like a file (`.xml`, `.txt`, `.js`) must be a real
 *    404 — answering 200 text/html is a soft 404 and breaks crawlers;
 *  - everything else gets the SPA shell with status **200**.
 */
function site(req: Request, pathname: string): Response {
  const rel = pathname.replace(/^\/+/, "");
  if (rel.split("/").some((part) => part === ".." || part === ".") || rel.includes("\\")) {
    return new Response("Not found", { status: 404 });
  }

  const candidates: string[] = [];
  if (rel === "") {
    candidates.push("index.html");
  } else {
    candidates.push(rel);
    if (!rel.includes(".")) {
      candidates.push(`${rel}.html`);
      candidates.push(`${rel}/index.html`);
    }
  }

  for (const candidate of candidates) {
    const abs = join(PUBLIC_DIR, candidate);
    if (abs.startsWith(PUBLIC_DIR) && existsSync(abs) && statSync(abs).isFile()) {
      return fileResponse(abs, pathname);
    }
  }

  const last = rel.split("/").pop() ?? "";
  if (last.includes(".")) return new Response("Not found", { status: 404 });

  return fileResponse(join(PUBLIC_DIR, "200.html"), "/200.html");
}

// ---------------------------------------------------------------------------

const server = Bun.serve({
  hostname: HOST,
  port: PORT,
  // InnerTube bodies are a few hundred bytes; keep the ceiling small.
  maxRequestBodySize: 8 * 1024 * 1024,
  idleTimeout: 120,
  async fetch(req) {
    const url = new URL(req.url);
    const pathname = url.pathname;

    let res: Response;
    try {
      if (pathname === "/api" || pathname.startsWith("/api/")) {
        res = await api(req, pathname.slice(4) || "/", url);
      } else {
        res = site(req, pathname);
      }
    } catch (err) {
      console.error(`[pwaPipe] ${req.method} ${pathname} failed:`, err);
      res = json({ error: `upstream failure: ${String(err)}` }, 502);
    }

    if (req.method === "HEAD") {
      return new Response(null, { status: res.status, headers: res.headers });
    }
    return res;
  },
});

console.log(`pwaPipe on http://${server.hostname}:${server.port}  (static: ${PUBLIC_DIR})`);
