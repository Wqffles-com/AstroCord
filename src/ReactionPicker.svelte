<script lang="ts">
  import { discord, guildOf, react, type Emoji, type Message } from "./discord.svelte";
  import EmojiImage from "./EmojiImage.svelte";

  let { onerror }: { onerror: (reason: string) => void } = $props();

  const QUICK = ["👍", "❤️", "😂", "😮", "😢", "🎉", "👀", "✅"].map((name) => ({ id: null, name, animated: false }));

  let menu = $state<HTMLElement>();
  let message = $state<Message>();
  let other = $state("");
  const custom = $derived(guildOf(discord.channel)?.emojis ?? []);

  export function open(target: Message, button: HTMLElement) {
    message = target;
    other = "";
    if (!menu) return;
    menu.showPopover();
    const { top, bottom, right } = button.getBoundingClientRect();
    const { width, height } = menu.getBoundingClientRect();
    // Above the button when there is no room below it.
    menu.style.top = `${bottom + 4 + height < innerHeight ? bottom + 4 : Math.max(8, top - height - 4)}px`;
    menu.style.left = `${Math.max(8, right - width)}px`;
  }

  function pick(emoji: Emoji) {
    menu?.hidePopover();
    if (message) react(message, emoji, true).catch((reason) => onerror(String(reason)));
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (other.trim()) pick({ id: null, name: other.trim(), animated: false });
  }
</script>

<div popover="auto" bind:this={menu} role="dialog" aria-label="Add a reaction">
  <div class="grid">
    {#each QUICK as emoji (emoji.name)}
      <button onclick={() => pick(emoji)}><EmojiImage {emoji} /></button>
    {/each}
  </div>
  {#if custom.length}
    <div class="grid custom">
      {#each custom as emoji (emoji.id)}
        <button title=":{emoji.name}:" onclick={() => pick(emoji)}><EmojiImage {emoji} /></button>
      {/each}
    </div>
  {/if}
  <form onsubmit={submit}>
    <input aria-label="Another emoji" placeholder="Another emoji" autocomplete="off" bind:value={other} />
    <button class="add">Add</button>
  </form>
</div>

<style>
  [popover] {
    inset: auto;
    width: 304px;
    margin: 0;
    padding: 12px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--raised);
    color: var(--text);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(8, 32px);
    gap: 4px 3px;
  }

  .custom {
    max-height: 144px;
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
    overflow-y: auto;
  }

  button {
    display: grid;
    place-items: center;
    height: 32px;
    padding: 0;
    border: 0;
    border-radius: 8px;
    background: none;
    font-size: 20px;
    line-height: 1;
    cursor: pointer;
  }

  button:hover {
    background: var(--ground);
  }

  form {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }

  input {
    flex: 1;
    min-width: 0;
    height: 32px;
    padding: 0 8px;
    border: 1px solid var(--control-line);
    border-radius: 8px;
    background: var(--well);
  }

  .add {
    padding: 0 12px;
    font-size: 16px;
  }
</style>
