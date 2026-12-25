<script lang="ts">
  import Avatar from "./Avatar.svelte";
  import Constellation from "./Constellation.svelte";
  import {
    channelName,
    channelsOf,
    disconnect,
    discord,
    displayName,
    isForum,
    isReadable,
    isThread,
    open,
    openFriends,
    unread,
    unreadIn,
    type Channel,
  } from "./discord.svelte";
  import Friends from "./Friends.svelte";
  import Messages from "./Messages.svelte";

  const CATEGORY = 4;
  // Stands for the direct messages in the place of a server.
  const DIRECT = "direct";

  let guildId = $state<string>();
  const guilds = $derived(discord.guilds.toSorted((a, b) => a.name.localeCompare(b.name)));

  const direct = $derived(
    channelsOf(null).toSorted((a, b) => {
      const [x, y] = [a.last_message_id ?? "", b.last_message_id ?? ""];
      return y.length - x.length || (x < y ? 1 : -1);
    }),
  );

  function groups(id: string) {
    const channels = channelsOf(id).toSorted(
      (a, b) => a.position - b.position || a.id.length - b.id.length || (a.id < b.id ? -1 : 1),
    );
    const inside = (parent: Channel | null) =>
      channels.filter((c) => (isForum(c) || (isReadable(c) && !isThread(c))) && c.parent_id === (parent?.id ?? null));
    return [null, ...channels.filter(({ type }) => type === CATEGORY)]
      .map((category) => ({ category, channels: inside(category) }))
      .filter(({ channels }) => channels.length);
  }

  /** Active threads, newest first. */
  const threadsIn = (channel: Channel) =>
    channelsOf(channel.guild_id)
      .filter((c) => c.parent_id === channel.id && isThread(c))
      .filter((c) => !c.thread_metadata?.archived || c.id === discord.channel?.id)
      .sort((a, b) => b.id.length - a.id.length || (a.id < b.id ? 1 : -1));
</script>

{#snippet badge(state: { unread: boolean; mentions: number })}
  {#if state.mentions}
    <span class="mentions">{state.mentions}<span class="hidden"> mentions</span></span>
  {:else if state.unread}
    <span class="dot"><span class="hidden">Unread</span></span>
  {/if}
{/snippet}

{#snippet channelRow(channel: Channel)}
  {const state = $derived(unread(channel))}
  <button
    class={["row", { unread: state.unread || state.mentions }]}
    aria-current={discord.channel?.id === channel.id ? "page" : undefined}
    onclick={() => open(channel)}
  >
    <span class="name">{channelName(channel)}</span>
    {@render badge(state)}
  </button>
{/snippet}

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
      {#if discord.user && !discord.user.bot}
        <button class="row guild" aria-current={discord.showFriends ? "page" : undefined} onclick={openFriends}>
          <span class="name">Friends</span>
        </button>
        <button
          class="row guild"
          aria-expanded={guildId === DIRECT}
          onclick={() => (guildId = guildId === DIRECT ? undefined : DIRECT)}
        >
          <span class="name">Direct messages</span>
          {@render badge(unreadIn(null))}
        </button>
        {#if guildId === DIRECT}
          <div class="channels">
            {#each direct as channel (channel.id)}
              {@render channelRow(channel)}
            {:else}
              <p>No conversations</p>
            {/each}
          </div>
        {/if}
      {/if}
      {#each guilds as guild (guild.id)}
        {const expanded = $derived(guild.id === guildId)}
        <button
          class="row guild"
          aria-expanded={expanded}
          onclick={() => (guildId = expanded ? undefined : guild.id)}
        >
          <span class="icon"><Avatar name={guild.name} path={guild.icon && `icons/${guild.id}/${guild.icon}`} /></span>
          <span class="name">{guild.name}</span>
          {@render badge(unreadIn(guild.id))}
        </button>
        {#if expanded}
          <div class="channels">
            {#each groups(guild.id) as { category, channels } (category?.id)}
              {#if category}<h2>{category.name}</h2>{/if}
              {#each channels as channel (channel.id)}
                {#if isForum(channel)}<h3>{channel.name}</h3>{:else}{@render channelRow(channel)}{/if}
                {const threads = $derived(threadsIn(channel))}
                {#if threads.length}
                  <div class="threads" role="group" aria-label="Threads in {channel.name}">
                    {#each threads as thread (thread.id)}{@render channelRow(thread)}{/each}
                  </div>
                {/if}
              {/each}
            {:else}
              <p>No text channels</p>
            {/each}
          </div>
        {/if}
      {:else}
        {#if discord.online}
          <p>
            {discord.user?.bot
              ? "This bot is not in any server yet. Invite it from the Developer Portal."
              : "You are not in any server yet"}
          </p>
        {/if}
      {/each}
    </nav>
  </aside>
  <main>
    {#if discord.notSaved}
      <p class="notice">Your system keychain is not available, so you have to sign in again next time.</p>
    {/if}
    {#if discord.contentDisabled}
      <p class="notice">
        Discord hides message text from this bot. Turn on Message Content Intent on the Bot page in the Developer
        Portal, then restart AstroCord.
      </p>
    {/if}
    {#if discord.channel}
      {#key discord.channel.id}<Messages />{/key}
    {:else if discord.showFriends}
      <Friends />
    {:else}
      <p class="empty">Pick a channel to start</p>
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
    /* Keeps the hidden badge labels inside the scrolling list. */
    position: relative;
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

  .threads {
    display: grid;
    gap: 4px;
    margin-left: 12px;
    padding-left: 4px;
    border-left: 1px solid var(--line);
  }

  h3 {
    margin: 0;
    padding: 4px 8px;
    overflow: hidden;
    color: var(--muted);
    font-size: 16px;
    font-weight: 400;
    text-overflow: ellipsis;
    white-space: nowrap;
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

  .row .name {
    flex: 1;
  }

  .channels .name {
    font-weight: 400;
  }

  .unread {
    color: var(--text);
  }

  .unread .name {
    font-weight: 500;
  }

  .dot {
    width: 8px;
    height: 8px;
    margin: 0 6px;
    border-radius: 50%;
    background: var(--text);
  }

  .mentions {
    min-width: 20px;
    padding: 0 6px;
    border-radius: 10px;
    background: var(--star);
    color: var(--well);
    font-size: 14px;
    font-variant-numeric: tabular-nums;
    font-weight: 500;
    line-height: 20px;
    text-align: center;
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
