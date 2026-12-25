<script lang="ts">
  import { displayName, openLink, react, REPLY, type Attachment, type Message, type Reaction } from "./discord.svelte";
  import EmojiImage from "./EmojiImage.svelte";
  import Markdown from "./Markdown.svelte";

  let { message, onerror }: { message: Message; onerror: (reason: string) => void } = $props();

  const MAX_WIDTH = 400;
  const MAX_HEIGHT = 300;
  const size = new Intl.NumberFormat(undefined, { style: "unit", unit: "megabyte", maximumFractionDigits: 1 });

  type Picture = { proxy_url: string | null; width: number | null; height: number | null };

  /** The size on screen, known before the image loads so the list does not jump. */
  function fit({ width, height }: Picture) {
    const [w, h] = [width || MAX_WIDTH, height || MAX_HEIGHT];
    const scale = Math.min(1, MAX_WIDTH / w, MAX_HEIGHT / h);
    return { width: Math.max(1, Math.round(w * scale)), height: Math.max(1, Math.round(h * scale)) };
  }

  function preview(url: string, { width, height }: { width: number; height: number }) {
    return `${url}${url.includes("?") ? "&" : "?"}width=${width * 2}&height=${height * 2}`;
  }

  const isPicture = ({ content_type, width, filename }: Attachment) =>
    !!width && !!content_type?.startsWith("image/") && !filename.startsWith("SPOILER_");

  const isEmpty = $derived(
    !message.content && !message.embeds.length && !message.attachments.length && !message.referenced_message,
  );

  const toggle = ({ emoji, me }: Reaction) => react(message, emoji, !me).catch((reason) => onerror(String(reason)));
</script>

{#snippet picture(image: Picture)}
  {#if image.proxy_url}
    {const box = $derived(fit(image))}
    <img src={preview(image.proxy_url, box)} width={box.width} height={box.height} alt="" loading="lazy" />
  {/if}
{/snippet}

{#if message.referenced_message}
  {const original = $derived(message.referenced_message)}
  <p class="reply">
    <span class="hidden">Reply to </span><strong>{displayName(original.author)}</strong>
    {original.content.split("\n")[0] || "Attachment"}
  </p>
{:else if message.type === REPLY}
  <p class="reply">The original message is not available</p>
{/if}
{#if message.content}<Markdown text={message.content} mentions={message.mentions} />{/if}
{#each message.attachments as attachment (attachment.id)}
  {#if isPicture(attachment)}
    <button class="picture" aria-label="Open {attachment.filename}" onclick={() => openLink(attachment.url)}>
      {@render picture(attachment)}
    </button>
  {:else}
    <button class="file" onclick={() => openLink(attachment.url)}>
      <span>{attachment.filename}</span>
      <span class="muted">{size.format(attachment.size / 1_000_000)}</span>
    </button>
  {/if}
{/each}
{#each message.embeds as embed}
  {const image = $derived(embed.image ?? embed.thumbnail)}
  <article>
    {#if embed.author}<p class="muted">{embed.author.name}</p>{/if}
    {#if embed.title && embed.url}
      {const url = $derived(embed.url)}
      <button class="title" title={url} onclick={() => openLink(url)}>{embed.title}</button>
    {:else if embed.title}<strong>{embed.title}</strong>{/if}
    {#if embed.description}<Markdown text={embed.description} />{/if}
    {#each embed.fields as { name, value }}
      <div><strong>{name}</strong><Markdown text={value} /></div>
    {/each}
    {#if image}{@render picture(image)}{/if}
    {#if embed.footer}<p class="muted">{embed.footer.text}</p>{/if}
  </article>
{/each}
{#if isEmpty}<p class="muted">This message has no text to show</p>{/if}
{#if message.reactions.length}
  <div class="reactions">
    {#each message.reactions as reaction (reaction.emoji.id ?? reaction.emoji.name)}
      <button aria-pressed={reaction.me} onclick={() => toggle(reaction)}>
        <EmojiImage emoji={reaction.emoji} />
        {reaction.count}
      </button>
    {/each}
  </div>
{/if}

<style>
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  strong {
    font-weight: 500;
    overflow-wrap: anywhere;
  }

  button {
    border: 0;
    background: none;
    font: inherit;
    cursor: pointer;
  }

  .muted,
  .reply {
    color: var(--muted);
    font-size: 14px;
  }

  .reply {
    overflow: hidden;
    padding-left: 8px;
    border-left: 2px solid var(--control-line);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  img {
    display: block;
    max-width: 100%;
    height: auto;
    border-radius: 8px;
    background: var(--well);
    object-fit: contain;
  }

  .picture {
    display: block;
    max-width: 100%;
    margin: 4px 0;
    padding: 0;
    border-radius: 8px;
  }

  .file {
    display: flex;
    gap: 12px;
    align-items: baseline;
    max-width: 400px;
    margin: 4px 0;
    padding: 8px 12px;
    border-radius: 8px;
    background: var(--raised);
    text-align: start;
    overflow-wrap: anywhere;
  }

  .file .muted {
    flex: none;
  }

  article {
    display: grid;
    gap: 4px;
    width: fit-content;
    max-width: 520px;
    margin: 4px 0;
    padding: 12px;
    border-radius: 8px;
    background: var(--raised);
  }

  .title {
    padding: 0;
    color: var(--star);
    font-weight: 500;
    text-align: start;
    overflow-wrap: anywhere;
  }

  .title:hover {
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .reactions {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 4px;
  }

  .reactions button {
    display: flex;
    gap: 8px;
    align-items: center;
    height: 28px;
    padding: 0 8px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: var(--raised);
    font-size: 14px;
    font-variant-numeric: tabular-nums;
  }

  .reactions button:hover {
    border-color: var(--control-line);
  }

  .reactions [aria-pressed="true"] {
    border-color: var(--star);
    color: var(--star);
  }
</style>
