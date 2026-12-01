<script lang="ts">
  /**
   * NewPipe's StreamInfoItemView, in its "list" and "card" layouts.
   *
   * The details that make it read as NewPipe rather than generic YouTube:
   * a 16:9 thumbnail with the duration in a dark chip bottom-right, a 2dp red
   * watch-progress bar along the bottom edge, and the uploader on its own line
   * above the "views • age" line.
   */
  import Icon from "./Icon.svelte";
  import { durationText, shortNumber, thumb } from "#lib/format";
  import { settings } from "#lib/state.svelte";
  import type { StreamCard } from "#lib/types";

  let {
    item,
    progress = 0,
    href,
    onactivate,
  }: {
    item: StreamCard;
    progress?: number;
    href?: string;
    onactivate?: () => void;
  } = $props();

  const isChannel = $derived(item.kind === "channel");
  const isPlaylist = $derived(item.kind === "playlist");
  const dur = $derived(item.durationText || durationText(item.duration));
  const card = $derived(settings.listMode === "card");
</script>

<a
  class="item"
  class:card
  class:channel={isChannel}
  {href}
  onclick={(e) => {
    if (onactivate) {
      e.preventDefault();
      onactivate();
    }
  }}
>
  <div class="item__thumbwrap" class:round={isChannel}>
    <img
      class="item__thumb"
      src={thumb(isChannel ? (item.uploaderAvatar ?? item.thumbnail) : item.thumbnail)}
      alt=""
      loading="lazy"
      decoding="async"
    />
    {#if isPlaylist}
      <div class="item__overlay">
        <Icon name="ic_playlist_play" size={32} />
      </div>
      {#if item.itemCount >= 0}
        <span class="item__count">{item.itemCount}</span>
      {/if}
    {:else if dur && !isChannel}
      <span class="item__duration" class:live={item.isLive}>{dur}</span>
    {/if}
    {#if progress > 0}
      <div class="item__progress"><span style="width:{Math.min(100, progress * 100)}%"></span></div>
    {/if}
  </div>

  <div class="item__body">
    <div class="item__title">{item.title}</div>

    {#if isChannel}
      <div class="item__meta">{item.subscribersText}</div>
    {:else if isPlaylist}
      <div class="item__meta item__meta--uploader">{item.uploader}</div>
      <div class="item__meta">
        {item.itemCount >= 0 ? `${item.itemCount} videos` : item.viewsText}
      </div>
    {:else}
      <div class="item__meta item__meta--uploader">{item.uploader}</div>
      <div class="item__meta">
        {#if item.viewsText}
          {item.viewsText}
        {:else if item.views}
          {shortNumber(item.views)} views
        {/if}
        {#if item.uploadedText} • {item.uploadedText}{/if}
      </div>
    {/if}
  </div>
</a>

<style>
  .item.card {
    flex-direction: column;
    gap: 8px;
    padding: 8px 0 12px;
  }
  .item.card .item__thumbwrap {
    width: 100%;
    height: auto;
    aspect-ratio: 16 / 9;
  }
  .item.card .item__body {
    padding: 0 var(--gutter);
  }
  .item__thumbwrap.round {
    width: 48px;
    height: 48px;
    border-radius: 50%;
  }
  .item.channel {
    align-items: center;
  }
</style>
