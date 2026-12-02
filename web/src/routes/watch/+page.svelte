<script lang="ts">
  /**
   * fragment_video_detail.xml — the watch page.
   *
   * Layout follows NewPipe: title row with the collapse chevron, uploader row
   * with subscribers on the left and views + likes on the right, the four-action
   * row (Add To / Background / Popup / Download), a divider, then the
   * description and the related list.
   */
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import Icon from "#lib/components/Icon.svelte";
  import StreamItem from "#lib/components/StreamItem.svelte";
  import { thumb } from "#lib/format";
  import {
    isBookmarked,
    isSubscribed,
    notify,
    openVideo,
    player,
    playQueueIndex,
    settings,
    toggleBookmark,
    toggleSubscribe,
  } from "#lib/state.svelte";
  import { ui } from "#lib/ui.svelte";
  import { link } from "#lib/links";
  import type { StreamCard } from "#lib/types";

  let requestedFor = "";
  let showFullDescription = $state(false);
  let tab = $state<"related" | "description" | "comments">("related");

  const videoId = $derived(page.url.searchParams.get("v") ?? "");

  $effect(() => {
    ui.title = "";
    ui.tabs = [];
    ui.showMenu = false;
    ui.showSearch = false;
    ui.showBack = false;
  });

  $effect(() => {
    const id = videoId;
    if (!id) return;
    if (player.info?.id === id) return;
    if (requestedFor === id) return;
    requestedFor = id;
    const card: StreamCard = player.queue.find((c) => c.id === id) ?? {
      url: `https://www.youtube.com/watch?v=${id}`,
      id,
      title: "",
      uploader: "",
      uploaderUrl: null,
      uploaderAvatar: null,
      thumbnail: `https://i.ytimg.com/vi/${id}/hqdefault.jpg`,
      duration: 0,
      durationText: "",
      views: null,
      viewsText: "",
      uploadedText: "",
      kind: "stream",
      isLive: false,
      subscribersText: "",
      videoCount: null,
      itemCount: -1,
    };
    void openVideo(card);
  });

  const info = $derived(player.info);

  const channelCard = $derived<StreamCard | null>(
    info
      ? {
          url: info.uploaderUrl ?? "",
          id: info.uploaderUrl?.split("/").pop() ?? "",
          title: info.uploader,
          uploader: info.uploader,
          uploaderUrl: info.uploaderUrl,
          uploaderAvatar: info.uploaderAvatar,
          thumbnail: info.uploaderAvatar ?? "",
          duration: 0,
          durationText: "",
          views: null,
          viewsText: "",
          uploadedText: "",
          kind: "channel",
          isLive: false,
          subscribersText: info.subscribersText,
          videoCount: null,
          itemCount: -1,
        }
      : null,
  );

  function open(card: StreamCard) {
    if (card.kind === "channel") goto(link(`/channel?url=${encodeURIComponent(card.url)}`));
    else if (card.kind === "playlist") goto(link(`/playlist?url=${encodeURIComponent(card.url)}`));
    else {
      const list = info?.related ?? [];
      void openVideo(card, list).then(() => goto(link(`/watch?v=${card.id}`)));
    }
  }
</script>

{#if player.error}
  <div class="error-panel">
    <h3>Cannot play this video</h3>
    <div>{player.error}</div>
    <div class="hint">The extraction proxy is unreachable — check that the pwaPipe server is running, or that PROXY_URL points at one.</div>
  </div>
{:else if !player.expanded}
  <div class="collapsed-bar">
    <button class="iconbtn" aria-label="Back" onclick={() => history.back()}>
      <Icon name="ic_arrow_back" />
    </button>
    <span>{info?.title ?? ""}</span>
  </div>
{/if}

{#if info}
  <div class="detail">
    <div class="title-row">
      <h1>{info.title}</h1>
      <button
        class="iconbtn"
        aria-label={showFullDescription ? "Collapse" : "Expand"}
        onclick={() => (showFullDescription = !showFullDescription)}
      >
        <Icon name={showFullDescription ? "ic_expand_less" : "ic_expand_more"} />
      </button>
    </div>

    <div class="meta-row">
      {#if channelCard}
        <a class="channel" href={channelCard.url ? link(`/channel?url=${encodeURIComponent(channelCard.url)}`) : "#"}>
          <img src={thumb(channelCard.thumbnail, 96)} alt="" />
          <div class="channel__text">
            <div class="channel__name">{info.uploader}</div>
            <div class="channel__subs">{info.subscribersText}</div>
          </div>
        </a>
      {/if}
      <div class="counts">
        <div class="views">{info.viewsText}</div>
        <div class="likes">
          <Icon name="ic_thumb_up" size={18} />
          <span>{info.likesText}</span>
        </div>
      </div>
    </div>

    {#if channelCard}
      <div class="subrow">
        <button
          class="subscribe"
          class:on={isSubscribed(channelCard.url)}
          onclick={async () => {
            const added = await toggleSubscribe(channelCard);
            notify(added ? "Subscribed" : "Unsubscribed");
          }}
        >
          {isSubscribed(channelCard.url) ? "Subscribed" : "Subscribe"}
        </button>
        <button
          class="pill"
          class:on={isBookmarked(info.url)}
          onclick={async () => {
            const added = await toggleBookmark({
              ...channelCard,
              kind: "stream",
              url: info.url,
              id: info.id,
              title: info.title,
              uploader: info.uploader,
              thumbnail: info.thumbnail,
              duration: info.duration,
            } as StreamCard);
            notify(added ? "Added to bookmarks" : "Removed from bookmarks");
          }}
        >
          <Icon name="ic_bookmark" size={18} /> Bookmark
        </button>
      </div>
    {/if}

    <div class="actions">
      <button class="action" onclick={() => notify("Added to the queue")}>
        <Icon name="ic_playlist_add" />
        <span>Add To</span>
      </button>
      <button
        class="action"
        onclick={() =>
          player.mode === "background" ? player.host?.enterVideo() : player.host?.enterBackground()
        }
      >
        <Icon name="ic_headset" />
        <span>Background</span>
      </button>
      <button class="action" onclick={() => player.host?.enterPip()}>
        <Icon name="ic_picture_in_picture" />
        <span>Popup</span>
      </button>
      <button
        class="action"
        onclick={() =>
          notify("Downloads are not implemented yet — use the quality menu to play offline-cached video")
        }
      >
        <Icon name="ic_file_download" />
        <span>Download</span>
      </button>
    </div>

    <div class="divider"></div>

    <div class="tabs">
      <button class:on={tab === "related"} onclick={() => (tab = "related")}>
        <Icon name="ic_playlist_play" /> Related
      </button>
      <button class:on={tab === "description"} onclick={() => (tab = "description")}>
        <Icon name="ic_description" /> Description
      </button>
      <button class:on={tab === "comments"} onclick={() => (tab = "comments")}>
        <Icon name="ic_comment" /> Comments
      </button>
    </div>

    {#if tab === "description"}
      <div class="description" class:expanded={showFullDescription}>
        <div class="description__meta">
          {#if info.uploadDate}{info.uploadDate}{/if}
          {#if info.viewsText} · {info.viewsText}{/if}
        </div>
        <pre>{info.description || "No description."}</pre>
      </div>
    {:else if tab === "comments"}
      <div class="note">Comments are not implemented yet.</div>
    {:else}
      {#if info.related.length === 0}
        <div class="note">No related videos.</div>
      {:else}
        <div class="list">
          {#each info.related as item (item.url)}
            <StreamItem {item} href={link(`/watch?v=${item.id}`)} onactivate={() => open(item)} />
          {/each}
        </div>
      {/if}
    {/if}
  </div>
{:else if player.loading}
  <div class="spinner"></div>
{/if}

<style>
  .collapsed-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    height: var(--appbar-h);
    padding: 0 4px;
    background: var(--surface);
    border-bottom: 1px solid var(--divider);
    font-size: 15px;
    overflow: hidden;
  }
  .collapsed-bar span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .detail {
    background: var(--surface);
  }
  .title-row {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 12px var(--gutter) 4px;
  }
  .title-row h1 {
    flex: 1;
    margin: 0;
    font-size: 18px;
    font-weight: 400;
    line-height: 24px;
  }
  .meta-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 4px var(--gutter) 8px;
  }
  .channel {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .channel img {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    object-fit: cover;
    background: var(--surface-2);
  }
  .channel__text {
    min-width: 0;
  }
  .channel__name {
    font-size: 14px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .channel__subs {
    font-size: 12px;
    color: var(--on-surface-2);
  }
  .counts {
    text-align: right;
    font-size: 12px;
    color: var(--on-surface-2);
    flex: 0 0 auto;
  }
  .likes {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    margin-top: 2px;
  }
  .subrow {
    display: flex;
    gap: 8px;
    padding: 0 var(--gutter) 8px;
  }
  .subscribe {
    padding: 6px 16px;
    border-radius: 16px;
    background: var(--brand);
    color: #fff;
    font-size: 13px;
    font-weight: 500;
  }
  .subscribe.on {
    background: transparent;
    color: var(--on-surface-2);
    border: 1px solid var(--divider);
  }
  .pill {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 14px;
    border-radius: 16px;
    border: 1px solid var(--divider);
    font-size: 13px;
    color: var(--on-surface-2);
  }
  .pill.on {
    color: var(--brand);
    border-color: var(--brand);
  }
  .actions {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    padding: 8px 0;
  }
  .action {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--on-surface-2);
    padding: 4px 0;
  }
  .tabs {
    display: flex;
    gap: 4px;
    padding: 4px 8px;
  }
  .tabs button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 40px;
    font-size: 13px;
    color: var(--on-surface-2);
    border-bottom: 2px solid transparent;
  }
  .tabs button.on {
    color: var(--brand);
    border-bottom-color: var(--brand);
  }
  .description {
    padding: 8px var(--gutter) 16px;
    font-size: 13px;
    color: var(--on-surface-2);
  }
  .description__meta {
    margin-bottom: 8px;
    font-size: 12px;
  }
  .description pre {
    margin: 0;
    font-family: inherit;
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 4.5em;
    overflow: hidden;
  }
  .description.expanded pre {
    max-height: none;
  }
  .note {
    padding: 24px var(--gutter);
    color: var(--on-surface-3);
    font-size: 13px;
  }
  .hint {
    margin-top: 8px;
    font-size: 12px;
    color: var(--on-surface-3);
  }
</style>
