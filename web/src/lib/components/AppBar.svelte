<script lang="ts">
  /**
   * NewPipe's toolbar_layout.xml: 56dp app bar, icon-only tab strip underneath
   * (fragment_main.xml), and an expanding search field (toolbar_search_layout).
   */
  import Icon from "./Icon.svelte";
  import { ui } from "#lib/ui.svelte";
  import { player } from "#lib/state.svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { link } from "#lib/links";

  let { onmenu }: { onmenu: () => void } = $props();

  let searching = $state(false);
  let query = $state("");
  let inputEl = $state<HTMLInputElement | null>(null);

  function startSearch() {
    searching = true;
    query = "";
    queueMicrotask(() => inputEl?.focus());
  }

  function submit() {
    const q = query.trim();
    if (!q) return;
    searching = false;
    (ui.onSearchSubmit ?? ((x: string) => goto(link(`/search?q=${encodeURIComponent(x)}`))))(q);
  }

  function back() {
    if (searching) {
      searching = false;
      return;
    }
    if (ui.onBack) ui.onBack();
    else if (page.url.pathname !== link("/")) history.back();
    else goto(link("/"));
  }

  $effect(() => {
    // Keep the field in sync when a search page sets an initial query.
    if (ui.searchValue && !searching) query = ui.searchValue;
  });
</script>

<header class="appbar" class:elevated={ui.elevated}>
  {#if searching}
    <button class="appbar__icon" aria-label="Back" onclick={back}>
      <Icon name="ic_arrow_back" />
    </button>
    <input
      bind:this={inputEl}
      bind:value={query}
      class="appbar__field"
      type="search"
      placeholder="Search"
      aria-label="Search"
      onkeydown={(e) => {
        if (e.key === "Enter") submit();
        if (e.key === "Escape") searching = false;
      }}
    />
    {#if query}
      <button class="appbar__icon" aria-label="Clear" onclick={() => (query = "")}>
        <Icon name="ic_close" />
      </button>
    {/if}
  {:else}
    {#if ui.showBack}
      <button class="appbar__icon" aria-label="Back" onclick={back}>
        <Icon name="ic_arrow_back" />
      </button>
    {:else if ui.showMenu}
      <button class="appbar__icon" aria-label="Menu" onclick={onmenu}>
        <Icon name="ic_menu" />
      </button>
    {/if}

    <h1 class="appbar__title">{ui.title}</h1>

    {#if ui.showSearch}
      <button class="appbar__icon" aria-label="Search" onclick={startSearch}>
        <Icon name="ic_search" />
      </button>
    {/if}
    {#if ui.showIncognito}
      <button class="appbar__icon" aria-label="Incognito">
        <Icon name="ic_visibility_on" />
      </button>
    {/if}
    <button class="appbar__icon" aria-label="Settings" onclick={() => goto(link("/settings"))}>
      <Icon name="ic_settings" />
    </button>
  {/if}
</header>

{#if ui.tabs.length > 0}
  <nav class="apptabs" role="tablist">
    {#each ui.tabs as tab, i (tab.id)}
      <button
        role="tab"
        class="apptabs__tab"
        aria-selected={i === ui.activeTab}
        aria-label={tab.label}
        title={tab.label}
        onclick={() => ui.onTab?.(tab.id, i)}
      >
        <Icon name={tab.icon} />
      </button>
    {/each}
  </nav>
{/if}

<style>
  .appbar__field {
    flex: 1;
    min-width: 0;
    height: 40px;
    margin: 0 4px;
    padding: 0 12px;
    border: 0;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.15);
    color: #fff;
    font-size: 16px;
    font-family: inherit;
    outline: none;
  }
  .appbar__field::placeholder {
    color: rgba(255, 255, 255, 0.7);
  }
  .appbar__field::-webkit-search-cancel-button {
    display: none;
  }
</style>
