<script lang="ts">
  /** fragment_channel.xml + fragment_channel_tab.xml */
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import StreamItem from "#lib/components/StreamItem.svelte";
  import Icon from "#lib/components/Icon.svelte";
  import { yt } from "#lib/rpc";
  import { isSubscribed, notify, openVideo, settings, toggleSubscribe } from "#lib/state.svelte";
  import { thumb } from "#lib/format";
  import { ui } from "#lib/ui.svelte";
  import { link } from "#lib/links";
  import type { ChannelInfo, StreamCard, Tab } from "#lib/types";

  let channelUrl = $derived(page.url.searchParams.get("url") ?? "");
  let info = $state<ChannelInfo | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let activeTab = $state(0);
  let showFullAbout = $state(false);

  $effect(() => {
    ui.showBack = true;
    ui.showMenu = false;
    ui.showSearch = true;
    ui.tabs = [];
    ui.title = info?.name ?? "Channel";
  });

  $effect(() => {
    if (channelUrl) void load(channelUrl);
  });

  async function load(url: string, params?: string | null) {
    loading = true;
    error = null;
    try {
      const res = await yt.channel(settings.proxyBase, url, params);
      info = res;
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  async function loadTab(tab: Tab, i: number) {
    activeTab = i;
    if (!info || !tab.params) return;
    await load(info.url, tab.params);
  }

  function open(card: StreamCard) {
    if (card.kind === "stream") {
      const list = (info?.items ?? []).filter((i) => i.kind === "stream");
      void openVideo(card, list).then(() => goto(link(`/watch?v=${card.id}`)));
    } else if (card.kind === "playlist") {
      goto(link(`/playlist?url=${encodeURIComponent(card.url)}`));
    } else {
      goto(link(`/channel?url=${encodeURIComponent(card.url)}`));
    }
  }

  const subCard = $derived<StreamCard | null>(
    info
      ? {
          url: info.url,
          id: info.id,
          title: info.name,
          uploader: info.name,
          uploaderUrl: info.url,
          uploaderAvatar: info.avatar,
          thumbnail: info.avatar ?? "",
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
</script>

{#if error}
  <div class="error-panel">
    <h3>Could not load this channel</h3>
    <div>{error}</div>
  </div>
{:else if !info}
  <div class="spinner"></div>
{:else}
  <header class="head">
    {#if info.banner}
      <img class="banner" src={thumb(info.banner, 720)} alt="" />
    {/if}
    <div class="head__main">
      {#if info.avatar}
        <img class="avatar" src={thumb(info.avatar, 160)} alt="" />
      {/if}
      <div class="head__text">
        <h1>{info.name}</h1>
        <div class="subs">{info.subscribersText}</div>
      </div>
    </div>

    {#if subCard}
      <button
        class="subscribe"
        class:on={isSubscribed(subCard.url)}
        onclick={async () => {
          const added = await toggleSubscribe(subCard);
          notify(added ? "Subscribed" : "Unsubscribed");
        }}
      >
        {isSubscribed(subCard.url) ? "Subscribed" : "Subscribe"}
      </button>
    {/if}

    {#if info.description}
      <div class="about" class:expanded={showFullAbout}>
        <p>{info.description}</p>
        <button class="more" onclick={() => (showFullAbout = !showFullAbout)}>
          {showFullAbout ? "Show less" : "Show more"}
        </button>
      </div>
    {/if}
  </header>

  {#if info.tabs.length > 0}
    <nav class="tabbar">
      {#each info.tabs as tab, i (tab.title)}
        <button class:on={i === activeTab} onclick={() => loadTab(tab, i)}>{tab.title}</button>
      {/each}
    </nav>
  {/if}

  {#if loading}
    <div class="spinner"></div>
  {:else if info.items.length === 0}
    <div class="note">This channel has no videos yet.</div>
  {:else}
    <div class="list">
      {#each info.items as item, i (item.url + i)}
        <StreamItem {item} href={item.kind === "stream" ? link(`/watch?v=${item.id}`) : "#"} onactivate={() => open(item)} />
      {/each}
    </div>
    {#if info.nextPage}
      <button
        class="loadmore"
        onclick={async () => {
          if (!info) return;
          const res = await yt.channel(settings.proxyBase, info.url, info.tabParams, info.nextPage);
          info.items = [...info.items, ...res.items];
          info.nextPage = res.nextPage;
        }}
      >
        <Icon name="ic_expand_more" /> More
      </button>
    {/if}
  {/if}
{/if}

<style>
  .head {
    padding: 0 0 12px;
    background: var(--surface);
  }
  .banner {
    width: 100%;
    height: 96px;
    object-fit: cover;
    display: block;
  }
  .head__main {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px var(--gutter) 4px;
  }
  .avatar {
    width: 64px;
    height: 64px;
    border-radius: 50%;
    object-fit: cover;
    background: var(--surface-2);
  }
  .head__text h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 400;
  }
  .subs {
    font-size: 12px;
    color: var(--on-surface-2);
  }
  .subscribe {
    margin: 8px var(--gutter) 0;
    padding: 8px 20px;
    border-radius: 18px;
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
  .about {
    padding: 8px var(--gutter) 0;
    font-size: 13px;
    color: var(--on-surface-2);
  }
  .about p {
    margin: 0;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .about.expanded p {
    -webkit-line-clamp: unset;
  }
  .more {
    margin-top: 4px;
    font-size: 12px;
    font-weight: 500;
    color: var(--brand);
  }
  .tabbar {
    display: flex;
    overflow-x: auto;
    background: var(--surface);
    border-bottom: 1px solid var(--divider);
    scrollbar-width: none;
  }
  .tabbar::-webkit-scrollbar {
    display: none;
  }
  .tabbar button {
    flex: 0 0 auto;
    padding: 12px 16px;
    font-size: 13px;
    color: var(--on-surface-2);
    border-bottom: 2px solid transparent;
  }
  .tabbar button.on {
    color: var(--brand);
    border-bottom-color: var(--brand);
  }
  .loadmore {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    width: 100%;
    padding: 16px;
    color: var(--brand);
    font-size: 13px;
    font-weight: 500;
  }
  .note {
    padding: 32px var(--gutter);
    color: var(--on-surface-3);
    text-align: center;
  }
</style>
