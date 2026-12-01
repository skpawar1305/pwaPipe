<script lang="ts">
  import { icons } from "#lib/icons";

  let {
    name,
    size = 24,
    fill = "currentColor",
  }: { name: string; size?: number; fill?: string } = $props();

  const def = $derived(icons[name]);
</script>

{#if def}
  <svg
    viewBox="0 0 {def.vb}"
    width={size}
    height={size}
    fill={fill}
    aria-hidden="true"
    focusable="false"
  >
    {#each def.paths as d}
      <path {d} />
    {/each}
  </svg>
{/if}
