<script lang="ts">
  import type { Emoji } from "./discord.svelte";

  let { emoji }: { emoji: Emoji } = $props();
</script>

{#if emoji.id}
  <img
    src="https://cdn.discordapp.com/emojis/{emoji.id}.{emoji.animated ? 'gif' : 'webp'}?size=48"
    alt={emoji.name ?? "Deleted emoji"}
  />
{:else}{emoji.name}{/if}

<style>
  img {
    display: block;
    width: 20px;
    height: 20px;
    object-fit: contain;
  }
</style>
