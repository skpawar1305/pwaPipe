<script lang="ts">
  /** fragment_search.xml — flat result list with infinite scroll. */
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import StreamItem from "#lib/components/StreamItem.svelte";
  import EmptyState from "#lib/components/EmptyState.svelte";
  import { yt } from "#lib/rpc";
  import { openVideo, settings } from "#lib/state.svelte";
  import { ui } from "#lib/ui.svelte";
  import { link } from "#lib/links";
  import type { StreamCard } from "#lib/types";

  let query = $state(page.url.searchParams.get("q") ?? "");
  let items = $state<StreamCard[]>([]);
  let next = $state<string | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let sentinel = $state<HTMLDivElement | null>(null);
  let done = $state(false);

  // Plain (non-reactive) guard: an effect that calls an async loader must not
  // depend on the loader's own flags, or it re-triggers itself forever.
  let loadedFor = "";

  $effect(() => {
    ui.showBack = true;
    ui.showMenu = false;
    ui.showSearch = true;
    ui.title = query || "Search";
    ui.searchValue = query;
    ui.tabs = [];
    ui.onSearchSubmit = (q: string) => {
      query = q;
      loadedFor = q;
      history.replaceState(null, "", `?q=${encodeURIComponent(q)}`);
      void run(q);
    };
  });

  $effect(() => {
    const q = page.url.searchParams.get("q") ?? "";
    if (q && q !== loadedFor) {
      loadedFor = q;
      query = q;
      void run(q);
    }
  });

  async function run(q: string) {
    if (loading) return;
    loading = true;
    error = null;
    items = [];
    next = null;
    done = false;
    try {
      const res = await yt.search(settings.proxyBase, q);
      items = res.items;
      next = res.nextPage;
      done = !res.nextPage;
    } catch (e) {
      error = String(e);
      done = true;
    } finally {
      loading = false;
    }
  }

  async function more() {
    if (!next || loading) return;
    loading = true;
    try {
      const res = await yt.search(settings.proxyBase, query, next);
      items = [...items, ...res.items];
      next = res.nextPage;
      done = !res.nextPage;
    } catch (e) {
      error = String(e);
      done = true;
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (!sentinel || done) return;
    const io = new IntersectionObserver((entries) => {
      if (entries.some((e) => e.isIntersecting)) void more();
    }, { rootMargin: "600px" });
    io.observe(sentinel);
    return () => io.disconnect();
  });

  function open(card: StreamCard) {
    if (card.kind === "channel") {
      goto(link(`/channel?url=${encodeURIComponent(card.url)}`));
    } else if (card.kind === "playlist") {
      goto(link(`/playlist?url=${encodeURIComponent(card.url)}`));
    } else {
      const streams = items.filter((i) => i.kind === "stream");
      void openVideo(card, streams).then(() => goto(link(`/watch?v=${card.id}`)));
    }
  }
</script>

{#if error}
  <div class="error-panel">
    <h3>Search failed</h3>
    <div>{error}</div>
  </div>
{:else if !loading && items.length === 0}
  <EmptyState icon="ic_search" text="No results for this search" />
{:else}
  <div class="list">
    {#each items as item, i (item.url + i)}
      <StreamItem {item} href={item.kind === "stream" ? link(`/watch?v=${item.id}`) : "#"} onactivate={() => open(item)} />
    {/each}
  </div>
  <div bind:this={sentinel} class="sentinel"></div>
  {#if loading}
    <div class="spinner"></div>
  {/if}
{/if}

<style>
  .sentinel {
    height: 1px;
  }
</style>
