<script lang="ts">
  /** fragment_playlist.xml + playlist_header.xml */
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import StreamItem from "#lib/components/StreamItem.svelte";
  import Icon from "#lib/components/Icon.svelte";
  import { yt } from "#lib/rpc";
  import { enqueue, notify, openVideo, player, settings } from "#lib/state.svelte";
  import { thumb } from "#lib/format";
  import { ui } from "#lib/ui.svelte";
  import { link } from "#lib/links";
  import type { PlaylistInfo, StreamCard } from "#lib/types";

  let playlistUrl = $derived(page.url.searchParams.get("url") ?? "");
  let info = $state<PlaylistInfo | null>(null);
  let error = $state<string | null>(null);
  let loading = $state(false);

  $effect(() => {
    ui.showBack = true;
    ui.showMenu = false;
    ui.showSearch = true;
    ui.tabs = [];
    ui.title = "Playlist";
  });

  $effect(() => {
    if (playlistUrl) void load(playlistUrl);
  });

  async function load(url: string) {
    loading = true;
    error = null;
    try {
      info = await yt.playlist(settings.proxyBase, url);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  function open(card: StreamCard) {
    const list = info?.items ?? [];
    void openVideo(card, list).then(() => goto(link(`/watch?v=${card.id}`)));
  }

  function playAll() {
    if (!info?.items.length) return;
    player.queue = info.items;
    void openVideo(info.items[0], info.items).then(() => goto(link(`/watch?v=${info!.items[0].id}`)));
  }
</script>

{#if error}
  <div class="error-panel">
    <h3>Could not load this playlist</h3>
    <div>{error}</div>
  </div>
{:else if !info}
  <div class="spinner"></div>
{:else}
  <header class="head">
    <div class="head__row">
      {#if info.thumbnail}
        <img class="cover" src={thumb(info.thumbnail, 320)} alt="" />
      {/if}
      <div class="head__text">
        <h1>{info.name}</h1>
        <div class="meta">{info.streamCount} videos</div>
      </div>
    </div>
    {#if info.uploader}
      <a class="uploader" href={info.uploaderUrl ? link(`/channel?url=${encodeURIComponent(info.uploaderUrl)}`) : "#"}>
        {info.uploader}
      </a>
    {/if}
    <div class="controls">
      <button class="primary" onclick={playAll}>
        <Icon name="ic_play_arrow" size={18} /> Play all
      </button>
      <button
        class="secondary"
        onclick={() => {
          enqueue(info!.items);
          notify(`Enqueued ${info!.items.length} videos`);
        }}
      >
        <Icon name="ic_playlist_add" size={18} /> Enqueue
      </button>
    </div>
  </header>

  {#if info.items.length === 0}
    <div class="note">This playlist is empty.</div>
  {:else}
    <div class="list">
      {#each info.items as item, i (item.url + i)}
        <StreamItem {item} href={link(`/watch?v=${item.id}`)} onactivate={() => open(item)} />
      {/each}
    </div>
    {#if info.nextPage}
      <button
        class="loadmore"
        onclick={async () => {
          if (!info) return;
          const res = await yt.playlist(settings.proxyBase, info.url, info.nextPage);
          info.items = [...info.items, ...res.items];
          info.nextPage = res.nextPage;
        }}
      >
        More
      </button>
    {/if}
  {/if}
{/if}

<style>
  .head {
    padding: 12px var(--gutter);
    background: var(--surface);
  }
  .head__row {
    display: flex;
    gap: 12px;
  }
  .cover {
    width: 128px;
    height: 72px;
    object-fit: cover;
    border-radius: 2px;
    flex: 0 0 auto;
  }
  .head__text h1 {
    margin: 0 0 4px;
    font-size: 17px;
    font-weight: 400;
    line-height: 22px;
  }
  .meta {
    font-size: 12px;
    color: var(--on-surface-2);
  }
  .uploader {
    display: inline-block;
    margin-top: 8px;
    font-size: 13px;
    color: var(--on-surface-2);
  }
  .controls {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }
  .primary,
  .secondary {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 16px;
    border-radius: 18px;
    font-size: 13px;
    font-weight: 500;
  }
  .primary {
    background: var(--brand);
    color: #fff;
  }
  .secondary {
    border: 1px solid var(--divider);
    color: var(--on-surface-2);
  }
  .loadmore {
    width: 100%;
    padding: 16px;
    color: var(--brand);
    font-size: 13px;
    font-weight: 500;
  }
  .note {
    padding: 32px;
    text-align: center;
    color: var(--on-surface-3);
  }
</style>
