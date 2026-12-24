<script lang="ts">
  import Avatar from "./Avatar.svelte";
  import Constellation from "./Constellation.svelte";
  import { disconnect, discord, displayName, open, type Channel } from "./discord.svelte";
  import Messages from "./Messages.svelte";

  const CATEGORY = 4;
  // Text and announcement channels.
  const READABLE = [0, 5];

  let guildId = $state<string>();
  const guilds = $derived(discord.guilds.toSorted((a, b) => a.name.localeCompare(b.name)));

  function groups(id: string) {
    const channels = discord.channels
      .filter(({ guild_id }) => guild_id === id)
      .sort((a, b) => a.position - b.position || a.id.length - b.id.length || (a.id < b.id ? -1 : 1));
    const inside = (parent: Channel | null) =>
      channels.filter((c) => READABLE.includes(c.type) && c.parent_id === (parent?.id ?? null));
    return [null, ...channels.filter(({ type }) => type === CATEGORY)]
      .map((category) => ({ category, channels: inside(category) }))
      .filter(({ channels }) => channels.length);
  }
</script>

<div class="app">
  <aside>
    <header>
      <div class="mark"><Constellation joined={discord.online} /></div>
      <div class="account">
        <strong>{discord.user ? displayName(discord.user) : "AstroCord"}</strong>
        <span role="status">
          {discord.online ? "Connected" : discord.user ? "Reconnecting" : "Connecting"}
        </span>
      </div>
      <button class="quiet" onclick={disconnect}>Disconnect</button>
    </header>
    <nav aria-label="Servers and channels">
      {#each guilds as guild (guild.id)}
        {const expanded = $derived(guild.id === guildId)}
        <button
          class="row guild"
          aria-expanded={expanded}
          onclick={() => (guildId = expanded ? undefined : guild.id)}
        >
          <span class="icon"><Avatar name={guild.name} path={guild.icon && `icons/${guild.id}/${guild.icon}`} /></span>
          <span class="name">{guild.name}</span>
        </button>
        {#if expanded}
          <div class="channels">
            {#each groups(guild.id) as { category, channels } (category?.id)}
              {#if category}<h2>{category.name}</h2>{/if}
              {#each channels as channel (channel.id)}
                <button
                  class="row"
                  aria-current={discord.channel?.id === channel.id ? "page" : undefined}
                  onclick={() => open(channel)}
                >
                  <span class="name">{channel.name}</span>
                </button>
              {/each}
            {:else}
              <p>No text channels</p>
            {/each}
          </div>
        {/if}
      {:else}
        {#if discord.online}<p>This bot is not in any server yet. Invite it from the Developer Portal.</p>{/if}
      {/each}
    </nav>
  </aside>
  <main>
    {#if discord.notSaved}
      <p class="notice">Your system keychain is not available, so you have to paste the token again next time.</p>
    {/if}
    {#if discord.contentDisabled}
      <p class="notice">
        Discord hides message text from this bot. Turn on Message Content Intent on the Bot page in the Developer
        Portal, then restart AstroCord.
      </p>
    {/if}
    {#if discord.channel}
      {#key discord.channel.id}<Messages />{/key}
    {:else}
      <p class="empty">Pick a channel to read along</p>
    {/if}
  </main>
</div>

<style>
  .app {
    display: grid;
    grid-template-columns: 264px minmax(0, 1fr);
    height: 100vh;
  }

  aside {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--well);
  }

  header {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 64px;
    padding: 0 12px;
    border-bottom: 1px solid var(--line);
  }

  .mark {
    --bold: 10;
    flex: none;
    width: 32px;
  }

  .account {
    display: grid;
    flex: 1;
    min-width: 0;
    line-height: 20px;
  }

  strong,
  .name {
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .account span {
    color: var(--muted);
    font-size: 14px;
  }

  nav {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 4px;
    min-height: 0;
    padding: 12px;
    overflow-y: auto;
  }

  nav p {
    margin: 0;
    padding: 8px;
    color: var(--muted);
    font-size: 14px;
  }

  button {
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--muted);
    cursor: pointer;
    transition:
      background-color 120ms var(--ease),
      color 120ms var(--ease);
  }

  button:hover,
  .guild,
  [aria-current] {
    color: var(--text);
  }

  .row:hover,
  .quiet:hover,
  [aria-current] {
    background: var(--raised);
  }

  .row {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 32px;
    padding: 0 8px;
    text-align: start;
  }

  .guild {
    height: 40px;
  }

  .icon {
    flex: none;
    width: 28px;
  }

  .quiet {
    height: 32px;
    padding: 0 8px;
    font-size: 14px;
  }

  .channels {
    display: grid;
    gap: 4px;
    padding: 0 0 12px 36px;
  }

  h2 {
    margin: 12px 0 0;
    padding: 0 8px;
    overflow: hidden;
    color: var(--muted);
    font-size: 14px;
    font-weight: 400;
    line-height: 20px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .channels .name {
    font-weight: 400;
  }

  main {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .notice {
    margin: 0;
    padding: 12px 24px;
    border-bottom: 1px solid var(--line);
    color: var(--star);
    font-size: 14px;
  }

  .empty {
    margin: auto;
    color: var(--muted);
  }
</style>
