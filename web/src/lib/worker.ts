/**
 * Runs the wasm extractor off the main thread.
 *
 * Everything expensive — HTML-ish JSON walking, 2 MB response parses — happens
 * here so scrolling never stutters. The worker also owns the cipher solver
 * (see `solveCipher`) for the rare case where a format URL comes back
 * signature-protected: instead of embedding a JS engine, we use the browser's
 * own, which is by definition compatible with YouTube's player code.
 */
import init, {
  yt_channel,
  yt_playlist,
  yt_search,
  yt_video,
} from "./wasm/pwapipe.js";

const ready = init();

type Msg = {
  id: number;
  op: string;
  base: string;
  args: Record<string, unknown>;
};

const post = (msg: unknown) => (self as unknown as Worker).postMessage(msg);

self.onmessage = async (ev: MessageEvent<Msg>) => {
  const { id, op, base, args } = ev.data;
  try {
    await ready;
    let raw: string;
    switch (op) {
      case "search":
        raw = await yt_search(
          base,
          String(args.q ?? ""),
          (args.next as string | null) ?? undefined,
        );
        break;
      case "video":
        raw = await yt_video(base, String(args.url ?? ""));
        break;
      case "channel":
        raw = await yt_channel(
          base,
          String(args.url ?? ""),
          (args.tabParams as string | null) ?? undefined,
          (args.next as string | null) ?? undefined,
        );
        break;
      case "playlist":
        raw = await yt_playlist(
          base,
          String(args.url ?? ""),
          (args.next as string | null) ?? undefined,
        );
        break;
      case "suggest": {
        const res = await fetch(
          `${base}/suggest?q=${encodeURIComponent(String(args.q ?? ""))}`,
        );
        const list = await res.json();
        raw = JSON.stringify({ ok: true, data: list[1] ?? [] });
        break;
      }
      default:
        throw new Error(`unknown op ${op}`);
    }
    post({ id, ...JSON.parse(raw) });
  } catch (err) {
    post({ id, ok: false, error: String(err) });
  }
};
