<script lang="ts">
  /** drawer_layout.xml + drawer_header.xml + drawer_items.xml */
  import Icon from "./Icon.svelte";
  import { goto } from "$app/navigation";
  import { library, settings } from "#lib/state.svelte";
  import { link } from "#lib/links";

  let { open = false, onclose }: { open: boolean; onclose: () => void } = $props();

  const items = [
    { icon: "ic_whatshot", label: "Trending", href: "/?tab=0" },
    { icon: "ic_rss_feed", label: "What's New", href: "/?tab=1" },
    { icon: "ic_tv", label: "Subscriptions", href: "/?tab=2" },
    { icon: "ic_bookmark", label: "Bookmarks", href: "/bookmarks" },
    { icon: "ic_history", label: "History", href: "/history" },
    { icon: "ic_file_download", label: "Downloads", href: "/downloads" },
  ];

  function nav(href: string) {
    onclose();
    goto(link(href));
  }
</script>

{#if open}
  <div
    class="scrim"
    role="presentation"
    onclick={onclose}
    onkeydown={(e) => e.key === "Escape" && onclose()}
  ></div>
  <aside class="drawer" aria-label="Navigation">
    <div class="head">
      <div class="head__title">pwaPipe</div>
      <div class="head__service">
        <span class="head__badge"><Icon name="ic_play_arrow" size={18} /></span>
        <span>YouTube</span>
      </div>
    </div>

    <nav>
      {#each items as item (item.href)}
        <button class="row" onclick={() => nav(item.href)}>
          <Icon name={item.icon} />
          <span>{item.label}</span>
          {#if item.href === "/?tab=2" && library.subs.length}
            <span class="count">{library.subs.length}</span>
          {/if}
        </button>
      {/each}
    </nav>

    <div class="divider"></div>

    <nav>
      <button class="row" onclick={() => nav("/settings")}>
        <Icon name="ic_settings" />
        <span>Settings</span>
      </button>
      <button class="row" onclick={() => nav("/settings#about")}>
        <Icon name="ic_info_outline" />
        <span>About</span>
      </button>
    </nav>

    <div class="version">pwaPipe 0.1.0 · theme: {settings.theme}</div>
  </aside>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: var(--scrim);
  }
  .drawer {
    position: fixed;
    top: 0;
    bottom: 0;
    left: 0;
    z-index: 61;
    width: min(304px, 82vw);
    display: flex;
    flex-direction: column;
    background: var(--surface);
    box-shadow: var(--elevation-8);
    animation: slide 0.18s ease-out;
    overflow-y: auto;
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
  }
  .head {
    padding: 16px;
    background: var(--appbar);
    color: var(--brand-on);
  }
  .head__title {
    font-size: 20px;
    font-weight: 500;
  }
  .head__service {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 16px;
    font-size: 14px;
    opacity: 0.9;
  }
  .head__badge {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.15);
  }
  nav {
    display: flex;
    flex-direction: column;
    padding: 8px 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 16px;
    font-size: 14px;
    text-align: left;
    color: var(--on-surface);
  }
  .row:active {
    background: var(--surface-2);
  }
  .count {
    margin-left: auto;
    font-size: 12px;
    color: var(--on-surface-2);
  }
  .divider {
    height: 1px;
    background: var(--divider);
    margin: 4px 0;
  }
  .version {
    margin-top: auto;
    padding: 16px;
    font-size: 11px;
    color: var(--on-surface-3);
  }
</style>
