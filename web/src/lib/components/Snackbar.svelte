<script lang="ts">
  import { snackbar } from "#lib/state.svelte";
</script>

{#if snackbar.message}
  <div class="snackbar" role="status">
    <span>{snackbar.message}</span>
    {#if snackbar.action}
      <button>{snackbar.action}</button>
    {/if}
  </div>
{/if}
