<script lang="ts">
  import type { Snippet } from "svelte";

  let { children }: { children: Snippet } = $props();
  let shown = $state(false);
</script>

{#if shown}<span>{@render children()}</span>{:else}<button onclick={() => (shown = true)}>Show spoiler</button>{/if}

<style>
  span {
    border-radius: 4px;
    background: var(--raised);
  }

  button {
    padding: 0 8px;
    border: 0;
    border-radius: 4px;
    background: var(--control-line);
    color: var(--well);
    font: inherit;
    cursor: pointer;
  }
</style>
