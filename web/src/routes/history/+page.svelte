<script lang="ts">
  /** fragment_blank.xml used for history — same list, with per-row delete. */
  import { goto } from "$app/navigation";
  import StreamItem from "#lib/components/StreamItem.svelte";
  import EmptyState from "#lib/components/EmptyState.svelte";
  import Icon from "#lib/components/Icon.svelte";
  import * as db from "#lib/db";
  import { library, openVideo, notify } from "#lib/state.svelte";
  import { ui } from "#lib/ui.svelte";
  import { link } from "#lib/links";
  import type { StreamCard } from "#lib/types";

  $effect(() => {
    ui.showBack = true;
    ui.showMenu = false;
    ui.showSearch = false;
    ui.title = "History";
    ui.tabs = [];
  });

  async function remove(card: StreamCard) {
    library.history = library.history.filter((h) => h.url !== card.url);
    await db.del("history", card.url);
    notify("Removed from history");
  }

  function play(card: StreamCard) {
    void openVideo(card, library.history).then(() => goto(link(`/watch?v=${card.id}`)));
  }
</script>

{#if library.history.length === 0}
  <EmptyState icon="ic_history" text="Videos you watch will show up here." />
{:else}
  <div class="list">
    {#each library.history as item (item.url)}
      <div class="row">
        <StreamItem {item} href={link(`/watch?v=${item.id}`)} onactivate={() => play(item)} />
        <button class="iconbtn" aria-label="Remove" onclick={() => remove(item)}>
          <Icon name="ic_close" size={20} />
        </button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .row {
    display: flex;
    align-items: center;
    border-bottom: 1px solid var(--divider);
    background: var(--surface);
  }
  .row :global(.item) {
    flex: 1;
    border: 0;
  }
</style>
