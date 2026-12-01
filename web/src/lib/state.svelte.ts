/**
 * Global stores (Svelte 5 runes).
 *
 * - `settings`  — preferences, persisted to localStorage
 * - `library`   — subscriptions / history / bookmarks, persisted to IndexedDB
 * - `player`    — playback session; the actual <video>/<audio> elements live in
 *                 `PlayerHost.svelte` and are driven through `player.host`
 */

import { browser } from "$app/environment";
import * as db from "./db";
import { yt } from "./rpc";
import type { StreamCard, StreamInfo } from "./types";

export type Theme = "light" | "dark" | "black" | "auto";
export type ListMode = "list" | "card" | "grid";

const SETTINGS_KEY = "pwapipe.settings.v1";

export const settings = $state({
  theme: "auto" as Theme,
  // Same-origin in development (`/api` is proxied by Vite). A public deployment
  // bakes in VITE_PROXY_URL, because a static host cannot run the proxy.
  proxyBase: import.meta.env.VITE_PROXY_URL || `${import.meta.env.BASE_URL}api`,
  listMode: "list" as ListMode,
  maxVideoHeight: 720,
  backgroundPlayback: true,
  defaultTab: 1,
});

export function loadSettings(): void {
  if (!browser) return;
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (raw) Object.assign(settings, JSON.parse(raw));
  } catch {
    /* corrupt settings are not worth crashing over */
  }
  applyTheme();
}

export function saveSettings(): void {
  if (!browser) return;
  localStorage.setItem(SETTINGS_KEY, JSON.stringify({ ...settings }));
  applyTheme();
}

export function applyTheme(): void {
  if (!browser) return;
  const wanted =
    settings.theme === "auto"
      ? window.matchMedia("(prefers-color-scheme: dark)").matches
        ? "dark"
        : "light"
      : settings.theme;
  document.documentElement.dataset.theme = wanted;
  const meta = document.querySelector('meta[name="theme-color"]');
  if (meta) {
    meta.setAttribute(
      "content",
      wanted === "dark" ? "#992722" : wanted === "black" ? "#000000" : "#E53935",
    );
  }
}

// ---------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------

export const library = $state({
  subs: [] as StreamCard[],
  history: [] as StreamCard[],
  bookmarks: [] as StreamCard[],
  loaded: false,
});

export async function loadLibrary(): Promise<void> {
  if (!browser) return;
  const [subs, history, bookmarks] = await Promise.all([
    db.getAll<StreamCard>("subs"),
    db.getAll<StreamCard>("history"),
    db.getAll<StreamCard>("bookmarks"),
  ]);
  library.subs = subs.sort((a, b) => a.title.localeCompare(b.title));
  library.history = history.sort((a, b) => (b as any).at - (a as any).at);
  library.bookmarks = bookmarks;
  library.loaded = true;
}

export function isSubscribed(url: string): boolean {
  return library.subs.some((s) => s.url === url);
}

export async function toggleSubscribe(card: StreamCard): Promise<boolean> {
  const i = library.subs.findIndex((s) => s.url === card.url);
  if (i >= 0) {
    library.subs.splice(i, 1);
    await db.del("subs", card.url);
    return false;
  }
  library.subs.push(card);
  library.subs.sort((a, b) => a.title.localeCompare(b.title));
  await db.put("subs", card);
  return true;
}

export function isBookmarked(url: string): boolean {
  return library.bookmarks.some((s) => s.url === url);
}

export async function toggleBookmark(card: StreamCard): Promise<boolean> {
  const i = library.bookmarks.findIndex((s) => s.url === card.url);
  if (i >= 0) {
    library.bookmarks.splice(i, 1);
    await db.del("bookmarks", card.url);
    return false;
  }
  library.bookmarks.push(card);
  await db.put("bookmarks", card);
  return true;
}

export async function addHistory(card: StreamCard): Promise<void> {
  const entry = { ...card, at: Date.now() };
  library.history = [entry, ...library.history.filter((h) => h.url !== card.url)].slice(0, 500);
  await db.put("history", entry);
}

export async function clearHistory(): Promise<void> {
  library.history = [];
  await db.clear("history");
}

/** NewPipe's `subscriptions.json` export format is `{subscriptions:[{url,name}]}`. */
export async function exportSubscriptions(): Promise<string> {
  return JSON.stringify(
    {
      app_version: "pwapipe 0.1.0",
      app_version_int: 1,
      subscriptions: library.subs.map((s) => ({ url: s.url, name: s.title })),
    },
    null,
    2,
  );
}

export async function importSubscriptions(json: string): Promise<number> {
  const parsed = JSON.parse(json) as { subscriptions?: { url: string; name?: string }[] };
  const incoming = parsed.subscriptions ?? [];
  let added = 0;
  for (const s of incoming) {
    if (!s.url) continue;
    if (library.subs.some((x) => x.url === s.url)) continue;
    const card: StreamCard = {
      url: s.url,
      id: extractId(s.url),
      title: s.name ?? s.url,
      uploader: s.name ?? "",
      uploaderUrl: null,
      uploaderAvatar: null,
      thumbnail: "",
      duration: 0,
      durationText: "",
      views: null,
      viewsText: "",
      uploadedText: "",
      kind: "channel",
      isLive: false,
      subscribersText: "",
      videoCount: null,
      itemCount: -1,
    };
    library.subs.push(card);
    await db.put("subs", card);
    added++;
  }
  library.subs.sort((a, b) => a.title.localeCompare(b.title));
  return added;
}

function extractId(url: string): string {
  const m = url.match(/[?&]v=([^&]+)/) || url.match(/\/channel\/([^/?]+)/);
  return m ? m[1] : url;
}

// ---------------------------------------------------------------------------
// Player
// ---------------------------------------------------------------------------

export interface PlayerHost {
  load(info: StreamInfo, startAt?: number): void;
  toggle(): void;
  seek(t: number): void;
  setRate(r: number): void;
  setVolume(v: number): void;
  setQuality(height: number): void;
  enterBackground(): void;
  enterVideo(): void;
  enterPip(): void;
  stop(): void;
  readonly currentTime: number;
  readonly duration: number;
}

export const player = $state({
  queue: [] as StreamCard[],
  index: -1,
  info: null as StreamInfo | null,
  loading: false,
  error: null as string | null,
  expanded: false,
  mode: "video" as "video" | "background",
  playing: false,
  position: 0,
  duration: 0,
  rate: 1,
  quality: 0,
  host: null as PlayerHost | null,
});

export function current(): StreamCard | null {
  return player.queue[player.index] ?? null;
}

export async function openVideo(
  card: StreamCard,
  queue?: StreamCard[],
  startAt = 0,
): Promise<void> {
  if (queue && queue.length) player.queue = queue;
  if (!player.queue.some((c) => c.url === card.url)) player.queue = [card];
  player.index = player.queue.findIndex((c) => c.url === card.url);
  player.expanded = true;
  player.loading = true;
  player.error = null;
  player.info = null;
  try {
    const info = await yt.video(settings.proxyBase, card.url);
    player.info = info;
    await addHistory({ ...card, thumbnail: info.thumbnail || card.thumbnail });
    player.host?.load(info, startAt);
  } catch (e) {
    player.error = String(e);
  } finally {
    player.loading = false;
  }
}

export async function playQueueIndex(i: number): Promise<void> {
  if (i < 0 || i >= player.queue.length) return;
  player.index = i;
  await openVideo(player.queue[i]);
}

export async function playNext(): Promise<void> {
  if (player.index + 1 < player.queue.length) {
    await playQueueIndex(player.index + 1);
  } else if (player.info?.related?.length) {
    player.queue = player.info.related;
    await playQueueIndex(0);
  }
}

export async function playPrev(): Promise<void> {
  if (player.index > 0) await playQueueIndex(player.index - 1);
}

export function enqueue(cards: StreamCard[]): void {
  const existing = new Set(player.queue.map((c) => c.url));
  player.queue = [...player.queue, ...cards.filter((c) => !existing.has(c.url))];
}

export function closePlayer(): void {
  player.host?.stop();
  player.expanded = false;
  player.info = null;
  player.queue = [];
  player.index = -1;
  player.playing = false;
}

// ---------------------------------------------------------------------------
// Snackbar
// ---------------------------------------------------------------------------

export const snackbar = $state({ message: "", action: "", seq: 0 });

let snackTimer: ReturnType<typeof setTimeout> | null = null;

export function notify(message: string, action = "", ms = 4000): void {
  snackbar.message = message;
  snackbar.action = action;
  snackbar.seq++;
  if (snackTimer) clearTimeout(snackTimer);
  snackTimer = setTimeout(() => {
    snackbar.message = "";
    snackbar.action = "";
  }, ms);
}
