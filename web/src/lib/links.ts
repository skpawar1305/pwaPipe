/**
 * Route links.
 *
 * SvelteKit requires root-relative URLs to be prefixed with `paths.base`, both
 * for `<a href>` and for `goto()` — otherwise the router treats the URL as
 * external and `goto` rejects with `navigation_route_missing`.
 *
 * pwaPipe is served from `/pwapipe` inside the dano hub, so every internal link
 * goes through `link()`. `resolve()` is SvelteKit's own helper for exactly this,
 * which keeps working if the base changes (or is empty, as it is in local dev).
 */
import { resolve } from "$app/paths";

export function link(path: string): string {
  // The runtime accepts any pathname+search string; the generic is typed for
  // literal route ids, hence the cast.
  return resolve(path as Parameters<typeof resolve>[0]);
}

/** The current path with the base stripped, e.g. `/watch` not `/pwapipe/watch`. */
export function appPath(pathname: string): string {
  const base = resolve("/") as string;
  const prefix = base.endsWith("/") ? base.slice(0, -1) : base;
  return pathname.startsWith(prefix) ? pathname.slice(prefix.length) || "/" : pathname;
}
