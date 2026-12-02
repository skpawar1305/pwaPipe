<script lang="ts">
  /**
   * NewPipe's MainFragment: an icon-only tab strip in the app bar driving a
   * pager. Tabs here are the three that a YouTube-only client can actually fill
   * (NewPipe's own "Trending" kiosk is dead on InnerTube in 2026).
   */
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import StreamItem from "#lib/components/StreamItem.svelte";
  import EmptyState from "#lib/components/EmptyState.svelte";
  import Icon from "#lib/components/Icon.svelte";
  import { yt } from "#lib/rpc";
  import { openVideo, library, settings, toggleSubscribe } from "#lib/state.svelte";
  import { ui } from "#lib/ui.svelte";
  import { ageSeconds } from "#lib/format";
  import { link } from "#lib/links";
  import type { ChannelInfo, StreamCard } from "#lib/types";

  const tabs = [
    { id: "subs", icon: "ic_subscriptions", label: "Subscriptions" },
    { id: "feed", icon: "ic_rss_feed", label: "What's New" },
    { id: "bookmarks", icon: "ic_bookmark", label: "Bookmarks" },
  ];

  let active = $state(0);
  let feed = $state<StreamCard[]>([]);
  let feedLoading = $state(false);
  let feedError = $state<string | null>(null);
  let feedAt = $state<number | null>(null);

  $effect(() => {
    const wanted = Number(page.url.searchParams.get("tab") ?? "0");
    if (Number.isFinite(wanted) && wanted !== active) active = wanted;
  });

  $effect(() => {
    ui.tabs = tabs;
    ui.activeTab = active;
    ui.title = tabs[active]?.label ?? "";
    ui.showMenu = true;
    ui.showSearch = true;
    ui.showBack = false;
    ui.onTab = (_id, i) => {
      active = i;
      ui.activeTab = i;
      ui.title = tabs[i].label;
      history.replaceState(null, "", `?tab=${i}`);
    };
  });

  $effect(() => {
    if (active === 1 && library.loaded && !feedAt) void loadFeed();
  });

  async function loadFeed() {
    if (feedLoading) return;
    feedLoading = true;
    feedError = null;
    try {
      const subs = library.subs.slice(0, 8);
      const pages = await Promise.allSettled(
        subs.map((s) => yt.channel(settings.proxyBase, s.url)),
      );
      const merged: StreamCard[] = [];
      const seen = new Set<string>();
      for (const p of pages) {
        if (p.status !== "fulfilled") continue;
        const info = p.value as ChannelInfo;
        for (const item of info.items.slice(0, 8)) {
          if (item.kind !== "stream" || seen.has(item.url)) continue;
          seen.add(item.url);
          merged.push(item);
        }
      }
      merged.sort((a, b) => ageSeconds(a.uploadedText) - ageSeconds(b.uploadedText));
      feed = merged;
      feedAt = Date.now();
    } catch (e) {
      feedError = String(e);
    } finally {
      feedLoading = false;
    }
  }

  async function play(card: StreamCard, list: StreamCard[]) {
    await openVideo(card, list);
    goto(link(`/watch?v=${card.id}`));
  }

  function minutesAgo(at: number) {
    const m = Math.round((Date.now() - at) / 60000);
    return m < 1 ? "just now" : m === 1 ? "1 minute ago" : `${m} minutes ago`;
  }
</script>

{#if active === 0}
  {#if !library.loaded}
    <div class="spinner"></div>
  {:else if library.subs.length === 0}
    <EmptyState
      icon="ic_subscriptions"
      text="Your subscriptions will show up here once you add some. Search for a channel and tap Subscribe."
      action="Search"
      onaction={() => goto(link("/search"))}
    />
  {:else}
    <div class="list">
      {#each library.subs as sub (sub.url)}
        <StreamItem
          item={sub}
          href={link(`/channel?url=${encodeURIComponent(sub.url)}`)}
          onactivate={() => goto(link(`/channel?url=${encodeURIComponent(sub.url)}`))}
        />
      {/each}
    </div>
  {/if}
{:else if active === 1}
  {#if library.subs.length === 0}
    <EmptyState
      icon="ic_rss_feed"
      text="Subscribe to channels and their newest videos will appear here."
      action="Search"
      onaction={() => goto(link("/search"))}
    />
  {:else}
    <div class="feedbar">
      <span>{feedAt ? `Feed last updated: ${minutesAgo(feedAt)}` : "Not loaded yet"}</span>
      <button class="iconbtn" aria-label="Refresh" onclick={loadFeed}>
        <Icon name="ic_refresh" />
      </button>
    </div>
    {#if feedLoading}
      <div class="spinner"></div>
    {:else if feedError}
      <div class="error-panel">
        <h3>Could not load the feed</h3>
        <div>{feedError}</div>
      </div>
    {:else if feed.length === 0}
      <EmptyState icon="ic_rss_feed" text="No new videos from your subscriptions." />
    {:else}
      <div class="list">
        {#each feed as item (item.url)}
          <StreamItem {item} href={link(`/watch?v=${item.id}`)} onactivate={() => play(item, feed)} />
        {/each}
      </div>
    {/if}
  {/if}
{:else}
  {#if library.bookmarks.length === 0}
    <EmptyState icon="ic_bookmark" text="Videos you bookmark will show up here." />
  {:else}
    <div class="list">
      {#each library.bookmarks as item (item.url)}
        <StreamItem
          {item}
          href={link(`/watch?v=${item.id}`)}
          onactivate={() => play(item, library.bookmarks)}
        />
      {/each}
    </div>
  {/if}
{/if}

<style>
  .feedbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 8px 8px var(--gutter);
    font-size: 14px;
    color: var(--on-surface-2);
    background: var(--surface);
    border-bottom: 1px solid var(--divider);
  }
  .feedbar span {
    flex: 1;
  }
</style>
