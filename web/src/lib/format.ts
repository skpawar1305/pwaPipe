/** Formatting helpers shared by every screen. */

export function durationText(secs: number): string {
  if (!secs || secs <= 0) return "";
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = Math.floor(secs % 60);
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}

/** `138693276` → `138M` (the short form NewPipe uses in list rows). */
export function shortNumber(n: number | null | undefined): string {
  if (n == null) return "";
  if (n >= 1e9) return `${+(n / 1e9).toFixed(1)}B`;
  if (n >= 1e6) return `${+(n / 1e6).toFixed(1)}M`;
  if (n >= 1e3) return `${+(n / 1e3).toFixed(1)}K`;
  return String(n);
}

export const watchHref = (id: string) => `/watch?v=${encodeURIComponent(id)}`;
export const channelHref = (url: string | null) =>
  url ? `/channel?url=${encodeURIComponent(url)}` : "#";
export const playlistHref = (url: string | null) =>
  url ? `/playlist?url=${encodeURIComponent(url)}` : "#";

/** YouTube's placeholder thumbnails are 120x90; the API gives better sizes. */
export function thumb(url: string, w = 320): string {
  if (!url) return "/icons/thumb-placeholder.svg";
  // i.ytimg.com/vi/ID/default.jpg -> hqdefault/mqdefault always exist.
  return url.replace(/\/(default|mqdefault|hqdefault|sddefault)\.jpg/, "/hqdefault.jpg");
}

export interface Storyboard {
  url: string;
  cols: number;
  rows: number;
  count: number;
  width: number;
  height: number;
  interval: number;
}

/**
 * YouTube's storyboard spec: `url#sigh#w#h#count#cols#rows#interval#name#...`
 * with `$L` = level and `$N` = sheet name. Only level 0 is used; the higher
 * levels are just higher-resolution copies of the same grid.
 */
export function parseStoryboard(spec: string | null | undefined): Storyboard | null {
  if (!spec) return null;
  const parts = spec.split("#");
  if (parts.length < 9) return null;
  const [template] = parts;
  const nums = parts.slice(2, 8).map(Number);
  if (nums.some((n) => !Number.isFinite(n))) return null;
  const [width, height, count, cols, rows, interval] = nums;
  if (!cols || !rows || !count) return null;
  const url = template.replace("$L", "0").replace("$N", "M0");
  return { url, cols, rows, count, width, height, interval };
}

/** Which frame of the sprite sheet corresponds to `t` seconds. */
export function storyboardFrame(sb: Storyboard, t: number) {
  const idx = Math.min(sb.count - 1, Math.max(0, Math.floor(t / (sb.interval || 1))));
  return {
    x: (idx % sb.cols) * sb.width,
    y: Math.floor(idx / sb.cols) * sb.height,
  };
}

export function timeAgoToText(text: string): string {
  return text || "";
}

/**
 * "2 hours ago" → 7200. Used to order a merged subscription feed, where YouTube
 * only gives human-readable relative dates.
 */
export function ageSeconds(text: string): number {
  const m = text.toLowerCase().match(/(\d+)\s*(second|minute|hour|day|week|month|year)/);
  if (!m) return Number.MAX_SAFE_INTEGER;
  const n = Number(m[1]);
  const unit = m[2];
  const mult: Record<string, number> = {
    second: 1,
    minute: 60,
    hour: 3600,
    day: 86400,
    week: 604800,
    month: 2629800,
    year: 31557600,
  };
  return n * (mult[unit] ?? 1);
}
