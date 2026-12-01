<script lang="ts">
  import EmptyState from "#lib/components/EmptyState.svelte";
  import { ui } from "#lib/ui.svelte";

  $effect(() => {
    ui.showBack = true;
    ui.showMenu = false;
    ui.showSearch = false;
    ui.title = "Downloads";
    ui.tabs = [];
  });
</script>

<EmptyState
  icon="ic_file_download"
  text="Downloads are not implemented yet. Playback streams straight from YouTube, so nothing is stored on the device."
/>
