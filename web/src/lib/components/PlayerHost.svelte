<script lang="ts">
  /**
   * NewPipe's player, rebuilt on two media elements.
   *
   * Why two: YouTube serves high quality as *separate* video-only and audio-only
   * DASH tracks. One <video> can't take both without MSE, and MSE would need
   * every byte proxied because googlevideo sends no CORS headers. Media
   * elements are exempt from CORS, so the video-only track plays in <video> and
   * the audio-only track in <audio>, kept locked together. That means 1080p
   * with zero proxy bandwidth — and it maps exactly onto NewPipe's modes:
   *
   *   video       both elements playing
   *   background  <video> paused, <audio> still playing   ("Background")
   *   popup       <video> in native PiP                    ("Popup")
   */
  import Icon from "./Icon.svelte";
  import { durationText, parseStoryboard, storyboardFrame, thumb } from "#lib/format";
  import { player, playNext, playPrev, settings } from "#lib/state.svelte";
  import * as db from "#lib/db";
  import type { StreamInfo, VideoFormat } from "#lib/types";

  let videoEl = $state<HTMLVideoElement | null>(null);
  let audioEl = $state<HTMLAudioElement | null>(null);
  let surface = $state<HTMLDivElement | null>(null);

  let info = $state<StreamInfo | null>(null);
  let videoFmt = $state<VideoFormat | null>(null);
  let audioFmt = $state<VideoFormat | null>(null);
  let progressive = $state<VideoFormat | null>(null);

  let controls = $state(true);
  let seekDrag = $state(false);
  let seekValue = $state(0);
  let showQuality = $state(false);
  let showSpeed = $state(false);
  let badge = $state<{ text: string; side: "left" | "right" } | null>(null);
  let volume = $state(1);

  let time = $state(0);
  let dur = $state(0);
  let buffered = $state(0);
  let syncing = false;
  let lastTap = 0;
  let tapTimer: ReturnType<typeof setTimeout> | null = null;

  const storyboard = $derived(parseStoryboard(info?.storyboardUrl));
  const expanded = $derived(player.expanded && (!!info || player.loading));
  const visible = $derived(!!info || player.loading);

  /** H.264/MP4 first: hardware decoded and universally supported. */
  function pickVideo(i: StreamInfo): VideoFormat | null {
    const cap = settings.maxVideoHeight || 10000;
    const usable = i.videoStreams.filter((v) => v.url && !v.needsDecipher);
    const withinCap = usable.filter((v) => v.height > 0 && v.height <= cap);
    const pool = withinCap.length ? withinCap : usable;
    const rank = (f: VideoFormat) =>
      f.mime.includes("mp4") && f.codec.startsWith("avc1") ? 0 : f.mime.includes("mp4") ? 1 : 2;
    return [...pool].sort(
      (a, b) => b.height - a.height || rank(a) - rank(b) || a.bitrate - b.bitrate,
    )[0] ?? null;
  }

  function pickAudio(i: StreamInfo): VideoFormat | null {
    const usable = i.audioStreams.filter((a) => a.url && !a.needsDecipher);
    const rank = (f: VideoFormat) => (f.mime.includes("mp4") ? 0 : 1);
    return [...usable].sort((a, b) => rank(a) - rank(b) || b.bitrate - a.bitrate)[0] ?? null;
  }

  function load(next: StreamInfo, startAt = 0) {
    info = next;
    progressive = next.formats.find((f) => f.url) ?? null;
    videoFmt = pickVideo(next);
    audioFmt = pickAudio(next);
    player.quality = videoFmt?.height ?? 0;
    player.mode = "video";
    player.expanded = true;

    const v = videoEl;
    const a = audioEl;
    if (!v) return;

    if (videoFmt) {
      v.src = videoFmt.url;
      if (a) a.src = audioFmt?.url ?? "";
    } else if (progressive) {
      v.src = progressive.url;
      if (a) a.removeAttribute("src");
    }
    if (!v.src) return;

    const begin = () => {
      if (startAt > 0) {
        v.currentTime = startAt;
        if (a) a.currentTime = startAt;
      }
      void v.play().catch(() => {});
      if (a?.src) void a.play().catch(() => {});
    };
    if (v.readyState >= 1) begin();
    else v.addEventListener("loadedmetadata", begin, { once: true });

    setMediaSession(next);
    void restorePosition(next.id);
  }

  async function restorePosition(id: string) {
    const pos = await db.getPosition(id);
    if (pos && pos > 30) seek(pos);
  }

  function setMediaSession(i: StreamInfo) {
    if (!("mediaSession" in navigator)) return;
    navigator.mediaSession.metadata = new MediaMetadata({
      title: i.title,
      artist: i.uploader,
      album: "pwaPipe",
      artwork: i.thumbnail
        ? [{ src: thumb(i.thumbnail, 512), sizes: "512x512", type: "image/jpeg" }]
        : [],
    });
    const ms = navigator.mediaSession;
    ms.setActionHandler("play", play);
    ms.setActionHandler("pause", pause);
    ms.setActionHandler("seekbackward", (d) => seekBy(-(d.seekOffset ?? 10)));
    ms.setActionHandler("seekforward", (d) => seekBy(d.seekOffset ?? 10));
    ms.setActionHandler("seekto", (d) => d.seekTime != null && seek(d.seekTime));
    ms.setActionHandler("nexttrack", () => void playNext());
    ms.setActionHandler("previoustrack", () => void playPrev());
  }

  function play() {
    if (player.mode === "background") void audioEl?.play();
    else {
      void videoEl?.play();
      if (audioEl?.src) void audioEl.play();
    }
  }

  function pause() {
    videoEl?.pause();
    audioEl?.pause();
  }

  function toggle() {
    const playing = (videoEl && !videoEl.paused) || (audioEl && !audioEl.paused);
    if (playing) pause();
    else play();
    controls = true;
  }

  function seek(t: number) {
    const target = Math.max(0, Math.min((dur || 1e9) - 0.15, t));
    if (videoEl) videoEl.currentTime = target;
    if (audioEl) audioEl.currentTime = target;
    time = target;
    seekValue = target;
  }

  function seekBy(delta: number) {
    seek((videoEl?.currentTime ?? 0) + delta);
  }

  function setRate(r: number) {
    player.rate = r;
    if (videoEl) videoEl.playbackRate = r;
    if (audioEl) audioEl.playbackRate = r;
  }

  function setVolume(v: number) {
    volume = Math.max(0, Math.min(1, v));
    if (videoEl) videoEl.volume = volume;
    if (audioEl) audioEl.volume = volume;
  }

  function setQuality(height: number) {
    if (!info || !videoEl) return;
    const cap = height || 10000;
    const rank = (f: VideoFormat) =>
      f.mime.includes("mp4") && f.codec.startsWith("avc1") ? 0 : f.mime.includes("mp4") ? 1 : 2;
    const best = [...info.videoStreams]
      .filter((v) => v.url && !v.needsDecipher && v.height > 0 && v.height <= cap)
      .sort((a, b) => b.height - a.height || rank(a) - rank(b))[0];
    showQuality = false;
    if (!best) return;
    const t = videoEl.currentTime;
    const wasPlaying = !videoEl.paused;
    videoFmt = best;
    videoEl.src = best.url;
    videoEl.currentTime = t;
    if (audioEl) audioEl.currentTime = t;
    if (wasPlaying) void videoEl.play().catch(() => {});
    player.quality = best.height;
    settings.maxVideoHeight = best.height;
  }

  function enterBackground() {
    player.mode = "background";
    videoEl?.pause();
    void audioEl?.play();
  }

  function enterVideo() {
    player.mode = "video";
    if (videoEl && audioEl) videoEl.currentTime = audioEl.currentTime;
    void videoEl?.play().catch(() => {});
  }

  async function enterPip() {
    try {
      if (document.pictureInPictureElement) await document.exitPictureInPicture();
      else await videoEl?.requestPictureInPicture();
    } catch {
      /* unsupported */
    }
  }

  let isFullscreen = $state(false);

  async function enterFullscreen() {
    try {
      if (document.fullscreenElement) await document.exitFullscreen();
      else if (surface) {
        await surface.requestFullscreen();
        const anyScreen = screen as any;
        await anyScreen.orientation?.lock?.("landscape")?.catch?.(() => {});
      }
    } catch {
      /* ignore */
    }
  }

  function stop() {
    videoEl?.pause();
    audioEl?.pause();
    videoEl?.removeAttribute("src");
    audioEl?.removeAttribute("src");
    info = null;
  }

  $effect(() => {
    player.host = {
      load,
      toggle,
      seek,
      setRate,
      setVolume,
      setQuality,
      enterBackground,
      enterVideo,
      enterPip,
      stop,
      get currentTime() {
        return videoEl?.currentTime ?? 0;
      },
      get duration() {
        return videoEl?.duration ?? 0;
      },
    };
    return () => {
      player.host = null;
    };
  });

  $effect(() => {
    if (!videoEl || !audioEl) return;
    setVolume(volume);
    const timer = setInterval(() => {
      const v = videoEl;
      const a = audioEl;
      if (!v || !a || !a.src || player.mode === "background") return;
      if (Math.abs(v.currentTime - a.currentTime) > 0.25) {
        syncing = true;
        a.currentTime = v.currentTime;
        setTimeout(() => (syncing = false), 150);
      }
      if (v.paused && !a.paused) a.pause();
      if (!v.paused && a.paused) void a.play().catch(() => {});
    }, 700);
    return () => clearInterval(timer);
  });

  $effect(() => {
    const handler = () => (isFullscreen = !!document.fullscreenElement);
    document.addEventListener("fullscreenchange", handler);
    return () => document.removeEventListener("fullscreenchange", handler);
  });

  let lastSaved = 0;
  function onTime() {
    const v = videoEl;
    if (!v) return;
    time = v.currentTime;
    dur = Number.isFinite(v.duration) ? v.duration : 0;
    player.position = time;
    player.duration = dur;
    player.playing = !v.paused;
    if (v.buffered.length) buffered = v.buffered.end(v.buffered.length - 1);
    if (info && Date.now() - lastSaved > 5000) {
      lastSaved = Date.now();
      void db.put("positions", { id: info.id, pos: v.currentTime });
    }
  }

  function onTap(e: PointerEvent) {
    if ((e.target as HTMLElement).closest("button, input, .menu")) return;
    const now = Date.now();
    if (now - lastTap < 280) {
      if (tapTimer) clearTimeout(tapTimer);
      lastTap = 0;
      const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
      const right = e.clientX - rect.left > rect.width / 2;
      seekBy(right ? 10 : -10);
      badge = { text: right ? "+10s" : "-10s", side: right ? "right" : "left" };
      setTimeout(() => (badge = null), 600);
      return;
    }
    lastTap = now;
    tapTimer = setTimeout(() => {
      controls = !controls;
      showQuality = false;
      showSpeed = false;
    }, 280);
  }

  function onSeekInput(e: Event) {
    seekValue = Number((e.target as HTMLInputElement).value);
    seekDrag = true;
  }

  function onSeekCommit() {
    seek(seekValue);
    seekDrag = false;
  }

  const preview = $derived(
    storyboard ? storyboardFrame(storyboard, seekDrag ? seekValue : time) : null,
  );

  const qualityOptions = $derived.by(() => {
    if (!info) return [] as { h: number; label: string }[];
    const seen = new Set<number>();
    const out: { h: number; label: string }[] = [];
    for (const v of info.videoStreams) {
      if (!v.url || v.height <= 0 || seen.has(v.height)) continue;
      seen.add(v.height);
      out.push({ h: v.height, label: v.qualityLabel || `${v.height}p` });
    }
    return out.sort((a, b) => b.h - a.h);
  });
</script>

<div
  class="player"
  class:expanded={expanded}
  class:hidden={!visible}
  bind:this={surface}
>
  <div class="video-wrap" onpointerdown={onTap} role="presentation">
    <video
      bind:this={videoEl}
      class="media"
      playsinline
      ontimeupdate={onTime}
      onloadedmetadata={onTime}
      onplay={() => (player.playing = true)}
      onpause={() => (player.playing = false)}
      onended={() => void playNext()}
      onerror={() => {
        if (progressive && videoEl?.src !== progressive.url) {
          videoEl!.src = progressive.url;
          void videoEl!.play().catch(() => {});
        }
      }}
    ></video>
    <audio bind:this={audioEl} class="audio" onended={() => void playNext()}></audio>

    {#if badge}
      <div class="seek-badge {badge.side}">{badge.text}</div>
    {/if}
    {#if player.loading}
      <div class="loading"><span class="spinner"></span></div>
    {/if}
    <button class="fill" aria-label="Toggle controls" onclick={toggle}></button>
  </div>

  {#if expanded && controls}
    <div class="controls">
      <div class="top">
        <button
          class="ctrl"
          aria-label="Back"
          onclick={() => {
            player.expanded = false;
          }}
        >
          <Icon name="ic_arrow_back" />
        </button>
        <div class="top__title">{info?.title ?? ""}</div>
        <button class="ctrl" aria-label="Popup" onclick={enterPip}>
          <Icon name="ic_picture_in_picture" />
        </button>
        <button class="ctrl" aria-label="Fullscreen" onclick={enterFullscreen}>
          <Icon name={isFullscreen ? "ic_fullscreen_exit" : "ic_fullscreen"} />
        </button>
      </div>

      <div class="center">
        <button class="ctrl big" aria-label="Previous" onclick={() => void playPrev()}>
          <Icon name="ic_previous" size={30} />
        </button>
        <button class="ctrl big" aria-label={player.playing ? "Pause" : "Play"} onclick={toggle}>
          <Icon name={player.playing ? "ic_pause" : "ic_play_arrow"} size={46} />
        </button>
        <button class="ctrl big" aria-label="Next" onclick={() => void playNext()}>
          <Icon name="ic_next" size={30} />
        </button>
      </div>

      <div class="bottom">
        <div class="seekrow">
          <span class="time">{durationText(seekDrag ? seekValue : time)}</span>
          <div class="seekwrap">
            {#if preview && storyboard}
              <div
                class="preview"
                style="background-image:url({storyboard.url});background-position:-{preview.x}px -{preview.y}px;width:{storyboard.width}px;height:{storyboard.height}px"
              ></div>
            {/if}
            <input
              class="seek"
              type="range"
              min="0"
              max={Math.max(1, dur)}
              step="0.1"
              value={seekDrag ? seekValue : time}
              style="--progress:{((seekDrag ? seekValue : time) / Math.max(1, dur)) * 100}%;--buffered:{(buffered / Math.max(1, dur)) * 100}%"
              oninput={onSeekInput}
              onchange={onSeekCommit}
              aria-label="Seek"
            />
          </div>
          <span class="time">{durationText(dur)}</span>
        </div>

        <div class="chips">
          <button class="chip" onclick={() => (showQuality = !showQuality)}>
            {player.quality ? `${player.quality}p` : "Auto"}
          </button>
          <button class="chip" onclick={() => (showSpeed = !showSpeed)}>{player.rate}x</button>
          <button class="chip" disabled>No Captions</button>
          <button
            class="chip"
            onclick={() => (player.mode === "background" ? enterVideo() : enterBackground())}
          >
            {player.mode === "background" ? "Video" : "Background"}
          </button>
          <button class="chip" onclick={() => void playNext()}>Next</button>
        </div>
      </div>
    </div>

    {#if showQuality}
      <div class="menu">
        <div class="menu__title">Quality</div>
        {#each qualityOptions as q (q.h)}
          <button class="menu__row" class:selected={player.quality === q.h} onclick={() => setQuality(q.h)}>
            <span>{q.label}</span>
            {#if player.quality === q.h}<Icon name="ic_check" size={18} />{/if}
          </button>
        {/each}
      </div>
    {/if}

    {#if showSpeed}
      <div class="menu">
        <div class="menu__title">Playback speed</div>
        {#each [0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2] as r (r)}
          <button
            class="menu__row"
            class:selected={player.rate === r}
            onclick={() => {
              setRate(r);
              showSpeed = false;
            }}
          >
            <span>{r}x</span>
            {#if player.rate === r}<Icon name="ic_check" size={18} />{/if}
          </button>
        {/each}
      </div>
    {/if}
  {/if}
</div>

{#if !expanded && info}
  <div class="mini">
    <img class="mini__thumb" src={thumb(info.thumbnail, 160)} alt="" />
    <button class="mini__text" aria-label="Expand" onclick={() => (player.expanded = true)}>
      <div class="mini__title">{info.title}</div>
      <div class="mini__sub">{info.uploader}</div>
    </button>
    <button class="iconbtn" aria-label={player.playing ? "Pause" : "Play"} onclick={toggle}>
      <Icon name={player.playing ? "ic_pause" : "ic_play_arrow"} />
    </button>
    <button class="iconbtn" aria-label="Close" onclick={stop}>
      <Icon name="ic_close" />
    </button>
  </div>
{/if}

<style>
  .player {
    position: relative;
    display: none;
    background: #000;
  }
  .player.expanded {
    display: block;
    width: 100%;
    aspect-ratio: 16 / 9;
    z-index: 35;
  }
  .player.hidden.expanded {
    display: block;
  }
  .video-wrap {
    position: absolute;
    inset: 0;
  }
  .media {
    width: 100%;
    height: 100%;
    object-fit: contain;
    background: #000;
    display: block;
  }
  .audio {
    display: none;
  }
  .fill {
    position: absolute;
    inset: 0;
    z-index: 1;
  }
  .loading {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    z-index: 2;
  }
  .seek-badge {
    position: absolute;
    top: 50%;
    transform: translateY(-50%);
    z-index: 5;
    padding: 14px 18px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.16);
    color: #fff;
    font-size: 13px;
    font-weight: 500;
  }
  .seek-badge.left {
    left: 12%;
  }
  .seek-badge.right {
    right: 12%;
  }

  .controls {
    position: absolute;
    inset: 0;
    z-index: 3;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    background: linear-gradient(rgba(0, 0, 0, 0.55), rgba(0, 0, 0, 0.1) 35%, rgba(0, 0, 0, 0.65));
    color: #fff;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px;
  }
  .top__title {
    flex: 1;
    min-width: 0;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .center {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 28px;
  }
  .ctrl {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    color: #fff;
  }
  .ctrl.big {
    width: 56px;
    height: 56px;
  }
  .bottom {
    padding: 0 10px 6px;
  }
  .seekrow {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .time {
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    min-width: 40px;
    text-align: center;
  }
  .seekwrap {
    position: relative;
    flex: 1;
  }
  .preview {
    position: absolute;
    bottom: 24px;
    left: 50%;
    transform: translateX(-50%);
    border: 1px solid rgba(255, 255, 255, 0.4);
    pointer-events: none;
    background-repeat: no-repeat;
    background-color: #000;
    z-index: 6;
  }
  .seek {
    width: 100%;
    height: 18px;
    -webkit-appearance: none;
    appearance: none;
    background: transparent;
    margin: 0;
  }
  .seek::-webkit-slider-runnable-track {
    height: 3px;
    border-radius: 2px;
    background: linear-gradient(
      to right,
      var(--brand) var(--progress),
      rgba(255, 255, 255, 0.55) var(--progress),
      rgba(255, 255, 255, 0.55) var(--buffered),
      rgba(255, 255, 255, 0.25) var(--buffered)
    );
  }
  .seek::-moz-range-track {
    height: 3px;
    background: rgba(255, 255, 255, 0.25);
  }
  .seek::-moz-range-progress {
    height: 3px;
    background: var(--brand);
  }
  .seek::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 12px;
    height: 12px;
    margin-top: -4.5px;
    border-radius: 50%;
    background: var(--brand);
  }
  .seek::-moz-range-thumb {
    width: 12px;
    height: 12px;
    border: 0;
    border-radius: 50%;
    background: var(--brand);
  }
  .chips {
    display: flex;
    gap: 8px;
    padding: 2px 2px 0;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .chips::-webkit-scrollbar {
    display: none;
  }
  .chip {
    flex: 0 0 auto;
    padding: 4px 10px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.16);
    color: #fff;
    font-size: 12px;
    font-weight: 500;
  }
  .chip:disabled {
    opacity: 0.6;
  }
  .menu {
    position: absolute;
    right: 8px;
    bottom: 62px;
    z-index: 8;
    min-width: 176px;
    max-height: 60%;
    overflow: auto;
    padding: 6px 0;
    border-radius: 6px;
    background: var(--surface);
    color: var(--on-surface);
    box-shadow: var(--elevation-8);
  }
  .menu__title {
    padding: 8px 16px;
    font-size: 12px;
    color: var(--on-surface-2);
    text-transform: uppercase;
    letter-spacing: 0.4px;
  }
  .menu__row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 10px 16px;
    font-size: 14px;
    text-align: left;
  }
  .menu__row.selected {
    color: var(--brand);
  }
</style>
