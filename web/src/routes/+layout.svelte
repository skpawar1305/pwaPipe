<script lang="ts">
  import "../app.css";
  import { page } from "$app/state";
  import { onMount } from "svelte";
  import AppBar from "#lib/components/AppBar.svelte";
  import Drawer from "#lib/components/Drawer.svelte";
  import PlayerHost from "#lib/components/PlayerHost.svelte";
  import Snackbar from "#lib/components/Snackbar.svelte";
  import { loadLibrary, loadSettings, player, settings } from "#lib/state.svelte";
  import { ui } from "#lib/ui.svelte";
  import { appPath } from "#lib/links";

  let { children } = $props();
  let drawerOpen = $state(false);

  // SvelteKit's base path: "/" locally, "/pwaPipe" on GitHub Pages.
  const base = import.meta.env.BASE_URL;
  const appPathname = $derived(appPath(page.url.pathname));

  onMount(() => {
    loadSettings();
    void loadLibrary();
    if ("serviceWorker" in navigator) {
      navigator.serviceWorker.register(`${base}sw.js`).catch(() => {});
    }
    // Keep the OS theme in sync when following the system setting.
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => settings.theme === "auto" && import("#lib/state.svelte").then((m) => m.applyTheme());
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  });

  // Leaving the watch screen collapses the player to NewPipe's mini player.
  $effect(() => {
    if (!appPathname.startsWith("/watch")) player.expanded = false;
  });

  const onWatch = $derived(appPathname.startsWith("/watch"));
</script>

<Drawer open={drawerOpen} onclose={() => (drawerOpen = false)} />
{#if !onWatch}
  <AppBar onmenu={() => (drawerOpen = true)} />
{/if}

<PlayerHost />

<main class:mini-space={!!player.info && !player.expanded}>
  {@render children()}
</main>

<Snackbar />

<style>
  main {
    min-height: calc(100vh - var(--appbar-h));
    background: var(--bg);
  }
  main.mini-space {
    padding-bottom: calc(var(--mini-player-h) + 8px);
  }
</style>
