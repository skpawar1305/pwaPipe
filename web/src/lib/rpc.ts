/** Typed request/response channel to the extraction worker. */

import type { RpcResult } from "./types";

let worker: Worker | null = null;
let seq = 1;
const pending = new Map<number, (r: RpcResult<unknown>) => void>();

function ensureWorker(): Worker {
  if (worker) return worker;
  worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  worker.onmessage = (ev: MessageEvent<{ id: number } & RpcResult<unknown>>) => {
    const { id, ...rest } = ev.data;
    const resolve = pending.get(id);
    if (resolve) {
      pending.delete(id);
      resolve(rest);
    }
  };
  worker.onerror = (ev) => {
    for (const [, resolve] of pending) {
      resolve({ ok: false, error: ev.message || "worker crashed" });
    }
    pending.clear();
  };
  return worker;
}

function call<T>(op: string, base: string, args: Record<string, unknown>): Promise<T> {
  const id = seq++;
  const w = ensureWorker();
  return new Promise<T>((resolve, reject) => {
    pending.set(id, (r) => {
      if (r.ok) {
        resolve(r.data as T);
      } else {
        reject(humanize(r.error ?? "unknown error"));
      }
    });
    w.postMessage({ id, op, base, args });
  });
}

/**
 * Static hosts answer POST with 405 (GitHub Pages) or 404 — which is what a
 * deployment without a proxy looks like. Say so plainly instead of leaking the
 * transport error.
 */
function humanize(message: string): Error {
  if (/HTTP 40[459]/.test(message) && message.includes("/api/")) {
    return new Error(
      "This deployment has no extraction proxy, so it cannot reach YouTube. " +
        "GitHub Pages is static hosting and cannot run one — set the repository " +
        "variable PROXY_URL to a reachable pwaPipe proxy, or run `./dev.sh` locally.",
    );
  }
  return new Error(message);
}

export const yt = {
  search: (base: string, q: string, next?: string | null) =>
    call<import("./types").Page>("search", base, { q, next: next ?? null }),
  video: (base: string, url: string) =>
    call<import("./types").StreamInfo>("video", base, { url }),
  channel: (base: string, url: string, tabParams?: string | null, next?: string | null) =>
    call<import("./types").ChannelInfo>("channel", base, {
      url,
      tabParams: tabParams ?? null,
      next: next ?? null,
    }),
  playlist: (base: string, url: string, next?: string | null) =>
    call<import("./types").PlaylistInfo>("playlist", base, { url, next: next ?? null }),
  suggest: (base: string, q: string) => call<string[]>("suggest", base, { q }),
};

/** Exposed for the settings screen's "connection test". */
export async function pingProxy(base: string): Promise<boolean> {
  try {
    const res = await fetch(`${base}/healthz`);
    return res.ok;
  } catch {
    return false;
  }
}
