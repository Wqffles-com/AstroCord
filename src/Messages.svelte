<script lang="ts">
  import { tick } from "svelte";
  import Avatar from "./Avatar.svelte";
  import { channelName, discord, displayName, loadOlder, markRead, open, type Message } from "./discord.svelte";
  import NotificationMenu from "./NotificationMenu.svelte";

  const GROUP_MS = 7 * 60 * 1000;
  // Keeps a busy channel from filling up memory. Older messages can be loaded again.
  const MAX_LIVE = 500;

  const clock = new Intl.DateTimeFormat(undefined, { timeStyle: "short" });
  const full = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

  let list = $state<HTMLElement>();
  let atBottom = $state(true);

  $effect.pre(() => {
    // Runs again for every change in the list.
    discord.messages.length;
    // Trimming during a load would leave a gap before the older page.
    if (!atBottom || discord.loading) return;
    if (discord.messages.length > MAX_LIVE) {
      discord.messages.splice(0, discord.messages.length - MAX_LIVE);
      discord.hasOlder = true;
    }
    tick().then(() => list?.scrollTo(0, list.scrollHeight));
  });

  let readTimer: ReturnType<typeof setTimeout> | undefined;

  /** Marks the channel as read soon, at most once a second in a busy channel. */
  function readSoon() {
    readTimer ??= setTimeout(() => {
      readTimer = undefined;
      if (atBottom && document.hasFocus()) markRead();
    }, 1000);
  }

  $effect(() => {
    // Runs again for every new message and when loading ends.
    discord.messages.length;
    if (atBottom && !discord.loading) readSoon();
  });
  $effect(() => () => clearTimeout(readTimer));

  function onscroll() {
    if (list) atBottom = list.scrollHeight - list.scrollTop - list.clientHeight < 40;
  }

  async function older() {
    if (discord.loading || !list) return;
    atBottom = false;
    const fromBottom = list.scrollHeight - list.scrollTop;
    await loadOlder();
    await tick();
    list?.scrollTo(0, list.scrollHeight - fromBottom);
  }

  function continues(message: Message, previous?: Message) {
    return (
      previous?.author.id === message.author.id &&
      Date.parse(message.timestamp) - Date.parse(previous.timestamp) < GROUP_MS
    );
  }

  function when(message: Message) {
    const date = new Date(message.timestamp);
    return (date.toDateString() === new Date().toDateString() ? clock : full).format(date);
  }
</script>

<svelte:window onfocus={readSoon} />
<header>
  <h1>{discord.channel && channelName(discord.channel)}</h1>
  {#if discord.channel && !discord.user?.bot}<NotificationMenu channel={discord.channel} />{/if}
</header>
<!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard users must be able to scroll) -->
<section aria-label="Messages" tabindex="0" bind:this={list} {onscroll}>
  {#if discord.error}
    <div class="problem" role="alert">
      <p>{discord.error}</p>
      <button onclick={() => discord.channel && open(discord.channel)}>Try again</button>
    </div>
  {/if}
  {#if discord.hasOlder}
    <button aria-disabled={discord.loading} onclick={older}>
      {discord.loading ? "Loading" : "Load older messages"}
    </button>
  {/if}
  <ol>
    {#each discord.messages as message, index (message.id)}
      {const grouped = $derived(continues(message, discord.messages[index - 1]))}
      {const author = $derived(message.author)}
      <li class={{ grouped }}>
        {#if !grouped}
          <div class="avatar">
            <Avatar name={displayName(author)} path={author.avatar && `avatars/${author.id}/${author.avatar}`} />
          </div>
          <div class="byline">
            <strong>{displayName(author)}</strong>
            <time datetime={message.timestamp}>{when(message)}</time>
          </div>
        {/if}
        <div class="body">
          {#if message.content}<p>{message.content}</p>{/if}
          {#each message.embeds as { title, description }}
            {#if title || description}
              <blockquote>
                {#if title}<strong>{title}</strong>{/if}
                {#if description}<p>{description}</p>{/if}
              </blockquote>
            {/if}
          {/each}
          {#each message.attachments as { filename }}<p class="meta">Attachment: {filename}</p>{/each}
          {#if !message.content && !message.embeds.length && !message.attachments.length}
            <p class="meta">This message has no text to show</p>
          {/if}
          {#if message.edited_timestamp}<p class="meta">Edited</p>{/if}
        </div>
      </li>
    {/each}
  </ol>
  {#if !discord.error && !discord.messages.length}
    <p class="meta" role="status">{discord.loading ? "Loading messages" : "No messages here yet"}</p>
  {/if}
</section>

<style>
  header {
    display: flex;
    flex: none;
    align-items: center;
    height: 64px;
    padding: 0 24px;
    border-bottom: 1px solid var(--line);
  }

  h1 {
    flex: 1;
    margin: 0;
    overflow: hidden;
    font-size: 18px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  section {
    flex: 1;
    min-height: 0;
    padding: 24px;
    overflow-y: auto;
  }

  section:focus-visible {
    outline-offset: -2px;
  }

  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: 36px minmax(0, 72ch);
    column-gap: 12px;
    margin-top: 20px;
  }

  li:first-child {
    margin-top: 0;
  }

  li.grouped {
    margin-top: 4px;
  }

  .avatar {
    grid-row: span 2;
    padding-top: 4px;
  }

  .byline {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }

  .body {
    grid-column: 2;
  }

  strong {
    font-weight: 500;
    overflow-wrap: anywhere;
  }

  time,
  .meta {
    color: var(--muted);
    font-size: 14px;
    font-variant-numeric: tabular-nums;
  }

  time {
    flex: none;
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  blockquote {
    margin: 4px 0;
    padding: 12px;
    border-radius: 8px;
    background: var(--raised);
  }

  button {
    height: 36px;
    margin-bottom: 20px;
    padding: 0 16px;
    border: 0;
    border-radius: 8px;
    background: var(--raised);
    color: var(--text);
    cursor: pointer;
  }

  /* Stays in view wherever the list is scrolled. */
  .problem {
    position: sticky;
    z-index: 1;
    top: 0;
    display: flex;
    gap: 16px;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 20px;
    padding: 12px;
    border-radius: 8px;
    background: var(--well);
    color: var(--error);
  }

  .problem button {
    flex: none;
    margin: 0;
  }
</style>
