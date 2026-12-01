<script lang="ts">
  /** NewPipe's empty_view / list_empty_view: icon + one line of text. */
  import Icon from "./Icon.svelte";

  let {
    icon = "ic_whatshot",
    text,
    action = "",
    onaction,
  }: {
    icon?: string;
    text: string;
    action?: string;
    onaction?: () => void;
  } = $props();
</script>

<div class="empty">
  <Icon name={icon} size={72} />
  <p>{text}</p>
  {#if action}
    <button class="action" onclick={onaction}>{action}</button>
  {/if}
</div>

<style>
  p {
    margin: 0;
    max-width: 34ch;
    line-height: 20px;
  }
  .action {
    color: var(--brand);
    font-weight: 500;
    text-transform: uppercase;
    font-size: 13px;
    padding: 8px 16px;
  }
</style>
