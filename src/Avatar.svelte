<script lang="ts">
  let { name, path }: { name: string; path: string | null } = $props();
  let failed = $state<string>();
</script>

{#if path && failed !== path}
  <img src="https://cdn.discordapp.com/{path}.webp?size=64" alt="" onerror={() => (failed = path)} />
{:else}
  <span aria-hidden="true">{[...name][0]}</span>
{/if}

<style>
  img,
  span {
    display: grid;
    flex: none;
    place-items: center;
    width: 100%;
    aspect-ratio: 1;
    border-radius: 8px;
    background: var(--raised);
    color: var(--muted);
    font-size: 14px;
    font-weight: 500;
  }
</style>
