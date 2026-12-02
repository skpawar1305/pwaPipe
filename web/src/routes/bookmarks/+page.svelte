<script lang="ts">
  import { goto } from "$app/navigation";
  import StreamItem from "#lib/components/StreamItem.svelte";
  import EmptyState from "#lib/components/EmptyState.svelte";
  import { library, openVideo } from "#lib/state.svelte";
  import { ui } from "#lib/ui.svelte";
  import { link } from "#lib/links";
  import type { StreamCard } from "#lib/types";

  $effect(() => {
    ui.showBack = true;
    ui.showMenu = false;
    ui.showSearch = false;
    ui.title = "Bookmarks";
    ui.tabs = [];
  });

  function play(card: StreamCard) {
    void openVideo(card, library.bookmarks).then(() => goto(link(`/watch?v=${card.id}`)));
  }
</script>

{#if library.bookmarks.length === 0}
  <EmptyState icon="ic_bookmark" text="Videos you bookmark will show up here." />
{:else}
  <div class="list">
    {#each library.bookmarks as item (item.url)}
      <StreamItem {item} href={link(`/watch?v=${item.id}`)} onactivate={() => play(item)} />
    {/each}
  </div>
{/if}
